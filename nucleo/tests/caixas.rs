//! Dois (ou três) caixas trocando dados sem rede de verdade: as alterações
//! de um são aplicadas no outro como a sincronização faz (Frente D do
//! briefing de correção da 0.9.11). Tudo com dados de mentira e sem esperar
//! tempo: o resultado é sempre o mesmo.

#[path = "apoio/resumo.rs"]
mod apoio_resumo;

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{caixa, config, estoque, produtos, sync, usuarios, vendas};

/// Leva para `para` tudo o que `de` tem e ele ainda não (em lotes, como pela rede).
fn levar(de: &Banco, para: &mut Banco) -> usize {
    let mut desde = 0;
    let mut total = 0;
    loop {
        let (lista, mais) = sync::alteracoes_desde(&de.conn, desde, 50).unwrap();
        if let Some(u) = lista.last() {
            desde = u.seq;
        }
        total += sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            break;
        }
    }
    sync::verificar_depois(&para.conn).unwrap();
    total
}

/// Os dois trocam até não ter mais nada novo.
fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..5 {
        let n = levar(a, b) + levar(b, a);
        if n == 0 {
            return;
        }
    }
    panic!("os caixas não pararam de trocar");
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

fn loja() -> (Banco, Banco, String) {
    loja_com(Banco::em_memoria().unwrap())
}

/// A loja de `loja()` com o caixa A dado (por exemplo, num arquivo).
fn loja_com(a: Banco) -> (Banco, Banco, String) {
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    usuarios::definir_gerente(&a.conn, &u.id, true).unwrap();
    config::gravar(&a.conn, "loja_nome", "Loja de Teste").unwrap();
    let mut b = Banco::em_memoria().unwrap();
    let mut a = a;
    trocar(&mut a, &mut b);
    (a, b, u.id)
}

fn peca(b: &Banco, u: &str, nome: &str, estoque: &str) -> String {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = nome.into();
    f.custo = "40".into();
    f.estoque_inicial = estoque.into();
    produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
}

fn renomear(b: &Banco, u: &str, id: &str, nome: &str) {
    let mut f = produtos::ficha(&b.conn, id).unwrap();
    f.nome = nome.into();
    produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap();
}

/// D.2 e C-02: o mesmo cadastro mexido nos dois caixas sem rede.
/// Início: peça igual nos dois. Evento: cada um troca o nome; depois trocam.
/// Esperado: os dois ficam com o mesmo nome (o mais novo), os dois anotam o
/// conflito, o nome que perdeu fica guardado; o gerente escolhe "usar a
/// que perdeu" e os dois caixas ficam com ela, e o conflito do outro caixa
/// se resolve sozinho.
#[test]
fn mesmo_cadastro_em_dois_caixas() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Pastilha", "5");
    trocar(&mut a, &mut b);
    renomear(&a, &u, &p, "Pastilha dianteira");
    std::thread::sleep(std::time::Duration::from_millis(3));
    renomear(&b, &u, &p, "Pastilha traseira");
    trocar(&mut a, &mut b);
    let nome_a = produtos::ficha(&a.conn, &p).unwrap().nome;
    let nome_b = produtos::ficha(&b.conn, &p).unwrap().nome;
    assert_eq!(nome_a, nome_b, "os dois caixas ficam iguais");
    assert_eq!(nome_a, "Pastilha traseira", "vale a mais nova");
    // Os dois caixas anotaram o mesmo conflito.
    let ka = sync::conflitos(&a.conn).unwrap();
    let kb = sync::conflitos(&b.conn).unwrap();
    assert_eq!((ka.len(), kb.len()), (1, 1), "{ka:?} {kb:?}");
    assert!(ka[0].pode_usar);
    let campo = ka[0].campos.iter().find(|c| c["campo"] == "nome").expect("o nome aparece");
    assert_eq!(
        (campo["ficou"].as_str(), campo["perdeu"].as_str()),
        (Some("Pastilha traseira"), Some("Pastilha dianteira"))
    );
    // Trocar de novo não anota outra vez.
    trocar(&mut a, &mut b);
    assert_eq!(sync::conflitos_abertos(&a.conn).unwrap(), 1);
    // O gerente (no caixa A) volta a que perdeu.
    sync::resolver_conflito(&a.conn, ka[0].id, true, &u).unwrap();
    assert_eq!(produtos::ficha(&a.conn, &p).unwrap().nome, "Pastilha dianteira");
    assert!(sync::resolver_conflito(&a.conn, ka[0].id, false, &u).is_err(), "já resolvido");
    trocar(&mut a, &mut b);
    assert_eq!(produtos::ficha(&b.conn, &p).unwrap().nome, "Pastilha dianteira");
    assert_eq!(sync::conflitos_abertos(&a.conn).unwrap(), 0);
    assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), 0, "resolvido no outro caixa");
    // O estoque não mudou com tudo isso.
    assert_eq!(estoque::saldo(&a.conn, &p).unwrap(), 5000);
    assert_eq!(estoque::saldo(&b.conn, &p).unwrap(), 5000);
}

/// Mexer depois de ver a do outro não é conflito.
#[test]
fn em_sequencia_nao_e_conflito() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Filtro", "1");
    trocar(&mut a, &mut b);
    renomear(&a, &u, &p, "Filtro de óleo");
    trocar(&mut a, &mut b);
    renomear(&b, &u, &p, "Filtro de óleo PH");
    trocar(&mut a, &mut b);
    assert_eq!(produtos::ficha(&a.conn, &p).unwrap().nome, "Filtro de óleo PH");
    assert_eq!(sync::conflitos_abertos(&a.conn).unwrap(), 0);
    assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), 0);
}

/// D.3 e D.5: lote repetido, fora de ordem e cortado no meio (queda da
/// rede antes de confirmar). Nada é aplicado duas vezes.
#[test]
fn lote_repetido_fora_de_ordem_e_cortado() {
    let (mut a, mut b, u) = loja();
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let p = peca(&a, &u, "Óleo", "10");
    let e = vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { produto_id: p.clone(), quantidade: "2".into(), ..Default::default() }],
        tabela: 1,
        pagamentos: vec![vendas::PagamentoEntrada {
            forma: "dinheiro".into(),
            valor: "200".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    vendas::concluir(&a.conn, &a.dispositivo, &u, &e).unwrap();
    let (lista, _) = sync::alteracoes_desde(&a.conn, 0, 10_000).unwrap();
    // Cortado: só a primeira metade, ao contrário (filhos antes dos pais).
    let metade: Vec<_> = lista[..lista.len() / 2].iter().rev().cloned().collect();
    sync::aplicar(&mut b.conn, &metade).unwrap();
    // Depois tudo, duas vezes, de trás para frente.
    let invertida: Vec<_> = lista.iter().rev().cloned().collect();
    sync::aplicar(&mut b.conn, &invertida).unwrap();
    assert_eq!(sync::aplicar(&mut b.conn, &invertida).unwrap(), 0, "repetido não conta");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"), 1);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM venda_item"), 1);
    assert_eq!(estoque::saldo(&b.conn, &p).unwrap(), 8000);
    assert_eq!(sync::pendencias(&b.conn).unwrap(), 0, "no fim, nada aponta para o que não existe");
    trocar(&mut a, &mut b);
    assert_eq!(estoque::saldo(&a.conn, &p).unwrap(), 8000);
}

/// D.4: item que aponta para uma peça que ainda não chegou fica como
/// pendência (sem travar a troca) e some quando a peça chega.
#[test]
fn referencia_que_ainda_nao_chegou() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Correia", "3");
    let (lista, _) = sync::alteracoes_desde(&a.conn, 0, 10_000).unwrap();
    let sem_a_peca: Vec<_> = lista.iter().filter(|x| x.tabela != "produto").cloned().collect();
    sync::aplicar(&mut b.conn, &sem_a_peca).unwrap();
    assert!(sync::pendencias(&b.conn).unwrap() > 0);
    trocar(&mut a, &mut b);
    assert_eq!(sync::pendencias(&b.conn).unwrap(), 0);
    assert_eq!(estoque::saldo(&b.conn, &p).unwrap(), 3000);
}

/// F-06 e D.1: caixa sem rede por muito tempo; o outro mexe muito, apaga e
/// compacta o histórico. Ao voltar, o atrasado fica igual, sem ressuscitar
/// o que foi apagado.
#[test]
fn caixa_atrasado_depois_de_compactar() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Vela", "4");
    let fica = peca(&a, &u, "Cabo", "1");
    trocar(&mut a, &mut b);
    for i in 0..40 {
        renomear(&a, &u, &p, &format!("Vela {i}"));
    }
    // Apaga um registro (a aplicação da peça: tabela com "apagar").
    let mut f = produtos::ficha(&a.conn, &fica).unwrap();
    f.aplicacoes =
        vec![produtos::AplicacaoFicha { montadora: "Fiat".into(), modelo: "Uno".into(), ..Default::default() }];
    produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let mut f = produtos::ficha(&a.conn, &fica).unwrap();
    f.aplicacoes.clear();
    produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    assert!(sync::compactar(&a.conn).unwrap() >= 39);
    // Um terceiro caixa, novo, recebe só o histórico compactado.
    let mut c = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    trocar(&mut a, &mut c);
    for x in [&a, &b, &c] {
        assert_eq!(produtos::ficha(&x.conn, &p).unwrap().nome, "Vela 39");
        assert!(produtos::ficha(&x.conn, &fica).unwrap().aplicacoes.is_empty(), "o apagado não volta");
        assert_eq!(estoque::saldo(&x.conn, &p).unwrap(), 4000);
    }
    assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), 0);
}

/// F-12: o mesmo orçamento vendido em dois caixas sem rede. Os dois caixas
/// mostram o conflito para o gerente (as duas vendas existem de verdade).
#[test]
fn mesmo_orcamento_em_dois_caixas() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Amortecedor", "5");
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let mut e = vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { produto_id: p.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        ..Default::default()
    };
    let orc = vendas::salvar_orcamento(&a.conn, &a.dispositivo, &u, "Caixa 1", &e).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    e.orcamento_id = orc.clone();
    e.pagamentos = vec![vendas::PagamentoEntrada { forma: "pix".into(), valor: "80".into(), ..Default::default() }];
    vendas::concluir(&a.conn, &a.dispositivo, &u, &e).unwrap();
    vendas::concluir(&b.conn, &b.dispositivo, &u, &e).unwrap();
    // No mesmo caixa, a segunda vez é recusada.
    assert!(vendas::concluir(&a.conn, &a.dispositivo, &u, &e).is_err());
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let k = sync::conflitos(&x.conn).unwrap();
        assert!(k.iter().any(|c| c.tipo == "orcamento" && c.texto.contains("mais de uma venda")), "{k:?}");
        assert!(!k.iter().find(|c| c.tipo == "orcamento").unwrap().pode_usar);
    }
    assert_eq!(estoque::saldo(&a.conn, &p).unwrap(), estoque::saldo(&b.conn, &p).unwrap());
}

/// C-06 (010, T018; desenho A §9.5, teste 1): cada caixa tira um gerente sem ver
/// o outro. Antes, a troca punha o mais antigo de volta como gerente; o C-06 saiu
/// (doc 23 §4.3): depois de trocar, ninguém vira gerente e nada é anotado (o aviso
/// "A loja está sem gerente" é da loja da Beta).
#[test]
fn o_c06_nao_promove_mais() {
    let (mut a, mut b, ana) = loja();
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "oficina-verde-77", true).unwrap();
    usuarios::definir_gerente(&a.conn, &bia.id, true).unwrap();
    trocar(&mut a, &mut b);
    usuarios::definir_gerente(&a.conn, &ana, false).unwrap();
    usuarios::definir_gerente(&b.conn, &bia.id, false).unwrap();
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        assert_eq!(contar(x, "SELECT COUNT(*) FROM usuario WHERE ativo = 1 AND gerente = 1"), 0);
        assert!(!usuarios::buscar(&x.conn, &ana).unwrap().gerente, "o mais antigo não volta a ser gerente");
        let anotado = sync::conflitos(&x.conn).unwrap().iter().any(|c| c.tipo == "gerente");
        assert!(!anotado, "nada anotado");
    }
}

