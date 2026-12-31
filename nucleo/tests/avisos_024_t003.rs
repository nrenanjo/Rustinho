//! 024 T003 (`04` §2.3 e §3.1): cada aviso do núcleo com a classe, a frase e os botões. Tudo pelo que chega às telas (o
//! JSON do `avisos_do_dia`); as situações são montadas direto no banco. Os que dependem do Google Drive, da conta de
//! gerente ou da loja da Beta estão em `src/servico/avisos/testes_024.rs`, e o do convite do gerente em
//! `src/troca/sync/testes_p4_beta.rs`.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{avisos, config, supervisao, sync, usuarios};
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// O arquivo dos avisos, sem os testes dele.
fn fonte() -> &'static str {
    include_str!("../src/servico/avisos.rs").split("#[cfg(test)]").next().unwrap()
}

/// `04` §3.1 (a classe, e o grave dito na coluna dela) e §3.5 (a lista única do que está parado). O que termina em ponto
/// leva depois o número da queda, a pessoa ou o caixa.
const TABELA: &[(&str, &str, bool, bool)] = &[
    ("fechamento_inesperado.", "acao", false, false),
    ("queda_sem_pendencia.", "informa", false, false),
    ("senha.", "acao", false, false),
    ("receber", "dia", false, false),
    ("pagar", "dia", false, false),
    ("cheques", "dia", false, false),
    ("encomendas", "dia", false, false),
    ("encomendas_numero_repetido", "acao", false, false),
    ("oficina_prontas", "dia", false, false),
    ("oficina_atrasadas", "dia", false, false),
    ("conflitos", "acao", false, false),
    ("vale_acertado_a_mais", "acao", false, false),
    ("codigos_bloqueio", "acao", true, false),
    ("codigos", "acao", false, false),
    ("codigos_pendentes", "acao", false, false),
    ("fiscal_loja", "acao", false, false),
    ("fiscal_notas", "acao", false, true),
    ("xml_pendencias", "acao", false, false),
    ("xml_lote_feito", "noticia", false, false),
    ("xml_certezas", "noticia", false, false),
    ("troca_parada", "acao", true, true),
    ("troca_tentando", "acao", false, false),
    ("troca_voltou", "informa", false, false),
    ("outra_loja", "acao", false, false),
    ("referencias", "acao", false, false),
    ("referencias_atrasadas", "informa", false, false),
    ("nao_enviadas.", "acao", false, false),
    ("pendencias", "acao", false, false),
    ("backup", "acao", false, false),
    ("backup_nuvem", "acao", false, true),
    ("backup_protecao", "acao", false, false),
    ("restauracao_interrompida", "acao", true, true),
    ("gaveta_da_restauracao", "acao", false, false),
    ("gaveta_de_outro_computador", "acao", false, false),
    ("p4.aprovar_este_caixa", "acao", false, true),
    ("p4.limite_da_loja", "acao", false, false),
    ("p4.assinado_por_desconhecida", "acao", false, false),
    ("p4.loja_sem_gerente", "acao", true, false),
    ("compatibilidade.", "acao", false, true),
    ("sem_contato.", "acao", false, false),
    ("banco_defeito", "estado", false, true),
    // 024 T005, com os testes em `rascunhos_024_t005.rs`.
    ("rascunhos_desativados", "acao", false, false),
    ("caixa_entrou.", "noticia", false, false),
    // O operador perto de sair por falta de uso, com os testes em `servico/testes_contas_paradas.rs`.
    ("conta_parada.", "dia", false, false),
    ("relogio_contas", "acao", true, false),
    // 024 T006, com os testes em `compras_024_t006.rs`.
    ("arquivos_sem_cnpj", "acao", false, true),
    ("notas_outro_cnpj", "acao", false, true),
];

fn linha_da_tabela(id: &str) -> (&'static str, &'static str, bool, bool) {
    *TABELA.iter().find(|l| if l.0.ends_with('.') { id.starts_with(l.0) } else { l.0 == id }).expect(id)
}

/// Um banco novo com estas linhas, sem conferir as chaves entre tabelas (só interessa o que o aviso lê).
fn banco(sql: &str) -> Banco {
    let b = Banco::em_memoria().unwrap();
    b.conn.pragma_update(None, "foreign_keys", false).unwrap();
    b.conn.execute_batch(sql).unwrap();
    b
}

fn do_dia(b: &Banco) -> Vec<Value> {
    serde_json::to_value(avisos::do_dia(&b.conn).unwrap()).unwrap().as_array().unwrap().clone()
}

fn um(b: &Banco, id: &str) -> Value {
    let lista = do_dia(b);
    let ids: Vec<_> = lista.iter().map(|a| a["id"].clone()).collect();
    lista.iter().find(|a| a["id"] == id).unwrap_or_else(|| panic!("falta o aviso {id}: {ids:?}")).clone()
}

/// O botão numa linha: "nome | o que faz | função/seção/vista | o que acende".
fn botao(b: &Value) -> String {
    let t = |c: &str| b[c].as_str().unwrap().to_string();
    let destino = format!("{}/{}/{}", t("funcao"), t("secao"), t("vista"));
    format!("{} | {} | {destino} | {}", t("nome"), t("acao"), t("alvo"))
}

/// A classe (e o resto da linha da tabela), a frase e os botões deste aviso.
fn conferir(a: &Value, frase: &str, botoes: &[&str]) {
    let id = a["id"].as_str().unwrap();
    let (_, classe, grave, parado) = linha_da_tabela(id);
    assert_eq!(a["frase"], frase, "a frase de {id}");
    assert_eq!(a["classe"], classe, "a classe de {id}");
    assert_eq!((&a["grave"], &a["parado"]), (&json!(grave), &json!(parado)), "grave e parado de {id}");
    let vieram: Vec<String> = a["botoes"].as_array().unwrap().iter().map(botao).collect();
    assert_eq!(vieram, botoes, "os botões de {id}");
    assert_eq!(a["guardado"], false, "{id}: quem dispensa é a T004");
    assert!(!a["assunto"].as_str().unwrap().is_empty(), "{id} sem assunto");
}

fn conta(tabela: &str, id: &str, dias: i64) -> String {
    let quem = if tabela == "conta_receber" { ("cliente_id, ", "'c1', ") } else { ("", "") };
    format!(
        "INSERT INTO {tabela} (id, {}valor, vencimento, criado_em, dispositivo)
         VALUES ('{id}', {}12345, date('now', 'localtime', '{dias} days'), '2026-12-01', 'd1');",
        quem.0, quem.1
    )
}

fn os(id: &str, situacao: &str, previsao: &str) -> String {
    format!(
        "INSERT INTO ordem_servico (id, numero, dispositivo, caixa_nome, situacao, previsao, criado_em, atualizado_em)
         VALUES ('{id}', 1, 'd1', 'Caixa 1', '{situacao}', {previsao}, '2026-12-01', '2026-12-01');"
    )
}

fn encomenda(id: &str, numero: i64, situacao: &str, dispositivo: &str) -> String {
    format!(
        "INSERT INTO encomenda (id, numero, descricao, quantidade, situacao, criado_em, atualizado_em, dispositivo)
         VALUES ('{id}', {numero}, 'Farol', 1000, '{situacao}', '2026-12-01', '2026-12-01', '{dispositivo}');"
    )
}

fn cheque(id: &str) -> String {
    format!(
        "INSERT INTO cheque (id, valor, bom_para, situacao, criado_em, dispositivo)
         VALUES ('{id}', 5000, date('now', 'localtime', '-1 days'), 'carteira', '2026-12-01', 'd1');"
    )
}

fn guardado(chave: &str, valor: &str) -> String {
    format!("INSERT OR REPLACE INTO config (chave, valor) VALUES ('{chave}', '{valor}');")
}

