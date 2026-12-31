//! BT6. Rádio da bancada, dois bancos, autenticação e lote reais.
use super::*;
use crate::troca::fluxo::Fluxo as Canal;
use crate::troca::sync::radio::{Escolha, Pedido};
use std::collections::VecDeque;
use std::io::{self, Read, Write};

// Armar o corte só depois do pedido cifrado, sem depender do tamanho da negociação TLS.
struct Corte {
    ponta: Box<dyn Fluxo>,
    saldo: Arc<AtomicUsize>,
}

impl Read for Corte {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        self.ponta.read(bytes)
    }
}

impl Write for Corte {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let limite = self.saldo.load(Ordering::SeqCst);
        if limite == 0 {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        let n = self.ponta.write(&bytes[..bytes.len().min(limite)])?;
        self.saldo.fetch_sub(n, Ordering::SeqCst);
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.ponta.flush()
    }
}

#[derive(Default)]
struct Roteiro {
    desde: Vec<i64>,
    cortar: Option<(usize, usize)>,
    cortou: bool,
}

#[derive(Default)]
struct Simulado {
    servidor: PathBuf,
    roteiro: Arc<Mutex<Roteiro>>,
    atendimentos: Mutex<Vec<thread::JoinHandle<Resultado<()>>>>,
    entradas: Mutex<VecDeque<Box<dyn Fluxo>>>,
    procuras: AtomicUsize,
    tentativas: AtomicUsize,
    quedas: AtomicUsize,
    escutas: AtomicUsize,
    desligou: AtomicBool,
    atraso: AtomicBool,
    recolhendo: AtomicBool,
    sobreposicao: AtomicBool,
    outro_endereco: AtomicBool,
    sem_radio: AtomicBool,
    verificar_banco: Option<PathBuf>,
}

impl Simulado {
    fn novo(l: &Loja) -> Self {
        Self { servidor: l.ca.clone(), ..Default::default() }
    }

    fn verificar_escrita(&self) {
        if let Some(banco) = &self.verificar_banco {
            let conn = abrir_conexao(banco).unwrap();
            conn.busy_timeout(Duration::ZERO).unwrap();
            conn.execute_batch("BEGIN IMMEDIATE; ROLLBACK;").expect("banco livre para o balcão");
        }
    }

    fn abrir(&self) -> Box<dyn Fluxo> {
        self.tentativas.fetch_add(1, Ordering::SeqCst);
        let (a, b) = radios([Sistema::Linux, Sistema::Windows]);
        let (ca, roteiro) = (self.servidor.clone(), self.roteiro.clone());
        let t = thread::spawn(move || {
            let saldo = Arc::new(AtomicUsize::new(usize::MAX));
            let ponta: Box<dyn Fluxo> = Box::new(Corte { ponta: a, saldo: saldo.clone() });
            let mut fio = bluetooth::aceitar(&ca, ponta, None)?;
            let pedido = ler(&mut fio)?;
            let mut conn = abrir_conexao(&ca)?;
            let a = ajustes(&conn)?;
            let corte = {
                let mut r = roteiro.lock().unwrap();
                if pedido["tipo"] == "puxar" {
                    r.desde.push(pedido["desde"].as_i64().unwrap());
                    r.cortar.filter(|(lote, _)| *lote == r.desde.len())
                } else {
                    None
                }
            };
            if let Some((_, bytes)) = corte {
                saldo.store(bytes, Ordering::SeqCst);
            }
            let resposta = atender_pedido(&mut conn, &a, fio.as_mut(), pedido);
            if corte.is_some() {
                assert_eq!(saldo.load(Ordering::SeqCst), 0);
                assert!(resposta.is_err());
                roteiro.lock().unwrap().cortou = true;
            }
            resposta
        });
        self.atendimentos.lock().unwrap().push(t);
        b
    }

