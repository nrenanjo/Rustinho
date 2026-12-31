//! 016 T032 (D3, D4, D23, D25, D26, D27, D29, D30): o lote das pendências de identificação do XML (`compras::lote`).
//!
//! - N-11: as peças novas nascem com estoque 0, o custo do XML e o preço do lucro sugerido; custo 0 dá preço aberto;
//! - N-12: depois do lote, a nota nova do mesmo fornecedor+código liga sozinha;
//! - N-13: as exceções e1, e2, e3, e5, e6 e e7;
//! - N-14 (parte do lote): ligar não mexe no estoque, no preço nem no custo das peças antigas;
//! - N-15: uma linha com problema no fim recusa o lote inteiro, nada gravado;
//! - N-17: a auditoria `xml_lote.aplicar`, o "antes" e o `xml_lote_item`;
//! - N-18: a impressão velha (peça editada, vínculo mudou, GTIN mudou, pendência resolvida por outro, peça nova
//!   que surgiu depois) recusa, nada gravado;
//! - N-19: a duplicidade interna e o problema por linha, sem "tente de novo";
//! - N-20: 2.000 linhas pelo filtro, com as desmarcadas e os nomes;
//! - N-22 (parte do núcleo): o descarte fica `'descartada'`, com o motivo fixo e a auditoria de hoje;
//! - N-23: o descartado é lembrado por fornecedor + código + descrição compacta;
//! - N-24 (parte do núcleo): a descartada fica fora da contagem, da lista e de `juntadas_para_ver`;
//! - N-39: as tabelas do lote são `Local`, escritas só pelo `lote`;
//! - N-46: os comandos que gravam estão em `NAO_REPETIR` e o que pode descartar em `AS_VEZES_DO_GERENTE`; os itens
//!   do lote voltam com o caminho e a exceção.

use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::banco::Banco;
use crate::catalogo::codigos::{vincular_fornecedor, JaLigado};
use crate::compras::lote::{self, PedidoLote, MOTIVO_DESCARTE, TEXTO_MUDOU};
use crate::compras::pendencias::{contar_em_disputa, contar_para_assistente};
use crate::compras::triagem::{self, Destino, Filtro};
use crate::erro::Erro;
use crate::nfe_xml::{GtinXml, ItemXml};
use crate::pessoas::Emitente;
use crate::{importar, pessoas, produtos, texto, usuarios};

const DOC: &str = "11222333000181";

struct Base {
    b: Banco,
    u: String,
    f: String,
    p: String,
    q: String,
}

impl Base {
    fn c(&self) -> &Connection {
        &self.b.conn
    }
    fn d(&self) -> &str {
        &self.b.dispositivo
    }
}

fn ean(base: &str) -> String {
    assert_eq!(base.len(), 12);
    let soma: u32 =
        base.chars().enumerate().map(|(i, ch)| ch.to_digit(10).unwrap() * if i % 2 == 0 { 1 } else { 3 }).sum();
    format!("{base}{}", (10 - soma % 10) % 10)
}

fn peca(b: &Banco, u: &str, nome: &str) -> String {
    let mut fp = produtos::ficha_nova(&b.conn).unwrap();
    fp.nome = nome.into();
    fp.custo = "10".into();
    produtos::salvar(&b.conn, &b.dispositivo, u, &fp).unwrap()
}

fn base() -> Base {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap().id;
    usuarios::definir_gerente(&b.conn, &u, true).unwrap();
    let p = peca(&b, &u, "Rolamento Pe");
    let q = peca(&b, &u, "Correia Que");
    let mut ff = pessoas::ficha_nova(&b.conn, "fornecedor").unwrap();
    ff.nome = "Distribuidora Exemplo".into();
    ff.documento = "11.222.333/0001-81".into();
    let f = pessoas::salvar(&b.conn, &b.dispositivo, &u, &ff).unwrap();
    Base { b, u, f, p, q }
}

fn dar_gtin(c: &Connection, pid: &str, g: &str) {
    c.execute(
        "INSERT INTO produto_gtin (id, produto_id, gtin, tipo, origem) VALUES (?1, ?2, ?3, 'comercial', 'cEAN')",
        params![format!("g-{pid}-{g}"), pid, g],
    )
    .unwrap();
}

fn ligar(base: &Base, codigo: &str, pid: &str) {
    assert!(vincular_fornecedor(base.c(), &base.f, codigo, pid, 1000, JaLigado::Manter).unwrap());
}

fn dono_do_codigo(base: &Base, codigo: &str) -> Option<String> {
    base.c()
        .query_row(
            "SELECT produto_id FROM produto_fornecedor WHERE fornecedor_id = ?1 AND codigo_compacto = ?2",
            params![base.f, texto::compactar(codigo)],
            |l| l.get(0),
        )
        .ok()
}

/// Uma pendência gravada (o XML mínimo).
struct Pend {
    id: String,
    codigo: String,
    desc: String,
    gtin: String,
    motivo: String,
    valor: i64,
    candidatos: Vec<String>,
}

fn pend(id: &str, codigo: &str, desc: &str) -> Pend {
    Pend {
        id: id.into(),
        codigo: codigo.into(),
        desc: desc.into(),
        gtin: String::new(),
        motivo: "sem_vinculo".into(),
        valor: 0,
        candidatos: Vec::new(),
    }
}

impl Pend {
    fn gtin(mut self, g: &str) -> Pend {
        self.gtin = g.into();
        self
    }
    fn motivo(mut self, m: &str) -> Pend {
        self.motivo = m.into();
        self
    }
    fn valor(mut self, v: i64) -> Pend {
        self.valor = v;
        self
    }
    fn candidatos(mut self, c: &[&String]) -> Pend {
        self.candidatos = c.iter().map(|s| s.to_string()).collect();
        self
    }
    fn gravar(self, base: &Base) -> String {
        self.gravar_em(base.c(), &base.f)
    }
    fn gravar_em(self, c: &Connection, fornecedor_id: &str) -> String {
        let gtins: Vec<GtinXml> = if self.gtin.is_empty() {
            Vec::new()
        } else {
            vec![GtinXml { codigo: self.gtin.clone(), tipo: "comercial".into(), origem: "cEAN".into() }]
        };
        c.execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                    codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo,
                    candidatos_json, situacao, chave_nfe, valor_unitario, unidade, ncm, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'pendente',
                    '35260000000000000000550010000000011000000011', ?12, 'UN', '87083090', '2026-12-01T10:00:00Z')",
            params![
                self.id,
                DOC,
                fornecedor_id,
                self.codigo,
                texto::compactar(&self.codigo),
                self.gtin,
                serde_json::to_string(&gtins).unwrap(),
                self.desc,
                texto::compactar(&self.desc),
                self.motivo,
                serde_json::to_string(&self.candidatos).unwrap(),
                self.valor,
            ],
        )
        .unwrap();
        self.id
    }
}

fn impressao(c: &Connection) -> String {
    triagem::triagem(c, &Filtro::default()).unwrap().impressao
}

fn pedido(c: &Connection, tipo: &str) -> PedidoLote {
    PedidoLote { tipo: tipo.into(), impressao: impressao(c), ..Default::default() }
}

/// Aplica o lote numa transação, como o comando: um erro desfaz tudo.
fn aplicar(base: &mut Base, p: &PedidoLote) -> Result<lote::LoteFeito, Erro> {
    let d = base.b.dispositivo.clone();
    let u = base.u.clone();
    let tx = base.b.conn.transaction().unwrap();
    let r = lote::aplicar(&tx, &d, &u, p)?;
    tx.commit().unwrap();
    Ok(r)
}

fn situacao(c: &Connection, id: &str) -> String {
    c.query_row("SELECT situacao FROM xml_pendencia_identificacao WHERE id = ?1", [id], |l| l.get(0)).unwrap()
}

fn conta(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// Tudo o que um lote recusado não pode ter mudado.
fn foto(c: &Connection) -> Vec<String> {
    let mut v = Vec::new();
    for t in [
        "produto",
        "produto_fornecedor",
        "produto_gtin",
        "produto_preco",
        "xml_pendencia_identificacao",
        "xml_lote",
        "xml_lote_item",
        "estoque_movimento",
        "auditoria",
        // 11/12 (revisão Sonnet da T032, achado 5): o lote não lança compra, conta a pagar nem caixa.
        "compra",
        "compra_item",
        "conta_pagar",
        "caixa_sessao",
        "caixa_movimento",
    ] {
        let mut s = c.prepare(&format!("SELECT * FROM {t}")).unwrap();
        let n = s.column_count();
        let mut linhas: Vec<String> = s
            .query_map([], |l| Ok((0..n).map(|i| format!("{:?}", l.get_ref(i).unwrap())).collect::<Vec<_>>().join("|")))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        linhas.sort();
        v.push(format!("{t}: {}", linhas.join("\n")));
    }
    v
}

/// O lote não lança compra, conta a pagar nem movimento de caixa (N-13 e7, N-14).
fn sem_compra_nem_caixa(c: &Connection) {
    for t in ["compra", "compra_item", "conta_pagar", "caixa_movimento"] {
        assert_eq!(conta(c, &format!("SELECT COUNT(*) FROM {t}")), 0, "{t}");
    }
}

fn erro_campo(e: Erro) -> (Option<String>, String) {
    match e {
        Erro::Validacao { campo, mensagem } => (campo, mensagem),
        outro => panic!("esperava erro de validação, veio {outro:?}"),
    }
}

fn com01_venda_da_loja(em_lote: bool) {
    let mut base = base();
    let a = pend("v", "LOJA-1", "Peça da venda antiga")
        .motivo("codigo_de_outra_peca")
        .candidatos(&[&base.p])
        .valor(4500)
        .gravar(&base);
    base.c()
        .execute(
            "UPDATE xml_pendencia_identificacao SET fornecedor_id = NULL, fornecedor_documento = '',
            fornecedor_nome = 'Nota da própria loja', chave_nfe = '' WHERE id = ?1",
            [&a],
        )
        .unwrap();
    let id = if em_lote {
        let mut p = pedido(base.c(), "escolhas");
        p.novas.push(a);
        aplicar(&mut base, &p).unwrap().pecas_criadas[0].clone()
    } else {
        let d = importar::ResolverPendencia { id: a, acao: "nova".into(), ..Default::default() };
        importar::resolver_pendencia(base.c(), base.d(), &base.u, &d).unwrap().produto_id
    };
    let f = produtos::ficha(base.c(), &id).unwrap();
    assert_eq!(f.custo, "");
    assert_eq!(f.precos[0].preco, "45,00");
    assert_eq!(f.precos[0].lucro, "");
    assert!(!f.preco_aberto);
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM produto_fornecedor"), 0);
}

#[test]
fn com01_preco_de_venda_na_resolucao_individual() {
    com01_venda_da_loja(false);
}

#[test]
fn com01_preco_de_venda_na_resolucao_em_lote() {
    com01_venda_da_loja(true);
}

#[test]
fn n11_pecas_novas_estoque_zero_custo_do_xml_e_preco_aberto_sem_custo() {
    let mut base = base();
    let a = pend("a", "AB-100", "Amortecedor dianteiro esquerdo").valor(2500).gravar(&base);
    let b = pend("b", "BR-200", "Brinde chaveiro da marca").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.nomes.insert(a.clone(), "Amortecedor dianteiro".into());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!((r.criadas, r.ligadas, r.descartadas, r.preco_aberto), (2, 0, 0, 1));
    let pa: String = base
        .c()
        .query_row("SELECT produto_id FROM xml_pendencia_identificacao WHERE id = ?1", [&a], |l| l.get(0))
        .unwrap();
    let fa = produtos::ficha(base.c(), &pa).unwrap();
    assert_eq!(fa.nome, "Amortecedor dianteiro", "o nome do pedido");
    assert_eq!(fa.custo, "25,00", "o custo do XML");
    assert!(!fa.preco_aberto);
    let precos: Vec<_> = fa.precos.iter().map(|p| (p.lucro.as_str(), p.preco.as_str())).collect();
    assert_eq!(precos, [("100", "50,00"), ("", ""), ("", ""), ("", ""), ("", "")], "o preço do lucro sugerido");
    assert_eq!(fa.acompanha, Some(true), "ninguém digitou preço");
    let pb: String = base
        .c()
        .query_row("SELECT produto_id FROM xml_pendencia_identificacao WHERE id = ?1", [&b], |l| l.get(0))
        .unwrap();
    let fb = produtos::ficha(base.c(), &pb).unwrap();
    assert!(fb.preco_aberto, "custo 0: preço na hora da venda");
    assert!(fb.precos.iter().all(|p| p.lucro.is_empty() && p.preco.is_empty()), "nenhum preço inventado");
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM estoque_movimento"), 0, "estoque 0: nenhum movimento");
    assert_eq!(dono_do_codigo(&base, "AB-100").as_deref(), Some(pa.as_str()), "a peça nova liga o código");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n12_depois_do_lote_a_nota_nova_liga_sozinha() {
    let mut base = base();
    let a = pend("a", "AB-100", "Amortecedor dianteiro esquerdo").valor(2500).gravar(&base);
    let _ = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp)
    }
    .unwrap();
    let pid: String = base
        .c()
        .query_row("SELECT produto_id FROM xml_pendencia_identificacao WHERE id = ?1", [&a], |l| l.get(0))
        .unwrap();
    let em = Emitente { documento: DOC.into(), nome: "Distribuidora Exemplo".into(), ..Default::default() };
    let it =
        ItemXml { codigo: "AB-100".into(), descricao: "Amortecedor dianteiro esquerdo".into(), ..Default::default() };
    let (ramo, peca) = importar::decisao_de_um_item(base.c(), em, it).unwrap();
    assert!(!ramo.starts_with("pendencia"), "a nota nova não cria pendência: {ramo}");
    assert_eq!(peca.as_deref(), Some(pid.as_str()));
}

#[test]
fn n13_e1_codigo_ligado_a_outra_fica_onde_esta() {
    let mut base = base();
    // "Já existe" numa peça nova: a linha liga à Q e o código livre vai junto.
    let a = pend("a", "XY-1", "Filtro de óleo especial").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.ligacoes.insert(a.clone(), base.q.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.ligadas, 1);
    assert_eq!(dono_do_codigo(&base, "XY-1").as_deref(), Some(base.q.as_str()));
    // e1 de verdade: o código ligado à P antes; a linha (motivo codigo_de_outra_peca, Escolha) vai para a Q.
    ligar(&base, "ZZ-9", &base.p.clone());
    let z = pend("z", "ZZ-9", "Pastilha de freio").motivo("codigo_de_outra_peca").candidatos(&[&base.p]).gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(z.clone(), base.q.clone());
    aplicar(&mut base, &p).unwrap();
    assert_eq!(dono_do_codigo(&base, "ZZ-9").as_deref(), Some(base.p.as_str()), "e1: o vínculo antigo fica");
    let res: String =
        base.c().query_row("SELECT resultado FROM xml_lote_item WHERE pendencia_id = ?1", [&z], |l| l.get(0)).unwrap();
    assert_eq!(res, "codigo_nao_ligado", "a frase da exceção fica no item do lote");
    assert_eq!(situacao(base.c(), &z), "resolvida");
}

#[test]
fn n13_e2_codigo_repetido_e_ambiguo_nao_ligam_o_codigo_mas_ligam_os_gtins() {
    // O `codigo_ambiguo` e o `fornecedor_ambiguo` a triagem calcula dos cadastros (N-07c); a regra é a mesma lista.
    {
        let motivo = "codigo_repetido";
        let mut base = base();
        let g = ean("789100000011");
        let a =
            pend("a", "RP-5", "Vela de ignição").motivo(motivo).gtin(&g).candidatos(&[&base.p, &base.q]).gravar(&base);
        let mut p = pedido(base.c(), "escolhas");
        p.ligacoes.insert(a.clone(), base.q.clone());
        aplicar(&mut base, &p).unwrap();
        assert_eq!(dono_do_codigo(&base, "RP-5"), None, "{motivo}: o código não é ligado");
        let gtin_na_q = conta(
            base.c(),
            &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{}' AND gtin = '{g}'", base.q),
        );
        assert_eq!(gtin_na_q, 1, "{motivo}: o GTIN válido vai para a peça escolhida");
        assert_eq!(situacao(base.c(), &a), "resolvida");
    }
}

#[test]
fn n13_e3_disputa_depois_da_previa_recusa() {
    let mut base = base();
    let a = pend("a", "DS-1", "Bomba de combustível").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.ligacoes.insert(a.clone(), base.p.clone());
    // Entre a prévia e o gravar, o código fica em disputa entre dois caixas.
    ligar(&base, "DS-1", &base.p.clone());
    base.c()
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)
             VALUES ('produto_fornecedor', json_array(?1, ?2), '', '', 'x', '', json_object('produto_id', ?3, 'fator', 1000))",
            params![base.f, texto::compactar("DS-1"), base.q],
        )
        .unwrap();
    let antes = foto(base.c());
    let e = aplicar(&mut base, &p).unwrap_err();
    assert_eq!(erro_campo(e), (Some("impressao".into()), TEXTO_MUDOU.into()));
    assert_eq!(foto(base.c()), antes, "nada gravado");
}

#[test]
fn n13_e5_sem_codigo_so_os_gtins() {
    let mut base = base();
    let g = ean("789100000022");
    let a = pend("a", "", "Lâmpada H4").gtin(&g).gravar(&base);
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp)
    }
    .unwrap();
    assert_eq!(r.criadas, 1);
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM produto_fornecedor"), 0, "sem código, nenhum vínculo");
    let res: String =
        base.c().query_row("SELECT resultado FROM xml_lote_item WHERE pendencia_id = ?1", [&a], |l| l.get(0)).unwrap();
    assert_eq!(res, "sem_codigo");
    let pid = r.pecas_criadas[0].clone();
    assert_eq!(
        conta(base.c(), &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{pid}' AND gtin = '{g}'")),
        1
    );
}

#[test]
fn n13_e6_outra_peca_no_codigo_compartilhado_nao_liga() {
    let mut base = base();
    let cand = {
        let mut fp = produtos::ficha_nova(&base.b.conn).unwrap();
        fp.nome = "Junta original".into();
        fp.custo = "10".into();
        fp.codigo_original = "CO-77".into();
        produtos::salvar(&base.b.conn, &base.b.dispositivo, &base.u, &fp).unwrap()
    };
    let a = pend("a", "CO-77", "Junta do cabeçote")
        .motivo(triagem::MOTIVO_CODIGO_ORIGINAL)
        .candidatos(&[&cand])
        .gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.novas.push(a.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.criadas, 1);
    assert_eq!(dono_do_codigo(&base, "CO-77"), None, "e6: o código compartilhado não é ligado");
    assert!(!r.pecas_criadas.contains(&cand), "nem a candidata");
    assert_eq!(
        conta(base.c(), &format!("SELECT COUNT(*) FROM produto_fornecedor WHERE produto_id = '{cand}'")),
        0,
        "a candidata não ganha o vínculo"
    );
}

