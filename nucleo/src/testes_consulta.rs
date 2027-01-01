//! 7.6 (H09, ARQ-08): as consultas fora da linha da janela pelo serviço, com
//! o banco num arquivo (como no computador da loja).
//!
//! - T1: a mesma resposta do `chamar`, byte a byte;
//! - T2: a lista é fechada (só leituras sem gerente) e o resto é recusado
//!   sem rodar; sessão, usuário desativado e senha do gerente valem igual ou
//!   menos, nunca mais;
//! - T4: leitura e gravação juntas;
//! - T6/T7: restaurar um backup fecha e reabre a conexão, e nenhuma leitura
//!   acontece enquanto o banco é trocado;
//! - modo seguro: a consulta funciona como o `chamar`.

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use serde_json::{json, Value};

use crate::consulta::{Evento, AGUARDE};
use crate::Servico;

fn pasta_nova(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!(
        "rustinho-consulta-{nome}-{}-{}",
        std::process::id(),
        crate::tempo::novo_id()
    ));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn chamar(s: &mut Servico, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| {
        s.chamar(cmd, x)
    }))
    .unwrap()
}

fn ok(s: &mut Servico, cmd: &str, d: Value) -> Value {
    let r = chamar(s, cmd, d);
    assert_eq!(r["ok"], true, "{cmd}: {r}");
    r["dados"].clone()
}

/// A resposta crua (texto) de uma consulta fora da linha da janela.
fn consultar_texto(s: &mut Servico, canal: &str, cmd: &str, d: &Value) -> String {
    let (tx, rx) = mpsc::channel::<String>();
    s.consultar(
        canal,
        cmd,
        &d.to_string(),
        Box::new(move |r| {
            let _ = tx.send(r);
        }),
    );
    rx.recv_timeout(Duration::from_secs(60)).expect("a consulta respondeu")
}

fn consultar(s: &mut Servico, canal: &str, cmd: &str, d: Value) -> Value {
    serde_json::from_str(&consultar_texto(s, canal, cmd, &d)).unwrap()
}

fn id_de(s: &mut Servico, nome: &str) -> String {
    let lista = ok(s, "usuarios_entrada", json!({}));
    lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].as_str().unwrap().to_string()
}

fn entrar(s: &mut Servico, nome: &str, senha: &str) {
    ok(s, "sair", json!({}));
    let id = id_de(s, nome);
    ok(s, "entrar", json!({ "id": id, "senha": senha }));
}

fn peca(s: &mut Servico, nome: &str, marca: &str) -> String {
    let mut f = ok(s, "produto_novo", json!({}));
    f["nome"] = json!(nome);
    f["marca"] = json!(marca);
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("3");
    f["precos"][0]["preco"] = json!("25,00");
    f["precos"][0]["lucro"] = json!("");
    ok(s, "produto_salvar", f)["id"].as_str().unwrap().to_string()
}

