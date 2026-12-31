//! 010 (T006a, P9): o convite e o ingresso numa loja da Beta, do jeito que as telas chamam (`Servico::chamar`), com
//! bancos em arquivo e o caixa da loja servindo pelo motor (portas sorteadas, loopback).
//!
//! Ficam dentro de `troca::sync` para rodar junto com os testes de rede (em série).

use super::apoio_beta::*;
use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::{canal, cofre, guardado, ingresso};
use crate::Servico;

#[test]
fn com14_descobrir_sem_reservar_leva_o_piso_ao_primeiro_caixa() {
    use crate::nota_fiscal as nf;
    let (a, ana) = loja_beta_em_arquivo(&temp("com14-piso-a"), "Caixa 1");
    let mut b = aprovar_sem_rede(&a, &ana, &temp("com14-piso-b"), "Caixa 2");
    crate::fiscal_descoberta::usar(&a.conn, &a.dispositivo, &ana, "serieNfce", "7", Some((2, 86))).unwrap();
    crate::fiscal_descoberta::usar(&b.conn, &b.dispositivo, &ana, "serieNfce", "7", Some((2, 45))).unwrap();
    super::testes_precos_na_troca::levar(&a, &mut b);
    for c in [&a, &b] {
        assert_eq!(nf::estacao_da_serie(&c.conn, 65, 7).unwrap(), None);
    }
    for (ambiente, proximo) in [(2, 87), (1, 1)] {
        let n = nf::criar_rascunho(&b.conn, &b.dispositivo, &ana, ambiente, 65, 7, None, 100, "", "").unwrap();
        nf::marcar_enviada(&b.conn, &ana, &n).unwrap();
        assert_eq!(nf::para_enviar(&b.conn, &n).unwrap().numero, proximo);
    }
}

#[test]
fn com14_restaurar_na_origem_nao_reabre_serie_transferida() {
    use crate::nota_fiscal as nf;
    let _vez = crate::backup::testes::um_por_vez();
    let ca = temp("com14-restaurar-a");
    let (mut a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut b = aprovar_sem_rede(&a, &ana, &temp("com14-restaurar-b"), "Caixa 2");
    let c = aprovar_sem_rede(&a, &ana, &temp("com14-restaurar-c"), "Caixa 3");
    nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).unwrap();
    let copia = crate::backup::fazer(&ca, false).unwrap().arquivo;
    config::gravar(&a.conn, &nf::chave_do_contador(1, 65, 7), "41").unwrap();
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ana);
    let lista = ok(&mut s, "fiscal_series_locais", json!({}));
    let serie = &lista["series"][0];
    ok(&mut s, "fiscal_serie_transferir", json!({"serie":serie, "destino":b.dispositivo}));
    drop(s);
    super::testes_precos_na_troca::levar(&a, &mut b);
    assert_eq!(nf::estacao_da_serie(&b.conn, 65, 7).unwrap().unwrap().0, b.dispositivo);
    crate::backup::restaurar(&mut a.conn, Some(&ca), &copia, false, "1234").unwrap();
    assert_eq!(nf::estacao_da_serie(&a.conn, 65, 7).unwrap().unwrap().0, b.dispositivo);
    assert!(nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).is_err());
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ana);
    let tentativa = chamar(&mut s, "fiscal_serie_transferir", json!({"serie":serie, "destino":c.dispositivo}));
    assert_eq!(tentativa["ok"], false);
    super::testes_precos_na_troca::levar(&a, &mut b);
    assert_eq!(nf::estacao_da_serie(&b.conn, 65, 7).unwrap().unwrap().0, b.dispositivo);
}

fn transferir_serie_de_teste(caminho: &std::path::Path, ana: &str, destino: &str) {
    let mut s = Servico::abrir_para_teste(caminho, false).unwrap();
    entrar(&mut s, ana);
    let lista = ok(&mut s, "fiscal_series_locais", json!({}));
    ok(&mut s, "fiscal_serie_transferir", json!({"serie":lista["series"][0],"destino":destino}));
}

#[test]
fn com14_restauracao_resiste_a_transferencia_intermediaria() {
    use super::testes_precos_na_troca::levar;
    use crate::nota_fiscal as nf;
    let _vez = crate::backup::testes::um_por_vez();
    let ca = temp("com14-inter-a");
    let cb = temp("com14-inter-b");
    let (mut a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut b = aprovar_sem_rede(&a, &ana, &cb, "Caixa 2");
    let mut c = aprovar_sem_rede(&a, &ana, &temp("com14-inter-c"), "Caixa 3");
    nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).unwrap();
    let copia = crate::backup::fazer(&ca, false).unwrap().arquivo;
    transferir_serie_de_teste(&ca, &ana, &b.dispositivo);
    levar(&a, &mut b);
    transferir_serie_de_teste(&cb, &ana, &a.dispositivo);
    levar(&b, &mut a);
    transferir_serie_de_teste(&ca, &ana, &c.dispositivo);
    levar(&a, &mut c);
    let dono = |x: &Banco| nf::estacao_da_serie(&x.conn, 65, 7).unwrap().unwrap().0;
    assert_eq!(dono(&b), a.dispositivo);
    assert_eq!(dono(&c), c.dispositivo);
    crate::backup::restaurar(&mut a.conn, Some(&ca), &copia, false, "1234").unwrap();
    assert_eq!(dono(&a), c.dispositivo);
    levar(&b, &mut a);
    assert_eq!(dono(&a), c.dispositivo, "a transferência intermediária reabriu a série");
    assert!(nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).is_err());
    levar(&a, &mut b);
    assert_eq!(dono(&b), c.dispositivo);
}

#[test]
fn com14_restauracao_antes_da_primeira_troca_mantem_auditoria() {
    let _vez = crate::backup::testes::um_por_vez();
    let ca = temp("com14-audit-a");
    let (mut a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut b = aprovar_sem_rede(&a, &ana, &temp("com14-audit-b"), "Caixa 2");
    crate::nota_fiscal::reservar_serie(&a.conn, &a.dispositivo, 65, 7).unwrap();
    let copia = crate::backup::fazer(&ca, false).unwrap().arquivo;
    transferir_serie_de_teste(&ca, &ana, &b.dispositivo);
    let historico = |x: &Banco| {
        x.conn.query_row(
            "SELECT json_group_array(json_array(id,quando,usuario_id,dispositivo,acao,entidade,entidade_id,detalhes))
             FROM auditoria WHERE acao='fiscal.serie_transferida'", [], |r| r.get::<_,String>(0)
        ).unwrap()
    };
    let registro = historico(&a);
    assert_ne!(registro, "[]");
    assert_eq!(historico(&b), "[]");
    crate::backup::restaurar(&mut a.conn, Some(&ca), &copia, false, "1234").unwrap();
    assert_eq!(historico(&a), registro);
    super::testes_precos_na_troca::levar(&a, &mut b);
    assert_eq!(historico(&b), registro);
}

#[test]
fn com14_restauracao_nao_libera_serie_com_contingencia_posterior_a_copia() {
    use crate::nota_fiscal as nf;
    let _vez = crate::backup::testes::um_por_vez();
    let ca = temp("com14-cont-a");
    let (mut a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let b = aprovar_sem_rede(&a, &ana, &temp("com14-cont-b"), "Caixa 2");
    nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).unwrap();
    let copia = crate::backup::fazer(&ca, false).unwrap().arquivo;
    let nota = nf::criar_rascunho(&a.conn, &a.dispositivo, &ana, 2, 65, 7, None, 100, "", "").unwrap();
    a.conn.execute("UPDATE nota_fiscal SET estado='contingencia' WHERE id=?1", [&nota]).unwrap();
    crate::backup::restaurar(&mut a.conn, Some(&ca), &copia, false, "1234").unwrap();
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ana);
    let lista = ok(&mut s, "fiscal_series_locais", json!({}));
    let serie = &lista["series"][0];
    let r = chamar(&mut s, "fiscal_serie_transferir", json!({"serie":serie,"destino":b.dispositivo}));
    assert_eq!(r["ok"], false);
    assert_eq!(serie["pendentes"], 1);
}

#[test]
fn com14_restauracao_do_mesmo_rascunho_nao_libera_descarte_nem_serie() {
    use crate::nota_fiscal as nf;
    let _vez = crate::backup::testes::um_por_vez();
    let ca = temp("com14-mesma-a");
    let (mut a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let b = aprovar_sem_rede(&a, &ana, &temp("com14-mesma-b"), "Caixa 2");
    let id = nf::criar_rascunho(&a.conn, &a.dispositivo, &ana, 2, 65, 7, None, 100, "", "").unwrap();
    let copia = crate::backup::fazer(&ca, false).unwrap().arquivo;
    nf::marcar_enviada(&a.conn, &ana, &id).unwrap();
    let depois = crate::backup::fazer(&ca, false).unwrap().arquivo;
    let retrato = |a: &Banco| {
        a.conn.query_row(
            "SELECT estado,numero,(SELECT COUNT(*) FROM nota_fiscal_evento WHERE nota_id=?1) FROM nota_fiscal WHERE id=?1",
            [&id], |r| Ok((r.get::<_,String>(0)?,r.get::<_,i64>(1)?,r.get::<_,i64>(2)?))
        ).unwrap()
    };
    let original = retrato(&a);
    assert_eq!(original, ("enviada".to_owned(), 1, 2));
    for arquivo in [copia, depois] {
        crate::backup::restaurar(&mut a.conn, Some(&ca), &arquivo, false, "1234").unwrap();
        assert_eq!(retrato(&a), original);
        assert!(nf::descartar(&a.conn, &ana, &id).is_err());
        let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut s, &ana);
        let lista = ok(&mut s, "fiscal_series_locais", json!({}));
        let r = chamar(&mut s, "fiscal_serie_transferir", json!({"serie":lista["series"][0],"destino":b.dispositivo}));
        assert_eq!(r["ok"], false);
    }
}

#[test]
fn com14_so_o_gerente_transfere_na_origem_e_leva_a_numeracao() {
    use crate::nota_fiscal as nf;
    let ca = temp("com14-a");
    let (a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut b = aprovar_sem_rede(&a, &ana, &temp("com14-b"), "Caixa 2");
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ana);
    nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).unwrap();
    config::gravar(&a.conn, &nf::chave_do_contador(1, 65, 7), "41").unwrap();
    config::gravar(&a.conn, &nf::chave_do_piso(2, 65, 7), "86").unwrap();
    let op = ok(&mut s, "fiscal_series_locais", json!({}));
    assert_eq!(op["destinos"][0]["dispositivo"], b.dispositivo);
    let serie = &op["series"][0];
    assert_eq!(serie["ultimos"], json!([41, 86]));
    let pedido = json!({"serie":serie,"destino":b.dispositivo});
    let enviar = |s: &mut Servico| chamar(s, "fiscal_serie_transferir", pedido.clone());
    let x =
        ok(&mut s, "usuario_salvar", json!({"nome":"Teste","ativo":true,"senha":"caixa-1111","senha2":"caixa-1111"}));
    ok(&mut s, "sair", json!({}));
    ok(&mut s, "entrar", json!({"id":x["id"],"senha":"caixa-1111"}));
    assert_eq!(enviar(&mut s)["campo"], "gerente");
    ok(&mut s, "sair", json!({}));
    entrar(&mut s, &ana);
    let nota = nf::criar_rascunho(&a.conn, &a.dispositivo, &ana, 2, 65, 7, None, 100, "", "").unwrap();
    for estado in ["rascunho", "enviada", "rejeitada", "nao_recebida", "desconhecida", "contingencia"] {
        a.conn.execute("UPDATE nota_fiscal SET estado=?1 WHERE id=?2", [estado, &nota]).unwrap();
        assert_eq!(enviar(&mut s)["ok"], false, "{estado}");
        let atual = ok(&mut s, "fiscal_series_locais", json!({}));
        assert_eq!(atual["series"][0]["pendentes"], 1);
        let com_pendencia = json!({"serie":atual["series"][0],"destino":b.dispositivo});
        assert_eq!(chamar(&mut s, "fiscal_serie_transferir", com_pendencia)["ok"], false, "{estado}");
        assert_eq!(nf::estacao_da_serie(&a.conn, 65, 7).unwrap().unwrap().0, a.dispositivo);
    }
    a.conn.execute("UPDATE nota_fiscal SET estado='descartada' WHERE id=?1", [&nota]).unwrap();
    let mut alterado = pedido.clone();
    alterado["destino"] = json!("caixa-nao-autorizado");
    assert_eq!(chamar(&mut s, "fiscal_serie_transferir", alterado)["ok"], false);
    let mut alterado = pedido.clone();
    alterado["serie"]["ultimos"][1] = json!(42);
    assert_eq!(chamar(&mut s, "fiscal_serie_transferir", alterado)["ok"], false);
    let r = enviar(&mut s);
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(enviar(&mut s)["ok"], false);
    let registros: i64 = a
        .conn
        .query_row(
            "SELECT COUNT(*) FROM auditoria WHERE acao='fiscal.serie_transferida' AND usuario_id=?1
         AND detalhes LIKE '%41%' AND detalhes LIKE '%86%'",
            [&ana],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(registros, 1);
    assert!(nf::reservar_serie(&a.conn, &a.dispositivo, 65, 7).is_err());
    super::testes_precos_na_troca::levar(&a, &mut b);
    assert_eq!(nf::estacao_da_serie(&b.conn, 65, 7).unwrap().unwrap().0, b.dispositivo);
    for (ambiente, proximo) in [(1, 42), (2, 87)] {
        let n = nf::criar_rascunho(&b.conn, &b.dispositivo, &ana, ambiente, 65, 7, None, 100, "", "").unwrap();
        nf::marcar_enviada(&b.conn, &ana, &n).unwrap();
        assert_eq!(nf::para_enviar(&b.conn, &n).unwrap().numero, proximo);
    }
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
        // 024 T005 (N10): quem gerou o convite fica sabendo, em qualquer tela.
        let avisos = ok(&mut sa, "avisos_do_dia", json!({}));
        let id = format!("caixa_entrou.{disp_b}");
        let entrou = avisos.as_array().unwrap().iter().find(|a| a["id"] == id).expect("o recado do caixa que entrou");
        assert_eq!(entrou["frase"], "Caixa Novo entrou na loja.");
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
    crate::juncao::desistir_da_juncao(&mut b.conn).unwrap();
    assert!(!crate::loja::juntando(&b.conn).unwrap());

    let loja = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&loja, "Caixa 1", "1234");
    let lr = guardado::raiz(&loja.conn).unwrap().unwrap();
    let mut n = Banco::em_memoria().unwrap();
    assert_eq!(guardado::fixar_raiz(&n.conn, &lr).unwrap(), guardado::Fixacao::Fixada);
    assert!(crate::loja::juntando(&n.conn).unwrap(), "só com a linha-raiz, também está entrando");
    // Revisão 24, B3: o que a viagem do registro anotou de um caixa da loja também sai.
    let de = format!("{}:caixa-a", crate::sync::CHAVE_P4_DESCONHECIDOS);
    config::gravar(&n.conn, "p4_registro_visto:caixa-a", &rotulo(3)).unwrap();
    config::gravar(&n.conn, &de, "4").unwrap();
    crate::juncao::desistir_da_juncao(&mut n.conn).unwrap();
    assert_eq!(guardado::raiz(&n.conn).unwrap(), None, "a desistência tirou a linha-raiz");
    assert_eq!(config::ler(&n.conn, "p4_registro_visto:caixa-a").unwrap(), None);
    assert_eq!(config::ler(&n.conn, &de).unwrap(), None);
    assert_eq!(crate::sync::p4_desconhecidos(&n.conn).unwrap(), 0, "o aviso some");
}

/// 010 (T020, P3; a mutação L12): o computador que entrou pelo convite da Beta recebeu o item `livres` com o registro
/// da entrada; a desistência o tira junto com a linha-raiz (a `loja_livres` fica vazia).
#[test]
fn t020_a_desistencia_tira_o_livres() {
    let loja = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&loja, "Caixa 1", "1234");
    let lr = guardado::raiz(&loja.conn).unwrap().unwrap();
    let r = ingresso::registro_da_entrada(&loja.conn, &lr).unwrap();
    assert_eq!(r.livres.len(), 1, "a loja nasce com o item");
    let mut n = Banco::em_memoria().unwrap();
    ingresso::aplicar_entrada(&n.conn, &r).unwrap();
    let linhas = |b: &Banco| -> i64 { b.conn.query_row("SELECT COUNT(*) FROM loja_livres", [], |l| l.get(0)).unwrap() };
    assert_eq!(linhas(&n), 1, "a entrada guardou o item");
    crate::juncao::desistir_da_juncao(&mut n.conn).unwrap();
    assert_eq!(guardado::raiz(&n.conn).unwrap(), None);
    assert_eq!(linhas(&n), 0, "a desistência tirou o item");
}

/// P5 pela tela (§6, I2): numa loja da Beta, retirar um caixa pede a senha de um gerente; a retirada assinada o tira (a
/// lista mostra "retirado" e a troca o recusa). O bloqueio de antes (`caixa_retirado:`) não conta; e este computador não
/// retira a si mesmo. (T006b, P4: o "Readmitir" saiu; a volta é por convite.)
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
    // Revisão 34, B-30: o aviso diz quantos saíram e por que este computador ficou.
    assert_eq!(
        r["aviso"],
        // T023 (parecer 111, B-8): "continua na loja", e não "ficou".
        "2 computadores saíram da loja. Este computador continua na loja: ele não retira a si mesmo. Para retirá-lo, \
         use outro computador da loja.",
        "este computador continua: {r}"
    );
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
/// (T006b: a loja sem a linha-raiz não existe mais na Beta, P3/P5; a `backup_publica` nem sai da origem, P6.)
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

    // T006b (P6): a `backup_publica` que chegar (de um caixa antigo, ou forjada) é descartada na chegada, sem virar
    // pendência: ela não é mais configuração da loja, e a Beta ainda a descarta de propósito.
    let injetada = crate::sync::Alteracao {
        seq: 1,
        id: crate::tempo::novo_id(),
        tabela: "config".into(),
        chave: json!(["backup_publica"]).to_string(),
        operacao: "gravar".into(),
        dados: Some(json!({ "chave": "backup_publica", "valor": "chave-injetada" }).to_string()),
        dispositivo: a.dispositivo.clone(),
        quando: crate::tempo::agora(),
        base: None,
        ordem: 1,
        historia: None,
        compactada: false,
        operacao_id: None,
        marca: Default::default(),
        incompativel: None,
    };
    crate::sync::aplicar(&mut b.conn, std::slice::from_ref(&injetada)).unwrap();
    assert_eq!(config::ler(&b.conn, "backup_publica").unwrap(), antes.1, "a injetada não entra");
    let pendencias: i64 = b
        .conn
        .query_row(
            "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND alteracao_id = ?1",
            [&injetada.id],
            |linha| linha.get(0),
        )
        .unwrap();
    assert_eq!(pendencias, 0, "a alteração descartada não vira pendência");
    // 010 (T020, §10.6 item 12; M-1): a `gerente_livres` que chega pela troca comum (de um caixa autorizado) também é
    // descartada: as ações livres são o item assinado do registro.
    let antes_livres = config::ler(&b.conn, "gerente_livres").unwrap();
    let livres_injetada = crate::sync::Alteracao {
        id: crate::tempo::novo_id(),
        chave: json!(["gerente_livres"]).to_string(),
        dados: Some(json!({ "chave": "gerente_livres", "valor": "estornar,financeiro" }).to_string()),
        ..injetada.clone()
    };
    crate::sync::aplicar(&mut b.conn, std::slice::from_ref(&livres_injetada)).unwrap();
    assert_eq!(config::ler(&b.conn, "gerente_livres").unwrap(), antes_livres, "a injetada não entra");

    // E a origem nem emite a `backup_publica` (o lote está completo: a ausência não é paginação).
    let (lista_origem, tem_mais) = crate::sync::alteracoes_desde(&a.conn, 0, 10_000_000).unwrap();
    assert!(!tem_mais, "o lote da origem está completo");
    let tem_chave = |c: &str| {
        let chave = json!([c]).to_string();
        lista_origem.iter().any(|alt| alt.tabela == "config" && alt.chave == chave)
    };
    assert!(tem_chave("loja_nome"), "a alteração permitida de loja_nome aparece no lote");
    assert!(!tem_chave("backup_publica"), "a Beta não emite backup_publica");
    assert!(!tem_chave("loja_id"), "a Beta não emite loja_id (P5: a loja é a da linha-raiz)");
}

/// BUG-20261130-RESB: numa loja da Beta, o resumo das tabelas não compara o que a chegada descarta de propósito (a
/// `config.loja_id`, a `config.backup_publica`, os `caixa_retirado:` e a `usuario.backup_acesso`): dois computadores em
/// dia têm o mesmo resumo (antes, a "Conferência entre caixas" acusava uma diferença a cada comparação). O resto
/// continua comparado.
#[test]
fn beta_o_resumo_nao_compara_o_que_a_chegada_descarta() {
    use crate::faixas::para_testes::receber;
    let a = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1234");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    // 010 (T018): os dois como o programa os deixa: A com o marcador na linha da Ana (o passo único, como ao abrir) e
    // B com o registro de A (sem a conta da Ana, a linha dela chegaria sem gerente, pelo desenho A §8.2).
    let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&a.conn).unwrap();
    let estado = guardado::contas(&a.conn, &lr).unwrap();
    guardado::refazer_usuarios(&a.conn, &estado).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    guardado::fixar_raiz(&b.conn, &lr).unwrap();
    guardado::aplicar(&b.conn, &lr, &criacoes, &eventos, &[], &[]).unwrap();
    receber(&mut b, &a);
    config::gravar(&a.conn, "loja_id", "loja-falsa").unwrap();
    config::gravar(&a.conn, "backup_publica", "chave-falsa").unwrap();
    config::gravar(&a.conn, "caixa_retirado:disp-b", r#"{"nome":"B"}"#).unwrap();
    a.conn
        .execute(
            "UPDATE usuario SET backup_acesso = 'falso', atualizado_em = ?2 WHERE id = ?1",
            params![ana, crate::tempo::agora()],
        )
        .unwrap();
    receber(&mut b, &a);
    let (ra, rb) = (resumo_das_tabelas(&a.conn).unwrap(), resumo_das_tabelas(&b.conn).unwrap());
    assert_eq!(ra["config"], rb["config"], "a config que a chegada descarta não entra no resumo");
    assert_eq!(ra["usuario"], rb["usuario"], "nem a coluna do acesso ao backup");
    // O resto continua comparado: um ajuste da loja mexido por fora (sem passar pela troca) muda o resumo.
    b.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
    config::gravar(&b.conn, "loja_nome", "Mexido à mão").unwrap();
    b.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
    assert_ne!(resumo_das_tabelas(&b.conn).unwrap()["config"], ra["config"]);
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
    // T006b (de `p4_anuncio_assinado_vira_par_so_de_caixa_aprovado`): a repetição, a chave não aprovada, outra loja e o
    // próprio anúncio não viram par.
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &certo, &mut rep), None, "o mesmo anúncio de novo é repetição");
    let estranho = crate::troca::protocolo4::Identidade::gerar().unwrap();
    let nao_aprovado = anuncio::montar_beta(&estranho, &ctx.loja, &lr.resumo(), 4242, agora_ms()).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &nao_aprovado, &mut rep), None, "chave não aprovada");
    let outra_loja = anuncio::montar_beta(&outro, "outra-loja", &lr.resumo(), 4242, agora_ms() + 1).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &outra_loja, &mut rep), None, "outra loja");
    let meu = p4::pacote_de_anuncio(&ctx, 4243).unwrap();
    assert_eq!(anuncio::abrir(&meu, agora_ms()).unwrap().raiz, Some(lr.resumo()), "este computador anuncia a versão 2");
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &meu, &mut rep), None, "o próprio anúncio");
}

/// 024 T003 (`04` §3.1): o caixa da loja que ainda não foi aprovado e ouve outro caixa dela na rede. O aviso diz o que
/// falta e o botão leva ao campo do convite. Sem ouvir ninguém, com a troca desligada ou já aprovado, não aparece.
#[test]
fn t003_o_aviso_do_caixa_que_precisa_do_convite() {
    use crate::servico::avisos;
    use crate::troca::protocolo4::{anuncio, hex, Identidade};
    let caminho = temp("024-aprovar");
    let (b, _) = loja_beta_em_arquivo(&caminho, "Caixa 2");
    let aviso = || avisos::do_dia(&b.conn).unwrap().into_iter().find(|a| a.id == "p4.aprovar_este_caixa");
    // A identidade deste caixa é outra, que o gerente ainda não aprovou.
    let aprovada = config::ler(&b.conn, "p4_chave_publica").unwrap().unwrap();
    let nova = Identidade::gerar().unwrap();
    config::gravar(&b.conn, "p4_chave_publica", &hex(&nova.publica())).unwrap();
    assert!(aviso().is_none(), "nenhum caixa da loja por perto");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let outro = Identidade::gerar().unwrap();
    let anuncio = anuncio::montar_beta(&outro, &lr.loja_id, &lr.resumo(), 4242, agora_ms()).unwrap();
    p4::guardar_ouvido(&caminho, "10.0.0.3".parse().unwrap(), &anuncio);

    let a = aviso().expect("ouviu um caixa da loja e não está aprovado");
    assert_eq!(a.frase, "Este caixa precisa do convite de um gerente.");
    assert_eq!((a.classe.as_str(), a.grave, a.parado), (avisos::ACAO, false, true));
    let botoes: Vec<_> = a
        .botoes
        .iter()
        .map(|b| [&b.nome, &b.acao, &b.funcao, &b.secao, &b.vista, &b.alvo].map(String::as_str))
        .collect();
    assert_eq!(botoes, [["Usar o convite", "abrir", "configuracoes", "caixas", "aprovacao_pendente", "convite"]]);
    assert_eq!((a.assunto.as_str(), a.juntos.is_none(), a.marca.as_str()), ("p4.aprovar_este_caixa", true, ""));

    salvar_ajustes(&b.conn, false, "").unwrap();
    assert!(aviso().is_none(), "com a troca desligada, ninguém precisa do convite");
    salvar_ajustes(&b.conn, true, "").unwrap();
    assert!(aviso().is_some());
    config::gravar(&b.conn, "p4_chave_publica", &aprovada).unwrap();
    assert!(aviso().is_none(), "aprovado, o aviso sai sozinho");
}

