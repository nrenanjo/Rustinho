//! BT2b. As provas podem rodar também no Linux. A API do Windows é simulada,
//! sem dispositivos, rede ou pareamento. A validação física faz parte da BT8.
mod bancada {
    pub mod winsock;
}

use bancada::winsock::Erro::*;
use bancada::winsock::*;
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::time::{Duration, Instant};

const UUID: Uuid = 0x930c9a700498407b9521ff88bbf88ab9_u128.to_be_bytes();
const A: Aparelho = [0, 1, 2, 3, 4, 5];
const B: Aparelho = [0, 1, 2, 3, 4, 6];
const NOVO: Aparelho = [0, 1, 2, 3, 4, 7];

fn limite() -> Limite {
    Limite { parar: Arc::default(), ate: Instant::now() + Duration::from_secs(2), agora: Arc::new(Instant::now) }
}

#[derive(Default)]
struct Dados {
    entrada: VecDeque<u8>,
    saida: Vec<u8>,
    prazos: Option<(Duration, Duration)>,
    falhar_prazos: bool,
    erro: Option<ErrorKind>,
    fim: bool,
    ao_ler: Option<Box<dyn FnOnce() -> io::Result<usize> + Send>>,
    ao_interromper: Option<Box<dyn FnOnce() + Send>>,
    ao_recolher: Option<Box<dyn FnOnce() + Send>>,
    ao_configurar: Option<Box<dyn FnOnce() + Send>>,
    esperar_sem_dados: bool,
}

/// A referência forte é exclusiva do socket. O par observa se o adaptador
/// soltou o recurso mesmo que o objeto Fluxo ainda esteja com o chamador.
struct Socket {
    recurso: Arc<Mutex<Option<Arc<()>>>>,
    _objeto: Arc<()>,
    dados: Arc<Mutex<Dados>>,
    prazos: Option<Prazos>,
}

struct Par {
    recurso: Weak<()>,
    objeto: Weak<()>,
    dados: Arc<Mutex<Dados>>,
}

fn par() -> (Socket, Par) {
    let recurso = Arc::new(());
    let objeto = Arc::new(());
    let outro = Par { recurso: Arc::downgrade(&recurso), objeto: Arc::downgrade(&objeto), dados: Arc::default() };
    let socket = Socket {
        recurso: Arc::new(Mutex::new(Some(recurso))),
        _objeto: objeto,
        dados: outro.dados.clone(),
        prazos: None,
    };
    (socket, outro)
}

impl Par {
    fn enviar(&self, bytes: &[u8]) {
        self.dados.lock().unwrap().entrada.extend(bytes);
    }

    fn fechado(&self, codigo: &str) {
        assert!(self.recurso.upgrade().is_none(), "{codigo} socket retido");
    }
}

impl Socket {
    fn espera(&self) -> io::Result<()> {
        let atuais = self.prazos.as_ref().ok_or(ErrorKind::NotConnected)?.atuais()?;
        self.dados.lock().unwrap().prazos = Some(atuais);
        Ok(())
    }
}

impl Read for Socket {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        self.espera()?;
        let evento = self.dados.lock().unwrap().ao_ler.take();
        if let Some(evento) = evento {
            return evento();
        }
        let mut d = self.dados.lock().unwrap();
        if let Some(e) = d.erro.take() {
            return Err(e.into());
        }
        if d.entrada.is_empty() && !d.fim && !b.is_empty() {
            if d.esperar_sem_dados {
                let espera = d.prazos.expect("prazo de leitura").0;
                drop(d);
                let (_emissor, receptor) = mpsc::channel::<()>();
                let _ = receptor.recv_timeout(espera);
            }
            return Err(ErrorKind::WouldBlock.into());
        }
        let n = b.len().min(2);
        d.entrada.read(&mut b[..n])
    }
}

impl Write for Socket {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.espera()?;
        let mut d = self.dados.lock().unwrap();
        if let Some(e) = d.erro.take() {
            return Err(e.into());
        }
        d.saida.write(&b[..b.len().min(3)])
    }

    fn flush(&mut self) -> io::Result<()> {
        self.espera()
    }
}

impl Soquete for Socket {
    fn interrupcao(&self) -> Box<dyn Fn() + Send + Sync> {
        let dados = Arc::downgrade(&self.dados);
        let recurso = Arc::downgrade(&self.recurso);
        Box::new(move || {
            if let Some(r) = recurso.upgrade() {
                r.lock().unwrap().take();
            }
            if let Some(d) = dados.upgrade() {
                let evento = d.lock().unwrap().ao_interromper.take();
                if let Some(evento) = evento {
                    evento();
                }
            }
        })
    }

    fn prazos(&mut self, prazos: Prazos) -> io::Result<()> {
        let evento = self.dados.lock().unwrap().ao_configurar.take();
        if let Some(evento) = evento {
            evento();
        }
        let mut d = self.dados.lock().unwrap();
        if d.falhar_prazos {
            return Err(ErrorKind::Unsupported.into());
        }
        d.prazos = Some((prazos.leitura, prazos.escrita));
        self.prazos = Some(prazos);
        Ok(())
    }

    fn desligar(&mut self) -> VecDeque<u8> {
        let evento = self.dados.lock().unwrap().ao_recolher.take();
        if let Some(evento) = evento {
            evento();
        }
        std::mem::take(&mut self.dados.lock().unwrap().entrada)
    }
}

type Contato = (Aparelho, Socket);

#[derive(Default)]
struct Sim {
    fora_do_ar: AtomicBool,
    falhar_registro: AtomicBool,
    falhar_retirada: AtomicBool,
    queda_ao_ligar: AtomicBool,
    queda_ao_aceitar: AtomicBool,
    escutas: Mutex<Vec<Weak<()>>>,
    registros: Mutex<Vec<(usize, String, Uuid)>>,
    retiradas: Mutex<Vec<(usize, Uuid)>>,
    chamadas: Mutex<Vec<(Aparelho, Uuid, bool)>>,
    atual: Mutex<Weak<Sinal>>,
    respostas: Mutex<VecDeque<Contato>>,
    ao_ligar: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    antes_de_aceitar: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    ao_aceitar: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    ao_publicar: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    ao_esperar: Mutex<Option<mpsc::Sender<()>>>,
}

struct Sinal {
    fila: Mutex<Option<VecDeque<Contato>>>,
    mudou: Condvar,
}

struct Escuta {
    canal: usize,
    _recurso: Arc<()>,
    sinal: Arc<Sinal>,
}

impl Drop for Escuta {
    fn drop(&mut self) {
        // O fim da escuta e o descarte dos contatos ainda não aceitos
        // são uma operação só, inclusive se houver esperas antigas.
        self.sinal.fila.lock().unwrap().take();
        self.sinal.mudou.notify_all();
    }
}

