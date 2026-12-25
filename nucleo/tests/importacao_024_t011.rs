//! 024 T011 (`02b` §9, itens 7 e 8), pelos comandos que as telas usam:
//!
//! - resolver uma pendência só é um lote de um item, e o "Desfazer" devolve tudo ou recusa sem mudar nada;
//! - esses lotes não escondem os do assistente, na lista nem no aviso do Início;
//! - a busca por texto cobre todas as pendências, e não só as já carregadas.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use rusqlite::params;
use serde_json::{json, Value};
use std::collections::BTreeSet;

const DOC_1: &str = "11222333000181";
const DOC_2: &str = "77888999000155";

/// Uma pendência gravada (o XML mínimo).
#[derive(Clone)]
struct Pend<'a> {
    id: &'a str,
    codigo: &'a str,
    descricao: &'a str,
    gtin: &'a str,
    fornecedor_id: Option<&'a str>,
    documento: &'a str,
    fornecedor: &'a str,
    nota: &'a str,
    criado_em: &'a str,
}

fn pend<'a>(id: &'a str, codigo: &'a str, descricao: &'a str) -> Pend<'a> {
    Pend {
        id,
        codigo,
        descricao,
        gtin: "",
        fornecedor_id: None,
        documento: DOC_1,
        fornecedor: "Distribuidora Exemplo",
        nota: "100",
        criado_em: "2026-12-01T10:00:00Z",
    }
}

fn gravar(l: &Loja, linhas: &[Pend]) {
    let mut c = l.conexao();
    let tx = c.transaction().unwrap();
    let so_letras = |t: &str| t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase();
    for p in linhas {
        let gtins = if p.gtin.is_empty() {
            json!([])
        } else {
            json!([{ "codigo": p.gtin, "tipo": "comercial", "origem": "cEAN" }])
        };
        tx.execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, fornecedor_nome,
                    codigo_fornecedor, codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo,
                    candidatos_json, situacao, chave_nfe, numero_nfe, valor_unitario, unidade, ncm, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'sem_vinculo', '[]', 'pendente', ?11, ?12, 1500, 'UN',
                    '87083090', ?13)",
            params![
                p.id,
                p.documento,
                p.fornecedor_id,
                p.fornecedor,
                p.codigo,
                so_letras(p.codigo),
                p.gtin,
                gtins.to_string(),
                p.descricao,
                so_letras(p.descricao),
                format!("nota-{}", p.nota),
                p.nota,
                p.criado_em
            ],
        )
        .unwrap();
    }
    tx.commit().unwrap();
}

/// Uma loja com o fornecedor do [`DOC_1`] e duas peças, com estoque de ontem: no mesmo segundo do lote, a entrada dele
/// contaria como feita depois.
fn loja(nome: &str) -> (Loja, String, String) {
    let mut l = Loja::nova(nome);
    let f = l.pessoa("fornecedor", "Distribuidora Exemplo");
    l.executar(&format!("UPDATE pessoa SET documento = '{DOC_1}' WHERE id = '{f}'"));
    let p = l.peca("Rolamento da roda", "10", "20", "10");
    let q = l.peca("Correia dentada", "10", "20", "10");
    passar_para_ontem(&l);
    (l, p, q)
}

const ONTEM: &str = "2026-12-01T09:00:00Z";

/// Tudo o que já foi feito (o estoque, as peças, as ligações e os lotes) passa a ser de ontem: o que vier depois tem outra
/// data, por mais rápido que o computador seja.
fn passar_para_ontem(l: &Loja) {
    for campo in
        ["estoque_movimento SET criado_em", "produto SET atualizado_em", "produto_fornecedor SET atualizado_em"]
    {
        l.executar(&format!("UPDATE {campo} = '{ONTEM}'"));
    }
    let c = l.conexao();
    let mut s = c.prepare("SELECT id, antes_json FROM xml_lote").unwrap();
    let lotes: Vec<(String, String)> =
        s.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap().map(Result::unwrap).collect();
    for (id, registro) in lotes {
        let mut v: Value = serde_json::from_str(&registro).unwrap();
        for mapa in ["pecas", "depoisPecas", "vinculos", "depoisVinculos"] {
            for guardado in v[mapa].as_object_mut().unwrap().values_mut().filter(|g| g.is_object()) {
                guardado["atualizadoEm"] = json!(ONTEM);
            }
        }
        c.execute("UPDATE xml_lote SET quando = ?2, antes_json = ?3 WHERE id = ?1", [&id, ONTEM, &v.to_string()])
            .unwrap();
    }
}