/// Um caixa da loja; `ha` é há quanto tempo ele trocou dados e confirmou a versão.
fn caixa(id: &str, nome: &str, esquema: i64, ha: &str) -> String {
    format!(
        "INSERT INTO sync_par (dispositivo, nome, esquema, compativel_em, sincronizado_em)
         VALUES ('{id}', '{nome}', {esquema}, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
                 strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '{ha}'));"
    )
}

fn pendencia(lado: &str, caixa: &str, n: i64) -> String {
    (0..n)
        .map(|i| {
            format!(
                "INSERT INTO sync_pendencia (lado, par, origem, alteracao_id, motivo, criado_em, atualizado_em)
                 VALUES ('{lado}', '{caixa}', '{caixa}', 'a{i}', 'erro_aplicacao', '2026-12-01', '2026-12-01');"
            )
        })
        .collect()
}

/// Todo aviso que o código sabe criar, pelo `id` (o que varia fica de fora, a partir do ponto).
fn ids_do_codigo() -> BTreeSet<String> {
    let mut ids = BTreeSet::new();
    for (onde, _) in fonte().match_indices("Aviso::simples(") {
        let mut resto = fonte()[onde + "Aviso::simples(".len()..].trim_start().trim_start_matches('&');
        if resto.starts_with("id,") {
            resto = fonte()[..onde].rsplit("let id = ").next().unwrap();
        }
        let resto = resto.strip_prefix("format!(").unwrap_or(resto);
        let texto =
            resto.strip_prefix('"').expect("o id de todo aviso está escrito no lugar").split('"').next().unwrap();
        let texto = texto
            .replace("{FECHAMENTO_INESPERADO}", avisos::FECHAMENTO_INESPERADO)
            .replace("{QUEDA_SEM_PENDENCIA}", avisos::QUEDA_SEM_PENDENCIA);
        ids.insert(texto.split('{').next().unwrap().to_string());
    }
    ids
}

#[test]
fn t003_os_avisos_do_codigo_sao_os_da_tabela() {
    let da_tabela: BTreeSet<String> = TABELA.iter().map(|l| l.0.to_string()).collect();
    assert_eq!(da_tabela.len(), 47);
    assert_eq!(
        ids_do_codigo(),
        da_tabela,
        "um aviso novo entra na tabela do `04` §3.1 com a classe, a frase e os botões"
    );

    // Nenhum nasce sem a frase e os botões.
    let trechos: Vec<&str> = fonte().split("Aviso::simples(").skip(1).collect();
    for t in trechos {
        assert!(t.contains(".pilula("), "aviso sem frase nem botões: {}", t.chars().take(60).collect::<String>());
    }
}

/// A classe de cada um, lida da lista do código (a mesma que todo aviso usa ao nascer).
#[test]
fn t003_a_classe_de_cada_um_e_a_da_tabela() {
    let lista = fonte().split_once("pub const REGRAS").expect("a lista das classes").1.split_once("];").unwrap().0;
    let mut do_codigo = Vec::new();
    for linha in lista.lines().map(str::trim).filter(|l| l.starts_with("regra(")) {
        let id = linha.split('"').nth(1).unwrap().to_string();
        let classe = linha.split(", ").nth(1).unwrap().split(')').next().unwrap().to_lowercase();
        do_codigo.push((id, classe, linha.contains(".grave()"), linha.contains(".parado()")));
    }
    let da_tabela: Vec<_> = TABELA.iter().map(|(i, c, g, p)| (i.to_string(), c.to_string(), *g, *p)).collect();
    assert_eq!(do_codigo, da_tabela);
}

#[test]
fn t003_o_dinheiro_do_dia() {
    let receber = "Ver crediário | abrir | receber// | parcela:";
    let b = banco(
        &(conta("conta_receber", "r1", 0) + &conta("conta_receber", "r2", 0) + &conta("conta_receber", "r0", -3)),
    );
    let a = um(&b, "receber");
    conferir(&a, "2 parcelas para receber hoje. 1 atrasada.", &[&format!("{receber}r0")]);
    assert_eq!(a["marca"], a["dia"], "o lembrete do dia é um por dia");
    // Os campos das telas de hoje continuam como eram.
    let vencimento = "vencido R$ 123,45 de 1 cliente";
    assert_eq!((&a["titulo"], &a["texto"]), (&json!("Hoje"), &json!("2 parcelas a receber · R$ 246,90")));
    assert_eq!(
        (&a["atraso"], &a["funcao"], &a["acao"]),
        (&json!(vencimento), &json!("vender"), &json!("Ver crediário"))
    );
    assert_eq!((&a["categoria"], &a["secao"], &a["alvo"]), (&json!("informativa"), &json!(""), &json!("")));
    assert_eq!(a["resumo"], format!("Hoje — 2 parcelas a receber · R$ 246,90 · {vencimento}"));

    let b = banco(&conta("conta_receber", "r1", 0));
    conferir(&um(&b, "receber"), "1 parcela para receber hoje.", &[&format!("{receber}r1")]);
    let b = banco(&(conta("conta_receber", "r1", -1) + &conta("conta_receber", "r2", -2)));
    conferir(&um(&b, "receber"), "2 parcelas atrasadas para receber.", &[&format!("{receber}r2")]);

    let pagar = "Ver contas a pagar | abrir | financeiro/pagar/abertas | conta:";
    let b = banco(&(conta("conta_pagar", "p1", 0) + &conta("conta_pagar", "p2", -1) + &conta("conta_pagar", "p3", -2)));
    conferir(&um(&b, "pagar"), "1 conta vence hoje. 2 vencidas.", &[&format!("{pagar}p3")]);
    let b = banco(&(conta("conta_pagar", "p1", 0) + &conta("conta_pagar", "p2", 0) + &conta("conta_pagar", "p3", -2)));
    conferir(&um(&b, "pagar"), "2 contas vencem hoje. 1 vencida.", &[&format!("{pagar}p3")]);
    let b = banco(&conta("conta_pagar", "p3", -2));
    conferir(&um(&b, "pagar"), "1 conta vencida para pagar.", &[&format!("{pagar}p3")]);

    let cheques = "Ver cheques | abrir | financeiro/cheques/ | cheque:q1";
    conferir(&um(&banco(&cheque("q1")), "cheques"), "1 cheque já pode ser depositado.", &[cheques]);
    let b = banco(&(cheque("q1") + &cheque("q2")));
    conferir(&um(&b, "cheques"), "2 cheques já podem ser depositados.", &[cheques]);
    // O valor em dinheiro nunca está na frase (o olho pode estar fechado).
    assert!(fonte().split_once("pub mod frases {").is_some_and(|f| !f
        .1
        .split_once("\n}\n")
        .unwrap()
        .0
        .contains("dinheiro(")));
}

