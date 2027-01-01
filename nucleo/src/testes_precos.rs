//! 0.9.20, peças e preços (etapa A; decisão do proprietário de 20/12/2026): o lucro sugerido das tabelas vale para as
//! peças e os serviços já cadastrados e para os novos, menos os de preço mudado à mão; a prévia e a senha do gerente
//! antes de mudar preços gravados; a ficha que protege, solta e religa; e quem não vê custos continua sem vê-los.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::{config, precos, produtos, usuarios, Servico};

const SENHA: &str = "12345678";

fn chamar(s: &mut Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

/// A recusa no campo certo.
fn recusa(s: &mut Servico, cmd: &str, d: Value, campo: &str) -> String {
    let r = chamar(s, cmd, d);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some(campo)), "{cmd}: {r}");
    r["erro"].as_str().unwrap_or_default().to_string()
}

fn liberar(s: &mut Servico, comando: &str, dados: &Value) {
    ok(s, "gerente_liberar", json!({ "senha": SENHA, "comando": comando, "dados": dados }));
}

/// A loja com a gerente Ana conectada. A Bia (caixa) entra com `entrar_bia`.
fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    s
}

fn entrar_bia(s: &mut Servico) {
    let bia = usuarios::criar(&s.banco_para_teste().conn, "disp", "Bia", SENHA, true).unwrap().id;
    ok(s, "entrar", json!({ "id": bia, "senha": SENHA }));
}

#[test]
fn comcfg_bloqueio_geral_impede_consulta_direta() {
    let mut s = loja();
    entrar_bia(&mut s);
    recusa(&mut s, "config_ler", json!({}), "gerente");
    assert_eq!(ok(&mut s, "ufs_listar", json!({}))["ufs"].as_array().unwrap().len(), 27);
}

#[test]
fn comcfg_caixa_bloqueado_nao_grava_ajustes_locais() {
    let mut s = loja();
    entrar_bia(&mut s);
    recusa(&mut s, "computador_salvar", json!({"caixa":"Outro", "imprimirDireto":true}), "gerente");
    assert_eq!(config::nome_caixa(&s.banco_para_teste().conn).unwrap(), "Caixa 1");
}

/// Dono, 29/12/2026: Impressão, Aparência, Corretor, Laya e Sobre abrem e salvam sem a senha do gerente.
#[test]
fn caixa_ve_e_salva_a_impressao_sem_gerente() {
    let mut s = loja();
    entrar_bia(&mut s);
    let sobre = ok(&mut s, "ajustes_livres_ler", json!({}));
    assert_eq!(sobre["versao"], env!("CARGO_PKG_VERSION"));
    assert_eq!(sobre["pecas"], 0);
    // Só o que as pílulas livres mostram: nada de CNPJ, taxas, limites, tabelas ou nome do caixa.
    let mut campos: Vec<_> = sobre.as_object().unwrap().keys().map(String::as_str).collect();
    campos.sort_unstable();
    assert_eq!(
        campos,
        [
            "dados",
            "dispositivo",
            "imprimirDireto",
            "imprimirLocal",
            "pecas",
            "rodapeOrcamento",
            "rodapeOs",
            "rodapeVenda",
            "versao"
        ]
    );
    let mut pedido = json!({ "imprimirDireto": true, "imprimirLocal": true, "rodapeVenda": " Obrigado! ",
                             "rodapeOrcamento": "Vale por 7 dias", "rodapeOs": "", "caixa": "Outro", "loja": "Outra" });
    let r = ok(&mut s, "impressao_salvar", pedido.clone());
    assert_eq!(
        (&r["imprimirDireto"], &r["imprimirLocal"], &r["rodapeVenda"]),
        (&json!(true), &json!(true), &json!("Obrigado!"))
    );
    // Tudo ou nada, e o campo recusado é dito.
    pedido["imprimirDireto"] = json!(false);
    pedido["rodapeOs"] = json!("x".repeat(301));
    recusa(&mut s, "impressao_salvar", pedido, "rodapeOs");
    assert_eq!(ok(&mut s, "ajustes_livres_ler", json!({})), r);
    let conn = &s.banco_para_teste().conn;
    assert_eq!(config::nome_caixa(conn).unwrap(), "Caixa 1");
    assert_eq!(config::nome_loja(conn).unwrap(), "Loja");
    recusa(&mut s, "config_ler", json!({}), "gerente");
}

#[test]
fn comcfg_caixa_sem_acesso_nao_recebe_percentuais_na_lista() {
    let mut s = loja();
    s.banco_para_teste().conn.execute("UPDATE usuario SET comissao = 370", []).unwrap();
    entrar_bia(&mut s);
    let usuarios = ok(&mut s, "usuarios_listar", json!({}));
    assert!(usuarios.as_array().unwrap().iter().all(|u| u["comissao"].as_str().unwrap_or("").is_empty()));
}

#[test]
fn comcfg_marca_de_acesso_separada_do_financeiro() {
    let mut s = loja();
    let a = ok(&mut s, "gerente_ler", json!({}));
    let acoes = a["acoes"].as_array().unwrap();
    for id in ["configuracoes", "comissao", "financeiro"] {
        assert!(acoes.iter().any(|a| a["id"] == id && a["soGerente"] == true), "{id}");
    }
    ok(&mut s, "gerente_salvar", json!({"acoes":{"comissao":false},"gerentes":{},"senha":SENHA}));
    entrar_bia(&mut s);
    recusa(&mut s, "config_ler", json!({}), "gerente");
    recusa(&mut s, "config_comissao_ler", json!({}), "gerente");
    recusa(&mut s, "comissoes", json!({}), "gerente");
}

fn comcfg_loja(config: bool, aba: bool, financeiro: bool) -> (Servico, String, String) {
    let mut s = loja();
    let ana = ok(&mut s, "estado", json!({}))["usuario"]["id"].as_str().unwrap().to_owned();
    let acoes = json!({"configuracoes":!config, "comissao":!aba, "financeiro":!financeiro});
    ok(&mut s, "gerente_salvar", json!({"acoes":acoes,"gerentes":{},"senha":SENHA}));
    entrar_bia(&mut s);
    let bia = ok(&mut s, "estado", json!({}))["usuario"]["id"].as_str().unwrap().to_owned();
    let c = &s.banco_para_teste().conn;
    usuarios::definir_comissao(c, &ana, "7").unwrap();
    usuarios::definir_comissao(c, &bia, "2,5").unwrap();
    for id in [&ana, &bia] {
        c.execute("INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, criado_em, criado_por, dispositivo)
            VALUES (?1,?1,'2026-01-01','2026-01-31',1,100,1,'2026-02-01T00:00:00Z',?1,'x')", [id]).unwrap();
    }
    (s, ana, bia)
}

#[test]
fn comcfg_permissoes_independentes_e_acesso_direto() {
    for geral in [false, true] {
        for aba in [false, true] {
            for financeiro in [false, true] {
                let (mut s, ana, bia) = comcfg_loja(geral, aba, financeiro);
                let pode = geral && aba;
                let r = chamar(&mut s, "config_comissao_ler", json!({}));
                assert_eq!(r["ok"], pode, "geral {geral} aba {aba} financeiro {financeiro}");
                assert_eq!(ok(&mut s, "permissao", json!({"acao":"comissao","consulta":true}))["pode"], pode);
                if pode {
                    assert!(r["dados"].to_string().contains(&bia));
                    assert!(!r["dados"].to_string().contains(&ana));
                    assert!(!r["dados"].to_string().contains("Ana"));
                } else {
                    assert_eq!(r["campo"], "gerente");
                }
                recusa(&mut s, "config_comissao_ler", json!({"usuarioId":ana,"gerente":true}), "gerente");
                assert_eq!(chamar(&mut s, "comissoes", json!({}))["ok"], financeiro);
            }
        }
    }
}

#[test]
fn comcfg_consulta_do_gerente_abre_cada_porta_sem_mudar_usuario() {
    for aba_livre in [false, true] {
        let (mut s, ana, bia) = comcfg_loja(false, aba_livre, false);
        recusa(&mut s, "config_comissao_ler", json!({}), "gerente");
        ok(&mut s, "gerente_liberar", json!({"acao":"configuracoes","senha":SENHA}));
        ok(&mut s, "config_ler", json!({}));
        let p = ok(&mut s, "permissao", json!({"acao":"comissao","consulta":true}));
        assert_eq!(p["pode"], aba_livre);
        if !aba_livre {
            recusa(&mut s, "config_comissao_ler", json!({}), "gerente");
            ok(&mut s, "gerente_liberar", json!({"acao":"comissao","senha":SENHA}));
        }
        assert_eq!(ok(&mut s, "config_comissao_ler", json!({}))["usuarioId"], bia);
        recusa(&mut s, "config_comissao_ler", json!({"usuarioId":ana}), "gerente");
        ok(&mut s, "gerente_encerrar", json!({"acoes":["configuracoes"]}));
        recusa(&mut s, "config_comissao_ler", json!({}), "gerente");
    }
}

#[test]
fn comcfg_financeiro_livre_vendas_saldos_e_fechamentos_individuais() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    for todos in [false, true, false] {
        if todos {
            ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
        }
        let r = ok(&mut s, "comissoes", json!({"usuarioId":ana,"todos":true}));
        let n = if todos { 2 } else { 1 };
        assert_eq!(r["vendedores"].as_array().unwrap().len(), n);
        assert_eq!(r["fechamentos"].as_array().unwrap().len(), n);
        assert_eq!(r.to_string().contains(&ana), todos);
        assert!(r.to_string().contains(&bia));
        recusa(&mut s, "config_comissao_ler", json!({}), "gerente");
        ok(&mut s, "gerente_encerrar", json!({"acoes":["financeiro_comissoes"]}));
    }
}

#[test]
fn comcfg_gerente_logado_tambem_confirma_consulta_e_gravacao() {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    ok(&mut s, "entrar", json!({"id":ana,"senha":SENHA}));
    let r = ok(&mut s, "comissoes", json!({}));
    assert!(!r.to_string().contains(&bia));
    recusa(&mut s, "config_comissao_ler", json!({"usuarioId":bia}), "gerente");
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    ok(&mut s, "config_comissao_ler", json!({"usuarioId":bia}));
    let d = json!({"usuarioId":bia,"percentual":"5","anterior":"2,5"});
    recusa(&mut s, "config_comissao_salvar", d.clone(), "gerente");
    liberar(&mut s, "config_comissao_salvar", &d);
    ok(&mut s, "config_comissao_salvar", d);
    let r = ok(&mut s, "comissoes", json!({}));
    assert!(!r.to_string().contains(&bia));
}

#[test]
fn comcfg_gerente_logado_confirma_taxa_propria() {
    let mut s = loja();
    let id = ok(&mut s, "estado", json!({}))["usuario"]["id"].clone();
    let d = json!({"usuarioId":id,"percentual":"6","anterior":""});
    recusa(&mut s, "config_comissao_salvar", d.clone(), "gerente");
    liberar(&mut s, "config_comissao_salvar", &d);
    ok(&mut s, "config_comissao_salvar", d);
}

#[test]
fn comcfg_diferencas_ocultas_nao_ocupam_a_lista_nem_sao_resolvidas() {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    ok(&mut s, "entrar", json!({"id":ana,"senha":SENHA}));
    let c = &s.banco_para_teste().conn;
    for i in 0..=202 {
        let quem = if i == 0 { &ana } else { &bia };
        c.execute(
            "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
            SELECT tabela,chave,id,?2,'testes','2026-01-01','registro',json_set(dados,'$.valor',4141)
             FROM alteracao WHERE tabela='comissao_fechamento' AND chave=json_array(?1) ORDER BY seq DESC LIMIT 1",
            rusqlite::params![quem, format!("conflito-{i}")],
        )
        .unwrap();
    }
    let id = c.last_insert_rowid();
    let l = ok(&mut s, "conflitos_listar", json!({}));
    assert!(l.as_array().unwrap().iter().any(|u| u["registroId"] == ana));
    assert_eq!(chamar(&mut s, "conflito_resolver", json!({"id":id,"usar":false}))["ok"], false);
    ok(&mut s, "conflitos_manter_todos", json!({}));
    // Nem a comissão visível pode ser dispensada junto com os cadastros.
    assert_eq!(
        contar(
            &mut s,
            "SELECT COUNT(*) FROM sync_conflito WHERE tabela='comissao_fechamento' AND resolvido_em IS NULL"
        ),
        203
    );
    let propria = l.as_array().unwrap().iter().find(|u| u["registroId"] == ana).unwrap();
    assert_eq!(propria["podeManterEmLote"], false);
    ok(
        &mut s,
        "conflito_resolver",
        json!({"id":propria["id"],"usar":false,"versao":propria["versao"],"confirmado":true}),
    );
    let c = &s.banco_para_teste().conn;
    let n: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM sync_conflito WHERE tabela='comissao_fechamento' AND resolvido_em IS NULL",
            [],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(n, 202);
}

#[test]
fn pec08_conferir_preco_normal_antes_de_imprimir() {
    let mut s = loja();
    let id = nova(&mut s, "Peça comum", com_custo("5"));
    let pedido = |preco: &str| {
        json!({"tipo":"etiquetas","id":json!({
        "itens":[{"produtoId":id,"quantidade":1,"precoNormal":preco}]}).to_string()})
    };
    ok(&mut s, "impressao", pedido("10,00"));
    s.banco_para_teste()
        .conn
        .execute("UPDATE produto_preco SET preco=1200 WHERE produto_id=?1 AND tabela=1", [id.clone()])
        .unwrap();
    recusa(&mut s, "impressao", pedido("10,00"), "precoNormal");
    let r = ok(&mut s, "impressao", pedido("12,00"));
    assert_eq!(r["etiquetas"]["etiquetas"][0]["preco"], "R$ 12,00");
}

#[test]
fn pec08_ajuste_nao_pode_cortar_a_validade_nas_bordas_do_a4() {
    let mut s = loja();
    let id = nova(&mut s, "Oferta", |f| {
        f["custo"] = json!("5");
        f["ofertaPreco"] = json!("8,50");
    });
    let pedido = |inicio: i64, quantidade: i64, x: i64, y: i64| {
        json!({"tipo":"etiquetas","id":json!({
        "modelo":"65","inicio":inicio,"ajusteX":x,"ajusteY":y,
        "itens":[{"produtoId":id,"quantidade":quantidade,"oferta":{"preco":"8,50","validade":"Sem data final"}}]}).to_string()})
    };
    ok(&mut s, "impressao", pedido(1, 4, 100, 0));
    recusa(&mut s, "impressao", pedido(5, 1, 100, 0), "ajusteX");
    recusa(&mut s, "impressao", pedido(65, 2, -100, 0), "ajusteX");
    ok(&mut s, "impressao", pedido(5, 1, 0, 0));
}

#[test]
fn pec08_preparar_etiqueta_e_leitura_e_preferencias_sao_gravadas_a_parte() {
    let mut s = loja();
    let id = nova(&mut s, "Peça comum", com_custo("5"));
    let p = json!({"modelo":"65","loja":true,"barras":false,"ajusteX":12,"ajusteY":-20});
    let mut pedido = p.clone();
    pedido["itens"] = json!([{"produtoId":id,"quantidade":1}]);
    let r = ok(&mut s, "impressao", json!({"tipo":"etiquetas","id":pedido.to_string()}));
    assert_eq!(r["etiquetas"]["modelo"]["id"], "65");
    assert_eq!(ok(&mut s, "etiquetas_opcoes", json!({}))["modelo"], "33");
    ok(&mut s, "etiquetas_guardar_opcoes", p.clone());
    let opcoes = ok(&mut s, "etiquetas_opcoes", json!({}));
    for (campo, valor) in p.as_object().unwrap() {
        assert_eq!(&opcoes[campo], valor);
    }
}

#[test]
fn pec08_etiquetas_normais_e_em_oferta_na_mesma_folha() {
    let mut s = loja();
    let id = nova(&mut s, "Peça em oferta", |f| {
        f["custo"] = json!("5");
        f["ofertaPreco"] = json!("8,50");
        f["ofertaAte"] = json!("31/12/2099");
    });
    let oferta = json!({"preco":"8,50","validade":"Até 31/12/2099"});
    let itens = json!([{"produtoId":id,"quantidade":1},{"produtoId":id,"quantidade":2,"oferta":oferta}]);
    let dados = json!({"tipo":"etiquetas","id":json!({"itens":itens,"barras":true}).to_string()});
    let r = ok(&mut s, "impressao", dados);
    let folhas = &r["etiquetas"]["etiquetas"];
    assert_eq!(folhas[0]["preco"], "R$ 10,00");
    assert_eq!(folhas[1]["preco"], "R$ 8,50");
    assert_eq!(folhas[0]["validade"], "");
    assert_eq!(folhas[1]["validade"], "Até 31/12/2099");
    assert_eq!(folhas[2], folhas[1]);
    assert_eq!(folhas[0]["barras"], folhas[1]["barras"]);
    let previa = ok(&mut s, "etiqueta_previa", json!({"id":id}));
    assert_eq!(previa["preco"], "10,00");
    assert_eq!(previa["oferta"], oferta);
}

#[test]
fn pec08_etiqueta_nao_imprime_oferta_vencida_ou_diferente_da_escolhida() {
    let mut s = loja();
    let id = nova(&mut s, "Peça em oferta", |f| {
        f["custo"] = json!("5");
        f["ofertaPreco"] = json!("8,50");
    });
    let oferta = json!({"preco":"8,50","validade":"Sem data final"});
    let pedido = |o: Value| {
        json!({"tipo":"etiquetas","id":json!({
        "itens":[{"produtoId":id,"quantidade":1,"oferta":o}]}).to_string()})
    };
    let falso = pedido(json!({"preco":"1,00","validade":"Sem data final"}));
    assert_eq!(chamar(&mut s, "impressao", falso)["ok"], false);
    let previa = ok(&mut s, "etiqueta_previa", json!({"id":id}));
    assert_eq!(previa["oferta"], oferta);
    let r = ok(&mut s, "impressao", pedido(oferta.clone()));
    assert_eq!(r["etiquetas"]["etiquetas"][0]["validade"], "Sem data final");
    s.banco_para_teste()
        .conn
        .execute("UPDATE produto SET oferta_ate=date('now','localtime') WHERE id=?1", [&id])
        .unwrap();
    assert_eq!(chamar(&mut s, "impressao", pedido(oferta))["ok"], false);
    let hoje = ok(&mut s, "etiqueta_previa", json!({"id":id}))["oferta"].clone();
    assert!(hoje["validade"].as_str().unwrap().starts_with("Até "));
    ok(&mut s, "impressao", pedido(hoje.clone()));
    s.banco_para_teste().conn.execute("UPDATE produto SET oferta_ate='2000-01-01' WHERE id=?1", [&id]).unwrap();
    assert_eq!(chamar(&mut s, "impressao", pedido(hoje))["ok"], false);
    assert!(ok(&mut s, "etiqueta_previa", json!({"id":id}))["oferta"].is_null());
    assert_eq!(ok(&mut s, "impressao", pedido(Value::Null))["etiquetas"]["etiquetas"][0]["preco"], "R$ 10,00");
}

#[test]
fn etiqueta16_leitor_e_listas_acham_so_a_peca_da_etiqueta() {
    let mut s = loja();
    let id = nova(&mut s, "Filtro de ar", com_custo("5"));
    let codigo = abrir(&mut s, &id)["codigo"].as_str().unwrap().to_owned();
    let curto = codigo.replace('-', "");
    nova(&mut s, "Filtro parecido", |f| {
        f["custo"] = json!("6");
        f["codigo"] = json!(format!("{curto}X"));
    });
    for texto in [&codigo, &curto] {
        // Enter do leitor em Vender e Etiquetas.
        let r = ok(&mut s, "produto_por_codigo", json!({"texto":texto}));
        assert_eq!(r["id"], id);
        assert_eq!(r["repetidos"], 1);
        // EscolherPeca em Compras e OS, e a lista organizada em Peças.
        for ordem in ["", "recente", "az", "dia", "entrada", "ambos"] {
            let mut pedido = json!({"texto":texto,"inativas":false,"deslocamento":0,"limite":100});
            if !ordem.is_empty() {
                pedido["organizacao"] = json!({"ordem":ordem});
            }
            let lista = ok(&mut s, "produtos_buscar", pedido);
            let itens = lista["itens"].as_array().unwrap();
            assert_eq!(itens[0]["id"], id, "{ordem}");
            assert_eq!(itens.iter().filter(|p| p["codigoExato"] == true).count(), 1);
        }
    }
    let pedido = json!({"tipo":"etiquetas","id":json!({"barras":true,"modelo":"65",
        "itens":[{"produtoId":id,"quantidade":1}]}).to_string()});
    let folha = ok(&mut s, "impressao", pedido);
    let e = &folha["etiquetas"]["etiquetas"][0];
    assert_eq!(e["textoBarras"], codigo);
    assert_eq!(e["barras"], crate::etiquetas::code128(&curto).unwrap());
    nova(&mut s, "Outro fabricante", |f| {
        f["custo"] = json!("7");
        f["codigoOriginal"] = json!(curto);
    });
    for texto in [&codigo, &curto] {
        let r = ok(&mut s, "produto_por_codigo", json!({"texto":texto}));
        assert!(r["id"].is_null());
        assert_eq!(r["repetidos"], 2);
    }
    let e = ok(&mut s, "etiqueta_previa", json!({"id":id}));
    assert_eq!(e["barras"], crate::etiquetas::code128(&codigo).unwrap());
}

#[test]
fn etiqueta16_ajuste_preserva_as_duas_margens_das_barras() {
    let mut s = loja();
    let id = nova(&mut s, "Filtro de óleo", com_custo("5"));
    for (inicio, x) in [(1, -48), (5, 49)] {
        let pedido = json!({"tipo":"etiquetas","id":json!({"barras":true,"modelo":"65","inicio":inicio,
            "ajusteX":x,"itens":[{"produtoId":id,"quantidade":1}]}).to_string()});
        recusa(&mut s, "impressao", pedido, "ajusteX");
    }
}

#[test]
fn pec05_etiqueta_com_grafias_diferentes_indica_o_assistente() {
    let mut s = loja();
    for codigo in ["A-123", "a123"] {
        nova(&mut s, codigo, |f| {
            f["codigo"] = json!(codigo);
            f["custo"] = json!("10");
        });
    }
    let id = nova(&mut s, "Terceira", |f| {
        f["codigo"] = json!("A 123");
        f["custo"] = json!("10");
    });
    let r = ok(&mut s, "etiqueta_previa", json!({"id":id}));
    assert!(r["bloqueio"].as_str().unwrap().contains("Assistente de XML › Duplicatas"));
}

#[test]
fn pec05_caixas_sem_rede_mostram_as_alternativas_antes_de_vender() {
    let mut s = loja();
    let id = nova(&mut s, "Primeira", |f| {
        f["codigo"] = json!("A-123");
        f["custo"] = json!("10");
    });
    let outro = nova(&mut s, "Outra", |f| {
        f["codigo"] = json!("a123");
        f["custo"] = json!("10");
    });
    s.banco_para_teste().conn.execute("UPDATE produto SET codigo_validado=0 WHERE id=?1", [&outro]).unwrap();
    let r = ok(&mut s, "produto_por_codigo", json!({"texto":"A-123"}));
    assert!(r["id"].is_null());
    for i in [id, outro] {
        assert!(r["opcoes"].as_array().unwrap().iter().any(|p| p["id"] == i));
    }
}

#[test]
fn pec05_prefixo_sem_eleicao_por_comando_direto() {
    let mut s = loja();
    assert_eq!(chamar(&mut s, "codigos_assumir", json!({}))["ok"], false);
    assert!(ok(&mut s, "codigos_situacao", json!({}))["proximoCodigo"].as_str().unwrap().ends_with("-0001"));
}

#[test]
fn pec05_leitor_sem_cortar_a_ultima_opcao() {
    let mut s = loja();
    for i in 0..53 {
        let codigo = format!("AA{}77", "-".repeat(i));
        nova(&mut s, &codigo, |f| {
            f["codigo"] = json!(codigo);
            f["custo"] = json!("1");
        });
    }
    for pendente in [false, true] {
        if pendente {
            s.banco_para_teste().conn.execute("UPDATE produto SET codigo_validado=0", []).unwrap();
        }
        let l = ok(&mut s, "produto_por_codigo", json!({"texto":"AA77"}));
        assert_eq!(l["opcoes"].as_array().unwrap().len(), 53);
    }
}

#[test]
fn pec12_conferencia_reaproveita_regras_so_na_mesma_consulta() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let b = crate::banco::Banco::em_memoria().unwrap();
    let c = &b.conn;
    config::gravar(c, "loja_uf", "SP").unwrap();
    let leituras = Arc::new(AtomicUsize::new(0));
    let medir = leituras.clone();
    c.authorizer(Some(move |a: AuthContext<'_>| {
        if let AuthAction::Read { table_name: "regra_st", column_name: "com_st" } = a.action {
            medir.fetch_add(1, Ordering::Relaxed);
        }
        Authorization::Allow
    }))
    .unwrap();
    let consultar = |data: &str| {
        leituras.store(0, Ordering::Relaxed);
        let resultado = crate::fiscal::conferir(c, data).unwrap();
        (resultado, leituras.load(Ordering::Relaxed))
    };
    let inserir = |id: &str, cest: &str, manual: &str| {
        c.execute(
            "INSERT INTO produto(id,codigo,nome,cest,csosn,criado_em,atualizado_em,dispositivo)
                   VALUES(?1,?1,?1,?2,?3,'','','teste')",
            [id, cest, manual],
        )
        .unwrap();
    };
    inserir("a", "01.001.00", "");
    inserir("b", "01.001.00", "500");
    inserir("c", "99.999.99", "");
    let (_, simples) = consultar("2026-11-26");
    for i in 1..=12 {
        inserir(&format!("r{i}"), "01.001.00", "");
        inserir(&format!("s{i}"), "01.001.00", "500");
        inserir(&format!("t{i}"), "99.999.99", "");
    }
    let (lista, muitas) = consultar("2026-11-26");
    assert_eq!((lista.total_pecas, lista.conflitos.len(), lista.a_definir.len()), (39, 13, 13));
    assert!(lista.conflitos.iter().all(|p| p.csosn == "500" && p.sugerido == "102"));
    config::gravar(c, "loja_uf", "AL").unwrap();
    let (outra, _) = consultar("2026-11-26");
    assert_eq!((outra.conflitos.len(), outra.a_definir.len()), (0, 26));
    assert!(simples > 0);
    assert_eq!(muitas, simples, "repetir os mesmos grupos não deve repetir a consulta");
}

#[test]
fn pec12_previa_busca_nomes_uma_vez_e_ordena_antes_do_corte() {
    use rusqlite::functions::FunctionFlags;
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Arc,
    };
    let b = crate::banco::Banco::em_memoria().unwrap();
    let c = &b.conn;
    for i in 0..=210 {
        let nome = if i == 210 {
            "Árvore"
        } else if i == 209 {
            "Arvore"
        } else {
            "Bucha"
        };
        c.execute(
            "INSERT INTO produto(id,codigo,nome,custo,criado_em,atualizado_em,dispositivo)
                   VALUES(?1,?1,?2,100,'','','teste')",
            [&format!("P{i:03}"), nome],
        )
        .unwrap();
    }
    let lucros = [2, 1].map(|numero| config::MudancaNoLucro {
        numero,
        nome: format!("Tabela {numero}"),
        servico: false,
        antes: None,
        depois: Some(1000),
    });
    let plano = precos::Plano::mudar(c, lucros.to_vec()).unwrap();
    let leituras = Arc::new(AtomicUsize::new(0));
    let medir = leituras.clone();
    c.create_scalar_function(
        "medir_consulta",
        0,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS,
        move |_| {
            medir.fetch_add(1, Ordering::Relaxed);
            Ok(true)
        },
    )
    .unwrap();
    // A subconsulta sem correlação é executada uma vez por consulta, mesmo reutilizando o comando preparado.
    c.execute_batch("CREATE TEMP VIEW produto AS SELECT * FROM main.produto WHERE (SELECT medir_consulta())").unwrap();
    let p = plano.para_a_tela(c).unwrap();
    let lista = p["mudancas"].as_array().unwrap();
    assert_eq!(p["pecasComPrecoNovo"], 211);
    assert_eq!(p["precosNovos"], 422);
    assert_eq!(lista.len(), 200);
    assert_eq!(lista[0]["codigo"], "P209");
    assert_eq!(lista[0]["tabela"], 1);
    assert_eq!(lista[1]["tabela"], 2);
    assert_eq!(lista[2]["nome"], "Árvore");
    assert_eq!(lista[199]["codigo"], "P097");
    assert_eq!(leituras.load(Ordering::Relaxed), 1);
}

#[test]
fn pec06_erro_fiscal_da_juncao_sem_custos() {
    let mut s = loja();
    let d = nova(&mut s, "D", com_custo("12"));
    let k = nova(&mut s, "K", com_custo("15"));
    s.banco_para_teste().conn.execute("UPDATE produto SET origem=1 WHERE id=?1", [&d]).unwrap();
    entrar_bia(&mut s);
    let dados = json!({"produtoId":d,"paraId":k});
    liberar(&mut s, "produto_juntar", &dados);
    let msg = recusa(&mut s, "produto_juntar", dados, "fiscal");
    assert!(!msg.contains("12,00") && !msg.contains("15,00"), "{msg}");
}

