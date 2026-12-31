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

#[test]
fn r8_falha_ao_fazer_copia_permite_continuar_na_mesma_sessao() {
    let _vez = crate::backup::testes::um_por_vez();
    let pasta = std::env::temp_dir().join(format!("rustinho-saida-{}", crate::tempo::novo_id()));
    let db = pasta.join("rustinho.db");
    let (mut s, ana) = montar(Servico::abrir_para_teste(&db, false).unwrap());
    ok(&mut s, "sair", json!({}));
    entrar(&mut s, &ana, ANA);
    let estado = json!({"textos":{"ordens/abertas":"filtro"}});
    let pedido = json!({"tela":"busca/TelaOrdens","de":ana, "estado":estado});
    assert_eq!(ok(&mut s, "lembranca_guardar", pedido.clone())["guardado"], true);
    let arquivo = pasta.join("arquivo-no-lugar-da-pasta");
    std::fs::write(&arquivo, "teste").unwrap();
    crate::config::gravar(&s.banco.conn, "backup_pasta", &arquivo.join("sub").display().to_string()).unwrap();
    let limpa = |s: &Servico| {
        s.banco
            .conn
            .query_row(
                "SELECT (SELECT limpa FROM programa_abertura WHERE numero=?1),
                    (SELECT limpa FROM sessao_local ORDER BY id DESC LIMIT 1)",
                [s.abertura],
                |l| Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?)),
            )
            .unwrap()
    };
    assert_eq!(limpa(&s), (0, 0));
    assert_eq!(chamar(&mut s, "backup_ao_fechar", json!({}))["ok"], false);
    assert_eq!(limpa(&s), (0, 0), "o programa continua aberto");
    assert_eq!(ok(&mut s, "lembranca_ler", pedido.clone())["estado"], estado);
    crate::config::gravar(&s.banco.conn, "backup_pasta", &pasta.join("copias").display().to_string()).unwrap();
    let folha = json!({"tela":"folhaSemPecas","de":ana, "estado":{"inicio":3}});
    assert_eq!(ok(&mut s, "lembranca_guardar", folha.clone())["guardado"], true);
    assert_eq!(ok(&mut s, "backup_ao_fechar", json!({}))["feito"], true);
    assert_eq!(limpa(&s), (1, 1));
    assert!(ok(&mut s, "lembranca_ler", pedido.clone())["estado"].is_null());
    let copia = crate::backup::listar(&pasta.join("copias")).remove(0);
    crate::backup::restaurar(&mut s.banco.conn, Some(&db), &copia.caminho, false, ANA).unwrap();
    assert_eq!(ok(&mut s, "lembranca_ler", folha)["estado"]["inicio"], 3);
    assert!(ok(&mut s, "lembranca_ler", pedido)["estado"].is_null(), "restaurou a busca já encerrada");
    assert_eq!(limpa(&s).1, 1, "restauração marcou a sessão como queda");
}

#[test]
fn r8_saida_esquece_as_buscas_de_telas_que_nao_reabriram() {
    for comando in ["sair", "backup_ao_fechar"] {
        let (mut s, ana) = loja();
        for nome in ["busca/TelaOrdens", "busca/TelaEtiquetas", "folhaSemPecas"] {
            let p = json!({"tela":nome, "de":ana, "estado":{"inicio":3}});
            assert_eq!(ok(&mut s, "lembranca_guardar", p)["guardado"], true);
        }
        ok(&mut s, "trabalho_fechamento_avaliar", json!({}));
        let linhas = |s: &Servico| {
            s.banco
                .conn
                .query_row(
                    "SELECT COUNT(*),SUM(tela='folhaSemPecas') FROM lembranca_tela WHERE usuario_id=?1",
                    [&ana],
                    |l| Ok((l.get::<_, i64>(0)?, l.get::<_, i64>(1)?)),
                )
                .unwrap()
        };
        assert_eq!(linhas(&s), (3, 1), "só avaliar não deve limpar");
        ok(&mut s, comando, json!({}));
        assert_eq!(linhas(&s), (1, 1), "{comando}");
    }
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
    estado(s).conta_da_senha(id).expect("um acesso atual")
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
            outras: vec![],
            vistas: vec![],
            senha_operador: crate::usuarios::argon2_hash_para_teste(nova),
        }),
        None => CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }),
    };
    let ponta = guardado::contas(conn, &ac.raiz).unwrap().ponta(&ac.conta).unwrap();
    Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &crate::tempo::agora())
}

fn chega(conn: &rusqlite::Connection, evento: Evento) {
    let raiz = guardado::raiz(conn).unwrap().unwrap();
    guardado::aplicar(conn, &raiz, &[], &[evento], &[], &[]).unwrap();
}