/// O botão acende a mais antiga das que faltam: nunca uma já paga, uma cancelada ou um cheque que já saiu da carteira.
#[test]
fn t003_o_botao_acende_a_que_falta_resolver() {
    let alvo = |b: &Banco, id: &str| um(b, id)["botoes"][0]["alvo"].clone();
    for (tabela, id, o_que) in [("conta_receber", "receber", "parcela"), ("conta_pagar", "pagar", "conta")] {
        let contas =
            [("a_paga", -9), ("b_cancelada", -8), ("z_antiga", -5), ("c_nova", -1)].map(|(c, d)| conta(tabela, c, d));
        let b = banco(&format!(
            "{}
             UPDATE {tabela} SET cancelado_em = '2026-12-02' WHERE id = 'b_cancelada';
             INSERT INTO recebimento (id, cliente_id, numero, dispositivo, caixa_nome, forma, valor, criado_em)
                  VALUES ('r', 'c1', 1, 'd1', 'Caixa 1', 'dinheiro', 12345, '2026-12-02');
             INSERT INTO recebimento_parcela (id, recebimento_id, conta_id, valor) VALUES ('rp', 'r', 'a_paga', 12345);
             INSERT INTO pagamento (id, conta_pagar_id, data, valor, criado_em, dispositivo)
                  VALUES ('p', 'a_paga', '2026-12-02', 12345, '2026-12-02', 'd1');",
            contas.concat()
        ));
        assert_eq!(alvo(&b, id), format!("{o_que}:z_antiga"));
    }
    let b = banco(
        &(cheque("a_depositado")
            + &cheque("b_novo")
            + &cheque("z_antigo")
            + "UPDATE cheque SET situacao = 'depositado', bom_para = '2026-12-01' WHERE id = 'a_depositado';
               UPDATE cheque SET bom_para = '2026-12-02' WHERE id = 'z_antigo';"),
    );
    assert_eq!(alvo(&b, "cheques"), "cheque:z_antigo");
}

#[test]
fn t003_encomendas_e_oficina() {
    let ver = |alvo: &str| format!("Ver encomendas | abrir | estoque/encomendas/ | {alvo}");
    let b = banco(&encomenda("e1", 1, "chegou", "d1"));
    conferir(&um(&b, "encomendas"), "1 peça chegou. Avise o cliente.", &[&ver("encomenda:e1")]);
    let b = banco(&(encomenda("e1", 1, "aberta", "d1") + &encomenda("e2", 2, "aberta", "d1")));
    conferir(&um(&b, "encomendas"), "2 encomendas para pedir.", &[&ver("")]);
    let tres = [("e1", "chegou"), ("e2", "chegou"), ("e3", "aberta")];
    let b = banco(&tres.iter().enumerate().map(|(i, e)| encomenda(e.0, i as i64, e.1, "d1")).collect::<String>());
    conferir(&um(&b, "encomendas"), "2 peças chegaram. Avise os clientes. 1 encomenda para pedir.", &[&ver("")]);

    let b = banco(
        &(guardado("dispositivo_id", "d1")
            + &encomenda("e1", 12, "pedida", "d1")
            + &encomenda("e2", 12, "pedida", "d2")),
    );
    let repetido = um(&b, "encomendas_numero_repetido");
    conferir(&repetido, "Duas encomendas têm o número 12. Confira de quem é cada uma.", &[&ver("encomenda:e2")]);
    assert_eq!(repetido["marca"], "", "não é lembrete do dia: fica até se resolver");

    let b = banco(&os("o1", "pronta", "NULL"));
    conferir(
        &um(&b, "oficina_prontas"),
        "1 carro pronto para entregar.",
        &["Ver prontas | abrir | oficina//prontas | "],
    );
    let ontem = "date('now', 'localtime', '-1 days')";
    let b = banco(&(os("o1", "pronta", ontem) + &os("o2", "pronta", "NULL") + &os("o3", "aprovada", ontem)));
    let prontas = um(&b, "oficina_prontas");
    conferir(&prontas, "2 carros prontos para entregar.", &["Ver prontas | abrir | oficina//prontas | "]);
    assert_eq!(prontas["texto"], "2 carros prontos para entregar");
    // A conta das atrasadas é a de hoje: pela data, e a que está pronta não atrasa.
    let atrasadas = um(&b, "oficina_atrasadas");
    conferir(&atrasadas, "1 OS passou da previsão.", &["Ver abertas | abrir | oficina//abertas | "]);
    assert_eq!(atrasadas["atraso"], "1 OS passou da previsão", "o plural errado (\"1 OS passaram\") acabou");
    let hoje = "date('now', 'localtime')";
    let b = banco(&(os("o1", "orcamento", ontem) + &os("o2", "aprovada", ontem) + &os("o3", "aprovada", hoje)));
    let atrasadas = um(&b, "oficina_atrasadas");
    conferir(&atrasadas, "2 OS passaram da previsão.", &["Ver abertas | abrir | oficina//abertas | "]);
    assert!(do_dia(&b).iter().all(|a| a["id"] != "oficina" && a["id"] != "oficina_prontas"));
}

#[test]
fn t003_diferencas_vales_e_codigos() {
    let conflito = |tabela: &str, id: i64| {
        format!(
            "INSERT INTO sync_conflito (id, tabela, chave, ficou, perdeu, dispositivo, quando)
             VALUES ({id}, '{tabela}', '[\"x{id}\"]', '{{}}', '{{}}', 'd2', '2026-12-01');"
        )
    };
    let ver = |alvo: &str| format!("Ver | abrir | pecas/duplicatas/diferencas | {alvo}");
    let b = banco(&conflito("pessoa", 7));
    conferir(&um(&b, "conflitos"), "1 diferença entre caixas espera sua escolha.", &[&ver("conflito:7")]);
    let b = banco(&(conflito("pessoa", 7) + &conflito("pessoa", 8)));
    conferir(&um(&b, "conflitos"), "2 diferenças entre caixas esperam sua escolha.", &[&ver("")]);

    let vale = |n: i64| {
        format!(
            "INSERT INTO vale (id, numero, dispositivo, caixa_nome, cliente_id, cliente_nome, valor, criado_em, acertado)
             VALUES ('v{n}', {n}, 'd1', 'Caixa 1', 'marina', 'Marina', 3000, '2026-12-01', 500);"
        )
    };
    let ver = "Ver crediário | abrir | receber// | pessoa:marina";
    let b = banco(&vale(31));
    conferir(&um(&b, "vale_acertado_a_mais"), "O vale 31 de Marina foi acertado a mais.", &[ver]);
    let b = banco(&(vale(31) + &vale(32)));
    conferir(&um(&b, "vale_acertado_a_mais"), "2 vales foram acertados a mais.", &[ver]);

    let b = banco(&guardado("codigos_bloqueio", "copia"));
    conferir(
        &um(&b, "codigos_bloqueio"),
        "Este caixa está sem poder dar códigos às peças.",
        &["Resolver | abrir | pecas/duplicatas/identificar | "],
    );

    let peca = |id: &str, codigo: i64| {
        format!(
            "INSERT INTO produto (id, codigo, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('{id}', '{codigo}', 'Peça {id}', '2026-12-01', '2026-12-01', 'd1');"
        )
    };
    let ver = |alvo: &str| format!("Ver | abrir | pecas/duplicatas/codigos | {alvo}");
    let b = banco(&(peca("a", 10) + &peca("b", 10)));
    conferir(&um(&b, "codigos"), "1 código é de mais de uma peça.", &[&ver("codigo:interno|10")]);
    let b = banco(&(peca("a", 10) + &peca("b", 10) + &peca("c", 11) + &peca("d", 11)));
    conferir(&um(&b, "codigos"), "2 códigos são de mais de uma peça.", &[&ver("")]);
}

#[test]
fn t003_notas_de_compra_e_xml() {
    let compra = |id: &str, situacao: &str, autorizacao: &str| {
        format!(
            "INSERT INTO compra (id, situacao, xml, autorizacao, criado_em, dispositivo)
             VALUES ('{id}', '{situacao}', '<nfe/>', '{autorizacao}', '2026-12-01', 'd1');"
        )
    };
    let b = banco(&compra("c1", "lancada", "confirmada_gerente"));
    conferir(
        &um(&b, "fiscal_loja"),
        "Faltam dados da loja para a conferência fiscal.",
        &["Informar UF e CNPJ | guia | configuracoes/loja/ | requisito:loja.uf_cnpj"],
    );
    let ver = |alvo: &str| format!("Conferir | abrir | compras//aguardando_autorizacao | {alvo}");
    let b = banco(&compra("c1", "rascunho", "pendente"));
    conferir(&um(&b, "fiscal_notas"), "1 nota espera a conferência no portal da NF-e.", &[&ver("c1")]);
    let b = banco(&(compra("c1", "rascunho", "pendente") + &compra("c2", "rascunho", "pendente")));
    conferir(&um(&b, "fiscal_notas"), "2 notas esperam a conferência no portal da NF-e.", &[&ver("")]);

    let item = |id: &str| format!("INSERT INTO xml_pendencia_identificacao (id, descricao) VALUES ('{id}', 'Vela');");
    let resolver = "Resolver com o assistente | abrir | pecas/pendencias_xml/ | ";
    conferir(&um(&banco(&item("x")), "xml_pendencias"), "1 item de XML espera virar peça.", &[resolver]);
    let b = banco(&(item("x") + &item("y")));
    conferir(&um(&b, "xml_pendencias"), "2 itens de XML esperam virar peça.", &[resolver]);

    let lote = |id: &str, tipo: &str, n: i64| {
        let itens: String = (0..n)
            .map(|i| {
                format!(
                    "INSERT INTO xml_lote_item (lote_id, ordem, pendencia_id, acao, caminho)
                     VALUES ('{id}', {i}, 'p{i}', 'ligar', 'codigo_fornecedor');"
                )
            })
            .collect();
        format!("INSERT INTO xml_lote (id, tipo, quando) VALUES ('{id}', '{tipo}', '2026-12-20T10:00:00Z'); {itens}")
    };
    let b = banco(&(lote("l1", "novas", 2) + &lote("l2", "certezas", 2)));
    let feito = um(&b, "xml_lote_feito");
    conferir(
        &feito,
        "2 itens associados a peças que já existiam.",
        &["Abrir Compras | abrir | compras// | ", "Desfazer | desfazer_lote | // | lote:l1"],
    );
    let certezas = um(&b, "xml_certezas");
    conferir(
        &certezas,
        "Associei 2 itens a peças que já existiam. Só havia um caminho.",
        &["Ver a lista | abrir | pecas/pendencias_xml/lote | lote:l2", "Desfazer | desfazer_lote | // | lote:l2"],
    );
    assert_eq!((&feito["marca"], &certezas["marca"]), (&json!("lote:l1"), &json!("lote:l2")), "a novidade é por lote");
}

#[test]
fn t003_a_troca_entre_caixas() {
    let agora = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')";
    let b = Banco::em_memoria().unwrap();
    let quando: String = b.conn.query_row(&format!("SELECT {agora}"), [], |l| l.get(0)).unwrap();
    let recusa = json!({ "nome": "Balcão 3", "endereco": "10.0.0.3", "quando": quando, "loja": "outra" });
    config::gravar(&b.conn, "sync_outra_loja", &recusa.to_string()).unwrap();
    let a = um(&b, "outra_loja");
    assert_eq!(a["frase"], "Balcão 3 é de outra loja. Os dados dele não entram aqui.");
    assert_eq!(
        (&a["classe"], &a["grave"], &a["parado"]),
        (&json!("acao"), &json!(true), &json!(false)),
        "o 2º ponto é grave"
    );
    assert_eq!(botao(&a["botoes"][0]), "Ver | abrir | configuracoes/caixas/caixas | endereco:10.0.0.3");

    let ver = "Ver | abrir | configuracoes/caixas/caixas | ";
    for (n, frase) in
        [("1", "1 registro veio incompleto de outro caixa."), ("2", "2 registros vieram incompletos de outro caixa.")]
    {
        conferir(&um(&banco(&guardado("sync_quebradas", n)), "referencias"), frase, &[ver]);
    }
    for (n, frase) in [
        ("1", "1 registro ainda está chegando de outro caixa. Nada está bloqueado."),
        ("2", "2 registros ainda estão chegando de outro caixa. Nada está bloqueado."),
    ] {
        conferir(&um(&banco(&guardado("sync_atrasadas", n)), "referencias_atrasadas"), frase, &[]);
    }

    let versao = |id: &str| format!("Ver | abrir | configuracoes/caixas/versao | caixa:{id}");
    let b = banco(&(caixa("d3", "Balcão 3", 99, "-1 minutes") + &pendencia("nao_enviada", "d3", 4)));
    let a = um(&b, "nao_enviadas.d3");
    conferir(&a, "Balcão 3 precisa de atualização para receber 4 mudanças.", &[&versao("d3")]);
    assert_eq!((&a["assunto"], &a["juntos"]), (&json!("nao_enviadas"), &Value::Null));
    let b = banco(&(caixa("d3", "Balcão 3", 99, "-1 minutes") + &pendencia("nao_enviada", "d3", 1)));
    conferir(&um(&b, "nao_enviadas.d3"), "Balcão 3 precisa de atualização para receber 1 mudança.", &[&versao("d3")]);

    let ver = |alvo: &str| format!("Ver | abrir | configuracoes/caixas/pendencias | {alvo}");
    let b = banco(&pendencia("recebida", "d3", 3));
    conferir(&um(&b, "pendencias"), "3 mudanças de outro caixa não entraram aqui.", &[&ver("")]);
    let b = banco(&pendencia("recebida", "d3", 1));
    conferir(&um(&b, "pendencias"), "1 mudança de outro caixa não entrou aqui.", &[&ver("pendencia:a0")]);

    let b = banco(&caixa("d3", "Balcão 3", 10, "-1 minutes"));
    conferir(
        &um(&b, "compatibilidade.d3"),
        "Balcão 3 está desatualizado. Rascunhos novos de OS estão parados.",
        &[&versao("d3")],
    );

    let ligada = guardado("sync_ligado", "1");
    let b = banco(&(ligada.clone() + &caixa("d3", "Balcão 3", 99, "-30 hours")));
    conferir(&um(&b, "sem_contato.d3"), "Balcão 3 está há 30 horas sem trocar dados.", &[&versao("d3")]);
    // Dois caixas na mesma situação: uma frase que fala dos dois, com o botão que mostra todos.
    let b = banco(&(ligada + &caixa("d3", "Balcão 3", 99, "-30 hours") + &caixa("d4", "Balcão 4", 99, "-73 hours")));
    let (a, outro) = (um(&b, "sem_contato.d3"), um(&b, "sem_contato.d4"));
    assert_eq!(outro["frase"], "Balcão 4 está há 3 dias sem trocar dados.");
    assert_eq!((&a["assunto"], &a["juntos"]), (&outro["assunto"], &outro["juntos"]), "os dois viram uma pílula só");
    assert_eq!(a["juntos"]["frase"], "2 caixas estão sem trocar dados.");
    assert_eq!(botao(&a["juntos"]["botao"]), "Ver caixas | abrir | configuracoes/caixas/versao | ");

    let desconhecida = "Um gerente que este caixa não conhece mudou a loja. Confira.";
    let b = banco(
        &(caixa("d3", "Balcão 3", 99, "-1 minutes") + &guardado(&format!("{}:d3", sync::CHAVE_P4_DESCONHECIDOS), "2")),
    );
    let aprovados = "Ver aprovados | abrir | configuracoes/caixas/aprovados | ";
    conferir(&um(&b, "p4.assinado_por_desconhecida"), desconhecida, &[aprovados]);

    let contas: String = (0..80)
        .map(|i| format!("INSERT INTO conta_evento VALUES ('r{i}', 'c{i}', 1, '', 'criacao', '{{}}', '2026-12-01');"))
        .collect();
    conferir(
        &um(&banco(&contas), "p4.limite_da_loja"),
        "A loja chegou ao limite de contas de gerente. Conte isso ao suporte do Rustinho.",
        &["Ver | abrir | configuracoes/caixas/caixas | "],
    );
}

/// Toda frase que muda com a quantidade, no singular e no plural, letra por letra.
#[test]
fn t003_cada_frase_no_singular_e_no_plural() {
    use avisos::frases as f;
    let casos = [
        (f::receber(1, 0), "1 parcela para receber hoje."),
        (f::receber(2, 0), "2 parcelas para receber hoje."),
        (f::receber(1, 2), "1 parcela para receber hoje. 2 atrasadas."),
        (f::receber(2, 1), "2 parcelas para receber hoje. 1 atrasada."),
        (f::receber(0, 1), "1 parcela atrasada para receber."),
        (f::receber(0, 2), "2 parcelas atrasadas para receber."),
        (f::pagar(1, 0), "1 conta vence hoje."),
        (f::pagar(2, 0), "2 contas vencem hoje."),
        (f::pagar(1, 2), "1 conta vence hoje. 2 vencidas."),
        (f::pagar(2, 1), "2 contas vencem hoje. 1 vencida."),
        (f::pagar(0, 1), "1 conta vencida para pagar."),
        (f::pagar(0, 2), "2 contas vencidas para pagar."),
        (f::cheques(1), "1 cheque já pode ser depositado."),
        (f::cheques(2), "2 cheques já podem ser depositados."),
        (f::encomendas(1, 0), "1 peça chegou. Avise o cliente."),
        (f::encomendas(2, 0), "2 peças chegaram. Avise os clientes."),
        (f::encomendas(0, 1), "1 encomenda para pedir."),
        (f::encomendas(0, 2), "2 encomendas para pedir."),
        (f::encomendas(1, 2), "1 peça chegou. Avise o cliente. 2 encomendas para pedir."),
        (f::numero_repetido(&[(12, 2)]), "Duas encomendas têm o número 12. Confira de quem é cada uma."),
        (f::numero_repetido(&[(12, 3)]), "3 encomendas têm o número 12. Confira de quem é cada uma."),
        (
            f::numero_repetido(&[(12, 2), (15, 3)]),
            "2 números de encomenda estão repetidos. Confira de quem é cada uma.",
        ),
        (f::oficina_prontas(1), "1 carro pronto para entregar."),
        (f::oficina_prontas(2), "2 carros prontos para entregar."),
        (f::oficina_atrasadas(1), "1 OS passou da previsão."),
        (f::oficina_atrasadas(2), "2 OS passaram da previsão."),
        (f::conflitos(1), "1 diferença entre caixas espera sua escolha."),
        (f::conflitos(2), "2 diferenças entre caixas esperam sua escolha."),
        (f::vale(31, "Marina", 1), "O vale 31 de Marina foi acertado a mais."),
        (f::vale(31, " ", 1), "O vale 31 foi acertado a mais."),
        (f::vale(31, "Marina", 2), "2 vales foram acertados a mais."),
        (f::codigos(1, 1), "1 código é de mais de uma peça."),
        (f::codigos(2, 2), "2 códigos são de mais de uma peça."),
        (f::codigos(1, 0), "1 código precisa da sua conferência."),
        (f::codigos(2, 1), "2 códigos precisam da sua conferência."),
        (f::fiscal_notas(1), "1 nota espera a conferência no portal da NF-e."),
        (f::fiscal_notas(2), "2 notas esperam a conferência no portal da NF-e."),
        (f::referencias(1), "1 registro veio incompleto de outro caixa."),
        (f::referencias(2), "2 registros vieram incompletos de outro caixa."),
        (f::referencias_atrasadas(1), "1 registro ainda está chegando de outro caixa. Nada está bloqueado."),
        (f::referencias_atrasadas(2), "2 registros ainda estão chegando de outro caixa. Nada está bloqueado."),
        (f::nao_enviadas("Balcão 3", 1), "Balcão 3 precisa de atualização para receber 1 mudança."),
        (f::nao_enviadas("Balcão 3", 4), "Balcão 3 precisa de atualização para receber 4 mudanças."),
        (f::nao_enviadas_juntos(2, 5), "2 caixas precisam de atualização para receber 5 mudanças."),
        (f::pendencias(1), "1 mudança de outro caixa não entrou aqui."),
        (f::pendencias(3), "3 mudanças de outro caixa não entraram aqui."),
        (f::sem_backup(2), "Faz 2 dias que a loja não guarda uma cópia."),
        (f::sem_drive(1), "Há 1 minuto nada chega ao Google Drive."),
        (f::sem_drive(119), "Há 119 minutos nada chega ao Google Drive."),
        (f::sem_drive(120), "Há 2 horas nada chega ao Google Drive."),
        (f::sem_drive(2880), "Há 2 dias nada chega ao Google Drive."),
        (f::compatibilidade("Balcão 3"), "Balcão 3 está desatualizado. Rascunhos novos de OS estão parados."),
        (f::compatibilidade_juntos(2), "2 caixas estão desatualizados. Rascunhos novos de OS estão parados."),
        (f::sem_contato("Balcão 3", "5 horas"), "Balcão 3 está há 5 horas sem trocar dados."),
        (f::sem_contato_juntos(2), "2 caixas estão sem trocar dados."),
        (f::rascunhos_desativados(1, "peca"), "Há uma ficha de peça guardada por um usuário desativado."),
        (f::rascunhos_desativados(1, "tipo novo"), "Há um trabalho guardado por um usuário desativado."),
        (f::rascunhos_desativados(3, "peca"), "Há 3 trabalhos guardados por usuários desativados."),
        (f::caixa_entrou("Caixa 3"), "Caixa 3 entrou na loja."),
        (f::caixas_entraram(2), "2 caixas entraram na loja."),
        (f::conta_parada("Bruno", 165, 15), "Bruno não entra há 165 dias. Faltam 15 dias para a conta sair da loja."),
        (f::conta_parada("Bruno", 179, 1), "Bruno não entra há 179 dias. Falta 1 dia para a conta sair da loja."),
        (f::arquivos_sem_cnpj(1), "1 arquivo espera o CNPJ da loja."),
        (f::arquivos_sem_cnpj(3), "3 arquivos esperam o CNPJ da loja."),
        (f::notas_outro_cnpj(1), "1 nota é de outro CNPJ."),
        (f::notas_outro_cnpj(2), "2 notas são de outro CNPJ."),
    ];
    for (veio, esperada) in &casos {
        assert_eq!(veio, esperada);
    }
    // Uma frase nova entra aqui: nenhuma função das frases fica sem conferência.
    let modulo = fonte().split_once("pub mod frases {").unwrap().1.split_once("\n}\n").unwrap().0;
    let aqui = include_str!("avisos_024_t003.rs");
    for nome in modulo.split("pub fn ").skip(1).map(|t| t.split('(').next().unwrap()) {
        // As duas da queda levam a hora: estão nos testes delas, com o texto inteiro.
        assert!(["queda", "fechamento"].contains(&nome) || aqui.contains(&format!("(f::{nome}(")), "{nome} sem caso");
    }
}

/// A3: vários do mesmo tipo viram uma frase só, que fala de todos, com o botão que mostra todos.
#[test]
fn t003_varios_do_mesmo_tipo_numa_frase_so() {
    let ver_caixas = "Ver caixas | abrir | configuracoes/caixas/versao | ";
    let versao = |id: &str| format!("Ver | abrir | configuracoes/caixas/versao | caixa:{id}");
    let juntos = |b: &Banco, ids: [&str; 2], frase: &str| {
        for id in ids {
            let a = um(b, id);
            assert_eq!(a["juntos"]["frase"], frase, "{id}");
            assert_eq!(botao(&a["juntos"]["botao"]), ver_caixas, "{id}");
        }
        assert_eq!(um(b, ids[0])["assunto"], um(b, ids[1])["assunto"], "uma pílula só");
    };

    // Os rascunhos de OS parados por dois caixas de versão antiga.
    let b = banco(&(caixa("d3", "Balcão 3", 10, "-1 minutes") + &caixa("d4", "Balcão 4", 10, "-1 minutes")));
    juntos(
        &b,
        ["compatibilidade.d3", "compatibilidade.d4"],
        "2 caixas estão desatualizados. Rascunhos novos de OS estão parados.",
    );
    let quatro = "Balcão 4 está desatualizado. Rascunhos novos de OS estão parados.";
    conferir(&um(&b, "compatibilidade.d4"), quatro, &[&versao("d4")]);

    // As mudanças que esperam dois caixas: a frase soma as dos dois, e cada um continua com a conta dele.
    let b = banco(
        &(caixa("d3", "Balcão 3", 99, "-1 minutes")
            + &caixa("d4", "Balcão 4", 99, "-1 minutes")
            + &pendencia("nao_enviada", "d3", 4)
            + &pendencia("nao_enviada", "d4", 1).replace("'a0'", "'z0'")),
    );
    juntos(&b, ["nao_enviadas.d3", "nao_enviadas.d4"], "2 caixas precisam de atualização para receber 5 mudanças.");
    let quatro = "Balcão 4 precisa de atualização para receber 1 mudança.";
    conferir(&um(&b, "nao_enviadas.d4"), quatro, &[&versao("d4")]);

    // Um caixa só: a frase é a dele, e não há a de todos.
    let b = banco(&(guardado("sync_ligado", "1") + &caixa("d3", "", 10, "-30 hours")));
    for id in ["compatibilidade.d3", "sem_contato.d3"] {
        assert_eq!(um(&b, id)["juntos"], Value::Null, "{id}");
    }
    let sem_nome = "Um caixa da loja está há 30 horas sem trocar dados.";
    conferir(&um(&b, "sem_contato.d3"), sem_nome, &[&versao("d3")]);

    // Dois números repetidos ao mesmo tempo, e um número em três encomendas. O botão acende a do outro caixa.
    let ver = |alvo: &str| format!("Ver encomendas | abrir | estoque/encomendas/ | {alvo}");
    let daqui = guardado("dispositivo_id", "d1");
    let doze = encomenda("e1", 12, "pedida", "d1") + &encomenda("e2", 12, "pedida", "d2");
    let b = banco(&(daqui.clone() + &doze + &encomenda("e3", 12, "aberta", "d3")));
    let frase = "3 encomendas têm o número 12. Confira de quem é cada uma.";
    conferir(&um(&b, "encomendas_numero_repetido"), frase, &[&ver("encomenda:e2")]);
    let quinze = encomenda("e4", 15, "pedida", "d1") + &encomenda("e5", 15, "chegou", "d2");
    let b = banco(&(daqui + &doze + &quinze));
    let a = um(&b, "encomendas_numero_repetido");
    let frase = "2 números de encomenda estão repetidos. Confira de quem é cada uma.";
    conferir(&a, frase, &[&ver("encomenda:e2")]);
    let texto = "Mesmo número em caixas diferentes: nº 12, nº 15. Confira de qual cliente é cada uma.";
    assert_eq!(a["texto"], texto, "a linha de hoje continua");
}

/// O aviso dos códigos conta três casos; a frase só fala em peça quando todos são de peça, e o botão abre a vista do
/// caso que há.
#[test]
fn t003_os_codigos_que_nao_sao_de_peca() {
    let ver = |vista: &str| format!("Ver | abrir | pecas/duplicatas/{vista} | ");
    let peca = |id: &str, codigo: i64, ativo: i64| {
        format!(
            "INSERT INTO produto (id, codigo, nome, ativo, criado_em, atualizado_em, dispositivo)
             VALUES ('{id}', '{codigo}', 'Peça {id}', {ativo}, '2026-12-01', '2026-12-01', 'd1');"
        )
    };
    let pessoa = |id: &str| {
        format!(
            "INSERT INTO pessoa (id, codigo, cliente, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('{id}', '77', 1, 'Pessoa {id}', '2026-12-01', '2026-12-01', 'd1');"
        )
    };
    let faixa = |inicio: i64, dono: &str| {
        format!(
            "INSERT INTO faixa_codigo (inicio, fim, dispositivo, geracao, distribuidor, criado_em)
             VALUES ({inicio}, {}, '{dono}', 'g', 'd1', '2026-12-01');",
            inicio + 100
        )
    };
    let um_caso = "1 código precisa da sua conferência.";
    let pessoas = pessoa("p") + &pessoa("q");
    conferir(&um(&banco(&pessoas), "codigos"), um_caso, &[&ver("codigos")]);
    let faixas = faixa(900_000, "d8") + &faixa(900_050, "d9");
    let so_faixas = do_dia(&banco(&faixas));
    assert!(so_faixas.iter().all(|a| a["id"] != "codigos"), "as faixas da versão anterior não prendem nenhum código");
    let juntada = peca("a", 10, 1)
        + &peca("b", 11, 1)
        + "INSERT INTO produto_juncao (produto_id, para_id, em) VALUES ('a', 'b', '2026-12-01');";
    conferir(&um(&banco(&juntada), "codigos"), um_caso, &[&ver("juntadas")]);
    let b = banco(&(peca("c", 20, 1) + &peca("d", 20, 1) + &faixas));
    conferir(&um(&b, "codigos"), "1 código é de mais de uma peça.", &[&(ver("codigos") + "codigo:interno|20")]);
}

/// As outras frases e destinos que mudam com a situação.
#[test]
fn t003_o_que_muda_com_a_situacao() {
    let vale = "INSERT INTO vale (id, numero, dispositivo, caixa_nome, valor, criado_em, acertado)
                VALUES ('v1', 31, 'd1', 'Caixa 1', 3000, '2026-12-01', 500);";
    let ver = "Ver crediário | abrir | receber// | ";
    conferir(&um(&banco(vale), "vale_acertado_a_mais"), "O vale 31 foi acertado a mais.", &[ver]);

    // O registro que veio incompleto acende o próprio registro. O atraso é uma vez por ocorrência: a marca é a hora do mais
    // novo dos que já passaram de 24 horas, em ordem mesmo de um ano para o outro.
    let falta = |chave: &str, estado: &str, desde: &str| {
        format!(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde)
             VALUES ('venda', '[\"{chave}\"]', 'pessoa', '[\"p\"]', '{estado}', '{desde}');"
        )
    };
    let b = banco(&(guardado("sync_quebradas", "1") + &falta("v1", "apagado", "2026-12-01T10:00:00Z")));
    let ver = "Ver | abrir | configuracoes/caixas/caixas | referencia:venda|[\"v1\"]";
    conferir(&um(&b, "referencias"), "1 registro veio incompleto de outro caixa.", &[ver]);
    let agora = |sql: &str| b.conn.query_row(sql, [], |l| l.get::<_, String>(0)).unwrap();
    let ha_pouco = agora("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 hours')");
    let ontem = agora("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-30 hours')");
    let b = banco(
        &(guardado("sync_atrasadas", "2")
            + &falta("v1", "esperando", "2026-12-01T10:00:00Z")
            + &falta("v2", "esperando", &ontem)
            + &falta("v3", "esperando", &ha_pouco)),
    );
    assert_eq!(um(&b, "referencias_atrasadas")["marca"], json!(ontem));
    let b = banco(
        &(guardado("sync_atrasadas", "2")
            + &falta("v1", "esperando", "2025-12-31T15:00:00Z")
            + &falta("v2", "esperando", "2026-01-02T15:00:00Z")),
    );
    assert_eq!(um(&b, "referencias_atrasadas")["marca"], "2026-01-02T15:00:00Z", "o atraso novo é outra ocorrência");

    let b = banco(&guardado("backup_desde", "2026-12-01T10:00:00Z"));
    let botoes = ["Fazer agora | fazer_backup | // | ", "Ver | abrir | configuracoes/backup/backup | "];
    conferir(&um(&b, "backup"), "A loja ainda não guardou nenhuma cópia.", &botoes);

    let agora = agora("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')");
    let terminou = json!({ "quando": agora, "terminouAgora": true }).to_string();
    conferir(
        &um(&banco(&guardado("backup_restauracao_interrompida", &terminou)), "restauracao_interrompida"),
        "A restauração parou no meio e terminou ao abrir. Nada foi perdido.",
        &["Resolver | abrir | configuracoes/backup/restauracao_parou | "],
    );

    let sem_hora = json!({ "quando": agora, "deOutro": ["s2"] }).to_string();
    conferir(
        &um(&banco(&guardado("backup_gaveta_da_restauracao", &sem_hora)), "gaveta_de_outro_computador"),
        "A gaveta de outro computador estava aberta na cópia. Conte o dinheiro dela.",
        &["Ver o caixa | abrir | caixa// | "],
    );

    let aprovados = "WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2048)
                     INSERT INTO caixa_aprovacao SELECT 'r' || i, 'k' || i, 'c', 'aprovacao', '{}' FROM n;";
    conferir(
        &um(&banco(aprovados), "p4.limite_da_loja"),
        "A loja chegou ao limite de computadores aprovados. Conte isso ao suporte do Rustinho.",
        &["Ver | abrir | configuracoes/caixas/caixas | "],
    );
}

