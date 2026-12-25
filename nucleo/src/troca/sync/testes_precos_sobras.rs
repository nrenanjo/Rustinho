//! 0.9.20, peças e preços: as sobras do acabamento da troca de preços. A importação das notas chega aos outros caixas
//! cadastro por cadastro, e a nota de compra só com todos os itens; os textos dizem a verdade também depois de arquivar e
//! enquanto a mudança espera uma folga do balcão; perguntar pelas mudanças que esperam custa o mesmo para 100 ou 100 mil
//! partes; e a que não pode entrar é guardada sem prender o balcão.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant;

use super::aplicacao::ganchos_de_teste;
use super::grupo::{entrar_as_que_chegaram, na_memoria, TEXTO_MUDANCA_GUARDADA};
use super::testes_precos_acabamento::*;
use super::testes_precos_na_troca::*;
use super::*;
use crate::banco::Banco;
use crate::dados::vez;
use crate::{avisos, produtos, Servico};

// ------------------------------------------------------------------------------------------- a importação das notas (R1)

/// O "Trazer cadastros" de verdade, com as notas do acervo. Devolve o que os outros caixas vão receber.
fn importar_as_notas(s: &mut Servico) -> Vec<Alteracao> {
    config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11444777000161").unwrap();
    let desde = seq_maxima(&s.banco_para_teste().conn).unwrap();
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao");
    let r = ok(
        s,
        "importar_cadastros",
        json!({ "arquivos": [acervo.join("vendas"), acervo.join("compras")], "clientes": true, "fornecedores": true,
                "pecasLoja": true, "pecasFornecedor": true, "compras": true }),
    );
    for o_que in ["clientes", "fornecedores", "pecas", "compras"] {
        assert!(r[o_que].as_i64().unwrap() >= 2, "{r}");
    }
    registro(s.banco_para_teste(), desde)
}

/// Uma loja que acabou de importar as notas, outro caixa que ainda não recebeu nada delas, e o que vai chegar nele.
pub(super) fn loja_que_importou(nome: &str) -> (Pasta, Servico, Banco, Vec<Alteracao>) {
    let pasta = Pasta::nova(nome);
    let (mut s, _) = balcao(&pasta.banco());
    let mut b = Banco::em_memoria().unwrap();
    levar(s.banco_para_teste(), &mut b);
    let lista = importar_as_notas(&mut s);
    (pasta, s, b, lista)
}

pub(super) fn dado(a: &Alteracao, campo: &str) -> String {
    let d: Value = serde_json::from_str(a.dados.as_deref().unwrap_or("null")).unwrap();
    d[campo].as_str().unwrap_or_default().to_string()
}

pub(super) fn chave(a: &Alteracao) -> String {
    let c: Value = serde_json::from_str(&a.chave).unwrap();
    c[0].as_str().unwrap_or_default().to_string()
}

pub(super) fn quantos(b: &Banco, tabela: &str) -> i64 {
    um(b, &format!("SELECT COUNT(*) FROM {tabela}"))
}

/// As peças sem as linhas de preço que têm no caixa de origem: num caixa que recebe, nunca há nenhuma.
pub(super) fn pecas_sem_preco(b: &Banco) -> i64 {
    um(b, "SELECT COUNT(*) FROM produto p WHERE NOT EXISTS (SELECT 1 FROM produto_preco x WHERE x.produto_id = p.id)")
}

/// As notas de compra deste caixa, com quantos itens cada uma tem.
pub(super) fn notas_de_compra(b: &Banco) -> BTreeMap<String, i64> {
    let sql = "SELECT c.id, (SELECT COUNT(*) FROM compra_item i WHERE i.compra_id = c.id) FROM compra c";
    let mut c = b.conn.prepare(sql).unwrap();
    let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    l.collect::<Result<_, _>>().unwrap()
}

/// Cada peça importada é uma mudança com os preços dela, e nada mais: nem outra peça, nem o cadastro de alguém. Cada nota de
/// compra, também, com todos os itens dela. As pessoas são operações à parte, e nenhuma junta dois cadastros.
#[test]
fn a_importacao_das_notas_e_uma_mudanca_por_cadastro() {
    let (_pasta, mut s, _, lista) = loja_que_importou("importar-origem");
    let mut operacoes: BTreeMap<String, Vec<&Alteracao>> = BTreeMap::new();
    for a in &lista {
        operacoes.entry(a.operacao_id.clone().unwrap()).or_default().push(a);
    }
    let todas_as_notas = notas_de_compra(s.banco_para_teste());
    let (mut pecas, mut pessoas, mut notas) = (0, 0, BTreeMap::new());
    for partes in operacoes.values() {
        let de = |tabela: &str| -> BTreeSet<String> {
            partes.iter().filter(|a| a.tabela == tabela).map(|a| chave(a)).collect()
        };
        let cadastros = de("produto").len() + de("pessoa").len() + de("compra").len();
        assert!(cadastros <= 1, "dois cadastros numa operação: {partes:?}");
        pessoas += de("pessoa").len();
        let precos: BTreeSet<String> =
            partes.iter().filter(|a| a.tabela == "produto_preco").map(|a| dado(a, "produto_id")).collect();
        let itens: Vec<String> =
            partes.iter().filter(|a| a.tabela == "compra_item").map(|a| dado(a, "compra_id")).collect();
        if precos.is_empty() && itens.is_empty() {
            assert!(partes.iter().all(|a| a.marca == Marca::default()), "numerada sem precisar: {partes:?}");
            assert!(de("compra").is_empty(), "uma nota sem os itens dela: {partes:?}");
            continue;
        }
        assert!(precos.is_empty() || itens.is_empty(), "a peça esperaria pela nota: {partes:?}");
        for (i, a) in partes.iter().enumerate() {
            assert_eq!((a.marca.posicao, a.marca.total), (i as i64 + 1, partes.len() as i64));
            assert!(
                !matches!(a.tabela.as_str(), "produto_fornecedor" | "pessoa"),
                "a peça ou a nota esperaria por um cadastro de que não depende: {a:?}"
            );
        }
        if let Some(nota) = itens.first() {
            assert_eq!(de("compra"), BTreeSet::from([nota.clone()]));
            assert!(itens.iter().all(|i| i == nota), "itens de duas notas: {partes:?}");
            notas.insert(nota.clone(), itens.len() as i64);
        } else {
            pecas += 1;
            assert_eq!(precos, de("produto"), "a peça e os preços dela, juntos");
        }
    }
    assert_eq!(notas, todas_as_notas, "cada nota com todos os itens dela");
    assert!(pecas >= 8 && pessoas >= 2 && notas.len() >= 4, "{pecas} peças, {pessoas} pessoas e {notas:?}");
}

