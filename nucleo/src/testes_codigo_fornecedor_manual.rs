//! A ficha usada pelo balcão, inclusive na recusa, na troca entre caixas e na primeira nota.
use crate::banco::Banco;
use crate::catalogo::codigos::{vincular_fornecedor, JaLigado};
use crate::{compras, config, nfe_xml, pessoas, produtos, sync, Servico};
use serde_json::{json, Value};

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

fn loja() -> Servico {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({
            "loja":"Peças do Vale", "caixa":"Caixa 1", "nome":"Ana", "senha":"12345678", "senha2":"12345678"
        }),
    );
    s
}

fn nova(s: &mut Servico, linhas: Value) -> Value {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!("Cubo traseiro");
    f["custo"] = json!("10");
    f["estoqueMinimo"] = json!("2");
    f["codigosFornecedor"] = linhas;
    f
}

fn linha(nome: &str, codigo: &str) -> Value {
    json!({"fornecedor":nome, "fornecedorId":"", "antes":"", "codigo":codigo})
}

fn cadastrar(s: &mut Servico, nome: &str, ativo: bool, documento: &str) -> Value {
    let mut p = ok(s, "pessoa_nova", json!({"papel":"fornecedor"}));
    p["nome"] = json!(nome);
    p["ativo"] = json!(ativo);
    p["documento"] = json!(documento);
    ok(s, "pessoa_salvar", p)["id"].clone()
}

fn recusa(s: &mut Servico, f: Value, campo: &str, motivo: &str) {
    let r = chamar(s, "produto_salvar", f);
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["campo"], format!("codigosFornecedor.{campo}"), "{r}");
    assert!(r["erro"].as_str().unwrap().contains(motivo), "{r}");
}

fn levar(de: &Banco, para: &mut Banco) {
    let mut desde = 0;
    loop {
        let (lista, mais) = sync::alteracoes_desde(&de.conn, desde, 40).unwrap();
        if let Some(u) = lista.last() {
            desde = u.seq;
        }
        sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            break;
        }
    }
}

#[test]
fn nome_novo_dois_codigos_dois_salvares_e_outro_caixa() {
    let mut s = loja();
    let f = nova(&mut s, json!([linha("  ", ""), linha("Águia  Sul", "0007-B"), linha(" AGUIA sul ", "BP-8")]));
    let salvo = ok(&mut s, "produto_salvar", f);
    let id = salvo["id"].as_str().unwrap();
    let linhas = salvo["fornecedores"].as_array().unwrap();
    assert_eq!(linhas.len(), 2);
    assert_eq!(linhas[0]["fornecedorId"], linhas[1]["fornecedorId"]);
    assert_eq!(linhas[0]["fator"], "1");
    assert_eq!(linhas[0]["fornecedor"], "Águia Sul");
    assert!(salvo["historico"].as_array().unwrap().iter().any(|h| {
        h["usuario"] == "Ana" && ["Águia Sul", "0007-B", "BP-8"].iter().all(|x| h["detalhes"].to_string().contains(x))
    }));
    let f = nova(&mut s, json!([linha("aguiasul", "0080")]));
    let outra = ok(&mut s, "produto_salvar", f);
    assert_eq!(outra["fornecedores"][0]["fornecedorId"], linhas[0]["fornecedorId"]);
    let b = s.banco_para_teste();
    let mut outro = Banco::em_memoria().unwrap();
    levar(b, &mut outro);
    for c in [&b.conn, &outro.conn] {
        assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 1);
        let p = pessoas::ficha(c, linhas[0]["fornecedorId"].as_str().unwrap()).unwrap();
        assert!(p.ativo && p.fornecedor && !p.cliente && p.documento.is_empty() && !p.codigo.is_empty());
        assert_eq!(produtos::ficha(c, id).unwrap().fornecedores.len(), 2);
        let itens = crate::busca::buscar(c, "0007B", false, 20).unwrap();
        assert_eq!(itens[0].id, id);
        assert_eq!(itens[0].codigo_fornecedor, "0007-B");
    }
}

