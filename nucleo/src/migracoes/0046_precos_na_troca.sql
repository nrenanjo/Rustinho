-- rustinho: sem_chaves_estrangeiras
--
-- 0.9.20 Beta (projeto de peças e preços, etapa B): os preços na troca de dados entre os caixas.
--
-- A primeira linha avisa quem roda as migrações (banco::migrar): esta migração recria a `sync_pendencia`, porque o CHECK
-- do `estado` passa a aceitar 'esperando' (o SQLite só muda um CHECK refazendo a tabela). Nenhuma tabela aponta para ela.

-- 1) O que cada alteração leva a mais:
--    - `precedencia`: só no preço da peça, `geracao * 2 + protegido` (nas outras tabelas, 0). Vale a versão de maior
--      precedência; empate, a de maior `ordem` e, por fim, a de maior `id`. Assim o preço mudado à mão vence o que a
--      tabela calculou em outro caixa, e a peça que voltou a acompanhar vence a proteção de antes, em qualquer ordem de
--      chegada. A versão que apaga herda a precedência da linha apagada;
--    - `grupo_posicao` e `grupo_total`: a alteração faz parte de uma mudança de preços que só entra inteira (a posição
--      dela, de 1 ao total; 0 = não faz parte de nenhuma). As da mesma mudança têm o mesmo `operacao_id`.
ALTER TABLE alteracao ADD COLUMN precedencia INTEGER NOT NULL DEFAULT 0;
ALTER TABLE alteracao ADD COLUMN grupo_posicao INTEGER NOT NULL DEFAULT 0;
ALTER TABLE alteracao ADD COLUMN grupo_total INTEGER NOT NULL DEFAULT 0;

-- O preço já registrado: a versão que valia (a de maior ordem) continua valendo. Por isso a precedência nunca desce de
-- uma versão para a seguinte.
UPDATE alteracao SET precedencia = p.acumulada
  FROM (SELECT seq, MAX(CASE WHEN dados IS NOT NULL
                             THEN COALESCE(json_extract(dados, '$.geracao'), 0) * 2
                                  + COALESCE(json_extract(dados, '$.protegido'), 0)
                             ELSE 0 END)
                    OVER (PARTITION BY chave ORDER BY ordem, id ROWS UNBOUNDED PRECEDING) AS acumulada
          FROM alteracao WHERE tabela = 'produto_preco') AS p
 WHERE alteracao.seq = p.seq AND p.acumulada > 0;

CREATE INDEX alteracao_preco ON alteracao (chave, precedencia, ordem, id)
 WHERE tabela = 'produto_preco' AND compactada = 0;

-- 2) A alteração guardada sem aplicar: as mesmas colunas da 0023, na mesma ordem, e no fim as três de cima e o
--    `esquema`, a estrutura do banco em que ela chegou (0 = não se sabe): a de outra estrutura não é aplicada daqui.
--    `estado` 'esperando': parte de uma mudança de preços que ainda não chegou inteira (não é um defeito).
CREATE TABLE sync_pendencia_nova (
    lado          TEXT NOT NULL CHECK (lado IN ('recebida', 'nao_enviada')),
    par           TEXT NOT NULL DEFAULT '',
    alteracao_id  TEXT NOT NULL,
    origem        TEXT NOT NULL DEFAULT '',
    seq           INTEGER NOT NULL DEFAULT 0,
    tabela        TEXT NOT NULL DEFAULT '',
    chave         TEXT NOT NULL DEFAULT '',
    operacao      TEXT NOT NULL DEFAULT '',
    dados         TEXT,
    dispositivo   TEXT NOT NULL DEFAULT '',
    quando        TEXT NOT NULL DEFAULT '',
    base          TEXT,
    ordem         INTEGER NOT NULL DEFAULT 0,
    historia      TEXT,
    compactada    INTEGER NOT NULL DEFAULT 0,
    operacao_id   TEXT,
    motivo        TEXT NOT NULL
                  CHECK (motivo IN ('incompativel_esquema', 'invalida', 'erro_aplicacao', 'dependencia_suspensa')),
    detalhe       TEXT NOT NULL DEFAULT '',
    estado        TEXT NOT NULL DEFAULT 'pendente'
                  CHECK (estado IN ('pendente', 'esperando', 'resolvida', 'arquivada_manual')),
    tentativas    INTEGER NOT NULL DEFAULT 0,
    ultimo_erro   TEXT NOT NULL DEFAULT '',
    criado_em     TEXT NOT NULL,
    atualizado_em TEXT NOT NULL,
    resolvido_em  TEXT,
    arquivada_por TEXT,
    arquivada_motivo TEXT NOT NULL DEFAULT '',
    precedencia   INTEGER NOT NULL DEFAULT 0,
    grupo_posicao INTEGER NOT NULL DEFAULT 0,
    grupo_total   INTEGER NOT NULL DEFAULT 0,
    esquema       INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (lado, par, alteracao_id)
);

INSERT INTO sync_pendencia_nova (lado, par, alteracao_id, origem, seq, tabela, chave, operacao, dados, dispositivo, quando,
                                 base, ordem, historia, compactada, operacao_id, motivo, detalhe, estado, tentativas,
                                 ultimo_erro, criado_em, atualizado_em, resolvido_em, arquivada_por, arquivada_motivo)
SELECT lado, par, alteracao_id, origem, seq, tabela, chave, operacao, dados, dispositivo, quando,
       base, ordem, historia, compactada, operacao_id, motivo, detalhe, estado, tentativas,
       ultimo_erro, criado_em, atualizado_em, resolvido_em, arquivada_por, arquivada_motivo
  FROM sync_pendencia
 ORDER BY rowid;

DROP TABLE sync_pendencia;
ALTER TABLE sync_pendencia_nova RENAME TO sync_pendencia;

CREATE INDEX sync_pendencia_estado ON sync_pendencia (estado, lado, seq);
CREATE INDEX sync_pendencia_grupo ON sync_pendencia (operacao_id, grupo_posicao, grupo_total) WHERE grupo_total > 0;
-- Cada parte que chega pergunta se o gerente já arquivou a mudança dela, e cada lote, se alguma parte ainda espera: sem
-- este, a pergunta leria a mudança toda.
CREATE INDEX sync_pendencia_grupo_estado ON sync_pendencia (operacao_id, estado) WHERE grupo_total > 0;