/// Um cadastro que não pode entrar no outro caixa não segura os outros: só ele (e o que depende dele: as notas de compra em
/// que a peça está) fica guardado, com o nome certo na lista, e entra quando puder.
#[test]
fn um_cadastro_que_nao_entra_nao_segura_os_outros_da_importacao() {
    let (_pasta, mut s, base, lista) = loja_que_importou("importar-ruim");
    let origem = s.banco_para_teste().dispositivo.clone();
    let a = s.banco_para_teste();
    let tabelas = ["pessoa", "produto", "produto_preco", "compra"];
    let todos: Vec<i64> = tabelas.iter().map(|t| quantos(a, t)).collect();
    // O cliente da nota da loja, e uma peça de fornecedor (por um preço dela).
    let cliente = lista.iter().position(|x| x.tabela == "pessoa" && dado(x, "nome").contains("TESTE")).unwrap_or(0);
    let preco = lista.iter().rposition(|x| x.tabela == "produto_preco").unwrap();
    for (ruim, nome) in [(cliente, "Cliente ou fornecedor"), (preco, "Peça e os preços dela")] {
        let mut b = Banco::em_memoria().unwrap();
        levar(&base, &mut b);
        let mut chegam = lista.clone();
        chegam[ruim].dados = Some("[]".into());
        for l in chegam.chunks(LOTE as usize) {
            lote_com_cursor(&mut b, &origem, l);
        }
        let entraram: Vec<i64> = tabelas.iter().map(|t| quantos(&b, t)).collect();
        let da_peca =
            lista.iter().filter(|x| x.tabela == "produto_preco" && dado(x, "produto_id") == chave(&lista[preco]));
        let notas_dela: BTreeSet<String> = lista
            .iter()
            .filter(|x| x.tabela == "compra_item" && dado(x, "produto_id") == dado(&lista[preco], "produto_id"))
            .map(|x| dado(x, "compra_id"))
            .collect();
        assert!(!notas_dela.is_empty() && notas_dela.len() < todos[3] as usize, "{notas_dela:?}");
        let faltam =
            if ruim == cliente { [1, 0, 0, 0] } else { [0, 1, da_peca.count() as i64, notas_dela.len() as i64] };
        let esperado: Vec<i64> = todos.iter().zip(faltam).map(|(t, f)| t - f).collect();
        assert_eq!(entraram, esperado, "{nome}: {tabelas:?}");
        let guardada = da_lista(&b).into_iter().find(|p| p.motivo == "invalida").unwrap();
        assert_eq!((guardada.o_que.as_str(), guardada.pode_arquivar), (nome, true));
        // Consertada, entra, e os dois caixas ficam iguais.
        b.conn
            .execute(
                "UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1",
                params![lista[ruim].id, lista[ruim].dados],
            )
            .unwrap();
        while reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
        assert_eq!((retrato(&b), estados(&b)), (retrato(s.banco_para_teste()), (0, 0)), "{nome}");
        assert_eq!(tabelas.map(|t| quantos(&b, t)).to_vec(), todos, "{nome}");
    }
}

/// B1 da revisão da volta 1: uma peça da importação que não pode entrar no outro caixa. A nota de compra dela espera lá,
/// inteira, com o nome dela na lista: não aparece em Compras sem um item, e não se lança (o item que faltasse nunca
/// entraria no estoque). As outras notas e as outras peças entram. Consertada a peça, a nota aparece com todos os itens, e
/// lançá-la põe todos no estoque, nos dois caixas. O mesmo com um item ou o começo da própria nota que não se lê.
#[test]
fn a_nota_de_compra_espera_inteira_pela_peca_que_nao_entrou() {
    let (_pasta, mut s, base, lista) = loja_que_importou("nota-inteira");
    let origem = s.banco_para_teste().dispositivo.clone();
    let todas = notas_de_compra(s.banco_para_teste());
    assert!(todas.len() >= 4 && todas.values().all(|itens| *itens >= 2), "{todas:?}");
    let pecas = quantos(s.banco_para_teste(), "produto");
    // De cada peça que está numa nota, um preço; e, da última nota, o começo dela e o último item.
    let mut ruins: BTreeMap<String, usize> = BTreeMap::new();
    for (i, x) in lista.iter().enumerate().filter(|(_, x)| x.tabela == "produto_preco") {
        ruins.entry(dado(x, "produto_id")).or_insert(i);
    }
    let itens: Vec<&Alteracao> = lista.iter().filter(|x| x.tabela == "compra_item").collect();
    ruins.retain(|peca, _| itens.iter().any(|x| dado(x, "produto_id") == *peca));
    let das_pecas: BTreeSet<String> = ruins.keys().cloned().collect();
    assert!(das_pecas.len() >= 4, "{das_pecas:?}");
    let da_nota = |tabela: &str| lista.iter().rposition(|x| x.tabela == tabela).unwrap();
    ruins.extend([("começo".to_string(), da_nota("compra")), ("item".to_string(), da_nota("compra_item"))]);
    let lancar = |b: &mut Banco, nota: &str| {
        let u: String = um(b, "SELECT id FROM usuario LIMIT 1");
        let d = b.dispositivo.clone();
        b.conn.execute("UPDATE compra SET autorizacao = 'confirmada_gerente' WHERE id = ?1", [nota]).unwrap();
        let tx = b.conn.transaction().unwrap();
        let r = crate::compras::lancar(&tx, &d, &u, nota);
        tx.commit().unwrap();
        r
    };
    let mut consertada = None;
    for (qual, ruim) in &ruins {
        let mut b = Banco::em_memoria().unwrap();
        levar(&base, &mut b);
        let mut chegam = lista.clone();
        chegam[*ruim].dados = Some("[]".into());
        for l in chegam.chunks(LOTE as usize) {
            lote_com_cursor(&mut b, &origem, l);
        }
        let x = &lista[*ruim];
        let esperam: BTreeSet<String> = match x.tabela.as_str() {
            "compra" => [chave(x)].into(),
            "compra_item" => [dado(x, "compra_id")].into(),
            _ => itens.iter().filter(|x| dado(x, "produto_id") == *qual).map(|x| dado(x, "compra_id")).collect(),
        };
        let mut aqui = todas.clone();
        aqui.retain(|nota, _| !esperam.contains(nota));
        assert_eq!(notas_de_compra(&b), aqui, "{qual}: só as notas inteiras");
        let faltam = i64::from(x.tabela == "produto_preco");
        assert_eq!((quantos(&b, "produto"), pecas_sem_preco(&b)), (pecas - faltam, 0), "{qual}");
        let na_lista: Vec<String> = da_lista(&b).into_iter().map(|p| p.o_que).collect();
        assert_eq!(na_lista.iter().filter(|o| *o == "Nota de compra").count(), esperam.len(), "{qual}: {na_lista:?}");
        if das_pecas.contains(qual) {
            // A nota não está estragada: a linha dela diz por que espera, e que aparece sozinha.
            for p in da_lista(&b).iter().filter(|p| p.o_que == "Nota de compra") {
                assert_eq!((p.motivo.as_str(), p.detalhe.as_str()), ("dependencia_suspensa", TEXTO_NOTA_ESPERA_OUTRA));
            }
        }
        // Uma linha por nota, mais a da peça, e o que mais depende dela (a ligação com o fornecedor).
        assert!(na_lista.len() <= esperam.len() + 2, "{qual}: {na_lista:?}");
        for nota in &esperam {
            assert!(lancar(&mut b, nota).is_err(), "{qual}: lançou uma nota que ainda não chegou");
        }
        b.conn.execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", params![x.id, x.dados]).unwrap();
        while reaplicar_pendencias(&mut b.conn).unwrap() > 0 {}
        assert_eq!((notas_de_compra(&b), estados(&b)), (todas.clone(), (0, 0)), "{qual}");
        assert_eq!(retrato(&b), retrato(s.banco_para_teste()), "{qual}");
        if das_pecas.contains(qual) {
            consertada = Some((b, esperam.into_iter().next().unwrap()));
        }
    }
    // Lançada no outro caixa, a nota que esperou põe todos os itens no estoque, lá e aqui.
    let (mut b, nota) = consertada.unwrap();
    let (desde, antes) = (seq_maxima(&b.conn).unwrap(), quantos(&b, "estoque_movimento"));
    assert_eq!(lancar(&mut b, &nota).unwrap().itens_estoque, todas[&nota]);
    assert_eq!(quantos(&b, "estoque_movimento") - antes, todas[&nota]);
    let a = s.banco_para_teste();
    let antes = quantos(a, "estoque_movimento");
    aplicar_de(&mut a.conn, &registro(&b, desde), &b.dispositivo, None).unwrap();
    assert_eq!((quantos(a, "estoque_movimento") - antes, estados(a)), (todas[&nota], (0, 0)));
}

