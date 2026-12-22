-- Estadísticas de jugadores por torneo (`jugador_estadisticas` de MiFutbolC, con un total por jugador).
CREATE TABLE IF NOT EXISTS torneo_jugador (
    torneo_id   INTEGER NOT NULL REFERENCES torneo(id) ON DELETE CASCADE,
    jugador_id  INTEGER NOT NULL REFERENCES jugador(id) ON DELETE CASCADE,
    goles       INTEGER NOT NULL DEFAULT 0 CHECK (goles >= 0),
    asistencias INTEGER NOT NULL DEFAULT 0 CHECK (asistencias >= 0),
    amarillas   INTEGER NOT NULL DEFAULT 0 CHECK (amarillas >= 0),
    rojas       INTEGER NOT NULL DEFAULT 0 CHECK (rojas >= 0),
    minutos     INTEGER NOT NULL DEFAULT 0 CHECK (minutos >= 0),
    PRIMARY KEY (torneo_id, jugador_id)
);
CREATE INDEX IF NOT EXISTS idx_torneo_jugador_jugador ON torneo_jugador(jugador_id);
