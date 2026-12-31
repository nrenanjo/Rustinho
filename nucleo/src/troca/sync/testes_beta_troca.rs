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

#[test]
fn tro17_conferir_uma_vez_em_base_com_vinte_mil_pecas() {
    let ca = temp("tro17-volume");
    let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
    super::testes_precos_acabamento::muitas_pecas(&a, 20_000);
    let mut execucoes = 0;
    for contato in 1..=4 {
        let inicio = Instant::now();
        if let Some(reserva) = conferencia::planejar_local(&a.conn, &ca, false).unwrap() {
            registrar_referencias(&a.conn).unwrap();
            verificar_depois(&a.conn).unwrap();
            reserva.concluir();
            execucoes += 1;
        }
        eprintln!("TRO-17, 20 mil peças, contato {contato}, conferências {execucoes}, duração {:?}", inicio.elapsed());
        assert_eq!(execucoes, 1);
    }
}

#[test]
fn tro17_concorrencia_com_pendencia_e_chegada_durante_a_conferencia() {
    let ca = temp("tro17-pendente");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    a.conn
        .execute(
            "INSERT INTO sync_referencia(tabela,chave,pai,falta,estado,desde)
        VALUES ('produto','[]','grupo','[]','esperando',?1)",
            [crate::tempo::agora()],
        )
        .unwrap();
    let primeira = conferencia::planejar_local(&a.conn, &ca, false).unwrap().unwrap();
    let repetiu = thread::scope(|s| {
        s.spawn(|| {
            let b = Connection::open(&ca).unwrap();
            conferencia::planejar_local(&b, &ca, false).unwrap().is_some()
        })
        .join()
        .unwrap()
    });
    assert!(!repetiu, "duas puxadas iguais repetiram a varredura da mesma pendência");
    cliente(&a, &ua, "Mudança posterior");
    let nova = conferencia::planejar_local(&a.conn, &ca, true).unwrap().expect("a mudança não pode se perder");
    primeira.concluir();
    assert!(conferencia::planejar_local(&a.conn, &ca, false).unwrap().is_none());
    nova.concluir();
    assert!(conferencia::planejar_local(&a.conn, &ca, false).unwrap().is_some());
}

#[test]
fn tro17_reservar_conferencia_para_uma_puxada_e_repetir_se_falhar() {
    let ca = temp("tro17-concorrente");
    let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let planejar = || conferencia::planejar_local(&a.conn, &ca, false).unwrap();
    let primeiro = planejar().unwrap();
    let repetiu = thread::scope(|s| {
        s.spawn(|| {
            let b = Connection::open(&ca).unwrap();
            conferencia::planejar_local(&b, &ca, false).unwrap().is_some()
        })
        .join()
        .unwrap()
    });
    assert!(!repetiu, "uma segunda puxada iniciou a mesma varredura");
    drop(primeiro);
    let segunda = planejar().expect("falha permite nova tentativa imediata");
    segunda.concluir();
    assert!(planejar().is_none());
    assert!(conferencia::planejar_local(&a.conn, &ca, true).unwrap().is_some());
}

#[test]
fn tro17_relogio_de_outro_banco_nao_expira_a_conferencia_deste() {
    use super::conferencia::ganchos_de_teste::ADIANTADO;
    let ca = temp("tro17-relogio-a");
    let cb = temp("tro17-relogio-b");
    let (a, _) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let (b, _) = loja_beta_em_arquivo(&cb, "Caixa 2");
    conferencia::planejar_local(&a.conn, &ca, true).unwrap().unwrap().concluir();
    ADIANTADO.set(conferencia::INTERVALO + Duration::from_secs(1));
    conferencia::planejar_local(&b.conn, &cb, true).unwrap().unwrap().concluir();
    ADIANTADO.set(Duration::ZERO);
    assert!(conferencia::planejar_local(&a.conn, &ca, false).unwrap().is_none());
}

