-- Preferencias de MiFutbolC que faltaban.
-- acento: 0 = el del tema, 1 = azul, 2 = violeta, 3 = verde, 4 = amarillo, 5 = blanco (`estilo.h`).
ALTER TABLE settings ADD COLUMN acento INTEGER NOT NULL DEFAULT 0 CHECK (acento BETWEEN 0 AND 5);
-- Copia programada (`backup_config`): horas entre copias, 0 = desactivada.
ALTER TABLE settings ADD COLUMN copia_horas INTEGER NOT NULL DEFAULT 0 CHECK (copia_horas BETWEEN 0 AND 8760);
