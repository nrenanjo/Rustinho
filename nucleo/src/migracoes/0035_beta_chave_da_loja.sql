-- 0.9.19 Beta, fase B da segurança descentralizada (010, doc 23 v15, desenho da fase B v6): a primeira estrutura da
-- Beta. Uma loja da Beta nasce aqui; um banco de estrutura anterior com dados é recusado antes de qualquer migração
-- (`banco::PRIMEIRA_ESTRUTURA_DA_BETA`, M-30: a Beta é só para lojas novas).
--
-- Só aditiva (`docs/MIGRACOES.md` §6): as tabelas antigas do registro de caixas (`caixa_aprovado`, `caixa_retirado`, da
-- 0026) ficam, vazias e sem uso numa loja da Beta. Durante a fase B (ramo de trabalho, não publicado) esta migração é
-- completada no lugar; ela é fixada na integração da fase B.
--
-- Nada aqui vale só por estar no banco: as assinaturas de cada linha são conferidas ao abrir e na chegada.

-- A linha-raiz da loja: a chave da loja, o `loja_id`, a conta do primeiro gerente e a chave pública das cópias,
-- assinadas pela chave da loja. Uma linha só, fixada: a primeira que este computador guarda vale para sempre.
CREATE TABLE loja_raiz (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    json TEXT NOT NULL,
    recebido_em TEXT NOT NULL
);

-- Os eventos das contas de gerente (o `gerente_evento` do doc 23): a criação e as mudanças de cada conta, só
-- acrescentados. `resumo` é o resumo do corpo do evento; `conta` e `posicao` dizem a corrente a que ele pertence.
CREATE TABLE conta_evento (
    resumo TEXT PRIMARY KEY,
    conta TEXT NOT NULL,
    posicao INTEGER NOT NULL,
    anterior TEXT NOT NULL,
    tipo TEXT NOT NULL,
    json TEXT NOT NULL,
    recebido_em TEXT NOT NULL
);
CREATE INDEX conta_evento_conta ON conta_evento (conta, posicao);

-- O registro plano de caixas: as aprovações (a) e (b). Uma por (chave, conta): de duas, fica a de menor resumo.
CREATE TABLE caixa_aprovacao (
    resumo TEXT PRIMARY KEY,
    chave TEXT NOT NULL,
    conta TEXT NOT NULL,
    tipo TEXT NOT NULL,
    json TEXT NOT NULL,
    UNIQUE (chave, conta)
);

-- As retiradas em lista (de 1 a 32 chaves), guardadas uma vez; `caixa_retirada_chave` é a lista para a consulta.
CREATE TABLE caixa_retirada (
    resumo TEXT PRIMARY KEY,
    conta TEXT NOT NULL,
    json TEXT NOT NULL
);
CREATE TABLE caixa_retirada_chave (
    resumo TEXT NOT NULL,
    chave TEXT NOT NULL,
    PRIMARY KEY (resumo, chave)
);
CREATE INDEX caixa_retirada_chave_chave ON caixa_retirada_chave (chave);

-- O convite guarda a autorização da loja para este caixa atender (assinada pela chave da loja e pela conta).
ALTER TABLE p4_convite ADD COLUMN autorizacao TEXT;