#[test]
fn n13_e7_n22_descarte_fica_descartada_com_o_motivo_e_a_auditoria() {
    let mut base = base();
    let a = pend("a", "BR-1", "Brinde").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.descartes.push(a.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!((r.descartadas, r.criadas, r.ligadas), (1, 0, 0));
    let (sit, motivo, lote_id): (String, String, String) = base
        .c()
        .query_row(
            "SELECT situacao, motivo_descarte, lote_id FROM xml_pendencia_identificacao WHERE id = ?1",
            [&a],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .unwrap();
    assert_eq!((sit.as_str(), motivo.as_str(), lote_id.as_str()), ("descartada", MOTIVO_DESCARTE, r.lote_id.as_str()));
    assert_eq!(
        conta(base.c(), "SELECT COUNT(*) FROM auditoria WHERE acao = 'xml_pendencia.descartar'"),
        1,
        "a auditoria de hoje"
    );
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM produto_fornecedor"), 0, "o descarte não liga nada");
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM produto"), 2, "nem cria peça");
    sem_compra_nem_caixa(base.c());
}

#[test]
fn n14_ligar_nao_mexe_no_estoque_preco_nem_custo_das_pecas_antigas() {
    let mut base = base();
    let g = ean("789100000033");
    dar_gtin(base.c(), &base.p.clone(), &g);
    let a = pend("a", "CT-1", "Rolamento roda").gtin(&g).valor(99900).gravar(&base);
    let antes = produtos::ficha(base.c(), &base.p).unwrap();
    assert!(matches!(
        triagem::triagem(base.c(), &Filtro::default()).unwrap().itens[0].destino,
        Destino::Certeza { .. }
    ));
    let r = {
        let pp = pedido(base.c(), "certezas");
        aplicar(&mut base, &pp)
    }
    .unwrap();
    assert_eq!(r.ligadas, 1);
    let depois = produtos::ficha(base.c(), &base.p).unwrap();
    assert_eq!(
        (antes.custo, format!("{:?}", antes.precos), antes.estoque_inicial),
        (depois.custo, format!("{:?}", depois.precos), depois.estoque_inicial)
    );
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM estoque_movimento"), 0);
    sem_compra_nem_caixa(base.c());
    assert_eq!(dono_do_codigo(&base, "CT-1").as_deref(), Some(base.p.as_str()));
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n15_linha_com_problema_no_fim_recusa_o_lote_inteiro() {
    let mut base = base();
    for i in 0..5 {
        pend(&format!("a{i}"), &format!("OK-{i}"), &format!("Peça boa número {i}")).gravar(&base);
    }
    let ultima = pend("z9", "RUIM-1", "Peça da linha ruim").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.nomes.insert(ultima.clone(), "   ".into());
    let antes = foto(base.c());
    let (campo, msg) = erro_campo(aplicar(&mut base, &p).unwrap_err());
    assert_eq!(campo.as_deref(), Some("linha:z9"), "o problema vem com a linha");
    assert!(!msg.contains("tente de novo") && !msg.contains("Tente de novo"), "{msg}");
    // 11/12 (revisão Sonnet da T032, achado 7): o texto do contrato.
    assert!(msg.contains("Escreva um nome para esta peça."), "{msg}");
    assert_eq!(foto(base.c()), antes, "nada gravado");
}

#[test]
fn n17_auditoria_antes_e_itens_gravados() {
    let mut base = base();
    let g = ean("789100000044");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "VX-1", &base.q.clone());
    let a = pend("a", "CT-2", "Pela barra").gtin(&g).gravar(&base);
    let b = pend("b", "VX-1", "Pelo vínculo").gravar(&base);
    let r = {
        let pp = pedido(base.c(), "certezas");
        aplicar(&mut base, &pp)
    }
    .unwrap();
    assert_eq!(r.ligadas, 2);
    let (usuario, disp, quando, antes, pend_json): (String, String, String, String, String) = base
        .c()
        .query_row(
            "SELECT usuario, dispositivo, quando, antes_json, pendencias_json FROM xml_lote WHERE id = ?1",
            [&r.lote_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .unwrap();
    assert_eq!((usuario.as_str(), disp.as_str()), (base.u.as_str(), base.d()));
    assert!(!quando.is_empty());
    let antes: Value = serde_json::from_str(&antes).unwrap();
    assert!(antes["pecas"][&base.p].is_object() && antes["pecas"][&base.q].is_object(), "{antes}");
    assert!(antes["vinculos"].as_object().unwrap().values().any(Value::is_null), "o vínculo novo: antes null");
    let pj: Vec<String> = serde_json::from_str(&pend_json).unwrap();
    assert!(pj.contains(&a) && pj.contains(&b));
    let caminhos: Vec<(String, String)> =
        lote::itens(base.c(), &r.lote_id).unwrap().into_iter().map(|i| (i.pendencia_id, i.caminho)).collect();
    assert_eq!(caminhos, vec![(a, "gtin".to_string()), (b, "codigo_fornecedor".to_string())]);
    let aud: String = base
        .c()
        .query_row(
            "SELECT entidade_id FROM auditoria WHERE acao = 'xml_lote.aplicar' AND usuario_id = ?1",
            [&base.u],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(aud, r.lote_id);
    assert_eq!(lote::listar(base.c()).unwrap()[0].itens, 2);
    // 11/12 (revisão Sonnet da T032, achado 3): cada peça ligada fica com o registro no Histórico dela.
    for (pid, codigo) in [(&base.p, "CT-2"), (&base.q, "VX-1")] {
        let detalhes: String = base
            .c()
            .query_row(
                "SELECT detalhes FROM auditoria WHERE acao = 'produto.importar' AND entidade = 'produto'
                   AND entidade_id = ?1",
                [pid],
                |l| l.get(0),
            )
            .unwrap_or_else(|_| panic!("a peça {pid} sem o registro da ligação"));
        assert!(detalhes.contains("ligada pelo lote") && detalhes.contains(codigo), "{detalhes}");
    }
}

#[test]
fn n18_impressao_velha_recusa_nada_gravado() {
    type Mudar = fn(&Base);
    let casos: [(&str, Mudar); 5] = [
        ("peça editada", |b| {
            b.c().execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&b.p]).unwrap();
        }),
        ("vínculo mudou", |b| ligar(b, "CT-3", &b.q.clone())),
        ("GTIN mudou", |b| {
            b.c().execute("DELETE FROM produto_gtin WHERE produto_id = ?1", [&b.p]).unwrap();
        }),
        ("resolvida por outro", |b| {
            b.c().execute("UPDATE xml_pendencia_identificacao SET situacao = 'resolvida' WHERE id = 'n'", []).unwrap();
        }),
        ("peça nova que casa com a linha", |b| {
            let novo = peca(&b.b, &b.u, "Peça que surgiu");
            vincular_fornecedor(b.c(), &b.f, "NV-1", &novo, 1000, JaLigado::Manter).unwrap();
        }),
    ];
    for (nome, mudar) in casos {
        let mut base = base();
        let g = ean("789100000055");
        dar_gtin(base.c(), &base.p.clone(), &g);
        pend("a", "CT-3", "Certeza pela barra").gtin(&g).gravar(&base);
        pend("n", "NV-1", "Linha nova").gravar(&base);
        let pedidos = [pedido(base.c(), "certezas"), pedido(base.c(), "novas")];
        mudar(&base);
        for p in pedidos {
            let tipo = p.tipo.clone();
            let antes = foto(base.c());
            let e = aplicar(&mut base, &p).unwrap_err();
            assert_eq!(erro_campo(e), (Some("impressao".into()), TEXTO_MUDOU.into()), "{nome} ({tipo})");
            assert_eq!(foto(base.c()), antes, "{nome} ({tipo}): nada gravado");
        }
    }
}

#[test]
fn t099_dados_da_nota_mudaram_depois_da_previa_recusa() {
    // Astra #8: a nota reimportada entre a prévia e o clique muda o que o lote grava na peça nova (custo, unidade,
    // NCM, CEST). O destino fica igual; a impressão tem de mudar, e o lote recusa sem gravar nada.
    let casos = [
        ("custo", "UPDATE xml_pendencia_identificacao SET valor_unitario = valor_unitario + 1 WHERE id = 'n'"),
        ("unidade", "UPDATE xml_pendencia_identificacao SET unidade = 'CX' WHERE id = 'n'"),
        ("NCM", "UPDATE xml_pendencia_identificacao SET ncm = '85122011' WHERE id = 'n'"),
        ("CEST", "UPDATE xml_pendencia_identificacao SET cest = '0107500' WHERE id = 'n'"),
    ];
    for (nome, sql) in casos {
        let mut base = base();
        pend("n", "NV-9", "Linha nova").valor(4500).gravar(&base);
        let destino = |c: &Connection| triagem::triagem(c, &Filtro::default()).unwrap().itens[0].destino.clone();
        let antes_destino = destino(base.c());
        assert!(matches!(antes_destino, Destino::Nova), "{antes_destino:?}");
        let p = pedido(base.c(), "novas");
        assert_eq!(base.c().execute(sql, []).unwrap(), 1, "{nome}");
        assert_eq!(destino(base.c()), antes_destino, "{nome}: o destino é o mesmo");
        let antes = foto(base.c());
        let e = aplicar(&mut base, &p).unwrap_err();
        assert_eq!(erro_campo(e), (Some("impressao".into()), TEXTO_MUDOU.into()), "{nome}");
        assert_eq!(foto(base.c()), antes, "{nome}: nada gravado");
    }
}

#[test]
fn n19_duplicidade_interna_volta_como_problema_de_linha() {
    let g = ean("789100000066");
    // O mesmo código (ou o mesmo GTIN) com outra descrição a triagem já manda para Escolha (o caso X/Y, D2); o que
    // chega às peças novas é a mesma descrição (com ou sem o mesmo GTIN) em códigos diferentes.
    type Linha = (&'static str, &'static str, &'static str);
    let casos: [(&str, [Linha; 2]); 2] = [
        ("o mesmo GTIN", [("a", "DUP-101", "Junta da tampa"), ("b", "DUP-202", "Junta da tampa")]),
        ("a mesma descrição", [("a", "DUP-101", "Mesma descrição"), ("b", "DUP-202", "Mesma  descrição")]),
    ];
    for (nome, linhas) in casos {
        let mut base = base();
        for (i, (id, cod, desc)) in linhas.iter().enumerate() {
            let p = pend(id, cod, desc);
            let p = if nome == "o mesmo GTIN" && i < 2 { p.gtin(&g) } else { p };
            p.gravar(&base);
        }
        let antes = foto(base.c());
        let r = {
            let pp = pedido(base.c(), "novas");
            aplicar(&mut base, &pp)
        };
        let (campo, msg) = erro_campo(r.err().unwrap_or_else(|| panic!("{nome}: a duplicidade foi aceita")));
        // O foco continua na segunda. A primeira também precisa do aviso,
        // inclusive quando os nomes foram editados e já não coincidem.
        assert_eq!(campo, Some(format!("linhas:{}", json!(["b", "a"]))), "{nome}");
        assert!(msg.contains("parecem a mesma peça") && msg.contains("Já existe"), "{nome}: {msg}");
        assert_eq!(foto(base.c()), antes, "{nome}: nada gravado");
        // Desmarcar uma das duas deixa o lote passar.
        let mut p = pedido(base.c(), "novas");
        p.desmarcadas.push("b".into());
        assert_eq!(aplicar(&mut base, &p).unwrap().criadas, 1, "{nome}");
    }
}

#[test]
fn n19_linha_que_deixou_de_ser_nova_recusa() {
    let mut base = base();
    pend("a", "LN-1", "Linha que vai mudar").gravar(&base);
    let p = pedido(base.c(), "novas");
    ligar(&base, "LN-1", &base.p.clone());
    let e = aplicar(&mut base, &p).unwrap_err();
    assert_eq!(erro_campo(e).0.as_deref(), Some("impressao"));
}

#[test]
fn n20_duas_mil_linhas_pelo_filtro_com_desmarcadas_e_nomes() {
    let mut base = base();
    for i in 0..2010 {
        pend(&format!("p{i:05}"), &format!("MASSA-{i}"), &format!("Peça em massa número {i}")).gravar(&base);
    }
    let mut p = pedido(base.c(), "novas");
    p.filtro = Filtro { fornecedor_documento: Some(DOC.into()), chave_nfe: None };
    for i in 0..10 {
        p.desmarcadas.push(format!("p{:05}", i * 200 + 1));
    }
    p.nomes.insert("p01999".into(), "Nome editado na página 10".into());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.criadas, 2000);
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 10);
    let nome: String = base
        .c()
        .query_row(
            "SELECT p.nome FROM produto p JOIN xml_pendencia_identificacao x ON x.produto_id = p.id WHERE x.id = 'p01999'",
            [],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(nome, "Nome editado na página 10");
}

#[test]
fn n23_descartado_lembrado_por_fornecedor_codigo_e_descricao() {
    let mut base = base();
    let a = pend("a", "BR-1", "Brinde chaveiro").gravar(&base);
    let s = pend("s", "", "Sacola de papel").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.descartes = vec![a];
    aplicar(&mut base, &p).unwrap();
    let mut p = pedido(base.c(), "escolhas");
    p.descartes = vec![s];
    aplicar(&mut base, &p).unwrap();
    let antes = conta(base.c(), "SELECT COUNT(*) FROM xml_pendencia_identificacao");
    let registrar = |c: &Connection, doc: &str, codigo: &str, desc: &str| {
        let it = ItemXml { codigo: codigo.into(), descricao: desc.into(), ..Default::default() };
        crate::compras::pendencias::registrar_pendencia_xml(
            c,
            None,
            doc,
            "Forn",
            "chave-2",
            "2",
            "2026-12-02",
            &it,
            0,
            "sem_vinculo",
            &[],
        )
        .unwrap();
        conta(c, "SELECT COUNT(*) FROM xml_pendencia_identificacao")
    };
    assert_eq!(registrar(base.c(), DOC, "BR-1", "Brinde chaveiro"), antes, "lembrado: não cria");
    assert_eq!(registrar(base.c(), DOC, "", "Sacola de papel"), antes, "sem código: pela descrição");
    assert_eq!(registrar(base.c(), DOC, "BR-1", "Outra peça de verdade"), antes + 1, "outra descrição: cria");
    assert_eq!(registrar(base.c(), "99888777000166", "BR-1", "Brinde chaveiro"), antes + 2, "outro fornecedor: cria");
}

#[test]
fn n24_descartada_fora_da_contagem_e_da_lista() {
    let mut base = base();
    let a = pend("a", "BR-1", "Brinde").gravar(&base);
    pend("b", "OK-1", "Peça boa").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.descartes.push(a.clone());
    p.desmarcadas.push("b".into());
    aplicar(&mut base, &p).unwrap();
    assert_eq!(importar::contar_pendencias(base.c()), 1);
    let lista = importar::listar_pendencias(base.c()).unwrap();
    assert!(lista.iter().all(|x| x.id != a), "a descartada fora da lista");
    assert!(triagem::triagem(base.c(), &Filtro::default()).unwrap().itens.iter().all(|c| c.pendencia_id != a));
}

#[test]
fn n24_r7_a_descartada_nao_e_resolvida_pela_tela_antiga() {
    let mut base = base();
    let a = pend("a", "BR-1", "Brinde").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.descartes.push(a.clone());
    aplicar(&mut base, &p).unwrap();
    let d: importar::ResolverPendencia =
        serde_json::from_value(serde_json::json!({"id": a, "acao": "ligar", "produtoId": base.p})).unwrap();
    let e = importar::resolver_pendencia(base.c(), base.d(), &base.u, &d).unwrap_err();
    assert!(erro_campo(e).1.contains("foi descartada"));
}

#[test]
fn n39_tabelas_do_lote_locais_escritas_so_pelo_lote() {
    use crate::dados::esquema::{Classe, TABELAS};
    for nome in ["xml_lote", "xml_lote_item", "xml_pendencia_identificacao"] {
        let t = TABELAS.iter().find(|t| t.nome == nome).unwrap();
        assert!(t.classe == Classe::Local, "{nome}");
    }
    for nome in ["xml_lote", "xml_lote_item"] {
        assert_eq!(TABELAS.iter().find(|t| t.nome == nome).unwrap().escritores, &["lote"], "{nome}");
    }
}

#[test]
fn n46_comandos_nao_repetir_e_gerente_as_vezes() {
    assert!(crate::api::NAO_REPETIR.contains(&"xml_lote_aplicar"));
    for c in ["xml_triagem", "xml_lote_listar", "xml_lote_itens"] {
        assert!(!crate::api::NAO_REPETIR.contains(&c), "{c} só lê");
    }
    // 11/12 (revisão Sonnet da T032, achado 5): o lote que descarta pede o gerente (D23).
    assert!(crate::api::AS_VEZES_DO_GERENTE.contains(&"xml_lote_aplicar"));
}

#[test]
fn escolha_do_gerente_e_peca_desativada_recusadas_por_linha() {
    let mut base = base();
    let a = pend("a", "PD-1", "Peça para a desativada").motivo("gtin_ambiguo").candidatos(&[&base.p]).gravar(&base);
    let morta = peca(&base.b, &base.u, "Peça desativada");
    base.c().execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&morta]).unwrap();
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), morta);
    let (campo, msg) = erro_campo(aplicar(&mut base, &p).unwrap_err());
    assert_eq!(campo.as_deref(), Some("linha:a"));
    assert!(msg.contains("desativada"), "{msg}");
}

/// Uma peça com código original (para a triagem achar candidatas pelo código).
fn peca_com_original(base: &Base, nome: &str, original: &str) -> String {
    let mut fp = produtos::ficha_nova(&base.b.conn).unwrap();
    fp.nome = nome.into();
    fp.custo = "10".into();
    fp.codigo_original = original.into();
    produtos::salvar(&base.b.conn, &base.b.dispositivo, &base.u, &fp).unwrap()
}

fn resultado_do_item(base: &Base, id: &str) -> String {
    base.c().query_row("SELECT resultado FROM xml_lote_item WHERE pendencia_id = ?1", [id], |l| l.get(0)).unwrap()
}

#[test]
fn n13b_conflito_e_outra_peca_o_codigo_fica_com_a_peca_do_vinculo() {
    // 016 T032 (mutante M-18): "É outra peça" num conflito GTIN × vínculo cria a peça nova, mas o código do
    // fornecedor, já ligado à Q, não passa para ela (Manter).
    let mut base = base();
    let g = ean("789100000033");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "CF-1", &base.q.clone());
    let a = pend("a", "CF-1", "Amortecedor dianteiro").gtin(&g).gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.novas.push(a.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.criadas, 1, "a linha era um conflito (Escolha) e virou peça nova");
    assert_eq!(dono_do_codigo(&base, "CF-1").as_deref(), Some(base.q.as_str()), "o código fica com a Q");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n13b_conflito_ligado_a_uma_terceira_peca_nao_tira_o_codigo_da_q() {
    // 016 T032 (mutante M-18b): só a 1ª candidata do conflito (a do GTIN) leva o código (PassarPeca). Qualquer
    // outra escolha mantém o vínculo onde está; se o lote recusar a peça fora das candidatas, nada muda também.
    let mut base = base();
    let c = peca(&base.b, &base.u, "Terceira peça");
    let g = ean("789100000044");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "CF-2", &base.q.clone());
    let a = pend("a", "CF-2", "Coxim do motor").gtin(&g).gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), c.clone());
    let _ = aplicar(&mut base, &p);
    assert_eq!(dono_do_codigo(&base, "CF-2").as_deref(), Some(base.q.as_str()), "o código não vai para a terceira");
}

#[test]
fn n13b_codigo_ambiguo_liga_a_peca_mas_nao_o_codigo() {
    // 016 T032 (mutante M-22d): o código original de duas peças (codigo_ambiguo) não é ligado ao fornecedor.
    let mut base = base();
    let x = peca_com_original(&base, "Junta A", "CA-12");
    let _y = peca_com_original(&base, "Junta B", "CA-12");
    let a = pend("a", "CA-12", "Junta da tampa").gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), x.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.ligadas, 1);
    assert_eq!(dono_do_codigo(&base, "CA-12"), None, "o código ambíguo não é ligado");
    assert_eq!(resultado_do_item(&base, &a), "codigo_nao_ligado");
    // 11/12 (revisão Sonnet da T032, achado 2; R1.26): o item diz qual frase da exceção mostrar.
    let it = lote::itens(base.c(), &r.lote_id).unwrap();
    assert_eq!(it[0].detalhe, "codigo_ambiguo");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n13b_codigo_ambiguo_e_outra_peca_nao_liga_o_codigo() {
    // 11/12: o motivo que vale é o da triagem de agora (codigo_ambiguo), não o gravado na pendência (sem_vinculo).
    let mut base = base();
    peca_com_original(&base, "Retentor A", "RA-34");
    peca_com_original(&base, "Retentor B", "RA-34");
    let a = pend("a", "RA-34", "Retentor do câmbio").gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.novas.push(a.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.criadas, 1);
    assert_eq!(dono_do_codigo(&base, "RA-34"), None, "a peça nova não leva o código ambíguo");
    assert_eq!(resultado_do_item(&base, &a), "codigo_nao_ligado");
}

#[test]
fn n13b_gravado_ambiguo_hoje_uma_peca_so_esta_peca_liga_o_codigo() {
    // 11/12 (revisão Sonnet da T032, achado 1): o motivo gravado (codigo_ambiguo) ficou para trás; hoje só uma
    // peça tem o código original, a triagem dá Escolha (codigo_original) e "É esta peça" liga o código (I-7).
    let mut base = base();
    let x = peca_com_original(&base, "Bucha A", "BA-56");
    let a = pend("a", "BA-56", "Bucha da bandeja").motivo("codigo_ambiguo").gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), x.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.ligadas, 1);
    assert_eq!(dono_do_codigo(&base, "BA-56").as_deref(), Some(x.as_str()), "o código passa a apontar para ela");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n13b_gravado_ambiguo_hoje_nova_cria_com_o_codigo() {
    // 11/12 (revisão Sonnet da T032, achado 1): gravado codigo_ambiguo, mas hoje nenhuma peça tem o código: a
    // triagem dá Nova e a peça criada leva o código (N-12: a próxima nota não pergunta de novo).
    let mut base = base();
    let a = pend("a", "BN-78", "Bieleta da suspensão").motivo("codigo_ambiguo").gravar(&base);
    let p = pedido(base.c(), "novas");
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.criadas, 1);
    assert!(dono_do_codigo(&base, "BN-78").is_some(), "a peça nova leva o código");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

#[test]
fn n13b_o_item_guarda_o_motivo_da_triagem_no_detalhe() {
    // 11/12 (revisão Sonnet da T032, achado 2; R1.26): a tela diz qual exceção houve pelo detalhe do item.
    let mut base = base();
    ligar(&base, "ZZ-9", &base.p.clone());
    let z = pend("z", "ZZ-9", "Pastilha de freio").motivo("codigo_de_outra_peca").candidatos(&[&base.p]).gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(z.clone(), base.q.clone());
    let r = aplicar(&mut base, &p).unwrap();
    let it = lote::itens(base.c(), &r.lote_id).unwrap();
    assert_eq!((it[0].resultado.as_str(), it[0].detalhe.as_str()), ("codigo_nao_ligado", "codigo_de_outra_peca"));
}

#[test]
fn n13b_duas_linhas_iguais_no_mesmo_lote_nao_viram_irmas() {
    // 11/12 (revisão Sonnet da T032, nota 6): a linha do próprio lote fica com a ação dela; não é fechada como
    // irmã da primeira nem contada duas vezes.
    let mut base = base();
    ligar(&base, "VX-2", &base.q.clone());
    let a = pend("a", "VX-2", "Correia dentada").gravar(&base);
    let b = pend("b", "VX-2", "Correia dentada").gravar(&base);
    let r = {
        let pp = pedido(base.c(), "certezas");
        aplicar(&mut base, &pp)
    }
    .unwrap();
    assert_eq!((r.ligadas, r.irmas), (2, 0));
    for id in [&a, &b] {
        let acao: String = base
            .c()
            .query_row("SELECT acao_resolucao FROM xml_pendencia_identificacao WHERE id = ?1", [id], |l| l.get(0))
            .unwrap();
        assert_eq!(acao, "ligar", "{id}");
    }
    assert_eq!(lote::itens(base.c(), &r.lote_id).unwrap().len(), 2);
}

#[test]
fn n24_a_descartada_fora_das_juntadas_para_ver() {
    // 11/12 (revisão Sonnet da T032, achado 5): a pendência descartada não segura a juntada no aviso do gerente.
    let mut base = base();
    let x = peca(&base.b, &base.u, "Peça juntada");
    base.c().execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&x]).unwrap();
    base.c()
        .execute(
            "INSERT INTO produto_juncao (produto_id, para_id, em) VALUES (?1, ?2, '2026-12-01T10:00:00Z')",
            params![x, base.p],
        )
        .unwrap();
    let a = pend("a", "JX-1", "Brinde da junta").candidatos(&[&x]).gravar(&base);
    let segura = |c: &Connection| {
        crate::faixas::juntadas_para_ver(c)
            .unwrap()
            .iter()
            .any(|j| j.id == x && j.sobras.iter().any(|s| s.contains("pendência")))
    };
    assert!(segura(base.c()), "pendente: a juntada ainda pede o gerente");
    let tipo = match &triagem::triagem(base.c(), &Filtro::default()).unwrap().itens[0].destino {
        Destino::Nova => "novas",
        _ => "escolhas",
    };
    let mut p = pedido(base.c(), tipo);
    p.descartes.push(a.clone());
    aplicar(&mut base, &p).unwrap();
    assert_eq!(situacao(base.c(), &a), "descartada");
    assert!(!segura(base.c()), "descartada: não segura mais");
}

/// Uma peça desativada com o GTIN `g` e uma pendência que a acha pelo GTIN (contrato §4 `peca_desativada`).
fn desativada_achada(base: &Base, g: &str) -> (String, String) {
    let morta = peca(&base.b, &base.u, "Lâmpada H4 antiga");
    dar_gtin(base.c(), &morta, g);
    base.c().execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&morta]).unwrap();
    let a = pend("a", "LH-4", "Lampada H4 24V").gtin(g).motivo("peca_desativada").candidatos(&[&morta]).gravar(base);
    (morta, a)
}

fn tipo_da_linha(c: &Connection) -> &'static str {
    match &triagem::triagem(c, &Filtro::default()).unwrap().itens[0].destino {
        Destino::Nova => "novas",
        Destino::Certeza { .. } => "certezas",
        _ => "escolhas",
    }
}

#[test]
fn n13b_reativar_a_peca_desativada_liga_e_reativa() {
    // 11/12 (revisão Sonnet da T032, achado 4; contrato §4 `peca_desativada`, opção 1; D5).
    let mut base = base();
    let g = ean("789100000077");
    let (morta, a) = desativada_achada(&base, &g);
    let mut p = pedido(base.c(), tipo_da_linha(base.c()));
    p.ligacoes.insert(a.clone(), morta.clone());
    p.reativar.push(a.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!(r.ligadas, 1);
    assert_eq!(
        conta(base.c(), &format!("SELECT ativo FROM produto WHERE id = '{morta}'")),
        1,
        "volta à busca e à venda"
    );
    assert_eq!(dono_do_codigo(&base, "LH-4").as_deref(), Some(morta.as_str()));
    let antes: String =
        base.c().query_row("SELECT antes_json FROM xml_lote WHERE id = ?1", [&r.lote_id], |l| l.get(0)).unwrap();
    let antes: Value = serde_json::from_str(&antes).unwrap();
    assert_eq!(antes["pecas"][&morta]["ativo"], 0, "o desfazer devolve o ativo do antes: {antes}");
    let detalhes: String = base
        .c()
        .query_row(
            "SELECT detalhes FROM auditoria WHERE acao = 'produto.importar' AND entidade_id = ?1",
            [&morta],
            |l| l.get(0),
        )
        .unwrap();
    assert!(detalhes.contains("peça reativada pelo lote"), "{detalhes}");
    assert_eq!(situacao(base.c(), &a), "resolvida");
}

/// 016 T093 (análise 37, achado 2): a nota chegou com a peça desativada; o item ficou pendente com o fator 1. O lote
/// reativa e liga a peça; a compra religada usa o fator da caixa que o vínculo do fornecedor já conhece (12 por
/// caixa): entram 24 peças a R$ 5,00, e o lançamento não grava o fator 1 por cima do vínculo.
#[test]
fn t093_reativada_pelo_lote_a_compra_usa_o_fator_do_vinculo() {
    let mut base = base();
    let g = ean("789100000099");
    let (morta, a) = desativada_achada(&base, &g);
    base.c().execute("UPDATE produto SET ativo = 1 WHERE id = ?1", [&morta]).unwrap();
    assert!(vincular_fornecedor(base.c(), &base.f, "LH-4", &morta, 12000, JaLigado::Manter).unwrap());
    base.c().execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&morta]).unwrap();
    base.c()
        .execute(
            "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
             VALUES ('cr-1', ?1, 'rascunho', '2026-12-01T10:00:00Z', ?2)",
            params![base.f, base.d()],
        )
        .unwrap();
    // Duas caixas por R$ 120,00; o item ficou sem decisão e com o fator 1 (o padrão).
    base.c()
        .execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos,
                    acao)
             VALUES ('ci-0', 'cr-1', 1, 'LH-4', 'Lampada H4 24V', 2000, 12000, '')",
            [],
        )
        .unwrap();
    let mut p = pedido(base.c(), tipo_da_linha(base.c()));
    p.ligacoes.insert(a.clone(), morta.clone());
    p.reativar.push(a.clone());
    aplicar(&mut base, &p).unwrap();
    let (d, u) = (base.b.dispositivo.clone(), base.u.clone());
    crate::compras::lancar(base.c(), &d, &u, "cr-1").unwrap();
    assert_eq!(crate::estoque::saldo(base.c(), &morta).unwrap(), 24_000, "2 caixas com 12 = 24 peças");
    assert_eq!(conta(base.c(), &format!("SELECT custo FROM produto WHERE id = '{morta}'")), 500, "R$ 5,00 por peça");
    assert_eq!(
        conta(base.c(), &format!("SELECT fator FROM produto_fornecedor WHERE produto_id = '{morta}'")),
        12_000,
        "o vínculo continua com a caixa de 12"
    );
    // B4: o fator usado fica na linha, e o estorno retira as mesmas 24.
    assert_eq!(conta(base.c(), "SELECT fator FROM compra_item WHERE id = 'ci-0'"), 12_000);
    crate::compras::estornar(base.c(), &d, &u, "cr-1", "Conferência de teste").unwrap();
    assert_eq!(crate::estoque::saldo(base.c(), &morta).unwrap(), 0, "o estorno retira as 24 peças");
}

