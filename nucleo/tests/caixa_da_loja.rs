//! 016 T076 (D-T076, pedido do proprietário de 09/12/2026): o "Caixa da loja toda". Um caixa só para a loja: o
//! computador da gaveta abre, fecha e faz sangria e suprimento; os outros só vendem, no caixa da gaveta. Dois
//! computadores trocando dados sem rede de verdade (como em `caixas.rs`), com dados de mentira.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{
    caixa, comissoes, config, devolucoes, impressao, pessoas, produtos, receber, sync, usuarios, vendas,
};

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

fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..5 {
        if levar(a, b) + levar(b, a) == 0 {
            return;
        }
    }
    panic!("os caixas não pararam de trocar");
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// O computador `outro` conversou direto com `b` e informou a estrutura `esquema` (como a troca de dados grava).
fn conhecido(b: &Banco, outro: &Banco, nome: &str, esquema: i64) {
    b.conn
        .execute(
            "INSERT OR REPLACE INTO sync_par (dispositivo, nome, esquema, compativel_em) VALUES (?1, ?2, ?3, datetime('now'))",
            rusqlite::params![outro.dispositivo, nome, esquema],
        )
        .unwrap();
}

/// A loja com dois computadores: A (Caixa 1) e B (Caixa 2), a gerente Ana, uma peça com estoque; os dois já se
/// conhecem na versão nova (estrutura 37).
fn loja() -> (Banco, Banco, String, String) {
    let mut a = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    usuarios::definir_gerente(&a.conn, &u.id, true).unwrap();
    config::gravar(&a.conn, "loja_nome", "Loja de Teste").unwrap();
    config::gravar(&a.conn, "caixa_nome", "Caixa 1").unwrap();
    let mut f = produtos::ficha_nova(&a.conn).unwrap();
    f.nome = "Filtro de óleo".into();
    f.custo = "40".into();
    f.estoque_inicial = "20".into();
    // Preço de revenda fixo em 100, para as vendas de teste pagarem o valor exato (Pix não dá troco).
    f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "100".into(), ..Default::default() }];
    let p = produtos::salvar(&a.conn, &a.dispositivo, &u.id, &f).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    config::gravar(&b.conn, "caixa_nome", "Caixa 2").unwrap();
    conhecido(&a, &b, "Caixa 2", 37);
    conhecido(&b, &a, "Caixa 1", 37);
    (a, b, u.id, p)
}

/// A gaveta fica em A (a opção ligada em A) e a chave chega a B.
fn ligar_em_a(a: &mut Banco, b: &mut Banco, u: &str) {
    let gaveta = a.dispositivo.clone();
    caixa::salvar_gaveta(&a.conn, &a.dispositivo, u, &gaveta).unwrap();
    trocar(a, b);
}

fn entrada(p: &str, forma: &str, valor: &str) -> vendas::VendaEntrada {
    vendas::VendaEntrada {
        itens: vec![vendas::ItemEntrada { produto_id: p.into(), quantidade: "1".into(), ..Default::default() }],
        tabela: 1,
        pagamentos: vec![vendas::PagamentoEntrada { forma: forma.into(), valor: valor.into(), ..Default::default() }],
        ..Default::default()
    }
}

fn erro(r: Result<impl std::fmt::Debug, rustinho_nucleo::erro::Erro>) -> String {
    format!("{:?}", r.expect_err("devia recusar"))
}

/// 1. Ligar a opção grava a chave da loja, que viaja para o outro computador; o comando é só do gerente.
#[test]
fn t076_ligar_viaja_e_e_do_gerente() {
    let (mut a, mut b, u, _) = loja();
    assert_eq!(caixa::gaveta_da_loja(&b.conn).unwrap(), None);
    ligar_em_a(&mut a, &mut b, &u);
    assert_eq!(caixa::gaveta_da_loja(&b.conn).unwrap().as_deref(), Some(a.dispositivo.as_str()));
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM auditoria WHERE acao = 'caixa.loja_toda'"), 1);
    let c = caixa::COMANDOS.iter().find(|c| c.nome == "caixa_loja_salvar").expect("o comando existe");
    assert!(matches!(c.classe, rustinho_nucleo::despacho::Classe::Gerente("caixa_loja")), "só o gerente");
}

/// 2. B vende no caixa da gaveta (antes: "Abra o caixa antes de vender."); a venda guarda o computador de quem vendeu
/// (P4) e aparece por usuário no fechamento.
#[test]
fn t076_outro_computador_vende_no_caixa_da_loja() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    trocar(&mut a, &mut b);
    let v = vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    let (sid, nome): (String, String) = b
        .conn
        .query_row("SELECT sessao_id, caixa_nome FROM venda WHERE id = ?1", [&v], |l| Ok((l.get(0)?, l.get(1)?)))
        .unwrap();
    assert_eq!(sid, sessao, "a venda entra no caixa da loja");
    assert_eq!(nome, "Caixa 2", "o comprovante mostra o computador de quem vendeu");
    trocar(&mut a, &mut b);
    let r = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!(r.vendas, 1);
    assert_eq!(r.por_usuario.len(), 1, "{:?}", r.por_usuario);
    assert_eq!((r.por_usuario[0].usuario.as_str(), r.por_usuario[0].computador.as_str()), ("Ana", "Caixa 2"));
    assert_eq!(r.por_usuario[0].vendas, 1);
    // O fechamento impresso também traz quem vendeu e em que computador.
    let html = rustinho_nucleo::impressao::caixa(&a.conn, &sessao).unwrap();
    assert!(
        html.contains("<b>Vendas por usuário</b>") && html.contains("Ana · Caixa 2</td><td class=\"num\">1 (R$ "),
        "a impressão do caixa sem as vendas por usuário:\n{html}"
    );
}

