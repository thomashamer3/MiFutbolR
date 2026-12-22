//! Reglas de torneos, fixture y tabla (IMP-11).

use std::collections::{BTreeMap, HashMap};

use rusqlite::Connection;
use thiserror::Error;

use crate::db::DbError;
use crate::db::torneo_repo::{self, Cruce};
use crate::domain::reporte::Reporte;
use crate::domain::torneos::{
    FASE_FINALIZADO, FASE_LIGA, JugadorTorneo, PREFIJO_GRUPO, PartidoTorneoRow, StandingRow,
    TipoTorneo, Torneo, TorneoEquipo, TorneoFicha,
};

/// Error del servicio de torneos.
#[derive(Debug, Error)]
pub enum ServiceError {
    /// Persistencia.
    #[error(transparent)]
    Db(#[from] DbError),
    /// Validación o regla.
    #[error("{0}")]
    Message(String),
}

/// Lista los torneos.
pub fn listar(conn: &Connection) -> Result<Vec<Torneo>, ServiceError> {
    Ok(torneo_repo::list(conn)?)
}

/// Crea un torneo y asocia los equipos activos.
pub fn crear(conn: &Connection, nombre: &str, tipo: TipoTorneo) -> Result<i64, ServiceError> {
    let nombre = validar_nombre(nombre)?;
    let id = torneo_repo::insert(conn, &nombre, tipo)?;
    torneo_repo::asociar_todos(conn, id)?;
    Ok(id)
}

/// Actualiza nombre y tipo.
pub fn actualizar(
    conn: &Connection,
    id: i64,
    nombre: &str,
    tipo: TipoTorneo,
) -> Result<(), ServiceError> {
    let nombre = validar_nombre(nombre)?;
    let anterior = torneo_repo::get(conn, id)?.tipo;
    let tx = conn.unchecked_transaction().map_err(DbError::from)?;
    // Una liga y una copa no comparten fixture.
    if tipo != anterior && (tipo.tiene_eliminacion() || anterior.tiene_eliminacion()) {
        descartar_pendientes(&tx, id)?;
    }
    torneo_repo::update(&tx, id, &nombre, tipo)?;
    tx.commit().map_err(DbError::from)?;
    Ok(())
}

/// Borra un fixture sin jugar; si ya se jugó algo, no lo toca y lo explica.
fn descartar_pendientes(conn: &Connection, id: i64) -> Result<(), ServiceError> {
    if torneo_repo::partidos(conn, id)?.iter().any(|p| p.jugado()) {
        return Err(ServiceError::Message(
            "Ya hay partidos jugados: genera el fixture de nuevo antes de este cambio".to_string(),
        ));
    }
    Ok(torneo_repo::borrar_fixture(conn, id)?)
}

/// Elimina un torneo.
pub fn eliminar(conn: &Connection, id: i64) -> Result<(), ServiceError> {
    torneo_repo::delete(conn, id)?;
    Ok(())
}

/// Asocia todos los equipos activos.
pub fn asociar_todos(conn: &Connection, id: i64) -> Result<usize, ServiceError> {
    let tx = conn.unchecked_transaction().map_err(DbError::from)?;
    let nuevos = torneo_repo::asociar_todos(&tx, id)?;
    if nuevos > 0 && torneo_repo::get(&tx, id)?.tipo.tiene_eliminacion() {
        descartar_pendientes(&tx, id)?;
    }
    tx.commit().map_err(DbError::from)?;
    Ok(nuevos)
}

/// Deja en el torneo los equipos nombrados. Los que no existen se crean solo con
/// su nombre ("Agregar equipos por nombre" de `torneo.c`). Devuelve cuántos creó.
pub fn fijar_equipos(conn: &Connection, id: i64, nombres: &[&str]) -> Result<usize, ServiceError> {
    let tx = conn.unchecked_transaction().map_err(DbError::from)?;
    let mut ids = Vec::new();
    let mut creados = 0;
    for nombre in nombres.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        if nombre.chars().count() > 50 {
            return Err(ServiceError::Message(format!(
                "El nombre de equipo «{nombre}» supera 50 caracteres"
            )));
        }
        let equipo = match torneo_repo::equipo_por_nombre(&tx, id, nombre)? {
            Some(equipo) => equipo,
            None => {
                creados += 1;
                torneo_repo::crear_equipo_por_nombre(&tx, nombre)?
            }
        };
        if !ids.contains(&equipo) {
            ids.push(equipo);
        }
    }
    let mut antes: Vec<i64> = torneo_repo::equipos(&tx, id)?
        .iter()
        .map(|e| e.id)
        .collect();
    let mut ahora = ids.clone();
    antes.sort_unstable();
    ahora.sort_unstable();
    if antes != ahora && torneo_repo::get(&tx, id)?.tipo.tiene_eliminacion() {
        descartar_pendientes(&tx, id)?;
    }
    if !torneo_repo::fijar_equipos(&tx, id, &ids)? {
        return Err(ServiceError::Message(
            "No se puede quitar un equipo que ya jugó partidos del torneo".to_string(),
        ));
    }
    tx.commit().map_err(DbError::from)?;
    Ok(creados)
}