/// O computador de outra loja que não disse o nome é chamado pelo endereço; sem endereço, o botão abre a lista. (O
/// caminho da loja da Beta, o que toda loja usa hoje, está em `src/servico/avisos/testes_024.rs`.)
#[test]
fn t003_a_outra_loja_sem_nome_ou_sem_endereco() {
    for (nome, endereco, quem, alvo) in
        [("", "10.0.0.3", "O computador 10.0.0.3", "endereco:10.0.0.3"), ("Balcão 3", "", "Balcão 3", "")]
    {
        let b = Banco::em_memoria().unwrap();
        let quando: String =
            b.conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |l| l.get(0)).unwrap();
        let recusa = json!({ "nome": nome, "endereco": endereco, "quando": quando });
        config::gravar(&b.conn, "sync_outra_loja", &recusa.to_string()).unwrap();
        let a = um(&b, "outra_loja");
        assert_eq!(a["frase"], format!("{quem} é de outra loja. Os dados dele não entram aqui."));
        assert_eq!(botao(&a["botoes"][0]), format!("Ver | abrir | configuracoes/caixas/caixas | {alvo}"));
    }
}

/// A troca parada, a que tenta e a que voltou sozinha, com a tarefa de verdade (a que falha é a do teste).
#[test]
fn t003_a_troca_parada_tentando_e_que_voltou() {
    fn esperar(b: &Banco, id: &str) -> Value {
        let ate = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(a) = do_dia(b).into_iter().find(|a| a["id"] == id) {
                return a;
            }
            assert!(Instant::now() < ate, "não apareceu {id}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let ver = "Ver | abrir | configuracoes/caixas/caixas | troca";
    let casos = [
        ("troca_tentando", 3, "A troca de dados falhou. O Rustinho está tentando de novo.", vec![ver]),
        ("troca_voltou", 1, "A troca de dados parou e voltou sozinha. Nada se perdeu.", vec![]),
        (
            "troca_parada",
            usize::MAX,
            "Este caixa parou de trocar dados. As vendas continuam aqui.",
            vec!["Tentar de novo | resolver | // | ", ver],
        ),
    ];
    for (id, falhas, frase, botoes) in casos {
        let pasta = std::env::temp_dir().join(format!("rustinho-024-{id}-{}", std::process::id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("rustinho.db");
        let b = Banco::abrir(&arquivo).unwrap();
        let (parar, fim, vezes) =
            (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)), AtomicUsize::new(0));
        let para = fim.clone();
        let tarefa = supervisao::supervisionar(arquivo, "puxada", parar.clone(), move || {
            if vezes.fetch_add(1, Ordering::SeqCst) < falhas {
                return Err("a internet caiu".into());
            }
            while !para.load(Ordering::SeqCst) {
                std::thread::sleep(Duration::from_millis(5));
            }
            Ok(())
        });
        conferir(&esperar(&b, id), frase, &botoes);
        parar.store(true, Ordering::SeqCst);
        fim.store(true, Ordering::SeqCst);
        tarefa.join().unwrap();
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }
}

#[test]
fn t003_as_copias_a_gaveta_e_o_modo_seguro() {
    let quando = |dias: i64| -> String {
        let b = Banco::em_memoria().unwrap();
        let sql = format!("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-{dias} days', '-1 minutes')");
        b.conn.query_row(&sql, [], |l| l.get(0)).unwrap()
    };
    let agora = "Fazer agora | fazer_backup | // | ";
    let b = banco(&guardado("backup_ultimo", &quando(2)));
    let ver = "Ver | abrir | configuracoes/backup/backup | ";
    conferir(&um(&b, "backup"), "Faz 2 dias que a loja não guarda uma cópia.", &[agora, ver]);
    let b = banco(&guardado("backup_erro", "O pen drive não está no computador."));
    conferir(&um(&b, "backup"), "O último backup não deu certo.", &[agora, &format!("{ver}pasta")]);

    let parou = json!({ "quando": quando(0) }).to_string();
    let b = banco(&guardado("backup_restauracao_interrompida", &parou));
    conferir(
        &um(&b, "restauracao_interrompida"),
        "A restauração parou no meio. Nada foi perdido.",
        &["Resolver | abrir | configuracoes/backup/restauracao_parou | "],
    );

    let copia = json!({ "quando": quando(0), "copia": quando(1), "sessoes": ["s1"], "deOutro": ["s2"] }).to_string();
    let gaveta = "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em)
                  VALUES ('s1', 'd1', 'Caixa 1', '2026-12-01');";
    let b = banco(&(guardado("backup_gaveta_da_restauracao", &copia) + gaveta));
    let ver = "Ver o caixa | abrir | caixa// | ";
    let frase = "Esta gaveta estava aberta na cópia. Conte o dinheiro e feche.";
    conferir(&um(&b, "gaveta_da_restauracao"), frase, &[ver]);
    let a = um(&b, "gaveta_de_outro_computador");
    conferir(&a, a["texto"].as_str().unwrap(), &[ver]);
    assert!(a["texto"].as_str().unwrap().starts_with("A gaveta de outro computador estava aberta na cópia de "), "{a}");

    let b = Banco::em_memoria().unwrap();
    let so = serde_json::to_value(avisos::so_do_modo_seguro(&b.conn, "defeito")).unwrap();
    let frase =
        "O banco de dados deste caixa tem um problema. O Rustinho bloqueou a gravação. Restaure um backup bom ou \
                 chame o suporte.";
    conferir(&so[0], frase, &["Restaurar um backup | abrir | configuracoes/backup/restaurar | "]);
}

#[test]
fn t003_a_senha_curta() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    b.conn
        .execute(
            "INSERT OR REPLACE INTO senha_situacao (usuario_id, hash, gerente, problema, avaliada_em)
             SELECT id, senha_hash, gerente, 'curta', '2026-12-01' FROM usuario WHERE id = ?1",
            [&ana.id],
        )
        .unwrap();
    let a = serde_json::to_value(avisos::da_senha(&b.conn, &ana.id).unwrap().expect("o aviso da senha")).unwrap();
    conferir(&a, "Sua senha é curta. Troque quando puder.", &["Trocar senha | abrir | usuarios// | "]);
    assert_eq!(a["assunto"], "senha");

    // A troca direta continua disponível para o próprio gerente.
    usuarios::definir_gerente(&b.conn, &ana.id, true).unwrap();
    b.conn.execute("UPDATE senha_situacao SET gerente = 1 WHERE usuario_id = ?1", [&ana.id]).unwrap();
    let a = serde_json::to_value(avisos::da_senha(&b.conn, &ana.id).unwrap().expect("o aviso do gerente")).unwrap();
    let trocar = "Trocar senha | abrir | configuracoes/loja/ | minha_senha";
    conferir(&a, "Sua senha é curta. Troque quando puder.", &[trocar]);
    assert_eq!(a["assunto"], "senha");
}

/// Duas aberturas do programa: a primeira caiu; a segunda é a de agora. `gravada`: a operação feita na que caiu.
fn queda(gravada: &str) -> Banco {
    banco(&format!(
        "DELETE FROM programa_abertura;
         INSERT INTO programa_abertura (numero, aberta_em, aberta_ms, limpa) VALUES
           (1, strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-9 hours'), 1000, 0),
           (2, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), 2000, 0);
         {gravada}"
    ))
}

fn operacao(entregue: i64) -> String {
    format!(
        "INSERT INTO operacao_feita (chave, comando, usuario_id, pedido, resultado, feita_em, abertura, entregue)
         VALUES (x'01', 'venda_concluir', 'ana', x'01', '{{}}', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-7 hours'), 1,
                 {entregue});"
    )
}

fn hora_local(b: &Banco, formato: &str, ha: &str) -> String {
    let sql = format!("SELECT strftime('{formato}', strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '{ha}'), 'localtime')");
    b.conn.query_row(&sql, [], |l| l.get(0)).unwrap()
}

/// A3: a frase da queda é a do `04` §3.1; não diz que algo se perdeu e não promete guardar senha.
#[test]
fn t003_a_queda_nao_assusta_nem_promete_guardar_senha() {
    // A hora é a da última coisa que ele gravou antes de fechar; sem nenhuma, a de quando foi aberto de novo.
    for (gravada, ha) in [(operacao(1), "-7 hours"), (String::new(), "0 hours")] {
        let b = queda(&gravada);
        let antes = hora_local(&b, "%H:%M", ha);
        let a = avisos::da_queda_sem_pendencia(&b.conn, "ana").unwrap().expect("o aviso da queda");
        let a = serde_json::to_value(a).unwrap();
        let hora = if a["frase"].as_str().unwrap().contains(&antes) { antes } else { hora_local(&b, "%H:%M", ha) };
        let frase = format!("O Rustinho fechou de repente às {hora}. O que você digitou está guardado, menos senhas.");
        conferir(&a, &frase, &[]);
        let tudo = a.to_string();
        for assusta in ["perdeu", "perdid", "recupera", "não foi salv", "não ficou salv"] {
            assert!(!tudo.contains(assusta), "\"{assusta}\" em {tudo}");
        }
        let descricao = a["descricao"].as_str().unwrap();
        assert!(descricao.contains("Rascunhos") && descricao.contains("Senhas nunca são guardadas."), "{descricao}");
    }
}

/// Sem operação nenhuma, a hora é a do último rascunho guardado aqui naquela abertura. Não valem o de antes dela, o que
/// veio de outro computador nem o de depois de abrir de novo.
#[test]
fn t003_a_hora_da_queda_pelo_ultimo_rascunho() {
    let rascunho = |id: &str, ha: &str, aqui: i64| {
        format!(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, titulo, estado_json, resumo_sha256,
                 criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms)
             VALUES ('{id}', 'ana', 'd1', 'peca', 'Vela', '{{}}', '', '2026-12-20T10:00:00Z',
                     strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '{ha}'), 1, {aqui});"
        )
    };
    let hora = |b: &Banco| {
        let a = avisos::da_queda_sem_pendencia(&b.conn, "ana").unwrap().expect("o aviso da queda");
        let frase = serde_json::to_value(a).unwrap()["frase"].as_str().expect("a frase").to_string();
        frase.split(" às ").nth(1).unwrap().split('.').next().unwrap().to_string()
    };
    let de = |ha: &str| {
        let b = queda(&(operacao(1) + &rascunho("r", ha, 5)));
        (hora(&b), [hora_local(&b, "%H:%M", ha), hora_local(&b, "%H:%M", &format!("{ha}', '-1 minutes"))])
    };
    let (veio, esperadas) = de("-5 hours");
    assert!(esperadas.contains(&veio), "o rascunho é mais novo que a operação: {veio} {esperadas:?}");
    let sete = |b: &Banco| [hora_local(b, "%H:%M", "-7 hours"), hora_local(b, "%H:%M", "-421 minutes")];
    for (caso, ha, aqui) in [("de outro computador", "-5 hours", 0), ("de depois de reabrir", "+1 hours", 5)] {
        let b = queda(&(operacao(1) + &rascunho("r", ha, aqui)));
        let veio = hora(&b);
        assert!(sete(&b).contains(&veio), "o rascunho {caso} não conta: {veio}");
    }
    // Só o de antes daquela abertura: nada gravado nela, vale a hora em que ele foi aberto de novo.
    let b = queda(&rascunho("r", "-10 hours", 5));
    let agora = [hora_local(&b, "%H:%M", "0 hours"), hora_local(&b, "%H:%M", "-1 minutes")];
    let veio = hora(&b);
    assert!(agora.contains(&veio), "{veio} {agora:?}");
}