fn ficha_em_disputa(s: &mut Servico, alteracao: &str) -> (String, i64) {
    let p = nova(s, "Original", com_custo("10"));
    let c = &s.banco_para_teste().conn;
    c.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
               SELECT tabela,chave,id,'anterior','testes','2026-01-01','registro',json_patch(dados,?2)
               FROM alteracao WHERE tabela='produto' AND chave=json_array(?1) ORDER BY seq DESC LIMIT 1",
        rusqlite::params![p, alteracao],
    )
    .unwrap();
    (p, c.last_insert_rowid())
}

fn comparacao(s: &mut Servico, id: i64) -> Value {
    let lista = ok(s, "conflitos_listar", json!({}));
    lista.as_array().unwrap().iter().find(|c| c["id"] == id).unwrap().clone()
}

#[test]
fn tro02_recontagem_respeita_permissao_de_ajuste() {
    for livre in [false, true] {
        let mut s = loja();
        ok(&mut s, "gerente_salvar", json!({"acoes":{"ajustar_estoque":!livre},"gerentes":{},"senha":SENHA}));
        let p = nova(&mut s, "Filtro", com_custo("5"));
        entrar_bia(&mut s);
        let c = &s.banco_para_teste().conn;
        for disp in ["um", "dois"] {
            c.execute("INSERT INTO estoque_movimento(id,produto_id,quantidade,tipo,dispositivo,criado_em,contagens_anteriores)
                 VALUES (?1,?2,1,'ajuste',?1,'2026-12-20','[]')", [disp,&p]).unwrap();
        }
        crate::sync::verificar_depois(c).unwrap();
        let id: i64 =
            c.query_row("SELECT id FROM sync_conflito WHERE tipo='contagem_concorrente'", [], |r| r.get(0)).unwrap();
        let l = comparacao(&mut s, id);
        let d = json!({"id":id,"usar":false,"versao":l["versao"],"confirmado":true});
        assert_eq!(l["pedeSenha"], !livre);
        if !livre {
            recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
            assert_eq!(comparacao(&mut s, id)["versao"], l["versao"]);
            liberar(&mut s, "conflito_resolver", &d);
        }
        ok(&mut s, "conflito_resolver", d);
        let c = &s.banco_para_teste().conn;
        assert!(c
            .query_row("SELECT resolvido_em IS NOT NULL FROM sync_conflito WHERE id=?1", [id], |r| r.get::<_, bool>(0))
            .unwrap());
    }
}

#[test]
fn pec05_oferta_da_ficha_exige_permissao_de_precos() {
    let mut s = loja();
    let (_, id) = ficha_em_disputa(&mut s, r#"{"oferta_preco":273,"oferta_ate":"2028-01-01"}"#);
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    let d = json!({"id":id,"usar":true,"versao":l["versao"].as_str().unwrap_or_default(),"confirmado":true});
    recusa(&mut s, "conflito_resolver", d.clone(), "precos");
    liberar(&mut s, "conflito_resolver", &d);
    ok(&mut s, "conflito_resolver", d);
}

#[test]
fn pec05_proposta_nao_troca_o_destino_da_gravacao() {
    let mut s = loja();
    let outro = nova(&mut s, "Intacta", com_custo("10"));
    let (_, id) = ficha_em_disputa(&mut s, &json!({"id":outro,"nome":"Outra proposta"}).to_string());
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"],"confirmado":true}), "versao");
    assert_eq!(abrir(&mut s, &outro)["nome"], "Intacta");
}

#[test]
fn pec05_proposta_atualizada_com_o_mesmo_id() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"nome":"Primeira"}"#);
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    s.banco_para_teste()
        .conn
        .execute("UPDATE sync_conflito SET dados_perdeu=json_set(dados_perdeu,'$.nome','Outra') WHERE id=?1", [id])
        .unwrap();
    recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"],"confirmado":true}), "versao");
    assert_eq!(abrir(&mut s, &p)["nome"], "Original");
}

#[test]
fn pec06_juncao_exige_as_duas_fichas_da_previa() {
    let mut s = loja();
    let d = nova(&mut s, "Parte A", com_custo("10"));
    let k = nova(&mut s, "Parte B", com_custo("10"));
    let mut dados = json!({"produtoId":d,"paraId":k});
    let r = ok(&mut s, "produto_juntar_previa", dados.clone());
    dados["versao"] = json!(r["versao"].as_str().unwrap_or_default());
    s.banco_para_teste().conn.execute("UPDATE produto SET nome='Mudou' WHERE id=?1", [&k]).unwrap();
    recusa(&mut s, "produto_juntar", dados, "versao");
    recusa(&mut s, "produto_juntar", json!({"produtoId":d,"paraId":k}), "versao");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
}

#[test]
fn pec05_conferir_versao_ao_gravar() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"nome":"Proposta"}"#);
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    s.banco_para_teste().conn.execute("UPDATE produto SET nome='Mais recente' WHERE id=?1", [&p]).unwrap();
    recusa(
        &mut s,
        "conflito_resolver",
        json!({"id":id,"usar":true,"versao":l["versao"].as_str().unwrap_or_default(),"confirmado":true}),
        "versao",
    );
    assert_eq!(abrir(&mut s, &p)["nome"], "Mais recente");
    let l = comparacao(&mut s, id);
    recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"]}), "confirmado");
}

#[test]
fn pec05_caixa_que_recebe_apenas_a_decisao_pode_desfazer() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"nome":"Proposta"}"#);
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    ok(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"confirmado":true,"versao":l["versao"]}));
    let mut b = crate::banco::Banco::em_memoria().unwrap();
    crate::faixas::para_testes::receber(&mut b, s.banco_para_teste());
    let lista = crate::sync::conflitos(&b.conn).unwrap();
    assert!(lista.iter().any(|c| c.registro_id == p && !c.desfazer.is_empty()));
}

#[test]
fn pec05_versao_nao_perde_codigo_anterior_nem_ao_desfazer() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"codigo":"PROPOSTO-18"}"#);
    let anterior = abrir(&mut s, &p)["codigo"].clone();
    entrar_bia(&mut s);
    for reverter in [false, true] {
        let c = comparacao(&mut s, id);
        let desfazer = if reverter { c["desfazer"].as_str().unwrap() } else { "" };
        ok(
            &mut s,
            "conflito_resolver",
            json!({"id":id,"usar":true,"confirmado":true,"desfazer":desfazer,"versao":c["versao"]}),
        );
        for codigo in [anterior.clone(), json!("PROPOSTO18")] {
            assert_eq!(ok(&mut s, "produto_por_codigo", json!({"texto":codigo}))["id"], p);
        }
    }
}

#[test]
fn pec05_reverter_a_decisao_vigente_mesmo_com_relogios_diferentes() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"nome":"Proposta"}"#);
    let l = comparacao(&mut s, id);
    ok(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"],"confirmado":true}));
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO sync_resolucao(id,tabela,chave,ficou,perdeu,escolha,usuario_id,quando,decisoes)
          SELECT 'outro',tabela,chave,ficou,perdeu,escolha,usuario_id,'2099-01-01',json_set(decisoes,'$.versao','outra')
          FROM sync_resolucao WHERE escolha='usar'",
            [],
        )
        .unwrap();
    let h = comparacao(&mut s, id);
    assert!(h["desfazer"].as_str().is_some_and(|v| !v.is_empty()));
    ok(
        &mut s,
        "conflito_resolver",
        json!({"id":id,"usar":true,"confirmado":true,"desfazer":h["desfazer"],"versao":h["versao"]}),
    );
    assert_eq!(abrir(&mut s, &p)["nome"], "Original");
}

#[test]
fn pec05_limpeza_preserva_desfazer_da_decisao_atual() {
    let mut s = loja();
    let (_, id) = ficha_em_disputa(&mut s, r#"{"nome":"Decidida"}"#);
    let l = comparacao(&mut s, id);
    ok(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"],"confirmado":true}));
    let c = &mut s.banco_para_teste().conn;
    c.execute("INSERT INTO sync_conflito(id,tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu,resolvido_em)
        SELECT id+5100,tabela,chave,ficou,'outra',dispositivo,quando,tipo,dados_perdeu,resolvido_em FROM sync_conflito WHERE id=?1",[id]).unwrap();
    crate::sync::aplicar(c, &[]).unwrap();
    assert!(crate::sync::conflitos(c).unwrap().iter().any(|r| r.id == id && !r.desfazer.is_empty()));
}

#[test]
fn pec05_historico_com_mais_de_duzentas_pendencias() {
    let mut s = loja();
    let (_, id) = ficha_em_disputa(&mut s, r#"{"nome":"Proposta"}"#);
    let l = comparacao(&mut s, id);
    ok(&mut s, "conflito_resolver", json!({"id":id,"usar":true,"versao":l["versao"],"confirmado":true}));
    s.banco_para_teste()
        .conn
        .execute(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<201)
        INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
        SELECT tabela,chave,ficou,'outro-'||i,dispositivo,quando,tipo,dados_perdeu FROM sync_conflito,n WHERE id=?1",
            [id],
        )
        .unwrap();
    let lista = ok(&mut s, "conflitos_listar", json!({}));
    assert!(lista.as_array().unwrap().iter().any(|r| r["id"] == id && r["desfazer"] != ""));
    assert_eq!(lista.as_array().unwrap().len(), 202);
}

#[test]
fn pec05_desfazer_usa_comparacao_e_conserva_historico() {
    let mut s = loja();
    let (p, id) = ficha_em_disputa(&mut s, r#"{"nome":"Proposta"}"#);
    entrar_bia(&mut s);
    let l = comparacao(&mut s, id);
    ok(
        &mut s,
        "conflito_resolver",
        json!({"id":id,"usar":true,"versao":l["versao"].as_str().unwrap_or_default(),"confirmado":true}),
    );
    assert_eq!(abrir(&mut s, &p)["nome"], "Proposta");
    let h = comparacao(&mut s, id);
    assert!(h["desfazer"].as_str().is_some_and(|x| !x.is_empty()));
    assert!(h["campos"].to_string().contains("Original"));
    let d = json!({"id":id,"usar":true,"versao":h["versao"],"desfazer":h["desfazer"],"confirmado":true});
    ok(&mut s, "conflito_resolver", d.clone());
    assert_eq!(abrir(&mut s, &p)["nome"], "Original");
    assert_eq!(chamar(&mut s, "conflito_resolver", d)["ok"], false);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao='conflito.resolver'"), 2);
}

#[test]
fn pec05_codigos_equivalentes_na_busca_e_no_assistente() {
    let mut s = loja();
    let mut ids = Vec::new();
    for codigo in ["A-123", "a123", "A 123"] {
        ids.push(nova(&mut s, codigo, |f| {
            f["codigo"] = json!(codigo);
            f["custo"] = json!("10");
        }));
    }
    for texto in ["A-123", "a123", "A 123"] {
        let r = ok(&mut s, "produto_por_codigo", json!({"texto":texto}));
        assert!(r["id"].is_null(), "{r}");
        assert_eq!(r["repetidos"], 3);
    }
    let r = ok(&mut s, "codigos_situacao", json!({}));
    let g = r["repetidos"].as_array().unwrap().iter().find(|g| g["tipo"] == "interno").expect("grupo no assistente");
    let pecas = g["pecas"].as_array().unwrap();
    assert_eq!(pecas.len(), 3);
    for id in ids {
        assert!(pecas.iter().any(|p| p["id"] == id));
    }
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
}

#[test]
fn pec06_variacoes_identificadas_no_assistente_sem_juntar() {
    let mut s = loja();
    let id = nova(&mut s, "Camisa", |f| {
        f["codigoOriginal"] = json!("FAB-1");
        f["marca"] = json!("Marca");
        f["variacao"] = json!("P");
        f["custo"] = json!("10");
    });
    ok(&mut s, "produto_variacao_criar", json!({"id":id,"atual":"P","nova":"M"}));
    let r = ok(&mut s, "codigos_situacao", json!({}));
    let g = r["repetidos"].as_array().unwrap().iter().find(|g| g["tipo"] == "original").expect("mesma marca e modelo");
    let pecas = g["pecas"].as_array().unwrap();
    assert_eq!(pecas.len(), 2);
    for tamanho in ["P", "M"] {
        assert!(pecas.iter().any(|p| p["variacao"] == tamanho));
    }
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
}

fn diferenca_assistente(s: &mut Servico, tabela: &str) -> i64 {
    let conn = &s.banco_para_teste().conn;
    conn.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
                  VALUES(?1,json_array('exemplo'),'atual',?1,'teste','2026-12-01','registro')",
        [tabela],
    )
    .unwrap();
    conn.last_insert_rowid()
}

#[test]
fn pec06_conflito_e_previa_nao_exibem_taxas_sem_senha() {
    let mut s = loja();
    let d = nova(&mut s, "Modelo A", com_custo("10"));
    let k = nova(&mut s, "Modelo B", com_custo("10"));
    let conn = &s.banco_para_teste().conn;
    conn.execute("UPDATE produto SET comissao=521 WHERE id=?1", [&d]).unwrap();
    conn.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
         SELECT tabela,chave,id,'anterior','testes','2026-01-01','registro',json_set(dados,'$.comissao',575,'$.nome','Outra')
         FROM alteracao WHERE tabela='produto' AND chave=json_array(?1) ORDER BY seq DESC LIMIT 1",
        [&d]).unwrap();
    let id = conn.last_insert_rowid();
    let dados = json!({"produtoId":d,"paraId":k});
    for caixa in [false, true] {
        if caixa {
            entrar_bia(&mut s);
        }
        let l = ok(&mut s, "conflitos_listar", json!({})).to_string();
        let previa = ok(&mut s, "produto_juntar_previa", dados.clone());
        assert_eq!(previa["paraId"], k);
        assert_eq!(previa.as_object().unwrap().len(), 3);
        assert_eq!(previa["versao"].as_str().unwrap().len(), 64);
        let divergencias = previa["divergencias"].to_string();
        assert!(
            divergencias.contains("Comissões diferentes")
                && !divergencias.contains("521")
                && !divergencias.contains("5,21")
        );
        assert!(l.contains("Outra") && !l.contains("comissao"));
        ok(&mut s, "gerente_liberar", json!({"acao":"historico_comissoes","senha":SENHA}));
        assert!(ok(&mut s, "conflitos_listar", json!({})).to_string().contains("comissao"));
        recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":true}), "gerente");
        ok(&mut s, "gerente_encerrar", json!({"acoes":["historico_comissoes"]}));
    }
}

#[test]
fn pec06_caixa_confere_sem_expor_custos_e_junta_com_confirmacao() {
    let mut s = loja();
    let d = nova(&mut s, "Modelo A", com_custo("12"));
    let k = nova(&mut s, "Modelo B", com_custo("15"));
    entrar_bia(&mut s);
    let mut dados = json!({"produtoId":d,"paraId":k});
    let r = ok(&mut s, "produto_juntar_previa", dados.clone());
    dados["versao"] = r["versao"].clone();
    assert!(!r.to_string().contains("12,00") && !r.to_string().contains("15,00"));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
    // Conferir é de todos. Juntar soma o estoque e não se desfaz: pede a senha do gerente.
    recusa(&mut s, "produto_juntar", dados.clone(), "gerente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
    liberar(&mut s, "produto_juntar", &dados);
    ok(&mut s, "produto_juntar", dados);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 1);
    // O que chegar depois passa para a mesma peça, sem senha de novo.
    ok(&mut s, "produto_juntar_completar", json!({"produtoId":d}));
    // Escolher outro destino e reativar mudam a junção: pedem o gerente.
    recusa(&mut s, "produto_juncao_escolher", json!({"produtoId":d,"paraId":k,"versao":""}), "gerente");
    recusa(&mut s, "produto_juncao_reativar", json!({"produtoId":d}), "gerente");
}

#[test]
fn pec06_juntar_com_taxas_diferentes_exige_autorizacao() {
    let mut s = loja();
    let d = nova(&mut s, "Modelo A", com_custo("10"));
    let k = nova(&mut s, "Modelo B", com_custo("10"));
    s.banco_para_teste().conn.execute("UPDATE produto SET comissao=123 WHERE id=?1", [&d]).unwrap();
    let mut dados = json!({"produtoId":d,"paraId":k});
    dados["versao"] = ok(&mut s, "produto_juntar_previa", dados.clone())["versao"].clone();
    recusa(&mut s, "produto_juntar", dados.clone(), "gerente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_juncao"), 0);
    liberar(&mut s, "produto_juntar", &dados);
    ok(&mut s, "produto_juntar", dados);
}

#[test]
fn pec05_configuracoes_livres_nao_mudam_distribuidor_nem_gaveta() {
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({"acoes":{"configuracoes":false},"gerentes":{},"senha":SENHA}));
    entrar_bia(&mut s);
    ok(&mut s, "config_ler", json!({}));
    for chave in ["codigos_distribuidor", "caixa_loja_gaveta", "gerente_livres"] {
        let conn = &s.banco_para_teste().conn;
        conn.execute(
            "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
            VALUES('config',json_array(?1),'atual',?1,'teste','2026-01-01','registro',json_object('chave',?1,'valor','teste'))",
            [chave]).unwrap();
        let id = conn.last_insert_rowid();
        recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":true}), "gerente");
    }
}

#[test]
fn tro06_sem_lista_nao_aceita_cadastros_que_acabaram_de_chegar() {
    let mut s = loja();
    diferenca_assistente(&mut s, "pessoa");
    ok(&mut s, "conflitos_manter_todos", json!({}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 1);
}

#[test]
fn tro06_aviso_ampliado_no_mesmo_id_exige_nova_conferencia() {
    let mut s = loja();
    let id = diferenca_assistente(&mut s, "compra");
    s.banco_para_teste()
        .conn
        .execute("UPDATE sync_conflito SET tipo='lancamento',perdeu='a,b' WHERE id=?1", [id])
        .unwrap();
    let previa = comparacao(&mut s, id);
    let pedido = json!({"id":id,"usar":false,"versao":previa["versao"],"confirmado":true});
    s.banco_para_teste().conn.execute("UPDATE sync_conflito SET perdeu='a,b,c' WHERE id=?1", [id]).unwrap();
    recusa(&mut s, "conflito_resolver", pedido, "versao");
    let atual = comparacao(&mut s, id);
    assert_ne!(previa["versao"], atual["versao"]);
    recusa(&mut s, "conflito_resolver", json!({"id":id,"usar":false,"versao":atual["versao"]}), "confirmado");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao"), 0);
    ok(&mut s, "conflito_resolver", json!({"id":id,"usar":false,"versao":atual["versao"],"confirmado":true}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao WHERE perdeu='a,b,c'"), 1);
}

#[test]
fn tro06_lote_do_caixa_considera_so_cadastros_exibidos() {
    let mut s = loja();
    let p = diferenca_assistente(&mut s, "produto");
    let a = diferenca_assistente(&mut s, "pagamento");
    entrar_bia(&mut s);
    let lista = ok(&mut s, "conflitos_listar", json!({}));
    let campos = lista.as_array().unwrap();
    assert_eq!(campos.iter().find(|x| x["id"] == p).unwrap()["podeManterEmLote"], true);
    assert_eq!(campos.iter().find(|x| x["id"] == a).unwrap()["podeManterEmLote"], false);
    diferenca_assistente(&mut s, "pessoa");
    recusa(&mut s, "conflitos_manter_todos", json!({"ids":[p,a]}), "gerente");
    ok(&mut s, "conflitos_manter_todos", json!({"ids":[p]}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NOT NULL"), 1);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao WHERE tabela='produto'"), 1);
}

#[test]
fn tro06_lote_do_gerente_nao_dispensar_documento_nem_dinheiro() {
    let mut s = loja();
    for tabela in ["pessoa", "produto", "pagamento", "cheque"] {
        diferenca_assistente(&mut s, tabela);
    }
    for (tabela, tipo) in [
        ("compra", "lancamento"),
        ("compra", "estorno_repetido"),
        ("venda", "cancelamento_repetido"),
        ("devolucao", "desfazer_repetido"),
        ("credito_fornecedor", "credito_fornecedor_a_mais"),
        ("repasse_sem_cheque", "repasse_sem_cheque"),
    ] {
        s.banco_para_teste()
            .conn
            .execute(
                "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
              VALUES(?1,?2,'atual','a,b','teste','2026-12-01',?2)",
                [tabela, tipo],
            )
            .unwrap();
    }
    let ids: Vec<i64> = s
        .banco_para_teste()
        .conn
        .prepare("SELECT id FROM sync_conflito")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    ok(&mut s, "conflitos_manter_todos", json!({"ids":ids}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 8);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao WHERE tabela NOT IN ('produto','pessoa')"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao WHERE tabela IN ('produto','pessoa')"), 2);
}

#[test]
fn pec05_assistente_caixa_sem_configuracoes_e_com_pagamentos_protegidos() {
    let mut s = loja();
    let p = diferenca_assistente(&mut s, "produto");
    let a = diferenca_assistente(&mut s, "pagamento");
    entrar_bia(&mut s);
    recusa(&mut s, "config_ler", json!({}), "gerente");
    recusa(&mut s, "troca_historico", json!({}), "gerente");
    ok(&mut s, "codigos_situacao", json!({}));
    ok(&mut s, "conflitos_listar", json!({}));
    let d = json!({"id":a,"usar":false,"versao":comparacao(&mut s,a)["versao"],"confirmado":true});
    recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
    recusa(&mut s, "conflitos_manter_todos", json!({"ids":[p,a]}), "gerente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NOT NULL"), 0);
    let v = comparacao(&mut s, p);
    ok(&mut s, "conflito_resolver", json!({"id":p,"usar":false,"versao":v["versao"]}));
    liberar(&mut s, "conflito_resolver", &d);
    ok(&mut s, "conflito_resolver", d);
    let pessoa = diferenca_assistente(&mut s, "pessoa");
    ok(&mut s, "conflitos_manter_todos", json!({"ids":[pessoa]}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 0);
}

#[test]
fn comcfg_conflitos_ocultam_taxas_e_valores_de_outros() {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    ok(&mut s, "entrar", json!({"id":ana,"senha":SENHA}));
    let conn = &s.banco_para_teste().conn;
    for tabela in ["usuario", "comissao_fechamento"] {
        conn.execute(
            "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
             SELECT tabela,chave,id,?3,'testes','2026-01-01','registro',
                CASE tabela WHEN 'usuario' THEN json_set(dados,'$.comissao',4141)
                 ELSE json_set(dados,'$.valor',4141) END
             FROM alteracao WHERE tabela=?1 AND chave=json_array(?2) ORDER BY seq DESC LIMIT 1",
            rusqlite::params![tabela, bia, format!("antes-{tabela}")],
        )
        .unwrap();
    }
    let dados = ok(&mut s, "conflitos_listar", json!({})).to_string();
    assert!(!dados.contains("4141") && !dados.contains("41,41") && !dados.contains("comissao_fechamento"));
    ok(&mut s, "gerente_liberar", json!({"acao":"historico_comissoes","senha":SENHA}));
    let completo = ok(&mut s, "conflitos_listar", json!({})).to_string();
    assert!(completo.contains("comissao_fechamento") && completo.contains("comissao"));
    ok(&mut s, "gerente_encerrar", json!({"acoes":["historico_comissoes"]}));
    assert_eq!(ok(&mut s, "conflitos_listar", json!({})).to_string(), dados);
}

#[test]
fn comcfg_conflito_da_peca_nao_altera_excecao_sem_senha() {
    let mut s = loja();
    let id = nova(&mut s, "Peça de teste", com_custo("4"));
    let conn = &s.banco_para_teste().conn;
    conn.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo,dados_perdeu)
         SELECT tabela,chave,id,'anterior','testes','2026-01-01','registro',json_set(dados,'$.comissao',575)
           FROM alteracao WHERE tabela='produto' AND chave=json_array(?1) ORDER BY seq DESC LIMIT 1",
        [&id],
    )
    .unwrap();
    let conflito = conn.last_insert_rowid();
    let v = comparacao(&mut s, conflito);
    let d = json!({"id":conflito,"usar":true,"versao":v["versao"],"confirmado":true});
    recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
    assert_eq!(abrir(&mut s, &id)["comissao"], "");
    liberar(&mut s, "conflito_resolver", &d);
    ok(&mut s, "conflito_resolver", d);
    assert_eq!(abrir(&mut s, &id)["comissao"], "5,75");
}

#[test]
fn comcfg_gerente_logado_confirma_excecao_na_ficha() {
    let mut s = loja();
    let id = nova(&mut s, "Peça de teste", com_custo("4"));
    let mut d = abrir(&mut s, &id);
    d["comissao"] = json!("7");
    recusa(&mut s, "produto_salvar", d.clone(), "gerente");
    liberar(&mut s, "produto_salvar", &d);
    ok(&mut s, "produto_salvar", d);
    assert_eq!(abrir(&mut s, &id)["comissao"], "7");
}

#[test]
fn comcfg_vinculo_historico_da_pessoa_em_pagar_e_aviso() {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    let c = &s.banco_para_teste().conn;
    c.execute("INSERT INTO usuario_vinculo VALUES(?1,?2)", [&ana, &bia]).unwrap();
    c.execute("UPDATE conta_pagar SET vencimento='2026-01-05' WHERE id=?1", [&ids[0]]).unwrap();
    let r = ok(&mut s, "pagar_painel", json!({"quais":"todas"}));
    assert!(r.to_string().contains(&ids[0]));
    ok(&mut s, "pagar_ficha", json!({"id":ids[0]}));
    let r = ok(&mut s, "avisos_do_dia", json!({}));
    assert!(r.to_string().contains(&ids[0]));
}

fn gastos_da_mesma_pessoa(origem: &str) -> (Servico, String) {
    let (mut s, banco, ids) = comcfg_gastos(origem);
    let bia = ok(&mut s, "estado", json!({}))["usuario"]["id"].as_str().unwrap().to_string();
    let c = &s.banco_para_teste().conn;
    c.execute(
        "INSERT INTO usuario_vinculo SELECT usuario_id,?1 FROM comissao_fechamento WHERE conta_pagar_id=?2",
        [&bia, &ids[0]],
    )
    .unwrap();
    (s, banco)
}

#[test]
fn comcfg_vinculo_historico_da_pessoa_no_extrato() {
    let (mut s, banco) = gastos_da_mesma_pessoa("banco");
    let r = ok(&mut s, "conta_loja_extrato", json!({"id":banco}));
    assert_eq!(r["linhas"].as_array().unwrap().len(), 2);
}

#[test]
fn comcfg_vinculo_historico_da_pessoa_no_caixa() {
    let (mut s, _) = gastos_da_mesma_pessoa("gaveta");
    let r = ok(&mut s, "caixa_estado", json!({}));
    assert!(r["resumo"].to_string().contains("Comissão de Ana"));
    assert_eq!(r["resumo"]["sangrias"], "12,00");
}