/// A importação para no meio, em qualquer lugar: o que chegou inteiro entrou, nenhuma peça aparece sem os preços dela e
/// nenhuma nota de compra aparece sem todos os itens. O que falta é no máximo uma peça ou uma nota, e a tela diz qual é e o
/// que fazer; "Reaplicar uma tabela" não a traria.
#[test]
fn a_importacao_que_para_no_meio_diz_o_que_falta() {
    let (_pasta, mut s, mut b, lista) = loja_que_importou("importar-meio");
    let origem = s.banco_para_teste().dispositivo.clone();
    let todas = notas_de_compra(s.banco_para_teste());
    let (mut pararam, mut na_nota) = (0, 0);
    for (i, a) in lista.iter().enumerate() {
        lote_com_cursor(&mut b, &origem, std::slice::from_ref(a));
        assert_eq!(pecas_sem_preco(&b), 0, "parte {i}");
        assert!(notas_de_compra(&b).iter().all(|(nota, itens)| todas[nota] == *itens), "parte {i}: nota sem um item");
        assert!(espera::esperando(&b.conn, None).unwrap() <= 1, "parte {i}");
        if !(a.marca.do_grupo() && a.marca.posicao < a.marca.total) {
            assert_eq!(estados(&b), (0, 0), "parte {i}: o que chegou inteiro entrou");
            continue;
        }
        let desta = |tabela: &str| lista.iter().find(|x| x.tabela == tabela && x.operacao_id == a.operacao_id);
        b.conn.execute("UPDATE sync_pendencia SET criado_em = '2026-01-01T00:00:00Z'", []).unwrap();
        let p = da_lista(&b).pop().unwrap();
        pararam += 1;
        let Some(peca) = desta("produto") else {
            let nota = desta("compra").unwrap();
            let fornecedor: String =
                um(&b, &format!("SELECT nome FROM pessoa WHERE id = '{}'", dado(nota, "fornecedor_id")));
            assert!(!fornecedor.is_empty() && !dado(nota, "numero").is_empty());
            assert_eq!((p.o_que.as_str(), p.texto_motivo.as_str()), ("Nota de compra", "Parou no meio do caminho"));
            assert_eq!(
                p.detalhe,
                format!(
                    "Este caixa estava recebendo a nota de compra {}, de {fornecedor}, e o resto parou de chegar. Ela \
                     ainda não aparece em Compras aqui. Se o caixa que a mandava ainda está na loja, ligue-o: o resto \
                     chega sozinho. Se não está, arquive esta pendência primeiro e depois importe o XML dela em \
                     Compras: assim a nota não entra duas vezes.",
                    dado(nota, "numero")
                )
            );
            na_nota += 1;
            continue;
        };
        assert_eq!((p.o_que.as_str(), p.texto_motivo.as_str()), ("Peça e os preços dela", "Parou no meio do caminho"));
        let nome = format!("a peça \"{}\"", dado(peca, "nome"));
        assert!(p.detalhe.contains(&nome) && p.detalhe.contains("Ela ainda não foi cadastrada aqui."), "{}", p.detalhe);
        assert!(p.detalhe.contains("ligue-o") && p.detalhe.contains("cadastre-a em Peças"), "{}", p.detalhe);
        assert!(
            p.detalhe.ends_with(
                "Se não está, arquive esta pendência primeiro e depois cadastre-a em Peças, se for usar: assim ela não \
                 fica cadastrada duas vezes."
            ),
            "{}",
            p.detalhe
        );
        assert!(!p.detalhe.contains("Reaplicar"), "{}", p.detalhe);
    }
    assert!(pararam > 40 && na_nota >= 8, "{pararam}, {na_nota} no meio de uma nota");
    assert_eq!(retrato(&b), retrato(s.banco_para_teste()));
    for t in ["pessoa", "produto", "produto_gtin", "produto_fornecedor", "compra", "compra_item"] {
        assert_eq!(quantos(&b, t), quantos(s.banco_para_teste(), t), "{t}");
    }
}

/// A ficha de uma peça que a loja já tem parou no meio: o texto diz que ela continua como estava, nas três histórias.
#[test]
fn a_ficha_que_parou_no_meio_diz_que_a_peca_continua_como_estava() {
    let (mut a, u, ids) = loja(1);
    let base = outro_caixa(&a);
    let d = a.dispositivo.clone();
    let partes = mudanca(&mut a, |c| {
        let mut f = produtos::ficha(c, &ids[0]).unwrap();
        f.nome = "Filtro \"novo\"".into();
        f.precos.iter_mut().find(|p| p.tabela == REVENDA).unwrap().preco = "31,00".into();
        produtos::salvar(c, &d, &u, &f).unwrap();
    });
    let (falta, chegou) = partes.split_last().unwrap();
    assert!(falta.marca.total > 2, "{partes:?}");
    type Acontecer = fn(&Banco, &str);
    let historias: [(&str, Acontecer); 3] = [
        ("saiu da loja", |b, a| retirar_caixa(&b.conn, a, "vendido", "Ana").unwrap()),
        ("voltou de uma cópia", |b, a| {
            super::grupo::recomecou(&b.conn, a).unwrap();
            b.conn.execute("UPDATE sync_par SET completo_em = '2099-01-01T00:00:00Z'", []).unwrap();
        }),
        ("parou de chegar", |b, _| envelhecer(b, 25)),
    ];
    for (o_que_houve, acontecer) in historias {
        let mut b = outro_caixa(&base);
        lote_com_cursor(&mut b, &a.dispositivo, chegou);
        assert!(da_lista(&b).is_empty());
        acontecer(&b, &a.dispositivo);
        let p = da_lista(&b).pop().unwrap();
        assert_eq!((p.o_que.as_str(), p.motivo.as_str()), ("Peça e os preços dela", "parou_no_meio"));
        for trecho in [
            o_que_houve,
            "a peça \"Filtro \"novo\"\"",
            "Aqui, a peça e os preços dela continuam como estavam.",
            "rquive esta pendência primeiro e depois confira a ficha dela em Peças: assim o que você acertar nela não \
             muda mais tarde.",
        ] {
            assert!(p.detalhe.contains(trecho), "{trecho}: {}", p.detalhe);
        }
        assert_eq!(p.detalhe.contains("ligue-o"), o_que_houve == "parou de chegar", "{}", p.detalhe);
        assert_eq!(revenda(&b), revenda(&base));
    }
}

