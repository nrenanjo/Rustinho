//! 016 T031 (D1, D2): a triagem das pendências de identificação do XML (`compras::triagem`).
//!
//! - N-01: cada destino e cada motivo da triagem, um caso por motivo;
//! - N-02: nos casos que o motor da importação também decide, a triagem concorda com ele (5 GTINs × 3 vínculos ×
//!   peça ativa ou não);
//! - N-03: a triagem só lê (nenhuma linha muda);
//! - N-04: as candidatas são as de agora, nunca o `candidatos_json` gravado;
//! - N-05: a certeza (a), GTIN válido de uma só peça ativa, sem vínculo ou com o vínculo para ela;
//! - N-05b: a impressão e a chave das certezas mudam quando o banco muda e ficam iguais quando não muda;
//! - N-06: a certeza (b) pelo vínculo com o GTIN desconhecido, e o GTIN de reserva pula o comercial inválido;
//! - N-06c: o GTIN válido desconhecido dá identidade ao código curto;
//! - N-07: os motivos da nota vetam a certeza;
//! - N-07b: o GTIN com o dígito errado nunca acha a peça, nem a que tem esse mesmo código;
//! - N-07c: o fornecedor com dois cadastros que ligam o código a peças diferentes (`fornecedor_ambiguo`);
//! - N-07d: a candidata única do código original desativada ou juntada (revisão 15, B4);
//! - N-08: o caso X/Y (outra pendência, de qualquer situação, com outra descrição);
//! - N-10: o vínculo que chegou depois (por sincronização, com o fornecedor sem o id gravado) fecha como certeza;
//! - N-10b: a contagem, os montes por motivo e por fornecedor, o filtro e o JSON (as chaves em camelCase).

use rusqlite::{params, Connection};

use crate::banco::Banco;
use crate::catalogo::codigos::{vincular_fornecedor, JaLigado};
use crate::compras::triagem::{self, Caminho, Contexto, Destino, Filtro};
use crate::nfe_xml::{GtinXml, ItemXml};
use crate::{pessoas, produtos, texto, usuarios};

const DOC: &str = "11222333000181";
const COD: &str = "FAG-32206X";
const DESC: &str = "Retentor do cubo traseiro modelo especial";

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
}

/// O EAN-13 válido que começa por estes 12 dígitos.
fn ean(base: &str) -> String {
    assert_eq!(base.len(), 12);
    let soma: u32 =
        base.chars().enumerate().map(|(i, ch)| ch.to_digit(10).unwrap() * if i % 2 == 0 { 1 } else { 3 }).sum();
    format!("{base}{}", (10 - soma % 10) % 10)
}

/// O mesmo EAN-13 com o dígito errado.
fn ean_invalido(base: &str) -> String {
    let certo = ean(base);
    let d = certo.chars().last().unwrap().to_digit(10).unwrap();
    format!("{base}{}", (d + 1) % 10)
}

fn peca(b: &Banco, u: &str, nome: &str, original: &str) -> String {
    let mut fp = produtos::ficha_nova(&b.conn).unwrap();
    fp.nome = nome.into();
    fp.custo = "10".into();
    fp.codigo_original = original.into();
    produtos::salvar(&b.conn, &b.dispositivo, u, &fp).unwrap()
}

/// Um caixa com as peças P e Q (nomes que nenhuma pendência repete) e o fornecedor do XML de exemplo.
fn base() -> Base {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap().id;
    usuarios::definir_gerente(&b.conn, &u, true).unwrap();
    let p = peca(&b, &u, "Rolamento Pe", "");
    let q = peca(&b, &u, "Correia Que", "");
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

fn desativar(c: &Connection, pid: &str) {
    c.execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [pid]).unwrap();
}

fn ligar(base: &Base, codigo: &str, pid: &str) {
    assert!(vincular_fornecedor(base.c(), &base.f, codigo, pid, 1000, JaLigado::Manter).unwrap());
}

/// A ligação (fornecedor, código) em disputa: ligada à P aqui e à Q no outro caixa (o conflito aberto).
fn disputar(base: &Base, codigo: &str) {
    ligar(base, codigo, &base.p);
    base.c()
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)
             VALUES ('produto_fornecedor', json_array(?1, ?2), '', '', 'x', '', json_object('produto_id', ?3, 'fator', 1000))",
            params![base.f, texto::compactar(codigo), base.q],
        )
        .unwrap();
}

