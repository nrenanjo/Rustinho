//! 010 (T006b, P2): os testes da troca pela rede numa loja da Beta que vieram dos arquivos do modelo de antes
//! (`testes_p4_troca.rs`, `testes_p4_r1.rs` a `r6.rs`, `testes_p4_api.rs` e `testes_seguranca_caixas.rs`, que saíram
//! com o protocolo 3 e a raiz-caixa). Cada um guarda a mesma regra de antes, agora sobre a montagem da Beta
//! (`apoio_beta`). A lista e a decisão de cada um estão em `evidencias/T006b_inventario.md`.
//!
//! Ficam dentro de `troca::sync` para rodar junto com os testes de rede (em série).

use super::apoio_beta::*;
use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::{cofre, guardado, hex, ingresso};
use crate::Servico;

/// (g) Restaurar um backup de antes de uma retirada não traz o caixa retirado
/// de volta: a restauração **junta** o registro de caixas (nunca o substitui).
/// Até a 0.9.19-dev.1 o banco do backup entrava inteiro e a retirada feita
/// depois dele sumia (risco registrado pela frente-p4; B.5 da análise unificada
/// de 05/11). Desde a T009 (0.9.19-dev.2) a restauração (`backup::restaurar`, o
/// `Pendente` que guarda "o que é deste computador") guarda as linhas do registro
/// antes e as devolve com `protocolo4::aprovados::juntar` depois. Na Beta (010, T006a), o registro plano: o `Pendente`
/// guarda as linhas das tabelas que só crescem e o `guardado::juntar_linhas` as devolve.
#[test]
fn seguro_restaurar_backup_nao_desfaz_retirada() {
    // 010 (T006a; aviso da revisão 14): reescrito para o registro da Beta. A restauração junta o registro deste
    // computador ao da cópia (§7): a retirada assinada depois da cópia continua valendo.
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
    use crate::troca::protocolo4::{guardado, retirada, Identidade};
    let _vez = crate::backup::testes::um_por_vez();
    let caminho = temp("restaurar");
    let b = Banco::abrir(&caminho).unwrap();
    let (u, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    let c2 = Identidade::gerar().unwrap();
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&u)).unwrap();
    let a = Aprovacao::Loja(AprovacaoLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &ac.raiz.loja_id,
        &Computador { chave: c2.publica(), chave_troca: c2.publica_troca(), dispositivo: "caixa-2", nome: "Caixa 2" },
        &crate::tempo::agora(),
    ));
    assert!(guardado::guardar_aprovacao(&b.conn, &a).unwrap());
    let raiz = ac.raiz.clone();
    let autorizado = |b: &Banco| guardado::registro(&b.conn, &raiz).unwrap().1.autorizada(&c2.publica());
    assert!(autorizado(&b));
    drop(b);
    let feito = crate::backup::fazer(&caminho, false).unwrap();
    let mut b = Banco::abrir(&caminho).unwrap();
    retirada::retirar_computador(&b.conn, &ac, "caixa-2", None, "computador roubado", &[0; 32]).unwrap();
    assert!(!autorizado(&b), "retirado antes de restaurar");
    crate::backup::restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1234").unwrap();
    assert!(!autorizado(&b), "restaurar o backup de antes trouxe de volta o caixa retirado");
    drop(b);
    assert!(!autorizado(&Banco::abrir(&caminho).unwrap()), "nem depois de reabrir");
}

// ---------------------------------------------------------------------------
// A retirada e a identidade do caixa na troca (de `testes_p4_troca.rs`, `testes_p4_r1.rs` e
// `testes_seguranca_caixas.rs`).
// ---------------------------------------------------------------------------

const PRAZO: Duration = Duration::from_secs(20);

/// A loja servindo e o caixa 2 que já entrou pelo convite e puxou os dados, com os dois motores **parados** (cada
/// teste liga os seus depois de montar o que precisa: assim o motor não puxa sozinho no meio da montagem). Devolve
/// (o caminho da loja, o banco da loja, a Ana, o caminho do caixa 2, o banco do caixa 2).
fn loja_e_caixa_2(nome: &str) -> (PathBuf, Banco, String, PathBuf, Banco) {
    let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo(&format!("{nome}-a"));
    let (cb, sb, mut mb, _pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, &format!("{nome}-b"));
    drop(sb);
    assert!(ma.encerrar(PRAZO));
    assert!(mb.encerrar(PRAZO));
    let b = Banco::abrir(&cb).unwrap();
    (ca, a, ua, cb, b)
}

/// O gerente da loja `ca` retira, pela tela e com a senha, o computador `dispositivo` (ou só a identidade `chave`).
fn retirar_pela_tela(ca: &Path, ua: &str, dispositivo: &str, chave: &str) {
    let mut sa = Servico::abrir_para_teste(ca, false).unwrap();
    entrar(&mut sa, ua);
    ok(
        &mut sa,
        "caixa_retirar",
        json!({ "dispositivo": dispositivo, "chave": chave, "motivo": "saiu da loja", "senha": "1234" }),
    );
}

/// (de `p4_caixa_retirado_deixa_de_trocar…`) O computador retirado deixa de trocar nos dois sentidos: nem puxa da loja
/// nem a loja puxa dele, e nada do que cada lado fez depois chega ao outro.
#[test]
fn beta_caixa_retirado_deixa_de_trocar() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-retirado");
        retirar_pela_tela(&ca, &ua, &b.dispositivo, "");
        cliente(&a, &ua, "Cliente depois da retirada");
        cliente(&b, &ua, "Cliente do retirado");
        let (mut ma, pt_a) = motor(&ca);
        let (mut mb, pt_b) = motor(&cb);
        let do_retirado = puxar(&cb, &format!("127.0.0.1:{pt_a}"), pt_b);
        let da_loja = puxar(&ca, &format!("127.0.0.1:{pt_b}"), pt_a);
        assert!(ma.encerrar(PRAZO));
        assert!(mb.encerrar(PRAZO));
        assert!(do_retirado.is_err(), "o retirado não puxa da loja: {do_retirado:?}");
        assert!(da_loja.is_err(), "a loja não puxa do retirado: {da_loja:?}");
        assert!(!tem_cliente(&b, "Cliente depois da retirada"), "nada da loja chegou ao retirado");
        assert!(!tem_cliente(&a, "Cliente do retirado"), "nada do retirado chegou à loja");
    })
    .join()
    .unwrap();
}

/// (de `p4_dispositivo_declarado_diferente_da_chave_e_recusado`) I3: o `dispositivo` que o caixa declara tem de ser o
/// da aprovação da chave do canal; declarando o de outro, a loja recusa.
#[test]
fn beta_dispositivo_declarado_diferente_da_chave_e_recusado() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-disp");
        cliente(&a, &ua, "Cliente que não pode ir");
        config::gravar(&b.conn, "dispositivo_id", "outro-caixa-qualquer-0001").unwrap();
        let (mut ma, pt_a) = motor(&ca);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        assert!(ma.encerrar(PRAZO));
        assert!(r.is_err(), "o pedido com outro dispositivo é recusado: {r:?}");
        assert!(!tem_cliente(&b, "Cliente que não pode ir"));
    })
    .join()
    .unwrap();
}

