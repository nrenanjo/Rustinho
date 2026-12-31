//! Puxar, o anúncio e os problemas da porta.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::*;
use std::net::IpAddr;

#[cfg(test)]
thread_local!(pub(super) static CONFERENCIAS_DE_TESTE: std::cell::Cell<(u32, u32)> = const { std::cell::Cell::new((0, 0)) });

/// F89-4: a pausa entre uma resposta e a próxima, mais que um passo da espera
/// do SQLite (100 ms). Custa ~0,12 s a cada 200 alterações recebidas.
pub(super) const VEZ_DO_BALCAO: Duration = Duration::from_millis(120);

/// Puxa de um endereço tudo o que há de novo. Devolve (dispositivo, quantas novas).
pub fn puxar(caminho: &Path, endereco: &str, porta_local: u16) -> Resultado<(String, usize)> {
    puxar_ate(caminho, endereco, porta_local, None)
}

/// Como `puxar`, mas para entre um lote e outro se pedirem (fechar o programa).
pub(super) fn puxar_ate(
    caminho: &Path,
    endereco: &str,
    porta_local: u16,
    parar: Option<&AtomicBool>,
) -> Resultado<(String, usize)> {
    puxar_por(caminho, endereco, porta_local, parar, None).map(|p| (p.dispositivo, p.total))
}

/// O endereço de um caixa como `SocketAddr` (sem porta = a porta da troca). E6-1 (T002 da 009): aceita também um
/// nome (`caixa2.loja.local`, `caixa2:47810`), resolvido a cada chamada, com limite de tempo (`resolver`).
pub(super) fn endereco_completo(endereco: &str) -> Resultado<SocketAddr> {
    if let Ok(s) = endereco.parse::<SocketAddr>() {
        return Ok(s);
    }
    if let Ok(ip) = endereco.parse::<std::net::IpAddr>() {
        return Ok(SocketAddr::new(ip, crate::portatil::portas().0));
    }
    let (nome, porta) = separar_porta(endereco).ok_or_else(|| Erro::validacao("Endereço inválido."))?;
    if !nome_valido(nome) {
        return Err(Erro::validacao("Endereço inválido."));
    }
    resolver(nome, porta.unwrap_or(crate::portatil::portas().0))
}

/// E6-1: o texto digitado é um endereço aceito (IP, IP:porta, nome ou nome:porta)?
pub(crate) fn endereco_valido(e: &str) -> bool {
    e.parse::<std::net::IpAddr>().is_ok()
        || e.parse::<SocketAddr>().is_ok()
        || separar_porta(e).is_some_and(|(nome, _)| nome_valido(nome))
}

/// R3 B7 (T002 da 009): a mensagem de um endereço digitado que não vale, com o motivo. O engano mais comum é o nome de
/// computador do Windows com sublinhado (`CAIXA_2`), que não é um nome de rede válido.
pub(crate) fn texto_de_endereco_invalido(e: &str) -> String {
    let motivo = if e.contains('_') {
        "nome com sublinhado não vale na rede; use hífen (caixa-2) ou o número"
    } else if e.contains(char::is_whitespace) {
        "sem espaços"
    } else {
        "use o número (192.168.0.12) ou o nome (caixa2.loja.local)"
    };
    format!("Endereço inválido: {e} ({motivo})")
}

/// "nome:porta" ou "nome" (o nome sem ":"; a porta de 1 a 65535).
fn separar_porta(e: &str) -> Option<(&str, Option<u16>)> {
    match e.rsplit_once(':') {
        Some((nome, porta)) => Some((nome, Some(porta.parse::<u16>().ok().filter(|p| *p > 0)?))),
        None => Some((e, None)),
    }
}

/// Um nome de computador ou de domínio (RFC 1123): até 253 caracteres; partes de 1 a 63, de letras, números e "-",
/// sem começar nem terminar com "-"; não pode ser só números e pontos (aí é um IP mal escrito).
fn nome_valido(n: &str) -> bool {
    let n = n.strip_suffix('.').unwrap_or(n);
    !n.is_empty()
        && n.len() <= 253
        && !n.chars().all(|c| c.is_ascii_digit() || c == '.')
        && n.split('.').all(|p| {
            !p.is_empty()
                && p.len() <= 63
                && !p.starts_with('-')
                && !p.ends_with('-')
                && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
        })
}

/// E6-1: quanto a resolução de um nome pode demorar (a troca não espera mais que isso).
const LIMITE_DO_NOME: Duration = Duration::from_secs(2);