/// 3. Sem a abertura da gaveta recebida, B não vende nem recebe, com a mensagem nova (P2).
#[test]
fn t076_sem_a_abertura_nao_vende() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    // A abertura ainda não chegou a B.
    let e = erro(vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "pix", "100")));
    assert!(e.contains("O caixa da loja ainda não está aberto") && e.contains("Caixa 1"), "{e}");
    let e = erro(receber::receber(&b.conn, &b.dispositivo, &u, &receber::ReceberEntrada::default()));
    assert!(e.contains("O caixa da loja ainda não está aberto"), "{e}");
}

/// 4. Fora da gaveta: abrir, sangria, suprimento, a prévia e o fechamento são recusados.
#[test]
fn t076_fora_da_gaveta_nao_abre_nem_fecha() {
    let (mut a, mut b, u, _) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let e = erro(caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0"));
    assert!(e.contains("O caixa da loja fica no Caixa 1"), "{e}");
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "100").unwrap();
    trocar(&mut a, &mut b);
    for r in [
        caixa::movimentar(&b.conn, &b.dispositivo, &u, "sangria", "10", "banco").err(),
        caixa::movimentar(&b.conn, &b.dispositivo, &u, "suprimento", "10", "troco").err(),
        caixa::previa_fechar(&b.conn, &b.dispositivo, "100").err(),
        caixa::fechar(&b.conn, &b.dispositivo, &u, "100", "").err(),
    ] {
        let e = format!("{:?}", r.expect("devia recusar"));
        assert!(e.contains("O caixa da loja fica no Caixa 1"), "{e}");
    }
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM caixa_movimento"), 0);
}

/// 5. A venda que chega depois do fechamento entra no caixa fechado, marcada "chegou depois", e a diferença contada
/// não muda (P3).
#[test]
fn t076_venda_que_chega_depois_nao_muda_a_diferenca() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    trocar(&mut a, &mut b);
    vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    // Uma venda em Pix feita na própria gaveta antes de fechar: está no fechamento, não "chegou depois".
    vendas::concluir(&a.conn, &a.dispositivo, &u, &entrada(&p, "pix", "100")).unwrap();
    // A fecha antes de a venda de B chegar: conta só os 50 do troco.
    caixa::fechar(&a.conn, &a.dispositivo, &u, "50", "").unwrap();
    let antes = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!((antes.vendas, antes.diferenca_centavos, antes.chegou_depois), (1, 0, 0));
    trocar(&mut a, &mut b);
    let depois = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!(depois.vendas, 2, "a venda de B entra no caixa fechado");
    assert_eq!(depois.chegou_depois, 1, "só a de B fica marcada \"chegou depois\"");
    assert_eq!(depois.chegou_depois_total, "100,00", "o valor que chegou depois é só o da venda de B");
    assert_eq!(antes.chegou_depois_total, "0,00", "antes de a venda de B chegar, nada chegou depois");
    assert_eq!(depois.diferenca_centavos, 0, "a diferença contada não muda");
    assert_eq!(depois.esperado, antes.esperado, "o esperado é o do fechamento");
    // A impressão do fechamento avisa o que chegou depois.
    let impresso = rustinho_nucleo::impressao::caixa(&a.conn, &sessao).unwrap();
    assert!(impresso.contains("Chegou depois do fechamento: 1 venda (R$ "), "{impresso}");
    assert!(impresso.contains("fora da conferência do dinheiro"), "{impresso}");
    // B, sem o caixa da loja aberto, não vende mais.
    let e = erro(vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "pix", "100")));
    assert!(e.contains("O caixa da loja ainda não está aberto"), "{e}");
}