/// Uma pendência gravada.
#[derive(Clone)]
struct Pend {
    id: &'static str,
    doc: String,
    fid: Option<String>,
    codigo: String,
    desc: String,
    gtin: String,
    motivo: String,
    situacao: &'static str,
    lote: Option<String>,
    chave: String,
    candidatos_json: String,
}

impl Pend {
    fn nova(base: &Base, id: &'static str) -> Pend {
        Pend {
            id,
            doc: DOC.into(),
            fid: Some(base.f.clone()),
            codigo: COD.into(),
            desc: DESC.into(),
            gtin: String::new(),
            motivo: "sem_vinculo".into(),
            situacao: "pendente",
            lote: None,
            chave: "35260000000000000000550010000000011000000011".into(),
            candidatos_json: "[]".into(),
        }
    }
    fn codigo(mut self, c: &str) -> Pend {
        self.codigo = c.into();
        self
    }
    fn desc(mut self, d: &str) -> Pend {
        self.desc = d.into();
        self
    }
    fn gtin(mut self, g: &str) -> Pend {
        self.gtin = g.into();
        self
    }
    fn motivo(mut self, m: &str) -> Pend {
        self.motivo = m.into();
        self
    }
    fn gravar(&self, c: &Connection) {
        let gtins: Vec<GtinXml> = if self.gtin.is_empty() {
            Vec::new()
        } else {
            vec![GtinXml { codigo: self.gtin.clone(), tipo: "comercial".into(), origem: "cEAN".into() }]
        };
        c.execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo, candidatos_json,
                situacao, lote_id, chave_nfe, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, '2026-12-01T10:00:00Z')",
            params![
                self.id,
                self.doc,
                self.fid,
                self.codigo,
                texto::compactar(&self.codigo),
                self.gtin,
                serde_json::to_string(&gtins).unwrap(),
                self.desc,
                texto::compactar(&self.desc),
                self.motivo,
                self.candidatos_json,
                self.situacao,
                self.lote,
                self.chave,
            ],
        )
        .unwrap();
    }
}

fn destino(c: &Connection, id: &str) -> Destino {
    let ctx = Contexto::ler(c).unwrap();
    let p = triagem::ler_pendencia(c, id).unwrap().unwrap();
    triagem::classificar_pendencia(c, &ctx, &p).unwrap()
}

fn escolha(motivo: &str, candidatos: &[&String]) -> Destino {
    Destino::Escolha { motivo: motivo.into(), candidatos: candidatos.iter().map(|s| s.to_string()).collect() }
}

fn certeza(pid: &str, caminho: Caminho) -> Destino {
    Destino::Certeza { produto_id: pid.into(), caminho }
}