/// O último resultado de cada nome (para a tela mostrar o IP resolvido, ou o erro).
static RESOLVIDOS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Os nomes resolvidos por último: (nome, IP ou o erro), para a tela.
pub fn nomes_resolvidos() -> Vec<(String, String)> {
    RESOLVIDOS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn anotar_resolvido(nome: &str, resultado: String) {
    {
        let mut r = RESOLVIDOS.lock().unwrap_or_else(|e| e.into_inner());
        r.retain(|(n, _)| n != nome);
        r.push((nome.to_string(), resultado));
        let excesso = r.len().saturating_sub(64);
        r.drain(..excesso);
    }
}

/// Resolve um nome numa linha à parte, com limite de tempo; o IPv4 tem a preferência. Um nome que não responde a tempo
/// dá erro, e a linha que ficou presa termina sozinha (ela não segura nada).
fn resolver(nome: &str, porta: u16) -> Resultado<SocketAddr> {
    let (tx, rx) = std::sync::mpsc::channel();
    let n = nome.to_string();
    std::thread::spawn(move || {
        let _ = tx.send(resolver_agora(&n, porta));
    });
    let r = match rx.recv_timeout(LIMITE_DO_NOME) {
        Ok(Some(a)) => Ok(a),
        Ok(None) => Err(Erro::validacao(format!("O nome {nome} não foi encontrado na rede."))),
        Err(_) => Err(Erro::validacao(format!("O nome {nome} não respondeu a tempo."))),
    };
    anotar_resolvido(
        nome,
        match &r {
            Ok(a) => texto_do_endereco(a),
            Err(e) if e.to_string().contains("não respondeu") => "não respondeu a tempo".to_string(),
            Err(_) => "não foi encontrado na rede".to_string(),
        },
    );
    r
}

fn resolver_agora(nome: &str, porta: u16) -> Option<SocketAddr> {
    #[cfg(test)]
    if let Some(f) = resolvedor_de_teste::QUAL.lock().ok().and_then(|g| *g) {
        return f(nome).map(|ip| SocketAddr::new(ip, porta));
    }
    let todos: Vec<SocketAddr> = std::net::ToSocketAddrs::to_socket_addrs(&(nome, porta)).ok()?.collect();
    todos.iter().find(|a| a.is_ipv4()).or(todos.first()).copied()
}

/// Só nos testes: um resolvedor no lugar do sistema (nome muda de IP; nome que demora).
#[cfg(test)]
pub(crate) mod resolvedor_de_teste {
    use std::net::IpAddr;
    use std::sync::Mutex;
    pub(crate) static QUAL: Mutex<Option<fn(&str) -> Option<IpAddr>>> = Mutex::new(None);
    /// Os testes que trocam o resolvedor (de qualquer módulo), um de cada vez (R1 B10).
    pub(crate) static UM_POR_VEZ: Mutex<()> = Mutex::new(());

    /// Troca o resolvedor enquanto existir, e volta ao do sistema ao sair, mesmo se o teste falhar no meio (R2 B8).
    pub(crate) struct Resolvedor;
    impl Resolvedor {
        pub(crate) fn usar(f: fn(&str) -> Option<IpAddr>) -> Resolvedor {
            *QUAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
            Resolvedor
        }
    }
    impl Drop for Resolvedor {
        fn drop(&mut self) {
            *QUAL.lock().unwrap_or_else(|e| e.into_inner()) = None;
        }
    }
}

/// O último IP bom de cada nome digitado, para quando o nome falhar (R1 M3). Por nome: as portas digitadas usam o mesmo
/// IP (R2 M3). Podado quando o nome sai da lista; o `0.0.0.0` nunca entra (R2 B7).
static ULTIMO_BOM: Mutex<Vec<(String, IpAddr)>> = Mutex::new(Vec::new());
/// Os nomes com uma consulta ao sistema em andamento, com a hora em que começou: no máximo uma por nome (R1 B3). Uma
/// consulta com mais de 60 s perde a vez (R2 B3: a rede de segurança se o sistema nunca devolver).
static EM_VOO: Mutex<Vec<(String, std::time::Instant)>> = Mutex::new(Vec::new());
const IDADE_MAXIMA_EM_VOO: Duration = Duration::from_secs(60);

/// Os endereços digitados, já com a porta (R1 M2 e M3, R2 M3 da T002):
/// - os IPs passam direto;
/// - cada **nome** é resolvido **uma vez** (mesmo digitado com portas diferentes), todos ao mesmo tempo, com prazo
///   **total** de 2 s, ouvindo o `parar`;
/// - **fora** de qualquer trava (quem chama resolve antes de pegar a trava);
/// - um nome que falha (não achado, demorou, ou já tem consulta presa) fica com o **último IP bom**, se houver: a troca
///   continua pelo IP que funcionava, e a tela diz o que houve.
pub(super) fn digitados_completos(a: &Ajustes, parar: &AtomicBool) -> Vec<String> {
    let porta_padrao = crate::portatil::portas().0;
    let mut saida = Vec::new();
    let mut entradas: Vec<(String, u16)> = Vec::new();
    for e in &a.enderecos {
        if let Ok(s) = e.parse::<SocketAddr>() {
            saida.push(s.to_string());
        } else if let Ok(ip) = e.parse::<IpAddr>() {
            saida.push(SocketAddr::new(ip, porta_padrao).to_string());
        } else if let Some((nome, porta)) = separar_porta(e).filter(|(n, _)| nome_valido(n)) {
            entradas.push((nome.to_string(), porta.unwrap_or(porta_padrao)));
        }
    }
    let mut nomes: Vec<String> = Vec::new();
    for (n, _) in &entradas {
        if !nomes.contains(n) {
            nomes.push(n.clone());
        }
    }
    ULTIMO_BOM.lock().unwrap_or_else(|e| e.into_inner()).retain(|(n, _)| nomes.contains(n));
    let (tx, rx) = std::sync::mpsc::channel();
    let mut esperando = 0usize;
    for nome in &nomes {
        let ja_em_voo = {
            let mut v = EM_VOO.lock().unwrap_or_else(|e| e.into_inner());
            v.retain(|(_, desde)| desde.elapsed() < IDADE_MAXIMA_EM_VOO);
            if v.iter().any(|(n, _)| n == nome) {
                true
            } else {
                v.push((nome.clone(), std::time::Instant::now()));
                false
            }
        };
        if ja_em_voo {
            continue;
        }
        let (tx, dentro) = (tx.clone(), nome.clone());
        let lancou = std::thread::Builder::new().name("resolver-nome".into()).spawn(move || {
            // R3 B3: o 0.0.0.0 (um DNS que bloqueia nomes devolve isso) é uma falha, e não um endereço.
            let ip = resolver_agora(&dentro, 0).map(|a| a.ip()).filter(|ip| !ip.is_unspecified());
            if let Some(ip) = ip {
                // Mesmo que a resposta chegue depois do prazo, ela vale para o próximo ciclo (R2 B3).
                let mut v = ULTIMO_BOM.lock().unwrap_or_else(|e| e.into_inner());
                v.retain(|(n, _)| *n != dentro);
                v.push((dentro.clone(), ip));
                let excesso = v.len().saturating_sub(64);
                v.drain(..excesso);
            }
            EM_VOO.lock().unwrap_or_else(|e| e.into_inner()).retain(|(n, _)| *n != dentro);
            let _ = tx.send((dentro, ip));
        });
        if lancou.is_ok() {
            esperando += 1;
        } else {
            EM_VOO.lock().unwrap_or_else(|e| e.into_inner()).retain(|(n, _)| n != nome);
        }
    }
    drop(tx);
    let mut respostas: Vec<(String, Option<IpAddr>)> = Vec::new();
    let fim = std::time::Instant::now() + LIMITE_DO_NOME;
    while respostas.len() < esperando && !parar.load(std::sync::atomic::Ordering::SeqCst) {
        let falta = fim.saturating_duration_since(std::time::Instant::now());
        if falta.is_zero() {
            break;
        }
        match rx.recv_timeout(falta.min(Duration::from_millis(50))) {
            Ok(r) => respostas.push(r),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    for nome in &nomes {
        let resposta = respostas.iter().find(|(n, _)| n == nome).map(|(_, r)| *r);
        let ultimo =
            ULTIMO_BOM.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(n, _)| n == nome).map(|(_, ip)| *ip);
        let ip = match resposta {
            Some(Some(ip)) => {
                anotar_resolvido(nome, texto_do_ip(&ip));
                Some(ip)
            }
            outra => {
                let motivo = if outra.is_some() { "não foi encontrado na rede" } else { "não respondeu a tempo" };
                match ultimo {
                    Some(bom) => {
                        anotar_resolvido(nome, format!("{motivo}; usando o último endereço bom, {bom}"));
                        Some(bom)
                    }
                    None => {
                        anotar_resolvido(nome, motivo.to_string());
                        None
                    }
                }
            }
        };
        if let Some(ip) = ip {
            for (n, porta) in &entradas {
                if n == nome {
                    saida.push(SocketAddr::new(ip, *porta).to_string());
                }
            }
        }
    }
    saida
}

/// Só nos testes (R3 M1): roda a resolução dos endereços digitados como o ciclo faz, sem o motor.
#[cfg(test)]
pub(crate) fn resolver_digitados_para_teste(conn: &rusqlite::Connection) -> Vec<String> {
    let a = super::ajustes::ajustes(conn).expect("os ajustes da troca");
    digitados_completos(&a, &AtomicBool::new(false))
}

/// O IP para a tela; o do próprio computador é avisado (R1 B2).
fn texto_do_ip(ip: &IpAddr) -> String {
    if ip.is_loopback() || ip.is_unspecified() {
        format!("{ip} (este próprio computador)")
    } else {
        ip.to_string()
    }
}

fn texto_do_endereco(a: &SocketAddr) -> String {
    texto_do_ip(&a.ip())
}

/// Puxa de **um caminho** (`endereco`), saindo pela `saida` planejada quando
/// houver. Quem o caminho é — qual caixa — só se sabe pela resposta: o contador,
/// a marca e a geração são do caixa, nunca do endereço. Um caminho novo de um
/// caixa conhecido continua do contador dele.
pub(crate) fn puxar_por(
    caminho: &Path,
    endereco: &str,
    porta_local: u16,
    parar: Option<&AtomicBool>,
    saida: Option<&Saida>,
) -> Resultado<Puxada> {
    puxar_pela_rota(caminho, porta_local, parar, || Ok(Rota::Rede(endereco_completo(endereco)?, saida)))
}

/// A bancada e o adaptador fornecem somente bytes. A identidade do destino
/// vem do canal e do registro da loja, inclusive quando o rádio ainda é novo.
pub fn puxar_por_bluetooth<F: crate::troca::fluxo::Fluxo>(
    caminho: &Path,
    dispositivo: &str,
    parar: Option<&AtomicBool>,
    abrir: impl Fn() -> Resultado<F>,
) -> Resultado<Puxada> {
    puxar_pela_rota(caminho, 0, parar, || Ok(Rota::bluetooth(caminho, dispositivo, abrir)))
}

pub(super) fn puxar_pela_rota<'a>(
    caminho: &Path,
    porta_local: u16,
    parar: Option<&AtomicBool>,
    resolver: impl FnOnce() -> Resultado<Rota<'a>>,
) -> Resultado<Puxada> {
    let _trava = TRAVA.read().unwrap_or_else(|e| e.into_inner());
    // A3: banco com defeito (modo seguro): não aplica nada de ninguém.
    if estrutura::defeito(caminho).is_some() {
        return Err(Erro::validacao(TEXTO_MODO_SEGURO));
    }
    let mut conn = abrir_conexao(caminho)?;
    if crate::faixas::copia_detectada(&conn)? {
        return Err(Erro::validacao(crate::faixas::texto_do_bloqueio(crate::faixas::BLOQUEIO_COPIA)));
    }
    let a = ajustes(&conn)?;
    // DT-P4-26: o contexto do protocolo 4 deste caixa (None = ainda não fala o P4).
    let ctx = p4::contexto(&conn, caminho);
    let rota = resolver()?;
    let (ip, mut dispositivo) = match &rota {
        Rota::Rede(alvo, _) => (Some(*alvo), String::new()),
        Rota::Bluetooth { dono, .. } => (None, dono.to_string()),
    };
    let mut total = 0;
    let mut recomecos = 0;
    let mut sondou = false;
    let mut lotes = 0usize;
    let mut houve_suspensao = false;
    let mut confirmacao: Option<rede_local::Confirmacao>;
    // Passo 5.4: o resumo das tabelas deste caixa, mandado no primeiro pedido
    // da troca (de tempos em tempos; veja `conferencia`).
    let mut primeiro_pedido = true;
    loop {
        // Contador, marca e geração guardados deste outro caixa. Na primeira
        // volta o caixa só se conhece pelo endereço: pelo caminho já aprendido
        // (outro caminho do mesmo caixa) ou, antes, pelo par que tinha este endereço.
        #[allow(clippy::type_complexity)]
        let guardado: Option<(String, i64, Option<String>, Option<String>)> = if let Some(alvo) =
            ip.filter(|_| dispositivo.is_empty())
        {
            let dono = caminhos::dono_do_endereco(&conn, &alvo.to_string())?;
            match dono {
                Some(d) => conn
                    .query_row(
                        "SELECT dispositivo, cursor, marca, geracao FROM sync_par WHERE dispositivo = ?1",
                        [d],
                        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
                    )
                    .optional()?,
                None => conn
                    .query_row(
                        "SELECT dispositivo, cursor, marca, geracao FROM sync_par WHERE endereco = ?1 ORDER BY visto_em DESC LIMIT 1",
                        [alvo.to_string()],
                        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
                    )
                    .optional()?,
            }
        } else {
            conn.query_row(
                "SELECT dispositivo, cursor, marca, geracao FROM sync_par WHERE dispositivo = ?1",
                [&dispositivo],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )
            .optional()?
        };
        let (dono, cursor, marca, geracao_guardada) = guardado.unwrap_or_default();
        // Endereço de caixa ainda desconhecido, numa loja que já tem outros
        // caixas: pode ser outro caminho de um deles (ex.: endereço digitado).
        // Uma pergunta curta, com um contador que não existe em nenhum banco,
        // faz o outro lado responder só quem é (é o jeito que o protocolo já
        // tem de dizer "recomece"); depois se pede de verdade, do contador certo.
        // A sessão Bluetooth com destino conhecido já confirma o dispositivo
        // pelo canal antes de enviar o pedido, inclusive na primeira puxada.
        let radio_identificado = matches!(&rota, Rota::Bluetooth { dono, .. } if !dono.is_empty());
        let sonda = !radio_identificado && dono.is_empty() && !sondou && {
            let existe: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM sync_par)", [], |l| l.get(0))?;
            existe
        };
        let (minha_loja, sou_novo) = crate::loja::campos(&conn)?;
        let mut pedido = json!({ "tipo": "puxar", "protocolo": PROTOCOLO, "desde": if sonda { i64::MAX } else { cursor },
                                 "marca": if sonda { Some("sonda".to_string()) } else { marca },
                                 "dispositivo": a.dispositivo, "nome": a.nome, "porta": porta_local,
                                 "esquema": estrutura::versao_da_estrutura() as i64, "recursos": RECURSOS,
                                 "loja": minha_loja, "novo": sou_novo });
        // 010 (T006a, P7; H5, I5): numa loja da Beta, o resumo da linha-raiz vai na 1ª mensagem.
        if let Some(r) = crate::loja::resumo_da_raiz(&conn)? {
            pedido["raiz"] = json!(r);
        }
        // Passo 5.4 (PEND-35): a troca anterior com este caixa terminou
        // completa — de tempos em tempos, o primeiro pedido leva o resumo das
        // tabelas daqui. Se ele também estiver em dia, devolve o dele e os dois
        // comparam (nenhuma conexão a mais; erro aqui não atrapalha a troca).
        // Só por um caminho que não falhou: a conferência conta como tentada antes de a conexão abrir, e um endereço que
        // não responde gastaria a vez do que funciona.
        let meu_resumo = if primeiro_pedido
            && !sonda
            && !dono.is_empty()
            && completo_antes(&conn, &dono)?
            && match ip {
                Some(alvo) => caminhos::sem_falha(&conn, &alvo.to_string())?,
                None => true,
            } {
            conferencia::resumo_do_pedido(&conn, caminho, &dono)
        } else {
            None
        };
        primeiro_pedido = primeiro_pedido && (sonda || dono.is_empty());
        if let Some(r) = &meu_resumo {
            pedido["resumo"] = r.clone();
        }
        // 010 (T008): o resumo do registro de caixas daqui e o último deste outro caixa já aplicado.
        super::viagem::campos_do_pedido(&conn, &dono, &mut pedido)?;
        // A conexão só abre com o pedido pronto: o outro caixa desliga quem não manda o pedido em `PRAZO_DO_PEDIDO`, e o
        // resumo das tabelas de uma loja grande, num computador lento, passa disso.
        let (mut fio, conf) = rota.abrir(&conn, ctx.as_ref(), &dono, parar)?;
        confirmacao = conf;
        let saiu = agora_ms();
        fio.enviar(&pedido)?;
        let resposta = super::retiradas::resposta(&conn, fio.as_mut(), &pedido, parar)?;
        // Outro protocolo: recusa antes de ler qualquer alteração.
        if resposta["protocolo"].as_i64() != Some(PROTOCOLO) {
            return Err(Erro::validacao(PROTOCOLO_DIFERENTE));
        }
        let voltou = agora_ms();
        // 010 (T006a, P7; H5): o outro computador é de outra loja (ele recusou, ou a linha-raiz dele é outra).
        let minha = crate::loja::resumo_da_raiz(&conn)?;
        if let Some(texto) = recusa_de_outra_loja(minha.as_deref(), &resposta) {
            if let Some(alvo) = ip.filter(|_| minha.is_some()) {
                crate::loja::anotar_outra_loja(&conn, resposta["nome"].as_str().unwrap_or(""), &alvo.ip().to_string())?;
            }
            return Err(Erro::validacao(texto));
        }
        dispositivo = resposta["dispositivo"].as_str().unwrap_or_default().to_string();
        if dispositivo.is_empty() || dispositivo == a.dispositivo {
            return Err(Erro::validacao(caminhos::ESTE_MESMO_CAIXA));
        }
        // DT-P4-28: pelo P4, o `dispositivo` que o outro caixa diz ser tem de ser o da chave do canal (I3), antes de
        // aplicar qualquer coisa. (T006b, P4: o registro da cadeia, que vinha junto, saiu; o plano viaja na T008.)
        if let (Some(par), Some(ctx)) = (fio.chave_do_par(), ctx.as_ref()) {
            if ctx.chave_de(&conn, &dispositivo)? != Some(par) {
                p4::anotar_recusa_de_identidade(&dispositivo, &par);
                return Err(Erro::validacao(p4::TEXTO_CAIXA_NAO_CONFERE));
            }
        }
        // 010 (T008): o registro de caixas do outro caixa é diferente do daqui e do último aplicado: busca as páginas e
        // aplica (antes das alterações: uma retirada muda quem está autorizado). Um erro aqui não para a troca: fica no
        // registro técnico, e a próxima troca tenta de novo.
        let retiradas = resposta["registroPendente"] == true
            && !resposta["retiradasAplicadas"].is_null()
            && resposta["retiradasAplicadas"] != pedido["retiradasAplicadas"];
        let atualizando = retiradas.then(|| super::retiradas::Atualizacao::iniciar(&conn));
        if resposta["registroPendente"] == true {
            if let (Some(c), Some(copia)) = (ctx.as_ref(), resposta["resumoRegistro"].as_str()) {
                let r = super::viagem::buscar_e_aplicar(
                    &mut conn,
                    &a,
                    &rota,
                    c,
                    &dispositivo,
                    porta_local,
                    parar,
                    copia,
                    retiradas,
                );
                if let Err(e) = r {
                    if retiradas {
                        return Err(e);
                    }
                    crate::registro::anotar(&format!("troca de dados: registro de caixas: {e}"));
                }
            }
        } else if let Err(e) = super::viagem::anotar_em_dia(&conn, &dispositivo, &pedido, &resposta) {
            // Revisão 24, B1: o resumo do outro caixa é igual ao daqui: o `registroVisto` é gravado sem baixar nada.
            crate::registro::anotar(&format!("troca de dados: registro de caixas: {e}"));
        }
        drop(atualizando);
        // A página que acabou de chegar pode ter retirado uma das pontas.
        if ip.is_none() && resposta["registroPendente"] == true {
            let c = ctx.as_ref().ok_or_else(|| Erro::validacao(p4::TEXTO_CAIXA_SEM_APROVACAO))?;
            if !c.autorizado(&conn)? || c.chave_de(&conn, &dispositivo)? != fio.chave_do_par() {
                return Err(Erro::validacao(crate::troca::protocolo4::canal::TEXTO_RECUSA));
            }
        }
        if let Some(par) = fio.chave_do_par().filter(|_| resposta["resumoRegistro"].is_string()) {
            super::retiradas::confirmar(&conn, &par, &resposta)?;
        }
        // FALHA-01: um caixa novo só recebe (a loja já foi conferida: o canal e a linha-raiz, acima).
        match crate::loja::decidir(&conn, &resposta, true)? {
            crate::loja::Decisao::NadaAReceber => {
                // Caixa novo entrando na loja: ele é que recebe daqui.
                rota.registrar(&conn, &dispositivo, resposta["nome"].as_str().unwrap_or(""))?;
                let confirmacao = confirmacao.unwrap_or(rede_local::Confirmacao {
                    preso_ao_ip: false,
                    preso_a_interface: None,
                    local: None,
                });
                return Ok(Puxada { dispositivo, total: 0, confirmacao });
            }
            crate::loja::Decisao::Aceita => {}
        }
        rota.registrar(&conn, &dispositivo, resposta["nome"].as_str().unwrap_or(""))?;
        registrar_versao(&conn, &dispositivo, &resposta)?;
        // Caixa retirado da loja: não troca dados até o gerente readmitir.
        if let Some(m) = resposta["recusado"].as_str() {
            return Err(Erro::validacao(m));
        }
        if retirado(&conn, &dispositivo)? {
            return Err(Erro::validacao(TEXTO_RETIRADO_AQUI));
        }
        // Passo 5.2, regra de versão homogênea (veja `RECURSO_CLASSES`): nada
        // de um caixa de versão anterior é aplicado aqui.
        if !recursos_da_troca(&resposta) {
            return Err(Erro::validacao(PROTOCOLO_DIFERENTE));
        }
        // Etapa B da 0.9.20: nem de um de outra estrutura do banco (veja `mesma_estrutura`): nada é aplicado, e a
        // numeração não anda.
        if !mesma_estrutura(&resposta) {
            return Err(Erro::validacao(texto_da_estrutura(
                Some(estrutura::versao_da_estrutura() as i64),
                resposta["esquema"].as_i64(),
            )));
        }
        if sonda {
            // Só queria saber quem é; a resposta (sem alterações) não se aplica.
            sondou = true;
            continue;
        }
        // Neste endereço agora está outro caixa (computador trocado): pede de
        // novo com o contador dele, sem aplicar o que veio.
        if !dono.is_empty() && dono != dispositivo {
            recomecos += 1;
            if recomecos > 3 {
                return Err(Erro::validacao("A troca de dados não conseguiu recomeçar com este caixa."));
            }
            continue;
        }
        let geracao_dele = resposta["geracao"].as_str().unwrap_or_default().to_string();
        let seq_dele = resposta["seqMaxima"].as_i64().unwrap_or(i64::MAX);
        let motivo = if resposta["recomecar"].as_bool().unwrap_or(false) {
            Some("o contador não bate com o banco dele")
        } else if geracao_guardada.as_deref().is_some_and(|g| !g.is_empty() && g != geracao_dele) {
            Some("o banco dele voltou de um backup")
        } else if seq_dele < cursor {
            Some("a numeração dele voltou para trás")
        } else {
            None
        };
        if let Some(motivo) = motivo {
            // Recomeça do zero com ele: recebe tudo de novo; o que já estava
            // aqui é reconhecido pelo id e não é aplicado outra vez.
            crate::registro::anotar(&format!("troca de dados: recomeçando do zero com um caixa ({motivo})"));
            conn.execute(
                "UPDATE sync_par SET cursor = 0, marca = NULL, geracao = ?2, completo_em = NULL WHERE dispositivo = ?1",
                params![dispositivo, geracao_dele],
            )?;
            super::grupo::recomecou(&conn, &dispositivo)?;
            recomecos += 1;
            if recomecos > 3 {
                return Err(Erro::validacao("A troca de dados não conseguiu recomeçar com este caixa."));
            }
            continue;
        }
        let lista: Vec<Alteracao> = serde_json::from_value(resposta["alteracoes"].clone())?;
        let ultima = lista.iter().max_by_key(|x| x.seq).map(|x| (x.seq, x.id.clone()));
        let novo_cursor = ultima.as_ref().map_or(cursor, |(m, _)| *m);
        // O lote e o novo contador numa transação só (marca d'água: tudo até
        // o contador está gravado ou guardado em `sync_pendencia`).
        let marca_nova = ultima.as_ref().map(|(_, id)| id.clone()).unwrap_or_default();
        let r = aplicar_de(
            &mut conn,
            &lista,
            &dispositivo,
            Some(AvancoCursor {
                dispositivo: &dispositivo,
                de: cursor,
                para: novo_cursor,
                marca: &marca_nova,
                geracao: &geracao_dele,
            }),
        )?;
        total += r.novas;
        houve_suspensao |= r.suspenso;
        let avancou = r.avancou;
        // Passo 5.4: o outro caixa devolveu o resumo dele (estava em dia).
        if let Some(meu) = &meu_resumo {
            if dono == dispositivo {
                conferencia::conferir(&conn, caminho, &dispositivo, meu, &resposta["resumo"]);
            }
        }
        // Troca COMPLETA com este caixa (R-05): não há mais nada a receber e o
        // contador chegou ao máximo dele. É a prova de que ele já entregou tudo.
        // (Etapa B da 0.9.20: não enquanto uma mudança de preços dele espera as partes que faltam.)
        if avancou
            && !resposta["temMais"].as_bool().unwrap_or(false)
            && novo_cursor >= seq_dele
            && super::espera::esperando(&conn, Some(&dispositivo))? == 0
        {
            conn.execute(
                "UPDATE sync_par SET completo_em = ?2 WHERE dispositivo = ?1",
                params![dispositivo, tempo::agora()],
            )?;
        }
        // Relógio do outro caixa (descontando o tempo da viagem pela rede).
        let diferenca = resposta["agoraMs"].as_i64().map(|dele| dele - (saiu + voltou) / 2);
        let aviso = match diferenca {
            Some(diferenca) => {
                if diferenca.abs() > RELOGIO_TOLERANCIA_MS {
                    let minutos = (diferenca.abs() + 30_000) / 60_000;
                    format!(
                        "O relógio dele está {minutos} min {} em relação a este. Acerte a data e a hora dos dois.",
                        if diferenca > 0 { "adiantado" } else { "atrasado" }
                    )
                } else {
                    String::new()
                }
            }
            None => String::new(),
        };
        // Nem uma nova conexão sem mudanças deve apagar o aviso de uma
        // suspensão em aberto. A consulta inclui a medida do relógio à parte.
        conn.execute(
            "UPDATE sync_par SET sincronizado_em = ?2, erro = CASE WHEN ?5 OR
              (instr(erro,?6)=1 AND EXISTS(SELECT 1 FROM sync_pendencia
                WHERE lado='recebida' AND origem=?1 AND estado='pendente'
                  AND motivo IN ('erro_aplicacao','dependencia_suspensa')))
              THEN erro ELSE ?3 END,
             relogio_ms = ?4 WHERE dispositivo = ?1",
            params![
                dispositivo,
                tempo::agora(),
                aviso,
                diferenca.unwrap_or(0),
                houve_suspensao,
                super::aplicacao::TEXTO_LOTE_COMECO
            ],
        )?;
        conferencia::trocou(caminho, &dispositivo, conferencia::relogio());
        lotes += 1;
        // Quem voltou à rede ainda não tinha os recibos no primeiro pedido.
        // Devolva-os nesta troca, mesmo se o último lote já veio completo.
        // Só o estado realmente aplicado aqui gera uma nova confirmação.
        let confirmar_retiradas = if retiradas && fio.chave_do_par().is_some() {
            let mut atual = json!({});
            super::retiradas::informar(&conn, &mut atual)?;
            atual["retiradasConfirmadas"] != pedido["retiradasConfirmadas"]
        } else {
            false
        };
        if (!resposta["temMais"].as_bool().unwrap_or(false) && !confirmar_retiradas)
            || parar.is_some_and(|p| p.load(Ordering::SeqCst))
            || interrompida(caminho)
            || lotes_maximos(&conn).is_some_and(|n| lotes >= n)
        {
            break;
        }
        // F89-4 (proposta, decisão técnica com veto): dá a vez ao balcão antes
        // de pedir a resposta seguinte. Cada resposta é aplicada numa transação
        // e segura a escrita; com as respostas uma atrás da outra, a escrita
        // fica livre só por milissegundos, e a espera do SQLite (que acorda de
        // 100 em 100 ms) pode não achar a brecha (achado do t2_5).
        thread::sleep(VEZ_DO_BALCAO);
    }
    // Códigos das peças: depois de receber tudo do caixa que distribui as
    // faixas (assim este caixa já conhece todos os códigos que ele conhece),
    // pede a faixa se não tem ou se está acabando (veja `faixas`).
    if !parar.is_some_and(|p| p.load(Ordering::SeqCst))
        && !interrompida(caminho)
        && crate::faixas::distribuidor(&conn)?.as_deref() == Some(dispositivo.as_str())
        && crate::faixas::precisa(&conn)?
    {
        match pedir_faixa_pela_rota(&mut conn, &rota, ctx.as_ref(), &dispositivo) {
            Ok(n) => total += n,
            Err(e) => crate::registro::anotar(&format!("troca de dados: pedido de faixa de códigos: {e}")),
        }
    }
    let conferencia_local = conferencia::planejar_local(&conn, caminho, total > 0 || houve_suspensao)?;
    if conferencia_local.is_some() {
        #[cfg(test)]
        CONFERENCIAS_DE_TESTE.set((CONFERENCIAS_DE_TESTE.get().0 + 1, CONFERENCIAS_DE_TESTE.get().1));
        registrar_referencias(&conn)?;
    }
    // 017 (T008): a conta que substitui outra pode chegar sem nenhuma linha nova. Sem o estado das contas, os nomes ficam para
    // a próxima troca (a regra poderia mudar o nome errado).
    match crate::troca::protocolo4::substituta::nomes_das_contas(&conn) {
        Ok(nomes) if total > 0 || !nomes.antigas.is_empty() => {
            crate::usuarios::resolver_nomes_repetidos(&conn, &nomes)?;
        }
        Ok(_) => {}
        Err(e) => crate::registro::anotar(&format!("troca de dados: os nomes dos usuários: {e}")),
    }
    // Também refaz avisos de uma passada que caiu depois de avançar o cursor.
    if let Some(local) = conferencia_local {
        #[cfg(test)]
        CONFERENCIAS_DE_TESTE.set((CONFERENCIAS_DE_TESTE.get().0, CONFERENCIAS_DE_TESTE.get().1 + 1));
        verificar_depois(&conn)?;
        local.concluir();
    }
    // Peças deste caixa com código a definir recebem código da faixa.
    if let Err(e) = crate::atribuicao::manter(&mut conn) {
        crate::registro::anotar(&format!("códigos das peças: {e}"));
    }
    let confirmacao =
        confirmacao.unwrap_or(rede_local::Confirmacao { preso_ao_ip: false, preso_a_interface: None, local: None });
    Ok(Puxada { dispositivo, total, confirmacao })
}