/// Loja num arquivo: Ana (gerente, 1234), Bia (caixa, 1111) e `n` peças com
/// nomes variados. Ana conectada.
fn loja(nome: &str, n: usize) -> (PathBuf, PathBuf, Servico) {
    let pasta = pasta_nova(nome);
    let db = pasta.join("rustinho.db");
    let mut s = Servico::abrir_para_teste(&db, false).unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    ok(
        &mut s,
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    for i in 0..n {
        let nome = match i % 4 {
            0 => format!("Filtro de óleo {i:03}"),
            1 => format!("PASTILHA DE FREIO {i:03}"),
            2 => format!("Correia dentada 8PK{i:04}"),
            _ => format!("Água do radiador {i:03}"),
        };
        peca(&mut s, &nome, if i % 2 == 0 { "BOSCH" } else { "" });
    }
    (pasta, db, s)
}

/// As consultas da equivalência: textos de vários tipos, inativas, partes.
fn pedidos_de_busca() -> Vec<Value> {
    let mut v = Vec::new();
    for texto in ["", "filtro", "pastilha freio", "8PK", "8pk0002", "agua", "bosch", "nada que exista", "0", "a"] {
        for inativas in [false, true] {
            v.push(json!({ "texto": texto, "inativas": inativas, "limite": 100, "deslocamento": 0 }));
        }
        v.push(json!({ "texto": texto, "limite": 7, "deslocamento": 5 }));
    }
    v.push(json!({}));
    v.push(json!({ "texto": "filtro", "offset": 3 }));
    v
}

/// T1: para cada consulta da lista, o mesmo JSON do `chamar`, como gerente e
/// como caixa, antes e depois de gravar.
#[test]
fn t1_mesma_resposta_que_o_chamar() {
    let (pasta, _db, mut s) = loja("t1", 48);
    for quem in [("Ana", "12345678"), ("Bia", "1111")] {
        entrar(&mut s, quem.0, quem.1);
        for rodada in 0..2 {
            for cmd in crate::api::CONSULTAS_FORA_DA_JANELA {
                for mut d in pedidos_de_busca() {
                    if *cmd == "busca_universal" {
                        d = json!({"lista":"pecas","busca":d["texto"].as_str().unwrap_or(""),"oculto":true});
                    }
                    let normal = s.chamar(cmd, &d.to_string());
                    let fora = consultar_texto(&mut s, "t1", cmd, &d);
                    assert_eq!(fora, normal, "{} {cmd} {d}: a consulta fora deu outra resposta", quem.0);
                    assert_eq!(serde_json::from_str::<Value>(&normal).unwrap()["ok"], true, "{cmd} {d}: {normal}");
                }
            }
            if rodada == 0 && quem.0 == "Ana" {
                // Grava pela linha da janela e consulta de novo: a leitura
                // de fora vê o que foi confirmado.
                peca(&mut s, "Filtro de ar gravado agora", "MANN");
            }
        }
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// T2: a lista é fechada. Só comandos de classe `Leitura` de um domínio:
/// nada do gerente, nada sem sessão, nenhuma gravação.
#[test]
fn t2_lista_fechada_so_de_leituras() {
    use crate::despacho::Classe;
    for c in crate::api::CONSULTAS_FORA_DA_JANELA {
        assert_eq!(crate::api::classe(c), Some(Classe::Leitura), "{c}: só leitura de qualquer usuário conectado");
        assert!(crate::api::so_leitura(c), "{c}");
        assert!(!crate::api::sem_sessao(c), "{c}");
        assert!(crate::api::classe_do_comando(c) == Some("leitura"), "{c}");
    }
}

/// T2: tudo o que não está na lista é recusado na hora, sem rodar — também
/// para o gerente, e também as gravações com dados certos (nada é gravado).
#[test]
fn t2_o_que_nao_esta_na_lista_e_recusado_sem_rodar() {
    let (pasta, db, mut s) = loja("t2-recusa", 2);
    let pecas_antes: i64 =
        rusqlite::Connection::open(&db).unwrap().query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
    let mut recusados = 0;
    for c in crate::api::comandos() {
        if crate::api::CONSULTAS_FORA_DA_JANELA.contains(&c) {
            continue;
        }
        let r = consultar(&mut s, "t2", c, json!({}));
        assert_eq!(r["ok"], false, "{c} passou pela consulta: {r}");
        // Parecer 83 (B-N4b): a tela recebe a frase simples; o detalhe ("… não é uma consulta que roda fora da
        // linha da janela") vai para o registro técnico.
        assert_eq!(r["erro"], crate::erro::TEXTO_ERRO_INTERNO, "{c}: {r}");
        let detalhe = format!("{c}: Erro interno: \"{c}\" não é uma consulta que roda fora da linha da janela");
        assert!(crate::registro::ler_teste_contagem(&detalhe) >= 1, "{c}: o detalhe não foi para o registro");
        recusados += 1;
    }
    assert!(recusados > 100, "{recusados}");
    // Uma gravação com dados certos (a ficha da peça) não grava nada.
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Peça que não pode entrar pela consulta");
    let r = consultar(&mut s, "t2", "produto_salvar", f);
    assert_eq!(r["ok"], false, "{r}");
    let pecas_depois: i64 =
        rusqlite::Connection::open(&db).unwrap().query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
    assert_eq!(pecas_depois, pecas_antes, "nada gravado");
    // Nenhuma tarefa de leitura foi criada: nada chegou a rodar.
    assert!(s.leitor_para_teste().is_none());
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// T2: sem ninguém conectado e com o usuário desativado em outro caixa, a
/// consulta responde como o `chamar` (a tela volta para a entrada).
#[test]
fn t2_sessao_e_usuario_desativado_como_o_chamar() {
    let (pasta, db, mut s) = loja("t2-sessao", 2);
    let d = json!({ "texto": "filtro" });
    ok(&mut s, "sair", json!({}));
    let normal = s.chamar("produtos_buscar", &d.to_string());
    assert_eq!(consultar_texto(&mut s, "t2", "produtos_buscar", &d), normal);
    assert!(normal.contains("\"campo\":\"sessao\""), "{normal}");

    entrar(&mut s, "Bia", "1111");
    assert_eq!(consultar(&mut s, "t2", "produtos_buscar", d.clone())["ok"], true);
    // Desativada "em outro caixa" (direto no banco).
    let c = rusqlite::Connection::open(&db).unwrap();
    crate::banco::registrar_funcoes(&c).unwrap();
    c.execute("UPDATE usuario SET ativo = 0 WHERE nome = 'Bia'", []).unwrap();
    drop(c);
    let r = consultar(&mut s, "t2", "produtos_buscar", d.clone());
    assert_eq!(r["ok"], false, "{r}");
    assert_eq!(r["campo"], "sessao", "{r}");
    assert_eq!(r["erro"], "Seu usuário foi desativado. Fale com o gerente.");
    // A sessão acabou: o chamar também recusa (sem sessão).
    let normal = s.chamar("produtos_buscar", &d.to_string());
    assert_eq!(consultar_texto(&mut s, "t2", "produtos_buscar", &d), normal);
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// T2: a senha do gerente digitada (consulta de uma tela do gerente, ou para
/// uma gravação) vale no `chamar`, mas não na consulta fora da linha da
/// janela: lá só vale o que vale sem senha. A consulta nunca pode mais.
#[test]
fn t2_senha_do_gerente_digitada_nao_vale_na_consulta() {
    use crate::despacho::Acesso;
    let (pasta, _db, mut s) = loja("t2-senha", 1);
    entrar(&mut s, "Bia", "1111");
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "acao": "resultados" }));
    // No chamar (linha da janela), a consulta dos resultados está liberada.
    let r = ok(&mut s, "permissao", json!({ "acao": "resultados", "consulta": true }));
    assert_eq!(r["pode"], true, "{r}");
    // Nas regras da consulta de fora, não.
    let conn = crate::banco::conexao_de_leitura(&pasta.join("rustinho.db")).unwrap();
    let mut a = crate::api::acesso_da_consulta_para_teste(&s);
    assert!(!a.pode_ler(&conn, "resultados").unwrap());
    assert!(!a.pode_sem_senha(&conn, "resultados").unwrap());
    let e = a.exigir(&conn, "resultados").unwrap_err();
    assert_eq!(e.nome_do_campo(), Some("gerente"), "{e}");
    // O gerente pode, nas duas.
    entrar(&mut s, "Ana", "12345678");
    let mut a = crate::api::acesso_da_consulta_para_teste(&s);
    assert!(a.pode_ler(&conn, "resultados").unwrap());
    assert!(a.exigir(&conn, "precos").is_ok());
    drop(conn);
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// T4: leitura e gravação juntas. A linha da janela grava peça a peça; entre
/// uma e outra pede uma consulta (cada uma no seu canal, para todas
/// responderem). Nenhum erro (nada de "database is locked"), e cada resposta
/// é um retrato válido: o total nunca volta para trás.
#[test]
fn t4_leitura_e_gravacao_juntas() {
    let (pasta, _db, mut s) = loja("t4", 10);
    let (tx, rx) = mpsc::channel::<String>();
    let gravar = 80;
    for i in 0..gravar {
        let tx = tx.clone();
        s.consultar(
            &format!("t4-{i}"),
            "produtos_buscar",
            &json!({ "texto": "", "limite": 50 }).to_string(),
            Box::new(move |r| {
                let _ = tx.send(r);
            }),
        );
        peca(&mut s, &format!("Peça gravada junto {i:03}"), "");
    }
    drop(tx);
    let mut totais = Vec::new();
    while let Ok(r) = rx.recv_timeout(Duration::from_secs(60)) {
        let v: Value = serde_json::from_str(&r).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        totais.push(v["dados"]["total"].as_i64().unwrap());
    }
    assert_eq!(totais.len(), gravar, "todas responderam");
    assert!(totais.windows(2).all(|w| w[0] <= w[1]), "o total nunca volta: {totais:?}");
    assert!(*totais.first().unwrap() >= 10 && *totais.last().unwrap() <= 10 + gravar as i64, "{totais:?}");
    let depois = consultar(&mut s, "t4-fim", "produtos_buscar", json!({ "texto": "" }));
    assert_eq!(depois["dados"]["total"], 10 + gravar as i64);
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// A grafia fica ocupada até o sinal, inclusive se o dicionário já estava quente.
/// A leitura seguinte de um código precisa terminar antes de a liberarmos.
#[test]
fn busca_nao_espera_o_corretor() {
    let (_pasta, _db, mut s) = loja("corretor-ocupado", 2);
    let (iniciou, iniciou_rx) = mpsc::channel();
    let (soltar, aguardar) = mpsc::channel::<()>();
    s.consultar(
        "grafia",
        "corretor_sugerir",
        &json!({"texto":"12345","cursor":5,"pesquisa":true}).to_string(),
        Box::new(move |r| {
            let _ = iniciou.send(r);
            let _ = aguardar.recv_timeout(Duration::from_secs(30));
        }),
    );
    let grafia: Value = serde_json::from_str(&iniciou_rx.recv_timeout(Duration::from_secs(30)).unwrap()).unwrap();
    assert_eq!(grafia["ok"], true, "{grafia}");
    let (tx, rx) = mpsc::channel();
    s.consultar(
        "vender",
        "produtos_buscar",
        &json!({"texto":"12345"}).to_string(),
        Box::new(move |r| {
            let _ = tx.send(r);
        }),
    );
    let resposta = rx.recv_timeout(Duration::from_secs(5));
    soltar.send(()).unwrap();
    let lista: Value = serde_json::from_str(&resposta.expect("a lista ficou esperando o Corretor")).unwrap();
    assert_eq!(lista["ok"], true, "{lista}");
    assert!(lista["dados"]["itens"].is_array());
}

/// Entrar, sair e o usuário desativado: nenhuma resposta pedida numa sessão
/// chega depois dela (a tarefa esquece o que estava pedido).
#[test]
fn sessao_que_muda_esquece_as_consultas_pedidas() {
    let (pasta, _db, mut s) = loja("sessao-muda", 3);
    // Cria a tarefa e a deixa ocupada com uma leitura que espera um sinal.
    assert_eq!(consultar(&mut s, "a", "produtos_buscar", json!({}))["ok"], true);
    let alca = s.leitor_para_teste().unwrap().alca();
    let (comecou, espera_comecar) = mpsc::channel::<()>();
    let (solta, portao) = mpsc::channel::<()>();
    let (tx, rx) = mpsc::channel::<String>();
    let tx2 = tx.clone();
    alca.pedir(
        "a",
        Box::new(move |_| {
            comecou.send(()).unwrap();
            portao.recv().unwrap();
            "pedida antes de sair".into()
        }),
        Box::new(move |r| {
            let _ = tx2.send(r);
        }),
    );
    espera_comecar.recv_timeout(Duration::from_secs(10)).unwrap();
    // Uma consulta de verdade fica esperando atrás dela.
    let tx3 = tx.clone();
    s.consultar(
        "b",
        "produtos_buscar",
        "{}",
        Box::new(move |r| {
            let _ = tx3.send(r);
        }),
    );
    let tx4 = tx.clone();
    let pedido = s
        .consultar_impressao(
            "lista_compra",
            "",
            Box::new(move |r| {
                let _ = tx4.send(r);
            }),
        )
        .unwrap();
    assert!(s.impressao_vigente(&pedido));
    ok(&mut s, "caixa_estado", json!({}));
    ok(&mut s, "sair", json!({}));
    assert!(!s.impressao_vigente(&pedido));
    solta.send(()).unwrap();
    assert!(rx.recv_timeout(Duration::from_millis(800)).is_err(), "nada pedido antes de sair chegou depois");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

#[test]
fn ser05_extrato_identifica_o_cliente_so_dentro_do_pdf() {
    let (pasta, _, mut s) = loja("extrato", 0);
    let mut ficha = ok(&mut s, "pessoa_nova", json!({"papel":"cliente"}));
    ficha["nome"] = json!("Cliente de teste");
    let cliente = ok(&mut s, "pessoa_salvar", ficha);
    let (envia, recebe) = mpsc::channel();
    s.consultar_impressao("extrato", cliente["id"].as_str().unwrap(), Box::new(move |r| envia.send(r).unwrap()))
        .unwrap();
    let resposta: Value = serde_json::from_str(&recebe.recv_timeout(Duration::from_secs(10)).unwrap()).unwrap();
    assert_eq!(resposta["ok"], true);
    let dados = &resposta["dados"];
    assert!(dados["html"].as_str().unwrap().contains("Cliente de teste"));
    let arquivo = PathBuf::from(dados["caminho"].as_str().unwrap());
    let nome = arquivo.file_name().unwrap().to_str().unwrap();
    assert!(nome.starts_with("extrato-") && nome.ends_with(".pdf"));
    assert!(!nome.contains("clientedeteste"));
    drop(s);
    std::fs::remove_dir_all(pasta).unwrap();
}

#[test]
fn ser05_mesma_impressao_pelo_leitor_e_pela_consulta_direta() {
    let (_pasta, _db, mut s) = loja("ser05", 2);
    for (nome, senha) in [("Ana", "12345678"), ("Bia", "1111")] {
        entrar(&mut s, nome, senha);
        for tipo in ["lista_compra", "dre", "caixa", "etiquetas"] {
            let normal = s.chamar("impressao", &json!({"tipo":tipo, "id":""}).to_string());
            let (envia, recebe) = mpsc::channel();
            let pedido = s.consultar_impressao(tipo, "", Box::new(move |r| envia.send(r).unwrap())).unwrap();
            let retorno = recebe.recv_timeout(Duration::from_secs(10)).unwrap();
            assert!(s.impressao_vigente(&pedido));
            assert!(retorno == normal, "resposta diferente para {tipo}");
        }
    }
}

/// T6/T7: restaurar um backup. Enquanto o banco é trocado, a tarefa de
/// leitura está parada e sem conexão: toda leitura acabou antes da pausa ou
/// começou depois dela, e a troca (`conn.restore`) acontece dentro da pausa.
/// Quem pede no meio recebe "aguarde". Depois, a conexão é outra e lê o banco
/// restaurado.
#[test]
fn t6_t7_restaurar_backup_para_a_leitura_e_reabre_a_conexao() {
    let _vez = crate::backup::testes::um_por_vez();
    let (pasta, db, mut s) = loja("t6", 4);
    peca(&mut s, "PECA DE ANTES DO BACKUP", "");
    let feito = crate::backup::fazer(&db, false).unwrap();
    peca(&mut s, "PECA DE DEPOIS DO BACKUP", "");
    let r = consultar(&mut s, "t6", "produtos_buscar", json!({ "texto": "depois do backup" }));
    assert_eq!(r["dados"]["itens"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(s.leitor_para_teste().unwrap().aberturas(), 1);

    // Uma "tela" pedindo leituras sem parar, de outra linha, durante a restauração.
    let alca = s.leitor_para_teste().unwrap().alca();
    let parar = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (tx, rx) = mpsc::channel::<String>();
    let martelo = {
        let parar = parar.clone();
        std::thread::spawn(move || {
            let mut i = 0u64;
            while !parar.load(std::sync::atomic::Ordering::SeqCst) {
                let tx = tx.clone();
                alca.pedir(
                    &format!("martelo-{i}"),
                    Box::new(|c: &mut rusqlite::Connection| {
                        let n: i64 = c.query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
                        format!("{{\"ok\":true,\"dados\":{n}}}")
                    }),
                    Box::new(move |r| {
                        let _ = tx.send(r);
                    }),
                );
                i += 1;
                std::thread::sleep(Duration::from_millis(2));
            }
            alca
        })
    };
    std::thread::sleep(Duration::from_millis(100));
    let r = ok(&mut s, "backup_restaurar", json!({ "arquivo": feito.arquivo, "nuvem": false, "senha": "12345678" }));
    assert!(r.is_object(), "{r}");
    let troca = crate::backup::queda_de_teste::TROCA_EM.with(|t| t.get()).expect("a troca aconteceu");
    std::thread::sleep(Duration::from_millis(100));
    parar.store(true, std::sync::atomic::Ordering::SeqCst);
    let alca = martelo.join().unwrap();
    let respostas: Vec<String> = rx.try_iter().collect();

    let eventos = alca.eventos();
    let pausou = eventos.iter().find_map(|e| if let Evento::Pausou(t) = e { Some(*t) } else { None });
    let retomou = eventos.iter().find_map(|e| if let Evento::Retomou(t) = e { Some(*t) } else { None });
    let (pausou, retomou) = (pausou.expect("a leitura parou"), retomou.expect("a leitura voltou"));
    assert!(pausou < troca && troca < retomou, "a troca aconteceu dentro da pausa");
    let mut antes = 0;
    let mut depois = 0;
    for e in &eventos {
        if let Evento::Leu { inicio, fim, .. } = e {
            assert!(*fim <= pausou || *inicio >= retomou, "uma leitura cruzou a troca do banco: {e:?}");
            if *fim <= pausou {
                antes += 1;
            } else {
                depois += 1;
            }
        }
    }
    assert!(antes > 0, "o teste leu antes da troca ({eventos:?})");
    let fechou = eventos.iter().position(|e| *e == Evento::Fechou).expect("a conexão fechou");
    let pos_pausa = eventos.iter().position(|e| matches!(e, Evento::Pausou(_))).unwrap();
    assert!(fechou < pos_pausa, "fechou antes da troca");
    assert!(respostas.iter().any(|r| r.contains(AGUARDE)), "quem pediu durante a troca recebeu aguarde");

    // Depois: entra de novo (os usuários são os do backup) e lê o restaurado,
    // por uma conexão nova.
    let ana = id_de(&mut s, "Ana");
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    let r = consultar(&mut s, "t6", "produtos_buscar", json!({ "texto": "depois do backup" }));
    assert_eq!(r["dados"]["itens"].as_array().unwrap().len(), 0, "a peça de depois do backup sumiu: {r}");
    let r = consultar(&mut s, "t6", "produtos_buscar", json!({ "texto": "antes do backup" }));
    assert_eq!(r["dados"]["itens"].as_array().unwrap().len(), 1, "{r}");
    assert!(s.leitor_para_teste().unwrap().aberturas() >= 2, "conexão nova depois da troca");
    let eventos = s.leitor_para_teste().unwrap().alca().eventos();
    let abriu_depois = eventos.iter().rposition(|e| matches!(e, Evento::Abriu(_))).unwrap();
    let retomou_em = eventos.iter().position(|e| matches!(e, Evento::Retomou(_))).unwrap();
    assert!(
        abriu_depois > retomou_em,
        "a conexão foi aberta de novo depois da troca ({depois} leituras do martelo depois)"
    );
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Entrar numa loja (`p4_juntar_com_convite`) e desistir dela também param a
/// leitura e trocam a conexão. T006b (D15): a entrada é a do convite (o
/// `sync_juntar` saiu).
#[test]
fn juntar_e_desistir_trocam_a_conexao() {
    let (pasta, _db, mut s) = loja("juntar", 1);
    assert_eq!(consultar(&mut s, "j", "produtos_buscar", json!({}))["ok"], true);
    assert_eq!(s.leitor_para_teste().unwrap().aberturas(), 1);
    // Com usuários, a entrada é recusada; mesmo assim a leitura parou e a
    // conexão foi trocada (a pausa vem antes do comando, como na entrada de
    // verdade, num caixa novo).
    let r = chamar(
        &mut s,
        "p4_juntar_com_convite",
        json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "127.0.0.1:9" }),
    );
    assert_eq!(r["ok"], false, "{r}");
    let r = chamar(&mut s, "sync_desistir_juntar", json!({}));
    assert_eq!(r["ok"], false, "{r}");
    let pausas =
        s.leitor_para_teste().unwrap().alca().eventos().iter().filter(|e| matches!(e, Evento::Pausou(_))).count();
    assert_eq!(pausas, 2, "uma pausa para cada um");
    assert_eq!(consultar(&mut s, "j", "produtos_buscar", json!({}))["ok"], true);
    assert_eq!(s.leitor_para_teste().unwrap().aberturas(), 2, "conexão nova depois");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Modo seguro (banco com defeito): a consulta lê pela conexão só de leitura e
/// responde como o `chamar`.
#[test]
fn modo_seguro_a_consulta_responde_como_o_chamar() {
    let (pasta, db, s) = loja("seguro", 6);
    drop(s);
    crate::testes_modo_seguro::estragar_lista_livre(&db);
    let mut s = Servico::abrir_para_teste(&db, false).unwrap();
    let e = ok(&mut s, "estado", json!({}));
    assert!(!e["modoSeguro"].is_null(), "o banco abriu em modo seguro: {e}");
    let ana = id_de(&mut s, "Ana");
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    for d in pedidos_de_busca() {
        let normal = s.chamar("produtos_buscar", &d.to_string());
        assert_eq!(consultar_texto(&mut s, "seguro", "produtos_buscar", &d), normal, "{d}");
    }
    assert_eq!(s.leitor_para_teste().unwrap().aberturas(), 1);
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// Banco em memória (só nos testes): não há outra conexão; a consulta roda na
/// hora, como o `chamar`.
#[test]
fn banco_em_memoria_roda_na_hora() {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
    );
    let d = json!({ "texto": "" });
    let normal = s.chamar("produtos_buscar", &d.to_string());
    assert_eq!(consultar_texto(&mut s, "m", "produtos_buscar", &d), normal);
    assert!(s.leitor_para_teste().is_none());
}

#[test]
fn r8_preferencias_com_fila_ocupada_e_fim_antes_de_restaurar_ou_sair() {
    let _vez = crate::backup::testes::um_por_vez();
    for restaurar in [false, true] {
        let (_, db, mut s) = loja(if restaurar { "r8-restaurar" } else { "r8-saida" }, 1);
        let copia = restaurar.then(|| crate::backup::fazer(&db, false).unwrap());
        let tela = "busca/TelaPecas";
        let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
        let edicao = |t: &str| {
            json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"texto":t}}).to_string()
        };
        let (pronto, ocupada) = mpsc::channel();
        let (soltar, parar) = mpsc::channel();
        let (fim, retornou) = mpsc::channel();
        assert!(s.guardar_edicao_busca(
            &edicao("ro"),
            Box::new(move |ok| {
                let _ = pronto.send(ok);
                let _ = parar.recv_timeout(Duration::from_secs(5));
            })
        ));
        assert!(ocupada.recv_timeout(Duration::from_secs(5)).unwrap());
        assert!(s.guardar_edicao_busca(
            &edicao("rolam"),
            Box::new(move |ok| {
                let _ = fim.send((ok, std::time::Instant::now()));
            })
        ));
        // A fila de buscas está parada entre a primeira e a segunda. Uma preferência
        // fica em outra linha e deve continuar podendo ser lida e salva.
        let p = json!({"tela":"TelaPecas","de":l["de"],"estado":{"ordem":"az"}});
        assert_eq!(ok(&mut s, "lembranca_guardar", p.clone())["guardado"], true);
        assert_eq!(ok(&mut s, "lembranca_ler", p)["estado"]["ordem"], "az");
        assert_eq!(retornou.try_recv(), Err(mpsc::TryRecvError::Empty));
        let liberar = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            soltar.send(()).unwrap();
        });
        let limite = if let Some(copia) = copia {
            ok(&mut s, "backup_restaurar", json!({"arquivo":copia.arquivo,"nuvem":false,"senha":"12345678"}));
            crate::backup::queda_de_teste::TROCA_EM.with(|t| t.get()).unwrap()
        } else {
            ok(&mut s, "sair", json!({}));
            std::time::Instant::now()
        };
        liberar.join().unwrap();
        let (confirmou, quando) = retornou.try_recv().unwrap();
        assert!(confirmou && quando <= limite);
        entrar(&mut s, "Ana", "12345678");
        assert!(ok(&mut s, "lembranca_ler", json!({"tela":tela}))["estado"].is_null());
        assert!(!s.guardar_edicao_busca(&edicao("atrasada"), Box::new(|_| {})));
    }
}

/// Mesmo quando uma busca não consegue gravar a tempo, Sair encerra a
/// sessão. A próxima visita não pode receber uma edição da sessão antiga.
#[test]
fn r8_sair_com_gravacao_bloqueada_alem_do_prazo_encerra_a_sessao() {
    let (_, db, mut s) = loja("r8-sair-ocupado", 1);
    let tela = "busca/TelaPecas";
    let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let p = json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"texto":"rolam"}});
    let trava = rusqlite::Connection::open(db).unwrap();
    trava.execute_batch("BEGIN IMMEDIATE").unwrap();
    let (fim, retorno) = mpsc::channel();
    assert!(s.guardar_edicao_busca(
        &p.to_string(),
        Box::new(move |gravou| {
            // Só a resposta do gravador solta a trava, sem depender da velocidade do computador.
            trava.execute_batch("ROLLBACK").unwrap();
            let _ = fim.send(gravou);
        })
    ));
    let saida = chamar(&mut s, "sair", json!({}));
    assert!(ok(&mut s, "estado", json!({}))["usuario"].is_null(), "a sessão continuou ativa após Sair: {saida}");
    assert_eq!(saida["ok"], true, "{saida}");
    assert_eq!(retorno.try_recv(), Ok(false), "não confirmar a edição se o disco não a recebeu");
    entrar(&mut s, "Ana", "12345678");
    assert!(ok(&mut s, "lembranca_ler", json!({"tela":tela}))["estado"].is_null());
    assert!(!s.guardar_edicao_busca(&p.to_string(), Box::new(|_| {})));
}

