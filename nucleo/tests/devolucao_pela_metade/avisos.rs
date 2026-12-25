//! O que o gerente vê em Diferenças entre caixas quando a devolução foi feita de novo por cima da que parou no meio: o aviso
//! aparece em quem entra na loja mais tarde, cada gesto resolve só o aviso que a pessoa viu, e todos mostram o mesmo.

use super::*;

/// Uma devolução de 1 unidade de cada peça no primeiro computador (`x`), que parou no meio no segundo, foi arquivada e ali
/// feita de novo (`d`). Ninguém mais sabe de nada ainda.
struct DeNovo {
    l: Loja,
    a: Banco,
    b: Banco,
    /// O que o primeiro computador tem para mandar da devolução dele, e até onde o segundo já recebeu.
    op: Vec<Alteracao>,
    corte: usize,
    x: String,
    d: String,
}

fn de_novo() -> DeNovo {
    let mut l = loja(3, "vale");
    let desde = ultima(&l.a);
    let d = pedido(&l.a, &l.venda, "vale", Some("1"));
    let x = comandar(&mut l.a, &l.ana, "devolucao_gravar", "devolver", d).unwrap();
    let op = registro(&l.a, desde);
    let corte = op.len() / 2;
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    sync::aplicar(&mut b.conn, &op[..corte]).unwrap();
    passam_horas(&b, 25);
    arquivar_a_unica(&b, &l.ana, "Devolução");
    let d = pedido(&b, &l.venda, "vale", Some("1"));
    let d = comandar(&mut b, &l.bia, "devolucao_gravar", "de-novo", d).unwrap();
    let id = |v: Value| v["id"].as_str().unwrap().to_string();
    let a = std::mem::replace(&mut l.a, Banco::em_memoria().unwrap());
    DeNovo { l, a, b, op, corte, x: id(x), d: id(d) }
}

/// Os avisos do computador: (o que é, ainda em aberto), na ordem do nome.
fn abertos(b: &Banco) -> Vec<(String, bool)> {
    let mut v: Vec<_> =
        sync::conflitos(&b.conn).unwrap().into_iter().map(|c| (c.o_que, c.resolvido.is_empty())).collect();
    v.sort();
    v
}

const A_MAIS: &str = "Peças devolvidas a mais";

fn entendi(b: &Banco, u: &str, o_que: &str) {
    let aviso = sync::conflitos(&b.conn).unwrap().into_iter().find(|c| c.o_que == o_que && c.resolvido.is_empty());
    sync::resolver_conflito(&b.conn, aviso.expect(o_que).id, false, u).unwrap();
}

/// Entra na loja (ainda sem as contas, como quem não terminou de entrar) o que `de` tem, até `ate`.
fn entrar_ate(de: &Banco, para: &mut Banco, ate: usize, conferir: bool) {
    let tudo = registro(de, 0);
    let lista: Vec<Alteracao> = tudo[..ate.min(tudo.len())].iter().filter(|a| a.tabela != "usuario").cloned().collect();
    for lote in lista.chunks(200) {
        sync::aplicar(&mut para.conn, lote).unwrap();
    }
    if conferir {
        sync::verificar_depois(&para.conn).unwrap();
    }
}

/// Quem desiste de entrar na loja no meio e entra de novo começa do zero, e o aviso aparece quando as duas devoluções
/// chegam: em cada ponto em que o resto da primeira ainda faltava, e também com as duas já lá e a conferência por fazer.
#[test]
fn quem_desiste_e_entra_de_novo_na_loja_tambem_ve_o_aviso() {
    let mut c = de_novo();
    let antes = registro(&c.b, 0).len();
    sync::aplicar(&mut c.b.conn, &c.op[c.corte..]).unwrap();
    sync::verificar_depois(&c.b.conn).unwrap();
    assert_eq!(abertos(&c.b), [(DE_NOVO.to_string(), true)]);
    let tudo = registro(&c.b, 0).len();
    assert!(tudo > antes + 3, "{tudo} {antes}");
    for ate in (antes - 3..=tudo).step_by(2).chain([tudo]) {
        for conferir in [false, true] {
            let onde = format!("saiu com {ate} de {tudo}, conferido: {conferir}");
            let mut n = Banco::em_memoria().unwrap();
            entrar_ate(&c.b, &mut n, ate, conferir);
            rustinho_nucleo::juncao::desistir_da_juncao(&mut n.conn).unwrap();
            assert_eq!(contar(&n, "SELECT COUNT(*) FROM devolucao"), 0, "{onde}");
            assert_eq!(contar(&n, "SELECT COUNT(*) FROM sync_conflito"), 0, "{onde}");
            levar(&c.b, &mut n);
            iguais(&c.b, &n, &onde);
            assert_eq!(abertos(&n), [(DE_NOVO.to_string(), true)], "{onde}");
            sync::verificar_depois(&n.conn).unwrap();
            assert_eq!(contar(&n, "SELECT COUNT(*) FROM sync_conflito"), 1, "{onde}: um só");
        }
    }
}

