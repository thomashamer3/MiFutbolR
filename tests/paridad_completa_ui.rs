//! Funciones de MiFutbolC agregadas tras la auditoría de paridad de diciembre de 2026.

mod common;

use common::*;
use crossterm::event::KeyCode;
use mifutbol_rs::app::{App, Modal, Module, Screen};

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
    use std::time::Duration;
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

/// Carga una cancha, una camiseta y un partido por fecha.
fn cargar_partidos(app: &App, fechas: &[String]) {
    let conn = app.db.conn();
    conn.execute_batch(
        "INSERT INTO cancha (nombre) VALUES ('Sur'); INSERT INTO camiseta (nombre) VALUES ('Azul');",
    )
    .unwrap();
    for fecha in fechas {
        conn.execute(
            "INSERT INTO partido (cancha_id, camiseta_id, fecha_hora, goles, resultado)
             VALUES (1, 1, ?1, 2, 1)",
            [fecha],
        )
        .unwrap();
    }
}

#[test]
fn resumen_narrativo_y_modo_retro() {
    let (mut app, _dir) = test_app();
    // Un día que existe todos los años: el test también corre un 29 de febrero.
    let hoy = mifutbol_rs::domain::dates::ahora_fmt("%m-%d");
    let anio: i64 = mifutbol_rs::domain::dates::ahora_fmt("%Y").parse().unwrap();
    cargar_partidos(
        &app,
        &[1, 2].map(|n| format!("{}-{hoy} 20:00:00", anio - n)),
    );
    abrir_opcion(&mut app, Module::Carrera);
    app.carrera_hub.select(Some(8));
    press(&mut app, KeyCode::Enter);
    press_ctrl(&mut app, 's');
    assert_eq!(app.current_screen(), Screen::Reporte, "{:?}", app.modal);
    assert!(app.reporte.texto().contains("disputaste 2 partidos"));

    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Enter);
    poner(&mut app, "accion", "1");
    press_ctrl(&mut app, 's');
    assert!(app.status.contains("borrado"), "{}", app.status);

    app.carrera_hub.select(Some(6));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('c'));
    assert!(app.reporte.texto().contains("Goles: 2 vs 2 (+0)"));
    press(&mut app, KeyCode::Esc);
    press(&mut app, KeyCode::Char('m'));
    assert!(app.reporte.texto().contains("hace 2 años"));
}

#[test]
fn resumen_anual_en_pantalla_y_en_pdf() {
    let (mut app, _dir) = test_app();
    cargar_partidos(&app, &["2024-05-01 20:00:00".to_string()]);
    abrir_opcion(&mut app, Module::Resumen);
    press(&mut app, KeyCode::Char('a'));
    poner(&mut app, "anio", "2023");
    press_ctrl(&mut app, 's');
    assert!(matches!(app.modal, Some(Modal::Error(_))), "año vacío");
    press(&mut app, KeyCode::Enter);
    poner(&mut app, "anio", "2024");
    press_ctrl(&mut app, 's');
    assert!(app.reporte.texto().contains("Partidos: 1"));
    press(&mut app, KeyCode::Esc);

    press(&mut app, KeyCode::Char('a'));
    poner(&mut app, "anio", "2024");
    poner(&mut app, "formato", "pdf");
    press_ctrl(&mut app, 's');
    assert!(app.status.contains("resumen_anual_2024"), "{}", app.status);
}

