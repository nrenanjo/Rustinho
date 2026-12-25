//! BT2a: o adaptador Bluetooth do Linux contra um BlueZ simulado, sem rádio.
//!
//! O simulado segue o BlueZ 5.88 e o RFCOMM do Linux no que muda o resultado:
//! papéis, autorização, canal, descritor sem bloqueio, aparelho já ligado e queda
//! da ligação informada como erro. Os prazos são contados em passos.
#![cfg(target_os = "linux")]

mod bancada {
    mod bluez;
    pub(crate) use bluez::*;
}

use bancada::Erro::*;
use bancada::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const UUID: &str = "930c9a70-0498-407b-9521-ff88bbf88ab9";
const A: &str = "/org/bluez/hci0/dev_00_11_22_33_44_AA";
const B: &str = "/org/bluez/hci0/dev_00_11_22_33_44_BB";
const C: &str = "/org/bluez/hci0/dev_00_11_22_33_44_CC";
const PAREADOS: [&str; 3] = [A, B, C];
const LIM: Duration = Duration::from_secs(2);
const CURTO: Duration = Duration::from_millis(100);
const PASSO: Duration = Duration::from_millis(2);
// Poucos passos entre o sinal, ou o prazo, e a volta de quem esperava.
const FOLGA: Duration = Duration::from_millis(20);
static SEGUIR: AtomicBool = AtomicBool::new(false);

/// Cada consulta anda um passo. A carga da máquina não muda a contagem.
fn passos() -> Relogio {
    let (inicio, n) = (Instant::now(), AtomicU32::new(0));
    Arc::new(move || inicio + PASSO * n.fetch_add(1, Ordering::Relaxed))
}

struct Par(UnixStream, PathBuf, Option<OwnedFd>);

const AMB: &str = "BT2_AMBIENTE socketpair ou /proc";

fn com_copia() -> (OwnedFd, Par) {
    let (fd, mut p) = par();
    p.2 = Some(fd.try_clone().expect(AMB));
    (fd, p)
}

fn par() -> (OwnedFd, Par) {
    let (s, t) = UnixStream::pair().expect(AMB);
    t.set_read_timeout(Some(LIM)).expect(AMB);
    t.set_write_timeout(Some(LIM)).expect(AMB);
    // Como o BlueZ, que abre o canal sem bloqueio.
    s.set_nonblocking(true).expect(AMB);
    let nome = fs::read_link(format!("/proc/self/fd/{}", s.as_raw_fd())).expect(AMB);
    let id = nome.to_str().expect(AMB).strip_prefix("socket:[").and_then(|i| i.strip_suffix(']'));
    assert!(id.and_then(|i| i.parse::<u64>().ok()).is_some(), "{AMB}");
    (s.into(), Par(t, nome, None))
}

fn fechado(mut par: Par, c: &str) {
    match par.0.read(&mut [0]) {
        Ok(0) => (),
        Ok(_) => panic!("{c} DADOS"),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => panic!("{c} SEM_EOF"),
        Err(e) => panic!("{AMB} {e}"),
    }
    if let Some(copia) = par.2.take() {
        let caminho = format!("/proc/self/fd/{}", copia.as_raw_fd());
        assert_eq!(fs::read_link(caminho).expect(AMB), par.1, "{AMB}");
        drop(copia);
    }
    sumiu(&par.1, c);
}

/// Ainda existe, neste processo, um descritor para este socket?
fn vivo(id: &Path) -> bool {
    let mut vivo = false;
    for item in fs::read_dir("/proc/self/fd").expect(AMB) {
        match fs::read_link(item.expect(AMB).path()) {
            Ok(nome) => vivo |= nome == id,
            Err(e) if e.kind() == ErrorKind::NotFound => (),
            Err(e) => panic!("{AMB} {e}"),
        }
    }
    vivo
}

fn sumiu(id: &Path, c: &str) {
    for _ in 0..200 {
        if !vivo(id) {
            return;
        }
        thread::yield_now();
    }
    panic!("{c} FD_VIVO");
}

fn duplex(f: &mut Fluxo, p: &mut Par, c: &str) {
    let mut b = [0; 2];
    p.0.write_all(b"ab").expect(c);
    f.read_exact(&mut b).expect(c);
    assert_eq!(&b, b"ab", "{c}");
    f.write_all(b"cd").expect(c);
    p.0.read_exact(&mut b).expect(c);
    assert_eq!(&b, b"cd", "{c}");
}

/// O que mais acontece enquanto o serviço atende a chamada, antes da resposta.
type Gancho = RefCell<Option<Box<dyn FnOnce(&Sim)>>>;

