-- Instante da definição da senha de caixa, em microssegundos UTC.
-- Uma edição de nome ou de comissão não muda este instante.
ALTER TABLE usuario ADD COLUMN senha_em INTEGER NOT NULL DEFAULT 0;