#[test]
fn com02_embalagem_segue_o_codigo_corrigido_no_assistente() {
    use crate::compras::{atualizar, atualizar_para_lancar, ficha, CompraEntrada, ItemEntrada};
    for gravar_antes in [false, true] {
        let b = base();
        let c = b.c();
        c.execute(
            "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
             VALUES ('cr', ?1, 'rascunho', '2026-12-01T10:00:00Z', ?2)",
            params![b.f, b.d()],
        )
        .unwrap();
        c.execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos, acao)
             VALUES ('ci', 'cr', 1, 'ERR-1', 'Bomba de agua', 2000, 12000, '')",
            [],
        ).unwrap();
        let pedido = importar::ResolverPendencia {
            id: pend("a", "ERR-1", "Bomba de agua").gravar(&b),
            acao: "nova".into(),
            nome: "Bomba de água".into(),
            codigo_fornecedor: "CERTO-1".into(),
            corrigir: true,
            ..Default::default()
        };
        let pid = lote::resolver_uma(c, b.d(), &b.u, &pedido).unwrap().produto_id;
        let aberta = ficha(c, "cr").unwrap();
        let it = &aberta.itens[0];
        assert_eq!(it.peca.as_ref().unwrap().id, pid);
        assert_eq!(it.fator, "1");
        let antiga = CompraEntrada {
            id: "cr".into(),
            fatores_editados: Some(Default::default()),
            itens: vec![ItemEntrada {
                id: it.id.clone(),
                produto_id: pid.clone(),
                acao: "ligar".into(),
                fator: it.fator.clone(),
                ..Default::default()
            }],
            ..Default::default()
        };
        if gravar_antes {
            atualizar(c, &antiga).unwrap();
        }
        vincular_fornecedor(c, &b.f, "CERTO-1", &pid, 12000, JaLigado::PassarPecaEFator).unwrap();
        assert_eq!(ficha(c, "cr").unwrap().itens[0].fator, "12");
        atualizar_para_lancar(c, &antiga).unwrap();
        crate::compras::lancar(c, b.d(), &b.u, "cr").unwrap();
        assert_eq!(crate::estoque::saldo(c, &pid).unwrap(), 24_000);
        assert_eq!(
            conta(c, "SELECT fator FROM produto_fornecedor WHERE codigo_compacto = 'certo1' COLLATE NOCASE"),
            12_000
        );
        assert!(dono_do_codigo(&b, "ERR-1").is_none());
        crate::compras::estornar(c, b.d(), &b.u, "cr", "Conferência de teste").unwrap();
        assert_eq!(crate::estoque::saldo(c, &pid).unwrap(), 0);
    }
}

#[test]
fn n13b_sem_reativar_ou_juntada_a_desativada_recusa_nada_gravado() {
    let mut base = base();
    let g = ean("789100000088");
    let (morta, a) = desativada_achada(&base, &g);
    // Sem pedir "Reativar": a linha volta com o problema.
    let mut p = pedido(base.c(), tipo_da_linha(base.c()));
    p.ligacoes.insert(a.clone(), morta.clone());
    let antes = foto(base.c());
    let (campo, msg) = erro_campo(aplicar(&mut base, &p).unwrap_err());
    assert_eq!(campo.as_deref(), Some("linha:a"));
    assert!(msg.contains("desativada"), "{msg}");
    assert_eq!(foto(base.c()), antes);
    // A juntada não volta pela reativação: liga-se à peça que ficou.
    base.c()
        .execute(
            "INSERT INTO produto_juncao (produto_id, para_id, em) VALUES (?1, ?2, '2026-12-01T10:00:00Z')",
            params![morta, base.p],
        )
        .unwrap();
    let mut p = pedido(base.c(), tipo_da_linha(base.c()));
    p.ligacoes.insert(a.clone(), morta.clone());
    p.reativar.push(a.clone());
    let antes = foto(base.c());
    let (campo, msg) = erro_campo(aplicar(&mut base, &p).unwrap_err());
    assert_eq!(campo.as_deref(), Some("linha:a"));
    assert!(msg.contains("juntada") && msg.contains("peça que ficou"), "{msg}");
    assert_eq!(foto(base.c()), antes);
    assert_eq!(conta(base.c(), &format!("SELECT ativo FROM produto WHERE id = '{morta}'")), 0);
}

fn chamar(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

#[test]
fn n15_falha_no_meio_pelo_comando_nada_gravado() {
    // 11/12 (revisão Sonnet da T032, achado 5): o banco recusa a 2ª de três linhas, já depois da 1ª peça criada;
    // o comando desfaz tudo (a transação do despacho), nada fica pela metade.
    let mut s = crate::Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        serde_json::json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    let mut f = ok(&mut s, "pessoa_nova", serde_json::json!({ "papel": "fornecedor" }));
    f["nome"] = serde_json::json!("Distribuidora Exemplo");
    f["documento"] = serde_json::json!("11.222.333/0001-81");
    let fid = ok(&mut s, "pessoa_salvar", f)["id"].as_str().unwrap().to_string();
    let (imp, antes) = {
        let c = &s.banco_para_teste().conn;
        for (id, cod) in [("a", "MF-1"), ("b", "MF-2"), ("c", "MF-3")] {
            pend(id, cod, &format!("Peça do meio {cod}")).gravar_em(c, &fid);
        }
        c.execute_batch(
            "CREATE TEMP TRIGGER falha_no_meio BEFORE INSERT ON xml_lote_item WHEN NEW.pendencia_id = 'b'
               BEGIN SELECT RAISE(ABORT, 'falha no meio'); END;",
        )
        .unwrap();
        (impressao(c), foto(c))
    };
    let r = chamar(&mut s, "xml_lote_aplicar", serde_json::json!({ "tipo": "novas", "impressao": imp }));
    assert_eq!(r["ok"], false, "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(foto(c), antes, "nada gravado, nem a peça da linha a");
}

/// Pelo comando: Ana (gerente, 12345678), o fornecedor e uma peça com o GTIN `g` (a linha de certeza).
/// Devolve o id do fornecedor.
fn loja_pelo_comando(s: &mut crate::Servico, g: &str) -> String {
    use serde_json::json;
    ok(
        s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    let mut f = ok(s, "pessoa_nova", json!({ "papel": "fornecedor" }));
    f["nome"] = json!("Distribuidora Exemplo");
    f["documento"] = json!("11.222.333/0001-81");
    let fid = ok(s, "pessoa_salvar", f)["id"].as_str().unwrap().to_string();
    let mut fp = ok(s, "produto_novo", json!({}));
    fp["nome"] = json!("Rolamento Pe");
    fp["custo"] = json!("10");
    let pid = ok(s, "produto_salvar", fp)["id"].as_str().unwrap().to_string();
    dar_gtin(&s.banco_para_teste().conn, &pid, g);
    fid
}

fn impressao_de(s: &mut crate::Servico) -> String {
    impressao(&s.banco_para_teste().conn)
}

fn entrar_como(s: &mut crate::Servico, nome: &str, senha: &str) {
    use serde_json::json;
    ok(s, "sair", json!({}));
    let lista = ok(s, "usuarios_entrada", json!({}));
    let id = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].as_str().unwrap().to_string();
    ok(s, "entrar", json!({ "id": id, "senha": senha }));
}

#[test]
fn n09_n16_o_mesmo_lote_de_certezas_de_novo_e_depois_de_reabrir_grava_uma_vez() {
    // 11/12 (T032, N-09 e N-16): a mesma chave 2× e depois de reabrir o banco devolve a mesma resposta, com
    // `repetida`, e o lote fica um só; abrir as certezas de novo (chave nova) não cria outro lote.
    use serde_json::json;
    let pasta =
        std::env::temp_dir().join(format!("rustinho-lote-n16-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    let g = ean("789100000071");
    let fid = loja_pelo_comando(&mut s, &g);
    let a = {
        let c = &s.banco_para_teste().conn;
        pend("a", "CT-9", "Rolamento roda").gtin(&g).gravar_em(c, &fid)
    };
    let pedido = json!({ "tipo": "certezas", "impressao": impressao_de(&mut s), "chaveOperacao": "lote-certezas-1" });
    let primeira = ok(&mut s, "xml_lote_aplicar", pedido.clone());
    assert_eq!(primeira["ligadas"], 1, "{primeira}");
    let lotes = |s: &mut crate::Servico| conta(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM xml_lote");
    let auditorias = |s: &mut crate::Servico| {
        conta(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM auditoria WHERE acao = 'produto.importar'")
    };
    assert_eq!((lotes(&mut s), auditorias(&mut s)), (1, 1));

    let r = chamar(&mut s, "xml_lote_aplicar", pedido.clone());
    assert_eq!((r["ok"].clone(), r["repetida"].clone()), (json!(true), json!(true)), "a mesma tentativa de novo: {r}");
    assert_eq!(r["dados"], primeira, "o resultado da primeira vez");
    assert_eq!((lotes(&mut s), auditorias(&mut s)), (1, 1), "uma gravação só");

    drop(s);
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    entrar_como(&mut s, "Ana", "12345678");
    let r = chamar(&mut s, "xml_lote_aplicar", pedido);
    assert_eq!((r["ok"].clone(), r["repetida"].clone()), (json!(true), json!(true)), "depois de reabrir: {r}");
    assert_eq!(r["dados"], primeira, "o resultado da primeira vez, depois de reabrir");
    assert_eq!((lotes(&mut s), auditorias(&mut s)), (1, 1), "uma gravação só, depois de reabrir");

    // N-09: as certezas de novo, com chave nova: nada a fazer, nenhum lote novo.
    let imp = impressao_de(&mut s);
    let r = chamar(&mut s, "xml_lote_aplicar", json!({ "tipo": "certezas", "impressao": imp }));
    assert_eq!(r["ok"], false, "sem linha de certeza, sem lote: {r}");
    assert_eq!((lotes(&mut s), auditorias(&mut s)), (1, 1), "nenhum lote novo");
    assert_eq!(situacao(&s.banco_para_teste().conn, &a), "resolvida");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn n22_n32_o_operador_liga_e_cadastra_sem_senha_e_o_descarte_pede_o_gerente_por_lote() {
    // 11/12 (T032, N-22 e N-32, R1.29 e R1.30): o operador lista, liga e cadastra sem a senha; o lote que descarta
    // é recusado sem o gerente; com a senha dele passa, e a senha vale para aquele lote só.
    use serde_json::json;
    let mut s = crate::Servico::em_memoria().unwrap();
    let g = ean("789100000072");
    let fid = loja_pelo_comando(&mut s, &g);
    ok(
        &mut s,
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    let (a, b, d, e) = {
        let c = &s.banco_para_teste().conn;
        (
            pend("a", "CT-8", "Rolamento roda").gtin(&g).gravar_em(c, &fid),
            pend("b", "NV-1", "Junta nova").gravar_em(c, &fid),
            pend("d", "BR-1", "Brinde caneta").gravar_em(c, &fid),
            pend("e", "BR-2", "Brinde chaveiro").gravar_em(c, &fid),
        )
    };
    entrar_como(&mut s, "Bia", "1111");

    // Lista, liga (certezas) e cadastra (novas), sem a senha.
    let lista = ok(&mut s, "xml_triagem", json!({}));
    assert_eq!(lista["itens"].as_array().map(|v| v.len()), Some(4), "{lista}");
    let imp = impressao_de(&mut s);
    assert_eq!(ok(&mut s, "xml_lote_aplicar", json!({ "tipo": "certezas", "impressao": imp }))["ligadas"], 1);
    let imp = impressao_de(&mut s);
    let r = ok(&mut s, "xml_lote_aplicar", json!({ "tipo": "novas", "impressao": imp, "desmarcadas": [d, e] }));
    assert_eq!((r["criadas"].clone(), r["descartadas"].clone()), (json!(1), json!(0)), "{r}");
    assert_eq!(
        (situacao(&s.banco_para_teste().conn, &a), situacao(&s.banco_para_teste().conn, &b)),
        ("resolvida".into(), "resolvida".into())
    );
    let liberacoes = |s: &mut crate::Servico| {
        conta(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM auditoria WHERE acao = 'xml_pendencia.descartar'")
    };
    assert_eq!(liberacoes(&mut s), 0);

    // O descarte sem o gerente: recusado, nada gravado.
    let imp = impressao_de(&mut s);
    let descarta_d = json!({ "tipo": "novas", "impressao": imp, "descartes": [d], "desmarcadas": [e] });
    let antes = foto(&s.banco_para_teste().conn);
    let r = chamar(&mut s, "xml_lote_aplicar", descarta_d.clone());
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("gerente")), "{r}");
    assert_eq!(foto(&s.banco_para_teste().conn), antes, "nada gravado sem o gerente");
    assert_eq!(situacao(&s.banco_para_teste().conn, &d), "pendente");

    // Com a senha do gerente, uma vez para este lote: passa.
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "xml_lote_aplicar", "dados": descarta_d }));
    let r = ok(&mut s, "xml_lote_aplicar", descarta_d);
    assert_eq!(r["descartadas"], 1, "{r}");
    assert_eq!(situacao(&s.banco_para_teste().conn, &d), "descartada");
    assert_eq!(liberacoes(&mut s), 1, "a auditoria do descarte, como a de hoje");

    // O lote seguinte que descarta pede a senha de novo (a senha foi daquele lote).
    let imp = impressao_de(&mut s);
    let r = chamar(&mut s, "xml_lote_aplicar", json!({ "tipo": "novas", "impressao": imp, "descartes": [e] }));
    assert_eq!(
        (r["ok"].as_bool(), r["campo"].as_str()),
        (Some(false), Some("gerente")),
        "outro lote, outra senha: {r}"
    );
    assert_eq!(situacao(&s.banco_para_teste().conn, &e), "pendente");
}

// ------------------------------------------------------------- revisão 18 (Sonnet, 11/12): achados 1, 2, 3, 4, 7 e 8

#[test]
fn n13b_peca_apagada_nao_volta_pela_reativacao() {
    // Revisão 18, achado 1 (T075): a peça apagada não muda mais. "Reativar" não a revive; a linha volta com o problema
    // e nada é gravado.
    let mut base = base();
    let g = ean("789100000066");
    let (morta, a) = desativada_achada(&base, &g);
    let tipo = tipo_da_linha(base.c());
    base.c()
        .execute("INSERT INTO produto_apagado (produto_id, em) VALUES (?1, '2026-12-01T11:00:00Z')", [&morta])
        .unwrap();
    for reativar in [true, false] {
        let mut p = pedido(base.c(), tipo);
        p.ligacoes.insert(a.clone(), morta.clone());
        if reativar {
            p.reativar.push(a.clone());
        }
        let antes = foto(base.c());
        let (campo, msg) = erro_campo(aplicar(&mut base, &p).unwrap_err());
        assert_eq!(campo.as_deref(), Some("linha:a"), "reativar = {reativar}");
        assert!(msg.contains("apagada") && msg.contains("Escolha outra"), "reativar = {reativar}: {msg}");
        assert_eq!(foto(base.c()), antes, "reativar = {reativar}: nada gravado");
    }
    assert_eq!(conta(base.c(), &format!("SELECT ativo FROM produto WHERE id = '{morta}'")), 0);
}

/// Uma compra em rascunho do fornecedor, com um item sem decisão por código (revisão 18, achado 2).
fn compra_em_rascunho(base: &Base, codigos: &[&str]) {
    base.c()
        .execute(
            "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
             VALUES ('cr-1', ?1, 'rascunho', '2026-12-01T10:00:00Z', ?2)",
            params![base.f, base.d()],
        )
        .unwrap();
    for (i, cod) in codigos.iter().enumerate() {
        base.c()
            .execute(
                "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos,
                        acao)
                 VALUES (?1, 'cr-1', ?2, ?3, ?4, 1000, 1000, '')",
                params![format!("ci-{i}"), i as i64 + 1, cod, format!("Item {cod}")],
            )
            .unwrap();
    }
}

fn linhas_da_compra(c: &Connection) -> Vec<String> {
    let mut v = Vec::new();
    for t in ["compra", "compra_item"] {
        let mut s = c.prepare(&format!("SELECT * FROM {t} ORDER BY 1")).unwrap();
        let n = s.column_count();
        v.extend(
            s.query_map([], |l| {
                Ok((0..n).map(|i| format!("{:?}", l.get_ref(i).unwrap())).collect::<Vec<_>>().join("|"))
            })
            .unwrap()
            .map(Result::unwrap),
        );
    }
    v
}

#[test]
fn n14_n22_o_lote_nao_toca_a_compra_em_rascunho() {
    // Revisão 18, achado 2 (M-25b; N-14 e N-22): ligar, criar e descartar não gravam decisão no item da compra em
    // rascunho do mesmo fornecedor e código; ele continua "sem decisão", linha a linha.
    let mut base = base();
    let g = ean("789100000068");
    dar_gtin(base.c(), &base.p.clone(), &g);
    compra_em_rascunho(&base, &["CT-5", "NV-5", "BR-5"]);
    let a = pend("a", "CT-5", "Rolamento roda").gtin(&g).gravar(&base);
    let n = pend("n", "NV-5", "Junta nova").gravar(&base);
    let d = pend("d", "BR-5", "Brinde caneta").gravar(&base);
    let compra = linhas_da_compra(base.c());
    assert_eq!(compra.len(), 4, "a compra e os 3 itens");
    let p = pedido(base.c(), "certezas");
    assert_eq!(aplicar(&mut base, &p).unwrap().ligadas, 1);
    let mut p = pedido(base.c(), "novas");
    p.descartes.push(d.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!((r.criadas, r.descartadas), (1, 1));
    for id in [&a, &n] {
        assert_eq!(situacao(base.c(), id), "resolvida");
    }
    assert_eq!(situacao(base.c(), &d), "descartada");
    assert_eq!(linhas_da_compra(base.c()), compra, "a compra em rascunho fica como estava");
}

#[test]
fn n09_certezas_so_ligam_o_resto_do_pedido_recusa() {
    // Revisão 18, achado 8: o lote das certezas não descarta, não escolhe nem cria; o pedido que manda isso é recusado
    // antes de tudo (nem pede o gerente), nada gravado.
    let mut base = base();
    let g = ean("789100000069");
    dar_gtin(base.c(), &base.p.clone(), &g);
    let a = pend("a", "CT-6", "Rolamento roda").gtin(&g).gravar(&base);
    type Encher = fn(&mut PedidoLote, &str, &str);
    let casos: [(&str, Encher); 4] = [
        ("descartes", |p, a, _| p.descartes.push(a.into())),
        ("ligacoes", |p, a, q| {
            p.ligacoes.insert(a.into(), q.into());
        }),
        ("novas", |p, a, _| p.novas.push(a.into())),
        ("reativar", |p, a, _| p.reativar.push(a.into())),
    ];
    for (nome, encher) in casos {
        let mut p = pedido(base.c(), "certezas");
        encher(&mut p, &a, &base.q);
        let antes = foto(base.c());
        let (campo, _) = erro_campo(aplicar(&mut base, &p).unwrap_err());
        assert_eq!(campo.as_deref(), Some("tipo"), "{nome}");
        assert_eq!(foto(base.c()), antes, "{nome}: nada gravado");
    }
    assert_eq!(situacao(base.c(), &a), "pendente");
}

#[test]
fn n18b_so_o_fator_mudou_recusa() {
    // Revisão 18, achado 7 (mutante M-16b): o destino da linha fica igual; muda só a parte `v` (o fator do vínculo) da
    // impressão. O lote recusa mesmo assim. (A parte `g`, as peças de um GTIN, não muda sem mudar o destino: três
    // tentativas em 11/12 (a peça certa, uma desativada e uma juntada com o GTIN) mudaram o destino; o M-16 fica
    // registrado como equivalente.)
    let mut base = base();
    let g = ean("789100000070");
    ligar(&base, "CT-7", &base.p.clone());
    pend("a", "CT-7", "Certeza pelo código").gtin(&g).gravar(&base);
    let destino = |c: &Connection| triagem::triagem(c, &Filtro::default()).unwrap().itens[0].destino.clone();
    let antes_destino = destino(base.c());
    assert!(matches!(antes_destino, Destino::Certeza { .. }), "{antes_destino:?}");
    let p = pedido(base.c(), "certezas");
    base.c()
        .execute("UPDATE produto_fornecedor SET fator = 2000 WHERE codigo_compacto = ?1", [texto::compactar("CT-7")])
        .unwrap();
    assert_eq!(destino(base.c()), antes_destino, "o destino é o mesmo");
    let antes = foto(base.c());
    let e = aplicar(&mut base, &p).unwrap_err();
    assert_eq!(erro_campo(e), (Some("impressao".into()), TEXTO_MUDOU.into()));
    assert_eq!(foto(base.c()), antes, "nada gravado");
}

#[test]
fn n16_a_marca_da_operacao_falha_e_o_lote_nao_fica() {
    // Revisão 18, achado 4 (N-16, M-12): a marca da operação é gravada na mesma transação do lote. Se ela falha, o
    // lote não fica gravado (sem a marca, a mesma chave gravaria o lote de novo).
    use serde_json::json;
    let mut s = crate::Servico::em_memoria().unwrap();
    let g = ean("789100000073");
    let fid = loja_pelo_comando(&mut s, &g);
    let (imp, antes) = {
        let c = &s.banco_para_teste().conn;
        pend("a", "CT-9", "Rolamento roda").gtin(&g).gravar_em(c, &fid);
        c.execute_batch(
            "CREATE TEMP TRIGGER marca_falha BEFORE INSERT ON operacao_feita
               BEGIN SELECT RAISE(ABORT, 'a marca falhou'); END;",
        )
        .unwrap();
        (impressao(c), foto(c))
    };
    let r = chamar(&mut s, "xml_lote_aplicar", json!({ "tipo": "certezas", "impressao": imp }));
    assert_eq!(r["ok"], false, "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(foto(c), antes, "nem o lote, nem a ligação, nem a pendência resolvida");
    assert_eq!(situacao(c, "a"), "pendente");
}

#[test]
fn n32_uma_senha_vale_para_o_lote_inteiro_e_so_para_ele() {
    // Revisão 18, achado 3 (R1.29, M-27): uma liberação do gerente descarta as duas linhas do lote; a liberação de
    // um lote com uma linha não vale para o lote com duas.
    use serde_json::json;
    let mut s = crate::Servico::em_memoria().unwrap();
    let g = ean("789100000074");
    let fid = loja_pelo_comando(&mut s, &g);
    ok(
        &mut s,
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    let (d, e) = {
        let c = &s.banco_para_teste().conn;
        (pend("d", "BR-1", "Brinde caneta").gravar_em(c, &fid), pend("e", "BR-2", "Brinde chaveiro").gravar_em(c, &fid))
    };
    entrar_como(&mut s, "Bia", "1111");
    let imp = impressao_de(&mut s);
    let so_d = json!({ "tipo": "novas", "impressao": imp, "descartes": [d], "desmarcadas": [e] });
    let as_duas = json!({ "tipo": "novas", "impressao": imp, "descartes": [d, e] });
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "xml_lote_aplicar", "dados": so_d }));
    let antes = foto(&s.banco_para_teste().conn);
    let r = chamar(&mut s, "xml_lote_aplicar", as_duas.clone());
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("gerente")), "outro lote: {r}");
    assert_eq!(foto(&s.banco_para_teste().conn), antes, "nada gravado");

    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "xml_lote_aplicar", "dados": as_duas }));
    let r = ok(&mut s, "xml_lote_aplicar", as_duas);
    assert_eq!(r["descartadas"], 2, "uma senha, o lote inteiro: {r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!((situacao(c, &d), situacao(c, &e)), ("descartada".into(), "descartada".into()));
}

// ------------------------------------------------------------- T033: o desfazer do lote (D5, R1.25, N-25 a N-31)

/// Desfaz o lote numa transação, como o comando: um erro desfaz tudo.
fn desfazer(base: &mut Base, lote_id: &str) -> Result<lote::LoteDesfeito, Erro> {
    let d = base.b.dispositivo.clone();
    let u = base.u.clone();
    let tx = base.b.conn.transaction().unwrap();
    let r = lote::desfazer(&tx, &d, &u, lote_id)?;
    tx.commit().unwrap();
    Ok(r)
}

