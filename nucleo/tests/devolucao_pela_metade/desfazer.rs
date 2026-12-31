//! O que se desfaz e ainda está chegando de outro computador: a devolução desfeita, a venda cancelada e a compra estornada.
//! Pela metade, o vale já teria saído e as peças não, ou a conta a pagar já não estaria lá com o estoque ainda da compra; e
//! quem desfizesse de novo, no outro computador, tiraria (ou poria) as peças duas vezes.

use super::*;
use std::collections::BTreeSet;

/// O que se desfaz, com cada jeito de pagar ou de devolver o valor.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Qual {
    Devolucao(&'static str),
    Venda(&'static str),
    Compra,
}
use Qual::*;

const TODOS: [Qual; 6] = [
    Devolucao("vale"),
    Devolucao("dinheiro"),
    Devolucao("crediario"),
    Venda("dinheiro"),
    Venda("crediario"),
    Qual::Compra,
];

/// A loja com o que vai ser desfeito já nos três computadores (2 unidades de cada peça, que tinham 5 no estoque).
struct Cena {
    qual: Qual,
    a: Banco,
    ana: String,
    bia: String,
    cliente: String,
    venda: String,
    /// A devolução, a venda ou a compra.
    documento: String,
    pecas: Vec<String>,
    base: Vec<Alteracao>,
}

fn cena(qual: Qual, n: usize) -> Cena {
    cena_com_taxa(qual, n, None)
}

fn cena_com_taxa(qual: Qual, n: usize, taxa: Option<&str>) -> Cena {
    if qual == Qual::Compra {
        let mut c = loja_com_nota(n);
        comandar(&mut c.a, &c.ana, "compra_lancar", "lancar", lancar()).unwrap();
        let base = registro(&c.a, 0);
        let (ana, bia, pecas) = (c.ana, c.bia, c.pecas);
        return Cena {
            qual,
            a: c.a,
            ana,
            bia,
            cliente: String::new(),
            venda: String::new(),
            documento: "nota-1".into(),
            pecas,
            base,
        };
    }
    let (Devolucao(jeito) | Venda(jeito)) = qual else { unreachable!() };
    let mut l = loja_com_taxa(n, jeito, taxa);
    let mut documento = l.venda.clone();
    if let Devolucao(destino) = qual {
        let d = pedido(&l.a, &l.venda, destino, Some("2"));
        let feita = comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        documento = feita["id"].as_str().unwrap().into();
    }
    let base = registro(&l.a, 0);
    Cena { qual, a: l.a, ana: l.ana, bia: l.bia, cliente: l.cliente, venda: l.venda, documento, pecas: l.pecas, base }
}

impl Cena {
    fn desfazer(&self, b: &mut Banco, u: &str, chave: &str) -> Result<(), String> {
        let comando = match self.qual {
            Devolucao(_) => "devolucao_desfazer",
            Venda(_) => "venda_cancelar",
            Qual::Compra => "compra_estornar",
        };
        comandar(b, u, comando, chave, json!({ "id": self.documento, "motivo": "Engano" })).map(|_| ())
    }

    /// Desfaz no primeiro computador, e devolve o que ele tem para mandar.
    fn desfeita_em_a(&mut self) -> Vec<Alteracao> {
        let desde = ultima(&self.a);
        let mut a = std::mem::replace(&mut self.a, Banco::em_memoria().unwrap());
        self.desfazer(&mut a, &self.ana, "desfazer").unwrap();
        self.a = a;
        registro(&self.a, desde)
    }

    fn outro(&self, nome: &str) -> Banco {
        outro_caixa(&self.base, &self.ana, nome)
    }

    /// À mão: como a loja fica com isto feito, desfeito uma vez e desfeito duas vezes.
    fn feito(&self) -> String {
        let n = self.pecas.len() as i64;
        match self.qual {
            Devolucao("vale") => como(["concluida", "1 devolução"], 5, [n * 6_000, 0, 0, 0]),
            Devolucao("dinheiro") => como(["concluida", "1 devolução"], 5, [0, n * 6_000, 0, 0]),
            Devolucao(_) => como(["concluida", "1 devolução"], 5, [n * 2_000, 0, 0, 0]),
            Venda("dinheiro") => como(["concluida", "0 devolução"], 3, [0; 4]),
            Venda(_) => como(["concluida", "0 devolução"], 3, [0, 0, n * 4_000, 0]),
            Qual::Compra => como(["lancada", "0 devolução"], 7, [0, 0, 0, 110_050]),
        }
    }

    fn desfeito(&self, vezes: i64) -> String {
        let n = self.pecas.len() as i64;
        match self.qual {
            Devolucao("crediario") => como(["concluida", "0 devolução"], 5 - 2 * vezes, [0, 0, n * 4_000, 0]),
            Devolucao(_) => como(["concluida", "0 devolução"], 5 - 2 * vezes, [0; 4]),
            Venda(_) => como(["cancelada", "0 devolução"], 3 + 2 * vezes, [0; 4]),
            Qual::Compra => como(["estornada", "0 devolução"], 7 - 2 * vezes, [0; 4]),
        }
    }

    /// O mesmo, lido no computador.
    fn em(&self, b: &Banco) -> String {
        let documento = if self.qual == Qual::Compra { "compra" } else { "venda" };
        let situacao: String =
            b.conn.query_row(&format!("SELECT situacao FROM {documento}"), [], |l| l.get(0)).unwrap();
        let devolucoes = contar(b, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL");
        let saldos: BTreeSet<i64> = self.pecas.iter().map(|p| estoque::saldo(&b.conn, p).unwrap()).collect();
        let valores = [
            "SELECT COALESCE(SUM(saldo), 0) FROM vale_saldo WHERE cancelado_em IS NULL",
            "SELECT COALESCE(SUM(dinheiro), 0) FROM devolucao WHERE cancelado_em IS NULL",
            "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_receber_saldo WHERE cancelado_em IS NULL",
            "SELECT COALESCE(SUM(valor - pago), 0) FROM conta_pagar_saldo WHERE cancelado_em IS NULL",
        ]
        .map(|sql| contar(b, sql));
        como_se_le([&situacao, &format!("{devolucoes} devolução")], &saldos, valores)
    }

    /// Ou nada mudou aqui, ou tudo.
    fn nada_ou_tudo(&self, b: &Banco, chegou: bool, onde: &str) {
        let esperado = if chegou { self.desfeito(1) } else { self.feito() };
        assert_eq!(self.em(b), esperado, "{onde}");
        assert_eq!(contar(b, "SELECT COUNT(*) FROM sync_conflito"), 0, "{onde}: avisos");
    }

    /// Desfazer de novo, com a mesma pessoa e com outra: recusado com esta frase, e nada é gravado.
    fn ninguem_desfaz_de_novo(&mut self, b: &mut Banco, frase: &str, onde: &str) {
        let antes = (ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita"));
        for u in [self.ana.clone(), self.bia.clone()] {
            for chave in ["desfazer", "outra-chave", "outra-chave"] {
                match self.desfazer(b, &u, chave) {
                    Ok(()) => {
                        let mut a = std::mem::replace(&mut self.a, Banco::em_memoria().unwrap());
                        trocar(&mut [&mut a, b]);
                        panic!("{onde}: desfeita duas vezes. Era: {}. Ficou: {}", self.desfeito(1), self.em(&a));
                    }
                    Err(e) => assert_eq!(e, frase, "{onde}"),
                }
            }
        }
        assert_eq!((ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita")), antes, "{onde}: gravou");
    }

    fn chegando(&self) -> &'static str {
        match self.qual {
            Devolucao(_) => {
                "Esta devolução já foi desfeita, e isso está chegando do outro computador. Em instantes ela aparece \
                 desfeita aqui. Se demorar, veja se o outro computador está ligado."
            }
            Venda(_) => {
                "Esta venda já foi cancelada, e isso está chegando do outro computador. Em instantes ela aparece \
                 cancelada aqui. Se demorar, veja se o outro computador está ligado."
            }
            Qual::Compra => {
                "Esta compra já foi estornada, e isso está chegando do outro computador. Em instantes ela aparece \
                 estornada aqui. Se demorar, veja se o outro computador está ligado."
            }
        }
    }

    fn com_o_gerente(&self) -> String {
        format!(
            "{} em outro computador, e isso ainda não entrou inteiro aqui. O gerente vê o que fazer em Configurações › \
             Simultaneidade › Caixas, em Pendências da troca de dados.",
            self.fato()
        )
    }

    fn nao_entrou(&self) -> String {
        let ja = match self.qual {
            Devolucao(_) => "desfeita",
            Venda(_) => "cancelada",
            Qual::Compra => "estornada",
        };
        format!(
            "{} em outro computador, mas isso não pôde entrar aqui. Nos outros computadores ela já está {ja}: o que mais \
             for preciso, faça por lá.",
            self.fato()
        )
    }

    fn fato(&self) -> &'static str {
        match self.qual {
            Devolucao(_) => "Esta devolução já foi desfeita",
            Venda(_) => "Esta venda já foi cancelada",
            Qual::Compra => "Esta compra já foi estornada",
        }
    }

    /// O que diz a tela quando isto já está desfeito aqui.
    fn ja_desfeita(&self) -> &'static str {
        match self.qual {
            Devolucao(_) => "Esta devolução já foi desfeita.",
            Venda(_) => "Esta venda já foi cancelada.",
            Qual::Compra => "Só dá para estornar uma compra lançada.",
        }
    }

    /// Como a pendência se chama na lista do gerente.
    fn nome(&self) -> &'static str {
        match self.qual {
            Devolucao(_) => "Devolução desfeita",
            Venda(_) => "Cancelamento de venda",
            Qual::Compra => "Estorno de compra",
        }
    }

    fn aviso_em_dobro(&self) -> &'static str {
        match self.qual {
            Devolucao(_) => "Devolução desfeita mais de uma vez",
            Venda(_) => "Venda cancelada mais de uma vez",
            Qual::Compra => "Compra estornada mais de uma vez",
        }
    }

    /// O que mais mexeria no dinheiro ou nas peças disto, no outro computador, sem saber que já foi desfeito: (o que é, a
    /// resposta).
    fn mexer(&self, b: &mut Banco, chave: &str) -> Vec<(&'static str, Result<(), String>)> {
        let u = self.bia.clone();
        let mut fazer = |cmd: &str, d: Value| comandar(b, &u, cmd, chave, d).map(|_| ());
        let receber = json!({ "clienteId": self.cliente, "contas": [], "valor": "", "forma": "dinheiro",
                              "trabalhoId": "" });
        match self.qual {
            Devolucao("vale") => {
                let vale: String =
                    self.a.conn.query_row("SELECT id FROM vale", [], |l| l.get(0)).expect("o vale da devolução");
                let d = json!({ "trabalhoId": "", "tabela": 1, "clienteId": self.cliente,
                                "itens": [{ "produtoId": self.pecas[0], "quantidade": "1" }],
                                "pagamentos": [{ "forma": "vale", "valor": "30", "valeId": vale }] });
                vec![("vale", fazer("venda_concluir", d))]
            }
            Devolucao(_) => vec![],
            Venda(jeito) => {
                let itens: Vec<Value> = self
                    .a
                    .conn
                    .prepare("SELECT id FROM venda_item ORDER BY id")
                    .unwrap()
                    .query_map([], |l| l.get::<_, String>(0))
                    .unwrap()
                    .map(|i| json!({ "vendaItemId": i.unwrap(), "quantidade": "1", "defeito": false }))
                    .collect();
                let d = json!({ "vendaId": self.venda, "itens": itens, "destino": "dinheiro", "resto": "",
                                "motivo": "Peça errada", "trabalhoId": "" });
                let mut feitos = vec![("devolução", fazer("devolucao_gravar", d))];
                if jeito == "crediario" {
                    feitos.push(("parcela", fazer("receber_baixar", receber)));
                }
                feitos
            }
            Qual::Compra => {
                let conta: String = self
                    .a
                    .conn
                    .query_row("SELECT id FROM conta_pagar ORDER BY vencimento, id LIMIT 1", [], |l| l.get(0))
                    .unwrap();
                let d = json!({ "contaId": conta, "valor": "", "forma": "dinheiro", "origem": "gaveta" });
                let mudada = json!({ "id": conta, "descricao": "Outra", "valor": "10", "vencimento": "31/12/2026" });
                vec![
                    ("pagar a conta", fazer("pagar_pagar", d)),
                    ("mudar a conta", fazer("pagar_alterar", mudada)),
                    ("tirar a conta", fazer("pagar_cancelar", json!({ "id": conta, "motivo": "Engano" }))),
                ]
            }
        }
    }

    /// Nada disso se faz, com um motivo que se entende, e nada é gravado.
    fn nada_mais_se_mexe(&self, b: &mut Banco, chave: &str, trecho: &str, onde: &str) {
        let antes = (ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita"));
        for (o_que, resposta) in self.mexer(b, chave) {
            let e = resposta.err().unwrap_or_else(|| panic!("{onde}: {o_que}: passou. Ficou: {}", self.em(b)));
            // (A do vale é a mesma em qualquer caso: ele já não serve em nenhum computador.)
            let trecho = if o_que == "vale" && !trecho.is_empty() { "não pode mais ser usado" } else { trecho };
            assert!(e.contains(trecho), "{onde}: {o_que}: {e}");
        }
        assert_eq!((ultima(b), contar(b, "SELECT COUNT(*) FROM operacao_feita")), antes, "{onde}: gravou");
    }
}

fn como(texto: [&str; 2], saldo: i64, valores: [i64; 4]) -> String {
    como_se_le(texto, &BTreeSet::from([saldo * 1_000]), valores)
}

fn como_se_le([situacao, devolucoes]: [&str; 2], saldos: &BTreeSet<i64>, v: [i64; 4]) -> String {
    format!(
        "{situacao}, {devolucoes}, cada peça com {saldos:?}, em vales {}, devolvido em dinheiro {}, a receber {}, a pagar {}",
        v[0], v[1], v[2], v[3]
    )
}

/// Em cada ponto em que a chegada pode parar: aqui nada mudou ainda, ninguém desfaz de novo nem mexe no dinheiro do que já
/// foi desfeito; e, chegando o resto (com uma parte repetida), fica tudo desfeito uma vez só.
#[test]
fn em_cada_ponto_da_chegada_o_que_foi_desfeito_nao_se_desfaz_de_novo() {
    for qual in TODOS {
        let mut c = cena(qual, 3);
        let op = c.desfeita_em_a();
        assert!(op.len() >= 6, "{qual:?}: {}", op.len());
        for corte in 1..op.len() {
            let onde = format!("{qual:?}, {corte} de {}", op.len());
            let mut b = c.outro("Caixa B");
            for _ in 0..2 {
                sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            }
            sync::verificar_depois(&b.conn).unwrap();
            c.ninguem_desfaz_de_novo(&mut b, c.chegando(), &onde);
            c.nada_ou_tudo(&b, false, &onde);
            c.nada_mais_se_mexe(&mut b, "mexer", "está chegando do outro computador", &onde);
            sync::aplicar(&mut b.conn, &op[corte / 2..]).unwrap();
            sync::verificar_depois(&b.conn).unwrap();
            c.nada_ou_tudo(&b, true, &onde);
            c.ninguem_desfaz_de_novo(&mut b, c.ja_desfeita(), &onde);
            c.nada_mais_se_mexe(&mut b, "mexer", "", &onde);
            assert_eq!(contar(&b, "SELECT COUNT(*) FROM trabalho_conclusao WHERE documento_id = ''"), 0, "{onde}");
        }
        let mut b = c.outro("Caixa B");
        sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &format!("{qual:?}"));
        for banco in [&c.a, &b] {
            c.nada_ou_tudo(banco, true, &format!("{qual:?}"));
        }
    }
}