/// O aviso que o gerente já deu por entendido não reaparece em aberto no computador que entra (ou volta a entrar) depois.
/// O mesmo com os outros avisos, também o de uma parcela recebida a mais.
#[test]
fn o_aviso_ja_entendido_nao_reaparece_em_quem_entra_depois() {
    let mut c = de_novo();
    sync::aplicar(&mut c.b.conn, &c.op[c.corte..]).unwrap();
    sync::verificar_depois(&c.b.conn).unwrap();
    entendi(&c.b, &c.l.ana, DE_NOVO);
    let mut n = Banco::em_memoria().unwrap();
    for vez in ["entrou", "desistiu e entrou de novo"] {
        levar(&c.b, &mut n);
        assert_eq!(sync::conflitos_abertos(&n.conn).unwrap(), 0, "{vez}: {:?}", abertos(&n));
        assert_eq!(abertos(&n), [(DE_NOVO.to_string(), false)], "{vez}: fica na lista dos resolvidos");
        n = Banco::em_memoria().unwrap();
        entrar_ate(&c.b, &mut n, usize::MAX, true);
        rustinho_nucleo::juncao::desistir_da_juncao(&mut n.conn).unwrap();
    }

    let mut l = loja(3, "crediario");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    for (banco, chave) in [(&mut l.a, "em-a"), (&mut b, "em-b")] {
        let d = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
        comandar(banco, &l.ana, "receber_baixar", chave, d).unwrap();
    }
    trocar(&mut [&mut l.a, &mut b]);
    let parcela = "Parcela recebida a mais";
    assert_eq!(abertos(&b), [(parcela.to_string(), true)]);
    entendi(&b, &l.ana, parcela);
    let mut n = Banco::em_memoria().unwrap();
    for _ in 0..3 {
        trocar(&mut [&mut l.a, &mut b, &mut n]);
        for banco in [&l.a, &b, &n] {
            sync::verificar_depois(&banco.conn).unwrap();
            assert_eq!(abertos(banco), [(parcela.to_string(), false)], "entendido, não volta nem se repete");
        }
    }
}

/// Três computadores sem rede receberam a mesma parcela, e um deles só sabia de dois recebimentos quando o gerente disse
/// "Entendi" em outro, que já sabia dos três: a decisão vale nele quando o terceiro chega.
#[test]
fn a_decisao_que_chega_junto_com_o_que_faltava_fecha_o_aviso_ja_aberto() {
    let mut l = loja(3, "crediario");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let mut t = outro_caixa(&l.base, &l.ana, "Caixa C");
    for (banco, chave) in [(&mut l.a, "em-a"), (&mut b, "em-b"), (&mut t, "em-c")] {
        let d = json!({ "clienteId": l.cliente, "contas": [], "valor": "", "forma": "dinheiro", "trabalhoId": "" });
        comandar(banco, &l.ana, "receber_baixar", chave, d).unwrap();
    }
    let parcela = "Parcela recebida a mais";
    levar(&l.a, &mut t);
    assert_eq!(abertos(&t), [(parcela.to_string(), true)], "sabe de dois");
    levar(&l.a, &mut b);
    levar(&t, &mut b);
    entendi(&b, &l.ana, parcela);
    levar(&b, &mut t);
    for banco in [&b, &t] {
        assert_eq!(contar(banco, "SELECT COUNT(*) FROM recebimento"), 3);
        assert_eq!(abertos(banco), [(parcela.to_string(), false)]);
    }
}

/// A mesma devolução concluída em dois computadores, e uma delas desfeita depois num computador com o relógio atrasado: o
/// aviso continua dizendo quem devolveu, e não quem desfez.
#[test]
fn o_trabalho_concluido_duas_vezes_diz_quem_o_fez_mesmo_depois_de_desfeito() {
    let mut l = loja(3, "vale");
    let mut b = outro_caixa(&l.base, &l.ana, "Caixa B");
    let mut feitas = Vec::new();
    for banco in [&mut l.a, &mut b] {
        let d = pedido(banco, &l.venda, "vale", Some("1"));
        feitas.push(comandar(banco, &l.ana, "devolucao_gravar", "a-mesma", d).unwrap()["id"].clone());
    }
    let d = json!({ "id": feitas[1], "motivo": "Duas vezes" });
    comandar(&mut b, &l.bia, "devolucao_desfazer", "desfazer", d).unwrap();
    trocar(&mut [&mut l.a, &mut b]);
    let atrasar =
        "UPDATE trabalho_conclusao SET feita_em = '2020-01-01T10:00:00Z' WHERE comando = 'devolucao_desfazer'";
    assert_eq!(l.a.conn.execute(atrasar, []).unwrap(), 1);
    let avisos = textos(&sync::conflitos(&l.a.conn).unwrap());
    let aviso = avisos.iter().find(|t| t.starts_with("Trabalho concluído mais de uma vez")).expect("o aviso");
    assert!(aviso.matches("· Ana ·").count() == 2 && !aviso.contains("Bia"), "{aviso}");
}

