//! 024 T119: as pendências de identificação resolvidas na aba da importação, pelos comandos que a aba usa. A mesma decisão
//! pela aba e pelo assistente deixa os mesmos dados, e o que a aba fez se desfaz pelo assistente (`02b` §9, prova 10).

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use rusqlite::params;
use serde_json::{json, Value};

const DOC: &str = "11222333000181";
const ONTEM: &str = "2026-12-01T09:00:00Z";

struct Pend<'a> {
    id: &'a str,
    codigo: &'a str,
    descricao: &'a str,
    gtin: &'a str,
    /// O GTIN tributável (cEANTrib), que pode vir sem o comercial.
    trib: &'a str,
    motivo: &'a str,
}

fn pend<'a>(id: &'a str, codigo: &'a str, descricao: &'a str) -> Pend<'a> {
    Pend { id, codigo, descricao, gtin: "", trib: "", motivo: "sem_vinculo" }
}

fn compactar(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
}

fn gravar(l: &Loja, fornecedor: &str, p: &Pend) {
    let mut gtins = Vec::new();
    if !p.gtin.is_empty() {
        gtins.push(json!({ "codigo": p.gtin, "tipo": "comercial", "origem": "cEAN" }));
    }
    if !p.trib.is_empty() {
        gtins.push(json!({ "codigo": p.trib, "tipo": "tributavel", "origem": "cEANTrib" }));
    }
    let gtins = Value::from(gtins);
    l.conexao()
        .execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, fornecedor_nome,
                    codigo_fornecedor, codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo,
                    candidatos_json, situacao, chave_nfe, numero_nfe, valor_unitario, quantidade, unidade, ncm, criado_em,
                    gtin_tributavel)
                 VALUES (?1, ?2, ?3, 'Distribuidora Exemplo', ?4, ?5, ?6, ?7, ?8, ?9, ?10, '[]', 'pendente', 'nota-1',
                    '9431', 1500, 2000, 'UN', '87083090', ?11, ?12)",
            params![
                p.id,
                DOC,
                fornecedor,
                p.codigo,
                compactar(p.codigo),
                p.gtin,
                gtins.to_string(),
                p.descricao,
                compactar(p.descricao),
                p.motivo,
                ONTEM,
                p.trib
            ],
        )
        .unwrap();
}

