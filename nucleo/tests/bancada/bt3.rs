//! BT3. Mesmo canal P4 dos caixas aprovados, com o fluxo fragmentado da B-0.
use super::bancada::{self, Duplex, Fluxo, Lado, Sistema, SERVICO};
use rustinho_nucleo::troca::protocolo4::{canal, Identidade};
use serde_json::json;
use std::collections::HashSet;
use std::io::{self, Read, Write};
use std::num::NonZeroUsize;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

const PRAZO: Duration = Duration::from_secs(5);

impl rustinho_nucleo::troca::fluxo::Fluxo for Box<dyn Fluxo> {
    fn preparar(&mut self, _fim: Instant) -> io::Result<()> {
        // As pontas da B-0 já são não bloqueantes.
        Ok(())
    }
}

use std::sync::{atomic::Ordering, Arc, Mutex};

#[derive(Default)]
struct Controle {
    esperas: Vec<(Duration, Duration)>,
    simular_bloqueio: bool,
    falhar_descarga: bool,
    atrasar_descarga: bool,
    parar_na_leitura: bool,
    cortar_escrita: Option<usize>,
    fechou: bool,
}

struct RadioObservado {
    ponta: Box<dyn Fluxo>,
    controle: Arc<Mutex<Controle>>,
    parada: Arc<AtomicBool>,
}

impl Read for RadioObservado {
    fn read(&mut self, dados: &mut [u8]) -> io::Result<usize> {
        {
            let ctrl = self.controle.lock().unwrap();
            if ctrl.simular_bloqueio {
                std::thread::sleep(ctrl.esperas.last().unwrap().0);
                return Err(io::ErrorKind::TimedOut.into());
            }
        }
        let n = self.ponta.read(dados)?;
        if n > 0 && self.controle.lock().unwrap().parar_na_leitura {
            self.parada.store(true, Ordering::SeqCst);
        }
        Ok(n)
    }
}

impl Write for RadioObservado {
    fn write(&mut self, dados: &[u8]) -> io::Result<usize> {
        let mut ctrl = self.controle.lock().unwrap();
        if let Some(saldo) = &mut ctrl.cortar_escrita {
            if *saldo == 0 {
                // A falha é única. Um encerramento que tente drenar o resto
                // do quadro poderia entregá-lo apesar da falha comunicada.
                ctrl.cortar_escrita = None;
                return Err(io::ErrorKind::BrokenPipe.into());
            }
            let n = self.ponta.write(&dados[..dados.len().min(*saldo)])?;
            *saldo -= n;
            return Ok(n);
        }
        self.ponta.write(dados)
    }

