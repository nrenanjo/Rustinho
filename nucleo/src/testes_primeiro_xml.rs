//! Primeiro XML de um fornecedor escrito na peça e a lista de compras.
use crate::banco::Banco;

#[test]
#[ignore = "medição local com 20 mil peças"]
fn medir_fornecedores() {
    let b = Banco::em_memoria().unwrap();
    let c = &b.conn;
    c.execute_batch(
        "BEGIN;
         INSERT INTO pessoa(id,codigo,nome,fornecedor,criado_em,atualizado_em,dispositivo)
         VALUES ('f','1','Sul',1,'hoje','hoje','caixa');
         WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<20000)
         INSERT INTO produto(id,codigo,nome,criado_em,atualizado_em,dispositivo)
         SELECT printf('peca-%08d',i),i,'Peça '||i,'hoje','hoje','caixa' FROM n;
         INSERT INTO produto_fornecedor(fornecedor_id,codigo_compacto,codigo,produto_id,atualizado_em)
         SELECT 'f','a'||codigo,'A-'||codigo,id,'hoje' FROM produto;
         INSERT INTO compra(id,fornecedor_id,situacao,lancada_em,criado_em,dispositivo)
         SELECT DISTINCT 'c'||((codigo-1)/50),'f','lancada','hoje','hoje','caixa' FROM produto;
         INSERT INTO compra_item(id,compra_id,ordem,quantidade,valor_produtos,produto_id,codigo_fornecedor)
         SELECT 'i'||codigo,'c'||((codigo-1)/50),(codigo-1)%50,1000,1000,id,'A-'||codigo FROM produto;
         COMMIT;",
    )
    .unwrap();
    for (caso, sql) in [
        ("todas compradas", "SELECT 1"),
        ("metade só manual", "UPDATE compra SET situacao='rascunho' WHERE CAST(substr(id,2) AS INTEGER)%2=0"),
    ] {
        c.execute_batch(sql).unwrap();
        let quantidade = super::fornecedores(c).unwrap().len();
        let mut tempos = Vec::new();
        for _ in 0..11 {
            let inicio = std::time::Instant::now();
            let mapa = super::fornecedores(c).unwrap();
            tempos.push(inicio.elapsed().as_micros());
            assert_eq!(mapa.len(), quantidade);
        }
        tempos.sort();
        eprintln!("{caso}, {quantidade} resultados, mediana {} µs, {tempos:?}", tempos[5]);
    }
}

use crate::catalogo::codigos::{vincular_fornecedor, JaLigado};
use crate::{compras, config, nfe_xml, pessoas, sync, Servico};
use serde_json::{json, Value};

const LOJA: &str = "11444777000161";
const EMITENTE: &str = "11222333000181";
const NOME: &str = "Díst. Ex-em plo";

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
            "loja":"Peças do Vale","caixa":"Caixa 1","nome":"Ana","senha":"12345678","senha2":"12345678"
        }),
    );
    config::gravar(&s.banco_para_teste().conn, "loja_cnpj", LOJA).unwrap();
    s
}

fn peca(s: &mut Servico, codigos: &[(&str, &str)]) -> Value {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!("Cubo de roda");
    f["custo"] = json!("10");
    f["estoqueMinimo"] = json!("2");
    f["codigosFornecedor"] =
        json!(codigos.iter().map(|(nome, codigo)| json!({"fornecedor":nome,"codigo":codigo})).collect::<Vec<_>>());
    ok(s, "produto_salvar", f)
}

fn manual(s: &mut Servico) -> (String, String) {
    let p = peca(s, &[(NOME, "FAG 32206"), (NOME, "REF9")]);
    (p["id"].as_str().unwrap().into(), p["fornecedores"][0]["fornecedorId"].as_str().unwrap().into())
}

fn usuario(b: &Banco) -> String {
    b.conn.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |l| l.get(0)).unwrap()
}

fn importar(s: &mut Servico, automatico: bool) -> String {
    let b = s.banco_para_teste();
    let u = usuario(b);
    let tx = b.conn.transaction().unwrap();
    let v = compras::verificar_para_compra(&tx, nfe_xml::EXEMPLO).unwrap();
    let r = compras::criar_compra_com_opcoes(
        &tx,
        &b.dispositivo,
        &u,
        nfe_xml::EXEMPLO,
        &v,
        automatico,
        &Default::default(),
    )
    .unwrap();
    tx.commit().unwrap();
    r.id
}

fn resposta(s: &mut Servico, id: &str, fid: &str) -> Value {
    ok(s, "compra_atualizar", json!({"id":id,"respostaFornecedor":fid}))
}

