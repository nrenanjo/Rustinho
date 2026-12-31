//! As contas de dinheiro que nenhum teste provava: repassar cheque, as prévias dos cheques e do A pagar, alterar, tirar
//! e abrir uma conta a pagar, tirar uma dívida do crediário, a conta da ordem de serviço, cancelar a ordem e conferir
//! o saldo de uma conta da loja.
//!
//! Tudo pela mesma porta das telas (`Servico::chamar`), numa loja de mentira em pasta temporária. Os valores esperados
//! foram calculados à mão e estão escritos por extenso: o teste não repete a fórmula do programa.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::{diferencas, foto_do_negocio, Loja};
use serde_json::{json, Value};

const SO_CARTEIRA: &str = "Só dá para repassar cheque em carteira.";

/// Uma loja com a gaveta aberta (R$ 50,00), o banco Sicoob (R$ 1.000,00) e o cliente Zé.
struct Caso {
    l: Loja,
    banco: String,
    ze: String,
}

fn caso(nome: &str) -> Caso {
    let mut l = Loja::nova(nome);
    l.abrir_caixa();
    let banco = l.ok(
        "conta_loja_salvar",
        json!({ "nome": "Sicoob", "tipo": "banco", "saldoInicial": "1.000,00", "ativo": true }),
    );
    let banco = banco.as_str().unwrap().to_string();
    let ze = l.pessoa("cliente", "Oficina do Zé");
    Caso { l, banco, ze }
}

fn texto<'a>(v: &'a Value, campo: &str) -> &'a str {
    v[campo].as_str().unwrap_or_else(|| panic!("falta o texto '{campo}' em {v}"))
}

/// O campo de cada linha da lista, em ordem.
fn coluna(lista: &Value, campo: &str) -> Vec<String> {
    lista.as_array().unwrap().iter().map(|x| texto(x, campo).to_string()).collect()
}

impl Caso {
    fn saldo(&mut self, conta: &str) -> String {
        let contas = self.l.ok("contas_loja", json!({ "quais": "todas" }));
        let c = contas.as_array().unwrap().iter().find(|c| c["id"] == conta).expect("a conta da loja");
        texto(c, "saldo").to_string()
    }

    /// O saldo do Caixa geral e o do banco.
    fn saldos(&mut self) -> (String, String) {
        let banco = self.banco.clone();
        (self.saldo("caixa-geral"), self.saldo(&banco))
    }

    /// O dinheiro que devia estar na gaveta.
    fn gaveta(&mut self) -> String {
        texto(&self.l.ok("caixa_estado", json!({}))["resumo"], "esperado").to_string()
    }

    /// Quem fez, em que registro e o que ficou escrito na auditoria, nas vezes em que a ação aconteceu.
    fn auditoria(&self, acao: &str) -> Vec<(String, String, Vec<String>)> {
        self.l
            .conexao()
            .prepare(
                "SELECT u.nome, a.entidade || ':' || a.entidade_id, a.detalhes
                   FROM auditoria a JOIN usuario u ON u.id = a.usuario_id WHERE a.acao = ?1 ORDER BY a.rowid",
            )
            .unwrap()
            .query_map([acao], |l| Ok((l.get(0)?, l.get(1)?, l.get::<_, String>(2)?)))
            .unwrap()
            .map(|x| x.unwrap())
            .map(|(quem, onde, detalhes)| (quem, onde, serde_json::from_str(&detalhes).unwrap()))
            .collect()
    }

    /// O que `f` faz não muda nada do negócio nem escreve na auditoria.
    fn nada_muda<T>(&mut self, o_que: &str, f: impl FnOnce(&mut Caso) -> T) -> T {
        let historico = "SELECT COUNT(*) FROM auditoria";
        let (antes, linhas) = (foto_do_negocio(&self.l.conexao()), self.l.numero(historico));
        let r = f(self);
        let mudou = diferencas(&antes, &foto_do_negocio(&self.l.conexao()));
        assert!(mudou.is_empty(), "{o_que}: {mudou:?}");
        assert_eq!(self.l.numero(historico), linhas, "{o_que}: nada novo na auditoria");
        r
    }

    /// Recusado: a mensagem e o campo que a tela destaca, sem mudar nada.
    fn recusa(&mut self, comando: &str, dados: Value) -> (String, String) {
        let r = self.nada_muda(comando, |c| c.l.chamar(comando, dados.clone()));
        assert_eq!(r["ok"], false, "{comando} {dados} devia ser recusado: {r}");
        (texto(&r, "erro").to_string(), r["campo"].as_str().unwrap_or_default().to_string())
    }

    /// Faz a ação e a repete com a mesma chave (o toque duplo, a resposta que se perdeu): a segunda vez não muda nada.
    fn uma_vez_so(&mut self, comando: &str, dados: Value) {
        let mut d = dados;
        d["chaveOperacao"] = json!(format!("uma-vez-{comando}-{}", rustinho_nucleo::tempo::novo_id()));
        self.l.ok(comando, d.clone());
        let r = self.nada_muda(&format!("{comando} de novo"), |c| c.l.chamar(comando, d));
        assert_eq!((&r["ok"], &r["repetida"]), (&json!(true), &json!(true)), "{comando}: {r}");
    }
}

fn detalhe(onde: String, texto: &str) -> (String, String, Vec<String>) {
    ("Ana".into(), onde, vec![texto.into()])
}

// ------------------------------------------------------------------------------------------------ cheques

/// R$ 100,00 em três cheques: 33,34 + 33,33 + 33,33 (o centavo que sobra vai no primeiro), a partir do dia 31.
fn tres_cheques() -> Value {
    json!({ "quantidade": 3, "banco": "Itaú", "numero": "000101", "primeiroBomPara": "31/01/2099" })
}

const DATAS: [&str; 3] = ["31/01/2099", "28/02/2099", "31/03/2099"];
const VALORES: [&str; 3] = ["33,34", "33,33", "33,33"];

fn venda_em_tres_cheques(c: &mut Caso) -> Value {
    let peca = c.l.peca("Bateria 60Ah", "50", "100", "5");
    let extra = json!({ "clienteId": c.ze, "cheques": tres_cheques() });
    c.l.vender_com(&[(&peca, "1")], &[("cheque", "100")], extra);
    c.l.ok("cheques_painel", json!({ "quais": "carteira" }))
}

#[test]
fn mor05_conferir_cheques_pelos_comandos_da_venda_e_do_receber() {
    let mut c = caso("mor05-cheques");
    let peca = c.l.peca("Peça de teste", "50", "100", "5");
    c.l.ok(
        "receber_lancar",
        json!({
            "clienteId": c.ze, "descricao": "Teste", "valor": "100", "parcelas": 1, "primeiroVencimento": DATAS[0],
        }),
    );
    c.nada_muda("a conferência dos cheques só consulta", |c| {
        for (quantidade, data, valor, campo) in [
            (3, DATAS[0], "100", ""),
            (3, "", "100", ""),
            (0, DATAS[0], "100", ""),
            (12, DATAS[0], "100", ""),
            (13, DATAS[0], "100", "chequeQuantidade"),
            (3, "31/02/2099", "100", "chequeBomPara"),
            (3, DATAS[0], "0", ""),
        ] {
            let cheques = json!({
                "quantidade": quantidade, "numero": "000101", "banco": "Teste", "primeiroBomPara": data,
            });
            let mut direta = cheques.clone();
            direta["valor"] = json!(valor);
            let previa = if campo.is_empty() {
                c.l.ok("cheques_previa", direta.clone())
            } else {
                assert_eq!(c.recusa("cheques_previa", direta.clone()).1, campo);
                json!([])
            };
            let receber = c.l.ok(
                "receber_calcular",
                json!({
                    "clienteId": c.ze, "forma": "cheque", "valor": valor, "cheques": cheques,
                }),
            );
            let venda = c.l.ok(
                "venda_calcular",
                json!({
                    "tabela": 1, "clienteId": c.ze, "itens": [{"produtoId": peca, "quantidade": "1"}],
                    "pagamentos": [{"forma": "cheque", "valor": valor}], "cheques": cheques,
                }),
            );
            // Uma virada de dia entre as consultas pode mudar o primeiro vencimento em branco.
            let depois = if data.is_empty() { c.l.ok("cheques_previa", direta) } else { previa.clone() };
            for tela in [receber, venda] {
                let r = &tela["cheques"];
                assert_eq!(r["campo"], campo, "{quantidade} cheques, {data}, {valor}");
                assert!(r["cheques"] == previa || r["cheques"] == depois, "{r} e {previa}");
            }
        }
    });
}

