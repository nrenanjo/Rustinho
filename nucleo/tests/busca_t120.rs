//! 016 T120 A. Consultas do Início no serviço real, nas duas portas da tela.
//! Cada loja nasce em uma pasta temporária, com os mesmos dados fictícios dos testes de estabilidade.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::{diferencas, foto_do_negocio, id, povoar, Loja, SENHA_ANA, SENHA_BIA};
use serde_json::{json, Value};
use std::sync::mpsc;
use std::time::Duration;

const COMANDO: &str = "busca_universal";

#[test]
fn t120_b_data_que_a_linha_da_venda_mostra_no_inicio_e_na_lista() {
    let mut l = Loja::nova("data-venda-b");
    let p = povoar(&mut l);
    let c = l.conexao();
    c.execute("UPDATE venda SET criado_em='2024-02-29T12:00:00Z' WHERE id=?1", [&p.v3]).unwrap();
    for (termo, total) in [("29/02 ze", 1), ("ze 29/02/2024", 1), ("02/2024 ze", 1), ("01/2024 ze", 0)] {
        let b = buscar(&mut l, json!({"lista":"vendas","busca":termo,"oculto":true}));
        assert_eq!(b["total"], total, "{termo}");
        assert_eq!(rustinho_nucleo::vendas::listar(&c, "venda", termo, "", 30).unwrap().len(), total);
        if total > 0 {
            assert_eq!(b["itens"][0]["id"], p.v3);
        }
    }
}

#[test]
fn t120_b_refinar_palavras_em_ordem_livre_tambem_nos_destinos() {
    use rustinho_nucleo::{cheques, devolucoes, encomendas, pagar, vendas};
    let mut l = Loja::nova("refino-b");
    let p = povoar(&mut l);
    l.ok(
        "encomenda_criar",
        json!({"clienteNome":"Zé da Oficina","telefone":"(15) 99808-0000",
        "descricao":"Pastilha","quantidade":"1"}),
    );
    l.vender_com(&[(&p.oleo, "1")], &[("cheque", "30")], json!({"clienteId":p.ze,"cheques":{"numero":"874643"}}));
    let c = l.conexao();
    let mut erros = Vec::new();
    for (lista, termo) in [
        ("vendas", "oleo ze filtro"),
        ("orcamentos", "freio pastilha"),
        ("devolucoes", "oleo filtro"),
        ("encomendas", "pastilha ze"),
        ("pagar", "vale aluguel"),
        ("pagar", "aluguel vale"),
        ("cheques", "oficina ze"),
        ("cheques", "ze oficina"),
    ] {
        for (texto, esperado) in [(termo.to_string(), 1), (format!("{termo} ausente"), 0)] {
            let bloco = buscar(&mut l, json!({"lista":lista,"busca":texto,"oculto":true}));
            let destino = match lista {
                "vendas" | "orcamentos" => {
                    vendas::listar(&c, if lista == "vendas" { "venda" } else { "orcamento" }, &texto, "", 10)
                        .unwrap()
                        .len()
                }
                "devolucoes" => devolucoes::listar(&c, &texto).unwrap().len(),
                "encomendas" => encomendas::painel(&c, &texto, "todas").unwrap().encomendas.len(),
                "pagar" => pagar::painel(&c, &texto, "todas").unwrap().parcelas.len(),
                _ => cheques::painel(&c, &texto, "todos").unwrap().cheques.len(),
            };
            if bloco["total"] != esperado || destino != esperado {
                erros.push(format!("{lista} {texto}: início {}, tela {destino}, esperado {esperado}", bloco["total"]));
            }
        }
    }
    assert!(erros.is_empty(), "{erros:?}");
}

