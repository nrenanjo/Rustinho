//! 0.9.20, peças e preços (etapa B): a mudança de preços na troca entre os caixas. Ela entra inteira ou não entra; o
//! preço mudado à mão vence o que a tabela calculou, e a peça que voltou a acompanhar vence a proteção de antes, com o
//! mesmo resultado em qualquer ordem de chegada; e só há troca entre computadores com a mesma estrutura do banco.

use std::time::Instant;

use super::*;
use crate::banco::Banco;
use crate::precos::{self, Plano};
use crate::{produtos, usuarios};

/// A tabela de preço dos testes ("Revenda").
pub(super) const REVENDA: i64 = 2;

/// Equivale à confirmação de um par que informou a versão e os recursos desta compilação.
pub(super) fn confirmar_versao_dos_pares(b: &Banco) {
    b.conn
        .execute(
            "UPDATE sync_par SET esquema = ?1, compativel_em = ?2, recursos = ?3",
            params![estrutura::versao_da_estrutura() as i64, tempo::agora(), RECURSOS.join(",")],
        )
        .unwrap();
}

/// O primeiro caixa da loja, com `pecas` peças de custo R$ 10,00 que acompanham as tabelas (a Revenda sugere 80%: R$ 18,00).
pub(super) fn loja(pecas: usize) -> (Banco, String, Vec<String>) {
    let a = Banco::em_memoria().unwrap();
    let u = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "12345678", true).unwrap().id;
    a.conn.execute("UPDATE tabela_preco SET nome = 'REVENDA', lucro_padrao = 8000 WHERE numero = 2", []).unwrap();
    let ids = (1..=pecas)
        .map(|i| {
            let mut f = produtos::ficha_nova(&a.conn).unwrap();
            f.nome = format!("Peça {i}");
            f.custo = "10,00".into();
            produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap()
        })
        .collect();
    (a, u, ids)
}

/// Tudo o que o caixa tem depois de `desde`, como a troca manda.
pub(super) fn registro(b: &Banco, mut desde: i64) -> Vec<Alteracao> {
    let mut tudo = Vec::new();
    loop {
        let (lista, mais) = alteracoes_desde(&b.conn, desde, 200).unwrap();
        desde = lista.last().map_or(desde, |a| a.seq);
        tudo.extend(lista);
        if !mais {
            return tudo;
        }
    }
}

pub(super) fn levar(de: &Banco, para: &mut Banco) -> usize {
    registro(de, 0)
        .chunks(LOTE as usize)
        .map(|l| aplicar_de(&mut para.conn, l, &de.dispositivo, None).unwrap().novas)
        .sum()
}

/// Um caixa que já recebeu tudo de `de`.
pub(super) fn outro_caixa(de: &Banco) -> Banco {
    let mut b = Banco::em_memoria().unwrap();
    levar(de, &mut b);
    b
}

#[test]
fn retirar_barras_repetidas_libera_as_duas_etiquetas_nos_dois_caixas() {
    let (a, u, ids) = loja(2);
    let (errada, certa) = (&ids[0], &ids[1]);
    let b = outro_caixa(&a);
    let codigo = "036000291452";
    // Os caixas, ainda separados, atribuíram o mesmo código a peças diferentes.
    for (x, id) in [(&a, errada), (&b, certa)] {
        let mut f = produtos::ficha(&x.conn, id).unwrap();
        f.codigo_barras = codigo.into();
        produtos::salvar(&x.conn, &x.dispositivo, &u, &f).unwrap();
    }
    let mut caixas = [a, b];
    todos_trocam(&mut caixas);
    for id in &ids {
        assert!(!crate::etiquetas::etiqueta(&caixas[0].conn, id).unwrap().bloqueio.is_empty());
    }
    let a = &mut caixas[0];
    let mut f = produtos::ficha(&a.conn, errada).unwrap();
    f.codigo_barras = "CORR-123".into();
    let d = a.dispositivo.clone();
    mudanca(a, |c| {
        produtos::salvar(c, &d, &u, &f).unwrap();
    });
    todos_trocam(&mut caixas);
    for x in &caixas {
        for id in &ids {
            assert!(crate::etiquetas::etiqueta(&x.conn, id).unwrap().bloqueio.is_empty(), "etiqueta presa");
        }
        for (busca, id) in [(codigo, certa), ("CORR-123", errada)] {
            let achou = crate::busca::pelo_codigo_exato(&x.conn, busca).unwrap();
            assert_eq!(achou.len(), 1);
            assert_eq!(&achou[0].id, id);
        }
        assert_eq!(conflitos_abertos(&x.conn).unwrap(), 0);
    }
}

#[test]
fn retirar_barras_extras_preserva_as_outras_e_a_nota_nao_as_repoe_no_segundo_caixa() {
    let (mut a, u, ids) = loja(1);
    let id = &ids[0];
    let mut f = produtos::ficha(&a.conn, id).unwrap();
    f.codigo_barras = "PRINCIPAL".into();
    produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let mut nota = ["001234", "1234", "001234"].map(|codigo| produtos::GtinFicha {
        gtin: codigo.into(),
        tipo: "comercial".into(),
        origem: "cBarra".into(),
    });
    nota[2].tipo = "tributavel".into();
    nota[2].origem = "cBarraTrib".into();
    assert_eq!(produtos::registrar_gtins_xml(&a.conn, id, &nota).unwrap(), 3);
    let mut b = outro_caixa(&a);
    let mut antiga = produtos::ficha(&b.conn, id).unwrap();
    let mut pedido = serde_json::to_value(&antiga).unwrap();
    pedido["retirarBarras"] = serde_json::json!(["001234"]);
    let f = serde_json::from_value(pedido).unwrap();
    let d = a.dispositivo.clone();
    mudanca(&mut a, |c| {
        produtos::salvar(c, &d, &u, &f).unwrap();
    });
    levar(&a, &mut b);
    for x in [&a, &b] {
        let ficha = produtos::ficha(&x.conn, id).unwrap();
        assert_eq!(ficha.gtins.len(), 2);
        assert_eq!(ficha.codigo_barras, "PRINCIPAL");
        assert!(ficha.gtins.iter().any(|g| g.gtin == "1234"));
        assert!(ficha.historico.iter().any(|r| r.detalhes.iter().any(|d| d.contains("001234"))));
    }
    antiga.local = "B".into();
    produtos::salvar(&b.conn, &b.dispositivo, &u, &antiga).unwrap();
    assert_eq!(produtos::registrar_gtins_xml(&b.conn, id, &nota).unwrap(), 0);
    assert!(crate::busca::pelo_codigo_exato(&b.conn, "001234").unwrap().is_empty());
    assert_eq!(produtos::ficha(&b.conn, id).unwrap().gtins.len(), 2);
}

#[test]
fn retirar_barras_com_ids_distintos_e_nota_atrasada() {
    let (a, u, ids) = loja(1);
    let id = &ids[0];
    let mut f = produtos::ficha(&a.conn, id).unwrap();
    f.codigo_barras = "PRINCIPAL".into();
    produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();
    let mut caixas = [outro_caixa(&a), a];
    let mut nota =
        [produtos::GtinFicha { gtin: "036000291452".into(), tipo: "comercial".into(), origem: "cEAN".into() }];
    // A mesma linha nasce com dois ids. Cada caixa conserva o seu ao trocar.
    for x in &caixas {
        assert_eq!(produtos::registrar_gtins_xml(&x.conn, id, &nota).unwrap(), 1);
    }
    todos_trocam(&mut caixas);
    let [a, b] = &mut caixas;
    let mut pedido = serde_json::to_value(produtos::ficha(&a.conn, id).unwrap()).unwrap();
    pedido["retirarBarras"] = serde_json::json!([nota[0].gtin]);
    let f = serde_json::from_value(pedido).unwrap();
    let d = a.dispositivo.clone();
    let lista = mudanca(a, |c| {
        produtos::salvar(c, &d, &u, &f).unwrap();
    });
    // Ainda sem saber da retirada, B recebe a mesma identificação no campo tributável.
    nota[0].origem = "cEANTrib".into();
    nota[0].tipo = "tributavel".into();
    assert_eq!(produtos::registrar_gtins_xml(&b.conn, id, &nota).unwrap(), 1);
    todos_trocam(&mut caixas);
    for x in &caixas {
        let ficha = produtos::ficha(&x.conn, id).unwrap();
        assert_eq!(ficha.gtins.len(), 1);
        assert_eq!(ficha.gtins[0].gtin, "PRINCIPAL");
        assert!(crate::busca::pelo_codigo_exato(&x.conn, &nota[0].gtin).unwrap().is_empty());
    }
    assert!(lista.len() > 1 && lista.iter().all(|a| a.marca.total as usize == lista.len()));
}

/// Todos trocam com todos, até ninguém ter novidade.
pub(super) fn todos_trocam(caixas: &mut [Banco]) {
    for _ in 0..8 {
        let mut novas = 0;
        for i in 0..caixas.len() {
            for j in (0..caixas.len()).filter(|&j| j != i) {
                let lista = registro(&caixas[i], 0);
                let origem = caixas[i].dispositivo.clone();
                for l in lista.chunks(LOTE as usize) {
                    novas += aplicar_de(&mut caixas[j].conn, l, &origem, None).unwrap().novas;
                }
            }
        }
        if novas == 0 {
            return;
        }
    }
    panic!("os caixas não pararam de trocar");
}

/// Uma mudança como a dos comandos: numa transação, numerada antes do COMMIT. Devolve o que os outros vão receber.
pub(super) fn mudanca(b: &mut Banco, f: impl FnOnce(&Connection)) -> Vec<Alteracao> {
    let antes = seq_maxima(&b.conn).unwrap();
    let tx = b.conn.transaction().unwrap();
    f(&tx);
    crate::dados::operacao_inteira::numerar(&tx).unwrap();
    tx.commit().unwrap();
    registro(b, antes)
}