/// F-16: três caixas criam um usuário com o mesmo nome (com e sem acento).
/// Depois de trocar, os nomes ficam diferentes e iguais em todos os caixas.
#[test]
fn tres_usuarios_com_o_mesmo_nome() {
    let (mut a, mut b, _) = loja();
    let mut c = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut c);
    usuarios::criar(&a.conn, &a.dispositivo, "José", "1111", true).unwrap();
    usuarios::criar(&b.conn, &b.dispositivo, "Jose", "2222", true).unwrap();
    usuarios::criar(&c.conn, &c.dispositivo, "JOSÉ", "3333", true).unwrap();
    for _ in 0..2 {
        trocar(&mut a, &mut b);
        trocar(&mut b, &mut c);
        trocar(&mut a, &mut c);
        for x in [&a, &b, &c] {
            usuarios::resolver_nomes_repetidos(&x.conn, &usuarios::NomesDasContas::default()).unwrap();
        }
    }
    let nomes = |x: &Banco| -> Vec<String> {
        let mut v: Vec<String> = usuarios::listar(&x.conn, false).unwrap().into_iter().map(|u| u.nome).collect();
        v.sort();
        v
    };
    let n = nomes(&a);
    assert_eq!(n.len(), 4);
    let mut unicos: Vec<String> = n
        .iter()
        .map(|x| x.to_lowercase().replace('é', "e"))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    unicos.dedup();
    assert_eq!(unicos.len(), 4, "{n:?}");
    assert_eq!(n, nomes(&b));
    assert_eq!(n, nomes(&c));
}

/// D.6: enquanto um backup é restaurado, a troca de dados espera.
#[test]
fn restaurar_pausa_a_troca() {
    let guarda = sync::pausar();
    let (tx, rx) = std::sync::mpsc::channel();
    let t = std::thread::spawn(move || {
        // puxar pega a mesma trava (leitura) antes de qualquer coisa.
        let r = sync::puxar(std::path::Path::new("/caminho/que/nao/existe.db"), "127.0.0.1:1", 1);
        tx.send(r.is_err()).unwrap();
    });
    assert!(rx.recv_timeout(std::time::Duration::from_millis(300)).is_err(), "esperou a restauração");
    drop(guarda);
    assert!(rx.recv_timeout(std::time::Duration::from_secs(10)).unwrap());
    t.join().unwrap();
}

// ---------------------------------------------------------------------------
// Passo 5.2 da dev.3.3 (DP-15, PEND-35, D01, D02, D05, C07): as classes da
// troca. Caracterização: cada teste descreve o comportamento CERTO e por isso
// falha em `b3a171c`, pelo motivo do achado (`#[ignore]` com o motivo). O
// commit que corrige tira o `#[ignore]`.
// ---------------------------------------------------------------------------

/// Destinatário das notas de teste do N02 (`tests/pki/xml/codigos`).
const LOJA_CNPJ: &str = "11444777000161";
/// O GTIN da nota nf601 (PATRAL, cProd 00008373).
const GTIN_PATRAL: &str = "7908168151578";
/// GTINs válidos de teste (os mesmos de `caracterizacao_dev33.rs`).
const GTIN_1: &str = "7891000000090";
const GTIN_2: &str = "7891000000113";
const NF601: &str = include_str!("pki/xml/codigos/nf601_patral_00008373.xml");

/// Um GTIN que chega por nota (como a importação grava: `registrar_gtins_xml`).
fn gtin_da_nota(b: &Banco, id: &str, gtin: &str) {
    let g = produtos::GtinFicha { gtin: gtin.into(), tipo: "comercial".into(), origem: "cEAN".into() };
    produtos::registrar_gtins_xml(&b.conn, id, &[g]).unwrap();
}

/// Peça com código de barras próprio e um GTIN a mais (só em `produto_gtin`).
fn peca_com_gtin(b: &Banco, u: &str, nome: &str, barras: &str, gtin: &str) -> String {
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = nome.into();
    f.custo = "40".into();
    f.codigo_barras = barras.into();
    f.gtins = vec![produtos::GtinFicha { gtin: gtin.into(), tipo: "comercial".into(), origem: "manual".into() }];
    produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
}

fn achou_pelo_codigo(b: &Banco, codigo: &str) -> Vec<String> {
    rustinho_nucleo::busca::pelo_codigo_exato(&b.conn, codigo).unwrap().into_iter().map(|p| p.id).collect()
}

fn achou_pelo_texto(b: &Banco, texto: &str) -> Vec<String> {
    rustinho_nucleo::busca::buscar(&b.conn, texto, false, 50).unwrap().into_iter().map(|p| p.id).collect()
}

/// (busca, codigos) gravados na peça.
fn indice(b: &Banco, id: &str) -> (String, String) {
    b.conn.query_row("SELECT busca, codigos FROM produto WHERE id = ?1", [id], |l| Ok((l.get(0)?, l.get(1)?))).unwrap()
}

fn gtins_da_peca(b: &Banco, id: &str) -> Vec<String> {
    let mut st = b.conn.prepare("SELECT gtin FROM produto_gtin WHERE produto_id = ?1 ORDER BY gtin").unwrap();
    let mut v: Vec<String> = st.query_map([id], |l| l.get(0)).unwrap().map(Result::unwrap).collect();
    v.dedup();
    v
}

/// PEND-35 e D01, cenário de 2 caixas da aceitação da 5.2: "GTIN achado em B".
/// A peça ganha em A um GTIN a mais (além do código de barras). Depois de
/// trocar, B a acha pelo GTIN, e continua achando depois de ele mesmo mexer
/// na peça (o índice que B refaz sai da peça inteira, inclusive os GTINs).
/// Em `b3a171c` o GTIN não viaja: o índice que veio de A tinha o GTIN, mas o
/// índice que B refaz ao salvar não tem, e a peça some da busca pelo GTIN em
/// B (e, pela troca, o índice sem o GTIN volta para A).
#[test]
fn d01_gtin_achado_em_b_mesmo_depois_de_b_mexer_na_peca() {
    let (mut a, mut b, u) = loja();
    let p = peca_com_gtin(&a, &u, "Rolamento roda", GTIN_1, GTIN_PATRAL);
    trocar(&mut a, &mut b);
    renomear(&b, &u, &p, "Rolamento roda traseira");
    trocar(&mut a, &mut b);
    assert_eq!(achou_pelo_codigo(&b, GTIN_PATRAL), vec![p.clone()], "B não acha a peça pelo GTIN que veio de A");
    assert_eq!(gtins_da_peca(&b, &p), vec![GTIN_1.to_string(), GTIN_PATRAL.to_string()], "os GTINs da peça em B");
    assert!(indice(&b, &p).1.contains(GTIN_PATRAL), "o índice de B sem o GTIN: {:?}", indice(&b, &p));
    assert_eq!(achou_pelo_codigo(&a, GTIN_PATRAL), vec![p.clone()]);
    assert!(indice(&a, &p).1.contains(GTIN_PATRAL), "o índice de A perdeu o GTIN: {:?}", indice(&a, &p));
}

/// D01, cenário de 2 caixas da aceitação da 5.2: "ligação automática da
/// compra em B". O GTIN da nota está na peça só como GTIN a mais (o código de
/// barras é outro), cadastrado em A. Em B, a compra da nota cai na peça pelo
/// GTIN, como cairia em A. Em `b3a171c` o GTIN não chegou a B: o item não é
/// ligado sozinho.
#[test]
fn d01_ligacao_automatica_da_compra_em_b_pelo_gtin() {
    let (mut a, mut b, u) = loja();
    config::gravar(&a.conn, "loja_cnpj", LOJA_CNPJ).unwrap();
    let p = peca_com_gtin(&a, &u, "Rolamento PATRAL", GTIN_1, GTIN_PATRAL);
    trocar(&mut a, &mut b);
    // Em A, a mesma nota cairia na peça pelo GTIN (a referência).
    let em_a = rustinho_nucleo::compras::importar_xml(&a.conn, &a.dispositivo, &u, NF601).unwrap();
    let item_a = &rustinho_nucleo::compras::ficha(&a.conn, &em_a).unwrap().itens[0];
    assert_eq!((item_a.acao.as_str(), item_a.achado_por.as_str()), ("ligar", "barras"), "referência em A");
    rustinho_nucleo::compras::excluir_rascunho(&a.conn, &a.dispositivo, &u, &em_a).unwrap();
    let em_b = rustinho_nucleo::compras::importar_xml(&b.conn, &b.dispositivo, &u, NF601).unwrap();
    let item_b = &rustinho_nucleo::compras::ficha(&b.conn, &em_b).unwrap().itens[0];
    assert_eq!(
        (item_b.acao.as_str(), item_b.achado_por.as_str(), item_b.peca.as_ref().map(|x| x.id.as_str())),
        ("ligar", "barras", Some(p.as_str())),
        "em B a compra não caiu na peça pelo GTIN"
    );
}

/// D02, cenário de 2 caixas da aceitação da 5.2: "edição simultânea sem
/// conflito de derivado". Sem rede, uma nota põe um GTIN na peça em A e outra
/// nota põe outro GTIN em B (a peça já tinha código de barras). Ao trocar,
/// nada a decidir: os dois GTINs ficam nos dois caixas, e o índice também.
/// Em `b3a171c` o índice refeito em cada caixa viaja como alteração da peça,
/// e o campo derivado `codigos` vira conflito para o gerente (e cada caixa
/// fica só com o seu GTIN).
#[test]
fn d02_gtins_diferentes_nos_dois_caixas_sem_conflito_de_derivado() {
    let (mut a, mut b, u) = loja();
    let p = peca_com_gtin(&a, &u, "Pastilha", GTIN_PATRAL, GTIN_PATRAL);
    trocar(&mut a, &mut b);
    gtin_da_nota(&a, &p, GTIN_1);
    std::thread::sleep(std::time::Duration::from_millis(3));
    gtin_da_nota(&b, &p, GTIN_2);
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let k = sync::conflitos(&x.conn).unwrap();
        let derivado = k.iter().any(|c| c.campos.iter().any(|f| f["campo"] == "codigos" || f["campo"] == "busca"));
        assert!(!derivado, "conflito em campo derivado: {k:?}");
        assert!(k.is_empty(), "nada a decidir: {k:?}");
    }
    let todos = vec![GTIN_1.to_string(), GTIN_2.to_string(), GTIN_PATRAL.to_string()];
    for x in [&a, &b] {
        assert_eq!(gtins_da_peca(x, &p), todos);
        assert_eq!(achou_pelo_codigo(x, GTIN_1), vec![p.clone()]);
        assert_eq!(achou_pelo_codigo(x, GTIN_2), vec![p.clone()]);
    }
    // O mesmo índice nos dois caixas. A ordem dos GTINs dentro dele segue a
    // ordem em que chegaram a cada caixa (a busca não depende dela).
    let palavras = |x: &Banco| -> (Vec<String>, Vec<String>) {
        let (busca, codigos) = indice(x, &p);
        let mut b: Vec<String> = busca.split_whitespace().map(str::to_string).collect();
        let mut c: Vec<String> = codigos.split_whitespace().map(str::to_string).collect();
        b.sort();
        c.sort();
        (b, c)
    };
    assert_eq!(palavras(&a), palavras(&b), "o índice é o mesmo nos dois caixas");
}