/// O cadastro inteiro, sem quem mudou nem quando, e com os números novos trocados: "novo" no lugar do id, e "#" no do código
/// da peça nova (a contagem dos códigos não volta quando a peça é desfeita), também como a busca o guarda: em minúsculas,
/// com e sem o hífen.
fn foto(l: &Loja, conhecidos: &[String]) -> Vec<String> {
    let fora = ["atualizado_em", "atualizado_por", "dispositivo", "lote_id", "resolvido_em", "criado_em"];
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
        let nomes: Vec<String> = s.column_names().iter().map(|n| n.to_string()).collect();
        let linhas: Vec<Vec<(String, String)>> = s
            .query_map([], |l| {
                Ok((0..nomes.len())
                    .filter(|i| !fora.contains(&nomes[*i].as_str()))
                    .map(|i| {
                        let mut valor = match l.get_ref(i).unwrap() {
                            rusqlite::types::ValueRef::Text(t) => String::from_utf8_lossy(t).to_string(),
                            outro => format!("{outro:?}"),
                        };
                        if valor.len() == 36 && valor.matches('-').count() == 4 && !conhecidos.contains(&valor) {
                            valor = "novo".into();
                        }
                        (nomes[i].clone(), valor)
                    })
                    .collect())
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for linha in linhas {
            let de = |nome: &str| linha.iter().find(|(n, _)| n == nome).map(|(_, v)| v.clone()).unwrap_or_default();
            let codigo = if t == "produto" && de("id") == "novo" { de("codigo") } else { String::new() };
            let trocar = |v: &str| {
                let eh_o_codigo = |p: &str| !p.is_empty() && !codigo.is_empty() && compactar(p) == compactar(&codigo);
                v.split(' ').map(|p| if eh_o_codigo(p) { "#" } else { p }).collect::<Vec<_>>().join(" ")
            };
            let campos: Vec<String> = linha.iter().map(|(n, v)| format!("{n}={}", trocar(v))).collect();
            v.push(format!("{t}: {}", campos.join(" | ")));
        }
    }
    v.sort();
    v
}

fn ids(l: &Loja) -> Vec<String> {
    let c = l.conexao();
    let mut v = Vec::new();
    let mut tabelas = c
        .prepare("SELECT m.name FROM sqlite_master m JOIN pragma_table_info(m.name) i WHERE m.type = 'table' AND i.name = 'id'")
        .unwrap();
    let tabelas: Vec<String> = tabelas.query_map([], |l| l.get(0)).unwrap().map(Result::unwrap).collect();
    for t in tabelas {
        let mut s = c.prepare(&format!("SELECT CAST(id AS TEXT) FROM \"{t}\"")).unwrap();
        v.extend(s.query_map([], |l| l.get::<_, Option<String>>(0)).unwrap().filter_map(Result::unwrap));
    }
    v
}

fn diferencas(aba: &[String], assistente: &[String]) -> Vec<String> {
    let so = |a: &[String], b: &[String], nome: &str| -> Vec<String> {
        a.iter().filter(|x| !b.contains(x)).map(|x| format!("{nome}: {x}")).collect()
    };
    [so(aba, assistente, "só pela aba"), so(assistente, aba, "só pelo assistente")].concat()
}

struct Cenario {
    l: Loja,
    fornecedor: String,
    pecas: Vec<String>,
}

fn cenario(nome: &str) -> Cenario {
    let mut l = Loja::nova(nome);
    let fornecedor = l.pessoa("fornecedor", "Distribuidora Exemplo");
    l.executar(&format!("UPDATE pessoa SET documento = '{DOC}' WHERE id = '{fornecedor}'"));
    let pecas = vec![l.peca("Rolamento da roda", "10", "20", "10"), l.peca("Correia dentada", "10", "20", "10")];
    l.executar(&format!("UPDATE estoque_movimento SET criado_em = '{ONTEM}'"));
    l.executar(&format!("UPDATE produto SET atualizado_em = '{ONTEM}'"));
    Cenario { l, fornecedor, pecas }
}

/// Troca a peça por uma que já nasce com o código original.
fn original(c: &mut Cenario, codigo: &str, peca: usize) {
    nascida_com(c, "codigoOriginal", codigo, peca);
}
fn nascida_com(c: &mut Cenario, campo: &str, valor: &str, peca: usize) {
    let mut f = c.l.ok("produto_novo", json!({}));
    f["nome"] = json!(format!("Pastilha dianteira {peca}"));
    f["custo"] = json!("10");
    f[campo] = json!(valor);
    c.pecas[peca] = c.l.ok("produto_salvar", f)["id"].as_str().unwrap().to_string();
    c.l.executar(&format!("UPDATE produto SET atualizado_em = '{ONTEM}'"));
}
/// A peça ganha mais um código de barras, mesmo que ele já seja de outra.
fn tambem_tem(c: &Cenario, gtin: &str, peca: usize) {
    c.l.executar(&format!(
        "INSERT INTO produto_gtin (id, produto_id, gtin, tipo, origem, ordem, criado_em)
              VALUES ('g-{peca}', '{}', '{gtin}', 'comercial', 'cEAN', 0, '{ONTEM}')",
        c.pecas[peca]
    ));
    rustinho_nucleo::produtos::atualizar_indice_busca(&c.l.conexao(), &c.pecas[peca]).unwrap();
}
/// O código do fornecedor já é da peça.
fn ligado(c: &Cenario, codigo: &str, peca: usize) {
    c.l.executar(&format!(
        "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator, atualizado_em)
              VALUES ('{}', '{}', '{codigo}', '{}', 1000, '{ONTEM}')",
        c.fornecedor,
        compactar(codigo),
        c.pecas[peca]
    ));
}
/// O que a aba manda ao cadastrar: o que o núcleo propôs, com o que a pessoa escreveu no lugar.
fn peca_nova(l: &mut Loja, id: &str, escrito: Value) -> Value {
    let vista = l.ok("xml_pendencia_abrir", json!({ "id": id }));
    let mut pedido = json!({ "id": id, "acao": "nova", "corrigir": true, "impressao": vista["impressao"] });
    for parte in [&vista["proposta"], &escrito] {
        for (k, v) in parte.as_object().unwrap() {
            pedido[k] = v.clone();
        }
    }
    pedido
}

fn triada(l: &mut Loja, id: &str) -> (Value, String) {
    let t = l.ok("xml_triagem", json!({}));
    let i = t["itens"].as_array().unwrap().iter().find(|i| i["pendenciaId"] == id).cloned();
    (i.unwrap_or_else(|| panic!("{id} fora da triagem: {t}")), t["impressao"].as_str().unwrap().to_string())
}

/// O que a pessoa decide, igual nos dois lugares.
enum Decisao {
    Ligar(usize),
    Nova,
    Descartar,
}

#[test]
fn t119_a_mesma_decisao_pela_aba_e_pelo_assistente_deixa_os_mesmos_dados() {
    let gtin = "7891000000014";
    const G2: &str = "7891000000052";
    let em_conflito = |c: &mut Cenario| {
        nascida_com(c, "codigoBarras", gtin, 1);
        let outra = c.l.peca("Pastilha traseira", "10", "20", "10");
        c.pecas.push(outra);
        c.l.executar(&format!("UPDATE estoque_movimento SET criado_em = '{ONTEM}'"));
        c.l.executar(&format!("UPDATE produto SET atualizado_em = '{ONTEM}'"));
        ligado(c, "FR-0142", 0);
    };
    let conflito = || Pend { gtin, ..pend("p", "FR-0142", "PAST FREIO GOL") };
    let barras_de_duas = |c: &mut Cenario| {
        nascida_com(c, "codigoBarras", gtin, 0);
        tambem_tem(c, gtin, 1);
    };
    type Preparo<'a> = Box<dyn Fn(&mut Cenario) + 'a>;
    let nada = || -> Preparo { Box::new(|_| {}) };
    let casos: Vec<(&str, Pend, Preparo, Decisao, &str)> = vec![
        ("nova-ligar", pend("p", "FR-0142", "PAST FREIO GOL"), nada(), Decisao::Ligar(0), "nova"),
        ("nova", Pend { gtin, ..pend("p", "FR-0142", "PAST FREIO GOL") }, nada(), Decisao::Nova, "nova"),
        ("grudado", pend("p", "FR-0142", "AB 123/4 - PASTILHA DE FREIO"), nada(), Decisao::Nova, "nova"),
        (
            "certeza",
            pend("p", "FR-0142", "PAST FREIO GOL"),
            Box::new(|c| ligado(c, "FR-0142", 0)),
            Decisao::Ligar(0),
            "certeza",
        ),
        (
            "original-ligar",
            pend("p", "CO-771", "PAST FREIO GOL"),
            Box::new(|c| original(c, "CO-771", 0)),
            Decisao::Ligar(0),
            "escolha",
        ),
        (
            "original-nova",
            pend("p", "CO-771", "PAST FREIO GOL"),
            Box::new(|c| original(c, "CO-771", 0)),
            Decisao::Nova,
            "escolha",
        ),
        (
            "ambiguo-ligar",
            pend("p", "CO-771", "PAST FREIO GOL"),
            Box::new(|c| {
                original(c, "CO-771", 0);
                original(c, "CO-771", 1);
            }),
            Decisao::Ligar(1),
            "escolha",
        ),
        (
            "ambiguo-nova",
            pend("p", "CO-771", "PAST FREIO GOL"),
            Box::new(|c| {
                original(c, "CO-771", 0);
                original(c, "CO-771", 1);
            }),
            Decisao::Nova,
            "escolha",
        ),
        (
            "repetido-ligar",
            Pend { motivo: "codigo_repetido", ..pend("p", "RP-55", "PAST FREIO GOL") },
            nada(),
            Decisao::Ligar(0),
            "escolha",
        ),
        (
            "repetido-nova",
            Pend { motivo: "codigo_repetido", ..pend("p", "RP-55", "PAST FREIO GOL") },
            nada(),
            Decisao::Nova,
            "escolha",
        ),
        // O código da nota é de uma peça, e o código de barras, de outra: a pessoa diz qual vale, ou nenhuma das duas.
        ("conflito-a-do-codigo", conflito(), Box::new(em_conflito), Decisao::Ligar(0), "escolha"),
        ("conflito-a-das-barras", conflito(), Box::new(em_conflito), Decisao::Ligar(1), "escolha"),
        ("conflito-outra-peca", conflito(), Box::new(em_conflito), Decisao::Ligar(2), "escolha"),
        ("conflito-nova", conflito(), Box::new(em_conflito), Decisao::Nova, "escolha"),
        // O código de barras da nota já é de duas peças: a nova não o ganha.
        ("barras-de-duas-ligar", conflito(), Box::new(barras_de_duas), Decisao::Ligar(1), "escolha"),
        ("barras-de-duas-nova", conflito(), Box::new(barras_de_duas), Decisao::Nova, "escolha"),
        ("mesma-descricao-ligar", pend("p", "MD-55", "CORREIA DENTADA"), nada(), Decisao::Ligar(1), "escolha"),
        ("mesma-descricao-nova", pend("p", "MD-55", "CORREIA DENTADA"), nada(), Decisao::Nova, "escolha"),
        (
            "fraco-nova",
            Pend { motivo: "codigo_fraco_sem_gtin", ..pend("p", "7", "PAST FREIO GOL") },
            nada(),
            Decisao::Nova,
            "escolha",
        ),
        ("descartar", pend("p", "BR-1", "BRINDE CANETA"), nada(), Decisao::Descartar, "nova"),
        // Os GTINs da nota em outros formatos: só o tributável, ou o comercial ou o tributável já de outra peça. Pelos dois
        // caminhos, a peça ganha o mesmo código de barras, e nenhum código de outra peça. (Com o comercial de outra peça, o
        // assistente só liga: cadastrar mesmo assim, só pela aba, fica em t119_o_codigo_de_barras_da_peca_e_o_que_estava_no_campo.)
        (
            "so-tributavel-nova",
            Pend { trib: G2, ..pend("p", "FR-0142", "PAST FREIO GOL") },
            nada(),
            Decisao::Nova,
            "nova",
        ),
        (
            "comercial-de-outra-certeza",
            Pend { gtin, trib: G2, ..pend("p", "FR-0142", "PAST FREIO GOL") },
            Box::new(move |c| nascida_com(c, "codigoBarras", gtin, 0)),
            Decisao::Ligar(0),
            "certeza",
        ),
        (
            "conflito-nova-com-tributavel",
            Pend { gtin, trib: G2, ..pend("p", "FR-0142", "PAST FREIO GOL") },
            Box::new(em_conflito),
            Decisao::Nova,
            "escolha",
        ),
        // O comercial já é de duas peças e o tributável de nenhuma: o campo vem vazio, e a aba grava como o assistente.
        (
            "barras-de-duas-nova-com-tributavel",
            Pend { gtin, trib: G2, ..pend("p", "FR-0142", "PAST FREIO GOL") },
            Box::new(barras_de_duas),
            Decisao::Nova,
            "escolha",
        ),
    ];
    let mut problemas = Vec::new();
    for (nome, p, preparo, decisao, destino) in casos {
        let mut c = cenario(&format!("t119-{nome}"));
        preparo(&mut c);
        gravar(&c.l, &c.fornecedor, &p);
        let conhecidos = ids(&c.l);
        let antes = foto(&c.l, &conhecidos);
        let donos_antes = donos(&c.l);
        let (t, impressao) = triada(&mut c.l, "p");
        assert_eq!(t["destino"], destino, "{nome}: {t}");
        let tipo = if destino == "nova" { "novas" } else { "escolhas" };
        let (lote, mut uma) = match decisao {
            Decisao::Ligar(n) => {
                let peca = c.pecas[n].clone();
                (
                    json!({ "tipo": tipo, "impressao": impressao, "ligacoes": { "p": peca } }),
                    json!({ "id": "p", "acao": "ligar", "produtoId": peca }),
                )
            }
            Decisao::Nova => (
                json!({ "tipo": tipo, "impressao": impressao, "novas": if tipo == "novas" { json!([]) } else { json!(["p"]) } }),
                json!({ "id": "p", "acao": "nova" }),
            ),
            Decisao::Descartar => (
                json!({ "tipo": tipo, "impressao": impressao, "descartes": ["p"] }),
                json!({ "id": "p", "acao": "descartar", "motivo": "Não é peça de revenda" }),
            ),
        };
        let lote = if destino == "certeza" { json!({ "tipo": "certezas", "impressao": impressao }) } else { lote };
        let feito = c.l.ok("xml_lote_aplicar", lote);
        problemas
            .extend(em_duas(&donos_antes, &donos(&c.l)).into_iter().map(|e| format!("== {nome}, assistente: {e}")));
        let assistente = foto(&c.l, &conhecidos);
        c.l.ok("xml_lote_desfazer", json!({ "lote": feito["loteId"] }));
        assert_eq!(
            diferencas(&antes, &foto(&c.l, &conhecidos)),
            Vec::<String>::new(),
            "{nome}: o desfazer do assistente"
        );
        // A aba manda o que o núcleo deu ao abrir: a impressão e, na peça nova, a proposta.
        let vista = c.l.chamar("xml_pendencia_abrir", json!({ "id": "p" }))["dados"].clone();
        if vista.is_object() {
            uma["impressao"] = vista["impressao"].clone();
            if uma["acao"] == "nova" {
                uma["corrigir"] = json!(true);
                for (k, v) in vista["proposta"].as_object().unwrap() {
                    uma[k] = v.clone();
                }
            }
        }
        let feito = c.l.ok("xml_pendencia_resolver", uma);
        problemas.extend(em_duas(&donos_antes, &donos(&c.l)).into_iter().map(|e| format!("== {nome}, aba: {e}")));
        let d = diferencas(&foto(&c.l, &conhecidos), &assistente);
        if !d.is_empty() {
            problemas.push(format!("== {nome}\n{}", d.join("\n")));
        }
        c.l.ok("xml_lote_desfazer", json!({ "lote": feito["loteId"] }));
        let d = diferencas(&foto(&c.l, &conhecidos), &antes);
        if !d.is_empty() {
            problemas.push(format!("== {nome}, desfazer\n{}", d.join("\n")));
        }
    }
    assert!(problemas.is_empty(), "{}", problemas.join("\n"));
}

/// De que peças é cada código: o código de barras e os GTINs.
fn donos(l: &Loja) -> std::collections::BTreeMap<String, std::collections::BTreeSet<String>> {
    let c = l.conexao();
    let mut s = c
        .prepare(
            "SELECT codigo_barras, id FROM produto WHERE codigo_barras <> ''
             UNION SELECT gtin, produto_id FROM produto_gtin",
        )
        .unwrap();
    let mut m: std::collections::BTreeMap<String, std::collections::BTreeSet<String>> = Default::default();
    for (codigo, id) in
        s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).unwrap().map(Result::unwrap)
    {
        m.entry(codigo).or_default().insert(id);
    }
    m
}
/// Os códigos que passaram a ser de mais de uma peça (os que já eram de duas, de antes, não contam se ninguém os ganhou).
fn em_duas(
    antes: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
    depois: &std::collections::BTreeMap<String, std::collections::BTreeSet<String>>,
) -> Vec<String> {
    depois
        .iter()
        .filter(|(codigo, pecas)| pecas.len() > 1 && antes.get(*codigo).is_none_or(|a| !pecas.is_subset(a)))
        .map(|(codigo, pecas)| format!("o código {codigo} ficou em {} peças", pecas.len()))
        .collect()
}