/// O que o desfazer tem de devolver: as peças, as ligações, os códigos de barras, as pendências, o estoque e as compras.
/// Fora: quando e por quem mudou, e o número do lote, que fica na pendência de propósito.
fn foto(l: &Loja) -> Vec<String> {
    let fora = ["atualizado_em", "atualizado_por", "dispositivo", "lote_id"];
    let c = l.conexao();
    let mut v = Vec::new();
    for t in [
        "produto",
        "produto_fornecedor",
        "produto_gtin",
        "produto_preco",
        "produto_codigo_antigo",
        "xml_pendencia_identificacao",
        "estoque_movimento",
        "pessoa",
        "compra",
        "compra_item",
    ] {
        let mut s = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
        let colunas: Vec<usize> =
            s.column_names().iter().enumerate().filter(|(_, n)| !fora.contains(n)).map(|(i, _)| i).collect();
        let mut linhas: Vec<String> = s
            .query_map([], |l| {
                Ok(colunas.iter().map(|i| format!("{:?}", l.get_ref(*i).unwrap())).collect::<Vec<_>>().join("|"))
            })
            .unwrap()
            .map(|r| format!("{t}: {}", r.unwrap()))
            .collect();
        linhas.sort();
        v.extend(linhas);
    }
    v
}

fn mudancas(antes: &[String], depois: &[String]) -> Vec<String> {
    let so = |a: &[String], b: &[String], nome: &str| -> Vec<String> {
        a.iter().filter(|x| !b.contains(x)).map(|x| format!("{nome} {x}")).collect()
    };
    [so(antes, depois, "sumiu"), so(depois, antes, "apareceu")].concat()
}

/// Tudo o que a recusa não pode mudar: o que o desfazer devolve e os lotes.
fn foto_com_lotes(l: &Loja) -> (Vec<String>, i64, i64) {
    let lotes = l.numero("SELECT COUNT(*) FROM xml_lote") * 1000 + l.numero("SELECT COUNT(*) FROM xml_lote_item");
    (foto(l), lotes, l.numero("SELECT COUNT(*) FROM xml_lote WHERE estado = 'desfeito'"))
}

fn resolver(l: &mut Loja, dados: Value) -> Value {
    l.ok("xml_pendencia_resolver", dados)
}

fn ligar(l: &mut Loja, id: &str, peca: &str) -> String {
    lote_de(&resolver(l, json!({ "id": id, "acao": "ligar", "produtoId": peca })))
}

fn lote_de(r: &Value) -> String {
    r["loteId"].as_str().unwrap_or_else(|| panic!("resolver não disse o lote: {r}")).to_string()
}

fn desfazer(l: &mut Loja, lote: &str) -> Value {
    l.ok("xml_lote_desfazer", json!({ "lote": lote }))
}

fn destino(l: &mut Loja, id: &str) -> String {
    let t = l.ok("xml_triagem", json!({}));
    let i = t["itens"].as_array().unwrap().iter().find(|i| i["pendenciaId"] == id).cloned();
    i.unwrap_or_else(|| panic!("{id} fora da triagem: {t}"))["destino"].as_str().unwrap().to_string()
}