/// Uma sequência de teclas não toma a vez de quem já está no balcão.
/// O primeiro retorno instala o observador na própria linha do gravador.
#[test]
fn r8_busca_da_vez_ao_balcao_antes_da_proxima_gravacao() {
    use crate::dados::vez;
    let (_, db, mut s) = loja("r8-balcao", 1);
    let id = peca(&mut s, "Rolamento teste", "Teste");
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let tela = "busca/TelaPecas";
    let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let edicao =
        |t: &str| json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"texto":t}}).to_string();
    let (pronto, iniciou) = mpsc::channel();
    let (aviso, ordem) = mpsc::channel();
    let passou = aviso.clone();
    assert!(s.guardar_edicao_busca(
        &edicao("r"),
        Box::new(move |ok| {
            vez::no_teste::AO_ESPERAR.with(|g| {
                *g.borrow_mut() = Some(Box::new(move || {
                    let _ = passou.send("balcao");
                }));
            });
            let _ = pronto.send(ok);
        })
    ));
    assert!(iniciou.recv_timeout(Duration::from_secs(5)).unwrap());
    let conn = rusqlite::Connection::open(db).unwrap();
    let atendendo = vez::no_balcao(&conn).unwrap();
    let (tx, rx) = mpsc::channel();
    for t in ["ro", "rol", "rola", "rolam"] {
        let tx = tx.clone();
        let aviso = aviso.clone();
        assert!(s.guardar_edicao_busca(
            &edicao(t),
            Box::new(move |ok| {
                let _ = aviso.send("busca");
                let _ = tx.send((t, ok));
            })
        ));
    }
    assert_eq!(ordem.recv_timeout(Duration::from_secs(5)).unwrap(), "balcao");
    ok(
        &mut s,
        "venda_concluir",
        json!({"itens":[{"produtoId":id,"quantidade":"1"}],
        "tabela":1,"pagamentos":[{"forma":"dinheiro","valor":"25"}]}),
    );
    assert_eq!(rx.try_recv(), Err(mpsc::TryRecvError::Empty));
    drop(atendendo);
    for t in ["ro", "rol", "rola", "rolam"] {
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), (t, true));
    }
    assert_eq!(ok(&mut s, "lembranca_ler", json!({"tela":tela}))["estado"]["texto"], "rolam");
}

