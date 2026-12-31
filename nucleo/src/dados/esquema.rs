//! O esquema do banco numa fonte só (dev.3.3, passo 3.2; ARQ-10, contrato C2
//! da `ARQUITETURA_ALVO_RUSTINHO.md`): cada tabela, a classe dela na troca de
//! dados entre os caixas e os módulos que gravam nela, **como está hoje**.
//!
//! Antes a lista de tabelas estava em três lugares: as migrações, a
//! `sync::TABELAS` (as que viajam) e a `ESCRITORES` do teste de dependências.
//! Agora as duas listas saem daqui, e um teste confere que toda tabela e
//! visão criada pelas migrações tem a sua linha (tabela sem classe falha).
//!
//! As tabelas de classe `Viaja` são as de antes, na mesma ordem (é a ordem em
//! que a troca as percorre), e no fim as que passaram a viajar no passo 5.2
//! (DP-15: o `produto_gtin`; veja [`PASSARAM_A_VIAJAR`]).

/// Como a tabela participa da troca de dados entre os caixas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Classe {
    /// Vai e vem entre os caixas (`sync::TABELAS`).
    Viaja,
    /// Fica só neste caixa.
    Local,
    /// Montada a partir de outras tabelas (as visões): não viaja e ninguém grava nela.
    Derivada,
}

/// Uma tabela (ou visão) do banco.
#[derive(Debug)]
pub struct Tabela {
    pub nome: &'static str,
    pub classe: Classe,
    /// Os módulos que gravam nela hoje no código de produção (INSERT,
    /// REPLACE, UPDATE ou DELETE), em ordem alfabética. O teste de
    /// dependências confere esta lista com o código: módulo novo gravando
    /// falha, e quem deixou de gravar tem de sair daqui.
    pub escritores: &'static [&'static str],
}

impl Tabela {
    /// O dono: o único módulo que grava nela. `None` enquanto houver mais de
    /// um (ARQ-01: as de produto na 3.3, as da troca na 5.1, o resto na 8.2).
    pub fn dono(&self) -> Option<&'static str> {
        match self.escritores {
            [m] => Some(m),
            _ => None,
        }
    }
}

