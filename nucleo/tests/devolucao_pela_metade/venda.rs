//! BUG-20261225-CNVP: a venda que ainda está chegando de outro computador. Cancelada pela metade, as peças que faltavam não
//! voltavam ao estoque e o que o cliente pagou contava como nada; devolvida pela metade, a peça de R$ 30,00 valia R$ 120,00.
//! Até ela estar inteira, o outro computador não a cancela nem devolve peças dela, e diz o que está acontecendo.

use super::*;
use rustinho_nucleo::{encomendas, oficina};

const VENDA_CHEGANDO: &str =
    "Esta venda ainda está chegando do outro computador. Nada do que você preencheu se perdeu: \
                              tente de novo em instantes. Se demorar, veja se o outro computador está ligado.";
const VENDA_FALTA_PARTE: &str =
    "Uma parte desta venda, feita em outro computador, não pôde entrar aqui. O gerente vê o que fazer em Configurações › Simultaneidade › \
     Caixas, nas pendências da troca de dados. Nos outros computadores ela está inteira: se não puder esperar, \
     faça por lá.";

/// A venda feita no Caixa A, com o que os outros computadores já tinham antes dela e as partes em que ela viaja.
struct Vendida {
    ana: String,
    bia: String,
    venda: String,
    pecas: Vec<String>,
    antes: Vec<Alteracao>,
    op: Vec<Alteracao>,
    /// O que o Caixa A fez depois dela.
    depois: Vec<Alteracao>,
}

impl Vendida {
    fn nova(a: &Banco, [ana, bia]: [&str; 2], venda: &str, pecas: &[String]) -> Vendida {
        let mut antes = registro(a, 0);
        let chave = json!([venda]).to_string();
        let qual = antes.iter().find(|x| x.tabela == "venda" && x.chave == chave).unwrap().operacao_id.clone();
        let comeca = antes.iter().position(|x| x.operacao_id == qual).unwrap();
        let mut op = antes.split_off(comeca);
        let acaba = op.iter().position(|x| x.operacao_id != qual).unwrap_or(op.len());
        let depois = op.split_off(acaba);
        Vendida { ana: ana.into(), bia: bia.into(), venda: venda.into(), pecas: pecas.to_vec(), antes, op, depois }
    }

    fn simples(n: usize, jeito: &str) -> Vendida {
        let l = loja(n, jeito);
        Vendida::nova(&l.a, [&l.ana, &l.bia], &l.venda, &l.pecas)
    }

    fn outro(&self, nome: &str) -> Banco {
        outro_caixa(&self.antes, &self.ana, nome)
    }

    /// O outro computador, com as primeiras partes da venda.
    fn com_partes(&self, ate: usize) -> Banco {
        let mut b = self.outro("Caixa B");
        for lote in self.op[..ate].chunks(200) {
            sync::aplicar(&mut b.conn, lote).unwrap();
        }
        sync::verificar_depois(&b.conn).unwrap();
        b
    }

    fn cancelar(&self, b: &mut Banco, chave: &str) -> Result<Value, String> {
        comandar(b, &self.bia, "venda_cancelar", chave, json!({ "id": self.venda, "motivo": "Desistiu" }))
    }