/// Na dev.3, a Bia deixou a gerência num computador com o relógio 5 minutos adiantado, e o Caio a promoveu de novo. Os
/// registros não dizem se o Caio já via a saída: ela vale, e a Bia fica sabendo o que houve e como voltar.
#[test]
fn quem_perdeu_a_promocao_da_dev3_fica_sabendo() {
    let (mut s, _) = loja();
    let caio = operador(&mut s, "Caio");
    promover(&mut s, &caio, "Caio", CUIDA);
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    let da_bia = acao::abrir(&s.banco.conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
    let corpo = CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente {
        outras: vec![],
        vistas: vec![],
        senha_operador: crate::usuarios::argon2_hash_para_teste(DEPOIS),
    });
    let ponta = estado(&s).ponta(&da_bia.conta).unwrap();
    let adiantado = (time::OffsetDateTime::now_utc() + time::Duration::minutes(5))
        .format(&time::format_description::well_known::Rfc3339)
        .unwrap();
    chega(&s.banco.conn, Evento::assinar(&da_bia.par_conta().unwrap(), da_bia.conta, ponta, corpo, &adiantado));
    assert_eq!(erro(&mut s, "entrar", json!({"id":bia,"senha":BIA})).1, "Senha errada.", "saiu e ninguém a promoveu");
    let do_caio = acao::abrir(&s.banco.conn, CUIDA, Quem::SoDoUsuario(&caio)).unwrap();
    let nova = "porteira-azul-31";
    acao::conta_como_na_dev3(&s.banco.conn, &do_caio, &bia, nova, &crate::tempo::agora(), [0; 32]);
    // O que a primeira abertura da versão nova faz.
    guardado::refazer_usuarios(&s.banco.conn, &estado(&s)).unwrap();
    assert!(!linha(&s, &bia).0, "a pré-condição: a saída alcança a promoção");

    let (campo, texto) = erro(&mut s, "entrar", json!({"id":bia,"senha":nova}));
    assert_eq!((campo, texto), e("senha", &format!("Senha errada. {}", acao::TEXTO_PEDIDO_ANTIGO_NA_SENHA)));
    assert_eq!(erro(&mut s, "entrar", json!({"id":caio,"senha":nova})).1, "Senha errada.", "o aviso é só dela");
    let r = entrar(&mut s, &bia, DEPOIS);
    assert_eq!((&r["saidaValeu"], &r["usuario"]["gerente"]), (&json!(acao::TEXTO_PEDIDO_ANTIGO_VALEU), &json!(false)));
    assert_eq!(entrar(&mut s, &bia, DEPOIS)["saidaValeu"], Value::Null, "uma vez só");
    // Outro gerente a promove, já na versão nova: ela volta, e o que era da dev.3 não aparece mais.
    let ana = s.banco.conn.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |l| l.get::<_, String>(0)).unwrap();
    entrar(&mut s, &ana, ANA);
    promover(&mut s, &bia, "Bia", nova);
    assert_eq!(entrar(&mut s, &bia, nova)["usuario"]["gerente"], true);
    ok(&mut s, "conta_deixar_de_ser_gerente", json!({"senha":nova}));
    assert_eq!(erro(&mut s, "entrar", json!({"id":bia,"senha":BIA})).1, "Senha errada.");
    assert_eq!(entrar(&mut s, &bia, nova)["saidaValeu"], Value::Null);
    assert_eq!(acao::aviso_do_pedido_antigo(&s.banco.conn, &bia).unwrap(), None, "outro gerente já decidiu");
}

/// Como se a saída chegasse de outro computador: o registro passa a ter a saída da conta que `senha` abre.
pub(super) fn chega_a_saida(s: &Servico, id: &str, senha: &str, deixar_com: Option<&str>) {
    let evento = saida_assinada(&s.banco.conn, id, senha, deixar_com);
    chega(&s.banco.conn, evento);
}