#[test]
fn mor05_venda_mostra_o_saldo_e_o_vencido_da_situacao_do_cliente() {
    let mut c = caso("mor05-credito");
    let peca = c.l.peca("Peça de teste", "50", "100", "5");
    c.l.conexao().execute("UPDATE pessoa SET limite_credito = 15000 WHERE id = ?1", [&c.ze]).unwrap();
    c.l.ok(
        "receber_lancar",
        json!({
            "clienteId": c.ze, "descricao": "Teste vencido", "valor": "100", "parcelas": 1,
            "primeiroVencimento": DATAS[0],
        }),
    );
    // Simular a passagem do vencimento, sem alterar o relógio nem aceitar nova dívida já vencida.
    c.l.conexao().execute("UPDATE conta_receber SET vencimento = '2020-01-01' WHERE cliente_id = ?1", [&c.ze]).unwrap();
    c.nada_muda("os avisos não gravam venda nem dívida", |c| {
        let s = c.l.ok("situacao_cliente", json!({"id": c.ze}));
        for todas in [false, true] {
            let ficha = c.l.ok("receber_cliente", json!({"id": c.ze, "todas": todas}));
            assert_eq!(ficha["situacao"], s, "o resumo de Receber deve refletir o mesmo cliente");
        }
        assert_eq!(s["disponivel"], "50,00");
        assert_eq!(s["emAberto"], "100,00");
        assert_eq!(s["vencido"], "100,00");
        assert_eq!(s["limite"], "150,00");
        assert_eq!(s["vencidoDesde"], "01/01/2020");
        for (valor, quantos) in [("50", 1), ("50,01", 2)] {
            let v = c.l.ok(
                "venda_calcular",
                json!({
                    "tabela": 1, "clienteId": c.ze, "itens": [{"produtoId": peca, "quantidade": "1"}],
                    "pagamentos": [{"forma": "crediario", "valor": valor}],
                    "primeiroVencimento": DATAS[0], "parcelas": 1,
                }),
            );
            let avisos = v["crediario"]["avisos"].as_array().unwrap();
            assert_eq!(avisos.len(), quantos);
            let atraso = avisos[0].as_str().unwrap();
            assert!(atraso.contains(texto(&s, "vencido")) && atraso.contains(texto(&s, "vencidoDesde")));
            if quantos == 2 {
                let limite = avisos[1].as_str().unwrap();
                assert!(limite.contains(texto(&s, "emAberto")) && limite.contains(texto(&s, "limite")));
                assert!(limite.contains("gerente"));
            }
        }
    });
}

#[test]
fn a_previa_dos_cheques_e_o_que_a_venda_grava() {
    let mut c = caso("cheques-previa");
    let mut pedido = tres_cheques();
    pedido["valor"] = json!("100,00");
    let previa = c.nada_muda("a prévia só mostra", |c| c.l.ok("cheques_previa", pedido.clone()));
    let numeros = ["000101", "000102", "000103"];
    assert_eq!(coluna(&previa, "numero"), numeros, "a numeração segue, com os zeros");
    assert_eq!(coluna(&previa, "bomPara"), DATAS, "um por mês; fevereiro não tem dia 31, e março volta a ele");
    assert_eq!(coluna(&previa, "valor"), VALORES);

    // A ação de verdade: os cheques da venda são os da prévia.
    let painel = venda_em_tres_cheques(&mut c);
    for (campo, esperado) in [("numero", numeros), ("bomPara", DATAS), ("valor", VALORES)] {
        assert_eq!(coluna(&painel["cheques"], campo), esperado, "{campo}");
    }
    assert_eq!((texto(&painel, "emCarteira"), &painel["quantosEmCarteira"]), ("100,00", &json!(3)));

    // Sem dizer o dia, o primeiro é para hoje (o dia pode virar no meio do teste).
    let mut sem_data = pedido.clone();
    sem_data["primeiroBomPara"] = json!("");
    let hoje = |c: &Caso| -> String {
        c.l.conexao().query_row("SELECT strftime('%d/%m/%Y', 'now', 'localtime')", [], |l| l.get(0)).unwrap()
    };
    let antes = hoje(&c);
    let de_hoje = coluna(&c.l.ok("cheques_previa", sem_data), "bomPara");
    assert!(de_hoje.len() == 3 && [antes, hoje(&c)].contains(&de_hoje[0]), "{de_hoje:?}");

    // Sem dizer quantos, é um só, com o valor inteiro. Doze ainda pode; treze não. Sem valor, não há cheque.
    pedido["quantidade"] = json!(0);
    assert_eq!(coluna(&c.l.ok("cheques_previa", pedido.clone()), "valor"), ["100,00"]);
    pedido["quantidade"] = json!(12);
    // 10.000 centavos em 12: 833 cada (9.996) e os 4 que sobram no primeiro.
    let doze = coluna(&c.l.ok("cheques_previa", pedido.clone()), "valor");
    assert_eq!((doze.len(), doze[0].as_str()), (12, "8,37"));
    assert!(doze[1..].iter().all(|v| v == "8,33"), "{doze:?}");
    pedido["quantidade"] = json!(13);
    assert_eq!(c.recusa("cheques_previa", pedido.clone()).1, "chequeQuantidade");
    pedido["quantidade"] = json!(3);
    pedido["valor"] = json!("0");
    assert_eq!(c.l.ok("cheques_previa", pedido.clone()), json!([]));
    pedido["valor"] = json!("100");
    pedido["primeiroBomPara"] = json!("31/02/2099");
    assert_eq!(c.recusa("cheques_previa", pedido).1, "chequeBomPara");
}

#[test]
fn din09_menor_quita_primeiro_o_que_vence_antes() {
    let mut c = caso("din09-ordem");
    let ch = venda_em_tres_cheques(&mut c)["cheques"][1]["id"].clone();
    let f = c.l.pessoa("fornecedor", "Fornecedor teste");
    let ids = c.l.ok(
        "pagar_lancar",
        json!({"fornecedorId":f,"descricao":"Pedido","valor":"60","parcelas":2,"primeiroVencimento":DATAS[0]}),
    );
    c.uma_vez_so(
        "cheque_repassar",
        json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":ids[1],"valor":"30"},{"contaId":ids[0],"valor":"30"}]}),
    );
    assert_eq!(parcela(&mut c, ids[0].as_str().unwrap())["saldo"], "0,00");
    assert_eq!(parcela(&mut c, ids[1].as_str().unwrap())["saldo"], "26,67");
}