const fn t(nome: &'static str, classe: Classe, escritores: &'static [&'static str]) -> Tabela {
    Tabela { nome, classe, escritores }
}

use Classe::{Derivada, Local, Viaja};

/// Todas as tabelas e visões que as migrações criam. As que viajam vêm
/// primeiro, na ordem em que a troca as percorre.
#[rustfmt::skip]
pub const TABELAS: &[Tabela] = &[
    // 010 (T009): o `protocolo4` apaga da `config` o número de desconhecidos de um caixa retirado.
    t("config", Viaja, &["backup", "banco", "config", "faixas", "juncao", "protocolo4", "sync"]),
    // 010 (fase B): o `backup` não grava mais a `usuario` (o acesso das cópias saiu da linha do usuário).
    // 010 (T018; desenho A §8.2 e §9): o `sync` não grava mais a `usuario` por conta própria (o C-06 saiu; a troca
    // grava pelo nome da tabela, sem escritor fixo); o `protocolo4` grava as colunas derivadas (o passo único).
    t("usuario", Viaja, &["protocolo4", "usuarios"]),
    t("tabela_preco", Viaja, &["config"]),
    t("regra_st", Viaja, &["fiscal"]),
    t("unidade", Viaja, &["unidades"]),
    // Colunas derivadas da peça (DP-15): `busca` e `codigos` (o índice de busca,
    // do `catalogo::codigos`) e, desde a 0025 (passo 7.5), `nome_normalizado`
    // (o nome sem acento, o desempate da lista de Peças). As que não viajam
    // estão em `COLUNAS`, abaixo.
    t("produto", Viaja, &["codigos", "compras", "faixas", "fiscal", "produtos"]),
    // 0.9.20: quem mexe no preço (a ficha, a compra, as tabelas) grava pelo `precos`.
    t("produto_preco", Viaja, &["precos"]),
    t("produto_aplicacao", Viaja, &["produtos"]),
    t("produto_equivalente", Viaja, &["produtos"]),
    t("produto_fornecedor", Viaja, &["codigos"]),
    // Códigos que uma peça já teve.
    t("produto_codigo_antigo", Viaja, &["codigos"]),
    // Faixas de códigos das peças de cada caixa (veja `faixas`).
    t("faixa_codigo", Viaja, &["faixas"]),
    t("estoque_movimento", Viaja, &["estoque"]),
    t("pessoa", Viaja, &["faixas", "pessoas"]),
    t("pessoa_veiculo", Viaja, &["oficina", "pessoas"]),
    t("compra", Viaja, &["compras"]),
    t("compra_item", Viaja, &["compras"]),
    t("caixa_sessao", Viaja, &["caixa"]),
    t("caixa_movimento", Viaja, &["caixa"]),
    t("venda", Viaja, &["vendas"]),
    t("venda_item", Viaja, &["vendas"]),
    t("venda_pagamento", Viaja, &["vendas"]),
    t("conta_receber", Viaja, &["crediario"]),
    t("recebimento", Viaja, &["devolucoes", "receber"]),
    t("recebimento_parcela", Viaja, &["devolucoes", "receber"]),
    t("conta_loja", Viaja, &["financeiro"]),
    t("categoria", Viaja, &["dre", "financeiro"]),
    t("conta_pagar", Viaja, &["pagar"]),
    t("pagamento", Viaja, &["baixas"]),
    // R14 (25/11/2026): o estorno do pagamento que saiu de outra gaveta grava pelo `caixa` (`compensar_caixa_fechado`).
    t("movimento_conta", Viaja, &["baixas", "caixa", "financeiro"]),
    t("cheque", Viaja, &["cheques"]),
    t("repasse_desfeito", Viaja, &["cheques"]),
    t("escolha_deposito", Viaja, &["cheques"]),
    t("escolha_estorno", Viaja, &["sync"]),
    t("repasse_cheque", Viaja, &["baixas"]),
    t("comissao_fechamento", Viaja, &["comissoes"]),
    // Metas da DRE gerencial (veja `dre`).
    t("meta", Viaja, &["dre"]),
    t("encomenda", Viaja, &["encomendas"]),
    t("devolucao", Viaja, &["devolucoes"]),
    t("devolucao_item", Viaja, &["devolucoes"]),
    t("vale", Viaja, &["vales"]),
    t("ordem_servico", Viaja, &["oficina"]),
    t("ordem_servico_item", Viaja, &["oficina"]),
    t("ordem_acerto", Viaja, &["vales"]),
    t("escolha_acerto", Viaja, &["oficina"]),
    t("auditoria", Viaja, &["auditoria"]),
    // Decisões do gerente sobre conflitos (vão para todos os caixas).
    t("sync_resolucao", Viaja, &["sync"]),
    // Os GTINs da peça (PEND-35, DP-15: viajam desde o passo 5.2).
    t("produto_gtin", Viaja, &["codigos"]),
    // R13 (DP-42, 25/11/2026): a peça juntada em outra (viaja; só o `produtos` grava).
    t("produto_juncao", Viaja, &["produtos"]),
    // 016 T075 (0.9.20, 09/12/2026): a marca da peça apagada que tem história (viaja; só o `produtos` grava).
    t("produto_apagado", Viaja, &["produtos"]),
    // 016 T081 F4 (0.9.20, 09/12/2026): o rascunho segue a pessoa para os outros computadores da loja (viaja só o
    // começado aqui ou vindo pela troca: veja `troca::sync::registro::filtro_da_linha`).
    // 13/12 (T092, a37r): o `operacoes` marca, na transação da operação concluída, o rascunho dela como concluído.
    // A conclusão vem antes do trabalho: na primeira publicação, a proteção viaja primeiro.
    t("trabalho_linhagem", Viaja, &["operacoes"]),
    t("trabalho_conclusao", Viaja, &["operacoes"]),
    t("trabalho", Viaja, &["operacoes", "recuperacao", "sync"]),
    // T079 (0.9.20, 15/12/2026): o que o corretor aprende com cada pessoa e as escolhas dela. Viajam (a pessoa
    // trabalha em mais de um computador) e só recebem linhas novas, com id sorteado: nunca abrem diferença.
    t("vocabulario_uso", Viaja, &["corretor"]),
    t("vocabulario_esquecido", Viaja, &["corretor"]),
    t("usuario_preferencia", Viaja, &["corretor"]),
    // 0048 (0.9.20): os dias em que cada operador usou o Rustinho, os avisos e a saída por falta de uso. Só linhas novas, e
    // tudo o que viaja é da chave: a mesma conta em dois computadores nunca abre diferença.
    t("conta_uso", Viaja, &["sem_uso"]),

    // Só deste caixa.
    // A projeção dos vínculos é recomposta pelo registro de contas, sem troca direta da tabela.
    t("usuario_vinculo", Local, &["protocolo4"]),
    // (`operacao_inteira`, etapa B da 0.9.20: só a posição e o total de uma mudança que vai inteira, antes do COMMIT.)
    t("alteracao", Local, &["juncao", "operacao_inteira", "sync"]),
    // Registro assinado de caixas do protocolo 4 (etapa 2). Fica fora da
    // troca do protocolo 3: a replicação é das etapas 4 e 7 (5.5, DP-44).
    // T006b (P4): o registro da cadeia de antes (a raiz-caixa) saiu; as tabelas ficam na estrutura, sem escritor
    // (`SEM_USO_DESDE_A_BETA`, nos testes). A desistência da entrada independe dessas tabelas.
    t("caixa_aprovado", Local, &[]),
    t("caixa_retirado", Local, &[]),
    // 0.9.19 Beta (010, a 0035): a linha-raiz, os eventos das contas de gerente e o registro plano de caixas; viajam
    // pelo canal do protocolo 4, e não pela troca comum. Ainda sem escritor: o `protocolo4` entra como escritor nas
    // tarefas que gravam nelas (T003 a T006 da 010).
    t("loja_raiz", Local, &["protocolo4"]),
    t("conta_evento", Local, &["protocolo4"]),
    t("caixa_aprovacao", Local, &["protocolo4"]),
    t("caixa_retirada", Local, &["protocolo4"]),
    t("caixa_retirada_chave", Local, &["protocolo4"]),
    // 0.9.19 Beta (010, fase A, T020, a 0036): o item `livres` escolhido (as ações livres do gerente), assinado pela
    // loja e pela conta; viaja pelo canal do protocolo 4.
    t("loja_livres", Local, &["protocolo4"]),
    t("entrada_falha", Local, &["usuarios"]),
    // 016 T076 (0.9.20, 09/12/2026): as vendas que já estavam aqui quando o caixa fechou aqui (a que chega depois
    // aparece como "chegou depois"); não viaja.
    t("caixa_fechamento_venda", Local, &["caixa"]),
    // 024 T002 (0.9.20): a busca, a vista e os filtros de cada tela, por pessoa; não viaja.
    t("lembranca_tela", Local, &["recuperacao"]),
    // 025 (0.9.20-dev.4): o que o Laya aprende neste computador; não viaja.
    t("laya_escolha", Local, &["laya"]),
    // 024 T004 e T005 (0.9.20): o aviso que a pessoa dispensou e o motivo do descarte ainda não confirmado; não viajam.
    t("aviso_dispensado", Local, &["avisos"]),
    t("trabalho_motivo", Local, &["recuperacao", "sync"]),
    t("menu_uso", Local, &["menu"]),
    // 0.9.19, etapa 3 (pacote E): as notas fiscais emitidas por este computador (a estação fiscal, DF-4) e o
    // histórico delas; não viajam (a numeração e o certificado são deste computador).
    t("nota_fiscal", Local, &["nota_fiscal"]),
    t("nota_fiscal_evento", Local, &["nota_fiscal"]),
    // R0 (QT-1): a operação já feita, gravada na transação da própria operação; não viaja.
    // QT-1b: o aviso de fechamento inesperado (não viajam).
    t("fechamento_visto", Local, &["operacoes"]),
    t("operacao_em_curso", Local, &["operacoes"]),
    t("operacao_feita", Local, &["operacoes"]),
    // Protocolo 4 (0.9.19-dev.2, A6): convites de uso único locais do caixa aprovador.
    t("p4_convite", Local, &["protocolo4"]),
    t("programa_abertura", Local, &["operacoes"]),
    t("senha_situacao", Local, &["usuarios"]),
    t("sessao_local", Local, &["recuperacao"]),
    // Interna do SQLite (contadores do AUTOINCREMENT).
    t("sqlite_sequence", Local, &["sync"]),
    t("sync_conflito", Local, &["sync"]),
    t("sync_endereco", Local, &["backup", "caminhos"]),
    // 010 (T018; V7-B6): o `protocolo4` liga e devolve a marca `aplicando` (o `sem_registrar_mantendo`).
    t("sync_estado", Local, &["backup", "juncao", "protocolo4", "sync"]),
    t("sync_par", Local, &["backup", "caminhos", "sync"]),
    t("sync_pendencia", Local, &["sync"]),
    t("sync_referencia", Local, &["sync"]),
    // 016 (T030, T032): o lote da recuperação das pendências (compras::lote).
    t("xml_lote", Local, &["lote"]),
    t("xml_lote_item", Local, &["lote"]),
    t("xml_pendencia_identificacao", Local, &["pendencias"]),

    // Visões (saldos calculados na hora).
    t("conta_pagar_saldo", Derivada, &[]),
    t("contagem_atual", Derivada, &[]),
    t("deposito_a_conferir", Derivada, &[]),
    t("repasse_simples_em_disputa", Derivada, &[]),
    t("escolha_deposito_anulada", Derivada, &[]),
    t("escolha_acerto_anulada", Derivada, &[]),
    t("escolha_acerto_incompleta", Derivada, &[]),
    t("escolha_acerto_vigente", Derivada, &[]),
    t("entrada_estorno_pagamento", Derivada, &[]),
    t("saida_estorno_repetido", Derivada, &[]),
    t("comissao_sobreposta", Derivada, &[]),
    t("ordem_entrega_a_mais", Derivada, &[]),
    t("repasse_sem_cheque", Derivada, &[]),
    t("credito_fornecedor", Derivada, &[]),
    t("uso_credito_fornecedor", Derivada, &[]),
    t("conflito_credito_fornecedor", Derivada, &[]),
    t("encomenda_saldo", Derivada, &[]),
    t("ordem_encomenda", Derivada, &[]),
    t("ordem_item_saldo", Derivada, &[]),
    t("ordem_saldo", Derivada, &[]),
    t("conta_receber_saldo", Derivada, &[]),
    t("vale_saldo", Derivada, &[]),
    // R13 (DP-42): a peça onde cada uma foi parar (raiz da junção). Desde a 0034 (R8-N8), `peca_raiz`.
    t("peca_raiz", Derivada, &[]),
];

// ---------------------------------------------------------------------------
// Colunas que não seguem a classe da tabela (passo 5.2, DP-15; contrato C2).
// ---------------------------------------------------------------------------

/// Classe de uma coluna de tabela que viaja, quando ela não viaja junto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClasseDaColuna {
    /// Calculada em cada caixa a partir de outras colunas e de outras tabelas
    /// (ex.: o índice de busca da peça). Não viaja, não conta como conflito,
    /// e quem recebe uma alteração (ou o gerente resolve um conflito) a refaz
    /// pelo [`Derivado`] dito aqui.
    Derivada(Derivado),
    /// Só deste caixa (ex.: a hora do último acesso). Não viaja, não conta
    /// como conflito, e o que chegar de outro caixa é ignorado.
    Local,
}

