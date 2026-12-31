//! 0.9.19 Beta, fase B (010, T008; desenho da fase B v6 §8, D13; revisões 18 e 21; doc 23 §4.2): a viagem do registro
//! de caixas pela troca de dados.
//!
//! - **O resumo do registro** ([`guardado::resumo_do_registro`]) vai em todo pedido (`resumoRegistro`, com o
//!   `registroVisto`: o último resumo deste outro caixa que foi aplicado inteiro) e em toda resposta do `puxar`.
//! - **O servidor só manda quando o dele é diferente dos dois** (`registroPendente`); quem pediu busca as páginas com
//!   o pedido `registro` (`copia`, `pagina`), cada uma numa conexão. Quando o do servidor é igual ao de quem pediu, quem
//!   pediu grava o `registroVisto` sem baixar nada (revisão 24, B1).
//! - **Uma cópia única** do registro em JSON fica na memória do servidor, presa ao resumo (o custo de montá-la não se
//!   repete a cada conexão nem a cada anúncio); dois bancos com o mesmo resumo têm os mesmos itens (e a assinatura
//!   Ed25519 é determinística), então a cópia vale para qualquer um. O resumo e os itens são lidos numa transação de
//!   leitura (revisão 24, B8).
//! - **As páginas** têm até [`PAGINA_MAXIMA`] bytes no fio (o envelope incluído); cada uma leva o resumo da cópia de
//!   onde saiu. Se a cópia mudou no meio, o servidor responde `mudou`, e quem pediu recomeça (até 3 vezes).
//! - **Os limites de uma passada** (doc 23 §4.2, V13-B7; revisão 24, A1): no máximo [`PAGINAS_MAXIMAS`] páginas, o
//!   mesmo total em todas, 32 MiB de itens e 20 mil **itens assinados** (não assinaturas; revisões 18 e 21). O item
//!   maior que o tamanho máximo da classe dele fica de fora na leitura. Para os eventos, a classe é o maior dos tipos
//!   (8.000, a saída; T014): o máximo de cada tipo é conferido depois, no `Evento::de_json`, e o evento acima dele fica
//!   de fora (parecer 44, B-1; desde a T023, parecer 112, B-1, sem ir à memória de recusas). A passada recusada não
//!   grava o `registroVisto`, e
//!   a mesma cópia daquele caixa não é pedida de novo por 10 minutos (V14-B4).
//! - **Quem pediu** lê cada item (o que não se lê, pelo formato ou pelo tamanho, só fica de fora; T023, parecer 112),
//!   confere tudo **antes** de reservar a gravação ([`guardado::sem_os_recusados_e_herdadas`], revisão 24, A2) e aplica o que
//!   sobrou com [`guardado::aplicar_com_relato`] numa transação; só então grava o `registroVisto` e o número de itens de
//!   conta desconhecida daquele caixa (o aviso de Início usa o maior; revisão 24, B2).

use std::collections::BTreeMap;
use std::time::Instant;

use super::*;
use crate::troca::protocolo4::contas::{Criacao, Evento};
use crate::troca::protocolo4::formato::{tamanho, Resumo};
use crate::troca::protocolo4::ingresso::{itens_maximos, LIMITE_DA_ENTRADA, TEXTO_ENTRADA_GRANDE};
use crate::troca::protocolo4::loja::LinhaRaiz;
use crate::troca::protocolo4::registro_plano::{Aprovacao, Livres, RetiradaLoja};
use crate::troca::protocolo4::{guardado, hex};

/// O tamanho máximo de uma página no fio (desenho §8: 4 MiB), o envelope incluído.
pub(super) const PAGINA_MAXIMA: usize = 4 * 1024 * 1024;
/// O espaço que a página reserva para o envelope (o protocolo, a cópia, os números).
const ENVELOPE: usize = 1024;
/// As páginas de uma passada (doc 23 §4.2, V13-B7).
pub(super) const PAGINAS_MAXIMAS: usize = 8;
/// Os bytes dos itens de uma passada (doc 23 §4.2, V13-B7: 32 MiB).
pub(super) const BYTES_MAXIMOS: usize = LIMITE_DA_ENTRADA;
/// Quantas vezes quem pede recomeça se a cópia mudar no meio (doc 23 §4.2: até 3; são 4 tentativas).
const RECOMECOS: usize = 3;
/// Depois de uma passada recusada, a mesma cópia daquele caixa não é pedida de novo por este tempo (V14-B4).
pub(super) const RECUO: Duration = Duration::from_secs(10 * 60);
/// O número de itens de conta desconhecida na última viagem de cada caixa (`<prefixo>:<caixa>`; o aviso de Início usa
/// o maior; 0 apaga). 010 (T020): mora no `protocolo4::guardado`, que a apaga, para o protocolo 4 não depender da troca.
pub use crate::troca::protocolo4::guardado::CHAVE_DESCONHECIDOS;
/// O texto quando a cópia do outro caixa muda a cada tentativa (a próxima troca tenta de novo).
pub const TEXTO_COPIA_INSTAVEL: &str =
    "O registro de caixas do outro computador mudou durante a troca; a próxima troca tenta de novo.";