struct Sim {
    c: &'static str,
    dono: bool,
    registros: RefCell<Vec<(String, String, Opcoes)>>,
    perfil: RefCell<Option<Perfil>>,
    cancelou: Cell<usize>,
    chamadas: RefCell<Vec<(String, String)>>,
    remoto: RefCell<Option<Par>>,
    // Aparelho, socket e se foi ele quem ligou. Vale enquanto o BlueZ tiver a cópia dele.
    ligados: RefCell<Vec<(String, PathBuf, bool)>>,
    recusar: Cell<Option<Erro>>,
    adiar: bool,
    antecipar: bool,
    ao_registrar: Gancho,
    ao_retirar: Gancho,
    ao_ligar: Gancho,
    // Em que chamada o serviço demora, e se quem interrompe é o sinal ou o prazo.
    segurar: Option<(&'static str, bool)>,
    esperou: Cell<bool>,
    falhar: Cell<bool>,
    retiradas: Cell<usize>,
    pendente: RefCell<Option<Resposta>>,
    parar: Arc<AtomicBool>,
}

impl Sim {
    fn gancho(&self, qual: &Gancho) {
        if let Some(f) = qual.take() {
            f(self);
        }
    }

    /// Toda chamada confere o limite. Na fase segurada, só ele a faz voltar.
    fn passar(&self, fase: &str, limite: Limite<'_>) -> R<()> {
        let Some((_, sinal)) = self.segurar.filter(|(qual, _)| *qual == fase) else {
            return limite.fatia().map(drop);
        };
        let (_tx, rx) = std::sync::mpsc::channel::<()>();
        for volta in 0.. {
            let fatia = limite.fatia()?;
            assert!(!sinal || volta == 0, "{} {fase}_PARADA", self.c);
            assert!(PASSO * volta <= CURTO, "{} {fase}_PRAZO", self.c);
            let erro = rx.recv_timeout(fatia).expect_err(self.c);
            assert_eq!(erro, std::sync::mpsc::RecvTimeoutError::Timeout, "{}", self.c);
            self.esperou.set(true);
            if sinal {
                self.parar.store(true, Ordering::Release);
            }
        }
        Ok(())
    }

    fn ligado(&self, d: &str, so_entrada: bool) -> bool {
        let mut ligados = self.ligados.borrow_mut();
        ligados.retain(|(_, id, _)| vivo(id));
        ligados.iter().any(|(nome, _, entrada)| nome == d && (*entrada || !so_entrada))
    }

    fn ligar(&self, d: &str, p: &Par, entrada: bool) {
        self.ligados.borrow_mut().push((d.into(), p.1.clone(), entrada));
    }

    fn perfil(&self) -> Perfil {
        self.perfil.borrow().clone().expect(self.c)
    }

    fn entrada(&self, d: &str) -> R<Par> {
        let o = self.registros.borrow().last().ok_or(Indisponivel)?.2;
        if o.papel == Some("client") || o.canal != Some(0) {
            return Err(Recusado);
        }
        if o.autenticar != Some(false) && !PAREADOS.contains(&d) {
            return Err(AparelhoNaoPareado);
        }
        if o.autorizar != Some(false) {
            return Err(PrazoVencido);
        }
        // Um canal RFCOMM aceita uma ligação por aparelho.
        if self.ligado(d, true) {
            return Err(Recusado);
        }
        let (fd, p) = com_copia();
        self.ligar(d, &p, true);
        self.perfil().nova(d, fd, Propriedades::new())?;
        Ok(p)
    }

    fn mudar(&mut self, a: &Adaptador, dono: bool) {
        self.dono = dono;
        self.perfil.take();
        a.troca_dono().expect(self.c);
    }
}

impl Barramento for Sim {
    fn tem_dono(&self) -> bool {
        self.dono
    }

    fn registrar(&self, caminho: &str, uuid: &str, op: Opcoes, p: Perfil, l: Limite<'_>) -> R<()> {
        self.passar("REG", l)?;
        if !self.dono {
            return Err(Indisponivel);
        }
        if !uuid.eq_ignore_ascii_case(UUID) || self.perfil.borrow().is_some() {
            return Err(Recusado);
        }
        self.registros.borrow_mut().push((caminho.into(), uuid.into(), op));
        self.perfil.replace(Some(p));
        self.gancho(&self.ao_registrar);
        // O perfil já está no serviço; o que demora é a resposta.
        self.passar("REG_RESPOSTA", l)
    }

    fn cancelar(&self, caminho: &str, l: Limite<'_>) -> R<()> {
        self.retiradas.set(self.retiradas.get() + 1);
        self.passar("RET", l)?;
        self.gancho(&self.ao_retirar);
        if self.falhar.replace(false) || self.registros.borrow().last().ok_or(Recusado)?.0 != caminho {
            return Err(Recusado);
        }
        if self.perfil.take().is_some() {
            self.cancelou.set(self.cancelou.get() + 1);
        }
        Ok(())
    }

    fn pareado(&self, d: &str, l: Limite<'_>) -> R<bool> {
        self.passar("PAR", l)?;
        Ok(PAREADOS.contains(&d))
    }