/// A foto e os registros de lote, com tudo o que uma gravação deixaria.
fn tudo(l: &Loja) -> (Vec<String>, i64, i64) {
    let conhecidos = ids(l);
    let quantos = |t: &str| l.numero(&format!("SELECT COUNT(*) FROM {t}"));
    (foto(l, &conhecidos), quantos("xml_lote"), quantos("auditoria"))
}

/// Prova `02b`-10: o que a aba fez aparece no assistente, marcado como de um item só, e se desfaz por lá.
#[test]
fn t119_o_que_a_aba_fez_se_desfaz_pelo_assistente() {
    let mut c = cenario("t119-desfazer");
    for (id, codigo, descricao) in
        [("a", "FR-0142", "PAST FREIO GOL"), ("b", "FR-0150", "PAST FREIO PALIO"), ("c", "BR-1", "BRINDE")]
    {
        gravar(&c.l, &c.fornecedor, &pend(id, codigo, descricao));
    }
    let conhecidos = ids(&c.l);
    let antes = foto(&c.l, &conhecidos);
    let abrir = |l: &mut Loja, id: &str| l.ok("xml_pendencia_abrir", json!({ "id": id }));
    let mut lotes = Vec::new();
    for (id, decisao) in [
        ("a", json!({ "acao": "ligar", "produtoId": c.pecas[0] })),
        ("b", json!({ "acao": "nova", "corrigir": true })),
        ("c", json!({ "acao": "descartar", "motivo": "É brinde" })),
    ] {
        let vista = abrir(&mut c.l, id);
        let mut pedido = json!({ "id": id, "impressao": vista["impressao"] });
        for parte in [&decisao, if id == "b" { &vista["proposta"] } else { &Value::Null }] {
            for (k, v) in parte.as_object().into_iter().flatten() {
                pedido[k] = v.clone();
            }
        }
        lotes.push(c.l.ok("xml_pendencia_resolver", pedido)["loteId"].as_str().unwrap().to_string());
        assert_eq!(abrir(&mut c.l, id), Value::Null, "{id} não espera mais");
    }
    let listados = c.l.ok("xml_lote_listar", json!({}));
    let texto = listados.to_string();
    for lote in &lotes {
        assert!(texto.contains(lote.as_str()), "o assistente não mostra {lote}: {listados}");
    }
    assert_eq!(texto.matches("\"sozinha\":true").count(), 3, "{listados}");
    for lote in lotes.iter().rev() {
        c.l.ok("xml_lote_desfazer", json!({ "lote": lote }));
    }
    assert_eq!(diferencas(&foto(&c.l, &conhecidos), &antes), Vec::<String>::new());
    assert_ne!(abrir(&mut c.l, "a"), Value::Null, "a pendência voltou a esperar");
}

