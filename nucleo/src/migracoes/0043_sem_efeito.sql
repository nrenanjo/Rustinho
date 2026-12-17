-- Preserva a resposta local sem criar uma conclusão na próxima abertura.
ALTER TABLE operacao_feita ADD COLUMN sem_efeito INTEGER NOT NULL DEFAULT 0;