impl Sim {
    fn entrada(&self, origem: Aparelho) -> Par {
        let (s, p) = par();
        let atual = self.atual.lock().unwrap().upgrade();
        if let Some(sinal) = atual {
            if let Some(fila) = sinal.fila.lock().unwrap().as_mut() {
                fila.push_back((origem, s));
            }
        }
        p
    }

    fn saida(&self, destino: Aparelho) -> Par {
        let (s, p) = par();
        self.respostas.lock().unwrap().push_back((destino, s));
        p
    }
}

impl Winsock for Sim {
    type Escuta = Escuta;
    type Espera = Arc<Sinal>;

    fn espera(escuta: &Escuta) -> Self::Espera {
        escuta.sinal.clone()
    }

    type Registro = usize;
    type Socket = Socket;

    fn disponivel(&self, l: &Limite) -> R<()> {
        l.fatia()?;
        if self.fora_do_ar.load(Ordering::SeqCst) {
            return Err(Indisponivel);
        }
        Ok(())
    }

    fn escutar(&self, autenticar: bool, l: &Limite) -> R<Escuta> {
        self.disponivel(l)?;
        if !autenticar {
            return Err(Recusado);
        }
        let mut v = self.escutas.lock().unwrap();
        let recurso = Arc::new(());
        v.push(Arc::downgrade(&recurso));
        let sinal = Arc::new(Sinal { fila: Mutex::new(Some(VecDeque::new())), mudou: Condvar::new() });
        *self.atual.lock().unwrap() = Arc::downgrade(&sinal);
        Ok(Escuta { canal: v.len() + 4, _recurso: recurso, sinal })
    }

    fn publicar(&self, s: &Escuta, nome: &str, uuid: Uuid, l: &Limite) -> R<usize> {
        self.disponivel(l)?;
        if self.falhar_registro.load(Ordering::SeqCst) {
            return Err(Recusado);
        }
        self.registros.lock().unwrap().push((s.canal, nome.into(), uuid));
        let evento = self.ao_publicar.lock().unwrap().take();
        if let Some(evento) = evento {
            evento();
        }
        Ok(s.canal)
    }

    fn retirar(&self, canal: &usize, uuid: Uuid, l: &Limite) -> R<()> {
        self.disponivel(l)?;
        if self.falhar_retirada.load(Ordering::SeqCst) {
            return Err(Recusado);
        }
        self.retiradas.lock().unwrap().push((*canal, uuid));
        Ok(())
    }

    fn pareado(&self, aparelho: Aparelho, l: &Limite) -> R<bool> {
        self.disponivel(l)?;
        Ok(matches!(aparelho, A | B))
    }

    fn conectar(&self, aparelho: Aparelho, uuid: Uuid, autenticar: bool, l: &Limite) -> R<Contato> {
        self.disponivel(l)?;
        self.chamadas.lock().unwrap().push((aparelho, uuid, autenticar));
        if self.queda_ao_ligar.swap(false, Ordering::SeqCst) {
            return Err(Indisponivel);
        }
        let resposta = self.respostas.lock().unwrap().pop_front().ok_or(Recusado)?;
        let evento = self.ao_ligar.lock().unwrap().take();
        if let Some(evento) = evento {
            evento();
        }
        Ok(resposta)
    }

    fn aceitar(&self, sinal: Self::Espera, l: &Limite) -> R<Contato> {
        self.disponivel(l)?;
        let aviso = self.ao_esperar.lock().unwrap().take();
        if let Some(aviso) = aviso {
            let mut fila = sinal.fila.lock().unwrap();
            aviso.send(()).map_err(|_| Recusado)?;
            while fila.is_some() {
                fila = sinal.mudou.wait_timeout(fila, l.fatia()?).unwrap().0;
            }
            return Err(Indisponivel);
        }
        if self.queda_ao_aceitar.swap(false, Ordering::SeqCst) {
            return Err(Indisponivel);
        }
        let pausa = self.antes_de_aceitar.lock().unwrap().take();
        if let Some(pausa) = pausa {
            pausa();
        }
        let contato = sinal.fila.lock().unwrap().as_mut().ok_or(Indisponivel)?.pop_front().ok_or(PrazoVencido)?;
        let evento = self.ao_aceitar.lock().unwrap().take();
        if let Some(evento) = evento {
            evento();
        }
        Ok(contato)
    }
}

fn abrir(c: &str) -> (Arc<Sim>, Arc<Adaptador<Sim>>, Receptor<Sim>) {
    let api = Arc::new(Sim::default());
    let (a, r) = Adaptador::novo(api.clone());
    a.anunciar(limite()).expect(c);
    (api, Arc::new(a), r)
}

fn duplex(f: &mut Fluxo<Socket>, p: &Par, c: &str) {
    p.enviar(b"pedido");
    let mut b = [0; 6];
    f.read_exact(&mut b).expect(c);
    assert_eq!(&b, b"pedido", "{c}");
    f.write_all(b"resposta").expect(c);
    f.flush().expect(c);
    let mut d = p.dados.lock().unwrap();
    assert_eq!(d.saida.as_slice(), b"resposta", "{c}");
    d.saida.clear();
    assert_eq!(d.prazos, Some((Duration::from_millis(100), Duration::from_millis(100))), "{c}");
}

#[test]
fn anuncio() {
    let c = "BT2B_ANUNCIO";
    let (api, a, _) = abrir(c);
    a.anunciar(limite()).expect(c);
    assert_eq!(*api.registros.lock().unwrap(), [(5, "Rustinho".to_owned(), UUID)], "{c}");
    api.falhar_retirada.store(true, Ordering::SeqCst);
    assert_eq!(a.encerrar(limite()), Err(Recusado), "{c}");
    assert_eq!(a.conectar(A, limite(), Ok).err(), Some(Indisponivel), "{c}");
    api.falhar_retirada.store(false, Ordering::SeqCst);
    a.encerrar(limite()).expect(c);
    a.encerrar(limite()).expect(c);
    let retiradas = api.retiradas.lock().unwrap().clone();
    assert_eq!(retiradas, [(5, UUID)], "{c}");
    assert_eq!(a.anunciar(limite()), Err(Indisponivel), "{c}");
    assert!(api.escutas.lock().unwrap()[0].upgrade().is_none(), "{c}");
}

