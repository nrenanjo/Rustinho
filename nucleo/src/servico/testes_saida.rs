//! 017 (T004, T005, T006 e T009): sair da loja e deixar de ser gerente, como as telas chamam. A troca entre os
//! computadores está em `troca/sync/testes_p4_beta.rs`, e a regra das contas, em `troca/protocolo4/contas.rs`.

use super::*;
use crate::troca::protocolo4::acao::{self, Quem};
use crate::troca::protocolo4::contas::{CorpoEvento, DeixarDeSerGerente, EstadoDasContas, Evento, SairDaLoja};
use crate::troca::protocolo4::formato::Resumo;
use crate::troca::protocolo4::{guardado, hex};
use crate::usuarios::{MARCADOR_DE_GERENTE, SEM_SENHA_DEFINIDA};

pub(super) const ANA: &str = "balcao-azul-2026";
pub(super) const BIA: &str = "vitrine-verde-2026";
/// A senha de operador com que todo mundo nasce nestes testes.
pub(super) const CAIXA: &str = "caixa-1111";
/// A senha de operador que a pessoa cria ao deixar de ser gerente.
const DEPOIS: &str = "escada-2727";
const CUIDA: &str = "martelo-9090";

pub(super) fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = crate::apoio_chave::chamar(NAO_REPETIR, comando, &dados.to_string(), |x| s.chamar(comando, x));
    serde_json::from_str(&r).unwrap()
}

#[track_caller]
pub(super) fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], true, "{comando}: {r}");
    r["dados"].clone()
}

/// (o campo, o texto) da recusa.
#[track_caller]
pub(super) fn erro(s: &mut Servico, comando: &str, dados: Value) -> (String, String) {
    let r = chamar(s, comando, dados);
    assert_eq!(r["ok"], false, "{comando}: {r}");
    let texto = |c: &str| r[c].as_str().unwrap_or_default().to_string();
    (texto("campo"), texto("erro"))
}

pub(super) fn e(campo: &str, texto: &str) -> (String, String) {
    (campo.to_string(), texto.to_string())
}

pub(super) fn montar(mut s: Servico) -> (Servico, String) {
    let d = json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": ANA, "senha2": ANA });
    let r = ok(&mut s, "configurar_inicio", d);
    let ana = r["usuario"]["id"].as_str().unwrap_or_default().to_string();
    let ana = if ana.is_empty() { s.sessao.as_ref().unwrap().usuario_id.clone() } else { ana };
    (s, ana)
}

/// A loja com a Ana (gerente) dentro.
pub(super) fn loja() -> (Servico, String) {
    montar(Servico::em_memoria().unwrap())
}

pub(super) fn operador(s: &mut Servico, nome: &str) -> String {
    let d = json!({ "nome": nome, "senha": CAIXA, "senha2": CAIXA, "ativo": true });
    ok(s, "usuario_salvar", d)["id"].as_str().unwrap().to_string()
}

/// A Ana (que está dentro) torna `id` gerente, com a senha `senha`.
pub(super) fn promover(s: &mut Servico, id: &str, nome: &str, senha: &str) {
    let d = json!({ "id": id, "nome": nome, "ativo": true, "gerente": true, "senha": senha, "senha2": senha,
                    "senha_gerente": ANA });
    ok(s, "usuario_salvar", d);
}

/// A loja com a Ana e a Bia gerentes; a Ana está dentro. (serviço, ana, bia)
pub(super) fn com_a_bia() -> (Servico, String, String) {
    let (mut s, ana) = loja();
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    (s, ana, bia)
}

#[track_caller]
pub(super) fn entrar(s: &mut Servico, id: &str, senha: &str) -> Value {
    ok(s, "entrar", json!({ "id": id, "senha": senha }))
}

pub(super) fn estado(s: &Servico) -> EstadoDasContas {
    let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
    guardado::contas(&s.banco.conn, &raiz).unwrap()
}

pub(super) fn conta_de(s: &Servico, id: &str) -> Resumo {
    let contas: Vec<Resumo> = estado(s).contas_que_entram(id).map(|c| c.id).collect();
    assert_eq!(contas.len(), 1);
    contas[0]
}

pub(super) fn contar(s: &Servico, sql: &str) -> i64 {
    s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// Quantos itens tem cada registro que uma saída muda: as contas, os eventos, as alterações e o histórico.
pub(super) fn gravados(s: &Servico) -> [i64; 4] {
    ["conta_evento WHERE tipo = 'criacao'", "conta_evento WHERE tipo <> 'criacao'", "alteracao", "auditoria"]
        .map(|t| contar(s, &format!("SELECT COUNT(*) FROM {t}")))
}

fn saidas(s: &Servico) -> i64 {
    contar(s, "SELECT COUNT(*) FROM conta_evento WHERE tipo IN ('sair_da_loja', 'deixar_de_ser_gerente')")
}

/// (gerente, ativo, senha_hash) da linha.
fn linha(s: &Servico, id: &str) -> (bool, bool, String) {
    let sql = "SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1";
    s.banco.conn.query_row(sql, [id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap()
}

/// A senha de operador da linha é `senha`?
fn confere(s: &Servico, id: &str, senha: &str) -> bool {
    crate::usuarios::senha_igual_a_de_operador(&s.banco.conn, id, senha).unwrap()
}

/// Quantas senhas erradas a pessoa tem anotadas neste computador.
pub(super) fn falhas(s: &Servico, id: &str) -> i64 {
    s.banco
        .conn
        .query_row("SELECT COALESCE(MAX(quantidade), 0) FROM entrada_falha WHERE usuario_id = ?1", [id], |l| l.get(0))
        .unwrap()
}

/// A saída da conta que `senha` abre, assinada em outro computador (ainda não chegou a este).
fn saida_assinada(conn: &rusqlite::Connection, id: &str, senha: &str, deixar_com: Option<&str>) -> Evento {
    let ac = acao::abrir(conn, senha, Quem::SoDoUsuario(id)).unwrap();
    let corpo = match deixar_com {
        Some(nova) => CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
            vistas: vec![],
            senha_operador: crate::usuarios::argon2_hash_para_teste(nova),
        }),
        None => CorpoEvento::SairDaLoja(SairDaLoja { vistas: vec![] }),
    };
    let ponta = guardado::contas(conn, &ac.raiz).unwrap().ponta(&ac.conta).unwrap();
    Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &crate::tempo::agora())
}

fn chega(conn: &rusqlite::Connection, evento: Evento) {
    let raiz = guardado::raiz(conn).unwrap().unwrap();
    guardado::aplicar(conn, &raiz, &[], &[evento], &[], &[]).unwrap();
}

/// Como se a saída chegasse de outro computador: o registro passa a ter a saída da conta que `senha` abre.
pub(super) fn chega_a_saida(s: &Servico, id: &str, senha: &str, deixar_com: Option<&str>) {
    let evento = saida_assinada(&s.banco.conn, id, senha, deixar_com);
    chega(&s.banco.conn, evento);
}

fn deixar(senha: &str) -> Value {
    json!({ "senha": senha, "senhaOperador": DEPOIS, "senhaOperador2": DEPOIS })
}

fn quem_cuida(id: &str) -> Value {
    json!({ "usuario": id, "senha": CAIXA, "senhaNova": CUIDA, "senhaNova2": CUIDA })
}