/// Muda o lucro sugerido da Revenda e os preços de quem acompanha (R$ 10,00 de custo com 100% = R$ 20,00).
pub(super) fn aplicar_a_tabela(b: &mut Banco, u: &str, lucro: i64) -> Vec<Alteracao> {
    let d = b.dispositivo.clone();
    mudanca(b, |c| {
        c.execute("UPDATE tabela_preco SET lucro_padrao = ?2 WHERE numero = ?1", params![REVENDA, lucro]).unwrap();
        Plano::reaplicar(c, REVENDA, false).unwrap().gravar(c, &d, u, Instant::now(), precos::PRAZO).unwrap();
    })
}

/// A pessoa digita o preço da Revenda na ficha: as cinco linhas ficam protegidas.
pub(super) fn digitar(b: &mut Banco, p: &str, preco: i64) -> Vec<Alteracao> {
    mudanca(b, |c| {
        c.execute(
            "INSERT INTO produto_preco (produto_id, tabela, preco, protegido)
             SELECT ?1, numero, CASE numero WHEN ?2 THEN ?3 END, 1 FROM tabela_preco WHERE 1 = 1
             ON CONFLICT (produto_id, tabela) DO UPDATE SET preco = COALESCE(excluded.preco, preco), protegido = 1",
            params![p, REVENDA, preco],
        )
        .unwrap();
    })
}

/// A peça volta a acompanhar as tabelas.
pub(super) fn religar(b: &mut Banco, u: &str, p: &str) -> Vec<Alteracao> {
    let d = b.dispositivo.clone();
    mudanca(b, |c| {
        Plano::acompanhar(c, p).unwrap().gravar(c, &d, u, Instant::now(), precos::PRAZO).unwrap();
    })
}

pub(super) fn um<T: rusqlite::types::FromSql>(b: &Banco, sql: &str) -> T {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// O preço da Revenda e a marca de cada peça, na ordem do código.
pub(super) fn revenda(b: &Banco) -> Vec<(i64, bool)> {
    let mut c = b
        .conn
        .prepare(
            "SELECT COALESCE(x.preco, 0), x.protegido FROM produto_preco x JOIN produto p ON p.id = x.produto_id
              WHERE x.tabela = ?1 ORDER BY p.nome",
        )
        .unwrap();
    let l = c.query_map([REVENDA], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    l.collect::<Result<_, _>>().unwrap()
}

/// As tabelas de preço e todos os preços, para comparar dois caixas.
pub(super) fn retrato(b: &Banco) -> String {
    um(
        b,
        "SELECT (SELECT json_group_array(json_array(numero, lucro_padrao, lucro_servico)) FROM (SELECT * FROM tabela_preco ORDER BY numero))
             || (SELECT json_group_array(json_array(produto_id, tabela, preco, lucro, protegido, geracao))
                   FROM (SELECT * FROM produto_preco ORDER BY produto_id, tabela))",
    )
}

pub(super) fn no_registro(b: &Banco, a: &Alteracao) -> bool {
    super::aplicacao::ja_vista(&b.conn, &a.id).unwrap()
}

pub(super) fn estados(b: &Banco) -> (i64, i64) {
    (
        um(b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'esperando'"),
        um(b, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'pendente'"),
    )
}

fn permutacoes(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut todas = Vec::new();
    for menor in permutacoes(n - 1) {
        for i in 0..n {
            let mut p = menor.clone();
            p.insert(i, n - 1);
            todas.push(p);
        }
    }
    todas
}

/// Um lote com a numeração do outro caixa avançando junto, como na rede.
pub(super) fn lote_com_cursor(b: &mut Banco, origem: &str, lista: &[Alteracao]) -> Aplicacao {
    b.conn
        .execute("INSERT INTO sync_par (dispositivo, nome) VALUES (?1, 'Outro') ON CONFLICT DO NOTHING", [origem])
        .unwrap();
    let de: i64 =
        b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = ?1", [origem], |l| l.get(0)).unwrap();
    let ultima = lista.iter().max_by_key(|a| a.seq).unwrap();
    aplicar_de(
        &mut b.conn,
        lista,
        origem,
        Some(AvancoCursor { dispositivo: origem, de, para: ultima.seq, marca: &ultima.id, geracao: "g" }),
    )
    .unwrap()
}

/// O preço só muda quando a mudança chegou toda: uma parte de cada vez, em todas as ordens de chegada, cada uma repetida.
/// Antes da última, nada muda e nada vai para o registro (é o que um terceiro caixa recebe); depois, tudo de uma vez.
#[test]
pub(super) fn a_mudanca_so_entra_inteira_em_qualquer_ordem_de_chegada() {
    let (mut a, u, _) = loja(1);
    let base = outro_caixa(&a);
    assert_eq!(revenda(&base), [(1800, false)]);
    let antes = retrato(&base);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    assert_eq!(partes.len(), 4, "a tabela, a peça e o histórico das duas: {partes:?}");
    for (i, p) in partes.iter().enumerate() {
        assert_eq!((p.marca.posicao, p.marca.total), (i as i64 + 1, 4));
    }
    assert_eq!(revenda(&a), [(2000, false)]);
    for ordem in permutacoes(4) {
        let mut c = outro_caixa(&base);
        assert_eq!(retrato(&c), antes);
        for (n, &i) in ordem.iter().enumerate() {
            for _ in 0..2 {
                aplicar_de(&mut c.conn, std::slice::from_ref(&partes[i]), &a.dispositivo, None).unwrap();
            }
            if n < 3 {
                assert_eq!(retrato(&c), antes, "{ordem:?}: mudou com {} de 4 partes", n + 1);
                assert!(
                    !partes.iter().any(|p| no_registro(&c, p)),
                    "{ordem:?}: um terceiro caixa receberia só uma parte"
                );
                assert_eq!(estados(&c), (n as i64 + 1, 0), "{ordem:?}");
            }
        }
        assert_eq!(retrato(&c), retrato(&a), "{ordem:?}");
        assert_eq!(estados(&c), (0, 0), "{ordem:?}: a espera acabou");
        assert_eq!(conflitos_abertos(&c.conn).unwrap(), 0);
        // O repasse conserva a posição, o total, o número da operação e o conteúdo.
        let repassadas: Vec<String> = registro(&c, 0)
            .iter()
            .filter(|x| x.marca.total > 0 && x.operacao_id == partes[0].operacao_id)
            .map(|x| json!([x.id, x.marca, x.operacao_id, x.dados, x.ordem, x.base]).to_string())
            .collect();
        let feitas: Vec<String> = partes
            .iter()
            .map(|x| json!([x.id, x.marca, x.operacao_id, x.dados, x.ordem, x.base]).to_string())
            .collect();
        assert_eq!(repassadas, feitas, "{ordem:?}");
    }
}

/// A rede cai no meio da mudança e o computador reinicia: os preços continuam os de antes, a numeração do outro caixa já
/// andou (nada é pedido de novo) e o que chegou está guardado. O resto pode vir de um terceiro caixa.
#[test]
pub(super) fn queda_no_meio_reinicio_e_o_resto_por_um_terceiro_caixa() {
    let (mut a, u, _) = loja(3);
    let caminho = std::env::temp_dir().join(format!("precos-na-troca-{}.db", tempo::novo_id()));
    let mut c = Banco::abrir(&caminho).unwrap();
    levar(&a, &mut c);
    let antes = revenda(&c);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    let (chegou, falta) = partes.split_at(2);
    let r = lote_com_cursor(&mut c, &a.dispositivo, chegou);
    assert_eq!((r.novas, r.pendentes, r.avancou), (0, 0, true));
    drop(c);

    let mut c = Banco::abrir(&caminho).unwrap();
    assert_eq!(um::<i64>(&c, "SELECT cursor FROM sync_par"), chegou[1].seq, "a numeração valeu junto com a espera");
    assert_eq!((revenda(&c), estados(&c)), (antes.clone(), (2, 0)));
    // A espera não é defeito: não vai para a lista do gerente nem para os avisos, mas a troca não está em dia.
    assert!(pendencias_da_troca(&c.conn).unwrap().is_empty());
    assert_eq!(super::espera::esperando(&c.conn, Some(&a.dispositivo)).unwrap(), 1);
    assert_eq!(resumo_agora(&c.conn, &a.dispositivo).unwrap()["pendencias"], 1);
    confirmar_versao_dos_pares(&c);
    assert_eq!(caixas_conhecidos(&c.conn).unwrap()[0].texto, TEXTO_MUDANCA_CHEGANDO);
    // Um quarto caixa que receba deste não fica com a metade.
    let mut d = outro_caixa(&c);
    assert_eq!(revenda(&d), antes);
    assert!(!partes.iter().any(|p| no_registro(&d, p)));

    // O terceiro caixa recebeu tudo do primeiro e entrega o que falta.
    let mut b = outro_caixa(&a);
    let repassadas = registro(&b, 0);
    let resto: Vec<Alteracao> = repassadas.into_iter().filter(|x| falta.iter().any(|f| f.id == x.id)).collect();
    assert_eq!(resto.len(), falta.len());
    lote_com_cursor(&mut c, &b.dispositivo, &resto);
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
    assert_eq!(resumo_agora(&c.conn, &a.dispositivo).unwrap()["pendencias"], 0);
    // E o caixa que caiu agora repassa a mudança inteira.
    levar(&c, &mut d);
    levar(&d, &mut b);
    assert_eq!((retrato(&d), retrato(&b)), (retrato(&a), retrato(&a)));
    drop(c);
    for fim in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{fim}", caminho.display()));
    }
}

/// O caixa que estava mandando voltou de um backup e pode não ter mais a mudança: o que já chegou dela continua guardado,
/// mas a troca com ele não fica à espera do que ele não tem. Se ele ou outro caixa ainda a tiver, ela entra inteira.
#[test]
pub(super) fn a_espera_de_um_caixa_que_voltou_do_backup_nao_segura_a_troca() {
    let (mut a, u, _) = loja(1);
    let mut c = outro_caixa(&a);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    lote_com_cursor(&mut c, &a.dispositivo, &partes[..2]);
    let daqui = a.dispositivo.clone();
    let espera = |c: &Banco| {
        (super::espera::esperando(&c.conn, Some(&daqui)).unwrap(), super::espera::esperando(&c.conn, None).unwrap())
    };
    assert_eq!(espera(&c), (1, 1));
    super::grupo::recomecou(&c.conn, &a.dispositivo).unwrap();
    assert_eq!((espera(&c), estados(&c)), ((0, 0), (2, 0)));
    aplicar_de(&mut c.conn, &partes, "outro", None).unwrap();
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));

    // O caixa que saiu da loja também não: ele não vai mandar o resto.
    let partes = aplicar_a_tabela(&mut a, &u, 9_000);
    lote_com_cursor(&mut c, &a.dispositivo, &partes[..2]);
    assert_eq!(espera(&c), (1, 1));
    config::gravar(&c.conn, &format!("{PREFIXO_RETIRADO}{}", a.dispositivo), "{}").unwrap();
    assert_eq!(espera(&c), (1, 0));
}

/// Uma parte que não pode entrar, no meio: nenhuma entra, o resto do lote segue, e a mudança fica guardada inteira, como
/// uma pendência só (na lista, na conta e no aviso). É arquivada inteira, também o que ainda chegar dela.
#[test]
pub(super) fn membro_invalido_no_meio_guarda_a_mudanca_toda() {
    let (mut a, u, _) = loja(3);
    let base = outro_caixa(&a);
    let antes = revenda(&base);
    let mut partes = aplicar_a_tabela(&mut a, &u, 10_000);
    let inteiras = partes.clone();
    let (n, meio) = (partes.len(), partes.iter().rposition(|x| x.tabela == "produto_preco").unwrap());
    assert!(meio > 1 && meio + 1 < n);
    let todas = (0, n as i64);
    config::gravar(&a.conn, "loja_nome", "Loja Nova").unwrap();
    let solta = registro(&a, partes.last().unwrap().seq).pop().unwrap();
    assert_eq!(solta.marca.total, 0);
    // (1) O conteúdo não é um registro; (2) uma regra do banco recusa a linha.
    for estragar in ["[]", "regra"] {
        partes.clone_from(&inteiras);
        partes[meio].dados = Some(if estragar == "regra" {
            let mut v: Value = serde_json::from_str(inteiras[meio].dados.as_deref().unwrap()).unwrap();
            v["protegido"] = json!(7);
            v.to_string()
        } else {
            estragar.to_string()
        });
        let mut c = outro_caixa(&base);
        let mut lote = partes.clone();
        lote.push(solta.clone());
        let r = lote_com_cursor(&mut c, &a.dispositivo, &lote);
        assert_eq!((r.novas, r.pendentes, r.suspenso), (1, 1, false), "{estragar}: só a solta entrou");
        assert_eq!((revenda(&c), estados(&c)), (antes.clone(), todas), "{estragar}");
        assert!(no_registro(&c, &solta) && !partes.iter().any(|p| no_registro(&c, p)), "{estragar}");
        let sugerido: i64 = um(&c, "SELECT lucro_padrao FROM tabela_preco WHERE numero = 2");
        assert_ne!(sugerido, 10_000, "{estragar}: nem a regra da tabela");
        let lista = pendencias_da_troca(&c.conn).unwrap();
        assert_eq!(lista.len(), 1, "{estragar}: {lista:?}");
        assert_eq!(
            (lista[0].alteracao_id.as_str(), lista[0].o_que.as_str()),
            (partes[meio].id.as_str(), "Mudança de preços")
        );
        assert!(lista[0].pode_arquivar);
        let aviso = crate::avisos::do_dia(&c.conn).unwrap().into_iter().find(|a| a.id == "pendencias").unwrap();
        assert_eq!(aviso.alvo, format!("pendencia:{}", partes[meio].id));
        // Tentar de novo com o mesmo defeito não muda nada; ela continua sendo uma pendência só.
        assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 0);
        assert_eq!((revenda(&c), estados(&c)), (antes.clone(), todas), "{estragar}");
        assert_eq!(pendencias_da_troca(&c.conn).unwrap()[0].alteracao_id, partes[meio].id);

        // Com a parte certa (chegou de novo de um caixa que a tem inteira, por exemplo), entram todas juntas.
        c.conn
            .execute(
                "UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1",
                params![partes[meio].id, inteiras[meio].dados],
            )
            .unwrap();
        assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 1, "{estragar}: uma mudança");
        assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)), "{estragar}");
        assert_eq!(historico_da_troca(&c.conn, 10).unwrap().encerradas.len(), 1);

        // Arquivada: a mudança toda, e a parte que ainda chegar também.
        let mut c = outro_caixa(&base);
        lote_com_cursor(&mut c, &a.dispositivo, &partes[..n - 1]);
        assert_eq!(estados(&c), (n as i64 - 1, 0));
        let mut errada = partes[n - 1].clone();
        errada.marca.posicao = 99;
        lote_com_cursor(&mut c, &a.dispositivo, std::slice::from_ref(&errada));
        assert_eq!(estados(&c), todas, "{estragar}: numeração que não fecha guarda tudo");
        arquivar_pendencia(&c.conn, &partes[0].id, "não vale mais", &u).unwrap();
        assert_eq!(estados(&c), (0, 0), "{estragar}");
        assert_eq!(um::<i64>(&c, "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'arquivada_manual'"), n as i64);
        assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 0);
        assert_eq!(revenda(&c), antes, "{estragar}");
    }
}