#[test]
fn comcfg_vinculo_historico_da_pessoa_na_auditoria() {
    let (mut s, banco) = gastos_da_mesma_pessoa("banco");
    let c = &s.banco_para_teste().conn;
    let (antigo, id): (String, String) =
        c.query_row("SELECT anterior,principal FROM usuario_vinculo", [], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    crate::auditoria::registrar(
        c,
        &banco,
        Some(&id),
        "comissao.alterar",
        "usuario",
        &antigo,
        &["Mudança anterior".into()],
    )
    .unwrap();
    let r = crate::auditoria::recentes_para(c, 50, Some(&id)).unwrap();
    assert!(json!(r).to_string().contains("Mudança anterior"));
}

#[test]
fn comcfg_vinculo_historico_da_pessoa_na_dre() {
    let (mut s, _) = gastos_da_mesma_pessoa("banco");
    s.banco_para_teste().conn.execute("UPDATE pagamento SET juros=20,desconto=10,data='2026-02-20'", []).unwrap();
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados","senha":SENHA}));
    let r = ok(
        &mut s,
        "dre_detalhe",
        json!({"periodo":"personalizado","de":"01/02/2026","ate":"28/02/2026","linha":"despesas_financeiras"}),
    );
    assert!(r.to_string().contains("Comissão de Ana"));
}

#[test]
fn comcfg_sigilo_juros_e_desconto_na_dre() {
    let (mut s, _, _) = comcfg_gastos("banco");
    s.banco_para_teste().conn.execute("UPDATE pagamento SET juros=20,desconto=10,data='2026-02-20'", []).unwrap();
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados","senha":SENHA}));
    for linha in ["despesas_financeiras", "receitas_financeiras"] {
        let r = ok(
            &mut s,
            "dre_detalhe",
            json!({"periodo":"personalizado","de":"01/02/2026","ate":"28/02/2026","linha":linha}),
        );
        assert!(!r.to_string().contains("Comissão de Ana") && r.to_string().contains("Comissões do dia"), "{r}");
    }
}

#[test]
fn comcfg_sigilo_gaveta_apos_estorno_e_correcao_da_conta() {
    let (mut s, _, ids) = comcfg_gastos("gaveta");
    let c = &s.banco_para_teste().conn;
    let pg: String = c.query_row("SELECT id FROM pagamento WHERE conta_pagar_id=?1", [&ids[0]], |l| l.get(0)).unwrap();
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    let d = json!({"id":pg,"motivo":"Erro de lançamento"});
    liberar(&mut s, "pagamento_estornar", &d);
    ok(&mut s, "pagamento_estornar", d);
    ok(&mut s, "gerente_encerrar", json!({}));
    s.banco_para_teste().conn.execute("UPDATE conta_pagar SET descricao='Corrigida' WHERE id=?1", [&ids[0]]).unwrap();
    let r = ok(&mut s, "caixa_estado", json!({}));
    assert_eq!(r["resumo"]["suprimentos"], "7,00");
    assert!(!r.to_string().contains("Comissão de Ana"), "{r}");
}

#[test]
fn comcfg_sigilo_auditoria_de_terceiros() {
    let (mut s, _, ids) = comcfg_gastos("gaveta");
    let ana: String = s
        .banco_para_teste()
        .conn
        .query_row("SELECT usuario_id FROM comissao_fechamento WHERE conta_pagar_id=?1", [&ids[0]], |l| l.get(0))
        .unwrap();
    crate::auditoria::registrar(
        &s.banco_para_teste().conn,
        "x",
        Some(&ana),
        "comissao.alterar",
        "usuario",
        &ana,
        &["Percentual pessoal de teste".into()],
    )
    .unwrap();
    ok(&mut s, "gerente_liberar", json!({"acao":"simultaneidade","senha":SENHA}));
    crate::auditoria::registrar(
        &s.banco_para_teste().conn,
        "x",
        Some(&ana),
        "pagar.lancar",
        "conta_pagar",
        "avulsa",
        &["Energia de teste".into()],
    )
    .unwrap();
    let r = ok(&mut s, "auditoria_listar", json!({})).to_string();
    assert!(!r.contains("Percentual pessoal de teste") && !r.contains("Comissão de Ana"), "{r}");
    assert!(r.contains("Comissão de Bia") && r.contains("Energia de teste") && !r.contains("Aluguel"));
    ok(&mut s, "gerente_liberar", json!({"acao":"historico_comissoes","senha":SENHA}));
    let r = ok(&mut s, "auditoria_listar", json!({})).to_string();
    assert!(r.contains("Percentual pessoal de teste") && r.contains("Comissão de Ana"));
}

#[test]
fn t121_comissoes_do_caixa_na_impressao_e_na_gaveta() {
    let (mut s, _, _) = comcfg_gastos("gaveta");
    let ana: String =
        s.banco_para_teste().conn.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |r| r.get(0)).unwrap();
    let id = ok(&mut s, "caixa_estado", json!({}))["resumo"]["sessao"]["id"].clone();
    ok(&mut s, "entrar", json!({"id":ana,"senha":SENHA}));
    ok(&mut s, "gerente_salvar", json!({"acoes":{"comissao":true},"senha":SENHA}));
    let impresso =
        |s: &mut Servico| ok(s, "impressao", json!({"tipo":"caixa","id":id}))["html"].as_str().unwrap().to_owned();
    let antes = impresso(&mut s);
    assert!(!antes.contains("Comissão de Ana"), "T121_COMISSAO_NO_IMPRESSO");
    assert!(antes.contains("•••") && antes.contains("18,00"));
    let r = ok(&mut s, "caixa_resumo", json!({"id":id}));
    assert_eq!(r["esperado"], "18,00");
    assert!(r["movimentos"].as_array().unwrap().iter().all(|m| m["comissao"] == true));
    ok(&mut s, "olho_privacidade", json!({"operacao":"abrir","geracao":1,"tela":"caixa","grupos":["comissao"]}));
    ok(&mut s, "gerente_liberar", json!({"acao":"olho","olho":1,"senha":SENHA}));
    ok(&mut s, "olho_privacidade", json!({"operacao":"mostrar","geracao":1,"tela":"caixa","grupos":["comissao"]}));
    assert!(impresso(&mut s).contains("Comissão de Ana"));
    ok(&mut s, "olho_privacidade", json!({"operacao":"fechar","geracao":1}));
    assert!(!impresso(&mut s).contains("Comissão de Ana"));
}

#[test]
fn comcfg_sigilo_impressao_caixa_sem_nomes() {
    let (mut s, _, _) = comcfg_gastos("gaveta");
    s.banco_para_teste().conn.execute("UPDATE caixa_movimento SET criado_em='2026-12-30T15:00:00Z'", []).unwrap();
    let id = ok(&mut s, "caixa_estado", json!({}))["resumo"]["sessao"]["id"].clone();
    let imp = ok(&mut s, "impressao", json!({"tipo":"caixa","id":id}));
    let html = imp["html"].as_str().unwrap();
    assert!(!html.contains("Comissão de Ana") && html.contains("Comissões do dia"));
    assert!(html.contains("<td>30/12/2026</td><td>Sangria</td><td>Comissões do dia</td>"), "{html}");
}

#[test]
fn comcfg_sigilo_fechamento_caixa_e_repeticao() {
    let (mut s, _, _) = comcfg_gastos("gaveta");
    let d = json!({"valor":"18","chaveOperacao":"comissao-fechar-caixa"});
    let primeira = ok(&mut s, "caixa_fechar", d.clone());
    let repetir = ok(&mut s, "caixa_fechar", d);
    for p in [primeira, repetir] {
        assert_eq!(p["sangrias"], "12,00");
        assert_eq!(p["movimentos"].as_array().unwrap().len(), 1);
        assert!(!p.to_string().contains("Comissão de Ana"));
    }
}

#[test]
fn mor05_resumo_direto_no_caixa_na_impressao_e_ao_repetir_o_fechamento() {
    let (mut s, _, _) = comcfg_gastos("gaveta");
    let id = ok(&mut s, "caixa_estado", json!({}))["resumo"]["sessao"]["id"].clone();
    let conferir = |r: &Value, ver: bool| {
        assert_eq!(r["sangrias"], "12,00");
        assert_eq!(r["esperado"], "18,00");
        assert_eq!(r["movimentos"].as_array().unwrap().len(), if ver { 2 } else { 1 });
        assert_eq!(r.to_string().contains("Comissão de Ana"), ver);
        assert_eq!(r.to_string().contains("Comissões do dia"), !ver);
    };
    let consultar = |s: &mut Servico, aberta: bool, ver: bool| {
        let direto = ok(s, "caixa_resumo", json!({"id":id}));
        conferir(&direto, ver);
        let estado = ok(s, "caixa_estado", json!({}));
        let sessao = estado["historico"].as_array().unwrap().iter().find(|h| h["id"] == id).unwrap();
        assert_eq!(sessao, &direto["sessao"]);
        assert_eq!(sessao["fechadoEm"].is_null(), aberta);
        assert!(!sessao.to_string().contains("Comissão de Ana"));
        if aberta {
            conferir(&estado["resumo"], ver);
            assert_eq!(estado["resumo"]["movimentos"], direto["movimentos"]);
        } else {
            assert!(estado["resumo"].is_null());
        }
        let imp = ok(s, "impressao", json!({"tipo":"caixa","id":id}));
        let html = imp["html"].as_str().unwrap();
        assert_eq!(html.contains("Comissão de Ana"), ver);
        assert_eq!(html.contains("Comissões do dia"), !ver);
        assert!(html.contains("18,00"));
    };
    consultar(&mut s, true, false);
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    consultar(&mut s, true, false);
    ok(&mut s, "gerente_liberar", json!({"acao":"caixa_comissoes","senha":SENHA}));
    consultar(&mut s, true, true);
    let d = json!({"valor":"18","chaveOperacao":"mor05-comissao-fechar-caixa"});
    conferir(&ok(&mut s, "caixa_fechar", d.clone()), true);
    consultar(&mut s, false, true);
    ok(&mut s, "gerente_encerrar", json!({"acoes":["caixa_comissoes"]}));
    conferir(&ok(&mut s, "caixa_fechar", d), false);
    consultar(&mut s, false, false);
}

#[test]
fn comcfg_sigilo_caixa_agrupa_e_mantem_o_saldo() {
    let (mut s, _, _) = comcfg_gastos("gaveta");
    let r = ok(&mut s, "caixa_estado", json!({}));
    assert_eq!(r["resumo"]["sangrias"], "12,00");
    let id = r["resumo"]["sessao"]["id"].clone();
    let a = ok(&mut s, "caixa_resumo", json!({"id":id}));
    for p in [&a, &r["resumo"]] {
        let txt = p.to_string();
        assert!(
            !txt.contains("Comissão de Ana")
                && !txt.contains("Comissão de Ana (anterior)")
                && txt.contains("Comissões do dia"),
            "{txt}"
        );
    }
}

fn comcfg_gastos(origem: &str) -> (Servico, String, Vec<String>) {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    let c = &s.banco_para_teste().conn;
    c.execute("UPDATE conta_pagar SET categoria_id='cat-comissoes',competencia='2026-02' ", []).unwrap();
    c.execute("UPDATE conta_pagar SET descricao='Comissão de Ana (anterior)' WHERE id=?1", [&ids[2]]).unwrap();
    c.execute("INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, criado_em, criado_por, dispositivo,conta_pagar_id)
        VALUES ('outra',?1,'2025-12-01','2025-12-31',1,500,500,'2026-01-01T00:00:00Z',?1,'x',?2)",[&ana,&ids[2]]).unwrap();
    let banco: String = c.query_row("SELECT id FROM conta_loja WHERE ativo=1 LIMIT 1", [], |l| l.get(0)).unwrap();
    ok(&mut s, "caixa_abrir", json!({"valor":"30"}));
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    if !origem.is_empty() {
        for i in [0, 2] {
            let o = if origem == "gaveta" { origem } else { &banco };
            ok(&mut s, "pagar_pagar", json!({"contaId":ids[i],"forma":"dinheiro","origem":o}));
        }
    }
    ok(&mut s, "gerente_encerrar", json!({}));
    (s, banco, ids)
}

#[test]
fn comcfg_sigilo_extrato_agrupa_sem_ids() {
    let (mut s, banco, ids) = comcfg_gastos("banco");
    let r = ok(&mut s, "conta_loja_extrato", json!({"id":banco}));
    assert_eq!(r["linhas"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["linhas"][0]["valor"], "12,00");
    assert!(!r.to_string().contains(&ids[0]) && !r.to_string().contains("Ana"));
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    assert_eq!(ok(&mut s, "conta_loja_extrato", json!({"id":banco}))["linhas"].as_array().unwrap().len(), 2);
}

#[test]
fn comcfg_sigilo_fluxo_realizado_e_previsto() {
    for o in ["", "gaveta"] {
        let (mut s, _, _) = comcfg_gastos(o);
        s.banco_para_teste().conn.execute("UPDATE conta_pagar SET vencimento=date('now','localtime')", []).unwrap();
        let r = ok(&mut s, "fluxo_caixa", json!({}));
        let txt = r.to_string();
        assert!(
            !txt.contains("Comissão de Ana")
                && !txt.contains("Comissão de Ana (anterior)")
                && txt.contains("Comissões do dia"),
            "{txt}"
        );
    }
}

#[test]
fn tel17_detalhe_separa_faixas_com_o_mesmo_nome() {
    let (mut s, _, _) = comcfg_gastos("");
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados","senha":SENHA}));
    let c = &s.banco_para_teste().conn;
    c.execute_batch(
        "UPDATE categoria SET nome='Sem categoria', dre_grupo='fixa' WHERE id='cat-comissoes';
         INSERT INTO conta_pagar (id, descricao, valor, vencimento, competencia, criado_em, criado_por, dispositivo)
         SELECT 'tel17-solta', 'Sem classificação', 123, vencimento, competencia, criado_em, criado_por, dispositivo
           FROM conta_pagar LIMIT 1;",
    )
    .unwrap();
    let mut d = json!({"periodo":"personalizado","de":"01/02/2026","ate":"28/02/2026","categoria":"Sem categoria"});
    let geral = ok(&mut s, "dre_despesas", d.clone());
    assert_eq!(geral["totalFiltrado"], "16,23");
    let faixas = geral["categorias"].as_array().unwrap();
    assert_eq!(faixas.len(), 2);
    for faixa in faixas {
        d["grupo"] = faixa["grupo"].clone();
        let r = ok(&mut s, "dre_despesas", d.clone());
        assert_eq!(r["total"], geral["total"]);
        assert_eq!(r["totalFiltrado"], faixa["valor"]);
        let fixa = faixa["grupo"] == "Despesas fixas";
        assert_eq!(r["quantidade"], if fixa { 2 } else { 1 });
        assert_eq!(r["lancamentos"].to_string().contains("Comissões do dia"), fixa);
    }
}

#[test]
fn tel17_a_categoria_mostra_todos_os_lancamentos() {
    let (mut s, _, _) = comcfg_gastos("");
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados","senha":SENHA}));
    let d = json!({"periodo":"personalizado","de":"01/02/2026","ate":"28/02/2026","categoria":"Comissões"});
    let inicio = ok(&mut s, "dre_despesas", d.clone());
    assert_eq!(inicio["lancamentos"].as_array().unwrap().len(), 2);
    assert_eq!(inicio["totalFiltrado"], "15,00");
    let mut outra = d.clone();
    outra["categoria"] = json!("Sem lançamentos");
    let vazia = ok(&mut s, "dre_despesas", outra);
    assert_eq!(vazia["totalFiltrado"], "0,00");
    assert_eq!(vazia["total"], inicio["total"]);
    let c = &s.banco_para_teste().conn;
    c.execute_batch(
        "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i < 498)
         INSERT INTO conta_pagar (id, categoria_id, descricao, valor, vencimento, competencia, criado_em, criado_por, dispositivo)
         SELECT 'tel17-'||i, categoria_id, 'Lançamento de teste', 100, vencimento, competencia, criado_em, criado_por, dispositivo
           FROM n JOIN (SELECT * FROM conta_pagar LIMIT 1);"
    ).unwrap();
    let cheio = ok(&mut s, "dre_despesas", d.clone());
    assert_eq!(cheio["lancamentos"].as_array().unwrap().len(), 500);
    assert_eq!(cheio["quantidade"], 500);
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados_comissoes","senha":SENHA}));
    let individual = ok(&mut s, "dre_despesas", d);
    // Sem teto: a 501ª também vem.
    assert_eq!(individual["lancamentos"].as_array().unwrap().len(), 501);
    assert_eq!(individual["quantidade"], 501);
    assert_eq!(individual["total"], cheio["total"]);
    assert_eq!(individual["totalFiltrado"], "513,00");
    assert_eq!(individual["totalFiltrado"], cheio["totalFiltrado"]);
}

#[test]
fn comcfg_sigilo_dre_detalhe_e_despesas() {
    let (mut s, _, ids) = comcfg_gastos("");
    ok(&mut s, "gerente_liberar", json!({"acao":"resultados","senha":SENHA}));
    let d = json!({"periodo":"personalizado","de":"01/02/2026","ate":"28/02/2026","linha":"variaveis","categoria":"Comissões"});
    let a = ok(&mut s, "dre_detalhe", d.clone());
    let b = ok(&mut s, "dre_despesas", d);
    for r in [a, b] {
        let txt = r.to_string();
        assert!(
            !txt.contains("Comissão de Ana")
                && !txt.contains(&ids[2])
                && txt.contains("Comissões do dia")
                && txt.contains("Comissão de Bia"),
            "{txt}"
        );
    }
}

#[test]
fn comcfg_pagar_contas_e_totais_separam_comissoes() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    for todos in [false, true, false] {
        if todos {
            ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
        }
        for quais in ["abertas", "todas", "pagas"] {
            let lista = ok(&mut s, "pagar_painel", json!({"quais":quais,"todos":true}));
            assert_eq!(lista["total"], "15,00", "o total financeiro é real, mesmo sem acesso ao detalhe");
            if quais != "pagas" {
                assert_eq!(lista.to_string().contains(&ids[0]), todos);
                assert!(lista.to_string().contains(&ids[1]) && lista.to_string().contains(&ids[2]));
            }
        }
        let busca = ok(&mut s, "pagar_painel", json!({"texto":"Ana","quais":"todas"}));
        assert_eq!(busca["parcelas"].as_array().unwrap().len(), usize::from(todos));
        assert_eq!(chamar(&mut s, "pagar_ficha", json!({"id":ids[0]}))["ok"], todos);
        ok(&mut s, "pagar_ficha", json!({"id":ids[1]}));
        ok(&mut s, "gerente_encerrar", json!({"acoes":["financeiro_comissoes"]}));
    }
}

fn comcfg_contas(s: &mut Servico, ana: &str, bia: &str) -> Vec<String> {
    let c = &s.banco_para_teste().conn;
    let mut ids = Vec::new();
    for (id, descricao, valor) in [(ana, "Comissão de Ana", "7"), (bia, "Comissão de Bia", "3"), ("", "Aluguel", "5")]
    {
        let conta = crate::pagar::lancar(
            c,
            "x",
            bia,
            &crate::pagar::LancamentoEntrada {
                descricao: descricao.into(),
                valor: valor.into(),
                parcelas: 1,
                primeiro_vencimento: "15/02/2026".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .remove(0);
        if !id.is_empty() {
            c.execute("UPDATE comissao_fechamento SET conta_pagar_id=?1 WHERE usuario_id=?2", [conta.as_str(), id])
                .unwrap();
        }
        ids.push(conta);
    }
    ids
}

#[test]
fn comcfg_pagar_resumo_sempre_mostra_total_real() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    comcfg_contas(&mut s, &ana, &bia);
    assert_eq!(ok(&mut s, "financeiro_resumo", json!({}))["pagarVencido"], "15,00");
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    assert_eq!(ok(&mut s, "financeiro_resumo", json!({}))["pagarVencido"], "15,00");
}

#[test]
fn comcfg_pagar_aviso_fora_do_financeiro_nao_usa_autorizacao_da_tela() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    s.banco_para_teste().conn.execute("UPDATE conta_pagar SET vencimento='2026-01-05' WHERE id=?1", [&ids[0]]).unwrap();
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    let r = ok(&mut s, "avisos_do_dia", json!({}));
    let a = r.as_array().unwrap().iter().find(|a| a["id"] == "pagar").unwrap().to_string();
    assert!(!a.contains(&ids[0]) && a.contains("15,00"), "{a}");
}

#[test]
fn comcfg_pagar_alteracao_repetida_respeita_fim_da_consulta() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    let d = json!({"id":ids[0],"descricao":"Comissão de Ana","valor":"7","vencimento":"16/02/2026",
        "chaveOperacao":"adiar-comissao-teste"});
    ok(&mut s, "pagar_alterar", d.clone());
    ok(&mut s, "gerente_encerrar", json!({}));
    recusa(&mut s, "pagar_alterar", d, "gerente");
}

#[test]
fn comcfg_pagar_alterar_valor_exige_senha_separada() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    for (i, conta) in ids.iter().enumerate() {
        let d = json!({"id":conta,"descricao":"Teste de valor","valor":"8","vencimento":"15/02/2026",
            "chaveOperacao":format!("valor-diferente-{i}")});
        if i < 2 {
            recusa(&mut s, "pagar_alterar", d.clone(), "gerente");
            liberar(&mut s, "pagar_alterar", &d);
        }
        ok(&mut s, "pagar_alterar", d);
    }
}

#[test]
fn comcfg_pagar_repeticao_com_autorizacao_encerrada() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    ok(&mut s, "caixa_abrir", json!({"valor":"20"}));
    let d = json!({"contaId":ids[0],"forma":"dinheiro","origem":"gaveta","chaveOperacao":"comissao-ana-ja-paga"});
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    ok(&mut s, "pagar_pagar", d.clone());
    ok(&mut s, "gerente_encerrar", json!({}));
    recusa(&mut s, "pagar_pagar", d, "gerente");
}

#[test]
fn comcfg_pagar_ficha_direta() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    recusa(&mut s, "pagar_ficha", json!({"id":ids[0]}), "gerente");
}

#[test]
fn comcfg_pagar_desfazer_direto() {
    let (mut s, ana, _) = comcfg_loja(false, false, true);
    recusa(&mut s, "comissao_reabrir", json!({"id":ana}), "gerente");
}

#[test]
fn comcfg_pagar_direto_e_repeticao() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    ok(&mut s, "caixa_abrir", json!({"valor":"20"}));
    let d = json!({"contaId":ids[0],"forma":"dinheiro","origem":"gaveta","chaveOperacao":"comissao-ana-pagar-repetir"});
    recusa(&mut s, "pagar_pagar", d.clone(), "gerente");
    recusa(&mut s, "pagar_cancelar", json!({"id":ids[0],"motivo":"Teste da proteção"}), "gerente");
    recusa(&mut s, "pagar_alterar", json!({"id":ids[0]}), "gerente");
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    let r = ok(&mut s, "pagar_pagar", d.clone());
    assert!(r.to_string().contains("Comissão de Ana"));
    ok(&mut s, "gerente_encerrar", json!({"acoes":["financeiro_comissoes"]}));
    recusa(&mut s, "pagar_pagar", d, "gerente");
    let r = ok(&mut s, "pagar_painel", json!({"quais":"pagas"}));
    assert!(r["parcelas"].as_array().unwrap().is_empty());
}

#[test]
fn comcfg_financeiro_fecha_e_desfaz_so_o_que_pode_ver() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    recusa(&mut s, "comissao_fechar", json!({"usuarioId":ana,"de":"01/02/2026","ate":"28/02/2026"}), "gerente");
    recusa(&mut s, "comissao_reabrir", json!({"id":ana}), "gerente");
    ok(&mut s, "comissao_reabrir", json!({"id":bia}));
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    ok(&mut s, "comissao_reabrir", json!({"id":ana}));
}

#[test]
fn tel01_mudanca_da_comissao_no_mesmo_periodo_exige_reconferencia() {
    let (mut s, _, bia) = comcfg_loja(true, true, true);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let vender = |s: &mut Servico| {
        ok(
            s,
            "venda_concluir",
            json!({"tabela":1,"itens":[{"descricao":"Item de teste","preco":"100","quantidade":"1"}],
            "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
        );
        s.banco_para_teste().conn.execute("UPDATE venda SET criado_em='2026-02-07T12:00:00Z'", []).unwrap();
    };
    let mut d = json!({"usuarioId":bia,"de":"01/02/2026","ate":"28/02/2026"});
    let conferir = |s: &mut Servico, d: &mut Value| {
        let r = ok(s, "comissoes", d.clone());
        let v = &r["vendedores"][0];
        assert_eq!(v["usuarioId"], bia);
        d["conferido"] = json!({"vendas":v["vendas"],"vendido":v["vendido"],
            "comissao":v["comissao"],"saldoAnterior":v["saldoAnterior"]});
    };
    vender(&mut s);
    conferir(&mut s, &mut d);
    assert_eq!(d["conferido"]["comissao"], "2,50");
    liberar(&mut s, "comissao_fechar", &d);
    vender(&mut s);
    recusa(&mut s, "comissao_fechar", d.clone(), "conferido");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM comissao_fechamento WHERE de='2026-02-01'"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM conta_pagar"), 0);
    conferir(&mut s, &mut d);
    assert_eq!(d["conferido"]["comissao"], "5,00");
    liberar(&mut s, "comissao_fechar", &d);
    ok(&mut s, "comissao_fechar", d);
    assert_eq!(contar(&mut s, "SELECT SUM(valor) FROM conta_pagar"), 500);
}

#[test]
fn comcfg_fechamento_repetido_nao_guarda_a_equipe() {
    let (mut s, _, bia) = comcfg_loja(true, true, true);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1,
        "itens":[{"descricao":"Item de teste","preco":"100","quantidade":"1"}],
        "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
    );
    s.banco_para_teste().conn.execute("UPDATE venda SET criado_em='2026-02-07T12:00:00Z'", []).unwrap();
    let d = json!({"usuarioId":bia,"de":"01/02/2026","ate":"28/02/2026","chaveOperacao":"repetir-fechamento-comissao"});
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    liberar(&mut s, "comissao_fechar", &d);
    let r = ok(&mut s, "comissao_fechar", d.clone());
    assert_eq!(r["vendedores"].as_array().unwrap().len(), 2);
    ok(&mut s, "gerente_encerrar", json!({}));
    assert_eq!(ok(&mut s, "comissao_fechar", d), json!({"fechado":true}));
}

#[test]
fn comcfg_acerto_indica_a_data_do_cancelamento() {
    let (mut s, _, bia) = comcfg_loja(true, true, false);
    let c = &s.banco_para_teste().conn;
    c.execute("INSERT INTO venda (id,tipo,numero,dispositivo,caixa_nome,situacao,vendedor_id,subtotal,total,criado_em,cancelado_em)
        VALUES ('v','venda',4,'x','Caixa','cancelada',?1,10000,10000,'2026-01-07T12:00:00Z','2026-02-12T12:00:00Z')",[bia]).unwrap();
    c.execute(
        "INSERT INTO venda_item (id,venda_id,ordem,descricao,quantidade,preco,total,comissao)
        VALUES ('i','v',1,'Item',1000,10000,10000,250)",
        [],
    )
    .unwrap();
    let r = ok(&mut s, "config_comissao_ler", json!({"de":"01/02/2026","ate":"28/02/2026"}));
    assert_eq!(r["comissao"], "-2,50");
    assert_eq!(r["itens"][0]["data"], "12/02/2026");
    assert_eq!(r["itens"][0]["dataVenda"], "07/01/2026");
}

#[test]
fn comcfg_pagina_do_extrato_mantem_total_e_limita_detalhes() {
    let (mut s, _, bia) = comcfg_loja(true, true, false);
    let c = &s.banco_para_teste().conn;
    c.execute(
        "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<2000)
        INSERT INTO venda(id,tipo,numero,dispositivo,caixa_nome,situacao,vendedor_id,subtotal,total,criado_em)
        SELECT 'v'||x,'venda',x,'x','Caixa','concluida',?1,10000,10000,'2026-03-01T12:00:00Z' FROM n",
        [bia],
    )
    .unwrap();
    c.execute(
        "INSERT INTO venda_item (id,venda_id,ordem,descricao,quantidade,preco,total,comissao)
        SELECT 'i'||id,id,1,'Teste '||id,1000,10000,10000,250 FROM venda",
        [],
    )
    .unwrap();
    let mut primeira = Value::Null;
    for pagina in [0, 1, 249] {
        let inicio = Instant::now();
        let r = ok(&mut s, "config_comissao_ler", json!({"de":"01/03/2026","ate":"31/03/2026","pagina":pagina}));
        eprintln!("Consulta com 2000 itens em {:?}, {} bytes", inicio.elapsed(), r.to_string().len());
        assert_eq!(r["vendas"], 2000);
        assert_eq!(r["itens"].as_array().unwrap().len(), 8);
        assert_eq!(r["totalItens"], 2000);
        assert_eq!(r["comissao"], crate::numeros::escrever_dinheiro(500000));
        if pagina == 0 {
            primeira = r["itens"].clone();
        } else {
            assert_ne!(r["itens"], primeira);
        }
    }
    let todos = ok(&mut s, "config_comissao_ler", json!({"de":"01/03/2026","ate":"31/03/2026","listaContinua":true}));
    assert_eq!(todos["itens"].as_array().unwrap().len(), 2000);
    assert_eq!(&todos["itens"].as_array().unwrap()[..8], primeira.as_array().unwrap().as_slice());
    assert_eq!(todos["comissao"], crate::numeros::escrever_dinheiro(500000));
}

#[test]
fn comcfg_apuracao_individual_confere_com_o_financeiro() {
    let (mut s, ana, bia) = comcfg_loja(true, true, false);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1,
        "itens":[{"descricao":"Item de teste","preco":"100","quantidade":"1"}],
        "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
    );
    let r = ok(&mut s, "config_comissao_ler", json!({}));
    assert_eq!(r["usuarioId"], bia);
    assert_eq!(r["comissao"], "2,50");
    assert_eq!(r["vendas"], 1);
    assert_eq!(r["vendido"], "100,00");
    assert_eq!(r["itens"][0]["descricao"], "Item de teste");
    assert_eq!(r["itens"][0]["comissao"], "2,50");
    assert_eq!(r["itens"][0]["percentual"], "2,5");
    assert_eq!(r["fechamentos"].as_array().unwrap().len(), 1);
    assert!(r["percentual"].as_str().unwrap().starts_with("2,5"));
    assert!(!r.to_string().contains(&ana));
    assert!(r.get("contaPagarId").is_none() && r.get("vendedores").is_none());
    recusa(&mut s, "config_comissao_ler", json!({"de":"32/01/2026"}), "de");
    recusa(&mut s, "comissoes", json!({}), "gerente");
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    let outra = ok(&mut s, "config_comissao_ler", json!({"usuarioId":ana}));
    assert_eq!(outra["comissao"], "0,00");
    assert!(!outra.to_string().contains(&bia));
    recusa(&mut s, "comissao_reabrir", json!({"id":ana}), "gerente");
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","senha":SENHA}));
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro_comissoes","senha":SENHA}));
    let f = ok(&mut s, "comissoes", json!({}));
    for campo in ["de", "ate"] {
        assert_eq!(r[campo], f[campo]);
    }
    for valor in [r, outra] {
        let v = f["vendedores"].as_array().unwrap().iter().find(|v| v["usuarioId"] == valor["usuarioId"]).unwrap();
        for campo in ["percentual", "comissao"] {
            assert_eq!(v[campo], valor[campo]);
        }
    }
}

#[test]
fn comcfg_gravar_percentual_exige_autorizacao_propria_e_exata() {
    let (mut s, ana, bia) = comcfg_loja(true, true, true);
    let cmd = "config_comissao_salvar";
    let d = json!({"usuarioId":ana, "percentual":"2,5","anterior":"7"});
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    recusa(&mut s, cmd, d.clone(), "gerente");
    liberar(&mut s, cmd, &d);
    let mut outra = d.clone();
    outra["percentual"] = json!("3");
    recusa(&mut s, cmd, outra.clone(), "gerente");
    ok(&mut s, cmd, d);
    recusa(&mut s, cmd, outra, "gerente");
    let r = ok(&mut s, "config_comissao_ler", json!({"usuarioId":ana}));
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["id"], bia);
    assert_eq!(r["percentual"], "2,5");
    let d = json!({"usuarioId":bia, "percentual":"5","anterior":"2,5"});
    recusa(&mut s, cmd, d.clone(), "gerente");
    liberar(&mut s, cmd, &d);
    ok(&mut s, cmd, d);
    assert_eq!(ok(&mut s, "config_comissao_ler", json!({}))["percentual"], "5");
}

