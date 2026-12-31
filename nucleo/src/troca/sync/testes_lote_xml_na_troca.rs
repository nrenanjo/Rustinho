//! O lote das pendências do XML e a nota aberta em Compras, na troca entre os caixas. Resolver uma pendência, aplicar um
//! lote, desfazê-lo e importar uma nota mexem em várias linhas de uma vez. No outro caixa, cada peça aparece com os preços
//! e a ligação dela, ou não aparece; a nota aparece com todos os itens, ou não aparece; e uma peça que não pôde entrar não
//! segura as outras. Aqui a mudança é cortada em cada ponto possível.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use super::testes_precos_acabamento::*;
use super::testes_precos_na_troca::*;
use super::testes_precos_sobras::*;
use super::*;
use crate::banco::Banco;
use crate::compras::lote::{self, PedidoLote};
use crate::compras::triagem::{self, Filtro};
use crate::importar::ResolverPendencia;
use crate::nfe_xml::GtinXml;
use crate::{pessoas, texto};

const DOC: &str = "11222333000181";
const LIGADA: &str = "7891000001110";

/// Uma loja com o fornecedor das notas e outro caixa conhecido (o desfazer desativa a peça, em vez de apagar).
struct Loja {
    a: Banco,
    u: String,
    fornecedor: String,
    /// Duas peças que a loja já tinha.
    pecas: Vec<String>,
}

fn com_fornecedor(a: &Banco, u: &str) -> String {
    let mut f = pessoas::ficha_nova(&a.conn, "fornecedor").unwrap();
    (f.nome, f.documento) = ("Distribuidora Exemplo".into(), "11.222.333/0001-81".into());
    let id = pessoas::salvar(&a.conn, &a.dispositivo, u, &f).unwrap();
    a.conn.execute("INSERT INTO sync_par (dispositivo, nome) VALUES ('caixa-2', 'Caixa 2')", []).unwrap();
    id
}

fn loja_do_xml() -> Loja {
    let (a, u, pecas) = loja(2);
    let fornecedor = com_fornecedor(&a, &u);
    Loja { a, u, fornecedor, pecas }
}

/// Uma pendência de identificação, como a importação a deixa (custo de R$ 25,00). Ela é só deste caixa.
fn pendencia(b: &Banco, fornecedor: &str, id: &str, gtin: &str) {
    let gtins = match gtin {
        "" => vec![],
        g => vec![GtinXml { codigo: g.into(), tipo: "comercial".into(), origem: "cEAN".into() }],
    };
    let (codigo, descricao) = (format!("XM-{id}"), format!("Item da nota {id}"));
    b.conn
        .execute(
            "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, fornecedor_id, codigo_fornecedor,
                    codigo_compacto, gtin_comercial, gtins_json, descricao, descricao_compacta, motivo, situacao,
                    chave_nfe, valor_unitario, unidade, ncm, criado_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'sem_vinculo', 'pendente',
                     '35260000000000000000550010000000011000000011', 2500, 'UN', '87083090', '2026-12-01T10:00:00Z')",
            params![
                id,
                DOC,
                fornecedor,
                codigo,
                texto::compactar(&codigo),
                gtin,
                serde_json::to_string(&gtins).unwrap(),
                descricao,
                texto::compactar(&descricao)
            ],
        )
        .unwrap();
}

/// Uma nota em rascunho com `itens` itens da peça (e um sem peça), como fica depois de o assistente ligar os itens.
fn rascunho(b: &mut Banco, fornecedor: &str, nota: &str, peca: &str, itens: usize) {
    let d = b.dispositivo.clone();
    mudanca(b, |c| {
        c.execute(
            "INSERT INTO compra (id, fornecedor_id, numero, situacao, criado_em, dispositivo)
             VALUES (?1, ?2, '77', 'rascunho', '2026-12-01T10:00:00Z', ?3)",
            params![nota, fornecedor, d],
        )
        .unwrap();
        for i in 0..=itens {
            let da_peca = (i < itens).then_some(peca);
            c.execute(
                "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, quantidade, valor_produtos,
                                          acao, produto_id, achado_por)
                 VALUES (?1, ?2, ?3, ?4, ?4, 1000, 2500, ?5, ?6, ?7)",
                params![
                    format!("{nota}-{i}"),
                    nota,
                    i as i64,
                    format!("Item {i}"),
                    if da_peca.is_some() { "ligar" } else { "" },
                    da_peca,
                    if da_peca.is_some() { "codigo" } else { "" }
                ],
            )
            .unwrap();
        }
    });
}

/// Grava numa transação, como o comando, e devolve o que os outros caixas vão receber.
fn gravar<T>(b: &mut Banco, f: impl FnOnce(&Connection, &str) -> T) -> (T, Vec<Alteracao>) {
    let (desde, d) = (seq_maxima(&b.conn).unwrap(), b.dispositivo.clone());
    let tx = b.conn.transaction().unwrap();
    let r = f(&tx, &d);
    tx.commit().unwrap();
    (r, registro(b, desde))
}

fn resolver(b: &mut Banco, u: &str, d: ResolverPendencia) -> (crate::importar::PendenciaResolvida, Vec<Alteracao>) {
    gravar(b, |c, disp| lote::resolver_uma(c, disp, u, &d).unwrap())
}

fn nova(id: &str) -> ResolverPendencia {
    ResolverPendencia { id: id.into(), acao: "nova".into(), ..Default::default() }
}

fn aplicar_o_lote(b: &mut Banco, u: &str, mut pedido: PedidoLote) -> (lote::LoteFeito, Vec<Alteracao>) {
    pedido.impressao = triagem::triagem(&b.conn, &Filtro::default()).unwrap().impressao;
    gravar(b, |c, d| lote::aplicar(c, d, u, &pedido).unwrap())
}

