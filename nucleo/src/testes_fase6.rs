//! Fase 6 da dev.3.3 (finanças, comércio, backup e segurança): testes de
//! caracterização das decisões do Q-D (DP-16 a DP-24) e da preparação da 6.3.
//!
//! Três tipos de teste, com o tipo no nome:
//! - `*_retrato_*`: passa hoje e mostra o comportamento de hoje (é a evidência
//!   da decisão; quando a decisão mudar a regra, o retrato muda junto);
//! - `*_alvo_*`: `#[ignore]` com o motivo; é o comportamento de uma das
//!   alternativas (a recomendada) e falha hoje. Só sai do `#[ignore]` se o
//!   proprietário escolher essa alternativa;
//! - `e04_*`: lacunas do R-05 (§4 de `docs/R-05-criterios.md`,
//!   regra já aprovada) que ficam para a 6.3. Falham hoje pelo motivo certo.
//!
//! 0.9.19 (etapas 3 e 4 da Beta): o proprietário decidiu o Q-D em 24 e
//! 25/11/2026. Os retratos que a decisão mudou saíram; os alvos escolhidos e
//! as lacunas E04 (fechadas pelo R14) viraram testes da regra, sem `#[ignore]`.
//!
//! Nada aqui decide regra comercial. Só dados sintéticos, banco em memória
//! (ou numa pasta temporária própria).

use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::banco::Banco;
use crate::cheques::ChequesEntrada;
use crate::vendas::{self, ItemEntrada, PagamentoEntrada as Pg, VendaEntrada};
use crate::{caixa, cheques, comissoes, devolucoes, financeiro, pagar, pessoas, produtos, receber, usuarios};

// ---------------------------------------------------------------------------
// Apoio.
// ---------------------------------------------------------------------------

/// Os dois computadores da loja (o mesmo banco, como depois da troca de dados).
const A: &str = "disp-caixa-a";
const B: &str = "disp-caixa-b";

struct Loja {
    b: Banco,
    u: String,
    banco: String,
    peca: String,
    cliente: String,
}

/// Uma loja: Maria (usuária), a conta "Sicoob" com R$ 1.000, a peça "Bateria
/// 60Ah" (custo 150, preço 300, 10 no estoque) e o cliente "Oficina do Zé".
fn loja() -> Loja {
    let b = Banco::em_memoria().unwrap();
    let (c, d) = (&b.conn, &b.dispositivo);
    let u = usuarios::criar(c, d, "Maria", "12345678", true).unwrap().id;
    let banco = financeiro::salvar_conta(
        c,
        d,
        &u,
        &financeiro::ContaEntrada {
            nome: "Sicoob".into(),
            tipo: "banco".into(),
            saldo_inicial: "1.000".into(),
            ativo: true,
            ..Default::default()
        },
    )
    .unwrap();
    let mut f = produtos::ficha_nova(c).unwrap();
    f.nome = "Bateria 60Ah".into();
    f.custo = "150".into();
    f.estoque_inicial = "10".into();
    let peca = produtos::salvar(c, d, &u, &f).unwrap();
    let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
    cli.nome = "Oficina do Zé".into();
    let cliente = pessoas::salvar(c, d, &u, &cli).unwrap();
    Loja { b, u, banco, peca, cliente }
}

fn pg(forma: &str, valor: &str) -> Pg {
    Pg { forma: forma.into(), valor: valor.into(), ..Default::default() }
}

/// Uma venda de `q` baterias, no computador `disp`, com os pagamentos dados.
fn vender(l: &Loja, disp: &str, q: &str, pagamentos: Vec<Pg>, cheque: Option<&str>) -> String {
    let e = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: q.into(), ..Default::default() }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        pagamentos,
        cheques: ChequesEntrada {
            quantidade: 1,
            banco: "Itaú".into(),
            numero: cheque.unwrap_or("").into(),
            ..Default::default()
        },
        ..Default::default()
    };
    vendas::concluir(&l.b.conn, disp, &l.u, &e).unwrap()
}

fn sessao(c: &Connection, disp: &str) -> String {
    caixa::sessao_aberta(c, disp).unwrap().unwrap().id
}

fn esperado(c: &Connection, sessao_id: &str) -> String {
    caixa::resumo(c, sessao_id).unwrap().esperado
}

fn contar(c: &Connection, sql: &str, p: impl rusqlite::Params) -> i64 {
    c.query_row(sql, p, |l| l.get(0)).unwrap()
}

fn texto(c: &Connection, sql: &str, p: impl rusqlite::Params) -> String {
    c.query_row(sql, p, |l| l.get(0)).unwrap()
}

/// Põe um registro no estado da troca de dados pedido (`esperando` ou
/// `inconsistente`), como a conferência da troca faria (R-05).
fn plantar(c: &Connection, tabela: &str, id: &str, estado: &str) {
    c.execute(
        "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
         VALUES (?1, json_array(?2), 'pessoa', '[\"sumiu\"]', ?3, '2026-01-01T00:00:00Z', 'log')",
        params![tabela, id, estado],
    )
    .unwrap();
}

// ---------------------------------------------------------------------------
// DP-16 (E02, E04, 0915-L): cancelamentos entre caixas e cascatas.
// ---------------------------------------------------------------------------

/// DP-16 (decidida pelo proprietário em 25/11/2026, regra 14: proposta R-02/0915-L; R14): a venda foi feita no
/// caixa A, que continua aberto; o cancelamento é feito no computador B. A sessão do A nunca muda (o esperado de lá
/// continua R$ 400); os R$ 300 devolvidos saem da gaveta do B, ligados à venda, e o histórico diz onde. O retrato de
/// antes (a sessão do A perdia a venda e nada ficava no B) saiu com a decisão.
#[test]
fn dp16_r02_a_sessao_do_outro_caixa_nunca_muda() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "500").unwrap();
    let (sa, sb) = (sessao(c, A), sessao(c, B));
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    vendas::cancelar(c, B, &l.u, &v, "desistiu").unwrap();
    assert_eq!(esperado(c, &sa), "400,00", "a sessão do caixa A não muda");
    assert_eq!(esperado(c, &sb), "200,00", "os R$ 300 saem da gaveta do B");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM caixa_movimento WHERE origem_id = ?1", [&v]), 1);
    assert_eq!(contar(c, "SELECT cancelado_apos_fechar FROM venda WHERE id = ?1", [&v]), 1);
    let reg = texto(c, "SELECT detalhes FROM auditoria WHERE acao = 'venda.cancelar' AND entidade_id = ?1", [&v]);
    assert!(reg.contains("aberto em outro computador (Caixa A)") && reg.contains("Caixa B"), "{reg}");
    // O resumo do A conta a venda e diz que ela foi desfeita em outro computador (a tela mostra a linha).
    let r = caixa::resumo(c, &sa).unwrap();
    assert_eq!((r.vendas, r.canceladas, r.desfeitas_fora), (1, 0, 1));
    let tela = include_str!("../../app/qml/TelaCaixa.qml");
    assert!(tela.contains("\"Desfeitas depois do fechamento ou em outro computador (esta gaveta não muda)\", String(tela.r.desfeitasFora)"));
    // O mesmo cancelamento feito no próprio A: como sempre (a venda sai do A).
    let v2 = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    vendas::cancelar(c, A, &l.u, &v2, "desistiu").unwrap();
    assert_eq!(esperado(c, &sa), "400,00");
    assert_eq!(contar(c, "SELECT cancelado_apos_fechar FROM venda WHERE id = ?1", [&v2]), 0);
}

/// DP-16 / R14: o fechamento do A não muda quando o cancelamento feito no B (com o A aberto) chega pela troca de
/// dados: a linha da venda vem com a marca, e o A fecha com o dinheiro que tem na gaveta, sem sobra nem falta. O
/// retrato de antes (o fechamento do A passava a mostrar sobra de R$ 300) saiu com a decisão.
#[test]
fn dp16_fechamento_do_outro_caixa_nao_muda_com_o_cancelamento() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "500").unwrap();
    let sa = sessao(c, A);
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    vendas::cancelar(c, B, &l.u, &v, "desistiu").unwrap();
    caixa::fechar(c, A, &l.u, "400", "").unwrap();
    let r = caixa::resumo(c, &sa).unwrap();
    assert_eq!((r.esperado.as_str(), r.diferenca.as_str()), ("400,00", "0,00"), "o A fecha certo");
    assert_eq!(contar(c, "SELECT esperado FROM caixa_sessao WHERE id = ?1", [&sa]), 40_000);
}

/// DP-16 / R14 (proposta §6, item 2): o pagamento saiu da gaveta do caixa A (aberto); o estorno feito no B volta
/// na gaveta aberta do B (suprimento ligado ao pagamento), não no Caixa geral. A sangria continua tirando o dinheiro
/// do A. Sem gaveta aberta no B, volta ao Caixa geral. O retrato de antes (sempre o Caixa geral) saiu.
#[test]
fn dp16_estorno_de_pagamento_da_gaveta_de_outro_caixa_volta_aqui() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "100").unwrap();
    let (sa, sb) = (sessao(c, A), sessao(c, B));
    let pagar_da_gaveta = |valor: &str| {
        let conta = pagar::lancar(
            c,
            A,
            &l.u,
            &pagar::LancamentoEntrada {
                descricao: "Frete".into(),
                categoria_id: "cat-aluguel".into(),
                valor: valor.into(),
                ..Default::default()
            },
        )
        .unwrap()[0]
            .clone();
        pagar::pagar(
            c,
            A,
            &l.u,
            &pagar::PagamentoEntrada {
                conta_id: conta,
                valor: valor.into(),
                forma: "dinheiro".into(),
                origem: "gaveta".into(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let pago = pagar_da_gaveta("60");
    assert_eq!(esperado(c, &sa), "40,00");
    let geral = |c: &Connection| financeiro::saldo(c, "caixa-geral", "9999-12-31").unwrap();
    let antes = geral(c);
    pagar::estornar(c, B, &l.u, &pago, "lançado errado").unwrap();
    assert_eq!(esperado(c, &sb), "160,00", "o dinheiro volta na gaveta aberta do B");
    assert_eq!(geral(c), antes, "e não no Caixa geral");
    assert_eq!(esperado(c, &sa), "40,00", "a sangria do A continua");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM caixa_movimento WHERE origem_id = ?1", [&pago]), 1);
    // Sem gaveta aberta no B: Caixa geral.
    let pago2 = pagar_da_gaveta("20");
    caixa::fechar(c, B, &l.u, "160", "").unwrap();
    pagar::estornar(c, B, &l.u, &pago2, "lançado errado").unwrap();
    assert_eq!(geral(c) - antes, 2_000, "sem gaveta aberta no B, o Caixa geral");
}

/// R14: estornar no B um recebimento em dinheiro do caixa A (aberto): a sessão do A não muda; o dinheiro sai da
/// gaveta do B. Desfazer no B uma devolução em dinheiro feita no A: a sessão do A não muda; o dinheiro que o cliente
/// devolve entra na gaveta do B.
#[test]
fn r14_estorno_e_devolucao_desfeita_no_outro_computador() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "500").unwrap();
    let (sa, sb) = (sessao(c, A), sessao(c, B));
    vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let rec = receber::receber(
        c,
        A,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            valor: "100".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(esperado(c, &sa), "200,00");
    receber::estornar(c, B, &l.u, &rec, "recebido errado").unwrap();
    assert_eq!(esperado(c, &sa), "200,00", "a sessão do A não muda");
    assert_eq!(esperado(c, &sb), "400,00", "os R$ 100 saem da gaveta do B");
    assert_eq!(contar(c, "SELECT estornado_apos_fechar FROM recebimento WHERE id = ?1", [&rec]), 1);
    // Devolução em dinheiro feita no A, desfeita no B.
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let dev = devolucoes::devolver(
        c,
        A,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v.clone(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
            destino: "dinheiro".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(esperado(c, &sa), "200,00", "+300 da venda, −300 da devolução");
    devolucoes::desfazer(c, B, &l.u, &dev, "devolvido por engano").unwrap();
    assert_eq!(esperado(c, &sa), "200,00", "a sessão do A não muda");
    assert_eq!(esperado(c, &sb), "700,00", "os R$ 300 do cliente entram na gaveta do B");
    // B6 da revisão R2: o resumo do A conta as duas como desfeitas fora (recebimento e devolução).
    assert_eq!(caixa::resumo(c, &sa).unwrap().desfeitas_fora, 2);
}

/// R14 · M1 da revisão R2: a operação chegou pela troca antes da sessão (gaveta) dela. A sessão que não existe aqui só
/// pode ser de outro computador: nas 4 operações, a marca fica e o dinheiro é acertado na gaveta aberta deste
/// computador (antes, o dinheiro devolvido não ficava em gaveta nenhuma).
#[test]
fn r14_m1_gaveta_que_ainda_nao_chegou() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "1000").unwrap();
    let sb = sessao(c, B);
    let falta = "sessao-que-nao-chegou";
    // Venda.
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    c.execute("UPDATE venda SET sessao_id = ?2 WHERE id = ?1", params![v, falta]).unwrap();
    vendas::cancelar(c, B, &l.u, &v, "desistiu").unwrap();
    assert_eq!(contar(c, "SELECT cancelado_apos_fechar FROM venda WHERE id = ?1", [&v]), 1);
    assert_eq!(esperado(c, &sb), "700,00", "os R$ 300 saem da gaveta do B");
    // Recebimento.
    vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let rec = receber::receber(
        c,
        A,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            valor: "100".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        },
    )
    .unwrap();
    c.execute("UPDATE recebimento SET sessao_id = ?2 WHERE id = ?1", params![rec, falta]).unwrap();
    receber::estornar(c, B, &l.u, &rec, "recebido errado").unwrap();
    assert_eq!(contar(c, "SELECT estornado_apos_fechar FROM recebimento WHERE id = ?1", [&rec]), 1);
    assert_eq!(esperado(c, &sb), "600,00");
    // Devolução em dinheiro.
    let v2 = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    let item = devolucoes::da_venda(c, &v2).unwrap().itens[0].venda_item_id.clone();
    let dev = devolucoes::devolver(
        c,
        A,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v2.clone(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
            destino: "dinheiro".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    c.execute("UPDATE devolucao SET sessao_id = ?2 WHERE id = ?1", params![dev, falta]).unwrap();
    devolucoes::desfazer(c, B, &l.u, &dev, "devolvido por engano").unwrap();
    assert_eq!(contar(c, "SELECT desfeita_apos_fechar FROM devolucao WHERE id = ?1", [&dev]), 1);
    assert_eq!(esperado(c, &sb), "900,00", "os R$ 300 do cliente entram na gaveta do B");
    // Pagamento que saiu da gaveta.
    let conta = pagar::lancar(
        c,
        A,
        &l.u,
        &pagar::LancamentoEntrada {
            descricao: "Frete".into(),
            categoria_id: "cat-aluguel".into(),
            valor: "60".into(),
            ..Default::default()
        },
    )
    .unwrap()[0]
        .clone();
    let pago = pagar::pagar(
        c,
        A,
        &l.u,
        &pagar::PagamentoEntrada {
            conta_id: conta,
            valor: "60".into(),
            forma: "dinheiro".into(),
            origem: "gaveta".into(),
            ..Default::default()
        },
    )
    .unwrap();
    c.execute("UPDATE pagamento SET sessao_id = ?2 WHERE id = ?1", params![pago, falta]).unwrap();
    pagar::estornar(c, B, &l.u, &pago, "lançado errado").unwrap();
    assert_eq!(esperado(c, &sb), "960,00", "o pagamento estornado volta na gaveta do B");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM caixa_movimento WHERE origem_id = ?1", [&pago]), 1);
}

/// R14 · B6 da revisão R2: venda de um caixa aberto em outro computador, cancelada num computador sem caixa aberto: o
/// dinheiro sai do Caixa geral, ligado à venda; a sessão do outro não muda.
#[test]
fn r14_sem_gaveta_aqui_o_caixa_geral() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    let sa = sessao(c, A);
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    let geral = |c: &Connection| financeiro::saldo(c, "caixa-geral", "9999-12-31").unwrap();
    let antes = geral(c);
    vendas::cancelar(c, B, &l.u, &v, "desistiu").unwrap();
    assert_eq!(esperado(c, &sa), "400,00");
    assert_eq!(geral(c) - antes, -30_000);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id = ?1", [&v]), 1);
}

/// R14: a gaveta do B não tem dinheiro bastante para devolver ao cliente: o cancelamento é recusado e nada muda
/// (como a D-14). Com Pix, não há dinheiro a devolver por gaveta: cancela, e só a marca muda.
#[test]
fn r14_gaveta_sem_dinheiro_recusa_e_pix_nao_mexe_em_gaveta() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "100").unwrap();
    caixa::abrir(c, B, &l.u, "Caixa B", "50").unwrap();
    let (sa, sb) = (sessao(c, A), sessao(c, B));
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    let e = vendas::cancelar(c, B, &l.u, &v, "desistiu").unwrap_err().to_string();
    assert!(e.contains("Não dá para devolver R$ 300,00"), "{e}");
    let p = vender(&l, A, "1", vec![pg("pix", "300")], None);
    vendas::cancelar(c, B, &l.u, &p, "desistiu").unwrap();
    assert_eq!((esperado(c, &sa), esperado(c, &sb)), ("400,00".to_string(), "50,00".to_string()));
    assert_eq!(contar(c, "SELECT COUNT(*) FROM caixa_movimento WHERE origem_id = ?1", [&p]), 0);
}