#[test]
fn t011_cada_jeito_de_resolver_uma_pendencia_se_desfaz_por_inteiro() {
    let (mut l, p, q) = loja("t011-desfazer");
    let g = |n: usize| ["7891000000014", "7891000000052", "7891000000106"][n];
    let base = |id, codigo, descricao| pend(id, codigo, descricao);
    gravar(
        &l,
        &[
            base("preparo", "QQ-1", "Correia"),
            Pend { gtin: g(0), ..base("simples", "SA-1", "Rolamento 6203") },
            base("de-outra", "QQ-1", "Rolamento 6204"),
            base("ja-ligado", "QQ-1", "Correia reforçada"),
            Pend { gtin: g(1), ..base("nova", "NV-1", "Bomba de água") },
            Pend { gtin: g(1), ..base("corrigida", "ERRADO-1", "Bomba dagua") },
            base("codigo-certo", "ERRADO-2", "Junta do cabeçote"),
            Pend { gtin: g(2), ..base("limpa", "ERRADO-3", "Retentor") },
            base("igual-1", "IR-1", "Coxim do motor"),
            Pend { nota: "101", ..base("igual-2", "IR-1", "Coxim do motor") },
            Pend { nota: "102", ..base("igual-3", "IR-1", "Coxim do motor") },
            Pend { documento: DOC_2, ..base("sem-fornecedor", "SF-1", "Pivô") },
            Pend { gtin: g(2), ..base("sem-codigo", "", "Bucha") },
            base("descarte", "BR-1", "Brinde caneta"),
        ],
    );
    ligar(&mut l, "preparo", &q);
    let liga = |id: &str, peca: &str| json!({ "id": id, "acao": "ligar", "produtoId": peca });
    let corrigida = json!({ "id": "corrigida", "acao": "nova", "corrigir": true, "nome": "Bomba d'água do motor",
                            "codigoFornecedor": "CERTO-1", "codigoBarras": "7891000000069", "unidade": "PC" });
    let limpa = json!({ "id": "limpa", "acao": "nova", "corrigir": true, "nome": "Retentor do volante",
                        "codigoFornecedor": "", "codigoBarras": "" });
    // (o pedido, a ação e o resultado do item, quantas pendências ele fecha)
    let casos = [
        (liga("simples", &p), "ligar", "ligado", 1),
        (liga("de-outra", &p), "ligar", "ligado", 1),
        (liga("ja-ligado", &q), "ligar", "ja_ligado", 1),
        (json!({ "id": "nova", "acao": "nova" }), "criar", "ligado", 1),
        (corrigida, "criar", "ligado", 1),
        (json!({ "id": "codigo-certo", "acao": "nova", "codigoFornecedor": "CERTO-2" }), "criar", "ligado", 1),
        (limpa, "criar", "sem_codigo", 1),
        (liga("igual-2", &p), "ligar", "ligado", 3),
        (liga("sem-fornecedor", &p), "ligar", "sem_fornecedor", 1),
        (liga("sem-codigo", &p), "ligar", "sem_codigo", 1),
        (json!({ "id": "descarte", "acao": "descartar", "motivo": "É brinde" }), "descartar", "descartada", 1),
    ];
    for (pedido, acao, resultado, pendencias) in casos {
        let id = pedido["id"].as_str().unwrap().to_string();
        let antes = foto(&l);
        let r = resolver(&mut l, pedido);
        let lote = lote_de(&r);
        assert_ne!(foto(&l), antes, "{id}: resolver muda algo");
        let itens = l.ok("xml_lote_itens", json!({ "lote": lote }));
        assert_eq!(itens.as_array().unwrap().len(), 1, "{id}: um item só: {itens}");
        let item = &itens[0];
        assert_eq!(
            (&item["pendenciaId"], &item["acao"], &item["resultado"]),
            (&json!(id), &json!(acao), &json!(resultado)),
            "{item}"
        );
        assert_eq!(item["produtoId"].as_str().unwrap_or_default(), r["produtoId"].as_str().unwrap(), "{id}: {item}");
        let feito = desfazer(&mut l, &lote);
        assert_eq!(mudancas(&antes, &foto(&l)), Vec::<String>::new(), "{id}: não voltou tudo");
        assert_eq!(
            (&feito["pendencias"], &feito["pecasApagadas"]),
            (&json!(pendencias), &json!(i64::from(acao == "criar"))),
            "{id}: {feito}"
        );
        let de_novo = desfazer(&mut l, &lote);
        assert_eq!(de_novo["jaDesfeito"], true, "{id}: {de_novo}");
    }
    // Desfeita, ela se resolve de novo, de outro jeito.
    let lote = ligar(&mut l, "nova", &q);
    assert_eq!(desfazer(&mut l, &lote)["pendencias"], 1);
}

#[test]
fn t011_a_peca_usada_depois_nao_se_desfaz_e_nada_muda() {
    let (mut l, p, q) = loja("t011-recusa");
    let compra = pend("comprada", "CP-1", "Rolamento 6205");
    gravar(
        &l,
        &[
            pend("vendida", "VD-1", "Rolamento 6203"),
            pend("alterada", "AL-1", "Bomba de óleo"),
            compra.clone(),
            pend("outra-1", "OT-1", "Correia do alternador"),
            pend("outra-2", "OT-2", "Correia do ar"),
        ],
    );
    let recusa = |l: &mut Loja, lote: &str, fim: &str| {
        let antes = foto_com_lotes(l);
        let m = l.erro("xml_lote_desfazer", json!({ "lote": lote }));
        assert!(m.starts_with("Não dá mais para desfazer: a peça \"") && m.ends_with(fim), "{m}");
        assert_eq!(foto_com_lotes(l), antes, "{fim}: a recusa não muda nada");
    };

    let lote = ligar(&mut l, "vendida", &p);
    l.abrir_caixa();
    l.vender(&[(&p, "1")], &[("dinheiro", "20")]);
    recusa(&mut l, &lote, "já foi vendida.");

    let r = resolver(&mut l, json!({ "id": "alterada", "acao": "nova" }));
    let mut ficha = l.ok("produto_abrir", json!({ "id": r["produtoId"] }));
    ficha["nome"] = json!("Bomba de óleo do motor");
    l.ok("produto_salvar", ficha);
    recusa(&mut l, &lote_de(&r), "já foi alterada depois.");

    // Duas pendências na mesma peça: a primeira só se desfaz depois da segunda.
    let primeira = ligar(&mut l, "outra-1", &q);
    let segunda = ligar(&mut l, "outra-2", &q);
    recusa(&mut l, &primeira, "já foi usada por outro lote.");
    desfazer(&mut l, &segunda);
    desfazer(&mut l, &primeira);

    let r = resolver(&mut l, json!({ "id": "comprada", "acao": "nova" }));
    comprar(&mut l, r["produtoId"].as_str().unwrap());
    recusa(&mut l, &lote_de(&r), "já entrou numa compra lançada.");
}

