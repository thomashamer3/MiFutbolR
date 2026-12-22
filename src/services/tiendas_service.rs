//! Tiendas (IMP-20).

use rusqlite::Connection;
use thiserror::Error;

use crate::db::DbError;
use crate::db::tienda_repo;
use crate::domain::reporte::Reporte;
use crate::domain::tiendas::Tienda;

/// Error del servicio.
#[derive(Debug, Error)]
pub enum ServiceError {
    /// Persistencia.
    #[error(transparent)]
    Db(#[from] DbError),
    /// Validación.
    #[error("{0}")]
    Message(String),
}

/// Lista tiendas.
pub fn listar(conn: &Connection) -> Result<Vec<Tienda>, ServiceError> {
    Ok(tienda_repo::list(conn)?)
}

/// Crea una tienda.
pub fn crear(conn: &Connection, tienda: &Tienda) -> Result<i64, ServiceError> {
    validar(tienda)?;
    Ok(tienda_repo::insert(conn, tienda)?)
}

/// Actualiza una tienda.
pub fn actualizar(conn: &Connection, tienda: &Tienda) -> Result<(), ServiceError> {
    validar(tienda)?;
    tienda_repo::update(conn, tienda)?;
    Ok(())
}

/// Elimina una tienda.
pub fn eliminar(conn: &Connection, id: i64) -> Result<(), ServiceError> {
    tienda_repo::delete(conn, id)?;
    Ok(())
}

/// Ficha completa (`imprimir_fila_tienda` de C); omite los datos sin cargar.
#[must_use]
pub fn detalle(tienda: &Tienda) -> Reporte {
    let si_no = |valor| if valor { "Sí" } else { "No" };
    let mut r = Reporte::new(format!("Tienda: {}", tienda.nombre));
    let rating = if tienda.rating == 0 {
        String::new()
    } else {
        format!("{}/10", tienda.rating)
    };
    for (etiqueta, valor) in [
        ("Tipo", tienda.tipo.as_str()),
        ("URL", &tienda.url),
        ("Dirección", &tienda.direccion),
        ("Teléfono", &tienda.telefono),
        ("WhatsApp", &tienda.whatsapp),
        ("Instagram", &tienda.instagram),
        ("Email", &tienda.email),
        ("Productos", &tienda.productos),
        ("Rango de precio", &tienda.rango_precio),
        ("Envío", si_no(tienda.tiene_envio)),
        ("Mercado Pago", si_no(tienda.mercadopago)),
        ("Puntaje", &rating),
        ("Favorita", si_no(tienda.favorito)),
        ("Notas", &tienda.notas),
        ("Agregada", &tienda.created_at),
    ] {
        if !valor.is_empty() {
            r.linea(format!("{etiqueta}: {valor}"));
        }
    }
    r
}

fn validar(tienda: &Tienda) -> Result<(), ServiceError> {
    if tienda.nombre.trim().is_empty() {
        return Err(ServiceError::Message(
            "El nombre de la tienda es obligatorio".to_string(),
        ));
    }
    if !(0..=10).contains(&tienda.rating) {
        return Err(ServiceError::Message(
            "El puntaje de la tienda va de 0 a 10".to_string(),
        ));
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Database;

    fn tienda() -> Tienda {
        Tienda {
            id: 0,
            nombre: "Fútbol Total".to_string(),
            tipo: "física".to_string(),
            url: String::new(),
            direccion: "Mitre 10".to_string(),
            telefono: "123".to_string(),
            whatsapp: "456".to_string(),
            email: "a@b.c".to_string(),
            productos: "botines, Medias".to_string(),
            mercadopago: true,
            rating: 8,
            rango_precio: "$$".to_string(),
            tiene_envio: true,
            favorito: true,
            ..Tienda::default()
        }
    }

    #[test]
    fn crud_tiendas() {
        let db = Database::open_in_memory().unwrap();
        let id = crear(db.conn(), &tienda()).unwrap();
        let lista = listar(db.conn()).unwrap();
        assert_eq!(lista.len(), 1);
        assert!(!lista[0].created_at.is_empty());
        let guardada = Tienda {
            id: 0,
            created_at: String::new(),
            ..lista[0].clone()
        };
        assert_eq!(guardada, tienda());
        assert!(guardada.vende("Botines") && !guardada.vende("Pelotas"));
        assert_eq!(guardada.otros_productos(), "Medias");
        let mut editada = lista[0].clone();
        editada.nombre = "Otra".to_string();
        (editada.email, editada.rating, editada.mercadopago) = (String::new(), 0, false);
        actualizar(db.conn(), &editada).unwrap();
        assert_eq!(listar(db.conn()).unwrap()[0], editada);
        let ficha = detalle(&editada).texto();
        assert!(ficha.contains("Dirección: Mitre 10"), "{ficha}");
        assert!(
            !ficha.contains("Email") && !ficha.contains("Puntaje"),
            "{ficha}"
        );
        editada.rating = 11;
        assert!(actualizar(db.conn(), &editada).is_err());
        eliminar(db.conn(), id).unwrap();
        assert!(listar(db.conn()).unwrap().is_empty());
    }
}
