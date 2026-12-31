//! Testes da DRE gerencial. O cenário `dre_cenario_manual` é o do
//! docs/DRE-gerencial.md §6, conferido à mão.

// Valores escritos como reais_centavos (450_00 = R$ 450,00), para ler como dinheiro.
#![allow(clippy::inconsistent_digit_grouping)]

use super::*;
use crate::banco::Banco;
use crate::devolucoes::{self, ItemEntrada as ItemDev};
use crate::vendas::{self, ItemEntrada, PagamentoEntrada, VendaEntrada};
use crate::{caixa, financeiro, pagar, pessoas, produtos, receber, usuarios};

struct Loja {
    b: Banco,
    u: String,
}

impl Loja {
    fn nova() -> Loja {
        let b = Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, "desconto_peca", "10000").unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap().id;
        caixa::abrir(&b.conn, &b.dispositivo, &u, "Caixa 1", "0").unwrap();
        Loja { b, u }
    }
    fn c(&self) -> &Connection {
        &self.b.conn
    }
    fn d(&self) -> &str {
        &self.b.dispositivo
    }
    fn peca(&self, nome: &str, custo: &str) -> String {
        let mut f = produtos::ficha_nova(self.c()).unwrap();
        f.nome = nome.into();
        f.custo = custo.into();
        f.estoque_inicial = "100".into();
        // Sem custo, sem preço de tabela: o preço é digitado na venda.
        f.preco_aberto = custo == "0";
        produtos::salvar(self.c(), self.d(), &self.u, &f).unwrap()
    }
    fn cliente(&self, nome: &str) -> String {
        let mut f = pessoas::ficha_nova(self.c(), "cliente").unwrap();
        f.nome = nome.into();
        pessoas::salvar(self.c(), self.d(), &self.u, &f).unwrap()
    }
    fn vender(&self, itens: &[(&str, &str, &str)], desconto: &str, forma: &str, cliente: &str) -> String {
        self.vender_por(&self.u.clone(), itens, desconto, forma, cliente)
    }
    fn vender_por(&self, u: &str, itens: &[(&str, &str, &str)], desconto: &str, forma: &str, cliente: &str) -> String {
        let e = VendaEntrada {
            itens: itens
                .iter()
                .map(|(p, q, preco)| ItemEntrada {
                    produto_id: (*p).into(),
                    quantidade: (*q).into(),
                    preco: (*preco).into(),
                    ..Default::default()
                })
                .collect(),
            tabela: 1,
            desconto: desconto.into(),
            cliente_id: cliente.into(),
            pagamentos: vec![PagamentoEntrada { forma: forma.into(), valor: String::new(), ..Default::default() }],
            ..Default::default()
        };
        let calc = vendas::calcular(self.c(), &e).unwrap();
        let e = VendaEntrada {
            pagamentos: vec![PagamentoEntrada { forma: forma.into(), valor: calc.total.clone(), ..Default::default() }],
            ..e
        };
        vendas::concluir(self.c(), self.d(), u, &e).unwrap()
    }
    fn conta(&self, categoria: &str, descricao: &str, valor: &str, competencia: &str) -> String {
        pagar::lancar(
            self.c(),
            self.d(),
            &self.u,
            &pagar::LancamentoEntrada {
                categoria_id: categoria.into(),
                descricao: descricao.into(),
                valor: valor.into(),
                parcelas: 1,
                competencia: competencia.into(),
                ..Default::default()
            },
        )
        .unwrap()
        .remove(0)
    }
    fn mes(&self) -> String {
        let h = fiscal::hoje(self.c()).unwrap();
        format!("{}/{}", &h[5..7], &h[..4])
    }
    fn dre(&self, periodo: &str) -> Dre {
        apurar_dre(self.c(), &Filtro { periodo: periodo.into(), ..Default::default() }).unwrap()
    }
    /// Põe a venda num dia passado (a data local vira `dias` atrás).
    fn mudar_data(&self, tabela: &str, coluna: &str, id: &str, dias: i64) {
        self.c()
            .execute(
                &format!("UPDATE {tabela} SET {coluna} = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?2) WHERE id = ?1"),
                params![id, format!("-{dias} days")],
            )
            .unwrap();
    }
}

fn soma_detalhe(l: &Loja, linha: &str, periodo: &str) -> i64 {
    let d = detalhe(l.c(), &Filtro { periodo: periodo.into(), ..Default::default() }, linha).unwrap();
    d.itens.iter().map(|i| numeros::ler_dinheiro(&i.valor).unwrap().unwrap_or(0)).sum()
}

/// O cenário do docs/DRE-gerencial.md §6, conta feita à mão.
fn cenario() -> Loja {
    let l = Loja::nova();
    let filtro = l.peca("Filtro", "60");
    let lampada = l.peca("Lâmpada", "0"); // sem custo no cadastro
    let cli = l.cliente("João");
    // Venda 1 à vista: 2 × 100 com 20 de desconto geral.
    l.vender(&[(&filtro, "2", "100")], "20", "dinheiro", "");
    // Venda 2 a prazo: 2 × 100 no crediário.
    let v2 = l.vender(&[(&filtro, "2", "100")], "", "crediario", &cli);
    // Venda 3: peça sem custo.
    l.vender(&[(&lampada, "1", "50")], "", "pix", "");
    // Devolução de 1 filtro da venda 2 (volta ao estoque; abate o crediário).
    let item = devolucoes::da_venda(l.c(), &v2).unwrap().itens[0].venda_item_id.clone();
    devolucoes::devolver(
        l.c(),
        l.d(),
        &l.u,
        &devolucoes::Entrada {
            venda_id: v2.clone(),
            itens: vec![ItemDev { venda_item_id: item, quantidade: "1".into(), defeito: false, ..Default::default() }],
            destino: "crediario".into(),
            resto: String::new(),
            motivo: "Não serviu".into(),
        },
    )
    .unwrap();
    // Aluguel (fixa) e DAS (tributos), competência deste mês.
    let mes = l.mes();
    l.conta("cat-aluguel", "Aluguel", "1000", &mes);
    l.conta("cat-impostos", "DAS", "30", &mes);
    // Recebe o resto do crediário (100) com R$ 2,00 de juros.
    receber::receber(
        l.c(),
        l.d(),
        &l.u,
        &receber::ReceberEntrada { cliente_id: cli, juros: "2".into(), forma: "dinheiro".into(), ..Default::default() },
    )
    .unwrap();
    l
}

#[test]
fn dre_cenario_manual() {
    let l = cenario();
    let d = l.dre("mes");
    let n = &d.numeros;
    assert_eq!(n.receita_bruta, 450_00, "200 + 200 + 50");
    assert_eq!(n.descontos, 20_00);
    assert_eq!(n.devolucoes, 100_00);
    assert_eq!(n.cancelamentos, 0);
    assert_eq!(n.tributos, 30_00);
    assert_eq!(n.receita_liquida, 300_00, "450 − 20 − 100 − 30");
    assert_eq!(n.cmv, 180_00, "2×60 + 2×60 − 60 da devolução");
    assert_eq!(n.lucro_bruto, 120_00);
    assert_eq!(n.margem_bruta, Some(40_00), "120 ÷ 300");
    assert_eq!(n.fixas, 1000_00);
    assert_eq!(n.resultado_operacional, -880_00);
    assert_eq!(n.receitas_financeiras, 2_00, "só os juros; a parcela não é receita nova");
    assert_eq!(n.resultado_financeiro, 2_00);
    assert_eq!(n.resultado, -878_00);
    assert_eq!(n.despesas, 1000_00, "o DAS é dedução, não despesa");
    assert_eq!(n.receita_sem_custo, 50_00);
    // Comercial: vendas concluídas e não canceladas, já com desconto.
    assert_eq!(d.comercial.vendas_liquidas, "430,00", "180 + 200 + 50");
    assert_eq!(d.comercial.quantidade, 3);
    assert_eq!(d.comercial.ticket, "143,33");
    assert_eq!(d.comercial.itens_por_venda, "1,7", "5 peças ÷ 3 vendas (arredondado)");
    assert_eq!(d.comercial.devolucoes_valor, "100,00");
    // Incompleto: peça sem custo e classificação não confirmada.
    assert_eq!(d.estado, "incompleto");
    let codigos: Vec<&str> = d.pendencias.iter().map(|p| p.codigo.as_str()).collect();
    assert!(codigos.contains(&"sem_custo"), "{codigos:?}");
    assert!(codigos.contains(&"classificacao"), "{codigos:?}");
    assert!(!codigos.contains(&"sem_tributos"), "o DAS foi lançado");
    // Linhas na ordem e com sinal.
    let l_rl = d.linhas.iter().find(|x| x.id == "receita_liquida").unwrap();
    assert_eq!((l_rl.valor.as_str(), l_rl.subtotal), ("300,00", true));
    let l_cmv = d.linhas.iter().find(|x| x.id == "cmv").unwrap();
    // VIS33-12 (7.3): o % da dedução sem o sinal; o v continua com sinal.
    assert_eq!((l_cmv.v, l_cmv.percentual.as_str()), (-180_00, "60%"));
    assert_eq!(d.linhas.last().unwrap().id, "resultado");
    assert_eq!(d.margem_bruta, "40%");
    assert_eq!(d.curta.iter().map(|x| x.v).collect::<Vec<_>>(), [30000, -18000, 12000, -100000, 200, -87800]);
    assert_eq!(d.curta.iter().filter(|x| !x.subtotal).map(|x| x.v).sum::<i64>(), d.linhas.last().unwrap().v);
    assert_eq!(d.curta[1].percentual, l_cmv.percentual);
    assert_eq!(demonstrativo(n, true, &[]).last().unwrap().v, n.lucro_bruto);
    assert_eq!(serie(l.c()).unwrap().last().unwrap().parte, 1.0);
}

