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

fn encomenda_de_teste(l: &Loja, com_peca: bool) -> (String, VendaEntrada) {
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let id = crate::encomendas::criar(
        c,
        d,
        &l.u,
        &crate::encomendas::EncomendaEntrada {
            cliente_id: l.cliente.clone(),
            produto_id: if com_peca { l.peca.clone() } else { String::new() },
            descricao: "Peça anotada".into(),
            quantidade: "4".into(),
            ..Default::default()
        },
    )
    .unwrap();
    crate::encomendas::chegou(c, d, &l.u, &id).unwrap();
    let venda = VendaEntrada {
        itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "1".into(), ..Default::default() }],
        cliente_id: l.cliente.clone(),
        encomenda_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "300")],
        ..Default::default()
    };
    (id, venda)
}

#[test]
fn din07_paga_cancelar_so_o_pedido_e_repor_ao_desfazer() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (venda, item, enc) = venda_com_encomenda(&l);
    let entrada = |q: &str, parte: &str| -> devolucoes::Entrada {
        serde_json::from_value(json!({"vendaId":venda, "motivo":"Desistiu", "destino":"pix",
        "itens":[{"vendaItemId":item,"quantidade":q,"daEncomenda":parte}]}))
        .unwrap()
    };
    let aberta = || crate::encomendas::painel(c, "", "abertas").unwrap().encomendas;
    let mut parte = entrada("3", "1");
    parte.itens[0].defeito = true;
    let resumo = serde_json::to_value(devolucoes::calcular(c, &parte).unwrap()).unwrap();
    assert_eq!(resumo["comDefeito"], "2 UN");
    let dev1 = devolucoes::devolver(c, d, &l.u, &entrada("3", "1")).unwrap();
    assert_eq!(aberta()[0].quantidade, "3");
    assert_eq!(crate::encomendas::reservas(c).unwrap()[0].1, 3000);
    crate::encomendas::pedir(c, d, &l.u, &enc, false).unwrap();
    let dev2 = devolucoes::devolver(c, d, &l.u, &entrada("3", "3")).unwrap();
    assert!(aberta().is_empty());
    assert_eq!(crate::encomendas::painel(c, "", "todas").unwrap().encomendas[0].situacao, "cancelada");
    assert!(crate::encomendas::entregar(c, d, &l.u, &enc).is_err());
    assert!(crate::encomendas::chegou(c, d, &l.u, &enc).is_err());
    devolucoes::desfazer(c, d, &l.u, &dev2, "Teste").unwrap();
    assert_eq!(aberta()[0].situacao, "pedida");
    assert_eq!(aberta()[0].quantidade, "3");
    devolucoes::desfazer(c, d, &l.u, &dev1, "Teste").unwrap();
    assert_eq!(aberta()[0].quantidade, "4");
    assert_eq!(crate::estoque::saldo(c, &l.peca).unwrap(), -4000);
}

fn venda_com_encomenda(l: &Loja) -> (String, String, String) {
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
    let v = vendas::concluir(
        c,
        d,
        &l.u,
        &VendaEntrada {
            cliente_id: l.cliente.clone(),
            tabela: 1,
            pagamentos: vec![pg("pix", "4200")],
            itens: vec![ItemEntrada {
                produto_id: l.peca.clone(),
                quantidade: "14".into(),
                encomendar: true,
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let enc = texto(c, "SELECT id FROM encomenda WHERE venda_id=?1", [&v]);
    (v, item, enc)
}

#[test]
fn tel09_entrega_entre_previa_e_devolucao_exige_nova_conferencia() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (venda, item, enc) = venda_com_encomenda(&l);
    let mut pedido = json!({"vendaId":venda,"motivo":"Veio com defeito","destino":"pix",
        "itens":[{"vendaItemId":item,"quantidade":"14","defeito":true}]});
    let e: devolucoes::Entrada = serde_json::from_value(pedido.clone()).unwrap();
    let previa = || serde_json::to_value(devolucoes::calcular(c, &e).unwrap()).unwrap();
    let antes = previa();
    assert_eq!(antes["comDefeito"], "10 UN");
    pedido["partesConferidas"] = antes["partes"].clone();
    pedido["itensConferidos"] = antes["itensConferidos"].clone();
    crate::encomendas::entregar(c, d, &l.u, &enc).unwrap();
    let depois = previa();
    assert_eq!(depois["partes"], antes["partes"]);
    assert_eq!(depois["comDefeito"], "14 UN");
    let gravar = |v| devolucoes::devolver(c, d, &l.u, serde_json::from_value::<devolucoes::Solicitacao>(v).unwrap());
    let erro = gravar(pedido.clone()).unwrap_err();
    assert!(erro.to_string().contains("quantidades"), "{erro}");
    assert_eq!(previa()["comDefeito"], "14 UN");
    pedido["itensConferidos"] = depois["itensConferidos"].clone();
    gravar(pedido).unwrap();
}

#[test]
fn din07_mista_parcial_exige_escolha_valida_e_toda_e_automatica() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (venda, item, _) = venda_com_encomenda(&l);
    for parte in ["", "5", "-1", "9", "texto"] {
        let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":venda,"motivo":"Teste","destino":"pix",
           "itens":[{"vendaItemId":item,"quantidade":"5","daEncomenda":parte}]}))
        .unwrap();
        assert!(devolucoes::devolver(c, d, &l.u, &e).is_err(), "parte inválida {parte}");
    }
    let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":venda,"motivo":"Teste","destino":"pix",
           "itens":[{"vendaItemId":item,"quantidade":"14"}]}))
    .unwrap();
    devolucoes::devolver(c, d, &l.u, &e).unwrap();
    assert_eq!(crate::encomendas::painel(c, "", "abertas").unwrap().a_pedir, 0);
    assert_eq!(crate::estoque::saldo(c, &l.peca).unwrap(), 10000);
}

#[test]
fn din07_desfazer_depois_da_entrega_do_resto_reabre_so_a_diferenca() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (venda, item, enc) = venda_com_encomenda(&l);
    let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":venda,"motivo":"Teste","destino":"pix",
           "itens":[{"vendaItemId":item,"quantidade":"2","daEncomenda":"2"}]}))
    .unwrap();
    let dev = devolucoes::devolver(c, d, &l.u, &e).unwrap();
    crate::encomendas::entregar(c, d, &l.u, &enc).unwrap();
    devolucoes::desfazer(c, d, &l.u, &dev, "Teste").unwrap();
    let p = crate::encomendas::painel(c, "", "abertas").unwrap();
    assert_eq!(p.a_pedir, 1);
    assert_eq!(p.encomendas[0].quantidade, "2");
}

#[test]
fn din08_encomenda_parcial_cancelar_primeira_ou_ultima_venda() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (id, mut venda) = encomenda_de_teste(&l, true);
    let faltam = || crate::encomendas::para_venda(c, &id).unwrap().itens[0]["quantidade"].clone();
    let v1 = vendas::concluir(c, d, &l.u, &venda).unwrap();
    assert_eq!(faltam(), "3");
    assert_eq!(crate::encomendas::reservas(c).unwrap()[0].2, 3000);
    vendas::cancelar(c, d, &l.u, &v1, "Teste").unwrap();
    assert_eq!(faltam(), "4");
    let v1 = vendas::concluir(c, d, &l.u, &venda).unwrap();
    venda.itens[0].quantidade = "3".into();
    venda.pagamentos = vec![pg("pix", "900")];
    let v2 = vendas::concluir(c, d, &l.u, &venda).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM encomenda WHERE id=?1", [&id]), "entregue");
    vendas::cancelar(c, d, &l.u, &v1, "Teste").unwrap();
    assert_eq!(faltam(), "1");
    vendas::cancelar(c, d, &l.u, &v2, "Teste").unwrap();
    assert_eq!(faltam(), "4");
}

#[test]
fn din08_cliente_diferente_vende_sem_baixar() {
    let l = loja();
    let (id, mut venda) = encomenda_de_teste(&l, true);
    venda.cliente_id.clear();
    venda.cliente_nome = "Outro cliente".into();
    let c = &l.b.conn;
    let aviso = json!(vendas::calcular(c, &venda).unwrap());
    assert!(aviso["avisoEntrega"].as_str().is_some_and(|s| s.contains("cliente")));
    vendas::concluir(c, &l.b.dispositivo, &l.u, &venda).unwrap();
    assert_eq!(crate::encomendas::para_venda(c, &id).unwrap().itens[0]["quantidade"], "4");
}

#[test]
fn din08_edicao_so_do_saldo_da_ordem() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let mut ordem = crate::oficina::Entrada {
        cliente_id: l.cliente.clone(),
        veiculo: "Veículo de teste".into(),
        defeito: "Ruído".into(),
        itens: vec![crate::oficina::ItemEntradaOs {
            tipo: "peca".into(),
            produto_id: l.peca.clone(),
            quantidade: "3".into(),
            preco: "300".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let id = crate::oficina::salvar(c, d, &l.u, &ordem).unwrap();
    let mut venda = VendaEntrada {
        itens: vendas::os_para_venda(c, &id).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "300")],
        ..Default::default()
    };
    venda.itens[0].quantidade = "1".into();
    let v = vendas::concluir(c, d, &l.u, &venda).unwrap();
    let saldo = crate::oficina::ficha(c, &id).unwrap();
    assert_eq!(saldo.calculo.itens[0].quantidade, "2");
    ordem.id = id.clone();
    ordem.versao_saldo = saldo.versao_saldo;
    ordem.itens[0].quantidade = "2".into();
    ordem.itens[0].preco = "320".into();
    crate::oficina::salvar(c, d, &l.u, &ordem).unwrap();
    let saldo = vendas::os_para_venda(c, &id).unwrap();
    assert_eq!(saldo.itens.len(), 1);
    assert_eq!(saldo.itens[0].quantidade, "2");
    assert_eq!(saldo.itens[0].preco, "320,00");
    assert_eq!(texto(c, "SELECT CAST(total AS TEXT) FROM venda WHERE id=?1", [&v]), "30000");
    vendas::cancelar(c, d, &l.u, &v, "Teste").unwrap();
    let saldo = vendas::os_para_venda(c, &id).unwrap();
    assert_eq!(saldo.itens.len(), 2);
    assert!(saldo.itens.iter().any(|i| i.preco == "300,00" && i.quantidade == "1"));
}

#[test]
fn din08_outro_item_nao_entrega_encomenda() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (id, mut venda) = encomenda_de_teste(&l, true);
    let mut f = produtos::ficha_nova(c).unwrap();
    f.nome = "Filtro de teste".into();
    f.custo = "150".into();
    f.estoque_inicial = "1".into();
    venda.itens[0].produto_id = produtos::salvar(c, d, &l.u, &f).unwrap();
    vendas::concluir(c, d, &l.u, &venda).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM encomenda WHERE id=?1", [&id]), "chegou");
    let aviso = json!(vendas::calcular(c, &venda).unwrap())["avisoEntrega"].clone();
    assert!(aviso.as_str().is_some_and(|s| s.contains("aberta")));
}

#[test]
fn din08_sem_cadastro_escolhe_linha_ou_vende_sem_entregar() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (id, venda) = encomenda_de_teste(&l, false);
    assert!(vendas::concluir(c, d, &l.u, &venda).is_err());
    let mut dados = json!(venda);
    dados["linhaEncomenda"] = json!(-1);
    vendas::concluir(c, d, &l.u, &serde_json::from_value(dados.clone()).unwrap()).unwrap();
    assert_eq!(texto(c, "SELECT situacao FROM encomenda WHERE id=?1", [&id]), "chegou");
    dados["linhaEncomenda"] = json!(5);
    assert!(vendas::concluir(c, d, &l.u, &serde_json::from_value(dados.clone()).unwrap()).is_err());
    dados["linhaEncomenda"] = json!(0);
    vendas::concluir(c, d, &l.u, &serde_json::from_value(dados).unwrap()).unwrap();
    assert_eq!(crate::encomendas::reservas(c).unwrap().iter().filter(|x| !x.0.is_empty()).count(), 0);
    let painel = json!(crate::encomendas::painel(c, "", "todas").unwrap());
    assert!(painel.to_string().contains(r#""quantidade":"3""#), "{painel}");
}

#[test]
fn din07_unidade_inteira_nao_se_divide_em_meias_encomendas() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (venda, item, _) = venda_com_encomenda(&l);
    for (q, parte) in [("1", "0,5"), ("1,5", "1")] {
        let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":venda,"motivo":"Teste","destino":"pix",
            "itens":[{"vendaItemId":item,"quantidade":q,"daEncomenda":parte}]}))
        .unwrap();
        assert!(devolucoes::devolver(c, d, &l.u, &e).is_err());
    }
}

#[test]
fn din07_desfazer_depois_de_entregar_o_resto_da_ordem_paga() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa", "0").unwrap();
    let os = ordem_peca(&l, "12", "");
    let mut venda = VendaEntrada {
        itens: vendas::os_para_venda(c, &os).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: os.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "3600")],
        ..Default::default()
    };
    venda.itens[0].encomendar = true;
    let v = vendas::concluir(c, d, &l.u, &venda).unwrap();
    let enc = texto(c, "SELECT id FROM encomenda WHERE venda_id=?1", [&v]);
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":v,"motivo":"Teste","destino":"pix",
            "itens":[{"vendaItemId":item,"quantidade":"1","daEncomenda":"1"}]}))
    .unwrap();
    let dev = devolucoes::devolver(c, d, &l.u, &e).unwrap();
    crate::encomendas::entregar(c, d, &l.u, &enc).unwrap();
    assert_eq!(crate::oficina::ficha(c, &os).unwrap().situacao, "entregue");
    devolucoes::desfazer(c, d, &l.u, &dev, "Teste").unwrap();
    let f = crate::oficina::ficha(c, &os).unwrap();
    assert_ne!(f.situacao, "entregue");
    assert_eq!(f.encomendas_pagas[0]["quantidade"], "1");
    crate::encomendas::entregar(c, d, &l.u, &enc).unwrap();
    assert_eq!(crate::oficina::ficha(c, &os).unwrap().situacao, "entregue");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM venda WHERE ordem_id=?1", [&os]), 1);
}

#[test]
fn din08_ordem_ou_encomenda_abertas_sozinhas_mostram_a_disputa() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let (enc, mut v) = encomenda_de_teste(&l, true);
    let os = ordem_peca(&l, "1", "");
    for origem in ["os", "encomenda"] {
        v.os_id = if origem == "os" { os.clone() } else { String::new() };
        v.encomenda_id = if origem == "os" { String::new() } else { enc.clone() };
        let calc = json!(vendas::calcular(c, &v).unwrap());
        assert_eq!(calc["escolherPedido"], true);
        assert_eq!(calc["outrosPedidos"][0]["id"], if origem == "os" { enc.as_str() } else { os.as_str() });
        assert!(vendas::concluir(c, d, &l.u, &v).is_err());
    }
}

#[test]
fn din08_exigir_confirmacao_da_quantidade_maior_que_o_estoque() {
    for pela_os in [false, true] {
        let l = loja();
        let (c, d) = (&l.b.conn, &l.b.dispositivo);
        let mut e = json!({"itens":[{"produtoId":l.peca,"quantidade":"12"}],"clienteId":l.cliente,
            "tabela":1,"pagamentos":[{"forma":"pix","valor":"3600"}]});
        if pela_os {
            caixa::abrir(c, d, &l.u, "Caixa", "0").unwrap();
            e["osId"] = json!(ordem_peca(&l, "12", ""));
        } else {
            let (enc, _) = encomenda_de_teste(&l, true);
            c.execute("UPDATE encomenda SET quantidade=12000 WHERE id=?1", [&enc]).unwrap();
            e["encomendaId"] = json!(enc);
        }
        let entrada = serde_json::from_value(e.clone()).unwrap();
        let calc = json!(vendas::calcular(c, &entrada).unwrap());
        assert!(calc["confirmarEntrega"].as_str().is_some_and(|t| t.contains("12")));
        assert!(vendas::concluir(c, d, &l.u, &entrada).is_err());
        e["entregaConfirmada"] = calc["confirmarEntrega"].clone();
        vendas::concluir(c, d, &l.u, &serde_json::from_value(e).unwrap()).unwrap();
    }
}

#[test]
fn din08_cancelou_ultima_encomenda_caixa_confere_e_encerra() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa", "0").unwrap();
    let os = ordem_peca(&l, "12", "");
    let mut venda = VendaEntrada {
        itens: vendas::os_para_venda(c, &os).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: os.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "3600")],
        ..Default::default()
    };
    venda.itens[0].encomendar = true;
    let v = vendas::concluir(c, d, &l.u, &venda).unwrap();
    assert!(crate::oficina::mudar(c, d, &l.u, &os, "encerrar").is_err());
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let e: devolucoes::Entrada = serde_json::from_value(json!({"vendaId":v,"motivo":"Teste","destino":"pix",
        "itens":[{"vendaItemId":item,"quantidade":"2","daEncomenda":"2"}]}))
    .unwrap();
    let dev = devolucoes::devolver(c, d, &l.u, &e).unwrap();
    let f = crate::oficina::ficha(c, &os).unwrap();
    assert_ne!(f.situacao, "entregue");
    assert_eq!(json!(f)["podeEncerrar"], true);
    let troca = crate::oficina::Entrada {
        id: os.clone(),
        versao_saldo: f.versao_saldo,
        cliente_nome: "Outro cliente".into(),
        defeito: "Teste".into(),
        veiculo: "Oficina".into(),
        ..Default::default()
    };
    let resposta = crate::oficina::salvar(c, d, &l.u, &troca);
    assert!(matches!(&resposta,Err(crate::erro::Erro::Validacao{campo:Some(c),..}) if c=="cliente"), "{resposta:?}");
    crate::oficina::mudar(c, d, &l.u, &os, "encerrar").unwrap();
    assert_eq!(crate::oficina::ficha(c, &os).unwrap().situacao, "entregue");
    devolucoes::desfazer(c, d, &l.u, &dev, "Teste").unwrap();
    assert_ne!(crate::oficina::ficha(c, &os).unwrap().situacao, "entregue");
}

#[test]
fn din08_encomenda_paga_na_os_nao_se_cobra_duas_vezes() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa", "0").unwrap();
    let os = ordem_peca(&l, "12", "");
    let mut venda = VendaEntrada {
        itens: vendas::os_para_venda(c, &os).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: os.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "3600")],
        ..Default::default()
    };
    venda.itens[0].encomendar = true;
    let v = vendas::concluir(c, d, &l.u, &venda).unwrap();
    let f = crate::oficina::ficha(c, &os).unwrap();
    assert_ne!(f.situacao, "entregue");
    assert!(f.calculo.itens.is_empty());
    let enc = texto(c, "SELECT id FROM encomenda WHERE venda_id=?1", [&v]);
    let paga = json!(f)["encomendasPagas"][0].clone();
    assert_eq!(paga["quantidade"], "2");
    assert_eq!(paga["id"], enc);
    let mut editar = crate::oficina::Entrada {
        id: os.clone(),
        versao_saldo: f.versao_saldo.clone(),
        cliente_nome: "Outro cliente".into(),
        defeito: "Teste".into(),
        veiculo: "Oficina".into(),
        ..Default::default()
    };
    let erro = crate::oficina::salvar(c, d, &l.u, &editar);
    assert!(matches!(&erro, Err(crate::erro::Erro::Validacao {campo: Some(c),..}) if c=="cliente"), "{erro:?}");
    editar.cliente_id = l.cliente.clone();
    crate::oficina::salvar(c, d, &l.u, &editar).unwrap();
    assert!(vendas::os_para_venda(c, &os).is_err());
    assert!(vendas::concluir(c, d, &l.u, &venda).is_err());
    // Cancelar a OS deixaria sem entrega a peça que o cliente já pagou.
    let erro = crate::oficina::cancelar(c, d, &l.u, &os, "desistiu").unwrap_err().to_string();
    // Com dois caixas pode haver duas vendas de mesmo número: a recusa diz de qual caixa é.
    let numero = contar(c, "SELECT numero FROM venda WHERE id=?1", [&v]);
    assert!(erro.contains(&format!("já foi paga na venda {numero} · Caixa.")), "{erro}");
    crate::encomendas::entregar(c, d, &l.u, &enc).unwrap();
    assert_eq!(crate::oficina::ficha(c, &os).unwrap().situacao, "entregue");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM venda WHERE ordem_id=?1", [&os]), 1);
}

fn ordem_peca(l: &Loja, q: &str, desconto: &str) -> String {
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    crate::oficina::salvar(
        c,
        d,
        &l.u,
        &crate::oficina::Entrada {
            cliente_id: l.cliente.clone(),
            defeito: "Teste".into(),
            veiculo: "Oficina".into(),
            itens: vec![crate::oficina::ItemEntradaOs {
                tipo: "peca".into(),
                produto_id: l.peca.clone(),
                quantidade: q.into(),
                preco: "300".into(),
                desconto: desconto.into(),
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn din08_desconto_de_item_proporcional_e_ultimo_centavo() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa", "0").unwrap();
    let os = ordem_peca(&l, "3", "10");
    for (pago, abatido) in [("296,67", "3,33"), ("296,67", "3,33"), ("296,66", "3,34")] {
        let mut v = VendaEntrada {
            itens: vendas::os_para_venda(c, &os).unwrap().itens,
            cliente_id: l.cliente.clone(),
            os_id: os.clone(),
            tabela: 1,
            pagamentos: vec![pg("pix", pago)],
            ..Default::default()
        };
        v.itens[0].quantidade = "1".into();
        let calculo = vendas::calcular(c, &v).unwrap();
        assert_eq!(calculo.itens[0].desconto, abatido);
        assert_eq!(calculo.total, pago);
        vendas::concluir(c, d, &l.u, &v).unwrap();
    }
}

#[test]
fn din08_perguntar_se_a_mesma_unidade_baixa_os_ou_encomenda() {
    for escolha in ["os", "encomenda"] {
        let l = loja();
        let (c, d) = (&l.b.conn, &l.b.dispositivo);
        let (enc, _) = encomenda_de_teste(&l, true);
        let os = ordem_peca(&l, "1", "");
        let mut dados = json!({"itens":[{"produtoId":l.peca,"quantidade":"1","preco":"300"}],
            "osId":os,"encomendaId":enc,"clienteId":l.cliente,"tabela":1,"pagamentos":[{"forma":"pix","valor":"300"}]});
        let e = serde_json::from_value(dados.clone()).unwrap();
        assert_eq!(json!(vendas::calcular(c, &e).unwrap())["escolherPedido"], true);
        assert!(vendas::concluir(c, d, &l.u, &e).is_err());
        dados["pedidoPrimeiro"] = json!(escolha);
        vendas::concluir(c, d, &l.u, &serde_json::from_value(dados).unwrap()).unwrap();
        assert_eq!(crate::oficina::ficha(c, &os).unwrap().situacao == "entregue", escolha == "os");
        assert_eq!(
            crate::encomendas::para_venda(c, &enc).unwrap().itens[0]["quantidade"],
            if escolha == "os" { "4" } else { "3" }
        );
    }
}

#[test]
fn din08_ordem_parcial_preserva_saldo_desconto_e_cancelamento() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let id = crate::oficina::salvar(
        c,
        d,
        &l.u,
        &crate::oficina::Entrada {
            cliente_id: l.cliente.clone(),
            defeito: "Ruído".into(),
            placa: "XYZ1A23".into(),
            desconto: "10".into(),
            itens: vec![crate::oficina::ItemEntradaOs {
                tipo: "servico".into(),
                descricao: "Revisão".into(),
                quantidade: "3".into(),
                preco: "50".into(),
                ..Default::default()
            }],
            ..Default::default()
        },
    )
    .unwrap();
    let restante = || vendas::os_para_venda(c, &id).unwrap();
    let mut v = VendaEntrada {
        itens: restante().itens,
        cliente_id: l.cliente.clone(),
        os_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "46,67")],
        desconto: "10".into(),
        ..Default::default()
    };
    v.itens[0].quantidade = "1".into();
    let calc = vendas::calcular(c, &v).unwrap();
    assert_eq!(calc.desconto, "3,33");
    let v1 = vendas::concluir(c, d, &l.u, &v).unwrap();
    assert_eq!(restante().itens[0].quantidade, "2");
    assert_eq!(restante().desconto, "6,67");
    v.desconto = restante().desconto;
    vendas::concluir(c, d, &l.u, &v).unwrap();
    assert_eq!(restante().desconto, "3,34");
    v.desconto = restante().desconto;
    v.pagamentos = vec![pg("pix", "46,66")];
    vendas::concluir(c, d, &l.u, &v).unwrap();
    assert!(vendas::os_para_venda(c, &id).is_err());
    vendas::cancelar(c, d, &l.u, &v1, "Teste").unwrap();
    assert_eq!(restante().itens[0].quantidade, "1");
    assert_eq!(restante().desconto, "3,33");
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

/// Decisão de 28/12. O movimento de um dia fechado continua no fluxo.
#[test]
fn din13_alvo_dia_fechado_e_dia_dos_tres_estornos() {
    let l = loja();
    let c = &l.b.conn;
    let hoje = crate::fiscal::hoje(c).unwrap();
    let ontem = texto(c, "SELECT date(?1,'-1 day')", [&hoje]);
    let dia = crate::fiscal::data_br(&ontem);
    caixa::abrir(c, A, &l.u, "Um", "100").unwrap();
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
    let v = vender(&l, A, "1", vec![pg("dinheiro", "300")], None);
    let item = devolucoes::da_venda(c, &v).unwrap().itens[0].venda_item_id.clone();
    let dev = devolucoes::devolver(
        c,
        A,
        &l.u,
        &devolucoes::Entrada {
            venda_id: v,
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), ..Default::default() }],
            destino: "dinheiro".into(),
            motivo: "Conferência".into(),
            ..Default::default()
        },
    )
    .unwrap();
    let v = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000708"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    cheques::repassar(c, A, &l.u, &ch, "Repasse sintético").unwrap();
    caixa::fechar(c, A, &l.u, "200", "").unwrap();
    // Mesma bancada, dia da operação separado do dia da reversão.
    for (t, col, id) in
        [("recebimento", "criado_em", &rec), ("devolucao", "criado_em", &dev), ("cheque", "situacao_em", &ch)]
    {
        c.execute(&format!("UPDATE {t} SET {col}=?1||'T12:00:00Z' WHERE id=?2"), [&ontem, id]).unwrap();
    }
    let fluxo = |data: &str| {
        let f = financeiro::fluxo(c, data, data, 30).unwrap();
        (f.entradas, f.saidas)
    };
    let antes = fluxo(&dia);
    assert_eq!(antes, ("400,00".into(), "300,00".into()));
    caixa::abrir(c, B, &l.u, "Dois", "500").unwrap();
    receber::estornar(c, B, &l.u, &rec, "Conferência").unwrap();
    devolucoes::desfazer(c, B, &l.u, &dev, "Conferência").unwrap();
    cheques::desfazer(c, B, &l.u, &ch).unwrap();
    // A venda à vista está no dia de hoje, junto com o retorno da devolução.
    assert_eq!((fluxo(&dia), fluxo(&crate::fiscal::data_br(&hoje))), (antes, ("600,00".into(), "400,00".into())));
    cheques::repassar(c, B, &l.u, &ch, "Novo repasse").unwrap();
    assert_eq!(fluxo(&dia), ("400,00".into(), "300,00".into()));
    assert_eq!(fluxo(&crate::fiscal::data_br(&hoje)), ("900,00".into(), "400,00".into()));
    cheques::desfazer(c, B, &l.u, &ch).unwrap();
    assert_eq!(fluxo(&crate::fiscal::data_br(&hoje)), ("600,00".into(), "400,00".into()));
}