/// O texto (do registro técnico) da passada acima dos limites.
pub const TEXTO_PASSADA_GRANDE: &str =
    "O registro de caixas do outro computador passou do tamanho permitido e não foi aplicado.";

pub(super) fn chave_visto(dispositivo: &str) -> String {
    format!("p4_registro_visto:{dispositivo}")
}

fn chave_desconhecidos(dispositivo: &str) -> String {
    format!("{CHAVE_DESCONHECIDOS}:{dispositivo}")
}

/// O rótulo de uma cópia (o resumo do registro em hexadecimal): 64 caracteres hexadecimais (revisão 24, B5).
pub(super) fn rotulo_valido(r: &str) -> bool {
    r.len() == 64 && r.bytes().all(|b| b.is_ascii_hexdigit())
}

/// O maior número de itens de conta desconhecida entre as últimas viagens de cada caixa (o aviso de Início).
pub fn desconhecidos(conn: &Connection) -> Resultado<i64> {
    let n: Option<i64> = conn.query_row(
        "SELECT MAX(CAST(valor AS INTEGER)) FROM config WHERE chave LIKE ?1",
        [format!("{CHAVE_DESCONHECIDOS}:%")],
        |l| l.get(0),
    )?;
    Ok(n.unwrap_or(0))
}

/// Itens `(tipo, json)` do registro: `c` criação, `e` evento, `a` aprovação, `x` retirada, `l` o item `livres` (T020).
pub(super) type Itens = Vec<(String, String)>;

/// O tamanho máximo do JSON de um item do tipo `tipo` (`None`: tipo desconhecido).
fn tamanho_maximo(tipo: &str) -> Option<usize> {
    match tipo {
        "c" => Some(tamanho::CRIACAO),
        "e" => Some(tamanho::EVENTO_MAIOR),
        "a" => Some(tamanho::APROVACAO),
        "x" => Some(tamanho::RETIRADA_BASE + tamanho::RETIRADA_POR_CHAVE * tamanho::RETIRADA_CHAVES_MAXIMAS),
        // 010 (T020, P3): o item `livres`.
        "l" => Some(tamanho::LIVRES),
        _ => None,
    }
}

/// A cópia do registro em páginas de itens.
struct Copia {
    resumo: Resumo,
    paginas: Vec<Itens>,
}

static COPIA: Mutex<Option<Arc<Copia>>> = Mutex::new(None);

/// A cópia do registro guardado agora (a da memória, se o resumo é o mesmo; senão, montada de novo). O resumo e os
/// itens são lidos numa transação de leitura (o mesmo momento do banco; revisão 24, B8).
fn copia_atual(conn: &Connection) -> Resultado<Arc<Copia>> {
    let leitura = if conn.is_autocommit() {
        Some(rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Deferred)?)
    } else {
        None
    };
    let resumo = guardado::resumo_do_registro(conn)?;
    if let Some(c) = COPIA.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if c.resumo == resumo {
            return Ok(c.clone());
        }
    }
    let (criacoes, eventos, _) = guardado::criacoes_e_eventos(conn)?;
    let mut itens: Itens = Vec::new();
    for c in &criacoes {
        itens.push(("c".into(), c.para_json()?));
    }
    for e in &eventos {
        itens.push(("e".into(), e.para_json()?));
    }
    for a in &guardado::aprovacoes(conn)? {
        itens.push(("a".into(), a.para_json()?));
    }
    for x in &guardado::retiradas(conn)? {
        itens.push(("x".into(), x.para_json()?));
    }
    // T020 (P3): o item `livres` guardado (um só, o escolhido).
    for l in &guardado::livres_guardados(conn)? {
        itens.push(("l".into(), l.para_json()?));
    }
    drop(leitura);
    let c = Arc::new(Copia { resumo, paginas: paginar(itens, PAGINA_MAXIMA - ENVELOPE) });
    *COPIA.lock().unwrap_or_else(|e| e.into_inner()) = Some(c.clone());
    Ok(c)
}