    fn reunir(&self) {
        for t in self.atendimentos.lock().unwrap().drain(..) {
            let _ = t.join().unwrap(); // espera-se erro em corte ou dispensa depois da identificação
        }
    }
}

impl AdaptadorBluetooth for Simulado {
    fn pareados(&self, parar: &AtomicBool, fim: Instant) -> io::Result<Vec<EnderecoBluetooth>> {
        self.verificar_escrita();
        assert!(!parar.load(Ordering::SeqCst) && Instant::now() < fim);
        self.procuras.fetch_add(1, Ordering::SeqCst);
        if self.sem_radio.load(Ordering::SeqCst) {
            return Err(io::ErrorKind::NotConnected.into());
        }
        let mut pares = vec![EnderecoBluetooth([1; 6])];
        if self.outro_endereco.load(Ordering::SeqCst) {
            pares.push(EnderecoBluetooth([2; 6]));
        }
        Ok(pares)
    }
    fn conectar(&self, _: EnderecoBluetooth, parar: &AtomicBool, fim: Instant) -> io::Result<Box<dyn Canal>> {
        self.verificar_escrita();
        assert!(!parar.load(Ordering::SeqCst) && Instant::now() < fim);
        Ok(Box::new(self.abrir()))
    }
    fn anunciar_e_aceitar(&self, _: &AtomicBool, _: Instant) -> io::Result<Option<Box<dyn Canal>>> {
        if self.recolhendo.load(Ordering::SeqCst) {
            self.sobreposicao.store(true, Ordering::SeqCst);
        }
        self.escutas.fetch_add(1, Ordering::SeqCst);
        if self.quedas.try_update(Ordering::SeqCst, Ordering::SeqCst, |x| x.checked_sub(1)).is_ok() {
            panic!("queda simulada do adaptador");
        }
        Ok(self.entradas.lock().unwrap().pop_front().map(|f| Box::new(f) as Box<dyn Canal>))
    }
    fn encerrar(&self, fim: Instant) -> io::Result<()> {
        if self.atraso.swap(false, Ordering::SeqCst) {
            self.recolhendo.store(true, Ordering::SeqCst);
            thread::sleep(fim.saturating_duration_since(Instant::now()).min(Duration::from_millis(3400)));
            self.recolhendo.store(false, Ordering::SeqCst);
        }
        self.desligou.store(true, Ordering::SeqCst);
        Ok(())
    }
}

fn ciclo(l: &Loja, radio: &Simulado, estado: &mut Escolha, ms: i64, saldo: Duration) -> caminhos::Resumo {
    let mut amb = caminhos::Ambiente::novo(&l.b.dispositivo, ms);
    amb.orcamento = saldo;
    let fim = Instant::now() + saldo;
    let r = caminhos::ciclo(&l.b.conn, &amb, &|| false, travar, &mut |endereco, saida| {
        cliente::puxar_por(&l.cb, endereco, 0, None, saida)
    });
    estado.completar(&l.cb, radio, Pedido::novo(&r, ms, fim));
    radio.reunir();
    r
}

fn iniciar(caminho: &Path, radio: Arc<Simulado>) -> Motor {
    Motor::iniciar_com_bluetooth(caminho.to_owned(), 0, 0, Some(radio))
}

fn abrir_servico(caminho: &Path, radio: Arc<Simulado>) -> crate::Servico {
    crate::Servico::abrir_com_bluetooth(caminho, radio).unwrap()
}