    fn connect_profile(&self, d: &str, uuid: &str, fim: Resposta, l: Limite<'_>) -> R<()> {
        self.chamadas.borrow_mut().push((d.into(), uuid.into()));
        if !self.dono {
            return Err(Indisponivel);
        }
        let o = self.registros.borrow().last().ok_or(Indisponivel)?.2;
        if o.papel == Some("server") || !uuid.eq_ignore_ascii_case(UUID) {
            return Err(Recusado);
        }
        self.passar("INICIO", l)?;
        if self.ligado(d, false) {
            fim(Ok(()));
            return Ok(());
        }
        if let Some(erro) = self.recusar.take() {
            thread::spawn(move || fim(Err(erro)));
            return Ok(());
        }
        self.gancho(&self.ao_ligar);
        if self.adiar && !self.antecipar {
            self.pendente.replace(Some(fim));
            self.parar.store(true, Ordering::Release);
            return Ok(());
        }
        let p = self.perfil();
        let nome = d.to_owned();
        let (fd, t) = com_copia();
        self.ligar(d, &t, false);
        self.remoto.replace(Some(t));
        let (tx, rx) = std::sync::mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(p.nova(&nome, fd, Propriedades::new()));
        });
        if self.adiar {
            // O fluxo chega primeiro; a resposta fica para depois do sinal ou do prazo.
            match rx.recv().unwrap_or(Err(Indisponivel)) {
                Ok(()) => {
                    self.pendente.replace(Some(fim));
                    self.parar.store(true, Ordering::Release);
                }
                r => fim(r),
            }
            return Ok(());
        }
        // Após o envio, mesmo a resposta tardia precisa concluir a reserva.
        loop {
            let Ok(fatia) = l.fatia() else {
                thread::spawn(move || fim(rx.recv().unwrap_or(Err(Indisponivel))));
                return Ok(());
            };
            match rx.recv_timeout(fatia) {
                Ok(r) => fim(r),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => fim(Err(Indisponivel)),
            }
            return Ok(());
        }
    }
}

fn abrir(c: &'static str) -> (Adaptador, Receptor, Sim) {
    abrir_com(c, passos())
}

fn abrir_com(c: &'static str, relogio: Relogio) -> (Adaptador, Receptor, Sim) {
    let (a, r, b) = montar(c, relogio);
    a.anunciar(&b).unwrap_or_else(|e| panic!("{c} REGISTRO {e:?}"));
    (a, r, b)
}

/// O serviço está no ar e o adaptador ainda não registrou nada.
fn montar(c: &'static str, relogio: Relogio) -> (Adaptador, Receptor, Sim) {
    let (a, r) = Adaptador::novo(relogio);
    let b = Sim {
        c,
        dono: true,
        registros: Default::default(),
        perfil: Default::default(),
        cancelou: Cell::new(0),
        chamadas: Default::default(),
        remoto: Default::default(),
        ligados: Default::default(),
        recusar: Cell::new(None),
        adiar: false,
        antecipar: false,
        ao_registrar: Default::default(),
        ao_retirar: Default::default(),
        ao_ligar: Default::default(),
        segurar: None,
        esperou: Cell::new(false),
        falhar: Cell::new(false),
        retiradas: Cell::new(0),
        pendente: Default::default(),
        parar: Default::default(),
    };
    (a, r, b)
}

/// Um prazo folgado, em passos. Só uma espera que nunca volta chega até ele.
fn ate(a: &Adaptador) -> Instant {
    a.agora() + LIM
}

#[test]
fn anuncio() {
    let c = "BT2_ANUNCIO";
    let (a, r, b) = abrir(c);
    a.anunciar(&b).expect(c);
    let op = Opcoes {
        nome: "Rustinho",
        papel: None,
        autenticar: Some(true),
        autorizar: Some(false),
        automatico: false,
        canal: Some(0),
    };
    assert!(matches!(b.entrada("/novo"), Err(AparelhoNaoPareado)), "{c} PAREAMENTO");
    assert_eq!(b.registros.borrow().as_slice(), &[("/br/rustinho/Perfil".into(), UUID.into(), op)], "{c}");
    b.falhar.set(true);
    assert!(a.encerrar(&b) == Err(Recusado), "{c} RETIRADA");
    assert!(b.perfil.borrow().is_some(), "{c}");
    assert_eq!(b.retiradas.get(), 1, "{c}");
    // O perfil ainda está no serviço, mas o adaptador já não recebe ninguém.
    assert!(r.receber(&SEGUIR, a.agora() + CURTO).err() == Some(Indisponivel), "{c} ESPERA");
    let outra = a.clone();
    b.ao_retirar.replace(Some(Box::new(move |s| assert!(outra.encerrar(s) == Err(Recusado), "{c} DUPLA"))));
    a.encerrar(&b).expect(c);
    a.encerrar(&b).expect(c);
    assert!(b.cancelou.get() == 1, "{c} RETENTATIVA");
    assert_eq!(b.retiradas.get(), 2, "{c}");
    assert!(b.perfil.borrow().is_none(), "{c}");
    assert_eq!(a.anunciar(&b), Err(Indisponivel), "{c}");
    assert!(b.perfil.borrow().is_none(), "{c} REABRIU");

    let (a, _r, mut b) = abrir(c);
    b.falhar.set(true);
    assert_eq!(a.encerrar(&b), Err(Recusado), "{c}");
    b.mudar(&a, false);
    a.encerrar(&b).expect(c);
    assert_eq!(b.retiradas.get(), 1, "{c}");

    // Encerrar no meio do registro não pode deixar o perfil para trás.
    let (a, _r, mut b) = abrir(c);
    b.mudar(&a, true);
    let outra = a.clone();
    b.ao_registrar.replace(Some(Box::new(move |s| {
        assert_eq!(outra.anunciar(s), Err(Recusado), "{c}");
        assert!(outra.encerrar(s) == Err(Recusado), "{c} JUNTO");
    })));
    assert_eq!(a.anunciar(&b), Err(Indisponivel), "{c}");
    assert!(b.perfil.borrow().is_some(), "{c}");
    a.encerrar(&b).expect(c);
    assert!(b.perfil.borrow().is_none(), "{c}");
}