/// (de `p4_retirar_pela_chave_vale_por_maquina`, `seguro_caixa_retirado_recusado_mesmo_trocando_identificador` e
/// `seguro_revogacao_efetiva_por_chave_de_dispositivo`) Retirada a **identidade** (a chave) do caixa 2, o computador
/// vale como retirado (não sobra chave autorizada dele) e não volta trocando o identificador declarado: a retirada vale
/// pela chave provada no canal, não pelo que o pedido diz.
#[test]
fn beta_retirar_pela_chave_vale_por_maquina() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-chave");
        let chave_b = p4::identidade_deste_caixa(&cb).unwrap().identidade.publica();
        let disp_b = b.dispositivo.clone();
        retirar_pela_tela(&ca, &ua, &disp_b, &hex(&chave_b));
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let (_, reg) = guardado::registro(&a.conn, &lr).unwrap();
        assert!(!reg.autorizada(&chave_b), "a chave saiu");
        assert!(super::servidor::retirado(&a.conn, &disp_b).unwrap(), "e o computador vale como retirado");
        cliente(&a, &ua, "Cliente depois de retirar pela chave");
        config::gravar(&b.conn, "dispositivo_id", "outro-id-depois-da-retirada").unwrap();
        let (mut ma, pt_a) = motor(&ca);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        assert!(ma.encerrar(PRAZO));
        assert!(r.is_err(), "o retirado não volta trocando o identificador: {r:?}");
        assert!(!tem_cliente(&b, "Cliente depois de retirar pela chave"));
    })
    .join()
    .unwrap();
}

/// (de `c2r2_5_retirar_uma_identidade_do_caixa_ambiguo`) O computador com duas identidades autorizadas aparece com as
/// duas na lista; o gerente retira a que não vale mais e o computador continua, com a outra.
#[test]
fn beta_retirar_uma_identidade_do_caixa_com_duas() {
    let ca = temp("bt-duas");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    aprovar_de_mentira(&a, &ua, [7; 32], "disp-k", "Caixa K");
    aprovar_de_mentira(&a, &ua, [8; 32], "disp-k", "Caixa K");
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let lista = ok(&mut sa, "caixas_conhecidos", json!({}));
    let c = lista["caixas"].as_array().unwrap().iter().find(|c| c["dispositivo"] == "disp-k").cloned().unwrap();
    assert_eq!(c["identidades"].as_array().map(|l| l.len()), Some(2), "{c}");
    ok(
        &mut sa,
        "caixa_retirar",
        json!({ "dispositivo": "disp-k", "chave": hex(&[8; 32]), "motivo": "aprovação em dobro", "senha": "1234" }),
    );
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let (_, reg) = guardado::registro(&a.conn, &lr).unwrap();
    assert!(reg.autorizada(&[7; 32]) && !reg.autorizada(&[8; 32]), "sobrou a outra identidade");
    assert!(!super::servidor::retirado(&a.conn, "disp-k").unwrap(), "o computador continua");
}

/// (de `m1_cliente_recusa_servidor_que_diz_ser_outro_caixa`) I3 do lado de quem puxa: o computador autorizado que
/// responde dizendo ser outro é recusado, e nada dele chega.
#[test]
fn beta_cliente_recusa_servidor_que_diz_ser_outro_caixa() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-m1");
        cliente(&b, &ua, "Cliente do servidor que mente");
        config::gravar(&b.conn, "dispositivo_id", "disp-de-outro-caixa-m1").unwrap();
        let (mut mb, pt_b) = motor(&cb);
        let r = puxar(&ca, &format!("127.0.0.1:{pt_b}"), 0);
        assert!(mb.encerrar(PRAZO));
        assert_eq!(r.err().map(|e| e.to_string()).as_deref(), Some(p4::TEXTO_CAIXA_NAO_CONFERE));
        assert!(!tem_cliente(&a, "Cliente do servidor que mente"));
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// O anúncio (de `testes_p4_r1.rs` e `testes_seguranca_caixas.rs`).
// ---------------------------------------------------------------------------

/// (de `c2_7_anuncio_invalido_nao_avalia_o_registro`) Um pacote `RSA4` que não é anúncio válido (lixo, assinatura
/// errada, outra loja, outra linha-raiz) não faz avaliar o registro; o anúncio válido faz (o contador funciona).
#[test]
fn beta_anuncio_invalido_nao_avalia_o_registro() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let ca = temp("bt-c2-7");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let outro = Identidade::gerar().unwrap();
    aprovar_de_mentira(&a, &ua, outro.publica(), "disp-o", "Caixa O");
    let mut rep = anuncio::Repeticoes::nova();
    let mut lixo = anuncio::montar_beta(&outro, &ctx.loja, &lr.resumo(), 4242, agora_ms()).unwrap();
    let n = lixo.len();
    lixo[n - 1] ^= 0xFF;
    let outra_loja = anuncio::montar_beta(&outro, "outra-loja", &lr.resumo(), 4242, agora_ms()).unwrap();
    let outra_raiz = anuncio::montar_beta(&outro, &ctx.loja, &[9; 32], 4242, agora_ms()).unwrap();
    let mut so_magica = anuncio::MAGICA_ANUNCIO.to_vec();
    so_magica.extend_from_slice(&[0u8; 100]);
    let antes = p4::AVALIACOES_DO_REGISTRO.with(|c| c.get());
    for pacote in [&lixo, &outra_loja, &outra_raiz, &so_magica] {
        assert_eq!(p4::ler_anuncio(&a.conn, &ctx, pacote, &mut rep), None);
    }
    assert_eq!(p4::AVALIACOES_DO_REGISTRO.with(|c| c.get()), antes, "nenhum pacote inválido avaliou o registro");
    let certo = anuncio::montar_beta(&outro, &ctx.loja, &lr.resumo(), 4242, agora_ms()).unwrap();
    assert!(p4::ler_anuncio(&a.conn, &ctx, &certo, &mut rep).is_some());
    assert!(p4::AVALIACOES_DO_REGISTRO.with(|c| c.get()) > antes, "o anúncio válido avalia");
}

/// (de `m4_anuncio_com_dispositivo_de_outra_chave_nao_vira_par`) I3 do anúncio: a chave autorizada cuja aprovação diz
/// o `dispositivo` de outro computador (que já tem a chave dele) não vira par como se fosse ele.
#[test]
fn beta_anuncio_com_dispositivo_de_outra_chave_nao_vira_par() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let ca = temp("bt-m4");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    // Um computador K aprovado com o dispositivo de um computador J que já está na loja com a chave dele.
    let (j, k) = (Identidade::gerar().unwrap(), Identidade::gerar().unwrap());
    aprovar_de_mentira(&a, &ua, j.publica(), "disp-j", "Caixa J");
    aprovar_de_mentira(&a, &ua, k.publica(), "disp-j", "Caixa J?");
    let mut rep = anuncio::Repeticoes::nova();
    let de_k = anuncio::montar_beta(&k, &ctx.loja, &lr.resumo(), 4242, agora_ms()).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &de_k, &mut rep), None, "K não vira o computador J");
    let de_j = anuncio::montar_beta(&j, &ctx.loja, &lr.resumo(), 4243, agora_ms()).unwrap();
    assert_eq!(p4::ler_anuncio(&a.conn, &ctx, &de_j, &mut rep), None, "nem J, enquanto o dispositivo tem duas chaves");
    // Retirada a chave K, o J volta a virar par.
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    ok(
        &mut sa,
        "caixa_retirar",
        json!({ "dispositivo": "disp-j", "chave": hex(&k.publica()), "motivo": "não é o J", "senha": "1234" }),
    );
    let de_j = anuncio::montar_beta(&j, &ctx.loja, &lr.resumo(), 4244, agora_ms() + 1).unwrap();
    assert_eq!(
        p4::ler_anuncio(&a.conn, &ctx, &de_j, &mut rep),
        Some(("disp-j".to_string(), "Caixa J".to_string(), 4244))
    );
}

/// (de `seguro_anuncio_assinado_contra_falsificacao`) O anúncio que este computador manda é assinado pela chave dele:
/// adulterado, não confere; outra chave não assina por ele.
#[test]
fn beta_anuncio_assinado_contra_falsificacao() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let ca = temp("bt-se");
    let (a, _ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let pacote = p4::pacote_de_anuncio(&ctx, PORTA_TCP).unwrap();
    let lido = anuncio::abrir(&pacote, agora_ms()).expect("o anúncio é assinado e confere");
    assert_eq!(lido.chave, ctx.eu(), "a assinatura é da chave deste computador");
    let mut adulterado = pacote.clone();
    let ultimo = adulterado.len() - 1;
    adulterado[ultimo] ^= 0x01;
    assert!(anuncio::abrir(&adulterado, agora_ms()).is_err(), "o anúncio adulterado não confere");
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let outra = Identidade::gerar().unwrap();
    let falso = anuncio::montar_beta(&outra, &ctx.loja, &lr.resumo(), PORTA_TCP, agora_ms()).unwrap();
    assert_ne!(anuncio::abrir(&falso, agora_ms()).unwrap().chave, lido.chave, "outra chave anuncia a si mesma");
}