#[test]
fn din13_gaveta_estorno_nos_dois_caixas_sem_rede() {
    let mut l = loja();
    let mut b = Banco::em_memoria().unwrap();
    let a = l.b.dispositivo.clone();
    crate::config::gravar(&l.b.conn, caixa::CHAVE_GAVETA, &a).unwrap();
    caixa::abrir(&l.b.conn, &a, &l.u, "Um", "0").unwrap();
    let v = vender(&l, &a, "1", vec![pg("cheque", "300")], Some("000713"));
    let ch = texto(&l.b.conn, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    cheques::repassar(&l.b.conn, &a, &l.u, &ch, "Teste").unwrap();
    trocar(&mut l.b, &mut b);
    cheques::desfazer(&l.b.conn, &a, &l.u, &ch).unwrap();
    cheques::desfazer(&b.conn, &b.dispositivo, &l.u, &ch).unwrap();
    caixa::fechar(&l.b.conn, &a, &l.u, "0", "").unwrap();
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        let f = financeiro::fluxo(&db.conn, "", "", 30).unwrap();
        assert_eq!((f.entradas, f.saidas), ("0,00".into(), "0,00".into()));
    }
}

#[test]
fn din13_gaveta_compartilhada_estorno_antes_de_fechar() {
    let mut l = loja();
    let mut b = Banco::em_memoria().unwrap();
    let a = l.b.dispositivo.clone();
    crate::config::gravar(&l.b.conn, caixa::CHAVE_GAVETA, &a).unwrap();
    caixa::abrir(&l.b.conn, &a, &l.u, "Um", "0").unwrap();
    let v = vender(&l, &a, "1", vec![pg("cheque", "300")], Some("000712"));
    let ch = texto(&l.b.conn, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    trocar(&mut l.b, &mut b);
    cheques::repassar(&b.conn, &b.dispositivo, &l.u, &ch, "Teste").unwrap();
    trocar(&mut l.b, &mut b);
    cheques::desfazer(&b.conn, &b.dispositivo, &l.u, &ch).unwrap();
    trocar(&mut l.b, &mut b);
    for fechada in [false, true] {
        if fechada {
            caixa::fechar(&l.b.conn, &a, &l.u, "0", "").unwrap();
            trocar(&mut l.b, &mut b);
        }
        for db in [&l.b, &b] {
            let f = financeiro::fluxo(&db.conn, "", "", 30).unwrap();
            assert_eq!((f.entradas, f.saidas), ("0,00".into(), "0,00".into()), "fechada {fechada}");
        }
    }
}

#[test]
fn din13_estorno_no_outro_caixa_antes_de_saber_do_fechamento() {
    for (compartilhada, repassou_em_b) in [(false, false), (true, false), (true, true)] {
        let mut l = loja();
        let mut b = Banco::em_memoria().unwrap();
        let a = l.b.dispositivo.clone();
        if compartilhada {
            crate::config::gravar(&l.b.conn, caixa::CHAVE_GAVETA, &a).unwrap();
        }
        caixa::abrir(&l.b.conn, &a, &l.u, "Um", "0").unwrap();
        let v = vender(&l, &a, "1", vec![pg("cheque", "300")], Some("000711"));
        let ch = texto(&l.b.conn, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
        if repassou_em_b {
            trocar(&mut l.b, &mut b);
            cheques::repassar(&b.conn, &b.dispositivo, &l.u, &ch, "Teste").unwrap();
        } else {
            cheques::repassar(&l.b.conn, &a, &l.u, &ch, "Teste").unwrap();
        }
        trocar(&mut l.b, &mut b);
        caixa::fechar(&l.b.conn, &a, &l.u, "0", "").unwrap();
        cheques::desfazer(&b.conn, &b.dispositivo, &l.u, &ch).unwrap();
        trocar(&mut l.b, &mut b);
        assert_eq!(levar(&b, &mut l.b), 0);
        for db in [&l.b, &b] {
            let f = financeiro::fluxo(&db.conn, "", "", 30).unwrap();
            assert_eq!((f.entradas, f.saidas), ("300,00".into(), "300,00".into()));
            assert_eq!(contar(&db.conn, "SELECT COUNT(*) FROM repasse_desfeito WHERE cheque_id=?1", [&ch]), 1);
        }
    }
}

#[test]
fn din13_repasses_repetidos_depois_de_fechar_no_mesmo_dia() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Um", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000710"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    for n in [1, 2] {
        cheques::repassar(c, A, &l.u, &ch, "Conferência").unwrap();
        caixa::fechar(c, A, &l.u, "0", "").unwrap();
        cheques::desfazer(c, A, &l.u, &ch).unwrap();
        let f = financeiro::fluxo(c, "", "", 30).unwrap();
        assert_eq!((f.entradas, f.saidas), (format!("{}00,00", 3 * n), format!("{}00,00", 3 * n)));
        caixa::abrir(c, A, &l.u, "Um", "0").unwrap();
    }
}

#[test]
fn din21_quitacao_com_desconto_integral_nao_move_dinheiro() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Um", "20").unwrap();
    let conta = pagar::lancar(
        c,
        A,
        &l.u,
        &pagar::LancamentoEntrada {
            descricao: "Teste".into(),
            categoria_id: "cat-aluguel".into(),
            valor: "137,50".into(),
            ..Default::default()
        },
    )
    .unwrap()[0]
        .clone();
    for origem in ["gaveta", "caixa-geral"] {
        let d = pagar::PagamentoEntrada {
            conta_id: conta.clone(),
            origem: origem.into(),
            forma: "dinheiro".into(),
            desconto: "100%".into(),
            ..Default::default()
        };
        let id = pagar::pagar(c, A, &l.u, &d).unwrap();
        assert_eq!(contar(c, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [&conta]), 13750);
        assert_eq!(contar(c,"SELECT COUNT(*) FROM pagamento WHERE id=?1 AND sessao_id IS NULL AND conta_loja_id IS NULL AND caixa_movimento_id IS NULL",[&id]),1);
        pagar::estornar(c, A, &l.u, &id, "Conferir").unwrap();
        assert_eq!(contar(c, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [&conta]), 0);
        assert_eq!(esperado(c, &sessao(c, A)), "20,00");
    }
}

#[test]
fn din21_pagar_desconta_percentual_da_parte_paga_sem_juros() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Um", "500").unwrap();
    let conta = pagar::lancar(
        c,
        A,
        &l.u,
        &pagar::LancamentoEntrada {
            descricao: "Frete".into(),
            categoria_id: "cat-aluguel".into(),
            valor: "200".into(),
            ..Default::default()
        },
    )
    .unwrap()[0]
        .clone();
    let mut e = pagar::PagamentoEntrada {
        conta_id: conta,
        valor: "150,04".into(),
        juros: "10".into(),
        desconto: "12,5%".into(),
        forma: "dinheiro".into(),
        origem: "gaveta".into(),
        ..Default::default()
    };
    let id = pagar::pagar(c, A, &l.u, &e).unwrap();
    assert_eq!(contar(c, "SELECT desconto FROM pagamento WHERE id=?1", [&id]), 1876);
    assert_eq!(esperado(c, &sessao(c, A)), "358,72");
    e.valor.clear();
    e.desconto = "101%".into();
    assert!(pagar::pagar(c, A, &l.u, &e).is_err());
    e.desconto = "10%".into();
    let id = pagar::pagar(c, A, &l.u, &e).unwrap();
    assert_eq!(contar(c, "SELECT desconto FROM pagamento WHERE id=?1", [&id]), 500);
}

#[test]
fn din14_cheque_vencido_uma_vez_em_atraso() {
    let l = loja();
    let c = &l.b.conn;
    caixa::abrir(c, A, &l.u, "Um", "0").unwrap();
    let v = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000709"));
    let hoje = crate::fiscal::hoje(c).unwrap();
    c.execute("UPDATE cheque SET bom_para=date(?1,'-1 day') WHERE venda_id=?2", [&hoje, &v]).unwrap();
    let f = financeiro::fluxo(c, "", "", 30).unwrap();
    assert_eq!(f.atrasado_receber, "300,00");
    assert!(f.previsto.is_empty());
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    let v2 = vender(&l, A, "1", vec![pg("cheque", "300")], Some("000711"));
    c.execute("UPDATE cheque SET bom_para=?1 WHERE venda_id=?2", [&hoje, &v2]).unwrap();
    let f = financeiro::fluxo(c, "", "", 30).unwrap();
    assert_eq!(f.atrasado_receber, "300,00");
    assert_eq!(f.previsto.iter().map(|d| (d.hoje, d.entradas.as_str())).collect::<Vec<_>>(), vec![(true, "300,00")]);
    cheques::depositar(c, A, &l.u, &ch, &l.banco).unwrap();
    assert_eq!(financeiro::fluxo(c, "", "", 30).unwrap().atrasado_receber, "0,00");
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
    let tela = include_str!("../../app/qml/CaixaResumo.qml");
    assert!(tela.contains("visible: coluna.r.desfeitasFora > 0"));
    assert!(tela.contains(
        "\"Desfeitas depois do fechamento ou em outro computador: \" + coluna.r.desfeitasFora + \". Esta gaveta não muda.\""
    ));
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
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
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
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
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
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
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
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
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
    f.acompanha = Some(false);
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
/// dele (R$ 300), não pelos de hoje (R$ 400). A ficha diz "Vencido" e a tela diz
/// que o preço é o deste orçamento (antes prometia conferir os de hoje, H14). O retrato virou regra definitiva.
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
    assert!(tela.contains("v?.vencido ? \"Vencido\""), "a ficha diz que venceu");
    // A regra vai ao abismo ao abrir o orçamento vencido e ao tocar em Vender (024/02b §8.2).
    assert!(tela.contains("O preço vale para o cliente e a quantidade deste orçamento."));
    assert!(!tela.contains("os preços de hoje serão conferidos"), "a promessa antiga (H14) saiu");
}

#[test]
fn din20_cancelar_reabre_orcamento_com_validade_e_precos_originais() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "5");
    let antes = vendas::ficha(c, &o).unwrap();
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    caixa::abrir(c, &l.b.dispositivo, &l.u, "Caixa 1", "0").unwrap();
    venda.pagamentos = vec![pg("pix", "300")];
    let v = vendas::concluir(c, &l.b.dispositivo, &l.u, &venda).unwrap();
    assert_eq!(vendas::ficha(c, &o).unwrap().situacao, "vendido");
    vendas::cancelar(c, &l.b.dispositivo, &l.u, &v, "Forma de pagamento").unwrap();
    let depois = vendas::ficha(c, &o).unwrap();
    assert_eq!(depois.situacao, "aberto");
    assert!(depois.vencido);
    assert_eq!((depois.validade, depois.total), (antes.validade, antes.total));
    let mut nova = vendas::orcamento_para_venda(c, &o).unwrap();
    assert_eq!(nova.itens[0].preco, "300,00");
    nova.pagamentos = vec![pg("dinheiro", "300")];
    vendas::concluir(c, &l.b.dispositivo, &l.u, &nova).unwrap();
    assert_eq!(vendas::ficha(c, &o).unwrap().situacao, "vendido");
}

#[test]
fn din20_reunir_cancelamentos_do_mesmo_orcamento_sem_rede() {
    for (inverter, ambos) in [(false, true), (true, true), (false, false), (true, false)] {
        let mut l = loja();
        let mut b = Banco::em_memoria().unwrap();
        let o = orcamento_vencido(&l, "");
        let antes = vendas::ficha(&l.b.conn, &o).unwrap();
        trocar(&mut l.b, &mut b);
        let vender_aqui = |db: &Banco, nome: &str| {
            caixa::abrir(&db.conn, &db.dispositivo, &l.u, nome, "0").unwrap();
            let mut v = vendas::orcamento_para_venda(&db.conn, &o).unwrap();
            v.pagamentos = vec![pg("pix", "300")];
            vendas::concluir(&db.conn, &db.dispositivo, &l.u, &v).unwrap()
        };
        let va = vender_aqui(&l.b, "Um");
        let vb = vender_aqui(&b, "Dois");
        if ambos {
            trocar(&mut l.b, &mut b);
        }
        vendas::cancelar(&l.b.conn, &l.b.dispositivo, &l.u, &va, "Trocar pagamento").unwrap();
        if ambos {
            vendas::cancelar(&b.conn, &b.dispositivo, &l.u, &vb, "Venda repetida").unwrap();
        }
        if inverter {
            trocar(&mut b, &mut l.b);
        } else {
            trocar(&mut l.b, &mut b);
        }
        for db in [&l.b, &b] {
            let depois = vendas::ficha(&db.conn, &o).unwrap();
            assert_eq!(depois.situacao, if ambos { "aberto" } else { "vendido" }, "inverter {inverter}, ambos {ambos}");
            assert_eq!((&depois.total, &depois.validade), (&antes.total, &antes.validade));
            if ambos {
                let nova = vendas::orcamento_para_venda(&db.conn, &o).unwrap();
                assert_eq!(nova.itens[0].preco, "300,00");
            }
        }
    }
}

#[test]
fn din20_orcamento_nao_reabre_enquanto_outra_venda_o_usa() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "");
    let mut venda = vendas::orcamento_para_venda(c, &o).unwrap();
    caixa::abrir(c, A, &l.u, "Caixa 1", "0").unwrap();
    venda.pagamentos = vec![pg("pix", "300")];
    let v = vendas::concluir(c, A, &l.u, &venda).unwrap();
    // Simular a segunda venda que veio de outro caixa após trabalho sem rede.
    let outra = vender(&l, A, "1", vec![pg("pix", "400")], None);
    c.execute("UPDATE venda SET orcamento_id=?1 WHERE id=?2", [&o, &outra]).unwrap();
    vendas::cancelar(c, A, &l.u, &v, "Venda repetida").unwrap();
    assert_eq!(vendas::ficha(c, &o).unwrap().situacao, "vendido");
    vendas::cancelar(c, A, &l.u, &outra, "Corrigir pagamento").unwrap();
    assert_eq!(vendas::ficha(c, &o).unwrap().situacao, "aberto");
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
    f.acompanha = Some(false);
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
    f.acompanha = Some(false);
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

/// B5 da revisão R6: com máximo de 100%, a garantia não protege nada (qualquer preço já passa), então o preço
/// do orçamento não é recusado para outro cliente nem acima da quantidade.
#[test]
fn d7_desconto_maximo_de_cem_por_cento_nada_a_recusar() {
    let l = loja();
    let c = &l.b.conn;
    let o = orcamento_vencido(&l, "100");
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
    assert_eq!(sug["diasDeVenda"], crate::reposicao::JANELA);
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
    // Desde a organização do PDF (30/12/2026), o resumo é uma peça só, para o caixa aberto e o fechado.
    let resumo = include_str!("../../app/qml/CaixaResumo.qml");
    assert!(resumo.contains("titulo: coluna.fechado ? \"Fechamento\" : \"Dinheiro na gaveta\""));
    assert!(
        resumo.contains("\"R$ \" + Tema.valor(coluna.fechado ? coluna.r.contado : coluna.r.esperado)"),
        "o esperado no resumo, sob o olho"
    );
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

fn preparar_conferencia_tel18(c: &rusqlite::Connection, peca: &str) -> Value {
    crate::config::gravar(c, "loja_uf", "SP").unwrap();
    c.execute(
        "INSERT INTO regra_st(id,uf,cest_inicio,vigente_de,com_st,descricao,origem)
         VALUES ('tel18','SP','9999911','2000-01-01',0,'Teste','rustinho')",
        [],
    )
    .unwrap();
    c.execute("UPDATE produto SET csosn='500',cest='9999911' WHERE id=?1", [peca]).unwrap();
    let conf = crate::fiscal::conferir(c, &crate::fiscal::hoje(c).unwrap()).unwrap();
    assert_eq!(conf.conflitos.len(), 1);
    let p = &conf.conflitos[0];
    assert_eq!(p.sugerido, "102");
    json!({"ids":[peca],"conferidos":[{"id":p.id,"cest":p.cest,"csosn":p.csosn,"sugerido":p.sugerido}]})
}

#[test]
fn tel18_mudanca_durante_autorizacao_nao_aplica_outro_lote() {
    let (mut s, _) = loja_com_bia();
    let c = &s.banco_para_teste().conn;
    let id = texto(c, "SELECT id FROM produto WHERE nome='Lâmpada H4'", []);
    let pedido = preparar_conferencia_tel18(c, &id);
    for (alterar, desfazer) in [("ativo=0", "ativo=1"), ("cest=''", "cest='9999911'"), ("csosn='102'", "csosn='500'")] {
        liberar(&mut s, "fiscal_automatico", &pedido);
        let c = &s.banco_para_teste().conn;
        c.execute(&format!("UPDATE produto SET {alterar} WHERE id=?1"), [&id]).unwrap();
        let antes = texto(c, "SELECT csosn FROM produto WHERE id=?1", [&id]);
        let r = chamar(&mut s, "fiscal_automatico", pedido.clone());
        assert_eq!(r["campo"], "conferidos", "{r}");
        let c = &s.banco_para_teste().conn;
        assert_eq!(texto(c, "SELECT csosn FROM produto WHERE id=?1", [&id]), antes);
        c.execute(&format!("UPDATE produto SET {desfazer} WHERE id=?1"), [&id]).unwrap();
    }
    let sem_conferencia = json!({"ids":[id]});
    liberar(&mut s, "fiscal_automatico", &sem_conferencia);
    assert_eq!(chamar(&mut s, "fiscal_automatico", sem_conferencia)["campo"], "conferidos");
    liberar(&mut s, "fiscal_automatico", &pedido);
    assert_eq!(ok(&mut s, "fiscal_automatico", pedido)["alteradas"], 1);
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
    // Com dois depósitos, a escolha é sempre do gerente, inclusive por chamada direta.
    s.banco_para_teste()
        .conn
        .execute(
            "INSERT INTO movimento_conta(id,conta_id,data,valor,tipo,origem_id,usuario_id,criado_em,dispositivo)
         SELECT 'segundo',conta_id,data,valor,tipo,origem_id,usuario_id,criado_em,'caixa-2'
           FROM movimento_conta WHERE tipo='deposito_cheque' AND origem_id=?1",
            [&depositado],
        )
        .unwrap();
    let p = ok(&mut s, "cheques_painel", json!({"conferirId":depositado}));
    let escolha = json!({"id":depositado,"manterUso":"segundo","versao":p["versao"],"confirmado":true});
    let rejeita = chamar(&mut s, "cheque_desfazer", escolha.clone());
    assert_eq!(rejeita["campo"], "gerente", "{rejeita}");
    assert_eq!(
        contar(
            &s.banco_para_teste().conn,
            "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND estornado_em IS NULL",
            [&depositado]
        ),
        2
    );
    liberar(&mut s, "cheque_desfazer", &escolha);
    ok(&mut s, "cheque_desfazer", escolha.clone());
    assert_eq!(chamar(&mut s, "cheque_desfazer", escolha)["campo"], "gerente");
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
    let pedido = preparar_conferencia_tel18(c, &peca);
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
    for (tela, destino, comando) in [
        (include_str!("../../app/qml/TelaPessoa.qml"), "ServicosDaTela", "pessoa_salvar"),
        (include_str!("../../app/qml/EscolherUnidade.qml"), "ServicosDaTela", "unidade_salvar"),
        (include_str!("../../app/qml/TelaFiscal.qml"), "ServicosDaTela", "fiscal_automatico"),
    ] {
        assert!(tela.contains(&format!("{destino}.chamarGerente(\"{comando}\",")), "{comando}");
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
        let motivo = if campo == "comissao" { "senha de um gerente" } else { "desconto máximo ou a comissão" };
        so_o_gerente(&chamar(&mut s, "produto_salvar", f.clone()), motivo);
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
    so_o_gerente(&chamar(&mut s, "produto_salvar", f), "senha de um gerente");
    // Sem preço manual, a peça nova continua livre. Comissão exige o gerente.
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Palheta");
    f["precoAberto"] = json!(true);
    let mut com_comissao = f.clone();
    com_comissao["comissao"] = json!("5");
    so_o_gerente(&chamar(&mut s, "produto_salvar", com_comissao), "senha de um gerente");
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
/// para descontar, fechar leva o saldo adiante. Com uma venda no período, desconta dela. Desfeito o fechamento de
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
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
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
    assert!(comissoes::fechar(c, d, &l.u, &l.u, &ontem, &ontem, "").unwrap().is_empty());
    let negativo = outubro().fechamentos.into_iter().find(|f| f.valor == "-15,00").unwrap();
    assert!(negativo.conta_pagar_id.is_empty());
    comissoes::reabrir(c, d, &l.u, &negativo.id).unwrap();
    // Com uma venda no mesmo dia (R$ 15,00 de comissão), o desconto sai dela.
    let v2 = vender(&l, d, "1", vec![pg("pix", "300")], None);
    c.execute("UPDATE venda SET criado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-1 day') WHERE id = ?1", [&v2])
        .unwrap();
    assert_eq!(dia().0, "0,00");
    // Desfeito o fechamento de outubro, a devolução volta para outubro (e sai do dia dela).
    let f = outubro().fechamentos.into_iter().find(|f| !f.cancelado).unwrap().id;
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
                itens: vec![devolucoes::ItemEntrada {
                    venda_item_id: item,
                    quantidade: "1".into(),
                    defeito: false,
                    ..Default::default()
                }],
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

fn resumo_comissao(l: &Loja, mes: &str) -> (i64, i64) {
    let r = comissoes::relatorio(&l.b.conn, &format!("01/{mes}/2026"), &format!("28/{mes}/2026")).unwrap();
    let v = r.vendedores.iter().find(|v| v.usuario_id == l.u).expect("vendedor com acerto");
    (v.v_vendido, v.v_comissao)
}

fn fechar_comissao_teste(l: &Loja, mes: &str, seguinte: &str) -> String {
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let de = format!("01/{mes}/2026");
    let ate = format!("28/{mes}/2026");
    let conta = comissoes::fechar(c, d, &l.u, &l.u, &de, &ate, "").unwrap();
    c.execute(
        "UPDATE comissao_fechamento SET criado_em = ?1 WHERE conta_pagar_id = ?2",
        rusqlite::params![format!("2026-{seguinte}-01T12:00:00Z"), conta],
    )
    .unwrap();
    c.query_row("SELECT id FROM comissao_fechamento WHERE conta_pagar_id = ?1", [conta], |r| r.get(0)).unwrap()
}

fn venda_comissao_teste(l: &Loja, mes: &str) -> String {
    let id = vender(l, &l.b.dispositivo, "2", vec![pg("pix", "600")], None);
    l.b.conn
        .execute(
            "UPDATE venda SET criado_em = ?1 WHERE id = ?2",
            rusqlite::params![format!("2026-{mes}-10T15:00:00Z"), id],
        )
        .unwrap();
    id
}

#[test]
fn din12_dois_fechamentos_da_mesma_comissao_avisam_sem_expor_a_equipe() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let outra = usuarios::criar(c, d, "Outra pessoa", "87654321", true).unwrap().id;
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Primeiro", "100").unwrap();
    venda_comissao_teste(&l, "07");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        comissoes::fechar(&db.conn, &db.dispositivo, &l.u, &l.u, "01/07/2026", "28/07/2026", "01/08/2026").unwrap();
        assert!(avisos_da_troca(&db.conn, "comissao_sobreposta").is_empty());
    }
    trocar(&mut l.b, &mut b);
    let id = texto(&l.b.conn, "SELECT MIN(id) FROM comissao_fechamento", []);
    let principal = usuarios::criar(&l.b.conn, &l.b.dispositivo, "Principal", "12344321", true).unwrap().id;
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        let c = &db.conn;
        // O protocolo de usuários materializa os vínculos localmente em cada caixa.
        c.execute("INSERT INTO usuario_vinculo(anterior,principal) VALUES(?1,?2)", [&l.u, &principal]).unwrap();
        assert_eq!(contar(c, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL", []), 2);
        let avisos = avisos_da_troca(c, "comissao_sobreposta");
        assert_eq!(avisos.len(), 1, "precisa avisar antes de pagar duas vezes");
        assert!(
            avisos[0].contains("30,00") && avisos[0].contains("01/07/2026") && avisos[0].contains("Financeiro"),
            "{}",
            avisos[0]
        );
        for (usuario, quantos) in [(&outra, 0), (&l.u, 1), (&principal, 1)] {
            let lista = crate::sync::conflitos_para(c, Some(usuario.as_str())).unwrap();
            assert_eq!(lista.iter().filter(|a| a.tipo == "comissao_sobreposta").count(), quantos);
        }
        for fim in ["MIN", "MAX"] {
            let conta = texto(c, &format!("SELECT {fim}(conta_pagar_id) FROM comissao_fechamento"), []);
            let e = pagar::PagamentoEntrada {
                conta_id: conta,
                forma: "pix".into(),
                origem: l.banco.clone(),
                ..Default::default()
            };
            let erro = pagar::pagar(c, &db.dispositivo, &l.u, &e).unwrap_err().to_string();
            assert!(erro.contains("dois fechamentos"), "{erro}");
        }
        assert_eq!(contar(c, "SELECT COUNT(*) FROM pagamento", []), 0);
    }
    comissoes::reabrir(&b.conn, &b.dispositivo, &l.u, &id).unwrap();
    trocar(&mut b, &mut l.b);
    for db in [&l.b, &b] {
        assert!(avisos_da_troca(&db.conn, "comissao_sobreposta").is_empty());
    }
    let conta = texto(&l.b.conn, "SELECT conta_pagar_id FROM comissao_fechamento WHERE cancelado_em IS NULL", []);
    let e =
        pagar::PagamentoEntrada { conta_id: conta, forma: "pix".into(), origem: l.banco.clone(), ..Default::default() };
    pagar::pagar(&l.b.conn, &l.b.dispositivo, &l.u, &e).unwrap();
}

#[test]
fn din12_dois_fechamentos_ja_pagos_pedem_estorno_antes_de_reabrir() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Primeiro", "100").unwrap();
    venda_comissao_teste(&l, "07");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    for (db, ate) in [(&l.b, "28/07/2026"), (&b, "31/07/2026")] {
        let conta = comissoes::fechar(&db.conn, &db.dispositivo, &l.u, &l.u, "01/07/2026", ate, "01/08/2026").unwrap();
        let e = pagar::PagamentoEntrada {
            conta_id: conta,
            origem: l.banco.clone(),
            forma: "pix".into(),
            ..Default::default()
        };
        pagar::pagar(&db.conn, &db.dispositivo, &l.u, &e).unwrap();
    }
    trocar(&mut b, &mut l.b);
    let id = texto(&b.conn, "SELECT id FROM comissao_fechamento WHERE ate='2026-07-31'", []);
    let pagamento = texto(
        &b.conn,
        "SELECT p.id FROM pagamento p JOIN comissao_fechamento f ON f.conta_pagar_id=p.conta_pagar_id WHERE f.id=?1",
        [&id],
    );
    for db in [&l.b, &b] {
        let avisos = avisos_da_troca(&db.conn, "comissao_sobreposta");
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("A pagar") && avisos[0].contains("estorn"), "{}", avisos[0]);
        assert_eq!(financeiro::saldo(&db.conn, &l.banco, "2100-01-01").unwrap(), 94000);
        assert!(comissoes::reabrir(&db.conn, &db.dispositivo, &l.u, &id).is_err());
    }
    pagar::estornar(&b.conn, &b.dispositivo, &l.u, &pagamento, "Conferido").unwrap();
    comissoes::reabrir(&b.conn, &b.dispositivo, &l.u, &id).unwrap();
    trocar(&mut b, &mut l.b);
    for db in [&l.b, &b] {
        assert!(avisos_da_troca(&db.conn, "comissao_sobreposta").is_empty());
        assert_eq!(financeiro::saldo(&db.conn, &l.banco, "2100-01-01").unwrap(), 97000);
        assert_eq!(contar(&db.conn, "SELECT COUNT(*) FROM pagamento WHERE estornado_em IS NULL", []), 1);
    }
}