/// A última troca com este outro caixa terminou completa (R-05: recebeu tudo
/// o que ele tinha)?
pub(super) fn completo_antes(conn: &Connection, dispositivo: &str) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT completo_em IS NOT NULL FROM sync_par WHERE dispositivo = ?1", [dispositivo], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// 010 (T006a, P7; H5): a resposta diz que o outro computador é de outra loja: ele recusou por isso, ou a linha-raiz
/// dele (o resumo em `raiz`) é outra que `minha`.
pub(super) fn resposta_de_outra_loja(minha: &str, resposta: &Value) -> bool {
    resposta["recusado"].as_str() == Some(crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA)
        || resposta["raiz"].as_str().is_some_and(|dele| dele != minha)
}

/// 010 (T009, P4; B-11 da revisão 16): o texto da recusa por outra loja, se houver. Com a linha-raiz aqui (`minha`), é
/// "outra loja". Sem ela, a recusa do outro computador quer dizer que este perdeu o registro da loja.
pub(super) fn recusa_de_outra_loja(minha: Option<&str>, resposta: &Value) -> Option<&'static str> {
    match minha {
        Some(m) => resposta_de_outra_loja(m, resposta).then_some(crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA),
        None => (resposta["recusado"].as_str() == Some(crate::loja::TEXTO_COMPUTADOR_DE_OUTRA_LOJA))
            .then_some(crate::loja::TEXTO_SEM_O_REGISTRO_DA_LOJA),
    }
}

