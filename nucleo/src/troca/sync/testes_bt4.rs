//! BT4. Rádio em memória, dois bancos distintos e o canal TLS usado pelo Rustinho.
use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::{acao, canal};
use crate::troca::sync::apoio_beta::*;
use std::num::NonZeroUsize;

#[path = "../../../tests/bancada/mod.rs"]
mod bancada;
#[path = "testes_bt5.rs"]
mod testes_bt5;
#[path = "testes_bt6.rs"]
mod testes_bt6;
use bancada::{Duplex, Fluxo, Lado, Sistema, SERVICO};

impl crate::troca::fluxo::Fluxo for Box<dyn Fluxo> {
    fn preparar(&mut self, _: Instant) -> std::io::Result<()> {
        Ok(()) // A B-0 devolve WouldBlock.
    }
}

type FioDeTeste = Box<dyn Fio + Send>;

fn radios(sistemas: [Sistema; 2]) -> Duplex {
    let mut b = bancada::montar(sistemas).unwrap();
    assert_eq!(b.sistema(Lado::B), sistemas[1]);
    b.anunciar(Lado::B, SERVICO);
    b.conectar(Lado::A, SERVICO, NonZeroUsize::new(37).unwrap(), NonZeroUsize::MAX).unwrap()
}

// O canal da BT3 sozinho, sem a conferência de sessão da BT4.
mod bt3 {
    use super::*;

    pub(super) fn conectar(
        caminho: &Path,
        fluxo: impl crate::troca::fluxo::Fluxo,
        _dono: &str,
        parar: Option<&AtomicBool>,
    ) -> Resultado<FioDeTeste> {
        let conn = abrir_conexao(caminho)?;
        let ctx = p4::contexto_ou_motivo(&conn, caminho)?;
        let canal = canal::conectar_autorizado(
            fluxo,
            &ctx.identidade.identidade,
            &ctx.outras_autorizadas(&conn)?,
            p4::PRAZO_DO_APERTO,
            parar,
        )?;
        Ok(Box::new(p4::FioP4::novo(canal)))
    }

    pub(super) fn aceitar(
        caminho: &Path,
        fluxo: impl crate::troca::fluxo::Fluxo,
        parar: Option<&AtomicBool>,
    ) -> Resultado<FioDeTeste> {
        let conn = abrir_conexao(caminho)?;
        let ctx = p4::contexto_ou_motivo(&conn, caminho)?;
        let canal = canal::aceitar_autorizado(
            fluxo,
            &ctx.identidade.identidade,
            &ctx.outras_autorizadas(&conn)?,
            p4::PRAZO_DO_APERTO,
            parar,
        )?;
        Ok(Box::new(p4::FioP4::novo(canal)))
    }
}

use super::bluetooth;

struct Loja {
    a: Banco,
    b: Banco,
    ana: String,
    ca: PathBuf,
    cb: PathBuf,
}

impl Loja {
    fn nova() -> Self {
        let (ca, cb) = (temp("bt4-a"), temp("bt4-b"));
        let (a, ana) = loja_beta_em_arquivo(&ca, "Caixa A");
        let b = aprovar_sem_rede(&a, &ana, &cb, "Caixa B");
        Self { a, b, ana, ca, cb }
    }

    fn retirar(&self) {
        let autor = acao::abrir(&self.a.conn, "1234", acao::Quem::SoDoUsuario(&self.ana)).unwrap();
        assert_eq!(retirar_caixa_beta(&self.a.conn, &self.ca, &autor, &self.b.dispositivo, "", "teste").unwrap(), 1);
        assert!(retirado(&self.a.conn, &self.b.dispositivo).unwrap());
    }

    fn abrir(&self) -> (FioDeTeste, FioDeTeste) {
        let (a, b) = ligar(&self.ca, &self.cb, &self.a.dispositivo, [Sistema::Linux, Sistema::Windows]);
        (a.unwrap(), b.unwrap())
    }
}

fn ligar(ca: &Path, cb: &Path, dono: &str, sistemas: [Sistema; 2]) -> (Resultado<FioDeTeste>, Resultado<FioDeTeste>) {
    let (a, b) = radios(sistemas);
    thread::scope(|s| {
        let servidor = s.spawn(|| bluetooth::aceitar(ca, a, None));
        let cliente = bluetooth::conectar(cb, b, dono, None);
        (servidor.join().unwrap(), cliente)
    })
}