#[test]
fn tro17_rever_na_chegada_na_pendencia_e_por_tempo_sem_varrer_toda_troca_vazia() {
    use super::cliente::CONFERENCIAS_DE_TESTE as vezes;
    use super::conferencia::ganchos_de_teste::ADIANTADO;
    let (ca, a, ua, cb, b) = loja_e_caixa_2("tro17");
    let (mut ma, pt_a) = motor(&ca);
    let receber = || puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).unwrap().1;
    vezes.set((0, 0));
    // O preparo do segundo caixa já sincroniza. Mudar o banco local para
    // começar a medição com uma conferência realmente necessária.
    cliente(&b, &ua, "Mudança local de teste");
    assert_eq!(receber(), 0);
    assert_eq!(vezes.get(), (1, 1));
    for _ in 0..3 {
        assert_eq!(receber(), 0);
    }
    assert_eq!(vezes.get(), (1, 1), "repetiu as duas varreduras sem novidade");
    cliente(&a, &ua, "Chegada de teste");
    assert!(receber() > 0);
    assert_eq!(vezes.get(), (2, 2));
    b.conn
        .execute(
            "INSERT INTO sync_referencia(tabela,chave,pai,falta,estado,desde)
        VALUES ('produto','[]','grupo','[]','esperando',?1)",
            [crate::tempo::agora()],
        )
        .unwrap();
    assert_eq!(receber(), 0);
    assert_eq!(vezes.get(), (3, 3), "uma pendência exige conferência imediata");
    ADIANTADO.set(super::conferencia::INTERVALO + Duration::from_secs(1));
    assert_eq!(receber(), 0);
    assert_eq!(vezes.get(), (4, 4));
    assert_eq!(receber(), 0);
    assert_eq!(vezes.get(), (4, 4));
    ADIANTADO.set(Duration::ZERO);
    assert!(ma.encerrar(PRAZO));
}

#[test]
fn tro10_gerente_ve_a_ultima_medicao_sem_perder_o_aviso_do_lote() {
    let ca = temp("tro10-conhecido");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let outro = crate::troca::protocolo4::Identidade::gerar().unwrap();
    aprovar_de_mentira(&a, &ua, outro.publica(), "disp-o", "Caixa O");
    let c = &a.conn;
    let lote = "Troca suspensa. Confira o lote.";
    c.execute("INSERT INTO sync_par(dispositivo,nome,erro,sincronizado_em,relogio_ms)
               VALUES ('disp-o','Caixa O',?1,'2026-12-15T12:00:00Z',720000)
               ON CONFLICT(dispositivo) DO UPDATE SET erro=excluded.erro,sincronizado_em=excluded.sincronizado_em,relogio_ms=excluded.relogio_ms",
              [lote]).unwrap();
    let ler = || {
        let par = pares(c).unwrap().into_iter().find(|p| p.dispositivo == "disp-o").unwrap();
        let h = historico_da_troca(c, 10).unwrap().caixas.into_iter().find(|p| p.dispositivo == "disp-o").unwrap();
        assert_eq!(par.erro, h.erro);
        par.erro
    };
    for ms in [720_000_i64, -720_000] {
        c.execute("UPDATE sync_par SET relogio_ms=?1 WHERE dispositivo='disp-o'", [ms]).unwrap();
        let aviso = ler();
        assert!(aviso.starts_with(lote));
        assert!(
            aviso.contains("última troca") && aviso.contains("12 min") && aviso.contains("data e a hora"),
            "{aviso}"
        );
        assert!(!aviso.contains("adiantado") && !aviso.contains("atrasado"));
        let guardado: String =
            c.query_row("SELECT erro FROM sync_par WHERE dispositivo='disp-o'", [], |l| l.get(0)).unwrap();
        assert_eq!(guardado, lote);
    }
    c.execute("UPDATE sync_par SET relogio_ms=120000 WHERE dispositivo='disp-o'", []).unwrap();
    assert_eq!(ler(), lote);
    c.execute("UPDATE sync_par SET relogio_ms=720000,sincronizado_em=NULL WHERE dispositivo='disp-o'", []).unwrap();
    assert_eq!(ler(), lote);
}

