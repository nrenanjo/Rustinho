//! 0.9.20, peças e preços: o que o gerente arquivou nas pendências nunca entra neste caixa, e o que depende disso não
//! entra pela metade. A nota de compra de uma peça ou de um fornecedor arquivado espera inteira, com a tela dizendo por
//! quê, e pode ser arquivada; nada fica apontando para o que não existe aqui. Se o cadastro arquivado chegar de novo, a
//! nota entra sozinha, com todos os itens. E a nota que parou no meio, seguindo o que a tela manda, entra uma vez só.
//!
//! Só a mudança de preços não espera: as tabelas valem para todas as peças. A da peça arquivada fica guardada com ela, sem
//! virar uma pendência nova, e vem junto quando ela volta.

use std::collections::{BTreeMap, BTreeSet};

use super::testes_precos_acabamento::*;
use super::testes_precos_na_troca::*;
use super::testes_precos_sobras::{
    chave, dado, loja_que_importou, notas_de_compra, partes_lidas, pecas_sem_preco, quantos,
};
use super::*;
use crate::banco::Banco;
use crate::{produtos, Servico};

/// A loja que importou as notas, e o outro caixa, que recebeu tudo com um registro estragado (o da posição `ruim`).
struct Caso {
    _pasta: Pasta,
    s: Servico,
    b: Banco,
    lista: Vec<Alteracao>,
    origem: String,
    ruim: usize,
    todas: BTreeMap<String, i64>,
    pecas: i64,
}

fn com_um_estragado(nome: &str, escolher: impl FnOnce(&[Alteracao]) -> usize) -> Caso {
    let (pasta, mut s, mut b, lista) = loja_que_importou(nome);
    let origem = s.banco_para_teste().dispositivo.clone();
    let todas = notas_de_compra(s.banco_para_teste());
    let pecas = quantos(s.banco_para_teste(), "produto");
    let ruim = escolher(&lista);
    let mut chegam = lista.clone();
    chegam[ruim].dados = Some("[]".into());
    for l in chegam.chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &origem, l);
    }
    Caso { _pasta: pasta, s, b, lista, origem, ruim, todas, pecas }
}

fn itens(lista: &[Alteracao]) -> Vec<&Alteracao> {
    lista.iter().filter(|x| x.tabela == "compra_item").collect()
}

/// Um preço de uma peça que está numa nota de compra.
fn preco_de_peca_de_nota(lista: &[Alteracao]) -> usize {
    let itens = itens(lista);
    lista
        .iter()
        .position(|x| {
            x.tabela == "produto_preco" && itens.iter().any(|i| dado(i, "produto_id") == dado(x, "produto_id"))
        })
        .unwrap()
}

/// O cadastro do fornecedor de uma nota de compra.
fn fornecedor_de_nota(lista: &[Alteracao]) -> usize {
    let fornecedores: BTreeSet<String> =
        lista.iter().filter(|x| x.tabela == "compra").map(|x| dado(x, "fornecedor_id")).collect();
    lista.iter().position(|x| x.tabela == "pessoa" && fornecedores.contains(&chave(x))).unwrap()
}

fn arquivar(b: &mut Banco, alteracao_id: &str) {
    let tx = b.conn.transaction().unwrap();
    arquivar_pendencia(&tx, alteracao_id, "conferido na loja", "gerente").unwrap();
    tx.commit().unwrap();
}

/// O gerente arquiva o cadastro estragado ("Peça e os preços dela", ou o fornecedor), e as pendências são tentadas de novo.
fn arquivar_o_estragado(b: &mut Banco) {
    let alvo = da_lista(b).into_iter().find(|p| p.motivo == "invalida" && p.estado == "pendente").unwrap();
    arquivar(b, &alvo.alteracao_id);
    reaplicar(b);
}

fn reaplicar(b: &mut Banco) -> usize {
    let mut n = 0;
    loop {
        match reaplicar_pendencias(&mut b.conn).unwrap() {
            0 => return n,
            r => n += r,
        }
    }
}

/// As referências que o banco acusa: as linhas que apontam para um registro que não existe.
fn quebradas(b: &Banco) -> i64 {
    um(b, "SELECT COUNT(*) FROM pragma_foreign_key_check")
}

fn pendentes(b: &Banco) -> Vec<Pendencia> {
    da_lista(b).into_iter().filter(|p| p.estado == "pendente").collect()
}

fn lancar(b: &mut Banco, nota: &str) -> Result<i64, String> {
    let u: String = um(b, "SELECT id FROM usuario LIMIT 1");
    let d = b.dispositivo.clone();
    b.conn.execute("UPDATE compra SET autorizacao = 'confirmada_gerente' WHERE id = ?1", [nota]).unwrap();
    let tx = b.conn.transaction().unwrap();
    let r = crate::compras::lancar(&tx, &d, &u, nota).map(|x| x.itens_estoque).map_err(|e| e.to_string());
    if r.is_ok() {
        tx.commit().unwrap();
    }
    r
}

/// Depois de arquivar: nada aponta para o que não existe; as notas que esperam não aparecem; na tela, cada uma diz que
/// espera o cadastro arquivado, e o que mais dependia dele também; tudo isso pode ser arquivado.
fn esperam_o_arquivado(b: &Banco, todas: &BTreeMap<String, i64>, esperam: &BTreeSet<String>) -> Vec<Pendencia> {
    assert_eq!(quebradas(b), 0, "referências quebradas");
    let r = conferir_referencias(&b.conn).unwrap();
    assert_eq!((r.esperando, r.quebradas), (0, 0));
    let mut aqui = todas.clone();
    aqui.retain(|nota, _| !esperam.contains(nota));
    assert_eq!(notas_de_compra(b), aqui, "só as notas inteiras");
    let lista = pendentes(b);
    let (notas, outras): (Vec<&Pendencia>, Vec<&Pendencia>) = lista.iter().partition(|p| p.o_que == "Nota de compra");
    assert_eq!(notas.len(), esperam.len(), "{:?}", lista.iter().map(|p| &p.o_que).collect::<Vec<_>>());
    for p in &notas {
        assert_eq!(
            (p.motivo.as_str(), p.texto_motivo.as_str(), p.detalhe.as_str(), p.ultimo_erro.as_str(), p.pode_arquivar),
            ("depende_de_arquivada", "Depende de uma arquivada", TEXTO_NOTA_ESPERA_ARQUIVADA, "", true)
        );
    }
    // A ligação da peça com o fornecedor, que só existe pelos dois.
    assert!(!outras.is_empty());
    for p in &outras {
        assert_eq!(
            (p.motivo.as_str(), p.detalhe.as_str(), p.ultimo_erro.as_str(), p.pode_arquivar),
            ("depende_de_arquivada", TEXTO_DEPENDE_DE_ARQUIVADA, "", true),
            "{}",
            p.o_que
        );
    }
    lista
}

/// B2 da revisão da volta 2: a peça de uma nota chega estragada, e o gerente arquiva "Peça e os preços dela". A nota não
/// entra sem a peça de um item (nem com o item apontando para uma peça que não há aqui): espera inteira, diz por quê e pode
/// ser arquivada. Tentada de novo a cada minuto, só a parte que espera é lida. Arquivada, nada fica pendente nem quebrado.
#[test]
fn a_nota_espera_a_peca_que_o_gerente_arquivou() {
    let mut c = com_um_estragado("arquivada-peca", preco_de_peca_de_nota);
    let peca = dado(&c.lista[c.ruim], "produto_id");
    let esperam: BTreeSet<String> =
        itens(&c.lista).iter().filter(|i| dado(i, "produto_id") == peca).map(|i| dado(i, "compra_id")).collect();
    assert!(!esperam.is_empty());
    // A nota e uma peça nunca vêm na mesma mudança: é por isso que a peça que volta não traz uma nota pela metade.
    let mudancas = |tabela: &str| -> BTreeSet<Option<String>> {
        let da_tabela = c.lista.iter().filter(|x| x.tabela == tabela && x.marca.total > 0);
        da_tabela.map(|x| x.operacao_id.clone()).collect()
    };
    assert!(!mudancas("produto").is_empty() && mudancas("produto").is_disjoint(&mudancas("compra")));
    arquivar_o_estragado(&mut c.b);
    let b = &mut c.b;
    let lista = esperam_o_arquivado(b, &c.todas, &esperam);
    assert_eq!((quantos(b, "produto"), pecas_sem_preco(b)), (c.pecas - 1, 0));
    let da_peca: i64 = b
        .conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM compra_item WHERE produto_id = ?1)
                  + (SELECT COUNT(*) FROM produto_fornecedor WHERE produto_id = ?1)
                  + (SELECT COUNT(*) FROM produto_gtin WHERE produto_id = ?1)
                  + (SELECT COUNT(*) FROM produto_preco WHERE produto_id = ?1)",
            [&peca],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(da_peca, 0, "nada da peça arquivada");
    for nota in &esperam {
        assert!(lancar(b, nota).is_err(), "lançou uma nota que não chegou inteira");
    }
    // A nova tentativa lê só a parte que espera, de cada nota, e nada muda.
    let lidas = partes_lidas(|| assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 0));
    assert_eq!(lidas, esperam.len());
    let textos = |l: &[Pendencia]| l.iter().map(|p| (p.alteracao_id.clone(), p.detalhe.clone())).collect::<Vec<_>>();
    assert_eq!(textos(&pendentes(b)), textos(&lista));
    // O gerente arquiva também o que esperava: nada fica pendente, e nada se quebra.
    for p in &lista {
        arquivar(b, &p.alteracao_id);
    }
    assert_eq!((estados(b), quebradas(b), reaplicar(b)), ((0, 0), 0, 0));
}

