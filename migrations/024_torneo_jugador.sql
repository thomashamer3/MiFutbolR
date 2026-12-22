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

-- Copas importadas antes de que existieran las rondas: su fixture es de todos contra todos.
UPDATE undo_control SET suspendido = 1 WHERE id = 1;
UPDATE torneo SET tipo_torneo = 0
 WHERE tipo_torneo IN (2, 3) AND id IN (SELECT torneo_id FROM partido_torneo);
UPDATE undo_control SET suspendido = 0 WHERE id = 1;