/// O pedido `d` com `quemCuida`.
fn com_quem(mut d: Value, quem: Value) -> Value {
    d["quemCuida"] = quem;
    d
}

/// O caso do dia a dia: a Bia deixa de ser gerente e continua, na mesma sessão, como operadora. Cada recusa diz o campo
/// e não grava nada; a saída grava um evento e um histórico; repetir (com a mesma chave ou com outra) não grava outro.
#[test]
fn deixar_de_ser_gerente_continua_na_loja_como_operador() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let da_bia = conta_de(&s, &bia);
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!(previa["ultimoGerente"], false, "{previa}");
    assert_eq!((&previa["texto"], &previa["textoOutraConta"]), (&json!(""), &json!("")));
    assert_eq!(previa["gerentes"], json!([{ "conta": hex(&conta_de(&s, &ana)), "nome": "Ana" }]));
    assert_eq!(previa["textoRascunhos"], TEXTO_O_QUE_FICA_DE_QUEM_SAI);
    assert_eq!((&previa["esperando"], &previa["outraConta"]), (&Value::Null, &json!(false)));

    let antes = gravados(&s);
    let cmd = "conta_deixar_de_ser_gerente";
    let com = |campo: &str, valor: &str| {
        let mut d = deixar(BIA);
        d[campo] = json!(valor);
        d
    };
    assert_eq!(
        erro(&mut s, cmd, com("senhaOperador2", "outra")),
        e("senhaOperador2", "As duas senhas não são iguais.")
    );
    let igual = json!({ "senha": BIA, "senhaOperador": BIA, "senhaOperador2": BIA });
    assert_eq!(erro(&mut s, cmd, igual), e("senhaOperador", acao::TEXTO_OPERADOR_IGUAL_A_DE_GERENTE));
    let curta = json!({ "senha": BIA, "senhaOperador": "1", "senhaOperador2": "1" });
    assert_eq!(erro(&mut s, cmd, curta).0, "senhaOperador");
    assert_eq!(erro(&mut s, cmd, deixar(ANA)).0, "senha", "a senha é a da própria pessoa, e não a de outro gerente");
    assert_eq!(gravados(&s), antes, "nenhuma recusa grava");
    assert_eq!((falhas(&s, "gerente"), falhas(&s, &bia)), (1, 0), "só a senha de gerente errada conta");

    let mut pedido = deixar(BIA);
    pedido["chaveOperacao"] = json!("saida-da-bia");
    let r = ok(&mut s, cmd, pedido.clone());
    assert_eq!(r["texto"], acao::TEXTO_DEIXOU_DE_SER_GERENTE);
    assert_eq!(r["outraConta"], false);
    let (gerente, ativo, _) = linha(&s, &bia);
    assert!(!gerente && ativo && confere(&s, &bia, DEPOIS));
    let depois = gravados(&s);
    assert_eq!(depois, [antes[0], antes[1] + 1, antes[2] + 2, antes[3] + 1], "uma saída, a linha e o histórico");
    let ultimas = "SELECT group_concat(tabela, ',') FROM (SELECT tabela FROM alteracao ORDER BY rowid DESC LIMIT 2)";
    let ultimas: String = s.banco.conn.query_row(ultimas, [], |l| l.get(0)).unwrap();
    assert_eq!(ultimas, "auditoria,usuario", "uma versão da linha, com a senha nova");
    assert!(!estado(&s).conta_pode_entrar(&da_bia));
    let sessao = ok(&mut s, "estado", json!({}))["usuario"].clone();
    assert_eq!((&sessao["id"], &sessao["gerente"]), (&json!(bia), &json!(false)), "a sessão continua, de operadora");

    // Repetir não duplica nada.
    let r = chamar(&mut s, cmd, pedido);
    assert!(r["ok"] == false || r["repetida"] == true, "{r}");
    assert_eq!(gravados(&s), depois, "a mesma chave");
    // A explicação, uma vez, na primeira ação de gerente; depois, a recusa de sempre.
    assert_eq!(erro(&mut s, cmd, deixar(BIA)).1, acao::TEXTO_DEIXOU_DE_SER_GERENTE);
    assert_eq!(erro(&mut s, cmd, deixar(BIA)).1, TEXTO_SO_PARA_GERENTES);
    assert_eq!(erro(&mut s, "conta_sair_da_loja", json!({ "senha": BIA })).1, TEXTO_SO_PARA_GERENTES);
    assert_eq!(gravados(&s), depois, "uma chave nova");
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({})), Value::Null);

    // Ressalva 1: a senha de operador que ela criou entra; a de gerente e a de antes da promoção, não.
    ok(&mut s, "sair", json!({}));
    for velha in [BIA, CAIXA] {
        assert_eq!(erro(&mut s, "entrar", json!({ "id": bia, "senha": velha })), e("senha", "Senha errada."));
    }
    let r = entrar(&mut s, &bia, DEPOIS);
    assert_eq!((&r["usuario"]["gerente"], &r["saidaValeu"]), (&json!(false), &Value::Null), "{r}");
    ok(&mut s, "sair", json!({}));
    // Quem ficou não é barrado.
    assert_eq!(entrar(&mut s, &ana, ANA)["usuario"]["gerente"], true);
    let lista = ok(&mut s, "usuarios_listar", json!({}));
    let da_lista = lista.as_array().unwrap().iter().find(|u| u["id"] == json!(bia)).unwrap();
    assert_eq!((&da_lista["saiuDaLoja"], &da_lista["semSenha"]), (&json!(false), &json!(false)), "{da_lista}");
}

/// A Bia sai da loja: a sessão acaba, ela não entra mais (a frase explica, e nenhuma tentativa conta como senha errada)
/// e quem ficou continua como antes.
#[test]
fn sair_da_loja_encerra_a_sessao_e_a_pessoa_nao_entra_mais() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let antes = gravados(&s);
    let r = ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA, "chaveOperacao": "saida-da-loja" }));
    assert_eq!((&r["outraConta"], &r["texto"]), (&json!(false), &json!("")));
    let depois = gravados(&s);
    assert_eq!([depois[0], depois[1], depois[3]], [antes[0], antes[1] + 1, antes[3] + 1]);
    assert_eq!(linha(&s, &bia), (false, false, SEM_SENHA_DEFINIDA.to_string()));
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null, "a sessão acabou");
    // Ninguém age sem entrar, nem repetindo o pedido.
    for (cmd, d) in [
        ("conta_sair_da_loja", json!({ "senha": BIA, "chaveOperacao": "saida-da-loja" })),
        ("conta_sair_da_loja", json!({ "senha": BIA })),
        ("usuarios_listar", json!({})),
        ("caixa_abrir", json!({ "valor": 0 })),
    ] {
        assert_eq!(chamar(&mut s, cmd, d)["ok"], false, "{cmd}");
    }
    assert_eq!(gravados(&s), depois);
    for senha in [BIA, CAIXA, "qualquer", BIA, CAIXA, "qualquer", BIA] {
        let r = erro(&mut s, "entrar", json!({ "id": bia, "senha": senha }));
        assert_eq!(r, e("senha", acao::TEXTO_CONTA_SAIU_DA_LOJA));
    }
    // A senha pode ter sido conferida fora da linha da tela, antes de a saída chegar.
    for login in [acao::Login::PeloResumo, acao::Login::SaiuDaLoja, acao::Login::Errada { contas_demais: false }] {
        let r = s
            .entrar_com(Entrada { id: bia.clone(), senha: BIA.to_string(), mostra_codigo: false }, login, None)
            .unwrap_err();
        assert_eq!(r.to_string(), acao::TEXTO_CONTA_SAIU_DA_LOJA);
    }
    assert_eq!(falhas(&s, &bia), 0, "não são senhas erradas");
    let r = entrar(&mut s, &ana, ANA);
    assert_eq!(r["usuario"]["gerente"], true);
    operador(&mut s, "Caio");
    let lista = ok(&mut s, "usuarios_listar", json!({}));
    let da_lista = lista.as_array().unwrap().iter().find(|u| u["id"] == json!(bia)).unwrap();
    assert_eq!((&da_lista["saiuDaLoja"], &da_lista["semSenha"]), (&json!(true), &json!(false)), "{da_lista}");
}

