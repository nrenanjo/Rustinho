//! 016 T094 (análise 37, achado 3; D-T094 do proprietário, 13/12/2026, "Pedir outra peça"): a peça apagada não
//! recebe estoque nem custo. Na compra em rascunho, o item volta a pedir a peça, com uma explicação simples, e nada é
//! lançado; na venda (carrinho guardado antes de apagar), o item vem marcado como apagado e a venda não sai.
//! Dados de mentira.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{caixa, compras, config, estoque, pessoas, produtos, texto, usuarios, vendas};

struct Loja {
    b: Banco,
    u: String,
    peca: String,
}

fn loja() -> Loja {
    let b = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    usuarios::definir_gerente(&b.conn, &u, true).unwrap();
    config::gravar(&b.conn, "caixa_nome", "Caixa 1").unwrap();
    let mut f = produtos::ficha_nova(&b.conn).unwrap();
    f.nome = "Lâmpada H4".into();
    f.custo = "10".into();
    // Com estoque inicial a peça tem história: apagar a deixa no banco, marcada (não sai de vez).
    f.estoque_inicial = "5".into();
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];
    let peca = produtos::salvar(&b.conn, &b.dispositivo, &u, &f).unwrap();
    Loja { b, u, peca }
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

fn apagar(l: &Loja) {
    let (_, de_vez) = produtos::apagar(&l.b.conn, &l.b.dispositivo, &l.u, &l.peca).unwrap();
    assert!(!de_vez, "a peça com estoque fica marcada como apagada");
}

fn custo(l: &Loja) -> i64 {
    l.b.conn.query_row("SELECT custo FROM produto WHERE id = ?1", [&l.peca], |r| r.get(0)).unwrap()
}