/// Os dois avisos da mesma venda, sobre as mesmas duas devoluções: "Entendi" em um deixa o outro em aberto, em todos os
/// computadores, e depois o outro também se resolve. (A venda foi cancelada num terceiro computador, sem rede: as peças
/// devolvidas passaram das vendidas.)
#[test]
fn entendi_resolve_so_o_aviso_que_a_pessoa_viu() {
    for (primeiro, depois) in [(A_MAIS, DE_NOVO), (DE_NOVO, A_MAIS)] {
        for quem_decide in ["B", "C"] {
            let onde = format!("Entendi em \"{primeiro}\", no {quem_decide}");
            let mut c = de_novo();
            let mut t = outro_caixa(&c.l.base, &c.l.ana, "Caixa C");
            let cancelar = json!({ "id": c.l.venda, "motivo": "Desistiu" });
            comandar(&mut t, &c.l.ana, "venda_cancelar", "cancelar", cancelar).unwrap();
            // Primeiro, os dois avisos nascem em cada computador numa ordem diferente.
            sync::aplicar(&mut c.b.conn, &c.op[c.corte..]).unwrap();
            sync::verificar_depois(&c.b.conn).unwrap();
            trocar(&mut [&mut c.a, &mut c.b, &mut t]);
            for (nome, banco) in [("A", &c.a), ("B", &c.b), ("C", &t)] {
                assert_eq!(abertos(banco), [(DE_NOVO.into(), true), (A_MAIS.into(), true)], "{onde}: {nome}");
                let iguais: i64 = contar(banco, "SELECT COUNT(DISTINCT perdeu) FROM sync_conflito");
                assert_eq!(iguais, 1, "{onde}: {nome}: os dois falam das mesmas devoluções");
            }
            entendi(if quem_decide == "B" { &c.b } else { &t }, &c.l.ana, primeiro);
            for _ in 0..2 {
                trocar(&mut [&mut c.a, &mut c.b, &mut t]);
                for (nome, banco) in [("A", &c.a), ("B", &c.b), ("C", &t)] {
                    sync::verificar_depois(&banco.conn).unwrap();
                    let esperado = [(DE_NOVO.to_string(), depois == DE_NOVO), (A_MAIS.to_string(), depois == A_MAIS)];
                    assert_eq!(abertos(banco), esperado, "{onde}: {nome}");
                    assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 1, "{onde}: {nome}");
                }
            }
            entendi(&c.a, &c.l.ana, depois);
            trocar(&mut [&mut c.a, &mut c.b, &mut t]);
            for (nome, banco) in [("A", &c.a), ("B", &c.b), ("C", &t)] {
                sync::verificar_depois(&banco.conn).unwrap();
                assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 0, "{onde}: {nome}");
                assert_eq!(contar(banco, "SELECT COUNT(*) FROM sync_conflito"), 2, "{onde}: {nome}: não se repetem");
            }
        }
    }
}

/// A decisão de antes desta versão não diz de qual aviso era, e continua fechando o que fechava: nada já resolvido volta.
#[test]
fn a_decisao_de_antes_continua_valendo() {
    let mut c = de_novo();
    sync::aplicar(&mut c.b.conn, &c.op[c.corte..]).unwrap();
    let par = format!("{},{}", c.x, c.d);
    c.b.conn
        .execute(
            "INSERT INTO sync_resolucao (id, tabela, chave, ficou, perdeu, escolha, usuario_id, quando)
             VALUES ('antiga', 'venda', ?1, '', ?2, 'manter', ?3, '2026-12-24T10:00:00Z')",
            [&c.l.venda, &par, &c.l.ana],
        )
        .unwrap();
    trocar(&mut [&mut c.a, &mut c.b]);
    for banco in [&c.a, &c.b] {
        sync::verificar_depois(&banco.conn).unwrap();
        assert_eq!(abertos(banco), [(DE_NOVO.to_string(), false)]);
    }
}