/// (de `m2_m7_anuncios_que_saem` e `c2r2_4_motor_manda_os_anuncios_certos`) Na Beta só sai o anúncio assinado da
/// versão 2 (com o resumo da linha-raiz), e o motor manda de fato só ele (no ponto do envio); sem o contexto do P4,
/// nenhum.
#[test]
fn beta_o_motor_manda_so_o_anuncio_assinado() {
    thread::spawn(|| {
        let ca = temp("bt-anuncios");
        let (a, _ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let ctx = p4::contexto(&a.conn, &ca).unwrap();
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let pacotes = p4::pacotes_de_anuncio(Some(&ctx), 4242);
        assert_eq!(pacotes.iter().map(|(n, _)| *n).collect::<Vec<_>>(), vec!["RSA4"]);
        let lido = crate::troca::protocolo4::anuncio::abrir(&pacotes[0].1, agora_ms()).unwrap();
        assert_eq!(lido.raiz, Some(lr.resumo()), "a versão 2");
        assert!(p4::pacotes_de_anuncio(None, 4242).is_empty(), "sem o contexto do P4, nenhum");
        let chave = std::fs::canonicalize(&ca).unwrap_or(ca.clone());
        // A porta já escolhida, como no programa. (A escolhida pelo sistema está no teste seguinte.)
        let porta = crate::testes_supervisao::portas_so_deste_teste().0.local_addr().unwrap().port();
        let mut m = Motor::iniciar(ca.clone(), porta, 0);
        m.portas(Duration::from_secs(10)).expect("as portas do motor abriram");
        thread::sleep(Duration::from_secs(3));
        assert!(m.encerrar(PRAZO));
        let anotados = p4::anuncios_mandados().lock().unwrap_or_else(|e| e.into_inner());
        let mandados = anotados.get(&chave).or_else(|| anotados.get(&ca)).cloned().unwrap_or_default();
        assert!(!mandados.is_empty() && mandados.iter().all(|n| *n == "RSA4"), "só o assinado: {mandados:?}");
    })
    .join()
    .unwrap();
}

/// Parecer 119, N-6: o computador que entra pelo convite nunca mostra "a loja está sem gerente", nem quando a busca do
/// registro da loja falha e os usuários chegam assim mesmo: a conta de quem convidou veio junto com a entrada, na mesma
/// gravação.
#[test]
fn quem_entra_pelo_convite_nao_ve_a_loja_sem_gerente() {
    let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("bt-sem-gerente-a");
    let cb = temp("bt-sem-gerente-b");
    let mut sb = caixa_novo(&cb);
    let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
    let texto = convite_da_loja(&ca, &ua, &codigo);
    let sem_gerente = |b: &Banco| crate::servico::avisos::loja_sem_gerente(&b.conn).unwrap();
    let contas = |b: &Banco| -> i64 {
        b.conn.query_row("SELECT COUNT(*) FROM conta_evento WHERE tipo = 'criacao'", [], |l| l.get(0)).unwrap()
    };
    assert!(!sem_gerente(&Banco::abrir(&cb).unwrap()), "antes de entrar");
    let r = ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
    assert_eq!(r["p4"]["aprovado"], true, "{r}");
    let b = Banco::abrir(&cb).unwrap();
    assert_eq!((tem_usuarios(&b), contas(&b)), (0, 1), "a conta da Ana chega na entrada, antes de qualquer usuário");
    assert!(!sem_gerente(&b), "acabou de entrar");

    // Na loja, um computador a mais: o registro dela fica diferente do daqui, e a troca vai buscar. A busca falha (aqui, o
    // limite de itens); a troca segue e traz os usuários.
    aprovar_de_mentira(&a, &ua, [77; 32], "disp-77", "Caixa 77");
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(Some(0)));
    let puxada = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
    ingresso::ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(None));
    puxada.expect("a falha do registro não para a troca");
    let raiz = guardado::raiz(&b.conn).unwrap().unwrap();
    let tem_o_77 = |b: &Banco| guardado::registro(&b.conn, &raiz).unwrap().1.autorizada(&[77; 32]);
    assert!(!tem_o_77(&b), "a busca do registro falhou de verdade");
    assert!(tem_usuarios(&b) > 0, "os usuários chegaram");
    assert!(!sem_gerente(&b), "os usuários chegaram sem o registro, e a loja tem gerente");
    assert!(ma.encerrar(PRAZO));
}

/// O anúncio leva a porta em que este caixa atende: ele espera essa porta abrir, e sai logo depois. Aqui o servidor demora
/// de propósito, com a porta escolhida pelo sistema e com a porta fixa da loja. Antes, a tarefa do anúncio podia passar na
/// frente: sem a porta, nada saía e o seguinte só vinha 10 s depois; com a porta fixa, o anúncio chamava os outros caixas
/// para uma porta ainda fechada.
#[test]
fn o_anuncio_espera_a_porta_abrir() {
    let lentos = &super::motor::ganchos_de_teste::LENTOS;
    let fixa = crate::testes_supervisao::portas_so_deste_teste().0.local_addr().unwrap().port();
    for porta in [0, fixa] {
        let ca = temp("bt-anuncio-porta");
        drop(loja_beta_em_arquivo(&ca, "Caixa 1"));
        let mandados = || {
            let todos = p4::anuncios_mandados().lock().unwrap_or_else(|e| e.into_inner());
            todos.get(&ca).cloned().unwrap_or_default()
        };
        // Sobra tempo para a tarefa do anúncio passar na frente (ela só lê o banco e abre a porta dela).
        lentos.lock().unwrap_or_else(|e| e.into_inner()).push((ca.clone(), Duration::from_secs(2)));
        let mut m = Motor::iniciar(ca.clone(), porta, 0);
        let (tcp, _) = loop {
            let antes = mandados();
            if let Some(abertas) = m.portas(Duration::ZERO) {
                break abertas;
            }
            assert!(antes.is_empty(), "porta {porta}: anunciou antes de a porta abrir: {antes:?}");
            assert!(m.problemas().is_empty(), "porta {porta}: {:?}", m.problemas());
            thread::sleep(Duration::from_millis(5));
        };
        lentos.lock().unwrap_or_else(|e| e.into_inner()).retain(|(c, _)| *c != ca);
        assert!(tcp != 0 && (porta == 0 || tcp == porta));
        let aberta = Instant::now();
        while mandados().is_empty() {
            assert!(aberta.elapsed() < Duration::from_secs(5), "porta {porta}: a porta abriu e o anúncio não saiu");
            thread::sleep(Duration::from_millis(10));
        }
        assert!(m.encerrar(PRAZO));
    }
}

