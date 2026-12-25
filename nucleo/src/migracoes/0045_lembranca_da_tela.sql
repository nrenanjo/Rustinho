-- 024 T002: a lembrança da tela (a busca, a vista aberta, os filtros, a pessoa escolhida para entrar), para a tela voltar
-- como estava. Uma linha por computador, pessoa e tela; sem pessoa (vazio) nas telas de antes de entrar. Só deste
-- computador: não viaja, não é rascunho e nunca recebe senha, convite nem código de recuperação.
CREATE TABLE lembranca_tela (
    dispositivo_id TEXT NOT NULL,
    usuario_id TEXT NOT NULL DEFAULT '',
    tela TEXT NOT NULL,
    estado_json TEXT NOT NULL,
    atualizado_em TEXT NOT NULL,
    PRIMARY KEY (dispositivo_id, usuario_id, tela)
);