/// A loja nunca fica sem gerente: o último não sai (nem deixa de ser gerente), com o que fazer na frase, e nada é
/// gravado.
#[test]
fn o_ultimo_gerente_nao_sai() {
    let (mut s, ana) = loja();
    let saida = json!({ "senha": ANA });
    let casos = [("conta_sair_da_loja", saida.clone()), ("conta_deixar_de_ser_gerente", deixar(ANA))];
    for tem_gente in [false, true] {
        let texto = if tem_gente { acao::TEXTO_ULTIMO_GERENTE } else { acao::TEXTO_NINGUEM_PARA_CUIDAR };
        if tem_gente {
            operador(&mut s, "Caio");
        }
        let previa = ok(&mut s, "conta_saida_previa", json!({}));
        assert_eq!((&previa["ultimoGerente"], &previa["texto"]), (&json!(true), &json!(texto)));
        assert_eq!(previa["candidatos"].as_array().unwrap().len(), usize::from(tem_gente));
        assert_eq!((&previa["permissoesParaDeixar"], &previa["escolhasRestantes"]), (&json!(0), &json!(3)));
        let antes = gravados(&s);
        for (cmd, d) in &casos {
            assert_eq!(erro(&mut s, cmd, d.clone()), e("quemCuida", texto));
        }
        assert_eq!(gravados(&s), antes, "nada foi gravado");
    }
    // Um gerente que já saiu não conta.
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["ultimoGerente"], false);
    chega_a_saida(&s, &bia, BIA, None);
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!((&previa["ultimoGerente"], &previa["gerentes"]), (&json!(true), &json!([])));
    let nomes: Vec<&Value> = previa["candidatos"].as_array().unwrap().iter().map(|c| &c["nome"]).collect();
    assert_eq!(nomes, ["Caio"], "quem saiu da loja não cuida dela");
    for (cmd, d) in &casos {
        assert_eq!(erro(&mut s, cmd, d.clone()), e("quemCuida", acao::TEXTO_ULTIMO_GERENTE));
    }
    assert_eq!((saidas(&s), linha(&s, &ana).0), (1, true));
}

/// 017 (T011): quando não dá para escolher ninguém, a prévia já diz por quê, com o mesmo texto que o pedido receberia. Sem
/// isso, a pessoa escolheria alguém e digitaria seis senhas para só então ser recusada.
#[test]
fn a_previa_diz_por_que_nao_da_para_escolher() {
    let (mut s, ana) = loja();
    let motivo = |s: &mut Servico| {
        let p = ok(s, "conta_saida_previa", json!({}));
        let t = |c: &str| p[c].as_str().unwrap_or("falta").to_string();
        (p["ultimoGerente"] == json!(true), t("texto"), t("textoSemEscolha"), p["lojaCheia"].clone())
    };
    let ninguem = acao::TEXTO_NINGUEM_PARA_CUIDAR.to_string();
    assert_eq!(motivo(&mut s), (true, ninguem.clone(), ninguem, json!(false)));
    let caio = operador(&mut s, "Caio");
    assert_eq!(motivo(&mut s), (true, acao::TEXTO_ULTIMO_GERENTE.into(), String::new(), json!(false)));
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!(previa["textoSemSenha"], acao::TEXTO_QUEM_CUIDA_SEM_SENHA);
    // As três escolhas da conta já foram, e as três pessoas já saíram: a Ana volta a ser a última.
    for nome in ["Davi", "Eva", "Fábio"] {
        let id = operador(&mut s, nome);
        let ac = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_sucessor(&s.banco.conn, &ac, &id, CUIDA).unwrap();
        chega_a_saida(&s, &id, CUIDA, None);
    }
    let sem = acao::TEXTO_SEM_SUCESSORES.to_string();
    assert_eq!(motivo(&mut s), (true, sem.clone(), sem.clone(), json!(false)));
    let r = erro(&mut s, "conta_sair_da_loja", com_quem(json!({ "senha": ANA }), quem_cuida(&caio)));
    assert_eq!(r.1, sem, "o pedido diria o mesmo");
}

/// O último gerente escolhe quem passa a cuidar da loja: a pessoa confirma com a senha de operador dela e cria a de
/// gerente. Cada recusa diz o campo e não grava nada.
#[test]
fn quem_passa_a_cuidar_da_loja() {
    let (mut s, ana) = loja();
    let caio = operador(&mut s, "Caio");
    let (inativo, sem_senha) = (operador(&mut s, "Davi"), operador(&mut s, "Eva"));
    let conn = &s.banco.conn;
    conn.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&inativo]).unwrap();
    conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", [&sem_senha, SEM_SENHA_DEFINIDA]).unwrap();
    let cand = ok(&mut s, "conta_saida_previa", json!({}))["candidatos"].clone();
    let esperado = json!([{ "id": caio, "nome": "Caio", "temSenha": true },
                          { "id": sem_senha, "nome": "Eva", "temSenha": false }]);
    assert_eq!(cand, esperado);
    let com = |campo: &str, valor: &str| {
        let mut q = quem_cuida(&caio);
        q[campo] = json!(valor);
        com_quem(json!({ "senha": ANA }), q)
    };
    let antes = gravados(&s);
    let cmd = "conta_sair_da_loja";
    for (d, esperado) in [
        (com("usuario", &inativo), e("quemCuida", acao::TEXTO_QUEM_CUIDA_INATIVO)),
        (com("usuario", "ninguem"), e("quemCuida", acao::TEXTO_QUEM_CUIDA_INATIVO)),
        (com("usuario", &sem_senha), e("quemCuida", acao::TEXTO_QUEM_CUIDA_SEM_SENHA)),
        (com("senhaNova2", "outra"), e("quemCuidaSenhaNova2", "As duas senhas não são iguais.")),
        (com("senha", "errada"), e("quemCuidaSenha", acao::TEXTO_QUEM_CUIDA_SENHA_ERRADA)),
    ] {
        assert_eq!(erro(&mut s, cmd, d), esperado);
    }
    let mut igual = com("senhaNova", CAIXA);
    igual["quemCuida"]["senhaNova2"] = json!(CAIXA);
    assert_eq!(erro(&mut s, cmd, igual), e("quemCuidaSenhaNova", acao::TEXTO_QUEM_CUIDA_SENHAS_IGUAIS));
    let mut curta = com("senhaNova", "1");
    curta["quemCuida"]["senhaNova2"] = json!("1");
    assert_eq!(erro(&mut s, cmd, curta).0, "quemCuidaSenhaNova");
    assert_eq!((gravados(&s), falhas(&s, &caio)), (antes, 1), "nada gravado; só a senha errada dela conta");

    let saldo = estado(&s).saldo_da_ponta(&conta_de(&s, &ana)).unwrap();
    ok(&mut s, cmd, com_quem(json!({ "senha": ANA }), quem_cuida(&caio)));
    assert_eq!(linha(&s, &ana), (false, false, SEM_SENHA_DEFINIDA.to_string()));
    let depois = gravados(&s);
    assert_eq!([depois[0], depois[3]], [antes[0] + 1, antes[3] + 2], "uma conta; no histórico, quem saiu e quem cuida");
    let r = entrar(&mut s, &caio, CUIDA);
    assert_eq!(r["usuario"]["gerente"], true);
    let e_ = estado(&s);
    assert_eq!(e_.saldo_da_ponta(&conta_de(&s, &caio)), Some(saldo), "recebe todas as permissões, sem gastar uma");
    assert_eq!(saidas(&s), 1);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["ultimoGerente"], true, "agora é ele");
    // As senhas erradas de quem cuida têm a mesma espera do login.
    let bia = operador(&mut s, "Bia");
    let mut d = com_quem(json!({ "senha": CUIDA }), quem_cuida(&bia));
    d["quemCuida"]["senha"] = json!("errada");
    let respostas: Vec<_> = (0..8).map(|_| erro(&mut s, cmd, d.clone())).collect();
    assert!(respostas.iter().all(|r| r.0 == "quemCuidaSenha"), "{respostas:?}");
    assert_ne!(respostas[7].1, acao::TEXTO_QUEM_CUIDA_SENHA_ERRADA, "manda esperar");
    assert_eq!(saidas(&s), 1);
}