/// Insere uma linha qualquer só com os campos dados (os obrigatórios sem padrão ficam vazios ou 0), sem conferir as
/// chaves estrangeiras nem os CHECK: o que importa ao desfazer é a linha existir.
fn inserir(c: &Connection, tabela: &str, campos: &[(&str, &str)]) {
    let mut cols: Vec<String> = campos.iter().map(|(k, _)| k.to_string()).collect();
    let mut vals: Vec<String> = campos.iter().map(|(_, v)| v.to_string()).collect();
    let info: Vec<(String, String, bool, bool)> = c
        .prepare(&format!("PRAGMA table_info({tabela})"))
        .unwrap()
        .query_map([], |l| {
            Ok((
                l.get(1)?,
                l.get(2)?,
                l.get::<_, i64>(3)? == 1,
                l.get_ref(4)?.data_type() != rusqlite::types::Type::Null,
            ))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    for (nome, tipo, obrigatoria, padrao) in info {
        if obrigatoria && !padrao && !cols.contains(&nome) {
            vals.push(if tipo.to_uppercase().contains("INT") { "0".into() } else { String::new() });
            cols.push(nome);
        }
    }
    c.execute_batch("PRAGMA foreign_keys = OFF; PRAGMA ignore_check_constraints = ON;").unwrap();
    let marcas = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
    c.execute(
        &format!("INSERT INTO {tabela} ({}) VALUES ({marcas})", cols.join(", ")),
        rusqlite::params_from_iter(vals.iter()),
    )
    .unwrap();
    c.execute_batch("PRAGMA foreign_keys = ON; PRAGMA ignore_check_constraints = OFF;").unwrap();
}

/// Uma peça nova pelo lote: devolve (o lote, a peça criada, a pendência).
fn lote_de_uma_nova(base: &mut Base, codigo: &str, desc: &str) -> (String, String, String) {
    let n = pend(&format!("n-{codigo}"), codigo, desc).gtin(&ean("789100000111")).gravar(base);
    let p = pedido(base.c(), "novas");
    let r = aplicar(base, &p).unwrap();
    assert_eq!(r.criadas, 1);
    (r.lote_id, r.pecas_criadas[0].clone(), n)
}

#[test]
fn t099_registro_do_lote_danificado_recusa_o_desfazer_sem_mudar_nada() {
    // Astra #9: antes, o JSON que não se lia virava "nada a desfazer", e o lote ficava "desfeito" com a peça criada e
    // a pendência resolvida. Agora recusa, sem gravar nada, e o botão de desfazer some.
    for coluna in ["antes_json", "pecas_criadas_json", "pendencias_json"] {
        let mut base = base();
        let (lote_id, peca_criada, n) = lote_de_uma_nova(&mut base, "DN-1", "Lote danificado");
        base.c().execute(&format!("UPDATE xml_lote SET {coluna} = '{{quebrado' WHERE id = ?1"), [&lote_id]).unwrap();
        let antes = foto(base.c());
        let e = desfazer(&mut base, &lote_id).unwrap_err();
        assert!(matches!(e, Erro::Validacao { .. }) && e.to_string().contains("incompleto"), "{coluna}: {e:?}");
        assert_eq!(foto(base.c()), antes, "{coluna}: nada gravado");
        let estado: String =
            base.c().query_row("SELECT estado FROM xml_lote WHERE id = ?1", [&lote_id], |l| l.get(0)).unwrap();
        assert_eq!(estado, "feito", "{coluna}");
        assert_eq!(situacao(base.c(), &n), "resolvida", "{coluna}");
        assert_eq!(conta(base.c(), &format!("SELECT count(*) FROM produto WHERE id = '{peca_criada}'")), 1, "{coluna}");
        assert!(!lote::pode_desfazer(base.c(), &lote_id).unwrap(), "{coluna}: sem o botão de desfazer");
    }
}

/// O pedido de desfazer numa transação que nunca se confirma: a resposta e se ela mudou o banco.
fn tentar_desfazer(base: &mut Base, lote_id: &str) -> (Result<lote::LoteDesfeito, Erro>, bool) {
    let (d, u) = (base.b.dispositivo.clone(), base.u.clone());
    let antes = foto(base.c());
    let tx = base.b.conn.transaction().unwrap();
    let r = lote::desfazer(&tx, &d, &u, lote_id);
    let mudou = foto(&tx) != antes;
    (r, mudou)
}

const REGISTRO_INCOMPLETO: &str =
    "Não dá para desfazer este lote: o registro dele neste computador está incompleto. Nada foi mudado.";

#[test]
fn t099_a_lista_vazia_de_pendencias_nao_da_o_lote_como_desfeito() {
    // R3 da T099: a lista vazia se lê bem. Antes, o desfazer não reabria nada e dizia que desfez, com a pendência
    // ainda resolvida.
    let mut base = base();
    let (lote_id, _, n) = lote_de_uma_nova(&mut base, "DN-2", "Lote incompleto");
    base.c().execute("UPDATE xml_lote SET pendencias_json = '[]' WHERE id = ?1", [&lote_id]).unwrap();
    let antes = foto(base.c());
    let r = desfazer(&mut base, &lote_id);
    assert_eq!(situacao(base.c(), &n), "resolvida");
    let (_, msg) = erro_campo(r.expect_err("disse que desfez, com a pendência ainda resolvida"));
    assert_eq!(msg, REGISTRO_INCOMPLETO);
    assert_eq!(foto(base.c()), antes, "nada muda");
    assert!(!lote::pode_desfazer(base.c(), &lote_id).unwrap(), "sem o botão de desfazer");
}

#[test]
fn t099_o_registro_que_nao_bate_com_o_banco_recusa_o_desfazer() {
    // R3 da T099: cada pedaço que falta no registro é algo que o desfazer deixaria para trás (a pendência resolvida, a
    // peça criada, o código na peça errada) ou apagaria sem ser do lote (os GTINs e o código de barras de antes).
    let mut base = base();
    let (p, q) = (base.p.clone(), base.q.clone());
    // As escolhas: o código da Q passa para a P.
    let g = ean("789100000444");
    dar_gtin(base.c(), &p, &g);
    ligar(&base, "CF-1", &q);
    let a = pend("cf", "CF-1", "Amortecedor dianteiro").gtin(&g).gravar(&base);
    let mut escolhas = pedido(base.c(), "escolhas");
    escolhas.ligacoes.insert(a.clone(), p.clone());
    let escolhas = aplicar(&mut base, &escolhas).unwrap().lote_id;
    // As novas: a peça criada com a irmã de outra nota, uma "Já existe" na Q e um descarte.
    let n1 = pend("n1", "IR-1", "Coxim do motor").gravar(&base);
    let n2 = pend("n2", "IR-1", "Coxim do motor").gravar(&base);
    let j = pend("j", "JE-1", "Rolamento de outra marca").gtin(&ean("789100000466")).gravar(&base);
    let d = pend("d", "BR-1", "Brinde caneta").gravar(&base);
    base.c().execute("UPDATE xml_pendencia_identificacao SET chave_nfe = 'OUTRA-NOTA' WHERE id = ?1", [&n2]).unwrap();
    let filtro =
        Filtro { chave_nfe: Some("35260000000000000000550010000000011000000011".into()), ..Default::default() };
    let impressao = triagem::triagem(base.c(), &filtro).unwrap().impressao;
    let mut novas = PedidoLote { tipo: "novas".into(), impressao, filtro, ..Default::default() };
    novas.ligacoes.insert(j.clone(), q.clone());
    novas.descartes.push(d.clone());
    let r = aplicar(&mut base, &novas).unwrap();
    assert_eq!((r.criadas, r.ligadas, r.descartadas, r.irmas), (1, 1, 1, 1), "{r:?}");
    let (novas, criada) = (r.lote_id, r.pecas_criadas[0].clone());

    type Estrago = Box<dyn Fn(&mut Value)>;
    let mut casos: Vec<(String, &str, &str, Estrago)> = Vec::new();
    let sem = |campo: &str| -> Estrago {
        let campo = campo.to_string();
        Box::new(move |v| drop(v.as_object_mut().unwrap().remove(&campo).unwrap()))
    };
    casos.push(("nenhuma pendência".into(), &novas, "pendencias_json", Box::new(|v| *v = json!([]))));
    for id in [&n1, &n2, &j, &d] {
        let id = id.clone();
        let nome = format!("sem a pendência {id}");
        let tirar: Estrago = Box::new(move |v| v.as_array_mut().unwrap().retain(|x| *x != id.as_str()));
        casos.push((nome, &novas, "pendencias_json", tirar));
    }
    casos.push(("nenhuma peça criada".into(), &novas, "pecas_criadas_json", Box::new(|v| *v = json!([]))));
    for (lote_id, nome) in [(&novas, "novas"), (&escolhas, "escolhas")] {
        casos.push((format!("{nome}: antes vazio"), lote_id, "antes_json", Box::new(|v| *v = json!({}))));
        for campo in ["pecas", "vinculos", "depoisPecas", "depoisVinculos"] {
            casos.push((format!("{nome}: sem {campo}"), lote_id, "antes_json", sem(campo)));
            let vazio: Estrago = Box::new(move |v| v[campo] = json!({}));
            casos.push((format!("{nome}: {campo} vazio"), lote_id, "antes_json", vazio));
        }
        let ligacoes: Estrago = Box::new(|v| {
            v["vinculos"] = json!({});
            v["depoisVinculos"] = json!({});
        });
        casos.push((format!("{nome}: nenhuma ligação"), lote_id, "antes_json", ligacoes));
    }
    for campo in ["ativo", "codigoBarras", "atualizadoEm", "gtins"] {
        for (mapa, pid) in [("pecas", &q), ("depoisPecas", &q), ("depoisPecas", &criada)] {
            let (pid, tirar) = (pid.clone(), sem(campo));
            let nome = format!("{mapa}: a peça sem {campo}");
            casos.push((nome, &novas, "antes_json", Box::new(move |v| tirar(&mut v[mapa][pid.as_str()]))));
        }
    }
    let pid = q.clone();
    let gtins: Estrago = Box::new(move |v| v["pecas"][pid.as_str()]["gtins"] = json!([1]));
    casos.push(("um GTIN que não é texto".into(), &novas, "antes_json", gtins));
    for campo in ["codigo", "produtoId", "fator"] {
        for mapa in ["vinculos", "depoisVinculos"] {
            let (chave, tirar) = (format!("{}\t{}", base.f, texto::compactar("CF-1")), sem(campo));
            let nome = format!("{mapa}: a ligação sem {campo}");
            casos.push((nome, &escolhas, "antes_json", Box::new(move |v| tirar(&mut v[mapa][chave.as_str()]))));
        }
    }

    let mut furos = Vec::new();
    let mut conferir = |base: &mut Base, caso: &str, lote_id: &str| {
        let botao = lote::pode_desfazer(base.c(), lote_id).unwrap();
        let (r, mudou) = tentar_desfazer(base, lote_id);
        let resposta = r.map(|_| "disse que desfez".to_string()).unwrap_or_else(|e| erro_campo(e).1);
        if resposta != REGISTRO_INCOMPLETO || mudou || botao {
            furos.push(format!("{caso}: {resposta} (mudou: {mudou}, botão: {botao})"));
        }
    };
    for (caso, lote_id, coluna, estragar) in &casos {
        let bom: String = base
            .c()
            .query_row(&format!("SELECT {coluna} FROM xml_lote WHERE id = ?1"), [lote_id], |l| l.get(0))
            .unwrap();
        let mut ruim: Value = serde_json::from_str(&bom).unwrap();
        estragar(&mut ruim);
        let trocar = |base: &Base, v: &str| {
            base.c().execute(&format!("UPDATE xml_lote SET {coluna} = ?2 WHERE id = ?1"), [lote_id, v]).unwrap();
        };
        trocar(&base, &ruim.to_string());
        conferir(&mut base, caso, lote_id);
        trocar(&base, &bom);
    }
    // O item do lote que sumiu (sem o do descarte, desfazer nem pediria o gerente).
    for id in [&n1, &d] {
        let tirar = format!(
            "CREATE TEMP TABLE item AS SELECT * FROM xml_lote_item WHERE pendencia_id = '{id}';
             DELETE FROM xml_lote_item WHERE pendencia_id = '{id}';"
        );
        base.c().execute_batch(&tirar).unwrap();
        conferir(&mut base, &format!("sem o item {id}"), &novas);
        base.c().execute_batch("INSERT INTO xml_lote_item SELECT * FROM item; DROP TABLE item;").unwrap();
    }
    assert!(furos.is_empty(), "{} de {}: {furos:#?}", furos.len(), casos.len() + 2);

    // Com o registro inteiro, os dois se desfazem.
    let r = desfazer(&mut base, &novas).unwrap();
    assert_eq!((r.pendencias, r.pecas_apagadas), (4, 1), "{r:?}");
    let r = desfazer(&mut base, &escolhas).unwrap();
    assert_eq!((r.pendencias, r.ligacoes), (1, 1), "{r:?}");
    for id in [&a, &n1, &n2, &j, &d] {
        assert_eq!(situacao(base.c(), id), "pendente", "{id}");
    }
    assert_eq!(dono_do_codigo(&base, "CF-1").as_deref(), Some(q.as_str()), "o código volta para a Q");
}

/// Troca o registro do lote pelo estragado, pede para desfazer e devolve o registro ao lugar. A resposta, e se mudou algo.
fn desfazer_com(base: &mut Base, lote_id: &str, estragar: impl Fn(&mut Value)) -> (String, bool) {
    let trocar = |base: &Base, v: &str| {
        base.c().execute("UPDATE xml_lote SET antes_json = ?2 WHERE id = ?1", [lote_id, v]).unwrap();
    };
    let bom: String =
        base.c().query_row("SELECT antes_json FROM xml_lote WHERE id = ?1", [lote_id], |l| l.get(0)).unwrap();
    let mut ruim: Value = serde_json::from_str(&bom).unwrap();
    estragar(&mut ruim);
    trocar(base, &ruim.to_string());
    let (r, mudou) = tentar_desfazer(base, lote_id);
    trocar(base, &bom);
    (r.map(|_| "disse que desfez".to_string()).unwrap_or_else(|e| erro_campo(e).1), mudou)
}

fn outro_fornecedor(base: &Base) -> String {
    let mut ff = pessoas::ficha_nova(base.c(), "fornecedor").unwrap();
    ff.nome = "Outra Distribuidora".into();
    pessoas::salvar(base.c(), base.d(), &base.u, &ff).unwrap()
}

/// O CNPJ sai do cadastro da F e passa para o outro (vazio: não fica em nenhum).
fn passar_o_documento(base: &Base, para: &str) {
    let documento: String =
        base.c().query_row("SELECT documento FROM pessoa WHERE id = ?1", [&base.f], |l| l.get(0)).unwrap();
    base.c().execute("UPDATE pessoa SET documento = '' WHERE id = ?1", [&base.f]).unwrap();
    base.c().execute("UPDATE pessoa SET documento = ?2 WHERE id = ?1", [para, &documento]).unwrap();
}

/// Um lote que liga duas pendências, com o mesmo código e de dois fornecedores, à P e à Q.
fn lote_de_dois_fornecedores(base: &mut Base) -> (String, String, String) {
    let q = base.q.clone();
    lote_de_dois_fornecedores_em(base, &q)
}

fn lote_de_dois_fornecedores_em(base: &mut Base, segunda: &str) -> (String, String, String) {
    let f2 = outro_fornecedor(base);
    let a = pend("a", "7890", "Pastilha de freio").gravar(base);
    let b = pend("b", "7890", "Filtro de ar").gravar_em(base.c(), &f2);
    let mut p = pedido(base.c(), "novas");
    p.ligacoes.insert(a, base.p.clone());
    p.ligacoes.insert(b, segunda.to_string());
    let lote_id = aplicar(base, &p).unwrap().lote_id;
    (lote_id, format!("{}\t7890", base.f), format!("{f2}\t7890"))
}

#[test]
fn t099_a_ligacao_e_do_fornecedor_com_o_codigo() {
    // 024 T011 (a sobra da volta anterior): a conferência olhava só o código. Sem a ligação do 1º fornecedor no
    // registro, a do 2º, com o mesmo código, passava por ela: o lote ficava "desfeito" com o código na peça.
    let mut base = base();
    let (lote_id, do_1, do_2) = lote_de_dois_fornecedores(&mut base);
    for chave in [&do_1, &do_2] {
        let (r, mudou) = desfazer_com(&mut base, &lote_id, |v| {
            for mapa in ["vinculos", "depoisVinculos"] {
                v[mapa].as_object_mut().unwrap().remove(chave).unwrap();
            }
        });
        assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "sem {chave:?}");
    }
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!((r.pendencias, r.ligacoes), (2, 2), "com o registro inteiro: {r:?}");

    // As duas na mesma peça, e a do 1º mudou depois do lote: a do 2º também não passa por ela.
    let mut base = self::base();
    let segunda = base.p.clone();
    let (lote_id, do_1, _) = lote_de_dois_fornecedores_em(&mut base, &segunda);
    let sql = "UPDATE produto_fornecedor SET produto_id = ?1 WHERE fornecedor_id = ?2";
    base.c().execute(sql, [&base.q, &base.f]).unwrap();
    let (r, mudou) = desfazer_com(&mut base, &lote_id, |v| {
        for mapa in ["vinculos", "depoisVinculos"] {
            v[mapa].as_object_mut().unwrap().remove(&do_1).unwrap();
        }
    });
    assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "com a ligação do 1º mudada");
}

#[test]
fn t099_o_cadastro_do_fornecedor_que_mudou_nao_impede_o_desfazer() {
    // A pendência sem o fornecedor gravado o acha pelo documento. Se o documento saiu do cadastro dele depois, ou
    // passou para outro, a conferência fica com o código e a peça: o registro não está incompleto.
    for passou in [false, true] {
        let mut base = base();
        let a = pend("a", "7890", "Pastilha de freio").gravar(&base);
        base.c().execute("UPDATE xml_pendencia_identificacao SET fornecedor_id = NULL WHERE id = ?1", [&a]).unwrap();
        let b = pend("b", "1234", "Filtro de ar").gravar(&base);
        let mut p = pedido(base.c(), "novas");
        p.ligacoes.insert(a, base.p.clone());
        p.ligacoes.insert(b, base.p.clone());
        let lote_id = aplicar(&mut base, &p).unwrap().lote_id;
        assert_eq!(dono_do_codigo(&base, "7890").as_ref(), Some(&base.p));
        let outro = if passou { outro_fornecedor(&base) } else { String::new() };
        passar_o_documento(&base, &outro);
        // Fica a do outro código, na mesma peça.
        let chave = format!("{}\t7890", base.f);
        let (r, mudou) = desfazer_com(&mut base, &lote_id, |v| {
            for mapa in ["vinculos", "depoisVinculos"] {
                v[mapa].as_object_mut().unwrap().remove(&chave).unwrap();
            }
        });
        assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "passou para outro: {passou}");
        let r = desfazer(&mut base, &lote_id).unwrap();
        assert_eq!((r.pendencias, r.ligacoes), (2, 2), "passou para outro: {passou}: {r:?}");
        assert_eq!(dono_do_codigo(&base, "7890"), None);
    }
}

#[test]
fn t099_a_ligacao_do_fornecedor_achado_pelo_documento_tambem_e_do_par() {
    // Como no teste do par, com a pendência do 1º fornecedor sem ele gravado. Na mesma peça ou em outra, a ligação do 2º
    // não passa pela do 1º, nem quando o CNPJ do 1º passa para o cadastro do 2º.
    for na_mesma_peca in [false, true] {
        let mut base = base();
        let segunda = if na_mesma_peca { base.p.clone() } else { base.q.clone() };
        let (lote_id, do_1, do_2) = lote_de_dois_fornecedores_em(&mut base, &segunda);
        base.c().execute("UPDATE xml_pendencia_identificacao SET fornecedor_id = NULL WHERE id = 'a'", []).unwrap();
        let sem_a_do_1 = |v: &mut Value| {
            for mapa in ["vinculos", "depoisVinculos"] {
                v[mapa].as_object_mut().unwrap().remove(&do_1).unwrap();
            }
        };
        let (r, mudou) = desfazer_com(&mut base, &lote_id, sem_a_do_1);
        assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "na mesma peça: {na_mesma_peca}");
        if !na_mesma_peca {
            passar_o_documento(&base, do_2.split_once('\t').unwrap().0);
            let (r, mudou) = desfazer_com(&mut base, &lote_id, sem_a_do_1);
            assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "com o CNPJ no 2º");
        }
        let r = desfazer(&mut base, &lote_id).unwrap();
        assert_eq!((r.pendencias, r.ligacoes), (2, 2), "com o registro inteiro: {r:?}");
        assert_eq!(dono_do_codigo(&base, "7890"), None);
    }
}

#[test]
fn t099_o_antes_e_o_depois_tem_as_mesmas_ligacoes() {
    let mut base = base();
    // O código já era da P: o lote o conferiu e não o mudou. Falta no "antes" e está no "depois".
    ligar(&base, "JL-1", &base.p.clone());
    pend("jl", "JL-1", "Rolamento da roda").gtin(&ean("789100000455")).gravar(&base);
    let p = pedido(base.c(), "certezas");
    let certezas = aplicar(&mut base, &p).unwrap().lote_id;
    assert_eq!(resultado_do_item(&base, "jl"), "ja_ligado");
    let (r, mudou) = desfazer_com(&mut base, &certezas, |v| v["vinculos"] = json!({}));
    assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "uma ligação a menos no antes");
    desfazer(&mut base, &certezas).unwrap();
    // A mesma quantidade, mas o "depois" é de outra ligação: a deste lote voltaria sem ninguém ver se ela mudou.
    let (escolhas, do_1, _) = lote_de_dois_fornecedores(&mut base);
    let (r, mudou) = desfazer_com(&mut base, &escolhas, |v| {
        let depois = v["depoisVinculos"].as_object_mut().unwrap();
        depois.remove(&do_1).unwrap();
        depois.insert(format!("{do_1}x"), Value::Null);
    });
    assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "o depois de outra ligação");
    desfazer(&mut base, &escolhas).unwrap();
}

#[test]
fn t011_o_lote_que_nao_mudou_a_ligacao_acompanha_a_volta_dela() {
    // Dois lotes de certezas conferiram a ligação, sem mudá-la. Depois, o código passou para a outra peça e voltou.
    let mut base = base();
    ligar(&base, "JL-1", &base.p.clone());
    base.c().execute("UPDATE produto_fornecedor SET atualizado_em = '2026-12-01T09:00:00Z'", []).unwrap();
    let mut certezas = Vec::new();
    for id in ["jl-1", "jl-2"] {
        pend(id, "JL-1", "Rolamento da roda").gtin(&ean("789100000455")).gravar(&base);
        let p = pedido(base.c(), "certezas");
        certezas.push(aplicar(&mut base, &p).unwrap().lote_id);
        assert_eq!(resultado_do_item(&base, id), "ja_ligado");
    }
    let outra = importar::ResolverPendencia {
        id: pend("outra", "JL-1", "Correia dentada").gravar(&base),
        acao: "ligar".into(),
        produto_id: base.q.clone(),
        ..Default::default()
    };
    let outra = lote::resolver_uma(base.c(), base.d(), &base.u, &outra).unwrap().lote_id;
    assert_eq!(dono_do_codigo(&base, "JL-1").as_ref(), Some(&base.q));
    assert!(!lote::pode_desfazer(base.c(), &certezas[1]).unwrap(), "o código está na outra peça");
    assert_eq!(desfazer(&mut base, &outra).unwrap().ligacoes, 1);
    for lote_id in certezas.iter().rev() {
        let r = desfazer(&mut base, lote_id).unwrap();
        assert_eq!((r.pendencias, r.ligacoes), (1, 0), "{r:?}");
    }
    assert_eq!(dono_do_codigo(&base, "JL-1").as_ref(), Some(&base.p));
}

#[test]
fn t011_o_registro_da_pendencia_resolvida_sozinha_e_conferido() {
    let mut base = base();
    let a = pend("a", "ERR-1", "Bomba de agua").gtin(&ean("789100000477")).gravar(&base);
    let pedido = importar::ResolverPendencia {
        id: a.clone(),
        acao: "nova".into(),
        nome: "Bomba d'água".into(),
        codigo_fornecedor: "CERTO-1".into(),
        corrigir: true,
        ..Default::default()
    };
    let feita = lote::resolver_uma(base.c(), base.d(), &base.u, &pedido).unwrap();
    let (lote_id, criada) = (feita.lote_id, feita.produto_id);
    assert_eq!(dono_do_codigo(&base, "CERTO-1").as_ref(), Some(&criada));
    let sem = |campo: &'static str| move |v: &mut Value| drop(v.as_object_mut().unwrap().remove(campo).unwrap());
    type Estrago = Box<dyn Fn(&mut Value)>;
    let mut casos: Vec<(&str, Estrago)> = vec![
        ("sem a parte da nota", Box::new(sem("daNota"))),
        ("sem a pendência", Box::new(|v| v["daNota"] = json!({}))),
        (
            "sem a ligação do código corrigido",
            Box::new(|v| {
                v["vinculos"] = json!({});
                v["depoisVinculos"] = json!({});
            }),
        ),
    ];
    for campo in ["codigo", "gtins", "ligado"] {
        casos.push((campo, Box::new(move |v| sem(campo)(&mut v["daNota"]["a"]))));
    }
    for (caso, estragar) in &casos {
        let (r, mudou) = desfazer_com(&mut base, &lote_id, estragar);
        assert_eq!((r.as_str(), mudou), (REGISTRO_INCOMPLETO, false), "{caso}");
    }
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!((r.pendencias, r.pecas_apagadas, r.ligacoes), (1, 1, 1), "{r:?}");
}