fn desfazer(b: &mut Banco, u: &str, lote_id: &str) -> (lote::LoteDesfeito, Vec<Alteracao>) {
    gravar(b, |c, d| lote::desfazer(c, d, u, lote_id).unwrap())
}

/// Um caixa que já tem tudo o que veio antes.
fn caixa_com(antes: &[Alteracao], origem: &str) -> Banco {
    let mut b = Banco::em_memoria().unwrap();
    receber(&mut b, origem, antes);
    b
}

fn receber(b: &mut Banco, origem: &str, lista: &[Alteracao]) {
    for l in lista.chunks(LOTE as usize) {
        lote_com_cursor(b, origem, l);
    }
}

/// O que a loja vê de cada peça (a ficha, os preços, as ligações, os códigos e o histórico) e de cada nota de compra (com
/// os itens dela): num caixa que recebe, é o de antes ou o de depois, e nunca uma parte.
type Retratos = BTreeMap<String, String>;

fn retratos(b: &Banco, pecas: &[String], notas: &[String]) -> Retratos {
    let peca = |id: &String| {
        let sql = format!(
            "SELECT json_array(
                (SELECT json_array(nome, ativo, codigo_barras, custo) FROM produto WHERE id = '{id}'),
                (SELECT json_group_array(json_array(tabela, preco, lucro, protegido))
                   FROM (SELECT * FROM produto_preco WHERE produto_id = '{id}' ORDER BY tabela)),
                (SELECT json_group_array(json_array(fornecedor_id, codigo, fator))
                   FROM (SELECT * FROM produto_fornecedor WHERE produto_id = '{id}' ORDER BY fornecedor_id, codigo)),
                (SELECT json_group_array(gtin) FROM (SELECT gtin FROM produto_gtin WHERE produto_id = '{id}' ORDER BY gtin)),
                (SELECT json_group_array(detalhes)
                   FROM (SELECT detalhes FROM auditoria WHERE entidade_id = '{id}' ORDER BY detalhes)))"
        );
        (format!("a peça {id}"), um(b, &sql))
    };
    let nota = |id: &String| {
        let sql = format!(
            "SELECT json_array((SELECT json_array(numero, situacao, total) FROM compra WHERE id = '{id}'),
                (SELECT json_group_array(json_array(ordem, descricao, acao, produto_id, achado_por))
                   FROM (SELECT * FROM compra_item WHERE compra_id = '{id}' ORDER BY ordem)))"
        );
        (format!("a nota {id}"), um(b, &sql))
    };
    pecas.iter().map(peca).chain(notas.iter().map(nota)).collect()
}

/// O que nunca pode existir num caixa: peça sem preço, ligação sem peça, e nota em rascunho com um item de uma peça que
/// não existe ou que já foi tirada.
fn erradas(b: &Banco) -> [i64; 3] {
    [
        pecas_sem_preco(b),
        um(b, "SELECT COUNT(*) FROM produto_fornecedor v WHERE NOT EXISTS (SELECT 1 FROM produto WHERE id = v.produto_id)"),
        um(
            b,
            "SELECT COUNT(*) FROM compra_item i LEFT JOIN produto p ON p.id = i.produto_id
              WHERE i.produto_id IS NOT NULL AND COALESCE(p.ativo, 0) = 0",
        ),
    ]
}

/// O outro caixa recebe `lista` cortada em cada ponto: uma alteração por vez, e ele é olhado depois de cada uma. Em nenhum
/// momento mostra algo que não seja um dos retratos `inteiros`; e, com tudo, fica com o último deles. Também com a lista
/// em dois pedaços. Devolve o que apareceu pela metade.
fn cortes(
    antes: &[Alteracao],
    lista: &[Alteracao],
    pecas: &[String],
    notas: &[String],
    inteiros: &[Retratos],
) -> Vec<String> {
    let origem = antes[0].dispositivo.clone();
    let mut pela_metade = Vec::new();
    let (comeco, resto) = lista.split_at(lista.len() / 2);
    for pedacos in [lista.chunks(1).collect(), vec![comeco, resto]] {
        let mut b = caixa_com(antes, &origem);
        let mut chegaram = 0;
        for pedaco in [vec![&lista[..0]], pedacos].concat() {
            receber(&mut b, &origem, pedaco);
            chegaram += pedaco.len();
            let corte = format!("corte {chegaram} de {}", lista.len());
            for (quem, aqui) in retratos(&b, pecas, notas) {
                if !inteiros.iter().any(|i| i[&quem] == aqui) {
                    pela_metade.push(format!("{corte}: {quem}: {aqui}"));
                }
            }
            if erradas(&b) != [0; 3] {
                pela_metade.push(format!("{corte}: sem preço, sem peça, item sem peça: {:?}", erradas(&b)));
            }
        }
        assert_eq!(retratos(&b, pecas, notas), *inteiros.last().unwrap(), "com tudo");
        assert_eq!((estados(&b), erradas(&b)), ((0, 0), [0; 3]), "com tudo");
    }
    pela_metade
}

fn nada_pela_metade(v: &[String]) {
    assert!(v.is_empty(), "{} pela metade:\n{}", v.len(), v.join("\n"));
}

fn tabelas(lista: &[Alteracao]) -> Vec<&str> {
    lista.iter().map(|a| a.tabela.as_str()).collect()
}