#[test]
fn comparador_de_condiciones_y_periodos() {
    let (mut app, _dir) = test_app();
    cargar_partidos(&app, &["2024-05-01 20:00:00".to_string()]);
    app.db
        .conn()
        .execute(
            "INSERT INTO partido (cancha_id, camiseta_id, fecha_hora, goles, dia)
             VALUES (1, 1, '2025-05-01 20:00:00', 5, 3)",
            [],
        )
        .unwrap();
    abrir_opcion(&mut app, Module::Analisis);
    app.analisis_hub.select(Some(1));
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('4'));
    press(&mut app, KeyCode::Enter);
    let texto = render_con(&mut app, 120, 34);
    assert!(texto.contains("Día: Miércoles"), "{texto}");

    press(&mut app, KeyCode::Char('5'));
    for (clave, valor) in [
        ("desde_a", "01/01/2024"),
        ("hasta_a", "31/12/2023"),
        ("desde_b", "01/01/2025"),
        ("hasta_b", "31/12/2025"),
    ] {
        poner(&mut app, clave, valor);
    }
    press_ctrl(&mut app, 's');
    assert!(matches!(app.modal, Some(Modal::Error(_))), "rango al revés");
    press(&mut app, KeyCode::Enter);
    poner(&mut app, "hasta_a", "31/12/2024");
    press_ctrl(&mut app, 's');
    assert_eq!(app.current_screen(), Screen::Comparador, "{:?}", app.modal);
    let texto = render_con(&mut app, 120, 34);
    assert!(texto.contains("01/01/24-31/12/24"), "{texto}");
}

#[test]
fn resumen_mensual_de_la_temporada_y_exportar_un_modulo() {
    let (mut app, _dir) = test_app();
    cargar_partidos(&app, &["2024-05-01 20:00:00".to_string()]);
    app.db
        .conn()
        .execute_batch(
            "INSERT INTO temporada (nombre, anio, fecha_inicio, fecha_fin)
             VALUES ('2024', 2024, '2024-01-01', '2024-12-31');
             INSERT INTO financiamiento (fecha, tipo, categoria, descripcion, monto_centavos)
             VALUES ('2024-05-02', 1, 5, 'Cancha', 150000);",
        )
        .unwrap();
    abrir_opcion(&mut app, Module::Temporadas);
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('m'));
    press_ctrl(&mut app, 's');
    let texto = app.reporte.texto();
    assert!(
        texto.contains("Mayo 2024") && texto.contains("gastos"),
        "{:?} {} {:?}",
        app.modal,
        app.status,
        app.current_screen()
    );

    let (mut app, _dir) = test_app();
    cargar_partidos(&app, &["2024-05-01 20:00:00".to_string()]);
    abrir_opcion(&mut app, Module::Ajustes);
    press_ctrl(&mut app, 'd');
    app.export_hub.select(Some(13));
    press(&mut app, KeyCode::Enter);
    poner(&mut app, "modulo", "calendario");
    press_ctrl(&mut app, 's');
    assert_eq!(app.status, "Exportado: calendario", "{:?}", app.modal);
    let archivos = std::fs::read_dir(&app.paths.export_dir).unwrap().count();
    assert_eq!(archivos, 4);
}

#[test]
fn la_interfaz_muestra_pestana_activa_resultado_y_base_corta() {
    let (mut app, _dir) = test_app();
    cargar_partidos(&app, &["2024-05-01 20:00:00".to_string()]);
    app.db
        .conn()
        .execute(
            "UPDATE partido SET resultado = 1, rendimiento_general = 7, cansancio = 10",
            [],
        )
        .unwrap();

    abrir_opcion(&mut app, Module::Partidos);
    let texto = render_con(&mut app, 80, 24);
    assert!(texto.contains("Victoria"), "{texto}");
    let archivo = app.paths.db_file.clone();
    assert!(texto.contains("BD: mifutbol.db"), "{texto}");
    assert!(!texto.contains(&archivo.parent().unwrap().display().to_string()));

    press(&mut app, KeyCode::Enter);
    for ancho in [80, 120] {
        let texto = render_con(&mut app, ancho, 50);
        assert!(texto.contains("7  ███████░░░"), "{texto}");
        assert!(texto.contains("10 ██████████"), "{texto}");
        assert!(texto.contains("Finanzas"), "{texto}");
    }

    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Ajustes);
    let texto = render_con(&mut app, 80, 30);
    assert!(
        texto.contains("‹") && texto.contains("│ Ajustes"),
        "{texto}"
    );
    assert!(
        texto.contains("Buscar actualizaciones al iniciar "),
        "{texto}"
    );

    let (mut app, _dir) = test_app();
    abrir_opcion(&mut app, Module::Calendario);
    assert!(render_con(&mut app, 120, 34).contains("┼"));
    assert!(
        !render_con(&mut app, 120, 12).contains("┼"),
        "sin alto no hay cuadrícula"
    );
}