/// Totales de los jugadores de los equipos del torneo, goleadores primero.
pub fn jugadores(conn: &Connection, id: i64) -> Result<Vec<JugadorTorneo>, ServiceError> {
    Ok(torneo_repo::jugadores(conn, id)?)
}

/// Guarda los totales de un jugador en el torneo.
pub fn guardar_jugador(
    conn: &Connection,
    id: i64,
    jugador: &JugadorTorneo,
) -> Result<(), ServiceError> {
    let j = jugador;
    if [j.goles, j.asistencias, j.amarillas, j.rojas, j.minutos]
        .iter()
        .any(|valor| *valor < 0)
    {
        return Err(ServiceError::Message(
            "Las estadísticas no pueden ser negativas".to_string(),
        ));
    }
    Ok(torneo_repo::guardar_jugador(conn, id, j)?)
}

/// Genera el fixture: todos contra todos, la primera ronda de la copa o los grupos.
pub fn generar_fixture(conn: &Connection, id: i64) -> Result<usize, ServiceError> {
    let torneo = torneo_repo::get(conn, id)?;
    let equipos = torneo_repo::equipos(conn, id)?;
    if equipos.len() < 2 {
        return Err(ServiceError::Message(
            "Hacen falta al menos 2 equipos activos para generar el fixture".to_string(),
        ));
    }
    let ids: Vec<i64> = equipos.iter().map(|equipo| equipo.id).collect();
    let (partidos, fase) = match torneo.tipo {
        TipoTorneo::EliminacionDirecta => ronda(&ids),
        TipoTorneo::GruposYEliminacion => {
            if ids.len() < 3 {
                return Err(ServiceError::Message(
                    "Hacen falta al menos 3 equipos para jugar con grupos".to_string(),
                ));
            }
            (partidos_de_grupos(&ids), FASE_LIGA.to_string())
        }
        TipoTorneo::SoloIda | TipoTorneo::IdaYVuelta => {
            let ida = emparejamientos(&ids);
            let vuelta = if torneo.tipo == TipoTorneo::IdaYVuelta {
                ida.iter()
                    .map(|(local, visitante)| (*visitante, *local))
                    .collect()
            } else {
                Vec::new()
            };
            let partidos = ida
                .into_iter()
                .chain(vuelta)
                .map(|(local, visitante)| (local, visitante, FASE_LIGA.to_string()))
                .collect();
            (partidos, FASE_LIGA.to_string())
        }
    };
    Ok(torneo_repo::reemplazar_fixture(conn, id, &partidos, &fase)?)
}

/// Un grupo hasta 6 equipos ("mini grupo con final" de C); después, de 3 a 5 por grupo.
fn partidos_de_grupos(ids: &[i64]) -> Vec<Cruce> {
    let grupos = if ids.len() <= 6 {
        1
    } else {
        (ids.len() + 2) / 4
    };
    (0..grupos)
        .flat_map(|grupo| {
            let equipos: Vec<i64> = ids.iter().copied().skip(grupo).step_by(grupos).collect();
            let fase = format!("{PREFIJO_GRUPO}{}", nombre_grupo(grupo));
            emparejamientos(&equipos)
                .into_iter()
                .map(move |(local, visitante)| (local, visitante, fase.clone()))
        })
        .collect()
}

/// A, B… Z y desde ahí por número, siempre del mismo ancho para ordenar bien.
fn nombre_grupo(indice: usize) -> String {
    u8::try_from(indice).ok().filter(|i| *i < 26).map_or_else(
        || format!("Z{:03}", indice - 25),
        |i| char::from(b'A' + i).to_string(),
    )
}

/// Ronda de eliminación con los equipos en orden de mérito: los primeros quedan
/// libres si faltan rivales para completar el cuadro.
fn ronda(ids: &[i64]) -> (Vec<Cruce>, String) {
    let cuadro = ids.len().next_power_of_two();
    let fase = match cuadro {
        2 => "Final".to_string(),
        4 => "Semifinal".to_string(),
        8 => "Cuartos de final".to_string(),
        16 => "Octavos de final".to_string(),
        _ => format!("Ronda de {cuadro}"),
    };
    let juegan = &ids[cuadro - ids.len()..];
    let partidos = (0..juegan.len() / 2)
        .map(|i| (juegan[i], juegan[juegan.len() - 1 - i], fase.clone()))
        .collect();
    (partidos, fase)
}