/// Uma parte que chega depois de a mudança ser arquivada segue o mesmo caminho: não fica esperando para sempre.
#[test]
pub(super) fn o_resto_de_uma_mudanca_arquivada_tambem_fica_arquivado() {
    let (mut a, u, _) = loja(2);
    let mut c = outro_caixa(&a);
    let mut partes = aplicar_a_tabela(&mut a, &u, 10_000);
    let certa = partes[1].clone();
    partes[1].marca.total = 7;
    lote_com_cursor(&mut c, &a.dispositivo, &partes[..2]);
    assert_eq!(estados(&c), (0, 2), "o total de uma não é o das outras");
    arquivar_pendencia(&c.conn, &certa.id, "duplicada", &u).unwrap();
    lote_com_cursor(&mut c, &a.dispositivo, &partes[2..]);
    assert_eq!(estados(&c), (0, 0));
    assert_eq!(super::espera::esperando(&c.conn, None).unwrap(), 0);
}

/// A mudança que depende de uma alteração pendente espera por ela inteira, e entra inteira depois.
#[test]
pub(super) fn dependencia_pendente_segura_a_mudanca_toda() {
    let (mut a, _, _) = loja(1);
    let mut c = outro_caixa(&a);
    let antes = retrato(&c);
    let d = a.dispositivo.clone();
    // Uma peça nova, numerada como a ficha faz; a categoria dela, de antes, chega estragada.
    let u: String = um(&a, "SELECT id FROM usuario");
    let mut nova = String::new();
    let partes = mudanca(&mut a, |conn| {
        let mut f = produtos::ficha_nova(conn).unwrap();
        f.nome = "Filtro".into();
        f.custo = "10,00".into();
        f.precos[0].preco = "30,00".into();
        nova = produtos::salvar(conn, &d, &u, &f).unwrap();
    });
    assert!(partes.len() > 5, "{partes:?}");
    // Outra versão da peça, de antes, está pendente (estragada).
    let peca = partes.iter().find(|x| x.tabela == "produto").unwrap();
    let mut ruim = Alteracao { id: "ruim".into(), marca: Marca::default(), operacao_id: None, ..peca.clone() };
    ruim.dados = Some("{}".into());
    ruim.seq = 1;
    lote_com_cursor(&mut c, &d, std::slice::from_ref(&ruim));
    let r = lote_com_cursor(&mut c, &d, &partes);
    assert_eq!((r.novas, r.pendentes), (0, 1));
    assert_eq!((retrato(&c), estados(&c)), (antes.clone(), (0, partes.len() as i64 + 1)));
    assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 0, "a de que ela depende continua estragada");
    assert_eq!(retrato(&c), antes);
    c.conn.execute("UPDATE sync_pendencia SET dados = ?1 WHERE alteracao_id = 'ruim'", [&peca.dados]).unwrap();
    assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 2);
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
}

/// Um lote desfeito por outra alteração: a mudança que veio nele não se perde nem entra pela metade.
#[test]
pub(super) fn lote_desfeito_por_outra_alteracao_nao_perde_a_mudanca() {
    let (mut a, u, _) = loja(3);
    let mut c = outro_caixa(&a);
    let antes = revenda(&c);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    let mut recusada = partes[1].clone();
    recusada.id = "recusada".into();
    recusada.marca = Marca::default();
    recusada.operacao_id = None;
    // A validação já isola preços inválidos antes da escrita. Force uma recusa
    // na própria escrita para continuar a testar a reversão da transação.
    c.conn
        .execute_batch(
            "CREATE TEMP TRIGGER recusar_avulsa BEFORE INSERT ON produto_preco WHEN NEW.preco = 1987
             BEGIN SELECT RAISE(ABORT, 'recusa simulada'); END;",
        )
        .unwrap();
    let mut v: Value = serde_json::from_str(recusada.dados.as_deref().unwrap()).unwrap();
    v["preco"] = json!(1987);
    recusada.dados = Some(v.to_string());
    // As duas primeiras partes num lote; o resto junto com a recusada.
    lote_com_cursor(&mut c, &a.dispositivo, &partes[..2]);
    let mut lote = partes[2..].to_vec();
    lote.insert(1, Alteracao { ordem: 99, ..recusada });
    let r = lote_com_cursor(&mut c, &a.dispositivo, &lote);
    assert!(r.suspenso && r.avancou);
    assert_eq!(
        um::<String>(&c, "SELECT detalhe FROM sync_pendencia WHERE alteracao_id = 'recusada'"),
        TEXTO_LOTE_RECUSADO
    );
    assert_eq!(
        (revenda(&c), estados(&c)),
        (antes.clone(), (0, partes.len() as i64 + 1)),
        "a mudança completa espera a vez, inteira"
    );
    assert_eq!(pendencias_da_troca(&c.conn).unwrap().len(), 2);
    // O gerente arquiva a estragada, e a mudança entra inteira sozinha.
    arquivar_pendencia(&c.conn, "recusada", "estragada", &u).unwrap();
    assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 1);
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
}