/// (de `p4_procura_a_loja_pelos_anuncios`) Sem endereço, o caixa novo acha a loja pelo anúncio assinado que chega na
/// porta de anúncios (aqui uma porta sorteada, no loopback); o anúncio de outra loja não serve.
#[test]
fn beta_procura_a_loja_pelos_anuncios() {
    let ca = temp("bt-procura");
    let (a, _ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let pacote = p4::pacote_de_anuncio(&ctx, 4242).unwrap();
    let porta = UdpSocket::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let emissor = |pacote: Vec<u8>| {
        thread::spawn(move || {
            let s = UdpSocket::bind("127.0.0.1:0").unwrap();
            for _ in 0..15 {
                let _ = s.send_to(&pacote, ("127.0.0.1", porta));
                thread::sleep(Duration::from_millis(100));
            }
        })
    };
    let e = emissor(pacote.clone());
    let achados = p4::procurar_pelos_anuncios_em(&ctx.loja, Duration::from_secs(5), ("127.0.0.1", porta));
    e.join().unwrap();
    assert_eq!(achados, vec!["127.0.0.1:4242".parse::<SocketAddr>().unwrap()]);
    let e = emissor(pacote);
    let nada = p4::procurar_pelos_anuncios_em("outra-loja", Duration::from_millis(1200), ("127.0.0.1", porta));
    e.join().unwrap();
    assert!(nada.is_empty(), "o anúncio de outra loja não serve: {nada:?}");
}

// ---------------------------------------------------------------------------
// O motor, as portas e o contexto (de `testes_p4_r1.rs` a `r3.rs`).
// ---------------------------------------------------------------------------

/// (de `c2_13_espera_depois_de_falha_da_identidade`) Depois de uma falha da identidade, o motor espera antes de
/// tentar abrir de novo (cada conexão repetiria o cofre e o Argon2); passada a espera, tenta.
#[test]
fn beta_espera_depois_de_falha_da_identidade() {
    let ca = temp("bt-c2-13");
    let (a, _ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    assert!(p4::contexto(&a.conn, &ca).is_some());
    p4::marcar_falha_do_contexto(&ca, Duration::from_secs(0));
    assert!(p4::contexto(&a.conn, &ca).is_none(), "logo depois da falha, não tenta de novo");
    p4::marcar_falha_do_contexto(&ca, Duration::from_secs(31));
    assert!(p4::contexto(&a.conn, &ca).is_some(), "passada a espera, tenta de novo");
}

/// (de `c2r2_12_erro_do_banco_nao_para_o_p4`) Um erro passageiro do banco não deixa o P4 parado (a espera de 30 s é
/// só para a falha da identidade).
#[test]
fn beta_erro_do_banco_nao_para_o_p4() {
    let ca = temp("bt-c2r2-12");
    let (a, _ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    assert!(p4::contexto(&a.conn, &ca).is_some());
    a.conn.execute_batch("ALTER TABLE caixa_aprovacao RENAME TO caixa_aprovacao_fora").unwrap();
    assert!(p4::contexto(&a.conn, &ca).is_none(), "com o registro fora do lugar, sem contexto");
    a.conn.execute_batch("ALTER TABLE caixa_aprovacao_fora RENAME TO caixa_aprovacao").unwrap();
    assert!(p4::contexto(&a.conn, &ca).is_some(), "com o banco de volta, o P4 volta na hora");
}

/// (de `c2_15_portas_sem_senha_so_com_raiz`) Sem a senha da rede, as portas da troca abrem só com a linha-raiz; com a
/// troca ligada e sem ela, ficam fechadas.
#[test]
fn beta_portas_abrem_so_com_a_linha_raiz() {
    thread::spawn(|| {
        for (nome, com_raiz) in [("bt-portas-raiz", true), ("bt-portas-sem", false)] {
            let c = temp(nome);
            if com_raiz {
                loja_beta_em_arquivo(&c, "Caixa");
            } else {
                let b = Banco::abrir(&c).unwrap();
                crate::faixas::para_testes::configurar(&b, "Caixa", 0);
                salvar_ajustes(&b.conn, true, "").unwrap();
            }
            let mut m = Motor::iniciar(c.clone(), 0, 0);
            let portas = m.portas(Duration::from_secs(3));
            assert!(m.encerrar(PRAZO));
            assert_eq!(portas.is_some(), com_raiz, "{nome}: portas {portas:?}");
        }
    })
    .join()
    .unwrap();
}

/// (de `c2r3_7_anotacao_repetida_sai_uma_vez`) A mesma anotação só uma vez a cada 10 minutos.
#[test]
fn beta_anotacao_repetida_sai_uma_vez() {
    let texto = format!("teste c2r3-7 {}", crate::tempo::novo_id());
    let antes = crate::registro::ler_teste_contagem(&texto);
    for _ in 0..5 {
        p4::anotar_sem_repetir(&texto);
    }
    assert_eq!(crate::registro::ler_teste_contagem(&texto) - antes, 1);
}

// ---------------------------------------------------------------------------
// O negócio pela rede (de `testes_p4_r2.rs` e `r4.rs`).
// ---------------------------------------------------------------------------

/// (de `p4_negocio_volta_em_varios_lotes`) A volta em vários lotes (lote de 5, 20 cadastros): tudo chega, cada lote
/// por uma conexão autenticada.
#[test]
fn beta_negocio_volta_em_varios_lotes() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-lotes");
        for i in 0..20 {
            cliente(&a, &ua, &format!("Cliente em lote {i:02}"));
        }
        config::gravar(&a.conn, "sync_lote_teste", "5").unwrap();
        let (mut ma, pt_a) = motor(&ca);
        let antes = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        let conexoes = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst) - antes;
        assert!(ma.encerrar(PRAZO));
        let (_, aplicadas) = r.unwrap();
        assert!(aplicadas >= 20, "aplicou {aplicadas}");
        for i in 0..20 {
            assert!(tem_cliente(&b, &format!("Cliente em lote {i:02}")), "faltou o cliente {i}");
        }
        assert!(conexoes >= 4, "os lotes foram pelo fio do P4 ({conexoes} conexões)");
    })
    .join()
    .unwrap();
}

/// (de `p4_negocio_recomeco_depois_de_restaurar_backup`) O recomeço depois de restaurar um backup: o caixa volta ao
/// backup, perde o que recebeu depois, continua da loja (a linha-raiz) e recebe de novo pelo fio do P4.
#[test]
fn beta_negocio_recomeco_depois_de_restaurar_backup() {
    thread::spawn(|| {
        let _vez = crate::backup::testes::um_por_vez();
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-recomeco");
        drop(b);
        let feito = crate::backup::fazer(&cb, false).unwrap();
        cliente(&a, &ua, "Cliente depois do backup do caixa 2");
        let (mut ma, pt_a) = motor(&ca);
        puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).unwrap();
        let mut b = Banco::abrir(&cb).unwrap();
        assert!(tem_cliente(&b, "Cliente depois do backup do caixa 2"));
        crate::backup::restaurar(&mut b.conn, Some(&cb), &feito.arquivo, false, "1234").unwrap();
        assert!(!tem_cliente(&b, "Cliente depois do backup do caixa 2"), "o backup é de antes do cliente");
        assert!(guardado::tem_linha_raiz(&b.conn).unwrap(), "o caixa continua da loja depois de restaurar");
        let antes = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        let pelo_p4 = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst) - antes;
        assert!(ma.encerrar(PRAZO));
        r.unwrap();
        assert!(tem_cliente(&b, "Cliente depois do backup do caixa 2"), "o cliente voltou pelo recomeço");
        assert!(pelo_p4 >= 1, "pelo fio do P4");
    })
    .join()
    .unwrap();
}

/// (de `p4_negocio_endereco_desconhecido`) O computador da loja muda de porta (um endereço que o outro nunca viu): a
/// puxada tenta o P4 com as chaves autorizadas e acha o computador certo.
#[test]
fn beta_negocio_endereco_desconhecido() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-sonda");
        cliente(&a, &ua, "Cliente no endereço novo");
        let (mut ma, pt_novo) = motor(&ca);
        let antes = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst);
        let r = puxar(&cb, &format!("127.0.0.1:{pt_novo}"), 0);
        let pelo_p4 = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst) - antes;
        assert!(ma.encerrar(PRAZO));
        r.unwrap();
        assert!(tem_cliente(&b, "Cliente no endereço novo"));
        assert!(pelo_p4 >= 1, "pelo fio do P4");
    })
    .join()
    .unwrap();
}

