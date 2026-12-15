-- 0.9.20 Beta (feature 016, T079, fatia 2): o corretor aprende com cada pessoa e guarda as escolhas dela.
--
-- As três tabelas viajam entre os computadores da loja (a pessoa trabalha em mais de um) e só recebem linhas novas,
-- com id sorteado: nada é alterado depois de gravado, então a mesma pessoa usando dois computadores sem rede nunca
-- abre uma diferença para o gerente.
--
-- `vocabulario_uso`: uma palavra ou expressão fora do dicionário, usada num documento salvo. `chave` é o termo em
-- minúsculas (para contar); `termo`, como a pessoa escreveu (para sugerir). Aprendida = 2 documentos distintos.
CREATE TABLE vocabulario_uso (
    id TEXT PRIMARY KEY NOT NULL,
    usuario_id TEXT NOT NULL,
    chave TEXT NOT NULL,
    termo TEXT NOT NULL,
    documento TEXT NOT NULL,
    usado_em TEXT NOT NULL
);
CREATE INDEX vocabulario_uso_chave ON vocabulario_uso(usuario_id, chave);
-- O limite de usos por documento (USOS_POR_DOCUMENTO) conta por pessoa e documento.
CREATE INDEX vocabulario_uso_documento ON vocabulario_uso(usuario_id, documento);

-- `vocabulario_esquecido`: o "esquecer" (Esc no balão ou a lixeira nas Configurações). Lista os ids dos usos que ele
-- cancela; um uso gravado em outro computador ao mesmo tempo continua valendo (sem depender do relógio).
CREATE TABLE vocabulario_esquecido (
    id TEXT PRIMARY KEY NOT NULL,
    usuario_id TEXT NOT NULL,
    chave TEXT NOT NULL,
    usos TEXT NOT NULL DEFAULT '[]',
    esquecido_em TEXT NOT NULL
);
CREATE INDEX vocabulario_esquecido_chave ON vocabulario_esquecido(usuario_id, chave);

-- `usuario_preferencia`: as escolhas da pessoa (corretor ligado, idiomas). Vale a linha de maior `ordem` (empate: o
-- maior id); a nova leva a maior ordem conhecida + 1, então a escolha feita aqui vence aqui na hora.
CREATE TABLE usuario_preferencia (
    id TEXT PRIMARY KEY NOT NULL,
    usuario_id TEXT NOT NULL,
    chave TEXT NOT NULL,
    valor TEXT NOT NULL,
    ordem INTEGER NOT NULL,
    gravada_em TEXT NOT NULL
);
CREATE INDEX usuario_preferencia_chave ON usuario_preferencia(usuario_id, chave, ordem);