#[test]
fn comcfg_bloqueio_da_gravacao_mesmo_com_senha_de_outra_acao() {
    for (geral, aba) in [(false, true), (true, false), (true, true)] {
        let (mut s, ana, bia) = comcfg_loja(geral, aba, true);
        let cmd = "config_comissao_salvar";
        let d = json!({"usuarioId":ana, "percentual":"3","anterior":"7"});
        liberar(&mut s, cmd, &d);
        recusa(&mut s, cmd, d.clone(), "gerente");
        if !geral || !aba {
            ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
            recusa(&mut s, cmd, d, "gerente");
        }
        let u = json!({"id":bia,"nome":"Bia","comissao":"4"});
        liberar(&mut s, "usuario_salvar", &u);
        recusa(&mut s, "usuario_salvar", u, "comissao");
    }
}

#[test]
fn comcfg_ficha_nao_sobrescreve_excecao_recebida_de_outro_caixa() {
    let mut s = loja();
    let id = nova(&mut s, "Item teste", com_custo("5"));
    entrar_bia(&mut s);
    let mut f = abrir(&mut s, &id);
    f["nome"] = json!("Nome corrigido");
    produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            c.execute("UPDATE produto SET comissao=400 WHERE nome='Item teste'", []).unwrap();
        }))
    });
    recusa(&mut s, "produto_salvar", f, "comissao");
    let depois = abrir(&mut s, &id);
    assert_eq!(depois["comissao"], "4");
    assert_eq!(depois["nome"], "Item teste");
}

#[test]
fn comcfg_variacao_conclusao_antes_da_resposta_da_tela() {
    let mut s = loja();
    let id = nova(&mut s, "Luva", com_custo("10"));
    let r = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":"peca","titulo":"Luva M","alvoId":id,"chaveOperacao":"var-cor",
        "estado":{"variacaoEmCurso":{"atual":"P","nova":"M","comissao":""}}}),
    );
    let v = ok(
        &mut s,
        "produto_variacao_criar",
        json!({"id":id,"atual":"P","nova":"M","comissao":"","comissaoOrigem":"",
        "chaveOperacao":"var-cor","trabalhoId":r["id"]}),
    );
    let c = &s.banco_para_teste().conn;
    assert_eq!(
        c.query_row(
            "SELECT COUNT(*) FROM trabalho_conclusao WHERE trabalho_id=?1 AND documento_id=?2
        AND comando='produto_variacao_criar'",
            [r["id"].as_str().unwrap(), v["id"].as_str().unwrap()],
            |l| l.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}

#[test]
fn comcfg_variacao_escolha_confirmada_e_autorizada() {
    for pct in ["0", "4", "7", ""] {
        let mut s = loja();
        let id = nova(&mut s, "Variação", |f| f["custo"] = json!("10"));
        let taxa = json!({"produtoId":id,"anterior":"","percentual":"4"});
        liberar(&mut s, "config_comissao_salvar", &taxa);
        ok(&mut s, "config_comissao_salvar", taxa);
        entrar_bia(&mut s);
        let cmd = "produto_variacao_criar";
        let mut d = json!({"id":id,"atual":"P","nova":"M"});
        recusa(&mut s, cmd, d.clone(), "comissao");
        d["comissao"] = json!(pct);
        d["comissaoOrigem"] = json!("2");
        recusa(&mut s, cmd, d.clone(), "comissaoOrigem");
        d["comissaoOrigem"] = json!("4");
        recusa(&mut s, cmd, d.clone(), "gerente");
        assert_eq!(abrir(&mut s, &id)["variacao"], "");
        liberar(&mut s, cmd, &d);
        let v = ok(&mut s, cmd, d);
        assert_eq!(abrir(&mut s, v["id"].as_str().unwrap())["comissao"], pct);
        assert_eq!(abrir(&mut s, &id)["comissao"], "4");
    }
}

#[test]
fn comcfg_variacao_sem_excecao_exige_senha_para_incluir_taxa() {
    let mut s = loja();
    let id = nova(&mut s, "Variação", |f| f["custo"] = json!("10"));
    let d = json!({"id":id,"atual":"P","nova":"M","comissao":"5","comissaoOrigem":""});
    recusa(&mut s, "produto_variacao_criar", d, "gerente");
}

#[test]
fn comcfg_excecao_peca_e_servico_e_taxa_zero() {
    let cmd = "config_comissao_salvar";
    for tipo in ["produto", "servico"] {
        let mut s = loja();
        let p = nova(&mut s, tipo, |f| {
            f["tipo"] = json!(tipo);
            f["custo"] = json!("5");
        });
        let antes = linhas(&mut s, &p);
        let d = |a: &str, pct: &str| json!({"produtoId":p,"anterior":a,"percentual":pct});
        liberar(&mut s, cmd, &d("", "101"));
        recusa(&mut s, cmd, d("", "101"), "comissao");
        for (a, pct) in [("", "5"), ("5", "0"), ("0", "")] {
            liberar(&mut s, cmd, &d(a, pct));
            ok(&mut s, cmd, d(a, pct));
            assert_eq!(abrir(&mut s, &p)["comissao"], pct);
            assert_eq!(linhas(&mut s, &p), antes);
        }
        liberar(&mut s, cmd, &d("2", "3"));
        recusa(&mut s, cmd, d("2", "3"), "anterior");
        entrar_bia(&mut s);
        recusa(&mut s, cmd, d("", "4"), "gerente");
        if tipo == "produto" {
            liberar(&mut s, cmd, &d("", "4"));
            recusa(&mut s, cmd, d("", "4"), "gerente");
        }
    }
}

#[test]
fn comcfg_usuarios_nao_altera_taxa_nem_com_gerente() {
    let mut s = loja();
    let u = ok(&mut s, "estado", json!({}))["usuario"]["id"].clone();
    recusa(&mut s, "usuario_salvar", json!({"id":u,"nome":"Ana","ativo":true,"comissao":"4"}), "comissao");
    assert!(ok(&mut s, "usuarios_listar", json!({}))[0]["comissao"].is_null());
}

#[test]
fn comcfg_loja_livre_caixa_so_troca_senha_em_usuarios() {
    let (mut s, _, bia) = comcfg_loja(true, true, true);
    let dados = json!({"atual":SENHA,"nova":"nova-senha-caixa","nova2":"nova-senha-caixa"});
    recusa(&mut s, "senha_trocar", dados, "gerente");
    ok(&mut s, "entrar", json!({"id":bia,"senha":SENHA}));
}

#[test]
fn comcfg_usuarios_livre_exige_gerente_para_criar_senha_desativar_e_reativar() {
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({"acoes":{"usuarios":false},"senha":SENHA}));
    entrar_bia(&mut s);
    let id = ok(&mut s, "estado", json!({}))["usuario"]["id"].clone();
    let criar = json!({"nome":"Caio","senha":"45678910","senha2":"45678910","ativo":true});
    ok(&mut s, "gerente_liberar", json!({"acao":"usuarios","senha":SENHA}));
    recusa(&mut s, "usuario_salvar", criar.clone(), "gerente");
    liberar(&mut s, "usuario_salvar", &criar);
    let caio = ok(&mut s, "usuario_salvar", criar)["id"].clone();
    let trocar = json!({"id":id,"nome":"Bia","senha":"45678910","senha2":"45678910","ativo":true});
    let inativar = json!({"id":caio,"nome":"Caio","ativo":false});
    // Quem saiu da loja voltava a entrar com a senha de antes, sem um gerente saber.
    let reativar = json!({"id":caio,"nome":"Caio","ativo":true});
    for d in [trocar, inativar, reativar] {
        recusa(&mut s, "usuario_salvar", d.clone(), "gerente");
        liberar(&mut s, "usuario_salvar", &d);
        ok(&mut s, "usuario_salvar", d);
    }
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["id"], id);
    recusa(&mut s, "senha_trocar", json!({"atual":"45678910","nova":SENHA,"nova2":SENHA}), "gerente");
}

#[test]
fn comcfg_usuarios_livre_nao_abre_percentuais_nem_zera_valores_omitidos() {
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({"acoes":{"usuarios":false},"senha":SENHA}));
    entrar_bia(&mut s);
    let c = &s.banco_para_teste().conn;
    let id = usuarios::criar(c, "disp", "Caio", SENHA, true).unwrap().id;
    usuarios::definir_comissao(c, &id, "9").unwrap();
    let lista = ok(&mut s, "usuarios_listar", json!({}));
    assert!(lista.as_array().unwrap().iter().all(|u| u["comissao"].is_null()));
    let r = ok(&mut s, "usuario_salvar", json!({"id":id,"nome":"Caio Teste","ativo":true}));
    assert!(r["comissao"].is_null());
    let u = usuarios::buscar(&s.banco_para_teste().conn, &id).unwrap();
    assert_eq!(u.nome, "Caio Teste");
    assert!(u.comissao.starts_with('9'));
    recusa(&mut s, "usuario_salvar", json!({"id":id,"nome":"Caio Teste","ativo":true,"comissao":""}), "comissao");
}

#[test]
fn comcfg_backup_automatico_nao_estende_a_autorizacao() {
    let (mut s, _, _) = comcfg_loja(true, true, false);
    ok(&mut s, "gerente_liberar", json!({"acoes":["backup","simultaneidade"],"senha":SENHA}));
    s.envelhecer_liberacoes_para_teste(Duration::from_secs(600));
    ok(&mut s, "backup_ler", json!({"semRenovar":true}));
    s.envelhecer_liberacoes_para_teste(Duration::from_secs(400));
    recusa(&mut s, "backup_ler", json!({}), "gerente");
    ok(&mut s, "config_ler", json!({}));
}

#[test]
fn comcfg_atualizacao_automatica_preserva_prazo_do_financeiro() {
    let (mut s, ana, bia) = comcfg_loja(true, true, false);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    for (comando, mut dados) in [
        ("financeiro_resumo", json!({})),
        ("conta_loja_extrato", json!({"id":"caixa-geral"})),
        ("fluxo_caixa", json!({})),
        ("comissoes", json!({})),
        ("pagar_painel", json!({})),
        ("pagar_ficha", json!({"id":ids[1]})),
        ("pagar_formas", json!({})),
    ] {
        ok(&mut s, "gerente_liberar", json!({"acoes":["financeiro","financeiro_comissoes"],"senha":SENHA}));
        s.envelhecer_liberacoes_para_teste(Duration::from_secs(600));
        ok(&mut s, comando, dados.clone());
        s.envelhecer_liberacoes_para_teste(Duration::from_secs(400));
        let ver = json!({"acao":"financeiro_comissoes","consulta":true,"semRenovar":true});
        assert_eq!(ok(&mut s, "permissao", ver)["pode"], false);
        dados["semRenovar"] = json!(true);
        ok(&mut s, comando, dados.clone());
        s.envelhecer_liberacoes_para_teste(Duration::from_secs(550));
        let geral = json!({"acao":"financeiro","consulta":true,"semRenovar":true});
        assert_eq!(ok(&mut s, "permissao", geral)["pode"], false, "{comando}");
        recusa(&mut s, comando, dados, "gerente");
    }
}

#[test]
fn comcfg_conferir_na_tela_nao_estende_a_senha_do_gerente() {
    let (mut s, ana, _) = comcfg_loja(true, true, false);
    ok(&mut s, "gerente_liberar", json!({"acoes":["comissao_outros","usuarios"],"senha":SENHA}));
    ok(&mut s, "config_comissao_ler", json!({"usuarioId":ana}));
    assert!(ok(&mut s, "usuarios_listar", json!({}))[0]["comissao"].is_null());
    s.envelhecer_liberacoes_para_teste(Duration::from_secs(899));
    for acao in ["comissao_outros"] {
        assert_eq!(ok(&mut s, "permissao", json!({"acao":acao,"consulta":true,"semRenovar":true}))["pode"], true);
    }
    s.envelhecer_liberacoes_para_teste(Duration::from_secs(2));
    recusa(&mut s, "config_comissao_ler", json!({"usuarioId":ana}), "gerente");
    assert_eq!(ok(&mut s, "permissao", json!({"acao":"comissao_outros","consulta":true}))["pode"], false);
    ok(&mut s, "config_comissao_ler", json!({}));
}

#[test]
fn comcfg_sair_da_consulta_nao_revoga_gravacao_no_financeiro() {
    let (mut s, _, _) = comcfg_loja(true, true, false);
    let d = json!({"id":"inexistente","motivo":"teste"});
    liberar(&mut s, "movimento_estornar", &d);
    ok(&mut s, "gerente_liberar", json!({"acoes":["comissao_outros","financeiro"],"senha":SENHA}));
    ok(&mut s, "gerente_encerrar", json!({"acoes":["comissao","comissao_outros"],"soConsultas":true}));
    ok(&mut s, "comissoes", json!({}));
    assert_eq!(ok(&mut s, "permissao", json!({"acao":"comissao_outros","consulta":true}))["pode"], false);
    let r = chamar(&mut s, "movimento_estornar", d.clone());
    assert_ne!(r["campo"], "gerente", "{r}");
    ok(&mut s, "gerente_encerrar", json!({"acoes":["financeiro"]}));
    recusa(&mut s, "movimento_estornar", d, "gerente");
}

#[test]
fn comcfg_consulta_outros_sem_trocar_o_caixa() {
    let (mut s, ana, bia) = comcfg_loja(true, true, false);
    let d = json!({"usuarioId":ana});
    ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","senha":SENHA}));
    recusa(&mut s, "config_comissao_ler", d.clone(), "gerente");
    ok(&mut s, "gerente_liberar", json!({"acao":"comissao_outros","senha":SENHA}));
    let r = ok(&mut s, "config_comissao_ler", d.clone());
    assert!(r.to_string().contains(&ana));
    assert!(!r.to_string().contains(&bia));
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["id"], bia);
    ok(&mut s, "gerente_encerrar", json!({"acoes":["comissao","comissao_outros"]}));
    recusa(&mut s, "config_comissao_ler", d, "gerente");
    ok(&mut s, "comissoes", json!({}));
}

/// Uma peça nova, com o que `mudar` fizer na ficha. Devolve o id.
fn nova(s: &mut Servico, nome: &str, mudar: impl FnOnce(&mut Value)) -> String {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!(nome);
    mudar(&mut f);
    ok(s, "produto_salvar", f)["id"].as_str().unwrap().to_string()
}

fn com_custo(custo: &'static str) -> impl FnOnce(&mut Value) {
    move |f| f["custo"] = json!(custo)
}

fn abrir(s: &mut Servico, id: &str) -> Value {
    ok(s, "produto_abrir", json!({ "id": id }))
}

/// (preço, lucro, protegido) de cada linha gravada, na ordem das tabelas.
type Linha = (i64, Option<i64>, Option<i64>, bool);

fn linhas(s: &mut Servico, id: &str) -> Vec<Linha> {
    precos::gravados(&s.banco_para_teste().conn, id)
        .unwrap()
        .iter()
        .map(|l| (l.tabela, l.preco, l.lucro, l.protegido))
        .collect()
}

fn contar(s: &mut Servico, sql: &str) -> i64 {
    s.banco_para_teste().conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

#[test]
fn fin_v5_renomear_confere_o_nome_e_preserva_a_marcacao_da_categoria() {
    let mut s = loja();
    let cmd = "categoria_salvar";
    let id = ok(&mut s, cmd, json!({"nome":"Galpão","tipo":"despesa","ativo":true}));
    let mut pedido = json!({"id":id,"nome":"Loja","tipo":"despesa","nomeVisto":"Galpão"});
    ok(&mut s, cmd, json!({"id":id,"nome":"Locação local","tipo":"despesa","nomeVisto":"Galpão","ativo":false}));
    assert_eq!(chamar(&mut s, cmd, pedido.clone())["campo"], "nomeVisto");
    let sem_leitura = json!({"id":id,"nome":"Outra","tipo":"despesa","ativo":true});
    assert_eq!(chamar(&mut s, cmd, sem_leitura)["campo"], "nomeVisto");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM categoria WHERE nome='Locação local' AND ativo=0"), 1);
    pedido["nomeVisto"] = json!("Locação local");
    ok(&mut s, cmd, pedido.clone());
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM categoria WHERE nome='Loja' AND ativo=0"), 1);
    pedido["nomeVisto"] = json!("Loja");
    pedido["ativo"] = json!(true);
    ok(&mut s, cmd, pedido.clone());
    pedido.as_object_mut().unwrap().remove("ativo");
    pedido["nome"] = json!("Loja central");
    ok(&mut s, cmd, pedido);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM categoria WHERE nome='Loja central' AND ativo=1"), 1);
}

/// As configurações com o lucro sugerido trocado: `[(tabela, "lucroPadrao" ou "lucroServico", valor)]`.
fn com_lucros(s: &mut Servico, mudar: &[(usize, &str, &str)]) -> Value {
    let mut c = ok(s, "config_ler", json!({}));
    for (tabela, campo, valor) in mudar {
        c["tabelas"][tabela - 1][*campo] = json!(valor);
    }
    c
}

/// Muda os lucros como a tela faz: a prévia, a senha do gerente e a gravação.
fn mudar_lucros(s: &mut Servico, mudar: &[(usize, &str, &str)]) -> Value {
    let mut c = com_lucros(s, mudar);
    let previa = ok(s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    c["previaPrecos"] = previa["previa"].clone();
    liberar(s, "config_salvar", &c);
    ok(s, "config_salvar", c);
    previa
}

fn historia(s: &mut Servico, id: &str) -> String {
    abrir(s, id)["historico"].to_string()
}

/// A regra do proprietário: mudar o lucro sugerido muda as peças antigas (também as inativas) e as novas. Só não muda
/// a de preço mudado à mão. A de preço na hora da venda, a sem custo, a apagada e a outra tabela ficam como estão.
#[test]
fn a_tabela_muda_as_antigas_e_as_novas_menos_as_mudadas_a_mao() {
    let mut s = loja();
    let segue = nova(&mut s, "Filtro", com_custo("10"));
    let inativa = nova(&mut s, "Correia", com_custo("20"));
    let mut f = abrir(&mut s, &inativa);
    f["ativo"] = json!(false);
    ok(&mut s, "produto_salvar", f);
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
    });
    let aberta = nova(&mut s, "Serviço de rua", |f| {
        f["custo"] = json!("10");
        f["precoAberto"] = json!(true);
    });
    let sem_custo = nova(&mut s, "Óleo", |f| f["precos"][0]["preco"] = json!("30"));
    let apagada = nova(&mut s, "Vela", com_custo("10"));
    s.banco_para_teste()
        .conn
        .execute("INSERT INTO produto_apagado (produto_id, em, por) VALUES (?1, '', NULL)", [&apagada])
        .unwrap();
    assert_eq!(linhas(&mut s, &segue), [(1, Some(2000), Some(10_000), false)], "a peça nova acompanha a tabela");
    assert_eq!(abrir(&mut s, &segue)["acompanha"], true);
    assert_eq!(abrir(&mut s, &a_mao)["acompanha"], false);
    let protegidas_antes = linhas(&mut s, &a_mao);
    let (aberta_antes, sem_custo_antes, apagada_antes) =
        (linhas(&mut s, &aberta), linhas(&mut s, &sem_custo), linhas(&mut s, &apagada));

    let p = mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(
        (p["examinadas"].as_i64(), p["pecasComPrecoNovo"].as_i64(), p["precosNovos"].as_i64()),
        (Some(6), Some(2), Some(2)),
        "{p}"
    );
    // O óleo teve o preço escrito à mão: conta como mudado à mão, antes de contar como sem custo.
    assert_eq!(
        (&p["deFora"]["mudadasAMao"], &p["deFora"]["precoAberto"], &p["deFora"]["apagadas"]),
        (&json!(2), &json!(1), &json!(1)),
        "{p}"
    );
    assert_eq!(p["mudancas"][0]["nome"], "Correia", "em ordem de nome: {p}");
    assert_eq!((&p["mudancas"][1]["antes"], &p["mudancas"][1]["depois"]), (&json!("20,00"), &json!("18,00")), "{p}");
    assert_eq!((&p["lucros"][0]["antes"], &p["lucros"][0]["depois"]), (&json!("100"), &json!("80")), "{p}");

    assert_eq!(linhas(&mut s, &segue), [(1, Some(1800), Some(8000), false)]);
    assert_eq!(linhas(&mut s, &inativa), [(1, Some(3600), Some(8000), false)], "a inativa também");
    assert_eq!(linhas(&mut s, &a_mao), protegidas_antes, "a mudada à mão fica como está");
    assert_eq!(protegidas_antes[0], (1, Some(1500), Some(5000), true));
    assert_eq!(linhas(&mut s, &aberta), aberta_antes);
    assert_eq!(linhas(&mut s, &sem_custo), sem_custo_antes);
    assert_eq!(linhas(&mut s, &apagada), apagada_antes);
    let depois = nova(&mut s, "Anel", com_custo("10"));
    assert_eq!(linhas(&mut s, &depois), [(1, Some(1800), Some(8000), false)], "a nova já nasce com a tabela de agora");
    assert!(historia(&mut s, &segue).contains("Preço Revenda: 20,00 → 18,00"), "a história da peça conta");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 1);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.tabela'"), 2, "só as que mudaram");
}

/// Sem a prévia ou com a prévia vencida, nada é gravado, mesmo com a gerente conectada. Nem
/// a regra, nem os preços, nem o resto das configurações.
#[test]
fn mudar_a_tabela_pede_a_previa_e_a_senha_e_nada_muda_sem_elas() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let igual = |s: &mut Servico, o_que: &str| {
        assert_eq!(linhas(s, &p)[0], (1, Some(2000), Some(10_000), false), "{o_que}");
        let c = ok(s, "config_ler", json!({}));
        assert_eq!((&c["tabelas"][0]["lucroPadrao"], &c["telefone"]), (&json!("100"), &json!("")), "{o_que}");
        assert_eq!(contar(s, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'precos.%'"), 0, "{o_que}");
    };
    let mut c = com_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    c["telefone"] = json!("(11) 4002-8922");
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert!(e.contains("1 peça que já está no cadastro"), "{e}");
    igual(&mut s, "sem a prévia");
    // A senha sem a prévia não basta.
    liberar(&mut s, "config_salvar", &c);
    recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");

    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    igual(&mut s, "a prévia só lê");
    c["previaPrecos"] = previa["previa"].clone();
    igual(&mut s, "antes de confirmar a prévia");

    // Outro percentual com a mesma prévia: não é o que foi conferido.
    let mut outro = c.clone();
    outro["tabelas"][0]["lucroPadrao"] = json!("70");
    liberar(&mut s, "config_salvar", &outro);
    recusa(&mut s, "config_salvar", outro, "previaPrecos");
    igual(&mut s, "a prévia de outro percentual");

    // O custo da peça muda entre a prévia e a gravação: a prévia venceu, mesmo com a senha.
    liberar(&mut s, "config_salvar", &c);
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1100 WHERE id = ?1", [&p]).unwrap();
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert!(e.contains("Nada foi gravado"), "{e}");
    igual(&mut s, "a prévia vencida");
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1000 WHERE id = ?1", [&p]).unwrap();
    // De volta ao que foi conferido, a mesma senha vale, uma vez.
    ok(&mut s, "config_salvar", c);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1800), Some(8000), false));
    assert_eq!(ok(&mut s, "config_ler", json!({}))["telefone"], "(11) 4002-8922");
}

/// Mudar o lucro sugerido pede a prévia e a senha também quando nenhum preço gravado muda (a pessoa vê quem ficou de
/// fora). Salvar as configurações sem mudar o lucro continua como sempre: sem prévia e sem senha de novo.
#[test]
fn mudar_o_lucro_pede_a_confirmacao_tambem_quando_nenhum_preco_muda() {
    let mut s = loja();
    let a_mao = nova(&mut s, "Pastilha", |f| f["precos"][0]["preco"] = json!("15"));
    let antes = linhas(&mut s, &a_mao);
    let mut c = ok(&mut s, "config_ler", json!({}));
    c["telefone"] = json!("(11) 4002-8922");
    ok(&mut s, "config_salvar", c);
    let mudar = [(1, "lucroPadrao", "80"), (2, "lucroPadrao", "60")];
    let mut c = com_lucros(&mut s, &mudar);
    let e = recusa(&mut s, "config_salvar", c.clone(), "previaPrecos");
    assert_eq!(e, precos::TEXTO_CONFIRA_ANTES);
    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    assert_eq!(
        (&previa["precisaConfirmar"], &previa["precosNovos"], &previa["deFora"]["mudadasAMao"]),
        (&json!(true), &json!(0), &json!(1)),
        "{previa}"
    );
    c["previaPrecos"] = previa["previa"].clone();
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 0);
    let c = ok(&mut s, "config_salvar", c);
    assert_eq!((&c["tabelas"][0]["lucroPadrao"], &c["tabelas"][1]["lucroPadrao"]), (&json!("80"), &json!("60")));
    assert_eq!(linhas(&mut s, &a_mao), antes);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao = 'precos.regras'"), 1);
}

/// Tirar a sugestão não muda nenhum preço. Dar sugestão a uma tabela que não tinha dá preço nela a quem acompanha.
#[test]
fn tirar_a_sugestao_conserva_os_precos_e_por_uma_nova_cria() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let previa = mudar_lucros(&mut s, &[(1, "lucroPadrao", "")]);
    assert_eq!((&previa["precosNovos"], &previa["alcancadas"]), (&json!(0), &json!(0)), "{previa}");
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false)]);
    mudar_lucros(&mut s, &[(3, "lucroPadrao", "33,33")]);
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false), (3, Some(1333), Some(3333), false)]);
    // O mesmo preço arredondado por outro percentual: o lucro gravado passa a ser o da tabela.
    let previa = mudar_lucros(&mut s, &[(3, "lucroPadrao", "33,31")]);
    assert_eq!((&previa["precosNovos"], &previa["alcancadas"]), (&json!(0), &json!(1)), "{previa}");
    assert_eq!(linhas(&mut s, &p)[1], (3, Some(1333), Some(3331), false));
}

/// Peça e serviço têm cada um o seu lucro sugerido: mudar um não mexe no outro.
#[test]
fn o_lucro_do_servico_so_vale_para_servicos() {
    let mut s = loja();
    let peca = nova(&mut s, "Filtro", com_custo("10"));
    let servico = nova(&mut s, "Alinhamento", |f| {
        f["tipo"] = json!("servico");
        f["custo"] = json!("40");
        f["precos"][0]["lucro"] = json!("");
        f["precos"][0]["preco"] = json!("");
        f["precoAberto"] = json!(true);
    });
    // De preço aberto: fica de fora. Sem isso, o serviço que acompanha recebe o preço da tabela dele.
    let mut f = abrir(&mut s, &servico);
    assert_eq!(f["acompanha"], true);
    let p = ok(
        &mut s,
        "precos_previa",
        json!({ "acao": "mudar", "tabelas": [
        { "numero": 1, "nome": "Revenda", "lucroPadrao": "100", "lucroServico": "50" }] }),
    );
    assert_eq!((&p["examinadas"], &p["deFora"]["precoAberto"], &p["precosNovos"]), (&json!(1), &json!(1), &json!(0)));
    f["precoAberto"] = json!(false);
    s.banco_para_teste().conn.execute("UPDATE produto SET preco_aberto = 0 WHERE id = ?1", [&servico]).unwrap();
    mudar_lucros(&mut s, &[(1, "lucroServico", "50")]);
    assert_eq!(linhas(&mut s, &servico), [(1, Some(6000), Some(5000), false)]);
    assert_eq!(linhas(&mut s, &peca), [(1, Some(2000), Some(10_000), false)], "a peça não muda");
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &servico), [(1, Some(6000), Some(5000), false)], "nem o serviço com o lucro das peças");
    assert_eq!(linhas(&mut s, &peca), [(1, Some(1800), Some(8000), false)]);
    // A tela que não conhece a coluna do serviço não a apaga.
    let mut c = ok(&mut s, "config_ler", json!({}));
    c["tabelas"][0].as_object_mut().unwrap().remove("lucroServico");
    ok(&mut s, "config_salvar", c);
    assert_eq!(ok(&mut s, "config_ler", json!({}))["tabelas"][0]["lucroServico"], "50");
}

/// Digitar um preço numa tabela protege as cinco linhas e só muda a digitada: mudar só a Tabela 2 mantém a Revenda a
/// R$ 15,00 com 50%. Depois disso, as tabelas não mexem em nenhuma.
#[test]
fn mudar_uma_tabela_a_mao_protege_as_cinco_e_so_muda_ela() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "50")]);
    let p = nova(&mut s, "Filtro", com_custo("10"));
    assert_eq!(linhas(&mut s, &p), [(1, Some(1500), Some(5000), false)]);
    let mut f = abrir(&mut s, &p);
    f["precos"][1]["preco"] = json!("13,33");
    f["precos"][1]["digitado"] = json!("preco");
    let f = ok(&mut s, "produto_salvar", f);
    assert_eq!(f["acompanha"], false);
    let esperado = [
        (1, Some(1500), Some(5000), true),
        (2, Some(1333), Some(3330), true),
        (3, None, None, true),
        (4, None, None, true),
        (5, None, None, true),
    ];
    assert_eq!(linhas(&mut s, &p), esperado);
    assert_eq!((&f["precos"][2]["preco"], &f["precos"][2]["lucro"]), (&json!(""), &json!("")), "vazio, nunca zero");
    assert!(historia(&mut s, &p).contains("Acompanhar tabela principal: sim → não"));
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "90"), (2, "lucroPadrao", "10"), (3, "lucroPadrao", "10")]);
    assert_eq!(linhas(&mut s, &p), esperado, "nem as linhas vazias recebem preço");
}