#[test]
fn r8_ocupacao_transitoria_conserva_a_primeira_edicao_e_a_ordem() {
    let (_, db, mut s) = loja("r8-ocupado", 1);
    let tela = "busca/TelaPecas";
    let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let c = rusqlite::Connection::open(db).unwrap();
    c.execute_batch(
        "CREATE TABLE escritas_r8(t TEXT);
        CREATE TRIGGER r8_inicio AFTER INSERT ON lembranca_tela BEGIN
            INSERT INTO escritas_r8 SELECT json_extract(NEW.estado_json,'$.texto'); END;
        CREATE TRIGGER r8_fim AFTER UPDATE ON lembranca_tela BEGIN
            INSERT INTO escritas_r8 SELECT json_extract(NEW.estado_json,'$.texto'); END;
        BEGIN IMMEDIATE;",
    )
    .unwrap();
    let (tx, rx) = mpsc::channel();
    for t in ["ro", "rol", "rola"] {
        let tx = tx.clone();
        let p = json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"texto":t}});
        assert!(s.guardar_edicao_busca(
            &p.to_string(),
            Box::new(move |ok| {
                let _ = tx.send((t, ok));
            })
        ));
    }
    // Mais que os cinco segundos do tempo de espera original do SQLite.
    let inicio = std::time::Instant::now();
    let f11 = ok(&mut s, "lembranca_ler", json!({"tela":"busca/TelaOrdens"}));
    let mesma = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let tempo = inicio.elapsed();
    // A limpeza da visita aguarda a confirmação. Não pode apagar antes da escrita.
    let limpar = json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":null});
    let prematura: Value = serde_json::from_str(&s.chamar("lembranca_guardar", &limpar.to_string())).unwrap();
    assert_eq!(prematura["ok"], false);
    eprintln!("R8 leitura de F11 e da busca em trânsito em {tempo:?}");
    let cedo = rx.recv_timeout(Duration::from_millis(5350).saturating_sub(tempo));
    c.execute_batch("ROLLBACK").unwrap();
    assert!(tempo < Duration::from_secs(2), "F11 esperou a fila {tempo:?}");
    assert_eq!(f11["geracaoBusca"], l["geracaoBusca"]);
    assert_eq!(mesma["pendente"], true);
    assert_eq!(mesma["estado"]["texto"], "rola");
    assert_eq!(ok(&mut s, "estado", json!({}))["geracaoBusca"], l["geracaoBusca"]);
    assert_eq!(cedo, Err(mpsc::RecvTimeoutError::Timeout));
    for t in ["ro", "rol", "rola"] {
        assert_eq!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), (t, true));
    }
    let seq: String = c
        .query_row("SELECT group_concat(t,',') FROM (SELECT t FROM escritas_r8 ORDER BY rowid)", [], |r| r.get(0))
        .unwrap();
    assert_eq!(seq, "ro,rol,rola");
    let terminou = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    assert!(terminou.get("pendente").is_none());
    assert_eq!(terminou["estado"], mesma["estado"]);
    assert_eq!(ok(&mut s, "lembranca_guardar", limpar)["apagado"], true);
}