fn recusar(s: &mut Servico, id: &str, fid: &str, trecho: &str) {
    let r = chamar(s, "compra_atualizar", json!({"id":id,"respostaFornecedor":fid}));
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["erro"].as_str().unwrap().contains(trecho), "{r}");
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
fn nome_ou_fantasia_duas_fichas_sem_escolha_automatica() {
    let mut s = loja();
    let (_, f) = manual(&mut s);
    let mut p = ok(&mut s, "pessoa_abrir", json!({"id":f}));
    p["municipio"] = json!("Itu");
    p["telefone"] = json!("1530001122");
    ok(&mut s, "pessoa_salvar", p);
    for (papel, ativo, doc) in [
        ("fornecedor", true, ""),
        ("cliente", true, ""),
        ("fornecedor", false, ""),
        ("fornecedor", true, "52998224725"),
    ] {
        let mut p = ok(&mut s, "pessoa_nova", json!({"papel":papel}));
        p["nome"] = json!("Distribuidora de AUTOPEÇAS Exemplo Ltda.");
        p["ativo"] = json!(ativo);
        p["documento"] = json!(doc);
        ok(&mut s, "pessoa_salvar", p);
    }
    let id = importar(&mut s, false);
    let nota = ok(&mut s, "compra_abrir", json!({"id":id}));
    let possiveis = nota["fornecedoresPossiveis"].as_array().expect("faltou a pergunta");
    assert_eq!(possiveis.len(), 2);
    let ficha = possiveis.iter().find(|a| a["id"] == f).unwrap();
    assert_eq!(ficha["pecas"], 1);
    assert_eq!(ficha["nome"], NOME);
    assert_eq!(ficha["cidade"], "Itu");
    assert!(ficha["telefone"].as_str().unwrap().contains("1122"));
    assert_eq!(nota["fornecedorId"], "");
    assert!(nota["itens"][0]["peca"].is_null());
    let resumo = compras::listar(&s.banco_para_teste().conn, "distribuidora", 10).unwrap();
    assert_eq!(resumo[0].fornecedor, nota["fornecedor"]);
    let outra = ok(&mut s, "compra_atualizar", json!({"id":id,"observacoes":"guardar"}));
    assert_eq!(outra["fornecedoresPossiveis"], nota["fornecedoresPossiveis"]);
    assert_eq!(outra["observacoes"], "guardar");
}

#[test]
fn completar_sem_perder_o_digitado_rever_so_pendentes_e_levar_ao_outro_caixa() {
    for automatico in [false, true] {
        let mut s = loja();
        let (pid, f) = manual(&mut s);
        let mut p = ok(&mut s, "pessoa_abrir", json!({"id":f}));
        for (k, v) in [
            ("fantasia", "Meu fornecedor"),
            ("telefone", "1530001122"),
            ("observacoes", "Entregar cedo"),
            ("logradouro", "Rua Um"),
        ] {
            p[k] = json!(v);
        }
        let anterior = ok(&mut s, "pessoa_salvar", p);
        let id = importar(&mut s, automatico);
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE compra_item SET acao='ignorar',produto_id=NULL WHERE ordem=1", []).unwrap();
        c.execute("UPDATE compra_item SET acao='ligar',produto_id=?1,fator=4000,achado_por='' WHERE ordem=2", [&pid])
            .unwrap();
        c.execute("UPDATE produto_fornecedor SET fator=6000 WHERE codigo_compacto='fag32206'", []).unwrap();
        let mut outro = Banco::em_memoria().unwrap();
        levar(s.banco_para_teste(), &mut outro);
        let nota = resposta(&mut s, &id, &f);
        assert_eq!(nota["fornecedorId"], f);
        assert_eq!(nota["itens"][0]["peca"]["id"], pid);
        assert_eq!(nota["itens"][0]["achadoPor"], "fornecedor");
        assert_eq!(nota["itens"][0]["fator"], "6");
        assert_eq!(nota["itens"][1]["acao"], "ignorar");
        assert_eq!(nota["itens"][2]["fator"], "4");
        assert_eq!(nota["itens"][2]["peca"]["id"], pid);
        let atual = ok(&mut s, "pessoa_abrir", json!({"id":f}));
        for k in ["nome", "codigo", "fantasia", "telefone", "observacoes", "logradouro"] {
            assert_eq!(atual[k], anterior[k], "{k}");
        }
        assert_eq!(atual["municipio"], "SOROCABA");
        assert_eq!(atual["uf"], "SP");
        assert_eq!(atual["ie"], "123456789110");
        let b = s.banco_para_teste();
        levar(b, &mut outro);
        for c in [&b.conn, &outro.conn] {
            assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 1);
            assert_eq!(crate::documento::limpar(&pessoas::ficha(c, &f).unwrap().documento), EMITENTE);
            let compra = compras::ficha(c, &id).unwrap();
            assert_eq!(compra.fornecedor_id, f);
            assert_eq!(compra.itens[0].peca.as_ref().unwrap().id, pid);
            assert_eq!(c.query_row("SELECT COUNT(*) FROM produto", [], |l| l.get::<_, i64>(0)).unwrap(), 1);
            assert_eq!(c.query_row("SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE codigo_compacto='fag32206' AND situacao='pendente'",[],|l|l.get::<_,i64>(0)).unwrap(),0);
        }
    }
}

