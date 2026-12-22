//! Navegación del comparador A/B (IMP-14).

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{App, Eleccion, Field, Form, Screen, mover_seleccion};
use crate::domain::comparador::TipoComparacion;
use crate::domain::dates;
use crate::domain::reporte::Reporte;
use crate::services::comparador_service;

/// Opciones del hub Análisis (13 en el menú de MiFutbolC, en su orden; la
/// evolución temporal es otro submenú en C).
pub const ANALISIS_SECCIONES: &[(&str, &str)] = &[
    (
        "Análisis básico",
        "Últimos 5 contra tu promedio, rachas y mensaje motivacional.",
    ),
    (
        "Comparador A/B",
        "Camisetas, canchas, torneos, condiciones o períodos lado a lado.",
    ),
    (
        "Entrenador IA",
        "Consejos, predicción, táctica y descanso según tus partidos.",
    ),
    (
        "Química entre jugadores",
        "Mejor combinación según tus equipos y duplas cargadas a mano.",
    ),
    (
        "Evolución temporal",
        "Promedios por mes, mejor/peor mes, semestres, estaciones y progreso.",
    ),
];

impl App {
    /// Teclas del hub Análisis.
    pub(crate) fn handle_analisis_menu_key(&mut self, key: KeyEvent) -> Result<bool> {
        let actual = self.analisis_hub.selected();
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                self.analisis_hub
                    .select(mover_seleccion(actual, ANALISIS_SECCIONES.len(), 1))
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.analisis_hub
                    .select(mover_seleccion(actual, ANALISIS_SECCIONES.len(), -1))
            }
            KeyCode::Enter => match actual.unwrap_or(0) {
                0 => self.open_analisis_basico()?,
                1 => self.open_comparador()?,
                2 => self.open_entrenador()?,
                3 => self.open_quimica()?,
                _ => self.open_analisis_evolucion()?,
            },
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Abre el comparador.
    pub(crate) fn open_comparador(&mut self) -> Result<()> {
        self.cargar_comparador()?;
        if !matches!(self.current_screen(), Screen::Comparador) {
            self.push_screen(Screen::Comparador);
        }
        Ok(())
    }

    /// Recarga opciones y limpia el resultado.
    pub(crate) fn cargar_comparador(&mut self) -> Result<()> {
        match comparador_service::opciones(self.db.conn(), self.comparador_tipo) {
            Ok(opciones) => {
                self.comparador_opciones = opciones;
                self.comparador_a = 0;
                self.comparador_b = usize::from(self.comparador_opciones.len() > 1);
                self.comparador_activo = 0;
                self.comparador_resultado = None;
            }
            Err(error) => self.status = format!("No se pudo cargar el comparador: {error}"),
        }
        Ok(())
    }

    /// Teclas del comparador.
    pub(crate) fn handle_comparador_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Char('1') => {
                self.comparador_tipo = TipoComparacion::Camiseta;
                self.cargar_comparador()?;
            }
            KeyCode::Char('2') => {
                self.comparador_tipo = TipoComparacion::Cancha;
                self.cargar_comparador()?;
            }
            KeyCode::Char('3') => {
                self.comparador_tipo = TipoComparacion::Torneo;
                self.cargar_comparador()?;
            }
            KeyCode::Char('4') => {
                self.comparador_tipo = TipoComparacion::Condicion;
                self.cargar_comparador()?;
            }
            KeyCode::Char('5') => self.abrir_periodos(),
            KeyCode::Tab => {
                self.comparador_activo = 1 - self.comparador_activo;
            }
            KeyCode::Down | KeyCode::Char('j') => self.mover_comparador(1),
            KeyCode::Up | KeyCode::Char('k') => self.mover_comparador(-1),
            KeyCode::Enter => self.comparar_actuales()?,
            KeyCode::Char('r') => {
                self.cargar_comparador()?;
                self.status = "Comparador recargado".to_string();
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Comparador → `5`: dos rangos de fechas, por defecto el año pasado y este.
    fn abrir_periodos(&mut self) {
        let anio = dates::today().year();
        let campos = vec![
            Field::date("desde_a", "Período A desde", format!("01/01/{}", anio - 1)).required(),
            Field::date("hasta_a", "Período A hasta", format!("31/12/{}", anio - 1)).required(),
            Field::date("desde_b", "Período B desde", format!("01/01/{anio}")).required(),
            Field::date("hasta_b", "Período B hasta", format!("31/12/{anio}")).required(),
        ];
        self.abrir_eleccion(Eleccion::CompararPeriodos, campos);
    }

    /// Calcula la comparación de períodos y vuelve al comparador.
    pub(crate) fn comparar_periodos(&mut self, form: &Form) -> Result<Option<Reporte>, String> {
        let periodo = |desde: &str, hasta: &str| {
            let fecha = |clave| form.value(clave).and_then(dates::parse_date);
            match (fecha(desde), fecha(hasta)) {
                (Some(desde), Some(hasta)) if desde <= hasta => Ok((desde, hasta)),
                _ => Err("La fecha de fin no puede ser anterior a la de inicio".to_string()),
            }
        };
        let (a, b) = (
            periodo("desde_a", "hasta_a")?,
            periodo("desde_b", "hasta_b")?,
        );
        let comparacion = comparador_service::comparar_periodos(self.db.conn(), a, b)
            .map_err(|e| e.to_string())?;
        self.comparador_resultado = Some(comparacion);
        self.status = "Comparación calculada".to_string();
        Ok(None)
    }

    fn mover_comparador(&mut self, delta: i32) {
        let total = self.comparador_opciones.len();
        if total == 0 {
            return;
        }
        let actual = if self.comparador_activo == 0 {
            self.comparador_a
        } else {
            self.comparador_b
        };
        let nuevo = (actual as i32 + delta).clamp(0, total as i32 - 1) as usize;
        if self.comparador_activo == 0 {
            self.comparador_a = nuevo;
        } else {
            self.comparador_b = nuevo;
        }
    }

    fn comparar_actuales(&mut self) -> Result<()> {
        let (Some(a), Some(b)) = (
            self.comparador_opciones.get(self.comparador_a),
            self.comparador_opciones.get(self.comparador_b),
        ) else {
            self.status = "Hacen falta al menos dos opciones para comparar".to_string();
            return Ok(());
        };
        match comparador_service::comparar(self.db.conn(), self.comparador_tipo, a.id, b.id) {
            Ok(comparacion) => {
                self.comparador_resultado = Some(comparacion);
                self.status = "Comparación calculada".to_string();
            }
            Err(error) => {
                self.modal = Some(crate::app::Modal::Error(error.to_string()));
            }
        }
        Ok(())
    }
}