fn deixar(senha: &str) -> Value {
    json!({ "senha": senha })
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
    assert_eq!(erro(&mut s, cmd, igual), e("senhaOperador", "A senha atual continua valendo para entrar como caixa."));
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
    assert!(!gerente && ativo && acao::senha_de_caixa_confere(&s.banco.conn, &bia, BIA).unwrap());
    let depois = gravados(&s);
    assert_eq!(depois, [antes[0], antes[1] + 1, antes[2] + 2, antes[3] + 1], "uma saída, a linha e o histórico");
    let ultimas = "SELECT group_concat(tabela, ',') FROM (SELECT tabela FROM alteracao ORDER BY rowid DESC LIMIT 2)";
    let ultimas: String = s.banco.conn.query_row(ultimas, [], |l| l.get(0)).unwrap();
    assert_eq!(ultimas, "auditoria,usuario", "uma versão da linha, com o vínculo de caixa");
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

    // A senha do cargo anterior só permite entrar como caixa.
    ok(&mut s, "sair", json!({}));
    for velha in [DEPOIS, CAIXA] {
        assert_eq!(erro(&mut s, "entrar", json!({ "id": bia, "senha": velha })), e("senha", "Senha errada."));
    }
    let r = entrar(&mut s, &bia, BIA);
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
        assert_eq!(confere(&s, &fica, "senha-de-antes-1"), deixou, "saída de versão anterior já assinada");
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

/// 017: sair da loja deixando as permissões com outro gerente é uma gravação só. Cada recusa diz o campo e não grava nada; a
/// queda em qualquer ponto (o banco copiado como está no disco naquele instante) deixa as duas coisas feitas, ou nenhuma.
#[test]
fn sair_deixando_as_permissoes_e_uma_gravacao_so() {
    let pasta = std::env::temp_dir().join(format!("rustinho-saida-{}", crate::tempo::novo_id()));
    let caminho = pasta.join("aqui").join("rustinho.db");
    std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
    let (mut s, ana) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    let (da_ana, da_bia) = (conta_de(&s, &ana), conta_de(&s, &bia));
    let tem = estado(&s).saldo_da_ponta(&da_ana).unwrap();
    let sair = |para: &str, quantas: u32, senha: &str| json!({ "senha": senha, "deixar": { "para": para, "quantas": quantas } });
    let antes = gravados(&s);
    for (d, campo) in [
        (sair("xx", 1, ANA), "para"),
        (sair(&hex(&da_ana), 1, ANA), "para"),
        (sair(&hex(&da_bia), 0, ANA), "quantas"),
        (sair(&hex(&da_bia), tem + 1, ANA), "quantas"),
        (sair(&hex(&da_bia), 1, BIA), "senha"),
    ] {
        assert_eq!(erro(&mut s, "conta_sair_da_loja", d).0, campo);
    }
    assert_eq!((gravados(&s), linha(&s, &ana).1), (antes, true), "recusado, nada muda");
    // (as permissões que esperam pela Bia, as saídas, a Ana ainda entra, os dois históricos).
    let como_esta = |s: &Servico| {
        let deixou = estado(s).ofertas(&da_bia).iter().map(|o| o.2).sum::<u32>();
        let historico =
            |o_que: &str| contar(s, &format!("SELECT COUNT(*) FROM auditoria WHERE detalhes LIKE '%{o_que}%'"));
        (deixou, saidas(s), linha(s, &ana).1, historico("deixadas com outro gerente"), historico("Saiu da loja"))
    };
    let (nada, tudo) = ((0, 0, true, 0, 0), (tem, 1, false, 1, 1));
    let fotos = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let (tiradas, de, para) = (fotos.clone(), caminho.clone(), pasta.clone());
    acao::NO_PONTO_DA_SAIDA.with(|f| {
        *f.borrow_mut() = Some(Box::new(move || {
            let foto = para.join(format!("queda-{}", tiradas.borrow().len()));
            std::fs::create_dir_all(&foto).unwrap();
            for nome in ["rustinho.db", "rustinho.db-wal"] {
                let arquivo = de.with_file_name(nome);
                if arquivo.exists() {
                    std::fs::copy(arquivo, foto.join(nome)).unwrap();
                }
            }
            tiradas.borrow_mut().push(foto.join("rustinho.db"));
        }));
    });
    let mut pedido = sair(&hex(&da_bia), tem, ANA);
    pedido["chaveOperacao"] = json!("sair-deixando");
    ok(&mut s, "conta_sair_da_loja", pedido.clone());
    acao::NO_PONTO_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    assert_eq!(como_esta(&s), tudo);
    let abrir = |foto: &std::path::Path| Servico::abrir_para_teste(foto, false).unwrap();
    let vistos: Vec<_> = fotos.borrow().iter().map(|f| como_esta(&abrir(f))).collect();
    assert_eq!(vistos, [nada, nada, tudo], "depois das permissões, antes de confirmar e logo depois");
    // Caiu no meio: a Ana entra como antes, e a mesma saída vale inteira, uma vez.
    let mut volta = abrir(&fotos.borrow()[0]);
    entrar(&mut volta, &ana, ANA);
    ok(&mut volta, "conta_sair_da_loja", pedido);
    assert_eq!(como_esta(&volta), tudo);
    drop((s, volta));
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

#[test]
fn senha_unica_mesmo_id_mostra_uma_pessoa_e_um_acesso() {
    let (mut s, ana, bia) = com_a_bia();
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &a, &bia, CUIDA);
    let lista = ok(&mut s, "usuarios_listar", json!({}));
    let pessoas: Vec<_> = lista.as_array().unwrap().iter().filter(|u| u["id"] == bia).collect();
    assert_eq!(pessoas.len(), 1);
    assert_eq!(pessoas[0]["contasDeGerente"], 1);
    assert_eq!(estado(&s).contas_do_usuario(&bia).count(), 2, "histórico mantido");
}

#[test]
fn senha_unica_caixa_novo_tem_data_propria() {
    let (mut s, _) = loja();
    let id = operador(&mut s, "Rita");
    let em: i64 = s.banco.conn.query_row("SELECT senha_em FROM usuario WHERE id=?1", [id], |l| l.get(0)).unwrap();
    assert!(em > 0);
}

#[test]
fn senha_unica_troca_do_caixa_com_relogio_que_voltou() {
    let (mut s, _) = loja();
    let id = operador(&mut s, "Caio");
    let c = &s.banco.conn;
    c.execute("UPDATE usuario SET senha_em=2400000000000000 WHERE id=?1", [&id]).unwrap();
    usuarios::alterar(c, &id, "Caio", true, Some("depois-3456")).unwrap();
    guardado::refazer_usuarios(c, &estado(&s)).unwrap();
    assert!(confere(&s, &id, "depois-3456"));
    assert!(!confere(&s, &id, CAIXA));
}

#[test]
fn t011_recusa_repassar_para_acesso_antigo_depois_da_previa() {
    let (mut s, ana, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    let previa = acao::previa_da_saida(&s.banco.conn, &conta_de(&s, &ana)).unwrap().unwrap();
    assert!(previa.gerentes.iter().any(|g| g.0 == antiga));
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let nova = acao::segunda_conta(&s.banco.conn, &a, &bia, CUIDA);
    let registro = estado(&s);
    assert!(registro.conta_ativa(&antiga) && registro.senha_vigente(&nova));
    let sair = |para: &Resumo| json!({"senha": ANA, "deixar": {"para": hex(para), "quantas": 1}});
    let antes = gravados(&s);
    assert_eq!(erro(&mut s, "conta_sair_da_loja", sair(&antiga)).0, "para");
    assert_eq!(gravados(&s), antes);
    assert!(estado(&s).ofertas(&antiga).is_empty());
    ok(&mut s, "conta_sair_da_loja", sair(&nova));
    assert_eq!(estado(&s).ofertas(&nova).len(), 1);
}

#[test]
fn senha_unica_sessao_anterior_perde_poderes_ao_chegar_conta_mais_nova() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &a, &bia, CUIDA);
    let _ = chamar(&mut s, "usuarios_listar", json!({}));
    assert!(!s.sessao.as_ref().is_some_and(|sessao| sessao.gerente));
    entrar(&mut s, &bia, CUIDA);
    assert!(s.sessao.as_ref().unwrap().gerente);
}

#[test]
fn senha_unica_sair_do_cargo_conserva_senha_sem_criar_outra() {
    let (mut s, _, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    ok(&mut s, "conta_deixar_de_ser_gerente", json!({"senha":BIA}));
    assert!(!confere(&s, &bia, BIA));
    assert!(acao::abrir(&s.banco.conn, BIA, Quem::SoDoUsuario(&bia)).is_err());
    assert_eq!(entrar(&mut s, &bia, BIA)["usuario"]["gerente"], false);
}

#[test]
fn senha_unica_saida_vale_para_todas_as_contas() {
    for excluir in [false, true] {
        let (mut s, ana, bia) = com_a_bia();
        let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::segunda_conta(&s.banco.conn, &a, &bia, CUIDA);
        entrar(&mut s, &bia, CUIDA);
        let r = if excluir {
            ok(&mut s, "conta_sair_da_loja", json!({"senha":CUIDA}))
        } else {
            ok(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA))
        };
        assert_eq!(r["outraConta"], false);
        assert_eq!(estado(&s).contas_que_entram(&bia).count(), 0);
        for senha in [CUIDA, BIA] {
            assert!(acao::abrir(&s.banco.conn, senha, Quem::SoDoUsuario(&bia)).is_err());
            assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":senha}))["ok"], !excluir && senha == CUIDA);
        }
        if !excluir {
            assert_eq!(entrar(&mut s, &bia, CUIDA)["usuario"]["gerente"], false);
        }
        entrar(&mut s, &ana, ANA);
    }
}