#[test]
fn homonimos_exigem_escolha_e_a_escolha_e_reconferida() {
    let mut s = loja();
    let a = cadastrar(&mut s, "Águia", true, "");
    let b = cadastrar(&mut s, "AGUIA", true, "");
    let mut f = nova(&mut s, json!([linha("águia", "XY")]));
    recusa(&mut s, f.clone(), "0.nome", "Escolha");
    f["codigosFornecedor"][0]["fornecedorId"] = b.clone();
    let salvo = ok(&mut s, "produto_salvar", f.clone());
    assert_eq!(salvo["fornecedores"][0]["fornecedorId"], b);
    assert_ne!(a, b);
    s.banco_para_teste().conn.execute("UPDATE pessoa SET ativo=0 WHERE id=?1", [b.as_str().unwrap()]).unwrap();
    recusa(&mut s, f.clone(), "0.nome", "inativo");
    f["codigosFornecedor"][0]["fornecedorId"] = json!("sem-ficha");
    recusa(&mut s, f, "0.nome", "fornecedor");
}

#[test]
fn inativo_loja_e_servico() {
    let mut s = loja();
    cadastrar(&mut s, "Leste", false, "");
    let id = cadastrar(&mut s, "Distribuidora", true, "11222333000181");
    config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11222333000181").unwrap();
    for (nome, motivo) in [("LÉSTE", "inativo"), ("Distribuidora", "loja"), ("pecas do vale", "loja")] {
        let f = nova(&mut s, json!([linha(nome, "AX1")]));
        recusa(&mut s, f, "0.nome", motivo);
    }
    let mut f = nova(&mut s, json!([linha("Distribuidora", "AX1")]));
    f["codigosFornecedor"][0]["fornecedorId"] = id;
    recusa(&mut s, f, "0.nome", "loja");
    let mut f = nova(&mut s, json!([linha("Sul", "C")]));
    f["tipo"] = json!("servico");
    recusa(&mut s, f, "0.nome", "Serviço");
}