/// A nota de compra que parou no meio porque o caixa saiu da loja ou voltou de uma cópia, também quando só chegaram os
/// itens, ou o começo dela não se lê. Grande ou pequena, ela não é uma "mudança de preços". Arquivada, nada promete.
#[test]
fn a_nota_de_compra_que_parou_no_meio_diz_o_que_fazer() {
    let (_pasta, mut s, base, lista) = loja_que_importou("nota-parou");
    let origem = s.banco_para_teste().dispositivo.clone();
    let nota = lista.iter().rfind(|x| x.tabela == "compra").unwrap();
    let fornecedor: String =
        um(s.banco_para_teste(), &format!("SELECT nome FROM pessoa WHERE id = '{}'", dado(nota, "fornecedor_id")));
    let da_nota: Vec<Alteracao> = lista.iter().filter(|x| x.operacao_id == nota.operacao_id).cloned().collect();
    let antes: Vec<Alteracao> = lista.iter().filter(|x| x.seq < nota.seq).cloned().collect();
    let inteira = format!("a nota de compra {}, de {fornecedor},", dado(nota, "numero"));
    // (o que chega dela, estragar o começo, o total que ela diz ter, como o texto a chama)
    let casos = [
        (0..2, false, da_nota.len() as i64, inteira.as_str()),
        (0..2, false, 900, inteira.as_str()),
        (0..2, true, da_nota.len() as i64, "uma nota de compra"),
        (1..3, false, 900, "uma nota de compra"),
    ];
    for (chega, estragar, total, como_se_chama) in casos {
        for o_que_houve in
            ["saiu da loja antes de mandar tudo.", "voltou de uma cópia de segurança, e o resto não vem mais."]
        {
            let mut b = Banco::em_memoria().unwrap();
            levar(&base, &mut b);
            for l in antes.chunks(LOTE as usize) {
                lote_com_cursor(&mut b, &origem, l);
            }
            let mut partes = da_nota[chega.clone()].to_vec();
            if estragar {
                partes[0].dados = Some("{".into());
            }
            partes.iter_mut().for_each(|x| x.marca.total = total);
            lote_com_cursor(&mut b, &origem, &partes);
            assert_eq!(estados(&b), (2, 0));
            if o_que_houve.starts_with("saiu") {
                retirar_caixa(&b.conn, &origem, "vendido", "Ana").unwrap();
            } else {
                super::grupo::recomecou(&b.conn, &origem).unwrap();
                b.conn.execute("UPDATE sync_par SET completo_em = '2099-01-01T00:00:00Z'", []).unwrap();
            }
            let p = da_lista(&b).pop().unwrap();
            assert_eq!((p.o_que.as_str(), p.motivo.as_str()), ("Nota de compra", "parou_no_meio"));
            assert_eq!(
                p.detalhe,
                format!(
                    "O caixa que mandava {como_se_chama} {o_que_houve} Ela ainda não aparece em Compras aqui. Arquive \
                     esta pendência primeiro e depois importe o XML dela em Compras: assim a nota não entra duas vezes."
                )
            );
            arquivar_pendencia(&b.conn, &p.alteracao_id, "importada de novo", "u").unwrap();
            let depois = da_lista(&b).pop().unwrap();
            assert_eq!((depois.o_que.as_str(), depois.detalhe.contains("foi arquivada")), ("Nota de compra", true));
            assert!(!depois.detalhe.contains("preço"), "{}", depois.detalhe);
        }
    }
}

/// Separar um cadastro do outro custa conforme o tamanho dele, e não conforme tudo o que a loja já mexeu nas configurações
/// e nas pessoas que usam o Rustinho: a importação faz isso a cada peça.
#[test]
fn separar_um_cadastro_nao_depende_do_que_a_loja_ja_fez() {
    let trabalho = |antigas: i64| {
        let (mut a, _, ids) = loja(1);
        a.conn
            .execute(
                "WITH RECURSIVE k (i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM k WHERE i < ?1)
                 INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, ordem)
                 SELECT 'antiga-' || i, 'config', json_array('antiga-' || i), 'gravar', '{}', 'x', '2026', i FROM k",
                [antigas],
            )
            .unwrap();
        let sql = format!("UPDATE produto_preco SET preco = 2500 WHERE produto_id = '{}'", ids[0]);
        let desde = seq_maxima(&a.conn).unwrap();
        a.conn.execute_batch("BEGIN").unwrap();
        a.conn.execute(&sql, []).unwrap();
        let n = instrucoes(&mut a, |a| crate::dados::operacao_inteira::separar(&a.conn).unwrap());
        a.conn.execute_batch("COMMIT").unwrap();
        let partes = registro(&a, desde);
        assert!(partes.len() >= 2 && partes.iter().all(|x| x.marca.total == partes.len() as i64), "{partes:?}");
        n
    };
    let (menor, maior) = (trabalho(10), trabalho(20_000));
    assert!(maior <= menor + 2, "com 10 antigas, {menor}; com 20 mil, {maior}");
}

// ----------------------------------------------------------------------------------- o que se diz depois de arquivar (R2)

fn textos_das_partes(b: &Banco) -> Vec<(String, String)> {
    let mut c = b.conn.prepare("SELECT DISTINCT estado, detalhe FROM sync_pendencia ORDER BY 1, 2").unwrap();
    let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
    l.collect::<Result<_, _>>().unwrap()
}

/// Arquivada a mudança que parou no meio, nada nela promete o que já não vai acontecer: nem na lista, nem no histórico, nem
/// em parte nenhuma guardada, nem no resto que ainda chegar.
#[test]
fn a_mudanca_arquivada_no_meio_nao_promete_mais_nada() {
    let (mut a, u, _) = loja(4);
    let mut b = outro_caixa(&a);
    let partes = aplicar_a_tabela(&mut a, &u, 10_000);
    lote_com_cursor(&mut b, &a.dispositivo, &partes[..3]);
    envelhecer(&b, 25);
    let p = da_lista(&b).pop().unwrap();
    arquivar_pendencia(&b.conn, &p.alteracao_id, "não vem mais", &u).unwrap();
    let conferir = |b: &Banco, quando: &str| {
        assert_eq!(
            textos_das_partes(b),
            [("arquivada_manual".to_string(), espera::TEXTO_ARQUIVADA_NO_MEIO.to_string())],
            "{quando}"
        );
        let lista = da_lista(b);
        assert_eq!(lista.len(), 1, "{quando}");
        let p = &lista[0];
        assert_eq!((p.estado.as_str(), p.motivo.as_str()), ("arquivada_manual", "parou_no_meio"), "{quando}");
        assert_eq!((p.texto_motivo.as_str(), p.pode_arquivar), ("Parou no meio do caminho", false), "{quando}");
        assert!(p.detalhe.contains("foi arquivada") && !p.detalhe.contains("quando"), "{quando}: {}", p.detalhe);
        let encerrada = historico_da_troca(&b.conn, 10).unwrap().encerradas.remove(0);
        assert_eq!(
            (encerrada.o_que.as_str(), encerrada.texto_motivo.as_str()),
            ("Mudança de preços", "Parou no meio do caminho"),
            "{quando}"
        );
    };
    conferir(&b, "ao arquivar");
    let antes = revenda(&b);
    lote_com_cursor(&mut b, &a.dispositivo, &partes[3..]);
    conferir(&b, "com o resto que chegou depois");
    assert_eq!((revenda(&b), estados(&b)), (antes, (0, 0)));
}

