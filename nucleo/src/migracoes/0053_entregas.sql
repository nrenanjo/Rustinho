-- Cada venda guarda somente o que levou da encomenda ou da ordem.
-- Cancelar uma venda devolve a parte dela ao saldo, inclusive fora de ordem.
ALTER TABLE venda ADD COLUMN encomenda_id TEXT;
ALTER TABLE venda ADD COLUMN encomenda_quantidade INTEGER NOT NULL DEFAULT 0;
ALTER TABLE venda ADD COLUMN ordem_id TEXT;
ALTER TABLE venda ADD COLUMN ordem_entrega TEXT;
ALTER TABLE venda ADD COLUMN ordem_desconto INTEGER NOT NULL DEFAULT 0;
CREATE INDEX venda_encomenda ON venda(encomenda_id) WHERE encomenda_id IS NOT NULL;
CREATE INDEX venda_ordem ON venda(ordem_id) WHERE ordem_id IS NOT NULL;

-- A encomenda paga pertence à linha que a originou. Duas linhas da mesma
-- peça podem ter quantidades encomendadas e devolvidas diferentes.
ALTER TABLE encomenda ADD COLUMN venda_item_id TEXT;
ALTER TABLE encomenda ADD COLUMN da_ordem INTEGER NOT NULL DEFAULT 0;
ALTER TABLE encomenda ADD COLUMN entregue_paga INTEGER NOT NULL DEFAULT 0;
ALTER TABLE encomenda ADD COLUMN antes_da_entrega TEXT;
ALTER TABLE devolucao_item ADD COLUMN da_encomenda INTEGER NOT NULL DEFAULT 0;
-- Parcela do líquido da venda, antes de eventual desconto do Receber.
ALTER TABLE devolucao_item ADD COLUMN base_comissao INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX encomenda_da_linha ON encomenda(venda_item_id) WHERE venda_item_id IS NOT NULL;

CREATE VIEW encomenda_saldo AS
WITH partes AS (
    SELECT e.*, MAX(0,e.quantidade - e.entregue_paga - COALESCE((
        SELECT SUM(v.encomenda_quantidade) FROM venda v
         WHERE v.encomenda_id=e.id AND v.situacao='concluida'
    ),0) - COALESCE((
        SELECT SUM(i.da_encomenda) FROM devolucao_item i JOIN devolucao d ON d.id=i.devolucao_id
         WHERE i.venda_item_id=e.venda_item_id AND d.cancelado_em IS NULL
    ),0)) AS falta
    FROM encomenda e
)
SELECT id,numero,cliente_id,cliente_nome,telefone,produto_id,descricao,quantidade,venda_id,
       CASE WHEN situacao='cancelada' THEN situacao
            WHEN venda_item_id IS NOT NULL AND falta=0 AND entregue_paga=0 THEN 'cancelada'
            WHEN venda_item_id IS NOT NULL AND falta>0 AND situacao='entregue' THEN antes_da_entrega
            WHEN venda_id IS NULL AND falta=0 THEN 'entregue'
            ELSE situacao END AS situacao,
       situacao_antes,fornecedor_id,compra_id,observacoes,pedida_em,chegou_em,avisado_em,entregue_em,
       venda_entrega_id,cancelada_em,motivo,criado_em,criado_por,atualizado_em,dispositivo,
       venda_item_id,entregue_paga,da_ordem,falta FROM partes;

CREATE VIEW ordem_encomenda AS
SELECT v.ordem_id,e.id,e.numero,e.descricao,MIN(e.falta,e.da_ordem) AS quantidade,e.venda_id
  FROM venda v JOIN encomenda_saldo e ON e.venda_id=v.id
 WHERE v.ordem_id IS NOT NULL AND v.situacao='concluida' AND e.da_ordem>0 AND e.falta>0
   AND e.situacao IN ('aberta','pedida','chegou');

-- Na ficha aberta só se edita a parte ainda não entregue. O identificador
-- original da linha liga cada quantidade e seu desconto à venda que a levou.
CREATE VIEW ordem_item_saldo AS
SELECT i.*,
       MAX(0,i.quantidade - COALESCE((SELECT SUM(json_extract(j.value,'$.q'))
            FROM venda v,json_each(v.ordem_entrega) j
            WHERE v.ordem_id=i.ordem_id AND v.situacao='concluida' AND json_extract(j.value,'$.id')=i.id),0)) AS falta,
       MAX(0,i.desconto - COALESCE((SELECT SUM(json_extract(j.value,'$.d'))
            FROM venda v,json_each(v.ordem_entrega) j
            WHERE v.ordem_id=i.ordem_id AND v.situacao='concluida' AND json_extract(j.value,'$.id')=i.id),0)) AS desconto_restante
FROM ordem_servico_item i;

CREATE VIEW ordem_saldo AS
SELECT o.*,MAX(0,o.desconto - COALESCE((SELECT SUM(v.ordem_desconto) FROM venda v
           WHERE v.ordem_id=o.id AND v.situacao='concluida'),0)) AS desconto_restante
FROM ordem_servico o;