/// Uma mudança maior do que o limite de pendências: a espera não conta nele, e uma mudança com defeito conta como uma.
#[test]
fn a_mudanca_grande_nao_para_a_troca_pelo_limite_de_pendencias() {
    let (mut a, u, ids) = loja(1);
    let n = PENDENCIAS_MAXIMAS + 50;
    mudanca(&mut a, |c| {
        c.execute(
            "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?2)
             INSERT INTO categoria (id, tipo, nome, atualizado_em)
             SELECT 'cat-' || i, 'despesa', 'Categoria ' || i, '2026' FROM k WHERE ?1 <> ''",
            params![ids[0], n],
        )
        .unwrap();
    });
    let mut c = outro_caixa(&a);
    let antes = revenda(&c);
    let mut partes = mudanca(&mut a, |c| {
        c.execute("UPDATE categoria SET nome = nome || ' nova' WHERE nome LIKE 'Categoria %'", []).unwrap();
        c.execute("UPDATE tabela_preco SET lucro_padrao = 10000 WHERE numero = 2", []).unwrap();
        Plano::reaplicar(c, REVENDA, false).unwrap().gravar(c, "d", &u, Instant::now(), precos::PRAZO).unwrap();
    });
    assert_eq!(partes.len() as i64, n + 4);
    let certa = partes[700].dados.clone();
    partes[700].dados = Some("[]".into());
    for (i, l) in partes.chunks(LOTE as usize).enumerate() {
        let r = lote_com_cursor(&mut c, &a.dispositivo, l);
        assert!(r.avancou, "lote {i}");
        assert_eq!(revenda(&c), antes, "lote {i}");
    }
    assert_eq!(pendencias_da_troca(&c.conn).unwrap().len(), 1);
    // Mesmo guardada, ela não segura as outras alterações deste caixa.
    config::gravar(&a.conn, "loja_nome", "Loja Nova").unwrap();
    let solta = registro(&a, partes.last().unwrap().seq);
    assert_eq!(lote_com_cursor(&mut c, &a.dispositivo, &solta).novas, 1);
    // Nem ocupa o lugar de outra alteração com defeito: a mudança inteira conta como uma só.
    a.conn.execute("UPDATE categoria SET nome = 'Outra' WHERE id = 'cat-1'", []).unwrap();
    let mut outra = registro(&a, solta.last().unwrap().seq);
    let certa_da_outra = outra[0].dados.replace("[]".into());
    assert!(lote_com_cursor(&mut c, &a.dispositivo, &outra).avancou);
    assert_eq!(pendencias_da_troca(&c.conn).unwrap().len(), 2);
    for (parte, dados) in [(&partes[700], &certa), (&outra[0], &certa_da_outra)] {
        c.conn
            .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", params![parte.id, dados])
            .unwrap();
    }
    assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 2);
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
}

/// Guardar cada parte de uma mudança grande custa o mesmo que guardar a primeira, e receber de novo a que já entrou (o
/// terceiro caixa também a manda) não a confere toda a cada lote: o dobro das partes dá o dobro do trabalho do banco
/// (contado em instruções, que não dependem da pressa do computador), e não quatro vezes mais.
#[test]
fn a_mudanca_grande_custa_o_mesmo_por_parte() {
    let trabalho = |partes: i64| {
        let (mut a, _, ids) = loja(1);
        let mut c = outro_caixa(&a);
        let lista = mudanca(&mut a, |c| {
            c.execute(
                "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?1)
                 INSERT INTO categoria (id, tipo, nome, atualizado_em)
                 SELECT 'cat-' || i, 'despesa', 'Categoria ' || i, '2026' FROM k",
                [partes],
            )
            .unwrap();
            c.execute("UPDATE produto_preco SET preco = 1500 WHERE produto_id = ?1 AND tabela = 2", [&ids[0]]).unwrap();
        });
        let (ultima, resto) = lista.split_last().unwrap();
        assert_eq!(ultima.marca.total, partes + 1);
        let da_espera = instrucoes(&mut c, |c| {
            for l in resto.chunks(200) {
                assert!(lote_com_cursor(c, &a.dispositivo, l).avancou);
            }
        });
        assert_eq!(estados(&c), (partes, 0));
        lote_com_cursor(&mut c, &a.dispositivo, std::slice::from_ref(ultima));
        assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
        let do_reenvio = instrucoes(&mut c, |c| {
            for l in lista.chunks(200) {
                assert_eq!(lote_com_cursor(c, "terceiro", l).novas, 0);
            }
        });
        [da_espera, do_reenvio]
    };
    let (menor, maior) = (trabalho(600), trabalho(1200));
    for (n, m) in menor.iter().zip(&maior) {
        assert!(m * 10 < n * 25, "[espera, reenvio] com 600 partes: {menor:?}; com 1200: {maior:?}");
    }
}

/// Quantas instruções o banco executou, em centenas.
pub(super) fn instrucoes(b: &mut Banco, f: impl FnOnce(&mut Banco)) -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    let contadas = std::sync::Arc::new(AtomicU64::new(0));
    let conta = contadas.clone();
    let contar = move || {
        conta.fetch_add(1, Ordering::Relaxed);
        false
    };
    b.conn.progress_handler(100, Some(contar)).unwrap();
    f(b);
    b.conn.progress_handler(0, None::<fn() -> bool>).unwrap();
    contadas.load(Ordering::Relaxed)
}

