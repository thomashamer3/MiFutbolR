//! Comparador A/B (IMP-14).

use jiff::civil::Date;
use rusqlite::Connection;

use crate::db::comparador_repo::{self, Filtro};
use crate::db::error::DbError;
use crate::domain::comparador::{
    AgregadoComparacion, AgregadoTorneo, Comparacion, FilaComparacion, Lado, OpcionComparador,
    TipoComparacion,
};
use crate::domain::models::Clima;

/// Separa los días de los climas en el id de una condición.
const BASE_DIA: i64 = 100;

const DIAS: [&str; 7] = [
    "Domingo",
    "Lunes",
    "Martes",
    "Miércoles",
    "Jueves",
    "Viernes",
    "Sábado",
];

fn nombre_condicion(id: i64) -> String {
    match usize::try_from(id - BASE_DIA) {
        Ok(dia) => format!("Día: {}", DIAS.get(dia).unwrap_or(&"?")),
        Err(_) => format!("Clima: {}", Clima::from_i64(id).map_or("?", |c| c.label())),
    }
}

/// Opciones del tipo activo.
pub fn opciones(
    conn: &Connection,
    tipo: TipoComparacion,
) -> Result<Vec<OpcionComparador>, DbError> {
    match tipo {
        TipoComparacion::Camiseta => comparador_repo::camisetas(conn),
        TipoComparacion::Cancha => comparador_repo::canchas(conn),
        TipoComparacion::Torneo => comparador_repo::torneos(conn),
        TipoComparacion::Condicion => Ok(comparador_repo::condiciones(conn)?
            .into_iter()
            .map(|(clima, codigo)| {
                let id = if clima { codigo } else { BASE_DIA + codigo };
                OpcionComparador {
                    id,
                    nombre: nombre_condicion(id),
                }
            })
            .collect()),
    }
}

/// Compara dos entidades y arma las filas.
pub fn comparar(
    conn: &Connection,
    tipo: TipoComparacion,
    a: i64,
    b: i64,
) -> Result<Comparacion, DbError> {
    let (agregado_a, agregado_b) = match tipo {
        TipoComparacion::Camiseta => (
            comparador_repo::agregado_camiseta(conn, a)?,
            comparador_repo::agregado_camiseta(conn, b)?,
        ),
        TipoComparacion::Cancha => (
            comparador_repo::agregado_cancha(conn, a)?,
            comparador_repo::agregado_cancha(conn, b)?,
        ),
        TipoComparacion::Torneo => {
            return Ok(armar_torneos(
                comparador_repo::agregado_torneo(conn, a)?,
                comparador_repo::agregado_torneo(conn, b)?,
            ));
        }
        TipoComparacion::Condicion => (agregado_condicion(conn, a)?, agregado_condicion(conn, b)?),
    };
    Ok(armar(agregado_a, agregado_b))
}

fn agregado_condicion(conn: &Connection, id: i64) -> Result<AgregadoComparacion, DbError> {
    let filtro = if id >= BASE_DIA {
        Filtro::Dia(id - BASE_DIA)
    } else {
        Filtro::Clima(id)
    };
    comparador_repo::agregado_partidos(conn, nombre_condicion(id), filtro)
}

/// Compara los partidos de dos períodos; cada uno es `(desde, hasta)` incluidos.
pub fn comparar_periodos(
    conn: &Connection,
    a: (Date, Date),
    b: (Date, Date),
) -> Result<Comparacion, DbError> {
    let agregado = |(desde, hasta): (Date, Date)| {
        let nombre = format!(
            "{}-{}",
            desde.strftime("%d/%m/%y"),
            hasta.strftime("%d/%m/%y")
        );
        let (desde, hasta) = (desde.to_string(), hasta.to_string());
        comparador_repo::agregado_partidos(conn, nombre, Filtro::Periodo(&desde, &hasta))
    };
    Ok(armar(agregado(a)?, agregado(b)?))
}

/// Compara dos torneos por sus partidos jugados.
#[must_use]
pub fn armar_torneos(a: AgregadoTorneo, b: AgregadoTorneo) -> Comparacion {
    let por_partido = |t: &AgregadoTorneo| {
        if t.partidos == 0 {
            0.0
        } else {
            t.goles as f64 / t.partidos as f64
        }
    };
    let mut filas = Vec::new();
    fila_entera(&mut filas, "Equipos", a.equipos, b.equipos);
    fila_entera(&mut filas, "Partidos jugados", a.partidos, b.partidos);
    fila_entera(&mut filas, "Goles", a.goles, b.goles);
    fila_decimal(
        &mut filas,
        "Goles por partido",
        por_partido(&a),
        por_partido(&b),
    );
    fila_entera(&mut filas, "Empates", a.empates, b.empates);
    Comparacion {
        titulo_a: a.nombre,
        titulo_b: b.nombre,
        filas,
    }
}

/// Arma la comparación (pura, testeable).
#[must_use]
pub fn armar(a: AgregadoComparacion, b: AgregadoComparacion) -> Comparacion {
    let mut filas = Vec::new();
    fila_entera(&mut filas, "Partidos", a.partidos, b.partidos);
    fila_entera(&mut filas, "Goles", a.goles, b.goles);
    fila_entera(&mut filas, "Asistencias", a.asistencias, b.asistencias);
    fila_entera(&mut filas, "Victorias", a.victorias, b.victorias);
    fila_entera(&mut filas, "Empates", a.empates, b.empates);
    fila_entera(&mut filas, "Derrotas", a.derrotas, b.derrotas);
    fila_decimal(&mut filas, "Winrate %", winrate(&a), winrate(&b));
    fila_decimal(&mut filas, "Rendimiento", a.rendimiento, b.rendimiento);
    fila_decimal(
        &mut filas,
        "Goles + asistencias / partido",
        aporte(&a),
        aporte(&b),
    );
    Comparacion {
        titulo_a: a.nombre,
        titulo_b: b.nombre,
        filas,
    }
}

