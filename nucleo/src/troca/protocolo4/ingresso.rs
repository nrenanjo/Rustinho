//! 0.9.19 Beta, fase B (010, T006a; desenho v6 §6, E7, F10, G11, H11, I1, I13): o convite e o ingresso numa loja da
//! Beta.
//!
//! - **O convite** ([`gerar_convite`]): o gerente digita a senha (a [`AcaoDeGerente`]). A loja e a conta dele assinam a
//!   [`Autorizacao`] para **este** computador atender o pedido do código conferido, por 10 minutos. A autorização fica
//!   só no `p4_convite`; ela não entra na corrente, e o convite cancelado não deixa buraco (V9-A2). O teto de 32
//!   computadores por conta é conferido já aqui (G11).
//! - **Quem atende** ([`atender`]): numa transação `IMMEDIATE` (H11, I13), confere o convite e a autorização, o teto de
//!   32 da conta da autorização (F10) e a regra "um dispositivo, uma chave autorizada" (F-05, I1). Depois assina a (b)
//!   com a chave deste computador e grava. A resposta leva o registro inteiro ([`registro_da_entrada`]).
//! - **Quem entra** ([`aplicar_entrada`]): a linha-raiz é fixada e o registro é aplicado (só o que vale fica). Quem
//!   chama confere `autorizada(eu)` na mesma transação, e desfaz tudo se não ficar.
//! - **Os limites da entrada (E7):** 32 MiB ([`LIMITE_DA_ENTRADA`]) e 20 mil itens assinados ([`ITENS_MAXIMOS`]).

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::acao::AcaoDeGerente;
use super::aprovados::Pedido;
use super::cofre::{self, ConviteGerado};
use super::contas::{Criacao, EstadoDasContas, Evento};
use super::guardado::{self, Fixacao};
use super::loja::LinhaRaiz;
use super::registro_plano::{
    dispositivo_valido, nome_valido, Aprovacao, AprovacaoAtendente, Autorizacao, Confere, Livres, RegistroPlano,
    RetiradaLoja,
};
use super::{hex, Chave, Identidade};
use crate::erro::{Erro, Resultado};

/// O teto de computadores aprovados por uma conta (chaves distintas; §3.4).
pub const TETO_POR_CONTA: usize = 32;
/// O tamanho máximo da resposta do ingresso (E7).
pub const LIMITE_DA_ENTRADA: usize = 32 * 1024 * 1024;
/// O máximo de itens assinados que a entrada confere (E7): criações, eventos, aprovações e retiradas.
pub const ITENS_MAXIMOS: usize = 20_000;
#[cfg(test)]
thread_local!(pub(crate) static ITENS_MAXIMOS_DE_TESTE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) });
#[cfg(test)]
thread_local!(static BYTES_MAXIMOS_DE_TESTE: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) });

/// O limite de itens; só os testes o baixam (para provar que a resposta grande demais não grava nada).
pub(crate) fn itens_maximos() -> usize {
    #[cfg(test)]
    if let Some(n) = ITENS_MAXIMOS_DE_TESTE.with(|c| c.get()) {
        return n;
    }
    ITENS_MAXIMOS
}

/// O tamanho máximo do JSON da linha-raiz na entrada.
const LINHA_RAIZ_MAXIMA: usize = 4096;

/// Texto para a tela: o teto de 32, ao gerar o convite (G11).
pub const TEXTO_TETO_AO_GERAR: &str =
    "Você já aprovou 32 computadores, o máximo de cada gerente. Para aprovar mais um, peça a outro gerente da loja \
     que gere o convite, com a senha dele. Se a loja tem um gerente só, fale com o suporte do Rustinho.";
/// Texto para a tela: o teto de 32, ao atender (F10).
pub const TEXTO_TETO_AO_ATENDER: &str = "O gerente que fez este convite já aprovou 32 computadores. Peça a outro \
     gerente um convite novo.";
/// Texto para a tela (F-05, I1): o mesmo computador ainda está aprovado com a identidade antiga (o fantasma).
pub const TEXTO_FANTASMA: &str = "Este computador ainda aparece na loja com a identidade antiga. Antes de aprovar de \
     novo, retire o computador antigo na lista de caixas (ele aparece com o mesmo nome).";
/// Texto para a tela (B-3 da revisão 18): a identidade do computador novo já foi retirada desta loja.
pub const TEXTO_CHAVE_RETIRADA: &str = "Este computador foi retirado da loja com a identidade que ele tem agora. Gere \
     uma identidade nova nele (Configurações › Simultaneidade › Caixas) e peça um convite novo.";
/// Texto para a tela: quem atende não está autorizado.
pub const TEXTO_ATENDENTE_NAO_AUTORIZADO: &str = "Este caixa não está autorizado a aprovar outros caixas nesta loja.";
/// Texto para a tela: o convite não tem a autorização da loja, ou ela não confere.
pub const TEXTO_AUTORIZACAO_NAO_CONFERE: &str =
    "A autorização deste convite não confere. Peça ao gerente um convite novo.";
/// Texto para a tela: a resposta do ingresso é grande demais (E7).
pub const TEXTO_ENTRADA_GRANDE: &str = "Os dados da loja que chegaram são maiores do que o permitido. Nada foi \
     gravado. Chame o suporte.";
/// Texto para a tela: a linha-raiz que chegou não se lê.
pub const TEXTO_LINHA_RAIZ_ILEGIVEL: &str = "A identidade da loja que chegou não confere. Nada foi gravado.";
/// Texto para a tela: este computador já guarda outra loja.
pub const TEXTO_OUTRA_LOJA: &str = "Este computador já guarda a identidade de outra loja. Para entrar nesta, volte \
     na tela de boas-vindas e escolha \"voltar\" antes de usar o convite.";
/// Texto para a tela: a linha-raiz que chegou tem a chave desta loja e outro conteúdo.
pub const TEXTO_LINHA_RAIZ_DIFERENTE: &str = "A identidade da loja que chegou é diferente da que este computador \
     guarda. Nada foi gravado. Chame o suporte.";

// ---------------------------------------------------------------------------
// O convite.
// ---------------------------------------------------------------------------

/// Gera o convite numa loja da Beta. `atendente` é a chave deste computador (a identidade dele), que vai atender o
/// pedido; a ação de gerente assina a autorização. Recusa com este computador não autorizado e com o teto de 32 da
/// conta que age.
#[allow(clippy::too_many_arguments)]
pub fn gerar_convite(
    conn: &Connection,
    acao: &AcaoDeGerente,
    atendente: &Chave,
    codigo_pedido: &str,
    nome_caixa: &str,
    gerente: &str,
    endereco: &str,
) -> Resultado<ConviteGerado> {
    if gerente.trim().is_empty() {
        return Err(Erro::validacao("Só o gerente pode gerar convite para caixa novo."));
    }
    let raiz = &acao.raiz;
    let (cod, nome) = cofre::conferir_pedido_do_convite(codigo_pedido, nome_caixa)?;
    if !nome_valido(&nome) {
        return Err(Erro::campo("nome", "Use um nome mais curto para o caixa."));
    }
    let (_, reg) = guardado::registro(conn, raiz)?;
    if !reg.autorizada(atendente) {
        return Err(Erro::validacao(TEXTO_ATENDENTE_NAO_AUTORIZADO));
    }
    if reg.aprovadas_por(&acao.conta).len() >= TETO_POR_CONTA {
        return Err(Erro::validacao(TEXTO_TETO_AO_GERAR));
    }
    // Revisão 24, B10: e as 2.048 da loja.
    if reg.loja_sem_lugar_para(None, &acao.conta) {
        return Err(Erro::validacao(super::registro_plano::TEXTO_LIMITE_DE_APROVACOES));
    }
    let (agora, expira) = cofre::prazo_de_convite_novo(conn)?;
    let autorizacao = Autorizacao::assinar(
        &acao.par_loja()?,
        &acao.par_conta()?,
        acao.conta,
        &raiz.loja_id,
        &cod,
        &nome,
        &expira,
        *atendente,
    );
    let json = serde_json::to_string(&autorizacao).map_err(|e| Erro::Interno(format!("autorização: {e}")))?;
    let (id, segredo) = cofre::gravar_convite(conn, &raiz.loja_id, &cod, &nome, gerente, &agora, &expira, Some(&json))?;
    let payload_qr =
        format!("RUST4|{segredo}|{}|{}|{}|{}", raiz.loja_id, hex(&raiz.chave_loja), hex(atendente), endereco.trim());
    Ok(ConviteGerado { id, segredo, codigo_pedido: cod, nome_caixa: nome, expira_em: expira, payload_qr })
}