/// 016 T097 (análise 37, achado 7): o recebimento do crediário feito em B que chega depois do fechamento em A entra no
/// caixa fechado marcado "chegou depois", como a venda (5.), e a diferença contada não muda. O recebido em A antes do
/// fechamento não é marcado.
#[test]
fn t097_recebimento_que_chega_depois_fica_marcado() {
    let (mut a, mut b, u, _) = loja();
    let mut f = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    f.nome = "Zé da Silva".into();
    let cliente = pessoas::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let contas = receber::lancar(
        &a.conn,
        &a.dispositivo,
        &u,
        &receber::LancamentoEntrada {
            cliente_id: cliente.clone(),
            descricao: "caderno".into(),
            valor: "120".into(),
            parcelas: 2,
            primeiro_vencimento: String::new(),
        },
    )
    .unwrap();
    assert_eq!(contas.len(), 2);
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    // A 1ª parcela é recebida em A com o caixa aberto: ela é do fechamento, nunca "chegou depois".
    receber::receber(
        &a.conn,
        &a.dispositivo,
        &u,
        &receber::ReceberEntrada {
            cliente_id: cliente.clone(),
            contas: vec![contas[0].clone()],
            forma: "pix".into(),
            ..Default::default()
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);
    receber::receber(
        &b.conn,
        &b.dispositivo,
        &u,
        &receber::ReceberEntrada {
            cliente_id: cliente,
            contas: vec![contas[1].clone()],
            forma: "pix".into(),
            ..Default::default()
        },
    )
    .unwrap();
    caixa::fechar(&a.conn, &a.dispositivo, &u, "50", "").unwrap();
    let antes = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!((antes.recebimentos, antes.recebido_depois, antes.diferenca_centavos), (1, 0, 0));
    trocar(&mut a, &mut b);
    let depois = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!(depois.recebimentos, 2, "o recebimento de B entra no caixa fechado");
    assert_eq!(depois.recebido_depois, 1, "só o de B fica marcado \"chegou depois\"");
    assert_eq!(depois.recebido_depois_total, "60,00");
    assert_eq!(depois.chegou_depois, 0, "não é venda");
    assert_eq!(depois.diferenca_centavos, 0, "a diferença contada não muda");
    let impresso = rustinho_nucleo::impressao::caixa(&a.conn, &sessao).unwrap();
    assert!(
        impresso.contains("Chegou depois do fechamento: 1 recebimento do crediário (R$ 60,00), fora da conferência"),
        "{impresso}"
    );
}

/// 6. Cancelar em B uma venda do caixa da loja: em Pix, cancela no caixa da loja (não é "de fora"); em dinheiro, é
/// recusado, porque o dinheiro só sai na gaveta (P1). A devolução em dinheiro e a conta paga pela gaveta também.
#[test]
fn t076_dinheiro_so_sai_na_gaveta() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    trocar(&mut a, &mut b);
    let pix = vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "pix", "100")).unwrap();
    assert_eq!(caixa::sessao_de_fora(&b.conn, &b.dispositivo, Some(&sessao)).unwrap(), None);
    vendas::cancelar(&b.conn, &b.dispositivo, &u, &pix, "desistiu").unwrap();
    assert_eq!(contar(&b, "SELECT cancelado_apos_fechar FROM venda WHERE situacao = 'cancelada'"), 0);
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM movimento_conta WHERE tipo = 'caixa_fechado'"), 0);
    let din = vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    let e = erro(vendas::cancelar(&b.conn, &b.dispositivo, &u, &din, "desistiu"));
    assert!(e.contains("Dinheiro só entra e sai na gaveta") && e.contains("Caixa 1"), "{e}");
    // A devolução em dinheiro fora da gaveta: recusada; em vale-troca, pode.
    let item = devolucoes::da_venda(&b.conn, &din).unwrap().itens[0].venda_item_id.clone();
    let dev = |destino: &str| devolucoes::Entrada {
        venda_id: din.clone(),
        itens: vec![devolucoes::ItemEntrada {
            venda_item_id: item.clone(),
            quantidade: "1".into(),
            defeito: false,
            ..Default::default()
        }],
        destino: destino.into(),
        motivo: "não serviu".into(),
        ..Default::default()
    };
    let e = erro(devolucoes::devolver(&b.conn, &b.dispositivo, &u, &dev("dinheiro")));
    assert!(e.contains("Dinheiro só entra e sai na gaveta"), "{e}");
    devolucoes::devolver(&b.conn, &b.dispositivo, &u, &dev("vale")).unwrap();
    // Na gaveta (A), a venda em dinheiro se cancela como sempre.
    let din_a = vendas::concluir(&a.conn, &a.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    vendas::cancelar(&a.conn, &a.dispositivo, &u, &din_a, "desistiu").unwrap();
}