#[test]
fn senha_unica_duas_contas_nao_sao_dois_gerentes() {
    let (mut s, ana) = loja();
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &a, &ana, CUIDA);
    entrar(&mut s, &ana, CUIDA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["ultimoGerente"], true);
    assert_eq!(chamar(&mut s, "conta_sair_da_loja", json!({"senha":CUIDA}))["ok"], false);
}

#[test]
fn senha_unica_cadastro_antigo_e_retirada() {
    let (mut s, ana, bia) = com_a_bia();
    let anterior = conta_de(&s, &bia);
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let nova = acao::segunda_conta(&s.banco.conn, &a, &bia, CUIDA);
    let c = &s.banco.conn;
    assert!(acao::abrir(c, BIA, Quem::SoDoUsuario(&bia)).is_err());
    assert!(acao::abrir(c, BIA, Quem::ContaGerente { usuario: &bia, conta: anterior }).is_err());
    assert!(acao::aperto(c, BIA).unwrap().is_none());
    assert!(matches!(acao::conferir_login(c, &bia, BIA).unwrap(), acao::Login::Errada { .. }));
    assert!(matches!(acao::conferir_login(c,&bia,CUIDA).unwrap(),acao::Login::Abriu{conta,..} if conta==nova));
    assert_eq!(acao::versoes_da_senha(c, &bia).unwrap().unwrap().len(), 1);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":ANA}));
    assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":BIA}))["ok"], false);
    assert_eq!(entrar(&mut s, &bia, CUIDA)["usuario"]["gerente"], false);
    assert!(acao::aperto(&s.banco.conn, CUIDA).unwrap().is_none());
}

#[test]
fn senha_unica_copia_nova_so_com_gerente_atual() {
    let (s, ana, bia) = com_a_bia();
    let c = &s.banco.conn;
    let antes = crate::backup::tipo4::montar(c).unwrap().unwrap();
    let a = acao::abrir(c, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(c, &a, &bia, CUIDA);
    let depois = crate::backup::tipo4::montar(c).unwrap().unwrap();
    assert!(crate::backup::tipo4::abrir_segredo(&antes, BIA, &[]).is_some());
    assert!(crate::backup::tipo4::abrir_segredo(&depois, BIA, &[]).is_none());
    assert!(crate::backup::tipo4::abrir_segredo(&depois, CUIDA, &[]).is_some());
}

#[test]
fn comcfg_autor_restaura_retirada_conferida_quando_as_assinaturas_divergem() {
    let (mut s, _, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"excluir","senha":ANA}));
    let local = guardado::linhas_do_registro(&s.banco.conn).unwrap();
    let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
    let mut alterada = json!(local);
    let linha =
        alterada["conta_evento"].as_array_mut().unwrap().iter_mut().find(|e| e[4] == "retirar_gerencia").unwrap();
    let mut evento = Evento::de_json(linha[5].as_str().unwrap()).unwrap();
    evento.assinatura = [0; 64];
    linha[5] = json!(evento.para_json().unwrap());
    let danificada = serde_json::from_value(alterada).unwrap();
    for (origem, outra) in [(&danificada, &local), (&local, &danificada)] {
        let copia = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&copia.conn, &raiz).unwrap();
        guardado::juntar_linhas(&copia.conn, origem).unwrap();
        guardado::preferir_as_saidas_deste(&copia.conn, outra).unwrap();
        guardado::juntar_linhas(&copia.conn, outra).unwrap();
        assert!(!guardado::contas(&copia.conn, &raiz).unwrap().conta_pode_entrar(&antiga));
    }
}

#[test]
fn comcfg_autor_restaura_registro_local_quando_a_copia_tem_linha_ilegivel() {
    let (mut s, _, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"excluir","senha":ANA}));
    let local = guardado::linhas_do_registro(&s.banco.conn).unwrap();
    let copia = Banco::em_memoria().unwrap();
    let mut danificada = json!(local);
    let linha =
        danificada["conta_evento"].as_array_mut().unwrap().iter_mut().find(|e| e[4] == "retirar_gerencia").unwrap();
    linha[5] = json!("ilegivel");
    guardado::juntar_linhas(&copia.conn, &serde_json::from_value(danificada).unwrap()).unwrap();
    guardado::preferir_as_saidas_deste(&copia.conn, &local).unwrap();
    guardado::juntar_linhas(&copia.conn, &local).unwrap();
    let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
    assert!(!guardado::contas(&copia.conn, &raiz).unwrap().conta_pode_entrar(&antiga));
}

#[test]
fn comcfg_autor_permanece_sem_saida_pendente() {
    let (mut s, ana, bia) = com_a_bia();
    let id = conta_de(&s, &ana);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":ANA}));
    assert!(matches!(acao::saida_da_conta(&s.banco.conn, &id).unwrap(), acao::SaidaDaConta::Nenhuma));
}

#[test]
fn comcfg_autor_nao_promove_com_a_mesma_senha_de_caixa() {
    let (mut s, _, bia) = com_a_bia();
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":ANA}));
    let d = json!({"id":bia,"nome":"Bia","ativo":true,"gerente":true,"senha":BIA,"senha2":BIA,"senha_gerente":ANA});
    assert_eq!(erro(&mut s, "usuario_salvar", d).0, "senha");
}

#[test]
fn comcfg_autor_pode_passar_a_loja_a_quem_virou_caixa() {
    let (mut s, _, bia) = com_a_bia();
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":ANA}));
    let mut q = quem_cuida(&bia);
    q["senha"] = json!(BIA);
    ok(&mut s, "conta_sair_da_loja", com_quem(json!({"senha":ANA}), q));
    entrar(&mut s, &bia, CUIDA);
}

#[test]
fn comcfg_autor_retirada_efetiva_vence_marcador_antigo() {
    let (mut s, _, bia) = com_a_bia();
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":ANA}));
    usuarios::voltar_a_operador(&s.banco.conn, &bia, "!caixa-por-retirada:antiga").unwrap();
    guardado::refazer_usuarios(&s.banco.conn, &estado(&s)).unwrap();
    entrar(&mut s, &bia, BIA);
    assert!(!s.sessao.as_ref().unwrap().gerente);
}