/// A que não pôde entrar, arquivada: a parte que falhou conserva o motivo, e as outras não dizem que ainda esperam.
#[test]
fn a_mudanca_recusada_e_arquivada_conserva_o_motivo_e_nao_diz_que_espera() {
    let (mut a, u, _) = loja(4);
    let mut b = outro_caixa(&a);
    let mut partes = aplicar_a_tabela(&mut a, &u, 10_000);
    partes[2].dados = Some("[]".into());
    let (resto, chegam) = partes.split_last().unwrap();
    lote_com_cursor(&mut b, &a.dispositivo, chegam);
    lote_com_cursor(&mut b, &a.dispositivo, std::slice::from_ref(resto));
    let p = da_lista(&b).pop().unwrap();
    assert_eq!((p.motivo.as_str(), p.alteracao_id.as_str()), ("invalida", partes[2].id.as_str()));
    arquivar_pendencia(&b.conn, &p.alteracao_id, "estragada", &u).unwrap();
    let depois = da_lista(&b).pop().unwrap();
    assert_eq!((depois.motivo, depois.detalhe), (p.motivo, p.detalhe.clone()));
    let guardada = ("arquivada_manual".to_string(), TEXTO_MUDANCA_GUARDADA.to_string());
    let mut esperado = vec![guardada, ("arquivada_manual".to_string(), p.detalhe)];
    esperado.sort();
    assert_eq!(textos_das_partes(&b), esperado);
}

/// A recusada que o gerente arquivou antes de chegar o fim dela: o que ainda chega fica arquivado também, sem dizer que
/// espera nem que "parou no meio" (ela não parou: uma parte não pôde entrar).
#[test]
fn o_resto_da_mudanca_recusada_e_arquivada_nao_diz_que_espera() {
    let (mut a, u, _) = loja(4);
    let mut b = outro_caixa(&a);
    let mut partes = aplicar_a_tabela(&mut a, &u, 10_000);
    // Uma posição fora da conta: recusada na hora, antes de o resto chegar.
    partes[2].marca.posicao = partes[2].marca.total + 1;
    let (chegam, resto) = partes.split_at(4);
    lote_com_cursor(&mut b, &a.dispositivo, chegam);
    let p = da_lista(&b).pop().unwrap();
    assert_eq!((p.estado.as_str(), p.motivo.as_str()), ("pendente", "invalida"));
    arquivar_pendencia(&b.conn, &p.alteracao_id, "estragada", &u).unwrap();
    let ao_arquivar = textos_das_partes(&b);
    assert_eq!(ao_arquivar.len(), 2, "{ao_arquivar:?}");
    lote_com_cursor(&mut b, &a.dispositivo, resto);
    assert_eq!((textos_das_partes(&b), estados(&b)), (ao_arquivar, (0, 0)));
    assert_eq!(quantos(&b, "sync_pendencia"), partes.len() as i64);
}

/// A de antes de atualizar o Rustinho, arquivada: não diz mais que "vai ser recebida de novo".
#[test]
fn a_de_antes_da_atualizacao_arquivada_nao_diz_que_vem_de_novo() {
    let (a, _, _) = loja(1);
    let mut b = outro_caixa(&a);
    let mut solta = registro(&a, 0).into_iter().find(|x| x.tabela == "produto").unwrap();
    for (id, motivo) in [("versao", "incompativel_esquema"), ("ruim", "invalida")] {
        solta.id = id.into();
        super::aplicacao::guardar_pendencia(&b.conn, &a.dispositivo, &solta, motivo, "teste").unwrap();
    }
    b.conn.execute("UPDATE sync_pendencia SET esquema = 1", []).unwrap();
    receber_de_novo(&mut b.conn).unwrap();
    // Uma o gerente arquiva logo; a outra, depois do prazo.
    arquivar_pendencia(&b.conn, "ruim", "não interessa", "u").unwrap();
    envelhecer(&b, 25);
    arquivar_pendencia(&b.conn, "versao", "não vem", "u").unwrap();
    assert_eq!(textos_das_partes(&b), [("arquivada_manual".to_string(), TEXTO_NAO_VOLTA_ARQUIVADA.to_string())]);
}

// ----------------------------------------------------------------------------- a que chegou e espera uma folga (R6, R3)

/// Alguém no balcão, noutra linha de execução, à espera do banco (até ser solto).
fn alguem_no_balcao(caminho: &Path) -> vez::NoBalcao {
    let caminho = caminho.to_path_buf();
    thread::spawn(move || vez::no_balcao(&abrir_conexao(&caminho).unwrap()).unwrap()).join().unwrap()
}

/// Um caixa em arquivo que recebeu inteira uma mudança grande, com o balcão ocupado: ela deu a vez, e espera.
fn a_que_espera_uma_folga(nome: &str, partes: i64) -> (Pasta, Banco, Banco) {
    let pasta = Pasta::nova(nome);
    let (mut a, _, ids) = loja(1);
    let mut b = Banco::abrir(&pasta.banco()).unwrap();
    levar(&a, &mut b);
    let lista = mudanca_de(&mut a, &ids[0], 2000, partes);
    let (ultimo, resto) = lista.split_at(lista.len() - 100);
    for l in ultimo.chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &a.dispositivo, l);
    }
    let ocupado = alguem_no_balcao(&pasta.banco());
    thread::sleep(super::grupo::paciencia(99) + Duration::from_millis(50));
    lote_com_cursor(&mut b, &a.dispositivo, resto);
    drop(ocupado);
    assert_eq!((revenda(&b), estados(&b)), (vec![(1800, false)], (partes, 0)));
    (pasta, a, b)
}