#[test]
fn saida() {
    let c = "BT2B_SAIDA";
    let (api, a, _) = abrir(c);
    assert_eq!(a.conectar(NOVO, limite(), Ok).err(), Some(AparelhoNaoPareado), "{c}");
    assert!(api.chamadas.lock().unwrap().is_empty(), "{c}");
    let outro = api.saida(B);
    assert_eq!(a.conectar(A, limite(), Ok).err(), Some(Recusado), "{c}");
    outro.fechado(c);
    let p = api.saida(A);
    let mut s = a.conectar(A, limite(), Ok).expect(c);
    assert_eq!(s.0, A, "{c}");
    assert_eq!(*api.chamadas.lock().unwrap(), [(A, UUID, true), (A, UUID, true)], "{c}");
    duplex(&mut s, &p, c);
    drop(s);
    p.fechado(c);
}

#[test]
fn entrada() {
    let c = "BT2B_ENTRADA";
    let (api, a, r) = abrir(c);
    let novo = api.entrada(NOVO);
    assert_eq!(a.aceitar(limite()), Err(AparelhoNaoPareado), "{c}");
    novo.fechado(c);
    let p = api.entrada(B);
    a.aceitar(limite()).expect(c);
    let mut s = r.receber(limite(), Ok).expect(c);
    assert_eq!(s.0, B, "{c}");
    duplex(&mut s, &p, c);
    drop(s);
    p.fechado(c);
}

#[test]
fn aprovacao_do_caixa() {
    let c = "BT2B_APROVACAO";
    let (api, a, r) = abrir(c);
    // A chamada que a BT4 ligará ao protocolo não autoriza a troca com
    // este caixa, embora o rádio esteja pareado. Nenhuma sessão é entregue.
    let tentativas = AtomicUsize::new(0);
    let recusar = |_: Fluxo<Socket>| -> R<()> {
        tentativas.fetch_add(1, Ordering::SeqCst);
        Err(Recusado)
    };
    let p = api.saida(A);
    assert_eq!(a.conectar(A, limite(), recusar), Err(Recusado), "{c}");
    p.fechado(c);
    let p = api.entrada(B);
    a.aceitar(limite()).expect(c);
    assert_eq!(r.receber(limite(), recusar), Err(Recusado), "{c}");
    p.fechado(c);
    assert_eq!(tentativas.load(Ordering::SeqCst), 2, "{c}");
    // A recusa precisa realmente cortar o enlace mesmo se a camada
    // superior guardar a ponta enquanto decide não aprovar a sessão.
    let mut retido = None;
    let p = api.saida(A);
    let resultado: R<()> = a.conectar(A, limite(), |fluxo| {
        retido = Some(fluxo);
        Err(Recusado)
    });
    assert_eq!(resultado, Err(Recusado), "{c}");
    p.fechado(c);
    assert!(retido.as_mut().expect(c).write_all(b"x").is_err(), "{c}");
}

#[test]
fn fila_limitada() {
    let c = "BT2B_FILA_LIMITADA";
    let (api, a, r) = abrir(c);
    let p = api.entrada(A);
    a.aceitar(limite()).expect(c);
    let q = api.entrada(B);
    a.aceitar(limite()).expect(c);
    let extra = api.entrada(B);
    assert_eq!(a.aceitar(limite()), Err(Recusado), "{c}");
    extra.fechado(c);
    assert_eq!(a.perdas(), Ok(1), "{c}");
    let s = r.receber(limite(), Ok).expect(c);
    assert_eq!(s.0, A, "{c}");
    drop(r);
    q.fechado(c);
    let tardio = api.entrada(B);
    assert_eq!(a.aceitar(limite()), Err(Recusado), "{c}");
    tardio.fechado(c);
    assert_eq!(a.perdas(), Ok(2), "{c}");
    drop(s);
    p.fechado(c);
}

#[test]
fn entrega() {
    let c = "BT2B_ENTREGA";
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let mut f = a.conectar(A, limite(), Ok).expect(c);
    let prazos = p.dados.lock().unwrap().prazos;
    assert_eq!(prazos, Some((Duration::from_millis(100), Duration::from_millis(100))), "{c}");
    duplex(&mut f, &p, c);
    assert_eq!(f.read(&mut [0; 3]).unwrap_err().kind(), ErrorKind::WouldBlock, "{c}");
    duplex(&mut f, &p, c);
    p.enviar(b"resto");
    p.dados.lock().unwrap().fim = true;
    let mut b = Vec::new();
    f.read_to_end(&mut b).expect(c);
    assert_eq!(b, b"resto", "{c}");
    p.fechado(c);
    let p = api.saida(B);
    p.dados.lock().unwrap().falhar_prazos = true;
    assert_eq!(a.conectar(B, limite(), Ok).err(), Some(Recusado), "{c}");
    p.fechado(c);
}

#[test]
fn cancelamento() {
    let c = "BT2B_CANCELAMENTO";
    let (api, a, r) = abrir(c);
    let parar = Arc::new(AtomicBool::new(true));
    let l = Limite { parar: parar.clone(), ..limite() };
    assert_eq!(a.conectar(A, l.clone(), Ok).err(), Some(Cancelado), "{c}");
    assert_eq!(r.receber(l.clone(), Ok).err(), Some(Cancelado), "{c}");
    parar.store(false, Ordering::SeqCst);
    let l0 = Limite { ate: Instant::now(), ..l.clone() };
    assert_eq!(a.conectar(A, l0.clone(), Ok).err(), Some(PrazoVencido), "{c}");
    assert_eq!(r.receber(l0, Ok).err(), Some(PrazoVencido), "{c}");
    assert!(api.chamadas.lock().unwrap().is_empty(), "{c}");
    let p = api.saida(A);
    let sinal = parar.clone();
    *api.ao_ligar.lock().unwrap() = Some(Box::new(move || sinal.store(true, Ordering::SeqCst)));
    assert_eq!(a.conectar(A, l, Ok).err(), Some(Cancelado), "{c}");
    p.fechado(c);
    let q = api.entrada(A);
    let expirou = Arc::new(AtomicBool::new(false));
    let sinal = expirou.clone();
    *api.ao_aceitar.lock().unwrap() = Some(Box::new(move || sinal.store(true, Ordering::SeqCst)));
    let t = Instant::now();
    let hora = move || if expirou.load(Ordering::SeqCst) { t + Duration::from_secs(2) } else { t };
    let l = Limite { agora: Arc::new(hora), ate: t + Duration::from_secs(1), parar: Arc::default() };
    assert_eq!(a.aceitar(l), Err(PrazoVencido), "{c}");
    q.fechado(c);
}

#[test]
fn desconexao() {
    let c = "BT2B_DESCONEXAO";
    let (api, a, r) = abrir(c);
    let p = api.entrada(A);
    a.aceitar(limite()).expect(c);
    let mut f = r.receber(limite(), Ok).expect(c);
    let q = api.saida(B);
    let mut g = a.conectar(B, limite(), Ok).expect(c);
    p.enviar(b"ultima");
    a.desligar(A).expect(c);
    p.fechado(c);
    let mut b = Vec::new();
    f.read_to_end(&mut b).expect(c);
    assert_eq!(b, b"ultima", "{c}");
    assert!(f.write_all(b"x").is_err(), "{c}");
    duplex(&mut g, &q, c);
    q.dados.lock().unwrap().erro = Some(ErrorKind::ConnectionReset);
    assert!(g.write_all(b"x").is_err(), "{c}");
    q.fechado(c);
}

