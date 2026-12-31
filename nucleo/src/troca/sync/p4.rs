//! Protocolo 4 no motor da troca (0.9.19-dev.2, T008; `roadmap.md` §5.6).
//!
//! - O "4" é o **fio** (DT-P4-25): a conexão TLS 1.3 com as chaves cruas de cada
//!   caixa (`protocolo4::canal`). As mensagens da troca dentro dele seguem o
//!   formato de hoje, mais o recurso [`RECURSO_CHAVES`].
//! - O contexto ([`contexto`], DT-P4-26) é montado por conexão a partir do banco
//!   (a linha-raiz da loja e o registro plano) e da identidade **deste processo**
//!   (aberta uma vez, `cofre::identidade_do_processo`). Sem ele, o caixa ainda não
//!   fala o P4.
//! - T006b (P4): a raiz-caixa e o modelo de cadeia saíram. Toda loja é da Beta (a
//!   linha-raiz); a viagem do registro plano é da T008.

use super::*;
use crate::troca::protocolo4::{aprovados, canal, cofre, guardado, hex, ingresso, retirada, Chave};

/// Recurso da troca: este caixa fala o protocolo 4 (o fio autenticado).
pub const RECURSO_CHAVES: &str = "chaves-v1";

/// Só nos testes: quantas conexões o servidor atendeu pelo fio do protocolo 4
/// (prova de que a troca passou mesmo pelo canal autenticado).
#[cfg(test)]
pub(super) static ATENDIDAS_PELO_P4: AtomicUsize = AtomicUsize::new(0);