#[test]
fn t120_b_pessoa_e_peca_nao_descartam_a_decima_primeira_palavra() {
    let mut l = Loja::nova("palavras-b");
    let nome = "Alfa Beta Gama Delta Epsilon Zeta Eta Teta Iota Capa";
    l.peca(nome, "1", "2", "2");
    l.pessoa("cliente", nome);
    let mut indevidos = Vec::new();
    for lista in ["pecas", "clientes"] {
        assert_eq!(buscar(&mut l, json!({"lista":lista,"busca":nome}))["total"], 1);
        for busca in [format!("{nome} ausencia"), " / -- . ".to_owned()] {
            if buscar(&mut l, json!({"lista":lista,"busca":busca}))["total"] != 0 {
                indevidos.push((lista, busca));
            }
        }
    }
    assert!(indevidos.is_empty(), "{indevidos:?}");
}

#[test]
fn t120_b_rascunhos_em_fevereiro_e_ano_bissexto() {
    let mut l = Loja::nova("datas-b");
    for ano in [2024, 2020] {
        let chave = id(&guardar(&mut l, &format!("Aro {ano}"), json!({"observacoes":"azul"})));
        l.conexao()
            .execute("UPDATE trabalho SET atualizado_em=?1 WHERE id=?2", [format!("{ano}-02-29T12:00:00Z"), chave])
            .unwrap();
    }
    for (texto, total) in
        [("azul 29/02", 2), ("29/02/2024", 1), ("29/02/2023", 0), ("30/02", 0), ("02/2020", 1), ("03/2020", 0)]
    {
        let dados = buscar(&mut l, json!({"lista":"rascunhos","busca":texto,"oculto":true}));
        assert_eq!(dados["total"], total, "{texto} {dados}");
        if total == 2 {
            assert!(dados["itens"][0]["detalhe"].as_str().unwrap().contains("29/02/2024"));
        }
    }
}

fn consultar(l: &mut Loja, pedido: &Value) -> Value {
    let (envia, recebe) = mpsc::channel();
    let canal = format!("inicio-{}", pedido["lista"].as_str().unwrap());
    l.servico().consultar(&canal, COMANDO, &pedido.to_string(), Box::new(move |r| envia.send(r).unwrap()));
    let resposta = recebe.recv_timeout(Duration::from_secs(15)).expect("o canal não respondeu");
    serde_json::from_str(&resposta).unwrap()
}

fn buscar(l: &mut Loja, pedido: Value) -> Value {
    let r = consultar(l, &pedido);
    assert_eq!(r["ok"], true, "consulta de {pedido}: {r}");
    assert_eq!(r, l.chamar(COMANDO, pedido), "a chamada direta e o canal devem proteger a mesma resposta");
    r["dados"].clone()
}

fn recusar(l: &mut Loja, pedido: Value) {
    for r in [consultar(l, &pedido), l.chamar(COMANDO, pedido)] {
        assert_eq!(r["ok"], false, "o pedido devia ser recusado: {r}");
        assert!(r.get("dados").is_none() && r.get("total").is_none());
    }
}

fn guardar(l: &mut Loja, titulo: &str, estado: Value) -> Value {
    l.ok("trabalho_guardar", json!({"tipo":"venda","titulo":titulo,"anotado":true,"estado":estado}))
}