/// O mesmo com o fornecedor de uma nota. Enquanto o cadastro dele está pendente, a nota diz, sem termo técnico, que
/// aparece sozinha; arquivado o fornecedor, a nota e a ligação das peças com ele esperam, e nada aponta para ele.
#[test]
fn a_nota_espera_o_fornecedor_que_o_gerente_arquivou() {
    let mut c = com_um_estragado("arquivada-fornecedor", fornecedor_de_nota);
    let fornecedor = chave(&c.lista[c.ruim]);
    assert_eq!(c.lista.iter().filter(|x| x.tabela == "pessoa" && chave(x) == fornecedor).count(), 1);
    let esperam: BTreeSet<String> =
        c.lista.iter().filter(|x| x.tabela == "compra" && dado(x, "fornecedor_id") == fornecedor).map(chave).collect();
    assert!(!esperam.is_empty());
    let notas: Vec<Pendencia> = pendentes(&c.b).into_iter().filter(|p| p.o_que == "Nota de compra").collect();
    assert_eq!(notas.len(), esperam.len());
    for p in &notas {
        assert_eq!((p.motivo.as_str(), p.detalhe.as_str()), ("dependencia_suspensa", TEXTO_NOTA_ESPERA_OUTRA));
    }
    arquivar_o_estragado(&mut c.b);
    let b = &c.b;
    esperam_o_arquivado(b, &c.todas, &esperam);
    assert_eq!((quantos(b, "produto"), pecas_sem_preco(b)), (c.pecas, 0));
    let do_fornecedor: i64 = b
        .conn
        .query_row(
            "SELECT (SELECT COUNT(*) FROM compra WHERE fornecedor_id = ?1)
                  + (SELECT COUNT(*) FROM produto_fornecedor WHERE fornecedor_id = ?1)",
            [&fornecedor],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(do_fornecedor, 0, "nada aponta para o fornecedor arquivado");
}

/// A peça arquivada muda no caixa de onde veio e chega de novo: a nota que a esperava entra sozinha, com todos os itens,
/// e nada fica pendente nem quebrado.
#[test]
fn a_peca_arquivada_que_chega_de_novo_completa_a_nota() {
    let mut c = com_um_estragado("arquivada-volta", preco_de_peca_de_nota);
    let peca = dado(&c.lista[c.ruim], "produto_id");
    arquivar_o_estragado(&mut c.b);
    assert!(notas_de_compra(&c.b).len() < c.todas.len());
    let desde = seq_maxima(&c.s.banco_para_teste().conn).unwrap();
    let mut f = ok(&mut c.s, "produto_abrir", json!({ "id": peca }));
    f["nome"] = json!(format!("{} (conferida)", f["nome"].as_str().unwrap()));
    ok(&mut c.s, "produto_salvar", f);
    let depois = registro(c.s.banco_para_teste(), desde);
    assert!(depois.iter().any(|x| x.tabela == "produto"));
    lote_com_cursor(&mut c.b, &c.origem, &depois);
    reaplicar(&mut c.b);
    assert_eq!(notas_de_compra(&c.b), c.todas);
    assert_eq!((estados(&c.b), quebradas(&c.b)), ((0, 0), 0));
    // Os preços vieram com ela, menos o que chegou estragado, e a linha que continua arquivada diz isso.
    let a = c.s.banco_para_teste();
    assert_eq!(linhas_de_preco(&c.b, &peca), linhas_de_preco(a, &peca) - 1);
    let [(id, diz)] = arquivadas(&c.b).try_into().unwrap();
    assert!(id == c.lista[c.ruim].id && diz.ends_with(TEXTO_VOLTOU_SEM_UM_PRECO), "{diz}");
    // Outro preço dela que muda não completa a ficha, e a linha continua a dizer; o que faltava, quando muda, completa.
    lote_com_cursor(&mut c.b, &c.origem, &digitar(a, &peca, 4_321));
    assert!(arquivadas(&c.b)[0].1.ends_with(TEXTO_VOLTOU_SEM_UM_PRECO));
    let corrigido = mudanca(a, |con| {
        let sql = "UPDATE produto_preco SET preco = preco + 1 WHERE json_array(produto_id, tabela) = json(?1)";
        assert_eq!(con.execute(sql, [&c.lista[c.ruim].chave]).unwrap(), 1);
    });
    lote_com_cursor(&mut c.b, &c.origem, &corrigido);
    assert_eq!((retrato(&c.b), estados(&c.b)), (retrato(a), (0, 0)));
    assert!(!arquivadas(&c.b)[0].1.contains(TEXTO_VOLTOU_SEM_UM_PRECO));
}

/// A nota que parou no meio manda arquivar primeiro e só depois importar o XML. Nessa ordem, mesmo que o resto chegue
/// depois, ela entra uma vez só, e o estoque não dobra.
#[test]
fn a_nota_parada_arquivada_antes_de_importar_entra_uma_vez_so() {
    let (_pasta, mut s, mut b, lista) = loja_que_importou("parada-arquivar-primeiro");
    let origem = s.banco_para_teste().dispositivo.clone();
    let todas = notas_de_compra(s.banco_para_teste());
    let cab = lista.iter().rposition(|x| x.tabela == "compra").unwrap();
    let (nota, xml) = (dado(&lista[cab], "id"), dado(&lista[cab], "xml"));
    config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
    for l in lista[..cab + 2].chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &origem, l);
    }
    envelhecer(&b, 48);
    let parada = da_lista(&b).into_iter().find(|p| p.estado == "esperando" && p.o_que == "Nota de compra").unwrap();
    assert!(
        parada.detalhe.contains(
            "rquive esta pendência primeiro e depois importe o XML dela em Compras: assim a nota não entra duas vezes."
        ),
        "{}",
        parada.detalhe
    );
    assert!(!parada.detalhe.contains("depois arquive"), "{}", parada.detalhe);
    arquivar(&mut b, &parada.alteracao_id);
    let u: String = um(&b, "SELECT id FROM usuario LIMIT 1");
    let d = b.dispositivo.clone();
    let tx = b.conn.transaction().unwrap();
    let nova = crate::compras::importar_xml(&tx, &d, &u, &xml).unwrap();
    tx.commit().unwrap();
    let antes = quantos(&b, "estoque_movimento");
    assert_eq!(lancar(&mut b, &nova).unwrap(), todas[&nota]);
    for l in lista[cab + 2..].chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &origem, l);
    }
    reaplicar(&mut b);
    let aqui = notas_de_compra(&b);
    assert!(!aqui.contains_key(&nota) && aqui.contains_key(&nova), "{aqui:?}");
    assert_eq!(aqui.len(), todas.len());
    assert_eq!(quantos(&b, "estoque_movimento") - antes, todas[&nota], "o estoque não dobra");
    assert_eq!((estados(&b), quebradas(&b)), ((0, 0), 0));
}

// ------------------------------------------------------------------------------ a peça arquivada não segura as outras

/// Uma loja com duas peças à venda nos dois caixas, e outras que o gerente daqui arquivou.
struct Loja {
    a: Banco,
    u: String,
    b: Banco,
    /// As arquivadas aqui, na ordem em que chegaram.
    pecas: Vec<String>,
}

/// Uma peça nova, com estoque e código de barras: o que os outros caixas vão receber é uma mudança só.
fn peca_nova(a: &mut Banco, u: &str, nome: &str) -> (String, Vec<Alteracao>) {
    let (d, mut id) = (a.dispositivo.clone(), String::new());
    let lista = mudanca(a, |c| {
        let mut f = produtos::ficha_nova(c).unwrap();
        (f.nome, f.custo, f.estoque_inicial) = (nome.into(), "10,00".into(), "50".into());
        f.aplicacoes =
            vec![produtos::AplicacaoFicha { montadora: "Fiat".into(), modelo: "Uno".into(), ..Default::default() }];
        id = produtos::salvar(c, &d, u, &f).unwrap();
    });
    for tabela in ["produto", "produto_preco", "produto_aplicacao", "estoque_movimento"] {
        assert!(lista.iter().any(|x| x.tabela == tabela && x.marca.total == lista.len() as i64), "{tabela}: {lista:?}");
    }
    (id, lista)
}

/// A pessoa mexe na ficha da peça, no caixa de origem.
fn mexer_na_ficha(a: &mut Banco, u: &str, id: &str, mexer: impl FnOnce(&mut produtos::ProdutoFicha)) -> Vec<Alteracao> {
    let d = a.dispositivo.clone();
    mudanca(a, |c| {
        let mut f = produtos::ficha(c, id).unwrap();
        mexer(&mut f);
        produtos::salvar(c, &d, u, &f).unwrap();
    })
}

fn mudar_o_nome(a: &mut Banco, u: &str, id: &str) -> Vec<Alteracao> {
    let lista = mexer_na_ficha(a, u, id, |f| f.nome.push_str(" (conferida)"));
    assert!(lista.iter().all(|x| x.tabela != "produto_preco"), "só o cadastro");
    lista
}

/// A mudança parou no meio, o gerente a arquivou, e o resto dela chegou depois: está inteira, e toda arquivada.
fn arquivar_a_que_parou(b: &mut Banco, origem: &str, lista: &[Alteracao]) {
    let (ultima, comeco) = lista.split_last().unwrap();
    lote_com_cursor(b, origem, comeco);
    envelhecer(b, 48);
    arquivar(b, &comeco[0].id);
    lote_com_cursor(b, origem, std::slice::from_ref(ultima));
    assert_eq!(estados(b), (0, 0));
}

fn loja_com_arquivadas(mut b: Banco, vendidas: usize, arquivadas: usize) -> Loja {
    let (mut a, u, _) = loja(vendidas);
    levar(&a, &mut b);
    let pecas = (1..=arquivadas)
        .map(|i| {
            let (id, lista) = peca_nova(&mut a, &u, &format!("Vela {i}"));
            arquivar_a_que_parou(&mut b, &a.dispositivo, &lista);
            id
        })
        .collect();
    assert_eq!(quantos(&b, "produto"), vendidas as i64);
    Loja { a, u, b, pecas }
}

fn em_memoria() -> Banco {
    Banco::em_memoria().unwrap()
}

/// Os preços de uma peça, para comparar dois caixas.
fn precos_de(b: &Banco, peca: &str) -> String {
    um(
        b,
        &format!(
            "SELECT json_group_array(json_array(tabela, preco, lucro, protegido, geracao))
               FROM (SELECT * FROM produto_preco WHERE produto_id = '{peca}' ORDER BY tabela)"
        ),
    )
}

fn linhas_de_preco(b: &Banco, peca: &str) -> i64 {
    um(b, &format!("SELECT COUNT(*) FROM produto_preco WHERE produto_id = '{peca}'"))
}

/// O que é da peça, fora os preços: o estoque e o que está na ficha.
fn resto_da_peca(b: &Banco, peca: &str) -> String {
    um(
        b,
        &format!(
            "SELECT json_array((SELECT SUM(quantidade) FROM estoque_movimento WHERE produto_id = '{peca}'),
                               (SELECT COUNT(*) FROM estoque_movimento WHERE produto_id = '{peca}'),
                               (SELECT json_group_array(montadora || modelo) FROM produto_aplicacao WHERE produto_id = '{peca}'),
                               (SELECT nome || codigo || custo || codigos FROM produto WHERE id = '{peca}'))"
        ),
    )
}

/// As arquivadas da lista, e o que cada uma diz.
fn arquivadas(b: &Banco) -> Vec<(String, String)> {
    da_lista(b).into_iter().filter(|p| p.estado == "arquivada_manual").map(|p| (p.alteracao_id, p.detalhe)).collect()
}