/// Partidos de cada grupo por letra.
fn por_grupo(partidos: &[PartidoTorneoRow]) -> BTreeMap<&str, Vec<PartidoTorneoRow>> {
    let mut grupos: BTreeMap<&str, Vec<PartidoTorneoRow>> = BTreeMap::new();
    for partido in partidos {
        if let Some(grupo) = partido.grupo() {
            grupos.entry(grupo).or_default().push(partido.clone());
        }
    }
    grupos
}

/// Tabla de cada grupo, una detrás de otra.
fn tabla_grupos(equipos: &[TorneoEquipo], partidos: &[PartidoTorneoRow]) -> Vec<StandingRow> {
    por_grupo(partidos)
        .into_iter()
        .flat_map(|(grupo, partidos)| {
            let del_grupo: Vec<TorneoEquipo> = equipos
                .iter()
                .filter(|e| {
                    partidos
                        .iter()
                        .any(|p| [p.local_id, p.visitante_id].contains(&e.id))
                })
                .cloned()
                .collect();
            let mut tabla = calcular_tabla(&del_grupo, &partidos);
            for fila in &mut tabla {
                fila.grupo = grupo.to_string();
            }
            tabla
        })
        .collect()
}

/// Tabla de todo el torneo con quien llegó más lejos primero.
fn tabla_eliminacion(equipos: &[TorneoEquipo], partidos: &[PartidoTorneoRow]) -> Vec<StandingRow> {
    let mut tabla = calcular_tabla(equipos, partidos);
    // El último partido de eliminación de cada equipo dice hasta dónde llegó: las
    // rondas se crean en orden y solo quien gana juega la siguiente.
    let avance = |equipo: i64| {
        let ultimo = partidos
            .iter()
            .rfind(|p| p.grupo().is_none() && [p.local_id, p.visitante_id].contains(&equipo))?;
        let ronda = partidos.iter().position(|p| p.fase == ultimo.fase)?;
        Some((ronda, ultimo.perdedor() != Some(equipo)))
    };
    tabla.sort_by_key(|fila| std::cmp::Reverse(avance(fila.equipo_id)));
    tabla
}

/// Si no quedan partidos pendientes, crea la ronda siguiente o anuncia al campeón.
fn avanzar(conn: &Connection, torneo: &Torneo) -> Result<Option<String>, ServiceError> {
    let equipos = torneo_repo::equipos(conn, torneo.id)?;
    let partidos = torneo_repo::partidos(conn, torneo.id)?;
    if partidos.is_empty() || partidos.iter().any(|p| !p.jugado()) {
        return Ok(None);
    }
    let mut grupo_de: HashMap<i64, String> = HashMap::new();
    let mut vivos: Vec<i64> = if torneo.tipo == TipoTorneo::GruposYEliminacion {
        let (mut primeros, mut segundos) = (Vec::new(), Vec::new());
        for fila in tabla_grupos(&equipos, &partidos) {
            let puesto = grupo_de.values().filter(|g| **g == fila.grupo).count();
            grupo_de.insert(fila.equipo_id, fila.grupo);
            match puesto {
                0 => primeros.push(fila.equipo_id),
                1 => segundos.push(fila.equipo_id),
                _ => {}
            }
        }
        primeros.append(&mut segundos);
        primeros
    } else {
        equipos.iter().map(|e| e.id).collect()
    };
    let eliminatorias: Vec<_> = partidos.iter().filter(|p| p.grupo().is_none()).collect();
    vivos.retain(|id| !eliminatorias.iter().any(|p| p.perdedor() == Some(*id)));
    if let [campeon] = vivos[..] {
        let nombre = equipos
            .iter()
            .find(|e| e.id == campeon)
            .map_or("", |e| e.nombre.as_str());
        return Ok(Some(format!("Campeón: {nombre}")));
    }
    let (mut cruces, fase) = ronda(&vivos);
    // Al salir de los grupos, evitar que se crucen dos del mismo.
    if eliminatorias.is_empty() {
        for i in 0..cruces.len() {
            if grupo_de.get(&cruces[i].0) == grupo_de.get(&cruces[i].1) && !grupo_de.is_empty() {
                let otro = (i + 1) % cruces.len();
                let visitante = cruces[i].1;
                cruces[i].1 = cruces[otro].1;
                cruces[otro].1 = visitante;
            }
        }
    }
    torneo_repo::agregar_partidos(conn, torneo.id, &cruces, &fase)?;
    Ok(Some(format!("Siguiente ronda: {fase}")))
}

