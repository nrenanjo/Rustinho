//! O adaptador Bluetooth do Linux (BlueZ), atrás do trait `Barramento`.
//!
//! Aqui ficam as regras. A ligação de verdade com o serviço só traduz chamadas.
//! Aparelho pareado não é caixa aprovado: quem libera a troca é o Rustinho, por
//! cima deste fluxo.

use std::collections::{HashMap, VecDeque};
use std::io::{self, ErrorKind, Read, Write};
use std::net::Shutdown;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Erro {
    Indisponivel,
    Cancelado,
    PrazoVencido,
    AparelhoNaoPareado,
    Recusado,
}
use Erro::*;

pub type R<T> = Result<T, Erro>;
pub type Resposta = Box<dyn FnOnce(R<()>) + Send>;
pub type Propriedades = HashMap<String, u16>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opcoes {
    pub nome: &'static str,
    pub papel: Option<&'static str>,
    pub autenticar: Option<bool>,
    pub autorizar: Option<bool>,
    pub automatico: bool,
    pub canal: Option<u16>,
}

/// De onde vêm as horas. As provas passam um relógio que anda por consulta, para
/// contar passos em vez do tempo da máquina.
pub type Relogio = Arc<dyn Fn() -> Instant + Send + Sync>;

#[derive(Clone, Copy)]
pub struct Limite<'a> {
    parar: &'a AtomicBool,
    ate: Instant,
    relogio: &'a Relogio,
}

impl Limite<'_> {
    pub fn fatia(self) -> R<Duration> {
        if self.parar.load(Ordering::Acquire) {
            return Err(Cancelado);
        }
        let restante = self.ate.saturating_duration_since((self.relogio)());
        if restante.is_zero() {
            return Err(PrazoVencido);
        }
        Ok(restante.min(FATIA))
    }
}

static SEM_PARADA: AtomicBool = AtomicBool::new(false);

/// O que o adaptador usa do BlueZ. `tem_dono` consulta o estado local. Toda
/// espera usa `fatia()` do mesmo limite.
///
/// Como os erros do serviço entram aqui:
/// - `NotReady` (adaptador desligado) e serviço ausente: `Indisponivel`;
/// - `AlreadyExists` e `NotPermitted` (UUID já registrado por outro programa),
///   `InProgress`, `NotAvailable`, `Failed` e os demais: `Recusado`.
///
/// O aviso de `troca_dono` pode chegar em qualquer ordem em relação a `tem_dono`
/// e às respostas. Nenhuma destas chamadas pode entrar em pânico: a marca de "em
/// curso" só sai quando elas voltam.
pub trait Barramento {
    fn tem_dono(&self) -> bool;

