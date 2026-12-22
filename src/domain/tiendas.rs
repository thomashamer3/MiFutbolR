//! Tiendas deportivas (IMP-20).

/// Tienda.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tienda {
    /// Id.
    pub id: i64,
    /// Nombre.
    pub nombre: String,
    /// Tipo (física/online).
    pub tipo: String,
    /// URL.
    pub url: String,
    /// Dirección.
    pub direccion: String,
    /// Teléfono.
    pub telefono: String,
    /// WhatsApp.
    pub whatsapp: String,
    /// Instagram.
    pub instagram: String,
    /// Correo electrónico.
    pub email: String,
    /// Productos separados por coma; los de [`PRODUCTOS`] se marcan en el formulario.
    pub productos: String,
    /// Rango de precio.
    pub rango_precio: String,
    /// ¿Tiene envío?
    pub tiene_envio: bool,
    /// ¿Acepta Mercado Pago?
    pub mercadopago: bool,
    /// Puntaje de 1 a 10; 0 sin puntuar.
    pub rating: i64,
    /// ¿Favorita?
    pub favorito: bool,
    /// Notas.
    pub notas: String,
    /// Fecha de alta (la pone la base).
    pub created_at: String,
}

/// Productos que MiFutbolC pregunta por separado (`vende_*`): clave y nombre.
pub const PRODUCTOS: [(&str, &str); 5] = [
    ("vende_botines", "Botines"),
    ("vende_camisetas", "Camisetas"),
    ("vende_pelotas", "Pelotas"),
    ("vende_equipamiento", "Equipamiento"),
    ("vende_accesorios", "Accesorios"),
];

impl Tienda {
    /// ¿La lista de productos incluye `producto`?
    #[must_use]
    pub fn vende(&self, producto: &str) -> bool {
        self.lista_productos()
            .any(|p| p.to_lowercase() == producto.to_lowercase())
    }

    /// Productos que no están en [`PRODUCTOS`].
    #[must_use]
    pub fn otros_productos(&self) -> String {
        self.lista_productos()
            .filter(|p| {
                !PRODUCTOS
                    .iter()
                    .any(|(_, nombre)| nombre.to_lowercase() == p.to_lowercase())
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn lista_productos(&self) -> impl Iterator<Item = &str> {
        self.productos
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
    }
}