/// N-01: um caso por destino e por motivo.
#[test]
fn n01_cada_destino_e_cada_motivo() {
    let g1 = ean("789100000001");

    // Disputa → gerente (o fornecedor achado pelo documento, sem o id gravado).
    let b = base();
    disputar(&b, COD);
    let mut pd = Pend::nova(&b, "d");
    pd.fid = None;
    pd.gravar(b.c());
    match destino(b.c(), "d") {
        Destino::Gerente { mut candidatos } => {
            candidatos.sort();
            let mut esperado = vec![b.p.clone(), b.q.clone()];
            esperado.sort();
            assert_eq!(candidatos, esperado);
        }
        outro => panic!("a disputa foi para {outro:?}"),
    }

    // GTIN de duas peças → gtin_ambiguo.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    dar_gtin(b.c(), &b.q, &g1);
    Pend::nova(&b, "a").gtin(&g1).gravar(b.c());
    let mut pq = vec![&b.p, &b.q];
    pq.sort();
    assert_eq!(destino(b.c(), "a"), escolha("gtin_ambiguo", &pq));

    // GTIN de P e vínculo de Q → conflito.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    ligar(&b, COD, &b.q);
    Pend::nova(&b, "x").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "x"), escolha("conflito_gtin_fornecedor", &[&b.p, &b.q]));

    // A peça achada desativada.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    desativar(b.c(), &b.p);
    Pend::nova(&b, "z").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "z"), escolha("peca_desativada", &[&b.p]));

    // A peça achada foi juntada em outra: a candidata é a raiz.
    let b = base();
    dar_gtin(b.c(), &b.q, &g1);
    produtos::juntar_cadastro(b.c(), &b.b.dispositivo, &b.u, &b.q, &b.p).unwrap();
    Pend::nova(&b, "j").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "j"), escolha("peca_desativada", &[&b.p]));

    // Certeza pelo GTIN e certeza pelo código do fornecedor.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    Pend::nova(&b, "g").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "g"), certeza(&b.p, Caminho::Gtin));
    let b = base();
    ligar(&b, COD, &b.q);
    Pend::nova(&b, "v").gravar(b.c());
    assert_eq!(destino(b.c(), "v"), certeza(&b.q, Caminho::CodigoFornecedor));
    // O GTIN e o vínculo concordam: certeza pelo GTIN.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    ligar(&b, COD, &b.p);
    Pend::nova(&b, "gv").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "gv"), certeza(&b.p, Caminho::Gtin));

    // O código do fornecedor é o código original de uma peça → Escolha (nunca certeza); de duas → ambíguo.
    let b = base();
    let r = peca(&b.b, &b.u, "Pastilha Erre", "ORIG-777");
    Pend::nova(&b, "o").codigo("orig 777").gravar(b.c());
    assert_eq!(destino(b.c(), "o"), escolha(triagem::MOTIVO_CODIGO_ORIGINAL, &[&r]));
    let s = peca(&b.b, &b.u, "Pastilha Esse", "ORIG777");
    let mut rs = vec![&r, &s];
    rs.sort();
    assert_eq!(destino(b.c(), "o"), escolha("codigo_ambiguo", &rs));

    // Só símbolos, sem GTIN válido.
    let b = base();
    Pend::nova(&b, "s").codigo("---").gravar(b.c());
    assert_eq!(destino(b.c(), "s"), escolha("codigo_so_de_simbolos", &[]));
    let b = base();
    Pend::nova(&b, "s2").codigo("---").gtin(&ean_invalido("789100000001")).gravar(b.c());
    assert_eq!(destino(b.c(), "s2"), escolha("codigo_so_de_simbolos", &[]));

    // Código curto sem GTIN.
    let b = base();
    Pend::nova(&b, "f").codigo("A1").gravar(b.c());
    assert_eq!(destino(b.c(), "f"), escolha("codigo_fraco_sem_gtin", &[]));

    // A mesma descrição de uma peça cadastrada.
    let b = base();
    Pend::nova(&b, "m").desc("rolamento  PE").gravar(b.c());
    assert_eq!(destino(b.c(), "m"), escolha("possivel_duplicata_descricao", &[&b.p]));

    // Nada achado e nada a conferir: nova.
    let b = base();
    Pend::nova(&b, "n").gravar(b.c());
    assert_eq!(destino(b.c(), "n"), Destino::Nova);

    // R1: a certeza já foi feita por um lote que quem usa desfez.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    for (id, tipo, estado) in [("L1", "certezas", "desfeito"), ("L2", "certezas", "feito"), ("L3", "novas", "desfeito")]
    {
        b.c()
            .execute(
                "INSERT INTO xml_lote (id, tipo, quando, estado) VALUES (?1, ?2, '2026-12-02', ?3)",
                params![id, tipo, estado],
            )
            .unwrap();
    }
    let mut pl = Pend::nova(&b, "l1").gtin(&g1);
    pl.lote = Some("L1".into());
    pl.gravar(b.c());
    assert_eq!(destino(b.c(), "l1"), escolha(triagem::MOTIVO_CERTEZA_DESFEITA, &[&b.p]));
    for (id, lote) in [("l2", "L2"), ("l3", "L3")] {
        let mut pl = Pend::nova(&b, id).gtin(&g1);
        pl.lote = Some(lote.into());
        pl.gravar(b.c());
    }
    // As três pendências têm o mesmo código e a mesma descrição: o X/Y não veta.
    assert_eq!(destino(b.c(), "l2"), certeza(&b.p, Caminho::Gtin));
    assert_eq!(destino(b.c(), "l3"), certeza(&b.p, Caminho::Gtin));
}

/// Mapeia a decisão do motor da importação para o destino da triagem.
fn do_motor(decisao: (String, Option<String>)) -> Destino {
    match (decisao.0.as_str(), decisao.1) {
        ("gtin", Some(p)) => certeza(&p, Caminho::Gtin),
        ("codigo_fornecedor", Some(p)) => certeza(&p, Caminho::CodigoFornecedor),
        ("nova", None) => Destino::Nova,
        (d, primeira) if d.starts_with("pendencia:") => Destino::Escolha {
            motivo: d.trim_start_matches("pendencia:").to_string(),
            candidatos: primeira.into_iter().collect(),
        },
        outro => panic!("decisão sem par na triagem: {outro:?}"),
    }
}