#[test]
fn recusas_na_linha_certa_sem_deixar_pessoa_nem_peca() {
    let mut s = loja();
    for (nome, codigo, campo, motivo) in [
        ("", "C", "1.nome", "nome"),
        ("Norte", "  ", "1", "código"),
        ("Leste", "---", "1", "letras"),
        ("Leste", &"C".repeat(61), "1", "60"),
        ("sul", "A.1", "1", "duas linhas"),
        (&"N".repeat(101), "X", "1.nome", "100"),
    ] {
        let f = nova(&mut s, json!([linha("Sul", "A-1"), linha(nome, codigo)]));
        recusa(&mut s, f, campo, motivo);
        assert_eq!(pessoas::total(&s.banco_para_teste().conn, "fornecedor").unwrap(), 0);
    }
    let f = nova(&mut s, json!([linha("Sul", "A-1")]));
    s.banco_para_teste()
        .conn
        .execute_batch(
            "CREATE TEMP TRIGGER falha BEFORE INSERT ON produto_fornecedor BEGIN SELECT RAISE(ABORT,'falha'); END;",
        )
        .unwrap();
    assert_eq!(chamar(&mut s, "produto_salvar", f)["ok"], false);
    let c = &s.banco_para_teste().conn;
    assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 0);
    assert_eq!(c.query_row("SELECT COUNT(*) FROM produto", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn outra_peca_mesma_peca_e_ficha_desatualizada() {
    let mut s = loja();
    let f = nova(&mut s, json!([]));
    let mut antiga = ok(&mut s, "produto_salvar", f);
    antiga["codigosFornecedor"] = json!([linha("Sul", "P-01")]);
    let mut atual = ok(&mut s, "produto_salvar", antiga.clone());
    assert!(atual["historico"].to_string().contains("P-01"));
    let f = nova(&mut s, json!([linha("SUL", "p01")]));
    recusa(&mut s, f, "0", "já é da peça");
    antiga["codigosFornecedor"][0]["codigo"] = json!("XX");
    recusa(&mut s, antiga, "0", "mud");
    let mut aberta = atual["fornecedores"][0].clone();
    aberta["antes"] = aberta["codigo"].clone();
    atual["codigosFornecedor"] = json!([aberta, linha("Sul", "P01")]);
    recusa(&mut s, atual.clone(), "1", "já tem");
    atual["codigosFornecedor"] = json!([aberta]);
    atual["codigosFornecedor"][0]["codigo"] = json!("P.01");
    ok(&mut s, "produto_salvar", atual.clone());
    atual["codigosFornecedor"][0]["codigo"] = json!("P-02");
    recusa(&mut s, atual, "0", "mud");
}

#[test]
fn disputa_tambem_impede_ligar_a_mao() {
    let mut s = loja();
    let fid = cadastrar(&mut s, "Norte", true, "");
    let fid = fid.as_str().unwrap();
    let mut ids = vec![];
    for _ in 0..2 {
        let f = nova(&mut s, json!([]));
        ids.push(ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_owned());
    }
    let b = s.banco_para_teste();
    let mut outro = Banco::em_memoria().unwrap();
    levar(b, &mut outro);
    for (c, id) in [&b.conn, &outro.conn].into_iter().zip(ids) {
        assert!(vincular_fornecedor(c, fid, "X-2", &id, 1000, JaLigado::Manter).unwrap());
    }
    levar(&outro, b);
    let f = nova(&mut s, json!([linha("Norte", "X2")]));
    recusa(&mut s, f, "0", "ligaram este código");
}

#[test]
fn reposicao_le_o_codigo_manual_do_ultimo_fornecedor_que_vendeu() {
    let mut s = loja();
    let f = nova(&mut s, json!([linha("Sul", "V-90")]));
    let p = ok(&mut s, "produto_salvar", f);
    let b = s.banco_para_teste();
    let c = &b.conn;
    let sugestao = || compras::reposicao::sugestao(c, "").unwrap().itens.remove(0);
    assert_eq!(sugestao().codigo_fornecedor, "V-90");
    compra_lancada(b, &p, "Original");
    assert_eq!(sugestao().codigo_fornecedor, "V-90");
}

#[test]
fn primeiro_xml_so_reconhece_sozinho_se_a_ficha_ja_tiver_o_cnpj() {
    for completar in [false, true] {
        let mut s = loja();
        let nome = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap().emitente.nome;
        let f = nova(&mut s, json!([linha(&nome, "FAG-32206")]));
        let p = ok(&mut s, "produto_salvar", f);
        let fid = p["fornecedores"][0]["fornecedorId"].as_str().unwrap();
        let b = s.banco_para_teste();
        let (c, d) = (&b.conn, &b.dispositivo);
        let u: String = c.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |r| r.get(0)).unwrap();
        config::gravar(c, "loja_cnpj", "11444777000161").unwrap();
        if completar {
            let mut pessoa = pessoas::ficha(c, fid).unwrap();
            pessoa.documento = "11222333000181".into();
            pessoas::salvar(c, d, &u, &pessoa).unwrap();
        }
        let compra = compras::importar_xml(c, d, &u, nfe_xml::EXEMPLO).unwrap();
        let (emitente, item, por): (Option<String>, Option<String>, String) = c
            .query_row(
                "SELECT c.fornecedor_id,i.produto_id,i.achado_por FROM compra c JOIN compra_item i ON c.id=i.compra_id
              WHERE c.id=?1 AND i.codigo_fornecedor='FAG-32206'",
                [&compra],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 1);
        assert_eq!(emitente.as_deref(), completar.then_some(fid));
        assert_eq!(item.as_deref() == p["id"].as_str(), completar);
        assert_eq!(por == "fornecedor", completar);
    }
}

fn compra_lancada(b: &Banco, p: &Value, codigo: &str) {
    let c = &b.conn;
    c.execute(
        "INSERT INTO compra(id,fornecedor_id,situacao,lancada_em,criado_em,dispositivo)
         VALUES ('c1',?1,'lancada','2026-01-02T03:04:05Z','2026-01-02T03:04:05Z',?2)",
        [p["fornecedores"][0]["fornecedorId"].as_str().unwrap(), &b.dispositivo],
    )
    .unwrap();
    c.execute(
        "INSERT INTO compra_item(id,compra_id,ordem,quantidade,valor_produtos,produto_id,codigo_fornecedor)
         VALUES ('i1','c1',1,1000,1000,?1,?2)",
        [p["id"].as_str().unwrap(), codigo],
    )
    .unwrap();
}

fn tirar(p: &Value, codigo: &str) -> Value {
    let mut f = p.clone();
    f["codigosFornecedor"] = p["fornecedores"].clone();
    let mut achou = false;
    for l in f["codigosFornecedor"].as_array_mut().unwrap() {
        l["antes"] = l["codigo"].clone();
        if l["codigo"] == codigo {
            l["retirar"] = json!(true);
            achou = true;
        }
    }
    assert!(achou);
    f
}

#[test]
fn retirada_so_da_ligacao_ao_salvar_historico_busca_e_troca() {
    let mut s = loja();
    let mut f = nova(&mut s, json!([linha("Serra", "ZZ-5843"), linha("Serra", "AB-02"), linha("Norte", "XY-77")]));
    f["estoqueInicial"] = json!("1");
    let p = ok(&mut s, "produto_salvar", f);
    let id = p["id"].as_str().unwrap();
    let mut outro = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut outro);
    let mut ruim = tirar(&p, "ZZ-5843");
    ruim["nome"] = json!("");
    assert_eq!(chamar(&mut s, "produto_salvar", ruim)["ok"], false);
    let antes = ok(&mut s, "produto_abrir", json!({"id":id,"movimentos":true}));
    assert_eq!(antes["fornecedores"], p["fornecedores"]);
    let salvo = ok(&mut s, "produto_salvar", tirar(&antes, "ZZ-5843"));
    assert_eq!(salvo["fornecedores"].as_array().unwrap().len(), 2);
    let depois = ok(&mut s, "produto_abrir", json!({"id":id,"movimentos":true}));
    for chave in ["estoque", "movimentos", "custo"] {
        assert_eq!(depois[chave], antes[chave]);
    }
    let hist = depois["historico"].as_array().unwrap();
    assert!(hist.iter().any(|h| h["usuario"] == "Ana"
        && ["Retirou", "Serra", "ZZ-5843"].iter().all(|t| h["detalhes"].to_string().contains(t))));
    assert!(antes["historico"].as_array().unwrap().iter().all(|a| hist.contains(a)));
    let b = s.banco_para_teste();
    levar(b, &mut outro);
    levar(&outro, b);
    levar(b, &mut outro);
    for c in [&b.conn, &outro.conn] {
        assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 2);
        assert_eq!(produtos::ficha(c, id).unwrap().fornecedores.len(), 2);
        assert!(crate::busca::buscar(c, "ZZ5843", false, 20).unwrap().is_empty());
        for codigo in ["AB-02", "XY-77"] {
            assert_eq!(crate::busca::buscar(c, codigo, false, 20).unwrap()[0].codigo_fornecedor, codigo);
        }
        assert_ne!(crate::busca::buscar(c, "Cubo", false, 20).unwrap()[0].codigo_fornecedor, "ZZ-5843");
    }
}