/// "Reaplicar uma tabela" na origem, com peças arquivadas aqui: as outras ficam com os preços de agora, de uma vez; as
/// arquivadas não aparecem, nada aponta para elas nem fica pendente, e a pendência que já existia diz que os preços dela
/// estão guardados. Um terceiro caixa, que só fala com este, recebe a mudança inteira, também os preços delas. E cada
/// uma, quando o cadastro muda e ela volta, vem com os preços de agora, o estoque e o resto da ficha.
fn a_tabela_entra_sem_as_arquivadas(vendidas: usize, quantas: usize) {
    let mut l = loja_com_arquivadas(em_memoria(), vendidas, quantas);
    let origem = l.a.dispositivo.clone();
    let mut terceiro = outro_caixa(&l.a);
    let antes = arquivadas(&l.b);
    assert_eq!(antes.len(), quantas);
    let daqui = seq_maxima(&l.b.conn).unwrap();
    let tabela = aplicar_a_tabela(&mut l.a, &l.u, 12_345);
    for p in &l.pecas {
        assert!(tabela.iter().any(|x| x.tabela == "produto_preco" && dado(x, "produto_id") == *p));
    }
    lote_com_cursor(&mut l.b, &origem, &tabela);
    assert_eq!((estados(&l.b), quebradas(&l.b)), ((0, 0), 0), "nada espera, e nada aponta para o que não existe");
    let das_vendidas = |b: &Banco| -> Vec<(i64, bool)> { revenda(b).into_iter().take(vendidas).collect() };
    assert_eq!(revenda(&l.b), das_vendidas(&l.a));
    assert!(revenda(&l.b).iter().all(|(preco, _)| *preco == 2235), "{:?}", revenda(&l.b));
    assert_eq!(um::<i64>(&l.b, "SELECT lucro_padrao FROM tabela_preco WHERE numero = 2"), 12_345);
    for p in &l.pecas {
        assert_eq!(linhas_de_preco(&l.b, p), 0);
    }
    // As mesmas pendências, e cada uma diz onde estão os preços novos.
    let com_os_precos = |l: Vec<(String, String)>| {
        l.into_iter().map(|(id, d)| (id, format!("{d} {TEXTO_PRECOS_COM_A_ARQUIVADA}"))).collect()
    };
    let dizem: Vec<(String, String)> = com_os_precos(antes.clone());
    assert_eq!(arquivadas(&l.b), dizem);
    // O terceiro caixa, por este.
    let novas = registro(&l.b, daqui);
    assert_eq!(novas.len(), tabela.len(), "vai inteira para os outros caixas");
    lote_com_cursor(&mut terceiro, &l.b.dispositivo, &novas);
    assert_eq!((retrato(&terceiro), estados(&terceiro)), (retrato(&l.a), (0, 0)));
    // A mesma mudança, de novo e por outro caixa, não muda nada.
    lote_com_cursor(&mut l.b, &terceiro.dispositivo, &tabela);
    assert_eq!((estados(&l.b), arquivadas(&l.b)), ((0, 0), dizem));
    // Uma de cada vez, elas voltam.
    for (i, p) in l.pecas.iter().enumerate() {
        let volta = mudar_o_nome(&mut l.a, &l.u, p);
        lote_com_cursor(&mut l.b, &origem, &volta);
        assert!(linhas_de_preco(&l.a, p) >= 2);
        assert_eq!((precos_de(&l.b, p), resto_da_peca(&l.b, p)), (precos_de(&l.a, p), resto_da_peca(&l.a, p)));
        assert_eq!((estados(&l.b), quebradas(&l.b), arquivadas(&l.b).len()), ((0, 0), 0, quantas - i - 1));
    }
    assert_eq!(retrato(&l.b), retrato(&l.a));
}

#[test]
fn a_mudanca_de_tabela_entra_sem_as_pecas_arquivadas() {
    a_tabela_entra_sem_as_arquivadas(2, 1);
    a_tabela_entra_sem_as_arquivadas(2, 2);
    a_tabela_entra_sem_as_arquivadas(0, 2);
}

#[test]
fn a_mudanca_grande_tambem_entra_sem_as_pecas_arquivadas() {
    let _grandes = todas_sao_grandes();
    a_tabela_entra_sem_as_arquivadas(2, 1);
    a_tabela_entra_sem_as_arquivadas(2, 2);
    a_tabela_entra_sem_as_arquivadas(0, 2);
}

/// Uma tabela com centenas de partes, em vários lotes, com o Rustinho fechando no meio: antes da última parte nenhum preço
/// muda; depois, entram todos, menos o da peça arquivada, que fica guardado e vem com ela.
#[test]
fn com_a_queda_no_meio_a_tabela_entra_uma_vez_so_e_sem_a_arquivada() {
    for grande in [false, true] {
        let _grandes = grande.then(todas_sao_grandes);
        let pasta = Pasta::nova("arquivada-queda");
        let mut l = loja_com_arquivadas(Banco::abrir(&pasta.banco()).unwrap(), 1, 1);
        let origem = l.a.dispositivo.clone();
        let desde = seq_maxima(&l.a.conn).unwrap();
        muitas_pecas(&l.a, 150);
        for x in registro(&l.a, desde).chunks(LOTE as usize) {
            lote_com_cursor(&mut l.b, &origem, x);
        }
        let antes = retrato(&l.b);
        let tabela = aplicar_a_tabela(&mut l.a, &l.u, 12_345);
        assert!(tabela.len() > LOTE as usize && tabela.len() < 1000, "{}", tabela.len());
        for x in tabela.chunks(90) {
            assert_eq!(retrato(&l.b), antes, "nada muda antes de chegar toda");
            drop(l.b);
            l.b = Banco::abrir(&pasta.banco()).unwrap();
            lote_com_cursor(&mut l.b, &origem, x);
        }
        let p = l.pecas[0].clone();
        assert_eq!((estados(&l.b), quebradas(&l.b), linhas_de_preco(&l.b, &p)), ((0, 0), 0, 0));
        assert_eq!(revenda(&l.b).len(), 151);
        assert!(revenda(&l.b).iter().all(|(preco, _)| *preco == 2235));
        drop(l.b);
        l.b = Banco::abrir(&pasta.banco()).unwrap();
        lote_com_cursor(&mut l.b, &origem, &mudar_o_nome(&mut l.a, &l.u, &p));
        assert_eq!((retrato(&l.b), estados(&l.b)), (retrato(&l.a), (0, 0)));
    }
}

/// A mudança grande é lida antes e gravada depois. Se a peça arquivada volta nesse intervalo, por outro caixa, o preço novo
/// dela entra também: ela não fica com o de antes.
#[test]
fn a_peca_que_volta_enquanto_a_mudanca_grande_espera_fica_com_o_preco_novo() {
    let _grandes = todas_sao_grandes();
    let pasta = Pasta::nova("arquivada-intervalo");
    let mut l = loja_com_arquivadas(Banco::abrir(&pasta.banco()).unwrap(), 1, 1);
    let origem = l.a.dispositivo.clone();
    let p = l.pecas[0].clone();
    let tabela = aplicar_a_tabela(&mut l.a, &l.u, 12_345);
    let volta = mudar_o_nome(&mut l.a, &l.u, &p);
    let caminho = pasta.banco();
    super::aplicacao::ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |_| {
            let mut outra = abrir_conexao(&caminho).unwrap();
            aplicar_de(&mut outra, &volta, "outro", None).unwrap();
        }))
    });
    lote_com_cursor(&mut l.b, &origem, &tabela);
    assert_eq!((retrato(&l.b), estados(&l.b), quebradas(&l.b)), (retrato(&l.a), (0, 0), 0));
}

/// O preço digitado numa peça arquivada, sozinho ou as cinco linhas da ficha, quantas vezes for: nenhuma pendência nova. A
/// que já existe diz que os preços mudaram, e a peça, quando volta, vem com o último.
#[test]
fn o_preco_digitado_numa_peca_arquivada_nao_cria_pendencias() {
    let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
    let (origem, p) = (l.a.dispositivo.clone(), l.pecas[0].clone());
    let antes = arquivadas(&l.b);
    let guardadas = quantos(&l.b, "sync_pendencia");
    for preco in [2_100, 2_200, 2_300] {
        let ficha = digitar(&mut l.a, &p, preco);
        // A primeira vez protege as cinco linhas; depois, só muda a do preço digitado.
        assert_eq!((ficha.len(), ficha[0].marca.total), if preco == 2_100 { (5, 5) } else { (1, 0) });
        lote_com_cursor(&mut l.b, &origem, &ficha);
        let uma_so = mudanca(&mut l.a, |c| {
            let sql = "UPDATE produto_preco SET preco = ?2 WHERE produto_id = ?1 AND tabela = 2";
            c.execute(sql, params![p, preco + 50]).unwrap();
        });
        assert_eq!((uma_so.len(), uma_so[0].marca.total), (1, 0));
        lote_com_cursor(&mut l.b, &origem, &uma_so);
        reaplicar(&mut l.b);
        assert_eq!((estados(&l.b), quebradas(&l.b), quantos(&l.b, "sync_pendencia")), ((0, 0), 0, guardadas));
        let dizem = arquivadas(&l.b);
        assert_eq!((dizem.len(), &dizem[0].0), (1, &antes[0].0));
        assert_eq!(dizem[0].1, format!("{} {TEXTO_PRECOS_COM_A_ARQUIVADA}", antes[0].1));
    }
    lote_com_cursor(&mut l.b, &origem, &mudar_o_nome(&mut l.a, &l.u, &p));
    assert_eq!((retrato(&l.b), estados(&l.b)), (retrato(&l.a), (0, 0)));
    assert!(precos_de(&l.b, &p).contains("[2,2350,"), "{}", precos_de(&l.b, &p));
    assert!(arquivadas(&l.b).is_empty());
}

/// O mesmo quando o cadastro arquivado veio sozinho, sem os preços: a linha dele também diz onde estão os que mudaram.
#[test]
fn o_cadastro_arquivado_sozinho_tambem_diz_onde_estao_os_precos() {
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (p, _) = peca_nova(&mut a, &u, "Vela");
    let trocar_o_nome = |a: &mut Banco, nome: &str| {
        let lista = mudanca(a, |c| {
            c.execute("UPDATE produto SET nome = ?2 WHERE id = ?1", [p.as_str(), nome]).unwrap();
        });
        assert_eq!((lista.len(), lista[0].marca.total), (1, 0));
        lista
    };
    let mut presente = outro_caixa(&a);
    let mut nome = trocar_o_nome(&mut a, "Vela nova");
    nome[0].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &nome);
    lote_com_cursor(&mut presente, &origem, &nome);
    assert!(aviso_ao_arquivar(&pendentes(&b)[0]).contains("pode voltar"));
    assert!(!aviso_ao_arquivar(&pendentes(&presente)[0]).contains("voltar"));
    arquivar_o_estragado(&mut b);
    let antes = arquivadas(&b);
    lote_com_cursor(&mut b, &origem, &digitar(&mut a, &p, 2_500));
    assert_eq!((estados(&b), quebradas(&b)), ((0, 0), 0));
    assert_eq!(arquivadas(&b), [(antes[0].0.clone(), format!("{}. {TEXTO_PRECOS_COM_A_ARQUIVADA}", antes[0].1))]);
    lote_com_cursor(&mut b, &origem, &trocar_o_nome(&mut a, "Vela de agora"));
    assert_eq!((precos_de(&b, &p), estados(&b)), (precos_de(&a, &p), (0, 0)));
    assert_eq!(arquivadas(&b), antes);
}