#[test]
fn dre_lista_continua_sem_cortar_o_ultimo_lancamento() {
    let l = Loja::nova();
    l.c()
        .execute_batch(
            "WITH RECURSIVE vendas(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM vendas WHERE n < 501)
         INSERT INTO venda(id, tipo, numero, dispositivo, caixa_nome, situacao, subtotal, total, criado_em)
         SELECT 'v'||n, 'venda', n, 'local', 'Caixa', 'concluida', 100, 100, datetime('now') FROM vendas",
        )
        .unwrap();
    let f = Filtro { periodo: "mes".into(), ..Default::default() };
    let d = detalhe(l.c(), &f, "receita_bruta").unwrap();
    assert_eq!((d.quantidade, d.itens.len()), (501, 501));
    assert_eq!(d.total, "501,00");
}

/// Cada total é a soma dos lançamentos que o detalhe mostra.
#[test]
fn dre_cada_total_e_rastreavel() {
    let l = cenario();
    let d = l.dre("mes");
    for linha in d.linhas.iter().filter(|x| !x.subtotal) {
        let soma = soma_detalhe(&l, &linha.id, "mes");
        assert_eq!(soma, d.numeros.valor(&linha.id), "{}", linha.id);
        let q = detalhe(l.c(), &Filtro { periodo: "mes".into(), ..Default::default() }, &linha.id).unwrap().quantidade;
        assert_eq!(linha.detalhavel, q > 0, "{}", linha.id);
    }
    let cmv = detalhe(l.c(), &Filtro { periodo: "mes".into(), ..Default::default() }, "cmv").unwrap();
    assert_eq!(cmv.quantidade, 3, "venda 1, venda 2 e a volta da devolução");
    assert!(cmv.itens.iter().any(|i| i.descricao.contains("voltou ao estoque") && i.valor == "-60,00"));
    let sem = detalhe(l.c(), &Filtro { periodo: "mes".into(), ..Default::default() }, "sem_custo").unwrap();
    assert_eq!((sem.quantidade, sem.total.as_str()), (1, "50,00"));
    assert!(detalhe(l.c(), &Filtro::default(), "inventada").is_err());
}

/// Venda cancelada em outro mês: o mês da venda não muda; o estorno entra no
/// mês do cancelamento, com o CMV de volta.
#[test]
fn dre_cancelamento_posterior_nao_apaga_o_mes_fechado() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "60");
    let v = l.vender(&[(&p, "1", "100")], "", "dinheiro", "");
    l.mudar_data("venda", "criado_em", &v, 40);
    let antes = l.dre("mes_anterior").numeros;
    vendas::cancelar(l.c(), l.d(), &l.u, &v, "cliente desistiu").unwrap();
    // A venda era de ~40 dias atrás: está no mês anterior ou no outro.
    let h = data(&fiscal::hoje(l.c()).unwrap()).unwrap();
    let dia_venda = h - Duration::days(40);
    let tipo = if primeiro_do_mes(dia_venda) == mes_anterior(h) { "mes_anterior" } else { "personalizado" };
    let f = Filtro {
        periodo: tipo.into(),
        de: br(primeiro_do_mes(dia_venda)),
        ate: br(ultimo_do_mes(dia_venda)),
        ..Default::default()
    };
    let fechado = apurar_dre(l.c(), &f).unwrap();
    assert_eq!(fechado.numeros.receita_bruta, 100_00, "a venda continua no mês dela");
    assert_eq!(fechado.numeros.cmv, 60_00);
    assert_eq!(fechado.numeros.cancelamentos, 0);
    if tipo == "mes_anterior" {
        assert_eq!(antes.receita_bruta, fechado.numeros.receita_bruta, "nada mudou no mês fechado");
    }
    let agora = l.dre("hoje").numeros;
    assert_eq!(agora.cancelamentos, 100_00, "o estorno entra hoje");
    assert_eq!(agora.cmv, -60_00, "a peça voltou ao estoque hoje");
    assert_eq!(agora.receita_liquida, -100_00);
    // Comercial: a venda cancelada não conta na quantidade nem no ticket.
    let com = comercial(l.c(), &fechado.periodo.de, &fechado.periodo.ate, None).unwrap();
    assert_eq!((com.quantidade, com.canceladas, com.canceladas_valor.as_str()), (0, 1, "100,00"));
}

/// Devolução desfeita: a dedução volta na data em que foi desfeita;
/// peça com defeito mantém o custo no CMV.
#[test]
fn dre_devolucao_desfeita_e_defeito() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "60");
    let v = l.vender(&[(&p, "2", "100")], "", "dinheiro", "");
    let item = devolucoes::da_venda(l.c(), &v).unwrap().itens[0].venda_item_id.clone();
    let dev = |defeito: bool| {
        devolucoes::devolver(
            l.c(),
            l.d(),
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![ItemDev {
                    venda_item_id: item.clone(),
                    quantidade: "1".into(),
                    defeito,
                    ..Default::default()
                }],
                destino: "dinheiro".into(),
                resto: String::new(),
                motivo: "teste".into(),
            },
        )
        .unwrap()
    };
    let d1 = dev(false);
    let n = l.dre("hoje").numeros;
    assert_eq!((n.devolucoes, n.cmv), (100_00, 60_00), "120 da venda − 60 da volta");
    devolucoes::desfazer(l.c(), l.d(), &l.u, &d1, "engano").unwrap();
    let n = l.dre("hoje").numeros;
    assert_eq!(n.devolucoes, 0, "devolução (+100) e desfeita (−100) no mesmo dia");
    assert_eq!(n.cmv, 120_00);
    let det = detalhe(l.c(), &Filtro { periodo: "hoje".into(), ..Default::default() }, "devolucoes").unwrap();
    assert_eq!(det.quantidade, 2, "as duas aparecem, nada some");
    // Com defeito: a peça não volta e o custo fica no CMV.
    dev(true);
    let d = l.dre("hoje");
    assert_eq!((d.numeros.devolucoes, d.numeros.cmv, d.numeros.perda_defeito), (100_00, 120_00, 60_00));
    assert!(d.avisos.iter().any(|a| a.contains("defeito")));
}

