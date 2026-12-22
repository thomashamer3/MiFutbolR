//! Agregados para el comparador (IMP-14).

use rusqlite::{Connection, params};

use super::error::DbError;
use crate::domain::comparador::{AgregadoComparacion, AgregadoTorneo, OpcionComparador};

/// Camisetas disponibles.
pub fn camisetas(conn: &Connection) -> Result<Vec<OpcionComparador>, DbError> {
    let mut stmt = conn.prepare("SELECT id, nombre FROM camiseta ORDER BY nombre")?;
    let filas = stmt.query_map([], |row| {
        Ok(OpcionComparador {
            id: row.get(0)?,
            nombre: row.get(1)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Canchas disponibles.
pub fn canchas(conn: &Connection) -> Result<Vec<OpcionComparador>, DbError> {
    let mut stmt = conn.prepare("SELECT id, nombre FROM cancha ORDER BY nombre")?;
    let filas = stmt.query_map([], |row| {
        Ok(OpcionComparador {
            id: row.get(0)?,
            nombre: row.get(1)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Agregado de una camiseta.
pub fn agregado_camiseta(conn: &Connection, id: i64) -> Result<AgregadoComparacion, DbError> {
    conn.query_row(
        "SELECT c.nombre, COUNT(p.id), COALESCE(SUM(p.goles), 0),
                COALESCE(SUM(p.asistencias), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 2 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 3 THEN 1 ELSE 0 END), 0),
                COALESCE(AVG(p.rendimiento_general), 0.0)
           FROM camiseta c LEFT JOIN partido p ON p.camiseta_id = c.id
          WHERE c.id = ?1
          GROUP BY c.id",
        params![id],
        |row| {
            Ok(AgregadoComparacion {
                nombre: row.get(0)?,
                partidos: row.get(1)?,
                goles: row.get(2)?,
                asistencias: row.get(3)?,
                victorias: row.get(4)?,
                empates: row.get(5)?,
                derrotas: row.get(6)?,
                rendimiento: row.get(7)?,
            })
        },
    )
    .map_err(DbError::from)
}

/// Agregado de una cancha.
pub fn agregado_cancha(conn: &Connection, id: i64) -> Result<AgregadoComparacion, DbError> {
    conn.query_row(
        "SELECT c.nombre, COUNT(p.id), COALESCE(SUM(p.goles), 0),
                COALESCE(SUM(p.asistencias), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 1 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 2 THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN p.resultado = 3 THEN 1 ELSE 0 END), 0),
                COALESCE(AVG(p.rendimiento_general), 0.0)
           FROM cancha c LEFT JOIN partido p ON p.cancha_id = c.id
          WHERE c.id = ?1
          GROUP BY c.id",
        params![id],
        |row| {
            Ok(AgregadoComparacion {
                nombre: row.get(0)?,
                partidos: row.get(1)?,
                goles: row.get(2)?,
                asistencias: row.get(3)?,
                victorias: row.get(4)?,
                empates: row.get(5)?,
                derrotas: row.get(6)?,
                rendimiento: row.get(7)?,
            })
        },
    )
    .map_err(DbError::from)
}

/// Torneos disponibles.
pub fn torneos(conn: &Connection) -> Result<Vec<OpcionComparador>, DbError> {
    let mut stmt = conn.prepare("SELECT id, nombre FROM torneo ORDER BY nombre")?;
    let filas = stmt.query_map([], |row| {
        Ok(OpcionComparador {
            id: row.get(0)?,
            nombre: row.get(1)?,
        })
    })?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Totales de un torneo.
pub fn agregado_torneo(conn: &Connection, id: i64) -> Result<AgregadoTorneo, DbError> {
    Ok(conn.query_row(
        "SELECT t.nombre, (SELECT COUNT(*) FROM equipo_torneo WHERE torneo_id = t.id),
                COUNT(pt.id), IFNULL(SUM(pt.goles_equipo1 + pt.goles_equipo2), 0),
                IFNULL(SUM(pt.goles_equipo1 = pt.goles_equipo2), 0)
           FROM torneo t
           LEFT JOIN partido_torneo pt ON pt.torneo_id = t.id AND pt.estado = 'Jugado'
          WHERE t.id = ?1 GROUP BY t.id",
        params![id],
        |row| {
            Ok(AgregadoTorneo {
                nombre: row.get(0)?,
                equipos: row.get(1)?,
                partidos: row.get(2)?,
                goles: row.get(3)?,
                empates: row.get(4)?,
            })
        },
    )?)
}

/// Climas y días que tienen partidos: `(columna es el clima, código)`.
pub fn condiciones(conn: &Connection) -> Result<Vec<(bool, i64)>, DbError> {
    let mut stmt = conn.prepare(
        "SELECT 1, clima FROM partido WHERE clima > 0 UNION SELECT 0, dia FROM partido
          ORDER BY 1 DESC, 2",
    )?;
    let filas = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Partidos a sumar en `agregado_partidos`.
#[derive(Debug, Clone, Copy)]
pub enum Filtro<'a> {
    /// Con ese código de clima.
    Clima(i64),
    /// De ese día de la semana (domingo = 0).
    Dia(i64),
    /// Entre dos fechas `AAAA-MM-DD`, ambas incluidas.
    Periodo(&'a str, &'a str),
}

/// Agregado de los partidos que cumplen el filtro.
pub fn agregado_partidos(
    conn: &Connection,
    nombre: String,
    filtro: Filtro<'_>,
) -> Result<AgregadoComparacion, DbError> {
    let (condicion, a, b) = match filtro {
        Filtro::Clima(codigo) => ("clima = ?1 AND ?2 = ''", codigo.to_string(), ""),
        Filtro::Dia(codigo) => ("dia = ?1 AND ?2 = ''", codigo.to_string(), ""),
        Filtro::Periodo(desde, hasta) => (
            "substr(fecha_hora, 1, 10) BETWEEN ?1 AND ?2",
            desde.to_string(),
            hasta,
        ),
    };
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(*), IFNULL(SUM(goles), 0), IFNULL(SUM(asistencias), 0),
                    IFNULL(SUM(resultado = 1), 0), IFNULL(SUM(resultado = 2), 0),
                    IFNULL(SUM(resultado = 3), 0), IFNULL(AVG(rendimiento_general), 0.0)
               FROM partido WHERE {condicion}"
        ),
        params![a, b],
        |row| {
            Ok(AgregadoComparacion {
                nombre,
                partidos: row.get(0)?,
                goles: row.get(1)?,
                asistencias: row.get(2)?,
                victorias: row.get(3)?,
                empates: row.get(4)?,
                derrotas: row.get(5)?,
                rendimiento: row.get(6)?,
            })
        },
    )?)
}