fn winrate(agregado: &AgregadoComparacion) -> f64 {
    if agregado.partidos == 0 {
        0.0
    } else {
        agregado.victorias as f64 * 100.0 / agregado.partidos as f64
    }
}

fn aporte(agregado: &AgregadoComparacion) -> f64 {
    if agregado.partidos == 0 {
        0.0
    } else {
        (agregado.goles + agregado.asistencias) as f64 / agregado.partidos as f64
    }
}

fn fila_entera(filas: &mut Vec<FilaComparacion>, metrica: &'static str, a: i64, b: i64) {
    filas.push(FilaComparacion {
        metrica,
        a: a.to_string(),
        b: b.to_string(),
        mejor: if a > b {
            Lado::A
        } else if b > a {
            Lado::B
        } else {
            Lado::Empate
        },
    });
}

fn fila_decimal(filas: &mut Vec<FilaComparacion>, metrica: &'static str, a: f64, b: f64) {
    filas.push(FilaComparacion {
        metrica,
        a: format!("{a:.2}"),
        b: format!("{b:.2}"),
        mejor: if (a - b).abs() < f64::EPSILON {
            Lado::Empate
        } else if a > b {
            Lado::A
        } else {
            Lado::B
        },
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agregado(nombre: &str, partidos: i64, goles: i64, victorias: i64) -> AgregadoComparacion {
        AgregadoComparacion {
            nombre: nombre.to_string(),
            partidos,
            goles,
            victorias,
            ..AgregadoComparacion::default()
        }
    }

    #[test]
    fn compares_entities() {
        let comparacion = armar(agregado("A", 10, 20, 6), agregado("B", 8, 10, 2));
        assert_eq!(comparacion.titulo_a, "A");
        assert_eq!(comparacion.filas.len(), 9);
        let goles = comparacion
            .filas
            .iter()
            .find(|fila| fila.metrica == "Goles")
            .unwrap();
        assert_eq!(goles.mejor, Lado::A);
        let partidos = comparacion
            .filas
            .iter()
            .find(|fila| fila.metrica == "Partidos")
            .unwrap();
        assert_eq!(partidos.a, "10");
    }

    #[test]
    fn compara_torneos_condiciones_y_periodos() {
        use crate::domain::dates::fecha;
        let db = crate::db::Database::open_in_memory().unwrap();
        let conn = db.conn();
        conn.execute_batch(
            "INSERT INTO cancha (nombre) VALUES ('Sur'); INSERT INTO camiseta (nombre) VALUES ('Azul');
             INSERT INTO partido (cancha_id, camiseta_id, fecha_hora, goles, resultado, clima, dia)
             VALUES (1, 1, '2025-06-30 23:30:00', 3, 1, 1, 1),
                    (1, 1, '2026-01-05 20:00:00', 1, 3, 3, 1),
                    (1, 1, '2026-01-06 20:00:00', 0, 2, 3, 0);
             INSERT INTO torneo (nombre) VALUES ('Liga'), ('Vacío');
             INSERT INTO equipo (nombre) VALUES ('A'), ('B');
             INSERT INTO partido_torneo (torneo_id, equipo1_id, equipo2_id, goles_equipo1, goles_equipo2, estado, fase)
             VALUES (1, 1, 2, 2, 2, 'Jugado', 'x'), (1, 2, 1, 1, 0, 'Jugado', 'x'), (1, 1, 2, 0, 0, 'Pendiente', 'x');",
        )
        .unwrap();
        let valores = |c: &Comparacion, metrica: &str| {
            let fila = c.filas.iter().find(|f| f.metrica == metrica).unwrap();
            (fila.a.clone(), fila.b.clone())
        };
        let par = |a: &str, b: &str| (a.to_string(), b.to_string());

        let nombres: Vec<String> = opciones(conn, TipoComparacion::Condicion)
            .unwrap()
            .into_iter()
            .map(|o| o.nombre)
            .collect();
        assert_eq!(
            nombres,
            [
                "Clima: Despejado",
                "Clima: Lluvia",
                "Día: Domingo",
                "Día: Lunes"
            ]
        );
        let c = comparar(conn, TipoComparacion::Condicion, 3, BASE_DIA + 1).unwrap();
        assert_eq!(
            (c.titulo_a.as_str(), c.titulo_b.as_str()),
            ("Clima: Lluvia", "Día: Lunes")
        );
        assert_eq!(valores(&c, "Goles"), par("1", "4"));

        let c = comparar(conn, TipoComparacion::Torneo, 1, 2).unwrap();
        assert_eq!(valores(&c, "Partidos jugados"), par("2", "0"));
        assert_eq!(valores(&c, "Goles por partido"), par("2.50", "0.00"));
        assert_eq!(valores(&c, "Empates"), par("1", "0"));

        // El último día del período entra completo.
        let dia = |a, m, d| fecha(a, m, d).unwrap();
        let c = comparar_periodos(
            conn,
            (dia(2025, 1, 1), dia(2025, 6, 30)),
            (dia(2026, 1, 1), dia(2026, 12, 31)),
        )
        .unwrap();
        assert_eq!(c.titulo_a, "01/01/25-30/06/25");
        assert_eq!(valores(&c, "Partidos"), par("1", "2"));
    }
}
