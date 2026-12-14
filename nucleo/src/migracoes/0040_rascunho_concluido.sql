-- 0.9.20 Beta (feature 016, T092; análise estática 37, achado 1): o rascunho sabe que a operação dele foi concluída.
--
-- A operação já feita (`operacao_feita`, R0) é de cada computador e não viaja; o rascunho (`trabalho`) viaja desde a
-- 0037. Se o computador A concluía a venda e caía antes de encerrar o rascunho, o rascunho chegava ao computador B sem
-- a marca de concluído, e o "Continuar" em B deixava fazer a mesma venda de novo. Agora, na MESMA transação da
-- operação, o rascunho com a mesma chave recebe o resumo e a resposta da primeira vez; as duas colunas viajam com o
-- rascunho, e B mostra "Operação já concluída" com o "Ver conclusão", como A.
ALTER TABLE trabalho ADD COLUMN concluida_resumo TEXT NOT NULL DEFAULT '';
ALTER TABLE trabalho ADD COLUMN concluida_resultado TEXT;

-- Carrinhos de venda guardados até a estrutura 36 exigem conferência humana antes de concluir ou virar orçamento.
-- A coluna viaja com o trabalho; os carrinhos criados depois desta migração nascem sem a marca.
ALTER TABLE trabalho ADD COLUMN exige_conferencia INTEGER NOT NULL DEFAULT 0;
UPDATE trabalho SET exige_conferencia = 1 WHERE tipo = 'venda';

-- 016 (B1 e B3 da rev016-codigo-1): a conclusão de um trabalho em linha própria, que viaja mesmo com o rascunho apagado.
CREATE TABLE trabalho_conclusao (
    id TEXT PRIMARY KEY NOT NULL,
    trabalho_id TEXT NOT NULL,
    comando TEXT NOT NULL,
    operacao_hex TEXT NOT NULL,
    operador_id TEXT NOT NULL,
    documento_id TEXT NOT NULL,
    resumo TEXT NOT NULL DEFAULT '',
    resultado TEXT NOT NULL,
    feita_em TEXT NOT NULL
);
CREATE INDEX trabalho_conclusao_trabalho ON trabalho_conclusao(trabalho_id);
CREATE INDEX trabalho_conclusao_operacao ON trabalho_conclusao(operacao_hex);

-- 016 T096 (análise estática 37, achado 6): a chave do rascunho deixa de ser única. O rascunho anotado ("Guardar para
-- depois") e o rascunho de queda da MESMA peça são trabalhos diferentes da mesma pessoa e precisam coexistir: abrir a
-- peça pelo caminho normal cria o de queda sem tocar no anotado (nada se perde). O `guardar` já procura pela chave o
-- mais recente (`ORDER BY … LIMIT 1`) e o `concluir_meu` já apaga todos os que casam, então várias linhas com a mesma
-- chave são esperadas. Também tira da troca o risco de um lote inteiro parar num "UNIQUE" de rascunho. O índice fica
-- (comum, com o mesmo filtro) para as buscas pela chave continuarem rápidas.
DROP INDEX IF EXISTS trabalho_chave_aberta;
CREATE INDEX trabalho_chave ON trabalho(usuario_id, dispositivo_origem, tipo, alvo_id)
 WHERE situacao IN ('aberto', 'abandonado') AND conflito_origem = 0 AND pela_troca = 0 AND alvo_id <> '';