#[test]
fn queda_do_servico() {
    let c = "BT2B_QUEDA_DO_SERVICO";
    let (api, a, r) = abrir(c);
    let p = api.saida(A);
    let mut f = a.conectar(A, limite(), Ok).expect(c);
    let q = api.entrada(B);
    a.aceitar(limite()).expect(c);
    let atrasado = api.saida(B);
    let outra = a.clone();
    *api.ao_ligar.lock().unwrap() = Some(Box::new(move || outra.queda().unwrap()));
    assert_eq!(a.conectar(B, limite(), Ok).err(), Some(Indisponivel), "{c}");
    atrasado.fechado(c);
    p.fechado(c);
    q.fechado(c);
    assert_eq!(f.read(&mut [0; 1]).expect(c), 0, "{c}");
    assert_eq!(r.receber(limite(), Ok).err(), Some(Indisponivel), "{c}");
    api.fora_do_ar.store(true, Ordering::SeqCst);
    assert_eq!(a.anunciar(limite()), Err(Indisponivel), "{c}");
    api.fora_do_ar.store(false, Ordering::SeqCst);
    a.anunciar(limite()).expect(c);
    let q = api.entrada(B);
    a.aceitar(limite()).expect(c);
    duplex(&mut r.receber(limite(), Ok).expect(c), &q, c);
    assert_eq!(api.registros.lock().unwrap().len(), 2, "{c}");
    a.encerrar(limite()).expect(c);
    q.fechado(c);
}

#[test]
fn envenenado() {
    let c = "BT2B_ENVENENADO";
    let (_, a, r) = abrir(c);
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| a.segurar_para_prova(|| panic!("prova"))));
    assert_eq!(a.perdas(), Err(Indisponivel), "{c}");
    assert_eq!(a.anunciar(limite()), Err(Indisponivel), "{c}");
    assert_eq!(a.conectar(A, limite(), Ok).err(), Some(Indisponivel), "{c}");
    assert_eq!(a.aceitar(limite()), Err(Indisponivel), "{c}");
    assert_eq!(r.receber(limite(), Ok).err(), Some(Indisponivel), "{c}");
    assert_eq!(a.desligar(A), Err(Indisponivel), "{c}");
    assert_eq!(a.encerrar(limite()), Err(Indisponivel), "{c}");
}

#[test]
fn sem_vazamento() {
    let c = "BT2B_SEM_VAZAMENTO";
    let (api, a, r) = abrir(c);
    let p = api.saida(A);
    let mut f = a.conectar(A, limite(), Ok).expect(c);
    p.dados.lock().unwrap().erro = Some(ErrorKind::ConnectionReset);
    assert_eq!(f.read(&mut [0; 2]).expect(c), 0, "{c}");
    p.fechado(c);
    assert!(p.objeto.upgrade().is_none(), "{c} objeto retido após erro");
    let q = api.entrada(B);
    a.aceitar(limite()).expect(c);
    a.encerrar(limite()).expect(c);
    q.fechado(c);
    assert_eq!(r.receber(limite(), Ok).err(), Some(Indisponivel), "{c}");
    let api = Arc::new(Sim::default());
    let (a, _r) = Adaptador::novo(api.clone());
    api.falhar_registro.store(true, Ordering::SeqCst);
    assert_eq!(a.anunciar(limite()), Err(Recusado), "{c}");
    assert!(api.escutas.lock().unwrap()[0].upgrade().is_none(), "{c}");
    api.falhar_registro.store(false, Ordering::SeqCst);
    a.anunciar(limite()).expect(c);
    let p = api.saida(A);
    let _retido = a.conectar(A, limite(), Ok).expect(c);
    drop(a);
    p.fechado(c);
    assert!(api.escutas.lock().unwrap().iter().all(|e| e.upgrade().is_none()), "{c}");
}

fn sem_aviso(c: &str, detectar: impl FnOnce(&Sim, &Adaptador<Sim>, &Receptor<Sim>) -> R<()>) {
    let (api, a, r) = abrir(c);
    let aberto = api.saida(A);
    let _fluxo = a.conectar(A, limite(), Ok).expect(c);
    let fila = api.entrada(B);
    a.aceitar(limite()).expect(c);
    assert_eq!(detectar(&api, &a, &r), Err(Indisponivel), "{c}");
    aberto.fechado(c);
    fila.fechado(c);
    assert!(api.escutas.lock().unwrap()[0].upgrade().is_none(), "{c} escuta ainda aberta");
    assert_eq!(r.receber(limite(), Ok).err(), Some(Indisponivel), "{c}");
    api.fora_do_ar.store(false, Ordering::SeqCst);
    let novo = api.saida(B);
    duplex(&mut a.conectar(B, limite(), Ok).expect(c), &novo, c);
    assert_eq!(api.registros.lock().unwrap().len(), 2, "{c}");
    assert!(api.escutas.lock().unwrap()[0].upgrade().is_none(), "{c}");
}

#[test]
fn queda_sem_aviso_anuncio() {
    sem_aviso("BT2B_QUEDA_SEM_AVISO_ANUNCIO", |api, a, _| {
        api.fora_do_ar.store(true, Ordering::SeqCst);
        a.anunciar(limite())
    });
}

#[test]
fn queda_sem_aviso_saida() {
    sem_aviso("BT2B_QUEDA_SEM_AVISO_SAIDA", |api, a, _| {
        api.queda_ao_ligar.store(true, Ordering::SeqCst);
        a.conectar(B, limite(), |_| Ok(()))
    });
}

#[test]
fn queda_sem_aviso_entrada() {
    sem_aviso("BT2B_QUEDA_SEM_AVISO_ENTRADA", |api, a, _| {
        api.queda_ao_aceitar.store(true, Ordering::SeqCst);
        a.aceitar(limite())
    });
}

#[test]
fn queda_sem_aviso_receptor() {
    sem_aviso("BT2B_QUEDA_SEM_AVISO_RECEPTOR", |api, _, r| {
        api.fora_do_ar.store(true, Ordering::SeqCst);
        r.receber(limite(), |_| Ok(()))
    });
}