/// P9 (§6): dois computadores da Beta trocam dados pelo canal autenticado, nos dois sentidos.
#[test]
fn beta_dois_computadores_trocam_dados() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("beta-dois-a");
        cliente(&a, &ua, "Cliente do Caixa 1");
        let (cb, _sb, mut mb, pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "beta-dois-b");
        let b = Banco::abrir(&cb).unwrap();
        assert!(tem_cliente(&b, "Cliente do Caixa 1"), "o caixa 2 recebeu");
        assert!(tem_usuarios(&b) > 0, "e os usuários");
        // A identidade continua obrigatória, mas não se distribuem mais faixas.
        let mut b2 = Banco::abrir(&cb).unwrap();
        let ctx_b = p4::contexto(&b2.conn, &cb);
        assert!(ctx_b.is_some());
        let alvo_a: std::net::SocketAddr = format!("127.0.0.1:{pt_a}").parse().unwrap();
        assert!(!crate::faixas::precisa(&b2.conn).unwrap());
        let erro = super::cliente::pedir_faixa(&mut b2.conn, &alvo_a, None, ctx_b.as_ref(), &a.dispositivo)
            .unwrap_err()
            .to_string();
        assert!(erro.contains("não distribui"), "{erro}");
        drop(b2);
        cliente(&b, &ua, "Cliente do Caixa 2");
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), pt_a).expect("o caixa 1 puxa do caixa 2");
        assert!(tem_cliente(&a, "Cliente do Caixa 2"), "o caixa 1 recebeu");
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mb.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// 017 (T008) pela rede: a conta nova que substitui a da Bia chega ao outro computador, com o nome; a de antes chega como
/// "Bia (antiga)". E, se o nome de antes voltar ao cadastro antigo depois disso, a troca seguinte põe o "(antiga)" de volta,
/// mesmo quando ela não traz nenhuma mudança.
#[test]
fn f017_a_conta_que_substitui_pela_rede() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("f017-subst-a");
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let bia = json!({ "nome": "Bia", "senha": "vitrine-77", "senha2": "vitrine-77", "ativo": true, "gerente": true,
                          "senha_gerente": "1234" });
        let bia = ok(&mut sa, "usuario_salvar", bia)["id"].as_str().unwrap().to_string();
        drop(sa);
        let (cb, _sb, mut mb, _) = caixa_2_da_loja(&ca, &ua, pt_a, "f017-subst-b");
        let b = Banco::abrir(&cb).unwrap();
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let nome = |b: &Banco, id: &str| crate::usuarios::buscar(&b.conn, id).unwrap().nome;
        assert_eq!(nome(&b, &bia), "Bia", "a pré-condição");
        let lista = ok(&mut sa, "usuarios_listar", json!({}));
        let conta = lista.as_array().unwrap().iter().find(|u| u["id"] == *bia).unwrap()["contaParaSubstituir"].clone();
        let d = json!({ "contaAntiga": conta, "nome": "Bia", "senhaNova": "porteira-31", "senhaNova2": "porteira-31",
                        "senha": "1234" });
        let nova = ok(&mut sa, "gerente_criar_substituta", d)["id"].as_str().unwrap().to_string();
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("o computador 2 recebe");
        for x in [&a, &b] {
            assert_eq!(nova, bia);
            assert_eq!(nome(x, &bia), "Bia");
            use crate::troca::protocolo4::acao::{abrir, Quem};
            assert!(abrir(&x.conn, "porteira-31", Quem::SoDoUsuario(&bia)).is_ok());
            assert!(abrir(&x.conn, "vitrine-77", Quem::SoDoUsuario(&bia)).is_err());
        }
        // Um computador que ainda não sabia da substituta mexeu por último na ficha da antiga.
        b.conn.execute("UPDATE usuario SET nome = 'Bia' WHERE id = ?1", [&bia]).unwrap();
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("a troca seguinte");
        assert_eq!(nome(&b, &bia), "Bia");
        assert_eq!(b.conn.query_row("SELECT COUNT(*) FROM sync_conflito", [], |l| l.get::<_, i64>(0)).unwrap(), 0);
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mb.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// A saída por falta de uso pela rede: ela chega ao outro computador, que tira a conta também; e a conta que tinha sido usada
/// lá, sem que este soubesse, fica nos dois.
#[test]
fn a_saida_por_falta_de_uso_pela_rede() {
    use crate::cadastros::sem_uso::{self, Marca, HOJE_DE_TESTE};
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("sem-uso-a");
        // O dia 180 é o de hoje: o motor de cada computador, que troca dados sozinho, olha o relógio de verdade.
        let dia = |n: i64| -> String {
            let sql = "SELECT date('now', 'localtime', ?1)";
            a.conn.query_row(sql, [format!("-{} days", 180 - n)], |l| l.get(0)).unwrap()
        };
        let no_dia = |n: i64| HOJE_DE_TESTE.with(|h| *h.borrow_mut() = Some(dia(n)));
        no_dia(0);
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let [bia, caio] = ["Bia", "Caio"].map(|nome| {
            let d =
                json!({ "nome": nome, "senha": "vitrine-77", "senha2": "vitrine-77", "ativo": true, "gerente": false });
            ok(&mut sa, "usuario_salvar", d)["id"].as_str().unwrap().to_string()
        });
        drop(sa);
        let (cb, _sb, mut mb, pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "sem-uso-b");
        let b = Banco::abrir(&cb).unwrap();
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), pt_a).expect("o computador 1 recebe do 2");
        // Os dois ficam sem se falar até a hora de cada troca.
        assert!(ma.encerrar(Duration::from_secs(20)) && mb.encerrar(Duration::from_secs(20)));
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let ativo = |x: &Banco, id: &str| crate::usuarios::buscar(&x.conn, id).unwrap().ativo;

        for n in 165..=180 {
            no_dia(n);
            let em = format!("{}T15:00:00Z", dia(n));
            assert_eq!(a.conn.execute("UPDATE sync_par SET sincronizado_em = ?1, completo_em = ?1", [em]).unwrap(), 1);
            assert!(ativo(&a, &bia) && ativo(&a, &caio), "dia {n}");
            ok(&mut sa, "backup_automatico", json!({}));
        }
        assert_eq!([&bia, &caio].map(|id| ativo(&a, id)), [false, false], "ninguém usou nenhuma das duas");
        assert_eq!([&bia, &caio].map(|id| ativo(&b, id)), [true, true], "a pré-condição");

        // No 2, que ainda não sabe da saída, a ficha dela mudou: chega a mudança, e ela não volta.
        crate::usuarios::definir_comissao(&b.conn, &bia, "5").unwrap();
        let (mut mb, pt_b) = motor(&cb);
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), 0).expect("o computador 1 recebe a ficha");
        assert!(mb.encerrar(Duration::from_secs(20)));
        let dela = crate::usuarios::buscar(&a.conn, &bia).unwrap();
        assert_eq!((dela.comissao.as_str(), dela.ativo), ("5", false));

        // O Caio tinha entrado no computador 2, e o 1 não sabia.
        no_dia(178);
        sem_uso::marcar(&b.conn, &caio, Marca::Uso).unwrap();
        no_dia(180);
        let (mut ma, pt_a) = motor(&ca);
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("o computador 2 recebe a saída");
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert_eq!([&bia, &caio].map(|id| ativo(&b, id)), [false, true], "no 2 só sai quem não foi usado em nenhum");
        let (mut mb, pt_b) = motor(&cb);
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), 0).expect("o computador 1 recebe o uso");
        assert!(mb.encerrar(Duration::from_secs(20)));
        assert_eq!([&bia, &caio].map(|id| ativo(&a, id)), [false, true], "o uso que chegou depois desfaz a saída");
        for x in [&a, &b] {
            assert_eq!(x.conn.query_row("SELECT COUNT(*) FROM sync_conflito", [], |l| l.get::<_, i64>(0)).unwrap(), 0);
        }
    })
    .join()
    .unwrap();
}

/// A diferença entre os relógios fica guardada a cada troca, com o sinal (a mais: o outro está adiantado), e volta a zero
/// quando o relógio dele é acertado. É ela que segura as saídas por falta de uso.
#[test]
fn a_diferenca_do_relogio_do_outro_computador_fica_guardada() {
    use crate::troca::protocolo4::{hex, Identidade};
    thread::spawn(|| {
        let ca = temp("relogio-do-outro");
        let (a, u) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let outro = Identidade::gerar().unwrap();
        aprovar_de_mentira(&a, &u, outro.publica(), "dv", "Caixa 2");
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let so_a: std::collections::HashSet<_> =
            [p4::identidade_deste_caixa(&ca).unwrap().identidade.publica()].into_iter().collect();
        for dias in [3, -3, 0] {
            let ouvinte = TcpListener::bind("127.0.0.1:0").unwrap();
            let porta = ouvinte.local_addr().unwrap().port();
            let fim = AtomicBool::new(false);
            thread::scope(|e| {
                let servidor = e.spawn(|| loop {
                    let Ok((s, _)) = ouvinte.accept() else { return };
                    if fim.load(Ordering::SeqCst) {
                        return;
                    }
                    let Ok(mut c) = canal::aceitar_autorizado(s, &outro, &so_a, Duration::from_secs(30), None) else {
                        continue;
                    };
                    while c.receber_json(TAMANHO_PEDIDO, Duration::from_secs(30), None).is_ok() {
                        let agora = agora_ms() + dias * 86_400_000;
                        let resposta = json!({ "protocolo": PROTOCOLO, "dispositivo": "dv", "nome": "Caixa 2",
                                               "alteracoes": [], "temMais": false, "agoraMs": agora, "geracao": "g",
                                               "seqMaxima": 0, "esquema": estrutura::versao_da_estrutura(),
                                               "recursos": RECURSOS, "loja": lr.loja_id, "novo": false,
                                               "raiz": hex(&lr.resumo()) });
                        if c.enviar_json(&resposta, Duration::from_secs(30), None).is_err() {
                            break;
                        }
                    }
                });
                let r = puxar(&ca, &format!("127.0.0.1:{porta}"), 0);
                fim.store(true, Ordering::SeqCst);
                let _ = TcpStream::connect(("127.0.0.1", porta));
                servidor.join().unwrap();
                r.expect("a troca com o outro computador");
            });
            let sql = "SELECT relogio_ms FROM sync_par WHERE dispositivo = 'dv'";
            let guardada: i64 = a.conn.query_row(sql, [], |l| l.get(0)).unwrap();
            assert!((guardada - dias * 86_400_000).abs() < 60_000, "{dias} dias de diferença: guardou {guardada}");
        }
    })
    .join()
    .unwrap();
}

/// P9 (§6, H1, I1): o caixa 2 perde a identidade e gera outra; faz uma venda sem rede (aqui, um cadastro). O caixa 1
/// recusa o convite enquanto a identidade antiga (o fantasma) está autorizada; retirado o fantasma, o caixa 2 volta
/// pelo convite (como computador que já é da loja) e volta a trocar, sem perder o que fez sem rede. Com
/// `retirado_antes`, o gerente tinha retirado o caixa 2 inteiro antes: não há fantasma, e ele volta do mesmo jeito.
fn identidade_perdida_volta_pelo_convite(nome: &str, retirado_antes: bool, alternativa: bool) {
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
    cliente(&b, &ua, "Venda sem rede");
    drop(b);
    entrar(&mut sb, &ua);
    let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
    let conv = ok(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa 2", "senha": "1234" }));
    let texto = conv["convite"].as_str().unwrap().to_string();
    let r = if alternativa && retirado_antes {
        use crate::troca::protocolo4::anuncio;
        let (mut escuta, pt_b) = motor(&cb);
        let (_, pu_b) = escuta.portas(Duration::from_secs(10)).unwrap();
        let ip = std::net::Ipv4Addr::LOCALHOST;
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let id = p4::identidade_deste_caixa(&ca).unwrap();
        let pacote =
            |porta| anuncio::montar_beta(&id.identidade, &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap();
        let ocupado = std::net::TcpListener::bind((ip, 0)).unwrap();
        let antigo = pacote(ocupado.local_addr().unwrap().port());
        p4::guardar_ouvido(&cb, ip.into(), &antigo);
        let novo = pacote(pt_a);
        let envio = thread::spawn(move || {
            let s = UdpSocket::bind((ip, 0)).unwrap();
            ocupado.set_nonblocking(true).unwrap();
            let inicio = Instant::now();
            let mut vezes = 0;
            let mut retida = None;
            while inicio.elapsed() < Duration::from_secs(2) {
                if let Ok((conexao, _)) = ocupado.accept() {
                    vezes += 1;
                    if vezes == 1 {
                        retida = Some(conexao);
                    }
                }
                if vezes > 0 && inicio.elapsed() < Duration::from_millis(1200) {
                    s.send_to(&antigo, (ip, pu_b)).unwrap();
                    s.send_to(&novo, (ip, pu_b)).unwrap();
                }
                if inicio.elapsed() > Duration::from_millis(550) {
                    retida.take();
                }
                thread::sleep(Duration::from_millis(50));
            }
            vezes
        });
        crate::portatil::PORTAS_DE_TESTE.set(Some((pt_b, pu_b)));
        let resp = chamar(&mut sb, "p4_aprovar_este_caixa", json!({ "convite": texto, "enderecos": "" }));
        crate::portatil::PORTAS_DE_TESTE.set(None);
        let tentativas = envio.join().unwrap();
        assert!(escuta.encerrar(Duration::from_secs(20)));
        assert_eq!(tentativas, 1, "repetiu a rota antiga ao consumir os anúncios do motor");
        resp
    } else {
        let mut enderecos = format!("127.0.0.1:{pt_a}");
        if alternativa {
            let inativo = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            enderecos.push_str(&format!(", {}", inativo.local_addr().unwrap()));
        }
        chamar(&mut sb, "p4_aprovar_este_caixa", json!({ "convite": texto, "enderecos": enderecos }))
    };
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
    assert!(tem_cliente(&a, "Venda sem rede"), "nada do que foi feito sem rede se perdeu");
    assert!(!super::servidor::retirado(&a.conn, &disp_b).unwrap(), "o caixa 2 não vale mais como retirado");
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert!(mb.encerrar(Duration::from_secs(20)));
}

#[test]
fn beta_identidade_perdida_volta_pelo_convite() {
    thread::spawn(|| identidade_perdida_volta_pelo_convite("beta-perdida", false, false)).join().unwrap();
}

#[test]
fn beta_identidade_perdida_do_caixa_retirado_volta_pelo_convite() {
    thread::spawn(|| identidade_perdida_volta_pelo_convite("beta-perdida-ret", true, false)).join().unwrap();
}

#[test]
fn tro11_recuperacao_preserva_o_aviso_confirmado_com_outro_endereco_inativo() {
    identidade_perdida_volta_pelo_convite("tro11-confirmado", false, true);
}

#[test]
fn tro11_recuperacao_ouve_o_anuncio_pelo_motor_que_ja_usa_a_porta() {
    identidade_perdida_volta_pelo_convite("tro11-motor", true, true);
}

/// T006b (D15): o servidor da Beta só atende quem fala o protocolo 4 (o aperto de mão TLS). Uma conexão com outra
/// coisa (um caixa antigo, com a cifra da senha da rede) é fechada calada, sem receber nada; e a loja continua
/// atendendo pelo P4.
#[test]
fn beta_o_servidor_so_atende_o_protocolo_4() {
    thread::spawn(|| {
        use std::io::{Read, Write};
        let (_ca, _a, _ua, mut ma, pt_a) = loja_beta_servindo("beta-so-p4-a");
        let mut s = std::net::TcpStream::connect(("127.0.0.1", pt_a)).unwrap();
        s.write_all(b"RST3\x00\x00\x00\x10um pedido antigo qualquer").unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut b = Vec::new();
        // Fechada calada (fim de arquivo) ou cortada: nos dois casos, nada chega.
        let _ = s.read_to_end(&mut b);
        assert!(b.is_empty(), "o servidor respondeu {} bytes a quem não fala o P4", b.len());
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
        salvar_ajustes(&a.conn, true, "").unwrap();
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
    // T009, P4 (B-11 da revisão 16): sem a linha-raiz aqui, a recusa quer dizer que este computador perdeu o registro
    // da loja, e não que o outro é de outra loja.
    let recusa = json!({ "recusado": crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA });
    assert_eq!(super::cliente::recusa_de_outra_loja(None, &recusa), Some(crate::loja::TEXTO_SEM_O_REGISTRO_DA_LOJA));
    assert_eq!(
        super::cliente::recusa_de_outra_loja(Some(&minha), &recusa),
        Some(crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA)
    );
    assert_eq!(super::cliente::recusa_de_outra_loja(None, &json!({ "raiz": "00" })), None, "sem recusa, segue");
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

/// N-3 da revisão 21: sem conseguir ler a linha-raiz (o banco ocupado), o `tem_raiz_fixada` diz "tem" (falha fechada);
/// com o banco livre e sem linha-raiz, "não tem".
#[test]
fn beta_sem_ler_a_linha_raiz_o_tem_raiz_falha_fechado() {
    let caminho = temp("beta-raiz-fechada");
    let ler = rusqlite::Connection::open(&caminho).unwrap();
    ler.execute_batch(
        "PRAGMA journal_mode = DELETE;
         CREATE TABLE config (chave TEXT PRIMARY KEY, valor TEXT);
         CREATE TABLE loja_raiz (id INTEGER PRIMARY KEY, json TEXT, recebido_em TEXT);",
    )
    .unwrap();
    ler.busy_timeout(Duration::from_millis(0)).unwrap();
    assert!(!p4::tem_raiz_fixada(&ler), "livre e sem linha-raiz");
    let trava = rusqlite::Connection::open(&caminho).unwrap();
    trava.execute_batch("BEGIN EXCLUSIVE").unwrap();
    assert!(p4::tem_raiz_fixada(&ler), "sem ler, conta como \"tem\"");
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

/// B-7 (revisões 18 e 21; T006b, P5): um computador com usuários e sem a linha-raiz não entra numa loja da Beta pelo
/// convite como "computador que já é da loja", nem quando a `config.loja_id` dele é igual à da loja do convite: ele
/// não adota a linha-raiz do convite (a loja dele é só a da linha-raiz, e ele não tem).
#[test]
fn beta_computador_sem_linha_raiz_nao_adota_a_do_convite() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("beta-b7-a");
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let cb = temp("beta-b7-b");
        let b = Banco::abrir(&cb).unwrap();
        let ub = crate::faixas::para_testes::configurar(&b, "Caixa B", 0);
        config::gravar(&b.conn, "loja_id", &lr.loja_id).unwrap();
        drop(b);
        let mut sb = Servico::abrir_para_teste(&cb, false).unwrap();
        entrar(&mut sb, &ub);
        let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
        let texto = convite_da_loja(&ca, &ua, &codigo);
        let r = chamar(
            &mut sb,
            "p4_aprovar_este_caixa",
            json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }),
        );
        assert_eq!(r["ok"], false, "o computador sem a linha-raiz não entra como computador da loja: {r}");
        assert_eq!(r["erro"], p4::TEXTO_SEM_IDENTIDADE_DA_LOJA, "{r}");
        let b = Banco::abrir(&cb).unwrap();
        assert!(!guardado::tem_linha_raiz(&b.conn).unwrap(), "não adotou a linha-raiz do convite");
        assert!(ma.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// 010 (T020, §10.6 item 9; M-1): o item `livres` viaja pela troca real (como o portão do T008): depois de puxar, o
/// computador B tem o mesmo item escolhido e o mesmo resumo do registro que o A.
#[test]
fn t020_o_livres_viaja_pela_troca() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::Livres;
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("t020-a");
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let (cb, _sb, mut mb, _pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "t020-b");
        let ana = acao::abrir(&a.conn, "1234", Quem::SoDoUsuario(&ua)).unwrap();
        let item = Livres::assinar(
            &ana.par_loja().unwrap(),
            &ana.par_conta().unwrap(),
            ana.conta,
            &lr.loja_id,
            7,
            vec!["backup".into()],
            "2026-12-03T12:00:00Z",
        );
        let estado = guardado::contas(&a.conn, &lr).unwrap();
        guardado::aplicar_livres(&a.conn, &lr, &estado, std::slice::from_ref(&item)).unwrap();
        let b = Banco::abrir(&cb).unwrap();
        let em_b = |b: &Banco| guardado::livres(&b.conn, &lr, &guardado::contas(&b.conn, &lr).unwrap()).unwrap();
        assert_ne!(em_b(&b), Some(item.clone()), "antes, B não tem");
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("B puxa de A");
        assert_eq!(em_b(&b), Some(item), "o item viajou de A para B");
        assert_eq!(guardado::resumo_do_registro(&a.conn).unwrap(), guardado::resumo_do_registro(&b.conn).unwrap());
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mb.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// 010 (T008, P4; revisões 18 e 21: o portão da integração do ramo): a aprovação e a retirada **viajam pela troca**.
/// A (servindo) aprova um computador; B (o caixa 2 da loja) puxa de A e passa a conhecê-lo; B o retira (com a senha da
/// Ana); A puxa de B e passa a tê-lo como retirado. No fim, os dois registros têm o mesmo resumo, e uma troca a mais
/// não traz nada pendente.
#[test]
fn t008_aprovacao_e_retirada_viajam_pela_troca() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("t008-a");
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let (cb, mut sb, mut mb, pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "t008-b");
        let chave = [77u8; 32];
        aprovar_de_mentira(&a, &ua, chave, "disp-t008", "Caixa T008");
        let b = Banco::abrir(&cb).unwrap();
        assert!(!guardado::registro(&b.conn, &lr).unwrap().1.conhecidas.contains(&chave), "antes, B não conhece");
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("B puxa de A");
        assert!(guardado::registro(&b.conn, &lr).unwrap().1.autorizada(&chave), "a aprovação viajou de A para B");
        // T010 (B-11 da revisão 27): o pedido do registro leva a porta de B (aqui, 0), como o `puxar`; sem ela, A
        // aprenderia o caminho de B na porta padrão.
        let padrao = format!("127.0.0.1:{}", crate::portatil::portas().0);
        let na_padrao: i64 = a
            .conn
            .query_row("SELECT COUNT(*) FROM sync_endereco WHERE endereco = ?1", [&padrao], |l| l.get(0))
            .unwrap();
        assert_eq!(na_padrao, 0, "A não aprendeu B na porta padrão");
        // B retira o computador (com a senha da Ana).
        entrar(&mut sb, &ua);
        ok(&mut sb, "caixa_retirar", json!({ "dispositivo": "disp-t008", "motivo": "perdido", "senha": "1234" }));
        assert!(!guardado::registro(&b.conn, &lr).unwrap().1.autorizada(&chave));
        assert!(guardado::registro(&a.conn, &lr).unwrap().1.autorizada(&chave), "A ainda não sabe");
        puxar(&ca, &format!("127.0.0.1:{pt_b}"), 0).expect("A puxa de B");
        assert!(!guardado::registro(&a.conn, &lr).unwrap().1.autorizada(&chave), "a retirada viajou de B para A");
        assert_eq!(guardado::resumo_do_registro(&a.conn).unwrap(), guardado::resumo_do_registro(&b.conn).unwrap());
        // Em dia: o que o servidor diz a quem já tem o mesmo registro.
        let mut pedido = json!({});
        super::viagem::campos_do_pedido(&b.conn, "", &mut pedido).unwrap();
        let mut resposta = json!({});
        super::viagem::campos_da_resposta(&a.conn, &pedido, &mut resposta).unwrap();
        assert_eq!(resposta["registroPendente"], false, "{resposta}");
        assert_eq!(crate::sync::p4_desconhecidos(&b.conn).unwrap(), 0);
        assert!(ma.encerrar(Duration::from_secs(20)));
        assert!(mb.encerrar(Duration::from_secs(20)));
    })
    .join()
    .unwrap();
}

/// 010 (T008, P2): o servidor responde a página da cópia pedida; a cópia que mudou responde `mudou` (com a de agora);
/// a página que não existe é erro; o pedido de quem tem o mesmo resumo (ou já viu o dele) não fica pendente.
#[test]
fn t008_as_paginas_e_a_copia() {
    let a = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&a, "Caixa 1", "1234");
    aprovar_de_mentira(&a, &ana, [5; 32], "disp-p", "Caixa P");
    let meu = crate::troca::protocolo4::hex(&guardado::resumo_do_registro(&a.conn).unwrap());
    let r = super::viagem::responder_pagina(&a.conn, &json!({ "copia": meu, "pagina": 0 })).unwrap();
    assert_eq!((r["copia"].as_str(), r["paginas"].as_u64()), (Some(meu.as_str()), Some(1)));
    let itens = r["itens"].as_array().unwrap();
    assert!(itens.iter().any(|i| i[0] == "a"), "a aprovação está na página");
    assert!(itens.iter().any(|i| i[0] == "c") && itens.iter().any(|i| i[0] == "e"), "e as contas");
    let r = super::viagem::responder_pagina(&a.conn, &json!({ "copia": "velha", "pagina": 0 })).unwrap();
    assert_eq!((r["mudou"].as_bool(), r["copia"].as_str()), (Some(true), Some(meu.as_str())));
    assert!(super::viagem::responder_pagina(&a.conn, &json!({ "copia": meu, "pagina": 1 })).is_err());
    let pend = |pedido: Value| {
        let mut resposta = json!({});
        super::viagem::campos_da_resposta(&a.conn, &pedido, &mut resposta).unwrap();
        resposta["registroPendente"].clone()
    };
    assert_eq!(pend(json!({ "resumoRegistro": meu })), false, "o mesmo resumo");
    assert_eq!(pend(json!({ "resumoRegistro": "outro", "registroVisto": meu })), false, "já viu o daqui");
    assert_eq!(pend(json!({ "resumoRegistro": "outro" })), true);
    assert_eq!(pend(json!({})), true, "quem não manda nada também recebe a marca (e a ignora)");
}

/// Uma alteração de `config` de mentira, vinda de outro caixa.
fn alteracao_de_config(dispositivo: &str, chave: &str, valor: &str) -> crate::sync::Alteracao {
    crate::sync::Alteracao {
        seq: 1,
        id: crate::tempo::novo_id(),
        tabela: "config".into(),
        chave: json!([chave]).to_string(),
        operacao: "gravar".into(),
        dados: Some(json!({ "chave": chave, "valor": valor }).to_string()),
        dispositivo: dispositivo.into(),
        quando: crate::tempo::agora(),
        base: None,
        ordem: 1,
        historia: None,
        compactada: false,
        operacao_id: None,
        marca: Default::default(),
        incompativel: None,
    }
}

fn pendencias_de(b: &Banco, id: &str) -> i64 {
    b.conn
        .query_row("SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND alteracao_id = ?1", [id], |l| {
            l.get(0)
        })
        .unwrap()
}

#[test]
fn dad12_credencial_em_parte_invalida_nao_fica_no_historico_nem_na_fila() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    for chave in ["backup_senha", "backup_chave"] {
        let mut a = alteracao_de_config("outro", chave, "teste");
        a.operacao_id = Some(crate::tempo::novo_id());
        a.marca.posicao = 1;
        a.marca.total = 2;
        crate::sync::aplicar(&mut b.conn, std::slice::from_ref(&a)).unwrap();
        assert!(config::ler(&b.conn, chave).unwrap().is_none());
        assert_eq!(pendencias_de(&b, &a.id), 1, "a operação incompleta continua para conferência");
        let exposta: bool = b
            .conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM alteracao WHERE id=?1 AND dados IS NOT NULL
                UNION ALL SELECT 1 FROM sync_pendencia WHERE alteracao_id=?1 AND dados IS NOT NULL)",
                [&a.id],
                |l| l.get(0),
            )
            .unwrap();
        assert!(!exposta, "a parte recusada guardou o conteúdo");
    }
}

#[test]
fn dad12_credenciais_de_copia_nao_viajam_nem_viram_pendencia() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    for chave in ["backup_senha", "backup_chave"] {
        let a = alteracao_de_config("outro", chave, "teste");
        crate::sync::aplicar(&mut b.conn, std::slice::from_ref(&a)).unwrap();
        assert!(config::ler(&b.conn, chave).unwrap().is_none());
        assert_eq!(pendencias_de(&b, &a.id), 0);
        let suspensa = alteracao_de_config("outro", chave, "teste");
        super::aplicacao::suspender_lote(
            &mut b.conn,
            std::slice::from_ref(&suspensa),
            "outro",
            1,
            "teste",
            super::aplicacao::TEXTO_LOTE_RECUSADO,
            None,
        )
        .unwrap();
        assert_eq!(pendencias_de(&b, &suspensa.id), 0);
    }
}

/// 010 (T008, P5; revisões 18 e 21): numa loja da Beta, o lote suspenso não guarda como pendência o que a chegada
/// descarta (`loja_id`, `backup_publica`, `caixa_retirado:`); o resto vira pendência.
#[test]
fn t008_o_lote_suspenso_na_beta() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lista = vec![
        alteracao_de_config("caixa-x", "backup_publica", "chave-falsa"),
        alteracao_de_config("caixa-x", "loja_nome", "Nome Novo"),
        alteracao_de_config("caixa-x", "loja_id", "loja-falsa"),
        alteracao_de_config("caixa-x", "caixa_retirado:disp-q", "{}"),
    ];
    super::aplicacao::suspender_lote(
        &mut b.conn,
        &lista,
        "caixa-x",
        1,
        "erro de teste",
        super::aplicacao::TEXTO_LOTE_RECUSADO,
        None,
    )
    .unwrap();
    assert_eq!(pendencias_de(&b, &lista[0].id), 0, "backup_publica: descartada, sem pendência");
    assert_eq!(pendencias_de(&b, &lista[1].id), 1, "loja_nome: a que falhou vira pendência");
    assert_eq!(pendencias_de(&b, &lista[2].id), 0, "loja_id: descartada");
    assert_eq!(pendencias_de(&b, &lista[3].id), 0, "caixa_retirado: descartada");
}

/// 010 (T024a, T10b): o `suspender_lote` grava só a frase (na pendência e no caixa); o detalhe vai ao registro.
#[test]
fn t024a_o_lote_suspenso_grava_so_a_frase() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    b.conn
        .execute(
            "INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-x', 'Caixa X', '10.0.0.9:47810')",
            [],
        )
        .unwrap();
    let lista = vec![alteracao_de_config("caixa-x", "loja_nome", "Nome Novo")];
    let detalhe = format!("CHECK constraint failed: teste {}", crate::tempo::novo_id());
    let tela = super::aplicacao::TEXTO_LOTE_RECUSADO;
    super::aplicacao::suspender_lote(&mut b.conn, &lista, "caixa-x", 0, &detalhe, tela, None).unwrap();
    let (guardado, ultimo): (String, String) = b
        .conn
        .query_row(
            "SELECT detalhe, COALESCE(ultimo_erro, '') FROM sync_pendencia WHERE alteracao_id = ?1",
            [&lista[0].id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .unwrap();
    assert_eq!((guardado.as_str(), ultimo.as_str()), (tela, tela));
    let par: String =
        b.conn.query_row("SELECT erro FROM sync_par WHERE dispositivo = 'caixa-x'", [], |l| l.get(0)).unwrap();
    assert_eq!(par, format!("Uma alteração vinda deste caixa não pôde ser aplicada. {tela}"));
    assert!(!par.contains(&detalhe));
    assert_eq!(
        crate::registro::ler_teste_contagem(&format!("troca de dados: lote de 1 alterações suspenso: {detalhe}")),
        1,
        "o detalhe não foi ao registro"
    );
}

/// 010 (T024a, T13): a frase de cada recusa do banco ao aplicar uma alteração.
#[test]
fn t024a_frase_do_lote_por_codigo() {
    use super::aplicacao::{frase_do_lote, TEXTO_LOTE_FALTA_DEPENDENCIA, TEXTO_LOTE_RECUSADO, TEXTO_LOTE_REPETIDO};
    let falha = |codigo: i32| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(codigo), None);
    assert_eq!(frase_do_lote(&falha(2067)), TEXTO_LOTE_REPETIDO, "UNIQUE");
    assert_eq!(frase_do_lote(&falha(1555)), TEXTO_LOTE_REPETIDO, "PRIMARY KEY");
    assert_eq!(frase_do_lote(&falha(787)), TEXTO_LOTE_FALTA_DEPENDENCIA, "FOREIGN KEY");
    assert_eq!(frase_do_lote(&falha(275)), TEXTO_LOTE_RECUSADO, "CHECK");
    assert_eq!(frase_do_lote(&falha(1299)), TEXTO_LOTE_RECUSADO, "NOT NULL");
    assert_eq!(frase_do_lote(&falha(20)), TEXTO_LOTE_RECUSADO, "tipo errado (SQLITE_MISMATCH)");
    assert_eq!(frase_do_lote(&rusqlite::Error::InvalidQuery), TEXTO_LOTE_RECUSADO);
    // Os códigos de verdade do SQLite: os números escritos no código são os certos.
    let c = rusqlite::Connection::open_in_memory().unwrap();
    c.execute_batch(
        "PRAGMA foreign_keys = ON;
         CREATE TABLE t (x TEXT UNIQUE, n INTEGER CHECK (n > 0));
         CREATE TABLE p (id TEXT PRIMARY KEY);
         CREATE TABLE f (p_id TEXT REFERENCES p (id));
         INSERT INTO t (x) VALUES ('a'); INSERT INTO p VALUES ('a');",
    )
    .unwrap();
    for (sql, esperada) in [
        ("INSERT INTO t (x) VALUES ('a')", TEXTO_LOTE_REPETIDO),
        ("INSERT INTO p VALUES ('a')", TEXTO_LOTE_REPETIDO),
        ("INSERT INTO f VALUES ('nao-existe')", TEXTO_LOTE_FALTA_DEPENDENCIA),
        ("INSERT INTO t (x, n) VALUES ('b', 0)", TEXTO_LOTE_RECUSADO),
    ] {
        let e = c.execute(sql, []).unwrap_err();
        assert_eq!(frase_do_lote(&e), esperada, "{sql}: {e}");
    }
}

