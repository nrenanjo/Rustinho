//! O `Motor` (o laço da troca).
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;

pub(super) const INTERVALO_DA_PUXADA: Duration = Duration::from_secs(4);

/// O motor da sincronização mantém o servidor, o anúncio, a atualização
/// periódica e o envio imediato de retiradas. Fica parado enquanto a
/// sincronização estiver desligada nas configurações.
///
/// R-06: as tarefas são guardadas e, ao encerrar, o motor espera todas
/// terminarem (inclusive os atendimentos em andamento) antes de devolver.
pub struct Motor {
    urgente: Arc<AtomicBool>,
    pub(super) parar: Arc<AtomicBool>,
    pub(super) tarefas: Vec<thread::JoinHandle<()>>,
    radio: Option<radio::Tarefas>,
    /// As portas em uso de verdade (TCP, UDP); 0 = ainda não abriu. Pedir a
    /// porta 0 deixa o sistema escolher uma livre na hora de abrir (testes):
    /// sem intervalo entre reservar e usar.
    pub(super) portas: Arc<(AtomicU16, AtomicU16)>,
    /// O que impediu o motor de funcionar por inteiro (ex.: porta ocupada).
    pub(super) problemas: Arc<Mutex<Vec<String>>>,
    /// Já pediram para encerrar com um prazo (quem pediu decide o que fazer
    /// se não deu tempo; o descarte não espera de novo).
    pub(super) encerrado: bool,
}

impl Drop for Motor {
    fn drop(&mut self) {
        if !self.encerrado {
            self.encerrar(Duration::from_secs(45));
        }
    }
}

/// Dorme aos pouquinhos, acordando logo se pedirem para parar.
pub(super) fn cochilar(parar: &AtomicBool, tempo: Duration) {
    let fim = Instant::now() + tempo;
    while !parar.load(Ordering::SeqCst) && Instant::now() < fim {
        thread::sleep(Duration::from_millis(100));
    }
}

/// BUG-20261129-PFEC: a decisão do servidor a cada conferência. Os ajustes lidos decidem (a troca desligada fecha a porta
/// na hora, DP-31). Um erro passageiro do SQLite na leitura (o esquema mudou porque outra conexão recriou os gatilhos, o
/// banco ocupado) mantém a decisão de antes; antes, a porta aberta fechava por um instante, e quem conectava nessa hora
/// recebia "conexão recusada". Os outros erros (a restauração pela metade, em que a troca espera de propósito) fecham.
pub(super) fn troca_continua_ligada(estado: &Resultado<bool>, antes: bool) -> bool {
    match estado {
        Ok(ligada) => *ligada,
        Err(e) if erro_passageiro(e) => antes,
        Err(_) => false,
    }
}

pub(super) fn erro_passageiro(e: &Erro) -> bool {
    matches!(
        e,
        Erro::Banco(rusqlite::Error::SqliteFailure(f, _))
            if matches!(
                f.code,
                rusqlite::ErrorCode::SchemaChanged | rusqlite::ErrorCode::DatabaseBusy | rusqlite::ErrorCode::DatabaseLocked
            )
    )
}

/// Por que o servidor desligou alguém antes de atender (só o registro técnico; o mesmo texto, uma vez a cada 10 min).
pub(super) const DERRUBADA_PELO_ENDERECO: &str =
    "troca de dados: conexão desligada: já havia outras do mesmo endereço esperando a vez";
pub(super) const DERRUBADA_PELA_FILA: &str =
    "troca de dados: conexão desligada: a fila de espera do servidor estava cheia";
pub(super) const DERRUBADA_CALADA: &str = "troca de dados: conexão desligada: não mandou o pedido no prazo";

impl Motor {
    pub(crate) fn informar_bluetooth(&self, conn: &Connection, pares: &mut [Par]) -> Resultado<()> {
        let Some(radio) = &self.radio else { return Ok(()) };
        let confirmados = radio.fila.confirmados();
        for par in pares {
            if !par.sincronizado_em.is_empty()
                && confirmados.contains(&par.dispositivo)
                && !retirado(conn, &par.dispositivo)?
            {
                par.via = "Bluetooth".into();
            }
        }
        Ok(())
    }

    pub(crate) fn enviar_retirada(&self) {
        self.urgente.store(true, Ordering::Release);
    }