#[test]
fn din05_desfazer_devolucao_em_dinheiro_so_na_gaveta() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    let venda = vendas::concluir(&a.conn, &a.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    let item = devolucoes::da_venda(&a.conn, &venda).unwrap().itens[0].venda_item_id.clone();
    let id = devolucoes::devolver(
        &a.conn,
        &a.dispositivo,
        &u,
        &devolucoes::Entrada {
            venda_id: venda,
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
            destino: "dinheiro".into(),
            motivo: "troca".into(),
            ..Default::default()
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);
    let e = erro(devolucoes::desfazer(&b.conn, &b.dispositivo, &u, &id, "engano"));
    assert!(e.contains("Dinheiro só entra e sai na gaveta"), "{e}");
    assert_eq!(caixa::resumo(&b.conn, &sessao).unwrap().esperado, "50,00");
    devolucoes::desfazer(&a.conn, &a.dispositivo, &u, &id, "engano").unwrap();
    assert_eq!(caixa::resumo(&a.conn, &sessao).unwrap().esperado, "150,00");
}

#[test]
fn din05_estornar_pagamento_da_gaveta_so_nela() {
    use rustinho_nucleo::pagar;
    let (mut a, mut b, u, _) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    let conta = pagar::lancar(
        &a.conn,
        &a.dispositivo,
        &u,
        &pagar::LancamentoEntrada {
            descricao: "Teste".into(),
            categoria_id: "cat-aluguel".into(),
            valor: "20".into(),
            ..Default::default()
        },
    )
    .unwrap()
    .remove(0);
    let id = pagar::pagar(
        &a.conn,
        &a.dispositivo,
        &u,
        &pagar::PagamentoEntrada {
            conta_id: conta,
            valor: "20".into(),
            forma: "dinheiro".into(),
            origem: "gaveta".into(),
            ..Default::default()
        },
    )
    .unwrap();
    trocar(&mut a, &mut b);
    let e = erro(pagar::estornar(&b.conn, &b.dispositivo, &u, &id, "engano"));
    assert!(e.contains("Dinheiro só entra e sai na gaveta"), "{e}");
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM movimento_conta WHERE tipo = 'caixa_fechado'"), 0);
    pagar::estornar(&a.conn, &a.dispositivo, &u, &id, "engano").unwrap();
    assert_eq!(caixa::resumo(&a.conn, &sessao).unwrap().esperado, "50,00");
}

/// 7. Com o caixa da loja aberto, a opção não desliga nem troca a gaveta.
#[test]
fn t076_nao_muda_com_o_caixa_aberto() {
    let (mut a, mut b, u, _) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    let e = erro(caixa::salvar_gaveta(&a.conn, &a.dispositivo, &u, ""));
    assert!(e.contains("Feche-o antes"), "{e}");
    let e = erro(caixa::salvar_gaveta(&a.conn, &a.dispositivo, &u, &b.dispositivo));
    assert!(e.contains("Feche-o antes"), "{e}");
    caixa::fechar(&a.conn, &a.dispositivo, &u, "0", "").unwrap();
    caixa::salvar_gaveta(&a.conn, &a.dispositivo, &u, "").unwrap();
    assert_eq!(caixa::gaveta_da_loja(&a.conn).unwrap(), None);
}

/// 8. A opção não liga enquanto houver um computador da loja numa versão antiga (estrutura 36).
#[test]
fn t076_nao_liga_com_computador_antigo() {
    let (a, b, u, _) = loja();
    conhecido(&a, &b, "Caixa 2", 36);
    let e = erro(caixa::salvar_gaveta(&a.conn, &a.dispositivo, &u, &a.dispositivo));
    assert!(e.contains("O Caixa 2 ainda está numa versão antiga"), "{e}");
    assert_eq!(caixa::gaveta_da_loja(&a.conn).unwrap(), None);
    // Um computador que não existe não vira gaveta.
    conhecido(&a, &b, "Caixa 2", 37);
    let e = erro(caixa::salvar_gaveta(&a.conn, &a.dispositivo, &u, "nao-existe"));
    assert!(e.contains("Escolha o computador da gaveta"), "{e}");
}

/// 9. Quem já estava com o caixa próprio aberto quando a opção ligou termina nele.
#[test]
fn t076_caixa_proprio_aberto_continua() {
    let (mut a, mut b, u, p) = loja();
    let proprio = caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    trocar(&mut a, &mut b);
    ligar_em_a(&mut a, &mut b, &u);
    caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "0").unwrap();
    trocar(&mut a, &mut b);
    let v = vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "dinheiro", "100")).unwrap();
    let sid: String = b.conn.query_row("SELECT sessao_id FROM venda WHERE id = ?1", [&v], |l| l.get(0)).unwrap();
    assert_eq!(sid, proprio, "a venda fica no caixa próprio, ainda aberto");
    // Fechado o próprio, B passa ao caixa da loja e não abre outro.
    caixa::fechar(&b.conn, &b.dispositivo, &u, "100", "").unwrap();
    let e = erro(caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0"));
    assert!(e.contains("O caixa da loja fica no Caixa 1"), "{e}");
}

/// 10. A estrutura 37 tem a tabela do fechamento (local: não viaja).
#[test]
fn t076_estrutura_tem_o_fechamento() {
    let a = Banco::em_memoria().unwrap();
    assert_eq!(
        contar(&a, "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'caixa_fechamento_venda'"),
        1
    );
    assert_eq!(sync::ESQUEMA_CAIXA_DA_LOJA, 37);
}

// ---------------------------------------------------------------------------
// A venda grande que chega em partes (D54-2): mais mudanças do que cabem numa resposta da troca.
// ---------------------------------------------------------------------------

/// Quantas mudanças cabem numa resposta. No programa são 200 (uma venda de umas 100 linhas passa disso).
const RESPOSTA: i64 = 30;

/// B vende `itens` (a peça e a quantidade de linhas) por R$ `total`, com R$ 300 no Pix e o resto em dinheiro, e R$ 100 de
/// troco. Devolve o id da venda.
fn venda_grande(b: &Banco, u: &str, itens: &[(&str, usize)], total: i64) -> String {
    let mut e = entrada(itens[0].0, "pix", "300");
    e.itens = itens
        .iter()
        .flat_map(|(p, linhas)| std::iter::repeat_n(*p, *linhas))
        .map(|p| vendas::ItemEntrada { produto_id: p.into(), quantidade: "1".into(), ..Default::default() })
        .collect();
    let dinheiro = (total - 300 + 100).to_string();
    e.pagamentos.push(vendas::PagamentoEntrada { forma: "dinheiro".into(), valor: dinheiro, ..Default::default() });
    vendas::concluir(&b.conn, &b.dispositivo, u, &e).unwrap()
}

