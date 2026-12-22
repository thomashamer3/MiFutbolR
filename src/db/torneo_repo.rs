//! Persistencia de torneos (IMP-11).

use rusqlite::{Connection, OptionalExtension, params};

use super::error::DbError;
use crate::domain::torneos::{
    HistorialEquipo, JugadorTorneo, PartidoTorneoRow, StandingRow, TipoTorneo, Torneo, TorneoEquipo,
};

/// Lista los torneos.
pub fn list(conn: &Connection) -> Result<Vec<Torneo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT id, nombre, tipo_torneo, cantidad_equipos, fase_actual
           FROM torneo ORDER BY id DESC",
    )?;
    let filas = stmt.query_map([], |row| {
        Ok(Torneo {
            id: row.get(0)?,
            nombre: row.get(1)?,
            tipo: TipoTorneo::from_i64(row.get(2)?),
            cantidad_equipos: row.get(3)?,
            fase_actual: row.get(4)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Obtiene un torneo.
pub fn get(conn: &Connection, id: i64) -> Result<Torneo, DbError> {
    conn.query_row(
        "SELECT id, nombre, tipo_torneo, cantidad_equipos, fase_actual
           FROM torneo WHERE id = ?1",
        params![id],
        |row| {
            Ok(Torneo {
                id: row.get(0)?,
                nombre: row.get(1)?,
                tipo: TipoTorneo::from_i64(row.get(2)?),
                cantidad_equipos: row.get(3)?,
                fase_actual: row.get(4)?,
            })
        },
    )
    .optional()?
    .ok_or(DbError::NotFound {
        entidad: "torneo",
        id,
    })
}

/// Crea un torneo y devuelve su id.
pub fn insert(conn: &Connection, nombre: &str, tipo: TipoTorneo) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO torneo (nombre, tipo_torneo) VALUES (?1, ?2)",
        params![nombre, tipo.as_i64()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Actualiza nombre y tipo.
pub fn update(conn: &Connection, id: i64, nombre: &str, tipo: TipoTorneo) -> Result<(), DbError> {
    conn.execute(
        "UPDATE torneo SET nombre = ?1, tipo_torneo = ?2 WHERE id = ?3",
        params![nombre, tipo.as_i64(), id],
    )?;
    Ok(())
}

/// Borra un torneo (el fixture y las asociaciones caen por cascada).
pub fn delete(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM torneo WHERE id = ?1", params![id])?;
    Ok(())
}

/// Equipos asociados.
pub fn equipos(conn: &Connection, torneo_id: i64) -> Result<Vec<TorneoEquipo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT e.id, e.nombre
           FROM equipo_torneo et JOIN equipo e ON e.id = et.equipo_id
          WHERE et.torneo_id = ?1
          ORDER BY e.nombre",
    )?;
    let filas = stmt.query_map(params![torneo_id], |row| {
        Ok(TorneoEquipo {
            id: row.get(0)?,
            nombre: row.get(1)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Asocia todos los equipos activos que aún no estén en el torneo.
pub fn asociar_todos(conn: &Connection, torneo_id: i64) -> Result<usize, DbError> {
    let nuevos = conn.execute(
        "INSERT OR IGNORE INTO equipo_torneo (torneo_id, equipo_id)
         SELECT ?1, id FROM equipo WHERE activa = 1",
        params![torneo_id],
    )?;
    actualizar_cantidad(conn, torneo_id)?;
    Ok(nuevos)
}

/// Deja en el torneo exactamente los equipos de `ids`. Devuelve `false`, sin
/// cambiar nada, si alguno de los que saldrían ya jugó; los partidos pendientes
/// de los que salen se borran.
pub fn fijar_equipos(conn: &Connection, torneo_id: i64, ids: &[i64]) -> Result<bool, DbError> {
    for equipo in equipos(conn, torneo_id)? {
        if ids.contains(&equipo.id) {
            continue;
        }
        let jugo: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM partido_torneo
              WHERE torneo_id = ?1 AND ?2 IN (equipo1_id, equipo2_id) AND estado = 'Jugado')",
            params![torneo_id, equipo.id],
            |row| row.get(0),
        )?;
        if jugo {
            return Ok(false);
        }
        conn.execute(
            "DELETE FROM partido_torneo WHERE torneo_id = ?1 AND ?2 IN (equipo1_id, equipo2_id)",
            params![torneo_id, equipo.id],
        )?;
        conn.execute(
            "DELETE FROM equipo_torneo WHERE torneo_id = ?1 AND equipo_id = ?2",
            params![torneo_id, equipo.id],
        )?;
    }
    for id in ids {
        conn.execute(
            "INSERT OR IGNORE INTO equipo_torneo (torneo_id, equipo_id) VALUES (?1, ?2)",
            params![torneo_id, id],
        )?;
    }
    actualizar_cantidad(conn, torneo_id)?;
    Ok(true)
}

/// Equipo con ese nombre sin distinguir mayúsculas: primero el que ya está en el
/// torneo, después los activos.
pub fn equipo_por_nombre(
    conn: &Connection,
    torneo_id: i64,
    nombre: &str,
) -> Result<Option<i64>, DbError> {
    // `COLLATE NOCASE` solo entiende ASCII: «ÑUBLO» y «ñublo» se comparan aquí.
    let buscado = nombre.to_lowercase();
    let mut stmt = conn.prepare(
        "SELECT e.id, e.nombre FROM equipo e
           LEFT JOIN equipo_torneo et ON et.equipo_id = e.id AND et.torneo_id = ?1
          ORDER BY et.torneo_id IS NULL, e.activa DESC, e.id",
    )?;
    let mut filas = stmt.query(params![torneo_id])?;
    while let Some(fila) = filas.next()? {
        if fila.get::<_, String>(1)?.trim().to_lowercase() == buscado {
            return Ok(Some(fila.get(0)?));
        }
    }
    Ok(None)
}

/// Crea un equipo solo con su nombre (`equipo_torneo_nombre` de C). Queda
/// inactivo para que no entre en otros torneos ni en la simulación.
pub fn crear_equipo_por_nombre(conn: &Connection, nombre: &str) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO equipo (nombre, activa) VALUES (?1, 0)",
        params![nombre],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Totales de los jugadores en el torneo, goleadores primero.
pub fn jugadores(conn: &Connection, torneo_id: i64) -> Result<Vec<JugadorTorneo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT j.id, j.nombre, e.nombre, IFNULL(tj.goles, 0), IFNULL(tj.asistencias, 0),
                IFNULL(tj.amarillas, 0), IFNULL(tj.rojas, 0), IFNULL(tj.minutos, 0)
           FROM jugador j
           JOIN equipo e ON e.id = j.equipo_id
           LEFT JOIN torneo_jugador tj ON tj.jugador_id = j.id AND tj.torneo_id = ?1
          WHERE tj.torneo_id IS NOT NULL
             OR j.equipo_id IN (SELECT equipo_id FROM equipo_torneo WHERE torneo_id = ?1)
          ORDER BY 4 DESC, 5 DESC, j.nombre, j.id",
    )?;
    let filas = stmt.query_map(params![torneo_id], |row| {
        Ok(JugadorTorneo {
            jugador_id: row.get(0)?,
            jugador: row.get(1)?,
            equipo: row.get(2)?,
            goles: row.get(3)?,
            asistencias: row.get(4)?,
            amarillas: row.get(5)?,
            rojas: row.get(6)?,
            minutos: row.get(7)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Guarda los totales de un jugador en el torneo.
pub fn guardar_jugador(
    conn: &Connection,
    torneo_id: i64,
    j: &JugadorTorneo,
) -> Result<(), DbError> {
    conn.execute(
        "INSERT OR REPLACE INTO torneo_jugador
            (torneo_id, jugador_id, goles, asistencias, amarillas, rojas, minutos)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            torneo_id,
            j.jugador_id,
            j.goles,
            j.asistencias,
            j.amarillas,
            j.rojas,
            j.minutos
        ],
    )?;
    Ok(())
}

/// Recalcula la cantidad de equipos del torneo.
pub fn actualizar_cantidad(conn: &Connection, torneo_id: i64) -> Result<(), DbError> {
    conn.execute(
        "UPDATE torneo
            SET cantidad_equipos = (SELECT COUNT(*) FROM equipo_torneo WHERE torneo_id = ?1)
          WHERE id = ?1",
        params![torneo_id],
    )?;
    Ok(())
}

/// Fixture del torneo.
pub fn partidos(conn: &Connection, torneo_id: i64) -> Result<Vec<PartidoTorneoRow>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT pt.id, pt.equipo1_id, e1.nombre, pt.equipo2_id, e2.nombre,
                pt.goles_equipo1, pt.goles_equipo2,
                IFNULL(pt.estado, 'Pendiente'), pt.fase
           FROM partido_torneo pt
           JOIN equipo e1 ON e1.id = pt.equipo1_id
           JOIN equipo e2 ON e2.id = pt.equipo2_id
          WHERE pt.torneo_id = ?1
          ORDER BY pt.id",
    )?;
    let filas = stmt.query_map(params![torneo_id], |row| {
        Ok(PartidoTorneoRow {
            id: row.get(0)?,
            local_id: row.get(1)?,
            local: row.get(2)?,
            visitante_id: row.get(3)?,
            visitante: row.get(4)?,
            goles_local: row.get(5)?,
            goles_visitante: row.get(6)?,
            estado: row.get(7)?,
            fase: row.get(8)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Partido a crear: local, visitante y fase.
pub type Cruce = (i64, i64, String);

/// Reemplaza el fixture (borra el actual e inserta el nuevo) en una transacción.
pub fn reemplazar_fixture(
    conn: &Connection,
    torneo_id: i64,
    partidos: &[Cruce],
    fase: &str,
) -> Result<usize, DbError> {
    let tx = conn.unchecked_transaction()?;
    borrar_fixture(&tx, torneo_id)?;
    agregar_partidos(&tx, torneo_id, partidos, fase)?;
    tx.commit()?;
    Ok(partidos.len())
}

/// Borra todos los partidos del torneo.
pub fn borrar_fixture(conn: &Connection, torneo_id: i64) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM partido_torneo WHERE torneo_id = ?1",
        params![torneo_id],
    )?;
    Ok(())
}

/// Borra un partido del fixture.
pub fn borrar_partido(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM partido_torneo WHERE id = ?1", params![id])?;
    Ok(())
}

/// Suma partidos pendientes al fixture y deja el torneo en `fase`.
pub fn agregar_partidos(
    conn: &Connection,
    torneo_id: i64,
    partidos: &[Cruce],
    fase: &str,
) -> Result<(), DbError> {
    let mut stmt = conn.prepare(
        "INSERT INTO partido_torneo (torneo_id, equipo1_id, equipo2_id, estado, fase)
         VALUES (?1, ?2, ?3, 'Pendiente', ?4)",
    )?;
    for (local, visitante, fase) in partidos {
        stmt.execute(params![torneo_id, local, visitante, fase])?;
    }
    conn.execute(
        "UPDATE torneo SET fase_actual = ?2 WHERE id = ?1",
        params![torneo_id, fase],
    )?;
    Ok(())
}

/// Torneo al que pertenece un partido del fixture.
pub fn torneo_de_partido(conn: &Connection, partido_id: i64) -> Result<i64, DbError> {
    conn.query_row(
        "SELECT torneo_id FROM partido_torneo WHERE id = ?1",
        params![partido_id],
        |row| row.get(0),
    )
    .optional()?
    .ok_or(DbError::NotFound {
        entidad: "partido_torneo",
        id: partido_id,
    })
}

/// Registra el resultado de un partido del fixture.
pub fn registrar_resultado(
    conn: &Connection,
    partido_id: i64,
    goles_local: i64,
    goles_visitante: i64,
) -> Result<(), DbError> {
    conn.execute(
        "UPDATE partido_torneo
            SET goles_equipo1 = ?1, goles_equipo2 = ?2, estado = 'Jugado',
                fecha = COALESCE(fecha, date('now', 'localtime'))
          WHERE id = ?3",
        params![goles_local, goles_visitante, partido_id],
    )?;
    Ok(())
}

/// Obtiene un partido del fixture.
pub fn get_partido(conn: &Connection, id: i64) -> Result<(String, String, i64, i64), DbError> {
    conn.query_row(
        "SELECT e1.nombre, e2.nombre, pt.goles_equipo1, pt.goles_equipo2
           FROM partido_torneo pt
           JOIN equipo e1 ON e1.id = pt.equipo1_id
           JOIN equipo e2 ON e2.id = pt.equipo2_id
          WHERE pt.id = ?1",
        params![id],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
    )
    .optional()?
    .ok_or(DbError::NotFound {
        entidad: "partido_torneo",
        id,
    })
}

/// Guarda la tabla final (en orden) en `equipo_historial` y cambia la fase, en
/// una transacción: reemplaza el historial previo del mismo torneo.
pub fn finalizar(
    conn: &Connection,
    torneo_id: i64,
    tabla: &[StandingRow],
    fase: &str,
) -> Result<(), DbError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "DELETE FROM equipo_historial WHERE torneo_id = ?1",
        params![torneo_id],
    )?;
    for (pos, f) in (1_i64..).zip(tabla) {
        tx.execute(
            "INSERT INTO equipo_historial (equipo_id, torneo_id, posicion_final, partidos_jugados,
                    partidos_ganados, partidos_empatados, partidos_perdidos, goles_favor,
                    goles_contra, fecha_fin)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, date('now', 'localtime'))",
            params![
                f.equipo_id,
                torneo_id,
                pos,
                f.pj,
                f.pg,
                f.pe,
                f.pp,
                f.gf,
                f.gc
            ],
        )?;
    }
    tx.execute(
        "UPDATE equipo_historial SET (mejor_goleador, goles_mejor_goleador) =
            (SELECT j.nombre, tj.goles FROM torneo_jugador tj JOIN jugador j ON j.id = tj.jugador_id
              WHERE tj.torneo_id = ?1 AND j.equipo_id = equipo_historial.equipo_id AND tj.goles > 0
              ORDER BY tj.goles DESC, j.nombre LIMIT 1)
          WHERE torneo_id = ?1 AND EXISTS
            (SELECT 1 FROM torneo_jugador tj JOIN jugador j ON j.id = tj.jugador_id
              WHERE tj.torneo_id = ?1 AND j.equipo_id = equipo_historial.equipo_id AND tj.goles > 0)",
        params![torneo_id],
    )?;
    tx.execute(
        "UPDATE torneo SET fase_actual = ?2 WHERE id = ?1",
        params![torneo_id, fase],
    )?;
    tx.commit()?;
    Ok(())
}

/// Historial (todos los torneos finalizados) de los equipos asociados al torneo.
pub fn historial(conn: &Connection, torneo_id: i64) -> Result<Vec<HistorialEquipo>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT e.nombre, t.nombre, COALESCE(eh.posicion_final, 0), eh.partidos_jugados,
                eh.partidos_ganados, eh.partidos_empatados, eh.partidos_perdidos,
                eh.goles_favor, eh.goles_contra
           FROM equipo_historial eh
           JOIN equipo e ON e.id = eh.equipo_id
           JOIN torneo t ON t.id = eh.torneo_id
          WHERE eh.equipo_id IN (SELECT equipo_id FROM equipo_torneo WHERE torneo_id = ?1)
          ORDER BY e.nombre, eh.id DESC",
    )?;
    let filas = stmt.query_map(params![torneo_id], |row| {
        Ok(HistorialEquipo {
            equipo: row.get(0)?,
            torneo: row.get(1)?,
            posicion: row.get(2)?,
            pj: row.get(3)?,
            pg: row.get(4)?,
            pe: row.get(5)?,
            pp: row.get(6)?,
            gf: row.get(7)?,
            gc: row.get(8)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}