/// Um valor derivado e quem o refaz. A troca de dados chama o dono (veja
/// `troca::sync`, `refazer_derivado`: um `match` sem `_`, então um derivado
/// novo não compila sem dizer quem o refaz).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Derivado {
    /// O índice de busca da peça (`produto.busca`, `produto.codigos` e, desde
    /// a 0025, o nome sem acento `produto.nome_normalizado`), que sai da peça
    /// inteira: `catalogo::codigos::refazer_indice`.
    IndiceDaPeca,
}

/// Uma coluna com classe própria.
#[derive(Debug)]
pub struct Coluna {
    pub tabela: &'static str,
    pub nome: &'static str,
    pub classe: ClasseDaColuna,
}

const fn c(tabela: &'static str, nome: &'static str, classe: ClasseDaColuna) -> Coluna {
    Coluna { tabela, nome, classe }
}

/// As colunas de tabelas que viajam que NÃO viajam. Os gatilhos da troca
/// são gerados sem elas (nem no conteúdo da alteração, nem como motivo para
/// gravar uma alteração), quem recebe as ignora e as refaz, e elas não
/// contam como conflito.
///
/// **Como registrar uma coluna derivada nova** (ex.: as colunas normalizadas
/// da peça, passo 7.5):
/// 1. a migração cria a coluna, e o dono a grava (como hoje);
/// 2. uma linha aqui: `c("produto", "<coluna>", Derivada(Derivado::IndiceDaPeca))`,
///    se ela sai da peça inteira e o `catalogo::codigos::refazer_indice` passa
///    a gravá-la; ou um `Derivado` novo, com o dono que a refaz no `match` de
///    `troca::sync::refazer_derivado`;
/// 3. as tabelas que a alimentam em [`ALIMENTAM`] (as da peça já estão);
/// 4. os testes deste módulo conferem que a coluna existe, não é da chave,
///    tem quem a alimente e não vai nos gatilhos.
///
/// Mudar esta lista muda o que viaja: exige todos os caixas na mesma versão
/// (o recurso de troca `classes-v1`, veja `troca::sync`).
#[rustfmt::skip]
pub const COLUNAS: &[Coluna] = &[
    // C07: a hora da última entrada é de cada caixa (entrar não gera troca).
    c("usuario", "ultimo_acesso", ClasseDaColuna::Local),
    // D01, D02, D05: o índice de busca da peça sai da peça inteira (inclusive
    // dos GTINs, das aplicações e das equivalências) e é refeito em cada caixa.
    c("produto", "busca", ClasseDaColuna::Derivada(Derivado::IndiceDaPeca)),
    c("produto", "codigos", ClasseDaColuna::Derivada(Derivado::IndiceDaPeca)),
    // B04 (passo 7.5, 0025): o nome sem acento, o desempate da lista de Peças,
    // sai do nome da peça e é refeito com o índice (DP-15, D75-1).
    c("produto", "nome_normalizado", ClasseDaColuna::Derivada(Derivado::IndiceDaPeca)),
    // 016 T081 F4: do rascunho, é de cada computador a marca de backup de outro computador (DR-6), a de que veio
    // pela troca e a hora do último guardar aqui (o "em andamento" e o aviso de queda).
    c("trabalho", "conflito_origem", ClasseDaColuna::Local),
    c("trabalho", "editado_fora", ClasseDaColuna::Local),
    c("trabalho", "pela_troca", ClasseDaColuna::Local),
    c("trabalho", "guardado_aqui_ms", ClasseDaColuna::Local),
    // 0048: quando uma data adiantada demais apareceu aqui.
    c("conta_uso", "visto_em", ClasseDaColuna::Local),
];