/// Registra un resultado. En copas y grupos arma la ronda siguiente al completar
/// la actual y devuelve el aviso para mostrar.
pub fn registrar_resultado(
    conn: &Connection,
    partido_id: i64,
    goles_local: i64,
    goles_visitante: i64,
) -> Result<Option<String>, ServiceError> {
    if goles_local < 0 || goles_visitante < 0 {
        return Err(ServiceError::Message(
            "Los goles no pueden ser negativos".to_string(),
        ));
    }
    let torneo = torneo_repo::get(conn, torneo_repo::torneo_de_partido(conn, partido_id)?)?;
    if !torneo.tipo.tiene_eliminacion() {
        torneo_repo::registrar_resultado(conn, partido_id, goles_local, goles_visitante)?;
        return Ok(None);
    }
    let partidos = torneo_repo::partidos(conn, torneo.id)?;
    let Some(actual) = partidos.iter().find(|p| p.id == partido_id) else {
        return Ok(None);
    };
    if actual.grupo().is_none() && goles_local == goles_visitante {
        return Err(ServiceError::Message(
            "En eliminación directa no hay empate: suma el gol de quien ganó por penales"
                .to_string(),
        ));
    }
    // Las rondas posteriores dependen de este resultado.
    let posteriores: Vec<_> = partidos
        .iter()
        .filter(|p| {
            p.id > actual.id
                && p.grupo().is_none()
                && (actual.grupo().is_some() || p.fase != actual.fase)
        })
        .collect();
    if posteriores.iter().any(|p| p.jugado()) {
        return Err(ServiceError::Message(
            "No se puede cambiar: ya se jugaron partidos de una ronda posterior".to_string(),
        ));
    }
    let tx = conn.unchecked_transaction().map_err(DbError::from)?;
    for partido in posteriores {
        torneo_repo::borrar_partido(&tx, partido.id)?;
    }
    torneo_repo::registrar_resultado(&tx, partido_id, goles_local, goles_visitante)?;
    let aviso = avanzar(&tx, &torneo)?;
    tx.commit().map_err(DbError::from)?;
    Ok(aviso)
}

/// Ficha completa con tabla calculada.
pub fn ficha(conn: &Connection, id: i64) -> Result<TorneoFicha, ServiceError> {
    let torneo = torneo_repo::get(conn, id)?;
    let equipos = torneo_repo::equipos(conn, id)?;
    let partidos = torneo_repo::partidos(conn, id)?;
    let tabla = match torneo.tipo {
        TipoTorneo::EliminacionDirecta => tabla_eliminacion(&equipos, &partidos),
        TipoTorneo::GruposYEliminacion => tabla_grupos(&equipos, &partidos),
        TipoTorneo::SoloIda | TipoTorneo::IdaYVuelta => calcular_tabla(&equipos, &partidos),
    };
    Ok(TorneoFicha {
        torneo,
        equipos,
        partidos,
        tabla,
    })
}

/// "Finalizar Torneo" de `torneo.c`: guarda la tabla final en `equipo_historial`
/// y marca la fase como finalizada. A diferencia de C, finalizar de nuevo
/// reemplaza el historial del torneo en vez de duplicarlo.
pub fn finalizar(conn: &Connection, id: i64) -> Result<usize, ServiceError> {
    let datos = ficha(conn, id)?;
    if datos.jugados() == 0 {
        return Err(ServiceError::Message(
            "Todavía no hay partidos jugados para finalizar el torneo".to_string(),
        ));
    }
    let tabla = if datos.torneo.tipo.tiene_eliminacion() {
        // Con todo jugado la ronda siguiente ya existe, salvo que haya campeón.
        if datos.jugados() < datos.partidos.len() {
            return Err(ServiceError::Message(
                "Todavía no hay campeón: faltan partidos por jugar".to_string(),
            ));
        }
        tabla_eliminacion(&datos.equipos, &datos.partidos)
    } else {
        datos.tabla
    };
    torneo_repo::finalizar(conn, id, &tabla, FASE_FINALIZADO)?;
    Ok(tabla.len())
}