#[cfg(test)]
thread_local! {
    /// Só nos testes (C2-7): quantas vezes esta linha de execução avaliou o registro.
    pub(super) static AVALIACOES_DO_REGISTRO: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// C2R3-7 (R3 da 2C): anota no registro técnico, mas o mesmo texto só uma vez a cada
/// 10 minutos (as leituras da tela e do motor repetem a cada poucos segundos).
pub(super) fn anotar_sem_repetir(texto: &str) {
    static VISTOS: std::sync::OnceLock<Mutex<HashMap<String, Instant>>> = std::sync::OnceLock::new();
    let mut m = VISTOS.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if m.get(texto).is_some_and(|q| q.elapsed() < Duration::from_secs(600)) {
        return;
    }
    if m.len() > 256 {
        m.clear();
    }
    m.insert(texto.to_string(), Instant::now());
    drop(m);
    crate::registro::anotar(texto);
}

/// Prazo do aperto de mão TLS de uma conexão da troca.
pub(super) const PRAZO_DO_APERTO: Duration = Duration::from_secs(5);

/// O modo deste processo (o Rustinho portátil ou a instalação).
pub(super) fn modo() -> cofre::Modo {
    if crate::portatil::ligado() {
        cofre::Modo::portatil_deste_computador()
    } else {
        cofre::Modo::Instalado
    }
}

/// 010 (T005 P2, E2): a identidade deste computador (a do processo, aberta uma vez), para a criação da loja assinar a
/// aprovação (a) dele. Pode levar segundos (o cofre do sistema e o Argon2): não chamar na linha da tela.
pub(crate) fn identidade_deste_caixa(caminho_db: &Path) -> Resultado<Arc<cofre::IdentidadeLocal>> {
    let pasta = caminho_db.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    cofre::identidade_do_processo(pasta, &modo())
}

/// O que este caixa precisa para falar o protocolo 4 numa conexão.
pub(super) struct ContextoP4 {
    pub(super) identidade: Arc<cofre::IdentidadeLocal>,
    pub(super) loja: String,
    /// A linha-raiz da loja: o registro é o plano (`guardado::registro`).
    pub(super) linha: crate::troca::protocolo4::loja::LinhaRaiz,
}

impl ContextoP4 {
    /// A chave pública deste caixa.
    pub(super) fn eu(&self) -> Chave {
        self.identidade.identidade.publica()
    }

    /// As chaves autorizadas agora nesta loja, sem a deste caixa (com quem ele fala).
    pub(super) fn outras_autorizadas(&self, conn: &Connection) -> Resultado<std::collections::HashSet<Chave>> {
        #[cfg(test)]
        AVALIACOES_DO_REGISTRO.with(|c| c.set(c.get() + 1));
        // 010 (T006a, H3): as chaves aceitas são as autorizadas do registro plano.
        let (_, reg) = guardado::registro(conn, &self.linha)?;
        let mut outras: std::collections::HashSet<Chave> = reg.autorizadas().into_iter().collect();
        outras.remove(&self.eu());
        Ok(outras)
    }

    /// A chave autorizada do caixa `dispositivo` (I3), se houver, pelo registro plano: a chave autorizada de uma
    /// aprovação com esse dispositivo (o F-05 deixa uma só; com duas, nenhuma).
    pub(super) fn chave_de(&self, conn: &Connection, dispositivo: &str) -> Resultado<Option<Chave>> {
        let (_, reg) = guardado::registro(conn, &self.linha)?;
        let (autorizadas, _) = reg.chaves_do_dispositivo(dispositivo);
        Ok((autorizadas.len() == 1).then(|| *autorizadas.iter().next().unwrap_or(&[0; 32])))
    }

    /// Este caixa está autorizado na loja?
    pub(super) fn autorizado(&self, conn: &Connection) -> Resultado<bool> {
        let (_, reg) = guardado::registro(conn, &self.linha)?;
        Ok(reg.autorizada(&self.eu()))
    }
}

/// Texto para a tela: este caixa ainda não é aprovado na loja (o protocolo 4 não vale nele).
pub const TEXTO_CAIXA_SEM_APROVACAO: &str = "Este caixa ainda não foi aprovado na loja. O gerente aprova cada caixa \
     uma vez, com um convite gerado num caixa já aprovado (Configurações › Simultaneidade › Caixas).";

/// O contexto P4 deste caixa, ou o motivo de ele ainda não falar o P4: sem loja,
/// sem raiz fixada, identidade indisponível agora (nunca gera identidade nova
/// sozinho) ou a própria chave não autorizada. A raiz é conferida antes da
/// identidade: um caixa sem raiz não paga o Argon2.
pub(super) fn contexto_ou_motivo(conn: &Connection, caminho: &Path) -> Resultado<ContextoP4> {
    // 010 (T006a): a loja, a raiz (a chave da loja) e a autorização vêm da linha-raiz e do registro plano.
    let linha = guardado::raiz(conn)?.ok_or_else(|| Erro::validacao(TEXTO_CAIXA_SEM_APROVACAO))?;
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    let identidade = cofre::identidade_do_processo(pasta, &modo())?;
    let ctx = ContextoP4 { identidade, loja: linha.loja_id.clone(), linha };
    if !ctx.autorizado(conn)? {
        return Err(Erro::validacao(TEXTO_CAIXA_SEM_APROVACAO));
    }
    Ok(ctx)
}

/// Depois de a identidade não abrir, quanto tempo o motor espera para tentar de novo
/// (C2-13: cada conexão repetiria o cofre do sistema e o Argon2).
const ESPERA_DEPOIS_DE_FALHA: Duration = Duration::from_secs(30);

fn falhas_do_contexto() -> &'static Mutex<HashMap<PathBuf, Instant>> {
    static M: std::sync::OnceLock<Mutex<HashMap<PathBuf, Instant>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// Só nos testes (C2-13): marca uma falha da identidade de `ha` atrás.
#[cfg(test)]
pub(super) fn marcar_falha_do_contexto(caminho: &Path, ha: Duration) {
    let quando = Instant::now().checked_sub(ha).unwrap_or_else(Instant::now);
    falhas_do_contexto().lock().unwrap_or_else(|e| e.into_inner()).insert(chave_dos_ouvidos(caminho), quando);
}

/// O contexto P4 deste caixa, ou `None` quando ele ainda não fala o P4 (veja
/// [`contexto_ou_motivo`]; a identidade indisponível vai para o registro técnico).
/// Para o motor, o servidor e o cliente da troca: depois de uma falha da identidade,
/// espera [`ESPERA_DEPOIS_DE_FALHA`] antes de tentar abrir de novo. Os comandos da
/// tela usam [`contexto_ou_motivo`] (tentam na hora e mostram o motivo).
pub(super) fn contexto(conn: &Connection, caminho: &Path) -> Option<ContextoP4> {
    let chave = chave_dos_ouvidos(caminho);
    if falhas_do_contexto()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(&chave)
        .is_some_and(|quando| quando.elapsed() < ESPERA_DEPOIS_DE_FALHA)
    {
        return None;
    }
    // C2R2-12 (R2 da 2C): a espera vale só para a falha da **identidade** (cofre,
    // selo); um erro do banco ou "ainda não aprovado" não deixa o P4 parado.
    // 010 (T006a): a linha-raiz da loja (sem ela, este computador ainda não é de loja nenhuma).
    let linha = match guardado::raiz(conn) {
        Ok(Some(lr)) => lr,
        Ok(None) => return None,
        Err(e) => {
            anotar_sem_repetir(&format!("troca de dados (protocolo 4): linha-raiz da loja: {e}"));
            return None;
        }
    };
    let pasta = caminho.parent()?;
    let identidade = match cofre::identidade_do_processo(pasta, &modo()) {
        Ok(i) => i,
        Err(e) => {
            anotar_sem_repetir(&format!("troca de dados (protocolo 4): identidade indisponível agora: {e}"));
            falhas_do_contexto().lock().unwrap_or_else(|e| e.into_inner()).insert(chave, Instant::now());
            return None;
        }
    };
    let ctx = ContextoP4 { identidade, loja: linha.loja_id.clone(), linha };
    match ctx.autorizado(conn) {
        Ok(true) => Some(ctx),
        Ok(false) => None,
        Err(e) => {
            anotar_sem_repetir(&format!("troca de dados (protocolo 4): registro de caixas: {e}"));
            None
        }
    }
}

/// O fio do protocolo 4: o canal TLS autenticado. Toda mensagem que sai leva o recurso [`RECURSO_CHAVES`]. (T006b,
/// P4: o registro de caixas da cadeia, que ia nas respostas, saiu com ela; a viagem do registro plano é da T008.)
pub(super) struct FioP4<C> {
    canal: canal::CanalAutenticado<C>,
}

impl<C> FioP4<C> {
    /// O fio sobre o canal autenticado (o do servidor e o do cliente são iguais).
    pub(super) fn novo(canal: canal::CanalAutenticado<C>) -> FioP4<C> {
        FioP4 { canal }
    }
}

impl<C, Data> Fio for FioP4<C>
where
    Data: rustls::SideData,
    C: std::ops::DerefMut<Target = rustls::ConnectionCommon<Data>>,
{
    fn chave_do_par(&self) -> Option<Chave> {
        Some(self.canal.chave_do_par())
    }

    fn enviar(&mut self, v: &Value) -> Resultado<()> {
        let mut v = v.clone();
        if let Some(obj) = v.as_object_mut() {
            if let Some(Value::Array(rec)) = obj.get_mut("recursos") {
                if !rec.iter().any(|r| r.as_str() == Some(RECURSO_CHAVES)) {
                    rec.push(Value::String(RECURSO_CHAVES.into()));
                }
            }
        }
        self.canal.enviar_json(&v, Duration::from_secs(30), None)
    }

    fn receber(&mut self, limite: usize, prazo: Duration, parar: Option<&AtomicBool>) -> Resultado<Value> {
        self.canal.receber_json(limite, prazo, parar)
    }

    fn origem(&self) -> Option<SocketAddr> {
        self.canal.peer_addr().ok()
    }
}

/// DT-P4-17: o anúncio assinado (`RSA4`) deste caixa: chave, loja, porta, momento
/// e nonce, assinados; nada tirado da senha da rede.
pub(super) fn pacote_de_anuncio(ctx: &ContextoP4, porta_tcp: u16) -> Resultado<Vec<u8>> {
    // 010 (T006a, P7; H5, I5): a versão 2, com o resumo da linha-raiz.
    crate::troca::protocolo4::anuncio::montar_beta(
        &ctx.identidade.identidade,
        &ctx.loja,
        &ctx.linha.resumo(),
        porta_tcp,
        agora_ms(),
    )
}

/// T006b (D15): os anúncios que este caixa manda agora: só o `RSA4` assinado (o `RST3`, cifrado com a senha da rede,
/// saiu com o protocolo 3). (Nome para o registro técnico, pacote.)
/// Só nos testes (C2R2-4): os anúncios que o motor de cada banco mandou de fato,
/// gravados no ponto do envio (o laço do motor), na ordem.
#[cfg(test)]
pub(super) fn anuncios_mandados() -> &'static Mutex<HashMap<PathBuf, Vec<&'static str>>> {
    static M: std::sync::OnceLock<Mutex<HashMap<PathBuf, Vec<&'static str>>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

pub(super) fn pacotes_de_anuncio(ctx: Option<&ContextoP4>, porta_tcp: u16) -> Vec<(&'static str, Vec<u8>)> {
    let mut pacotes = Vec::new();
    if let Some(ctx) = ctx {
        if let Ok(p) = pacote_de_anuncio(ctx, porta_tcp) {
            pacotes.push(("RSA4", p));
        }
    }
    pacotes
}

thread_local! {
    /// 010 (T006a, P7): o IP de onde veio o anúncio que o motor está lendo (para o aviso de outra loja).
    static ORIGEM_DO_ANUNCIO: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// 010 (T006a, P7): o motor diz de onde veio o anúncio antes de [`ler_anuncio`].
pub(super) fn anotar_origem_do_anuncio(ip: Option<std::net::IpAddr>) {
    ORIGEM_DO_ANUNCIO.with(|o| *o.borrow_mut() = ip.map(|i| i.to_string()));
}

fn origem_do_anuncio() -> Option<String> {
    ORIGEM_DO_ANUNCIO.with(|o| o.borrow().clone())
}

/// DT-P4-17: um anúncio `RSA4` recebido vira par só se for desta loja, de uma chave
/// autorizada agora (não a deste caixa), dentro da janela de tempo e sem repetição.
/// O `dispositivo` e o nome vêm da aprovação assinada da chave (o anúncio não os
/// traz), e o `dispositivo` tem de apontar de volta para a mesma chave (I3).
/// Devolve `(dispositivo, nome, porta)`.
pub(super) fn ler_anuncio(
    conn: &Connection,
    ctx: &ContextoP4,
    bytes: &[u8],
    repeticoes: &mut crate::troca::protocolo4::anuncio::Repeticoes,
) -> Option<(String, String, u16)> {
    // C2-7 (R1 da 2C): a conta barata primeiro — formato, janela de tempo, assinatura
    // e loja; só um anúncio que passou disso faz avaliar o registro.
    let previo = crate::troca::protocolo4::anuncio::abrir(bytes, agora_ms()).ok()?;
    if previo.loja_id != ctx.loja || previo.chave == ctx.eu() {
        return None;
    }
    // 010 (T006a, P7; H5, I5): a mesma `loja_id` com outra linha-raiz é outra loja (o aviso do Início, no máximo uma
    // vez por dia); o `dispositivo` e o nome vêm do registro plano.
    if previo.raiz != Some(ctx.linha.resumo()) {
        if let Some(ip) = origem_do_anuncio() {
            let _ = crate::loja::anotar_outra_loja_pelo_anuncio(conn, &ip);
        }
        return None;
    }
    let outras = ctx.outras_autorizadas(conn).ok()?;
    let a = crate::troca::protocolo4::anuncio::verificar_anuncio(bytes, &ctx.loja, agora_ms(), repeticoes, |k| {
        outras.contains(k)
    })
    .ok()?;
    let (_, reg) = guardado::registro(conn, &ctx.linha).ok()?;
    let aprovacao = reg.aprovacoes.values().find(|x| x.chave() == a.chave)?;
    let dispositivo = aprovacao.dispositivo().to_string();
    if ctx.chave_de(conn, &dispositivo).ok()? != Some(a.chave) {
        return None;
    }
    Some((dispositivo, aprovacao.nome().to_string(), a.porta))
}

/// Este computador é de uma loja (tem a linha-raiz)? (T006b, P4: a `p4_raiz` da raiz-caixa saiu e não conta mais.)
pub fn tem_raiz_fixada(conn: &Connection) -> bool {
    // B-1 da revisão 18: um erro ao ler a linha-raiz conta como "tem" (falha fechada).
    !matches!(guardado::tem_linha_raiz(conn), Ok(false))
}

/// B-2 da revisão 18 (BUG-20261129-PFEC): a troca está ligada, com o erro da leitura para o motor decidir (um erro
/// passageiro não fecha a porta): ligada e com a linha-raiz.
pub(super) fn troca_ativa_lida(conn: &Connection, a: &Ajustes) -> Resultado<bool> {
    if !a.ligado {
        return Ok(false);
    }
    guardado::tem_linha_raiz(conn)
}

/// A troca está ligada e tem como falar: pelo P4, com a linha-raiz (T006b, D15: sem a senha da rede).
pub fn troca_ativa(conn: &Connection, a: &Ajustes) -> bool {
    a.ligado && tem_raiz_fixada(conn)
}

/// Há convite ativo (não usado, com segredo, dentro da validade) nesta loja? Só
/// então o servidor aceita o aperto de mão de uma chave desconhecida, e só para o
/// canal de entrada.
pub(super) fn tem_convite_ativo(conn: &Connection, loja: &str) -> Resultado<bool> {
    Ok(cofre::convites_validos_agora(conn, loja, &crate::tempo::agora())?
        .iter()
        .any(|c| c.usado_em.is_none() && c.segredo_normalizado.is_some()))
}

/// Texto para a tela do caixa novo: o convite não confere.
pub const TEXTO_CONVITE_NAO_CONFERE: &str =
    "O convite não confere (vencido, já usado, de outra loja ou de outro caixa). Peça ao gerente um convite novo.";

/// T009 (etapa 5, A6): a resposta da loja a um pedido de entrada pelo convite. O
/// convite tem de casar com a prova amarrada a esta sessão; aí o caixa novo é
/// aprovado (assinado por este caixa, com o gerente do convite e auditoria) e
/// recebe a prova do servidor, a raiz, a loja e o registro. Repetir depois de uma
/// queda devolve a mesma aprovação (idempotente).
pub(super) fn responder_ingresso(
    conn: &Connection,
    ctx: &ContextoP4,
    chave_cliente: &Chave,
    exportador: &[u8; 32],
    pedido: &aprovados::Pedido,
    prova: &canal::ProvaIngressoCliente,
) -> canal::MensagemIngresso {
    let recusa = |e: Erro| recusa_do_ingresso(chave_cliente, &e);
    let agora = crate::tempo::agora();
    let candidatos = match cofre::convites_validos_agora(conn, &ctx.loja, &agora) {
        Ok(c) => c,
        Err(e) => return recusa(e),
    };
    let eu = ctx.eu();
    // 010 (T006a): o convite com a autorização e a (b) assinada por este caixa.
    let Some(c) = canal::casar_convite_da_prova_beta(&candidatos, exportador, chave_cliente, &eu, pedido, prova) else {
        return recusa(Erro::validacao(TEXTO_CONVITE_NAO_CONFERE));
    };
    let prova_servidor = match canal::gerar_prova_servidor(
        &c.segredo_hash,
        exportador,
        chave_cliente,
        &eu,
        &ctx.linha.resumo(),
        &ctx.linha.loja_id,
    ) {
        Ok(p) => p,
        Err(e) => return recusa(e),
    };
    match ingresso::atender(conn, &ctx.linha, &ctx.identidade.identidade, &c.id, pedido, &agora) {
        Ok(registro) => canal::MensagemIngresso::AprovadoBeta { prova_servidor, registro: Box::new(registro) },
        Err(e) => {
            let Some(motivo) = canal::MotivoDaEntrada::pelo_texto(&e.para_a_tela()) else {
                return recusa(e);
            };
            let _ = recusa(e);
            canal::MensagemIngresso::RecusaComProva(canal::AvisoDeEntrada {
                prova_servidor,
                raiz: ctx.linha.resumo(),
                loja_id: ctx.linha.loja_id.clone(),
                recusa: Some(motivo),
            })
        }
    }
}

/// O detalhe fica no registro deste caixa. O canal envia apenas a recusa.
/// Antes de confirmar a origem, o caixa novo usa uma mensagem própria.
fn recusa_do_ingresso(chave_cliente: &Chave, e: &Erro) -> canal::MensagemIngresso {
    crate::registro::anotar(&format!(
        "troca de dados (protocolo 4): entrada recusada para a chave {}: {e}",
        hex(chave_cliente)
    ));
    canal::MensagemIngresso::Recusado { motivo: e.para_a_tela() }
}

/// Um anúncio `RSA4` ouvido por um caixa que ainda não é da loja (assinatura
/// conferida; a autorização não dá para conferir sem o registro): candidato a
/// endereço da loja para a entrada por convite.
#[derive(Clone, Debug)]
struct Ouvido {
    endereco: SocketAddr,
    loja: String,
    visto: Instant,
}

fn ouvidos_mapa() -> &'static Mutex<HashMap<PathBuf, Vec<Ouvido>>> {
    static M: std::sync::OnceLock<Mutex<HashMap<PathBuf, Vec<Ouvido>>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

/// A chave do mapa dos ouvidos: o banco pelo caminho verdadeiro (o motor e a
/// conexão do banco podem dizer o mesmo arquivo de jeitos diferentes).
fn chave_dos_ouvidos(caminho: &Path) -> PathBuf {
    std::fs::canonicalize(caminho).unwrap_or_else(|_| caminho.to_path_buf())
}

const MAXIMO_OUVIDOS: usize = 32;

/// Guarda um anúncio `RSA4` ouvido (só o endereço e a loja; até 32, por 2 minutos).
pub(super) fn guardar_ouvido(caminho: &Path, ip: std::net::IpAddr, bytes: &[u8]) {
    let Ok(a) = crate::troca::protocolo4::anuncio::abrir(bytes, agora_ms()) else { return };
    let endereco = SocketAddr::new(ip, a.porta);
    let mut m = ouvidos_mapa().lock().unwrap_or_else(|e| e.into_inner());
    let chave = chave_dos_ouvidos(caminho);
    let lista = m.entry(chave.clone()).or_default();
    lista.retain(|o| o.endereco != endereco && o.visto.elapsed() < Duration::from_secs(120));
    let ouvido = Ouvido { endereco, loja: a.loja_id, visto: Instant::now() };
    // O histórico curto e a busca que está acontecendo têm vidas diferentes.
    // Uma repetição tardia não substitui uma chegada ainda por atender.
    let mut buscas = BUSCAS.lock().unwrap_or_else(|e| e.into_inner());
    buscas.retain(|fraca| {
        let Some(busca) = fraca.upgrade() else { return false };
        if busca.banco == chave {
            busca.receber(&ouvido);
        }
        true
    });
    lista.push(ouvido);
    if lista.len() > MAXIMO_OUVIDOS {
        lista.remove(0);
    }
}

/// Só existe durante o pedido de entrada. O motor entrega os destinos na
/// ordem em que os ouviu. A tentativa não segura a fila ou o mapa.
struct BuscaDoMotor {
    banco: PathBuf,
    loja: String,
    limite: Instant,
    fila: Mutex<Destinos>,
    chegou: std::sync::Condvar,
}

#[derive(Default)]
struct Destinos {
    aceitos: std::collections::HashSet<SocketAddr>,
    recentes: std::collections::VecDeque<SocketAddr>,
    pendentes: std::collections::VecDeque<SocketAddr>,
}

static BUSCAS: Mutex<Vec<std::sync::Weak<BuscaDoMotor>>> = Mutex::new(Vec::new());

/// Mesma janela de recepção usada na descoberta sem motor. Se o consumidor
/// se atrasar, deixar os próximos anúncios no socket até haver espaço no lote.
pub(super) fn capacidade_da_fila(socket: &UdpSocket) -> usize {
    let bytes = socket2::SockRef::from(socket).recv_buffer_size().unwrap_or_default();
    (bytes / std::mem::size_of::<[SocketAddr; MAXIMO_OUVIDOS]>()).max(1) * MAXIMO_OUVIDOS
}

pub(super) fn motor_pode_ler(banco: &Path, janela: usize) -> bool {
    let buscas = BUSCAS.lock().unwrap_or_else(|e| e.into_inner());
    if buscas.is_empty() {
        return true;
    }
    let chave = chave_dos_ouvidos(banco);
    buscas.iter().filter_map(std::sync::Weak::upgrade).all(|busca| {
        busca.banco != chave
            || Instant::now() >= busca.limite
            || busca.fila.lock().unwrap_or_else(|e| e.into_inner()).pendentes.len() < janela
    })
}

impl BuscaDoMotor {
    fn iniciar(caminho: &Path, loja: &str, desde: Instant, prazo: Duration) -> Arc<Self> {
        let busca = Arc::new(Self {
            banco: chave_dos_ouvidos(caminho),
            loja: loja.to_owned(),
            limite: Instant::now() + prazo,
            fila: Mutex::default(),
            chegou: std::sync::Condvar::new(),
        });
        let mapa = ouvidos_mapa().lock().unwrap_or_else(|e| e.into_inner());
        for ouvido in mapa.get(&busca.banco).into_iter().flatten().filter(|o| o.visto >= desde) {
            busca.receber(ouvido);
        }
        let mut buscas = BUSCAS.lock().unwrap_or_else(|e| e.into_inner());
        buscas.retain(|b| b.strong_count() != 0);
        buscas.push(Arc::downgrade(&busca));
        drop(mapa);
        busca
    }

    fn receber(&self, o: &Ouvido) {
        if o.visto > self.limite || (!self.loja.is_empty() && o.loja != self.loja) {
            return;
        }
        let mut fila = self.fila.lock().unwrap_or_else(|e| e.into_inner());
        if fila.aceitos.insert(o.endereco) {
            fila.pendentes.push_back(o.endereco);
            self.chegou.notify_one();
        }
    }

    fn visitar(&self, mut tentar: impl FnMut(&[SocketAddr]) -> bool) {
        loop {
            let fila = self.fila.lock().unwrap_or_else(|e| e.into_inner());
            let (mut fila, _) = self
                .chegou
                .wait_timeout_while(fila, self.limite.saturating_duration_since(Instant::now()), |f| {
                    f.pendentes.is_empty()
                })
                .unwrap_or_else(|e| e.into_inner());
            let n = fila.pendentes.len().min(MAXIMO_OUVIDOS);
            let lote: Vec<_> = fila.pendentes.drain(..n).collect();
            // Guardar as repetições da tentativa atual e da anterior, além da
            // fila. Não reter indefinidamente o que já saiu da janela.
            fila.recentes.extend(lote.iter().copied());
            while fila.recentes.len() > 2 * MAXIMO_OUVIDOS {
                if let Some(antigo) = fila.recentes.pop_front() {
                    fila.aceitos.remove(&antigo);
                }
            }
            drop(fila);
            if lote.is_empty() || tentar(&lote) {
                return;
            }
        }
    }
}

#[cfg(test)]
#[test]
fn tro11_motor_consulta_a_janela_durante_fila_cheia_e_retoma() {
    let banco = std::env::temp_dir().join(tempo::novo_id());
    let busca = BuscaDoMotor::iniciar(&banco, "loja", Instant::now(), Duration::from_secs(5));
    for i in 0..MAXIMO_OUVIDOS {
        assert!(motor_pode_ler(&banco, MAXIMO_OUVIDOS));
        busca.receber(&Ouvido {
            endereco: SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), 6000 + i as u16),
            loja: "loja".to_owned(),
            visto: Instant::now(),
        });
    }
    assert!(!motor_pode_ler(&banco, MAXIMO_OUVIDOS), "continuou acumulando sem consumidor");
    assert!(motor_pode_ler(&banco.with_extension("outro"), MAXIMO_OUVIDOS));
    busca.visitar(|lote| {
        assert_eq!(lote.len(), MAXIMO_OUVIDOS);
        assert!(motor_pode_ler(&banco, MAXIMO_OUVIDOS));
        true
    });
}

#[cfg(test)]
#[test]
fn tro11_motor_libera_lotes_atendidos_mesmo_com_mais_enderecos_chegando() {
    let caminho = std::env::temp_dir().join(tempo::novo_id());
    let busca = BuscaDoMotor::iniciar(&caminho, "loja", Instant::now(), Duration::from_secs(4));
    let emitir = |lote: usize| {
        for i in 0..MAXIMO_OUVIDOS {
            let porta = 5000 + (lote * MAXIMO_OUVIDOS + i) as u16;
            busca.receber(&Ouvido {
                endereco: SocketAddr::new(std::net::Ipv4Addr::LOCALHOST.into(), porta),
                loja: "loja".to_owned(),
                visto: Instant::now(),
            });
        }
    };
    emitir(0);
    let mut vistos = Vec::new();
    let mut pico = 0;
    busca.visitar(|lote| {
        vistos.extend(lote.iter().map(SocketAddr::port));
        let n = vistos.len() / MAXIMO_OUVIDOS;
        if n == 10 {
            return true;
        }
        emitir(n);
        std::thread::sleep(Duration::from_millis(10));
        let fila = busca.fila.lock().unwrap();
        pico = pico.max(fila.aceitos.len() - fila.pendentes.len());
        false
    });
    assert_eq!(vistos, (5000..5320).collect::<Vec<_>>());
    assert!(pico <= 2 * MAXIMO_OUVIDOS, "ficaram {pico} endereços já atendidos");
}

#[cfg(test)]
#[test]
fn tro11_motor_preserva_chegadas_repetidas_e_todos_os_lotes_no_prazo() {
    use crate::troca::protocolo4::{anuncio, Identidade};
    let caminho = std::env::temp_dir().join(tempo::novo_id());
    let ip = std::net::Ipv4Addr::LOCALHOST.into();
    let id = Identidade::gerar().unwrap();
    let loja = "loja-do-teste";
    let pacotes: Vec<_> =
        (4400..4467).map(|porta| anuncio::montar_beta(&id, loja, &[1; 32], porta, agora_ms()).unwrap()).collect();
    let emitir = |i: usize| guardar_ouvido(&caminho, ip, &pacotes[i]);
    let desde = Instant::now();
    emitir(0);
    let mut vistos = Vec::new();
    BuscaDoMotor::iniciar(&caminho, loja, desde, Duration::from_secs(2)).visitar(|lote| {
        assert!(lote.len() <= MAXIMO_OUVIDOS);
        vistos.extend(lote.iter().map(SocketAddr::port));
        if vistos.len() == 1 {
            for i in 1..=65 {
                emitir(i);
            }
            std::thread::sleep(Duration::from_millis(2050));
            emitir(65);
            emitir(66);
        }
        false
    });
    assert!(vistos.contains(&4465), "repetir depois do prazo apagou a primeira chegada");
    assert_eq!(vistos, (4400..4466).collect::<Vec<_>>());
    assert_eq!(ouvidos(&caminho, loja).len(), MAXIMO_OUVIDOS);
}

#[cfg(test)]
#[test]
fn tro11_motor_entrega_o_que_chegou_no_prazo_durante_tentativa_lenta() {
    let caminho = std::env::temp_dir().join(tempo::novo_id());
    let ip = std::net::Ipv4Addr::LOCALHOST.into();
    let loja = "loja-do-teste";
    let id = crate::troca::protocolo4::Identidade::gerar().unwrap();
    let emitir = |porta| {
        let pacote = crate::troca::protocolo4::anuncio::montar_beta(&id, loja, &[1; 32], porta, agora_ms()).unwrap();
        guardar_ouvido(&caminho, ip, &pacote);
    };
    let desde = Instant::now();
    emitir(4301);
    let mut vistos = Vec::new();
    BuscaDoMotor::iniciar(&caminho, loja, desde, Duration::from_millis(100)).visitar(|lote| {
        vistos.extend(lote.iter().map(SocketAddr::port));
        if vistos.len() == 1 {
            emitir(4302);
            std::thread::sleep(Duration::from_millis(140));
            emitir(4303);
        }
        false
    });
    assert_eq!(vistos, vec![4301, 4302]);
}

/// Os endereços ouvidos recentemente (da `loja`, se ela é conhecida).
fn ouvidos(caminho: &Path, loja: &str) -> Vec<SocketAddr> {
    let m = ouvidos_mapa().lock().unwrap_or_else(|e| e.into_inner());
    m.get(&chave_dos_ouvidos(caminho))
        .map(|l| {
            l.iter()
                .filter(|o| o.visto.elapsed() < Duration::from_secs(120) && (loja.is_empty() || o.loja == loja))
                .map(|o| o.endereco)
                .collect()
        })
        .unwrap_or_default()
}

/// Texto para a tela: não há onde procurar a loja.
pub const TEXTO_SEM_ENDERECO: &str = "Não encontrei nenhum caixa da loja na rede. Confira a data e a hora dos dois \
     computadores. Use o QR do convite ou digite o endereço do caixa onde o gerente gerou o convite.";

/// Quem entra pelo convite (DT-P4-33).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum QuemEntra {
    /// O caixa novo, sem usuários (T009): entra na loja e recebe tudo dela.
    CaixaNovo,
    /// O caixa que já é da loja (tem usuários) e ainda não foi aprovado no
    /// protocolo 4 (atualizou para a 0.9.19 e não é a raiz): só a aprovação.
    JaDaLoja,
}