/// Tabelas que viajam cujas linhas alimentam um derivado: (tabela, coluna com
/// o id da linha dona do derivado, derivado). Ex.: uma aplicação da peça que
/// chega muda o índice da peça `produto_id`.
#[rustfmt::skip]
pub const ALIMENTAM: &[(&str, &str, Derivado)] = &[
    ("produto", "id", Derivado::IndiceDaPeca),
    ("produto_aplicacao", "produto_id", Derivado::IndiceDaPeca),
    ("produto_equivalente", "produto_id", Derivado::IndiceDaPeca),
    ("produto_gtin", "produto_id", Derivado::IndiceDaPeca),
];

/// A coluna viaja com a tabela?
pub fn coluna_viaja(tabela: &str, coluna: &str) -> bool {
    !COLUNAS.iter().any(|c| c.tabela == tabela && c.nome == coluna)
}

/// Algum caixa tem uma coluna com este nome que não viaja (para comparar
/// versões sem saber a tabela: o nome basta, veja `sync::diferencas`)?
pub fn nome_que_nao_viaja(coluna: &str) -> bool {
    COLUNAS.iter().any(|c| c.nome == coluna)
}

/// Se as linhas da tabela alimentam um derivado: (coluna com o id da linha
/// dona, derivado).
pub fn alimenta(tabela: &str) -> Option<(&'static str, Derivado)> {
    ALIMENTAM.iter().find(|a| a.0 == tabela).map(|a| (a.1, a.2))
}