/// "Generar Reporte del Torneo" + "Historial del Equipo" de `torneo.c`: tabla,
/// resultados y el historial de torneos finalizados de cada equipo.
pub fn reporte(conn: &Connection, id: i64) -> Result<Reporte, ServiceError> {
    let datos = ficha(conn, id)?;
    let mut r = Reporte::new(format!("Reporte del torneo: {}", datos.torneo.nombre));
    r.linea(format!("Fase: {}", datos.torneo.fase_actual));
    r.seccion("Tabla de posiciones");
    let mut grupo = "";
    let mut pos = 0;
    for f in &datos.tabla {
        if f.grupo != grupo {
            grupo = &f.grupo;
            pos = 0;
            r.linea(format!("{PREFIJO_GRUPO}{grupo}"));
        }
        pos += 1;
        r.linea(format!(
            "{pos}. {} - Pts:{} PJ:{} PG:{} PE:{} PP:{} GF:{} GC:{} DG:{:+}",
            f.equipo, f.puntos, f.pj, f.pg, f.pe, f.pp, f.gf, f.gc, f.dif
        ));
    }
    r.seccion("Resultados");
    let jugados: Vec<_> = datos.partidos.iter().filter(|p| p.jugado()).collect();
    if jugados.is_empty() {
        r.linea("Sin partidos jugados.");
    }
    for p in jugados {
        let fase = if datos.torneo.tipo.tiene_eliminacion() {
            format!("{}: ", p.fase)
        } else {
            String::new()
        };
        r.linea(format!(
            "{fase}{} {} - {} {}",
            p.local, p.goles_local, p.goles_visitante, p.visitante
        ));
    }
    r.seccion("Estadísticas de jugadores");
    let con_datos: Vec<JugadorTorneo> = jugadores(conn, id)?
        .into_iter()
        .filter(|j| j.goles + j.asistencias + j.amarillas + j.rojas + j.minutos > 0)
        .collect();
    if con_datos.is_empty() {
        r.linea("Sin estadísticas cargadas (p en el detalle del torneo).");
    }
    for (pos, j) in con_datos.iter().enumerate() {
        r.linea(format!(
            "{}. {} ({}) - G:{} A:{} TA:{} TR:{} Min:{}",
            pos + 1,
            j.jugador,
            j.equipo,
            j.goles,
            j.asistencias,
            j.amarillas,
            j.rojas,
            j.minutos
        ));
    }
    r.seccion("Historial de los equipos");
    let historial = torneo_repo::historial(conn, id)?;
    if historial.is_empty() {
        r.linea("Sin torneos finalizados (f en el detalle del torneo).");
    }
    for h in historial {
        r.linea(format!(
            "{} · {}: posición {} | PJ: {} | PG: {} | PE: {} | PP: {} | GF: {} | GC: {}",
            h.equipo, h.torneo, h.posicion, h.pj, h.pg, h.pe, h.pp, h.gf, h.gc
        ));
    }
    Ok(r)
}

/// Tabla de posiciones a partir del fixture.
#[must_use]
pub fn calcular_tabla(equipos: &[TorneoEquipo], partidos: &[PartidoTorneoRow]) -> Vec<StandingRow> {
    let mut tabla: HashMap<i64, StandingRow> = equipos
        .iter()
        .map(|equipo| {
            (
                equipo.id,
                StandingRow {
                    grupo: String::new(),
                    equipo_id: equipo.id,
                    equipo: equipo.nombre.clone(),
                    pj: 0,
                    pg: 0,
                    pe: 0,
                    pp: 0,
                    gf: 0,
                    gc: 0,
                    dif: 0,
                    puntos: 0,
                },
            )
        })
        .collect();

    for partido in partidos.iter().filter(|p| p.jugado()) {
        let (local, visitante) = (partido.local_id, partido.visitante_id);
        let (gl, gv) = (partido.goles_local, partido.goles_visitante);
        if let Some(fila) = tabla.get_mut(&local) {
            actualizar_fila(fila, gl, gv);
        }
        if let Some(fila) = tabla.get_mut(&visitante) {
            actualizar_fila(fila, gv, gl);
        }
    }

    let mut filas: Vec<StandingRow> = tabla.into_values().collect();
    filas.sort_by(|a, b| {
        b.puntos
            .cmp(&a.puntos)
            .then_with(|| b.dif.cmp(&a.dif))
            .then_with(|| b.gf.cmp(&a.gf))
            .then_with(|| a.equipo.cmp(&b.equipo))
    });
    filas
}

fn actualizar_fila(fila: &mut StandingRow, gf: i64, gc: i64) {
    fila.pj += 1;
    fila.gf += gf;
    fila.gc += gc;
    fila.dif = fila.gf - fila.gc;
    match gf.cmp(&gc) {
        std::cmp::Ordering::Greater => {
            fila.pg += 1;
            fila.puntos += 3;
        }
        std::cmp::Ordering::Equal => {
            fila.pe += 1;
            fila.puntos += 1;
        }
        std::cmp::Ordering::Less => fila.pp += 1,
    }
}

fn validar_nombre(nombre: &str) -> Result<String, ServiceError> {
    let nombre = nombre.trim();
    if nombre.is_empty() {
        return Err(ServiceError::Message(
            "El nombre del torneo es obligatorio".to_string(),
        ));
    }
    if nombre.chars().count() > 100 {
        return Err(ServiceError::Message(
            "El nombre del torneo no puede superar 100 caracteres".to_string(),
        ));
    }
    Ok(nombre.to_string())
}