/// DP-16 (0915-L, proposta §4 e §6 item 3; R14): filho esperando a troca recusa a cascata inteira, dizendo qual
/// registro espera; nada muda. O retrato de antes (a cascata cancelava o cheque que esperava) saiu com a decisão.
#[test]
fn dp16_0915l_cascata_recusa_filho_esperando() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000302"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v]);
    plantar(c, "cheque", &ch, "esperando");
    let e = vendas::cancelar(c, A, &l.u, &v, "desistiu").unwrap_err().to_string();
    assert!(e.contains("O cheque nº 000302 ainda espera a troca de dados"), "{e}");
    assert_eq!(texto(c, "SELECT situacao FROM venda WHERE id = ?1", [&v]), "concluida");
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
}

/// R14 (0915-L): os outros caminhos da cascata com filho esperando também recusam sem mudar nada: a parcela da
/// venda no cancelamento (a parcela é conferida antes do cheque, das encomendas e do estoque), o cheque do
/// recebimento no estorno e a parcela que a devolução abateria.
#[test]
fn r14_0915l_outros_caminhos_com_filho_esperando() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let parcela = texto(c, "SELECT id FROM conta_receber WHERE venda_id = ?1 LIMIT 1", [&v]);
    let estoque_antes = crate::estoque::saldo(c, &l.peca).unwrap();
    plantar(c, "conta_receber", &parcela, "esperando");
    let e = vendas::cancelar(c, A, &l.u, &v, "desistiu").unwrap_err().to_string();
    assert!(e.contains("A parcela 1/") && e.contains("ainda espera a troca de dados"), "{e}");
    venda_intacta(c, &v);
    assert_eq!(crate::estoque::saldo(c, &l.peca).unwrap(), estoque_antes, "o estoque não voltou");
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let e = devolucoes::devolver(
        c,
        A,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v.clone(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
            destino: "crediario".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("espera a troca de dados"), "{e}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM devolucao", []), 0);
    c.execute("DELETE FROM sync_referencia", []).unwrap();
    let rec = receber::receber(
        c,
        A,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            forma: "cheque".into(),
            cheques: ChequesEntrada { numero: "778".into(), ..Default::default() },
            ..Default::default()
        },
    )
    .unwrap();
    let ch = texto(c, "SELECT id FROM cheque WHERE recebimento_id = ?1", [&rec]);
    plantar(c, "cheque", &ch, "esperando");
    let e = receber::estornar(c, A, &l.u, &rec, "errado").unwrap_err().to_string();
    assert!(e.contains("espera a troca de dados"), "{e}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM recebimento WHERE id = ?1 AND estornado_em IS NULL", [&rec]), 1);
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
}

/// R14 (0915-L): o estorno da compra cancela as contas a pagar dela; com uma conta esperando a troca de dados, a
/// cascata inteira é recusada e nada muda (a compra continua lançada, as contas abertas, o estoque igual).
#[test]
fn r14_0915l_estorno_de_compra_com_conta_esperando() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    crate::config::gravar(c, "loja_cnpj", "11444777000161").unwrap();
    let compra = crate::compras::importar_xml(c, d, &l.u, crate::nfe_xml::EXEMPLO).unwrap();
    let f = crate::compras::ficha(c, &compra).unwrap();
    let itens = f
        .itens
        .iter()
        .map(|it| crate::compras::ItemEntrada {
            id: it.id.clone(),
            acao: "nova".into(),
            fator: "1".into(),
            ..Default::default()
        })
        .collect();
    crate::compras::atualizar(
        c,
        &crate::compras::CompraEntrada { id: compra.clone(), itens, gerar_pagar: true, ..Default::default() },
    )
    .unwrap();
    crate::compras::liberar_para_teste(c, d, &compra);
    let r = crate::compras::lancar(c, d, &l.u, &compra).unwrap();
    assert!(r.parcelas_pagar > 0, "a compra de exemplo tem duplicatas");
    let conta = texto(c, "SELECT id FROM conta_pagar WHERE compra_id = ?1 LIMIT 1", [&compra]);
    plantar(c, "conta_pagar", &conta, "esperando");
    let estoque = || contar(c, "SELECT COALESCE(SUM(quantidade), 0) FROM estoque_movimento", []);
    let antes = estoque();
    let e = crate::compras::estornar(c, d, &l.u, &compra, "nota errada").unwrap_err().to_string();
    assert!(e.contains("A conta a pagar") && e.contains("ainda espera a troca de dados"), "{e}");
    assert_eq!(texto(c, "SELECT situacao FROM compra WHERE id = ?1", [&compra]), "lancada");
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM conta_pagar WHERE compra_id = ?1 AND cancelado_em IS NULL", [&compra]),
        r.parcelas_pagar as i64
    );
    assert_eq!(estoque(), antes);
}

// --- E04 (R-05 §4, regra já aprovada): cascatas sobre filho INCONSISTENTE (fechadas com o R14, 0915-L) ---

/// O que não pode ter mudado quando a operação é recusada.
fn venda_intacta(c: &Connection, v: &str) {
    assert_eq!(texto(c, "SELECT situacao FROM venda WHERE id = ?1", [v]), "concluida");
}

/// E04 · o §4 do R-05 bloqueia "cancelar" cheque inconsistente; o
/// cancelamento da venda cancela o cheque dela sem conferir (`cheques::cancelar_de`).
#[test]
fn e04_cancelar_venda_com_cheque_inconsistente_e_recusado() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000303"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v]);
    plantar(c, "cheque", &ch, "inconsistente");
    let e = vendas::cancelar(c, A, &l.u, &v, "desistiu").unwrap_err().to_string();
    assert!(e.contains("inconsistente"), "{e}");
    venda_intacta(c, &v);
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
}

/// E04 · o §4 bloqueia `cancelar_conta` de parcela inconsistente; o
/// cancelamento da venda cancela as parcelas dela sem conferir
/// (`receber::cancelar_da_venda`).
#[test]
fn e04_cancelar_venda_com_parcela_inconsistente_e_recusado() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let parcela = texto(c, "SELECT id FROM conta_receber WHERE venda_id = ?1 LIMIT 1", [&v]);
    plantar(c, "conta_receber", &parcela, "inconsistente");
    let e = vendas::cancelar(c, A, &l.u, &v, "desistiu").unwrap_err().to_string();
    assert!(e.contains("inconsistente"), "{e}");
    venda_intacta(c, &v);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM conta_receber WHERE id = ?1 AND cancelado_em IS NULL", [&parcela]), 1);
}

/// E04 · o §4 bloqueia receber parcela inconsistente; o abatimento do
/// crediário na devolução paga a parcela sem conferir (`devolucoes::devolver`).
#[test]
fn e04_devolucao_que_abate_parcela_inconsistente_e_recusada() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let parcela = texto(c, "SELECT id FROM conta_receber WHERE venda_id = ?1 LIMIT 1", [&v]);
    plantar(c, "conta_receber", &parcela, "inconsistente");
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let e = devolucoes::devolver(
        c,
        A,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v.clone(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
            destino: "crediario".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap_err()
    .to_string();
    assert!(e.contains("inconsistente"), "{e}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM devolucao", []), 0);
}

/// E04 · o §4 bloqueia "cancelar" cheque inconsistente; o estorno do
/// recebimento cancela o cheque dele sem conferir (o estorno confere o
/// recebimento e as parcelas, não o cheque).
#[test]
fn e04_estornar_recebimento_com_cheque_inconsistente_e_recusado() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Caixa A", "0").unwrap();
    vender(&l, A, "1", vec![pg("crediario", "300")], None);
    let rec = receber::receber(
        c,
        A,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            forma: "cheque".into(),
            cheques: ChequesEntrada { numero: "777".into(), ..Default::default() },
            ..Default::default()
        },
    )
    .unwrap();
    let ch = texto(c, "SELECT id FROM cheque WHERE recebimento_id = ?1", [&rec]);
    plantar(c, "cheque", &ch, "inconsistente");
    let e = receber::estornar(c, A, &l.u, &rec, "errado").unwrap_err().to_string();
    assert!(e.contains("inconsistente"), "{e}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM recebimento WHERE id = ?1 AND estornado_em IS NULL", [&rec]), 1);
}

// ---------------------------------------------------------------------------
// DP-17 (E05, H14): orçamento vencido.
// ---------------------------------------------------------------------------

/// Um orçamento de 1 bateria (R$ 300) que venceu há 5 dias; depois a
/// bateria passou a custar R$ 400.
fn orcamento_vencido(l: &Loja, desconto_maximo: &str) -> String {
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.desconto_maximo = desconto_maximo.into();
    produtos::salvar(c, d, &l.u, &f).unwrap();
    let e = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        validade_dias: 10,
        ..Default::default()
    };
    let o = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &e).unwrap();
    c.execute("UPDATE venda SET validade = date('now', 'localtime', '-5 days') WHERE id = ?1", [&o]).unwrap();
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.precos[0].preco = "400,00".into();
    f.precos[0].lucro = String::new();
    produtos::salvar(c, d, &l.u, &f).unwrap();
    o
}

/// DP-17 (decidida pelo proprietário em 25/11/2026, regra 18: "manter os preços
/// originais do orçamento"; R18): o orçamento vencido vira venda pelos preços
/// dele (R$ 300), não pelos de hoje (R$ 400). A ficha diz "vencido" e a tela diz
/// que a venda mantém os preços do orçamento (antes prometia conferir os de hoje,
/// H14). O retrato virou regra definitiva.
#[test]
fn dp17_orcamento_vencido_vira_venda_pelos_precos_dele() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "");
    assert!(vendas::ficha(c, &o).unwrap().vencido);
    let carrinho = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        ..Default::default()
    };
    assert_eq!(vendas::calcular(c, &carrinho).unwrap().total, "400,00", "o preço de hoje");
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    assert_eq!(venda.itens[0].preco, "300,00", "o carrinho vem com o preço do orçamento");
    caixa::abrir(c, &l.b.dispositivo, &l.u, "Caixa 1", "0").unwrap();
    venda.pagamentos = vec![pg("pix", "300")];
    let v = vendas::concluir(c, &l.b.dispositivo, &l.u, &venda).unwrap();
    assert_eq!(vendas::ficha(c, &v).unwrap().total, "300,00");
    let tela = include_str!("../../app/qml/TelaVenda.qml");
    assert!(tela.contains("Este orçamento passou da validade. A venda mantém os preços do orçamento."));
    assert!(!tela.contains("os preços de hoje serão conferidos"), "a promessa antiga (H14) saiu");
}

/// R18 (consequência técnica da regra 18, `requirements.md` §2 da 007, corrigida pelo A1 da revisão): com desconto
/// máximo de 5% na peça, vender pelo preço do orçamento (R$ 300, hoje R$ 400) não esbarra no máximo: a venda do
/// orçamento vencido passa. Abaixo do preço do orçamento, vale o máximo de sempre, medido do preço de hoje: R$ 15 a
/// mais no item ou na venda inteira é recusado (o desconto não se empilha). Sem o orçamento (o mesmo carrinho
/// solto), os R$ 300 contam como desconto sobre os R$ 400 e são recusados. O retrato de antes (a venda do orçamento
/// vencido era recusada) saiu com a decisão.
#[test]
fn r18_desconto_maximo_conta_do_preco_do_orcamento() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    let erro = |v: &VendaEntrada| vendas::calcular(c, v).unwrap().itens[0].erro.clone();
    assert_eq!(erro(&venda), "", "o preço do orçamento não é desconto");
    venda.itens[0].desconto = "15".into();
    assert!(erro(&venda).contains("Desconto acima do máximo"), "{:?}", erro(&venda));
    let mut solto = venda.clone();
    solto.orcamento_id = String::new();
    solto.itens[0].desconto = String::new();
    assert!(erro(&solto).contains("Desconto acima do máximo"), "sem o orçamento, vale o preço de hoje");
    // Desconto na venda inteira (R4): também não passa do preço do orçamento.
    venda.itens[0].desconto = String::new();
    venda.desconto = "15".into();
    let calc = vendas::calcular(c, &venda).unwrap();
    assert!(calc.erro_desconto.contains("máximo"), "{:?}", calc.erro_desconto);
    venda.desconto = String::new();
    assert_eq!(vendas::calcular(c, &venda).unwrap().erro_desconto, "");
}

/// R18 · A1 da revisão: o orçamento feito no limite (R$ 285 = 5% abaixo da tabela de R$ 300) vende a R$ 285, mas
/// não aceita outros 5% por cima (R$ 270,75 é recusado). E um orçamento novo nunca parte do valor de outro: salvar como
/// orçamento o carrinho que veio do orçamento, com o preço mais baixo, é recusado (sem isso, orçamentos encadeados
/// baixariam o preço sem limite).
#[test]
fn r18_orcamento_no_limite_nao_empilha_nem_encadeia() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.desconto_maximo = "5".into();
    produtos::salvar(c, d, &l.u, &f).unwrap();
    let e = VendaEntrada {
        itens: vec![ItemEntrada {
            produto_id: l.peca.clone(),
            quantidade: "1".into(),
            preco: "285".into(),
            ..Default::default()
        }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        validade_dias: 10,
        ..Default::default()
    };
    let o = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &e).unwrap();
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    let erro = |v: &VendaEntrada| vendas::calcular(c, v).unwrap().itens[0].erro.clone();
    assert_eq!(erro(&venda), "", "pelo preço do orçamento");
    venda.itens[0].preco = "270,75".into();
    assert!(erro(&venda).contains("Desconto acima do máximo"), "{:?}", erro(&venda));
    let e = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &venda).unwrap_err().to_string();
    assert!(e.contains("Desconto acima do máximo"), "o orçamento encadeado é recusado: {e}");
}