    /// Com `Err`, o registro pode ter ficado no serviço. A tentativa seguinte o
    /// retira antes de registrar.
    fn registrar(&self, caminho: &str, uuid: &str, op: Opcoes, perfil: Perfil, l: Limite<'_>) -> R<()>;

    /// `Ok` diz que não há registro nosso neste caminho. Por isso `DoesNotExist`
    /// também é `Ok`: numa queda, quem o tirou foi o próprio serviço.
    fn cancelar(&self, caminho: &str, l: Limite<'_>) -> R<()>;

    /// `Device1.Paired`; aparelho desconhecido é `false`. O `ConnectProfile` não
    /// confere isso nem tem erro para isso: com um aparelho não pareado, o
    /// sistema abriria a janela de pareamento dele.
    fn pareado(&self, aparelho: &str, l: Limite<'_>) -> R<bool>;

    /// `Err` indica que nada ficou em voo; após o envio, concluir sempre por
    /// `fim`. Numa ligação nova, `NewConnection` termina antes de `fim`. Se o
    /// aparelho já está ligado, o BlueZ responde com sucesso, sem `NewConnection`.
    fn connect_profile(&self, aparelho: &str, uuid: &str, fim: Resposta, l: Limite<'_>) -> R<()>;
}

const UUID: &str = "930c9a70-0498-407b-9521-ff88bbf88ab9";
const CAMINHO: &str = "/br/rustinho/Perfil";
const OP: Opcoes = Opcoes {
    nome: "Rustinho",
    papel: None,
    autenticar: Some(true),
    autorizar: Some(false),
    automatico: false,
    canal: Some(0),
};
const IO: Duration = Duration::from_millis(100);
const LIMITE: usize = 2;
const FATIA: Duration = Duration::from_millis(10);
const PADRAO: Duration = Duration::from_secs(2);

/// O erro diz que a ligação acabou? Prazo vencido chega como `WouldBlock`; aqui,
/// `TimedOut` é queda do enlace.
pub fn definitivo(erro: ErrorKind) -> bool {
    !matches!(erro, ErrorKind::WouldBlock | ErrorKind::Interrupted)
}

/// O descritor e o que já tinha chegado quando ele foi solto. A leitura inteira
/// acontece com `sobra` presa, para o resto entrar depois do que já foi lido.
#[derive(Default)]
struct Ponta {
    sobra: Mutex<VecDeque<u8>>,
    socket: Mutex<Option<Arc<UnixStream>>>,
}

fn tomar<T>(trava: &Mutex<T>) -> MutexGuard<'_, T> {
    match trava.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

impl Ponta {
    fn socket(&self) -> Option<Arc<UnixStream>> {
        tomar(&self.socket).clone()
    }

    /// Corta a ligação, guarda o que já tinha chegado e solta o descritor.
    fn desligar(&self) {
        let Some(s) = self.socket() else { return };
        // Primeiro o corte: nada mais entra, então a cópia tem fim, e quem estiver lendo
        // volta, no mais tardar, no prazo da leitura.
        let _ = s.shutdown(Shutdown::Both);
        let mut sobra = tomar(&self.sobra);
        let mut bloco = [0; 512];
        loop {
            match (&*s).read(&mut bloco) {
                Ok(n @ 1..) => sobra.extend(&bloco[..n]),
                Err(e) if e.kind() == ErrorKind::Interrupted => (),
                _ => break,
            }
        }
        tomar(&self.socket).take();
    }
}

pub struct Fluxo(pub String, Arc<Ponta>);

impl Drop for Fluxo {
    fn drop(&mut self) {
        self.1.desligar();
    }
}

impl Fluxo {
    fn socket(&self) -> io::Result<Arc<UnixStream>> {
        self.1.socket().ok_or(ErrorKind::NotConnected.into())
    }

    pub fn prazos(&self) -> io::Result<(Option<Duration>, Option<Duration>)> {
        let s = self.socket()?;
        Ok((s.read_timeout()?, s.write_timeout()?))
    }
}

// O RFCOMM avisa a queda da ligação com um erro, e uma vez só; dali em diante a
// leitura apenas venceria o prazo. Por isso o primeiro erro definitivo, na leitura
// ou na escrita, já solta o descritor. O fim de fluxo só aparece depois de entregue
// tudo o que tinha chegado, seja quem for que cortou a ligação.
impl Read for Fluxo {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let mut sobra = tomar(&self.1.sobra);
        if let Some(s) = self.1.socket() {
            match (&*s).read(b) {
                Err(e) if definitivo(e.kind()) => (),
                r => return r,
            }
            drop(sobra);
            self.1.desligar();
            sobra = tomar(&self.1.sobra);
        }
        sobra.read(b)
    }
}

impl Write for Fluxo {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let r = self.socket().and_then(|s| (&*s).write(b));
        if r.as_ref().is_err_and(|e| definitivo(e.kind())) {
            self.1.desligar();
        }
        r
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket().map(|_| ())
    }
}

#[derive(Default)]
struct Pedido {
    id: u64,
    desistiu: bool,
    resposta: Option<R<()>>,
    fluxo: Option<Fluxo>,
}

#[derive(Default)]
struct Estado {
    geracao: u64,
    proximo: u64,
    ativo: bool,
    registrando: bool,
    retirando: bool,
    /// Pode haver no serviço um registro nosso que não é o ativo.
    resto: bool,
    fim: bool,
    perdas: usize,
    fila: Option<VecDeque<Fluxo>>,
    pedidos: HashMap<String, Pedido>,
    abertos: Vec<(String, Weak<Ponta>)>,
}

impl Estado {
    fn fechar(&mut self, alvo: Option<&str>) {
        let inclui = |d: &str| alvo.is_none_or(|a| a == d);
        self.abertos.retain(|(d, fraca)| {
            let Some(ponta) = fraca.upgrade() else { return false };
            if !inclui(d) {
                return true;
            }
            ponta.desligar();
            false
        });
        if let Some(fila) = &mut self.fila {
            fila.retain(|f| !inclui(&f.0));
        }
        self.pedidos.retain(|d, _| !inclui(d));
    }

    /// `registrando` e `retirando` ficam: só quem marcou sabe quando a chamada voltou.
    fn invalidar(&mut self) {
        self.geracao = self.geracao.wrapping_add(1);
        // O aviso pode vir atrasado, com o registro já feito no serviço que voltou.
        self.resto |= self.ativo;
        self.ativo = false;
        self.fechar(None);
    }
}

#[derive(Clone)]
pub struct Adaptador(Arc<(Mutex<Estado>, Condvar, Relogio)>);
#[derive(Clone)]
pub struct Perfil(Adaptador, u64);
pub struct Receptor(Adaptador);

impl Adaptador {
    /// Um só por programa: o caminho do perfil é fixo, e quem registra retira o que ficou nele.
    pub fn novo(relogio: Relogio) -> (Self, Receptor) {
        let e = Estado { fila: Some(VecDeque::new()), ..Estado::default() };
        let a = Self(Arc::new((Mutex::new(e), Condvar::new(), relogio)));
        (a.clone(), Receptor(a))
    }

    /// Os prazos de `conectar` e de `receber` são contados por este relógio.
    pub fn agora(&self) -> Instant {
        (self.0 .2)()
    }

    fn padrao(&self) -> Limite<'_> {
        Limite { parar: &SEM_PARADA, ate: self.agora() + PADRAO, relogio: &self.0 .2 }
    }

    fn estado(&self) -> R<MutexGuard<'_, Estado>> {
        self.0 .0.lock().map_err(|p| {
            p.into_inner().invalidar();
            Indisponivel
        })
    }