/// Quem já é gerente não recebe a loja (a saída é a comum), e deixar a loja com alguém não depende de ser o último.
#[test]
fn quem_ja_e_gerente_nao_e_escolhido_e_deixar_de_ser_com_quem_cuide() {
    let (mut s, ana, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    let antes = gravados(&s);
    for quem in [&bia, &ana] {
        let r = erro(&mut s, "conta_deixar_de_ser_gerente", com_quem(deixar(ANA), quem_cuida(quem)));
        assert_eq!(r, e("quemCuida", acao::TEXTO_JA_E_GERENTE));
    }
    assert_eq!(gravados(&s), antes);
    ok(&mut s, "conta_deixar_de_ser_gerente", com_quem(deixar(ANA), quem_cuida(&caio)));
    assert!(!linha(&s, &ana).0 && linha(&s, &caio).0);
    assert_eq!((gravados(&s)[0], saidas(&s)), (antes[0] + 1, 1));
}

/// "Nada se perde": a tela guarda sozinha 600 ms depois da última tecla. Esse guardar pode chegar antes ou depois do
/// comando que encerra a sessão; nos dois casos o último toque fica no rascunho, no nome da pessoa, e um gerente o abre.
#[test]
fn o_ultimo_toque_fica_no_rascunho_de_quem_saiu() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let guardar = |nome: &str| json!({ "tipo": "peca", "alvoId": "", "titulo": "Peça nova", "estado": { "nome": nome }, "percurso": [] });
    let primeiro = ok(&mut s, "trabalho_guardar", guardar("Farol"));
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    // O temporizador da tela disparou depois do botão.
    let mut ultimo = guardar("Farol dianteiro");
    ultimo["id"] = primeiro["id"].clone();
    let r = ok(&mut s, "trabalho_guardar", ultimo.clone());
    assert_eq!(r["id"], primeiro["id"], "o mesmo rascunho");
    // Só guardar: nada mais da sessão dela.
    for cmd in ["trabalho_listar", "trabalho_abrir", "trabalho_descartar", "estoque_entrada"] {
        assert_eq!(chamar(&mut s, cmd, ultimo.clone())["ok"], false, "{cmd}");
    }
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null);
    entrar(&mut s, &ana, ANA);
    let d = json!({ "id": primeiro["id"], "motivo": "Continuar o cadastro" });
    let aberto = ok(&mut s, "trabalho_gerente_abrir", d);
    assert!(aberto.to_string().contains("Farol dianteiro"), "{aberto}");
    // Com outra pessoa dentro, o que chega é dela, e nunca mais no nome de quem saiu.
    ok(&mut s, "trabalho_guardar", guardar("Retrovisor"));
    let dono = "SELECT COUNT(*) FROM trabalho WHERE usuario_id = ?1";
    let quantos = |s: &Servico, id: &str| -> i64 { s.banco.conn.query_row(dono, [id], |l| l.get(0)).unwrap() };
    assert_eq!((quantos(&s, &bia), quantos(&s, &ana)), (1, 1));
    // Depois do "sair" da Ana, ninguém guarda mais nada sem entrar.
    ok(&mut s, "sair", json!({}));
    assert_eq!(chamar(&mut s, "trabalho_guardar", guardar("Pneu"))["ok"], false);
}

/// O mesmo quando a sessão acaba por outra pessoa: a saída que chegou de outro computador, ou um gerente que desativou o
/// usuário. O guardar que chega primeiro também não se perde nem encerra a sessão sem a frase.
#[test]
fn o_ultimo_toque_fica_no_rascunho_quando_a_sessao_acaba_por_fora() {
    for saiu in [true, false] {
        let (mut s, _ana, bia) = com_a_bia();
        let quem = if saiu { bia } else { operador(&mut s, "Caio") };
        entrar(&mut s, &quem, if saiu { BIA } else { CAIXA });
        let guardar = |nome: &str, id: &Value| {
            json!({ "id": id, "tipo": "peca", "alvoId": "", "titulo": "Peça nova", "estado": { "nome": nome },
                    "percurso": [] })
        };
        if saiu {
            chega_a_saida(&s, &quem, BIA, None);
        } else {
            s.banco.conn.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&quem]).unwrap();
        }
        let id = ok(&mut s, "trabalho_guardar", guardar("Farol", &json!("")))["id"].clone();
        let texto = if saiu { acao::TEXTO_SESSAO_DE_QUEM_SAIU } else { TEXTO_SESSAO_DE_DESATIVADO };
        assert_eq!(erro(&mut s, "trabalho_listar", json!({})), e("sessao", texto), "saiu={saiu}");
        assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null, "a sessão acabou");
        ok(&mut s, "trabalho_guardar", guardar("Farol dianteiro", &id));
        let (dono, dados): (String, String) = s
            .banco
            .conn
            .query_row("SELECT usuario_id, estado_json FROM trabalho", [], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap();
        assert_eq!(dono, quem);
        assert!(dados.contains("Farol dianteiro"), "{dados}");
        // Depois do "sair" da tela, ninguém guarda mais nada no nome dela.
        ok(&mut s, "sair", json!({}));
        assert_eq!(chamar(&mut s, "trabalho_guardar", guardar("Pneu", &id))["ok"], false);
    }
}