/// R18 · A1 da revisão: um orçamento novo nunca parte de outro. O orçamento vencido (R$ 300; hoje R$ 400, máximo 5%)
/// vira venda pelo preço dele, mas salvar o mesmo carrinho como orçamento novo é recusado: sem isso, o preço antigo
/// ganharia validade nova a cada orçamento (o preço do orçamento só vale na venda que sai dele).
#[test]
fn r18_orcamento_novo_nao_renova_o_preco_de_outro() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let venda = vendas::orcamento_para_venda(c, &o).unwrap();
    assert_eq!(vendas::calcular(c, &venda).unwrap().itens[0].erro, "", "a venda sai pelo preço do orçamento");
    let e = vendas::salvar_orcamento(c, &l.b.dispositivo, &l.u, "Caixa 1", &venda).unwrap_err().to_string();
    assert!(e.contains("Desconto acima do máximo"), "o orçamento novo conta do preço de hoje: {e}");
    assert!(e.contains("Um orçamento novo usa o preço de hoje"), "a mensagem explica (B2 da revisão R2): {e}");
}

/// R18 · B4 da revisão R3 e B2 da R4: o orçamento novo recusado pelo desconto da venda inteira traz a explicação
/// quando o preço do carrinho (o do orçamento, R$ 300) difere do de hoje (R$ 310, máximo 5%): o item passa (3,2%),
/// a venda inteira com R$ 10 de desconto não (6,5%). Com o preço igual ao de hoje, a explicação não entra (só o
/// desconto alto demais).
#[test]
fn r18_orcamento_novo_explica_tambem_o_desconto_da_venda() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.desconto_maximo = "5".into();
    produtos::salvar(c, d, &l.u, &f).unwrap();
    let e = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        validade_dias: 10,
        ..Default::default()
    };
    let o = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &e).unwrap();
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    venda.desconto = "20".into();
    let erro = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &venda).unwrap_err().to_string();
    assert!(erro.contains("passa do máximo") && !erro.contains("Um orçamento novo"), "preço igual ao de hoje: {erro}");
    // B1 da revisão R5: um serviço avulso no carrinho (preço de tabela zero) não traz a explicação.
    let mut com_avulso = venda.clone();
    com_avulso.itens.push(ItemEntrada {
        descricao: "Mão de obra".into(),
        quantidade: "1".into(),
        preco: "100".into(),
        ..Default::default()
    });
    com_avulso.desconto = "40".into();
    let erro = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &com_avulso).unwrap_err().to_string();
    assert!(erro.contains("passa do máximo") && !erro.contains("Um orçamento novo"), "com avulso: {erro}");
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.precos[0].preco = "310,00".into();
    f.precos[0].lucro = String::new();
    produtos::salvar(c, d, &l.u, &f).unwrap();
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    venda.desconto = "10".into();
    let erro = vendas::salvar_orcamento(c, d, &l.u, "Caixa 1", &venda).unwrap_err().to_string();
    assert!(erro.contains("passa do máximo") && erro.contains("Um orçamento novo usa o preço de hoje"), "{erro}");
}

/// Decisão 7 do proprietário (25/11/2026, R18 (b)): o preço do orçamento vencido (R$ 300; hoje R$ 400; desconto máximo
/// 5%) vale só para o cliente do orçamento e até a quantidade orçada (1). A1/A2 da revisão R6: a cota conta toda linha
/// que só passa do máximo pela garantia, seja qual for o preço digitado (300,01, ou o preço de hoje com desconto no
/// item), e também pelo desconto da venda; só a linha que estoura a cota diz o que fazer (B5).
#[test]
fn d7_preco_do_orcamento_so_para_o_cliente_e_a_quantidade() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let erro =
        |v: &VendaEntrada| vendas::calcular(c, v).unwrap().itens.iter().map(|i| i.erro.clone()).collect::<Vec<_>>();
    let base = vendas::orcamento_para_venda(c, &o).unwrap();
    assert_eq!(erro(&base), vec![String::new()], "o mesmo cliente, a mesma quantidade");
    let mut outro = base.clone();
    outro.cliente_id = String::new();
    let e = erro(&outro);
    assert!(e[0].contains("O preço do orçamento vale só para Oficina do Zé") && e[0].contains("R$ 400,00"), "{e:?}");
    let linha = |q: &str, preco: &str, desconto: &str| ItemEntrada {
        produto_id: l.peca.clone(),
        quantidade: q.into(),
        preco: preco.into(),
        desconto: desconto.into(),
        ..Default::default()
    };
    // Mais do que o orçado, em qualquer forma de chegar ao preço do orçamento: recusa.
    for (q, preco, desconto) in [("10", "300", ""), ("10", "300,01", ""), ("10", "400", "25%")] {
        let mut v = base.clone();
        v.itens = vec![linha(q, preco, desconto)];
        let e = erro(&v);
        assert!(e[0].contains("O orçamento tem 1 UN pelo preço dele"), "{q} a {preco} {desconto}: {e:?}");
    }
    // O caminho que a mensagem manda: 1 pelo orçamento e o resto pelo preço de hoje (com o desconto máximo).
    let mut dividido = base.clone();
    dividido.itens.push(linha("9", "400", "5%"));
    assert_eq!(erro(&dividido), vec![String::new(), String::new()], "o resto pelo preço de hoje, em outra linha");
    // O resto com desconto além do máximo não entra na garantia (a cota já foi): só a segunda linha recusa.
    let mut contorno = base.clone();
    contorno.itens.push(linha("9", "400", "25%"));
    let e = erro(&contorno);
    assert!(e[0].is_empty() && e[1].contains("O orçamento tem 1 UN"), "{e:?}");
    // Pelo desconto da venda inteira: 10 un. a 400 com 25% na venda passa do máximo (a cota é 1).
    let mut pela_venda = base.clone();
    pela_venda.itens = vec![linha("10", "400", "")];
    pela_venda.desconto = "25%".into();
    let calc = vendas::calcular(c, &pela_venda).unwrap();
    assert!(calc.erro_desconto.contains("passa do máximo"), "{}", calc.erro_desconto);
    // Controle: 1 un. com 25% na venda é o orçamento (cabe na cota).
    let mut uma = base.clone();
    uma.itens = vec![linha("1", "400", "")];
    uma.desconto = "25%".into();
    assert_eq!(vendas::calcular(c, &uma).unwrap().erro_desconto, "", "1 un. com o líquido do orçamento");
}

/// B5 da revisão R6: peça sem desconto máximo: a garantia não protege nada (qualquer preço já passa), então o preço
/// do orçamento não é recusado para outro cliente nem acima da quantidade.
#[test]
fn d7_sem_desconto_maximo_nada_a_recusar() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "");
    let mut v = vendas::orcamento_para_venda(c, &o).unwrap();
    v.cliente_id = String::new();
    v.itens[0].quantidade = "10".into();
    let e: Vec<String> = vendas::calcular(c, &v).unwrap().itens.iter().map(|i| i.erro.clone()).collect();
    assert_eq!(e, vec![String::new()]);
}

/// R18: o preço de hoje (R$ 250) ficou menor que o do orçamento (R$ 300). Vender
/// pelo preço de hoje não é desconto: a referência é o menor dos dois. Abaixo
/// dele, o desconto máximo (5%) continua valendo (R$ 230 = 8% recusa).
#[test]
fn r18_preco_de_hoje_menor_vale_o_de_hoje() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let mut f = produtos::ficha(c, &l.peca).unwrap();
    f.precos[0].preco = "250,00".into();
    f.precos[0].lucro = String::new();
    produtos::salvar(c, &l.b.dispositivo, &l.u, &f).unwrap();
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    let erro = |v: &VendaEntrada| vendas::calcular(c, v).unwrap().itens[0].erro.clone();
    venda.itens[0].preco = "250".into();
    assert_eq!(erro(&venda), "", "o preço de hoje não é desconto");
    venda.itens[0].preco = "230".into();
    assert!(erro(&venda).contains("Desconto acima do máximo"), "{:?}", erro(&venda));
}

/// R18: o preço do orçamento só serve de referência enquanto ele está aberto. Já
/// vendido, outra venda que aponte para ele volta ao preço de hoje (e a própria
/// conclusão recusa o orçamento que não está aberto).
#[test]
fn r18_orcamento_vendido_nao_serve_de_referencia() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    caixa::abrir(c, &l.b.dispositivo, &l.u, "Caixa 1", "0").unwrap();
    venda.pagamentos = vec![pg("pix", "300")];
    vendas::concluir(c, &l.b.dispositivo, &l.u, &venda).unwrap();
    let calc = vendas::calcular(c, &venda).unwrap();
    assert!(calc.itens[0].erro.contains("Desconto acima do máximo"), "{:?}", calc.itens[0].erro);
}

// ---------------------------------------------------------------------------
// DP-18 (E08): desfazer devolução de cheque.
// ---------------------------------------------------------------------------

/// Venda em cheque de R$ 300, depositado no Sicoob e devolvido pelo banco,
/// com a dívida lançada no Receber. Devolve o id do cheque.
fn cheque_devolvido(l: &Loja) -> String {
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = vender(l, d, "1", vec![pg("cheque", "300")], Some("000401"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v]);
    cheques::depositar(c, d, &l.u, &ch, &l.banco).unwrap();
    cheques::devolver(c, d, &l.u, &ch, "Sem fundos", true).unwrap();
    ch
}

/// DP-18 (decidida pelo proprietário em 25/11/2026, regra 19: "só o gerente
/// desfaz, com registro"). O cheque volta a depositado, a saída da conta é
/// estornada, a dívida lançada sai (sem pagamento) e o fluxo (E01) fica só com
/// o depósito. O estorno do movimento continua mandando "desfazer na lista de
/// cheques", que agora desfaz. O retrato de antes ("a devolução não tem volta")
/// saiu com a decisão. A permissão está em `r19_so_o_gerente_desfaz_a_devolucao`.
#[test]
fn dp18_gerente_desfaz_a_devolucao_do_cheque() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let ch = cheque_devolvido(&l);
    let mov = texto(c, "SELECT id FROM movimento_conta WHERE origem_id = ?1 AND tipo = 'cheque_devolvido'", [&ch]);
    let e = financeiro::estornar_movimento(c, d, &l.u, &mov, "devolvido por engano").unwrap_err().to_string();
    assert!(e.contains("desfaça na lista de cheques"), "{e}");
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "depositado");
    assert_eq!(texto(c, "SELECT conta_loja_id FROM cheque WHERE id = ?1", [&ch]), l.banco);
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 130_000);
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "0,00");
    let f = financeiro::fluxo(c, "", "", 30).unwrap();
    assert_eq!((f.entradas.as_str(), f.saidas.as_str()), ("300,00", "0,00"));
    // O registro: o depósito, a devolução e a devolução desfeita (um registro com o que foi desfeito; o alvo de
    // antes contava 4). A dívida cancelada tem o registro dela no Receber, com o motivo.
    assert_eq!(contar(c, "SELECT COUNT(*) FROM auditoria WHERE entidade_id = ?1 AND acao LIKE 'cheque.%'", [&ch]), 3);
    assert_eq!(
        contar(
            c,
            "SELECT COUNT(*) FROM conta_receber WHERE motivo_cancelamento = 'Devolução do cheque nº 000401 desfeita'",
            []
        ),
        1
    );
    assert_eq!(contar(c, "SELECT COUNT(*) FROM auditoria WHERE acao = 'receber.cancelar'", []), 1);
    let reg =
        texto(c, "SELECT detalhes FROM auditoria WHERE entidade_id = ?1 AND acao = 'cheque.desfazer_devolucao'", [&ch]);
    assert!(
        reg.contains("Devolução do cheque nº 000401 desfeita")
            && reg.contains("A dívida de R$ 300,00 no Receber foi cancelada")
            && reg.contains("Os R$ 300,00 voltaram para a conta"),
        "{reg}"
    );
    // Desfeita a devolução, o cheque segue o caminho normal: desfazer de novo tira o depósito.
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 100_000);
}

/// R19: o cheque devolvido em carteira (sem depósito) volta para a carteira, e a
/// dívida lançada na devolução sai. Sem dívida lançada na devolução, nenhuma
/// outra dívida do cliente é tocada, nem a de mesma descrição lançada à mão antes.
#[test]
fn r19_devolvido_em_carteira_e_so_a_divida_da_devolucao() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000402"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v]);
    cheques::devolver(c, d, &l.u, &ch, "Sem fundos", true).unwrap();
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "300,00");
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "0,00");
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 100_000, "nenhum movimento na conta");
    // A dívida "igual", lançada à mão uma hora antes, e a devolução sem dívida.
    receber::lancar(
        c,
        d,
        &l.u,
        &receber::LancamentoEntrada {
            cliente_id: l.cliente.clone(),
            descricao: "Cheque nº 000402 devolvido".into(),
            valor: "300".into(),
            parcelas: 1,
            primeiro_vencimento: String::new(),
        },
    )
    .unwrap();
    c.execute(
        "UPDATE conta_receber SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 hour') WHERE cancelado_em IS NULL",
        [],
    )
    .unwrap();
    cheques::devolver(c, d, &l.u, &ch, "Sem fundos", false).unwrap();
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "carteira");
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "300,00", "a dívida lançada à mão fica");
}

/// R19 · B3 da revisão: o ciclo devolver → desfazer → devolver → desfazer deixa tudo como antes da primeira devolução
/// (o depósito de pé, nenhuma saída de cheque devolvido e nenhuma dívida em aberto).
#[test]
fn r19_ciclo_devolver_e_desfazer_duas_vezes() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let ch = cheque_devolvido(&l);
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    cheques::devolver(c, d, &l.u, &ch, "Sem fundos de novo", true).unwrap();
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "300,00");
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "depositado");
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 130_000);
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "0,00");
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id = ?1 AND tipo = 'cheque_devolvido' AND estornado_em IS NULL", [&ch]),
        0
    );
}

/// R19 · B1 da revisão: dois cheques do mesmo cliente, com o mesmo número e o mesmo valor, devolvidos no mesmo
/// instante (um com dívida e o outro sem): o Rustinho não sabe de qual cheque é a dívida, então não desfaz nenhum dos
/// dois e diz o que fazer. Nada muda.
#[test]
fn r19_cheques_gemeos_devolvidos_juntos_recusa() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v1 = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000999"));
    let v2 = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000999"));
    let ch1 = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v1]);
    let ch2 = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v2]);
    cheques::devolver(c, d, &l.u, &ch1, "Sem fundos", true).unwrap();
    cheques::devolver(c, d, &l.u, &ch2, "Sem fundos", false).unwrap();
    c.execute(
        "UPDATE cheque SET situacao_em = (SELECT situacao_em FROM cheque WHERE id = ?1) WHERE id = ?2",
        [&ch1, &ch2],
    )
    .unwrap();
    for ch in [&ch2, &ch1] {
        let e = cheques::desfazer(c, d, &l.u, ch).unwrap_err().to_string();
        assert!(e.contains("não sabe qual") && e.contains("Cancele no Receber"), "{e}");
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [ch]), "devolvido");
    }
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "300,00", "a dívida do primeiro fica");
    // B3 da revisão R2: cancelada a dívida à mão, como a mensagem manda, os dois desfazem (não fica preso).
    let divida = texto(c, "SELECT id FROM conta_receber WHERE descricao = 'Cheque nº 000999 devolvido'", []);
    receber::cancelar_conta(c, d, &l.u, &divida, "dívida do cheque gêmeo").unwrap();
    for ch in [&ch2, &ch1] {
        cheques::desfazer(c, d, &l.u, ch).unwrap();
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [ch]), "carteira");
    }
}