/// Só o motivo e a 1ª candidata (o motor devolve só a primeira).
fn resumo(d: &Destino) -> Destino {
    match d {
        Destino::Escolha { motivo, candidatos } => {
            Destino::Escolha { motivo: motivo.clone(), candidatos: candidatos.first().cloned().into_iter().collect() }
        }
        outro => outro.clone(),
    }
}

/// N-02: onde o motor da importação também decide, a triagem chega ao mesmo destino.
#[test]
fn n02_concorda_com_o_motor_da_importacao() {
    let g1 = ean("789100000002");
    let invalido = ean_invalido("789100000002");
    let mut casos = 0;
    for gtin_caso in ["nenhum", "P", "Q", "ambiguo", "invalido"] {
        for vinc in ["nenhum", "P", "Q"] {
            for p_ativa in [true, false] {
                let b = base();
                let gtin_item = match gtin_caso {
                    "nenhum" => String::new(),
                    "invalido" => invalido.clone(),
                    _ => g1.clone(),
                };
                match gtin_caso {
                    "P" => dar_gtin(b.c(), &b.p, &g1),
                    "Q" => dar_gtin(b.c(), &b.q, &g1),
                    "ambiguo" => {
                        dar_gtin(b.c(), &b.p, &g1);
                        dar_gtin(b.c(), &b.q, &g1);
                    }
                    _ => {}
                }
                match vinc {
                    "P" => ligar(&b, COD, &b.p),
                    "Q" => ligar(&b, COD, &b.q),
                    _ => {}
                }
                if !p_ativa {
                    desativar(b.c(), &b.p);
                }
                let gtins = if gtin_item.is_empty() {
                    Vec::new()
                } else {
                    vec![GtinXml { codigo: gtin_item.clone(), tipo: "comercial".into(), origem: "cEAN".into() }]
                };
                let it = ItemXml {
                    codigo: COD.into(),
                    gtin: gtin_item.clone(),
                    gtin_comercial: gtin_item.clone(),
                    gtins,
                    descricao: DESC.into(),
                    unidade: "UN".into(),
                    quantidade: 1000,
                    ..Default::default()
                };
                let em = pessoas::Emitente {
                    documento: DOC.into(),
                    nome: "Distribuidora Exemplo".into(),
                    ..Default::default()
                };
                let antes = b.c().total_changes();
                let motor = crate::importar::decisao_de_um_item(b.c(), em, it).unwrap();
                assert_eq!(antes, b.c().total_changes(), "o motor gravou");
                Pend::nova(&b, "k").gtin(&gtin_item).gravar(b.c());
                let tri = destino(b.c(), "k");
                assert_eq!(
                    resumo(&tri),
                    do_motor(motor.clone()),
                    "GTIN {gtin_caso}, vínculo {vinc}, P ativa {p_ativa}: motor {motor:?}, triagem {tri:?}"
                );
                casos += 1;
            }
        }
    }
    assert_eq!(casos, 30);
}

fn contagens(c: &Connection) -> Vec<i64> {
    [
        "produto",
        "produto_gtin",
        "produto_fornecedor",
        "xml_pendencia_identificacao",
        "xml_lote",
        "sync_conflito",
        "pessoa",
    ]
    .iter()
    .map(|t| c.query_row(&format!("SELECT count(*) FROM {t}"), [], |l| l.get(0)).unwrap())
    .collect()
}

/// N-03: a triagem só lê.
#[test]
fn n03_a_triagem_so_le() {
    let g1 = ean("789100000003");
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    disputar(&b, "OUTRO-1");
    Pend::nova(&b, "1").gtin(&g1).gravar(b.c());
    Pend::nova(&b, "2").codigo("OUTRO-1").gravar(b.c());
    Pend::nova(&b, "3").codigo("ZZZ-9").desc("Peça sem par nenhum").gravar(b.c());
    Pend::nova(&b, "4").codigo("---").gravar(b.c());
    let (antes, linhas) = (b.c().total_changes(), contagens(b.c()));
    let t = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    assert_eq!(t.itens.len(), 4);
    assert_eq!(antes, b.c().total_changes());
    assert_eq!(linhas, contagens(b.c()));
}