#[test]
fn r8_edicao_filtrada_nao_apaga_nem_aceita_limpeza_sem_geracao() {
    let (_, _, mut s) = loja("r8-filtro", 1);
    let tela = "busca/TelaPecas";
    let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let mut p = json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"texto":"vela"}});
    let (confirmar, confirmada) = mpsc::channel();
    assert!(s.guardar_edicao_busca(&p.to_string(), Box::new(move |gravou| confirmar.send(gravou).unwrap())));
    assert!(confirmada.recv_timeout(Duration::from_secs(5)).unwrap());
    p["estado"] = json!({"senha":"teste"});
    let aceitou = s.guardar_edicao_busca(&p.to_string(), Box::new(|_| {}));
    let ler = json!({"tela":tela});
    assert_eq!(ok(&mut s, "lembranca_ler", ler.clone())["estado"]["texto"], "vela");
    assert!(!aceitou);
    let r = ok(&mut s, "lembranca_guardar", json!({"tela":tela,"de":l["de"],"estado":null}));
    assert_eq!(r["superada"], true);
    assert_eq!(ok(&mut s, "lembranca_ler", ler.clone())["estado"]["texto"], "vela");
    p["estado"] = Value::Null;
    assert_eq!(ok(&mut s, "lembranca_guardar", p)["apagado"], true);
    assert!(ok(&mut s, "lembranca_ler", ler)["estado"].is_null());
}

