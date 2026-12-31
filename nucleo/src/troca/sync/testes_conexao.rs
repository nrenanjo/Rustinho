//! A conexão entre caixas que não terminava (23/12): os casos em que um caixa de verdade ficava sem resposta, montados
//! sem depender de sorte nem da carga da máquina.

use super::apoio_beta::*;
use super::conferencia::ganchos_de_teste::{incompletas, ADIANTADO, CALCULADOS, DEMORA};
use super::*;
use crate::banco::Banco;
use crate::teste_rede::porta_livre;
use crate::Servico;
use std::io::{Read, Write};

/// A loja servindo e o caixa B dela, em dia um com o outro. O caixa B fica sem motor (só o teste puxa por ele), e o
/// relógio desta linha de execução passa a 20 minutos depois da montagem: nenhuma conferência feita nela conta.
fn loja_e_caixa_b(nome: &str) -> (PathBuf, Banco, String, Motor, u16, PathBuf, Banco) {
    ADIANTADO.set(Duration::ZERO);
    let (ca, a, u, ma, pa) = loja_beta_servindo(&format!("{nome}-a"));
    let cb = temp(&format!("{nome}-b"));
    let b = aprovar_sem_rede(&a, &u, &cb, "Caixa B");
    let (mut mb, pb) = motor(&cb);
    for _ in 0..2 {
        puxar(&cb, &format!("127.0.0.1:{pa}"), pb).unwrap();
        puxar(&ca, &format!("127.0.0.1:{pb}"), pa).unwrap();
    }
    assert!(mb.encerrar(Duration::from_secs(20)));
    // O caminho está funcionando, como a volta da troca anota (o motor do B, ao parar, pode ter anotado uma falha nele).
    caminho_do_a(&b, &a, &format!("127.0.0.1:{pa}"), 0, 1);
    ADIANTADO.set(Duration::from_secs(20 * 60));
    let antes = CALCULADOS.get();
    puxar(&cb, &format!("127.0.0.1:{pa}"), 0).unwrap();
    assert_eq!(CALCULADOS.get(), antes, "sem troca há 20 minutos, a primeira vai sem o resumo");
    (ca, a, u, ma, pa, cb, b)
}

/// Um endereço do caixa A, como o caixa B o conhece: quantas falhas seguidas, e se já funcionou.
fn caminho_do_a(b: &Banco, a: &Banco, endereco: &str, falhas: i64, ultimo_ok_ms: i64) {
    b.conn
        .execute(
            "INSERT INTO sync_endereco (endereco, dispositivo, falhas, ultimo_ok_ms) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (endereco) DO UPDATE SET dispositivo = ?2, falhas = ?3, ultimo_ok_ms = ?4",
            params![endereco, a.dispositivo, falhas, ultimo_ok_ms],
        )
        .unwrap();
}

