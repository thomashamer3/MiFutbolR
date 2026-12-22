//! Persistencia de tiendas (IMP-20).

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::error::DbError;
use crate::domain::tiendas::Tienda;

const COLUMNAS: &str = "id, nombre, tipo, url, telefono, instagram, productos, rango_precio,
    tiene_envio, favorito, notas, direccion, whatsapp, email, mercadopago, rating, created_at";

fn mapear(row: &Row<'_>) -> rusqlite::Result<Tienda> {
    Ok(Tienda {
        id: row.get(0)?,
        nombre: row.get(1)?,
        tipo: row.get(2)?,
        url: row.get(3)?,
        telefono: row.get(4)?,
        instagram: row.get(5)?,
        productos: row.get(6)?,
        rango_precio: row.get(7)?,
        tiene_envio: row.get(8)?,
        favorito: row.get(9)?,
        notas: row.get(10)?,
        direccion: row.get(11)?,
        whatsapp: row.get(12)?,
        email: row.get(13)?,
        mercadopago: row.get(14)?,
        rating: row.get(15)?,
        created_at: row.get(16)?,
    })
}

/// Lista tiendas (favoritas primero).
pub fn list(conn: &Connection) -> Result<Vec<Tienda>, DbError> {
    let mut stmt = conn.prepare(&format!(
        "SELECT {COLUMNAS} FROM tienda ORDER BY favorito DESC, nombre"
    ))?;
    let filas = stmt.query_map([], mapear)?;
    Ok(filas.collect::<Result<Vec<_>, _>>()?)
}

/// Obtiene una tienda.
pub fn get(conn: &Connection, id: i64) -> Result<Tienda, DbError> {
    conn.query_row(
        &format!("SELECT {COLUMNAS} FROM tienda WHERE id = ?1"),
        params![id],
        mapear,
    )
    .optional()?
    .ok_or(DbError::NotFound {
        entidad: "tienda",
        id,
    })
}

/// Inserta una tienda.
pub fn insert(conn: &Connection, tienda: &Tienda) -> Result<i64, DbError> {
    conn.execute(
        "INSERT INTO tienda (nombre, tipo, url, telefono, instagram, productos,
                             rango_precio, tiene_envio, favorito, notas, direccion,
                             whatsapp, email, mercadopago, rating)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
        params![
            tienda.nombre,
            tienda.tipo,
            tienda.url,
            tienda.telefono,
            tienda.instagram,
            tienda.productos,
            tienda.rango_precio,
            tienda.tiene_envio,
            tienda.favorito,
            tienda.notas,
            tienda.direccion,
            tienda.whatsapp,
            tienda.email,
            tienda.mercadopago,
            tienda.rating
        ],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Actualiza una tienda.
pub fn update(conn: &Connection, tienda: &Tienda) -> Result<(), DbError> {
    conn.execute(
        "UPDATE tienda SET nombre = ?1, tipo = ?2, url = ?3, telefono = ?4,
                instagram = ?5, productos = ?6, rango_precio = ?7,
                tiene_envio = ?8, favorito = ?9, notas = ?10, direccion = ?11,
                whatsapp = ?12, email = ?13, mercadopago = ?14, rating = ?15
          WHERE id = ?16",
        params![
            tienda.nombre,
            tienda.tipo,
            tienda.url,
            tienda.telefono,
            tienda.instagram,
            tienda.productos,
            tienda.rango_precio,
            tienda.tiene_envio,
            tienda.favorito,
            tienda.notas,
            tienda.direccion,
            tienda.whatsapp,
            tienda.email,
            tienda.mercadopago,
            tienda.rating,
            tienda.id
        ],
    )?;
    Ok(())
}

/// Borra una tienda.
pub fn delete(conn: &Connection, id: i64) -> Result<(), DbError> {
    conn.execute("DELETE FROM tienda WHERE id = ?1", params![id])?;
    Ok(())
}