#[test]
fn t120_treze_listas_com_dados_sem_gravar_e_sem_misturar_vendas_com_orcamentos() {
    let mut l = Loja::nova("t120-listas");
    let p = povoar(&mut l);
    l.ok(
        "os_salvar",
        json!({"clienteNome":"Zé da Oficina","placa":"TST1A23","veiculo":"Gol",
               "defeito":"Revisão","itens":[{"tipo":"servico","descricao":"Revisão","preco":"10"}]}),
    );
    l.ok(
        "encomenda_criar",
        json!({"clienteNome":"Zé da Oficina","telefone":"(15) 99808-0000","descricao":"Pastilha","quantidade":"1"}),
    );
    l.ok("receber_lancar", json!({"clienteId":p.ze,"descricao":"Outra","valor":"10","parcelas":2}));
    l.ok("pagar_lancar", json!({"categoriaId":"cat-aluguel","descricao":"Pátio","valor":"45","parcelas":1}));
    l.vender_com(&[(&p.oleo, "1")], &[("cheque", "30")], json!({"clienteId":p.ze,"cheques":{"numero":"123"}}));
    guardar(&mut l, "Oficina", json!({"observacoes":"Teste"}));

    let antes = foto_do_negocio(&l.conexao());
    let trabalhos = l.numero("SELECT COUNT(*) FROM trabalho");
    for (lista, texto) in [
        ("pecas", "pastilha"),
        ("oficina", "TST1A23"),
        ("compras", ""),
        ("fornecedores", "distribuidora"),
        ("clientes", "oficina"),
        ("orcamentos", "pastilha"),
        ("vendas", "5W30"),
        ("encomendas", "pastilha"),
        ("receber", "oficina"),
        ("devolucoes", "filtro"),
        ("rascunhos", "oficina"),
        ("pagar", "patio"),
        ("cheques", "oficina"),
    ] {
        let r = buscar(&mut l, json!({"lista":lista,"busca":texto,"oculto":true,"limite":5}));
        let itens = r["itens"].as_array().unwrap();
        assert!(!itens.is_empty(), "{lista}: {r}");
        assert_eq!(itens.len(), r["total"].as_u64().unwrap().min(5) as usize);
        for i in itens {
            for k in ["id", "titulo", "detalhe"] {
                assert!(i[k].is_string(), "{lista}: {i}");
            }
            assert!(i.get("valor").is_none(), "{lista}: {i}");
            for k in ["xml", "estado", "senha", "custo", "comissao", "documento", "telefone"] {
                assert!(i.get(k).is_none(), "{lista} trouxe {k}");
            }
        }
        match lista {
            "receber" => {
                assert_eq!(r["total"], 1, "contar clientes, sem multiplicar pelas parcelas");
                assert_eq!(itens[0]["id"], p.ze);
            }
            "vendas" => {
                assert_eq!(r["total"], 2, "a venda cancelada também é pesquisável");
                assert_ne!(itens[0]["cancelada"], true);
                assert_eq!(itens[1]["cancelada"], true);
                assert_eq!(itens[1]["id"], p.v4);
                // "Óleo" inclui ainda as duas vendas da peça "Filtro de óleo".
                let amplo = buscar(&mut l, json!({"lista":"vendas","busca":"oleo","oculto":true}));
                assert_eq!(amplo["total"], 4);
                assert_eq!(amplo["itens"][3]["id"], p.v4);
            }
            "orcamentos" => assert_eq!(r["total"], 1),
            "compras" => assert_eq!(itens[0]["id"], p.compra),
            _ => {}
        }
    }
    recusar(&mut l, json!({"lista":"inexistente","busca":"teste"}));
    let vazio = buscar(&mut l, json!({"lista":"clientes","busca":"semcoincidencia"}));
    assert_eq!(vazio["total"], 0);
    assert_eq!(vazio["itens"], json!([]));
    assert!(diferencas(&antes, &foto_do_negocio(&l.conexao())).is_empty());
    assert_eq!(trabalhos, l.numero("SELECT COUNT(*) FROM trabalho"));
}