/// O cadastro mudou entre a pessoa abrir e decidir: nada é gravado. Conferida de novo, a decisão vale.
#[test]
fn t119_a_decisao_sobre_cadastros_que_mudaram_nao_grava_nada() {
    let mut c = cenario("t119-mudou");
    gravar(&c.l, &c.fornecedor, &pend("p", "CO-771", "PAST FREIO GOL"));
    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    assert_eq!((&vista["destino"], &vista["candidatos"]), (&json!("nova"), &json!([])), "{vista}");
    original(&mut c, "CO-771", 0);
    let antes = tudo(&c.l);
    let pedido = |impressao: &Value| json!({ "id": "p", "acao": "nova", "impressao": impressao });
    let r = c.l.chamar("xml_pendencia_resolver", pedido(&vista["impressao"]));
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("impressao")), "{r}");
    assert_eq!(tudo(&c.l), antes);
    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    assert_eq!((&vista["destino"], &vista["candidatos"][0]["id"]), (&json!("escolha"), &json!(c.pecas[0])), "{vista}");
    assert_eq!(vista["motivo"], "codigo_original", "{vista}");
    c.l.ok("xml_pendencia_resolver", pedido(&vista["impressao"]));
}

/// Outro caixa resolveu no meio: a segunda decisão é recusada e não muda nada, e abrir diz que ela não espera mais.
#[test]
fn t119_a_pendencia_ja_resolvida_nao_e_gravada_duas_vezes() {
    let mut c = cenario("t119-ja-resolvida");
    gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    c.l.ok("xml_pendencia_resolver", json!({ "id": "p", "acao": "ligar", "produtoId": c.pecas[0] }));
    let antes = tudo(&c.l);
    for decisao in [
        json!({ "id": "p", "acao": "ligar", "produtoId": c.pecas[1], "impressao": vista["impressao"] }),
        json!({ "id": "p", "acao": "nova", "impressao": vista["impressao"] }),
        json!({ "id": "p", "acao": "descartar", "motivo": "É brinde" }),
    ] {
        let r = c.l.chamar("xml_pendencia_resolver", decisao);
        assert_eq!((&r["ok"], r.get("campo").and_then(Value::as_str).unwrap_or("")), (&json!(false), ""), "{r}");
        assert_eq!(tudo(&c.l), antes);
    }
    assert_eq!(c.l.ok("xml_pendencia_abrir", json!({ "id": "p" })), Value::Null);
    assert_eq!(c.l.ok("xml_pendencia_abrir", json!({ "id": "não existe" })), Value::Null);
}

