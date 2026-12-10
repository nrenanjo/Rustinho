-- 0.9.20 Beta (feature 016): a estrutura 37, uma subida só para os pedidos do proprietário de 09/12/2026.
--
-- T075 (decisão "Some de tudo"): a peça apagada que já tem história (vendas, compras, OS, devoluções, estoque) ou que
-- já foi para outros caixas fica no banco, para a história continuar com o nome dela, e some de todas as listas,
-- buscas e escolhas. `produto_apagado` é a marca: tabela própria que viaja (como a `produto_juncao`: uma edição da
-- ficha noutro caixa não desfaz a marca). Só o `produtos` grava.
--
-- T076 (o "caixa da loja toda"): a gaveta fica num computador só (chave da loja `caixa_loja_gaveta`, na `config`), e
-- os outros vendem no caixa aberto dela. Uma venda feita em outro computador pode chegar depois de o caixa ser fechado:
-- `caixa_fechamento_venda` guarda, no computador que fechou, as vendas que já estavam lá no fechamento (e uma linha
-- com `venda_id` vazio, a marca de que fechou aqui), para a que chegar depois aparecer como "chegou depois". É local
-- (não viaja): só o `caixa` grava.
--
-- Sobre a estrutura 36, nada existente perde dados. Muda só o índice único dos rascunhos (T081 F4, abaixo), que fica
-- mais permissivo: toda linha que cabia no antigo cabe no novo.

CREATE TABLE produto_apagado (
    produto_id TEXT PRIMARY KEY REFERENCES produto (id),
    em         TEXT NOT NULL,
    por        TEXT
);

CREATE TABLE caixa_fechamento_venda (
    sessao_id TEXT NOT NULL,
    venda_id  TEXT NOT NULL,
    PRIMARY KEY (sessao_id, venda_id)
);

-- T081 (os Rascunhos e o "nada se perde"): `anotado` marca o rascunho que a pessoa deixou para depois (o "Anotar" da
-- janelinha de descartar). Sem a marca e tocado na sessão de agora, o rascunho está "em andamento": a ficha ainda está
-- aberta. A tabela `trabalho` é local; a coluna nasce 0 em todo rascunho que já existia.
ALTER TABLE trabalho ADD COLUMN anotado INTEGER NOT NULL DEFAULT 0;

-- T081 F4 (o rascunho segue a pessoa): a `trabalho` passa a viajar pela troca de dados (`dados::esquema`). Duas colunas
-- locais (não viajam): `pela_troca` marca, no computador que recebe, o rascunho que veio de outro computador da loja
-- (é da pessoa e abre normal; o de backup de outro computador, DR-6, continua com `pela_troca = 0` e marcado); e
-- `guardado_aqui_ms` é a hora do último guardar NESTE computador (o "em andamento" e o aviso de queda contam só o que
-- foi mexido aqui). Todo rascunho que já existia foi guardado aqui.
ALTER TABLE trabalho ADD COLUMN pela_troca INTEGER NOT NULL DEFAULT 0;
ALTER TABLE trabalho ADD COLUMN guardado_aqui_ms INTEGER NOT NULL DEFAULT 0;
UPDATE trabalho SET guardado_aqui_ms = atualizado_ms;

-- T081 F4 (nada se perde): o índice único da 0028 fazia da ficha nova (alvo vazio) um rascunho só por pessoa e tipo, e
-- a segunda "Nova peça" sobrescrevia a primeira. Refeito sem o alvo vazio (a ficha nova é achada pelo id) e sem as
-- linhas que vieram pela troca (a ordem de chegada de outro computador não pode travar o lote).
DROP INDEX IF EXISTS trabalho_unico_chave;
CREATE UNIQUE INDEX trabalho_chave_aberta
    ON trabalho(usuario_id, dispositivo_origem, tipo, alvo_id)
    WHERE situacao IN ('aberto', 'abandonado') AND conflito_origem = 0 AND pela_troca = 0 AND alvo_id <> '';