/// O gerente arquivou também um preço que esperava a peça, como a versão de antes fazia: esse também vem com ela.
#[test]
fn o_preco_que_foi_arquivado_sozinho_tambem_volta_com_a_peca() {
    let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
    let (origem, p) = (l.a.dispositivo.clone(), l.pecas[0].clone());
    let digitado = digitar(&mut l.a, &p, 2_100);
    for x in &digitado {
        super::aplicacao::guardar_pendencia(&l.b.conn, &origem, x, "dependencia_suspensa", TEXTO_DEPENDE_DE_ARQUIVADA)
            .unwrap();
    }
    arquivar(&mut l.b, &digitado[0].id);
    assert_eq!((estados(&l.b), arquivadas(&l.b).len()), ((0, 0), 2));
    lote_com_cursor(&mut l.b, &origem, &mudar_o_nome(&mut l.a, &l.u, &p));
    assert_eq!((retrato(&l.b), estados(&l.b)), (retrato(&l.a), (0, 0)));
    assert!(arquivadas(&l.b).is_empty());
}

/// Enquanto o cadastro da peça é uma pendência, a mudança de tabela espera por ele, e a linha dela diz o que fazer: não
/// arquivar os preços de todas no lugar da peça. Arquivada a peça, os das outras entram sozinhos.
#[test]
fn a_mudanca_de_tabela_diz_que_arquivar_deixa_de_fora_os_precos_de_todas() {
    let (mut a, u, _) = loja(2);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (_, mut peca) = peca_nova(&mut a, &u, "Vela");
    let ruim = peca.iter().position(|x| x.tabela == "produto_preco").unwrap();
    peca[ruim].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &peca);
    let tabela = aplicar_a_tabela(&mut a, &u, 12_345);
    lote_com_cursor(&mut b, &origem, &tabela);
    let espera = pendentes(&b).into_iter().find(|p| p.o_que == "Mudança de preços").unwrap();
    assert_eq!(
        (espera.motivo.as_str(), espera.detalhe, espera.pode_arquivar),
        ("dependencia_suspensa", format!("{TEXTO_PRECOS_ESPERAM_OUTRA} {TEXTO_ARQUIVAR_PRECOS}"), true)
    );
    arquivar_o_estragado(&mut b);
    assert_eq!((estados(&b), quebradas(&b)), ((0, 0), 0));
    assert_eq!(revenda(&b), [(2235, false), (2235, false)]);
}

/// Só o preço não segura as outras. Se a mesma mudança traz mais alguma coisa da peça arquivada, ela espera inteira, sem
/// entrar pela metade, e a linha diz o que se perde ao arquivar. Quando a peça volta, entra tudo.
#[test]
fn a_mudanca_de_precos_que_traz_mais_da_peca_arquivada_espera_inteira() {
    let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
    let (origem, p) = (l.a.dispositivo.clone(), l.pecas[0].clone());
    let antes = revenda(&l.b);
    let mudou = mudanca(&mut l.a, |c| {
        c.execute("UPDATE produto_preco SET preco = 3000, protegido = 1 WHERE tabela = 2", []).unwrap();
        c.execute("INSERT INTO produto_aplicacao (id, produto_id, montadora) VALUES ('mais', ?1, 'Fiat')", [&p])
            .unwrap();
    });
    assert_eq!((mudou.len(), mudou[0].marca.total), (3, 3));
    lote_com_cursor(&mut l.b, &origem, &mudou);
    let [espera] = pendentes(&l.b).try_into().unwrap();
    assert_eq!(
        (espera.o_que.as_str(), espera.motivo.as_str(), espera.detalhe),
        ("Mudança de preços", "depende_de_arquivada", format!("{TEXTO_DEPENDE_DE_ARQUIVADA} {TEXTO_ARQUIVAR_PRECOS}"))
    );
    assert_eq!((revenda(&l.b), quebradas(&l.b)), (antes, 0));
    lote_com_cursor(&mut l.b, &origem, &mudar_o_nome(&mut l.a, &l.u, &p));
    reaplicar(&mut l.b);
    assert_eq!((retrato(&l.b), resto_da_peca(&l.b, &p)), (retrato(&l.a), resto_da_peca(&l.a, &p)));
    assert_eq!((estados(&l.b), quebradas(&l.b)), ((0, 0), 0));
}

/// A peça que usa um fornecedor arquivado espera inteira, com os preços dela, e a linha diz que arquivar deixa tudo isso de
/// fora. O fornecedor que chega de novo a solta.
#[test]
fn a_peca_que_usa_um_fornecedor_arquivado_diz_o_que_fica_de_fora() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let mut fornecedor = mudanca(&mut a, |c| {
        c.execute(
            "INSERT INTO pessoa (id, codigo, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('f1', 900, 'Distribuidora', '2026', '2026', 'd')",
            [],
        )
        .unwrap();
    });
    let certo = fornecedor[0].dados.replace("[]".into());
    lote_com_cursor(&mut b, &origem, &fornecedor);
    arquivar_o_estragado(&mut b);
    let peca = mudanca(&mut a, |c| {
        c.execute("UPDATE produto SET nome = 'Peça 1 A' WHERE id = ?1", [&ids[0]]).unwrap();
        c.execute("UPDATE produto_preco SET preco = 2000 WHERE produto_id = ?1 AND tabela = 2", [&ids[0]]).unwrap();
        c.execute(
            "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, atualizado_em)
             VALUES ('f1', 'X1', 'X-1', ?1, '2026')",
            [&ids[0]],
        )
        .unwrap();
    });
    lote_com_cursor(&mut b, &origem, &peca);
    let [p] = pendentes(&b).try_into().unwrap();
    assert_eq!(
        (p.o_que.as_str(), p.motivo.as_str(), p.detalhe, p.ultimo_erro.as_str()),
        (
            "Peça e os preços dela",
            "depende_de_arquivada",
            format!("{TEXTO_DEPENDE_DE_ARQUIVADA} {TEXTO_ARQUIVAR_PECA}"),
            ""
        )
    );
    assert_eq!(revenda(&b), [(1800, false)]);
    let mut de_novo = fornecedor[0].clone();
    (de_novo.id, de_novo.ordem, de_novo.dados) = ("f1-de-novo".into(), de_novo.ordem + 1, certo);
    lote_com_cursor(&mut b, &origem, &[de_novo]);
    reaplicar(&mut b);
    assert_eq!((revenda(&b), estados(&b), quebradas(&b)), (vec![(2000, false)], (0, 0), 0));
}

// --------------------------------------------------------------------------------------- cada guarda de `Lote`, com o caso dela

/// A venda, na origem, de uma peça que o gerente daqui arquivou: o dinheiro entra (ela só lembra a peça). Quando a peça
/// volta, nada fica apontando para o que não existe, e o estoque é o mesmo dos dois lados.
#[test]
fn a_venda_de_uma_peca_arquivada_entra_com_o_pagamento_certo() {
    let pasta = Pasta::nova("arquivada-venda");
    let (mut s, _) = balcao(&pasta.banco());
    let mut b = em_memoria();
    levar(s.banco_para_teste(), &mut b);
    let origem = s.banco_para_teste().dispositivo.clone();
    let u: String = um(s.banco_para_teste(), "SELECT id FROM usuario LIMIT 1");
    let (p, lista) = peca_nova(s.banco_para_teste(), &u, "Vela");
    arquivar_a_que_parou(&mut b, &origem, &lista);
    let desde = seq_maxima(&s.banco_para_teste().conn).unwrap();
    let r = vender(&mut s, &p);
    assert_eq!(r["ok"], true, "{r}");
    let venda = registro(s.banco_para_teste(), desde);
    assert!(venda.iter().any(|x| x.tabela == "venda_item" && dado(x, "produto_id") == p));
    lote_com_cursor(&mut b, &origem, &venda);
    let dinheiro = |b: &Banco| -> String {
        um(
            b,
            "SELECT json_array((SELECT COUNT(*) FROM venda), (SELECT SUM(total) FROM venda),
                               (SELECT COUNT(*) FROM venda_item), (SELECT COUNT(*) FROM venda_pagamento),
                               (SELECT SUM(valor) FROM venda_pagamento))",
        )
    };
    let a = s.banco_para_teste();
    assert_eq!(quantos(a, "venda"), 1);
    assert_eq!((dinheiro(&b), estados(&b)), (dinheiro(a), (0, 0)));
    let volta = mudar_o_nome(a, &u, &p);
    lote_com_cursor(&mut b, &origem, &volta);
    assert_eq!((precos_de(&b, &p), resto_da_peca(&b, &p)), (precos_de(a, &p), resto_da_peca(a, &p)));
    assert_eq!((estados(&b), quebradas(&b)), ((0, 0), 0));
}

/// A peça arquivada muda de custo, de preços e de aplicação na mesma mudança: ela traz o próprio cadastro, e entra.
#[test]
fn a_peca_arquivada_que_volta_com_custo_e_precos_entra() {
    for grande in [false, true] {
        let _grandes = grande.then(todas_sao_grandes);
        let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
        let (origem, p) = (l.a.dispositivo.clone(), l.pecas[0].clone());
        let volta = mexer_na_ficha(&mut l.a, &l.u, &p, |f| {
            f.custo = "20,00".into();
            f.aplicacoes[0].modelo = "Palio".into();
        });
        for tabela in ["produto", "produto_preco", "produto_aplicacao"] {
            assert!(
                volta.iter().any(|x| x.tabela == tabela && x.operacao == "gravar" && x.marca.do_grupo()),
                "{tabela}"
            );
        }
        lote_com_cursor(&mut l.b, &origem, &volta);
        assert_eq!((retrato(&l.b), resto_da_peca(&l.b, &p)), (retrato(&l.a), resto_da_peca(&l.a, &p)));
        assert_eq!((estados(&l.b), quebradas(&l.b), arquivadas(&l.b).len()), ((0, 0), 0, 0));
    }
}

/// Um tamanho novo mexe em duas peças na mesma mudança. Arquivada a mudança, a peça nova que volta traz só o que é dela, e a
/// outra fica como estava. E, se a arquivada é a outra, a mudança a traz de volta, e entra inteira.
#[test]
fn a_mudanca_de_um_tamanho_novo_traz_so_o_que_e_da_peca_que_voltou() {
    let variar = |a: &mut Banco, u: &str, id: &str| -> (String, Vec<Alteracao>) {
        let (d, mut nova) = (a.dispositivo.clone(), String::new());
        let lista = mudanca(a, |c| nova = produtos::criar_variacao(c, &d, u, id, "P", "M").unwrap());
        for operacao in ["gravar", "apagar"] {
            assert!(lista.iter().any(|x| x.tabela == "produto_aplicacao" && x.operacao == operacao), "{operacao}");
        }
        (nova, lista)
    };
    let (mut a, u, _) = loja(1);
    let (p, _) = peca_nova(&mut a, &u, "Camisa");
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (nova, mut lista) = variar(&mut a, &u, &p);
    let ruim = lista.iter().rposition(|x| x.tabela == "auditoria").unwrap();
    lista[ruim].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &lista);
    arquivar_o_estragado(&mut b);
    let a_outra = |b: &Banco| (precos_de(b, &p), resto_da_peca(b, &p));
    let antes = a_outra(&b);
    lote_com_cursor(&mut b, &origem, &mudar_o_nome(&mut a, &u, &nova));
    assert_eq!((precos_de(&b, &nova), resto_da_peca(&b, &nova)), (precos_de(&a, &nova), resto_da_peca(&a, &nova)));
    assert_eq!((a_outra(&b), estados(&b), quebradas(&b)), (antes, (0, 0), 0));

    let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
    let p = l.pecas[0].clone();
    let (nova, lista) = variar(&mut l.a, &l.u, &p);
    lote_com_cursor(&mut l.b, &l.a.dispositivo.clone(), &lista);
    assert_eq!((retrato(&l.b), estados(&l.b), quebradas(&l.b)), (retrato(&l.a), (0, 0), 0));
    for x in [&p, &nova] {
        assert_eq!(resto_da_peca(&l.b, x), resto_da_peca(&l.a, x));
    }
}