#[test]
fn din12_comissao_paga_duas_vezes_compensada_no_terceiro_caixa() {
    conferir_compensacao_de_comissao(AcertoComissao::Terceiro);
}

#[test]
fn din12_mesma_compensacao_de_comissao_em_duas_gavetas() {
    conferir_compensacao_de_comissao(AcertoComissao::Duas);
}

#[test]
fn din12_gerente_aponta_a_gaveta_que_recebeu_o_estorno() {
    conferir_compensacao_de_comissao(AcertoComissao::ManterSegunda);
}

#[test]
fn din12_caixa_com_consulta_e_autorizacao_da_gaveta() {
    conferir_compensacao_de_comissao(AcertoComissao::CaixaAutorizado);
}

#[test]
fn din12_gaveta_sessao_encerrada_depois_do_acerto_proprio() {
    conferir_compensacao_de_comissao(AcertoComissao::DesativadoAposAcerto);
}

#[test]
fn din12_entrada_em_duas_contas_gerais_identifica_origem() {
    conferir_compensacao_de_comissao(AcertoComissao::DoisGerais);
}

#[test]
fn din12_entrada_em_gaveta_e_caixa_geral() {
    conferir_compensacao_de_comissao(AcertoComissao::Mista);
}

#[test]
fn din12_entrada_mesma_escolha_sem_rede() {
    conferir_compensacao_de_comissao(AcertoComissao::Mesma);
}

#[test]
fn din12_entrada_escolhas_incompativeis_sem_rede() {
    conferir_compensacao_de_comissao(AcertoComissao::Opostas);
}

#[test]
fn din12_previa_com_desconto_e_suprimento_na_terceira_gaveta() {
    conferir_compensacao_de_comissao(AcertoComissao::Desconto);
}

#[test]
fn din12_previa_com_juros_muda_quando_a_gaveta_fecha() {
    conferir_compensacao_de_comissao(AcertoComissao::Geral);
}

#[test]
fn din12_compensacao_fora_da_gaveta_unica_indica_onde_fazer() {
    conferir_compensacao_de_comissao(AcertoComissao::Unica);
}

#[test]
fn din12_sigilo_da_compensacao_na_auditoria_dos_tres_caixas() {
    conferir_compensacao_de_comissao(AcertoComissao::Historico);
}

#[derive(PartialEq)]
enum AcertoComissao {
    Terceiro,
    Duas,
    ManterSegunda,
    CaixaAutorizado,
    DesativadoAposAcerto,
    DoisGerais,
    Mista,
    Mesma,
    Opostas,
    Desconto,
    Geral,
    Historico,
    Unica,
}

fn conferir_compensacao_de_comissao(caso: AcertoComissao) {
    let duas = matches!(
        caso,
        AcertoComissao::Duas
            | AcertoComissao::ManterSegunda
            | AcertoComissao::CaixaAutorizado
            | AcertoComissao::DesativadoAposAcerto
            | AcertoComissao::DoisGerais
            | AcertoComissao::Mista
            | AcertoComissao::Mesma
            | AcertoComissao::Opostas
    );
    let geral = caso == AcertoComissao::Geral;
    let (desconto, juros, liquido) = match caso {
        AcertoComissao::Desconto => ("5", "", 2500),
        AcertoComissao::Geral => ("", "2", 3200),
        _ => ("", "", 3000),
    };
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    let outra = usuarios::criar(c, d, "Outra pessoa", "87654321", true).unwrap().id;
    if caso == AcertoComissao::DesativadoAposAcerto {
        c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&outra]).unwrap();
    }
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    let primeiro = caixa::abrir(c, d, &l.u, "Primeiro", "100").unwrap();
    venda_comissao_teste(&l, "07");
    let fechamento = fechar_comissao_teste(&l, "07", "08");
    let conta = texto(c, "SELECT conta_pagar_id FROM comissao_fechamento WHERE id=?1", [&fechamento]);
    let mut outro = |nome: &str| {
        let mut b = Banco::em_memoria().unwrap();
        trocar(&mut l.b, &mut b);
        let id = caixa::abrir(&b.conn, &b.dispositivo, &l.u, nome, "100").unwrap();
        (crate::Servico::com_banco_para_teste(b), id)
    };
    let (mut b, segundo) = outro("Segundo");
    let (mut c, terceiro) = outro("Terceiro");
    let mut a = crate::Servico::com_banco_para_teste(l.b);
    for s in [&mut a, &mut b, &mut c] {
        ok(s, "entrar", json!({"id":l.u,"senha":"12345678"}));
    }
    for s in [&mut a, &mut b] {
        ok(
            s,
            "pagar_pagar",
            json!({"contaId":conta,"forma":"dinheiro","origem":"gaveta","desconto":desconto,"juros":juros}),
        );
    }
    let reunir = |a: &mut crate::Servico, b: &mut crate::Servico, c: &mut crate::Servico| {
        trocar(a.banco_para_teste(), c.banco_para_teste());
        trocar(b.banco_para_teste(), c.banco_para_teste());
        trocar(a.banco_para_teste(), b.banco_para_teste());
    };
    let propostas = |s: &mut crate::Servico| {
        crate::sync::verificar_depois(&s.banco_para_teste().conn).unwrap();
        ok(s, "conflitos_listar", json!({}))
            .as_array()
            .unwrap()
            .iter()
            .filter(|k| k["tipo"] == "pago_a_mais" && k["resolvido"].as_str().unwrap_or("").is_empty())
            .cloned()
            .collect::<Vec<Value>>()
    };
    reunir(&mut a, &mut b, &mut c);
    if caso == AcertoComissao::Unica {
        let gaveta = a.banco_para_teste().dispositivo.clone();
        let segundo_disp = b.banco_para_teste().dispositivo.clone();
        let terceiro_disp = c.banco_para_teste().dispositivo.clone();
        let db = c.banco_para_teste();
        caixa::fechar(&db.conn, &db.dispositivo, &l.u, "100", "").unwrap();
        let antiga = propostas(&mut c).remove(0);
        assert!(antiga["compensacao"].as_str().unwrap().contains("Caixa geral"));
        let db = a.banco_para_teste();
        // A troca em memória não faz a apresentação com a versão dos pares.
        for (disp, nome) in [(segundo_disp, "Segundo"), (terceiro_disp, "Terceiro")] {
            db.conn
                .execute(
                    "INSERT INTO sync_par(dispositivo,nome,esquema,compativel_em) VALUES(?1,?2,?3,datetime('now'))
                 ON CONFLICT(dispositivo) DO UPDATE SET esquema=excluded.esquema,compativel_em=excluded.compativel_em",
                    params![disp, nome, crate::dados::estrutura::versao_da_estrutura() as i64],
                )
                .unwrap();
        }
        caixa::salvar_gaveta(&db.conn, &db.dispositivo, &l.u, &gaveta).unwrap();
        reunir(&mut a, &mut b, &mut c);
        let atual = propostas(&mut c).remove(0);
        assert_eq!(atual["compensacao"], "", "este computador não pode receber o dinheiro");
        assert!(atual["texto"].as_str().unwrap().contains("Primeiro"), "{}", atual["texto"]);
        let r = chamar(
            &mut c,
            "conflito_compensar",
            json!({"id":antiga["id"],"operacao":antiga["compensacaoOperacao"],"versao":antiga["versao"]}),
        );
        assert_eq!(r["ok"], false);
        assert_eq!(
            contar(&c.banco_para_teste().conn, "SELECT COUNT(*) FROM pagamento WHERE estornado_em IS NOT NULL", []),
            0
        );
        let correta = propostas(&mut a).remove(0);
        assert!(correta["compensacao"].as_str().unwrap().contains("Primeiro"));
        ok(
            &mut a,
            "conflito_compensar",
            json!({"id":correta["id"],"operacao":correta["compensacaoOperacao"],"versao":correta["versao"]}),
        );
        reunir(&mut a, &mut b, &mut c);
        reunir(&mut a, &mut b, &mut c);
        for s in [&mut a, &mut b, &mut c] {
            assert!(propostas(s).is_empty());
            let db = &s.banco_para_teste().conn;
            assert_eq!(caixa::resumo(db, &primeiro).unwrap().esperado_dinheiro, 10000);
            assert_eq!(caixa::resumo(db, &segundo).unwrap().esperado_dinheiro, 7000);
            assert_eq!(caixa::resumo(db, &terceiro).unwrap().esperado_dinheiro, 10000);
            assert_eq!(
                contar(
                    db,
                    "SELECT COUNT(*) FROM entrada_estorno_pagamento WHERE destino='Primeiro' AND valor=3000",
                    []
                ),
                1
            );
            assert_eq!(contar(db, "SELECT COUNT(*) FROM entrada_estorno_pagamento", []), 1);
        }
        return;
    }
    if geral {
        let antiga = propostas(&mut c).remove(0);
        let db = c.banco_para_teste();
        caixa::fechar(&db.conn, &db.dispositivo, &l.u, "100", "").unwrap();
        let r = chamar(
            &mut c,
            "conflito_compensar",
            json!({"id":antiga["id"],"operacao":antiga["compensacaoOperacao"],"versao":antiga["versao"]}),
        );
        assert_eq!(r["campo"], "versao", "a gaveta fechou depois da prévia");
        assert_eq!(
            contar(&c.banco_para_teste().conn, "SELECT COUNT(*) FROM pagamento WHERE estornado_em IS NOT NULL", []),
            0
        );
    }
    let corrigir = |s: &mut crate::Servico| {
        let lista = propostas(s);
        assert_eq!(lista.len(), 1);
        let k = &lista[0];
        let op = k["compensacaoOperacao"].as_str().unwrap();
        assert!(!op.is_empty());
        if caso == AcertoComissao::Desconto || geral {
            let previa = k["compensacao"].as_str().unwrap();
            let destino = if geral { "Caixa geral" } else { "Terceiro" };
            assert!(
                previa.contains(&crate::numeros::escrever_dinheiro(liquido)) && previa.contains(destino),
                "{previa}"
            );
        }
        ok(s, "conflito_compensar", json!({"id":k["id"],"operacao":op,"versao":k["versao"]}));
        op.to_owned()
    };
    if duas {
        if matches!(caso, AcertoComissao::DoisGerais | AcertoComissao::Mista) {
            for s in [&mut a, &mut b].into_iter().take(if caso == AcertoComissao::Mista { 1 } else { 2 }) {
                let db = s.banco_para_teste();
                caixa::fechar(&db.conn, &db.dispositivo, &l.u, "70", "").unwrap();
            }
        }
        assert_eq!(corrigir(&mut a), corrigir(&mut b));
    } else {
        corrigir(&mut c);
    }
    reunir(&mut a, &mut b, &mut c);
    reunir(&mut a, &mut b, &mut c);
    if duas && caso != AcertoComissao::Duas {
        let aviso = |s: &mut crate::Servico| {
            crate::sync::verificar_depois(&s.banco_para_teste().conn).unwrap();
            ok(s, "conflitos_listar", json!({}))
                .as_array()
                .unwrap()
                .iter()
                .find(|k| k["tipo"] == "estorno_pagamento_repetido" && k["resolvido"] == "")
                .cloned()
        };
        let mut k = aviso(&mut c).unwrap();
        assert_eq!(k["pedeSenha"], false, "o gerente já está conectado");
        let opcoes = k["entradasEstorno"].as_array().expect("o gerente precisa escolher a gaveta");
        assert_eq!(opcoes.len(), 2);
        let decidir = |s: &mut crate::Servico, escolha: &str| {
            let aviso = aviso(s).unwrap();
            let e = aviso["entradasEstorno"].as_array().unwrap().iter().find(|x| x["destino"] == escolha).unwrap();
            ok(
                s,
                "conflito_compensar",
                json!({"id":aviso["id"],"operacao":e["id"],"versao":e["versao"],"confirmado":true}),
            );
        };
        if matches!(caso, AcertoComissao::DoisGerais | AcertoComissao::Mista) {
            if caso == AcertoComissao::DoisGerais {
                for e in opcoes {
                    let destino = e["destino"].as_str().unwrap();
                    assert!(
                        destino.contains("Primeiro") || destino.contains("Segundo"),
                        "sem identificação de origem: {destino}"
                    );
                }
                decidir(&mut c, opcoes[0]["destino"].as_str().unwrap());
            } else {
                decidir(&mut c, "Segundo");
            }
            reunir(&mut a, &mut b, &mut c);
            reunir(&mut a, &mut b, &mut c);
            for s in [&mut a, &mut b, &mut c] {
                assert!(aviso(s).is_none());
                let db = &s.banco_para_teste().conn;
                let esperado = if caso == AcertoComissao::Mista { 0 } else { 3000 };
                let x = financeiro::extrato(db, "caixa-geral", 20).unwrap();
                assert_eq!(x.conta.v_saldo, esperado);
                assert_eq!(x.linhas.iter().filter(|l| l.origem == "acerto" && !l.estornavel).count(), 1);
                assert_eq!(caixa::resumo(db, &primeiro).unwrap().esperado_dinheiro, 7000);
                assert_eq!(caixa::resumo(db, &segundo).unwrap().esperado_dinheiro, 10000 - esperado);
            }
            return;
        }
        if matches!(caso, AcertoComissao::Mesma | AcertoComissao::Opostas) {
            decidir(&mut a, "Segundo");
            decidir(&mut b, if caso == AcertoComissao::Mesma { "Segundo" } else { "Primeiro" });
            reunir(&mut b, &mut a, &mut c);
            reunir(&mut a, &mut b, &mut c);
            if caso == AcertoComissao::Opostas {
                for s in [&mut a, &mut b, &mut c] {
                    assert!(aviso(s).is_some());
                    let db = &s.banco_para_teste().conn;
                    assert_eq!(contar(db, "SELECT COUNT(*) FROM saida_estorno_repetido", []), 0);
                }
                decidir(&mut c, "Segundo");
                reunir(&mut a, &mut b, &mut c);
            }
            for s in [&mut a, &mut b, &mut c] {
                assert!(aviso(s).is_none());
                let db = &s.banco_para_teste().conn;
                assert_eq!(caixa::resumo(db, &primeiro).unwrap().esperado_dinheiro, 7000);
                assert_eq!(caixa::resumo(db, &segundo).unwrap().esperado_dinheiro, 10000);
                assert_eq!(contar(db, "SELECT COUNT(*) FROM saida_estorno_repetido", []), 1);
            }
            return;
        }
        let manter = opcoes.iter().find(|x| x["destino"] == "Segundo").unwrap();
        assert!(manter["estornar"].as_str().unwrap().contains("Primeiro"));
        assert!(manter["estornar"].as_str().unwrap().contains("30,00"));
        let pedido = json!({"id":k["id"],"operacao":manter["id"],"versao":manter["versao"],"confirmado":true});
        for (campo, errado) in
            [("confirmado", json!(false)), ("operacao", json!("qualquer")), ("versao", json!("antiga"))]
        {
            let mut p = pedido.clone();
            p[campo] = errado;
            assert_eq!(chamar(&mut c, "conflito_compensar", p)["ok"], false);
        }
        let caixa = {
            let db = c.banco_para_teste();
            usuarios::criar(&db.conn, &db.dispositivo, "Caixa de prova", "32781356", true).unwrap().id
        };
        ok(&mut c, "entrar", json!({"id":caixa,"senha":"32781356"}));
        assert!(aviso(&mut c).is_none());
        assert_eq!(chamar(&mut c, "conflito_compensar", pedido.clone())["ok"], false);
        if caso == AcertoComissao::CaixaAutorizado {
            ok(&mut c, "gerente_liberar", json!({"acao":"historico_comissoes","senha":"12345678"}));
            // Ver a comissão não autoriza o caixa a estornar a entrada.
            k["pedeSenha"] = json!(true);
            assert_eq!(aviso(&mut c).unwrap(), k);
            assert_eq!(chamar(&mut c, "conflito_compensar", pedido.clone())["ok"], false);
            ok(&mut c, "gerente_liberar", json!({"comando":"conflito_compensar","dados":pedido,"senha":"12345678"}));
        } else {
            ok(&mut c, "entrar", json!({"id":l.u,"senha":"12345678"}));
        }
        assert_eq!(aviso(&mut c).unwrap(), k);
        if caso == AcertoComissao::DesativadoAposAcerto {
            let db = &c.banco_para_teste().conn;
            db.execute(
                "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
                 VALUES ('pessoa','cadastro','{}','{}','local','2026-05-31','resumo')",
                [],
            )
            .unwrap();
            crate::api::ANTES_DE_RELER_CONFLITOS.with(|f| {
                f.set(Some(|db| {
                    assert!(db.is_autocommit());
                    assert_eq!(
                        db.execute(
                            "UPDATE usuario SET ativo=0 WHERE id IN (SELECT usuario_id FROM comissao_fechamento)",
                            []
                        )
                        .unwrap(),
                        1
                    );
                }))
            });
            let r = chamar(&mut c, "conflito_compensar", pedido);
            assert!(crate::api::ANTES_DE_RELER_CONFLITOS.with(|f| f.take()).is_none());
            let db = &c.banco_para_teste().conn;
            assert_eq!(caixa::resumo(db, &primeiro).unwrap().esperado_dinheiro, 7000);
            assert_eq!(caixa::resumo(db, &segundo).unwrap().esperado_dinheiro, 10000);
            assert_eq!(r["ok"], true);
            assert_eq!(r["dados"].as_array().unwrap().len(), 0);
            assert_eq!(chamar(&mut c, "conflitos_listar", json!({}))["campo"], "sessao");
            return;
        }
        ok(&mut c, "conflito_compensar", pedido.clone());
        assert_eq!(chamar(&mut c, "conflito_compensar", pedido)["ok"], false);
        reunir(&mut a, &mut b, &mut c);
        reunir(&mut a, &mut b, &mut c);
        for s in [&mut a, &mut b, &mut c] {
            assert!(aviso(s).is_none());
            let db = &s.banco_para_teste().conn;
            for (sessao, valor) in [(&primeiro, 7000), (&segundo, 10000), (&terceiro, 10000)] {
                assert_eq!(caixa::resumo(db, sessao).unwrap().esperado_dinheiro, valor);
            }
            assert_eq!(contar(db, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [&conta]), 3000);
            assert_eq!(contar(db, "SELECT COUNT(*) FROM pagamento WHERE conta_pagar_id=?1", [&conta]), 2);
        }
        return;
    }
    for s in [&mut a, &mut b, &mut c] {
        assert!(propostas(s).is_empty());
        let db = &s.banco_para_teste().conn;
        assert_eq!(
            contar(db, "SELECT COUNT(*) FROM pagamento WHERE conta_pagar_id=?1 AND estornado_em IS NULL", [&conta]),
            1
        );
        assert_eq!(
            contar(db, "SELECT COUNT(*) FROM pagamento WHERE conta_pagar_id=?1 AND estornado_em IS NOT NULL", [&conta]),
            1
        );
        assert_eq!(contar(db, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [&conta]), 3000);
        let total = [&primeiro, &segundo, &terceiro]
            .iter()
            .map(|id| caixa::resumo(db, id).unwrap().esperado_dinheiro)
            .sum::<i64>();
        let avisos = avisos_da_troca(db, "estorno_pagamento_repetido");
        if duas {
            assert_eq!(avisos.len(), 1, "as duas entradas precisam de conferência");
            for trecho in ["Primeiro", "Segundo", "30,00"] {
                assert!(avisos[0].contains(trecho), "{}", avisos[0]);
            }
            assert!(!avisos[0].contains("Terceiro"));
            db.execute("INSERT INTO usuario_vinculo(anterior,principal) VALUES(?1,?2)", [&l.u, &outra]).unwrap();
            for (usuario, esperada) in [(l.u.as_str(), 1), ("outro", 0), (outra.as_str(), 1)] {
                let lista = crate::sync::conflitos_para(db, Some(usuario)).unwrap();
                assert_eq!(lista.iter().filter(|a| a.tipo == "estorno_pagamento_repetido").count(), esperada);
            }
            assert_eq!(total, 30000, "nenhuma gaveta pode ser escolhida sem a conferência do gerente");
        } else {
            assert!(avisos.is_empty());
            let reposicao = if geral { 0 } else { liquido };
            assert_eq!(total, 30000 - 2 * liquido + reposicao);
            for id in [&primeiro, &segundo] {
                assert_eq!(caixa::resumo(db, id).unwrap().esperado_dinheiro, 10000 - liquido);
            }
            assert_eq!(caixa::resumo(db, &terceiro).unwrap().esperado_dinheiro, 10000 + reposicao);
            assert_eq!(
                contar(
                    db,
                    "SELECT COALESCE(SUM(m.valor),0) FROM caixa_movimento m JOIN pagamento p ON p.id=m.origem_id
                  WHERE m.sessao_id=?1 AND m.origem_tipo='pagamento_estornado' AND p.estornado_em IS NOT NULL",
                    [&terceiro]
                ),
                reposicao
            );
            assert_eq!(contar(db,"SELECT COALESCE(SUM(m.valor),0) FROM movimento_conta m JOIN pagamento p ON p.id=m.origem_id
                  WHERE m.conta_id='caixa-geral' AND m.origem_tipo='pagamento_estornado' AND p.estornado_em IS NOT NULL",[]),liquido-reposicao);
        }
        if caso == AcertoComissao::Historico {
            let visivel = |s: &mut crate::Servico| {
                ok(s, "auditoria_listar", json!({})).to_string().contains("Estornar o pagamento")
            };
            assert!(visivel(s), "o gerente precisa do histórico integral");
            ok(s, "entrar", json!({"id":outra,"senha":"87654321"}));
            ok(s, "gerente_liberar", json!({"acao":"simultaneidade","senha":"12345678"}));
            assert!(!visivel(s), "a consulta da simultaneidade expôs a comissão de outra pessoa");
            ok(s, "gerente_liberar", json!({"acao":"historico_comissoes","senha":"12345678"}));
            assert!(visivel(s), "a consulta da equipe deve mostrar o acerto");
        }
    }
}

#[test]
fn din12_comissao_desfeita_impede_pagamento_em_lote_incompleto() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    venda_comissao_teste(&l, "07");
    let id = fechar_comissao_teste(&l, "07", "08");
    let conta = texto(c, "SELECT conta_pagar_id FROM comissao_fechamento WHERE id=?1", [&id]);
    c.execute("UPDATE comissao_fechamento SET cancelado_em=?2 WHERE id=?1", params![id, crate::tempo::agora()])
        .unwrap();
    let e = pagar::PagamentoEntrada {
        conta_id: conta.clone(),
        forma: "pix".into(),
        origem: l.banco.clone(),
        ..Default::default()
    };
    let erro = pagar::pagar(c, d, &l.u, &e).expect_err("não pagar um fechamento já desfeito");
    assert!(erro.to_string().contains("comissão"), "{erro}");
    assert_eq!(contar(c, "SELECT COUNT(*) FROM pagamento WHERE conta_pagar_id=?1", [&conta]), 0);
}

