-- Instante da última escolha da taxa de comissão, em microssegundos UTC.
-- Com cadastros reunidos, diz qual das taxas da pessoa foi escolhida por último.
ALTER TABLE usuario ADD COLUMN comissao_em INTEGER NOT NULL DEFAULT 0;