// ---------------------------------------------------------------------------
// Quem atende.
// ---------------------------------------------------------------------------

/// Roda `f` numa transação `IMMEDIATE` (a trava de escrita do banco desde o começo: dois ingressos ao mesmo tempo
/// conferem o teto um depois do outro, H11). Dentro de uma transação de quem chama, num ponto de retorno.
fn na_transacao_imediata<T>(conn: &Connection, f: impl FnOnce() -> Resultado<T>) -> Resultado<T> {
    if conn.is_autocommit() {
        let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Immediate)?;
        let v = f()?;
        tx.commit()?;
        return Ok(v);
    }
    conn.execute_batch("SAVEPOINT beta_atender")?;
    match f() {
        Ok(v) => {
            conn.execute_batch("RELEASE beta_atender")?;
            Ok(v)
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO beta_atender; RELEASE beta_atender");
            Err(e)
        }
    }
}

/// Atende o pedido de entrada do convite `convite_id` (já casado com a prova do canal): numa transação `IMMEDIATE`,
/// confere o convite e a autorização, o teto e o F-05, assina a (b) com a chave deste computador (`atendente`) e grava.
/// Repetir depois de uma queda (o mesmo computador, o convite já usado por ele) não grava nada de novo.
///
/// B-3 da revisão 18: devolve o registro da entrada, montado e conferido (o tamanho, os 20 mil itens) **dentro** da
/// mesma transação: se ele não puder ir, nada fica gravado, e o convite não é gasto.
pub fn atender(
    conn: &Connection,
    raiz: &LinhaRaiz,
    atendente: &Identidade,
    convite_id: &str,
    pedido: &Pedido,
    agora: &str,
) -> Resultado<RegistroDaEntrada> {
    if !pedido.confere() || !dispositivo_valido(&pedido.dispositivo) {
        return Err(Erro::validacao("O pedido do caixa novo não confere."));
    }
    na_transacao_imediata(conn, || {
        atender_na_trava(conn, raiz, atendente, convite_id, pedido, agora)?;
        let r = registro_da_entrada(conn, raiz)?;
        r.conferir_tamanho_da_resposta()?;
        Ok(r)
    })
}

struct LinhaDoConvite {
    loja_id: String,
    codigo_pedido: String,
    nome_caixa: String,
    gerente: String,
    expira_em: String,
    usado_em: Option<String>,
    chave_aprovada: Option<String>,
    autorizacao: Option<String>,
}

