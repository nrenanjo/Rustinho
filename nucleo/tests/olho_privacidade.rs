//! T121. A senha que revela os valores não abre nem altera a tela.
use rustinho_nucleo::Servico;
use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap()
}

fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

fn loja(caixa: bool, restrito: bool) -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    let inicio = json!({"loja":"Loja de teste", "caixa":"Teste", "nome":"Ana", "senha":SENHA, "senha2":SENHA});
    ok(&mut s, "configurar_inicio", inicio);
    ok(&mut s, "gerente_salvar", json!({"acoes":{"financeiro":restrito,"custos_ficha":true},"senha":SENHA}));
    if caixa {
        let b = json!({"nome":"Bia","ativo":true,"gerente":false,"senha":SENHA,"senha2":SENHA,"chaveOperacao":"bia"});
        ok(&mut s, "usuario_salvar", b);
        let usuarios = ok(&mut s, "usuarios_entrada", json!({}));
        let bia = usuarios.as_array().unwrap().iter().find(|u| u["nome"] == "Bia").unwrap();
        ok(&mut s, "sair", json!({}));
        ok(&mut s, "entrar", json!({"id":bia["id"],"senha":SENHA}));
    }
    s
}

fn olho(s: &mut Servico, operacao: &str, geracao: u64) -> Value {
    let pedido = json!({"operacao":operacao,"geracao":geracao,"tela":"financeiro/pagar","grupos":["financeiro"]});
    ok(s, "olho_privacidade", pedido)
}

fn mostra(s: &mut Servico, geracao: u64) -> bool {
    let r = olho(s, "mostrar", geracao);
    r["liberados"].as_array().unwrap().contains(&json!("financeiro"))
}

#[test]
fn t121_taxa_do_item_exige_revelacao_propria_sem_abrir_o_cadastro() {
    for tela in ["peca", "servico"] {
        let mut s = loja(true, true);
        let pedido = |op| json!({"operacao":op,"geracao":1,"tela":tela,"grupos":["comissao","financeiro"]});
        let r = ok(&mut s, "olho_privacidade", pedido("abrir"));
        assert!(r["protegidos"].as_array().unwrap().contains(&json!("comissao")));
        assert_eq!(r["liberados"], json!([]));
        ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":SENHA}));
        let r = ok(&mut s, "olho_privacidade", pedido("mostrar"));
        assert_eq!(r["liberados"], json!(["comissao"]));
        assert_eq!(ok(&mut s, "olho_privacidade", pedido("fechar"))["liberados"], json!([]));
    }
}

#[test]
fn t121_painel_separa_as_contas_a_pagar_dos_resultados() {
    let mut s = loja(false, true);
    let grupos = json!(["resultados", "financeiro"]);
    let pedido = |op| json!({"operacao":op,"geracao":1,"tela":"painel/resumo","grupos":grupos});
    ok(&mut s, "olho_privacidade", pedido("abrir"));
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":SENHA}));
    let r = ok(&mut s, "olho_privacidade", pedido("mostrar"));
    assert_eq!(r["liberados"], grupos);
    let mut caixa = loja(true, true);
    ok(&mut caixa, "olho_privacidade", pedido("abrir"));
    ok(&mut caixa, "gerente_liberar", json!({"acao":"financeiro","olho":1,"senha":SENHA}));
    assert_eq!(ok(&mut caixa, "painel_resumo", json!({}))["financeiro"], false);
    let r = ok(&mut caixa, "olho_privacidade", pedido("mostrar"));
    assert!(!r["liberados"].as_array().unwrap().contains(&json!("financeiro")));
}