/// Divide os itens em páginas cujo JSON (`[["t","…"],…]`, com as aspas escapadas) tem até `maximo` bytes. Um item
/// maior que o máximo fica sozinho numa página (não acontece: cada item tem o seu tamanho máximo, de poucos KB). Sem
/// itens, uma página vazia.
pub(super) fn paginar(itens: Itens, maximo: usize) -> Vec<Itens> {
    // Os colchetes da página.
    const VAZIA: usize = 2;
    let mut paginas = vec![Vec::new()];
    let mut tamanho = VAZIA;
    for item in itens {
        // `["t","…"]`: o tipo e o texto escapados, os colchetes e a vírgula entre eles; mais a vírgula antes do item,
        // se ele não é o primeiro da página.
        let n = serde_json::to_string(&item.0).map_or(0, |t| t.len())
            + serde_json::to_string(&item.1).map_or(item.1.len() * 6, |t| t.len())
            + 3;
        let virgula = usize::from(!paginas.last().is_some_and(Vec::is_empty));
        if tamanho + virgula + n > maximo && virgula == 1 {
            paginas.push(Vec::new());
            tamanho = VAZIA;
        }
        tamanho += usize::from(!paginas.last().is_some_and(Vec::is_empty)) + n;
        paginas.last_mut().expect("há uma página").push(item);
    }
    paginas
}

/// Servidor: os campos da viagem na resposta do `puxar` (numa loja da Beta).
pub(super) fn campos_da_resposta(conn: &Connection, pedido: &Value, resposta: &mut Value) -> Resultado<()> {
    if guardado::raiz(conn)?.is_none() {
        return Ok(());
    }
    let meu = hex(&guardado::resumo_do_registro(conn)?);
    let pendente = pedido["resumoRegistro"].as_str() != Some(meu.as_str())
        && pedido["registroVisto"].as_str() != Some(meu.as_str());
    resposta["resumoRegistro"] = json!(meu);
    resposta["registroPendente"] = json!(pendente);
    super::retiradas::informar(conn, resposta)?;
    Ok(())
}

/// Servidor: uma página da cópia pedida, ou `mudou` (com o resumo da cópia de agora).
pub(super) fn responder_pagina(conn: &Connection, pedido: &Value) -> Resultado<Value> {
    let c = copia_atual(conn)?;
    let atual = hex(&c.resumo);
    if pedido["copia"].as_str() != Some(atual.as_str()) {
        return Ok(json!({ "protocolo": PROTOCOLO, "mudou": true, "copia": atual }));
    }
    let n = pedido["pagina"].as_u64().unwrap_or(u64::MAX) as usize;
    let Some(pagina) = c.paginas.get(n) else {
        return Err(Erro::validacao("página do registro inexistente"));
    };
    Ok(json!({ "protocolo": PROTOCOLO, "copia": atual, "pagina": n, "paginas": c.paginas.len(), "itens": pagina }))
}

/// Quem pede: os campos da viagem no pedido do `puxar` (numa loja da Beta).
pub(super) fn campos_do_pedido(conn: &Connection, dono: &str, pedido: &mut Value) -> Resultado<()> {
    if guardado::raiz(conn)?.is_none() {
        return Ok(());
    }
    pedido["resumoRegistro"] = json!(hex(&guardado::resumo_do_registro(conn)?));
    super::retiradas::informar(conn, pedido)?;
    if !dono.is_empty() {
        if let Some(v) = config::ler(conn, &chave_visto(dono))?.filter(|v| rotulo_valido(v)) {
            pedido["registroVisto"] = json!(v);
        }
    }
    Ok(())
}