fn atender_na_trava(
    conn: &Connection,
    raiz: &LinhaRaiz,
    atendente: &Identidade,
    convite_id: &str,
    pedido: &Pedido,
    agora: &str,
) -> Resultado<()> {
    let linha = conn
        .query_row(
            "SELECT loja_id, codigo_pedido, nome_caixa, gerente, expira_em, usado_em, chave_aprovada, autorizacao
               FROM p4_convite WHERE id = ?1",
            [convite_id],
            |l| {
                Ok(LinhaDoConvite {
                    loja_id: l.get(0)?,
                    codigo_pedido: l.get(1)?,
                    nome_caixa: l.get(2)?,
                    gerente: l.get(3)?,
                    expira_em: l.get(4)?,
                    usado_em: l.get(5)?,
                    chave_aprovada: l.get(6)?,
                    autorizacao: l.get(7)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Erro::validacao("Convite inválido ou não encontrado."))?;
    if linha.loja_id != raiz.loja_id {
        return Err(Erro::validacao("Este convite é de outra loja."));
    }
    if linha.expira_em.as_str() <= agora {
        return Err(Erro::validacao("Este convite venceu. Peça ao gerente para gerar um novo convite."));
    }
    if pedido.codigo_beta() != linha.codigo_pedido {
        return Err(Erro::validacao("O código deste caixa não confere com o código que o gerente aprovou no convite."));
    }
    let autorizacao: Autorizacao = linha
        .autorizacao
        .as_deref()
        .filter(|j| j.len() <= super::formato::tamanho::APROVACAO)
        .and_then(|j| serde_json::from_str(j).ok())
        .ok_or_else(|| Erro::validacao(TEXTO_AUTORIZACAO_NAO_CONFERE))?;
    let (contas, reg) = guardado::registro(conn, raiz)?;
    let eu = atendente.publica();
    // Só quem atende confere a hora da autorização (§3.4).
    if autorizacao.confere(raiz, &contas) != Confere::Sim
        || autorizacao.chave_atendente != eu
        || autorizacao.codigo_pedido != linha.codigo_pedido
        || autorizacao.nome != linha.nome_caixa
        || autorizacao.valida_ate.as_str() <= agora
    {
        return Err(Erro::validacao(TEXTO_AUTORIZACAO_NAO_CONFERE));
    }
    if !reg.autorizada(&eu) {
        return Err(Erro::validacao(TEXTO_ATENDENTE_NAO_AUTORIZADO));
    }
    let chave_hex = hex(&pedido.chave);
    if linha.usado_em.is_some() {
        // A retomada (a queda logo depois da aprovação): o mesmo computador, ainda autorizado.
        if linha.chave_aprovada.as_deref() == Some(chave_hex.as_str()) {
            if !reg.autorizada(&pedido.chave) {
                return Err(Erro::validacao(
                    "Este caixa não está mais autorizado nesta loja. Peça ao gerente para aprovar novamente.",
                ));
            }
            return Ok(());
        }
        return Err(Erro::validacao("Este convite já foi usado ou cancelado. Peça um novo convite ao gerente."));
    }
    // B-3 da revisão 18: a chave que esta loja já retirou não volta (a retirada vale para sempre para ela): recusa cedo,
    // sem gastar o convite nem a vaga.
    // N-8 da revisão 21: também a chave ainda desconhecida aqui, mas listada numa retirada guardada que confere (ela
    // chegaria retirada).
    let retirada_guardada = guardado::retiradas(conn)?
        .iter()
        .any(|x| x.chaves.contains(&pedido.chave) && x.confere(raiz, &contas) == Confere::Sim);
    if (reg.conhecidas.contains(&pedido.chave) && !reg.autorizada(&pedido.chave)) || retirada_guardada {
        return Err(Erro::validacao(TEXTO_CHAVE_RETIRADA));
    }
    // F-05 (I1): um dispositivo, uma chave autorizada.
    let fantasma = reg
        .aprovacoes
        .values()
        .any(|a| a.dispositivo() == pedido.dispositivo && a.chave() != pedido.chave && reg.autorizada(&a.chave()));
    if fantasma {
        return Err(Erro::validacao(TEXTO_FANTASMA));
    }
    // O teto (F10), sob a mesma trava da assinatura (H11).
    let ja = reg.aprovadas_por(&autorizacao.conta);
    if !ja.contains(&pedido.chave) && ja.len() >= TETO_POR_CONTA {
        return Err(Erro::validacao(TEXTO_TETO_AO_ATENDER));
    }
    // Revisão 24, B10: e as 2.048 da loja.
    if reg.loja_sem_lugar_para(Some(&pedido.chave), &autorizacao.conta) {
        return Err(Erro::validacao(super::registro_plano::TEXTO_LIMITE_DE_APROVACOES));
    }
    let b = Aprovacao::Atendente(AprovacaoAtendente::assinar(
        atendente.par(),
        autorizacao,
        pedido.chave,
        pedido.chave_troca,
        &pedido.dispositivo,
    ));
    if b.confere(raiz, &contas) != Confere::Sim {
        return Err(Erro::Interno("a aprovação assinada por este caixa não confere".into()));
    }
    guardado::guardar_aprovacao_escolhida(conn, &b)?;
    let n = conn.execute(
        "UPDATE p4_convite SET usado_em = ?2, chave_aprovada = ?3, segredo_ativo = NULL
          WHERE id = ?1 AND usado_em IS NULL",
        params![convite_id, agora, chave_hex],
    )?;
    if n != 1 {
        return Err(Erro::validacao("Este convite já foi usado."));
    }
    let disp = crate::config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    crate::auditoria::registrar(
        conn,
        &disp,
        Some(&linha.gerente),
        "aprovar_caixa",
        "caixa",
        &chave_hex,
        &[
            format!("Caixa: {}", linha.nome_caixa),
            format!("Código: {}", linha.codigo_pedido),
            format!("Aprovado pelo caixa: {}", atendente.codigo_de_pedido_beta(&disp)),
        ],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// O registro que viaja na entrada.
// ---------------------------------------------------------------------------

/// O registro que quem atende manda a quem entra: a linha-raiz e o que vale das contas, das aprovações e das
/// retiradas.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegistroDaEntrada {
    pub linha_raiz: LinhaRaiz,
    pub criacoes: Vec<Criacao>,
    pub eventos: Vec<Evento>,
    pub aprovacoes: Vec<Aprovacao>,
    pub retiradas: Vec<RetiradaLoja>,
    /// 010 (T020, P3): o item `livres` escolhido (no máximo um).
    pub livres: Vec<Livres>,
}

/// O registro da entrada como viaja: cada item no JSON dele (com o limite de tamanho de cada um).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegistroDaEntradaJson {
    linha_raiz: String,
    criacoes: Vec<String>,
    eventos: Vec<String>,
    aprovacoes: Vec<String>,
    retiradas: Vec<String>,
    /// T020 (P3): o item `livres` (sem ele, de um computador de antes, nenhum).
    #[serde(default)]
    livres: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct CorpoAprovadoBeta {
    pub prova_servidor: String,
    pub registro: RegistroDaEntradaJson,
}

#[derive(Serialize)]
#[serde(tag = "tipo", rename_all = "camelCase")]
pub(super) enum RespostaDaEntrada {
    AprovadoBeta(CorpoAprovadoBeta),
}

impl RegistroDaEntrada {
    pub(super) fn resposta(&self, prova_servidor: String) -> Resultado<RespostaDaEntrada> {
        Ok(RespostaDaEntrada::AprovadoBeta(CorpoAprovadoBeta { prova_servidor, registro: self.para_json()? }))
    }

    fn conferir_tamanho_da_resposta(&self) -> Resultado<()> {
        // Contar o JSON enviado, inclusive os escapes, sem guardar outra cópia em memória.
        struct Contador(usize);
        impl std::io::Write for Contador {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0 = self.0.saturating_add(bytes.len());
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let limite = LIMITE_DA_ENTRADA;
        #[cfg(test)]
        let limite = BYTES_MAXIMOS_DE_TESTE.with(|x| x.get()).unwrap_or(limite);
        let mut contador = Contador(0);
        // A prova do canal tem sempre 32 bytes em hexadecimal.
        serde_json::to_writer(&mut contador, &self.resposta(hex(&[0; 32]))?)?;
        if contador.0 > limite {
            return Err(Erro::validacao(TEXTO_ENTRADA_GRANDE));
        }
        Ok(())
    }

    /// Quantos itens assinados há para conferir.
    pub fn itens(&self) -> usize {
        self.criacoes.len() + self.eventos.len() + self.aprovacoes.len() + self.retiradas.len() + self.livres.len()
    }

    pub fn para_json(&self) -> Resultado<RegistroDaEntradaJson> {
        if self.itens() > itens_maximos() {
            return Err(Erro::validacao(TEXTO_ENTRADA_GRANDE));
        }
        Ok(RegistroDaEntradaJson {
            linha_raiz: serde_json::to_string(&self.linha_raiz)
                .map_err(|e| Erro::Interno(format!("linha-raiz: {e}")))?,
            criacoes: self.criacoes.iter().map(Criacao::para_json).collect::<Resultado<_>>()?,
            eventos: self.eventos.iter().map(Evento::para_json).collect::<Resultado<_>>()?,
            aprovacoes: self.aprovacoes.iter().map(Aprovacao::para_json).collect::<Resultado<_>>()?,
            retiradas: self.retiradas.iter().map(RetiradaLoja::para_json).collect::<Resultado<_>>()?,
            livres: self.livres.iter().map(Livres::para_json).collect::<Resultado<_>>()?,
        })
    }

    /// Lê o registro que chegou: acima de 20 mil itens, recusado inteiro (E7); a linha-raiz tem de se ler (a assinatura
    /// é conferida depois da prova);
    /// um item que não se lê (o formato, o tamanho) fica de fora, e a conferência das assinaturas é na aplicação.
    pub fn de_json(j: RegistroDaEntradaJson) -> Resultado<RegistroDaEntrada> {
        let itens = j.criacoes.len() + j.eventos.len() + j.aprovacoes.len() + j.retiradas.len() + j.livres.len();
        if itens > itens_maximos() {
            return Err(Erro::validacao(TEXTO_ENTRADA_GRANDE));
        }
        // B-5 da revisão 18: aqui só a forma; a assinatura da linha-raiz é conferida depois da prova do servidor
        // (`canal::receber_entrada`), e de novo ao fixá-la.
        let linha_raiz: LinhaRaiz = (j.linha_raiz.len() <= LINHA_RAIZ_MAXIMA)
            .then(|| serde_json::from_str(&j.linha_raiz).ok())
            .flatten()
            .ok_or_else(|| Erro::validacao(TEXTO_LINHA_RAIZ_ILEGIVEL))?;
        Ok(RegistroDaEntrada {
            linha_raiz,
            criacoes: j.criacoes.iter().filter_map(|t| Criacao::de_json(t)).collect(),
            eventos: j.eventos.iter().filter_map(|t| Evento::de_json(t)).collect(),
            aprovacoes: j.aprovacoes.iter().filter_map(|t| Aprovacao::de_json(t)).collect(),
            retiradas: j.retiradas.iter().filter_map(|t| RetiradaLoja::de_json(t)).collect(),
            livres: j.livres.iter().filter_map(|t| Livres::de_json(t)).collect(),
        })
    }
}

/// O registro deste computador, para mandar a quem entra: as cópias de criações e eventos que valem, as aprovações
/// escolhidas e as retiradas do conjunto canônico.
pub fn registro_da_entrada(conn: &Connection, raiz: &LinhaRaiz) -> Resultado<RegistroDaEntrada> {
    let (cs, es, _) = guardado::criacoes_e_eventos(conn)?;
    let estado = EstadoDasContas::calcular(raiz, &cs, &es);
    let (boas_c, boas_e) = estado.copias_que_valem(raiz, &cs, &es);
    let reg = RegistroPlano::calcular(raiz, &estado, &guardado::aprovacoes(conn)?, &guardado::retiradas(conn)?);
    Ok(RegistroDaEntrada {
        linha_raiz: raiz.clone(),
        criacoes: boas_c.into_iter().cloned().collect(),
        eventos: boas_e.into_iter().cloned().collect(),
        aprovacoes: reg.aprovacoes.into_values().collect(),
        retiradas: reg.retiradas.into_values().collect(),
        livres: guardado::livres(conn, raiz, &estado)?.into_iter().collect(),
    })
}

// ---------------------------------------------------------------------------
// Quem entra.
// ---------------------------------------------------------------------------

/// Fixa a linha-raiz que chegou e aplica o registro (D7: a linha-raiz, depois o ponto fixo). Quem chama dá a transação
/// e confere `autorizada(eu)` no registro devolvido. Outra loja, ou a mesma chave com outra linha-raiz, é recusada sem
/// gravar.
pub fn aplicar_entrada(conn: &Connection, r: &RegistroDaEntrada) -> Resultado<(EstadoDasContas, RegistroPlano)> {
    match guardado::fixar_raiz(conn, &r.linha_raiz)? {
        Fixacao::Fixada | Fixacao::JaEra => {}
        Fixacao::OutraLoja => return Err(Erro::validacao(TEXTO_OUTRA_LOJA)),
        Fixacao::Descartada => return Err(Erro::validacao(TEXTO_LINHA_RAIZ_DIFERENTE)),
    }
    let (estado, reg) = guardado::aplicar(conn, &r.linha_raiz, &r.criacoes, &r.eventos, &r.aprovacoes, &r.retiradas)?;
    // T020 (P3): o item `livres`, pelo estado já gravado.
    guardado::aplicar_livres(conn, &r.linha_raiz, &estado, &r.livres)?;
    // 010 (T018; desenho A §8.2): o passo único do ingresso é o do fim do `guardado::aplicar` (a mesma junção da viagem).
    Ok((estado, reg))
}

#[cfg(test)]
mod testes {
    use super::super::acao::{self, Quem};
    use super::super::canal;
    use super::super::registro_plano::{AprovacaoLoja, Computador};
    use super::*;
    use crate::banco::Banco;
    use rusqlite::params;

    const SENHA: &str = "1234";

    /// Uma loja da Beta (a gerente Ana) e o computador que atende (`atendente`), aprovado pela Ana (aprovação (a)).
    struct Montagem {
        b: Banco,
        ana: String,
        lr: LinhaRaiz,
        atendente: Identidade,
    }

    fn montar_em(b: Banco) -> Montagem {
        let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", SENHA);
        let lr = guardado::raiz(&b.conn).unwrap().unwrap();
        let atendente = Identidade::gerar().unwrap();
        aprovar_a(&b.conn, &ana, &atendente.publica(), &atendente.publica_troca(), "disp-atendente");
        Montagem { b, ana, lr, atendente }
    }

    fn montar() -> Montagem {
        montar_em(Banco::em_memoria().unwrap())
    }

    /// A Ana aprova `chave` (aprovação (a)).
    fn aprovar_a(conn: &Connection, ana: &str, chave: &Chave, chave_troca: &Chave, dispositivo: &str) {
        let ac = acao::abrir(conn, SENHA, Quem::SoDoUsuario(ana)).unwrap();
        let a = Aprovacao::Loja(AprovacaoLoja::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &ac.raiz.loja_id,
            &Computador { chave: *chave, chave_troca: *chave_troca, dispositivo, nome: "Caixa" },
            &crate::tempo::agora(),
        ));
        assert!(guardado::guardar_aprovacao(conn, &a).unwrap());
    }

    /// A Ana aprova mais `n` computadores de mentira (chaves distintas).
    fn aprovar_mais(conn: &Connection, ana: &str, n: u8) {
        for i in 0..n {
            aprovar_a(conn, ana, &[i + 1; 32], &[i + 1; 32], &format!("disp-{i}"));
        }
    }

    fn convite(m: &Montagem, pedido: &Pedido) -> Resultado<ConviteGerado> {
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        gerar_convite(&m.b.conn, &ac, &m.atendente.publica(), &pedido.codigo_beta(), "Caixa Novo", &m.ana, "")
    }

    fn novo(dispositivo: &str) -> (Identidade, Pedido) {
        let id = Identidade::gerar().unwrap();
        let p = Pedido::com_dispositivo(&id, dispositivo);
        (id, p)
    }

    fn linhas(conn: &Connection, tabela: &str) -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {tabela}"), [], |l| l.get(0)).unwrap()
    }

    /// P1 (§6): o convite pede a ação de gerente; a loja e a conta assinam a autorização para **este** caixa atender,
    /// guardada no `p4_convite`; o QR leva a chave da loja e a deste caixa.
    #[test]
    fn o_convite_assina_a_autorizacao_para_este_caixa() {
        let m = montar();
        let (_, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let json: String =
            m.b.conn.query_row("SELECT autorizacao FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        let aut: Autorizacao = serde_json::from_str(&json).unwrap();
        let (contas, _) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert_eq!(aut.confere(&m.lr, &contas), Confere::Sim, "assinada pela loja e pela conta da Ana");
        assert_eq!(aut.chave_atendente, m.atendente.publica(), "para este caixa atender");
        assert_eq!(aut.codigo_pedido, pedido.codigo_beta());
        assert_eq!(aut.valida_ate, c.expira_em, "vale o tempo do convite");
        let qr = canal::interpretar_convite_entrada(&c.payload_qr).unwrap();
        assert_eq!(qr.chave_loja, Some(m.lr.chave_loja), "o QR da Beta leva a chave da loja");
        assert_eq!(qr.aprovador_chave, Some(m.atendente.publica()), "e a chave de quem atende");
        assert_eq!(qr.loja_id, m.lr.loja_id);
        // Um computador que não está autorizado não atende.
        let outro = Identidade::gerar().unwrap();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let r = gerar_convite(&m.b.conn, &ac, &outro.publica(), &pedido.codigo_beta(), "X", &m.ana, "");
        assert_eq!(r.unwrap_err().to_string(), TEXTO_ATENDENTE_NAO_AUTORIZADO);
    }

    /// V9-A2: o convite cancelado não deixa buraco (a autorização não entra na corrente nem no registro).
    #[test]
    fn o_convite_cancelado_nao_deixa_buraco() {
        let m = montar();
        let antes = (linhas(&m.b.conn, "conta_evento"), linhas(&m.b.conn, "caixa_aprovacao"));
        let (_, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        cofre::cancelar_convite(&m.b.conn, &c.id, &m.ana).unwrap();
        assert_eq!((linhas(&m.b.conn, "conta_evento"), linhas(&m.b.conn, "caixa_aprovacao")), antes);
    }

    /// T023 (parecer 111, B-9): a frase da entrada grande demais fala de "dados da loja", sem o jargão "registro".
    #[test]
    fn t023_a_entrada_grande_demais_sem_jargao() {
        let t = TEXTO_ENTRADA_GRANDE.to_lowercase();
        assert!(!t.contains("registro"), "{t}");
        assert!(t.contains("nada foi gravado"), "{t}");
    }

    /// T023 (parecer 111, M-2; parecer 115, M-4): as três guardas das 2.048 aprovações da loja, de ponta a ponta, num
    /// banco com as 2.048 guardadas. A Bia (gerente com 0 aprovações, longe do teto de 32 dela) gera o convite antes de
    /// a loja encher; depois, o convite novo, o atendimento do convite já gerado e o "aprovar este computador" recusam
    /// com o texto do limite e não gravam nada.
    #[test]
    fn t023_a_loja_com_2048_aprovacoes_recusa_nas_tres_guardas() {
        use super::super::registro_plano::{APROVACOES_MAXIMAS, TEXTO_LIMITE_DE_APROVACOES};
        let m = montar();
        let c = &m.b.conn;
        let bia = crate::usuarios::criar(c, &m.b.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(c, &bia, true).unwrap();
        let ac_ana = acao::abrir(c, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        acao::criar_conta(c, &ac_ana, &bia, "2222").unwrap();
        let ac_bia = || acao::abrir(c, "2222", Quem::SoDoUsuario(&bia)).unwrap();
        let (_, p1) = novo("disp-cheia-1");
        let c1 = gerar_convite(c, &ac_bia(), &m.atendente.publica(), &p1.codigo_beta(), "Caixa A", &bia, "").unwrap();
        // A Ana enche a loja: com o atendente, 2.048.
        let ac_ana = acao::abrir(c, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let (par_loja, par_conta) = (ac_ana.par_loja().unwrap(), ac_ana.par_conta().unwrap());
        let agora = crate::tempo::agora();
        for i in 1..APROVACOES_MAXIMAS as u32 {
            let mut k = [0xA5u8; 32];
            k[..4].copy_from_slice(&i.to_be_bytes());
            let disp = format!("disp-enche-{i}");
            let comp = Computador { chave: k, chave_troca: k, dispositivo: &disp, nome: "Caixa" };
            let a = AprovacaoLoja::assinar(&par_loja, &par_conta, ac_ana.conta, &m.lr.loja_id, &comp, &agora);
            assert!(guardado::guardar_aprovacao(c, &Aprovacao::Loja(a)).unwrap());
        }
        let (_, reg) = guardado::registro(c, &m.lr).unwrap();
        assert_eq!(reg.aprovacoes.len(), APROVACOES_MAXIMAS, "a loja está cheia");
        let tabelas = ["caixa_aprovacao", "conta_evento", "p4_convite", "caixa_retirada"];
        let contar = || tabelas.map(|t| linhas(c, t));
        let antes = contar();
        // 1) O convite novo (`gerar_convite`).
        let (_, p2) = novo("disp-cheia-2");
        let r = gerar_convite(c, &ac_bia(), &m.atendente.publica(), &p2.codigo_beta(), "Caixa B", &bia, "");
        assert_eq!(r.unwrap_err().to_string(), TEXTO_LIMITE_DE_APROVACOES, "ao gerar");
        assert_eq!(contar(), antes, "ao gerar: nada gravado");
        // 2) O atendimento do convite gerado antes (`atender`).
        let r = atender(c, &m.lr, &m.atendente, &c1.id, &p1, &crate::tempo::agora());
        assert_eq!(r.unwrap_err().to_string(), TEXTO_LIMITE_DE_APROVACOES, "ao atender");
        assert_eq!(contar(), antes, "ao atender: nada gravado");
        // 3) "Aprovar este computador" (`aprovar_este_mesmo`): ele só vale sem outro computador autorizado, então a Ana
        // retira todos antes (a retirada não devolve lugar: as 2.048 contam na vida da loja).
        let k = [0x5Au8; 32];
        let r = super::super::retirada::retirar_aprovados_por(c, &ac_ana, &ac_ana.conta, "loja fechou", &k).unwrap();
        assert_eq!(r.chaves, APROVACOES_MAXIMAS, "todas retiradas");
        let antes = contar();
        let comp = Computador { chave: k, chave_troca: k, dispositivo: "disp-cheia-3", nome: "Caixa C" };
        let r = super::super::retirada::aprovar_este_mesmo(c, &ac_bia(), &comp);
        assert_eq!(r.unwrap_err().to_string(), TEXTO_LIMITE_DE_APROVACOES, "ao aprovar este");
        assert_eq!(contar(), antes, "ao aprovar este: nada gravado");
    }

    /// G11: o teto de 32 computadores por conta é conferido ao gerar o convite.
    #[test]
    fn o_teto_de_32_ao_gerar_o_convite() {
        let m = montar();
        // A Ana já aprovou o atendente: com mais 30, são 31, e o convite sai.
        aprovar_mais(&m.b.conn, &m.ana, 30);
        let (_, pedido) = novo("disp-novo");
        convite(&m, &pedido).expect("com 31, o convite sai");
        aprovar_mais_de(&m.b.conn, &m.ana, 100, 1);
        let r = convite(&m, &pedido);
        assert_eq!(r.unwrap_err().to_string(), TEXTO_TETO_AO_GERAR, "com 32, recusado");
    }

    fn aprovar_mais_de(conn: &Connection, ana: &str, base: u8, n: u8) {
        for i in 0..n {
            aprovar_a(conn, ana, &[base + i; 32], &[base + i; 32], &format!("disp-b{base}-{i}"));
        }
    }

    /// P2 (§6): quem atende assina a (b) com a chave dele e grava; repetir (a retomada) não grava de novo; outro
    /// computador com o mesmo convite é recusado.
    #[test]
    fn atender_assina_a_aprovacao_do_atendente_uma_vez_so() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let agora = crate::tempo::agora();
        atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &agora).unwrap();
        let (_, reg) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert!(reg.autorizada(&id_novo.publica()), "o computador novo ficou autorizado");
        let b = reg.aprovacoes.values().find(|a| a.chave() == id_novo.publica()).unwrap();
        let Aprovacao::Atendente(b) = b else { panic!("é a (b)") };
        assert_eq!(b.autorizacao.chave_atendente, m.atendente.publica());
        assert_eq!(b.nome, "Caixa Novo", "o nome que o gerente deu");
        let n = linhas(&m.b.conn, "caixa_aprovacao");
        atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &agora).expect("a retomada vale");
        assert_eq!(linhas(&m.b.conn, "caixa_aprovacao"), n, "a retomada não grava de novo");
        let (_, outro) = novo("disp-outro");
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &outro, &agora);
        assert!(r.is_err(), "outro computador não usa o mesmo convite");
    }

    /// Só quem atende confere a hora da autorização (§3.4): com o convite mexido para durar mais, a autorização vencida
    /// não serve.
    #[test]
    fn a_autorizacao_vencida_nao_serve() {
        let m = montar();
        let (_, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        m.b.conn.execute("UPDATE p4_convite SET expira_em = '2999-01-01T00:00:00Z' WHERE id = ?1", [&c.id]).unwrap();
        let depois = crate::tempo::somar_segundos(&c.expira_em, 60).unwrap();
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &depois);
        assert_eq!(r.unwrap_err().to_string(), TEXTO_AUTORIZACAO_NAO_CONFERE);
    }

    /// A retomada (a queda logo depois da aprovação) não vale para o computador que foi retirado nesse meio-tempo.
    #[test]
    fn a_retomada_de_quem_foi_retirado_e_recusada() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let agora = crate::tempo::agora();
        atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &agora).unwrap();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        super::super::retirada::retirar_computador(&m.b.conn, &ac, "disp-novo", None, "x", &m.atendente.publica())
            .unwrap();
        let (_, reg) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert!(!reg.autorizada(&id_novo.publica()));
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &agora);
        assert!(r.unwrap_err().to_string().contains("não está mais autorizado"));
    }

    /// B-3 da revisão 18: se a resposta não puder ir (aqui, o limite de itens baixado), quem atende não grava nada: nem
    /// a (b), nem o convite usado.
    #[test]
    fn a_resposta_grande_demais_nao_grava_nada() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let n = linhas(&m.b.conn, "caixa_aprovacao");
        ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(Some(2)));
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(None));
        assert_eq!(r.unwrap_err().to_string(), TEXTO_ENTRADA_GRANDE);
        assert_eq!(linhas(&m.b.conn, "caixa_aprovacao"), n, "a (b) não ficou");
        let usado: Option<String> =
            m.b.conn.query_row("SELECT usado_em FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        assert!(usado.is_none(), "o convite não foi gasto");
        let (_, reg) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert!(!reg.conhecidas.contains(&id_novo.publica()));
        // Com o limite normal, o mesmo convite atende.
        atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora()).unwrap();
    }

    #[test]
    fn tro16_resposta_acima_do_limite_de_bytes_preserva_o_convite_para_tentar_de_novo() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let antes = linhas(&m.b.conn, "caixa_aprovacao");
        let tentar = || atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        BYTES_MAXIMOS_DE_TESTE.with(|x| x.set(Some(512)));
        let r = tentar();
        BYTES_MAXIMOS_DE_TESTE.with(|x| x.set(None));
        assert_eq!(linhas(&m.b.conn, "caixa_aprovacao"), antes, "gravou a aprovação antes de conferir os bytes");
        assert_eq!(r.err().unwrap().to_string(), TEXTO_ENTRADA_GRANDE);
        let usado: Option<String> =
            m.b.conn.query_row("SELECT usado_em FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        assert!(usado.is_none());
        let (_, reg) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert!(!reg.conhecidas.contains(&id_novo.publica()));
        let registro = tentar().unwrap();
        let resposta = super::super::canal::MensagemIngresso::AprovadoBeta {
            prova_servidor: hex(&[0; 32]),
            registro: Box::new(registro),
        };
        let tamanho = serde_json::to_vec(&resposta.para_json().unwrap()).unwrap().len();
        BYTES_MAXIMOS_DE_TESTE.with(|x| x.set(Some(tamanho - 1)));
        let menor = tentar();
        BYTES_MAXIMOS_DE_TESTE.with(|x| x.set(Some(tamanho)));
        let justo = tentar();
        BYTES_MAXIMOS_DE_TESTE.with(|x| x.set(None));
        assert_eq!(menor.err().unwrap().to_string(), TEXTO_ENTRADA_GRANDE);
        justo.unwrap();
        assert_eq!(linhas(&m.b.conn, "caixa_aprovacao"), antes + 1);
    }

    /// B-3 da revisão 18: a identidade que esta loja já retirou é recusada cedo, sem gastar o convite.
    #[test]
    fn a_chave_retirada_e_recusada_sem_gastar_o_convite() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        aprovar_a(&m.b.conn, &m.ana, &id_novo.publica(), &id_novo.publica_troca(), "disp-novo");
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        super::super::retirada::retirar_computador(&m.b.conn, &ac, "disp-novo", None, "x", &m.atendente.publica())
            .unwrap();
        let c = convite(&m, &pedido).unwrap();
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        assert_eq!(r.unwrap_err().to_string(), TEXTO_CHAVE_RETIRADA);
        let usado: Option<String> =
            m.b.conn.query_row("SELECT usado_em FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        assert!(usado.is_none(), "o convite não foi gasto");
    }

    /// B-6 da revisão 18: quem atende confere o convite e a autorização inteiros: outra loja, vencido, o código de outro
    /// computador, sem a autorização, com outro nome ou com a assinatura estragada.
    #[test]
    fn atender_confere_o_convite_e_a_autorizacao() {
        let m = montar();
        let agora = crate::tempo::agora();
        let caso = |mexer: &str, pedido: &Pedido, quando: &str| -> String {
            let c = convite(&m, pedido).unwrap();
            if !mexer.is_empty() {
                m.b.conn.execute(mexer, [&c.id]).unwrap();
            }
            atender(&m.b.conn, &m.lr, &m.atendente, &c.id, pedido, quando).unwrap_err().to_string()
        };
        let (_, p) = novo("disp-novo");
        assert_eq!(
            caso("UPDATE p4_convite SET loja_id = 'outra' WHERE id = ?1", &p, &agora),
            "Este convite é de outra loja."
        );
        let depois = crate::tempo::somar_segundos(&agora, 3600).unwrap();
        assert!(caso("", &p, &depois).contains("venceu"));
        // O convite de um computador, usado pelo pedido de outro (o código não confere).
        let c = convite(&m, &p).unwrap();
        let (_, outro) = novo("disp-outro");
        let e = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &outro, &agora).unwrap_err().to_string();
        assert!(e.contains("O código deste caixa não confere"), "{e}");
        assert_eq!(
            caso("UPDATE p4_convite SET autorizacao = NULL WHERE id = ?1", &p, &agora),
            TEXTO_AUTORIZACAO_NAO_CONFERE
        );
        assert_eq!(
            caso("UPDATE p4_convite SET nome_caixa = 'Outro' WHERE id = ?1", &p, &agora),
            TEXTO_AUTORIZACAO_NAO_CONFERE
        );
        let c = convite(&m, &p).unwrap();
        let json: String =
            m.b.conn.query_row("SELECT autorizacao FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        let mut aut: Autorizacao = serde_json::from_str(&json).unwrap();
        aut.assinatura_loja[0] ^= 1;
        m.b.conn
            .execute(
                "UPDATE p4_convite SET autorizacao = ?2 WHERE id = ?1",
                params![c.id, serde_json::to_string(&aut).unwrap()],
            )
            .unwrap();
        let e = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &p, &agora).unwrap_err().to_string();
        assert_eq!(e, TEXTO_AUTORIZACAO_NAO_CONFERE, "a assinatura estragada");
    }

    /// B-6 da revisão 18: o teto não barra a mesma chave já aprovada pela conta (não é um computador a mais).
    #[test]
    fn o_teto_deixa_aprovar_de_novo_a_mesma_chave() {
        let m = montar();
        aprovar_mais(&m.b.conn, &m.ana, 30);
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        // Depois do convite (com 31), a Ana aprova a mesma chave por outro caminho: são 32, e uma delas é esta.
        aprovar_a(&m.b.conn, &m.ana, &id_novo.publica(), &id_novo.publica_troca(), "disp-novo");
        atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora())
            .expect("a mesma chave não conta de novo no teto");
    }

    /// B-6 da revisão 18: dentro de uma transação de quem chama, o atendimento usa um ponto de retorno: o erro desfaz só
    /// o que ele fez, e a transação de fora continua.
    #[test]
    fn atender_dentro_de_uma_transacao_usa_o_ponto_de_retorno() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        m.b.conn.execute_batch("BEGIN").unwrap();
        m.b.conn.execute("INSERT INTO config (chave, valor) VALUES ('teste_de_fora', '1')", []).unwrap();
        // O erro vem depois de a (b) ser gravada (a resposta grande demais): o ponto de retorno a desfaz.
        ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(Some(2)));
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        ITENS_MAXIMOS_DE_TESTE.with(|x| x.set(None));
        assert_eq!(r.unwrap_err().to_string(), TEXTO_ENTRADA_GRANDE);
        m.b.conn.execute_batch("COMMIT").unwrap();
        let fora: Option<String> = crate::config::ler(&m.b.conn, "teste_de_fora").unwrap();
        assert_eq!(fora.as_deref(), Some("1"), "o que a transação de fora fez continua");
        let (_, reg) = guardado::registro(&m.b.conn, &m.lr).unwrap();
        assert!(!reg.conhecidas.contains(&id_novo.publica()), "a (b) foi desfeita");
    }

    /// B-6 da revisão 18 (D7): a linha-raiz com a mesma chave da loja e outro conteúdo é recusada sem gravar.
    #[test]
    fn a_linha_raiz_da_mesma_chave_com_outro_conteudo_e_recusada() {
        let m = montar();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let mut r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        let b = Banco::em_memoria().unwrap();
        guardado::fixar_raiz(&b.conn, &m.lr).unwrap();
        r.linha_raiz =
            LinhaRaiz::assinar(&ac.par_loja().unwrap(), &m.lr.loja_id, m.lr.conta_primeira, [3; 32], &m.lr.criada_em);
        assert!(r.linha_raiz.valida());
        assert_eq!(aplicar_entrada(&b.conn, &r).unwrap_err().to_string(), TEXTO_LINHA_RAIZ_DIFERENTE);
        assert_eq!(guardado::raiz(&b.conn).unwrap(), Some(m.lr.clone()));
        assert_eq!(linhas(&b.conn, "conta_evento"), 0, "nada do registro ficou");
    }

    /// 010 (T007, P4): a origem recusa antes, com texto: a conta sem mudanças (troca de senha e criação) e a loja com 80
    /// contas (criação); nada é guardado.
    #[test]
    fn t007_a_origem_recusa_antes_com_texto() {
        let m = montar();
        let bia = crate::usuarios::criar(&m.b.conn, &m.b.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&m.b.conn, &bia, true).unwrap();
        // A Ana com as 20 mudanças usadas. T015 (B-12): a gravação relê o estado do banco, então as mudanças são de
        // verdade (passagens de 1 vaga, guardadas), e não nós artificiais no estado da ação.
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let mut i = 0u8;
        loop {
            let estado = guardado::contas(&m.b.conn, &m.lr).unwrap();
            if estado.mudancas_restantes(&ac.conta) == Some(0) {
                break;
            }
            i += 1;
            let e = super::super::contas::Evento::assinar(
                &ac.par_conta().unwrap(),
                ac.conta,
                estado.ponta(&ac.conta).unwrap(),
                super::super::contas::CorpoEvento::PassarVagas(super::super::contas::PassarVagas {
                    para: [i; 32],
                    vagas: 1,
                }),
                &format!("2026-12-02T09:00:{i:02}Z"),
            );
            guardado::aplicar(&m.b.conn, &m.lr, &[], &[e], &[], &[]).unwrap();
        }
        let antes = linhas(&m.b.conn, "conta_evento");
        let texto = super::super::contas::TEXTO_SEM_MUDANCAS;
        assert_eq!(acao::trocar_senha(&m.b.conn, &ac, "nova").unwrap_err().to_string(), texto);
        assert_eq!(acao::criar_conta(&m.b.conn, &ac, &bia, "2222").unwrap_err().to_string(), texto);
        assert_eq!(linhas(&m.b.conn, "conta_evento"), antes, "nada foi guardado");
        // A loja com 80 contas (as outras, artificiais, só contam), pela conferência pura dos tetos: a criação é
        // recusada; a troca de senha não depende do teto da loja.
        let mut ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let modelo = ac.estado.contas[&ac.conta].clone();
        for i in ac.estado.contas.len()..super::super::contas::CONTAS_MAXIMAS {
            ac.estado.contas.insert([i as u8; 32], modelo.clone());
        }
        let r = acao::conferir_tetos_em(&ac.estado, &[0; 32], true);
        assert_eq!(r.unwrap_err().to_string(), super::super::contas::TEXTO_LIMITE_DE_CONTAS);
        assert!(acao::conferir_tetos_em(&ac.estado, &[0; 32], false).is_ok(), "a troca de senha não depende dele");
    }

    /// B-6 da revisão 18: a criação de uma conta que não é a primeira (assinada pelo criador) também é guardada só na
    /// cópia que confere: a com a assinatura do criador estragada, chegando antes, não ocupa o lugar da boa.
    #[test]
    fn a_criacao_de_outra_conta_estragada_nao_ocupa_o_lugar() {
        let m = montar();
        let bia = crate::usuarios::criar(&m.b.conn, &m.b.dispositivo, "Bia", "2222", true).unwrap().id;
        crate::usuarios::definir_gerente(&m.b.conn, &bia, true).unwrap();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let conta_bia = acao::criar_conta(&m.b.conn, &ac, &bia, "2222").unwrap();
        let mut r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        let boa = r.criacoes.iter().find(|c| c.id() == conta_bia).unwrap().clone();
        let mut ruim = boa.clone();
        if let Some(a) = ruim.assinatura_criador.as_mut() {
            a[0] ^= 1;
        }
        r.criacoes.insert(0, ruim);
        let b = Banco::em_memoria().unwrap();
        aplicar_entrada(&b.conn, &r).unwrap();
        let (cs, _, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        assert_eq!(cs.iter().find(|c| c.id() == conta_bia), Some(&boa), "a criação da Bia guardada é a boa");
    }

    /// N-8 da revisão 21: a chave ainda desconhecida aqui, mas listada numa retirada guardada (ela chegaria retirada), é
    /// recusada cedo, sem gastar o convite.
    #[test]
    fn a_chave_listada_numa_retirada_guardada_e_recusada() {
        let m = montar();
        let (id_novo, pedido) = novo("disp-novo");
        aprovar_a(&m.b.conn, &m.ana, &[7; 32], &[7; 32], "disp-k");
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let x = RetiradaLoja::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &m.lr.loja_id,
            &[[7; 32], id_novo.publica()],
            "as duas",
            &crate::tempo::agora(),
            &m.atendente.publica(),
        )
        .unwrap();
        guardado::aplicar(&m.b.conn, &m.lr, &[], &[], &[], std::slice::from_ref(&x)).unwrap();
        assert_eq!(guardado::retiradas(&m.b.conn).unwrap(), vec![x], "guardada (a escolhida da chave conhecida)");
        let c = convite(&m, &pedido).unwrap();
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        assert_eq!(r.unwrap_err().to_string(), TEXTO_CHAVE_RETIRADA);
        let usado: Option<String> =
            m.b.conn.query_row("SELECT usado_em FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        assert!(usado.is_none(), "o convite não foi gasto");
    }

    /// I1 (F-05): um dispositivo, uma chave autorizada. O mesmo computador com a identidade antiga ainda autorizada (o
    /// fantasma) é recusado, e nada é gravado (o convite continua valendo para depois da retirada).
    #[test]
    fn atender_recusa_o_fantasma() {
        let m = montar();
        let velha = Identidade::gerar().unwrap();
        aprovar_a(&m.b.conn, &m.ana, &velha.publica(), &velha.publica_troca(), "disp-novo");
        let (_, pedido) = novo("disp-novo");
        let c = convite(&m, &pedido).unwrap();
        let n = linhas(&m.b.conn, "caixa_aprovacao");
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        assert_eq!(r.unwrap_err().to_string(), TEXTO_FANTASMA);
        assert_eq!(linhas(&m.b.conn, "caixa_aprovacao"), n);
        let usado: Option<String> =
            m.b.conn.query_row("SELECT usado_em FROM p4_convite WHERE id = ?1", [&c.id], |l| l.get(0)).unwrap();
        assert!(usado.is_none(), "o convite não foi gasto");
    }

    /// A autorização é para um caixa só: outro caixa da loja não atende com ela.
    #[test]
    fn a_autorizacao_de_outro_atendente_nao_serve() {
        let m = montar();
        let outro = Identidade::gerar().unwrap();
        aprovar_a(&m.b.conn, &m.ana, &outro.publica(), &outro.publica_troca(), "disp-outro-atendente");
        let (_, pedido) = novo("disp-novo");
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let c =
            gerar_convite(&m.b.conn, &ac, &outro.publica(), &pedido.codigo_beta(), "Caixa Novo", &m.ana, "").unwrap();
        let r = atender(&m.b.conn, &m.lr, &m.atendente, &c.id, &pedido, &crate::tempo::agora());
        assert_eq!(r.unwrap_err().to_string(), TEXTO_AUTORIZACAO_NAO_CONFERE);
        // E o código de antes (sem o dispositivo) não casa com o convite da Beta.
        let r = atender(
            &m.b.conn,
            &m.lr,
            &outro,
            &c.id,
            &Pedido::com_dispositivo(&Identidade::gerar().unwrap(), ""),
            &crate::tempo::agora(),
        );
        assert!(r.is_err());
    }

    /// H11: dois ingressos ao mesmo tempo do mesmo gerente com 31 aprovações: só um passa, e o outro recebe o texto do
    /// teto (a conferência e a assinatura sob a mesma trava, a transação `IMMEDIATE`).
    #[test]
    fn o_teto_ao_atender_vale_sob_a_trava() {
        let pasta = std::env::temp_dir().join(format!("rustinho-ingresso-teto-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let m = montar_em(Banco::abrir(&caminho).unwrap());
        aprovar_mais(&m.b.conn, &m.ana, 30);
        let (_, p1) = novo("disp-novo-1");
        let (_, p2) = novo("disp-novo-2");
        let c1 = convite(&m, &p1).unwrap();
        let c2 = convite(&m, &p2).unwrap();
        let atendente = std::sync::Arc::new(m.atendente);
        let lr = m.lr.clone();
        let barreira = std::sync::Arc::new(std::sync::Barrier::new(2));
        // N-9 da revisão 21: as duas conexões abrem uma depois da outra, antes da corrida. Abertas ao mesmo tempo, a
        // conferência de integridade de uma (no `Banco::abrir`) pode falhar com "database schema has changed" enquanto
        // a outra recria os gatilhos, e ela nasce em modo seguro (só leitura). O programa abre o banco uma vez só, sob a
        // trava; a corrida que importa aqui é a dos dois atendimentos.
        let conexoes: Vec<Banco> = (0..2).map(|_| Banco::abrir(&caminho).unwrap()).collect();
        for b in &conexoes {
            assert!(!b.em_modo_seguro(), "a conexão abriu em modo seguro: {:?}", b.defeito);
        }
        let fios: Vec<_> = [(c1.id, p1), (c2.id, p2)]
            .into_iter()
            .zip(conexoes)
            .map(|((id, p), b)| {
                let (atendente, lr, barreira) = (atendente.clone(), lr.clone(), barreira.clone());
                std::thread::spawn(move || {
                    barreira.wait();
                    atender(&b.conn, &lr, &atendente, &id, &p, &crate::tempo::agora())
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
            })
            .collect();
        let r: Vec<Result<(), String>> = fios.into_iter().map(|f| f.join().unwrap()).collect();
        assert_eq!(r.iter().filter(|x| x.is_ok()).count(), 1, "só um passa: {r:?}");
        assert!(r.iter().any(|x| x.as_ref().err().map(String::as_str) == Some(TEXTO_TETO_AO_ATENDER)), "{r:?}");
        drop(m.b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// P3 (aviso da revisão 14): quem entra guarda só o que vale. Uma cópia com a assinatura estragada (o mesmo resumo)
    /// que chega antes da boa não ocupa o lugar dela.
    #[test]
    fn a_entrada_guarda_so_o_que_vale() {
        let m = montar();
        let mut r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        assert_eq!(r.criacoes.len(), 1, "a conta da Ana");
        assert_eq!(r.aprovacoes.len(), 1, "a (a) do atendente");
        let mut criacao_ruim = r.criacoes[0].clone();
        criacao_ruim.assinatura_nova[0] ^= 1;
        r.criacoes.insert(0, criacao_ruim);
        let mut evento_ruim = r.eventos[0].clone();
        evento_ruim.assinatura[0] ^= 1;
        r.eventos.insert(0, evento_ruim);
        let Aprovacao::Loja(mut a_ruim) = r.aprovacoes[0].clone() else { panic!() };
        a_ruim.assinatura_conta[0] ^= 1;
        r.aprovacoes.insert(0, Aprovacao::Loja(a_ruim));
        let boa_criacao = r.criacoes[1].clone();
        let boa_aprovacao = r.aprovacoes[1].clone();

        let b = Banco::em_memoria().unwrap();
        let (_, reg) = aplicar_entrada(&b.conn, &r).unwrap();
        assert!(reg.autorizada(&m.atendente.publica()));
        let (cs, _, _) = guardado::criacoes_e_eventos(&b.conn).unwrap();
        assert_eq!(cs, vec![boa_criacao], "a criação guardada é a boa");
        assert_eq!(guardado::aprovacoes(&b.conn).unwrap(), vec![boa_aprovacao], "a aprovação guardada é a boa");
        assert_eq!(linhas(&b.conn, "conta_evento"), 2, "a criação e o evento dos cadeados, uma vez cada");
        assert_eq!(guardado::raiz(&b.conn).unwrap(), Some(m.lr.clone()), "a linha-raiz ficou fixada");
    }

    /// O aviso da revisão 14: de duas aprovações válidas com a mesma identidade (`chave`, `conta`), fica a de menor
    /// resumo, mesmo que a outra tenha chegado antes (ela sai pela exceção).
    #[test]
    fn a_aprovacao_de_menor_resumo_toma_o_lugar() {
        let m = montar();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let assinar = |quando: &str| {
            Aprovacao::Loja(AprovacaoLoja::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &ac.raiz.loja_id,
                &Computador { chave: [5; 32], chave_troca: [5; 32], dispositivo: "disp-5", nome: "Caixa" },
                quando,
            ))
        };
        let mut duas = [assinar("2026-11-01T10:00:00Z"), assinar("2026-11-02T10:00:00Z")];
        duas.sort_by_key(Aprovacao::resumo);
        let [menor, maior] = duas;
        guardado::aplicar(&m.b.conn, &m.lr, &[], &[], std::slice::from_ref(&maior), &[]).unwrap();
        guardado::aplicar(&m.b.conn, &m.lr, &[], &[], std::slice::from_ref(&menor), &[]).unwrap();
        let guardadas: Vec<Aprovacao> =
            guardado::aprovacoes(&m.b.conn).unwrap().into_iter().filter(|a| a.chave() == [5; 32]).collect();
        assert_eq!(guardadas, vec![menor], "fica a de menor resumo");
    }

    /// 010 (T020, P3; as mutações L19 e L20): o registro da entrada leva o item `livres` escolhido, e a entrada o guarda
    /// no computador novo (com as ações que o gerente liberou).
    #[test]
    fn t020_a_entrada_leva_e_guarda_o_livres() {
        use super::super::registro_plano::Livres;
        let m = montar();
        let ac = acao::abrir(&m.b.conn, SENHA, Quem::SoDoUsuario(&m.ana)).unwrap();
        let item = Livres::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &m.lr.loja_id,
            2,
            vec!["backup".into()],
            "2026-12-03T12:00:00Z",
        );
        let estado = guardado::contas(&m.b.conn, &m.lr).unwrap();
        guardado::aplicar_livres(&m.b.conn, &m.lr, &estado, std::slice::from_ref(&item)).unwrap();
        let r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        assert_eq!(r.livres, vec![item.clone()], "o registro da entrada leva o item");
        let b = Banco::em_memoria().unwrap();
        let (estado_b, _) = aplicar_entrada(&b.conn, &r).unwrap();
        assert_eq!(guardado::livres(&b.conn, &m.lr, &estado_b).unwrap(), Some(item), "e a entrada o guarda");
    }

    /// P3, P7 (H5): a entrada de outra loja num computador que já guarda uma linha-raiz é recusada sem gravar.
    #[test]
    fn a_entrada_de_outra_loja_e_recusada_sem_gravar() {
        let m = montar();
        let r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        let outra = montar();
        let antes = (linhas(&outra.b.conn, "conta_evento"), linhas(&outra.b.conn, "caixa_aprovacao"));
        let e = aplicar_entrada(&outra.b.conn, &r).unwrap_err();
        assert_eq!(e.to_string(), TEXTO_OUTRA_LOJA);
        assert_eq!((linhas(&outra.b.conn, "conta_evento"), linhas(&outra.b.conn, "caixa_aprovacao")), antes);
        assert_eq!(guardado::raiz(&outra.b.conn).unwrap(), Some(outra.lr.clone()));
    }

    /// E7: o registro da entrada viaja sem perder nada, e acima de 20 mil itens é recusado inteiro.
    #[test]
    fn o_registro_da_entrada_viaja_e_tem_limite() {
        let m = montar();
        let r = registro_da_entrada(&m.b.conn, &m.lr).unwrap();
        let ida = serde_json::to_string(&r.para_json().unwrap()).unwrap();
        let volta = RegistroDaEntrada::de_json(serde_json::from_str(&ida).unwrap()).unwrap();
        assert_eq!(volta, r);
        let mut j: RegistroDaEntradaJson = serde_json::from_str(&ida).unwrap();
        // T020: o item `livres` (a loja nasce com um) também conta.
        let outros = j.criacoes.len() + j.aprovacoes.len() + j.retiradas.len() + j.livres.len();
        j.eventos = vec!["x".into(); ITENS_MAXIMOS + 1 - outros];
        assert_eq!(RegistroDaEntrada::de_json(j.clone()).unwrap_err().to_string(), TEXTO_ENTRADA_GRANDE);
        j.eventos.pop();
        assert!(RegistroDaEntrada::de_json(j).is_ok(), "com 20 mil, entra (os ilegíveis ficam de fora)");
        // B-5 da revisão 18: a linha-raiz mexida se lê (a forma), mas não confere; a recusa é depois da prova e ao fixar.
        let mut j: RegistroDaEntradaJson = serde_json::from_str(&ida).unwrap();
        j.linha_raiz = j.linha_raiz.replacen(&m.lr.loja_id, "outra-loja", 1);
        let mexida = RegistroDaEntrada::de_json(j).unwrap();
        assert!(!mexida.linha_raiz.valida());
        let b = Banco::em_memoria().unwrap();
        assert!(aplicar_entrada(&b.conn, &mexida).is_err(), "a linha-raiz que não confere não é fixada");
        assert_eq!(guardado::raiz(&b.conn).unwrap(), None);
        // A que nem se lê é recusada já na leitura.
        let mut j: RegistroDaEntradaJson = serde_json::from_str(&ida).unwrap();
        j.linha_raiz = "isso não é uma linha-raiz".into();
        assert_eq!(RegistroDaEntrada::de_json(j).unwrap_err().to_string(), TEXTO_LINHA_RAIZ_ILEGIVEL);
    }

    /// P2, P7 (E7): a prova do servidor cobre o resumo da linha-raiz e o `loja_id`; com outra linha-raiz, não confere.
    #[test]
    fn a_prova_do_servidor_cobre_a_linha_raiz() {
        let m = montar();
        let outra = montar();
        let segredo = "ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3";
        let hash = cofre::hash_segredo(&cofre::normalizar_segredo(segredo));
        let (exp, cli, srv) = ([7u8; 32], [8u8; 32], [9u8; 32]);
        let p = canal::gerar_prova_servidor(&hash, &exp, &cli, &srv, &m.lr.resumo(), &m.lr.loja_id).unwrap();
        assert!(canal::verificar_prova_servidor(segredo, &exp, &cli, &srv, &m.lr.resumo(), &m.lr.loja_id, &p));
        assert!(!canal::verificar_prova_servidor(segredo, &exp, &cli, &srv, &outra.lr.resumo(), &m.lr.loja_id, &p));
        assert!(!canal::verificar_prova_servidor(segredo, &exp, &cli, &srv, &m.lr.resumo(), &outra.lr.loja_id, &p));
    }
}