/// N-04: as candidatas são sempre as de agora; o estado gravado na pendência não conta.
#[test]
fn n04_as_candidatas_sao_as_de_agora() {
    let g1 = ean("789100000004");
    // A pendência gravada com uma candidata que não existe mais: nada achado agora → nova.
    let b = base();
    let mut pf = Pend::nova(&b, "c");
    pf.candidatos_json = format!("[\"{}\",\"fantasma\"]", b.p);
    pf.motivo = "sem_vinculo".into();
    pf.gravar(b.c());
    assert_eq!(destino(b.c(), "c"), Destino::Nova);
    // Depois de gravada, o código passa a ser ligado à Q: certeza pela Q.
    ligar(&b, COD, &b.q);
    assert_eq!(destino(b.c(), "c"), certeza(&b.q, Caminho::CodigoFornecedor));
    // A Q é desativada: escolha.
    desativar(b.c(), &b.q);
    assert_eq!(destino(b.c(), "c"), escolha("peca_desativada", &[&b.q]));

    // A ligação entra em disputa depois de gravada: gerente.
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    Pend::nova(&b, "e").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "e"), certeza(&b.p, Caminho::Gtin));
    disputar(&b, COD);
    assert!(matches!(destino(b.c(), "e"), Destino::Gerente { .. }));
}

/// N-05: a certeza (a): o GTIN válido de uma só peça ativa, sem vínculo ou com o vínculo para ela; com o vínculo
/// para outra, ou a peça desativada, não é certeza.
#[test]
fn n05_certeza_pelo_gtin() {
    let g1 = ean("789100000015");
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    Pend::nova(&b, "1").gtin(&g1).gravar(b.c());
    assert_eq!(destino(b.c(), "1"), certeza(&b.p, Caminho::Gtin));
    ligar(&b, COD, &b.p);
    assert_eq!(destino(b.c(), "1"), certeza(&b.p, Caminho::Gtin));
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    ligar(&b, COD, &b.q);
    Pend::nova(&b, "2").gtin(&g1).gravar(b.c());
    assert!(!matches!(destino(b.c(), "2"), Destino::Certeza { .. }));
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    desativar(b.c(), &b.p);
    Pend::nova(&b, "3").gtin(&g1).gravar(b.c());
    assert!(!matches!(destino(b.c(), "3"), Destino::Certeza { .. }));
}

/// N-05b: a impressão e a chave das certezas acompanham o banco.
#[test]
fn n05b_impressao_e_chave_mudam_com_o_banco() {
    let g1 = ean("789100000005");
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    Pend::nova(&b, "1").gtin(&g1).gravar(b.c());
    Pend::nova(&b, "2").codigo("ZZZ-9").desc("Peça sem par nenhum").gravar(b.c());
    let t1 = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    let t2 = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    assert_eq!(t1.impressao, t2.impressao);
    assert_eq!(t1.chave_certezas, t2.chave_certezas);
    assert_eq!(t1.certezas().count(), 1);

    // A peça da certeza muda (outro instante de atualização): a impressão e a chave mudam, o destino não.
    b.c().execute("UPDATE produto SET atualizado_em = '2099-01-01T00:00:00Z' WHERE id = ?1", [&b.p]).unwrap();
    let t3 = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    assert_eq!(t3.itens[0].destino, t1.itens[0].destino);
    assert_ne!(t3.itens[0].impressao, t1.itens[0].impressao);
    assert_eq!(t3.itens[1].impressao, t1.itens[1].impressao);
    assert_ne!(t3.impressao, t1.impressao);
    assert_ne!(t3.chave_certezas, t1.chave_certezas);

    // Outra peça ganha o mesmo GTIN: a certeza some.
    dar_gtin(b.c(), &b.q, &g1);
    let t4 = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    assert_eq!(t4.certezas().count(), 0);
    assert_ne!(t4.impressao, t3.impressao);

    // Um vínculo do código da pendência 2 aparece: a impressão dela muda.
    ligar(&b, "ZZZ-9", &b.q);
    let t5 = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    assert_ne!(t5.itens[1].impressao, t4.itens[1].impressao);
}

