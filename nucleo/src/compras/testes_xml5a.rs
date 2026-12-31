//! A peça nova que vem do XML nasce com o custo da nota e o preço do lucro sugerido de cada tabela (decisão do proprietário
//! de 20/12/2026), venha por onde vier, e acompanha as tabelas. Sem lucro sugerido, ou sem custo, fica sem preço de
//! revenda (preço na hora da venda): nenhum percentual é inventado.

use super::*;
use crate::{banco::Banco, usuarios};

/// A loja com lucro sugerido nas cinco tabelas (10%, 20%, 30%, 40% e 50%), ou em nenhuma.
fn loja(com_lucro: bool) -> (Banco, String) {
    let b = Banco::em_memoria().unwrap();
    let c = &b.conn;
    config::gravar(c, "loja_cnpj", "11444777000161").unwrap();
    let u = usuarios::criar(c, &b.dispositivo, "Maria", "1234", true).unwrap().id;
    usuarios::definir_gerente(c, &u, true).unwrap();
    let lucro = if com_lucro { "numero * 1000" } else { "NULL" };
    assert_eq!(c.execute(&format!("UPDATE tabela_preco SET lucro_padrao = {lucro}"), []).unwrap(), 5);
    (b, u)
}

/// Os preços de cada tabela para os três itens da nota de exemplo, escritos aqui, e não calculados pelo programa.
fn precos_de(custo: &str) -> [&'static str; 5] {
    match custo {
        "56,05" => ["61,66", "67,26", "72,87", "78,47", "84,08"],
        "42,50" => ["46,75", "51,00", "55,25", "59,50", "63,75"],
        "30,83" => ["33,91", "37,00", "40,08", "43,16", "46,25"],
        outro => panic!("Custo inesperado {outro}"),
    }
}

fn conferir(c: &Connection, id: &str, custo: &str, saldo: i64, com_lucro: bool) {
    let f = produtos::ficha(c, id).unwrap();
    assert_eq!(f.custo, custo, "XML5A_CUSTO");
    assert_eq!(f.estoque_valor, saldo, "XML5A_ESTOQUE");
    let gravadas: Vec<(i64, bool)> =
        precos::gravados(c, id).unwrap().iter().map(|l| (l.lucro.unwrap_or(-1), l.protegido)).collect();
    let da_ficha: Vec<(&str, &str)> = f.precos.iter().map(|p| (p.lucro.as_str(), p.preco.as_str())).collect();
    if com_lucro {
        assert_eq!(gravadas, [1000, 2000, 3000, 4000, 5000].map(|l| (l, false)), "XML5A_TABELAS");
        let esperados: Vec<(&str, &str)> = ["10", "20", "30", "40", "50"].into_iter().zip(precos_de(custo)).collect();
        assert_eq!(da_ficha, esperados, "XML5A_PRECOS");
    } else {
        assert_eq!(gravadas, [], "XML5A_TABELAS");
        assert_eq!(da_ficha, [("", ""); 5], "XML5A_PRECOS");
    }
    assert_eq!(f.preco_aberto, !com_lucro, "XML5A_ABERTO");
    assert_eq!(f.acompanha, Some(true), "XML5A_ACOMPANHA");
}

#[test]
fn compra_automatica() {
    for com_lucro in [true, false] {
        let (b, u) = loja(com_lucro);
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let xml = nfe_xml::EXEMPLO;
        let v = verificar_para_compra(c, xml).unwrap();
        let r = criar_compra_com_opcoes(c, d, &u, xml, &v, true, &AmbiguidadesLote::default()).unwrap();
        assert_eq!(r.pecas_cadastradas, 3);
        let compra = ficha(c, &r.id).unwrap();
        let p = compra.itens[0].peca.as_ref().unwrap();
        // (520 + 20 de frete + 20,50 de IPI) / 10.
        conferir(c, &p.id, "56,05", 0, com_lucro);
        // A prévia da peça recém-criada: o preço com que ela nasceu, sem "antes".
        let preco = if com_lucro { "61,66" } else { "" };
        assert_eq!(
            (p.preco_atual.as_str(), p.preco_novo.as_str(), p.preco_se_baixar.as_str(), p.custo_baixou),
            (preco, preco, preco, false)
        );
        assert!(!compra.itens[0].nova_sem_preco, "a peça já existe: a resposta está nela");
        liberar_para_teste(c, d, &r.id);
        assert_eq!(lancar(c, d, &u, &r.id).unwrap().precos_atualizados, 0);
        conferir(c, &p.id, "56,05", 10_000, com_lucro);
    }
}

