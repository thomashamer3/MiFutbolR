//! Contrato de sync v2 (`MiFutbolServidor/CONTRATO_SYNC.md`) contra los
//! fixtures golden del hub: compatibilidad, lápidas, LWW, conflictos y que
//! aplicar lo remoto nunca encole nada.

use mifutbol_rs::db::sync_repo::{self, Descarga, Entidad};
use mifutbol_rs::db::{Database, partido_repo};
use serde_json::{Value, json};

fn fixture(nombre: &str) -> Value {
    let texto = match nombre {
        "cancha" => include_str!("fixtures/sync_v2/cancha.json"),
        "camiseta" => include_str!("fixtures/sync_v2/camiseta.json"),
        "botin" => include_str!("fixtures/sync_v2/botin.json"),
        "partido" => include_str!("fixtures/sync_v2/partido.json"),
        "partido_min" => include_str!("fixtures/sync_v2/partido_min.json"),
        "partido_claves_extra" => include_str!("fixtures/sync_v2/partido_claves_extra.json"),
        "partido_lapida" => include_str!("fixtures/sync_v2/partido_lapida.json"),
        otro => panic!("fixture desconocido: {otro}"),
    };
    serde_json::from_str(texto).unwrap()
}

fn aplicar(db: &mut Database, entidad: Entidad, registro: &Value) -> Descarga {
    sync_repo::aplicar_pagina(db.conn_mut(), entidad, std::slice::from_ref(registro)).unwrap()[0]
}

/// Base con cancha, camiseta y botín de los fixtures ya aplicados.
fn base_con_entidades() -> Database {
    let mut db = Database::open_in_memory().unwrap();
    for (entidad, nombre) in [
        (Entidad::Cancha, "cancha"),
        (Entidad::Camiseta, "camiseta"),
        (Entidad::Botin, "botin"),
    ] {
        assert_eq!(
            aplicar(&mut db, entidad, &fixture(nombre)),
            Descarga::Importado
        );
    }
    db
}

fn uuid(registro: &Value) -> &str {
    registro["uuid"].as_str().unwrap()
}