fn pedido(b: &Banco) -> Value {
    json!({"tipo":"puxar", "protocolo":PROTOCOLO, "dispositivo":b.dispositivo,
           "raiz":crate::loja::resumo_da_raiz(&b.conn).unwrap().unwrap(),
           "esquema":estrutura::versao_da_estrutura(),"recursos":RECURSOS,"desde":0})
}

fn ler(fio: &mut FioDeTeste) -> Resultado<Value> {
    fio.receber(TAMANHO_MAXIMO, PRAZO_DO_PEDIDO, None)
}

#[test]
fn so_o_aprovado_recebe_e_aplica_o_lote() {
    for sistemas in [[Sistema::Linux; 2], [Sistema::Windows; 2], [Sistema::Linux, Sistema::Windows]] {
        let mut l = Loja::nova();
        let cliente_teste = "Cliente fictício da prova BT4";
        cliente(&l.a, &l.ana, cliente_teste);
        assert!(!tem_cliente(&l.b, cliente_teste));
        let (a, b) = ligar(&l.ca, &l.cb, "", sistemas);
        let (mut a, mut b) = (a.unwrap(), b.unwrap());
        assert!(a.origem().is_none() && b.origem().is_none());
        assert_eq!(a.chave_do_par(), Some(identidade_deste_caixa(&l.cb).unwrap().identidade.publica()));
        assert_eq!(b.chave_do_par(), Some(identidade_deste_caixa(&l.ca).unwrap().identidade.publica()));
        b.enviar(&pedido(&l.b)).unwrap();
        let p = ler(&mut a).unwrap();
        let conf = ajustes(&l.a.conn).unwrap();
        atender_pedido(&mut l.a.conn, &conf, a.as_mut(), p).unwrap();
        let resposta = ler(&mut b).unwrap();
        let lista: Vec<Alteracao> = serde_json::from_value(resposta["alteracoes"].clone()).unwrap();
        assert!(aplicar(&mut l.b.conn, &lista).unwrap() > 0);
        assert!(tem_cliente(&l.b, cliente_teste));
    }
}

#[test]
fn pareamento_mesmo_com_convite_ativo_nao_autoriza() {
    let l = Loja::nova();
    let cc = temp("bt4-pareado");
    let mut s = caixa_novo(&cc);
    let id = ok(&mut s, "p4_identidade", json!({}));
    let _convite = convite_da_loja(&l.ca, &l.ana, id["codigoPedido"].as_str().unwrap());
    let ctx = p4::contexto_ou_motivo(&l.a.conn, &l.ca).unwrap();
    assert!(p4::tem_convite_ativo(&l.a.conn, &ctx.loja).unwrap());
    let (a, c) = radios([Sistema::Linux; 2]);
    thread::scope(|escopo| {
        let ca = &l.ca;
        let servidor = escopo.spawn(|| bluetooth::aceitar(ca, a, None));
        let id = identidade_deste_caixa(&cc).unwrap();
        let chaves = std::collections::HashSet::from([ctx.eu()]);
        let canal = canal::conectar_autorizado(c, &id.identidade, &chaves, p4::PRAZO_DO_APERTO, None);
        if let Ok(mut canal) = canal {
            let _ = canal.enviar_json(&pedido(&l.b), PRAZO_DO_PEDIDO, None);
            assert!(canal.receber_json(TAMANHO_MAXIMO, PRAZO_DO_PEDIDO, None).is_err());
        }
        assert!(servidor.join().unwrap().is_err());
    });
    assert!(p4::tem_convite_ativo(&l.a.conn, &ctx.loja).unwrap());
}

#[test]
fn par_retirado_nao_abre_de_novo() {
    let l = Loja::nova();
    l.retirar();
    let (a, _) = ligar(&l.ca, &l.cb, "", [Sistema::Linux; 2]);
    assert!(a.is_err());
}