#[test]
fn outro_e_lancar_sem_responder_nao_ensinam_o_cnpj_errado() {
    for responder in [true, false] {
        let mut s = loja();
        let (_, f) = manual(&mut s);
        let id = importar(&mut s, true);
        assert_eq!(pessoas::total(&s.banco_para_teste().conn, "fornecedor").unwrap(), 1);
        if responder {
            resposta(&mut s, &id, "");
            let aberta = ok(&mut s, "compra_abrir", json!({"id":id}));
            assert!(aberta.get("fornecedoresPossiveis").is_none());
            assert!(aberta["itens"][0]["peca"]["id"].is_string());
            recusar(&mut s, &id, &f, "escolh");
        }
        let b = s.banco_para_teste();
        let u = usuario(b);
        compras::liberar_para_teste(&b.conn, &b.dispositivo, &id);
        let tx = b.conn.transaction().unwrap();
        compras::lancar(&tx, &b.dispositivo, &u, &id).unwrap();
        tx.commit().unwrap();
        let n = compras::ficha(&b.conn, &id).unwrap();
        assert_eq!(n.situacao, "lancada");
        assert_ne!(n.fornecedor_id, f);
        assert_eq!(crate::documento::limpar(&n.fornecedor_documento), EMITENTE);
        assert_eq!(pessoas::total(&b.conn, "fornecedor").unwrap(), 2);
        assert!(pessoas::ficha(&b.conn, &f).unwrap().documento.is_empty());
    }
}

#[test]
fn recusa_mudancas_entre_abrir_e_responder() {
    for (sql,motivo) in [
        ("UPDATE pessoa SET ativo=0 WHERE fornecedor=1","inativ"),
        ("UPDATE pessoa SET documento='52998224725' WHERE fornecedor=1","documento"),
        ("UPDATE pessoa SET nome='Outra' WHERE fornecedor=1","nome"),
        ("UPDATE config SET valor='11222333000181' WHERE chave='loja_cnpj'","loja"),
        ("UPDATE compra SET xml=replace(xml,'11222333000181','11222333000182')","inválido"),
        ("UPDATE compra SET situacao='lancada'","lançada"),
        ("UPDATE compra SET situacao='estornada'","estornada"),
        ("UPDATE compra SET autorizacao='negada',autorizacao_dados='{\"situacao\":\"cancelada\"}'","cancelada"),
        ("INSERT INTO pessoa(id,codigo,nome,documento,criado_em,atualizado_em,dispositivo) VALUES('outra','905','Outra','11222333000181','hoje','hoje','caixa')","outra ficha"),
    ] {
        let mut s=loja();
        let (_,f)=manual(&mut s);
        let id=importar(&mut s,false);
        let c=&s.banco_para_teste().conn;
        c.execute_batch(sql).unwrap();
        let versao=|c:&rusqlite::Connection|c.query_row("SELECT max(seq) FROM alteracao",[],|l|l.get::<_,i64>(0)).unwrap();
        let antes=versao(c);
        recusar(&mut s,&id,&f,motivo);
        assert_eq!(versao(&s.banco_para_teste().conn),antes);
    }
}

#[test]
fn erro_no_item_desfaz_a_ficha_e_a_compra() {
    let mut s = loja();
    let (_, f) = manual(&mut s);
    let id = importar(&mut s, false);
    s.banco_para_teste()
        .conn
        .execute_batch(
            "CREATE TEMP TRIGGER falhar BEFORE UPDATE ON compra_item BEGIN SELECT RAISE(ABORT,'falha'); END;",
        )
        .unwrap();
    let r = chamar(&mut s, "compra_atualizar", json!({"id":id,"respostaFornecedor":f}));
    assert_eq!(r["ok"], false);
    let c = &s.banco_para_teste().conn;
    assert!(pessoas::ficha(c, &f).unwrap().documento.is_empty());
    assert!(compras::ficha(c, &id).unwrap().fornecedor_id.is_empty());
    assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 1);
}