/// 010 (T024a, T15 do lote; emenda E-100): a linha que o caixa mostra ("Uma alteração vinda deste caixa não pôde ser
/// aplicada." mais a frase) cabe nos 120 caracteres, com cada uma das três frases. Parecer 101 (AJ-6): "deste caixa"
/// é só o caixa de onde a alteração veio; a frase do motivo não fala de "caixa" (quem recusou é o seu computador).
#[test]
fn t024a_a_linha_do_lote_cabe_em_120() {
    use super::aplicacao::{TEXTO_LOTE_FALTA_DEPENDENCIA, TEXTO_LOTE_RECUSADO, TEXTO_LOTE_REPETIDO};
    assert_eq!(TEXTO_LOTE_RECUSADO, "Os dados não passaram na conferência do seu computador.");
    assert_eq!(TEXTO_LOTE_REPETIDO, "Repete um cadastro que já existe no seu computador.");
    for tela in [TEXTO_LOTE_REPETIDO, TEXTO_LOTE_FALTA_DEPENDENCIA, TEXTO_LOTE_RECUSADO] {
        let mut b = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        b.conn
            .execute(
                "INSERT INTO sync_par (dispositivo, nome, endereco) VALUES ('caixa-x', 'Caixa X', '10.0.0.9:47810')",
                [],
            )
            .unwrap();
        let lista = vec![alteracao_de_config("caixa-x", "loja_nome", "Nome Novo")];
        super::aplicacao::suspender_lote(&mut b.conn, &lista, "caixa-x", 0, "detalhe", tela, None).unwrap();
        let par: String =
            b.conn.query_row("SELECT erro FROM sync_par WHERE dispositivo = 'caixa-x'", [], |l| l.get(0)).unwrap();
        assert_eq!(par, format!("Uma alteração vinda deste caixa não pôde ser aplicada. {tela}"));
        assert!(!tela.contains("caixa"), "o motivo fala de \"caixa\" com outro sentido: {tela}");
        assert!(par.chars().count() <= 120, "{} caracteres: {par}", par.chars().count());
    }
}

/// 010 (T008, P5; revisões 18 e 21): no `Modo::Reaplicar`, uma pendência do que a Beta descarta (guardada antes, por
/// exemplo) não é aplicada e **não fica pendente para sempre**: sai da fila de pendências.
#[test]
fn t008_reaplicar_o_que_a_beta_descarta() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    // As duas saídas do laço: `backup_publica` não é chave da loja; `caixa_retirado:` é da loja, mas a Beta a
    // descarta (a mutação M13 da T008 mostrou que só a primeira estava coberta); `loja_id` também.
    let chaves = ["backup_publica", "caixa_retirado:disp-q", "loja_id"];
    let antes: Vec<_> = chaves.iter().map(|c| config::ler(&b.conn, c).unwrap()).collect();
    let lista: Vec<_> = chaves.iter().map(|c| alteracao_de_config("caixa-x", c, "valor-falso")).collect();
    for a in &lista {
        super::aplicacao::guardar_pendencia(&b.conn, "caixa-x", a, "dependencia_suspensa", "teste").unwrap();
        assert_eq!(pendencias_de(&b, &a.id), 1);
    }
    super::aplicacao::reaplicar_pendencias(&mut b.conn).unwrap();
    for ((c, a), antes) in chaves.iter().zip(&lista).zip(&antes) {
        assert_eq!(&config::ler(&b.conn, c).unwrap(), antes, "{c}: não foi aplicada");
        let pendente: i64 = b
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND alteracao_id = ?1 \
                 AND estado = 'pendente'",
                [&a.id],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(pendente, 0, "{c}: e não fica pendente para sempre");
    }
}

/// 010 (T008, P5; revisões 18 e 21): a chave deste computador, para ficar fora da retirada, quando a identidade não
/// abre: com a chave anotada, usa a anotada; sem ela, a retirada é recusada com o texto (nada é retirado).
#[test]
fn t008_a_chave_deste_computador_sem_identidade() {
    let origem = temp("t008-id-a");
    let (b, ana) = loja_beta_em_arquivo(&origem, "Caixa 1");
    aprovar_de_mentira(&b, &ana, [9; 32], "disp-r", "Caixa R");
    drop(b);
    // O mesmo banco noutra pasta, com o arquivo da identidade estragado: ela não abre (numa pasta sem nada, ela seria
    // criada).
    let outra = temp("t008-id-b");
    std::fs::copy(&origem, &outra).unwrap();
    let arq = cofre::caminho_identidade(outra.parent().unwrap(), &p4::modo()).unwrap();
    std::fs::create_dir_all(arq.parent().unwrap()).unwrap();
    std::fs::write(&arq, b"identidade estragada").unwrap();
    let b = Banco::abrir(&outra).unwrap();
    let acao =
        crate::troca::protocolo4::acao::abrir(&b.conn, "1234", crate::troca::protocolo4::acao::Quem::SoDoUsuario(&ana))
            .unwrap();
    let antes = guardado::retiradas(&b.conn).unwrap().len();
    config::gravar(&b.conn, "p4_chave_publica", "").unwrap();
    let r = p4::retirar_caixa_beta(&b.conn, &outra, &acao, "disp-r", "", "perdido");
    assert_eq!(r.unwrap_err().to_string(), p4::TEXTO_RETIRADA_SEM_IDENTIDADE, "sem identidade e sem a anotada");
    assert_eq!(guardado::retiradas(&b.conn).unwrap().len(), antes, "nada foi retirado");
    config::gravar(&b.conn, "p4_chave_publica", &crate::troca::protocolo4::hex(&[1; 32])).unwrap();
    let r = p4::retirar_caixa_beta(&b.conn, &outra, &acao, "disp-r", "", "perdido");
    assert!(r.is_ok(), "com a anotada, a retirada segue: {r:?}");
    assert!(guardado::retiradas(&b.conn).unwrap().len() > antes);
}

/// A cópia do registro de `b` (o resumo e os itens, de uma página só), lida como quem pede a lê.
fn itens_da_copia(b: &Banco) -> (String, Vec<(String, String)>) {
    let meu = crate::troca::protocolo4::hex(&guardado::resumo_do_registro(&b.conn).unwrap());
    let r = super::viagem::responder_pagina(&b.conn, &json!({ "copia": meu, "pagina": 0 })).unwrap();
    assert_eq!(r["paginas"], 1, "{r}");
    let mut copia = meu.clone();
    let (_, itens) = super::viagem::ler_pagina(&r, &mut copia, 0).unwrap().unwrap();
    (meu, itens)
}

/// 010 (T008, P3; as mutações do plano "o tamanho acima do máximo aceito", "a conta desconhecida sem contar" e "o
/// `registroVisto` gravado antes de aplicar"): quem pede aplica os itens da cópia. Acima do limite de itens, nada é
/// gravado (nem o `registroVisto`). Dentro dele: o que vale é guardado; o item acima do tamanho máximo fica fora (sem
/// ir à memória de recusas, T023); o de conta desconhecida é contado (o aviso de Início); o `registroVisto` passa a ir no
/// pedido, e o servidor não manda de novo a mesma cópia.
#[test]
fn t008_quem_pede_aplica_os_itens() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::recusas;
    let origem = temp("t008-ap-a");
    let (a, ana) = loja_beta_em_arquivo(&origem, "Caixa 1");
    drop(a);
    let outra = temp("t008-ap-b");
    std::fs::copy(&origem, &outra).unwrap();
    let a = Banco::abrir(&origem).unwrap();
    // Na origem, depois da cópia: a conta da Bia (cuja criação `outra` não vai receber) aprova um computador; a Ana
    // aprova outro.
    let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "5678", true).unwrap().id;
    crate::usuarios::definir_gerente(&a.conn, &bia, true).unwrap();
    let ac = acao::abrir(&a.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    acao::criar_conta(&a.conn, &ac, &bia, "5678").unwrap();
    let da_bia = aprovacao_com_senha(&a, &bia, "5678", [31; 32], "disp-bia", "Caixa Bia");
    assert!(guardado::guardar_aprovacao(&a.conn, &da_bia).unwrap());
    aprovar_de_mentira(&a, &ana, [32; 32], "disp-ana", "Caixa Ana");
    let (copia, todos) = itens_da_copia(&a);
    let mut b = Banco::abrir(&outra).unwrap();
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let (_, ja) = itens_da_copia(&b);
    let criacao_da_bia: Vec<_> = todos.iter().filter(|i| i.0 == "c" && !ja.contains(i)).cloned().collect();
    assert_eq!(criacao_da_bia.len(), 1);
    let mut itens: Vec<_> = todos.iter().filter(|i| !criacao_da_bia.contains(i)).cloned().collect();
    // Uma aprovação válida da Ana, com espaços a mais: só o tamanho a recusa.
    let grande = aprovacao_de_mentira(&a, &ana, [33; 32], "disp-g", "Caixa G").para_json().unwrap() + &" ".repeat(4096);
    assert!(!recusas::recusado(&lr.resumo(), &grande));
    itens.push(("a".into(), grande.clone()));
    let visto = |b: &Banco| config::ler(&b.conn, "p4_registro_visto:caixa-a").unwrap();
    let autorizada = |b: &Banco, k: [u8; 32]| guardado::registro(&b.conn, &lr).unwrap().1.autorizada(&k);

    // Acima do limite de itens: nada é gravado.
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(Some(itens.len() - 1)));
    let r = super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-a", &copia);
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(None));
    assert_eq!(r.unwrap_err().to_string(), ingresso::TEXTO_ENTRADA_GRANDE);
    assert_eq!(visto(&b), None, "o registroVisto não é gravado");
    assert!(!autorizada(&b, [32; 32]), "nada foi guardado");

    let d = super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-a", &copia).unwrap();
    assert!(autorizada(&b, [32; 32]), "a aprovação da Ana foi guardada");
    assert!(!autorizada(&b, [31; 32]), "a da Bia (conta desconhecida aqui) não");
    assert!(!autorizada(&b, [33; 32]), "nem a grande demais");
    // T023 (parecer 112, B-1): a ilegível pelo tamanho só fica fora; não vai à memória de recusas.
    assert!(!recusas::recusado(&lr.resumo(), &grande), "a grande demais não vai à memória de recusas");
    assert!(d >= 1, "o que é da Bia foi contado: {d}");
    let de_a = format!("{}:caixa-a", crate::sync::CHAVE_P4_DESCONHECIDOS);
    assert_eq!(config::ler(&b.conn, &de_a).unwrap(), Some(d.to_string()));
    assert_eq!(crate::sync::p4_desconhecidos(&b.conn).unwrap(), d as i64);
    assert_eq!(visto(&b).as_deref(), Some(copia.as_str()));
    // Os resumos continuam diferentes (falta a Bia), mas quem pede já viu esta cópia: não fica pendente.
    let mut pedido = json!({});
    super::viagem::campos_do_pedido(&b.conn, "caixa-a", &mut pedido).unwrap();
    assert_eq!(pedido["registroVisto"], copia.as_str());
    assert_ne!(pedido["resumoRegistro"], copia.as_str());
    let mut resposta = json!({});
    super::viagem::campos_da_resposta(&a.conn, &pedido, &mut resposta).unwrap();
    assert_eq!(resposta["registroPendente"], false, "{resposta}");
}

/// T023 (parecer 112, B-1): 10.001 itens ilegíveis numa passada não expulsam da memória as recusas úteis (antes, cada
/// ilegível ia à memória, de 10 mil marcas, e as 10 de antes saíam).
#[test]
fn t023_o_lixo_ilegivel_nao_expulsa_as_recusas_uteis() {
    use crate::troca::protocolo4::recusas;
    let caminho = temp("t023-lixo");
    let (mut b, _) = loja_beta_em_arquivo(&caminho, "Caixa 1");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let da = lr.resumo();
    let uteis: Vec<String> = (0..10).map(|i| format!("{{\"t023-util\":{i}}}")).collect();
    for u in &uteis {
        recusas::lembrar(&da, u);
    }
    let lixo: Vec<(String, String)> = (0..10_001).map(|i| ("e".to_string(), format!("lixo {i}"))).collect();
    let _ = super::viagem::aplicar_itens(&mut b.conn, &lr, &lixo, "caixa-lixo", "copia-lixo");
    let ficaram = uteis.iter().filter(|u| recusas::recusado(&da, u)).count();
    assert_eq!(ficaram, 10, "as recusas úteis continuam na memória");
}

/// T023 (parecer 112, B-1): um item ilegível de cada tipo, e um de tipo que este Rustinho não conhece, no meio dos
/// bons: os ilegíveis ficam fora (nem viram recusa lembrada), e os bons entram todos.
#[test]
fn t023_o_ilegivel_de_cada_tipo_fica_fora_e_os_bons_entram() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::recusas;
    use crate::troca::protocolo4::registro_plano::{Livres, RetiradaLoja};
    let origem = temp("t023-tipos-a");
    let (a, ana) = loja_beta_em_arquivo(&origem, "Caixa 1");
    drop(a);
    let outra = temp("t023-tipos-b");
    std::fs::copy(&origem, &outra).unwrap();
    // Na origem, uma novidade de cada tipo: outra gerente, a senha nova dela, aprovações, uma retirada e as ações livres.
    let a = Banco::abrir(&origem).unwrap();
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let da_ana = acao::abrir(&a.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let bia = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-bia-1", true).unwrap().id;
    acao::segunda_conta(&a.conn, &da_ana, &bia, "balcao-bia-1");
    let da_bia = acao::abrir(&a.conn, "balcao-bia-1", Quem::SoDoUsuario(&bia)).unwrap();
    acao::trocar_senha(&a.conn, &da_bia, "balcao-bia-2").unwrap();
    aprovar_de_mentira(&a, &ana, [41; 32], "disp-41", "Caixa 41");
    aprovar_de_mentira(&a, &ana, [42; 32], "disp-42", "Caixa 42");
    let (par_loja, par_conta, agora) = (da_ana.par_loja().unwrap(), da_ana.par_conta().unwrap(), crate::tempo::agora());
    let retirada = RetiradaLoja::assinar(
        &par_loja,
        &par_conta,
        da_ana.conta,
        &lr.loja_id,
        &[[42; 32]],
        "perdido",
        &agora,
        &[0xEE; 32],
    )
    .unwrap();
    guardado::aplicar(&a.conn, &lr, &[], &[], &[], &[retirada]).unwrap();
    let livres = Livres::assinar(&par_loja, &par_conta, da_ana.conta, &lr.loja_id, 7, vec!["backup".into()], &agora);
    let estado = guardado::contas(&a.conn, &lr).unwrap();
    guardado::aplicar_livres(&a.conn, &lr, &estado, &[livres]).unwrap();
    let (copia, bons) = itens_da_copia(&a);
    let de_antes = itens_da_copia(&Banco::abrir(&outra).unwrap()).1;
    let novidades: std::collections::BTreeSet<&str> =
        bons.iter().filter(|i| !de_antes.contains(i)).map(|(tipo, _)| tipo.as_str()).collect();
    assert_eq!(novidades.into_iter().collect::<String>(), "acelx", "uma novidade de cada tipo");
    let mut itens: Vec<(String, String)> = vec![];
    for (i, bom) in bons.iter().enumerate() {
        itens.push((["c", "e", "a", "x", "l", "z"][i % 6].into(), format!("lixo {i}")));
        itens.push(bom.clone());
    }
    for tipo in ["c", "e", "a", "x", "l", "z"] {
        itens.push((tipo.into(), format!("{{\"tipo\":\"{tipo}\"}}")));
    }
    let mut b = Banco::abrir(&outra).unwrap();
    super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-a", &copia).unwrap();
    let registro = guardado::registro(&b.conn, &lr).unwrap().1;
    assert!(registro.autorizada(&[41; 32]) && !registro.autorizada(&[42; 32]), "as aprovações e a retirada entraram");
    // A ordem não conta: cada banco devolve os itens na ordem em que os gravou, e a cópia é a mesma.
    let em_ordem = |(copia, mut itens): (String, Vec<(String, String)>)| {
        itens.sort();
        (copia, itens)
    };
    assert_eq!(em_ordem(itens_da_copia(&b)), em_ordem((copia, bons)), "igual à da origem, sem nada do lixo");
    for (_, json) in itens.iter().filter(|(_, j)| j.starts_with("lixo") || j.starts_with("{\"tipo\"")) {
        assert!(!recusas::recusado(&lr.resumo(), json), "o ilegível não vai à memória de recusas: {json}");
    }
}

/// 010 (T008, P2; a mutação do plano "a página de outra cópia aceita"): quem pede confere cada página: a de outra
/// cópia, ou fora de ordem, é erro; `mudou` troca a cópia; o par que não é de dois textos fica de fora.
#[test]
fn t008_quem_pede_confere_cada_pagina() {
    use super::viagem::ler_pagina;
    let (c1, c2, c9) = (rotulo(1), rotulo(2), rotulo(9));
    let mut copia = c1.clone();
    let boa = json!({ "copia": c1, "pagina": 1, "paginas": 3,
                      "itens": [["a", "{}"], ["e"], [1, "z"], ["x", "{\"k\":1}"]] });
    let (total, itens) = ler_pagina(&boa, &mut copia, 1).unwrap().unwrap();
    assert_eq!(total, 3);
    assert_eq!(itens, vec![("a".to_string(), "{}".to_string()), ("x".to_string(), "{\"k\":1}".to_string())]);
    let de_outra = json!({ "copia": c2, "pagina": 1, "paginas": 3, "itens": [["a", "{}"]] });
    assert!(ler_pagina(&de_outra, &mut copia, 1).is_err(), "a página de outra cópia");
    assert!(ler_pagina(&boa, &mut copia, 2).is_err(), "fora de ordem");
    assert_eq!(copia, c1);
    // Revisão 24, B5: o rótulo da cópia nova tem de ser um resumo (64 hexadecimais).
    assert!(ler_pagina(&json!({ "mudou": true, "copia": "x".repeat(100_000) }), &mut copia, 1).is_err());
    assert_eq!(copia, c1);
    assert!(ler_pagina(&json!({ "mudou": true, "copia": c9 }), &mut copia, 1).unwrap().is_none());
    assert_eq!(copia, c9, "recomeça pela cópia nova");
}

/// Um rótulo de cópia válido (o resumo, em 64 hexadecimais).
fn rotulo(n: u8) -> String {
    crate::troca::protocolo4::hex(&[n; 32])
}

/// 010 (revisão 24, A1; doc 23 §4.2, V13-B7): a passada tem limites: de 1 a 8 páginas, o mesmo total em todas, 32 MiB
/// de itens e 20 mil itens; páginas vazias não prendem quem pede; o item acima do tamanho do tipo fica de fora.
#[test]
fn r24_a_passada_tem_limites() {
    use super::viagem::{Passada, BYTES_MAXIMOS, PAGINAS_MAXIMAS, TEXTO_PASSADA_GRANDE};
    let item = |t: &str, n: usize| (t.to_string(), "x".repeat(n));
    assert!(Passada::default().juntar(0, 0, vec![]).is_err(), "nenhuma página");
    let mais = Passada::default().juntar(0, PAGINAS_MAXIMAS + 1, vec![]);
    assert_eq!(mais.unwrap_err().to_string(), TEXTO_PASSADA_GRANDE, "mais de 8 páginas");
    let mut p = Passada::default();
    assert!(!p.juntar(0, 3, vec![item("a", 10)]).unwrap());
    assert!(p.juntar(1, 2, vec![]).is_err(), "o total mudou no meio");
    // Páginas vazias: com o total de 8, a passada termina na 8ª.
    let mut p = Passada::default();
    for n in 0..PAGINAS_MAXIMAS {
        assert_eq!(p.juntar(n, PAGINAS_MAXIMAS, vec![]).unwrap(), n + 1 == PAGINAS_MAXIMAS);
    }
    // O item acima do tamanho do tipo dele, e o de tipo desconhecido, ficam de fora.
    let mut p = Passada::default();
    let pagina = vec![
        item("a", 2_000),
        item("a", 2_001),
        // 010 (T014; desenho A §4.1; parecer 44, B-1): o maior evento passou de 2.500 (o `cadeados` da B) para 8.000 (a
        // saída da A): 8.000 entra, 8.001 fica de fora.
        item("e", 8_000),
        item("e", 8_001),
        item("c", 4_001),
        item("x", 3_801),
        item("z", 1),
        item("x", 3_800),
    ];
    assert!(p.juntar(0, 1, pagina).unwrap());
    assert_eq!((p.itens.len(), p.fora), (3, 5));
    // 32 MiB: itens de 4 mil bytes passam do limite antes dos 20 mil itens.
    let grande: Vec<_> = (0..BYTES_MAXIMOS / 4_000 + 1).map(|_| item("c", 3_999)).collect();
    assert_eq!(Passada::default().juntar(0, 1, grande).unwrap_err().to_string(), TEXTO_PASSADA_GRANDE);
    // 20 mil itens (o limite baixado no teste).
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(Some(3)));
    let r = Passada::default().juntar(0, 1, vec![item("a", 1); 4]);
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(None));
    assert_eq!(r.unwrap_err().to_string(), ingresso::TEXTO_ENTRADA_GRANDE);
}

/// 010 (revisão 24, A1; doc 23 §4.2, V14-B4): a cópia recusada de um caixa não é pedida de novo por 10 minutos; outra
/// cópia, ou outro caixa, pode.
#[test]
fn r24_a_copia_recusada_espera_10_minutos() {
    use super::viagem::{anotar_recusada, pode_pedir, RECUO};
    let agora = std::time::Instant::now();
    let (dono, c1, c2) = ("caixa-recuo-r24", rotulo(1), rotulo(2));
    assert!(pode_pedir(dono, &c1, agora));
    anotar_recusada(dono, &c1, agora);
    assert!(!pode_pedir(dono, &c1, agora + Duration::from_secs(60)));
    assert!(pode_pedir(dono, &c2, agora), "outra cópia pode");
    assert!(pode_pedir("outro-caixa-r24", &c1, agora), "outro caixa pode");
    assert!(pode_pedir(dono, &c1, agora + RECUO), "depois de 10 minutos, pode");
}

/// 010 (revisão 24, B1 e B5; doc 23 §4.2): quando o resumo do outro caixa é igual ao daqui, o `registroVisto` é
/// gravado sem baixar nada, e os desconhecidos daquele caixa zeram; um `registroVisto` inválido não vai no pedido.
#[test]
fn r24_em_dia_grava_o_visto_sem_baixar() {
    let b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let mut pedido = json!({});
    super::viagem::campos_do_pedido(&b.conn, "caixa-a", &mut pedido).unwrap();
    let meu = pedido["resumoRegistro"].as_str().unwrap().to_string();
    assert!(pedido.get("registroVisto").is_none());
    let de = format!("{}:caixa-a", crate::sync::CHAVE_P4_DESCONHECIDOS);
    config::gravar(&b.conn, &de, "2").unwrap();
    let visto = |b: &Banco| config::ler(&b.conn, "p4_registro_visto:caixa-a").unwrap();
    super::viagem::anotar_em_dia(&b.conn, "caixa-a", &pedido, &json!({ "resumoRegistro": rotulo(7) })).unwrap();
    assert_eq!(visto(&b), None, "outro resumo: nada muda");
    super::viagem::anotar_em_dia(&b.conn, "caixa-a", &pedido, &json!({ "resumoRegistro": meu })).unwrap();
    assert_eq!(visto(&b).as_deref(), Some(meu.as_str()));
    assert_eq!(config::ler(&b.conn, &de).unwrap().as_deref(), Some("0"));
    let mut pedido = json!({});
    super::viagem::campos_do_pedido(&b.conn, "caixa-a", &mut pedido).unwrap();
    assert_eq!(pedido["registroVisto"], meu.as_str());
    config::gravar(&b.conn, "p4_registro_visto:caixa-b", &"x".repeat(100_000)).unwrap();
    let mut pedido = json!({});
    super::viagem::campos_do_pedido(&b.conn, "caixa-b", &mut pedido).unwrap();
    assert!(pedido.get("registroVisto").is_none(), "o visto inválido não vai");
}

/// 010 (revisão 24, A2): as cópias falsas de um evento guardado: a conferência sem gravar (`sem_os_recusados`) as
/// tira todas; as conferidas vão para a memória de recusas, e as excedentes (nem conferidas) não.
#[test]
fn r24_sem_os_recusados_antes_de_gravar() {
    use crate::troca::protocolo4::contas::CANDIDATOS_MAXIMOS;
    use crate::troca::protocolo4::recusas;
    let b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let (_, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
    let verdadeiro = eventos.last().unwrap().clone();
    let falsas: Vec<_> = (0..10u32)
        .map(|i| {
            let mut e = verdadeiro.clone();
            e.assinatura[..4].copy_from_slice(&(i + 0x5244).to_le_bytes());
            e.assinatura[63] ^= 0x80;
            e
        })
        .collect();
    let (c, e, a, x) = guardado::sem_os_recusados(&b.conn, &lr, &[], &falsas, &[], &[]).unwrap();
    assert!(c.is_empty() && e.is_empty() && a.is_empty() && x.is_empty(), "{e:?}");
    // A guardada é a primeira candidata; as outras 3 vagas são de falsas conferidas.
    let lembradas = falsas.iter().filter(|f| recusas::recusado(&lr.resumo(), &f.para_json().unwrap())).count();
    assert_eq!(lembradas, CANDIDATOS_MAXIMOS - 1);
    // Nada foi gravado, e a gravação com o que sobrou não muda o registro.
    let antes = guardado::resumo_do_registro(&b.conn).unwrap();
    guardado::aplicar_com_relato(&b.conn, &lr, &c, &e, &a, &x).unwrap();
    assert_eq!(guardado::resumo_do_registro(&b.conn).unwrap(), antes);
}

/// 010 (revisão 24, A2; a mutação R21): os itens falsos são conferidos **antes** de reservar a gravação (o que se
/// confere com ela reservada segura as vendas); com ela reservada, só se confere o que sobrou.
#[test]
fn r24_a_gravacao_nao_confere_as_falsas() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let (_, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
    let base = eventos.last().unwrap().clone();
    // 300 eventos falsos na posição certa, cada um com um corpo diferente (outra data) e a assinatura do verdadeiro:
    // todos são conferidos (e recusados).
    let itens: Vec<(String, String)> = (0..300u32)
        .map(|i| {
            let mut e = base.clone();
            e.assinado_em = format!("2026-12-01T10:{:02}:{:02}Z", i / 60, i % 60);
            ("e".to_string(), e.para_json().unwrap())
        })
        .collect();
    let antes = guardado::resumo_do_registro(&b.conn).unwrap();
    super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-r24", &rotulo(0x24)).unwrap();
    let na_gravacao = super::viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
    assert!(na_gravacao < 50, "{na_gravacao} conferências com a gravação reservada");
    assert_eq!(guardado::resumo_do_registro(&b.conn).unwrap(), antes, "nenhum falso foi guardado");
}

/// 010 (revisão 27, M1): aprovações e retiradas recusadas de vez, **com guardadas presentes** (as posições das
/// recusadas são deslocadas pelas guardadas): só as boas ficam; as ruins, e só elas, vão para a memória; pela viagem, as
/// boas são guardadas. A ruim vem antes da boa nas duas listas: um erro de posição recusaria a boa.
#[test]
fn r27_aprovacoes_e_retiradas_recusadas_com_guardadas() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::recusas;
    use crate::troca::protocolo4::registro_plano::{Aprovacao, RetiradaLoja};
    let mut b = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let da = lr.resumo();
    // Guardadas: duas aprovações e uma retirada.
    aprovar_de_mentira(&b, &ana, [51; 32], "disp-g1", "Caixa G1");
    aprovar_de_mentira(&b, &ana, [52; 32], "disp-g2", "Caixa G2");
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let retirar = |chaves: &[[u8; 32]], motivo: &str| {
        RetiradaLoja::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &lr.loja_id,
            chaves,
            motivo,
            &crate::tempo::agora(),
            &[0xEE; 32],
        )
        .unwrap()
    };
    let guardada = retirar(&[[51; 32]], "guardada");
    guardado::aplicar(&b.conn, &lr, &[], &[], &[], std::slice::from_ref(&guardada)).unwrap();
    assert_eq!(guardado::retiradas(&b.conn).unwrap().len(), 1);
    // Chegam: uma aprovação com a assinatura da conta trocada e uma boa; uma retirada estragada e uma boa.
    let boa_a = aprovacao_de_mentira(&b, &ana, [53; 32], "disp-n1", "Caixa N1");
    let mut ruim_a = aprovacao_de_mentira(&b, &ana, [54; 32], "disp-n2", "Caixa N2");
    let Aprovacao::Loja(a) = &mut ruim_a else { unreachable!() };
    a.assinatura_conta[0] ^= 1;
    let boa_x = retirar(&[[52; 32]], "boa");
    let mut ruim_x = retirar(&[[51; 32], [52; 32]], "ruim");
    ruim_x.assinatura_conta[0] ^= 1;
    let aps = vec![ruim_a.clone(), boa_a.clone()];
    let xs = vec![ruim_x.clone(), boa_x.clone()];
    let (_, _, a, x) = guardado::sem_os_recusados(&b.conn, &lr, &[], &[], &aps, &xs).unwrap();
    assert_eq!(a, vec![boa_a.clone()], "só a aprovação boa fica");
    assert_eq!(x, vec![boa_x.clone()], "só a retirada boa fica");
    let lembrada = |j: String| recusas::recusado(&da, &j);
    assert!(lembrada(ruim_a.para_json().unwrap()) && lembrada(ruim_x.para_json().unwrap()), "as ruins na memória");
    assert!(!lembrada(boa_a.para_json().unwrap()) && !lembrada(boa_x.para_json().unwrap()), "as boas não");
    // Pela viagem: as boas são guardadas, as ruins não.
    let itens: Vec<(String, String)> = aps
        .iter()
        .map(|a| ("a".to_string(), a.para_json().unwrap()))
        .chain(xs.iter().map(|x| ("x".to_string(), x.para_json().unwrap())))
        .collect();
    super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-r27", &rotulo(0x27)).unwrap();
    let reg = guardado::registro(&b.conn, &lr).unwrap().1;
    assert!(reg.conhecidas.contains(&[53; 32]), "a aprovação boa foi guardada");
    assert!(!reg.conhecidas.contains(&[54; 32]));
    let guardadas = guardado::retiradas(&b.conn).unwrap();
    assert!(guardadas.contains(&boa_x), "a retirada boa foi guardada");
    assert!(!guardadas.contains(&ruim_x));
}