#[test]
fn retirada_com_outro_caixa_que_usou_mudou_ou_passou_para_outra_peca() {
    for caso in ["usou", "fator", "outra"] {
        let mut s = loja();
        let f = nova(&mut s, json!([linha("Serra", "XY-7331")]));
        let p = ok(&mut s, "produto_salvar", f);
        let f = nova(&mut s, json!([]));
        let q = ok(&mut s, "produto_salvar", f);
        let id = p["id"].as_str().unwrap();
        let fid = p["fornecedores"][0]["fornecedorId"].as_str().unwrap();
        let destino = if caso == "outra" { q["id"].as_str().unwrap() } else { id };
        let mut outro = Banco::em_memoria().unwrap();
        levar(s.banco_para_teste(), &mut outro);
        if caso == "usou" {
            compra_lancada(&outro, &p, "XY7331");
        } else {
            assert!(
                vincular_fornecedor(&outro.conn, fid, "XY-7331", destino, 6000, JaLigado::PassarPecaEFator).unwrap()
            );
        }
        levar(&outro, s.banco_para_teste());
        recusa(&mut s, tirar(&p, "XY-7331"), "0", "caixa");
        let c = &s.banco_para_teste().conn;
        assert_eq!(produtos::ficha(c, destino).unwrap().fornecedores[0].codigo, "XY-7331");
    }
}

#[test]
fn retirada_concorrente_com_mudanca_abre_conflito_e_respeita_a_decisao() {
    let mut s = loja();
    let f = nova(&mut s, json!([linha("Serra", "AK-12")]));
    let p = ok(&mut s, "produto_salvar", f);
    let id = p["id"].as_str().unwrap();
    let fid = p["fornecedores"][0]["fornecedorId"].as_str().unwrap();
    let mut outro = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut outro);
    assert!(vincular_fornecedor(&outro.conn, fid, "AK-12", id, 6000, JaLigado::PassarPecaEFator).unwrap());
    ok(&mut s, "produto_salvar", tirar(&p, "AK-12"));
    let b = s.banco_para_teste();
    levar(b, &mut outro);
    levar(&outro, b);
    for c in [&b.conn, &outro.conn] {
        assert_eq!(sync::conflitos_abertos(c).unwrap(), 1);
    }
    let k = sync::conflitos(&b.conn).unwrap().into_iter().find(|x| x.resolvido.is_empty()).unwrap();
    let usuario: String = b.conn.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |l| l.get(0)).unwrap();
    let usar_outra = !produtos::ficha(&b.conn, id).unwrap().fornecedores.is_empty();
    sync::resolver_conflito(&b.conn, k.id, usar_outra, &usuario).unwrap();
    for _ in 0..2 {
        levar(b, &mut outro);
        levar(&outro, b);
    }
    for c in [&b.conn, &outro.conn] {
        assert_eq!(sync::conflitos_abertos(c).unwrap(), 0);
        assert!(produtos::ficha(c, id).unwrap().fornecedores.is_empty());
    }
}