/// N-06c: o GTIN válido que nenhuma peça tem dá identidade ao código curto ou vazio.
#[test]
fn n06c_gtin_valido_desconhecido() {
    let g1 = ean("789100000006");
    let b = base();
    Pend::nova(&b, "1").codigo("A1").gtin(&g1).gravar(b.c());
    Pend::nova(&b, "2").codigo("---").gtin(&g1).desc("Outra descrição qualquer").gravar(b.c());
    assert_eq!(destino(b.c(), "1"), Destino::Nova);
    assert_eq!(destino(b.c(), "2"), Destino::Nova);
    // O GTIN inválido não dá.
    Pend::nova(&b, "3").codigo("A1").gtin(&ean_invalido("789100000006")).desc("Terceira descrição").gravar(b.c());
    assert_eq!(destino(b.c(), "3"), escolha("codigo_fraco_sem_gtin", &[]));
}

/// N-06: a certeza (b): (a) o GTIN que não acha nenhuma peça (`BuscaId::Nenhum`) não impede a certeza pelo vínculo
/// do fornecedor (mata o M-09e); (b) o GTIN de reserva pula o comercial inválido e usa o tributável válido.
#[test]
fn n06_certeza_pelo_vinculo_e_gtin_de_reserva() {
    let b = base();
    // (a) GTIN válido que nenhuma peça tem, e o código ligado à P: a certeza vem pelo vínculo.
    ligar(&b, COD, &b.p);
    Pend::nova(&b, "1").gtin(&ean("789100000011")).gravar(b.c());
    assert_eq!(destino(b.c(), "1"), certeza(&b.p, Caminho::CodigoFornecedor));

    // (b) Sem a lista de GTINs, o comercial inválido e o tributável da Q: a certeza vem pelo tributável.
    let t = ean("789100000012");
    dar_gtin(b.c(), &b.q, &t);
    Pend::nova(&b, "2").codigo("XYZ-77").desc("Junta da tampa de válvulas").gravar(b.c());
    b.c()
        .execute(
            "UPDATE xml_pendencia_identificacao SET gtins_json = '[]', gtin_comercial = ?1, gtin_tributavel = ?2
              WHERE id = '2'",
            params![ean_invalido("789100000013"), t],
        )
        .unwrap();
    assert_eq!(destino(b.c(), "2"), certeza(&b.q, Caminho::Gtin));
}

/// N-07: os motivos que dependem da nota vetam a certeza (a peça achada vira a candidata).
#[test]
fn n07_motivos_da_nota_vetam_a_certeza() {
    let g1 = ean("789100000007");
    for motivo in [
        "codigo_so_de_simbolos",
        "codigo_fraco_sem_gtin",
        "codigo_repetido",
        "gtin_ambiguo",
        "codigo_de_outra_peca",
        "peca_pelo_gtin",
    ] {
        let b = base();
        dar_gtin(b.c(), &b.p, &g1);
        Pend::nova(&b, "1").gtin(&g1).motivo(motivo).gravar(b.c());
        assert_eq!(destino(b.c(), "1"), escolha(motivo, &[&b.p]), "{motivo}");
        // Sem peça achada, o motivo fica, sem candidata.
        let b = base();
        Pend::nova(&b, "1").motivo(motivo).gravar(b.c());
        assert_eq!(destino(b.c(), "1"), escolha(motivo, &[]), "{motivo} sem peça");
    }
    // Os motivos que a triagem recalcula não vetam.
    for motivo in ["sem_vinculo", "fornecedor_ambiguo", "peca_desativada", "possivel_duplicata_descricao"] {
        let b = base();
        dar_gtin(b.c(), &b.p, &g1);
        Pend::nova(&b, "1").gtin(&g1).motivo(motivo).gravar(b.c());
        assert_eq!(destino(b.c(), "1"), certeza(&b.p, Caminho::Gtin), "{motivo}");
    }
}