#[test]
fn comcfg_outro_gerente_vira_caixa_mesma_senha_sem_poderes() {
    let (mut s, ana, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    let d = json!({"id":bia,"destino":"caixa","senha":ANA,"gerente":ana});
    let r = ok(&mut s, "usuario_retirar_gerencia", d);
    assert_eq!(r["ativo"], true);
    assert_eq!(s.sessao.as_ref().unwrap().usuario_id, caio);
    assert!(!estado(&s).conta_pode_entrar(&antiga));
    assert!(acao::abrir(&s.banco.conn, BIA, Quem::SoDoUsuario(&bia)).is_err());
    assert!(!confere(&s, &bia, BIA), "a senha do gerente não deve ser copiada para a linha");
    assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":CAIXA}))["ok"], false);
    entrar(&mut s, &bia, BIA);
    assert!(!s.sessao.as_ref().unwrap().gerente);
    assert!(s.sessao.as_ref().unwrap().conta.is_none());
    assert_eq!(erro(&mut s, "config_ler", json!({})).0, "gerente");
    assert_eq!(chamar(&mut s, "gerente_liberar", json!({"acao":"configuracoes","senha":BIA}))["ok"], false);
    entrar(&mut s, &ana, ANA);
    ok(&mut s, "usuario_salvar", json!({"id":bia,"nome":"Bia","ativo":true,"senha":DEPOIS,"senha2":DEPOIS}));
    assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":BIA}))["ok"], false);
    entrar(&mut s, &bia, DEPOIS);
}

#[test]
fn comcfg_outro_gerente_excluido_preserva_rascunho_historico_e_copia_anterior() {
    let (mut s, ana, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    let antes = crate::backup::tipo4::montar(&s.banco.conn).unwrap().unwrap();
    entrar(&mut s, &bia, BIA);
    let t = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":"peca","alvoId":"","titulo":"Peça nova","estado":{"nome":"Lanterna"},"percurso":[]}),
    );
    entrar(&mut s, &ana, ANA);
    usuarios::definir_comissao(&s.banco.conn, &bia, "3").unwrap();
    let r = ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"excluir","senha":ANA}));
    assert_eq!(r["ativo"], false);
    let u = usuarios::buscar(&s.banco.conn, &bia).unwrap();
    assert!(!u.ativo && !u.gerente && !u.comissao.is_empty());
    assert!(antes.contas.iter().any(|c| c.id == antiga));
    let depois = crate::backup::tipo4::montar(&s.banco.conn).unwrap().unwrap();
    assert!(!depois.contas.iter().any(|c| c.id == antiga));
    assert!(depois.contas.iter().any(|c| c.id == conta_de(&s, &ana)));
    let dono: String = s
        .banco
        .conn
        .query_row("SELECT usuario_id FROM trabalho WHERE id=?1", [t["id"].as_str().unwrap()], |l| l.get(0))
        .unwrap();
    assert_eq!(dono, bia);
    assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":BIA}))["ok"], false);
}

#[test]
fn comcfg_outro_gerente_recusa_autoexclusao_senha_errada_e_destino_ausente() {
    let (mut s, ana) = loja();
    assert_eq!(erro(&mut s, "usuario_retirar_gerencia", json!({"id":ana,"destino":"excluir","senha":ANA})).0, "id");
    assert_eq!(estado(&s).contas_que_entram(&ana).count(), 1);
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    let antiga = conta_de(&s, &bia);
    assert_eq!(
        erro(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"caixa","senha":"errada"})).0,
        "senha"
    );
    assert_eq!(erro(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"senha":ANA})).0, "destino");
    assert!(estado(&s).conta_pode_entrar(&antiga));
}

#[test]
fn comcfg_retirada_encerra_so_as_consultas_e_telas_daquele_gerente() {
    for senha_caixa in [None, Some(DEPOIS)] {
        let (mut s, _, bia) = com_a_bia();
        let caio = operador(&mut s, "Caio");
        entrar(&mut s, &caio, CAIXA);
        ok(&mut s, "gerente_liberar", json!({"acao":"configuracoes","senha":BIA}));
        ok(&mut s, "gerente_liberar", json!({"tela":"importar_cadastros","chave":"chave-exclusiva-teste","senha":BIA}));
        ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","senha":ANA}));
        ok(&mut s, "config_ler", json!({}));
        assert_eq!(s.liberacoes.len(), 3);
        chega_a_saida(&s, &bia, BIA, senha_caixa);
        assert_eq!(erro(&mut s, "config_ler", json!({})).0, "gerente");
        ok(&mut s, "financeiro_resumo", json!({}));
        assert_eq!(s.liberacoes.len(), 1);
        assert_eq!(s.sessao.as_ref().unwrap().usuario_id, caio);
    }
}