/// 017 (T005): a senha que ainda não vale neste computador tem a frase dela, sem contar como errada: o aviso de que falta
/// definir, um valor que não se lê e o marcador numa linha de operador.
#[test]
fn a_senha_que_ainda_nao_vale_tem_a_frase_dela() {
    let (mut s, ana, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    chega_a_saida(&s, &bia, BIA, Some(DEPOIS));
    ok(&mut s, "sair", json!({}));
    for (quem, guardada) in [
        (&caio, SEM_SENHA_DEFINIDA),
        (&caio, "nao-se-le"),
        (&bia, SEM_SENHA_DEFINIDA),
        (&bia, "nao-se-le"),
        (&bia, MARCADOR_DE_GERENTE),
    ] {
        s.banco.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", [quem.as_str(), guardada]).unwrap();
        for _ in 0..4 {
            let r = erro(&mut s, "entrar", json!({ "id": quem, "senha": CAIXA }));
            assert_eq!(r, e("senha", acao::TEXTO_SENHA_AINDA_NAO_VALE), "{guardada}");
        }
        assert_eq!(falhas(&s, quem), 0);
    }
    // A saída desta pessoa: um gerente define a senha, mesmo com o marcador que ficou na linha (N-1).
    entrar(&mut s, &ana, ANA);
    let lista = ok(&mut s, "usuarios_listar", json!({}));
    let sem_senha =
        |id: &str| lista.as_array().unwrap().iter().find(|u| u["id"] == json!(id)).unwrap()["semSenha"].clone();
    assert_eq!((sem_senha(&bia), sem_senha(&caio), sem_senha(&ana)), (json!(true), json!(true), json!(false)));
    ok(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": true, "senha": CUIDA, "senha2": CUIDA }));
    ok(&mut s, "sair", json!({}));
    entrar(&mut s, &bia, CUIDA);
}

/// Ressalva 2: quem saiu da loja volta com um cadastro novo. Reativar, promover ou definir uma senha pela ficha é recusado
/// com a explicação (antes, a resposta era "salvo" e a troca de dados desfazia em silêncio). Corrigir o nome, sim.
#[test]
fn a_ficha_de_quem_saiu_da_loja_explica_em_vez_de_desfazer() {
    let (mut s, _ana, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    promover(&mut s, &caio, "Caio", BIA);
    chega_a_saida(&s, &bia, BIA, None);
    chega_a_saida(&s, &caio, BIA, Some(DEPOIS));
    let ficha = |id: &str, nome: &str, mais: Value| {
        let mut d = json!({ "id": id, "nome": nome, "ativo": false, "gerente": false, "senha_gerente": ANA });
        d.as_object_mut().unwrap().extend(mais.as_object().unwrap().clone());
        d
    };
    let antes = (gravados(&s), linha(&s, &bia));
    let promove = json!({ "gerente": true, "ativo": true, "senha": CUIDA, "senha2": CUIDA });
    for (campo, mais) in [
        ("ativo", json!({ "ativo": true })),
        ("gerente", promove.clone()),
        ("gerente", json!({ "gerente": true })),
        ("senha", json!({ "senha": CUIDA, "senha2": CUIDA })),
    ] {
        let r = erro(&mut s, "usuario_salvar", ficha(&bia, "Bia", mais));
        assert_eq!(r, e(campo, acao::TEXTO_PESSOA_SAIU_DA_LOJA));
    }
    assert_eq!((gravados(&s), linha(&s, &bia)), antes);
    ok(&mut s, "usuario_salvar", ficha(&bia, "Bia Souza", json!({})));
    assert_eq!(linha(&s, &bia), antes.1, "só o nome muda");
    // Quem só deixou de ser gerente é um operador como os outros: desativar, reativar, senha nova e promover de novo.
    let refeita = |s: &Servico| {
        guardado::refazer_usuarios(&s.banco.conn, &estado(s)).unwrap();
        linha(s, &caio)
    };
    ok(&mut s, "usuario_salvar", ficha(&caio, "Caio", json!({})));
    assert!(!refeita(&s).1, "desativado, e a troca de dados não desfaz");
    ok(&mut s, "usuario_salvar", ficha(&caio, "Caio", json!({ "ativo": true, "senha": CAIXA, "senha2": CAIXA })));
    assert!(refeita(&s).1 && confere(&s, &caio, CAIXA));
    ok(&mut s, "usuario_salvar", ficha(&caio, "Caio", promove));
    assert_eq!(refeita(&s), (true, true, MARCADOR_DE_GERENTE.to_string()));
}

/// A saída que chegou de outro computador com a sessão aberta: a pessoa segue como operadora e a frase aparece uma vez, na
/// primeira ação de gerente. Promovida de novo no meio, ela só volta a agir como gerente quando entrar de novo.
#[test]
fn a_sessao_aberta_de_quem_deixou_de_ser_gerente_em_outro_computador() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    chega_a_saida(&s, &bia, BIA, Some(DEPOIS));
    let acao_da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::criar_conta(&s.banco.conn, &acao_da_ana, &bia, CUIDA).unwrap();
    assert!(linha(&s, &bia).0, "a pré-condição: a linha já é de gerente de novo");
    ok(&mut s, "usuarios_entrada", json!({}));
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({})), Value::Null, "a conta desta sessão saiu");
    let nova = json!({ "nome": "Davi", "senha": CAIXA, "senha2": CAIXA, "ativo": true });
    let r = erro(&mut s, "usuario_salvar", nova.clone());
    assert_eq!(r.1, acao::TEXTO_DEIXOU_DE_SER_GERENTE);
    assert_ne!(erro(&mut s, "usuario_salvar", nova.clone()).1, acao::TEXTO_DEIXOU_DE_SER_GERENTE, "uma vez só");
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["gerente"], false);
    assert_eq!(entrar(&mut s, &bia, CUIDA)["usuario"]["gerente"], true);
    ok(&mut s, "usuario_salvar", nova);
}

/// 017 (desenho v2.1, N-14): algo do que foi conferido muda entre a senha e a gravação. Uma vez, tudo é conferido de novo e
/// a saída acontece; se continua mudando, a pessoa tenta de novo, e nada foi gravado.
#[test]
fn o_que_muda_no_meio_e_conferido_de_novo_uma_vez() {
    let pasta = std::env::temp_dir().join(format!("rustinho-saida-{}", crate::tempo::novo_id()));
    let caminho = pasta.join("rustinho.db");
    let (mut s, _) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let caio = operador(&mut s, "Caio");
    let pedido = |senha: &str| com_quem(json!({ "senha": senha }), quem_cuida(&caio));
    // A cada volta, até `vezes`, outra conexão grava a mesma senha do Caio com outro resumo (como a troca de dados).
    let mudar = |vezes: usize| {
        let outra = Banco::abrir(&caminho).unwrap();
        let caio = caio.clone();
        let mut volta = 0;
        ANTES_DA_SAIDA.with(|f| {
            *f.borrow_mut() = Some(Box::new(move || {
                volta += 1;
                if volta <= vezes {
                    let resumo = crate::usuarios::resumo_da_senha(CAIXA).unwrap();
                    outra.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", [&caio, &resumo]).unwrap();
                }
            }));
        });
    };
    mudar(9);
    let contas = |s: &Servico| (gravados(s)[0], gravados(s)[1]);
    let antes = contas(&s);
    assert_eq!(erro(&mut s, "conta_sair_da_loja", pedido(ANA)).1, acao::TEXTO_OUTRA_MUDANCA);
    let mut d = com_quem(deixar(ANA), quem_cuida(&caio));
    assert_eq!(erro(&mut s, "conta_deixar_de_ser_gerente", d.clone()).1, acao::TEXTO_OUTRA_MUDANCA);
    assert_eq!(contas(&s), antes, "nada foi gravado");
    mudar(1);
    ok(&mut s, "conta_deixar_de_ser_gerente", d.take());
    assert_eq!((contas(&s).0, saidas(&s)), (antes.0 + 1, 1));
    // A senha de operador do Caio era outra na segunda volta: não vale a conferida antes.
    ANTES_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    drop(s);
    let _ = std::fs::remove_dir_all(pasta);
}