/// R19 · B3 da revisão R2: dois cheques iguais devolvidos juntos, nenhum com dívida: não há o que confundir, e os
/// dois desfazem.
#[test]
fn r19_cheques_gemeos_sem_divida_desfazem() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v1 = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000998"));
    let v2 = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000998"));
    let ch1 = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v1]);
    let ch2 = texto(c, "SELECT id FROM cheque WHERE venda_id = ?1", [&v2]);
    cheques::devolver(c, d, &l.u, &ch1, "Sem fundos", false).unwrap();
    cheques::devolver(c, d, &l.u, &ch2, "Sem fundos", false).unwrap();
    c.execute(
        "UPDATE cheque SET situacao_em = (SELECT situacao_em FROM cheque WHERE id = ?1) WHERE id = ?2",
        [&ch1, &ch2],
    )
    .unwrap();
    for ch in [&ch1, &ch2] {
        cheques::desfazer(c, d, &l.u, ch).unwrap();
    }
}

/// R19: a dívida da devolução já tem pagamento: nada é desfeito, e a mensagem diz
/// o que fazer antes (estornar o recebimento).
#[test]
fn r19_divida_paga_recusa_desfazer_a_devolucao() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let ch = cheque_devolvido(&l);
    let pagar = receber::ReceberEntrada {
        cliente_id: l.cliente.clone(),
        valor: "100".into(),
        forma: "dinheiro".into(),
        ..Default::default()
    };
    receber::receber(c, d, &l.u, &pagar).unwrap();
    let e = cheques::desfazer(c, d, &l.u, &ch).unwrap_err().to_string();
    assert!(e.contains("já tem pagamento") && e.contains("Estorne o recebimento antes"), "{e}");
    assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id = ?1", [&ch]), "devolvido");
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 100_000, "1.000 + 300 − 300");
    assert_eq!(receber::situacao(c, &l.cliente).unwrap().em_aberto, "200,00");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM auditoria WHERE acao = 'cheque.desfazer_devolucao'", []), 0);
}

// ---------------------------------------------------------------------------
// Pelo serviço (as permissões de verdade): DP-19, DP-20, DP-23.
// ---------------------------------------------------------------------------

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

/// A loja pelo serviço: Ana (gerente), uma peça que acabou e tem mínimo 2
/// (entra na lista de compra), uma parada no estoque e uma compra lançada de
/// um fornecedor. Depois entra Bia, que não é gerente. Devolve o serviço e
/// o id da Bia.
fn loja_com_bia() -> (crate::Servico, String) {
    let mut s = crate::Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    for (nome, estoque, minimo) in [("Filtro de óleo", "0", "2"), ("Lâmpada H4", "5", "")] {
        let mut f = ok(&mut s, "produto_novo", json!({}));
        f["nome"] = json!(nome);
        f["custo"] = json!("150");
        f["estoqueInicial"] = json!(estoque);
        f["estoqueMinimo"] = json!(minimo);
        ok(&mut s, "produto_salvar", f);
    }
    let mut f = ok(&mut s, "pessoa_nova", json!({ "papel": "fornecedor" }));
    f["nome"] = json!("Distribuidora Sul");
    let forn = ok(&mut s, "pessoa_salvar", f)["id"].as_str().unwrap().to_string();
    let c = &s.banco_para_teste().conn;
    c.execute(
        "INSERT INTO compra (id, fornecedor_id, total, situacao, lancada_em, criado_em, dispositivo)
         VALUES ('compra-dp19', ?1, 123400, 'lancada', ?2, ?2, 'disp')",
        params![forn, crate::tempo::agora()],
    )
    .unwrap();
    let bia = usuarios::criar(c, "disp", "Bia", "12345678", true).unwrap().id;
    ok(&mut s, "caixa_abrir", json!({ "valor": "100" }));
    ok(&mut s, "entrar", json!({ "id": bia, "senha": "12345678" }));
    (s, bia)
}

/// DP-19 (decidida pelo proprietário em 25/11/2026: "aplicar a D-09"; regra 20): quem
/// não vê os resultados não recebe custo na lista do que comprar nem na impressa, nem o
/// total comprado. O retrato do comportamento de antes saiu com a decisão.
#[test]
fn dp19_alvo_d09_tambem_na_lista_de_compra_e_no_painel() {
    let (mut s, _bia) = loja_com_bia();
    let sug = ok(&mut s, "estoque_sugestao", json!({ "texto": "" }));
    assert_eq!((sug["itens"][0]["custo"].as_str(), sug["custoTotal"].as_str()), (Some(""), Some("")));
    assert_eq!(sug["itens"][0]["custoTotal"], "", "{sug}");
    assert_eq!(sug["resultados"], false, "a tela mostra \"só o gerente\" (M3 da revisão)");
    let html =
        ok(&mut s, "impressao", json!({ "tipo": "lista_compra", "id": "" }))["html"].as_str().unwrap().to_string();
    assert!(!html.contains("150,00") && !html.contains("300,00"), "{html}");
    let painel = ok(&mut s, "painel_fornecedores", json!({ "dias": 30 }));
    assert_eq!((&painel["total"], &painel["resultados"]), (&json!(""), &json!(false)), "{painel}");
    assert!(painel["itens"].as_array().unwrap().iter().all(|i| i["total"] == ""), "B1 da revisão: {painel}");
    // Controle (B1 da revisão): o gerente continua vendo o custo nas três.
    let ana: String =
        s.banco_para_teste().conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    let sug = ok(&mut s, "estoque_sugestao", json!({ "texto": "" }));
    assert_eq!((sug["custoTotal"].as_str(), sug["resultados"].as_bool()), (Some("300,00"), Some(true)), "{sug}");
    let html =
        ok(&mut s, "impressao", json!({ "tipo": "lista_compra", "id": "" }))["html"].as_str().unwrap().to_string();
    assert!(html.contains("300,00"), "{html}");
    let painel = ok(&mut s, "painel_fornecedores", json!({ "dias": 30 }));
    assert_eq!((&painel["total"], &painel["resultados"]), (&json!("1.234,00"), &json!(true)), "{painel}");
    assert!(painel["itens"].as_array().unwrap().iter().all(|i| i["total"] != ""), "{painel}");
}

/// DP-20 e DP-24 (decididas pelo proprietário em 25/11/2026). DP-20 → regra 21,
/// conferência tradicional: quem não é gerente vê o dinheiro esperado na gaveta
/// antes de contar. DP-24 → OLHO-1: o olho do sigilo chega à tela do Caixa (o saldo
/// e os totais ficam discretos com o olho fechado), só na tela, sem mudar o que o
/// núcleo manda. O retrato de antes ("o Caixa fica fora do sigilo") saiu com a
/// decisão.
#[test]
fn dp20_dp24_esperado_a_vista_e_caixa_sob_o_olho() {
    let (mut s, _bia) = loja_com_bia();
    let e = ok(&mut s, "caixa_estado", json!({}));
    assert_eq!(
        e["resumo"]["esperado"], "100,00",
        "o esperado vai para a tela antes de contar, com o olho fechado ou aberto"
    );
    let tela = include_str!("../../app/qml/TelaCaixa.qml");
    assert!(tela.contains("titulo: \"Dinheiro na gaveta\""));
    assert!(tela.contains("\"R$ \" + Tema.valor(tela.r.esperado)"), "o esperado no resumo, sob o olho");
    assert!(tela.contains("sensivel: true"), "o Caixa tem o botão do olho");
    // R21: no diálogo de fechar, o esperado aparece antes da contagem e sem o olho.
    assert!(tela.contains("\"Esperado na gaveta: R$ \" + tela.r.esperado"), "o esperado no fechamento, fora do olho");
    assert!(tela.contains("Conte o dinheiro da gaveta e digite o total. O Rustinho mostra a diferença"));
}

/// R8 (D-AUD-8, decidida pelo proprietário em 25/11/2026, regra 8): o Enter não conclui sem querer.
/// (1) Fechar o caixa pede confirmação: a prévia mostra o contado, o esperado e a diferença, os mesmos que o
/// fechamento grava, e não fecha nada. (2) Nos campos de valor do Receber da venda e no "Dinheiro contado", o Enter
/// passa ao campo seguinte. (3) A pergunta de perigo não abre com o foco no botão de confirmar.
#[test]
fn r8_previa_do_fechamento_e_o_enter_que_nao_conclui() {
    let (mut s, _bia) = loja_com_bia();
    let p = ok(&mut s, "caixa_fechar_previa", json!({ "valor": "130" }));
    assert_eq!(
        (p["contado"].as_str(), p["esperado"].as_str(), p["diferenca"].as_str(), p["diferencaCentavos"].as_i64()),
        (Some("130,00"), Some("100,00"), Some("30,00"), Some(3000)),
        "{p}"
    );
    assert_eq!(ok(&mut s, "caixa_estado", json!({}))["aberto"], true, "a prévia não fecha o caixa");
    let r = chamar(&mut s, "caixa_fechar_previa", json!({ "valor": "" }));
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("contado")), "{r}");
    let f = ok(&mut s, "caixa_fechar", json!({ "valor": "130", "motivo": "" }));
    assert_eq!((&f["diferenca"], &f["diferencaCentavos"]), (&p["diferenca"], &p["diferencaCentavos"]), "{f}");
    // As telas: o Enter passa ao campo seguinte; fechar pede a prévia; a pergunta de perigo não confirma com o Enter.
    let vender = include_str!("../../app/qml/TelaVender.qml");
    assert!(!vender.contains("onConfirmado: botaoConcluir.clicked()"), "o Enter num valor ainda conclui a venda");
    assert!(
        vender.contains("onConfirmado: receber.seguinte(valor)")
            && vender.contains("onConfirmado: receber.seguinte(campoVale)")
    );
    let caixa = include_str!("../../app/qml/TelaCaixa.qml");
    assert!(caixa.contains("onConfirmado: obs.focar()") && caixa.contains("Api.chamar(\"caixa_fechar_previa\""));
    let dialogo = include_str!("../../app/qml/Dialogo.qml");
    assert!(
        dialogo.contains("perguntaDePerigo: tipoConfirmar === \"perigo\" || tipoConfirmar === \"perigoSuave\"")
            && dialogo.contains("else if (dialogo.enterConfirma && !dialogo.perguntaDePerigo)"),
        "a pergunta de perigo confirma com o Enter"
    );
}

/// A recusa que pede a senha do gerente, com o nome do que é dele na mensagem.
fn so_o_gerente(r: &Value, o_que: &str) {
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("gerente")), "{r}");
    assert!(r["erro"].as_str().unwrap_or_default().contains(o_que), "{o_que}: {r}");
}

fn liberar(s: &mut crate::Servico, comando: &str, dados: &Value) {
    ok(s, "gerente_liberar", json!({ "senha": "12345678", "comando": comando, "dados": dados }));
}

/// R19 (DP-18): desfazer a devolução de um cheque é sempre do gerente, mesmo com
/// "estornar" liberado para todos na pílula Gerente; com a senha dele, desfaz. O
/// controle: com "estornar" livre, a caixa ainda desfaz um depósito sem senha.
#[test]
fn r19_so_o_gerente_desfaz_a_devolucao() {
    let (mut s, _bia) = loja_com_bia();
    let (devolvido, depositado) = {
        let b = s.banco_para_teste();
        let (c, disp) = (&b.conn, b.dispositivo.clone());
        let ana: String = c.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
        // "cheque_devolucao" na lista dos livres (uma configuração adulterada ou vinda de fora): nem assim. 010 (T020):
        // na Beta a configuração nem é lida; "estornar" e "financeiro" ficam livres pelo item `livres` assinado.
        crate::config::gravar(c, "gerente_livres", "estornar,financeiro,cheque_devolucao").unwrap();
        {
            use crate::troca::protocolo4::{acao, guardado, registro_plano::Livres};
            let raiz = guardado::raiz(c).unwrap().unwrap();
            let ac = acao::abrir(c, "12345678", acao::Quem::SoDoUsuario(&ana)).unwrap();
            let estado = guardado::contas(c, &raiz).unwrap();
            let item = Livres::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &raiz.loja_id,
                2,
                vec!["estornar".into(), "financeiro".into()],
                "2026-12-03T12:00:00Z",
            );
            guardado::aplicar_livres(c, &raiz, &estado, std::slice::from_ref(&item)).unwrap();
        }
        let conta = financeiro::salvar_conta(
            c,
            &disp,
            &ana,
            &financeiro::ContaEntrada {
                nome: "Sicoob".into(),
                tipo: "banco".into(),
                ativo: true,
                ..Default::default()
            },
        )
        .unwrap();
        let mut cli = pessoas::ficha_nova(c, "cliente").unwrap();
        cli.nome = "Oficina do Zé".into();
        let cliente = pessoas::salvar(c, &disp, &ana, &cli).unwrap();
        let mut ids = vec![];
        for (id, numero) in [("ch-r19-a", "000501"), ("ch-r19-b", "000502")] {
            c.execute(
                "INSERT INTO cheque (id, cliente_id, numero, valor, bom_para, criado_em, dispositivo)
                 VALUES (?1, ?2, ?3, 30000, date('now'), ?4, ?5)",
                params![id, cliente, numero, crate::tempo::agora(), disp],
            )
            .unwrap();
            cheques::depositar(c, &disp, &ana, id, &conta).unwrap();
            ids.push(id.to_string());
        }
        cheques::devolver(c, &disp, &ana, &ids[0], "Sem fundos", true).unwrap();
        (ids[0].clone(), ids[1].clone())
    };
    let situacao = |s: &mut crate::Servico, id: &str| -> String {
        s.banco_para_teste().conn.query_row("SELECT situacao FROM cheque WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    };
    let r = chamar(&mut s, "cheque_desfazer", json!({ "id": devolvido }));
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("gerente")), "{r}");
    assert!(r["erro"].as_str().unwrap().contains("desfazer a devolução de um cheque"), "{r}");
    assert_eq!(situacao(&mut s, &devolvido), "devolvido", "nada mudou");
    // Controle: "estornar" está livre, e desfazer o depósito não pede a senha.
    ok(&mut s, "cheque_desfazer", json!({ "id": depositado }));
    assert_eq!(situacao(&mut s, &depositado), "carteira");
    // Com a senha do gerente, desfaz, e a liberação fica no registro.
    liberar(&mut s, "cheque_desfazer", &json!({ "id": devolvido }));
    ok(&mut s, "cheque_desfazer", json!({ "id": devolvido }));
    assert_eq!(situacao(&mut s, &devolvido), "depositado");
    let c = &s.banco_para_teste().conn;
    let lib = texto(c, "SELECT detalhes FROM auditoria WHERE acao = 'gerente.liberar' ORDER BY rowid DESC LIMIT 1", []);
    assert!(lib.contains("desfazer o depósito, o repasse ou a devolução de um cheque"), "{lib}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM auditoria WHERE acao = 'cheque.desfazer_devolucao'", []), 1);
}

