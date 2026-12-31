-- Um mesmo item pode estar pendente em várias notas. Ao retomar a anterior,
-- recuperar também o motivo e as candidatas que vieram daquele rascunho.
ALTER TABLE compra_item ADD COLUMN pendencia_inicial TEXT
    CHECK (pendencia_inicial IS NULL OR json_type(pendencia_inicial) = 'object');

-- Só a contagem física anota quais contagens conhecia na mesma peça.
-- Uma recontagem depois da troca pode suceder várias de uma só vez.
ALTER TABLE estoque_movimento ADD COLUMN contagens_anteriores TEXT
    CHECK (contagens_anteriores IS NULL OR json_type(contagens_anteriores) = 'array');
CREATE INDEX estoque_contagem ON estoque_movimento(produto_id, id) WHERE tipo='ajuste';
CREATE VIEW contagem_atual AS
SELECT m.produto_id, m.id, m.dispositivo FROM estoque_movimento m
 WHERE m.tipo='ajuste' AND m.contagens_anteriores IS NOT NULL AND m.id NOT IN
       (SELECT j.value FROM estoque_movimento a, json_each(a.contagens_anteriores) j
         WHERE a.tipo='ajuste' AND j.type='text');

-- Um cheque é um título único. O estorno mantém o movimento no histórico.
ALTER TABLE cheque ADD COLUMN retorno_carteira TEXT NOT NULL DEFAULT '';
-- Taxa do cadastro aplicada apenas quando faltou a taxa no item da venda.
-- O acerto posterior usa o que valia ao fechar, mesmo se o cadastro mudar.
ALTER TABLE comissao_fechamento ADD COLUMN taxa_padrao INTEGER
    CHECK (taxa_padrao BETWEEN 0 AND 10000);
CREATE INDEX fechamento_da_conta ON comissao_fechamento(conta_pagar_id) WHERE conta_pagar_id IS NOT NULL;

-- Conferir apenas as vendas do orçamento envolvido na troca.
CREATE INDEX venda_por_orcamento ON venda(orcamento_id, situacao) WHERE tipo='venda' AND orcamento_id IS NOT NULL;
-- Na troca o orçamento e suas vendas podem chegar nas duas ordens.
-- Sem venda conhecida, conservar o estado recebido. Nunca reabrir um orçamento cancelado.
CREATE TRIGGER orcamento_apos_chegada AFTER INSERT ON venda
WHEN (NEW.orcamento_id IS NOT NULL OR NEW.tipo='orcamento')
 AND (SELECT aplicando FROM sync_estado WHERE id=1)=1