/// Pede ao distribuidor uma faixa de códigos das peças. A faixa chega como
/// uma alteração do log (com o mesmo id que o distribuidor gravou) e fica
/// gravada aqui antes de qualquer código dela ser dado. Devolve quantas
/// alterações eram novas.
#[cfg(test)]
pub(super) fn pedir_faixa(
    conn: &mut Connection,
    alvo: &SocketAddr,
    saida: Option<&Saida>,
    ctx: Option<&p4::ContextoP4>,
    dono: &str,
) -> Resultado<usize> {
    pedir_faixa_pela_rota(conn, &Rota::Rede(*alvo, saida), ctx, dono)
}

pub(super) fn pedir_faixa_pela_rota(
    conn: &mut Connection,
    rota: &Rota<'_>,
    ctx: Option<&p4::ContextoP4>,
    dono: &str,
) -> Resultado<usize> {
    let mut pedido = crate::faixas::pedido(conn)?;
    pedido["tipo"] = json!("faixa");
    pedido["protocolo"] = json!(PROTOCOLO);
    let (loja, novo) = crate::loja::campos(conn)?;
    pedido["loja"] = json!(loja);
    pedido["novo"] = json!(novo);
    if let Some(r) = crate::loja::resumo_da_raiz(conn)? {
        pedido["raiz"] = json!(r);
    }
    let (mut fio, _) = rota.abrir(conn, ctx, dono, None)?;
    fio.enviar(&pedido)?;
    // C2-3 (R1 da 2C): o limite é o das respostas, como na puxada. (010, T008: a resposta
    // da faixa não leva mais o registro de caixas, que viaja em páginas pela `viagem`.)
    let resposta = fio.receber(TAMANHO_MAXIMO, Duration::from_secs(30), None)?;
    gravar_faixa_recebida(conn, &resposta)
}

