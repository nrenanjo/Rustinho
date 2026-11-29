//! 010 (T006a, P9): o convite e o ingresso numa loja da Beta, do jeito que as telas chamam (`Servico::chamar`), com
//! bancos em arquivo e o caixa da loja servindo pelo motor (portas sorteadas, loopback).
//!
//! Ficam dentro de `troca::sync` para rodar junto com os testes de rede (em série).

use super::testes_p4_api::{caixa_novo, chamar, entrar, ok};
use super::testes_seguranca_caixas::{motor, temp, SENHA_FRACA};
use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::{canal, cofre, guardado, ingresso};
use crate::Servico;

/// 010 (T006a, P9): uma loja da Beta num arquivo: a gerente "Ana" (senha "1234"), a linha-raiz, a conta dela e a
/// aprovação (a) deste computador (com a identidade do processo), a troca ligada. Reabre o banco (como ao reabrir o
/// programa).
pub(super) fn loja_beta_em_arquivo(caminho: &Path, caixa: &str) -> (Banco, String) {
    let b = Banco::abrir(caminho).unwrap();
    let u = crate::faixas::para_testes::configurar(&b, caixa, 0);
    let id = p4::identidade_deste_caixa(caminho).unwrap();
    crate::loja::criar_da_beta(&b.conn, &u, "1234", Some((&id, &b.dispositivo, caixa))).unwrap();
    config::gravar(&b.conn, "loja_nome", "Auto Peças Teste").unwrap();
    salvar_ajustes(&b.conn, true, SENHA_FRACA, "").unwrap();
    drop(b);
    (Banco::abrir(caminho).unwrap(), u)
}