/// A loja em que as duas gerentes saíram ao mesmo tempo, cada uma num computador (a Ana, para continuar como operadora com a
/// senha `ana_fica_com`; a Bia, da loja), e a que sobrou é a Ana (`da_ana`) ou a Bia. Quem espera depende dos resumos dos
/// dois eventos: a loja é refeita até ser quem o teste pede. (serviço, ana, bia)
fn saidas_ao_mesmo_tempo(da_ana: bool, ana_fica_com: &str) -> (Servico, String, String) {
    loop {
        let (s, ana, bia) = com_a_bia();
        chega_a_saida(&s, &bia, BIA, None);
        chega_a_saida(&s, &ana, ANA, Some(ana_fica_com));
        assert_ne!(linha(&s, &ana).0, linha(&s, &bia).0, "uma das duas continua");
        if linha(&s, &ana).0 == da_ana {
            return (s, ana, bia);
        }
    }
}

/// 017 (desenho v2 §2.1): duas gerentes saem ao mesmo tempo, cada uma num computador: a que sobrou continua, e a saída dela
/// espera. Pedir de novo não repete o registro; a de outro tipo é explicada; e, com quem cuide da loja, a que esperava
/// passa a valer, com a senha escolhida agora.
#[test]
fn a_saida_que_espera_nao_se_repete_e_vale_com_quem_cuide() {
    for deixou in [true, false] {
        let (mut s, ana, bia) = saidas_ao_mesmo_tempo(deixou, "senha-de-antes-1");
        let (fica, senha) = if deixou { (ana, ANA) } else { (bia, BIA) };
        let conn = &s.banco.conn;
        let caio = usuarios::criar(conn, &s.banco.dispositivo, "Caio", CAIXA, true).unwrap().id;
        let _ = chamar(&mut s, "sair", json!({}));
        let r = entrar(&mut s, &fica, senha);
        assert_eq!((&r["saidaEsperando"], &r["saidaValeu"]), (&json!(acao::TEXTO_SAIDA_ESPERANDO), &Value::Null));
        let previa = ok(&mut s, "conta_saida_previa", json!({}));
        let qual = if deixou { "deixar_de_ser_gerente" } else { "sair_da_loja" };
        assert_eq!((&previa["esperando"], &previa["texto"]), (&json!(qual), &json!(acao::TEXTO_SAIDA_ESPERANDO)));
        let mesma = if deixou { "conta_deixar_de_ser_gerente" } else { "conta_sair_da_loja" };
        let outra = if deixou { "conta_sair_da_loja" } else { "conta_deixar_de_ser_gerente" };
        let antes = gravados(&s);
        assert_eq!(erro(&mut s, mesma, deixar(senha)), e("quemCuida", acao::TEXTO_SAIDA_ESPERANDO));
        let espera = if deixou { acao::TEXTO_ESPERA_DEIXAR_DE_SER } else { acao::TEXTO_ESPERA_SAIR_DA_LOJA };
        assert_eq!(erro(&mut s, outra, deixar(senha)).1, espera);
        assert_eq!(erro(&mut s, outra, com_quem(deixar(senha), quem_cuida(&caio))).1, espera);
        assert_eq!(gravados(&s), antes, "nada se repete no registro");
        ok(&mut s, mesma, com_quem(deixar(senha), quem_cuida(&caio)));
        assert_eq!((saidas(&s), gravados(&s)[0]), (2, antes[0] + 1), "só a conta nova");
        let (gerente, ativo, _) = linha(&s, &fica);
        assert_eq!((gerente, ativo), (false, deixou));
        assert_eq!(confere(&s, &fica, DEPOIS), deixou, "a senha escolhida agora");
        assert!(linha(&s, &caio).0);
    }
}

/// 017 (T006; desenho v2 §2.1): a saída que esperava passa a valer quando a loja ganha outro gerente. A pessoa fica
/// sabendo uma vez, ao entrar.
#[test]
fn quem_esperava_fica_sabendo_uma_vez_que_a_saida_valeu() {
    let (mut s, ana, _) = saidas_ao_mesmo_tempo(true, DEPOIS);
    let caio = operador(&mut s, "Caio");
    ok(&mut s, "sair", json!({}));
    assert_eq!(entrar(&mut s, &ana, ANA)["saidaEsperando"], acao::TEXTO_SAIDA_ESPERANDO);
    promover(&mut s, &caio, "Caio", CUIDA);
    let r = ok(&mut s, "estado", json!({}));
    assert_eq!(r["saidaEsperando"], Value::Null, "já vale");
    ok(&mut s, "usuarios_entrada", json!({}));
    assert_eq!(erro(&mut s, "conta_sair_da_loja", json!({ "senha": ANA })).1, acao::TEXTO_DEIXOU_DE_SER_GERENTE);
    ok(&mut s, "sair", json!({}));
    let r = entrar(&mut s, &ana, DEPOIS);
    assert_eq!((&r["saidaValeu"], &r["usuario"]["gerente"]), (&json!(acao::TEXTO_SAIDA_VALEU), &json!(false)));
    ok(&mut s, "sair", json!({}));
    assert_eq!(entrar(&mut s, &ana, DEPOIS)["saidaValeu"], Value::Null, "uma vez só");
}