/// Pagar a conta não cria outra despesa; compra de mercadoria fica fora;
/// juros do pagamento vão para o financeiro.
#[test]
fn dre_pagamento_posterior_e_compra_de_estoque() {
    let l = Loja::nova();
    let mes = l.mes();
    let aluguel = l.conta("cat-aluguel", "Aluguel", "1000", &mes);
    l.conta("cat-fornecedores", "Peças da distribuidora (sem nota)", "500", &mes);
    let antes = l.dre("mes").numeros;
    assert_eq!(antes.fixas, 1000_00);
    assert_eq!(antes.fora_resultado, 500_00, "mercadoria entra pelo CMV, não aqui");
    pagar::pagar(
        l.c(),
        l.d(),
        &l.u,
        &pagar::PagamentoEntrada {
            conta_id: aluguel,
            juros: "15".into(),
            forma: "dinheiro".into(),
            origem: "caixa-geral".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let depois = l.dre("mes").numeros;
    assert_eq!(depois.fixas, 1000_00, "pagar não é despesa nova");
    assert_eq!(depois.despesas_financeiras, 15_00, "só os juros");
    assert_eq!(depois.resultado, antes.resultado - 15_00);
}

#[test]
fn din03_entrada_manual_exige_categoria_de_receita() {
    let l = Loja::nova();
    let entrada = |categoria: &str| {
        financeiro::lancar_movimento(
            l.c(),
            l.d(),
            &l.u,
            &financeiro::MovimentoEntrada {
                tipo: "entrada".into(),
                conta_id: "caixa-geral".into(),
                valor: "25".into(),
                descricao: "Movimento de teste".into(),
                categoria_id: categoria.into(),
                ..Default::default()
            },
        )
    };
    for categoria in ["", "cat-tarifas", "inexistente"] {
        let erro = entrada(categoria).unwrap_err();
        assert!(matches!(erro, crate::erro::Erro::Validacao {campo:Some(ref campo),..} if campo=="categoriaId"));
    }
    let quantidade: i64 =
        l.c().query_row("SELECT COUNT(*) FROM movimento_conta WHERE tipo='entrada'", [], |r| r.get(0)).unwrap();
    assert_eq!(quantidade, 0);
    entrada("cat-outras-entradas").unwrap();
    assert_eq!(l.dre("mes").numeros.resultado, 2500);
}

#[test]
fn din03_antiga_sem_categoria_nao_muda_lucro_nem_compensa_despesa() {
    let l = Loja::nova();
    let dia = fiscal::hoje(l.c()).unwrap();
    for (id, valor) in [("entrada", 2500), ("saida", -2500)] {
        l.c()
            .execute(
                "INSERT INTO movimento_conta(id,conta_id,data,valor,tipo,descricao,usuario_id,criado_em,dispositivo)
            VALUES(?1,'caixa-geral',?2,?3,?1,'Teste',?4,?5,?6)",
                params![id, dia, valor, l.u, crate::tempo::agora(), l.d()],
            )
            .unwrap();
    }
    let d = l.dre("mes");
    assert_eq!(d.numeros.resultado, -2500);
    assert_eq!(d.numeros.sem_classificacao, 2500);
    let p = d.pendencias.iter().find(|p| p.codigo == "entrada_sem_classificacao").unwrap();
    assert_eq!(p.quantidade, 1);
    assert_eq!(p.valor, "25,00");
    assert!(p.texto.contains("fora do resultado"));
    assert_eq!(soma_detalhe(&l, "fora", "mes").abs(), 2500);
    assert_eq!(
        l.c()
            .query_row("SELECT COUNT(*) FROM movimento_conta WHERE categoria_id IS NULL AND tipo='entrada'", [], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap(),
        1
    );
}

/// Contas mensais não entram em "Hoje" (vira pendência); conta sem
/// competência e categoria sem classificação viram pendências.
#[test]
fn dre_contas_mensais_competencia_e_classificacao() {
    let l = Loja::nova();
    let mes = l.mes();
    l.conta("cat-aluguel", "Aluguel", "1000", &mes);
    let hoje = l.dre("hoje");
    assert_eq!(hoje.numeros.fixas, 0);
    assert_eq!(hoje.numeros.mensais_fora, 1000_00);
    assert!(hoje.pendencias.iter().any(|p| p.codigo == "mensais_fora"));
    // Conta sem competência (pelo vencimento, que é hoje).
    l.conta("cat-energia", "Energia", "200", "");
    // Categoria nova, ainda sem classificação.
    let cat = financeiro::salvar_categoria(
        l.c(),
        &financeiro::CategoriaEntrada {
            nome: "Brindes".into(),
            tipo: "despesa".into(),
            ativo: true,
            ..Default::default()
        },
    )
    .unwrap();
    l.conta(&cat, "Canetas", "50", &mes);
    // Saída avulsa sem categoria.
    financeiro::lancar_movimento(
        l.c(),
        l.d(),
        &l.u,
        &financeiro::MovimentoEntrada {
            conta_id: "caixa-geral".into(),
            tipo: "saida".into(),
            valor: "30".into(),
            data: String::new(),
            categoria_id: String::new(),
            descricao: "Café".into(),
        },
    )
    .unwrap();
    let d = l.dre("mes");
    assert_eq!(d.numeros.fixas, 1200_00);
    assert_eq!(d.numeros.sem_classificacao, 80_00, "brindes + café: contam como despesa");
    assert_eq!(d.numeros.resultado, -1280_00);
    let p: HashMap<&str, &Pendencia> = d.pendencias.iter().map(|x| (x.codigo.as_str(), x)).collect();
    assert_eq!(p["sem_classificacao"].quantidade, 2);
    assert_eq!(p["sem_competencia"].quantidade, 1);
    assert_eq!(p["sem_competencia"].valor, "200,00");
    // Classificando: a pendência some e o valor muda de linha (com auditoria).
    salvar_classificacao(
        l.c(),
        l.d(),
        &l.u,
        &ClassificacaoEntrada {
            categorias: vec![CategoriaGrupo { id: cat.clone(), grupo: "variavel".into() }],
            confirmar: true,
        },
    )
    .unwrap();
    let d = l.dre("mes");
    assert_eq!((d.numeros.variaveis, d.numeros.sem_classificacao), (50_00, 30_00));
    assert!(!d.pendencias.iter().any(|x| x.codigo == "classificacao"));
    let trilha: String =
        l.c().query_row("SELECT detalhes FROM auditoria WHERE acao = 'dre.classificacao'", [], |r| r.get(0)).unwrap();
    assert!(trilha.contains("Brindes: Sem classificação → Despesas variáveis de venda"), "{trilha}");
    assert!(trilha.contains("confirmada"));
    assert!(salvar_classificacao(
        l.c(),
        l.d(),
        &l.u,
        &ClassificacaoEntrada {
            categorias: vec![CategoriaGrupo { id: cat, grupo: "inventado".into() }],
            confirmar: false
        }
    )
    .is_err());
}

/// Mês sem dados não é "resultado zero comprovado"; a série marca os meses.
#[test]
fn dre_mes_sem_dados_e_serie() {
    let l = Loja::nova();
    let d = l.dre("mes_anterior");
    assert_eq!(d.estado, "sem_dados");
    assert!(d.estado_texto.contains("não é um resultado zero"));
    let p = l.peca("Filtro", "60");
    l.vender(&[(&p, "1", "100")], "", "dinheiro", "");
    let s = serie(l.c()).unwrap();
    assert_eq!(s.len(), 12);
    let ultimo = s.last().unwrap();
    assert_eq!((ultimo.vendas.as_str(), ultimo.lucro_bruto.as_str()), ("100,00", "40,00"));
    assert!(s[..11].iter().all(|m| m.estado == "antes" && m.vendas.is_empty()), "antes do primeiro registro");
}

/// O custo da peça muda depois da venda: o CMV continua o da hora da venda.
#[test]
fn dre_alteracao_de_custo_nao_muda_o_passado() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "60");
    l.vender(&[(&p, "1", "100")], "", "dinheiro", "");
    l.c().execute("UPDATE produto SET custo = 9000 WHERE id = ?1", [&p]).unwrap();
    assert_eq!(l.dre("mes").numeros.cmv, 60_00);
}

/// Períodos e comparações.
#[test]
fn dre_periodos() {
    let (datas, _) = periodos("2026-12-30", "personalizado", "01/12/2026", "11/12/2026").unwrap();
    assert_eq!(datas.dias, 11);
    let (p, c) = periodos("2026-10-20", "mes", "", "").unwrap();
    assert_eq!((p.de.as_str(), p.ate.as_str(), p.parcial), ("2026-10-01", "2026-10-20", true));
    assert_eq!((c.de.as_str(), c.ate.as_str()), ("2026-09-01", "2026-09-20"));
    let (p, c) = periodos("2026-03-31", "mes", "", "").unwrap();
    assert!(!p.parcial, "último dia do mês");
    assert_eq!(c.ate, "2026-02-28", "fevereiro não tem 31");
    let (p, c) = periodos("2026-10-20", "7dias", "", "").unwrap();
    assert_eq!((p.de.as_str(), c.de.as_str(), c.ate.as_str()), ("2026-10-14", "2026-10-07", "2026-10-13"));
    assert!(!p.mensais);
    let (p, c) = periodos("2026-01-15", "mes_anterior", "", "").unwrap();
    assert_eq!((p.de.as_str(), p.ate.as_str(), c.de.as_str()), ("2025-12-01", "2025-12-31", "2025-11-01"));
    let (p, c) = periodos("2026-10-20", "ano", "", "").unwrap();
    assert_eq!((p.de.as_str(), c.de.as_str(), c.ate.as_str()), ("2026-01-01", "2025-01-01", "2025-10-20"));
    let (p, c) = periodos("2026-10-20", "personalizado", "01/09/2026", "10/09/2026").unwrap();
    assert_eq!((p.de.as_str(), c.de.as_str(), c.ate.as_str()), ("2026-09-01", "2026-08-22", "2026-08-31"));
    assert!(periodos("2026-10-20", "personalizado", "10/09/2026", "01/09/2026").is_err());
    let (h, o) = periodos("2026-10-20", "hoje", "", "").unwrap();
    assert_eq!((h.de.as_str(), o.de.as_str()), ("2026-10-20", "2026-10-19"));
    // Contas mensais: mês inteiro ou mês corrente até hoje.
    let mes = |de: &str, ate: &str| Periodo {
        dias: 1,
        tipo: "x".into(),
        de: de.into(),
        ate: ate.into(),
        rotulo: String::new(),
        parcial: false,
        mensais: true,
    };
    assert!(mes_entra(&mes("2026-09-01", "2026-09-30"), "2026-09", "2026-10-20"));
    assert!(mes_entra(&mes("2026-10-01", "2026-10-20"), "2026-10", "2026-10-20"));
    assert!(!mes_entra(&mes("2026-09-01", "2026-09-20"), "2026-09", "2026-10-20"), "pedaço de mês passado");
    assert!(!mes_entra(&mes("2026-09-15", "2026-10-20"), "2026-09", "2026-10-20"));
    assert!(mes_entra(&mes("2026-01-01", "2026-10-20"), "2026-03", "2026-10-20"));
}

/// Rankings: desconto geral rateado; peça sem custo fora dos rankings de lucro.
#[test]
fn dre_rankings_e_vendedores() {
    let l = Loja::nova();
    let filtro = l.peca("Filtro", "60");
    let vela = l.peca("Vela", "5");
    let lamp = l.peca("Lâmpada", "0");
    // 1 filtro (100) + 10 velas (10 cada = 100), desconto geral 20 → 10 para cada.
    l.vender(&[(&filtro, "1", "100"), (&vela, "10", "10")], "20", "dinheiro", "");
    l.vender(&[(&lamp, "3", "10")], "", "pix", "");
    let ana = usuarios::criar(l.c(), l.d(), "Ana", "1234", true).unwrap().id;
    l.vender_por(&ana, &[(&filtro, "1", "100")], "", "dinheiro", "");
    let i = indicadores(l.c(), &Filtro { periodo: "mes".into(), ..Default::default() }, "", 10).unwrap();
    assert_eq!(i.por_quantidade[0].nome, "Vela");
    assert_eq!(i.por_quantidade[0].produto_id, vela);
    assert_eq!(i.sem_custo[0].produto_id, lamp);
    assert_eq!(i.comercial.quantidade, 3);
    let f = Filtro { periodo: "mes".into(), ..Default::default() };
    assert_eq!(detalhe(l.c(), &f, "sem_custo").unwrap().itens[0].produto_id, lamp);
    assert_eq!(i.por_receita[0].nome, "Filtro");
    assert_eq!(i.por_receita[0].receita, "190,00", "90 + 100");
    let rankings = serde_json::to_value(&i).unwrap();
    for campo in ["porQuantidade", "porReceita", "porLucro", "porMargem"] {
        assert_eq!(rankings[campo][0]["parte"], 1.0, "{campo}");
    }
    assert_eq!(rankings["porQuantidade"][1]["parte"], 0.3);
    assert_eq!(rankings["porReceita"][1]["parte"], 90.0 / 190.0);
    assert_eq!(i.por_lucro[0].nome, "Filtro");
    assert_eq!(i.por_lucro[0].lucro, "70,00", "190 − 120");
    assert_eq!(i.por_margem[0].nome, "Vela", "90 − 50 = 40 de 90 (44%) > filtro 37%");
    assert!(!i.por_lucro.iter().any(|p| p.nome == "Lâmpada"), "sem custo não entra no lucro");
    assert!(i.por_receita.iter().any(|p| p.nome == "Lâmpada" && p.sem_custo));
    assert_eq!(i.vendedores.len(), 2);
    let maria = i.vendedores.iter().find(|v| v.nome == "Maria").unwrap();
    assert_eq!((maria.vendas, maria.receita.as_str(), maria.descontos.as_str()), (2, "210,00", "20,00"));
    assert!(maria.sem_custo && maria.margem.is_empty(), "lucro incompleto: sem margem");
    let ana_v = i.vendedores.iter().find(|v| v.nome == "Ana").unwrap();
    assert_eq!((ana_v.lucro.as_str(), ana_v.margem.as_str()), ("40,00", "40%"));
    // Filtro por vendedor: só a parte das vendas.
    let d =
        apurar_dre(l.c(), &Filtro { periodo: "mes".into(), vendedor_id: ana.clone(), ..Default::default() }).unwrap();
    assert_eq!((d.numeros.receita_bruta, d.numeros.cmv, d.vendedor.as_str()), (100_00, 60_00, "Ana"));
    assert!(d.linhas.iter().all(|x| x.id != "fixas"));
    assert!(d.pendencias.iter().any(|p| p.codigo == "vendedor"));
    // Busca por peça.
    let so = indicadores(l.c(), &Filtro { periodo: "mes".into(), ..Default::default() }, "vela", 10).unwrap();
    assert_eq!(so.por_receita.len(), 1);
}

/// Rateio do desconto geral fecha no centavo.
#[test]
fn dre_rateio() {
    assert_eq!(ratear(100, &[1000, 1000, 1000]), vec![34, 33, 33]);
    assert_eq!(ratear(2, &[100, 300, 300, 0]), vec![0, 1, 1, 0]);
    assert_eq!(ratear(1, &[100, 200, 100]), vec![0, 1, 0]);
    assert_eq!(ratear(1, &[100, 100]), vec![1, 0]);
    assert_eq!(ratear(0, &[5, 5]), vec![0, 0]);
    assert_eq!(ratear(10, &[0, 0]), vec![0, 0]);
    assert_eq!(ratear(2000, &[10000, 10000]).iter().sum::<i64>(), 2000);
}

fn venda_com_centavo() -> (Loja, String) {
    let l = Loja::nova();
    let a = l.peca("Primeira", "5");
    let b = l.peca("Segunda", "5");
    produtos::definir_comissao(l.c(), &b, Some(10_000), &l.u, l.d()).unwrap();
    let v = l.vender(&[(&a, "1", "10"), (&b, "1", "10")], "0,01", "pix", "");
    (l, v)
}

#[test]
fn din17_devolucao_desconta_centavo_do_primeiro_item_empatado() {
    let (l, v) = venda_com_centavo();
    let itens = devolucoes::da_venda(l.c(), &v).unwrap().itens;
    assert_eq!(itens[0].valor_unitario, "9,99");
    assert_eq!(itens[1].valor_unitario, "10,00");
}

#[test]
fn din17_dre_desconta_centavo_do_primeiro_item_empatado() {
    let (l, _) = venda_com_centavo();
    let ranking = indicadores(l.c(), &Filtro::default(), "", 10).unwrap();
    let p = &ranking.por_receita;
    assert_eq!((p[0].nome.as_str(), p[0].receita.as_str()), ("Segunda", "10,00"));
    assert_eq!((p[1].nome.as_str(), p[1].receita.as_str()), ("Primeira", "9,99"));
}

#[test]
fn din17_comissao_da_segunda_peca_sem_perder_o_centavo_da_primeira() {
    let (l, _) = venda_com_centavo();
    let r = crate::comissoes::relatorio(l.c(), "", "").unwrap();
    let v = r.vendedores.iter().find(|v| v.usuario_id == l.u).unwrap();
    assert_eq!(v.vendido, "19,99");
    assert_eq!(v.comissao, "10,00");
}

#[test]
fn din17_acerto_apos_fechamento_usa_a_mesma_base_da_segunda_peca() {
    let (l, v) = venda_com_centavo();
    let c = l.c();
    c.execute("UPDATE venda SET criado_em='2026-01-10T12:00:00Z' WHERE id=?1", [&v]).unwrap();
    crate::comissoes::fechar(c, l.d(), &l.u, &l.u, "01/01/2026", "31/01/2026", "").unwrap();
    c.execute("UPDATE comissao_fechamento SET criado_em='2026-02-01T12:00:00Z'", []).unwrap();
    let segunda = devolucoes::da_venda(c, &v).unwrap().itens[1].venda_item_id.clone();
    let d = devolucoes::devolver(
        c,
        l.d(),
        &l.u,
        &devolucoes::Entrada {
            venda_id: v,
            itens: vec![ItemDev { venda_item_id: segunda, quantidade: "1".into(), ..Default::default() }],
            destino: "pix".into(),
            resto: String::new(),
            motivo: "Teste".into(),
        },
    )
    .unwrap();
    c.execute("UPDATE devolucao SET criado_em='2026-02-05T12:00:00Z' WHERE id=?1", [&d]).unwrap();
    let r = crate::comissoes::relatorio(c, "01/02/2026", "28/02/2026").unwrap();
    assert_eq!(r.vendedores[0].comissao, "-10,00");
    let fechado: i64 = c.query_row("SELECT valor FROM comissao_fechamento", [], |l| l.get(0)).unwrap();
    assert_eq!(fechado, 1000);
}

#[test]
fn din17_devolucoes_parciais_em_meses_distintos_nao_deixam_centavo() {
    conferir_acerto_parcial(false);
}

#[test]
fn din17_desconto_no_receber_nao_muda_comissao_das_devolucoes_parciais() {
    conferir_acerto_parcial(true);
}

fn conferir_acerto_parcial(crediario: bool) {
    let l = Loja::nova();
    let p = l.peca("Peça", "5");
    produtos::definir_comissao(l.c(), &p, Some(10_000), &l.u, l.d()).unwrap();
    let v = if crediario {
        let cliente_id = l.cliente("Cliente teste");
        let v = l.vender(&[(&p, "2", "10")], "0,01", "crediario", &cliente_id);
        receber::receber(
            l.c(),
            l.d(),
            &l.u,
            &receber::ReceberEntrada {
                cliente_id,
                forma: "dinheiro".into(),
                desconto: "0,02".into(),
                ..Default::default()
            },
        )
        .unwrap();
        v
    } else {
        l.vender(&[(&p, "2", "10")], "0,01", "pix", "")
    };
    let c = l.c();
    c.execute("UPDATE venda SET criado_em='2026-01-10T12:00:00Z' WHERE id=?1", [&v]).unwrap();
    crate::comissoes::fechar(c, l.d(), &l.u, &l.u, "01/01/2026", "31/01/2026", "").unwrap();
    c.execute("UPDATE comissao_fechamento SET criado_em='2026-02-01T12:00:00Z'", []).unwrap();
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    for mes in ["02", "03"] {
        let d = devolucoes::devolver(
            c,
            l.d(),
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![ItemDev { venda_item_id: item.clone(), quantidade: "1".into(), ..Default::default() }],
                destino: "pix".into(),
                resto: String::new(),
                motivo: "Teste".into(),
            },
        )
        .unwrap();
        c.execute("UPDATE devolucao SET criado_em=?1 WHERE id=?2", params![format!("2026-{mes}-05T12:00:00Z"), d])
            .unwrap();
    }
    let mes = |m| {
        let data = format!("05/{m}/2026");
        crate::comissoes::relatorio(c, &data, &data).unwrap().vendedores[0].v_comissao
    };
    assert_eq!((mes("02"), mes("03")), (-1000, -999));
}

