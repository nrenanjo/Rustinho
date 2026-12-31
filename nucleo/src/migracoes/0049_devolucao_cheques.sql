-- O cheque entregue de volta ao cliente sai da carteira. A devolução
-- conserva o total entregue e identifica a parcela da diferença, se houver.
ALTER TABLE cheque ADD COLUMN devolucao_id TEXT;
ALTER TABLE devolucao ADD COLUMN cheque INTEGER NOT NULL DEFAULT 0;
ALTER TABLE devolucao ADD COLUMN diferenca INTEGER NOT NULL DEFAULT 0;
ALTER TABLE conta_receber ADD COLUMN devolucao_id TEXT;
CREATE INDEX parcela_da_devolucao ON conta_receber (devolucao_id) WHERE devolucao_id IS NOT NULL;
CREATE INDEX cheque_da_devolucao ON cheque (devolucao_id) WHERE devolucao_id IS NOT NULL;

-- Histórico geral de todos os caixas, do mais recente para o mais antigo.
CREATE INDEX auditoria_recentes ON auditoria (quando, id);