/// 010 (T010, P2; B-1 e B-2 da revisão 27): a passada inteira, sem rede, com as respostas de um outro caixa hostil e de
/// um honesto: os limites, o recuo (a recusa conta, a falha de rede não), o prazo da passada, os 3 recomeços e as duas
/// páginas aplicadas.
#[test]
fn t010_a_passada_inteira_sem_rede() {
    use super::viagem::{
        buscar_e_aplicar_com, pode_pedir, PAGINAS_MAXIMAS, PRAZO_DA_PASSADA, TEXTO_COPIA_INSTAVEL,
        TEXTO_PASSADA_GRANDE, TEXTO_PASSADA_LENTA,
    };
    use std::time::Instant;
    let origem = temp("t010-passada-a");
    let (a, ana) = loja_beta_em_arquivo(&origem, "Caixa 1");
    drop(a);
    let outra = temp("t010-passada-b");
    std::fs::copy(&origem, &outra).unwrap();
    let a = Banco::abrir(&origem).unwrap();
    aprovar_de_mentira(&a, &ana, [101; 32], "disp-v", "Caixa V");
    let (copia, itens) = itens_da_copia(&a);
    let mut b = Banco::abrir(&outra).unwrap();
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let pagina = |n: usize, total: usize, itens: &[(String, String)], c: &str| json!({ "copia": c, "pagina": n, "paginas": total, "itens": itens });
    let agora = Instant::now;

    // O total acima de 8: recusa, e a mesma cópia não é pedida de novo (o pedido nem acontece).
    let dono = "caixa-hostil-t010";
    let r =
        buscar_e_aplicar_com(&mut b.conn, dono, &copia, |n, c, _| Ok(pagina(n, PAGINAS_MAXIMAS + 1, &[], c)), agora());
    assert_eq!(r.unwrap_err().to_string(), TEXTO_PASSADA_GRANDE);
    assert!(!pode_pedir(dono, &copia, agora()));
    let mut pedidos = 0;
    let r = buscar_e_aplicar_com(
        &mut b.conn,
        dono,
        &copia,
        |n, c, _| {
            pedidos += 1;
            Ok(pagina(n, 1, &[], c))
        },
        agora(),
    );
    assert_eq!((r.unwrap(), pedidos), (0, 0), "em recuo");

    // O total que muda no meio: recusa.
    let dono = "caixa-total-t010";
    let r = buscar_e_aplicar_com(&mut b.conn, dono, &copia, |n, c, _| Ok(pagina(n, 3 - n, &[], c)), agora());
    assert!(r.is_err() && !pode_pedir(dono, &copia, agora()));

    // A falha de rede não entra no recuo; o que o outro caixa mandou de errado, sim.
    let dono = "caixa-rede-t010";
    let r = buscar_e_aplicar_com(&mut b.conn, dono, &copia, |_, _, _| Err((Erro::validacao("caiu"), false)), agora());
    assert!(r.is_err() && pode_pedir(dono, &copia, agora()), "a rede não conta");
    let estragada = |_: usize, _: &str, _: Duration| Err((Erro::validacao("Mensagem grande demais."), true));
    let r = buscar_e_aplicar_com(&mut b.conn, dono, &copia, estragada, agora());
    assert!(r.is_err() && !pode_pedir(dono, &copia, agora()), "a recusa conta");

    // O prazo da passada.
    let antes = agora().checked_sub(PRAZO_DA_PASSADA).unwrap();
    let r = buscar_e_aplicar_com(&mut b.conn, "caixa-lento-t010", &copia, |n, c, _| Ok(pagina(n, 1, &[], c)), antes);
    assert_eq!(r.unwrap_err().to_string(), TEXTO_PASSADA_LENTA);

    // A cópia que muda sempre: 4 tentativas (3 recomeços), e então o texto.
    let mut tentativas = 0u8;
    let r = buscar_e_aplicar_com(
        &mut b.conn,
        "caixa-mudou-t010",
        &copia,
        |_, _, _| {
            tentativas += 1;
            Ok(json!({ "mudou": true, "copia": rotulo(tentativas) }))
        },
        agora(),
    );
    assert_eq!(r.unwrap_err().to_string(), TEXTO_COPIA_INSTAVEL);
    assert_eq!(tentativas, 4);

    // O honesto, em duas páginas: a aprovação chega.
    let autorizada = |b: &Banco| guardado::registro(&b.conn, &lr).unwrap().1.autorizada(&[101; 32]);
    assert!(!autorizada(&b));
    let (p0, p1) = itens.split_at(itens.len() / 2);
    let r = buscar_e_aplicar_com(
        &mut b.conn,
        "caixa-honesto-t010",
        &copia,
        |n, c, _| Ok(pagina(n, 2, if n == 0 { p0 } else { p1 }, c)),
        agora(),
    );
    assert!(r.is_ok(), "{r:?}");
    assert!(autorizada(&b), "a aprovação chegou pelas duas páginas");
}

/// 010 (revisão 31, B-22): a viagem do caixa X traz a retirada do próprio X e um item de conta desconhecida: o número
/// de X não é regravado (X não viaja mais, e o aviso ficaria aceso sem saída).
#[test]
fn r31_a_viagem_que_retira_o_proprio_caixa() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::RetiradaLoja;
    let mut b = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    aprovar_de_mentira(&b, &ana, [111; 32], "caixa-x31", "Caixa X");
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let x = RetiradaLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &lr.loja_id,
        &[[111; 32]],
        "perdido",
        &crate::tempo::agora(),
        &[0xEE; 32],
    )
    .unwrap();
    // Um evento de uma conta que este computador não conhece (fica à espera: conta como desconhecido).
    let (_, eventos, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
    let mut estranho = eventos[0].clone();
    estranho.conta = [9; 32];
    estranho.anterior = [9; 32];
    let itens = vec![("x".to_string(), x.para_json().unwrap()), ("e".to_string(), estranho.para_json().unwrap())];
    let d = super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-x31", &rotulo(0x31)).unwrap();
    assert!(d >= 1, "o item estranho foi contado: {d}");
    let de = format!("{}:caixa-x31", crate::sync::CHAVE_P4_DESCONHECIDOS);
    assert_eq!(config::ler(&b.conn, &de).unwrap(), None, "o número do caixa retirado não fica");
    assert_eq!(crate::sync::p4_desconhecidos(&b.conn).unwrap(), 0, "o aviso não acende");
}

/// 010 (revisão 31, M3): o que é falha de rede (não entra no recuo) e o que é o outro caixa mandando errado (entra),
/// pelos textos reais do canal.
#[test]
fn r31_a_falha_de_rede_e_a_recusa() {
    use super::viagem::erro_de_rede;
    use crate::troca::protocolo4::canal::{TEXTO_CONEXAO_NAO_TERMINOU, TEXTO_RECUSA, TEXTO_TROCA_PAROU};
    assert!(erro_de_rede(&Erro::validacao(TEXTO_CONEXAO_NAO_TERMINOU)), "a conexão que não terminou (prazo, queda)");
    assert!(erro_de_rede(&Erro::validacao(TEXTO_TROCA_PAROU)), "o Rustinho fechando");
    assert!(!erro_de_rede(&Erro::validacao("Mensagem grande demais.")));
    assert!(!erro_de_rede(&Erro::validacao("Mensagem vazia recebida pela troca de dados.")));
    assert!(!erro_de_rede(&Erro::validacao(TEXTO_RECUSA)));
    let json_ruim: Erro = serde_json::from_str::<Value>("{").unwrap_err().into();
    assert!(!erro_de_rede(&json_ruim), "o JSON inválido");
}

/// 010 (T010, P2; B-9 da revisão 27): a linha-raiz lida antes da busca não é mais a deste computador (outra loja, ou a
/// desistência no meio): nada é gravado.
#[test]
fn t010_a_loja_que_mudou_durante_a_busca() {
    let mut b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let outra = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&outra, "Caixa 9", "1234");
    let lr_outra = guardado::raiz(&outra.conn).unwrap().unwrap();
    let (copia, itens) = itens_da_copia(&outra);
    let r = super::viagem::aplicar_itens(&mut b.conn, &lr_outra, &itens, "caixa-t010-b9", &copia);
    assert_eq!(r.unwrap_err().to_string(), super::viagem::TEXTO_LOJA_MUDOU);
    assert_eq!(config::ler(&b.conn, "p4_registro_visto:caixa-t010-b9").unwrap(), None, "nada gravado");
}

/// 010 (T010, P2; B-13 da revisão 29): o mesmo cenário do `r27_…`, mas **só pela viagem** e com ruins que a memória de
/// recusas ainda não viu: as posições das recusadas (com guardadas presentes) é que separam as ruins das boas.
#[test]
fn t010_aprovacoes_e_retiradas_ruins_so_pela_viagem() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::recusas;
    use crate::troca::protocolo4::registro_plano::{Aprovacao, RetiradaLoja};
    let mut b = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    aprovar_de_mentira(&b, &ana, [91; 32], "disp-g1", "Caixa G1");
    aprovar_de_mentira(&b, &ana, [92; 32], "disp-g2", "Caixa G2");
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let retirar = |chaves: &[[u8; 32]], motivo: &str| {
        RetiradaLoja::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &lr.loja_id,
            chaves,
            motivo,
            &crate::tempo::agora(),
            &[0xEE; 32],
        )
        .unwrap()
    };
    guardado::aplicar(&b.conn, &lr, &[], &[], &[], std::slice::from_ref(&retirar(&[[91; 32]], "guardada"))).unwrap();
    let boa_a = aprovacao_de_mentira(&b, &ana, [93; 32], "disp-n1", "Caixa N1");
    let mut ruim_a = aprovacao_de_mentira(&b, &ana, [94; 32], "disp-n2", "Caixa N2");
    let Aprovacao::Loja(a) = &mut ruim_a else { unreachable!() };
    a.assinatura_conta[0] ^= 1;
    let boa_x = retirar(&[[92; 32]], "boa");
    let mut ruim_x = retirar(&[[91; 32], [92; 32]], "ruim");
    ruim_x.assinatura_conta[0] ^= 1;
    let da = lr.resumo();
    assert!(!recusas::recusado(&da, &ruim_a.para_json().unwrap()), "a memória ainda não viu as ruins");
    let itens: Vec<(String, String)> = [ruim_a.clone(), boa_a.clone()]
        .iter()
        .map(|a| ("a".to_string(), a.para_json().unwrap()))
        .chain([ruim_x.clone(), boa_x.clone()].iter().map(|x| ("x".to_string(), x.para_json().unwrap())))
        .collect();
    super::viagem::aplicar_itens(&mut b.conn, &lr, &itens, "caixa-t010", &rotulo(0x10)).unwrap();
    let reg = guardado::registro(&b.conn, &lr).unwrap().1;
    assert!(reg.conhecidas.contains(&[93; 32]) && !reg.conhecidas.contains(&[94; 32]));
    let guardadas = guardado::retiradas(&b.conn).unwrap();
    assert!(guardadas.contains(&boa_x) && !guardadas.contains(&ruim_x));
    assert!(
        recusas::recusado(&da, &ruim_a.para_json().unwrap()) && recusas::recusado(&da, &ruim_x.para_json().unwrap())
    );
    assert!(
        !recusas::recusado(&da, &boa_a.para_json().unwrap()) && !recusas::recusado(&da, &boa_x.para_json().unwrap())
    );
}

/// 010 (T009, P(-1); B-6 das revisões 27 e 29): o aviso de itens de conta desconhecida que um caixa deu some quando
/// esse caixa é retirado (antes, ficava aceso sem o usuário poder resolver); o de outro caixa, ainda autorizado, fica.
#[test]
fn t009_o_aviso_de_um_caixa_retirado_some() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::RetiradaLoja;
    let b = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    aprovar_de_mentira(&b, &ana, [61; 32], "disp-q", "Caixa Q");
    aprovar_de_mentira(&b, &ana, [62; 32], "disp-r", "Caixa R");
    let de = |d: &str| format!("{}:{d}", crate::sync::CHAVE_P4_DESCONHECIDOS);
    config::gravar(&b.conn, &de("disp-q"), "3").unwrap();
    config::gravar(&b.conn, &de("disp-r"), "2").unwrap();
    assert_eq!(crate::sync::p4_desconhecidos(&b.conn).unwrap(), 3);
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let x = RetiradaLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &lr.loja_id,
        &[[61; 32]],
        "perdido",
        &crate::tempo::agora(),
        &[0xEE; 32],
    )
    .unwrap();
    guardado::aplicar(&b.conn, &lr, &[], &[], &[], std::slice::from_ref(&x)).unwrap();
    assert_eq!(config::ler(&b.conn, &de("disp-q")).unwrap(), None, "o do caixa retirado saiu");
    assert_eq!(crate::sync::p4_desconhecidos(&b.conn).unwrap(), 2, "o do caixa autorizado fica");
}

/// 010 (T009, P3): os gerentes que aprovaram computadores, para "retirar tudo o que a conta aprovou": a conta, o nome
/// e quantos continuam autorizados (a retirada desconta). Sem linha-raiz, a lista é vazia.
#[test]
fn t009_os_gerentes_que_aprovaram() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::RetiradaLoja;
    assert!(crate::sync::gerentes_que_aprovaram(&Banco::em_memoria().unwrap().conn).unwrap().is_empty());
    let b = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    aprovar_de_mentira(&b, &ana, [71; 32], "disp-s", "Caixa S");
    aprovar_de_mentira(&b, &ana, [72; 32], "disp-t", "Caixa T");
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let da_ana = |b: &Banco| {
        let l = crate::sync::gerentes_que_aprovaram(&b.conn).unwrap();
        let g = l.iter().find(|g| g["conta"] == crate::troca::protocolo4::hex(&ac.conta)).cloned().unwrap();
        assert_eq!(g["nome"], "Ana");
        g["autorizados"].as_u64().unwrap()
    };
    let antes = da_ana(&b);
    assert!(antes >= 2, "{antes}");
    let x = RetiradaLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &lr.loja_id,
        &[[71; 32]],
        "perdido",
        &crate::tempo::agora(),
        &[0xEE; 32],
    )
    .unwrap();
    guardado::aplicar(&b.conn, &lr, &[], &[], &[], std::slice::from_ref(&x)).unwrap();
    assert_eq!(da_ana(&b), antes - 1, "a retirada desconta");
    // Revisão 31, M1: este computador (a chave anotada) não conta entre os que dá para retirar.
    let retiraveis = |b: &Banco| {
        let l = crate::sync::gerentes_que_aprovaram(&b.conn).unwrap();
        l.iter().find(|g| g["conta"] == crate::troca::protocolo4::hex(&ac.conta)).unwrap()["retiraveis"]
            .as_u64()
            .unwrap()
    };
    assert_eq!(retiraveis(&b), antes - 1, "sem a chave anotada, todas contam");
    config::gravar(&b.conn, "p4_chave_publica", &crate::troca::protocolo4::hex(&[72; 32])).unwrap();
    assert_eq!(retiraveis(&b), antes - 2, "a deste computador não conta");
    assert_eq!(da_ana(&b), antes - 1, "mas continua entre os aprovados");
}

/// 010 (T008, P2): as páginas respeitam o tamanho **no fio** (com as aspas escapadas), na ordem, sem perder nada.
#[test]
fn t008_as_paginas_respeitam_o_tamanho_no_fio() {
    use super::viagem::paginar;
    // Cada item: o tipo escapado (3) + o texto escapado (4 aspas viram 10) + 3 = 16 no fio; cru, seriam 12. A página:
    // os colchetes (2) e uma vírgula entre os itens: 2 itens são 35 bytes; 3, 52.
    let itens = vec![("a".to_string(), "\"\"\"\"".to_string()); 5];
    let p = paginar(itens.clone(), 40);
    assert_eq!(p.iter().map(Vec::len).collect::<Vec<_>>(), vec![2, 2, 1], "2 de 16 cabem em 40; 3 não");
    // Revisão 24, B4: o JSON de cada página nunca passa do máximo, nem no limite exato (com 34, 2 itens não cabem).
    for maximo in [34, 35, 40, 51, 52] {
        let p = paginar(itens.clone(), maximo);
        for pg in &p {
            let n = serde_json::to_string(pg).unwrap().len();
            assert!(n <= maximo, "máximo {maximo}: uma página com {n} bytes");
        }
        assert_eq!(p.concat(), itens, "na ordem, nada some");
    }
    assert_eq!(paginar(itens.clone(), 35).len(), 3, "35: 2 por página");
    assert_eq!(paginar(vec![], 40), vec![Vec::<(String, String)>::new()], "sem itens, uma página vazia");
    let um_grande = vec![("a".to_string(), "x".repeat(100))];
    assert_eq!(paginar(um_grande.clone(), 40), vec![um_grande], "o maior que o máximo fica sozinho");
}

// ---------------------------------------------------------------------------
// 010 (T015, P4): as duas fases da viagem com as passagens (desenho A §5.2, M-6, M-8, M-9, B-38, B-39).
// ---------------------------------------------------------------------------

mod t015_p4 {
    use super::*;
    use crate::troca::protocolo4::acao::{self, AcaoDeGerente, Quem};
    use crate::troca::protocolo4::contas::{AceitarVagas, CorpoEvento, Criacao, Criador, Evento, PassarVagas};
    use crate::troca::protocolo4::formato::Resumo;
    use crate::troca::protocolo4::loja::LinhaRaiz;
    use crate::troca::protocolo4::recusas;

    /// Uma loja com a Ana (a primeira) e a Bia (criada pela Ana com 2 vagas), as duas com a ação aberta.
    pub(super) struct Loja {
        pub b: Banco,
        pub lr: LinhaRaiz,
        pub ana: AcaoDeGerente,
        pub bia: AcaoDeGerente,
    }