fn contar(db: &Database, sql: &str) -> i64 {
    db.conn().query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn cada_fixture_vuelve_igual_al_serializar() {
    for (entidad, nombre) in [
        (Entidad::Cancha, "cancha"),
        (Entidad::Camiseta, "camiseta"),
        (Entidad::Botin, "botin"),
        (Entidad::Partido, "partido"),
        (Entidad::Partido, "partido_min"),
        (Entidad::Partido, "partido_claves_extra"),
    ] {
        let mut db = base_con_entidades();
        let f = fixture(nombre);
        if entidad == Entidad::Partido {
            assert_eq!(
                aplicar(&mut db, entidad, &f),
                Descarga::Importado,
                "{nombre}"
            );
        }
        let local = sync_repo::registro_local(db.conn(), entidad, uuid(&f))
            .unwrap()
            .unwrap();
        assert_eq!(local, f, "serializar(parsear({nombre})) != {nombre}");
    }
}

#[test]
fn sin_payload_preservado_se_escriben_las_mismas_claves_y_valores() {
    // Prueba el mapeo campo por campo: los fixtures completos usan valores
    // canónicos que R representa sin degradar.
    for (entidad, nombre) in [
        (Entidad::Cancha, "cancha"),
        (Entidad::Camiseta, "camiseta"),
        (Entidad::Botin, "botin"),
        (Entidad::Partido, "partido"),
    ] {
        let mut db = base_con_entidades();
        let f = fixture(nombre);
        if entidad == Entidad::Partido {
            aplicar(&mut db, entidad, &f);
        }
        db.conn()
            .execute(
                &format!(
                    "UPDATE {} SET sync_payload = NULL WHERE uuid = ?1",
                    entidad.tabla()
                ),
                [uuid(&f)],
            )
            .unwrap();
        let local = sync_repo::registro_local(db.conn(), entidad, uuid(&f))
            .unwrap()
            .unwrap();
        assert_eq!(local["payload"], f["payload"], "{nombre}");
    }
}

#[test]
fn partido_resuelve_relaciones_por_uuid_aunque_lleguen_despues() {
    let mut db = Database::open_in_memory().unwrap();
    let partido = fixture("partido");
    assert_eq!(
        aplicar(&mut db, Entidad::Partido, &partido),
        Descarga::Importado
    );
    // Sin la cancha todavía: relación pendiente en "Sin cancha", nunca por nombre.
    assert_eq!(
        contar(
            &db,
            "SELECT COUNT(*) FROM partido p JOIN cancha c ON c.id = p.cancha_id
              WHERE c.nombre = 'Sin cancha'"
        ),
        1
    );
    assert_eq!(
        contar(&db, "SELECT COUNT(*) FROM partido WHERE botin_id IS NULL"),
        1
    );
    // La relación pedida no se pierde al reserializar.
    let local = sync_repo::registro_local(db.conn(), Entidad::Partido, uuid(&partido))
        .unwrap()
        .unwrap();
    assert_eq!(local, partido);

    aplicar(&mut db, Entidad::Cancha, &fixture("cancha"));
    aplicar(&mut db, Entidad::Botin, &fixture("botin"));
    assert_eq!(
        contar(
            &db,
            "SELECT COUNT(*) FROM partido p JOIN cancha c ON c.id = p.cancha_id
              WHERE c.uuid = '0b7e3c1a-5d2f-4a8e-9c61-2f4d8a1b6e37'"
        ),
        1
    );
    assert_eq!(
        contar(
            &db,
            "SELECT COUNT(*) FROM partido WHERE botin_id IS NOT NULL"
        ),
        1
    );
    let (fecha, precio, clima, tags, favorito): (String, i64, i64, String, i64) = db
        .conn()
        .query_row(
            "SELECT fecha_hora, precio_centavos, clima, tags,
                    (SELECT favorito FROM partido_meta WHERE partido_id = partido.id)
               FROM partido",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
        )
        .unwrap();
    assert_eq!(fecha, "2026-11-22 21:30:00", "hora local, sin pasar a UTC");
    assert_eq!(precio, 650_000, "centavos, sin división");
    assert_eq!(clima, 10, "lluvia_moderada");
    assert_eq!(tags, "final,remontada");
    assert_eq!(favorito, 1);
    assert_eq!(
        contar(&db, "SELECT COUNT(*) FROM partido_tag"),
        2,
        "las etiquetas también en partido_tag"
    );
}

#[test]
fn aplicar_lo_remoto_no_encola_nada_ni_entra_al_deshacer() {
    let mut db = base_con_entidades();
    for nombre in [
        "partido",
        "partido_min",
        "partido_claves_extra",
        "partido_lapida",
    ] {
        aplicar(&mut db, Entidad::Partido, &fixture(nombre));
    }
    assert_eq!(contar(&db, "SELECT COUNT(*) FROM sync_dirty"), 0);
    assert_eq!(sync_repo::contar_pendientes(db.conn()).unwrap(), 0);
    assert_eq!(contar(&db, "SELECT COUNT(*) FROM undo_historial"), 0);
    // Y preparar no los encola: ya tienen sync_base.
    sync_repo::preparar(db.conn_mut()).unwrap();
    assert_eq!(sync_repo::contar_pendientes(db.conn()).unwrap(), 0);
}

#[test]
fn la_lapida_borra_el_partido_y_desactiva_lo_que_tiene_fk() {
    let mut db = base_con_entidades();
    aplicar(&mut db, Entidad::Partido, &fixture("partido"));
    let camiseta = fixture("camiseta");
    let lapida_camiseta = json!({
        "uuid": uuid(&camiseta), "deleted": true,
        "updated_at_client": "2026-11-24T08:00:00.000Z", "schema_version": 2, "payload": {}
    });
    // La usa un partido: no se puede borrar, se desactiva.
    assert_eq!(
        aplicar(&mut db, Entidad::Camiseta, &lapida_camiseta),
        Descarga::Eliminado
    );
    let (activa, payload): (i64, String) = db
        .conn()
        .query_row(
            "SELECT activa, sync_payload FROM camiseta WHERE uuid = ?1",
            [uuid(&camiseta)],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!((activa, payload.as_str()), (0, "{}"));

    assert_eq!(
        aplicar(&mut db, Entidad::Partido, &fixture("partido_lapida")),
        Descarga::Eliminado
    );
    assert_eq!(contar(&db, "SELECT COUNT(*) FROM partido"), 0);
    // Una lápida de algo que no existe no hace nada.
    assert_eq!(
        aplicar(&mut db, Entidad::Partido, &fixture("partido_lapida")),
        Descarga::Omitido
    );
    assert_eq!(contar(&db, "SELECT COUNT(*) FROM sync_dirty"), 0);
}

#[test]
fn borrado_local_sube_la_lapida_del_contrato() {
    let mut db = base_con_entidades();
    aplicar(&mut db, Entidad::Partido, &fixture("partido"));
    let id = contar(&db, "SELECT id FROM partido");
    partido_repo::delete(db.conn_mut(), id).unwrap();
    let lapida = fixture("partido_lapida");
    db.conn()
        .execute(
            "UPDATE sync_dirty SET creado_en = ?1 WHERE operacion = 'eliminar'",
            [lapida["updated_at_client"].as_str().unwrap()],
        )
        .unwrap();
    let subida = sync_repo::subida(db.conn(), Entidad::Partido, uuid(&lapida))
        .unwrap()
        .unwrap();
    assert_eq!(subida.cuerpo, lapida);
    assert_eq!(
        subida.sync_base.as_deref(),
        fixture("partido")["updated_at_client"].as_str(),
        "la lápida local recuerda la base para detectar conflictos"
    );
}

#[test]
fn lww_gana_el_mas_nuevo_y_se_ignoran_el_viejo_y_el_eco() {
    let mut db = Database::open_in_memory().unwrap();
    let mut camiseta = fixture("camiseta");
    aplicar(&mut db, Entidad::Camiseta, &camiseta);
    let nombre = |db: &Database| -> String {
        db.conn()
            .query_row("SELECT nombre FROM camiseta", [], |r| r.get(0))
            .unwrap()
    };
    // Eco: la misma versión.
    assert_eq!(
        aplicar(&mut db, Entidad::Camiseta, &camiseta),
        Descarga::Omitido
    );
    // Más viejo: se ignora.
    camiseta["payload"]["nombre"] = json!("Vieja");
    camiseta["updated_at_client"] = json!("2026-01-01T00:00:00.000Z");
    assert_eq!(
        aplicar(&mut db, Entidad::Camiseta, &camiseta),
        Descarga::Omitido
    );
    assert_eq!(nombre(&db), "Boca Juniors 2025 Titular");
    // Más nuevo: gana.
    camiseta["payload"]["nombre"] = json!("Nueva");
    camiseta["updated_at_client"] = json!("2026-12-01T00:00:00.000Z");
    assert_eq!(
        aplicar(&mut db, Entidad::Camiseta, &camiseta),
        Descarga::Importado
    );
    assert_eq!(nombre(&db), "Nueva");
    let base: String = db
        .conn()
        .query_row("SELECT sync_base FROM camiseta", [], |r| r.get(0))
        .unwrap();
    assert_eq!(base, "2026-12-01T00:00:00.000Z");
    assert_eq!(sync_repo::contar_pendientes(db.conn()).unwrap(), 0);
}

#[test]
fn pendiente_local_y_remoto_distinto_de_la_base_es_conflicto() {
    let mut db = Database::open_in_memory().unwrap();
    let mut botin = fixture("botin");
    aplicar(&mut db, Entidad::Botin, &botin);
    db.conn()
        .execute("UPDATE botin SET marca = 'Local'", [])
        .unwrap();
    assert_eq!(sync_repo::contar_pendientes(db.conn()).unwrap(), 1);
    // El servidor no cambió desde la base: no hay conflicto.
    assert_eq!(aplicar(&mut db, Entidad::Botin, &botin), Descarga::Omitido);
    botin["payload"]["marca"] = json!("Remota");
    botin["updated_at_client"] = json!("2026-11-24T00:00:00.000Z");
    assert_eq!(
        aplicar(&mut db, Entidad::Botin, &botin),
        Descarga::Conflicto
    );
    assert_eq!(sync_repo::contar_conflictos(db.conn()).unwrap(), 1);
    let marca: String = db
        .conn()
        .query_row("SELECT marca FROM botin", [], |r| r.get(0))
        .unwrap();
    assert_eq!(marca, "Local", "la fila local no se toca");
    let conflicto = sync_repo::primer_conflicto(db.conn()).unwrap().unwrap();
    assert_eq!(conflicto.entidad, Entidad::Botin);
    assert_eq!(conflicto.local["payload"]["marca"], "Local");

    // Gana lo local: la base pasa a ser la remota y el cambio sigue pendiente.
    sync_repo::resolver_con_local(db.conn_mut(), &conflicto).unwrap();
    let subida = sync_repo::subida(db.conn(), Entidad::Botin, uuid(&botin))
        .unwrap()
        .unwrap();
    assert_eq!(
        subida.sync_base.as_deref(),
        Some("2026-11-24T00:00:00.000Z")
    );
    assert!(subida.cuerpo["updated_at_client"].as_str().unwrap() > "2026-11-24T00:00:00.000Z");
    assert_eq!(subida.cuerpo["payload"]["marca"], "Local");
    assert!(!subida.omitir);
    assert_eq!(sync_repo::contar_conflictos(db.conn()).unwrap(), 0);
}

#[test]
fn registro_invalido_se_saltea_y_el_cursor_avanza() {
    let mut db = Database::open_in_memory().unwrap();
    let mut sin_goles = fixture("partido_min");
    sin_goles["payload"]
        .as_object_mut()
        .unwrap()
        .remove("goles");
    sin_goles["id"] = json!("abc");
    sin_goles["updated"] = json!("2026-11-25 10:00:00.000Z");
    let resultado =
        sync_repo::aplicar_pagina(db.conn_mut(), Entidad::Partido, &[sin_goles]).unwrap();
    assert_eq!(resultado, vec![Descarga::Rechazado]);
    assert_eq!(contar(&db, "SELECT COUNT(*) FROM partido"), 0);
    assert_eq!(
        sync_repo::cursor(db.conn(), Entidad::Partido).unwrap(),
        ("2026-11-25 10:00:00.000Z".to_string(), "abc".to_string())
    );
}