// A liberação de ver as outras comissões é independente da senha para
// confirmar o acerto. A segunda gerente continua na loja durante a troca.
fn conferir_historico_na_reserva(comando: &str) {
    let (mut s, ana, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    let c = &s.banco.conn;
    c.execute(
        "INSERT INTO conta_pagar (id,valor,vencimento,criado_em,dispositivo)
        VALUES ('conta',100,'2026-05-31','2026-05-31','local')",
        [],
    )
    .unwrap();
    c.execute(
        "INSERT INTO comissao_fechamento (id,usuario_id,de,ate,valor,conta_pagar_id,criado_em,dispositivo)
        VALUES ('fechamento',?1,'2026-05-01','2026-05-31',100,'conta','2026-05-31','local')",
        [&ana],
    )
    .unwrap();
    c.execute(
        "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
        VALUES ('conta_pagar','conta','{}','{}','local','2026-05-31','resumo')",
        [],
    )
    .unwrap();
    let id = c.last_insert_rowid();
    let aparece = |lista: &Value| lista.as_array().unwrap().iter().any(|k| k["id"] == id);
    assert!(!aparece(&ok(&mut s, "conflitos_listar", json!({}))));
    ok(&mut s, "gerente_liberar", json!({"acao":"historico_comissoes","senha":BIA}));
    let lista = ok(&mut s, "conflitos_listar", json!({}));
    assert!(aparece(&lista));
    let revogar_consulta = |c: &rusqlite::Connection| {
        let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
        let a = acao::abrir(c, BIA, Quem::SoDoUsuario(&id)).unwrap();
        acao::trocar_senha(c, &a, "depois-321").unwrap();
    };
    if comando == "conflitos_listar" {
        // Mesmo caminho do retorno após o acerto, sem iniciar outro comando.
        let sessao = s.sessao.clone().unwrap();
        revogar_consulta(&s.banco.conn);
        assert!(!aparece(&s.conflitos_da_tela(&sessao).unwrap()));
        return;
    }
    let d = match comando {
        "conflito_compensar" => json!({"id":id,"operacao":"conferir"}),
        "conflito_resolver" => {
            let aviso = lista.as_array().unwrap().iter().find(|k| k["id"] == id).unwrap();
            json!({"id":id, "versao":aviso["versao"]})
        }
        _ => json!({"ids":[id]}),
    };
    ok(&mut s, "gerente_liberar", json!({"comando":comando,"dados":d,"senha":ANA}));
    ANTES_DE_RESERVAR_CONFLITO.with(|f| f.set(Some(revogar_consulta)));
    let r = chamar(&mut s, comando, d);
    assert!(ANTES_DE_RESERVAR_CONFLITO.with(|f| f.take()).is_none());
    if comando == "conflitos_manter_todos" {
        assert_eq!(r["ok"], true, "{r}");
        assert!(!aparece(&r["dados"]));
    } else {
        assert_eq!(r["campo"], "gerente", "{r}");
    }
    assert!(s
        .banco
        .conn
        .query_row("SELECT resolvido_em IS NULL FROM sync_conflito WHERE id=?1", [id], |l| l.get::<_, bool>(0))
        .unwrap());
}

#[test]
fn historico_na_reserva_desativado_apos_gravar_confirma_sem_mostrar_a_lista() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    s.banco
        .conn
        .execute(
            "INSERT INTO sync_conflito(tabela,chave,ficou,perdeu,dispositivo,quando,tipo)
        VALUES ('pessoa','cadastro','{}','{}','local','2026-05-31','resumo')",
            [],
        )
        .unwrap();
    let id = s.banco.conn.last_insert_rowid();
    let lista = ok(&mut s, "conflitos_listar", json!({}));
    assert!(lista.as_array().unwrap().iter().any(|k| k["id"] == id && k["podeManterEmLote"] == true));
    ANTES_DE_RELER_CONFLITOS.with(|f| {
        f.set(Some(|c| {
            assert!(c.is_autocommit());
            assert_eq!(c.execute("UPDATE usuario SET ativo=0 WHERE nome='Caio'", []).unwrap(), 1);
        }))
    });
    let r = chamar(&mut s, "conflitos_manter_todos", json!({"ids":[id]}));
    assert!(ANTES_DE_RELER_CONFLITOS.with(|f| f.take()).is_none());
    assert!(s
        .banco
        .conn
        .query_row("SELECT resolvido_em IS NOT NULL FROM sync_conflito WHERE id=?1", [id], |l| l.get::<_, bool>(0))
        .unwrap());
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["dados"], json!([]));
    assert_eq!(erro(&mut s, "conflitos_listar", json!({})).0, "sessao");
}

#[test]
fn historico_na_reserva_revalida_a_lista_apos_gravar() {
    conferir_historico_na_reserva("conflitos_listar");
}

#[test]
fn historico_na_reserva_da_compensacao() {
    conferir_historico_na_reserva("conflito_compensar");
}

#[test]
fn historico_na_reserva_da_escolha() {
    conferir_historico_na_reserva("conflito_resolver");
}

#[test]
fn historico_na_reserva_do_lote() {
    conferir_historico_na_reserva("conflitos_manter_todos");
}

#[test]
fn senha_unica_troca_entre_autorizacao_e_gravacao_da_comissao() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    ok(&mut s, "gerente_liberar", json!({"acoes":["configuracoes","comissao"],"senha":ANA}));
    let d = json!({"usuarioId":caio,"percentual":"7","anterior":""});
    ok(&mut s, "gerente_liberar", json!({"comando":"config_comissao_salvar","dados":d,"senha":BIA}));
    crate::comissoes::ANTES_DE_GRAVAR_TAXA.with(|f| {
        f.set(Some(|c| {
            let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            let a = acao::abrir(c, BIA, Quem::SoDoUsuario(&id)).unwrap();
            acao::trocar_senha(c, &a, "depois-321").unwrap();
        }))
    });
    assert_eq!(erro(&mut s, "config_comissao_salvar", d.clone()).0, "gerente");
    assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().comissao.is_empty());
    ok(&mut s, "gerente_liberar", json!({"comando":"config_comissao_salvar","dados":d,"senha":"depois-321"}));
    ok(&mut s, "config_comissao_salvar", d);
}

fn ficha_com_preco_para_o_caixa() -> (Servico, Value) {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    let mut p = ok(&mut s, "produto_novo", json!({}));
    p["nome"] = json!("Peça de teste");
    p["custo"] = json!("10");
    let id = ok(&mut s, "produto_salvar", p)["id"].clone();
    entrar(&mut s, &caio, CAIXA);
    let f = ok(&mut s, "produto_abrir", json!({"id":id}));
    (s, f)
}

#[test]
fn d09_desativacao_do_caixa_antes_de_salvar_a_ficha() {
    let (mut s, mut f) = ficha_com_preco_para_o_caixa();
    let id = f["id"].as_str().unwrap().to_string();
    let nome = f["nome"].clone();
    f["nome"] = json!("Novo nome");
    crate::produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            assert_eq!(c.execute("UPDATE usuario SET ativo=0 WHERE nome='Caio'", []).unwrap(), 1);
        }))
    });
    assert_eq!(erro(&mut s, "produto_salvar", f).0, "sessao");
    assert_eq!(crate::produtos::ficha(&s.banco.conn, &id).unwrap().nome, nome);
}

