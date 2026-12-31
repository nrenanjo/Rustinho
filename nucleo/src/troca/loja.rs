//! Identidade da loja e entrada de um caixa numa loja.
//!
//! **Na Beta (010; T006b, P5; T023, parecer 109 B-5):** a identidade da loja é a linha-raiz (assinada pela chave da
//! loja), criada por [`criar_da_beta`]; a `config.loja_id` não vale mais e não é gravada. Um computador novo entra pelo
//! convite de um gerente e pela aprovação assinada (`protocolo4::ingresso`); não existe mais "senha da rede". A outra
//! loja é recusada antes, no canal (a chave fora do registro) e pela linha-raiz da 1ª mensagem; a [`decidir`] ficou só
//! com a regra do caixa novo (ele só recebe, e nada dele é aplicado).
//!
//! História (até a 0.9.18): a FALHA-01 da 0.9.15 deu à loja um `loja_id` em `config`, conferido a cada troca pelo
//! protocolo 3, e a entrada era pela senha da rede. Esse caminho saiu na Beta.

use rusqlite::{params, Connection};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{config, tempo};

/// Recurso da troca de dados: este caixa confere a loja.
pub const RECURSO: &str = "loja-v1";
/// Marca deste computador: começou a entrar numa loja (a entrada pelo convite; T006b, D15: o `sync_juntar` saiu).
pub(crate) const MARCA_JUNCAO: &str = "juntar_tentativa";
/// Última recusa por ser de outra loja (JSON), para o aviso do Início.
/// Chave da última recusa de um computador de outra loja (aviso crítico do Início).
pub const OUTRA_LOJA: &str = "sync_outra_loja";
/// Por quantos dias o aviso continua depois da última tentativa.
const DIAS_DO_AVISO: f64 = 7.0;

/// Identidade da loja ("" = este computador ainda não é de loja nenhuma). 010 (T005 P3, H7; T006b, P5, F5): só a da
/// linha-raiz (a assinada pela chave da loja); a `config.loja_id` não vale mais.
pub fn id(conn: &Connection) -> Resultado<String> {
    Ok(crate::troca::protocolo4::guardado::raiz(conn)?.map(|raiz| raiz.loja_id).unwrap_or_default())
}

/// 010 (T005 P2): o que a criação da loja da Beta devolve. O código de recuperação aparece uma vez, só para o primeiro
/// gerente (doc 23 §4.5).
pub struct LojaCriada {
    pub loja_id: String,
    pub conta: [u8; 32],
    pub codigo: String,
}

/// O texto quando a identidade deste computador não abre na criação da loja (E2: nada é gravado).
pub const TEXTO_IDENTIDADE_NAO_ABRIU: &str = "Não deu para abrir a identidade deste computador (o cofre de senhas do \
     sistema). A loja não foi criada; nada foi gravado. Tente de novo.";