/// "Cadastrar nova" na Compra: a peça só nasce ao lançar, com o mesmo preço dos outros caminhos. Antes disso, a compra já
/// diz se ela vai ficar sem preço.
#[test]
fn cadastrar_nova_na_compra() {
    for com_lucro in [true, false] {
        let (b, u) = loja(com_lucro);
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let id = importar_xml(c, d, &u, nfe_xml::EXEMPLO).unwrap();
        let itens = ficha(c, &id).unwrap().itens;
        assert!(itens.iter().all(|i| i.acao.is_empty() && !i.nova_sem_preco), "ninguém escolheu ainda");
        let itens = itens.into_iter().map(|i| ItemEntrada {
            id: i.id,
            acao: "nova".into(),
            fator: "1".into(),
            ..Default::default()
        });
        atualizar(c, &CompraEntrada { id: id.clone(), itens: itens.collect(), ..Default::default() }).unwrap();
        for i in ficha(c, &id).unwrap().itens {
            assert_eq!((i.peca.is_none(), i.nova_sem_preco), (true, !com_lucro), "XML5A_AVISO");
        }
        liberar_para_teste(c, d, &id);
        assert_eq!(lancar(c, d, &u, &id).unwrap().pecas_novas, 3);
        let saldos = [10_000, 4_000, 12_000];
        for ((i, custo), saldo) in ficha(c, &id).unwrap().itens.iter().zip(["56,05", "42,50", "30,83"]).zip(saldos) {
            conferir(c, &i.peca.as_ref().unwrap().id, custo, saldo, com_lucro);
        }
    }
}