/// Desfeita uma das duas, em qualquer computador, em qualquer momento e com as notícias em qualquer ordem: todos mostram a
/// mesma coisa, o aviso já corrigido, e nenhum manda o gerente fazer nada.
#[test]
fn desfeita_uma_das_duas_todos_mostram_o_mesmo_aviso_corrigido() {
    for desfaz in ["A desfaz a primeira", "B desfaz a segunda", "as duas"] {
        for ordem in [[0, 1, 2], [1, 0, 2], [2, 1, 0], [0, 2, 1]] {
            let onde = format!("{desfaz}, {ordem:?}");
            let c = de_novo();
            let (mut a, mut b) = (c.a, c.b);
            let desfazer = |banco: &mut Banco, id: &str| {
                let d = json!({ "id": id, "motivo": "Feita duas vezes" });
                comandar(banco, &c.l.ana, "devolucao_desfazer", &format!("desfazer {id}"), d).unwrap();
            };
            if desfaz != "B desfaz a segunda" {
                desfazer(&mut a, &c.x);
            }
            if desfaz != "A desfaz a primeira" {
                desfazer(&mut b, &c.d);
            }
            let mut t = outro_caixa(&c.l.base, &c.l.ana, "Caixa C");
            let mut caixas = [&mut a, &mut b, &mut t];
            // Quem fala com quem primeiro.
            for (de, para) in [(ordem[0], ordem[1]), (ordem[1], ordem[2]), (ordem[2], ordem[0])] {
                let lista = registro(caixas[de], 0);
                for lote in lista.chunks(200) {
                    sync::aplicar(&mut caixas[para].conn, lote).unwrap();
                }
                sync::verificar_depois(&caixas[para].conn).unwrap();
                let abertos = "SELECT COUNT(*) FROM sync_conflito WHERE resolvido_em IS NULL";
                assert_eq!(contar(caixas[para], abertos), 0, "{onde}: nem por um instante há o que resolver");
            }
            trocar(&mut caixas);
            iguais(&a, &b, &onde);
            iguais(&a, &t, &onde);
            let mut vistos = Vec::new();
            for (nome, banco) in [("A", &a), ("B", &b), ("C", &t)] {
                let avisos = sync::conflitos(&banco.conn).unwrap();
                assert_eq!(avisos.len(), 1, "{onde}, no {nome}: {:?}", textos(&avisos));
                let aviso = &avisos[0];
                assert_eq!(aviso.o_que, DE_NOVO, "{onde}, no {nome}");
                assert_eq!(aviso.resolvido, "Corrigido: uma das duas devoluções foi desfeita", "{onde}, no {nome}");
                assert!(aviso.texto.contains("(já desfeita)"), "{onde}, no {nome}: {}", aviso.texto);
                assert!(!aviso.texto.contains("as duas valem"), "{onde}, no {nome}: {}", aviso.texto);
                assert!(!aviso.texto.contains("toque em"), "{onde}, no {nome}: nada a fazer: {}", aviso.texto);
                assert_eq!(sync::conflitos_abertos(&banco.conn).unwrap(), 0, "{onde}, no {nome}");
                vistos.push(aviso.texto.replace("Caixa 1 (este caixa)", "outro caixa"));
            }
            vistos.dedup();
            assert_eq!(vistos.len(), 1, "{onde}: o mesmo texto em todos: {vistos:?}");
        }
    }
}

/// As duas devoluções não passam das vendidas, e uma terceira, sem rede, faz a venda passar: os dois avisos aparecem em
/// todos, chegue primeiro o que chegar.
#[test]
fn os_avisos_nao_dependem_de_qual_chegou_primeiro() {
    let mut vistos = Vec::new();
    for ordem in [[0, 1, 2], [2, 1, 0], [1, 2, 0], [0, 2, 1]] {
        let c = de_novo();
        let (mut a, mut b) = (c.a, c.b);
        let mut t = outro_caixa(&c.l.base, &c.l.ana, "Caixa C");
        let d = pedido(&t, &c.l.venda, "vale", Some("1"));
        comandar(&mut t, &c.l.bia, "devolucao_gravar", "terceira", d).unwrap();
        let mut n = Banco::em_memoria().unwrap();
        for i in ordem {
            levar([&a, &b, &t][i], &mut n);
        }
        trocar(&mut [&mut a, &mut b, &mut t, &mut n]);
        for banco in [&a, &b, &t, &n] {
            vistos.push(abertos(banco));
        }
    }
    vistos.dedup();
    assert_eq!(vistos, [vec![(DE_NOVO.to_string(), true), (A_MAIS.to_string(), true)]]);
}