/// O que a tela mostra para cadastrar, devolvido sem mexer, não é correção: todos os códigos de barras do XML entram na peça,
/// como pelo assistente. Corrigido, só fica o que a pessoa escreveu.
#[test]
fn t119_a_proposta_devolvida_sem_mexer_nao_e_correcao() {
    let mut c = cenario("t119-proposta");
    let p = Pend { gtin: "7891000000014", ..pend("p", "FR-0142", "AB 123/4 - PASTILHA DE FREIO") };
    gravar(&c.l, &c.fornecedor, &p);
    c.l.executar(
        "UPDATE xml_pendencia_identificacao SET unidade = 'PECA', gtins_json =
            '[{\"codigo\":\"7891000000014\",\"tipo\":\"comercial\",\"origem\":\"cEAN\"},
              {\"codigo\":\"17891000000011\",\"tipo\":\"tributavel\",\"origem\":\"cEANTrib\"}]'",
    );
    let conhecidos = ids(&c.l);
    let gtins = |f: &[String]| f.iter().filter(|x| x.starts_with("produto_gtin")).count();
    let (_, impressao) = triada(&mut c.l, "p");
    let feito = c.l.ok("xml_lote_aplicar", json!({ "tipo": "novas", "impressao": impressao, "novas": [] }));
    let assistente = foto(&c.l, &conhecidos);
    assert_eq!(gtins(&assistente), 2, "{assistente:?}");
    c.l.ok("xml_lote_desfazer", json!({ "lote": feito["loteId"] }));

    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    let proposta = json!({ "nome": "PASTILHA DE FREIO", "codigoFornecedor": "FR-0142", "codigoBarras": "7891000000014", "unidade": "PC" });
    assert_eq!(vista["proposta"], proposta, "{vista}");
    let mut pedido = json!({ "id": "p", "acao": "nova", "corrigir": true });
    for (k, v) in vista["proposta"].as_object().unwrap() {
        pedido[k] = v.clone();
    }
    let feito = c.l.ok("xml_pendencia_resolver", pedido.clone());
    assert_eq!(diferencas(&foto(&c.l, &conhecidos), &assistente), Vec::<String>::new());
    c.l.ok("xml_lote_desfazer", json!({ "lote": feito["loteId"] }));

    pedido["codigoBarras"] = json!("7891000000052");
    c.l.ok("xml_pendencia_resolver", pedido);
    let corrigida = foto(&c.l, &conhecidos);
    assert!(corrigida.iter().any(|x| x.contains("codigo_barras=7891000000052")), "{corrigida:?}");
    assert!(!corrigida.iter().any(|x| x.starts_with("produto_gtin") && x.contains("7891000000014")), "{corrigida:?}");
}

/// O código que a pessoa escreveu para a peça nova já é de outra: ela sabe disso no próprio campo, e nada é gravado. Com outro
/// código, a peça entra ligada a ele.
#[test]
fn t119_o_codigo_escrito_que_ja_e_de_outra_peca_e_recusado_no_campo() {
    let mut c = cenario("t119-codigo-escrito");
    gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
    ligado(&c, "DP-1", 0);
    let mut pedido = peca_nova(&mut c.l, "p", json!({ "codigoFornecedor": "DP-1" }));
    let antes = tudo(&c.l);
    let r = c.l.chamar("xml_pendencia_resolver", pedido.clone());
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("codigoFornecedor")), "{r}");
    assert_eq!(tudo(&c.l), antes);
    pedido["codigoFornecedor"] = json!("DP-2");
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    assert_eq!(feito["ligacao"], "ligado", "{feito}");
    let de = |codigo: &str| -> String {
        let sql = "SELECT produto_id FROM produto_fornecedor WHERE codigo_compacto = ?1";
        c.l.conexao().query_row(sql, [codigo], |l| l.get(0)).unwrap()
    };
    assert_eq!((de("dp1"), de("dp2")), (c.pecas[0].clone(), feito["produtoId"].as_str().unwrap().to_string()));
}