/// Uma parte que o próprio banco recusa não segura a peça que volta, nem fica no registro como se tivesse entrado: continua
/// arquivada, a linha dela diz que falta um preço, e o preço que muda depois entra.
#[test]
fn a_parte_que_o_banco_recusa_nao_segura_a_peca_que_volta() {
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (p, mut lista) = peca_nova(&mut a, &u, "Vela");
    let ruim = lista.iter().position(|x| x.tabela == "produto_preco" && x.chave == format!("[\"{p}\",2]")).unwrap();
    let mut dados: Value = serde_json::from_str(lista[ruim].dados.as_deref().unwrap()).unwrap();
    dados["protegido"] = json!(7);
    lista[ruim].dados = Some(dados.to_string());
    lote_com_cursor(&mut b, &origem, &lista);
    let [espera] = pendentes(&b).try_into().unwrap();
    assert_eq!((espera.motivo.as_str(), estados(&b).0), ("erro_aplicacao", 0));
    arquivar(&mut b, &espera.alteracao_id);
    let antes = quantos(&b, "alteracao");
    let volta = mudar_o_nome(&mut a, &u, &p);
    let novas = aplicar_de(&mut b.conn, &volta, &origem, None).unwrap().novas;
    assert_eq!(novas as i64, quantos(&b, "alteracao") - antes, "conta o que veio com a peça, e só o que entrou");
    assert_eq!(novas, volta.len() + lista.len() - 1);
    assert_eq!((resto_da_peca(&b, &p), estados(&b), quebradas(&b)), (resto_da_peca(&a, &p), (0, 0), 0));
    assert_eq!(linhas_de_preco(&b, &p), linhas_de_preco(&a, &p) - 1);
    assert!(!super::aplicacao::ja_vista(&b.conn, &lista[ruim].id).unwrap());
    let [(id, diz)] = arquivadas(&b).try_into().unwrap();
    assert!(id == lista[ruim].id && diz.ends_with(TEXTO_VOLTOU_SEM_UM_PRECO), "{diz}");
    lote_com_cursor(&mut b, &origem, &digitar(&mut a, &p, 2_500));
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
}

/// Três caixas. Num deles a peça está arquivada, e os outros dois mudam o preço dela ao mesmo tempo, sem rede: um reaplica a
/// tabela, o outro digita. Quando ela volta, os três ficam com o mesmo preço, o digitado, e ninguém fica com pendência.
#[test]
fn tres_caixas_ficam_com_o_mesmo_preco_da_peca_que_volta() {
    let mut l = loja_com_arquivadas(em_memoria(), 2, 1);
    let p = l.pecas[0].clone();
    let mut c = outro_caixa(&l.a);
    aplicar_a_tabela(&mut l.a, &l.u, 12_345);
    digitar(&mut c, &p, 7_777);
    let mut caixas = [l.a, l.b, c];
    todos_trocam(&mut caixas);
    assert_eq!((linhas_de_preco(&caixas[1], &p), quebradas(&caixas[1])), (0, 0));
    let disputa = |b: &Banco| {
        let lista = conflitos(&b.conn).unwrap();
        let mut precos = lista.iter().filter(|k| k.tabela == "produto_preco" && k.resolvido.is_empty());
        let k = precos.next().expect("faltou a diferença entre os preços");
        assert!(precos.next().is_none());
        let campo = k.campos.iter().find(|x| x["campo"] == "preco").unwrap();
        assert_eq!(campo["ficou"], "R$ 77,77");
        assert_eq!(campo["perdeu"], "R$ 22,35");
        let chegou = linhas_de_preco(b, &p) > 0;
        assert_eq!(k.pode_usar, chegou);
        assert_eq!(k.texto.contains("A peça ainda não chegou"), !chegou, "{}", k.texto);
        k.id
    };
    let antes = disputa(&caixas[1]);
    let erro = resolver_conflito(&caixas[1].conn, antes, true, &l.u).unwrap_err();
    assert_eq!(
        erro.para_a_tela(),
        "A peça ainda não chegou a este caixa. Espere a ficha chegar para usar o preço do outro caixa."
    );
    assert_eq!(disputa(&caixas[1]), antes);
    mudar_o_nome(&mut caixas[0], &l.u, &p);
    todos_trocam(&mut caixas);
    assert_eq!(disputa(&caixas[1]), antes);
    for b in &caixas {
        assert_eq!((retrato(b), estados(b), quebradas(b)), (retrato(&caixas[0]), (0, 0), 0));
        assert!(precos_de(b, &p).contains("[2,7777,"), "{}", precos_de(b, &p));
        assert_eq!(resto_da_peca(b, &p), resto_da_peca(&caixas[0], &p));
    }
    resolver_conflito(&caixas[1].conn, antes, true, &l.u).unwrap();
    assert!(precos_de(&caixas[1], &p).contains("[2,2235,"));
}

/// O que foi arquivado antes de atualizar o Rustinho, com outra estrutura do banco, não é aplicado da cópia velha: a peça
/// volta sem isso, e a linha dela diz que falta um preço.
#[test]
fn a_copia_de_antes_de_atualizar_nao_entra_com_a_peca() {
    let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
    let p = l.pecas[0].clone();
    l.b.conn.execute("UPDATE sync_pendencia SET esquema = esquema - 1", []).unwrap();
    let volta = mudar_o_nome(&mut l.a, &l.u, &p);
    lote_com_cursor(&mut l.b, &l.a.dispositivo.clone(), &volta);
    assert_eq!((quantos(&l.b, "produto"), linhas_de_preco(&l.b, &p), estados(&l.b)), (2, 0, (0, 0)));
    assert!(linhas_de_preco(&l.a, &p) > 1);
    assert_eq!(crate::estoque::saldo(&l.a.conn, &p).unwrap(), 50_000);
    assert_eq!(crate::estoque::saldo(&l.b.conn, &p).unwrap(), 0);
    let [(_, diz)] = arquivadas(&l.b).try_into().unwrap();
    assert_eq!(
        diz,
        "Esta peça já voltou, mas faltam preços e um movimento de estoque. Confira os preços e o estoque em Peças."
    );
}

#[test]
fn p1_a_falta_do_estoque_e_dos_precos_e_conferida_separadamente() {
    for (precos, estoque, aviso) in [
        (true, false, "Esta peça já voltou, mas faltam preços. Confira os preços na ficha dela, em Peças."),
        (false, true, "Esta peça já voltou, mas falta um movimento de estoque. Confira o estoque em Peças."),
    ] {
        let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
        let p = &l.pecas[0];
        l.b.conn
            .execute(
                "UPDATE sync_pendencia SET esquema = esquema - 1
                  WHERE (tabela = 'produto_preco' AND ?1) OR (tabela = 'estoque_movimento' AND ?2)",
                params![precos, estoque],
            )
            .unwrap();
        let volta = mudar_o_nome(&mut l.a, &l.u, p);
        lote_com_cursor(&mut l.b, &l.a.dispositivo, &volta);
        assert_eq!(linhas_de_preco(&l.b, p) == 0, precos);
        assert_eq!(crate::estoque::saldo(&l.b.conn, p).unwrap(), if estoque { 0 } else { 50_000 });
        if estoque {
            l.b.conn
                .execute(
                    "INSERT INTO estoque_movimento (id, produto_id, quantidade, tipo, dispositivo, criado_em)
                     VALUES ('outro', ?1, 50000, 'entrada', 'b', '2026-12-01T00:00:00Z')",
                    [p],
                )
                .unwrap();
        }
        for detalhe in [espera::TEXTO_ARQUIVADA_NO_MEIO, TEXTO_NAO_VOLTA_ARQUIVADA] {
            l.b.conn
                .execute("UPDATE sync_pendencia SET detalhe = ?1 WHERE estado = 'arquivada_manual'", [detalhe])
                .unwrap();
            let [(_, diz)] = arquivadas(&l.b).try_into().unwrap();
            assert_eq!(diz, aviso);
        }
    }
}

/// A peça que está aqui não volta: a mudança dela que o gerente arquivou continua de fora quando ela muda de novo.
#[test]
fn a_mudanca_arquivada_de_uma_peca_que_esta_aqui_continua_de_fora() {
    let (mut a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let mut lista = mexer_na_ficha(&mut a, &u, &ids[0], |f| {
        f.custo = "20,00".into();
        f.aplicacoes =
            vec![produtos::AplicacaoFicha { montadora: "Fiat".into(), modelo: "Uno".into(), ..Default::default() }];
    });
    let ruim = lista.iter().position(|x| x.tabela == "produto").unwrap();
    lista[ruim].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &lista);
    arquivar_o_estragado(&mut b);
    let antes = (precos_de(&b, &ids[0]), arquivadas(&b));
    assert_eq!(antes.1.len(), 1);
    let nome = mudanca(&mut a, |c| {
        c.execute("UPDATE produto SET nome = 'Peça 1 A' WHERE id = ?1", [&ids[0]]).unwrap();
    });
    lote_com_cursor(&mut b, &origem, &nome);
    let nome_aqui: String = um(&b, "SELECT nome FROM produto");
    assert_eq!(nome_aqui, "Peça 1 A");
    assert_eq!(((precos_de(&b, &ids[0]), arquivadas(&b)), estados(&b)), (antes, (0, 0)));
    assert_eq!(quantos(&b, "produto_aplicacao"), 0);
}

/// O que existe aqui não falta, mesmo que uma versão dele tenha sido arquivada: a tabela de preço, que nasce em cada banco.
#[test]
fn o_cadastro_que_existe_aqui_nao_segura_ninguem() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let mut nome = mudanca(&mut a, |c| {
        c.execute("UPDATE tabela_preco SET nome = 'OFICINA' WHERE numero = 3", []).unwrap();
    });
    nome[0].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &nome);
    arquivar_o_estragado(&mut b);
    let no_registro = "SELECT COUNT(*) FROM alteracao WHERE tabela = 'tabela_preco' AND chave = '[3]'";
    assert_eq!((arquivadas(&b).len(), um::<i64>(&b, no_registro)), (1, 0));
    lote_com_cursor(&mut b, &origem, &digitar(&mut a, &ids[0], 2_500));
    assert_eq!((revenda(&b), estados(&b)), (vec![(2500, true)], (0, 0)));
}

