//! Prioridade 1 — Permissões reais de cada perfil: o que a tela esconde
//! também tem que ser recusado quando a função é chamada direto (atalho de
//! teclado, tela aberta por outro caminho, chamada sem passar pela tela).

use std::collections::BTreeSet;

use rustinho_nucleo::api;
use serde_json::{json, Value};

use crate::comum::*;

/// Todos os comandos que a API atende (as tabelas de comandos, como o
/// teste `todo_comando_tem_permissao`).
fn comandos() -> Vec<String> {
    let v: BTreeSet<String> = api::comandos().into_iter().map(String::from).collect();
    assert!(v.len() > 130);
    v.into_iter().collect()
}

/// Comandos que só o gerente (ou quem ele liberou) pode usar.
fn do_gerente() -> Vec<String> {
    comandos().into_iter().filter(|c| !matches!(api::classe_do_comando(c), Some("leitura") | Some("caixa"))).collect()
}

fn loja_com_bia() -> (Loja, Povo) {
    let mut l = Loja::nova("t5");
    let p = povoar(&mut l);
    l.entrar("Bia", SENHA_BIA);
    l.abrir_caixa();
    (l, p)
}

/// Dados que fazem cada comando passar da conferência de permissão e chegar
/// a gravar, se a permissão falhasse (ids reais da loja de teste).
fn dados_para(c: &str, p: &Povo) -> Value {
    match c {
        "venda_cancelar" => json!({ "id": p.v2, "motivo": "teste" }),
        "compra_estornar" => json!({ "id": p.compra, "motivo": "teste" }),
        "estoque_ajustar" => json!({ "produtoId": p.filtro, "quantidade": "99", "motivo": "teste" }),
        "usuario_salvar" => {
            json!({ "nome": "Intrusa", "senha": "abcd", "senha2": "abcd", "ativo": true, "gerente": true })
        }
        "pagar_lancar" => json!({ "categoriaId": "cat-aluguel", "descricao": "x", "valor": "10", "parcelas": 1 }),
        "movimento_lancar" => {
            json!({ "contaId": "caixa-geral", "tipo": "saida", "valor": "5", "categoriaId": "cat-energia", "descricao": "x" })
        }
        "dre_meta_salvar" => json!({ "periodo": "mes", "indicador": "vendas", "vendedorId": "", "valor": "5" }),
        "gerente_salvar" => {
            json!({ "livres": ["cancelar_venda", "estornar", "ajustar_estoque", "backup", "configuracoes", "usuarios", "financeiro", "resultados"] })
        }
        _ => json!({}),
    }
}

/// Parecer 116, M-2 (T023): numa loja da Beta, os comandos que conferem a senha do próprio pedido recusam o caixa
/// sem senha com "Digite a senha de um gerente" (campo `senha`), não com "Só o gerente". Lista fechada, igual à do
/// `api.rs` (`SENHA_NO_PEDIDO`): um comando fora dela continua exigindo "Só o gerente".
fn pede_a_senha_no_pedido(comando: &str, r: &Value) -> bool {
    const SENHA_NO_PEDIDO: [&str; 9] = [
        "p4_gerar_convite",
        "p4_aprovar_este_computador",
        "caixa_retirar",
        "p4_retirar_aprovados_por",
        "gerente_salvar",
        "usuario_retirar_gerencia",
        "usuario_confirmar_gerencia",
        "usuario_conferir_juncao",
        "usuario_juntar",
    ];
    SENHA_NO_PEDIDO.contains(&comando)
        && r["ok"] == false
        && r["campo"] == "senha"
        && r["erro"] == api::TEXTO_DIGITE_A_SENHA_DO_GERENTE
}