/// DP-23 (decidida pelo proprietário em 25/11/2026, regra 24: "só o gerente, com
/// registro"; E15, G5, PEND-31): mudar o limite de crédito do cliente, criar uma
/// unidade fracionada e mudar o CSOSN da peça pedem a senha do gerente; com ela, a
/// mudança passa e fica no registro do cadastro. Salvar o cadastro sem mexer nisso
/// continua livre. O retrato de antes (a Bia mudava tudo sem o gerente) saiu com a
/// decisão.
#[test]
fn dp23_sensiveis_so_com_o_gerente_e_com_registro() {
    let (mut s, _bia) = loja_com_bia();

    // Limite de crédito. O cliente novo sem limite é livre; com limite, é do gerente.
    let mut f = ok(&mut s, "pessoa_nova", json!({ "papel": "cliente" }));
    f["nome"] = json!("Oficina do Zé");
    let mut com_limite = f.clone();
    com_limite["limiteCredito"] = json!("300");
    so_o_gerente(&chamar(&mut s, "pessoa_salvar", com_limite), "limite de crédito");
    let cli = ok(&mut s, "pessoa_salvar", f)["id"].as_str().unwrap().to_string();
    let mut f = ok(&mut s, "pessoa_abrir", json!({ "id": cli }));
    f["limiteCredito"] = json!("500");
    so_o_gerente(&chamar(&mut s, "pessoa_salvar", f.clone()), "limite de crédito");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM pessoa WHERE id = ?1 AND limite_credito IS NOT NULL", [&cli]), 0);
    liberar(&mut s, "pessoa_salvar", &f);
    ok(&mut s, "pessoa_salvar", f);
    let c = &s.banco_para_teste().conn;
    let det = texto(
        c,
        "SELECT COALESCE(MAX(detalhes), '') FROM auditoria WHERE entidade_id = ?1 AND acao = 'pessoa.alterar'",
        [&cli],
    );
    assert!(det.contains("Limite de crédito"), "{det}");
    let lib = texto(c, "SELECT COALESCE(MAX(detalhes), '') FROM auditoria WHERE acao = 'gerente.liberar'", []);
    assert!(lib.contains("mudar o limite de crédito do cliente (uma vez, com estes dados)"), "{lib}");
    // A senha valeu para aquela gravação; salvar de novo sem mexer no limite é livre.
    let mut f = ok(&mut s, "pessoa_abrir", json!({ "id": cli }));
    f["observacoes"] = json!("paga em dia");
    ok(&mut s, "pessoa_salvar", f.clone());
    f["limiteCredito"] = json!("");
    so_o_gerente(&chamar(&mut s, "pessoa_salvar", f), "limite de crédito");

    // CSOSN pela conferência fiscal ("passar para automático").
    let c = &s.banco_para_teste().conn;
    let peca = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
    c.execute("UPDATE produto SET csosn = '500' WHERE id = ?1", [&peca]).unwrap();
    let pedido = json!({ "ids": [peca] });
    so_o_gerente(&chamar(&mut s, "fiscal_automatico", pedido.clone()), "CSOSN");
    let c = &s.banco_para_teste().conn;
    assert_eq!(texto(c, "SELECT csosn FROM produto WHERE id = ?1", [&peca]), "500");
    liberar(&mut s, "fiscal_automatico", &pedido);
    assert_eq!(ok(&mut s, "fiscal_automatico", pedido)["alteradas"], 1);
    let c = &s.banco_para_teste().conn;
    let det = texto(
        c,
        "SELECT COALESCE(MAX(detalhes), '') FROM auditoria WHERE entidade_id = ?1 AND acao = 'produto.alterar'",
        [&peca],
    );
    assert!(det.contains("CSOSN: 500 → automático"), "{det}");

    // CSOSN pela ficha da peça. Salvar a ficha sem mexer nele é livre.
    let mut f = ok(&mut s, "produto_abrir", json!({ "id": peca }));
    f["local"] = json!("prateleira 3");
    ok(&mut s, "produto_salvar", f);
    let mut f = ok(&mut s, "produto_abrir", json!({ "id": peca }));
    f["csosn"] = json!("500");
    so_o_gerente(&chamar(&mut s, "produto_salvar", f.clone()), "CSOSN");
    let c = &s.banco_para_teste().conn;
    assert_eq!(texto(c, "SELECT csosn FROM produto WHERE id = ?1", [&peca]), "");
    liberar(&mut s, "produto_salvar", &f);
    ok(&mut s, "produto_salvar", f);
    let c = &s.banco_para_teste().conn;
    assert_eq!(texto(c, "SELECT csosn FROM produto WHERE id = ?1", [&peca]), "500");
    let det = texto(
        c,
        "SELECT detalhes FROM auditoria WHERE entidade_id = ?1 AND acao = 'produto.alterar' ORDER BY rowid DESC LIMIT 1",
        [&peca],
    );
    assert!(det.contains("CSOSN"), "{det}");

    // Unidade: a inteira é livre; a fracionada é do gerente e entra no registro (E10).
    ok(&mut s, "unidade_salvar", json!({ "sigla": "CX2", "descricao": "Caixa com 2", "fracionada": false }));
    let litro = json!({ "sigla": "LTS2", "descricao": "Litro avulso", "fracionada": true });
    so_o_gerente(&chamar(&mut s, "unidade_salvar", litro.clone()), "unidade fracionada");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM unidade WHERE sigla = 'LTS2'", []), 0);
    liberar(&mut s, "unidade_salvar", &litro);
    ok(&mut s, "unidade_salvar", litro);
    let c = &s.banco_para_teste().conn;
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM auditoria WHERE acao = 'unidade.criar' AND entidade_id = 'LTS2'", []),
        1
    );
    // A unidade que existe nunca muda de "vende quebrado", nem com a senha (a sigla repetida é recusada).
    let un = json!({ "sigla": "UN", "descricao": "Unidade", "fracionada": true });
    liberar(&mut s, "unidade_salvar", &un);
    let r = chamar(&mut s, "unidade_salvar", un);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("sigla")), "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT fracionada FROM unidade WHERE sigla = 'UN'", []), 0);
    // As telas dão à caixa o caminho da senha do gerente nas três gravações.
    for (tela, comando) in [
        (include_str!("../../app/qml/TelaPessoa.qml"), "pessoa_salvar"),
        (include_str!("../../app/qml/EscolherUnidade.qml"), "unidade_salvar"),
        (include_str!("../../app/qml/TelaFiscal.qml"), "fiscal_automatico"),
    ] {
        assert!(tela.contains(&format!("janela.chamarGerente(\"{comando}\"")), "{comando}");
        assert!(
            !tela.contains(&format!("Api.gravar(\"{comando}\""))
                && !tela.contains(&format!("Api.chamar(\"{comando}\""))
        );
    }
}

/// B2 da revisão R1 da 006: a senha do gerente digitada errada para uma gravação que só às vezes é dele fica no
/// registro com o nome certo do que se pedia (antes, "mudar o preço de venda" para o limite de crédito, a unidade
/// fracionada e o CSOSN).
#[test]
fn b2_senha_errada_registra_o_que_se_pedia() {
    let (mut s, _bia) = loja_com_bia();
    let mut f = ok(&mut s, "pessoa_nova", json!({ "papel": "cliente" }));
    f["nome"] = json!("Oficina do Zé");
    f["limiteCredito"] = json!("300");
    let r =
        chamar(&mut s, "gerente_liberar", json!({ "senha": "senha-errada", "comando": "pessoa_salvar", "dados": f }));
    assert_eq!(r["campo"], "senha", "{r}");
    let c = &s.banco_para_teste().conn;
    let det = texto(c, "SELECT COALESCE(MAX(detalhes), '') FROM auditoria WHERE acao = 'gerente.senha_errada'", []);
    assert!(det.contains("Para: mudar o limite de crédito do cliente (comando pessoa_salvar)"), "{det}");
    assert!(!det.contains("preço de venda"), "{det}");
}

/// R4 (D-AUD-4, decidida pelo proprietário em 25/11/2026, regra 4): mudar o desconto
/// máximo ou a comissão da peça pede a senha do gerente (na peça nova, preencher um
/// dos dois também); salvar a ficha sem mexer neles continua livre.
#[test]
fn r4_desconto_maximo_e_comissao_so_com_o_gerente() {
    let (mut s, _bia) = loja_com_bia();
    let c = &s.banco_para_teste().conn;
    let peca = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
    for (campo, valor, coluna) in [("descontoMaximo", "10", "desconto_maximo"), ("comissao", "5", "comissao")] {
        let mut f = ok(&mut s, "produto_abrir", json!({ "id": peca }));
        f[campo] = json!(valor);
        so_o_gerente(&chamar(&mut s, "produto_salvar", f.clone()), "desconto máximo ou a comissão");
        let c = &s.banco_para_teste().conn;
        let sql = format!("SELECT COUNT(*) FROM produto WHERE id = ?1 AND {coluna} IS NOT NULL");
        assert_eq!(contar(c, &sql, [&peca]), 0, "{campo}");
        liberar(&mut s, "produto_salvar", &f);
        ok(&mut s, "produto_salvar", f);
        let c = &s.banco_para_teste().conn;
        assert_eq!(contar(c, &sql, [&peca]), 1, "{campo}");
    }
    // Salvar de novo sem mexer neles (os dois preenchidos): livre.
    let mut f = ok(&mut s, "produto_abrir", json!({ "id": peca }));
    assert_eq!((f["descontoMaximo"].as_str(), f["comissao"].as_str()), (Some("10"), Some("5")), "{f}");
    f["local"] = json!("gaveta 2");
    ok(&mut s, "produto_salvar", f.clone());
    // Tirar a comissão também é mudar.
    f["comissao"] = json!("");
    so_o_gerente(&chamar(&mut s, "produto_salvar", f), "desconto máximo ou a comissão");
    // Na peça nova, preencher a comissão é do gerente; sem ela, a peça nova é livre.
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Palheta");
    f["precos"][0]["preco"] = json!("39,90");
    let mut com_comissao = f.clone();
    com_comissao["comissao"] = json!("5");
    so_o_gerente(&chamar(&mut s, "produto_salvar", com_comissao), "desconto máximo ou a comissão");
    ok(&mut s, "produto_salvar", f);
}

// ---------------------------------------------------------------------------
// DP-21 (E06): estoque negativo. DP-22 (E16): comissão e devolução tardia.
// ---------------------------------------------------------------------------

/// DP-21 (decidida pelo proprietário em 25/11/2026, regra 22: "manter como
/// hoje"; R22): vender mais do que tem não para a venda; o item é marcado como
/// falta e o estoque fica negativo. A diferença aparece para correção: a peça
/// fica com o estoque baixo na busca (o "−2") e entra na lista do que comprar
/// como "Acabou". O retrato virou regra definitiva.
#[test]
fn dp21_venda_sem_estoque_conclui_e_a_diferenca_aparece() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let e = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "12".into(), ..Default::default() }],
        tabela: 1,
        pagamentos: vec![pg("pix", "3600")],
        ..Default::default()
    };
    let calc = vendas::calcular(c, &e).unwrap();
    assert!(calc.itens[0].falta_estoque && calc.itens[0].erro.is_empty());
    vendas::concluir(c, d, &l.u, &e).unwrap();
    assert_eq!(crate::estoque::saldo(c, &l.peca).unwrap(), -2_000);
    let achada = crate::catalogo::busca::buscar(c, "Bateria 60Ah", false, 10).unwrap();
    let p = achada.iter().find(|p| p.id == l.peca).expect("a peça na busca");
    assert!(p.estoque_baixo && p.estoque.contains("-2"), "estoque {:?} baixo {}", p.estoque, p.estoque_baixo);
    let sug = crate::compras::reposicao::sugestao(c, "").unwrap();
    let item = sug.itens.iter().find(|i| i.produto_id == l.peca).expect("a peça na lista do que comprar");
    assert_eq!((item.prioridade.as_str(), item.nome_prioridade.as_str()), ("acabou", "Acabou"));
}

/// DP-22 (decidida pelo proprietário em 25/11/2026, regra 23: "descontar no período seguinte"; E16): a comissão de
/// outubro foi fechada em 01/11 (R$ 15,00 = 5% de R$ 300). Depois o cliente devolve a peça. Outubro não muda (o
/// fechamento e o relatório continuam R$ 15,00); a devolução desconta no período em que foi feita. Sem comissão ali
/// para descontar, fechar recusa e explica; com uma venda no período, desconta dela. Desfeito o fechamento de
/// outubro, a devolução volta para outubro. O retrato de antes (a devolução não descontava em lugar nenhum) saiu
/// com a decisão.
#[test]
fn dp22_devolucao_depois_do_fechamento_desconta_no_periodo_seguinte() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("pix", "300")], None);
    c.execute("UPDATE venda SET criado_em = '2026-10-15T15:00:00Z' WHERE id = ?1", [&v]).unwrap();
    let outubro = || comissoes::relatorio(c, "01/10/2026", "31/10/2026").unwrap();
    assert_eq!(outubro().vendedores[0].comissao, "15,00");
    comissoes::fechar(c, d, &l.u, &l.u, "01/10/2026", "31/10/2026", "").unwrap();
    c.execute("UPDATE comissao_fechamento SET criado_em = '2026-11-01T12:00:00Z'", []).unwrap();
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    devolucoes::devolver(
        c,
        d,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v.clone(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
            destino: "vale".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    // A devolução foi ontem (depois do fechamento de 01/11).
    c.execute("UPDATE devolucao SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day')", []).unwrap();
    let ontem: String =
        c.query_row("SELECT strftime('%d/%m/%Y', 'now', 'localtime', '-1 day')", [], |l| l.get(0)).unwrap();
    let r = outubro();
    assert_eq!(r.vendedores[0].comissao, "15,00", "o período fechado não muda");
    assert_eq!(r.fechamentos[0].valor, "15,00", "o fechamento fica");
    let dia = || {
        let v = comissoes::relatorio(c, &ontem, &ontem).unwrap().vendedores.remove(0);
        (v.comissao, v.vendido)
    };
    assert_eq!(dia(), ("-15,00".to_string(), "-300,00".to_string()), "desconta no dia da devolução");
    let e = comissoes::fechar(c, d, &l.u, &l.u, &ontem, &ontem, "").unwrap_err().to_string();
    assert!(e.contains("negativa (R$ -15,00)") && e.contains("período maior"), "{e}");
    // Com uma venda no mesmo dia (R$ 15,00 de comissão), o desconto sai dela.
    let v2 = vender(&l, d, "1", vec![pg("pix", "300")], None);
    c.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day') WHERE id = ?1", [&v2])
        .unwrap();
    assert_eq!(dia().0, "0,00");
    // Desfeito o fechamento de outubro, a devolução volta para outubro (e sai do dia dela).
    let f = outubro().fechamentos[0].id.clone();
    comissoes::reabrir(c, d, &l.u, &f).unwrap();
    assert_eq!(outubro().vendedores[0].comissao, "0,00");
    assert_eq!(dia().0, "15,00");
}

/// B3 da revisão R1 da 006 (R23), o cenário da DP-22: venda de R$ 300 em 15/10 (5% = R$ 15,00), outubro fechado em
/// 01/11 e a peça devolvida ontem. Devolve a loja e ontem ("dd/mm/aaaa").
fn cenario_devolucao_depois_do_fechamento() -> (Loja, String) {
    let l = loja();
    {
        let c = &l.b.conn;
        let d = &l.b.dispositivo;
        usuarios::definir_comissao(c, &l.u, "5").unwrap();
        caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
        let v = vender(&l, d, "1", vec![pg("pix", "300")], None);
        c.execute("UPDATE venda SET criado_em = '2026-10-15T15:00:00Z' WHERE id = ?1", [&v]).unwrap();
        comissoes::fechar(c, d, &l.u, &l.u, "01/10/2026", "31/10/2026", "").unwrap();
        c.execute("UPDATE comissao_fechamento SET criado_em = '2026-11-01T12:00:00Z'", []).unwrap();
        let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
        devolucoes::devolver(
            c,
            d,
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), defeito: false }],
                destino: "vale".into(),
                motivo: "Não serviu".into(),
                ..Default::default()
            },
        )
        .unwrap();
        c.execute("UPDATE devolucao SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day')", []).unwrap();
    }
    let ontem: String =
        l.b.conn.query_row("SELECT strftime('%d/%m/%Y', 'now', 'localtime', '-1 day')", [], |x| x.get(0)).unwrap();
    (l, ontem)
}