/// Espera acontecer (e não passar o tempo): o prazo é só para o teste não ficar parado para sempre.
fn esperar(o_que: &str, aconteceu: impl Fn() -> bool) {
    let t = Instant::now();
    while !aconteceu() {
        assert!(t.elapsed() < Duration::from_secs(60), "não aconteceu: {o_que}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// Tudo o que foi escrito nesta conexão já está do outro lado?
#[cfg(target_os = "linux")]
fn mandou_tudo(s: &TcpStream) -> bool {
    let mut falta: libc::c_int = 0;
    let fd = std::os::fd::AsRawFd::as_raw_fd(s);
    // SAFETY: `fd` é desta conexão, aberta, e a chamada só escreve o número em `falta`.
    let r = unsafe { libc::ioctl(fd, libc::TIOCOUTQ, &mut falta) };
    r == 0 && falta == 0
}
#[cfg(not(target_os = "linux"))]
fn mandou_tudo(_: &TcpStream) -> bool {
    thread::sleep(Duration::from_millis(50));
    true
}

/// Três caixas do mesmo endereço (atrás do mesmo roteador) chegam juntos, já com o pedido mandado, enquanto o servidor
/// está na conferência do banco: nenhum é derrubado, porque há duas vagas livres e dois lugares na fila.
#[test]
fn tres_juntos_do_mesmo_endereco_sao_atendidos() {
    use super::motor::ganchos_de_teste::{chegaram, parado, SEGURADOS};
    let (ca, _a, _u, mut m, pt) = loja_beta_servindo("juntos");
    let antes = chegaram(&ca);
    SEGURADOS.lock().unwrap().push(ca.clone());
    esperar("o servidor parar antes de aceitar", || parado(&ca));
    let mut tres: Vec<TcpStream> = (0..3)
        .map(|_| {
            let mut s = TcpStream::connect(("127.0.0.1", pt)).unwrap();
            // O começo de um pedido seguro (o resto não chega: quem desliga logo é só o limite).
            s.write_all(&[0x16, 3, 1, 0, 200]).unwrap();
            s.set_read_timeout(Some(Duration::from_millis(30))).unwrap();
            s
        })
        .collect();
    esperar("os três pedidos chegarem ao computador dele", || tres.iter().all(mandou_tudo));
    SEGURADOS.lock().unwrap().retain(|c| *c != ca);
    esperar("o servidor decidir o destino dos três", || chegaram(&ca) - antes >= 3);
    let derrubados = tres
        .iter_mut()
        .map(|s| s.read(&mut [0u8; 1]))
        .filter(|r| {
            !matches!(r, Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut))
        })
        .count();
    drop(tres);
    assert!(m.encerrar(Duration::from_secs(20)));
    assert_eq!(derrubados, 0, "derrubado com vaga livre");
}

/// A conferência do banco demora mais que o intervalo dela (300 ms; um computador lento): entre uma e outra, o servidor
/// atende todos os que chegaram, e não um só. Trinta conexões caladas, cada uma do seu endereço, já à espera quando o
/// servidor volta, caem juntas no prazo do pedido; aceitas uma por conferência, a última levaria mais de 10 s.
#[test]
fn a_conferencia_lenta_do_banco_nao_deixa_um_so_entrar_por_vez() {
    let (ca, _a, _u, mut m, pt) = loja_beta_servindo("banco-lento");
    let lentos = &super::motor::ganchos_de_teste::LENTOS;
    let segurados = &super::motor::ganchos_de_teste::SEGURADOS;
    lentos.lock().unwrap().push((ca.clone(), Duration::from_millis(300)));
    segurados.lock().unwrap().push(ca.clone());
    thread::sleep(Duration::from_millis(700)); // o servidor chega à espera (uma conferência lenta e a volta dele)
    let caladas: Vec<TcpStream> = (0..30)
        .map(|n| {
            let saida = Saida { ip: std::net::Ipv4Addr::new(127, 0, 0, 100 + n), nome: None };
            let (s, _) =
                rede_local::conectar(([127, 0, 0, 1], pt).into(), Some(&saida), Duration::from_secs(5)).unwrap();
            s.set_nonblocking(false).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
            s
        })
        .collect();
    let t = Instant::now();
    segurados.lock().unwrap().retain(|c| *c != ca);
    for mut s in caladas {
        assert!(!matches!(s.read(&mut [0u8; 1]), Ok(n) if n > 0), "o servidor não fala antes do pedido");
    }
    let levou = t.elapsed();
    lentos.lock().unwrap().retain(|(c, _)| *c != ca);
    assert!(m.encerrar(Duration::from_secs(20)));
    assert!(levou < Duration::from_secs(8), "{levou:?}");
}

/// O preparo do pedido (o resumo das tabelas de uma loja grande, num computador lento) demora mais que o prazo que o
/// outro caixa dá para o pedido chegar: a troca funciona, porque a conexão só abre com o pedido pronto.
#[test]
fn o_preparo_demorado_do_pedido_nao_derruba_a_conexao() {
    let (_ca, _a, _u, mut ma, pa, cb, b) = loja_e_caixa_b("preparo");
    config::gravar(&b.conn, "sync_resumo_teste", "sempre").unwrap();
    DEMORA.set(PRAZO_DO_PEDIDO + Duration::from_millis(700));
    let r = puxar(&cb, &format!("127.0.0.1:{pa}"), 0);
    let demorou = DEMORA.take().is_zero();
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert!(demorou, "a puxada não levou o resumo: o teste não provou nada");
    assert!(r.is_ok(), "{r:?}");
}

/// A conferência entre caixas só conta como feita quando os dois resumos foram comparados. A que falha volta em 2
/// minutos (e não a cada volta da troca), e a troca segue sem ela enquanto isso. Pelo caminho de verdade.
#[test]
fn a_conferencia_que_falhou_volta_espacada_ate_se_completar() {
    let (ca, a, _u, mut ma, pa, cb, _b) = loja_e_caixa_b("conferencia");
    let url = format!("127.0.0.1:{pa}");
    conferencia::ganchos_de_teste::INICIO_FIXO.set(Some(Instant::now()));
    let passar = |t: Duration| ADIANTADO.set(ADIANTADO.get() + t);
    let puxadas = |espera: Duration| {
        passar(espera);
        let antes = CALCULADOS.get();
        let r = puxar(&cb, &url, 0);
        (r.is_ok(), CALCULADOS.get() - antes)
    };
    let segundos = Duration::from_secs;
    // A troca acabou de funcionar (na montagem): a seguinte leva o resumo, e a conferência se completa.
    assert_eq!(puxadas(segundos(8)), (true, 1), "a primeira conferência");
    assert_eq!(incompletas(&cb, &a.dispositivo), (0, ""), "completa");
    assert_eq!(puxadas(segundos(8)), (true, 0), "feita há pouco: não repete");
    for _ in 0..2 {
        assert_eq!(puxadas(segundos(5 * 60 - 10)), (true, 0), "antes dos 10 minutos: não repete");
    }
    // Aos 10 minutos ela vai de novo, mas o outro caixa caiu.
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert_eq!(puxadas(segundos(20)), (false, 1), "a troca caiu no meio da conferência");
    assert_eq!(incompletas(&cb, &a.dispositivo), (1, conferencia::A_TROCA_NAO_TERMINOU), "não conta como feita");
    assert_eq!(puxadas(segundos(8)), (false, 0), "com ela falhada, o resumo não é recalculado a cada volta");
    let mut ma = Motor::iniciar(ca.clone(), pa, 0);
    ma.portas(Duration::from_secs(20)).expect("a mesma porta de novo");
    assert_eq!(puxadas(segundos(8)), (true, 0), "a troca volta logo, sem esperar a conferência");
    assert_eq!(puxadas(segundos(103)), (true, 0), "119 segundos depois da falha, ainda não deu 2 minutos");
    assert_eq!(puxadas(segundos(1)), (true, 1), "2 minutos depois da falha, tenta de novo");
    assert_eq!(incompletas(&cb, &a.dispositivo), (0, ""), "e se completa");
    // Com o outro caixa desligado há 10 minutos, o resumo não é calculado à toa.
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert_eq!(puxadas(segundos(10 * 60)), (false, 0), "o outro caixa está desligado");
    conferencia::ganchos_de_teste::INICIO_FIXO.set(None);
}

/// O outro caixa tem dois endereços, e um deles recusa a conexão (o do cabo que saiu, por exemplo). A troca tenta esse
/// primeiro e depois o que funciona: a vez da conferência não se perde no que não responde, e ela se completa pelo outro.
/// Vale para o que já falhou e para o que nunca funcionou.
#[test]
fn o_endereco_que_nao_responde_nao_gasta_a_vez_da_conferencia() {
    for falhas in [1, 0] {
        let (_ca, a, _u, mut ma, pa, cb, b) = loja_e_caixa_b(&format!("dois-enderecos-{falhas}"));
        let (bom, morto) = (format!("127.0.0.1:{pa}"), format!("127.0.0.1:{}", porta_livre()));
        caminho_do_a(&b, &a, &morto, falhas, 0);
        ADIANTADO.set(ADIANTADO.get() + Duration::from_secs(8));
        let puxada = |endereco: &str| {
            let antes = CALCULADOS.get();
            (puxar(&cb, endereco, 0).is_ok(), CALCULADOS.get() - antes)
        };
        assert_eq!(puxada(&morto), (false, 0), "falhas: {falhas}: o resumo não é calculado para quem não responde");
        assert_eq!(puxada(&bom), (true, 1), "falhas: {falhas}: a vez da conferência ficou para o que funciona");
        assert_eq!(incompletas(&cb, &a.dispositivo), (0, ""), "falhas: {falhas}: e ela se completou");
        assert!(ma.encerrar(Duration::from_secs(20)));
    }
}

/// O outro caixa respondeu, mas os dois não estavam em dia (há uma alteração daqui que ele ainda não recebeu): nada foi
/// comparado, e a conferência não conta como feita.
#[test]
fn a_conferencia_sem_os_dois_em_dia_nao_conta_como_feita() {
    let (_ca, a, u, mut ma, pa, cb, b) = loja_e_caixa_b("em-dia");
    cliente(&b, &u, "Só no caixa B");
    let antes = CALCULADOS.get();
    puxar(&cb, &format!("127.0.0.1:{pa}"), 0).unwrap();
    assert!(ma.encerrar(Duration::from_secs(20)));
    assert_eq!(CALCULADOS.get() - antes, 1, "a puxada não levou o resumo: o teste não provou nada");
    let (quantas, motivo) = incompletas(&cb, &a.dispositivo);
    assert!(quantas > 0, "nada foi comparado: não conta como feita");
    assert_eq!(motivo, conferencia::AINDA_DIFERENTES);
}

/// Sem conferência completa por mais de 2 horas, com a troca funcionando, o registro técnico conta, com o motivo e uma
/// linha só; quando ela se completa, para. E a espera entre as tentativas cresce até os 10 minutos.
#[test]
fn a_conferencia_que_nunca_se_completa_vai_ao_registro() {
    let (banco, outro) = (PathBuf::from("/conferencia/que/nao/existe.db"), crate::tempo::novo_id());
    let minutos = |m: u64| Duration::from_secs(m * 60);
    let linhas = || -> Vec<String> {
        crate::registro::textos_anotados_de_teste().into_iter().filter(|t| t.contains(&outro)).collect()
    };
    let t0 = Instant::now();
    let mut tentativas = Vec::new();
    for m in 0..=125 {
        let agora = t0 + minutos(m);
        conferencia::trocou(&banco, &outro, agora);
        if conferencia::esta_na_hora(&banco, &outro, agora) {
            conferencia::comecou(&banco, &outro, agora);
            conferencia::nao_completou(&banco, &outro, conferencia::SEM_RESUMO_DELE);
            tentativas.push(m);
        }
        assert!(m >= 120 || linhas().is_empty(), "cedo demais, aos {m} minutos: {:?}", linhas());
    }
    assert_eq!(tentativas[..6], [0, 2, 6, 14, 24, 34], "a espera dobra até os 10 minutos");
    let l = linhas();
    assert_eq!(l.len(), 1, "{l:?}");
    assert!(l[0].contains(conferencia::SEM_RESUMO_DELE), "{l:?}");
    assert_eq!(crate::registro::ler_teste_contagem(&l[0]), 1, "uma linha enquanto o motivo é o mesmo");
    // Completa: a próxima, 10 minutos depois, falha uma vez e não vira linha.
    conferencia::completou(&banco, &outro, t0 + minutos(126));
    conferencia::trocou(&banco, &outro, t0 + minutos(136));
    assert!(conferencia::esta_na_hora(&banco, &outro, t0 + minutos(136)));
    conferencia::comecou(&banco, &outro, t0 + minutos(136));
    conferencia::trocou(&banco, &outro, t0 + minutos(138));
    conferencia::comecou(&banco, &outro, t0 + minutos(138));
    assert_eq!(linhas().len(), 1, "{:?}", linhas());
}

/// O fio de quem pede, sem rede: guarda a resposta.
struct FioDeTeste(Option<Value>);

impl Fio for FioDeTeste {
    fn enviar(&mut self, v: &Value) -> Resultado<()> {
        self.0 = Some(v.clone());
        Ok(())
    }
    fn receber(&mut self, _: usize, _: Duration, _: Option<&AtomicBool>) -> Resultado<Value> {
        unreachable!("o pedido já chegou")
    }
    fn origem(&self) -> Option<SocketAddr> {
        Some(([127, 0, 0, 7], 4242).into())
    }
}

/// O banco do servidor ocupado por uma gravação longa: quem pediu não é anotado agora, mas recebe a resposta. O caixa
/// retirado da loja continua recusado, sem receber nada, com o banco ocupado ou livre. E um banco com outro problema
/// (que não seja estar ocupado) continua parando o atendimento.
#[test]
fn o_banco_ocupado_nao_derruba_a_resposta_nem_abre_para_o_retirado() {
    let c = temp("ocupado");
    let (b, u) = loja_beta_em_arquivo(&c, "Caixa 1");
    cliente(&b, &u, "Ana Souza");
    aprovar_de_mentira(&b, &u, [7; 32], "disp-fica", "Fica");
    aprovar_de_mentira(&b, &u, [8; 32], "disp-sai", "Sai");
    let mut s = Servico::abrir_para_teste(&c, false).unwrap();
    entrar(&mut s, &u);
    ok(&mut s, "caixa_retirar", json!({ "dispositivo": "disp-sai", "motivo": "saiu da loja", "senha": "1234" }));
    drop(s);
    let mut conn = abrir_conexao(&c).unwrap();
    conn.busy_timeout(Duration::from_millis(50)).unwrap(); // (no programa, 10 s)
    let a = ajustes(&conn).unwrap();
    geracao(&conn).unwrap(); // (gravada uma vez, na primeira troca da vida do banco)
    let mut pedir = |quem: &str, esquema: i64| {
        let mut fio = FioDeTeste(None);
        let pedido = json!({ "tipo": "puxar", "protocolo": PROTOCOLO, "dispositivo": quem, "nome": "Caixa", "porta": 1,
                             "desde": 0, "esquema": esquema, "recursos": RECURSOS });
        servidor::atender_pedido(&mut conn, &a, &mut fio, pedido).map(|_| fio.0.expect("sem resposta"))
    };
    let conhecido = |quem: &str| -> bool {
        b.conn.query_row("SELECT EXISTS (SELECT 1 FROM sync_par WHERE dispositivo = ?1)", [quem], |l| l.get(0)).unwrap()
    };
    let daqui = estrutura::versao_da_estrutura() as i64;
    for ocupado in [true, false] {
        if ocupado {
            b.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        }
        let r = pedir("disp-fica", daqui).unwrap_or_else(|e| panic!("sem resposta (ocupado: {ocupado}): {e}"));
        assert!(r["alteracoes"].as_array().is_some_and(|l| !l.is_empty()), "{r}");
        let r = pedir("disp-fica", daqui - 1).unwrap_or_else(|e| panic!("sem a recusa (ocupado: {ocupado}): {e}"));
        assert!(r["recusado"].is_string() && r["alteracoes"].is_null(), "de outra estrutura: {r}");
        let r = pedir("disp-sai", daqui).unwrap();
        assert_eq!(r["recusado"], servidor::TEXTO_RETIRADO_LA, "ocupado: {ocupado}: {r}");
        assert!(r["alteracoes"].is_null(), "o retirado não recebe nada: {r}");
        if ocupado {
            b.conn.execute_batch("ROLLBACK").unwrap();
        }
        assert_eq!(conhecido("disp-fica"), !ocupado, "anotado só com o banco livre");
    }
    b.conn.execute_batch("ALTER TABLE sync_endereco RENAME TO outra").unwrap();
    let r = pedir("disp-fica", daqui);
    assert!(matches!(r, Err(Erro::Banco(_))), "outro defeito do banco continua parando: {r:?}");
}