#[test]
fn t011_os_lotes_da_mesma_peca_se_desfazem_do_ultimo_para_o_primeiro() {
    let (mut l, p, q) = loja("t011-ordem");
    let com_barras = |gtin, x| Pend { gtin, ..x };
    gravar(
        &l,
        &[
            pend("sem-barras", "OD-1", "Rolamento 6203"),
            com_barras("7891000000014", pend("com-barras", "OD-2", "Rolamento 6204")),
            pend("preparo", "OD-3", "Correia"),
            pend("igual-1", "OD-3", "Correia lisa"),
            pend("igual-2", "OD-3", "Correia do ar"),
            pend("de-outra", "OD-3", "Correia em V"),
            pend("nova", "OD-4", "Bomba de água"),
            com_barras("7891000000052", pend("na-nova", "OD-5", "Bomba dagua")),
            pend("antes-da-mudanca", "OD-6", "Coxim do motor"),
            com_barras("7891000000069", pend("depois-da-mudanca", "OD-7", "Coxim do câmbio")),
        ],
    );
    // Faz os lotes em ordem e os desfaz de trás para a frente: cada um devolve tudo.
    let ida_e_volta = |l: &mut Loja, passos: &[(&str, &str)]| {
        let mut feitos = Vec::new();
        for (id, peca) in passos {
            let antes = foto(l);
            feitos.push((id, antes, ligar(l, id, peca)));
        }
        while let Some((id, antes, lote)) = feitos.pop() {
            let r = l.chamar("xml_lote_desfazer", json!({ "lote": lote }));
            assert_eq!(r["ok"], true, "{id}: {r}");
            assert_eq!(mudancas(&antes, &foto(l)), Vec::<String>::new(), "{id}: não voltou tudo");
        }
    };
    // Só o segundo dá o código de barras à peça: desfazê-lo mexe na data dela.
    ida_e_volta(&mut l, &[("sem-barras", &p), ("com-barras", &p)]);
    // O código já é da peça para os dois primeiros, e o terceiro o passa para a outra: a data da ligação muda na volta.
    ligar(&mut l, "preparo", &q);
    passar_para_ontem(&l);
    ida_e_volta(&mut l, &[("igual-1", &q), ("igual-2", &q), ("de-outra", &p)]);
    // A peça que o primeiro cadastrou.
    let antes = foto(&l);
    let r = resolver(&mut l, json!({ "id": "nova", "acao": "nova" }));
    passar_para_ontem(&l);
    ida_e_volta(&mut l, &[("na-nova", r["produtoId"].as_str().unwrap())]);
    assert_eq!(desfazer(&mut l, &lote_de(&r))["pecasApagadas"], 1);
    assert_eq!(mudancas(&antes, &foto(&l)), Vec::<String>::new());

    // Entre um lote e o outro, a peça mudou em outro computador: o primeiro continua sem poder ser desfeito.
    passar_para_ontem(&l);
    let primeiro = ligar(&mut l, "antes-da-mudanca", &p);
    l.executar(&format!("UPDATE produto SET marca = 'Outra', atualizado_em = '2026-12-02T10:00:00Z' WHERE id = '{p}'"));
    let segundo = ligar(&mut l, "depois-da-mudanca", &p);
    desfazer(&mut l, &segundo);
    let antes = foto_com_lotes(&l);
    let m = l.erro("xml_lote_desfazer", json!({ "lote": primeiro }));
    assert_eq!(m, "Não dá mais para desfazer: a peça \"Rolamento da roda\" já foi alterada depois.");
    assert_eq!(foto_com_lotes(&l), antes);
}

/// Lança a nota de exemplo com esta peça no primeiro item.
fn comprar(l: &mut Loja, peca: &str) {
    let caminho = l.pasta.join("nota-de-teste.xml");
    std::fs::write(&caminho, XML_COMPRA).unwrap();
    cnpj_da_nota_de_exemplo(l);
    let r = l.ok("compra_importar", json!({ "caminho": caminho.display().to_string() }));
    let id = r["compras"][0]["id"].clone();
    let c = l.ok("compra_abrir", json!({ "id": id }));
    let itens: Vec<Value> = c["itens"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, it)| match i {
            0 => json!({ "id": it["id"], "acao": "ligar", "produtoId": peca, "fator": "1" }),
            _ => json!({ "id": it["id"], "acao": "nova", "produtoId": "", "fator": "1" }),
        })
        .collect();
    l.ok(
        "compra_conferir_autorizacao",
        json!({ "id": id, "situacao": "autorizada", "protocolo": "135260000000001",
                "conferidoEm": "08/10/2026 11:00", "senha": SENHA_ANA }),
    );
    l.ok("compra_lancar", json!({ "id": id, "itens": itens }));
}