/// A devolução feita na dev.3 (ou que chega de uma dev.3) não tem `base_comissao`: continua tirando a parte dela da comissão,
/// e a devolução seguinte parte do saldo certo.
#[test]
fn devolucao_sem_a_parte_da_comissao_continua_abatendo() {
    let l = Loja::nova();
    let p = l.peca("Peça", "5");
    produtos::definir_comissao(l.c(), &p, Some(1000), &l.u, l.d()).unwrap();
    let v = l.vender(&[(&p, "4", "10")], "4", "pix", "");
    let c = l.c();
    let hoje = crate::fiscal::data_br(&crate::fiscal::hoje(c).unwrap());
    let comissao = || crate::comissoes::relatorio(c, &hoje, &hoje).unwrap().vendedores[0].comissao.clone();
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let devolver = |quantidade: &str| {
        devolucoes::devolver(
            c,
            l.d(),
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![ItemDev {
                    venda_item_id: item.clone(),
                    quantidade: quantidade.into(),
                    ..Default::default()
                }],
                destino: "pix".into(),
                resto: String::new(),
                motivo: "Teste".into(),
            },
        )
        .unwrap()
    };
    assert_eq!(comissao(), "3,60");
    devolver("1");
    assert_eq!(comissao(), "2,70");
    c.execute("UPDATE devolucao_item SET base_comissao=0", []).unwrap();
    assert_eq!(comissao(), "2,70");
    let segunda = devolver("1");
    let base: i64 = c
        .query_row("SELECT base_comissao FROM devolucao_item WHERE devolucao_id=?1", [&segunda], |l| l.get(0))
        .unwrap();
    assert_eq!((base, comissao().as_str()), (900, "1,80"));
    devolver("2");
    assert_eq!(comissao(), "0,00");
}