/// Tabelas que passaram a viajar depois que a troca de dados já existia (no
/// fim de [`TABELAS`], entre as que viajam). Num banco de antes, as linhas que
/// elas já tinham nunca viraram alteração: ao abrir, viram uma vez só (veja
/// `sync::registrar_existentes`; a marca fica na configuração deste caixa).
pub const PASSARAM_A_VIAJAR: &[&str] = &[
    "produto_gtin",
    "produto_juncao",
    "produto_apagado",
    "trabalho_linhagem",
    "trabalho_conclusao",
    "trabalho",
    "vocabulario_uso",
    "vocabulario_esquecido",
    "usuario_preferencia",
    "conta_uso",
];

/// Chave natural de uma tabela que viaja e cuja chave primária é um id
/// sorteado: o mesmo dado pode nascer em dois caixas com ids diferentes (o
/// mesmo GTIN na mesma peça, gravado pelas notas de cada caixa). Ao receber,
/// a linha com a mesma chave natural já gravada aqui fica; a que chegou entra
/// só no log (não trava o lote nem vira pendência). Hoje essas linhas só são
/// criadas e apagadas junto com a peça (nunca alteradas).
pub const CHAVES_NATURAIS: &[(&str, &[&str])] = &[("produto_gtin", &["produto_id", "gtin", "tipo", "origem"])];