/// T5.1 — Cada comando do gerente, chamado direto por um caixa, é recusado
/// com a mensagem do gerente, e nada muda no banco.
#[test]
fn t5_1_caixa_chamando_direto_cada_funcao_do_gerente() {
    let (mut l, p) = loja_com_bia();
    let antes = foto_do_negocio(&l.conexao());
    let lista = do_gerente();
    assert!(lista.len() > 50, "{}", lista.len());
    let mut passaram = Vec::new();
    for c in &lista {
        let r = l.chamar(c, dados_para(c, &p));
        let msg = r["erro"].as_str().unwrap_or_default();
        if r["ok"] != false || !(msg.contains("Só o gerente") || pede_a_senha_no_pedido(c, &r)) {
            passaram.push(format!("{c}: {r}"));
        }
    }
    assert!(passaram.is_empty(), "o caixa conseguiu usar funções do gerente:\n{}", passaram.join("\n"));
    let d = diferencas(&antes, &foto_do_negocio(&l.conexao()));
    assert!(d.is_empty(), "algo mudou: {d:?}");
}

/// T5.2 — Sem ninguém conectado, nada além da entrada funciona.
#[test]
fn t5_2_sem_entrar_nada_funciona() {
    let (mut l, p) = loja_com_bia();
    l.ok("sair", json!({}));
    let antes = foto_do_negocio(&l.conexao());
    let mut passaram = Vec::new();
    for c in comandos() {
        if api::sem_sessao(&c) {
            continue;
        }
        let r = l.chamar(&c, dados_para(&c, &p));
        if r["ok"] != false || !r["erro"].as_str().unwrap_or_default().contains("Entre") {
            passaram.push(format!("{c}: {r}"));
        }
    }
    assert!(passaram.is_empty(), "funcionou sem entrar:\n{}", passaram.join("\n"));
    assert!(diferencas(&antes, &foto_do_negocio(&l.conexao())).is_empty());
}

/// T5.3 — O que o caixa lê não traz lucro, custos de resultado nem dados do
/// financeiro (D-01 a D-04).
#[test]
fn t5_3_leituras_do_caixa_sem_resultados_nem_financeiro() {
    let (mut l, _p) = loja_com_bia();
    let mv = l.ok("estoque_mais_vendidos", json!({ "dias": 30, "ordem": "lucro", "texto": "" }));
    assert_eq!(mv["lucro"], "", "D-01 total: {mv}");
    for it in mv["itens"].as_array().unwrap() {
        assert_eq!((it["lucro"].as_str(), it["margem"].as_str()), (Some(""), Some("")), "D-01: {it}");
    }
    let contas = l.ok("contas_loja", json!({}));
    for c in contas.as_array().unwrap() {
        assert!(c.get("saldo").is_none_or(|s| s == ""), "D-02: {c}");
        assert!(c.get("saldoInicial").is_none_or(|s| s == ""), "D-02: {c}");
        assert!(c["nome"].is_string(), "o nome continua (a tela do caixa usa): {c}");
    }
    let avisos = l.ok("avisos_do_dia", json!({}));
    for a in avisos.as_array().unwrap() {
        assert_ne!(a["funcao"], "financeiro", "D-03: {a}");
    }
    let r = l.ok("painel_resumo", json!({}));
    assert_eq!((r["pagar7Dias"].as_str(), r["pagarVencido"].as_str()), (Some(""), Some("")), "D-04: {r}");
    assert_eq!(r["financeiro"], false, "D-04: a tela sabe que não pode mostrar: {r}");
}

/// T5.4 — O gerente vê tudo isso (as correções não esconderam do gerente).
#[test]
fn t5_4_gerente_continua_vendo() {
    let (mut l, _p) = loja_com_bia();
    l.entrar("Ana", SENHA_ANA);
    let mv = l.ok("estoque_mais_vendidos", json!({ "dias": 30, "ordem": "valor", "texto": "" }));
    assert_ne!(mv["lucro"], "", "{mv}");
    let contas = l.ok("contas_loja", json!({}));
    assert!(contas[0]["saldo"].is_string() && contas[0]["saldo"] != "", "{contas}");
    let r = l.ok("painel_resumo", json!({}));
    assert_ne!(r["pagar7Dias"], "", "{r}");
    assert_eq!(r["financeiro"], true);
}