#[test]
fn dois_caixas_respondem_diferente_preservam_as_duas_escolhas() {
    let mut a = loja();
    let (pid, f) = manual(&mut a);
    let id = importar(&mut a, false);
    let mut b = loja();
    levar(a.banco_para_teste(), b.banco_para_teste());
    assert_eq!(ok(&mut b, "compra_abrir", json!({"id":id}))["fornecedoresPossiveis"][0]["id"], f);
    resposta(&mut a, &id, &f);
    let outra = resposta(&mut b, &id, "")["fornecedorId"].as_str().unwrap().to_owned();
    let (a, b) = (a.banco_para_teste(), b.banco_para_teste());
    for _ in 0..2 {
        levar(a, b);
        levar(b, a);
    }
    let mut escolhidas = vec![];
    for c in [&a.conn, &b.conn] {
        assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 2);
        assert_eq!(crate::documento::limpar(&pessoas::ficha(c, &f).unwrap().documento), EMITENTE);
        assert_eq!(pessoas::ficha(c, &f).unwrap().nome, NOME);
        assert_ne!(f, outra);
        assert_eq!(crate::produtos::ficha(c, &pid).unwrap().fornecedores.len(), 2);
        let nota = compras::ficha(c, &id).unwrap();
        assert!([&f, &outra].contains(&&nota.fornecedor_id));
        escolhidas.push(nota.fornecedor_id);
        assert!(sync::conflitos(c).unwrap().iter().any(|k| k.registro_id == id && k.resolvido.is_empty()));
    }
    assert_eq!(escolhidas[0], escolhidas[1]);
}

#[test]
fn disputa_nao_escolhe_a_peca_nem_muda_o_codigo() {
    let mut s = loja();
    let (_, f) = manual(&mut s);
    let p = peca(&mut s, &[]);
    let q = peca(&mut s, &[]);
    let mut outro = Banco::em_memoria().unwrap();
    let b = s.banco_para_teste();
    levar(b, &mut outro);
    for (c, v) in [(&b.conn, p), (&outro.conn, q)] {
        assert!(vincular_fornecedor(c, &f, "N1100", v["id"].as_str().unwrap(), 1000, JaLigado::Manter).unwrap());
    }
    levar(&outro, b);
    let id = importar(&mut s, true);
    let n = resposta(&mut s, &id, &f);
    assert_eq!(n["itens"][1]["acao"], "");
    assert!(n["itens"][1]["peca"].is_null());
    assert_eq!(n["itens"][0]["achadoPor"], "fornecedor");
    assert!(crate::catalogo::codigos::fornecedor_em_disputa(&s.banco_para_teste().conn, &f, "n1100")
        .unwrap()
        .is_some());
}

fn comprada(b: &Banco, pid: &str, fid: &str, codigo: &str) {
    b.conn
        .execute(
            "INSERT INTO compra(id,fornecedor_id,situacao,lancada_em,criado_em,dispositivo)
         VALUES (?1,?2,'lancada','2026-01-02','hoje',?3)",
            [pid, fid, &b.dispositivo],
        )
        .unwrap();
    b.conn
        .execute(
            "INSERT INTO compra_item(id,compra_id,ordem,quantidade,valor_produtos,produto_id,codigo_fornecedor)
         VALUES (?1,?1,1,1000,1000,?1,?2)",
            [pid, codigo],
        )
        .unwrap();
}

#[test]
fn reposicao_manual_desempata_e_respeita_loja_inativo_e_vendedor() {
    let mut s = loja();
    let p = peca(&mut s, &[("Norte", "B-10"), ("Sul", "A-9")]);
    let pid = p["id"].as_str().unwrap();
    let b = s.banco_para_teste();
    let ver = || {
        let i = super::sugestao(&b.conn, "").unwrap().itens.remove(0);
        (i.fornecedor, i.codigo_fornecedor)
    };
    b.conn.execute("UPDATE produto_fornecedor SET atualizado_em='2026-01-01'", []).unwrap();
    assert_eq!(ver(), ("Sul".into(), "A-9".into()));
    b.conn.execute("UPDATE produto_fornecedor SET atualizado_em='2026-01-03' WHERE codigo='B-10'", []).unwrap();
    assert_eq!(ver(), ("Norte".into(), "B-10".into()));
    b.conn.execute("UPDATE pessoa SET documento=?1 WHERE nome='Norte'", [LOJA]).unwrap();
    assert_eq!(ver(), ("Sul".into(), "A-9".into()));
    b.conn.execute("UPDATE pessoa SET ativo=0 WHERE nome='Sul'", []).unwrap();
    assert_eq!(ver(), ("Sul".into(), "A-9".into()));
    b.conn.execute("UPDATE pessoa SET documento='' WHERE nome='Norte'", []).unwrap();
    let fid: String = b.conn.query_row("SELECT id FROM pessoa WHERE nome='Sul'", [], |l| l.get(0)).unwrap();
    comprada(b, pid, &fid, "Velho");
    assert_eq!(ver(), ("Sul".into(), "A-9".into()));
}