/// O estrago, em números: o que o outro computador mostra com a chegada parada na metade, e o que sobra se ali se desfaz de
/// novo. (Cada linha é uma situação; a lista toda sai na falha.)
#[test]
fn com_110_itens_nada_aparece_pela_metade_nem_se_repete() {
    let mut estragos = Vec::new();
    for qual in [Devolucao("vale"), Venda("crediario"), Qual::Compra] {
        let mut c = cena(qual, 110);
        let op = c.desfeita_em_a();
        assert!(op.len() > 110, "{qual:?}: {}", op.len());
        for corte in [1, 100, op.len() / 2, op.len() - 1] {
            let onde = format!("{qual:?}, 110 itens, chegaram {corte} de {}", op.len());
            let mut b = c.outro("Caixa B");
            sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            if c.em(&b) != c.feito() {
                estragos.push(format!("{onde}: pela metade: {}", c.em(&b)));
            }
            let u = c.bia.clone();
            if c.desfazer(&mut b, &u, "de-novo").is_ok() {
                sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
                estragos.push(format!("{onde}: desfeita de novo: {}", c.em(&b)));
                continue;
            }
            sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
            if c.em(&b) != c.desfeito(1) {
                estragos.push(format!("{onde}: ao chegar tudo: {}", c.em(&b)));
            }
        }
    }
    assert!(estragos.is_empty(), "{} situações:\n{}", estragos.len(), estragos.join("\n"));
}