#[test]
fn outra_loja_recusada_mesmo_se_as_duas_aprovaram_as_mesmas_chaves() {
    let (ca, cb) = (temp("bt4-raiz-a"), temp("bt4-raiz-b"));
    let (a, ana) = loja_beta_em_arquivo(&ca, "Caixa A");
    let (b, bia) = loja_beta_em_arquivo(&cb, "Caixa B");
    let ka = identidade_deste_caixa(&ca).unwrap().identidade.publica();
    let kb = identidade_deste_caixa(&cb).unwrap().identidade.publica();
    aprovar_de_mentira(&a, &ana, kb, &b.dispositivo, "Caixa B");
    aprovar_de_mentira(&b, &bia, ka, &a.dispositivo, "Caixa A");
    assert_ne!(crate::loja::resumo_da_raiz(&a.conn).unwrap(), crate::loja::resumo_da_raiz(&b.conn).unwrap());
    let (a, b) = ligar(&ca, &cb, "", [Sistema::Windows; 2]);
    assert!(a.is_err() && b.is_err());
}

#[test]
fn dispositivo_esperado_nao_e_o_que_respondeu() {
    let l = Loja::nova();
    let c = aprovar_sem_rede(&l.a, &l.ana, &temp("bt4-c"), "Caixa C");
    let (_, a) = ligar(&l.cb, &l.ca, &c.dispositivo, [Sistema::Windows; 2]);
    assert!(a.is_err());
}

#[test]
fn retirada_conhecida_impede_proximo_envio_e_fecha_o_canal() {
    let l = Loja::nova();
    let (mut a, mut b) = l.abrir();
    let p = pedido(&l.a);
    a.enviar(&p).unwrap();
    assert_eq!(ler(&mut b).unwrap()["dispositivo"], l.a.dispositivo);
    l.retirar();
    assert!(a.enviar(&p).is_err(), "o segundo lote saiu depois da retirada");
    assert!(ler(&mut b).is_err());
}

#[test]
fn retirada_conhecida_impede_entregar_lote_ja_na_fila() {
    let l = Loja::nova();
    let (mut a, mut b) = l.abrir();
    b.enviar(&pedido(&l.b)).unwrap();
    l.retirar();
    assert!(ler(&mut a).is_err(), "o lote já na fila foi entregue depois da retirada");
    assert!(b.enviar(&pedido(&l.b)).is_err());
}

#[test]
fn desligar_a_troca_interrompe_a_sessao_sem_reaproveitar_o_canal() {
    let l = Loja::nova();
    let (mut a, _b) = l.abrir();
    let p = pedido(&l.a);
    config::gravar(&l.a.conn, "sync_ligado", "0").unwrap();
    assert!(a.enviar(&p).is_err());
    config::gravar(&l.a.conn, "sync_ligado", "1").unwrap();
    assert!(a.enviar(&p).is_err());
}

#[test]
fn dispositivo_do_banco_tem_de_corresponder_a_chave_local() {
    let l = Loja::nova();
    config::gravar(&l.a.conn, "dispositivo_id", "outro").unwrap();
    let (a, _) = ligar(&l.ca, &l.cb, "", [Sistema::Linux; 2]);
    assert!(a.is_err());
}

#[test]
fn nao_ha_ingresso_no_canal_aprovado() {
    let l = Loja::nova();
    let (mut a, mut b) = l.abrir();
    let mut p = pedido(&l.b);
    p["tipo"] = json!("ingressar");
    assert!(b.enviar(&p).is_err());
    assert!(ler(&mut a).is_err());
}

#[test]
fn pedido_de_outro_dispositivo_ou_loja_nao_sai() {
    let l = Loja::nova();
    for campo in ["raiz", "dispositivo"] {
        let (mut a, mut b) = l.abrir();
        let mut p = pedido(&l.b);
        p[campo] = json!("outro");
        assert!(b.enviar(&p).is_err());
        assert!(ler(&mut a).is_err());
    }
}

#[test]
fn retirada_propria_que_chegou_por_outro_caminho_tambem_encerra_a_sessao() {
    use crate::troca::protocolo4::guardado;
    let l = Loja::nova();
    let (_a, mut b) = l.abrir();
    l.retirar();
    let retirada = guardado::retiradas(&l.a.conn).unwrap().pop().unwrap();
    assert!(guardado::guardar_retirada(&l.b.conn, &retirada).unwrap());
    assert!(retirado(&l.b.conn, &l.b.dispositivo).unwrap());
    assert!(b.enviar(&pedido(&l.b)).is_err());
}

// A retirada é gravada entre o primeiro byte do rádio e a entrega do quadro completo.
type AoLer = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