#[test]
fn saida() {
    let c = "BT2_SAIDA";
    let (a, _r, mut b) = abrir(c);
    let mut f = a.conectar(&b, A, &SEGUIR, ate(&a)).unwrap_or_else(|e| {
        let papel = b.registros.borrow()[0].2.papel;
        assert!(papel != Some("server") || e != Recusado, "{c} SERVIDOR");
        panic!("{c} CONEXAO {e:?}")
    });
    assert_eq!(b.chamadas.borrow().as_slice(), &[(A.into(), UUID.into())], "{c}");
    assert_eq!(f.0, A, "{c}");
    let mut p = b.remoto.take().expect(c);
    duplex(&mut f, &mut p, c);
    // Com o aparelho já ligado, o BlueZ responde com sucesso e não entrega outro fluxo.
    assert!(a.conectar(&b, A, &SEGUIR, ate(&a)).err() == Some(Recusado), "{c} JA_LIGADO");
    duplex(&mut f, &mut p, c);
    drop(f);
    fechado(p, c);

    // A outra ponta recusou, por exemplo com o Rustinho fechado: a recusa vem na resposta.
    b.recusar.set(Some(Indisponivel));
    assert!(a.conectar(&b, A, &SEGUIR, ate(&a)).err() == Some(Indisponivel), "{c} MOTIVO");
    let pedidos = b.chamadas.borrow().len();
    assert!(a.conectar(&b, "/novo", &SEGUIR, ate(&a)).err() == Some(AparelhoNaoPareado), "{c} NAO_PAREADO");
    assert_eq!(b.chamadas.borrow().len(), pedidos, "{c}");
    drop(a.conectar(&b, A, &SEGUIR, ate(&a)).expect(c));
    fechado(b.remoto.take().expect(c), c);
    // Encerrar com a conexão em curso.
    let outra = a.clone();
    b.adiar = true;
    b.ao_ligar.replace(Some(Box::new(move |s| outra.encerrar(s).expect(c))));
    assert!(a.conectar(&b, A, &SEGUIR, ate(&a)).err() == Some(Indisponivel), "{c} ENCERRANDO");
}

#[test]
fn entrada() {
    let c = "BT2_ENTRADA";
    let (a, r, b) = abrir(c);
    let mut p = b.entrada(B).unwrap_or_else(|e| {
        let op = b.registros.borrow()[0].2;
        let motivo = match (op.papel, op.canal, op.autorizar) {
            (Some("client"), _, _) => "PAPEL",
            (_, None, _) => "CANAL",
            (_, _, None) => "AGENTE",
            _ => "ENTRADA",
        };
        panic!("{c} {motivo} {e:?}")
    });
    let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
    assert!(f.0 == B, "{c} IDENTIDADE");
    duplex(&mut f, &mut p, c);
    drop(f);
    fechado(p, c);
}

fn recusa(b: &Sim, p: &Perfil, erro: Erro, n: usize, a: &Adaptador) {
    let c = b.c;
    let (fd, t) = par();
    let resultado = p.nova(C, fd, Propriedades::new());
    assert!(resultado.is_err(), "{c} EXCEDENTE");
    assert_eq!(resultado, Err(erro), "{c}");
    fechado(t, &format!("{c} RECUSA_{erro:?}_{n}"));
    assert_eq!(a.perdas(), Ok(n), "{c}");
}

fn lotar(a: &Adaptador, b: &Sim) -> (Par, Par) {
    let p = b.entrada(A).expect(b.c);
    let q = b.entrada(B).expect(b.c);
    recusa(b, &b.perfil(), Recusado, 1, a);
    (p, q)
}

#[test]
fn fila_limitada() {
    let c = "BT2_FILA_LIMITADA";
    let (a, r, b) = abrir(c);
    let p = b.perfil();
    let (x, y) = lotar(&a, &b);
    let f = r.receber(&SEGUIR, ate(&a)).expect(c);
    assert_eq!(f.0, A, "{c}");
    drop(f);
    fechado(x, c);
    drop(r);
    fechado(y, c);
    recusa(&b, &p, Recusado, 2, &a);
    let (a, _r, b) = abrir(c);
    let p = b.perfil();
    a.encerrar(&b).expect(c);
    recusa(&b, &p, Indisponivel, 1, &a);
}