#[test]
fn lote_do_assistente() {
    for com_lucro in [true, false] {
        let (mut b, u) = loja(com_lucro);
        let tx = b.conn.transaction().unwrap();
        importar_xml(&tx, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let impressao = triagem::triagem(&tx, &triagem::Filtro::default()).unwrap().impressao;
        let pedido = lote::PedidoLote { tipo: "novas".into(), impressao, ..Default::default() };
        let r = lote::aplicar(&tx, &b.dispositivo, &u, &pedido).unwrap();
        tx.commit().unwrap();
        assert_eq!(r.criadas, 3);
        assert_eq!(r.pecas_criadas.len(), 3);
        for id in &r.pecas_criadas {
            let f = produtos::ficha(&b.conn, id).unwrap();
            let custo = match f.fornecedores[0].codigo.as_str() {
                "FAG-32206" => "56,05",
                "N1100" => "42,50",
                "OL5W30" => "30,83",
                outro => panic!("Código inesperado {outro}"),
            };
            conferir(&b.conn, id, custo, 0, com_lucro);
        }
        assert_eq!(r.preco_aberto, if com_lucro { 0 } else { 3 }, "XML5A_CONTAGEM");
    }
}

#[test]
fn pendencia_individual() {
    for com_lucro in [true, false] {
        let (b, u) = loja(com_lucro);
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        importar_xml(c, d, &u, nfe_xml::EXEMPLO).unwrap();
        let lista = importar::listar_pendencias(c).unwrap();
        let p = lista.iter().find(|p| p.codigo_fornecedor == "FAG-32206").unwrap();
        let pedido = importar::ResolverPendencia { id: p.id.clone(), acao: "nova".into(), ..Default::default() };
        let r = importar::resolver_pendencia(c, d, &u, &pedido).unwrap();
        conferir(c, &r.produto_id, "56,05", 0, com_lucro);
    }
}

/// Trazer cadastros: a peça da nota de um fornecedor nasce pela tabela e a acompanha. A da nota da própria loja traz o
/// preço que a loja cobrou: ele vale como escrito à mão, e a tabela não mexe nele.
#[test]
fn trazer_cadastros_da_nota_de_compra_e_da_nota_da_loja() {
    for com_lucro in [true, false] {
        let (b, u) = loja(com_lucro);
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        crate::faixas::comecar_loja(c).unwrap();
        config::gravar(c, "loja_cnpj", "11444777000161").unwrap();
        let pasta = std::env::temp_dir().join(format!("rustinho-xml5a-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("venda.xml"), include_str!("../../tests/pki/xml/venda_da_loja_sem_protocolo.xml"))
            .unwrap();
        std::fs::write(pasta.join("compra.xml"), nfe_xml::EXEMPLO).unwrap();
        let pedido = importar::Entrada {
            arquivos: vec![pasta.display().to_string()],
            clientes: true,
            fornecedores: true,
            pecas_loja: true,
            pecas_fornecedor: true,
            ..Default::default()
        };
        assert_eq!(importar::importar(c, d, &u, &pedido).unwrap().pecas, 4);
        std::fs::remove_dir_all(&pasta).ok();

        let achar = |sql: &str| -> String { c.query_row(sql, [], |l| l.get(0)).unwrap() };
        let do_fornecedor = achar("SELECT id FROM produto WHERE custo = 5605");
        let da_loja = achar("SELECT id FROM produto WHERE nome = 'FILTRO DE OLEO PSL55'");
        conferir(c, &do_fornecedor, "56,05", 0, com_lucro);
        let f = produtos::ficha(c, &da_loja).unwrap();
        assert_eq!((f.precos[0].preco.as_str(), f.preco_aberto, f.acompanha), ("30,00", false, Some(false)));

        // A tabela muda: vale para a do fornecedor (se ela tem preço) e nunca para a que veio com o preço da loja.
        let mudar = config::TabelaEntrada { numero: 1, lucro_padrao: "80".into(), ..Default::default() };
        let plano = precos::Plano::mudar(c, config::mudancas_nos_lucros(c, &[mudar]).unwrap()).unwrap();
        plano.gravar(c, d, &u, std::time::Instant::now(), precos::PRAZO).unwrap();
        let revenda = |id: &str| produtos::ficha(c, id).unwrap().precos[0].preco.clone();
        assert_eq!(revenda(&do_fornecedor), if com_lucro { "100,89" } else { "" });
        assert_eq!(revenda(&da_loja), "30,00");
    }
}

/// O item da nota sem custo (bonificação) fica com o preço na hora da venda, também com lucro sugerido, e nada fica
/// marcado como mudado à mão. A compra diz isso antes de lançar.
#[test]
fn item_sem_custo_fica_sem_preco() {
    let (b, u) = loja(true);
    let (c, d) = (&b.conn, b.dispositivo.as_str());
    let id = importar_xml(c, d, &u, nfe_xml::EXEMPLO).unwrap();
    c.execute(
        "UPDATE compra_item SET valor_produtos = 0, frete = 0, seguro = 0, outras = 0, ipi = 0, icms_st = 0, desconto = 0
          WHERE compra_id = ?1 AND ordem = 0",
        [&id],
    )
    .unwrap();
    let itens = ficha(c, &id).unwrap().itens;
    let itens = itens.into_iter().map(|i| ItemEntrada {
        id: i.id,
        acao: "nova".into(),
        fator: "1".into(),
        ..Default::default()
    });
    atualizar(c, &CompraEntrada { id: id.clone(), itens: itens.collect(), ..Default::default() }).unwrap();
    let avisos: Vec<bool> = ficha(c, &id).unwrap().itens.iter().map(|i| i.nova_sem_preco).collect();
    assert_eq!(avisos, [true, false, false]);
    liberar_para_teste(c, d, &id);
    lancar(c, d, &u, &id).unwrap();
    let f = ficha(c, &id).unwrap();
    let brinde = produtos::ficha(c, &f.itens[0].peca.as_ref().unwrap().id).unwrap();
    assert!(brinde.preco_aberto && brinde.custo.is_empty());
    assert!(brinde.precos.iter().all(|p| p.preco.is_empty() && p.lucro.is_empty()));
    assert_eq!(brinde.acompanha, Some(true));
}