/// Uma linha só, que o banco apaga junto com a peça.
fn aplicacao_solta(b: &mut Banco, id: &str, peca: &str) -> Vec<Alteracao> {
    let lista = mudanca(b, |c| {
        c.execute("INSERT INTO produto_aplicacao (id, produto_id, montadora) VALUES (?1, ?2, 'Fiat')", [id, peca])
            .unwrap();
    });
    assert_eq!((lista.len(), lista[0].marca.total), (1, 0));
    lista
}

/// A peça que voltou e depois foi apagada na origem não está mais arquivada: o que um caixa sem rede ainda tinha dela não
/// vira uma pendência que promete que ela vem.
#[test]
fn a_peca_que_voltou_e_foi_apagada_nao_prende_o_que_chega_atrasado() {
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (p, mut lista) = peca_nova(&mut a, &u, "Vela");
    let mut sem_rede = outro_caixa(&a);
    // O próprio cadastro chegou estragado: essa cópia fica arquivada para sempre.
    let cadastro = lista.iter().position(|x| x.tabela == "produto").unwrap();
    lista[cadastro].dados = Some("[]".into());
    lote_com_cursor(&mut b, &origem, &lista);
    arquivar_o_estragado(&mut b);
    lote_com_cursor(&mut b, &origem, &mudar_o_nome(&mut a, &u, &p));
    assert_eq!((retrato(&b), resto_da_peca(&b, &p)), (retrato(&a), resto_da_peca(&a, &p)));
    assert_eq!(arquivadas(&b).len(), 1);
    let apagada = mudanca(&mut a, |c| {
        c.execute("DELETE FROM estoque_movimento WHERE produto_id = ?1", [&p]).unwrap();
        c.execute("DELETE FROM produto WHERE id = ?1", [&p]).unwrap();
    });
    lote_com_cursor(&mut b, &origem, &apagada);
    assert_eq!((quantos(&b, "produto"), estados(&b)), (1, (0, 0)));
    let [(_, diz)] = arquivadas(&b).try_into().unwrap();
    assert!(!diz.contains(TEXTO_PRECOS_COM_A_ARQUIVADA), "{diz}");
    let atrasada = aplicacao_solta(&mut sem_rede, "atrasada", &p);
    lote_com_cursor(&mut b, &sem_rede.dispositivo, &atrasada);
    assert_eq!(estados(&b), (0, 0));
}

/// O cadastro da peça chega no resto de uma mudança que o gerente já tinha arquivado, no mesmo lote de uma linha dela: a
/// linha espera, em vez de entrar apontando para uma peça que não existe.
#[test]
fn a_arquivada_neste_mesmo_lote_tambem_conta() {
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let origem = a.dispositivo.clone();
    let (nunca_veio, _) = peca_nova(&mut a, &u, "Correia");
    let (p, mut comeco) = peca_nova(&mut a, &u, "Vela");
    let cadastro = comeco.remove(comeco.iter().position(|x| x.tabela == "produto").unwrap());
    lote_com_cursor(&mut b, &origem, &comeco);
    envelhecer(&b, 48);
    arquivar(&mut b, &comeco[0].id);
    // A primeira linha é de uma peça que ainda não chegou (entra, como sempre): é ela que faz ler as arquivadas.
    let mut lote = aplicacao_solta(&mut a, "da-correia", &nunca_veio);
    lote.push(cadastro);
    lote.extend(aplicacao_solta(&mut a, "da-vela", &p));
    lote_com_cursor(&mut b, &origem, &lote);
    let [so_uma] = pendentes(&b).try_into().unwrap();
    assert_eq!((so_uma.alteracao_id.as_str(), so_uma.motivo.as_str()), (lote[2].id.as_str(), "depende_de_arquivada"));
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM produto_aplicacao WHERE id = 'da-correia'"), 1);
}

/// Receber custa o mesmo com nenhuma ou com milhares de partes arquivadas: o que chega, em geral, aponta para o que existe
/// aqui, e isso se acha pela chave. (Contado em instruções do banco, e não pelo relógio.)
#[test]
fn receber_nao_custa_mais_porque_ha_muitas_arquivadas() {
    let (mut a, _, ids) = loja(1);
    let origem = a.dispositivo.clone();
    let mut custo = |arquivadas: i64| {
        let mut b = outro_caixa(&a);
        let mut x = registro(&a, 0).into_iter().find(|x| x.tabela == "produto_preco").unwrap();
        let tx = b.conn.transaction().unwrap();
        for i in 0..arquivadas {
            (x.id, x.chave) = (format!("x{i}"), format!("[\"p{i}\",1]"));
            super::aplicacao::guardar_pendencia(&tx, &origem, &x, "invalida", "teste").unwrap();
        }
        tx.execute("UPDATE sync_pendencia SET estado = 'arquivada_manual'", []).unwrap();
        tx.commit().unwrap();
        let menor = (0..4)
            .map(|i| {
                let lista = digitar(&mut a, &ids[0], 2_000 + arquivadas + i);
                instrucoes(&mut b, |b| {
                    lote_com_cursor(b, &origem, &lista);
                })
            })
            .min()
            .unwrap();
        assert_eq!((revenda(&b), estados(&b)), (revenda(&a), (0, 0)));
        menor
    };
    let (poucas, muitas) = (custo(1), custo(20_000));
    assert!(poucas > 0 && muitas * 10 < poucas * 13, "com 1 arquivada: {poucas}; com 20 mil: {muitas}");
}

// P1 n5. Ler o aviso que a tela recebe, antes de confirmar o arquivamento.
fn aviso_ao_arquivar(p: &Pendencia) -> String {
    serde_json::to_value(p).unwrap()["avisoAoArquivar"].as_str().unwrap_or_default().into()
}

#[test]
fn p1_v4_correcao_pela_troca_libera_a_ficha_com_os_precos_e_o_estoque() {
    for modo in ["avulsa", "grupo", "grande"] {
        let _grandes = (modo == "grande").then(todas_sao_grandes);
        let (mut a, u, _) = loja(0);
        let mut b = outro_caixa(&a);
        let (p, ficha) = peca_nova(&mut a, &u, "Vela");
        // O gatilho cria a versão antiga. A ficha ainda não chegou.
        super::aplicacao::sem_chaves_estrangeiras(&mut b.conn, |c| {
            let tx = c.transaction()?;
            tx.execute("INSERT INTO produto_preco (produto_id, tabela, preco, protegido) VALUES (?1, 2, -1, 1)", [&p])?;
            sem_registrar(&tx, |c| Ok(c.execute("DELETE FROM produto_preco WHERE produto_id = ?1", [&p])?))?;
            tx.commit()?;
            Ok(())
        })
        .unwrap();
        if modo == "avulsa" {
            let mut lote = mudanca(&mut a, |c| {
                c.execute("UPDATE produto SET nome = 'Vela nova' WHERE id = ?1", [&p]).unwrap();
            });
            assert_eq!(lote[0].marca.total, 0);
            lote.extend(digitar(&mut a, &p, 3100));
            let r = lote_com_cursor(&mut b, &a.dispositivo, &lote);
            assert!(!r.suspenso && r.avancou);
            assert_eq!(reaplicar(&mut b), 1);
            assert_eq!((revenda(&b), estados(&b), quebradas(&b)), (vec![(3100, true)], (0, 0), 0));
            continue;
        }
        lote_com_cursor(&mut b, &a.dispositivo, &ficha);
        assert!(pendentes(&b)[0].detalhe.contains("preço guardado"));
        assert_eq!((reaplicar(&mut b), quantos(&b, "produto")), (0, 0));
        let correcao = digitar(&mut a, &p, 3100);
        let r = lote_com_cursor(&mut b, &a.dispositivo, &correcao);
        assert_eq!((r.novas, r.pendentes, linhas_de_preco(&b, &p)), (correcao.len(), 0, 0));
        assert_eq!(reaplicar(&mut b), 1);
        assert_eq!((retrato(&b), resto_da_peca(&b, &p)), (retrato(&a), resto_da_peca(&a, &p)));
        assert_eq!((estados(&b), quebradas(&b), conflitos_abertos(&b.conn).unwrap()), ((0, 0), 0, 0));
    }
}

#[test]
fn p1_correcao_no_mesmo_grupo_da_ficha_substitui_preco_invalido() {
    for grande in [false, true] {
        let _grandes = grande.then(todas_sao_grandes);
        let (mut a, _, _) = loja(0);
        let mut b = outro_caixa(&a);
        muitas_pecas(&a, 1);
        // O gatilho reproduz o registro antigo. Aqui a peça e a linha do preço ainda não existem.
        super::aplicacao::sem_chaves_estrangeiras(&mut b.conn, |c| {
            let tx = c.transaction()?;
            tx.execute("INSERT INTO produto_preco (produto_id, tabela, preco) VALUES ('p1', 2, -1)", [])?;
            sem_registrar(&tx, |c| Ok(c.execute("DELETE FROM produto_preco WHERE produto_id = 'p1'", [])?))?;
            tx.commit()?;
            Ok(())
        })
        .unwrap();
        let sql = "SELECT json_extract(dados, '$.preco') FROM alteracao WHERE tabela = 'produto_preco'";
        assert_eq!(um::<i64>(&b, sql), -1);
        let volta = mudanca(&mut a, |c| {
            c.execute("UPDATE produto SET nome = 'Vela' WHERE id = 'p1'", []).unwrap();
            c.execute("INSERT INTO produto_preco (produto_id, tabela, preco, protegido) VALUES ('p1', 2, 3100, 1)", [])
                .unwrap();
        });
        assert_eq!((volta[0].tabela.as_str(), volta[0].marca.total), ("produto", 2));
        let r = lote_com_cursor(&mut b, &a.dispositivo, &volta);
        assert_eq!((r.novas, r.pendentes, r.grandes), (2, 0, usize::from(grande)));
        assert_eq!(revenda(&b), [(3100, true)]);
        assert_eq!((estados(&b), quebradas(&b), conflitos_abertos(&b.conn).unwrap()), ((0, 0), 0, 0));
        assert_eq!(lote_com_cursor(&mut b, &a.dispositivo, &volta).novas, 0);
        let terceiro = outro_caixa(&b);
        assert_eq!((revenda(&terceiro), estados(&terceiro)), (revenda(&b), (0, 0)));
        let antigo = registro(&b, 0).into_iter().find(|x| x.tabela == "produto_preco").unwrap();
        assert!(antigo.compactada && antigo.dados.is_none());
    }
}

fn preco_avulso(a: &mut Banco, p: &str, valor: i64) -> Alteracao {
    let [preco] = mudanca(a, |c| {
        let sql = "UPDATE produto_preco SET preco = ?2 WHERE produto_id = ?1 AND tabela = 2";
        c.execute(sql, params![p, valor]).unwrap();
    })
    .try_into()
    .unwrap();
    assert_eq!(preco.marca.total, 0);
    preco
}