/// Com os lotes de verdade da troca de dados, que não cortam uma operação que cabe em um: 110 itens numa compra, 210 numa
/// venda ou devolução.
#[test]
fn o_que_nao_cabe_num_lote_tambem_chega_inteiro() {
    for (qual, n) in [(Devolucao("vale"), 210), (Venda("crediario"), 210), (Qual::Compra, 110)] {
        let onde = format!("{qual:?}, {n} itens");
        let mut c = cena(qual, n);
        let desde = ultima(&c.a);
        c.desfeita_em_a();
        sync::compactar(&c.a.conn).unwrap();
        let (lote, mais) = sync::alteracoes_desde(&c.a.conn, desde, 200).unwrap();
        assert!(mais && lote.len() == 200, "{onde}: precisa passar de um lote");
        let mut b = c.outro("Caixa B");
        sync::aplicar(&mut b.conn, &lote).unwrap();
        c.nada_ou_tudo(&b, false, &onde);
        c.ninguem_desfaz_de_novo(&mut b, c.chegando(), &onde);
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &onde);
        c.nada_ou_tudo(&b, true, &onde);
    }
}

/// O terceiro computador só fala com o segundo, que ainda não recebeu tudo; depois o resto chega primeiro a ele.
#[test]
fn o_terceiro_computador_tambem_espera_o_que_foi_desfeito() {
    for qual in TODOS {
        let mut c = cena(qual, 3);
        let op = c.desfeita_em_a();
        for corte in 1..op.len() {
            let onde = format!("{qual:?}, três caixas, {corte} de {}", op.len());
            let (mut b, mut t) = (c.outro("Caixa B"), c.outro("Caixa C"));
            sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
            levar(&b, &mut t);
            c.ninguem_desfaz_de_novo(&mut t, c.chegando(), &onde);
            c.nada_ou_tudo(&t, false, &onde);
            c.nada_mais_se_mexe(&mut t, "mexer", "está chegando do outro computador", &onde);
            // As partes chegam ao terceiro de trás para a frente, e dele voltam ao segundo.
            for parte in op[1..].iter().rev() {
                sync::aplicar(&mut t.conn, std::slice::from_ref(parte)).unwrap();
            }
            c.nada_ou_tudo(&t, true, &onde);
            trocar(&mut [&mut t, &mut b]);
            iguais(&t, &b, &onde);
            c.nada_ou_tudo(&b, true, &onde);
        }
    }
}