fn cursor(l: &Loja) -> (i64, String, String) {
    l.b.conn
        .query_row("SELECT cursor,marca,geracao FROM sync_par WHERE dispositivo=?1", [&l.a.dispositivo], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap()
}

fn contar(l: &Loja, nome: &str) -> i64 {
    l.b.conn.query_row("SELECT COUNT(*) FROM pessoa WHERE nome=?1", [nome], |r| r.get(0)).unwrap()
}

fn esperar(tempo: Duration, pronto: impl Fn() -> bool) {
    let fim = Instant::now() + tempo;
    while !pronto() {
        assert!(Instant::now() < fim, "não houve resposta no prazo da bancada");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn corte_na_resposta_preserva_dados_e_marca_e_retorna_uma_vez() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let mut ms = agora_ms();
    cliente::puxar_por_bluetooth(&l.cb, &l.a.dispositivo, None, || Ok(radio.abrir())).unwrap();
    radio.reunir();
    for bytes in [1, 17, 200] {
        let nome = format!("Fictício BT6 no corte {bytes}");
        cliente(&l.a, &l.ana, &nome);
        let antes = (cursor(&l), seq_maxima(&l.b.conn).unwrap());
        *radio.roteiro.lock().unwrap() = Roteiro { cortar: Some((1, bytes)), ..Default::default() };
        ciclo(&l, &radio, &mut estado, ms, caminhos::ORCAMENTO);
        assert!(radio.roteiro.lock().unwrap().cortou, "faltou o corte depois de {bytes} bytes");
        assert_eq!(contar(&l, &nome), 0);
        assert_eq!((cursor(&l), seq_maxima(&l.b.conn).unwrap()), antes);
        let chamadas = radio.tentativas.load(Ordering::SeqCst);
        ciclo(&l, &radio, &mut estado, ms + 1, caminhos::ORCAMENTO);
        assert_eq!(radio.tentativas.load(Ordering::SeqCst), chamadas, "respeita a espera da rota");
        ms += rede_local::espera_ms(1) + 1;
        ciclo(&l, &radio, &mut estado, ms, caminhos::ORCAMENTO);
        assert_eq!(contar(&l, &nome), 1);
        assert_eq!(cursor(&l).0, seq_maxima(&l.a.conn).unwrap());
        assert_eq!(radio.roteiro.lock().unwrap().desde, [antes.0 .0, antes.0 .0]);
        ms += 4000;
    }
}

#[test]
fn segundo_lote_cortado_retorna_por_tcp_e_o_radio_cede_a_vez() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let ms = agora_ms();
    cliente::puxar_por_bluetooth(&l.cb, &l.a.dispositivo, None, || Ok(radio.abrir())).unwrap();
    radio.reunir();
    config::gravar(&l.a.conn, "sync_lote_teste", "1").unwrap();
    let inicio = cursor(&l).0;
    for n in ["Primeiro fictício", "Segundo fictício", "Terceiro fictício"] {
        cliente(&l.a, &l.ana, n);
    }
    *radio.roteiro.lock().unwrap() = Roteiro { cortar: Some((2, 47)), ..Default::default() };
    ciclo(&l, &radio, &mut estado, ms, caminhos::ORCAMENTO);
    assert!(radio.roteiro.lock().unwrap().cortou);
    assert!(cursor(&l).0 > inicio && cursor(&l).0 < seq_maxima(&l.a.conn).unwrap());
    assert_eq!(radio.roteiro.lock().unwrap().desde, [inicio, cursor(&l).0]);
    let (_motor, pt) = motor(&l.ca);
    let ip = format!("127.0.0.1:{pt}");
    registrar_par(&l.b.conn, &l.a.dispositivo, "Caixa A", &ip).unwrap();
    let chamadas = radio.tentativas.load(Ordering::SeqCst);
    let r = ciclo(&l, &radio, &mut estado, ms + 31000, caminhos::ORCAMENTO);
    assert!(r.tentativas.iter().any(|t| t.ok && t.dispositivo == l.a.dispositivo));
    for n in ["Primeiro fictício", "Segundo fictício", "Terceiro fictício"] {
        assert_eq!(contar(&l, n), 1);
    }
    assert_eq!(cursor(&l).0, seq_maxima(&l.a.conn).unwrap());
    assert_eq!(radio.tentativas.load(Ordering::SeqCst), chamadas, "a rede voltou");
    assert_eq!(radio.roteiro.lock().unwrap().desde.len(), 2);
}

#[test]
fn prazo_esgotado_nao_inicia_radio_e_ip_sem_resposta_cede_a_vez() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let ms = agora_ms();
    let nome = "Fictício BT6 sem rede";
    cliente(&l.a, &l.ana, nome);
    ciclo(&l, &radio, &mut estado, ms, Duration::ZERO);
    assert_eq!(radio.procuras.load(Ordering::SeqCst), 0);
    registrar_par(&l.b.conn, &l.a.dispositivo, "A", "127.0.0.1:0").unwrap();
    let r = ciclo(&l, &radio, &mut estado, ms + 4000, caminhos::ORCAMENTO);
    assert!(r.tentativas.iter().any(|t| !t.ok));
    assert_eq!(contar(&l, nome), 1, "a puxada deve ocorrer no mesmo ciclo");
    assert_eq!(radio.roteiro.lock().unwrap().desde.len(), 1);
}