/// (de `c2r4_2_resumo_das_tabelas_pelo_p4`) O resumo das tabelas também é comparado pelo fio do P4: em dia e iguais,
/// nada; uma linha mexida por fora na loja (sem passar pela troca) vai para o gerente nos dois lados.
#[test]
fn beta_resumo_das_tabelas_pelo_p4() {
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-resumo");
        let id = cliente(&a, &ua, "Fusível pelo P4");
        for x in [&a, &b] {
            config::gravar(&x.conn, "sync_resumo_teste", "sempre").unwrap();
        }
        let (mut ma, pt_a) = motor(&ca);
        let (mut mb, pt_b) = motor(&cb);
        let (end_a, end_b) = (format!("127.0.0.1:{pt_a}"), format!("127.0.0.1:{pt_b}"));
        let antes = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst);
        for _ in 0..2 {
            puxar(&cb, &end_a, pt_b).unwrap();
            puxar(&ca, &end_b, pt_a).unwrap();
        }
        let resumos = |x: &Banco| -> i64 {
            x.conn.query_row("SELECT COUNT(*) FROM sync_conflito WHERE tipo = 'resumo'", [], |l| l.get(0)).unwrap()
        };
        let quais = |x: &Banco| -> String {
            x.conn
                .query_row(
                    "SELECT COALESCE(group_concat(tabela), '') FROM sync_conflito WHERE tipo = 'resumo'",
                    [],
                    |l| l.get(0),
                )
                .unwrap()
        };
        assert_eq!(
            (resumos(&a), resumos(&b)),
            (0, 0),
            "em dia e iguais: nada para o gerente ({}; {})",
            quais(&a),
            quais(&b)
        );
        a.conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", []).unwrap();
        a.conn.execute("UPDATE pessoa SET nome = 'Fusível (mexido à mão)' WHERE id = ?1", [&id]).unwrap();
        a.conn.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", []).unwrap();
        puxar(&cb, &end_a, pt_b).unwrap();
        let pelo_p4 = p4::ATENDIDAS_PELO_P4.load(Ordering::SeqCst) - antes;
        assert!(ma.encerrar(PRAZO));
        assert!(mb.encerrar(PRAZO));
        assert_eq!((resumos(&a), resumos(&b)), (1, 1), "a diferença aparece nos dois caixas");
        assert!(pelo_p4 >= 5, "todas as puxadas passaram pelo fio do protocolo 4 ({pelo_p4})");
    })
    .join()
    .unwrap();
}

/// 010 (T022, P4): os resumos só se comparam com o mesmo registro; o par de versão anterior (sem o campo) não compara.
#[test]
fn t022_resumos_comparaveis_pelo_registro() {
    let base = json!({ "versao": 1, "classes": 2, "seqMaxima": 5, "cursorDoOutro": 5, "pendencias": 0 });
    let com = |r: Option<&str>| {
        let mut v = base.clone();
        if let Some(r) = r {
            v["registro"] = json!(r);
        }
        v
    };
    assert!(aplicacao::resumos_comparaveis(&com(Some("aa")), &com(Some("aa"))), "iguais comparam");
    assert!(!aplicacao::resumos_comparaveis(&com(Some("aa")), &com(Some("bb"))), "diferentes não comparam");
    assert!(!aplicacao::resumos_comparaveis(&com(Some("aa")), &com(None)), "o par sem o campo não compara");
    assert!(!aplicacao::resumos_comparaveis(&com(None), &com(Some("aa"))), "nem ao contrário");
    // T023 (§2, B-4 do parecer 98): os dois sem o campo (nulo × nulo) também não comparam. Mata o sub-mutante que tira
    // só o `is_string()`.
    assert!(!aplicacao::resumos_comparaveis(&com(None), &com(None)), "nulo com nulo não compara");
}

/// 010 (T022, P4; B-4 do parecer 77, emenda do 87 A-1/M-4): o registro de contas muda num caixa e a `usuario` muda junto
/// pelo passo único (sem log: a seq não anda). Na troca seguinte, quem puxa tira o resumo **antes** de a viagem trazer o
/// registro novo e compara **depois**: sem o registro no resumo, a `usuario` diferente vira um conflito "resumo" falso.
/// Pelo caminho real: o operador Carlos (que viajou pela troca) vira gerente na loja pelo núcleo, e depois deixa de ser, só
/// nela. 017 (v2.1, N-2): a promoção passou a ir ao log (o marcador); o registro que muda sem a seq andar é o da saída.
#[test]
fn t022_o_resumo_nao_acusa_quando_o_registro_muda_na_troca() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::contas::{CorpoEvento, DeixarDeSerGerente, Evento};
    thread::spawn(|| {
        let (ca, a, ua, cb, b) = loja_e_caixa_2("bt-t022-resumo");
        let carlos = {
            let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
            entrar(&mut sa, &ua);
            let d = json!({ "nome": "Carlos", "senha": "caixa-1111", "senha2": "caixa-1111", "ativo": true });
            ok(&mut sa, "usuario_salvar", d)["id"].as_str().unwrap().to_string()
        };
        for x in [&a, &b] {
            config::gravar(&x.conn, "sync_resumo_teste", "sempre").unwrap();
        }
        let (mut ma, pt_a) = motor(&ca);
        let (mut mb, pt_b) = motor(&cb);
        let (end_a, end_b) = (format!("127.0.0.1:{pt_a}"), format!("127.0.0.1:{pt_b}"));
        for _ in 0..2 {
            puxar(&cb, &end_a, pt_b).unwrap();
            puxar(&ca, &end_b, pt_a).unwrap();
        }
        let resumos = |x: &Banco| -> (i64, String) {
            x.conn
                .query_row(
                    "SELECT COUNT(*), COALESCE(group_concat(tabela), '') FROM sync_conflito WHERE tipo = 'resumo'",
                    [],
                    |l| Ok((l.get(0)?, l.get(1)?)),
                )
                .unwrap()
        };
        assert_eq!(
            (resumos(&a).0, resumos(&b).0),
            (0, 0),
            "em dia e iguais: nada ({:?}; {:?})",
            resumos(&a),
            resumos(&b)
        );
        let carlos_na_b: i64 =
            b.conn.query_row("SELECT COUNT(*) FROM usuario WHERE id = ?1", [&carlos], |l| l.get(0)).unwrap();
        assert_eq!(carlos_na_b, 1, "o Carlos viajou");
        let linha = |x: &Banco| -> (bool, bool, String) {
            let sql = "SELECT gerente, ativo, senha_hash FROM usuario WHERE id = ?1";
            x.conn.query_row(sql, [&carlos], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap()
        };
        // O Carlos vira gerente pelo núcleo, na loja, e as trocas levam a conta dele ao caixa 2.
        let ac = acao::abrir(&a.conn, "1234", Quem::SoDoUsuario(&ua)).unwrap();
        acao::criar_conta(&a.conn, &ac, &carlos, "carlos-gerente-1").unwrap();
        for _ in 0..2 {
            puxar(&cb, &end_a, pt_b).unwrap();
            puxar(&ca, &end_b, pt_a).unwrap();
        }
        assert!(linha(&a).0 && linha(&b).0, "gerente nos dois");
        assert_eq!((resumos(&a), resumos(&b)), ((0, String::new()), (0, String::new())), "a promoção não acusa nada");
        // Na loja, só nela: o Carlos deixa de ser gerente (o registro e o passo único, que não grava no log).
        let seq_antes = caixas::seq_maxima(&a.conn).unwrap();
        let lr = guardado::raiz(&a.conn).unwrap().unwrap();
        let ac = acao::abrir(&a.conn, "carlos-gerente-1", Quem::SoDoUsuario(&carlos)).unwrap();
        let ponta = guardado::contas(&a.conn, &lr).unwrap().ponta(&ac.conta).unwrap();
        let senha_operador = crate::usuarios::argon2_hash_para_teste("balcao-2026");
        let corpo = CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { vistas: vec![], senha_operador });
        let saida = Evento::assinar(&ac.par_conta().unwrap(), ac.conta, ponta, corpo, &crate::tempo::agora());
        guardado::aplicar(&a.conn, &lr, &[], &[saida], &[], &[]).unwrap();
        assert!(!linha(&a).0, "o passo único mudou a usuario na loja");
        assert_eq!(
            caixas::seq_maxima(&a.conn).unwrap(),
            seq_antes,
            "a seq não andou: os resumos continuam comparáveis"
        );
        // O caixa 2 puxa: a viagem traz o registro novo no meio da troca, e o passo único muda a usuario dele também. As
        // seguintes, já com o mesmo registro, comparam as linhas.
        for _ in 0..2 {
            puxar(&cb, &end_a, pt_b).unwrap();
            puxar(&ca, &end_b, pt_a).unwrap();
        }
        assert!(ma.encerrar(PRAZO));
        assert!(mb.encerrar(PRAZO));
        assert!(!linha(&b).0, "o registro chegou ao caixa 2 pela viagem");
        assert_eq!(linha(&a), linha(&b), "a mesma linha nos dois");
        assert_eq!(
            (resumos(&a).0, resumos(&b).0),
            (0, 0),
            "o registro que muda na troca não vira conflito falso ({:?}; {:?})",
            resumos(&a),
            resumos(&b)
        );
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// A segurança da entrada (de `testes_seguranca_caixas.rs`).
// ---------------------------------------------------------------------------

/// (de `seguro_entrada_legitima_registrada_na_auditoria`) A entrada de um caixa novo só vale com o convite do gerente,
/// e a aprovação fica na auditoria de quem atendeu, com o gerente do convite.
#[test]
fn beta_entrada_legitima_registrada_na_auditoria() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("bt-sa-a");
        let (cb, _sb, mut mb, _pt_b) = caixa_2_da_loja(&ca, &ua, pt_a, "bt-sa-b");
        assert!(ma.encerrar(PRAZO));
        assert!(mb.encerrar(PRAZO));
        let chave_b = hex(&p4::identidade_deste_caixa(&cb).unwrap().identidade.publica());
        let (quem, alvo): (Option<String>, String) = a
            .conn
            .query_row(
                "SELECT usuario_id, entidade_id FROM auditoria WHERE acao = 'aprovar_caixa' ORDER BY rowid DESC LIMIT 1",
                [],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .expect("a entrada ficou na auditoria de quem atendeu");
        assert_eq!(quem.as_deref(), Some(ua.as_str()), "com o gerente do convite");
        assert_eq!(alvo, chave_b, "e a chave do caixa que entrou");
    })
    .join()
    .unwrap();
}