/// O que a entrada pelo convite deixou: a loja e o nome que o gerente deu ao
/// caixa no convite (vem da aprovação assinada).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntradaPeloConvite {
    pub loja: String,
    pub nome: String,
}

/// Texto para a tela: o convite é de outra loja.
pub const TEXTO_CONVITE_DE_OUTRA_LOJA: &str =
    "Este convite é de outra loja. Peça ao gerente um convite gerado num caixa desta loja.";
/// Texto para a tela: o caixa ainda não recebeu a identidade da loja.
pub const TEXTO_SEM_IDENTIDADE_DA_LOJA: &str = "Este computador não tem a loja gravada, então não dá para aprová-lo \
     por aqui. Os dados dele não foram mexidos. Fale com o suporte do Rustinho.";
/// Texto para a tela: este caixa já é aprovado.
pub const TEXTO_JA_APROVADO: &str = "Este caixa já é aprovado na loja: não precisa de convite.";

/// Por quanto tempo, no máximo, o caixa procura a loja pelos anúncios quando não
/// tem endereço nenhum (os caixas anunciam a cada 10 segundos).
const PRAZO_DA_PROCURA: Duration = Duration::from_secs(12);

/// T009 (etapa 5, A6, D1): o caixa novo (sem usuários) entra na loja pelo convite
/// que o gerente gerou num caixa da loja. Procura a loja no endereço do QR, nos
/// `enderecos` digitados, nos anúncios `RSA4` ouvidos e, sem nenhum, escutando os
/// anúncios por alguns segundos; com cada um, abre o canal de entrada, prova o
/// convite e só aceita a resposta cuja prova do servidor confere (N-05).
/// Aprovado: junta o registro, confere que a própria chave ficou autorizada, fixa
/// a raiz e a loja da entrada, dá ao caixa o nome que o gerente escolheu e liga a
/// troca (sem a senha da rede) com o endereço de quem aprovou.
pub fn juntar_com_convite(caminho: &Path, convite: &str, enderecos: &[String]) -> Resultado<EntradaPeloConvite> {
    entrar_com_convite(caminho, convite, enderecos, QuemEntra::CaixaNovo)
}