/// O que já tinha chegado é entregue inteiro antes do fim, seja qual for o corte,
/// mesmo com o descritor já solto.
fn chegou(c: &'static str, corte: &str) {
    let recibo: Vec<u8> = (0..1300).map(|i| (i % 251) as u8).collect();
    let (a, r, mut b) = abrir(c);
    let Par(outra, id, copia) = b.entrada(A).expect(c);
    let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
    drop(copia);
    let mut outra = Some(outra);
    outra.as_mut().expect(c).write_all(&recibo).expect(c);
    let mut lido = vec![0; 3];
    f.read_exact(&mut lido).expect(c);
    match corte {
        "ESCRITA" => {
            // A outra ponta mandou tudo e fechou; o caixa escreve antes de ler.
            drop(outra.take());
            assert_eq!(f.write(b"x").expect_err(c).kind(), ErrorKind::BrokenPipe, "{c}");
        }
        "PEDIDO" => b.perfil().desconectar(A).expect(c),
        "RELEASE" => b.perfil().release().expect(c),
        "QUEDA" => b.mudar(&a, false),
        _ => a.encerrar(&b).expect(c),
    }
    sumiu(&id, &format!("{c} CHEGOU_{corte}"));
    f.read_to_end(&mut lido).expect(c);
    assert!(lido == recibo, "{c} CHEGOU_{corte} {} de {}", lido.len(), recibo.len());
    assert_eq!(f.read(&mut [0]).expect(c), 0, "{c}");
    assert!(f.write(b"x").is_err(), "{c}");
}

#[test]
fn entrega() {
    let c = "BT2_ENTREGA";
    let (a, r, b) = abrir(c);
    let p = b.entrada(A).expect(c);
    let f = r.receber(&SEGUIR, ate(&a)).expect(c);
    let g = a.conectar(&b, B, &SEGUIR, ate(&a)).expect(c);
    for (mut f, mut p) in [(f, p), (g, b.remoto.take().expect(c))] {
        let (le, es) = f.prazos().expect(c);
        assert!(le.is_some(), "{c} LEITURA");
        assert!(es.is_some(), "{c} ESCRITA");
        for prazo in [le, es] {
            assert!(prazo.is_some_and(|t| t >= CURTO && t <= CURTO + Duration::from_millis(20)), "{c}");
        }
        let mut buf = [0; 5];
        let inicio = Instant::now();
        let erro = f.read(&mut buf).expect_err(c).kind();
        assert_eq!(erro, ErrorKind::WouldBlock, "{c}");
        assert!(inicio.elapsed() >= CURTO / 2, "{c} SEM_ESPERA");
        p.0.write_all(b"ab").expect(c);
        assert_eq!(f.read(&mut buf).expect(c), 2, "{c}");
        assert_eq!(&buf[..2], b"ab", "{c}");
        p.0.write_all(b"cde").expect(c);
        f.read_exact(&mut buf[2..]).expect(c);
        assert_eq!(&buf, b"abcde", "{c}");
        for parte in b"12345".chunks(2) {
            f.write_all(parte).expect(c);
        }
        p.0.read_exact(&mut buf).expect(c);
        assert_eq!(&buf, b"12345", "{c}");
        p.0.shutdown(Shutdown::Both).expect(c);
        assert_eq!(f.read(&mut buf).expect(c), 0, "{c}");
        drop(f);
        fechado(p, c);
    }
    // Controle: fechar com bytes por ler faz o par local responder como o RFCOMM.
    let (mut x, y) = UnixStream::pair().expect(AMB);
    x.write_all(b"x").expect(AMB);
    drop(y);
    assert_eq!(x.read(&mut [0]).expect_err(AMB).kind(), ErrorKind::ConnectionReset, "{AMB}");
    for lendo in [true, false] {
        let Par(outra, id, copia) = b.entrada(A).expect(c);
        let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
        drop(copia);
        if lendo {
            f.write_all(b"x").expect(c);
        }
        drop(outra);
        if lendo {
            let fim = f.read(&mut [0]);
            assert!(matches!(fim, Ok(0)), "{c} QUEDA {fim:?}");
        } else {
            assert!(f.write(b"x").is_err(), "{c}");
        }
        // O fluxo segue na mão de quem lê, mas o descritor já saiu e o fim ficou guardado.
        sumiu(&id, &format!("{c} FIM"));
        assert_eq!(f.read(&mut [0]).expect(c), 0, "{c}");
    }
    for corte in ["ESCRITA", "PEDIDO", "RELEASE", "QUEDA", "ENCERRAR"] {
        chegou(c, corte);
    }
    use ErrorKind::*;
    for passa in [WouldBlock, Interrupted] {
        assert!(!definitivo(passa), "{c} PASSAGEIRO {passa:?}");
    }
    for fim in [ConnectionReset, TimedOut, BrokenPipe, NotConnected] {
        assert!(definitivo(fim), "{c} DEFINITIVO {fim:?}");
    }
}

/// O sinal interrompe a espera em poucos passos. O prazo não vence antes da hora
/// nem passa dela.
fn no_ponto(c: &str, gasto: Duration, prazo: Duration, sinal: bool) {
    let base = if sinal { Duration::ZERO } else { prazo };
    assert!(gasto >= base && gasto <= base + FOLGA, "{c} PASSOS {gasto:?}");
}