/// O código de barras que a pessoa escreveu já é de outra peça, com letras, noutra grafia, com o dígito que não confere ou em
/// duas peças: ela sabe disso no campo, e nada é gravado. Outro código entra como foi escrito.
#[test]
fn t119_o_codigo_de_barras_escrito_nunca_some() {
    for (nome, de_outra, escrito) in [
        ("letras", "ABC-12345", "ABC-12345"),
        ("outra-grafia", "ABC-12345", "abc12345"),
        ("digito", "7891000000015", "7891000000015"),
        ("gtin", "7891000000014", "7891000000014"),
        ("de-duas", "7891000000014", "7891000000014"),
    ] {
        let mut c = cenario(&format!("t119-barras-{nome}"));
        nascida_com(&mut c, "codigoBarras", de_outra, 0);
        if nome == "de-duas" {
            tambem_tem(&c, de_outra, 1);
        }
        gravar(&c.l, &c.fornecedor, &Pend { gtin: "7891000000052", ..pend("p", "FR-0142", "PAST FREIO GOL") });
        let mut pedido = peca_nova(&mut c.l, "p", json!({ "codigoBarras": escrito }));
        let antes = tudo(&c.l);
        let r = c.l.chamar("xml_pendencia_resolver", pedido.clone());
        assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("codigoBarras")), "{nome}: {r}");
        assert_eq!(r["erro"], "Este código de barras já é da peça \"Pastilha dianteira 0\".", "{nome}");
        assert_eq!(tudo(&c.l), antes, "{nome}");
        pedido["codigoBarras"] = json!("XYZ-9");
        let feito = c.l.ok("xml_pendencia_resolver", pedido);
        let ficha = c.l.ok("produto_abrir", json!({ "id": feito["produtoId"] }));
        assert_eq!(ficha["codigoBarras"], "XYZ-9", "{nome}: {ficha}");
    }
}

/// O código de barras da nota que já é de outras peças não é proposto: a pessoa não vê um código que a peça não vai ter.
#[test]
fn t119_o_codigo_de_barras_de_outras_pecas_nao_e_proposto() {
    let mut c = cenario("t119-barras-propostas");
    let gtin = "7891000000014";
    gravar(&c.l, &c.fornecedor, &Pend { gtin, ..pend("p", "FR-0142", "PAST FREIO GOL") });
    let proposto =
        |c: &mut Cenario| c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }))["proposta"]["codigoBarras"].clone();
    assert_eq!(proposto(&mut c), gtin);
    nascida_com(&mut c, "codigoBarras", gtin, 0);
    assert_eq!(proposto(&mut c), "", "de uma");
    tambem_tem(&c, gtin, 1);
    assert_eq!(proposto(&mut c), "", "de duas");
}

/// A unidade que a pessoa escreveu vale como na ficha da peça ou é recusada no campo: nunca vira outra sem ela saber.
#[test]
fn t119_a_unidade_escrita_nunca_vira_outra() {
    let mut c = cenario("t119-unidade");
    gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
    for escrita in ["CX 2", ""] {
        let pedido = peca_nova(&mut c.l, "p", json!({ "unidade": escrita }));
        let antes = tudo(&c.l);
        let r = c.l.chamar("xml_pendencia_resolver", pedido);
        assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("unidade")), "{escrita:?}: {r}");
        assert_eq!(tudo(&c.l), antes, "{escrita:?}");
    }
    let pedido = peca_nova(&mut c.l, "p", json!({ "unidade": "peca" }));
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    assert_eq!(c.l.ok("produto_abrir", json!({ "id": feito["produtoId"] }))["unidade"], "PECA");
}

/// O código que passa de uma peça para outra: a resposta diz de qual ele saiu. O que só entrou, não tinha de quem sair.
#[test]
fn t119_a_resposta_diz_de_que_peca_o_codigo_saiu() {
    let mut c = cenario("t119-saiu-de");
    for (id, codigo) in [("a", "FR-0142"), ("b", "FR-0150"), ("c", "FR-0160")] {
        gravar(&c.l, &c.fornecedor, &pend(id, codigo, &format!("PAST FREIO {codigo}")));
    }
    ligado(&c, "FR-0142", 0);
    ligado(&c, "FR-0160", 1);
    for (id, ligacao, saiu_de) in
        [("a", "ligado", json!("Rolamento da roda")), ("b", "ligado", Value::Null), ("c", "ja_ligado", Value::Null)]
    {
        let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": id }));
        let pedido = json!({ "id": id, "acao": "ligar", "produtoId": c.pecas[1], "impressao": vista["impressao"] });
        let feito = c.l.ok("xml_pendencia_resolver", pedido);
        assert_eq!((&feito["ligacao"], &feito["saiuDe"]), (&json!(ligacao), &saiu_de), "{id}: {feito}");
    }
}

/// Sem fornecedor no cadastro não há a quem ligar o código que a pessoa escreveu, e a resposta diz isso.
#[test]
fn t119_sem_fornecedor_a_resposta_diz_que_o_codigo_nao_foi_ligado() {
    let mut c = cenario("t119-sem-fornecedor");
    gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
    c.l.executar("UPDATE xml_pendencia_identificacao SET fornecedor_id = NULL, fornecedor_documento = ''");
    let pedido = peca_nova(&mut c.l, "p", json!({ "codigoFornecedor": "FR-9" }));
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    assert_eq!(feito["ligacao"], "sem_fornecedor", "{feito}");
}

/// A página diz quantas a pessoa resolve e quantas são do gerente, e a que está em disputa se abre como dele.
#[test]
fn t119_a_pagina_conta_as_da_pessoa_e_as_do_gerente() {
    let mut c = cenario("t119-contas");
    for (id, codigo, descricao) in
        [("a", "FR-0142", "PAST FREIO GOL"), ("b", "FR-0150", "PAST FREIO PALIO"), ("d", "DP-1", "COXIM")]
    {
        gravar(&c.l, &c.fornecedor, &pend(id, codigo, descricao));
    }
    c.l.executar(&format!(
        "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator, atualizado_em)
              VALUES ('{0}', 'dp1', 'DP-1', '{1}', 1000, '{ONTEM}');
         INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)
              VALUES ('produto_fornecedor', json_array('{0}', 'dp1'), '', '', 'x', '',
                      json_object('produto_id', '{2}', 'fator', 1000));",
        c.fornecedor, c.pecas[0], c.pecas[1]
    ));
    for pedido in [json!({}), json!({ "busca": "palio" }), json!({ "quantidade": 1 })] {
        let r = c.l.ok("xml_pendencias_pagina", pedido);
        assert_eq!((&r["total"], &r["comGerente"]), (&json!(2), &json!(1)), "{r}");
    }
    assert_eq!(c.l.ok("xml_pendencia_abrir", json!({ "id": "d" }))["destino"], "gerente");
}

