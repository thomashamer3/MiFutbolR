# Paridad completa con MiFutbolC

Objetivo: corregir la importación desde MiFutbolC y agregar lo que la auditoría del 2026-12-22 encontró pendiente.
Rama: `feat/paridad-c-completa` (desde `feat/sync-contrato-v2`). Entrega: ask-on-risk; commits por unidad, sin push.
Pruebas: `cargo test --all-targets`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`.

## Specs

- S1. Las cuentas importadas con contraseña PBKDF2 de MiFutbolC pueden entrar, también las que ya se importaron mal; "pase las contraseñas de MiFutbolR a PBKDF2".
- S2. La importación trae todas las tablas con equivalente (equipos de torneos, fases de temporada, química, menús personalizados, amigos, tiendas, multimedia, torneos por temporada, historial de equipamiento), convierte bien tipos de torneo y presupuestos, y avisa de lo que no copia. La sesión de sincronización no se copia: contiene un token; se avisa.
- S3. Carrera: "Resumen narrativo automático; en Modo Retro, comparar partidos y ver recuerdos del mes".
- S4. Resumen compartible: "Resumen anual en TXT, HTML y PDF".
- S5. Análisis: "Comparar torneos, períodos y condiciones".
- S6. Temporadas: "Resúmenes mensuales".
- S7. Torneos: "Formatos de copa y grupos, equipos cargados solo por nombre, estadísticas de jugadores".
- S8. Tiendas: "11 campos, como dirección, WhatsApp, email y rating".
- S9. Exportar: "Exportación separada de varios módulos, como carrera o calendario".
- S10. Ajustes: "Color de acento, reparar la base, backup por intervalo, instalar actualizaciones".
- S11. Mejoras visuales (aceptadas todas, ver L9): 1 títulos de paneles legibles; 2 pestaña activa siempre visible; 3 calendario con cuadrícula, días alineados y solo el número elegido resaltado; 4 ficha de partido en dos columnas con barras de rendimiento, cansancio y ánimo; 5 comparador con el ganador en verde y columnas juntas; 6 etiquetas largas separadas del valor; 7 resultado visible con 80 columnas; 8 nombre de la base en vez de la ruta.

## Tasks

- [x] T1 (S1) Contraseñas PBKDF2. Ruta: inline. Riesgo: ítem 2. Prueba: `usuario_service` 8 OK; RED: "Contraseña incorrecta" con la clave correcta.
- [x] T2 (S8) Campos de tiendas. Ruta: inline. Riesgo: ninguno (columnas nuevas con valor por defecto). Prueba: `tienda_guarda_contacto_productos_y_puntaje`.
- [x] T3 (S10) Ajustes. Ruta: inline. Riesgo: ítem 2 (ejecuta un instalador descargado; exige SHA-256 y confirmación). Prueba: lib 250 OK, `ajustes_ui` 9, `arranque_ui` 7, `paridad_completa_ui` 3.
- [x] T4 (S7) Torneos. Ruta: inline. Riesgo: ninguno (tabla nueva; los torneos de liga conservan su comportamiento). Prueba: nextest de torneos, paridad y deshacer 25/25.
- [x] T5 (S2) Importador. Ruta: inline. Riesgo: ítem 1 (datos importados). Prueba: nextest importación, perfiles y ajustes 46/46; copia de la base real, ver L5.
- [x] T6 (S3) Carrera. Ruta: inline. Riesgo: ninguno. Prueba: nextest carrera y paridad 57/57 (junto con T7).
- [x] T7 (S4) Resumen anual. Ruta: inline. Riesgo: ninguno. Prueba: la misma ejecución que T6.
- [x] T8 (S5) Comparador. Ruta: inline. Riesgo: ninguno. Prueba: nextest 38/38 junto con T9 y T10.
- [x] T9 (S6) Resumen mensual. Ruta: inline. Riesgo: ninguno. Corrige además el listado de temporadas con descripción nula.
- [x] T10 (S9) Exportar por módulo. Ruta: inline. Riesgo: ninguno.
- [x] T11 (S1-S10) README y cierre. Ruta: inline. Prueba: nextest 423/423, clippy y fmt limpios, verificación independiente con sus dos bloqueadores resueltos.
- [x] T12 (S11) Mejoras visuales. Ruta: inline. Riesgo: ninguno (solo presentación). Prueba: nextest 425/425, clippy limpio y capturas revisadas a 80 y 120 columnas.

## Log

- L1 (2026-12-22) Pedido original: "Si hazlo y agrega todo lo que falta y si ves alguna Mejora visual dimela y la acepto o no"
- L2 "Todo lo que falta" es la tabla de la auditoría previa (Engram 146).
- L3 `crates/mifutbol-core` de MiFutbolGPUI parte del mismo código y ya resolvió parte de esto: se reutiliza.
- L4 Cambios previos del usuario sin commit que no se tocan ni se incluyen: `[lints.rust]` en `Cargo.toml`, `scripts/c_golden/`, `tests/fixtures/c_golden/`, `tests/golden_c.rs`.
- L5 (2026-12-22, evidencia T5): importada una copia temporal de `mifutbol_Hamer.db` (ya borrada). Importes idénticos en centavos, `foreign_key_check` vacío, `integrity_check` ok, original sin cambios (mismo SHA-256). No se copian: sesión de sincronización, `comparacion_historial` (MiFutbolC la crea y no la usa) y los datos calculados.
- L6 (2026-12-22) Verificación independiente sobre `f3fb823`: S1 y S3-S10 cumplidos; dos bloqueadores, corregidos con prueba de regresión: B1, importar fallaba si el destino ya tenía tiendas, amigos o notificaciones propias (ahora se agregan con id nuevo; los choques que no se pueden resolver avisan "ya tiene datos"); B2, un PBKDF2 truncado desbordaba la pila al iniciar sesión.
- L7 Límite conocido: deshacer el borrado de un jugador no recupera sus estadísticas de torneo (como ya pasaba con la inscripción de un equipo en torneos).
- L8 (2026-12-22) Segundo control sobre `7acda87`: B1 y B2 resueltos, sin regresiones. Pendiente del usuario: revisión nativa y mejoras visuales (S11).
- L9 (2026-12-22) Respuesta del usuario a las ocho propuestas: "Todas". La ruta completa de la base queda en Ajustes → Ctrl+F.
