-- 0056 (025, 0.9.20-dev.4): o que o Laya aprende com o uso neste computador. Só ajuda a ordenar as buscas: não viaja para os
-- outros caixas nem muda cadastro, estoque ou preço. As mais antigas saem sozinhas.
CREATE TABLE laya_escolha (
    texto       TEXT NOT NULL,              -- as palavras procuradas, em ordem alfabética
    produto_id  TEXT NOT NULL,
    vezes       INTEGER NOT NULL DEFAULT 1,
    ultima      TEXT NOT NULL,
    PRIMARY KEY (texto, produto_id)
);