#[test]
fn din12_comissao_desfeita_prevalece_sobre_edicao_sem_rede() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    venda_comissao_teste(&l, "07");
    let id = fechar_comissao_teste(&l, "07", "08");
    let conta = texto(c, "SELECT conta_pagar_id FROM comissao_fechamento WHERE id=?1", [&id]);
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    comissoes::reabrir(&l.b.conn, &l.b.dispositivo, &l.u, &id).unwrap();
    for data in ["01/03/2027", "02/03/2027"] {
        pagar::alterar(
            &b.conn,
            &b.dispositivo,
            &l.u,
            &pagar::AlteracaoEntrada {
                id: conta.clone(),
                descricao: "Acerto da comissão".into(),
                categoria_id: "cat-comissoes".into(),
                valor: "30".into(),
                vencimento: data.into(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        let c = &db.conn;
        assert_eq!(contar(c, "SELECT cancelado_em IS NOT NULL FROM comissao_fechamento WHERE id=?1", [&id]), 1);
        assert_eq!(
            contar(c, "SELECT cancelado_em IS NOT NULL FROM conta_pagar WHERE id=?1", [&conta]),
            1,
            "a edição reativou a dívida"
        );
        let e = pagar::PagamentoEntrada {
            conta_id: conta.clone(),
            forma: "pix".into(),
            origem: l.banco.clone(),
            ..Default::default()
        };
        assert!(pagar::pagar(c, &db.dispositivo, &l.u, &e).is_err());
    }
}

#[test]
fn din12_comissao_e_conta_chegam_as_duas_em_qualquer_ordem() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    venda_comissao_teste(&l, "07");
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    let mut a = crate::Servico::com_banco_para_teste(l.b);
    ok(&mut a, "entrar", json!({"id":l.u,"senha":"12345678"}));
    trocar(a.banco_para_teste(), &mut b);
    for fechar in [true, false] {
        let antes = contar(&a.banco_para_teste().conn, "SELECT MAX(seq) FROM alteracao", []);
        if fechar {
            ok(
                &mut a,
                "comissao_fechar",
                json!({"usuarioId":l.u,"de":"01/07/2026","ate":"28/07/2026","vencimento":"01/08/2026"}),
            );
        } else {
            let id = texto(&b.conn, "SELECT id FROM comissao_fechamento", []);
            ok(&mut a, "comissao_reabrir", json!({"id":id}));
        }
        let (mut lista, mais) = crate::sync::alteracoes_desde(&a.banco_para_teste().conn, antes, 100).unwrap();
        assert!(!mais);
        lista.sort_by_key(|r| if fechar { r.tabela != "conta_pagar" } else { r.tabela != "comissao_fechamento" });
        for alt in &lista {
            crate::sync::aplicar(&mut b.conn, std::slice::from_ref(alt)).unwrap();
        }
        let f = contar(&b.conn, "SELECT COUNT(*) FROM comissao_fechamento WHERE cancelado_em IS NULL", []);
        let p = contar(
            &b.conn,
            "SELECT COUNT(*) FROM conta_pagar WHERE cancelado_em IS NULL AND categoria_id='cat-comissoes'",
            [],
        );
        assert_eq!((f, p), (i64::from(fechar), i64::from(fechar)), "a conta e o fechamento precisam coincidir");
    }
}

#[test]
fn din12_centavo_do_fechamento_volta_ao_cancelar_em_meses_distintos() {
    provar_centavo_entre_periodos(false, false);
}

#[test]
fn din04_centavo_do_fechamento_volta_ao_desfazer_em_meses_distintos() {
    provar_centavo_entre_periodos(true, false);
}

#[test]
fn din04_desfazer_a_segunda_ja_descontada_ao_fechar() {
    provar_centavo_entre_periodos(true, true);
}

fn provar_centavo_entre_periodos(desfazer: bool, antes: bool) {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let mut ficha = produtos::ficha_nova(c).unwrap();
    ficha.nome = "Peça para rateio".into();
    ficha.custo = "5,54".into();
    ficha.estoque_inicial = "2".into();
    let peca = produtos::salvar(c, d, &l.u, &ficha).unwrap();
    let mut vendas = Vec::new();
    for dia in ["10", "11"] {
        let v = vendas::concluir(
            c,
            d,
            &l.u,
            &VendaEntrada {
                itens: vec![ItemEntrada { produto_id: peca.clone(), quantidade: "1".into(), ..Default::default() }],
                tabela: 1,
                cliente_id: l.cliente.clone(),
                pagamentos: vec![pg("pix", "11,08")],
                ..Default::default()
            },
        )
        .unwrap();
        c.execute("UPDATE venda SET criado_em=?1 WHERE id=?2", params![format!("2026-07-{dia}T12:00:00Z"), v]).unwrap();
        vendas.push(v);
    }
    let devolver = |v: &String| {
        let item = devolucoes::da_venda(c, v).unwrap().itens[0].venda_item_id.clone();
        devolucoes::devolver(
            c,
            d,
            &l.u,
            &devolucoes::Entrada {
                venda_id: v.clone(),
                itens: vec![devolucoes::ItemEntrada {
                    venda_item_id: item,
                    quantidade: "1".into(),
                    ..Default::default()
                }],
                destino: "vale".into(),
                motivo: "Troca".into(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let fechado = |id: &str| contar(c, "SELECT valor FROM comissao_fechamento WHERE id=?1", [id]);
    if antes {
        let dev = devolver(&vendas[1]);
        c.execute("UPDATE devolucao SET criado_em='2026-07-12T12:00:00Z' WHERE id=?1", [&dev]).unwrap();
        let julho = fechar_comissao_teste(&l, "07", "08");
        assert_eq!(fechado(&julho), 55);
        devolucoes::desfazer(c, d, &l.u, &dev, "Troca desfeita").unwrap();
        c.execute("UPDATE devolucao SET cancelado_em='2026-08-12T12:00:00Z' WHERE id=?1", [&dev]).unwrap();
        assert_eq!(resumo_comissao(&l, "08").1, 56);
        assert_eq!(fechado(&julho), 55);
        return;
    }
    let julho = fechar_comissao_teste(&l, "07", "08");
    assert_eq!(fechado(&julho), 111);
    if desfazer {
        venda_comissao_teste(&l, "08");
        let mut devolvidas = Vec::new();
        for v in &vendas {
            let dev = devolver(v);
            c.execute("UPDATE devolucao SET criado_em='2026-08-12T12:00:00Z' WHERE id=?1", [&dev]).unwrap();
            devolvidas.push(dev);
        }
        let agosto = fechar_comissao_teste(&l, "08", "09");
        for (dev, mes) in devolvidas.iter().zip(["09", "10"]) {
            devolucoes::desfazer(c, d, &l.u, dev, "Troca desfeita").unwrap();
            c.execute(
                "UPDATE devolucao SET cancelado_em=?1 WHERE id=?2",
                params![format!("2026-{mes}-12T12:00:00Z"), dev],
            )
            .unwrap();
        }
        assert_eq!(fechado(&agosto), 3000 - 111);
        assert_eq!((resumo_comissao(&l, "09").1, resumo_comissao(&l, "10").1), (56, 55));
    } else {
        for (v, mes) in vendas.iter().zip(["08", "09"]) {
            vendas::cancelar(c, d, &l.u, v, "Engano").unwrap();
            c.execute("UPDATE venda SET cancelado_em=?1 WHERE id=?2", params![format!("2026-{mes}-12T12:00:00Z"), v])
                .unwrap();
        }
        assert_eq!((resumo_comissao(&l, "08").1, resumo_comissao(&l, "09").1), (-56, -55));
    }
    assert_eq!(fechado(&julho), 111);
    assert_eq!(resumo_comissao(&l, "07").1, 111);
    let dia = |dia| {
        let data = format!("{dia}/07/2026");
        comissoes::relatorio(c, &data, &data)
            .unwrap()
            .vendedores
            .into_iter()
            .find(|v| v.usuario_id == l.u)
            .unwrap()
            .v_comissao
    };
    assert_eq!((dia(10), dia(11)), (56, 55));
}

#[test]
fn din12_venda_cancelada_acerta_uma_vez_no_periodo_aberto() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let venda = venda_comissao_teste(&l, "07");
    let antigo = fechar_comissao_teste(&l, "07", "08");
    vendas::cancelar(c, d, &l.u, &venda, "pedido errado").unwrap();
    c.execute("UPDATE venda SET cancelado_em = '2026-08-15T15:00:00Z' WHERE id = ?1", [&venda]).unwrap();
    assert_eq!(resumo_comissao(&l, "08"), (-60000, -3000));
    assert_eq!(resumo_comissao(&l, "07"), (60000, 3000));
    assert_eq!(resumo_comissao(&l, "09"), (0, 0));
    venda_comissao_teste(&l, "08");
    venda_comissao_teste(&l, "08");
    let novo = fechar_comissao_teste(&l, "08", "09");
    assert!(comissoes::reabrir(c, d, &l.u, &antigo).is_err());
    comissoes::reabrir(c, d, &l.u, &novo).unwrap();
    comissoes::reabrir(c, d, &l.u, &antigo).unwrap();
    assert_eq!(resumo_comissao(&l, "07"), (0, 0));
    assert_eq!(resumo_comissao(&l, "08"), (120000, 6000));
}

fn provar_desfazer_comissao(mes: &str) {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let venda = venda_comissao_teste(&l, "07");
    let item = devolucoes::da_venda(c, &venda).unwrap().itens[0].venda_item_id.clone();
    let dev = devolucoes::devolver(
        c,
        d,
        &l.u,
        &devolucoes::Entrada {
            venda_id: venda,
            itens: vec![devolucoes::ItemEntrada {
                venda_item_id: item,
                quantidade: "1".into(),
                defeito: false,
                ..Default::default()
            }],
            destino: "vale".into(),
            motivo: "Não serviu".into(),
            ..Default::default()
        },
    )
    .unwrap();
    c.execute("UPDATE devolucao SET criado_em = ?1", [format!("2026-{mes}-15T15:00:00Z")]).unwrap();
    let julho = fechar_comissao_teste(&l, "07", "08");
    let desconto = if mes == "08" {
        venda_comissao_teste(&l, "08");
        fechar_comissao_teste(&l, "08", "09")
    } else {
        julho.clone()
    };
    assert_eq!(resumo_comissao(&l, mes), (30000, 1500));
    devolucoes::desfazer(c, d, &l.u, &dev, "troca desfeita").unwrap();
    c.execute("UPDATE devolucao SET cancelado_em = '2026-09-17T15:00:00Z'", []).unwrap();
    assert_eq!(resumo_comissao(&l, "09"), (30000, 1500));
    assert_eq!(resumo_comissao(&l, mes), (30000, 1500));
    c.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&l.u]).unwrap();
    assert_eq!(resumo_comissao(&l, "09"), (30000, 1500));
    c.execute("UPDATE usuario SET ativo = 1 WHERE id = ?1", [&l.u]).unwrap();
    let setembro = fechar_comissao_teste(&l, "09", "10");
    assert!(comissoes::reabrir(c, d, &l.u, &desconto).is_err());
    comissoes::reabrir(c, d, &l.u, &setembro).unwrap();
    if mes == "08" {
        assert!(comissoes::reabrir(c, d, &l.u, &julho).is_err());
    }
    comissoes::reabrir(c, d, &l.u, &desconto).unwrap();
    assert_eq!(resumo_comissao(&l, "09"), (0, 0));
    assert_eq!(resumo_comissao(&l, mes), (60000, 3000));
}

#[test]
fn din04_desfazer_devolucao_descontada_no_fechamento_da_venda() {
    provar_desfazer_comissao("07");
}

#[test]
fn din04_desfazer_devolucao_descontada_em_outro_fechamento() {
    provar_desfazer_comissao("08");
}

#[test]
fn din12_taxa_usada_no_fechamento_sem_percentual_na_venda() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = venda_comissao_teste(&l, "07");
    c.execute("UPDATE venda_item SET comissao=NULL WHERE venda_id=?1", [&v]).unwrap();
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    let id = fechar_comissao_teste(&l, "07", "08");
    usuarios::definir_comissao(c, &l.u, "8").unwrap();
    vendas::cancelar(c, d, &l.u, &v, "Engano").unwrap();
    c.execute("UPDATE venda SET cancelado_em='2026-08-15T15:00:00Z' WHERE id=?1", [&v]).unwrap();
    assert_eq!(resumo_comissao(&l, "08").1, -3000);
    assert_eq!(resumo_comissao(&l, "07").1, 3000);
    assert_eq!(contar(c, "SELECT valor FROM comissao_fechamento WHERE id=?1", [id]), 3000);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM venda_item WHERE venda_id=?1 AND comissao IS NULL", [v]), 1);
    let mut outro = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut outro);
    let agosto = comissoes::relatorio(&outro.conn, "01/08/2026", "31/08/2026").unwrap();
    assert_eq!(agosto.vendedores.iter().find(|u| u.usuario_id == l.u).unwrap().v_comissao, -3000);
}

#[test]
fn din12_fechamento_sem_taxa_na_venda_nem_no_cadastro_conserva_zero() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = venda_comissao_teste(&l, "07");
    c.execute("UPDATE venda_item SET comissao=NULL WHERE venda_id=?1", [&v]).unwrap();
    usuarios::definir_comissao(c, &l.u, "").unwrap();
    assert_eq!(contar(c, "SELECT COUNT(*) FROM usuario WHERE id=?1 AND comissao IS NULL", [&l.u]), 1);
    assert!(comissoes::fechar(c, d, &l.u, &l.u, "01/07/2026", "28/07/2026", "").unwrap().is_empty());
    assert_eq!(contar(c, "SELECT taxa_padrao FROM comissao_fechamento WHERE usuario_id=?1", [&l.u]), 0);
    c.execute("UPDATE comissao_fechamento SET criado_em='2026-08-01T12:00:00Z'", []).unwrap();
    usuarios::definir_comissao(c, &l.u, "8").unwrap();
    vendas::cancelar(c, d, &l.u, &v, "Engano").unwrap();
    c.execute("UPDATE venda SET cancelado_em='2026-08-15T15:00:00Z' WHERE id=?1", [&v]).unwrap();
    assert_eq!(resumo_comissao(&l, "07").1, 0);
    assert_eq!(resumo_comissao(&l, "08").1, 0);
}

#[test]
fn din16_comissao_da_venda_inclusive_zero_e_antiga_sem_registro() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    venda_comissao_teste(&l, "06");
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    venda_comissao_teste(&l, "07");
    let antiga = venda_comissao_teste(&l, "08");
    c.execute("UPDATE venda_item SET comissao = NULL WHERE venda_id = ?1", [&antiga]).unwrap();
    usuarios::definir_comissao(c, &l.u, "8").unwrap();
    assert_eq!(resumo_comissao(&l, "07"), (60000, 3000));
    assert_eq!(resumo_comissao(&l, "06"), (60000, 0));
    assert_eq!(resumo_comissao(&l, "08"), (60000, 4800));
}

#[test]
fn din11_estornar_encargos_antes_de_cancelar_parcela_manual() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    receber::salvar_taxas(c, "2", "1", "5").unwrap();
    let ids = receber::lancar(
        c,
        d,
        &l.u,
        &receber::LancamentoEntrada {
            cliente_id: l.cliente.clone(),
            descricao: "Caderno".into(),
            valor: "300".into(),
            parcelas: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let id = &ids[0];
    c.execute("UPDATE conta_receber SET vencimento=date('now','localtime','-30 days') WHERE id=?1", [id]).unwrap();
    let rec = receber::receber(
        c,
        d,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            valor: "9".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(contar(c, "SELECT pago FROM conta_receber_saldo WHERE id=?1", [id]), 0);
    let erro = receber::cancelar_conta(c, d, &l.u, id, "engano").unwrap_err();
    assert!(erro.to_string().contains("Estorne o recebimento"), "{erro}");
    assert_eq!(contar(c, "SELECT cancelado_em IS NULL FROM conta_receber WHERE id=?1", [id]), 1);
    receber::estornar(c, d, &l.u, &rec, "engano").unwrap();
    receber::cancelar_conta(c, d, &l.u, id, "engano").unwrap();
}

#[test]
fn din11_estornar_encargos_antes_de_cancelar_venda() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    receber::salvar_taxas(c, "2", "1", "5").unwrap();
    let venda = vender(&l, d, "1", vec![pg("crediario", "300")], None);
    c.execute(
        "UPDATE conta_receber SET vencimento = date('now', 'localtime', '-30 days') WHERE venda_id = ?1",
        [&venda],
    )
    .unwrap();
    let rec = receber::receber(
        c,
        d,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            valor: "9".into(),
            forma: "dinheiro".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(contar(c, "SELECT pago FROM conta_receber_saldo WHERE venda_id=?1", [&venda]), 0);
    let erro = vendas::cancelar(c, d, &l.u, &venda, "engano").unwrap_err();
    assert!(erro.to_string().contains("Estorne os recebimentos"), "{erro}");
    receber::estornar(c, d, &l.u, &rec, "engano").unwrap();
    vendas::cancelar(c, d, &l.u, &venda, "engano").unwrap();
}

#[test]
fn din15_estorno_de_deposito_exige_conta_ativa() {
    din15_cheque_em_banco_desativado("depósito");
}

#[test]
fn din15_cheque_recusado_exige_conta_ativa() {
    din15_cheque_em_banco_desativado("recusa");
}

#[test]
fn din15_estorno_de_recusa_exige_conta_ativa() {
    din15_cheque_em_banco_desativado("estorno");
}

fn din15_cheque_em_banco_desativado(acao: &str) {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let ch = if acao == "estorno" {
        cheque_devolvido(&l)
    } else {
        caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
        let v = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000401"));
        let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [v]);
        cheques::depositar(c, d, &l.u, &ch, &l.banco).unwrap();
        ch
    };
    let saldo = || financeiro::saldo(c, &l.banco, "9999-12-31").unwrap();
    financeiro::transferir(
        c,
        d,
        &l.u,
        &financeiro::TransferenciaEntrada {
            de: l.banco.clone(),
            para: "caixa-geral".into(),
            valor: crate::numeros::escrever_dinheiro(saldo()),
            data: String::new(),
            descricao: String::new(),
        },
    )
    .unwrap();
    let ativar = |ativo| {
        financeiro::salvar_conta(
            c,
            d,
            &l.u,
            &financeiro::ContaEntrada {
                id: l.banco.clone(),
                nome: "Banco de teste".into(),
                tipo: "banco".into(),
                saldo_inicial: "1.000".into(),
                ativo,
            },
        )
        .unwrap()
    };
    ativar(false);
    let fazer = || match acao {
        "recusa" => cheques::devolver(c, d, &l.u, &ch, "Sem fundos", true),
        _ => cheques::desfazer(c, d, &l.u, &ch),
    };
    let divida = || receber::situacao(c, &l.cliente).unwrap().em_aberto;
    let antes = divida();
    let erro = fazer().unwrap_err().to_string();
    assert!(erro.contains("Reative"), "{erro}");
    assert_eq!(saldo(), 0);
    assert_eq!(divida(), antes);
    ativar(true);
    fazer().unwrap();
    assert_eq!(saldo(), if acao == "estorno" { 30000 } else { -30000 });
}

#[test]
fn din15_movimento_chega_de_outro_caixa_depois_de_desativar() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    financeiro::transferir(
        c,
        d,
        &l.u,
        &financeiro::TransferenciaEntrada {
            de: l.banco.clone(),
            para: "caixa-geral".into(),
            valor: "1.000".into(),
            data: String::new(),
            descricao: String::new(),
        },
    )
    .unwrap();
    let mut outro = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut outro);
    financeiro::salvar_conta(
        &l.b.conn,
        &l.b.dispositivo,
        &l.u,
        &financeiro::ContaEntrada {
            id: l.banco.clone(),
            nome: "Banco de teste".into(),
            tipo: "banco".into(),
            saldo_inicial: "1.000".into(),
            ativo: false,
        },
    )
    .unwrap();
    financeiro::transferir(
        &outro.conn,
        &outro.dispositivo,
        &l.u,
        &financeiro::TransferenciaEntrada {
            de: "caixa-geral".into(),
            para: l.banco.clone(),
            valor: "50".into(),
            data: String::new(),
            descricao: String::new(),
        },
    )
    .unwrap();
    trocar(&mut l.b, &mut outro);
    for db in [&l.b, &outro] {
        let c = &db.conn;
        assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 5000);
        assert!(financeiro::contas(c, false).unwrap().iter().all(|x| x.id != l.banco));
        assert_eq!(financeiro::resumo(c).unwrap().saldo_contas, "1.000,00");
        assert_eq!(financeiro::fluxo(c, "", "", 30).unwrap().saldo_hoje, "1.000,00");
    }
}

#[test]
fn din15_transferir_antes_de_desativar_conta() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let salvar = |saldo: &str, ativo: bool| {
        financeiro::salvar_conta(
            c,
            d,
            &l.u,
            &financeiro::ContaEntrada {
                id: l.banco.clone(),
                nome: "Banco de teste".into(),
                tipo: "banco".into(),
                saldo_inicial: saldo.into(),
                ativo,
            },
        )
    };
    let desativar = |saldo: &str| salvar(saldo, false);
    let geral = || financeiro::saldo(c, "caixa-geral", "9999-12-31").unwrap();
    let inicio = geral();
    for inicial in ["1.000", "0"] {
        let erro = desativar(inicial).unwrap_err().to_string();
        assert!(erro.contains("Transfira"), "{erro}");
    }
    financeiro::transferir(
        c,
        d,
        &l.u,
        &financeiro::TransferenciaEntrada {
            de: l.banco.clone(),
            para: "caixa-geral".into(),
            valor: "1.000".into(),
            data: String::new(),
            descricao: String::new(),
        },
    )
    .unwrap();
    assert!(desativar("10").is_err());
    desativar("1.000").unwrap();
    assert!(financeiro::contas(c, false).unwrap().iter().all(|x| x.id != l.banco));
    let destino: String = c
        .query_row("SELECT id FROM movimento_conta WHERE conta_id='caixa-geral' AND tipo='transferencia'", [], |r| {
            r.get(0)
        })
        .unwrap();
    let estornar = || financeiro::estornar_movimento(c, d, &l.u, &destino, "Transferência indevida");
    let erro = estornar().unwrap_err().to_string();
    assert!(erro.contains("Reative"), "{erro}");
    assert_eq!(geral(), inicio + 100_000);
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 0);
    salvar("1.000", true).unwrap();
    estornar().unwrap();
    assert_eq!(geral(), inicio);
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 100_000);

    let conta = pagar::lancar(
        c,
        d,
        &l.u,
        &pagar::LancamentoEntrada {
            descricao: "Despesa de teste".into(),
            categoria_id: "cat-aluguel".into(),
            valor: "1.000".into(),
            ..Default::default()
        },
    )
    .unwrap()
    .remove(0);
    let pago = pagar::pagar(
        c,
        d,
        &l.u,
        &pagar::PagamentoEntrada {
            conta_id: conta,
            valor: "1.000".into(),
            forma: "pix".into(),
            origem: l.banco.clone(),
            ..Default::default()
        },
    )
    .unwrap();
    desativar("1.000").unwrap();
    let voltar = || pagar::estornar(c, d, &l.u, &pago, "Pagamento indevido");
    let erro = voltar().unwrap_err().to_string();
    assert!(erro.contains("Reative"), "{erro}");
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 0);
    salvar("1.000", true).unwrap();
    voltar().unwrap();
    assert_eq!(financeiro::saldo(c, &l.banco, "9999-12-31").unwrap(), 100_000);
}

#[test]
fn din12_saldo_negativo_segue_sem_saltos_ate_ser_pago() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    usuarios::definir_comissao(c, &l.u, "5").unwrap();
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    let v = venda_comissao_teste(&l, "07");
    fechar_comissao_teste(&l, "07", "08");
    vendas::cancelar(c, d, &l.u, &v, "engano").unwrap();
    c.execute("UPDATE venda SET cancelado_em = '2026-08-15T15:00:00Z'", []).unwrap();
    let fechar = |de, ate| comissoes::fechar(c, d, &l.u, &l.u, de, ate, "");
    assert!(fechar("01/08/2026", "31/08/2026").unwrap().is_empty());
    let negativo: String = c
        .query_row("SELECT id FROM comissao_fechamento WHERE valor = -3000 AND conta_pagar_id IS NULL", [], |r| {
            r.get(0)
        })
        .unwrap();
    venda_comissao_teste(&l, "09");
    venda_comissao_teste(&l, "09");
    assert!(fechar("02/09/2026", "30/09/2026").is_err(), "não pode pular um dia");
    assert_eq!(resumo_comissao(&l, "09"), (120000, 3000));
    let conta = fechar("01/09/2026", "30/09/2026").unwrap();
    assert_eq!(contar(c, "SELECT valor FROM conta_pagar WHERE id=?1", [&conta]), 3000);
    assert_eq!(resumo_comissao(&l, "10"), (0, 0));
    assert!(comissoes::reabrir(c, d, &l.u, &negativo).is_err());
    let positivo: String =
        c.query_row("SELECT id FROM comissao_fechamento WHERE conta_pagar_id=?1", [&conta], |r| r.get(0)).unwrap();
    comissoes::reabrir(c, d, &l.u, &positivo).unwrap();
    comissoes::reabrir(c, d, &l.u, &negativo).unwrap();
    assert_eq!(resumo_comissao(&l, "09"), (120000, 6000));
}

#[test]
fn din04_zerada_com_movimento_fecha_sem_conta_e_sem_movimento_recusa() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Caixa 1", "0").unwrap();
    venda_comissao_teste(&l, "07");
    let fechar = |de, ate| comissoes::fechar(c, d, &l.u, &l.u, de, ate, "");
    assert!(fechar("01/08/2026", "31/08/2026").is_err());
    assert!(fechar("01/07/2026", "31/07/2026").unwrap().is_empty());
    assert_eq!(contar(c, "SELECT COUNT(*) FROM conta_pagar", []), 0);
    assert_eq!(contar(c, "SELECT COUNT(*) FROM comissao_fechamento WHERE valor=0 AND conta_pagar_id IS NULL", []), 1);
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
    for v in &velhos {
        assert_eq!(std::fs::read(pasta.join(v)).unwrap(), b"backup antigo", "origem desconhecida");
    }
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

pub(crate) fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..6 {
        if levar(a, b) + levar(b, a) == 0 {
            return;
        }
    }
    panic!("os caixas não pararam de trocar");
}

fn avisos_da_troca(c: &Connection, tipo: &str) -> Vec<String> {
    crate::sync::verificar_depois(c).unwrap();
    crate::sync::verificar_depois(c).unwrap();
    crate::sync::conflitos(c)
        .unwrap()
        .into_iter()
        .filter(|a| a.tipo == tipo && a.resolvido.is_empty())
        .map(|a| {
            assert!(!a.pode_usar && !a.pode_manter_em_lote && a.compensacao.is_empty());
            a.texto
        })
        .collect()
}

#[test]
fn tro02_duas_contagens_sem_se_conhecer_e_recontagem() {
    for inverter in [false, true] {
        let mut l = loja();
        let mut b = Banco::em_memoria().unwrap();
        let ajustar = |db: &Banco, q: &str| {
            crate::estoque::ajustar(&db.conn, &db.dispositivo, &l.u, &l.peca, q, "Conferir").unwrap();
        };
        ajustar(&l.b, "9");
        trocar(&mut l.b, &mut b);
        ajustar(&b, "10");
        trocar(&mut l.b, &mut b);
        assert!(avisos_da_troca(&l.b.conn, "contagem_concorrente").is_empty());
        ajustar(&l.b, "8");
        ajustar(&b, "8");
        if inverter {
            trocar(&mut b, &mut l.b);
        } else {
            trocar(&mut l.b, &mut b);
        }
        for db in [&l.b, &b] {
            assert_eq!(crate::estoque::saldo(&db.conn, &l.peca).unwrap(), 6000);
            let avisos = avisos_da_troca(&db.conn, "contagem_concorrente");
            assert_eq!(avisos.len(), 1, "as duas contagens viraram dois ajustes");
            assert!(avisos[0].contains("Bateria") && avisos[0].contains("conte de novo"));
        }
        ajustar(&l.b, "8");
        trocar(&mut b, &mut l.b);
        for db in [&l.b, &b] {
            assert!(avisos_da_troca(&db.conn, "contagem_concorrente").is_empty());
            assert_eq!(crate::estoque::saldo(&db.conn, &l.peca).unwrap(), 8000);
            assert_eq!(contar(&db.conn, "SELECT COUNT(*) FROM estoque_movimento WHERE tipo='ajuste'", []), 5);
        }
    }
}

#[test]
fn tro02_terceiro_caixa_conhece_so_a_primeira_contagem() {
    let mut l = loja();
    let mut b = Banco::em_memoria().unwrap();
    let mut c = Banco::em_memoria().unwrap();
    let ajustar =
        |db: &Banco, q: &str| crate::estoque::ajustar(&db.conn, &db.dispositivo, &l.u, &l.peca, q, "Contagem");
    trocar(&mut l.b, &mut b);
    assert!(ajustar(&b, "10").is_err());
    ajustar(&l.b, "9").unwrap();
    l.b.conn.execute("UPDATE estoque_movimento SET criado_em='2099-01-02' WHERE tipo='ajuste'", []).unwrap();
    ajustar(&b, "8").unwrap();
    trocar(&mut l.b, &mut c);
    ajustar(&c, "8").unwrap();
    assert!(avisos_da_troca(&c.conn, "contagem_concorrente").is_empty());
    trocar(&mut b, &mut c);
    assert_eq!(avisos_da_troca(&c.conn, "contagem_concorrente").len(), 1);
    assert_eq!(crate::estoque::saldo(&c.conn, &l.peca).unwrap(), 6000);
    assert_eq!(ajustar(&c, "6").unwrap(), 6000);
    trocar(&mut c, &mut b);
    trocar(&mut b, &mut l.b);
    for db in [&l.b, &b, &c] {
        assert!(avisos_da_troca(&db.conn, "contagem_concorrente").is_empty());
        assert!(ajustar(db, "6").is_err());
    }
}