/// Um intruso (uma chave que a loja não aprovou) abre uma conexão segura até a loja e manda um pedido: o pedido não
/// tem resposta, nem com um convite ativo na loja (a chave desconhecida só ganharia o canal de entrada).
fn intruso_nao_tem_resposta(pt_a: u16, chave_da_loja: crate::troca::protocolo4::Chave) -> Resultado<Value> {
    use crate::troca::protocolo4::{canal, Identidade};
    let intruso = Identidade::gerar().unwrap();
    let fluxo = TcpStream::connect(("127.0.0.1", pt_a)).unwrap();
    let autorizadas: std::collections::HashSet<_> = [chave_da_loja].into_iter().collect();
    let mut c = canal::conectar_autorizado(fluxo, &intruso, &autorizadas, Duration::from_secs(5), None)?;
    c.enviar_json(&json!({ "dispositivo": "intruso-0001", "desde": 0 }), Duration::from_secs(5), None)?;
    c.receber_json(1 << 20, Duration::from_secs(5), None)
}

/// (de `seguro_dispositivo_nao_autorizado_e_recusado`) A chave que a loja não aprovou é recusada na conexão segura,
/// com e sem um convite ativo na loja.
#[test]
fn beta_chave_nao_autorizada_e_recusada() {
    thread::spawn(|| {
        let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("bt-sb");
        let chave_a = p4::identidade_deste_caixa(&ca).unwrap().identidade.publica();
        let r = intruso_nao_tem_resposta(pt_a, chave_a);
        assert!(r.is_err(), "sem convite ativo: {r:?}");
        let codigo = crate::troca::protocolo4::Identidade::gerar().unwrap().codigo_de_pedido_beta("disp-convidado");
        convite_da_loja(&ca, &ua, &codigo);
        assert!(p4::tem_convite_ativo(&a.conn, &guardado::raiz(&a.conn).unwrap().unwrap().loja_id).unwrap());
        let r = intruso_nao_tem_resposta(pt_a, chave_a);
        assert!(r.is_err(), "com convite ativo: {r:?}");
        assert!(ma.encerrar(PRAZO));
    })
    .join()
    .unwrap();
}

/// (de `seguro_loja_nao_entrega_a_banco_vazio_nao_autorizado`) A loja não entrega usuários nem clientes a um banco
/// que não foi aprovado, nem quando ele tem a linha-raiz da loja (que não é segredo) e a troca ligada.
#[test]
fn beta_loja_nao_entrega_a_banco_nao_autorizado() {
    thread::spawn(|| {
        let (_ca, a, ua, mut ma, pt_a) = loja_beta_servindo("bt-sf-a");
        cliente(&a, &ua, "Cliente Sigiloso LGPDF");
        let cb = temp("bt-sf-b");
        let b = Banco::abrir(&cb).unwrap();
        guardado::fixar_raiz(&b.conn, &guardado::raiz(&a.conn).unwrap().unwrap()).unwrap();
        salvar_ajustes(&b.conn, true, &format!("127.0.0.1:{pt_a}")).unwrap();
        let _ = p4::identidade_deste_caixa(&cb).unwrap();
        let r = puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0);
        assert!(ma.encerrar(PRAZO));
        assert!(r.is_err(), "{r:?}");
        assert_eq!(tem_usuarios(&b), 0, "a loja não entrega usuários a um banco não autorizado");
        assert!(!tem_cliente(&b, "Cliente Sigiloso LGPDF"), "nem os clientes (LGPD)");
    })
    .join()
    .unwrap();
}

// ---------------------------------------------------------------------------
// O convite e a identidade pela tela (de `testes_p4_api.rs`, `testes_p4_r1.rs` e `r2.rs`).
// ---------------------------------------------------------------------------

/// (de `p4_api_caixa_novo_entra_pelo_convite_digitado`) O que a tela mostra no caminho do convite: o código do caixa
/// novo, o QR, a lista do gerente sem o segredo; um nome digitado errado ao lado do endereço certo não impede a
/// entrada; com o convite já usado, o erro mostrado é o da tentativa de verdade; e a auditoria tem quem gerou.
#[test]
fn beta_caixa_novo_entra_pelo_convite_digitado() {
    thread::spawn(|| {
        let (ca, _a, ua, mut ma, pt_a) = loja_beta_servindo("bt-api-conv-a");
        let cb = temp("bt-api-conv-b");
        let mut sb = caixa_novo(&cb);
        let id_b = ok(&mut sb, "p4_identidade", json!({}));
        let codigo = id_b["codigoPedido"].as_str().unwrap().to_string();
        assert_eq!(codigo.len(), 14, "12 caracteres em 3 grupos: {codigo}");
        assert_eq!(id_b["aprovado"], false);
        assert_eq!(id_b["cofreSistema"], false, "nos testes, a reserva local (DT-P4-09)");

        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &ua);
        let conv =
            ok(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo", "senha": "1234" }));
        let texto = conv["convite"].as_str().unwrap().to_string();
        assert!(conv["qr"].as_str().unwrap().starts_with("data:image/svg+xml;base64,"), "o QR vai como SVG");
        assert!(!conv["expiraEmTexto"].as_str().unwrap().is_empty());
        let lista = ok(&mut sa, "p4_convites", json!({}));
        assert_eq!(lista.as_array().unwrap().len(), 1, "o convite aparece na lista do gerente");
        assert!(!lista.to_string().contains(&texto), "a lista não mostra o segredo do convite");
        assert_eq!(lista[0]["gerente"], "Ana", "o nome de quem gerou (o identificador fica no banco)");

        let _t = super::cliente::resolvedor_de_teste::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = super::cliente::resolvedor_de_teste::Resolvedor::usar(|_| None);
        let r = ok(
            &mut sb,
            "p4_juntar_com_convite",
            json!({ "convite": texto, "enderecos": format!("nome-errado.loja.local, 127.0.0.1:{pt_a}") }),
        );
        assert_eq!(r["p4"]["aprovado"], true, "o caixa novo ficou aprovado: {r}");
        assert!(r.get("temSenha").is_none(), "a senha da rede saiu da tela (D15): {r}");
        assert_eq!(ok(&mut sa, "p4_convites", json!({})).as_array().unwrap().len(), 0, "o convite foi usado");
        let cc = temp("bt-api-conv-c");
        let mut sc = caixa_novo(&cc);
        let r = chamar(
            &mut sc,
            "p4_juntar_com_convite",
            json!({ "convite": texto, "enderecos": format!("nome-errado.loja.local, 127.0.0.1:{pt_a}") }),
        );
        drop(_r);
        assert_eq!(r["ok"], false, "{r}");
        assert!(!r["erro"].as_str().unwrap_or("").contains("não foi encontrado"), "o erro real, e não o do nome: {r}");

        let aud = ok(&mut sa, "auditoria_listar", json!({}));
        let gerado = aud.as_array().unwrap().iter().find(|x| x["acao"] == "p4_convite_gerado").expect("auditado");
        assert_eq!(gerado["usuario"], "Ana", "a auditoria do convite tem o nome de quem gerou: {gerado}");
        assert!(ma.encerrar(PRAZO));
    })
    .join()
    .unwrap();
}