/// A mudança que já chegou inteira não "está chegando aos poucos": a linha do caixa diz que ela chegou, que entra quando o
/// balcão tiver uma folga e por qual preço se vende até lá. Não é um defeito: não vai para a lista do gerente, por mais que
/// demore, e quem tenta arquivá-la lê a mesma coisa. Depois de entrar, nada disso aparece.
#[test]
fn a_mudanca_que_espera_uma_folga_diz_que_ja_chegou() {
    let (_pasta, a, mut b) = a_que_espera_uma_folga("folga", 1200);
    let compativel = "UPDATE sync_par SET esquema = ?1, compativel_em = ?2";
    b.conn.execute(compativel, params![estrutura::versao_da_estrutura() as i64, tempo::agora()]).unwrap();
    let do_caixa = |b: &Banco| {
        caixas_conhecidos(&b.conn).unwrap().into_iter().find(|c| c.dispositivo == a.dispositivo).unwrap().texto
    };
    assert_eq!(do_caixa(&b), TEXTO_MUDANCA_CHEGOU);
    for trecho in ["já chegou inteira", "uma folga", "as vendas saem pelos preços de antes"] {
        assert!(TEXTO_MUDANCA_CHEGOU.contains(trecho));
    }
    envelhecer(&b, 48);
    assert_eq!((da_lista(&b).len(), pendencias_a_olhar(&b.conn).unwrap()), (0, (0, 0)));
    assert_eq!(do_caixa(&b), TEXTO_MUDANCA_CHEGOU);
    let uma: String = um(&b, "SELECT alteracao_id FROM sync_pendencia WHERE grupo_posicao = 77");
    let e = arquivar_pendencia(&b.conn, &uma, "x", "u").unwrap_err();
    assert!(e.to_string().contains(TEXTO_JA_CHEGOU), "{e}");
    assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 1200);
    assert_eq!(retrato(&b), retrato(&a));
    assert!(!do_caixa(&b).contains("mudança"), "{}", do_caixa(&b));
}

pub(super) fn partes_lidas(f: impl FnOnce()) -> usize {
    ganchos_de_teste::PARTES_LIDAS.with(|n| n.set(0));
    f();
    ganchos_de_teste::PARTES_LIDAS.with(|n| n.get())
}

/// A nova tentativa só grava: não lê de novo as partes, que já estão conferidas na memória. Se o banco mudou no meio, aí
/// sim confere tudo outra vez, e vale o que está nele. Quando ela não espera mais, a memória fica livre.
#[test]
fn a_nova_tentativa_nao_le_as_partes_de_novo() {
    let (_pasta, a, mut b) = a_que_espera_uma_folga("tentar", 1200);
    assert_eq!(na_memoria(&b.conn), 1);
    let lidas = partes_lidas(|| assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 1200));
    assert_eq!((lidas, na_memoria(&b.conn)), (0, 0));
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));

    // No intervalo, apareceu uma pendência de que ela depende.
    let (_pasta, a, mut b) = a_que_espera_uma_folga("tentar-mudou", 1200);
    let mut outra = registro(&a, 0).into_iter().rfind(|x| x.tabela == "produto_preco").unwrap();
    (outra.id, outra.operacao_id, outra.marca) = ("outra".into(), None, Marca::default());
    super::aplicacao::guardar_pendencia(&b.conn, "x", &outra, "invalida", "teste").unwrap();
    let lidas = partes_lidas(|| assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0));
    assert_eq!((lidas, revenda(&b), estados(&b)), (1200, vec![(1800, false)], (0, 1201)));
    assert_eq!(na_memoria(&b.conn), 0);

    // Entrou ou saiu por outro caminho: a memória não fica com ela.
    let (_pasta, _a, mut b) = a_que_espera_uma_folga("tentar-saiu", 1200);
    b.conn.execute("UPDATE sync_pendencia SET estado = 'arquivada_manual'", []).unwrap();
    let lidas = partes_lidas(|| assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0));
    assert_eq!((lidas, na_memoria(&b.conn)), (0, 0));

    // Uma parte dela já não está guardada como estava: a cópia da memória não entra sozinha por cima disso.
    let (_pasta, _a, mut b) = a_que_espera_uma_folga("tentar-faltou", 1200);
    b.conn.execute("UPDATE sync_pendencia SET estado = 'arquivada_manual' WHERE grupo_posicao = 77", []).unwrap();
    assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0);
    assert_eq!((revenda(&b), estados(&b), na_memoria(&b.conn)), (vec![(1800, false)], (1199, 0), 0));
}

/// Duas mudanças grandes à espera da mesma folga: uma não tira a outra da memória, e nenhuma é lida de novo. A memória tem
/// um limite, mas uma mudança sozinha cabe sempre.
#[test]
fn duas_mudancas_que_esperam_ficam_as_duas_na_memoria() {
    let (pasta, mut a, mut b) = a_que_espera_uma_folga("duas", 1200);
    let p: String = um(&a, "SELECT id FROM produto");
    let segunda = mudanca_de(&mut a, &p, 2100, 1300);
    let ocupado = alguem_no_balcao(&pasta.banco());
    thread::sleep(super::grupo::paciencia(99) + Duration::from_millis(50));
    for l in segunda.chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &a.dispositivo, l);
    }
    assert_eq!((estados(&b), na_memoria(&b.conn)), ((2500, 0), 2));
    let mais_uma = partes_lidas(|| assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0));
    drop(ocupado);
    // (A que já deu a vez duas vezes descansa um pouco antes de tentar de novo.)
    let mut entraram = 0;
    let lidas = partes_lidas(|| {
        let prazo = Instant::now() + Duration::from_secs(120);
        while entraram < 2500 && Instant::now() < prazo {
            entraram += entrar_as_que_chegaram(&mut b.conn).unwrap();
            thread::sleep(Duration::from_millis(50));
        }
    });
    assert_eq!((mais_uma, lidas, entraram, na_memoria(&b.conn)), (0, 0, 2500, 0));
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
    let cabe = super::grupo::cabe_na_memoria;
    assert_eq!([cabe(0, 10_000_000), cabe(50_000, 50_000), cabe(100_000, 100_000)], [true, true, false]);
}

/// O motor de verdade, com a troca desligada e sem ninguém pedir nada: a mudança que ficou para depois entra sozinha.
#[test]
fn o_motor_poe_a_mudanca_que_ficou_para_depois() {
    let (pasta, a, b) = a_que_espera_uma_folga("motor", 1200);
    let mut motor = Motor::iniciar(pasta.banco(), 0, 0);
    let prazo = Instant::now() + Duration::from_secs(120);
    while estados(&b) != (0, 0) && Instant::now() < prazo {
        thread::sleep(Duration::from_millis(50));
    }
    assert!(motor.encerrar(Duration::from_secs(60)));
    assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
}

// ------------------------------------------------------------------------------------------ o custo de perguntar (R7)