#[test]
fn t011_a_falha_no_meio_nao_grava_nada_e_a_mesma_operacao_vale_uma_vez() {
    let (mut l, p, _) = loja("t011-falha");
    gravar(&l, &[pend("a", "FM-1", "Bomba de água"), pend("b", "FM-2", "Bomba de óleo")]);
    let pedido = json!({ "id": "a", "acao": "nova", "chaveOperacao": "resolver-1" });
    // As duas últimas gravações: o registro do lote e a marca da operação.
    let antes = foto_com_lotes(&l);
    for gravacao in ["UPDATE OF antes_json ON xml_lote", "INSERT ON operacao_feita"] {
        l.executar(&format!("CREATE TRIGGER falha BEFORE {gravacao} BEGIN SELECT RAISE(ABORT, 'falha no fim'); END;"));
        l.erro("xml_pendencia_resolver", pedido.clone());
        assert_eq!(foto_com_lotes(&l), antes, "{gravacao}: nada pela metade");
        l.executar("DROP TRIGGER falha");
    }

    let primeira = l.chamar("xml_pendencia_resolver", pedido.clone());
    assert_eq!(primeira["ok"], true, "{primeira}");
    lote_de(&primeira["dados"]);
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let antes = foto_com_lotes(&l);
    let segunda = l.chamar("xml_pendencia_resolver", pedido);
    assert_eq!((&segunda["repetida"], &segunda["dados"]), (&json!(true), &primeira["dados"]), "{segunda}");
    assert_eq!(foto_com_lotes(&l), antes, "a mesma operação não cria outra peça nem outro lote");

    // Uma recusa do pedido também não deixa um lote vazio.
    for ruim in [
        json!({ "id": "a", "acao": "ligar", "produtoId": p }),
        json!({ "id": "b", "acao": "ligar", "produtoId": "" }),
        json!({ "id": "b", "acao": "ligar", "produtoId": "não existe" }),
        json!({ "id": "b", "acao": "" }),
        json!({ "id": "não existe", "acao": "nova" }),
    ] {
        l.erro("xml_pendencia_resolver", ruim.clone());
        assert_eq!(foto_com_lotes(&l), antes, "{ruim}");
    }
}

#[test]
fn t011_descartar_e_desfazer_o_descarte_pedem_o_gerente_e_ligar_nao() {
    let (mut l, p, _) = loja("t011-gerente");
    gravar(&l, &[pend("ligar", "GE-1", "Rolamento 6203"), pend("brinde", "GE-2", "Brinde caneta")]);
    l.usuario_caixa("Bia", "1111");
    l.entrar("Bia", "1111");
    let lote = ligar(&mut l, "ligar", &p);
    desfazer(&mut l, &lote);

    let antes = foto_com_lotes(&l);
    let sem_motivo = l.chamar("xml_pendencia_resolver", json!({ "id": "brinde", "acao": "descartar" }));
    assert_eq!(sem_motivo["campo"], "motivo", "o motivo vem antes da senha: {sem_motivo}");
    let descartar = json!({ "id": "brinde", "acao": "descartar", "motivo": "É brinde" });
    let r = l.chamar("xml_pendencia_resolver", descartar.clone());
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("gerente")), "{r}");
    assert_eq!(foto_com_lotes(&l), antes);
    let liberar = |l: &mut Loja, comando: &str, dados: &Value| {
        l.ok("gerente_liberar", json!({ "senha": SENHA_ANA, "comando": comando, "dados": dados }));
    };
    liberar(&mut l, "xml_pendencia_resolver", &descartar);
    let lote = json!({ "lote": lote_de(&resolver(&mut l, descartar)) });

    let antes = foto_com_lotes(&l);
    let r = l.chamar("xml_lote_desfazer", lote.clone());
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("gerente")), "{r}");
    assert_eq!(foto_com_lotes(&l), antes);
    liberar(&mut l, "xml_lote_desfazer", &lote);
    assert_eq!(l.ok("xml_lote_desfazer", lote)["pendencias"], 1);
    // A senha não fica no registro do lote nem na auditoria.
    for sql in [
        format!("SELECT COUNT(*) FROM xml_lote WHERE antes_json LIKE '%{SENHA_ANA}%'"),
        format!("SELECT COUNT(*) FROM auditoria WHERE detalhes LIKE '%{SENHA_ANA}%'"),
    ] {
        assert_eq!(l.numero(&sql), 0, "{sql}");
    }
}