    pub(super) fn loja() -> Loja {
        let b = Banco::em_memoria().unwrap();
        let (ana_id, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let bia_id = crate::usuarios::criar(&b.conn, &b.dispositivo, "Bia", "balcao-bia-1", true).unwrap().id;
        crate::usuarios::definir_gerente(&b.conn, &bia_id, true).unwrap();
        let ana = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana_id)).unwrap();
        acao::criar_conta(&b.conn, &ana, &bia_id, "senha-da-bia").unwrap();
        let lr = guardado::raiz(&b.conn).unwrap().unwrap();
        let ana = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana_id)).unwrap();
        let bia = acao::abrir(&b.conn, "senha-da-bia", Quem::SoDoUsuario(&bia_id)).unwrap();
        Loja { b, lr, ana, bia }
    }

    impl Loja {
        fn ponta(&self, ac: &AcaoDeGerente) -> (u32, Resumo) {
            guardado::contas(&self.b.conn, &self.lr).unwrap().ponta(&ac.conta).unwrap()
        }

        fn saldo(&self, ac: &AcaoDeGerente) -> Option<u32> {
            guardado::contas(&self.b.conn, &self.lr).unwrap().saldo_da_ponta(&ac.conta)
        }

        /// Um evento de `ac` sobre a `ponta`, com a data `quando` (para variar o corpo).
        fn evento(&self, ac: &AcaoDeGerente, ponta: (u32, Resumo), corpo: CorpoEvento, quando: &str) -> Evento {
            Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, quando)
        }

        fn passar(&self, ac: &AcaoDeGerente, para: Resumo, vagas: u32, quando: &str) -> Evento {
            self.evento(ac, self.ponta(ac), CorpoEvento::PassarVagas(PassarVagas { para, vagas }), quando)
        }

        /// Guarda direto (como um evento da própria origem).
        fn guardar(&self, e: &Evento) {
            guardado::aplicar(&self.b.conn, &self.lr, &[], std::slice::from_ref(e), &[], &[]).unwrap();
            assert!(self.guardado(e), "o evento de preparo vale");
        }

        fn guardado(&self, e: &Evento) -> bool {
            guardado::criacoes_e_eventos(&self.b.conn).unwrap().1.iter().any(|g| g.resumo() == e.resumo())
        }

        /// Enche a corrente da Ana até as 20 mudanças (passagens de 1 vaga para contas que não existem).
        fn encher_a_ana(&self) {
            let mut i = 0u8;
            while guardado::contas(&self.b.conn, &self.lr).unwrap().mudancas_restantes(&self.ana.conta) != Some(0) {
                i += 1;
                assert!(i <= 40, "as mudanças da Ana não se gastaram (o laço teria prendido a bateria)");
                let e = self.passar(&self.ana, [i; 32], 1, &format!("2026-12-02T09:00:{i:02}Z"));
                self.guardar(&e);
            }
        }

        /// Uma passada pela `aplicar_itens` de verdade.
        fn viagem(&mut self, itens: &[(&str, String)]) {
            let itens: Vec<(String, String)> = itens.iter().map(|(t, j)| (t.to_string(), j.clone())).collect();
            viagem::aplicar_itens(&mut self.b.conn, &self.lr, &itens, "caixa-t015", &rotulo(0x15)).unwrap();
        }
    }

    fn e(ev: &Evento) -> (&'static str, String) {
        ("e", ev.para_json().unwrap())
    }

    fn aceitar(passagens: Vec<Resumo>) -> CorpoEvento {
        CorpoEvento::AceitarVagas(AceitarVagas { passagens })
    }

    /// 010 (T015, §5.6 item 13b; M-6): a passagem P é recusada por teto numa passada (e vai à memória); numa passada
    /// seguinte chegam o aceitar A, que cita P, e P de novo: A vale, igual a um computador que viu P e A juntos. O mesmo
    /// banco reaberto (sem memória) dá o mesmo estado. Com o filtro da memória valendo também para as passagens, P
    /// sumiria da entrada e A ficaria esperando.
    #[test]
    fn t015_o_aceitar_depois_da_passagem_recusada() {
        let mut l = loja();
        l.encher_a_ana();
        let p = l.passar(&l.ana, l.bia.conta, 5, "2026-12-02T10:00:00Z");
        l.viagem(&[e(&p)]);
        assert!(!l.guardado(&p), "P recusada por teto");
        assert!(recusas::recusado(&l.lr.resumo(), &p.para_json().unwrap()), "P vai à memória");
        let a = l.evento(&l.bia, l.ponta(&l.bia), aceitar(vec![p.resumo()]), "2026-12-02T10:01:00Z");
        l.viagem(&[e(&p), e(&a)]);
        assert!(l.guardado(&a), "A vale: P foi conferida e recusada de novo, e isso libera a citação");
        assert_eq!(l.saldo(&l.bia), Some(2), "P não soma");
        // O banco reaberto: o cálculo só do guardado dá o mesmo.
        let estado = guardado::contas(&l.b.conn, &l.lr).unwrap();
        assert_eq!(estado.ponta(&l.bia.conta), Some((a.posicao, a.resumo())));
    }

    /// 010 (T015, §5.6 item 13d, pela `aplicar_itens`; M-8, B-38(b)): A (que cita P) e C (uma criação da Bia que só
    /// cabe com as vagas de P) chegam sem P, junto de uma cópia de P com a assinatura ruim. Nada é guardado e nada vai à
    /// memória (a cópia falsa não libera a citação). Quando P chega, tudo vale.
    #[test]
    fn t015_a_citada_ausente_segura_o_aceitar_pela_viagem() {
        let mut l = loja();
        let p = l.passar(&l.ana, l.bia.conta, 20, "2026-12-02T10:00:00Z");
        let mut falsa = p.clone();
        falsa.assinatura[0] ^= 1;
        let a = l.evento(&l.bia, l.ponta(&l.bia), aceitar(vec![p.resumo()]), "2026-12-02T10:01:00Z");
        // C: a Bia cria uma conta com 10 vagas sobre A (custo 11, que só cabe com as 20 de P).
        let par_bia = l.bia.par_conta().unwrap();
        let novo = loja_pacote_novo();
        let criador = Criador { par: &par_bia, conta: l.bia.conta, ponta: (a.posicao, a.resumo()) };
        let c = Criacao::assinar(
            &l.ana.par_loja().unwrap(),
            &novo,
            Some(&criador),
            &l.lr.loja_id,
            "0193a1b2-c3d4-7e5f-8a9b-00000000c0c0",
            10,
            false,
            [0; 32],
            [3; 32],
            "2026-12-02T10:02:00Z",
        );
        let c_json = c.para_json().unwrap();
        l.viagem(&[e(&a), ("c", c_json.clone()), e(&falsa)]);
        assert!(!l.guardado(&a), "A espera");
        let da = l.lr.resumo();
        assert!(!recusas::recusado(&da, &a.para_json().unwrap()), "A não vai à memória");
        assert!(!recusas::recusado(&da, &c_json), "C não vai à memória");
        l.viagem(&[e(&p), e(&a), ("c", c_json)]);
        assert!(l.guardado(&p) && l.guardado(&a), "P e A valem");
        let (cs, _, _) = guardado::criacoes_e_eventos(&l.b.conn).unwrap();
        assert!(cs.iter().any(|g| g.id() == c.id()), "C vale");
    }

    /// Uma assinatura Ed25519 de um `livres` (o `corpo`, no domínio dele) pela semente dada, válida mas diferente da do
    /// ring: o nonce sai de `variante` em vez do da RFC 8032. Prova que é o resumo (sem as assinaturas) que deduplica.
    fn outra_assinatura(semente: &[u8; 32], corpo: &[u8], variante: u8) -> [u8; 64] {
        use crate::troca::protocolo4::formato::DominioBeta;
        use curve25519_dalek::{constants::ED25519_BASEPOINT_POINT, scalar::Scalar};
        use ring::digest::{digest, SHA512};
        use ring::signature::KeyPair;
        let sha512 = |partes: &[&[u8]]| {
            let mut b = [0u8; 64];
            b.copy_from_slice(digest(&SHA512, &partes.concat()).as_ref());
            b
        };
        let mut a = [0u8; 32];
        a.copy_from_slice(&sha512(&[semente])[..32]);
        a[0] &= 248;
        a[31] &= 127;
        a[31] |= 64;
        let a = Scalar::from_bytes_mod_order(a);
        let par = ring::signature::Ed25519KeyPair::from_seed_unchecked(semente).unwrap();
        let mensagem = [DominioBeta::LivresLoja.marca(), corpo].concat();
        let r = Scalar::from_bytes_mod_order_wide(&sha512(&[b"outro nonce", &[variante], &mensagem]));
        let r_ponto = (ED25519_BASEPOINT_POINT * r).compress().to_bytes();
        let k = Scalar::from_bytes_mod_order_wide(&sha512(&[&r_ponto, par.public_key().as_ref(), &mensagem]));
        let mut assinatura = [0u8; 64];
        assinatura[..32].copy_from_slice(&r_ponto);
        assinatura[32..].copy_from_slice((r + k * a).as_bytes());
        assinatura
    }

    fn loja_pacote_novo() -> ring::signature::Ed25519KeyPair {
        ring::signature::Ed25519KeyPair::from_seed_unchecked(&[0x5c; 32]).unwrap()
    }

    /// 010 (T015, §5.6 item 13e; B-29, B-34, M-9): P (recusada por saldo) e A chegam na mesma página. A fase 1 recusa P
    /// pelo conteúdo (em `eventos_recusados`) e entrega isso à fase 2, que libera a citação sem conferir P de novo: A
    /// vale, igual ao cálculo de uma fase só.
    #[test]
    fn t015_o_aceitar_pela_aplicar_itens() {
        let mut l = loja();
        let p = l.passar(&l.ana, l.bia.conta, 63, "2026-12-02T10:00:00Z");
        let a = l.evento(&l.bia, l.ponta(&l.bia), aceitar(vec![p.resumo()]), "2026-12-02T10:01:00Z");
        let ((_, eventos, _, _), herdadas) =
            guardado::sem_os_recusados_e_herdadas(&l.b.conn, &l.lr, &[], &[p.clone(), a.clone()], &[], &[]).unwrap();
        assert!(herdadas.contains(&p.resumo()), "P recusada pelo saldo (60 < 63), entregue à fase 2");
        assert!(!eventos.iter().any(|x| x.resumo() == p.resumo()), "e fora da entrada da fase 2");
        l.viagem(&[e(&p), e(&a)]);
        assert!(l.guardado(&a), "A vale");
        assert!(!l.guardado(&p));
        assert_eq!(l.saldo(&l.bia), Some(2));
    }

    // ----- T015, P6: a origem (`acao.rs`) -----

    fn erro(r: crate::erro::Resultado<impl std::fmt::Debug>) -> String {
        r.unwrap_err().to_string()
    }

    /// 010 (T015, P6; desenho A §5.3): criar entrega `min(2, saldo − 1)`; com saldo 0, recusa com texto; o sucessor
    /// entrega o saldo inteiro e a 4ª é recusada; a linha que já tem conta é recusada (B-8, §5.6 item 19), sem gravar.
    #[test]
    fn t015_a_origem_cria_pelo_orcamento() {
        let l = loja();
        let usuario = |n: u32| {
            let id = crate::usuarios::criar(&l.b.conn, &l.b.dispositivo, &format!("Pessoa {n}"), "balcao-1234", true)
                .unwrap()
                .id;
            crate::usuarios::definir_gerente(&l.b.conn, &id, true).unwrap();
            id
        };
        let contas = || guardado::contas(&l.b.conn, &l.lr).unwrap();
        // A Bia tem 2: cria com 1 (custo 2) e fica com 0.
        let caio = acao::criar_conta(&l.b.conn, &l.bia, &usuario(1), "senha-do-caio").unwrap();
        assert_eq!(contas().saldo(&caio, &caio), Some(1), "entrega min(2, 2 − 1)");
        assert_eq!(l.saldo(&l.bia), Some(0));
        let criacoes_antes = guardado::criacoes_e_eventos(&l.b.conn).unwrap().0.len();
        assert_eq!(erro(acao::criar_conta(&l.b.conn, &l.bia, &usuario(2), "s-1234")), acao::TEXTO_SEM_VAGAS);
        // B-8: a linha do Caio já tem conta.
        let caio_id = contas().conta(&caio).unwrap().usuario_id.clone();
        assert_eq!(erro(acao::criar_conta(&l.b.conn, &l.ana, &caio_id, "s-1234")), acao::TEXTO_JA_E_GERENTE);
        assert_eq!(guardado::criacoes_e_eventos(&l.b.conn).unwrap().0.len(), criacoes_antes, "nada foi gravado");
        // O sucessor da Bia, sem saldo: entrega 0 e vale; a 4ª é recusada.
        for i in 0..3 {
            let s = acao::criar_sucessor(&l.b.conn, &l.bia, &usuario(10 + i), "s-1234").unwrap();
            assert_eq!(contas().saldo(&s, &s), Some(0));
        }
        assert_eq!(erro(acao::criar_sucessor(&l.b.conn, &l.bia, &usuario(20), "s-1234")), acao::TEXTO_SEM_SUCESSORES);
        assert_eq!(
            contas().mudancas_restantes(&l.bia.conta),
            Some(20 - 2),
            "o 1º cadeados e o Caio; não os sucessores"
        );
    }

    /// 010 (T015, P6; desenho A §5.3, §5.6 item 14): passar recusa 0, mais do que o saldo, uma conta que não é da loja e
    /// a própria conta; o que passa vale e tira do saldo.
    #[test]
    fn t015_a_origem_passa_vagas() {
        let l = loja();
        let campo = |r: crate::erro::Resultado<Resumo>| r.unwrap_err();
        assert!(campo(acao::passar_vagas(&l.b.conn, &l.ana, l.bia.conta, 0))
            .to_string()
            .contains(acao::TEXTO_PASSAR_QUANTAS));
        assert_eq!(erro(acao::passar_vagas(&l.b.conn, &l.ana, l.bia.conta, 61)), acao::TEXTO_PASSAR_DEMAIS);
        assert_eq!(erro(acao::passar_vagas(&l.b.conn, &l.ana, [7; 32], 1)), acao::TEXTO_PASSAR_PARA_QUEM);
        assert_eq!(erro(acao::passar_vagas(&l.b.conn, &l.ana, l.ana.conta, 1)), acao::TEXTO_PASSAR_PARA_QUEM);
        acao::passar_vagas(&l.b.conn, &l.ana, l.bia.conta, 60).unwrap();
        assert_eq!(l.saldo(&l.ana), Some(0));
    }

    /// 010 (T015, P6; §5.6 item 16, a origem; B-7, V13-B4): só a ação aberta pelo titular aceita; o aceitar cita até 8,
    /// as maiores primeiro, e o resto fica para o próximo; sem ofertas, recusa com texto.
    #[test]
    fn t015_a_origem_aceita_so_pelo_titular() {
        let l = loja();
        for v in 1..=10 {
            acao::passar_vagas(&l.b.conn, &l.ana, l.bia.conta, v).unwrap();
        }
        // A Bia pela tela de outro usuário (um gerente digitando por um operador): não é o titular.
        let bia_id = guardado::contas(&l.b.conn, &l.lr).unwrap().conta(&l.bia.conta).unwrap().usuario_id.clone();
        let pela_tela = acao::abrir(&l.b.conn, "senha-da-bia", Quem::DaTela(&bia_id)).unwrap();
        assert!(!pela_tela.titular());
        assert_eq!(erro(acao::aceitar_vagas(&l.b.conn, &pela_tela, None)), acao::TEXTO_SO_O_TITULAR);
        // O titular: as 8 maiores (10 a 3), depois as 2 que sobraram (2 e 1).
        assert_eq!(acao::aceitar_vagas(&l.b.conn, &l.bia, None).unwrap(), (3..=10).sum::<u32>());
        assert_eq!(acao::aceitar_vagas(&l.b.conn, &l.bia, None).unwrap(), 3);
        assert_eq!(l.saldo(&l.bia), Some(2 + 55));
        assert_eq!(erro(acao::aceitar_vagas(&l.b.conn, &l.bia, None)), acao::TEXTO_SEM_OFERTAS);
    }

    /// 010 (T015, P6; §5.6 item 18; B-12): abre a ação; chega pela troca um evento novo da mesma conta; a gravação cita a
    /// ponta nova (com o estado de quando a ação abriu, citaria a velha e viraria bifurcação).
    #[test]
    fn t015_a_ponta_relida_na_gravacao() {
        let l = loja();
        let aberta = &l.ana;
        // O evento que chega é da própria Ana (de outro computador): uma passagem para a Bia.
        let da_ana = l.passar(&l.ana, l.bia.conta, 3, "2026-12-02T10:00:00Z");
        l.guardar(&da_ana);
        let r = acao::passar_vagas(&l.b.conn, aberta, l.bia.conta, 2).unwrap();
        let (_, eventos, _) = guardado::criacoes_e_eventos(&l.b.conn).unwrap();
        let gravado = eventos.iter().find(|e| e.resumo() == r).unwrap();
        assert_eq!(gravado.anterior, da_ana.resumo(), "cita a ponta nova");
        assert_eq!(l.saldo(&l.ana), Some(60 - 3 - 2));
    }

    /// 010 (T015, parecer 48, M-3; B-12): a ponta relida também no `criar_conta`, no `criar_sucessor`, no
    /// `aceitar_vagas` e no `trocar_senha`. Antes de cada ação, chega pela troca um evento novo da mesma conta (de outro
    /// computador); a gravação cita esse evento, e não a ponta de quando a ação abriu (que viraria bifurcação).
    #[test]
    fn t015_a_ponta_relida_em_todas_as_acoes() {
        let l = loja();
        let (ana, bia) = (&l.ana, &l.bia);
        let chega = |de: &AcaoDeGerente, para: Resumo, quando: &str| -> Resumo {
            let e = l.passar(de, para, 1, quando);
            l.guardar(&e);
            e.resumo()
        };
        let criacao = |id: Resumo| -> Criacao {
            guardado::criacoes_e_eventos(&l.b.conn).unwrap().0.into_iter().find(|c| c.id() == id).unwrap()
        };
        // Criar.
        let novo = chega(ana, bia.conta, "2026-12-02T13:00:00Z");
        let id = acao::criar_conta(&l.b.conn, ana, "0193a1b2-c3d4-7e5f-8a9b-00000000f001", "senha-1").unwrap();
        assert_eq!(criacao(id).criador_anterior, novo, "criar_conta cita a ponta nova");
        // Criar o sucessor.
        let novo = chega(ana, bia.conta, "2026-12-02T13:00:01Z");
        let id = acao::criar_sucessor(&l.b.conn, ana, "0193a1b2-c3d4-7e5f-8a9b-00000000f002", "senha-2").unwrap();
        assert_eq!(criacao(id).criador_anterior, novo, "criar_sucessor cita a ponta nova");
        // Aceitar (a Bia tem as passagens da Ana; chega um evento da própria Bia).
        let novo = chega(bia, ana.conta, "2026-12-02T13:00:02Z");
        acao::aceitar_vagas(&l.b.conn, bia, None).unwrap();
        assert_eq!(l.ponta(bia).0, 3, "um nó depois do que chegou");
        let (_, eventos, _) = guardado::criacoes_e_eventos(&l.b.conn).unwrap();
        let aceite = eventos.iter().find(|e| e.conta == bia.conta && matches!(e.corpo, CorpoEvento::AceitarVagas(_)));
        assert_eq!(aceite.unwrap().anterior, novo, "aceitar_vagas cita a ponta nova");
        // Trocar a senha (a Bia, que tem mudanças).
        let novo = chega(bia, ana.conta, "2026-12-02T13:00:03Z");
        acao::trocar_senha(&l.b.conn, bia, "senha-da-bia-2").unwrap();
        let (_, eventos, _) = guardado::criacoes_e_eventos(&l.b.conn).unwrap();
        let troca = eventos.iter().filter(|e| e.conta == bia.conta && matches!(e.corpo, CorpoEvento::Cadeados(_)));
        assert_eq!(troca.max_by_key(|e| e.posicao).unwrap().anterior, novo, "trocar_senha cita a ponta nova");
    }

    /// 010 (T015, §5.6 item 21; doc 23 §4.2): G1 cria G2, G2 cria G3, G1 passa vagas, G2 aceita e cria G5, G3 retira o
    /// computador roubado. Um computador novo recebe tudo numa passada de 4 páginas embaralhadas e fica com o mesmo
    /// registro e os mesmos saldos.
    #[test]
    fn t015_o_registro_de_4_paginas_embaralhadas_com_vagas() {
        let l = loja();
        let pessoa = |nome: &str| {
            let id = crate::usuarios::criar(&l.b.conn, &l.b.dispositivo, nome, "balcao-1234", true).unwrap().id;
            crate::usuarios::definir_gerente(&l.b.conn, &id, true).unwrap();
            id
        };
        let caio_id = pessoa("Caio");
        acao::criar_conta(&l.b.conn, &l.bia, &caio_id, "senha-do-caio").unwrap();
        acao::passar_vagas(&l.b.conn, &l.ana, l.bia.conta, 10).unwrap();
        assert_eq!(acao::aceitar_vagas(&l.b.conn, &l.bia, None).unwrap(), 10);
        let davi_id = pessoa("Davi");
        let davi = acao::criar_conta(&l.b.conn, &l.bia, &davi_id, "senha-do-davi").unwrap();
        aprovar_de_mentira(&l.b, &l.ana.usuario_id, [61; 32], "disp-roubado", "Caixa Roubado");
        let caio = acao::abrir(&l.b.conn, "senha-do-caio", Quem::SoDoUsuario(&caio_id)).unwrap();
        let x = crate::troca::protocolo4::registro_plano::RetiradaLoja::assinar(
            &caio.par_loja().unwrap(),
            &caio.par_conta().unwrap(),
            caio.conta,
            &l.lr.loja_id,
            &[[61; 32]],
            "roubado",
            &crate::tempo::agora(),
            &[0xEE; 32],
        )
        .unwrap();
        guardado::aplicar(&l.b.conn, &l.lr, &[], &[], &[], &[x]).unwrap();
        // O computador novo: as 4 páginas embaralhadas (o registro invertido e repartido de 4 em 4).
        let (_, mut itens) = itens_da_copia(&l.b);
        itens.reverse();
        let mut passada = viagem::Passada::default();
        for k in 0..4 {
            let pagina: Vec<(String, String)> = itens.iter().skip(k).step_by(4).cloned().collect();
            assert!(!pagina.is_empty());
            passada.juntar(k, 4, pagina).unwrap();
        }
        let mut novo = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&novo.conn, &l.lr).unwrap();
        viagem::aplicar_itens(&mut novo.conn, &l.lr, &passada.itens, "caixa-1", &rotulo(0x21)).unwrap();
        assert_eq!(
            guardado::resumo_do_registro(&novo.conn).unwrap(),
            guardado::resumo_do_registro(&l.b.conn).unwrap(),
            "o mesmo registro"
        );
        let la = guardado::contas(&l.b.conn, &l.lr).unwrap();
        let aqui = guardado::contas(&novo.conn, &l.lr).unwrap();
        for conta in [l.ana.conta, l.bia.conta, caio.conta, davi] {
            assert_eq!(aqui.saldo_da_ponta(&conta), la.saldo_da_ponta(&conta), "o mesmo saldo");
        }
        // A Bia: tinha 2; criou o Caio (com 1, custo 2); aceitou 10; criou o Davi (com 2, custo 3).
        assert_eq!(aqui.saldo_da_ponta(&l.bia.conta), Some(7), "2 − 2 + 10 − 3");
    }

    /// 010 (T015, §5.6 item 13g; B-35, B-40): o aceitar A, segurado por uma P ausente, o nó seguinte a ele e a criação C
    /// que só cabe com as vagas dele não contam como "de conta desconhecida". Contam o item de uma conta de fato
    /// desconhecida e o dependente de um nó recusado por teto.
    #[test]
    fn t015_o_aceitar_segurado_nao_e_de_conta_desconhecida() {
        let l = loja();
        l.encher_a_ana();
        let ausente = [0x99; 32];
        let a = l.evento(&l.bia, l.ponta(&l.bia), aceitar(vec![ausente]), "2026-12-02T10:01:00Z");
        let seguinte = l.evento(
            &l.bia,
            (a.posicao, a.resumo()),
            CorpoEvento::PassarVagas(PassarVagas { para: l.ana.conta, vagas: 1 }),
            "2026-12-02T10:02:00Z",
        );
        let par_bia = l.bia.par_conta().unwrap();
        let novo = loja_pacote_novo();
        let criador = Criador { par: &par_bia, conta: l.bia.conta, ponta: (a.posicao, a.resumo()) };
        let c = Criacao::assinar(
            &l.ana.par_loja().unwrap(),
            &novo,
            Some(&criador),
            &l.lr.loja_id,
            "0193a1b2-c3d4-7e5f-8a9b-00000000c0c1",
            10,
            false,
            [0; 32],
            [3; 32],
            "2026-12-02T10:03:00Z",
        );
        // De uma conta que este computador não conhece.
        let estranho = Evento::assinar(
            &novo,
            [0x77; 32],
            (1, [0x77; 32]),
            CorpoEvento::PassarVagas(PassarVagas { para: [1; 32], vagas: 1 }),
            "2026-12-02T10:04:00Z",
        );
        // A recusada por teto (a Ana não tem mudanças) e um dependente dela.
        let teto = l.passar(&l.ana, l.bia.conta, 1, "2026-12-02T10:05:00Z");
        let depois_do_teto = l.evento(
            &l.ana,
            (teto.posicao, teto.resumo()),
            CorpoEvento::PassarVagas(PassarVagas { para: l.bia.conta, vagas: 1 }),
            "2026-12-02T10:06:00Z",
        );
        let (_, _, desconhecidos) = guardado::aplicar_com_relato(
            &l.b.conn,
            &l.lr,
            &[c],
            &[a, seguinte, estranho, teto, depois_do_teto],
            &[],
            &[],
        )
        .unwrap();
        // Sem a T015 (P5), seriam 5: A, o seguinte e C também contariam.
        assert_eq!(desconhecidos, 2, "o de conta desconhecida e o dependente do recusado por teto");
    }

    /// 010 (T015, §5.6 item 13f; M-9, B-39): (1) milhares de passagens de assinatura ruim, com corpos diferentes, de uma
    /// conta que vale; (2) centenas de passagens assinadas de verdade, acima do saldo, com corpos diferentes. Nos dois
    /// casos, a gravação reservada confere poucas assinaturas: as ruins saem na fase 1, e as recusadas pelo saldo vêm
    /// herdadas, sem conferir de novo.
    #[test]
    fn t015_r24_a_gravacao_nao_confere_as_passagens_falsas() {
        let mut l = loja();
        let ponta = l.ponta(&l.ana);
        let falsas: Vec<(&str, String)> = (0..2_000u32)
            .map(|i| {
                let mut x = l.evento(
                    &l.ana,
                    ponta,
                    CorpoEvento::PassarVagas(PassarVagas { para: l.bia.conta, vagas: 1 + i % 60 }),
                    &format!("2026-12-02T1{}:{:02}:{:02}Z", i / 3600, (i / 60) % 60, i % 60),
                );
                x.assinatura[0] ^= 1;
                e(&x)
            })
            .collect();
        l.viagem(&falsas);
        let na_gravacao = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        assert!(na_gravacao < 50, "(1) {na_gravacao} conferências com a gravação reservada");
        assert_eq!(l.saldo(&l.ana), Some(60), "nada foi passado");
        // (2) Passagens assinadas de verdade e recusadas pelo conteúdo. As recusadas pelo saldo já saem pela
        // `eventos_recusados`; as recusadas por teto (a Ana sem mudanças) só saem pelo conjunto herdado (B-39).
        let mut l = loja();
        l.encher_a_ana();
        let ponta = l.ponta(&l.ana);
        let teto: Vec<(&str, String)> = (0..300u32)
            .map(|i| {
                let x = l.evento(
                    &l.ana,
                    ponta,
                    CorpoEvento::PassarVagas(PassarVagas { para: l.bia.conta, vagas: 1 + i % 40 }),
                    &format!("2026-12-02T11:{:02}:{:02}Z", i / 60, i % 60),
                );
                e(&x)
            })
            .collect();
        let antes = l.saldo(&l.ana);
        // A linha de base: o que a gravação confere numa passada vazia (o guardado desta loja é maior que o de uma loja
        // nova, por causa das 18 passagens que encheram a Ana).
        l.viagem(&[]);
        let base = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        l.viagem(&teto);
        let na_gravacao = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        assert!(na_gravacao <= base + 10, "(2) {na_gravacao} conferências com a gravação reservada (base {base})");
        assert_eq!(l.saldo(&l.ana), antes, "nada foi passado");
    }

    /// 010 (T015, parecer 48, M-2; V11-B6 da B): com a loja de 80 contas guardadas de verdade, a origem recusa com o
    /// texto, sem gravar nada, tanto a criação comum quanto a sucessora da Bia (que ainda tem saldo, cota e lugar de
    /// sucessor). As 78 contas a mais são criações assinadas e gravadas pela gravação de sempre (sem Argon2).
    #[test]
    fn t015_a_origem_recusa_a_81a_conta() {
        use crate::troca::protocolo4::contas::{CONTAS_MAXIMAS, TEXTO_LIMITE_DE_CONTAS};
        use crate::troca::protocolo4::loja::{self, publica_de, Cadeados, Finalidade, Pacote};
        let l = loja();
        // Um só conjunto de cadeados para todas as contas novas (o primeiro evento de cada uma; F2).
        let pac = Pacote::novo().unwrap();
        let fechado =
            loja::fechar(&pac, "x", Finalidade::Senha, &l.lr.loja_id, &publica_de(&pac.par_conta().unwrap())).unwrap();
        let cad = Cadeados::novo(vec![(Finalidade::Senha, fechado)]).unwrap();
        let mut eventos: Vec<Evento> = Vec::new();
        let par_loja = l.ana.par_loja().unwrap();
        let par_ana = l.ana.par_conta().unwrap();
        let mut n = 0u32;
        let mut criacoes: Vec<Criacao> = Vec::new();
        let mut criar = |par: &ring::signature::Ed25519KeyPair,
                         conta: Resumo,
                         ponta: &mut (u32, Resumo),
                         vagas: u32,
                         sucessor: bool|
         -> (ring::signature::Ed25519KeyPair, Resumo) {
            n += 1;
            let novo = loja_pacote_novo();
            let criador = Criador { par, conta, ponta: *ponta };
            let c = Criacao::assinar(
                &par_loja,
                &novo,
                Some(&criador),
                &l.lr.loja_id,
                &format!("0193a1b2-c3d4-7e5f-8a9b-5{n:011}"),
                vagas,
                sucessor,
                [0; 32],
                cad.resumo(),
                "2026-12-02T11:00:00Z",
            );
            *ponta = (ponta.0 + 1, c.id());
            let id = c.id();
            criacoes.push(c);
            (novo, id)
        };
        // A Ana cria 18 contas com 2 vagas; cada uma cria 2 comuns (0 vagas), e as 8 primeiras, 3 sucessoras: 2 + 18 +
        // 36 + 24 = 80.
        let mut ponta_ana = l.ponta(&l.ana);
        let mut filhas = Vec::new();
        for _ in 0..18 {
            filhas.push(criar(&par_ana, l.ana.conta, &mut ponta_ana, 2, false));
        }
        for (k, (par, conta)) in filhas.iter().enumerate() {
            let c =
                Evento::assinar(par, *conta, (0, *conta), CorpoEvento::Cadeados(cad.clone()), "2026-12-02T11:00:00Z");
            let mut ponta = (1, c.resumo());
            eventos.push(c);
            for _ in 0..2 {
                criar(par, *conta, &mut ponta, 0, false);
            }
            if k < 8 {
                for _ in 0..3 {
                    criar(par, *conta, &mut ponta, 0, true);
                }
            }
        }
        guardado::aplicar(&l.b.conn, &l.lr, &criacoes, &eventos, &[], &[]).unwrap();
        let estado = guardado::contas(&l.b.conn, &l.lr).unwrap();
        assert_eq!(estado.contas.len(), CONTAS_MAXIMAS, "a loja está cheia");
        let linhas =
            |b: &Banco| -> i64 { b.conn.query_row("SELECT COUNT(*) FROM conta_evento", [], |r| r.get(0)).unwrap() };
        let antes = linhas(&l.b);
        let bia = acao::abrir(&l.b.conn, "senha-da-bia", Quem::SoDoUsuario(&l.bia.usuario_id)).unwrap();
        let comum = acao::criar_conta(&l.b.conn, &bia, "0193a1b2-c3d4-7e5f-8a9b-00000000d0d0", "senha-nova");
        assert_eq!(erro(comum), TEXTO_LIMITE_DE_CONTAS, "a criação comum");
        let sucessora = acao::criar_sucessor(&l.b.conn, &bia, "0193a1b2-c3d4-7e5f-8a9b-00000000d0d1", "senha-nova");
        assert_eq!(erro(sucessora), acao::TEXTO_SAIDA_LIMITE_DE_CONTAS, "a sucessora (017: diz o que fazer para sair)");
        assert_eq!(linhas(&l.b), antes, "nada foi gravado");
        // 017 (T011): a prévia da saída já diz isso, antes de a pessoa preencher qualquer coisa.
        let previa = acao::previa_da_saida(&l.b.conn, &bia.conta).unwrap().unwrap();
        assert_eq!((previa.loja_cheia, previa.sem_escolha), (true, acao::TEXTO_SAIDA_LIMITE_DE_CONTAS));
    }

    /// 010 (T015, parecer 48, B-2): duas passagens da Ana em dois ramos (a mesma ponta) dão à Bia mais de 63. A origem
    /// passa no máximo 63 (com texto, acima disso) e o sucessor nasce com 63; antes, os dois montavam um evento de forma
    /// inválida e davam um erro interno.
    #[test]
    fn t015_o_saldo_acima_de_63_na_origem() {
        let l = loja();
        let ponta = l.ponta(&l.ana);
        let ramo_a = l.evento(&l.ana, ponta, passar_para(l.bia.conta, 40), "2026-12-02T12:00:00Z");
        let ramo_b = l.evento(&l.ana, ponta, passar_para(l.bia.conta, 40), "2026-12-02T12:00:01Z");
        l.guardar(&ramo_a);
        l.guardar(&ramo_b);
        assert_eq!(acao::aceitar_vagas(&l.b.conn, &l.bia, None).unwrap(), 80);
        assert_eq!(l.saldo(&l.bia), Some(82));
        assert_eq!(erro(acao::passar_vagas(&l.b.conn, &l.bia, l.ana.conta, 70)), acao::TEXTO_PASSAR_QUANTAS);
        let id = acao::criar_sucessor(&l.b.conn, &l.bia, "0193a1b2-c3d4-7e5f-8a9b-00000000e0e0", "senha-nova").unwrap();
        let estado = guardado::contas(&l.b.conn, &l.lr).unwrap();
        assert_eq!(estado.saldo(&id, &id), Some(63), "o sucessor nasce com 63");
    }

    /// 010 (T020, §10.6 item 14d; B-19): o item `livres` de uma conta que este computador não conhece entra no número
    /// dos desconhecidos da viagem (o aviso), como a aprovação e a retirada; ele não é guardado.
    #[test]
    fn t020_o_livres_desconhecido_entra_no_aviso() {
        use crate::troca::protocolo4::registro_plano::Livres;
        let mut l = loja();
        let estranho = Livres::assinar(
            &l.ana.par_loja().unwrap(),
            &loja_pacote_novo(),
            [0x77; 32],
            &l.lr.loja_id,
            9,
            vec![],
            "2026-12-03T12:00:00Z",
        );
        let itens = vec![("l".to_string(), estranho.para_json().unwrap()); 30];
        let n = viagem::aplicar_itens(&mut l.b.conn, &l.lr, &itens, "caixa-t020", &rotulo(0x20)).unwrap();
        assert_eq!(n, 1, "um desconhecido");
        assert!(!guardado::livres_guardados(&l.b.conn).unwrap().contains(&estranho), "não é guardado");
    }

    /// 010 (T020; mutante N1b da campanha `opus_0412_mut3`): o `livres` de uma conta cuja criação veio na mesma viagem
    /// tem a chave conhecida e a assinatura conferida no preparo, mas a criação não vale (acima do saldo de quem cria),
    /// então a conta continua desconhecida e o item entra no número do aviso. Mandado 30 vezes na viagem, cada vez com
    /// **outra** assinatura válida da conta (Ed25519 com outro nonce: o JSON muda, o resumo não), conta **uma** vez: as
    /// cópias com o mesmo resumo saem no preparo. Cópias idênticas já saíam pelo JSON; sem a deduplicação pelo resumo, o
    /// aviso contava 30.
    #[test]
    fn t020_o_livres_repetido_de_conta_recusada_conta_uma_vez_no_aviso() {
        use crate::troca::protocolo4::registro_plano::Livres;
        let aviso = |copias: usize| -> (usize, bool) {
            let mut l = loja();
            let par_bia = l.bia.par_conta().unwrap();
            let novo = loja_pacote_novo();
            let criador = Criador { par: &par_bia, conta: l.bia.conta, ponta: l.ponta(&l.bia) };
            let c = Criacao::assinar(
                &l.ana.par_loja().unwrap(),
                &novo,
                Some(&criador),
                &l.lr.loja_id,
                "0193a1b2-c3d4-7e5f-8a9b-00000000c1c1",
                // 10 vagas custam 11, acima do saldo da Bia: a criação é lida (forma boa), mas a conta não vale.
                10,
                false,
                [0; 32],
                [3; 32],
                "2026-12-04T09:00:00Z",
            );
            let livres = Livres::assinar(
                &l.ana.par_loja().unwrap(),
                &novo,
                c.id(),
                &l.lr.loja_id,
                9,
                vec![],
                "2026-12-04T09:00:00Z",
            );
            let mut itens = vec![("c".to_string(), c.para_json().unwrap())];
            itens.extend((0..copias).map(|i| {
                let mut x = livres.clone();
                if i > 0 {
                    x.assinatura_conta = outra_assinatura(&[0x5c; 32], &x.corpo(), i as u8);
                    // Cada variante vale de verdade (senão seria recusada antes e o teste passaria à toa).
                    assert_ne!(x.assinatura_conta, livres.assinatura_conta);
                    assert_eq!(x.resumo(), livres.resumo());
                    assert!(crate::troca::protocolo4::formato::conferir(
                        crate::troca::protocolo4::formato::DominioBeta::LivresLoja,
                        &c.chave_nova,
                        &x.corpo(),
                        &x.assinatura_conta
                    ));
                }
                ("l".to_string(), x.para_json().unwrap())
            }));
            let n = viagem::aplicar_itens(&mut l.b.conn, &l.lr, &itens, "caixa-t020", &rotulo(0x21)).unwrap();
            let desconhecida = guardado::contas(&l.b.conn, &l.lr).unwrap().conta(&c.id()).is_none();
            assert!(!guardado::livres_guardados(&l.b.conn).unwrap().contains(&livres), "não é guardado");
            (n, desconhecida)
        };
        let (uma, recusada) = aviso(1);
        assert!(recusada, "a criação de 10 vagas não cabe no saldo da Bia");
        assert!(uma >= 1, "o livres da conta recusada entra no aviso: {uma}");
        assert_eq!(aviso(30).0, uma, "30 cópias contam como uma");
    }

    /// 010 (T020, parecer 58, M-3): 300 itens `livres` de forma boa e assinatura da loja trocada, com corpos diferentes,
    /// numa passada. A forma e a assinatura da loja são conferidas na fase 1 (fora da gravação reservada); a gravação
    /// confere poucas assinaturas. Antes, as 300 eram conferidas com a gravação reservada.
    #[test]
    fn t020_a_gravacao_nao_confere_os_livres_falsos() {
        use crate::troca::protocolo4::registro_plano::Livres;
        let mut l = loja();
        let falsos: Vec<(&str, String)> = (0..300u32)
            .map(|i| {
                let mut x = Livres::assinar(
                    &l.ana.par_loja().unwrap(),
                    &l.ana.par_conta().unwrap(),
                    l.ana.conta,
                    &l.lr.loja_id,
                    2 + i,
                    vec!["backup".into()],
                    "2026-12-03T12:00:00Z",
                );
                x.assinatura_loja[0] ^= 1;
                ("l", x.para_json().unwrap())
            })
            .collect();
        let antes = guardado::livres(&l.b.conn, &l.lr, &guardado::contas(&l.b.conn, &l.lr).unwrap()).unwrap();
        l.viagem(&falsos);
        let na_gravacao = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        assert!(na_gravacao < 50, "{na_gravacao} conferências com a gravação reservada");
        let depois = guardado::livres(&l.b.conn, &l.lr, &guardado::contas(&l.b.conn, &l.lr).unwrap()).unwrap();
        assert_eq!(depois, antes, "nada mudou");
    }

    #[test]
    fn t020_viagem_livres_legitimo_repetido_tem_custo_constante_na_reserva() {
        let mut l = loja();
        let item = guardado::livres_guardados(&l.b.conn).unwrap().pop().unwrap();
        let json = item.para_json().unwrap();
        l.viagem(&[("l", json.clone())]);
        let base = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        let mut lote = vec![("l", json); 300];
        let mut adulterado = item.clone();
        adulterado.assinatura_conta[0] ^= 1;
        lote.insert(0, ("l", adulterado.para_json().unwrap()));
        l.viagem(&lote);
        let repetida = viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get());
        assert!(repetida <= base + 1, "uma ocorrência: {base}, repetidas: {repetida}");
        assert_eq!(guardado::livres_guardados(&l.b.conn).unwrap(), vec![item]);
    }

    #[test]
    fn t020_vencedor_novo_com_assinatura_incorreta_nas_duas_ordens() {
        use crate::troca::protocolo4::registro_plano::Livres;
        let mut custos = Vec::new();
        for ordem in [0, 1, 2] {
            let mut l = loja();
            let item = Livres::assinar(
                &l.ana.par_loja().unwrap(),
                &l.ana.par_conta().unwrap(),
                l.ana.conta,
                &l.lr.loja_id,
                3,
                vec!["backup".into()],
                "2026-12-03T12:00:00Z",
            );
            assert!(!guardado::livres_guardados(&l.b.conn).unwrap().contains(&item));
            let mut incorreto = item.clone();
            incorreto.assinatura_conta[0] ^= 1;
            let bom = ("l", item.para_json().unwrap());
            let ruim = ("l", incorreto.para_json().unwrap());
            let lote = match ordem {
                0 => vec![bom],
                1 => vec![ruim, bom],
                _ => vec![bom, ruim],
            };
            l.viagem(&lote);
            custos.push(viagem::CONFERIDAS_NA_GRAVACAO.with(|c| c.get()));
            assert_eq!(guardado::livres_guardados(&l.b.conn).unwrap(), vec![item]);
        }
        assert_eq!(custos, vec![custos[0]; 3]);
    }

    /// 010 (T020, parecer 58, B-3; §10.6 item 10, a segunda metade): o item de uma conta que ainda não chegou espera
    /// (não é guardado nem lembrado como recusa); na passada seguinte, com a criação da conta, ele vale.
    #[test]
    fn t020_o_livres_da_conta_que_chega_depois_vale() {
        let mut l = loja();
        let (criacao, primeiro, item) = criar_caio_em_outro_caixa(&l);
        let so_o_item = vec![("l", item.para_json().unwrap())];
        l.viagem(&so_o_item);
        assert!(!guardado::livres_guardados(&l.b.conn).unwrap().contains(&item), "espera");
        // Na passada seguinte, com a criação (e o primeiro evento) da conta, o item vale.
        let mut tudo: Vec<(&str, String)> = vec![("c", criacao.para_json().unwrap())];
        tudo.extend(primeiro.iter().map(e));
        tudo.extend(so_o_item);
        l.viagem(&tudo);
        let estado = guardado::contas(&l.b.conn, &l.lr).unwrap();
        assert_eq!(guardado::livres(&l.b.conn, &l.lr, &estado).unwrap(), Some(item), "com a criação, vale");
    }

    fn criar_caio_em_outro_caixa(l: &Loja) -> (Criacao, Vec<Evento>, crate::troca::protocolo4::registro_plano::Livres) {
        use crate::troca::protocolo4::registro_plano::Livres;
        // A Ana cria a conta do Caio em outro computador; aqui, primeiro chega só o item assinado pelo Caio.
        let outro = Banco::em_memoria().unwrap();
        let r = crate::troca::protocolo4::ingresso::registro_da_entrada(&l.b.conn, &l.lr).unwrap();
        crate::troca::protocolo4::ingresso::aplicar_entrada(&outro.conn, &r).unwrap();
        let caio_id =
            crate::usuarios::criar(&outro.conn, &outro.dispositivo, "Caio", "senha-do-caio", true).unwrap().id;
        crate::usuarios::definir_gerente(&outro.conn, &caio_id, true).unwrap();
        let caio_conta = acao::criar_conta(&outro.conn, &l.ana, &caio_id, "senha-do-caio").unwrap();
        let (cs, es, _) = guardado::criacoes_e_eventos(&outro.conn).unwrap();
        let criacao = cs.iter().find(|c| c.id() == caio_conta).unwrap().clone();
        let primeiro: Vec<Evento> = es.iter().filter(|e| e.conta == caio_conta).cloned().collect();
        let caio = acao::abrir(&outro.conn, "senha-do-caio", Quem::SoDoUsuario(&caio_id)).unwrap();
        let item = Livres::assinar(
            &caio.par_loja().unwrap(),
            &caio.par_conta().unwrap(),
            caio.conta,
            &l.lr.loja_id,
            7,
            vec!["backup".into()],
            "2026-12-03T12:00:00Z",
        );
        (criacao, primeiro, item)
    }

    #[test]
    fn t020_criacao_entre_leitura_e_reserva_reverte_e_repete() {
        let mut l = loja();
        let (criacao, primeiro, item) = criar_caio_em_outro_caixa(&l);
        let passagem = l.passar(&l.ana, l.bia.conta, 1, "2026-12-03T12:00:05Z");
        let pacote = vec![("e".into(), passagem.para_json().unwrap()), ("l".into(), item.para_json().unwrap())];
        let raiz = l.lr.clone();
        viagem::ENTRE_FASES.set(Some(Box::new(move |conn| {
            assert!(conn.is_autocommit());
            let tx = conn.transaction().unwrap();
            guardado::aplicar(&tx, &raiz, &[criacao], &primeiro, &[], &[]).unwrap();
            tx.commit().unwrap();
        })));
        let dono = "caixa-t020-entre-fases";
        let copia = rotulo(0x32);
        let chave = format!("p4_registro_visto:{dono}");
        let erro = viagem::aplicar_itens(&mut l.b.conn, &l.lr, &pacote, dono, &copia).unwrap_err();
        assert_eq!(erro.to_string(), "O registro de gerentes mudou durante a troca. A próxima troca tenta de novo.");
        assert_eq!(config::ler(&l.b.conn, &chave).unwrap(), None);
        assert!(!l.guardado(&passagem), "a passagem do mesmo pacote também foi revertida");
        assert!(!guardado::livres_guardados(&l.b.conn).unwrap().contains(&item));
        assert_eq!(viagem::aplicar_itens(&mut l.b.conn, &l.lr, &pacote, dono, &copia).unwrap(), 0);
        assert_eq!(config::ler(&l.b.conn, &chave).unwrap(), Some(copia));
        assert!(l.guardado(&passagem));
        assert_eq!(guardado::livres_guardados(&l.b.conn).unwrap(), vec![item]);
    }

    fn passar_para(para: Resumo, vagas: u32) -> CorpoEvento {
        CorpoEvento::PassarVagas(PassarVagas { para, vagas })
    }
}