#[test]
fn tro04_ordem_duas_vendas_so_avisa_se_passou_da_quantidade() {
    for (q, inverter) in [("2", false), ("1", false), ("1", true)] {
        let mut l = loja();
        let id = ordem_peca(&l, q, "");
        let mut b = Banco::em_memoria().unwrap();
        trocar(&mut l.b, &mut b);
        let vender_uma = |db: &Banco, nome: &str| {
            let (c, d) = (&db.conn, &db.dispositivo);
            caixa::abrir(c, d, &l.u, nome, "0").unwrap();
            let mut v = VendaEntrada {
                itens: vendas::os_para_venda(c, &id).unwrap().itens,
                cliente_id: l.cliente.clone(),
                os_id: id.clone(),
                tabela: 1,
                pagamentos: vec![pg("pix", "300")],
                ..Default::default()
            };
            v.itens[0].quantidade = "1".into();
            vendas::concluir(c, d, &l.u, &v).unwrap()
        };
        let primeira = vender_uma(&l.b, "Um");
        let segunda = vender_uma(&b, "Dois");
        if inverter {
            trocar(&mut b, &mut l.b);
        } else {
            trocar(&mut l.b, &mut b);
        }
        for db in [&l.b, &b] {
            assert_eq!(
                contar(&db.conn, "SELECT COUNT(*) FROM venda WHERE ordem_id=?1 AND situacao='concluida'", [&id]),
                2
            );
            let avisos = avisos_da_troca(&db.conn, "ordem_a_mais");
            assert_eq!(avisos.len(), usize::from(q == "1"), "quantidade combinada {q}");
            if q == "1" {
                assert!(avisos[0].contains("ordem") && avisos[0].contains("vendas"));
            }
        }
        vendas::cancelar(&l.b.conn, &l.b.dispositivo, &l.u, &primeira, "Conferido").unwrap();
        trocar(&mut l.b, &mut b);
        for db in [&l.b, &b] {
            assert!(avisos_da_troca(&db.conn, "ordem_a_mais").is_empty());
            assert_eq!(
                contar(&db.conn, "SELECT SUM(total) FROM venda WHERE ordem_id=?1 AND situacao='concluida'", [&id]),
                30000
            );
            assert_eq!(crate::estoque::saldo(&db.conn, &l.peca).unwrap(), 9000);
            if q == "1" {
                assert_eq!(texto(&db.conn, "SELECT situacao FROM ordem_servico WHERE id=?1", [&id]), "entregue");
                assert_eq!(texto(&db.conn, "SELECT venda_id FROM ordem_servico WHERE id=?1", [&id]), segunda);
            }
            assert_eq!(
                contar(&db.conn, "SELECT falta FROM ordem_item_saldo WHERE ordem_id=?1", [&id]),
                if q == "1" { 0 } else { 1000 }
            );
        }
    }
}

#[test]
fn tro04_descontos_cruzados_nao_geram_cobranca_a_mais() {
    let mut l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    let id = crate::oficina::salvar(
        c,
        d,
        &l.u,
        &crate::oficina::Entrada {
            cliente_id: l.cliente.clone(),
            defeito: "Conferência".into(),
            veiculo: "Teste".into(),
            itens: ["Montagem", "Revisão"]
                .iter()
                .map(|nome| crate::oficina::ItemEntradaOs {
                    tipo: "servico".into(),
                    descricao: nome.to_string(),
                    quantidade: "2".into(),
                    preco: "50".into(),
                    desconto: "0,01".into(),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        },
    )
    .unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    let mut a = crate::Servico::com_banco_para_teste(l.b);
    let mut b = crate::Servico::com_banco_para_teste(b);
    for (s, primeiro) in [(&mut a, true), (&mut b, false)] {
        ok(s, "entrar", json!({"id":l.u,"senha":"12345678"}));
        let db = s.banco_para_teste();
        let (c, d) = (&db.conn, &db.dispositivo);
        caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
        let mut v = VendaEntrada {
            itens: vendas::os_para_venda(c, &id).unwrap().itens,
            cliente_id: l.cliente.clone(),
            os_id: id.clone(),
            tabela: 1,
            pagamentos: vec![pg("pix", if primeiro { "99,98" } else { "100" })],
            ..Default::default()
        };
        for item in &mut v.itens {
            item.quantidade = "1".into();
            item.desconto.clear();
        }
        if primeiro {
            v.itens[1].desconto = "0,02".into();
        }
        ok(s, "venda_concluir", json!(v));
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for db in [a.banco_para_teste(), b.banco_para_teste()] {
        assert_eq!(contar(&db.conn, "SELECT SUM(total) FROM venda WHERE ordem_id=?1", [&id]), 19998);
        let avisos = avisos_da_troca(&db.conn, "ordem_a_mais");
        assert!(!avisos.iter().any(|a| a.contains("cobrado em")), "{avisos:?}");
    }
}

#[test]
fn tro04_desconto_da_linha_retirado_no_caixa() {
    let mut l = loja();
    let id = ordem_peca(&l, "2", "0,02");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    for (db, nome) in [(&l.b, "Um"), (&b, "Dois")] {
        let (c, d) = (&db.conn, &db.dispositivo);
        caixa::abrir(c, d, &l.u, nome, "0").unwrap();
        let mut v = VendaEntrada {
            itens: vendas::os_para_venda(c, &id).unwrap().itens,
            cliente_id: l.cliente.clone(),
            os_id: id.clone(),
            tabela: 1,
            pagamentos: vec![pg("pix", "300")],
            ..Default::default()
        };
        v.itens[0].quantidade = "1".into();
        v.itens[0].desconto.clear();
        vendas::concluir(c, d, &l.u, &v).unwrap();
        assert!(avisos_da_troca(c, "ordem_a_mais").is_empty());
    }
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        let c = &db.conn;
        let avisos = avisos_da_troca(c, "ordem_a_mais");
        assert_eq!(avisos.len(), 1, "as duas vendas cobraram o preço cheio");
        assert!(avisos[0].contains("R$ 0,02"), "{}", avisos[0]);
        assert_eq!(contar(c, "SELECT SUM(total) FROM venda WHERE ordem_id=?1", [&id]), 60000);
    }
}

#[test]
fn tro04_duas_entregas_validas_sem_o_ultimo_centavo() {
    conferir_centavo_da_ordem(1, false, "");
}

#[test]
fn tro04_ordem_estornar_apenas_a_devolucao_indevida() {
    conferir_centavo_da_ordem(2, false, "");
}

#[test]
fn tro04_ordem_registrar_perda_sem_cobrar() {
    conferir_centavo_da_ordem(2, true, "");
}

#[test]
fn tro04_ordem_tres_devolucoes_sem_rede_estorno_e_perda() {
    conferir_centavo_da_ordem(3, false, "");
}

#[test]
fn tro04_conferencias_opostas_sem_rede_nao_devolvem_de_novo() {
    conferir_centavo_da_ordem(2, false, "opostas");
}

#[test]
fn tro04_conferencias_iguais_sem_rede_estornam_uma_vez() {
    conferir_centavo_da_ordem(2, false, "iguais");
}

#[test]
fn tro04_conferencias_mistas_sem_rede_exigem_nova_conferencia() {
    conferir_centavo_da_ordem(2, true, "mistas");
}

#[test]
fn tro04_conferencias_caixa_atrasado_respeita_a_nova_rodada() {
    conferir_centavo_da_ordem(2, false, "atrasada");
}

#[test]
fn tro04_conferencias_vale_usado_sem_rede() {
    for ordem in ["vale antes", "vale depois"] {
        conferir_centavo_da_ordem(2, false, ordem);
    }
}

#[test]
fn tro04_conferencias_cancelamento_do_uso_chega_depois_da_escolha() {
    conferir_centavo_da_ordem(2, false, "vale cancelado");
}

#[test]
fn tro04_conferencias_cancelamento_local_depois_da_escolha() {
    conferir_centavo_da_ordem(2, false, "vale local");
}

#[test]
fn tro04_conferencias_uso_e_cancelamento_durante_a_confirmacao() {
    conferir_centavo_da_ordem(2, false, "vale durante");
}

fn conferir_centavo_da_ordem(vezes: usize, perda: bool, escolhas: &str) {
    for (geral, forma) in [(false, "pix"), (true, "dinheiro"), (true, "vale")] {
        let vale_usado = escolhas.starts_with("vale ");
        if vale_usado && forma != "vale" {
            continue;
        }
        let mut l = loja();
        let id = ordem_peca(&l, "2", if geral { "" } else { "0,01" });
        usuarios::definir_comissao(&l.b.conn, &l.u, "5").unwrap();
        let gerente_b = if escolhas.is_empty() {
            l.u.clone()
        } else {
            let g = usuarios::criar(&l.b.conn, &l.b.dispositivo, "Gerente dois", "98765432", true).unwrap().id;
            for usuario in [&l.u, &g] {
                usuarios::definir_gerente(&l.b.conn, usuario, true).unwrap();
            }
            g
        };
        if geral {
            l.b.conn.execute("UPDATE ordem_servico SET desconto=1 WHERE id=?1", [&id]).unwrap();
        }
        let mut b = Banco::em_memoria().unwrap();
        trocar(&mut l.b, &mut b);
        for (db, nome) in [(&l.b, "Um"), (&b, "Dois")] {
            let (c, d) = (&db.conn, &db.dispositivo);
            caixa::abrir(c, d, &l.u, nome, "1").unwrap();
            let mut v = VendaEntrada {
                itens: vendas::os_para_venda(c, &id).unwrap().itens,
                cliente_id: l.cliente.clone(),
                os_id: id.clone(),
                desconto: if geral { "0,01".into() } else { String::new() },
                tabela: 1,
                pagamentos: vec![pg("pix", "300")],
                ..Default::default()
            };
            v.itens[0].quantidade = "1".into();
            vendas::concluir(c, d, &l.u, &v).unwrap();
            assert!(avisos_da_troca(c, "ordem_a_mais").is_empty());
        }
        trocar(&mut l.b, &mut b);
        for db in [&l.b, &b] {
            let c = &db.conn;
            assert_eq!(contar(c, "SELECT falta FROM ordem_item_saldo WHERE ordem_id=?1", [&id]), 0);
            let consulta = if geral {
                "SELECT desconto_restante FROM ordem_saldo WHERE id=?1"
            } else {
                "SELECT desconto_restante FROM ordem_item_saldo WHERE ordem_id=?1"
            };
            assert_eq!(contar(c, consulta, [&id]), 1);
            let avisos = avisos_da_troca(c, "ordem_a_mais");
            assert_eq!(avisos.len(), 1, "faltou o centavo do desconto");
            assert!(avisos[0].contains("desconto") && !avisos[0].contains("quantidade vendida passa"));
            assert!(avisos[0].contains("R$ 0,01") && avisos[0].contains("a mais"), "{}", avisos[0]);
            assert_eq!(
                contar(c, "SELECT SUM(total) FROM venda WHERE ordem_id=?1 AND situacao='concluida'", [&id]),
                60000
            );
        }
        let comissao = |c: &Connection| json!(crate::comissoes::relatorio(c, "", "").unwrap());
        let antes = comissao(&l.b.conn);
        let mut terceiro = (vezes == 3).then(|| {
            let mut c = Banco::em_memoria().unwrap();
            trocar(&mut l.b, &mut c);
            caixa::abrir(&c.conn, &c.dispositivo, &l.u, "Três", "1").unwrap();
            assert_eq!(avisos_da_troca(&c.conn, "ordem_a_mais").len(), 1);
            let mut t = crate::Servico::com_banco_para_teste(c);
            ok(&mut t, "entrar", json!({"id":l.u,"senha":"12345678"}));
            let lista = ok(&mut t, "conflitos_listar", json!({}));
            let k = lista.as_array().unwrap().iter().find(|x| x["tipo"] == "ordem_a_mais").unwrap();
            ok(
                &mut t,
                "conflito_compensar",
                json!({"id":k["id"],"operacao":"pix","versao":k["acertoOrdem"]["versao"],"confirmado":true}),
            );
            t
        });
        let mut s = crate::Servico::com_banco_para_teste(l.b);
        ok(&mut s, "entrar", json!({"id":l.u,"senha":"12345678"}));
        let lista = ok(&mut s, "conflitos_listar", json!({}));
        let k = lista.as_array().unwrap().iter().find(|x| x["tipo"] == "ordem_a_mais").unwrap();
        assert_eq!(k["acertoOrdem"]["valor"], "0,01", "o gerente precisa escolher como devolver");
        let pedido = json!({"id":k["id"],"operacao":forma,"versao":k["acertoOrdem"]["versao"],"confirmado":true});
        for (campo, errado) in [("confirmado", json!(false)), ("operacao", json!("outra")), ("versao", json!("antiga"))]
        {
            let mut d = pedido.clone();
            d[campo] = errado;
            assert_eq!(chamar(&mut s, "conflito_compensar", d)["ok"], false);
        }
        ok(&mut s, "conflito_compensar", pedido.clone());
        assert_eq!(chamar(&mut s, "conflito_compensar", pedido)["ok"], false);
        if vezes > 1 {
            let mut outro = crate::Servico::com_banco_para_teste(b);
            ok(
                &mut outro,
                "entrar",
                json!({"id":gerente_b,"senha":if escolhas.is_empty() {"12345678"}else{"98765432"}}),
            );
            let lista = ok(&mut outro, "conflitos_listar", json!({}));
            let k = lista.as_array().unwrap().iter().find(|x| x["tipo"] == "ordem_a_mais").unwrap();
            ok(
                &mut outro,
                "conflito_compensar",
                json!({"id":k["id"],"operacao":"pix","versao":k["acertoOrdem"]["versao"],"confirmado":true}),
            );
            let ficha = ok(&mut s, "os_abrir", json!({"id":id}));
            let primeiro = ficha["acertos"][0]["id"].clone();
            trocar(s.banco_para_teste(), outro.banco_para_teste());
            if let Some(t) = terceiro.as_mut() {
                let terceira = ok(t, "os_abrir", json!({"id":id}))["acertos"][0]["id"].as_str().unwrap().to_string();
                trocar(outro.banco_para_teste(), t.banco_para_teste());
                let ficha = ok(&mut outro, "os_abrir", json!({"id":id}));
                assert_eq!(ficha["acertos"].as_array().unwrap().len(), 3);
                let p = &ficha["conferenciaAcertos"];
                assert_eq!(p["quantidade"], 3, "é preciso conferir as três devoluções");
                let mut d = json!({"id":p["aviso"],"versao":p["versao"],"operacao":"perda","confirmado":true});
                assert_eq!(chamar(&mut outro, "conflito_compensar", d.clone())["ok"], false);
                d["operacao"] = json!(format!("perda:{terceira}"));
                ok(&mut outro, "conflito_compensar", d.clone());
                assert_eq!(chamar(&mut outro, "conflito_compensar", d)["ok"], false);
                trocar(s.banco_para_teste(), outro.banco_para_teste());
            }
            for servico in [&mut s, &mut outro] {
                let avisos = avisos_da_troca(&servico.banco_para_teste().conn, "ordem_a_mais");
                assert_eq!(avisos.len(), 1);
                assert!(avisos[0].contains("duas devoluções"), "{}", avisos[0]);
            }
            let ficha = ok(&mut outro, "os_abrir", json!({"id":id}));
            assert_eq!(ficha["acertos"].as_array().unwrap().len(), vezes);
            let previa = &ficha["conferenciaAcertos"];
            let acao = if perda { "perda".into() } else { format!("estornar:{}", primeiro.as_str().unwrap()) };
            let mut atrasado = (escolhas == "atrasada").then(|| {
                let mut c = Banco::em_memoria().unwrap();
                trocar(s.banco_para_teste(), &mut c);
                assert_eq!(avisos_da_troca(&c.conn, "ordem_a_mais").len(), 1);
                let mut t = crate::Servico::com_banco_para_teste(c);
                ok(&mut t, "entrar", json!({"id":l.u,"senha":"12345678"}));
                t
            });
            let inicial = if atrasado.is_some() { "perda" } else { acao.as_str() };
            let pedido = json!({"id":previa["aviso"],"versao":previa["versao"],"operacao":inicial,"confirmado":true});
            for (campo, errado) in
                [("confirmado", json!(false)), ("operacao", json!("estornar:nao-existe")), ("versao", json!("antiga"))]
            {
                let mut d = pedido.clone();
                d[campo] = errado;
                assert_eq!(chamar(&mut outro, "conflito_compensar", d)["ok"], false);
            }
            if !matches!(escolhas, "vale cancelado" | "vale durante" | "vale local") {
                ok(&mut outro, "conflito_compensar", pedido.clone());
                assert_eq!(chamar(&mut outro, "conflito_compensar", pedido.clone())["ok"], false);
            }
            if vale_usado {
                let a = s.banco_para_teste();
                let b = outro.banco_para_teste();
                let vale_id = texto(&a.conn, "SELECT vale_id FROM ordem_acerto WHERE forma='vale'", []);
                let v = VendaEntrada {
                    itens: vec![ItemEntrada {
                        produto_id: l.peca.clone(),
                        quantidade: "1".into(),
                        ..Default::default()
                    }],
                    cliente_id: l.cliente.clone(),
                    tabela: 1,
                    pagamentos: vec![Pg { vale_id: vale_id.clone(), ..pg("vale", "0,01") }, pg("pix", "299,99")],
                    ..Default::default()
                };
                let venda = vendas::concluir(&a.conn, &a.dispositivo, &l.u, &v).unwrap();
                if escolhas == "vale durante" {
                    vendas::cancelar(&a.conn, &a.dispositivo, &l.u, &venda, "Teste").unwrap();
                    trocar(a, b);
                    let f = ok(&mut outro, "os_abrir", json!({"id":id}));
                    assert_ne!(f["conferenciaAcertos"]["versao"], previa["versao"], "uso novo não conferido");
                    assert!(f["acertos"].as_array().unwrap().iter().any(|x| x["usoCancelado"] == true));
                    assert_eq!(chamar(&mut outro, "conflito_compensar", pedido)["ok"], false);
                    assert_eq!(contar(&outro.banco_para_teste().conn, "SELECT COUNT(*) FROM escolha_acerto", []), 0);
                    continue;
                }
                if matches!(escolhas, "vale cancelado" | "vale local") {
                    let local = escolhas == "vale local";
                    trocar(a, b);
                    let desde = contar(&a.conn, "SELECT MAX(seq) FROM alteracao", []);
                    vendas::cancelar(&a.conn, &a.dispositivo, &l.u, &venda, "Teste").unwrap();
                    let f = ok(&mut s, "os_abrir", json!({"id":id}));
                    let p = &f["conferenciaAcertos"];
                    ok(
                        &mut s,
                        "conflito_compensar",
                        json!({"id":p["aviso"],"versao":p["versao"],"operacao":acao,"confirmado":true}),
                    );
                    let a = s.banco_para_teste();
                    let (registros, mais) = crate::sync::alteracoes_desde(&a.conn, desde, 100).unwrap();
                    assert!(!mais);
                    let (vendas, escolhas): (Vec<_>, Vec<_>) = registros.into_iter().partition(|r| r.tabela == "venda");
                    assert_eq!(vendas.len(), 1);
                    crate::sync::aplicar(&mut b.conn, &escolhas).unwrap();
                    assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM escolha_acerto", []), 1);
                    assert_eq!(contar(&b.conn, "SELECT COUNT(*) FROM vale WHERE cancelado_em IS NULL", []), 1);
                    if local {
                        vendas::cancelar(&b.conn, &b.dispositivo, &l.u, &venda, "Cancelamento local").unwrap();
                    } else {
                        crate::sync::aplicar(&mut b.conn, &vendas).unwrap();
                    }
                    assert_eq!(
                        contar(&b.conn, "SELECT COUNT(*) FROM vale WHERE cancelado_em IS NOT NULL", []),
                        1,
                        "aplicar o estorno confirmado assim que chega o cancelamento"
                    );
                    assert!(avisos_da_troca(&b.conn, "ordem_a_mais").is_empty());
                    trocar(b, a);
                    assert_eq!(comissao(&b.conn), comissao(&a.conn));
                    continue;
                }
                if escolhas == "vale antes" {
                    trocar(a, b)
                } else {
                    trocar(b, a)
                }
                for banco in [a, b] {
                    let db = &banco.conn;
                    assert_eq!(contar(db, "SELECT COUNT(*) FROM venda WHERE situacao='concluida'", []), 3);
                    assert_eq!(
                        contar(
                            db,
                            "SELECT COUNT(*) FROM vale_saldo WHERE id=?1 AND cancelado_em IS NULL AND saldo=0",
                            [&vale_id]
                        ),
                        1,
                        "o uso chegou em outro caixa"
                    );
                    assert_eq!(avisos_da_troca(db, "ordem_a_mais").len(), 1);
                    let f = json!(crate::oficina::ficha(db, &id).unwrap());
                    assert_eq!(f["conferenciaAcertos"]["quantidade"], 2);
                    assert!(f["acertos"].as_array().unwrap().iter().any(|x| x["valeUsado"] == true));
                    assert_eq!(contar(db, "SELECT COUNT(*) FROM ordem_acerto", []), 2);
                }
                continue;
            }
            if !escolhas.is_empty() {
                let f = ok(&mut s, "os_abrir", json!({"id":id}));
                let p = &f["conferenciaAcertos"];
                let alvo = if atrasado.is_some() {
                    &f["acertos"][1]
                } else {
                    f["acertos"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|x| (x["id"] != primeiro) == (escolhas == "opostas"))
                        .unwrap()
                };
                let local = json!({"id":p["aviso"],"versao":p["versao"],
                    "operacao":format!("estornar:{}",alvo["id"].as_str().unwrap()),"confirmado":true});
                ok(&mut s, "conflito_compensar", local.clone());
                let mut parcial = (escolhas == "opostas").then(|| {
                    let mut r = Banco::em_memoria().unwrap();
                    trocar(s.banco_para_teste(), &mut r);
                    r
                });
                if forma == "pix" {
                    trocar(s.banco_para_teste(), outro.banco_para_teste())
                } else {
                    trocar(outro.banco_para_teste(), s.banco_para_teste())
                }
                if escolhas != "iguais" {
                    let mut terceiro = Banco::em_memoria().unwrap();
                    trocar(s.banco_para_teste(), &mut terceiro);
                    trocar(&mut terceiro, outro.banco_para_teste());
                    for banco in [&*s.banco_para_teste(), &*outro.banco_para_teste(), &terceiro] {
                        let db = &banco.conn;
                        assert_eq!(
                            contar(db, "SELECT count(*) FROM ordem_acerto WHERE situacao='devolvido'", []),
                            2,
                            "anular as duas escolhas"
                        );
                        assert_eq!(contar(db, "SELECT count(*) FROM ordem_acerto", []), 2);
                        assert_eq!(contar(db, "SELECT count(*) FROM escolha_acerto_anulada", []), 2);
                        assert_eq!(contar(db, "SELECT count(DISTINCT usuario_id) FROM escolha_acerto", []), 2);
                        assert_eq!(
                            contar(db, "SELECT count(*) FROM vale WHERE cancelado_em IS NULL", []),
                            i64::from(forma == "vale")
                        );
                        assert_eq!(avisos_da_troca(db, "ordem_a_mais").len(), 1);
                        let nova = json!(crate::oficina::ficha(db, &id).unwrap());
                        assert_eq!(nova["conferenciaAcertos"]["reconferir"], true);
                        assert_eq!(nova["acertos"].as_array().unwrap().len(), 2);
                        assert_eq!(comissao(db), antes);
                    }
                    assert_eq!(chamar(&mut s, "conflito_compensar", local)["ok"], false);
                    assert_eq!(chamar(&mut outro, "conflito_compensar", pedido)["ok"], false);
                    let lista = ok(&mut outro, "conflitos_listar", json!({}));
                    let k = lista.as_array().unwrap().iter().find(|x| x["tipo"] == "ordem_a_mais").unwrap();
                    assert!(k["acertoOrdem"].is_null(), "não oferecer novo pagamento");
                    let f = ok(&mut outro, "os_abrir", json!({"id":id}));
                    let p = &f["conferenciaAcertos"];
                    assert_ne!(p["versao"], previa["versao"]);
                    let nova = json!({"id":p["aviso"],"versao":p["versao"],"operacao":acao,"confirmado":true});
                    ok(&mut outro, "conflito_compensar", nova);
                    if let Some(ref mut r) = parcial {
                        // A nova conferência chega antes de uma das escolhas anuladas.
                        let a = outro.banco_para_teste();
                        let (registros, mais) = crate::sync::alteracoes_desde(&a.conn, 0, 1000).unwrap();
                        assert!(!mais);
                        let segunda: Vec<_> = registros
                            .into_iter()
                            .filter(|x| {
                                x.tabela == "escolha_acerto"
                                    && serde_json::from_str::<Value>(x.dados.as_deref().unwrap()).unwrap()["rodada"]
                                        == 2
                            })
                            .collect();
                        assert_eq!(segunda.len(), 1);
                        crate::sync::aplicar(&mut r.conn, &segunda).unwrap();
                        assert!(
                            contar(&r.conn, "SELECT COUNT(*) FROM ordem_acerto WHERE situacao='devolvido'", []) >= 1,
                            "o lote incompleto estornou as duas saídas"
                        );
                        assert_eq!(
                            contar(&r.conn, "SELECT COUNT(*) FROM ordem_entrega_a_mais WHERE diferenca>0", []),
                            0
                        );
                        trocar(a, r);
                        assert_eq!(contar(&r.conn,"SELECT COUNT(*) FROM ordem_acerto a JOIN escolha_acerto e ON e.id=a.escolha_id WHERE e.rodada=2 AND a.situacao='estornado'",[]),1);
                    }
                    trocar(outro.banco_para_teste(), &mut terceiro);
                    trocar(&mut terceiro, s.banco_para_teste());
                    assert!(avisos_da_troca(&terceiro.conn, "ordem_a_mais").is_empty());
                    assert_eq!(contar(&terceiro.conn, "SELECT count(*) FROM escolha_acerto", []), 3);
                    if let Some(mut c) = atrasado.take() {
                        let f = ok(&mut c, "os_abrir", json!({"id":id}));
                        let p = &f["conferenciaAcertos"];
                        let velho = json!({"id":p["aviso"],"versao":p["versao"],"operacao":acao,"confirmado":true});
                        crate::tempo::RELOGIO_DE_TESTE.with(|v| v.set(90000));
                        let resposta = chamar(&mut c, "conflito_compensar", velho);
                        crate::tempo::RELOGIO_DE_TESTE.with(|v| v.set(0));
                        assert_eq!(resposta["ok"], true, "{resposta}");
                        trocar(c.banco_para_teste(), s.banco_para_teste());
                        trocar(outro.banco_para_teste(), c.banco_para_teste());
                        for db in
                            [&c.banco_para_teste().conn, &s.banco_para_teste().conn, &outro.banco_para_teste().conn]
                        {
                            assert_eq!(contar(db, "SELECT count(*) FROM escolha_acerto", []), 4);
                            assert_eq!(contar(db,"SELECT count(*) FROM ordem_acerto a JOIN escolha_acerto e ON e.id=a.escolha_id WHERE e.rodada=2 AND a.situacao='estornado'",[]),1,"a escolha atrasada desfez a nova conferência");
                        }
                    }
                }
            }
            let a = s.banco_para_teste();
            let b = outro.banco_para_teste();
            trocar(a, b);
            trocar(a, b);
            if let Some(t) = terceiro.as_mut() {
                trocar(a, t.banco_para_teste());
                for db in [&a.conn, &b.conn, &t.banco_para_teste().conn] {
                    assert!(avisos_da_troca(db, "ordem_a_mais").is_empty());
                    for situacao in ["devolvido", "perda", "estornado"] {
                        assert_eq!(contar(db, "SELECT COUNT(*) FROM ordem_acerto WHERE situacao=?1", [situacao]), 1);
                    }
                    assert_eq!(crate::dre::detalhe(db, &Default::default(), "devolucoes").unwrap().total, "0,01");
                    assert_eq!(crate::dre::detalhe(db, &Default::default(), "outras_despesas").unwrap().total, "0,01");
                    assert_eq!(comissao(db), antes);
                    assert_eq!(contar(db, "SELECT COUNT(*) FROM conta_receber", []), 0);
                }
                continue;
            }
            let sessao = caixa::sessao_aberta(&a.conn, &a.dispositivo).unwrap().unwrap().id;
            for banco in [&*a, &*b] {
                let db = &banco.conn;
                assert!(avisos_da_troca(db, "ordem_a_mais").is_empty());
                assert_eq!(contar(db,"SELECT count(*) FROM sync_conflito WHERE resolvido_em IS NULL AND tipo='registro' AND tabela IN ('vale','ordem_acerto','escolha_acerto')",[]),0,"conferência já tratada na ordem não deve virar outro conflito");
                let ficha = json!(crate::oficina::ficha(db, &id).unwrap());
                let acertos = ficha["acertos"].as_array().unwrap();
                assert_eq!(acertos.len(), 2);
                assert!(ficha["conferenciaAcertos"].is_null());
                assert_eq!(
                    acertos.iter().filter(|x| x["situacao"] == if perda { "perda" } else { "estornado" }).count(),
                    1
                );
                assert_eq!(contar(db, "SELECT SUM(total) FROM venda WHERE ordem_id=?1", [&id]), 60000);
                assert_eq!(comissao(db), antes);
                assert_eq!(contar(db, "SELECT COUNT(*) FROM conta_receber", []), 0);
                assert_eq!(
                    contar(db, "SELECT COUNT(*) FROM vale WHERE cancelado_em IS NULL", []),
                    i64::from(perda && forma == "vale")
                );
                assert_eq!(
                    caixa::resumo(db, &sessao).unwrap().esperado_dinheiro,
                    100 - i64::from(perda && forma == "dinheiro")
                );
                let dre = crate::dre::detalhe(db, &Default::default(), "devolucoes").unwrap();
                assert!(dre.total.contains("0,01"), "{}", dre.total);
                assert_eq!(
                    crate::dre::apurar_dre(db, &Default::default()).unwrap().comercial.devolucoes,
                    2,
                    "a conferência não é uma terceira devolução"
                );
                let perdas = crate::dre::detalhe(db, &Default::default(), "outras_despesas").unwrap();
                assert_eq!(perdas.total.contains("0,01"), perda);
                let f = financeiro::fluxo(db, "", "", 30).unwrap();
                assert_eq!(f.saidas, if forma == "vale" { "0,01" } else { "0,02" });
                assert_eq!(f.entradas, if !perda && forma != "vale" { "600,01" } else { "600,00" });
                db.execute(
                    "UPDATE ordem_acerto SET quando='2026-06-10T16:00:00Z',
                         conferido_em=CASE WHEN conferido_em IS NOT NULL THEN '2026-06-11T16:00:00Z' END
                        WHERE ordem_id=?1",
                    [&id],
                )
                .unwrap();
                for (dia, esperado) in [("2026-06-10", "0,02"), ("2026-06-11", "-0,01")] {
                    let filtro = crate::dre::Filtro {
                        periodo: "personalizado".into(),
                        de: dia.into(),
                        ate: dia.into(),
                        ..Default::default()
                    };
                    let dre = crate::dre::apurar_dre(db, &filtro).unwrap();
                    let detalhe = crate::dre::detalhe(db, &filtro, "devolucoes").unwrap();
                    assert_eq!(dre.comercial.devolucoes_valor, esperado, "resumo do dia {dia}");
                    assert_eq!(
                        dre.comercial.devolucoes,
                        if dia == "2026-06-10" { 2 } else { 0 },
                        "quantidade do dia {dia}"
                    );
                    assert_eq!(detalhe.total, esperado, "detalhe do dia {dia}");
                    assert!(crate::dre::html(db, &filtro).unwrap().contains(esperado));
                }
            }
            continue;
        }
        let a = s.banco_para_teste();
        trocar(a, &mut b);
        trocar(a, &mut b);
        let sessao = caixa::sessao_aberta(&a.conn, &a.dispositivo).unwrap().unwrap().id;
        for banco in [&*a, &b] {
            let db = &banco.conn;
            let ficha = json!(crate::oficina::ficha(db, &id).unwrap());
            let acertos = ficha["acertos"].as_array().unwrap();
            assert_eq!(acertos.len(), 1);
            assert_eq!(acertos[0]["valor"], "0,01");
            assert_eq!(acertos[0]["forma"], forma);
            assert_eq!(contar(db, "SELECT SUM(total) FROM venda WHERE ordem_id=?1", [&id]), 60000);
            assert_eq!(comissao(db), antes);
            assert_eq!(contar(db, "SELECT COUNT(*) FROM devolucao", []), 0);
            assert_eq!(contar(db, "SELECT COALESCE(SUM(saldo),0) FROM vale_saldo", []), i64::from(forma == "vale"));
            assert_eq!(caixa::resumo(db, &sessao).unwrap().esperado_dinheiro, 100 - i64::from(forma == "dinheiro"));
            let fluxo = financeiro::fluxo(db, "", "", 30).unwrap();
            assert_eq!(fluxo.saidas, if forma == "vale" { "0,00" } else { "0,01" });
            for (pessoa, total) in [(String::new(), 1), (l.u.clone(), 0)] {
                let filtro = crate::dre::Filtro { periodo: "hoje".into(), vendedor_id: pessoa, ..Default::default() };
                let dre = crate::dre::detalhe(db, &filtro, "devolucoes").unwrap();
                assert_eq!(dre.itens.len(), total, "DRE da loja e do vendedor");
                if total == 1 {
                    assert_eq!(dre.itens[0].origem_id, id);
                    assert!(dre.itens[0].valor.contains("0,01"));
                }
            }
            assert!(avisos_da_troca(db, "ordem_a_mais").is_empty());
        }
    }
}

#[test]
fn tro04_cliente_avulso_com_acento_confere_igual_na_venda_e_na_troca() {
    let mut l = loja();
    let id = ordem_peca(&l, "3", "");
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    c.execute("UPDATE ordem_servico SET cliente_id=NULL,cliente_nome='Álvaro   Silva' WHERE id=?1", [&id]).unwrap();
    caixa::abrir(c, d, &l.u, "Um", "0").unwrap();
    let mut v = VendaEntrada {
        itens: vendas::os_para_venda(c, &id).unwrap().itens,
        cliente_nome: "álvaro Silva".into(),
        os_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "300")],
        ..Default::default()
    };
    v.itens[0].quantidade = "1".into();
    let venda = vendas::concluir(c, d, &l.u, &v).unwrap();
    assert_eq!(texto(c, "SELECT ordem_id FROM venda WHERE id=?1", [&venda]), id);
    assert!(avisos_da_troca(c, "ordem_a_mais").is_empty(), "mesmo cliente");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    assert!(avisos_da_troca(&b.conn, "ordem_a_mais").is_empty());
    b.conn.execute("UPDATE ordem_servico SET cliente_nome='Alvaro Silva' WHERE id=?1", [&id]).unwrap();
    assert_eq!(avisos_da_troca(&b.conn, "ordem_a_mais").len(), 1, "a venda não ignora o acento");
}

