//! 016 T094 (análise 37, achado 3; D-T094 do proprietário, 13/12/2026, "Pedir outra peça"): a peça apagada não
//! recebe estoque nem custo. Na compra em rascunho, o item volta a pedir a peça, com uma explicação simples, e nada é
//! lançado; na venda (carrinho guardado antes de apagar), o item vem marcado como apagado e a venda não sai.
//! Ressalva R2 da revisão do código (22/12/2026): a peça que saiu do banco de vez (a provisória da nota descartada)
//! também vem marcada, em vez de parar o cálculo do carrinho inteiro.
//! Dados de mentira.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{caixa, compras, config, estoque, pessoas, produtos, sync, texto, usuarios, vendas};
use serde_json::{json, Value};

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

// ---- R2: a peça que não está mais no banco ----

/// Uma peça só com nome e preço: sem estoque nem história, o `apagar` a tira do banco de vez.
fn peca_sem_historia(l: &Loja, nome: &str, preco: &str) -> String {
    let mut f = produtos::ficha_nova(&l.b.conn).unwrap();
    f.nome = nome.into();
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: preco.into(), ..Default::default() }];
    produtos::salvar(&l.b.conn, &l.b.dispositivo, &l.u, &f).unwrap()
}

fn tirar_do_banco(l: &Loja, id: &str) {
    let (_, de_vez) = produtos::apagar(&l.b.conn, &l.b.dispositivo, &l.u, id).unwrap();
    assert!(de_vez, "a peça sem história sai do banco");
    assert_eq!(contar(&l.b, &format!("SELECT COUNT(*) FROM produto WHERE id = '{id}'")), 0);
}

fn item(produto_id: &str, quantidade: &str) -> vendas::ItemEntrada {
    vendas::ItemEntrada { produto_id: produto_id.into(), quantidade: quantidade.into(), ..Default::default() }
}

fn dinheiro(valor: &str) -> Vec<vendas::PagamentoEntrada> {
    vec![vendas::PagamentoEntrada { forma: "dinheiro".into(), valor: valor.into(), ..Default::default() }]
}

/// Nada do que a pessoa lê fala do programa por dentro.
fn sem_termo_tecnico(texto: &str) {
    let t = texto.to_lowercase();
    for ruim in ["id ", "banco", "null", "encontrad", "erro", "registro", "produto_"] {
        assert!(!t.contains(ruim), "{texto:?} tem {ruim:?}");
    }
}