fn ultima_mudanca(b: &Banco) -> i64 {
    contar(b, "SELECT COALESCE(MAX(seq), 0) FROM alteracao")
}

/// O que B gravou depois de `desde`, na ordem.
fn novidades(b: &Banco, desde: i64) -> Vec<sync::Alteracao> {
    let (lista, mais) = sync::alteracoes_desde(&b.conn, desde, 10_000).unwrap();
    assert!(!mais);
    lista
}

/// O fechamento do caixa da loja com uma venda de outro computador pela metade: a venda (com o troco) já está aqui e os
/// pagamentos ainda não. Antes, o esperado saía sem o dinheiro dela e com o troco descontado, ficava gravado assim, e a
/// venda nunca aparecia como a que chegou depois. Agora ela só conta quando chega inteira.
#[test]
fn a_venda_pela_metade_nao_entra_no_fechamento() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    // Uma venda pequena do outro computador, inteira: esta conta.
    trocar(&mut a, &mut b);
    vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "dinheiro", "120")).unwrap();
    trocar(&mut a, &mut b);
    let desde = ultima_mudanca(&b);
    let venda = venda_grande(&b, &u, &[(&p, 20)], 2000);

    // A resposta da troca corta a venda no meio, porque ela não cabe inteira.
    let (primeira, mais) = sync::alteracoes_desde(&b.conn, desde, RESPOSTA).unwrap();
    assert!(mais && primeira.iter().any(|x| x.tabela == "venda"), "a venda vai em partes");
    assert!(!primeira.iter().any(|x| x.tabela == "venda_pagamento"), "e os pagamentos ficam para depois");
    let todas = novidades(&b, desde);
    let ate_o_primeiro_pagamento = todas.iter().position(|x| x.tabela == "venda_pagamento").unwrap() + 1;
    for partes in [&primeira[..], &todas[..ate_o_primeiro_pagamento]] {
        sync::aplicar(&mut a.conn, partes).unwrap();
        assert_eq!(contar(&a, &format!("SELECT COUNT(*) FROM venda WHERE id = '{venda}'")), 1, "a venda já está aqui");
        let r = caixa::resumo(&a.conn, &sessao).unwrap();
        assert_eq!(r.esperado, "150,00", "o esperado não conta uma parte da venda");
        assert_eq!((r.vendas, r.total_vendido.as_str(), r.troco.as_str()), (1, "100,00", "20,00"));
        assert_eq!(r.por_forma.iter().map(|f| f.valor_centavos).sum::<i64>(), 10_000, "{:?}", r.por_forma);
        assert_eq!(r.por_usuario.iter().map(|x| x.vendas).sum::<i64>(), 1, "{:?}", r.por_usuario);
        let previa = caixa::previa_fechar(&a.conn, &a.dispositivo, "1.850").unwrap();
        assert_eq!((previa.esperado.as_str(), previa.diferenca.as_str()), ("150,00", "1.700,00"));
        // E quem conta o dinheiro fica sabendo dela, no resumo, na prévia e no papel.
        assert_eq!((r.chegando, r.chegando_total.as_str()), (1, "2.000,00"));
        assert_eq!((previa.chegando, previa.chegando_total.as_str()), (1, "2.000,00"));
        assert!(papel(&a, &sessao).contains(CHEGANDO), "{}", papel(&a, &sessao));
    }

    // O caixa fecha (não pode ficar preso à troca), com o dinheiro da venda grande já na gaveta: sobra, e a sobra é
    // explicada quando o resto chega.
    caixa::fechar(&a.conn, &a.dispositivo, &u, "1.850", "").unwrap();
    assert_eq!(caixa::resumo(&a.conn, &sessao).unwrap().chegou_depois, 0, "ainda pela metade: não aparece");
    let historico = "SELECT COUNT(*) FROM auditoria WHERE acao = 'caixa.fechar' AND detalhes LIKE
                     '%Ainda chegando de outro computador, fora do esperado: 1 venda (R$ 2.000,00)%'";
    assert_eq!(contar(&a, historico), 1, "o histórico do fechamento diz que ela ficou de fora");
    trocar(&mut a, &mut b);
    let r = caixa::resumo(&a.conn, &sessao).unwrap();
    assert_eq!((r.esperado.as_str(), r.diferenca.as_str()), ("150,00", "1.700,00"), "o fechamento não muda");
    assert_eq!(
        (r.chegou_depois, r.chegou_depois_total.as_str()),
        (1, "2.000,00"),
        "e a venda aparece como a que chegou"
    );
    assert_eq!((r.vendas, r.total_vendido.as_str(), r.troco.as_str()), (2, "2.100,00", "120,00"));
    assert_eq!((r.chegando, r.chegando_total.as_str()), (0, "0,00"));
    assert!(!papel(&a, &sessao).contains("Ainda chegando"), "chegou toda");
}

const CHEGANDO: &str = "Ainda chegando de outro computador: 1 venda (R$ 2.000,00), fora da conferência do dinheiro.";