#[test]
fn d09_edicao_sem_acesso_preserva_o_custo_que_chegou_durante_a_gravacao() {
    let (mut s, _) = loja();
    let caio = operador(&mut s, "Caio");
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Serviço de teste");
    f["tipo"] = json!("servico");
    f["custo"] = json!("10");
    f["precoAberto"] = json!(true);
    f["precos"][0]["lucro"] = json!("");
    f["precos"][0]["preco"] = json!("");
    let id = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    entrar(&mut s, &caio, CAIXA);
    let mut f = ok(&mut s, "produto_abrir", json!({"id":id}));
    assert_eq!(f["verCustos"], false);
    f["nome"] = json!("Serviço corrigido");
    crate::produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            assert_eq!(
                c.execute("UPDATE produto SET custo=1200 WHERE nome='Serviço de teste' AND custo=1000", []).unwrap(),
                1
            );
        }))
    });
    assert_eq!(ok(&mut s, "produto_salvar", f)["custo"], "");
    let atual = crate::produtos::ficha(&s.banco.conn, &id).unwrap();
    assert_eq!(atual.nome, "Serviço corrigido");
    assert_eq!(atual.custo, "12,00");
}

#[test]
fn d09_senha_trocada_antes_de_gravar_o_preco() {
    let (mut s, mut f) = ficha_com_preco_para_o_caixa();
    let id = f["id"].clone();
    let preco = f["precos"][0]["preco"].clone();
    f["precos"][0]["preco"] = json!("21,00");
    f["precos"][0]["digitado"] = json!("preco");
    assert_ne!(preco, f["precos"][0]["preco"]);
    let autorizar = json!({"comando":"produto_salvar","dados":f,"senha":BIA});
    ok(&mut s, "gerente_liberar", autorizar);
    crate::produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            let ac = acao::abrir(c, BIA, Quem::SoDoUsuario(&id)).unwrap();
            acao::trocar_senha(c, &ac, "depois-321").unwrap();
        }))
    });
    assert_eq!(erro(&mut s, "produto_salvar", f.clone()).0, "precos");
    assert_eq!(ok(&mut s, "produto_abrir", json!({"id":id}))["precos"][0]["preco"], preco);
    ok(&mut s, "gerente_liberar", json!({"comando":"produto_salvar","dados":f,"senha":"depois-321"}));
    assert_eq!(ok(&mut s, "produto_salvar", f)["precos"][0]["preco"], "21,00");
}

#[test]
fn d09_saida_da_gerente_antes_de_gravar_o_desconto_da_peca() {
    let (mut s, mut f) = ficha_com_preco_para_o_caixa();
    let id = f["id"].clone();
    let antes = f["descontoMaximo"].clone();
    f["descontoMaximo"] = json!("5");
    assert_ne!(antes, f["descontoMaximo"]);
    ok(&mut s, "gerente_liberar", json!({"comando":"produto_salvar","dados":f,"senha":BIA}));
    crate::produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            chega(c, saida_assinada(c, &id, BIA, None));
        }))
    });
    assert_eq!(erro(&mut s, "produto_salvar", f.clone()).0, "gerente");
    assert_eq!(ok(&mut s, "produto_abrir", json!({"id":id}))["descontoMaximo"], antes);
    ok(&mut s, "gerente_liberar", json!({"comando":"produto_salvar","dados":f,"senha":ANA}));
    assert_eq!(ok(&mut s, "produto_salvar", f)["descontoMaximo"], "5");
}

#[test]
fn d09_gerente_conectada_perde_o_cargo_antes_de_gravar_custo() {
    let (mut s, _, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Peça com custo");
    f["custo"] = json!("10");
    crate::produtos::ANTES_DE_GRAVAR_FICHA.with(|a| {
        a.set(Some(|c| {
            let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            chega(c, saida_assinada(c, &id, BIA, Some(BIA)));
        }))
    });
    assert_eq!(chamar(&mut s, "produto_salvar", f)["ok"], false);
    let n: i64 = s.banco.conn.query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
    assert_eq!(n, 0);
    assert_eq!(ok(&mut s, "produto_novo", json!({}))["verCustos"], false);
}

#[test]
fn d09_saida_da_gerente_antes_de_religar_a_tabela() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    ok(&mut s, "gerente_salvar", json!({"acoes":{"custos_ficha":false},"gerentes":{},"senha":ANA}));
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Peça com preço próprio");
    f["custo"] = json!("10");
    f["precos"][0]["lucro"] = json!("50");
    f["precos"][0]["preco"] = json!("15");
    let id = ok(&mut s, "produto_salvar", f)["id"].clone();
    entrar(&mut s, &caio, CAIXA);
    let mut d = json!({"acao":"acompanhar","produtoId":id});
    d["previa"] = ok(&mut s, "precos_previa", d.clone())["previa"].clone();
    ok(&mut s, "gerente_liberar", json!({"comando":"precos_aplicar","dados":d,"senha":BIA}));
    crate::precos::ANTES_DE_APLICAR.with(|a| {
        a.set(Some(|c| {
            let bia: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            chega(c, saida_assinada(c, &bia, BIA, None));
        }))
    });
    assert_eq!(erro(&mut s, "precos_aplicar", d.clone()).0, "precos");
    let antes = ok(&mut s, "produto_abrir", json!({"id":id}));
    assert_eq!(antes["acompanha"], false);
    assert_eq!(antes["precos"][0]["preco"], "15,00");
    ok(&mut s, "gerente_liberar", json!({"comando":"precos_aplicar","dados":d,"senha":ANA}));
    ok(&mut s, "precos_aplicar", d);
    assert_eq!(ok(&mut s, "produto_abrir", json!({"id":id}))["acompanha"], true);
}

#[test]
fn d09_senha_trocada_antes_de_gravar_o_limite_em_configuracoes() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    ok(&mut s, "gerente_liberar", json!({"acao":"configuracoes","senha":ANA}));
    let mut d = ok(&mut s, "config_ler", json!({}));
    let antes = d["descontoPeca"].clone();
    d["descontoPeca"] = json!("17");
    assert_ne!(antes, d["descontoPeca"]);
    ok(&mut s, "gerente_liberar", json!({"comando":"config_salvar","dados":d,"senha":BIA}));
    crate::precos::ANTES_DE_APLICAR.with(|a| {
        a.set(Some(|c| {
            let id: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            let ac = acao::abrir(c, BIA, Quem::SoDoUsuario(&id)).unwrap();
            acao::trocar_senha(c, &ac, "depois-321").unwrap();
        }))
    });
    assert_eq!(erro(&mut s, "config_salvar", d.clone()).0, "gerente");
    assert_eq!(ok(&mut s, "config_ler", json!({}))["descontoPeca"], antes);
    ok(&mut s, "gerente_liberar", json!({"comando":"config_salvar","dados":d,"senha":ANA}));
    assert_eq!(ok(&mut s, "config_salvar", d)["descontoPeca"], "17");
}