/// A devolução grande e o desfazer dela ainda estão os dois a caminho, e as partes chegam misturadas, de dois
/// computadores: o outro nunca mostra um estado que não existiu, e no fim é como se nada tivesse sido devolvido.
#[test]
fn a_devolucao_e_o_desfazer_dela_chegando_juntos() {
    for (semente, destino) in [(3_u64, "vale"), (5, "dinheiro"), (7, "crediario"), (11, "vale")] {
        let mut l = loja(3, destino);
        let desde = ultima(&l.a);
        let d = pedido(&l.a, &l.venda, destino, Some("2"));
        let feita = comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
        let ida = registro(&l.a, desde);
        let meio = ultima(&l.a);
        let d = json!({ "id": feita["id"], "motivo": "Engano" });
        comandar(&mut l.a, &l.ana, "devolucao_desfazer", "desfazer", d).unwrap();
        let volta = registro(&l.a, meio);
        let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
        let mut sorte = semente;
        let mut filas = [ida.iter().peekable(), volta.iter().peekable()];
        while filas.iter_mut().any(|f| f.peek().is_some()) {
            sorte = sorte.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            // (A última parte da volta nunca chega antes da última da ida: todo computador as manda na ordem.)
            let da_volta = (sorte >> 33) % 2 == 1;
            let ultima_da_volta = filas[1].len() == 1 && filas[0].len() > 0;
            let fila = usize::from((da_volta || filas[0].len() == 0) && !ultima_da_volta && filas[1].len() > 0);
            if let Some(parte) = filas[fila].next() {
                sync::aplicar(&mut b.conn, std::slice::from_ref(parte)).unwrap();
            }
            let n = contar(&b, "SELECT COUNT(*) FROM devolucao_item");
            assert!(n == 0 || n == 3, "{destino}: {n} itens");
        }
        trocar(&mut [&mut l.a, &mut b]);
        iguais(&l.a, &b, destino);
        for banco in [&l.a, &b] {
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM devolucao WHERE cancelado_em IS NULL"), 0, "{destino}");
            assert_eq!(contar(banco, "SELECT COALESCE(SUM(valor), 0) FROM vale WHERE cancelado_em IS NULL"), 0);
            for p in &l.pecas {
                assert_eq!(estoque::saldo(&banco.conn, p).unwrap(), 3_000, "{destino}");
            }
            assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 0, "{destino}");
        }
    }
}