/// As mudanças da lista, na ordem: as tabelas de cada uma e o total que as partes dizem (0: não vai numerada).
fn mudancas(lista: &[Alteracao]) -> Vec<(Vec<&str>, i64)> {
    let mut v: Vec<(&str, Vec<&str>, i64)> = Vec::new();
    for a in lista {
        let op = a.operacao_id.as_deref().unwrap();
        match v.last_mut() {
            Some((o, partes, total)) if *o == op => {
                partes.push(&a.tabela);
                assert_eq!(
                    (a.marca.total, a.marca.total == 0 || a.marca.posicao == partes.len() as i64),
                    (*total, true)
                );
            }
            _ => v.push((op, vec![&a.tabela], a.marca.total)),
        }
    }
    let ops: BTreeSet<&str> = v.iter().map(|(o, ..)| *o).collect();
    assert_eq!(ops.len(), v.len(), "uma mudança em dois pedaços");
    v.into_iter().map(|(_, partes, total)| (partes, total)).collect()
}

/// A peça nova de uma pendência: a ficha, os preços das duas tabelas da loja, a ligação e o histórico.
const PECA_NOVA: [&str; 6] =
    ["produto", "produto_preco", "produto_preco", "auditoria", "produto_fornecedor", "auditoria"];

// ------------------------------------------------------------------------------------------ uma pendência, e o desfazer

/// Resolver uma pendência cadastra a peça em seis alterações, e desfazer são cinco (com um item de nota em rascunho).
/// Cortadas em qualquer ponto, o outro caixa mostra a peça de antes ou a de depois, e a nota também.
#[test]
fn resolver_uma_pendencia_e_desfazer_chegam_inteiros_em_qualquer_corte() {
    let mut l = loja_do_xml();
    pendencia(&l.a, &l.fornecedor, "1", "");
    let antes = registro(&l.a, 0);
    let vazio = |p: &[String], n: &[String]| retratos(&caixa_com(&antes, "x"), p, n);
    let (feita, criou) = resolver(&mut l.a, &l.u, nova("1"));
    assert_eq!(tabelas(&criou), PECA_NOVA);
    let peca = [feita.produto_id.clone()];
    let criada = retratos(&l.a, &peca, &[]);
    let mut metade = cortes(&antes, &criou, &peca, &[], &[vazio(&peca, &[]), criada]);
    for itens in [1, 3] {
        let nota = [format!("nota-{itens}")];
        if itens == 3 {
            resolver(&mut l.a, &l.u, nova("1"));
        }
        let peca: [String; 1] = [um(&l.a, "SELECT id FROM produto WHERE ativo = 1 ORDER BY rowid DESC LIMIT 1")];
        rascunho(&mut l.a, &l.fornecedor, &nota[0], &peca[0], itens);
        let antes = registro(&l.a, 0);
        let criada = retratos(&l.a, &peca, &nota);
        let lote: String = um(&l.a, "SELECT id FROM xml_lote WHERE estado = 'feito'");
        let (r, desfez) = desfazer(&mut l.a, &l.u, &lote);
        assert_eq!((r.pecas_desativadas, r.itens_de_compra, r.ligacoes, r.pendencias), (1, itens as i64, 1, 1));
        let mut esperadas = vec!["compra_item"; itens];
        esperadas.extend(["produto_fornecedor", "produto", "auditoria", "auditoria"]);
        assert_eq!(tabelas(&desfez), esperadas);
        metade.extend(cortes(&antes, &desfez, &peca, &nota, &[criada, retratos(&l.a, &peca, &nota)]));
    }
    nada_pela_metade(&metade);
}

/// Desfazer enquanto a peça ainda não chegou no outro caixa: as duas mudanças chegam juntas, cortadas em qualquer ponto.
/// O outro caixa mostra nada, a peça inteira ou a peça já tirada.
#[test]
fn desfazer_antes_de_a_criacao_chegar_no_outro_caixa() {
    let mut l = loja_do_xml();
    pendencia(&l.a, &l.fornecedor, "1", LIGADA);
    let antes = registro(&l.a, 0);
    let (feita, mut lista) = resolver(&mut l.a, &l.u, nova("1"));
    let peca = [feita.produto_id.clone()];
    let mut inteiros = vec![retratos(&caixa_com(&antes, "x"), &peca, &[]), retratos(&l.a, &peca, &[])];
    lista.extend(desfazer(&mut l.a, &l.u, &feita.lote_id).1);
    inteiros.push(retratos(&l.a, &peca, &[]));
    nada_pela_metade(&cortes(&antes, &lista, &peca, &[], &inteiros));
}

/// Um caixa só na loja: desfazer apaga a peça. Quem entrar na loja depois, ou voltar a trocar, recebe do mesmo jeito.
#[test]
fn desfazer_que_apaga_a_peca_chega_inteiro() {
    let mut l = loja_do_xml();
    l.a.conn.execute("DELETE FROM sync_par", []).unwrap();
    pendencia(&l.a, &l.fornecedor, "1", LIGADA);
    let antes = registro(&l.a, 0);
    let (feita, criou) = resolver(&mut l.a, &l.u, nova("1"));
    let peca = [feita.produto_id.clone()];
    let nada = retratos(&caixa_com(&antes, "x"), &peca, &[]);
    let criada = retratos(&l.a, &peca, &[]);
    let (r, desfez) = desfazer(&mut l.a, &l.u, &feita.lote_id);
    assert_eq!(r.pecas_apagadas, 1);
    let apagada = retratos(&l.a, &peca, &[]);
    let ja_tem = [antes.clone(), criou.clone()].concat();
    let mut metade = cortes(&ja_tem, &desfez, &peca, &[], &[criada.clone(), apagada.clone()]);
    metade.extend(cortes(&antes, &[criou, desfez].concat(), &peca, &[], &[nada, criada, apagada]));
    nada_pela_metade(&metade);
}

