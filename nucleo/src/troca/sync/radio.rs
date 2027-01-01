//! BT6. A rede tem a primeira tentativa. O rádio usa o saldo do mesmo
//! ciclo, sem bloquear a próxima passagem pela rede nem criar rota no banco.
use super::*;
use crate::troca::fluxo::Fluxo;
use std::collections::HashSet;
use std::io::{self, Read, Write};

/// Localizador do aparelho pareado. Só a sessão P4 identifica o caixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EnderecoBluetooth(pub [u8; 6]);

/// Contrato da composição desktop. As chamadas de entrada e saída podem
/// ocorrer ao mesmo tempo. Respeitar a parada e o prazo absoluto em ambas.
pub trait AdaptadorBluetooth: Send + Sync + 'static {
    fn pareados(&self, parar: &AtomicBool, fim: Instant) -> io::Result<Vec<EnderecoBluetooth>>;
    fn conectar(&self, endereco: EnderecoBluetooth, parar: &AtomicBool, fim: Instant) -> io::Result<Box<dyn Fluxo>>;
    /// Mantém o anúncio e entrega no máximo um fluxo. Sem chegada, devolve None.
    fn anunciar_e_aceitar(&self, parar: &AtomicBool, fim: Instant) -> io::Result<Option<Box<dyn Fluxo>>>;
    /// Recolher o anúncio e os enlaces, inclusive ao desligar a troca na tela.
    fn encerrar(&self, fim: Instant) -> io::Result<()>;
}

struct Canal {
    fluxo: Box<dyn Fluxo>,
    fim: Option<Instant>,
    parar: Arc<AtomicBool>,
    caminho: PathBuf,
    rever: Instant,
}

impl Canal {
    fn novo(fluxo: Box<dyn Fluxo>, caminho: &Path, parar: Arc<AtomicBool>, fim: Option<Instant>) -> Self {
        Self { fluxo, fim, parar, caminho: caminho.to_owned(), rever: Instant::now() + POLL }
    }

    fn conferir(&self) -> io::Result<()> {
        if self.parar.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::ConnectionAborted.into());
        }
        if self.fim.is_some_and(|fim| Instant::now() >= fim) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        Ok(())
    }
}

impl Read for Canal {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.conferir()?;
        let n = self.fluxo.read(buf)?;
        self.conferir()?;
        Ok(n)
    }
}

impl Write for Canal {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.conferir()?;
        let n = self.fluxo.write(buf)?;
        self.conferir()?;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.conferir()?;
        self.fluxo.flush()?;
        self.conferir()
    }
}

impl Fluxo for Canal {
    fn preparar(&mut self, fim: Instant) -> io::Result<()> {
        self.conferir()?;
        // O outro lado pode estar calado antes mesmo da identificação.
        // Não aguardar o prazo do quadro para ouvir o desligamento local.
        if Instant::now() >= self.rever {
            if !ativa(&self.caminho) {
                return Err(io::ErrorKind::ConnectionAborted.into());
            }
            self.rever = Instant::now() + POLL;
        }
        self.fluxo.preparar(self.fim.map_or(fim, |limite| limite.min(fim)))?;
        self.conferir()
    }
}

pub(super) struct Pedido {
    atendidos: HashSet<String>,
    confirmados: HashSet<String>,
    ms: i64,
    fim: Instant,
    parar: Arc<AtomicBool>,
}

impl Pedido {
    pub(super) fn novo(rede: &caminhos::Resumo, ms: i64, fim: Instant) -> Self {
        Self {
            atendidos: rede.tentativas.iter().filter(|t| t.ok).map(|t| t.dispositivo.clone()).collect(),
            confirmados: HashSet::new(),
            ms,
            fim,
            parar: Arc::new(AtomicBool::new(false)),
        }
    }

    fn vigente(&self) -> bool {
        !self.parar.load(Ordering::SeqCst) && Instant::now() < self.fim
    }

    fn abrir(
        &self,
        caminho: &Path,
        radio: &dyn AdaptadorBluetooth,
        endereco: EnderecoBluetooth,
        dono: &str,
    ) -> Resultado<Box<dyn Fio + Send>> {
        let indisponivel = || Erro::validacao("O rádio não está disponível para esta troca.");
        if !self.vigente() {
            return Err(indisponivel());
        }
        let fluxo = radio.conectar(endereco, &self.parar, self.fim).map_err(|_| indisponivel())?;
        if !self.vigente() {
            return Err(indisponivel());
        }
        let canal = Canal::novo(fluxo, caminho, self.parar.clone(), Some(self.fim));
        bluetooth::conectar(caminho, canal, dono, Some(&self.parar))
    }