/// A chave natural da tabela, se ela tem (veja [`CHAVES_NATURAIS`]).
pub fn chave_natural(tabela: &str) -> Option<&'static [&'static str]> {
    CHAVES_NATURAIS.iter().find(|c| c.0 == tabela).map(|c| c.1)
}

/// Tabelas temporárias (TEMP): criadas na hora, só na conexão que as usa.
#[rustfmt::skip]
pub const TEMPORARIAS: &[Tabela] = &[
    // Referências da troca de dados (veja `sync`).
    t("ref_atual", Local, &["sync"]),
];

/// Módulos que gravam numa tabela de nome montado na hora (a troca aplica o
/// que chegou de outro caixa em qualquer tabela que viaja).
pub const GRAVAM_QUALQUER_TABELA: &[&str] = &["juncao"];

/// As tabelas que viajam, na ordem de `TABELAS` (é a `sync::TABELAS`).
pub const QUE_VIAJAM: [&str; contar(Viaja)] = nomes(Viaja);

const fn contar(c: Classe) -> usize {
    let mut n = 0;
    let mut i = 0;
    while i < TABELAS.len() {
        if TABELAS[i].classe as u8 == c as u8 {
            n += 1;
        }
        i += 1;
    }
    n
}

const fn nomes<const N: usize>(c: Classe) -> [&'static str; N] {
    let mut r = [""; N];
    let mut i = 0;
    let mut j = 0;
    while i < TABELAS.len() {
        if TABELAS[i].classe as u8 == c as u8 {
            r[j] = TABELAS[i].nome;
            j += 1;
        }
        i += 1;
    }
    r
}

#[cfg(test)]
mod testes {
    use std::collections::BTreeSet;

    use super::*;

    /// A `sync::TABELAS` de antes do esquema (até a dev.3.3, passo 3.1), na
    /// ordem de antes. O que viaja só muda com decisão (fase 5) e mudando esta
    /// lista junto.
    const VIAJAVAM: &[&str] = &[
        "config",
        "usuario",
        "tabela_preco",
        "regra_st",
        "unidade",
        "produto",
        "produto_preco",
        "produto_aplicacao",
        "produto_equivalente",
        "produto_fornecedor",
        "produto_codigo_antigo",
        "faixa_codigo",
        "estoque_movimento",
        "pessoa",
        "pessoa_veiculo",
        "compra",
        "compra_item",
        "caixa_sessao",
        "caixa_movimento",
        "venda",
        "venda_item",
        "venda_pagamento",
        "conta_receber",
        "recebimento",
        "recebimento_parcela",
        "conta_loja",
        "categoria",
        "conta_pagar",
        "pagamento",
        "movimento_conta",
        "cheque",
        "repasse_desfeito",
        "escolha_deposito",
        "escolha_estorno",
        "repasse_cheque",
        "comissao_fechamento",
        "meta",
        "encomenda",
        "devolucao",
        "devolucao_item",
        "vale",
        "ordem_servico",
        "ordem_servico_item",
        "ordem_acerto",
        "escolha_acerto",
        "auditoria",
        "sync_resolucao",
    ];