/// 017 (T009; desenho v2.1, N-6; v2.2, A6): a gerente deixa permissões de criar gerentes com outra, que recebe só as de
/// quem ela escolheu. Repetir não recebe duas vezes.
#[test]
fn as_permissoes_de_criar_gerentes_mudam_de_mao() {
    let (mut s, ana, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    promover(&mut s, &caio, "Caio", CUIDA);
    let (da_ana, da_bia, do_caio) = (conta_de(&s, &ana), conta_de(&s, &bia), conta_de(&s, &caio));
    let passar =
        |para: &Resumo, quantas: u32, senha: &str| json!({ "para": hex(para), "quantas": quantas, "senha": senha });
    let saldo = |s: &Servico, conta: &Resumo| estado(s).saldo_da_ponta(conta).unwrap();
    let antes = (gravados(&s), saldo(&s, &da_ana), saldo(&s, &da_bia));
    for (d, campo) in [
        (passar(&da_bia, 0, ANA), "quantas"),
        (passar(&da_bia, antes.1 + 1, ANA), "quantas"),
        (passar(&da_ana, 1, ANA), "para"),
        (json!({ "para": "xx", "quantas": 1, "senha": ANA }), "para"),
        (passar(&da_bia, 1, BIA), "senha"),
    ] {
        assert_eq!(erro(&mut s, "vagas_passar", d).0, campo);
    }
    assert_eq!(gravados(&s), antes.0);
    let mut d = passar(&da_bia, 5, ANA);
    d["chaveOperacao"] = json!("deixar-cinco");
    ok(&mut s, "vagas_passar", d.clone());
    let r = chamar(&mut s, "vagas_passar", d);
    assert!(r["ok"] == false || r["repetida"] == true, "{r}");
    assert_eq!(saldo(&s, &da_ana), antes.1 - 5, "uma vez só");
    entrar(&mut s, &caio, CUIDA);
    ok(&mut s, "vagas_passar", passar(&da_bia, 1, CUIDA));
    entrar(&mut s, &bia, BIA);
    let ofertas = ok(&mut s, "vagas_ofertas", json!({}));
    let uma = |conta: &Resumo, nome: &str, quantas: u32| json!({ "de": hex(conta), "nome": nome, "quantas": quantas });
    assert_eq!(ofertas, json!([uma(&da_ana, "Ana", 5), uma(&do_caio, "Caio", 1)]));
    for de in ["xx".to_string(), hex(&da_bia)] {
        assert_eq!(erro(&mut s, "vagas_aceitar", json!({ "de": de, "senha": BIA })).1, acao::TEXTO_SEM_OFERTAS);
    }
    let aceita = json!({ "de": hex(&da_ana), "senha": BIA, "chaveOperacao": "receber-da-ana" });
    assert_eq!(ok(&mut s, "vagas_aceitar", aceita.clone())["quantas"], 5);
    let r = chamar(&mut s, "vagas_aceitar", aceita);
    assert!(r["ok"] == false || r["repetida"] == true, "{r}");
    assert_eq!(saldo(&s, &da_bia), antes.2 + 5, "só as da Ana, uma vez");
    assert_eq!(ok(&mut s, "vagas_ofertas", json!({})), json!([uma(&do_caio, "Caio", 1)]));
    // Quem não é gerente não vê nem mexe.
    ok(&mut s, "conta_deixar_de_ser_gerente", deixar(BIA));
    assert_eq!(ok(&mut s, "p4_mudancas_restantes", json!({}))["restantes"], Value::Null, "a conta dela saiu");
    assert_eq!(ok(&mut s, "vagas_ofertas", json!({})), json!([]));
    assert_eq!(erro(&mut s, "vagas_passar", passar(&da_ana, 1, BIA)).1, acao::TEXTO_DEIXOU_DE_SER_GERENTE);
    for (cmd, d) in
        [("vagas_passar", passar(&da_ana, 1, BIA)), ("vagas_aceitar", json!({ "de": hex(&do_caio), "senha": BIA }))]
    {
        assert_eq!(erro(&mut s, cmd, d).1, TEXTO_SO_PARA_GERENTES);
    }
}

/// O que aparece a quem tinha a saída da loja esperando, quando ela passa a valer com a sessão aberta.
const SAIDA_DA_LOJA_VALEU: &str = "Sua saída valeu: a loja já tem outro gerente. O que você estava preenchendo ficou \
     guardado. Na maior parte dos casos, um gerente da loja pode recuperar.";

/// Parecer da v1 (ressalva 1): a gerente cuja saída esperava torna outra pessoa gerente. A mudança foi gravada, e a
/// resposta diz isso; é o comando seguinte que acaba a sessão, com o que aconteceu de verdade (nada veio de outro
/// computador).
#[test]
fn quem_esperava_e_torna_outra_pessoa_gerente_recebe_a_resposta_certa() {
    for deixou in [false, true] {
        let (mut s, ana, bia) = saidas_ao_mesmo_tempo(deixou, DEPOIS);
        let (fica, senha) = if deixou { (ana, ANA) } else { (bia, BIA) };
        let conn = &s.banco.conn;
        let caio = usuarios::criar(conn, &s.banco.dispositivo, "Caio", CAIXA, true).unwrap().id;
        ok(&mut s, "sair", json!({}));
        entrar(&mut s, &fica, senha);
        let d = json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": CUIDA, "senha2": CUIDA,
                        "senha_gerente": senha, "chaveOperacao": "promover-o-caio" });
        let r = chamar(&mut s, "usuario_salvar", d);
        assert_eq!((&r["ok"], &r["dados"]["gerente"]), (&json!(true), &json!(true)), "{r}");
        assert!(linha(&s, &caio).0 && !linha(&s, &fica).0, "foi gravado, e a saída valeu");
        if deixou {
            assert_eq!(ok(&mut s, "estado", json!({}))["saidaEsperando"], Value::Null);
            assert_eq!(ok(&mut s, "conta_saida_previa", json!({})), Value::Null, "continua, como operadora");
        } else {
            assert_eq!(erro(&mut s, "usuarios_listar", json!({})), e("sessao", SAIDA_DA_LOJA_VALEU));
            assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null, "a sessão acabou");
            assert_eq!(erro(&mut s, "entrar", json!({ "id": fica, "senha": senha })).1, acao::TEXTO_CONTA_SAIU_DA_LOJA);
        }
    }
}