/// D05: "usar a versão que perdeu" deixa o índice coerente com a peça como
/// ela fica (aplicações, equivalentes e GTINs). Sem rede, A troca o nome; B
/// põe uma aplicação (Corsa) e troca o nome depois (a de B vale). O gerente,
/// em A, volta a de A: a peça fica com o nome de A e a aplicação de B. Em
/// `b3a171c` a versão que volta traz o índice velho de A (sem o Corsa): a
/// busca por "corsa" não acha a peça.
#[test]
fn d05_usar_a_versao_que_perdeu_refaz_o_indice() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Pastilha", "5");
    trocar(&mut a, &mut b);
    renomear(&a, &u, &p, "Pastilha dianteira");
    std::thread::sleep(std::time::Duration::from_millis(3));
    let mut f = produtos::ficha(&b.conn, &p).unwrap();
    f.nome = "Pastilha traseira".into();
    f.aplicacoes =
        vec![produtos::AplicacaoFicha { montadora: "Chevrolet".into(), modelo: "Corsa".into(), ..Default::default() }];
    produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
    trocar(&mut a, &mut b);
    let k = sync::conflitos(&a.conn).unwrap();
    let c = k.iter().find(|c| c.campos.iter().any(|f| f["campo"] == "nome")).expect("o conflito do nome");
    sync::resolver_conflito(&a.conn, c.id, true, &u).unwrap();
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let ficha = produtos::ficha(&x.conn, &p).unwrap();
        assert_eq!(ficha.nome, "Pastilha dianteira");
        assert_eq!(ficha.aplicacoes.len(), 1, "a aplicação de B fica");
        assert_eq!(achou_pelo_texto(x, "corsa"), vec![p.clone()], "a busca pela aplicação não acha a peça");
        let gravado = indice(x, &p);
        produtos::atualizar_indice_busca(&x.conn, &p).unwrap();
        assert_eq!(gravado, indice(x, &p), "o índice gravado não é o da peça como ela ficou");
    }
}

/// C07: entrar no caixa não gera alteração que viaja (`ultimo_acesso` é deste
/// caixa). Em `b3a171c`, cada entrada grava uma alteração de `usuario` que
/// vai para todos os caixas.
#[test]
fn c07_entrar_nao_gera_alteracao_que_viaja() {
    let (mut a, mut b, u) = loja();
    let antes = contar(&a, "SELECT COUNT(*) FROM alteracao");
    usuarios::registrar_acesso(&a.conn, &u).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao"), antes, "entrar gravou uma alteração que viaja");
    trocar(&mut a, &mut b);
    let ultimo = |x: &Banco| -> Option<String> {
        x.conn.query_row("SELECT ultimo_acesso FROM usuario WHERE id = ?1", [&u], |l| l.get(0)).unwrap()
    };
    assert!(ultimo(&a).is_some());
    assert_eq!(ultimo(&b), None, "o último acesso de A chegou a B");
    // O resto do usuário continua viajando.
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "oficina-verde-77", true).unwrap();
    trocar(&mut a, &mut b);
    assert!(usuarios::buscar(&b.conn, &bia.id).is_ok(), "o usuário novo chegou a B");
}

/// PEND-35: os GTINs que já existiam antes de a tabela passar a viajar (bancos
/// de antes da 5.2: cada caixa tem os seus) vão para os outros caixas uma vez,
/// ao abrir; o mesmo GTIN, já gravado nos dois caixas com ids diferentes,
/// fica uma vez só em cada um, sem travar a troca. Em `b3a171c` nada disso
/// viaja.
#[test]
fn pend35_gtins_de_antes_viajam_uma_vez_sem_repetir() {
    let (mut a, mut b, u) = loja();
    let p = peca(&a, &u, "Filtro de ar", "1");
    trocar(&mut a, &mut b);
    // Como num banco de antes da 5.2: gravados sem passar pela troca.
    let gravar_sem_troca = |x: &Banco, gtin: &str| {
        x.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
        x.conn
            .execute(
                "INSERT INTO produto_gtin (id, produto_id, gtin, tipo, origem, ordem, criado_em)
                 VALUES (?1, ?2, ?3, 'comercial', 'cEAN', 5, '2026-11-01T00:00:00Z')",
                [rustinho_nucleo::tempo::novo_id(), p.clone(), gtin.to_string()],
            )
            .unwrap();
        x.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
    };
    gravar_sem_troca(&a, GTIN_1);
    gravar_sem_troca(&b, GTIN_1);
    gravar_sem_troca(&b, GTIN_2);
    // O que o Rustinho faz ao abrir o banco (de antes da 5.2: sem a marca).
    for x in [&a, &b] {
        x.conn.execute("DELETE FROM config WHERE chave = 'sync_inicio:produto_gtin'", []).unwrap();
        sync::criar_gatilhos(&x.conn).unwrap();
        sync::registrar_existentes(&x.conn).unwrap();
    }
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        assert_eq!(gtins_da_peca(x, &p), vec![GTIN_1.to_string(), GTIN_2.to_string()]);
        assert_eq!(contar(x, "SELECT COUNT(*) FROM produto_gtin"), 2, "o mesmo GTIN duas vezes");
        assert_eq!(contar(x, "SELECT COUNT(*) FROM sync_pendencia"), 0, "a troca travou num GTIN repetido");
        assert_eq!(achou_pelo_codigo(x, GTIN_2), vec![p.clone()]);
    }
    // Abrir de novo não manda outra vez.
    let antes = contar(&a, "SELECT COUNT(*) FROM alteracao");
    sync::registrar_existentes(&a.conn).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao"), antes);
}

/// O-1 (o gatilho da troca): regravar uma linha com o mesmo conteúdo não grava
/// alteração (nada viaja à toa, e uma regravação num caixa não vira conflito
/// com a mudança de verdade feita no outro). Mudar de verdade continua
/// gravando. Em `b3a171c` toda regravação grava uma alteração.
#[test]
fn o1_regravar_sem_mudanca_nao_grava_alteracao() {
    let (a, _, u) = loja();
    let p = peca(&a, &u, "Correia", "1");
    let antes = contar(&a, "SELECT COUNT(*) FROM alteracao");
    a.conn.execute("UPDATE produto SET nome = nome, custo = custo WHERE id = ?1", [&p]).unwrap();
    a.conn.execute("UPDATE usuario SET nome = nome WHERE id = ?1", [&u]).unwrap();
    a.conn.execute("UPDATE config SET valor = valor WHERE chave = 'loja_nome'", []).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao"), antes, "regravar sem mudança gravou alteração");
    a.conn.execute("UPDATE produto SET nome = 'Correia dentada' WHERE id = ?1", [&p]).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao"), antes + 1, "a mudança de verdade tem de gravar");
}

// ---------------------------------------------------------------------------
// Preparação do passo 5.3 (DP-41, DP-42; nenhuma regra nova): estes testes
// DOCUMENTAM o comportamento de hoje e passam. O commit que implementar a
// decisão do proprietário inverte as asserções marcadas "hoje".
// ---------------------------------------------------------------------------

/// A nota de exemplo (emitente 11.222.333/0001-81; itens FAG-32206 com GTIN,
/// N1100 e OL5W30 sem GTIN), numa pasta só dela.
const NFE_EXEMPLO: &str = include_str!("pki/xml/r13_venda.xml");
const GTIN_FAG: &str = "7891234567895";