    /// Cancelar e devolver uma peça, com cada pessoa e cada jeito: recusado com esta frase, e nada é gravado.
    fn nada_se_mexe(&self, b: &mut Banco, frase: &str, onde: &str) {
        let antes = (ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita"));
        for u in [&self.ana, &self.bia] {
            let d = json!({ "id": self.venda, "motivo": "Desistiu" });
            assert_eq!(comandar(b, u, "venda_cancelar", "cancelar", d).expect_err(onde), frase, "{onde}: cancelar");
            for destino in ["dinheiro", "vale", "pix"] {
                let d = pedido(b, &self.venda, destino, Some("1"));
                let itens = d["itens"].as_array().unwrap().len() as i64;
                let previa = comandar(b, u, "devolucao_calcular", "", d.clone()).unwrap();
                // Com os itens à vista e a frase embaixo, o botão Devolver continua ali para tentar de novo.
                assert_eq!((previa["erro"].as_str(), previa["itens"].as_i64()), (Some(frase), Some(itens)), "{onde}");
                if itens > 0 {
                    let e = comandar(b, u, "devolucao_gravar", "devolver", d).expect_err(onde);
                    assert_eq!(e, frase, "{onde}: devolver em {destino}");
                }
            }
        }
        assert_eq!((ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita")), antes, "{onde}: nada foi gravado");
    }
}

/// Como a loja está, em palavras: a venda, as peças, o que se tem a receber, os cheques, as encomendas, a OS e o orçamento.
fn como_esta(b: &Banco, pecas: &[String]) -> String {
    let lista = |sql: &str| -> String {
        let mut c = b.conn.prepare(sql).unwrap();
        let l: Vec<String> = c.query_map([], |l| l.get(0)).unwrap().map(Result::unwrap).collect();
        l.join("+")
    };
    let saldos: Vec<String> = pecas.iter().map(|p| (estoque::saldo(&b.conn, p).unwrap() / 1000).to_string()).collect();
    format!(
        "venda {}; peças {}; a receber {}; cheques {}; encomendas {}; os {}; orçamento {}; {} avisos",
        lista("SELECT situacao FROM venda WHERE tipo = 'venda'"),
        saldos.join(" "),
        contar(b, "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_receber_saldo WHERE cancelado_em IS NULL"),
        lista("SELECT situacao FROM cheque"),
        lista("SELECT situacao FROM encomenda ORDER BY numero"),
        lista("SELECT situacao FROM ordem_servico"),
        lista("SELECT situacao FROM venda WHERE tipo = 'orcamento'"),
        contar(b, "SELECT COUNT(*) FROM sync_conflito"),
    )
}

/// Uma venda com tudo o que uma venda pode mexer: sai de um orçamento, entrega uma OS e uma encomenda, encomenda o que falta,
/// tem desconto, e é paga em dinheiro (com troco), em duas parcelas e em cheque.
/// 2 da primeira peça e 9 da segunda (que só tem 5) a R$ 30,00, e R$ 50,00 de serviço: 380 - 20 = R$ 360,00.
fn venda_com_tudo() -> (Banco, Vendida) {
    let mut a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap().id;
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap().id;
    let mut f = pessoas::ficha_nova(&a.conn, "cliente").unwrap();
    f.nome = "Cliente de exemplo".into();
    let cliente = pessoas::salvar(&a.conn, &a.dispositivo, &ana, &f).unwrap();
    let pecas: Vec<String> = (0..3).map(|_| peca(&a, &ana)).collect();
    caixa::abrir(&a.conn, &a.dispositivo, &ana, "Caixa A", "50000").unwrap();
    let encomenda = encomendas::EncomendaEntrada {
        cliente_id: cliente.clone(),
        produto_id: pecas[0].clone(),
        quantidade: "2".into(),
        ..Default::default()
    };
    let encomenda = encomendas::criar(&a.conn, &a.dispositivo, &ana, &encomenda).unwrap();
    encomendas::chegou(&a.conn, &a.dispositivo, &ana, &encomenda).unwrap();
    let revisao = oficina::ItemEntradaOs {
        tipo: "servico".into(),
        descricao: "Revisão".into(),
        preco: "50".into(),
        ..Default::default()
    };
    let os = oficina::Entrada {
        cliente_id: cliente.clone(),
        placa: "ABC1D23".into(),
        defeito: "Barulho".into(),
        itens: vec![revisao],
        ..Default::default()
    };
    let os = oficina::salvar(&a.conn, &a.dispositivo, &ana, &os).unwrap();
    let mut d = json!({ "trabalhoId": "", "tabela": 1, "clienteId": cliente, "desconto": "20",
        "itens": [{ "produtoId": pecas[0], "quantidade": "2" },
                  { "produtoId": pecas[1], "quantidade": "9", "encomendar": true },
                  { "produtoId": "", "descricao": "Revisão", "quantidade": "1", "preco": "50" }] });
    let orcamento = comandar(&mut a, &ana, "orcamento_salvar", "orcar", d.clone()).unwrap()["id"].clone();
    let mais = json!({ "orcamentoId": orcamento, "osId": os, "encomendaId": encomenda, "parcelas": 2,
        "cheques": { "quantidade": 1, "banco": "Banco", "numero": "123", "emitente": "Cliente" },
        "pagamentos": [{ "forma": "dinheiro", "valor": "100" }, { "forma": "crediario", "valor": "200" },
                       { "forma": "cheque", "valor": "80" }] });
    d.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
    let venda = comandar(&mut a, &ana, "venda_concluir", "venda", d).unwrap()["id"].as_str().unwrap().to_string();
    let v = Vendida::nova(&a, [&ana, &bia], &venda, &pecas);
    (a, v)
}

/// À mão, com a venda feita e com ela cancelada: o orçamento de onde ela saiu volta a ficar aberto (decisão do dono, 28/12).
const VENDIDA: &str = "venda concluida; peças 3 -4 5; a receber 20000; cheques carteira; encomendas entregue+aberta; \
                       os entregue; orçamento vendido; 0 avisos";
const CANCELADA: &str = "venda cancelada; peças 5 5 5; a receber 0; cheques cancelado; encomendas chegou+cancelada; \
                         os pronta; orçamento aberto; 0 avisos";

/// Em cada ponto da chegada, até a última parte: nada se cancela nem se devolve pela metade. Inteira, ela se cancela, e tudo
/// o que ela mexeu volta, igual nos dois computadores.
#[test]
fn em_cada_ponto_da_chegada_a_venda_com_tudo_espera_para_ser_cancelada() {
    let (a, v) = venda_com_tudo();
    assert_eq!(como_esta(&a, &v.pecas), VENDIDA);
    let mut apareceu = 0;
    for corte in 1..v.op.len() {
        let onde = format!("{corte} de {}", v.op.len());
        let mut b = v.com_partes(corte);
        if contar(&b, "SELECT COUNT(*) FROM venda WHERE tipo = 'venda'") == 0 {
            continue;
        }
        apareceu += 1;
        v.nada_se_mexe(&mut b, VENDA_CHEGANDO, &onde);
        sync::aplicar(&mut b.conn, &v.op[corte..]).unwrap();
        assert_eq!(como_esta(&b, &v.pecas), VENDIDA, "{onde}: chegou toda");
        v.cancelar(&mut b, "cancelar").expect(&onde);
        let mut a = v.com_partes(v.op.len());
        trocar(&mut [&mut a, &mut b]);
        iguais(&a, &b, &onde);
        for banco in [&a, &b] {
            assert_eq!(como_esta(banco, &v.pecas), CANCELADA, "{onde}");
        }
    }
    assert!(apareceu > 15, "a venda aparece antes de estar inteira: {apareceu}");
}

/// O caso medido: 20 peças de R$ 30,00, cortadas em cada ponto. A peça devolvida nunca vale mais do que o cliente pagou, nem
/// na prévia da tela, e o estoque volta a 5 em todas quando a venda, já inteira, é cancelada.
#[test]
fn a_venda_de_20_pecas_nao_estraga_o_estoque_nem_devolve_dinheiro_a_mais() {
    let v = Vendida::simples(20, "dinheiro");
    for corte in (2..v.op.len()).step_by(3).chain([v.op.len() - 1]) {
        let onde = format!("{corte} de {}", v.op.len());
        let mut b = v.com_partes(corte);
        for item in devolucoes::da_venda(&b.conn, &v.venda).unwrap().itens {
            assert_eq!(item.valor_unitario, "30,00", "{onde}");
            let d = json!({ "vendaId": v.venda, "destino": "dinheiro", "motivo": "Peça errada", "trabalhoId": "",
                            "itens": [{ "vendaItemId": item.venda_item_id, "quantidade": "1", "defeito": false }] });
            assert_eq!(comandar(&mut b, &v.ana, "devolucao_calcular", "", d).unwrap()["valor"], "30,00", "{onde}");
        }
        v.nada_se_mexe(&mut b, VENDA_CHEGANDO, &onde);
        sync::aplicar(&mut b.conn, &v.op[corte..]).unwrap();
        v.cancelar(&mut b, "cancelar").expect(&onde);
        for p in &v.pecas {
            assert_eq!(estoque::saldo(&b.conn, p).unwrap(), 5_000, "{onde}");
        }
    }
    // Inteira, uma peça de cada devolvida em dinheiro: 20 x R$ 30,00.
    let mut b = v.com_partes(v.op.len());
    caixa::movimentar(&b.conn, &b.dispositivo, &v.ana, "suprimento", "1000", "Troco").unwrap();
    let d = pedido(&b, &v.venda, "dinheiro", Some("1"));
    comandar(&mut b, &v.bia, "devolucao_gravar", "devolver", d).unwrap();
    assert_eq!(contar(&b, "SELECT SUM(dinheiro) FROM devolucao"), 60_000);
}

/// Com 110 itens, nos lotes de verdade da troca, também para o computador que só fala com o que ainda não a tem toda.
#[test]
fn a_venda_de_110_itens_espera_o_resto_tambem_no_terceiro_computador() {
    let mut l = loja(110, "crediario");
    let v = Vendida::nova(&l.a, [&l.ana, &l.bia], &l.venda, &l.pecas);
    sync::compactar(&l.a.conn).unwrap();
    let (lote, mais) = sync::alteracoes_desde(&l.a.conn, v.antes.last().unwrap().seq, 200).unwrap();
    assert!(mais && lote.len() == 200, "a venda precisa passar de um lote");
    let (mut b, mut t) = (v.outro("Caixa B"), v.outro("Caixa C"));
    sync::aplicar(&mut b.conn, &lote).unwrap();
    levar(&b, &mut t);
    for (banco, onde) in [(&mut b, "110 itens, segundo"), (&mut t, "110 itens, terceiro")] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM venda"), 1, "{onde}");
        v.nada_se_mexe(banco, VENDA_CHEGANDO, onde);
    }
    trocar(&mut [&mut l.a, &mut b, &mut t]);
    v.cancelar(&mut t, "cancelar").unwrap();
    trocar(&mut [&mut l.a, &mut b, &mut t]);
    iguais(&l.a, &t, "110 itens");
    for banco in [&l.a, &b, &t] {
        assert!(v.pecas.iter().all(|p| estoque::saldo(&banco.conn, p).unwrap() == 5_000));
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM conta_receber WHERE cancelado_em IS NULL"), 0);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 0);
    }
}

/// Uma parte dela chegou e não se lê aqui: esperar não adianta. A frase diz onde o gerente resolve, também depois de ele
/// arquivar, e onde fazer se não der para esperar. Consertada a parte, a venda se cancela.
#[test]
fn a_venda_com_uma_parte_que_nao_entrou_diz_onde_resolver() {
    for tabela in ["venda_item", "estoque_movimento", "conta_receber"] {
        let mut v = Vendida::simples(3, "crediario");
        let parte = v.op.iter_mut().rfind(|x| x.tabela == tabela).unwrap();
        let (id, boa) = (parte.id.clone(), parte.dados.replace("[]".into()));
        for arquivar in [false, true] {
            let onde = format!("{tabela}, arquivada: {arquivar}");
            let mut b = v.com_partes(v.op.len());
            if arquivar {
                for p in sync::pendencias_da_troca(&b.conn).unwrap() {
                    sync::arquivar_pendencia(&b.conn, &p.alteracao_id, "Não quero ver", &v.ana).unwrap();
                }
            }
            v.nada_se_mexe(&mut b, VENDA_FALTA_PARTE, &onde);
            if !arquivar {
                b.conn
                    .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", rusqlite::params![id, boa])
                    .unwrap();
                while sync::reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
                v.cancelar(&mut b, "cancelar").expect(&onde);
                assert!(v.pecas.iter().all(|p| estoque::saldo(&b.conn, p).unwrap() == 5_000), "{onde}");
                let abertas = "SELECT COUNT(*) FROM conta_receber WHERE cancelado_em IS NULL";
                assert_eq!(contar(&b, abertas), 0, "{onde}");
            }
        }
    }
}

/// A parte que não se lia foi consertada antes de o resto da venda chegar: agora é só esperar, e a frase diz isso.
#[test]
fn consertada_a_parte_a_venda_volta_a_so_esperar_o_resto() {
    let mut v = Vendida::simples(3, "dinheiro");
    let qual = v.op.iter().position(|x| x.tabela == "estoque_movimento").unwrap();
    let boa = v.op[qual].dados.replace("[]".into());
    let mut b = v.com_partes(qual + 1);
    v.nada_se_mexe(&mut b, VENDA_FALTA_PARTE, "com a parte estragada");
    b.conn
        .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", rusqlite::params![v.op[qual].id, boa])
        .unwrap();
    while sync::reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
    v.nada_se_mexe(&mut b, VENDA_CHEGANDO, "consertada, falta o resto");
    sync::aplicar(&mut b.conn, &v.op[qual + 1..]).unwrap();
    v.cancelar(&mut b, "cancelar").unwrap();
    assert!(v.pecas.iter().all(|p| estoque::saldo(&b.conn, p).unwrap() == 5_000));
}

/// O rascunho de onde a venda saiu não se lê: ele fica à parte, e a venda, que está inteira, não fica presa por causa dele.
#[test]
fn o_rascunho_que_nao_se_le_nao_prende_a_venda() {
    let mut l = loja(1, "dinheiro");
    let g = GuardarEntrada {
        tipo: "venda".into(),
        chave_operacao: "com-rascunho".into(),
        estado: json!({ "clienteNome": "Maria", "chaveVenda": "com-rascunho" }),
        ..Default::default()
    };
    let g = recuperacao::guardar(&l.a.conn, &l.a.dispositivo, &l.ana, g).unwrap();
    let d = json!({ "trabalhoId": g.id, "resumoEsperado": g.resumo_sha256, "tabela": 1, "clienteId": "",
                    "itens": [{ "produtoId": l.pecas[0], "quantidade": "1" }],
                    "pagamentos": [{ "forma": "dinheiro", "valor": "30" }] });
    let feita = comandar(&mut l.a, &l.ana, "venda_concluir", "com-rascunho", d).unwrap();
    let mut v = Vendida::nova(&l.a, [&l.ana, &l.bia], feita["id"].as_str().unwrap(), &l.pecas);
    let rascunho = v.op.iter().rposition(|x| x.tabela == "trabalho").expect("a venda acaba o rascunho");
    v.op[rascunho].dados = Some("{estragado".into());
    // Antes do fim, ela ainda está chegando; no fim (as conclusões vêm por último), está inteira.
    let fim = rascunho + v.op[rascunho..].iter().position(|x| x.tabela == "trabalho_conclusao").unwrap();
    for ate in [fim, v.op.len()] {
        let mut b = v.com_partes(ate);
        assert_eq!(contar(&b, "SELECT COUNT(*) FROM sync_pendencia WHERE tabela = 'trabalho'"), 1, "{ate}");
        if ate < v.op.len() {
            v.nada_se_mexe(&mut b, VENDA_CHEGANDO, "falta o fim");
        } else {
            v.cancelar(&mut b, "cancelar").unwrap();
            assert_eq!(estoque::saldo(&b.conn, &v.pecas[0]).unwrap(), 3_000);
        }
    }
    // O mesmo quando ele já saiu da lista do Caixa A, e aqui só se sabe que mudou.
    l.a.conn.execute("DELETE FROM trabalho", []).unwrap();
    sync::compactar(&l.a.conn).unwrap();
    let v = Vendida::nova(&l.a, [&l.ana, &l.bia], &v.venda, &l.pecas);
    assert!(v.op.iter().any(|x| x.tabela == "trabalho" && x.compactada));
    v.cancelar(&mut v.com_partes(v.op.len()), "cancelar").unwrap();
}

/// A venda que não traz a reserva (a de uma versão antiga): vale a conta dela, que só fecha com todos os pagamentos.
#[test]
fn a_venda_sem_a_reserva_espera_os_pagamentos() {
    let mut v = Vendida::simples(3, "crediario");
    v.op.retain(|x| x.tabela != "trabalho_conclusao");
    let pagos = v.op.iter().rposition(|x| x.tabela == "venda_pagamento").unwrap();
    for ate in 1..=pagos {
        v.nada_se_mexe(&mut v.com_partes(ate), VENDA_CHEGANDO, &format!("{ate} de {pagos}"));
    }
    v.cancelar(&mut v.com_partes(v.op.len()), "cancelar").unwrap();
}

/// O cheque depositado e a encomenda que chegou, antes de o outro computador receber a venda: eles só vêm depois dela, já
/// como estão agora. Até lá, cancelar a venda deixaria o cheque depositado e a encomenda valendo, sem venda nenhuma.
#[test]
fn o_que_mudou_depois_da_venda_tambem_se_espera() {
    let (mut a, v) = venda_com_tudo();
    let cheque: String = a.conn.query_row("SELECT id FROM cheque", [], |l| l.get(0)).unwrap();
    comandar(&mut a, &v.ana, "cheque_depositar", "depositar", json!({ "id": cheque, "conta": "caixa-geral" })).unwrap();
    sync::compactar(&a.conn).unwrap();
    let v = Vendida::nova(&a, [&v.ana, &v.bia], &v.venda, &v.pecas);
    let mut b = v.com_partes(v.op.len());
    assert_eq!(contar(&b, "SELECT COUNT(*) FROM cheque"), 0, "o cheque ainda não veio");
    v.nada_se_mexe(&mut b, VENDA_CHEGANDO, "sem o cheque");
    sync::aplicar(&mut b.conn, &v.depois).unwrap();
    let e = v.cancelar(&mut b, "cancelar").unwrap_err();
    assert_eq!(e, "O cheque nº 123 já foi depositado. Desfaça isso no Financeiro (Cheques) antes.");
    comandar(&mut b, &v.ana, "cheque_desfazer", "desfazer", json!({ "id": cheque, "motivo": "Engano" })).unwrap();
    v.cancelar(&mut b, "cancelar").unwrap();
    trocar(&mut [&mut a, &mut b]);
    iguais(&a, &b, "cheque depositado");
    assert_eq!((como_esta(&a, &v.pecas), como_esta(&b, &v.pecas)), (CANCELADA.into(), CANCELADA.into()));
}

/// A venda que chega não segura as outras, nem as daqui, e a feita aqui se cancela na hora.
#[test]
fn a_venda_que_chega_nao_segura_as_outras() {
    let v = Vendida::simples(3, "dinheiro");
    let mut b = v.com_partes(v.op.len() / 2);
    let d = json!({ "trabalhoId": "", "itens": [{ "produtoId": v.pecas[0], "quantidade": "2" }], "tabela": 1,
                    "clienteId": "", "pagamentos": [{ "forma": "dinheiro", "valor": "60" }] });
    let daqui = comandar(&mut b, &v.bia, "venda_concluir", "daqui", d).unwrap()["id"].as_str().unwrap().to_string();
    let d = pedido(&b, &daqui, "dinheiro", Some("1"));
    // (Ainda que a conta dela não fechasse, como numa venda muito antiga: a feita aqui está sempre toda aqui.)
    b.conn.execute("UPDATE venda SET troco = 1 WHERE id = ?1", [&daqui]).unwrap();
    let dev = comandar(&mut b, &v.bia, "devolucao_gravar", "devolver-daqui", d).unwrap()["id"].clone();
    let motivo = |id: Value| json!({ "id": id, "motivo": "Engano" });
    comandar(&mut b, &v.bia, "devolucao_desfazer", "desfazer", motivo(dev)).unwrap();
    comandar(&mut b, &v.bia, "venda_cancelar", "cancelar-daqui", motivo(json!(daqui))).unwrap();
    v.nada_se_mexe(&mut b, VENDA_CHEGANDO, "a que chega");
}

/// A conferência é feita a cada tecla da devolução: na loja com anos de vendas ela custa o mesmo.
#[test]
fn saber_se_a_venda_esta_inteira_nao_fica_mais_lento_com_os_anos() {
    let l = loja(3, "crediario");
    let medir = || instrucoes(&l.a, || assert_eq!(sync::venda_que_falta(&l.a.conn, &l.venda).unwrap(), None));
    let nova = medir();
    devolucoes_antigas(&l.a, 0, 3000);
    let antiga = medir();
    assert!(antiga <= nova + 2, "centenas de instruções: {nova} e depois {antiga}");
}