#[test]
fn reposicao_distingue_retirada_de_compra_antiga_mesmo_com_codigo_diferente() {
    let mut s = loja();
    let (pid, f) = manual(&mut s);
    let antiga = peca(&mut s, &[])["id"].as_str().unwrap().to_owned();
    let b = s.banco_para_teste();
    comprada(b, &pid, &f, "Original");
    comprada(b, &antiga, &f, "FAG-32206");
    let mut p = ok(&mut s, "produto_abrir", json!({"id":pid}));
    p["codigosFornecedor"] = p["fornecedores"].clone();
    for l in p["codigosFornecedor"].as_array_mut().unwrap() {
        l["antes"] = l["codigo"].clone();
        l["retirar"] = json!(true);
    }
    ok(&mut s, "produto_salvar", p);
    let b = s.banco_para_teste();
    let mut outro = Banco::em_memoria().unwrap();
    levar(b, &mut outro);
    for c in [&b.conn, &outro.conn] {
        let mapa = super::fornecedores(c).unwrap();
        assert_eq!(mapa[&pid], (f.clone(), NOME.into(), String::new()));
        assert_eq!(mapa[&antiga].2, "FAG-32206");
    }
}

#[test]
fn trazer_cadastros_com_compra_reserva_a_escolha() {
    let mut s = loja();
    let (pid, f) = manual(&mut s);
    let arquivo = format!("{}/tests/pki/xml/r13_venda.xml", env!("CARGO_MANIFEST_DIR"));
    let dados = json!({"arquivos":[arquivo],"compras":true,"fornecedores":true,"pecasFornecedor":true});
    let previa = ok(&mut s, "importar_previa", dados.clone());
    let feito = ok(&mut s, "importar_cadastros", dados);
    assert_eq!(previa["fornecedoresNovos"], 0);
    assert_eq!(feito["fornecedores"], 0);
    assert_eq!(previa["comprasNovas"], feito["compras"]);
    assert_eq!(previa["pecasFornecedorNovas"], feito["pecas"]);
    assert_eq!(feito["compras"], 1);
    let c = &s.banco_para_teste().conn;
    assert_eq!(pessoas::total(c, "fornecedor").unwrap(), 1);
    let id = compras::listar(c, "", 10).unwrap().remove(0).id;
    let compra = resposta(&mut s, &id, &f);
    assert_eq!(compra["itens"][0]["peca"]["id"], pid);
}

#[test]
fn cnpj_que_outro_caixa_ja_usou_recusa_ambas_as_respostas() {
    let mut s = loja();
    let (_, f) = manual(&mut s);
    let id = importar(&mut s, false);
    s.banco_para_teste().conn.execute_batch("INSERT INTO pessoa(id,codigo,nome,documento,criado_em,atualizado_em,dispositivo) VALUES('outra','900','Outra','11222333000181','hoje','hoje','caixa')").unwrap();
    for escolha in [f.as_str(), ""] {
        recusar(&mut s, &id, escolha, "outra ficha");
    }
}

#[test]
fn retirada_anterior_ao_aviso_tambem_vale_para_o_par_certo() {
    let mut s = loja();
    let (pid, f) = manual(&mut s);
    let b = s.banco_para_teste();
    comprada(b, &pid, &f, "Original");
    b.conn.execute("DELETE FROM produto_fornecedor WHERE produto_id=?1", [&pid]).unwrap();
    assert_eq!(super::fornecedores(&b.conn).unwrap()[&pid].2, "");
}