    fn tentar(
        &mut self,
        caminho: &Path,
        radio: &dyn AdaptadorBluetooth,
        endereco: EnderecoBluetooth,
        rota: &mut Candidato,
    ) -> Resultado<()> {
        // Na descoberta basta confirmar a identidade. Não segurar o servidor
        // esperando o resumo do banco (pode demorar mais que PRAZO_DO_PEDIDO).
        let dono = match &rota.dono {
            Some(dono) => dono.clone(),
            None => {
                let identificacao = self.abrir(caminho, radio, endereco, "")?;
                let dono = identificacao
                    .dispositivo_bluetooth()
                    .ok_or_else(|| Erro::validacao("O caixa não confirmou a identidade."))?
                    .to_owned();
                rota.dono = Some(dono.clone());
                dono
            }
        };
        if !self.vigente() || !self.atendidos.insert(dono.clone()) {
            return Ok(());
        }
        // Cada pedido pronto abre o canal com a identidade esperada. Nunca
        // dispensar a autorização com base no endereço guardado em memória.
        let confirmou = std::cell::Cell::new(false);
        let conectar = |_: &str, _: Option<&AtomicBool>| {
            let sessao = self.abrir(caminho, radio, endereco, &dono);
            confirmou.set(sessao.is_ok());
            sessao
        };
        let resultado = cliente::puxar_pela_rota(caminho, 0, Some(&self.parar), || {
            Ok(Rota::Bluetooth { dono: &dono, conectar: Box::new(conectar) })
        });
        // Uma queda no meio dos dados não desfaz a identificação do rádio.
        // Se o canal não confirmou o dono, redescobrir na próxima tentativa.
        if resultado.is_err() && !confirmou.get() {
            rota.dono = None;
        }
        if let Ok(puxada) = &resultado {
            if confirmou.get() && puxada.dispositivo == dono && self.vigente() {
                self.confirmados.insert(dono);
            }
        }
        resultado.map(|_| ())
    }
}

#[derive(Default)]
struct Candidato {
    dono: Option<String>,
    tentado: i64,
    falhas: i64,
}

#[derive(Default)]
pub(super) struct Escolha(HashMap<EnderecoBluetooth, Candidato>);

impl Escolha {
    pub(super) fn completar(
        &mut self,
        caminho: &Path,
        radio: &dyn AdaptadorBluetooth,
        mut pedido: Pedido,
    ) -> HashSet<String> {
        self.executar(caminho, radio, &mut pedido);
        pedido.confirmados
    }

    fn executar(&mut self, caminho: &Path, radio: &dyn AdaptadorBluetooth, pedido: &mut Pedido) {
        if !pedido.vigente() || !ativa(caminho) {
            return;
        }
        let Ok(pares) = radio.pareados(&pedido.parar, pedido.fim) else { return };
        let atuais: HashSet<_> = pares.into_iter().collect();
        self.0.retain(|e, _| atuais.contains(e));
        for e in atuais {
            self.0.entry(e).or_default();
        }
        let mut ordem: Vec<_> = self.0.iter_mut().collect();
        ordem.sort_by_key(|(e, c)| (c.tentado, **e));
        let mut aprovados = None;
        for (&endereco, c) in ordem {
            if !pedido.vigente() {
                break;
            }
            let decorrido = pedido.ms.saturating_sub(c.tentado);
            if decorrido >= 0 && decorrido < rede_local::espera_ms(c.falhas) {
                continue;
            }
            if c.dono.as_ref().is_some_and(|d| pedido.atendidos.contains(d)) {
                // O adaptador pode ter mudado de caixa sem sair dos pareados.
                // Só dispensar a identificação se todos os aprovados já
                // responderam. A própria sessão impede uma segunda puxada.
                let Ok(outros) = aprovados.get_or_insert_with(|| bluetooth::outros_aprovados(caminho)) else {
                    return;
                };
                if outros.is_subset(&pedido.atendidos) {
                    return;
                }
                c.dono = None;
            }
            c.tentado = pedido.ms;
            if pedido.tentar(caminho, radio, endereco, c).is_ok() {
                c.falhas = 0;
            } else if pedido.vigente() {
                c.falhas = c.falhas.saturating_add(1);
            }
        }
    }
}