BEGIN
    UPDATE venda SET situacao=CASE WHEN EXISTS (
        SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda' AND v.situacao='concluida'
    ) THEN 'vendido' ELSE 'aberto' END
    WHERE id=CASE WHEN NEW.tipo='orcamento' THEN NEW.id ELSE NEW.orcamento_id END
      AND tipo='orcamento' AND situacao IN ('aberto','vendido')
      AND EXISTS (SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda')
      AND (situacao='vendido') <> EXISTS (
        SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda' AND v.situacao='concluida'
    );
END;
CREATE TRIGGER orcamento_apos_mudanca AFTER UPDATE OF situacao, orcamento_id ON venda
WHEN (NEW.orcamento_id IS NOT NULL OR NEW.tipo='orcamento')
 AND (SELECT aplicando FROM sync_estado WHERE id=1)=1
BEGIN
    UPDATE venda SET situacao=CASE WHEN EXISTS (
        SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda' AND v.situacao='concluida'
    ) THEN 'vendido' ELSE 'aberto' END
    WHERE id=CASE WHEN NEW.tipo='orcamento' THEN NEW.id ELSE NEW.orcamento_id END
      AND tipo='orcamento' AND situacao IN ('aberto','vendido')
      AND EXISTS (SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda')
      AND (situacao='vendido') <> EXISTS (
        SELECT 1 FROM venda v WHERE v.orcamento_id=venda.id AND v.tipo='venda' AND v.situacao='concluida'
    );
END;

-- A volta à carteira muda a situação do cheque. Guardar as duas datas
-- do repasse simples desfeito depois de fechar, mesmo se for usado de novo.
ALTER TABLE cheque ADD COLUMN sessao_repasse TEXT;
-- A venda pode ter sido feita em outro caixa. O repasse tem origem própria,
-- mesmo com a gaveta fechada e dois lançamentos no mesmo segundo.
ALTER TABLE cheque ADD COLUMN caixa_repasse TEXT;
ALTER TABLE cheque ADD COLUMN uso_repasse TEXT;
-- A ficha atual do cheque é única, mas cada repasse precisa viajar por si.
-- Um repasse sem conta a pagar também pode chegar depois da conferência.
CREATE TABLE repasse_cheque (
    id TEXT PRIMARY KEY,
    cheque_id TEXT NOT NULL REFERENCES cheque(id),
    dispositivo TEXT NOT NULL,
    usuario_id TEXT NOT NULL,
    quando TEXT NOT NULL,
    observacoes TEXT NOT NULL,
    sessao TEXT,
    fornecedor TEXT,
    aplicado INTEGER NOT NULL DEFAULT 0,
    estornado_em TEXT,
    estornado_por TEXT,
    creditos_reabertos TEXT NOT NULL DEFAULT '[]' CHECK(json_type(creditos_reabertos)='array'),
    escolha_deposito_id TEXT
);
CREATE INDEX repasse_ativo_do_cheque ON repasse_cheque(cheque_id) WHERE estornado_em IS NULL;
CREATE INDEX repasse_estornado_por_escolha ON repasse_cheque(escolha_deposito_id)
 WHERE escolha_deposito_id IS NOT NULL;
-- O caixa da gaveta registra os estornos que já conhecia ao fechar.
-- Assim a ordem de chegada não depende do relógio de outro computador.
ALTER TABLE caixa_sessao ADD COLUMN repasses_desfeitos_em_aberto TEXT NOT NULL DEFAULT '[]';
CREATE TABLE repasse_desfeito (
    id TEXT PRIMARY KEY,
    cheque_id TEXT NOT NULL REFERENCES cheque(id),
    valor INTEGER NOT NULL,
    repassado_em TEXT NOT NULL,
    desfeito_em TEXT NOT NULL,
    aguarda_fechamento TEXT,
    escolha_deposito_id TEXT
);
CREATE INDEX repasse_aguarda_fechamento ON repasse_desfeito(aguarda_fechamento) WHERE aguarda_fechamento IS NOT NULL;
CREATE INDEX deposito_ativo ON movimento_conta(origem_id,id)
 WHERE tipo='deposito_cheque' AND estornado_em IS NULL;
-- Cada estorno de depósito aponta para a escolha que o originou. Guardar
-- as duas escolhas mesmo quando só uma ficha do cheque prevalece na troca.
CREATE TABLE escolha_deposito (
    id TEXT PRIMARY KEY,
    cheque_id TEXT NOT NULL REFERENCES cheque(id),
    rodada INTEGER NOT NULL CHECK (rodada>0),
    mantido TEXT NOT NULL,
    usuario_id TEXT NOT NULL,
    dispositivo TEXT NOT NULL,
    quando TEXT NOT NULL
);
CREATE INDEX escolha_por_rodada ON escolha_deposito(cheque_id,rodada,mantido);
CREATE VIEW escolha_deposito_anulada AS
SELECT a.id,a.cheque_id FROM escolha_deposito a WHERE EXISTS (
    SELECT 1 FROM escolha_deposito b WHERE b.cheque_id=a.cheque_id
    AND b.rodada=a.rodada AND b.mantido<>a.mantido);
-- Só reconstruir as partes alteradas por uma escolha posteriormente anulada.
ALTER TABLE pagamento ADD COLUMN escolha_deposito_id TEXT;
ALTER TABLE pagamento ADD COLUMN antes_da_escolha TEXT;
CREATE INDEX pagamento_estornado_por_escolha ON pagamento(escolha_deposito_id)
 WHERE escolha_deposito_id IS NOT NULL;
CREATE INDEX pagamento_com_estorno_de_credito ON pagamento(id) WHERE antes_da_escolha IS NOT NULL;
ALTER TABLE movimento_conta ADD COLUMN escolha_deposito_id TEXT;
CREATE INDEX deposito_estornado_por_escolha ON movimento_conta(escolha_deposito_id)
 WHERE escolha_deposito_id IS NOT NULL;
-- O aviso financeiro independe da escolha da versão da ficha na troca.
CREATE VIEW repasse_simples_em_disputa AS
SELECT c.id AS cheque_id, r.id AS perdeu
  FROM repasse_cheque r JOIN cheque c ON c.id=r.cheque_id
 WHERE r.estornado_em IS NULL AND r.fornecedor IS NULL AND c.uso_repasse IS NOT r.id;
CREATE VIEW deposito_a_conferir AS
SELECT m.origem_id AS cheque_id FROM movimento_conta m JOIN cheque c ON c.id=m.origem_id
 WHERE m.tipo='deposito_cheque' AND m.estornado_em IS NULL
 GROUP BY m.origem_id HAVING COUNT(*)>1 OR c.situacao IN ('repassado','carteira')
    OR m.origem_id IN (SELECT cheque_id FROM repasse_simples_em_disputa)
UNION
SELECT c.id FROM cheque c JOIN repasse_simples_em_disputa r ON r.cheque_id=c.id
 WHERE c.situacao IN ('repassado','carteira');

-- Um estorno de pagamento pode voltar à gaveta ou ao Caixa geral.
-- Conservar todas as entradas para o gerente conferir onde o dinheiro entrou.
CREATE TABLE escolha_estorno (
    id TEXT PRIMARY KEY,
    pagamento_id TEXT NOT NULL REFERENCES pagamento(id),
    rodada INTEGER NOT NULL CHECK (rodada>0),
    mantida TEXT NOT NULL,
    outras TEXT NOT NULL CHECK(json_type(outras)='array' AND json_array_length(outras)>0),
    usuario_id TEXT NOT NULL,
    dispositivo TEXT NOT NULL,
    data TEXT NOT NULL,
    quando TEXT NOT NULL
);
CREATE INDEX escolha_estorno_por_rodada ON escolha_estorno(pagamento_id,rodada,mantida);
-- Projetar só uma saída por entrada, mesmo se dois gerentes confirmarem a
-- mesma correção sem comunicação. Escolhas incompatíveis exigem conferência.
CREATE VIEW saida_estorno_repetido AS
WITH confirmadas AS (
    SELECT e.pagamento_id, j.value AS entrada_id, MIN(e.id) AS escolha_id
      FROM escolha_estorno e, json_each(e.outras) j
     WHERE j.value<>e.mantida AND NOT EXISTS (
        SELECT 1 FROM escolha_estorno outra WHERE outra.pagamento_id=e.pagamento_id
            AND outra.rodada=e.rodada AND outra.mantida<>e.mantida)
     GROUP BY e.pagamento_id,j.value
)
SELECT c.pagamento_id,c.entrada_id,e.usuario_id,e.data,e.quando
  FROM confirmadas c JOIN escolha_estorno e ON e.id=c.escolha_id;
CREATE VIEW entrada_estorno_pagamento AS
SELECT p.id AS pagamento_id, m.id AS entrada_id, s.caixa_nome AS destino, m.valor
  FROM caixa_movimento m JOIN caixa_sessao s ON s.id=m.sessao_id
  JOIN pagamento p ON p.id=m.origem_id
 WHERE m.origem_tipo='pagamento_estornado' AND m.tipo='suprimento'
   AND NOT EXISTS (SELECT 1 FROM saida_estorno_repetido a WHERE a.entrada_id=m.id AND a.pagamento_id=p.id)
UNION ALL
SELECT p.id, m.id, c.nome, m.valor FROM movimento_conta m JOIN conta_loja c ON c.id=m.conta_id
  JOIN pagamento p ON p.id=m.origem_id
 WHERE m.origem_tipo='pagamento_estornado' AND m.estornado_em IS NULL
   AND NOT EXISTS (SELECT 1 FROM saida_estorno_repetido a WHERE a.entrada_id=m.id AND a.pagamento_id=p.id);

-- Dois caixas podem fechar o mesmo intervalo sem conhecer o outro.
-- A ordem dos identificadores só evita repetir o aviso, sem eleger um vencedor.
CREATE VIEW comissao_sobreposta AS
SELECT f.id AS primeiro, g.id AS segundo
  FROM comissao_fechamento f JOIN comissao_fechamento g
    ON f.usuario_id=g.usuario_id AND f.id<g.id
   AND f.de<=g.ate AND g.de<=f.ate
 WHERE f.cancelado_em IS NULL AND g.cancelado_em IS NULL;

-- Comparar o que saiu de cada linha com o combinado. Duas entregas
-- parciais corretas podem ter a mesma peça e a mesma ordem.
CREATE TABLE ordem_acerto (
    id TEXT PRIMARY KEY,
    ordem_id TEXT NOT NULL REFERENCES ordem_servico(id),
    valor INTEGER NOT NULL CHECK(valor>0),
    forma TEXT NOT NULL CHECK(forma IN ('dinheiro','pix','vale')),
    vale_id TEXT REFERENCES vale(id),
    usuario_id TEXT NOT NULL,
    dispositivo TEXT NOT NULL,
    caixa_nome TEXT NOT NULL,
    situacao TEXT NOT NULL DEFAULT 'devolvido' CHECK(situacao IN ('devolvido','perda','estornado')),
    conferido_em TEXT,
    conferido_por TEXT,
    escolha_id TEXT,
    quando TEXT NOT NULL,
    CHECK((situacao='devolvido')=(conferido_em IS NULL)),
    CHECK((conferido_em IS NULL)=(conferido_por IS NULL)),
    CHECK ((forma='vale')=(vale_id IS NOT NULL))
);
CREATE INDEX acerto_por_ordem ON ordem_acerto(ordem_id,quando);
-- Cada decisão fica no histórico, mesmo quando outra escolha a anula.
CREATE TABLE escolha_acerto (
    id TEXT PRIMARY KEY,
    ordem_id TEXT NOT NULL REFERENCES ordem_servico(id),
    rodada INTEGER NOT NULL CHECK(rodada>0),
    acerto_id TEXT NOT NULL REFERENCES ordem_acerto(id),
    decisao TEXT NOT NULL CHECK(decisao IN ('estornado','perda')),
    usos_conhecidos TEXT NOT NULL DEFAULT '[]' CHECK(json_type(usos_conhecidos)='array'),
    anteriores TEXT NOT NULL DEFAULT '[]' CHECK(json_type(anteriores)='array'),
    devolucoes TEXT NOT NULL DEFAULT '[]' CHECK(json_type(devolucoes)='array'),
    usuario_id TEXT NOT NULL,
    dispositivo TEXT NOT NULL,
    quando TEXT NOT NULL
);
CREATE INDEX escolha_da_ordem ON escolha_acerto(ordem_id,rodada,acerto_id,decisao);
CREATE INDEX escolha_por_acerto ON escolha_acerto(acerto_id,rodada DESC,id);
-- A reconferência só produz efeito ao chegar tudo que o gerente conferiu.
-- Lotes separados podem trazer a resposta antes de uma das escolhas opostas.
CREATE VIEW escolha_acerto_incompleta AS
SELECT e.id,e.ordem_id FROM escolha_acerto e
 WHERE EXISTS (SELECT 1 FROM json_each(e.anteriores) j WHERE NOT EXISTS (
           SELECT 1 FROM escolha_acerto z WHERE z.id=j.value AND z.ordem_id=e.ordem_id))
    OR EXISTS (SELECT 1 FROM json_each(e.devolucoes) j WHERE NOT EXISTS (
           SELECT 1 FROM ordem_acerto a WHERE a.id=j.value AND a.ordem_id=e.ordem_id));
CREATE VIEW escolha_acerto_anulada AS
SELECT a.id,a.ordem_id,a.acerto_id,a.rodada FROM escolha_acerto a WHERE EXISTS (
    SELECT 1 FROM escolha_acerto b WHERE b.ordem_id=a.ordem_id AND b.rodada=a.rodada
        AND (b.acerto_id<>a.acerto_id OR b.decisao<>a.decisao)
);
-- Uma só decisão produz efeito. Nunca cancelar um vale que pagou outra
-- venda sem o gerente ter visto esse uso, mesmo se a venda for desfeita depois.
CREATE VIEW escolha_acerto_vigente AS
SELECT e.id,e.acerto_id,e.decisao,e.quando,e.usuario_id,a.vale_id
  FROM escolha_acerto e JOIN ordem_acerto a ON a.id=e.acerto_id AND a.ordem_id=e.ordem_id
 WHERE e.id=(SELECT x.id FROM escolha_acerto x WHERE x.acerto_id=a.id AND x.ordem_id=a.ordem_id
              AND NOT EXISTS (SELECT 1 FROM escolha_acerto_incompleta i WHERE i.id=x.id)
              ORDER BY x.rodada DESC,x.id LIMIT 1)
   AND NOT EXISTS (SELECT 1 FROM escolha_acerto_anulada r WHERE r.id=e.id)
   AND (e.decisao<>'estornado' OR a.vale_id IS NULL OR NOT EXISTS (
       SELECT 1 FROM venda_pagamento p WHERE p.vale_id=a.vale_id
         AND NOT EXISTS (SELECT 1 FROM json_each(e.usos_conhecidos) j WHERE j.value=p.id)
   ));
ALTER TABLE vale ADD COLUMN escolha_acerto_id TEXT;
CREATE INDEX vale_por_escolha_da_ordem ON vale(escolha_acerto_id) WHERE escolha_acerto_id IS NOT NULL;
ALTER TABLE ordem_servico ADD COLUMN vendas_antes_da_troca TEXT NOT NULL DEFAULT '[]'
    CHECK(json_type(vendas_antes_da_troca)='array');
CREATE VIEW ordem_entrega_a_mais AS
WITH linhas AS (
SELECT v.ordem_id, SUM(json_extract(j.value,'$.q')) AS saiu,
       SUM(json_extract(j.value,'$.d')) AS abatido, COALESCE(i.quantidade,0) AS combinado,
       i.desconto, COUNT(DISTINCT v.id) AS vendas
  FROM venda v, json_each(v.ordem_entrega) j
  LEFT JOIN ordem_servico_item i ON i.ordem_id=v.ordem_id AND i.id=json_extract(j.value,'$.id')
 WHERE v.ordem_id IS NOT NULL AND v.situacao='concluida'
 GROUP BY v.ordem_id,json_extract(j.value,'$.id')
), problemas AS (
    SELECT ordem_id, saiu>combinado AS passou, 0 AS outro_cliente,
           CASE WHEN saiu=combinado THEN desconto-abatido ELSE 0 END AS diferenca FROM linhas
     WHERE saiu>combinado OR (vendas>1 AND saiu=combinado AND abatido<>desconto)
    UNION ALL
    SELECT o.id, 0, 1, 0 FROM venda v JOIN ordem_servico o ON o.id=v.ordem_id
     WHERE v.ordem_id IS NOT NULL AND v.situacao='concluida'
       AND (o.cliente_id IS NOT v.cliente_id OR (o.cliente_id IS NULL
           AND rustinho_nome_avulso(o.cliente_nome)<>rustinho_nome_avulso(v.cliente_nome)))
       AND NOT EXISTS (SELECT 1 FROM json_each(o.vendas_antes_da_troca) j WHERE j.value=v.id)
    UNION ALL
    SELECT o.id, 0, 0, o.desconto-SUM(v.ordem_desconto)
      FROM venda v JOIN ordem_servico o ON o.id=v.ordem_id
     WHERE v.ordem_id IS NOT NULL AND v.situacao='concluida'
     GROUP BY v.ordem_id
    HAVING COUNT(*)>1 AND SUM(v.ordem_desconto)<>o.desconto
       AND NOT EXISTS (SELECT 1 FROM ordem_item_saldo i WHERE i.ordem_id=o.id AND i.falta>0)
    UNION ALL
    SELECT ordem_id,0,0,-SUM(valor) FROM ordem_acerto WHERE situacao='devolvido' GROUP BY ordem_id
)
SELECT ordem_id, MAX(passou) AS passou, MAX(outro_cliente) AS outro_cliente,
       MAX(NOT passou AND NOT outro_cliente) AS desconto, SUM(diferenca) AS diferenca
  FROM problemas GROUP BY ordem_id
 HAVING MAX(passou) OR MAX(outro_cliente) OR SUM(diferenca)<>0;