#[test]
fn tro10_busca_sem_destino_orienta_conferir_relogios_sem_atribuir_culpa() {
    let cn = temp("tro10-sem-destino");
    let mut novo = caixa_novo(&cn);
    let (tcp, udp) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = udp.local_addr().unwrap().port();
    let anteriores = crate::portatil::PORTAS_DE_TESTE.replace(Some((tcp.local_addr().unwrap().port(), porta)));
    assert_eq!(crate::portatil::portas().1, porta, "a busca precisa de uma porta só deste teste");
    drop(udp);
    let inicio = std::time::Instant::now();
    let r = chamar(
        &mut novo,
        "p4_juntar_com_convite",
        json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "" }),
    );
    assert!(inicio.elapsed() >= Duration::from_secs(10), "a busca não chegou a ouvir na porta de teste");
    assert_eq!(r["ok"], false);
    let texto = r["erro"].as_str().unwrap();
    assert!(texto.contains("QR") && texto.contains("endereço"), "{texto}");
    assert!(texto.contains("data e a hora") && texto.contains("dois computadores"), "{texto}");
    let digitado = chamar(
        &mut novo,
        "p4_juntar_com_convite",
        json!({ "convite": "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F", "enderecos": "caixa_da_frente" }),
    );
    assert_eq!(digitado["campo"], "enderecos");
    assert_ne!(digitado["erro"], r["erro"]);
    crate::portatil::PORTAS_DE_TESTE.set(anteriores);
}

#[test]
fn tro11_busca_respeita_o_mesmo_teto_da_lista_de_ouvidos() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let caminho = temp("tro11-lista");
    let (b, _) = loja_beta_em_arquivo(&caminho, "Caixa teste");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let outro = Identidade::gerar().unwrap();
    let ip = std::net::Ipv4Addr::LOCALHOST;
    let pacotes: Vec<_> = (4200..4234)
        .map(|porta| anuncio::montar_beta(&outro, &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap())
        .collect();
    let (_, reserva) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = reserva.local_addr().unwrap().port();
    drop(reserva);
    let envio = thread::spawn(move || {
        let s = UdpSocket::bind((ip, 0)).unwrap();
        for _ in 0..3 {
            thread::sleep(Duration::from_millis(80));
            for p in &pacotes {
                s.send_to(p, (ip, porta)).unwrap();
            }
        }
    });
    let mut lotes = Vec::new();
    p4::visitar_anuncios_em(&lr.loja_id, Duration::from_millis(1100), (ip, porta), |lote| {
        lotes.push(lote.to_vec());
        lote.contains(&SocketAddr::from((ip, 4233)))
    });
    envio.join().unwrap();
    let lista = &lotes[0];
    assert_eq!(lista.len(), 32);
    assert_eq!(lista.iter().collect::<std::collections::HashSet<_>>().len(), 32);
    assert!(lotes.iter().all(|l| !l.is_empty() && l.len() <= 32));
    assert!(lotes.iter().flatten().any(|e| e.port() == 4233), "não tentou o caixa do segundo lote");
    for porta in 4200..4234 {
        assert!(lotes.iter().flatten().any(|e| e.port() == porta));
    }
}

#[test]
fn tro11_continua_ouvindo_apos_um_primeiro_destino_sem_exito() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let caminho = temp("tro11-intervalo");
    let (b, _) = loja_beta_em_arquivo(&caminho, "Caixa teste");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let ip = std::net::Ipv4Addr::LOCALHOST;
    let mensagens = [4200, 4201].map(|porta| {
        anuncio::montar_beta(&Identidade::gerar().unwrap(), &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap()
    });
    let (_, reserva) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = reserva.local_addr().unwrap().port();
    drop(reserva);
    let envio = thread::spawn(move || {
        let s = UdpSocket::bind((ip, 0)).unwrap();
        thread::sleep(Duration::from_millis(100));
        s.send_to(&mensagens[0], (ip, porta)).unwrap();
        thread::sleep(Duration::from_millis(3700));
        s.send_to(&mensagens[1], (ip, porta)).unwrap();
    });
    let inicio = std::time::Instant::now();
    let mut tentativas = Vec::new();
    p4::visitar_anuncios_em(&lr.loja_id, Duration::from_secs(12), (ip, porta), |lote| {
        tentativas.extend(lote.iter().map(|e| (e.port(), inicio.elapsed())));
        lote.iter().any(|e| e.port() == 4201)
    });
    envio.join().unwrap();
    assert_eq!(tentativas.iter().map(|t| t.0).collect::<Vec<_>>(), [4200, 4201]);
    assert!(tentativas[0].1 < Duration::from_secs(3), "{tentativas:?}");
    assert!(inicio.elapsed() < Duration::from_secs(8), "{tentativas:?}");
}