/// T5.5 — A senha do gerente no aperto: uma ação só (curta) vale para aquilo
/// e acaba ao encerrar; senha errada não libera e muitas erradas fazem esperar.
#[test]
fn t5_5_liberacao_do_gerente() {
    let (mut l, p) = loja_com_bia();
    for _ in 0..5 {
        l.erro(
            "gerente_liberar",
            json!({ "senha": "errada", "comando": "venda_cancelar",
                      "dados": { "id": p.v2, "motivo": "o gerente liberou" } }),
        );
    }
    let m = l.erro(
        "gerente_liberar",
        json!({ "senha": SENHA_ANA, "comando": "venda_cancelar",
                      "dados": { "id": p.v2, "motivo": "o gerente liberou" } }),
    );
    assert!(m.contains("Espere"), "depois de 5 erradas, espera: {m}");
    l.executar("DELETE FROM entrada_falha");
    l.ok(
        "gerente_liberar",
        json!({ "senha": SENHA_ANA, "comando": "venda_cancelar",
                      "dados": { "id": p.v2, "motivo": "o gerente liberou" } }),
    );
    l.ok("venda_cancelar", json!({ "id": p.v2, "motivo": "o gerente liberou" }));
    l.ok("gerente_encerrar", json!({}));
    let m = l.erro("estoque_ajustar", json!({ "produtoId": p.filtro, "quantidade": "1", "motivo": "x" }));
    assert!(m.contains("Só o gerente"), "{m}");
    // A liberação fica na auditoria, com quem liberou para quem.
    let n = l.numero("SELECT COUNT(*) FROM auditoria WHERE acao = 'gerente.liberar'");
    assert_eq!(n, 1);
}

/// T5.6 — Gerente que deixa de ser gerente (mudado em outro caixa) perde o
/// acesso na hora; usuário desativado em outro caixa não continua usando.
#[test]
fn t5_6_mudanca_feita_em_outro_caixa_vale_na_hora() {
    let mut l = Loja::nova("t5-6");
    let p = povoar(&mut l);
    l.ok(
        "usuario_salvar",
        // 010 (T005 P5): criar um gerente leva a senha do gerente que cria.
        json!({ "nome": "Cida", "senha": "43218765", "senha2": "43218765", "ativo": true, "gerente": true,
                "senha_gerente": SENHA_ANA }),
    );
    l.entrar("Cida", "43218765");
    l.ok("estoque_ajustar", json!({ "produtoId": p.filtro, "quantidade": "5", "motivo": "contagem" }));
    // Outro caixa tirou o "gerente" da Cida (chega pela troca de dados).
    l.executar("UPDATE usuario SET gerente = 0 WHERE nome = 'Cida'");
    let m = l.erro("estoque_ajustar", json!({ "produtoId": p.filtro, "quantidade": "6", "motivo": "contagem" }));
    assert!(m.contains("Você deixou de ser gerente"), "{m}");
    let segunda = l.erro("estoque_ajustar", json!({ "produtoId": p.filtro, "quantidade": "6", "motivo": "contagem" }));
    assert!(segunda.contains("Só o gerente"), "{segunda}");
    // Outro caixa desativou a Bia enquanto ela estava usando.
    l.entrar("Bia", SENHA_BIA);
    l.executar("UPDATE usuario SET ativo = 0 WHERE nome = 'Bia'");
    let r = l.chamar("produtos_buscar", json!({ "texto": "" }));
    assert_eq!(r["ok"], false, "usuário desativado continuou usando: {r}");
}