#[test]
fn p1_v4_correcao_incremental_ou_reenvio_conserva_a_linhagem_e_a_copia_recusada() {
    let (mut a, _, ids) = loja(1);
    let base = outro_caixa(&a);
    let anterior = preco_avulso(&mut a, &ids[0], 2200);
    let ruim = preco_avulso(&mut a, &ids[0], -1);
    let nova = preco_avulso(&mut a, &ids[0], 3100);
    assert_eq!(nova.base.as_ref(), Some(&ruim.id));
    let compactada = registro(&a, anterior.seq).remove(0);
    assert!(compactada.compactada && compactada.id == ruim.id);
    for reenviar in [false, true] {
        let mut b = outro_caixa(&base);
        let receber = |b: &mut Banco, x: &Alteracao| lote_com_cursor(b, &a.dispositivo, std::slice::from_ref(x));
        receber(&mut b, &ruim);
        receber(&mut b, &anterior);
        reaplicar(&mut b);
        assert_eq!(pendentes(&b)[0].alteracao_id, ruim.id);
        assert!(!no_registro(&b, &ruim));
        if reenviar {
            receber(&mut b, &compactada);
            assert!(no_registro(&b, &ruim));
        }
        receber(&mut b, &nova);
        assert_eq!((retrato(&b), estados(&b), conflitos_abertos(&b.conn).unwrap()), (retrato(&a), (0, 0), 0));
        let copia: String = um(&b, "SELECT dados FROM sync_pendencia WHERE estado = 'resolvida'");
        assert_eq!(Some(&copia), ruim.dados.as_ref());
        let antiga = registro(&b, 0).into_iter().find(|x| x.id == ruim.id).unwrap();
        assert!(antiga.compactada && antiga.dados.is_none());
        assert_eq!((&antiga.base, antiga.ordem, antiga.marca), (&ruim.base, ruim.ordem, ruim.marca));
        assert_eq!(levar(&a, &mut b), 0);
        let c = outro_caixa(&b);
        assert_eq!((retrato(&c), estados(&c), quebradas(&c)), (retrato(&a), (0, 0), 0));
    }
}

#[test]
fn p1_v4_conflito_antigo_nao_oferece_nem_aplica_preco_invalido() {
    let (a, u, ids) = loja(1);
    let chave = json!([ids[0], REVENDA]).to_string();
    let dados = json!({"produto_id": ids[0], "tabela": REVENDA, "preco": -1, "lucro": null});
    a.conn
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo, dados_perdeu)
             VALUES ('produto_preco', ?1, 'atual', 'anterior', 'outro', '2026', 'registro', ?2)",
            params![chave, dados.to_string()],
        )
        .unwrap();
    let [k] = conflitos(&a.conn).unwrap().try_into().unwrap();
    let antes = (retrato(&a), seq_maxima(&a.conn).unwrap());
    let erro = resolver_conflito(&a.conn, k.id, true, &u).unwrap_err();
    assert_eq!(erro.para_a_tela(), "O preço guardado não é válido. Confira o preço na ficha da peça.");
    assert!(!k.pode_usar && k.texto.contains("O preço guardado não é válido."));
    assert_eq!((retrato(&a), seq_maxima(&a.conn).unwrap()), antes);
    assert_eq!(conflitos_abertos(&a.conn).unwrap(), 1);
    resolver_conflito(&a.conn, k.id, false, &u).unwrap();
    assert_eq!(conflitos_abertos(&a.conn).unwrap(), 0);
}

#[test]
fn p1_preco_negativo_nao_viaja_com_ficha_esperando_ou_presente() {
    let (mut a, u, _) = loja(0);
    let base = outro_caixa(&a);
    let (p, ficha) = peca_nova(&mut a, &u, "Vela");
    let cadastro = ficha.iter().find(|x| x.tabela == "produto").unwrap();
    let preco = mudanca(&mut a, |c| {
        c.execute("UPDATE produto_preco SET preco = -1 WHERE tabela = 2", []).unwrap();
    });
    for esperando in [true, false] {
        let mut b = outro_caixa(&base);
        let chegaram = if esperando { std::slice::from_ref(cadastro) } else { &ficha[..] };
        lote_com_cursor(&mut b, &a.dispositivo, chegaram);
        let antes = linhas_de_preco(&b, &p);
        let r = lote_com_cursor(&mut b, &a.dispositivo, &preco);
        assert_eq!((r.novas, r.pendentes, r.avancou), (0, 1, true));
        assert_eq!(estados(&b), (i64::from(esperando), 1));
        assert_eq!(linhas_de_preco(&b, &p), antes);
        assert_eq!(reaplicar(&mut b), 0);
        assert!(!no_registro(&b, &preco[0]));
        assert_eq!(pendentes(&b)[0].alteracao_id, preco[0].id);
        if !esperando {
            assert_eq!(revenda(&b), [(1800, false)]);
        }
    }
}
#[test]
fn p1_v4_preco_avulso_nao_suspende_o_lote_nem_a_reaplicacao() {
    let (mut a, _, ids) = loja(3);
    let base = outro_caixa(&a);
    let ruim = preco_avulso(&mut a, &ids[0], -1);
    let boa = preco_avulso(&mut a, &ids[1], 2300);
    let outra = preco_avulso(&mut a, &ids[2], 2400);
    let mut invalida = ruim.clone();
    let mut d: Value = serde_json::from_str(ruim.dados.as_deref().unwrap()).unwrap();
    d["preco"] = json!(2000);
    d["protegido"] = json!(7);
    invalida.dados = Some(d.to_string());
    for x in [ruim, invalida] {
        let mut b = outro_caixa(&base);
        let r = lote_com_cursor(&mut b, &a.dispositivo, &[x.clone(), boa.clone()]);
        assert_eq!((r.suspenso, r.avancou, r.novas, r.pendentes), (false, true, 1, 1));
        super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &outra, "dependencia_suspensa", "teste").unwrap();
        assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 1);
        assert_eq!(revenda(&b), [(1800, false), (2300, false), (2400, false)]);
        assert_eq!(pendentes(&b)[0].alteracao_id, x.id);
        assert!(!no_registro(&b, &x) && no_registro(&b, &outra));
    }
}

#[test]
fn p1_v4_preco_e_lucro_podem_vir_nulos_mas_nao_faltar() {
    let (mut a, u, _) = loja(0);
    let base = outro_caixa(&a);
    let (_, ficha) = peca_nova(&mut a, &u, "Vela");
    let nulos = mudanca(&mut a, |c| {
        c.execute("UPDATE produto_preco SET preco = NULL, lucro = NULL WHERE tabela = 2", []).unwrap();
    });
    for antes in [true, false] {
        for campo in ["preco", "lucro", ""] {
            let mut b = outro_caixa(&base);
            if antes {
                lote_com_cursor(&mut b, &a.dispositivo, &ficha);
            }
            let mut lista = nulos.clone();
            if !campo.is_empty() {
                let mut d: Value = serde_json::from_str(lista[0].dados.as_deref().unwrap()).unwrap();
                assert_eq!(d.as_object_mut().unwrap().remove(campo), Some(Value::Null));
                lista[0].dados = Some(d.to_string());
            }
            let r = lote_com_cursor(&mut b, &a.dispositivo, &lista);
            assert_eq!((r.novas, r.pendentes), (usize::from(campo.is_empty()), usize::from(!campo.is_empty())));
            if !antes {
                lote_com_cursor(&mut b, &a.dispositivo, &ficha);
            }
            assert_eq!(no_registro(&b, &lista[0]), campo.is_empty());
            assert_eq!(revenda(&b), [(if campo.is_empty() { 0 } else { 1800 }, false)]);
            let sql = "SELECT preco IS NULL AND lucro IS NULL FROM produto_preco WHERE tabela = 2";
            assert_eq!(um::<bool>(&b, sql), campo.is_empty());
            assert_eq!(quebradas(&b), 0);
        }
    }
}

#[test]
fn p1_arquivar_preco_novo_de_peca_existente_preserva_o_motivo() {
    let (mut a, _, _) = loja(0);
    muitas_pecas(&a, 1);
    let mut b = outro_caixa(&a);
    let mut lista = mudanca(&mut a, |c| {
        c.execute("UPDATE produto SET nome = 'Vela' WHERE id = 'p1'", []).unwrap();
        c.execute("INSERT INTO produto_preco (produto_id, tabela, preco) VALUES ('p1', 2, 3100)", []).unwrap();
    });
    lista.iter_mut().find(|x| x.tabela == "produto_preco").unwrap().dados = Some("[]".into());
    lote_com_cursor(&mut b, &a.dispositivo, &lista);
    let [p] = pendentes(&b).try_into().unwrap();
    assert_eq!(p.motivo, "invalida");
    let aviso = aviso_ao_arquivar(&p);
    assert!(aviso.contains("todas as tabelas") && !aviso.contains("voltar"), "{aviso}");
    arquivar(&mut b, &p.alteracao_id);
    assert_eq!(arquivadas(&b), [(p.alteracao_id, p.detalhe)]);
    assert_eq!((quantos(&b, "produto"), linhas_de_preco(&b, "p1")), (1, 0));
}

#[test]
fn p1_preco_invalido_sem_ficha_fica_pendente_e_nao_viaja() {
    let (mut a, u, _) = loja(0);
    let base = outro_caixa(&a);
    let (p, ficha) = peca_nova(&mut a, &u, "Vela");
    let solta = mudanca(&mut a, |c| {
        c.execute("UPDATE produto_preco SET preco = 2300 WHERE tabela = 2", []).unwrap();
    });
    let grupo = digitar(&mut a, &p, 2700);
    assert_eq!((solta.len(), grupo.len()), (1, 5));
    for (mut lista, campo, valor) in [
        (solta.clone(), "preco", json!(-1)),
        (solta.clone(), "lucro", json!("abc")),
        (solta, "protegido", json!(7)),
        (grupo, "geracao", json!(-1)),
    ] {
        let mut b = outro_caixa(&base);
        let i = lista.iter().position(|x| x.chave == json!([p, REVENDA]).to_string()).unwrap();
        let mut dados: Value = serde_json::from_str(lista[i].dados.as_deref().unwrap()).unwrap();
        dados[campo] = valor;
        lista[i].dados = Some(dados.to_string());
        let r = lote_com_cursor(&mut b, &a.dispositivo, &lista);
        assert_eq!((r.novas, r.pendentes, r.avancou), (0, 1, true));
        assert_eq!(estados(&b), (0, lista.len() as i64));
        assert!(lista.iter().all(|x| !no_registro(&b, x)));
        let [aviso] = pendentes(&b).try_into().unwrap();
        assert_eq!(aviso.alteracao_id, lista[i].id);
        assert!(aviso.detalhe.contains("preço") && aviso.pode_arquivar);
        arquivar(&mut b, &aviso.alteracao_id);
        lote_com_cursor(&mut b, &a.dispositivo, &ficha);
        assert_eq!(revenda(&b), [(1800, false)]);
        assert_eq!((estados(&b), quebradas(&b)), ((0, 0), 0));
    }
}