#[test]
fn din17_duas_devolucoes_offline_limite_e_desfazimento() {
    duas_devolucoes_offline(false, false);
}

#[test]
fn din17_duas_devolucoes_offline_desfazer_apos_fechar() {
    duas_devolucoes_offline(true, false);
}

#[test]
fn din17_reabrir_primeiro_o_mais_recente_mesmo_com_saldo_positivo() {
    let l = Loja::nova();
    let p = l.peca("Peça", "5");
    produtos::definir_comissao(l.c(), &p, Some(1000), &l.u, l.d()).unwrap();
    for (mes, fim) in [("02", "28"), ("03", "31")] {
        let v = l.vender(&[(&p, "1", "10")], "", "pix", "");
        l.c()
            .execute("UPDATE venda SET criado_em=?1 WHERE id=?2", params![format!("2026-{mes}-10T12:00:00Z"), v])
            .unwrap();
        crate::comissoes::fechar(l.c(), l.d(), &l.u, &l.u, &format!("01/{mes}/2026"), &format!("{fim}/{mes}/2026"), "")
            .unwrap();
    }
    let id = |mes: &str| {
        l.c()
            .query_row("SELECT id FROM comissao_fechamento WHERE de=?1 AND valor>0", [format!("2026-{mes}-01")], |l| {
                l.get::<_, String>(0)
            })
            .unwrap()
    };
    let reabrir = |mes| crate::comissoes::reabrir(l.c(), l.d(), &l.u, &id(mes));
    assert!(reabrir("02").unwrap_err().to_string().contains("01/03/2026"));
    reabrir("03").unwrap();
    reabrir("02").unwrap();
}

#[test]
fn din17_nao_pular_acerto_que_ainda_esta_aberto() {
    duas_devolucoes_offline(false, true);
}