#[test]
fn dois_enderecos_do_mesmo_caixa_sem_historico_puxam_uma_vez() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    radio.outro_endereco.store(true, Ordering::SeqCst);
    let mut estado = Escolha::default();
    let nome = "Fictício BT6 em dois rádios";
    cliente(&l.a, &l.ana, nome);
    ciclo(&l, &radio, &mut estado, agora_ms(), caminhos::ORCAMENTO);
    assert_eq!(contar(&l, nome), 1);
    assert_eq!(radio.roteiro.lock().unwrap().desde, [0]);
    assert!(caminhos::todas(&l.b.conn).unwrap().is_empty());
}

#[test]
fn ip_ja_atendeu_quando_o_radio_descobre_o_caixa_pela_primeira_vez() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let (_motor, pt) = motor(&l.ca);
    let ip = format!("127.0.0.1:{pt}");
    registrar_par(&l.b.conn, &l.a.dispositivo, "A", &ip).unwrap();
    let nome = "Fictício BT6 em dois caminhos";
    cliente(&l.a, &l.ana, nome);
    let r = ciclo(&l, &radio, &mut estado, agora_ms(), caminhos::ORCAMENTO);
    assert!(r.tentativas.iter().any(|t| t.ok && t.dispositivo == l.a.dispositivo));
    assert!(radio.procuras.load(Ordering::SeqCst) > 0, "identifica candidatos sem puxar duas vezes");
    assert_eq!(contar(&l, nome), 1);
    assert!(radio.roteiro.lock().unwrap().desde.is_empty());
}

#[test]
fn mesmo_radio_passou_a_outro_caixa_aprovado_enquanto_primeiro_usa_ip() {
    let l = Loja::nova();
    let cc = temp("bt6-c");
    let c = aprovar_sem_rede(&l.a, &l.ana, &cc, "Caixa C");
    let mut radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let ms = agora_ms();
    ciclo(&l, &radio, &mut estado, ms, caminhos::ORCAMENTO);
    assert!(cliente::completo_antes(&l.b.conn, &l.a.dispositivo).unwrap());
    let ctx = p4::contexto_ou_motivo(&l.b.conn, &l.cb).unwrap();
    assert!(ctx.chave_de(&l.b.conn, &c.dispositivo).unwrap().is_some());

    // A continua no IP. Sem desaparecer do pareamento, o rádio começa a atender C.
    let (_motor, pt) = motor(&l.ca);
    let ip = format!("127.0.0.1:{pt}");
    cliente::puxar(&cc, &ip, 0).unwrap();
    registrar_par(&l.b.conn, &l.a.dispositivo, "A", &ip).unwrap();
    let nome = "Fictício BT6 no novo caixa";
    cliente(&c, &l.ana, nome);
    assert!(!tem_cliente(&l.a, nome));
    radio.servidor = cc;
    *radio.roteiro.lock().unwrap() = Roteiro::default();
    let r = ciclo(&l, &radio, &mut estado, ms + 4_000, caminhos::ORCAMENTO);
    assert!(r.tentativas.iter().any(|t| t.ok && t.dispositivo == l.a.dispositivo));
    assert_eq!(contar(&l, nome), 1, "o rádio mudou para C, com aprovação já conhecida");
    assert!(cliente::completo_antes(&l.b.conn, &c.dispositivo).unwrap());
    assert_eq!(radio.roteiro.lock().unwrap().desde, [0]);
    assert_eq!(caminhos::dono_do_endereco(&l.b.conn, &ip).unwrap().as_ref(), Some(&l.a.dispositivo));
}