// ------------------------------------------------------------------------------------------------------ o lote inteiro

/// O lote de peças novas, com uma descartada e uma ligada a uma peça que a loja já tem: uma mudança por peça, com os preços
/// e a ligação dela. Desfeito, também, e a nota em rascunho que muda junto vai inteira, antes das peças.
#[test]
fn o_lote_e_uma_mudanca_por_peca() {
    let mut l = loja_do_xml();
    for (id, gtin) in [("1", ""), ("2", LIGADA), ("3", ""), ("4", ""), ("5", "7891000002223")] {
        pendencia(&l.a, &l.fornecedor, id, gtin);
    }
    let antes = registro(&l.a, 0);
    let pedido = PedidoLote {
        tipo: "novas".into(),
        descartes: vec!["3".into()],
        ligacoes: [("5".to_string(), l.pecas[0].clone())].into(),
        ..Default::default()
    };
    let (feito, lista) = aplicar_o_lote(&mut l.a, &l.u, pedido);
    assert_eq!((feito.criadas, feito.descartadas, feito.ligadas), (3, 1, 1));
    let mut pecas = feito.pecas_criadas.clone();
    pecas.push(l.pecas[0].clone());
    let de_antes = retratos(&caixa_com(&antes, "x"), &pecas, &[]);
    let feitas = retratos(&l.a, &pecas, &[]);
    let mut metade = cortes(&antes, &lista, &pecas, &[], &[de_antes, feitas]);
    let com_gtin = [&PECA_NOVA[..], &["produto_gtin"]].concat();
    let m = mudancas(&lista);
    for partes in [&PECA_NOVA[..], &com_gtin] {
        let tem = m.iter().filter(|(p, total)| {
            let (mut p, mut q) = (p.clone(), partes.to_vec());
            p.sort();
            q.sort();
            p == q && *total == q.len() as i64
        });
        metade.extend((tem.count() == 0).then(|| format!("nenhuma mudança {partes:?} em {m:?}")));
    }
    // Uma nota com as três peças novas, e outra com uma delas.
    rascunho(&mut l.a, &l.fornecedor, "n1", &pecas[0], 2);
    l.a.conn.execute("UPDATE compra_item SET produto_id = ?1, acao = 'ligar' WHERE id = 'n1-2'", [&pecas[1]]).unwrap();
    rascunho(&mut l.a, &l.fornecedor, "n2", &pecas[2], 1);
    let notas = ["n1".to_string(), "n2".to_string()];
    let antes = registro(&l.a, 0);
    let feitas = retratos(&l.a, &pecas, &notas);
    let (r, desfez) = desfazer(&mut l.a, &l.u, &feito.lote_id);
    assert_eq!((r.pecas_desativadas, r.itens_de_compra, r.ligacoes, r.pendencias), (3, 4, 4, 5));
    metade.extend(cortes(&antes, &desfez, &pecas, &notas, &[feitas, retratos(&l.a, &pecas, &notas)]));
    let m = mudancas(&desfez);
    metade.extend((m[0] != (vec!["compra_item"; 3], 3)).then(|| format!("a nota não vai inteira, primeiro: {m:?}")));
    let da_peca = |t: &(Vec<&str>, i64)| t.0.iter().filter(|x| **x == "produto").count();
    metade.extend(m.iter().filter(|t| da_peca(t) > 1 || (da_peca(t) == 1 && t.1 == 0)).map(|t| format!("{t:?}")));
    nada_pela_metade(&metade);
}

/// As escolhas: ligar a uma peça que a loja já tem (o código do fornecedor e o de barras), ligar tirando o código de outra
/// peça, e reativar a peça escolhida. E o desfazer de cada uma. Tudo inteiro.
#[test]
fn as_escolhas_e_o_desfazer_delas_chegam_inteiros() {
    let mut metade = Vec::new();
    for reativar in [false, true] {
        let mut l = loja_do_xml();
        pendencia(&l.a, &l.fornecedor, "1", LIGADA);
        let (p, q) = (l.pecas[0].clone(), l.pecas[1].clone());
        if reativar {
            l.a.conn.execute("UPDATE produto SET ativo = 0 WHERE id = ?1", [&p]).unwrap();
        }
        // O código da nota está ligado à peça desativada; ou a outra peça ("É esta peça" o passa para a escolhida).
        l.a.conn
            .execute(
                "INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, atualizado_em)
                 VALUES (?1, ?2, 'XM-1', ?3, '2026')",
                params![l.fornecedor, texto::compactar("XM-1"), if reativar { &p } else { &q }],
            )
            .unwrap();
        let antes = registro(&l.a, 0);
        let pecas = [p.clone(), q];
        let de_antes = retratos(&l.a, &pecas, &[]);
        let (lote, ligou) = if reativar {
            let pedido = PedidoLote {
                tipo: "escolhas".into(),
                ligacoes: [("1".to_string(), p.clone())].into(),
                reativar: vec!["1".into()],
                ..Default::default()
            };
            let (feito, lista) = aplicar_o_lote(&mut l.a, &l.u, pedido);
            (feito.lote_id, lista)
        } else {
            let d = ResolverPendencia { id: "1".into(), acao: "ligar".into(), produto_id: p, ..Default::default() };
            let (feita, lista) = resolver(&mut l.a, &l.u, d);
            (feita.lote_id, lista)
        };
        assert!(ligou.len() >= 3, "{:?}", tabelas(&ligou));
        let ligada = retratos(&l.a, &pecas, &[]);
        assert_ne!(de_antes, ligada);
        metade.extend(cortes(&antes, &ligou, &pecas, &[], &[de_antes, ligada.clone()]));
        let ja_tem = registro(&l.a, 0);
        let (_, desfez) = desfazer(&mut l.a, &l.u, &lote);
        metade.extend(cortes(&ja_tem, &desfez, &pecas, &[], &[ligada, retratos(&l.a, &pecas, &[])]));
    }
    nada_pela_metade(&metade);
}

