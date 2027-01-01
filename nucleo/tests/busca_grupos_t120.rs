//! T120 C. Uma peça pertence ao primeiro filtro que a aceita na lista completa.
#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::{id, Loja};
use rustinho_nucleo::recuperacao::lembranca;
use serde_json::{json, Value};

fn cadastrar(l: &mut Loja, nome: &str, estoque: &str, manual: bool) -> String {
    let produto = l.peca(nome, "10", "18", estoque);
    let c = l.conexao();
    c.execute("UPDATE produto SET estoque_minimo=2000 WHERE id=?1", [&produto]).unwrap();
    let n = c
        .execute("UPDATE produto_preco SET protegido=?1 WHERE produto_id=?2", rusqlite::params![manual, produto])
        .unwrap();
    assert!(n > 0);
    produto
}

fn pagina(l: &mut Loja, grupos: &[&str], vistas: &[String], ordem: &str) -> Value {
    l.ok(
        "produtos_buscar",
        json!({"texto":"filtro","limite":5,"organizacao":{
            "grupos":grupos,"precoManual":true,"noMinimo":true,"semEstoque":true,"vistas":vistas,"ordem":ordem
        }}),
    )
}

#[test]
fn t120_c_sugestao_utiliza_a_mesma_chave_da_lista() {
    let mut l = Loja::nova("t120-c-chave");
    cadastrar(&mut l, "Filtro Zeta × Álfa", "1", true);
    cadastrar(&mut l, "Filtro Zeta B", "1", true);
    let itens = pagina(&mut l, &["manual", "minimo"], &[], "az");
    assert_eq!(itens["itens"][0]["nomeNormalizado"], "filtro zeta alfa");
    assert_eq!(itens["itens"][1]["nomeNormalizado"], "filtro zeta b");
}

#[test]
fn t120_c_uniao_antes_da_paginacao_e_inversao_do_primeiro_grupo() {
    let mut l = Loja::nova("t120-c-grupos");
    for i in 0..6 {
        cadastrar(&mut l, &format!("Filtro A{i}"), "5", true);
    }
    let ambos = cadastrar(&mut l, "Filtro B", "2", true);
    let baixo = cadastrar(&mut l, "Filtro C", "1", false);
    let zero = cadastrar(&mut l, "Filtro D", "0", false);
    cadastrar(&mut l, "Filtro E", "8", false);
    cadastrar(&mut l, "Outra peça", "0", true);
    let combinado = pagina(&mut l, &[], &[], "az");
    assert_eq!(combinado["totalFiltrado"], 1);
    assert_eq!(id(&combinado["itens"][0]), ambos);
    for grupos in [["manual", "minimo", "sem"], ["minimo", "sem", "manual"]] {
        let mut vistas = Vec::new();
        let mut encontrados = Vec::new();
        for i in 0..2 {
            let p = pagina(&mut l, &grupos, &vistas, "az");
            assert_eq!(p["totalFiltrado"], 9, "{p}");
            assert_eq!(p["foraDosFiltros"], 1);
            assert_eq!(p["temMais"], i == 0);
            for item in p["itens"].as_array().unwrap() {
                let produto = id(item);
                assert!(!vistas.contains(&produto), "{produto} repetido");
                let grupo = if produto == ambos {
                    grupos[0]
                } else if produto == baixo {
                    "minimo"
                } else if produto == zero {
                    "sem"
                } else {
                    "manual"
                };
                assert_eq!(item["grupo"], grupo, "{item}");
                assert!(item["bloco"].as_str().is_some_and(|s| !s.is_empty()));
                encontrados.push((
                    grupos.iter().position(|g| *g == grupo).unwrap(),
                    item["nome"].as_str().unwrap().to_string(),
                ));
                vistas.push(produto);
            }
            assert_eq!(p["lidas"], vistas.len());
        }
        assert_eq!(vistas.len(), 9);
        assert!(encontrados.windows(2).all(|w| w[0] <= w[1]), "{encontrados:?}");
        assert_eq!(vistas.iter().position(|id| id == &ambos), Some(if grupos[0] == "manual" { 6 } else { 0 }));
        for ordem in ["dia", "entrada", "ambos"] {
            let p = pagina(&mut l, &grupos, &[], ordem);
            assert_eq!(p["itens"][0]["grupo"], grupos[0]);
            assert!(p["itens"][0]["bloco"].as_str().unwrap().contains(" · "));
        }
    }
}

#[test]
fn t120_c_filtros_do_inicio_vazios_ou_com_texto_coincidem_com_pecas() {
    let mut l = Loja::nova("t120-c-inicio");
    for i in 0..7 {
        cadastrar(&mut l, &format!("Roda {i}"), "0", false);
    }
    let baixo = cadastrar(&mut l, "Roda no mínimo", "2", true);
    cadastrar(&mut l, "Roda cheia", "9", false);
    let codigo: String =
        l.conexao().query_row("SELECT codigo FROM produto WHERE id=?1", [&baixo], |r| r.get(0)).unwrap();
    for (filtros, total) in [(vec!["sem"], 7), (vec!["minimo"], 1), (vec!["sem", "minimo"], 8)] {
        for t in ["", "roda"] {
            let inicio =
                l.ok("busca_universal", json!({"lista":"pecas","filtros":filtros,"busca":t,"limite":20,"oculto":true}));
            let pecas = l.ok(
                "produtos_buscar",
                json!({"texto":t,"limite":5,"organizacao":{
                    "semEstoque":filtros.contains(&"sem"),"noMinimo":filtros.contains(&"minimo"),"ordem":"recente"
                }}),
            );
            assert_eq!(inicio["total"], total);
            assert_eq!(pecas["totalFiltrado"], total);
            let ids = |v: &Value| v["itens"].as_array().unwrap().iter().map(id).collect::<Vec<_>>();
            assert_eq!(ids(&inicio), ids(&pecas));
            assert!(inicio["itens"].as_array().unwrap().iter().all(|v| v.get("valor").is_none()));
        }
    }
    let comum = l.ok("busca_universal", json!({"lista":"pecas","busca":codigo}));
    assert_eq!(comum["exato"], baixo);
    let filtrada = l.ok("busca_universal", json!({"lista":"pecas","busca":codigo,"filtros":["minimo"]}));
    assert_eq!(filtrada["total"], 1);
    assert!(filtrada["exato"].is_null());
}

#[test]
fn t120_c_lembranca_da_ordem_independente_por_pessoa_e_computador() {
    let l = Loja::nova("t120-c-lembranca");
    let c = l.conexao();
    let tela = "inicio/pilulas";
    let estado = json!({"ordem":["sem","minimo","pecas"],"ligadas":["pecas"]});
    let p = lembranca::Pedido { tela: tela.into(), estado: estado.clone(), ..Default::default() };
    assert!(lembranca::guardar(&c, "A", Some("ana"), &p, &mut vec![]).unwrap());
    assert_eq!(lembranca::ler(&c, "A", Some("ana"), tela, false).unwrap(), estado);
    assert!(lembranca::ler(&c, "B", Some("ana"), tela, false).unwrap().is_null());
    assert!(lembranca::ler(&c, "A", Some("bia"), tela, false).unwrap().is_null());
}