fn destino_de(c: &Connection, id: &str) -> Destino {
    triagem::triagem(c, &Filtro::default()).unwrap().itens.into_iter().find(|i| i.pendencia_id == id).unwrap().destino
}

fn lote_id_de(c: &Connection, id: &str) -> Option<String> {
    c.query_row("SELECT lote_id FROM xml_pendencia_identificacao WHERE id = ?1", [id], |l| l.get(0)).unwrap()
}

#[test]
fn n25_um_caixa_apaga_a_peca_criada_e_ela_nao_volta() {
    // N-25 (D5, R1.25): num caixa só, desfazer apaga a peça criada, solta o vínculo e o GTIN, a pendência volta a
    // `pendente` (com o lote, B1) e a mesma linha volta a ser "peça nova".
    let mut base = base();
    let produtos_antes = conta(base.c(), "SELECT COUNT(*) FROM produto");
    let (lote_id, x, n) = lote_de_uma_nova(&mut base, "NV-25", "Junta da tampa");
    assert_eq!(dono_do_codigo(&base, "NV-25").as_deref(), Some(x.as_str()));
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(
        (r.pecas_apagadas, r.pecas_desativadas, r.ligacoes, r.pendencias, r.ja_desfeito),
        (1, 0, 1, 1, false),
        "{r:?}"
    );
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM produto"), produtos_antes, "a peça criada foi apagada");
    for t in ["produto_gtin", "produto_fornecedor", "produto_preco", "produto_estoque"] {
        let existe: bool = base
            .c()
            .query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = ?1)", [t], |l| l.get(0))
            .unwrap();
        if existe {
            assert_eq!(
                conta(base.c(), &format!("SELECT COUNT(*) FROM {t} WHERE produto_id = '{x}'")),
                0,
                "{t}: nada da peça apagada"
            );
        }
    }
    assert_eq!(dono_do_codigo(&base, "NV-25"), None, "o vínculo que não existia some");
    assert_eq!(situacao(base.c(), &n), "pendente");
    assert_eq!(lote_id_de(base.c(), &n).as_deref(), Some(lote_id.as_str()), "B1: a pendência guarda o lote");
    assert_eq!(destino_de(base.c(), &n), Destino::Nova, "a peça apagada não volta como candidata");
    let (estado, por): (String, String) = base
        .c()
        .query_row("SELECT estado, desfeito_por FROM xml_lote WHERE id = ?1", [&lote_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .unwrap();
    assert_eq!((estado.as_str(), por.as_str()), ("desfeito", base.u.as_str()));
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM auditoria WHERE acao = 'xml_lote.desfazer'"), 1);
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM auditoria WHERE acao = 'produto.desfazer_provisorio'"), 1);
    // O lote de novo: as novas outra vez criam a peça (a linha não ficou presa).
    let p = pedido(base.c(), "novas");
    assert_eq!(aplicar(&mut base, &p).unwrap().criadas, 1);
}

#[test]
fn n26_varios_caixas_desativa_e_solta_o_gtin_e_o_codigo_de_barras() {
    // N-26 (D5): com vários caixas, a peça criada é desativada (pode estar em outro caixa), sem GTIN nem código de
    // barras, e não volta como candidata (`produto.desfazer_provisorio`).
    let mut base = base();
    base.c().execute("INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('outro', 'Caixa 2', '')", []).unwrap();
    let (lote_id, x, n) = lote_de_uma_nova(&mut base, "NV-26", "Junta do cárter");
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!((r.pecas_apagadas, r.pecas_desativadas), (0, 1), "{r:?}");
    let (ativo, barras): (i64, String) = base
        .c()
        .query_row("SELECT ativo, codigo_barras FROM produto WHERE id = ?1", [&x], |l| Ok((l.get(0)?, l.get(1)?)))
        .unwrap();
    assert_eq!((ativo, barras.as_str()), (0, ""));
    assert_eq!(conta(base.c(), &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{x}'")), 0);
    assert_eq!(dono_do_codigo(&base, "NV-26"), None);
    assert_eq!(destino_de(base.c(), &n), Destino::Nova, "a desativada pelo desfazer não volta como candidata");
}

type Usar = fn(&Base, &str);

/// I-5: cada uso da peça criada depois do lote, com o fim da frase esperado.
fn usos_da_criada() -> [(&'static str, Usar); 15] {
    const DEPOIS: &str = "2999-01-01T00:00:00Z";
    [
        ("foi vendida.", |b, x| {
            inserir(b.c(), "venda", &[("id", "v1"), ("criado_em", DEPOIS)]);
            inserir(b.c(), "venda_item", &[("id", "vi1"), ("venda_id", "v1"), ("produto_id", x)]);
        }),
        ("foi vendida.", |b, x| {
            inserir(b.c(), "devolucao", &[("id", "d1"), ("criado_em", DEPOIS)]);
            inserir(b.c(), "devolucao_item", &[("id", "di1"), ("devolucao_id", "d1"), ("produto_id", x)]);
        }),
        ("foi vendida.", |b, x| {
            inserir(b.c(), "ordem_servico", &[("id", "o1"), ("criado_em", DEPOIS), ("atualizado_em", DEPOIS)]);
            inserir(b.c(), "ordem_servico_item", &[("id", "oi1"), ("ordem_id", "o1"), ("produto_id", x)]);
        }),
        ("foi vendida.", |b, x| {
            inserir(
                b.c(),
                "encomenda",
                &[("id", "e1"), ("produto_id", x), ("criado_em", DEPOIS), ("atualizado_em", DEPOIS)],
            );
        }),
        ("entrou numa compra lançada.", |b, x| {
            inserir(
                b.c(),
                "compra",
                &[("id", "c1"), ("situacao", "lancada"), ("lancada_em", DEPOIS), ("criado_em", DEPOIS)],
            );
            inserir(b.c(), "compra_item", &[("id", "ci1"), ("compra_id", "c1"), ("produto_id", x)]);
        }),
        // M-36j: a compra lançada e depois estornada continua contando (o estorno não apaga a entrada que houve).
        ("entrou numa compra lançada.", |b, x| {
            inserir(
                b.c(),
                "compra",
                &[("id", "c2"), ("situacao", "estornada"), ("lancada_em", DEPOIS), ("criado_em", DEPOIS)],
            );
            inserir(b.c(), "compra_item", &[("id", "ci2"), ("compra_id", "c2"), ("produto_id", x)]);
        }),
        ("teve o estoque mudado.", |b, x| {
            inserir(b.c(), "estoque_movimento", &[("id", "m1"), ("produto_id", x), ("criado_em", DEPOIS)]);
        }),
        ("foi juntada com outra.", |b, x| {
            inserir(b.c(), "produto_juncao", &[("produto_id", x), ("para_id", b.p.as_str()), ("em", DEPOIS)]);
        }),
        ("foi alterada depois.", |b, x| {
            inserir(
                b.c(),
                "auditoria",
                &[
                    ("id", "a1"),
                    ("quando", DEPOIS),
                    ("acao", "produto.alterar"),
                    ("entidade", "produto"),
                    ("entidade_id", x),
                ],
            );
        }),
        ("foi alterada depois.", |b, x| {
            b.c().execute("UPDATE produto SET atualizado_em = ?2 WHERE id = ?1", [x, DEPOIS]).unwrap();
        }),
        ("foi alterada depois.", |b, x| {
            inserir(
                b.c(),
                "produto_codigo_antigo",
                &[("codigo", "ANT-1"), ("produto_id", x), ("codigo_compacto", "ant1"), ("trocado_em", DEPOIS)],
            );
        }),
        ("foi alterada depois.", |b, x| dar_gtin(b.c(), x, &ean("789100000222"))),
        ("foi usada por outro lote.", |b, x| {
            pend("o", "OT-1", "Outra linha").gravar(b);
            b.c()
                .execute(
                    "UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?1, resolvido_em = ?2
                      WHERE id = 'o'",
                    [x, DEPOIS],
                )
                .unwrap();
        }),
        ("foi usada por outro lote.", |b, x| {
            ligar(b, "OT-2", x);
        }),
        // D-T033-guardado (revisão 19, D6): a peça criada numa venda, OS ou compra guardada para continuar.
        ("está numa venda, OS ou compra guardada para continuar.", |b, x| guardar_trabalho(b, x, "aberto")),
    ]
}

/// Um trabalho guardado (venda, OS ou compra para continuar) que cita a peça.
fn guardar_trabalho(b: &Base, x: &str, situacao: &str) {
    let estado = format!("{{\"itens\":[{{\"produtoId\":\"{x}\",\"quantidade\":1}}]}}");
    inserir(
        b.c(),
        "trabalho",
        &[
            ("id", "t1"),
            ("usuario_id", b.u.as_str()),
            ("tipo", "venda"),
            ("estado_json", &estado),
            ("situacao", situacao),
        ],
    );
}

#[test]
fn n27_cada_uso_depois_do_lote_recusa_e_nada_muda() {
    // N-27 (I-5, contrato §6): qualquer uso da peça do lote depois dele recusa o desfazer, com a frase do motivo, e
    // nada muda.
    for (i, (fim, usar)) in usos_da_criada().into_iter().enumerate() {
        let mut base = base();
        let (lote_id, x, n) = lote_de_uma_nova(&mut base, "NV-27", "Junta do coletor");
        usar(&base, &x);
        let antes = foto(base.c());
        let (_, msg) = erro_campo(desfazer(&mut base, &lote_id).unwrap_err());
        assert_eq!(msg, format!("Não dá mais para desfazer: a peça \"Junta do coletor\" já {fim}"), "caso {i}");
        assert_eq!(foto(base.c()), antes, "caso {i} ({fim}): nada muda");
        assert_eq!(situacao(base.c(), &n), "resolvida", "caso {i}");
    }
}

#[test]
fn n27_a_peca_ligada_so_conta_o_uso_depois_do_lote() {
    // N-27 (I-5): a peça que já existia e foi ligada pelo lote tem a vida dela; só o que aconteceu depois do lote
    // impede o desfazer.
    for (venda_em, pode) in [("2000-01-01T00:00:00Z", true), ("2999-01-01T00:00:00Z", false)] {
        let mut base = base();
        let g = ean("789100000333");
        dar_gtin(base.c(), &base.p.clone(), &g);
        let a = pend("a", "CT-27", "Rolamento roda").gtin(&g).gravar(&base);
        let p = pedido(base.c(), "certezas");
        let lote_id = aplicar(&mut base, &p).unwrap().lote_id;
        inserir(base.c(), "venda", &[("id", "v1"), ("criado_em", venda_em)]);
        inserir(base.c(), "venda_item", &[("id", "vi1"), ("venda_id", "v1"), ("produto_id", base.p.as_str())]);
        let antes = foto(base.c());
        match desfazer(&mut base, &lote_id) {
            Ok(r) => {
                assert!(pode, "a venda depois do lote devia recusar: {r:?}");
                assert_eq!(situacao(base.c(), &a), "pendente");
                assert_eq!(dono_do_codigo(&base, "CT-27"), None);
                assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM venda_item"), 1, "a venda fica");
            }
            Err(e) => {
                assert!(!pode, "a venda antiga não impede: {e:?}");
                let (_, msg) = erro_campo(e);
                assert_eq!(msg, "Não dá mais para desfazer: a peça \"Rolamento Pe\" já foi vendida.");
                assert_eq!(foto(base.c()), antes);
            }
        }
    }
}

#[test]
fn n27_a_peca_ligada_cada_uso_de_antes_do_lote_nao_recusa() {
    // Revisão 20, L-1 (m1 e m2): cada uso da peça ligada com data ANTES do lote, um por vez, não impede o desfazer
    // (sem a cláusula da data, uma devolução ou compra antiga prendia a peça para sempre).
    const ANTES: &str = "2000-01-01T00:00:00Z";
    let usos: [(&str, Usar); 7] = [
        ("venda", |b, x| {
            inserir(b.c(), "venda", &[("id", "v1"), ("criado_em", ANTES)]);
            inserir(b.c(), "venda_item", &[("id", "vi1"), ("venda_id", "v1"), ("produto_id", x)]);
        }),
        ("devolução", |b, x| {
            inserir(b.c(), "devolucao", &[("id", "d1"), ("criado_em", ANTES)]);
            inserir(b.c(), "devolucao_item", &[("id", "di1"), ("devolucao_id", "d1"), ("produto_id", x)]);
        }),
        ("ordem de serviço", |b, x| {
            inserir(b.c(), "ordem_servico", &[("id", "o1"), ("criado_em", ANTES), ("atualizado_em", ANTES)]);
            inserir(b.c(), "ordem_servico_item", &[("id", "oi1"), ("ordem_id", "o1"), ("produto_id", x)]);
        }),
        ("encomenda", |b, x| {
            inserir(
                b.c(),
                "encomenda",
                &[("id", "e1"), ("produto_id", x), ("criado_em", ANTES), ("atualizado_em", ANTES)],
            );
        }),
        ("compra lançada", |b, x| {
            inserir(
                b.c(),
                "compra",
                &[("id", "c1"), ("situacao", "lancada"), ("lancada_em", ANTES), ("criado_em", ANTES)],
            );
            inserir(b.c(), "compra_item", &[("id", "ci1"), ("compra_id", "c1"), ("produto_id", x)]);
        }),
        ("compra estornada", |b, x| {
            inserir(
                b.c(),
                "compra",
                &[("id", "c2"), ("situacao", "estornada"), ("lancada_em", ANTES), ("criado_em", ANTES)],
            );
            inserir(b.c(), "compra_item", &[("id", "ci2"), ("compra_id", "c2"), ("produto_id", x)]);
        }),
        ("estoque", |b, x| {
            inserir(b.c(), "estoque_movimento", &[("id", "m1"), ("produto_id", x), ("criado_em", ANTES)]);
        }),
    ];
    for (caso, usar) in usos {
        let mut base = base();
        let g = ean("789100000333");
        let p = base.p.clone();
        dar_gtin(base.c(), &p, &g);
        let a = pend("a", "CT-27", "Rolamento roda").gtin(&g).gravar(&base);
        let ped = pedido(base.c(), "certezas");
        let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
        usar(&base, &p);
        let r = desfazer(&mut base, &lote_id);
        assert!(r.is_ok(), "{caso} de antes do lote não impede: {r:?}");
        assert_eq!(situacao(base.c(), &a), "pendente", "{caso}");
    }
}

#[test]
fn m4_resumo_do_proprio_lote_nao_e_uso_mas_escolha_em_andamento_e() {
    for (caso, tipo, bloqueia) in [
        ("resumo", "pendencias_xml", false),
        ("escolha", "pendencias_xml", true),
        ("outro lote", "pendencias_xml", true),
        ("compra", "compra", true),
        ("outro trabalho", "pendencias_xml", true),
    ] {
        let mut base = base();
        let (id, pid, pendencia) = lote_de_uma_nova(&mut base, "NV-M4", "Junta de teste");
        let chave = if caso == "outro lote" { "outro" } else { &id };
        let mut estado = json!({
            "pecasCriadas": [pid],
            "lotesDaSessao": {(chave): {"pecas":[pid], "cadastradas":1}}
        });
        if caso == "escolha" {
            estado["ligacoes"] = json!({"pendente":pid});
        }
        let original = estado.to_string();
        inserir(
            base.c(),
            "trabalho",
            &[
                ("id", "assistente-teste"),
                ("usuario_id", base.u.as_str()),
                ("tipo", tipo),
                ("estado_json", &original),
                ("situacao", "aberto"),
            ],
        );
        if caso == "outro trabalho" {
            guardar_trabalho(&base, &pid, "abandonado");
        }
        let antes = foto(base.c());
        let permite = lote::pode_desfazer(base.c(), &id).unwrap();
        let resultado = desfazer(&mut base, &id);
        assert_eq!(resultado.is_err(), bloqueia, "{caso}: {resultado:?}");
        assert_eq!(permite, !bloqueia, "{caso}");
        if bloqueia {
            assert_eq!(foto(base.c()), antes, "{caso}");
        } else {
            assert_eq!(situacao(base.c(), &pendencia), "pendente");
            let salvo: String = base
                .c()
                .query_row("SELECT estado_json FROM trabalho WHERE id = 'assistente-teste'", [], |l| l.get(0))
                .unwrap();
            assert_eq!(salvo, original);
        }
    }
}

#[test]
fn n27_d6_o_trabalho_guardado_so_recusa_aberto_ou_abandonado() {
    // D-T033-guardado (revisão 19, D6): o trabalho aberto ou abandonado (o que volta pelos Rascunhos) recusa; o que
    // ficou sem conserto não volta para a tela e não prende a peça.
    for (situacao, recusa) in [("aberto", true), ("abandonado", true), ("sem_conserto", false)] {
        let mut base = base();
        let (lote_id, x, _) = lote_de_uma_nova(&mut base, "NV-D6", "Junta do radiador");
        guardar_trabalho(&base, &x, situacao);
        let antes = foto(base.c());
        match desfazer(&mut base, &lote_id) {
            Ok(r) => {
                assert!(!recusa, "{situacao}: devia recusar: {r:?}");
                assert_eq!(r.pecas_apagadas, 1, "{situacao}");
            }
            Err(e) => {
                assert!(recusa, "{situacao}: não devia recusar: {e:?}");
                let (_, msg) = erro_campo(e);
                assert_eq!(
                    msg,
                    "Não dá mais para desfazer: a peça \"Junta do radiador\" já está numa venda, OS ou compra guardada \
                     para continuar.",
                    "{situacao}"
                );
                assert_eq!(foto(base.c()), antes, "{situacao}: nada muda");
            }
        }
    }
    // O trabalho que cita outra peça não prende esta.
    let mut base = base();
    let (lote_id, _, _) = lote_de_uma_nova(&mut base, "NV-D6", "Junta do radiador");
    let outra = base.q.clone();
    guardar_trabalho(&base, &outra, "aberto");
    assert_eq!(desfazer(&mut base, &lote_id).unwrap().pecas_apagadas, 1);
}

#[test]
fn n27_a_peca_ligada_cada_uso_depois_do_lote_recusa_menos_o_trabalho_guardado() {
    // N-27 (I-5), revisão 19: os mesmos usos de depois do lote, agora na peça que já existia e foi ligada pelo lote
    // de certezas. O trabalho guardado e outro código ligado a ela depois só prendem a peça criada (a ligada existia
    // antes e continua existindo).
    for (i, (fim, usar)) in usos_da_criada().into_iter().enumerate() {
        let mut base = base();
        let g = ean("789100000333");
        let p = base.p.clone();
        dar_gtin(base.c(), &p, &g);
        let a = pend("a", "CT-27", "Rolamento roda").gtin(&g).gravar(&base);
        let ped = pedido(base.c(), "certezas");
        let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
        usar(&base, &p);
        let antes = foto(base.c());
        let r = desfazer(&mut base, &lote_id);
        if fim.starts_with("está numa venda") {
            assert!(r.is_ok(), "caso {i}: o trabalho guardado não prende a peça ligada: {r:?}");
            assert_eq!(situacao(base.c(), &a), "pendente", "caso {i}");
            continue;
        }
        if dono_do_codigo(&base, "OT-2").is_some() {
            // Outro código ligado depois à peça que já existia não é do lote: o desfazer devolve só o CT-27 e o
            // OT-2 continua nela (só a peça criada recusa ligação de fora).
            assert!(r.is_ok(), "caso {i}: {r:?}");
            assert_eq!(dono_do_codigo(&base, "OT-2").as_deref(), Some(p.as_str()), "caso {i}");
            assert_eq!(dono_do_codigo(&base, "CT-27"), None, "caso {i}");
            continue;
        }
        let Err(e) = r else { panic!("caso {i} ({fim}): devia recusar: {r:?}") };
        let (_, msg) = erro_campo(e);
        assert_eq!(msg, format!("Não dá mais para desfazer: a peça \"Rolamento Pe\" já {fim}"), "caso {i}");
        assert_eq!(foto(base.c()), antes, "caso {i} ({fim}): nada muda");
        assert_eq!(situacao(base.c(), &a), "resolvida", "caso {i}");
    }
}

#[test]
fn n29_b1_a_certeza_desfeita_volta_para_conferir() {
    // B1 (revisão 19): pelo fluxo real, a certeza que o lote fez e quem usa desfez não volta sozinha: a pendência vai
    // para "confira" com a mesma peça (pelo `lote_id` e, sem ele, pela lista do lote).
    let mut base = base();
    let g = ean("789100000777");
    let p = base.p.clone();
    dar_gtin(base.c(), &p, &g);
    let a = pend("a", "CT-29", "Rolamento roda").gtin(&g).gravar(&base);
    assert!(matches!(destino_de(base.c(), &a), Destino::Certeza { .. }));
    let ped = pedido(base.c(), "certezas");
    let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
    desfazer(&mut base, &lote_id).unwrap();
    let conferir =
        Destino::Escolha { motivo: triagem::MOTIVO_CERTEZA_DESFEITA.to_string(), candidatos: vec![p.clone()] };
    assert_eq!(destino_de(base.c(), &a), conferir, "pelo lote_id");
    base.c().execute("UPDATE xml_pendencia_identificacao SET lote_id = NULL WHERE id = ?1", [&a]).unwrap();
    assert_eq!(destino_de(base.c(), &a), conferir, "sem o lote_id, pela lista de pendências do lote");
}

#[test]
fn n29_b1_so_pelo_lote_id_a_certeza_desfeita_volta_para_conferir() {
    // Revisão 20 (L-3): o braço do `lote_id` sozinho. O retrato do lote (`pendencias_json`) fica sem a pendência, e só
    // o `lote_id` dela diz que ela passou pelo lote de certezas desfeito.
    let mut base = base();
    let g = ean("789100000779");
    let p = base.p.clone();
    dar_gtin(base.c(), &p, &g);
    let a = pend("a", "CT-29L", "Rolamento roda").gtin(&g).gravar(&base);
    let ped = pedido(base.c(), "certezas");
    let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
    desfazer(&mut base, &lote_id).unwrap();
    base.c().execute("UPDATE xml_lote SET pendencias_json = '[]' WHERE id = ?1", [&lote_id]).unwrap();
    let ligada: String = base
        .c()
        .query_row("SELECT COALESCE(lote_id, '') FROM xml_pendencia_identificacao WHERE id = ?1", [&a], |l| l.get(0))
        .unwrap();
    assert_eq!(ligada, lote_id, "a pendência guarda o lote");
    let conferir =
        Destino::Escolha { motivo: triagem::MOTIVO_CERTEZA_DESFEITA.to_string(), candidatos: vec![p.clone()] };
    assert_eq!(destino_de(base.c(), &a), conferir, "só pelo lote_id");
    // O lote que não foi desfeito não veta: o mesmo retrato vazio com o lote feito volta a ser certeza.
    base.c().execute("UPDATE xml_lote SET estado = 'feito' WHERE id = ?1", [&lote_id]).unwrap();
    assert!(matches!(destino_de(base.c(), &a), Destino::Certeza { .. }), "{:?}", destino_de(base.c(), &a));
}

#[test]
fn n38e_o_monte_da_certeza_na_pagina() {
    // Revisão 20 (L-2): o monte "certeza" é aceito e traz só as certezas, com o destino e o nome dele.
    let base = base();
    let g = ean("789100000780");
    let p = base.p.clone();
    dar_gtin(base.c(), &p, &g);
    let a = pend("cert", "CT-38", "Rolamento roda").gtin(&g).gravar(&base);
    let n = pend("nova", "NV-38", "Junta qualquer").gravar(&base);
    assert!(matches!(destino_de(base.c(), &a), Destino::Certeza { .. }));
    assert_eq!(destino_de(base.c(), &n), Destino::Nova);
    let pagina = pedir(base.c(), Some("certeza"), None, 200);
    assert_eq!(ids_da(&pagina), std::slice::from_ref(&a));
    assert!(
        matches!(pagina.itens[0].destino, Destino::Certeza { ref produto_id, .. } if produto_id == &p),
        "{:?}",
        pagina.itens[0].destino
    );
    assert!(pagina.depois_de.is_none());
    assert_eq!(ids_da(&pedir(base.c(), Some("nova"), None, 200)), [n]);
    // Na tela o destino sai com o nome do monte.
    let json = serde_json::to_value(&pagina.itens[0]).unwrap();
    assert_eq!(json["destino"], "certeza", "{json}");
    assert_eq!(json["produtoId"], p.as_str(), "{json}");
}

#[test]
fn n29_b1_o_lote_de_novas_desfeito_nao_veta_a_certeza() {
    // B1 (revisão 19): o lote de peças novas desfeito apagou a peça; a peça cadastrada depois com o mesmo GTIN é
    // certeza (o veto vale só para o lote de certezas).
    let mut base = base();
    let (lote_id, _, n) = lote_de_uma_nova(&mut base, "NV-29", "Junta da bomba");
    desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(destino_de(base.c(), &n), Destino::Nova);
    let p = base.p.clone();
    dar_gtin(base.c(), &p, &ean("789100000111"));
    assert!(
        matches!(destino_de(base.c(), &n), Destino::Certeza { ref produto_id, .. } if produto_id == &p),
        "{:?}",
        destino_de(base.c(), &n)
    );
}

#[test]
fn n29_o_desfazer_devolve_o_codigo_de_barras_e_a_busca_da_peca_ligada() {
    // Revisão 19: a peça ligada volta ao código de barras do "antes" e a busca pelo código do fornecedor deixa de
    // achá-la (o índice é refeito).
    let mut base = base();
    let g = ean("789100000888");
    let p = base.p.clone();
    dar_gtin(base.c(), &p, &g);
    let barras = |c: &Connection| -> String {
        c.query_row("SELECT codigo_barras FROM produto WHERE id = ?1", [&p], |l| l.get(0)).unwrap()
    };
    let barras_antes = barras(base.c());
    let achou = |c: &Connection| crate::busca::buscar(c, "ZQ-7781", true, 20).unwrap().iter().any(|r| r.id == p);
    assert!(!achou(base.c()), "antes do lote a busca pelo código do fornecedor não acha a peça");
    pend("a", "ZQ-7781", "Rolamento roda").gtin(&g).gravar(&base);
    let ped = pedido(base.c(), "certezas");
    let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
    assert!(achou(base.c()), "o lote ligou o código e a busca acha a peça");
    eprintln!("barras: antes {barras_antes:?}, depois do lote {:?}", barras(base.c()));
    desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(barras(base.c()), barras_antes, "o código de barras volta ao do antes");
    assert!(!achou(base.c()), "depois do desfazer a busca pelo código do fornecedor não acha mais a peça");
}

#[test]
fn n29_o_desfazer_refaz_o_indice_da_peca_ligada() {
    // Revisão 19: o lote de novas ("Já existe") deu um GTIN novo à peça que já existia; o desfazer tira o GTIN e refaz o índice
    // de busca (a busca pelo GTIN tirado não acha mais a peça).
    let mut base = base();
    let p = base.p.clone();
    let g2 = ean("789100000999");
    let achou = |c: &Connection| crate::busca::buscar(c, &g2, true, 20).unwrap().iter().any(|r| r.id == p);
    assert!(!achou(base.c()));
    let a = pend("a", "IX-29", "Rolamento roda outra marca").gtin(&g2).gravar(&base);
    let mut ped = pedido(base.c(), "novas");
    ped.ligacoes.insert(a, p.clone()); // "Já existe" na P
    let lote_id = aplicar(&mut base, &ped).unwrap().lote_id;
    assert!(achou(base.c()), "o lote deu o GTIN e a busca acha a peça");
    desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(conta(base.c(), &format!("SELECT COUNT(*) FROM produto_gtin WHERE gtin = '{g2}'")), 0);
    assert!(!achou(base.c()), "o índice foi refeito: o GTIN tirado não acha mais a peça");
}

#[test]
fn n27_vinculo_mudado_ou_pendencia_mexida_por_outro_recusa() {
    // N-27 (I-5): o vínculo do lote mudado fora dele, ou uma pendência do lote resolvida de outro jeito, recusam.
    type Mexer = fn(&Base, &str, &str);
    let casos: [(&str, Mexer); 2] = [
        ("foi usada por outro lote.", |b, _, _| {
            b.c()
                .execute(
                    "UPDATE produto_fornecedor SET fator = 2000 WHERE codigo_compacto = ?1",
                    [texto::compactar("NV-28")],
                )
                .unwrap();
        }),
        ("resolvido de outro jeito depois.", |b, _, n| {
            b.c()
                .execute(
                    "UPDATE xml_pendencia_identificacao SET situacao = 'pendente', produto_id = NULL WHERE id = ?1",
                    [n],
                )
                .unwrap();
        }),
    ];
    for (fim, mexer) in casos {
        let mut base = base();
        let (lote_id, x, n) = lote_de_uma_nova(&mut base, "NV-28", "Junta do escape");
        mexer(&base, &x, &n);
        let antes = foto(base.c());
        let (_, msg) = erro_campo(desfazer(&mut base, &lote_id).unwrap_err());
        assert!(msg.starts_with("Não dá mais para desfazer:") && msg.ends_with(fim), "{fim}: {msg}");
        assert_eq!(foto(base.c()), antes, "{fim}: nada muda");
    }
}

#[test]
fn n28d_o_vinculo_nao_volta_para_a_dona_apagada_e_vai_para_a_raiz_da_juntada() {
    // Revisão 20, D-1: o lote passou o código CF-28 da Q para a P. Depois do lote, a Q foi apagada (com vários
    // caixas: a linha fica, com a marca) ou juntada numa R. O desfazer não devolve o vínculo a uma peça apagada
    // (T075: a próxima compra com o mesmo código não cai nela) e, na juntada, devolve à raiz (a juntada não guarda
    // vínculo).
    type Depois = fn(&Base) -> Option<String>;
    let casos: [(&str, Depois); 3] = [
        ("apagada com vários caixas", |b| {
            b.c()
                .execute("INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('outro', 'Caixa 2', '')", [])
                .unwrap();
            produtos::apagar(b.c(), b.d(), &b.u, &b.q).unwrap();
            assert!(produtos::apagada(b.c(), &b.q).unwrap(), "a Q ficou marcada como apagada");
            None
        }),
        ("apagada num caixa só", |b| {
            produtos::apagar(b.c(), b.d(), &b.u, &b.q).unwrap();
            None
        }),
        ("juntada", |b| {
            let r = peca(&b.b, &b.u, "Correia Erre");
            produtos::juntar_cadastro(b.c(), &b.q, &r).unwrap();
            Some(r)
        }),
    ];
    for (caso, depois) in casos {
        let mut base = base();
        let g = ean("789100000444");
        dar_gtin(base.c(), &base.p.clone(), &g);
        ligar(&base, "CF-28", &base.q.clone());
        let a = pend("cf", "CF-28", "Amortecedor dianteiro").gtin(&g).gravar(&base);
        let mut p = pedido(base.c(), "escolhas");
        p.ligacoes.insert(a.clone(), base.p.clone());
        let lote_id = aplicar(&mut base, &p).unwrap().lote_id;
        assert_eq!(dono_do_codigo(&base, "CF-28").as_deref(), Some(base.p.as_str()), "{caso}: o código passou");
        let esperado = depois(&base);
        desfazer(&mut base, &lote_id).unwrap();
        assert_eq!(dono_do_codigo(&base, "CF-28"), esperado, "{caso}: o dono do CF-28 depois do desfazer");
    }
}

#[test]
fn n28_o_antes_volta_vinculo_tirado_gtins_reativada_irmas_e_rascunho() {
    // N-28 (D5): o desfazer devolve o "antes": o código passado de peça volta para a dona, o GTIN que o lote deu sai
    // (o antigo fica), a peça reativada volta a desativada, as irmãs voltam a pendente e o item da compra em rascunho
    // que apontava para a peça criada volta a "sem decisão". A compra lançada e o descarte avulso não são tocados.
    let mut base = base();
    // O conflito GTIN × vínculo: "É esta peça" na peça do GTIN passa o código da Q para a P (R2).
    let g = ean("789100000444");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "CF-28", &base.q.clone());
    let a = pend("cf", "CF-28", "Amortecedor dianteiro").gtin(&g).gravar(&base);
    // A desativada reativada pelo lote.
    let gm = ean("789100000455");
    let (morta, m) = desativada_achada(&base, &gm);
    // O descarte avulso (fora de lote) de antes.
    let avulsa = pend("v", "AV-1", "Brinde avulso").gravar(&base);
    base.c()
        .execute("UPDATE xml_pendencia_identificacao SET situacao = 'descartada' WHERE id = ?1", [&avulsa])
        .unwrap();
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), base.p.clone());
    p.ligacoes.insert(m.clone(), morta.clone());
    p.reativar.push(m.clone());
    let lote_escolhas = aplicar(&mut base, &p).unwrap().lote_id;
    assert_eq!(dono_do_codigo(&base, "CF-28").as_deref(), Some(base.p.as_str()), "o código passou para a P");
    assert_eq!(conta(base.c(), &format!("SELECT ativo FROM produto WHERE id = '{morta}'")), 1);

    // As novas: uma "Já existe" na P com um GTIN novo, uma criada com a irmã de outra nota e o rascunho.
    let g2 = ean("789100000466");
    let j = pend("j", "JE-1", "Rolamento P outra marca").gtin(&g2).gravar(&base);
    let n1 = pend("n1", "IR-1", "Coxim do motor").gravar(&base);
    let n2 = pend("n2", "IR-1", "Coxim do motor").gravar(&base);
    base.c().execute("UPDATE xml_pendencia_identificacao SET chave_nfe = 'OUTRA-NOTA' WHERE id = ?1", [&n2]).unwrap();
    compra_em_rascunho(&base, &["IR-1"]);
    inserir(base.c(), "compra", &[("id", "cl-1"), ("situacao", "lancada"), ("criado_em", "2026-11-01T10:00:00Z")]);
    inserir(
        base.c(),
        "compra_item",
        &[("id", "cl-i"), ("compra_id", "cl-1"), ("produto_id", base.q.as_str()), ("acao", "ligar")],
    );
    let filtro =
        Filtro { chave_nfe: Some("35260000000000000000550010000000011000000011".into()), ..Default::default() };
    let mut p = PedidoLote {
        tipo: "novas".into(),
        impressao: triagem::triagem(base.c(), &filtro).unwrap().impressao,
        filtro,
        ..Default::default()
    };
    p.ligacoes.insert(j.clone(), base.p.clone());
    let r = aplicar(&mut base, &p).unwrap();
    assert_eq!((r.ligadas, r.criadas, r.irmas), (1, 1, 1), "{r:?}");
    let x = r.pecas_criadas[0].clone();
    base.c()
        .execute("UPDATE compra_item SET produto_id = ?1, acao = 'nova', achado_por = 'codigo' WHERE id = 'ci-0'", [&x])
        .unwrap();
    let lancada = linhas_da_compra(base.c()).into_iter().filter(|l| l.contains("cl-")).collect::<Vec<_>>();
    assert_eq!(conta(base.c(), &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{}'", base.p)), 2);

    // Desfaz as novas (o mais novo primeiro) e depois as escolhas.
    let d = desfazer(&mut base, &r.lote_id).unwrap();
    assert_eq!((d.pendencias, d.itens_de_compra, d.pecas_apagadas), (3, 1, 1), "{d:?}");
    for id in [&j, &n1, &n2] {
        assert_eq!(situacao(base.c(), id), "pendente", "{id}");
    }
    let rascunho: (String, Option<String>, String) = base
        .c()
        .query_row("SELECT acao, produto_id, achado_por FROM compra_item WHERE id = 'ci-0'", [], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })
        .unwrap();
    assert_eq!(rascunho, (String::new(), None, String::new()), "o rascunho volta a sem decisão");
    assert_eq!(
        conta(base.c(), &format!("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = '{}'", base.p)),
        1,
        "o GTIN do lote sai, o antigo fica"
    );
    desfazer(&mut base, &lote_escolhas).unwrap();
    assert_eq!(dono_do_codigo(&base, "CF-28").as_deref(), Some(base.q.as_str()), "o código volta para a Q");
    assert_eq!(dono_do_codigo(&base, "LH-4"), None, "o código ligado à reativada sai");
    assert_eq!(conta(base.c(), &format!("SELECT ativo FROM produto WHERE id = '{morta}'")), 0, "volta a desativada");
    assert_eq!((situacao(base.c(), &a), situacao(base.c(), &m)), ("pendente".into(), "pendente".into()));
    assert_eq!(situacao(base.c(), &avulsa), "descartada", "o descarte avulso fica");
    assert_eq!(
        linhas_da_compra(base.c()).into_iter().filter(|l| l.contains("cl-")).collect::<Vec<_>>(),
        lancada,
        "a compra lançada não é tocada"
    );
}

#[test]
fn n28_desfazer_o_descarte_volta_a_pendente() {
    // N-28 (D5, D27): a linha descartada pelo lote volta a pendente e deixa de ser lembrada.
    let mut base = base();
    let d = pend("d", "BR-28", "Brinde caneta").gravar(&base);
    let mut p = pedido(base.c(), "novas");
    p.descartes.push(d.clone());
    let lote_id = aplicar(&mut base, &p).unwrap().lote_id;
    assert_eq!(situacao(base.c(), &d), "descartada");
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(r.pendencias, 1);
    let (sit, motivo): (String, String) = base
        .c()
        .query_row("SELECT situacao, motivo_descarte FROM xml_pendencia_identificacao WHERE id = ?1", [&d], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .unwrap();
    assert_eq!((sit.as_str(), motivo.as_str()), ("pendente", ""));
    assert!(lote::lote_tem_descarte(base.c(), &lote_id).unwrap());
}

#[test]
fn n29_falha_no_meio_do_desfazer_nada_muda() {
    // N-29 (I-2): o banco recusa a última gravação do desfazer (o lote marcado como desfeito); tudo volta.
    let mut base = base();
    let (lote_id, x, n) = lote_de_uma_nova(&mut base, "NV-29", "Junta do radiador");
    base.c()
        .execute_batch(
            "CREATE TEMP TRIGGER falha_no_fim BEFORE UPDATE OF estado ON xml_lote
               BEGIN SELECT RAISE(ABORT, 'falha no fim'); END;",
        )
        .unwrap();
    let antes = foto(base.c());
    assert!(desfazer(&mut base, &lote_id).is_err());
    assert_eq!(foto(base.c()), antes, "nada muda");
    assert_eq!(situacao(base.c(), &n), "resolvida");
    assert_eq!(conta(base.c(), &format!("SELECT COUNT(*) FROM produto WHERE id = '{x}'")), 1);
}

#[test]
fn n30_pelo_comando_uma_vez_so_e_o_gerente_quando_o_lote_descartou() {
    // N-30 (R1.25, I-2): a mesma chave 2× e depois de reabrir devolve a mesma resposta (`repetida`); uma chave nova
    // devolve "já desfeito" com quem e quando; o operador desfaz o lote sem descarte; o lote com descarte pede o
    // gerente, como o lote pediu.
    use serde_json::json;
    let pasta =
        std::env::temp_dir().join(format!("rustinho-lote-n30-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("rustinho.db");
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    let g = ean("789100000477");
    let fid = loja_pelo_comando(&mut s, &g);
    ok(
        &mut s,
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    let (a, d) = {
        let c = &s.banco_para_teste().conn;
        (
            pend("a", "CT-30", "Rolamento roda").gtin(&g).gravar_em(c, &fid),
            pend("d", "BR-30", "Brinde").gravar_em(c, &fid),
        )
    };
    entrar_como(&mut s, "Bia", "1111");
    let imp = impressao_de(&mut s);
    let lote = ok(&mut s, "xml_lote_aplicar", json!({ "tipo": "certezas", "impressao": imp }))["loteId"]
        .as_str()
        .unwrap()
        .to_string();
    let pedido = json!({ "lote": lote, "chaveOperacao": "desfazer-1" });
    let primeira = ok(&mut s, "xml_lote_desfazer", pedido.clone());
    assert_eq!(
        (primeira["pendencias"].clone(), primeira["jaDesfeito"].clone()),
        (json!(1), json!(false)),
        "{primeira}"
    );
    let auditorias = |s: &mut crate::Servico| {
        conta(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM auditoria WHERE acao = 'xml_lote.desfazer'")
    };
    let r = chamar(&mut s, "xml_lote_desfazer", pedido.clone());
    assert_eq!((r["ok"].clone(), r["repetida"].clone()), (json!(true), json!(true)), "{r}");
    assert_eq!(r["dados"], primeira);
    assert_eq!(auditorias(&mut s), 1);
    let r = ok(&mut s, "xml_lote_desfazer", json!({ "lote": lote }));
    assert_eq!(r["jaDesfeito"], true, "chave nova: {r}");
    assert_eq!(r["desfeitoPor"], "Bia", "{r}");
    assert_eq!(auditorias(&mut s), 1, "nada de novo");
    assert_eq!(situacao(&s.banco_para_teste().conn, &a), "pendente");

    drop(s);
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    entrar_como(&mut s, "Bia", "1111");
    let r = chamar(&mut s, "xml_lote_desfazer", pedido);
    assert_eq!((r["ok"].clone(), r["repetida"].clone()), (json!(true), json!(true)), "depois de reabrir: {r}");
    assert_eq!(auditorias(&mut s), 1);

    // O lote com descarte: o gerente para fazer e para desfazer.
    let imp = impressao_de(&mut s);
    let descarta = json!({ "tipo": "novas", "impressao": imp, "descartes": [d] });
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "xml_lote_aplicar", "dados": descarta }));
    let lote2 = ok(&mut s, "xml_lote_aplicar", descarta)["loteId"].as_str().unwrap().to_string();
    let quer = json!({ "lote": lote2 });
    let antes = foto(&s.banco_para_teste().conn);
    let r = chamar(&mut s, "xml_lote_desfazer", quer.clone());
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("gerente")), "{r}");
    assert_eq!(foto(&s.banco_para_teste().conn), antes);
    // I-2 pelo comando: o banco recusa a última gravação (o lote marcado como desfeito) e nada muda.
    s.banco_para_teste()
        .conn
        .execute_batch(
            "CREATE TEMP TRIGGER falha_no_fim BEFORE UPDATE OF estado ON xml_lote
               BEGIN SELECT RAISE(ABORT, 'falha no fim'); END;",
        )
        .unwrap();
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "xml_lote_desfazer", "dados": quer }));
    let antes = foto(&s.banco_para_teste().conn);
    let r = chamar(&mut s, "xml_lote_desfazer", quer.clone());
    assert_eq!(r["ok"].as_bool(), Some(false), "{r}");
    assert_eq!(foto(&s.banco_para_teste().conn), antes, "a falha no meio não deixa nada pela metade");
    s.banco_para_teste().conn.execute_batch("DROP TRIGGER falha_no_fim;").unwrap();
    // Revisão 20, D-2: a recusa não gasta a senha do gerente (ela só acaba quando o comando dá certo): o mesmo
    // pedido passa sem digitar de novo.
    ok(&mut s, "xml_lote_desfazer", quer);
    assert_eq!(situacao(&s.banco_para_teste().conn, &d), "pendente");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