fn duas_devolucoes_offline(fechar: bool, pular: bool) {
    let mut a = Loja::nova();
    let p = a.peca("Filtro", "5");
    produtos::definir_comissao(a.c(), &p, Some(10_000), &a.u, a.d()).unwrap();
    let cliente_id = a.cliente("Cliente teste");
    let v = a.vender(&[(&p, "2", "10")], "0,01", "crediario", &cliente_id);
    receber::receber(
        a.c(),
        a.d(),
        &a.u,
        &receber::ReceberEntrada {
            cliente_id,
            forma: "dinheiro".into(),
            desconto: "0,01".into(),
            ..Default::default()
        },
    )
    .unwrap();
    a.c().execute("UPDATE venda SET criado_em='2026-01-10T12:00:00Z' WHERE id=?1", [&v]).unwrap();
    crate::comissoes::fechar(a.c(), a.d(), &a.u, &a.u, "01/01/2026", "31/01/2026", "").unwrap();
    a.c().execute("UPDATE comissao_fechamento SET criado_em='2026-02-01T12:00:00Z'", []).unwrap();
    let mut b = Loja { b: Banco::em_memoria().unwrap(), u: a.u.clone() };
    crate::testes_fase6::trocar(&mut a.b, &mut b.b);
    caixa::abrir(b.c(), b.d(), &b.u, "Caixa 2", "0").unwrap();
    let item = devolucoes::da_venda(a.c(), &v).unwrap().itens[0].venda_item_id.clone();
    let devolver = |l: &Loja, dia: &str| {
        let d = devolucoes::devolver(
            l.c(),
            l.d(),
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                destino: "pix".into(),
                resto: String::new(),
                motivo: "Teste".into(),
                itens: vec![ItemDev { venda_item_id: item.clone(), quantidade: "1".into(), ..Default::default() }],
            },
        )
        .unwrap();
        l.c()
            .execute("UPDATE devolucao SET criado_em=?1 WHERE id=?2", params![format!("2026-02-{dia}T12:00:00Z"), d])
            .unwrap();
        d
    };
    let primeira = devolver(&a, "02");
    let segunda = devolver(&b, "03");
    if pular {
        b.c().execute("UPDATE devolucao SET criado_em='2026-03-03T12:00:00Z' WHERE id=?1", [segunda]).unwrap();
    }
    crate::testes_fase6::trocar(&mut b.b, &mut a.b);
    if pular {
        for l in [&a, &b] {
            let r = crate::comissoes::fechar(l.c(), l.d(), &l.u, &l.u, "01/03/2026", "31/03/2026", "");
            assert!(r.unwrap_err().to_string().contains("01/02/2026"));
            let count: i64 = l.c().query_row("SELECT COUNT(*) FROM comissao_fechamento", [], |r| r.get(0)).unwrap();
            assert_eq!(count, 1);
        }
        return;
    }
    let saldo = |l: &Loja, de: &str| {
        let r = crate::comissoes::relatorio(l.c(), de, "28/02/2026").unwrap();
        (r.vendedores[0].v_vendido, r.vendedores[0].v_comissao)
    };
    for l in [&a, &b] {
        assert_eq!(saldo(l, "01/02/2026"), (-1998, -1999));
        assert_eq!(saldo(l, "03/02/2026"), (-999, -999));
    }
    if fechar {
        crate::comissoes::fechar(a.c(), a.d(), &a.u, &a.u, "01/02/2026", "28/02/2026", "").unwrap();
        a.c()
            .execute("UPDATE comissao_fechamento SET criado_em='2026-03-01T12:00:00Z' WHERE de='2026-02-01'", [])
            .unwrap();
    }
    devolucoes::desfazer(a.c(), a.d(), &a.u, &primeira, "Teste").unwrap();
    a.c().execute("UPDATE devolucao SET cancelado_em='2026-03-02T12:00:00Z' WHERE id=?1", [primeira]).unwrap();
    crate::testes_fase6::trocar(&mut a.b, &mut b.b);
    for l in [&a, &b] {
        if fechar {
            assert_eq!(saldo(l, "01/02/2026"), (-1998, -1999));
            let marco = crate::comissoes::relatorio(l.c(), "02/03/2026", "02/03/2026").unwrap();
            assert_eq!(marco.vendedores[0].v_comissao, 999);
        } else {
            assert_eq!(saldo(l, "01/02/2026"), (-999, -1000));
        }
    }
}

#[test]
fn din17_desfazer_no_mesmo_segundo_nao_desloca_o_centavo() {
    let l = Loja::nova();
    let c = l.c();
    let p = l.peca("Peça", "5");
    produtos::definir_comissao(c, &p, Some(10_000), &l.u, l.d()).unwrap();
    let v = l.vender(&[(&p, "2", "10")], "0,01", "pix", "");
    c.execute("UPDATE venda SET criado_em='2026-01-10T12:00:00Z' WHERE id=?1", [&v]).unwrap();
    crate::comissoes::fechar(c, l.d(), &l.u, &l.u, "01/01/2026", "31/01/2026", "").unwrap();
    c.execute("UPDATE comissao_fechamento SET criado_em='2026-02-01T12:00:00Z'", []).unwrap();
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let devolver = |hora: &str| {
        let d = devolucoes::devolver(
            c,
            l.d(),
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![ItemDev { venda_item_id: item.clone(), quantidade: "1".into(), ..Default::default() }],
                destino: "pix".into(),
                resto: String::new(),
                motivo: "Teste".into(),
            },
        )
        .unwrap();
        c.execute("UPDATE devolucao SET criado_em=?1 WHERE id=?2", params![hora, d]).unwrap();
        d
    };
    let primeira = devolver("2026-02-02T12:00:00Z");
    let hora = "2026-02-03T12:00:00Z";
    let segunda = devolver(hora);
    assert!(primeira < segunda);
    devolucoes::desfazer(c, l.d(), &l.u, &primeira, "Teste").unwrap();
    c.execute("UPDATE devolucao SET cancelado_em=?1 WHERE id=?2", params![hora, primeira]).unwrap();
    let r = crate::comissoes::relatorio(c, "03/02/2026", "03/02/2026").unwrap();
    assert_eq!(r.vendedores[0].v_comissao, -999);
}

#[test]
fn din18_receita_negativa_nao_infla_o_percentual_do_painel() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "5");
    let outra = l.peca("Outra", "5");
    let v = l.vender(&[(&p, "1", "100")], "", "pix", "");
    l.mudar_data("venda", "criado_em", &v, 40);
    let item = devolucoes::da_venda(l.c(), &v).unwrap().itens[0].venda_item_id.clone();
    l.vender(&[(&p, "2", "10"), (&outra, "1", "100")], "", "pix", "");
    devolucoes::devolver(
        l.c(),
        l.d(),
        &l.u,
        &devolucoes::Entrada {
            venda_id: v,
            itens: vec![ItemDev { venda_item_id: item, quantidade: "1".into(), ..Default::default() }],
            destino: "pix".into(),
            resto: String::new(),
            motivo: "Teste".into(),
        },
    )
    .unwrap();
    let painel = crate::painel::resumo(l.c()).unwrap();
    assert_eq!(painel.mais_vendidos[0].percentual, "100%");
    assert_eq!(painel.mais_vendidos.len(), 1);
    assert_eq!(painel.devolucoes_pecas[0].saldo, "-80,00");
}

#[test]
fn din18_painel_e_dre_somam_fichas_sem_perder_a_origem_da_venda() {
    let l = Loja::nova();
    let anterior = l.peca("Filtro anterior", "5");
    let atual = l.peca("Filtro atual", "5");
    let v = l.vender(&[(&anterior, "3", "10")], "6", "pix", "");
    l.vender(&[(&atual, "5", "10")], "", "pix", "");
    l.c()
        .execute(
            "INSERT INTO produto_juncao(produto_id,para_id,em,por,motivo) VALUES (?1,?2,?3,?4,'Teste')",
            params![anterior, atual, crate::tempo::agora(), l.u],
        )
        .unwrap();
    let painel = crate::painel::resumo(l.c()).unwrap().mais_vendidos;
    let dre = indicadores(l.c(), &Filtro::default(), "", 10).unwrap().por_receita;
    assert_eq!((painel.len(), dre.len()), (1, 1));
    assert_eq!(painel[0].nome, "Filtro atual");
    assert_eq!(painel[0].valor, "74,00");
    assert_eq!(dre[0].nome, painel[0].nome);
    assert_eq!(dre[0].receita, painel[0].valor);
    assert_eq!(dre[0].quantidade, "8");
    let original: String =
        l.c().query_row("SELECT produto_id FROM venda_item WHERE venda_id=?1", [v], |r| r.get(0)).unwrap();
    assert_eq!(original, anterior);
}

#[test]
fn din18_desconto_geral_tambem_no_painel() {
    let (l, _) = venda_com_centavo();
    let painel = crate::painel::resumo(l.c()).unwrap().mais_vendidos;
    let dre = indicadores(l.c(), &Filtro::default(), "", 10).unwrap().por_receita;
    let primeira = painel.iter().find(|p| p.nome == "Primeira").unwrap();
    assert_eq!(primeira.valor, "9,99");
    assert_eq!(primeira.valor, dre.iter().find(|p| p.nome == primeira.nome).unwrap().receita);
}