#[test]
fn t094_r2_a_peca_que_saiu_do_banco_vem_marcada_e_o_resto_do_carrinho_continua() {
    let l = loja();
    caixa::abrir(&l.b.conn, &l.b.dispositivo, &l.u, "Caixa 1", "50").unwrap();
    let removida = peca_sem_historia(&l, "Pastilha de freio", "80");
    // O carrinho guardado: a removida vem primeiro, com o preço e o desconto digitados pela pessoa.
    let mut e = vendas::VendaEntrada {
        itens: vec![
            vendas::ItemEntrada { preco: "75".into(), desconto: "10%".into(), ..item(&removida, "2") },
            item(&l.peca, "3"),
        ],
        tabela: 1,
        pagamentos: dinheiro("90"),
        ..Default::default()
    };
    assert_eq!(vendas::calcular(&l.b.conn, &e).unwrap().total, "225,00", "antes: 2 × 75 − 10% + 3 × 30");
    tirar_do_banco(&l, &removida);
    let movimentos = contar(&l.b, "SELECT COUNT(*) FROM estoque_movimento");

    let c = vendas::calcular(&l.b.conn, &e).expect("o cálculo não para por causa de uma peça que saiu do cadastro");
    assert_eq!(c.itens.len(), 2, "um item por linha do carrinho, na mesma ordem (a tela casa pela posição)");
    let (fora, fica) = (&c.itens[0], &c.itens[1]);
    assert_eq!((fora.produto_id.as_str(), fora.apagada), (removida.as_str(), true), "a tela tira o item e avisa");
    assert_eq!(fora.erro, "Esta peça foi apagada. Tire-a do carrinho.", "o mesmo aviso da peça apagada");
    assert!(!fora.descricao.trim().is_empty(), "o aviso da tela diz qual item saiu");
    sem_termo_tecnico(&fora.descricao);
    // O que a pessoa digitou volta como estava; nada dele entra na conta.
    assert_eq!((fora.quantidade.as_str(), fora.preco.as_str(), fora.desconto.as_str()), ("2", "75", "10%"));
    assert_eq!((fora.total.as_str(), fora.falta_estoque, fora.encomendar), ("0,00", false, false));
    assert_eq!((fica.produto_id.as_str(), fica.apagada, fica.erro.as_str()), (l.peca.as_str(), false, ""));
    assert_eq!((fica.descricao.as_str(), fica.total.as_str()), ("Lâmpada H4", "90,00"));
    assert_eq!((c.subtotal.as_str(), c.desconto_itens.as_str(), c.total.as_str()), ("90,00", "0,00", "90,00"));
    assert_eq!((c.quantidade_itens.as_str(), c.falta.as_str(), c.troco.as_str()), ("3", "0,00", "0,00"));
    // Os nomes que a tela lê.
    let j = serde_json::to_value(fora).unwrap();
    assert_eq!((&j["apagada"], &j["erro"], &j["descricao"]), (&json!(true), &json!(fora.erro), &json!(fora.descricao)));

    // Nem venda nem orçamento saem com o item marcado; nada se move.
    let (conn, disp) = (&l.b.conn, &l.b.dispositivo);
    let recusas = [
        vendas::concluir(conn, disp, &l.u, &e).expect_err("a venda não sai"),
        vendas::salvar_orcamento(conn, disp, &l.u, "Caixa 1", &e).expect_err("o orçamento não sai"),
    ];
    for r in recusas {
        assert!(r.to_string().contains("Esta peça foi apagada. Tire-a do carrinho."), "{r}");
        sem_termo_tecnico(&r.to_string());
    }
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM venda"), 0);
    assert_eq!(contar(&l.b, "SELECT COUNT(*) FROM estoque_movimento"), movimentos, "nada sai do estoque");

    // Tirado o item (o que a tela faz), o resto do carrinho vende.
    e.itens.remove(0);
    let v = vendas::concluir(conn, disp, &l.u, &e).unwrap();
    assert_eq!(vendas::ficha(conn, &v).unwrap().total, "90,00");
    assert_eq!(estoque::saldo(conn, &l.peca).unwrap(), 2_000, "5 − 3");
}

#[test]
fn t094_r2_o_nome_que_o_carrinho_guardou_aparece_no_item_removido() {
    let l = loja();
    let removida = peca_sem_historia(&l, "Pastilha de freio", "80");
    tirar_do_banco(&l, &removida);
    let e = vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { descricao: "  Pastilha de freio ".into(), ..item(&removida, "1") }],
        tabela: 1,
        ..Default::default()
    };
    let c = vendas::calcular(&l.b.conn, &e).unwrap();
    assert_eq!((c.itens[0].descricao.as_str(), c.itens[0].apagada), ("Pastilha de freio", true));
    assert_eq!(c.total, "0,00", "um carrinho só com ela também calcula");
}

/// A garantia do orçamento é conferida pela posição da linha: a peça removida no começo do carrinho não a desloca.
#[test]
fn t094_r2_a_peca_removida_nao_desloca_a_garantia_do_orcamento() {
    let l = loja();
    let (conn, disp) = (&l.b.conn, &l.b.dispositivo);
    let mut f = produtos::ficha(conn, &l.peca).unwrap();
    f.desconto_maximo = "5".into();
    produtos::salvar(conn, disp, &l.u, &f).unwrap();
    let orcamento = vendas::VendaEntrada { itens: vec![item(&l.peca, "1")], tabela: 1, ..Default::default() };
    let o = vendas::salvar_orcamento(conn, disp, &l.u, "Caixa 1", &orcamento).unwrap();
    // O preço subiu depois do orçamento: vender a 30 só passa pela garantia dele, e só até a quantidade orçada.
    let mut f = produtos::ficha(conn, &l.peca).unwrap();
    f.precos[0].preco = "40".into();
    f.precos[0].lucro = String::new();
    produtos::salvar(conn, disp, &l.u, &f).unwrap();
    let removida = peca_sem_historia(&l, "Pastilha de freio", "80");
    tirar_do_banco(&l, &removida);

    let mut venda = vendas::orcamento_para_venda(conn, &o).unwrap();
    venda.itens.insert(0, item(&removida, "1"));
    let c = vendas::calcular(conn, &venda).unwrap();
    assert_eq!((c.itens[0].apagada, c.itens[1].erro.as_str()), (true, ""), "a garantia vale para a linha dela");
    assert_eq!(c.total, "30,00", "o preço do orçamento");
    venda.itens[1].quantidade = "2".into();
    let c = vendas::calcular(conn, &venda).unwrap();
    assert!(c.itens[1].erro.contains("O orçamento tem 1"), "a cota continua valendo: {:?}", c.itens[1].erro);
}