#[test]
fn importar_de_novo_enquanto_a_compra_espera_nao_cria_outra_ficha() {
    let mut s = loja();
    let (pid, f) = manual(&mut s);
    let id = importar(&mut s, false);
    let arquivo = format!("{}/tests/pki/xml/r13_venda.xml", env!("CARGO_MANIFEST_DIR"));
    let dados = json!({"arquivos":[arquivo],"compras":true,"fornecedores":true,"pecasFornecedor":true});
    let feito = ok(&mut s, "importar_cadastros", dados);
    assert!(feito.get("compras").is_none());
    assert_eq!(feito["fornecedores"], 0);
    assert_eq!(pessoas::total(&s.banco_para_teste().conn, "fornecedor").unwrap(), 1);
    assert_eq!(resposta(&mut s, &id, &f)["itens"][0]["peca"]["id"], pid);
}

#[test]
fn cnpj_invalido_na_importacao_nao_cria_ficha_para_o_mesmo_nome() {
    let mut s = loja();
    manual(&mut s);
    let b = s.banco_para_teste();
    let u = usuario(b);
    let mut v = compras::verificar_para_compra(&b.conn, nfe_xml::EXEMPLO).unwrap();
    v.nota.emitente.documento = "11222333000182".into();
    let r =
        compras::criar_compra_com_opcoes(&b.conn, &b.dispositivo, &u, nfe_xml::EXEMPLO, &v, true, &Default::default());
    assert!(r.err().is_some_and(|e| e.to_string().contains("inválido")));
    assert_eq!(pessoas::total(&b.conn, "fornecedor").unwrap(), 1);
    assert!(compras::listar(&b.conn, "", 1).unwrap().is_empty());
}

// A prova de tela pode usar as mesmas compras inventadas que o núcleo abriu.
fn para_tela(caso: &str, ficha: &Value) {
    if let Some(pasta) = std::env::var_os("RUSTINHO_FICHAS_COMPRAS") {
        std::fs::write(std::path::PathBuf::from(pasta).join(format!("{caso}.json")), ficha.to_string()).unwrap();
    }
}

#[test]
fn compras16_rascunho_dev3_salva_sem_perder_as_outras_escolhas() {
    for cfop in ["5915", "6915", "5916", "6916"] {
        let mut s = loja();
        let id = importar(&mut s, true);
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE compra_item SET cfop=?1 WHERE ordem=0", [cfop]).unwrap();
        if cfop == "5916" {
            c.execute("UPDATE compra_item SET acao='', produto_id=NULL, achado_por='' WHERE ordem=0", []).unwrap();
        }
        c.execute("UPDATE compra_item SET fator=3000 WHERE ordem=1", []).unwrap();
        c.execute("UPDATE compra_item SET acao='ignorar', produto_id=NULL, achado_por='' WHERE ordem=2", []).unwrap();
        let aberta = ok(&mut s, "compra_abrir", json!({"id":id}));
        if cfop == "5915" {
            para_tela("rascunho", &aberta);
        }
        let itens: Vec<_> = aberta["itens"].as_array().unwrap().iter().map(|i| {
            json!({"id":i["id"],"acao":i["acao"],"produtoId":i["peca"]["id"].as_str().unwrap_or(""),"fator":i["fator"]})
        }).collect();
        let salva = ok(&mut s, "compra_atualizar", json!({"id":id,"itens":itens,"observacoes":"Guardar"}));
        assert_eq!(aberta["itens"][0]["acao"], "ignorar");
        assert!(aberta["itens"][0]["peca"].is_null());
        assert_eq!(aberta["pendentes"], 0);
        assert_eq!(aberta["itens"][2]["acao"], "ignorar");
        assert_eq!(salva["itens"], aberta["itens"]);
        assert_eq!(salva["totalComprado"], "540,00");
        let b = s.banco_para_teste();
        let c = &b.conn;
        assert_eq!(compras::itens_sem_decisao_efetivos(c, &id).unwrap(), 0);
        assert!(c
            .query_row("SELECT acao='ignorar' AND produto_id IS NULL FROM compra_item WHERE ordem=0", [], |r| r
                .get::<_, bool>(0))
            .unwrap());
        compras::liberar_para_teste(c, &b.dispositivo, &id);
        let r = compras::lancar_com_parcelas(c, &b.dispositivo, &usuario(b), &id, &[], true).unwrap();
        assert_eq!(r.itens_estoque, 1);
        let pid = salva["itens"][1]["peca"]["id"].as_str().unwrap();
        assert_eq!(crate::estoque::saldo(c, pid).unwrap(), 12_000);
    }
}

