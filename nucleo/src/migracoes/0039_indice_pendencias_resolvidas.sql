-- 0.9.20 Beta (feature 016, T035, D11): a estrutura 39, só um índice.
--
-- A coluna "pendentes" de Compras, o filtro "Prontas para lançar" e as notas destravadas pelo lote perguntam, item a
-- item, se há uma pendência resolvida do mesmo fornecedor, código e descrição (`SQL_ITEM_SEM_DECISAO`). Sem índice,
-- cada pergunta percorria todas as pendências do fornecedor (E-05: 1,2 s com 500 notas e 2.000 resolvidas). Com ele,
-- é uma busca direta. Não muda nenhum dado.
CREATE INDEX IF NOT EXISTS xml_pendencia_resolvida
    ON xml_pendencia_identificacao(fornecedor_id, situacao, codigo_compacto, descricao_compacta);