/// B3 da revisão R1 da 006 (R23).
/// (a) O vendedor desativado que só tem, no período, a devolução a descontar aparece no relatório. Antes sumia, e o
/// desconto junto.
/// (b) Desfazer o fechamento de outubro depois de um fechamento mais novo já ter descontado a devolução é recusado,
/// dizendo qual desfazer antes. Antes, a devolução voltava para outubro e descontava duas vezes.
#[test]
fn b3_r23_vendedor_desativado_e_fechamento_mais_novo() {
    let (l, ontem) = cenario_devolucao_depois_do_fechamento();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    // (a)
    c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&l.u]).unwrap();
    let r = comissoes::relatorio(c, &ontem, &ontem).unwrap();
    assert_eq!(r.vendedores.iter().map(|v| v.comissao.as_str()).collect::<Vec<_>>(), ["-15,00"], "o desconto sumiu");
    c.execute("UPDATE usuario SET ativo = 1 WHERE id = ?1", [&l.u]).unwrap();
    // (b) Uma venda de R$ 600 ontem (R$ 30,00) e o fechamento de ontem: R$ 15,00, já com a devolução descontada.
    let v2 = vender(&l, d, "2", vec![pg("pix", "600")], None);
    c.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day') WHERE id = ?1", [&v2])
        .unwrap();
    comissoes::fechar(c, d, &l.u, &l.u, &ontem, &ontem, "").unwrap();
    let fechamentos = comissoes::relatorio(c, "01/10/2026", "31/10/2026").unwrap().fechamentos;
    let id_de = |periodo: &str| fechamentos.iter().find(|f| f.periodo == periodo).unwrap().id.clone();
    let (outubro, novo) = (id_de("01/10/2026 a 31/10/2026"), id_de(&format!("{ontem} a {ontem}")));
    assert_eq!(fechamentos.iter().find(|f| f.id == novo).unwrap().valor, "15,00");
    let e = comissoes::reabrir(c, d, &l.u, &outubro).unwrap_err().to_string();
    assert!(e.contains(&format!("Desfaça antes o fechamento de {ontem} a {ontem}")), "{e}");
    // Desfeito o mais novo antes, outubro desfaz, e a devolução volta para outubro (uma vez só).
    comissoes::reabrir(c, d, &l.u, &novo).unwrap();
    comissoes::reabrir(c, d, &l.u, &outubro).unwrap();
    assert_eq!(comissoes::relatorio(c, "01/10/2026", "31/10/2026").unwrap().vendedores[0].comissao, "0,00");
    assert_eq!(comissoes::relatorio(c, &ontem, &ontem).unwrap().vendedores[0].comissao, "30,00");
}

// ---------------------------------------------------------------------------
// 6.6: regras e limites já aprovados, fixados por teste (C03, C05/DP-34, C06).
// ---------------------------------------------------------------------------

fn pasta_nova(nome: &str) -> std::path::PathBuf {
    let p = std::env::temp_dir().join(format!("rustinho-f6-{nome}-{}-{}", std::process::id(), crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn arquivos_em(pasta: &std::path::Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(pasta)
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// C05 · DP-34 (regra aprovada, Grupo I): as cópias de antes da atualização
/// (`pre-migracao/`) e os bancos de uma atualização que falhou nunca são
/// apagados: nem pela atualização seguinte, nem pela retenção dos backups
/// (mesmo com a pasta do backup igual à dos dados e retenção de 1 dia), nem
/// ao abrir de novo.
#[test]
fn dp34_copias_de_antes_da_atualizacao_nunca_sao_apagadas() {
    let pasta = pasta_nova("dp34");
    let db = pasta.join("rustinho.db");
    {
        let mut c = Connection::open(&db).unwrap();
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        crate::banco::migrar_ate(&mut c, 22).unwrap();
        c.execute("INSERT INTO config (chave, valor) VALUES ('dispositivo_id', 'disp-dp34')", []).unwrap();
    }
    // O que ficou de atualizações anteriores.
    let pre = pasta.join("pre-migracao");
    std::fs::create_dir_all(&pre).unwrap();
    let antiga = "rustinho.db.antes-v20-20250101120000-abc123.db";
    std::fs::write(pre.join(antiga), b"copia de antes da 0.9.12").unwrap();
    let falha = "falha-migracao-20250102120000-def456.db";
    std::fs::write(pasta.join(falha), b"banco de uma atualizacao que falhou").unwrap();
    // A atualização de agora (22 → a desta versão) guarda mais uma cópia.
    drop(Banco::abrir(&db).unwrap());
    let copias = arquivos_em(&pre);
    assert_eq!(copias.len(), 2, "a cópia nova e a antiga: {copias:?}");
    assert!(copias.iter().any(|c| c == antiga));
    // Backup na pasta dos dados, retenção de 1 dia, com backups velhos.
    {
        let b = Banco::abrir(&db).unwrap();
        crate::config::gravar(&b.conn, "backup_pasta", &pasta.display().to_string()).unwrap();
        crate::config::gravar(&b.conn, "backup_dias", "1").unwrap();
    }
    let velhos: Vec<String> = (1..=6).map(|d| format!("rustinho-2025010{d}-120000-caixa.rbk")).collect();
    for v in &velhos {
        std::fs::write(pasta.join(v), b"backup antigo").unwrap();
    }
    crate::backup::fazer(&db, false).unwrap();
    assert!(velhos.iter().any(|v| !pasta.join(v).exists()), "a retenção dos backups rodou");
    assert_eq!(arquivos_em(&pre), copias, "a retenção dos backups não mexe nas cópias de antes da atualização");
    assert!(pasta.join(falha).exists(), "o banco da atualização que falhou fica");
    drop(Banco::abrir(&db).unwrap());
    assert_eq!(arquivos_em(&pre), copias);
    assert!(pasta.join(falha).exists());
    let _ = std::fs::remove_dir_all(&pasta);
}

fn bruto(s: &mut crate::Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&s.chamar(cmd, &d.to_string())).unwrap()
}

/// C03 (o limite antigo, resolvido pelo R0 do QT-1): a chave da operação
/// (FALHA-04) ficava só na memória e, fechado e aberto o programa, voltava a
/// valer. Com o R0 ela fica no banco, na transação da própria operação: a
/// mesma tentativa repetida não grava de novo, nem com o programa aberto nem
/// depois de reabrir, e devolve o resultado da primeira vez (DR-7 (b)). As
/// telas continuam gerando chave nova ao abrir cada janela de gravação.
#[test]
fn c03_chave_da_operacao_vale_tambem_depois_de_reabrir() {
    let pasta = pasta_nova("c03");
    let db = pasta.join("rustinho.db");
    let sup = json!({ "tipo": "suprimento", "valor": "10", "motivo": "troco", "chaveOperacao": "sup-1" });
    {
        let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
        let r = bruto(
            &mut s,
            "configurar_inicio",
            json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(bruto(&mut s, "caixa_abrir", json!({ "valor": "0", "chaveOperacao": "abrir-1" }))["ok"], true);
        assert_eq!(bruto(&mut s, "caixa_movimentar", sup.clone())["ok"], true);
        let r = bruto(&mut s, "caixa_movimentar", sup.clone());
        assert_eq!((r["ok"].clone(), r["repetida"].clone()), (json!(true), json!(true)), "{r}");
    }
    let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
    let ana = texto(&s.banco_para_teste().conn, "SELECT id FROM usuario WHERE nome = 'Ana'", []);
    assert_eq!(bruto(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }))["ok"], true);
    let r = bruto(&mut s, "caixa_movimentar", sup);
    assert_eq!(
        (r["ok"].clone(), r["repetida"].clone()),
        (json!(true), json!(true)),
        "programa aberto de novo: a chave antiga é lembrada (R0): {r}"
    );
    assert_eq!(
        contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM caixa_movimento WHERE tipo = 'suprimento'", []),
        1,
        "um suprimento só"
    );
    drop(s);
    // As janelas de gravação do Caixa pegam chave nova ao abrir.
    let tela = include_str!("../../app/qml/TelaCaixa.qml");
    assert!(tela.matches("chave = Api.novaChave()").count() >= 2, "movimento e fechamento");
    let _ = std::fs::remove_dir_all(&pasta);
}

/// C06 (decisão técnica): "leitura não grava" só é fiscalizado nos testes
/// (`LEITURA_ESTRITA`); por isso a suíte `so_leitura_nao_grava` tem de rodar
/// no portão da CI: o filtro dos testes sem rede não pode pulá-la.
#[test]
fn c06_leitura_nao_grava_roda_no_portao_da_ci() {
    let ci = include_str!("../../.github/workflows/validar.yml");
    assert!(include_str!("servico/api.rs").contains("fn so_leitura_nao_grava()"));
    let nome = "servico::api::testes::so_leitura_nao_grava";
    let pular = ci.lines().find(|l| l.trim_start().starts_with("PULAR_REDE:")).expect("PULAR_REDE na CI");
    let filtros: Vec<&str> = pular.split("--skip").skip(1).map(|f| f.trim().trim_matches('"').trim()).collect();
    assert!(!filtros.is_empty());
    for f in filtros {
        assert!(!nome.contains(f), "a CI pula a suíte so_leitura_nao_grava pelo filtro {f:?}");
    }
    assert!(ci.contains("cargo test -p rustinho-base -p rustinho-nucleo -- $PULAR_REDE"));
}

// ---------------------------------------------------------------------------
// Revisão de consistência das correções já feitas (E01, E10, E13, E14, F02).
// ---------------------------------------------------------------------------

fn auditado(c: &Connection, entidade: &str, id: &str, acao: &str) -> i64 {
    contar(
        c,
        "SELECT COUNT(*) FROM auditoria WHERE entidade = ?1 AND entidade_id = ?2 AND acao = ?3",
        params![entidade, id, acao],
    )
}

/// E10 · revisão (achado novo): o que a VENDA faz nas encomendas e na OS
/// fica sem registro no histórico delas (a encomenda entregue pela venda; a
/// encomenda paga na venda cancelada junto com ela; a encomenda entregue que
/// volta a "chegou" e a OS entregue que volta a "pronta" quando a venda é
/// cancelada), e o orçamento cancelado também. O E10 cobriu as mesmas
/// mudanças feitas pela compra e pelas telas da encomenda e da OS.
#[test]
fn e10_revisao_a_venda_muda_encomenda_e_os_com_registro() {
    let l = loja();
    let c = &l.b.conn;
    let d = l.b.dispositivo.clone();
    caixa::abrir(c, &d, &l.u, "Caixa 1", "0").unwrap();
    // 1. Encomenda paga na venda (faltaram 2) e cancelada com ela.
    let e = VendaEntrada {
        itens: vec![ItemEntrada {
            produto_id: l.peca.clone(),
            quantidade: "12".into(),
            encomendar: true,
            ..Default::default()
        }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        pagamentos: vec![pg("pix", "3600")],
        ..Default::default()
    };
    let v1 = vendas::concluir(c, &d, &l.u, &e).unwrap();
    let enc1 = texto(c, "SELECT id FROM encomenda WHERE venda_id = ?1", [&v1]);
    vendas::cancelar(c, &d, &l.u, &v1, "desistiu").unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM encomenda WHERE id = ?1", [&enc1]), "cancelada");
    assert_eq!(auditado(c, "encomenda", &enc1, "encomenda.cancelar"), 1, "encomenda cancelada pela venda");
    // 2. Encomenda que chegou, entregue na venda, e a venda cancelada.
    let enc2 = crate::encomendas::criar(
        c,
        &d,
        &l.u,
        &crate::encomendas::EncomendaEntrada {
            cliente_id: l.cliente.clone(),
            produto_id: l.peca.clone(),
            quantidade: "1".into(),
            ..Default::default()
        },
    )
    .unwrap();
    crate::encomendas::chegou(c, &d, &l.u, &enc2).unwrap();
    let e = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        cliente_id: l.cliente.clone(),
        pagamentos: vec![pg("pix", "300")],
        encomenda_id: enc2.clone(),
        ..Default::default()
    };
    let v2 = vendas::concluir(c, &d, &l.u, &e).unwrap();
    assert_eq!(auditado(c, "encomenda", &enc2, "encomenda.entregar"), 1, "encomenda entregue pela venda");
    vendas::cancelar(c, &d, &l.u, &v2, "engano").unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM encomenda WHERE id = ?1", [&enc2]), "chegou");
    assert_eq!(auditado(c, "encomenda", &enc2, "encomenda.voltou_venda"), 1, "voltou a chegou pela venda cancelada");
    // 3. OS entregue na venda, e a venda cancelada.
    let os = crate::oficina::salvar(
        c,
        &d,
        &l.u,
        &crate::oficina::Entrada {
            cliente_id: l.cliente.clone(),
            placa: "ABC1D23".into(),
            defeito: "Barulho".into(),
            itens: vec![crate::oficina::ItemEntradaOs {
                tipo: "servico".into(),
                descricao: "Revisão".into(),
                preco: "50".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let pv = vendas::os_para_venda(c, &os).unwrap();
    let e = VendaEntrada {
        itens: pv.itens,
        tabela: 1,
        cliente_id: pv.cliente_id,
        os_id: os.clone(),
        pagamentos: vec![pg("pix", "50")],
        ..Default::default()
    };
    let v3 = vendas::concluir(c, &d, &l.u, &e).unwrap();
    assert_eq!(auditado(c, "ordem_servico", &os, "os.entregar"), 1);
    vendas::cancelar(c, &d, &l.u, &v3, "engano").unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM ordem_servico WHERE id = ?1", [&os]), "pronta");
    assert_eq!(auditado(c, "ordem_servico", &os, "os.situacao"), 1, "a OS voltou a pronta pela venda cancelada");
    // 4. Orçamento cancelado.
    let o = vendas::salvar_orcamento(
        c,
        &d,
        &l.u,
        "Caixa 1",
        &VendaEntrada {
            itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
            tabela: 1,
            ..Default::default()
        },
    )
    .unwrap();
    vendas::cancelar(c, &d, &l.u, &o, "cliente desistiu").unwrap();
    assert_eq!(auditado(c, "venda", &o, "orcamento.cancelar"), 1, "orçamento cancelado");
}

/// E13 · revisão (achado novo): a lista de compra impressa agrupa as peças
/// pelo NOME do fornecedor que a tela mostra. Dois fornecedores diferentes
/// com o mesmo nome (duas filiais com a mesma fantasia, por exemplo) saem
/// juntos, num grupo só, e quem compra não sabe de quem pedir cada peça.
#[test]
fn e13_revisao_lista_de_compra_separa_fornecedores_de_mesmo_nome() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    let mut pecas = Vec::new();
    for nome in ["Filtro de ar", "Filtro de cabine"] {
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = nome.into();
        f.custo = "20".into();
        f.estoque_minimo = "2".into();
        pecas.push(produtos::salvar(c, d, &l.u, &f).unwrap());
    }
    for (i, peca) in pecas.iter().enumerate() {
        let mut f = pessoas::ficha_nova(c, "fornecedor").unwrap();
        f.nome = format!("Distribuidora Sul Filial {i}");
        f.fantasia = "Distribuidora Sul".into();
        let forn = pessoas::salvar(c, d, &l.u, &f).unwrap();
        let compra = format!("compra-e13-{i}");
        c.execute(
            "INSERT INTO compra (id, fornecedor_id, total, situacao, lancada_em, criado_em, dispositivo)
             VALUES (?1, ?2, 4000, 'lancada', ?3, ?3, ?4)",
            params![compra, forn, crate::tempo::agora(), d],
        )
        .unwrap();
        c.execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, quantidade, valor_produtos, produto_id)
             VALUES (?1, ?2, 1, ?3, 2000, 4000, ?4)",
            params![format!("{compra}-item"), compra, format!("SUL-{i}"), peca],
        )
        .unwrap();
    }
    let s = crate::reposicao::sugestao(c, "").unwrap();
    assert_eq!(s.itens.len(), 2);
    assert!(s.itens.iter().all(|i| i.fornecedor == "Distribuidora Sul"), "os dois aparecem com o mesmo nome");
    let html = crate::reposicao::lista_compra_html(c).unwrap();
    assert_eq!(html.matches(">Distribuidora Sul</p>").count(), 2, "um grupo para cada fornecedor: {html}");
}

/// E01 · DA-F6-2, decidida pelo proprietário em 25/11/2026 (regra 25): venda em
/// dinheiro de 3 dias atrás, caixa fechado, cancelada hoje sem gaveta aberta (D-14:
/// os R$ 300 saem do Caixa geral). A entrada fica no dia da venda (o dia fechado
/// não muda) e o cancelamento aparece hoje, à parte, com o mesmo valor. O retrato
/// de antes (a entrada sumia e a saída não aparecia) saiu com a decisão. O
/// recebimento estornado e a devolução desfeita não fazem parte desta decisão.
#[test]
fn e01_r25_venda_cancelada_depois_do_fechamento_fica_no_dia_dela() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("dinheiro", "300")], None);
    let dia: String = c.query_row("SELECT date('now', 'localtime', '-3 days')", [], |x| x.get(0)).unwrap();
    c.execute("UPDATE venda SET criado_em = datetime(?1 || ' 15:00:00', 'utc') WHERE id = ?2", params![dia, v])
        .unwrap();
    let centavos = |t: &str| crate::numeros::ler_dinheiro(t).unwrap().unwrap_or(0);
    let fluxo = || {
        let f = financeiro::fluxo(c, &crate::fiscal::data_br(&dia), "", 30).unwrap();
        (centavos(&f.entradas), centavos(&f.saidas))
    };
    assert_eq!(fluxo(), (30_000, 0), "a venda no dia dela");
    caixa::fechar(c, d, &l.u, "300", "").unwrap();
    let geral = || financeiro::saldo(c, "caixa-geral", "9999-12-31").unwrap();
    let antes = geral();
    vendas::cancelar(c, d, &l.u, &v, "devolveu o dinheiro").unwrap();
    assert_eq!(geral() - antes, -30_000, "os R$ 300 saíram do Caixa geral hoje (D-14)");
    assert_eq!(fluxo(), (30_000, 30_000), "a entrada fica no dia da venda e o cancelamento entra hoje");
}