#[test]
fn tro11_primeira_tentativa_lenta_nao_perde_terceiro_lote_nem_repete_destinos() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let caminho = temp("tro11-lento");
    let (b, _) = loja_beta_em_arquivo(&caminho, "Caixa teste");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let outro = Identidade::gerar().unwrap();
    let ip = std::net::Ipv4Addr::LOCALHOST;
    let pacotes: Vec<_> = (4200..4265)
        .map(|porta| anuncio::montar_beta(&outro, &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap())
        .collect();
    let (_, reserva) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = reserva.local_addr().unwrap().port();
    drop(reserva);
    let envio = thread::spawn(move || {
        let s = UdpSocket::bind((ip, 0)).unwrap();
        thread::sleep(Duration::from_millis(100));
        for p in pacotes.iter().chain(&pacotes[..32]) {
            s.send_to(p, (ip, porta)).unwrap();
            thread::sleep(Duration::from_millis(2));
        }
    });
    let mut portas = Vec::new();
    p4::visitar_anuncios_em(&lr.loja_id, Duration::from_secs(2), (ip, porta), |lote| {
        if portas.is_empty() {
            thread::sleep(Duration::from_millis(2100));
        }
        assert!(lote.len() <= 32);
        portas.extend(lote.iter().map(SocketAddr::port));
        false
    });
    envio.join().unwrap();
    assert_eq!(portas, (4200..4265).collect::<Vec<_>>());
}

#[test]
fn tro11_entrada_real_apos_falha_e_anuncio_no_quarto_segundo() {
    use crate::troca::protocolo4::anuncio;
    let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("tro11-tardio");
    let cb = temp("tro11-chegada");
    let mut sb = caixa_novo(&cb);
    let pedido = ok(&mut sb, "p4_identidade", json!({}));
    let texto = convite_da_loja(&ca, &ua, pedido["codigoPedido"].as_str().unwrap());
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let id = p4::identidade_deste_caixa(&ca).unwrap();
    let pacote = |porta| anuncio::montar_beta(&id.identidade, &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap();
    let (tcp, udp) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = udp.local_addr().unwrap().port();
    let antiga = tcp.local_addr().unwrap().port();
    let primeiro = pacote(antiga);
    let novo = pacote(pt_a);
    drop(udp);
    let envio = thread::spawn(move || {
        let ip = std::net::Ipv4Addr::LOCALHOST;
        let s = UdpSocket::bind((ip, 0)).unwrap();
        tcp.set_nonblocking(true).unwrap();
        let mut tentou = false;
        for i in 0..45 {
            thread::sleep(Duration::from_millis(100));
            if i < 8 {
                s.send_to(&primeiro, (ip, porta)).unwrap();
            } else if i >= 37 {
                s.send_to(&novo, (ip, porta)).unwrap();
            }
            // Aceita e encerra só a conexão simulada do primeiro endereço.
            if tcp.accept().is_ok() {
                tentou = true;
            }
        }
        tentou
    });
    crate::portatil::PORTAS_DE_TESTE.set(Some((antiga, porta)));
    let r = chamar(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": "" }));
    crate::portatil::PORTAS_DE_TESTE.set(None);
    let tentou = envio.join().unwrap();
    assert!(ma.encerrar(PRAZO));
    assert!(tentou, "faltou a primeira tentativa");
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["dados"]["p4"]["aprovado"], true);
}

#[test]
fn tro11_convite_sem_endereco_busca_se_o_ultimo_caixa_ouvido_nao_responder() {
    use crate::troca::protocolo4::anuncio;
    let (ca, a, ua, mut ma, pt_a) = loja_beta_servindo("tro11-fonte");
    let cb = temp("tro11-destino");
    let mut sb = caixa_novo(&cb);
    let id_b = ok(&mut sb, "p4_identidade", json!({}));
    let texto = convite_da_loja(&ca, &ua, id_b["codigoPedido"].as_str().unwrap());
    let ip = std::net::Ipv4Addr::LOCALHOST;
    let lr = guardado::raiz(&a.conn).unwrap().unwrap();
    let id = p4::identidade_deste_caixa(&ca).unwrap();
    let pacote = |porta| anuncio::montar_beta(&id.identidade, &lr.loja_id, &lr.resumo(), porta, agora_ms()).unwrap();
    let (tcp, udp) = crate::testes_supervisao::portas_so_deste_teste();
    let porta = udp.local_addr().unwrap().port();
    let antiga = tcp.local_addr().unwrap().port();
    p4::guardar_ouvido(&cb, ip.into(), &pacote(antiga));
    drop((tcp, udp));
    let novo = pacote(pt_a);
    let (fim, terminou) = std::sync::mpsc::channel::<()>();
    let envio = thread::spawn(move || {
        let s = UdpSocket::bind((ip, 0)).unwrap();
        // No Windows a recusa da primeira porta pode demorar mais que os antigos 1,2 s
        // de anúncios. Simule o caixa ligado até a chamada devolver, inclusive na busca.
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = terminou.recv_timeout(Duration::from_millis(100)) {
            s.send_to(&novo, (ip, porta)).unwrap();
        }
    });
    crate::portatil::PORTAS_DE_TESTE.set(Some((antiga, porta)));
    let r = chamar(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": "" }));
    crate::portatil::PORTAS_DE_TESTE.set(None);
    drop(fim);
    envio.join().unwrap();
    assert!(ma.encerrar(PRAZO));
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["dados"]["p4"]["aprovado"], true);
}

#[test]
fn tro10_relogio_na_busca_do_convite_e_nos_enderecos_ouvidos() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let caminho = temp("tro10-escuta");
    let (b, _) = loja_beta_em_arquivo(&caminho, "Caixa 2");
    let lr = guardado::raiz(&b.conn).unwrap().unwrap();
    let nova = Identidade::gerar().unwrap();
    config::gravar(&b.conn, "p4_chave_publica", &hex(&nova.publica())).unwrap();
    let outro = Identidade::gerar().unwrap();
    let ip = std::net::Ipv4Addr::LOCALHOST;
    assert!(!p4::precisa_de_aprovacao(&b.conn).unwrap());
    for horas in [-1, 1, 0] {
        let pacote =
            anuncio::montar_beta(&outro, &lr.loja_id, &lr.resumo(), 4242, agora_ms() + horas * 3_600_000).unwrap();
        p4::guardar_ouvido(&caminho, ip.into(), &pacote);
        assert_eq!(p4::precisa_de_aprovacao(&b.conn).unwrap(), horas == 0);
        let (_, reserva) = crate::testes_supervisao::portas_so_deste_teste();
        let porta = reserva.local_addr().unwrap().port();
        drop(reserva);
        let envio = thread::spawn(move || {
            let s = UdpSocket::bind((ip, 0)).unwrap();
            for _ in 0..10 {
                thread::sleep(Duration::from_millis(50));
                s.send_to(&pacote, (ip, porta)).unwrap();
            }
        });
        let inicio = std::time::Instant::now();
        let lista = p4::procurar_pelos_anuncios_em(&lr.loja_id, Duration::from_millis(900), (ip, porta));
        envio.join().unwrap();
        assert!(inicio.elapsed() >= Duration::from_millis(900), "a escuta não completou o prazo");
        if horas == 0 {
            assert_eq!(lista, vec![SocketAddr::from((ip, 4242))]);
        } else {
            assert!(lista.is_empty(), "um horário deslocado não fornece endereço");
        }
    }
}

