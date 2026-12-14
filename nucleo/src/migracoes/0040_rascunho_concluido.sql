-- 0.9.20 Beta (feature 016, T092; análise estática 37, achado 1): o rascunho sabe que a operação dele foi concluída.
--
-- A operação já feita (`operacao_feita`, R0) é de cada computador e não viaja; o rascunho (`trabalho`) viaja desde a
-- 0037. Se o computador A concluía a venda e caía antes de encerrar o rascunho, o rascunho chegava ao computador B sem
-- a marca de concluído, e o "Continuar" em B deixava fazer a mesma venda de novo. Agora, na MESMA transação da
-- operação, o rascunho com a mesma chave recebe o resumo e a resposta da primeira vez; as duas colunas viajam com o
-- rascunho, e B mostra "Operação já concluída" com o "Ver conclusão", como A. Todo rascunho que já existia nasce sem a
-- marca (vazio e NULL): nada muda para ele.
ALTER TABLE trabalho ADD COLUMN concluida_resumo TEXT NOT NULL DEFAULT '';
ALTER TABLE trabalho ADD COLUMN concluida_resultado TEXT;

-- 016 T096 (análise estática 37, achado 6): a chave do rascunho deixa de ser única. O rascunho anotado ("Guardar para
-- depois") e o rascunho de queda da MESMA peça são trabalhos diferentes da mesma pessoa e precisam coexistir: abrir a
-- peça pelo caminho normal cria o de queda sem tocar no anotado (nada se perde). O `guardar` já procura pela chave o
-- mais recente (`ORDER BY … LIMIT 1`) e o `concluir_meu` já apaga todos os que casam, então várias linhas com a mesma
-- chave são esperadas. Também tira da troca o risco de um lote inteiro parar num "UNIQUE" de rascunho. O índice fica
-- (comum, com o mesmo filtro) para as buscas pela chave continuarem rápidas.
DROP INDEX IF EXISTS trabalho_chave_aberta;
CREATE INDEX trabalho_chave ON trabalho(usuario_id, dispositivo_origem, tipo, alvo_id)
 WHERE situacao IN ('aberto', 'abandonado') AND conflito_origem = 0 AND pela_troca = 0 AND alvo_id <> '';
