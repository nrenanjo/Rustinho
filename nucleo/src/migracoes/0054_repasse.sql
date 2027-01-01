-- Um novo repasse do mesmo cheque tem outra identificação. O estorno do
-- anterior conserva a referência usada pelo histórico dos pagamentos.
ALTER TABLE cheque ADD COLUMN repasse_id TEXT;
ALTER TABLE cheque ADD COLUMN fornecedor_repasse TEXT;
ALTER TABLE cheque ADD COLUMN valor_aplicado INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pagamento ADD COLUMN repasse_id TEXT;
ALTER TABLE pagamento ADD COLUMN credito INTEGER NOT NULL DEFAULT 0;
ALTER TABLE pagamento ADD COLUMN origens_credito TEXT NOT NULL DEFAULT '[]';
CREATE UNIQUE INDEX cheque_repasse ON cheque(repasse_id) WHERE repasse_id IS NOT NULL;
CREATE INDEX pagamento_repasse ON pagamento(repasse_id) WHERE repasse_id IS NOT NULL;
-- A versão atual do cheque só aponta para um repasse. Os pagamentos
-- concorrentes permanecem visíveis para a conferência entre caixas.
CREATE VIEW repasse_sem_cheque AS
SELECT p.id,p.repasse_id FROM pagamento p
 WHERE p.repasse_id IS NOT NULL AND p.estornado_em IS NULL
   AND NOT EXISTS (SELECT 1 FROM cheque ch WHERE ch.repasse_id=p.repasse_id AND ch.situacao='repassado');
CREATE INDEX pagamento_credito ON pagamento(credito) WHERE credito>0 AND estornado_em IS NULL;

-- A sobra só fica disponível quando os pagamentos do repasse chegaram.
-- O estorno devolve o que se usou de cada cheque sem tocar na origem.
CREATE VIEW credito_fornecedor AS
WITH usado AS (
    SELECT json_extract(i.value,'$.id') AS repasse_id,SUM(json_extract(i.value,'$.valor')) AS valor
    FROM pagamento p, json_each(p.origens_credito) i
    WHERE p.estornado_em IS NULL AND p.credito>0 GROUP BY 1
)
SELECT ch.id AS cheque_id,ch.repasse_id,ch.numero,ch.fornecedor_repasse AS fornecedor_id,
       ch.valor-ch.valor_aplicado-COALESCE(u.valor,0) AS saldo,ch.situacao_em
FROM cheque ch LEFT JOIN usado u ON u.repasse_id=ch.repasse_id
WHERE ch.situacao='repassado' AND ch.repasse_id IS NOT NULL
  AND ch.valor_aplicado=(SELECT SUM(p.valor) FROM pagamento p WHERE p.repasse_id=ch.repasse_id AND p.estornado_em IS NULL);

-- Dois caixas podem comprometer a mesma sobra ou o repasse pode ter
-- sido desfeito no outro caixa. Preservar os pagamentos para conferência.
CREATE VIEW uso_credito_fornecedor AS
SELECT json_extract(i.value,'$.id') AS repasse_id, json_extract(i.value,'$.numero') AS numero,
       json_extract(i.value,'$.valor') AS valor, p.id AS pagamento_id, p.criado_em,
       p.dispositivo, p.conta_pagar_id, p.estornado_em
  FROM pagamento p, json_each(p.origens_credito) i WHERE p.credito>0;

CREATE VIEW conflito_credito_fornecedor AS
SELECT u.repasse_id FROM uso_credito_fornecedor u
  LEFT JOIN credito_fornecedor c ON c.repasse_id=u.repasse_id
 WHERE u.estornado_em IS NULL AND (c.saldo<0 OR c.repasse_id IS NULL)
 GROUP BY u.repasse_id;