/// Digitar o lucro guarda o percentual escrito (33,33% continua 33,33%, não 33,30%) e calcula o preço uma vez.
#[test]
fn o_lucro_digitado_fica_como_foi_escrito() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,33");
    f["precos"][0]["preco"] = json!("13,33");
    // Uma tela que não diz o que foi digitado (a de hoje): o núcleo vê pela diferença.
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3333), true));
    // Só o percentual muda e o preço arredondado é o mesmo: grava, e a história conta.
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,31");
    f["precos"][0]["digitado"] = json!("lucro");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3331), true));
    assert!(historia(&mut s, &p).contains("Lucro Revenda: 33,33% → 33,31%"));
    // O lucro e o preço da ficha não combinam: nada é gravado, e a pessoa confere.
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("90");
    f["precos"][0]["digitado"] = json!("lucro");
    recusa(&mut s, "produto_salvar", f, "lucro1");
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1333), Some(3331), true));
}

/// Escrever o mesmo valor de novo também protege. Mudar só a proteção pede o gerente; salvar outra coisa da peça, não.
#[test]
fn repetir_o_valor_protege_e_mudar_so_a_protecao_pede_o_gerente() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let q = nova(&mut s, "Correia", com_custo("10"));
    entrar_bia(&mut s);
    let mut f = abrir(&mut s, &p);
    f["local"] = json!("Prateleira 3");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false)], "outra coisa da peça não protege");
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["digitado"] = json!("preco");
    recusa(&mut s, "produto_salvar", f.clone(), "precos");
    let mut g = abrir(&mut s, &q);
    g["acompanha"] = json!(false);
    recusa(&mut s, "produto_salvar", g.clone(), "precos");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE protegido = 1"), 0);
    for (id, dados) in [(&p, f), (&q, g)] {
        liberar(&mut s, "produto_salvar", &dados);
        ok(&mut s, "produto_salvar", dados);
        let l = linhas(&mut s, id);
        assert_eq!(l.len(), 5);
        assert!(l.iter().all(|l| l.3), "as cinco protegidas: {l:?}");
        assert_eq!(l[0], (1, Some(2000), Some(10_000), true), "os valores ficam");
        assert!(l[1..].iter().all(|l| l.1.is_none() && l.2.is_none()), "{l:?}");
        // Já protegida: o caixa salva outra coisa sem senha, e nada muda nos preços.
        let mut f = abrir(&mut s, id);
        f["local"] = json!("Prateleira 4");
        ok(&mut s, "produto_salvar", f);
        assert_eq!(linhas(&mut s, id), l);
    }
}

/// Voltar a acompanhar: só com a prévia e a senha, por comando próprio. As marcas saem, a geração sobe nas cinco
/// linhas e os preços das tabelas com sugestão entram; o resto da ficha não é gravado.
#[test]
fn religar_volta_a_seguir_a_tabela_com_previa_e_senha() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroPadrao", "60")]);
    let p = nova(&mut s, "Filtro", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
        f["precos"][3]["preco"] = json!("12");
    });
    let gravado = linhas(&mut s, &p);
    let mut f = abrir(&mut s, &p);
    f["acompanha"] = json!(true);
    let e = recusa(&mut s, "produto_salvar", f, "acompanha");
    assert!(e.contains("confira antes"), "{e}");
    let pedido = json!({ "acao": "acompanhar", "produtoId": p });
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["mudancas"][0]["depois"]), (&json!(1), &json!("20,00")), "{previa}");
    recusa(&mut s, "precos_aplicar", pedido.clone(), "previaPrecos");
    let mut com = pedido.clone();
    com["previa"] = previa["previa"].clone();
    assert_eq!(linhas(&mut s, &p), gravado);
    // A gerente já entrou. A prévia continua obrigatória.
    ok(&mut s, "precos_aplicar", com.clone());
    assert_eq!(
        linhas(&mut s, &p),
        [
            (1, Some(2000), Some(10_000), false),
            (2, Some(1600), Some(6000), false),
            (3, None, None, false),
            (4, Some(1200), Some(2000), false),
            (5, None, None, false),
        ]
    );
    let geracoes = "SELECT COUNT(*) FROM produto_preco WHERE geracao = 1";
    assert_eq!(contar(&mut s, geracoes), 5);
    assert_eq!(abrir(&mut s, &p)["acompanha"], true);
    assert!(historia(&mut s, &p).contains("Acompanhar tabela principal: não → sim"));
    // Já acompanha: o pedido repetido não grava de novo.
    recusa(&mut s, "precos_aplicar", com, "acompanha");
    assert_eq!(contar(&mut s, geracoes), 5);
    // Protegida e religada outra vez: a geração sobe de novo; a edição no meio não mexe nela.
    let mut f = abrir(&mut s, &p);
    f["acompanha"] = json!(false);
    ok(&mut s, "produto_salvar", f);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE geracao = 1 AND protegido = 1"), 5);
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["precisaConfirmar"]), (&json!(0), &json!(true)), "{previa}");
    let mut com = pedido;
    com["previa"] = previa["previa"].clone();
    liberar(&mut s, "precos_aplicar", &com);
    ok(&mut s, "precos_aplicar", com);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE geracao = 2 AND protegido = 0"), 5);
}

/// "Reaplicar a tabela": quem acompanha volta ao lucro da tabela depois de uma compra sem atualizar os preços.
#[test]
fn reaplicar_a_tabela_alinha_quem_acompanha() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["preco"] = json!("15");
    });
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1200", []).unwrap();
    precos::manter_com_custo_novo(&s.banco_para_teste().conn, &p, 1200).unwrap();
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(2000), Some(6667), false), "a compra manteve o preço; a peça acompanha");
    let antes = linhas(&mut s, &a_mao);
    let mut pedido = json!({ "acao": "reaplicar", "tabela": 1, "servico": false });
    let previa = ok(&mut s, "precos_previa", pedido.clone());
    assert_eq!((&previa["precosNovos"], &previa["deFora"]["mudadasAMao"]), (&json!(1), &json!(1)), "{previa}");
    pedido["previa"] = previa["previa"].clone();
    liberar(&mut s, "precos_aplicar", &pedido);
    ok(&mut s, "precos_aplicar", pedido);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(2400), Some(10_000), false));
    assert_eq!(linhas(&mut s, &a_mao), antes);
    let r = chamar(&mut s, "precos_previa", json!({ "acao": "reaplicar", "tabela": 2, "servico": false }));
    assert!(r["erro"].as_str().unwrap().contains("não tem lucro sugerido"), "{r}");
}

/// Os preços mudaram com a ficha aberta: o que mexe em preço é recusado (nada se grava por cima do que a pessoa não
/// viu); o que não mexe é salvo, e os preços de agora ficam.
#[test]
fn a_ficha_aberta_antes_nao_grava_por_cima_dos_precos_de_agora() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let velha = abrir(&mut s, &p);
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    for (o_que, mudar) in [
        ("o preço digitado", json!({ "digitado": "preco", "preco": "25" })),
        ("o mesmo preço de antes, sem dizer o que digitou", json!({})),
    ] {
        let mut f = velha.clone();
        for (k, v) in mudar.as_object().unwrap() {
            f["precos"][0][k] = v.clone();
        }
        let e = recusa(&mut s, "produto_salvar", f, "estadoPrecos");
        assert!(e.contains("mudaram enquanto a ficha estava aberta"), "{o_que}: {e}");
    }
    let mut f = velha.clone();
    f["custo"] = json!("11");
    recusa(&mut s, "produto_salvar", f, "estadoPrecos");
    let mut f = velha;
    f["local"] = json!("Prateleira 9");
    for i in 0..5 {
        f["precos"][i]["digitado"] = json!("");
    }
    let f = ok(&mut s, "produto_salvar", f);
    assert_eq!((&f["local"], &f["precos"][0]["preco"]), (&json!("Prateleira 9"), &json!("18,00")));
    assert_eq!(linhas(&mut s, &p), [(1, Some(1800), Some(8000), false)]);
}

/// Mudar o custo na ficha não é digitar o preço: quem acompanha continua acompanhando, com o preço do lucro; a
/// protegida continua protegida.
#[test]
fn mudar_o_custo_refaz_o_preco_e_nao_protege() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let a_mao = nova(&mut s, "Pastilha", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["lucro"] = json!("50");
        f["precos"][0]["preco"] = json!("15");
    });
    for (id, preco, lucro, protegido) in [(&p, 2400, 10_000, false), (&a_mao, 1800, 5000, true)] {
        let mut f = abrir(&mut s, id);
        f["custo"] = json!("12");
        // Como a tela de hoje manda: o preço refeito, sem dizer que ninguém digitou.
        f["precos"][0]["preco"] = json!(crate::numeros::escrever_dinheiro(preco));
        ok(&mut s, "produto_salvar", f);
        assert_eq!(linhas(&mut s, id)[0], (1, Some(preco), Some(lucro), protegido));
    }
    // Uma linha que a tela diz que ninguém tocou, com um preço que não é o do custo novo: a pessoa confere.
    let mut f = abrir(&mut s, &p);
    f["custo"] = json!("13");
    f["precos"][0]["digitado"] = json!("");
    recusa(&mut s, "produto_salvar", f, "preco1");
}

/// Uma tela que não diz o que foi digitado, num serviço novo: a tabela que só tem o lucro sugerido de serviço veio em
/// branco (a ficha nova vem preenchida com o das peças), então ninguém apagou nada, e o serviço acompanha as tabelas.
/// Apagar na peça o lucro que veio preenchido continua contando como mudado à mão.
#[test]
fn so_apaga_o_lucro_sugerido_quem_o_recebeu_preenchido() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroServico", "40"), (3, "lucroPadrao", "60")]);
    let servico = nova(&mut s, "Troca de óleo", |f| {
        f["tipo"] = json!("servico");
        f["custo"] = json!("10");
    });
    let l = linhas(&mut s, &servico);
    assert!(l.iter().all(|l| !l.3), "nada foi digitado no serviço: {l:?}");
    let peca = nova(&mut s, "Filtro", |f| {
        f["custo"] = json!("10");
        f["precos"][2]["lucro"] = json!("");
    });
    let l = linhas(&mut s, &peca);
    assert!(l.len() == 5 && l.iter().all(|l| l.3), "apagou o da Tabela 3: {l:?}");
}

/// O lucro sugerido dos serviços, escrito numa peça, é um lucro escrito à mão: a tabela das peças não mexe mais nela.
#[test]
fn o_lucro_sugerido_do_servico_escrito_numa_peca_e_a_mao() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(1, "lucroServico", "50")]);
    let com_lucro_50 = |tipo: &'static str| {
        move |f: &mut Value| {
            f["tipo"] = json!(tipo);
            f["custo"] = json!("10");
            f["precos"][0]["lucro"] = json!("50");
            f["precos"][0]["preco"] = json!("15");
        }
    };
    let peca = nova(&mut s, "Filtro", com_lucro_50("produto"));
    let servico = nova(&mut s, "Troca de óleo", com_lucro_50("servico"));
    assert_eq!(linhas(&mut s, &peca)[0], (1, Some(1500), Some(5000), true));
    assert_eq!(linhas(&mut s, &servico)[0], (1, Some(1500), Some(5000), false));
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &peca)[0].1, Some(1500), "o preço escrito à mão fica");
}

/// D-09: quem não vê custos não recebe lucro (gravado ou sugerido), nem na ficha, nem na história, nem na prévia, e a
/// referência da ficha não leva um resumo deles.
#[test]
fn quem_nao_ve_custos_continua_sem_ver_lucros() {
    let mut s = loja();
    // O caixa deste caso consulta as configurações, sem permissão para os resultados.
    ok(&mut s, "gerente_salvar", json!({"acoes":{"configuracoes":false}, "gerentes":{}, "senha":SENHA}));
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let mut f = abrir(&mut s, &p);
    let da_gerente = f["estadoPrecos"].clone();
    assert_eq!(
        (&f["precos"][0]["lucroSugerido"], &f["precos"][0]["lucroSugeridoServico"]),
        (&json!("100"), &json!(""))
    );
    f["precos"][0]["lucro"] = json!("33,33");
    f["precos"][0]["preco"] = json!("13,33");
    ok(&mut s, "produto_salvar", f);
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("33,31");
    ok(&mut s, "produto_salvar", f);
    entrar_bia(&mut s);
    let f = abrir(&mut s, &p);
    for l in f["precos"].as_array().unwrap() {
        assert_eq!(
            (&l["lucro"], &l["lucroSugerido"], &l["lucroSugeridoServico"]),
            (&json!(""), &json!(""), &json!(""))
        );
    }
    assert!(!f["historico"].to_string().contains("Lucro"), "{}", f["historico"]);
    assert_eq!((&f["custo"], &f["acompanha"]), (&json!(""), &json!(false)));
    let referencia = f["estadoPrecos"].as_str().unwrap();
    assert!(!referencia.is_empty() && referencia != da_gerente);
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1234 WHERE id = ?1", [&p]).unwrap();
    assert_eq!(abrir(&mut s, &p)["estadoPrecos"], referencia, "a referência do caixa não depende do custo");
    for l in ok(&mut s, "config_ler", json!({}))["tabelas"].as_array().unwrap() {
        assert_eq!((&l["lucroPadrao"], &l["lucroServico"]), (&json!(""), &json!("")));
    }
    let sugerido = ok(&mut s, "produto_novo", json!({}))["precos"].to_string();
    assert!(!sugerido.contains("100"), "{sugerido}");
    recusa(&mut s, "precos_previa", json!({ "acao": "reaplicar", "tabela": 1 }), "gerente");
    let aplicar = json!({ "acao": "reaplicar", "tabela": 1, "previa": "x" });
    recusa(&mut s, "precos_aplicar", aplicar.clone(), "precos");
    liberar(&mut s, "precos_aplicar", &aplicar);
    recusa(&mut s, "precos_aplicar", aplicar, "gerente");
    // O caixa diz que digitou um lucro que ele não vê: não vale, e nada muda.
    let antes = linhas(&mut s, &p);
    let mut f = abrir(&mut s, &p);
    f["precos"][0]["lucro"] = json!("900");
    f["precos"][0]["digitado"] = json!("lucro");
    f["local"] = json!("Balcão");
    ok(&mut s, "produto_salvar", f);
    assert_eq!(linhas(&mut s, &p), antes);
}

fn cliente_teste(s: &mut Servico) -> Value {
    let mut f = ok(s, "pessoa_nova", json!({"papel":"cliente"}));
    f["nome"] = json!("Cliente teste");
    ok(s, "pessoa_salvar", f)["id"].clone()
}

#[test]
fn din10_limite_exato_aviso_e_senha_ao_ultrapassar() {
    let mut s = loja();
    let mut f = ok(&mut s, "pessoa_nova", json!({"papel":"cliente"}));
    f["nome"] = json!("Cliente teste");
    f["limiteCredito"] = json!("20");
    let cliente = ok(&mut s, "pessoa_salvar", f)["id"].clone();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    entrar_bia(&mut s);
    let pedido = json!({"clienteId":cliente, "tabela":1, "parcelas":1,
        "itens":[{"descricao":"Serviço teste", "preco":"20", "quantidade":"1"}],
        "pagamentos":[{"forma":"crediario", "valor":"20"}]});
    ok(&mut s, "venda_concluir", pedido.clone());
    let previa = ok(&mut s, "venda_calcular", pedido.clone());
    assert!(previa["crediario"]["avisos"].to_string().contains("limite de crédito"));
    assert!(recusa(&mut s, "venda_concluir", pedido.clone(), "gerente").contains("limite de crédito"));
    liberar(&mut s, "venda_concluir", &pedido);
    ok(&mut s, "venda_concluir", pedido.clone());
    recusa(&mut s, "venda_concluir", pedido.clone(), "gerente");
    let apos = ok(&mut s, "venda_calcular", pedido);
    assert!(apos["crediario"]["avisos"].to_string().contains("já deve R$ 40,00"));
}

#[test]
fn din21_mesmo_abate_nao_autoriza_juros_em_outra_parcela() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    crate::receber::salvar_taxas(&s.banco_para_teste().conn, "2", "1", "0").unwrap();
    let mut contas = vec![];
    for n in [30, 20, 10] {
        ok(
            &mut s,
            "receber_lancar",
            json!({"clienteId":cliente,"descricao":format!("Teste {n}"),"valor":"100","parcelas":1}),
        );
        let c = &s.banco_para_teste().conn;
        c.execute(
            "UPDATE conta_receber SET vencimento=date('now','localtime',?1) WHERE descricao=?2",
            rusqlite::params![format!("-{n} days"), format!("Teste {n}")],
        )
        .unwrap();
        contas.push(
            c.query_row("SELECT id FROM conta_receber WHERE descricao=?1", [format!("Teste {n}")], |l| {
                l.get::<_, String>(0)
            })
            .unwrap(),
        );
    }
    let quitar = |s: &mut Servico, n: usize| {
        ok(s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","contas":[contas[n]],"juros":"0"}))
    };
    let r = quitar(&mut s, 2);
    let mut d = json!({"clienteId":cliente,"forma":"dinheiro","valor":"10","juros":"0"});
    let antes = ok(&mut s, "receber_calcular", d.clone());
    d["abatesConferidos"] = antes["abates"].clone();
    d["jurosConferidos"] = json!([contas[0], contas[1]]);
    quitar(&mut s, 1);
    ok(&mut s, "recebimento_estornar", json!({"id":r["id"],"motivo":"Troca"}));
    let depois = ok(&mut s, "receber_calcular", d.clone());
    assert_eq!(antes["abates"], depois["abates"]);
    recusa(&mut s, "receber_baixar", d.clone(), "totalConferido");
    assert_eq!(depois["acertadas"], json!([contas[0], contas[2]]));
    d["jurosConferidos"] = depois["acertadas"].clone();
    ok(&mut s, "receber_baixar", d);
}

#[test]
fn din21_mesmo_total_nao_autoriza_trocar_precos_dos_itens() {
    let (mut s, ordem) = ordem_de_teste();
    let segundo = nova(&mut s, "Outro filtro", |f| {
        f["custo"] = json!("10");
        f["estoqueInicial"] = json!("10");
    });
    entrar_bia(&mut s);
    let mut d = json!({"tabela":1,"itens":[
        {"produtoId":ordem["itens"][0]["produtoId"],"quantidade":"1","preco":"","desconto":"20%"},
        {"produtoId":segundo,"quantidade":"1","preco":"","desconto":"20%"}],
        "pagamentos":[{"forma":"dinheiro","valor":"32"}]});
    let antes = ok(&mut s, "venda_calcular", d.clone());
    assert_eq!(antes["total"], "32,00");
    d["itensConferidos"] = antes["itens"].clone();
    d["descontoConferido"] = antes["desconto"].clone();
    d["totalConferido"] = antes["total"].clone();
    recusa(&mut s, "venda_concluir", d.clone(), "gerente");
    liberar(&mut s, "venda_concluir", &d);
    s.banco_para_teste()
        .conn
        .execute(
            "UPDATE produto_preco SET preco=CASE WHEN produto_id=?1 THEN 1800 ELSE 2200 END WHERE tabela=1",
            [segundo],
        )
        .unwrap();
    let depois = ok(&mut s, "venda_calcular", d.clone());
    assert_eq!(antes["total"], depois["total"]);
    assert_ne!(antes["itens"][0]["total"], depois["itens"][0]["total"]);
    recusa(&mut s, "venda_concluir", d.clone(), "totalConferido");
    assert_eq!(contar(&mut s, "SELECT count(*) FROM venda"), 0);
    d["itensConferidos"] = depois["itens"].clone();
    liberar(&mut s, "venda_concluir", &d);
    ok(&mut s, "venda_concluir", d);
}

#[test]
fn din21_mesmo_abate_nao_autoriza_saldo_diferente() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut ids = vec![];
    for n in ["100", "120"] {
        ok(&mut s, "receber_lancar", json!({"clienteId":cliente,"descricao":n,"valor":n,"parcelas":1}));
        let c = &s.banco_para_teste().conn;
        ids.push(
            c.query_row("SELECT id FROM conta_receber WHERE descricao=?1", [n], |r| r.get::<_, String>(0)).unwrap(),
        );
    }
    s.banco_para_teste().conn.execute("UPDATE conta_receber SET vencimento=date('now','localtime',CASE WHEN id=?1 THEN '+10 days' ELSE '+1 day' END)",[&ids[1]]).unwrap();
    let pagar = |s: &mut Servico, i: usize| {
        ok(s, "receber_baixar", json!({"clienteId":cliente,"contas":[ids[i]],"forma":"dinheiro","valor":"20"}))
    };
    let parcial = pagar(&mut s, 1);
    let mut d = json!({"clienteId":cliente,"forma":"dinheiro","valor":"25"});
    let antes = ok(&mut s, "receber_calcular", d.clone());
    assert_eq!(antes["abates"][0]["resta"], "75,00");
    d["totalConferido"] = antes["total"].clone();
    d["abatesConferidos"] = antes["abates"].clone();
    pagar(&mut s, 0);
    ok(&mut s, "recebimento_estornar", json!({"id":parcial["id"],"motivo":"Teste"}));
    let depois = ok(&mut s, "receber_calcular", d.clone());
    assert_eq!(antes["total"], depois["total"]);
    assert_eq!(depois["abates"][0]["resta"], "55,00");
    recusa(&mut s, "receber_baixar", d.clone(), "totalConferido");
    d["abatesConferidos"] = depois["abates"].clone();
    ok(&mut s, "receber_baixar", d);
}

#[test]
fn din21_preco_alterado_durante_a_senha_nao_vira_troco() {
    let (mut s, ordem) = ordem_de_teste();
    entrar_bia(&mut s);
    let d = json!({"tabela":1,"itens":[{"produtoId":ordem["itens"][0]["produtoId"],"quantidade":"1","preco":""}],
        "pagamentos":[{"forma":"dinheiro","valor":"16"}],"desconto":"20%","totalConferido":"16,00","descontoConferido":"4,00"});
    assert_eq!(ok(&mut s, "venda_calcular", d.clone())["total"], "16,00");
    recusa(&mut s, "venda_concluir", d.clone(), "gerente");
    liberar(&mut s, "venda_concluir", &d);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=1800 WHERE tabela=1", []).unwrap();
    recusa(&mut s, "venda_concluir", d.clone(), "totalConferido");
    assert_eq!(contar(&mut s, "SELECT count(*) FROM venda"), 0);
    recusa(&mut s, "venda_concluir", d, "gerente");
}

#[test]
fn din21_mesmo_saldo_nao_autoriza_outra_parcela() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let receber = json!({"clienteId":cliente,"forma":"dinheiro"});
    let conta = json!({"clienteId":cliente,"descricao":"Primeira","valor":"100","parcelas":1});
    ok(&mut s, "receber_lancar", conta.clone());
    let primeira = ok(&mut s, "receber_baixar", receber.clone());
    ok(&mut s, "receber_lancar", conta);
    let mut d = json!({"clienteId":cliente,"forma":"dinheiro","desconto":"10%","contas":[]});
    let antes = ok(&mut s, "receber_calcular", d.clone());
    d["totalConferido"] = antes["total"].clone();
    d["descontoConferido"] = antes["desconto"].clone();
    d["abatesConferidos"] = antes["abates"].clone();
    ok(&mut s, "receber_baixar", receber);
    ok(&mut s, "recebimento_estornar", json!({"id":primeira["id"],"motivo":"Troca"}));
    let depois = ok(&mut s, "receber_calcular", d.clone());
    assert_eq!(antes["total"], depois["total"]);
    assert_ne!(antes["abates"][0]["contaId"], depois["abates"][0]["contaId"]);
    recusa(&mut s, "receber_baixar", d.clone(), "totalConferido");
    d["abatesConferidos"] = depois["abates"].clone();
    ok(&mut s, "receber_baixar", d);
}

#[test]
fn din21_avisa_limite_na_previa_da_venda_e_da_ordem() {
    let (mut s, mut ordem) = ordem_de_teste();
    entrar_bia(&mut s);
    ordem["tabela"] = json!(1);
    for comando in ["venda_calcular", "os_calcular"] {
        for (linha, geral, exige) in
            [("5%", "", false), ("11%", "", true), ("", "11%", true), ("5%", "6%", true), ("", "", false)]
        {
            ordem["itens"][0]["desconto"] = json!(linha);
            ordem["desconto"] = json!(geral);
            let c = ok(&mut s, comando, ordem.clone());
            assert_eq!(c["exigeGerente"], exige, "{comando} {linha} {geral}");
            assert_eq!(c["itens"][0]["erro"], "");
        }
    }
}

#[test]
fn din21_total_zero_nao_confirma_outro_desconto() {
    let mut s = loja();
    let id =
        ok(&mut s, "pagar_lancar", json!({"descricao":"Teste","valor":"200","categoriaId":"cat-aluguel","parcelas":1}))
            [0]
        .clone();
    let e = json!({"contaId":id, "forma":"pix","origem":"caixa-geral","desconto":"100%","totalConferido":"0,00","descontoConferido":"200,00"});
    ok(&mut s, "pagar_pagar", json!({"contaId":id,"forma":"pix","origem":"caixa-geral","valor":"50"}));
    recusa(&mut s, "pagar_pagar", e, "totalConferido");
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    ok(&mut s, "receber_lancar", json!({"clienteId":cliente,"descricao":"Teste","valor":"200","parcelas":1}));
    let d = json!({"clienteId":cliente,"forma":"dinheiro","desconto":"100%","totalConferido":"0,00","descontoConferido":"200,00"});
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","valor":"50"}));
    recusa(&mut s, "receber_baixar", d, "totalConferido");
}

#[test]
fn din21_pagar_recusa_saldo_diferente_da_previa() {
    let mut s = loja();
    let id =
        ok(&mut s, "pagar_lancar", json!({"descricao":"Teste","valor":"200","categoriaId":"cat-aluguel","parcelas":1}))
            [0]
        .clone();
    let mut e = json!({"contaId":id, "forma":"pix", "origem":"caixa-geral", "desconto":"10%","valor":""});
    let anterior = ok(&mut s, "pagar_calcular", e.clone());
    e["totalConferido"] = anterior["total"].clone();
    ok(&mut s, "pagar_pagar", json!({"contaId":id, "forma":"pix", "origem":"caixa-geral", "valor":"100"}));
    recusa(&mut s, "pagar_pagar", e.clone(), "totalConferido");
    assert_eq!(contar(&mut s, "SELECT SUM(valor) FROM pagamento"), 10000);
    e["totalConferido"] = json!("90,00");
    ok(&mut s, "pagar_pagar", e);
}

#[test]
fn din21_receber_recusa_saldo_diferente_da_previa() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    ok(&mut s, "receber_lancar", json!({"clienteId":cliente,"descricao":"Teste","valor":"200","parcelas":1}));
    let mut d = json!({"clienteId":cliente,"forma":"dinheiro","desconto":"10%"});
    let anterior = ok(&mut s, "receber_calcular", d.clone());
    d["totalConferido"] = anterior["total"].clone();
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","valor":"100"}));
    recusa(&mut s, "receber_baixar", d.clone(), "totalConferido");
    assert_eq!(contar(&mut s, "SELECT SUM(valor-pago) FROM conta_receber_saldo"), 10000);
    d["totalConferido"] = json!("90,00");
    ok(&mut s, "receber_baixar", d);
}

#[test]
fn din21_previa_pagar_aplica_credito_juros_e_confere_acesso() {
    let (mut s, ana, bia) = comcfg_loja(false, false, true);
    let ids = comcfg_contas(&mut s, &ana, &bia);
    recusa(&mut s, "pagar_calcular", json!({"contaId":ids[0],"desconto":"10%"}), "gerente");
    let mut s = loja();
    let contas =
        ok(&mut s, "pagar_lancar", json!({"descricao":"Frete","valor":"200","categoriaId":"cat-aluguel","parcelas":1}));
    let id = &contas[0];
    for (valor, desconto, total, reais) in [
        ("150,04", "12,5%", "140,28", "18,76"),
        ("", "10%", "189,00", "20,00"),
        ("", "R$ 10", "199,00", "10,00"),
        ("", "", "209,00", "0,00"),
        ("", "100%", "9,00", "200,00"),
    ] {
        let r = ok(
            &mut s,
            "pagar_calcular",
            json!({"contaId":id,"valor":valor,"juros":"10","desconto":desconto,"credito":"1"}),
        );
        assert_eq!(r["total"], total);
        assert_eq!(r["desconto"], reais);
    }
    recusa(&mut s, "pagar_calcular", json!({"contaId":id,"desconto":"101%"}), "desconto");
    recusa(&mut s, "pagar_calcular", json!({"contaId":id,"desconto":"100%","credito":"1"}), "credito");
}