#[test]
fn tro10_horario_fora_da_janela_nao_informa_endereco_e_acerto_permite_encontrar() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let ca = temp("tro10-relogio");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let ctx = p4::contexto(&a.conn, &ca).unwrap();
    let raiz = guardado::raiz(&a.conn).unwrap().unwrap().resumo();
    let outro = Identidade::gerar().unwrap();
    aprovar_de_mentira(&a, &ua, outro.publica(), "disp-o", "Caixa O");
    let mut repeticoes = anuncio::Repeticoes::nova();
    let antes = serde_json::to_value(pares(&a.conn).unwrap()).unwrap();
    for horas in [-1, 1] {
        let pacote = anuncio::montar_beta(&outro, &ctx.loja, &raiz, 4242, agora_ms() + horas * 3_600_000).unwrap();
        assert!(p4::ler_anuncio(&a.conn, &ctx, &pacote, &mut repeticoes).is_none());
        assert_eq!(serde_json::to_value(pares(&a.conn).unwrap()).unwrap(), antes);
    }
    let certo = anuncio::montar_beta(&outro, &ctx.loja, &raiz, 4242, agora_ms()).unwrap();
    assert_eq!(
        p4::ler_anuncio(&a.conn, &ctx, &certo, &mut repeticoes),
        Some(("disp-o".to_string(), "Caixa O".to_string(), 4242))
    );
    assert!(p4::ler_anuncio(&a.conn, &ctx, &certo, &mut repeticoes).is_none());
}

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
        let corpo =
            CorpoEvento::DeixarDeSerGerente(DeixarDeSerGerente { outras: vec![], vistas: vec![], senha_operador });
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