/// Quem pede (revisão 24, B1; doc 23 §4.2): o resumo do registro do caixa `dono` é igual ao daqui. Então nada dele
/// falta aqui: grava o `registroVisto` (sem baixar nada) e zera os desconhecidos daquele caixa.
pub(super) fn anotar_em_dia(conn: &Connection, dono: &str, pedido: &Value, resposta: &Value) -> Resultado<()> {
    let Some(dele) = resposta["resumoRegistro"].as_str() else { return Ok(()) };
    if dono.is_empty() || !rotulo_valido(dele) || pedido["resumoRegistro"].as_str() != Some(dele) {
        return Ok(());
    }
    if config::ler(conn, &chave_visto(dono))?.as_deref() != Some(dele) {
        config::gravar(conn, &chave_visto(dono), dele)?;
    }
    if config::ler(conn, &chave_desconhecidos(dono))?.is_some_and(|v| v != "0") {
        config::gravar(conn, &chave_desconhecidos(dono), "0")?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// O recuo depois de uma passada recusada (V14-B4).
// ---------------------------------------------------------------------------

/// A última passada recusada de cada caixa: a cópia e quando.
static RECUSADAS: Mutex<BTreeMap<String, (String, Instant)>> = Mutex::new(BTreeMap::new());

/// A cópia `copia` do caixa `dono` pode ser pedida agora? Não, nos 10 minutos depois de ela ser recusada.
pub(super) fn pode_pedir(dono: &str, copia: &str, agora: Instant) -> bool {
    match RECUSADAS.lock().unwrap_or_else(|e| e.into_inner()).get(dono) {
        Some((c, quando)) => c != copia || agora.saturating_duration_since(*quando) >= RECUO,
        None => true,
    }
}

/// A passada da cópia `copia` do caixa `dono` foi recusada (pelos limites ou pela ordem das páginas).
pub(super) fn anotar_recusada(dono: &str, copia: &str, agora: Instant) {
    RECUSADAS.lock().unwrap_or_else(|e| e.into_inner()).insert(dono.to_string(), (copia.to_string(), agora));
}

// ---------------------------------------------------------------------------
// Quem pede: a busca e a aplicação.
// ---------------------------------------------------------------------------

/// Quem pede: busca as páginas da cópia `copia` do caixa `dono` e aplica tudo (numa transação). Devolve quantos itens
/// ficaram de fora por serem de conta desconhecida. A cópia recusada há menos de 10 minutos não é pedida (devolve 0).
#[allow(clippy::too_many_arguments)]
pub(super) fn buscar_e_aplicar(
    conn: &mut Connection,
    a: &Ajustes,
    rota: &Rota<'_>,
    ctx: &p4::ContextoP4,
    dono: &str,
    porta_local: u16,
    parar: Option<&AtomicBool>,
    copia: &str,
    retirada: bool,
) -> Resultado<usize> {
    // A página `n` da cópia `copia`, pela rede: uma conexão por página. O erro ao abrir ou ao mandar é da rede (não
    // conta como recusa); ao receber, só o de rede (a conexão que não terminou, o prazo, a parada) não conta.
    // Revisão 31, B-23: sem o arquivo do banco, não há o que abrir a cada página (antes, abria um banco vazio).
    let Some(caminho) = conn.path().filter(|p| !p.is_empty()).map(std::path::PathBuf::from) else {
        return Err(Erro::validacao("o banco deste computador não está num arquivo"));
    };
    let pedir = |n: usize, copia: &str, prazo: Duration| -> Result<Value, (Erro, bool)> {
        let c = abrir_conexao(&caminho).map_err(|e| (e, false))?;
        let (mut fio, _) = rota.abrir(&c, Some(ctx), dono, parar).map_err(|e| (e, false))?;
        // Revisão 24, B6: com a porta, como no `puxar` (o servidor registra o caminho deste caixa).
        let mut pedido = json!({ "tipo": "registro", "protocolo": PROTOCOLO, "dispositivo": a.dispositivo,
                                 "nome": a.nome, "porta": porta_local, "copia": copia, "pagina": n });
        if let Some(r) = crate::loja::resumo_da_raiz(&c).map_err(|e| (e, false))? {
            pedido["raiz"] = json!(r);
        }
        fio.enviar(&pedido).map_err(|e| (e, false))?;
        fio.receber(PAGINA_MAXIMA, prazo, parar).map_err(|e| {
            let recusa = !erro_de_rede(&e);
            (e, recusa)
        })
    };
    buscar_com_prioridade(conn, dono, copia, pedir, Instant::now(), retirada)
}

/// O erro é da rede (a conexão que não terminou, o prazo, a parada do programa), e não do que o outro caixa mandou?
pub(super) fn erro_de_rede(e: &Erro) -> bool {
    use crate::troca::protocolo4::canal::{TEXTO_CONEXAO_NAO_TERMINOU, TEXTO_TROCA_PAROU};
    let t = e.to_string();
    t == TEXTO_CONEXAO_NAO_TERMINOU || t == TEXTO_TROCA_PAROU
}

/// O prazo de uma passada inteira (revisão 27, B-1): um outro caixa lento no limite de cada página não segura a troca
/// por muito tempo (8 páginas de até 60 s).
pub(super) const PRAZO_DA_PASSADA: Duration = Duration::from_secs(5 * 60);
/// O texto (do registro técnico) quando a loja deste computador mudou durante a busca (revisão 27, B-9).
pub const TEXTO_LOJA_MUDOU: &str =
    "A loja deste computador mudou durante a troca; o registro de caixas que chegou não foi aplicado.";
/// O texto (do registro técnico) da passada que passou do prazo.
pub const TEXTO_PASSADA_LENTA: &str =
    "O registro de caixas do outro computador demorou demais para chegar e não foi aplicado.";

/// O mesmo que [`buscar_e_aplicar`], com o pedido de cada página recebido de fora (`pedir(n, copia, prazo)`: a
/// resposta, ou o erro e se ele conta como recusa). Assim a passada inteira é testada sem rede (revisão 27, B-2).
#[cfg(test)]
pub(super) fn buscar_e_aplicar_com<F>(
    conn: &mut Connection,
    dono: &str,
    copia: &str,
    pedir: F,
    inicio: Instant,
) -> Resultado<usize>
where
    F: FnMut(usize, &str, Duration) -> Result<Value, (Erro, bool)>,
{
    buscar_com_prioridade(conn, dono, copia, pedir, inicio, false)
}

pub(super) fn buscar_com_prioridade<F>(
    conn: &mut Connection,
    dono: &str,
    copia: &str,
    mut pedir: F,
    inicio: Instant,
    retirada: bool,
) -> Resultado<usize>
where
    F: FnMut(usize, &str, Duration) -> Result<Value, (Erro, bool)>,
{
    let Some(raiz) = guardado::raiz(conn)? else { return Ok(0) };
    if !rotulo_valido(copia) {
        return Err(Erro::validacao("o rótulo do registro de caixas do outro computador não confere"));
    }
    if !retirada && !pode_pedir(dono, copia, Instant::now()) {
        return Ok(0);
    }
    let mut copia = copia.to_string();
    for _ in 0..=RECOMECOS {
        let Some(itens) = buscar_paginas(dono, &mut copia, &mut pedir, inicio)? else {
            continue;
        };
        return aplicar_itens(conn, &raiz, &itens, dono, &copia);
    }
    Err(Erro::validacao(TEXTO_COPIA_INSTAVEL))
}

// Só nos testes: quantas assinaturas a última aplicação desta thread conferiu com a gravação reservada.
#[cfg(test)]
thread_local!(pub(super) static CONFERIDAS_NA_GRAVACAO: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });

#[cfg(test)]
pub(super) type EntreFases = Box<dyn FnOnce(&mut Connection)>;
#[cfg(test)]
thread_local!(pub(super) static ENTRE_FASES: std::cell::Cell<Option<EntreFases>> = const { std::cell::Cell::new(None) });

/// Quem pede: lê os `itens` da cópia `copia` do caixa `dono`, confere tudo antes de reservar a gravação
/// ([`guardado::sem_os_recusados_e_herdadas`], numa transação só de leitura que não segura as vendas) e aplica o
/// que sobrou numa transação (os tetos e as conferências do [`guardado::aplicar_com_relato`]); só então grava o
/// `registroVisto` e o número de itens de conta desconhecida daquele caixa. Devolve esse número. Acima do limite de
/// itens assinados, nada é gravado.
pub(super) fn aplicar_itens(
    conn: &mut Connection,
    raiz: &LinhaRaiz,
    itens: &[(String, String)],
    dono: &str,
    copia: &str,
) -> Resultado<usize> {
    if itens.len() > itens_maximos() {
        return Err(Erro::validacao(TEXTO_ENTRADA_GRANDE));
    }
    let (mut criacoes, mut eventos, mut aprovacoes, mut retiradas) = (vec![], vec![], vec![], vec![]);
    let mut livres = vec![];
    for (tipo, json) in itens {
        // T023 (parecer 112, B-1): o item ilegível (formato, tamanho ou tipo) só fica fora (o `de_json` devolve `None`, e
        // o `extend` não põe nada); **não** vai à memória de recusas. Ninguém consulta a marca dele (a leitura recusa de
        // novo, e barato), e milhares de itens de lixo expulsariam da memória as recusas úteis.
        match tipo.as_str() {
            "c" => criacoes.extend(Criacao::de_json(json)),
            "e" => eventos.extend(Evento::de_json(json)),
            "a" => aprovacoes.extend(Aprovacao::de_json(json)),
            "x" => retiradas.extend(RetiradaLoja::de_json(json)),
            "l" => livres.extend(Livres::de_json(json)),
            _ => {}
        }
    }
    // Fora da reserva, cada livres conhecido passa pelas assinaturas da loja e da conta.
    // A gravação confirma a vinculação da chave à conta válida. Se uma conta até então
    // desconhecida apareceu no intervalo, a troca recomeça em outra passada.
    // T015 (P4; M-9): a fase 1 entrega à fase 2 as passagens recusadas pelo conteúdo, que a gravação herda.
    let (((criacoes, eventos, aprovacoes, retiradas), herdadas), livres) = {
        let leitura = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
        let r = guardado::sem_os_recusados_e_herdadas(&leitura, raiz, &criacoes, &eventos, &aprovacoes, &retiradas)?;
        let livres = guardado::LivresDaViagem::preparar(&leitura, raiz, &criacoes, livres)?;
        leitura.rollback()?;
        (r, livres)
    };
    #[cfg(test)]
    if let Some(entre_fases) = ENTRE_FASES.take() {
        entre_fases(conn);
    }
    let tx = conn.transaction()?;
    // Revisão 27, B-9: a linha-raiz lida antes da busca ainda é a deste computador (uma desistência da junção no meio
    // da busca a tira); senão, nada é gravado.
    if guardado::raiz(&tx)?.as_ref() != Some(raiz) {
        return Err(Erro::validacao(TEXTO_LOJA_MUDOU));
    }
    #[cfg(test)]
    let antes = crate::troca::protocolo4::formato::conferencias();
    let (estado, reg, desconhecidos) =
        guardado::aplicar_com_relato_herdando(&tx, raiz, &criacoes, &eventos, &aprovacoes, &retiradas, &herdadas)?;
    // T020 (P3; desenho A §10.3, B-19): o item `livres`, pelo estado já gravado; o de conta desconhecida entra no número
    // do aviso, como a aprovação e a retirada.
    let desconhecidos = desconhecidos + livres.aplicar(&tx, raiz, &estado)?;
    #[cfg(test)]
    CONFERIDAS_NA_GRAVACAO.with(|c| c.set(crate::troca::protocolo4::formato::conferencias() - antes));
    config::gravar(&tx, &chave_visto(dono), copia)?;
    // Revisão 31, B-22: se esta viagem trouxe a retirada do próprio caixa `dono`, o número dele não é regravado (ele
    // não viaja mais, e o aviso ficaria aceso sem saída).
    let (autorizadas, retiradas_do_dono) = reg.chaves_do_dispositivo(dono);
    if autorizadas.is_empty() && !retiradas_do_dono.is_empty() {
        tx.execute("DELETE FROM config WHERE chave = ?1", [chave_desconhecidos(dono)])?;
    } else {
        config::gravar(&tx, &chave_desconhecidos(dono), &desconhecidos.to_string())?;
    }
    tx.commit()?;
    Ok(desconhecidos)
}

/// Quem pede: as páginas de uma passada, juntas com os limites do doc 23 §4.2 (V13-B7; revisão 24, A1).
#[derive(Default)]
pub(super) struct Passada {
    pub(super) itens: Itens,
    /// O total de páginas que a primeira página disse (as outras têm de dizer o mesmo).
    total: Option<usize>,
    bytes: usize,
    /// Os itens que ficaram de fora na leitura (maiores que o tamanho máximo da classe, ou de classe desconhecida; o
    /// máximo de cada tipo de evento é conferido depois, no `Evento::de_json`).
    pub(super) fora: usize,
}

impl Passada {
    /// Junta a página `n`, que diz que a cópia tem `total` páginas. Devolve se a passada terminou. Erro: mais de 8
    /// páginas, um total diferente do da primeira, mais de 32 MiB de itens ou mais de 20 mil itens.
    pub(super) fn juntar(&mut self, n: usize, total: usize, pagina: Itens) -> Resultado<bool> {
        if total == 0 || total > PAGINAS_MAXIMAS {
            return Err(Erro::validacao(TEXTO_PASSADA_GRANDE));
        }
        if *self.total.get_or_insert(total) != total {
            return Err(Erro::validacao("o número de páginas do registro de caixas mudou no meio da troca"));
        }
        for (tipo, json) in pagina {
            if tamanho_maximo(&tipo).is_none_or(|m| json.len() > m) {
                self.fora += 1;
                continue;
            }
            self.bytes += tipo.len() + json.len();
            if self.bytes > BYTES_MAXIMOS {
                return Err(Erro::validacao(TEXTO_PASSADA_GRANDE));
            }
            self.itens.push((tipo, json));
            if self.itens.len() > itens_maximos() {
                return Err(Erro::validacao(TEXTO_ENTRADA_GRANDE));
            }
        }
        Ok(n + 1 >= total)
    }
}

/// As páginas da cópia `copia` (todas, em ordem). `None` se a cópia mudou (e `copia` passa a ser a nova). A passada
/// recusada (pelos limites, pela ordem das páginas, pelo que o outro caixa mandou ou pelo prazo da passada) é anotada
/// para o recuo; a falha de rede não.
fn buscar_paginas<F>(dono: &str, copia: &mut String, pedir: &mut F, inicio: Instant) -> Resultado<Option<Itens>>
where
    F: FnMut(usize, &str, Duration) -> Result<Value, (Erro, bool)>,
{
    let mut passada = Passada::default();
    let mut n = 0usize;
    loop {
        let resta = PRAZO_DA_PASSADA.saturating_sub(inicio.elapsed());
        if resta.is_zero() {
            anotar_recusada(dono, copia, Instant::now());
            return Err(Erro::validacao(TEXTO_PASSADA_LENTA));
        }
        let r = match pedir(n, copia, resta.min(Duration::from_secs(60))) {
            Ok(r) => r,
            Err((e, recusa)) => {
                if recusa {
                    anotar_recusada(dono, copia, Instant::now());
                }
                return Err(e);
            }
        };
        let lida = ler_pagina(&r, copia, n).and_then(|p| match p {
            None => Ok(None),
            Some((total, pagina)) => passada.juntar(n, total, pagina).map(Some),
        });
        match lida {
            Ok(None) => return Ok(None),
            Ok(Some(true)) => {
                if passada.fora > 0 {
                    crate::registro::anotar(&format!(
                        "troca de dados: registro de caixas: {} item(ns) acima do tamanho ficaram de fora",
                        passada.fora
                    ));
                }
                return Ok(Some(passada.itens));
            }
            Ok(Some(false)) => n += 1,
            Err(e) => {
                anotar_recusada(dono, copia, Instant::now());
                return Err(e);
            }
        }
    }
}

/// Quem pede: confere a resposta `r` ao pedido da página `n` da cópia `copia`. `None` se a cópia mudou (e `copia`
/// passa a ser a nova); senão, o total de páginas e os itens desta (o par que não é de dois textos fica de fora).
pub(super) fn ler_pagina(r: &Value, copia: &mut String, n: usize) -> Resultado<Option<(usize, Itens)>> {
    if r["mudou"] == true {
        let nova = r["copia"].as_str().unwrap_or_default();
        if !rotulo_valido(nova) {
            return Err(Erro::validacao("o rótulo do registro de caixas do outro computador não confere"));
        }
        *copia = nova.to_string();
        return Ok(None);
    }
    if r["copia"].as_str() != Some(copia.as_str()) || r["pagina"].as_u64() != Some(n as u64) {
        return Err(Erro::validacao("página do registro fora de ordem"));
    }
    let total = r["paginas"].as_u64().map_or(0, |t| usize::try_from(t).unwrap_or(usize::MAX));
    let itens = r["itens"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|par| Some((par[0].as_str()?.to_string(), par[1].as_str()?.to_string())))
        .collect();
    Ok(Some((total, itens)))
}