#[test]
fn queda_na_publicacao() {
    let c = "BT2B_QUEDA_NA_PUBLICACAO";
    let api = Arc::new(Sim::default());
    let (a, r) = Adaptador::novo(api.clone());
    let a = Arc::new(a);
    let outro = a.clone();
    *api.ao_publicar.lock().unwrap() = Some(Box::new(move || outro.queda().expect(c)));
    assert_eq!(a.anunciar(limite()), Err(Indisponivel), "{c}");
    assert!(api.escutas.lock().unwrap()[0].upgrade().is_none(), "{c} escuta antiga");
    assert_eq!(r.receber(limite(), Ok).err(), Some(Indisponivel), "{c}");
    a.anunciar(limite()).expect(c);
    let retiradas = api.retiradas.lock().unwrap().clone();
    assert_eq!(retiradas, [(5, UUID)], "{c}");
    assert_eq!(api.registros.lock().unwrap().len(), 2, "{c}");
}

#[test]
fn enlace_vencido_leitura() {
    let c = "BT2B_ENLACE_VENCIDO_LEITURA";
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let mut fluxo = a.conectar(A, limite(), Ok).expect(c);
    p.enviar(b"recebido");
    p.dados.lock().unwrap().erro = Some(ErrorKind::TimedOut);
    let mut fim = Vec::new();
    fluxo.read_to_end(&mut fim).expect(c);
    assert_eq!(fim, b"recebido", "{c}");
    p.fechado(c);
}

#[test]
fn enlace_vencido_escrita() {
    let c = "BT2B_ENLACE_VENCIDO_ESCRITA";
    let (api, a, _) = abrir(c);
    let p = api.saida(B);
    let mut fluxo = a.conectar(B, limite(), Ok).expect(c);
    p.dados.lock().unwrap().erro = Some(ErrorKind::TimedOut);
    assert_eq!(fluxo.write_all(b"x").err().map(|e| e.kind()), Some(ErrorKind::TimedOut), "{c}");
    p.fechado(c);
}

#[test]
fn corte_durante_entrada() {
    let c = "BT2B_CORTE_DURANTE_ENTRADA";
    let (api, a, r) = abrir(c);
    let p = api.entrada(A);
    let outro = a.clone();
    *api.ao_aceitar.lock().unwrap() = Some(Box::new(move || outro.desligar(A).expect(c)));
    assert_eq!(a.aceitar(limite()), Err(Recusado), "{c}");
    p.fechado(c);
    // O corte não vale para a entrada em curso de outro aparelho.
    let q = api.entrada(B);
    let outro = a.clone();
    *api.ao_aceitar.lock().unwrap() = Some(Box::new(move || outro.desligar(A).expect(c)));
    a.aceitar(limite()).expect(c);
    let mut f = r.receber(limite(), Ok).expect(c);
    assert_eq!(f.0, B, "{c}");
    duplex(&mut f, &q, c);
    let novo = api.entrada(A);
    a.aceitar(limite()).expect(c);
    duplex(&mut r.receber(limite(), Ok).expect(c), &novo, c);
}

// O socket simulado espera o pedido de interrupção. Antes de devolver
// a leitura, o teste consulta o adaptador por uma outra linha de execução.
// Nenhum dos dois eventos depende de dormir por um intervalo fixo.
fn cortar_leitura(c: &'static str, corte: impl FnOnce(&Adaptador<Sim>) -> R<()>) {
    let (api, a, _r) = abrir(c);
    let p = api.saida(A);
    let mut fluxo = a.conectar(A, limite(), Ok).expect(c);
    let (entrou, lendo) = mpsc::channel();
    let (interromper, interrompido) = mpsc::channel();
    let (consulta, consultou) = mpsc::channel();
    let espera = Duration::from_millis(500);
    let outro = a.clone();
    p.dados.lock().unwrap().ao_interromper = Some(Box::new(move || {
        let _ = interromper.send(());
    }));
    p.dados.lock().unwrap().ao_ler = Some(Box::new(move || {
        entrou.send(()).expect(c);
        interrompido.recv_timeout(espera).map_err(|_| ErrorKind::WouldBlock)?;
        std::thread::spawn(move || {
            let _ = consulta.send(outro.perdas());
        });
        if consultou.recv_timeout(espera) != Ok(Ok(0)) {
            return Err(ErrorKind::WouldBlock.into());
        }
        Ok(0)
    }));
    let leitura = std::thread::spawn(move || fluxo.read(&mut [0]));
    lendo.recv_timeout(espera).expect(c);
    let inicio = Instant::now();
    corte(&a).expect(c);
    assert!(inicio.elapsed() < espera, "{c} corte demorou {:?}", inicio.elapsed());
    assert_eq!(leitura.join().expect(c).expect(c), 0, "{c}");
    p.fechado(c);
}

#[test]
fn corte_durante_leitura() {
    cortar_leitura("BT2B_CORTE_DURANTE_LEITURA", |a| a.desligar(A));
}

#[test]
fn queda_durante_leitura() {
    cortar_leitura("BT2B_QUEDA_DURANTE_LEITURA", |a| a.queda());
}

#[test]
fn encerramento_durante_leitura() {
    cortar_leitura("BT2B_ENCERRAMENTO_DURANTE_LEITURA", |a| a.encerrar(limite()));
}

#[test]
fn parada_durante_leitura() {
    let c = "BT2B_PARADA_DURANTE_LEITURA";
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let parar = Arc::new(AtomicBool::new(false));
    let sinal = parar.clone();
    p.dados.lock().unwrap().ao_ler = Some(Box::new(move || {
        sinal.store(true, Ordering::SeqCst);
        Err(ErrorKind::WouldBlock.into())
    }));
    let mut retido = None;
    let l = Limite { parar: parar.clone(), ..limite() };
    let resultado = a.conectar(A, l, |mut f| {
        assert_eq!(f.read(&mut [0]).err().map(|e| e.kind()), Some(ErrorKind::WouldBlock), "{c}");
        retido = Some(f);
        Ok(())
    });
    assert_eq!(resultado, Err(Cancelado), "{c}");
    p.fechado(c);
}

#[test]
fn recusa_na_entrada() {
    let c = "BT2B_RECUSA_NA_ENTRADA";
    let (api, a, r) = abrir(c);
    let p = api.entrada(A);
    a.aceitar(limite()).expect(c);
    let mut retido = None;
    let resultado: R<()> = r.receber(limite(), |f| {
        retido = Some(f);
        Err(Recusado)
    });
    assert_eq!(resultado, Err(Recusado), "{c}");
    p.fechado(c);
    assert!(retido.as_mut().expect(c).write_all(b"x").is_err(), "{c}");
}