/// O outro computador quebrou no meio: o gerente vê o que houve, arquiva, e isto pode ser desfeito aqui. O que cobraria ou
/// pagaria de novo continua recusado até lá, dizendo o que fazer. Se o outro volta, as duas vezes ficam (nada se desfaz
/// sozinho), e o gerente é avisado nos dois computadores.
#[test]
fn se_o_resto_nunca_chega_o_gerente_resolve_e_se_desfaz_aqui() {
    for qual in TODOS {
        let onde = format!("{qual:?}");
        let mut c = cena(qual, 3);
        let op = c.desfeita_em_a();
        let mut b = c.outro("Caixa B");
        sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
        passam_horas(&b, 20);
        c.ninguem_desfaz_de_novo(&mut b, c.chegando(), &onde);
        assert!(sync::pendencias_da_troca(&b.conn).unwrap().is_empty(), "{onde}: ainda está chegando");
        passam_horas(&b, 5);
        c.ninguem_desfaz_de_novo(&mut b, &c.com_o_gerente(), &onde);
        c.nada_mais_se_mexe(&mut b, "mexer", "O gerente vê o que fazer em Configurações", &onde);
        let pendencia = arquivar_a_unica(&b, &c.ana, c.nome());
        for trecho in
            ["Este caixa estava recebendo", "ligue-o: o resto chega sozinho", "arquive esta pendência primeiro"]
        {
            assert!(pendencia.detalhe.contains(trecho), "{onde}: {trecho}: {}", pendencia.detalhe);
        }
        c.nada_ou_tudo(&b, false, &onde);
        c.nada_mais_se_mexe(&mut b, "mexer", "aqui também", &onde);
        let arquivada = sync::pendencias_da_troca(&b.conn).unwrap();
        assert!(arquivada[0].detalhe.ends_with(sync::TEXTO_SE_O_RESTO_CHEGAR), "{onde}: {}", arquivada[0].detalhe);
        let bia = c.bia.clone();
        c.desfazer(&mut b, &bia, "aqui").unwrap_or_else(|e| panic!("{onde}: {e}"));
        c.nada_ou_tudo(&b, true, &onde);

        trocar(&mut [&mut c.a, &mut b]);
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &onde);
        for banco in [&c.a, &b] {
            assert_eq!(c.em(banco), c.desfeito(2), "{onde}: cada computador desfez uma vez");
        }
        conferir_o_aviso_em_dobro(&c, &b, &onde);
    }
}

/// O aviso aparece uma vez em cada computador, diz de que documento é e onde foi desfeito; e, com "Entendi" em um, não
/// volta em nenhum.
fn conferir_o_aviso_em_dobro(c: &Cena, b: &Banco, onde: &str) {
    let dele = |banco: &Banco| {
        let avisos = sync::conflitos(&banco.conn).unwrap();
        let todos = textos(&avisos);
        let dele: Vec<_> = avisos.into_iter().filter(|x| x.o_que == c.aviso_em_dobro()).collect();
        assert_eq!(dele.len(), 1, "{onde}: {todos:?}");
        dele.into_iter().next().unwrap()
    };
    let numero = match c.qual {
        Qual::Compra => "nota Nº 101, de Distribuidora Exemplo,".to_string(),
        _ => format!("Nº {}", contar(b, "SELECT numero FROM venda ORDER BY criado_em LIMIT 1")),
    };
    for banco in [&c.a, b] {
        let aviso = dele(banco);
        for trecho in [&numero, "2 vezes", "estoque", "Nada foi apagado sozinho"] {
            assert!(aviso.texto.contains(trecho), "{onde}: {trecho}: {}", aviso.texto);
        }
        assert!(aviso.resolvido.is_empty() && !aviso.pode_usar, "{onde}");
    }
    sync::resolver_conflito(&b.conn, dele(b).id, false, &c.ana).unwrap();
    let mut a = outro_caixa(&registro(b, 0), &c.ana, "Caixa novo");
    levar(b, &mut a);
    for banco in [b, &a] {
        sync::verificar_depois(&banco.conn).unwrap();
        assert!(!dele(banco).resolvido.is_empty(), "{onde}: não volta");
    }
}