/// N-08: o caso X/Y. A X (já resolvida ou não) tem o mesmo código ou GTIN e outra descrição: a Y não é certeza.
#[test]
fn n08_caso_x_y() {
    let g1 = ean("789100000008");
    for situacao in ["pendente", "resolvida", "descartada"] {
        // Pelo código do fornecedor.
        let b = base();
        ligar(&b, COD, &b.p);
        let mut x = Pend::nova(&b, "x").desc("Retentor X");
        x.situacao = situacao;
        x.gravar(b.c());
        Pend::nova(&b, "y").desc("Retentor Y").gravar(b.c());
        assert_eq!(destino(b.c(), "y"), escolha("codigo_repetido", &[&b.p]), "{situacao}");

        // Pelo GTIN, mesmo de outro fornecedor.
        let b = base();
        dar_gtin(b.c(), &b.p, &g1);
        let mut x = Pend::nova(&b, "x").codigo("OUTRO-77").desc("Retentor X").gtin(&g1);
        x.doc = "99888777000166".into();
        x.fid = None;
        x.situacao = situacao;
        x.gravar(b.c());
        Pend::nova(&b, "y").desc("Retentor Y").gtin(&g1).gravar(b.c());
        assert_eq!(destino(b.c(), "y"), escolha("codigo_repetido", &[&b.p]), "{situacao} GTIN");
    }
    // A mesma descrição (escrita de outro jeito) não veta.
    let b = base();
    ligar(&b, COD, &b.p);
    Pend::nova(&b, "x").desc("RETENTOR  x").gravar(b.c());
    Pend::nova(&b, "y").desc("retentor X").gravar(b.c());
    assert_eq!(destino(b.c(), "y"), certeza(&b.p, Caminho::CodigoFornecedor));
    // Outro código do mesmo fornecedor não veta.
    let b = base();
    ligar(&b, COD, &b.p);
    Pend::nova(&b, "x").codigo("OUTRO-77").desc("Retentor X").gravar(b.c());
    Pend::nova(&b, "y").desc("Retentor Y").gravar(b.c());
    assert_eq!(destino(b.c(), "y"), certeza(&b.p, Caminho::CodigoFornecedor));
}

/// N-10: a contagem, os montes, o filtro e o JSON.
/// N-07b: o GTIN com o dígito errado (origem cEAN) não acha a peça, nem a que guarda esse mesmo código (a T087
/// aceita código que não é GTIN na peça). Mata o M-09.
#[test]
fn n07b_gtin_com_digito_errado_nunca_acha() {
    let inv = ean_invalido("789100000017");
    let b = base();
    dar_gtin(b.c(), &b.p, &inv);
    Pend::nova(&b, "1").codigo("XQ-5521").desc("Bomba de óleo do motor").gtin(&inv).gravar(b.c());
    let d = destino(b.c(), "1");
    assert!(!matches!(d, Destino::Certeza { .. }), "o GTIN com dígito errado deu certeza: {d:?}");
}

/// N-07c: o mesmo CNPJ em dois cadastros, cada um ligando o código a uma peça: `fornecedor_ambiguo` (revisão 15, B6).
#[test]
fn n07c_fornecedor_ambiguo() {
    let b = base();
    ligar(&b, COD, &b.p);
    b.c()
        .execute_batch(&format!(
            "CREATE TEMP TABLE outra AS SELECT * FROM pessoa WHERE id = '{}';
             UPDATE outra SET id = 'f2';
             INSERT INTO pessoa SELECT * FROM outra;",
            b.f
        ))
        .unwrap();
    assert!(vincular_fornecedor(b.c(), "f2", COD, &b.q, 1000, JaLigado::Manter).unwrap());
    Pend::nova(&b, "1").gravar(b.c());
    let mut pq = vec![&b.p, &b.q];
    pq.sort();
    assert_eq!(destino(b.c(), "1"), escolha("fornecedor_ambiguo", &pq));
}

/// N-07d: a candidata única do código original desativada vai para `peca_desativada`; a juntada leva à que ficou
/// (revisão 15, B4; como o `ligar_se_ativa` do `ligar_sozinho`). Nunca se oferece "É esta peça?" com ela.
#[test]
fn n07d_codigo_original_de_peca_desativada_ou_juntada() {
    let b = base();
    let r = peca(&b.b, &b.u, "Pastilha Erre", "ORIG-777");
    desativar(b.c(), &r);
    Pend::nova(&b, "1").codigo("orig 777").gravar(b.c());
    assert_eq!(destino(b.c(), "1"), escolha("peca_desativada", &[&r]));

    let b = base();
    let r = peca(&b.b, &b.u, "Pastilha Erre", "ORIG-777");
    produtos::juntar_cadastro(b.c(), &b.b.dispositivo, &b.u, &r, &b.p).unwrap();
    Pend::nova(&b, "2").codigo("orig 777").gravar(b.c());
    match destino(b.c(), "2") {
        Destino::Escolha { candidatos, .. } => assert_eq!(candidatos, vec![b.p.clone()]),
        outro => panic!("o código original da peça juntada foi para {outro:?}"),
    }
}