#[test]
fn retirada_conhecida_nao_libera_puxada_no_retorno_do_radio() {
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    let mut estado = Escolha::default();
    let ms = agora_ms();
    ciclo(&l, &radio, &mut estado, ms, caminhos::ORCAMENTO);
    assert!(cliente::completo_antes(&l.b.conn, &l.a.dispositivo).unwrap());
    let antes = cursor(&l);
    l.retirar();
    let nome = "Fictício BT6 depois da retirada";
    cliente(&l.a, &l.ana, nome);
    ciclo(&l, &radio, &mut estado, ms + 4000, caminhos::ORCAMENTO);
    assert_eq!(cursor(&l), antes);
    assert_eq!(contar(&l, nome), 0);
}

#[test]
fn bt7_sync_ler_so_indica_radio_apos_a_troca_e_retira_na_queda() {
    thread::spawn(|| {
        crate::portatil::PORTAS_DE_TESTE.set(Some((0, 0)));
        let l = Loja::nova();
        let radio = Arc::new(Simulado::novo(&l));
        cliente(&l.a, &l.ana, "Fictício BT7");
        let mut s = abrir_servico(&l.cb, radio.clone());
        let par = |s: &mut crate::Servico| {
            let leitura = ok(s, "sync_ler", json!({}));
            leitura["pares"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["dispositivo"] == l.a.dispositivo)
                .cloned()
                .unwrap_or(Value::Null)
        };
        assert_ne!(par(&mut s)["via"], "Bluetooth");
        esperar(Duration::from_secs(10), || tem_cliente(&l.b, "Fictício BT7"));
        radio.reunir();
        let fim = Instant::now() + Duration::from_secs(2);
        let mut p = par(&mut s);
        while p["via"] != "Bluetooth" && Instant::now() < fim {
            thread::sleep(Duration::from_millis(30));
            p = par(&mut s);
        }
        assert_eq!(p["via"], "Bluetooth", "{p}");
        assert!(!p["sincronizadoEm"].as_str().unwrap().is_empty());
        assert!(!p.to_string().contains("01:01:01:01:01:01"));
        radio.sem_radio.store(true, Ordering::SeqCst);
        let consultas = radio.procuras.load(Ordering::SeqCst);
        esperar(Duration::from_secs(9), || radio.procuras.load(Ordering::SeqCst) > consultas);
        let fim = Instant::now() + Duration::from_secs(1);
        while par(&mut s)["via"] == "Bluetooth" && Instant::now() < fim {
            thread::sleep(Duration::from_millis(20));
        }
        assert_ne!(par(&mut s)["via"], "Bluetooth");
        assert_eq!(contar(&l, "Fictício BT7"), 1);
        drop(s);
        radio.reunir();
    })
    .join()
    .unwrap();
}

