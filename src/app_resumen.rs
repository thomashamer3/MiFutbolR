//! Vista previa y exportación del Resumen Compartible.

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{App, Eleccion, Field, FieldKind, Form, Modal};
use crate::domain::reporte::Reporte;
use crate::domain::resumen::ResumenFormato;
use crate::services::resumen_anual_service::{self, Formato};
use crate::services::resumen_service;

impl App {
    /// Regenera los datos y el texto del resumen.
    pub fn regenerar_resumen(&mut self) -> Result<()> {
        match resumen_service::generar(self.db.conn()) {
            Ok(datos) => {
                self.resumen_texto = resumen_service::render(&datos, self.resumen_formato);
                self.resumen_datos = Some(datos);
                self.resumen_scroll = 0;
            }
            Err(resumen_service::ServiceError::SinDatos) => {
                self.resumen_datos = None;
                self.resumen_texto.clear();
                self.status =
                    "Sin datos suficientes; registra partidos para generar el resumen.".to_string();
            }
            Err(error) => self.modal = Some(Modal::Error(error.to_string())),
        }
        Ok(())
    }

    fn cambiar_formato(&mut self, formato: ResumenFormato) -> Result<()> {
        self.resumen_formato = formato;
        self.resumen_scroll = 0;
        if let Some(datos) = &self.resumen_datos {
            self.resumen_texto = resumen_service::render(datos, formato);
        }
        Ok(())
    }

    fn guardar_resumen(&mut self) -> Result<()> {
        if self.resumen_datos.is_none() {
            self.status = "No hay resumen para guardar".to_string();
            return Ok(());
        }
        let dir = self.paths.export_dir.clone();
        match resumen_service::exportar(self.db.conn(), self.resumen_formato, &dir) {
            Ok(ruta) => {
                self.status = format!("Guardado en {}", ruta.display());
                self.modal = Some(Modal::Info(format!(
                    "Resumen guardado en:\n{}",
                    ruta.display()
                )));
            }
            Err(error) => self.modal = Some(Modal::Error(error.to_string())),
        }
        Ok(())
    }

    /// Resumen → `a`: elegir el año y cómo verlo o guardarlo.
    fn abrir_resumen_anual(&mut self) {
        let formatos = [
            ("ver", "Ver en pantalla"),
            ("txt", "Guardar en TXT"),
            ("html", "Guardar en HTML"),
            ("pdf", "Guardar en PDF"),
        ]
        .iter()
        .map(|(v, e)| ((*v).to_string(), (*e).to_string()))
        .collect();
        let campos = vec![
            Field {
                key: "anio",
                label: "Año".to_string(),
                value: crate::domain::dates::ahora_fmt("%Y"),
                kind: FieldKind::Int {
                    min: 1900,
                    max: 2100,
                },
                required: true,
                help: None,
            },
            Field::select("formato", "Formato", "ver", formatos),
        ];
        self.abrir_eleccion(Eleccion::ResumenAnual, campos);
    }

    /// Muestra o guarda el resumen anual elegido.
    pub(crate) fn resumen_anual(&mut self, form: &Form) -> Result<Option<Reporte>, String> {
        let anio = form
            .value("anio")
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(0);
        let formato = match form.value("formato") {
            Some("txt") => Formato::Txt,
            Some("html") => Formato::Html,
            Some("pdf") => Formato::Pdf,
            _ => {
                return resumen_anual_service::generar(self.db.conn(), anio)
                    .map_err(|e| e.to_string())?
                    .map(Some)
                    .ok_or_else(|| format!("No hay partidos en {anio}"));
            }
        };
        let ruta =
            resumen_anual_service::exportar(self.db.conn(), anio, formato, &self.paths.export_dir)?;
        self.status = format!("Resumen anual guardado en {}", ruta.display());
        Ok(None)
    }

    /// Teclas de la vista previa.
    pub(crate) fn handle_resumen_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                self.resumen_scroll = self.resumen_scroll.saturating_add(1);
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.resumen_scroll = self.resumen_scroll.saturating_sub(1);
            }
            KeyCode::PageDown => {
                self.resumen_scroll = self.resumen_scroll.saturating_add(10);
            }
            KeyCode::PageUp => {
                self.resumen_scroll = self.resumen_scroll.saturating_sub(10);
            }
            KeyCode::Home => self.resumen_scroll = 0,
            KeyCode::End => self.resumen_scroll = u16::MAX,
            KeyCode::Char('m') => self.cambiar_formato(ResumenFormato::Markdown)?,
            KeyCode::Char('h') => self.cambiar_formato(ResumenFormato::Html)?,
            KeyCode::Char('t') => self.cambiar_formato(ResumenFormato::Texto)?,
            KeyCode::Char('g') => self.guardar_resumen()?,
            KeyCode::Char('a') => self.abrir_resumen_anual(),
            KeyCode::Char('r') => {
                self.regenerar_resumen()?;
                self.status = "Resumen regenerado".to_string();
            }
            _ => return Ok(false),
        }
        Ok(true)
    }
}