#[test]
fn comcfg_retirada_entre_pedido_e_gravacao_da_taxa() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    ok(&mut s, "gerente_liberar", json!({"acoes":["configuracoes","comissao"],"senha":ANA}));
    let d = json!({"usuarioId":caio,"percentual":"7","anterior":""});
    ok(&mut s, "gerente_liberar", json!({"comando":"config_comissao_salvar","dados":d,"senha":BIA}));
    crate::comissoes::ANTES_DE_GRAVAR_TAXA.with(|f| {
        f.set(Some(|c| {
            let bia: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            chega(c, saida_assinada(c, &bia, BIA, None));
        }))
    });
    assert_eq!(erro(&mut s, "config_comissao_salvar", d).0, "gerente");
    assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().comissao.is_empty());
}

#[test]
fn comcfg_retirada_entre_pedido_e_gravacao_do_usuario() {
    let (mut s, _, _) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    let d = json!({"id":caio,"nome":"Caio","ativo":false});
    ok(&mut s, "gerente_liberar", json!({"comando":"usuario_salvar","dados":d,"senha":BIA}));
    ANTES_DE_GRAVAR_USUARIO.with(|f| {
        f.set(Some(|c| {
            let bia: String = c.query_row("SELECT id FROM usuario WHERE nome='Bia'", [], |l| l.get(0)).unwrap();
            chega(c, saida_assinada(c, &bia, BIA, None));
        }))
    });
    assert_eq!(erro(&mut s, "usuario_salvar", d).0, "gerente");
    assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().ativo);
}

#[test]
fn comcfg_retirada_cancela_gravacao_ja_autorizada() {
    let (mut s, _, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    let d = json!({"id":caio,"nome":"Caio","ativo":false});
    ok(&mut s, "gerente_liberar", json!({"comando":"usuario_salvar","dados":d,"senha":BIA}));
    chega_a_saida(&s, &bia, BIA, None);
    assert_eq!(erro(&mut s, "usuario_salvar", d).0, "gerente");
    assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().ativo);
}

/// A desativação exige autorização mesmo com Usuários livre. Depois de autorizada,
/// o operador recebe a resposta de que foi gravado e a sessão acaba no comando seguinte.
#[test]
fn quem_desativa_a_si_recebe_a_resposta_de_que_gravou() {
    let (mut s, _) = loja();
    let caio = operador(&mut s, "Caio");
    ok(&mut s, "gerente_salvar", json!({ "acoes": { "usuarios": false }, "gerentes": {}, "senha": ANA }));
    entrar(&mut s, &caio, CAIXA);
    let dados = json!({ "id": caio, "nome": "Caio", "ativo": false });
    assert_eq!(erro(&mut s, "usuario_salvar", dados.clone()).0, "gerente");
    ok(&mut s, "gerente_liberar", json!({"senha":ANA,"comando":"usuario_salvar","dados":dados}));
    let r = ok(&mut s, "usuario_salvar", dados);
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

/// A saída da loja vale para a pessoa, mesmo que a outra conta tenha chegado depois.
#[test]
fn com_duas_contas_quem_saiu_da_loja_com_uma_nao_continua_com_a_outra() {
    let (mut s, ana, bia) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let antiga = saida_assinada(&s.banco.conn, &bia, BIA, None);
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    chega(&s.banco.conn, antiga);
    assert_eq!(estado(&s).contas_que_entram(&bia).count(), 0);
    assert!(!usuarios::buscar(&s.banco.conn, &bia).unwrap().ativo);
    assert_eq!(erro(&mut s, "entrar", json!({"id":bia,"senha":BIA})).1, acao::TEXTO_CONTA_SAIU_DA_LOJA);
    assert_eq!(erro(&mut s, "entrar", json!({ "id": bia, "senha": CUIDA })).1, acao::TEXTO_CONTA_SAIU_DA_LOJA);
}

/// E quem deixa de ser gerente com as duas continua como operador, com a última senha de operador que criou.
#[test]
fn com_duas_contas_quem_deixa_de_ser_gerente_com_as_duas_continua() {
    let (mut s, ana, bia) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    assert!(!chamar(&mut s, "entrar", json!({"id":bia,"senha":BIA}))["ok"].as_bool().unwrap());
    entrar(&mut s, &bia, CUIDA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["textoSoSairDaLoja"], "");
    ok(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA));
    let (gerente, ativo, _) = linha(&s, &bia);
    assert_eq!((gerente, ativo), (false, true));
    ok(&mut s, "sair", json!({}));
    assert_eq!(entrar(&mut s, &bia, CUIDA)["usuario"]["gerente"], false);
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
    let outra = Banco::abrir(&caminho).unwrap();
    let mut evento = Some(saida_assinada(&outra.conn, &bia, BIA, None));
    acao::segunda_conta(&s.banco.conn, &da_ana, &bia, CUIDA);
    entrar(&mut s, &bia, CUIDA);
    ANTES_DA_SAIDA.with(|f| {
        *f.borrow_mut() = Some(Box::new(move || {
            if let Some(evento) = evento.take() {
                chega(&outra.conn, evento);
            }
        }));
    });
    let r = erro(&mut s, "conta_deixar_de_ser_gerente", deixar(CUIDA)).1;
    ANTES_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    assert_eq!(
        (r.as_str(), saidas(&s), linha(&s, &bia).0),
        (acao::TEXTO_SESSAO_DE_QUEM_SAIU, 1, false),
        "só a que chegou"
    );
    drop(s);
    let _ = std::fs::remove_dir_all(pasta);
}