/// O papel do fechamento do caixa.
fn papel(b: &Banco, sessao: &str) -> String {
    impressao::caixa(&b.conn, sessao).unwrap()
}

/// A comissão com uma venda do período pela metade: antes, saía da parte que chegou e ficava numa conta a pagar. Agora é
/// recusada, sem gravar nada, dizendo qual é a venda; com ela inteira, fecha o valor certo.
#[test]
fn a_comissao_espera_a_venda_chegar_inteira() {
    let (mut a, mut b, u, p) = loja();
    // Uma peça com 10% de comissão e outra com 1%, a R$ 100 cada.
    let com = |nome: &str, comissao: &str| {
        let mut f = produtos::ficha_nova(&a.conn).unwrap();
        f.nome = nome.into();
        f.custo = "40".into();
        f.estoque_inicial = "20".into();
        f.comissao = comissao.into();
        f.precos = vec![produtos::PrecoFicha { tabela: 1, preco: "100".into(), ..Default::default() }];
        produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap()
    };
    let (cara, barata) = (com("Bomba", "10"), com("Lâmpada", "1"));
    usuarios::definir_comissao(&a.conn, &u, "5").unwrap();
    trocar(&mut a, &mut b);
    caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
    vendas::concluir(&b.conn, &b.dispositivo, &u, &entrada(&p, "pix", "100")).unwrap();
    trocar(&mut a, &mut b);
    let desde = ultima_mudanca(&b);
    let venda = venda_grande(&b, &u, &[(&cara, 10), (&barata, 10)], 2000);
    // As vendas são de ontem (só se fecha até ontem).
    let ontem = |x: &Banco| {
        x.conn.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', criado_em, '-1 day')", []).unwrap();
        x.conn.query_row("SELECT date('now', 'localtime', '-1 day')", [], |l| l.get::<_, String>(0)).unwrap()
    };
    // Chega a venda com as peças de 10% e mais nada.
    let todas = novidades(&b, desde);
    let ate = todas.iter().enumerate().filter(|(_, x)| x.tabela == "venda_item").nth(9).unwrap().0 + 1;
    sync::aplicar(&mut a.conn, &todas[..ate]).unwrap();
    let dia = ontem(&a);

    let contas = |x: &Banco| {
        contar(x, "SELECT COUNT(*) FROM conta_pagar") + contar(x, "SELECT COUNT(*) FROM comissao_fechamento")
    };
    let e = comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &dia, &dia, "")
        .expect_err("falta parte da venda")
        .to_string();
    let numero = contar(&a, &format!("SELECT numero FROM venda WHERE id = '{venda}'"));
    assert!(e.starts_with(&format!("A venda {numero}, de ")) && e.contains("(Caixa 2)"), "{e}");
    assert!(e.contains("ainda está chegando de outro computador") && e.contains("Nada foi fechado."), "{e}");
    assert_eq!(contas(&a), 0, "nada gravado");
    // Outro período, sem a venda, não é recusado por ela.
    let e = comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, "2026-01-01", "2026-01-02", "").unwrap_err().to_string();
    assert!(e.contains("não tem comissão neste período"), "{e}");

    // O resto chegou: 10 x R$ 10 + 10 x R$ 1, e R$ 5 da venda pequena.
    sync::aplicar(&mut a.conn, &todas[ate..]).unwrap();
    comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &dia, &dia, "").unwrap();
    assert_eq!(contar(&a, "SELECT valor FROM comissao_fechamento"), 11_500);
}

/// O dia de `atras` dias atrás.
fn dia(b: &Banco, atras: i64) -> String {
    b.conn.query_row("SELECT date('now', 'localtime', ?1)", [format!("-{atras} day")], |l| l.get(0)).unwrap()
}

/// A operação `id` passa a ser de `atras` dias atrás, também em cada mudança dela que vai na troca de dados.
fn feita_ha(b: &Banco, tabela: &str, id: &str, atras: i64) {
    let quando: String = b
        .conn
        .query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1)", [format!("-{atras} day")], |l| l.get(0))
        .unwrap();
    b.conn.execute(&format!("UPDATE {tabela} SET criado_em = ?1 WHERE id = ?2"), [&quando, id]).unwrap();
    b.conn
        .execute(
            "UPDATE alteracao SET dados = json_set(dados, '$.criado_em', ?1) WHERE tabela = ?2 AND chave = json_array(?3)",
            [&quando, tabela, id],
        )
        .unwrap();
}

/// B vende duas peças de R$ 100 e outra, no Pix, `atras` dias atrás. Devolve a venda e os itens dela, na ordem.
fn venda_de_dois_itens(b: &Banco, u: &str, p: &str, atras: i64) -> (String, Vec<String>) {
    let mut e = entrada(p, "pix", "300");
    e.itens[0].quantidade = "2".into();
    e.itens.push(vendas::ItemEntrada { produto_id: p.into(), quantidade: "1".into(), ..Default::default() });
    let venda = vendas::concluir(&b.conn, &b.dispositivo, u, &e).unwrap();
    feita_ha(b, "venda", &venda, atras);
    let mut c = b.conn.prepare("SELECT id FROM venda_item WHERE venda_id = ?1 ORDER BY quantidade DESC").unwrap();
    let itens = c.query_map([&venda], |l| l.get(0)).unwrap().map(|x| x.unwrap()).collect();
    (venda, itens)
}