#[test]
fn tro04_cliente_do_saldo_editado_depois_da_venda() {
    let mut l = loja();
    let id = ordem_peca(&l, "3", "");
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Um", "0").unwrap();
    let mut v = VendaEntrada {
        itens: vendas::os_para_venda(c, &id).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "300")],
        ..Default::default()
    };
    v.itens[0].quantidade = "1".into();
    let venda = vendas::concluir(c, d, &l.u, &v).unwrap();
    let saldo = crate::oficina::ficha(c, &id).unwrap();
    let ordem = crate::oficina::Entrada {
        id: id.clone(),
        versao_saldo: saldo.versao_saldo,
        cliente_nome: "Outro cliente".into(),
        defeito: "Teste".into(),
        veiculo: "Oficina".into(),
        itens: vec![crate::oficina::ItemEntradaOs {
            tipo: "peca".into(),
            produto_id: l.peca.clone(),
            quantidade: "2".into(),
            preco: "300".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    crate::oficina::salvar(c, d, &l.u, &ordem).unwrap();
    assert!(avisos_da_troca(c, "ordem_a_mais").is_empty(), "edição só do saldo no mesmo caixa");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        assert_eq!(texto(&db.conn, "SELECT cliente_id FROM venda WHERE id=?1", [&venda]), l.cliente);
        assert_eq!(texto(&db.conn, "SELECT cliente_nome FROM ordem_servico WHERE id=?1", [&id]), "Outro cliente");
        assert!(avisos_da_troca(&db.conn, "ordem_a_mais").is_empty());
    }
}

#[test]
fn tro04_cliente_mudou_no_outro_caixa_durante_a_entrega() {
    let mut l = loja();
    let id = ordem_peca(&l, "1", "");
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut l.b, &mut b);
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Um", "0").unwrap();
    let v = VendaEntrada {
        itens: vendas::os_para_venda(c, &id).unwrap().itens,
        cliente_id: l.cliente.clone(),
        os_id: id.clone(),
        tabela: 1,
        pagamentos: vec![pg("pix", "300")],
        ..Default::default()
    };
    let venda = vendas::concluir(c, d, &l.u, &v).unwrap();
    // A outra estação não sabe da venda. O item permaneceu idêntico.
    b.conn
        .execute("UPDATE ordem_servico SET cliente_id=NULL,cliente_nome='Cliente avulso' WHERE id=?1", [&id])
        .unwrap();
    b.conn.execute("UPDATE ordem_servico SET cliente_nome='Outro cliente' WHERE id=?1", [&id]).unwrap();
    trocar(&mut l.b, &mut b);
    for db in [&l.b, &b] {
        let c = &db.conn;
        assert_eq!(texto(c, "SELECT cliente_id FROM venda WHERE id=?1", [&venda]), l.cliente);
        let diferente = contar(c, "SELECT cliente_id IS NULL FROM ordem_servico WHERE id=?1", [&id]);
        assert_eq!(diferente, 1);
        let avisos = avisos_da_troca(c, "ordem_a_mais");
        assert_eq!(avisos.len(), diferente as usize, "a ordem e a venda são de clientes distintos");
        if diferente == 1 {
            assert!(avisos[0].contains("cliente"));
        }
    }
}

#[test]
fn tro03_acerto_da_conta_e_escolha_so_entram_juntos() {
    let (mut a, mut b, mut c, ch, contas) = tres_usos_do_cheque();
    trocar(a.banco_para_teste(), c.banco_para_teste());
    trocar(a.banco_para_teste(), b.banco_para_teste());
    let antes = contar(&a.banco_para_teste().conn, "SELECT MAX(seq) FROM alteracao", []);
    escolher_deposito(&mut a, &ch, 0);
    let (lista, mais) = crate::sync::alteracoes_desde(&a.banco_para_teste().conn, antes, 100).unwrap();
    assert!(!mais);
    for alt in &lista {
        let db = &mut b.banco_para_teste().conn;
        crate::sync::aplicar(db, std::slice::from_ref(alt)).unwrap();
        let ativos =
            contar(db, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND estornado_em IS NULL", [&ch]);
        let pago = contar(db, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [contas[0].as_str().unwrap()]);
        let repasse =
            contar(db, "SELECT COUNT(*) FROM repasse_cheque WHERE cheque_id=?1 AND estornado_em IS NULL", [&ch]);
        let estado = (ativos, pago, repasse);
        assert!(
            estado == (2, 15000, 1) || estado == (1, 0, 0),
            "estado parcial após receber {} {estado:?}",
            alt.tabela
        );
    }
    let p = ok(&mut b, "cheques_painel", json!({"conferirId":ch}));
    assert_eq!(p["usos"].as_array().unwrap().len(), 1);
}

#[test]
pub(crate) fn tro03_desfazer_creditos_distintos_do_mesmo_pagamento_sem_rede() {
    for extra in [0, 100] {
        let l = loja();
        let (c, d) = (&l.b.conn, &l.b.dispositivo);
        c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
        caixa::abrir(c, d, &l.u, "Primeiro", "0").unwrap();
        let cheques = ["000701", "000702"].map(|numero| {
            let venda = vender(&l, d, "1", vec![pg("cheque", "300")], Some(numero));
            texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&venda])
        });
        let mut f = pessoas::ficha_nova(c, "fornecedor").unwrap();
        f.nome = "Fornecedor de teste".into();
        let fornecedor = pessoas::salvar(c, d, &l.u, &f).unwrap();
        let mut a = crate::Servico::com_banco_para_teste(l.b);
        let login = json!({"id":l.u,"senha":"12345678"});
        ok(&mut a, "entrar", login.clone());
        let contas = ok(
            &mut a,
            "pagar_lancar",
            json!({"fornecedorId":fornecedor,"descricao":"Primeiras","valor":"300","parcelas":2}),
        );
        let ultima = ok(
            &mut a,
            "pagar_lancar",
            json!({"fornecedorId":fornecedor,"descricao":"Terceira","valor":(300+extra).to_string(),"parcelas":1}),
        );
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login);
        for (i, ch) in cheques.iter().enumerate() {
            ok(
                &mut a,
                "cheque_repassar",
                json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[i],"valor":"150"}]}),
            );
            ok(&mut b, "cheque_depositar", json!({"id":ch,"conta":l.banco}));
        }
        ok(&mut a, "pagar_pagar", json!({"contaId":ultima[0],"forma":"pix","origem":l.banco,"credito":"300"}));
        trocar(a.banco_para_teste(), b.banco_para_teste());
        escolher_deposito(&mut a, &cheques[0], 0);
        escolher_deposito(&mut b, &cheques[1], 0);
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            let c = &s.banco_para_teste().conn;
            assert_eq!(
                contar(c, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [ultima[0].as_str().unwrap()]),
                extra * 100,
                "só a parte paga fora do crédito continua quitada"
            );
            assert_eq!(contar(c, "SELECT COUNT(*) FROM uso_credito_fornecedor WHERE estornado_em IS NULL", []), 0);
            assert_eq!(contar(c, "SELECT COUNT(*) FROM repasse_sem_cheque", []), 0);
            assert!(avisos_da_troca(c, "deposito_repetido").is_empty());
        }
    }
}

#[test]
fn tro03_repasse_nao_vira_simples_no_meio_da_troca() {
    let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    ok(&mut b, "cheque_depositar", json!({"id":ch,"conta":conta}));
    let antes = contar(&a.banco_para_teste().conn, "SELECT MAX(seq) FROM alteracao", []);
    ok(
        &mut a,
        "cheque_repassar",
        json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[0],"valor":"150"}]}),
    );
    let (lista, mais) = crate::sync::alteracoes_desde(&a.banco_para_teste().conn, antes, 100).unwrap();
    assert!(!mais);
    for alt in &lista {
        crate::sync::aplicar(&mut b.banco_para_teste().conn, std::slice::from_ref(alt)).unwrap();
        let p = ok(&mut b, "cheques_painel", json!({"conferirId":ch}));
        let usos = p["usos"].as_array().unwrap();
        if let Some(repasse) = usos.iter().find(|u| u["tipo"] == "repasse") {
            assert_eq!(repasse["afetadas"].as_array().unwrap().len(), 1, "não oferecer repasse incompleto");
        }
    }
    let p = ok(&mut b, "cheques_painel", json!({"conferirId":ch}));
    assert_eq!(p["usos"].as_array().unwrap().len(), 2);
}

#[test]
fn tro03_carteira_com_deposito_ativo_exige_conferencia() {
    let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    for s in [&mut a, &mut b] {
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
    }
    ok(&mut a, "cheque_desfazer", json!({"id":ch}));
    trocar(a.banco_para_teste(), b.banco_para_teste());
    let depositos =
        "SELECT SUM(valor) FROM movimento_conta WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NULL";
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "carteira");
        assert_eq!(contar(c, depositos, [&ch]), 30000);
        assert_eq!(avisos_da_troca(c, "deposito_repetido").len(), 1);
        for (cmd, dados) in [
            ("cheque_depositar", json!({"id":ch,"conta":conta})),
            ("cheque_repassar", json!({"id":ch,"motivo":"Outro destino"})),
            (
                "cheque_repassar",
                json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[0],"valor":"150"}]}),
            ),
            ("cheque_devolver", json!({"id":ch,"motivo":"Teste"})),
        ] {
            let r = chamar(s, cmd, dados);
            assert_eq!(r["campo"], "manterUso", "{cmd}: {r}");
        }
        let c = &s.banco_para_teste().conn;
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "carteira");
        assert_eq!(contar(c, depositos, [&ch]), 30000);
        let venda = texto(c, "SELECT venda_id FROM cheque WHERE id=?1", [&ch]);
        let u = texto(c, "SELECT id FROM usuario WHERE gerente=1 LIMIT 1", []);
        assert!(cheques::cancelar_de(c, &u, "venda_id", &venda).is_err());
        assert!(cheques::entregar_na_devolucao(c, &ch, "nao-entregar", &u, &crate::tempo::agora()).is_err());
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 2);
        assert!(p["usos"].as_array().unwrap().iter().any(|u| u["tipo"] == "carteira"));
    }
    escolher_deposito(&mut a, &ch, 0);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "depositado");
        assert_eq!(contar(c, depositos, [&ch]), 30000);
        assert!(avisos_da_troca(c, "deposito_repetido").is_empty());
    }
}

#[test]
fn tro03_repasse_simples_chega_depois_da_escolha() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let conta = texto(&a.banco_para_teste().conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut copiar = || {
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login.clone());
        b
    };
    let mut b = copiar();
    let mut c = copiar();
    ok(&mut c, "cheque_repassar", json!({"id":ch,"motivo":"Entrega anterior"}));
    for s in [&mut a, &mut b] {
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    escolher_deposito(&mut a, &ch, 0);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    trocar(a.banco_para_teste(), c.banco_para_teste());
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut c, &mut b] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 2, "o repasse sem contas chegou depois");
        assert_eq!(avisos_da_troca(&s.banco_para_teste().conn, "deposito_repetido").len(), 1);
    }
    escolher_deposito(&mut a, &ch, 0);
    trocar(a.banco_para_teste(), c.banco_para_teste());
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b, &mut c] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 1);
        assert!(avisos_da_troca(&s.banco_para_teste().conn, "deposito_repetido").is_empty());
    }
}

#[test]
fn tro03_devolver_nao_substitui_a_escolha_do_gerente() {
    let (mut a, _b, _c, ch, _) = tres_usos_do_cheque();
    let d = json!({"id":ch, "motivo":"Teste da devolução sem depósito escolhido"});
    let r = chamar(&mut a, "cheque_devolver", d.clone());
    assert_eq!(r["campo"], "manterUso", "{r}");
    let c = &a.banco_para_teste().conn;
    assert_eq!(
        contar(c, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND tipo='cheque_devolvido'", [&ch]),
        0
    );
    escolher_deposito(&mut a, &ch, 1);
    ok(&mut a, "cheque_devolver", d);
}

#[test]
fn tro03_dois_gerentes_mantem_o_mesmo_deposito() {
    let (mut a, mut b, _c, ch, _) = tres_usos_do_cheque();
    escolher_deposito(&mut a, &ch, 1);
    escolher_deposito(&mut b, &ch, 1);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["novaConferencia"], false);
        assert_eq!(p["usos"].as_array().unwrap().len(), 1);
        assert!(avisos_da_troca(&s.banco_para_teste().conn, "deposito_repetido").is_empty());
    }
}

#[test]
fn tro03_dois_depositos_e_repasse_com_decisoes_opostas() {
    let (mut a, mut b, mut c, ch, contas) = tres_usos_do_cheque();
    let conta = texto(&c.banco_para_teste().conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    ok(&mut c, "pagar_pagar", json!({"contaId":contas[1],"forma":"pix","origem":conta,"credito":"100"}));
    ok(&mut c, "pagar_pagar", json!({"contaId":contas[2],"forma":"pix","origem":conta,"credito":"50","valor":"50"}));
    trocar(a.banco_para_teste(), c.banco_para_teste());
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for (i, s) in [&mut a, &mut b].into_iter().enumerate() {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 3);
        escolher_deposito(s, &ch, i);
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    trocar(a.banco_para_teste(), c.banco_para_teste());
    for s in [&mut a, &mut b, &mut c] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().iter().filter(|u| u["tipo"] == "deposito").count(), 2);
        assert_eq!(p["novaConferencia"], true);
        assert_eq!(p["usos"].as_array().unwrap().len(), 3, "o gerente precisa poder manter o repasse");
        let db = &s.banco_para_teste().conn;
        let pago =
            |i: usize| contar(db, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [contas[i].as_str().unwrap()]);
        assert_eq!((pago(0), pago(1), pago(2)), (15000, 15000, 5000));
    }
    let p = ok(&mut c, "cheques_painel", json!({"conferirId":ch}));
    let manter = p["usos"].as_array().unwrap().iter().find(|u| u["tipo"] == "repasse").unwrap();
    ok(&mut c, "cheque_desfazer", json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"],"confirmado":true}));
    trocar(a.banco_para_teste(), c.banco_para_teste());
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b, &mut c] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 1);
        assert_eq!(p["novaConferencia"], false);
        let db = &s.banco_para_teste().conn;
        assert_eq!(contar(db, "SELECT COUNT(*) FROM repasse_sem_cheque", []), 0);
        assert_eq!(
            contar(db, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND estornado_em IS NULL", [&ch]),
            0
        );
    }
}

fn tres_usos_do_cheque() -> (crate::Servico, crate::Servico, crate::Servico, String, Value) {
    let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
    let conta = texto(&a.banco_para_teste().conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut copiar = || {
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login.clone());
        b
    };
    let mut b = copiar();
    let mut c = copiar();
    ok(
        &mut c,
        "cheque_repassar",
        json!({"id":ch, "fornecedorId":fornecedor,
                                          "contas":[{"contaId":contas[0],"valor":"150"}]}),
    );
    for s in [&mut a, &mut b] {
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    (a, b, c, ch, contas)
}

fn escolher_deposito(s: &mut crate::Servico, ch: &str, i: usize) {
    let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
    let manter = p["usos"].as_array().unwrap().iter().filter(|u| u["tipo"] == "deposito").nth(i).unwrap();
    ok(s, "cheque_desfazer", json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"],"confirmado":true}));
}

#[test]
fn tro03_repasse_chega_depois_da_escolha_e_muda_credito() {
    let (mut a, mut b, mut c, ch, contas) = tres_usos_do_cheque();
    escolher_deposito(&mut a, &ch, 0);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    // A ficha da escolha já avançou antes da chegada do repasse.
    a.banco_para_teste().conn.execute("UPDATE cheque SET observacoes='Conferido' WHERE id=?1", [&ch]).unwrap();
    levar(c.banco_para_teste(), a.banco_para_teste());
    let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
    assert_eq!(p["usos"].as_array().unwrap().len(), 2, "a baixa tardia deve aparecer");
    let manter = p["usos"].as_array().unwrap().iter().find(|u| u["tipo"] == "deposito").unwrap();
    let conta = texto(&c.banco_para_teste().conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    ok(&mut c, "pagar_pagar", json!({"contaId":contas[1],"forma":"pix","origem":conta,"credito":"100"}));
    levar(c.banco_para_teste(), a.banco_para_teste());
    let r = chamar(
        &mut a,
        "cheque_desfazer",
        json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"],"confirmado":true}),
    );
    assert_eq!(r["campo"], "versao");
    escolher_deposito(&mut a, &ch, 0);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    trocar(a.banco_para_teste(), c.banco_para_teste());
    for s in [&mut a, &mut b, &mut c] {
        let db = &s.banco_para_teste().conn;
        assert_eq!(contar(db, "SELECT COUNT(*) FROM repasse_sem_cheque", []), 0);
        assert_eq!(contar(db, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [contas[1].as_str().unwrap()]), 5000);
    }
}

#[test]
fn tro03_nova_conferencia_antes_de_chegar_a_ficha() {
    let (mut a, mut b, _c, ch, _) = tres_usos_do_cheque();
    escolher_deposito(&mut a, &ch, 0);
    escolher_deposito(&mut b, &ch, 1);
    for (de, para) in [(0, 1), (1, 0)] {
        let caixas = [&mut a, &mut b];
        let (lista, mais) = crate::sync::alteracoes_desde(&caixas[de].banco_para_teste().conn, 0, 1000).unwrap();
        assert!(!mais);
        for alt in lista.iter().filter(|v| v.tabela == "escolha_deposito") {
            crate::sync::aplicar(&mut caixas[para].banco_para_teste().conn, std::slice::from_ref(alt)).unwrap();
        }
        let p = ok(caixas[para], "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["novaConferencia"], false, "a escolha ainda não chegou inteira");
        crate::sync::aplicar(&mut caixas[para].banco_para_teste().conn, &lista).unwrap();
    }
    for (i, s) in [&mut a, &mut b].into_iter().enumerate() {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["novaConferencia"], true);
        escolher_deposito(s, &ch, i);
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 2);
        assert_eq!(p["novaConferencia"], true);
    }
}

#[test]
pub(crate) fn tro03_decisoes_contrarias_nao_somem_com_os_dois_depositos() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    for s in [&mut a, &mut b] {
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    let mut terceiro = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut terceiro);
    for (i, s) in [&mut a, &mut b].into_iter().enumerate() {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 2);
        ok(
            s,
            "cheque_desfazer",
            json!({"id":ch,"manterUso":p["usos"][i]["id"],
                                        "versao":p["versao"],"confirmado":true}),
        );
    }
    levar(b.banco_para_teste(), &mut terceiro);
    levar(a.banco_para_teste(), &mut terceiro);
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for db in [a.banco_para_teste(), b.banco_para_teste(), &mut terceiro] {
        let c = &db.conn;
        let ativos = contar(
            c,
            "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1
                               AND tipo='deposito_cheque' AND estornado_em IS NULL",
            [&ch],
        );
        assert_eq!(ativos, 2, "anular as duas escolhas, sem anular os depósitos");
        let avisos = avisos_da_troca(c, "deposito_repetido");
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("anuladas"));
    }
    let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
    assert_eq!(p["novaConferencia"], true);
    let manter = p["usos"][1]["id"].as_str().unwrap();
    ok(&mut a, "cheque_desfazer", json!({"id":ch,"manterUso":manter,"versao":p["versao"],"confirmado":true}));
    trocar(a.banco_para_teste(), b.banco_para_teste());
    trocar(b.banco_para_teste(), &mut terceiro);
    for db in [a.banco_para_teste(), b.banco_para_teste(), &mut terceiro] {
        assert!(avisos_da_troca(&db.conn, "deposito_repetido").is_empty());
        assert_eq!(
            contar(
                &db.conn,
                "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1
            AND tipo='deposito_cheque' AND estornado_em IS NULL AND id=?2",
                params![ch, manter]
            ),
            1
        );
    }
}