#[test]
fn t003_o_fechamento_no_meio_do_trabalho() {
    let b = queda(&operacao(0));
    let quando = [hora_local(&b, "%d/%m, às %H:%M", "-7 hours"), hora_local(&b, "%d/%m, às %H:%M", "-421 minutes")];
    let a = avisos::do_fechamento(&b.conn, "ana", false).unwrap().expect("o aviso do fechamento");
    let a = serde_json::to_value(a).unwrap();
    assert_eq!(a["id"], "fechamento_inesperado.1");
    let frase = a["frase"].as_str().unwrap().to_string();
    let esperadas = quando.map(|q| format!("O Rustinho fechou no meio do trabalho em {q}. Confira o que foi gravado."));
    assert!(esperadas.contains(&frase), "{frase} ({esperadas:?})");
    conferir(&a, &frase, &["Ver o que houve | detalhes | // | "]);
    let descricao = a["descricao"].as_str().unwrap();
    assert!(descricao.contains("Senhas nunca são guardadas.") && !descricao.contains("perd"), "{descricao}");
}

/// A4: nenhum texto deste arquivo manda a um lugar que não existe em Configurações.
#[test]
fn t003_nenhum_caminho_que_nao_existe() {
    assert!(!fonte().contains("Caixas da loja"));
    let lugares = ["Simultaneidade › Caixas", "Simultaneidade › Backup"];
    let partes: Vec<&str> = fonte().split("Configurações ›").skip(1).collect();
    let duplicatas = fonte().matches("Assistente de XML › Duplicatas").count();
    assert!(duplicatas >= 3, "faltam os caminhos das duplicatas");
    assert!(partes.len() >= 9 && partes.len() + duplicatas >= 12, "nem todos os destinos foram conferidos");
    for p in partes {
        // O texto quebrado em duas linhas no código é um texto só.
        let p = p.chars().take(120).collect::<String>().replace("\\\n", "").replace("///", " ");
        let p = p.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(lugares.iter().any(|l| p.starts_with(l)), "Configurações › {p}");
    }
}

/// Os campos que as telas de hoje usam continuam em todos os avisos.
#[test]
fn t003_os_campos_de_hoje_continuam() {
    let b = banco(&conta("conta_receber", "r1", 0));
    let a = um(&b, "receber");
    let de_hoje = [
        "id",
        "dia",
        "titulo",
        "texto",
        "atraso",
        "funcao",
        "categoria",
        "tituloLongo",
        "resumo",
        "descricao",
        "acao",
        "secao",
        "alvo",
        "resolver",
    ];
    for campo in de_hoje {
        assert!(a[campo].is_string(), "{campo}: {a}");
    }
    assert!(a["detalhes"].is_array() && a["minimizado"].is_boolean(), "{a}");
}