/// E14 · DA-F6-3, decidida pelo proprietário em 25/11/2026 (regra 26: "manter; aviso
/// no manual"): o recibo do crediário reimpresso mostra o nome e o documento do
/// cadastro de HOJE (o recebimento não guarda o nome); a venda reimpressa mostra o
/// nome gravado nela. O manual avisa (R26).
#[test]
fn e14_r26_recibo_reimpresso_com_o_cadastro_de_hoje_e_aviso_no_manual() {
    let l = loja();
    let c = &l.b.conn;
    let d = &l.b.dispositivo;
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("crediario", "300")], None);
    let rec = receber::receber(
        c,
        d,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            forma: "dinheiro".into(),
            valor: "300".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let mut f = pessoas::ficha(c, &l.cliente).unwrap();
    f.nome = "Auto Center Zé Ltda".into();
    pessoas::salvar(c, d, &l.u, &f).unwrap();
    assert_eq!(receber::recibo(c, &rec).unwrap().cliente, "Auto Center Zé Ltda", "o recibo antigo com o nome de hoje");
    assert!(crate::impressao::recibo(c, &rec).unwrap().contains("Auto Center Zé Ltda"));
    assert_eq!(vendas::ficha(c, &v).unwrap().cliente, "Oficina do Zé", "a venda guarda o nome dela");
    let manual = include_str!("../../MANUAL.md");
    assert!(
        manual.contains("**Segunda via do recibo do crediário:** sai com o cadastro **de hoje** do cliente."),
        "o manual avisa a regra 26"
    );
}

// ---------------------------------------------------------------------------
// R14 com dois bancos de verdade e a troca de dados (proposta R-02 §5; B6 da revisão R2).
// ---------------------------------------------------------------------------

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

/// R14: a venda em dinheiro feita no Caixa 1 (aberto) é cancelada no Caixa 2, depois de a rede trocar os dados. O
/// dinheiro devolvido sai da gaveta do Caixa 2. Quando o cancelamento volta ao Caixa 1 pela troca, a gaveta de lá não
/// muda: o Caixa 1 fecha com o dinheiro que tem (sem sobra nem falta), e o resumo diz que a venda foi desfeita fora.
#[test]
fn r14_dois_caixas_de_verdade_a_gaveta_do_outro_nao_muda() {
    let mut a = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "12345678", true).unwrap().id;
    crate::config::gravar(&a.conn, "caixa_nome", "Caixa 1").unwrap();
    let mut f = produtos::ficha_nova(&a.conn).unwrap();
    f.nome = "Bateria 60Ah".into();
    f.custo = "150".into();
    f.estoque_inicial = "10".into();
    let peca = produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    crate::config::gravar(&b.conn, "caixa_nome", "Caixa 2").unwrap();
    trocar(&mut a, &mut b);
    let (da, db) = (a.dispositivo.clone(), b.dispositivo.clone());
    caixa::abrir(&a.conn, &da, &u, "Caixa 1", "100").unwrap();
    caixa::abrir(&b.conn, &db, &u, "Caixa 2", "500").unwrap();
    let sa = sessao(&a.conn, &da);
    let sb = sessao(&b.conn, &db);
    let venda = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: peca.clone(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        pagamentos: vec![pg("dinheiro", "300")],
        ..Default::default()
    };
    let v = vendas::concluir(&a.conn, &da, &u, &venda).unwrap();
    trocar(&mut a, &mut b);
    vendas::cancelar(&b.conn, &db, &u, &v, "desistiu").unwrap();
    assert_eq!(esperado(&b.conn, &sb), "200,00", "os R$ 300 saem da gaveta do Caixa 2");
    trocar(&mut a, &mut b);
    assert_eq!(texto(&a.conn, "SELECT situacao FROM venda WHERE id = ?1", [&v]), "cancelada", "o cancelamento chegou");
    let r = caixa::resumo(&a.conn, &sa).unwrap();
    assert_eq!((r.esperado.as_str(), r.desfeitas_fora), ("400,00", 1), "a gaveta do Caixa 1 não mudou");
    caixa::fechar(&a.conn, &da, &u, "400", "").unwrap();
    assert_eq!(caixa::resumo(&a.conn, &sa).unwrap().diferenca, "0,00", "o Caixa 1 fecha certo");
    // Depois do fechamento, a troca de novo não muda nada nos dois.
    trocar(&mut a, &mut b);
    assert_eq!(caixa::resumo(&a.conn, &sa).unwrap().diferenca, "0,00");
    assert_eq!(esperado(&b.conn, &sb), "200,00");
}

/// 016 T074 (pedido do proprietário de 09/12/2026, noite: "A janela de unidades de medida não tem botão de apagar as
/// unidades"; decisões D-T074 e D-T074b): apagar uma unidade é sempre do gerente (a senha dele). Sem peças, sai. Com
/// peças (ativas, inativas e serviços, todas), a pessoa escolhe a unidade que fica no lugar: as peças passam para ela
/// e a de antes sai, numa só gravação, com o registro e a troca de dados. A UN (a unidade de quem não diz qual) fica.
#[test]
fn t074_apagar_unidade_so_com_a_senha_e_com_a_que_fica_no_lugar() {
    let (mut s, _bia) = loja_com_bia();
    ok(&mut s, "unidade_salvar", json!({ "sigla": "CX2", "descricao": "Caixa com 2", "fracionada": false }));
    ok(&mut s, "unidade_salvar", json!({ "sigla": "SOB", "descricao": "Sobra", "fracionada": false }));
    {
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE produto SET unidade = 'CX2'", []).unwrap();
        c.execute("UPDATE produto SET ativo = 0 WHERE nome = 'Filtro de óleo'", []).unwrap();
    }
    // O uso: todas as peças, as inativas também.
    assert_eq!(ok(&mut s, "unidade_uso", json!({ "sigla": "CX2" }))["pecas"], 2);
    assert_eq!(ok(&mut s, "unidade_uso", json!({ "sigla": "SOB" }))["pecas"], 0);

    // Sem peças: pede a senha; com ela, sai, com o registro e a troca de dados.
    let livre = json!({ "sigla": "SOB" });
    so_o_gerente(&chamar(&mut s, "unidade_apagar", livre.clone()), "apagar uma unidade");
    assert_eq!(contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM unidade WHERE sigla = 'SOB'", []), 1);
    liberar(&mut s, "unidade_apagar", &livre);
    let r = ok(&mut s, "unidade_apagar", livre);
    assert!(r["lista"].as_array().unwrap().iter().all(|u| u["sigla"] != "SOB"), "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM unidade WHERE sigla = 'SOB'", []), 0);
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM auditoria WHERE acao = 'unidade.apagar' AND entidade_id = 'SOB'", []),
        1
    );
    assert_eq!(
        contar(
            c,
            "SELECT COUNT(*) FROM alteracao WHERE tabela = 'unidade' AND operacao = 'apagar' AND chave LIKE '%SOB%'",
            []
        ),
        1
    );

    // Em uso, sem a que fica no lugar (ou com ela igual, ou que não existe): recusa no campo, nada muda.
    for (dados, trecho) in [
        // Revisão 35, achado 5: "a unidade CX2" (o artigo fixo dava "a CX2", e "a KG" para o quilo).
        (json!({ "sigla": "CX2" }), "2 peças usam a unidade CX2."),
        (json!({ "sigla": "CX2", "substituta": "cx2" }), "no lugar da unidade CX2."),
        (json!({ "sigla": "CX2", "substituta": "NAOHA" }), "não existe"),
    ] {
        liberar(&mut s, "unidade_apagar", &dados);
        let r = chamar(&mut s, "unidade_apagar", dados.clone());
        assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("substituta")), "{dados}: {r}");
        assert!(r["erro"].as_str().unwrap_or_default().contains(trecho), "{dados}: {r}");
    }
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'CX2'", []), 2);

    // Com a que fica no lugar: as duas peças passam para a PC (e viajam), e a CX2 sai.
    let com = json!({ "sigla": "CX2", "substituta": "pc" });
    liberar(&mut s, "unidade_apagar", &com);
    ok(&mut s, "unidade_apagar", com);
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'PC'", []), 2);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM unidade WHERE sigla = 'CX2'", []), 0);
    assert!(
        contar(
            c,
            "SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto' AND operacao = 'gravar' AND dados LIKE '%\"PC\"%'",
            []
        ) >= 2
    );
    let det = texto(c, "SELECT detalhes FROM auditoria WHERE acao = 'unidade.apagar' AND entidade_id = 'CX2'", []);
    assert!(det.contains("2 peças passaram para a unidade PC"), "{det}");

    // A UN fica; e a que vende quebrado não passa para uma inteira se alguma peça tem estoque quebrado.
    let un = json!({ "sigla": "UN", "substituta": "PC" });
    liberar(&mut s, "unidade_apagar", &un);
    let r = chamar(&mut s, "unidade_apagar", un);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("sigla")), "{r}");
    {
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE produto SET unidade = 'KG' WHERE nome = 'Lâmpada H4'", []).unwrap();
        let id = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
        crate::estoque::lancar(c, "disp", None, &id, 350, "ajuste", "teste").unwrap();
    }
    let kg = json!({ "sigla": "KG", "substituta": "PC" });
    liberar(&mut s, "unidade_apagar", &kg);
    let r = chamar(&mut s, "unidade_apagar", kg);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("substituta")), "{r}");
    assert!(r["erro"].as_str().unwrap_or_default().contains("quebrad"), "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM unidade WHERE sigla = 'KG'", []), 1);
}

/// 016 T074 (revisão Sonnet de 10/12, C1): da que vende quebrado para uma inteira, o estoque mínimo quebrado também
/// segura. Antes só o saldo era olhado: a peça em KG com mínimo 0,500 e saldo inteiro passava para PC, e depois nenhuma
/// gravação dela saía ("PC é contado inteiro" no mínimo), nem só para mudar o preço.
#[test]
fn t074_c1_minimo_quebrado_segura_a_troca_para_inteira() {
    let (mut s, _bia) = loja_com_bia();
    {
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE produto SET unidade = 'KG', estoque_minimo = 500 WHERE nome = 'Lâmpada H4'", []).unwrap();
        let id = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
        crate::estoque::lancar(c, "disp", None, &id, 2000, "ajuste", "teste").unwrap();
    }
    let kg = json!({ "sigla": "KG", "substituta": "PC" });
    liberar(&mut s, "unidade_apagar", &kg);
    let r = chamar(&mut s, "unidade_apagar", kg);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("substituta")), "{r}");
    assert!(r["erro"].as_str().unwrap_or_default().contains("quebrad"), "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM unidade WHERE sigla = 'KG'", []), 1);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'KG'", []), 1, "a peça continua em KG");
}

/// 016 T074 (revisão Sonnet de 10/12, C2): a unidade de fábrica apagada que volta (uma ficha antiga gravada, uma nota
/// com ela) volta como era de fábrica: a KG vende quebrado e se chama Quilo. Antes voltava inteira, com a sigla no
/// lugar do nome. A que a loja criou volta como antes (inteira, com a sigla).
#[test]
fn t074_c2_unidade_de_fabrica_volta_como_era() {
    let a = Banco::em_memoria().unwrap();
    for (sigla, descricao, fracionada) in [("KG", "Quilo", true), ("MT", "Metro", true), ("PC", "Peça", false)] {
        a.conn.execute("DELETE FROM unidade WHERE sigla = ?1", [sigla]).unwrap();
        crate::catalogo::unidades::garantir(&a.conn, sigla).unwrap();
        let (d, f): (String, bool) = a
            .conn
            .query_row("SELECT descricao, fracionada FROM unidade WHERE sigla = ?1", [sigla], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert_eq!((d.as_str(), f), (descricao, fracionada), "{sigla} volta como era de fábrica");
    }
    crate::catalogo::unidades::garantir(&a.conn, "ZZ9").unwrap();
    let (d, f): (String, bool) = a
        .conn
        .query_row("SELECT descricao, fracionada FROM unidade WHERE sigla = 'ZZ9'", [], |l| Ok((l.get(0)?, l.get(1)?)))
        .unwrap();
    assert_eq!((d.as_str(), f), ("ZZ9", false));
    // A lista de fábrica do núcleo é a mesma da migração 0009 (sigla, nome e se vende quebrado).
    let sql = include_str!("migracoes/0009_cadastro.sql");
    for (sigla, descricao, fracionada) in crate::catalogo::unidades::DE_FABRICA {
        let linha = format!("('{sigla}', '{descricao}', {})", u8::from(*fracionada));
        assert!(sql.contains(&linha), "{linha} não está na 0009");
    }
    assert_eq!(
        sql.matches("', 0)").count() + sql.matches("', 1)").count(),
        crate::catalogo::unidades::DE_FABRICA.len(),
        "a 0009 tem uma unidade que falta no núcleo"
    );
}

/// 016 T074 (revisão Sonnet de 10/12, C3): dois caixas. A unidade apagada no Caixa 1, com as peças passando para a
/// que fica no lugar, chega igual ao Caixa 2: a peça muda lá também e a unidade sai da lista dele.
#[test]
fn t074_c3_dois_caixas_a_unidade_apagada_chega_ao_outro() {
    let mut a = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "12345678", true).unwrap().id;
    crate::catalogo::unidades::salvar(&a.conn, "CX2", "Caixa com 2", false).unwrap();
    let mut f = produtos::ficha_nova(&a.conn).unwrap();
    f.nome = "Bateria 60Ah".into();
    f.custo = "150".into();
    f.unidade = "CX2".into();
    let peca = produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    let unidade_em = |x: &Banco| texto(&x.conn, "SELECT unidade FROM produto WHERE id = ?1", [&peca]);
    assert_eq!(unidade_em(&b), "CX2");
    assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM unidade WHERE sigla = 'CX2'", []), 1);

    let d = a.dispositivo.clone();
    produtos::apagar_unidade(&a.conn, &d, &u, "CX2", "PC").unwrap();
    trocar(&mut a, &mut b);
    for (nome, x) in [("Caixa 1", &a), ("Caixa 2", &b)] {
        assert_eq!(unidade_em(x), "PC", "{nome}: a peça passou para a PC");
        assert_eq!(contar(&x.conn, "SELECT COUNT(*) FROM unidade WHERE sigla = 'CX2'", []), 0, "{nome}: a CX2 saiu");
    }
}