#[test]
fn t011_os_lotes_de_um_item_nao_escondem_os_do_assistente() {
    let (mut l, p, _) = loja("t011-lista");
    let ids: Vec<(String, String)> = (0..30).map(|i| (format!("s{i:02}"), format!("LI-{i:02}"))).collect();
    let nomes: Vec<String> = (0..30).map(|i| format!("Item avulso {i:02}")).collect();
    let mut linhas = vec![pend("do-assistente", "AS-1", "Bomba de água")];
    linhas.extend(ids.iter().zip(&nomes).map(|((id, codigo), d)| pend(id, codigo, d)));
    gravar(&l, &linhas);
    let so_ela: Vec<&str> = ids.iter().map(|(id, _)| id.as_str()).collect();
    let impressao = l.ok("xml_triagem", json!({}))["impressao"].clone();
    let lote = l.ok("xml_lote_aplicar", json!({ "tipo": "novas", "impressao": impressao, "desmarcadas": so_ela }));
    let do_assistente = lote["loteId"].clone();
    let aviso = |l: &mut Loja| {
        let a = l.ok("avisos_do_dia", json!({}));
        a.as_array().unwrap().iter().find(|a| a["id"] == "xml_lote_feito").cloned()
    };
    let antes = aviso(&mut l).expect("o aviso do lote do assistente");

    // No segundo seguinte: os da pessoa são mais novos que o do assistente.
    l.executar("UPDATE xml_lote SET quando = '2026-12-01T08:00:00Z'");
    let mut sozinhos: Vec<String> = Vec::new();
    for (i, (id, _)) in ids.iter().enumerate() {
        let r = match i % 2 {
            0 => json!({ "id": id, "acao": "ligar", "produtoId": p }),
            _ => json!({ "id": id, "acao": "nova" }),
        };
        sozinhos.push(lote_de(&resolver(&mut l, r)));
    }
    assert_eq!(aviso(&mut l).as_ref(), Some(&antes), "o aviso do Início continua falando do lote do assistente");

    let lista = l.ok("xml_lote_listar", json!({}));
    let lista = lista.as_array().unwrap();
    assert_eq!((&lista[0]["id"], &lista[0]["sozinha"]), (&do_assistente, &json!(false)), "o do assistente em cima");
    let resto: BTreeSet<&str> = lista[1..].iter().map(|x| x["id"].as_str().unwrap()).collect();
    assert_eq!(resto, sozinhos.iter().map(String::as_str).collect(), "e nenhum dos outros falta");
    assert!(lista[1..].iter().all(|x| x["sozinha"] == true && x["itens"] == 1));
}

#[test]
fn t011_a_ligacao_desfeita_nao_volta_sozinha_ao_abrir_o_assistente() {
    let (mut l, p, q) = loja("t011-certeza");
    // A mesma peça e o mesmo código em outra nota: o assistente a ligaria sozinho. O que a pessoa fez e desfez decide se
    // ele ainda pode.
    let casos = [
        ("ligada", json!({ "acao": "ligar", "produtoId": p }), "escolha"),
        ("outra-peca", json!({ "acao": "nova", "codigoFornecedor": "CERTO-1" }), "escolha"),
        ("descartada", json!({ "acao": "descartar", "motivo": "É brinde" }), "certeza"),
    ];
    for (id, mut pedido, depois) in casos {
        let (preparo, igual) = (format!("{id}-preparo"), format!("{id}-igual"));
        gravar(&l, &[pend(&preparo, id, id)]);
        ligar(&mut l, &preparo, &p);
        gravar(&l, &[Pend { nota: "200", ..pend(id, id, id) }, Pend { nota: "201", ..pend(&igual, id, id) }]);
        assert_eq!((destino(&mut l, id), destino(&mut l, &igual)), ("certeza".into(), "certeza".into()), "{id}");
        pedido["id"] = json!(id);
        let lote = lote_de(&resolver(&mut l, pedido));
        desfazer(&mut l, &lote);
        assert_eq!((destino(&mut l, id), destino(&mut l, &igual)), (depois.into(), depois.into()), "{id}: desfeita");
    }
    // A que não tinha peça volta a ser o que era.
    gravar(&l, &[pend("sem-peca", "CZ-2", "Bomba de água")]);
    for pedido in
        [json!({ "id": "sem-peca", "acao": "nova" }), json!({ "id": "sem-peca", "acao": "ligar", "produtoId": q })]
    {
        let lote = lote_de(&resolver(&mut l, pedido));
        desfazer(&mut l, &lote);
        assert_eq!(destino(&mut l, "sem-peca"), "nova");
    }
}

#[test]
fn t011_o_item_da_compra_em_rascunho_volta_a_esperar_a_decisao() {
    let mut l = Loja::nova("t011-rascunho");
    cnpj_da_nota_de_exemplo(&l);
    // A nota traz o mesmo código em duas descrições: os dois itens esperam a decisão.
    let nota = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/pki/xml/acervo/exportacao/compras/nf503.xml")
        .display()
        .to_string();
    let r = l.ok("compra_importar", json!({ "caminhos": [nota] }));
    let compra = json!({ "id": r["compras"][0]["id"] });
    let sem_decisao = |l: &mut Loja| {
        let c = l.ok("compra_abrir", compra.clone());
        c["itens"].as_array().unwrap().iter().filter(|i| i["acao"] == "").count()
    };
    assert_eq!(sem_decisao(&mut l), 2);
    let antes = foto(&l);
    let pendencia = l.ok("xml_pendencias_listar", json!({}))[0]["id"].clone();
    let lote = lote_de(&resolver(&mut l, json!({ "id": pendencia, "acao": "nova" })));
    assert_eq!(sem_decisao(&mut l), 1, "a compra aberta já usa a peça nova");
    desfazer(&mut l, &lote);
    assert_eq!(sem_decisao(&mut l), 2);
    assert_eq!(mudancas(&antes, &foto(&l)), Vec::<String>::new());
}