fn saldo_da_autorizacao(c: &'static str, entrada: bool) {
    let (api, a, r) = abrir(c);
    let p = if entrada {
        let p = api.entrada(A);
        a.aceitar(limite()).expect(c);
        p
    } else {
        api.saida(A)
    };
    p.dados.lock().unwrap().esperar_sem_dados = true;
    let inicio = Instant::now();
    let teto = Duration::from_millis(20);
    let l = Limite { ate: inicio + teto, ..limite() };
    let aprovar = |mut f: Fluxo<Socket>| {
        f.write_all(b"x").expect(c);
        f.flush().expect(c);
        let escrita = p.dados.lock().unwrap().prazos.expect(c).1;
        let _ = f.read(&mut [0]);
        let leitura = p.dados.lock().unwrap().prazos.expect(c).0;
        assert!(leitura <= teto && escrita <= teto, "{c} leitura {leitura:?}, escrita {escrita:?}");
        Ok(f)
    };
    let resultado = if entrada { r.receber(l, aprovar) } else { a.conectar(A, l, aprovar) };
    assert!(inicio.elapsed() < Duration::from_millis(90), "{c} espera além do saldo");
    if let Ok(mut f) = resultado {
        p.dados.lock().unwrap().saida.clear();
        duplex(&mut f, &p, c);
    } else {
        assert_eq!(resultado.err(), Some(PrazoVencido), "{c}");
    }
    p.fechado(c);
}

#[test]
fn saldo_autorizacao_saida() {
    saldo_da_autorizacao("BT2B_SALDO_AUTORIZACAO_SAIDA", false);
}

#[test]
fn saldo_autorizacao_entrada() {
    saldo_da_autorizacao("BT2B_SALDO_AUTORIZACAO_ENTRADA", true);
}

fn aceite_pendente(c: &'static str, fim: bool) {
    let (api, a, r) = abrir(c);
    let antiga = api.entrada(A);
    let (entrou, inicio) = mpsc::channel();
    let (soltar, liberado) = mpsc::channel();
    let espera = Duration::from_secs(1);
    *api.ao_aceitar.lock().unwrap() = Some(Box::new(move || {
        entrou.send(()).expect(c);
        let _ = liberado.recv_timeout(espera);
    }));
    let outro = a.clone();
    let pendente = std::thread::spawn(move || outro.aceitar(limite()));
    inicio.recv_timeout(espera).expect(c);
    if fim {
        a.encerrar(limite()).expect(c);
    } else {
        a.queda().expect(c);
    }
    let solta = api.escutas.lock().unwrap()[0].upgrade().is_none();
    assert!(solta, "{c} escuta anterior continua viva");
    if fim {
        assert_eq!(a.anunciar(limite()), Err(Indisponivel), "{c}");
    } else {
        a.anunciar(limite()).expect(c);
        let nova = api.entrada(B);
        a.aceitar(limite()).expect(c);
        duplex(&mut r.receber(limite(), Ok).expect(c), &nova, c);
    }
    let _ = soltar.send(());
    assert_eq!(pendente.join().expect(c), Err(Indisponivel), "{c}");
    antiga.fechado(c);
}

#[test]
fn queda_com_aceite_pendente() {
    aceite_pendente("BT2B_QUEDA_COM_ACEITE_PENDENTE", false);
}

#[test]
fn fim_com_aceite_pendente() {
    aceite_pendente("BT2B_FIM_COM_ACEITE_PENDENTE", true);
}

#[test]
fn espera_da_escuta() {
    let c = "BT2B_ESPERA_DA_ESCUTA";
    for fim in [false, true] {
        let (api, a, _) = abrir(c);
        let (entrou, inicio) = mpsc::channel();
        let (saiu, retorno) = mpsc::channel();
        *api.ao_esperar.lock().unwrap() = Some(entrou);
        let outra = a.clone();
        let aguarda = std::thread::spawn(move || {
            let _ = saiu.send(outra.aceitar(limite()));
        });
        inicio.recv_timeout(Duration::from_secs(1)).expect(c);
        if fim {
            a.encerrar(limite()).expect(c);
        } else {
            a.queda().expect(c);
        }
        assert_eq!(retorno.recv_timeout(Duration::from_millis(500)), Ok(Err(Indisponivel)), "{c}");
        aguarda.join().expect(c);
    }
}

fn prazo_de_corte(c: &'static str, cancelar: bool) {
    let (api, a, _r) = abrir(c);
    let (inicio, lendo) = mpsc::channel();
    let (sinal, sinais) = mpsc::channel();
    let mut leituras = Vec::new();
    let parar = Arc::new(AtomicBool::new(false));
    for aparelho in [A, B] {
        let p = api.saida(aparelho);
        let mut f = a.conectar(aparelho, limite(), Ok).expect(c);
        let sinal = sinal.clone();
        let parada = parar.clone();
        p.dados.lock().unwrap().ao_interromper = Some(Box::new(move || {
            if cancelar {
                parada.store(true, Ordering::Release);
            }
            let _ = sinal.send(aparelho);
        }));
        let (soltar, liberado) = mpsc::channel();
        let inicio = inicio.clone();
        p.dados.lock().unwrap().ao_ler = Some(Box::new(move || {
            inicio.send(()).expect(c);
            let _ = liberado.recv_timeout(Duration::from_millis(500));
            Err(ErrorKind::WouldBlock.into())
        }));
        let leitura = std::thread::spawn(move || {
            let _ = f.read(&mut [0]);
            f
        });
        leituras.push((p, soltar, leitura));
    }
    for _ in 0..2 {
        lendo.recv_timeout(Duration::from_secs(1)).expect(c);
    }
    let inicio = Instant::now();
    let prazo = if cancelar { Duration::from_secs(1) } else { Duration::from_millis(20) };
    let resultado = a.encerrar(Limite { parar: parar.clone(), ate: inicio + prazo, ..limite() });
    let tempo = inicio.elapsed();
    let recebidos = sinais.try_iter().count();
    for (p, soltar, leitura) in leituras {
        let _ = soltar.send(());
        let mut f = leitura.join().expect(c);
        p.fechado(c);
        assert!(p.objeto.upgrade().is_none(), "{c} objeto retido após a leitura");
        assert!(f.write_all(b"x").is_err(), "{c}");
    }
    assert!(tempo < Duration::from_millis(200), "{c} demorou {tempo:?}");
    assert_eq!(recebidos, 2, "{c}");
    assert_eq!(resultado, Err(if cancelar { Cancelado } else { PrazoVencido }), "{c}");
    a.encerrar(limite()).expect(c);
    assert_eq!(api.retiradas.lock().unwrap().len(), 1, "{c}");
}

#[test]
fn corte_com_prazo() {
    prazo_de_corte("BT2B_CORTE_COM_PRAZO", false);
}

#[test]
fn corte_com_cancelamento() {
    prazo_de_corte("BT2B_CORTE_COM_CANCELAMENTO", true);
}