/// Um só pedido pendente. Ao abrir o próximo ciclo IP, cancelar também o
/// pedido que já saiu da fila, sem aguardar uma operação do adaptador.
#[derive(Default)]
pub(super) struct Fila(Mutex<Pendencia>);

#[derive(Default)]
struct Pendencia {
    pedido: Option<Pedido>,
    cancelar: Option<Arc<AtomicBool>>,
    // Apenas identidade do caixa. Nunca expor nem persistir o endereço do rádio.
    via_radio: HashSet<String>,
    validade: Option<Instant>,
}

impl Fila {
    pub(super) fn cancelar(&self) {
        self.interromper(false);
    }

    pub(super) fn interromper(&self, manter_ultima_troca: bool) {
        let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !manter_ultima_troca {
            p.via_radio.clear();
        }
        if let Some(parar) = p.cancelar.take() {
            parar.store(true, Ordering::SeqCst);
        }
        p.pedido = None;
    }

    // O próximo caixa pode demorar. A resposta pela rede já vale para este.
    pub(super) fn atendeu_pela_rede(&self, dispositivo: &str) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).via_radio.remove(dispositivo);
    }

    pub(super) fn agendar(&self, pedido: Pedido, parar: &AtomicBool) {
        let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if !parar.load(Ordering::SeqCst) && pedido.vigente() {
            p.via_radio.retain(|id| !pedido.atendidos.contains(id));
            p.cancelar = Some(pedido.parar.clone());
            p.pedido = Some(pedido);
        } else {
            p.via_radio.clear();
        }
    }

    fn concluir(&self, parar: &Arc<AtomicBool>, fim: Instant, confirmados: HashSet<String>) {
        let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if parar.load(Ordering::SeqCst) || !p.cancelar.as_ref().is_some_and(|atual| Arc::ptr_eq(atual, parar)) {
            return;
        }
        p.via_radio = confirmados;
        // Se a tarefa parar, não deixar a última troca parecendo ativa para sempre.
        p.validade = Some(fim + motor::INTERVALO_DA_PUXADA);
    }

    pub(super) fn confirmados(&self) -> HashSet<String> {
        let p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if p.validade.is_some_and(|fim| Instant::now() < fim) {
            p.via_radio.clone()
        } else {
            HashSet::new()
        }
    }
}

#[test]
fn bt7_uma_resposta_antiga_nao_reabre_a_indicacao_apos_ip_ou_desligamento() {
    let fila = Fila::default();
    let fim = Instant::now() + caminhos::ORCAMENTO;
    let parar = AtomicBool::new(false);
    let exposicao = || HashSet::from(["a".to_owned(), "b".to_owned()]);
    let p = Pedido::novo(&caminhos::Resumo::default(), 1, fim);
    let antigo = p.parar.clone();
    fila.agendar(p, &parar);
    assert!(fila.confirmados().is_empty());
    fila.concluir(&antigo, fim, exposicao());
    assert_eq!(fila.confirmados(), exposicao());
    fila.interromper(true);
    fila.atendeu_pela_rede("a");
    fila.concluir(&antigo, fim, exposicao());
    assert_eq!(fila.confirmados(), HashSet::from(["b".to_owned()]));
    let mut proximo = Pedido::novo(&caminhos::Resumo::default(), 2, fim);
    proximo.atendidos.insert("a".into());
    let atual = proximo.parar.clone();
    fila.agendar(proximo, &parar);
    fila.concluir(&antigo, fim, exposicao());
    assert_eq!(fila.confirmados(), HashSet::from(["b".to_owned()]));
    fila.cancelar();
    fila.concluir(&atual, fim, exposicao());
    assert!(fila.confirmados().is_empty());
}

pub(super) struct Tarefas {
    pub(super) fila: Arc<Fila>,
    tarefas: HashMap<&'static str, thread::JoinHandle<()>>,
    adaptador: Arc<dyn AdaptadorBluetooth>,
    parar: Arc<AtomicBool>,
}

