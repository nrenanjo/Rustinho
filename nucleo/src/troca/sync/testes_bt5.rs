//! BT5. Os dados e o registro precisam viajar com o IP indisponível.
//! A loja não distribui mais códigos. A resposta à solicitação é a mesma da rede.
use super::*;
use crate::troca::protocolo4::{guardado, hex};

const SEM_IP: &str = "127.0.0.1:0";

fn pelo_radio<T>(
    l: &Loja,
    sistemas: [Sistema; 2],
    usar: impl FnOnce(&dyn Fn() -> Resultado<Box<dyn Fluxo>>) -> Resultado<T>,
) -> Resultado<T> {
    let atendimentos = std::cell::RefCell::new(Vec::new());
    let resultado = usar(&|| {
        let (a, b) = radios(sistemas);
        let ca = l.ca.clone();
        atendimentos.borrow_mut().push(thread::spawn(move || atender_bluetooth(&ca, a, &AtomicBool::new(false))));
        Ok(b)
    });
    let atendimentos = atendimentos.into_inner();
    assert!(!atendimentos.is_empty(), "a troca deve usar o rádio");
    for atendimento in atendimentos {
        let r = atendimento.join().unwrap();
        if resultado.is_ok() {
            r.unwrap();
        }
    }
    resultado
}

fn puxar_sem_ip(l: &Loja, sistemas: [Sistema; 2], dono: &str) -> Resultado<Puxada> {
    pelo_radio(l, sistemas, |abrir| cliente::puxar_por_bluetooth(&l.cb, dono, None, abrir))
}

fn faixa_sem_ip(l: &Loja) -> Resultado<usize> {
    let mut conn = abrir_conexao(&l.cb)?;
    let ctx = p4::contexto(&conn, &l.cb);
    pelo_radio(l, [Sistema::Linux; 2], |abrir| {
        let rota = Rota::bluetooth(&l.cb, &l.a.dispositivo, abrir);
        cliente::pedir_faixa_pela_rota(&mut conn, &rota, ctx.as_ref(), &l.a.dispositivo)
    })
}

fn sem_endereco_falso(l: &Loja) {
    for caixa in [&l.a, &l.b] {
        let n: i64 = caixa.conn.query_row("SELECT COUNT(*) FROM sync_endereco", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 0);
    }
}

#[test]
fn puxada_real_em_lotes_por_caixa_sem_ip() {
    for sistemas in [[Sistema::Linux; 2], [Sistema::Windows; 2], [Sistema::Linux, Sistema::Windows]] {
        let l = Loja::nova();
        config::gravar(&l.a.conn, "sync_lote_teste", "3").unwrap();
        let nome = "Cliente fictício BT5";
        cliente(&l.a, &l.ana, nome);
        assert!(!tem_cliente(&l.b, nome));
        assert!(cliente::puxar_por(&l.cb, SEM_IP, 0, None, None).is_err());
        let resultado = puxar_sem_ip(&l, sistemas, &l.a.dispositivo).expect("puxar sem rede IP");
        assert_eq!(resultado.dispositivo, l.a.dispositivo);
        assert!(resultado.total > 3);
        assert!(resultado.confirmacao.local.is_none());
        assert!(tem_cliente(&l.b, nome));
        assert!(cliente::completo_antes(&l.b.conn, &l.a.dispositivo).unwrap());
        let (cursor, marca, geracao, endereco): (i64, String, String, String) =
            l.b.conn
                .query_row(
                    "SELECT cursor,marca,geracao,endereco FROM sync_par WHERE dispositivo=?1",
                    [&l.a.dispositivo],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .unwrap();
        assert_eq!(cursor, seq_maxima(&l.a.conn).unwrap());
        let id: String = l.a.conn.query_row("SELECT id FROM alteracao WHERE seq=?1", [cursor], |r| r.get(0)).unwrap();
        assert_eq!(marca, id);
        assert!(!geracao.is_empty());
        assert!(endereco.is_empty());
        assert!(!crate::faixas::precisa(&l.b.conn).unwrap());
        assert!(crate::faixas::faixas(&l.b.conn).unwrap().is_empty());
        sem_endereco_falso(&l);
    }
}

#[test]
fn registro_aplica_aprovacao_de_terceiro_sem_ip() {
    let l = Loja::nova();
    let c = aprovar_sem_rede(&l.a, &l.ana, &temp("bt5-c"), "Caixa C");
    let ctx = p4::contexto_ou_motivo(&l.b.conn, &l.cb).unwrap();
    assert!(ctx.chave_de(&l.b.conn, &c.dispositivo).unwrap().is_none());
    puxar_sem_ip(&l, [Sistema::Windows, Sistema::Linux], "").expect("puxar o registro");
    assert!(ctx.chave_de(&l.b.conn, &c.dispositivo).unwrap().is_some());
    let esperado = hex(&guardado::resumo_do_registro(&l.a.conn).unwrap());
    assert_eq!(config::ler(&l.b.conn, &viagem::chave_visto(&l.a.dispositivo)).unwrap(), Some(esperado));
    sem_endereco_falso(&l);
}

#[test]
fn faixa_mesma_recusa_da_rede_sem_distribuidor() {
    let l = Loja::nova();
    assert!(!crate::faixas::precisa(&l.b.conn).unwrap());
    let e = faixa_sem_ip(&l).unwrap_err().to_string();
    assert!(e.contains("não distribui"), "{e}");
    assert!(crate::faixas::faixas(&l.a.conn).unwrap().is_empty());
    assert!(crate::faixas::faixas(&l.b.conn).unwrap().is_empty());
    sem_endereco_falso(&l);
}

#[test]
fn outro_dispositivo_nao_recebe_o_lote_destinado_ao_par() {
    let l = Loja::nova();
    let nome = "Cliente fictício BT5";
    cliente(&l.a, &l.ana, nome);
    assert!(puxar_sem_ip(&l, [Sistema::Linux; 2], "outro").is_err());
    assert!(!tem_cliente(&l.b, nome));
    assert_eq!(l.b.conn.query_row("SELECT COUNT(*) FROM sync_par", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn preserva_endereco_ip_e_cursor_da_troca_anterior() {
    let l = Loja::nova();
    let endereco = "192.0.2.10:47810";
    registrar_par(&l.b.conn, &l.a.dispositivo, "Caixa A", endereco).unwrap();
    let sistemas = [Sistema::Linux, Sistema::Windows];
    puxar_sem_ip(&l, sistemas, "").expect("primeiro lote");
    let nome = "Cliente novo BT5";
    cliente(&l.a, &l.ana, nome);
    let resultado = puxar_sem_ip(&l, sistemas, &l.a.dispositivo).expect("atualizar o lote");
    assert!(resultado.total > 0 && tem_cliente(&l.b, nome));
    let reservado: String =
        l.b.conn
            .query_row("SELECT endereco FROM sync_par WHERE dispositivo=?1", [&l.a.dispositivo], |r| r.get(0))
            .unwrap();
    assert_eq!(reservado, endereco);
    assert_eq!(caminhos::dono_do_endereco(&l.b.conn, endereco).unwrap(), Some(l.a.dispositivo));
    assert_eq!(l.b.conn.query_row("SELECT COUNT(*) FROM sync_endereco", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}