#[test]
fn mor10_venda_e_ordem_recusam_unidade_repetida() {
    let mut s = loja();
    for (cmd, campo) in [("os_calcular", "erro"), ("venda_calcular", "erroDesconto")] {
        let mut d = json!({"tabela":1,"itens":[{"descricao":"Teste","preco":"150,04","quantidade":"1","tipo":"servico"}],"desconto":"12,5%"});
        let r = ok(&mut s, cmd, d.clone());
        assert_eq!(r["desconto"], "18,76", "{r}");
        assert_eq!(r[campo], "");
        d["desconto"] = json!("12,5%%");
        assert_ne!(ok(&mut s, cmd, d)[campo], "", "{cmd}");
    }
}

#[test]
fn din21_receber_escolhe_a_base_e_confere_a_senha_na_gravacao() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("10");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça teste", com_custo("100"));
    ok(
        &mut s,
        "venda_concluir",
        json!({"clienteId":cliente,"tabela":1,"parcelas":1,
        "itens":[{"produtoId":p,"quantidade":"1"}],"pagamentos":[{"forma":"crediario","valor":"200"}]}),
    );
    entrar_bia(&mut s);
    let mut d = json!({"clienteId":cliente,"forma":"dinheiro","valor":"90","desconto":"10%"});
    let calcular = |s: &mut Servico, d: &Value| ok(s, "receber_calcular", d.clone());
    assert_eq!(calcular(&mut s, &d)["campo"], "baseDesconto");
    recusa(&mut s, "receber_baixar", d.clone(), "baseDesconto");
    d["baseDesconto"] = json!("saldo");
    let saldo = calcular(&mut s, &d);
    assert_eq!(saldo["desconto"], "20,00");
    assert_eq!(saldo["continuaDevendo"], "90,00");
    assert_eq!(saldo["exigeGerente"], true);
    recusa(&mut s, "receber_baixar", d.clone(), "gerente");
    d["baseDesconto"] = json!("parte");
    let parte = calcular(&mut s, &d);
    assert_eq!(parte["desconto"], "10,00");
    assert_eq!(parte["continuaDevendo"], "100,00");
    assert_eq!(parte["exigeGerente"], false);
    d["juros"] = json!("10");
    d["valor"] = json!("100");
    assert_eq!(calcular(&mut s, &d)["desconto"], "10,00");
    ok(&mut s, "receber_baixar", d);
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 10000);
}

#[test]
fn din21_receber_juros_centavos_e_troca_de_unidade() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "receber_lancar", json!({"clienteId":cliente,"descricao":"Teste","valor":"150,04","parcelas":1}));
    entrar_bia(&mut s);
    for (digitado, equivalente, total) in [
        ("12,5%", "18,76", "141,28"),
        ("R$ 12,50", "12,50", "147,54"),
        ("", "0,00", "160,04"),
        ("10%", "15,00", "145,04"),
        ("100%", "150,04", "10,00"),
    ] {
        let d = json!({"clienteId":cliente,"forma":"dinheiro","juros":"10","desconto":digitado});
        let c = ok(&mut s, "receber_calcular", d);
        assert_eq!(c["desconto"], equivalente, "{digitado}");
        assert_eq!(c["total"], total);
        assert_eq!(c["exigeGerente"], !digitado.is_empty());
    }
    for t in ["101%", "10%%", "R$ 1%", "7%5"] {
        let d = json!({"clienteId":cliente,"forma":"dinheiro","desconto":t});
        assert_eq!(ok(&mut s, "receber_calcular", d)["campo"], "desconto");
    }
}

#[test]
fn din02_limite_somado_proporcional_ao_principal_quitado() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("10");
    f["descontoServico"] = json!("20");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    ok(
        &mut s,
        "venda_concluir",
        json!({"clienteId":cliente, "tabela":1, "parcelas":2,
        "itens":[{"produtoId":p, "quantidade":"1"}, {"descricao":"Serviço teste", "preco":"20", "quantidade":"1"}],
        "pagamentos":[{"forma":"crediario", "valor":"40"}]}),
    );
    entrar_bia(&mut s);
    let mut d = json!({"clienteId":cliente, "forma":"dinheiro", "valor":"16,99", "desconto":"3,01"});
    recusa(&mut s, "receber_baixar", d.clone(), "gerente");
    d["valor"] = json!("17");
    d["desconto"] = json!("3");
    ok(&mut s, "receber_baixar", d);
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 2000);
}

#[test]
fn din01_cheque_inteiro_exige_cliente_vencimento_e_divida_da_diferenca() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1,
        "itens":[{"produtoId":p,"quantidade":"2"}],
        "pagamentos":[{"forma":"cheque","valor":"40"}], "cheques":{"numero":"028"}}),
    );
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let mut d = json!({"vendaId":v["id"], "destino":"pix", "motivo":"Teste",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"], "quantidade":"1"}]});
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["diferenca"], "20,00");
    assert_eq!(c["partes"][0]["valor"], "40,00");
    assert_eq!(c["precisaCliente"], true);
    recusa(&mut s, "devolucao_gravar", d.clone(), "chequesDevolvidos");
    d["chequesDevolvidos"] = c["chequesDevolvidos"].clone();
    d["diferenca"] = c["diferenca"].clone();
    recusa(&mut s, "devolucao_gravar", d.clone(), "cliente");
    d["clienteId"] = cliente;
    recusa(&mut s, "devolucao_gravar", d.clone(), "vencimento");
    d["vencimento"] = json!("09/10/2099");
    let r = ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM conta_receber_saldo WHERE valor - pago = 2000 AND vencimento='2099-10-09' AND venda_id IS NOT NULL"), 1);
    assert_eq!(contar(&mut s, "SELECT SUM(pix + dinheiro + vale) FROM devolucao"), 0);
    ok(&mut s, "devolucao_desfazer", json!({"id":r["id"], "motivo":"Teste"}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM conta_receber_saldo WHERE cancelado_em IS NULL"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
}

#[test]
fn din01_gerente_troca_sugestao_do_vencimento_mais_distante() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1, "itens":[{"produtoId":p,"quantidade":"2"}],
        "pagamentos":[{"forma":"cheque","valor":"40"}], "cheques":{"quantidade":2,"numero":"021"}}),
    );
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let mut d = json!({"vendaId":v["id"],"destino":"pix","motivo":"Teste",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"],"quantidade":"1"}]});
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["partes"][0]["nome"], "Cheque nº 022");
    assert_eq!(c["carteira"].as_array().unwrap().len(), 2);
    d["chequesDevolvidos"] = json!(["nao-pertence"]);
    recusa(&mut s, "devolucao_gravar", d.clone(), "chequesDevolvidos");
    d["chequesDevolvidos"] = json!([c["carteira"][1]["id"]]);
    assert_eq!(ok(&mut s, "devolucao_calcular", d.clone())["partes"][0]["nome"], "Cheque nº 021");
    ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira' AND numero='022'"), 1);
}

#[test]
fn din01_rateia_desconto_do_receber_entre_as_vendas_e_as_pecas() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let mut ids = vec![];
    for qtd in [1, 2] {
        let v = ok(
            &mut s,
            "venda_concluir",
            json!({"clienteId":cliente,"tabela":1,
            "itens":[{"produtoId":p,"quantidade":qtd.to_string()}],
            "pagamentos":[{"forma":"crediario","valor":(qtd*20).to_string()}]}),
        );
        ids.push(v["id"].clone());
    }
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","desconto":"6"}));
    for id in ids {
        let v = ok(&mut s, "devolucao_venda", json!({"id":id}));
        let d = json!({"vendaId":id,"destino":"vale","motivo":"Teste",
            "itens":[{"vendaItemId":v["itens"][0]["vendaItemId"],"quantidade":"1"}]});
        let c = ok(&mut s, "devolucao_calcular", d.clone());
        assert_eq!(c["valor"], "18,00");
        ok(&mut s, "devolucao_gravar", d);
    }
    assert_eq!(contar(&mut s, "SELECT SUM(valor) FROM vale"), 3600);
}

#[test]
fn din01_cheque_compartilhado_reabre_a_outra_venda_e_desfaz() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let mut ids = vec![];
    for qtd in [1, 2] {
        let v = ok(
            &mut s,
            "venda_concluir",
            json!({"clienteId":cliente,"tabela":1,
            "itens":[{"produtoId":p,"quantidade":qtd.to_string()}],
            "pagamentos":[{"forma":"crediario","valor":(qtd*20).to_string()}]}),
        );
        ids.push(v["id"].clone());
    }
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"cheque","cheques":{"numero":"029"}}));
    let v = ok(&mut s, "devolucao_venda", json!({"id":ids[0]}));
    let mut d = json!({"vendaId":ids[0],"destino":"vale","motivo":"Teste",
        "itens":[{"vendaItemId":v["itens"][0]["vendaItemId"],"quantidade":"1"}]});
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["diferenca"], "40,00");
    d["diferenca"] = c["diferenca"].clone();
    d["chequesDevolvidos"] = c["chequesDevolvidos"].clone();
    d["vencimento"] = json!("09/10/2099");
    let r = ok(&mut s, "devolucao_gravar", d);
    let saldo = |s: &mut Servico, n: usize| ok(s, "devolucao_venda", json!({"id":ids[n]}))["crediarioAberto"].clone();
    assert_eq!(saldo(&mut s, 1), "40,00");
    assert_eq!(saldo(&mut s, 0), "0,00");
    ok(&mut s, "devolucao_desfazer", json!({"id":r["id"], "motivo":"Teste"}));
    assert_eq!(saldo(&mut s, 1), "0,00");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
}

#[test]
fn din06_ordem_confere_o_mesmo_centavo_da_venda() {
    let (mut s, mut ordem) = ordem_de_teste();
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("0,05");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça de teste", com_custo("5"));
    entrar_bia(&mut s);
    ordem["itens"] = json!([
        {"tipo":"peca","produtoId":p,"preco":"10","quantidade":"1"},
        {"tipo":"peca","produtoId":p,"preco":"10","quantidade":"1"}
    ]);
    ordem["desconto"] = json!("0,01");
    recusa(&mut s, "os_salvar", ordem.clone(), "gerente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM ordem_servico"), 0);
    liberar(&mut s, "os_salvar", &ordem);
    ok(&mut s, "os_salvar", ordem);
}

#[test]
fn din06_senha_no_preco_da_ordem_sem_liberar_outro_pedido() {
    let (mut s, mut ordem) = ordem_de_teste();
    entrar_bia(&mut s);
    ordem["itens"][0]["preco"] = json!("18");
    ok(&mut s, "os_salvar", ordem.clone());
    ordem["itens"][0]["desconto"] = json!("0,01");
    recusa(&mut s, "os_salvar", ordem.clone(), "gerente");
    liberar(&mut s, "os_salvar", &ordem);
    let mut diferente = ordem.clone();
    diferente["desconto"] = json!("2");
    recusa(&mut s, "os_salvar", diferente, "gerente");
    liberar(&mut s, "os_salvar", &ordem);
    let os = ok(&mut s, "os_salvar", ordem.clone());
    ordem["id"] = os["id"].clone();
    ordem["itens"][0]["preco"] = json!("20");
    ordem["itens"][0]["desconto"] = json!("1");
    ordem["desconto"] = json!("1,01");
    recusa(&mut s, "os_salvar", ordem, "gerente");
    assert_eq!(ok(&mut s, "os_abrir", json!({"id":os["id"]}))["calculo"]["total"], "17,99");
}

fn ordem_de_teste() -> (Servico, Value) {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("10");
    f["descontoServico"] = json!("5");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Filtro", |f| {
        f["custo"] = json!("10");
        f["estoqueInicial"] = json!("10");
    });
    (
        s,
        json!({"clienteNome":"Oficina","veiculo":"Carro","defeito":"Teste",
        "itens":[{"tipo":"peca","produtoId":p,"quantidade":"1","preco":"20"}]}),
    )
}

#[test]
fn din06_avulso_sem_desconto_ou_com_senha() {
    let (mut s, mut ordem) = ordem_de_teste();
    entrar_bia(&mut s);
    ordem["itens"][0] = json!({"tipo":"servico","descricao":"Mão de obra","quantidade":"1","preco":"20"});
    ok(&mut s, "os_salvar", ordem.clone());
    ordem["itens"][0]["desconto"] = json!("0,01");
    recusa(&mut s, "os_salvar", ordem.clone(), "gerente");
    ordem["itens"][0]["desconto"] = json!("");
    ordem["desconto"] = json!("0,01");
    recusa(&mut s, "os_salvar", ordem.clone(), "gerente");
    liberar(&mut s, "os_salvar", &ordem);
    let salvo = ok(&mut s, "os_salvar", ordem);
    let mut venda = ok(&mut s, "os_para_venda", json!({"id":salvo["id"]}));
    venda["pagamentos"] = json!([{"forma":"dinheiro","valor":"20"}]);
    ok(&mut s, "venda_concluir", venda);
}

#[test]
fn din06_servico_cadastrado_mantem_identidade_preco_e_limite() {
    let (mut s, mut ordem) = ordem_de_teste();
    let id = nova(&mut s, "Alinhamento", |f| {
        f["tipo"] = json!("servico");
        f["acompanha"] = json!(false);
        f["descontoMaximo"] = json!("5");
        f["precos"][0]["preco"] = json!("40");
    });
    entrar_bia(&mut s);
    ordem["itens"][0] = json!({"tipo":"servico","produtoId":id,"quantidade":"1"});
    let calc = ok(&mut s, "os_calcular", ordem.clone());
    assert_eq!(calc["itens"][0]["produtoId"], id);
    assert_eq!(calc["itens"][0]["descricao"], "Alinhamento");
    assert_eq!(calc["servicos"], "40,00");
    assert_eq!(calc["itens"][0]["falta"], false);
    ordem["desconto"] = json!("2,01");
    recusa(&mut s, "os_salvar", ordem.clone(), "gerente");
    ordem["desconto"] = json!("2");
    let os = ok(&mut s, "os_salvar", ordem);
    let entregar = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    assert_eq!(entregar["itens"][0]["produtoId"], id);
    assert_eq!(entregar["itens"][0]["preco"], "40,00");
}

#[test]
fn din06_ordem_honra_o_combinado_so_para_o_cliente_e_quantidade_da_ordem() {
    let (mut s, ordem) = ordem_de_teste();
    let os = ok(&mut s, "os_salvar", ordem.clone());
    s.banco_para_teste()
        .conn
        .execute(
            "UPDATE produto_preco SET preco=3000 WHERE produto_id=?1 AND tabela=1",
            [ordem["itens"][0]["produtoId"].as_str().unwrap()],
        )
        .unwrap();
    entrar_bia(&mut s);
    let mut entregar = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    entregar["tabela"] = json!(1);
    entregar["pagamentos"] = json!([{"forma":"dinheiro","valor":"60"}]);
    for (campo, valor) in [("clienteNome", "Outra"), ("quantidade", "2"), ("preco", "19,99")] {
        let mut v = entregar.clone();
        if campo == "clienteNome" {
            v[campo] = json!(valor);
        } else {
            v["itens"][0][campo] = json!(valor);
        }
        recusa(&mut s, "venda_concluir", v, "gerente");
    }
    let v = ok(&mut s, "venda_concluir", entregar);
    assert_eq!(v["total"], "20,00");
}

#[test]
fn din06_ordem_e_orcamento_juntos_respeitam_o_combinado_na_ordem() {
    let (mut s, ordem) = ordem_de_teste();
    let os = ok(&mut s, "os_salvar", ordem);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    let mut orcamento = json!({"tabela":1,"clienteNome":v["clienteNome"],"itens":v["itens"]});
    orcamento["itens"][0]["preco"] = json!("30");
    let o = ok(&mut s, "orcamento_salvar", orcamento);
    entrar_bia(&mut s);
    v["orcamentoId"] = o["id"].clone();
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"40"}]);
    let mut excesso = v.clone();
    excesso["itens"][0]["quantidade"] = json!("2");
    recusa(&mut s, "venda_concluir", excesso, "gerente");
    assert_eq!(ok(&mut s, "venda_concluir", v)["total"], "20,00");
}

#[test]
fn din06_precos_distintos_da_mesma_peca_sem_reutilizar_o_menor() {
    let (mut s, mut ordem) = ordem_de_teste();
    let mut outra = ordem["itens"][0].clone();
    outra["preco"] = json!("18");
    ordem["itens"].as_array_mut().unwrap().push(outra);
    let os = ok(&mut s, "os_salvar", ordem);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    entrar_bia(&mut s);
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"40"}]);
    let mut mais_barata = v.clone();
    for i in mais_barata["itens"].as_array_mut().unwrap() {
        i["preco"] = json!("18");
    }
    recusa(&mut s, "venda_concluir", mais_barata, "gerente");
    v["itens"].as_array_mut().unwrap().reverse();
    assert_eq!(ok(&mut s, "venda_concluir", v)["total"], "38,00");
}

#[test]
fn din08_entregar_so_a_segunda_linha_reserva_a_primeira() {
    let (mut s, mut ordem) = ordem_de_teste();
    let mut outra = ordem["itens"][0].clone();
    outra["preco"] = json!("18");
    ordem["itens"].as_array_mut().unwrap().push(outra);
    let os = ok(&mut s, "os_salvar", ordem);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    entrar_bia(&mut s);
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["itens"].as_array_mut().unwrap().remove(0);
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"18"}]);
    assert_eq!(ok(&mut s, "venda_concluir", v.clone())["total"], "18,00");
    let resto = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    assert_eq!(resto["itens"][0]["preco"], "20,00");
    recusa(&mut s, "venda_concluir", v.clone(), "saldo");
    v["itens"][0]["linhaOs"] = json!("");
    recusa(&mut s, "venda_concluir", v, "gerente");
}

#[test]
fn din08_linha_com_desconto_diferente_nao_pode_ser_reutilizada() {
    let (mut s, mut ordem) = ordem_de_teste();
    ordem["itens"][0]["desconto"] = json!("1");
    let mut outra = ordem["itens"][0].clone();
    outra["desconto"] = json!("2");
    ordem["itens"].as_array_mut().unwrap().push(outra);
    let os = ok(&mut s, "os_salvar", ordem);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    entrar_bia(&mut s);
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["itens"].as_array_mut().unwrap().remove(0);
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"18"}]);
    assert_eq!(ok(&mut s, "venda_concluir", v.clone())["total"], "18,00");
    let resto = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    assert_eq!(resto["itens"][0]["desconto"], "1,00");
    recusa(&mut s, "venda_concluir", v.clone(), "saldo");
    v["itens"][0]["linhaOs"] = json!("");
    recusa(&mut s, "venda_concluir", v, "gerente");
}

#[test]
fn din08_linhas_com_desconto_igual_e_quantidades_distintas() {
    let (mut s, mut ordem) = ordem_de_teste();
    ordem["itens"][0]["desconto"] = json!("2");
    let outra = ordem["itens"][0].clone();
    ordem["itens"][0]["quantidade"] = json!("2");
    ordem["itens"].as_array_mut().unwrap().push(outra);
    let os = ok(&mut s, "os_salvar", ordem);
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["itens"].as_array_mut().unwrap().remove(0);
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"20"}]);
    assert_eq!(ok(&mut s, "venda_concluir", v)["total"], "18,00");
    let resto = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    assert_eq!(resto["itens"].as_array().unwrap().len(), 1);
    assert_eq!(resto["itens"][0]["quantidade"], "2");
}

#[test]
fn din08_ficha_anterior_nao_repoe_peca_entregue_em_outro_caixa() {
    let (mut s, mut ordem) = ordem_de_teste();
    ordem["itens"][0]["quantidade"] = json!("3");
    let os = ok(&mut s, "os_salvar", ordem.clone());
    ordem["id"] = os["id"].clone();
    ordem["versaoSaldo"] = json!(os["versaoSaldo"].as_str().unwrap_or(""));
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["itens"][0]["quantidade"] = json!("1");
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"20"}]);
    ok(&mut s, "venda_concluir", v);
    recusa(&mut s, "os_salvar", ordem.clone(), "saldo");
    let atual = ok(&mut s, "os_abrir", json!({"id":os["id"]}));
    assert_eq!(atual["calculo"]["itens"][0]["quantidade"], "2");
    ordem["versaoSaldo"] = atual["versaoSaldo"].clone();
    ordem["itens"][0]["quantidade"] = json!("2");
    ordem["observacoes"] = json!("Teste");
    ok(&mut s, "os_salvar", ordem);
}

#[test]
fn din06_venda_de_outro_cliente_nao_entrega_a_ordem() {
    let (mut s, ordem) = ordem_de_teste();
    let os = ok(&mut s, "os_salvar", ordem);
    let mut v = ok(&mut s, "os_para_venda", json!({"id":os["id"]}));
    v["clienteNome"] = json!("Outra pessoa");
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"20"}]);
    recusa(&mut s, "venda_concluir", v, "cliente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM ordem_servico WHERE situacao='entregue'"), 0);
}

#[test]
fn din06_confere_gerente_dentro_da_gravacao() {
    use crate::despacho::{Acesso, Pedido};
    use crate::erro::Resultado;
    use rusqlite::Connection;
    struct Revogado {
        conferiu: Option<bool>,
    }
    impl Acesso for Revogado {
        fn pode_sem_senha(&mut self, _: &Connection, _: &str) -> Resultado<bool> {
            Ok(false)
        }
        fn pode_ler(&mut self, _: &Connection, _: &str) -> Resultado<bool> {
            Ok(false)
        }
        fn exigir(&mut self, _: &Connection, acao: &str) -> Resultado<()> {
            Err(crate::despacho::erro_confirme_com_a_senha(acao))
        }
        fn exigir_senha(&mut self, conn: &Connection, acao: &str) -> Resultado<()> {
            // A retirada já chegou ao obter a reserva de gravação.
            self.conferiu = Some(!conn.is_autocommit());
            if conn.is_autocommit() {
                Ok(())
            } else {
                self.exigir(conn, acao)
            }
        }
    }
    let (mut s, mut ordem) = ordem_de_teste();
    let cmd = crate::oficina::COMANDOS.iter().find(|c| c.nome == "os_salvar").unwrap();
    ordem["desconto"] = json!("12");
    let conn = &mut s.banco_para_teste().conn;
    let bia = usuarios::criar(conn, "disp", "Bia", SENHA, true).unwrap();
    let mut falhas = Vec::new();
    for (comandos, nome) in [
        (crate::vendas::COMANDOS, "venda_concluir"),
        (crate::vendas::COMANDOS, "orcamento_salvar"),
        (crate::receber::COMANDOS, "receber_baixar"),
        (crate::devolucoes::COMANDOS, "devolucao_gravar"),
        (crate::compras::COMANDOS, "compra_lancar"),
    ] {
        let c = comandos.iter().find(|c| c.nome == nome).unwrap();
        let mut acesso = Revogado { conferiu: None };
        let mut p = Pedido::novo(conn, "disp", &bia.id, false, false, None, &mut acesso);
        let _ = (c.funcao)(&mut p, json!({"id":"teste","vendaId":"teste"}));
        if acesso.conferiu != Some(true) {
            falhas.push((nome, acesso.conferiu));
        }
    }
    for era_gerente in [false, true] {
        let mut acesso = Revogado { conferiu: None };
        let mut p = Pedido::novo(conn, "disp", &bia.id, era_gerente, false, None, &mut acesso);
        if (cmd.funcao)(&mut p, ordem.clone()).is_ok() {
            falhas.push(("os_salvar", Some(era_gerente)));
        }
    }
    assert!(falhas.is_empty(), "{falhas:?}");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM ordem_servico"), 0);
    let ana = ok(&mut s, "estado", json!({}))["usuario"]["id"].as_str().unwrap().to_owned();
    ok(&mut s, "entrar", json!({"id":bia.id,"senha":SENHA}));
    let r = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":"venda","titulo":"Venda","chaveOperacao":"antiga","estado":{"itens":ordem["itens"]}}),
    );
    let conn = &mut s.banco_para_teste().conn;
    conn.execute("UPDATE usuario SET ativo=0 WHERE id=?1", [&bia.id]).unwrap();
    let dados = json!({"trabalhoId":r["id"],"itens":ordem["itens"],"tabela":1,"pagamentos":[{"forma":"dinheiro","valor":"20"}]});
    for nome in ["orcamento_salvar", "venda_concluir"] {
        let c = crate::vendas::COMANDOS.iter().find(|c| c.nome == nome).unwrap();
        let op = crate::operacoes::identificar(nome, "antiga", &ana, &dados);
        let mut acesso = Revogado { conferiu: None };
        let mut p = Pedido::novo(conn, "disp", &ana, true, false, None, &mut acesso).com_operacao(Some(op));
        let r = (c.funcao)(&mut p, dados.clone());
        assert!(
            r.is_err_and(|e| e.to_string().contains("Só o autor")),
            "a sessão antiga ainda consegue concluir {nome}"
        );
    }
}

#[test]
fn din06_preco_zerado_nao_pode_travar_entrega() {
    let (mut s, mut ordem) = ordem_de_teste();
    ordem["itens"][0]["preco"] = json!("0");
    recusa(&mut s, "os_salvar", ordem, "itens.0");
}

#[test]
fn din02_venda_e_orcamento_usam_senha_so_acima_do_limite() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("10");
    f["descontoServico"] = json!("5");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let independente = nova(&mut s, "Outra peça", |f| {
        f["custo"] = json!("10");
        f["acompanha"] = json!(false);
        f["descontoMaximo"] = json!("20");
    });
    let sem_limite = nova(&mut s, "Exceção vazia", |f| {
        f["custo"] = json!("10");
        f["acompanha"] = json!(false);
    });
    let venda = |id: &str, desc: &str| {
        json!({"tabela":1,"itens":[{"produtoId":id,"quantidade":"1","preco":"20","descricao":"Serviço"}],
        "desconto":desc,"pagamentos":[{"forma":"dinheiro","valor":"20"}]})
    };
    ok(&mut s, "venda_concluir", venda(&independente, "5"));
    entrar_bia(&mut s);
    for (id, permitido, excesso) in
        [(&p[..], "2", "2,01"), (&independente[..], "4", "4,01"), ("", "1", "1,01"), (&sem_limite[..], "0", "0,01")]
    {
        ok(&mut s, "venda_concluir", venda(id, permitido));
        let pedido = venda(id, excesso);
        let previa = ok(&mut s, "venda_calcular", pedido.clone());
        assert_eq!(previa["erroDesconto"], "");
        for cmd in ["venda_concluir", "orcamento_salvar"] {
            recusa(&mut s, cmd, pedido.clone(), "gerente");
            liberar(&mut s, cmd, &pedido);
            ok(&mut s, cmd, pedido.clone());
        }
    }
}

#[test]
fn din02_ficha_nova_independente_e_desconto_zero() {
    let mut s = loja();
    entrar_bia(&mut s);
    let mut p = ok(&mut s, "produto_novo", json!({}));
    p["nome"] = json!("Peça avulsa");
    p["acompanha"] = json!(false);
    p["precos"][0]["preco"] = json!("10");
    p["precos"][0]["digitado"] = json!("preco");
    recusa(&mut s, "produto_salvar", p.clone(), "precos");
    liberar(&mut s, "produto_salvar", &p);
    let mut p = ok(&mut s, "produto_salvar", p);
    assert_eq!(p["acompanha"], false);
    p["precos"][0]["preco"] = json!("11");
    p["precos"][0]["digitado"] = json!("preco");
    p["descontoMaximo"] = json!("0");
    recusa(&mut s, "produto_salvar", p.clone(), "precos");
    liberar(&mut s, "produto_salvar", &p);
    assert_eq!(ok(&mut s, "produto_salvar", p)["descontoMaximo"], "0");
}

#[test]
fn din02_abrir_rascunho_preserva_escolha_local_fora_da_ficha() {
    let mut s = loja();
    entrar_bia(&mut s);
    let mut ficha = ok(&mut s, "produto_novo", json!({}));
    ficha["nome"] = json!("Exemplo");
    let antes = ficha["descontoMaximo"].clone();
    let r = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":"peca", "titulo":"Exemplo", "anotar":true, "chaveOperacao":"local",
               "estado":{"ficha":ficha,"descontoLocal":"8"}}),
    );
    let aberto = ok(&mut s, "trabalho_abrir", json!({"id":r["id"]}));
    assert_eq!(aberto["estado"]["descontoLocal"], "8");
    assert_eq!(aberto["estado"]["ficha"]["descontoMaximo"], antes);
    assert_eq!(aberto["estado"]["ficha"]["acompanha"], true);
}

#[test]
fn din02_gerente_confere_sem_repetir_senha_e_ficha_mostra_padrao() {
    let mut s = loja();
    let mut c = com_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    let previa = ok(&mut s, "precos_previa", json!({"acao":"mudar","tabelas":c["tabelas"]}));
    c["previaPrecos"] = previa["previa"].clone();
    c["descontoPeca"] = json!("10");
    c["descontoServico"] = json!("5");
    ok(&mut s, "config_salvar", c);
    let limites = ok(&mut s, "produto_sugestoes", json!({}));
    assert_eq!(limites["descontoPeca"], "10");
    assert_eq!(limites["descontoServico"], "5");
}

#[test]
fn din02_configuracoes_livres_nao_liberam_os_limites_para_o_operador() {
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({"acoes":{"configuracoes":false}, "gerentes":{}, "senha":SENHA}));
    entrar_bia(&mut s);
    let mut f = ok(&mut s, "config_ler", json!({}));
    ok(&mut s, "config_salvar", f.clone());
    f["descontoPeca"] = json!("80");
    recusa(&mut s, "config_salvar", f.clone(), "precos");
    liberar(&mut s, "config_salvar", &f);
    ok(&mut s, "config_salvar", f);
}