#[test]
fn din18_devolucao_de_venda_anterior_aparece_no_mes_certo() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "5");
    let v = l.vender(&[(&p, "1", "10")], "2", "pix", "");
    l.mudar_data("venda", "criado_em", &v, 40);
    let dia = l
        .c()
        .query_row("SELECT date(criado_em,'localtime') FROM venda WHERE id=?1", [&v], |r| r.get::<_, String>(0))
        .unwrap();
    let antigo = Filtro {
        periodo: "personalizado".into(),
        de: fiscal::data_br(&dia),
        ate: fiscal::data_br(&dia),
        ..Default::default()
    };
    let item = devolucoes::da_venda(l.c(), &v).unwrap().itens[0].venda_item_id.clone();
    let d = devolucoes::devolver(
        l.c(),
        l.d(),
        &l.u,
        &devolucoes::Entrada {
            venda_id: v,
            itens: vec![ItemDev { venda_item_id: item, quantidade: "1".into(), ..Default::default() }],
            destino: "pix".into(),
            resto: String::new(),
            motivo: "Teste".into(),
        },
    )
    .unwrap();
    let anterior = indicadores(l.c(), &antigo, "", 10).unwrap();
    assert_eq!(anterior.por_receita[0].receita, "8,00");
    let consultar = || {
        let a = serde_json::to_value(crate::painel::resumo(l.c()).unwrap()).unwrap();
        let b = serde_json::to_value(indicadores(l.c(), &Filtro::default(), "", 10).unwrap()).unwrap();
        (a, b)
    };
    let (a, b) = consultar();
    for r in [&a, &b] {
        assert_eq!(r["devolucoesPecas"][0]["nome"], "Filtro");
        assert_eq!(r["devolucoesPecas"][0]["valor"], "8,00");
        assert_eq!(r["devolucoesPecas"][0]["quantidade"], "1");
        assert_eq!(r["devolucoesPecas"][0]["saldo"], "-8,00");
    }
    l.vender(&[(&p, "3", "10")], "", "pix", "");
    let (a, b) = consultar();
    assert_eq!(a["maisVendidos"][0]["valor"], "22,00");
    assert_eq!(b["porReceita"][0]["receita"], "22,00");
    assert_eq!(b["porQuantidade"][0]["quantidade"], "2");
    assert_eq!(b["porLucro"][0]["lucro"], "12,00");
    devolucoes::desfazer(l.c(), l.d(), &l.u, &d, "Teste").unwrap();
    let (a, b) = consultar();
    assert_eq!(a["maisVendidos"][0]["valor"], "30,00");
    assert_eq!(b["porReceita"][0]["receita"], "30,00");
    for r in [&a, &b] {
        assert_eq!(r["devolucoesPecas"], serde_json::json!([]));
    }
}

/// Metas: grava, calcula o atingido, tira e registra na auditoria.
#[test]
fn dre_metas() {
    let l = Loja::nova();
    let p = l.peca("Filtro", "60");
    l.vender(&[(&p, "1", "100")], "", "dinheiro", "");
    let id = salvar_meta(
        l.c(),
        l.d(),
        &l.u,
        &MetaEntrada { periodo: "mes".into(), indicador: "vendas".into(), valor: "400".into(), ..Default::default() },
    )
    .unwrap();
    assert_eq!(id, "meta:mes:vendas:loja");
    salvar_meta(
        l.c(),
        l.d(),
        &l.u,
        &MetaEntrada { periodo: "mes".into(), indicador: "margem".into(), valor: "30".into(), ..Default::default() },
    )
    .unwrap();
    salvar_meta(
        l.c(),
        l.d(),
        &l.u,
        &MetaEntrada {
            periodo: "semana".into(),
            indicador: "quantidade".into(),
            vendedor_id: l.u.clone(),
            valor: "2".into(),
        },
    )
    .unwrap();
    let m = metas(l.c()).unwrap();
    let vendas = m.iter().find(|x| x.indicador == "vendas").unwrap();
    assert_eq!(
        (vendas.meta.as_str(), vendas.realizado.as_str(), vendas.diferenca.as_str(), vendas.percentual.as_str()),
        ("R$ 400,00", "R$ 100,00", "R$ -300,00", "25%")
    );
    assert!(!vendas.atingida);
    let margem = m.iter().find(|x| x.indicador == "margem").unwrap();
    assert_eq!((margem.realizado.as_str(), margem.atingida), ("40%", true));
    let semana = m.iter().find(|x| x.periodo == "semana").unwrap();
    assert_eq!(
        (semana.vendedor.as_str(), semana.realizado.as_str(), semana.percentual.as_str()),
        ("Maria", "1", "50%")
    );
    // Valores inválidos.
    for (ind, v) in [("margem", "101"), ("vendas", "-5"), ("inventado", "1"), ("quantidade", "1,5")] {
        assert!(
            salvar_meta(
                l.c(),
                l.d(),
                &l.u,
                &MetaEntrada { indicador: ind.into(), valor: v.into(), ..Default::default() }
            )
            .is_err(),
            "{ind} {v}"
        );
    }
    // Tirar.
    salvar_meta(
        l.c(),
        l.d(),
        &l.u,
        &MetaEntrada { indicador: "vendas".into(), valor: "".into(), ..Default::default() },
    )
    .unwrap();
    assert!(metas(l.c()).unwrap().iter().all(|x| x.indicador != "vendas"));
    let n: i64 = l.c().query_row("SELECT COUNT(*) FROM auditoria WHERE acao = 'dre.meta'", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 4);
}

/// Resumo do Painel e o impresso.
#[test]
fn dre_resumo_do_painel_e_impresso() {
    let l = cenario();
    salvar_meta(
        l.c(),
        l.d(),
        &l.u,
        &MetaEntrada { indicador: "vendas".into(), valor: "1000".into(), ..Default::default() },
    )
    .unwrap();
    let r = resumo_painel(l.c()).unwrap();
    assert_eq!(r.vendas_liquidas, "430,00");
    assert_eq!((r.lucro_bruto.as_str(), r.margem_bruta.as_str()), ("120,00", "40%"));
    assert_eq!(r.despesas, "1.000,00");
    assert_eq!((r.resultado.as_str(), r.resultado_negativo, r.estado.as_str()), ("-878,00", true, "incompleto"));
    assert_eq!(r.ticket, "143,33");
    assert!(r.avisos.iter().any(|a| a.contains("sem custo")));
    assert!(r.avisos.iter().any(|a| a.contains("Meta de vendas líquidas")));
    let h = html(l.c(), &Filtro::default()).unwrap();
    assert!(h.contains("Resultado gerencial estimado") && h.contains("-878,00") && h.contains("contador"));
    assert!(!h.contains("Lucro líquido"));
}

/// A classificação de fábrica (migração 0021).
#[test]
fn dre_classificacao_de_fabrica() {
    let l = Loja::nova();
    let c = classificacao(l.c()).unwrap();
    let g = |id: &str| c.categorias.iter().find(|x| x.id == id).unwrap().grupo.clone();
    assert_eq!(g("cat-fornecedores"), "estoque");
    assert_eq!(g("cat-aluguel"), "fixa");
    assert_eq!(g("cat-impostos"), "tributos_venda");
    assert_eq!(g("cat-comissoes"), "variavel");
    assert_eq!(g("cat-tarifas"), "despesa_financeira");
    assert_eq!(g("cat-outras-entradas"), "outra_receita_operacional");
    assert!(!c.confirmada);
    assert_eq!(c.grupos.len(), GRUPOS.len());
}

/// E03 (passo 7.3): o aviso da peça sem custo diz o que o cálculo faz (e a
/// especificação aprovada, `docs/DRE-gerencial.md` §3 e §6): a venda dela
/// ENTRA no lucro bruto, sem o custo, e por isso o lucro fica incompleto (o de
/// verdade é menor). O texto de antes dizia que essas peças "não entram como
/// lucro", o contrário do número mostrado.
#[test]
fn e03_aviso_da_peca_sem_custo_conforme_o_calculo() {
    let l = cenario();
    let d = l.dre("mes");
    // O cálculo (o mesmo do dre_cenario_manual): os 50,00 sem custo estão no lucro bruto.
    assert_eq!(d.numeros.lucro_bruto, 120_00, "300 − 180: inclui a venda de 50,00 sem custo");
    let p = d.pendencias.iter().find(|p| p.codigo == "sem_custo").expect("a pendência da peça sem custo");
    assert!(!p.texto.contains("não entram como lucro"), "o aviso contradiz o cálculo: {}", p.texto);
    assert!(p.texto.contains("entra no lucro bruto sem o custo"), "o aviso não diz o que o cálculo faz: {}", p.texto);
    assert!(p.texto.contains("R$ 50,00"), "{}", p.texto);
}