/// T012 (DT-P4-33): o caixa que já é da loja e ainda não foi aprovado no
/// protocolo 4 recebe a aprovação pelo convite (o mesmo canal de entrada). O
/// convite tem de ser da loja dele; nada muda nos dados nem na troca, só passa a
/// falar o protocolo 4.
pub fn aprovar_este_caixa_com_convite(
    caminho: &Path,
    convite: &str,
    enderecos: &[String],
) -> Resultado<EntradaPeloConvite> {
    entrar_com_convite(caminho, convite, enderecos, QuemEntra::JaDaLoja)
}

/// As conferências baratas da entrada pelo convite (só leitura do banco): devolve a loja deste caixa (vazia para o caixa
/// novo). R3 B5 (T002 da 009): rodam antes da espera pelos nomes, e de novo dentro da trava.
fn conferir_quem_entra(conn: &Connection, caminho: &Path, quem: QuemEntra) -> Resultado<String> {
    let usuarios = crate::usuarios::quantidade(conn)?;
    let loja_daqui = match quem {
        QuemEntra::CaixaNovo => {
            if usuarios > 0 {
                return Err(Erro::validacao("Este caixa já tem usuários: ele já é de uma loja."));
            }
            String::new()
        }
        QuemEntra::JaDaLoja => {
            if usuarios == 0 {
                return Err(Erro::validacao(
                    "Este caixa ainda não é de uma loja: use Juntar este caixa, na tela de boas-vindas.",
                ));
            }
            let l = crate::loja::id(conn)?;
            if l.is_empty() {
                return Err(Erro::validacao(TEXTO_SEM_IDENTIDADE_DA_LOJA));
            }
            if contexto(conn, caminho).is_some() {
                return Err(Erro::validacao(TEXTO_JA_APROVADO));
            }
            l
        }
    };
    Ok(loja_daqui)
}