#[test]
fn bt7_ip_confirmado_nao_espera_o_proximo_caixa_para_ocultar_o_radio() {
    thread::spawn(|| {
        crate::portatil::PORTAS_DE_TESTE.set(Some((0, 0)));
        let l = Loja::nova();
        let radio = Arc::new(Simulado::novo(&l));
        let cc = temp("bt7-c");
        let c = aprovar_sem_rede(&l.a, &l.ana, &cc, "Caixa C");
        cliente(&l.a, &l.ana, "Primeira troca pelo rádio");
        let mut s = abrir_servico(&l.cb, radio.clone());
        let par = |s: &mut crate::Servico| {
            let leitura = ok(s, "sync_ler", json!({}));
            leitura["pares"]
                .as_array()
                .unwrap()
                .iter()
                .find(|p| p["dispositivo"] == l.a.dispositivo)
                .cloned()
                .unwrap_or(Value::Null)
        };
        // Só a preparação espera: com o computador ocupado, a troca pelo rádio passa do prazo de uma rodada e é tentada de
        // novo na outra. O que se prova (o rádio some enquanto o segundo caixa ainda não respondeu) não tem espera.
        const PREPARO: Duration = Duration::from_secs(90);
        let fim = Instant::now() + PREPARO;
        let mut p = par(&mut s);
        while p["via"] != "Bluetooth" && Instant::now() < fim {
            thread::sleep(Duration::from_millis(50));
            p = par(&mut s);
        }
        assert_eq!(p["via"], "Bluetooth", "{p}");
        radio.reunir();
        let (_motor, porta) = motor(&l.ca);
        let primeiro = format!("127.0.0.1:{porta}");
        let lento = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        lento.set_nonblocking(true).unwrap();
        let outro = lento.local_addr().unwrap().to_string();
        let ms = agora_ms();
        caminhos::aprender(&l.b.conn, &c.dispositivo, "Caixa C", &outro, ms - 100).unwrap();
        caminhos::aprender(&l.b.conn, &l.a.dispositivo, "Caixa A", &primeiro, ms).unwrap();
        cliente(&l.a, &l.ana, "Segunda troca pela rede");
        let fim = Instant::now() + PREPARO;
        let conexao = loop {
            match lento.accept() {
                Ok((fio, _)) => break fio,
                Err(e) if e.kind() == io::ErrorKind::WouldBlock && Instant::now() < fim => {
                    thread::sleep(Duration::from_millis(20))
                }
                Err(e) => panic!("O segundo caixa não recebeu o pedido: {e} {:?}", caminhos::todas(&l.b.conn)),
            }
        };
        // O primeiro já registrou o sucesso pela rede. O segundo ainda não respondeu.
        assert!(tem_cliente(&l.b, "Segunda troca pela rede"));
        let atual = par(&mut s);
        assert_eq!(atual["endereco"], primeiro);
        assert!(atual["caminhos"].as_array().unwrap().iter().any(|c| c["emUso"] == true));
        assert_ne!(atual["via"], "Bluetooth", "{atual}");
        drop(conexao);
        drop(s);
        radio.reunir();
    })
    .join()
    .unwrap();
}

#[test]
fn motor_ouve_e_puxa_sem_rede_e_desliga_com_a_troca() {
    let l = Loja::nova();
    let radio = Arc::new(Simulado::novo(&l));
    let nome = "Fictício BT6 no motor";
    cliente(&l.a, &l.ana, nome);
    let mut m = iniciar(&l.cb, radio.clone());
    esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > 0);
    let (a, b) = radios([Sistema::Windows, Sistema::Linux]);
    radio.entradas.lock().unwrap().push_back(b);
    let mut fio = bluetooth::conectar(&l.ca, a, &l.b.dispositivo, None).unwrap();
    fio.enviar(&pedido(&l.a)).unwrap();
    assert_eq!(ler(&mut fio).unwrap()["dispositivo"], l.b.dispositivo);
    esperar(Duration::from_secs(9), || tem_cliente(&l.b, nome));
    assert_eq!(contar(&l, nome), 1);
    salvar_ajustes(&l.b.conn, false, "").unwrap();
    esperar(Duration::from_secs(2), || radio.desligou.load(Ordering::SeqCst));
    assert!(m.encerrar(Duration::from_secs(3)));
    radio.reunir();
}

