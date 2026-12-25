-- 024 T004: o que cada pessoa dispensou, neste computador. Uma linha por aviso e ocorrência (a marca: o dia, o lote). Quanto
-- tempo a dispensa vale quem diz é a classe do aviso, no programa. Só deste computador: não viaja, e nunca libera bloqueio.
CREATE TABLE aviso_dispensado (
    dispositivo_id TEXT NOT NULL,
    usuario_id TEXT NOT NULL,
    aviso TEXT NOT NULL,
    marca TEXT NOT NULL DEFAULT '',
    grau INTEGER NOT NULL DEFAULT 0,
    dispensado_em TEXT NOT NULL,
    PRIMARY KEY (dispositivo_id, usuario_id, aviso, marca)
);

-- 024 T005: quem já estava na loja não é notícia. Conta como visto por quem gerou cada convite; sem isto, todos apareceriam
-- como "entrou na loja" na primeira abertura.
INSERT OR IGNORE INTO aviso_dispensado (dispositivo_id, usuario_id, aviso, marca, dispensado_em)
SELECT a.dispositivo, a.usuario_id,
       'caixa_entrou.' || CASE WHEN json_valid(c.json) THEN json_extract(c.json, '$.atendente.dispositivo') END,
       c.chave, strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
  FROM caixa_aprovacao c
  JOIN auditoria a ON a.entidade = 'caixa' AND a.entidade_id = c.chave AND a.acao = 'aprovar_caixa'
 WHERE c.tipo = 'atendente';

-- 024 T005: o motivo do descarte que a pessoa escreveu e ainda não confirmou. É de quem escreveu e só deste computador. O
-- motivo confirmado vai para o histórico, como sempre foi. Ele sai junto com o rascunho por um gatilho
-- (`sync::criar_gatilhos`), e não por uma chave estrangeira: a troca de dados grava com elas desligadas, e o motivo que
-- sobrasse viraria "registro incompleto".
CREATE TABLE trabalho_motivo (
    trabalho_id TEXT NOT NULL,
    usuario_id TEXT NOT NULL,
    motivo TEXT NOT NULL,
    atualizado_em TEXT NOT NULL,
    PRIMARY KEY (trabalho_id, usuario_id)
);