/// Descartar é uma linha só, e não espera por nada.
#[test]
fn descartar_uma_pendencia_viaja_sozinho() {
    let mut l = loja_do_xml();
    pendencia(&l.a, &l.fornecedor, "1", "");
    let d =
        ResolverPendencia { id: "1".into(), acao: "descartar".into(), motivo: "Brinde".into(), ..Default::default() };
    let (feita, lista) = resolver(&mut l.a, &l.u, d);
    assert_eq!(mudancas(&lista), [(vec!["auditoria"], 0)]);
    assert_eq!(mudancas(&desfazer(&mut l.a, &l.u, &feita.lote_id).1), [(vec!["auditoria"], 0)]);
}

// ---------------------------------------------------------------------------------- o que não entra, e o que a tela diz

/// Uma peça do lote que não pode entrar no outro caixa não segura as outras: só ela fica na lista, com o nome certo.
/// Arquivada pelo gerente, o desfazer das outras entra, a nota com ela espera, e nada aparece pela metade.
#[test]
fn a_peca_que_nao_entra_ou_foi_arquivada_nao_segura_as_outras() {
    let mut l = loja_do_xml();
    for id in ["1", "2", "3"] {
        pendencia(&l.a, &l.fornecedor, id, "");
    }
    let antes = registro(&l.a, 0);
    let origem = l.a.dispositivo.clone();
    let (feito, mut lista) = aplicar_o_lote(&mut l.a, &l.u, PedidoLote { tipo: "novas".into(), ..Default::default() });
    let pecas = feito.pecas_criadas.clone();
    rascunho(&mut l.a, &l.fornecedor, "n1", &pecas[1], 2);
    let ruim = lista.iter().rposition(|x| x.tabela == "produto_preco" && dado(x, "produto_id") == pecas[1]).unwrap();
    let boa = lista[ruim].dados.replace("[]".into());
    let mut b = caixa_com(&antes, &origem);
    receber(&mut b, &origem, &lista);
    let (aqui, la) = (retratos(&b, &pecas, &[]), retratos(&l.a, &pecas, &[]));
    for p in [&pecas[0], &pecas[2]] {
        assert_eq!(aqui[&format!("a peça {p}")], la[&format!("a peça {p}")], "as outras entraram");
    }
    assert_eq!((quantos(&b, "produto"), erradas(&b)), (4, [0; 3]));
    let na_lista = da_lista(&b);
    let nomes: Vec<(&str, &str)> = na_lista.iter().map(|p| (p.o_que.as_str(), p.motivo.as_str())).collect();
    assert_eq!(nomes, [("Peça e os preços dela", "invalida")]);
    // O gerente a arquiva; a loja desfaz o lote no outro caixa. A nota dela chegou, e espera inteira.
    let tx = b.conn.transaction().unwrap();
    arquivar_pendencia(&tx, &na_lista[0].alteracao_id, "conferido na loja", "gerente").unwrap();
    tx.commit().unwrap();
    let da_nota = registro(&l.a, lista.last().unwrap().seq);
    let (_, desfez) = desfazer(&mut l.a, &l.u, &feito.lote_id);
    for x in da_nota.iter().chain(&desfez) {
        receber(&mut b, &origem, std::slice::from_ref(x));
        assert_eq!(erradas(&b), [0; 3], "{}", x.tabela);
        assert!(notas_de_compra(&b).values().all(|itens| *itens == 3), "a nota pela metade");
        while reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
    }
    let (aqui, la) = (retratos(&b, &pecas, &[]), retratos(&l.a, &pecas, &[]));
    for p in [&pecas[0], &pecas[2]] {
        assert_eq!(aqui[&format!("a peça {p}")], la[&format!("a peça {p}")], "desfeitas também aqui");
    }
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    // Quem recebe a peça inteira, sem o defeito, fica igual à origem.
    lista[ruim].dados = boa;
    let mut c = caixa_com(&antes, &origem);
    receber(&mut c, &origem, &[lista, da_nota, desfez].concat());
    let nota = ["n1".to_string()];
    assert_eq!((retratos(&c, &pecas, &nota), estados(&c)), (retratos(&l.a, &pecas, &nota), (0, 0)));
}