#[test]
fn p1_recusa_ao_trazer_preco_guardado_permite_tentar_a_ficha_de_novo() {
    let (mut a, u, _) = loja(0);
    let mut b = outro_caixa(&a);
    let (p, ficha) = peca_nova(&mut a, &u, "Vela");
    let precos = digitar(&mut a, &p, 2700);
    lote_com_cursor(&mut b, &a.dispositivo, &precos);
    assert!(precos.iter().all(|x| no_registro(&b, x)));
    b.conn
        .execute_batch(
            "CREATE TEMP TRIGGER recusar_preco BEFORE INSERT ON produto_preco WHEN NEW.preco = 2700
             BEGIN SELECT RAISE(ABORT, 'falha simulada'); END;",
        )
        .unwrap();
    lote_com_cursor(&mut b, &a.dispositivo, &ficha);
    let [aviso] = pendentes(&b).try_into().unwrap();
    assert_eq!((aviso.motivo.as_str(), quantos(&b, "produto")), ("erro_aplicacao", 0));
    assert!(aviso.detalhe.contains("preço guardado") && !aviso.detalhe.contains("falha simulada"));
    assert!(ficha.iter().all(|x| !no_registro(&b, x)));
    b.conn.execute_batch("DROP TRIGGER recusar_preco").unwrap();

    // Um preço que já estava no registro antes da conferência, inválido mesmo que o banco o aceite.
    let preco = precos.iter().find(|x| x.chave == json!([p, REVENDA]).to_string()).unwrap();
    let sql = "UPDATE alteracao SET dados = json_set(dados, '$.preco', -1) WHERE id = ?1";
    assert_eq!(b.conn.execute(sql, [&preco.id]).unwrap(), 1);
    assert_eq!((reaplicar(&mut b), pendentes(&b).len(), quantos(&b, "produto")), (0, 1, 0));
    b.conn.execute("UPDATE alteracao SET dados = ?1 WHERE id = ?2", params![preco.dados, preco.id]).unwrap();
    assert_eq!(reaplicar(&mut b), 1);
    assert_eq!((retrato(&b), estados(&b), quebradas(&b)), (retrato(&a), (0, 0), 0));
}

#[test]
fn p1_precos_sem_ficha_nao_releem_a_mudanca_a_cada_peca() {
    let custo = |n| {
        let (mut a, _, _) = loja(0);
        let mut b = outro_caixa(&a);
        muitas_pecas(&a, n);
        let lista = mudanca(&mut a, |c| {
            c.execute("INSERT INTO produto_preco (produto_id, tabela, preco) SELECT id, 2, 2300 FROM produto", [])
                .unwrap();
        });
        assert_eq!(lista[0].marca.total, n);
        let custo = instrucoes(&mut b, |b| {
            for lote in lista.chunks(LOTE as usize) {
                lote_com_cursor(b, &a.dispositivo, lote);
            }
        });
        assert_eq!((quantos(&b, "produto_preco"), estados(&b)), (0, (0, 0)));
        assert!(lista.iter().all(|x| no_registro(&b, x)));
        custo
    };
    let (menor, maior) = (custo(200), custo(800));
    assert!(menor > 0 && maior < 6 * menor, "200 preços {menor}, 800 preços {maior}");
}

#[test]
fn p1_arquivar_a_ficha_antes_dos_precos_avisa_sobre_o_que_ainda_pode_chegar() {
    let (mut a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let mut lista = mexer_na_ficha(&mut a, &u, &ids[0], |f| f.custo = "20,00".into());
    let i = lista.iter().position(|x| x.tabela == "produto").unwrap();
    let ficha = lista.remove(i);
    assert!(lista.iter().any(|x| x.tabela == "produto_preco"));
    lote_com_cursor(&mut b, &a.dispositivo, std::slice::from_ref(&ficha));
    envelhecer(&b, 48);
    let [parada] = da_lista(&b).try_into().unwrap();
    assert_eq!(parada.alteracao_id, ficha.id);
    let aviso = aviso_ao_arquivar(&parada);
    assert!(aviso.contains("Todas as partes") && aviso.contains("preços que ainda chegarem"), "{aviso}");
    arquivar(&mut b, &ficha.id);
    lote_com_cursor(&mut b, &a.dispositivo, &lista);
    assert_eq!(revenda(&b), [(1800, false)]);
    assert_eq!(um::<i64>(&b, "SELECT custo FROM produto"), 1000);
    assert!(lista.iter().all(|x| !no_registro(&b, x)));
    assert_eq!(estados(&b), (0, 0));
}

#[test]
fn p1_o_terceiro_caixa_guarda_o_preco_ate_receber_a_peca() {
    for grande in [false, true] {
        let _grandes = grande.then(todas_sao_grandes);
        let mut l = loja_com_arquivadas(em_memoria(), 1, 1);
        let p = &l.pecas[0];
        let mut c = outro_caixa(&l.b);
        assert_eq!(quantos(&c, "produto"), 1);
        let mudou = aplicar_a_tabela(&mut l.a, &l.u, 12_345);
        lote_com_cursor(&mut l.b, &l.a.dispositivo, &mudou);
        levar(&l.b, &mut c);
        assert_eq!(revenda(&c), [(2235, false)]);
        assert_eq!((linhas_de_preco(&c, p), quebradas(&c), estados(&c)), (0, 0, (0, 0)));
        assert!(mudou.iter().all(|a| no_registro(&c, a)));
        let [(_, aviso)] = arquivadas(&l.b).try_into().unwrap();
        assert!(aviso.contains("mesmo que só mude o preço"), "{aviso}");

        for valor in [2_600, 2_700] {
            let precos = digitar(&mut l.a, p, valor);
            lote_com_cursor(&mut l.b, &l.a.dispositivo, &precos);
            levar(&l.b, &mut c);
            assert!(precos.iter().all(|a| no_registro(&c, a)));
            assert_eq!((linhas_de_preco(&c, p), quebradas(&c)), (0, 0));
        }
        let volta = mudar_o_nome(&mut l.a, &l.u, p);
        lote_com_cursor(&mut l.b, &l.a.dispositivo, &volta);
        levar(&l.b, &mut c);
        assert_eq!((retrato(&c), resto_da_peca(&c, p)), (retrato(&l.a), resto_da_peca(&l.a, p)));
        assert!(precos_de(&c, p).contains("[2,2700,"));
        assert_eq!((quebradas(&c), estados(&c), levar(&l.b, &mut c)), (0, (0, 0), 0));
    }
}

#[test]
fn p1_arquivar_avisa_antes_e_o_historico_mostra_a_volta_pela_ficha() {
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let (p, lista) = peca_nova(&mut a, &u, "Vela");
    let (ultima, comeco) = lista.split_last().unwrap();
    lote_com_cursor(&mut b, &a.dispositivo, comeco);
    envelhecer(&b, 48);
    let [parada] = da_lista(&b).try_into().unwrap();
    let tela = serde_json::to_value(&parada).unwrap();
    let aviso = tela["avisoAoArquivar"].as_str().unwrap_or_default();
    assert!(aviso.contains("todas as tabelas") && aviso.contains("mesmo que só mude o preço"), "{aviso}");
    arquivar(&mut b, &parada.alteracao_id);
    lote_com_cursor(&mut b, &a.dispositivo, std::slice::from_ref(ultima));
    assert_eq!(quantos(&b, "produto"), 1);
    // Garante que salvar a ficha mude a data, sem depender da virada do segundo.
    let tx = a.conn.transaction().unwrap();
    sem_registrar(&tx, |c| {
        Ok(c.execute("UPDATE produto SET atualizado_em = '2020-01-01T00:00:00Z' WHERE id = ?1", [&p])?)
    })
    .unwrap();
    tx.commit().unwrap();
    let volta = mexer_na_ficha(&mut a, &u, &p, |f| {
        let linha = f.precos.iter_mut().find(|x| x.tabela == REVENDA).unwrap();
        linha.preco = "31,00".into();
        linha.digitado = Some("preco".into());
    });
    assert!(volta.iter().any(|x| x.tabela == "produto"));
    assert!(volta.iter().any(|x| x.tabela == "produto_preco"));
    lote_com_cursor(&mut b, &a.dispositivo, &volta);
    assert_eq!((retrato(&b), resto_da_peca(&b, &p)), (retrato(&a), resto_da_peca(&a, &p)));
    assert!(precos_de(&b, &p).contains("[2,3100,"));
    assert_eq!(crate::estoque::saldo(&b.conn, &p).unwrap(), 50_000);
    assert!(da_lista(&b).is_empty());
    let [h] = historico_da_troca(&b.conn, 10).unwrap().encerradas.try_into().unwrap();
    assert_eq!((h.estado.as_str(), h.arquivada_motivo.as_str()), ("resolvida", "conferido na loja"));
    assert!(h.texto_motivo.contains("voltou") && h.texto_motivo.contains("estoque"), "{h:?}");
}

#[test]
fn p1_arquivar_uma_recusa_avisa_sobre_toda_a_mudanca_de_precos() {
    for estragada in [true, false] {
        let (mut a, u, _) = loja(2);
        let mut b = outro_caixa(&a);
        let mut lista = aplicar_a_tabela(&mut a, &u, 10_000);
        let preco = lista.iter_mut().find(|a| a.tabela == "produto_preco").unwrap();
        let mut dados: Value = serde_json::from_str(preco.dados.as_deref().unwrap()).unwrap();
        dados["protegido"] = json!(7);
        preco.dados = Some(if estragada { "[]".into() } else { dados.to_string() });
        lote_com_cursor(&mut b, &a.dispositivo, &lista);
        let [p] = da_lista(&b).try_into().unwrap();
        assert_eq!(p.motivo, if estragada { "invalida" } else { "erro_aplicacao" });
        let tela = serde_json::to_value(&p).unwrap();
        let aviso = tela["avisoAoArquivar"].as_str().unwrap_or_default();
        assert!(aviso.contains("todas as peças") && aviso.contains("todas as tabelas"), "{aviso}");
        if estragada {
            assert_eq!(p.detalhe, "Não foi possível ler esta mudança. Confira a ficha ou os preços no outro caixa.");
        }
        assert!(p.pode_arquivar);
        arquivar(&mut b, &p.alteracao_id);
        assert_eq!(revenda(&b), [(1800, false), (1800, false)]);
        assert_eq!(arquivadas(&b)[0].1, p.detalhe);
    }
}

#[test]
fn p1_arquivar_so_um_preco_nao_anuncia_a_tabela_inteira() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let mut lista = mudanca(&mut a, |c| {
        c.execute("UPDATE produto_preco SET preco = 3100 WHERE produto_id = ?1 AND tabela = 2", [&ids[0]]).unwrap();
    });
    assert_eq!((lista.len(), lista[0].marca.total), (1, 0));
    lista[0].dados = Some("[]".into());
    lote_com_cursor(&mut b, &a.dispositivo, &lista);
    let [p] = da_lista(&b).try_into().unwrap();
    assert_eq!(serde_json::to_value(p).unwrap()["avisoAoArquivar"], "O novo preço não entra nesta tabela.");
    assert_eq!(revenda(&b), [(1800, false)]);
}