fn tardio(c: &'static str, sinal: bool) {
    let (a, _r, mut b) = abrir(c);
    b.adiar = true;
    let (parar, prazo, erro) = if sinal { (&*b.parar, LIM, Cancelado) } else { (&SEGUIR, CURTO, PrazoVencido) };
    let inicio = a.agora();
    let obtido = a.conectar(&b, A, parar, inicio + prazo).err();
    let gasto = a.agora() - inicio;
    assert!(!sinal || obtido != Some(PrazoVencido), "{c} PARADA");
    assert_eq!(obtido, Some(erro), "{c}");
    no_ponto(c, gasto, prazo, sinal);
    let fim = b.pendente.take().expect(c);
    let p = b.perfil();
    let (fd, t) = par();
    let resposta = thread::spawn(move || {
        let r = p.nova(A, fd, Propriedades::new());
        fim(r);
        r
    });
    assert_eq!(resposta.join().expect(c), Err(Cancelado), "{c}");
    fechado(t, &format!("{c} TARDIO"));
    assert_eq!(a.perdas(), Ok(1), "{c}");
    b.adiar = false;
    drop(a.conectar(&b, A, &SEGUIR, ate(&a)).expect(c));
    fechado(b.remoto.take().expect(c), c);
}

fn durante(c: &'static str, fase: &'static str, sinal: bool) {
    let (a, _r, mut b) = montar(c, passos());
    if !fase.starts_with("REG") {
        a.anunciar(&b).expect(c);
    }
    if fase == "RET" {
        a.troca_dono().expect(c);
    }
    b.segurar = Some((fase, sinal));
    let prazo = if sinal { LIM } else { CURTO };
    let erro = if sinal { Cancelado } else { PrazoVencido };
    let inicio = a.agora();
    assert_eq!(a.conectar(&b, A, &b.parar, inicio + prazo).err(), Some(erro), "{c}");
    no_ponto(c, a.agora() - inicio, prazo, sinal);
    assert!(b.esperou.get(), "{c}");
    assert_eq!(b.chamadas.borrow().len(), usize::from(fase == "INICIO"), "{c}");
    assert_eq!(b.perfil.borrow().is_none(), fase == "REG", "{c}");
    b.segurar = None;
    let f = a.conectar(&b, A, &SEGUIR, ate(&a)).unwrap_or_else(|e| panic!("{c} DEPOIS_{fase} {e:?}"));
    drop(f);
    fechado(b.remoto.take().expect(c), c);
}

fn entre_respostas(c: &'static str, sinal: bool) {
    let (a, r, mut b) = abrir(c);
    b.adiar = true;
    b.antecipar = true;
    let (parar, prazo, erro) = if sinal { (&*b.parar, LIM, Cancelado) } else { (&SEGUIR, CURTO, PrazoVencido) };
    let inicio = a.agora();
    assert_eq!(a.conectar(&b, A, parar, inicio + prazo).err(), Some(erro), "{c}");
    no_ponto(c, a.agora() - inicio, prazo, sinal);
    let fim = b.pendente.take().expect(c);
    fechado(b.remoto.take().expect(c), &format!("{c} ACEITO"));
    assert_eq!(a.conectar(&b, A, &SEGUIR, ate(&a)).err(), Some(Recusado), "{c}");
    fim(Ok(()));
    assert_eq!(r.receber(&SEGUIR, a.agora() + CURTO).err(), Some(PrazoVencido), "{c}");
    b.adiar = false;
    drop(a.conectar(&b, A, &SEGUIR, ate(&a)).expect(c));
    fechado(b.remoto.take().expect(c), c);
}

/// O sinal chega com a espera já em curso: é o próprio relógio quem o dá.
fn no_meio(c: &'static str, saindo: bool) {
    let parar = Arc::new(AtomicBool::new(false));
    let (sinal, andar, n) = (parar.clone(), passos(), AtomicU32::new(0));
    let (a, r, mut b) = abrir_com(
        c,
        Arc::new(move || {
            sinal.fetch_or(n.fetch_add(1, Ordering::Relaxed) == 40, Ordering::Release);
            andar()
        }),
    );
    b.adiar = true;
    let erro = if saindo { a.conectar(&b, A, &parar, ate(&a)).err() } else { r.receber(&parar, ate(&a)).err() };
    assert!(erro == Some(Cancelado), "{c} NO_MEIO {saindo} {erro:?}");
    assert_eq!(b.pendente.borrow().is_some(), saindo, "{c}");
}

#[test]
fn cancelamento() {
    let c = "BT2_CANCELAMENTO";
    tardio(c, true);
    tardio(c, false);
    no_meio(c, true);
    no_meio(c, false);
    for sinal in [true, false] {
        for fase in ["REG", "REG_RESPOSTA", "RET", "PAR", "INICIO"] {
            durante(c, fase, sinal);
        }
        entre_respostas(c, sinal);
    }
    let (a, r, b) = abrir(c);
    let parar = AtomicBool::new(true);
    assert_eq!(r.receber(&parar, ate(&a)).err(), Some(Cancelado), "{c}");
    assert_eq!(r.receber(&SEGUIR, a.agora() + CURTO).err(), Some(PrazoVencido), "{c}");
    assert_eq!(a.conectar(&b, A, &parar, ate(&a)).err(), Some(Cancelado), "{c}");
    assert!(b.chamadas.borrow().is_empty(), "{c}");
}