// ---------------------------------------------------------------------------
// 010 (T018): o validador da `usuario`, o passo único e a saída do C-06 (desenho A §8.5 e §9.5).
// ---------------------------------------------------------------------------

mod t018 {
    use super::*;
    use crate::sync::Alteracao;
    use crate::troca::protocolo4::contas::{Criacao, Evento};
    use crate::troca::protocolo4::loja::LinhaRaiz;
    use crate::usuarios::MARCADOR_DE_GERENTE;
    use std::path::PathBuf;

    /// O registro de A num momento (para fazer uma passada dele em B).
    #[derive(Clone)]
    struct Registro(LinhaRaiz, Vec<Criacao>, Vec<Evento>);

    /// Uma passada do registro (a junção da viagem): o que A tinha no momento do retrato chega a B.
    fn juntar(conn: &Connection, r: &Registro) {
        guardado::aplicar_com_relato(conn, &r.0, &r.1, &r.2, &[], &[]).unwrap();
    }

    /// Parecer 115, M-3 (T023): a regra de produção (`guardado::como_01`), e não uma cópia dela.
    fn ligado(v: &Value) -> bool {
        guardado::como_01(v) == Some(true)
    }

    /// A loja A (em arquivo, pela tela, com a Ana dentro; senha "1234") e o computador B, aprovado sem rede (sem
    /// nenhuma linha da `usuario` ainda: elas chegam pela troca, nos testes).
    struct Duas {
        s: Servico,
        b: Banco,
        cb: PathBuf,
        disp_a: String,
        ana: String,
    }