/// Sem rede, dois computadores desfazem o mesmo: os dois ficam, iguais, e o gerente é avisado nos dois. Uma vez só não é
/// aviso.
#[test]
fn dois_computadores_sem_rede_que_desfazem_o_mesmo_avisam_o_gerente() {
    for qual in TODOS {
        let onde = format!("{qual:?}");
        let mut c = cena(qual, 3);
        c.desfeita_em_a();
        let mut b = c.outro("Caixa B");
        let bia = c.bia.clone();
        c.desfazer(&mut b, &bia, "em-b").unwrap();
        for banco in [&c.a, &b] {
            sync::verificar_depois(&banco.conn).unwrap();
            c.nada_ou_tudo(banco, true, &onde);
        }
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &onde);
        for banco in [&c.a, &b] {
            assert_eq!(c.em(banco), c.desfeito(2), "{onde}");
        }
        conferir_o_aviso_em_dobro(&c, &b, &onde);
    }
}

/// Chegou inteira, mas uma parte não se lê aqui: já aconteceu na loja, então aqui não se desfaz de novo nem se mexe no
/// dinheiro, nem quando o gerente arquiva. Consertada a parte, tudo entra.
#[test]
fn a_desfeita_que_chegou_e_nao_pode_entrar_so_se_mexe_pelos_outros_computadores() {
    for qual in TODOS {
        for arquivar in [false, true] {
            let onde = format!("{qual:?}, arquivada: {arquivar}");
            let mut c = cena(qual, 3);
            let mut op = c.desfeita_em_a();
            let estragada = op.iter_mut().find(|a| a.tabela == "estoque_movimento").unwrap();
            let (id, boa) = (estragada.id.clone(), estragada.dados.replace("[]".into()));
            let mut b = c.outro("Caixa B");
            sync::aplicar(&mut b.conn, &op).unwrap();
            sync::verificar_depois(&b.conn).unwrap();
            c.nada_ou_tudo(&b, false, &onde);
            let lista = sync::pendencias_da_troca(&b.conn).unwrap();
            let dela: Vec<_> = lista.iter().filter(|p| p.o_que == c.nome()).collect();
            assert_eq!(dela.len(), 1, "{onde}: {lista:?}");
            assert!(dela[0].detalhe.ends_with(sync::TEXTO_VALE_NOS_OUTROS), "{onde}: {}", dela[0].detalhe);
            if arquivar {
                sync::arquivar_pendencia(&b.conn, &dela[0].alteracao_id, "Não quero ver", &c.ana).unwrap();
                c.ninguem_desfaz_de_novo(&mut b, &c.nao_entrou(), &onde);
                c.nada_mais_se_mexe(&mut b, "mexer", "os outros computadores", &onde);
                continue;
            }
            c.ninguem_desfaz_de_novo(&mut b, &c.com_o_gerente(), &onde);
            c.nada_mais_se_mexe(&mut b, "mexer", "O gerente vê o que fazer em Configurações", &onde);
            b.conn
                .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", rusqlite::params![id, boa])
                .unwrap();
            while sync::reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
            c.nada_ou_tudo(&b, true, &onde);
        }
    }
}