fn nota_numa_pasta(nome: &str) -> String {
    let p = std::env::temp_dir().join(format!("rustinho-caixas-{nome}-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    std::fs::write(p.join("nota.xml"), NFE_EXEMPLO).unwrap();
    p.display().to_string()
}

/// "Trazer cadastros" só com o fornecedor: os itens viram pendências.
fn trazer_so_o_fornecedor(b: &Banco, u: &str, pasta: &str) {
    let e = rustinho_nucleo::importar::Entrada {
        arquivos: vec![pasta.to_string()],
        fornecedores: true,
        ..Default::default()
    };
    rustinho_nucleo::importar::importar(&b.conn, &b.dispositivo, u, &e).unwrap();
}

fn pendencia_do_codigo(b: &Banco, codigo: &str) -> String {
    let lista = rustinho_nucleo::importar::listar_pendencias(&b.conn).unwrap();
    lista.into_iter().find(|p| p.codigo_fornecedor == codigo).unwrap_or_else(|| panic!("sem pendência de {codigo}")).id
}

fn resolver(b: &Banco, u: &str, pendencia: &str, acao: &str, peca: &str) -> String {
    let d = rustinho_nucleo::importar::ResolverPendencia {
        id: pendencia.into(),
        acao: acao.into(),
        produto_id: peca.into(),
        ..Default::default()
    };
    rustinho_nucleo::importar::resolver_pendencia(&b.conn, &b.dispositivo, u, &d).unwrap().produto_id
}

/// (peça ligada ao código, situação) da pendência deste caixa.
fn pendencia_ficou(b: &Banco, id: &str) -> (Option<String>, String) {
    b.conn
        .query_row("SELECT produto_id, situacao FROM xml_pendencia_identificacao WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .unwrap()
}

/// A peça ligada ao código do fornecedor da nota de exemplo.
fn dono_do_codigo(b: &Banco, codigo: &str) -> String {
    b.conn
        .query_row(
            "SELECT f.produto_id FROM produto_fornecedor f JOIN pessoa p ON p.id = f.fornecedor_id
              WHERE p.documento = '11222333000181' AND f.codigo_compacto = ?1",
            [rustinho_nucleo::texto::compactar(codigo)],
            |l| l.get(0),
        )
        .unwrap()
}

/// Os dois caixas com a mesma pendência (a mesma nota, o fornecedor já conhecido nos dois).
fn mesma_pendencia_nos_dois(nome: &str, codigo: &str) -> (Banco, Banco, String, String, String) {
    let (mut a, mut b, u) = loja();
    config::gravar(&a.conn, "loja_cnpj", LOJA_CNPJ).unwrap();
    let pasta = nota_numa_pasta(nome);
    trazer_so_o_fornecedor(&a, &u, &pasta);
    trocar(&mut a, &mut b);
    trazer_so_o_fornecedor(&b, &u, &pasta);
    let (pa, pb) = (pendencia_do_codigo(&a, codigo), pendencia_do_codigo(&b, codigo));
    assert_ne!(pa, pb, "a fila de pendências é de cada caixa (tabela local)");
    (a, b, u, pa, pb)
}

/// D03 / DP-41 (preparação da 5.3): dois caixas resolvem o mesmo item de
/// formas diferentes, sem rede. A liga o FAG-32206 à peça X que já existia; B
/// cadastra uma peça nova Y. HOJE, depois de trocar:
/// - vale o vínculo do último a gravar (B: Y), igual nos dois caixas; o de A
///   aparece como conflito em Simultaneidade › Diferenças, com o campo
///   "produto id" e "usar a que perdeu"; desde o R12 da 0.9.19 (DP-41, decisão
///   do proprietário), com o rótulo "Código do fornecedor em disputa" e o botão
///   "São a mesma peça: juntar" com as duas peças (antes: o rótulo genérico "Peça");
/// - cada caixa continua com a SUA pendência resolvida, cada uma numa peça (a
///   fila é local; ninguém compara as duas decisões);
/// - as duas peças ficam nos dois caixas, e o GTIN da nota foi gravado nas
///   duas: Duplicatas mostra o GTIN repetido (D04 + 5.2).
#[test]
fn d03_hoje_dois_caixas_resolvem_o_mesmo_item_de_formas_diferentes() {
    let (mut a, mut b, u, pa, pb) = mesma_pendencia_nos_dois("d03", "FAG-32206");
    let x = peca(&a, &u, "Rolamento da loja", "0");
    trocar(&mut a, &mut b);
    resolver(&a, &u, &pa, "ligar", &x);
    std::thread::sleep(std::time::Duration::from_millis(3));
    let y = resolver(&b, &u, &pb, "nova", "");
    assert_ne!(x, y);
    trocar(&mut a, &mut b);
    // Hoje: vence o último a gravar, igual nos dois caixas.
    assert_eq!(dono_do_codigo(&a, "FAG-32206"), y, "hoje vale o vínculo do último a gravar");
    assert_eq!(dono_do_codigo(&b, "FAG-32206"), y);
    // O de A vira o conflito da disputa do código do fornecedor (R12), com as duas peças.
    for k in [sync::conflitos(&a.conn).unwrap(), sync::conflitos(&b.conn).unwrap()] {
        let vinculo: Vec<_> = k.iter().filter(|c| c.campos.iter().any(|f| f["campo"] == "produto_id")).collect();
        assert_eq!(vinculo.len(), 1, "{k:?}");
        assert_eq!((vinculo[0].o_que.as_str(), vinculo[0].pode_usar), ("Código do fornecedor em disputa", true));
        let mut duas: Vec<&str> =
            vinculo[0].mesma_peca.as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
        duas.sort();
        let mut esperado = vec![x.as_str(), y.as_str()];
        esperado.sort();
        assert_eq!(duas, esperado, "São a mesma peça: as duas");
        let campo = vinculo[0].campos.iter().find(|f| f["campo"] == "produto_id").unwrap();
        assert_eq!((campo["ficou"].as_str(), campo["perdeu"].as_str()), (Some(y.as_str()), Some(x.as_str())));
    }
    // Hoje: cada caixa fica com a sua decisão na pendência.
    assert_eq!(pendencia_ficou(&a, &pa), (Some(x.clone()), "resolvida".to_string()));
    assert_eq!(pendencia_ficou(&b, &pb), (Some(y.clone()), "resolvida".to_string()));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM xml_pendencia_identificacao"), 3, "a de B não veio para A");
    // As duas peças nos dois caixas; o GTIN da nota nas duas, e Duplicatas mostra.
    for c in [&a, &b] {
        assert_eq!(achou_pelo_codigo(c, GTIN_FAG).len(), 2, "duas peças com o GTIN da nota");
        let rep = rustinho_nucleo::faixas::repetidos(&c.conn).unwrap();
        let g = rep.iter().find(|r| r.tipo == "barras" && r.codigo == GTIN_FAG).expect("Duplicatas mostra o GTIN");
        let mut ids: Vec<&str> = g.pecas.iter().map(|p| p.id.as_str()).collect();
        ids.sort();
        let mut esperado = vec![x.as_str(), y.as_str()];
        esperado.sort();
        assert_eq!(ids, esperado);
    }
}

/// DP-42 (preparação da 5.3): a mesma pendência vira peça nova nos dois
/// caixas, sem rede (item sem GTIN: N1100). HOJE, depois de trocar: duas
/// peças com o mesmo nome nos dois caixas, cada uma com o seu código interno
/// (das faixas de cada caixa); o código do fornecedor fica com a última; o
/// vínculo da outra vira um conflito "Peça" em Diferenças; Duplicatas não
/// mostra nada (os códigos internos são diferentes e não há GTIN). Com GTIN,
/// Duplicatas mostraria o GTIN repetido (veja o teste do D03).
#[test]
fn dp42_hoje_a_mesma_peca_nova_nos_dois_caixas() {
    let (mut a, mut b, u, pa, pb) = mesma_pendencia_nos_dois("dp42", "N1100");
    let ya = resolver(&a, &u, &pa, "nova", "");
    std::thread::sleep(std::time::Duration::from_millis(3));
    let yb = resolver(&b, &u, &pb, "nova", "");
    assert_ne!(ya, yb);
    trocar(&mut a, &mut b);
    for c in [&a, &b] {
        let nomes = contar(c, "SELECT COUNT(*) FROM produto WHERE nome = 'PASTILHA FREIO DIANT COBREQ N-1100'");
        assert_eq!(nomes, 2, "hoje: a mesma peça cadastrada duas vezes");
        assert_eq!(dono_do_codigo(c, "N1100"), yb, "hoje: o código do fornecedor fica com a última");
        let rep = rustinho_nucleo::faixas::repetidos(&c.conn).unwrap();
        assert!(
            !rep.iter().any(|r| r.pecas.iter().any(|p| p.id == ya) && r.pecas.iter().any(|p| p.id == yb)),
            "hoje Duplicatas não mostra as duas: {rep:?}"
        );
        let k = sync::conflitos(&c.conn).unwrap();
        assert_eq!(k.iter().filter(|c| c.campos.iter().any(|f| f["campo"] == "produto_id")).count(), 1, "{k:?}");
    }
}

// ---------------------------------------------------------------------------
// Preparação do passo 5.4 (consistência antes e depois; G05): estes testes
// DOCUMENTAM o comportamento de hoje e passam. O commit da 5.4 inverte as
// asserções marcadas "hoje".
// ---------------------------------------------------------------------------

/// (vendas, itens de venda, movimentos de estoque) do caixa.
fn venda_vista(b: &Banco) -> (i64, i64, i64) {
    (
        contar(b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'"),
        contar(b, "SELECT COUNT(*) FROM venda_item"),
        contar(b, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo = 'venda'"),
    )
}

/// 5.4 (preparação): um lote que termina no meio de uma venda, se chegar, é
/// aplicado (cada lote é tudo ou nada, uma transação, `aplicar_de`): até o
/// lote seguinte, o outro caixa mostra a venda com itens a menos; quando o
/// resto chega, fica igual. Desde o passo 5.4 o servidor não manda mais um lote
/// assim quando a operação cabe na resposta
/// (`g54_resposta_termina_no_fim_de_uma_operacao`); continua só para a
/// operação maior que a resposta (D54-2,
/// `g54_hoje_operacao_maior_que_a_resposta_vem_em_partes`).
#[test]
fn g54_hoje_lote_que_corta_uma_venda_mostra_a_venda_pela_metade() {
    let (mut a, mut b, u) = loja();
    let p1 = peca(&a, &u, "Filtro de óleo", "5");
    let p2 = peca(&a, &u, "Filtro de ar", "5");
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let antes = contar(&a, "SELECT MAX(seq) FROM alteracao");
    let item = |p: &str| vendas::ItemEntrada { produto_id: p.into(), quantidade: "1".into(), ..Default::default() };
    let e = vendas::VendaEntrada {
        itens: vec![item(&p1), item(&p2)],
        tabela: 1,
        pagamentos: vec![vendas::PagamentoEntrada {
            forma: "dinheiro".into(),
            valor: "200".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    vendas::concluir(&a.conn, &a.dispositivo, &u, &e).unwrap();
    let (lista, _) = sync::alteracoes_desde(&a.conn, antes, 10_000).unwrap();
    let corte = lista.iter().position(|x| x.tabela == "venda_item").expect("um item") + 1;
    assert!(corte < lista.len());
    // O primeiro lote termina logo depois do primeiro item.
    sync::aplicar(&mut b.conn, &lista[..corte]).unwrap();
    assert_eq!(venda_vista(&a).1, 2);
    assert_eq!(venda_vista(&b).0, 1, "hoje a venda já aparece em B");
    assert_eq!(venda_vista(&b).1, 1, "hoje com um item só (de dois)");
    // O resto chega no lote seguinte.
    sync::aplicar(&mut b.conn, &lista[corte..]).unwrap();
    assert_eq!(venda_vista(&b), venda_vista(&a));
}

/// Uma venda de A numa transação (uma operação comercial, como o balcão faz).
fn vender_numa_operacao(a: &mut Banco, u: &str, pecas: &[&str]) {
    let e = vendas::VendaEntrada {
        itens: pecas
            .iter()
            .map(|p| vendas::ItemEntrada { produto_id: p.to_string(), quantidade: "1".into(), ..Default::default() })
            .collect(),
        tabela: 1,
        pagamentos: vec![vendas::PagamentoEntrada {
            forma: "dinheiro".into(),
            valor: "300".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let tx = a.conn.transaction().unwrap();
    vendas::concluir(&tx, &a.dispositivo, u, &e).unwrap();
    tx.commit().unwrap();
}

/// Quantas alterações cada operação comercial tem numa lista.
fn por_operacao(lista: &[sync::Alteracao]) -> std::collections::BTreeMap<String, usize> {
    let mut m = std::collections::BTreeMap::new();
    for x in lista {
        if let Some(o) = &x.operacao_id {
            *m.entry(o.clone()).or_insert(0) += 1;
        }
    }
    m
}

/// 5.4 (PEND-35): uma resposta da troca termina no fim de uma operação
/// comercial. A faz duas vendas (uma operação cada, de tamanhos diferentes); a
/// resposta tem espaço para a primeira venda e só para o começo da segunda:
/// vai só a primeira, inteira, e a segunda vem inteira na resposta seguinte.
/// B nunca mostra uma venda pela metade.
#[test]
fn g54_resposta_termina_no_fim_de_uma_operacao() {
    let (mut a, mut b, u) = loja();
    let p1 = peca(&a, &u, "Filtro de óleo", "5");
    let p2 = peca(&a, &u, "Filtro de ar", "5");
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let antes = contar(&a, "SELECT MAX(seq) FROM alteracao");
    vender_numa_operacao(&mut a, &u, &[&p1]);
    vender_numa_operacao(&mut a, &u, &[&p1, &p2]);
    let (tudo, _) = sync::alteracoes_desde(&a.conn, antes, 10_000).unwrap();
    let inteiras = por_operacao(&tudo);
    assert_eq!(inteiras.len(), 2, "duas operações: {inteiras:?}");
    let primeira = tudo[0].operacao_id.clone().expect("a venda é uma operação");
    // Cada venda cabe numa resposta, mas as duas juntas não: a resposta tem
    // espaço para a primeira venda e só para o começo da segunda.
    let limite = *inteiras.values().max().unwrap() as i64;
    assert!(limite > inteiras[&primeira] as i64 && limite < tudo.len() as i64, "{inteiras:?}");
    let (lista, mais) = sync::alteracoes_desde(&a.conn, antes, limite).unwrap();
    assert!(mais, "a segunda venda ainda não foi");
    let cortadas: Vec<_> = por_operacao(&lista).into_iter().filter(|(o, n)| inteiras[o] != *n).collect();
    assert!(
        cortadas.is_empty(),
        "a resposta ({} alterações) terminou no meio de uma operação: {cortadas:?} de {inteiras:?}",
        lista.len()
    );
    sync::aplicar(&mut b.conn, &lista).unwrap();
    assert_eq!(venda_vista(&b), (1, 1, 1), "em B, só a primeira venda, inteira");
    // A resposta seguinte traz a segunda venda inteira.
    let (resto, mais) = sync::alteracoes_desde(&a.conn, lista.last().unwrap().seq, limite).unwrap();
    assert!(!mais);
    sync::aplicar(&mut b.conn, &resto).unwrap();
    assert_eq!(venda_vista(&b), venda_vista(&a));
    assert_eq!(venda_vista(&b), (2, 3, 3));
}

/// 5.4 (PEND-35), parte que espera a decisão D54-2 (DECISOES_F54.md): uma
/// operação sozinha MAIOR que a resposta (aqui, três vendas numa transação só,
/// e uma resposta menor que ela). HOJE ela vai em partes, cada parte numa
/// transação (a resposta continua com no máximo o tamanho dado, T8.3), e até a
/// última parte chegar o outro caixa mostra a operação pela metade. Aplicar a
/// operação inteira numa transação seguraria a escrita do outro caixa pelo
/// tempo da operação toda (o achado do t2_5): é a escolha da D54-2.
#[test]
fn g54_hoje_operacao_maior_que_a_resposta_vem_em_partes() {
    let (mut a, mut b, u) = loja();
    let p1 = peca(&a, &u, "Filtro de óleo", "5");
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let antes = contar(&a, "SELECT MAX(seq) FROM alteracao");
    {
        let tx = a.conn.transaction().unwrap();
        for _ in 0..3 {
            let e = vendas::VendaEntrada {
                itens: vec![vendas::ItemEntrada {
                    produto_id: p1.clone(),
                    quantidade: "1".into(),
                    ..Default::default()
                }],
                tabela: 1,
                pagamentos: vec![vendas::PagamentoEntrada {
                    forma: "dinheiro".into(),
                    valor: "100".into(),
                    ..Default::default()
                }],
                ..Default::default()
            };
            vendas::concluir(&tx, &a.dispositivo, &u, &e).unwrap();
        }
        tx.commit().unwrap();
    }
    let (tudo, _) = sync::alteracoes_desde(&a.conn, antes, 10_000).unwrap();
    let inteira = por_operacao(&tudo);
    assert_eq!(inteira.len(), 1, "uma operação só: {inteira:?}");
    let tamanho = *inteira.values().next().unwrap() as i64;
    let limite = tamanho / 2;
    let (lista, mais) = sync::alteracoes_desde(&a.conn, antes, limite).unwrap();
    assert!(mais);
    assert_eq!(lista.len() as i64, limite, "hoje a resposta leva o tamanho dado (a operação vai em partes)");
    sync::aplicar(&mut b.conn, &lista).unwrap();
    assert!(venda_vista(&b) != venda_vista(&a), "hoje B mostra a operação pela metade até a última parte");
    let mut desde = lista.last().unwrap().seq;
    loop {
        let (resto, mais) = sync::alteracoes_desde(&a.conn, desde, limite).unwrap();
        assert!(resto.len() as i64 <= limite);
        if let Some(x) = resto.last() {
            desde = x.seq;
        }
        sync::aplicar(&mut b.conn, &resto).unwrap();
        if !mais {
            break;
        }
    }
    assert_eq!(venda_vista(&b), venda_vista(&a));
    assert_eq!(venda_vista(&b), (3, 3, 3));
}

/// 5.4 (preparação): uma linha que viaja, mexida por fora do Rustinho num
/// caixa (sem passar pela troca), fica diferente para sempre e HOJE ninguém
/// percebe: nem conflito, nem pendência, nem aviso. (Um programa de SQLite
/// comum nem consegue mexer: os gatilhos da troca chamam funções do Rustinho;
/// só quem desliga a troca ou os gatilhos muda sem rastro.)
#[test]
fn g54_hoje_linha_mexida_a_mao_ninguem_percebe() {
    let (mut a, mut b, u) = loja();
    let q = peca(&a, &u, "Vela", "1");
    trocar(&mut a, &mut b);
    b.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
    b.conn.execute("UPDATE produto SET nome = 'Vela (mexida à mão)' WHERE id = ?1", [&q]).unwrap();
    b.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
    trocar(&mut a, &mut b);
    assert_ne!(nome_de(&a, &q), nome_de(&b, &q), "hoje os dois caixas ficam diferentes");
    for x in [&a, &b] {
        assert!(sync::conflitos(&x.conn).unwrap().is_empty(), "hoje nada vai para o gerente");
        assert_eq!(sync::pendencias(&x.conn).unwrap(), 0);
    }
    // Um programa de SQLite comum (sem as funções do Rustinho): o gatilho recusa.
    let pasta = std::env::temp_dir().join(format!("rustinho-caixas-mao-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let banco = Banco::abrir(&pasta.join("rustinho.db")).unwrap();
    let pv = usuarios::criar(&banco.conn, &banco.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let r = peca(&banco, &pv, "Junta", "1");
    let comum = rusqlite::Connection::open(pasta.join("rustinho.db")).unwrap();
    let e = comum.execute("UPDATE produto SET nome = 'x' WHERE id = ?1", [&r]).unwrap_err().to_string();
    assert!(e.contains("rustinho_"), "{e}");
    drop((comum, banco));
    let _ = std::fs::remove_dir_all(&pasta);
}

fn nome_de(b: &Banco, id: &str) -> String {
    produtos::ficha(&b.conn, id).unwrap().nome
}

/// G05: a 0003 tirou a unicidade da nota para os caixas trabalharem sem rede.
/// No mesmo caixa, a segunda importação da mesma nota é recusada; em dois
/// caixas sem rede, a mesma nota entra nos dois e, lançada nos dois, o
/// estoque entra duas vezes. Depois de trocar, as duas compras (mesma chave)
/// ficam nos dois caixas (nada é estornado sozinho); o gerente vê os conflitos
/// genéricos do código de cada item (cada caixa cadastrou as suas peças novas)
/// e, desde o passo 5.4, o item "Nota de compra" que diz que é a mesma nota
/// (era `g05_hoje_a_mesma_nota_em_dois_caixas`; o resto em
/// `g05_a_mesma_nota_em_dois_caixas_vai_para_o_gerente`).
#[test]
fn g05_a_mesma_nota_em_dois_caixas() {
    let (mut a, mut b, u) = loja();
    config::gravar(&a.conn, "loja_cnpj", LOJA_CNPJ).unwrap();
    trazer_so_o_fornecedor(&a, &u, &nota_numa_pasta("g05"));
    trocar(&mut a, &mut b);
    let lancar = |x: &Banco| -> String {
        let id = rustinho_nucleo::compras::importar_xml(&x.conn, &x.dispositivo, &u, NFE_EXEMPLO).unwrap();
        assert!(
            rustinho_nucleo::compras::importar_xml(&x.conn, &x.dispositivo, &u, NFE_EXEMPLO).is_err(),
            "no mesmo caixa, recusa"
        );
        x.conn.execute("UPDATE compra_item SET acao = 'nova' WHERE compra_id = ?1", [&id]).unwrap();
        let quando: String =
            x.conn.query_row("SELECT strftime('%d/%m/%Y %H:%M', 'now', 'localtime')", [], |l| l.get(0)).unwrap();
        let c = rustinho_nucleo::compras::Conferencia {
            id: id.clone(),
            situacao: "autorizada".into(),
            protocolo: "135260000000001".into(),
            conferido_em: quando,
        };
        rustinho_nucleo::compras::registrar_conferencia(&x.conn, &x.dispositivo, &u, &c).unwrap();
        rustinho_nucleo::compras::lancar(&x.conn, &x.dispositivo, &u, &id).unwrap();
        id
    };
    let (ca, cb) = (lancar(&a), lancar(&b));
    assert_ne!(ca, cb);
    let chave = rustinho_nucleo::compras::ficha(&a.conn, &ca).unwrap().chave;
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let n: i64 = x
            .conn
            .query_row("SELECT COUNT(*) FROM compra WHERE chave = ?1 AND situacao = 'lancada'", [&chave], |l| l.get(0))
            .unwrap();
        assert_eq!(n, 2, "a mesma nota fica lançada duas vezes (nada é estornado sozinho)");
        let entrou: i64 = x
            .conn
            .query_row("SELECT SUM(quantidade) FROM estoque_movimento WHERE tipo = 'compra'", [], |l| l.get(0))
            .unwrap();
        assert_eq!(entrou, 2 * 26_000, "o estoque da nota (10 + 4 + 12) entra duas vezes até o gerente estornar");
        // Os conflitos do vínculo de cada item (cada caixa cadastrou as suas
        // peças novas: desde o R12, "Código do fornecedor em disputa") e o item
        // que diz que é a mesma nota (5.4).
        let k = sync::conflitos(&x.conn).unwrap();
        assert_eq!(k.len(), 4, "{k:#?}");
        let pecas: Vec<_> = k.iter().filter(|c| c.tipo != "nota").collect();
        assert_eq!(pecas.len(), 3, "{k:#?}");
        assert!(
            pecas.iter().all(|c| c.o_que == "Código do fornecedor em disputa"
                && c.campos.iter().any(|f| f["campo"] == "produto_id")
                && c.mesma_peca.as_array().is_some_and(|v| v.len() == 2)),
            "{k:#?}"
        );
        let nota: Vec<_> = k.iter().filter(|c| c.tipo == "nota").collect();
        assert!(nota.len() == 1 && nota[0].o_que == "Nota de compra" && nota[0].texto.contains(&chave), "{k:#?}");
    }
}

/// A nota de exemplo importada e lançada em cada caixa, sem rede (como o
/// `g05_hoje_a_mesma_nota_em_dois_caixas`). Devolve (A, B, gerente, chave da
/// nota, compra de A, compra de B), já depois de trocar.
fn mesma_nota_lancada_nos_dois(nome: &str) -> (Banco, Banco, String, String, String, String) {
    mesma_nota_lancada_nos_dois_em(loja(), nome)
}

/// O mesmo, numa loja dada (por exemplo, com o caixa A num arquivo).
fn mesma_nota_lancada_nos_dois_em(
    (mut a, mut b, u): (Banco, Banco, String),
    nome: &str,
) -> (Banco, Banco, String, String, String, String) {
    config::gravar(&a.conn, "loja_cnpj", LOJA_CNPJ).unwrap();
    trazer_so_o_fornecedor(&a, &u, &nota_numa_pasta(nome));
    trocar(&mut a, &mut b);
    let lancar = |x: &Banco| -> String {
        let id = rustinho_nucleo::compras::importar_xml(&x.conn, &x.dispositivo, &u, NFE_EXEMPLO).unwrap();
        x.conn.execute("UPDATE compra_item SET acao = 'nova' WHERE compra_id = ?1", [&id]).unwrap();
        let quando: String =
            x.conn.query_row("SELECT strftime('%d/%m/%Y %H:%M', 'now', 'localtime')", [], |l| l.get(0)).unwrap();
        let c = rustinho_nucleo::compras::Conferencia {
            id: id.clone(),
            situacao: "autorizada".into(),
            protocolo: "135260000000001".into(),
            conferido_em: quando,
        };
        rustinho_nucleo::compras::registrar_conferencia(&x.conn, &x.dispositivo, &u, &c).unwrap();
        rustinho_nucleo::compras::lancar(&x.conn, &x.dispositivo, &u, &id).unwrap();
        id
    };
    let (ca, cb) = (lancar(&a), lancar(&b));
    let chave = rustinho_nucleo::compras::ficha(&a.conn, &ca).unwrap().chave;
    trocar(&mut a, &mut b);
    (a, b, u, chave, ca, cb)
}

/// G05 (passo 5.4): a mesma nota lançada em dois caixas sem rede vira, depois
/// de juntar os dados, um item para o gerente em Simultaneidade › Diferenças,
/// nos dois caixas, do mesmo jeito que o orçamento vendido duas vezes (F-12):
/// - diz que é a mesma nota (número, fornecedor, chave) e onde ela entrou;
/// - sem "usar a do outro caixa": nada é estornado sozinho (as duas compras
///   continuam lançadas e o estoque continua como está);
/// - o "Entendi" do gerente num caixa fecha o item nos outros;
/// - quando a que sobrou é estornada, não aparece item novo.
#[test]
fn g05_a_mesma_nota_em_dois_caixas_vai_para_o_gerente() {
    let (mut a, mut b, u, chave, ca, cb) = mesma_nota_lancada_nos_dois("g05-gerente");
    let numero = rustinho_nucleo::compras::ficha(&a.conn, &ca).unwrap().numero;
    for x in [&a, &b] {
        let k = sync::conflitos(&x.conn).unwrap();
        let notas: Vec<_> = k.iter().filter(|c| c.tipo == "nota").collect();
        assert_eq!(notas.len(), 1, "a mesma nota vai para o gerente uma vez: {k:#?}");
        let n = notas[0];
        assert_eq!(n.o_que, "Nota de compra");
        assert!(n.texto.contains(&chave) && n.texto.contains(&format!("Nº {numero}")), "{}", n.texto);
        assert!(n.texto.contains("mais de um caixa"), "{}", n.texto);
        assert!(!n.pode_usar, "sem usar a do outro caixa");
        assert!(n.campos.is_empty() && n.resolvido.is_empty());
        // Nada é estornado sozinho.
        let lancadas: i64 = x
            .conn
            .query_row("SELECT COUNT(*) FROM compra WHERE chave = ?1 AND situacao = 'lancada'", [&chave], |l| l.get(0))
            .unwrap();
        assert_eq!(lancadas, 2);
        let entrou: i64 = x
            .conn
            .query_row("SELECT SUM(quantidade) FROM estoque_movimento WHERE tipo = 'compra'", [], |l| l.get(0))
            .unwrap();
        assert_eq!(entrou, 2 * 26_000);
    }
    // Conferir de novo não repete o item.
    sync::verificar_depois(&a.conn).unwrap();
    assert_eq!(sync::conflitos(&a.conn).unwrap().iter().filter(|c| c.tipo == "nota").count(), 1);
    // O gerente diz "Entendi" em A: fecha em A e, depois de trocar, em B.
    let id = sync::conflitos(&a.conn).unwrap().into_iter().find(|c| c.tipo == "nota").unwrap().id;
    let abertos_b = sync::conflitos_abertos(&b.conn).unwrap();
    sync::resolver_conflito(&a.conn, id, false, &u).unwrap();
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let k = sync::conflitos(&x.conn).unwrap();
        let n = k.iter().find(|c| c.tipo == "nota").expect("continua na lista dos resolvidos");
        assert!(!n.resolvido.is_empty(), "{k:#?}");
    }
    assert_eq!(sync::conflitos_abertos(&b.conn).unwrap(), abertos_b - 1);
    // O gerente estorna a que sobrou (em B): não aparece item novo.
    rustinho_nucleo::compras::estornar(&b.conn, &b.dispositivo, &u, &cb, "nota lançada em dois caixas").unwrap();
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        let notas: Vec<_> = sync::conflitos(&x.conn).unwrap().into_iter().filter(|c| c.tipo == "nota").collect();
        assert_eq!(notas.len(), 1);
        assert!(!notas[0].resolvido.is_empty());
        let entrou: i64 = x
            .conn
            .query_row(
                "SELECT SUM(quantidade) FROM estoque_movimento WHERE tipo IN ('compra', 'estorno_compra')",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(entrou, 26_000, "depois do estorno, a nota entra uma vez");
    }
}

/// 5.4, parte 1 (preparação; frente F54): o protótipo do resumo por tabela
/// (`apoio/resumo.rs`) em dois caixas EM DIA um com o outro (trocaram até não
/// ter mais nada novo), numa loja com peças e vendas, com o banco de B nascido
/// depois do de A (como dois computadores instalados em dias diferentes). HOJE
/// os resumos já diferem sem nenhuma divergência de verdade: o "Caixa geral"
/// (`conta_loja`), que cada banco cria sozinho ao nascer (migração 0005, o
/// mesmo id em todos, com a hora de cada um), só viaja quando alguém mexe
/// nele. Um resumo ligado assim acusaria divergência em toda loja (veja
/// `DECISOES_F54.md`, D54-3).
#[test]
fn g54_hoje_resumo_de_dois_caixas_em_dia_ja_difere() {
    let a = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    usuarios::definir_gerente(&a.conn, &u, true).unwrap();
    config::gravar(&a.conn, "loja_nome", "Loja de Teste").unwrap();
    // O banco de B nasce num segundo depois do de A.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let mut b = Banco::em_memoria().unwrap();
    let mut a = a;
    trocar(&mut a, &mut b);
    let p1 = peca(&a, &u, "Filtro de óleo", "5");
    let p2 = peca(&b, &u, "Filtro de ar", "5");
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    vender_numa_operacao(&mut a, &u, &[&p1, &p2]);
    vender_numa_operacao(&mut b, &u, &[&p2]);
    trocar(&mut a, &mut b);
    let (ra, rb) = (apoio_resumo::resumo(&a.conn), apoio_resumo::resumo(&b.conn));
    let d = apoio_resumo::diferentes(&ra, &rb);
    assert_eq!(d.len(), 1, "{d:#?}");
    assert!(d[0].starts_with("conta_loja: 1 linhas"), "hoje só o Caixa geral difere: {d:#?}");
    // Os dois caixas têm de fato os mesmos dados de negócio (nada pendente,
    // nenhuma alteração por chegar).
    assert_eq!(venda_vista(&a), venda_vista(&b));
    for x in [&a, &b] {
        assert_eq!(sync::pendencias(&x.conn).unwrap(), 0);
    }
}

/// Um GTIN gravado como num banco de antes da 5.2: sem passar pela troca.
fn gtin_sem_troca(x: &Banco, produto: &str, gtin: &str) {
    x.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
    x.conn
        .execute(
            "INSERT INTO produto_gtin (id, produto_id, gtin, tipo, origem, ordem, criado_em)
             VALUES (?1, ?2, ?3, 'comercial', 'cEAN', 5, '2026-11-01T00:00:00Z')",
            [rustinho_nucleo::tempo::novo_id(), produto.to_string(), gtin.to_string()],
        )
        .unwrap();
    x.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
}

/// N-I1, a marca (integração 2, 13/11): um caixa já na 5.2 restaura um
/// backup de antes dela. A marca `sync_inicio:produto_gtin` acompanha o banco
/// restaurado (e não o caixa): o backup não a tem, então a abertura seguinte
/// registra os GTINs dele como a 5.2 faz na primeira abertura — cada um uma
/// vez no log, e o mesmo GTIN já gravado no outro caixa fica uma vez só lá
/// (pela chave natural, como em `pend35_gtins_de_antes_viajam_uma_vez_sem_repetir`).
/// Em `bad5fb8` a marca é do caixa e volta com a restauração: os GTINs do
/// backup nunca viram alteração e não chegam ao outro caixa.
#[test]
fn n_i1_backup_de_antes_da_5_2_restaurado_registra_os_gtins_uma_vez() {
    let pasta = std::env::temp_dir().join(format!("rustinho-n-i1-b-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let db = pasta.join("a.db");
    let senha = "balcao-azul-2026";
    let mut a = Banco::abrir(&db).unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", senha, true).unwrap();
    usuarios::definir_gerente(&a.conn, &u.id, true).unwrap();
    config::gravar(&a.conn, "loja_nome", "Loja de Teste").unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    let p = peca(&a, &u.id, "Filtro de ar", "1");
    trocar(&mut a, &mut b);
    // A e B de antes da 5.2: o mesmo GTIN_1 nos dois, GTIN_2 só em A, e A sem a marca.
    gtin_sem_troca(&a, &p, GTIN_1);
    gtin_sem_troca(&b, &p, GTIN_1);
    gtin_sem_troca(&a, &p, GTIN_2);
    a.conn.execute("DELETE FROM config WHERE chave = 'sync_inicio:produto_gtin'", []).unwrap();
    let feito = rustinho_nucleo::backup::fazer(&db, false).unwrap();
    // A atualiza para a 5.2 (abrir registra os GTINs e põe a marca) e, antes
    // de trocar com B, restaura o backup de antes da 5.2.
    drop(a);
    let mut a = Banco::abrir(&db).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto_gtin'"), 2);
    rustinho_nucleo::backup::restaurar(&mut a.conn, Some(&db), &feito.arquivo, false, senha).unwrap();
    drop(a);
    let mut a = Banco::abrir(&db).unwrap();
    assert_eq!(
        contar(&a, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto_gtin'"),
        2,
        "os GTINs do backup de antes da 5.2 não viraram alteração (uma vez cada)"
    );
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM config WHERE chave = 'sync_inicio:produto_gtin'"), 1);
    trocar(&mut a, &mut b);
    for x in [&a, &b] {
        assert_eq!(gtins_da_peca(x, &p), vec![GTIN_1.to_string(), GTIN_2.to_string()], "o GTIN do backup não chegou");
        assert_eq!(contar(x, "SELECT COUNT(*) FROM produto_gtin"), 2, "o mesmo GTIN duas vezes");
        assert_eq!(contar(x, "SELECT COUNT(*) FROM sync_pendencia"), 0, "a troca travou num GTIN repetido");
    }
    // Abrir de novo não manda outra vez.
    drop(a);
    let a = Banco::abrir(&db).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto_gtin'"), 2);
    drop(a);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// RC2-1 (passo 5.4): o item "Conferência entre caixas" diz a tabela de
/// verdade. Uma diferença no resumo da tabela dos GTINs aparece como a lista
/// de códigos de barras (GTIN) das peças, não como "Peça" (que é o nome do
/// grupo, usado pelas pendências, referências e conflitos de registro).
#[test]
fn rc21_conferencia_diz_a_tabela_de_verdade() {
    let (a, _b, _u) = loja();
    a.conn
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             VALUES ('produto_gtin', 'outro-caixa', '', '21369|aa|21368|bb', 'outro-caixa', '2026-11-13T10:00:00Z', 'resumo')",
            [],
        )
        .unwrap();
    let k = sync::conflitos(&a.conn).unwrap();
    let r: Vec<_> = k.iter().filter(|c| c.tipo == "resumo").collect();
    assert_eq!(r.len(), 1, "{k:#?}");
    assert!(
        r[0].texto.starts_with("Lista de códigos de barras (GTIN) das peças está diferente neste caixa"),
        "{}",
        r[0].texto
    );
    assert!(r[0].texto.contains("21369 registro(s) aqui e 21368 lá"), "{}", r[0].texto);
}

// ---------------------------------------------------------------------------
// N-F54-2 (passo 5.4): a conferência depois de juntar os dados
// (`verificar_depois`) rodando em duas conexões ao mesmo tempo no mesmo banco
// (o motor e uma troca pedida à mão) não anota o mesmo item duas vezes.
// ---------------------------------------------------------------------------

/// A loja de `loja()` com o caixa A num arquivo (para abrir uma segunda
/// conexão nele). Devolve também o caminho do arquivo.
fn loja_em_arquivo(nome: &str) -> (Banco, Banco, String, std::path::PathBuf) {
    let pasta = std::env::temp_dir().join(format!("rustinho-caixas-{nome}-{}", rustinho_nucleo::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let caminho = pasta.join("rustinho.db");
    let (a, b, u) = loja_com(Banco::abrir(&caminho).unwrap());
    (a, b, u, caminho)
}

/// Roda a conferência em A e, no meio dela, uma segunda conferência inteira
/// numa outra conexão com o mesmo banco: depois de a primeira ver que o item
/// ainda não está anotado e antes de ela gravar. O ponto é determinístico: o
/// SQLite pergunta ao `authorizer` da conexão de A, ao preparar a gravação na
/// `sync_conflito`, e a segunda roda ali (a de A não segura nada nesse
/// momento). Devolve quantas vezes a segunda rodou.
fn conferir_ao_mesmo_tempo(a: &Banco, caminho: &std::path::Path) -> usize {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    let outra = std::sync::Mutex::new(Some(Banco::abrir(caminho).unwrap()));
    let rodou = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let contador = rodou.clone();
    a.conn
        .authorizer(Some(move |ctx: AuthContext<'_>| {
            if let AuthAction::Insert { table_name: "sync_conflito" } = ctx.action {
                if let Some(b) = outra.lock().unwrap().take() {
                    sync::verificar_depois(&b.conn).unwrap();
                    contador.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
            Authorization::Allow
        }))
        .unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    a.conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>).unwrap();
    rodou.load(std::sync::atomic::Ordering::SeqCst)
}

/// N-F54-2, F-12: o mesmo orçamento vendido em dois caixas sem rede; duas
/// conferências ao mesmo tempo em A anotam o item uma vez só.
#[test]
fn n_f54_2_f12_duas_conferencias_ao_mesmo_tempo_anotam_uma_vez() {
    let (mut a, mut b, u, caminho) = loja_em_arquivo("nf542-f12");
    let p = peca(&a, &u, "Amortecedor", "5");
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let mut e = vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { produto_id: p.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        ..Default::default()
    };
    let orc = vendas::salvar_orcamento(&a.conn, &a.dispositivo, &u, "Caixa 1", &e).unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    e.orcamento_id = orc.clone();
    e.pagamentos = vec![vendas::PagamentoEntrada { forma: "pix".into(), valor: "80".into(), ..Default::default() }];
    vendas::concluir(&a.conn, &a.dispositivo, &u, &e).unwrap();
    vendas::concluir(&b.conn, &b.dispositivo, &u, &e).unwrap();
    trocar(&mut a, &mut b);
    // A troca já anotou o item; a conferência de agora é a que importa.
    a.conn.execute("DELETE FROM sync_conflito WHERE tipo = 'orcamento'", []).unwrap();
    assert_eq!(conferir_ao_mesmo_tempo(&a, &caminho), 1, "a segunda conferência rodou no meio da primeira");
    let n = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'orcamento'");
    assert_eq!(n, 1, "duas conferências ao mesmo tempo anotaram {n} itens do mesmo orçamento");
    let k = sync::conflitos(&a.conn).unwrap();
    assert_eq!(k.iter().filter(|c| c.tipo == "orcamento").count(), 1, "{k:#?}");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

/// N-F54-2, G05: a mesma nota lançada em dois caixas sem rede; duas
/// conferências ao mesmo tempo em A anotam o item uma vez só.
#[test]
fn n_f54_2_g05_duas_conferencias_ao_mesmo_tempo_anotam_uma_vez() {
    let (a, b, u, caminho) = loja_em_arquivo("nf542-g05");
    let (a, b, _u, chave, _ca, _cb) = mesma_nota_lancada_nos_dois_em((a, b, u), "nf542-g05");
    // A troca já anotou o item; a conferência de agora é a que importa.
    a.conn.execute("DELETE FROM sync_conflito WHERE tipo = 'nota'", []).unwrap();
    assert_eq!(conferir_ao_mesmo_tempo(&a, &caminho), 1, "a segunda conferência rodou no meio da primeira");
    let n: i64 = a
        .conn
        .query_row("SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'nota' AND chave = ?1", [&chave], |l| l.get(0))
        .unwrap();
    assert_eq!(n, 1, "duas conferências ao mesmo tempo anotaram {n} itens da mesma nota");
    let k = sync::conflitos(&a.conn).unwrap();
    assert_eq!(k.iter().filter(|c| c.tipo == "nota").count(), 1, "{k:#?}");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
}

/// Como `conferir_ao_mesmo_tempo`, mas a segunda conferência roda quando o
/// SQLite prepara, na conexão de A, a instrução que `gatilho` reconhece (RC3-1:
/// o C-06 grava no `usuario` antes do item).
fn conferir_ao_mesmo_tempo_quando(
    a: &Banco,
    caminho: &std::path::Path,
    gatilho: fn(&rusqlite::hooks::AuthAction<'_>) -> bool,
) -> usize {
    use rusqlite::hooks::{AuthContext, Authorization};
    let outra = std::sync::Mutex::new(Some(Banco::abrir(caminho).unwrap()));
    let rodou = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let contador = rodou.clone();
    a.conn
        .authorizer(Some(move |ctx: AuthContext<'_>| {
            if gatilho(&ctx.action) {
                if let Some(b) = outra.lock().unwrap().take() {
                    sync::verificar_depois(&b.conn).unwrap();
                    contador.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                }
            }
            Authorization::Allow
        }))
        .unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    a.conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>).unwrap();
    rodou.load(std::sync::atomic::Ordering::SeqCst)
}

/// RC3-1 (revisão cruzada 3), R-03: a mesma parcela recebida em dois caixas
/// sem rede vira um item "pago a mais" para o gerente. Pela troca, uma vez (o
/// controle); com duas conferências ao mesmo tempo em A, também uma vez (a
/// mesma corrida da N-F54-2). Era a sonda `sonda_rev3_r03_…` da revisão.
#[test]
fn rc3_1_r03_duas_conferencias_ao_mesmo_tempo_anotam_uma_vez() {
    let (mut a, mut b, u, caminho) = loja_em_arquivo("rc3-1-r03");
    let mut f = rustinho_nucleo::pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    f.nome = "Zé da Silva".into();
    let cliente = rustinho_nucleo::pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let contas = rustinho_nucleo::receber::lancar(
        &a.conn,
        &a.dispositivo,
        &u,
        &rustinho_nucleo::receber::LancamentoEntrada {
            cliente_id: cliente.clone(),
            descricao: "caderno".into(),
            valor: "50".into(),
            parcelas: 1,
            primeiro_vencimento: String::new(),
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    let e = rustinho_nucleo::receber::ReceberEntrada {
        cliente_id: cliente.clone(),
        contas: contas.clone(),
        forma: "dinheiro".into(),
        ..Default::default()
    };
    rustinho_nucleo::receber::receber(&a.conn, &a.dispositivo, &u, &e).unwrap();
    rustinho_nucleo::receber::receber(&b.conn, &b.dispositivo, &u, &e).unwrap();
    trocar(&mut a, &mut b);
    let pago_a_mais = |x: &Banco| contar(x, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'pago_a_mais'");
    assert_eq!(pago_a_mais(&a), 1, "controle: a troca anota o item uma vez");
    a.conn.execute("DELETE FROM sync_conflito WHERE tipo = 'pago_a_mais'", []).unwrap();
    let rodou = conferir_ao_mesmo_tempo(&a, &caminho);
    assert_eq!(rodou, 1, "a segunda conferência rodou no meio da primeira");
    let n = pago_a_mais(&a);
    let na_lista = sync::conflitos(&a.conn).unwrap().iter().filter(|c| c.tipo == "pago_a_mais").count();
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    assert_eq!(n, 1, "duas conferências ao mesmo tempo anotaram {n} itens da mesma parcela (R-03)");
    assert_eq!(na_lista, 1, "a lista do gerente mostra {na_lista} itens da mesma parcela");
}

/// RC3-1, C-06 (que saiu na Beta, T018): com a loja sem gerente e duas
/// conferências ao mesmo tempo em A, a conferência não grava no `usuario`, não
/// promove ninguém e não anota item. Era a sonda `sonda_rev3_c06_…` da revisão;
/// T023 (parecer 115, B-2): o nome dizia "anotam uma vez".
#[test]
fn rc3_1_c06_saiu_duas_conferencias_nao_promovem_nem_anotam() {
    let (a, b, _u, caminho) = loja_em_arquivo("rc3-1-c06");
    // Sem gerente, como depois de cada caixa tirar um sem ver o outro.
    a.conn.execute("UPDATE usuario SET gerente = 0", []).unwrap();
    let rodou = conferir_ao_mesmo_tempo_quando(&a, &caminho, |acao| {
        matches!(acao, rusqlite::hooks::AuthAction::Update { table_name: "usuario", .. })
    });
    // 010 (T018; desenho A §9): o C-06 saiu. A conferência não grava mais no `usuario` (a segunda nem chega a rodar),
    // não anota item e não promove ninguém.
    assert_eq!(rodou, 0, "a conferência gravou no usuario");
    let n = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'gerente'");
    let gerentes = contar(&a, "SELECT COUNT(*) FROM usuario WHERE ativo = 1 AND gerente = 1");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    assert_eq!(gerentes, 0, "a loja ficou com {gerentes} gerentes");
    assert_eq!(n, 0, "a conferência anotou {n} itens 'a loja ficou sem gerente' (o C-06 saiu)");
}

/// RC3-1, controle do C-06 (que saiu na Beta): uma conferência só (sem
/// corrida), e outra depois, não anotam item nem promovem ninguém. T023
/// (parecer 115, B-2): o nome dizia "anota um item".
#[test]
fn rc3_1_c06_saiu_uma_conferencia_nao_promove_nem_anota() {
    let (a, b, _u, caminho) = loja_em_arquivo("rc3-1-c06-um");
    a.conn.execute("UPDATE usuario SET gerente = 0", []).unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    let n = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'gerente'");
    let gerentes = contar(&a, "SELECT COUNT(*) FROM usuario WHERE ativo = 1 AND gerente = 1");
    sync::verificar_depois(&a.conn).unwrap();
    let de_novo = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'gerente'");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    // 010 (T018; desenho A §9): o C-06 saiu: nenhum item, ninguém promovido.
    assert_eq!((n, gerentes, de_novo), (0, 0, 0), "itens, gerentes, itens depois de conferir de novo");
}

/// A parcela recebida em dois caixas sem rede (o caso do R-03), com A num
/// arquivo. Devolve os dois caixas e o caminho do banco de A.
fn parcela_recebida_nos_dois(nome: &str) -> (Banco, Banco, std::path::PathBuf) {
    let (mut a, mut b, u, caminho) = loja_em_arquivo(nome);
    let mut f = rustinho_nucleo::pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    f.nome = "Zé da Silva".into();
    let cliente = rustinho_nucleo::pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let contas = rustinho_nucleo::receber::lancar(
        &a.conn,
        &a.dispositivo,
        &u,
        &rustinho_nucleo::receber::LancamentoEntrada {
            cliente_id: cliente.clone(),
            descricao: "caderno".into(),
            valor: "50".into(),
            parcelas: 1,
            primeiro_vencimento: String::new(),
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    let e = rustinho_nucleo::receber::ReceberEntrada {
        cliente_id: cliente,
        contas,
        forma: "dinheiro".into(),
        ..Default::default()
    };
    rustinho_nucleo::receber::receber(&a.conn, &a.dispositivo, &u, &e).unwrap();
    rustinho_nucleo::receber::receber(&b.conn, &b.dispositivo, &u, &e).unwrap();
    trocar(&mut a, &mut b);
    (a, b, caminho)
}

/// RC4-2 (revisão cruzada 4), C-06 (que saiu na Beta) com a gerente inativa:
/// um caixa desativou a gerente Ana (o `gerente` continua 1) e outro tirou o
/// gerente da Bia. A conferência não promove ninguém nem anota item. T023
/// (parecer 115, B-2): o nome e o texto falavam da promoção que saiu.
#[test]
fn rc4_2_c06_saiu_gerente_inativa_ninguem_e_promovido() {
    let (a, b, ana, caminho) = loja_em_arquivo("rc4-2-c06");
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "oficina-verde-77", true).unwrap().id;
    a.conn.execute("UPDATE usuario SET ativo = 0, gerente = 1 WHERE id = ?1", [&ana]).unwrap();
    a.conn.execute("UPDATE usuario SET gerente = 0 WHERE id = ?1", [&bia]).unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    let gerente_ativo: Vec<String> = a
        .conn
        .prepare("SELECT id FROM usuario WHERE ativo = 1 AND gerente = 1")
        .unwrap()
        .query_map([], |l| l.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let itens = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'gerente'");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    // 010 (T018; desenho A §9): o C-06 saiu: a Bia não é promovida e nada é anotado.
    assert!(gerente_ativo.is_empty(), "{gerente_ativo:?} (a Bia é {bia}): o C-06 saiu, ninguém é promovido");
    assert_eq!(itens, 0);
}

/// RC4-2, R-03 resolvido e ainda a mais: o gerente deu por resolvido o item
/// da parcela recebida duas vezes, mas a conta continua paga a mais; a
/// conferência seguinte anota um item novo. Segura o `resolvido_em IS NULL`
/// do `NOT EXISTS` do R-03 (RC3-1): sem ele o item fechado impediria o novo.
#[test]
fn rc4_2_r03_resolvido_e_ainda_a_mais_anota_de_novo() {
    let (a, b, caminho) = parcela_recebida_nos_dois("rc4-2-r03");
    let abertos =
        |x: &Banco| contar(x, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'pago_a_mais' AND resolvido_em IS NULL");
    assert_eq!(abertos(&a), 1, "a troca anotou o item");
    a.conn
        .execute(
            "UPDATE sync_conflito SET resolvido_em = '2026-11-14T10:00:00Z', resolucao = 'resolvido pelo gerente'
              WHERE tipo = 'pago_a_mais'",
            [],
        )
        .unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    let novos = abertos(&a);
    let todos = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'pago_a_mais'");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    assert_eq!(
        (novos, todos),
        (1, 2),
        "a conta continua paga a mais: tem de haver um item aberto (e o resolvido fica)"
    );
}

/// RC4-4 (revisão cruzada 4), C-06 (que saiu na Beta) com uma desativação no
/// meio da conferência (outro caixa desativa a Ana pela troca, por outra
/// conexão): a conferência não grava no `usuario`, a Ana não volta a ser
/// gerente, ninguém é promovido depois e nada é anotado. Corrida provocada pelo
/// authorizer, como nos `n_f54_2_*` e `rc3_1_*`. T023 (parecer 115, B-2): o
/// texto falava da escolha e da promoção que saíram.
#[test]
fn rc4_4_c06_saiu_desativada_no_meio_nao_volta_a_gerente() {
    let (a, b, ana, caminho) = loja_em_arquivo("rc4-4-c06");
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "oficina-verde-77", true).unwrap().id;
    a.conn.execute("UPDATE usuario SET gerente = 0", []).unwrap();
    let outra = rusqlite::Connection::open(&caminho).unwrap();
    rustinho_nucleo::banco::registrar_funcoes(&outra).unwrap();
    let outra = std::sync::Mutex::new(Some(outra));
    let desativou = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let contador = desativou.clone();
    let ana_id = ana.clone();
    {
        use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
        a.conn
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                if let AuthAction::Update { table_name: "usuario", .. } = ctx.action {
                    if let Some(c) = outra.lock().unwrap().take() {
                        c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&ana_id]).unwrap();
                        contador.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    }
                }
                Authorization::Allow
            }))
            .unwrap();
        sync::verificar_depois(&a.conn).unwrap();
        a.conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>).unwrap();
    }
    // 010 (T018; desenho A §9): o C-06 saiu: a conferência não grava no `usuario` (o gancho nunca roda).
    assert_eq!(desativou.load(std::sync::atomic::Ordering::SeqCst), 0, "a conferência gravou no usuario");
    let ana_gerente: i64 = a.conn.query_row("SELECT gerente FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
    sync::verificar_depois(&a.conn).unwrap();
    let gerentes_ativos: Vec<String> = a
        .conn
        .prepare("SELECT id FROM usuario WHERE ativo = 1 AND gerente = 1")
        .unwrap()
        .query_map([], |l| l.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let itens = contar(&a, "SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'gerente'");
    drop((a, b));
    let _ = std::fs::remove_dir_all(caminho.parent().unwrap());
    assert_eq!(ana_gerente, 0, "a Ana não volta a ser gerente");
    assert!(gerentes_ativos.is_empty(), "{gerentes_ativos:?} (a Bia é {bia}): ninguém é promovido depois");
    assert_eq!(itens, 0, "nada anotado");
}

/// T111 / Achado 7.2 (Hydrogen): em loja multi-caixa, descartar um rascunho cuja peça provisória já foi
/// sincronizada para outro caixa NÃO executa `DELETE FROM produto` físico (desativa a peça e remove o vínculo),
/// impedindo erro de FK / `sync_pendencia` / `sync_referencia` caso o outro caixa tenha vendido a peça offline.
#[test]
fn t111_h7_multi_caixa_descarte_provisorio_nao_quebra_venda_offline() {
    let (mut a, mut b, u) = loja();
    config::gravar(&a.conn, "loja_cnpj", "11444777000161").unwrap();
    trocar(&mut a, &mut b);

    // Caixa A importa a nota (simulando compra_importar com criação automática via verificar + criar).
    // Usa `importar_xml` + registro direto ou Servico: aqui criamos a peça e compra em A via API de banco.
    let xml = NFE_EXEMPLO;
    let ver =
        rustinho_nucleo::nfe_xml::ler_verificada(xml, rustinho_nucleo::nfe_assinatura::Ancoras::padrao()).unwrap();
    // Cria a compra no Caixa A via comando `compra_importar` usando banco temporário ou função pública?
    // Como `compras::criar_compra_com_opcoes` é pub(crate), usamos `Servico::abrir` sobre arquivos temporários!
    drop((a, b));

    let raiz = std::env::temp_dir().join(format!("rustinho-t111-h7-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&raiz);
    std::fs::create_dir_all(&raiz).unwrap();
    let arq_a = raiz.join("caixa_a.db");
    let arq_b = raiz.join("caixa_b.db");
    let arq_xml = raiz.join("nota.xml");
    std::fs::write(&arq_xml, xml).unwrap();

    let mut sa = rustinho_nucleo::Servico::abrir(&arq_a).unwrap();
    let chamar = |s: &mut rustinho_nucleo::Servico, cmd: &str, d: serde_json::Value| -> serde_json::Value {
        let mut obj = d;
        if rustinho_nucleo::api::NAO_REPETIR.contains(&cmd) {
            obj["chaveOperacao"] = serde_json::json!(rustinho_nucleo::tempo::novo_id());
        }
        let r: serde_json::Value = serde_json::from_str(&s.chamar(cmd, &obj.to_string())).unwrap();
        assert_eq!(r["ok"], true, "{cmd}: {r}");
        r["dados"].clone()
    };
    chamar(
        &mut sa,
        "configurar_inicio",
        serde_json::json!({ "loja": "Loja", "caixa": "Caixa A", "nome": "Ana", "senha": "balcao-azul-2026", "senha2": "balcao-azul-2026" }),
    );
    drop(sa);

    let mut ba = Banco::abrir(&arq_a).unwrap();
    config::gravar(&ba.conn, "loja_cnpj", "11444777000161").unwrap();
    let mut bb = Banco::abrir(&arq_b).unwrap();
    trocar(&mut ba, &mut bb);
    // Registra o par em `sync_par` como acontece na rede real.
    let now = rustinho_nucleo::tempo::agora();
    ba.conn
        .execute(
            "INSERT OR REPLACE INTO sync_par (dispositivo, nome, endereco, cursor, visto_em, sincronizado_em)
             VALUES (?1, 'Caixa B', '127.0.0.1:9999', 1, ?2, ?2)",
            rusqlite::params![bb.dispositivo, now],
        )
        .unwrap();
    drop((ba, bb));

    // Caixa A importa a compra (cria 3 peças automaticamente).
    let mut sa = rustinho_nucleo::Servico::abrir(&arq_a).unwrap();
    let uid: String = chamar(&mut sa, "usuarios_entrada", serde_json::json!({}))[0]["id"].as_str().unwrap().to_string();
    chamar(&mut sa, "entrar", serde_json::json!({ "id": uid, "senha": "balcao-azul-2026" }));
    // 010 (T017): na Beta a senha do gerente só abre pelo cadeado, que este B (trocando pelo protocolo de antes, sem a
    // linha-raiz) não recebe; quem entra no B é uma operadora, criada aqui, que viaja pela troca como sempre.
    let caio = chamar(
        &mut sa,
        "usuario_salvar",
        serde_json::json!({ "nome": "Caio", "senha": "mesa-verde-2026", "senha2": "mesa-verde-2026", "ativo": true }),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let imp = chamar(&mut sa, "compra_importar", serde_json::json!({ "caminho": arq_xml.display().to_string() }));
    let compra_id = imp["compras"][0]["id"].as_str().unwrap().to_string();
    let pid0 = imp["compras"][0]["itens"][0]["peca"]["id"].as_str().unwrap().to_string();
    drop(sa);

    // Sincroniza A -> B (agora B enxerga pid0).
    let mut ba = Banco::abrir(&arq_a).unwrap();
    let mut bb = Banco::abrir(&arq_b).unwrap();
    trocar(&mut ba, &mut bb);
    drop((ba, bb));

    // Caixa B (offline) faz uma venda ou encomenda usando pid0!
    let mut sb = rustinho_nucleo::Servico::abrir(&arq_b).unwrap();
    chamar(&mut sb, "entrar", serde_json::json!({ "id": caio, "senha": "mesa-verde-2026" }));
    chamar(
        &mut sb,
        "encomenda_criar",
        serde_json::json!({ "clienteNome": "Cliente B", "telefone": "15999990000", "produtoId": pid0, "descricao": "Rolamento", "quantidade": "1" }),
    );
    drop(sb);

    // Caixa A (offline) descarta o rascunho da compra!
    let mut sa = rustinho_nucleo::Servico::abrir(&arq_a).unwrap();
    chamar(&mut sa, "entrar", serde_json::json!({ "id": uid, "senha": "balcao-azul-2026" }));
    chamar(&mut sa, "compra_descartar", serde_json::json!({ "id": compra_id }));
    drop(sa);

    // Sincroniza A <-> B: NÃO pode haver erro de FK, nem sync_pendencia, nem sync_referencia apagada!
    let mut ba = Banco::abrir(&arq_a).unwrap();
    let mut bb = Banco::abrir(&arq_b).unwrap();
    trocar(&mut ba, &mut bb);
    let pend_a = contar(&ba, "SELECT COUNT(*) FROM sync_pendencia");
    let pend_b = contar(&bb, "SELECT COUNT(*) FROM sync_pendencia");
    let ref_b = contar(&bb, "SELECT COUNT(*) FROM sync_referencia WHERE estado = 'apagado'");
    let ativo_b: i64 =
        bb.conn.query_row("SELECT ativo FROM produto WHERE id = ?1", [&pid0], |l| l.get(0)).unwrap_or(-1);
    let _ = (u, ver);
    drop((ba, bb));

    // V2-2 (Médio — Hydrogen 2ª conferência): após descartar em ambiente multi-caixa,
    // reimportar o mesmo XML ("Você pode importar o XML de novo depois") NÃO pode
    // travar em `peca_desativada` nem em `possivel_duplicata_descricao` e deve
    // gravar normalmente os GTINs nas novas peças!
    let mut sa = rustinho_nucleo::Servico::abrir(&arq_a).unwrap();
    chamar(&mut sa, "entrar", serde_json::json!({ "id": uid, "senha": "balcao-azul-2026" }));
    let reimp = chamar(&mut sa, "compra_importar", serde_json::json!({ "caminho": arq_xml.display().to_string() }));
    let reimp_cad = reimp["pecasCadastradas"].as_i64().unwrap_or(0);
    let reimp_pend = reimp["pendenciasIdentificacao"].as_i64().unwrap_or(0);
    let novo_pid0 = reimp["compras"][0]["itens"][0]["peca"]["id"].as_str().unwrap_or("").to_string();
    drop(sa);

    let mut ba = Banco::abrir(&arq_a).unwrap();
    let mut bb = Banco::abrir(&arq_b).unwrap();
    trocar(&mut ba, &mut bb);
    let novo_gtin_a: String = ba
        .conn
        .query_row("SELECT codigo_barras FROM produto WHERE id = ?1", [&novo_pid0], |l| l.get(0))
        .unwrap_or_default();
    let pend_a2 = contar(&ba, "SELECT COUNT(*) FROM sync_pendencia");
    let pend_b2 = contar(&bb, "SELECT COUNT(*) FROM sync_pendencia");
    let ref_b2 = contar(&bb, "SELECT COUNT(*) FROM sync_referencia WHERE estado = 'apagado'");
    drop((ba, bb));
    let _ = std::fs::remove_dir_all(&raiz);

    assert_eq!((pend_a, pend_b), (0, 0), "H7.2: DELETE físico gerou sync_pendencia no multi-caixa!");
    assert_eq!(ref_b, 0, "H7.2: DELETE físico quebrou referência da encomenda no Caixa B!");
    assert_eq!(ativo_b, 0, "H7.2: em multi-caixa a peça provisória descartada deve ser desativada (ativo = 0)");
    assert_eq!(
        (reimp_cad, reimp_pend),
        (3, 0),
        "V2-2: reimportar o mesmo XML após descarte em multi-caixa bloqueou em pendência: {reimp}"
    );
    assert!(!novo_gtin_a.is_empty(), "V2-2: peça reimportada ficou sem GTIN porque a inativa reteve o código!");
    assert_eq!((pend_a2, pend_b2, ref_b2), (0, 0, 0), "V2-2: reimportação + sync manteve integridade total");
}