/// (de `p4_api_convite_e_entrada_recusados_fora_das_regras`) O convite exige o gerente e a troca ligada; o caixa que já
/// tem usuários não "entra" como caixa novo (e ouve isso na hora); o endereço digitado errado vai ao campo certo.
#[test]
fn beta_convite_e_entrada_recusados_fora_das_regras() {
    thread::spawn(|| {
        let ca = temp("bt-api-regras-a");
        let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let caixa = crate::usuarios::criar(&a.conn, &a.dispositivo, "Bia", "1234", true).unwrap().id;
        let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut sa, &caixa);
        // T023 (parecer 116, M-2): com o operador na tela, o convite pede a senha de um gerente no próprio pedido; sem
        // ela, ou com uma senha que não é de gerente, não sai (a senha certa de um gerente abre a ação: ver
        // `t023_operador_com_a_senha_do_gerente_no_pedido`).
        let r = chamar(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": "ABCD-EFGH-JKLM", "nome": "X" }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "sem a senha: {r}");
        let r = chamar(
            &mut sa,
            "p4_gerar_convite",
            json!({ "codigoPedido": "ABCD-EFGH-JKLM", "nome": "X", "senha": "nao-e-de-gerente" }),
        );
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "senha errada: {r}");
        let r = chamar(&mut sa, "p4_convites", json!({}));
        assert_eq!(r["ok"], false, "nem vê a lista: {r}");

        entrar(&mut sa, &ua);
        salvar_ajustes(&a.conn, false, "").unwrap();
        let r = chamar(
            &mut sa,
            "p4_gerar_convite",
            json!({ "codigoPedido": "ABCD-EFGH-JKLM", "nome": "X", "senha": "1234" }),
        );
        assert_eq!(r["erro"], p4::TEXTO_CONVITE_SEM_TROCA, "{r}");

        let r = {
            let _t = super::cliente::resolvedor_de_teste::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
            let _r = super::cliente::resolvedor_de_teste::Resolvedor::usar(|_| {
                std::thread::sleep(Duration::from_secs(3));
                None
            });
            let inicio = std::time::Instant::now();
            let r = chamar(
                &mut sa,
                "p4_juntar_com_convite",
                json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "lento1.loja.local, lento2.loja.local" }),
            );
            assert!(inicio.elapsed() < Duration::from_millis(1500), "esperou os nomes: {:?}", inicio.elapsed());
            std::thread::sleep(Duration::from_millis(3200));
            r
        };
        assert_eq!(r["ok"], false, "{r}");
        let cn = temp("bt-api-regras-novo");
        let mut sn = caixa_novo(&cn);
        let _t = super::cliente::resolvedor_de_teste::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = super::cliente::resolvedor_de_teste::Resolvedor::usar(|_| None);
        let inicio = std::time::Instant::now();
        let r = chamar(
            &mut sn,
            "p4_juntar_com_convite",
            json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "caixa-da-frente" }),
        );
        assert_eq!(r["campo"], "enderecos", "{r}");
        assert!(inicio.elapsed() < Duration::from_secs(6), "sem a procura de 12 s: {:?}", inicio.elapsed());
        assert!(r["erro"].as_str().unwrap_or("").contains("caixa-da-frente"), "{r}");
        assert!(r["erro"].as_str().unwrap_or("").contains("não foi encontrado na rede"), "{r}");
        drop(_r);
        let r = chamar(
            &mut sn,
            "p4_juntar_com_convite",
            json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "caixa_da_frente" }),
        );
        assert_eq!(r["campo"], "enderecos", "{r}");
    })
    .join()
    .unwrap();
}

/// (de `p4_api_leituras_da_tela_nao_abrem_a_identidade`) A leitura da troca de dados (linha da tela) não abre a
/// identidade: num caixa novo, nada é criado até o comando demorado. E a tela não ouve mais da senha da rede.
#[test]
fn beta_leituras_da_tela_nao_abrem_a_identidade() {
    let cb = temp("bt-api-leitura");
    let mut sb = caixa_novo(&cb);
    let arquivo = cofre::caminho_identidade(cb.parent().unwrap(), &cofre::Modo::Instalado).unwrap();
    let r = ok(&mut sb, "sync_ler", json!({}));
    assert_eq!(r["p4"]["aprovado"], false);
    assert!(r.get("temSenha").is_none() && r.get("senhaFraca").is_none(), "{r}");
    assert!(!arquivo.exists(), "a leitura da tela não criou a identidade");
    ok(&mut sb, "p4_identidade", json!({}));
    assert!(arquivo.exists(), "o comando demorado cria a identidade do caixa novo");
}

/// (de `p4_caixa_do_p4_liga_a_troca_sem_a_senha_da_rede`) Na Beta, o gerente desliga e liga a troca sem senha nenhuma;
/// a senha da rede que tivesse ficado gravada sai no primeiro salvar; e, sem a linha-raiz, ligar não abre a troca.
#[test]
fn beta_liga_a_troca_sem_a_senha_da_rede() {
    let c = temp("bt-liga");
    let (b, ua) = loja_beta_em_arquivo(&c, "Caixa 1");
    config::gravar(&b.conn, "sync_senha", "senha-de-antes").unwrap();
    let mut s = Servico::abrir_para_teste(&c, false).unwrap();
    entrar(&mut s, &ua);
    ok(&mut s, "sync_salvar", json!({ "ligado": false, "enderecos": "" }));
    assert!(!ajustes(&b.conn).unwrap().ligado);
    assert_eq!(config::ler(&b.conn, "sync_senha").unwrap(), None, "a senha de antes saiu");
    ok(&mut s, "sync_salvar", json!({ "ligado": true, "enderecos": "" }));
    let aj = ajustes(&b.conn).unwrap();
    assert!(aj.ligado && troca_ativa(&b.conn, &aj), "ligou sem senha");
    let cc = temp("bt-liga-sem-raiz");
    let x = Banco::abrir(&cc).unwrap();
    salvar_ajustes(&x.conn, true, "").unwrap();
    let aj = ajustes(&x.conn).unwrap();
    assert!(aj.ligado && !troca_ativa(&x.conn, &aj), "sem a linha-raiz, a troca não tem como falar");
}