/// 010 (T005 P2; desenho da fase B v6 §5, E2, G6, F9): a criação da loja da Beta, **dentro da transação de quem chama**
/// (o `configurar_inicio`). Nascem:
/// - a chave da loja, a chave das cópias e a chave própria do primeiro gerente (o pacote), e o código de recuperação;
/// - os cadeados da senha e do código, a primeira criação (a conta do primeiro gerente), a linha-raiz e o primeiro
///   evento da conta;
/// - **a aprovação (a) deste computador** (E2), com a identidade do processo, o dispositivo e o nome do caixa, assinada
///   pela loja e pela conta; e o `p4_chave_publica` e o `p4_cofre_sistema`. Sem `caixa` (um banco em memória, só nos
///   testes; G6), sem a aprovação.
///
/// Tudo é conferido antes de gravar, pelas mesmas regras da chegada (a conta vale, o computador fica autorizado). O
/// `loja_id` fica só na linha-raiz: a `config.loja_id` não é mais gravada (T006b; T023, parecer 109 B-5).
pub fn criar_da_beta(
    conn: &Connection,
    usuario_id: &str,
    senha: &str,
    caixa: Option<(&crate::troca::protocolo4::cofre::IdentidadeLocal, &str, &str)>,
) -> Resultado<LojaCriada> {
    use crate::troca::protocolo4::contas::{CorpoEvento, Criacao, EstadoDasContas, Evento};
    use crate::troca::protocolo4::formato::NENHUM;
    use crate::troca::protocolo4::loja::{self as p4, Cadeados, Finalidade, LinhaRaiz, Pacote};
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador, RegistroPlano};
    use crate::troca::protocolo4::{guardado, hex};
    if guardado::raiz(conn)?.is_some() {
        return Err(Erro::validacao("A loja já foi criada neste computador."));
    }
    let loja_id = tempo::novo_id();
    let agora = tempo::agora();
    let pacote = Pacote::novo()?;
    let par_loja = pacote.par_loja()?;
    let par_conta = pacote.par_conta()?;
    let chave_nova = p4::publica_de(&par_conta);
    let codigo = p4::gerar_codigo()?;
    let cadeados = Cadeados::novo(vec![
        (Finalidade::Senha, p4::fechar(&pacote, senha, Finalidade::Senha, &loja_id, &chave_nova)?),
        (Finalidade::Codigo, p4::fechar(&pacote, &codigo, Finalidade::Codigo, &loja_id, &chave_nova)?),
    ])
    .ok_or_else(|| Erro::Interno("o conjunto de cadeados da criação não confere".into()))?;
    let criacao = Criacao::assinar(
        &par_loja,
        &par_conta,
        None,
        &loja_id,
        usuario_id,
        0,
        false,
        NENHUM,
        cadeados.resumo(),
        &agora,
    );
    let conta = criacao.id();
    let raiz = LinhaRaiz::assinar(&par_loja, &loja_id, conta, pacote.publica_copias(), &agora);
    let evento = Evento::assinar(&par_conta, conta, (0, conta), CorpoEvento::Cadeados(cadeados), &agora);
    let estado = EstadoDasContas::calcular(&raiz, std::slice::from_ref(&criacao), std::slice::from_ref(&evento));
    if estado.conta(&conta).and_then(|c| c.cadeados.as_ref()).is_none() {
        return Err(Erro::Interno("a conta do primeiro gerente não confere".into()));
    }
    let aprovacao = match caixa {
        Some((id, dispositivo, nome)) => {
            let computador = Computador {
                chave: id.identidade.publica(),
                chave_troca: id.identidade.publica_troca(),
                dispositivo,
                nome,
            };
            let a =
                Aprovacao::Loja(AprovacaoLoja::assinar(&par_loja, &par_conta, conta, &loja_id, &computador, &agora));
            if !RegistroPlano::calcular(&raiz, &estado, std::slice::from_ref(&a), &[]).autorizada(&computador.chave) {
                return Err(Erro::Interno("a aprovação deste computador não confere".into()));
            }
            Some((a, id))
        }
        None => None,
    };
    if guardado::fixar_raiz(conn, &raiz)? != guardado::Fixacao::Fixada {
        return Err(Erro::Interno("a linha-raiz da loja nova não ficou guardada".into()));
    }
    guardado::guardar_criacao(conn, &criacao)?;
    guardado::guardar_evento(conn, &evento)?;
    // A ficha nova já recebe a data que a restauração calcularia. A da fase B ainda usa a senha da própria linha.
    if crate::usuarios::tem_conta_de_gerente(conn, usuario_id)? {
        guardado::refazer_usuarios(conn, &estado)?;
    }
    if let Some((a, id)) = aprovacao {
        guardado::guardar_aprovacao(conn, &a)?;
        config::gravar(conn, "p4_chave_publica", &hex(&id.identidade.publica()))?;
        config::gravar(conn, "p4_cofre_sistema", if id.cofre_sistema { "1" } else { "0" })?;
    }
    // 010 (T020, P5; desenho A §10.4): a loja nasce com o item `livres` de geração 1, sem ações livres (tudo só do
    // gerente), na mesma transação e na mesma abertura do pacote.
    let livres = crate::troca::protocolo4::registro_plano::Livres::assinar(
        &par_loja,
        &par_conta,
        conta,
        &loja_id,
        1,
        Vec::new(),
        &agora,
    );
    guardado::aplicar_livres(conn, &raiz, &estado, std::slice::from_ref(&livres))?;
    if guardado::livres(conn, &raiz, &estado)?.as_ref() != Some(&livres) {
        return Err(Erro::Interno("o ajuste inicial das ações livres não confere".into()));
    }
    Ok(LojaCriada { loja_id, conta, codigo })
}

pub(crate) fn sem_usuarios(conn: &Connection) -> Resultado<bool> {
    Ok(crate::usuarios::quantidade(conn)? == 0)
}