#[test]
fn din09_credito_fica_guardado_ate_confirmar_e_volta_ao_estornar() {
    let mut c = caso("din09-credito");
    let ch = venda_em_tres_cheques(&mut c)["cheques"][1]["id"].clone();
    let f = c.l.pessoa("fornecedor", "Fornecedor teste");
    let ids = c.l.ok("pagar_lancar", json!({"fornecedorId":f,"descricao":"Pedido","valor":"20","parcelas":2}));
    let antes = (c.saldos(), c.gaveta());
    c.uma_vez_so("cheque_repassar", json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":ids[0],"valor":"10"}]}));
    let painel = c.l.ok("pagar_painel", json!({"quais":"abertas"}));
    assert_eq!(painel["creditos"][0]["valor"], "23,33");
    assert_eq!(painel["creditos"][0]["numero"], "000102");
    assert_eq!(falta_pagar(&mut c), "10,00");
    c.recusa("pagar_pagar", json!({"contaId":ids[1],"valor":"10","credito":"11","forma":"pix","origem":c.banco}));
    let ficha =
        c.l.ok("pagar_pagar", json!({"contaId":ids[1],"valor":"10","credito":"10","forma":"pix","origem":c.banco}));
    assert_eq!(ficha["creditoFornecedor"], "13,33");
    assert_eq!(falta_pagar(&mut c), "0,00");
    assert_eq!((c.saldos(), c.gaveta()), antes);
    c.recusa("cheque_desfazer", json!({"id":ch}));
    c.uma_vez_so("pagamento_estornar", json!({"id":ficha["pagamentos"][0]["id"],"motivo":"Teste"}));
    assert_eq!(falta_pagar(&mut c), "10,00");
    assert_eq!(c.l.ok("pagar_ficha", json!({"id":ids[1]}))["creditoFornecedor"], "23,33");
    assert_eq!((c.saldos(), c.gaveta()), antes);
}

#[test]
fn din09_credito_integral_dispensa_numero_e_nao_emite_cheque() {
    let mut c = caso("din09-integral");
    let ch = venda_em_tres_cheques(&mut c)["cheques"][1]["id"].clone();
    let f = c.l.pessoa("fornecedor", "Fornecedor teste");
    let ids = c.l.ok("pagar_lancar", json!({"fornecedorId":f,"descricao":"Pedido","valor":"20","parcelas":2}));
    let antes = (c.saldos(), c.gaveta());
    c.uma_vez_so("cheque_repassar", json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":ids[0],"valor":"10"}]}));
    c.recusa("pagar_pagar", json!({"contaId":ids[1],"credito":"9","forma":"cheque","origem":c.banco}));
    let ficha = c.l.ok("pagar_pagar", json!({"contaId":ids[1],"credito":"10","forma":"cheque"}));
    assert_eq!(ficha["pagamentos"][0]["forma"], "Crédito com fornecedor");
    assert_eq!(ficha["pagamentos"][0]["chequeNumero"], "");
    assert_eq!(ficha["creditoFornecedor"], "13,33");
    assert_eq!((c.saldos(), c.gaveta()), antes);
}

#[test]
fn din09_parte_credito_parte_banco_ou_gaveta_estorno_volta_a_cada_origem() {
    for gaveta in [false, true] {
        let mut c = caso(if gaveta { "din09-gaveta" } else { "din09-banco" });
        let ch = venda_em_tres_cheques(&mut c)["cheques"][1]["id"].clone();
        let f = c.l.pessoa("fornecedor", "Fornecedor teste");
        let ids = c.l.ok("pagar_lancar", json!({"fornecedorId":f,"descricao":"Pedido","valor":"40","parcelas":2}));
        let antes = (c.saldos(), c.gaveta());
        c.uma_vez_so("cheque_repassar", json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":ids[0],"valor":"20"}]}));
        let ficha = c.l.ok(
            "pagar_pagar",
            json!({"contaId":ids[1],"valor":"20","credito":"5","forma":if gaveta{"dinheiro"}else{"pix"},
            "origem":if gaveta{"gaveta"}else{c.banco.as_str()}}),
        );
        assert_eq!(ficha["creditoFornecedor"], "8,33");
        assert_eq!(falta_pagar(&mut c), "0,00");
        if gaveta {
            assert_eq!(c.gaveta(), "35,00");
        } else {
            assert_eq!(c.saldos().1, "985,00");
        }
        c.uma_vez_so("pagamento_estornar", json!({"id":ficha["pagamentos"][0]["id"],"motivo":"Teste"}));
        assert_eq!((c.saldos(), c.gaveta()), antes);
        assert_eq!(c.l.ok("pagar_ficha", json!({"id":ids[1]}))["creditoFornecedor"], "13,33");
    }
}

#[test]
fn din09_repasse_quita_duas_contas_guarda_sobra_e_desfaz_junto() {
    let mut c = caso("din09-duas");
    let painel = venda_em_tres_cheques(&mut c);
    let ch = painel["cheques"][1]["id"].clone();
    let fornecedor = c.l.pessoa("fornecedor", "Fornecedor teste");
    let mut contas = Vec::new();
    for valor in ["10", "15"] {
        let id = c.l.ok("pagar_lancar", json!({"fornecedorId":fornecedor,"descricao":"Pedido de teste","valor":valor}))
            [0]
        .clone();
        contas.push(json!({"contaId":id,"valor":valor}));
    }
    let antes = (c.saldos(), c.gaveta());
    c.uma_vez_so(
        "cheque_repassar",
        json!({"id":ch,"motivo":"Fornecedor teste","fornecedorId":fornecedor,"contas":contas}),
    );
    assert_eq!(falta_pagar(&mut c), "0,00");
    let ficha = c.l.ok("pagar_ficha", json!({"id":contas[0]["contaId"]}));
    assert_eq!(ficha["creditoFornecedor"], "8,33");
    assert_eq!(ficha["pagamentos"][0]["forma"], "Cheque de cliente");
    assert_eq!((c.saldos(), c.gaveta()), antes);
    c.recusa("pagamento_estornar", json!({"id":ficha["pagamentos"][0]["id"],"motivo":"Teste"}));
    c.uma_vez_so("cheque_desfazer", json!({"id":ch}));
    assert_eq!(falta_pagar(&mut c), "25,00");
    assert_eq!(c.l.ok("pagar_ficha", json!({"id":contas[0]["contaId"]}))["creditoFornecedor"], "0,00");
    assert_eq!((c.saldos(), c.gaveta()), antes);
}

#[test]
fn din09_recusa_outro_fornecedor_duplicada_ou_acima_do_saldo_sem_baixa_parcial() {
    let mut c = caso("din09-recusa");
    let painel = venda_em_tres_cheques(&mut c);
    let ch = painel["cheques"][1]["id"].clone();
    let f = c.l.pessoa("fornecedor", "Fornecedor teste");
    let outro = c.l.pessoa("fornecedor", "Outro fornecedor");
    let a = c.l.ok("pagar_lancar", json!({"fornecedorId":f,"descricao":"Pedido","valor":"10"}))[0].clone();
    let b = c.l.ok("pagar_lancar", json!({"fornecedorId":outro,"descricao":"Outro pedido","valor":"20"}))[0].clone();
    for contas in [
        json!([{"contaId":a,"valor":"10"},{"contaId":b,"valor":"20"}]),
        json!([{"contaId":a,"valor":"5"},{"contaId":a,"valor":"5"}]),
        json!([{"contaId":a,"valor":"11"}]),
    ] {
        c.recusa("cheque_repassar", json!({"id":ch,"motivo":"Fornecedor teste","fornecedorId":f,"contas":contas}));
        assert_eq!(falta_pagar(&mut c), "30,00");
        assert_eq!(c.l.ok("cheques_painel", json!({"quais":"carteira"}))["emCarteira"], "100,00");
    }
}

#[test]
fn o_cheque_repassado_sai_da_carteira_uma_vez_so() {
    let mut c = caso("cheques-repasse");
    let painel = venda_em_tres_cheques(&mut c);
    let segundo = texto(&painel["cheques"][1], "id").to_string();
    let antes = (c.saldos(), c.gaveta());
    assert_eq!(antes, (("0,00".into(), "1.000,00".into()), "50,00".into()), "cheque não é dinheiro na gaveta");

    // Sem dizer para quem, nada muda.
    let (erro, campo) = c.recusa("cheque_repassar", json!({ "id": segundo, "motivo": "  " }));
    assert_eq!((erro.as_str(), campo.as_str()), ("Diga para quem foi o cheque.", "motivo"));

    c.uma_vez_so("cheque_repassar", json!({ "id": segundo, "motivo": " Distribuidora X " }));
    // 100,00 − 33,33 = 66,67, nos outros dois.
    let agora = c.l.ok("cheques_painel", json!({ "quais": "carteira" }));
    assert_eq!((texto(&agora, "emCarteira"), &agora["quantosEmCarteira"]), ("66,67", &json!(2)));
    assert_eq!(coluna(&agora["cheques"], "numero"), ["000101", "000103"]);
    let todos = c.l.ok("cheques_painel", json!({ "quais": "todos" }));
    let r = todos["cheques"].as_array().unwrap().iter().find(|x| x["id"] == segundo.as_str()).unwrap();
    assert_eq!(
        (texto(r, "situacao"), texto(r, "observacoes"), texto(r, "valor"), texto(r, "conta")),
        ("repassado", "Repassado para Distribuidora X", "33,33", "")
    );
    // O cheque foi para o fornecedor: nenhum dinheiro da loja mudou de lugar, e o cliente não deve nada.
    assert_eq!((c.saldos(), c.gaveta()), antes);
    assert_eq!(c.l.numero("SELECT COUNT(*) FROM movimento_conta"), 0);
    let ze = c.ze.clone();
    assert_eq!(texto(&c.l.ok("situacao_cliente", json!({ "id": ze })), "emAberto"), "0,00");
    let registro = detalhe(format!("cheque:{segundo}"), "Cheque nº 000102 para Distribuidora X");
    assert_eq!(c.auditoria("cheque.repassar"), [registro]);

    // Repassado, não se repassa de novo (outra operação) nem se deposita.
    assert_eq!(c.recusa("cheque_repassar", json!({ "id": segundo, "motivo": "Outro" })).0, SO_CARTEIRA);
    let banco = c.banco.clone();
    c.recusa("cheque_depositar", json!({ "id": segundo, "conta": banco }));

    // Engano: volta para a carteira, com os R$ 100,00 de antes.
    c.uma_vez_so("cheque_desfazer", json!({ "id": segundo }));
    let volta = c.l.ok("cheques_painel", json!({ "quais": "carteira" }));
    assert_eq!((texto(&volta, "emCarteira"), &volta["quantosEmCarteira"]), ("100,00", &json!(3)));
    assert_eq!(texto(&volta["cheques"][1], "observacoes"), "");
    assert_eq!((c.saldos(), c.gaveta()), antes);

    // O cheque depositado também não se repassa: o valor já está no banco.
    let banco = c.banco.clone();
    c.l.ok("cheque_depositar", json!({ "id": segundo, "conta": banco }));
    assert_eq!(c.recusa("cheque_repassar", json!({ "id": segundo, "motivo": "X" })).0, SO_CARTEIRA);
    assert_eq!(c.saldos().1, "1.033,33");
}

/// Só o cheque que está na mão da loja se repassa: nem o que o banco devolveu, nem o da venda cancelada, nem outro estado.
#[test]
fn o_cheque_fora_da_carteira_nao_se_repassa() {
    let mut c = caso("cheques-fora");
    let painel = venda_em_tres_cheques(&mut c);
    let ids = coluna(&painel["cheques"], "id");
    let repassar = |id: &str| json!({ "id": id, "motivo": "Distribuidora X" });
    let estado = |c: &Caso, id: &str| -> String {
        c.l.conexao().query_row("SELECT situacao FROM cheque WHERE id = ?1", [id], |l| l.get(0)).unwrap()
    };

    // O banco devolveu: o cliente deve, e o cheque não paga mais ninguém.
    c.l.ok("cheque_devolver", json!({ "id": ids[0], "motivo": "sem fundos" }));
    assert_eq!(estado(&c, &ids[0]), "devolvido");
    assert_eq!(c.recusa("cheque_repassar", repassar(&ids[0])).0, SO_CARTEIRA);
    c.l.ok("cheque_desfazer", json!({ "id": ids[0] }));

    // A venda foi cancelada: os cheques dela voltaram para o cliente.
    let venda = c.l.conexao().query_row("SELECT id FROM venda", [], |l| l.get::<_, String>(0)).unwrap();
    c.l.ok("venda_cancelar", json!({ "id": venda, "motivo": "o cliente desistiu" }));
    for id in &ids {
        assert_eq!(estado(&c, id), "cancelado");
        assert_eq!(c.recusa("cheque_repassar", repassar(id)).0, SO_CARTEIRA);
    }

    // Todos os estados, e um que este programa não conhece (veio de um caixa mais novo): só a carteira passa.
    for situacao in ["depositado", "devolvido", "repassado", "cancelado", "um-estado-novo", ""] {
        c.l.executar(&format!("UPDATE cheque SET situacao = '{situacao}' WHERE id = '{}'", ids[1]));
        assert_eq!(c.recusa("cheque_repassar", repassar(&ids[1])).0, SO_CARTEIRA, "{situacao:?}");
    }
    c.l.executar(&format!("UPDATE cheque SET situacao = 'carteira' WHERE id = '{}'", ids[1]));
    c.uma_vez_so("cheque_repassar", repassar(&ids[1]));
}

// ------------------------------------------------------------------------------------------------ A pagar

fn conta_em_tres() -> Value {
    json!({ "descricao": "Aluguel", "categoriaId": "cat-aluguel", "documento": "REC-7", "valor": "100",
            "parcelas": 3, "primeiroVencimento": DATAS[0], "observacoes": "Sala da frente" })
}

/// Lança R$ 100,00 em três vezes; devolve os ids das parcelas.
fn lancar_em_tres(c: &mut Caso) -> Vec<String> {
    let ids = c.l.ok("pagar_lancar", conta_em_tres());
    ids.as_array().unwrap().iter().map(|i| i.as_str().unwrap().to_string()).collect()
}

fn parcela(c: &mut Caso, id: &str) -> Value {
    c.l.ok("pagar_ficha", json!({ "id": id }))["parcela"].clone()
}

/// O que falta pagar, somando tudo o que está em aberto.
fn falta_pagar(c: &mut Caso) -> String {
    texto(&c.l.ok("pagar_painel", json!({ "quais": "abertas" })), "total").to_string()
}

/// Paga `valor` da parcela no Pix, pelo banco.
fn pagar(c: &mut Caso, id: &str, valor: &str) -> Value {
    let banco = c.banco.clone();
    c.l.ok("pagar_pagar", json!({ "contaId": id, "valor": valor, "forma": "pix", "origem": banco }))
}

#[test]
fn a_previa_da_conta_a_pagar_e_o_que_fica_lancado() {
    let mut c = caso("pagar-previa");
    let previa = c.nada_muda("a prévia só mostra", |c| c.l.ok("pagar_previa", conta_em_tres()));
    assert_eq!(previa.as_array().unwrap().iter().map(|p| p["numero"].as_i64().unwrap()).collect::<Vec<_>>(), [1, 2, 3]);
    assert_eq!(coluna(&previa, "vencimento"), DATAS);
    assert_eq!(coluna(&previa, "valor"), VALORES);

    let ids = lancar_em_tres(&mut c);
    let gravadas = json!(ids.iter().map(|i| parcela(&mut c, i)).collect::<Vec<_>>());
    assert_eq!(coluna(&gravadas, "parcela"), ["1/3", "2/3", "3/3"]);
    assert_eq!(coluna(&gravadas, "vencimento"), DATAS);
    assert_eq!(coluna(&gravadas, "valor"), VALORES);
    assert_eq!(falta_pagar(&mut c), "100,00", "as três somam o que foi lançado");

    let mut e = conta_em_tres();
    e["parcelas"] = json!(25);
    assert_eq!(c.recusa("pagar_previa", e.clone()).1, "parcelas");
    e["parcelas"] = json!(24);
    // 10.000 centavos em 24: 416 cada (9.984) e os 16 que sobram na primeira.
    let muitas = coluna(&c.l.ok("pagar_previa", e.clone()), "valor");
    assert_eq!((muitas.len(), muitas[0].as_str(), muitas[23].as_str()), (24, "4,32", "4,16"));
    e["valor"] = json!("");
    assert_eq!(c.l.ok("pagar_previa", e), json!([]));

    // Sem dizer em quantas vezes, é uma conta só, com o valor inteiro: na prévia e no que fica lançado.
    let mut e = conta_em_tres();
    for parcelas in [json!(0), json!(-1), Value::Null] {
        if parcelas.is_null() {
            e.as_object_mut().unwrap().remove("parcelas");
        } else {
            e["parcelas"] = parcelas.clone();
        }
        let previa = c.l.ok("pagar_previa", e.clone());
        assert_eq!(
            (coluna(&previa, "valor"), coluna(&previa, "vencimento")),
            (vec!["100,00".to_string()], vec![DATAS[0].to_string()]),
            "{parcelas}"
        );
    }
    let ids = c.l.ok("pagar_lancar", e);
    assert_eq!(ids.as_array().unwrap().len(), 1);
    assert_eq!(texto(&parcela(&mut c, ids[0].as_str().unwrap()), "valor"), "100,00");
}

#[test]
fn a_ficha_da_conta_mostra_o_que_saiu_e_o_que_falta() {
    let mut c = caso("pagar-ficha");
    let ids = lancar_em_tres(&mut c);
    let banco = c.banco.clone();
    c.l.ok(
        "pagar_pagar",
        json!({ "contaId": ids[0], "valor": "10", "juros": "0,50", "desconto": "0,25", "forma": "pix", "origem": banco }),
    );
    let f = c.nada_muda("abrir a ficha só mostra", |c| c.l.ok("pagar_ficha", json!({ "id": ids[0] })));
    let p = &f["parcela"];
    // Os juros e o desconto não abatem a parcela: 33,34 − 10,00 = 23,34.
    assert_eq!((texto(p, "valor"), texto(p, "pago"), texto(p, "saldo")), ("33,34", "10,00", "23,34"));
    assert_eq!((texto(p, "descricao"), texto(p, "categoria"), texto(p, "documento")), ("Aluguel", "Aluguel", "REC-7"));
    assert_eq!((texto(p, "observacoes"), texto(p, "situacao")), ("Sala da frente", "aberta"));
    assert_eq!(f["pagamentos"].as_array().unwrap().len(), 1);
    let g = &f["pagamentos"][0];
    // Da conta da loja saem 10,00 + 0,50 − 0,25 = 10,25.
    assert_eq!(
        (texto(g, "valor"), texto(g, "juros"), texto(g, "desconto"), texto(g, "total")),
        ("10,00", "0,50", "0,25", "10,25")
    );
    assert_eq!((texto(g, "forma"), texto(g, "origem"), texto(g, "usuario")), ("Pix", "Sicoob", "Ana"));
    assert_eq!(g["estornado"], false);
    assert_eq!(c.saldos().1, "989,75");
    assert_eq!(falta_pagar(&mut c), "90,00");

    // Estornado, o pagamento continua na ficha, marcado, e a parcela volta a dever tudo.
    let pagamento = texto(g, "id").to_string();
    c.uma_vez_so("pagamento_estornar", json!({ "id": pagamento, "motivo": "conta errada" }));
    let f = c.l.ok("pagar_ficha", json!({ "id": ids[0] }));
    assert_eq!((texto(&f["parcela"], "pago"), texto(&f["parcela"], "saldo")), ("0,00", "33,34"));
    let g = &f["pagamentos"][0];
    assert_eq!(
        (&g["estornado"], texto(g, "motivoEstorno"), texto(g, "total")),
        (&json!(true), "conta errada", "10,25")
    );
    assert_eq!(c.saldos().1, "1.000,00");
    c.recusa("pagar_ficha", json!({ "id": "nao-existe" }));
}

#[test]
fn alterar_a_conta_nao_mexe_no_que_ja_foi_pago() {
    let mut c = caso("pagar-alterar");
    let ids = lancar_em_tres(&mut c);
    pagar(&mut c, &ids[0], "10");
    let outras = (parcela(&mut c, &ids[1]), parcela(&mut c, &ids[2]));
    let com = |valor: &str| {
        json!({ "id": ids[0], "descricao": "Aluguel", "categoriaId": "cat-aluguel", "documento": "REC-7", "valor": valor,
                "vencimento": DATAS[0], "observacoes": "Sala da frente" })
    };

    // Menos do que já saiu, não; exatamente o que saiu quita a parcela.
    let (erro, campo) = c.recusa("pagar_alterar", com("9,99"));
    assert_eq!((erro.as_str(), campo.as_str()), ("Já foram pagos R$ 10,00. O valor não pode ser menor.", "valor"));
    for ruim in ["", "0", "-5", "abc"] {
        assert_eq!(c.recusa("pagar_alterar", com(ruim)).1, "valor", "{ruim:?}");
    }
    c.l.ok("pagar_alterar", com("10,00"));
    let p = parcela(&mut c, &ids[0]);
    assert_eq!((texto(&p, "pago"), texto(&p, "saldo"), texto(&p, "situacao")), ("10,00", "0,00", "paga"));
    let o_resto = |p: &Value| ["documento", "observacoes", "categoriaId"].map(|campo| texto(p, campo).to_string());
    let como_estava = ["REC-7", "Sala da frente", "cat-aluguel"];
    assert_eq!(o_resto(&p), como_estava, "mudar o valor não apaga o que a pessoa escreveu");
    // Só faltam as outras duas: 33,33 + 33,33.
    assert_eq!(falta_pagar(&mut c), "66,66");

    // Outro valor, outro dia e outro nome: o pago continua, e falta 50,05 − 10,00 = 40,05.
    let mut e = com("50,05");
    e["descricao"] = json!("Aluguel de janeiro");
    e["vencimento"] = json!("15/02/2099");
    e["competencia"] = json!("01/2099");
    let f = c.l.ok("pagar_alterar", e.clone());
    let p = &f["parcela"];
    assert_eq!((texto(p, "valor"), texto(p, "pago"), texto(p, "saldo")), ("50,05", "10,00", "40,05"));
    assert_eq!((texto(p, "vencimento"), texto(p, "competencia")), ("15/02/2099", "01/2099"));
    assert_eq!((texto(p, "descricao"), texto(p, "parcela")), ("Aluguel de janeiro", "1/3"));
    assert_eq!(o_resto(p), como_estava);
    assert_eq!(falta_pagar(&mut c), "106,71", "40,05 + 33,33 + 33,33");
    assert_eq!(c.saldos().1, "990,00", "mudar a conta não paga nem devolve nada");
    assert_eq!((parcela(&mut c, &ids[1]), parcela(&mut c, &ids[2])), outras, "as outras parcelas ficam como estavam");
    let onde = format!("conta_pagar:{}", ids[0]);
    let registros = c.auditoria("pagar.alterar");
    assert_eq!(registros.len(), 2);
    assert_eq!(registros[0], detalhe(onde.clone(), "Valor: 33,34 → 10,00"));
    assert_eq!((registros[1].0.as_str(), &registros[1].1), ("Ana", &onde));
    assert_eq!(
        registros[1].2,
        [
            "Descrição: Aluguel → Aluguel de janeiro",
            "Valor: 10,00 → 50,05",
            "Vencimento: 31/01/2099 → 15/02/2099",
            "Competência: pelo vencimento → 01/2099"
        ]
    );

    // Salvar de novo a mesma coisa não muda nada nem escreve outra vez.
    c.nada_muda("alterar igual", |c| c.l.ok("pagar_alterar", e.clone()));
    // Sem falar do mês, ele fica; em branco, sai.
    e.as_object_mut().unwrap().remove("competencia");
    assert_eq!(texto(&c.l.ok("pagar_alterar", e.clone())["parcela"], "competencia"), "01/2099");
    e["competencia"] = json!("");
    assert_eq!(texto(&c.l.ok("pagar_alterar", e.clone())["parcela"], "competencia"), "");
    // Uma recusa depois do mês já lido não deixa a mudança pela metade.
    e["competencia"] = json!("13/2099");
    assert_eq!(c.recusa("pagar_alterar", e.clone()).1, "competencia");
    e["competencia"] = json!("");
    e["vencimento"] = json!("");
    assert_eq!(c.recusa("pagar_alterar", e).1, "vencimento");

    // A conta tirada não se altera.
    c.l.ok("pagar_cancelar", json!({ "id": ids[2], "motivo": "lançada a mais" }));
    let mut tirada = com("33,33");
    tirada["id"] = json!(ids[2]);
    assert_eq!(c.recusa("pagar_alterar", tirada).0, "Esta conta foi tirada.");
}

/// A categoria decide em que linha do resultado do mês (DRE) o gasto entra: a troca fica na auditoria, como o valor.
#[test]
fn trocar_a_categoria_da_conta_fica_na_auditoria() {
    let mut c = caso("pagar-categoria");
    let ids = lancar_em_tres(&mut c);
    let com = |categoria: &str| {
        json!({ "id": ids[0], "descricao": "Aluguel", "categoriaId": categoria, "documento": "REC-7", "valor": "33,34",
                "vencimento": DATAS[0], "observacoes": "Sala da frente" })
    };
    let onde = format!("conta_pagar:{}", ids[0]);
    let mut esperado = Vec::new();
    for (categoria, registro) in [
        ("cat-tarifas", "Categoria: Aluguel → Tarifas do banco"),
        ("", "Categoria: Tarifas do banco → sem categoria"),
        ("cat-aluguel", "Categoria: sem categoria → Aluguel"),
    ] {
        let f = c.l.ok("pagar_alterar", com(categoria));
        assert_eq!(texto(&f["parcela"], "categoriaId"), categoria);
        esperado.push(detalhe(onde.clone(), registro));
        assert_eq!(c.auditoria("pagar.alterar"), esperado, "a troca da categoria não pode passar sem registro");
    }
    assert_eq!(c.recusa("pagar_alterar", com("nao-existe")).1, "categoriaId");
}

/// O documento e as observações são o que a pessoa escreveu: trocar só um deles também fica na auditoria.
#[test]
fn trocar_o_documento_ou_as_observacoes_da_conta_fica_na_auditoria() {
    let mut c = caso("pagar-documento");
    let ids = lancar_em_tres(&mut c);
    let com = |documento: &str, observacoes: &str| {
        json!({ "id": ids[0], "descricao": "Aluguel", "categoriaId": "cat-aluguel", "documento": documento, "valor": "33,34",
                "vencimento": DATAS[0], "observacoes": observacoes })
    };
    let onde = format!("conta_pagar:{}", ids[0]);
    let mut esperado = Vec::new();
    for (documento, observacoes, registro) in [
        ("REC-8", "Sala da frente", vec!["Documento: REC-7 → REC-8"]),
        ("REC-8", "Sala dos fundos", vec!["Observações: Sala da frente → Sala dos fundos"]),
        ("", "", vec!["Documento: REC-8 → em branco", "Observações: Sala dos fundos → em branco"]),
        ("REC-7", "", vec!["Documento: em branco → REC-7"]),
    ] {
        let f = c.l.ok("pagar_alterar", com(documento, observacoes));
        assert_eq!((texto(&f["parcela"], "documento"), texto(&f["parcela"], "observacoes")), (documento, observacoes));
        esperado.push(("Ana".to_string(), onde.clone(), registro.iter().map(|x| x.to_string()).collect::<Vec<_>>()));
        assert_eq!(c.auditoria("pagar.alterar"), esperado);
    }
    // Só espaço a mais não é mudança.
    c.nada_muda("o mesmo documento", |c| c.l.ok("pagar_alterar", com(" REC-7 ", "  ")));
}

#[test]
fn tirar_a_conta_a_pagar_so_sem_pagamento_e_uma_vez() {
    let mut c = caso("pagar-cancelar");
    let ids = lancar_em_tres(&mut c);
    pagar(&mut c, &ids[0], "10");
    assert_eq!((falta_pagar(&mut c).as_str(), c.saldos().1.as_str()), ("90,00", "990,00"));

    // Com pagamento, não sai; sem motivo, também não.
    let com_pagamento = json!({ "id": ids[0], "motivo": "engano" });
    let (erro, _) = c.recusa("pagar_cancelar", com_pagamento.clone());
    assert_eq!(erro, "Esta conta já tem pagamento. Estorne o pagamento antes.");
    assert_eq!(c.recusa("pagar_cancelar", json!({ "id": ids[1], "motivo": " " })).1, "motivo");

    // Sem pagamento, sai só ela: 90,00 − 33,33 = 56,67.
    c.uma_vez_so("pagar_cancelar", json!({ "id": ids[1], "motivo": "lançada a mais" }));
    assert_eq!(falta_pagar(&mut c), "56,67");
    let f = c.l.ok("pagar_ficha", json!({ "id": ids[1] }));
    assert_eq!((texto(&f["parcela"], "situacao"), texto(&f, "motivoCancelamento")), ("cancelada", "lançada a mais"));
    assert_eq!(texto(&f["parcela"], "valor"), "33,33", "o valor continua na ficha");
    assert_eq!(c.saldos().1, "990,00", "tirar a conta não mexe no dinheiro");
    let registro = detalhe(format!("conta_pagar:{}", ids[1]), "Aluguel · lançada a mais");
    assert_eq!(c.auditoria("pagar.cancelar"), [registro]);
    // Outra operação sobre a conta tirada: nem de novo, nem pagar.
    let (erro, _) = c.recusa("pagar_cancelar", json!({ "id": ids[1], "motivo": "de novo" }));
    assert_eq!(erro, "Esta conta já foi tirada.");
    let banco = c.banco.clone();
    c.recusa("pagar_pagar", json!({ "contaId": ids[1], "forma": "pix", "origem": banco }));

    // Estornado o pagamento, a primeira também pode sair, e o dinheiro já voltou para o banco.
    let f = c.l.ok("pagar_ficha", json!({ "id": ids[0] }));
    let pagamento = texto(&f["pagamentos"][0], "id").to_string();
    c.l.ok("pagamento_estornar", json!({ "id": pagamento, "motivo": "engano" }));
    c.uma_vez_so("pagar_cancelar", com_pagamento);
    assert_eq!((falta_pagar(&mut c).as_str(), c.saldos().1.as_str()), ("33,33", "1.000,00"));
}

// ------------------------------------------------------------------------------------------------ crediário

#[test]
fn tirar_a_divida_do_crediario_so_sem_recebimento_e_uma_vez() {
    let mut c = caso("crediario-cancelar");
    let ze = c.ze.clone();
    let divida = json!({ "clienteId": ze, "descricao": "Caderno de janeiro", "valor": "100", "parcelas": 3,
                         "primeiroVencimento": DATAS[0] });
    let previa = c.nada_muda("a prévia só mostra", |c| c.l.ok("receber_previa", divida.clone()));
    assert_eq!(
        (coluna(&previa, "vencimento"), coluna(&previa, "valor")),
        (DATAS.map(String::from).to_vec(), VALORES.map(String::from).to_vec())
    );
    c.uma_vez_so("receber_lancar", divida);
    let parcelas = |c: &mut Caso| c.l.ok("receber_cliente", json!({ "id": ze, "todas": true }))["parcelas"].clone();
    let deve = |c: &mut Caso| texto(&c.l.ok("situacao_cliente", json!({ "id": ze })), "emAberto").to_string();
    let lista = parcelas(&mut c);
    assert_eq!(coluna(&lista, "valor"), VALORES, "o que ficou é o que a prévia mostrou");
    assert_eq!(coluna(&lista, "vencimento"), DATAS);
    let ids = coluna(&lista, "id");
    assert_eq!(deve(&mut c), "100,00");

    // R$ 10,00 da primeira, em dinheiro: 50,00 + 10,00 na gaveta.
    let recebimento = json!({ "clienteId": ze, "contas": [ids[0]], "valor": "10", "forma": "dinheiro" });
    let recibo = c.l.ok("receber_baixar", recebimento);
    assert_eq!((deve(&mut c), c.gaveta()), ("90,00".into(), "60,00".into()));

    // Com parte recebida, não sai; sem motivo, também não.
    let da_primeira = json!({ "id": ids[0], "motivo": "engano" });
    let (erro, _) = c.recusa("conta_cancelar", da_primeira.clone());
    assert_eq!(erro, "Esta parcela já tem pagamento. Estorne o recebimento antes.");
    assert_eq!(c.recusa("conta_cancelar", json!({ "id": ids[2], "motivo": "" })).1, "motivo");

    // A terceira sai sozinha: 90,00 − 33,33 = 56,67. A gaveta e as outras ficam.
    c.uma_vez_so("conta_cancelar", json!({ "id": ids[2], "motivo": "lançada a mais" }));
    assert_eq!((deve(&mut c), c.gaveta()), ("56,67".into(), "60,00".into()));
    assert_eq!(coluna(&parcelas(&mut c), "situacao"), ["aberta", "aberta", "cancelada"]);
    let registro = detalhe(format!("pessoa:{ze}"), "Caderno de janeiro · lançada a mais");
    assert_eq!(c.auditoria("receber.cancelar"), std::slice::from_ref(&registro));
    let (erro, _) = c.recusa("conta_cancelar", json!({ "id": ids[2], "motivo": "de novo" }));
    assert_eq!(erro, "Esta parcela já foi cancelada.");

    // Estornado o recebimento, o dinheiro sai da gaveta e a primeira também pode ser tirada: sobra a segunda.
    c.l.ok("recebimento_estornar", json!({ "id": recibo["id"], "motivo": "engano" }));
    assert_eq!((deve(&mut c), c.gaveta()), ("66,67".into(), "50,00".into()));
    c.uma_vez_so("conta_cancelar", da_primeira);
    assert_eq!((deve(&mut c), c.gaveta()), ("33,33".into(), "50,00".into()));
    assert_eq!(c.auditoria("receber.cancelar").len(), 2);

    // A parcela de uma venda só sai com a venda: tirá-la à mão faria a loja perder o dinheiro da peça.
    let peca = c.l.peca("Bateria 60Ah", "50", "80,05", "5");
    let cliente = json!({ "clienteId": ze });
    let venda = c.l.vender_com(&[(&peca, "1")], &[("crediario", "80,05")], cliente);
    assert_eq!(deve(&mut c), "113,38");
    let da_venda = parcelas(&mut c);
    let da_venda =
        da_venda.as_array().unwrap().iter().find(|p| p["vendaId"] == venda["id"]).expect("a parcela da venda");
    let (erro, _) = c.recusa("conta_cancelar", json!({ "id": da_venda["id"], "motivo": "engano" }));
    assert_eq!(erro, "Parcela de venda: para tirar, cancele a venda.");
    assert_eq!(deve(&mut c), "113,38");
}

// ------------------------------------------------------------------------------------------------ oficina

/// A ordem dos testes, com a conta feita à mão:
/// - 3 filtros a 33,33 = 99,99; 10% = 9,999, que vira 10,00 → 89,99;
/// - 1,5 m de mangueira a 7,77 = 11,655, que vira 11,66;
/// - 0,333 h de mão de obra a 99,99 = 33,29667, que vira 33,30;
/// - o alinhamento (sem quantidade, é 1) a 80,05 com 0,05 de desconto → 80,00.
///
/// Peças 101,65; serviços 113,30; juntos 214,95; 5% = 10,7475, que vira 10,75; total 204,20.
fn ordem(filtro: &str, mangueira: &str) -> Value {
    json!({ "clienteNome": "Maria", "placa": "ABC1D23", "veiculo": "Gol 1.0", "desconto": "5%", "itens": [
        { "tipo": "peca", "produtoId": filtro, "quantidade": "3", "preco": "33,33", "desconto": "10%" },
        { "tipo": "peca", "produtoId": mangueira, "quantidade": "1,5", "preco": "" },
        { "tipo": "servico", "descricao": "Mão de obra", "quantidade": "0,333", "preco": "99,99" },
        { "tipo": "servico", "descricao": "Alinhamento", "quantidade": "", "preco": "80,05", "desconto": "0,05" } ] })
}

fn confere_a_conta(onde: &str, calculo: &Value) {
    assert_eq!(texto(calculo, "erro"), "", "{onde}");
    assert_eq!(coluna(&calculo["itens"], "total"), ["89,99", "11,66", "33,30", "80,00"], "{onde}");
    assert_eq!(coluna(&calculo["itens"], "desconto"), ["10,00", "", "", "0,05"], "{onde}");
    assert_eq!((texto(calculo, "pecas"), texto(calculo, "servicos")), ("101,65", "113,30"), "{onde}");
    assert_eq!((texto(calculo, "desconto"), texto(calculo, "total")), ("10,75", "204,20"), "{onde}");
}

fn oficina(nome: &str) -> (Caso, String, String) {
    let mut c = caso(nome);
    let filtro = c.l.peca("Filtro de óleo", "10", "40", "5");
    let mangueira = c.l.peca("Mangueira por metro", "3", "7,77", "10");
    let mut f = c.l.ok("produto_abrir", json!({ "id": mangueira }));
    f["unidade"] = json!("MT");
    c.l.ok("produto_salvar", f);
    (c, filtro, mangueira)
}

#[test]
fn a_conta_da_ordem_e_a_mesma_ao_calcular_salvar_e_entregar() {
    let (mut c, filtro, mangueira) = oficina("os-conta");
    let e = ordem(&filtro, &mangueira);
    let previa = c.nada_muda("calcular só mostra", |c| c.l.ok("os_calcular", e.clone()));
    confere_a_conta("a prévia", &previa);
    assert_eq!(texto(&previa["itens"][1], "preco"), "7,77", "sem preço digitado, vale o da tabela");
    assert_eq!(texto(&previa["itens"][3], "quantidade"), "1");

    // Salva e aberta de novo, a conta é a mesma. As peças ainda não saíram do estoque.
    let salva = c.l.ok("os_salvar", e);
    confere_a_conta("ao salvar", &salva["calculo"]);
    let id = texto(&salva, "id").to_string();
    confere_a_conta("aberta de novo", &c.l.ok("os_abrir", json!({ "id": id }))["calculo"]);
    assert_eq!((c.l.estoque(&filtro), c.l.estoque(&mangueira)), ("5".into(), "10".into()));
    assert_eq!(c.gaveta(), "50,00");

    // Entregue: a venda cobra os mesmos R$ 204,20, e as peças saem uma vez.
    for situacao in ["aprovada", "pronta"] {
        c.l.ok("os_situacao", json!({ "id": id, "situacao": situacao }));
    }
    let v = c.l.ok("os_para_venda", json!({ "id": id }));
    let mut entrega = json!({ "itens": v["itens"], "desconto": v["desconto"], "clienteNome": v["clienteNome"],
                              "osId": v["osId"], "tabela": 1 });
    let calculada = c.l.ok("venda_calcular", entrega.clone());
    assert_eq!(texto(&calculada, "total"), "204,20", "a venda cobra o que a ordem mostrou");
    entrega["pagamentos"] = json!([{ "forma": "dinheiro", "valor": "204,20" }]);
    let venda = c.l.ok("venda_concluir", entrega);
    assert_eq!(texto(&venda, "total"), "204,20");
    assert_eq!((c.l.estoque(&filtro), c.l.estoque(&mangueira)), ("2".into(), "8,5".into()));
    assert_eq!(c.gaveta(), "254,20");
    let f = c.l.ok("os_abrir", json!({ "id": id }));
    assert_eq!((texto(&f, "situacao"), &f["vendaId"]), ("entregue", &venda["id"]));
    confere_a_conta("entregue", &f["calculo"]);
}

#[test]
fn a_conta_da_ordem_recusa_o_que_nao_fecha() {
    let (mut c, filtro, mangueira) = oficina("os-recusas");
    let mut calcular = |itens: Value, desconto: &str| {
        let r = c.l.ok("os_calcular", json!({ "itens": itens, "desconto": desconto }));
        (r["campo"].as_str().unwrap().to_string(), r["erro"].as_str().unwrap().to_string(), r["total"].clone(), r)
    };
    let peca = |quantidade: &str, preco: &str, desconto: &str| json!([{ "tipo": "peca", "produtoId": filtro, "quantidade": quantidade, "preco": preco, "desconto": desconto }]);

    // Cada recusa diz o item e o motivo.
    let grande = "Filtro de óleo: O desconto é maior que o valor do item.";
    for (itens, desconto, campo, erro) in [
        (peca("1", "10", "10,01"), "", "itens.0", grande),
        (peca("1", "10", "101%"), "", "itens.0", "Filtro de óleo: Use um desconto entre 0 e 100%."),
        (peca("1", "10", "-1"), "", "itens.0", "Filtro de óleo: O desconto não pode ser negativo."),
        (peca("0", "10", ""), "", "itens.0", "Filtro de óleo: Quantidade precisa ser maior que zero."),
        (peca("", "10", ""), "", "itens.0", "Filtro de óleo: Quantidade precisa ser maior que zero."),
        (peca("1", "-10", ""), "", "itens.0", "Filtro de óleo: O preço não pode ser negativo."),
        (peca("1", "10", ""), "10,01", "desconto", "O desconto é maior que o total."),
        (json!([{ "tipo": "servico", "preco": "10" }]), "", "itens.0", "Serviço: Diga qual é o serviço."),
    ] {
        let r = calcular(itens, desconto);
        assert_eq!((r.0.as_str(), r.1.as_str()), (campo, erro));
    }
    // No limite, passa: desconto do valor inteiro, no item e no total.
    for (itens, desconto) in [(peca("1", "10", "10"), ""), (peca("1", "10", ""), "10"), (peca("1", "10", "100%"), "")] {
        let r = calcular(itens, desconto);
        assert_eq!((r.0.as_str(), r.1.as_str(), &r.2), ("", "", &json!("0,00")));
    }
    // Só há 5 filtros: 3 e mais 3 da mesma peça já não cabem; a mangueira no meio não entra na conta.
    let item = |peca: &str| json!({ "tipo": "peca", "produtoId": peca, "quantidade": "3", "preco": "1" });
    let falta = |r: &Value| r["itens"].as_array().unwrap().iter().map(|i| i["falta"] == true).collect::<Vec<_>>();
    let r = calcular(json!([item(&filtro), item(&mangueira), item(&filtro)]), "");
    assert_eq!((r.1.as_str(), falta(&r.3)), ("", vec![false, false, true]));

    // A ordem que não fecha não é salva, e o campo é o do erro.
    let ruim = json!({ "clienteNome": "Maria", "placa": "ABC1D23", "itens": peca("1", "10", "10,01") });
    assert_eq!(c.recusa("os_salvar", ruim), (grande.into(), "itens.0".into()));
}

const QUEBRADA: &str = "Filtro de óleo: UN é vendido inteiro (sem vírgula).";

/// Uma ordem com 1,5 filtro (vendido inteiro, UN) e 1,5 m de mangueira (MT, que se vende com vírgula).
fn ordem_quebrada(filtro: &str, mangueira: &str) -> Value {
    json!({ "clienteNome": "Maria", "placa": "ABC1D23", "itens": [
        { "tipo": "peca", "produtoId": mangueira, "quantidade": "1,5", "preco": "10" },
        { "tipo": "peca", "produtoId": filtro, "quantidade": "1,5", "preco": "10" } ] })
}

/// O filtro é vendido inteiro (UN): a venda recusa 1,5, e a ordem recusa também, na hora de digitar e ao salvar.
#[test]
fn a_ordem_recusa_a_quantidade_quebrada_que_a_venda_nao_aceita() {
    let (mut c, filtro, mangueira) = oficina("os-quebrada");
    let e = ordem_quebrada(&filtro, &mangueira);
    let r = c.nada_muda("calcular só mostra", |c| c.l.ok("os_calcular", e.clone()));
    assert_eq!((texto(&r, "erro"), texto(&r, "campo")), (QUEBRADA, "itens.1"), "a mangueira (MT) aceita vírgula");
    // A linha diz a mesma frase da venda, e o que foi digitado continua nela.
    let venda = json!({ "tabela": 1, "itens": [{ "produtoId": filtro, "quantidade": "1,5", "preco": "10" }] });
    let na_venda = c.l.ok("venda_calcular", venda);
    assert_eq!(coluna(&r["itens"], "erro"), ["", texto(&na_venda["itens"][0], "erro")]);
    assert_eq!(coluna(&r["itens"], "quantidade"), ["1,5", "1,5"]);
    assert_eq!(coluna(&r["itens"], "total"), ["15,00", "15,00"]);

    // Não salva nem nova nem por cima de uma que já existe, e nada muda nela.
    assert_eq!(c.recusa("os_salvar", e.clone()), (QUEBRADA.into(), "itens.1".into()));
    let mut inteira = e.clone();
    inteira["itens"][1]["quantidade"] = json!("2");
    let salva = c.l.ok("os_salvar", inteira);
    assert_eq!((texto(&salva["calculo"], "erro"), texto(&salva["calculo"], "total")), ("", "35,00"));
    let mut mudada = e.clone();
    mudada["id"] = salva["id"].clone();
    assert_eq!(c.recusa("os_salvar", mudada), (QUEBRADA.into(), "itens.1".into()));

    // O serviço não é peça: a hora quebrada continua valendo.
    let hora =
        json!({ "itens": [{ "tipo": "servico", "descricao": "Mão de obra", "quantidade": "1,5", "preco": "10" }] });
    assert_eq!(texto(&c.l.ok("os_calcular", hora), "erro"), "");

    // A peça juntada em outra vale como a que ficou, como na venda: se a que ficou passa a aceitar vírgula, ela também.
    let outro = c.l.peca("Filtro de óleo novo", "10", "40", "5");
    let mut dados = json!({ "produtoId": filtro, "paraId": outro, "confirmaFiscal": true });
    dados["versao"] = c.l.ok("produto_juntar_previa", dados.clone())["versao"].clone();
    c.l.ok("produto_juntar", dados);
    assert_eq!(texto(&c.l.ok("os_calcular", e.clone()), "erro"), QUEBRADA);
    let mut f = c.l.ok("produto_abrir", json!({ "id": outro }));
    f["unidade"] = json!("MT");
    c.l.ok("produto_salvar", f);
    assert_eq!(texto(&c.l.ok("os_calcular", e), "erro"), "");
}

/// A conclusão do rascunho é reservada antes de gravar a ordem. Recusada pela quantidade quebrada, a ordem não deixa a
/// reserva para trás (os outros computadores dariam o rascunho por concluído): ele continua aberto, e a mesma ordem,
/// corrigida, é salva uma vez só.
#[test]
fn a_ordem_recusada_pela_quantidade_quebrada_nao_deixa_a_reserva() {
    let (mut c, filtro, mangueira) = oficina("os-quebrada-reserva");
    let ordem = ordem_quebrada(&filtro, &mangueira);
    let guardar = json!({ "tipo": "os", "titulo": "Ordem da Maria", "estado": { "ordem": ordem } });
    let rascunho = c.l.ok("trabalho_guardar", guardar)["id"].clone();
    let reservas = "SELECT COUNT(*) FROM trabalho_conclusao WHERE comando = 'os_salvar'";
    let trocas = "SELECT COUNT(*) FROM alteracao";
    let antes = (c.l.numero(reservas), c.l.numero(trocas));
    assert_eq!(antes.0, 0);
    // Do rascunho e sem ele, na primeira vez e na repetição do mesmo clique.
    for (trabalho, chave) in [(rascunho.clone(), "da-lista"), (json!(""), "sem-rascunho")] {
        let mut e = ordem.clone();
        e["trabalhoId"] = trabalho;
        e["chaveOperacao"] = json!(chave);
        for vez in 1..=2 {
            assert_eq!(c.recusa("os_salvar", e.clone()), (QUEBRADA.into(), "itens.1".into()));
            assert_eq!((c.l.numero(reservas), c.l.numero(trocas)), antes, "{chave}, vez {vez}: ficou a reserva");
        }
    }
    assert_eq!(coluna(&c.l.ok("trabalho_listar", json!({}))["meus"], "titulo"), ["Ordem da Maria"]);

    let mut certa = ordem;
    certa["itens"][1]["quantidade"] = json!("2");
    certa["trabalhoId"] = rascunho.clone();
    c.uma_vez_so("os_salvar", certa);
    let do_rascunho = format!("{reservas} AND trabalho_id = '{}'", rascunho.as_str().unwrap());
    assert_eq!((c.l.numero(reservas), c.l.numero(&do_rascunho)), (1, 1));
}

/// O rascunho guarda o trabalho como está; só a ordem de verdade recusa.
#[test]
fn o_rascunho_da_ordem_guarda_a_quantidade_quebrada_e_diz_o_que_corrigir() {
    let (mut c, filtro, mangueira) = oficina("os-quebrada-rascunho");
    let e = ordem_quebrada(&filtro, &mangueira);
    let rascunho = c.l.ok("os_rascunho_salvar", e.clone());
    let id = rascunho["id"].clone();
    let f = c.l.ok("os_abrir", json!({ "id": id }));
    assert_eq!(texto(&f, "situacao"), "rascunho");
    assert_eq!(coluna(&f["calculo"]["itens"], "quantidade"), ["1,5", "1,5"], "nada do que foi digitado se perde");
    assert_eq!(texto(&f["calculo"], "erro"), QUEBRADA);
    let mut salvar = e;
    salvar["id"] = id.clone();
    assert_eq!(c.recusa("os_salvar", salvar.clone()).0, QUEBRADA);
    salvar["itens"][1]["quantidade"] = json!("1");
    assert_eq!(texto(&c.l.ok("os_salvar", salvar), "situacao"), "orcamento");

    // O rascunho não se cancela: ele se exclui, e nada fica dele.
    let outro = c.l.ok("os_rascunho_salvar", ordem_quebrada(&filtro, &mangueira))["id"].clone();
    let (erro, _) = c.recusa("os_cancelar", json!({ "id": outro, "motivo": "o cliente desistiu" }));
    assert_eq!(erro, "Rascunho não se cancela: use Excluir rascunho.");
    assert_eq!(texto(&c.l.ok("os_abrir", json!({ "id": outro })), "situacao"), "rascunho");
    c.l.ok("os_rascunho_excluir", json!({ "id": outro }));
    assert_eq!(c.auditoria("os.cancelar"), []);
}

/// A ordem salva antes desta regra (ou vinda de um caixa antigo) abre como está e diz o que corrigir; nada muda sozinho.
#[test]
fn a_ordem_antiga_com_quantidade_quebrada_abre_e_diz_o_que_corrigir() {
    let (mut c, filtro, mangueira) = oficina("os-quebrada-antiga");
    let mut e = ordem_quebrada(&filtro, &mangueira);
    e["itens"][1]["quantidade"] = json!("2");
    let id = texto(&c.l.ok("os_salvar", e.clone()), "id").to_string();
    c.l.executar(&format!("UPDATE ordem_servico_item SET quantidade = 1500 WHERE produto_id = '{filtro}'"));
    let abrir = |c: &mut Caso| c.nada_muda("abrir só mostra", |c| c.l.ok("os_abrir", json!({ "id": id })));
    let f = abrir(&mut c);
    assert_eq!(coluna(&f["calculo"]["itens"], "quantidade"), ["1,5", "1,5"]);
    assert_eq!((texto(&f["calculo"], "erro"), texto(&f["calculo"], "total")), (QUEBRADA, "30,00"));

    // A entrega continua recusando, com a mesma frase, sem mexer em estoque nem em dinheiro.
    let v = c.l.ok("os_para_venda", json!({ "id": id }));
    let entrega = json!({ "itens": v["itens"], "clienteNome": "Maria", "osId": id, "tabela": 1,
                          "pagamentos": [{ "forma": "dinheiro", "valor": "30" }] });
    let (erro, _) = c.recusa("venda_concluir", entrega);
    assert!(erro.contains("UN é vendido inteiro (sem vírgula)."), "{erro}");

    // Corrigida, segue. Terminada, não há mais o que corrigir: ela mostra o que foi feito, sem aviso.
    for (situacao, com_aviso) in [("aprovada", true), ("pronta", true), ("entregue", false), ("cancelada", false)] {
        c.l.executar(&format!("UPDATE ordem_servico SET situacao = '{situacao}' WHERE id = '{id}'"));
        let f = abrir(&mut c);
        assert_eq!(texto(&f["calculo"], "erro"), if com_aviso { QUEBRADA } else { "" }, "{situacao}");
        assert_eq!(coluna(&f["calculo"]["itens"], "total"), ["15,00", "15,00"], "{situacao}");
    }
    c.l.executar(&format!("UPDATE ordem_servico SET situacao = 'orcamento' WHERE id = '{id}'"));
    e["id"] = json!(id);
    assert_eq!(texto(&c.l.ok("os_salvar", e)["calculo"], "erro"), "");
}

#[test]
fn cancelar_a_ordem_nao_mexe_no_estoque_nem_no_dinheiro() {
    let (mut c, filtro, mangueira) = oficina("os-cancelar");
    let e = ordem(&filtro, &mangueira);
    let salva = c.l.ok("os_salvar", e.clone());
    let (id, numero) = (texto(&salva, "id").to_string(), salva["numero"].as_i64().unwrap());
    let pedido = json!({ "id": id, "motivo": "o cliente desistiu" });
    assert_eq!(c.recusa("os_cancelar", json!({ "id": id, "motivo": " " })).1, "motivo");

    c.uma_vez_so("os_cancelar", pedido.clone());
    let f = c.l.ok("os_abrir", json!({ "id": id }));
    assert_eq!((texto(&f, "situacao"), texto(&f, "motivoCancelamento")), ("cancelada", "o cliente desistiu"));
    confere_a_conta("cancelada, a ordem ainda mostra o que era", &f["calculo"]);
    assert_eq!((c.l.estoque(&filtro), c.l.estoque(&mangueira)), ("5".into(), "10".into()));
    assert_eq!(c.gaveta(), "50,00");
    let registro = detalhe(format!("ordem_servico:{id}"), &format!("OS {numero} cancelada · o cliente desistiu"));
    assert_eq!(c.auditoria("os.cancelar"), std::slice::from_ref(&registro));

    // Cancelada, não se cancela de novo, não se altera, não muda de situação e não vira venda.
    assert_eq!(c.recusa("os_cancelar", pedido.clone()).0, "Esta OS já foi cancelada.");
    let mut mudada = e.clone();
    mudada["id"] = json!(id);
    c.recusa("os_salvar", mudada);
    c.recusa("os_situacao", json!({ "id": id, "situacao": "aprovada" }));
    c.recusa("os_para_venda", json!({ "id": id }));

    // Entregue, quem se cancela é a venda; cancelada a venda, as peças voltam e a ordem fica pronta de novo.
    let salva = c.l.ok("os_salvar", e);
    let id = texto(&salva, "id").to_string();
    let v = c.l.ok("os_para_venda", json!({ "id": id }));
    let pagamentos = json!([{ "forma": "dinheiro", "valor": "204,20" }]);
    let venda = c.l.ok(
        "venda_concluir",
        json!({ "itens": v["itens"], "desconto": v["desconto"], "clienteNome": "Maria", "osId": id, "tabela": 1,
                "pagamentos": pagamentos }),
    );
    let pedido = json!({ "id": id, "motivo": "o cliente desistiu" });
    let (erro, _) = c.recusa("os_cancelar", pedido.clone());
    assert_eq!(erro, "OS entregue não se cancela: cancele a venda dela (no Caixa).");
    assert_eq!((c.l.estoque(&filtro), c.gaveta()), ("2".into(), "254,20".into()));
    c.l.ok("venda_cancelar", json!({ "id": venda["id"], "motivo": "o cliente desistiu" }));
    assert_eq!((c.l.estoque(&filtro), c.l.estoque(&mangueira)), ("5".into(), "10".into()));
    assert_eq!(c.gaveta(), "50,00");
    assert_eq!(texto(&c.l.ok("os_abrir", json!({ "id": id })), "situacao"), "pronta");
    c.uma_vez_so("os_cancelar", pedido);
    assert_eq!(c.auditoria("os.cancelar").len(), 2);
    assert_eq!((c.l.estoque(&filtro), c.gaveta()), ("5".into(), "50,00".into()), "nada volta duas vezes");
}

// ------------------------------------------------------------------------------------------------ conferência

#[test]
fn conferir_a_conta_acerta_a_diferenca_uma_vez_so() {
    let mut c = caso("conferir");
    let banco = c.banco.clone();
    let real = |saldo: &str| json!({ "contaId": banco, "saldo": saldo });

    // Sem o saldo contado, ou com um que não é número, nada muda.
    for ruim in ["", "  ", "12,3,4"] {
        assert_eq!(c.recusa("conta_loja_conferir", real(ruim)).1, "saldo", "{ruim:?}");
    }
    assert_eq!(c.recusa("conta_loja_conferir", json!({ "contaId": "nao-existe", "saldo": "1" })).1, "contaId");
    // O cheque da loja só sai do banco no dia dele: hoje, o saldo bate e não há o que acertar.
    let conta = c.l.ok("pagar_lancar", json!({ "descricao": "Pneus", "valor": "100" }))[0].clone();
    let cheque =
        json!({ "contaId": conta, "forma": "cheque", "origem": banco, "chequeNumero": "850", "data": DATAS[0] });
    c.l.ok("pagar_pagar", cheque);
    let bateu = c.nada_muda("o saldo que bate", |c| c.l.ok("conta_loja_conferir", real("1.000,00")));
    assert_eq!(bateu, json!("0,00"));

    // No extrato há 12,35 a menos: o ajuste é a diferença, e o Caixa geral não entra nisso.
    assert_eq!(c.l.ok("conta_loja_conferir", real("987,65")), json!("-12,35"));
    assert_eq!(c.saldos(), ("0,00".into(), "987,65".into()));
    let de_novo = c.nada_muda("conferir de novo", |c| c.l.ok("conta_loja_conferir", real("987,65")));
    assert_eq!(de_novo, json!("0,00"), "a diferença já foi acertada");
    // A mais também: 1.000,40 − 987,65 = 12,75.
    assert_eq!(c.l.ok("conta_loja_conferir", real("1.000,40")), json!("12,75"));
    assert_eq!(c.saldos().1, "1.000,40");
    let onde = format!("conta_loja:{banco}");
    assert_eq!(
        c.auditoria("financeiro.conferir"),
        [detalhe(onde.clone(), "Sicoob: ajuste de R$ -12,35"), detalhe(onde, "Sicoob: ajuste de R$ 12,75")]
    );
    let extrato = c.l.ok("conta_loja_extrato", json!({ "id": banco }));
    let ajustes: Vec<&Value> = extrato["linhas"].as_array().unwrap().iter().filter(|x| x["tipo"] == "Ajuste").collect();
    assert_eq!(ajustes.len(), 2, "{extrato}");
    assert_eq!(texto(ajustes[1], "descricao"), "Conferência: saldo era R$ 1.000,00, de verdade R$ 987,65");

    // Conta zerada e conta no vermelho: o que se diz é o que fica.
    c.l.ok("conta_loja_conferir", real("0"));
    assert_eq!(c.saldos().1, "0,00");
    c.l.ok("conta_loja_conferir", real("-50,25"));
    assert_eq!(c.saldos(), ("0,00".into(), "-50,25".into()));
}