fn entrar_com_convite(
    caminho: &Path,
    convite: &str,
    enderecos: &[String],
    quem: QuemEntra,
) -> Resultado<EntradaPeloConvite> {
    // R3 B5: as conferências baratas primeiro (sem esperar nenhum nome).
    conferir_quem_entra(&abrir_conexao(caminho)?, caminho, quem)?;
    // R2 B10 (T002 da 009): os nomes (até 2 s cada) são resolvidos ANTES de pegar a trava da troca; dentro dela fica
    // só o banco e a entrada.
    let qr_resolvido = endereco_completo(canal::interpretar_convite_entrada(convite)?.endereco.trim()).ok();
    let digitados: Vec<Resultado<SocketAddr>> =
        enderecos.iter().filter(|e| !e.trim().is_empty()).map(|e| endereco_completo(e.trim())).collect();
    let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
    let mut conn = abrir_conexao(caminho)?;
    let loja_daqui = conferir_quem_entra(&conn, caminho, quem)?;
    let qr = canal::interpretar_convite_entrada(convite)?;
    if quem == QuemEntra::JaDaLoja && !qr.loja_id.is_empty() && qr.loja_id != loja_daqui {
        return Err(Erro::campo("convite", TEXTO_CONVITE_DE_OUTRA_LOJA));
    }
    // A loja que a resposta tem de trazer (vazia = o convite em texto, sem a loja).
    let loja_esperada = if qr.loja_id.is_empty() { loja_daqui.clone() } else { qr.loja_id.clone() };
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    let id = cofre::identidade_do_processo(pasta, &modo())?;
    let eu = id.identidade.publica();
    let disp = config::ler(&conn, "dispositivo_id")?.unwrap_or_default();
    let pedido = aprovados::Pedido::com_dispositivo(&id.identidade, &disp);
    let mut alvos: Vec<SocketAddr> = Vec::new();
    if let Some(a) = qr_resolvido {
        alvos.push(a);
    }
    // E6-1 (T002 da 009): um endereço DIGITADO que não dá certo (um nome que não está na rede, ou que não respondeu a
    // tempo) é dito no próprio campo, em vez de ser pulado em silêncio. Mas só se nenhum outro caminho (o QR, os
    // anúncios) funcionar: um nome errado não impede a entrada pelo endereço certo (R1 M4).
    let mut erro_do_digitado: Option<Erro> = None;
    for resolvido in digitados {
        match resolvido {
            Ok(a) if !alvos.contains(&a) => alvos.push(a),
            Ok(_) => {}
            Err(erro) => {
                erro_do_digitado.get_or_insert_with(|| Erro::campo("enderecos", erro.to_string()));
            }
        }
    }
    let sem_endereco = alvos.is_empty() && erro_do_digitado.is_none();
    let busca = (sem_endereco && quem == QuemEntra::JaDaLoja)
        .then(|| BuscaDoMotor::iniciar(caminho, &loja_esperada, Instant::now(), PRAZO_DA_PROCURA));
    for a in ouvidos(caminho, &loja_esperada) {
        if !alvos.contains(&a) {
            alvos.push(a);
        }
    }
    let mut ultimo = None;
    let mut entrada = None;
    let mut primeira_lista = true;
    let mut tentar = |lote: &[SocketAddr]| {
        let inicial = std::mem::take(&mut primeira_lista);
        for alvo in lote {
            if !inicial && alvos.contains(alvo) {
                // Não tentar o mesmo endereço do histórico outra vez nesta busca.
                continue;
            }
            match tentar_entrar(&id.identidade, &eu, &qr, &pedido, alvo) {
                Ok(r) => {
                    entrada = Some((r, *alvo));
                    return true;
                }
                Err(e) => {
                    // Essas orientações só são emitidas depois da prova da loja.
                    let confirmado = canal::MotivoDaEntrada::pelo_texto(&e.para_a_tela()).is_some();
                    ultimo = Some(e);
                    if confirmado {
                        return true;
                    }
                }
            }
        }
        false
    };
    // Um anúncio antigo pode apontar para um caixa desligado. Nesse caso
    // ainda cabe buscar, sem atrasar o erro de um endereço digitado.
    if !tentar(&alvos) && sem_endereco {
        let porta = crate::portatil::portas().1;
        if !visitar_anuncios_em(&loja_esperada, PRAZO_DA_PROCURA, ("0.0.0.0", porta), &mut tentar) {
            if let Some(busca) = busca {
                busca.visitar(tentar);
            }
        }
    }
    if let Some((r, alvo)) = entrada {
        return gravar_entrada_da_beta(&mut conn, &r, &qr, &loja_esperada, &id, quem, &alvo);
    }
    Err(ultimo.or(erro_do_digitado).unwrap_or_else(|| Erro::validacao(TEXTO_SEM_ENDERECO)))
}

/// 010 (T006a; D7, E7, G11): grava a entrada numa loja da Beta, numa transação só: a linha-raiz (com a `chave_loja` do
/// QR e a loja esperada) é fixada, o registro é aplicado (só o que vale fica) e a chave deste computador tem de ficar
/// autorizada; senão, nada fica. Grava também o `p4_chave_publica` e o `p4_cofre_sistema` (G11) e, no caixa novo, o
/// nome que o gerente deu e a troca ligada com o endereço de quem atendeu.
pub(super) fn gravar_entrada_da_beta(
    conn: &mut Connection,
    r: &ingresso::RegistroDaEntrada,
    qr: &canal::ConviteQr,
    loja_esperada: &str,
    id: &cofre::IdentidadeLocal,
    quem: QuemEntra,
    alvo: &SocketAddr,
) -> Resultado<EntradaPeloConvite> {
    let lr = &r.linha_raiz;
    if qr.chave_loja.is_some_and(|k| k != lr.chave_loja) || (!loja_esperada.is_empty() && lr.loja_id != loja_esperada) {
        return Err(Erro::validacao(TEXTO_CONVITE_NAO_CONFERE));
    }
    let eu = id.identidade.publica();
    let tx = conn.transaction()?;
    let (_, reg) = ingresso::aplicar_entrada(&tx, r)?;
    if !reg.autorizada(&eu) {
        return Err(Erro::validacao(TEXTO_CONVITE_NAO_CONFERE));
    }
    config::gravar(&tx, "p4_chave_publica", &hex(&eu))?;
    config::gravar(&tx, "p4_cofre_sistema", if id.cofre_sistema { "1" } else { "0" })?;
    let nome = reg.aprovacoes.values().find(|a| a.chave() == eu).map(|a| a.nome().to_string()).unwrap_or_default();
    if quem == QuemEntra::CaixaNovo {
        if !nome.trim().is_empty() {
            config::gravar(&tx, "caixa_nome", &nome)?;
        }
        let mut digitados: Vec<String> = config::ler(&tx, "sync_enderecos")?
            .unwrap_or_default()
            .split([',', ' ', ';', '\n'])
            .filter(|e| !e.trim().is_empty())
            .map(str::to_string)
            .collect();
        if !digitados.contains(&alvo.to_string()) {
            digitados.push(alvo.to_string());
        }
        config::gravar(&tx, "sync_enderecos", &digitados.join(","))?;
        config::gravar(&tx, "sync_ligado", "1")?;
    }
    tx.commit()?;
    Ok(EntradaPeloConvite { loja: lr.loja_id.clone(), nome })
}

/// T012: sem endereço nenhum, o caixa escuta os anúncios `RSA4` por até `prazo`
/// (só durante a entrada que a pessoa pediu; a porta fecha no fim). Assinatura
/// conferida; a autorização não dá para conferir sem o registro (quem confere é a
/// prova do servidor, N-05). Entrega lotes parciais enquanto espera os outros
/// anúncios. Só encerra mais cedo quando a tentativa dispensa novas buscas.
pub(super) fn visitar_anuncios_em(
    loja: &str,
    prazo: Duration,
    onde: impl std::net::ToSocketAddrs,
    mut visitar: impl FnMut(&[SocketAddr]) -> bool,
) -> bool {
    let Ok(s) = UdpSocket::bind(onde) else { return false };
    if s.set_read_timeout(Some(Duration::from_millis(250))).is_err() {
        return false;
    }
    // Enquanto as tentativas estão em curso, reservar para os lotes pendentes
    // até o espaço de uma janela de recepção UDP, com pelo menos um lote.
    let lotes = capacidade_da_fila(&s) / MAXIMO_OUVIDOS;
    let parar = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|escopo| {
        let (tx, rx) = std::sync::mpsc::sync_channel(lotes);
        let fim = &parar;
        escopo.spawn(move || ouvir_lotes(s, loja, prazo, tx, fim, lotes));
        for lote in rx {
            if visitar(&lote) {
                parar.store(true, std::sync::atomic::Ordering::Relaxed);
                break;
            }
        }
    });
    true
}

#[cfg(test)]
pub(super) fn procurar_pelos_anuncios_em(
    loja: &str,
    prazo: Duration,
    onde: impl std::net::ToSocketAddrs,
) -> Vec<SocketAddr> {
    let mut encontrados = Vec::new();
    visitar_anuncios_em(loja, prazo, onde, |lote| {
        encontrados.extend_from_slice(lote);
        false
    });
    encontrados
}