#[test]
fn t094_compra_em_rascunho_com_a_peca_apagada_pede_outra_e_nao_lanca() {
    let l = loja();
    let mut ff = pessoas::ficha_nova(&l.b.conn, "fornecedor").unwrap();
    ff.nome = "Distribuidora Exemplo".into();
    ff.documento = "11.222.333/0001-81".into();
    let forn = pessoas::salvar(&l.b.conn, &l.b.dispositivo, &l.u, &ff).unwrap();
    l.b.conn
        .execute(
            "INSERT INTO compra (id, fornecedor_id, situacao, criado_em, dispositivo)
             VALUES ('cr-1', ?1, 'rascunho', '2026-12-13T10:00:00Z', ?2)",
            rusqlite::params![forn, l.b.dispositivo],
        )
        .unwrap();
    // O item já estava ligado à peça quando a compra foi guardada: 5 lâmpadas por R$ 100,00.
    l.b.conn
        .execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos,
                    acao, produto_id)
             VALUES ('ci-0', 'cr-1', 1, 'LH-4', 'Lampada H4 24V', 5000, 10000, 'ligar', ?1)",
            [&l.peca],
        )
        .unwrap();
    // B5: há outra peça compatível numa pendência resolvida. Apagar a escolha não autoriza trocar para ela.
    let mut outra = produtos::ficha_nova(&l.b.conn).unwrap();
    outra.nome = "Outra lâmpada H4".into();
    outra.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];
    let q = produtos::salvar(&l.b.conn, &l.b.dispositivo, &l.u, &outra).unwrap();
    l.b.conn
        .execute(
            "INSERT INTO xml_pendencia_identificacao
                 (id, fornecedor_id, codigo_fornecedor, codigo_compacto, descricao, descricao_compacta, situacao,
                  produto_id, resolvido_em)
             VALUES ('pend-q', ?1, 'LH-4', ?2, 'Lampada H4 24V', ?3, 'resolvida', ?4, '2026-12-13T10:00:00Z')",
            rusqlite::params![forn, texto::compactar("LH-4"), texto::compactar("Lampada H4 24V"), &q],
        )
        .unwrap();
    let pendentes = |l: &Loja| compras::listar_filtrada(&l.b.conn, "", "", 50).unwrap()[0].pendentes;
    assert_eq!(pendentes(&l), 0, "antes de apagar, o item está decidido");
    apagar(&l);
    let (saldo, custo_antes) = (estoque::saldo(&l.b.conn, &l.peca).unwrap(), custo(&l));
    let movimentos = contar(&l.b, "SELECT COUNT(*) FROM estoque_movimento");

    // A compra aberta mostra o item pedindo a peça, com o motivo em palavras simples.
    let f = compras::ficha(&l.b.conn, "cr-1").unwrap();
    let it = serde_json::to_value(&f.itens[0]).unwrap();
    assert_eq!(it["acao"], "", "o item volta a pedir a peça: {it}");
    assert!(it["peca"].is_null(), "{it}");
    assert!(it["motivoPendencia"].as_str().unwrap().contains("foi apagada"), "{it}");
    assert_eq!(pendentes(&l), 1, "a lista conta o item como sem decisão");
    assert!(compras::listar_filtrada(&l.b.conn, "", "prontas", 50).unwrap().is_empty(), "não está pronta");

    // Gravar o frete com a ficha aberta não apaga o motivo nem escolhe a outra peça.
    compras::atualizar(
        &l.b.conn,
        &compras::CompraEntrada {
            id: "cr-1".into(),
            frete_extra: "3".into(),
            itens: vec![compras::ItemEntrada { id: "ci-0".into(), fator: "1".into(), ..Default::default() }],
            ..Default::default()
        },
    )
    .unwrap();
    let reaberta = compras::ficha(&l.b.conn, "cr-1").unwrap();
    let it = serde_json::to_value(&reaberta.itens[0]).unwrap();
    assert_eq!(it["acao"], "", "{it}");
    assert!(it["motivoPendencia"].as_str().unwrap().contains("foi apagada"), "{it}");
    assert_eq!(pendentes(&l), 1);

    // Lançar recusa, com o texto simples, e nada muda.
    let e = format!("{:?}", compras::lancar(&l.b.conn, &l.b.dispositivo, &l.u, "cr-1").expect_err("devia recusar"));
    assert!(e.contains("foi apagada"), "{e}");
    assert_eq!(estoque::saldo(&l.b.conn, &l.peca).unwrap(), saldo, "nada de estoque");
    assert_eq!(custo(&l), custo_antes, "nada de custo");
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM estoque_movimento"), movimentos);
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho'"), 1, "o rascunho fica");
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM produto_fornecedor"), 0, "nem vínculo de fornecedor");
}

#[test]
fn t094_carrinho_guardado_com_a_peca_apagada_nao_vende() {
    let l = loja();
    caixa::abrir(&l.b.conn, &l.b.dispositivo, &l.u, "Caixa 1", "50").unwrap();
    // O carrinho foi guardado com a lâmpada antes de ela ser apagada.
    let e = vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        pagamentos: vec![vendas::PagamentoEntrada {
            forma: "dinheiro".into(),
            valor: "30".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert!(!vendas::calcular(&l.b.conn, &e).unwrap().itens[0].apagada);
    apagar(&l);
    let saldo = estoque::saldo(&l.b.conn, &l.peca).unwrap();
    let c = vendas::calcular(&l.b.conn, &e).unwrap();
    assert!(c.itens[0].apagada, "a tela tira o item do carrinho e avisa");
    assert!(c.itens[0].erro.contains("apagada"), "{}", c.itens[0].erro);
    let r = format!("{:?}", vendas::concluir(&l.b.conn, &l.b.dispositivo, &l.u, &e).expect_err("devia recusar"));
    assert!(r.contains("apagada"), "{r}");
    assert_eq!(estoque::saldo(&l.b.conn, &l.peca).unwrap(), saldo, "nada sai do estoque");
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM venda"), 0);
}