#[test]
fn r8_grava_cada_tecla_sem_prender_a_lista_ate_o_disco_responder() {
    let (_, db, mut s) = loja("r8-fila", 2);
    let tela = "busca/TelaPecas";
    let antes = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let (livre, recebeu) = mpsc::channel();
    let (iniciar, iniciou) = mpsc::channel();
    let (fim, resultados) = mpsc::channel();
    let arquivo = db.clone();
    let travar = std::thread::spawn(move || {
        let c = rusqlite::Connection::open(arquivo).unwrap();
        c.execute_batch(
            "CREATE TABLE edicoes_r8(texto TEXT);
             CREATE TRIGGER r8_um AFTER INSERT ON lembranca_tela BEGIN
               INSERT INTO edicoes_r8 SELECT json_extract(NEW.estado_json,'$.textos.pecas'); END;
             CREATE TRIGGER r8_outros AFTER UPDATE ON lembranca_tela BEGIN
               INSERT INTO edicoes_r8 SELECT json_extract(NEW.estado_json,'$.textos.pecas'); END;
             BEGIN IMMEDIATE;",
        )
        .unwrap();
        iniciar.send(()).unwrap();
        let liberou = recebeu.recv_timeout(Duration::from_secs(3)).is_ok();
        c.execute_batch("ROLLBACK").unwrap();
        liberou
    });
    iniciou.recv().unwrap();
    let teclas = ["r", "ro", "r", "rol", "rolam"];
    for (i, t) in teclas.iter().enumerate() {
        let pedido = json!({"tela":tela,"de":antes["de"],"geracaoBusca":antes["geracaoBusca"],
                          "estado":{"textos":{"pecas":t},"senha":"nao guardar"}});
        let tx = fim.clone();
        assert!(s.guardar_edicao_busca(
            &pedido.to_string(),
            Box::new(move |ok| {
                let _ = tx.send((i, ok));
            })
        ));
    }
    let resposta = consultar_texto(&mut s, "r8", "produtos_buscar", &json!({"texto":"rolam","limite":20}));
    assert_eq!(serde_json::from_str::<Value>(&resposta).unwrap()["ok"], true);
    let preferencia = ok(&mut s, "lembranca_ler", json!({"tela":"TelaPecas"}));
    assert!(preferencia["estado"].is_null());
    let precoce = resultados.try_recv();
    let _ = livre.send(());
    assert!(travar.join().unwrap(), "a tela esperou o disco para pedir a lista");
    assert_eq!(precoce, Err(mpsc::TryRecvError::Empty), "confirmou antes de gravar");
    let depois = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    assert_eq!(depois["estado"]["textos"]["pecas"], "rolam");
    assert!(depois["estado"].get("senha").is_none());
    for i in 0..teclas.len() {
        assert_eq!(resultados.recv_timeout(Duration::from_secs(3)).unwrap(), (i, true));
    }
    let c = rusqlite::Connection::open(db).unwrap();
    let gravadas = c
        .prepare("SELECT texto FROM edicoes_r8 ORDER BY rowid")
        .unwrap()
        .query_map([], |l| l.get::<_, String>(0))
        .unwrap()
        .collect::<rusqlite::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(gravadas, teclas);
}

#[test]
fn r8_edicao_nao_sobrevive_a_saida_nem_muda_outras_lembrancas() {
    let (_, _, mut s) = loja("r8-sair", 1);
    let tela = "busca/TelaPecas";
    let antes = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let p = json!({"tela":tela,"de":antes["de"],"geracaoBusca":antes["geracaoBusca"],"estado":{"textos":{"pecas":"rolam"}}});
    for campo in [
        json!({"tela":"TelaPecas"}),
        json!({"de":"outra"}),
        json!({"acesso":true}),
        json!({"estado":null}),
        json!({"limparBuscas":true}),
        json!({"estadoEsperado":{}}),
    ] {
        let mut invalido = p.clone();
        invalido.as_object_mut().unwrap().extend(campo.as_object().unwrap().clone());
        assert!(!s.guardar_edicao_busca(&invalido.to_string(), Box::new(|_| {})), "{campo}");
    }
    assert!(s.guardar_edicao_busca(&p.to_string(), Box::new(|_| {})));
    entrar(&mut s, "Ana", "12345678");
    assert!(!s.guardar_edicao_busca(&p.to_string(), Box::new(|_| {})));
    assert!(ok(&mut s, "lembranca_ler", json!({"tela":tela}))["estado"].is_null());
    entrar(&mut s, "Bia", "1111");
    assert!(!s.guardar_edicao_busca(&p.to_string(), Box::new(|_| {})));
    assert!(ok(&mut s, "lembranca_ler", json!({"tela":tela}))["estado"].is_null());
}

/// O processo filho termina sem executar Drop. Com a escrita seguinte
/// retida pelo próprio teste, só a última edição já confirmada pode voltar.
#[test]
fn r8_queda_antes_e_depois_da_confirmacao() {
    const FILHO: &str = "RUSTINHO_R8_SIMULAR_QUEDA";
    const TELA: &str = "busca/TelaPecas";
    if let Some(db) = std::env::var_os(FILHO) {
        let db = PathBuf::from(db);
        let mut s = Servico::abrir_para_teste(&db, false).unwrap();
        entrar(&mut s, "Ana", "12345678");
        let l = ok(&mut s, "lembranca_ler", json!({"tela":TELA}));
        let buscar = |t: &str| {
            json!({"tela":TELA,"de":l["de"],"geracaoBusca":l["geracaoBusca"],
                                   "estado":{"textos":{"pecas":t}}})
            .to_string()
        };
        let (tx, rx) = mpsc::channel();
        assert!(s.guardar_edicao_busca(&buscar("rolam"), Box::new(move |r| tx.send(r).unwrap())));
        assert!(rx.recv_timeout(Duration::from_secs(5)).unwrap());
        let ocupado = rusqlite::Connection::open(db).unwrap();
        ocupado.execute_batch("BEGIN IMMEDIATE").unwrap();
        let (tx, rx) = mpsc::channel();
        assert!(s.guardar_edicao_busca(&buscar("rolame"), Box::new(move |r| tx.send(r).unwrap())));
        assert_eq!(rx.recv_timeout(Duration::from_millis(100)), Err(mpsc::RecvTimeoutError::Timeout));
        std::process::exit(77);
    }
    let (_, db, s) = loja("r8-queda", 1);
    drop(s);
    let filho = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "testes_consulta::r8_queda_antes_e_depois_da_confirmacao", "--nocapture"])
        .env(FILHO, &db)
        .output()
        .unwrap();
    assert_eq!(filho.status.code(), Some(77), "{filho:?}");
    let mut s = Servico::abrir_para_teste(&db, false).unwrap();
    let ana = id_de(&mut s, "Ana");
    ok(&mut s, "entrar", json!({"id":ana,"senha":"12345678"}));
    let estado = ok(&mut s, "lembranca_ler", json!({"tela":TELA}));
    assert_eq!(estado["estado"]["textos"]["pecas"], "rolam");
}