#[test]
fn leitura_durante_recolhimento() {
    let c = "BT2B_LEITURA_DURANTE_RECOLHIMENTO";
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let mut f = a.conectar(A, limite(), Ok).expect(c);
    p.enviar(b"ultimos");
    let (inicio, recolhendo) = mpsc::channel();
    let (soltar, liberado) = mpsc::channel();
    p.dados.lock().unwrap().ao_recolher = Some(Box::new(move || {
        inicio.send(()).expect(c);
        let _ = liberado.recv_timeout(Duration::from_millis(500));
    }));
    let outro = a.clone();
    let corte = std::thread::spawn(move || outro.desligar(A));
    recolhendo.recv_timeout(Duration::from_secs(1)).expect(c);
    let durante = f.read(&mut [0]);
    let _ = soltar.send(());
    corte.join().expect(c).expect(c);
    assert_eq!(durante.err().map(|e| e.kind()), Some(ErrorKind::WouldBlock), "{c} fim de fluxo prematuro");
    let mut dados = Vec::new();
    f.read_to_end(&mut dados).expect(c);
    assert_eq!(dados, b"ultimos", "{c}");
    p.fechado(c);
}

#[test]
fn parada_ao_preparar_escrita() {
    let c = "BT2B_PARADA_AO_PREPARAR_ESCRITA";
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let l = limite();
    let sinal = l.parar.clone();
    let resultado = a.conectar(A, l, |mut f| {
        p.dados.lock().unwrap().ao_configurar = Some(Box::new(move || sinal.store(true, Ordering::Release)));
        let _ = f.write_all(b"x");
        Ok(())
    });
    assert_eq!(resultado, Err(Cancelado), "{c}");
    let saiu = p.dados.lock().unwrap().saida.clone();
    assert!(saiu.is_empty(), "{c} escreveu após parada");
    p.fechado(c);
}

// O preparo gasta 17 dos 20 ms do quadro. Mede-se o prazo no instante
// da chamada ao sistema. O relógio controlado elimina a tolerância da CPU.
fn saldo_depois_do_preparo(c: &'static str, operacao: impl FnOnce(&mut Fluxo<Socket>)) {
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let t = Instant::now();
    let relogio = Arc::new(AtomicBool::new(false));
    let avancou = relogio.clone();
    let agora = move || {
        if avancou.load(Ordering::Acquire) {
            t + Duration::from_millis(17)
        } else {
            t
        }
    };
    let l = Limite { ate: t + Duration::from_millis(20), agora: Arc::new(agora), ..limite() };
    let mut fluxo = a
        .conectar(A, l, |mut f| {
            p.dados.lock().unwrap().ao_configurar = Some(Box::new(move || relogio.store(true, Ordering::Release)));
            operacao(&mut f);
            let (ler, escrever) = p.dados.lock().unwrap().prazos.expect(c);
            let saldo = Duration::from_millis(3);
            assert_eq!((ler, escrever), (saldo, saldo), "{c} calculou antes do preparo");
            Ok(f)
        })
        .expect(c);
    p.dados.lock().unwrap().saida.clear();
    duplex(&mut fluxo, &p, c);
}

#[test]
fn preparo_da_leitura() {
    let c = "BT2B_PREPARO_DA_LEITURA";
    saldo_depois_do_preparo(c, |f| {
        assert_eq!(f.read(&mut [0]).err().map(|e| e.kind()), Some(ErrorKind::WouldBlock), "{c}")
    });
}

#[test]
fn preparo_da_escrita() {
    let c = "BT2B_PREPARO_DA_ESCRITA";
    saldo_depois_do_preparo(c, |f| f.write_all(b"x").expect(c));
}

#[test]
fn preparo_da_descarga() {
    let c = "BT2B_PREPARO_DA_DESCARGA";
    saldo_depois_do_preparo(c, |f| f.flush().expect(c));
}

// O sistema já recebeu o sinal de encerramento, mas demora para entregar
// os últimos bytes. A espera do chamador tem de acabar antes da liberação
// do provedor, inclusive se não havia E/S em andamento.
fn recolhimento_lento(c: &'static str, cancelar: bool) {
    let (api, a, _) = abrir(c);
    let p = api.saida(A);
    let mut f = a.conectar(A, limite(), Ok).expect(c);
    let (soltar, liberar) = mpsc::channel();
    let (entrou, recolhendo) = mpsc::channel();
    let (retorno, resposta) = mpsc::channel();
    p.enviar(b"antes do corte");
    p.dados.lock().unwrap().ao_recolher = Some(Box::new(move || {
        let _ = entrou.send(());
        let _ = liberar.recv_timeout(Duration::from_secs(1));
    }));
    let l = Limite {
        ate: Instant::now() + if cancelar { Duration::from_secs(2) } else { Duration::from_millis(20) },
        ..limite()
    };
    let sinal = l.parar.clone();
    let outro = a.clone();
    let trabalho = std::thread::spawn(move || {
        let _ = retorno.send(outro.encerrar(l));
    });
    recolhendo.recv_timeout(Duration::from_millis(500)).expect(c);
    if cancelar {
        sinal.store(true, Ordering::Release);
    }
    let resultado = resposta.recv_timeout(Duration::from_millis(200));
    let fechado = p.recurso.upgrade().is_none();
    let escrita = f.write_all(b"x");
    let leitura = f.read(&mut [0]);
    let _ = soltar.send(());
    trabalho.join().expect(c);
    assert_eq!(resultado, Ok(Err(if cancelar { Cancelado } else { PrazoVencido })), "{c} esperou o provedor");
    assert!(fechado, "{c} recurso ainda aberto no fim da espera");
    assert!(escrita.is_err(), "{c}");
    assert_eq!(leitura.err().map(|e| e.kind()), Some(ErrorKind::WouldBlock), "{c}");
    a.encerrar(limite()).expect(c);
    let mut dados = Vec::new();
    f.read_to_end(&mut dados).expect(c);
    assert_eq!(dados, b"antes do corte", "{c}");
    assert!(p.objeto.upgrade().is_none(), "{c} objeto retido após o recolhimento");
    assert_eq!(api.retiradas.lock().unwrap().len(), 1, "{c}");
}

#[test]
fn prazo_no_recolhimento() {
    recolhimento_lento("BT2B_PRAZO_NO_RECOLHIMENTO", false);
}

#[test]
fn parada_no_recolhimento() {
    recolhimento_lento("BT2B_PARADA_NO_RECOLHIMENTO", true);
}