#[test]
fn tro15_midia_indisponivel_nao_confirma_troca_nem_impede_uso_local() {
    for indicador in [false, true] {
        let ca = temp("tro15-midia");
        let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
        let pasta = ca.parent().unwrap();
        let base = cofre::caminho_identidade(pasta, &p4::modo()).unwrap();
        let anterior = config::ler(&a.conn, "p4_chave_publica").unwrap();
        let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut s, &ua);
        p4::INTERROMPER_APOS_ATIVAR.set(true);
        let r = chamar(&mut s, "p4_gerar_identidade_nova", json!({ "confirmarRetirado": true }));
        p4::INTERROMPER_APOS_ATIVAR.set(false);
        assert_eq!(r["ok"], false);
        s.cair_para_teste();
        let ativa = base.with_extension("p4.ativa");
        let geracao = std::fs::read_to_string(&ativa).unwrap();
        let nova = base.with_extension(format!("p4.g-{geracao}"));
        let alvo = if indicador { ativa } else { nova };
        let reserva = pasta.join("reserva-do-teste");
        std::fs::rename(&alvo, &reserva).unwrap();
        if indicador {
            std::fs::create_dir(&alvo).unwrap();
        }
        cofre::esquecer_identidade_do_processo(pasta, &p4::modo());
        let mut s = Servico::abrir_para_teste(&ca, false).expect("a loja deve abrir sem sincronizar");
        entrar(&mut s, &ua);
        assert!(!p4::situacao(&a.conn).unwrap().aprovado);
        assert_eq!(config::ler(&a.conn, "p4_chave_publica").unwrap(), anterior);
        assert!(!config::ler(&a.conn, "p4_troca_preparada").unwrap().unwrap().is_empty());
        s.cair_para_teste();
        if indicador {
            std::fs::rename(&alvo, pasta.join("falha-do-teste")).unwrap();
        }
        std::fs::rename(&reserva, &alvo).unwrap();
        let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut s, &ua);
        assert_ne!(config::ler(&a.conn, "p4_chave_publica").unwrap(), anterior);
        assert_eq!(config::ler(&a.conn, "p4_troca_preparada").unwrap().as_deref(), Some(""));
    }
}

#[test]
fn tro15_abertura_concilia_troca_interrompida_sem_duplicar_auditoria_ou_identidade() {
    let ca = temp("tro15-apos");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let anterior = p4::identidade_deste_caixa(&ca).unwrap().identidade.publica();
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ua);
    assert!(p4::situacao(&a.conn).unwrap().aprovado);
    p4::INTERROMPER_APOS_ATIVAR.set(true);
    let r = chamar(&mut s, "p4_gerar_identidade_nova", json!({ "confirmarRetirado": true }));
    p4::INTERROMPER_APOS_ATIVAR.set(false);
    assert_eq!(r["ok"], false);
    s.cair_para_teste();
    let nova = p4::identidade_deste_caixa(&ca).unwrap().identidade.publica();
    assert_ne!(nova, anterior);
    for _ in 0..2 {
        cofre::esquecer_identidade_do_processo(ca.parent().unwrap(), &p4::modo());
        let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
        entrar(&mut s, &ua);
        let r = ok(&mut s, "sync_ler", json!({}));
        assert_eq!(r["p4"]["aprovado"], false, "a tela conservou a aprovação anterior");
        assert_eq!(p4::identidade_deste_caixa(&ca).unwrap().identidade.publica(), nova);
        assert_eq!(config::ler(&a.conn, "p4_chave_publica").unwrap(), Some(hex(&nova)));
        let auditoria = ok(&mut s, "auditoria_listar", json!({}));
        assert_eq!(
            auditoria
                .as_array()
                .unwrap()
                .iter()
                .filter(|x| x["acao"] == "p4_identidade_nova" && x["usuario"] == "Ana")
                .count(),
            1
        );
    }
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