fn ouvir_lotes(
    s: UdpSocket,
    loja: &str,
    prazo: Duration,
    tx: std::sync::mpsc::SyncSender<Vec<SocketAddr>>,
    parar: &std::sync::atomic::AtomicBool,
    lotes: usize,
) {
    let inicio = Instant::now();
    let mut desde = inicio;
    let mut achados: Vec<SocketAddr> = Vec::new();
    let mut buf = [0u8; 2048];
    // Lembrar os endereços em espera, em tentativa e em coleta.
    let mut ordem = std::collections::VecDeque::new();
    let mut vistos = std::collections::HashSet::new();
    while !parar.load(std::sync::atomic::Ordering::Relaxed) && inicio.elapsed() < prazo {
        if !achados.is_empty() && desde.elapsed() >= Duration::from_millis(250) {
            if tx.send(std::mem::take(&mut achados)).is_err() {
                return;
            }
        }
        let restante = prazo.saturating_sub(inicio.elapsed());
        if restante.is_zero() || (restante < Duration::from_millis(250) && s.set_read_timeout(Some(restante)).is_err())
        {
            break;
        }
        let Ok((n, origem)) = s.recv_from(&mut buf) else { continue };
        if inicio.elapsed() >= prazo {
            break;
        }
        let Ok(a) = crate::troca::protocolo4::anuncio::abrir(&buf[..n], agora_ms()) else { continue };
        if !loja.is_empty() && a.loja_id != loja {
            continue;
        }
        let e = SocketAddr::new(origem.ip(), a.porta);
        if vistos.insert(e) {
            ordem.push_back(e);
            if ordem.len() > (lotes + 2) * MAXIMO_OUVIDOS {
                if let Some(antigo) = ordem.pop_front() {
                    vistos.remove(&antigo);
                }
            }
            if achados.is_empty() {
                desde = Instant::now();
            }
            achados.push(e);
            if achados.len() == MAXIMO_OUVIDOS && tx.send(std::mem::take(&mut achados)).is_err() {
                return;
            }
        }
    }
    if !achados.is_empty() {
        let _ = tx.send(achados);
    }
}

/// Uma tentativa de entrada pelo convite no caixa em `alvo`.
fn tentar_entrar(
    eu_id: &crate::troca::protocolo4::Identidade,
    eu: &Chave,
    qr: &canal::ConviteQr,
    pedido: &aprovados::Pedido,
    alvo: &SocketAddr,
) -> Resultado<Box<ingresso::RegistroDaEntrada>> {
    let (fluxo, _) = rede_local::conectar(*alvo, None, Duration::from_secs(3)).map_err(rede)?;
    let mut c = canal::conectar_para_ingresso(fluxo, eu_id, qr.aprovador_chave, PRAZO_DO_APERTO, None)?;
    let prova = canal::gerar_prova_cliente(&qr.segredo, c.exportador_convite(), eu, &c.chave_do_par(), pedido)?;
    c.pedir_entrada(pedido, &prova, Duration::from_secs(10), None)?;
    // 010 (T006a, E7): a resposta da entrada tem no máximo 32 MiB.
    let r = c.receber_entrada(&qr.segredo, eu, ingresso::LIMITE_DA_ENTRADA, Duration::from_secs(30), None);
    c.encerrar();
    r
}

/// Texto para a tela: o outro caixa tem chave e este não consegue falar o P4 agora.
pub const TEXTO_P4_INDISPONIVEL: &str = "Este caixa não conseguiu usar a identidade dele agora para falar com o \
     outro caixa (que só troca dados pela conexão segura). A troca com ele espera; o Rustinho tenta de novo sozinho.";

/// Texto para a tela: a retirada pela chave precisa da identidade deste caixa.
pub const TEXTO_RETIRADA_SEM_IDENTIDADE: &str = "Este caixa está aprovado na loja, mas não \
     deu para usar a identidade deste computador agora. Nada foi retirado. Tente de novo em instantes; se \
     continuar, faça a retirada em outro caixa aprovado.";

/// 010 (T006a, P5; D9): a chave deste computador, para ficar fora de toda retirada: a da identidade, se ela abre;
/// senão, a anotada (`p4_chave_publica`).
fn chave_deste_computador(conn: &Connection, caminho: &Path) -> Resultado<Chave> {
    let anotada = config::ler(conn, "p4_chave_publica")?.and_then(|h| crate::troca::protocolo4::de_hex::<32>(h.trim()));
    let Some(pasta) = caminho.parent() else {
        // Sem pasta de dados (o banco em memória, só nos testes), não há identidade: nem chave própria no registro.
        return Ok(anotada.unwrap_or([0; 32]));
    };
    if let Ok(id) = cofre::identidade_do_processo(pasta, &modo()) {
        return Ok(id.identidade.publica());
    }
    anotada.ok_or_else(|| Erro::validacao(TEXTO_RETIRADA_SEM_IDENTIDADE))
}

/// 010 (T006a, P5; §6): numa loja da Beta, retira o computador `dispositivo` (ou só a identidade `chave_hex`) com a
/// ação de gerente: a loja e a conta dele assinam a retirada. Não barra por pendência (a tela avisa antes); as
/// alterações deste caixa que esperavam por ele deixam de esperar. Devolve quantas retiradas nasceram.
pub fn retirar_caixa_beta(
    conn: &Connection,
    caminho: &Path,
    acao: &crate::troca::protocolo4::acao::AcaoDeGerente,
    dispositivo: &str,
    chave_hex: &str,
    motivo: &str,
) -> Resultado<usize> {
    let propria = chave_deste_computador(conn, caminho)?;
    let chave = if chave_hex.trim().is_empty() {
        None
    } else {
        Some(
            crate::troca::protocolo4::de_hex::<32>(chave_hex.trim())
                .ok_or_else(|| Erro::validacao("Identidade inválida."))?,
        )
    };
    let n = retirada::retirar_computador(conn, acao, dispositivo, chave, motivo, &propria)?;
    if chave.is_none() {
        let agora = crate::tempo::agora();
        conn.execute(
            "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2,
                    detalhe = detalhe || ' (caixa retirado da loja)'
              WHERE lado = 'nao_enviada' AND par = ?1 AND estado = 'pendente'",
            rusqlite::params![dispositivo, agora],
        )?;
    }
    Ok(n)
}

/// 010 (T006a, P5; H6, I12): "retirar tudo o que a conta aprovou" (`conta_hex`), sem este computador.
pub fn retirar_aprovados_por_beta(
    conn: &Connection,
    caminho: &Path,
    acao: &crate::troca::protocolo4::acao::AcaoDeGerente,
    conta_hex: &str,
    motivo: &str,
) -> Resultado<retirada::RetiradaDaConta> {
    let conta =
        crate::troca::protocolo4::de_hex::<32>(conta_hex.trim()).ok_or_else(|| Erro::validacao("Gerente inválido."))?;
    let propria = chave_deste_computador(conn, caminho)?;
    retirada::retirar_aprovados_por(conn, acao, &conta, motivo, &propria)
}

/// 010 (T009, P3): os gerentes que aprovaram computadores na loja, para a tela de "retirar tudo o que a conta aprovou":
/// a conta (em hexadecimal), o nome da pessoa e quantos computadores aprovados por ela continuam autorizados. Numa loja
/// sem linha-raiz, a lista é vazia.
pub fn gerentes_que_aprovaram(conn: &Connection) -> Resultado<Vec<Value>> {
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(vec![]) };
    let (estado, reg) = guardado::registro(conn, &raiz)?;
    // Revisão 31, M1: a chave deste computador (a anotada) nunca sai por aqui; `retiraveis` não a conta.
    let minha = config::ler(conn, "p4_chave_publica")?.and_then(|h| crate::troca::protocolo4::de_hex::<32>(h.trim()));
    let mut por_conta: std::collections::BTreeMap<crate::troca::protocolo4::formato::Resumo, (usize, usize)> =
        std::collections::BTreeMap::new();
    for a in reg.aprovacoes.values() {
        let n = por_conta.entry(a.conta()).or_default();
        if reg.autorizada(&a.chave()) {
            n.0 += 1;
            if Some(a.chave()) != minha {
                n.1 += 1;
            }
        }
    }
    let mut lista = Vec::new();
    for (conta, (autorizados, retiraveis)) in por_conta {
        let nome = estado
            .contas
            .get(&conta)
            .and_then(|c| crate::usuarios::buscar(conn, &c.usuario_id).ok())
            .map(|u| u.nome)
            .unwrap_or_else(|| "Gerente que este computador não conhece".to_string());
        lista.push(json!({ "conta": hex(&conta), "nome": nome, "autorizados": autorizados, "retiraveis": retiraveis }));
    }
    Ok(lista)
}

/// 010 (T006a, P6; G1, H1, I3): "aprovar este mesmo computador" numa loja da Beta: a aprovação (a) da identidade deste
/// computador, só quando não sobra outro computador autorizado (os fantasmas já retirados).
pub fn aprovar_este_computador(
    conn: &Connection,
    caminho: &Path,
    acao: &crate::troca::protocolo4::acao::AcaoDeGerente,
) -> Resultado<()> {
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    let id = cofre::identidade_do_processo(pasta, &modo())?;
    let disp = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    let mut nome = crate::texto::limpar(&config::nome_caixa(conn)?);
    if !crate::troca::protocolo4::registro_plano::nome_valido(&nome) {
        nome = "Caixa".into();
    }
    let computador = crate::troca::protocolo4::registro_plano::Computador {
        chave: id.identidade.publica(),
        chave_troca: id.identidade.publica_troca(),
        dispositivo: &disp,
        nome: &nome,
    };
    retirada::aprovar_este_mesmo(conn, acao, &computador)?;
    config::gravar(conn, "p4_chave_publica", &hex(&id.identidade.publica()))?;
    config::gravar(conn, "p4_cofre_sistema", if id.cofre_sistema { "1" } else { "0" })?;
    Ok(())
}