/// O caso do projeto: um caixa protege a Revenda em R$ 15,00 e outro, sem rede, calcula R$ 20,00 pela tabela (e mexe
/// nela mais vezes). Os três ficam com R$ 15,00, em qualquer ordem. Depois a peça volta a acompanhar, e a religação vence
/// a proteção antiga também no caixa que a recebe antes dela.
#[test]
fn a_protegida_vence_a_tabela_e_religar_vence_a_protecao_em_qualquer_ordem() {
    let (mut a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let base = outro_caixa(&a);
    let protecao = digitar(&mut a, &ids[0], 1500);
    assert_eq!(protecao.len(), 5, "as cinco linhas, numa mudança: {protecao:?}");
    let mut tabela = aplicar_a_tabela(&mut b, &u, 9_000);
    tabela.extend(aplicar_a_tabela(&mut b, &u, 10_000));
    assert!(
        tabela.iter().any(|x| x.tabela == "produto_preco" && x.ordem > protecao[0].ordem),
        "a da tabela tem ordem maior"
    );
    let chave = json!([ids[0], REVENDA]).to_string();
    for (primeira, segunda) in [(&protecao, &tabela), (&tabela, &protecao)] {
        let mut c = outro_caixa(&base);
        for lote in [primeira, segunda] {
            aplicar_de(&mut c.conn, lote, "x", None).unwrap();
        }
        assert_eq!(revenda(&c), [(1500, true)]);
        // A edição seguinte parte da que vale, que aqui não é a de maior ordem: não é outra disputa em lugar nenhum.
        let editada = digitar(&mut c, &ids[0], 1700).into_iter().find(|x| x.chave == chave).unwrap();
        let da_protecao = protecao.iter().find(|x| x.chave == chave).unwrap();
        assert_eq!(editada.base.as_ref(), Some(&da_protecao.id));
        let mut quem_protegeu = outro_caixa(&a);
        aplicar_de(&mut quem_protegeu.conn, &[editada], "x", None).unwrap();
        assert_eq!((revenda(&quem_protegeu), conflitos_abertos(&quem_protegeu.conn).unwrap()), (vec![(1700, true)], 0));
    }

    // O gerente religa num quarto caixa, que já viu a proteção.
    let mut d = outro_caixa(&base);
    for lote in [&protecao, &tabela] {
        aplicar_de(&mut d.conn, lote, "x", None).unwrap();
    }
    let religada = religar(&mut d, &u, &ids[0]);
    assert_eq!(revenda(&d), [(2000, false)]);
    let mudancas = [&protecao, &tabela, &religada];
    let mut retratos = std::collections::BTreeSet::new();
    for ordem in permutacoes(3) {
        let mut c = outro_caixa(&base);
        for &i in &ordem {
            aplicar_de(&mut c.conn, mudancas[i], "x", None).unwrap();
            // Reenvio: conserva o número e a geração, e nada muda.
            assert_eq!(aplicar_de(&mut c.conn, mudancas[i], "y", None).unwrap().novas, 0);
        }
        assert_eq!(revenda(&c), [(2000, false)], "{ordem:?}");
        retratos.insert(retrato(&c));
    }
    assert_eq!(retratos.len(), 1, "o mesmo resultado em qualquer ordem");

    let mut caixas = [a, b, d];
    todos_trocam(&mut caixas);
    for c in &caixas {
        assert_eq!(retrato(c), *retratos.first().unwrap());
    }
    // Uma edição feita depois de ver a religação parte dela, conserva a geração e vale para todos, sem outra disputa.
    let valia = versao_atual(&caixas[0].conn, "produto_preco", &chave).unwrap().unwrap();
    assert_eq!(valia.precedencia, 2);
    let disputas = conflitos_abertos(&caixas[0].conn).unwrap();
    let editada = digitar(&mut caixas[0], &ids[0], 1700).into_iter().find(|x| x.chave == chave).unwrap();
    assert_eq!(editada.base.as_deref(), Some(valia.id.as_str()));
    todos_trocam(&mut caixas);
    for c in &caixas {
        assert_eq!(revenda(c), [(1700, true)]);
        assert_eq!(um::<i64>(c, "SELECT MAX(geracao) FROM produto_preco"), 1);
        assert!(conflitos_abertos(&c.conn).unwrap() <= disputas);
    }
}

/// Os três caixas mexem no mesmo preço sem rede (proteger, tabela, religar) e trocam por caminhos diferentes, também em
/// pedaços: acabam iguais, sem nada esperando.
#[test]
fn tres_caixas_sem_rede_terminam_iguais_por_qualquer_caminho() {
    let mut finais = std::collections::BTreeSet::new();
    let (mut a, u, ids) = loja(2);
    digitar(&mut a, &ids[0], 1200);
    let base = outro_caixa(&a);
    let mut b = outro_caixa(&base);
    let mut c0 = outro_caixa(&base);
    let feitas = [
        (a.dispositivo.clone(), digitar(&mut a, &ids[1], 1500)),
        (b.dispositivo.clone(), religar(&mut b, &u, &ids[0])),
        (c0.dispositivo.clone(), aplicar_a_tabela(&mut c0, &u, 10_000)),
    ];
    for ordem in permutacoes(3) {
        for pedaco in [1, 2, 200] {
            let mut x = outro_caixa(&base);
            // Um pedaço de cada caixa por vez: as três mudanças chegam misturadas.
            let mut filas: Vec<_> = ordem.iter().map(|&i| (&feitas[i].0, feitas[i].1.chunks(pedaco))).collect();
            loop {
                let mut andou = false;
                for (origem, fila) in filas.iter_mut() {
                    if let Some(l) = fila.next() {
                        aplicar_de(&mut x.conn, l, origem, None).unwrap();
                        andou = true;
                    }
                }
                if !andou {
                    break;
                }
            }
            assert_eq!(estados(&x), (0, 0), "{ordem:?} de {pedaco} em {pedaco}");
            finais.insert(retrato(&x));
        }
    }
    let mut caixas = [a, b, c0];
    todos_trocam(&mut caixas);
    finais.extend(caixas.iter().map(retrato));
    assert_eq!(finais.len(), 1, "{finais:#?}");
    // A religada (R$ 18,00, da tabela que o caixa dela via) e a protegida; a tabela nova não passa por cima de nenhuma.
    assert_eq!(revenda(&caixas[0]), [(1800, false), (1500, true)]);
    // Quem mexeu sem ver o outro: o gerente vê a diferença nos três, a mesma.
    let abertas: Vec<Vec<(String, String)>> = caixas
        .iter()
        .map(|x| {
            let mut c = x
                .conn
                .prepare("SELECT chave, perdeu FROM sync_conflito WHERE resolvido_em IS NULL ORDER BY chave, perdeu")
                .unwrap();
            let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
            l.collect::<Result<_, _>>().unwrap()
        })
        .collect();
    assert_eq!(abertas[0], abertas[1]);
    assert_eq!(abertas[1], abertas[2]);
}

/// A exclusão de uma linha de preço herda a geração e a proteção dela: não volta pela tabela aplicada em outro caixa.
#[test]
fn a_exclusao_herda_a_protecao_da_linha() {
    let (mut a, u, ids) = loja(1);
    digitar(&mut a, &ids[0], 1500);
    let mut b = outro_caixa(&a);
    religar(&mut b, &u, &ids[0]);
    digitar(&mut b, &ids[0], 1600);
    let a = outro_caixa(&b);
    let desde = seq_maxima(&a.conn).unwrap();
    a.conn.execute("DELETE FROM produto_preco WHERE tabela = 2", []).unwrap();
    let apagou = registro(&a, desde);
    assert_eq!((apagou.len(), apagou[0].operacao.as_str(), apagou[0].marca.precedencia), (1, "apagar", 3));
}

/// Religar conta a partir da maior geração que o caixa conhece, também a de uma versão que perdeu ou foi apagada.
#[test]
fn religar_fica_acima_da_maior_geracao_conhecida() {
    let (mut a, u, ids) = loja(1);
    digitar(&mut a, &ids[0], 1500);
    let mut outra = registro(&a, 0).into_iter().rfind(|x| x.tabela == "produto_preco").unwrap();
    outra.id = "de-longe".into();
    outra.ordem += 1;
    outra.marca = Marca { precedencia: 9, ..Marca::default() };
    outra.operacao = "apagar".into();
    outra.dados = None;
    aplicar_de(&mut a.conn, &[outra], "longe", None).unwrap();
    assert_eq!(um::<i64>(&a, "SELECT MAX(geracao) FROM produto_preco"), 0);
    religar(&mut a, &u, &ids[0]);
    assert_eq!(
        um::<i64>(&a, "SELECT MIN(geracao) FROM produto_preco"),
        5,
        "acima da geração 4, que já não está na tabela"
    );
}

/// "Usar a outra" no preço: tirar a proteção pela Diferenças entre caixas avança a geração da linha, e a proteção de
/// antes, que ainda chegue de outro caixa, não volta a valer.
#[test]
fn usar_a_outra_avanca_a_geracao_quando_tira_a_protecao() {
    let (mut a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let mut longe = outro_caixa(&a);
    digitar(&mut a, &ids[0], 1500);
    // Um terceiro caixa, sem rede, protege com outro preço; chega só no fim.
    let atrasada = digitar(&mut longe, &ids[0], 1300);
    aplicar_a_tabela(&mut b, &u, 10_000);
    let mut caixas = [a, b];
    todos_trocam(&mut caixas);
    let k = conflitos(&caixas[0].conn).unwrap();
    let da_revenda =
        k.iter().find(|k| k.registro_id == ids[0] || k.texto.contains("REVENDA") || k.campos.len() >= 2).unwrap();
    assert_eq!(da_revenda.o_que, "Preço da peça");
    assert!(da_revenda.texto.contains("Peça 1") && da_revenda.texto.contains("na tabela "), "{}", da_revenda.texto);
    let nomes: Vec<&str> = da_revenda.campos.iter().map(|c| c["nome"].as_str().unwrap()).collect();
    assert!(nomes.contains(&"Acompanhar tabela principal") && nomes.contains(&"Preço"), "{nomes:?}");
    assert!(!da_revenda.campos.iter().any(|c| c["campo"] == "geracao"));
    let tx = caixas[0].conn.transaction().unwrap();
    resolver_conflito(&tx, da_revenda.id, true, &u).unwrap();
    tx.commit().unwrap();
    assert_eq!(revenda(&caixas[0]), [(2000, false)]);
    assert_eq!(um::<i64>(&caixas[0], "SELECT geracao FROM produto_preco WHERE tabela = 2"), 1);
    todos_trocam(&mut caixas);
    assert_eq!(revenda(&caixas[1]), [(2000, false)], "a escolha viaja");
    for c in &mut caixas {
        aplicar_de(&mut c.conn, &atrasada, "longe", None).unwrap();
        assert_eq!(revenda(c), [(2000, false)], "a proteção de antes não volta");
        assert!(
            precos::protegida(&precos::gravados(&c.conn, &ids[0]).unwrap()),
            "as outras linhas continuam protegidas"
        );
    }
}

/// O cadastro da tabela disputado: aparecem sempre os dois lucros (vale o cadastro inteiro de um caixa), e o texto diz
/// que os preços só mudam ao reaplicar.
#[test]
fn a_disputa_da_tabela_mostra_os_dois_lucros() {
    let (mut a, _, _) = loja(1);
    let mut b = outro_caixa(&a);
    mudanca(&mut a, |c| c.execute_batch("UPDATE tabela_preco SET lucro_padrao = 9000 WHERE numero = 2").unwrap());
    mudanca(&mut b, |c| c.execute_batch("UPDATE tabela_preco SET lucro_padrao = 5000 WHERE numero = 2").unwrap());
    let precos_antes = revenda(&a);
    let mut caixas = [a, b];
    todos_trocam(&mut caixas);
    for c in &caixas {
        let k = conflitos(&c.conn).unwrap();
        assert_eq!(k.len(), 1);
        let nomes: Vec<&str> = k[0].campos.iter().map(|c| c["nome"].as_str().unwrap()).collect();
        assert_eq!(nomes, ["Lucro peça", "Lucro serviço"], "{:?}", k[0].campos);
        assert!(k[0].texto.contains(TEXTO_REAPLICAR_DEPOIS) && k[0].pode_usar, "{}", k[0].texto);
        assert_eq!(revenda(c), precos_antes, "receber a tabela não recalcula os preços");
    }
}

/// A limpeza do registro conserva o conteúdo das partes de uma mudança e usa a mesma ordem das versões: a que vale nunca
/// é a esvaziada, mesmo que outra tenha a ordem maior.
#[test]
pub(super) fn a_limpeza_conserva_as_partes_e_a_versao_que_vale() {
    let (a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    // Fora de uma mudança numerada: só a ordem das versões decide o que pode ser esvaziado.
    a.conn.execute("UPDATE produto_preco SET preco = 1500, protegido = 1 WHERE tabela = 2", []).unwrap();
    for preco in [1800, 1900] {
        b.conn.execute("UPDATE produto_preco SET preco = ?1 WHERE tabela = 2", [preco]).unwrap();
    }
    let partes = aplicar_a_tabela(&mut b, &u, 10_000);
    let mut caixas = [a, b];
    todos_trocam(&mut caixas);
    for c in &mut caixas {
        c.conn.execute("UPDATE sync_conflito SET resolvido_em = ?1", [tempo::agora()]).unwrap();
        c.conn.execute("UPDATE alteracao SET quando = '2020-01-01T00:00:00.000Z'", []).unwrap();
        compactar(&c.conn).unwrap();
        let vale: Option<String> = c
            .conn
            .query_row(
                "SELECT json_extract(dados, '$.preco') FROM alteracao WHERE tabela = 'produto_preco' AND compactada = 0
                  AND chave = json_array(?1, 2) ORDER BY precedencia DESC, ordem DESC, id DESC LIMIT 1",
                [&ids[0]],
                |l| l.get::<_, Option<i64>>(0).map(|v| v.map(|v| v.to_string())),
            )
            .unwrap();
        assert_eq!(vale.as_deref(), Some("1500"));
        assert!(um::<i64>(c, "SELECT COUNT(*) FROM alteracao WHERE compactada = 1") > 0, "houve o que esvaziar");
        for p in &partes {
            let inteira: bool = c
                .conn
                .query_row("SELECT dados IS NOT NULL AND compactada = 0 FROM alteracao WHERE id = ?1", [&p.id], |l| {
                    l.get(0)
                })
                .unwrap();
            assert!(inteira, "a parte {} foi esvaziada", p.marca.posicao);
        }
        // Um caixa que entra depois da limpeza fica igual.
        assert_eq!(retrato(&outro_caixa(c)), retrato(c));
    }
}

/// Os comandos de verdade numeram: a ficha que protege, a tabela com o lucro trocado, reaplicar e religar. E o que não é
/// de preço não vira mudança inteira.
#[test]
fn os_comandos_numeram_a_mudanca_antes_de_confirmar() {
    const SENHA: &str = "12345678";
    let mut s = crate::Servico::em_memoria().unwrap();
    let ok = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
        let r: Value =
            serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
                s.chamar(cmd, x)
            }))
            .unwrap();
        assert_eq!(r["ok"], true, "{cmd}: {r}");
        r["dados"].clone()
    };
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    let numeradas = |s: &mut crate::Servico, desde: i64, o_que: &str| -> i64 {
        let lista = registro(s.banco_para_teste(), desde);
        let partes: Vec<&Alteracao> = lista.iter().filter(|x| x.marca.total > 0).collect();
        assert!(partes.len() > 1, "{o_que}: nada numerado em {lista:?}");
        for (i, p) in partes.iter().enumerate() {
            assert_eq!((p.marca.posicao, p.marca.total), (i as i64 + 1, partes.len() as i64), "{o_que}");
            assert_eq!(p.operacao_id, partes[0].operacao_id, "{o_que}");
        }
        for fora in lista.iter().filter(|x| x.marca.total == 0) {
            assert!(
                fora.operacao_id != partes[0].operacao_id || matches!(fora.tabela.as_str(), "config" | "usuario"),
                "{o_que}: ficou de fora {fora:?}"
            );
        }
        partes.len() as i64
    };
    let agora = |s: &mut crate::Servico| seq_maxima(&s.banco_para_teste().conn).unwrap();

    let desde = agora(&mut s);
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Filtro");
    f["custo"] = json!("10,00");
    f["precos"][1]["preco"] = json!("15,00");
    let f = ok(&mut s, "produto_salvar", f);
    let id = f["id"].as_str().unwrap().to_string();
    let n = numeradas(&mut s, desde, "a ficha");
    assert!(n >= 6, "a peça e as cinco linhas: {n}");

    let desde = agora(&mut s);
    let mut religa = json!({ "acao": "acompanhar", "produtoId": id });
    let previa = ok(&mut s, "precos_previa", religa.clone());
    religa["previa"] = previa["previa"].clone();
    ok(&mut s, "gerente_liberar", json!({ "senha": SENHA, "comando": "precos_aplicar", "dados": religa }));
    ok(&mut s, "precos_aplicar", religa);
    numeradas(&mut s, desde, "religar");

    let desde = agora(&mut s);
    let mut c = ok(&mut s, "config_ler", json!({}));
    c["tabelas"][1]["lucroPadrao"] = json!("77");
    let previa = ok(&mut s, "precos_previa", json!({ "acao": "mudar", "tabelas": c["tabelas"] }));
    c["previaPrecos"] = previa["previa"].clone();
    ok(&mut s, "gerente_liberar", json!({ "senha": SENHA, "comando": "config_salvar", "dados": c }));
    ok(&mut s, "config_salvar", c);
    numeradas(&mut s, desde, "a tabela");

    // Outro caixa recebe o registro de um em um: nunca vê a peça sem os preços.
    let lista = registro(s.banco_para_teste(), 0);
    let mut b = Banco::em_memoria().unwrap();
    for x in &lista {
        aplicar_de(&mut b.conn, std::slice::from_ref(x), "a", None).unwrap();
        let (pecas, precos): (i64, i64) = b
            .conn
            .query_row(
                "SELECT (SELECT COUNT(*) FROM produto WHERE nome = 'Filtro'), (SELECT COUNT(*) FROM produto_preco)",
                [],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap();
        assert!((pecas, precos) == (0, 0) || (pecas, precos) == (1, 5), "{pecas} peça e {precos} preços");
    }
    assert_eq!(retrato(&b), retrato(s.banco_para_teste()));
}