/// Enquanto a devolução desfeita chega, a venda ainda aparece devolvida aqui: cancelar a venda ou devolver de novo diz o que
/// está acontecendo, em vez de mandar desfazer o que já foi desfeito. Chegando tudo, a mesma tela segue.
#[test]
fn a_venda_da_devolucao_que_esta_sendo_desfeita_diz_o_que_acontece() {
    let mut c = cena(Devolucao("vale"), 3);
    let op = c.desfeita_em_a();
    let mut b = c.outro("Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    let frase = "Uma devolução desta venda foi desfeita, e isso está chegando do outro computador. Tente de novo em \
                 instantes. Se demorar, veja se o outro computador está ligado.";
    let cancelar = json!({ "id": c.venda, "motivo": "Engano" });
    let antes = ultima(&b);
    assert_eq!(comandar(&mut b, &c.bia, "venda_cancelar", "cancelar", cancelar.clone()).unwrap_err(), frase);
    let d = pedido(&b, &c.venda, "vale", Some("2"));
    assert_eq!(comandar(&mut b, &c.bia, "devolucao_calcular", "", d.clone()).unwrap()["erro"], frase);
    assert_eq!(comandar(&mut b, &c.bia, "devolucao_gravar", "devolver-b", d.clone()).unwrap_err(), frase);
    assert_eq!(ultima(&b), antes, "nada foi gravado");
    sync::aplicar(&mut b.conn, &op[op.len() / 2..]).unwrap();
    comandar(&mut b, &c.bia, "devolucao_gravar", "devolver-b", d).unwrap();
    trocar(&mut [&mut c.a, &mut b]);
    iguais(&c.a, &b, "devolvida de novo, de verdade");
    assert_eq!(c.em(&c.a), c.feito(), "vale uma devolução só, a de agora");
}

/// O que está sendo desfeito não segura o resto da loja: vender, receber e pagar o que é de outros documentos.
#[test]
fn o_que_esta_sendo_desfeito_nao_segura_as_outras_vendas() {
    let mut c = cena(Venda("crediario"), 3);
    let outra = json!({ "trabalhoId": "", "itens": [{ "produtoId": c.pecas[0], "quantidade": "1" }], "tabela": 1,
                        "clienteId": c.cliente, "pagamentos": [{ "forma": "crediario", "valor": "30" }] });
    let outra = comandar(&mut c.a, &c.ana, "venda_concluir", "outra", outra).unwrap()["id"].clone();
    c.base = registro(&c.a, 0);
    let op = c.desfeita_em_a();
    let mut b = c.outro("Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    let conta: String = b
        .conn
        .query_row("SELECT id FROM conta_receber WHERE venda_id = ?1", [outra.as_str().unwrap()], |l| l.get(0))
        .unwrap();
    let d = json!({ "clienteId": c.cliente, "contas": [conta], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
    comandar(&mut b, &c.bia, "receber_baixar", "receber", d).unwrap();
    comandar(&mut b, &c.bia, "venda_cancelar", "cancelar", json!({ "id": outra, "motivo": "Engano" })).unwrap_err();
    let d = json!({ "trabalhoId": "", "itens": [{ "produtoId": c.pecas[1], "quantidade": "1" }], "tabela": 1,
                    "clienteId": c.cliente, "pagamentos": [{ "forma": "dinheiro", "valor": "30" }] });
    let nova = comandar(&mut b, &c.bia, "venda_concluir", "nova", d).unwrap()["id"].clone();
    comandar(&mut b, &c.bia, "venda_cancelar", "cancelar-nova", json!({ "id": nova, "motivo": "Engano" })).unwrap();
}

/// O cheque da venda que está sendo cancelada: depositado, repassado ou devolvido aqui, a loja ficaria com o dinheiro (ou o
/// cliente com a dívida) de uma venda que não vale mais. Se o resto não vem, ele sai da carteira cancelando a venda aqui.
#[test]
fn o_cheque_da_venda_que_esta_sendo_cancelada_nao_sai_da_carteira() {
    let mut c = cena(Venda("dinheiro"), 3);
    let d = json!({ "trabalhoId": "", "itens": [{ "produtoId": c.pecas[0], "quantidade": "1" }], "tabela": 1,
                    "clienteId": c.cliente, "pagamentos": [{ "forma": "cheque", "valor": "30" }],
                    "cheques": { "quantidade": 1, "banco": "Banco", "numero": "123", "emitente": "Cliente" } });
    c.documento = comandar(&mut c.a, &c.ana, "venda_concluir", "em-cheque", d).unwrap()["id"].as_str().unwrap().into();
    c.base = registro(&c.a, 0);
    let op = c.desfeita_em_a();
    let cheque: String = c.a.conn.query_row("SELECT id FROM cheque", [], |l| l.get(0)).unwrap();
    let em_carteira = "SELECT COUNT(*) FROM cheque WHERE situacao = 'carteira'";
    assert_eq!(contar(&c.a, em_carteira), 0);
    let recusados = |b: &mut Banco, fim: &str| {
        let antes = ultima(b);
        for (cmd, d) in [
            ("cheque_depositar", json!({ "id": cheque, "conta": "caixa-geral" })),
            ("cheque_repassar", json!({ "id": cheque, "motivo": "Fornecedor" })),
            ("cheque_devolver", json!({ "id": cheque, "motivo": "Sem fundos", "divida": true })),
        ] {
            let e = comandar(b, &c.bia, cmd, cmd, d).unwrap_err();
            assert!(e.starts_with("A venda deste cheque foi cancelada") && e.ends_with(fim), "{cmd}: {e}");
        }
        assert_eq!((contar(b, em_carteira), ultima(b)), (1, antes), "nada foi gravado");
    };
    for corte in 1..op.len() {
        let mut b = c.outro("Caixa B");
        sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
        recusados(&mut b, "Se demorar, veja se o outro computador está ligado.");
        sync::aplicar(&mut b.conn, &op[corte..]).unwrap();
        assert_eq!(contar(&b, em_carteira), 0, "corte {corte}: saiu da carteira, uma vez");
        trocar(&mut [&mut c.a, &mut b]);
        iguais(&c.a, &b, &format!("corte {corte}"));
    }
    let mut b = c.outro("Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &c.ana, "Cancelamento de venda");
    recusados(&mut b, "Cancele a venda aqui também, e o cheque sai da carteira.");
    let bia = c.bia.clone();
    c.desfazer(&mut b, &bia, "aqui").unwrap();
    assert_eq!(contar(&b, em_carteira), 0);
}

/// O orçamento cancelado não tem peças nem dinheiro a acertar: ele chega aos outros sem reserva nenhuma.
#[test]
fn o_orcamento_cancelado_viaja_como_sempre() {
    let mut l = loja(3, "dinheiro");
    let d = json!({ "trabalhoId": "", "itens": [{ "produtoId": l.pecas[0], "quantidade": "1" }], "tabela": 1,
                    "clienteId": l.cliente });
    let id = comandar(&mut l.a, &l.ana, "orcamento_salvar", "orcar", d).unwrap()["id"].clone();
    let mut b = outro_caixa(&registro(&l.a, 0), &l.ana, "Caixa B");
    comandar(&mut b, &l.bia, "venda_cancelar", "cancelar", json!({ "id": id, "motivo": "Desistiu" })).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    for banco in [&l.a, &b] {
        let cancelados = "SELECT COUNT(*) FROM venda WHERE tipo = 'orcamento' AND situacao = 'cancelado'";
        assert_eq!(contar(banco, cancelados), 1);
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'venda_cancelar'"), 0);
    }
}

/// A venda que está sendo cancelada, ou com a devolução sendo desfeita, em cada ponto da chegada: a comissão do período sairia
/// errada e ficaria numa conta a pagar. Ela espera, e diz por causa de qual venda.
#[test]
fn a_comissao_espera_o_que_esta_sendo_desfeito() {
    // R$ 180,00 de venda, 5%: com ela cancelada, nada; com a devolução desfeita, R$ 9,00.
    for (qual, comeco, comissao) in [
        (Venda("dinheiro"), "Esta venda já foi cancelada, e isso está chegando do outro computador.", 0),
        (Devolucao("vale"), "Uma devolução desta venda foi desfeita, e isso está chegando do outro computador.", 900),
    ] {
        let mut c = cena_com_taxa(qual, 3, Some("5"));
        feita_antes(&c.a, "venda", 1);
        feita_antes(&c.a, "devolucao", 1);
        c.base = registro(&c.a, 0);
        let op = c.desfeita_em_a();
        let (ontem, br): (String, String) =
            c.a.conn
                .query_row(
                    "SELECT date('now', 'localtime', '-1 day'), strftime('%d/%m/%Y', 'now', 'localtime', '-1 day')",
                    [],
                    |l| Ok((l.get(0)?, l.get(1)?)),
                )
                .unwrap();
        for ate in 1..=op.len() {
            let onde = format!("{qual:?}, {ate} de {}", op.len());
            let mut b = c.outro("Caixa B");
            sync::aplicar(&mut b.conn, &op[..ate]).unwrap();
            let r = comissoes::fechar(&b.conn, &b.dispositivo, &c.ana, &c.ana, &ontem, &ontem, "");
            let fechadas = contar(&b, "SELECT COALESCE(SUM(valor), 0) FROM comissao_fechamento");
            if ate < op.len() {
                let e = r.expect_err(&onde).to_string();
                let inicio = format!(
                    "Por causa da venda 1 · Caixa A, de {br}, a comissão sairia errada. Nada foi fechado. {comeco}"
                );
                assert!(e.starts_with(&inicio), "{onde}: {e}");
                assert_eq!(contar(&b, "SELECT COUNT(*) FROM comissao_fechamento"), 0, "{onde}");
            } else {
                assert_eq!((r.is_ok(), fechadas), (comissao > 0, comissao), "{onde}: {:?}", r.err());
            }
        }
    }
}

/// O cancelamento de uma venda antiga, cuja comissão já fechou, não segura a comissão de outro período.
#[test]
fn a_comissao_de_outro_periodo_nao_espera_o_cancelamento() {
    let mut c = cena_com_taxa(Venda("dinheiro"), 3, Some("5"));
    feita_antes(&c.a, "venda", 9);
    let dia = |b: &Banco, atras: i64| -> String {
        b.conn.query_row("SELECT date('now', 'localtime', ?1)", [format!("-{atras} day")], |l| l.get(0)).unwrap()
    };
    let (ha_9, ontem) = (dia(&c.a, 9), dia(&c.a, 1));
    comissoes::fechar(&c.a.conn, &c.a.dispositivo, &c.ana, &c.ana, &ha_9, &ha_9, "").unwrap();
    // A de ontem: 1 unidade a R$ 30,00, 5%.
    let d = json!({ "trabalhoId": "", "itens": [{ "produtoId": c.pecas[0], "quantidade": "1" }], "tabela": 1,
                    "clienteId": "", "pagamentos": [{ "forma": "dinheiro", "valor": "30" }] });
    let nova = comandar(&mut c.a, &c.ana, "venda_concluir", "nova", d).unwrap()["id"].as_str().unwrap().to_string();
    c.base = registro(&c.a, 0);
    let op = c.desfeita_em_a();
    let mut b = c.outro("Caixa B");
    sync::aplicar(&mut b.conn, &op[..op.len() / 2]).unwrap();
    b.conn
        .execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day') WHERE id = ?1", [&nova])
        .unwrap();
    comissoes::fechar(&b.conn, &b.dispositivo, &c.ana, &c.ana, &ontem, &ontem, "").unwrap();
    assert_eq!(contar(&b, "SELECT SUM(valor) FROM comissao_fechamento"), 900 + 150);
}