struct Radio {
    ponta: Box<dyn Fluxo>,
    ao_ler: AoLer,
}

impl std::io::Read for Radio {
    fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
        let n = self.ponta.read(bytes)?;
        if n > 0 {
            if let Some(acao) = self.ao_ler.lock().unwrap().take() {
                acao();
            }
        }
        Ok(n)
    }
}

impl std::io::Write for Radio {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.ponta.write(bytes)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.ponta.flush()
    }
}

fn ao_retirar(l: &Loja) -> Box<dyn FnOnce() + Send> {
    let (ca, ana, dispositivo) = (l.ca.clone(), l.ana.clone(), l.b.dispositivo.clone());
    Box::new(move || {
        let conn = abrir_conexao(&ca).unwrap();
        let autor = acao::abrir(&conn, "1234", acao::Quem::SoDoUsuario(&ana)).unwrap();
        assert_eq!(retirar_caixa_beta(&conn, &ca, &autor, &dispositivo, "", "teste").unwrap(), 1);
    })
}

#[test]
fn retirada_enquanto_recebe_nao_libera_o_lote() {
    let l = Loja::nova();
    let (ponta, b) = radios([Sistema::Linux; 2]);
    let ao_ler = AoLer::default();
    let a: Box<dyn Fluxo> = Box::new(Radio { ponta, ao_ler: ao_ler.clone() });
    let ca = &l.ca;
    let (mut a, mut b) = thread::scope(|s| {
        let servidor = s.spawn(move || bluetooth::aceitar(ca, a, None));
        let cliente = bluetooth::conectar(&l.cb, b, "", None);
        (servidor.join().unwrap().unwrap(), cliente.unwrap())
    });
    *ao_ler.lock().unwrap() = Some(ao_retirar(&l));
    b.enviar(&pedido(&l.b)).unwrap();
    let lote = ler(&mut a);
    assert!(retirado(&l.a.conn, &l.b.dispositivo).unwrap());
    assert!(lote.is_err(), "a retirada chegou antes do lote ser entregue");
    assert!(b.enviar(&pedido(&l.b)).is_err());
}

#[test]
fn retirada_durante_o_aperto_impede_a_abertura() {
    let l = Loja::nova();
    let (ponta, b) = radios([Sistema::Windows; 2]);
    let ao_ler = Arc::new(Mutex::new(Some(ao_retirar(&l))));
    let a: Box<dyn Fluxo> = Box::new(Radio { ponta, ao_ler });
    let ca = &l.ca;
    let servidor = thread::scope(|s| {
        let servidor = s.spawn(move || bluetooth::aceitar(ca, a, None));
        let _cliente = bluetooth::conectar(&l.cb, b, "", None);
        servidor.join().unwrap()
    });
    assert!(retirado(&l.a.conn, &l.b.dispositivo).unwrap());
    assert!(servidor.is_err());
}

#[test]
fn identidade_ambigua_e_recusada_sem_escolher_uma_chave() {
    let l = Loja::nova();
    let extra = crate::troca::protocolo4::Identidade::gerar().unwrap().publica();
    aprovar_de_mentira(&l.a, &l.ana, extra, &l.b.dispositivo, "Outro");
    let (a, _) = ligar(&l.ca, &l.cb, "", [Sistema::Linux; 2]);
    assert!(a.is_err());
}

fn identidade(b: &Banco) -> Value {
    json!({"tipo":"identificar","protocolo":PROTOCOLO,"dispositivo":b.dispositivo,
           "raiz":crate::loja::resumo_da_raiz(&b.conn).unwrap().unwrap()})
}

#[test]
fn servidor_nao_aceita_um_dispositivo_diferente_na_apresentacao() {
    let l = Loja::nova();
    let (a, b) = radios([Sistema::Linux; 2]);
    let ca = &l.ca;
    thread::scope(|s| {
        let servidor = s.spawn(move || bluetooth::aceitar(ca, a, None));
        let mut bruto = bt3::conectar(&l.cb, b, "", None).unwrap();
        let mut msg = identidade(&l.b);
        msg["dispositivo"] = json!("outro");
        let _ = bruto.enviar(&msg);
        assert!(servidor.join().unwrap().is_err());
        assert!(ler(&mut bruto).is_err());
    });
}