/// VIS33-12 (passo 7.3): nas linhas de dedução ("(−) …"), o valor e o % saem
/// sem o sinal (o "(−)" do nome já diz que subtrai); o `v` continua com sinal
/// (a conta e a cor da tela não mudam). Antes: "(−) CMV … −60% … R$ −180,00".
#[test]
fn vis33_12_deducao_sem_sinal_duplo() {
    let l = cenario();
    let d = l.dre("mes");
    let cmv = d.linhas.iter().find(|x| x.id == "cmv").unwrap();
    assert_eq!((cmv.valor.as_str(), cmv.percentual.as_str(), cmv.v), ("180,00", "60%", -180_00));
    let desc = d.linhas.iter().find(|x| x.id == "descontos").unwrap();
    assert_eq!((desc.valor.as_str(), desc.v), ("20,00", -20_00));
    for linha in d.linhas.iter().filter(|x| x.nome.starts_with("(−)")) {
        assert!(!linha.valor.starts_with('-') || linha.v > 0, "{}: {}", linha.id, linha.valor);
    }
    // Os subtotais continuam com o sinal (o resultado negativo é negativo).
    let res = d.linhas.iter().find(|x| x.id == "resultado").unwrap();
    assert_eq!(res.valor, "-878,00");
}

/// H17 (passo 7.3): na comparação com o período anterior, a despesa que sobe é
/// piora (vermelho), e a que desce é melhora (verde). O `subiu` continua dizendo
/// só a direção; o `melhorou` diz se a mudança é boa para a loja.
#[test]
fn h17_despesa_que_sobe_vem_como_piora() {
    let l = Loja::nova();
    // "Mês anterior" (completo) comparado com o mês antes dele: as despesas
    // mensais só se comparam entre meses completos.
    let mes = l.mes();
    let (m, a): (i32, i32) = (mes[..2].parse().unwrap(), mes[3..].parse().unwrap());
    let antes = |n: i32| {
        let t = a * 12 + (m - 1) - n;
        format!("{:02}/{}", t % 12 + 1, t / 12)
    };
    l.conta("cat-aluguel", "Aluguel de dois meses atrás", "500", &antes(2));
    l.conta("cat-aluguel", "Aluguel do mês passado", "800", &antes(1));
    let d = l.dre("mes_anterior");
    let desp = d.variacoes.iter().find(|v| v.nome == "Despesas registradas");
    let Some(desp) = desp else {
        panic!("sem a comparação das despesas: {:?}", d.variacoes.iter().map(|v| &v.nome).collect::<Vec<_>>())
    };
    assert_eq!((desp.variacao.as_str(), desp.subiu), ("+60%", true), "{desp:?}");
    assert!(!desp.melhorou, "despesa que sobe veio como melhora: {desp:?}");
    let res = d.variacoes.iter().find(|v| v.nome == "Resultado estimado").unwrap();
    assert_eq!(res.melhorou, res.subiu, "no resultado, subir é bom: {res:?}");
}

fn devolucao_de_teste(l: &Loja, venda: &str, q: &str) -> devolucoes::Entrada {
    let item = devolucoes::da_venda(l.c(), venda).unwrap().itens[0].venda_item_id.clone();
    devolucoes::Entrada {
        venda_id: venda.into(),
        itens: vec![ItemDev { venda_item_id: item, quantidade: q.into(), ..Default::default() }],
        destino: "pix".into(),
        motivo: "Teste".into(),
        ..Default::default()
    }
}

fn custos_da_peca(l: &Loja, p: &str) -> (i64, i64, i64, i64) {
    let hoje = fiscal::hoje(l.c()).unwrap();
    let n = l.dre("mes").numeros;
    let itens = movimento_itens(l.c(), &hoje, &hoje, "", false).unwrap();
    let (_, reposto) = devolucoes::no_periodo(l.c(), &hoje, &hoje).unwrap();
    (n.cmv, n.perda_defeito, itens.produtos[p].cmv, reposto)
}

#[test]
fn revisao_dinheiro_defeito_so_na_parte_entregue() {
    let l = Loja::nova();
    let p = l.peca("Teste", "1");
    let venda = VendaEntrada {
        cliente_id: l.cliente("Teste"),
        tabela: 1,
        itens: vec![ItemEntrada {
            produto_id: p.clone(),
            quantidade: "102".into(),
            encomendar: true,
            ..Default::default()
        }],
        pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: "204".into(), ..Default::default() }],
        ..Default::default()
    };
    let v = vendas::concluir(l.c(), l.d(), &l.u, &venda).unwrap();
    let mut e = devolucao_de_teste(&l, &v, "3");
    e.itens[0].defeito = true;
    e.itens[0].da_encomenda = "2".into();
    let id = devolucoes::devolver(l.c(), l.d(), &l.u, &e).unwrap();
    assert_eq!(crate::estoque::saldo(l.c(), &p).unwrap(), 0);
    assert_eq!(custos_da_peca(&l, &p), (10000, 100, 10000, 200));
    devolucoes::desfazer(l.c(), l.d(), &l.u, &id, "Teste").unwrap();
    assert_eq!(crate::estoque::saldo(l.c(), &p).unwrap(), -2000);
    assert_eq!(custos_da_peca(&l, &p), (10200, 0, 10200, 0));
}

#[test]
fn revisao_dinheiro_meia_unidade_nao_volta_ao_estoque() {
    let l = Loja::nova();
    let p = l.peca("Teste", "1");
    let v = l.vender(&[(&p, "1", "2")], "", "pix", "");
    let e = devolucao_de_teste(&l, &v, "0,5");
    assert!(devolucoes::devolver(l.c(), l.d(), &l.u, &e).is_err());
    assert_eq!(crate::estoque::saldo(l.c(), &p).unwrap(), 99000);
    assert_eq!(l.dre("mes").numeros.devolucoes, 0);
}

#[test]
fn revisao_dinheiro_custo_de_duas_metades_e_estorno() {
    let l = Loja::nova();
    let p = l.peca("Teste", "1,01");
    l.c().execute("UPDATE produto SET unidade='MT' WHERE id=?1", [&p]).unwrap();
    let v = l.vender(&[(&p, "1", "3")], "", "pix", "");
    let e = devolucao_de_teste(&l, &v, "0,5");
    let a = devolucoes::devolver(l.c(), l.d(), &l.u, &e).unwrap();
    devolucoes::devolver(l.c(), l.d(), &l.u, &e).unwrap();
    assert_eq!(custos_da_peca(&l, &p), (0, 0, 0, 101));
    devolucoes::desfazer(l.c(), l.d(), &l.u, &a, "Teste").unwrap();
    assert_eq!(custos_da_peca(&l, &p), (50, 0, 50, 51));
}

#[test]
fn revisao_dinheiro_comissao_de_parte_sem_valor() {
    let l = Loja::nova();
    let p = l.peca("Teste", "0");
    produtos::definir_comissao(l.c(), &p, Some(5000), &l.u, l.d()).unwrap();
    let v = l.vender(&[(&p, "4", "0,01")], "0,02", "pix", "");
    let e = devolucao_de_teste(&l, &v, "1");
    let hoje = fiscal::data_br(&fiscal::hoje(l.c()).unwrap());
    for esperado in [1, 1, 0, 0] {
        devolucoes::devolver(l.c(), l.d(), &l.u, &e).unwrap();
        let r = crate::comissoes::relatorio(l.c(), &hoje, &hoje).unwrap();
        assert_eq!(r.vendedores[0].v_comissao, esperado);
    }
}

#[test]
fn revisao_dinheiro_desconto_do_item_em_quatro_devolucoes() {
    let l = Loja::nova();
    let p = l.peca("Teste", "0");
    let venda = VendaEntrada {
        tabela: 1,
        itens: vec![ItemEntrada {
            produto_id: p,
            quantidade: "4".into(),
            preco: "0,01".into(),
            desconto: "0,02".into(),
            ..Default::default()
        }],
        pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: "0,02".into(), ..Default::default() }],
        ..Default::default()
    };
    let v = vendas::concluir(l.c(), l.d(), &l.u, &venda).unwrap();
    let e = devolucao_de_teste(&l, &v, "1");
    for _ in 0..4 {
        devolucoes::devolver(l.c(), l.d(), &l.u, &e).unwrap();
    }
    let valores: (i64, i64, i64) = l
        .c()
        .query_row("SELECT SUM(valor), SUM(valor_item), MIN(valor_item) FROM devolucao_item", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!(valores, (2, 2, 0));
}