/// T5.9 (0.9.15) — Simultaneidade: uma senha do gerente abre só a consulta
/// das partes juntas ali (configurações da loja, backup e Gerente); gravar
/// continua pedindo a senha para cada gravação. O Histórico (troca de dados e
/// auditoria geral) é só do gerente.
#[test]
fn t5_9_simultaneidade_uma_senha_so_para_consultar() {
    let (mut l, p) = loja_com_bia();
    for c in ["conflitos_listar", "codigos_situacao"] {
        l.ok(c, json!({}));
    }
    for c in ["troca_historico", "auditoria_listar", "backup_ler"] {
        let m = l.erro(c, json!({}));
        assert!(m.contains("Só o gerente"), "{c}: {m}");
    }
    // Ação desconhecida na lista: recusa sem liberar nada.
    let m = l.erro("gerente_liberar", json!({ "senha": SENHA_ANA, "acoes": ["configuracoes", "inventada"] }));
    assert!(m.contains("para que"), "{m}");
    assert!(l.erro("troca_historico", json!({})).contains("Só o gerente"));
    // FALHA-05: a Simultaneidade tem consulta própria; a pílula Gerente não abre.
    l.ok("gerente_liberar", json!({ "senha": SENHA_ANA, "acoes": ["configuracoes", "backup", "simultaneidade"] }));
    for c in ["troca_historico", "auditoria_listar", "conflitos_listar", "codigos_situacao", "backup_ler"] {
        l.ok(c, json!({}));
    }
    for a in ["configuracoes", "backup", "simultaneidade"] {
        assert_eq!(l.ok("permissao", json!({ "acao": a, "consulta": true }))["pode"], true, "{a}");
    }
    assert_eq!(l.ok("permissao", json!({ "acao": "gerente", "consulta": true }))["pode"], false);
    // Só leitura: gravar ainda pede a senha para a gravação.
    let m = l.erro("estoque_ajustar", json!({ "produtoId": p.filtro, "quantidade": "1", "motivo": "x" }));
    assert!(m.contains("Só o gerente"), "{m}");
    // Uma linha na auditoria, com as três partes.
    let d: String = l
        .conexao()
        .query_row(
            "SELECT detalhes FROM auditoria WHERE acao = 'gerente.liberar' ORDER BY quando DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        d.contains("consultar configurações da loja; backup e restaurar; a Simultaneidade (histórico e caixas da loja) (só leitura"),
        "{d}"
    );
    // A auditoria geral mostra quem, onde e o quê, do mais novo para o mais velho.
    let a = l.ok("auditoria_listar", json!({}));
    let primeiro = &a[0];
    assert_eq!(primeiro["acao"], "gerente.liberar", "{a}");
    assert_eq!(primeiro["descricao"], "digitou a senha do gerente");
    assert_eq!(primeiro["usuario"], "Bia");
    assert_eq!(primeiro["caixa"], "Caixa 1", "o nome configurado deste caixa: {primeiro}");
    let h = l.ok("troca_historico", json!({}));
    assert!(h["caixas"].is_array() && h["encerradas"].is_array(), "{h}");
    // O lote vazio de Duplicatas não trata pagamentos. É outra ação auditada.
    l.ok("conflitos_manter_todos", json!({}));
    // Ao sair da tela, acaba.
    l.ok("gerente_encerrar", json!({}));
    assert!(l.erro("troca_historico", json!({})).contains("Só o gerente"));
}

/// FALHA-05 (auditoria da 0.9.15): a senha da Simultaneidade abre só a
/// consulta da Simultaneidade (Histórico e Caixas da loja, mais
/// as Configurações e o Backup que ficam ali), uma vez só para tudo isso; a
/// pílula Gerente continua pedindo a senha dela, e mexer nas permissões
/// também.
#[test]
fn t5_10_simultaneidade_nao_abre_a_pilula_gerente() {
    let (mut l, _p) = loja_com_bia();
    l.ok("gerente_liberar", json!({ "senha": SENHA_ANA, "acoes": ["configuracoes", "backup", "simultaneidade"] }));
    // Uma senha só: tudo o que a Simultaneidade mostra abre.
    for c in [
        "troca_historico",
        "auditoria_listar",
        "conflitos_listar",
        "codigos_situacao",
        "pendencias_listar",
        "backup_ler",
    ] {
        l.ok(c, json!({}));
    }
    assert_eq!(l.ok("permissao", json!({ "acao": "simultaneidade", "consulta": true }))["pode"], true);
    // A pílula Gerente, não.
    assert_eq!(l.ok("permissao", json!({ "acao": "gerente", "consulta": true }))["pode"], false);
    let m = l.erro("gerente_ler", json!({}));
    assert!(m.contains("Só o gerente"), "{m}");
    // Mudar as permissões continua pedindo a senha para a gravação.
    let r = l.chamar("gerente_salvar", json!({ "acoes": { "usuarios": false } }));
    assert!(pede_a_senha_no_pedido("gerente_salvar", &r), "{r}");
    // E a pílula Gerente sozinha não abre a Simultaneidade.
    l.ok("gerente_encerrar", json!({}));
    l.ok("gerente_liberar", json!({ "senha": SENHA_ANA, "acao": "gerente" }));
    l.ok("gerente_ler", json!({}));
    let m = l.erro("troca_historico", json!({}));
    assert!(m.contains("Só o gerente"), "{m}");
    // "simultaneidade" nunca fica liberada para todos (não tem marca na pílula).
    l.entrar("Ana", SENHA_ANA);
    let g = l.ok("gerente_ler", json!({}));
    assert!(g["acoes"].as_array().unwrap().iter().all(|a| a["id"] != "simultaneidade"), "{g}");
}

/// R9 / D-AUD-9 (decisão do proprietário, 25/11/2026): desligar a troca de dados é do
/// gerente, mesmo quando a loja liberou as Configurações para todos. Com a senha do
/// gerente digitada para esta gravação, desliga.
#[test]
fn r9_desligar_a_troca_de_dados_e_do_gerente() {
    let (mut l, _p) = loja_com_bia();
    l.entrar("Ana", SENHA_ANA);
    l.ok("sync_salvar", json!({ "ligado": true, "enderecos": "" }));
    // T020: numa loja da Beta, mudar as ações livres pede a senha de um gerente.
    l.ok("gerente_salvar", json!({ "acoes": { "configuracoes": false }, "senha": SENHA_ANA }));
    l.entrar("Bia", SENHA_BIA);
    let desligar = json!({ "ligado": false, "enderecos": "" });
    let r = l.chamar("sync_salvar", desligar.clone());
    assert_eq!(r["ok"], false, "a Bia desligou a troca sem o gerente: {r}");
    assert_eq!(r["campo"], "gerente", "{r}");
    assert_eq!(l.ok("sync_ler", json!({}))["ligado"], true, "a recusa não pode desligar");
    // Os endereços (o resto das Configurações liberadas) continuam com a Bia.
    l.ok("sync_salvar", json!({ "ligado": true, "enderecos": "" }));
    // Com a senha do gerente para esta gravação, desliga.
    l.ok("gerente_liberar", json!({ "senha": SENHA_ANA, "comando": "sync_salvar", "dados": desligar }));
    l.ok("sync_salvar", desligar);
    assert_eq!(l.ok("sync_ler", json!({}))["ligado"], false);
    // B-N4 da revisão R2: ligar (pela Ana, gerente) e desligar (pela Bia, com a senha) ficam no histórico. (T006b,
    // D15: a senha da rede saiu, e com ela o registro da troca de senha.)
    assert_eq!(l.numero("SELECT COUNT(*) FROM auditoria WHERE acao = 'troca.ligar'"), 1);
    assert_eq!(l.numero("SELECT COUNT(*) FROM auditoria WHERE acao = 'troca.desligar'"), 1);
}