/// B recebe de volta uma peça de cada item (R$ 200, em vale), `atras` dias atrás.
fn devolver_uma_de_cada(b: &Banco, u: &str, venda: &str, itens: &[String], atras: i64) {
    let id = devolucoes::devolver(
        &b.conn,
        &b.dispositivo,
        u,
        &devolucoes::Entrada {
            venda_id: venda.into(),
            itens: itens
                .iter()
                .map(|i| devolucoes::ItemEntrada {
                    venda_item_id: i.clone(),
                    quantidade: "1".into(),
                    ..Default::default()
                })
                .collect(),
            destino: "vale".into(),
            motivo: "não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    feita_ha(b, "devolucao", &id, atras);
}

/// Os cortes da chegada que deixam a devolução aqui pela metade: só ela, e ela com o primeiro dos dois itens.
fn cortes(novas: &[sync::Alteracao]) -> Vec<usize> {
    let posicao = |tabela: &str, n: usize| {
        novas.iter().enumerate().filter(|(_, x)| x.tabela == tabela).nth(n).map(|(i, _)| i + 1).unwrap()
    };
    vec![posicao("devolucao", 0), posicao("devolucao_item", 0)]
}

/// A comissão com uma devolução pela metade: ela chega antes dos itens, e a comissão saía sem o desconto, que depois não
/// voltava em período nenhum. Agora é recusada em cada corte da chegada, sem gravar nada; com tudo aqui, sai certa.
#[test]
fn a_comissao_espera_a_devolucao_chegar_inteira() {
    for corte in 0..2 {
        let (mut a, mut b, u, p) = loja();
        usuarios::definir_comissao(&a.conn, &u, "5").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
        let (venda, itens) = venda_de_dois_itens(&b, &u, &p, 3);
        trocar(&mut a, &mut b);
        let desde = ultima_mudanca(&b);
        devolver_uma_de_cada(&b, &u, &venda, &itens, 1);
        let novas = novidades(&b, desde);
        let ate = cortes(&novas)[corte];
        sync::aplicar(&mut a.conn, &novas[..ate]).unwrap();
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM devolucao"), 1, "a devolução já está aqui");
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM devolucao_item"), corte as i64);

        let da_venda = dia(&a, 3);
        let antes = ultima_mudanca(&a);
        let e = comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &da_venda, &da_venda, "")
            .expect_err("a devolução ainda não chegou toda")
            .to_string();
        assert!(
            e.starts_with("A devolução 1 (Caixa 2), da venda 1 · Caixa 2, de ") && e.contains("Nada foi fechado."),
            "{e}"
        );
        assert!(e.contains("ainda está chegando de outro computador"), "{e}");
        assert!(e.ends_with(&format!("sem o dia {}.", rustinho_nucleo::fiscal::data_br(&da_venda))), "{e}");
        assert_eq!(ultima_mudanca(&a), antes, "nada gravado");
        // Outro período não é recusado por ela.
        let e = comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &dia(&a, 2), &dia(&a, 1), "").unwrap_err();
        assert!(e.to_string().contains("não tem comissão neste período"), "{e}");

        // Chegou tudo: 5% de R$ 100 (das três peças de R$ 100, duas voltaram).
        sync::aplicar(&mut a.conn, &novas[ate..]).unwrap();
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM devolucao_item"), 2);
        comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &da_venda, &da_venda, "").unwrap();
        assert_eq!(contar(&a, "SELECT valor FROM comissao_fechamento"), 500);
    }
}