// ------------------------------------------------------------------------------------------------ a busca

fn pagina(l: &mut Loja, pedido: Value) -> (Vec<String>, Value) {
    let r = l.ok("xml_pendencias_pagina", pedido);
    let ids = r["itens"].as_array().unwrap().iter().map(|i| i["pendenciaId"].as_str().unwrap().to_string()).collect();
    (ids, r["depoisDe"].clone())
}

/// Todas as páginas da busca, como a tela pede.
fn buscar(l: &mut Loja, texto: &str, quantidade: usize) -> Vec<String> {
    let (mut todos, mut depois) = (Vec::new(), Value::Null);
    loop {
        let (ids, d) = pagina(l, json!({ "busca": texto, "quantidade": quantidade, "depoisDe": depois }));
        assert!(!ids.is_empty() || (todos.is_empty() && d.is_null()), "{texto:?}: uma página vazia no fim");
        todos.extend(ids);
        if d.is_null() {
            return todos;
        }
        depois = d;
    }
}

#[test]
fn t011_a_busca_acha_pelo_que_a_linha_mostra() {
    let (mut l, _, _) = loja("t011-busca");
    let serra = |p| Pend { documento: DOC_2, fornecedor: "Serra Autopeças Ltda", ..p };
    gravar(
        &l,
        &[
            Pend { nota: "9431", gtin: "7891000000014", ..pend("pastilha", "FR-0142", "PASTILHA DE FREIO GOL 1.6") },
            serra(Pend { nota: "9432", ..pend("disco", "BD 4021", "Disco de freio ventilado") }),
            serra(Pend { nota: "77", ..pend("agua", "WAP30", "Bomba d'Água") }),
            Pend { fornecedor: "Peças São João", ..pend("oleo", "OL-16", "Óleo do motor") },
        ],
    );
    // O código de barras da caixa, que só está na lista dos códigos da nota.
    l.executar(
        "UPDATE xml_pendencia_identificacao SET gtins_json = '[{\"codigo\":\"17891000000059\",\"tipo\":\"tributavel\",\"origem\":\"cEANTrib\"}]'
          WHERE id = 'disco'",
    );
    let casos: &[(&str, &[&str])] = &[
        ("pastilha", &["pastilha"]),
        ("PASTÍLHA", &["pastilha"]),
        ("freio", &["disco", "pastilha"]),
        ("gol freio", &["pastilha"]),
        ("agua", &["agua"]),
        ("ÓLEO", &["oleo"]),
        ("oleo", &["oleo"]),
        ("sao joao", &["oleo"]),
        ("serra", &["agua", "disco"]),
        ("disco serra", &["disco"]),
        ("fr-0142", &["pastilha"]),
        ("fr0142", &["pastilha"]),
        ("FR 0142", &["pastilha"]),
        ("fr01", &["pastilha"]),
        ("bd4021", &["disco"]),
        ("bd 40", &["disco"]),
        ("9431", &["pastilha"]),
        ("NF 9431", &["pastilha"]),
        ("7891000000014", &["pastilha"]),
        ("789 1000 0000 14", &["pastilha"]),
        ("77888999000155", &["agua", "disco"]),
        ("77.888.999/0001-55", &["agua", "disco"]),
        ("17891000000059", &["disco"]),
        ("serra 7788", &["agua", "disco"]),
        // O documento só casa a partir de 4 números, e pelo começo.
        ("778", &[]),
        ("7788", &["agua", "disco"]),
        ("serra 778", &[]),
        ("8889990", &[]),
        // O "0001" de todo CNPJ não traz a lista inteira.
        ("0001", &["pastilha"]),
        ("1.6", &["pastilha"]),
        ("16", &["oleo"]),
        ("amortecedor", &[]),
        ("freio amortecedor", &[]),
        ("", &["agua", "disco", "oleo", "pastilha"]),
        ("  ", &["agua", "disco", "oleo", "pastilha"]),
        ("-", &["agua", "disco", "oleo", "pastilha"]),
    ];
    for (texto, esperado) in casos {
        let mut achadas = buscar(&mut l, texto, 200);
        achadas.sort();
        assert_eq!(&achadas, esperado, "{texto:?}");
    }
    // Com o monte e o fornecedor juntos.
    let (ids, _) = pagina(&mut l, json!({ "busca": "freio", "fornecedorDocumento": DOC_2, "destino": "nova" }));
    assert_eq!(ids, ["disco"]);
    let r = l.ok("xml_pendencias_pagina", json!({ "busca": "disco" }));
    assert_eq!(r["itens"][0]["fornecedorNome"], "Serra Autopeças Ltda", "a coluna Fornecedor: {r}");
}