#[test]
fn r8_erro_de_gravacao_nao_confirma_e_a_proxima_tecla_pode_ser_gravada() {
    let (_, db, mut s) = loja("r8-falha", 1);
    let tela = "busca/TelaPecas";
    let l = ok(&mut s, "lembranca_ler", json!({"tela":tela}));
    let c = rusqlite::Connection::open(db).unwrap();
    c.execute_batch(
        "CREATE TRIGGER r8_recusa BEFORE INSERT ON lembranca_tela
                      WHEN NEW.estado_json LIKE '%falhar%' BEGIN SELECT RAISE(ABORT,'falha de teste'); END;",
    )
    .unwrap();
    for (t, esperado) in [("vel", true), ("falhar", false), ("falhar", false), ("vela", true)] {
        let (tx, rx) = mpsc::channel();
        let p = json!({"tela":tela,"de":l["de"],"geracaoBusca":l["geracaoBusca"],"estado":{"textos":{"pecas":t}}});
        assert!(s.guardar_edicao_busca(&p.to_string(), Box::new(move |r| tx.send(r).unwrap())));
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), esperado);
        let salva: String = c
            .query_row(
                "SELECT json_extract(estado_json,'$.textos.pecas') FROM lembranca_tela WHERE tela=?1",
                [tela],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(salva, if esperado { t } else { "vel" });
    }
}

/// T1 na loja grande (as 20.000 peças da 7.5, a mesma do roteiro da digitação
/// rápida). Ao montar a massa pelo teste `montar_lista_continua`, indique
/// `RUSTINHO_COPIA_PARA_T1=/copia` (pasta nova) além da loja de tela.
/// `RUSTINHO_LOJA_TESTE=/copia cargo test --release -p rustinho-nucleo --lib -- --ignored t1_loja_grande`.
/// Confere a mesma resposta do `chamar`, byte a byte, nos textos que a pessoa
/// digita (a primeira letra sozinha, cada prefixo, o texto inteiro) e mostra
/// quanto cada busca leva pelos dois caminhos.
#[test]
#[ignore = "só à mão: precisa da loja grande (RUSTINHO_LOJA_TESTE)"]
fn t1_loja_grande_mesma_resposta_e_tempos() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(PathBuf::from) else { return };
    let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
    let ana = id_de(&mut s, "Ana");
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    let mut textos: Vec<String> = Vec::new();
    for fim in 1..="pastilha lista 1111".len() {
        textos.push("pastilha lista 1111"[..fim].to_string());
    }
    textos.extend(["", "8pk", "correia generica", "agua lista 0000", "filtro lista 19995"].map(String::from));
    for texto in &textos {
        for (limite, deslocamento) in [(100, 0), (100, 100)] {
            let d = json!({ "texto": texto, "inativas": false, "limite": limite, "deslocamento": deslocamento });
            let t0 = std::time::Instant::now();
            let normal = s.chamar("produtos_buscar", &d.to_string());
            let t_chamar = t0.elapsed();
            let t0 = std::time::Instant::now();
            let fora = consultar_texto(&mut s, "grande", "produtos_buscar", &d);
            let t_fora = t0.elapsed();
            assert_eq!(fora, normal, "{d}: a consulta fora deu outra resposta");
            let v: Value = serde_json::from_str(&normal).unwrap();
            println!(
                "TEMPO\t{texto:?}\t{deslocamento}\tchamar {:.1} ms\tconsultar {:.1} ms\t{} itens de {}",
                t_chamar.as_secs_f64() * 1000.0,
                t_fora.as_secs_f64() * 1000.0,
                v["dados"]["itens"].as_array().map(|a| a.len()).unwrap_or(0),
                v["dados"]["totalFiltrado"]
            );
        }
    }
}

