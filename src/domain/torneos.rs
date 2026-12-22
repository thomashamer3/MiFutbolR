//! Torneos y fixture (IMP-11).

/// Tipo de torneo soportado por el fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TipoTorneo {
    /// Todos contra todos a una rueda.
    #[default]
    SoloIda,
    /// Todos contra todos, ida y vuelta.
    IdaYVuelta,
    /// Copa: quien pierde queda afuera.
    EliminacionDirecta,
    /// Grupos y después eliminación entre los dos mejores de cada uno.
    GruposYEliminacion,
}

impl TipoTorneo {
    /// Todos los tipos.
    pub const ALL: [Self; 4] = [
        Self::SoloIda,
        Self::IdaYVuelta,
        Self::EliminacionDirecta,
        Self::GruposYEliminacion,
    ];

    /// ¿Se define con partidos de eliminación?
    #[must_use]
    pub const fn tiene_eliminacion(self) -> bool {
        matches!(self, Self::EliminacionDirecta | Self::GruposYEliminacion)
    }

    /// Etiqueta.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::SoloIda => "Solo ida",
            Self::IdaYVuelta => "Ida y vuelta",
            Self::EliminacionDirecta => "Copa (eliminación directa)",
            Self::GruposYEliminacion => "Grupos y eliminación",
        }
    }

    /// Código persistido.
    #[must_use]
    pub const fn as_i64(self) -> i64 {
        match self {
            Self::SoloIda => 0,
            Self::IdaYVuelta => 1,
            Self::EliminacionDirecta => 2,
            Self::GruposYEliminacion => 3,
        }
    }

    /// Desde el código persistido.
    #[must_use]
    pub const fn from_i64(valor: i64) -> Self {
        match valor {
            1 => Self::IdaYVuelta,
            2 => Self::EliminacionDirecta,
            3 => Self::GruposYEliminacion,
            _ => Self::SoloIda,
        }
    }
}

/// Torneo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Torneo {
    /// Id.
    pub id: i64,
    /// Nombre.
    pub nombre: String,
    /// Tipo.
    pub tipo: TipoTorneo,
    /// Equipos asociados.
    pub cantidad_equipos: i64,
    /// Fase actual.
    pub fase_actual: String,
}

/// Equipo asociado a un torneo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorneoEquipo {
    /// Id.
    pub id: i64,
    /// Nombre.
    pub nombre: String,
}

/// Partido del fixture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartidoTorneoRow {
    /// Id.
    pub id: i64,
    /// Id del local.
    pub local_id: i64,
    /// Local.
    pub local: String,
    /// Id del visitante.
    pub visitante_id: i64,
    /// Visitante.
    pub visitante: String,
    /// Goles local.
    pub goles_local: i64,
    /// Goles visitante.
    pub goles_visitante: i64,
    /// Estado (`Pendiente`/`Jugado`).
    pub estado: String,
    /// Fase.
    pub fase: String,
}

impl PartidoTorneoRow {
    /// ¿Tiene resultado?
    #[must_use]
    pub fn jugado(&self) -> bool {
        self.estado == "Jugado"
    }

    /// Letra del grupo; `None` en la liga y en las rondas de eliminación.
    #[must_use]
    pub fn grupo(&self) -> Option<&str> {
        self.fase.strip_prefix(PREFIJO_GRUPO)
    }

    /// Quien perdió un partido jugado.
    #[must_use]
    pub fn perdedor(&self) -> Option<i64> {
        match (self.jugado(), self.goles_local.cmp(&self.goles_visitante)) {
            (true, std::cmp::Ordering::Less) => Some(self.local_id),
            (true, std::cmp::Ordering::Greater) => Some(self.visitante_id),
            _ => None,
        }
    }
}

/// Fase de los partidos de liga.
pub const FASE_LIGA: &str = "Fase de Grupos";

/// Prefijo de la fase de un partido de grupo: `Grupo A`.
pub const PREFIJO_GRUPO: &str = "Grupo ";

/// Totales de un jugador en un torneo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JugadorTorneo {
    /// Id del jugador.
    pub jugador_id: i64,
    /// Jugador.
    pub jugador: String,
    /// Equipo.
    pub equipo: String,
    /// Goles.
    pub goles: i64,
    /// Asistencias.
    pub asistencias: i64,
    /// Tarjetas amarillas.
    pub amarillas: i64,
    /// Tarjetas rojas.
    pub rojas: i64,
    /// Minutos jugados.
    pub minutos: i64,
}

/// Fila de la tabla de posiciones.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StandingRow {
    /// Letra del grupo, vacía si no hay grupos.
    pub grupo: String,
    /// Id del equipo.
    pub equipo_id: i64,
    /// Equipo.
    pub equipo: String,
    /// Partidos jugados.
    pub pj: i64,
    /// Ganados.
    pub pg: i64,
    /// Empatados.
    pub pe: i64,
    /// Perdidos.
    pub pp: i64,
    /// Goles a favor.
    pub gf: i64,
    /// Goles en contra.
    pub gc: i64,
    /// Diferencia.
    pub dif: i64,
    /// Puntos.
    pub puntos: i64,
}

/// Fila de `equipo_historial`: cómo terminó un equipo un torneo finalizado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistorialEquipo {
    /// Equipo.
    pub equipo: String,
    /// Torneo.
    pub torneo: String,
    /// Posición final.
    pub posicion: i64,
    /// Partidos jugados.
    pub pj: i64,
    /// Ganados.
    pub pg: i64,
    /// Empatados.
    pub pe: i64,
    /// Perdidos.
    pub pp: i64,
    /// Goles a favor.
    pub gf: i64,
    /// Goles en contra.
    pub gc: i64,
}

/// Fase de un torneo cerrado con "Finalizar torneo".
pub const FASE_FINALIZADO: &str = "Finalizado";

/// Ficha completa del torneo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TorneoFicha {
    /// Torneo.
    pub torneo: Torneo,
    /// Equipos.
    pub equipos: Vec<TorneoEquipo>,
    /// Fixture.
    pub partidos: Vec<PartidoTorneoRow>,
    /// Tabla.
    pub tabla: Vec<StandingRow>,
}

impl TorneoFicha {
    /// Partidos jugados.
    #[must_use]
    pub fn jugados(&self) -> usize {
        self.partidos.iter().filter(|p| p.jugado()).count()
    }

    /// ¿Fixture generado?
    #[must_use]
    pub fn tiene_fixture(&self) -> bool {
        !self.partidos.is_empty()
    }
}
