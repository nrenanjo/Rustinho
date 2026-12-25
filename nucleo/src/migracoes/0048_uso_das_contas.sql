-- 0.9.20 Beta: o uso de cada conta de operador. Quem passa 180 dias sem entrar em nenhum computador da loja sai dela, com
-- 15 dias de aviso antes. As regras estão em `cadastros::sem_uso`; aqui só ficam os fatos.
--
-- Só de acréscimo, e viaja entre os computadores: um dia de uso, um aviso, um "Manter a conta" ou uma saída é uma linha que
-- nunca muda. Tudo o que viaja faz parte da chave: dois computadores que gravam o mesmo fato gravam a mesma linha, e nunca há
-- diferença para o gerente escolher.
--
--   tipo       'inicio' (a contagem começa), 'uso', 'manter' (o gerente tocou em "Manter a conta"), 'aviso', 'saida' ou
--              'desfeito' (um aviso ou uma saída com a data além de amanhã, de um relógio adiantado, que nunca mais vale);
--   dia        o dia, no horário do computador que gravou;
--   conhecido  na saída: o último dia de uso que se conhecia e, depois dele, os dias adiantados já levados em conta. No
--              'desfeito': o tipo e o 'conhecido' da linha desfeita. Um aviso ou uma saída gravados de novo no dia de uma
--              linha desfeita levam um número no fim ('#1');
--   visto_em   só deste computador: o dia em que uma linha com a data adiantada demais apareceu aqui.
CREATE TABLE conta_uso (
    usuario_id TEXT NOT NULL,
    tipo       TEXT NOT NULL,
    dia        TEXT NOT NULL,
    conhecido  TEXT NOT NULL DEFAULT '',
    visto_em   TEXT,
    PRIMARY KEY (usuario_id, tipo, dia, conhecido)
);

-- Não se sabe quando cada conta que já existe foi usada pela última vez em cada computador: todas começam a contar agora.
INSERT INTO conta_uso (usuario_id, tipo, dia) SELECT id, 'inicio', date('now', 'localtime') FROM usuario;

-- Quantos milésimos de segundo o relógio do outro computador estava adiantado (ou atrasado, negativo) na última troca. Com
-- mais de um dia de diferença, ninguém sai.
ALTER TABLE sync_par ADD COLUMN relogio_ms INTEGER NOT NULL DEFAULT 0;
