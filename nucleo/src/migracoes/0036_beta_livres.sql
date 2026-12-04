-- 0.9.19 Beta, fase A da segurança descentralizada (010, desenho da fase A v5, §10.3 e §10.4; M-1, DA6): as ações que
-- um operador pode fazer sem a senha do gerente (o `gerente_livres`) deixam a `config` e passam a ser um item do
-- registro plano, assinado pela loja e pela conta do gerente que salvou.
--
-- Só aditiva (`docs/MIGRACOES.md` §6). Nada aqui vale só por estar no banco: a forma, a loja e as duas assinaturas de
-- cada item são conferidas ao abrir e na chegada.

-- O item `livres` escolhido (um só): entre os válidos, o de maior geração e, no empate, o de menor resumo. Quando chega
-- um que vence, o guardado sai pela exceção do registro (os gatilhos criados pelo programa, como na 0035).
CREATE TABLE loja_livres (
    resumo TEXT PRIMARY KEY,
    conta TEXT NOT NULL,
    geracao INTEGER NOT NULL,
    json TEXT NOT NULL
);