    /// Pede para parar e espera as tarefas até o prazo. true = todas
    /// terminaram (ninguém mais usa o banco). Pode ser chamado de novo.
    pub fn encerrar(&mut self, prazo: Duration) -> bool {
        self.encerrado = true;
        self.parar.store(true, Ordering::SeqCst);
        if let Some(radio) = self.radio.take() {
            self.tarefas.extend(radio.encerrar());
        }
        let fim = Instant::now() + prazo;
        while self.tarefas.iter().any(|t| !t.is_finished()) && Instant::now() < fim {
            thread::sleep(Duration::from_millis(50));
        }
        let (prontas, presas): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.tarefas).into_iter().partition(|t| t.is_finished());
        for t in prontas {
            let _ = t.join();
        }
        let ok = presas.is_empty();
        self.tarefas = presas;
        ok
    }

    /// As portas (TCP, UDP) que o motor abriu de verdade, esperando até
    /// `prazo` que as duas abram. None = não abriram nesse prazo.
    pub fn portas(&self, prazo: Duration) -> Option<(u16, u16)> {
        let fim = Instant::now() + prazo;
        loop {
            let (t, u) = (self.portas.0.load(Ordering::SeqCst), self.portas.1.load(Ordering::SeqCst));
            if t != 0 && u != 0 {
                return Some((t, u));
            }
            if Instant::now() >= fim {
                return None;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// DP-31: alguma das duas portas (TCP ou UDP) ainda está aberta neste instante?
    pub fn alguma_porta_aberta(&self) -> bool {
        self.portas.0.load(Ordering::SeqCst) != 0 || self.portas.1.load(Ordering::SeqCst) != 0
    }

    /// O que está impedindo o motor de funcionar (ex.: porta ocupada). Também
    /// vai para o registro, uma vez.
    pub fn problemas(&self) -> Vec<String> {
        self.problemas.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Alguma das tarefas da rede IP já parou de vez?
    pub fn tem_tarefa_terminada(&self) -> bool {
        self.tarefas.iter().any(|t| t.is_finished())
    }

    /// Só nos testes: uma tarefa a mais para o motor esperar ao encerrar
    /// (simula uma tarefa travada).
    #[cfg(test)]
    pub(crate) fn esperar_tambem(&mut self, tarefa: thread::JoinHandle<()>) {
        self.tarefas.push(tarefa);
    }

    pub fn iniciar(caminho: PathBuf, porta_tcp: u16, porta_udp: u16) -> Motor {
        Self::iniciar_com_bluetooth(caminho, porta_tcp, porta_udp, None)
    }

    pub(crate) fn tentar_novamente(&mut self, caminho: &Path, tcp: u16, udp: u16) {
        let paradas = crate::supervisao::situacao(caminho).paradas;
        crate::supervisao::reiniciar(caminho);
        if let Some(radio) = &mut self.radio {
            radio.rearmar(caminho, &paradas);
        }
        if self.tem_tarefa_terminada() {
            // Só a rede IP reinicia. O anúncio continua com o mesmo dono,
            // mesmo se o recolhimento de um anúncio levar vários segundos.
            let radio = self.radio.take();
            self.encerrar(Duration::from_secs(2));
            if let Some(r) = &radio {
                r.fila.cancelar();
            }
            *self = Self::iniciar_rede(caminho.to_owned(), tcp, udp, radio);
        }
    }

    pub fn iniciar_com_bluetooth(
        caminho: PathBuf,
        porta_tcp: u16,
        porta_udp: u16,
        adaptador: Option<Arc<dyn AdaptadorBluetooth>>,
    ) -> Motor {
        let radio = adaptador.map(|a| radio::Tarefas::iniciar(&caminho, a));
        Self::iniciar_rede(caminho, porta_tcp, porta_udp, radio)
    }

    fn iniciar_rede(caminho: PathBuf, porta_tcp: u16, porta_udp: u16, radio: Option<radio::Tarefas>) -> Motor {
        let urgente = Arc::new(AtomicBool::new(false));
        let parar = Arc::new(AtomicBool::new(false));
        let mut tarefas = Vec::new();
        let problemas: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        // `portas` guarda as portas ABERTAS agora (0 = fechada, DP-31).
        // `escolhidas` lembra a porta atribuída pelo sistema quando pediram 0,
        // para reabrir a mesma depois de uma queda ou religamento (os outros
        // caixas já a conhecem).
        let portas: Arc<(AtomicU16, AtomicU16)> = Arc::new((AtomicU16::new(0), AtomicU16::new(0)));
        let escolhidas: Arc<(AtomicU16, AtomicU16)> = Arc::new((AtomicU16::new(0), AtomicU16::new(0)));
        let porta_tcp_de = move |p: &Arc<(AtomicU16, AtomicU16)>| match p.0.load(Ordering::SeqCst) {
            0 => porta_tcp,
            aberta => aberta,
        };
        let porta_udp_de = move |p: &Arc<(AtomicU16, AtomicU16)>| match p.1.load(Ordering::SeqCst) {
            0 => porta_udp,
            aberta => aberta,
        };

        // 1. Servidor: atende os outros caixas. (O-3: cada tarefa roda
        // supervisionada e volta sozinha depois de um erro interno; veja
        // `supervisao`.)
        // DP-31 / RD-B (regra 2): só abre a porta TCP quando a troca de dados
        // está ligada e tem senha; fecha imediatamente ao desligar.
        {
            let caminho = caminho.clone();
            let parar = parar.clone();
            let problemas = problemas.clone();
            let parar_tarefa = parar.clone();
            let portas = portas.clone();
            let escolhidas = escolhidas.clone();
            tarefas.push(crate::supervisao::supervisionar(caminho.clone(), "servidor", parar_tarefa, move || {
                let mut ouvinte: Option<TcpListener> = None;
                let mut porta_aberta: u16 = 0;
                let mut ultima_checagem = Instant::now() - Duration::from_secs(10);
                let mut troca_ligada = false;
                let vagas = Arc::new(AtomicUsize::new(0));
                let mut atendendo: Vec<Atendimento> = Vec::new();
                // Quem conecta espera na fila até mandar alguma coisa: conexão
                // muda nunca ocupa vaga nem tarefa. Um caixa de verdade manda o
                // pedido na hora e passa logo para o atendimento.
                let mut fila: Vec<NaFila> = Vec::new();
                while !parar.load(Ordering::SeqCst) {
                    crate::supervisao::ponto_de_queda(&caminho, "servidor");
                    atendendo.retain(|a| !a.tarefa.is_finished());
                    if ouvinte.is_none() || ultima_checagem.elapsed() >= Duration::from_millis(200) {
                        #[cfg(test)]
                        ganchos_de_teste::demorar_na_conferencia(&caminho);
                        let estado = abrir_conexao(&caminho).and_then(|c| p4::troca_ativa_lida(&c, &ajustes(&c)?));
                        // BUG-20261129-PFEC: um erro passageiro da leitura não fecha a porta; os outros erros, sim,
                        // com o motivo no registro técnico.
                        if let Err(e) = &estado {
                            if ouvinte.is_some() {
                                p4::anotar_sem_repetir(&format!(
                                    "troca de dados: a conferência da porta {porta_aberta} não leu o banco: {e}"
                                ));
                            }
                        }
                        troca_ligada = troca_continua_ligada(&estado, troca_ligada);
                        // Conta do fim da conferência: num computador lento ela passa dos 200 ms, e o servidor não faria
                        // outra coisa (aceitaria um caixa só entre uma conferência e outra).
                        ultima_checagem = Instant::now();
                    }
                    if !troca_ligada {
                        if let Some(o) = ouvinte.take() {
                            drop(o);
                            remover_ocupante_porta("TCP", porta_aberta, &caminho);
                            porta_aberta = 0;
                            portas.0.store(0, Ordering::SeqCst);
                            fila.clear();
                        }
                        crate::supervisao::limpar_tarefa(&caminho, "servidor");
                        cochilar(&parar, Duration::from_millis(100));
                        continue;
                    }
                    if ouvinte.is_none() {
                        // RVI-02: porta ocupada é falha da tarefa (o supervisor tenta de
                        // novo, com limite, e a situação mostra o motivo); o registro
                        // recebe a falha pelo supervisor.
                        let p_alvo = porta_tcp_de(&escolhidas);
                        let o = match TcpListener::bind(("0.0.0.0", p_alvo)) {
                            Ok(o) => o,
                            Err(e) => {
                                let motivo = motivo_da_porta_com_ocupante("TCP", p_alvo, &e.to_string(), &caminho);
                                let texto = texto_da_porta(&motivo, &e.to_string());
                                // A tela recebe só o motivo (sem o erro do sistema), pela situação;
                                // o texto completo fica nos problemas (testes) e no registro.
                                guardar_problema(&problemas, texto.clone());
                                crate::registro::anotar_limitado("troca_porta_tcp", &texto);
                                return Err(motivo);
                            }
                        };
                        let real = o.local_addr().map(|a| a.port()).unwrap_or(p_alvo);
                        escolhidas.0.store(real, Ordering::SeqCst);
                        portas.0.store(real, Ordering::SeqCst);
                        porta_aberta = real;
                        registrar_ocupante_porta("TCP", real, &caminho);
                        o.set_nonblocking(true).ok();
                        ouvinte = Some(o);
                    }
                    let Some(ref o) = ouvinte else { continue };
                    let mut mexeu = false;
                    #[cfg(test)]
                    ganchos_de_teste::esperar_para_aceitar(&caminho);
                    // 1. Aceita quem chegou, um por volta: quem já mandou o pedido pega a vaga dele (passo 2) antes de o
                    // seguinte ser contado. Aceitando todos de uma vez, o terceiro do mesmo endereço era derrubado com as
                    // vagas livres.
                    if let Ok((fluxo, origem)) = o.accept() {
                        mexeu = true;
                        let ip = origem.ip();
                        // Um endereço não tem mais que `VAGAS_POR_ORIGEM` na fila.
                        if fila.iter().filter(|f| f.ip == ip).count() >= VAGAS_POR_ORIGEM {
                            p4::anotar_sem_repetir(DERRUBADA_PELO_ENDERECO);
                        } else if fluxo.set_nonblocking(true).is_ok() {
                            // Fila cheia: sai a mais antiga (está muda há mais tempo).
                            if fila.len() >= NA_FILA_MAXIMO {
                                fila.remove(0);
                                p4::anotar_sem_repetir(DERRUBADA_PELA_FILA);
                            }
                            fila.push(NaFila { fluxo, ip, desde: Instant::now() });
                        }
                    }
                    #[cfg(test)]
                    if mexeu {
                        ganchos_de_teste::uma_chegou(&caminho);
                    }
                    // 2. Quem já mandou alguma coisa passa para o atendimento (se
                    // houver vaga, e no máximo `VAGAS_POR_ORIGEM` por endereço);
                    // quem passou do prazo calado, ou fechou, sai da fila.
                    let mut i = 0;
                    while i < fila.len() {
                        let mut espiada = [0u8; 4];
                        let estado = fila[i].fluxo.peek(&mut espiada);
                        let sair = match estado {
                            Ok(0) => true,
                            Ok(_) => {
                                let do_ip = atendendo.iter().filter(|a| a.ip == fila[i].ip).count();
                                if do_ip >= VAGAS_POR_ORIGEM {
                                    false
                                } else if let Some(vaga) = Vaga::pegar_de(&vagas) {
                                    let NaFila { fluxo, ip, .. } = fila.remove(i);
                                    mexeu = true;
                                    fluxo.set_nonblocking(false).ok();
                                    let caminho = caminho.clone();
                                    let parar_tarefa = parar.clone();
                                    let tarefa = thread::Builder::new().name("sync-atender".into()).spawn(move || {
                                        let _vaga = vaga;
                                        if let Err(e) = atender(&caminho, fluxo, &parar_tarefa) {
                                            if matches!(e, Erro::Banco(_) | Erro::Interno(_)) {
                                                crate::registro::anotar(&format!("sync atender: {e}"));
                                            }
                                        }
                                    });
                                    // Sem tarefa nova, a vaga já voltou (ela foi junto e caiu).
                                    match tarefa {
                                        Ok(t) => atendendo.push(Atendimento { ip, tarefa: t }),
                                        Err(e) => crate::registro::anotar(&format!("sync: não abriu tarefa: {e}")),
                                    }
                                    continue;
                                } else {
                                    false
                                }
                            }
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                                ) =>
                            {
                                let calada = fila[i].desde.elapsed() > PRAZO_DO_PEDIDO;
                                if calada {
                                    p4::anotar_sem_repetir(DERRUBADA_CALADA);
                                }
                                calada
                            }
                            Err(_) => true,
                        };
                        if sair {
                            fila.remove(i);
                            mexeu = true;
                        } else {
                            i += 1;
                        }
                    }
                    if !mexeu {
                        thread::sleep(Duration::from_millis(10));
                    }
                }
                // Parou de aceitar; espera quem já estava sendo atendido (cada
                // conexão tem prazo de leitura e escrita, então termina).
                drop(ouvinte);
                portas.0.store(0, Ordering::SeqCst);
                remover_ocupante_porta("TCP", porta_aberta, &caminho);
                for a in atendendo {
                    let _ = a.tarefa.join();
                }
                Ok(())
            }));
        }

        // 2. Descoberta: anuncia este caixa e escuta os outros (UDP).
        // DP-31 / RD-B (regra 2): só abre o socket UDP com a troca ligada e fecha ao desligar.
        {
            let caminho = caminho.clone();
            let parar = parar.clone();
            let problemas = problemas.clone();
            let parar_tarefa = parar.clone();
            let portas = portas.clone();
            let escolhidas = escolhidas.clone();
            tarefas.push(crate::supervisao::supervisionar(caminho.clone(), "anuncio", parar_tarefa, move || {
                let mut socket: Option<UdpSocket> = None;
                let mut janela = 0;
                let mut porta_aberta: u16 = 0;
                let mut ultimo_anuncio = Instant::now() - Duration::from_secs(60);
                // Está na hora de anunciar. O anúncio leva a porta TCP, que outra tarefa abre: ele espera a porta estar
                // aberta, e sai assim que ela abrir (antes, um anúncio sem porta não saía e o seguinte só vinha 10 s
                // depois).
                let mut anunciar = false;
                let mut ultima_lista = Instant::now() - Duration::from_secs(60);
                // As interfaces são lidas de novo a cada segundo; uma mudança
                // (cabo plugado, Wi-Fi que caiu, IP novo) anuncia na hora.
                let mut interfaces: Option<Vec<Interface>> = None;
                let mut conhecidas: Vec<Interface> = Vec::new();
                let mut erros_de_envio: Vec<(std::net::Ipv4Addr, String)> = Vec::new();
                let mut buf = vec![0u8; 2048];
                // DT-P4-17: o contexto do protocolo 4 (refeito a cada 10 s) e os
                // anúncios `RSA4` já aceitos (contra repetição).
                let mut ctx_p4: Option<p4::ContextoP4> = None;
                let mut ultimo_ctx = Instant::now() - Duration::from_secs(60);
                let mut repeticoes = crate::troca::protocolo4::anuncio::Repeticoes::nova();
                while !parar.load(Ordering::SeqCst) {
                    crate::supervisao::ponto_de_queda(&caminho, "anuncio");
                    let Ok(conn) = abrir_conexao(&caminho) else {
                        cochilar(&parar, Duration::from_secs(5));
                        continue;
                    };
                    let Ok(a) = ajustes(&conn) else {
                        cochilar(&parar, Duration::from_secs(1));
                        continue;
                    };
                    if !p4::troca_ativa(&conn, &a) {
                        if let Some(s) = socket.take() {
                            drop(s);
                            remover_ocupante_porta("UDP", porta_aberta, &caminho);
                            porta_aberta = 0;
                            portas.1.store(0, Ordering::SeqCst);
                        }
                        crate::supervisao::limpar_tarefa(&caminho, "anuncio");
                        cochilar(&parar, Duration::from_millis(120));
                        continue;
                    }
                    if socket.is_none() {
                        let p_alvo = porta_udp_de(&escolhidas);
                        let s = match UdpSocket::bind(("0.0.0.0", p_alvo)) {
                            Ok(s) => s,
                            Err(e) => {
                                let motivo = motivo_da_porta_com_ocupante("UDP", p_alvo, &e.to_string(), &caminho);
                                let texto = texto_da_porta(&motivo, &e.to_string());
                                // A tela recebe só o motivo (sem o erro do sistema), pela situação;
                                // o texto completo fica nos problemas (testes) e no registro.
                                guardar_problema(&problemas, texto.clone());
                                crate::registro::anotar_limitado("troca_porta_udp", &texto);
                                return Err(motivo);
                            }
                        };
                        let real = s.local_addr().map(|a| a.port()).unwrap_or(p_alvo);
                        escolhidas.1.store(real, Ordering::SeqCst);
                        portas.1.store(real, Ordering::SeqCst);
                        porta_aberta = real;
                        registrar_ocupante_porta("UDP", real, &caminho);
                        s.set_broadcast(true).ok();
                        s.set_read_timeout(Some(Duration::from_millis(250))).ok();
                        ultimo_anuncio = Instant::now() - Duration::from_secs(60);
                        janela = p4::capacidade_da_fila(&s);
                        socket = Some(s);
                    }
                    let porta_udp = porta_udp_de(&escolhidas);
                    let Some(ref s_udp) = socket else { continue };
                    if ultimo_ctx.elapsed() >= Duration::from_secs(10) {
                        ctx_p4 = p4::contexto(&conn, &caminho);
                        ultimo_ctx = Instant::now();
                    }
                    let mudou = if ultima_lista.elapsed() >= Duration::from_secs(1) {
                        ultima_lista = Instant::now();
                        interfaces = rede_local::lista_ou_nada(rede_local::listar());
                        let agora = interfaces.clone().unwrap_or_default();
                        let mudou = rede_local::interfaces_mudaram(&conhecidas, &agora);
                        conhecidas = agora;
                        mudou
                    } else {
                        false
                    };
                    anunciar |= mudou || ultimo_anuncio.elapsed() > Duration::from_secs(10);
                    let tcp_aberta = portas.0.load(Ordering::SeqCst);
                    if anunciar && tcp_aberta != 0 {
                        // Um anúncio por interface apropriada (um broadcast só sai por
                        // uma), mais o limitado de sempre. Se o sistema não soube
                        // listar, só o limitado. Quais anúncios: `p4::pacotes_de_anuncio`
                        // (só o `RSA4` de quem fala o P4; T006b, D15: o `RST3` saiu com o P3).
                        for (qual, pacote) in p4::pacotes_de_anuncio(ctx_p4.as_ref(), tcp_aberta) {
                            #[cfg(test)]
                            p4::anuncios_mandados()
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .entry(caminho.clone())
                                .or_default()
                                .push(qual);
                            let erros = rede_local::anunciar(&conhecidas, &a.interfaces, &pacote, porta_udp);
                            for (ip, e) in rede_local::erros_novos(&mut erros_de_envio, erros) {
                                crate::registro::anotar(&format!(
                                    "troca de dados: anúncio {qual} pela interface {ip}: {e}"
                                ));
                            }
                        }
                        ultimo_anuncio = Instant::now();
                        anunciar = false;
                    }
                    if ctx_p4.is_none() && !p4::motor_pode_ler(&caminho, janela) {
                        // Só esta escuta espera a fila escoar. O motor continua
                        // conferindo desligamento, interfaces e contexto da loja.
                        std::thread::sleep(Duration::from_millis(10));
                        continue;
                    }
                    if let Ok((n, origem)) = s_udp.recv_from(&mut buf) {
                        // DT-P4-17: anúncio assinado do protocolo 4.
                        if buf[..n].starts_with(crate::troca::protocolo4::anuncio::MAGICA_ANUNCIO) {
                            p4::anotar_origem_do_anuncio(Some(origem.ip()));
                            let lido =
                                ctx_p4.as_ref().and_then(|ctx| p4::ler_anuncio(&conn, ctx, &buf[..n], &mut repeticoes));
                            if ctx_p4.is_none() {
                                // T009: quem ainda não é da loja guarda o anúncio como
                                // candidato para a entrada por convite.
                                p4::guardar_ouvido(&caminho, origem.ip(), &buf[..n]);
                            }
                            if let Some((d, nome, porta)) = lido {
                                let endereco = format!("{}:{porta}", origem.ip());
                                if aceitar_anuncio(&d, &a, interfaces.as_deref(), &endereco) {
                                    let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                                    let _ = registrar_par(&conn, &d, &nome, &endereco);
                                }
                            }
                            continue;
                        }
                    }
                }
                drop(socket);
                portas.1.store(0, Ordering::SeqCst);
                remover_ocupante_porta("UDP", porta_aberta, &caminho);
                Ok(())
            }));
        }

        // Uma transferência normal em curso ou outro caixa lento não devem
        // atrasar o aviso. A tarefa também é aguardada ao encerrar o motor.
        {
            let urgente = urgente.clone();
            let parar = parar.clone();
            let escolhidas = escolhidas.clone();
            let banco = caminho.clone();
            tarefas.push(crate::supervisao::supervisionar(caminho.clone(), "retiradas", parar.clone(), move || {
                while !parar.load(Ordering::SeqCst) {
                    if !urgente.swap(false, Ordering::AcqRel) {
                        thread::sleep(Duration::from_millis(50));
                        continue;
                    }
                    let Ok(conn) = abrir_conexao(&banco) else { continue };
                    let Ok(a) = ajustes(&conn) else { continue };
                    if !p4::troca_ativa(&conn, &a) {
                        continue;
                    }
                    let digitados = digitados_completos(&a, &parar);
                    let ambiente = caminhos::Ambiente {
                        proprio: a.dispositivo.clone(),
                        interfaces: rede_local::lista_ou_nada(rede_local::listar_para_vpns()),
                        liberadas: a.interfaces.clone(),
                        agora_ms: agora_ms(),
                        orcamento: caminhos::ORCAMENTO,
                    };
                    let rotas = {
                        let _trava = travar();
                        caminhos::digitar(&conn, &digitados, ambiente.agora_ms)
                            .and_then(|_| caminhos::rotas_de_retirada(&conn, &ambiente))
                    };
                    let Ok(rotas) = rotas else { continue };
                    let porta = porta_tcp_de(&escolhidas);
                    let fila = Mutex::new(rotas.into_iter());
                    thread::scope(|escopo| {
                        for _ in 0..fila.lock().unwrap_or_else(|e| e.into_inner()).len().min(8) {
                            escopo.spawn(|| loop {
                                let Some(grupo) = fila.lock().unwrap_or_else(|e| e.into_inner()).next() else { break };
                                for endereco in grupo {
                                    if parar.load(Ordering::SeqCst) {
                                        return;
                                    }
                                    let saida = rede_local::saida_para(ambiente.interfaces.as_deref(), &endereco);
                                    if puxar_por(&banco, &endereco, porta, Some(&parar), saida.as_ref()).is_ok() {
                                        break;
                                    }
                                }
                            });
                        }
                    });
                }
                Ok(())
            }));
        }
        // Uma falha do rádio nunca entra no critério de reinício do IP.
        let fila = radio.as_ref().map(|r| r.fila.clone());
        // Puxada periódica pelo melhor caminho de cada caixa.
        {
            let parar = parar.clone();
            let parar_tarefa = parar.clone();
            let escolhidas = escolhidas.clone();
            tarefas.push(crate::supervisao::supervisionar(caminho.clone(), "puxada", parar_tarefa, move || {
                let mut ultima_limpeza = Instant::now() - Duration::from_secs(50 * 60);
                let mut ultima_reaplicacao = Instant::now() - Duration::from_secs(60);
                while !parar.load(Ordering::SeqCst) {
                    let fim = Instant::now() + INTERVALO_DA_PUXADA;
                    while !parar.load(Ordering::SeqCst) && Instant::now() < fim {
                        thread::sleep(Duration::from_millis(50));
                    }
                    if parar.load(Ordering::SeqCst) {
                        break;
                    }
                    crate::supervisao::ponto_de_queda(&caminho, "puxada");
                    let Ok(mut conn) = abrir_conexao(&caminho) else { continue };
                    if ultima_limpeza.elapsed() > Duration::from_secs(60 * 60) {
                        let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                        let _ = compactar(&conn);
                        ultima_limpeza = Instant::now();
                    }
                    // Códigos das peças (mesmo com a troca de dados desligada):
                    // o distribuidor cria a faixa dele quando falta e as peças
                    // com código a definir recebem código.
                    {
                        let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                        if let Err(e) = crate::atribuicao::manter(&mut conn) {
                            if matches!(e, Erro::Banco(_) | Erro::Interno(_)) {
                                crate::registro::anotar(&format!("códigos das peças: {e}"));
                            }
                        }
                    }
                    // Pendências guardadas: tenta de novo, da cópia guardada, a
                    // cada minuto (depois de uma atualização, na primeira volta).
                    if ultima_reaplicacao.elapsed() >= Duration::from_secs(60) {
                        let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                        if let Err(e) = reaplicar_pendencias(&mut conn) {
                            crate::registro::anotar(&format!("troca de dados: pendências: {e}"));
                        }
                        ultima_reaplicacao = Instant::now();
                    }
                    // A mudança de preços grande que já chegou inteira e deu a vez ao balcão (ou ficou para depois de o
                    // Rustinho reabrir): entra agora.
                    {
                        let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                        if let Err(e) = super::grupo::entrar_as_que_chegaram(&mut conn) {
                            crate::registro::anotar_limitado(
                                "mudanca_grande",
                                &format!("troca de dados: mudança de preços: {e}"),
                            );
                        }
                    }
                    let Ok(a) = ajustes(&conn) else { continue };
                    let ativa = p4::troca_ativa(&conn, &a);
                    if let Some(fila) = &fila {
                        fila.interromper(ativa);
                    }
                    if !ativa {
                        continue;
                    }
                    {
                        // R1 M2 (T002 da 009): os nomes são resolvidos antes de pegar a trava (até 2 s no total, ouvindo
                        // o pedido de parada); dentro da trava fica só o SQLite, como antes.
                        let digitados = digitados_completos(&a, &parar);
                        let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
                        let _ = caminhos::digitar(&conn, &digitados, agora_ms());
                    }
                    // A lista de interfaces é lida a cada ciclo: um cabo
                    // desconectado deixa de ser caminho já no ciclo seguinte.
                    let ambiente = caminhos::Ambiente {
                        proprio: a.dispositivo.clone(),
                        interfaces: rede_local::lista_ou_nada(rede_local::listar_para_vpns()),
                        liberadas: a.interfaces.clone(),
                        agora_ms: agora_ms(),
                        orcamento: caminhos::ORCAMENTO,
                    };
                    let (caminho_banco, parar_ciclo) = (caminho.clone(), parar.clone());
                    let porta_tcp = porta_tcp_de(&escolhidas);
                    let mut puxar = |endereco: &str, saida: Option<&Saida>| {
                        let resposta = puxar_por(&caminho_banco, endereco, porta_tcp, Some(&parar_ciclo), saida)?;
                        if let Some(fila) = &fila {
                            fila.atendeu_pela_rede(&resposta.dispositivo);
                        }
                        Ok(resposta)
                    };
                    let fim = Instant::now() + ambiente.orcamento;
                    let r = caminhos::ciclo(&conn, &ambiente, &|| parar.load(Ordering::SeqCst), travar, &mut puxar);
                    if let Some(fila) = &fila {
                        fila.agendar(radio::Pedido::novo(&r, ambiente.agora_ms, fim), &parar);
                    }
                }
                Ok(())
            }));
        }

        Motor { parar, urgente, tarefas, radio, portas, problemas, encerrado: false }
    }
}

#[cfg(test)]
pub(super) mod ganchos_de_teste {
    use super::*;

    /// O servidor destes bancos espera antes de aceitar, para as conexões chegarem juntas.
    pub(in crate::troca::sync) static SEGURADOS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    /// Quanto a conferência do banco demora a mais no servidor de cada um destes (um computador lento).
    pub(in crate::troca::sync) static LENTOS: Mutex<Vec<(PathBuf, Duration)>> = Mutex::new(Vec::new());

    pub(super) fn demorar_na_conferencia(caminho: &Path) {
        let lentos = LENTOS.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if let Some((_, quanto)) = lentos.iter().find(|(c, _)| c == caminho) {
            thread::sleep(*quanto);
        }
    }

    /// Os servidores que já estão à espera (veja [`SEGURADOS`]).
    static PARADOS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
    /// Quantas conexões cada servidor recebeu, com o destino delas já decidido (na fila, ou derrubada).
    static CHEGADAS: Mutex<Vec<(PathBuf, usize)>> = Mutex::new(Vec::new());

    pub(super) fn esperar_para_aceitar(caminho: &Path) {
        let segurado = || SEGURADOS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|c| c == caminho);
        if !segurado() {
            return;
        }
        PARADOS.lock().unwrap_or_else(|e| e.into_inner()).push(caminho.to_path_buf());
        while segurado() {
            thread::sleep(Duration::from_millis(2));
        }
        PARADOS.lock().unwrap_or_else(|e| e.into_inner()).retain(|c| c != caminho);
    }

    pub(in crate::troca::sync) fn parado(caminho: &Path) -> bool {
        PARADOS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|c| c == caminho)
    }

    pub(super) fn uma_chegou(caminho: &Path) {
        let mut lista = CHEGADAS.lock().unwrap_or_else(|e| e.into_inner());
        match lista.iter_mut().find(|(c, _)| c == caminho) {
            Some((_, quantas)) => *quantas += 1,
            None => lista.push((caminho.to_path_buf(), 1)),
        }
    }

    pub(in crate::troca::sync) fn chegaram(caminho: &Path) -> usize {
        let lista = CHEGADAS.lock().unwrap_or_else(|e| e.into_inner());
        lista.iter().find(|(c, _)| c == caminho).map_or(0, |(_, quantas)| *quantas)
    }
}

#[cfg(test)]
mod testes_da_porta {
    use super::*;

    /// BUG-20261129-PFEC: o erro "o esquema mudou" não fecha a porta aberta (nem abre a fechada); a restauração pela
    /// metade e a troca desligada fecham.
    #[test]
    fn a_porta_nao_fecha_por_um_erro_passageiro() {
        let mudou: Resultado<bool> = Err(Erro::Banco(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(17),
            Some("database schema has changed".into()),
        )));
        assert!(troca_continua_ligada(&mudou, true), "a porta aberta continua aberta");
        assert!(!troca_continua_ligada(&mudou, false), "e a fechada, fechada");
        let ocupado: Resultado<bool> =
            Err(Erro::Banco(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(5), None)));
        assert!(troca_continua_ligada(&ocupado, true));
        let metade: Resultado<bool> = Err(Erro::validacao(estrutura::RESTAURACAO_PELA_METADE));
        assert!(!troca_continua_ligada(&metade, true), "a restauração pela metade fecha");
        assert!(!troca_continua_ligada(&Ok(false), true), "a troca desligada fecha na hora");
        assert!(troca_continua_ligada(&Ok(true), false));
    }
}