#[test]
fn durante_a_descoberta_e_a_conexao_o_banco_fica_livre() {
    let l = Loja::nova();
    let radio = Simulado { verificar_banco: Some(l.cb.clone()), ..Simulado::novo(&l) };
    config::gravar(&l.a.conn, "sync_lote_teste", "3").unwrap();
    ciclo(&l, &radio, &mut Escolha::default(), agora_ms(), caminhos::ORCAMENTO);
    assert!(radio.procuras.load(Ordering::SeqCst) > 0);
    assert!(radio.tentativas.load(Ordering::SeqCst) > 1);
    assert!(cliente::completo_antes(&l.b.conn, &l.a.dispositivo).unwrap());
}

#[test]
fn durante_a_espera_de_entrada_desligar_a_troca_encerra_o_radio() {
    let l = Loja::nova();
    let radio = Arc::new(Simulado::novo(&l));
    let (_silencioso, b) = radios([Sistema::Linux; 2]);
    radio.entradas.lock().unwrap().push_back(b);
    let mut m = iniciar(&l.cb, radio.clone());
    esperar(Duration::from_secs(2), || radio.entradas.lock().unwrap().is_empty());
    thread::sleep(Duration::from_millis(100));
    salvar_ajustes(&l.b.conn, false, "").unwrap();
    esperar(Duration::from_secs(2), || radio.desligou.load(Ordering::SeqCst));
    assert!(m.encerrar(Duration::from_secs(3)));
}

#[test]
fn falha_da_tarefa_do_radio_preserva_venda_e_motor_ip() {
    let l = Loja::nova();
    let radio = Arc::new(Simulado::novo(&l));
    radio.quedas.store(crate::supervisao::QUEDAS_MAXIMAS, Ordering::SeqCst);
    let mut m = iniciar(&l.ca, radio.clone());
    let (pt, udp) = m.portas(Duration::from_secs(4)).unwrap();
    esperar(Duration::from_secs(3), || radio.quedas.load(Ordering::SeqCst) == 0);
    let mut s = crate::Servico::abrir_para_teste(&l.ca, false).unwrap();
    entrar(&mut s, &l.ana);
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Fictício BT6");
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("3");
    let p = ok(&mut s, "produto_salvar", f);
    ok(&mut s, "caixa_abrir", json!({"valor":"0"}));
    let v = crate::troca::sync::testes_precos_acabamento::vender(&mut s, p["id"].as_str().unwrap());
    assert_eq!(v["ok"], true, "{v}");
    assert!(!m.tem_tarefa_terminada(), "a queda do rádio não deve reiniciar o IP");
    assert_eq!(m.portas(Duration::ZERO), Some((pt, udp)));
    cliente::puxar(&l.cb, &format!("127.0.0.1:{pt}"), 0).unwrap();
    assert_eq!(l.b.conn.query_row("SELECT COUNT(*) FROM venda", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
    assert!(m.encerrar(Duration::from_secs(3)));
}

#[test]
fn servico_preserva_adaptador_quando_servidor_ip_precisa_reiniciar() {
    thread::spawn(|| {
        crate::portatil::PORTAS_DE_TESTE.set(Some((0, 0)));
        let l = Loja::nova();
        let radio = Arc::new(Simulado::novo(&l));
        let mut s = abrir_servico(&l.ca, radio.clone());
        entrar(&mut s, &l.ana);
        esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > 0);
        crate::supervisao::provocar_queda(&l.ca, "servidor", crate::supervisao::QUEDAS_MAXIMAS);
        esperar(Duration::from_secs(4), || {
            crate::supervisao::situacao(&l.ca).paradas.iter().any(|(nome, _)| *nome == "servidor")
        });
        ok(&mut s, "sync_tentar_novamente", json!({}));
        assert!(!radio.desligou.load(Ordering::SeqCst), "o anúncio ativo não pertence ao IP");
        let n = radio.escutas.load(Ordering::SeqCst);
        esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > n);
        assert!(crate::supervisao::situacao(&l.ca).paradas.is_empty());
        drop(s);
        assert!(radio.desligou.load(Ordering::SeqCst), "o encerramento do serviço recolhe o anúncio");
    })
    .join()
    .unwrap();
}