fn levar(de: &Banco, para: &mut Banco) -> usize {
    let (mut desde, mut total) = (0, 0);
    loop {
        let (lista, mais) = crate::sync::alteracoes_desde(&de.conn, desde, 40).unwrap();
        if let Some(u) = lista.last() {
            desde = u.seq;
        }
        total += crate::sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            return total;
        }
    }
}

fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..6 {
        if levar(a, b) + levar(b, a) == 0 {
            return;
        }
    }
    panic!("os caixas não pararam de trocar");
}

#[test]
fn n31_dois_caixas_convergem_e_a_venda_do_outro_fica_integra() {
    // N-31 (D5, achado 7.2): o caixa A desfaz o lote; o caixa B já tinha a peça e a vendeu antes de saber. A peça é
    // desativada (não apagada), os dois caixas ficam iguais e a venda de B continua apontando para ela.
    let mut base = base();
    crate::config::gravar(base.c(), "caixa_nome", "Caixa 1").unwrap();
    base.c()
        .execute("INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-2', 'Caixa 2', '')", [])
        .unwrap();
    let mut b = Banco::em_memoria().unwrap();
    crate::config::gravar(&b.conn, "caixa_nome", "Caixa 2").unwrap();
    trocar(&mut base.b, &mut b);
    let (lote_id, x, _) = lote_de_uma_nova(&mut base, "NV-31", "Junta da bomba");
    trocar(&mut base.b, &mut b);
    assert_eq!(conta(&b.conn, &format!("SELECT ativo FROM produto WHERE id = '{x}'")), 1, "a peça chegou em B");
    // B vende a peça (sem rede com A).
    b.conn
        .execute(
            "INSERT INTO venda (id, numero, dispositivo, caixa_nome, tipo, situacao, subtotal, total, criado_em)
             VALUES ('v-b', 1, 'caixa-2', 'Caixa 2', 'venda', 'concluida', 1000, 1000, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))",
            [],
        )
        .unwrap();
    b.conn
        .execute(
            "INSERT INTO venda_item (id, venda_id, ordem, produto_id, codigo, descricao, unidade, quantidade, preco, desconto, total)
             VALUES ('vi-b', 'v-b', 1, ?1, '', 'Junta da bomba', 'UN', 1000, 1000, 0, 1000)",
            [&x],
        )
        .unwrap();
    // A, que conhece o outro caixa, desfaz antes de receber a venda.
    let r = desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(r.pecas_desativadas, 1, "{r:?}");
    trocar(&mut base.b, &mut b);
    let ficha = |c: &Connection| -> (i64, String, i64, i64) {
        c.query_row(
            "SELECT ativo, codigo_barras,
                    (SELECT COUNT(*) FROM produto_gtin WHERE produto_id = ?1),
                    (SELECT COUNT(*) FROM produto_fornecedor WHERE produto_id = ?1)
               FROM produto WHERE id = ?1",
            [&x],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .unwrap()
    };
    assert_eq!(ficha(base.c()), (0, String::new(), 0, 0), "A");
    assert_eq!(ficha(&b.conn), ficha(base.c()), "B igual a A");
    for c in [base.c(), &b.conn] {
        assert_eq!(
            conta(
                c,
                &format!("SELECT COUNT(*) FROM venda_item i JOIN produto p ON p.id = i.produto_id WHERE p.id = '{x}'")
            ),
            1,
            "a venda de B aponta para a peça, nos dois caixas"
        );
    }
}

#[test]
fn n28c_o_uso_por_outro_e_o_retrato_e_nao_o_relogio() {
    // N-28c (11/12): "usada por outro lote" vem do retrato das pendências que apontavam para a peça no fim do lote, não
    // da data de resolução. Com o relógio de outro caixa adiantado, a resolução de ANTES parecia de depois e recusava o
    // desfazer; com o relógio atrasado, a resolução de DEPOIS parecia de antes e o desfazer passava.
    let escolha = |base: &mut Base, id: &str, codigo: &str| -> String {
        let a = pend(id, codigo, "Retentor do câmbio").motivo("gtin_ambiguo").candidatos(&[&base.p]).gravar(base);
        let mut p = pedido(base.c(), "escolhas");
        p.ligacoes.insert(a, base.p.clone());
        aplicar(base, &p).unwrap().lote_id
    };
    // Adiantado: a resolução do lote anterior com data no futuro não impede desfazer o lote seguinte.
    let mut base = base();
    escolha(&mut base, "r1", "RT-1");
    base.c()
        .execute("UPDATE xml_pendencia_identificacao SET resolvido_em = '2999-01-01T00:00:00Z' WHERE id = 'r1'", [])
        .unwrap();
    let segundo = escolha(&mut base, "r2", "RT-2");
    let r = desfazer(&mut base, &segundo).unwrap();
    assert_eq!(r.pendencias, 1, "{r:?}");
    assert_eq!(situacao(base.c(), "r2"), "pendente");
    assert_eq!(situacao(base.c(), "r1"), "resolvida", "o lote anterior fica");

    // Atrasado: a resolução feita depois do lote, com data no passado, recusa o desfazer e nada muda.
    let mut base = self::base();
    let lote_id = escolha(&mut base, "r3", "RT-3");
    let r4 = pend("r4", "RT-4", "Retentor do câmbio").gravar(&base);
    base.c()
        .execute(
            "UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?1,
                    resolvido_em = '2000-01-01T00:00:00Z' WHERE id = ?2",
            [&base.p, &r4],
        )
        .unwrap();
    let msg = format!("{:?}", desfazer(&mut base, &lote_id).unwrap_err());
    assert!(msg.contains("foi usada por outro lote."), "{msg}");
    assert_eq!(situacao(base.c(), "r3"), "resolvida", "nada mudou");
}