#[test]
fn servidor_recusa_pedido_adulterado_apos_apresentacao() {
    let l = Loja::nova();
    let ca = &l.ca;
    for campo in ["tipo", "dispositivo", "raiz", "protocolo"] {
        let (a, b) = radios([Sistema::Linux; 2]);
        let (mut servidor, mut bruto) = thread::scope(|s| {
            let servidor = s.spawn(move || bluetooth::aceitar(ca, a, None));
            let mut bruto = bt3::conectar(&l.cb, b, "", None).unwrap();
            bruto.enviar(&identidade(&l.b)).unwrap();
            let servidor = servidor.join().unwrap().unwrap();
            (servidor, bruto)
        });
        let mut p = pedido(&l.b);
        p[campo] = json!("ingressar");
        bruto.enviar(&p).unwrap();
        assert!(ler(&mut servidor).is_err(), "campo {campo}");
    }
}

#[test]
fn cliente_recusa_resposta_de_outro_caixa_apos_apresentacao() {
    let l = Loja::nova();
    let ca = &l.ca;
    for campo in ["dispositivo", "raiz"] {
        let (a, b) = radios([Sistema::Linux; 2]);
        let divulgacao = identidade(&l.a);
        let (mut bruto, mut cliente) = thread::scope(|s| {
            let servidor = s.spawn(move || {
                let mut bruto = bt3::aceitar(ca, a, None).unwrap();
                bruto.enviar(&divulgacao).unwrap();
                bruto
            });
            let cliente = bluetooth::conectar(&l.cb, b, "", None).unwrap();
            (servidor.join().unwrap(), cliente)
        });
        let mut r = identidade(&l.a);
        r.as_object_mut().unwrap().remove("tipo");
        r["alteracoes"] = json!([]);
        r[campo] = json!("outro");
        bruto.enviar(&r).unwrap();
        assert!(ler(&mut cliente).is_err(), "campo {campo}");
    }
}

// A segunda consulta acontece depois de receber o quadro completo. A ação
// deste teste só roda nessa consulta e só na linha que está recebendo.
thread_local! {
    static NA_CONSULTA: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
}

pub(super) fn durante_consulta() {
    NA_CONSULTA.with_borrow_mut(|acao| {
        if let Some(acao) = acao {
            acao();
        }
    });
}

fn recusar_apos_consulta_final(cancelar: bool) {
    let l = Loja::nova();
    let (mut a, mut b) = l.abrir();
    b.enviar(&pedido(&l.b)).unwrap();
    let parar = Arc::new(AtomicBool::new(false));
    let consultas = Arc::new(AtomicUsize::new(0));
    let sinal = Arc::clone(&parar);
    let contador = Arc::clone(&consultas);
    let prazo = if cancelar { PRAZO_DO_PEDIDO } else { Duration::from_millis(500) };
    NA_CONSULTA.set(Some(Box::new(move || {
        if contador.fetch_add(1, Ordering::SeqCst) == 1 {
            if cancelar {
                sinal.store(true, Ordering::SeqCst);
            } else {
                thread::sleep(prazo);
            }
        }
    })));
    let resposta = a.receber(TAMANHO_MAXIMO, prazo, Some(&parar));
    NA_CONSULTA.set(None);
    assert_eq!(consultas.load(Ordering::SeqCst), 2, "a prova precisa chegar à segunda consulta");
    let motivo = if cancelar { canal::TEXTO_TROCA_PAROU } else { canal::TEXTO_CONEXAO_NAO_TERMINOU };
    let recusou = resposta.is_err_and(|erro| erro.to_string().contains(motivo));
    let fechou = a.chave_do_par().is_none();
    parar.store(false, Ordering::SeqCst);
    let outro_fechou = b.enviar(&pedido(&l.b)).is_err();
    let nao_reabre = a.enviar(&pedido(&l.a)).is_err();
    assert!(
        recusou && fechou && outro_fechou && nao_reabre,
        "recusou={recusou}, fechou={fechou}, outro_fechou={outro_fechou}, nao_reabre={nao_reabre}"
    );
}

#[test]
fn prazo_vencido_na_consulta_final_descarta_quadro_e_fecha() {
    recusar_apos_consulta_final(false);
}

#[test]
fn parada_na_consulta_final_descarta_quadro_e_fecha() {
    recusar_apos_consulta_final(true);
}