/// Um anúncio recebido vira caminho? Não o do próprio caixa (por outra de
/// suas interfaces) e não o que vem de VPN/virtual/celular sem liberação.
pub(super) fn aceitar_anuncio(
    dispositivo: &str,
    a: &Ajustes,
    interfaces: Option<&[Interface]>,
    endereco: &str,
) -> bool {
    dispositivo != a.dispositivo && rede_local::caminho_aprendido_vale(interfaces, endereco, &a.interfaces)
}

/// O motivo, para a tela, de uma porta da troca de dados que não abre.
/// O motivo que chega à tela (T023, parecer 121 M-1): sem o texto do sistema; ele vai só para o registro
/// (`texto_da_porta`).
pub(super) fn motivo_da_porta(protocolo: &str, porta: u16) -> String {
    format!("não foi possível abrir a porta {protocolo} {porta}; outro programa pode estar usando essa porta")
}

/// O que vai para o registro quando uma porta da troca de dados não abre: o motivo e o erro do sistema.
pub(super) fn texto_da_porta(motivo: &str, erro: &str) -> String {
    format!("troca de dados: {motivo} ({erro})")
}

/// RD-B (regra 5): identificação de qual instância do Rustinho neste computador
/// está ocupando uma porta da troca de dados.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OcupanteDaPorta {
    pub protocolo: String,
    pub porta: u16,
    pub pid: u32,
    pub banco: String,
    pub pasta: String,
    pub loja: String,
    pub caixa: String,
}

