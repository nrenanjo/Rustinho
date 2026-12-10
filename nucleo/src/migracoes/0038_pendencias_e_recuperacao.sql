-- rustinho: sem_chaves_estrangeiras
--
-- 0.9.20 Beta (feature 016, item 1, T030, decisão D3): as pendências da importação de XML resolvidas em lote, com
-- Desfazer.
--
-- A primeira linha avisa quem roda as migrações (banco::migrar): esta migração recria a tabela
-- `xml_pendencia_identificacao`, porque o CHECK da `situacao` (0024) não aceita 'descartada' e o SQLite só muda um
-- CHECK refazendo a tabela (tabela nova, copiar, apagar a velha, renomear). Ela roda com `foreign_keys = OFF` e
-- `legacy_alter_table = ON`; antes do COMMIT, quem roda confere que nenhuma tabela ganhou nem perdeu registros e que
-- nenhuma referência ficou sem par. Nenhuma tabela aponta para a das pendências.
--
-- Tudo aqui é local (não viaja: I-8, `dados::esquema`).

-- 1) A pendência: as 39 colunas de antes, na mesma ordem e com os mesmos valores; o CHECK aceita 'descartada'; e as
--    colunas novas, no fim e vazias: quem resolveu, em qual computador, por qual lote, como (`acao_resolucao`) e, na
--    descartada, o motivo.
CREATE TABLE xml_pendencia_identificacao_nova (
    id                   TEXT PRIMARY KEY,
    fornecedor_documento TEXT NOT NULL DEFAULT '',
    fornecedor_nome      TEXT NOT NULL DEFAULT '',
    fornecedor_id        TEXT REFERENCES pessoa(id) ON DELETE SET NULL,
    chave_nfe            TEXT NOT NULL DEFAULT '',
    numero_nfe           TEXT NOT NULL DEFAULT '',
    emissao_nfe          TEXT NOT NULL DEFAULT '',
    codigo_fornecedor    TEXT NOT NULL DEFAULT '',
    codigo_compacto      TEXT NOT NULL DEFAULT '',
    gtin_comercial       TEXT NOT NULL DEFAULT '',
    origem_comercial     TEXT NOT NULL DEFAULT '',
    gtin_tributavel      TEXT NOT NULL DEFAULT '',
    origem_tributavel    TEXT NOT NULL DEFAULT '',
    gtins_json           TEXT NOT NULL DEFAULT '[]',
    descricao            TEXT NOT NULL DEFAULT '',
    descricao_compacta   TEXT NOT NULL DEFAULT '',
    ncm                  TEXT NOT NULL DEFAULT '',
    cest                 TEXT NOT NULL DEFAULT '',
    cfop                 TEXT NOT NULL DEFAULT '',
    unidade              TEXT NOT NULL DEFAULT 'UN',
    origem_mercadoria    TEXT NOT NULL DEFAULT '0',
    origem_fiscal        INTEGER NOT NULL DEFAULT 0,
    cst_icms             TEXT NOT NULL DEFAULT '',
    cst_pis              TEXT NOT NULL DEFAULT '',
    quantidade           INTEGER NOT NULL DEFAULT 1000,
    valor_unitario       INTEGER NOT NULL DEFAULT 0,
    valor_produtos       INTEGER NOT NULL DEFAULT 0,
    frete                INTEGER NOT NULL DEFAULT 0,
    seguro               INTEGER NOT NULL DEFAULT 0,
    desconto             INTEGER NOT NULL DEFAULT 0,
    outras               INTEGER NOT NULL DEFAULT 0,
    ipi                  INTEGER NOT NULL DEFAULT 0,
    icms_st              INTEGER NOT NULL DEFAULT 0,
    motivo               TEXT NOT NULL DEFAULT '',
    candidatos_json      TEXT NOT NULL DEFAULT '[]',
    situacao             TEXT NOT NULL DEFAULT 'pendente'
                         CHECK (situacao IN ('pendente', 'resolvida', 'descartada')),
    produto_id           TEXT REFERENCES produto(id) ON DELETE SET NULL,
    criado_em            TEXT NOT NULL DEFAULT '',
    resolvido_em         TEXT,
    resolvido_por        TEXT NOT NULL DEFAULT '',
    dispositivo          TEXT NOT NULL DEFAULT '',
    lote_id              TEXT,
    acao_resolucao       TEXT NOT NULL DEFAULT '',
    motivo_descarte      TEXT NOT NULL DEFAULT ''
);

