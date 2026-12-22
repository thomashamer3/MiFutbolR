-- Datos de la tienda que MiFutbolC guarda y aquí faltaban (`tienda.c`).
ALTER TABLE tienda ADD COLUMN direccion TEXT NOT NULL DEFAULT '';
ALTER TABLE tienda ADD COLUMN whatsapp TEXT NOT NULL DEFAULT '';
ALTER TABLE tienda ADD COLUMN email TEXT NOT NULL DEFAULT '';
ALTER TABLE tienda ADD COLUMN mercadopago INTEGER NOT NULL DEFAULT 0 CHECK (mercadopago IN (0,1));
-- 0 = sin puntuar.
ALTER TABLE tienda ADD COLUMN rating INTEGER NOT NULL DEFAULT 0 CHECK (rating BETWEEN 0 AND 10);