/// O caminho inteiro, pelos comandos das telas: o carrinho com uma peça provisória fica nos Rascunhos e a nota que a
/// criou é descartada. `varios`: a loja com mais de um computador, em que a peça é só desativada. Devolve o rascunho
/// aberto de novo (`id` e `carrinho`), a peça provisória e a peça válida.
fn carrinho_guardado_e_nota_descartada(varios: bool) -> (comum::Loja, Value, String, String) {
    let mut l = comum::Loja::nova(if varios { "t094-r2-varios" } else { "t094-r2-um" });
    l.executar("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '11444777000161')");
    let valida = l.peca("Lâmpada H4", "10,00", "30,00", "5");
    let nota = l.pasta.join("nota.xml");
    std::fs::write(&nota, include_str!("pki/xml/r13_venda.xml")).unwrap();
    let r = l.ok("compra_importar", json!({ "caminho": nota.display().to_string() }));
    let compra = r["compras"][0]["id"].as_str().unwrap().to_string();
    let provisoria = r["compras"][0]["itens"][0]["peca"]["id"].as_str().expect("a nota criou a peça").to_string();
    let carrinho = json!([
        { "produtoId": provisoria, "quantidade": "2", "preco": "100", "desconto": "" },
        { "produtoId": valida, "quantidade": "1", "preco": "", "desconto": "" }
    ]);
    let antes = l.ok("venda_calcular", json!({ "itens": carrinho, "tabela": 1 }));
    assert_eq!(antes["total"], "230,00", "{antes}");
    let t = l.ok(
        "trabalho_guardar",
        json!({ "id": "", "tipo": "venda", "titulo": "Carrinho", "estado": { "carrinho": carrinho } }),
    );
    if varios {
        l.executar("INSERT INTO sync_par (dispositivo, nome) VALUES ('caixa-2', 'Caixa 2')");
    }
    l.ok("compra_descartar", json!({ "id": compra }));
    let volta = l.ok("trabalho_abrir", json!({ "id": t["id"] }));
    assert_eq!(volta["estado"]["carrinho"], carrinho, "o carrinho guardado continua inteiro nos Rascunhos");
    (l, json!({ "id": t["id"], "carrinho": volta["estado"]["carrinho"] }), provisoria, valida)
}

/// A venda do carrinho guardado, como a tela a manda.
fn venda_do_rascunho(rascunho: &Value, itens: Value, valor: &str) -> Value {
    json!({ "itens": itens, "tabela": 1, "trabalhoId": rascunho["id"],
            "pagamentos": [{ "forma": "dinheiro", "valor": valor }] })
}

#[test]
fn t094_r2_carrinho_guardado_volta_depois_de_descartar_a_nota_que_criou_a_peca() {
    let (mut l, rascunho, provisoria, valida) = carrinho_guardado_e_nota_descartada(false);
    let carrinho = &rascunho["carrinho"];
    assert_eq!(l.numero(&format!("SELECT COUNT(*) FROM produto WHERE id = '{provisoria}'")), 0, "a limpeza a removeu");
    let c = l.ok("venda_calcular", json!({ "itens": carrinho, "tabela": 1 }));
    let itens = c["itens"].as_array().unwrap();
    assert_eq!(itens.len(), 2, "{c}");
    assert_eq!((&itens[0]["produtoId"], &itens[0]["apagada"]), (&json!(provisoria), &json!(true)), "{c}");
    assert_eq!((&itens[1]["produtoId"], &itens[1]["apagada"]), (&json!(valida), &json!(false)), "{c}");
    assert_eq!((&itens[1]["erro"], &c["total"]), (&json!(""), &json!("30,00")), "o total é só do item válido: {c}");

    l.abrir_caixa();
    let recusa = l.erro("venda_concluir", venda_do_rascunho(&rascunho, carrinho.clone(), "30"));
    assert!(recusa.contains("Esta peça foi apagada. Tire-a do carrinho."), "{recusa}");
    sem_termo_tecnico(&recusa);
    assert_eq!((l.numero("SELECT COUNT(*) FROM venda"), l.estoque(&valida)), (0, "5".to_string()));
    // A tela tira o item marcado e o carrinho segue.
    let v = l.ok("venda_concluir", venda_do_rascunho(&rascunho, json!([carrinho[1]]), "30"));
    assert_eq!((&v["total"], l.estoque(&valida)), (&json!("30,00"), "4".to_string()), "{v}");
}