/// N-10 (D6): a pendência gravada sem o id do fornecedor (ele chegou depois) e sem vínculo é nova; quando o vínculo
/// chega (a troca de dados grava a linha do `produto_fornecedor`), a mesma pendência vira certeza pelo vínculo.
#[test]
fn n10_vinculo_que_chegou_depois_fecha_como_certeza() {
    let b = base();
    let mut p = Pend::nova(&b, "1");
    p.fid = None;
    p.gravar(b.c());
    assert_eq!(destino(b.c(), "1"), Destino::Nova);
    b.c()
        .execute(
            "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator, atualizado_em)
             VALUES (?1, ?2, ?3, ?4, 1000, '2026-12-02T10:00:00Z')",
            params![b.f, texto::compactar(COD), COD, b.q],
        )
        .unwrap();
    assert_eq!(destino(b.c(), "1"), certeza(&b.q, Caminho::CodigoFornecedor));
}

/// N-10b: a contagem, os montes, o filtro e o JSON.
#[test]
fn n10b_contagem_filtro_e_json() {
    let g1 = ean("789100000010");
    let b = base();
    dar_gtin(b.c(), &b.p, &g1);
    disputar(&b, "DISP-1");
    Pend::nova(&b, "1").gtin(&g1).gravar(b.c());
    Pend::nova(&b, "2").codigo("DISP-1").gravar(b.c());
    Pend::nova(&b, "3").codigo("ZZZ-9").desc("Peça sem par nenhum").gravar(b.c());
    Pend::nova(&b, "4").codigo("---").gravar(b.c());
    Pend::nova(&b, "5").codigo("A1").desc("Outra peça curta").gravar(b.c());
    let mut outra = Pend::nova(&b, "6").codigo("BBB-1").desc("Do outro fornecedor");
    outra.doc = "99888777000166".into();
    outra.fid = None;
    outra.chave = "outra-nota".into();
    outra.gravar(b.c());
    let mut resolvida = Pend::nova(&b, "7").codigo("RES-1").desc("Já resolvida");
    resolvida.situacao = "resolvida";
    resolvida.gravar(b.c());

    let t = triagem::triagem(b.c(), &Filtro::default()).unwrap();
    let ids: Vec<&str> = t.itens.iter().map(|i| i.pendencia_id.as_str()).collect();
    assert_eq!(ids, ["1", "2", "3", "4", "5", "6"]);
    assert_eq!(t.contagem, triagem::Contagem { certezas: 1, novas: 2, escolhas: 2, gerente: 1 });
    assert_eq!(t.por_motivo.get("codigo_so_de_simbolos"), Some(&1));
    assert_eq!(t.por_motivo.get("codigo_fraco_sem_gtin"), Some(&1));
    assert_eq!(t.por_motivo.values().sum::<i64>(), t.contagem.escolhas);
    assert_eq!(t.por_fornecedor[DOC], triagem::Contagem { certezas: 1, novas: 1, escolhas: 2, gerente: 1 });
    assert_eq!(t.por_fornecedor["99888777000166"], triagem::Contagem { novas: 1, ..Default::default() });

    let so_doc = Filtro { fornecedor_documento: Some("99888777000166".into()), chave_nfe: None };
    let t2 = triagem::triagem(b.c(), &so_doc).unwrap();
    assert_eq!(t2.itens.len(), 1);
    assert_eq!(t2.itens[0].pendencia_id, "6");
    let so_nota = Filtro { fornecedor_documento: None, chave_nfe: Some("outra-nota".into()) };
    assert_eq!(triagem::triagem(b.c(), &so_nota).unwrap().itens.len(), 1);
    let filtro: Filtro = serde_json::from_str(r#"{"fornecedorDocumento":"99888777000166"}"#).unwrap();
    assert_eq!(triagem::triagem(b.c(), &filtro).unwrap().itens.len(), 1);

    let json = serde_json::to_value(&t).unwrap();
    let i0 = &json["itens"][0];
    assert_eq!(i0["pendenciaId"], "1");
    assert_eq!(i0["destino"], "certeza");
    assert_eq!(i0["caminho"], "gtin");
    // Revisão 15, B5: os campos do destino também em camelCase, como os da pendência.
    assert_eq!(i0["produtoId"], serde_json::json!(b.p));
    assert!(i0.get("produto_id").is_none());
    assert_eq!(json["itens"][1]["destino"], "gerente");
    assert_eq!(json["itens"][2]["destino"], "nova");
    assert_eq!(json["itens"][3]["destino"], "escolha");
    assert_eq!(json["itens"][3]["motivo"], "codigo_so_de_simbolos");
    assert!(json["chaveCertezas"].as_str().is_some_and(|s| s.len() == 64));
}