fn mapa_ocupantes() -> &'static Mutex<HashMap<(String, u16), OcupanteDaPorta>> {
    static M: std::sync::OnceLock<Mutex<HashMap<(String, u16), OcupanteDaPorta>>> = std::sync::OnceLock::new();
    M.get_or_init(|| Mutex::new(HashMap::new()))
}

#[cfg(all(test, unix))]
#[test]
fn tro12_aviso_de_porta_usa_so_area_privada_e_confere_o_arquivo() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    let marca = "RUSTINHO_TESTE_TRO12";
    if std::env::var_os(marca).is_none() {
        let base = std::env::temp_dir().join(crate::tempo::novo_id());
        let casa = base.join("casa");
        let comum = base.join("comum");
        fs::create_dir_all(&comum).unwrap();
        fs::create_dir_all(&casa).unwrap();
        fs::set_permissions(&casa, fs::Permissions::from_mode(0o700)).unwrap();
        let resultado = std::process::Command::new(std::env::current_exe().unwrap())
            .env(marca, "1")
            .env("HOME", &casa)
            .env("TMPDIR", &comum)
            .env_remove("XDG_RUNTIME_DIR")
            .args(["tro12_aviso_de_porta_usa_so_area_privada", "--nocapture"])
            .output()
            .unwrap();
        assert!(resultado.status.success(), "{}", String::from_utf8_lossy(&resultado.stderr));
        assert!(String::from_utf8_lossy(&resultado.stdout).contains("1 passed"));
        return;
    }
    let pasta = PathBuf::from(std::env::var_os("HOME").unwrap()).join(".rustinho-portas");
    let porta = 4235;
    let banco = pasta.join("simulado.db");
    registrar_ocupante_porta("TCP", porta, &banco);
    mapa_ocupantes().lock().unwrap().clear();
    assert!(!std::env::temp_dir().join("rustinho-portas").exists(), "usou a pasta compartilhada");
    let aviso = pasta.join("tcp-4235.json");
    let consultar = || ocupante_da_porta("TCP", porta, Path::new("outro.db"));
    assert!(consultar().is_some());
    assert_eq!(fs::metadata(&pasta).unwrap().permissions().mode() & 0o777, 0o700);
    assert_eq!(fs::metadata(&aviso).unwrap().permissions().mode() & 0o777, 0o600);
    fs::set_permissions(&aviso, fs::Permissions::from_mode(0o644)).unwrap();
    assert!(consultar().is_none());
    fs::set_permissions(&aviso, fs::Permissions::from_mode(0o600)).unwrap();
    fs::set_permissions(&pasta, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(consultar().is_none());
    assert_eq!(fs::metadata(&pasta).unwrap().permissions().mode() & 0o777, 0o755);
}

// Se a área do usuário não puder ser verificada, ainda há o mapa do processo.
fn privado(meta: &std::fs::Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid apenas consulta o usuário efetivo deste processo.
        meta.uid() == unsafe { libc::geteuid() }
            && meta.mode() & 0o077 == 0
            && (meta.is_dir() || (meta.is_file() && meta.nlink() == 1))
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const REPARSE_POINT: u32 = 0x400;
        meta.file_attributes() & REPARSE_POINT == 0 && (meta.is_dir() || meta.is_file())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = meta;
        false
    }
}

fn pasta_ocupantes() -> Option<PathBuf> {
    #[cfg(unix)]
    let p = {
        use std::os::unix::fs::MetadataExt;
        let casa = PathBuf::from(std::env::var_os("HOME")?);
        let meta = casa.symlink_metadata().ok()?;
        // SAFETY: consulta sem argumentos do usuário efetivo.
        if !casa.is_absolute() || !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o022 != 0
        {
            return None;
        }
        casa.join(".rustinho-portas")
    };
    #[cfg(windows)]
    let p = {
        let perfil = PathBuf::from(std::env::var_os("USERPROFILE")?);
        let temp = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Temp");
        if !perfil.is_absolute()
            || !temp.starts_with(&perfil)
            || !temp.canonicalize().ok()?.starts_with(perfil.canonicalize().ok()?)
            || !privado(&temp.symlink_metadata().ok()?)
        {
            return None;
        }
        temp.join("rustinho-portas")
    };
    #[cfg(not(any(unix, windows)))]
    let p: PathBuf = None?;
    let mut dir = std::fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        dir.mode(0o700);
    }
    if let Err(e) = dir.create(&p) {
        if e.kind() != std::io::ErrorKind::AlreadyExists {
            return None;
        }
    }
    let meta = p.symlink_metadata().ok()?;
    (meta.is_dir() && privado(&meta)).then_some(p)
}

fn arquivo_ocupante(protocolo: &str, porta: u16) -> Option<PathBuf> {
    let nome = match protocolo.to_ascii_uppercase().as_str() {
        "TCP" => "tcp",
        "UDP" => "udp",
        _ => return None,
    };
    Some(pasta_ocupantes()?.join(format!("{nome}-{porta}.json")))
}

fn ler_ocupante(protocolo: &str, porta: u16) -> Option<(PathBuf, OcupanteDaPorta)> {
    let arq = arquivo_ocupante(protocolo, porta)?;
    let meta = arq.symlink_metadata().ok()?;
    if !meta.is_file() || !privado(&meta) {
        return None;
    }
    let mut opcoes = std::fs::OpenOptions::new();
    opcoes.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opcoes.custom_flags(libc::O_NOFOLLOW);
    }
    let arquivo = opcoes.open(&arq).ok()?;
    let meta = arquivo.metadata().ok()?;
    if !meta.is_file() || !privado(&meta) {
        return None;
    }
    let o: OcupanteDaPorta = serde_json::from_reader(std::io::BufReader::new(arquivo)).ok()?;
    (o.porta == porta && o.protocolo.eq_ignore_ascii_case(protocolo)).then_some((arq, o))
}