    fn duas(nome: &str) -> Duas {
        let ca = temp(&format!("t018-{nome}-a"));
        let (a, ana) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let cb = temp(&format!("t018-{nome}-b"));
        let b = aprovar_sem_rede(&a, &ana, &cb, "Caixa 2");
        let disp_a = a.dispositivo.clone();
        drop(a);
        let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut s, &ana);
        Duas { s, b, cb, disp_a, ana }
    }

    impl Duas {
        fn operador(&mut self, nome: &str) -> String {
            let d = json!({ "nome": nome, "senha": "caixa-1111", "senha2": "caixa-1111", "ativo": true });
            ok(&mut self.s, "usuario_salvar", d)["id"].as_str().unwrap().to_string()
        }

        fn promover(&mut self, id: &str, nome: &str, senha_gerente: &str) {
            let d = json!({ "id": id, "nome": nome, "ativo": true, "gerente": true, "senha": "gerente-2222",
                            "senha2": "gerente-2222", "senha_gerente": senha_gerente });
            ok(&mut self.s, "usuario_salvar", d);
        }

        /// As alterações da `usuario` de `id` que A gravou, em ordem.
        fn a(&mut self) -> &Connection {
            &self.s.banco_para_teste().conn
        }

        fn de_a(&mut self, id: &str) -> Vec<Alteracao> {
            let (todas, _) = super::super::registro::alteracoes_desde(self.a(), 0, 100_000).unwrap();
            todas.into_iter().filter(|x| x.tabela == "usuario" && x.chave.contains(id)).collect()
        }

        fn registro_de_a(&mut self) -> Registro {
            let c = self.a();
            let (criacoes, eventos, _) = guardado::criacoes_e_eventos(c).unwrap();
            Registro(guardado::raiz(c).unwrap().unwrap(), criacoes, eventos)
        }

        /// Um lote da troca chega de A a B.
        fn levar(&mut self, lista: &[Alteracao]) {
            super::super::registro::aplicar_de(&mut self.b.conn, lista, &self.disp_a, None).unwrap();
        }

        /// (gerente, ativo, senha_hash) da linha em B.
        fn em_b(&self, id: &str) -> (bool, bool, String) {
            linha_em(&self.b.conn, id)
        }

        fn pendentes_em_b(&self) -> i64 {
            self.b
                .conn
                .query_row("SELECT COUNT(*) FROM sync_pendencia WHERE estado = 'pendente'", [], |l| l.get(0))
                .unwrap()
        }
    }

    fn dupla_com_gerentes(nome: &str) -> (Duas, String) {
        let mut d = duas(nome);
        let id = d.operador("Caio");
        d.promover(&id, "Caio", "1234");
        let ana = d.ana.clone();
        let linhas = [d.de_a(&ana), d.de_a(&id)].concat();
        d.levar(&linhas);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        assert_eq!(d.em_b(&id), (true, true, marcador()));
        (d, id)
    }

    #[test]
    fn senha_unica_duplicata_mais_antiga_chegando_depois_da_saida() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let (mut d, id) = dupla_com_gerentes("saida-tardia");
        let a = acao::abrir(&d.b.conn, "1234", Quem::SoDoUsuario(&d.ana)).unwrap();
        acao::segunda_conta(&d.b.conn, &a, &id, "duplicada-444");
        let b = acao::abrir(d.a(), "gerente-2222", Quem::SoDoUsuario(&id)).unwrap();
        let op = acao::conferir_saida(d.a(), &b, acao::PedidoDeSaida::SairDaLoja, None).unwrap();
        acao::concluir_saida(d.a(), &b, &op).unwrap().unwrap();
        let (cs, es, _) = guardado::criacoes_e_eventos(&d.b.conn).unwrap();
        let reg = Registro(guardado::raiz(&d.b.conn).unwrap().unwrap(), cs, es);
        juntar(d.a(), &reg);
        let finalizado = d.registro_de_a();
        juntar(&d.b.conn, &finalizado);
        let conferir = |c: &Connection| {
            assert!(!crate::usuarios::buscar(c, &id).unwrap().ativo);
            assert!(!entra(c, &id, "duplicada-444"));
            assert!(!entra(c, &id, "gerente-2222"));
        };
        conferir(d.a());
        conferir(&d.b.conn);
    }

    #[test]
    fn senha_unica_duas_trocas_sem_rede_pela_data_nao_pelo_numero_de_mudancas() {
        use crate::troca::protocolo4::acao::{abrir, trocar_senha, Quem};
        let (mut d, id) = dupla_com_gerentes("senhas-datas");
        let mudar = |c: &Connection, antes: &str, nova: &str| {
            let a = abrir(c, antes, Quem::SoDoUsuario(&id)).unwrap();
            trocar_senha(c, &a, nova).unwrap();
        };
        mudar(d.a(), "gerente-2222", "primeira-valor");
        mudar(d.a(), "primeira-valor", "segunda-valor");
        mudar(&d.b.conn, "gerente-2222", "terceira-valor");
        assert!(entra(d.a(), &id, "segunda-valor"));
        assert!(entra(&d.b.conn, &id, "terceira-valor"));
        let (mut m, pt) = motor(&d.cb);
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        puxar(&ca, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        let (mut m, pt) = motor(&ca);
        puxar(&d.cb, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        for c in [&Banco::abrir(&ca).unwrap().conn, &d.b.conn] {
            assert!(entra(c, &id, "terceira-valor"));
            for antiga in ["gerente-2222", "primeira-valor", "segunda-valor"] {
                assert!(!entra(c, &id, antiga));
                assert!(abrir(c, antiga, Quem::SoDoUsuario(&id)).is_err());
            }
        }
    }

    #[test]
    fn senha_unica_caixa_nao_volta_ao_mudar_so_o_nome() {
        let mut d = duas("senha-caixa");
        let id = d.operador("Rita");
        let ana = d.ana.clone();
        let linhas = [d.de_a(&ana), d.de_a(&id)].concat();
        d.levar(&linhas);
        let mut sb = Servico::abrir_para_teste(&d.cb, false).unwrap();
        entrar(&mut sb, &ana);
        let mudar = |s: &mut Servico, nome: &str, senha: &str| {
            let dados = json!({"id":id,"nome":nome,"ativo":true,"senha":senha,"senha2":senha});
            ok(s, "usuario_salvar", dados);
        };
        mudar(&mut d.s, "Rita", "primeira-1111");
        mudar(&mut d.s, "Rita", "segunda-2222");
        mudar(&mut sb, "Rita", "terceira-3333");
        mudar(&mut d.s, "Rita Centro", "");
        let (mut m, pt) = motor(&d.cb);
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        puxar(&ca, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        let (mut m, pt) = motor(&ca);
        puxar(&d.cb, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        for c in [&Banco::abrir(&ca).unwrap().conn, &d.b.conn] {
            assert!(entra(c, &id, "terceira-3333"));
            assert!(!entra(c, &id, "segunda-2222"));
            assert_eq!(crate::usuarios::buscar(c, &id).unwrap().nome, "Rita Centro");
            crate::troca::sync::compactar(c).unwrap();
            let estado = guardado::contas(c, &guardado::raiz(c).unwrap().unwrap()).unwrap();
            guardado::refazer_usuarios(c, &estado).unwrap();
            assert!(entra(c, &id, "terceira-3333"));
            assert!(!entra(c, &id, "segunda-2222"));
        }
    }

    #[test]
    fn comcfg_rede_motor_envia_sem_esperar_o_ciclo_normal() {
        envio_imediato("acordar", false);
    }

    #[test]
    fn comcfg_rede_retirada_nao_espera_recuperacao_da_rota() {
        envio_imediato("recuo-rota", true);
    }

    fn envio_imediato(nome: &str, com_recuo: bool) {
        let (mut d, id) = dupla_com_gerentes(nome);
        let (mut m, pt) = motor(&d.cb);
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        salvar_ajustes(d.a(), true, &format!("127.0.0.1:{pt}")).unwrap();
        if com_recuo {
            let endereco = format!("127.0.0.1:{pt}");
            crate::troca::caminhos::digitar(d.a(), std::slice::from_ref(&endereco), 0).unwrap();
            let par = d.b.dispositivo.clone();
            assert_eq!(
                d.a()
                    .execute(
                        "UPDATE sync_endereco SET falhas=2,proxima_ms=9000000000000,dispositivo=?2 WHERE endereco=?1",
                        rusqlite::params![endereco, par]
                    )
                    .unwrap(),
                1
            );
        }
        drop(d.s);
        d.s = Servico::abrir_para_teste(&ca, true).unwrap();
        let sa = &mut d.s;
        entrar(sa, &d.ana);
        let r = ok(sa, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"excluir"}));
        let ate = Instant::now() + Duration::from_secs(3);
        loop {
            let e = ok(sa, "usuario_retirada_estado", json!({"eventos":r["eventos"]}));
            if e["pendentes"] == json!([]) {
                break;
            }
            assert!(Instant::now() < ate, "não enviou a retirada antes do ciclo de quatro segundos");
            thread::sleep(Duration::from_millis(50));
        }
        assert!(!d.em_b(&id).1);
        assert!(m.encerrar(Duration::from_secs(10)));
    }

    #[test]
    fn comcfg_rede_reconectar_com_recuo_aplica_antes_de_entrar() {
        let (mut d, id) = dupla_com_gerentes("recuo-credencial");
        ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"excluir"}));
        let copia = crate::troca::protocolo4::hex(&guardado::resumo_do_registro(d.a()).unwrap());
        super::super::viagem::anotar_recusada(&d.disp_a, &copia, Instant::now());
        assert!(entra(&d.b.conn, &id, "gerente-2222"), "pode trabalhar sem rede");
        let (mut m, pt) = motor(&d.cb);
        let r = puxar(d.s.banco_para_teste().caminho.as_ref().unwrap(), &format!("127.0.0.1:{pt}"), 0);
        assert!(m.encerrar(Duration::from_secs(10)));
        r.unwrap();
        assert!(!entra(&d.b.conn, &id, "gerente-2222"));
    }

    #[test]
    fn comcfg_rede_duas_retiradas_cruzadas_anuladas_na_volta() {
        let (mut d, id) = dupla_com_gerentes("cruzadas");
        let mut sb = Servico::abrir_para_teste(&d.cb, false).unwrap();
        ok(&mut sb, "entrar", json!({"id":id,"senha":"gerente-2222"}));
        let r = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"excluir"}));
        let p = ok(&mut sb, "usuario_retirar_gerencia", json!({"id":d.ana,"senha":"gerente-2222","destino":"caixa"}));
        let (mut m, pt) = motor(&d.cb);
        puxar(d.s.banco_para_teste().caminho.as_ref().unwrap(), &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        for (s, mudanca) in [(&mut d.s, r), (&mut sb, p)] {
            let e = ok(s, "usuario_retirada_estado", json!({"eventos":mudanca["eventos"]}));
            assert_eq!(e["anulada"], true);
            for (u, senha) in [(&d.ana, "1234"), (&id, "gerente-2222")] {
                ok(s, "entrar", json!({"id":u,"senha":senha}));
                assert_eq!(ok(s, "estado", json!({}))["usuario"]["gerente"], true);
            }
        }
    }

    #[test]
    fn comcfg_rede_confirmacao_independe_da_retirada_seguinte() {
        let (mut d, id) = dupla_com_gerentes("separar");
        let r = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"caixa"}));
        let (mut m, pt) = motor(&d.cb);
        puxar(d.s.banco_para_teste().caminho.as_ref().unwrap(), &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        let novo = d.operador("Davi");
        d.promover(&novo, "Davi", "1234");
        let outra = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":novo,"senha":"1234","destino":"excluir"}));
        assert_eq!(outra["pendentes"], json!(["Caixa 2"]));
        let e = ok(&mut d.s, "usuario_retirada_estado", json!({"eventos":r["eventos"]}));
        assert_eq!(e["pendentes"], json!([]));
    }

    #[test]
    fn comcfg_rede_retirada_nao_usa_senha_anterior_a_atualizacao() {
        use crate::troca::protocolo4::acao::{abrir, retirar_gerencia, Quem};
        let (mut d, id) = dupla_com_gerentes("antes-da-reserva");
        let ana = d.ana.clone();
        let autor = abrir(d.a(), "1234", Quem::SoDoUsuario(&ana)).unwrap();
        let guarda = super::super::retiradas::Atualizacao::iniciar(d.a());
        let tx = d.s.banco_para_teste().conn.transaction().unwrap();
        assert!(retirar_gerencia(&tx, &autor, &id, true, false).is_err());
        tx.rollback().unwrap();
        drop(guarda);
        assert!(abrir(d.a(), "1234", Quem::SoDoUsuario(&ana)).is_ok());
    }

    #[test]
    fn comcfg_rede_caixa_que_volta_avisa_na_mesma_troca() {
        let (mut d, id) = dupla_com_gerentes("confirmar-volta");
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        let (mut motor, porta) = motor(&ca);
        let destino = format!("127.0.0.1:{porta}");
        puxar(&d.cb, &destino, 0).unwrap();
        let r = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"caixa"}));
        assert_eq!(r["pendentes"], json!(["Caixa 2"]));
        assert!(d.em_b(&id).0);
        // O computador desligado volta e é ele que começa a troca.
        puxar(&d.cb, &destino, 0).unwrap();
        assert!(motor.encerrar(Duration::from_secs(10)));
        assert!(!d.em_b(&id).0);
        let q = ok(&mut d.s, "usuario_retirada_estado", json!({"eventos":r["eventos"]}));
        assert_eq!(q["pendentes"], json!([]));
    }

    #[test]
    fn comcfg_rede_interrompida_entre_aplicacao_e_recibo() {
        let (mut d, id) = dupla_com_gerentes("recibo-adiado");
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        let (mut motor, porta) = motor(&ca);
        let destino = format!("127.0.0.1:{porta}");
        puxar(&d.cb, &destino, 0).unwrap();
        let r = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"caixa"}));
        let q = json!({"eventos":r["eventos"]});
        // A bancada interrompe a troca depois do primeiro lote aplicado.
        crate::config::gravar(&d.b.conn, "sync_lotes_teste", "1").unwrap();
        puxar(&d.cb, &destino, 0).unwrap();
        assert!(!d.em_b(&id).0);
        assert_eq!(ok(&mut d.s, "usuario_retirada_estado", q.clone())["pendentes"], json!(["Caixa 2"]));
        let mut sb = Servico::abrir_para_teste(&d.cb, false).unwrap();
        ok(&mut sb, "entrar", json!({"id":id,"senha":"gerente-2222"}));
        assert_eq!(chamar(&mut sb, "gerente_liberar", json!({"acao":"usuarios","senha":"gerente-2222"}))["ok"], false);
        puxar(&d.cb, &destino, 0).unwrap();
        assert!(motor.encerrar(Duration::from_secs(10)));
        assert_eq!(ok(&mut d.s, "usuario_retirada_estado", q)["pendentes"], json!([]));
        assert!(!d.em_b(&id).0);
    }

    #[test]
    fn comcfg_rede_pendente_ate_confirmar_na_mesma_conexao() {
        let (mut d, id) = dupla_com_gerentes("confirmar");
        let r = ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id, "senha":"1234", "destino":"caixa"}));
        assert_eq!(r["pendentes"], json!(["Caixa 2"]));
        let q = json!({"eventos": r["eventos"]});
        let estado = |s: &mut Servico| ok(s, "usuario_retirada_estado", q.clone());
        assert_eq!(estado(&mut d.s)["pendentes"], json!(["Caixa 2"]));
        let (mut m, pt) = motor(&d.cb);
        let ca = d.s.banco_para_teste().caminho.clone().unwrap();
        puxar(&ca, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        assert_eq!(estado(&mut d.s)["pendentes"], json!([]));
        assert_eq!(estado(&mut d.s)["anulada"], false);
        assert!(!d.em_b(&id).0);
        let mut sb = Servico::abrir_para_teste(&d.cb, false).unwrap();
        ok(&mut sb, "entrar", json!({"id":id,"senha":"gerente-2222"}));
        assert_eq!(ok(&mut sb, "estado", json!({}))["usuario"]["gerente"], false);
        assert_eq!(chamar(&mut sb, "gerente_liberar", json!({"acao":"usuarios","senha":"gerente-2222"}))["ok"], false);
        assert_eq!(chamar(&mut sb, "usuario_retirada_estado", q)["ok"], false);
    }

    #[test]
    fn comcfg_rede_retorno_confere_antes_da_senha_e_nao_trava_offline() {
        use crate::troca::protocolo4::acao::{abrir, Quem};
        let (mut d, id) = dupla_com_gerentes("senha");
        let (mut m, pt) = motor(d.s.banco_para_teste().caminho.as_ref().unwrap());
        ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"caixa"}));
        let senha = |c: &Connection, usuario: &str| abrir(c, "gerente-2222", Quem::SoDoUsuario(usuario)).is_ok();
        assert!(senha(&d.b.conn, &id));
        let testado = Arc::new(AtomicBool::new(false));
        let (u, v) = (id.clone(), testado.clone());
        viagem::ENTRE_FASES.set(Some(Box::new(move |c| {
            assert!(!senha(c, &u), "a retirada anunciada ainda está sendo aplicada");
            v.store(true, Ordering::SeqCst);
        })));
        puxar(&d.cb, &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        assert!(testado.load(Ordering::SeqCst));
        assert!(!senha(&d.b.conn, &id));
        assert!(abrir(&d.b.conn, "1234", Quem::SoDoUsuario(&d.ana)).is_ok());
    }

    #[test]
    fn comcfg_rede_estabelecida_aplica_antes_de_autorizar() {
        let (mut d, id) = dupla_com_gerentes("retomar");
        let mut sb = Servico::abrir_para_teste(&d.cb, false).unwrap();
        ok(&mut sb, "entrar", json!({"id":id,"senha":"gerente-2222"}));
        ok(&mut sb, "gerente_liberar", json!({"acao":"usuarios","senha":"gerente-2222"}));
        ok(&mut d.s, "usuario_retirar_gerencia", json!({"id":id,"senha":"1234","destino":"excluir"}));
        let (mut m, pt) = motor(&d.cb);
        puxar(d.s.banco_para_teste().caminho.as_ref().unwrap(), &format!("127.0.0.1:{pt}"), 0).unwrap();
        assert!(m.encerrar(Duration::from_secs(10)));
        assert_eq!(d.em_b(&id).0, false);
        assert_eq!(d.em_b(&id).1, false);
        assert_eq!(chamar(&mut sb, "gerente_liberar", json!({"acao":"usuarios","senha":"gerente-2222"}))["ok"], false);
        entrar(&mut sb, &d.ana);
    }

    fn linha_em(conn: &Connection, id: &str) -> (bool, bool, String) {
        conn.query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })
        .unwrap()
    }

    /// A versão `a` com `campo` trocado (no mesmo tipo do JSON que veio: número ou verdadeiro/falso).
    fn com(a: &Alteracao, campo: &str, valor: bool) -> Alteracao {
        let mut d: Value = serde_json::from_str(a.dados.as_deref().unwrap()).unwrap();
        d[campo] = if d[campo].is_boolean() { json!(valor) } else { json!(valor as i64) };
        Alteracao { dados: Some(d.to_string()), ..a.clone() }
    }

    fn marcador() -> String {
        MARCADOR_DE_GERENTE.to_string()
    }

    /// §8.5, teste 1: um caixa manda `gerente = 1` para um operador sem conta. Chega `gerente = 0`; o log guarda
    /// `gerente` e `ativo` corrigidos e o `senha_hash` como chegou (M-3, B-27); nada fica pendente.
    #[test]
    fn a_usuario_forjada_tem_as_colunas_forcadas_antes_do_log() {
        let mut d = duas("forjada");
        let caio = d.operador("Caio");
        let lista: Vec<_> = d.de_a(&caio).iter().map(|a| com(a, "gerente", true)).collect();
        let chegou: Value = serde_json::from_str(lista.last().unwrap().dados.as_deref().unwrap()).unwrap();
        d.levar(&lista);
        let hash = chegou["senha_hash"].as_str().unwrap().to_string();
        assert_eq!(d.em_b(&caio), (false, true, hash.clone()), "a linha chega como operador");
        for a in &lista {
            let log: String =
                d.b.conn.query_row("SELECT dados FROM alteracao WHERE id = ?1", [&a.id], |l| l.get(0)).unwrap();
            let log: Value = serde_json::from_str(&log).unwrap();
            assert!(!ligado(&log["gerente"]) && ligado(&log["ativo"]), "o log já leva o corrigido: {log}");
            assert_eq!(log["senha_hash"], json!(hash), "o senha_hash vai ao log como chegou");
        }
        assert_eq!(d.pendentes_em_b(), 0, "nada pendente");
    }

    /// A versão `a` com `campo` trocado por um valor JSON qualquer (forjado).
    fn com_valor(a: &Alteracao, campo: &str, valor: &Value) -> Alteracao {
        let mut d: Value = serde_json::from_str(a.dados.as_deref().unwrap()).unwrap();
        d[campo] = valor.clone();
        Alteracao { dados: Some(d.to_string()), ..a.clone() }
    }

    /// `typeof` e valor guardado de uma coluna da `usuario` em B.
    fn tipo_em_b(d: &Duas, id: &str, coluna: &str) -> (String, Value) {
        d.b.conn
            .query_row(&format!("SELECT typeof({coluna}), {coluna} FROM usuario WHERE id = ?1"), [id], |l| {
                let v: rusqlite::types::Value = l.get(1)?;
                let v = match v {
                    rusqlite::types::Value::Integer(i) => json!(i),
                    rusqlite::types::Value::Real(r) => json!(r),
                    rusqlite::types::Value::Text(t) => json!(t),
                    outro => json!(format!("{outro:?}")),
                };
                Ok((l.get(0)?, v))
            })
            .unwrap()
    }

    /// Parecer 109, A-1 (T023): um operador sem conta chega com `gerente` ou `ativo` não canônicos (verdadeiros que não
    /// são o inteiro 1, texto, fração, lista). O gancho grava `gerente` como o inteiro 0 (e o `ativo` não canônico
    /// como 0), o log leva o 0 inteiro, a leitura dá operador, e o banco reabre.
    #[test]
    fn a_usuario_forjada_com_valor_nao_canonico_e_forcada_antes_do_log() {
        let mut d = duas("nao-canonico");
        let casos: Vec<(&str, Value)> = vec![
            ("gerente", json!(2)),
            ("gerente", json!("1")),
            ("gerente", json!(1.0)),
            ("gerente", json!("sim")),
            ("gerente", json!(1.5)),
            ("gerente", json!([1])),
            ("ativo", json!("talvez")),
            ("ativo", json!(2.5)),
            // Parecer 115, M-3: os que só a regra de produção (`guardado::como_01`) separa (sem conta, o `gerente` é
            // forçado de qualquer jeito; o `ativo` passa pela regra).
            ("ativo", json!(2)),
            ("ativo", json!(1.0)),
            ("ativo", json!("1")),
        ];
        for (i, (campo, valor)) in casos.iter().enumerate() {
            let id = d.operador(&format!("Forjado {i}"));
            let lista: Vec<_> = d.de_a(&id).iter().map(|a| com_valor(a, campo, valor)).collect();
            d.levar(&lista);
            assert_eq!(tipo_em_b(&d, &id, campo), ("integer".to_string(), json!(0)), "{campo} = {valor}");
            assert_eq!(tipo_em_b(&d, &id, "gerente"), ("integer".to_string(), json!(0)), "{campo} = {valor}");
            for a in &lista {
                let log: String =
                    d.b.conn.query_row("SELECT dados FROM alteracao WHERE id = ?1", [&a.id], |l| l.get(0)).unwrap();
                let log: Value = serde_json::from_str(&log).unwrap();
                assert_eq!(log[*campo], json!(0), "o log leva o 0 inteiro ({campo} = {valor}): {log}");
            }
            let u = crate::usuarios::buscar(&d.b.conn, &id).expect("a leitura não falha");
            assert!(!u.gerente, "{campo} = {valor}: continua operador");
        }
        assert_eq!(d.pendentes_em_b(), 0, "nada pendente");
        drop(std::mem::replace(&mut d.b, Banco::abrir(&temp("t018-nao-canonico-vazio")).unwrap()));
        Banco::abrir(&d.cb).expect("o banco de B reabre");
    }

    /// Parecer 109, A-2 (T023): valores não canônicos já gravados (por um caixa antigo, ou à mão) não impedem a
    /// abertura: o `refazer_usuarios` os lê sem erro e os cura (linha sem conta: `gerente` 0; `ativo` ilegível: 0; linha
    /// com conta: os do estado), e o `Banco::abrir` reabre com tudo canônico.
    #[test]
    fn refazer_usuarios_cura_valor_nao_canonico_ja_gravado() {
        let mut d = duas("cura");
        let caio = d.operador("Caio");
        let dora = d.operador("Dora");
        let edu = d.operador("Edu");
        let ana = d.ana.clone();
        for id in [&caio, &dora, &edu, &ana] {
            let lista = d.de_a(id);
            d.levar(&lista);
        }
        let estragar = |c: &Connection| {
            for (sql, id) in [
                ("UPDATE usuario SET gerente = 'sim' WHERE id = ?1", &caio),
                ("UPDATE usuario SET gerente = 2 WHERE id = ?1", &dora),
                ("UPDATE usuario SET ativo = 'x' WHERE id = ?1", &edu),
                ("UPDATE usuario SET gerente = 'talvez', ativo = 1.5 WHERE id = ?1", &ana),
            ] {
                super::super::registro::sem_registrar(c, |c| Ok(c.execute(sql, [id])?)).unwrap();
            }
        };
        estragar(&d.b.conn);
        let estado = crate::troca::protocolo4::acao::estado_em_memoria(&d.b.conn).unwrap().expect("B tem o registro");
        let n = guardado::refazer_usuarios(&d.b.conn, &estado).expect("a leitura não impede nada");
        assert!(n >= 4, "as quatro linhas foram curadas ({n})");
        let conferir = |d: &Duas| {
            assert_eq!(tipo_em_b(d, &caio, "gerente"), ("integer".to_string(), json!(0)));
            assert_eq!(tipo_em_b(d, &dora, "gerente"), ("integer".to_string(), json!(0)));
            assert_eq!(tipo_em_b(d, &edu, "ativo"), ("integer".to_string(), json!(0)));
            assert_eq!(tipo_em_b(d, &ana, "gerente"), ("integer".to_string(), json!(1)), "a Ana tem conta");
            assert_eq!(tipo_em_b(d, &ana, "ativo"), ("integer".to_string(), json!(1)), "a Ana tem conta");
        };
        conferir(&d);
        estragar(&d.b.conn);
        drop(std::mem::replace(&mut d.b, Banco::abrir(&temp("t018-cura-vazio")).unwrap()));
        d.b = Banco::abrir(&d.cb).expect("o banco de B abre com os valores estragados");
        conferir(&d);
    }

    /// §8.5, teste 1b (B-20): o gancho não confere assinaturas dentro da transação do lote. O estado vem da memória,
    /// obtido antes dela: o contador de conferências não sobe do começo da transação ao fim do lote.
    #[test]
    fn o_gancho_nao_confere_assinaturas_na_transacao() {
        let mut d = duas("conferencias");
        let caio = d.operador("Caio");
        let lista: Vec<_> = d.de_a(&caio).iter().map(|a| com(a, "gerente", true)).collect();
        let no_comeco = std::rc::Rc::new(std::cell::Cell::new(None));
        let anotar = no_comeco.clone();
        aplicacao::ganchos_de_teste::ANTES_DO_LOTE.with(|g| {
            *g.borrow_mut() =
                Some(Box::new(move |_| anotar.set(Some(crate::troca::protocolo4::formato::conferencias()))))
        });
        d.levar(&lista);
        let no_comeco = no_comeco.get().expect("o gancho rodou");
        assert!(no_comeco > 0, "o estado foi calculado (com conferências) antes da transação");
        assert_eq!(crate::troca::protocolo4::formato::conferencias(), no_comeco, "nenhuma conferência no lote");
        assert!(!d.em_b(&caio).0, "e o gancho corrigiu");
    }

    /// §8.5, teste 1c (B-30): uma passada do registro (que cria a conta do Caio) grava depois de o lote obter o estado
    /// e antes de a transação dele começar; o lote traz a linha do Caio com `gerente = 1`. Depois do commit, a linha
    /// está igual ao estado novo (o passo único depois do commit).
    #[test]
    fn a_passada_do_registro_no_meio_do_lote() {
        let mut d = duas("meio-do-lote");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let lista = d.de_a(&caio);
        let reg = d.registro_de_a();
        aplicacao::ganchos_de_teste::ANTES_DO_LOTE.with(|g| *g.borrow_mut() = Some(Box::new(move |c| juntar(c, &reg))));
        d.levar(&lista);
        assert_eq!(d.em_b(&caio), (true, true, marcador()));
    }

    /// §8.5, teste 1d (B-37): outra passada do registro (que cria a conta do Caio) grava entre a obtenção do estado
    /// e a transação curta do passo único depois do commit. A linha termina igual ao estado mais novo (a curta relê o
    /// resumo e repete).
    #[test]
    fn o_passo_unico_depois_do_commit_rele_o_resumo() {
        let mut d = duas("curta");
        // Primeiro o registro muda sem o Caio (a Ana troca a senha); depois, a conta do Caio nasce.
        ok(&mut d.s, "senha_trocar", json!({ "atual": "1234", "nova": "ana-nova-2027", "nova2": "ana-nova-2027" }));
        let sem_o_caio = d.registro_de_a();
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "ana-nova-2027");
        let com_o_caio = d.registro_de_a();
        let lista = d.de_a(&caio);
        aplicacao::ganchos_de_teste::ANTES_DO_LOTE
            .with(|g| *g.borrow_mut() = Some(Box::new(move |c| juntar(c, &sem_o_caio))));
        aplicacao::ganchos_de_teste::ANTES_DA_CURTA
            .with(|g| *g.borrow_mut() = Some(Box::new(move |c| juntar(c, &com_o_caio))));
        d.levar(&lista);
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "o estado mais novo, não o do meio");
    }

    /// §8.5, teste 2 (V7-M1): a linha forjada de um operador não é descartada nem pendurada (uma pendência prenderia
    /// as versões seguintes): a desativação legítima que vem depois vale.
    #[test]
    fn a_linha_forjada_nao_segura_a_desativacao_seguinte() {
        let mut d = duas("desativacao");
        let caio = d.operador("Caio");
        let forjada: Vec<_> = d.de_a(&caio).iter().map(|a| com(a, "gerente", true)).collect();
        d.levar(&forjada);
        let ja: Vec<String> = forjada.iter().map(|a| a.id.clone()).collect();
        ok(&mut d.s, "usuario_salvar", json!({ "id": caio, "nome": "Caio", "ativo": false }));
        let seguintes: Vec<_> = d.de_a(&caio).into_iter().filter(|a| !ja.contains(&a.id)).collect();
        assert!(!seguintes.is_empty());
        d.levar(&seguintes);
        let (gerente, ativo, _) = d.em_b(&caio);
        assert_eq!((gerente, ativo), (false, false), "a desativação vale, e a linha não virou gerente");
        assert_eq!(d.pendentes_em_b(), 0);
    }

    /// §8.5, teste 3: a promoção cuja linha chega antes do evento fica com `gerente = 0` até a junção, e certa depois
    /// dela (o passo único no fim da junção).
    #[test]
    fn a_promocao_cuja_linha_chega_antes_do_evento() {
        let mut d = duas("antes-do-evento");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let lista = d.de_a(&caio);
        d.levar(&lista);
        assert!(!d.em_b(&caio).0, "sem a conta, a linha não é gerente");
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "a junção acerta");
    }

    /// §8.5, teste 4: outro computador muda o nome de um gerente, e a versão que chega traz também `gerente = 0` e
    /// `ativo = 0`. O nome fica; as colunas protegidas, não.
    #[test]
    fn a_edicao_legitima_do_nome_nao_se_perde() {
        let mut d = duas("nome");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        let lista = d.de_a(&caio);
        d.levar(&lista);
        let ja: Vec<String> = lista.iter().map(|a| a.id.clone()).collect();
        ok(&mut d.s, "usuario_salvar", json!({ "id": caio, "nome": "Caio Souza", "ativo": true }));
        let nome: Vec<_> = d
            .de_a(&caio)
            .into_iter()
            .filter(|a| !ja.contains(&a.id))
            .map(|a| com(&com(&a, "gerente", false), "ativo", false))
            .collect();
        assert!(!nome.is_empty());
        d.levar(&nome);
        assert_eq!(crate::usuarios::buscar(&d.b.conn, &caio).unwrap().nome, "Caio Souza", "o nome fica");
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "as colunas protegidas também");
        assert_eq!(d.pendentes_em_b(), 0);
    }

    /// §8.5, teste 5: o `apagar` da linha de um gerente é descartado, também no `Modo::Reaplicar` (e a pendência sai
    /// da fila: não fica pendente para sempre). O de um operador continua valendo.
    #[test]
    fn o_apagar_da_linha_de_um_gerente_e_descartado() {
        let mut d = duas("apagar");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let davi = d.operador("Davi");
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        let mut lista = d.de_a(&caio);
        lista.extend(d.de_a(&davi));
        d.levar(&lista);
        let apagar = |de: &Alteracao| Alteracao {
            id: crate::tempo::novo_id(),
            operacao: "apagar".into(),
            dados: None,
            base: Some(de.id.clone()),
            ordem: de.ordem + 1,
            ..de.clone()
        };
        let a_caio = apagar(d.de_a(&caio).last().unwrap());
        d.levar(std::slice::from_ref(&a_caio));
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "pela troca: descartado");
        let a_caio2 = apagar(&a_caio);
        aplicacao::guardar_pendencia(&d.b.conn, &d.disp_a, &a_caio2, "dependencia_suspensa", "teste").unwrap();
        aplicacao::reaplicar_pendencias(&mut d.b.conn).unwrap();
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "no Reaplicar: descartado");
        assert_eq!(pendencias_de(&d.b, &a_caio2.id), 1, "a pendência fica registrada");
        assert_eq!(d.pendentes_em_b(), 0, "mas resolvida, não pendente para sempre");
        let a_davi = apagar(d.de_a(&davi).last().unwrap());
        d.levar(std::slice::from_ref(&a_davi));
        let tem_davi: i64 =
            d.b.conn.query_row("SELECT COUNT(*) FROM usuario WHERE id = ?1", [&davi], |l| l.get(0)).unwrap();
        assert_eq!(tem_davi, 0, "o apagar de um operador vale");
    }

    /// §8.5, teste 6 (V7-B6): o `sem_registrar_mantendo` devolve a marca `aplicando` ao valor de antes. Dentro de um
    /// lote (a marca ligada), o resto continua sem virar alteração local; fora dele, a marca volta a 0.
    #[test]
    fn o_sem_registrar_devolve_a_marca() {
        let d = duas("marca");
        let c = &d.b.conn;
        let marca =
            || -> i64 { c.query_row("SELECT aplicando FROM sync_estado WHERE id = 1", [], |l| l.get(0)).unwrap() };
        let locais = || -> i64 { c.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap() };
        for antes in [1, 0] {
            c.execute("UPDATE sync_estado SET aplicando = ?1 WHERE id = 1", [antes]).unwrap();
            guardado::sem_registrar_mantendo(c, |c| {
                c.execute("UPDATE config SET valor = valor WHERE chave = 'caixa_nome'", [])?;
                Ok(())
            })
            .unwrap();
            assert_eq!(marca(), antes, "a marca volta a {antes}");
        }
        // Com a marca ligada (um lote no meio), o que se grava depois do passo único também não vira alteração.
        c.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
        let n = locais();
        guardado::sem_registrar_mantendo(c, |_| Ok(())).unwrap();
        config::gravar(c, "loja_nome", "Outro nome no lote").unwrap();
        assert_eq!(locais(), n, "o resto do lote não virou alteração local");
        c.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
    }

    /// §8.5, teste 7: o passo único em cada ponto. Depois da viagem (a junção), de abrir o banco, da ação local de
    /// gerente e do ingresso, a `usuario` é igual ao estado (a restauração tem o seu teste no `backup`).
    #[test]
    fn o_passo_unico_em_cada_ponto() {
        let mut d = duas("pontos");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let lista = d.de_a(&caio);
        d.levar(&lista);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "depois da junção");
        let estragar = |c: &Connection| {
            super::super::registro::sem_registrar(c, |c| {
                c.execute("UPDATE usuario SET gerente = 0, ativo = 0, senha_hash = 'x' WHERE id = ?1", [&caio])?;
                Ok(())
            })
            .unwrap()
        };
        // Abrir o banco.
        estragar(&d.b.conn);
        let Duas { s, b, cb, disp_a, ana } = d;
        drop(b);
        let mut d = Duas { s, b: Banco::abrir(&cb).unwrap(), cb, disp_a, ana };
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "depois de abrir");
        // A ação local de gerente (em A, com a linha do Caio estragada: a Ana troca a senha dela, pelo cadeado).
        estragar(d.a());
        let ana = d.ana.clone();
        let ac = crate::troca::protocolo4::acao::abrir(
            d.a(),
            "1234",
            crate::troca::protocolo4::acao::Quem::SoDoUsuario(&ana),
        )
        .unwrap();
        crate::troca::protocolo4::acao::trocar_senha(d.a(), &ac, "ana-3333").unwrap();
        drop(ac);
        let em_a: (bool, bool, String) = d
            .a()
            .query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [&caio], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })
            .unwrap();
        assert_eq!(em_a, (true, true, marcador()), "depois da ação local");
        // A junção de novo (a troca da senha chega), com a linha estragada em B.
        estragar(&d.b.conn);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "depois da viagem");
        // O ingresso: um computador que já tem a linha do Caio (chegada antes, sem a Beta, como operador) entra na loja.
        let c = Banco::em_memoria().unwrap();
        let mut ccon = c.conn;
        let forjada: Vec<_> = d.de_a(&caio).iter().map(|a| com(a, "gerente", false)).collect();
        super::super::registro::aplicar_de(&mut ccon, &forjada, &d.disp_a, None).unwrap();
        let linha = |c: &Connection| -> (bool, bool, String) {
            c.query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [&caio], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })
            .unwrap()
        };
        assert!(!linha(&ccon).0);
        let entrada = crate::troca::protocolo4::ingresso::registro_da_entrada(d.a(), &reg.0).unwrap();
        let tx = ccon.transaction().unwrap();
        crate::troca::protocolo4::ingresso::aplicar_entrada(&tx, &entrada).unwrap();
        tx.commit().unwrap();
        assert_eq!(linha(&ccon), (true, true, marcador()), "depois do ingresso");
    }

    /// §8.5, teste 12 (B-8, R10b): duas contas de gerente na mesma pessoa (dois computadores promovem o Caio ao mesmo
    /// tempo, cada um sem ver o outro; fora disso, só num ataque). A linha continua gerente, a lista de Usuários mostra
    /// as duas contas (a tela avisa), e o login do Caio tenta as duas (§7.2).
    #[test]
    fn duas_contas_na_mesma_linha() {
        use crate::troca::protocolo4::acao;
        let mut d = duas("duas-contas");
        let caio = d.operador("Caio");
        // O outro computador: uma cópia de A de agora (o Caio ainda operador).
        let cy = temp("t018-duas-contas-y");
        d.a().execute("VACUUM INTO ?1", [cy.to_str().unwrap()]).unwrap();
        let y = Banco::abrir(&cy).unwrap();
        let ac = acao::abrir(&y.conn, "1234", acao::Quem::DaTela(&d.ana)).unwrap();
        acao::criar_conta(&y.conn, &ac, &caio, "caio-do-outro-55").unwrap();
        drop(ac);
        let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&y.conn).unwrap();
        let do_outro = Registro(guardado::raiz(&y.conn).unwrap().unwrap(), criacoes, eventos);
        d.promover(&caio, "Caio", "1234");
        juntar(d.a(), &do_outro);
        let estado = acao::estado_em_memoria(d.a()).unwrap().unwrap();
        assert_eq!(estado.contas_ativas_na_linha(&caio), 2, "o histórico das duas contas foi preservado");
        let linha: (bool, bool, String) = d
            .a()
            .query_row("SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1", [&caio], |l| {
                Ok((l.get(0)?, l.get(1)?, l.get(2)?))
            })
            .unwrap();
        assert_eq!(linha, (true, true, marcador()), "a linha continua gerente");
        let lista = ok(&mut d.s, "usuarios_listar", json!({}));
        let na_lista = lista.as_array().unwrap().iter().find(|u| u["id"] == json!(caio)).unwrap().clone();
        assert_eq!(na_lista["contasDeGerente"], 1, "há só um acesso vigente");
        juntar(&y.conn, &d.registro_de_a());
        for c in [d.a(), &y.conn] {
            assert!(matches!(acao::conferir_login(c, &caio, "gerente-2222").unwrap(), acao::Login::Abriu { .. }));
            assert!(matches!(acao::conferir_login(c, &caio, "caio-do-outro-55").unwrap(), acao::Login::Errada { .. }));
        }
    }

    /// §8.5, teste 13 (B-17): um banco montado pelo caminho da B (o resumo do gerente na `usuario`) abre na A: o passo
    /// único troca o resumo pelo marcador, sem gravar alteração no log; nenhum texto PHC da `usuario` confere com a
    /// senha de gerente (B-27).
    #[test]
    fn o_banco_da_b_ganha_o_marcador() {
        let c = temp("t018-banco-da-b");
        let b = Banco::abrir(&c).unwrap();
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
        let hash: String =
            b.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
        assert!(hash.starts_with("$argon2"), "a linha da B tem o resumo");
        let log = |b: &Banco| -> i64 { b.conn.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap() };
        let n = log(&b);
        drop(b);
        let b = Banco::abrir(&c).unwrap();
        let hash: String =
            b.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
        assert_eq!(hash, MARCADOR_DE_GERENTE);
        assert_eq!(log(&b), n, "sem alteração no log");
        let textos: Vec<String> = b
            .conn
            .prepare("SELECT senha_hash FROM usuario")
            .unwrap()
            .query_map([], |l| l.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for t in textos {
            let confere = argon2::PasswordHash::new(&t).is_ok_and(|h| {
                use argon2::PasswordVerifier;
                argon2::Argon2::default().verify_password(b"1234", &h).is_ok()
            });
            assert!(!confere, "um texto da usuario confere com a senha de gerente");
        }
    }

    /// 017: em A, o Caio (promovido, senha "gerente-2222") sai, e o registro de A passa a ter a saída.
    fn sai_em_a(d: &mut Duas, caio: &str, corpo: crate::troca::protocolo4::contas::CorpoEvento) {
        use crate::troca::protocolo4::acao;
        let ac = acao::abrir(d.a(), "gerente-2222", acao::Quem::SoDoUsuario(caio)).unwrap();
        let ponta = guardado::contas(d.a(), &ac.raiz).unwrap().ponta(&ac.conta).unwrap();
        let e = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &crate::tempo::agora());
        guardado::aplicar(d.a(), &ac.raiz, &[], &[e], &[], &[]).unwrap();
    }

    /// 017 (T003): a saída de uma gerente vale em todos os computadores: no que a gravou, no que já tinha a gerente e no que
    /// a recebe junto com o resto. A lista de Usuários também não conta mais a conta dela, e nada viaja nem vira conflito
    /// por causa da linha refeita.
    #[test]
    fn f017_a_saida_vale_em_todos_os_computadores() {
        use crate::troca::protocolo4::contas::{CorpoEvento, DeixarDeSerGerente, SairDaLoja};
        let resumo = crate::usuarios::argon2_hash_para_teste("balcao-2026");
        let mut d = duas("f017-todos");
        let (caio, davi) = (d.operador("Caio"), d.operador("Davi"));
        d.promover(&caio, "Caio", "1234");
        d.promover(&davi, "Davi", "1234");
        let linhas = [d.de_a(&caio), d.de_a(&davi)].concat();
        d.levar(&linhas);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        for id in [&caio, &davi] {
            assert_eq!(d.em_b(id), (true, true, marcador()), "gerente nos dois");
        }
        let log = |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap() };
        let (n_a, n_b) = (log(d.a()), log(&d.b.conn));
        let deixar = DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador: resumo.clone() };
        sai_em_a(&mut d, &caio, CorpoEvento::DeixarDeSerGerente(deixar));
        sai_em_a(&mut d, &davi, CorpoEvento::SairDaLoja(SairDaLoja { outras: vec![], vistas: vec![] }));
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        let mut c = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&c.conn, &reg.0).unwrap();
        juntar(&c.conn, &reg);
        super::super::registro::aplicar_de(&mut c.conn, &linhas, &d.disp_a, None).unwrap();
        let sem_senha = crate::usuarios::SEM_SENHA_DEFINIDA.to_string();
        for (id, esperado) in [(&caio, (false, true, resumo)), (&davi, (false, false, sem_senha))] {
            assert_eq!(linha_em(d.a(), id), esperado, "onde saiu");
            assert_eq!(d.em_b(id), esperado, "no outro computador");
            assert_eq!(linha_em(&c.conn, id), esperado, "no computador novo");
        }
        assert_eq!((log(d.a()), log(&d.b.conn)), (n_a, n_b), "a linha refeita não vira alteração");
        for conn in [&d.b.conn, &c.conn] {
            let e = crate::troca::protocolo4::acao::estado_em_memoria(conn).unwrap().unwrap();
            assert_eq!([&caio, &davi, &d.ana].map(|id| e.contas_ativas_na_linha(id)), [0, 0, 1]);
        }
        let lista = ok(&mut d.s, "usuarios_listar", json!({}));
        for id in [&caio, &davi] {
            let u = lista.as_array().unwrap().iter().find(|u| u["id"] == json!(id)).unwrap();
            assert_eq!((&u["gerente"], &u["contasDeGerente"]), (&json!(false), &json!(0)), "{u}");
        }
    }

    /// 017 (desenho v2 §1.3.5; a convivência): um computador na versão de antes guarda a saída sem dar efeito a ela (a linha
    /// continua de gerente). Quando ele é atualizado, abrir o banco basta para chegar ao mesmo resultado dos outros. O que
    /// ele não tem como saber: ele gravou no log dele, como "ativa", a linha que os outros já tinham desativado.
    #[test]
    fn f017_o_computador_atualizado_chega_ao_mesmo_resultado() {
        use crate::troca::protocolo4::contas::{CorpoEvento, DeixarDeSerGerente};
        let mut d = duas("f017-atualizado");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let linhas = d.de_a(&caio);
        d.levar(&linhas);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        let resumo = crate::usuarios::argon2_hash_para_teste("balcao-2026");
        let corpo = DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador: resumo.clone() };
        sai_em_a(&mut d, &caio, CorpoEvento::DeixarDeSerGerente(corpo));
        // Como a versão de antes: o evento guardado, e a linha de gerente.
        let reg = d.registro_de_a();
        for e in &reg.2 {
            guardado::guardar_evento(&d.b.conn, e).unwrap();
        }
        assert_eq!(d.em_b(&caio), (true, true, marcador()));
        let Duas { b, cb, .. } = d;
        drop(b);
        let b = Banco::abrir(&cb).unwrap();
        assert_eq!(linha_em(&b.conn, &caio), (false, true, resumo));
    }

    /// A senha entra neste computador, como na tela de entrar?
    fn entra(conn: &Connection, id: &str, senha: &str) -> bool {
        use crate::troca::protocolo4::acao::{conferir_login, Login};
        match conferir_login(conn, id, senha).unwrap() {
            Login::Abriu { .. } | Login::CaixaPorRetirada { .. } => true,
            Login::PeloResumo => crate::usuarios::conferir_senha(conn, id, senha).is_ok(),
            _ => false,
        }
    }

    /// 017 (T004 e T005): a pessoa sai pela tela, em A. Depois da troca, ela não entra em computador nenhum, chegue antes o
    /// registro da loja ou a mudança da linha. Quem deixou o cargo entra como caixa com a última senha.
    #[test]
    fn f017_quem_saiu_nao_entra_em_nenhum_computador() {
        use crate::troca::protocolo4::acao::{conferir_login, Login};
        let mut d = duas("f017-nenhum");
        let (caio, davi) = (d.operador("Caio"), d.operador("Davi"));
        d.promover(&caio, "Caio", "1234");
        d.promover(&davi, "Davi", "1234");
        let linhas = [d.de_a(&caio), d.de_a(&davi)].concat();
        d.levar(&linhas);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        for id in [&caio, &davi] {
            assert!(entra(&d.b.conn, id, "gerente-2222"), "a pré-condição: entrava em B");
        }
        for (id, comando) in [(&caio, "conta_deixar_de_ser_gerente"), (&davi, "conta_sair_da_loja")] {
            ok(&mut d.s, "entrar", json!({ "id": id, "senha": "gerente-2222" }));
            let saida = json!({ "senha": "gerente-2222" });
            ok(&mut d.s, comando, saida);
        }
        let reg = d.registro_de_a();
        let linhas = [d.de_a(&caio), d.de_a(&davi)].concat();
        let em_a = [&caio, &davi].map(|id| linha_em(d.a(), id));
        let mut c = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&c.conn, &reg.0).unwrap();
        // B: o registro primeiro. O computador novo: a linha primeiro.
        juntar(&d.b.conn, &reg);
        d.levar(&linhas);
        super::super::registro::aplicar_de(&mut c.conn, &linhas, &d.disp_a, None).unwrap();
        juntar(&c.conn, &reg);
        d.a();
        for conn in [&d.s.banco_para_teste().conn, &d.b.conn, &c.conn] {
            assert_eq!([&caio, &davi].map(|id| linha_em(conn, id)), em_a);
            for senha in ["gerente-2222", "caixa-1111", "balcao-2026"] {
                assert_eq!(entra(conn, &caio, senha), senha == "gerente-2222", "Caio, {senha}");
                assert!(matches!(conferir_login(conn, &davi, senha).unwrap(), Login::SaiuDaLoja), "Davi, {senha}");
            }
        }
        assert_eq!(d.pendentes_em_b(), 0, "nada pendente");
    }

    /// 017 (T004; desenho v2.1, N-2, passo 4b; ressalva 3, N-16): a vida de quem deixa de ser gerente, volta a ser e deixa de
    /// novo, com o que um gerente muda depois na ficha, e um "desativado" forjado enquanto ela era gerente. Todo computador
    /// chega ao mesmo resultado de A, em qualquer ordem de chegada das mudanças e dos retratos do registro.
    #[test]
    fn f017_a_ordem_de_chegada_nao_muda_quem_deixou_de_ser_gerente() {
        let mut d = duas("f017-ordem");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let mut retratos = vec![d.registro_de_a()];
        let deixar = |d: &mut Duas| {
            ok(&mut d.s, "entrar", json!({ "id": caio, "senha": "gerente-2222" }));
            let saida = json!({ "senha": "gerente-2222" });
            ok(&mut d.s, "conta_deixar_de_ser_gerente", saida);
            let ana = d.ana.clone();
            entrar(&mut d.s, &ana);
        };
        let ficha = |d: &mut Duas, ativo: bool, senha: &str| {
            let v = json!({ "id": caio, "nome": "Caio", "ativo": ativo, "gerente": false, "senha": senha, "senha2": senha });
            ok(&mut d.s, "usuario_salvar", v);
        };
        // Um programa estragado desativa a linha enquanto ela é de um gerente (o log guarda como chegou).
        let forjar = |d: &mut Duas| {
            let agora = crate::tempo::agora();
            d.a().execute("UPDATE usuario SET ativo = 0, atualizado_em = ?2 WHERE id = ?1", [&caio, &agora]).unwrap();
            let c = d.a();
            guardado::refazer_usuarios(c, &guardado::contas(c, &guardado::raiz(c).unwrap().unwrap()).unwrap()).unwrap();
        };
        forjar(&mut d);
        deixar(&mut d);
        retratos.push(d.registro_de_a());
        assert!(entra(d.a(), &caio, "gerente-2222"), "o desativado forjado não vale");
        ficha(&mut d, false, "");
        ficha(&mut d, true, "outra-4444");
        assert!(entra(d.a(), &caio, "outra-4444"));
        d.promover(&caio, "Caio", "1234");
        deixar(&mut d);
        retratos.push(d.registro_de_a());
        assert!(entra(d.a(), &caio, "gerente-2222"));
        let mudancas = d.de_a(&caio);
        let em_a = linha_em(d.a(), &caio);
        let n = mudancas.len();
        assert!(n >= 7, "{n}");
        let mut c = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&c.conn, &retratos[0].0).unwrap();
        let mut vazio = rusqlite::Connection::open_in_memory().unwrap();
        let copiar = |de: &Connection, para: &mut Connection| {
            let b = rusqlite::backup::Backup::new(de, para).unwrap();
            b.run_to_completion(1000, std::time::Duration::ZERO, None).unwrap();
        };
        copiar(&c.conn, &mut vazio);
        let mut casos = 0;
        for p0 in 0..=n {
            for p1 in p0..=n {
                for p2 in p1..=n {
                    copiar(&vazio, &mut c.conn);
                    for i in 0..=n {
                        for (p, r) in [p0, p1, p2].iter().zip(&retratos) {
                            if *p == i {
                                juntar(&c.conn, r);
                            }
                        }
                        if i < n {
                            super::super::registro::aplicar_de(&mut c.conn, &mudancas[i..=i], &d.disp_a, None).unwrap();
                        }
                    }
                    assert_eq!(linha_em(&c.conn, &caio), em_a, "o registro nas posições {p0}, {p1} e {p2} de {n}");
                    casos += 1;
                }
            }
        }
        assert!(casos >= 120, "{casos}");
    }

    /// 017 (T004; ressalva 3, N-16): enquanto B ainda não sabe da saída, um programa estragado em B manda um "desativado" da
    /// linha, mais novo que a saída. Ele é da linha de um gerente (leva o marcador), e um gerente está sempre ativo: não
    /// desativa quem deixou de ser. Já o gerente que desativa a pessoa depois, sabendo da saída, vale em todos.
    #[test]
    fn f017_o_desativado_que_chega_da_linha_de_gerente_nao_vale_depois_da_saida() {
        let mut d = duas("f017-forjado");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let linhas = d.de_a(&caio);
        d.levar(&linhas);
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        ok(&mut d.s, "entrar", json!({ "id": caio, "senha": "gerente-2222" }));
        let saida = json!({ "senha": "gerente-2222" });
        ok(&mut d.s, "conta_deixar_de_ser_gerente", saida);
        // Várias versões: a última de B é mais nova que a da saída em A.
        for ativo in [0, 1, 0, 1, 0] {
            let sql = "UPDATE usuario SET ativo = ?2, atualizado_em = ?3 WHERE id = ?1";
            d.b.conn.execute(sql, rusqlite::params![caio, ativo, crate::tempo::agora()]).unwrap();
        }
        let de_b = |d: &Duas| -> Vec<Alteracao> {
            let (todas, _) = super::super::registro::alteracoes_desde(&d.b.conn, 0, 100_000).unwrap();
            todas.into_iter().filter(|x| x.tabela == "usuario" && x.chave.contains(&caio)).collect()
        };
        let forjada = de_b(&d);
        let ultima: Value = serde_json::from_str(forjada.last().unwrap().dados.as_deref().unwrap()).unwrap();
        assert!(!ligado(&ultima["ativo"]) && ultima["senha_hash"] == json!(marcador()), "a pré-condição: {ultima}");
        let disp_b = d.b.dispositivo.clone();
        let trocar = |d: &mut Duas| {
            let (reg, de_a, de_b) = (d.registro_de_a(), d.de_a(&caio), de_b(d));
            super::super::registro::aplicar_de(&mut d.s.banco_para_teste().conn, &de_b, &disp_b, None).unwrap();
            d.levar(&de_a);
            juntar(&d.b.conn, &reg);
            juntar(d.a(), &reg);
            (reg, [de_a, de_b].concat())
        };
        let (reg, todas) = trocar(&mut d);
        for registro_antes in [true, false] {
            let mut c = Banco::em_memoria().unwrap();
            guardado::fixar_raiz(&c.conn, &reg.0).unwrap();
            if registro_antes {
                juntar(&c.conn, &reg);
            }
            super::super::registro::aplicar_de(&mut c.conn, &todas, &d.disp_a, None).unwrap();
            juntar(&c.conn, &reg);
            assert_eq!(linha_em(&c.conn, &caio), linha_em(d.a(), &caio), "registro_antes={registro_antes}");
        }
        assert_eq!(d.em_b(&caio), linha_em(d.a(), &caio));
        for conn in [&d.s.banco_para_teste().conn, &d.b.conn] {
            assert!(entra(conn, &caio, "gerente-2222"), "continua entrando como operador");
        }
        // Agora B sabe da saída: um gerente desativa a pessoa lá, e vale nos dois.
        let da_ana = d.de_a(&d.ana.clone());
        d.levar(&da_ana);
        crate::usuarios::alterar(&d.b.conn, &caio, "Caio", false, None).unwrap();
        trocar(&mut d);
        assert_eq!((linha_em(d.a(), &caio).1, d.em_b(&caio).1), (false, false));
    }

    /// 017 (T004): os dois computadores mudam a linha de quem deixou de ser gerente ao mesmo tempo (B sabendo ou não da
    /// saída). Eles terminam iguais, e a pessoa nunca volta a ser gerente por isso.
    #[test]
    fn f017_as_mudancas_dos_dois_lados_terminam_iguais() {
        for (caso, b_sabe, b_muda, a_muda) in [
            (0, true, "senha", "nome"),
            (1, true, "desativa", "senha"),
            (2, true, "nome", "desativa"),
            (3, false, "nome", "senha"),
            (4, false, "desativa", "nada"),
            (5, false, "nome", "nada"),
        ] {
            let mut d = duas(&format!("f017-dois-lados-{caso}"));
            let caio = d.operador("Caio");
            d.promover(&caio, "Caio", "1234");
            let linhas = d.de_a(&caio);
            d.levar(&linhas);
            let reg = d.registro_de_a();
            juntar(&d.b.conn, &reg);
            ok(&mut d.s, "entrar", json!({ "id": caio, "senha": "gerente-2222" }));
            let saida = json!({ "senha": "gerente-2222" });
            ok(&mut d.s, "conta_deixar_de_ser_gerente", saida);
            let depois = d.registro_de_a();
            let ate_a_saida = d.de_a(&caio);
            if b_sabe {
                juntar(&d.b.conn, &depois);
                d.levar(&ate_a_saida);
            }
            let muda = |c: &Connection, o: &str| match o {
                "nome" => drop(crate::usuarios::alterar(c, &caio, "Caio Novo", true, None).unwrap()),
                "senha" => drop(crate::usuarios::alterar(c, &caio, "Caio", true, Some("outra-5555")).unwrap()),
                "desativa" => {
                    let sql = "UPDATE usuario SET ativo = 0, atualizado_em = ?2 WHERE id = ?1";
                    c.execute(sql, [&caio, &crate::tempo::agora()]).unwrap();
                }
                _ => {}
            };
            muda(d.a(), a_muda);
            muda(&d.b.conn, b_muda);
            let disp_b = d.b.dispositivo.clone();
            let (todas, _) = super::super::registro::alteracoes_desde(&d.b.conn, 0, 100_000).unwrap();
            let de_b: Vec<_> = todas.into_iter().filter(|x| x.tabela == "usuario" && x.chave.contains(&caio)).collect();
            let de_a = d.de_a(&caio);
            super::super::registro::aplicar_de(&mut d.s.banco_para_teste().conn, &de_b, &disp_b, None).unwrap();
            d.levar(&de_a);
            juntar(&d.b.conn, &depois);
            juntar(d.a(), &depois);
            let (a, b) = (linha_em(d.a(), &caio), d.em_b(&caio));
            assert_eq!(a, b, "caso {caso}");
            assert!(!a.0, "caso {caso}");
            // Entre duas mudanças ao mesmo tempo, vale uma delas inteira; um "desativado", só o de quem sabe da saída.
            let podia_desativar = b_sabe && [a_muda, b_muda].contains(&"desativa");
            assert!(a.1 || podia_desativar, "caso {caso}");
        }
    }

    /// 017 (T009; desenho v2 §1.3.5): o computador numa versão antiga guarda a saída, mas ainda deixa a pessoa entrar como
    /// gerente. A lista de computadores pede para atualizá-lo; o que já anuncia que a saída vale, não.
    #[test]
    fn f017_a_lista_de_computadores_pede_para_atualizar_o_que_nao_conhece_a_saida() {
        use super::super::base::{RECURSOS, RECURSO_SAIDAS};
        use super::super::caixas::TEXTO_SAIDAS_SEM_EFEITO;
        assert!(RECURSOS.contains(&RECURSO_SAIDAS), "este computador anuncia");
        let mut d = duas("f017-lista");
        let antigo: Vec<&str> = RECURSOS.iter().copied().filter(|r| *r != RECURSO_SAIDAS).collect();
        for (disp, recursos) in [("antigo", antigo.join(",")), ("novo", RECURSOS.join(",")), ("sem", String::new())] {
            let sql = "INSERT INTO sync_par (dispositivo, nome, esquema, recursos) VALUES (?1, ?1, 99, ?2)";
            d.a().execute(sql, [disp, &recursos]).unwrap();
        }
        let r = ok(&mut d.s, "caixas_conhecidos", json!({}));
        let r = r.to_string();
        assert_eq!(r.matches(TEXTO_SAIDAS_SEM_EFEITO).count(), 2, "{r}");
        let lista = caixas_conhecidos(d.a()).unwrap();
        let aviso = |id: &str| lista.iter().find(|c| c.dispositivo == id).unwrap().aviso_saidas.clone();
        assert_eq!([aviso("antigo"), aviso("sem")], [TEXTO_SAIDAS_SEM_EFEITO; 2]);
        assert_eq!(aviso("novo"), "");
        // Quem nunca conversou direto com este computador não é acusado de nada (o B, aqui).
        let b = d.b.dispositivo.clone();
        assert!(lista.iter().filter(|c| c.dispositivo == b).all(|c| c.aviso_saidas.is_empty()));
    }

    /// §9.5, teste 2 (B-9, B-23): uma loja da Beta montada sem conta (só a linha-raiz) e com usuários mostra o aviso
    /// "A loja está sem gerente"; ele some quando a conta nasce (a junção traz a conta da Ana).
    #[test]
    fn o_aviso_da_loja_sem_gerente() {
        let mut d = duas("sem-gerente");
        let reg = d.registro_de_a();
        let c = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar(&c, "Caixa 9", 0);
        assert!(!crate::servico::avisos::loja_sem_gerente(&c.conn).unwrap(), "sem a Beta, nada");
        guardado::fixar_raiz(&c.conn, &reg.0).unwrap();
        assert!(crate::servico::avisos::loja_sem_gerente(&c.conn).unwrap(), "aparece");
        // T023 (parecer 113, B-1): o aviso diz o que fazer.
        let avisos = crate::servico::avisos::do_dia(&c.conn).unwrap();
        let a = avisos.iter().find(|a| a.id == "p4.loja_sem_gerente").expect("o aviso da loja sem gerente");
        assert!(a.descricao.contains(crate::servico::avisos::TEXTO_O_QUE_FAZER_SUPORTE), "{}", a.descricao);
        juntar(&c.conn, &reg);
        assert!(!crate::servico::avisos::loja_sem_gerente(&c.conn).unwrap(), "some quando a conta nasce");
    }

    /// Parecer 77, B-3: uma linha forjada contra um gerente que já tem conta (a Ana): tenta rebaixar, desativar e
    /// trocar o `senha_hash` por um resumo de uma senha conhecida. A tabela fica gerente, ativa e com o marcador; o log
    /// guarda o `gerente` corrigido, e o `ativo` e o `senha_hash` como chegaram (M-3; 017, v2.2 A1: é do log que a linha é
    /// refeita se a pessoa deixar de ser gerente); a senha forjada não abre a conta. Repassada a outro computador, a
    /// linha forjada também não tira nada de ninguém.
    #[test]
    fn a_linha_forjada_contra_um_gerente_com_conta() {
        let mut d = duas("contra-gerente");
        let ana = d.ana.clone();
        let forjado = crate::usuarios::argon2_hash_para_teste("forjada-2026");
        let mut lista = d.de_a(&ana);
        assert!(!lista.is_empty(), "a linha da Ana está no log de A");
        let ultima = lista.pop().unwrap();
        let mut dados: Value = serde_json::from_str(ultima.dados.as_deref().unwrap()).unwrap();
        dados["senha_hash"] = json!(forjado);
        let ultima =
            com(&com(&Alteracao { dados: Some(dados.to_string()), ..ultima }, "gerente", false), "ativo", false);
        lista.push(ultima.clone());
        d.levar(&lista);
        assert_eq!(d.em_b(&ana), (true, true, marcador()), "a tabela não muda o gerente");
        let log: String =
            d.b.conn.query_row("SELECT dados FROM alteracao WHERE id = ?1", [&ultima.id], |l| l.get(0)).unwrap();
        let log: Value = serde_json::from_str(&log).unwrap();
        assert!(ligado(&log["gerente"]), "o log leva o gerente corrigido: {log}");
        assert_eq!(guardado::como_01(&log["ativo"]), Some(false), "o ativo vai ao log como chegou: {log}");
        assert_eq!(log["senha_hash"], json!(forjado), "o senha_hash vai ao log como chegou");
        // O que B repassa (a linha antes ou depois do registro) deixa a Ana gerente também em outro computador.
        let reg = d.registro_de_a();
        let (todas, _) = super::super::registro::alteracoes_desde(&d.b.conn, 0, 100_000).unwrap();
        let repassadas: Vec<_> =
            todas.into_iter().filter(|x| x.tabela == "usuario" && x.chave.contains(&ana)).collect();
        for registro_antes in [true, false] {
            let mut c = Banco::em_memoria().unwrap();
            guardado::fixar_raiz(&c.conn, &reg.0).unwrap();
            if registro_antes {
                juntar(&c.conn, &reg);
            }
            super::super::registro::aplicar_de(&mut c.conn, &repassadas, &d.b.dispositivo, None).unwrap();
            if !registro_antes {
                juntar(&c.conn, &reg);
            }
            assert_eq!(linha_em(&c.conn, &ana), (true, true, marcador()), "registro antes: {registro_antes}");
        }
        let r = crate::troca::protocolo4::acao::conferir_login(&d.b.conn, &ana, "forjada-2026").unwrap();
        assert!(!matches!(r, crate::troca::protocolo4::acao::Login::Abriu { .. }), "a forjada não abre: {r:?}");
        assert_eq!(d.pendentes_em_b(), 0, "nada pendente");
    }

    /// Parecer 77, B-5: numa loja da Beta com a linha-raiz ilegível, o lote é recusado inteiro: a linha forjada com
    /// `gerente = 1` não entra (antes, sem o estado das contas, o gancho não rodava e a linha entrava).
    #[test]
    fn o_lote_com_a_raiz_ilegivel_e_recusado() {
        let mut d = duas("raiz-ilegivel");
        let caio = d.operador("Caio");
        let lista: Vec<_> = d.de_a(&caio).iter().map(|a| com(a, "gerente", true)).collect();
        // A linha-raiz só aceita acréscimos: o estrago passa pela exceção de teste (como um banco mexido por fora).
        let c = &d.b.conn;
        crate::dados::excecao::com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET json = '{}' WHERE id = 1", [])?))
            .unwrap();
        assert!(guardado::raiz(c).is_err(), "a linha-raiz não se lê");
        let r = super::super::registro::aplicar_de(&mut d.b.conn, &lista, &d.disp_a, None);
        assert!(r.is_err(), "o lote é recusado");
        let n: i64 = d.b.conn.query_row("SELECT COUNT(*) FROM usuario WHERE id = ?1", [&caio], |l| l.get(0)).unwrap();
        assert_eq!(n, 0, "a linha forjada não entrou");
    }

    /// Parecer 77, B-5: o passo único depois do commit do lote falha (um gatilho temporário recusa a gravação na
    /// `usuario`). O lote já valeu: a troca não é dada como falha (quem chama repetiria o lote), e o passo único da
    /// passada seguinte acerta a linha.
    #[test]
    fn a_falha_do_passo_unico_depois_do_commit_nao_derruba_o_lote() {
        let mut d = duas("falha-curta");
        let caio = d.operador("Caio");
        d.promover(&caio, "Caio", "1234");
        let lista = d.de_a(&caio);
        let reg = d.registro_de_a();
        aplicacao::ganchos_de_teste::ANTES_DO_LOTE.with(|g| *g.borrow_mut() = Some(Box::new(move |c| juntar(c, &reg))));
        aplicacao::ganchos_de_teste::ANTES_DA_CURTA.with(|g| {
            *g.borrow_mut() = Some(Box::new(|c| {
                c.execute_batch(
                    "CREATE TEMP TRIGGER t018_falha BEFORE UPDATE ON usuario BEGIN SELECT RAISE(ABORT, 'teste'); END;",
                )
                .unwrap()
            }))
        });
        let r = super::super::registro::aplicar_de(&mut d.b.conn, &lista, &d.disp_a, None);
        d.b.conn.execute_batch("DROP TRIGGER IF EXISTS temp.t018_falha;").unwrap();
        assert!(r.is_ok(), "a troca não é dada como falha: {:?}", r.err());
        let n: i64 = d.b.conn.query_row("SELECT COUNT(*) FROM usuario WHERE id = ?1", [&caio], |l| l.get(0)).unwrap();
        assert_eq!(n, 1, "o lote valeu");
        let reg = d.registro_de_a();
        juntar(&d.b.conn, &reg);
        assert_eq!(d.em_b(&caio), (true, true, marcador()), "a passada seguinte acerta a linha");
    }
}