/// O outro caixa sai da loja no meio de cada mudança: a lista das pendências diz o que é, com palavras simples, e diz a
/// verdade (a nota do desfazer já existe aqui; quem liga um código não mexe em preços).
#[test]
fn as_mudancas_do_lote_tem_nome_simples_na_lista() {
    let mut l = loja_do_xml();
    for id in ["1", "2"] {
        pendencia(&l.a, &l.fornecedor, id, LIGADA);
    }
    let origem = l.a.dispositivo.clone();
    let parou = |l: &Loja, desde: i64, qual: usize| -> Pendencia {
        let lista = registro(&l.a, desde);
        let mut b = caixa_com(&registro(&l.a, 0)[..(lista[0].seq - 1) as usize], &origem);
        assert_eq!(estados(&b), (0, 0));
        let mut ops: Vec<&str> = lista.iter().filter_map(|a| a.operacao_id.as_deref()).collect();
        ops.dedup();
        let partes: Vec<Alteracao> =
            lista.iter().filter(|a| a.operacao_id.as_deref() == Some(ops[qual])).cloned().collect();
        lote_com_cursor(&mut b, &origem, &partes[..partes.len() - 1]);
        envelhecer(&b, 48);
        let mut na_lista = da_lista(&b);
        assert_eq!(na_lista.len(), 1, "{:?}", tabelas(&partes));
        na_lista.remove(0)
    };
    let mut vistas = Vec::new();
    let mut ver = |p: Pendencia, nome: &str, trecho: &str| {
        for tecnica in ["operação", "alteração", "registro", "tabela", "lote", "sincron", "XML", "grupo"] {
            assert!(!p.detalhe.contains(tecnica) || p.detalhe.contains(trecho), "{tecnica}: {}", p.detalhe);
        }
        assert!(p.o_que == nome && p.detalhe.contains(trecho) && p.pode_arquivar, "{nome}: {}: {}", p.o_que, p.detalhe);
        vistas.push(p.o_que);
    };
    // A peça nova.
    let desde = seq_maxima(&l.a.conn).unwrap();
    let (feita, _) = resolver(&mut l.a, &l.u, nova("1"));
    ver(parou(&l, desde, 0), "Peça e os preços dela", "Ela ainda não foi cadastrada aqui.");
    // Os códigos de uma peça que a loja já tem.
    let desde = seq_maxima(&l.a.conn).unwrap();
    let d = ResolverPendencia {
        id: "2".into(),
        acao: "ligar".into(),
        produto_id: l.pecas[0].clone(),
        ..Default::default()
    };
    resolver(&mut l.a, &l.u, d);
    ver(parou(&l, desde, 0), "Códigos de uma peça", "os códigos da peça \"Peça 1\"");
    // O desfazer da peça nova: a nota em rascunho, e depois a peça.
    rascunho(&mut l.a, &l.fornecedor, "n1", &feita.produto_id, 2);
    let desde = seq_maxima(&l.a.conn).unwrap();
    desfazer(&mut l.a, &l.u, &feita.lote_id);
    let nota = parou(&l, desde, 0);
    assert!(nota.detalhe.contains("a nota de compra 77, de Distribuidora Exemplo,"), "{}", nota.detalhe);
    ver(nota, "Nota de compra", "Aqui, ela continua como estava.");
    // Desfazer a criação só muda o cadastro. O aviso não pode anunciar uma alteração de preços.
    assert!(!registro(&l.a, desde).iter().any(|a| a.tabela == "produto_preco"));
    let peca = parou(&l, desde, 1);
    assert!(!peca.detalhe.contains("com os preços dela"), "{}", peca.detalhe);
    ver(peca, "Cadastro de peça", "Aqui, a peça e os preços dela continuam como estavam.");
    assert_eq!(vistas.len(), 4);
}

// --------------------------------------------------------------------------------------------- três caixas, dois ao mesmo tempo

/// O caixa C recebe parte do caixa A e o resto pelo B, que só passa adiante o que tem inteiro. Em cada corte, com a peça
/// criada e desfeita, ninguém mostra nada pela metade, e os três terminam iguais.
#[test]
fn tres_caixas_recebem_o_lote_por_caminhos_diferentes() {
    let mut l = loja_do_xml();
    pendencia(&l.a, &l.fornecedor, "1", LIGADA);
    pendencia(&l.a, &l.fornecedor, "2", "");
    let antes = registro(&l.a, 0);
    let origem = l.a.dispositivo.clone();
    let (feito, mut lista) = aplicar_o_lote(&mut l.a, &l.u, PedidoLote { tipo: "novas".into(), ..Default::default() });
    let pecas = feito.pecas_criadas.clone();
    let mut inteiros = vec![retratos(&caixa_com(&antes, "x"), &pecas, &[]), retratos(&l.a, &pecas, &[])];
    lista.extend(desfazer(&mut l.a, &l.u, &feito.lote_id).1);
    inteiros.push(retratos(&l.a, &pecas, &[]));
    let mut metade = Vec::new();
    let mut olhar = |quem: &str, k: usize, b: &Banco| {
        for (peca, aqui) in retratos(b, &pecas, &[]) {
            if !inteiros.iter().any(|i| i[&peca] == aqui) {
                metade.push(format!("corte {k}, caixa {quem}: {peca}: {aqui}"));
            }
        }
    };
    let (mut b, mut c) = (caixa_com(&antes, &origem), caixa_com(&antes, &origem));
    b.dispositivo = "caixa-b".into();
    for k in 1..=lista.len() {
        receber(&mut b, &origem, &lista[k - 1..k]);
        olhar("B", k, &b);
        // C recebe do A mais devagar, e tudo o que o B tem.
        receber(&mut c, &origem, &lista[k / 2..k.div_ceil(2)]);
        olhar("C", k, &c);
        levar(&b, &mut c);
        olhar("C", k, &c);
    }
    for (quem, x) in [("B", &b), ("C", &c)] {
        let desta: i64 = um(x, "SELECT COUNT(*) FROM alteracao WHERE grupo_total > 0");
        assert!(desta >= 10, "{quem} não guardou as mudanças inteiras no registro dele: {desta}");
        assert_eq!(retratos(x, &pecas, &[]), inteiros[2], "caixa {quem}");
    }
    // O que o A ainda não tinha mandado ao C o B já mandou: nada fica à espera.
    receber(&mut c, &origem, &lista);
    assert_eq!((estados(&b), estados(&c)), ((0, 0), (0, 0)));
    nada_pela_metade(&metade);
}