#[test]
fn retirada_de_codigo_em_disputa_e_recusada() {
    let mut s = loja();
    let fid = cadastrar(&mut s, "Norte", true, "");
    let fid = fid.as_str().unwrap();
    let f = nova(&mut s, json!([]));
    let p = ok(&mut s, "produto_salvar", f);
    let f = nova(&mut s, json!([]));
    let q = ok(&mut s, "produto_salvar", f);
    let b = s.banco_para_teste();
    let mut outro = Banco::em_memoria().unwrap();
    levar(b, &mut outro);
    for (c, peca) in [(&b.conn, p), (&outro.conn, q)] {
        assert!(vincular_fornecedor(c, fid, "XX-99", peca["id"].as_str().unwrap(), 1000, JaLigado::Manter).unwrap());
    }
    levar(&outro, b);
    let id: String = b.conn.query_row("SELECT produto_id FROM produto_fornecedor", [], |l| l.get(0)).unwrap();
    let p = ok(&mut s, "produto_abrir", json!({"id":id}));
    recusa(&mut s, tirar(&p, "XX-99"), "0", crate::catalogo::codigos::TEXTO_EM_DISPUTA);
}

#[test]
fn retirada_preserva_a_compra_e_reposicao_usa_o_que_restou() {
    let mut s = loja();
    let f = nova(&mut s, json!([linha("Rodas", "AA-111"), linha("Rodas", "BB-222")]));
    let p = ok(&mut s, "produto_salvar", f);
    compra_lancada(s.banco_para_teste(), &p, "AA-111");
    let p = ok(&mut s, "produto_abrir", json!({"id":p["id"]}));
    let p = ok(&mut s, "produto_salvar", tirar(&p, "AA-111"));
    let codigo = |b: &Banco| compras::reposicao::sugestao(&b.conn, "").unwrap().itens.remove(0).codigo_fornecedor;
    assert_eq!(codigo(s.banco_para_teste()), "BB-222");
    let p = ok(&mut s, "produto_salvar", tirar(&p, "BB-222"));
    assert_eq!(p["fornecedores"], json!([]));
    let b = s.banco_para_teste();
    let antigo: String =
        b.conn.query_row("SELECT codigo_fornecedor FROM compra_item WHERE id='i1'", [], |l| l.get(0)).unwrap();
    assert_eq!(antigo, "AA-111");
    let sem_ligacao = codigo(b);
    assert_ne!(sem_ligacao, "BB-222");
    // Registre o retorno à compra antiga sem exigir que a reposição continue fazendo isso.
    eprintln!("O que comprar sem ligação: {sem_ligacao:?}. Na compra preservada: {antigo:?}.");
}

#[test]
fn retirada_xml_nao_religa_pelo_codigo_mas_respeita_barras() {
    for barras in [false, true] {
        let mut s = loja();
        cadastrar(&mut s, "Serra", true, "11222333000181");
        let mut f = nova(&mut s, json!([linha("Serra", "FAG-32206")]));
        if barras {
            f["codigoBarras"] = json!("7891234567895");
        }
        let p = ok(&mut s, "produto_salvar", f);
        let id = p["id"].as_str().unwrap();
        ok(&mut s, "produto_salvar", tirar(&p, "FAG-32206"));
        let b = s.banco_para_teste();
        let c = &b.conn;
        assert!(crate::busca::buscar(c, "FAG32206", false, 20).unwrap().is_empty());
        assert!(crate::busca::buscar(c, "Cubo", false, 20).unwrap()[0].codigo_fornecedor.is_empty());
        let u: String = c.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |l| l.get(0)).unwrap();
        config::gravar(c, "loja_cnpj", "11444777000161").unwrap();
        let compra = compras::importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let (produto, por): (Option<String>, String) = c
            .query_row(
                "SELECT produto_id,achado_por FROM compra_item WHERE compra_id=?1 AND codigo_fornecedor='FAG-32206'",
                [compra],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap();
        assert_eq!(produto.as_deref(), barras.then_some(id));
        assert_eq!(por, if barras { "barras" } else { "" });
    }
}