/// O mesmo com a sessão aberta desde antes de a saída esperar, e com o outro gerente chegando de outro computador.
#[test]
fn a_saida_que_esperava_vale_com_a_sessao_aberta() {
    let (mut s, _, bia) = saidas_ao_mesmo_tempo(false, DEPOIS);
    let conta = conta_de(&s, &bia);
    s.sessao = Some(Sessao { usuario_id: bia.clone(), nome: "Bia".into(), gerente: true, conta: Some(conta) });
    let conn = &s.banco.conn;
    let caio = usuarios::criar(conn, &s.banco.dispositivo, "Caio", CAIXA, true).unwrap().id;
    let da_bia = acao::abrir(conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
    ok(&mut s, "usuarios_listar", json!({}));
    acao::criar_conta(&s.banco.conn, &da_bia, &caio, CUIDA).unwrap();
    assert_eq!(erro(&mut s, "usuarios_listar", json!({})), e("sessao", SAIDA_DA_LOJA_VALEU));
}

/// Quem desativa o próprio cadastro (um operador, com "Usuários" liberado para todos) também recebe a resposta de que foi
/// gravado; a sessão acaba no comando seguinte.
#[test]
fn quem_desativa_a_si_recebe_a_resposta_de_que_gravou() {
    let (mut s, _) = loja();
    let caio = operador(&mut s, "Caio");
    ok(&mut s, "gerente_salvar", json!({ "acoes": { "usuarios": false }, "gerentes": {}, "senha": ANA }));
    entrar(&mut s, &caio, CAIXA);
    let r = ok(&mut s, "usuario_salvar", json!({ "id": caio, "nome": "Caio", "ativo": false }));
    assert_eq!(r["ativo"], false);
    assert_eq!(erro(&mut s, "usuarios_listar", json!({})), e("sessao", TEXTO_SESSAO_DE_DESATIVADO));
}

/// 017 (desenho v2.2, A7): a frase de quem saiu da loja, e a de quem foi desativado, nos três lugares em que a sessão
/// acaba: o começo de qualquer comando, a senha do gerente e a conferência da compra (nos dois últimos, a mudança chega
/// enquanto a senha é conferida).
#[test]
fn a_frase_de_quem_saiu_nos_tres_lugares() {
    let conferencia = json!({ "id": "nenhuma", "situacao": "autorizada", "protocolo": "1", "conferidoEm": "03/12/2026 12:00", "senha": ANA });
    let lugares = [
        ("usuarios_listar", json!({}), false),
        ("gerente_liberar", json!({ "senha": ANA, "acao": "usuarios" }), true),
        ("compra_conferir_autorizacao", conferencia, true),
    ];
    for (comando, dados, no_meio) in lugares {
        for saiu in [true, false] {
            let pasta = std::env::temp_dir().join(format!("rustinho-frase-{}", crate::tempo::novo_id()));
            let caminho = pasta.join("rustinho.db");
            let (mut s, _) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
            let bia = operador(&mut s, "Bia");
            promover(&mut s, &bia, "Bia", BIA);
            let caio = operador(&mut s, "Caio");
            let quem = if saiu { bia.clone() } else { caio.clone() };
            entrar(&mut s, &quem, if saiu { BIA } else { CAIXA });
            let outra = Banco::abrir(&caminho).unwrap();
            let evento = saida_assinada(&outra.conn, &bia, BIA, None);
            let mut uma_vez = Some(move || {
                if saiu {
                    chega(&outra.conn, evento);
                } else {
                    outra.conn.execute("UPDATE usuario SET ativo = 0 WHERE id = ?1", [&caio]).unwrap();
                }
            });
            if no_meio {
                acao::derivacoes::observar(move || {
                    if let Some(f) = uma_vez.take() {
                        f();
                    }
                });
            } else {
                uma_vez.take().unwrap()();
            }
            let texto = if saiu { acao::TEXTO_SESSAO_DE_QUEM_SAIU } else { TEXTO_SESSAO_DE_DESATIVADO };
            assert_eq!(erro(&mut s, comando, dados.clone()), e("sessao", texto), "{comando}, saiu={saiu}");
            acao::derivacoes::observar(|| {});
            drop(s);
            let _ = std::fs::remove_dir_all(pasta);
        }
    }
}

/// O "guardar" de quem perdeu a sessão vale só no banco da loja dela: restaurar uma cópia, entrar em outra loja ou desistir
/// dela acaba com ele.
#[test]
fn a_despedida_acaba_quando_o_banco_e_trocado() {
    let guardar =
        json!({ "tipo": "peca", "alvoId": "", "titulo": "Peça nova", "estado": { "nome": "Farol" }, "percurso": [] });
    for comando in TROCAM_O_BANCO {
        let (mut s, _, bia) = com_a_bia();
        entrar(&mut s, &bia, BIA);
        ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
        ok(&mut s, "trabalho_guardar", guardar.clone());
        let _ = chamar(&mut s, comando, json!({}));
        assert!(s.despedida.is_none(), "{comando}");
        assert_eq!(erro(&mut s, "trabalho_guardar", guardar.clone()).0, "sessao", "{comando}");
        assert_eq!(contar(&s, "SELECT COUNT(*) FROM trabalho"), 1, "{comando}: só o de antes");
    }
}

/// Sair da loja pelo botão é um encerramento normal: na próxima abertura, ninguém recebe o aviso de queda.
#[test]
fn sair_da_loja_encerra_a_sessao_deste_computador_como_o_sair() {
    let (mut s, _, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let aberta = "SELECT COUNT(*) FROM sessao_local WHERE limpa = 0 AND usuario_id = (SELECT id FROM usuario WHERE nome = 'Bia')";
    assert_eq!(contar(&s, aberta), 1, "a pré-condição");
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    assert_eq!(contar(&s, aberta), 0);
}

const JA_SAIU: &str =
    "Você já saiu da loja com a sua outra conta de gerente. Com esta, só dá para sair da loja também. \
     Para continuar trabalhando aqui, peça depois a um gerente para cadastrar você de novo.";

/// Parecer da v1 (ressalva 6): duas contas de gerente no mesmo cadastro. Depois de sair da loja com uma, "deixar de ser
/// gerente" com a outra não deixaria a pessoa continuar: é recusado com a explicação, sem gravar nada.
#[test]
fn com_duas_contas_quem_saiu_da_loja_com_uma_nao_continua_com_a_outra() {
    let (mut s, ana, bia) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    entrar(&mut s, &bia, BIA);
    assert_eq!(ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }))["outraConta"], true);
    entrar(&mut s, &bia, CUIDA);
    let antes = gravados(&s);
    assert_eq!(erro(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA)).1, JA_SAIU);
    assert_eq!((gravados(&s), linha(&s, &bia).0), (antes, true), "nada mudou: continua gerente");
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["textoSoSairDaLoja"], JA_SAIU);
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": CUIDA }));
    assert_eq!(erro(&mut s, "entrar", json!({ "id": bia, "senha": CUIDA })).1, acao::TEXTO_CONTA_SAIU_DA_LOJA);
}

/// E quem deixa de ser gerente com as duas continua como operador, com a última senha de operador que criou.
#[test]
fn com_duas_contas_quem_deixa_de_ser_gerente_com_as_duas_continua() {
    let (mut s, ana, bia) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    entrar(&mut s, &bia, BIA);
    let primeira = json!({ "senha": BIA, "senhaOperador": "outra-de-caixa-1", "senhaOperador2": "outra-de-caixa-1" });
    assert_eq!(ok(&mut s, "conta_deixar_de_ser_gerente", primeira)["outraConta"], true);
    entrar(&mut s, &bia, CUIDA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["textoSoSairDaLoja"], "");
    ok(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA));
    let (gerente, ativo, _) = linha(&s, &bia);
    assert_eq!((gerente, ativo), (false, true));
    ok(&mut s, "sair", json!({}));
    assert_eq!(entrar(&mut s, &bia, DEPOIS)["usuario"]["gerente"], false);
}

/// O mesmo quando a saída da outra conta chega de outro computador enquanto a senha é conferida aqui.
#[test]
fn com_duas_contas_a_saida_da_outra_que_chega_no_meio_tambem_recusa() {
    let pasta = std::env::temp_dir().join(format!("rustinho-duas-{}", crate::tempo::novo_id()));
    let caminho = pasta.join("rustinho.db");
    let (mut s, ana) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    entrar(&mut s, &bia, CUIDA);
    let outra = Banco::abrir(&caminho).unwrap();
    let mut evento = Some(saida_assinada(&outra.conn, &bia, BIA, None));
    ANTES_DA_SAIDA.with(|f| {
        *f.borrow_mut() = Some(Box::new(move || {
            if let Some(evento) = evento.take() {
                chega(&outra.conn, evento);
            }
        }));
    });
    let r = erro(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA)).1;
    ANTES_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    assert_eq!((r.as_str(), saidas(&s), linha(&s, &bia).0), (JA_SAIU, 1, true), "só a que chegou");
    drop(s);
    let _ = std::fs::remove_dir_all(pasta);
}