/// Emparejamientos round robin (método del círculo).
#[must_use]
pub fn emparejamientos(equipos: &[i64]) -> Vec<(i64, i64)> {
    let mut ids = equipos.to_vec();
    if ids.len() < 2 {
        return Vec::new();
    }
    if ids.len() % 2 == 1 {
        ids.push(-1);
    }
    let total = ids.len();
    let rondas = total - 1;
    let mut partidos = Vec::with_capacity(rondas * total / 2);
    for _ in 0..rondas {
        for indice in 0..total / 2 {
            let local = ids[indice];
            let visitante = ids[total - 1 - indice];
            if local >= 0 && visitante >= 0 {
                partidos.push((local, visitante));
            }
        }
        if total > 2 {
            ids[1..].rotate_right(1);
        }
    }
    partidos
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    #[test]
    fn round_robin_counts_for_even_and_odd() {
        assert_eq!(emparejamientos(&[1, 2]).len(), 1);
        assert_eq!(emparejamientos(&[1, 2, 3, 4, 5, 6]).len(), 15);
        assert_eq!(emparejamientos(&[1, 2, 3, 4, 5, 6, 7]).len(), 21);
        assert!(emparejamientos(&[1]).is_empty());
    }

    #[test]
    fn standings_three_points_one_point() {
        let equipos = vec![
            TorneoEquipo {
                id: 1,
                nombre: "A".to_string(),
            },
            TorneoEquipo {
                id: 2,
                nombre: "B".to_string(),
            },
            TorneoEquipo {
                id: 3,
                nombre: "C".to_string(),
            },
        ];
        let partidos = vec![
            PartidoTorneoRow {
                id: 1,
                local_id: 1,
                local: "A".to_string(),
                visitante_id: 2,
                visitante: "B".to_string(),
                goles_local: 2,
                goles_visitante: 0,
                estado: "Jugado".to_string(),
                fase: "Fase de Grupos".to_string(),
            },
            PartidoTorneoRow {
                id: 2,
                local_id: 2,
                local: "B".to_string(),
                visitante_id: 3,
                visitante: "C".to_string(),
                goles_local: 1,
                goles_visitante: 1,
                estado: "Jugado".to_string(),
                fase: "Fase de Grupos".to_string(),
            },
        ];
        let tabla = calcular_tabla(&equipos, &partidos);
        assert_eq!(tabla[0].equipo, "A");
        assert_eq!(tabla[0].puntos, 3);
        assert_eq!(tabla[0].dif, 2);
        let b = tabla.iter().find(|fila| fila.equipo == "B").unwrap();
        assert_eq!(b.puntos, 1);
        assert_eq!(b.pj, 2);
    }

    #[test]
    fn database_flow_creates_fixture_and_standings() {
        let db = Database::open_in_memory().unwrap();
        for nombre in ["A", "B", "C", "D"] {
            db.conn()
                .execute(
                    "INSERT INTO equipo (nombre) VALUES (?1)",
                    rusqlite::params![nombre],
                )
                .unwrap();
        }
        let id = crear(db.conn(), "Copa", TipoTorneo::SoloIda).unwrap();
        assert_eq!(generar_fixture(db.conn(), id).unwrap(), 6);
        let datos = ficha(db.conn(), id).unwrap();
        assert_eq!(datos.partidos.len(), 6);
        let partido = datos.partidos[0].clone();
        registrar_resultado(db.conn(), partido.id, 3, 1).unwrap();
        let datos = ficha(db.conn(), id).unwrap();
        assert!(datos.tabla.iter().any(|fila| fila.puntos == 3));

        // Finalizar guarda el historial una sola vez aunque se repita.
        assert_eq!(finalizar(db.conn(), id).unwrap(), 4);
        assert_eq!(finalizar(db.conn(), id).unwrap(), 4);
        let datos = ficha(db.conn(), id).unwrap();
        assert_eq!(datos.torneo.fase_actual, FASE_FINALIZADO);
        let historial = torneo_repo::historial(db.conn(), id).unwrap();
        assert_eq!(historial.len(), 4);
        let primero = historial.iter().find(|h| h.posicion == 1).unwrap();
        assert_eq!(primero.equipo, datos.tabla[0].equipo);
        assert_eq!((primero.pg, primero.gf, primero.gc), (1, 3, 1));
        let texto = reporte(db.conn(), id).unwrap().texto();
        assert!(
            texto.contains("Pts:3 PJ:1 PG:1 PE:0 PP:0 GF:3 GC:1 DG:+2"),
            "{texto}"
        );
        assert!(texto.contains(&format!("{} · Copa: posición 1", primero.equipo)));
        let otro = crear(db.conn(), "Vacío", TipoTorneo::SoloIda).unwrap();
        assert!(finalizar(db.conn(), otro).is_err(), "sin partidos jugados");

        // Si la inserción falla, el borrado del fixture anterior se revierte.
        let roto = [(9_998, 9_999, FASE_LIGA.to_string())];
        assert!(torneo_repo::reemplazar_fixture(db.conn(), id, &roto, FASE_LIGA).is_err());
        assert_eq!(ficha(db.conn(), id).unwrap().partidos.len(), 6);
    }

    /// Base con `n` equipos activos: E01, E02…
    fn con_equipos(n: usize) -> Database {
        let db = Database::open_in_memory().unwrap();
        for i in 1..=n {
            db.conn()
                .execute(
                    "INSERT INTO equipo (nombre) VALUES (?1)",
                    [format!("E{i:02}")],
                )
                .unwrap();
        }
        db
    }

    /// Gana siempre el equipo de menor id; devuelve los avisos.
    fn jugar_todo(conn: &Connection, id: i64) -> Vec<String> {
        let mut avisos = Vec::new();
        while let Some(p) = torneo_repo::partidos(conn, id)
            .unwrap()
            .into_iter()
            .find(|p| !p.jugado())
        {
            let (gl, gv) = if p.local_id < p.visitante_id {
                (2, 1)
            } else {
                (0, 1)
            };
            avisos.extend(registrar_resultado(conn, p.id, gl, gv).unwrap());
        }
        avisos
    }

    #[test]
    fn la_copa_avanza_de_ronda_hasta_el_campeon() {
        // Con cualquier cantidad de equipos: n - 1 partidos y un campeón.
        for n in 2..=17 {
            let db = con_equipos(n);
            let conn = db.conn();
            let id = crear(conn, "Copa", TipoTorneo::EliminacionDirecta).unwrap();
            generar_fixture(conn, id).unwrap();
            let avisos = jugar_todo(conn, id);
            assert_eq!(avisos.last().unwrap(), "Campeón: E01", "{n} equipos");
            let datos = ficha(conn, id).unwrap();
            assert_eq!(datos.partidos.len(), n - 1, "{n} equipos");
            assert_eq!(datos.partidos.last().unwrap().fase, "Final");
            assert_eq!(datos.tabla[0].equipo, "E01");
            assert_eq!(
                datos.tabla[1].equipo_id,
                datos.partidos.last().unwrap().perdedor().unwrap()
            );
        }
    }

    #[test]
    fn la_copa_no_admite_empates_ni_rehacer_rondas_jugadas() {
        let db = con_equipos(4);
        let conn = db.conn();
        let id = crear(conn, "Copa", TipoTorneo::EliminacionDirecta).unwrap();
        assert_eq!(generar_fixture(conn, id).unwrap(), 2);
        let semis = torneo_repo::partidos(conn, id).unwrap();
        assert!(registrar_resultado(conn, semis[0].id, 1, 1).is_err());
        assert!(finalizar(conn, id).is_err(), "sin campeón");
        assert_eq!(registrar_resultado(conn, semis[0].id, 1, 0).unwrap(), None);
        assert_eq!(
            registrar_resultado(conn, semis[1].id, 1, 0)
                .unwrap()
                .unwrap(),
            "Siguiente ronda: Final"
        );
        // Corregir una semifinal rehace la final pendiente con el nuevo ganador.
        registrar_resultado(conn, semis[0].id, 0, 1).unwrap();
        let partidos = torneo_repo::partidos(conn, id).unwrap();
        assert_eq!(partidos.len(), 3);
        let finalistas = [partidos[2].local_id, partidos[2].visitante_id];
        assert!(finalistas.contains(&semis[0].visitante_id));
        registrar_resultado(conn, partidos[2].id, 3, 2).unwrap();
        assert!(registrar_resultado(conn, semis[0].id, 1, 0).is_err());
        assert!(actualizar(conn, id, "Copa", TipoTorneo::SoloIda).is_err());
        assert!(fijar_equipos(conn, id, &["E01", "E02"]).is_err());

        assert_eq!(finalizar(conn, id).unwrap(), 4);
        let historial = torneo_repo::historial(conn, id).unwrap();
        let campeon = historial.iter().find(|h| h.posicion == 1).unwrap();
        assert_eq!(campeon.equipo, partidos[2].local);
    }

    #[test]
    fn los_grupos_clasifican_a_los_dos_mejores() {
        for (n, grupos) in [(3, 1), (6, 1), (7, 2), (12, 3), (13, 3), (16, 4), (21, 5)] {
            let db = con_equipos(n);
            let conn = db.conn();
            let id = crear(conn, "Mundial", TipoTorneo::GruposYEliminacion).unwrap();
            generar_fixture(conn, id).unwrap();
            let avisos = jugar_todo(conn, id);
            assert_eq!(avisos.last().unwrap(), "Campeón: E01", "{n} equipos");
            let datos = ficha(conn, id).unwrap();
            let letras: std::collections::BTreeSet<&str> =
                datos.tabla.iter().map(|f| f.grupo.as_str()).collect();
            assert_eq!((datos.tabla.len(), letras.len()), (n, grupos));
            let eliminatorias: Vec<_> = datos
                .partidos
                .iter()
                .filter(|p| p.grupo().is_none())
                .collect();
            assert_eq!(eliminatorias.len(), grupos * 2 - 1, "{n} equipos");
            // En el primer cruce no se repite un rival de grupo.
            if grupos > 1 {
                let grupo_de = |id| {
                    &datos
                        .tabla
                        .iter()
                        .find(|f| f.equipo_id == id)
                        .unwrap()
                        .grupo
                };
                for p in eliminatorias
                    .iter()
                    .filter(|p| p.fase == eliminatorias[0].fase)
                {
                    assert_ne!(
                        grupo_de(p.local_id),
                        grupo_de(p.visitante_id),
                        "{n} equipos"
                    );
                }
            }
        }
        let db = con_equipos(2);
        let id = crear(db.conn(), "Chico", TipoTorneo::GruposYEliminacion).unwrap();
        assert!(generar_fixture(db.conn(), id).is_err());
    }

    #[test]
    fn elegir_equipos_por_nombre_crea_los_que_faltan() {
        let db = con_equipos(3);
        let conn = db.conn();
        let id = crear(conn, "Liga", TipoTorneo::SoloIda).unwrap();
        generar_fixture(conn, id).unwrap();
        let nombres = || -> Vec<String> {
            ficha(conn, id)
                .unwrap()
                .equipos
                .into_iter()
                .map(|e| e.nombre)
                .collect()
        };
        assert_eq!(
            fijar_equipos(conn, id, &["e01", " E02 ", "Ñublo", "ñublo", ""]).unwrap(),
            1
        );
        assert_eq!(nombres(), ["E01", "E02", "Ñublo"]);
        assert_eq!(
            ficha(conn, id).unwrap().partidos.len(),
            1,
            "salen los partidos de E03"
        );
        assert_eq!(ficha(conn, id).unwrap().torneo.cantidad_equipos, 3);
        assert_eq!(
            fijar_equipos(conn, id, &["E01", "E02", "ÑUBLO"]).unwrap(),
            0,
            "se reutiliza"
        );

        // El equipo creado solo por nombre no entra en otros torneos.
        let otro = crear(conn, "Otro", TipoTorneo::SoloIda).unwrap();
        assert_eq!(ficha(conn, otro).unwrap().equipos.len(), 3);

        let partido = ficha(conn, id).unwrap().partidos[0].id;
        registrar_resultado(conn, partido, 1, 0).unwrap();
        assert!(fijar_equipos(conn, id, &["E02", "Nuevo"]).is_err());
        assert_eq!(
            nombres(),
            ["E01", "E02", "Ñublo"],
            "un rechazo no cambia nada"
        );
        let nuevos: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM equipo WHERE nombre = 'Nuevo'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(nuevos, 0);
    }

    #[test]
    fn estadisticas_de_jugadores_en_el_reporte_y_el_historial() {
        let db = con_equipos(2);
        let conn = db.conn();
        conn.execute_batch(
            "INSERT INTO jugador (equipo_id, nombre, numero, posicion)
             VALUES (1, 'Ana', 9, 3), (1, 'Beto', 10, 3), (2, 'Caro', 7, 2);",
        )
        .unwrap();
        let id = crear(conn, "Liga", TipoTorneo::SoloIda).unwrap();
        generar_fixture(conn, id).unwrap();
        let partido = ficha(conn, id).unwrap().partidos[0].id;
        registrar_resultado(conn, partido, 3, 0).unwrap();
        assert_eq!(jugadores(conn, id).unwrap().len(), 3);
        let mut beto = jugadores(conn, id).unwrap().remove(1);
        assert_eq!(beto.jugador, "Beto");
        (beto.goles, beto.minutos) = (3, 90);
        guardar_jugador(conn, id, &beto).unwrap();
        beto.goles = 2;
        guardar_jugador(conn, id, &beto).unwrap();
        assert_eq!(
            jugadores(conn, id).unwrap()[0],
            beto,
            "guarda totales, no suma"
        );
        beto.goles = -1;
        assert!(guardar_jugador(conn, id, &beto).is_err());

        let texto = reporte(conn, id).unwrap().texto();
        assert!(
            texto.contains("1. Beto (E01) - G:2 A:0 TA:0 TR:0 Min:90"),
            "{texto}"
        );
        assert!(!texto.contains("Caro"), "{texto}");
        finalizar(conn, id).unwrap();
        let goleadores: Vec<Option<String>> = conn
            .prepare("SELECT mejor_goleador FROM equipo_historial ORDER BY equipo_id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(goleadores, [Some("Beto".to_string()), None]);
    }
}