/// Os campos que vão em cada pedido e resposta da troca.
pub fn campos(conn: &Connection) -> Resultado<(String, bool)> {
    Ok((id(conn)?, sem_usuarios(conn)?))
}

/// O que fazer com o outro caixa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decisao {
    /// A mesma loja: troca.
    Aceita,
    /// Um dos dois é um caixa novo (sem usuários): ele só recebe; o que ele tiver não é aplicado por ninguém, e ele
    /// não entrega nada.
    NadaAReceber,
}

/// Decide a troca com o outro caixa, pelo que ele mandou (`mensagem`, o pedido ou a resposta). `sou_quem_pede`: este
/// caixa está puxando (vai aplicar o que vier).
///
/// T006b (P5): a loja já foi conferida antes (o canal só aceita as chaves do registro, e a 1ª mensagem leva o resumo
/// da linha-raiz): aqui fica só a regra do caixa novo (FALHA-01). Um caixa novo, entrando na loja, só recebe; um caixa
/// da loja não aplica nada de um caixa novo.
pub fn decidir(conn: &Connection, mensagem: &Value, sou_quem_pede: bool) -> Resultado<Decisao> {
    let ele_novo = mensagem["novo"].as_bool().unwrap_or(false);
    if sem_usuarios(conn)? {
        // Este caixa está entrando: ele recebe do caixa da loja; um outro caixa novo não é fonte de nada, e quem pede
        // daqui não recebe nada (este caixa não tem dado próprio).
        return Ok(if ele_novo || !sou_quem_pede { Decisao::NadaAReceber } else { Decisao::Aceita });
    }
    // O outro é um caixa novo: ele recebe; o que ele tiver não é aplicado aqui.
    Ok(if ele_novo && sou_quem_pede { Decisao::NadaAReceber } else { Decisao::Aceita })
}

/// 010 (T006a, P7; H5): texto da recusa da troca com um computador de outra loja (a linha-raiz é outra).
pub const TEXTO_COMPUTADOR_DE_OUTRA_LOJA: &str =
    "Este computador é de outra loja: a troca de dados com ele foi recusada, e nada foi misturado.";
/// 010 (T009, P4; B-11 da revisão 16): o texto quando o outro computador recusou a troca e este não tem a linha-raiz
/// (perdeu o registro da loja): o motivo não é "outra loja", e o outro não tem como saber disso.
pub const TEXTO_SEM_O_REGISTRO_DA_LOJA: &str =
    "Este computador não tem o registro da loja, então os outros caixas não \
     o reconhecem e recusaram a troca de dados. Os dados dele não foram mexidos. Fale com o suporte do Rustinho.";

/// 010 (T006a, P7; H5): o resumo da linha-raiz deste computador, em hexadecimal, para a 1ª mensagem da troca (`None`
/// sem linha-raiz).
pub fn resumo_da_raiz(conn: &Connection) -> Resultado<Option<String>> {
    Ok(crate::troca::protocolo4::guardado::raiz(conn)?.map(|lr| crate::troca::protocolo4::hex(&lr.resumo())))
}

/// 010 (T006a, P7; I5): o anúncio de um computador com a mesma loja e outra linha-raiz. Vira aviso no máximo uma vez
/// por dia (categoria ATENÇÃO, `origem` = "anuncio"), e nunca por cima de uma recusa de verdade (B-4 da revisão 18).
pub fn anotar_outra_loja_pelo_anuncio(conn: &Connection, endereco: &str) -> Resultado<()> {
    let antes: Option<Value> = config::ler(conn, OUTRA_LOJA)?.and_then(|t| serde_json::from_str(&t).ok());
    if let Some(a) = &antes {
        let dias: f64 = conn
            .query_row("SELECT julianday('now') - julianday(?1)", [a["quando"].as_str()], |l| {
                l.get::<_, Option<f64>>(0)
            })?
            .unwrap_or(f64::MAX);
        let do_anuncio = a["origem"].as_str() == Some("anuncio");
        // B-4 da revisão 18 e N-1 da revisão 21: o anúncio (que qualquer computador da rede pode mandar) não sobrescreve
        // a recusa de uma tentativa de troca de verdade enquanto ela ainda vale para o aviso; depois, ela já saiu do
        // Início e não bloqueia mais. Do anúncio, no máximo um por dia.
        if (!do_anuncio && dias <= DIAS_DO_AVISO) || (do_anuncio && dias < 1.0) {
            return Ok(());
        }
    }
    crate::registro::anotar(&format!("troca de dados: anúncio de um computador de outra loja ({endereco})"));
    config::gravar(
        conn,
        OUTRA_LOJA,
        &json!({ "nome": "", "endereco": endereco, "quando": tempo::agora(), "origem": "anuncio" }).to_string(),
    )
}