/// Integração 7.5 × 7.6 (R-3 e N-I1 com a tarefa de leitura): depois de
/// restaurar um backup, o total de peças que a busca devolve (o cabeçalho de
/// Peças) é o do banco restaurado pelos dois caminhos — a consulta fora da
/// linha da janela (a tarefa fecha a conexão na pausa e abre outra depois; a
/// contagem é guardada por conexão) e o `chamar` (a conexão da janela, onde a
/// R-3 esquece a contagem guardada). E as duas respostas são iguais, byte a
/// byte, com o campo `continuar` da R-2.
#[test]
fn integ_75_76_contagem_depois_de_restaurar_nos_dois_caminhos() {
    let _vez = crate::backup::testes::um_por_vez();
    let (pasta, db, mut s) = loja("integ-75-76", 4);
    let feito = crate::backup::fazer(&db, false).unwrap();
    peca(&mut s, "PECA DE DEPOIS DO BACKUP 1", "");
    peca(&mut s, "PECA DE DEPOIS DO BACKUP 2", "");
    let pedido = json!({ "texto": "", "inativas": false, "limite": 100, "deslocamento": 0 });
    let total = |r: &Value| r["dados"]["total"].as_i64().unwrap();
    for _ in 0..2 {
        assert_eq!(total(&consultar(&mut s, "integ", "produtos_buscar", pedido.clone())), 6);
        assert_eq!(total(&chamar(&mut s, "produtos_buscar", pedido.clone())), 6);
    }
    ok(&mut s, "backup_restaurar", json!({ "arquivo": feito.arquivo, "nuvem": false, "senha": "12345678" }));
    let ana = id_de(&mut s, "Ana");
    ok(&mut s, "entrar", json!({ "id": ana, "senha": "12345678" }));
    let fora = consultar_texto(&mut s, "integ", "produtos_buscar", &pedido);
    let normal = s.chamar("produtos_buscar", &pedido.to_string());
    let v: Value = serde_json::from_str(&fora).unwrap();
    assert_eq!(total(&v), 4, "a consulta fora da linha da janela ficou com a contagem de antes da troca: {v}");
    assert_eq!(fora, normal, "a consulta e o chamar deram respostas diferentes depois de restaurar");
    assert!(!v["dados"]["continuar"].as_str().unwrap_or_default().is_empty(), "a chave da R-2 veio: {v}");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// N-3 da re-revisão (teste escrito pelo Fable, C8, A-2): `gerente_encerrar` com `acoes` fecha só as consultas pedidas (e as gravações
/// liberadas); as outras continuam; `acoes` vazio ou malformado fecha tudo (o padrão seguro); sair e entrar limpa.
#[test]
fn fable_a2_gerente_encerrar_com_acoes_fecha_so_as_pedidas() {
    let (pasta, _db, mut s) = loja("fable-a2", 1);
    entrar(&mut s, "Bia", "1111");
    fn pode(s: &mut Servico, a: &str) -> bool {
        ok(s, "permissao", json!({ "acao": a, "consulta": true }))["pode"] == true
    }
    let todas = ["financeiro", "configuracoes", "backup", "simultaneidade", "gerente"];
    for a in todas {
        assert!(!pode(&mut s, a), "{a}: o caixa não devia poder sem a senha");
    }
    // O Financeiro aberto com a senha; por cima, Configurações › Simultaneidade (a guia do caso 7) e a pílula Gerente.
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "acao": "financeiro" }));
    ok(
        &mut s,
        "gerente_liberar",
        json!({ "senha": "12345678", "acoes": ["configuracoes", "backup", "simultaneidade"] }),
    );
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "acao": "gerente" }));
    for a in todas {
        assert!(pode(&mut s, a), "{a}: liberada");
    }
    // Configurações sai (a volta da guia): só as dela fecham.
    ok(&mut s, "gerente_encerrar", json!({ "acoes": ["configuracoes", "backup", "gerente", "simultaneidade"] }));
    assert!(pode(&mut s, "financeiro"), "a consulta do Financeiro (a tela de baixo) continua");
    for a in ["configuracoes", "backup", "simultaneidade", "gerente"] {
        assert!(!pode(&mut s, a), "{a}: devia ter fechado com a tela");
    }
    // Uma gravação liberada (uma vez) também cai com `acoes`.
    let estorno = json!({ "id": "nao-existe", "motivo": "teste" });
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "comando": "movimento_estornar", "dados": estorno }));
    ok(&mut s, "gerente_encerrar", json!({ "acoes": ["configuracoes"] }));
    let r = chamar(&mut s, "movimento_estornar", estorno.clone());
    assert_eq!(r["campo"], "gerente", "a gravação liberada devia ter caído: {r}");
    assert!(pode(&mut s, "financeiro"), "e a consulta do Financeiro continua");
    // Sem dados: tudo fecha (o Financeiro saiu).
    ok(&mut s, "gerente_encerrar", json!({}));
    assert!(!pode(&mut s, "financeiro"));
    // `acoes` vazio ou malformado: fecha tudo (o padrão seguro), não "nada".
    for ruim in [json!({ "acoes": [] }), json!({ "acoes": "configuracoes" }), json!({ "acoes": [1, null] })] {
        ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "acao": "financeiro" }));
        ok(&mut s, "gerente_encerrar", ruim.clone());
        assert!(!pode(&mut s, "financeiro"), "{ruim}: devia fechar tudo");
    }
    // Ação que não existe: não fecha nenhuma consulta (e não dá erro).
    ok(&mut s, "gerente_liberar", json!({ "senha": "12345678", "acao": "financeiro" }));
    ok(&mut s, "gerente_encerrar", json!({ "acoes": ["nao_existe"] }));
    assert!(pode(&mut s, "financeiro"));
    // Trocar de pessoa na tela de entrada: nada sobra.
    ok(
        &mut s,
        "gerente_liberar",
        json!({ "senha": "12345678", "acoes": ["configuracoes", "backup", "simultaneidade"] }),
    );
    entrar(&mut s, "Bia", "1111");
    for a in todas {
        assert!(!pode(&mut s, a), "{a}: depois de sair e entrar, nada liberado");
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}

/// As listas que se põem em dia sozinhas (app/qml/EmDia.qml; B1 da revisão da volta 2 da frente receber-muitas-parcelas).
/// Com a tela parada, elas não podem deixar a senha do gerente valendo para sempre: a de consultar acaba 15 minutos depois
/// da última leitura, e cada leitura dá mais 15. Antes de cada conferência, a lista pergunta `permissao` SEM "consulta",
/// e só confere quem lê sem a senha. Aqui, o contrato de que ela depende:
/// - essa pergunta diz "não" a quem só tem a senha digitada, e não a renova: com ela de 20 em 20 segundos, a consulta acaba;
/// - a leitura da lista (e a `permissao` COM "consulta") renova: conferindo sozinha, a consulta não acabaria nunca;
/// - o gerente, e quem a loja deixou, leem sem a senha, e a resposta é "sim".
#[test]
fn em_dia_nao_renova_a_consulta_do_gerente() {
    let (pasta, _db, mut s) = loja("em-dia-gerente", 1);
    entrar(&mut s, "Bia", "1111");
    let partes = [
        ("financeiro", json!({ "acao": "financeiro" }), "pagar_painel", json!({ "texto": "", "quais": "abertas" })),
        ("financeiro", json!({ "acao": "financeiro" }), "cheques_painel", json!({ "texto": "", "quais": "carteira" })),
        (
            "simultaneidade",
            json!({ "acoes": ["configuracoes", "backup", "simultaneidade"] }),
            "auditoria_listar",
            json!({}),
        ),
        (
            "simultaneidade",
            json!({ "acoes": ["configuracoes", "backup", "simultaneidade"] }),
            "troca_historico",
            json!({}),
        ),
    ];
    let vinte = Duration::from_secs(20);
    let senha = |s: &mut Servico, liberar: &Value| {
        let mut d = liberar.clone();
        d["senha"] = json!("12345678");
        ok(s, "gerente_liberar", d);
    };
    for (acao, liberar, comando, dados) in &partes {
        // A tela parada: só a pergunta da lista, de 20 em 20 segundos, por 16 minutos.
        senha(&mut s, liberar);
        assert_eq!(chamar(&mut s, comando, dados.clone())["ok"], true, "{comando}: com a senha do gerente");
        for volta in 0..48 {
            s.envelhecer_liberacoes_para_teste(vinte);
            let r = ok(&mut s, "permissao", json!({ "acao": acao }));
            assert_eq!(
                r["pode"], false,
                "{comando}, volta {volta}: a senha digitada para consultar não é ler sem a senha"
            );
        }
        let r = chamar(&mut s, comando, dados.clone());
        assert_eq!(
            r["ok"], false,
            "{comando}: com a tela parada 16 minutos, a senha do gerente continuou valendo: {r}"
        );
        // Conferindo pela leitura da lista, ou pela `permissao` com "consulta", a consulta não acaba nunca.
        for consulta in [false, true] {
            senha(&mut s, liberar);
            for volta in 0..48 {
                s.envelhecer_liberacoes_para_teste(vinte);
                let leu = if consulta {
                    ok(&mut s, "permissao", json!({ "acao": acao, "consulta": true }))["pode"] == true
                } else {
                    chamar(&mut s, comando, dados.clone())["ok"] == true
                };
                assert!(leu, "{comando} (consulta: {consulta}), volta {volta}: a leitura renova a senha do gerente");
            }
            ok(&mut s, "gerente_encerrar", json!({}));
        }
    }
    // O gerente lê sem a senha; o caixa também, no que a loja deixou para todos (o Financeiro; a Simultaneidade nunca).
    entrar(&mut s, "Ana", "12345678");
    for (acao, _, _, _) in &partes {
        assert_eq!(ok(&mut s, "permissao", json!({ "acao": acao }))["pode"], true, "{acao}: o gerente");
    }
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}
