-- rustinho: sem_chaves_estrangeiras
--
-- 0.9.20 Beta (projeto de peças e preços, etapa A; decisão do proprietário de 20/12/2026): o lucro sugerido das
-- tabelas vale para as peças e os serviços já cadastrados e para os novos, menos os de preço mudado à mão.
--
-- A primeira linha avisa quem roda as migrações (banco::migrar): esta migração recria a `produto_preco`, porque o
-- `preco` da 0001 é NOT NULL e o SQLite só tira o NOT NULL refazendo a tabela (tabela nova, copiar, apagar a velha,
-- renomear). Ela roda com `foreign_keys = OFF` e `legacy_alter_table = ON`; antes do COMMIT, quem roda confere que
-- nenhuma tabela ganhou nem perdeu registros e que nenhuma referência ficou sem par. Nenhuma tabela aponta para a
-- `produto_preco`.

-- 1) A tabela de preço: `lucro_padrao` continua sendo o das peças; `lucro_servico` é o dos serviços e começa vazio.
ALTER TABLE tabela_preco ADD COLUMN lucro_servico INTEGER;

-- 2) O preço da peça em cada tabela:
--    - `preco` vazio (NULL) = sem preço nesta tabela (nunca quer dizer zero): a venda usa o de sempre no lugar;
--    - `protegido` = 1: o preço ou o lucro foi mudado à mão, e as tabelas de preço não mexem nele. A peça com alguma
--      linha protegida não acompanha as tabelas;
--    - `geracao` sobe quando o gerente religa o acompanhamento (a troca entre caixas usa para saber que a religação é
--      mais nova do que a proteção de antes).
CREATE TABLE produto_preco_nova (
    produto_id TEXT NOT NULL REFERENCES produto (id) ON DELETE CASCADE,
    tabela     INTEGER NOT NULL REFERENCES tabela_preco (numero),
    preco      INTEGER,
    lucro      INTEGER,
    protegido  INTEGER NOT NULL DEFAULT 0 CHECK (protegido IN (0, 1)),
    geracao    INTEGER NOT NULL DEFAULT 0 CHECK (geracao >= 0),
    PRIMARY KEY (produto_id, tabela)
);

-- Não há como saber se um preço de antes foi escrito à mão: só acompanha as tabelas a peça em que todo lucro gravado
-- é o sugerido da tabela. Na dúvida, o preço fica protegido, e nada muda em silêncio.
INSERT INTO produto_preco_nova (produto_id, tabela, preco, lucro, protegido)
SELECT a.produto_id, a.tabela, a.preco, a.lucro,
       EXISTS (SELECT 1 FROM produto_preco b JOIN tabela_preco t ON t.numero = b.tabela
                WHERE b.produto_id = a.produto_id AND b.lucro IS NOT t.lucro_padrao)
  FROM produto_preco a
 ORDER BY a.rowid;

DROP TABLE produto_preco;
ALTER TABLE produto_preco_nova RENAME TO produto_preco;