fn ativa(caminho: &Path) -> bool {
    if estrutura::defeito(caminho).is_some() || estrutura::restauracao_pela_metade(caminho) {
        return false;
    }
    let Ok(conn) = Connection::open_with_flags(caminho, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY) else {
        return false;
    };
    let _ = conn.busy_timeout(Duration::ZERO);
    ajustes(&conn).and_then(|a| p4::troca_ativa_lida(&conn, &a)).unwrap_or(false)
}

const POLL: Duration = Duration::from_millis(200);

struct Anuncio<'a>(&'a dyn AdaptadorBluetooth);

impl Drop for Anuncio<'_> {
    fn drop(&mut self) {
        // Mesmo com uma falha do provedor ao recolher o anúncio, preservar
        // a queda original para a supervisão, sem encerrar o programa.
        let encerrar = || self.0.encerrar(Instant::now() + p4::PRAZO_DO_APERTO);
        if thread::panicking() {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(encerrar));
        } else {
            let _ = encerrar();
        }
    }
}

const ENTRADA: &str = "bluetooth_entrada";
const SAIDA: &str = "bluetooth_saida";

impl Tarefas {
    pub(super) fn iniciar(caminho: &Path, adaptador: Arc<dyn AdaptadorBluetooth>) -> Self {
        let mut radio = Self { fila: Arc::default(), tarefas: HashMap::new(), adaptador, parar: Arc::default() };
        radio.rearmar(caminho, &[]);
        radio
    }

    pub(super) fn encerrar(self) -> impl Iterator<Item = thread::JoinHandle<()>> {
        self.parar.store(true, Ordering::SeqCst);
        self.fila.cancelar();
        self.tarefas.into_values()
    }

    // A supervisão anuncia a parada antes de retornar da linha de execução.
    // Aguardar o fim da antiga antes de publicar qualquer substituta.
    pub(super) fn rearmar(&mut self, caminho: &Path, paradas: &[(&str, String)]) {
        for nome in [ENTRADA, SAIDA] {
            if let Some(t) = self.tarefas.get(nome) {
                if !t.is_finished() && !paradas.iter().any(|(n, _)| *n == nome) {
                    continue;
                }
            }
            if let Some(t) = self.tarefas.remove(nome) {
                let _ = t.join();
            }
            let nova = if nome == ENTRADA { self.entrada(caminho) } else { self.saida(caminho) };
            self.tarefas.insert(nome, nova);
        }
    }

    fn saida(&self, caminho: &Path) -> thread::JoinHandle<()> {
        let (c, fim, a, pedidos) = (caminho.to_owned(), self.parar.clone(), self.adaptador.clone(), self.fila.clone());
        crate::supervisao::supervisionar(c.clone(), SAIDA, fim.clone(), move || {
            let mut escolha = Escolha::default();
            while !fim.load(Ordering::SeqCst) {
                let pedido = pedidos.0.lock().unwrap_or_else(|e| e.into_inner()).pedido.take();
                if let Some(p) = pedido {
                    let (cancelar, limite) = (p.parar.clone(), p.fim);
                    let confirmados = escolha.completar(&c, a.as_ref(), p);
                    pedidos.concluir(&cancelar, limite, confirmados);
                } else {
                    cochilar(&fim, Duration::from_millis(100));
                }
            }
            Ok(())
        })
    }

    fn entrada(&self, caminho: &Path) -> thread::JoinHandle<()> {
        let (c, fim, a, pedidos) = (caminho.to_owned(), self.parar.clone(), self.adaptador.clone(), self.fila.clone());
        crate::supervisao::supervisionar(c.clone(), ENTRADA, fim.clone(), move || {
            let mut anuncio = None;
            while !fim.load(Ordering::SeqCst) {
                if !ativa(&c) {
                    pedidos.cancelar();
                    anuncio = None;
                    cochilar(&fim, POLL);
                    continue;
                }
                anuncio.get_or_insert_with(|| Anuncio(a.as_ref()));
                match a.anunciar_e_aceitar(&fim, Instant::now() + POLL) {
                    Ok(Some(fluxo)) => {
                        let canal = Canal::novo(fluxo, &c, fim.clone(), None);
                        let _ = atender_bluetooth(&c, canal, &fim);
                    }
                    Ok(None) => cochilar(&fim, Duration::from_millis(100)),
                    Err(_) => {
                        anuncio = None;
                        cochilar(&fim, Duration::from_secs(1));
                    }
                }
            }
            Ok(())
        })
    }
}