#[test]
fn compras16_dev3_lancada_mostra_a_entrada_e_estorna() {
    let mut s = loja();
    let id = importar(&mut s, true);
    let b = s.banco_para_teste();
    let (c, d, u) = (&b.conn, &b.dispositivo, usuario(b));
    compras::liberar_para_teste(c, d, &id);
    compras::lancar(c, d, &u, &id).unwrap();
    // A dev.3 lançou a linha antes da regra de conserto.
    c.execute("UPDATE compra_item SET cfop='6916' WHERE ordem=0", []).unwrap();
    let f = compras::ficha(c, &id).unwrap();
    para_tela("lancada", &json!(f));
    let pid = &f.itens[0].peca.as_ref().unwrap().id;
    assert_eq!(crate::estoque::saldo(c, pid).unwrap(), 10_000);
    compras::estornar(c, d, &u, &id, "Conferir a entrada").unwrap();
    assert_eq!(crate::estoque::saldo(c, pid).unwrap(), 0);
    assert!(!f.itens[0].conserto && !compras::ficha(c, &id).unwrap().itens[0].conserto);
}

#[test]
fn compras16_painel_bate_com_a_compra_nas_duas_direcoes() {
    let mut s = loja();
    let id = importar(&mut s, true);
    let b = s.banco_para_teste();
    let c = &b.conn;
    compras::liberar_para_teste(c, &b.dispositivo, &id);
    compras::lancar(c, &b.dispositivo, &usuario(b), &id).unwrap();
    for cfop in ["5915", "6915", "5916", "6916"] {
        c.execute("UPDATE compra_item SET cfop=?1 WHERE ordem=0", [cfop]).unwrap();
        let total = compras::ficha(c, &id).unwrap().total_comprado;
        let painel = crate::painel::fornecedores(c, 30).unwrap();
        assert_eq!(total, "540,00");
        assert_eq!(painel.total, total, "{cfop}");
        assert_eq!(painel.itens[0].total, total);
    }
}

#[test]
fn compras16_mesma_descricao_mostra_a_segunda_antes_de_lancar() {
    let mut s = loja();
    let (_, fid) = manual(&mut s);
    let b = s.banco_para_teste();
    let (c, d, u) = (&b.conn, &b.dispositivo, usuario(b));
    let mut v = compras::verificar_para_compra(c, nfe_xml::EXEMPLO).unwrap();
    let xml = nfe_xml::EXEMPLO.replace(&v.nota.itens[1].descricao, &v.nota.itens[0].descricao);
    v.nota = nfe_xml::ler(&xml).unwrap();
    let id = compras::criar_compra_com_opcoes(c, d, &u, &xml, &v, true, &Default::default()).unwrap().id;
    compras::liberar_para_teste(c, d, &id);
    let f = compras::ficha(c, &id).unwrap();
    para_tela("repetida", &json!(f));
    assert!(f.fornecedor_id.is_empty());
    assert_eq!(f.itens[0].acao, "nova");
    assert_eq!(f.itens[1].acao, "");
    assert_eq!(f.pendentes, 1);
    assert!(f.itens[1].motivo_pendencia.contains("descrição"));
    assert_eq!(compras::triagem::triagem(c, &Default::default()).unwrap().contagem.escolhas, 1);
    let item = compras::ItemEntrada {
        id: f.itens[1].id.clone(),
        acao: "nova".into(),
        fator: "1".into(),
        ..Default::default()
    };
    compras::atualizar(c, &compras::CompraEntrada { id: id.clone(), itens: vec![item], ..Default::default() }).unwrap();
    assert_eq!(compras::lancar(c, d, &u, &id).unwrap().itens_estoque, 3);
    assert_ne!(compras::ficha(c, &id).unwrap().fornecedor_id, fid);
    assert!(pessoas::ficha(c, &fid).unwrap().documento.is_empty());
}

fn escolha_do_assistente(s: &mut Servico, barras: bool) -> (String, String, String, usize) {
    let (pid, fid) = manual(s);
    let b = s.banco_para_teste();
    let (c, d, u) = (&b.conn, &b.dispositivo, usuario(b));
    let v = compras::verificar_para_compra(c, nfe_xml::EXEMPLO).unwrap();
    let mut lote = compras::AmbiguidadesLote::default();
    let indice = if barras {
        lote.gtins
            .extend(v.nota.itens[0].gtins.iter().flat_map(|g| crate::catalogo::codigos::chaves(&g.codigo, &g.origem)));
        0
    } else {
        lote.codigos.insert((EMITENTE.into(), "n1100".into()));
        1
    };
    let id = compras::criar_compra_com_opcoes(c, d, &u, nfe_xml::EXEMPLO, &v, true, &lote).unwrap().id;
    let f = compras::ficha(c, &id).unwrap();
    assert_eq!(f.pendentes, 1);
    assert_eq!(f.itens[indice].acao, "");
    let p = crate::importar::listar_pendencias(c).unwrap().remove(0);
    let pedido = compras::lote::PedidoLote {
        tipo: "escolhas".into(),
        impressao: compras::triagem::triagem(c, &Default::default()).unwrap().impressao,
        ligacoes: std::collections::HashMap::from([(p.id, pid.clone())]),
        ..Default::default()
    };
    compras::lote::aplicar(c, d, &u, &pedido).unwrap();
    assert_eq!(crate::importar::contar_pendencias(c), 0);
    (id, pid, fid, indice)
}