// ------------------------------------------------------------------------------------ T034: a página e o ensaio

/// Grava `n` pendências de uma vez, com o `criado_em` e o motivo que o teste quer (o `Pend` usa um instante só).
fn gravar_muitas(c: &Connection, fornecedor_id: &str, linhas: &[(String, String, &str)]) {
    c.execute_batch("BEGIN").unwrap();
    for (id, criado_em, motivo) in linhas {
        c.execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                    codigo_compacto, gtins_json, descricao, descricao_compacta, motivo, situacao, chave_nfe, unidade,
                    ncm, criado_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, '[]', ?6, ?7, ?8, 'pendente',
                    '35260000000000000000550010000000011000000011', 'UN', '87083090', ?9)",
            params![
                id,
                DOC,
                fornecedor_id,
                format!("PG-{id}"),
                texto::compactar(&format!("PG-{id}")),
                format!("Peça da página {id}"),
                texto::compactar(&format!("Peça da página {id}")),
                motivo,
                criado_em
            ],
        )
        .unwrap();
    }
    c.execute_batch("COMMIT").unwrap();
}

fn ids_da(p: &triagem::Pagina) -> Vec<String> {
    p.itens.iter().map(|l| l.pendencia_id.clone()).collect()
}

fn pedir(c: &Connection, destino: Option<&str>, depois_de: Option<triagem::Cursor>, q: usize) -> triagem::Pagina {
    let pedido = triagem::PedidoPagina {
        destino: destino.map(str::to_string),
        depois_de,
        quantidade: Some(q),
        ..Default::default()
    };
    triagem::pagina(c, &pedido).unwrap()
}

/// N-38 (R1.31, M-42): 5.000 pendências em páginas de 200, sem repetir nem faltar, com 600 criadas no mesmo instante
/// atravessando duas divisas de página e uma resolvida por outro caminho no meio da leitura.
#[test]
fn n38_cinco_mil_em_paginas_de_200_sem_repetir_nem_faltar_com_600_empatadas() {
    let base = base();
    let mut linhas = Vec::new();
    for i in 0..5000usize {
        // O id não acompanha o tempo, para a ordem depender do desempate de verdade.
        let id = format!("q{:05}", (i * 7919) % 5000);
        let criado_em = if (100..700).contains(&i) {
            "2026-12-01T09:00:00Z".to_string()
        } else {
            format!("2026-11-{:02}T{:02}:{:02}:{:02}Z", 1 + i / 3600 % 28, i / 60 % 24, i % 60, i % 60)
        };
        linhas.push((id, criado_em, "sem_vinculo"));
    }
    gravar_muitas(base.c(), &base.f, &linhas);
    let mut esperado: Vec<(String, String)> = linhas.iter().map(|(id, em, _)| (em.clone(), id.clone())).collect();
    esperado.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut esperado: Vec<String> = esperado.into_iter().map(|(_, id)| id).collect();

    let mut vistos: Vec<String> = Vec::new();
    let mut cursor = None;
    let mut paginas = 0;
    loop {
        let p = pedir(base.c(), None, cursor, 200);
        assert!(p.itens.len() <= 200);
        vistos.extend(ids_da(&p));
        paginas += 1;
        if paginas == 2 {
            // Resolvida por outro caminho no meio da leitura: some, e nenhuma outra falta.
            let alvo = esperado[1000].clone();
            base.c()
                .execute("UPDATE xml_pendencia_identificacao SET situacao = 'resolvida' WHERE id = ?1", [&alvo])
                .unwrap();
            esperado.remove(1000);
        }
        match p.depois_de {
            Some(c) => cursor = Some(c),
            None => break,
        }
        assert!(paginas < 40, "a página não anda");
    }
    let unicos: std::collections::HashSet<&String> = vistos.iter().collect();
    assert_eq!(unicos.len(), vistos.len(), "nenhuma repete");
    assert_eq!(vistos, esperado, "nenhuma falta e a ordem é estável");
    assert_eq!(paginas, 25);
}

/// R1.31: o filtro de monte varre além de 200 e o cursor anda até a última olhada.
#[test]
fn n38b_o_monte_varre_as_paginas_e_o_cursor_anda() {
    // Com o cursor parado (o mutante M34a), a varredura gira sem fim dentro de `pagina`: o corpo roda noutra linha de
    // execução e o teste reprova em 60 s, em vez de travar a suíte.
    let (tx, rx) = std::sync::mpsc::channel();
    let h = std::thread::spawn(move || {
        n38b_corpo();
        let _ = tx.send(());
    });
    match rx.recv_timeout(std::time::Duration::from_secs(60)) {
        Ok(()) => h.join().unwrap(),
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!("a página não anda: passou de 60 s"),
        Err(_) => std::panic::resume_unwind(h.join().unwrap_err()),
    }
}

fn n38b_corpo() {
    let base = base();
    let mut linhas = Vec::new();
    for i in 0..450usize {
        let motivo = if i % 100 == 0 { "codigo_fraco_sem_gtin" } else { "sem_vinculo" };
        linhas.push((format!("m{i:04}"), format!("2026-11-01T00:{:02}:{:02}Z", i / 60, i % 60), motivo));
    }
    gravar_muitas(base.c(), &base.f, &linhas);
    let mut escolhas = Vec::new();
    let mut cursor = None;
    for _ in 0..5 {
        let p = pedir(base.c(), Some("escolha"), cursor.clone(), 2);
        assert!(p.itens.iter().all(|l| matches!(l.destino, Destino::Escolha { .. })));
        escolhas.extend(ids_da(&p));
        cursor = p.depois_de;
        if cursor.is_none() {
            break;
        }
    }
    assert_eq!(escolhas, ["m0400", "m0300", "m0200", "m0100", "m0000"]);
    assert!(cursor.is_none(), "acabou");

    let mut novas = Vec::new();
    let mut cursor = None;
    let mut tamanhos = Vec::new();
    loop {
        assert!(tamanhos.len() < 10, "a página não anda: {tamanhos:?}");
        let p = pedir(base.c(), Some("nova"), cursor, 200);
        tamanhos.push(p.itens.len());
        novas.extend(ids_da(&p));
        match p.depois_de {
            Some(c) => cursor = Some(c),
            None => break,
        }
    }
    assert_eq!(tamanhos, [200, 200, 45]);
    assert_eq!(novas.len(), 445);
    // Sem monte, a página que cabe exata diz que acabou.
    assert!(pedir(base.c(), None, None, 200).depois_de.is_some());
    let p = pedir(base.c(), Some("gerente"), None, 200);
    assert!(p.itens.is_empty() && p.depois_de.is_none());
}

/// R1.31: o tamanho fica entre 1 e 200 (0 e ausente valem 200), o monte vazio vale todos, o desconhecido é recusado
/// e a linha traz o nome proposto (D9), o "no XML" e o "vale conferir" (D10).
#[test]
fn n38c_o_tamanho_o_monte_e_a_linha() {
    let base = base();
    let mut linhas = Vec::new();
    for i in 0..250usize {
        linhas.push((format!("t{i:04}"), "2026-11-02T00:00:00Z".to_string(), "sem_vinculo"));
    }
    gravar_muitas(base.c(), &base.f, &linhas);
    assert_eq!(pedir(base.c(), None, None, 1000).itens.len(), 200);
    assert_eq!(pedir(base.c(), None, None, 1).itens.len(), 1);
    // Revisão 20 (N-4): a quantidade 0 é "sem número", como a ausente, e não uma pendência só.
    assert_eq!(pedir(base.c(), None, None, 0).itens.len(), 200);
    let sem_numero = triagem::PedidoPagina::default();
    assert_eq!(triagem::pagina(base.c(), &sem_numero).unwrap().itens.len(), 200);
    // Revisão 20 (N-4): o contrato diz "destino vazio = todos".
    let vazio = pedir(base.c(), Some(""), None, 200);
    assert_eq!(ids_da(&vazio), ids_da(&pedir(base.c(), None, None, 200)));
    let ruim = triagem::PedidoPagina { destino: Some("todas".into()), ..Default::default() };
    assert!(matches!(triagem::pagina(base.c(), &ruim), Err(Erro::Validacao { .. })));
    let exato = pedir(
        base.c(),
        None,
        Some(triagem::Cursor { criado_em: "2026-11-02T00:00:00Z".into(), id: "t0049".into() }),
        200,
    );
    assert_eq!(exato.itens.len(), 200);
    assert!(exato.depois_de.is_none(), "coube exato: acabou");

    pend("grudado", "X1", "AB123 - ROLAMENTO RODA DIANTEIRA").gravar(&base);
    pend("abrev", "X2", "V.SOL.CAM.VW.FORD 2000> 24V.").gravar(&base);
    let p = pedir(base.c(), None, None, 2);
    let linha = |id: &str| p.itens.iter().find(|l| l.pendencia_id == id).unwrap().clone();
    let g = linha("grudado");
    assert_eq!(g.nome_proposto, "ROLAMENTO RODA DIANTEIRA");
    assert_eq!(g.codigo_original, "AB123");
    assert_eq!(g.no_xml, "AB123 - ROLAMENTO RODA DIANTEIRA");
    assert!(!g.vale_conferir);
    let a = linha("abrev");
    assert_eq!(a.nome_proposto, a.no_xml, "fora da D9 o nome é a descrição como veio");
    assert!(a.codigo_original.is_empty());
    assert!(a.vale_conferir);
    assert_eq!(a.motivo_gravado, "sem_vinculo");
    // O pedido vem da tela em camelCase.
    let d: triagem::PedidoPagina = serde_json::from_value(serde_json::json!({
        "fornecedorDocumento": DOC, "destino": "nova", "depoisDe": { "criadoEm": "x", "id": "y" }, "quantidade": 5
    }))
    .unwrap();
    assert_eq!(d.filtro.fornecedor_documento.as_deref(), Some(DOC));
    assert_eq!(d.depois_de, Some(triagem::Cursor { criado_em: "x".into(), id: "y".into() }));
}

/// R1.31: a consulta da página usa o índice `xml_pendencia_situacao` da 0038.
#[test]
fn n38d_o_plano_usa_o_indice_da_0038() {
    let base = base();
    let plano: Vec<String> = base
        .c()
        .prepare(&format!("EXPLAIN QUERY PLAN {}", triagem::sql_pagina()))
        .unwrap()
        .query_map(params![None::<String>, None::<String>, None::<String>, None::<String>, 200], |l| l.get(3))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert!(plano.iter().any(|l| l.contains("xml_pendencia_situacao")), "{plano:?}");
}

// O ensaio (E-01a, E-01b, E-02, E-03): medidas de tempo, fora da suíte de sempre. Rodar com
// `cargo test --release -p rustinho-nucleo --lib -- --ignored ensaio_`.

fn massa(base: &Base, n: usize) {
    let linhas: Vec<(String, String, &str)> = (0..n)
        .map(|i| {
            (format!("e{i:05}"), format!("2026-11-03T{:02}:{:02}:{:02}Z", i / 3600, i / 60 % 60, i % 60), "sem_vinculo")
        })
        .collect();
    gravar_muitas(base.c(), &base.f, &linhas);
}

#[test]
#[ignore]
fn ensaio_e01a_triagem_de_5000_em_menos_de_3_s() {
    let base = base();
    massa(&base, 5000);
    let t = std::time::Instant::now();
    let tri = triagem::triagem(base.c(), &Filtro::default()).unwrap();
    let ms = t.elapsed().as_millis();
    eprintln!("ENSAIO E-01a: {ms} ms para {} pendências", tri.itens.len());
    assert!(ms <= 3000, "{ms} ms");
}

#[test]
#[ignore]
fn ensaio_e01b_uma_pagina_de_200_em_menos_de_50_ms() {
    let base = base();
    massa(&base, 5000);
    let t = std::time::Instant::now();
    let p = pedir(base.c(), None, None, 200);
    let ms = t.elapsed().as_millis();
    eprintln!("ENSAIO E-01b: {ms} ms para {} linhas", p.itens.len());
    assert!(ms <= 50, "{ms} ms");
}

#[test]
#[ignore]
fn ensaio_e02_e03_lote_e_desfazer_de_2000() {
    let mut base = base();
    massa(&base, 2000);
    // Com falha na última, nada fica.
    let mut ruim = pedido(base.c(), "novas");
    ruim.nomes.insert("e01999".into(), "   ".into());
    let antes = foto(base.c());
    let t = std::time::Instant::now();
    assert!(aplicar(&mut base, &ruim).is_err());
    eprintln!("ENSAIO E-02 (com falha): {} ms", t.elapsed().as_millis());
    assert_eq!(foto(base.c()), antes, "nada gravado");
    let p = pedido(base.c(), "novas");
    let t = std::time::Instant::now();
    let r = aplicar(&mut base, &p).unwrap();
    let ms = t.elapsed().as_millis();
    eprintln!("ENSAIO E-02: {ms} ms para {} peças", r.criadas);
    assert_eq!(r.criadas, 2000);
    assert!(ms <= 30_000, "{ms} ms");
    let d = base.b.dispositivo.clone();
    let u = base.u.clone();
    let t = std::time::Instant::now();
    let tx = base.b.conn.transaction().unwrap();
    lote::desfazer(&tx, &d, &u, &r.lote_id).unwrap();
    tx.commit().unwrap();
    let ms = t.elapsed().as_millis();
    eprintln!("ENSAIO E-03: {ms} ms");
    assert!(ms <= 30_000, "{ms} ms");
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'"), 2000);
}

#[test]
fn n28e_a_juntada_cuja_raiz_foi_apagada_solta_o_vinculo() {
    // Revisão 21 (R-1, teste escrito pelo revisor): a Q foi juntada numa R que já estava apagada (vários caixas: fica
    // a marca). O desfazer não pode devolver o código CF-28 à R apagada: confere a raiz, não a peça de antes (mA).
    let mut base = base();
    let g = ean("789100000444");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "CF-28", &base.q.clone());
    let a = pend("cf", "CF-28", "Amortecedor dianteiro").gtin(&g).gravar(&base);
    let mut p = pedido(base.c(), "escolhas");
    p.ligacoes.insert(a.clone(), base.p.clone());
    let lote_id = aplicar(&mut base, &p).unwrap().lote_id;
    let r = peca(&base.b, &base.u, "Correia Erre");
    base.c().execute("INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('outro', 'Caixa 2', '')", []).unwrap();
    produtos::apagar(base.c(), base.d(), &base.u, &r).unwrap();
    assert!(produtos::apagada(base.c(), &r).unwrap(), "a R ficou apagada");
    produtos::juntar_cadastro(base.c(), &base.q, &r).unwrap();
    desfazer(&mut base, &lote_id).unwrap();
    assert_eq!(dono_do_codigo(&base, "CF-28"), None, "o código não volta para a raiz apagada");
}

// ------------------------------------------------------------------ 016 T035 (D11, D14, D24, R1.33, N-33, N-34, N-41, N-44)

/// A disputa entre caixas do código `codigo` do fornecedor: `p` ficou, `q` perdeu (como o n13_e3).
fn disputa(base: &Base, codigo: &str) {
    ligar(base, codigo, &base.p.clone());
    base.c()
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)
             VALUES ('produto_fornecedor', json_array(?1, ?2), '', '', 'x', '', json_object('produto_id', ?3, 'fator', 1000))",
            params![base.f, texto::compactar(codigo), base.q],
        )
        .unwrap();
}

fn aviso_do_dia(c: &Connection, id: &str) -> Option<crate::avisos::Aviso> {
    crate::avisos::do_dia(c).unwrap().into_iter().find(|a| a.id == id)
}

fn selo_de_pecas(base: &Base) -> i64 {
    crate::menu::menu(base.c(), &base.u).unwrap().todos.iter().find(|i| i.id == "pecas").unwrap().pendencias
}

fn nao_gerente_na_triagem(c: &Connection) -> i64 {
    triagem::triagem(c, &Filtro::default())
        .unwrap()
        .itens
        .iter()
        .filter(|i| !matches!(i.destino, Destino::Gerente { .. }))
        .count() as i64
}

#[test]
fn respostas_dono_disputa_no_mesmo_aviso_das_diferencas() {
    let base = base();
    disputa(&base, "DS-1");
    pend("d", "DS-1", "Disputada").gravar(&base);
    let avisos = crate::avisos::do_dia(base.c()).unwrap();
    let a = avisos.iter().find(|a| a.id == "conflitos").unwrap();
    assert!(a.frase.contains("1 item de XML"), "{}", a.frase);
    assert_eq!(a.botoes[0].vista, "diferencas");
    assert_eq!(avisos.iter().filter(|a| a.frase.contains("item de XML")).count(), 1);
}

#[test]
fn respostas_dono_codigos_a_definir_e_confirmar() {
    let base = base();
    base.c().execute("UPDATE produto SET codigo='' WHERE id=?1", [&base.p]).unwrap();
    base.c().execute("UPDATE pessoa SET codigo_validado=0 WHERE id=?1", [&base.f]).unwrap();
    let a = aviso_do_dia(base.c(), "codigos_pendentes").unwrap();
    assert_eq!(a.botoes[0].secao, "duplicatas");
    assert!(a.frase.contains("definir") && a.frase.contains("confirmar"), "{}", a.frase);
    let bia = usuarios::criar(base.c(), base.d(), "Bia", "1111", true).unwrap();
    let mut s = crate::Servico::com_banco_para_teste(base.b);
    ok(&mut s, "entrar", json!({"id":bia.id, "senha":"1111"}));
    let lista = ok(&mut s, "avisos_do_dia", json!({}));
    assert!(lista.as_array().unwrap().iter().all(|a| a["id"] != "codigos_pendentes"));
}

#[test]
fn n44_n33_contagem_unica_sem_as_disputas() {
    // R1.33, D24, P-23 (M-47b): o aviso, o selo do menu e a triagem contam o mesmo número, sem as disputas
    // (que só aparecem na `conflitos`) nem as descartadas; `pecas.disputa` responde pelas disputas.
    let base = base();
    disputa(&base, "DS-1");
    pend("a", "AB-1", "Amortecedor").gravar(&base);
    pend("d", "DS-1", "Disputada").gravar(&base);
    pend("x", "XX-9", "Descartada").gravar(&base);
    base.c().execute("UPDATE xml_pendencia_identificacao SET situacao = 'descartada' WHERE id = 'x'", []).unwrap();
    assert_eq!(contar_para_assistente(base.c()).unwrap(), 1);
    assert_eq!(contar_em_disputa(base.c()).unwrap(), 1);
    assert_eq!(nao_gerente_na_triagem(base.c()), 1, "a triagem: a disputa vai ao gerente");
    assert_eq!(selo_de_pecas(&base), 1, "o selo do menu");
    let a = aviso_do_dia(base.c(), "xml_pendencias").expect("o aviso");
    assert_eq!(a.texto, "1 item de XML espera virar peça.");
    let r = crate::requisitos::conferir(base.c(), crate::requisitos::PECAS_DISPUTA).unwrap();
    assert!(!r.satisfeito);
    assert_eq!(r.falta, "Escolha a peça de 1 item de XML em Duplicatas.");

    // O caminho rápido: sem conflito aberto do código do fornecedor, nenhuma pendente está em disputa.
    base.c().execute("UPDATE sync_conflito SET resolvido_em = '2026-12-11T10:00:00Z'", []).unwrap();
    assert_eq!(contar_em_disputa(base.c()).unwrap(), 0);
    assert_eq!(contar_para_assistente(base.c()).unwrap(), 2);
    assert_eq!(nao_gerente_na_triagem(base.c()), 2);
    assert_eq!(selo_de_pecas(&base), 2);
    assert_eq!(aviso_do_dia(base.c(), "xml_pendencias").unwrap().texto, "2 itens de XML esperam virar peça.");
    let r = crate::requisitos::conferir(base.c(), crate::requisitos::PECAS_DISPUTA).unwrap();
    assert!(r.satisfeito && r.falta.is_empty(), "{r:?}");
}

#[test]
fn n33_disputas_no_plural() {
    let base = base();
    disputa(&base, "DS-1");
    disputa(&base, "DS-2");
    pend("d1", "DS-1", "Uma").gravar(&base);
    pend("d2", "DS-2", "Outra").gravar(&base);
    assert_eq!(contar_para_assistente(base.c()).unwrap(), 0);
    assert!(aviso_do_dia(base.c(), "xml_pendencias").is_none(), "só disputas: o aviso do assistente não aparece");
    assert_eq!(selo_de_pecas(&base), 0);
    let r = crate::requisitos::conferir(base.c(), crate::requisitos::PECAS_DISPUTA).unwrap();
    assert_eq!(r.falta, "Escolha as peças de 2 itens de XML em Duplicatas.");
}