    fn avisar(&self) {
        self.0 .1.notify_all();
    }

    fn esperar<'a>(&self, e: MutexGuard<'a, Estado>, ate: Instant) -> R<MutexGuard<'a, Estado>> {
        let tempo = ate.saturating_duration_since(self.agora()).min(FATIA);
        self.0 .1.wait_timeout(e, tempo).map(|p| p.0).map_err(|_| Indisponivel)
    }

    pub fn perdas(&self) -> R<usize> {
        Ok(self.estado()?.perdas)
    }

    pub fn anunciar(&self, b: &dyn Barramento) -> R<()> {
        self.anunciar_ate(b, self.padrao())
    }

    fn anunciar_ate(&self, b: &dyn Barramento, limite: Limite<'_>) -> R<()> {
        limite.fatia()?;
        if !b.tem_dono() {
            self.troca_dono()?;
            return Err(Indisponivel);
        }
        let mut e = self.estado()?;
        if e.fim {
            return Err(Indisponivel);
        }
        if e.ativo {
            return Ok(());
        }
        if e.registrando {
            return Err(Recusado);
        }
        e.registrando = true;
        let resto = std::mem::replace(&mut e.resto, true);
        let g = e.geracao;
        drop(e);
        if resto {
            // Se ele não sair, `registrar` recusa e a próxima tentativa repete a retirada.
            let _ = b.cancelar(CAMINHO, limite);
        }
        let r = b.registrar(CAMINHO, UUID, OP, Perfil(self.clone(), g), limite);
        let mut e = self.estado()?;
        e.registrando = false;
        r?;
        e.ativo = e.geracao == g;
        e.resto = !e.ativo;
        if e.resto || e.fim {
            // O encerramento concorrente recebeu Recusado e deve repetir.
            return Err(Indisponivel);
        }
        limite.fatia().map(|_| ())
    }

    pub fn troca_dono(&self) -> R<()> {
        self.estado()?.invalidar();
        self.avisar();
        Ok(())
    }

    pub fn encerrar(&self, b: &dyn Barramento) -> R<()> {
        let mut e = self.estado()?;
        e.fim = true;
        e.fechar(None);
        self.avisar();
        if e.registrando || e.retirando {
            return Err(Recusado);
        }
        if e.ativo || e.resto {
            e.retirando = true;
            drop(e);
            // Sem o serviço não há registro a retirar.
            let resultado = if b.tem_dono() { b.cancelar(CAMINHO, self.padrao()) } else { Ok(()) };
            let mut e = self.estado()?;
            e.retirando = false;
            resultado?;
            e.ativo = false;
            e.resto = false;
        }
        Ok(())
    }

    pub fn conectar(&self, b: &dyn Barramento, d: &str, parar: &AtomicBool, ate: Instant) -> R<Fluxo> {
        self.estado().map(drop)?;
        let limite = Limite { parar, ate, relogio: &self.0 .2 };
        self.anunciar_ate(b, limite)?;
        if !b.pareado(d, limite)? {
            return Err(AparelhoNaoPareado);
        }
        let mut e = self.estado()?;
        if e.fim || !e.ativo {
            return Err(Indisponivel);
        }
        if e.pedidos.contains_key(d) {
            return Err(Recusado);
        }
        e.proximo = e.proximo.wrapping_add(1);
        let id = e.proximo;
        let g = e.geracao;
        e.pedidos.insert(d.to_owned(), Pedido { id, ..Pedido::default() });
        drop(e);

        let a = self.clone();
        let nome = d.to_owned();
        let fim = Box::new(move |r| {
            if let Ok(mut e) = a.estado() {
                if let Some(p) = e.pedidos.get_mut(&nome).filter(|p| p.id == id) {
                    if p.desistiu {
                        e.pedidos.remove(&nome);
                    } else {
                        p.resposta = Some(r);
                    }
                    a.avisar();
                }
            }
        });
        let inicio = limite.fatia().and_then(|_| b.connect_profile(d, UUID, fim, limite));
        let mut e = self.estado()?;
        loop {
            if g != e.geracao || e.fim {
                return Err(Indisponivel);
            }
            let p = e.pedidos.get_mut(d).filter(|p| p.id == id).ok_or(Recusado)?;
            if let Err(erro) = inicio {
                e.pedidos.remove(d);
                return Err(erro);
            }
            let cancelado = parar.load(Ordering::Acquire);
            if cancelado || self.agora() >= ate {
                // Reservar o aparelho até a resposta evita desviar um fd tardio para a fila.
                p.desistiu = true;
                p.fluxo.take();
                if p.resposta.is_some() {
                    e.pedidos.remove(d);
                }
                return Err(if cancelado { Cancelado } else { PrazoVencido });
            }
            if let Some(r) = p.resposta {
                let fluxo = p.fluxo.take();
                e.pedidos.remove(d);
                r?;
                return fluxo.ok_or(Recusado);
            }
            e = self.esperar(e, ate)?;
        }
    }

    // Exceção exclusiva da bancada.
    pub(crate) fn envenenar_para_prova(&self) {
        let a = self.clone();
        if let Ok(t) = std::thread::Builder::new().spawn(move || {
            if let Ok(_guarda) = a.estado() {
                panic!("prova de trava");
            }
        }) {
            let _ = t.join();
        }
    }
}