fn ler_loja_e_caixa(caminho_banco: &Path) -> (String, String) {
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        caminho_banco,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return (String::new(), String::new());
    };
    let _ = conn.busy_timeout(Duration::from_millis(150));
    let loja = config::nome_loja(&conn).unwrap_or_default();
    let caixa = config::nome_caixa(&conn).unwrap_or_default();
    (loja, caixa)
}

fn pid_vivo(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    if pid == std::process::id() {
        return true;
    }
    #[cfg(unix)]
    {
        // SAFETY: kill com sinal 0 só verifica se o processo existe no sistema.
        let r = unsafe { libc::kill(pid as i32, 0) };
        r == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

pub(super) fn registrar_ocupante_porta(protocolo: &str, porta: u16, caminho_banco: &Path) {
    if porta == 0 || caminho_banco.as_os_str().is_empty() {
        return;
    }
    let (loja, caixa) = ler_loja_e_caixa(caminho_banco);
    let banco = caminho_banco.display().to_string();
    let pasta = caminho_banco.parent().unwrap_or(caminho_banco).display().to_string();
    let info = OcupanteDaPorta {
        protocolo: protocolo.to_ascii_uppercase(),
        porta,
        pid: std::process::id(),
        banco,
        pasta,
        loja,
        caixa,
    };
    if let (Some(arq), Ok(bytes)) = (arquivo_ocupante(protocolo, porta), serde_json::to_vec(&info)) {
        use std::io::Write;
        let tmp = arq.with_extension(format!("tmp-{}", crate::tempo::novo_id()));
        let mut opcoes = std::fs::OpenOptions::new();
        opcoes.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opcoes.mode(0o600);
        }
        let destino_seguro = match arq.symlink_metadata() {
            Ok(m) => m.is_file() && privado(&m),
            Err(e) => e.kind() == std::io::ErrorKind::NotFound,
        };
        if destino_seguro && opcoes.open(&tmp).and_then(|mut f| f.write_all(&bytes)).is_ok() {
            let _ = std::fs::rename(&tmp, &arq);
        }
    }
    let mut m = mapa_ocupantes().lock().unwrap_or_else(|e| e.into_inner());
    m.insert((protocolo.to_ascii_uppercase(), porta), info);
}

pub(super) fn remover_ocupante_porta(protocolo: &str, porta: u16, caminho_banco: &Path) {
    if porta == 0 {
        return;
    }
    let chave = (protocolo.to_ascii_uppercase(), porta);
    let meu = caminho_banco.display().to_string();
    {
        let mut m = mapa_ocupantes().lock().unwrap_or_else(|e| e.into_inner());
        if m.get(&chave).is_some_and(|o| o.banco == meu) {
            m.remove(&chave);
        }
    }
    if let Some((arq, o)) = ler_ocupante(protocolo, porta) {
        if o.banco == meu || !pid_vivo(o.pid) {
            let _ = std::fs::remove_file(&arq);
        }
    }
}

/// Descobre se outra instância do Rustinho neste computador registrou que ocupa
/// a `porta`, atualizando loja e caixa diretamente do banco dela quando acessível.
pub fn ocupante_da_porta(protocolo: &str, porta: u16, meu_banco: &Path) -> Option<OcupanteDaPorta> {
    if porta == 0 {
        return None;
    }
    let meu = meu_banco.display().to_string();
    let chave = (protocolo.to_ascii_uppercase(), porta);
    let cand = {
        let m = mapa_ocupantes().lock().unwrap_or_else(|e| e.into_inner());
        m.get(&chave).filter(|o| o.banco != meu && pid_vivo(o.pid)).cloned()
    }
    .or_else(|| {
        let (_, o) = ler_ocupante(protocolo, porta)?;
        (o.banco != meu && pid_vivo(o.pid)).then_some(o)
    })?;
    let mut atualizado = cand;
    let p_banco = Path::new(&atualizado.banco);
    if p_banco.is_file() {
        let (loja, caixa) = ler_loja_e_caixa(p_banco);
        if !loja.is_empty() {
            atualizado.loja = loja;
        }
        if !caixa.is_empty() {
            atualizado.caixa = caixa;
        }
    }
    Some(atualizado)
}

/// Resumo legível do outro Rustinho que ocupa a porta ("loja \"X\", Caixa 1").
pub fn resumo_ocupante(o: &OcupanteDaPorta) -> String {
    let loja = if o.loja.trim().is_empty() {
        "loja ainda não configurada".to_string()
    } else {
        format!("loja \"{}\"", o.loja.trim())
    };
    let caixa = if o.caixa.trim().is_empty() { "Caixa 1" } else { o.caixa.trim() };
    format!("{loja}, {caixa}")
}

/// Ocupante em conflito com este banco (quando há falha ativa de porta na supervisão).
pub fn ocupante_em_conflito(meu_banco: &Path, porta_tcp: u16, porta_udp: u16) -> Option<OcupanteDaPorta> {
    let s = crate::supervisao::situacao(meu_banco);
    if !s.com_falha() {
        return None;
    }
    ocupante_da_porta("TCP", porta_tcp, meu_banco).or_else(|| ocupante_da_porta("UDP", porta_udp, meu_banco))
}

/// O motivo que chega à tela, com quem ocupa a porta quando é outro Rustinho; o erro do sistema e a pasta do outro
/// Rustinho ficam fora (T023, parecer 121 M-1) e vão para o registro (`texto_da_porta`).
pub(super) fn motivo_da_porta_com_ocupante(protocolo: &str, porta: u16, _erro: &str, meu_banco: &Path) -> String {
    if let Some(o) = ocupante_da_porta(protocolo, porta, meu_banco) {
        let quem = resumo_ocupante(&o);
        format!(
            "não foi possível abrir a porta {protocolo} {porta}: já está em uso por outro Rustinho aberto neste \
             computador, {quem}"
        )
    } else {
        motivo_da_porta(protocolo, porta)
    }
}

/// Guarda o problema do motor uma vez só (as tentativas repetem o mesmo).
pub(super) fn guardar_problema(problemas: &Mutex<Vec<String>>, texto: String) {
    let mut p = problemas.lock().unwrap_or_else(|e| e.into_inner());
    if !p.contains(&texto) {
        p.push(texto);
    }
}

/// E6-1 (T002 da 009): o endereço de outro caixa pode ser um nome.
#[cfg(test)]
mod testes_nomes {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};
    use std::sync::atomic::{AtomicU8, Ordering};

    use super::resolvedor_de_teste::UM_POR_VEZ;

    use super::resolvedor_de_teste::Resolvedor;

    #[test]
    fn t002_validacao_aceita_nomes_e_recusa_lixo() {
        for bom in [
            "192.168.0.12",
            "192.168.0.12:47810",
            "caixa2",
            "caixa2.loja.local",
            "caixa-2.loja.local:47810",
            "loja.exemplo.com.",
        ] {
            assert!(endereco_valido(bom), "{bom}");
        }
        for ruim in [
            "",
            "-caixa",
            "caixa-",
            "caixa_2",
            "caixa 2",
            "192.168.0",
            "192.168.0.300",
            "caixa2:0",
            "caixa2:70000",
            "a..b",
            "ca*ixa",
        ] {
            assert!(!endereco_valido(ruim), "{ruim}");
        }
        let longo = format!("{}.local", "a".repeat(64));
        assert!(!endereco_valido(&longo), "parte com mais de 63");
    }

    #[test]
    fn t002_salvar_aceita_nome() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        salvar_ajustes(&b.conn, false, "caixa2.loja.local, 192.168.0.5:47810").unwrap();
        let e = salvar_ajustes(&b.conn, false, "caixa_2").unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("enderecos"));
        // R3 B7: a mensagem diz o motivo (o nome do Windows com sublinhado).
        assert!(e.to_string().contains("sublinhado"), "{e}");
    }

    #[test]
    fn t002_nome_que_resolve_e_que_nao_resolve() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let a = endereco_completo("localhost:47999").unwrap();
        assert_eq!(a, SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 47999), "localhost, pelo resolvedor do sistema");
        // R2 B8: o nome que não existe vem do resolvedor de teste (um DNS que responde a tudo faria ele "existir").
        let _r = Resolvedor::usar(|_| None);
        let e = endereco_completo("nao-existe.invalid").unwrap_err().to_string();
        assert!(e.contains("não foi encontrado") || e.contains("não respondeu"), "{e}");
        assert!(
            nomes_resolvidos()
                .iter()
                .any(|(n, r)| n == "nao-existe.invalid"
                    && (r.contains("não foi encontrado") || r.contains("não respondeu"))),
            "a tela vê o erro"
        );
    }

    #[test]
    fn t002_nome_que_muda_de_ip() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        static VEZ: AtomicU8 = AtomicU8::new(0);
        VEZ.store(0, Ordering::SeqCst);
        let _r =
            Resolvedor::usar(|_| Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1 + VEZ.fetch_add(1, Ordering::SeqCst)))));
        let um = endereco_completo("caixa2.loja.local").unwrap();
        let dois = endereco_completo("caixa2.loja.local").unwrap();
        assert_eq!(um.ip().to_string(), "10.0.0.1");
        assert_eq!(dois.ip().to_string(), "10.0.0.2", "resolvido de novo a cada vez");
        assert!(nomes_resolvidos().iter().any(|(n, r)| n == "caixa2.loja.local" && r == "10.0.0.2"));
    }

    #[test]
    fn t002_nome_que_demora_tem_limite() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = Resolvedor::usar(|_| {
            std::thread::sleep(Duration::from_secs(5));
            Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, 9)))
        });
        let inicio = std::time::Instant::now();
        let e = endereco_completo("lento.loja.local").unwrap_err().to_string();
        let levou = inicio.elapsed();
        assert!(e.contains("não respondeu a tempo"), "{e}");
        assert!(levou < Duration::from_secs(3), "esperou {levou:?}");
    }

    fn ajustes_com(enderecos: &[&str]) -> Ajustes {
        Ajustes { enderecos: enderecos.iter().map(|e| e.to_string()).collect(), ..Ajustes::default() }
    }

    /// R1 M2: três nomes lentos são resolvidos ao mesmo tempo, e não um depois do outro.
    #[test]
    fn t002_r1_nomes_ao_mesmo_tempo() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = Resolvedor::usar(|nome| {
            std::thread::sleep(Duration::from_millis(900));
            Some(IpAddr::V4(Ipv4Addr::new(10, 1, 0, nome.len() as u8)))
        });
        let a = ajustes_com(&["um.loja.local", "dois.loja.local", "tres.loja.local:47820"]);
        let inicio = std::time::Instant::now();
        let r = digitados_completos(&a, &AtomicBool::new(false));
        let levou = inicio.elapsed();
        assert_eq!(r.len(), 3, "{r:?}");
        assert!(levou < Duration::from_millis(1800), "em série levaria 2,7 s; levou {levou:?}");
        assert!(r.iter().any(|e| e.ends_with(":47820")), "a porta digitada fica: {r:?}");
    }

    /// R1 M2: o prazo é total (2 s), e o pedido de parada é ouvido.
    #[test]
    fn t002_r1_prazo_total_e_parar() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = Resolvedor::usar(|_| {
            std::thread::sleep(Duration::from_secs(4));
            None
        });
        let a = ajustes_com(&["lento1.loja.local", "lento2.loja.local", "192.168.0.9"]);
        let inicio = std::time::Instant::now();
        let r = digitados_completos(&a, &AtomicBool::new(false));
        assert!(inicio.elapsed() < Duration::from_millis(2900), "prazo total, não por nome: {:?}", inicio.elapsed());
        assert_eq!(r, vec![format!("192.168.0.9:{}", crate::portatil::portas().0)], "o IP passa direto");
        // Pedido de parada: volta logo.
        let parar = std::sync::Arc::new(AtomicBool::new(false));
        let p2 = parar.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            p2.store(true, std::sync::atomic::Ordering::SeqCst);
        });
        let a = ajustes_com(&["lento3.loja.local"]);
        let inicio = std::time::Instant::now();
        let _ = digitados_completos(&a, &parar);
        assert!(inicio.elapsed() < Duration::from_millis(1000), "ouviu o parar: {:?}", inicio.elapsed());
        std::thread::sleep(Duration::from_millis(4200)); // as consultas presas terminam antes do próximo teste
    }

    /// R1 M3: o nome que falha fica com o último endereço bom (a troca continua pelo IP que funcionava).
    #[test]
    fn t002_r1_ultimo_endereco_bom() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        static VEZ: AtomicU8 = AtomicU8::new(0);
        VEZ.store(0, Ordering::SeqCst);
        let _r = Resolvedor::usar(|_| {
            if VEZ.fetch_add(1, Ordering::SeqCst) == 0 {
                Some(IpAddr::V4(Ipv4Addr::new(10, 2, 0, 7)))
            } else {
                None
            }
        });
        let a = ajustes_com(&["vpn.loja.local"]);
        let primeiro = digitados_completos(&a, &AtomicBool::new(false));
        let segundo = digitados_completos(&a, &AtomicBool::new(false));
        assert_eq!(primeiro, segundo, "o último endereço bom continua: {segundo:?}");
        assert!(segundo[0].starts_with("10.2.0.7:"), "{segundo:?}");
        let tela = nomes_resolvidos();
        assert!(
            tela.iter()
                .any(|(n, r)| n == "vpn.loja.local" && r.contains("último endereço bom") && r.contains("10.2.0.7")),
            "a tela diz o que houve: {tela:?}"
        );
    }

    /// R2 M3: o mesmo nome com duas portas: as duas saem, com o mesmo IP, e a tela não mostra erro.
    #[test]
    fn t002_r2_mesmo_nome_duas_portas() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = Resolvedor::usar(|_| Some(IpAddr::V4(Ipv4Addr::new(10, 3, 0, 4))));
        let a = ajustes_com(&["loja2.ddns.local", "loja2.ddns.local:47820"]);
        let r = digitados_completos(&a, &AtomicBool::new(false));
        let padrao = crate::portatil::portas().0;
        assert_eq!(r, vec![format!("10.3.0.4:{padrao}"), "10.3.0.4:47820".to_string()], "as duas portas");
        let tela = nomes_resolvidos();
        assert!(
            tela.iter().any(|(n, r)| n == "loja2.ddns.local" && r == "10.3.0.4"),
            "a tela mostra o IP, sem erro: {tela:?}"
        );
    }

    /// R1 B3: no máximo uma consulta presa por nome; R1 B2: o próprio computador é avisado.
    #[test]
    fn t002_r1_uma_consulta_por_nome_e_o_proprio() {
        let _t = UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        static CONSULTAS: AtomicU8 = AtomicU8::new(0);
        CONSULTAS.store(0, Ordering::SeqCst);
        let _r = Resolvedor::usar(|_| {
            CONSULTAS.fetch_add(1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(3000));
            None
        });
        let a = ajustes_com(&["preso.loja.local"]);
        let _ = digitados_completos(&a, &AtomicBool::new(false));
        let _ = digitados_completos(&a, &AtomicBool::new(false));
        assert_eq!(
            CONSULTAS.load(Ordering::SeqCst),
            1,
            "a segunda não abre outra consulta enquanto a primeira está presa"
        );
        std::thread::sleep(Duration::from_millis(1500));
        drop(_r);
        let _r = Resolvedor::usar(|_| Some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
        let a = ajustes_com(&["eu.loja.local"]);
        let _ = digitados_completos(&a, &AtomicBool::new(false));
        assert!(
            nomes_resolvidos().iter().any(|(n, r)| n == "eu.loja.local" && r.contains("este próprio computador")),
            "{:?}",
            nomes_resolvidos()
        );
    }
}
