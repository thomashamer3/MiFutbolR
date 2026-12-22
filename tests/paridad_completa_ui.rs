//! Funciones de MiFutbolC agregadas tras la auditoría de paridad de diciembre de 2026.

mod common;

use common::*;
use crossterm::event::KeyCode;
use mifutbol_rs::app::{App, Modal, Module, Screen};
use std::time::Duration;

/// Cambia un campo del formulario abierto.
fn poner(app: &mut App, clave: &str, valor: &str) {
    let form = app.form.as_mut().expect("formulario abierto");
    let campo = form
        .fields
        .iter_mut()
        .find(|campo| campo.key == clave)
        .unwrap_or_else(|| panic!("falta el campo {clave}"));
    campo.value = valor.to_string();
}

#[test]
fn tienda_guarda_contacto_productos_y_puntaje() {
    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Tiendas);
    press(&mut app, KeyCode::Char('n'));
    for (clave, valor) in [
        ("nombre", "Sur"),
        ("direccion", "Mitre 10"),
        ("whatsapp", "11 5555"),
        ("email", "sur@tienda.com"),
        ("vende_botines", "Sí"),
        ("productos", "Medias"),
        ("mercadopago", "Sí"),
        ("rating", "8"),
    ] {
        poner(&mut app, clave, valor);
    }
    press_ctrl(&mut app, 's');
    assert_eq!(app.current_screen(), Screen::TiendasList, "{:?}", app.modal);
    assert_eq!(app.tiendas[0].productos, "Botines, Medias");
    assert!(render_con(&mut app, 120, 30).contains("8/10"));

    press(&mut app, KeyCode::Enter);
    let texto = render_con(&mut app, 120, 30);
    for esperado in ["Mitre 10", "11 5555", "sur@tienda.com", "Mercado Pago: Sí"] {
        assert!(texto.contains(esperado), "falta {esperado}: {texto}");
    }
}

#[test]
fn ajustes_guarda_acento_y_copia_programada_y_repara_la_base() {
    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Ajustes);
    poner(&mut app, "acento", "2");
    poner(&mut app, "copia_horas", "6");
    press_ctrl(&mut app, 's');
    let guardados = app.db.settings().unwrap();
    assert_eq!((guardados.acento, guardados.copia_horas), (2, 6));
    assert!(render_con(&mut app, 120, 34).contains("MiFutbol"));

    abrir_opcion(&mut app, Module::Ajustes);
    press_ctrl(&mut app, 'k');
    press(&mut app, KeyCode::Char('s'));
    match &app.modal {
        Some(Modal::Info(texto)) => {
            assert!(texto.contains("Índices reconstruidos"), "{texto}");
            assert!(texto.contains("_pre_reparar"), "{texto}");
        }
        otro => panic!("modal inesperado: {otro:?}"),
    }
}

#[cfg(windows)]
#[test]
fn una_version_nueva_con_instalador_pide_confirmacion() {
    use std::io::{BufRead, BufReader, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let json = format!(
        r#"{{"tag_name":"v99.0.0","html_url":"https://example.invalid/r","assets":[{{"name":"S.exe","digest":"sha256:b221d9dbb083a7f33428d7c2a3c3198ae925614d70210e28716ccaa7cd4ddb79","browser_download_url":"{base}/S.exe"}}]}}"#
    );
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut lector = BufReader::new(stream.try_clone().unwrap());
            let mut pedido = String::new();
            lector.read_line(&mut pedido).unwrap();
            let mut linea = String::new();
            while lector.read_line(&mut linea).unwrap() > 2 {
                linea.clear();
            }
            let cuerpo = if pedido.contains("S.exe") {
                "hola"
            } else {
                &json
            };
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{cuerpo}",
                cuerpo.len()
            )
            .unwrap();
        }
    });

    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Ajustes);
    app.url_actualizaciones = Some(format!("{base}/latest"));
    press_ctrl(&mut app, 'u');
    assert!(app.esperar_actualizacion(Duration::from_secs(10)));
    assert!(
        matches!(app.modal, Some(Modal::Confirm { .. })),
        "{:?}",
        app.modal
    );
    assert!(!app.paths.data_dir.join("MiFutbolR-Setup.exe").exists());
    press(&mut app, KeyCode::Char('s'));
    let limite = std::time::Instant::now() + Duration::from_secs(10);
    while !app.tick_descarga() {
        assert!(std::time::Instant::now() < limite, "la descarga no terminó");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(
        app.status.contains("Instalador verificado"),
        "{:?}",
        app.modal
    );
    assert!(app.paths.data_dir.join("MiFutbolR-Setup.exe").is_file());
}

#[test]
fn copa_con_equipos_por_nombre_estadisticas_y_campeon() {
    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Torneos);
    press(&mut app, KeyCode::Char('n'));
    poner(&mut app, "nombre", "Copa Sur");
    poner(&mut app, "tipo", "2");
    press_ctrl(&mut app, 's');
    assert!(matches!(app.current_screen(), Screen::TorneoDetail(_)));

    press(&mut app, KeyCode::Char('i'));
    poner(&mut app, "equipos", "Rojo; Azul; Verde");
    press_ctrl(&mut app, 's');
    assert_eq!(app.torneo_detail.as_ref().unwrap().equipos.len(), 3);

    press(&mut app, KeyCode::Char('g'));
    press(&mut app, KeyCode::Enter);
    let texto = render_con(&mut app, 140, 30);
    assert!(texto.contains("Semifinal"), "{texto}");

    for esperado in ["Siguiente ronda: Final", "Campeón"] {
        let pendiente = app
            .torneo_detail
            .as_ref()
            .unwrap()
            .partidos
            .iter()
            .position(|p| !p.jugado());
        app.torneo_partidos_table.select(pendiente);
        press(&mut app, KeyCode::Char('r'));
        poner(&mut app, "local", "2");
        press_ctrl(&mut app, 's');
        assert!(app.status.contains(esperado), "{}", app.status);
    }

    press(&mut app, KeyCode::Char('p'));
    assert!(app.status.contains("no tienen jugadores"), "{}", app.status);
    let id = app.torneo_detail.as_ref().unwrap().equipos[0].id;
    app.db
        .conn()
        .execute(
            "INSERT INTO jugador (equipo_id, nombre, numero, posicion) VALUES (?1, 'Ana', 9, 3)",
            [id],
        )
        .unwrap();
    for (goles, total) in [("3", "3 gol"), ("-1", "2 gol")] {
        press(&mut app, KeyCode::Char('p'));
        poner(&mut app, "goles", goles);
        press_ctrl(&mut app, 's');
        assert!(app.status.contains(total), "{}", app.status);
    }
    press(&mut app, KeyCode::Char('x'));
    assert!(
        app.reporte.texto().contains("Ana"),
        "{}",
        app.reporte.texto()
    );
}