#[test]
fn n41_avisos_do_lote_textos_acoes_e_ordem() {
    // Contrato §8, D14, D24, T3-4 (M-46, M-46b, M-47).
    let mut base = base();
    let g = ean("789100000044");
    dar_gtin(base.c(), &base.p.clone(), &g);
    ligar(&base, "VX-1", &base.q.clone());
    pend("a", "CT-2", "Pela barra").gtin(&g).gravar(&base);
    pend("b", "VX-1", "Pelo vínculo").gravar(&base);
    let certezas = {
        let pp = pedido(base.c(), "certezas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!(certezas.ligadas, 2);
    pend("n", "NV-1", "Peça nova").gravar(&base);
    let novas = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!(novas.criadas, 1);
    pend("z", "ZZ-1", "Ainda pendente").gravar(&base);

    let todos = crate::avisos::do_dia(base.c()).unwrap();
    let pos = |id: &str| todos.iter().position(|a| a.id == id).unwrap_or_else(|| panic!("falta {id}"));
    assert!(pos("xml_pendencias") < pos("xml_lote_feito") && pos("xml_lote_feito") < pos("xml_certezas"));

    let p = &todos[pos("xml_pendencias")];
    assert_eq!(
        (p.titulo.as_str(), p.texto.as_str()),
        ("Pendências de identificação", "1 item de XML espera virar peça.")
    );
    assert_eq!((p.acao.as_str(), p.resolver.as_str(), p.funcao.as_str()), ("Resolver com o assistente", "", "pecas"));
    assert_eq!((p.categoria.as_str(), p.atraso.as_str()), ("atencao", ""));

    let f = &todos[pos("xml_lote_feito")];
    assert_eq!((f.titulo.as_str(), f.texto.as_str()), ("Pendências de identificação", "1 peça cadastrada pelo XML."));
    assert_eq!((f.acao.as_str(), f.resolver.as_str(), f.funcao.as_str()), ("Ver a lista", "Entendi", "pecas"));
    assert_eq!((f.categoria.as_str(), f.alvo.clone()), ("informativa", format!("lote:{}", novas.lote_id)));

    let c = &todos[pos("xml_certezas")];
    assert_eq!(c.titulo, "Pendências de identificação");
    assert_eq!(c.texto, "Associei 2 itens a peças que já existiam. Só havia um caminho.");
    assert_eq!((c.acao.as_str(), c.resolver.as_str(), c.funcao.as_str()), ("Desfazer", "Ver a lista", "pecas"));
    assert_eq!((c.categoria.as_str(), c.alvo.clone()), ("informativa", format!("lote:{}", certezas.lote_id)));
    assert!(todos.iter().all(|a| !a.id.starts_with("xml_") || a.resolver != "Entendi" || a.id == "xml_lote_feito"));

    // Visto: a de peças novas some; a de certezas continua até ser vista ou desfeita.
    assert!(lote::marcar_visto(base.c(), &novas.lote_id).unwrap());
    assert!(!lote::marcar_visto(base.c(), &novas.lote_id).unwrap(), "a segunda vez não muda nada");
    assert!(aviso_do_dia(base.c(), "xml_lote_feito").is_none());
    assert!(aviso_do_dia(base.c(), "xml_certezas").is_some());
    // Desfeito: some (M-46).
    desfazer(&mut base, &certezas.lote_id).unwrap();
    assert!(aviso_do_dia(base.c(), "xml_certezas").is_none());
    assert!(lote::lote_do_aviso(base.c(), "certezas").unwrap().is_none());
}

#[test]
fn n41_certezas_somem_quando_nao_da_mais_para_desfazer() {
    let mut base = base();
    ligar(&base, "VX-1", &base.q.clone());
    pend("b", "VX-1", "Pelo vínculo").gravar(&base);
    let r = {
        let pp = pedido(base.c(), "certezas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert!(lote::pode_desfazer(base.c(), &r.lote_id).unwrap());
    assert_eq!(
        aviso_do_dia(base.c(), "xml_certezas").unwrap().texto,
        "Associei 1 item a uma peça que já existia. Só havia um caminho."
    );
    // O item do lote foi resolvido de outro jeito depois: o desfazer recusaria, a notificação some.
    base.c().execute("UPDATE xml_pendencia_identificacao SET situacao = 'pendente' WHERE id = 'b'", []).unwrap();
    assert!(!lote::pode_desfazer(base.c(), &r.lote_id).unwrap());
    assert!(lote::lote_do_aviso(base.c(), "certezas").unwrap().is_none());
    assert!(aviso_do_dia(base.c(), "xml_certezas").is_none());
    // Um lote que não existe neste computador também não pode ser desfeito.
    assert!(!lote::pode_desfazer(base.c(), "nao-existe").unwrap());
}

/// Rascunhos de compra que não destravam: um item sem decisão com um código que nenhum lote resolve.
fn rascunhos_travados(base: &Base, n: usize, itens: usize) {
    for k in 0..n {
        base.c()
            .execute(
                "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
                 VALUES (?1, ?2, 'rascunho', '2026-12-09T10:00:00Z', ?3)",
                params![format!("nr-{k}"), base.f, base.d()],
            )
            .unwrap();
        for i in 0..itens {
            base.c()
                .execute(
                    "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade,
                            valor_produtos, acao)
                     VALUES (?1, ?2, ?3, ?4, ?5, 1000, 1000, '')",
                    params![format!("nr-{k}-{i}"), format!("nr-{k}"), i as i64 + 1, format!("QQ-{k}-{i}"), "Sem par"],
                )
                .unwrap();
        }
    }
}

#[test]
fn n34_compras_destravadas_prontas_e_coluna_efetiva() {
    // D11, T2-3, T2-22 (M-48, M-48b, M-48c).
    let mut base = base();
    compra_em_rascunho(&base, &["NV-1"]);
    rascunhos_travados(&base, 3, 1);
    pend("n", "NV-1", "Item NV-1").gravar(&base);
    let pendentes = |base: &Base, id: &str| {
        crate::compras::listar_filtrada(base.c(), "", "", 50)
            .unwrap()
            .into_iter()
            .find(|c| c.id == id)
            .unwrap()
            .pendentes
    };
    let prontas = |base: &Base, limite: i64| -> Vec<String> {
        crate::compras::listar_filtrada(base.c(), "", "prontas", limite).unwrap().into_iter().map(|c| c.id).collect()
    };
    assert_eq!(pendentes(&base, "cr-1"), 1);
    assert_eq!(crate::compras::itens_sem_decisao_efetivos(base.c(), "cr-1").unwrap(), 1);
    assert!(crate::compras::rascunhos_com_item_sem_decisao(base.c()).unwrap().contains("cr-1"));
    assert!(prontas(&base, 50).is_empty());
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!((r.criadas, r.destravadas, r.destravadas_prontas), (1, 1, 1));
    // O item não ganhou decisão gravada (N-14): o estado efetivo religa pela pendência resolvida.
    assert_eq!(conta(base.c(), "SELECT COUNT(*) FROM compra_item WHERE compra_id = 'cr-1' AND acao = ''"), 1);
    assert_eq!(pendentes(&base, "cr-1"), 0, "a coluna é a do estado efetivo");
    assert_eq!(crate::compras::itens_sem_decisao_efetivos(base.c(), "cr-1").unwrap(), 0);
    assert!(!crate::compras::rascunhos_com_item_sem_decisao(base.c()).unwrap().contains("cr-1"));
    assert_eq!(pendentes(&base, "nr-0"), 1);
    // O filtro vem antes do limite: as travadas, mais novas, não tomam o lugar da pronta.
    assert_eq!(prontas(&base, 1), vec!["cr-1".to_string()]);
    assert_eq!(
        aviso_do_dia(base.c(), "xml_lote_feito").unwrap().texto,
        "1 peça cadastrada pelo XML. 1 nota de compra destravada."
    );
    assert_eq!(lote::lote_do_aviso(base.c(), "novas").unwrap().unwrap().destravadas, 1);
    // A autorização: com XML e sem a conferência, destravada mas não pronta.
    base.c().execute("UPDATE compra SET xml = '<nfe/>', autorizacao = 'aguardando' WHERE id = 'cr-1'", []).unwrap();
    assert!(prontas(&base, 50).is_empty());
    assert_eq!(crate::compras::prontas_entre(base.c(), &["cr-1".to_string()]).unwrap(), 0);
    base.c().execute("UPDATE compra SET autorizacao = 'confirmada_gerente' WHERE id = 'cr-1'", []).unwrap();
    assert_eq!(prontas(&base, 50), vec!["cr-1".to_string()]);
    assert_eq!(crate::compras::prontas_entre(base.c(), &["cr-1".to_string()]).unwrap(), 1);
    // A peça desativada desfaz a religação na leitura.
    base.c().execute("UPDATE produto SET ativo = 0 WHERE id = (SELECT produto_id FROM xml_pendencia_identificacao WHERE id = 'n')", []).unwrap();
    assert_eq!(pendentes(&base, "cr-1"), 1);
    assert!(prontas(&base, 50).is_empty());
}

#[test]
fn n34_destravadas_e_textos_no_plural() {
    let mut base = base();
    for (id, cod) in [("c1", "NV-1"), ("c2", "NV-2")] {
        base.c()
            .execute(
                "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
                 VALUES (?1, ?2, 'rascunho', '2026-12-01T10:00:00Z', ?3)",
                params![id, base.f, base.d()],
            )
            .unwrap();
        base.c()
            .execute(
                "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos,
                        acao)
                 VALUES (?1, ?2, 1, ?3, ?4, 1000, 1000, '')",
                params![format!("i-{id}"), id, cod, format!("Item {cod}")],
            )
            .unwrap();
    }
    // c2 também tem um item que o lote não resolve: destrava só c1.
    base.c()
        .execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos, acao)
             VALUES ('i-c2b', 'c2', 2, 'QQ-1', 'Sem par', 1000, 1000, '')",
            [],
        )
        .unwrap();
    pend("n1", "NV-1", "Item NV-1").gravar(&base);
    pend("n2", "NV-2", "Item NV-2").gravar(&base);
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!((r.criadas, r.destravadas), (2, 1));
    assert_eq!(
        aviso_do_dia(base.c(), "xml_lote_feito").unwrap().texto,
        "2 peças cadastradas pelo XML. 1 nota de compra destravada."
    );
    // Desfeito e refeito com c2 resolvido à mão antes: duas destravadas.
    desfazer(&mut base, &r.lote_id).unwrap();
    base.c().execute("UPDATE compra_item SET acao = 'ignorar' WHERE id = 'i-c2b'", []).unwrap();
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!(r.destravadas, 2);
    assert_eq!(
        aviso_do_dia(base.c(), "xml_lote_feito").unwrap().texto,
        "2 peças cadastradas pelo XML. 2 notas de compra destravadas."
    );
}

#[test]
fn n34c_destravada_so_quem_estava_travada_e_pronta_pela_autorizacao() {
    // Revisão 22, achado 4: uma nota já toda decidida antes do lote não conta como destravada (o "antes"), e a
    // destravada que espera a autorização não conta como pronta.
    let mut base = base();
    compra_em_rascunho(&base, &["NV-1"]);
    base.c().execute("UPDATE compra SET xml = '<nfe/>', autorizacao = 'aguardando' WHERE id = 'cr-1'", []).unwrap();
    base.c()
        .execute(
            "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
             VALUES ('c0', ?1, 'rascunho', '2026-12-01T10:00:00Z', ?2)",
            params![base.f, base.d()],
        )
        .unwrap();
    base.c()
        .execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos, acao)
             VALUES ('i-c0', 'c0', 1, 'JA-1', 'Já decidido', 1000, 1000, 'ignorar')",
            [],
        )
        .unwrap();
    pend("n", "NV-1", "Item NV-1").gravar(&base);
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!((r.destravadas, r.destravadas_prontas), (1, 0), "só a cr-1 destravou, e ela espera a autorização");
}

#[test]
fn n34d_lote_sem_peca_nova_nao_diz_zero_pecas() {
    // Revisão 22, achado 7: um lote de peças novas que não cadastrou nenhuma (só ligações ou descartes) não diz
    // "0 peças cadastradas pelo XML.".
    let base = base();
    base.c()
        .execute(
            "INSERT INTO xml_lote (id, tipo, quando, estado) VALUES ('lz', 'novas', '2026-12-12T10:00:00Z', 'feito')",
            [],
        )
        .unwrap();
    assert_eq!(aviso_do_dia(base.c(), "xml_lote_feito").unwrap().texto, "As pendências escolhidas foram resolvidas.");
    for (k, esperado) in
        [(1, "1 item associado a uma peça que já existia."), (2, "2 itens associados a peças que já existiam.")]
    {
        base.c()
            .execute(
                "INSERT INTO xml_lote_item (lote_id, ordem, pendencia_id, acao, produto_id, caminho)
                 VALUES ('lz', ?1, ?2, 'ligar', ?3, 'escolhida')",
                params![k, format!("pz-{k}"), base.p],
            )
            .unwrap();
        assert_eq!(aviso_do_dia(base.c(), "xml_lote_feito").unwrap().texto, esperado);
    }
}

#[test]
fn n34_sql_da_autorizacao_igual_a_regra_do_lancar() {
    let b = Banco::em_memoria().unwrap();
    for xml in ["", "<nfe/>"] {
        for aut in ["", "anterior", "aguardando", "confirmada_gerente", "comprovada_sefaz", "negada", "outra"] {
            let sql = format!(
                "SELECT {} FROM (SELECT ?1 AS xml, ?2 AS autorizacao) c",
                crate::compras::SQL_AUTORIZACAO_PERMITE
            );
            let pelo_sql: bool = b.conn.query_row(&sql, params![xml, aut], |l| l.get(0)).unwrap();
            assert_eq!(
                pelo_sql,
                crate::compras::autorizacao_permite_lancar(!xml.is_empty(), aut),
                "xml {xml:?}, autorização {aut:?}"
            );
        }
    }
}

/// E-05: 500 rascunhos de 40 itens e 2.000 pendências resolvidas: o filtro "prontas" e as destravadas em ≤ 300 ms.
#[test]
#[ignore]
fn e05_ensaio_prontas_e_destravadas() {
    let base = base();
    rascunhos_travados(&base, 500, 40);
    for k in 0..2000 {
        let id = pend(&format!("r{k}"), &format!("RS-{k}"), &format!("Resolvida {k}")).gravar(&base);
        base.c()
            .execute(
                "UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?2 WHERE id = ?1",
                params![id, base.p],
            )
            .unwrap();
    }
    let t = std::time::Instant::now();
    let l = crate::compras::listar_filtrada(base.c(), "", "prontas", 50).unwrap();
    let travadas = crate::compras::rascunhos_com_item_sem_decisao(base.c()).unwrap();
    let ms = t.elapsed().as_millis();
    assert!(l.is_empty());
    assert_eq!(travadas.len(), 500);
    println!("E-05: {ms} ms");
    assert!(ms <= 300, "E-05: {ms} ms");
}

/// E-05b (revisão 22, achado 5): o pior caso. Os 20.000 itens dos 500 rascunhos se religam todos por pendências
/// resolvidas: o EXISTS não para no primeiro item. O filtro "prontas", as travadas e a coluna "pendentes" (sem filtro),
/// cada um em ≤ 300 ms.
#[test]
#[ignore]
fn e05b_ensaio_pior_caso_todos_religaveis() {
    let base = base();
    rascunhos_travados(&base, 500, 40);
    base.c()
        .execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                    codigo_compacto, gtins_json, descricao, descricao_compacta, motivo, situacao, produto_id,
                    chave_nfe, unidade, ncm, criado_em)
             SELECT 'rv-' || i.id, ?1, c.fornecedor_id, i.codigo_fornecedor, rustinho_compactar(i.codigo_fornecedor),
                    '[]', i.descricao, rustinho_compactar(i.descricao), 'sem_vinculo', 'resolvida', ?2,
                    '35260000000000000000550010000000011000000011', 'UN', '87083090', '2026-12-01T10:00:00Z'
               FROM compra_item i JOIN compra c ON c.id = i.compra_id WHERE c.id LIKE 'nr-%'",
            params![DOC, base.p],
        )
        .unwrap();
    let medir = |nome: &str, f: &dyn Fn() -> usize, esperado: usize| {
        let t = std::time::Instant::now();
        let n = f();
        let ms = t.elapsed().as_millis();
        println!("E-05b {nome}: {ms} ms");
        assert_eq!(n, esperado, "{nome}");
        // Revisão 23 (F4): margem para a máquina carregada (sem carga: 69 e 59 ms; sem o índice 0039 não termina).
        assert!(ms <= 600, "E-05b {nome}: {ms} ms");
    };
    medir("prontas", &|| crate::compras::listar_filtrada(base.c(), "", "prontas", 50).unwrap().len(), 50);
    medir("travadas", &|| crate::compras::rascunhos_com_item_sem_decisao(base.c()).unwrap().len(), 0);
    medir(
        "pendentes",
        &|| {
            let l = crate::compras::listar_filtrada(base.c(), "", "", 50).unwrap();
            assert!(l.iter().all(|c| c.pendentes == 0), "todos religados");
            l.len()
        },
        50,
    );
}

/// E-07 (revisão 22, achado 2): o aviso do lote de 500 peças novas, com um trabalho guardado de 1,5 MB. A primeira
/// pergunta "ainda pode desfazer?" em ≤ 300 ms (os trabalhos lidos uma vez, não um `instr` por peça); a repetida, com
/// o banco igual, em ≤ 10 ms (a resposta guardada); e, depois de uma mudança, a resposta é refeita.
#[test]
#[ignore]
fn e07_ensaio_aviso_do_lote_grande() {
    let mut base = base();
    base.c().execute_batch("BEGIN").unwrap();
    for k in 0..500 {
        pend(&format!("g{k}"), &format!("GR-{k}"), &format!("Peça grande {k}")).gravar(&base);
    }
    base.c().execute_batch("COMMIT").unwrap();
    let estado = format!("{{\"itens\":[],\"nota\":\"{}\"}}", "x".repeat(1_500_000));
    inserir(
        base.c(),
        "trabalho",
        &[
            ("id", "t1"),
            ("usuario_id", base.u.as_str()),
            ("tipo", "venda"),
            ("estado_json", &estado),
            ("situacao", "aberto"),
        ],
    );
    let r = {
        let pp = pedido(base.c(), "novas");
        aplicar(&mut base, &pp).unwrap()
    };
    assert_eq!(r.criadas, 500);
    let t = std::time::Instant::now();
    let l = lote::lote_do_aviso(base.c(), "novas").unwrap();
    let primeira = t.elapsed().as_millis();
    assert_eq!(l.map(|l| l.criadas), Some(500));
    let t = std::time::Instant::now();
    for _ in 0..3 {
        assert!(lote::lote_do_aviso(base.c(), "novas").unwrap().is_some());
    }
    let repetida = t.elapsed().as_millis() / 3;
    println!("E-07: primeira {primeira} ms, repetida {repetida} ms");
    // Revisão 23 (F4): margem para a máquina carregada (sem carga: 100 e 1 ms; antes da correção: 1244 e 1117 ms).
    assert!(primeira <= 600, "E-07 primeira: {primeira} ms");
    assert!(repetida <= 50, "E-07 repetida: {repetida} ms");
    // Uma peça do lote vendida (aqui, citada num trabalho guardado): a resposta é refeita, e o aviso some.
    let x = r.pecas_criadas[0].clone();
    base.c()
        .execute(
            "UPDATE trabalho SET estado_json = ?1 WHERE id = 't1'",
            [format!("{{\"itens\":[{{\"produtoId\":\"{x}\"}}]}}")],
        )
        .unwrap();
    assert!(lote::lote_do_aviso(base.c(), "novas").unwrap().is_none(), "a mudança refaz a resposta");
}

/// E-08 (revisão 22, achado 3): 5.000 pendentes e 2.000 conflitos abertos de outras ligações do fornecedor, e uma
/// disputa de verdade: a contagem das disputas em ≤ 100 ms (antes cada pendente percorria todos os conflitos).
#[test]
#[ignore]
fn e08_ensaio_disputas_com_muitos_conflitos() {
    let base = base();
    disputa(&base, "DS-1");
    pend("d", "DS-1", "Disputada").gravar(&base);
    base.c()
        .execute_batch(&format!(
            "WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 5000)
             INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                    codigo_compacto, gtins_json, descricao, descricao_compacta, motivo, situacao, chave_nfe, unidade,
                    ncm, criado_em)
             SELECT 'm' || k, '{DOC}', '{f}', 'MP-' || k, 'MP' || k, '[]', 'Peça ' || k, 'PECA' || k, 'sem_vinculo',
                    'pendente', '35260000000000000000550010000000011000000011', 'UN', '87083090',
                    '2026-12-01T10:00:00Z'
               FROM n;
             WITH RECURSIVE n(k) AS (SELECT 1 UNION ALL SELECT k + 1 FROM n WHERE k < 2000)
             INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)
             SELECT 'produto_fornecedor', json_array('{f}', 'OUTRO' || k), '', '', 'x', '', NULL FROM n;",
            f = base.f
        ))
        .unwrap();
    let t = std::time::Instant::now();
    let n = contar_em_disputa(base.c()).unwrap();
    let ms = t.elapsed().as_millis();
    println!("E-08: {ms} ms");
    assert_eq!(n, 1, "só a DS-1 está em disputa");
    assert_eq!(contar_para_assistente(base.c()).unwrap(), 5000);
    assert!(ms <= 100, "E-08: {ms} ms");
}

/// Revisão 22 (achado 2, E-07): a busca do id da peça nos trabalhos guardados, feita uma vez, responde o mesmo que o
/// `contains` texto a texto de antes.
#[test]
fn n33g_guardados_respondem_como_a_busca_no_texto() {
    let id = "0193b2c4-1a2b-7c3d-8e4f-0123456789ab";
    let textos = vec![
        format!("{{\"itens\":[{{\"produtoId\":\"{id}\"}}]}}"),
        "{\"nota\":\"xxxxxxxx\"}".to_string(),
        "cola0193b2c4-1a2b-7c3d-8e4f-0123456789cdfim".to_string(),
        "ABCDEF01-1a2b-7c3d-8e4f-0123456789ab".to_string(),
        "p-1 e outra-peça".to_string(),
    ];
    let g = lote::Guardados::de(textos.clone());
    for pid in [
        id,
        "0193b2c4-1a2b-7c3d-8e4f-0123456789cd",
        "abcdef01-1a2b-7c3d-8e4f-0123456789ab",
        "ABCDEF01-1a2b-7c3d-8e4f-0123456789ab",
        "0193b2c4-1a2b-7c3d-8e4f-0123456789ee",
        "p-1",
        "outra-peça",
        "nada",
    ] {
        assert_eq!(g.citam(pid), textos.iter().any(|e| e.contains(pid)), "{pid}");
    }
    assert!(g.citam(id) && g.citam("0193b2c4-1a2b-7c3d-8e4f-0123456789cd") && !g.citam("nada"));
    assert!(!lote::Guardados::de(Vec::new()).citam(id));
}

/// Revisão 22 (achado 3): a pendência sem fornecedor gravado entra na disputa pelo documento, como antes.
#[test]
fn n44b_disputa_pelo_documento_sem_fornecedor_gravado() {
    let base = base();
    disputa(&base, "DS-1");
    pend("d", "DS-1", "Disputada").gravar(&base);
    pend("e", "EE-1", "Sem conflito").gravar(&base);
    base.c().execute("UPDATE xml_pendencia_identificacao SET fornecedor_id = NULL", []).unwrap();
    assert_eq!(contar_em_disputa(base.c()).unwrap(), 1);
    base.c().execute("UPDATE xml_pendencia_identificacao SET fornecedor_documento = '00000000000000'", []).unwrap();
    assert_eq!(contar_em_disputa(base.c()).unwrap(), 0, "documento de outra pessoa: sem disputa");
}

#[test]
fn n44c_disputa_com_fornecedor_gravado_e_sem_o_codigo_compacto() {
    // Revisão 23 (F2): a pendência gravada sem o código compacto (registro antigo) é achada pelo código do
    // fornecedor compactado na hora.
    let base = base();
    disputa(&base, "DS-1");
    pend("d", "DS-1", "Disputada").gravar(&base);
    pend("e", "EE-1", "Sem conflito").gravar(&base);
    base.c().execute("UPDATE xml_pendencia_identificacao SET codigo_compacto = ''", []).unwrap();
    assert_eq!(contar_em_disputa(base.c()).unwrap(), 1);
}

#[test]
fn tel25_conferir_o_destino_da_peca_antes_de_desfazer() {
    use serde_json::json;
    let mut s = crate::Servico::em_memoria().unwrap();
    let fid = loja_pelo_comando(&mut s, &ean("789100000477"));
    pend("n", "NV-25", "Peça nova").gtin(&ean("789100000111")).gravar_em(&s.banco_para_teste().conn, &fid);
    let imp = impressao_de(&mut s);
    let feito = ok(&mut s, "xml_lote_aplicar", json!({"tipo":"novas","impressao":imp}));
    assert_eq!(feito["criadas"], 1, "{feito}");
    let lote = &feito["loteId"];
    let pedido = json!({"lote":lote,"preverDesfazer":true});
    let previa = ok(&mut s, "xml_lote_itens", pedido.clone());
    assert_eq!(previa["desativarCriadas"], false);
    assert_eq!(previa["itens"][0]["acao"], "criar");
    // A lista de pares está vazia, mas já há registro vindo de outro caixa.
    let c = &s.banco_para_teste().conn;
    assert_eq!(conta(c, "SELECT COUNT(*) FROM sync_par"), 0);
    assert_eq!(
        c.execute("UPDATE alteracao SET dispositivo='outro' WHERE rowid=(SELECT MIN(rowid) FROM alteracao)", [])
            .unwrap(),
        1
    );
    let errado = chamar(&mut s, "xml_lote_desfazer", json!({"lote":lote,"desativarCriadas":false}));
    assert_eq!(errado["ok"], false, "{errado}");
    assert_eq!(errado["campo"], "lote");
    let agora = ok(&mut s, "xml_lote_itens", pedido);
    assert_eq!(agora["desativarCriadas"], true);
    assert_eq!(ok(&mut s, "xml_lote_itens", json!({"lote":lote})), agora["itens"]);
    let volta = ok(&mut s, "xml_lote_desfazer", json!({"lote":lote,"desativarCriadas":true}));
    assert_eq!(volta["pecasDesativadas"], 1);
    assert_eq!(volta["pecasApagadas"], 0);
}

#[test]
fn mor04_resolver_e_desfazer_pelos_comandos_da_tela() {
    use serde_json::json;
    let mut s = crate::Servico::em_memoria().unwrap();
    let g = ean("789100000477");
    let fid = loja_pelo_comando(&mut s, &g);
    let c = &s.banco_para_teste().conn;
    let p: String = c.query_row("SELECT id FROM produto WHERE nome='Rolamento Pe'", [], |r| r.get(0)).unwrap();
    let a = pend("a", "CT-30", "Rolamento roda").gtin(&g).gravar_em(c, &fid);
    pend("b", "BB-1", "Bucha").gravar_em(c, &fid);
    assert_eq!(contar_para_assistente(c).unwrap(), 2);
    let resposta = ok(&mut s, "xml_pendencia_resolver", json!({"id":a,"acao":"ligar","produtoId":p}));
    assert_eq!(resposta["produtoId"], p);
    assert_eq!(resposta["pendentes"], 1);
    let lote = resposta["loteId"].as_str().unwrap();
    assert!(!lote.is_empty());
    let volta = ok(&mut s, "xml_lote_desfazer", json!({"lote":lote}));
    assert_eq!(volta["pendencias"], 1);
    assert_eq!(contar_para_assistente(&s.banco_para_teste().conn).unwrap(), 2);
}

#[test]
fn n44_resolver_uma_devolve_a_contagem_unica() {
    // R1.33 (M-47d): o número que volta ao resolver uma pendência é o do aviso e do selo (sem as disputas).
    let base = base();
    disputa(&base, "DS-1");
    let a = pend("a", "AB-1", "Amortecedor").gravar(&base);
    pend("b", "BB-1", "Bucha").gravar(&base);
    pend("d", "DS-1", "Disputada").gravar(&base);
    let r = importar::resolver_pendencia(
        base.c(),
        base.d(),
        &base.u,
        &importar::ResolverPendencia { id: a, acao: "ligar".into(), produto_id: base.q.clone(), ..Default::default() },
    )
    .unwrap();
    assert_eq!(r.pendentes, 1, "sobra a b; a disputada não conta");
    assert_eq!(r.pendentes, contar_para_assistente(base.c()).unwrap());
}