/// Os nomes lidos logo depois de `antes` (ex.: `aberta.`), no texto do QML.
fn lidos(texto: &str, antes: &str) -> std::collections::BTreeSet<String> {
    texto
        .match_indices(antes)
        .filter(|(i, _)| {
            !texto[..*i].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') || antes.contains("dados")
        })
        .map(|(i, _)| texto[i + antes.len()..].chars().take_while(|c| c.is_alphanumeric()).collect::<String>())
        .filter(|n| !n.is_empty())
        .collect()
}

/// Todo campo que a aba lê existe na resposta de verdade do núcleo: um nome errado mostraria vazio sem avisar ninguém.
#[test]
fn t119_todo_campo_que_a_tela_le_existe_na_resposta() {
    let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("app/qml");
    let ler = |nome: &str| std::fs::read_to_string(raiz.join(nome)).unwrap().replace("aba.aberta", "aberta");
    let (aba, descarte, candidata) =
        (ler("PendenciasDaImportacao.qml"), ler("DescartarPendencia.qml"), ler("LinhaCandidata.qml"));
    let mut c = cenario("t119-campos");
    original(&mut c, "CO-771", 0);
    gravar(&c.l, &c.fornecedor, &pend("p", "CO-771", "PAST FREIO GOL"));
    // A resposta com tudo: a do código que passa de uma peça para outra.
    gravar(&c.l, &c.fornecedor, &pend("q", "DP-1", "COXIM"));
    ligado(&c, "DP-1", 1);
    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "q" }));
    let pedido = json!({ "id": "q", "acao": "ligar", "produtoId": c.pecas[0], "impressao": vista["impressao"] });
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    let pagina = c.l.ok("xml_pendencias_pagina", json!({}));
    let aberta = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    let i = aba.find("function _pagina").unwrap();
    let da_pagina = &aba[i..i + aba[i..].find("\n    }").unwrap()];
    let i = aba.find("nomesDosCampos: [").unwrap();
    let propostos = aba[i..i + aba[i..].find(']').unwrap()].split('"').skip(1).step_by(2).map(String::from).collect();
    for (onde, nomes, resposta, ao_menos) in [
        ("a página", lidos(da_pagina, "r.dados."), &pagina, 4),
        ("a linha", lidos(da_pagina, "p."), &pagina["itens"][0], 6),
        ("a pendência", lidos(&aba, "aberta."), &aberta, 9),
        ("a proposta", propostos, &aberta["proposta"], 4),
        ("o descarte", lidos(&descarte.replace("descarte.pendencia", "pendencia"), "pendencia."), &aberta, 3),
        ("a candidata", lidos(&candidata.replace("linhaCandidata.peca", "peca"), "peca."), &aberta["candidatos"][0], 3),
        ("o resultado", lidos(&aba, "feito."), &feito, 2),
    ] {
        assert!(nomes.len() >= ao_menos, "{onde}: a leitura do QML achou poucos campos: {nomes:?}");
        let faltam: Vec<&String> = nomes.iter().filter(|n| resposta.get(n.as_str()).is_none()).collect();
        assert!(faltam.is_empty(), "{onde}: o núcleo não devolve {faltam:?}: {resposta}");
    }
}

/// Os códigos de barras da nota: o comercial (cEAN) e o tributável (cEANTrib), cada um podendo faltar ("SEM GTIN").
fn na_nota(c: &Cenario, id: &str, comercial: &str, tributavel: &str) {
    let mut gtins = Vec::new();
    if !comercial.is_empty() {
        gtins.push(json!({ "codigo": comercial, "tipo": "comercial", "origem": "cEAN" }));
    }
    if !tributavel.is_empty() {
        gtins.push(json!({ "codigo": tributavel, "tipo": "tributavel", "origem": "cEANTrib" }));
    }
    c.l.conexao()
        .execute(
            "UPDATE xml_pendencia_identificacao SET gtin_comercial = ?2, gtin_tributavel = ?3, gtins_json = ?4 WHERE id = ?1",
            params![id, comercial, tributavel, Value::from(gtins).to_string()],
        )
        .unwrap();
}

/// A nota traz só o GTIN tributável (cEAN "SEM GTIN"): a tela o propõe; quem o apaga cadastra a peça sem código de barras.
#[test]
fn t119_o_codigo_de_barras_apagado_nao_volta() {
    let mut c = cenario("t119-barras-apagado");
    gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
    c.l.executar(
        "UPDATE xml_pendencia_identificacao SET gtin_tributavel = '7891000000014', gtins_json =
            '[{\"codigo\":\"7891000000014\",\"tipo\":\"tributavel\",\"origem\":\"cEANTrib\"}]'",
    );
    let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
    assert_eq!(vista["proposta"]["codigoBarras"], "7891000000014", "a tela mostra o código");
    let pedido = peca_nova(&mut c.l, "p", json!({ "codigoBarras": "" }));
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    let ficha = c.l.ok("produto_abrir", json!({ "id": feito["produtoId"] }));
    assert_eq!(ficha["codigoBarras"], "", "o que ela apagou voltou sozinho: {ficha}");
}