#[test]
fn compras16_assistente_com_fornecedor_em_aberto_exige_documento_e_chave() {
    let mut s = loja();
    let (id, pid, _, i) = escolha_do_assistente(&mut s, false);
    let c = &s.banco_para_teste().conn;
    let f = compras::ficha(c, &id).unwrap();
    para_tela("assistente", &json!(f));
    assert!(f.fornecedor_id.is_empty());
    assert_eq!(f.pendentes, 0);
    assert_eq!(f.itens[i].peca.as_ref().unwrap().id, pid);
    assert_eq!(compras::itens_sem_decisao_efetivos(c, &id).unwrap(), 0);
    for campo in ["fornecedor_documento", "chave_nfe"] {
        c.execute_batch(&format!("SAVEPOINT troca; UPDATE xml_pendencia_identificacao SET {campo}='outro'")).unwrap();
        assert_eq!(compras::ficha(c, &id).unwrap().pendentes, 1);
        assert_eq!(compras::itens_sem_decisao_efetivos(c, &id).unwrap(), 1);
        c.execute_batch("ROLLBACK TO troca; RELEASE troca").unwrap();
    }
}

#[test]
fn compras16_responder_fornecedor_nao_repete_a_pergunta_do_assistente() {
    for barras in [false, true] {
        let mut s = loja();
        let (id, pid, fid, i) = escolha_do_assistente(&mut s, barras);
        let f = resposta(&mut s, &id, &fid);
        assert_eq!(f["itens"][i]["peca"]["id"], pid);
        let b = s.banco_para_teste();
        let c = &b.conn;
        assert_eq!(crate::importar::contar_pendencias(c), 0);
        compras::liberar_para_teste(c, &b.dispositivo, &id);
        compras::lancar(c, &b.dispositivo, &usuario(b), &id).unwrap();
        assert_eq!(compras::ficha(c, &id).unwrap().itens[i].peca.as_ref().unwrap().id, pid);
    }
}

/// A ficha escolhida já conhece a peça numa caixa com 12: a resposta grava as 12, e não uma por caixa.
#[test]
fn revisao17_responder_fornecedor_traz_a_embalagem_dele() {
    let mut s = loja();
    let (id, pid, fid, i) = escolha_do_assistente(&mut s, false);
    // A nota traz a mesma peça em dois itens: aqui interessa a entrada do que veio na embalagem.
    let entradas = "SELECT COUNT(*) FROM estoque_movimento WHERE produto_id=?1 AND tipo='compra' AND quantidade=?2";
    let b = s.banco_para_teste();
    b.conn
        .execute(
            "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator, atualizado_em)
             VALUES (?1, 'n1100', 'N1100', ?2, 12000, '2026-12-30')",
            [&fid, &pid],
        )
        .unwrap();
    let f = resposta(&mut s, &id, &fid);
    assert_eq!((&f["itens"][i]["peca"]["id"], &f["itens"][i]["fator"]), (&json!(pid), &json!("12")));
    let b = s.banco_para_teste();
    let c = &b.conn;
    let item = "SELECT quantidade, fator FROM compra_item WHERE compra_id=?1 AND ordem=?2";
    let (na_nota, fator): (i64, i64) =
        c.query_row(item, rusqlite::params![id, i as i64], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    assert_eq!(fator, 12_000);
    compras::liberar_para_teste(c, &b.dispositivo, &id);
    compras::lancar(c, &b.dispositivo, &usuario(b), &id).unwrap();
    let entrou = rusqlite::params![pid, na_nota * 12];
    assert_eq!(c.query_row(entradas, entrou, |l| l.get::<_, i64>(0)).unwrap(), 1);
    let ficou = "SELECT fator FROM produto_fornecedor WHERE fornecedor_id=?1 AND codigo_compacto='n1100'";
    assert_eq!(c.query_row(ficou, [&fid], |l| l.get::<_, i64>(0)).unwrap(), 12_000);
}