    fn flush(&mut self) -> io::Result<()> {
        let ctrl = self.controle.lock().unwrap();
        if ctrl.falhar_descarga {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        if ctrl.atrasar_descarga {
            std::thread::sleep(Duration::from_millis(100));
        }
        self.ponta.flush()
    }
}

impl Drop for RadioObservado {
    fn drop(&mut self) {
        self.controle.lock().unwrap().fechou = true;
    }
}

impl rustinho_nucleo::troca::fluxo::Fluxo for RadioObservado {
    fn preparar(&mut self, fim: Instant) -> io::Result<()> {
        if self.controle.lock().unwrap().simular_bloqueio {
            std::thread::sleep(Duration::from_millis(60));
        }
        let (leitura, escrita) = rustinho_nucleo::troca::fluxo::esperas_ate(fim)?;
        self.controle.lock().unwrap().esperas.push((leitura, escrita));
        Ok(())
    }
}

fn observado(ponta: Box<dyn Fluxo>) -> RadioObservado {
    RadioObservado { ponta, controle: Arc::default(), parada: Arc::default() }
}

struct Ensaio {
    a: canal::CanalAutenticadoCliente,
    b: canal::CanalAutenticadoServidor,
    controle: Arc<Mutex<Controle>>,
    parada: Arc<AtomicBool>,
}

fn canais() -> Ensaio {
    let (a, b) = par();
    let a = observado(a);
    let controle = Arc::clone(&a.controle);
    let parada = Arc::clone(&a.parada);
    let cliente = Identidade::gerar().unwrap();
    let servidor = Identidade::gerar().unwrap();
    let (ca, cb) = (cliente.publica(), servidor.publica());
    let outro =
        std::thread::spawn(move || canal::aceitar_autorizado(b, &servidor, &HashSet::from([ca]), PRAZO, None).unwrap());
    let a = canal::conectar_autorizado(a, &cliente, &HashSet::from([cb]), PRAZO, None).unwrap();
    let b = outro.join().unwrap();
    controle.lock().unwrap().esperas.clear();
    Ensaio { a, b, controle, parada }
}

#[test]
fn parada_antes_de_preparar() {
    let (a, _b) = par();
    let a = observado(a);
    let ctrl = Arc::clone(&a.controle);
    let eu = Identidade::gerar().unwrap();
    let outro = Identidade::gerar().unwrap().publica();
    let parar = AtomicBool::new(true);
    assert!(canal::aceitar_autorizado(a, &eu, &HashSet::from([outro]), PRAZO, Some(&parar)).is_err());
    let estado = ctrl.lock().unwrap();
    assert!(estado.fechou);
    assert!(estado.esperas.is_empty());
}

#[test]
fn transporte_bloqueante_desconta_o_tempo_de_preparar() {
    let mut e = canais();
    e.controle.lock().unwrap().simular_bloqueio = true;
    let prazo = Duration::from_millis(160);
    assert!(e.a.receber_json(4096, prazo, None).is_err());
    let ctrl = e.controle.lock().unwrap();
    let (leitura, escrita) = ctrl.esperas[0];
    let saldo = prazo - Duration::from_millis(60);
    assert!(leitura <= saldo && escrita <= saldo, "leitura {leitura:?}, escrita {escrita:?}");
    assert!(ctrl.fechou);
}

#[test]
fn cada_espera_cabe_no_saldo_do_quadro() {
    let mut e = canais();
    let prazo = Duration::from_millis(80);
    assert!(e.a.receber_json(4096, prazo, None).is_err());
    let esperas = e.controle.lock().unwrap().esperas.clone();
    assert!(esperas.len() > 1);
    assert!(esperas.iter().all(|&(l, e)| l <= prazo && e <= prazo && !l.is_zero() && !e.is_zero()));
    assert!(esperas.last().unwrap().0 < esperas[0].0);
}

#[test]
fn erro_na_descarga_falha_o_envio() {
    let mut e = canais();
    e.controle.lock().unwrap().falhar_descarga = true;
    assert!(e.a.enviar_json(&json!(1), PRAZO, None).is_err());
    assert!(e.controle.lock().unwrap().fechou);
}

#[test]
fn descarga_fora_do_prazo_nao_confirma_envio() {
    let mut e = canais();
    e.controle.lock().unwrap().atrasar_descarga = true;
    assert!(e.a.enviar_json(&json!(1), Duration::from_millis(40), None).is_err());
    assert!(e.controle.lock().unwrap().fechou);
}

#[test]
fn cancelar_leitura_parcial_encerra_a_ponta() {
    let mut e = canais();
    e.b.enviar_json(&json!("x".repeat(800)), PRAZO, None).unwrap();
    e.controle.lock().unwrap().parar_na_leitura = true;
    let erro = e.a.receber_json(4096, PRAZO, Some(&e.parada)).unwrap_err();
    assert!(erro.to_string().contains(canal::TEXTO_TROCA_PAROU));
    assert!(e.controle.lock().unwrap().fechou);
    assert!(e.a.receber_json(4096, PRAZO, None).is_err());
    assert!(e.a.enviar_json(&json!("outro"), PRAZO, None).is_err());
    assert!(e.b.receber_json(4096, PRAZO, None).is_err());
}

#[test]
fn corte_durante_envio_nao_completa_quadro_ao_encerrar() {
    let mut e = canais();
    e.controle.lock().unwrap().cortar_escrita = Some(7);
    assert!(e.a.enviar_json(&json!("mensagem".repeat(80)), PRAZO, None).is_err());
    e.a.encerrar();
    assert!(e.controle.lock().unwrap().fechou);
    assert!(e.b.receber_json(4096, PRAZO, None).is_err());
}

fn par() -> Duplex {
    let mut radios = bancada::montar([Sistema::Linux, Sistema::Windows]).unwrap();
    assert_eq!(radios.sistema(Lado::A), Sistema::Linux);
    assert_eq!(radios.sistema(Lado::B), Sistema::Windows);
    radios.anunciar(Lado::B, SERVICO);
    radios.conectar(Lado::A, SERVICO, NonZeroUsize::new(23).unwrap(), NonZeroUsize::MAX).unwrap()
}

#[test]
fn troca_de_uma_mensagem_por_lado() {
    let (a, b) = par();
    let cliente = Identidade::gerar().unwrap();
    let servidor = Identidade::gerar().unwrap();
    let (ca, cb) = (cliente.publica(), servidor.publica());
    let resposta = std::thread::spawn(move || {
        let mut c = canal::aceitar_autorizado(b, &servidor, &HashSet::from([ca]), PRAZO, None).unwrap();
        assert_eq!(c.chave_do_par(), ca);
        let pedido = c.receber_json(4096, PRAZO, None).unwrap();
        assert_eq!(pedido["texto"], "peça".repeat(200));
        c.enviar_json(&json!({"recebi":pedido["seq"]}), PRAZO, None).unwrap();
        c.encerrar();
    });
    let mut c = canal::conectar_autorizado(a, &cliente, &HashSet::from([cb]), PRAZO, None).unwrap();
    assert_eq!(c.chave_do_par(), cb);
    assert_eq!(c.peer_addr().unwrap_err().kind(), io::ErrorKind::Unsupported);
    c.enviar_json(&json!({"seq":42,"texto":"peça".repeat(200)}), PRAZO, None).unwrap();
    assert_eq!(c.receber_json(4096, PRAZO, None).unwrap(), json!({"recebi":42}));
    resposta.join().unwrap();
}

#[test]
fn pausa_no_radio_respeita_prazo_e_cancelamento() {
    let eu = Identidade::gerar().unwrap();
    let aprovadas = HashSet::from([Identidade::gerar().unwrap().publica()]);
    for cancelar in [false, true] {
        let (a, _outro) = par();
        let parar = AtomicBool::new(cancelar);
        let inicio = Instant::now();
        let prazo = if cancelar { PRAZO } else { Duration::from_millis(80) };
        let erro = canal::aceitar_autorizado(a, &eu, &aprovadas, prazo, Some(&parar)).err().unwrap();
        assert!(inicio.elapsed() < Duration::from_secs(2));
        if cancelar {
            assert!(erro.to_string().contains(canal::TEXTO_TROCA_PAROU));
        } else {
            assert!(inicio.elapsed() >= prazo);
        }
    }
}