// O aceite anterior já entrou no provedor, mas ainda não tirou um
// contato da fila. Ele só prossegue depois da chegada do novo caixa.
#[test]
fn espera_antiga_antes_da_fila() {
    let c = "BT2B_ESPERA_ANTIGA_ANTES_DA_FILA";
    let (api, a, r) = abrir(c);
    let (pausa, aguardando) = mpsc::channel();
    let (liberar, continuar) = mpsc::channel();
    *api.antes_de_aceitar.lock().unwrap() = Some(Box::new(move || {
        pausa.send(()).expect(c);
        continuar.recv_timeout(Duration::from_secs(1)).expect(c);
    }));
    let outro = a.clone();
    let antigo = std::thread::spawn(move || outro.aceitar(limite()));
    aguardando.recv_timeout(Duration::from_secs(1)).expect(c);
    a.queda().expect(c);
    a.anunciar(limite()).expect(c);
    let novo = api.entrada(B);
    liberar.send(()).expect(c);
    assert_eq!(antigo.join().expect(c), Err(Indisponivel), "{c}");
    assert!(novo.recurso.upgrade().is_some(), "{c} a espera anterior tomou o contato novo");
    a.aceitar(limite()).expect(c);
    let mut fluxo = r.receber(limite(), Ok).expect(c);
    assert_eq!(fluxo.0, B, "{c}");
    duplex(&mut fluxo, &novo, c);
}

#[test]
fn fila_do_anuncio_anterior() {
    let c = "BT2B_FILA_DO_ANUNCIO_ANTERIOR";
    let (api, a, r) = abrir(c);
    let antigo = api.entrada(A);
    a.queda().expect(c);
    antigo.fechado(c);
    a.anunciar(limite()).expect(c);
    let novo = api.entrada(B);
    a.aceitar(limite()).expect(c);
    let mut fluxo = r.receber(limite(), Ok).expect(c);
    assert_eq!(fluxo.0, B, "{c}");
    duplex(&mut fluxo, &novo, c);
}

#[derive(Clone, Copy)]
enum Falha {
    Leitura,
    Escrita,
    PreparoVencido,
}

// Forçar o erro dentro da E/S, quando o socket não está com a ponta.
// A coleta dos últimos bytes só é liberada depois de observar o prazo.
fn demora_depois_do_erro(c: &'static str, falha: Falha) {
    let (api, a, r) = abrir(c);
    let entrada = matches!(falha, Falha::Escrita);
    let p = if entrada {
        let p = api.entrada(A);
        a.aceitar(limite()).expect(c);
        p
    } else {
        api.saida(A)
    };
    let (inicio, recolhendo) = mpsc::channel();
    let (liberar, continuar) = mpsc::channel();
    let (saida, resposta) = mpsc::channel();
    let (consultar, consultas) = mpsc::channel();
    let em_coleta = Arc::new(AtomicBool::new(false));
    let coletando = em_coleta.clone();
    p.dados.lock().unwrap().ao_recolher = Some(Box::new(move || {
        coletando.store(true, Ordering::Release);
        let _ = inicio.send(());
        let _ = continuar.recv_timeout(Duration::from_secs(1));
    }));
    p.enviar(b"pendente");
    let parar = Arc::new(AtomicBool::new(false));
    let sinal = parar.clone();
    let outro = a.clone();
    let dados = p.dados.clone();
    let recurso = p.recurso.clone();
    let tarefa = std::thread::spawn(move || {
        let inicio = Instant::now();
        let prazo = if entrada { Duration::from_secs(2) } else { Duration::from_millis(20) };
        let fim = inicio + prazo;
        let venceu = Arc::new(AtomicBool::new(false));
        let tempo = venceu.clone();
        let na_operacao = Arc::new(AtomicBool::new(true));
        let dentro = na_operacao.clone();
        let agora = Arc::new(move || {
            if entrada && em_coleta.load(Ordering::Acquire) && dentro.load(Ordering::Acquire) {
                let _ = consultar.send(());
            }
            if tempo.load(Ordering::Acquire) {
                fim
            } else {
                Instant::now()
            }
        });
        let l = Limite { parar: sinal, ate: fim, agora };
        let mut retido = None;
        let mut solto_na_operacao = false;
        let autorizar = |mut f: Fluxo<Socket>| {
            match falha {
                Falha::Leitura => {
                    dados.lock().unwrap().erro = Some(ErrorKind::ConnectionReset);
                    let _ = f.read(&mut [0]);
                }
                Falha::Escrita => {
                    dados.lock().unwrap().erro = Some(ErrorKind::BrokenPipe);
                    let _ = f.write_all(b"x");
                }
                Falha::PreparoVencido => {
                    dados.lock().unwrap().ao_configurar = Some(Box::new(move || venceu.store(true, Ordering::Release)));
                    let _ = f.flush();
                }
            }
            na_operacao.store(false, Ordering::Release);
            solto_na_operacao = recurso.upgrade().is_none();
            retido = Some(f);
            Ok(())
        };
        let resultado = if entrada { r.receber(l, autorizar) } else { outro.conectar(A, l, autorizar) };
        let _ = saida.send(resultado);
        (retido, solto_na_operacao)
    });
    recolhendo.recv_timeout(Duration::from_millis(500)).expect(c);
    // Uma consulta posterior ao retorno da E/S, já na verificação
    // da sessão, não comprova que a espera usa o orçamento correto.
    let consultou = !entrada || consultas.recv_timeout(Duration::from_millis(500)).is_ok();
    if entrada {
        parar.store(true, Ordering::Release);
    }
    let resultado = resposta.recv_timeout(Duration::from_millis(200));
    let cortado = p.recurso.upgrade().is_none();
    let _ = liberar.send(());
    let (retido, solto_na_operacao) = tarefa.join().expect(c);
    let mut f = retido.expect(c);
    let esperado = if entrada { Cancelado } else { PrazoVencido };
    assert!(consultou, "{c} a espera ignorou o relógio da autorização");
    assert_eq!(resultado, Ok(Err(esperado)), "{c} coleta bloqueou a autorização");
    assert!(solto_na_operacao, "{c} o recurso só foi liberado ao sair da autorização");
    assert!(cortado, "{c} recurso aberto além do prazo");
    a.encerrar(limite()).expect(c);
    assert!(p.objeto.upgrade().is_none(), "{c} objeto retido");
    assert!(f.write_all(b"x").is_err(), "{c}");
    let mut b = Vec::new();
    f.read_to_end(&mut b).expect(c);
    assert_eq!(b, b"pendente", "{c}");
}

#[test]
fn prazo_apos_erro_de_leitura() {
    demora_depois_do_erro("BT2B_PRAZO_APOS_ERRO_DE_LEITURA", Falha::Leitura);
}

#[test]
fn parada_apos_erro_de_escrita() {
    demora_depois_do_erro("BT2B_PARADA_APOS_ERRO_DE_ESCRITA", Falha::Escrita);
}

#[test]
fn recolher_sem_saldo() {
    demora_depois_do_erro("BT2B_RECOLHER_SEM_SALDO", Falha::PreparoVencido);
}