impl Perfil {
    pub fn nova(&self, d: &str, fd: OwnedFd, _props: Propriedades) -> R<()> {
        let mut e = self.0.estado()?;
        let s = UnixStream::from(fd);
        let pedido = e.pedidos.get(d);
        let erro = match pedido {
            _ if e.fim => Some(Indisponivel),
            _ if !e.ativo || e.geracao != self.1 => Some(Indisponivel),
            Some(p) if p.desistiu => Some(Cancelado),
            Some(p) if p.fluxo.is_some() => Some(Recusado),
            None if e.fila.is_none() => Some(Recusado),
            None if e.fila.as_ref().is_some_and(|q| q.len() >= LIMITE) => Some(Recusado),
            _ => None,
        };
        if let Some(erro) = erro {
            e.perdas = e.perdas.saturating_add(1);
            return Err(erro);
        }
        // O BlueZ entrega o descritor sem bloqueio; os prazos só valem com bloqueio.
        s.set_nonblocking(false).map_err(|_| Recusado)?;
        s.set_read_timeout(Some(IO)).map_err(|_| Recusado)?;
        s.set_write_timeout(Some(IO)).map_err(|_| Recusado)?;
        let f = Fluxo(d.to_owned(), Arc::new(Ponta { socket: Mutex::new(Some(Arc::new(s))), ..Ponta::default() }));
        e.abertos.retain(|(_, p)| p.strong_count() != 0);
        e.abertos.push((d.to_owned(), Arc::downgrade(&f.1)));
        if let Some(p) = e.pedidos.get_mut(d) {
            p.fluxo = Some(f);
        } else {
            e.fila.as_mut().ok_or(Recusado)?.push_back(f);
        }
        self.0.avisar();
        Ok(())
    }

    pub fn desconectar(&self, d: &str) -> R<()> {
        let mut e = self.0.estado()?;
        if e.geracao != self.1 {
            return Err(Indisponivel);
        }
        e.fechar(Some(d));
        self.0.avisar();
        Ok(())
    }

    pub fn release(&self) -> R<()> {
        let mut e = self.0.estado()?;
        if e.geracao == self.1 {
            e.invalidar();
        }
        self.0.avisar();
        Ok(())
    }
}

impl Receptor {
    pub fn receber(&self, parar: &AtomicBool, ate: Instant) -> R<Fluxo> {
        let mut e = self.0.estado()?;
        loop {
            if e.fim || !e.ativo {
                return Err(Indisponivel);
            }
            if parar.load(Ordering::Acquire) {
                return Err(Cancelado);
            }
            if self.0.agora() >= ate {
                return Err(PrazoVencido);
            }
            if let Some(f) = e.fila.as_mut().ok_or(Indisponivel)?.pop_front() {
                return Ok(f);
            }
            e = self.0.esperar(e, ate)?;
        }
    }
}

impl Drop for Receptor {
    fn drop(&mut self) {
        if let Ok(mut e) = self.0 .0 .0.lock() {
            e.fila.take();
        }
    }
}