fn conferir_convites_vencidos(ao_abrir: bool) {
    let ca = temp("tro18");
    let (a, ua) = loja_beta_em_arquivo(&ca, "Caixa 1");
    let mut s = Servico::abrir_para_teste(&ca, false).unwrap();
    entrar(&mut s, &ua);
    let mut criar = |nome: &str| {
        let codigo = crate::troca::protocolo4::Identidade::gerar().unwrap().codigo_de_pedido_beta(nome);
        ok(&mut s, "p4_gerar_convite", json!({"codigoPedido":codigo, "nome":nome, "senha":"1234"}))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let antigo = criar("Caixa A");
    let recente = criar("Caixa B");
    let vigente = criar("Caixa C");
    drop(s);
    for (id, atraso) in [(&antigo, -2 * 86400), (&recente, -1)] {
        let data = crate::tempo::somar_segundos(&crate::tempo::agora(), atraso).unwrap();
        a.conn.execute("UPDATE p4_convite SET expira_em = ?1 WHERE id = ?2", params![data, id]).unwrap();
    }
    let estado = |id: &str| {
        a.conn
            .query_row("SELECT segredo_ativo IS NOT NULL FROM p4_convite WHERE id=?1", [id], |l| l.get::<_, bool>(0))
            .optional()
            .unwrap()
    };
    assert_eq!(estado(&antigo), Some(true));
    for _ in 0..2 {
        if ao_abrir {
            drop(Servico::abrir_para_teste(&ca, false).unwrap());
        } else {
            cofre::purgar_convites_expirados(&a.conn).unwrap();
        }
        assert_eq!(estado(&antigo), Some(false), "preservar o histórico sem o código vencido");
        assert_eq!(estado(&recente), Some(false));
        assert_eq!(estado(&vigente), Some(true));
    }
}

#[test]
fn tro18_ao_abrir_so_retirar_codigos_vencidos() {
    conferir_convites_vencidos(true);
}

#[test]
fn tro18_limpeza_preserva_o_historico_inclusive_depois_de_um_dia() {
    conferir_convites_vencidos(false);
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

#[test]
fn contas16_convite_de_computador_retirado_pede_identidade_nova() {
    let (ca, a, ana, mut m, porta) = loja_beta_servindo("contas16-retirado");
    let cb = temp("contas16-novo");
    let mut b = caixa_novo(&cb);
    let codigo = ok(&mut b, "p4_identidade", json!({}));
    let chave = p4::identidade_deste_caixa(&cb).unwrap().identidade.publica();
    aprovar_de_mentira(&a, &ana, chave, "retirado", "Outro");
    retirar_pela_tela(&ca, &ana, "retirado", "");
    let convite = convite_da_loja(&ca, &ana, codigo["codigoPedido"].as_str().unwrap());
    let d = json!({"convite":convite,"enderecos":format!("127.0.0.1:{porta}")});
    let r = chamar(&mut b, "p4_juntar_com_convite", d);
    assert!(m.encerrar(PRAZO));
    assert_eq!(r["erro"], ingresso::TEXTO_CHAVE_RETIRADA, "{r}");
}

#[test]
fn contas16_convite_do_gerente_que_chegou_a_32_so_explicado_com_prova() {
    let (ca, a, ana, mut m, porta) = loja_beta_servindo("contas16-teto");
    let cb = temp("contas16-convidado");
    let mut b = caixa_novo(&cb);
    let codigo = ok(&mut b, "p4_identidade", json!({}));
    let convite = convite_da_loja(&ca, &ana, codigo["codigoPedido"].as_str().unwrap());
    for n in 1..=31 {
        aprovar_de_mentira(&a, &ana, [n; 32], &format!("caixa-{n}"), "Outro");
    }
    let tentar = |b: &mut Servico, texto: &str| {
        chamar(b, "p4_juntar_com_convite", json!({"convite":texto,"enderecos":format!("127.0.0.1:{porta}")}))
    };
    let sem = tentar(&mut b, "AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-F");
    assert_eq!(sem["ok"], false);
    assert!(!sem["erro"].to_string().contains("32 computadores"), "{sem}");
    let r = tentar(&mut b, &convite);
    assert!(m.encerrar(PRAZO));
    assert_eq!(r["erro"], ingresso::TEXTO_TETO_AO_ATENDER, "{r}");
}

#[test]
fn contas16_todos_os_tipos_criados_tem_regra() {
    use std::collections::BTreeSet;
    use RegraDoAviso::*;
    let esperados = [
        ("registro", Cadastro),
        ("resumo", Resumo),
        ("contagem_concorrente", Acao("ajustar_estoque")),
        ("orcamento", Pagamento),
        ("trabalho_conclusao", Pagamento),
        ("nota", Pagamento),
        ("lancamento", Pagamento),
        ("estorno_repetido", Pagamento),
        ("desfazer_repetido", Pagamento),
        ("cancelamento_repetido", Pagamento),
        ("pago_a_mais", Pagamento),
        ("vale_a_mais", Pagamento),
        ("devolvido_a_mais", Pagamento),
        ("devolucao_de_novo", Pagamento),
        ("credito_fornecedor_a_mais", Pagamento),
        ("repasse_sem_cheque", Pagamento),
        ("deposito_repetido", Pagamento),
        ("estorno_pagamento_repetido", Pagamento),
        ("comissao_sobreposta", Pagamento),
        ("ordem_a_mais", Pagamento),
    ];
    // Nos dois INSERTs com tipo variável, a origem são as listas dos detectores.
    let mut criados: BTreeSet<String> =
        CONTAS_A_MAIS.iter().map(|x| x.1.to_owned()).chain(FEITAS_DE_NOVO.iter().map(|x| x.2.to_owned())).collect();
    let mut variaveis = 0;
    let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/troca/sync");
    for arquivo in std::fs::read_dir(pasta).unwrap() {
        let caminho = arquivo.unwrap().path();
        if !caminho.extension().is_some_and(|x| x == "rs")
            || caminho.file_stem().unwrap().to_string_lossy().starts_with("testes")
        {
            continue;
        }
        let fonte = std::fs::read_to_string(&caminho).unwrap();
        for sql in fonte.split("INSERT INTO sync_conflito").skip(1) {
            let (colunas, valores) = sql.split_once(')').unwrap();
            let indice =
                colunas.trim_start().trim_start_matches('(').split(',').position(|c| c.trim() == "tipo").unwrap();
            let tipo =
                valores.split(',').nth(indice).unwrap().trim().split([' ', '\n', ')', '"', '\\']).next().unwrap();
            if tipo == "?5" {
                variaveis += 1;
            } else {
                assert!(tipo.starts_with('\''), "Confira o tipo em {caminho:?}: {tipo}");
                criados.insert(tipo.trim_matches('\'').to_owned());
            }
        }
    }
    assert_eq!(variaveis, 2, "Confira a origem dos tipos variáveis");
    assert_eq!(criados, esperados.iter().map(|x| x.0.to_owned()).collect());
    for (tipo, regra) in esperados {
        assert_eq!(regra_do_aviso("produto", tipo), regra, "{tipo}");
    }
    // Toda tabela que viaja: o que não é cadastro do caixa pede o gerente, também a que for criada depois.
    let do_caixa =
        "produto produto_aplicacao produto_equivalente produto_fornecedor produto_codigo_antigo produto_gtin \
                    faixa_codigo unidade pessoa pessoa_veiculo vocabulario_uso vocabulario_esquecido \
                    usuario_preferencia trabalho trabalho_linhagem";
    let do_caixa: BTreeSet<&str> = do_caixa.split_whitespace().collect();
    // Estas têm a permissão delas: o `registro` confere campo por campo, e o `resumo`, a da tela onde se mudam.
    let com_permissao = [
        ("produto_preco", "precos"),
        ("tabela_preco", "precos"),
        ("categoria", "financeiro"),
        ("conta_loja", "financeiro"),
        ("regra_st", "configuracoes"),
        ("config", "configuracoes"),
    ];
    for tabela in TABELAS.iter().copied().chain(["tabela_nova"]) {
        let (registro, resumo) = match com_permissao.iter().find(|(t, _)| *t == tabela) {
            Some((_, acao)) => (Cadastro, Acao(acao)),
            None if do_caixa.contains(tabela) => (Cadastro, Resumo),
            None if tabela == "meta" => (Acao("resultados"), Acao("resultados")),
            None => (Pagamento, Pagamento),
        };
        assert_eq!(regra_do_aviso(tabela, "registro"), registro, "{tabela}");
        assert_eq!(regra_do_aviso(tabela, "resumo"), resumo, "{tabela}");
    }
    assert_eq!(regra_do_aviso("meta", "trabalho_conclusao"), Acao("resultados"));
    for tipo in ["registro", "resumo"] {
        assert_eq!(regra_do_aviso("pagamento", tipo), Pagamento);
    }
    assert_eq!(regra_do_aviso("pessoa", "novo"), Desconhecido);
}