/// T012 (DT-P4-35): o que o registro diz de um caixa conhecido, para a tela.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChaveDoCaixa {
    /// Tem chave autorizada agora (troca pelo protocolo 4).
    pub tem_chave: bool,
    /// Foi retirado pela chave (e não tem outra autorizada).
    pub retirado_pela_chave: bool,
    /// O nome da aprovação dele (C2-9: o caixa que só existe no registro, aprovado e ainda sem troca, também aparece na
    /// lista).
    pub nome: String,
    /// C2R2-5 (R2 da 2C): quando ele tem **mais de uma** identidade autorizada, cada uma, para o gerente retirar a que
    /// não vale mais: (chave em hexadecimal, código de pedido).
    pub identidades: Vec<(String, String)>,
}

/// T012: a situação no registro de cada `dispositivo` desta loja, só pelo banco (010, T006a, P5: pelo registro plano;
/// T006b, P4: a raiz-caixa e a cadeia saíram).
pub(super) fn chaves_dos_caixas(conn: &Connection) -> Resultado<HashMap<String, ChaveDoCaixa>> {
    let mut m = HashMap::new();
    let Some(lr) = guardado::raiz(conn)? else { return Ok(m) };
    let (_, reg) = guardado::registro(conn, &lr)?;
    let mut por_dispositivo: HashMap<String, Vec<&crate::troca::protocolo4::registro_plano::Aprovacao>> =
        HashMap::new();
    for a in reg.aprovacoes.values() {
        por_dispositivo.entry(a.dispositivo().to_string()).or_default().push(a);
    }
    for (disp, lista) in por_dispositivo {
        let (autorizadas, retiradas) = reg.chaves_do_dispositivo(&disp);
        let nome = lista
            .iter()
            .find(|a| autorizadas.contains(&a.chave()))
            .or(lista.first())
            .map(|a| a.nome().to_string())
            .unwrap_or_default();
        let identidades = if autorizadas.len() > 1 {
            autorizadas
                .iter()
                .map(|k| {
                    let troca = lista.iter().find(|a| a.chave() == *k).map(|a| a.chave_troca()).unwrap_or([0; 32]);
                    (hex(k), crate::troca::protocolo4::registro_plano::codigo_do_pedido(k, &troca, &disp))
                })
                .collect()
        } else {
            Vec::new()
        };
        m.insert(
            disp,
            ChaveDoCaixa {
                tem_chave: !autorizadas.is_empty(),
                retirado_pela_chave: autorizadas.is_empty() && !retiradas.is_empty(),
                nome,
                identidades,
            },
        );
    }
    Ok(m)
}

/// T012 (DT-P4-31, DT-P4-36): a situação do protocolo 4 neste caixa, só pelo
/// banco (nunca abre a identidade: pode ser lida na linha da tela).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SituacaoP4 {
    /// Este computador tem a linha-raiz de uma loja (fala o protocolo 4).
    pub tem_raiz: bool,
    /// Este caixa é aprovado na loja (a chave dele está autorizada no registro).
    pub aprovado: bool,
    /// C2R2-1: a chave deste caixa foi retirada da loja (para voltar: identidade nova
    /// e convite novo).
    pub retirado: bool,
    /// Convites ativos (não usados, dentro da validade) nesta loja.
    pub convites_ativos: usize,
    /// O segredo da identidade fica no cofre do sistema; `None` = ainda não se sabe.
    pub cofre_sistema: Option<bool>,
}

/// A situação do protocolo 4 neste caixa (veja [`SituacaoP4`]).
pub fn situacao(conn: &Connection) -> Resultado<SituacaoP4> {
    let minha = config::ler(conn, "p4_chave_publica")?.and_then(|h| crate::troca::protocolo4::de_hex::<32>(h.trim()));
    let cofre_sistema = config::ler(conn, "p4_cofre_sistema")?.and_then(|v| match v.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    });
    let mut s = SituacaoP4 { tem_raiz: tem_raiz_fixada(conn), cofre_sistema, ..SituacaoP4::default() };
    if config::ler(conn, TROCA_PREPARADA)?.is_some_and(|s| !s.is_empty()) {
        // Uma mídia indisponível não permite exibir a aprovação da identidade anterior.
        return Ok(s);
    }
    // C2R2-6 (R2 da 2C): um registro estranho (por exemplo, duas raízes sem pino)
    // não derruba a leitura: o estado do P4 fica sem o resto, e o motivo vai para o
    // registro técnico (o Início e Configurações continuam abrindo).
    let p4 = (|| -> Resultado<()> {
        // 010 (T006a): pelo registro plano.
        if let Some(lr) = guardado::raiz(conn)? {
            if let Some(k) = minha {
                let (_, reg) = guardado::registro(conn, &lr)?;
                s.aprovado = reg.autorizada(&k);
                s.retirado = reg.conhecidas.contains(&k) && reg.retiradas_chaves.contains(&k);
            }
            s.convites_ativos = cofre::convites_validos_agora(conn, &lr.loja_id, &crate::tempo::agora())?
                .iter()
                .filter(|c| c.usado_em.is_none() && c.segredo_normalizado.is_some())
                .count();
        }
        Ok(())
    })();
    if let Err(e) = p4 {
        anotar_sem_repetir(&format!("troca de dados (protocolo 4): situação do registro: {e}"));
    }
    Ok(s)
}

/// T013 (DT-P4-41): este caixa é da loja (tem usuários e a troca ligada), não é
/// aprovado no protocolo 4 e ouviu há pouco o anúncio assinado de um caixa
/// atualizado da mesma loja: ele precisa da aprovação do gerente (convite) para
/// trocar dados com os caixas atualizados. Só lê o banco e a memória do motor.
pub fn precisa_de_aprovacao(conn: &Connection) -> Resultado<bool> {
    let s = situacao(conn)?;
    if !ajustes(conn)?.ligado || crate::usuarios::quantidade(conn)? == 0 || s.aprovado || s.retirado {
        return Ok(false);
    }
    let loja = crate::loja::id(conn)?;
    let Some(caminho) = conn.path().filter(|c| !c.is_empty()).map(PathBuf::from) else { return Ok(false) };
    Ok(!loja.is_empty() && !ouvidos(&caminho, &loja).is_empty())
}

/// T012 (DT-P4-31): a identidade deste caixa, para a tela.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IdentidadeNaTela {
    /// O código que o gerente confere (12 caracteres, ex.: `4F2K-9QXA-7MPC`).
    pub codigo_pedido: String,
    /// O segredo da identidade fica no cofre do sistema (senão, na reserva local, com aviso).
    pub cofre_sistema: bool,
    /// Este caixa já é aprovado na loja.
    pub aprovado: bool,
}

/// T012 (DT-P4-31): a identidade deste caixa para a tela. Abre a identidade (custa
/// um Argon2 e o cofre): nunca na linha da tela, só pelo comando demorado
/// (DT-P4-30). Cria a identidade se ainda não existe (o caixa novo precisa do
/// código para pedir a entrada).
pub fn identidade_para_a_tela(conn: &Connection, caminho: &Path) -> Resultado<IdentidadeNaTela> {
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    let id = cofre::identidade_do_processo(pasta, &modo())?;
    // 010 (T006a): a autorização vem do registro plano.
    let aprovado = match guardado::raiz(conn)? {
        Some(lr) => guardado::registro(conn, &lr)?.1.autorizada(&id.identidade.publica()),
        None => false,
    };
    // 010 (T006a, G11): o código que o gerente confere cobre também o dispositivo.
    let disp = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    Ok(IdentidadeNaTela {
        codigo_pedido: id.identidade.codigo_de_pedido_beta(&disp),
        cofre_sistema: id.cofre_sistema,
        aprovado,
    })
}

/// T013 (DT-P4-42): o erro ao abrir a identidade, para a tela. Quando o arquivo
/// dela existe e não abre (o segredo não veio do cofre, ou não confere), o campo
/// "identidade" deixa a tela oferecer uma identidade nova, com o gerente. A trava
/// ocupada e os erros internos seguem como estão (não são caso de identidade nova).
pub fn erro_da_identidade(caminho: &Path, e: Erro) -> Erro {
    let existe =
        caminho.parent().and_then(|pasta| cofre::caminho_identidade(pasta, &modo()).ok()).is_some_and(|c| c.exists());
    match e {
        Erro::Validacao { campo: None, mensagem } if existe && mensagem != cofre::TEXTO_IDENTIDADE_OCUPADA => {
            Erro::campo("identidade", mensagem)
        }
        outro => outro,
    }
}