    /// As de antes, na mesma ordem; no fim, as que passaram a viajar (5.2).
    #[test]
    fn o_que_viaja_e_o_de_antes_na_mesma_ordem() {
        let esperado: Vec<&str> = VIAJAVAM.iter().chain(PASSARAM_A_VIAJAR).copied().collect();
        assert_eq!(QUE_VIAJAM.to_vec(), esperado);
        assert_eq!(crate::sync::TABELAS.to_vec(), esperado);
    }

    /// A chave natural declarada é um índice único da tabela (é ele que faz
    /// a linha repetida ser reconhecida ao receber).
    #[test]
    fn chave_natural_e_um_indice_unico() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        for (tabela, cols) in CHAVES_NATURAIS {
            assert!(QUE_VIAJAM.contains(tabela), "{tabela}");
            let indices: Vec<(String, bool)> = b
                .conn
                .prepare(&format!("PRAGMA index_list(\"{tabela}\")"))
                .unwrap()
                .query_map([], |l| Ok((l.get(1)?, l.get(2)?)))
                .unwrap()
                .map(Result::unwrap)
                .collect();
            let achou = indices.iter().filter(|i| i.1).any(|(nome, _)| {
                let colunas: Vec<String> = b
                    .conn
                    .prepare(&format!("PRAGMA index_info(\"{nome}\")"))
                    .unwrap()
                    .query_map([], |l| l.get(2))
                    .unwrap()
                    .map(Result::unwrap)
                    .collect();
                colunas == *cols
            });
            assert!(achou, "{tabela}: nenhum índice único com {cols:?}");
        }
    }

    /// Toda tabela e visão de um banco novo (todas as migrações) tem linha
    /// aqui, e tudo daqui existe no banco.
    #[test]
    fn toda_tabela_do_banco_tem_classe() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let mut st = b.conn.prepare("SELECT name FROM sqlite_master WHERE type IN ('table', 'view')").unwrap();
        let no_banco: BTreeSet<String> = st.query_map([], |l| l.get(0)).unwrap().map(Result::unwrap).collect();
        let aqui: BTreeSet<String> = TABELAS.iter().map(|t| t.nome.to_string()).collect();
        let sem_classe: Vec<_> = no_banco.difference(&aqui).collect();
        assert!(sem_classe.is_empty(), "tabela sem classe no dados::esquema: {sem_classe:?}");
        let sobrando: Vec<_> = aqui.difference(&no_banco).collect();
        assert!(sobrando.is_empty(), "no dados::esquema, mas nenhuma migração cria: {sobrando:?}");
    }

    /// 0.9.19 Beta (010, T002): as tabelas da migração 0035 já existem, mas o código que grava nelas chega nas tarefas
    /// seguintes (o registro plano na T004, a criação da loja e as contas de gerente na T005, o convite na T006a). Até
    /// lá elas são as únicas tabelas sem escritor além das visões. Cada uma sai daqui quando ganhar o escritor (o teste
    /// abaixo reprova se uma daqui ganhar escritor e continuar na lista). Desde a T031 (016) ela está vazia: toda tabela
    /// local tem escritor; uma tabela nova sem escritor entra aqui até ganhar o dela.
    const AINDA_SEM_ESCRITOR: &[&str] = &[];

    /// T006b (P4): as tabelas do registro da cadeia de antes (a raiz-caixa), que ficaram na estrutura sem escritor
    /// (nenhuma migração nova na Beta). Ninguém volta a gravar nelas (o teste das dependências segura).
    const SEM_USO_DESDE_A_BETA: &[&str] = &["caixa_aprovado", "caixa_retirado"];

    #[test]
    fn cada_tabela_uma_vez_escritores_em_ordem_e_visao_sem_escritor() {
        let mut vistas = BTreeSet::new();
        for t in TABELAS.iter().chain(TEMPORARIAS) {
            assert!(vistas.insert(t.nome), "{} aparece duas vezes", t.nome);
            assert!(t.escritores.windows(2).all(|w| w[0] < w[1]), "{}: escritores fora de ordem", t.nome);
            let sem_escritor_ainda = AINDA_SEM_ESCRITOR.contains(&t.nome) || SEM_USO_DESDE_A_BETA.contains(&t.nome);
            assert!(!sem_escritor_ainda || t.classe == Local, "{}: só uma tabela local fica sem escritor", t.nome);
            assert_eq!(
                t.classe == Derivada || sem_escritor_ainda,
                t.escritores.is_empty(),
                "{}: só a visão não tem escritor (e as da Beta que ainda esperam o dele: AINDA_SEM_ESCRITOR)",
                t.nome
            );
        }
        for nome in AINDA_SEM_ESCRITOR.iter().chain(SEM_USO_DESDE_A_BETA) {
            assert!(TABELAS.iter().any(|t| t.nome == *nome), "{nome} não é tabela do esquema: tire-a da lista");
        }
    }

    /// Passo 5.2 (contrato C2): toda coluna com classe própria existe numa
    /// tabela que viaja, não é da chave primária, e a derivada tem quem a
    /// alimente.
    #[test]
    fn colunas_com_classe_existem_e_tem_quem_as_refaca() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let mut vistas = BTreeSet::new();
        for col in COLUNAS {
            assert!(vistas.insert((col.tabela, col.nome)), "{}.{} aparece duas vezes", col.tabela, col.nome);
            assert!(QUE_VIAJAM.contains(&col.tabela), "{}: só tabela que viaja tem coluna com classe", col.tabela);
            let (todas, chave) = crate::sync::colunas_da_tabela(&b.conn, col.tabela).unwrap();
            assert!(todas.iter().any(|x| x == col.nome), "{}.{} não existe", col.tabela, col.nome);
            assert!(!chave.iter().any(|x| x == col.nome), "{}.{} é da chave: tem de viajar", col.tabela, col.nome);
            if let ClasseDaColuna::Derivada(d) = col.classe {
                assert!(ALIMENTAM.iter().any(|a| a.2 == d), "{}.{}: ninguém alimenta {d:?}", col.tabela, col.nome);
            }
        }
        for (tabela, coluna, _) in ALIMENTAM {
            assert!(QUE_VIAJAM.contains(tabela), "{tabela} alimenta um derivado mas não viaja");
            let (todas, _) = crate::sync::colunas_da_tabela(&b.conn, tabela).unwrap();
            assert!(todas.iter().any(|x| x == coluna), "{tabela}.{coluna} não existe");
        }
    }

    /// Passo 5.2 (ARQ-10, contrato C2: "coluna derivada no gatilho falha"):
    /// os gatilhos da troca são gerados do esquema; nenhuma coluna que não
    /// viaja vai no conteúdo da alteração.
    #[test]
    fn nenhuma_coluna_que_nao_viaja_vai_nos_gatilhos() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        let gatilhos: Vec<(String, String)> = b
            .conn
            .prepare(
                "SELECT tbl_name, sql FROM sqlite_master WHERE type = 'trigger' AND name LIKE 'sync\\_%' ESCAPE '\\'",
            )
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for t in QUE_VIAJAM {
            assert_eq!(gatilhos.iter().filter(|g| g.0 == *t).count(), 3, "{t}: os três gatilhos da troca");
        }
        for col in COLUNAS {
            for (_, sql) in gatilhos.iter().filter(|g| g.0 == col.tabela) {
                for prefixo in ["NEW", "OLD"] {
                    let no_conteudo = format!("'{}', {prefixo}.\"{}\"", col.nome, col.nome);
                    assert!(!sql.contains(&no_conteudo), "{}.{} vai no gatilho: {sql}", col.tabela, col.nome);
                }
            }
        }
    }

    #[test]
    fn o_dono_e_o_escritor_unico() {
        let de = |n: &str| TABELAS.iter().find(|t| t.nome == n).unwrap();
        assert_eq!(de("venda").dono(), Some("vendas"));
        assert_eq!(de("config").dono(), None, "config tem mais de um escritor (ARQ-01)");
        assert_eq!(de("vale_saldo").dono(), None);
    }
}