#[test]
fn din17_desconto_do_receber_preserva_o_centavo_da_venda() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("5"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"clienteId":cliente, "tabela":1,"desconto":"0,01",
            "itens":[{"produtoId":p,"quantidade":"1"},{"produtoId":p,"quantidade":"1"}],
            "pagamentos":[{"forma":"crediario","valor":"19,99"}]}),
    );
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","desconto":"0,02"}));
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let itens = venda["itens"].as_array().unwrap();
    assert_eq!(itens[0]["valorUnitario"], "9,98");
    assert_eq!(itens[1]["valorUnitario"], "9,99");
    for i in itens {
        let d = json!({"vendaId":v["id"], "destino":"pix", "motivo":"Teste",
            "itens":[{"vendaItemId":i["vendaItemId"],"quantidade":"1"}]});
        ok(&mut s, "devolucao_gravar", d);
    }
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), 1997);
}

#[test]
fn din17_orcamento_repetido_preserva_o_centavo_sem_ampliar_a_cota() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("0,05");
    ok(&mut s, "config_salvar", f);
    let a = nova(&mut s, "Peça A", com_custo("5"));
    let mut d = json!({"tabela":1,"desconto":"0,01",
        "itens":[{"produtoId":a,"quantidade":"1"},{"produtoId":a,"quantidade":"1"}],
        "pagamentos":[{"forma":"pix","valor":"19,99"}]});
    let o = ok(&mut s, "orcamento_salvar", d.clone());
    d["orcamentoId"] = o["id"].clone();
    entrar_bia(&mut s);
    assert_eq!(ok(&mut s, "venda_calcular", d.clone())["exigeGerente"], false);
    let mut maior = d.clone();
    maior["desconto"] = json!("0,02");
    maior["pagamentos"][0]["valor"] = json!("19,98");
    recusa(&mut s, "venda_concluir", maior, "gerente");
    ok(&mut s, "venda_concluir", d);
}

#[test]
fn din17_orcamento_invertido_confere_qual_peca_recebeu_o_centavo() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("0,05");
    ok(&mut s, "config_salvar", f);
    let a = nova(&mut s, "Peça A", com_custo("5"));
    let b = nova(&mut s, "Peça B", com_custo("5"));
    let mut d = json!({"tabela":1,"desconto":"0,01",
        "itens":[{"produtoId":b,"quantidade":"1"},{"produtoId":a,"quantidade":"1"}],
        "pagamentos":[{"forma":"pix","valor":"19,99"}]});
    let o = ok(&mut s, "orcamento_salvar", d.clone());
    d["orcamentoId"] = o["id"].clone();
    entrar_bia(&mut s);
    assert_eq!(ok(&mut s, "venda_calcular", d.clone())["exigeGerente"], false);
    d["itens"].as_array_mut().unwrap().reverse();
    let previa = ok(&mut s, "venda_calcular", d.clone());
    recusa(&mut s, "venda_concluir", d.clone(), "gerente");
    assert_eq!(previa["exigeGerente"], true);
    d["itens"].as_array_mut().unwrap().reverse();
    ok(&mut s, "venda_concluir", d);
}

#[test]
fn din17_centavo_inteiro_confere_o_limite_da_primeira_peca() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("0,05");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça teste", com_custo("5"));
    entrar_bia(&mut s);
    let pedido = json!({"tabela":1,"desconto":"0,01",
        "itens":[{"produtoId":p,"quantidade":"1"},{"produtoId":p,"quantidade":"1"}],
        "pagamentos":[{"forma":"pix","valor":"19,99"}]});
    let previa = ok(&mut s, "venda_calcular", pedido.clone());
    recusa(&mut s, "venda_concluir", pedido.clone(), "gerente");
    assert_eq!(previa["exigeGerente"], true);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda"), 0);
    recusa(&mut s, "orcamento_salvar", pedido.clone(), "gerente");
    liberar(&mut s, "venda_concluir", &pedido);
    ok(&mut s, "venda_concluir", pedido);
}

#[test]
fn din01_nao_duplica_item_nem_arredonda_acima_do_pago() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1, "desconto":"0,01",
        "itens":[{"produtoId":p,"quantidade":"1"},{"produtoId":p,"quantidade":"1"}],
        "pagamentos":[{"forma":"pix","valor":"39,99"}]}),
    );
    let v = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let itens: Vec<Value> = v["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| json!({"vendaItemId":i["vendaItemId"],"quantidade":"1"}))
        .collect();
    let mut d = json!({"vendaId":v["vendaId"],"destino":"vale","motivo":"Teste","itens":itens});
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["valor"], "39,99");
    d["itens"][1] = itens[0].clone();
    recusa(&mut s, "devolucao_gravar", d, "itens.1");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM devolucao"), 0);
}

#[test]
fn din01_recusa_repeticao_da_mesma_linha() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1,
        "itens":[{"produtoId":p,"quantidade":"1"}],
        "pagamentos":[{"forma":"pix","valor":"20"}]}),
    );
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let item = json!({"vendaItemId":venda["itens"][0]["vendaItemId"],"quantidade":"1"});
    let d = json!({"vendaId":v["id"], "destino":"vale", "motivo":"Teste", "itens":[item,item]});
    recusa(&mut s, "devolucao_gravar", d, "itens.1");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM devolucao"), 0);
}

fn venda_para_devolver(s: &mut Servico, cliente: &Value, qtd: i64, pagamentos: Value, devolver: i64) -> Value {
    let p = nova(s, &format!("Peça de teste {qtd}"), com_custo("5"));
    let v = ok(
        s,
        "venda_concluir",
        json!({"clienteId":cliente, "tabela":1,
            "itens":[{"produtoId":p,"quantidade":qtd.to_string()}],
            "pagamentos":pagamentos,"cheques":{"numero":"180"}}),
    );
    let venda = ok(s, "devolucao_venda", json!({"id":v["id"]}));
    json!({"vendaId":v["id"], "destino":"pix", "motivo":"Teste",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"],"quantidade":devolver.to_string()}]})
}

#[test]
fn din01_revisao_pix_ja_cobre_devolucao_sem_mexer_no_cheque_de_duas_vendas() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let d = venda_para_devolver(
        &mut s,
        &cliente,
        20,
        json!([{"forma":"pix","valor":"100"},{"forma":"crediario","valor":"100"}]),
        10,
    );
    venda_para_devolver(&mut s, &cliente, 5, json!([{"forma":"crediario","valor":"50"}]), 5);
    let baixa = ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"cheque","cheques":{"numero":"190"}}));
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["partes"][0]["destino"], "pix");
    assert_eq!(c["partes"][0]["valor"], "100,00");
    ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 0);
    // A devolução usou somente o Pix. O cheque não foi entregue nem gasto.
    ok(&mut s, "recebimento_estornar", json!({"id":baixa["id"],"motivo":"Teste"}));
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 15000);
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), 10000);
}

#[test]
fn din01_revisao_baixa_com_um_cheque_depositado_e_outro_na_carteira() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let banco = ok(
        &mut s,
        "conta_loja_salvar",
        json!({"nome":"Banco de teste","tipo":"banco","saldoInicial":"0","ativo":true}),
    );
    let mut pedidos = vec![];
    for _ in 0..2 {
        pedidos.push(venda_para_devolver(&mut s, &cliente, 10, json!([{"forma":"crediario","valor":"100"}]), 5));
    }
    ok(
        &mut s,
        "receber_baixar",
        json!({"clienteId":cliente,"forma":"cheque","cheques":{"numero":"195","quantidade":2}}),
    );
    let cheque = ok(&mut s, "cheques_painel", json!({"quais":"carteira"}))["cheques"][0]["id"].clone();
    ok(&mut s, "cheque_depositar", json!({"id":cheque,"conta":banco}));
    for d in &pedidos {
        let c = ok(&mut s, "devolucao_calcular", d.clone());
        assert_eq!(c["partes"][0]["destino"], "pix");
        assert_eq!(c["partes"][0]["valor"], "50,00");
        ok(&mut s, "devolucao_gravar", d.clone());
    }
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), 10000);
    for d in pedidos {
        let c = ok(&mut s, "devolucao_calcular", d);
        assert_eq!(c["partes"][0]["destino"], "cheque");
    }
}

#[test]
fn din01_revisao_reparte_deposito_so_com_quem_ainda_participa_da_baixa() {
    conferir_deposito_apos_devolver_cheque(false);
}

#[test]
fn din01_revisao_deposito_com_centavo_indivisivel_apos_devolver_cheque() {
    conferir_deposito_apos_devolver_cheque(true);
}

fn conferir_deposito_apos_devolver_cheque(centavo: bool) {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let banco = ok(
        &mut s,
        "conta_loja_salvar",
        json!({"nome":"Banco de teste","tipo":"banco","saldoInicial":"0","ativo":true}),
    );
    let mut pedidos = vec![];
    for qtd in [10, 5] {
        pedidos.push(venda_para_devolver(&mut s, &cliente, 10, json!([{"forma":"crediario","valor":"100"}]), qtd));
    }
    if centavo {
        let v = ok(
            &mut s,
            "venda_concluir",
            json!({"clienteId":cliente,"tabela":1,"desconto":"0,01",
                "itens":[{"descricao":"Item de teste","quantidade":"2","preco":"50,01"}],
                "pagamentos":[{"forma":"crediario","valor":"100,01"}]}),
        );
        let item = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}))["itens"][0]["vendaItemId"].clone();
        pedidos.push(json!({"vendaId":v["id"],"destino":"pix","motivo":"Teste",
            "itens":[{"vendaItemId":item,"quantidade":"1"}]}));
    } else {
        pedidos.push(venda_para_devolver(&mut s, &cliente, 10, json!([{"forma":"crediario","valor":"100"}]), 5));
    }
    ok(
        &mut s,
        "receber_baixar",
        json!({"clienteId":cliente,"forma":"cheque","cheques":{"numero":"195","quantidade":3}}),
    );
    let painel = ok(&mut s, "cheques_painel", json!({"quais":"carteira"}));
    let valor = if centavo { "100,01" } else { "100,00" };
    let cheque = painel["cheques"].as_array().unwrap().iter().find(|c| c["valor"] == valor).unwrap()["id"].clone();
    ok(&mut s, "cheque_depositar", json!({"id":cheque,"conta":banco}));
    let mut a = pedidos.remove(0);
    a["chequesDevolvidos"] = ok(&mut s, "devolucao_calcular", a.clone())["chequesDevolvidos"].clone();
    let dev = ok(&mut s, "devolucao_gravar", a);
    let mut pix = vec![];
    for d in &pedidos {
        let c = ok(&mut s, "devolucao_calcular", d.clone());
        assert_eq!(c["partes"][0]["destino"], "pix");
        pix.push(ok(&mut s, "devolucao_gravar", d.clone()));
    }
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), if centavo { 10001 } else { 10000 });
    for d in &pedidos {
        assert_eq!(ok(&mut s, "devolucao_calcular", d.clone())["partes"][0]["destino"], "cheque");
    }
    for r in pix.iter().rev().chain([&dev]) {
        ok(&mut s, "devolucao_desfazer", json!({"id":r["id"],"motivo":"Teste"}));
    }
    assert_eq!(ok(&mut s, "devolucao_calcular", pedidos[0].clone())["partes"][0]["destino"], "cheque");
}

#[test]
fn din01_revisao_cheque_direto_nao_reabre_divida_de_outra_venda() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut d = venda_para_devolver(
        &mut s,
        &cliente,
        20,
        json!([{"forma":"cheque","valor":"150"},{"forma":"crediario","valor":"50"}]),
        6,
    );
    let b = venda_para_devolver(&mut s, &cliente, 15, json!([{"forma":"crediario","valor":"150"}]), 15);
    ok(
        &mut s,
        "receber_baixar",
        json!({"clienteId":cliente,"forma":"cheque","cheques":{"numero":"190","quantidade":4}}),
    );
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    let ids: Vec<_> = c["carteira"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|ch| ch["numero"] == "180" || ch["numero"] == "190")
        .map(|ch| &ch["id"])
        .collect();
    assert_eq!(ids.len(), 2);
    d["chequesDevolvidos"] = json!(ids);
    d["diferenca"] = json!("140,00");
    d["vencimento"] = json!("09/10/2099");
    let r = ok(&mut s, "devolucao_gravar", d.clone());
    let saldo =
        |s: &mut Servico, v: &Value| ok(s, "devolucao_venda", json!({"id":v["vendaId"]}))["crediarioAberto"].clone();
    assert_eq!(saldo(&mut s, &b), "50,00");
    assert_eq!(saldo(&mut s, &d), "90,00");
    ok(&mut s, "devolucao_desfazer", json!({"id":r["id"],"motivo":"Teste"}));
    assert_eq!(saldo(&mut s, &b), "0,00");
    assert_eq!(saldo(&mut s, &d), "0,00");
}

#[test]
fn din01_revisao_estorno_nao_devolve_duas_vezes_o_que_ja_saiu_por_pix() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let d = venda_para_devolver(&mut s, &cliente, 10, json!([{"forma":"crediario","valor":"100"}]), 10);
    let baixa = ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro","desconto":"10"}));
    let r = ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), 9000);
    let estorno = json!({"id":baixa["id"],"motivo":"Teste"});
    let erro = chamar(&mut s, "recebimento_estornar", estorno.clone());
    assert_eq!(erro["ok"], false);
    assert!(erro["erro"].as_str().unwrap().contains("devolução"));
    let pode = |s: &mut Servico| {
        ok(s, "receber_cliente", json!({"id":cliente,"todas":true}))["recebimentos"][0]["estornavel"].clone()
    };
    assert_eq!(pode(&mut s), false);
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 0);
    ok(&mut s, "devolucao_desfazer", json!({"id":r["id"],"motivo":"Teste"}));
    assert_eq!(pode(&mut s), true);
    ok(&mut s, "recebimento_estornar", estorno);
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 10000);
}

#[test]
fn din01_revisao_previa_antiga_nao_aumenta_pix_sem_conferencia() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut d = venda_para_devolver(
        &mut s,
        &cliente,
        10,
        json!([{"forma":"pix","valor":"50"},{"forma":"crediario","valor":"50"}]),
        6,
    );
    d["partesConferidas"] = ok(&mut s, "devolucao_calcular", d.clone())["partes"].clone();
    assert_eq!(d["partesConferidas"][1]["valor"], "10,00");
    ok(&mut s, "receber_baixar", json!({"clienteId":cliente,"forma":"dinheiro"}));
    recusa(&mut s, "devolucao_gravar", d.clone(), "partesConferidas");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM devolucao"), 0);
    d["partesConferidas"] = ok(&mut s, "devolucao_calcular", d.clone())["partes"].clone();
    assert_eq!(d["partesConferidas"][0]["valor"], "60,00");
    ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT SUM(pix) FROM devolucao"), 6000);
}