#[test]
fn reinicio_da_rede_nao_sobrepoe_anuncio_ao_encerramento_tardio() {
    thread::spawn(|| {
        crate::portatil::PORTAS_DE_TESTE.set(Some((0, 0)));
        let l = Loja::nova();
        let radio = Arc::new(Simulado::novo(&l));
        let mut s = abrir_servico(&l.ca, radio.clone());
        entrar(&mut s, &l.ana);
        esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > 0);
        radio.atraso.store(true, Ordering::SeqCst);
        crate::supervisao::provocar_queda(&l.ca, "servidor", crate::supervisao::QUEDAS_MAXIMAS);
        esperar(Duration::from_secs(4), || {
            crate::supervisao::situacao(&l.ca).paradas.iter().any(|(nome, _)| *nome == "servidor")
        });
        ok(&mut s, "sync_tentar_novamente", json!({}));
        esperar(Duration::from_secs(5), || !radio.recolhendo.load(Ordering::SeqCst));
        let n = radio.escutas.load(Ordering::SeqCst);
        esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > n);
        assert!(!radio.sobreposicao.load(Ordering::SeqCst), "o encerramento antigo pode derrubar a nova escuta");
        drop(s);
        assert!(radio.desligou.load(Ordering::SeqCst));
    })
    .join()
    .unwrap();
}

#[test]
fn reinicio_so_do_radio_reabre_sem_interromper_a_rede() {
    thread::spawn(|| {
        crate::portatil::PORTAS_DE_TESTE.set(Some((0, 0)));
        let l = Loja::nova();
        let radio = Arc::new(Simulado::novo(&l));
        radio.quedas.store(crate::supervisao::QUEDAS_MAXIMAS, Ordering::SeqCst);
        let mut s = abrir_servico(&l.ca, radio.clone());
        entrar(&mut s, &l.ana);
        esperar(Duration::from_secs(4), || {
            crate::supervisao::situacao(&l.ca).paradas.iter().any(|(nome, _)| *nome == "bluetooth_entrada")
        });
        let n = radio.escutas.load(Ordering::SeqCst);
        ok(&mut s, "sync_tentar_novamente", json!({}));
        esperar(Duration::from_secs(2), || radio.escutas.load(Ordering::SeqCst) > n);
        let tarefas = crate::supervisao::tarefas(&l.ca);
        assert_eq!(tarefas.iter().find(|(n, _)| *n == "servidor").unwrap().1.inicios, 1);
        assert!(crate::supervisao::situacao(&l.ca).paradas.is_empty());
        assert!(tarefas.iter().all(|(_, t)| t.maximo_rodando <= 1));
    })
    .join()
    .unwrap();
}

#[test]
fn reinicio_com_resumo_lento_nao_gasta_prazo_do_servidor() {
    use crate::troca::sync::conferencia::ganchos_de_teste::{ADIANTADO, DEMORA};
    let l = Loja::nova();
    let radio = Simulado::novo(&l);
    cliente::puxar_por_bluetooth(&l.cb, &l.a.dispositivo, None, || Ok(radio.abrir())).unwrap();
    radio.reunir();
    config::gravar(&l.b.conn, "sync_resumo_teste", "sempre").unwrap();
    ADIANTADO.set(Duration::from_secs(20 * 60));
    DEMORA.set(PRAZO_DO_PEDIDO + Duration::from_millis(700));
    let nome = "Fictício BT6 resumo demorado";
    cliente(&l.a, &l.ana, nome);
    ciclo(&l, &radio, &mut Escolha::default(), agora_ms(), caminhos::ORCAMENTO);
    assert!(DEMORA.take().is_zero(), "a prova precisa calcular o resumo");
    assert_eq!(contar(&l, nome), 1, "o resumo não deve consumir o prazo do pedido");
}