/// A alteração guardada antes de atualizar o Rustinho não é aplicada da cópia velha: ao abrir, ela é pedida de novo, e a
/// que chega troca a cópia. Sem pendência de antes, abrir não mexe em nada.
#[test]
pub(super) fn pendencia_de_outra_estrutura_e_recebida_de_novo() {
    let (mut a, u, _) = loja(2);
    let caminho = std::env::temp_dir().join(format!("precos-estrutura-{}.db", tempo::novo_id()));
    let mut c = Banco::abrir(&caminho).unwrap();
    levar(&a, &mut c);
    let antes = revenda(&c);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    let mut solta = registro(&a, 0).into_iter().find(|x| x.tabela == "produto").unwrap();
    solta.id = "solta".into();
    solta.ordem += 5;
    lote_com_cursor(&mut c, &a.dispositivo, &partes[..3]);
    super::aplicacao::guardar_pendencia(&c.conn, &a.dispositivo, &solta, "invalida", "teste").unwrap();
    let cursor: i64 = um(&c, "SELECT cursor FROM sync_par");
    assert!(cursor > 0);
    drop(c);
    let c = Banco::abrir(&caminho).unwrap();
    assert_eq!(um::<i64>(&c, "SELECT cursor FROM sync_par"), cursor, "da mesma estrutura: nada a pedir de novo");
    // Como ficaria o que chegou na estrutura anterior (sem as colunas de agora).
    c.conn
        .execute(
            "UPDATE sync_pendencia SET esquema = 0, estado = 'pendente', precedencia = 0, grupo_posicao = 0, grupo_total = 0",
            [],
        )
        .unwrap();
    drop(c);
    let mut c = Banco::abrir(&caminho).unwrap();
    assert_eq!(um::<i64>(&c, "SELECT cursor FROM sync_par"), 0, "pede de novo desde o começo");
    assert_eq!(reaplicar_pendencias(&mut c.conn).unwrap(), 0);
    assert_eq!(revenda(&c), antes, "a cópia velha não entra pela metade");
    let detalhe: String = um(&c, "SELECT DISTINCT detalhe FROM sync_pendencia");
    assert_eq!(detalhe, super::grupo::TEXTO_PENDENCIA_DE_ANTES);
    // Chega tudo de novo: a mudança entra inteira, e a solta volta a ser tentada da cópia nova.
    let mut tudo = registro(&a, 0);
    tudo.push(solta);
    for l in tudo.chunks(LOTE as usize) {
        aplicar_de(&mut c.conn, l, &a.dispositivo, None).unwrap();
    }
    reaplicar_pendencias(&mut c.conn).unwrap();
    assert_eq!((retrato(&c), estados(&c)), (retrato(&a), (0, 0)));
    drop(c);
    for fim in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{fim}", caminho.display()));
    }
}

/// A faixa de códigos também só é dada e recebida entre computadores com a mesma estrutura: nada é gasto nem gravado.
#[test]
fn faixa_de_codigos_so_com_a_mesma_estrutura() {
    let (mut a, _, _) = loja(1);
    let daqui = estrutura::versao_da_estrutura() as i64;
    let antes: i64 = um(&a, "SELECT COUNT(*) FROM alteracao");
    for (esquema, texto) in [
        (json!(daqui - 1), TEXTO_ATUALIZAR_ESTE),
        (json!(daqui + 1), TEXTO_ATUALIZAR_O_OUTRO),
        (Value::Null, TEXTO_ATUALIZAR_ESTE),
    ] {
        let mut pedido = crate::faixas::pedido(&a.conn).unwrap();
        pedido["dispositivo"] = json!("outro");
        pedido["esquema"] = esquema;
        let r = responder_faixa(&mut a.conn, &pedido).unwrap();
        assert_eq!(r["recusado"].as_str(), Some(texto), "{r}");
        assert!(r["alteracoes"].is_null());
    }
    assert_eq!(um::<i64>(&a, "SELECT COUNT(*) FROM alteracao"), antes, "nenhum código foi reservado");
    let resposta = json!({ "protocolo": PROTOCOLO, "dispositivo": "outro", "esquema": daqui - 1,
                           "alteracoes": registro(&a, 0) });
    let mut b = Banco::em_memoria().unwrap();
    let antes: i64 = um(&b, "SELECT COUNT(*) FROM alteracao");
    let e = gravar_faixa_recebida(&mut b.conn, &resposta).unwrap_err();
    assert!(e.to_string().contains(TEXTO_ATUALIZAR_O_OUTRO), "{e}");
    assert_eq!(um::<i64>(&b, "SELECT COUNT(*) FROM alteracao"), antes);
}

/// Uma loja em arquivo, no ar, e um segundo computador aprovado nela ("dv"), que o teste faz falar.
struct Rede {
    caminho: PathBuf,
    a: Banco,
    outro: crate::troca::protocolo4::Identidade,
    so_a: std::collections::HashSet<[u8; 32]>,
    raiz: String,
    loja_id: String,
    motor: Motor,
    porta: u16,
}

