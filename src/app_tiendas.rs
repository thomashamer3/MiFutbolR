//! Tiendas (IMP-20).

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent};

use crate::app::{App, ConfirmAction, Field, FieldKind, Form, Modal, Screen};
use crate::domain::models::FormMode;
use crate::domain::tiendas::{PRODUCTOS, Tienda};
use crate::services::tiendas_service;

impl App {
    /// Abre tiendas.
    pub(crate) fn open_tiendas(&mut self) -> Result<()> {
        self.refresh_tiendas()?;
        if !matches!(self.current_screen(), Screen::TiendasList) {
            self.push_screen(Screen::TiendasList);
        }
        Ok(())
    }

    /// Recarga tiendas.
    pub(crate) fn refresh_tiendas(&mut self) -> Result<()> {
        match tiendas_service::listar(self.db.conn()) {
            Ok(tiendas) => {
                self.tiendas = tiendas;
                self.tiendas_table.select(if self.tiendas.is_empty() {
                    None
                } else {
                    Some(0)
                });
            }
            Err(error) => self.status = format!("No se pudieron cargar las tiendas: {error}"),
        }
        Ok(())
    }

    /// Teclas del listado.
    pub(crate) fn handle_tiendas_list_key(&mut self, key: KeyEvent) -> Result<bool> {
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                Self::mover_tabla_seleccion(&mut self.tiendas_table, self.tiendas.len(), 1)
            }
            KeyCode::Up | KeyCode::Char('k') => {
                Self::mover_tabla_seleccion(&mut self.tiendas_table, self.tiendas.len(), -1)
            }
            KeyCode::Enter => {
                if let Some(tienda) = self
                    .tiendas_table
                    .selected()
                    .and_then(|indice| self.tiendas.get(indice))
                {
                    self.abrir_reporte(tiendas_service::detalle(tienda));
                }
            }
            KeyCode::Char('n') => self.open_tienda_form(FormMode::Create)?,
            KeyCode::Char('e') => {
                if let Some(tienda) = self
                    .tiendas_table
                    .selected()
                    .and_then(|indice| self.tiendas.get(indice))
                    .cloned()
                {
                    self.tienda_edit_id = Some(tienda.id);
                    self.form = Some(tienda_form(Some(&tienda)));
                    self.push_screen(Screen::TiendaForm(FormMode::Edit));
                }
            }
            KeyCode::Char('d') => {
                if let Some(id) = self
                    .tiendas_table
                    .selected()
                    .and_then(|indice| self.tiendas.get(indice))
                    .map(|tienda| tienda.id)
                {
                    self.modal = Some(Modal::confirm(
                        "Eliminar tienda",
                        "¿Eliminar esta tienda?",
                        ConfirmAction::DeleteTienda(id),
                    ));
                }
            }
            KeyCode::Char('r') => {
                self.refresh_tiendas()?;
                self.status = "Tiendas actualizadas".to_string();
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn open_tienda_form(&mut self, mode: FormMode) -> Result<()> {
        if mode == FormMode::Create {
            self.tienda_edit_id = None;
            self.form = Some(tienda_form(None));
        }
        self.push_screen(Screen::TiendaForm(mode));
        Ok(())
    }

    /// Guarda el formulario.
    pub(crate) fn save_tienda_form(&mut self, mode: FormMode) -> Result<()> {
        let Some(mut form) = self.form.take() else {
            return Ok(());
        };
        if let Err((_, message)) = form.validate() {
            self.form = Some(form);
            self.modal = Some(Modal::Error(message));
            return Ok(());
        }
        let texto = |clave: &str| form.value(clave).unwrap_or("").to_string();
        let mut productos: Vec<&str> = PRODUCTOS
            .iter()
            .filter(|(clave, _)| form.value(clave) == Some("Sí"))
            .map(|(_, nombre)| *nombre)
            .collect();
        let otros = texto("productos");
        productos.extend(otros.split(',').map(str::trim).filter(|p| !p.is_empty()));
        let tienda = Tienda {
            id: self.tienda_edit_id.unwrap_or(0),
            nombre: texto("nombre"),
            tipo: texto("tipo"),
            url: texto("url"),
            direccion: texto("direccion"),
            telefono: texto("telefono"),
            whatsapp: texto("whatsapp"),
            instagram: texto("instagram"),
            email: texto("email"),
            productos: productos.join(", "),
            rango_precio: texto("rango_precio"),
            tiene_envio: form.value("tiene_envio") == Some("Sí"),
            mercadopago: form.value("mercadopago") == Some("Sí"),
            rating: texto("rating").trim().parse().unwrap_or(0),
            favorito: form.value("favorito") == Some("Sí"),
            notas: texto("notas"),
            created_at: String::new(),
        };
        let resultado = match mode {
            FormMode::Create => tiendas_service::crear(self.db.conn(), &tienda).map(|_| ()),
            FormMode::Edit => tiendas_service::actualizar(self.db.conn(), &tienda),
        };
        match resultado {
            Ok(()) => {
                self.form = None;
                self.refresh_tiendas()?;
                self.go_back();
                self.status = "Tienda guardada".to_string();
            }
            Err(error) => {
                self.form = Some(form);
                self.modal = Some(Modal::Error(error.to_string()));
            }
        }
        Ok(())
    }
}

fn tienda_form(tienda: Option<&Tienda>) -> Form {
    let t = tienda.cloned().unwrap_or_default();
    let mut campos = vec![
        Field::text("nombre", "Nombre", &*t.nombre, 100).required(),
        Field::text("tipo", "Tipo (física/online)", &*t.tipo, 40),
        Field::text("url", "URL", &*t.url, 200),
        Field::text("direccion", "Dirección", &*t.direccion, 200),
        Field::text("telefono", "Teléfono", &*t.telefono, 40),
        Field::text("whatsapp", "WhatsApp", &*t.whatsapp, 40),
        Field::text("instagram", "Instagram", &*t.instagram, 80),
        Field::text("email", "Email", &*t.email, 100),
    ];
    campos.extend(
        PRODUCTOS.iter().map(|(clave, nombre)| {
            Field::boolean(clave, &format!("Vende {nombre}"), t.vende(nombre))
        }),
    );
    campos.extend([
        Field::text("productos", "Otros productos", t.otros_productos(), 160),
        Field::text("rango_precio", "Rango de precio", &*t.rango_precio, 40),
        Field::boolean("tiene_envio", "Tiene envío", t.tiene_envio),
        Field::boolean("mercadopago", "Acepta Mercado Pago", t.mercadopago),
        Field {
            kind: FieldKind::Int { min: 0, max: 10 },
            help: Some("1 a 10; 0 sin puntuar".to_string()),
            ..Field::text("rating", "Puntaje", t.rating.to_string(), 2)
        },
        Field::boolean("favorito", "Favorita", t.favorito),
        Field::text("notas", "Notas", &*t.notas, 240),
    ]);
    Form::new("Tienda", campos)
}