#[test]
fn t121_gerente_tambem_digita_e_audita_uma_vez() {
    let mut s = loja(false, true);
    let estado = olho(&mut s, "abrir", 1);
    assert!(estado["protegidos"].as_array().unwrap().contains(&json!("financeiro")));
    assert!(!mostra(&mut s, 1));
    let erro = chamar(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":"incorreta"}));
    assert_eq!(erro["ok"], false);
    assert!(!mostra(&mut s, 1));
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":SENHA}));
    assert!(mostra(&mut s, 1) && mostra(&mut s, 1));
    olho(&mut s, "fechar", 1);
    olho(&mut s, "abrir", 2);
    assert!(!mostra(&mut s, 2));
    assert!(!mostra(&mut s, 1));
    let historico = ok(&mut s, "auditoria_listar", json!({}));
    let mut linhas = historico.as_array().unwrap().iter().filter(|r| r["acao"] == "olho.revelar");
    let linha = linhas.next().unwrap().to_string();
    assert!(linha.contains("Ana") && linha.contains("financeiro/pagar") && !linha.contains(SENHA));
    assert!(linhas.next().is_none());
}

#[test]
fn t121_revelar_nao_libera_consulta_e_consulta_com_olho_aberto_nao_repete_senha() {
    let mut s = loja(true, true);
    olho(&mut s, "abrir", 7);
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":7,"senha":SENHA}));
    assert!(!mostra(&mut s, 7));
    let permissao = |s: &mut Servico| ok(s, "permissao", json!({"acao":"financeiro","consulta":true}))["pode"] == true;
    assert!(!permissao(&mut s));
    olho(&mut s, "fechar", 7);
    olho(&mut s, "abrir", 8);
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","olho":8,"senha":SENHA}));
    assert!(permissao(&mut s) && mostra(&mut s, 8));
    olho(&mut s, "fechar", 8);
    olho(&mut s, "abrir", 9);
    assert!(permissao(&mut s) && !mostra(&mut s, 9));
    assert_eq!(ok(&mut s, "permissao", json!({"acao":"financeiro"}))["pode"], false);
}

#[test]
fn t121_dre_nao_sai_em_pdf_so_porque_o_gerente_esta_conectado() {
    let mut s = loja(false, true);
    let imprimir = |s: &mut Servico| chamar(s, "impressao", json!({"tipo":"dre","id":""}));
    let sem = imprimir(&mut s);
    assert_eq!(sem["ok"], false, "a impressão direta não pode expor os resultados");
    let abrir = json!({"operacao":"abrir","geracao":3,"tela":"painel/dre","grupos":["resultados"]});
    ok(&mut s, "olho_privacidade", abrir);
    assert_eq!(imprimir(&mut s)["ok"], false);
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":3,"senha":SENHA}));
    let mostrar = json!({"operacao":"mostrar","geracao":3,"tela":"painel/dre","grupos":["resultados"]});
    ok(&mut s, "olho_privacidade", mostrar);
    let imp = imprimir(&mut s);
    assert!(imp["dados"]["html"].as_str().unwrap().contains("DRE gerencial"));
    let previa = s.consultar_impressao("dre", "", Box::new(|_| {})).unwrap();
    assert!(s.impressao_vigente(&previa));
    olho(&mut s, "fechar", 3);
    assert_eq!(imprimir(&mut s)["ok"], false);
    assert!(!s.impressao_vigente(&previa));
    for op in ["abrir", "mostrar"] {
        if op == "mostrar" {
            ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":4,"senha":SENHA}));
        }
        ok(&mut s, "olho_privacidade", json!({"operacao":op,"geracao":4,"tela":"painel/dre","grupos":["resultados"]}));
    }
    assert_eq!(imprimir(&mut s)["ok"], true);
    assert!(!s.impressao_vigente(&previa), "T121_PREVIA_DA_ABERTURA_ANTERIOR");
}

#[test]
fn t121_busca_financeira_nao_entrega_documento_por_acerto() {
    let mut s = loja(false, true);
    for (i, descricao) in ["NF 73061 · Loja fictícia", "Loja fictícia"].iter().enumerate() {
        ok(
            &mut s,
            "pagar_lancar",
            json!({
                "descricao":descricao, "documento":"BOLETO-73544", "valor":"12,00",
                "parcelas":1, "chaveOperacao":format!("t121-{i}")
            }),
        );
    }
    fn conta(s: &mut Servico, texto: &str) -> usize {
        ok(s, "pagar_painel", json!({"texto":texto,"quais":"abertas","revelado":true}))["parcelas"]
            .as_array()
            .unwrap()
            .len()
    }
    olho(&mut s, "abrir", 8);
    assert_eq!(conta(&mut s, "Loja fictícia"), 2);
    assert_eq!(conta(&mut s, "73544"), 0, "T121_DOCUMENTO_NA_BUSCA");
    assert_eq!(conta(&mut s, "73061"), 0);
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":8,"senha":SENHA}));
    assert!(mostra(&mut s, 8));
    assert_eq!(conta(&mut s, "73544"), 2);
    assert_eq!(conta(&mut s, "73061"), 1);
    olho(&mut s, "fechar", 8);
    assert_eq!(conta(&mut s, "73544"), 0);
    assert_eq!(conta(&mut s, "73061"), 0);
}

#[test]
fn t121_fornecedor_no_financeiro_sem_telefone_quando_coberto() {
    let mut s = loja(false, true);
    let mut f = ok(&mut s, "pessoa_nova", json!({"papel":"fornecedor"}));
    f["nome"] = json!("Fornecedor de teste");
    f["chaveOperacao"] = json!("t121-fornecedor");
    f["telefone"] = json!("(00) 0000-4193");
    ok(&mut s, "pessoa_salvar", f);
    fn qtd(s: &mut Servico, texto: &str, origem: &str) -> usize {
        ok(s, "pessoas_buscar", json!({"texto":texto,"papel":"fornecedor","origem":origem,"limite":6}))["itens"]
            .as_array()
            .unwrap()
            .len()
    }
    olho(&mut s, "abrir", 1);
    assert_eq!(qtd(&mut s, "Fornecedor de teste", "financeiro"), 1);
    assert_eq!(qtd(&mut s, "4193", "cadastro"), 1);
    assert_eq!(qtd(&mut s, "4193", "financeiro"), 0, "T121_TELEFONE_NA_BUSCA");
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":SENHA}));
    assert!(mostra(&mut s, 1));
    assert_eq!(qtd(&mut s, "4193", "financeiro"), 1);
}

#[test]
fn t121_loja_liberou_financeiro_mas_custo_continua_protegido() {
    let mut s = loja(true, false);
    let estado = olho(&mut s, "abrir", 1);
    let protegidos = estado["protegidos"].as_array().unwrap();
    assert!(!protegidos.contains(&json!("financeiro")) && protegidos.contains(&json!("custos_ficha")));
    assert!(mostra(&mut s, 1));
    olho(&mut s, "fechar", 1);
    assert!(!mostra(&mut s, 1));
}

#[test]
fn t121_olho_recusa_gravacao_ou_pedido_de_outra_abertura() {
    let mut s = loja(false, true);
    olho(&mut s, "abrir", 4);
    for pedido in [
        json!({"acao":"olho","olho":3,"senha":SENHA}),
        json!({"acao":"olho","olho":4,"comando":"usuario_salvar","senha":SENHA}),
        json!({"acao":"olho","olho":4,"acoes":["financeiro"],"senha":SENHA}),
    ] {
        assert_eq!(chamar(&mut s, "gerente_liberar", pedido)["ok"], false);
        assert!(!mostra(&mut s, 4));
    }
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":4,"senha":SENHA}));
    assert!(mostra(&mut s, 4));
    let atividade = s.atividade_na_janela().upgrade().unwrap();
    assert!(atividade.restante_ms() > 0);
    atividade.cobrir();
    atividade.tecla_ou_mouse();
    assert!(!mostra(&mut s, 4));
    assert_eq!(atividade.restante_ms(), 0);
}

#[test]
fn t121_audita_telas_sem_colocar_texto_da_busca_no_historico() {
    let mut s = loja(false, true);
    olho(&mut s, "abrir", 6);
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":6,"senha":SENHA}));
    assert!(mostra(&mut s, 6));
    for tela in ["financeiro/cheques", "financeiro/cheques", "texto-que-nao-e-nome-de-tela"] {
        let r = ok(
            &mut s,
            "olho_privacidade",
            json!({"operacao":"mostrar","geracao":6,"tela":tela,"grupos":["financeiro","custos_ficha"]}),
        );
        let esperado = if tela == "financeiro/cheques" { json!(["financeiro"]) } else { json!([]) };
        assert_eq!(r["liberados"], esperado);
    }
    let h = ok(&mut s, "auditoria_listar", json!({}));
    assert!(!h.to_string().contains("texto-que-nao-e-nome-de-tela"));
    assert_eq!(h.as_array().unwrap().iter().filter(|l| l["acao"] == "olho.revelar").count(), 2);
}