/// (de `p4_api_identidade_nova_so_quando_a_atual_nao_abre`) A identidade nova só sai quando a deste computador não
/// abre, com o gerente; a tela fica sabendo pelo campo "identidade"; a auditoria guarda quem fez; o código passa a ser
/// o da identidade nova.
#[test]
fn beta_identidade_nova_so_quando_a_atual_nao_abre() {
    let cb = temp("bt-identidade-nova");
    let b = Banco::abrir(&cb).unwrap();
    let ub = crate::faixas::para_testes::configurar(&b, "Caixa 1", 0);
    drop(b);
    let arquivo = cofre::caminho_identidade(cb.parent().unwrap(), &cofre::Modo::Instalado).unwrap();
    std::fs::create_dir_all(arquivo.parent().unwrap()).unwrap();
    std::fs::write(&arquivo, b"identidade de antes, sem o segredo").unwrap();
    let mut s = Servico::abrir_para_teste(&cb, false).unwrap();
    let r = chamar(&mut s, "p4_identidade", json!({}));
    assert_eq!(r["campo"], "identidade", "a tela pode oferecer a identidade nova: {r}");
    entrar(&mut s, &ub);
    let nova = ok(&mut s, "p4_gerar_identidade_nova", json!({}));
    let codigo = nova["codigoPedido"].as_str().unwrap().to_string();
    assert_eq!(ok(&mut s, "p4_identidade", json!({}))["codigoPedido"], codigo.as_str(), "o código é o da nova");
    let arquivadas = std::fs::read_dir(arquivo.parent().unwrap())
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".antiga-"))
        .count();
    assert!(arquivadas >= 1, "a identidade de antes ficou arquivada, não apagada");
    let r = chamar(&mut s, "p4_gerar_identidade_nova", json!({}));
    assert_eq!(r["ok"], false, "com a identidade abrindo, não gera outra: {r}");
    let aud = ok(&mut s, "auditoria_listar", json!({}));
    let feito = aud.as_array().unwrap().iter().find(|x| x["acao"] == "p4_identidade_nova").expect("auditado");
    assert_eq!(feito["usuario"], "Ana", "{feito}");
    assert!(feito["detalhes"].to_string().contains(&codigo));
}

/// (de `c2r2_1_gerente_diz_que_o_caixa_foi_retirado`) O gerente diz que o computador foi retirado (ele não tinha como
/// saber): a identidade nova sai mesmo com a atual abrindo, e a antiga fica arquivada.
#[test]
fn beta_gerente_diz_que_o_caixa_foi_retirado() {
    let ca = temp("bt-c2r2-1");
    let (_a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let antes = p4::identidade_deste_caixa(&ca).unwrap().identidade.codigo_de_pedido();
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ua);
    let r = chamar(&mut s, "p4_gerar_identidade_nova", json!({}));
    assert_eq!(r["ok"], false, "sem dizer que foi retirado, a identidade que abre não muda: {r}");
    ok(&mut s, "p4_gerar_identidade_nova", json!({ "confirmarRetirado": true }));
    let depois = p4::identidade_deste_caixa(&ca).unwrap().identidade.codigo_de_pedido();
    assert_ne!(depois, antes, "outra identidade");
    let pasta = cofre::caminho_identidade(ca.parent().unwrap(), &cofre::Modo::Instalado).unwrap();
    let arquivadas = std::fs::read_dir(pasta.parent().unwrap())
        .unwrap()
        .filter(|e| e.as_ref().unwrap().file_name().to_string_lossy().contains(".antiga-"))
        .count();
    assert!(arquivadas >= 1, "a identidade de antes ficou arquivada");
}

/// (de `c2r2_11_cancelar_convite_pela_api`) O gerente cancela o convite pela tela: ele sai da lista, o segredo sai do
/// banco (o convite não serve mais) e a auditoria registra.
#[test]
fn beta_cancelar_convite_pela_tela() {
    let ca = temp("bt-c2r2-11");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut sa = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut sa, &ua);
    let codigo = crate::troca::protocolo4::Identidade::gerar().unwrap().codigo_de_pedido_beta("disp-3");
    let conv = ok(&mut sa, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa 3", "senha": "1234" }));
    let lista = ok(&mut sa, "p4_cancelar_convite", json!({ "id": conv["id"] }));
    assert_eq!(lista.as_array().unwrap().len(), 0, "o convite saiu da lista");
    let n: i64 =
        a.conn.query_row("SELECT COUNT(*) FROM p4_convite WHERE segredo_ativo IS NOT NULL", [], |l| l.get(0)).unwrap();
    assert_eq!(n, 0, "o segredo do convite cancelado saiu");
    let aud: i64 = a
        .conn
        .query_row("SELECT COUNT(*) FROM auditoria WHERE acao = 'p4_convite_cancelado'", [], |l| l.get(0))
        .unwrap();
    assert_eq!(aud, 1);
}

/// (de `m5_restaurar_backup_apaga_os_segredos_dos_convites`) Restaurar um backup apaga os segredos dos convites que
/// vieram nele (um convite antigo não volta a valer).
#[test]
fn beta_restaurar_backup_apaga_os_segredos_dos_convites() {
    let _vez = crate::backup::testes::um_por_vez();
    let caminho = temp("bt-m5");
    let (b, ua) = loja_beta_em_arquivo(&caminho, "Caixa 1");
    let codigo = crate::troca::protocolo4::Identidade::gerar().unwrap().codigo_de_pedido_beta("disp-3");
    convite_da_loja(&caminho, &ua, &codigo);
    let ativos = |b: &Banco| -> i64 {
        b.conn.query_row("SELECT COUNT(*) FROM p4_convite WHERE segredo_ativo IS NOT NULL", [], |l| l.get(0)).unwrap()
    };
    assert_eq!(ativos(&b), 1);
    drop(b);
    let feito = crate::backup::fazer(&caminho, false).unwrap();
    let mut b = Banco::abrir(&caminho).unwrap();
    crate::backup::restaurar(&mut b.conn, Some(&caminho), &feito.arquivo, false, "1234").unwrap();
    assert_eq!(ativos(&b), 0, "o convite do backup não volta a valer");
}

/// (de `t025_convite_consumido_enquanto_outra_conexao_grava`) Outra conexão deste computador grava enquanto o convite
/// é atendido: o atendimento espera a vez (a transação `IMMEDIATE`) e aprova, sem "database is locked".
#[test]
fn beta_convite_atendido_enquanto_outra_conexao_grava() {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::aprovados::Pedido;
    use crate::troca::protocolo4::Identidade;
    let caminho = temp("bt-t025");
    let (b, ana) = loja_beta_em_arquivo(&caminho, "Caixa 1");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let atendente = p4::identidade_deste_caixa(&caminho).unwrap();
    let novo = Identidade::gerar().unwrap();
    let pedido = Pedido::com_dispositivo(&novo, "disp-t025");
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(&ana)).unwrap();
    let conv = ingresso::gerar_convite(
        &b.conn,
        &ac,
        &atendente.identidade.publica(),
        &pedido.codigo_beta(),
        "Caixa 2",
        &ana,
        "",
    )
    .unwrap();
    let conn = abrir_conexao(&caminho).unwrap();
    let (pronto, esperar) = std::sync::mpsc::channel();
    let outra = {
        let caminho = caminho.clone();
        thread::spawn(move || {
            let c = abrir_conexao(&caminho).unwrap();
            c.execute_batch("BEGIN IMMEDIATE").unwrap();
            config::gravar(&c, "t025_outra_conexao", "gravou").unwrap();
            pronto.send(()).unwrap();
            thread::sleep(Duration::from_millis(400));
            c.execute_batch("COMMIT").unwrap();
        })
    };
    esperar.recv().unwrap();
    let r = ingresso::atender(&conn, &lr, &atendente.identidade, &conv.id, &pedido, &crate::tempo::agora());
    outra.join().unwrap();
    r.expect("o convite é atendido depois que a outra conexão grava");
    let (_, reg) = guardado::registro(&conn, &lr).unwrap();
    assert!(reg.autorizada(&novo.publica()));
    assert_eq!(config::ler(&conn, "t025_outra_conexao").unwrap().as_deref(), Some("gravou"));
}