// Cada gerente mantém o uso do seu caixa, sem saber da decisão do outro. O cheque não pode ficar sem uso nenhum.
#[test]
fn tro03_decisoes_opostas_com_repasse_nao_estornam_os_dois_usos() {
    for (caso, usos) in [
        ("repasse e depósito", ["conta 0", "banco"]),
        ("depósito e repasse", ["banco", "conta 0"]),
        ("dois repasses", ["conta 0", "conta 1"]),
        ("repasse sem conta e depósito", ["pessoa", "banco"]),
        ("repasse sem conta e com conta", ["pessoa", "conta 0"]),
    ] {
        let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let banco = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login);
        for (s, uso) in [&mut a, &mut b].into_iter().zip(usos) {
            match uso {
                "banco" => ok(s, "cheque_depositar", json!({"id":ch,"conta":banco})),
                "pessoa" => ok(s, "cheque_repassar", json!({"id":ch,"motivo":"Outra pessoa"})),
                conta => {
                    let i: usize = conta[6..].parse().unwrap();
                    let contas = json!([{"contaId":contas[i],"valor":"150"}]);
                    ok(s, "cheque_repassar", json!({"id":ch,"fornecedorId":fornecedor,"contas":contas}))
                }
            };
        }
        trocar(a.banco_para_teste(), b.banco_para_teste());
        let situacao = |s: &mut crate::Servico| {
            let c = &s.banco_para_teste().conn;
            (
                contar(c, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NULL", [&ch]),
                contar(c, "SELECT COUNT(*) FROM repasse_cheque WHERE cheque_id=?1 AND estornado_em IS NULL", [&ch]),
                contar(c, "SELECT COALESCE(SUM(valor),0) FROM pagamento WHERE forma='repasse' AND estornado_em IS NULL", []),
                contar(c, "SELECT SUM(pago) FROM conta_pagar_saldo", []),
            )
        };
        let antes = situacao(&mut a);
        assert_eq!((antes.0 + antes.1, situacao(&mut b)), (2, antes), "{caso}: antes das decisões");
        let manter = |s: &mut crate::Servico, uso: &str| {
            let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
            let certo = p["usos"].as_array().unwrap().iter().find(|u| match uso {
                "banco" => u["tipo"] == "deposito",
                "pessoa" => u["tipo"] == "repasse" && u["afetadas"].as_array().unwrap().is_empty(),
                conta => u["afetadas"].to_string().contains(&format!("{}/3", conta[6..].parse::<usize>().unwrap() + 1)),
            });
            let id = &certo.unwrap_or_else(|| panic!("{caso}: sem {uso} em {p}"))["id"];
            ok(s, "cheque_desfazer", json!({"id":ch,"manterUso":id,"versao":p["versao"],"confirmado":true}));
        };
        manter(&mut a, usos[0]);
        manter(&mut b, usos[1]);
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            assert_eq!(situacao(s), antes, "{caso}: as duas escolhas se anulam e nenhum uso se perde");
            let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
            assert_eq!(
                (p["novaConferencia"].as_bool(), p["usos"].as_array().unwrap().len()),
                (Some(true), 2),
                "{caso}"
            );
            let c = &s.banco_para_teste().conn;
            let mut avisos = avisos_da_troca(c, "deposito_repetido");
            avisos.extend(avisos_da_troca(c, "repasse_sem_cheque"));
            assert!(!avisos.is_empty(), "{caso}: o gerente precisa saber que falta escolher");
        }
        manter(&mut a, usos[0]);
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            let agora = situacao(s);
            assert_eq!(
                (agora.0, agora.1),
                if usos[0] == "banco" { (1, 0) } else { (0, 1) },
                "{caso}: ficou só o escolhido"
            );
            assert_eq!(agora.3, agora.2, "{caso}: as contas valem o que o repasse pagou");
            let c = &s.banco_para_teste().conn;
            assert!(avisos_da_troca(c, "deposito_repetido").is_empty(), "{caso}");
            assert!(avisos_da_troca(c, "repasse_sem_cheque").is_empty(), "{caso}");
        }
    }
}

// Um gerente diz que o cheque está em mãos, o outro que o depósito vale: o dinheiro do depósito não some calado.
#[test]
fn tro03_carteira_de_um_lado_e_deposito_do_outro() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    for s in [&mut a, &mut b] {
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
    }
    ok(&mut a, "cheque_desfazer", json!({"id":ch}));
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for (s, tipo) in [(&mut a, "carteira"), (&mut b, "deposito")] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        let id = &p["usos"].as_array().unwrap().iter().find(|u| u["tipo"] == tipo).unwrap()["id"];
        ok(s, "cheque_desfazer", json!({"id":ch,"manterUso":id,"versao":p["versao"],"confirmado":true}));
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        let depositos = "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NULL";
        assert_eq!(contar(c, depositos, [&ch]), 1, "o depósito volta a valer");
        let ficha = texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]);
        let avisos = avisos_da_troca(c, "deposito_repetido").len();
        assert!(ficha == "depositado" || avisos == 1, "ficha em {ficha} com depósito valendo e sem aviso");
    }
}

#[test]
fn tro03_repasse_simples_ja_fechado_preserva_a_saida() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login.clone());
    ok(&mut b, "cheque_depositar", json!({"id":ch,"conta":conta}));
    ok(&mut a, "cheque_repassar", json!({"id":ch,"motivo":"Repasse simples"}));
    let db = a.banco_para_teste();
    caixa::fechar(&db.conn, &db.dispositivo, login["id"].as_str().unwrap(), "0", "").unwrap();
    trocar(a.banco_para_teste(), b.banco_para_teste());
    let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
    let manter = p["usos"].as_array().unwrap().iter().find(|u| u["tipo"] == "deposito").unwrap();
    ok(&mut a, "cheque_desfazer", json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"],"confirmado":true}));
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        let f = financeiro::fluxo(c, "", "", 30).unwrap();
        assert_eq!((f.entradas.as_str(), f.saidas.as_str()), ("600,00", "300,00"));
        assert_eq!(contar(c, "SELECT COUNT(*) FROM repasse_desfeito WHERE cheque_id=?1", [&ch]), 1);
    }
}

#[test]
fn tro03_repasses_simples_iguais_no_mesmo_segundo() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    let instante = crate::tempo::agora();
    for s in [&mut a, &mut b] {
        ok(s, "cheque_repassar", json!({"id":ch,"motivo":"Mesma pessoa"}));
        s.banco_para_teste()
            .conn
            .execute("UPDATE cheque SET situacao_em=?2 WHERE id=?1", params![ch, instante])
            .unwrap();
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        let usos = p["usos"].as_array().unwrap();
        assert_eq!(usos.len(), 2);
        assert_ne!(usos[0]["id"], usos[1]["id"]);
        assert!(usos.iter().all(|u| !u["caixa"].as_str().unwrap().is_empty()));
        assert_eq!(avisos_da_troca(&s.banco_para_teste().conn, "deposito_repetido").len(), 1);
    }
}

#[test]
fn tro03_deposito_prevalece_sobre_repasse_simples() {
    let (mut a, login, ch, _, _) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    ok(&mut b, "cheque_repassar", json!({"id":ch,"motivo":"Repasse simples"}));
    ok(&mut a, "cheque_depositar", json!({"id":ch,"conta":conta}));
    a.banco_para_teste().conn.execute("UPDATE cheque SET observacoes='Depósito' WHERE id=?1", [&ch]).unwrap();
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "depositado");
        let avisos = avisos_da_troca(c, "deposito_repetido");
        assert_eq!(avisos.len(), 1, "o depósito prevaleceu sobre o repasse simples");
        assert!(avisos[0].contains("repasse"));
        let generico: i64 = c
            .query_row(
                "SELECT id FROM sync_conflito WHERE tipo='registro' AND tabela='cheque' AND resolvido_em IS NULL
           AND json_extract(dados_perdeu,'$.situacao')='repassado'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let u = texto(c, "SELECT id FROM usuario WHERE gerente=1 LIMIT 1", []);
        crate::sync::resolver_conflito(c, generico, false, &u).unwrap();
        assert_eq!(avisos_da_troca(c, "deposito_repetido").len(), 1, "o aviso financeiro exige conferência própria");
        let p = ok(s, "cheques_painel", json!({"conferirId":ch}));
        let manter = p["usos"].as_array().expect("escolha do gerente").iter().find(|u| u["tipo"] == "repasse").unwrap();
        ok(s, "cheque_desfazer", json!({"id":ch, "manterUso":manter["id"], "versao":p["versao"], "confirmado":true}));
        assert_eq!(texto(&s.banco_para_teste().conn, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "repassado");
        ok(s, "cheque_desfazer", json!({"id":ch}));
        ok(s, "cheque_depositar", json!({"id":ch,"conta":conta}));
        assert!(
            avisos_da_troca(&s.banco_para_teste().conn, "deposito_repetido").is_empty(),
            "depósito novo depois do estorno"
        );
    }
}

#[test]
fn tro03_um_caixa_depositou_e_o_outro_repassou() {
    let (mut a, login, ch, f, contas) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    ok(&mut a, "cheque_depositar", json!({"id":ch,"conta":conta}));
    ok(&mut b, "cheque_repassar", json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":contas[0],"valor":"150"}]}));
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let c = &s.banco_para_teste().conn;
        let avisos = avisos_da_troca(c, "deposito_repetido");
        let outros = avisos_da_troca(c, "repasse_sem_cheque");
        assert_eq!(contar(c,"SELECT SUM(valor) FROM movimento_conta WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NULL",[&ch]),30000);
        assert_eq!(
            contar(c, "SELECT SUM(valor) FROM pagamento WHERE forma='repasse' AND estornado_em IS NULL", []),
            15000
        );
        assert_eq!(avisos.len() + outros.len(), 1, "um aviso para o dinheiro do cheque");
        if !avisos.is_empty() {
            assert!(avisos[0].contains("repasse"));
        }
    }
}

#[test]
fn tro03_terceiro_deposito_muda_a_confirmacao_antes_da_conferencia() {
    let (mut a, _, ch, _, _) = preparar_repasse();
    let conta = texto(&a.banco_para_teste().conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
    ok(&mut a, "cheque_depositar", json!({"id":ch,"conta":conta}));
    let c = &a.banco_para_teste().conn;
    let outro = |c: &Connection, id: &str| {
        c.execute(
            "INSERT INTO movimento_conta (id,conta_id,data,valor,tipo,origem_id,criado_em,dispositivo)
            SELECT ?2,conta_id,data,valor,tipo,origem_id,criado_em,?2 FROM movimento_conta
            WHERE origem_id=?1 AND tipo='deposito_cheque' LIMIT 1",
            [ch.as_str(), id],
        )
        .unwrap();
    };
    outro(c, "segundo");
    crate::sync::verificar_depois(c).unwrap();
    let k = crate::sync::conflitos(c).unwrap().into_iter().find(|k| k.tipo == "deposito_repetido").unwrap();
    outro(c, "terceiro");
    let d = json!({"id":k.id,"usar":false,"versao":k.versao,"confirmado":true});
    let r = chamar(&mut a, "conflito_resolver", d);
    assert_eq!(r["campo"], "versao", "{r}");
    let c = &a.banco_para_teste().conn;
    assert_eq!(contar(c, "SELECT COUNT(*) FROM sync_conflito WHERE id=?1 AND resolvido_em IS NULL", [k.id]), 1);
    let atual = crate::sync::conflitos(c).unwrap().into_iter().find(|a| a.id == k.id).unwrap();
    assert_ne!(atual.versao, k.versao);
    ok(&mut a, "conflito_resolver", json!({"id":k.id,"usar":false,"versao":atual.versao,"confirmado":true}));
    let c = &a.banco_para_teste().conn;
    assert!(avisos_da_troca(c, "deposito_repetido").is_empty());
    assert_eq!(contar(c, "SELECT COUNT(*) FROM sync_resolucao WHERE perdeu LIKE '%terceiro%'", []), 1);
}

#[test]
fn tro03_deposito_repetido_no_mesmo_banco_ou_em_dois() {
    for diferente in [false, true] {
        let (mut a, login, ch, _, _) = preparar_repasse();
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login);
        ok(&mut a, "cheque_depositar", json!({"id":ch,"conta":conta}));
        assert!(avisos_da_troca(&a.banco_para_teste().conn, "deposito_repetido").is_empty());
        let outra = if diferente { "caixa-geral" } else { &conta };
        ok(&mut b, "cheque_depositar", json!({"id":ch,"conta":outra}));
        let (x, y) = (a.banco_para_teste(), b.banco_para_teste());
        if diferente {
            trocar(y, x);
        } else {
            trocar(x, y);
        }
        for db in [x, y] {
            let sql = "FROM movimento_conta WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NULL";
            assert_eq!(contar(&db.conn, &format!("SELECT COUNT(*) {sql}"), [&ch]), 2);
            assert_eq!(contar(&db.conn, &format!("SELECT SUM(valor) {sql}"), [&ch]), 60000);
            let avisos = avisos_da_troca(&db.conn, "deposito_repetido");
            assert_eq!(avisos.len(), 1, "dois depósitos ainda valendo");
            assert!(avisos[0].contains("000707") && avisos[0].contains("Sicoob"));
        }
        let sem_escolha = chamar(&mut a, "cheque_desfazer", json!({"id":ch}));
        assert_eq!(sem_escolha["campo"], "manterUso", "{sem_escolha}");
        let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().unwrap().len(), 2);
        let manter = &p["usos"][usize::from(diferente)];
        assert_eq!(manter["tipo"], "deposito");
        assert!(manter["quando"].as_str().unwrap().contains('/'), "mostrar data brasileira na escolha");
        let mut d = json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"]});
        assert_eq!(chamar(&mut a, "cheque_desfazer", d.clone())["ok"], false);
        d["confirmado"] = json!(true);
        ok(&mut a, "cheque_desfazer", d.clone());
        assert_eq!(chamar(&mut a, "cheque_desfazer", d)["ok"], false);
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            let c = &s.banco_para_teste().conn;
            assert_eq!(texto(c, "SELECT situacao FROM cheque WHERE id=?1", [&ch]), "depositado");
            assert_eq!(
                contar(
                    c,
                    "SELECT COUNT(*) FROM movimento_conta m JOIN cheque c ON m.origem_id=c.id
                WHERE c.id=?1 AND m.tipo='deposito_cheque' AND m.estornado_em IS NULL AND m.conta_id=c.conta_loja_id
                  AND m.id=?2",
                    params![ch, manter["id"].as_str().unwrap()]
                ),
                1
            );
            assert!(avisos_da_troca(c, "deposito_repetido").is_empty());
            assert_eq!(
                contar(
                    c,
                    "SELECT COUNT(*) FROM movimento_conta
                   WHERE origem_id=?1 AND tipo='deposito_cheque' AND estornado_em IS NOT NULL",
                    [&ch]
                ),
                1
            );
        }
    }
}

fn preparar_repasse() -> (crate::Servico, Value, String, String, Value) {
    let l = loja();
    let (conn, d) = (&l.b.conn, &l.b.dispositivo);
    conn.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    caixa::abrir(conn, d, &l.u, "Caixa A", "0").unwrap();
    let venda = vender(&l, d, "1", vec![pg("cheque", "300")], Some("000707"));
    let ch = texto(conn, "SELECT id FROM cheque WHERE venda_id=?1", &[&venda]);
    let mut f = pessoas::ficha_nova(conn, "fornecedor").unwrap();
    f.nome = "Fornecedor sintético".into();
    let fornecedor = pessoas::salvar(conn, d, &l.u, &f).unwrap();
    let mut a = crate::Servico::com_banco_para_teste(l.b);
    let login = json!({"id":l.u,"senha":"12345678"});
    ok(&mut a, "entrar", login.clone());
    let contas =
        ok(&mut a, "pagar_lancar", json!({"fornecedorId":fornecedor,"descricao":"Pedido","valor":"450","parcelas":3}));
    (a, login, ch, fornecedor, contas)
}

#[test]
fn din09_mesmo_cheque_na_mesma_conta_nao_oferece_estorno_avulso() {
    let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    for s in [&mut a, &mut b] {
        ok(
            s,
            "cheque_repassar",
            json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[0],"valor":"150"}]}),
        );
    }
    trocar(a.banco_para_teste(), b.banco_para_teste());
    for s in [&mut a, &mut b] {
        let db = &s.banco_para_teste().conn;
        let avisos = avisos_da_troca(db, "pago_a_mais");
        assert_eq!(avisos.len(), 1);
        assert!(avisos[0].contains("Cheques"), "{}", avisos[0]);
        assert_eq!(contar(db, "SELECT COUNT(*) FROM pagamento WHERE estornado_em IS NULL", []), 2);
    }
}

#[test]
fn din09_alerta_para_repasse_do_mesmo_cheque_em_duas_contas() {
    for inverter in [false, true] {
        let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login);
        for (i, s) in [&mut a, &mut b].into_iter().enumerate() {
            ok(
                s,
                "cheque_repassar",
                json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[i],"valor":"150"}]}),
            );
        }
        let (x, y) = (a.banco_para_teste(), b.banco_para_teste());
        if inverter {
            trocar(y, x)
        } else {
            trocar(x, y)
        }
        let conferir = |s: &mut crate::Servico, quantos: usize| {
            let conn = &s.banco_para_teste().conn;
            crate::sync::verificar_depois(conn).unwrap();
            let conflitos = crate::sync::conflitos(conn).unwrap();
            let itens: Vec<_> =
                conflitos.iter().filter(|c| c.tipo == "repasse_sem_cheque" && c.resolvido.is_empty()).collect();
            assert_eq!(itens.len(), 1, "uma baixa sem o repasse correspondente");
            assert!(itens[0].texto.contains("000707") && itens[0].texto.contains("150,00"));
            assert_eq!(
                contar(conn, "SELECT COUNT(*) FROM pagamento WHERE forma='repasse' AND estornado_em IS NULL", []),
                quantos as i64
            );
        };
        conferir(&mut a, 2);
        conferir(&mut b, 2);
        let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
        assert_eq!(p["usos"].as_array().expect("dois repasses").len(), 2);
        let repasse = texto(
            &a.banco_para_teste().conn,
            "SELECT repasse_id FROM pagamento WHERE conta_pagar_id=?1",
            [contas[usize::from(inverter)].as_str().unwrap()],
        );
        ok(&mut a, "cheque_desfazer", json!({"id":ch, "manterUso":repasse, "versao":p["versao"], "confirmado":true}));
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            let c = &s.banco_para_teste().conn;
            assert!(avisos_da_troca(c, "repasse_sem_cheque").is_empty());
            assert_eq!(
                contar(c, "SELECT COUNT(*) FROM pagamento WHERE forma='repasse' AND estornado_em IS NULL", []),
                1
            );
            assert_eq!(texto(c, "SELECT repasse_id FROM cheque WHERE id=?1", [&ch]), repasse);
            assert_eq!(contar(c, "SELECT saldo FROM credito_fornecedor WHERE cheque_id=?1", [&ch]), 15000);
        }
    }
}

#[test]
fn tro03_credito_usado_so_reabre_a_parte_do_cheque_recusado() {
    for fica_deposito in [true, false] {
        let (mut a, login, ch, f, contas) = preparar_repasse();
        let mut b = Banco::em_memoria().unwrap();
        trocar(a.banco_para_teste(), &mut b);
        let conta = texto(&b.conn, "SELECT id FROM conta_loja WHERE tipo='banco'", []);
        let mut b = crate::Servico::com_banco_para_teste(b);
        ok(&mut b, "entrar", login);
        ok(&mut a, "cheque_depositar", json!({"id":ch,"conta":conta}));
        ok(&mut b, "cheque_repassar", json!({"id":ch,"fornecedorId":f,"contas":[{"contaId":contas[0],"valor":"150"}]}));
        ok(&mut b, "pagar_pagar", json!({"contaId":contas[1],"forma":"pix","origem":conta,"credito":"100"}));
        trocar(a.banco_para_teste(), b.banco_para_teste());
        let p = ok(&mut a, "cheques_painel", json!({"conferirId":ch}));
        let itens = p["usos"].as_array().expect("depósito e repasse");
        assert_eq!(itens.len(), 2);
        let repasse = itens.iter().find(|u| u["tipo"] == "repasse").unwrap();
        assert_eq!(repasse["afetadas"].as_array().unwrap().len(), 2);
        assert!(repasse["afetadas"].to_string().contains("100,00"));
        let manter = itens.iter().find(|u| (u["tipo"] == "deposito") == fica_deposito).unwrap();
        let d = json!({"id":ch,"manterUso":manter["id"],"versao":p["versao"],"confirmado":true});
        let antes = contar(&a.banco_para_teste().conn, "SELECT COUNT(*) FROM caixa_movimento", []);
        ok(&mut a, "cheque_desfazer", d);
        trocar(a.banco_para_teste(), b.banco_para_teste());
        for s in [&mut a, &mut b] {
            let c = &s.banco_para_teste().conn;
            let pago =
                |i: usize| contar(c, "SELECT pago FROM conta_pagar_saldo WHERE id=?1", [contas[i].as_str().unwrap()]);
            assert_eq!(pago(0), if fica_deposito { 0 } else { 15000 });
            assert_eq!(pago(1), if fica_deposito { 5000 } else { 15000 });
            assert_eq!(contar(c, "SELECT COUNT(*) FROM caixa_movimento", []), antes);
            assert_eq!(
                contar(c, "SELECT COUNT(*) FROM movimento_conta WHERE origem_id=?1 AND estornado_em IS NULL", [&ch]),
                i64::from(fica_deposito)
            );
            assert_eq!(contar(c, "SELECT COUNT(*) FROM repasse_sem_cheque", []), 0);
            assert!(avisos_da_troca(c, "deposito_repetido").is_empty());
        }
    }
}

fn conferir_credito_em_dois_caixas(desfaz: bool, inverter: bool) {
    let (mut a, login, ch, fornecedor, contas) = preparar_repasse();
    ok(
        &mut a,
        "cheque_repassar",
        json!({"id":ch,"fornecedorId":fornecedor,"contas":[{"contaId":contas[0],"valor":"150"}]}),
    );
    let mut b = Banco::em_memoria().unwrap();
    trocar(a.banco_para_teste(), &mut b);
    let mut b = crate::Servico::com_banco_para_teste(b);
    ok(&mut b, "entrar", login);
    for s in [&mut a, &mut b] {
        assert_eq!(ok(s, "pagar_painel", json!({}))["creditos"][0]["valor"], "150,00");
    }
    let pagamento = |i: usize| json!({"contaId":contas[i],"forma":"pix","credito":"150"});
    if desfaz {
        ok(&mut a, "cheque_desfazer", json!({"id":ch}));
    } else {
        ok(&mut a, "pagar_pagar", pagamento(1));
    }
    let ficha = ok(&mut b, "pagar_pagar", pagamento(2));
    let juntar = |a: &mut crate::Servico, b: &mut crate::Servico| {
        let (x, y) = (a.banco_para_teste(), b.banco_para_teste());
        if inverter {
            trocar(y, x)
        } else {
            trocar(x, y)
        }
    };
    juntar(&mut a, &mut b);
    let conferir = |s: &mut crate::Servico, esperado: usize| {
        let conn = &s.banco_para_teste().conn;
        crate::sync::verificar_depois(conn).unwrap();
        let conflitos = crate::sync::conflitos(conn).unwrap();
        let creditos: Vec<_> =
            conflitos.iter().filter(|c| c.tipo == "credito_fornecedor_a_mais" && c.resolvido.is_empty()).collect();
        assert_eq!(creditos.len(), esperado, "desfez={desfaz},inverteu={inverter}");
        if let Some(k) = creditos.first() {
            assert!(
                k.texto.contains("000707") && k.texto.contains("Fornecedor sintético") && k.texto.contains("150,00"),
                "{}",
                k.texto
            );
            assert!(k.compensacao.is_empty() && !k.pode_usar);
            assert_eq!(
                contar(conn, "SELECT COUNT(*) FROM pagamento WHERE credito>0 AND estornado_em IS NULL", []),
                if desfaz { 1 } else { 2 }
            );
        }
    };
    conferir(&mut a, 1);
    conferir(&mut b, 1);
    ok(&mut b, "pagamento_estornar", json!({"id":ficha["pagamentos"][0]["id"],"motivo":"Conferido pelo gerente"}));
    juntar(&mut a, &mut b);
    conferir(&mut a, 0);
    conferir(&mut b, 0);
}

#[test]
fn din09_dois_caixas_usam_o_mesmo_credito_em_contas_distintas() {
    for inverter in [false, true] {
        conferir_credito_em_dois_caixas(false, inverter)
    }
}

#[test]
fn din09_um_caixa_desfaz_o_repasse_outro_usa_o_credito() {
    for inverter in [false, true] {
        conferir_credito_em_dois_caixas(true, inverter)
    }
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

/// Leitura final da dev.4: a ficha também não passa a peça com estoque quebrado para uma unidade inteira. Antes gravava, e
/// o resto (0,350) não se vendia mais.
#[test]
fn leitura_final_a_ficha_nao_deixa_resto_de_estoque_preso() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let mut ficha = produtos::ficha_nova(c).unwrap();
    ficha.nome = "Mangueira de ar".into();
    ficha.unidade = "MT".into();
    ficha.precos[0].preco = "10,00".into();
    ficha.estoque_inicial = "2,350".into();
    let id = produtos::salvar(c, d, &l.u, &ficha).unwrap();
    let mudar = |para: &str| {
        let mut f = produtos::ficha(c, &id).unwrap();
        f.unidade = para.into();
        produtos::salvar(c, d, &l.u, &f)
    };
    let e = mudar("UN").unwrap_err();
    assert!(matches!(&e, crate::erro::Erro::Validacao { campo: Some(c), .. } if c == "unidade"), "{e:?}");
    assert!(e.to_string().contains("2,35"), "{e}");
    mudar("KG").expect("outra unidade que vende quebrado continua valendo");
    crate::estoque::lancar(c, d, None, &id, -350, "ajuste", "teste").unwrap();
    mudar("UN").expect("com o estoque inteiro, muda");
}

/// Leitura final da dev.4: a transportadora com mais de 50 veículos salva a ficha. O 51º entrava pela ordem de serviço, e
/// depois nem o telefone se trocava.
#[test]
fn leitura_final_frota_grande_salva_a_ficha() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let veiculos: Vec<_> = (0..60).map(|i| json!({"placa": format!("ABC1D{i:02}"), "descricao": "Caminhão"})).collect();
    let mut ficha: crate::pessoas::PessoaFicha =
        serde_json::from_value(json!({"cliente": true, "nome": "Transportadora", "veiculos": veiculos})).unwrap();
    ficha.id = crate::pessoas::salvar(c, d, &l.u, &ficha).unwrap();
    ficha.codigo = texto(c, "SELECT codigo FROM pessoa WHERE nome = 'Transportadora'", []);
    ficha.telefone = "4733334444".into();
    crate::pessoas::salvar(c, d, &l.u, &ficha).unwrap();
    assert_eq!(contar(c, "SELECT COUNT(*) FROM pessoa_veiculo WHERE pessoa_id = ?1", [&ficha.id]), 60);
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