impl Rede {
    fn nova() -> Rede {
        let pasta = std::env::temp_dir().join(format!("precos-rede-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let (a, u) = apoio_beta::loja_beta_em_arquivo(&caminho, "Caixa 1");
        let outro = crate::troca::protocolo4::Identidade::gerar().unwrap();
        apoio_beta::aprovar_de_mentira(&a, &u, outro.publica(), "dv", "Caixa 2");
        let lr = crate::troca::protocolo4::guardado::raiz(&a.conn).unwrap().unwrap();
        let so_a = [p4::identidade_deste_caixa(&caminho).unwrap().identidade.publica()].into_iter().collect();
        let (motor, porta) = apoio_beta::motor(&caminho);
        let raiz = crate::troca::protocolo4::hex(&lr.resumo());
        Rede { caminho, a, outro, so_a, raiz, loja_id: lr.loja_id, motor, porta }
    }

    /// O outro computador, de estrutura `esquema`, pede as alterações a este.
    fn ele_pede(&self, esquema: i64) -> Value {
        self.ele_pede_com_recursos(esquema, RECURSOS)
    }

    fn ele_pede_com_recursos(&self, esquema: i64, recursos: &[&str]) -> Value {
        self.enviar_pedido(
            json!({ "tipo": "puxar", "protocolo": PROTOCOLO, "desde": 0, "marca": null, "dispositivo": "dv",
                                  "nome": "Caixa 2", "porta": 1, "esquema": esquema, "recursos": recursos,
                                  "loja": self.loja_id, "novo": false, "raiz": self.raiz }),
        )
    }

    fn enviar_pedido(&self, pedido: Value) -> Value {
        use crate::troca::protocolo4::canal;
        let fluxo = TcpStream::connect(("127.0.0.1", self.porta)).unwrap();
        let mut c = canal::conectar_autorizado(fluxo, &self.outro, &self.so_a, Duration::from_secs(60), None).unwrap();
        c.enviar_json(&pedido, Duration::from_secs(60), None).unwrap();
        c.receber_json(TAMANHO_MAXIMO, Duration::from_secs(60), None).unwrap()
    }

    /// Este pede ao outro, que tem `lista` e responde sem recusar (como um que não confere a estrutura).
    fn eu_peco(&self, esquema: i64, geracao: &str, lista: &[Alteracao]) -> Resultado<(String, usize)> {
        self.eu_peco_com_hora(esquema, geracao, lista, 0)
    }

    fn eu_peco_com_hora(
        &self,
        esquema: i64,
        geracao: &str,
        lista: &[Alteracao],
        diferenca: i64,
    ) -> Resultado<(String, usize)> {
        self.eu_peco_com_recursos(esquema, geracao, lista, diferenca, RECURSOS)
    }

    fn eu_peco_com_recursos(
        &self,
        esquema: i64,
        geracao: &str,
        lista: &[Alteracao],
        diferenca: i64,
        recursos: &[&str],
    ) -> Resultado<(String, usize)> {
        use crate::troca::protocolo4::canal;
        let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
        let porta = ouvinte.local_addr().unwrap().port();
        let fim = AtomicBool::new(false);
        let (outro, so_a, loja_id, raiz) = (&self.outro, &self.so_a, &self.loja_id, &self.raiz);
        thread::scope(|e| {
            let fim = &fim;
            let servidor = e.spawn(move || loop {
                let Ok((s, _)) = ouvinte.accept() else { return };
                if fim.load(Ordering::SeqCst) {
                    return;
                }
                let Ok(mut c) = canal::aceitar_autorizado(s, outro, so_a, Duration::from_secs(60), None) else {
                    continue;
                };
                while let Ok(pedido) = c.receber_json(TAMANHO_PEDIDO, Duration::from_secs(60), None) {
                    let desde = pedido["desde"].as_i64().unwrap();
                    let novas: Vec<&Alteracao> = lista.iter().filter(|x| x.seq > desde).collect();
                    let resposta = json!({ "protocolo": PROTOCOLO, "dispositivo": "dv", "nome": "Caixa 2",
                                           "alteracoes": novas, "temMais": false, "agoraMs": agora_ms()+diferenca,
                                           "geracao": geracao, "seqMaxima": lista.last().map_or(0, |x| x.seq),
                                           "esquema": esquema, "recursos": recursos, "loja": loja_id,
                                           "novo": false, "raiz": raiz });
                    if c.enviar_json(&resposta, Duration::from_secs(60), None).is_err() {
                        break;
                    }
                }
            });
            let r = puxar(&self.caminho, &format!("127.0.0.1:{porta}"), 0);
            fim.store(true, Ordering::SeqCst);
            let _ = TcpStream::connect(("127.0.0.1", porta));
            servidor.join().unwrap();
            r
        })
    }

    fn encerrar(mut self) {
        assert!(self.motor.encerrar(Duration::from_secs(60)));
    }
}

#[test]
fn tro19_paginas_do_registro_preservam_a_versao_confirmada_e_a_porta() {
    let rede = Rede::nova();
    let a = &rede.a;
    let r = rede.ele_pede(estrutura::versao_da_estrutura() as i64);
    assert_eq!(r["registroPendente"], true);
    let estado = || {
        let c = caixas_conhecidos(&a.conn).unwrap().into_iter().find(|c| c.dispositivo == "dv").unwrap();
        (c.esquema, c.compativel_em, c.bloqueia, c.aviso_saidas, c.texto)
    };
    let antes = estado();
    assert!(!antes.2 && !antes.1.is_empty());
    let mut n = 0;
    loop {
        let resposta = rede.enviar_pedido(json!({ "tipo":"registro", "protocolo":PROTOCOLO, "dispositivo":"dv",
            "nome":"Caixa 2", "porta":2, "copia":r["resumoRegistro"], "pagina":n, "raiz":rede.raiz }));
        assert_eq!(resposta["pagina"], n);
        n += 1;
        if n == resposta["paginas"].as_u64().unwrap() {
            break;
        }
    }
    assert!(um::<String>(a, "SELECT endereco FROM sync_par WHERE dispositivo='dv'").ends_with(":1"));
    assert_eq!(um::<i64>(a, "SELECT count(*) FROM sync_endereco WHERE dispositivo='dv' AND endereco LIKE '%:2'"), 1);
    assert_eq!(estado(), antes);
    rede.encerrar();
}

#[test]
fn tro19_recurso_de_pendencias_obrigatorio_nos_dois_sentidos() {
    let rede = Rede::nova();
    let a = &rede.a;
    let esquema = estrutura::versao_da_estrutura() as i64;
    let recursos: Vec<_> = RECURSOS.iter().copied().filter(|r| *r != RECURSO_PENDENCIAS).collect();
    let lote: Vec<_> = registro(&loja(1).0, 0).into_iter().filter(|x| x.tabela == "produto").collect();
    assert!(!lote.is_empty());
    a.conn
        .execute(
            "INSERT INTO sync_pendencia (lado,par,alteracao_id,origem,seq,tabela,chave,operacao,
        dispositivo,quando,motivo,detalhe,criado_em,atualizado_em)
        VALUES ('nao_enviada','dv','teste','teste',1,'produto','[]','gravar','teste',?1,
                'incompativel_esquema','teste',?1,?1)",
            [tempo::agora()],
        )
        .unwrap();
    let pendentes = || um::<i64>(a, "SELECT count(*) FROM sync_pendencia WHERE estado='pendente' AND par='dv'");
    let pedido = rede.ele_pede_com_recursos(esquema, &recursos);
    let antes = pendentes();
    let resposta = rede.eu_peco_com_recursos(esquema, "g", &lote, 0, &recursos);
    let depois = pendentes();
    let cursor = um::<i64>(a, "SELECT COALESCE(MAX(cursor), 0) FROM sync_par");
    let recebidas = um::<i64>(a, "SELECT COUNT(*) FROM produto WHERE nome='Peça 1'");
    let recusa_pedido = pedido["recusado"].as_str() == Some(PROTOCOLO_DIFERENTE) && pedido["alteracoes"].is_null();
    let recusa_resposta = resposta.is_err_and(|e| e.to_string().contains(PROTOCOLO_DIFERENTE));
    assert_eq!((recusa_pedido, recusa_resposta, antes, depois, cursor, recebidas), (true, true, 1, 1, 0, 0));
    let aviso = || caixas_conhecidos(&a.conn).unwrap().into_iter().find(|c| c.dispositivo == "dv").unwrap().texto;
    assert_eq!(aviso(), PROTOCOLO_DIFERENTE);
    assert!(!rede.ele_pede(esquema)["alteracoes"].as_array().unwrap().is_empty());
    assert_eq!(pendentes(), 0);
    assert!(rede.eu_peco(esquema, "g", &lote).unwrap().1 > 0);
    assert_ne!(aviso(), PROTOCOLO_DIFERENTE);
    rede.encerrar();
}

#[test]
fn tro10_segundo_contato_vazio_mantem_pendencia_e_diferenca_de_hora() {
    let rede = Rede::nova();
    let daqui = estrutura::versao_da_estrutura() as i64;
    let lista: Vec<_> = registro(&loja(1).0, 0).into_iter().filter(|x| x.tabela == "produto").collect();
    rede.a
        .conn
        .execute_batch(
            "CREATE TRIGGER tro10 BEFORE INSERT ON produto BEGIN SELECT RAISE(ABORT, 'falha sintética do item'); END;",
        )
        .unwrap();
    rede.eu_peco(daqui, "g", &lista).unwrap();
    let antes = um::<String>(&rede.a, "SELECT erro FROM sync_par WHERE dispositivo='dv'");
    assert!(antes.contains(super::aplicacao::TEXTO_LOTE_COMECO));
    let (_, novas) = rede.eu_peco_com_hora(daqui, "g", &lista, 720000).unwrap();
    let par = pares(&rede.a.conn).unwrap().into_iter().find(|p| p.dispositivo == "dv").unwrap();
    let h = historico_da_troca(&rede.a.conn, 10).unwrap().caixas.into_iter().find(|p| p.dispositivo == "dv").unwrap();
    let q = um::<i64>(&rede.a, "SELECT COUNT(*) FROM sync_pendencia WHERE estado='pendente' AND origem='dv'");
    rede.a.conn.execute("UPDATE sync_pendencia SET estado='resolvida' WHERE origem='dv'", []).unwrap();
    rede.eu_peco(daqui, "g", &lista).unwrap();
    let finalizado = um::<String>(&rede.a, "SELECT erro FROM sync_par WHERE dispositivo='dv'");
    rede.encerrar();
    assert!(finalizado.is_empty(), "{finalizado}");
    assert_eq!(novas, 0);
    assert!(q > 0);
    assert_eq!(par.erro, h.erro);
    assert!(par.erro.contains(&antes) && par.erro.contains("12 min"), "{}", par.erro);
}

#[test]
fn tro08_puxada_preserva_o_aviso_do_lote_suspenso() {
    let rede = Rede::nova();
    let daqui = estrutura::versao_da_estrutura() as i64;
    let lista: Vec<_> = registro(&loja(1).0, 0).into_iter().filter(|x| x.tabela == "produto").collect();
    assert!(!lista.is_empty());
    rede.a
        .conn
        .execute_batch(
            "CREATE TRIGGER tro08 BEFORE INSERT ON produto BEGIN SELECT RAISE(ABORT, 'falha sintética do item'); END;",
        )
        .unwrap();
    rede.eu_peco(daqui, "g", &lista).unwrap();
    let erro = um::<String>(&rede.a, "SELECT erro FROM sync_par WHERE dispositivo = 'dv'");
    let qtd = um::<i64>(&rede.a, "SELECT COUNT(*) FROM sync_pendencia WHERE estado='pendente'");
    rede.encerrar();
    assert!(qtd > 0);
    assert!(erro.contains(super::aplicacao::TEXTO_LOTE_COMECO), "aviso no caixa: {erro:?}");
    assert!(!erro.contains("falha sintética"));
}

/// Pela rede, nos dois sentidos: o computador de outra estrutura não recebe nem entrega nada, a numeração não anda, e a
/// recusa diz em qual dos dois falta atualizar.
#[test]
fn pela_rede_so_ha_troca_com_a_mesma_estrutura() {
    let rede = Rede::nova();
    let a = &rede.a;
    let daqui = estrutura::versao_da_estrutura() as i64;
    let dele = registro(&loja(1).0, 0);
    // (a estrutura do outro, o que ele lê na tela dele, o que se lê aqui)
    for (esquema, para_ele, para_mim) in [
        (daqui - 1, TEXTO_ATUALIZAR_ESTE, TEXTO_ATUALIZAR_O_OUTRO),
        (daqui + 1, TEXTO_ATUALIZAR_O_OUTRO, TEXTO_ATUALIZAR_ESTE),
    ] {
        let r = rede.ele_pede(esquema);
        assert_eq!(r["alteracoes"].as_array().map_or(0, |l| l.len()), 0, "estrutura {esquema}: entregou alterações");
        assert_eq!(r["recusado"].as_str(), Some(para_ele), "{r}");
        assert_eq!(um::<String>(a, "SELECT erro FROM sync_par WHERE dispositivo = 'dv'"), para_mim);
        let conhecido = caixas_conhecidos(&a.conn).unwrap().into_iter().find(|c| c.dispositivo == "dv").unwrap();
        assert_eq!((conhecido.texto.as_str(), conhecido.bloqueia), (para_mim, false));

        let e = rede.eu_peco(esquema, "g", &dele).expect_err("puxou de um computador de outra estrutura");
        assert!(e.to_string().contains(para_mim), "estrutura {esquema}: {e}");
        assert_eq!(um::<i64>(a, "SELECT COUNT(*) FROM produto WHERE nome = 'Peça 1'"), 0, "aplicou uma alteração dele");
        assert_eq!(um::<i64>(a, "SELECT COALESCE(MAX(cursor), 0) FROM sync_par"), 0, "a numeração não anda");
    }
    assert!(!rede.ele_pede(daqui)["alteracoes"].as_array().unwrap().is_empty(), "com a mesma, ele recebe");
    rede.encerrar();
}

/// Pela rede: enquanto falta uma parte, a troca com aquele caixa não é dada por completa, mesmo que ele já não tenha nada
/// a mandar. Completa quando ela chega; e, se ele voltou de um backup sem a mudança, não fica esperando para sempre.
#[test]
fn pela_rede_a_troca_so_fica_completa_quando_a_mudanca_chega_toda() {
    let rede = Rede::nova();
    let daqui = estrutura::versao_da_estrutura() as i64;
    let (mut b, u, _) = loja(1);
    let de_antes: Vec<Alteracao> = registro(&b, 0)
        .into_iter()
        .filter(|x| matches!(x.tabela.as_str(), "produto" | "produto_preco" | "tabela_preco"))
        .collect();
    let partes = aplicar_a_tabela(&mut b, &u, 10_000);
    let ate = |n: usize| -> Vec<Alteracao> { de_antes.iter().chain(&partes[..n]).cloned().collect() };
    let preco = || {
        um::<i64>(&rede.a, "SELECT preco FROM produto_preco x JOIN produto p ON p.id = x.produto_id WHERE x.tabela = 2 AND p.nome = 'Peça 1'")
    };
    let completa = || um::<bool>(&rede.a, "SELECT completo_em IS NOT NULL FROM sync_par WHERE dispositivo = 'dv'");
    let cursor = || um::<i64>(&rede.a, "SELECT cursor FROM sync_par WHERE dispositivo = 'dv'");

    rede.eu_peco(daqui, "g", &ate(2)).unwrap();
    assert_eq!((preco(), completa(), cursor()), (1800, false, partes[1].seq));
    rede.eu_peco(daqui, "g", &ate(4)).unwrap();
    assert_eq!((preco(), completa(), cursor()), (2000, true, partes[3].seq));

    let outra = aplicar_a_tabela(&mut b, &u, 12_000);
    let mut metade = ate(4);
    metade.extend_from_slice(&outra[..2]);
    rede.a.conn.execute("UPDATE sync_par SET completo_em = NULL", []).unwrap();
    rede.eu_peco(daqui, "g", &metade).unwrap();
    assert_eq!((preco(), completa()), (2000, false));
    // Ele voltou de um backup de antes da segunda mudança.
    rede.eu_peco(daqui, "g2", &ate(4)).unwrap();
    assert_eq!((preco(), completa(), cursor()), (2000, true, partes[3].seq));
    assert_eq!(estados(&rede.a), (2, 0), "o que chegou continua guardado");
    rede.encerrar();
}

/// Medida (não é portão): 50 mil preços chegando de outro caixa. `--ignored`, com otimização.
#[test]
#[ignore = "medida: rodar à parte, com --release"]
fn medir_a_chegada_de_50_mil_precos() {
    let (mut a, u, _) = loja(1);
    a.conn
        .execute_batch(
            "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < 50000)
             INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
             SELECT 'p' || i, CAST(1000 + i AS TEXT), 'Peça ' || i, 1000, '2026', '2026', 'd' FROM k;",
        )
        .unwrap();
    let mut c = Banco::em_memoria().unwrap();
    levar(&a, &mut c);
    // Aqui se mede a chegada: o prazo de quem aplica é medido em `testes_precos`.
    let t = Instant::now();
    let partes = mudanca(&mut a, |c| {
        c.execute("UPDATE tabela_preco SET lucro_padrao = 10000 WHERE numero = 2", []).unwrap();
        let prazo = Duration::from_secs(600);
        Plano::reaplicar(c, REVENDA, false).unwrap().gravar(c, "d", &u, Instant::now(), prazo).unwrap();
    });
    let da_origem = t.elapsed();
    assert!(partes.len() > 50_000);
    let (mut maior, mut total) = (Duration::ZERO, Duration::ZERO);
    let mut lotes = 0;
    let mut ultimo = Duration::ZERO;
    for l in partes.chunks(LOTE as usize) {
        let t = Instant::now();
        lote_com_cursor(&mut c, &a.dispositivo, l);
        ultimo = t.elapsed();
        total += ultimo;
        lotes += 1;
        if lotes < partes.len().div_ceil(LOTE as usize) {
            maior = maior.max(ultimo);
        }
    }
    assert_eq!(retrato(&c), retrato(&a));
    println!(
        "aplicar na origem {da_origem:?}; {} partes em {lotes} lotes: {total:?} no total; o maior lote de espera {maior:?}; o último, que aplica tudo, {ultimo:?}",
        partes.len()
    );
}

// Os dois testes abaixo vieram da revisão independente (23/12/2026).
#[test]
fn revisor_variacao_e_numerada_pelo_comando() {
    const SENHA: &str = "12345678";
    let mut s = crate::Servico::em_memoria().unwrap();
    let ok = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
        let r: Value =
            serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
                s.chamar(cmd, x)
            }))
            .unwrap();
        assert_eq!(r["ok"], true, "{cmd}: {r}");
        r["dados"].clone()
    };
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA }),
    );
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Camisa");
    f["custo"] = json!("10,00");
    let f = ok(&mut s, "produto_salvar", f);
    let id = f["id"].as_str().unwrap().to_string();
    let desde = seq_maxima(&s.banco_para_teste().conn).unwrap();
    ok(&mut s, "produto_variacao_criar", json!({ "id": id, "atual": "P", "nova": "M" }));
    let lista = registro(s.banco_para_teste(), desde);
    let partes = lista.iter().filter(|x| x.marca.total > 0).count();
    assert!(
        partes > 5,
        "variacao sem numeracao: {:?}",
        lista.iter().map(|a| (&a.tabela, a.marca.total)).collect::<Vec<_>>()
    );
}

/// Preço protegido mudado sem numeração (uma linha só) que ficou guardado: ao reaplicar, ainda vence a tabela.
#[test]
fn revisor_pendencia_protegida_continua_protegida() {
    let (a, u, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let p = ids[0].clone();
    // B aplica a tabela (ordem maior, sem protecao), A muda so a linha da Revenda, protegida (sem numeracao).
    aplicar_a_tabela(&mut b, &u, 10_000);
    aplicar_a_tabela(&mut b, &u, 11_000);
    let desde = seq_maxima(&a.conn).unwrap();
    a.conn
        .execute("UPDATE produto_preco SET preco = 1500, protegido = 1 WHERE produto_id = ?1 AND tabela = 2", [&p])
        .unwrap();
    let mut parte = registro(&a, desde);
    assert_eq!(parte.len(), 1);
    // Chega estragada (fica guardada) e depois e reaplicada da copia guardada.
    parte[0].incompativel = Some("x".into());
    aplicar_de(&mut b.conn, &parte, &a.dispositivo, None).unwrap();
    assert_eq!(estados(&b), (0, 1));
    assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 1);
    assert_eq!(revenda(&b), [(1500, true)], "a protegida reaplicada vence a tabela");
}