/// Dois caixas, sem rede entre eles, resolvem a mesma pendência: cada um cadastra a sua peça. Na troca, em qualquer corte,
/// nenhuma aparece sem os preços; no fim os dois caixas estão iguais, com o código numa das duas.
#[test]
fn dois_caixas_resolvem_a_mesma_pendencia() {
    let mut l = loja_do_xml();
    let mut b = outro_caixa(&l.a);
    b.dispositivo = "caixa-b".into();
    config::gravar(&b.conn, "dispositivo_id", "caixa-b").unwrap();
    for x in [&l.a, &b] {
        pendencia(x, &l.fornecedor, "1", LIGADA);
    }
    let (daqui, lista_a) = resolver(&mut l.a, &l.u, nova("1"));
    let (dela, lista_b) = resolver(&mut b, &l.u, nova("1"));
    assert_eq!((lista_a.len(), lista_b.len()), (7, 7), "{:?}", tabelas(&lista_a));
    assert_ne!(daqui.produto_id, dela.produto_id);
    let (da, db) = (l.a.dispositivo.clone(), b.dispositivo.clone());
    let mut metade = Vec::new();
    for k in 0..7 {
        receber(&mut b, &da, &lista_a[k..=k]);
        receber(&mut l.a, &db, &lista_b[k..=k]);
        for (quem, x) in [("A", &l.a), ("B", &b)] {
            metade.extend((erradas(x) != [0; 3]).then(|| format!("corte {}, caixa {quem}: {:?}", k + 1, erradas(x))));
        }
    }
    let mut caixas = [l.a, b];
    todos_trocam(&mut caixas);
    let pecas = [daqui.produto_id, dela.produto_id];
    let [a, b] = &caixas;
    assert_eq!(retratos(a, &pecas, &[]), retratos(b, &pecas, &[]));
    assert_eq!((estados(a), estados(b), erradas(a)), ((0, 0), (0, 0), [0; 3]));
    assert_eq!((quantos(a, "produto_fornecedor"), quantos(a, "produto")), (1, 4));
    nada_pela_metade(&metade);
}

// ------------------------------------------------------------------------------------------------------- a queda no meio

/// O caixa que faz o lote fecha antes de confirmar: nada dele existe. O que recebe fecha com a mudança pela metade: ao
/// reabrir, nada dela apareceu, e o resto a completa.
#[test]
fn a_queda_no_meio_nao_deixa_nada_pela_metade() {
    let mut l = loja_do_xml();
    pendencia(&l.a, &l.fornecedor, "1", "");
    let antes = registro(&l.a, 0);
    let origem = l.a.dispositivo.clone();
    let tx = l.a.conn.transaction().unwrap();
    lote::resolver_uma(&tx, &origem, &l.u, &nova("1")).unwrap();
    drop(tx);
    assert_eq!(registro(&l.a, 0).len(), antes.len(), "nada foi para o registro");
    let (feita, lista) = resolver(&mut l.a, &l.u, nova("1"));
    let peca = [feita.produto_id.clone()];
    let pasta = Pasta::nova("lote-queda");
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    receber(&mut b, &origem, &antes);
    let nada = retratos(&b, &peca, &[]);
    for x in &lista[..lista.len() - 1] {
        receber(&mut b, &origem, std::slice::from_ref(x));
        drop(b);
        b = Banco::abrir(&pasta.banco()).unwrap();
        reaplicar_pendencias(&mut b.conn).unwrap();
        assert_eq!((retratos(&b, &peca, &[]), estados(&b).1), (nada.clone(), 0), "{}", x.tabela);
    }
    receber(&mut b, &origem, &lista[lista.len() - 1..]);
    assert_eq!((retratos(&b, &peca, &[]), estados(&b)), (retratos(&l.a, &peca, &[]), (0, 0)));
}

// ------------------------------------------------------------------------------------------------ a nota aberta em Compras

/// As notas trazidas pela tela Compras, com peças que a loja ainda não tem: cada peça vai com os preços e a ligação dela, e
/// cada nota com todos os itens, depois das peças. Cortada em qualquer ponto, nada aparece pela metade. (A nota de um
/// fornecedor novo leva o cadastro dele antes, à parte.)
#[test]
fn a_nota_aberta_em_compras_chega_inteira_em_qualquer_corte() {
    let pasta = Pasta::nova("compras-inteira");
    let (mut s, _) = balcao(&pasta.banco());
    config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11444777000161").unwrap();
    let antes = registro(s.banco_para_teste(), 0);
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras");
    std::fs::write(pasta.banco().with_file_name("exemplo.xml"), crate::nfe_xml::EXEMPLO).unwrap();
    let exemplo = pasta.banco().with_file_name("exemplo.xml");
    let r = ok(
        &mut s,
        "compra_importar",
        json!({ "caminhos": [exemplo, acervo.join("nf501.xml"), acervo.join("nf502.xml")] }),
    );
    assert!(r["pecasCadastradas"].as_i64().unwrap() >= 3, "{r}");
    let a = s.banco_para_teste();
    let lista = registro(a, antes.last().unwrap().seq);
    let pecas: Vec<String> = lista.iter().filter(|x| x.tabela == "produto").map(chave).collect();
    let notas: Vec<String> = notas_de_compra(a).into_keys().collect();
    assert!(notas.len() >= 2 && notas_de_compra(a).values().any(|itens| *itens >= 3), "{:?}", notas_de_compra(a));
    let inteiros = [retratos(&caixa_com(&antes, "x"), &pecas, &notas), retratos(a, &pecas, &notas)];
    let mut metade = cortes(&antes, &lista, &pecas, &notas, &inteiros);
    for (partes, total) in mudancas(&lista) {
        let de = |t: &str| partes.iter().filter(|x| **x == t).count();
        let cadastros = de("produto") + de("compra") + de("pessoa");
        if cadastros > 1 || (de("produto") + de("compra") == 1 && total != partes.len() as i64) {
            metade.push(format!("{partes:?}: {total}"));
        }
    }
    nada_pela_metade(&metade);
}