/// Anota a recusa (para o aviso do Início e o registro).
pub fn anotar_outra_loja(conn: &Connection, nome: &str, endereco: &str) -> Resultado<()> {
    let antes: Option<Value> = config::ler(conn, OUTRA_LOJA)?.and_then(|t| serde_json::from_str(&t).ok());
    let agora = tempo::agora();
    // Não regrava a cada poucos segundos (a troca tenta de novo sozinha).
    let recente = antes.as_ref().is_some_and(|a| {
        a["nome"].as_str() == Some(nome) && a["endereco"].as_str() == Some(endereco) && {
            let q: f64 = conn
                .query_row(
                    "SELECT (julianday(?1) - julianday(?2)) * 86400",
                    params![agora, a["quando"].as_str()],
                    |l| l.get::<_, Option<f64>>(0),
                )
                .ok()
                .flatten()
                .unwrap_or(f64::MAX);
            q < 60.0
        }
    });
    if recente {
        return Ok(());
    }
    if antes.is_none() {
        crate::registro::anotar(&format!("troca de dados recusada: caixa de outra loja ({endereco})"));
    }
    let nome: String = nome.chars().take(60).collect();
    config::gravar(
        conn,
        OUTRA_LOJA,
        &json!({ "nome": nome, "endereco": endereco, "quando": agora, "origem": "troca" }).to_string(),
    )?;
    Ok(())
}

/// 010 (T006a, P7; I5): a recusa recente veio só de um anúncio (e não de uma tentativa de troca)?
pub fn ultima_recusa_pelo_anuncio(conn: &Connection) -> Resultado<bool> {
    Ok(config::ler(conn, OUTRA_LOJA)?
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .is_some_and(|v| v["origem"].as_str() == Some("anuncio")))
}

/// Recusa recente por ser de outra loja: (nome do outro caixa, endereço, quando).
pub fn ultima_recusa(conn: &Connection) -> Resultado<Option<(String, String, String)>> {
    let Some(v) = config::ler(conn, OUTRA_LOJA)?.and_then(|t| serde_json::from_str::<Value>(&t).ok()) else {
        return Ok(None);
    };
    let quando = v["quando"].as_str().unwrap_or_default().to_string();
    let dias: f64 = conn
        .query_row("SELECT julianday('now') - julianday(?1)", [&quando], |l| l.get::<_, Option<f64>>(0))?
        .unwrap_or(f64::MAX);
    if dias > DIAS_DO_AVISO {
        return Ok(None);
    }
    Ok(Some((
        v["nome"].as_str().unwrap_or_default().to_string(),
        v["endereco"].as_str().unwrap_or_default().to_string(),
        quando,
    )))
}

// ---------------------------------------------------------------------------
// Entrar numa loja que já existe.
// ---------------------------------------------------------------------------

/// Simula a marca de uma entrada interrompida. Os convites atuais gravam a linha-raiz.
#[cfg(test)]
pub(crate) fn comecar_juncao(conn: &Connection) -> Resultado<()> {
    config::gravar(conn, MARCA_JUNCAO, &tempo::agora())
}

/// Recebeu alguma alteração de outro caixa.
pub fn recebeu_de_outro(conn: &Connection) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM alteracao
                         WHERE dispositivo <> COALESCE((SELECT valor FROM config WHERE chave = 'dispositivo_id'), ''))",
        [],
        |l| l.get(0),
    )?)
}

/// Está no meio de uma entrada numa loja (sem usuários ainda): marca da
/// junção, ou dados que vieram de outro caixa.
pub fn juntando(conn: &Connection) -> Resultado<bool> {
    // 010 (T006a, P4; G3, H4): a linha-raiz fixada também diz que este computador está entrando numa loja (a entrada
    // pelo convite da Beta, mesmo antes de chegar qualquer dado), ao lado da marca da junção e do que veio de outro
    // caixa. (T006b, P5: a loja escolhida de antes, `juntar_alvo`, saiu; um banco 0.9.18 nem abre na Beta.)
    Ok(sem_usuarios(conn)?
        && (config::ler(conn, MARCA_JUNCAO)?.is_some()
            || crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?
            || recebeu_de_outro(conn)?))
}