/// Em todo formato de nota, o código de barras da peça nova é o que estava no campo quando a pessoa cadastrou: o proposto que
/// ela deixou, nenhum se ela o apagou, ou o que ela escreveu. Apagado ou trocado, nenhum código da nota entra por trás.
#[test]
fn t119_o_codigo_de_barras_da_peca_e_o_que_estava_no_campo() {
    const G1: &str = "7891000000014";
    const G2: &str = "7891000000052";
    let mut erros = Vec::new();
    let mut apagados = 0;
    for (nota, comercial, tributavel, de_outra) in [
        ("so-comercial", G1, "", ""),
        ("so-tributavel", "", G2, ""),
        ("os-dois", G1, G2, ""),
        ("comercial-de-outra", G1, G2, G1),
        ("tributavel-de-outra", G1, G2, G2),
        ("so-tributavel-de-outra", "", G2, G2),
    ] {
        for gesto in ["deixou", "apagou", "trocou"] {
            let caso = format!("{nota}, {gesto}");
            let mut c = cenario(&format!("t119-campo-{nota}-{gesto}"));
            if !de_outra.is_empty() {
                nascida_com(&mut c, "codigoBarras", de_outra, 0);
            }
            gravar(&c.l, &c.fornecedor, &pend("p", "FR-0142", "PAST FREIO GOL"));
            na_nota(&c, "p", comercial, tributavel);
            let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
            if gesto == "apagou" && vista["proposta"]["codigoBarras"] == "" {
                // Nada proposto: o campo já vem vazio, e apagar é deixar.
                continue;
            }
            apagados += usize::from(gesto == "apagou");
            let no_campo = match gesto {
                "deixou" => vista["proposta"]["codigoBarras"].as_str().unwrap().to_string(),
                "apagou" => String::new(),
                _ => "XYZ-9".to_string(),
            };
            let pedido = peca_nova(&mut c.l, "p", json!({ "codigoBarras": no_campo }));
            let feito = c.l.ok("xml_pendencia_resolver", pedido);
            let ficha = c.l.ok("produto_abrir", json!({ "id": feito["produtoId"] }));
            let gtins: Vec<&str> =
                ficha["gtins"].as_array().unwrap().iter().filter_map(|g| g["gtin"].as_str()).collect();
            if ficha["codigoBarras"] != no_campo {
                erros.push(format!("{caso}: no campo \"{no_campo}\", na peça {} {gtins:?}", ficha["codigoBarras"]));
            }
            if gesto != "deixou" && gtins.iter().any(|g| *g == G1 || *g == G2) {
                erros.push(format!("{caso}: entrou um código da nota que ela não deixou: {gtins:?}"));
            }
            // Nenhum código fica em duas peças.
            if !de_outra.is_empty() && gtins.contains(&de_outra) {
                erros.push(format!("{caso}: o código de outra peça entrou nesta: {gtins:?}"));
            }
        }
    }
    assert!(erros.is_empty(), "{}", erros.join("\n"));
    assert_eq!(apagados, 4, "o código proposto: só o comercial, só o tributável, os dois e o tributável de outra peça");
}

/// Sem a impressão (o pedido de antes da aba), o código que a pessoa escreveu vai para a ficha, e o GTIN da nota que já é de
/// outra peça fica só nela.
#[test]
fn t119_sem_a_impressao_o_codigo_de_outra_peca_tambem_nao_entra() {
    const G1: &str = "7891000000014";
    const G2: &str = "7891000000052";
    let mut c = cenario("t119-sem-impressao");
    nascida_com(&mut c, "codigoBarras", G2, 0);
    gravar(&c.l, &c.fornecedor, &Pend { gtin: G1, trib: G2, ..pend("p", "FR-0142", "PAST FREIO GOL") });
    let antes = donos(&c.l);
    let pedido = json!({
        "id": "p", "acao": "nova", "corrigir": true, "nome": "PAST FREIO GOL", "codigoBarras": G1, "unidade": "UN"
    });
    let feito = c.l.ok("xml_pendencia_resolver", pedido);
    let ficha = c.l.ok("produto_abrir", json!({ "id": feito["produtoId"] }));
    assert_eq!(ficha["codigoBarras"], G1, "{ficha}");
    assert_eq!(em_duas(&antes, &donos(&c.l)), Vec::<String>::new(), "{ficha}");
}

/// O código de barras da nota que já é de duas peças: o campo vem vazio, e a peça nova não o ganha por trás, pela aba
/// (com ou sem a impressão) nem pelo assistente.
#[test]
fn t119_o_codigo_de_duas_pecas_nao_entra_na_nova() {
    const G1: &str = "7891000000014";
    for (nome, com_impressao) in [("com-impressao", true), ("sem-impressao", false)] {
        let mut c = cenario(&format!("t119-de-duas-{nome}"));
        nascida_com(&mut c, "codigoBarras", G1, 0);
        tambem_tem(&c, G1, 1);
        gravar(&c.l, &c.fornecedor, &Pend { gtin: G1, ..pend("p", "FR-0142", "PAST FREIO GOL") });
        let antes = donos(&c.l);
        let vista = c.l.ok("xml_pendencia_abrir", json!({ "id": "p" }));
        assert_eq!(vista["proposta"]["codigoBarras"], "", "{nome}: {vista}");
        let mut pedido = json!({ "id": "p", "acao": "nova", "corrigir": true, "codigoBarras": "" });
        for (k, v) in vista["proposta"].as_object().unwrap() {
            pedido[k] = v.clone();
        }
        if com_impressao {
            pedido["impressao"] = vista["impressao"].clone();
        }
        let feito = c.l.chamar("xml_pendencia_resolver", pedido.clone());
        assert_eq!(feito["ok"], true, "{nome}: {feito}");
        let ficha = c.l.ok("produto_abrir", json!({ "id": feito["dados"]["produtoId"] }));
        assert_eq!(ficha["codigoBarras"], "", "{nome}: {ficha}");
        assert_eq!(em_duas(&antes, &donos(&c.l)), Vec::<String>::new(), "{nome}: {ficha}");
    }
}