#[cfg(test)]
thread_local!(pub(super) static INTERROMPER_APOS_ATIVAR: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// T013 (DT-P4-42, N-04): o gerente gera uma identidade nova para este caixa,
/// **só** quando a atual não abre (a função recusa a que abre). A antiga fica
/// arquivada com o segredo dela; a chave anotada passa a ser a nova; a auditoria
/// guarda quem fez. Depois, este caixa precisa de uma aprovação nova (convite) — e,
/// se a chave antiga estava aprovada, o gerente a retira num caixa aprovado.
pub fn gerar_identidade_nova(
    conn: &Connection,
    caminho: &Path,
    gerente_id: &str,
    confirmar_retirado: bool,
) -> Resultado<IdentidadeNaTela> {
    if gerente_id.trim().is_empty() {
        return Err(Erro::validacao("Só o gerente gera uma identidade nova para o caixa."));
    }
    // (T006b, P4: a confirmação reforçada da raiz-caixa saiu com ela; na Beta, o computador sozinho na loja volta pelo
    // "aprovar este mesmo computador".)
    let s = situacao(conn)?;
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    // C2R2-1: a chave retirada abre, mas não serve mais — a identidade nova vale
    // também para ela; nos outros casos, só quando a identidade não abre (N-04).
    // O caixa retirado não fica sabendo (os outros recusam a conexão dele): o gerente
    // pode dizer que ele foi retirado (`confirmar_retirado`); a antiga fica arquivada.
    let disp = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    cofre::regerar_identidade(pasta, &modo(), s.retirado || confirmar_retirado, |geracao, id| {
        // Persistir a intenção antes de trocar o arquivo ativo. O banco recebe apenas
        // os dados públicos desta geração, nunca a senha nem o segredo do cofre.
        let troca = TrocaPreparada {
            geracao: geracao.to_owned(),
            dispositivo: disp.clone(),
            gerente: gerente_id.to_owned(),
            publica: hex(&id.identidade.publica()),
            codigo: id.identidade.codigo_de_pedido_beta(&disp),
            cofre: id.cofre_sistema,
        };
        let registro = serde_json::to_string(&troca).map_err(|e| Erro::Interno(e.to_string()))?;
        config::gravar(conn, TROCA_PREPARADA, &registro)
    })?;
    #[cfg(test)]
    if INTERROMPER_APOS_ATIVAR.get() {
        return Err(Erro::Interno("interrupção simulada após ativação".into()));
    }
    concluir_troca_de_identidade(conn, caminho)?
        .ok_or_else(|| Erro::validacao("Não foi possível confirmar a nova identidade deste caixa."))
}

const TROCA_PREPARADA: &str = "p4_troca_preparada";

#[derive(serde::Deserialize, Serialize)]
struct TrocaPreparada {
    geracao: String,
    dispositivo: String,
    gerente: String,
    publica: String,
    codigo: String,
    cofre: bool,
}

/// A seleção da geração no disco decide se a troca ocorreu. A anotação, o
/// histórico e a baixa da intenção entram juntos, inclusive depois de uma queda.
pub(crate) fn concluir_troca_de_identidade(conn: &Connection, caminho: &Path) -> Resultado<Option<IdentidadeNaTela>> {
    let Some(valor) = config::ler(conn, TROCA_PREPARADA)?.filter(|s| !s.is_empty()) else { return Ok(None) };
    let t: TrocaPreparada = serde_json::from_str(&valor)
        .map_err(|_| Erro::validacao("Não foi possível conferir a troca de identidade pendente."))?;
    let pasta = caminho.parent().ok_or_else(|| Erro::Interno("banco sem pasta".into()))?;
    let ativa = config::ler(conn, "dispositivo_id")?.unwrap_or_default() == t.dispositivo
        && cofre::geracao_esta_ativa(pasta, &modo(), &t.geracao, &t.publica)?;
    let tx = conn.unchecked_transaction()?;
    if config::ler(&tx, TROCA_PREPARADA)?.as_deref() != Some(&valor) {
        return Ok(None);
    }
    if !ativa {
        config::gravar(&tx, TROCA_PREPARADA, "")?;
        tx.commit()?;
        return Ok(None);
    }
    config::gravar(&tx, "p4_chave_publica", &t.publica)?;
    config::gravar(&tx, "p4_cofre_sistema", if t.cofre { "1" } else { "0" })?;
    crate::auditoria::registrar(
        &tx,
        &t.dispositivo,
        Some(&t.gerente),
        "p4_identidade_nova",
        "caixa",
        &t.dispositivo,
        &[format!("Código novo deste caixa: {}", t.codigo)],
    )?;
    config::gravar(&tx, TROCA_PREPARADA, "")?;
    tx.commit()?;
    Ok(Some(IdentidadeNaTela { codigo_pedido: t.codigo, cofre_sistema: t.cofre, aprovado: false }))
}

/// Texto para a tela: o convite precisa da troca ligada.
pub const TEXTO_CONVITE_SEM_TROCA: &str = "Ligue a troca de dados deste caixa antes de aprovar um caixa novo: é \
     por ela que o caixa novo vai entrar.";

/// T012 (DT-P4-32) e 010 (T006a, §6): o convite de uso único para o caixa do `codigo_pedido` (10 minutos). A ação de
/// gerente (aberta com a senha) assina a autorização para **este** caixa atender; o QR leva a chave da loja, a deste
/// caixa e o endereço dele (`endereco`, "IP:porta"). Recusa com a troca desligada, com este caixa não autorizado e com
/// a ação de outra loja. (T006b, P4: o convite de antes, sem a autorização, saiu.)
pub fn gerar_convite(
    conn: &Connection,
    caminho: &Path,
    acao: &crate::troca::protocolo4::acao::AcaoDeGerente,
    codigo_pedido: &str,
    nome: &str,
    gerente: &str,
    endereco: &str,
) -> Resultado<cofre::ConviteGerado> {
    if !troca_ativa(conn, &ajustes(conn)?) {
        return Err(Erro::validacao(TEXTO_CONVITE_SEM_TROCA));
    }
    let ctx = contexto_ou_motivo(conn, caminho)?;
    if ctx.linha != acao.raiz {
        return Err(Erro::validacao(ingresso::TEXTO_ATENDENTE_NAO_AUTORIZADO));
    }
    ingresso::gerar_convite(conn, acao, &ctx.eu(), codigo_pedido, nome, gerente, endereco)
}

/// T012 (DT-P4-32): um convite ativo, para a tela do gerente. **Sem o segredo**:
/// quem perdeu o convite cancela e gera outro.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConviteNaTela {
    pub id: String,
    pub codigo_pedido: String,
    pub nome_caixa: String,
    pub gerente: String,
    pub expira_em: String,
}

/// Os convites ativos desta loja (não usados, dentro da validade), do que vence
/// primeiro ao último. Só lê o banco. (T006b, P4: a loja é a da linha-raiz.)
pub fn convites_ativos(conn: &Connection) -> Resultado<Vec<ConviteNaTela>> {
    let Some(lr) = guardado::raiz(conn)? else { return Ok(Vec::new()) };
    let mut lista: Vec<ConviteNaTela> = cofre::convites_validos_agora(conn, &lr.loja_id, &crate::tempo::agora())?
        .into_iter()
        .filter(|c| c.usado_em.is_none() && c.segredo_normalizado.is_some())
        .map(|c| ConviteNaTela {
            id: c.id.clone(),
            codigo_pedido: c.codigo_pedido.clone(),
            nome_caixa: c.nome_caixa.clone(),
            gerente: c.gerente.clone(),
            expira_em: c.expira_em.clone(),
        })
        .collect();
    lista.sort_by(|a, b| a.expira_em.cmp(&b.expira_em));
    Ok(lista)
}

/// Texto para a tela: o caixa do outro lado não é o que diz ser (I3).
pub(super) const TEXTO_CAIXA_NAO_CONFERE: &str =
    "O outro computador disse ser um caixa desta loja que não confere com a identidade dele. A troca foi recusada.";

/// Anota a recusa de um caixa cuja identidade não confere com o `dispositivo`
/// declarado (DT-P4-14).
pub(super) fn anotar_recusa_de_identidade(dispositivo: &str, chave: &Chave) {
    crate::registro::anotar(&format!(
        "troca de dados (protocolo 4): recusado o caixa que declarou o dispositivo {dispositivo:?} com a chave {}",
        hex(chave)
    ));
}

#[cfg(test)]
mod testes_t024b {
    use super::*;

    /// 010 (T024b, B4; B-4 c): a recusa do convite com o erro do banco (uma falha de `UNIQUE`) manda ao caixa novo a
    /// frase segura, sem o texto do banco; o registro deste caixa leva o detalhe. A recusa escrita de propósito vai
    /// igual.
    #[test]
    fn t024b_b4_a_recusa_do_convite_nao_leva_o_texto_do_banco() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE t (x INTEGER PRIMARY KEY); INSERT INTO t VALUES (1);").unwrap();
        let e: Erro = c.execute("INSERT INTO t VALUES (1)", []).unwrap_err().into();
        assert!(matches!(e, Erro::Banco(_)), "{e:?}");
        let chave: Chave = [7u8; 32];
        match recusa_do_ingresso(&chave, &e) {
            canal::MensagemIngresso::Recusado { motivo } => {
                assert_eq!(motivo, crate::erro::TEXTO_FRASE_SEGURA);
                assert!(!motivo.to_lowercase().contains("constraint"), "{motivo}");
            }
            _ => panic!("devia recusar"),
        }
        let detalhe = format!("troca de dados (protocolo 4): entrada recusada para a chave {}: {e}", hex(&chave));
        assert!(detalhe.contains("UNIQUE"), "{detalhe}");
        assert!(crate::registro::ler_teste_contagem(&detalhe) >= 1, "o detalhe não foi ao registro: {detalhe}");

        match recusa_do_ingresso(&chave, &Erro::validacao(TEXTO_CONVITE_NAO_CONFERE)) {
            canal::MensagemIngresso::Recusado { motivo } => assert_eq!(motivo, TEXTO_CONVITE_NAO_CONFERE),
            _ => panic!("devia recusar"),
        }
    }
}