/// O mesmo para `importar_xml`, que não cadastra peça: a nota inteira, e o fornecedor novo à parte.
#[test]
fn importar_xml_e_uma_mudanca_inteira() {
    let (mut a, u, _) = loja(1);
    config::gravar(&a.conn, "loja_cnpj", "11444777000161").unwrap();
    let antes = registro(&a, 0);
    let (nota, lista) = gravar(&mut a, |c, d| crate::compras::importar_xml(c, d, &u, crate::nfe_xml::EXEMPLO).unwrap());
    let nota = [nota];
    assert_eq!(notas_de_compra(&a)[&nota[0]], 3);
    let inteiros = [retratos(&caixa_com(&antes, "x"), &[], &nota), retratos(&a, &[], &nota)];
    let mut metade = cortes(&antes, &lista, &[], &nota, &inteiros);
    let m = mudancas(&lista);
    let da_nota = (vec!["compra", "compra_item", "compra_item", "compra_item", "auditoria"], 5);
    metade.extend((m.last() != Some(&da_nota)).then(|| format!("{m:?}")));
    metade.extend(m[..m.len() - 1].iter().filter(|(_, total)| *total != 0).map(|x| format!("{x:?}")));
    nada_pela_metade(&metade);
}

// ------------------------------------------------------------------------------------------------------- o lote e o balcão

/// O lote grande chega num caixa que está vendendo: nenhuma venda é recusada, em nenhum momento há peça sem preço, e o lote
/// entra todo, peça por peça. Depois, o desfazer dele também. Devolve quanto demorou cada coisa.
fn o_lote_chega_com_o_balcao_vendendo(nome: &str, pecas: usize) -> String {
    let pasta = Pasta::nova(nome);
    let (mut s, p) = balcao(&pasta.banco());
    let mut a = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut a);
    let u: String = um(&a, "SELECT id FROM usuario");
    let fornecedor = com_fornecedor(&a, &u);
    levar(&a, s.banco_para_teste());
    a.conn.execute_batch("BEGIN").unwrap();
    for i in 0..pecas {
        pendencia(&a, &fornecedor, &format!("{i:05}"), "");
    }
    a.conn.execute_batch("COMMIT").unwrap();
    let origem = a.dispositivo.clone();
    let mut contas = String::new();
    let mut lote = String::new();
    for desfazendo in [false, true] {
        let t = Instant::now();
        let lista = if desfazendo {
            desfazer(&mut a, &u, &lote).1
        } else {
            let (feito, lista) = aplicar_o_lote(&mut a, &u, PedidoLote { tipo: "novas".into(), ..Default::default() });
            assert_eq!(feito.criadas, pecas as i64);
            lote = feito.lote_id;
            lista
        };
        let na_origem = t.elapsed();
        let maior = lista.iter().map(|x| x.marca.total).max().unwrap();
        assert!((3..=8).contains(&maior), "uma mudança por peça: a maior tem {maior} partes");
        let (caminho, origem, partes) = (pasta.banco(), origem.clone(), lista.len());
        let entrou = Arc::new(AtomicBool::new(false));
        let acabou = entrou.clone();
        let fundo = thread::spawn(move || {
            let mut conn = abrir_conexao(&caminho).unwrap();
            let t = Instant::now();
            for l in lista.chunks(LOTE as usize) {
                aplicar_de(&mut conn, l, &origem, None).unwrap();
            }
            acabou.store(true, Ordering::Relaxed);
            t.elapsed()
        });
        let mut vendas: Vec<Duration> = Vec::new();
        loop {
            let ultima = entrou.load(Ordering::Relaxed);
            let t = Instant::now();
            let r = vender(&mut s, &p);
            assert_eq!(r["ok"], true, "venda recusada depois de {:?}: {r}", t.elapsed());
            vendas.push(t.elapsed());
            assert_eq!(erradas(s.banco_para_teste()), [0; 3], "com o lote chegando");
            if ultima {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        let chegou = fundo.join().unwrap();
        let b = s.banco_para_teste();
        let ativas = um::<i64>(b, "SELECT COUNT(*) FROM produto WHERE ativo = 1 AND nome LIKE 'Item da nota%'");
        assert_eq!((ativas, estados(b)), (if desfazendo { 0 } else { pecas as i64 }, (0, 0)));
        vendas.sort();
        contas += &format!(
            "{}: {pecas} peças, {partes} partes; na origem {na_origem:?}; chegou em {chegou:?}; {} vendas, nenhuma \
             recusada, a do meio {:?}, a mais demorada {:?}\n",
            if desfazendo { "desfazer" } else { "lote" },
            vendas.len(),
            vendas[vendas.len() / 2],
            vendas.last().unwrap()
        );
    }
    contas
}

#[test]
fn o_lote_chega_com_o_balcao_vendendo_e_nenhuma_venda_e_recusada() {
    o_lote_chega_com_o_balcao_vendendo("lote-balcao", 60);
}

#[test]
#[ignore = "medida: lote de 2.000 peças com vendas ao mesmo tempo"]
fn medir_o_lote_de_2000_pecas_com_o_balcao_vendendo() {
    println!("{}", o_lote_chega_com_o_balcao_vendendo("lote-2000", 2000));
}