#[test]
fn r15_quatro_computadores() {
    let (ca, a, u, mut ma, pa) = loja_beta_servindo("r16-a");

    let (cb, sb, mut mb, _) = caixa_2_da_loja(&ca, &u, pa, "r16-b");
    let (cc, sc, mut mc, _) = caixa_2_da_loja(&ca, &u, pa, "r16-c");
    let (cd, sd, mut md, _) = caixa_2_da_loja(&ca, &u, pa, "r16-d");

    let url = format!("127.0.0.1:{pa}");

    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &u);

    let mut f = crate::produtos::ficha_nova(&a.conn).unwrap();

    f.nome = "Correia".into();
    f.estoque_inicial = "5".into();

    f.precos = vec![crate::produtos::PrecoFicha { tabela: 1, preco: "30".into(), ..Default::default() }];

    let p = crate::produtos::salvar(&a.conn, &a.dispositivo, &u, &f).unwrap();

    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));

    let o = ok(
        &mut s,
        "trabalho_guardar",
        json!({
            "tipo":"venda",
            "chaveOperacao":"raiz",
            "estado":{
                "chaveVenda":"raiz",
                "chaveOrcamento":"antigo"
            }
        }),
    );

    let c = ok(
        &mut s,
        "trabalho_guardar",
        json!({
            "tipo":"venda",
            "chaveOperacao":"copia",
            "estado":{
                "origemTrabalhoId":o["id"],
                "chaveVenda":"copia",
                "chaveOrcamento":"alternativo"
            }
        }),
    );

    assert_eq!(ok(&mut s, "trabalho_concluir", json!({"id":o["id"]}))["removido"], true);

    compactar(&a.conn).unwrap();

    let t = ok(&mut s, "trabalho_abrir", json!({"id":c["id"]}));

    let pedido = |k: &str| {
        json!({
            "trabalhoId":"",
            "chaveOperacao":k,
            "conferido":true,
            "itens":[{"produtoId":p,"quantidade":"1"}],
            "tabela":1,
            "pagamentos":[{"forma":"dinheiro","valor":"30"}]
        })
    };

    let mut d = pedido("efetiva");

    d["trabalhoId"] = c["id"].clone();
    d["resumoEsperado"] = t["resumo"]["resumoSha256"].clone();

    // A chamada direta preserva a chave escolhida pelo teste.
    // O auxiliar chamar da Beta gera outra chave por padrão.
    let v: Value = serde_json::from_str(&s.chamar("venda_concluir", &d.to_string())).unwrap();

    assert_eq!(v["ok"], true, "{v}");

    assert_eq!(ok(&mut s, "trabalho_concluir", json!({"id":c["id"]}))["removido"], true);

    let raiz = guardado::raiz(&a.conn).unwrap().unwrap();

    let qtd = |b: &Banco| guardado::registro(&b.conn, &raiz).unwrap().1.autorizadas().len();

    assert_eq!(qtd(&a), 4);

    let tem = |b: &Banco, cmd: &str, k: &str| {
        let op = crate::operacoes::identificar(cmd, k, &u, &Value::Null);

        b.conn
            .query_row(
                "SELECT count(*) FROM trabalho_conclusao
              WHERE operacao_hex=lower(hex(?1))
                AND documento_id=?2
                AND json_extract(resultado,'$.id')=?2",
                rusqlite::params![&op.chave[..], v["dados"]["id"].as_str().unwrap()],
                |r| r.get::<_, i64>(0),
            )
            .unwrap()
            == 1
    };

    let b = Banco::abrir(&cb).unwrap();

    for path in [&cb, &cc, &cd] {
        puxar_de(9, path, &url).unwrap();
    }

    let chaves = [
        ("venda_concluir", "raiz"),
        ("orcamento_salvar", "antigo"),
        ("venda_concluir", "copia"),
        ("orcamento_salvar", "alternativo"),
    ];

    for banco in [&a, &b] {
        assert_eq!(qtd(banco), 4);
        assert!(tem(banco, "venda_concluir", "efetiva"));
    }

    // Captura o estado anterior às retiradas. A asserção final
    // permite observar a repetição financeira também na negativa.
    let chegaram = [&a, &b].iter().all(|b| chaves.iter().all(|(cmd, k)| tem(b, cmd, k)));

    for m in [&mut mb, &mut mc, &mut md] {
        assert!(m.encerrar(Duration::from_secs(20)));
    }

    drop((sb, sc, sd));

    let saem = [Banco::abrir(&cc).unwrap().dispositivo.clone(), Banco::abrir(&cd).unwrap().dispositivo.clone()];

    for vez in 0..2 {
        for id in &saem {
            let r = chamar(
                &mut s,
                "caixa_retirar",
                json!({
                    "dispositivo":id,
                    "motivo":"Mudança",
                    "senha":"1234"
                }),
            );

            if vez == 0 {
                assert_eq!(r["ok"], true, "{r}");
            } else {
                assert_eq!(r["erro"], crate::troca::protocolo4::retirada::TEXTO_NADA_A_RETIRAR, "{r}");
            }
        }

        puxar_de(9, &cb, &url).unwrap();

        for banco in [&a, &b] {
            assert_eq!(qtd(banco), 2);

            for id in &saem {
                assert!(super::servidor::retirado(&banco.conn, id).unwrap());
            }
        }
    }

    assert!(ma.encerrar(Duration::from_secs(20)));

    for banco in [&a, &b] {
        compactar(&banco.conn).unwrap();
    }

    drop((s, a, b, ma, mb, mc, md));

    // Reabre os dois computadores restantes, em arquivo.
    for path in [&cb, &ca] {
        let mut s = Servico::abrir_para_teste(path, false).unwrap();

        entrar(&mut s, &u);

        if path == &cb {
            ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
        }

        assert_eq!(qtd(s.banco_para_teste()), 2);

        for (cmd, k) in chaves {
            let mut d = pedido(k);

            if cmd == "orcamento_salvar" {
                d["pagamentos"] = json!([]);
            }

            let r: Value = serde_json::from_str(&s.chamar(cmd, &d.to_string())).unwrap();

            assert!(r["ok"] == false, "R15_quatro_computadores");

            assert!(r["erro"].as_str().unwrap().contains("já foi concluído"), "{r}");

            assert!(tem(s.banco_para_teste(), cmd, k));
        }

        let banco = s.banco_para_teste();

        for tabela in ["venda", "venda_pagamento"] {
            assert_eq!(
                banco.conn.query_row(&format!("SELECT count(*) FROM {tabela}"), [], |r| r.get::<_, i64>(0)).unwrap(),
                1
            );
        }

        assert_eq!(crate::estoque::saldo(&banco.conn, &p).unwrap(), 4000);
    }

    assert!(chegaram);
}

#[test]
fn r15_nome_linhagem() {
    assert!(TABELAS.contains(&"trabalho_linhagem"));
    let nome = super::conflitos::nome_no_resumo("trabalho_linhagem");
    if nome == "Registro" {
        panic!("R15_nome_linhagem");
    }
    assert_eq!(nome, "Lista de vínculos entre rascunhos");
}