/// Os avisos do dia, a lista dos caixas, a das pendências, o histórico e cada volta da troca, com uma mudança à espera: o
/// trabalho do banco é o mesmo para 400 e para 4 mil partes, esteja ela chegando ou parada (nas três histórias). Contado
/// em operações do banco, que não dependem da pressa do computador.
#[test]
fn perguntar_pelas_mudancas_que_esperam_nao_depende_do_tamanho_delas() {
    let trabalho = |partes: i64| -> Vec<(&'static str, u64)> {
        let _grandes = todas_sao_grandes();
        let pasta = Pasta::nova("perguntar");
        let (mut a, _, ids) = loja(1);
        let mut b = Banco::abrir(&pasta.banco()).unwrap();
        levar(&a, &mut b);
        let mut lista = mudanca_de(&mut a, &ids[0], 2000, partes);
        // Falta uma do meio: a primeira e a última já chegaram.
        lista.remove(lista.len() / 2);
        for l in lista.chunks(LOTE as usize) {
            lote_com_cursor(&mut b, &a.dispositivo, l);
        }
        // Ao abrir o Rustinho, conta-se uma vez; daí em diante, não mais.
        assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0);
        b.conn
            .execute(
                "UPDATE sync_par SET esquema = ?1, compativel_em = ?2",
                params![estrutura::versao_da_estrutura() as i64, tempo::agora()],
            )
            .unwrap();
        let mut contas = Vec::new();
        let mut contar = |b: &mut Banco, como: &'static str, paradas: usize| {
            let n = instrucoes(b, |b| {
                assert_eq!(avisos::do_dia(&b.conn).unwrap().iter().filter(|x| x.id == "pendencias").count(), paradas);
                assert_eq!(da_lista(b).len(), paradas, "{como}");
                assert_eq!(unica_pendente(&b.conn).unwrap().is_some(), paradas == 1, "{como}");
                assert!(caixas_conhecidos(&b.conn).is_ok() && historico_da_troca(&b.conn, 50).is_ok());
                assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0);
            });
            contas.push((como, n));
        };
        contar(&mut b, "chegando", 0);
        envelhecer(&b, 25);
        contar(&mut b, "sem notícia", 1);
        super::grupo::recomecou(&b.conn, &a.dispositivo).unwrap();
        b.conn.execute("UPDATE sync_par SET completo_em = '2099-01-01T00:00:00Z'", []).unwrap();
        contar(&mut b, "voltou de uma cópia", 1);
        b.conn.execute("UPDATE sync_pendencia SET origem = ?1", [&a.dispositivo]).unwrap();
        retirar_caixa(&b.conn, &a.dispositivo, "vendido", "Ana").unwrap();
        contar(&mut b, "saiu da loja", 1);
        contas
    };
    let (menor, maior) = (trabalho(400), trabalho(4000));
    for ((como, n), (_, m)) in menor.iter().zip(&maior) {
        assert!(m * 100 < n * 115, "{como}: com 400 partes, {menor:?}; com 4 mil, {maior:?}");
    }
}

// ------------------------------------------------------------------------------------- a que não pode entrar (R9 e R4)

/// Conta quantas partes viraram pendência a cada vez que a gravação ficou presa, e mostra que entre uma e outra o banco
/// ficou livre e quem estava no balcão passou.
fn guardar_aos_pedacos(pasta: &Pasta, b: &mut Banco, f: impl FnOnce(&mut Banco)) -> Vec<i64> {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;
    let pendentes = Rc::new(RefCell::new(vec![0i64]));
    let no_balcao = Rc::new(RefCell::new(None));
    let passaram = Rc::new(Cell::new(0));
    let (lista, chegou, caminho) = (pendentes.clone(), no_balcao.clone(), pasta.banco());
    ganchos_de_teste::ENTRE_PEDACOS.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |c| {
            assert!(c.is_autocommit(), "fora de qualquer transação");
            let outra = abrir_conexao(&caminho).unwrap();
            outra.busy_timeout(Duration::ZERO).unwrap();
            outra.execute_batch("BEGIN IMMEDIATE; ROLLBACK").expect("a gravação está livre");
            let sql = "SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'pendente'";
            lista.borrow_mut().push(outra.query_row(sql, [], |l| l.get(0)).unwrap());
            *chegou.borrow_mut() = Some(alguem_no_balcao(&caminho));
        }));
    });
    // Quem está no balcão só sai quando alguém espera por ele: se ninguém esperasse, ninguém passaria.
    let (saiu, contar) = (no_balcao, passaram.clone());
    vez::no_teste::AO_ESPERAR.with(|g| {
        *g.borrow_mut() = Some(Box::new(move || {
            contar.set(contar.get() + saiu.borrow_mut().take().map_or(0, |_| 1));
        }));
    });
    f(b);
    ganchos_de_teste::ENTRE_PEDACOS.with(|g| g.borrow_mut().take());
    vez::no_teste::AO_ESPERAR.with(|g| g.borrow_mut().take());
    let mut pendentes = pendentes.borrow().clone();
    assert_eq!(passaram.get(), pendentes.len() - 1, "a cada pedaço, quem estava no balcão passou");
    pendentes.push(estados(b).1);
    pendentes.windows(2).map(|p| p[1] - p[0]).collect()
}

/// Uma mudança grande que não pode entrar vira uma pendência aos poucos: nem ao ser conferida depois do lote, nem quando a
/// parte estragada aparece no próprio lote, a gravação fica presa pelo tamanho dela inteira.
#[test]
fn a_mudanca_grande_recusada_e_guardada_aos_pedacos() {
    const PARTES: i64 = 3500;
    for (como, da_transacao) in [("conferida depois do lote", 1000), ("estragada no lote", 1000 + LOTE)] {
        let pasta = Pasta::nova("recusada");
        let (mut a, u, ids) = loja(1);
        let mut b = Banco::abrir(&pasta.banco()).unwrap();
        levar(&a, &mut b);
        let mut lista = mudanca_de(&mut a, &ids[0], 2000, PARTES);
        let ruim = if da_transacao == 1000 { 1700 } else { PARTES as usize - 1 };
        let certa = lista[ruim].clone();
        if da_transacao == 1000 {
            lista[ruim].dados = Some("[]".into());
        } else {
            lista[ruim].marca.posicao = 0;
        }
        // Tudo menos o último lote.
        let ultimo = (lista.len() - 1) / LOTE as usize * LOTE as usize;
        for l in lista[..ultimo].chunks(LOTE as usize) {
            lote_com_cursor(&mut b, &a.dispositivo, l);
        }
        assert_eq!(estados(&b), (ultimo as i64, 0), "{como}");
        let pedacos = guardar_aos_pedacos(&pasta, &mut b, |b| {
            lote_com_cursor(b, &a.dispositivo, &lista[ultimo..]);
        });
        assert!(pedacos.len() >= 4 && pedacos.iter().all(|n| *n <= da_transacao), "{como}: {pedacos:?}");
        assert_eq!((estados(&b), revenda(&b)), ((0, PARTES), vec![(1800, false)]), "{como}");
        let p = da_lista(&b);
        assert_eq!((p.len(), p[0].alteracao_id.as_str(), p[0].motivo.as_str()), (1, certa.id.as_str(), "invalida"));
        // De minuto em minuto ela é tentada de novo: igual, não regrava as partes.
        let mudadas = |b: &Banco| um::<i64>(b, "SELECT total_changes()");
        let antes = mudadas(&b);
        assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 0, "{como}");
        assert!(mudadas(&b) - antes < 20, "{como}: regravou {} linhas", mudadas(&b) - antes);
        if da_transacao == 1000 {
            // Com a parte certa, entra inteira.
            b.conn
                .execute("UPDATE sync_pendencia SET dados = ?2 WHERE alteracao_id = ?1", params![certa.id, certa.dados])
                .unwrap();
            assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 1);
            assert_eq!((retrato(&b), estados(&b)), (retrato(&a), (0, 0)));
        } else {
            arquivar_pendencia(&b.conn, &p[0].alteracao_id, "estragada", &u).unwrap();
            assert_eq!(estados(&b), (0, 0));
        }
    }
}