#[test]
fn din02_revisao_limite_de_item_devolvido_so_volta_ao_desfazer() {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("20");
    f["descontoServico"] = json!("0");
    ok(&mut s, "config_salvar", f);
    let p = nova(&mut s, "Peça teste", com_custo("50"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"clienteId":cliente,"tabela":1,
            "itens":[{"produtoId":p,"quantidade":"1"},{"descricao":"Serviço teste","preco":"100","quantidade":"1"}],
            "pagamentos":[{"forma":"crediario","valor":"200"}]}),
    );
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let d = json!({"vendaId":v["id"],"destino":"crediario","motivo":"Teste",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"],"quantidade":"1"}]});
    let r = ok(&mut s, "devolucao_gravar", d);
    entrar_bia(&mut s);
    let pagar = json!({"clienteId":cliente,"forma":"dinheiro","valor":"90","desconto":"10"});
    recusa(&mut s, "receber_baixar", pagar.clone(), "gerente");
    assert_eq!(ok(&mut s, "receber_calcular", pagar.clone())["exigeGerente"], true);
    let desfazer = json!({"id":r["id"],"motivo":"Teste"});
    liberar(&mut s, "devolucao_desfazer", &desfazer);
    ok(&mut s, "devolucao_desfazer", desfazer);
    assert_eq!(ok(&mut s, "receber_calcular", pagar.clone())["exigeGerente"], false);
    ok(&mut s, "receber_baixar", pagar);
}

fn conferir_divisao_da_diferenca(manual: bool) {
    let mut s = loja();
    let cliente = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let mut ids = vec![];
    for qtd in [1, 2, 3] {
        if manual && qtd == 3 {
            ok(
                &mut s,
                "receber_lancar",
                json!({"clienteId":cliente, "descricao":"teste", "valor":"60", "parcelas":1,"primeiroVencimento":""}),
            );
            continue;
        }
        let v = ok(
            &mut s,
            "venda_concluir",
            json!({"clienteId":cliente,"tabela":1,
            "itens":[{"produtoId":p,"quantidade":qtd.to_string()}],
            "pagamentos":[{"forma":"crediario","valor":(qtd*20).to_string()}]}),
        );
        ids.push(v["id"].clone());
    }
    ok(
        &mut s,
        "receber_baixar",
        json!({"clienteId":cliente,"forma":"cheque","cheques":{"quantidade":2, "numero":"030"}}),
    );
    let v = ok(&mut s, "devolucao_venda", json!({"id":ids[0]}));
    let mut d = json!({"vendaId":ids[0],"destino":"vale","motivo":"Teste",
        "itens":[{"vendaItemId":v["itens"][0]["vendaItemId"],"quantidade":"1"}]});
    let c = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(c["diferenca"], "40,00");
    d["diferenca"] = c["diferenca"].clone();
    d["chequesDevolvidos"] = c["chequesDevolvidos"].clone();
    d["vencimento"] = json!("09/10/2099");
    let r = ok(&mut s, "devolucao_gravar", d);
    let saldo = |s: &mut Servico, n: usize| ok(s, "devolucao_venda", json!({"id":ids[n]}))["crediarioAberto"].clone();
    assert_eq!(saldo(&mut s, 0), "0,00");
    assert_eq!(saldo(&mut s, 1), "16,00");
    if manual {
        assert_eq!(
            contar(
                &mut s,
                "SELECT SUM(valor - pago) FROM conta_receber_saldo WHERE venda_id IS NULL AND cancelado_em IS NULL"
            ),
            2400
        );
        let id: String = s
            .banco_para_teste()
            .conn
            .query_row("SELECT id FROM conta_receber WHERE venda_id IS NULL AND devolucao_id IS NOT NULL", [], |l| {
                l.get(0)
            })
            .unwrap();
        let r = chamar(&mut s, "conta_cancelar", json!({"id":id, "motivo":"Teste"}));
        assert_eq!(r["ok"], false, "a diferença só se desfaz com o cheque");
        assert!(r["erro"].as_str().unwrap().contains("devolução"));
    } else {
        assert_eq!(saldo(&mut s, 2), "24,00");
    }
    ok(&mut s, "devolucao_desfazer", json!({"id":r["id"],"motivo":"Teste"}));
    assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo WHERE cancelado_em IS NULL"), 0);
}

#[test]
fn din01_cheque_de_tres_vendas() {
    conferir_divisao_da_diferenca(false);
}

#[test]
fn din01_cheque_de_duas_vendas_e_divida_manual() {
    conferir_divisao_da_diferenca(true);
}

#[test]
fn tel09_entrega_durante_a_senha_do_cheque_muda_de_duas_para_tres() {
    let mut s = loja();
    let cli = cliente_teste(&mut s);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let p = nova(&mut s, "Peça encomendada", |f| {
        f["custo"] = json!("10");
        f["estoqueInicial"] = json!("2");
    });
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({"tabela":1, "clienteId":cli,
               "itens":[{"produtoId":p,"quantidade":"3","encomendar":true}],
               "pagamentos":[{"forma":"cheque","valor":"60"}],"cheques":{"numero":"039"}}),
    );
    let id: String = s
        .banco_para_teste()
        .conn
        .query_row("SELECT id FROM encomenda WHERE venda_id=?1", [v["id"].as_str().unwrap()], |r| r.get(0))
        .unwrap();
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let mut d = json!({"vendaId":v["id"],"destino":"vale","motivo":"Veio com defeito",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"],"quantidade":"3","defeito":true}]});
    entrar_bia(&mut s);
    let antes = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(antes["comDefeito"], "2 UN");
    d["chequesDevolvidos"] = antes["chequesDevolvidos"].clone();
    d["partesConferidas"] = antes["partes"].clone();
    d["itensConferidos"] = antes["itensConferidos"].clone();
    recusa(&mut s, "devolucao_gravar", d.clone(), "gerente");
    ok(&mut s, "encomenda_entregar", json!({"id":id}));
    liberar(&mut s, "devolucao_gravar", &d);
    recusa(&mut s, "devolucao_gravar", d.clone(), "itensConferidos");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM devolucao"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
    let depois = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(depois["comDefeito"], "3 UN");
    assert_eq!(depois["partes"], antes["partes"]);
    d["itensConferidos"] = depois["itensConferidos"].clone();
    recusa(&mut s, "devolucao_gravar", d.clone(), "gerente");
    liberar(&mut s, "devolucao_gravar", &d);
    ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM devolucao"), 1);
}

#[test]
fn din01_cheque_em_carteira_volta_ao_cliente_com_gerente_e_pode_desfazer() {
    let mut s = loja();
    ok(&mut s, "caixa_abrir", json!({ "valor": "0" }));
    let p = nova(&mut s, "Peça teste", com_custo("10"));
    let v = ok(
        &mut s,
        "venda_concluir",
        json!({
            "itens": [{"produtoId": p, "quantidade":"2"}], "tabela":1,
            "pagamentos": [{"forma":"cheque", "valor":"40"}], "cheques":{"numero":"027"}
        }),
    );
    let venda = ok(&mut s, "devolucao_venda", json!({"id":v["id"]}));
    let mut d = json!({"vendaId":v["id"], "destino":"vale", "motivo":"Teste",
        "itens":[{"vendaItemId":venda["itens"][0]["vendaItemId"], "quantidade":"2"}]});
    entrar_bia(&mut s);
    let calc = ok(&mut s, "devolucao_calcular", d.clone());
    assert_eq!(calc["partes"][0]["destino"], "cheque");
    assert_eq!(calc["partes"][0]["valor"], "40,00");
    assert_eq!(calc["partes"].as_array().unwrap().len(), 1);
    d["chequesDevolvidos"] = calc["chequesDevolvidos"].clone();
    recusa(&mut s, "devolucao_gravar", d.clone(), "gerente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
    liberar(&mut s, "devolucao_gravar", &d);
    let r = ok(&mut s, "devolucao_gravar", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM vale"), 0);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 0);
    let id = r["id"].as_str().unwrap();
    let impresso = crate::impressao::devolucao(&s.banco_para_teste().conn, id).unwrap();
    assert!(impresso.contains("Cheque devolvido ao cliente"));
    let estorno = json!({"id":id, "motivo":"Teste"});
    liberar(&mut s, "devolucao_desfazer", &estorno);
    ok(&mut s, "devolucao_desfazer", estorno);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM cheque WHERE situacao='carteira'"), 1);
}

#[test]
fn din02_limites_distintos_em_vendas_e_operador_sem_permissao_para_mudar() {
    let mut s = loja();
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoPeca"] = json!("10");
    f["descontoServico"] = json!("5,5");
    ok(&mut s, "config_salvar", f.clone());
    let mut nova = ok(&mut s, "config_ler", json!({}));
    assert_eq!(nova["descontoPeca"], "10");
    assert_eq!(nova["descontoServico"], "5,5");
    nova["descontoPeca"] = json!("101");
    recusa(&mut s, "config_salvar", nova, "descontoPeca");
    entrar_bia(&mut s);
    f["descontoServico"] = json!("99");
    recusa(&mut s, "config_salvar", f, "gerente");
}

#[test]
fn din02_caixa_nao_quita_com_desconto_sem_gerente() {
    for gerente in [false, true] {
        let mut s = loja();
        ok(&mut s, "caixa_abrir", json!({ "valor": "0" }));
        let mut f = ok(&mut s, "pessoa_nova", json!({ "papel": "cliente" }));
        f["nome"] = json!("Cliente teste");
        let cliente = ok(&mut s, "pessoa_salvar", f)["id"].clone();
        ok(
            &mut s,
            "receber_lancar",
            json!({
                "clienteId": cliente, "descricao": "teste", "valor": "50", "parcelas": 1, "primeiroVencimento": ""
            }),
        );
        let pedido = json!({ "clienteId": cliente, "contas": [], "forma": "dinheiro", "valor": "", "desconto": "50" });
        if !gerente {
            entrar_bia(&mut s);
            recusa(&mut s, "receber_baixar", pedido.clone(), "gerente");
            let mut parcial = pedido.clone();
            parcial["desconto"] = json!("1");
            recusa(&mut s, "receber_baixar", parcial.clone(), "gerente");
            assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM recebimento"), 0);
            assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 5000);
            liberar(&mut s, "receber_baixar", &pedido);
            recusa(&mut s, "receber_baixar", parcial, "gerente");
            liberar(&mut s, "receber_baixar", &pedido);
        }
        ok(&mut s, "receber_baixar", pedido);
        assert_eq!(contar(&mut s, "SELECT SUM(valor - pago) FROM conta_receber_saldo"), 0);
    }
}

#[test]
fn dev4_troca_avisa_o_gerente_enquanto_a_limpeza_esta_parada() {
    let mut s = loja();
    let aviso = |s: &mut Servico| {
        let lista = ok(s, "avisos_do_dia", json!({}));
        lista.as_array().unwrap().iter().find(|a| a["id"] == "backup").cloned()
    };
    let gravar =
        |s: &mut Servico, chave: &str, valor: &str| config::gravar(&s.banco_para_teste().conn, chave, valor).unwrap();
    gravar(&mut s, "backup_ultimo", &crate::tempo::agora());
    gravar(&mut s, "backup_limpeza_pausa", "primeira");
    let a = aviso(&mut s).expect("falta a pausa da limpeza no Início");
    assert!(a["frase"].as_str().unwrap().contains("limpeza"));
    assert_eq!(a["classe"], "acao");
    let botoes = a["botoes"].as_array().unwrap();
    assert_eq!(botoes.len(), 1);
    assert_eq!(botoes[0]["funcao"], "configuracoes");
    assert_eq!(botoes[0]["secao"], "backup");
    ok(&mut s, "aviso_dispensar", json!({"id":"backup","marca":a["marca"]}));
    assert_eq!(aviso(&mut s).unwrap()["guardado"], true);
    gravar(&mut s, "backup_erro", "Sem espaço");
    let falha = aviso(&mut s).unwrap();
    assert_eq!(falha["guardado"], false);
    assert!(falha["frase"].as_str().unwrap().contains("não deu certo"));
    assert!(falha["frase"].as_str().unwrap().contains("limpeza"));
    gravar(&mut s, "backup_erro", "");
    crate::backup::retomar_limpeza(&s.banco_para_teste().conn, "primeira").unwrap();
    assert!(aviso(&mut s).is_none());
    gravar(&mut s, "backup_limpeza_pausa", "segunda");
    assert_eq!(aviso(&mut s).unwrap()["guardado"], false);
    entrar_bia(&mut s);
    assert!(aviso(&mut s).is_none());
}

#[test]
fn dad02_so_gerente_retoma_a_limpeza() {
    let mut s = loja();
    entrar_bia(&mut s);
    config::gravar(&s.banco_para_teste().conn, "backup_limpeza_pausa", "pausa-1").unwrap();
    let pedido = json!({"retomarLimpeza":"pausa-1"});
    recusa(&mut s, "backup_salvar", pedido.clone(), "gerente");
    liberar(&mut s, "backup_salvar", &pedido);
    let r = ok(&mut s, "backup_salvar", pedido.clone());
    assert_eq!(r["limpezaSuspensa"], false);
    config::gravar(&s.banco_para_teste().conn, "backup_limpeza_pausa", "pausa-2").unwrap();
    recusa(&mut s, "backup_salvar", pedido, "gerente");
}

#[test]
fn com06_vencimento_obrigatorio_e_divergencia_exige_gerente() {
    let mut s = loja();
    let b = s.banco_para_teste();
    let u: String = b.conn.query_row("SELECT id FROM usuario WHERE gerente = 1 LIMIT 1", [], |l| l.get(0)).unwrap();
    crate::config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
    let id = crate::compras::importar_xml(&b.conn, &b.dispositivo, &u, crate::nfe_xml::EXEMPLO).unwrap();
    crate::compras::liberar_para_teste(&b.conn, &b.dispositivo, &id);
    b.conn
        .execute("UPDATE compra SET xml = replace(xml, '<dVenc>2026-11-07</dVenc>', '') WHERE id = ?1", [&id])
        .unwrap();
    let f = crate::compras::ficha(&b.conn, &id).unwrap();
    let escolhas: Vec<_> = f.itens.iter().map(|i| json!({"id":i.id, "acao":"nova", "fator":"1"})).collect();
    entrar_bia(&mut s);
    let mut d = json!({"id":id, "itens":escolhas, "gerarPagar":true});
    recusa(&mut s, "compra_lancar", d.clone(), "vencimentos");
    assert_eq!(f.duplicatas.len(), 2);
    d["vencimentos"] = json!(["31/02/2027"]);
    recusa(&mut s, "compra_lancar", d.clone(), "vencimentos");
    s.banco_para_teste().conn.execute("UPDATE compra SET total = total + 1 WHERE id = ?1", [&id]).unwrap();
    d["vencimentos"] = json!(["08/11/2026", "01/01/2100"]);
    recusa(&mut s, "compra_lancar", d.clone(), "gerente");
    let c = &s.banco_para_teste().conn;
    let situacao: String = c.query_row("SELECT situacao FROM compra WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
    assert_eq!(situacao, "rascunho");
    liberar(&mut s, "compra_lancar", &d);
    let r = ok(&mut s, "compra_lancar", d);
    assert_eq!(r["resumo"]["parcelasPagar"], 2);
    let c = &s.banco_para_teste().conn;
    let mut q = c.prepare("SELECT vencimento FROM conta_pagar WHERE compra_id = ?1 ORDER BY parcela").unwrap();
    let datas = q.query_map([&id], |l| l.get::<_, String>(0)).unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap();
    assert_eq!(datas, ["2026-11-08", "2026-12-07"]);
}

#[test]
fn pec01_variacao_nao_herda_codigos_de_barras_manuais_nem_do_xml() {
    let mut s = loja();
    let id = nova(&mut s, "Luva", |f| {
        f["custo"] = json!("10");
        f["codigoBarras"] = json!("LUVA-P");
        f["gtins"] = json!([{ "gtin": "CAIXA-P", "tipo": "tributavel", "origem": "cBarraTrib" }]);
    });
    let antes = abrir(&mut s, &id);
    assert_eq!(antes["gtins"].as_array().unwrap().len(), 2);
    let v = ok(&mut s, "produto_variacao_criar", json!({ "id": id, "atual": "P", "nova": "M" }));
    assert_eq!(abrir(&mut s, &id)["gtins"], antes["gtins"]);
    let copia = abrir(&mut s, v["id"].as_str().unwrap());
    assert_eq!(copia["codigoBarras"], "");
    assert_eq!(copia["gtins"], json!([]));
}

/// Mais um tamanho ou cor: copia os preços e se acompanha as tabelas. A venda de uma tabela sem preço usa o de sempre.
#[test]
fn a_variacao_copia_a_protecao_e_a_venda_usa_o_preco_de_sempre() {
    let mut s = loja();
    let segue = nova(&mut s, "Camiseta", com_custo("10"));
    // Acompanha com outro lucro (uma compra manteve o preço): a cópia também acompanha.
    s.banco_para_teste().conn.execute("UPDATE produto SET custo = 1200", []).unwrap();
    precos::manter_com_custo_novo(&s.banco_para_teste().conn, &segue, 1200).unwrap();
    let a_mao = nova(&mut s, "Boné", |f| {
        f["custo"] = json!("10");
        f["precos"][0]["preco"] = json!("15");
        f["precos"][1]["preco"] = json!("14");
    });
    for id in [&segue, &a_mao] {
        let v = ok(&mut s, "produto_variacao_criar", json!({ "id": id, "atual": "P", "nova": "M" }));
        let base = linhas(&mut s, id);
        let mut copia = linhas(&mut s, v["id"].as_str().unwrap());
        // Uma linha a mais, vazia e sem proteção, é o mesmo que não ter a linha.
        copia.retain(|l| base.iter().any(|b| b.0 == l.0) || (l.1, l.2, l.3) != (None, None, false));
        assert_eq!(copia, base);
        assert_eq!(v["acompanha"], json!(!base[0].3));
    }
    let venda = |s: &mut Servico, tabela: i64| {
        let c =
            ok(s, "venda_calcular", json!({ "tabela": tabela, "itens": [{ "produtoId": a_mao, "quantidade": "1" }] }));
        c["itens"][0]["preco"].as_str().unwrap().to_string()
    };
    assert_eq!((venda(&mut s, 2), venda(&mut s, 4)), ("14,00".to_string(), "15,00".to_string()));
}

/// A peça que vem de uma nota não teve preço digitado: nasce com o lucro sugerido e acompanha as tabelas. Se a pessoa muda
/// o preço antes de gravar, aí sim fica protegida. Com a Revenda sem sugestão, ela fica sem preço de revenda (nenhum
/// percentual é inventado), com o preço na hora da venda, e as outras tabelas dão o delas.
#[test]
fn a_peca_da_nota_acompanha_as_tabelas() {
    let mut s = loja();
    mudar_lucros(&mut s, &[(2, "lucroPadrao", "60")]);
    let da_nota = |s: &mut Servico, nome: &str, preco: &str| {
        let b = s.banco_para_teste();
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = nome.into();
        produtos::custo_da_nota(&mut f, 1000);
        f.precos[0].preco = preco.into();
        let quem: String = b.conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap();
        produtos::salvar(&b.conn, "disp", &quem, &f).unwrap()
    };
    let p = da_nota(&mut s, "Filtro", "");
    assert_eq!(linhas(&mut s, &p), [(1, Some(2000), Some(10_000), false), (2, Some(1600), Some(6000), false)]);
    let a_mao = da_nota(&mut s, "Pastilha", "15,00");
    assert_eq!(linhas(&mut s, &a_mao)[..2], [(1, Some(1500), Some(5000), true), (2, Some(1600), Some(6000), true)]);
    mudar_lucros(&mut s, &[(1, "lucroPadrao", "80")]);
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(1800), Some(8000), false));
    assert_eq!(linhas(&mut s, &a_mao)[0], (1, Some(1500), Some(5000), true));

    mudar_lucros(&mut s, &[(1, "lucroPadrao", "")]);
    let sem_sugestao = da_nota(&mut s, "Vela", "");
    assert_eq!(linhas(&mut s, &sem_sugestao), [(2, Some(1600), Some(6000), false)]);
    let f = abrir(&mut s, &sem_sugestao);
    assert_eq!(
        (&f["precoAberto"], &f["precos"][0]["preco"], &f["acompanha"]),
        (&json!(true), &json!(""), &json!(true))
    );
    let f = abrir(&mut s, &p);
    assert_eq!((&f["precoAberto"], &f["precos"][0]["preco"]), (&json!(false), &json!("18,00")), "a que já tinha fica");
}

/// Escrever o mesmo lucro de novo, com o mesmo custo, não refaz a conta: o lucro gravado tem duas casas, e um preço
/// escrito à mão mudaria em centavos (62% de 1.234,56 dá 1.999,99, e não os 2.000,00 dela). Outro lucro, ou outro custo,
/// faz a conta. O lucro de uma tabela ainda sem preço também.
#[test]
fn repetir_o_mesmo_lucro_nao_muda_o_preco_em_centavos() {
    let mut s = loja();
    let p = nova(&mut s, "Turbina", |f| {
        f["custo"] = json!("1.234,56");
        f["precos"][0]["preco"] = json!("2.000,00");
    });
    let digitar_lucro = |s: &mut Servico, custo: &str, lucro: &str, preco: &str| {
        let mut f = abrir(s, &p);
        f["custo"] = json!(custo);
        f["precos"][0]["lucro"] = json!(lucro);
        f["precos"][0]["preco"] = json!(preco);
        f["precos"][0]["digitado"] = json!("lucro");
        liberar(s, "produto_salvar", &f);
        ok(s, "produto_salvar", f);
        linhas(s, &p)[0]
    };
    assert_eq!(linhas(&mut s, &p)[0], (1, Some(200_000), Some(6_200), true));
    for preco in ["2.000,00", ""] {
        assert_eq!(digitar_lucro(&mut s, "1.234,56", "62", preco), (1, Some(200_000), Some(6_200), true), "{preco:?}");
    }
    assert_eq!(digitar_lucro(&mut s, "1.234,56", "63", ""), (1, Some(201_233), Some(6_300), true));
    assert_eq!(digitar_lucro(&mut s, "1.000,00", "63", ""), (1, Some(163_000), Some(6_300), true));
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco = NULL WHERE tabela = 1", []).unwrap();
    assert_eq!(digitar_lucro(&mut s, "1.000,00", "63", ""), (1, Some(163_000), Some(6_300), true), "ainda sem preço");
}

/// Passou do prazo: erro com a saída ("uma tabela por vez"), e a transação volta inteira.
#[test]
fn passar_do_prazo_nao_grava_nada() {
    let mut s = loja();
    let p = nova(&mut s, "Filtro", com_custo("10"));
    let antes = linhas(&mut s, &p);
    let entrada =
        |numero: i64, lucro: &str| config::TabelaEntrada { numero, lucro_padrao: lucro.into(), ..Default::default() };
    let conn = &mut s.banco_para_teste().conn;
    let duas = config::mudancas_nos_lucros(conn, &[entrada(1, "80"), entrada(2, "70")]).unwrap();
    let plano = precos::Plano::mudar(conn, duas).unwrap();
    let ha_pouco = Instant::now() - Duration::from_millis(50);
    let tx = conn.transaction().unwrap();
    let e = plano.gravar(&tx, "disp", "u", ha_pouco, Duration::from_millis(1)).unwrap_err();
    drop(tx);
    assert_eq!((e.nome_do_campo(), e.to_string().contains("uma tabela por vez")), (Some("previaPrecos"), true), "{e}");
    assert_eq!(linhas(&mut s, &p), antes);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM auditoria WHERE acao LIKE 'precos.%'"), 0);
}

/// Medida (rodar à parte, com `--ignored`): 10 mil peças nas 5 tabelas, 50 mil preços confirmados em até 5 s. O tempo
/// é o do programa que vai para a loja: medir com a compilação otimizada (`CARGO_PROFILE_TEST_OPT_LEVEL=2` e
/// `CARGO_PROFILE_DEV_OPT_LEVEL=2`); na de depuração a conta passa um pouco do prazo.
#[test]
#[ignore = "medida de tempo: rodar à parte, com a compilação otimizada"]
fn medir_50_mil_precos() {
    let mut s = loja();
    s.banco_para_teste()
        .conn
        .execute_batch(
            "BEGIN;
             WITH RECURSIVE n (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 10000)
             INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
             SELECT printf('p%05d', i), 'c' || i, 'Peça ' || i, 1000 + i, '', '', 'disp' FROM n;
             INSERT INTO produto_preco (produto_id, tabela, preco, lucro)
             SELECT p.id, t.numero, p.custo * 2, 10000 FROM produto p, tabela_preco t;
             COMMIT;",
        )
        .unwrap();
    let mudar: Vec<(usize, &str, &str)> = (1..=5).map(|t| (t, "lucroPadrao", "80")).collect();
    let mut c = com_lucros(&mut s, &mudar);
    let t0 = Instant::now();
    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    let da_previa = t0.elapsed();
    assert_eq!(previa["precosNovos"], 50_000);
    c["previaPrecos"] = previa["previa"].clone();
    liberar(&mut s, "config_salvar", &c);
    let t0 = Instant::now();
    let r = chamar(&mut s, "config_salvar", c);
    let da_gravacao = t0.elapsed();
    eprintln!("50 mil preços: prévia {da_previa:?}, gravação {da_gravacao:?}");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM produto_preco WHERE lucro = 8000"), 50_000);
    assert!(da_gravacao <= precos::PRAZO, "{da_gravacao:?}");
}

#[test]
fn balcao16_regravar_ordem_preserva_so_as_linhas_iguais() {
    let (mut s, mut ordem) = ordem_de_teste();
    let outra = nova(&mut s, "Outro filtro", com_custo("20"));
    let os = ok(&mut s, "os_salvar", ordem.clone());
    ordem["id"] = os["id"].clone();
    ordem["versaoSaldo"] = os["versaoSaldo"].clone();
    ordem["diagnostico"] = json!("Trocar o filtro.");
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    entrar_bia(&mut s);
    let previa = ok(&mut s, "os_calcular", ordem.clone());
    let salva = chamar(&mut s, "os_salvar", ordem.clone());
    assert_eq!((&previa["exigeGerente"], &salva["ok"]), (&json!(false), &json!(true)), "{salva}");
    ordem["versaoSaldo"] = salva["dados"]["versaoSaldo"].clone();
    for (campo, valor) in
        [("preco", json!("19")), ("quantidade", json!("2")), ("desconto", json!("1")), ("produtoId", json!(outra))]
    {
        let mut alterada = ordem.clone();
        alterada["itens"][0][campo] = valor;
        assert_eq!(ok(&mut s, "os_calcular", alterada.clone())["exigeGerente"], true);
        recusa(&mut s, "os_salvar", alterada, "gerente");
    }
    let mut duplicada = ordem.clone();
    duplicada["itens"].as_array_mut().unwrap().push(ordem["itens"][0].clone());
    recusa(&mut s, "os_salvar", duplicada, "gerente");
    ordem["desconto"] = json!("1");
    recusa(&mut s, "os_salvar", ordem, "gerente");
}

#[test]
fn balcao16_ordem_so_com_nome_aceita_cadastro_na_entrega() {
    let (mut s, mut ordem) = ordem_de_teste();
    let mut f = ok(&mut s, "pessoa_nova", json!({"papel":"cliente"}));
    f["nome"] = json!("JOAO SILVA");
    let cliente = ok(&mut s, "pessoa_salvar", f)["id"].clone();
    let outro = cliente_teste(&mut s);
    ordem["clienteNome"] = json!("João   Silva");
    ordem["itens"][0]["quantidade"] = json!("2");
    let os = ok(&mut s, "os_salvar", ordem);
    let abrir = json!({"id":os["id"]});
    let mut v = ok(&mut s, "os_para_venda", abrir.clone());
    v["clienteNome"] = json!("");
    v["clienteId"] = cliente.clone();
    v["itens"][0]["quantidade"] = json!("1");
    v["pagamentos"] = json!([{"forma":"crediario","valor":"20"}]);
    let mut errada = v.clone();
    errada["clienteId"] = outro.clone();
    errada["clienteNome"] = json!("João Silva");
    let aviso = recusa(&mut s, "venda_concluir", errada, "cliente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM ordem_servico WHERE cliente_id IS NULL"), 1);
    ok(&mut s, "venda_concluir", v);
    assert!(aviso.contains("João Silva") && aviso.contains("mude o cliente na ordem"), "{aviso}");
    let mut resto = ok(&mut s, "os_para_venda", abrir);
    assert_eq!(resto["clienteId"], cliente);
    s.banco_para_teste()
        .conn
        .execute("UPDATE pessoa SET nome='JOAO SILVA' WHERE id=?1", [outro.as_str().unwrap()])
        .unwrap();
    resto["clienteId"] = outro;
    resto["pagamentos"] = json!([{"forma":"dinheiro","valor":"20"}]);
    recusa(&mut s, "venda_concluir", resto, "cliente");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda"), 1);
}

#[test]
fn balcao16_encerrar_ordem_parcial_sem_nova_venda() {
    let (mut s, mut ordem) = ordem_de_teste();
    ordem["itens"][0]["quantidade"] = json!("2");
    let os = ok(&mut s, "os_salvar", ordem.clone());
    let abrir = json!({"id":os["id"]});
    let encerrar = json!({"id":os["id"],"situacao":"encerrar"});
    let mut v = ok(&mut s, "os_para_venda", abrir.clone());
    v["itens"][0]["quantidade"] = json!("1");
    v["pagamentos"] = json!([{"forma":"pix","valor":"20"}]);
    let venda = ok(&mut s, "venda_concluir", v);
    recusa(&mut s, "os_situacao", encerrar.clone(), "saldo");
    ordem["id"] = os["id"].clone();
    ordem["versaoSaldo"] = ok(&mut s, "os_abrir", abrir)["versaoSaldo"].clone();
    ordem["itens"] = json!([]);
    let salva = ok(&mut s, "os_salvar", ordem);
    assert_eq!(salva["podeEncerrar"], true);
    let fim = ok(&mut s, "os_situacao", encerrar);
    assert_eq!(fim["situacao"], "entregue");
    assert_eq!(fim["vendaId"], venda["id"]);
    assert_eq!(fim["calculo"]["total"], "20,00");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda"), 1);
    assert_eq!(contar(&mut s, "SELECT SUM(valor) FROM venda_pagamento"), 2000);
}

#[test]
fn balcao16_orcamento_mantem_o_servico_digitado_autorizado() {
    let (mut s, ordem) = ordem_de_teste();
    let mut f = ok(&mut s, "config_ler", json!({}));
    f["descontoServico"] = json!("");
    ok(&mut s, "config_salvar", f);
    entrar_bia(&mut s);
    let pedido = json!({"clienteNome":"Oficina","tabela":1,"desconto":"15",
        "itens":[{"produtoId":ordem["itens"][0]["produtoId"],"quantidade":"5","preco":"20"},
                 {"descricao":"Mão de obra","quantidade":"1","preco":"50"}]});
    recusa(&mut s, "orcamento_salvar", pedido.clone(), "gerente");
    liberar(&mut s, "orcamento_salvar", &pedido);
    let orc = ok(&mut s, "orcamento_salvar", pedido);
    let mut v = ok(&mut s, "orcamento_carregar", json!({"id":orc["id"]}));
    v["pagamentos"] = json!([{"forma":"dinheiro","valor":"250"}]);
    for (campo, valor) in [("preco", "51"), ("quantidade", "2"), ("desconto", "1"), ("descricao", "Outro serviço")] {
        let mut mudou = v.clone();
        mudou["itens"][1][campo] = json!(valor);
        recusa(&mut s, "venda_concluir", mudou, "gerente");
    }
    let mut mais = v.clone();
    mais["desconto"] = json!("15,01");
    let motivo = recusa(&mut s, "venda_concluir", mais, "gerente");
    assert!(motivo.contains("O desconto passa do combinado no orçamento"), "{motivo}");
    let previa = ok(&mut s, "venda_calcular", v.clone());
    assert_eq!(ok(&mut s, "venda_concluir", v)["total"], "135,00");
    assert_eq!(previa["exigeGerente"], false);
}

#[test]
fn balcao16_cadastro_na_segunda_entrega_mantem_preco_e_historico() {
    let (mut s, mut ordem) = ordem_de_teste();
    let cliente = cliente_teste(&mut s);
    ordem["clienteNome"] = json!("Cliênte Teste");
    ordem["itens"][0]["quantidade"] = json!("2");
    let os = ok(&mut s, "os_salvar", ordem);
    let abrir = json!({"id":os["id"]});
    let mut v = ok(&mut s, "os_para_venda", abrir.clone());
    v["itens"][0]["quantidade"] = json!("1");
    v["pagamentos"] = json!([{"forma":"pix","valor":"20"}]);
    ok(&mut s, "venda_concluir", v);
    s.banco_para_teste().conn.execute("UPDATE produto_preco SET preco=3000 WHERE tabela=1", []).unwrap();
    entrar_bia(&mut s);
    let mut v = ok(&mut s, "os_para_venda", abrir.clone());
    v["clienteId"] = cliente.clone();
    v["clienteNome"] = json!("");
    v["pagamentos"] = json!([{"forma":"pix","valor":"20"}]);
    assert_eq!(ok(&mut s, "venda_calcular", v.clone())["exigeGerente"], false);
    ok(&mut s, "venda_concluir", v);
    let fim = ok(&mut s, "os_abrir", abrir);
    assert_eq!(fim["clienteId"], cliente);
    assert_eq!(fim["situacao"], "entregue");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda WHERE cliente_id IS NULL"), 1);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM ordem_entrega_a_mais WHERE outro_cliente"), 0);
}

#[test]
fn contas16_trabalho_em_dobro_pede_gerente_mesmo_gravado_como_venda() {
    let mut s = loja();
    entrar_bia(&mut s);
    for cmd in ["receber_baixar", "receber_lancar", "venda_concluir", "devolucao_gravar"] {
        let c = &s.banco_para_teste().conn;
        for caixa in ["a", "b"] {
            c.execute(
                "INSERT INTO trabalho_conclusao(id,trabalho_id,comando,operacao_hex,operador_id,documento_id,resultado,feita_em)
                 VALUES(?1,?2,?2,?2,'bia',?1,'{}','2026-12-30')",
                [&format!("{cmd}-{caixa}"), cmd],
            ).unwrap();
        }
        crate::sync::verificar_depois(c).unwrap();
        let id: i64 = c
            .query_row(
                "SELECT id FROM sync_conflito WHERE tipo='trabalho_conclusao' AND tabela='venda' AND chave=?1",
                [cmd],
                |r| r.get(0),
            )
            .unwrap();
        let aviso = comparacao(&mut s, id);
        let d = json!({"id":id,"usar":false,"versao":aviso["versao"],"confirmado":true});
        recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
        assert_eq!(aviso["pedeSenha"], true);
        liberar(&mut s, "conflito_resolver", &d);
        ok(&mut s, "conflito_resolver", d);
    }
}

#[test]
fn contas16_manter_ficha_confere_preco_limite_e_loja() {
    let mut s = loja();
    let (_, oferta) = ficha_em_disputa(&mut s, r#"{"oferta_preco":273}"#);
    let (_, nome) = ficha_em_disputa(&mut s, r#"{"nome":"Outro nome"}"#);
    entrar_bia(&mut s);
    for (id, campo) in [
        (oferta, "precos"),
        (diferenca_assistente(&mut s, "produto_preco"), "precos"),
        (diferenca_assistente(&mut s, "pessoa"), "gerente"),
        (diferenca_assistente(&mut s, "config"), "gerente"),
    ] {
        let c = &s.banco_para_teste().conn;
        c.execute(
            "UPDATE sync_conflito SET dados_perdeu='{\"limite_credito\":500}' WHERE id=?1 AND tabela='pessoa'",
            [id],
        )
        .unwrap();
        c.execute("UPDATE sync_conflito SET chave=json_array('loja_nome') WHERE id=?1 AND tabela='config'", [id])
            .unwrap();
        let a = comparacao(&mut s, id);
        let d = json!({"id":id,"usar":false,"versao":a["versao"]});
        recusa(&mut s, "conflito_resolver", d.clone(), campo);
        assert_eq!(a["pedeSenha"], true);
        liberar(&mut s, "conflito_resolver", &d);
        ok(&mut s, "conflito_resolver", d);
    }
    let a = comparacao(&mut s, nome);
    assert_eq!(a["pedeSenha"], false);
    ok(&mut s, "conflito_resolver", json!({"id":nome,"usar":false,"versao":a["versao"]}));
}

#[test]
fn contas16_lote_confere_todos_antes_de_gravar_com_uma_senha() {
    let mut s = loja();
    let (_, preco) = ficha_em_disputa(&mut s, r#"{"oferta_preco":273}"#);
    let (_, nome) = ficha_em_disputa(&mut s, r#"{"nome":"Outro nome"}"#);
    entrar_bia(&mut s);
    let d = json!({"ids":[nome,preco]});
    recusa(&mut s, "conflitos_manter_todos", d.clone(), "precos");
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao"), 0);
    liberar(&mut s, "conflitos_manter_todos", &d);
    ok(&mut s, "conflitos_manter_todos", d);
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao"), 2);
}

#[test]
fn contas16_lote_livre_e_tipo_desconhecido() {
    let mut s = loja();
    ok(&mut s, "gerente_salvar", json!({"acoes":{"configuracoes":false},"gerentes":{},"senha":SENHA}));
    entrar_bia(&mut s);
    let config = diferenca_assistente(&mut s, "config");
    let telefone = diferenca_assistente(&mut s, "pessoa");
    let novo = diferenca_assistente(&mut s, "produto");
    let c = &s.banco_para_teste().conn;
    c.execute("UPDATE sync_conflito SET chave=json_array('loja_nome') WHERE id=?1", [config]).unwrap();
    c.execute("UPDATE sync_conflito SET dados_perdeu='{\"telefone\":\"1234\"}' WHERE id=?1", [telefone]).unwrap();
    c.execute("UPDATE sync_conflito SET tipo='tipo_futuro' WHERE id=?1", [novo]).unwrap();
    for id in [config, telefone] {
        assert_eq!(comparacao(&mut s, id)["pedeSenha"], false);
    }
    ok(&mut s, "conflitos_manter_todos", json!({"ids":[config,telefone]}));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_resolucao"), 2);
    let a = comparacao(&mut s, novo);
    assert_eq!(a["pedeSenha"], true);
    assert_eq!(a["podeManterEmLote"], false);
    let d = json!({"id":novo,"usar":false,"confirmado":true,"versao":a["versao"]});
    recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
    liberar(&mut s, "conflito_resolver", &d);
    ok(&mut s, "conflito_resolver", d);
}

/// O desconto que o gerente deu é do cliente da ordem: trocar o nome não o leva para outra pessoa.
#[test]
fn revisao17_trocar_o_cliente_da_ordem_nao_leva_o_combinado() {
    let (mut s, mut ordem) = ordem_de_teste();
    let (mesmo, outro) = (cliente_teste(&mut s), cliente_teste(&mut s));
    let c = &s.banco_para_teste().conn;
    c.execute("UPDATE pessoa SET nome='OFICINA' WHERE id=?1", [mesmo.as_str().unwrap()]).unwrap();
    ordem["desconto"] = json!("8");
    let os = ok(&mut s, "os_salvar", ordem.clone());
    entrar_bia(&mut s);
    ordem["id"] = os["id"].clone();
    ordem["versaoSaldo"] = os["versaoSaldo"].clone();
    for (id, nome) in [(json!(""), "Outra oficina"), (outro.clone(), ""), (outro.clone(), "Oficina")] {
        let mut trocada = ordem.clone();
        trocada["clienteId"] = id;
        trocada["clienteNome"] = json!(nome);
        assert_eq!(ok(&mut s, "os_calcular", trocada.clone())["exigeGerente"], true, "{nome}");
        recusa(&mut s, "os_salvar", trocada, "gerente");
    }
    // Escolher o cadastro da mesma pessoa não muda o combinado.
    let mut com_ficha = ordem.clone();
    com_ficha["clienteId"] = mesmo;
    assert_eq!(ok(&mut s, "os_calcular", com_ficha.clone())["exigeGerente"], false);
    let salva = ok(&mut s, "os_salvar", com_ficha.clone());
    // Daí em diante, vale o cadastro. Com a senha, o gerente pode dar o mesmo a outra pessoa.
    com_ficha["versaoSaldo"] = salva["versaoSaldo"].clone();
    com_ficha["clienteId"] = outro;
    recusa(&mut s, "os_salvar", com_ficha.clone(), "gerente");
    liberar(&mut s, "os_salvar", &com_ficha);
    ok(&mut s, "os_salvar", com_ficha);
}

/// Parte entregue a um cliente, a ordem passada para outro e o resto retirado: não há o que entregar, e ela se encerra.
#[test]
fn revisao17_encerrar_depois_de_trocar_o_cliente() {
    let (mut s, mut ordem) = ordem_de_teste();
    let outro = cliente_teste(&mut s);
    ordem["itens"][0]["quantidade"] = json!("2");
    let os = ok(&mut s, "os_salvar", ordem.clone());
    let abrir = json!({"id":os["id"]});
    let mut v = ok(&mut s, "os_para_venda", abrir.clone());
    v["itens"][0]["quantidade"] = json!("1");
    v["pagamentos"] = json!([{"forma":"pix","valor":"20"}]);
    let venda = ok(&mut s, "venda_concluir", v);
    ordem["id"] = os["id"].clone();
    ordem["versaoSaldo"] = ok(&mut s, "os_abrir", abrir.clone())["versaoSaldo"].clone();
    ordem["clienteId"] = outro.clone();
    // A ordem reaberta mostra só o que falta entregar.
    ordem["itens"][0]["quantidade"] = json!("1");
    // Com peça por entregar, quem compra ainda precisa ser o cliente da ordem.
    let salva = ok(&mut s, "os_salvar", ordem.clone());
    let mut resto = ok(&mut s, "os_para_venda", abrir.clone());
    resto["clienteId"] = json!("");
    resto["clienteNome"] = json!("Oficina");
    resto["pagamentos"] = json!([{"forma":"pix","valor":"20"}]);
    recusa(&mut s, "venda_concluir", resto, "cliente");
    ordem["versaoSaldo"] = salva["versaoSaldo"].clone();
    ordem["itens"] = json!([]);
    assert_eq!(ok(&mut s, "os_salvar", ordem)["podeEncerrar"], true);
    let fim = ok(&mut s, "os_situacao", json!({"id":os["id"],"situacao":"encerrar"}));
    assert_eq!((&fim["situacao"], &fim["vendaId"], &fim["clienteId"]), (&json!("entregue"), &venda["id"], &outro));
    assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM venda WHERE cliente_id IS NULL"), 1);
}

/// O que mexe em dinheiro, em estoque ou em quem usa o Rustinho não se encerra só com o "Entendi" do caixa.
#[test]
fn revisao17_aviso_de_venda_estoque_ordem_e_usuario_pede_o_gerente() {
    let mut s = loja();
    entrar_bia(&mut s);
    for (tabela, tipo) in [
        ("venda", "resumo"),
        ("venda_item", "resumo"),
        ("estoque_movimento", "resumo"),
        ("caixa_sessao", "resumo"),
        ("usuario", "resumo"),
        ("ordem_servico", "registro"),
        ("compra", "registro"),
        ("usuario", "registro"),
    ] {
        let id = diferenca_assistente(&mut s, tabela);
        s.banco_para_teste()
            .conn
            .execute("UPDATE sync_conflito SET tipo=?2 WHERE id=?1", rusqlite::params![id, tipo])
            .unwrap();
        let onde = format!("{tabela}, {tipo}");
        let a = comparacao(&mut s, id);
        assert_eq!((&a["pedeSenha"], &a["podeManterEmLote"]), (&json!(true), &json!(false)), "{onde}");
        let antes = contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL");
        let d = json!({"id":id,"usar":false,"confirmado":true,"versao":a["versao"]});
        recusa(&mut s, "conflito_resolver", d.clone(), "gerente");
        ok(&mut s, "conflitos_manter_todos", json!({}));
        assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), antes, "{onde}");
        liberar(&mut s, "conflito_resolver", &d);
        ok(&mut s, "conflito_resolver", d);
        assert_eq!(contar(&mut s, "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL"), 0, "{onde}");
    }
}