#[test]
fn t120_total_antes_do_limite_e_codigo_unico_sem_confundir_com_nome() {
    let mut l = Loja::nova("t120-codigo");
    for n in 1..=8 {
        l.peca(&format!("Roldana {n}"), "3", "10", "2");
    }
    let r = buscar(&mut l, json!({"lista":"pecas","busca":"roldana","limite":500,"oculto":true}));
    assert_eq!(r["total"], 8);
    assert_eq!(r["itens"].as_array().unwrap().len(), 5);
    assert!(r["exato"].is_null());
    let (id, codigo): (String, String) =
        l.conexao().query_row("SELECT id,codigo FROM produto LIMIT 1", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
    let r = buscar(&mut l, json!({"lista":"pecas","busca":codigo.replace('-',""),"oculto":true}));
    assert_eq!(r["exato"], id);
    let nome = buscar(&mut l, json!({"lista":"pecas","busca":"roldana 8","oculto":true}));
    assert!(nome["exato"].is_null());
}

#[test]
fn t120_rascunhos_mesma_busca_ordem_trecho_sem_segredos_e_sem_expor_terceiros() {
    let mut l = Loja::nova("t120-rascunhos");
    l.usuario_caixa("Bia", SENHA_BIA);
    let titulo = id(&guardar(&mut l, "Fusível azul R$ 687,42", json!({"observacoes":"Teste"})));
    for n in 0..6 {
        guardar(
            &mut l,
            &format!("Carrinho {n}"),
            json!({"observacoes":"FUSÍVEL AZUL, R$ 687,42, senha: segredoficticio",
                   "senha":"ocultonaentrada","pin":"naomostrar","codigo":"internoficticio",
                   "caminho":"/tmp/caminhoficticio","metadado":"naoincluir"}),
        );
    }
    let cinco = buscar(&mut l, json!({"lista":"rascunhos","busca":"azul fusivel","oculto":true}));
    let todos = buscar(&mut l, json!({"lista":"rascunhos","busca":"azul fusivel","oculto":true,"todos":true}));
    assert_eq!(cinco["total"], 7);
    assert_eq!(todos["total"], 7);
    let itens = todos["itens"].as_array().unwrap();
    assert_eq!(itens.len(), 7);
    assert_eq!(cinco["itens"].as_array().unwrap(), &itens[..5]);
    assert_eq!(itens[0]["id"], titulo, "título antes de conteúdo");
    assert!(itens[1]["detalhe"].as_str().unwrap().contains("contém:"));
    // IDs aleatórios podem conter os três dígitos. Conferir todo o texto exposto.
    for item in todos["itens"].as_array().unwrap() {
        for (campo, valor) in item.as_object().unwrap() {
            if campo != "id" {
                assert!(!valor.to_string().contains("687"), "{campo}: {valor}");
            }
        }
    }
    let aberto = buscar(&mut l, json!({"lista":"rascunhos","busca":"azul","oculto":false}));
    assert!(aberto["itens"][0]["titulo"].as_str().unwrap().contains("687,42"));
    for segredo in [
        "segredoficticio",
        "ocultonaentrada",
        "naomostrar",
        "internoficticio",
        "caminhoficticio",
        "naoincluir",
        "observacoes",
    ] {
        assert!(!aberto.to_string().contains(segredo));
        let r = buscar(&mut l, json!({"lista":"rascunhos","busca":segredo,"oculto":false,"todos":true}));
        assert_eq!(r["total"], 0, "{segredo} não pode influenciar nem o total");
    }
    l.entrar("Bia", SENHA_BIA);
    let pedido = json!({"lista":"rascunhos","busca":"fusivel","oculto":false,"todos":true});
    assert_eq!(buscar(&mut l, pedido.clone())["total"], 0);
    guardar(&mut l, "Somente Bia", json!({"observacoes":"ExclusivodaBia"}));
    l.entrar("Ana", SENHA_ANA);
    assert_eq!(buscar(&mut l, json!({"lista":"rascunhos","busca":"exclusivodabia"}))["total"], 0);
    l.ok("sair", json!({}));
    recusar(&mut l, pedido);
}

#[test]
fn t120_numero_coberto_nao_confirma_cheque_pela_busca_ou_pelo_destino() {
    let mut l = Loja::nova("t120-cheque");
    let p = povoar(&mut l);
    l.vender_com(&[(&p.oleo, "1")], &[("cheque", "30")], json!({"clienteId":p.ze,"cheques":{"numero":"874643"}}));
    let pedido = json!({"lista":"cheques","busca":"874643","oculto":false,"olho":7});
    let filtro = json!({"quais":"todos","texto":"874643","cobrirNumero":false});
    let olho = |op| json!({"operacao":op,"geracao":7,"tela":"inicio","grupos":["financeiro"]});
    for aberto in [false, true, false] {
        if aberto {
            l.ok("olho_privacidade", olho("abrir"));
            l.ok("gerente_liberar", json!({"acao":"financeiro","olho":7,"senha":SENHA_ANA}));
            l.ok("olho_privacidade", olho("mostrar"));
        } else {
            l.ok("olho_privacidade", olho("fechar"));
        }
        let inicio = buscar(&mut l, pedido.clone());
        let destino = l.ok("cheques_painel", filtro.clone());
        assert_eq!(
            (inicio["total"].as_u64().unwrap(), destino["cheques"].as_array().unwrap().len()),
            (u64::from(aberto), usize::from(aberto))
        );
    }
}

#[test]
fn t120_financeiro_consulta_e_revelacao_independentes_sem_acesso_de_escrita() {
    let mut l = Loja::nova("t120-financeiro");
    l.usuario_caixa("Bia", SENHA_BIA);
    l.ok("gerente_salvar", json!({"acoes":{"financeiro":true},"senha":SENHA_ANA}));
    let fornecedor = l.pessoa("fornecedor", "Galpão Azul");
    let contas = l.ok(
        "pagar_lancar",
        json!({"categoriaId":"cat-aluguel","descricao":"Galpão Azul","valor":"342,81","parcelas":1,
               "fornecedorId":fornecedor}),
    );
    let pedido = json!({"lista":"pagar","busca":"galpao","oculto":false,"olho":7});
    let cheques = json!({"lista":"cheques","busca":"galpao","oculto":false,"olho":7});
    let olho = |op| json!({"operacao":op,"geracao":7,"tela":"inicio","grupos":["financeiro"]});
    let r = buscar(&mut l, pedido.clone());
    assert!(r["itens"][0].get("valor").is_none(), "mesmo gerente precisa revelar");
    l.entrar("Bia", SENHA_BIA);
    recusar(&mut l, pedido.clone());
    recusar(&mut l, cheques.clone());
    l.ok("olho_privacidade", olho("abrir"));
    l.ok("gerente_liberar", json!({"acao":"financeiro","olho":7,"senha":SENHA_ANA}));
    let mostrar = l.ok("olho_privacidade", olho("mostrar"));
    assert_eq!(mostrar["liberados"], json!(["financeiro"]));
    let r = buscar(&mut l, pedido.clone());
    let conta = &r["itens"][0];
    assert_eq!(conta["id"], contas[0]);
    assert!(conta["valor"].as_str().unwrap().contains("342,81"));
    assert_eq!(l.ok("permissao", json!({"acao":"financeiro"}))["pode"], false);
    l.ok("olho_privacidade", olho("fechar"));
    let r = buscar(&mut l, pedido.clone());
    assert_eq!(r["total"], 1);
    assert!(r["itens"][0].get("valor").is_none());
    assert!(r["itens"][0].to_string().contains("Galpão Azul"));
    l.ok("gerente_encerrar", json!({"acoes":["financeiro"]}));
    recusar(&mut l, pedido);
    recusar(&mut l, cheques);
}

#[test]
fn t120_rascunho_oculto_encontra_placa_e_nome_de_peca_sem_mostrar_valor_documento_ou_telefone() {
    let mut l = Loja::nova("t120-rascunho-misto");
    let ficha = id(&l.ok(
        "trabalho_guardar",
        json!({"tipo":"os","titulo":"Serviço de R$ 687,42","anotado":true,"estado":{"entrada":{
            "itens":[{"descricao":"Fusível 10A","codigo":"codigoquesome","preco":"687,42"}],
            "placa":"TST1A23",
            "observacoes":"Branco R$ 687,42 documento 000.000.000-00 telefone (00) 00000-0000"
        }}}),
    ));
    for (texto, legivel) in [("10a fusivel", "10A"), ("tst1a23", "TST1A23"), ("branco", "Branco")] {
        let r = buscar(&mut l, json!({"lista":"rascunhos","busca":texto,"oculto":true}));
        assert_eq!(r["total"], 1, "{texto}: {r}");
        let item = &r["itens"][0];
        assert_eq!(item["id"], ficha);
        assert!(item["detalhe"].as_str().unwrap().contains(legivel), "{item}");
        for campo in ["titulo", "detalhe"] {
            let rotulo = item[campo].as_str().unwrap();
            for protegido in ["687", "000", "(00)", "codigoquesome"] {
                assert!(!rotulo.contains(protegido), "{item}");
            }
        }
    }
}