/// Com mais de um computador a peça só é desativada: ela continua no banco, com nome e preço, e o carrinho guardado
/// volta e vende inteiro, como antes.
#[test]
fn t094_r2_com_varios_computadores_a_peca_fica_e_o_carrinho_volta_inteiro() {
    let (mut l, rascunho, provisoria, _) = carrinho_guardado_e_nota_descartada(true);
    let carrinho = &rascunho["carrinho"];
    assert_eq!(l.numero(&format!("SELECT ativo FROM produto WHERE id = '{provisoria}'")), 0, "só desativada");
    let c = l.ok("venda_calcular", json!({ "itens": carrinho, "tabela": 1 }));
    for i in c["itens"].as_array().unwrap() {
        assert_eq!((&i["apagada"], &i["erro"]), (&json!(false), &json!("")), "{c}");
    }
    assert_eq!(c["itens"][0]["descricao"], "ROLAMENTO RODA TRASEIRA 32206", "{c}");
    assert_eq!(c["total"], "230,00", "{c}");
    l.abrir_caixa();
    let v = l.ok("venda_concluir", venda_do_rascunho(&rascunho, carrinho.clone(), "230"));
    assert_eq!(v["total"], "230,00", "{v}");
}

/// O carrinho viaja entre os computadores e pode chegar antes da peça. Isso não é peça apagada: o item fica no
/// carrinho (a tela só tira o marcado), a venda espera, e tudo volta ao normal quando a peça chega. A que foi apagada
/// no outro computador vem marcada aqui também, mesmo com o registro de alterações já resumido (`compactar`).
#[test]
fn t094_r2_a_peca_que_ainda_nao_chegou_nao_sai_do_carrinho() {
    let l = loja();
    let nova = peca_sem_historia(&l, "Pastilha de freio", "80");
    let removida = peca_sem_historia(&l, "Correia", "50");
    tirar_do_banco(&l, &removida);
    let mut b = Banco::em_memoria().unwrap();
    let (tudo, _) = sync::alteracoes_desde(&l.b.conn, 0, 10_000).unwrap();
    let chave = json!([nova]).to_string();
    let da_nova = |a: &sync::Alteracao| a.tabela == "produto" && a.chave == chave;
    let (falta, chegou): (Vec<_>, Vec<_>) = tudo.into_iter().partition(da_nova);
    assert!(!falta.is_empty(), "a peça nova está na troca");
    sync::aplicar(&mut b.conn, &chegou).unwrap();
    sync::compactar(&b.conn).unwrap();
    let com_a_removida = vendas::VendaEntrada { itens: vec![item(&removida, "1")], tabela: 1, ..Default::default() };
    assert!(vendas::calcular(&b.conn, &com_a_removida).unwrap().itens[0].apagada, "apagada no outro computador");
    let e = vendas::VendaEntrada {
        itens: vec![item(&nova, "1"), item(&l.peca, "1")],
        tabela: 1,
        pagamentos: dinheiro("30"),
        ..Default::default()
    };
    let c = vendas::calcular(&b.conn, &e).expect("o carrinho abre mesmo assim");
    assert!(!c.itens[0].apagada, "sem a prova de que foi apagada, o item não sai do carrinho");
    assert!(c.itens[0].erro.contains("ainda não chegou"), "{}", c.itens[0].erro);
    sem_termo_tecnico(&c.itens[0].erro);
    sem_termo_tecnico(&c.itens[0].descricao);
    assert_eq!((c.itens[1].erro.as_str(), c.total.as_str()), ("", "30,00"));
    caixa::abrir(&b.conn, &b.dispositivo, &l.u, "Caixa 2", "0").unwrap();
    let r = vendas::concluir(&b.conn, &b.dispositivo, &l.u, &e).expect_err("a venda espera a peça");
    assert!(r.to_string().contains("ainda não chegou"), "{r}");

    sync::aplicar(&mut b.conn, &falta).unwrap();
    let c = vendas::calcular(&b.conn, &e).unwrap();
    assert_eq!((c.itens[0].descricao.as_str(), c.itens[0].erro.as_str()), ("Pastilha de freio", ""));
    assert_eq!(c.total, "110,00", "80 + 30");
}