/// 2.000 pendências: 1 em 7 é uma pastilha, e a última de todas (a mais velha) é a única "agulha".
fn muitas(l: &Loja) -> Vec<String> {
    let textos: Vec<[String; 4]> = (0..2000)
        .map(|i| {
            let nome = match i {
                1999 => "Agulha do carburador".to_string(),
                _ if i % 7 == 0 => format!("Pastilha de freio dianteira modelo {i:04}"),
                _ => format!("Peça comum do motor número {i:04}"),
            };
            [format!("p{i:04}"), format!("CD-{i:04}"), nome, format!("2026-12-{:02}T10:00:00Z", 30 - i / 100)]
        })
        .collect();
    let linhas: Vec<Pend> =
        textos.iter().map(|[id, codigo, nome, em]| Pend { criado_em: em, ..pend(id, codigo, nome) }).collect();
    gravar(l, &linhas);
    (0..1999).filter(|i| i % 7 == 0).map(|i| format!("p{i:04}")).collect()
}

#[test]
fn t011_a_busca_cobre_todas_e_a_continuacao_e_estavel() {
    let (mut l, p, _) = loja("t011-muitas");
    let pastilhas = muitas(&l);
    // A mais velha das 2.000 aparece na primeira página, e não há outra.
    let (ids, depois) = pagina(&mut l, json!({ "busca": "agulha", "quantidade": 20 }));
    assert_eq!((ids, depois), (vec!["p1999".to_string()], Value::Null));
    for quantidade in [1, 13, 143, 200, 286] {
        // 286 pastilhas em 2.000: 143 fecha a página bem na última.
        assert_eq!(buscar(&mut l, "pastilha", quantidade), pastilhas, "de {quantidade} em {quantidade}");
    }
    // Uma que sai e uma que entra no meio não fazem outra faltar nem repetir.
    let (primeira, depois) = pagina(&mut l, json!({ "busca": "pastilha", "quantidade": 100 }));
    ligar(&mut l, &primeira[99], &p);
    ligar(&mut l, &pastilhas[150], &p);
    let nova = "9999-12-31T10:00:00Z";
    gravar(&l, &[Pend { criado_em: nova, ..pend("chegou", "ZZ-1", "Pastilha que acabou de chegar") }]);
    let (segunda, fim) = pagina(&mut l, json!({ "busca": "pastilha", "quantidade": 200, "depoisDe": depois }));
    let mut esperado = pastilhas[100..].to_vec();
    esperado.retain(|x| *x != pastilhas[150]);
    assert_eq!((segunda, fim), (esperado, Value::Null));
    // Sem o texto, a página é a de sempre.
    let (todas, depois) = pagina(&mut l, json!({ "quantidade": 200 }));
    assert_eq!((todas.len(), depois.is_null()), (200, false));
}

/// Medida (`--ignored --nocapture`, em `--release`): a busca com 2.000 pendências, na meta de 160 ms.
#[test]
#[ignore = "medida: rodar à parte, com a máquina calma"]
fn t011_medir_a_busca_em_2000_pendencias() {
    let (mut l, _, _) = loja("t011-medir");
    muitas(&l);
    for texto in ["", "pastilha", "agulha", "peca comum", "cd-1999", "nada disso"] {
        let mut tempos: Vec<f64> = (0..21)
            .map(|_| {
                let t = std::time::Instant::now();
                pagina(&mut l, json!({ "busca": texto, "quantidade": 200 }));
                t.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        tempos.sort_by(f64::total_cmp);
        println!("busca {texto:?}: mediana {:.1} ms, pior {:.1} ms", tempos[10], tempos[20]);
    }
    println!("carga da máquina: {}", std::fs::read_to_string("/proc/loadavg").unwrap_or_default().trim());
}

/// Medida (`--ignored --nocapture`, em `--release`): a prévia de uma pasta com 2.000 arquivos, com o andamento.
#[test]
#[ignore = "medida: rodar à parte, com a máquina calma"]
fn t011_medir_a_leitura_de_2000_arquivos() {
    let mut l = Loja::nova("t011-medir-leitura");
    cnpj_da_nota_de_exemplo(&l);
    let acervo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras");
    let nota = std::fs::read(acervo.join("nf501.xml")).unwrap();
    let pasta = l.pasta.join("xml");
    std::fs::create_dir_all(&pasta).unwrap();
    for i in 0..2000 {
        std::fs::write(pasta.join(format!("{i:04}.xml")), &nota).unwrap();
    }
    let pedido = json!({ "arquivos": [pasta.display().to_string()] });
    let mut tempos: Vec<f64> = (0..11)
        .map(|_| {
            let t = std::time::Instant::now();
            l.ok("importar_previa", pedido.clone());
            t.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    tempos.sort_by(f64::total_cmp);
    println!("prévia de 2.000 arquivos: mediana {:.1} ms, pior {:.1} ms", tempos[5], tempos[10]);
    println!("carga da máquina: {}", std::fs::read_to_string("/proc/loadavg").unwrap_or_default().trim());
}
