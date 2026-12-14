//! 016 T076 (D-T076, pedido do proprietário de 09/12/2026): o "Caixa da loja toda". Um caixa só para a loja: o
//! computador da gaveta abre, fecha e faz sangria e suprimento; os outros só vendem, no caixa da gaveta. Dois
//! computadores trocando dados sem rede de verdade (como em `caixas.rs`), com dados de mentira.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::{caixa, config, devolucoes, pessoas, produtos, receber, sync, usuarios, vendas};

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
        itens: vec![devolucoes::ItemEntrada { venda_item_id: item.clone(), quantidade: "1".into(), defeito: false }],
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