/// P1 a P3 de ponta a ponta pela tela: o caixa novo mostra o código da Beta (com o dispositivo); o gerente gera o
/// convite **com a senha** (sem ela, recusado); o caixa novo entra com o convite digitado, fica autorizado pelo
/// registro plano, guarda a linha-raiz da loja e as contas, e quem atendeu guarda a (b) assinada por ele.
#[test]
fn beta_caixa_novo_entra_pelo_convite_com_a_senha_do_gerente() {
    thread::spawn(|| {
        let ca = temp("beta-conv-a");
        let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let (mut ma, pt_a) = motor(&ca);
        let cb = temp("beta-conv-b");
        let mut sb = caixa_novo(&cb);
        let id_b = ok(&mut sb, "p4_identidade", json!({}));
        let codigo = id_b["codigoPedido"].as_str().unwrap().to_string();
        let ib = p4::identidade_deste_caixa(&cb).unwrap();
        let disp_b = Banco::abrir(&cb).unwrap().dispositivo.clone();
        assert_eq!(codigo, ib.identidade.codigo_de_pedido_beta(&disp_b), "o código da Beta cobre o dispositivo (G11)");

        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let r = chamar(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo" }));
        assert_eq!(r["ok"], false, "sem a senha do gerente, não há convite: {r}");
        assert_eq!(r["campo"], "senha", "{r}");
        let r = chamar(
            &mut sa,
            "p4_gerar_convite",
            json!({ "codigoPedido": codigo, "nome": "Caixa Novo", "senha": "9999" }),
        );
        assert_eq!(r["campo"], "senha", "a senha errada também não: {r}");
        let conv =
            ok(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo", "senha": "1234" }));
        let texto = conv["convite"].as_str().unwrap().to_string();

        let r =
            ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
        assert_eq!(r["p4"]["aprovado"], true, "o caixa novo ficou autorizado: {r}");
        assert_eq!(r["p4"]["temRaiz"], true, "a linha-raiz conta como raiz: {r}");
        assert_eq!(r["ligado"], true, "a troca ligou sem a senha da rede");
        let estado = ok(&mut sb, "estado", json!({}));
        assert_eq!(estado["juntando"], true, "a tela de entrada espera os dados da loja");
        assert_eq!(estado["caixa"], "Caixa Novo", "o nome que o gerente deu no convite");

        let ia = p4::identidade_deste_caixa(&ca).unwrap();
        let b = Banco::abrir(&cb).unwrap();
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        assert_eq!(guardado::raiz(&b.conn).unwrap(), Some(lr.clone()), "a linha-raiz da loja ficou fixada");
        let (contas_b, reg_b) = guardado::registro(&b.conn, &lr).unwrap();
        assert!(contas_b.contas_do_usuario(&ua).next().is_some(), "a conta da Ana chegou");
        assert!(reg_b.autorizada(&ib.identidade.publica()) && reg_b.autorizada(&ia.identidade.publica()));
        let (_, reg_a) = guardado::registro(&a.conn, &lr).unwrap();
        let aprovacao = reg_a.aprovacoes.values().find(|x| x.chave() == ib.identidade.publica()).unwrap();
        let crate::troca::protocolo4::registro_plano::Aprovacao::Atendente(bb) = aprovacao else {
            panic!("é a aprovação (b)")
        };
        assert_eq!(bb.autorizacao.chave_atendente, ia.identidade.publica(), "assinada por quem atendeu");
        assert_eq!(
            config::ler(&b.conn, "p4_chave_publica").unwrap(),
            Some(crate::troca::protocolo4::hex(&ib.identidade.publica())),
            "G11: o ingresso continua gravando a chave"
        );
        assert_eq!(ok(&mut sa, "p4_convites", json!({})).as_array().unwrap().len(), 0, "o convite foi usado");
        assert!(ma.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// P3 (E7, D7): a entrada que não deixa a chave deste computador autorizada é desfeita inteira (nem a linha-raiz
/// fica); e a linha-raiz com outra `chave_loja` que a do QR é recusada sem gravar.
#[test]
fn beta_entrada_que_nao_autoriza_nao_grava_nada() {
    thread::spawn(|| {
        let ca = temp("beta-desfaz-a");
        let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let r = ingresso::registro_da_entrada(&a.conn, &lr).unwrap();
        let cb = temp("beta-desfaz-b");
        let mut b = Banco::abrir(&cb).unwrap();
        let ib = p4::identidade_deste_caixa(&cb).unwrap();
        let alvo: std::net::SocketAddr = "127.0.0.1:1".parse().unwrap();
        let qr = canal::interpretar_convite_entrada("ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3").unwrap();
        let e = p4::gravar_entrada_da_beta(&mut b.conn, &r, &qr, "", &ib, p4::QuemEntra::CaixaNovo, &alvo).unwrap_err();
        assert_eq!(e.to_string(), p4::TEXTO_CONVITE_NAO_CONFERE, "a chave deste computador não ficou autorizada");
        assert_eq!(guardado::raiz(&b.conn).unwrap(), None, "nada ficou: nem a linha-raiz");
        assert!(!p4::tem_raiz_fixada(&b.conn));

        // Agora o registro autoriza o caixa (a loja o aprovou), mas o QR diz outra chave da loja: recusado, sem gravar.
        let ua: String = a.conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
        let x = aprovacao_de_mentira(&a, &ua, ib.identidade.publica(), &b.dispositivo, "Caixa 2");
        assert!(guardado::guardar_aprovacao(&a.conn, &x).unwrap());
        let r = ingresso::registro_da_entrada(&a.conn, &lr).unwrap();
        let mut qr2 = qr.clone();
        qr2.chave_loja = Some([5; 32]);
        let e =
            p4::gravar_entrada_da_beta(&mut b.conn, &r, &qr2, "", &ib, p4::QuemEntra::CaixaNovo, &alvo).unwrap_err();
        assert_eq!(e.to_string(), p4::TEXTO_CONVITE_NAO_CONFERE, "a linha-raiz de outra chave que a do QR");
        assert_eq!(guardado::raiz(&b.conn).unwrap(), None);
        // B-6 da revisão 18: com a chave certa no QR mas outra loja esperada, também recusado sem gravar.
        qr2.chave_loja = Some(lr.chave_loja);
        let e = p4::gravar_entrada_da_beta(&mut b.conn, &r, &qr2, "outra-loja", &ib, p4::QuemEntra::CaixaNovo, &alvo)
            .unwrap_err();
        assert_eq!(e.to_string(), p4::TEXTO_CONVITE_NAO_CONFERE, "a loja esperada é outra");
        assert_eq!(guardado::raiz(&b.conn).unwrap(), None);
        // Com a chave certa no QR, a mesma entrada passa.
        p4::gravar_entrada_da_beta(&mut b.conn, &r, &qr2, "", &ib, p4::QuemEntra::CaixaNovo, &alvo).unwrap();
        assert_eq!(guardado::raiz(&b.conn).unwrap(), Some(lr.clone()));
    })
    .join()
    .unwrap();
}

/// Uma loja da Beta servindo pelo motor: (o caminho, o banco, a Ana, o motor, a porta).
fn loja_beta_servindo(nome: &str) -> (PathBuf, Banco, String, Motor, u16) {
    let c = temp(nome);
    let (b, u) = loja_beta_em_arquivo(&c, "Caixa 1");
    let (m, pt) = motor(&c);
    (c, b, u, m, pt)
}

/// O gerente da loja `c` gera, com a senha, o convite para o código `codigo`; devolve o convite digitado.
fn convite_da_loja(c: &Path, gerente: &str, codigo: &str) -> String {
    let mut s = Servico::abrir_para_teste(c, false).unwrap();
    entrar(&mut s, gerente);
    let conv = ok(&mut s, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo", "senha": "1234" }));
    conv["convite"].as_str().unwrap().to_string()
}

/// P4 (G3, E7): pelo caminho da tela, o caixa novo entra numa loja da Beta pelo convite, "volta" (a desistência) e
/// depois entra noutra loja. A linha-raiz e o registro da primeira saíram; sem isso, a segunda seria "outra loja".
#[test]
fn beta_entrar_voltar_e_entrar_noutra_loja() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("beta-voltar-a");
        let (cc, c, uc, mut mc, pt_c) = loja_beta_servindo("beta-voltar-c");
        let cb = temp("beta-voltar-b");
        let mut sb = caixa_novo(&cb);
        let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
        let texto = convite_da_loja(&ca, &ua, &codigo);
        let r =
            ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
        assert_eq!(r["p4"]["aprovado"], true, "{r}");
        assert_eq!(ok(&mut sb, "estado", json!({}))["juntando"], true);

        ok(&mut sb, "sync_desistir_juntar", json!({}));
        let b = Banco::abrir(&cb).unwrap();
        assert_eq!(guardado::raiz(&b.conn).unwrap(), None, "a linha-raiz da primeira loja saiu");
        for t in ["conta_evento", "caixa_aprovacao", "caixa_retirada", "caixa_retirada_chave", "p4_convite"] {
            let n: i64 = b.conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap();
            assert_eq!(n, 0, "{t} ficou vazia");
        }
        assert!(!crate::loja::juntando(&b.conn).unwrap());
        drop(b);

        let texto = convite_da_loja(&cc, &uc, &codigo);
        let r =
            ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_c}") }));
        assert_eq!(r["p4"]["aprovado"], true, "entrou na outra loja: {r}");
        let b = Banco::abrir(&cb).unwrap();
        assert_eq!(guardado::raiz(&b.conn).unwrap(), guardado::raiz(&c.conn).unwrap(), "a linha-raiz é a da outra");
        assert_ne!(guardado::raiz(&b.conn).unwrap(), guardado::raiz(&a.conn).unwrap());

        // P7 (H5, I5), as duas lojas na mesma rede. O caixa (agora da outra loja) não aceita a chave da primeira no
        // aperto de mão: a troca é recusada, e nunca cai para o protocolo de antes.
        drop(b);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        assert_eq!(r.unwrap_err().to_string(), canal::TEXTO_RECUSA, "a recusa do aperto de mão, sem o P3");
        // Agora as duas chaves se aceitam (a dele continua aprovada na primeira loja, que não a retirou; e o registro
        // dele aprova a do caixa 1 da primeira, assinado pela outra loja). A linha-raiz dele é a da outra: a 1ª
        // mensagem é recusada, nada se mistura, e os dois Inícios avisam, sem falar em senha da rede.
        let ia = p4::identidade_deste_caixa(&ca).unwrap();
        let disp_a = a.dispositivo.clone();
        let x = aprovacao_de_mentira(&c, &uc, ia.identidade.publica(), &disp_a, "Caixa 1 da outra");
        assert!(guardado::guardar_aprovacao(&Banco::abrir(&cb).unwrap().conn, &x).unwrap());
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        assert_eq!(r.unwrap_err().to_string(), crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA);
        let b = Banco::abrir(&cb).unwrap();
        assert!(crate::loja::ultima_recusa(&a.conn).unwrap().is_some(), "a primeira loja anotou a tentativa");
        assert!(crate::loja::ultima_recusa(&b.conn).unwrap().is_some(), "e o caixa também");
        assert!(!crate::loja::ultima_recusa_pelo_anuncio(&a.conn).unwrap(), "foi uma tentativa de verdade");
        let avisos = crate::servico::avisos::do_dia(&a.conn).unwrap();
        let aviso = avisos.iter().find(|x| x.id.starts_with("outra_loja")).expect("o aviso do Início");
        assert!(!aviso.descricao.contains("senha da rede"), "{}", aviso.descricao);
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mc.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// P4 (H4): `juntando` soma a linha-raiz, as marcas antigas e o que veio de outro caixa. Um banco 0.9.18 meio-entrado
/// (sem usuários, com a marca da tentativa), aberto na Beta, continua "entrando numa loja", e a desistência limpa. Um
/// banco só com a linha-raiz (a entrada pela Beta antes de chegar qualquer dado) também.
#[test]
fn beta_juntando_soma_a_linha_raiz_e_as_marcas_antigas() {
    let c = temp("beta-h4-0918");
    {
        let mut conn = rusqlite::Connection::open(&c).unwrap();
        crate::banco::registrar_funcoes(&conn).unwrap();
        crate::banco::migrar_ate(&mut conn, 27).unwrap();
        conn.execute("INSERT INTO config (chave, valor) VALUES ('juntar_tentativa', '2026-11-01T10:00:00Z')", [])
            .unwrap();
    }
    let mut b = Banco::abrir(&c).unwrap();
    assert!(crate::loja::juntando(&b.conn).unwrap(), "o 0.9.18 meio-entrado continua entrando");
    crate::loja::desistir_da_juncao(&mut b.conn).unwrap();
    assert!(!crate::loja::juntando(&b.conn).unwrap());

    let loja = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&loja, "Caixa 1", "1234");
    let lr = guardado::raiz(&loja.conn).unwrap().unwrap();
    let mut n = Banco::em_memoria().unwrap();
    assert_eq!(guardado::fixar_raiz(&n.conn, &lr).unwrap(), guardado::Fixacao::Fixada);
    assert!(crate::loja::juntando(&n.conn).unwrap(), "só com a linha-raiz, também está entrando");
    crate::loja::desistir_da_juncao(&mut n.conn).unwrap();
    assert_eq!(guardado::raiz(&n.conn).unwrap(), None, "a desistência tirou a linha-raiz");
}

/// A aprovação (a) de um computador, assinada pela Ana da loja `b` (sem guardar).
fn aprovacao_de_mentira(
    b: &Banco,
    ana: &str,
    chave: [u8; 32],
    dispositivo: &str,
    nome: &str,
) -> crate::troca::protocolo4::registro_plano::Aprovacao {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(ana)).unwrap();
    Aprovacao::Loja(AprovacaoLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &ac.raiz.loja_id,
        &Computador { chave, chave_troca: chave, dispositivo, nome },
        &crate::tempo::agora(),
    ))
}

/// A Ana aprova (aprovação (a)) um computador de mentira, como se ele tivesse entrado.
fn aprovar_de_mentira(b: &Banco, ana: &str, chave: [u8; 32], dispositivo: &str, nome: &str) {
    let a = aprovacao_de_mentira(b, ana, chave, dispositivo, nome);
    assert!(guardado::guardar_aprovacao(&b.conn, &a).unwrap());
}

/// P5 pela tela (§6, I2): numa loja da Beta, retirar um caixa pede a senha de um gerente; a retirada assinada o tira (a
/// lista mostra "retirado" e a troca o recusa). O bloqueio de antes (`caixa_retirado:`) não conta; este computador não
/// retira a si mesmo; e o retirado não é "readmitido" (a volta é por convite).
#[test]
fn beta_retirar_caixa_pela_tela() {
    let ca = temp("beta-retirar-a");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    aprovar_de_mentira(&a, &ua, [7; 32], "disp-k", "Caixa K");
    let situacao = |b: &Banco, d: &str| {
        caixas_conhecidos(&b.conn).unwrap().into_iter().find(|c| c.dispositivo == d).map(|c| c.situacao)
    };
    assert_ne!(situacao(&a, "disp-k").as_deref(), Some("retirado"), "o caixa só do registro aparece na lista");
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let r = chamar(&mut sa, "caixa_retirar", json!({ "dispositivo": "disp-k", "motivo": "perdido" }));
    assert_eq!(r["campo"], "senha", "sem a senha do gerente, nada: {r}");
    assert!(!super::servidor::retirado(&a.conn, "disp-k").unwrap());
    ok(&mut sa, "caixa_retirar", json!({ "dispositivo": "disp-k", "motivo": "perdido", "senha": "1234" }));
    assert!(super::servidor::retirado(&a.conn, "disp-k").unwrap(), "I2: retirado pela retirada assinada");
    assert_eq!(situacao(&a, "disp-k").as_deref(), Some("retirado"));
    let n: i64 =
        a.conn.query_row("SELECT COUNT(*) FROM config WHERE chave LIKE 'caixa_retirado:%'", [], |l| l.get(0)).unwrap();
    assert_eq!(n, 0, "na Beta, o bloqueio de antes não é gravado");
    config::gravar(&a.conn, "caixa_retirado:disp-z", r#"{"nome":"Z"}"#).unwrap();
    assert!(!super::servidor::retirado(&a.conn, "disp-z").unwrap(), "e o que chegasse de antes não conta");
    assert_ne!(situacao(&a, "disp-z").as_deref(), Some("retirado"), "nem na lista de caixas");
    let r = chamar(&mut sa, "caixa_retirar", json!({ "dispositivo": a.dispositivo, "motivo": "x", "senha": "1234" }));
    assert_eq!(r["erro"], crate::troca::protocolo4::registro_plano::TEXTO_RETIRAR_A_SI_MESMO, "{r}");
    let r = chamar(&mut sa, "caixa_readmitir", json!({ "dispositivo": "disp-k" }));
    assert_eq!(r["erro"], p4::TEXTO_READMITIR_NA_BETA, "{r}");
}

/// P5 pela tela (H6, I12): "retirar tudo o que a conta aprovou" tira os computadores que a Ana aprovou, menos este
/// (com o aviso); repetir só avisa.
#[test]
fn beta_retirar_o_que_a_conta_aprovou_pela_tela() {
    let ca = temp("beta-retirar-conta");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    aprovar_de_mentira(&a, &ua, [7; 32], "disp-k", "Caixa K");
    aprovar_de_mentira(&a, &ua, [8; 32], "disp-l", "Caixa L");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let conta = guardado::contas(&a.conn, &lr).unwrap().contas_do_usuario(&ua).next().unwrap().id;
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let conta = crate::troca::protocolo4::hex(&conta);
    let r =
        ok(&mut sa, "p4_retirar_aprovados_por", json!({ "conta": conta, "motivo": "loja fechou", "senha": "1234" }));
    assert_eq!(r["retirados"], 2, "{r}");
    assert_eq!(r["aviso"], crate::troca::protocolo4::retirada::TEXTO_SEM_A_PROPRIA, "este computador ficou: {r}");
    let (_, reg) = guardado::registro(&a.conn, &lr).unwrap();
    assert_eq!(reg.autorizadas().len(), 1, "só este");
    let r = ok(&mut sa, "p4_retirar_aprovados_por", json!({ "conta": conta, "motivo": "de novo", "senha": "1234" }));
    assert_eq!(r["retirados"], 0);
    assert_eq!(r["aviso"], crate::troca::protocolo4::retirada::TEXTO_NADA_DA_CONTA);
}

/// P6 pela tela (G1, H1, I3): o computador sozinho na loja perde a identidade. Com a identidade nova, "aprovar este
/// mesmo computador" é recusado enquanto a antiga (o fantasma) está autorizada; retirado o fantasma, passa, e a troca
/// volta a ter contexto.
#[test]
fn beta_aprovar_este_mesmo_computador_pela_tela() {
    let ca = temp("beta-mesmo-a");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let velha = p4::identidade_deste_caixa(&ca).unwrap().identidade.publica();
    let nova = cofre::regerar_identidade_retirada(ca.parent().unwrap(), &p4::modo()).unwrap();
    assert!(p4::contexto(&a.conn, &ca).is_none(), "com a identidade nova, este computador não está autorizado");
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let r = chamar(&mut sa, "p4_aprovar_este_computador", json!({ "senha": "1234" }));
    assert_eq!(r["erro"], crate::troca::protocolo4::retirada::TEXTO_HA_OUTRO_AUTORIZADO, "{r}");
    ok(
        &mut sa,
        "caixa_retirar",
        json!({ "dispositivo": a.dispositivo, "chave": crate::troca::protocolo4::hex(&velha),
                "motivo": "identidade perdida", "senha": "1234" }),
    );
    ok(&mut sa, "p4_aprovar_este_computador", json!({ "senha": "1234" }));
    assert!(p4::contexto(&a.conn, &ca).is_some(), "voltou a ter contexto");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let (_, reg) = guardado::registro(&a.conn, &lr).unwrap();
    assert!(reg.autorizada(&nova.identidade.publica()) && !reg.autorizada(&velha));
}

/// P8 (§4.1, §7, F5; doc 23 §4.1): numa loja da Beta, um caixa autorizado que grava a `config.loja_id`, a
/// `config.backup_publica`, um `caixa_retirado:` ou a `usuario.backup_acesso` não muda os outros: a chegada descarta.
/// Sem a linha-raiz (a loja de antes), tudo chega como sempre.
#[test]
fn beta_o_que_chega_pela_troca_e_e_descartado() {
    use crate::faixas::para_testes::receber;
    let a = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1234");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let mut b = Banco::em_memoria().unwrap();
    guardado::fixar_raiz(&b.conn, &lr).unwrap();
    receber(&mut b, &a);
    let backup_acesso = |x: &Banco| -> Option<String> {
        x.conn.query_row("SELECT backup_acesso FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap()
    };
    let antes =
        (config::ler(&b.conn, "loja_id").unwrap(), config::ler(&b.conn, "backup_publica").unwrap(), backup_acesso(&b));
    config::gravar(&a.conn, "loja_id", "loja-falsa").unwrap();
    config::gravar(&a.conn, "backup_publica", "chave-falsa").unwrap();
    config::gravar(&a.conn, "caixa_retirado:disp-b", r#"{"nome":"B"}"#).unwrap();
    a.conn
        .execute(
            "UPDATE usuario SET backup_acesso = 'falso', atualizado_em = ?2 WHERE id = ?1",
            params![ana, crate::tempo::agora()],
        )
        .unwrap();
    config::gravar(&a.conn, "loja_nome", "Nome Novo").unwrap();
    receber(&mut b, &a);
    assert_eq!(
        (config::ler(&b.conn, "loja_id").unwrap(), config::ler(&b.conn, "backup_publica").unwrap(), backup_acesso(&b)),
        antes,
        "nada disso chegou"
    );
    assert_eq!(config::ler(&b.conn, "caixa_retirado:disp-b").unwrap(), None);
    assert_eq!(config::ler(&b.conn, "loja_nome").unwrap().as_deref(), Some("Nome Novo"), "o resto chega como sempre");

    // A loja de antes (sem a linha-raiz): chega como sempre.
    let mut c = Banco::em_memoria().unwrap();
    receber(&mut c, &a);
    assert_eq!(config::ler(&c.conn, "backup_publica").unwrap().as_deref(), Some("chave-falsa"));
}

/// P7 (I5): o anúncio de um computador com a mesma loja e outra linha-raiz não vira par e anota o aviso, que é de
/// ATENÇÃO (só um anúncio, sem tentativa de troca); o anúncio certo (versão 2, a mesma linha-raiz) vira par, com o
/// `dispositivo` e o nome do registro plano.
#[test]
fn beta_anuncio_com_outra_linha_raiz() {
    use crate::troca::protocolo4::anuncio;
    let ca = temp("beta-anuncio-a");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let outro = crate::troca::protocolo4::Identidade::gerar().unwrap();
    aprovar_de_mentira(&a, &ua, outro.publica(), "disp-o", "Caixa O");
    let mut rep = anuncio::Repeticoes::nova();
    p4::anotar_origem_do_anuncio(Some("192.168.0.9".parse().unwrap()));
    let falso = anuncio::montar_beta(&outro, &ctx.loja, &[1; 32], 4242, agora_ms()).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &falso, &mut rep), None, "outra linha-raiz não vira par");
    assert!(crate::loja::ultima_recusa_pelo_anuncio(&a.conn).unwrap(), "o aviso, pelo anúncio");
    let aviso = crate::servico::avisos::do_dia(&a.conn).unwrap().into_iter().find(|x| x.id.starts_with("outra_loja"));
    assert_eq!(aviso.map(|x| x.categoria), Some(crate::servico::avisos::ATENCAO.to_string()));
    let v1 = anuncio::montar(&outro, &ctx.loja, 4242, agora_ms()).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &v1, &mut rep), None, "na Beta, o anúncio sem a linha-raiz não vale");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let certo = anuncio::montar_beta(&outro, &ctx.loja, &lr.resumo(), 4242, agora_ms()).unwrap();
    assert_eq!(
        p4::ler_anuncio(&a.conn, &ctx, &certo, &mut rep),
        Some(("disp-o".to_string(), "Caixa O".to_string(), 4242)),
        "o anúncio da Beta vira par pelo registro plano"
    );
    let meu = p4::pacote_de_anuncio(&ctx, 4243).unwrap();
    assert_eq!(anuncio::abrir(&meu, agora_ms()).unwrap().raiz, Some(lr.resumo()), "este computador anuncia a versão 2");
}

/// O caixa 2 entra na loja `ca` (servindo na porta `pt_a`) pelo convite da Beta, puxa os dados (fica com os usuários)
/// e passa a servir também. Devolve (o caminho, o serviço, o motor, a porta).
fn caixa_2_da_loja(ca: &Path, ua: &str, pt_a: u16, nome: &str) -> (PathBuf, Servico, Motor, u16) {
    let cb = temp(nome);
    let mut sb = caixa_novo(&cb);
    let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
    let texto = convite_da_loja(ca, ua, &codigo);
    let r = ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
    assert_eq!(r["p4"]["aprovado"], true, "{r}");
    puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("a primeira troca do caixa 2");
    let (mb, pt_b) = motor(&cb);
    (cb, sb, mb, pt_b)
}

/// P9 (§6): dois computadores da Beta trocam dados pelo canal autenticado, nos dois sentidos.
#[test]
fn beta_dois_computadores_trocam_dados() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("beta-dois-a");
        super::testes_seguranca_caixas::cliente(&a, &ua, "Cliente do Caixa 1");
        let (cb, _sb, mut mb, pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "beta-dois-b");
        let b = Banco::abrir(&cb).unwrap();
        assert!(super::testes_seguranca_caixas::tem_cliente(&b, "Cliente do Caixa 1"), "o caixa 2 recebeu");
        assert!(super::testes_seguranca_caixas::tem_usuarios(&b) > 0, "e os usuários");
        // B-6 da revisão 18: o pedido de faixa também leva a linha-raiz (sem ela, o servidor da Beta recusaria).
        let mut b2 = Banco::abrir(&cb).unwrap();
        let ctx_b = p4::contexto(&b2.conn, &cb);
        assert!(ctx_b.is_some());
        let alvo_a: std::net::SocketAddr = format!("127.0.0.1:{pt_a}").parse().unwrap();
        super::cliente::pedir_faixa(&mut b2.conn, None, &alvo_a, None, ctx_b.as_ref(), &a.dispositivo)
            .expect("o pedido de faixa pela Beta");
        drop(b2);
        super::testes_seguranca_caixas::cliente(&b, &ua, "Cliente do Caixa 2");
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), pt_a).expect("o caixa 1 puxa do caixa 2");
        assert!(super::testes_seguranca_caixas::tem_cliente(&a, "Cliente do Caixa 2"), "o caixa 1 recebeu");
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mb.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// P9 (§6, H1, I1): o caixa 2 perde a identidade e gera outra; faz uma venda sem rede (aqui, um cadastro). O caixa 1
/// recusa o convite enquanto a identidade antiga (o fantasma) está autorizada; retirado o fantasma, o caixa 2 volta
/// pelo convite (como computador que já é da loja) e volta a trocar, sem perder o que fez sem rede. Com
/// `retirado_antes`, o gerente tinha retirado o caixa 2 inteiro antes: não há fantasma, e ele volta do mesmo jeito.
fn identidade_perdida_volta_pelo_convite(nome: &str, retirado_antes: bool) {
    let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo(&format!("{nome}-a"));
    let (cb, mut sb, mut mb, _) = caixa_2_da_loja(&ca, &ua, pt_a, &format!("{nome}-b"));
    assert!(mb.encerrar(Duration::from_secs(20)));
    let disp_b = Banco::abrir(&cb).unwrap().dispositivo.clone();
    let velha = p4::identidade_deste_caixa(&cb).unwrap().identidade.publica();
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    if retirado_antes {
        ok(&mut sa, "caixa_retirar", json!({ "dispositivo": disp_b, "motivo": "sumiu", "senha": "1234" }));
    }
    // A identidade perdida: a nova, e o que o caixa 2 faz sem rede.
    cofre::regerar_identidade_retirada(cb.parent().unwrap(), &p4::modo()).unwrap();
    let b = Banco::abrir(&cb).unwrap();
    super::testes_seguranca_caixas::cliente(&b, &ua, "Venda sem rede");
    drop(b);
    entrar(&mut sb, &ua);
    let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
    let conv = ok(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa 2", "senha": "1234" }));
    let texto = conv["convite"].as_str().unwrap().to_string();
    let r =
        chamar(&mut sb, "p4_aprovar_este_caixa", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
    if !retirado_antes {
        assert_eq!(r["ok"], false, "o fantasma ainda está autorizado: {r}");
        assert!(r["erro"].as_str().unwrap_or("").contains(ingresso::TEXTO_FANTASMA), "{r}");
        ok(
            &mut sa,
            "caixa_retirar",
            json!({ "dispositivo": disp_b, "chave": crate::troca::protocolo4::hex(&velha),
                    "motivo": "identidade perdida", "senha": "1234" }),
        );
        let r =
            ok(&mut sb, "p4_aprovar_este_caixa", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
        assert_eq!(r["p4"]["aprovado"], true, "{r}");
    } else {
        assert_eq!(r["ok"], true, "sem fantasma, volta direto: {r}");
    }
    let (mut mb, pt_b) = motor(&cb);
    puxar(&ca, &format!("127.0.0.1:{pt_b}"), pt_a).expect("o caixa 1 volta a puxar do caixa 2");
    assert!(
        super::testes_seguranca_caixas::tem_cliente(&a, "Venda sem rede"),
        "nada do que foi feito sem rede se perdeu"
    );
    assert!(!super::servidor::retirado(&a.conn, &disp_b).unwrap(), "o caixa 2 não vale mais como retirado");
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert!(mb.encerrar(Duration::from_secs(20)));
}

#[test]
fn beta_identidade_perdida_volta_pelo_convite() {
    thread::spawn(|| identidade_perdida_volta_pelo_convite("beta-perdida", false)).join().unwrap();
}

#[test]
fn beta_identidade_perdida_do_caixa_retirado_volta_pelo_convite() {
    thread::spawn(|| identidade_perdida_volta_pelo_convite("beta-perdida-ret", true)).join().unwrap();
}

/// B-1 da revisão 18: numa loja da Beta não há caixas antigos: a convivência é recusada pela tela, e o servidor não
/// atende o protocolo 3 nem com a convivência gravada (de antes) e a senha da rede. Um caixa novo só com a senha não
/// recebe nada.
#[test]
fn beta_sem_protocolo_3_nem_com_a_convivencia() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("beta-sem-p3-a");
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let r = chamar(&mut sa, "p4_convivencia_p3", json!({ "dias": 3 }));
        assert_eq!(r["erro"], p4::TEXTO_SEM_CAIXAS_ANTIGOS_NA_BETA, "{r}");
        // Um prazo válido (o programa ignora o que passa de 30 dias).
        let ate = crate::tempo::somar_segundos(&crate::tempo::agora(), 3 * 24 * 60 * 60).unwrap();
        config::gravar(&a.conn, "p4_convivencia_p3_ate", &ate).unwrap();
        assert!(p4::convivencia_p3_ate(&a.conn).unwrap().is_some(), "a convivência gravada vale");
        let cc = temp("beta-sem-p3-c");
        let c = super::testes_seguranca_caixas::caixa_vazio_em_arquivo(&cc, "Caixa 3");
        drop(c);
        let _ = puxar(&cc, &format!("127.0.0.1:{pt_a}"), 0);
        let c = Banco::abrir(&cc).unwrap();
        assert_eq!(
            super::testes_seguranca_caixas::tem_usuarios(&c),
            0,
            "o caixa só com a senha da rede não recebeu nada"
        );
        assert!(ma.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// B-1 da revisão 18: o computador da Beta, diante de um caixa conhecido sem chave autorizada aqui (retirado ou
/// desconhecido), recusa pela conexão segura e nunca tenta o protocolo 3. Sem o contexto do P4, diz se a identidade
/// não abriu ou se este computador não está autorizado (B-6).
#[test]
fn beta_o_cliente_nunca_cai_para_o_protocolo_3() {
    let ca = temp("beta-cliente-p3");
    let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
    a.conn
        .execute("INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-x', 'Caixa X', '127.0.0.1:9')", [])
        .unwrap();
    let e = puxar(&ca, "127.0.0.1:9", 0).unwrap_err();
    assert_eq!(e.to_string(), canal::TEXTO_RECUSA, "a recusa da conexão segura, sem o P3");
    // A identidade trocada: a anotada ainda é a autorizada (a identidade não abriu), e depois não é mais.
    let nova = cofre::regerar_identidade_retirada(ca.parent().unwrap(), &p4::modo()).unwrap();
    let e = puxar(&ca, "127.0.0.1:9", 0).unwrap_err();
    assert_eq!(e.to_string(), p4::TEXTO_P4_INDISPONIVEL);
    config::gravar(&a.conn, "p4_chave_publica", &crate::troca::protocolo4::hex(&nova.identidade.publica())).unwrap();
    let e = puxar(&ca, "127.0.0.1:9", 0).unwrap_err();
    assert_eq!(e.to_string(), p4::TEXTO_CAIXA_SEM_APROVACAO);
}

/// B-2 da revisão 18 (BUG-20261129-PFEC): numa loja da Beta sem a senha da rede (a troca ligada pela linha-raiz),
/// outra conexão abrindo o banco muitas vezes (o esquema mudando) não fecha a porta do motor: nenhuma conexão é
/// recusada nesse meio-tempo.
#[test]
fn beta_a_porta_nao_fecha_com_o_esquema_mudando() {
    thread::spawn(|| {
        let ca = temp("beta-porta-esquema");
        let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
        salvar_ajustes(&a.conn, true, "", "").unwrap();
        drop(a);
        let (mut ma, pt) = motor(&ca);
        let alvo: std::net::SocketAddr = format!("127.0.0.1:{pt}").parse().unwrap();
        let fim = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mexe = {
            let (ca, fim) = (ca.clone(), fim.clone());
            thread::spawn(move || {
                for _ in 0..150 {
                    drop(Banco::abrir(&ca).unwrap());
                }
                fim.store(true, std::sync::atomic::Ordering::SeqCst);
            })
        };
        let mut recusadas = 0;
        let mut tentativas = 0;
        while !fim.load(std::sync::atomic::Ordering::SeqCst) {
            tentativas += 1;
            if let Err(e) = std::net::TcpStream::connect_timeout(&alvo, Duration::from_millis(500)) {
                if e.kind() == std::io::ErrorKind::ConnectionRefused {
                    recusadas += 1;
                }
            }
            thread::sleep(Duration::from_millis(3));
        }
        mexe.join().unwrap();
        assert!(tentativas > 10, "houve tentativas enquanto o esquema mudava ({tentativas})");
        assert_eq!(recusadas, 0, "{recusadas} de {tentativas} conexões recusadas com a porta que devia estar aberta");
        assert!(ma.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// B-4 da revisão 18: o aviso de "outra loja" pelo anúncio fica em no máximo um por dia e nunca sobrescreve a recusa
/// de uma tentativa de troca de verdade.
#[test]
fn beta_o_aviso_pelo_anuncio_nao_sobrescreve_a_recusa() {
    let b = Banco::em_memoria().unwrap();
    let origem = |b: &Banco| -> (String, String) {
        let v: Value = serde_json::from_str(&config::ler(&b.conn, crate::loja::OUTRA_LOJA).unwrap().unwrap()).unwrap();
        (v["origem"].as_str().unwrap_or_default().to_string(), v["endereco"].as_str().unwrap_or_default().to_string())
    };
    crate::loja::anotar_outra_loja_pelo_anuncio(&b.conn, "10.0.0.1").unwrap();
    crate::loja::anotar_outra_loja_pelo_anuncio(&b.conn, "10.0.0.2").unwrap();
    assert_eq!(origem(&b), ("anuncio".into(), "10.0.0.1".into()), "no máximo um por dia");
    crate::loja::anotar_outra_loja(&b.conn, "Caixa X", "10.0.0.9").unwrap();
    // Dois dias depois, um anúncio não rebaixa a recusa de verdade.
    let mut v: Value = serde_json::from_str(&config::ler(&b.conn, crate::loja::OUTRA_LOJA).unwrap().unwrap()).unwrap();
    v["quando"] = json!(crate::tempo::dias_atras(2));
    config::gravar(&b.conn, crate::loja::OUTRA_LOJA, &v.to_string()).unwrap();
    crate::loja::anotar_outra_loja_pelo_anuncio(&b.conn, "10.0.0.3").unwrap();
    assert_eq!(origem(&b), ("troca".into(), "10.0.0.9".into()));
    // N-1 da revisão 21: depois de 7 dias a recusa já saiu do Início, e o anúncio volta a avisar.
    v["quando"] = json!(crate::tempo::dias_atras(8));
    config::gravar(&b.conn, crate::loja::OUTRA_LOJA, &v.to_string()).unwrap();
    crate::loja::anotar_outra_loja_pelo_anuncio(&b.conn, "10.0.0.4").unwrap();
    assert_eq!(origem(&b), ("anuncio".into(), "10.0.0.4".into()));
}

/// B-8 da revisão 18 (H8): quando um operador está na tela e o gerente digita a senha, a auditoria registra o gerente
/// cuja senha abriu a ação, e não o operador.
#[test]
fn beta_a_auditoria_registra_o_gerente_que_digitou_a_senha() {
    let ca = temp("beta-auditoria-gerente");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
    aprovar_de_mentira(&a, &ua, [7; 32], "disp-k", "Caixa K");
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    ok(&mut sa, "entrar", json!({ "id": bia, "senha": "2222" }));
    // A gerente libera esta chamada para a operadora (a senha dela) e digita a senha de novo na retirada.
    let dados = json!({ "dispositivo": "disp-k", "motivo": "perdido", "senha": "1234",
                        "chaveOperacao": crate::tempo::novo_id() });
    ok(&mut sa, "gerente_liberar", json!({ "senha": "1234", "comando": "caixa_retirar", "dados": dados }));
    let r: Value = serde_json::from_str(&sa.chamar("caixa_retirar", &dados.to_string())).unwrap();
    assert_eq!(r["ok"], true, "{r}");
    entrar(&mut sa, &ua);
    let aud = ok(&mut sa, "auditoria_listar", json!({}));
    let x = aud.as_array().unwrap().iter().find(|x| x["acao"] == "caixa.retirar").expect("auditado");
    assert_eq!(x["usuario"], "Ana", "o gerente que digitou a senha: {x}");
}

/// B-6 da revisão 18: a senha errada nos comandos novos é recusada no campo `senha`.
#[test]
fn beta_a_senha_errada_nos_comandos_novos() {
    let ca = temp("beta-senha-errada");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let conta = guardado::contas(&a.conn, &lr).unwrap().contas_do_usuario(&ua).next().unwrap().id;
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let r = chamar(
        &mut sa,
        "p4_retirar_aprovados_por",
        json!({ "conta": crate::troca::protocolo4::hex(&conta), "motivo": "x", "senha": "9999" }),
    );
    assert_eq!(r["campo"], "senha", "{r}");
    let r = chamar(&mut sa, "p4_aprovar_este_computador", json!({ "senha": "9999" }));
    assert_eq!(r["campo"], "senha", "{r}");
}

/// B-6 da revisão 18: o apagar da `config.loja_id` que chega também é descartado na Beta, e as regras do descarte
/// (que a aplicação e o lote suspenso usam) conferidas uma a uma; e a resposta com outra linha-raiz é de outra loja.
#[test]
fn beta_o_descarte_e_a_resposta_de_outra_loja() {
    use crate::faixas::para_testes::receber;
    let a = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1234");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let mut b = Banco::em_memoria().unwrap();
    guardado::fixar_raiz(&b.conn, &lr).unwrap();
    receber(&mut b, &a);
    config::gravar(&b.conn, "loja_id", "minha-loja").unwrap();
    a.conn.execute("DELETE FROM config WHERE chave = 'loja_id'", []).unwrap();
    receber(&mut b, &a);
    assert_eq!(config::ler(&b.conn, "loja_id").unwrap().as_deref(), Some("minha-loja"), "o apagar não chegou");
    for (chave, descarta) in
        [("loja_id", true), ("backup_publica", true), ("caixa_retirado:x", true), ("loja_nome", false)]
    {
        assert_eq!(super::aplicacao::config_descartada_na_beta(&json!([chave]).to_string()), descarta, "{chave}");
    }
    assert!(super::aplicacao::coluna_descartada_na_beta("usuario", "backup_acesso"));
    assert!(!super::aplicacao::coluna_descartada_na_beta("usuario", "nome"));
    let minha = crate::troca::protocolo4::hex(&lr.resumo());
    assert!(super::cliente::resposta_de_outra_loja(&minha, &json!({ "raiz": "00" })));
    assert!(!super::cliente::resposta_de_outra_loja(&minha, &json!({ "raiz": minha })));
    assert!(super::cliente::resposta_de_outra_loja(
        &minha,
        &json!({ "recusado": crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA })
    ));
}

/// B-1 da revisão 18: o `p3_permitido` diz não numa loja da Beta, mesmo com a convivência gravada (de antes).
#[test]
fn beta_o_p3_nao_e_permitido_nem_com_a_convivencia() {
    let a = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1234");
    // Um prazo válido (o programa ignora o que passa de 30 dias).
    let ate = crate::tempo::somar_segundos(&crate::tempo::agora(), 3 * 24 * 60 * 60).unwrap();
    config::gravar(&a.conn, "p4_convivencia_p3_ate", &ate).unwrap();
    assert!(p4::convivencia_p3_ate(&a.conn).unwrap().is_some(), "a convivência gravada vale");
    assert!(!p4::p3_permitido(&a.conn));
    let antes = Banco::em_memoria().unwrap();
    assert!(p4::p3_permitido(&antes.conn), "sem a linha-raiz (a loja de antes), como era");
}

/// B-2 da revisão 18: a troca ligada "lida" devolve o erro da leitura (para o motor decidir pela regra do PFEC), em
/// vez de dizer "desligada". Aqui, o banco ocupado por outra conexão (no modo de diário de antes, em que a trava
/// exclusiva barra a leitura).
#[test]
fn beta_a_troca_ligada_lida_devolve_o_erro() {
    let pasta = temp("beta-troca-lida");
    let ler = rusqlite::Connection::open(&pasta).unwrap();
    ler.execute_batch(
        "PRAGMA journal_mode = DELETE;
         CREATE TABLE config (chave TEXT PRIMARY KEY, valor TEXT);
         CREATE TABLE loja_raiz (id INTEGER PRIMARY KEY, json TEXT, recebido_em TEXT);",
    )
    .unwrap();
    ler.busy_timeout(Duration::from_millis(0)).unwrap();
    let a = Ajustes { ligado: true, ..Ajustes::default() };
    assert!(!p4::troca_ativa_lida(&ler, &a).unwrap(), "sem linha-raiz nem senha: desligada");
    let trava = rusqlite::Connection::open(&pasta).unwrap();
    trava.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert!(p4::troca_ativa_lida(&ler, &a).is_err(), "o banco ocupado é erro, e não \"desligada\"");
    trava.execute_batch("ROLLBACK").unwrap();
}

/// N-3 da revisão 21: sem conseguir ler a linha-raiz (o banco ocupado), o `tem_raiz_fixada` diz "tem" e o
/// `p3_permitido` diz não (falha fechada); com o banco livre e sem linha-raiz, como era.
#[test]
fn beta_sem_ler_a_linha_raiz_o_p3_falha_fechado() {
    let caminho = temp("beta-p3-fechado");
    let ler = rusqlite::Connection::open(&caminho).unwrap();
    ler.execute_batch(
        "PRAGMA journal_mode = DELETE;
         CREATE TABLE config (chave TEXT PRIMARY KEY, valor TEXT);
         CREATE TABLE loja_raiz (id INTEGER PRIMARY KEY, json TEXT, recebido_em TEXT);",
    )
    .unwrap();
    ler.busy_timeout(Duration::from_millis(0)).unwrap();
    assert!(!p4::tem_raiz_fixada(&ler) && p4::p3_permitido(&ler), "livre e sem linha-raiz: como era");
    let trava = rusqlite::Connection::open(&caminho).unwrap();
    trava.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert!(p4::tem_raiz_fixada(&ler), "sem ler, conta como \"tem\"");
    assert!(!p4::p3_permitido(&ler), "sem ler, o P3 não");
    trava.execute_batch("ROLLBACK").unwrap();
}

/// N-4 da revisão 21 (B-8, H8): nos outros três comandos, com a operadora na tela e a gerente digitando a senha, o
/// registro fica com a gerente: o convite (o gerente dele e a auditoria), "retirar tudo o que a conta aprovou" e
/// "aprovar este mesmo computador".
#[test]
fn beta_a_auditoria_dos_outros_comandos_registra_a_gerente() {
    let ca = temp("beta-auditoria-outros");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "2222", true).unwrap().id;
    aprovar_de_mentira(&a, &ua, [7; 32], "disp-k", "Caixa K");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let conta = guardado::contas(&a.conn, &lr).unwrap().contas_do_usuario(&ua).next().unwrap().id;
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    let liberado = |sa: &mut Servico, comando: &str, dados: Value| -> Value {
        ok(sa, "gerente_liberar", json!({ "senha": "1234", "comando": comando, "dados": dados }));
        let r: Value = serde_json::from_str(&sa.chamar(comando, &dados.to_string())).unwrap();
        assert_eq!(r["ok"], true, "{comando}: {r}");
        r["dados"].clone()
    };
    ok(&mut sa, "entrar", json!({ "id": bia, "senha": "2222" }));
    liberado(
        &mut sa,
        "p4_gerar_convite",
        json!({ "codigoPedido": "ABCD-EFGH-JKLM", "nome": "Caixa Novo", "senha": "1234" }),
    );
    liberado(
        &mut sa,
        "p4_retirar_aprovados_por",
        json!({ "conta": crate::troca::protocolo4::hex(&conta), "motivo": "loja fechou", "senha": "1234" }),
    );
    // "Aprovar este mesmo": a identidade nova, e a gerente retira o fantasma antes.
    let velha = p4::identidade_deste_caixa(&ca).unwrap().identidade.publica();
    cofre::regerar_identidade_retirada(ca.parent().unwrap(), &p4::modo()).unwrap();
    entrar(&mut sa, &ua);
    ok(
        &mut sa,
        "caixa_retirar",
        json!({ "dispositivo": a.dispositivo, "chave": crate::troca::protocolo4::hex(&velha),
                "motivo": "identidade perdida", "senha": "1234" }),
    );
    ok(&mut sa, "entrar", json!({ "id": bia, "senha": "2222" }));
    liberado(&mut sa, "p4_aprovar_este_computador", json!({ "senha": "1234" }));
    entrar(&mut sa, &ua);
    let aud = ok(&mut sa, "auditoria_listar", json!({}));
    let lista = aud.as_array().unwrap();
    for acao in ["p4_convite_gerado", "p4_aprovar_este_computador"] {
        let x = lista.iter().find(|x| x["acao"] == acao).unwrap_or_else(|| panic!("{acao} auditado"));
        assert_eq!(x["usuario"], "Ana", "{acao}: {x}");
    }
    let x = lista
        .iter()
        .find(|x| {
            x["acao"] == "caixa.retirar"
                && (x["entidadeId"] == crate::troca::protocolo4::hex(&conta)
                    || x["entidade_id"] == crate::troca::protocolo4::hex(&conta))
        })
        .expect("a retirada da conta auditada");
    assert_eq!(x["usuario"], "Ana", "{x}");
    let gerente: String =
        a.conn.query_row("SELECT gerente FROM p4_convite ORDER BY criado_em DESC LIMIT 1", [], |l| l.get(0)).unwrap();
    assert_eq!(gerente, ua, "o gerente do convite é a Ana");
}