/// O Rustinho fecha enquanto guarda as partes da mudança recusada: ela já é uma pendência só, com o motivo certo, não
/// aparece duas vezes, e a volta seguinte da troca guarda o resto.
#[test]
fn a_queda_enquanto_guarda_a_recusada_nao_deixa_partes_esquecidas() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let mut lista = mudanca_de(&mut a, &ids[0], 2000, 3500);
    lista[1700].dados = Some("[]".into());
    let mut vezes = 0;
    ganchos_de_teste::ENTRE_PEDACOS.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |_| {
            vezes += 1;
            assert!(vezes < 3, "a queda");
        }));
    });
    let caiu = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for l in lista.chunks(LOTE as usize) {
            lote_com_cursor(&mut b, &a.dispositivo, l);
        }
    }));
    ganchos_de_teste::ENTRE_PEDACOS.with(|g| *g.borrow_mut() = None);
    assert!(caiu.is_err());
    let (esperam, pendentes) = estados(&b);
    assert!(esperam > 0 && pendentes > 1000, "{esperam} e {pendentes}");
    envelhecer(&b, 48);
    let conferir = |b: &Banco| {
        let p = da_lista(b);
        assert_eq!(
            (p.len(), p[0].alteracao_id.as_str(), p[0].motivo.as_str()),
            (1, lista[1700].id.as_str(), "invalida")
        );
        assert_eq!(pendencias_a_olhar(&b.conn).unwrap().0, 1);
    };
    conferir(&b);
    // Se o gerente a arquiva nesse meio-tempo, vai inteira, e nenhuma parte continua dizendo que espera.
    b.conn.execute_batch("BEGIN").unwrap();
    arquivar_pendencia(&b.conn, &lista[1700].id, "estragada", "u").unwrap();
    let mut textos = textos_das_partes(&b);
    textos.retain(|(estado, detalhe)| {
        (estado.as_str(), detalhe.as_str()) != ("arquivada_manual", TEXTO_MUDANCA_GUARDADA)
    });
    assert_eq!((textos.len(), estados(&b)), (1, (0, 0)), "só a que falhou diz outra coisa: {textos:?}");
    b.conn.execute_batch("ROLLBACK").unwrap();
    assert_eq!(entrar_as_que_chegaram(&mut b.conn).unwrap(), 0);
    conferir(&b);
    assert_eq!((estados(&b), revenda(&b)), ((0, 3500), vec![(1800, false)]));
}

/// Dentro da mudança grande, uma linha aponta para outra que a própria mudança apagou: ela não entra, e nada muda.
#[test]
fn a_mudanca_grande_confere_as_ligacoes_entre_as_tabelas() {
    let _grandes = todas_sao_grandes();
    let (mut a, u, _) = loja(1);
    let mut b = outro_caixa(&a);
    let (antes, d) = (retrato(&b), a.dispositivo.clone());
    let mut partes = mudanca(&mut a, |c| {
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Peça nova".into();
        f.custo = "10,00".into();
        produtos::salvar(c, &d, &u, &f).unwrap();
    });
    // A peça nasce, ganha os preços e é apagada na mesma mudança: os preços ficariam sem ela.
    let peca = partes.iter().find(|x| x.tabela == "produto").unwrap().clone();
    let total = partes.len() as i64 + 1;
    partes.push(Alteracao {
        id: "apagou".into(),
        operacao: "apagar".into(),
        dados: None,
        base: Some(peca.id.clone()),
        ordem: peca.ordem + 1,
        seq: partes.last().unwrap().seq + 1,
        marca: Marca { posicao: total, ..peca.marca },
        ..peca
    });
    partes.iter_mut().for_each(|p| p.marca.total = total);
    let r = lote_com_cursor(&mut b, &a.dispositivo, &partes);
    assert_eq!((r.novas, r.pendentes), (0, 1));
    assert_eq!((retrato(&b), estados(&b)), (antes, (0, total)));
    assert_eq!(da_lista(&b)[0].detalhe, TEXTO_LOTE_FALTA_DEPENDENCIA);
    assert_eq!(quantos(&b, "produto"), 1);
}

/// A mudança grande traz a versão que alguém fez em cima da que tinha perdido: a diferença que o gerente ia decidir já foi
/// vista, e sai da lista junto com a entrada dela.
#[test]
fn a_mudanca_grande_que_entra_fecha_a_diferenca_que_ela_resolve() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    let preco = lista.iter().find(|x| x.tabela == "produto_preco").unwrap();
    b.conn
        .execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             VALUES ('produto_preco', ?1, 'outra', ?2, '', '2026', 'registro')",
            params![preco.chave, preco.base],
        )
        .unwrap();
    let (resto, ultima) = lista.split_at(1199);
    for l in resto.chunks(LOTE as usize) {
        lote_com_cursor(&mut b, &a.dispositivo, l);
    }
    assert_eq!(conflitos_abertos(&b.conn).unwrap(), 1, "enquanto ela não entra, a diferença continua");
    lote_com_cursor(&mut b, &a.dispositivo, ultima);
    assert_eq!((retrato(&b), conflitos_abertos(&b.conn).unwrap()), (retrato(&a), 0));
}

/// Ao tentar de novo as pendências, o que depende de uma mudança grande espera por ela (não entra na frente), e entra na
/// mesma chamada, logo depois dela.
#[test]
fn ao_reaplicar_quem_depende_da_mudanca_grande_entra_logo_depois_dela() {
    let (mut a, _, ids) = loja(1);
    let mut b = outro_caixa(&a);
    let mut lista = mudanca_de(&mut a, &ids[0], 2000, 1200);
    lista[7].incompativel = Some("teste".into());
    // Outra mudança do mesmo preço, sozinha, feita em cima dela.
    a.conn.execute("UPDATE produto_preco SET preco = 2500 WHERE produto_id = ?1 AND tabela = 2", [&ids[0]]).unwrap();
    let depois = registro(&a, lista.last().unwrap().seq).pop().unwrap();
    assert_eq!(depois.marca.total, 0);
    for l in lista.chunks(LOTE as usize).chain([std::slice::from_ref(&depois)]) {
        lote_com_cursor(&mut b, &a.dispositivo, l);
    }
    assert_eq!(estados(&b), (0, 1201));
    let (avisar, na_frente) = std::sync::mpsc::channel();
    let id = depois.id.clone();
    ganchos_de_teste::ANTES_DE_GRAVAR_A_GRANDE.with(|g| {
        *g.borrow_mut() = Some(Box::new(move |c| avisar.send(super::aplicacao::ja_vista(c, &id).unwrap()).unwrap()));
    });
    assert_eq!(reaplicar_pendencias(&mut b.conn).unwrap(), 2, "as duas, na mesma chamada");
    assert_eq!(na_frente.recv(), Ok(false), "a que depende não entrou antes");
    assert_eq!((retrato(&b), revenda(&b), estados(&b)), (retrato(&a), vec![(2500, false)], (0, 0)));
}