/// O mesmo com a devolução de uma venda cuja comissão já estava fechada: ela desconta no período em que foi feita (R23), e
/// é esse que espera. A desfeita não segura ninguém, nem a de outro vendedor.
#[test]
fn a_comissao_do_periodo_da_devolucao_tambem_espera_ela_chegar() {
    for corte in 0..2 {
        let (mut a, mut b, u, p) = loja();
        usuarios::definir_comissao(&a.conn, &u, "5").unwrap();
        let outra = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", false).unwrap().id;
        usuarios::definir_comissao(&a.conn, &outra, "5").unwrap();
        trocar(&mut a, &mut b);
        caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 2", "0").unwrap();
        let (antiga, itens) = venda_de_dois_itens(&b, &u, &p, 9);
        venda_de_dois_itens(&b, &u, &p, 1);
        venda_de_dois_itens(&b, &outra, &p, 1);
        trocar(&mut a, &mut b);
        // A comissão da venda antiga fechou há 5 dias; ontem as peças voltaram.
        let (ha_9, ontem) = (dia(&a, 9), dia(&a, 1));
        comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &ha_9, &ha_9, "").unwrap();
        a.conn
            .execute("UPDATE comissao_fechamento SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-5 day')", [])
            .unwrap();
        let desde = ultima_mudanca(&b);
        devolver_uma_de_cada(&b, &u, &antiga, &itens, 1);
        let novas = novidades(&b, desde);
        let ate = cortes(&novas)[corte];
        sync::aplicar(&mut a.conn, &novas[..ate]).unwrap();
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM devolucao"), 1, "a devolução já está aqui");

        let fechar = |vendedor: &str| comissoes::fechar(&a.conn, &a.dispositivo, &u, vendedor, &ontem, &ontem, "");
        let e = fechar(&u).expect_err("o desconto de ontem ainda não chegou todo").to_string();
        assert!(
            e.starts_with("A devolução 1 (Caixa 2), da venda 1 · Caixa 2, de ") && e.contains("Nada foi fechado."),
            "{e}"
        );
        assert!(e.ends_with(&format!("sem o dia {}.", rustinho_nucleo::fiscal::data_br(&ontem))), "{e}");
        assert_eq!(contar(&a, "SELECT COUNT(*) FROM comissao_fechamento"), 1, "nada gravado");
        // A da outra vendedora não espera por uma devolução que não é dela.
        fechar(&outra).unwrap();
        // Desfeita a devolução, ela não desconta nada e não segura o fechamento: nem precisa chegar toda.
        a.conn.execute_batch("SAVEPOINT desfeita; UPDATE devolucao SET cancelado_em = criado_em;").unwrap();
        fechar(&u).expect("a desfeita não segura");
        a.conn.execute_batch("ROLLBACK TO desfeita; RELEASE desfeita;").unwrap();

        // Chegou tudo: 5% dos R$ 300 de ontem, menos os R$ 200 que voltaram.
        sync::aplicar(&mut a.conn, &novas[ate..]).unwrap();
        comissoes::fechar(&a.conn, &a.dispositivo, &u, &u, &ontem, &ontem, "").unwrap();
        let valor = format!("SELECT valor FROM comissao_fechamento WHERE usuario_id = '{u}' AND de = '{ontem}'");
        assert_eq!(contar(&a, &valor), 500);
    }
}

/// A sangria e o suprimento gravam só o valor digitado, no caixa deste computador, mesmo com uma venda de outro
/// computador pela metade: nada do que veio da troca entra na conta gravada. (Por isso não chamam o bloqueio.)
#[test]
fn a_sangria_e_o_suprimento_gravam_so_o_valor_digitado() {
    let (mut a, mut b, u, p) = loja();
    ligar_em_a(&mut a, &mut b, &u);
    let sessao = caixa::abrir(&a.conn, &a.dispositivo, &u, "Caixa 1", "50").unwrap();
    trocar(&mut a, &mut b);
    let desde = ultima_mudanca(&b);
    venda_grande(&b, &u, &[(&p, 20)], 2000);
    let (primeira, mais) = sync::alteracoes_desde(&b.conn, desde, RESPOSTA).unwrap();
    assert!(mais && !primeira.iter().any(|x| x.tabela == "venda_pagamento"));
    sync::aplicar(&mut a.conn, &primeira).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM venda"), 1, "a venda já está aqui");
    let movimentar = |tipo: &str, valor: &str| {
        caixa::movimentar_com_conta(&a.conn, &a.dispositivo, &u, tipo, valor, "troco do cofre", None)
    };
    movimentar("suprimento", "30").unwrap();
    // Os R$ 80 da gaveta: o troco da venda pela metade não some deles.
    movimentar("sangria", "80").unwrap();
    assert!(movimentar("sangria", "0,01").is_err(), "a gaveta ficou vazia");
    let mut c = a.conn.prepare("SELECT tipo, valor FROM caixa_movimento ORDER BY tipo").unwrap();
    let gravados: Vec<(String, i64)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap().map(|x| x.unwrap()).collect();
    assert_eq!(gravados, [("sangria".to_string(), 8000), ("suprimento".to_string(), 3000)]);
    assert_eq!(caixa::resumo(&a.conn, &sessao).unwrap().esperado, "0,00");
}

/// Desfazer um fechamento de comissão cuja conta a pagar ainda não chegou de outro computador: recusa com o que fazer
/// (antes, um erro técnico do banco), sem gravar nada. Com a conta aqui, o `pagar::cancelar` já confere se ela está
/// inteira (`rev_m1_comissao_com_conta_inconsistente_recusa_pelo_caso_7`).
#[test]
fn a_comissao_sem_a_conta_a_pagar_nao_reabre_nem_da_erro_tecnico() {
    let (a, _, u, _) = loja();
    a.conn
        .execute(
            "INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, conta_pagar_id,
                                              criado_em, criado_por, dispositivo)
             VALUES ('f1', ?1, '2026-10-01', '2026-10-31', 1, 10000, 500, 'conta-que-nao-chegou',
                     '2026-11-01T12:00:00Z', ?1, 'disp-b')",
            [&u],
        )
        .unwrap();
    let antes = ultima_mudanca(&a);
    let e = comissoes::reabrir(&a.conn, &a.dispositivo, &u, "f1").expect_err("a conta ainda não chegou");
    assert!(matches!(e, rustinho_nucleo::erro::Erro::Validacao { .. }), "{e:?}");
    assert!(e.to_string().contains("ainda está chegando de outro computador. Nada foi mudado."), "{e}");
    assert_eq!(ultima_mudanca(&a), antes, "nada gravado");
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL"), 1);
}