/// 016 T074 (revisão 12 do Sonnet, C4): o serviço que usa a unidade também conta. Ele aparece no uso, segura o apagar
/// sem a que fica no lugar e passa para ela. Um `tipo <> 'servico'` no uso ou na troca deixaria o serviço com uma
/// unidade que não existe mais.
#[test]
fn t074_c4_servico_conta_no_uso_e_passa_para_a_que_fica() {
    let (mut s, _bia) = loja_com_bia();
    ok(&mut s, "unidade_salvar", json!({ "sigla": "HR", "descricao": "Hora", "fracionada": false }));
    {
        let c = &s.banco_para_teste().conn;
        c.execute("UPDATE produto SET unidade = 'HR', tipo = 'servico' WHERE nome = 'Lâmpada H4'", []).unwrap();
        assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'HR' AND tipo = 'servico'", []), 1);
        assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'HR'", []), 1, "só o serviço usa a HR");
    }
    assert_eq!(ok(&mut s, "unidade_uso", json!({ "sigla": "HR" }))["pecas"], 1, "o serviço conta no uso");
    let sem = json!({ "sigla": "HR" });
    liberar(&mut s, "unidade_apagar", &sem);
    let r = chamar(&mut s, "unidade_apagar", sem);
    assert_eq!((r["ok"].as_bool(), r["campo"].as_str()), (Some(false), Some("substituta")), "{r}");
    let com = json!({ "sigla": "HR", "substituta": "PC" });
    liberar(&mut s, "unidade_apagar", &com);
    let r = ok(&mut s, "unidade_apagar", com);
    assert_eq!((r["pecas"].as_i64(), r["substituta"].as_str()), (Some(1), Some("PC")), "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE unidade = 'HR'", []), 0, "nada ficou na HR apagada");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE nome = 'Lâmpada H4' AND unidade = 'PC'", []), 1);
}

/// 016 T075 (pedido do proprietário de 09/12/2026, decisão "Some de tudo"): apagar uma peça é sempre do gerente (a
/// senha dele). A que nunca foi usada sai de vez. A que tem história (aqui, estoque) fica no banco com a marca: some
/// da busca, até com "mostrar desativadas", e do leitor; perde o código de barras (que pode ir para uma peça nova);
/// não muda mais pela ficha nem pelo estoque; e a ficha dela ainda abre (link da história) dizendo que foi apagada.
#[test]
fn t075_apagar_peca_some_de_tudo_e_a_historia_fica() {
    let (mut s, _bia) = loja_com_bia();
    let id_de = |s: &mut crate::Servico, nome: &str| {
        texto(&s.banco_para_teste().conn, "SELECT id FROM produto WHERE nome = ?1", [nome])
    };
    let nunca = id_de(&mut s, "Filtro de óleo");
    let usada = id_de(&mut s, "Lâmpada H4");
    s.banco_para_teste()
        .conn
        .execute("UPDATE produto SET codigo_barras = '7891234567895' WHERE id = ?1", [&usada])
        .unwrap();
    crate::catalogo::codigos::refazer_indice(&s.banco_para_teste().conn, &usada).unwrap();
    assert_eq!(ok(&mut s, "produto_por_codigo", json!({ "texto": "7891234567895" }))["repetidos"], 1);

    // Só com a senha do gerente.
    let d = json!({ "id": nunca });
    so_o_gerente(&chamar(&mut s, "produto_apagar", d.clone()), "apagar uma peça");
    assert_eq!(contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM produto WHERE id = ?1", [&nunca]), 1);

    // A nunca usada sai de vez, com o registro.
    liberar(&mut s, "produto_apagar", &d);
    let r = ok(&mut s, "produto_apagar", d);
    assert_eq!(r["deVez"], true, "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE id = ?1", [&nunca]), 0);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto_apagado", []), 0);
    let det = texto(c, "SELECT detalhes FROM auditoria WHERE acao = 'produto.apagar' AND entidade_id = ?1", [&nunca]);
    assert!(det.contains("Filtro de óleo"), "{det}");

    // A que tem história fica, marcada, e some de tudo.
    let d = json!({ "id": usada });
    liberar(&mut s, "produto_apagar", &d);
    let r = ok(&mut s, "produto_apagar", d.clone());
    assert_eq!(r["deVez"], false, "{r}");
    let c = &s.banco_para_teste().conn;
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM produto WHERE id = ?1 AND ativo = 0 AND codigo_barras = ''", [&usada]),
        1
    );
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto_apagado WHERE produto_id = ?1", [&usada]), 1);
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto_apagado' AND instr(chave, ?1) > 0", [&usada]),
        1,
        "a marca viaja"
    );
    for inativas in [false, true] {
        let b = ok(&mut s, "produtos_buscar", json!({ "texto": "lampada", "inativas": inativas }));
        assert!(b["itens"].as_array().unwrap().is_empty(), "inativas={inativas}: {b}");
    }
    assert_eq!(ok(&mut s, "produto_por_codigo", json!({ "texto": "7891234567895" }))["repetidos"], 0);
    let f = ok(&mut s, "produto_abrir", json!({ "id": usada }));
    assert_eq!((f["apagada"].as_bool(), f["nome"].as_str()), (Some(true), Some("Lâmpada H4")), "{f}");

    // Não muda mais: nem a ficha (nem para voltar a ativa), nem o estoque; e apagar de novo diz que já foi.
    let mut f2 = f.clone();
    f2["ativo"] = json!(true);
    let r = chamar(&mut s, "produto_salvar", f2);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["erro"].as_str().unwrap_or_default().contains("apagada"), "{r}");
    let aj = json!({ "produtoId": usada, "quantidade": "3", "motivo": "conferência" });
    liberar(&mut s, "estoque_ajustar", &aj);
    let r = chamar(&mut s, "estoque_ajustar", aj);
    assert!(r["erro"].as_str().unwrap_or_default().contains("apagada"), "{r}");
    liberar(&mut s, "produto_apagar", &d);
    let r = chamar(&mut s, "produto_apagar", d);
    assert!(r["erro"].as_str().unwrap_or_default().contains("já foi apagada"), "{r}");
    assert_eq!(
        contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM auditoria WHERE acao = 'produto.apagar'", []),
        2
    );
}

/// 016 T075: a peça em que outra foi juntada fica (a junção não se desfaz), com a explicação.
#[test]
fn t075_a_peca_que_recebeu_uma_juntada_nao_se_apaga() {
    let (mut s, _bia) = loja_com_bia();
    let (k, d) = {
        let c = &s.banco_para_teste().conn;
        let k = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
        let d = texto(c, "SELECT id FROM produto WHERE nome = 'Filtro de óleo'", []);
        c.execute(
            "INSERT INTO produto_juncao (produto_id, para_id, em) VALUES (?1, ?2, '2026-12-09T00:00:00Z')",
            [&d, &k],
        )
        .unwrap();
        (k, d)
    };
    let dados = json!({ "id": k });
    liberar(&mut s, "produto_apagar", &dados);
    let r = chamar(&mut s, "produto_apagar", dados);
    assert_eq!(r["ok"], false, "{r}");
    assert!(r["erro"].as_str().unwrap_or_default().contains("junção não se desfaz"), "{r}");
    assert_eq!(contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM produto_apagado", []), 0);
    // A juntada (já desativada) pode ser apagada: tem a junção como história, então fica com a marca.
    let dados = json!({ "id": d });
    liberar(&mut s, "produto_apagar", &dados);
    assert_eq!(ok(&mut s, "produto_apagar", dados)["deVez"], false);
}

/// 016 T075: a peça apagada que fica (com história) sai do índice de códigos e das candidatas da compra por XML:
/// o código de barras dela não fica no índice, e o código original dela não deixa a outra peça com o mesmo
/// código original "ambígua" (a nota ligaria sozinha à que sobrou).
#[test]
fn t075_apagada_sai_do_indice_e_das_candidatas_da_compra() {
    let (mut s, _bia) = loja_com_bia();
    let (filtro, lampada) = {
        let c = &s.banco_para_teste().conn;
        let filtro = texto(c, "SELECT id FROM produto WHERE nome = 'Filtro de óleo'", []);
        let lampada = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
        c.execute("UPDATE produto SET codigo_original = 'FAB-775' WHERE id IN (?1, ?2)", [&filtro, &lampada]).unwrap();
        c.execute("UPDATE produto SET codigo_barras = '7891234567895' WHERE id = ?1", [&lampada]).unwrap();
        for id in [&filtro, &lampada] {
            crate::catalogo::codigos::refazer_indice(c, id).unwrap();
        }
        let compacto = crate::texto::compactar("FAB-775");
        let mut antes = crate::catalogo::codigos::candidatos_por_codigo_original(c, &compacto).unwrap();
        antes.sort();
        let mut as_duas = vec![filtro.clone(), lampada.clone()];
        as_duas.sort();
        assert_eq!(antes, as_duas, "antes de apagar, as duas são candidatas");
        (filtro, lampada)
    };
    let d = json!({ "id": lampada });
    liberar(&mut s, "produto_apagar", &d);
    assert_eq!(ok(&mut s, "produto_apagar", d)["deVez"], false, "a lâmpada tem estoque inicial: fica marcada");
    let c = &s.banco_para_teste().conn;
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM produto WHERE id = ?1 AND instr(codigos, '7891234567895') > 0", [&lampada]),
        0,
        "o código de barras sai do índice"
    );
    let compacto = crate::texto::compactar("FAB-775");
    assert_eq!(crate::catalogo::codigos::candidatos_por_codigo_original(c, &compacto).unwrap(), vec![filtro]);
}

/// 016 T075 (revisão Sonnet, 10/12): a peça apagada que fica solta os GTINs e os códigos dos fornecedores (a próxima
/// compra com o mesmo código não cai nela) e não aparece como "a mesma peça" pela descrição da nota.
#[test]
fn t075_apagada_solta_gtin_e_fornecedor_e_sai_da_busca_por_descricao() {
    let (mut s, _bia) = loja_com_bia();
    let lampada = {
        let c = &s.banco_para_teste().conn;
        let lampada = texto(c, "SELECT id FROM produto WHERE nome = 'Lâmpada H4'", []);
        let forn = texto(c, "SELECT id FROM pessoa WHERE nome = 'Distribuidora Sul'", []);
        c.execute(
            "INSERT INTO produto_gtin (id, produto_id, gtin, criado_em) VALUES ('g-t075', ?1, '7891234567895', '')",
            [&lampada],
        )
        .unwrap();
        c.execute(
            "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, atualizado_em)
             VALUES (?1, 'LH4', 'LH-4', ?2, '2026-12-10T00:00:00Z')",
            [&forn, &lampada],
        )
        .unwrap();
        let antes = crate::catalogo::codigos::pecas_por_descricao_compacta(c, "LAMPADA H4").unwrap();
        assert_eq!(antes, vec![lampada.clone()], "antes de apagar, a descrição acha a lâmpada");
        lampada
    };
    let d = json!({ "id": lampada });
    liberar(&mut s, "produto_apagar", &d);
    assert_eq!(ok(&mut s, "produto_apagar", d)["deVez"], false, "a lâmpada tem estoque inicial: fica marcada");
    let c = &s.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM produto_gtin WHERE produto_id = ?1", [&lampada]), 0, "o GTIN se solta");
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM produto_fornecedor WHERE produto_id = ?1", [&lampada]),
        0,
        "o código do fornecedor se solta"
    );
    assert!(
        crate::catalogo::codigos::pecas_por_descricao_compacta(c, "LAMPADA H4").unwrap().is_empty(),
        "a apagada não é \"a mesma peça\" da nota"
    );
}

/// 016 T075: a peça nunca vendida aqui não sai de vez se estiver numa venda guardada para continuar depois
/// (recuperação, 0028) nem se a loja tem outros caixas (A7.2: pode estar numa venda sem rede noutro caixa).
/// Fica com a marca de apagada, e a venda guardada ou o outro caixa ainda acham a peça pelo id.
#[test]
fn t075_peca_em_trabalho_guardado_ou_com_outros_caixas_fica_marcada() {
    for caso in ["trabalho", "outro caixa", "alteração de outro caixa"] {
        let (mut s, _bia) = loja_com_bia();
        let id = {
            let c = &s.banco_para_teste().conn;
            let id = texto(c, "SELECT id FROM produto WHERE nome = 'Filtro de óleo'", []);
            if caso == "alteração de outro caixa" {
                // Sem `sync_par`: o outro caixa só aparece pelas alterações que mandou (A7.2, a 2ª metade da regra).
                c.execute(
                    "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando)
                     VALUES ('alt-t075', 'pessoa', '[\"p-t075\"]', 'gravar', '{}', 'caixa-2', '2026-12-10T00:00:00Z')",
                    [],
                )
                .unwrap();
            } else if caso == "trabalho" {
                c.execute(
                    "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, estado_json, resumo_sha256,
                                           criado_em, atualizado_em)
                     VALUES ('trab-t075', 'u', 'disp', 'venda', ?1, 'x', '2026-12-10T00:00:00Z', '2026-12-10T00:00:00Z')",
                    [format!("{{\"itens\":[{{\"produtoId\":\"{id}\",\"quantidade\":\"1\"}}]}}")],
                )
                .unwrap();
            } else {
                c.execute("INSERT INTO sync_par (dispositivo, nome) VALUES ('caixa-2', 'Caixa 2')", []).unwrap();
            }
            id
        };
        let d = json!({ "id": id });
        liberar(&mut s, "produto_apagar", &d);
        let r = ok(&mut s, "produto_apagar", d);
        assert_eq!(r["deVez"], false, "{caso}: {r}");
        let c = &s.banco_para_teste().conn;
        assert_eq!(contar(c, "SELECT COUNT(*) FROM produto WHERE id = ?1 AND ativo = 0", [&id]), 1, "{caso}");
        assert_eq!(contar(c, "SELECT COUNT(*) FROM produto_apagado WHERE produto_id = ?1", [&id]), 1, "{caso}");
    }
}