#[test]
fn pec09_mudou_estoque_durante_a_senha_precisa_conferir_de_novo() {
    let (mut s, _) = loja_com_bia();
    let c = &s.banco_para_teste().conn;
    let id = texto(c, "SELECT id FROM produto WHERE nome=?1", ["Lâmpada H4"]);
    // Mesmo antes da correção esta prova não pode apagar nem desativar nada.
    c.execute_batch(
        "CREATE TEMP TRIGGER proteger_ficha BEFORE DELETE ON produto
       BEGIN SELECT RAISE(ABORT,'tentou excluir'); END;
       CREATE TEMP TRIGGER proteger_saldo BEFORE UPDATE OF ativo ON produto
       BEGIN SELECT RAISE(ABORT,'tentou desativar'); END;",
    )
    .unwrap();
    let f = ok(&mut s, "produto_abrir", json!({"id":id}));
    let d = json!({"id":id,"estoqueConferido":f["estoque"],"unidadeConferida":f["unidade"]});
    so_o_gerente(&chamar(&mut s, "produto_apagar", d.clone()), "apagar uma peça");
    liberar(&mut s, "produto_apagar", &d);
    s.banco_para_teste()
        .conn
        .execute("UPDATE estoque_movimento SET quantidade=30000 WHERE produto_id=?1", [&id])
        .unwrap();
    assert_eq!(crate::estoque::saldo(&s.banco_para_teste().conn, &id).unwrap(), 30000);
    let r = chamar(&mut s, "produto_apagar", d.clone());
    assert_eq!(r["campo"], "estoqueConferido", "{r}");
    so_o_gerente(&chamar(&mut s, "produto_apagar", d), "apagar uma peça");
    // Outra confirmação vê as 30 peças. Só a unidade muda durante a senha.
    let f = ok(&mut s, "produto_abrir", json!({"id":id}));
    let d = json!({"id":id,"estoqueConferido":f["estoque"],"unidadeConferida":f["unidade"]});
    liberar(&mut s, "produto_apagar", &d);
    s.banco_para_teste()
        .conn
        .execute("UPDATE produto SET unidade=CASE WHEN unidade='PAR' THEN 'UN' ELSE 'PAR' END WHERE id=?1", [&id])
        .unwrap();
    assert_eq!(crate::estoque::saldo(&s.banco_para_teste().conn, &id).unwrap(), 30000);
    let r = chamar(&mut s, "produto_apagar", d.clone());
    assert_eq!(r["campo"], "estoqueConferido", "{r}");
    so_o_gerente(&chamar(&mut s, "produto_apagar", d), "apagar uma peça");
    assert_eq!(contar(&s.banco_para_teste().conn, "SELECT count(*) FROM produto WHERE id=?1 AND ativo=1", [&id]), 1);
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

#[test]
fn balcao_confere_o_esperado_e_a_sessao_antes_de_fechar() {
    let (mut s, _) = loja_com_bia();
    let sessao = ok(&mut s, "caixa_estado", json!({}))["resumo"]["sessao"]["id"].clone();
    let previa = ok(&mut s, "caixa_fechar_previa", json!({"valor":"100"}));
    let mut pedido = json!({"valor":"100","sessaoConferida":sessao,"esperadoConferido":previa["esperado"]});
    ok(&mut s, "caixa_movimentar", json!({"tipo":"suprimento","valor":"7","motivo":"Teste"}));
    let r = chamar(&mut s, "caixa_fechar", pedido.clone());
    assert_eq!(r["campo"], "esperadoConferido");
    assert_eq!(ok(&mut s, "caixa_estado", json!({}))["aberto"], true);
    pedido["esperadoConferido"] = ok(&mut s, "caixa_fechar_previa", pedido.clone())["esperado"].clone();
    let fechado = ok(&mut s, "caixa_fechar", pedido.clone());
    assert_eq!(fechado["diferencaCentavos"], -700);
    ok(&mut s, "caixa_abrir", json!({"valor":"107"}));
    let r = chamar(&mut s, "caixa_fechar", pedido);
    assert_eq!(r["campo"], "sessaoConferida");
    assert_eq!(ok(&mut s, "caixa_estado", json!({}))["aberto"], true);
}

fn conferir_vencimentos_do_balcao(venda: bool) {
    let l = loja();
    let mut s = crate::Servico::com_banco_para_teste(l.b);
    ok(&mut s, "entrar", json!({"id":l.u,"senha":"12345678"}));
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let (previa, gravar) =
        if venda { ("venda_calcular", "venda_concluir") } else { ("receber_previa", "receber_lancar") };
    let mut dados = json!({"clienteId":l.cliente,"parcelas":2,"descricao":"Teste","valor":"300"});
    if venda {
        dados["itens"] = json!([{"produtoId":l.peca,"quantidade":"1"}]);
        dados["pagamentos"] = json!([{"forma":"crediario","valor":"300"}]);
    }
    let prazos = |s: &mut crate::Servico, dia| {
        s.banco_para_teste()
            .conn
            .execute("UPDATE pessoa SET dia_vencimento=?1 WHERE id=?2", params![dia, l.cliente])
            .unwrap();
        let p = ok(s, previa, dados.clone());
        let lista = if venda { &p["crediario"]["parcelas"] } else { &p };
        assert_eq!(lista.as_array().unwrap().len(), 2);
        json!([lista[0]["vencimento"], lista[1]["vencimento"]])
    };
    let antes = prazos(&mut s, 4);
    let depois = prazos(&mut s, 12);
    assert_ne!(antes, depois);
    dados["vencimentosConferidos"] = antes;
    let r = chamar(&mut s, gravar, dados.clone());
    assert_eq!(r["campo"], "vencimentosConferidos");
    let parcelas = |s: &mut crate::Servico| {
        contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM conta_receber WHERE cliente_id=?1", [&l.cliente])
    };
    assert_eq!(parcelas(&mut s), 0);
    dados["vencimentosConferidos"] = depois;
    ok(&mut s, gravar, dados);
    assert_eq!(parcelas(&mut s), 2);
}

#[test]
fn balcao_confere_prazos_da_venda() {
    conferir_vencimentos_do_balcao(true)
}

#[test]
fn balcao_confere_prazos_da_divida() {
    conferir_vencimentos_do_balcao(false)
}

#[test]
fn revisao_dinheiro_parcelas_de_pelo_menos_um_centavo() {
    let l = loja();
    let c = &l.b.conn;
    let e = ChequesEntrada { quantidade: 3, numero: "001".into(), ..Default::default() };
    let recusas = (
        pagar::previa(c, 2, 3, "").is_err(),
        crate::crediario::previa(c, &l.cliente, 2, 3, "").is_err(),
        cheques::previa(c, 2, &e).is_err(),
    );
    assert_eq!(recusas, (true, true, true));
    assert_eq!(pagar::previa(c, 4, 3, "").unwrap().iter().map(|p| p.1).collect::<Vec<_>>(), [2, 1, 1]);
    assert_eq!(crate::crediario::previa(c, &l.cliente, 3, 3, "").unwrap().len(), 3);
    assert!(cheques::previa(c, 3, &e).unwrap().iter().all(|p| p.v_valor == 1));
}

#[test]
fn revisao_dinheiro_sequencia_dos_cheques_com_vinte_algarismos() {
    let l = loja();
    let e = ChequesEntrada { quantidade: 2, numero: u64::MAX.to_string(), ..Default::default() };
    let lista = cheques::previa(&l.b.conn, 100, &e).unwrap();
    assert_eq!(lista[1].numero, (u128::from(u64::MAX) + 1).to_string());
}

#[test]
fn revisao_dinheiro_ordem_usa_oferta_da_primeira_tabela() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let mut ficha = produtos::ficha(c, &l.peca).unwrap();
    ficha.oferta_preco = "250".into();
    produtos::salvar(c, d, &l.u, &ficha).unwrap();
    let mut ordem = crate::oficina::Entrada {
        cliente_id: l.cliente.clone(),
        veiculo: "Teste".into(),
        itens: vec![crate::oficina::ItemEntradaOs {
            tipo: "peca".into(),
            produto_id: l.peca.clone(),
            quantidade: "1".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(crate::oficina::calcular(c, &ordem).unwrap().total, "250,00");
    let id = crate::oficina::salvar(c, d, &l.u, &ordem).unwrap();
    ficha.oferta_ate = "01/01/2020".into();
    produtos::salvar(c, d, &l.u, &ficha).unwrap();
    assert_eq!(crate::oficina::calcular(c, &ordem).unwrap().total, "300,00");
    assert_eq!(vendas::os_para_venda(c, &id).unwrap().itens[0].preco, "250,00");
    ordem.itens[0].preco = "290".into();
    assert_eq!(crate::oficina::calcular(c, &ordem).unwrap().total, "290,00");
}

#[test]
fn revisao_dinheiro_migracao_interrompida_preserva_pagamento_e_retoma() {
    use crate::banco::{conferir_estrutura, migrar, migrar_ate, registrar_funcoes};
    let mut c = Connection::open_in_memory().unwrap();
    registrar_funcoes(&c).unwrap();
    c.pragma_update(None, "foreign_keys", true).unwrap();
    migrar_ate(&mut c, 48).unwrap();
    c.execute_batch(
        "INSERT INTO conta_pagar(id,valor,vencimento,criado_em,dispositivo)
         VALUES('teste',123,'2026-12-01','2026-12-01T12:00:00Z','A');
         INSERT INTO pagamento(id,conta_pagar_id,data,valor,criado_em,dispositivo)
         VALUES('parte','teste','2026-12-01',23,'2026-12-01T12:00:00Z','A');
         CREATE VIEW ordem_saldo AS SELECT 1;",
    )
    .unwrap();
    assert!(migrar(&mut c).unwrap_err().to_string().contains("ordem_saldo"));
    assert_eq!(contar(&c, "PRAGMA user_version", []), 52);
    assert!(c.prepare("SELECT base_comissao FROM devolucao_item").is_err());
    c.execute_batch("DROP VIEW ordem_saldo").unwrap();
    for _ in 0..2 {
        migrar(&mut c).unwrap();
        conferir_estrutura(&c).unwrap();
        assert_eq!(contar(&c, "SELECT valor-pago FROM conta_pagar_saldo WHERE id='teste'", []), 100);
        assert_eq!(contar(&c, "SELECT COUNT(*) FROM pagamento", []), 1);
        assert_eq!(contar(&c, "SELECT COUNT(*) FROM pragma_foreign_key_check", []), 0);
    }
}

#[test]
fn revisao_dinheiro_nao_desativa_conta_com_cheque_a_compensar() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let mut banco = financeiro::ContaEntrada {
        nome: "Teste de cheque".into(),
        tipo: "banco".into(),
        ativo: true,
        ..Default::default()
    };
    banco.id = financeiro::salvar_conta(c, d, &l.u, &banco).unwrap();
    let conta = pagar::lancar(
        c,
        d,
        &l.u,
        &pagar::LancamentoEntrada { descricao: "Teste".into(), valor: "1".into(), ..Default::default() },
    )
    .unwrap()
    .remove(0);
    let e = pagar::PagamentoEntrada {
        conta_id: conta,
        origem: banco.id.clone(),
        forma: "cheque".into(),
        cheque_numero: "01".into(),
        data: "15/04/2099".into(),
        ..Default::default()
    };
    let pago = pagar::pagar(c, d, &l.u, &e).unwrap();
    assert!(pagar::pagar(c, d, &l.u, &e).is_err());
    assert_eq!(financeiro::saldo(c, &banco.id, "2099-04-15").unwrap(), -100);
    banco.ativo = false;
    assert!(financeiro::salvar_conta(c, d, &l.u, &banco).is_err());
    pagar::estornar(c, d, &l.u, &pago, "Teste").unwrap();
    financeiro::salvar_conta(c, d, &l.u, &banco).unwrap();
}

#[test]
fn revisao_dinheiro_divida_manual_igual_no_mesmo_segundo() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("cheque", "300")], Some("004"));
    let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&v]);
    let manual = receber::lancar(
        c,
        d,
        &l.u,
        &receber::LancamentoEntrada {
            cliente_id: l.cliente.clone(),
            descricao: "Cheque nº 004 devolvido".into(),
            valor: "300".into(),
            parcelas: 1,
            ..Default::default()
        },
    )
    .unwrap()
    .remove(0);
    cheques::devolver(c, d, &l.u, &ch, "Teste", false).unwrap();
    c.execute(
        "UPDATE conta_receber SET criado_em=(SELECT situacao_em FROM cheque WHERE id=?1) WHERE id=?2",
        params![ch, manual],
    )
    .unwrap();
    cheques::desfazer(c, d, &l.u, &ch).unwrap();
    assert_eq!(contar(c, "SELECT cancelado_em IS NULL FROM conta_receber WHERE id=?1", [&manual]), 1);
}

// A prévia e a gravação explicam o mesmo bloqueio, inclusive quando a tela envia a seleção vazia.
#[test]
fn respostas_dono_cheque_recusado() {
    for (caso, trecho) in [
        ("aberto", "Confira o acerto em Cheques"),
        ("parcial", "só em parte"),
        ("desconto", "Esta venda foi encerrada com acerto de R$ 450,00"),
        ("com_pix", "O cheque recusado foi encerrado com acerto de R$ 350,00"),
        ("cheque", "outro cheque"),
        ("devolucao", "abatido por devolução"),
        ("misto", "outro cheque"),
        ("dois", "desconto"),
        ("compartilhado", "desconto"),
    ] {
        let l = loja();
        let (c, d) = (&l.b.conn, &l.b.dispositivo);
        caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
        let venda = vendas::concluir(
            c,
            d,
            &l.u,
            &VendaEntrada {
                cliente_id: l.cliente.clone(),
                tabela: 1,
                itens: vec![ItemEntrada { produto_id: l.peca.clone(), quantidade: "2".into(), ..Default::default() }],
                pagamentos: if caso == "com_pix" {
                    vec![pg("pix", "100"), pg("cheque", "500")]
                } else {
                    vec![pg("cheque", "600")]
                },
                cheques: ChequesEntrada {
                    numero: "01".into(),
                    quantidade: if caso == "dois" { 2 } else { 1 },
                    ..Default::default()
                },
                ..Default::default()
            },
        )
        .unwrap();
        let item = texto(c, "SELECT id FROM venda_item WHERE venda_id=?1", [&venda]);
        for numero in if caso == "dois" { &["01", "02"][..] } else { &["01"][..] } {
            let ch = texto(c, "SELECT id FROM cheque WHERE numero=?1", [numero]);
            cheques::devolver(c, d, &l.u, &ch, "Sem fundos", true).unwrap();
        }
        let baixar = |forma: &str, valor: &str, desconto: &str| {
            receber::receber(
                c,
                d,
                &l.u,
                &receber::ReceberEntrada {
                    cliente_id: l.cliente.clone(),
                    forma: forma.into(),
                    valor: valor.into(),
                    desconto: desconto.into(),
                    cheques: ChequesEntrada { numero: "07".into(), quantidade: 1, ..Default::default() },
                    ..Default::default()
                },
            )
            .unwrap()
        };
        match caso {
            "aberto" => {
                let r = baixar("pix", "", "150");
                receber::estornar(c, d, &l.u, &r, "Teste").unwrap();
            }
            "parcial" => {
                baixar("pix", "75", "");
            }
            "desconto" => {
                baixar("pix", "50", "");
                baixar("dinheiro", "500", "150"); // Entraram 400, houve troco de 100.
            }
            "cheque" => {
                baixar("cheque", "", "");
            }
            "devolucao" => {
                let r = baixar("pix", "", "");
                c.execute("UPDATE recebimento SET forma='devolucao' WHERE id=?1", [&r]).unwrap();
            }
            "misto" => {
                baixar("cheque", "50", "");
                baixar("pix", "", "100");
            }
            "dois" | "com_pix" => {
                baixar("pix", "", "150");
            }
            _ => {
                vender(&l, d, "1", vec![pg("crediario", "300")], None);
                baixar("pix", "", "150");
            }
        }
        usuarios::definir_gerente(c, &l.u, true).unwrap();
        let mut s = crate::Servico::com_banco_para_teste(l.b);
        ok(&mut s, "entrar", json!({"id":l.u,"senha":"12345678"}));
        let mut e = json!({"vendaId":venda,"destino":"pix","motivo":"Teste",
            "itens":[{"vendaItemId":item,"quantidade":"2"}]});
        let previa = ok(&mut s, "devolucao_calcular", e.clone());
        let frase = previa["erro"].as_str().unwrap();
        assert!(frase.contains(trecho), "{caso}: {frase}");
        if caso == "misto" {
            assert!(frase.contains("desconto"), "{frase}");
        }
        if !matches!(caso, "desconto" | "com_pix") {
            assert!(!frase.contains("R$"), "{caso}: {frase}");
        }
        if !matches!(caso, "aberto" | "parcial") {
            assert!(!frase.contains("em Cheques") && frase.contains("ainda não"), "{caso}: {frase}");
        }
        e["chequesDevolvidos"] = json!([]);
        let gravar = chamar(&mut s, "devolucao_gravar", e);
        assert_eq!(gravar["campo"], "chequesDevolvidos", "{gravar}");
        assert_eq!(gravar["erro"], frase, "{caso}");
        assert_eq!(contar(&s.banco_para_teste().conn, "SELECT COUNT(*) FROM devolucao", []), 0);
    }
}

#[test]
fn revisao_dinheiro_quitacao_do_cheque_libera_devolucao_sem_estorno_duplo() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    let ch = cheque_devolvido(&l);
    let v = texto(c, "SELECT venda_id FROM cheque WHERE id=?1", [&ch]);
    let item = texto(c, "SELECT id FROM venda_item WHERE venda_id=?1", [&v]);
    let e = devolucoes::Entrada {
        venda_id: v,
        destino: "pix".into(),
        motivo: "Teste".into(),
        itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), ..Default::default() }],
        ..Default::default()
    };
    let receber_parte = || {
        receber::receber(
            c,
            d,
            &l.u,
            &receber::ReceberEntrada {
                cliente_id: l.cliente.clone(),
                forma: "pix".into(),
                valor: "150".into(),
                ..Default::default()
            },
        )
        .unwrap()
    };
    let primeira = receber_parte();
    assert!(devolucoes::devolver(c, d, &l.u, &e).is_err());
    let segunda = receber_parte();
    let dev = devolucoes::devolver(c, d, &l.u, &e).unwrap();
    assert_eq!(contar(c, "SELECT pix FROM devolucao WHERE id=?1", [&dev]), 30000);
    for r in [&primeira, &segunda] {
        assert!(receber::estornar(c, d, &l.u, r, "Teste").is_err());
    }
    devolucoes::desfazer(c, d, &l.u, &dev, "Teste").unwrap();
    receber::estornar(c, d, &l.u, &segunda, "Teste").unwrap();
}

#[test]
fn revisao_dinheiro_diferenca_de_cheque_com_juros_pagos() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
    receber::salvar_taxas(c, "2", "1", "5").unwrap();
    let id = receber::lancar(
        c,
        d,
        &l.u,
        &receber::LancamentoEntrada {
            cliente_id: l.cliente.clone(),
            descricao: "Teste".into(),
            valor: "100".into(),
            parcelas: 1,
            ..Default::default()
        },
    )
    .unwrap()
    .remove(0);
    crate::crediario::ligar_devolucao(c, &id, "teste").unwrap();
    c.execute("UPDATE conta_receber SET vencimento=date('now','localtime','-30 days') WHERE id=?1", [&id]).unwrap();
    let r = receber::receber(
        c,
        d,
        &l.u,
        &receber::ReceberEntrada {
            cliente_id: l.cliente.clone(),
            forma: "pix".into(),
            valor: "3".into(),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(contar(c, "SELECT valor FROM recebimento_parcela WHERE conta_id=?1", [&id]), 0);
    let desfazer = || crate::crediario::desfazer_diferenca(c, &id, &l.u, "Teste", &crate::tempo::agora());
    assert!(desfazer().is_err());
    receber::estornar(c, d, &l.u, &r, "Teste").unwrap();
    desfazer().unwrap();
}

#[test]
fn revisao_dinheiro_quitacao_do_cheque_do_crediario() {
    let l = loja();
    let (c, d) = (&l.b.conn, &l.b.dispositivo);
    caixa::abrir(c, d, &l.u, "Teste", "0").unwrap();
    let v = vender(&l, d, "1", vec![pg("crediario", "300")], None);
    let entrada = receber::ReceberEntrada {
        cliente_id: l.cliente.clone(),
        forma: "cheque".into(),
        cheques: ChequesEntrada { numero: "01".into(), quantidade: 2, ..Default::default() },
        ..Default::default()
    };
    let recebido = receber::receber(c, d, &l.u, &entrada).unwrap();
    let ch = texto(c, "SELECT id FROM cheque WHERE recebimento_id=?1 AND numero='01'", [&recebido]);
    cheques::devolver(c, d, &l.u, &ch, "Teste", true).unwrap();
    let pix = receber::ReceberEntrada { cliente_id: l.cliente.clone(), forma: "pix".into(), ..Default::default() };
    let baixa = receber::receber(c, d, &l.u, &pix).unwrap();
    let item = texto(c, "SELECT id FROM venda_item WHERE venda_id=?1", [&v]);
    let outra = texto(c, "SELECT id FROM cheque WHERE recebimento_id=?1 AND numero='02'", [&recebido]);
    c.execute("UPDATE usuario SET gerente=1 WHERE id=?1", [&l.u]).unwrap();
    let mut s = crate::Servico::com_banco_para_teste(l.b);
    ok(&mut s, "entrar", json!({"id":l.u,"senha":"12345678"}));
    let mut e = json!({"vendaId":v,"destino":"pix","motivo":"Teste",
        "itens":[{"vendaItemId":item,"quantidade":"1"}]});
    let previa = ok(&mut s, "devolucao_calcular", e.clone());
    assert_eq!(previa["erro"], "");
    assert_eq!(previa["chequesDevolvidos"], json!([outra]));
    e["chequesDevolvidos"] = previa["chequesDevolvidos"].clone();
    let dev = ok(&mut s, "devolucao_gravar", e);
    let id = dev["id"].as_str().unwrap();
    let b = s.banco_para_teste();
    assert_eq!(contar(&b.conn, "SELECT pix FROM devolucao WHERE id=?1", [id]), 15000);
    assert_eq!(contar(&b.conn, "SELECT valor FROM cheque WHERE devolucao_id=?1", [id]), 15000);
    assert!(receber::estornar(&b.conn, &b.dispositivo, &l.u, &baixa, "Teste").is_err());
}

#[test]
fn balcao16_cheque_dev3_so_libera_com_divida_da_mesma_operacao() {
    for caso in ["sem vinculo", "inteiro", "desconto"] {
        let mut l = loja();
        let d = &l.b.dispositivo;
        caixa::abrir(&l.b.conn, d, &l.u, "Teste", "0").unwrap();
        let venda = vender(&l, d, "1", vec![pg("cheque", "300")], Some("004"));
        let c = &mut l.b.conn;
        let ch = texto(c, "SELECT id FROM cheque WHERE venda_id=?1", [&venda]);
        let item = texto(c, "SELECT id FROM venda_item WHERE venda_id=?1", [&venda]);
        // Na dev.3 a dívida ganhava um id comum e o cheque não tinha retorno_carteira.
        let tx = c.transaction().unwrap();
        receber::lancar(
            &tx,
            d,
            &l.u,
            &receber::LancamentoEntrada {
                cliente_id: l.cliente.clone(),
                descricao: "Cheque nº 004 devolvido".into(),
                valor: "300".into(),
                parcelas: 1,
                ..Default::default()
            },
        )
        .unwrap();
        tx.execute(
            "UPDATE cheque SET situacao='devolvido',situacao_em=(SELECT criado_em FROM conta_receber),
                    situacao_por=?2 WHERE id=?1",
            params![ch, l.u],
        )
        .unwrap();
        tx.commit().unwrap();
        c.execute("UPDATE alteracao SET dados=json_remove(dados,'$.retorno_carteira') WHERE tabela='cheque'", [])
            .unwrap();
        if caso == "sem vinculo" {
            c.execute("UPDATE alteracao SET operacao_id='outra' WHERE tabela='conta_receber'", []).unwrap();
        }
        let e = devolucoes::Entrada {
            venda_id: venda,
            destino: "pix".into(),
            motivo: "Teste".into(),
            itens: vec![devolucoes::ItemEntrada { venda_item_id: item, quantidade: "1".into(), ..Default::default() }],
            ..Default::default()
        };
        assert!(devolucoes::calcular(c, &e).unwrap().erro.contains("Confira o acerto em Cheques"));
        let r = receber::receber(
            c,
            d,
            &l.u,
            &receber::ReceberEntrada {
                cliente_id: l.cliente.clone(),
                forma: "dinheiro".into(),
                desconto: if caso == "desconto" { "50".into() } else { String::new() },
                ..Default::default()
            },
        )
        .unwrap();
        let aviso = devolucoes::calcular(c, &e).unwrap().erro;
        if caso == "inteiro" {
            assert!(aviso.is_empty(), "{aviso}");
            let dev = devolucoes::devolver(c, d, &l.u, &e).unwrap();
            assert!(receber::estornar(c, d, &l.u, &r, "Teste").is_err());
            devolucoes::desfazer(c, d, &l.u, &dev, "Teste").unwrap();
            receber::estornar(c, d, &l.u, &r, "Teste").unwrap();
            assert!(devolucoes::devolver(c, d, &l.u, &e).is_err());
        } else {
            assert!(devolucoes::devolver(c, d, &l.u, &e).is_err());
            if caso == "desconto" {
                assert!(aviso.contains("acerto de R$ 250,00 e desconto"), "{aviso}");
            }
        }
    }
}

#[test]
fn balcao16_ordem_dev3_com_desconto_ja_aprovado() {
    use crate::banco::{migrar, migrar_ate, registrar_funcoes};
    let mut c = Connection::open_in_memory().unwrap();
    registrar_funcoes(&c).unwrap();
    migrar_ate(&mut c, 48).unwrap();
    c.execute_batch(
        "INSERT INTO ordem_servico(id,numero,dispositivo,caixa_nome,cliente_nome,veiculo,criado_em,atualizado_em,desconto)
         VALUES('os',1,'A','Um','João','Caminhão','2026-12-01','2026-12-01',500);
         INSERT INTO ordem_servico_item(id,ordem_id,ordem,tipo,codigo,descricao,quantidade,preco,desconto)
         VALUES('linha','os',0,'servico','','Revisão',1000,10000,1000);",
    )
    .unwrap();
    migrar(&mut c).unwrap();
    let mut ordem = crate::oficina::Entrada {
        id: "os".into(),
        cliente_nome: "João".into(),
        veiculo: "Caminhão".into(),
        diagnostico: "Revisado".into(),
        desconto: "5".into(),
        itens: vec![crate::oficina::ItemEntradaOs {
            tipo: "servico".into(),
            descricao: "Revisão".into(),
            preco: "100".into(),
            quantidade: "1".into(),
            desconto: "10".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    crate::oficina::salvar(&c, "A", "caixa", &ordem).unwrap();
    ordem.itens[0].descricao = "Outro serviço".into();
    assert_eq!(crate::oficina::salvar(&c, "A", "caixa", &ordem).unwrap_err().nome_do_campo(), Some("gerente"));
}