INSERT INTO xml_pendencia_identificacao_nova (
    id, fornecedor_documento, fornecedor_nome, fornecedor_id, chave_nfe, numero_nfe, emissao_nfe, codigo_fornecedor,
    codigo_compacto, gtin_comercial, origem_comercial, gtin_tributavel, origem_tributavel, gtins_json, descricao,
    descricao_compacta, ncm, cest, cfop, unidade, origem_mercadoria, origem_fiscal, cst_icms, cst_pis, quantidade,
    valor_unitario, valor_produtos, frete, seguro, desconto, outras, ipi, icms_st, motivo, candidatos_json, situacao,
    produto_id, criado_em, resolvido_em)
SELECT
    id, fornecedor_documento, fornecedor_nome, fornecedor_id, chave_nfe, numero_nfe, emissao_nfe, codigo_fornecedor,
    codigo_compacto, gtin_comercial, origem_comercial, gtin_tributavel, origem_tributavel, gtins_json, descricao,
    descricao_compacta, ncm, cest, cfop, unidade, origem_mercadoria, origem_fiscal, cst_icms, cst_pis, quantidade,
    valor_unitario, valor_produtos, frete, seguro, desconto, outras, ipi, icms_st, motivo, candidatos_json, situacao,
    produto_id, criado_em, resolvido_em
FROM xml_pendencia_identificacao;

DROP TABLE xml_pendencia_identificacao;
ALTER TABLE xml_pendencia_identificacao_nova RENAME TO xml_pendencia_identificacao;

-- Os dois índices da 0024, com o mesmo nome e a mesma definição (nunca reaproveitar nome com outra definição).
CREATE INDEX IF NOT EXISTS xml_pendencia_situacao   ON xml_pendencia_identificacao(situacao, criado_em DESC);
CREATE INDEX IF NOT EXISTS xml_pendencia_fornecedor ON xml_pendencia_identificacao(fornecedor_documento, codigo_compacto);

-- 2) O lote: uma resolução em massa (as certezas, as peças novas ou as escolhas), feita numa transação só e que pode
--    ser desfeita. `antes_json` guarda o "antes" de cada vínculo, GTIN e peça tocados (inclusive o `ativo` da peça
--    reativada); `pecas_criadas_json` e `pendencias_json`, os ids. `visto` é a marca deste computador (o aviso de
--    lote feito some depois de visto).
CREATE TABLE xml_lote (
    id                 TEXT PRIMARY KEY,
    tipo               TEXT NOT NULL CHECK (tipo IN ('certezas', 'novas', 'escolhas')),
    usuario            TEXT NOT NULL DEFAULT '',
    dispositivo        TEXT NOT NULL DEFAULT '',
    quando             TEXT NOT NULL,
    estado             TEXT NOT NULL DEFAULT 'feito' CHECK (estado IN ('feito', 'desfeito')),
    desfeito_em        TEXT,
    desfeito_por       TEXT NOT NULL DEFAULT '',
    visto              INTEGER NOT NULL DEFAULT 0,
    antes_json         TEXT NOT NULL DEFAULT '{}',
    pecas_criadas_json TEXT NOT NULL DEFAULT '[]',
    pendencias_json    TEXT NOT NULL DEFAULT '[]'
);

CREATE INDEX xml_lote_quando ON xml_lote (quando DESC);

-- 3) Os itens do lote: uma linha por pendência, com a ação, a peça, o caminho e o resultado do vínculo (ligado, ou a
--    exceção do I-7). É o que alimenta a lista de itens (P-12).
CREATE TABLE xml_lote_item (
    lote_id      TEXT NOT NULL REFERENCES xml_lote (id) ON DELETE CASCADE,
    ordem        INTEGER NOT NULL,
    pendencia_id TEXT NOT NULL,
    acao         TEXT NOT NULL CHECK (acao IN ('ligar', 'criar', 'descartar')),
    produto_id   TEXT,
    caminho      TEXT NOT NULL CHECK (caminho IN ('gtin', 'codigo_fornecedor', 'escolhida', 'nova', 'descartada')),
    resultado    TEXT NOT NULL DEFAULT 'ligado',
    detalhe      TEXT NOT NULL DEFAULT '',
    PRIMARY KEY (lote_id, pendencia_id)
);

CREATE INDEX xml_lote_item_pendencia ON xml_lote_item (pendencia_id);