/// Cortar enquanto alguém lê não troca a ordem nem perde o que já tinha chegado.
fn em_ordem(c: &'static str) {
    let texto: Vec<u8> = (0..20_000).map(|i| (i % 251) as u8).collect();
    for volta in 0..40 {
        let (a, r, b) = abrir(c);
        let mut p = b.entrada(A).expect(c);
        let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
        let ja = Arc::new(AtomicU32::new(0));
        let conta = ja.clone();
        let leitor = thread::spawn(move || {
            let (mut lido, mut parte) = (Vec::<u8>::new(), [0; 7]);
            loop {
                match f.read(&mut parte) {
                    Ok(0) => return lido,
                    Ok(n) => {
                        lido.extend(&parte[..n]);
                        conta.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(e) => assert_eq!(e.kind(), ErrorKind::WouldBlock, "{c}"),
                }
            }
        });
        p.0.write_all(&texto).expect(c);
        // Em cada volta, o corte pega a leitura num ponto diferente.
        while ja.load(Ordering::Relaxed) < 20 * volta && !leitor.is_finished() {
            thread::yield_now();
        }
        b.perfil().desconectar(A).expect(c);
        let lido = leitor.join().expect(c);
        assert!(lido == texto, "{c} ORDEM {} de {}", lido.len(), texto.len());
        fechado(p, c);
    }
}

#[test]
fn desconexao() {
    let c = "BT2_DESCONEXAO";
    let (a, r, b) = abrir(c);
    let p = b.perfil();
    let mut y = b.entrada(B).expect(c);
    let mut g = r.receber(&SEGUIR, ate(&a)).expect(c);
    // O fluxo de A cai ainda na fila e, depois, já entregue. O de B segue inteiro.
    let x = b.entrada(A).expect(c);
    p.desconectar(A).expect(c);
    fechado(x, &format!("{c} SELETIVA"));
    assert!(!matches!(g.prazos(), Err(e) if e.kind() == ErrorKind::NotConnected), "{c} OUTRO");
    duplex(&mut g, &mut y, c);
    let mut x = b.entrada(A).expect(c);
    let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
    assert_eq!(f.0, A, "{c}");
    duplex(&mut f, &mut x, &format!("{c} MORTO"));
    p.desconectar(A).expect(c);
    fechado(x, c);
    assert_eq!(f.read(&mut [0]).expect(c), 0, "{c}");
    duplex(&mut g, &mut y, c);
    let x = b.entrada(A).expect(c);
    p.release().expect(c);
    fechado(y, &format!("{c} RELEASE"));
    fechado(x, c);
    assert_eq!(g.read(&mut [0]).expect(c), 0, "{c}");
    em_ordem(c);
}

/// O aviso de troca de dono chega atrasado, com o registro novo em curso ou já
/// feito. O perfil fica no serviço, mas o adaptador não o considera mais seu.
fn atrasado(c: &'static str, em_curso: bool) -> (Adaptador, Receptor, Sim) {
    let (a, r, mut b) = abrir(c);
    if em_curso {
        b.mudar(&a, true);
        let outra = a.clone();
        b.ao_registrar.replace(Some(Box::new(move |_| outra.troca_dono().expect(c))));
        assert_eq!(a.anunciar(&b), Err(Indisponivel), "{c}");
    } else {
        a.troca_dono().expect(c);
    }
    assert!(b.perfil.borrow().is_some(), "{c}");
    (a, r, b)
}

fn aviso_atrasado(c: &'static str, em_curso: bool) {
    // A próxima tentativa retira o que ficou e registra de novo.
    let (a, r, b) = atrasado(c, em_curso);
    for _ in 0..2 {
        let obtido = a.anunciar(&b);
        assert!(obtido.is_ok(), "{c} PRESO {em_curso} {obtido:?}");
    }
    assert_eq!(b.cancelou.get(), 1, "{c}");
    let mut p = b.entrada(A).expect(c);
    let mut f = r.receber(&SEGUIR, ate(&a)).expect(c);
    duplex(&mut f, &mut p, c);
    a.encerrar(&b).expect(c);
    assert!(b.perfil.borrow().is_none(), "{c}");
    // Se a retirada falhar, a seguinte repete.
    let (a, _r, b) = atrasado(c, em_curso);
    b.falhar.set(true);
    assert_eq!(a.anunciar(&b), Err(Recusado), "{c}");
    assert!(a.anunciar(&b).is_ok(), "{c} REPETE {em_curso}");
    // Encerrar sem registrar de novo também leva o que ficou.
    let (a, _r, b) = atrasado(c, em_curso);
    a.encerrar(&b).expect(c);
    assert!(b.perfil.borrow().is_none(), "{c} SOBROU {em_curso}");
    let pedidos = b.retiradas.get();
    a.encerrar(&b).expect(c);
    assert_eq!(b.retiradas.get(), pedidos, "{c}");
}

fn aviso_encerrando(c: &'static str) {
    // Com o registro em curso, o encerramento ainda não pode dizer que terminou.
    let (a, _r, mut b) = abrir(c);
    b.mudar(&a, true);
    let outra = a.clone();
    b.ao_registrar.replace(Some(Box::new(move |s| {
        outra.troca_dono().expect(c);
        assert!(outra.encerrar(s) == Err(Recusado), "{c} CEDO");
    })));
    assert_eq!(a.anunciar(&b), Err(Indisponivel), "{c}");
    a.encerrar(&b).expect(c);
    assert!(b.perfil.borrow().is_none(), "{c}");
    // O aviso chega no meio da própria retirada, que pode falhar.
    for falha in [false, true] {
        let (a, _r, b) = abrir(c);
        let outra = a.clone();
        b.ao_retirar.replace(Some(Box::new(move |_| outra.troca_dono().expect(c))));
        b.falhar.set(falha);
        assert!(a.encerrar(&b).is_err() == falha, "{c} RETIRANDO {falha}");
        a.encerrar(&b).expect(c);
        assert!(b.perfil.borrow().is_none(), "{c}");
    }
}

fn caiu_ligando(c: &'static str) {
    let (a, _r, mut b) = abrir(c);
    let outra = a.clone();
    b.adiar = true;
    b.ao_ligar.replace(Some(Box::new(move |s| {
        s.perfil.take();
        outra.troca_dono().expect(c);
    })));
    assert!(a.conectar(&b, A, &SEGUIR, ate(&a)).err() == Some(Indisponivel), "{c} LIGANDO");
    // A resposta da tentativa perdida chega no meio da seguinte, para o mesmo aparelho.
    let perdida = b.pendente.take().expect(c);
    b.ao_ligar.replace(Some(Box::new(move |_| perdida(Err(Recusado)))));
    let seguinte = a.conectar(&b, A, &SEGUIR, a.agora() + CURTO).err();
    assert!(seguinte == Some(PrazoVencido), "{c} RELIGAR {seguinte:?}");
    b.pendente.take().expect(c)(Err(Recusado));
    b.adiar = false;
    let mut f = a.conectar(&b, A, &SEGUIR, ate(&a)).expect(c);
    duplex(&mut f, &mut b.remoto.take().expect(c), c);
}

#[test]
fn queda_do_servico() {
    let c = "BT2_QUEDA_DO_SERVICO";
    let (a, r, mut b) = abrir(c);
    let antigo = b.perfil();
    let x = b.entrada(A).expect(c);
    let _f = r.receber(&SEGUIR, ate(&a)).expect(c);
    let y = b.entrada(B).expect(c);
    b.mudar(&a, false);
    fechado(x, c);
    fechado(y, c);
    assert_eq!(a.conectar(&b, A, &SEGUIR, ate(&a)).err(), Some(Indisponivel), "{c}");
    assert_eq!(r.receber(&SEGUIR, ate(&a)).err(), Some(Indisponivel), "{c}");
    b.mudar(&a, true);
    assert_eq!(b.registros.borrow().len(), 1, "{c}");
    let mut f = a.conectar(&b, B, &SEGUIR, ate(&a)).unwrap_or_else(|e| panic!("{c} RETORNO {e:?}"));
    assert_eq!(b.registros.borrow().len(), 2, "{c}");
    // Chamadas atrasadas do registro antigo não mexem no novo.
    recusa(&b, &antigo, Indisponivel, 1, &a);
    assert_eq!(antigo.desconectar(B), Err(Indisponivel), "{c}");
    antigo.release().expect(c);
    assert!(f.prazos().is_ok(), "{c} ANTIGO");
    let mut t = b.remoto.take().expect(c);
    duplex(&mut f, &mut t, c);
    a.encerrar(&b).expect(c);
    fechado(t, c);

    // Sem o aviso da queda, a próxima tentativa percebe a falta do serviço.
    let (a, _r, mut b) = abrir(c);
    let x = b.entrada(A).expect(c);
    b.dono = false;
    assert_eq!(a.conectar(&b, B, &SEGUIR, ate(&a)).err(), Some(Indisponivel), "{c}");
    fechado(x, &format!("{c} SEM_AVISO"));

    aviso_atrasado(c, true);
    aviso_atrasado(c, false);
    aviso_encerrando(c);
    caiu_ligando(c);
}

#[test]
fn envenenado() {
    let c = "BT2_ENVENENADO";
    let (a, r, b) = abrir(c);
    let p = b.perfil();
    let (fd, t) = par();
    a.envenenar_para_prova();
    let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        [
            a.perdas().err(),
            a.anunciar(&b).err(),
            a.conectar(&b, A, &SEGUIR, ate(&a)).err(),
            r.receber(&SEGUIR, ate(&a)).err(),
            p.nova(A, fd, Propriedades::new()).err(),
            p.desconectar(A).err(),
            p.release().err(),
            a.troca_dono().err(),
            a.encerrar(&b).err(),
        ]
    }));
    assert!(matches!(resultado,Ok(erros) if erros == [Some(Indisponivel);9]), "{c} TRAVA");
    fechado(t, c);
}

#[test]
fn sem_vazamento() {
    let c = "BT2_SEM_VAZAMENTO";
    let (a, r, mut b) = abrir(c);
    let (p, q) = lotar(&a, &b);
    let _f = r.receber(&SEGUIR, ate(&a)).expect(c);
    b.perfil().release().expect(c);
    fechado(p, c);
    fechado(q, c);
    b.mudar(&a, true);
    a.anunciar(&b).expect(c);
    let p = b.entrada(A).expect(c);
    let _g = r.receber(&SEGUIR, ate(&a)).expect(c);
    b.mudar(&a, false);
    fechado(p, c);
    tardio(c, true);
}
