//! Identidade da loja e entrada de um caixa numa loja (FALHA-01 da auditoria
//! da 0.9.15).
//!
//! Até a 0.9.15 a loja não tinha identidade: dois caixas eram "da mesma loja"
//! só por conhecerem a mesma senha da rede. Duas lojas criadas separadamente
//! com a mesma senha se fundiam pela troca de dados (gerentes somados, faixas
//! de códigos cruzadas). Aqui:
//!
//! - A loja ganha um identificador (`loja_id`), criado na primeira tela e
//!   replicado como as outras configurações da loja (`sync::CONFIG_DA_LOJA`).
//!   Banco de antes, sem identificador: o caixa que distribui as faixas de
//!   códigos (um só por loja) cria ao abrir; os outros recebem pela troca.
//! - Cada pedido e cada resposta da troca levam dois campos a mais, `loja` e
//!   `novo` (sem usuários). O protocolo continua o 3 (campos a mais são
//!   ignorados por quem não conhece; o recurso "loja-v1" diz que o caixa
//!   confere a loja).
//! - Antes de entregar ou de aplicar qualquer alteração, cada lado decide
//!   (`decidir`): mesma loja, caixa novo entrando, ou caixa com quem já trocou
//!   dados de verdade → troca; senão → recusa, com aviso no Início. Um banco
//!   copiado (registrado como caixa novo) ou restaurado leva a mesma
//!   identidade; divergência por falta de rede não muda a identidade.
//! - Um caixa novo (sem usuários) só **recebe**: o que ele tiver não é
//!   aplicado por ninguém. A senha da rede deixa um caixa novo receber a loja;
//!   não deixa ninguém introduzir um gerente nela.
//!
//! O que fica para a etapa D1 (`docs/SIMULTANEIDADE-requisitos.md`): o gerente
//! da loja existente aprovar a entrada de cada caixa novo, com chaves por
//! computador. Até lá, quem tem a senha da rede e um banco sem usuários
//! recebe os dados da loja (como antes).

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{config, sync, tempo};

/// Configuração da loja com a identidade (vai para todos os caixas).
pub const CHAVE: &str = "loja_id";
/// Recurso da troca de dados: este caixa confere a loja.
pub const RECURSO: &str = "loja-v1";
/// Marca deste computador: começou a entrar numa loja (a entrada pelo convite; T006b, D15: o `sync_juntar` saiu).
const MARCA_JUNCAO: &str = "juntar_tentativa";
/// Marca deste computador: a loja escolhida na entrada (a do primeiro caixa
/// de quem este recebeu), em JSON `{loja, origem}`. Enquanto este caixa não
/// tem usuários (e enquanto a identidade da loja não chegou), só essa loja
/// entrega dados para ele.
const MARCA_ALVO: &str = "juntar_alvo";
/// Marca deste computador: com este caixa a troca já foi aceita.
const PREFIXO_PAR: &str = "loja_par:";
/// Última recusa por ser de outra loja (JSON), para o aviso do Início.
/// Chave da última recusa de um computador de outra loja (aviso crítico do Início).
pub const OUTRA_LOJA: &str = "sync_outra_loja";
/// Por quantos dias o aviso continua depois da última tentativa.
const DIAS_DO_AVISO: f64 = 7.0;

pub const TEXTO_RECUSA_AQUI: &str =
    "Esse computador é de outra loja (foi configurado separadamente). Para não misturar \
     as duas lojas, a troca de dados com ele foi recusada. Se ele devia ser um caixa desta loja, ele precisa entrar \
     pela opção \"Entrar numa loja que já existe\", com o banco vazio.";
pub const TEXTO_RECUSA_LA: &str = "Este computador é de outra loja para o caixa procurado. Para não misturar as duas \
     lojas, a troca de dados foi recusada.";

/// Identidade da loja ("" = este banco ainda não tem). 010 (T005 P3, H7): com a linha-raiz, o `loja_id` vem só dela
/// (a assinada pela chave da loja); sem ela (uma loja de teste ainda pelo ingresso de antes), da `config`, até a
/// T006b tirar esse caminho.
pub fn id(conn: &Connection) -> Resultado<String> {
    if let Some(raiz) = crate::troca::protocolo4::guardado::raiz(conn)? {
        return Ok(raiz.loja_id);
    }
    Ok(config::ler(conn, CHAVE)?.unwrap_or_default().trim().to_string())
}

/// Loja nova (primeira tela): cria a identidade, se ainda não tem.
pub fn criar(conn: &Connection) -> Resultado<String> {
    let atual = id(conn)?;
    if !atual.is_empty() {
        return Ok(atual);
    }
    let novo = tempo::novo_id();
    config::gravar(conn, CHAVE, &novo)?;
    Ok(novo)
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
/// `loja_id` também vai para a `config` (o caminho antigo o lê até a T006b; H7).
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
    config::gravar(conn, CHAVE, &loja_id)?;
    if let Some((a, id)) = aprovacao {
        guardado::guardar_aprovacao(conn, &a)?;
        config::gravar(conn, "p4_chave_publica", &hex(&id.identidade.publica()))?;
        config::gravar(conn, "p4_cofre_sistema", if id.cofre_sistema { "1" } else { "0" })?;
    }
    Ok(LojaCriada { loja_id, conta, codigo })
}

fn sem_usuarios(conn: &Connection) -> Resultado<bool> {
    Ok(crate::usuarios::quantidade(conn)? == 0)
}

/// Os campos que vão em cada pedido e resposta da troca.
pub fn campos(conn: &Connection) -> Resultado<(String, bool)> {
    Ok((id(conn)?, sem_usuarios(conn)?))
}

/// O que fazer com o outro caixa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decisao {
    /// A mesma loja (ou caixa novo entrando): troca.
    Aceita,
    /// O outro é um caixa novo (sem usuários): não tem nada que valha
    /// aplicar aqui; ele é que recebe.
    NadaAReceber,
    /// Outra loja: não entrega nem aplica nada.
    Recusa,
}

/// Decide a troca com o caixa `outro`, pelo que ele mandou (`mensagem`, o
/// pedido ou a resposta). `sou_quem_pede`: este caixa está puxando (vai
/// aplicar o que vier).
pub fn decidir(conn: &Connection, outro: &str, mensagem: &Value, sou_quem_pede: bool) -> Resultado<Decisao> {
    let dele = mensagem["loja"].as_str().unwrap_or_default().trim().to_string();
    let ele_novo = mensagem["novo"].as_bool().unwrap_or(false);
    // Este caixa não tem usuários: está entrando numa loja. Ele só recebe, e
    // só da loja escolhida: a do primeiro caixa de quem aceitou receber
    // (fixada aqui, antes de aplicar qualquer coisa, e guardada só neste
    // computador). Os lotes chegam aos poucos; até o usuário e a identidade
    // da loja chegarem, a escolha é que impede de misturar outra loja com a
    // mesma senha da rede (complemento da FALHA-01).
    if sem_usuarios(conn)? {
        // Outro caixa sem usuários não é a fonte de loja nenhuma.
        if ele_novo {
            return Ok(Decisao::NadaAReceber);
        }
        let Some(alvo) = alvo(conn)? else {
            if !sou_quem_pede {
                // Quem pede daqui não recebe nada (este caixa não tem dado próprio).
                return Ok(Decisao::NadaAReceber);
            }
            fixar_alvo(conn, &dele, outro)?;
            return Ok(Decisao::Aceita);
        };
        let mesma = if !alvo.loja.is_empty() && !dele.is_empty() {
            alvo.loja == dele
        } else {
            // Um dos lados sem identidade (loja de antes da 0.9.15): só a
            // mesma origem de antes.
            !alvo.origem.is_empty() && alvo.origem == outro
        };
        if !mesma {
            return Ok(Decisao::Recusa);
        }
        if !sou_quem_pede {
            return Ok(Decisao::NadaAReceber);
        }
        if alvo.loja.is_empty() && !dele.is_empty() {
            // A loja escolhida passou a ter identidade: completa a escolha.
            fixar_alvo(conn, &dele, &alvo.origem)?;
        }
        return Ok(Decisao::Aceita);
    }
    // O outro é um caixa novo: ele recebe; o que ele tiver não é aplicado aqui.
    if ele_novo {
        return Ok(if sou_quem_pede { Decisao::NadaAReceber } else { Decisao::Aceita });
    }
    // A identidade da loja ainda não chegou (o caixa acabou de entrar): vale
    // a loja escolhida na entrada.
    let minha = match id(conn)? {
        m if !m.is_empty() => m,
        _ => alvo(conn)?.map(|a| a.loja).unwrap_or_default(),
    };
    let (puxou_dele, confirmado) = ja_trocou(conn, outro)?;
    if !minha.is_empty() && !dele.is_empty() {
        if minha == dele {
            return Ok(Decisao::Aceita);
        }
        // Identidades diferentes: só vale se os dois já trocavam dados de
        // verdade antes (lojas que já estavam juntas antes desta versão; a
        // configuração replicada faz as duas identidades virarem uma).
        return Ok(if puxou_dele { Decisao::Aceita } else { Decisao::Recusa });
    }
    // Um dos dois (ou os dois) sem identidade: banco de antes desta versão.
    // Só com quem já trocou dados (inclusive alterações dele já aplicadas
    // aqui, de antes desta versão).
    Ok(if puxou_dele || confirmado || tem_alteracao_dele(conn, outro)? { Decisao::Aceita } else { Decisao::Recusa })
}

/// A loja escolhida na entrada: (identidade, caixa de origem).
struct Alvo {
    loja: String,
    origem: String,
}

fn alvo(conn: &Connection) -> Resultado<Option<Alvo>> {
    if let Some(v) = config::ler(conn, MARCA_ALVO)?.and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        return Ok(Some(Alvo {
            loja: v["loja"].as_str().unwrap_or_default().to_string(),
            origem: v["origem"].as_str().unwrap_or_default().to_string(),
        }));
    }
    // Entrada começada antes desta correção, com a identidade já recebida.
    let minha = id(conn)?;
    Ok((!minha.is_empty()).then_some(Alvo { loja: minha, origem: String::new() }))
}

/// A loja escolhida na entrada (`""` se não há): enquanto a identidade da loja não
/// chega pela troca, é a loja deste caixa novo (protocolo 4, T009).
pub fn da_entrada(conn: &Connection) -> Resultado<String> {
    Ok(alvo(conn)?.map(|a| a.loja).unwrap_or_default())
}

/// Protocolo 4 (T009): o caixa novo foi aprovado na loja `loja` pelo convite. A
/// entrada fica marcada e a loja escolhida, como na entrada de antes (FALHA-01):
/// só essa loja entrega dados para ele.
pub fn fixar_entrada_aprovada(conn: &Connection, loja: &str) -> Resultado<()> {
    comecar_juncao(conn)?;
    fixar_alvo(conn, loja, "")
}

fn fixar_alvo(conn: &Connection, loja: &str, origem: &str) -> Resultado<()> {
    if loja.is_empty() {
        crate::registro::anotar("entrada na loja: loja escolhida (caixa de antes da identidade da loja)");
    }
    config::gravar(conn, MARCA_ALVO, &json!({ "loja": loja, "origem": origem }).to_string())
}

/// Este banco já tem alterações feitas pelo caixa `outro`.
fn tem_alteracao_dele(conn: &Connection, outro: &str) -> Resultado<bool> {
    if outro.is_empty() {
        return Ok(false);
    }
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM alteracao WHERE dispositivo = ?1)", [outro], |l| l.get(0))?)
}

/// (este caixa já recebeu dados dele, a troca com ele já foi aceita antes)
fn ja_trocou(conn: &Connection, outro: &str) -> Resultado<(bool, bool)> {
    if outro.is_empty() {
        return Ok((false, false));
    }
    let puxou: bool = conn
        .query_row("SELECT cursor > 0 FROM sync_par WHERE dispositivo = ?1", [outro], |l| l.get(0))
        .optional()?
        .unwrap_or(false);
    let confirmado = config::ler(conn, &format!("{PREFIXO_PAR}{outro}"))?.is_some();
    Ok((puxou, confirmado))
}

/// A troca com este caixa foi aceita (fica só neste computador).
pub fn confirmar(conn: &Connection, outro: &str) -> Resultado<()> {
    if outro.is_empty() {
        return Ok(());
    }
    let chave = format!("{PREFIXO_PAR}{outro}");
    if config::ler(conn, &chave)?.is_none() {
        config::gravar(conn, &chave, &tempo::agora())?;
    }
    Ok(())
}

/// 010 (T006a, P7; H5): texto da recusa da troca com um computador de outra loja (a linha-raiz é outra).
pub const TEXTO_COMPUTADOR_DE_OUTRA_LOJA: &str =
    "Este computador é de outra loja: a troca de dados com ele foi recusada, e nada foi misturado.";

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

/// A senha da rede mudou: a recusa de antes não vale mais para o aviso.
pub fn esquecer_recusa(conn: &Connection) -> Resultado<()> {
    conn.execute("DELETE FROM config WHERE chave = ?1", [OUTRA_LOJA])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Entrar numa loja que já existe (e desistir).
// ---------------------------------------------------------------------------

/// A entrada pelo convite (`fixar_entrada_aprovada`): este computador começou a entrar numa loja.
pub fn comecar_juncao(conn: &Connection) -> Resultado<()> {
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
    // pelo convite da Beta, mesmo antes de chegar qualquer dado), ao lado das marcas de antes (um banco 0.9.18
    // meio-entrado) e do que veio de outro caixa.
    Ok(sem_usuarios(conn)?
        && (config::ler(conn, MARCA_JUNCAO)?.is_some()
            || config::ler(conn, MARCA_ALVO)?.is_some()
            || crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?
            || recebeu_de_outro(conn)?))
}

/// Desistir de entrar numa loja (o caixa ainda sem usuários): tudo o que a
/// tentativa deixou sai, numa transação só — a troca de dados desligada, a
/// senha e os endereços da rede, os caixas conhecidos, as pendências, e cada
/// registro que veio de outro caixa (o banco não tinha dado próprio). Um
/// registro de fábrica (tabela de preço, unidade, categoria...) que a outra
/// loja tenha mudado volta a ser o de fábrica. Devolve quantos registros saíram.
///
/// A4 (0.9.15): só com uma tentativa de verdade (a marca da entrada, a loja
/// escolhida ou dados de outro caixa); sem ela, não mexe em nada (repetir a
/// desistência também não). Um registro que veio de outro caixa e também foi
/// mexido aqui tem origem incerta: nada é apagado e a desistência é recusada
/// (a loja nova continua bloqueada, para a recuperação com o suporte).
/// Preferências deste computador, a identidade dele e os arquivos (backups)
/// não são tocados.
pub fn desistir_da_juncao(conn: &mut Connection) -> Resultado<usize> {
    if !sem_usuarios(conn)? {
        return Err(Erro::validacao(
            "Este caixa já está configurado (tem usuários): não há junção para desistir. Para mudar a troca de \
             dados, use Configurações.",
        ));
    }
    let marcado = config::ler(conn, MARCA_JUNCAO)?.is_some()
        || config::ler(conn, MARCA_ALVO)?.is_some()
        || crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?;
    if !marcado && !recebeu_de_outro(conn)? {
        return Ok(0);
    }
    // T075 (OPUS-D-2): a troca de dados para antes de qualquer leitura do que apagar. Uma puxada em andamento
    // termina o lote que está aplicando e sai; daqui até o fim, nenhum lote entra. Antes, ela seguia por cima
    // da limpeza e a outra loja voltava. Depois, a troca fica desligada (sem `sync_ligado` nem senha).
    let caminho = conn.path().map(std::path::PathBuf::from);
    let _parada = sync::interromper(caminho.as_deref());
    let eu = config::ler(conn, "dispositivo_id")?.unwrap_or_default();
    let incertos: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (SELECT DISTINCT a.tabela, a.chave FROM alteracao a
                                WHERE a.dispositivo <> ?1
                                  AND EXISTS (SELECT 1 FROM alteracao b
                                               WHERE b.dispositivo = ?1 AND b.tabela = a.tabela AND b.chave = a.chave))",
        [&eu],
        |l| l.get(0),
    )?;
    if incertos > 0 {
        crate::registro::anotar(&format!(
            "entrada na loja: desistência recusada ({incertos} registros de origem incerta)"
        ));
        return Err(Erro::validacao(format!(
            "Não deu para desfazer a entrada na loja: {incertos} registro(s) vieram de outro caixa e também foram \
             mexidos neste computador, e não dá para saber de quem são. Nada foi apagado. Chame o suporte para \
             recuperar este computador antes de criar uma loja nova."
        )));
    }
    let tocados: Vec<(String, String)> = conn
        .prepare("SELECT DISTINCT tabela, chave FROM alteracao WHERE dispositivo <> ?1")?
        .query_map([&eu], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    // Um banco novo, de fábrica, para pôr de volta o que era de fábrica.
    let fabrica = crate::banco::Banco::em_memoria()?;
    let tx = conn.transaction()?;
    tx.execute_batch("PRAGMA defer_foreign_keys = ON")?;
    tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    let mut saiu = 0;
    for (tabela, chave) in &tocados {
        if !sync::TABELAS.contains(&tabela.as_str()) {
            continue;
        }
        let (todas, pk) = sync::colunas_da_tabela(&tx, tabela)?;
        let valores: Vec<Value> = serde_json::from_str(chave).unwrap_or_default();
        if valores.len() != pk.len() || pk.is_empty() {
            continue;
        }
        let onde =
            pk.iter().enumerate().map(|(i, c)| format!("\"{c}\" = ?{}", i + 1)).collect::<Vec<_>>().join(" AND ");
        let args: Vec<rusqlite::types::Value> = valores.iter().map(json_para_sql).collect();
        saiu +=
            tx.execute(&format!("DELETE FROM \"{tabela}\" WHERE {onde}"), rusqlite::params_from_iter(args.iter()))?;
        if tabela == "config" {
            continue;
        }
        // De fábrica? Volta como era.
        let lista = todas.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let linha: Option<Vec<rusqlite::types::Value>> = fabrica
            .conn
            .query_row(
                &format!("SELECT {lista} FROM \"{tabela}\" WHERE {onde}"),
                rusqlite::params_from_iter(args.iter()),
                |l| (0..todas.len()).map(|i| l.get::<_, rusqlite::types::Value>(i)).collect(),
            )
            .optional()?;
        if let Some(linha) = linha {
            let marcas = (1..=todas.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
            tx.execute(
                &format!("INSERT INTO \"{tabela}\" ({lista}) VALUES ({marcas})"),
                rusqlite::params_from_iter(linha.iter()),
            )?;
        }
    }
    tx.execute("DELETE FROM alteracao WHERE dispositivo <> ?1", [&eu])?;
    for t in ["sync_par", "sync_endereco", "sync_pendencia", "sync_referencia", "sync_conflito"] {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    tx.execute(
        "DELETE FROM config WHERE chave IN ('sync_ligado', 'sync_senha', 'sync_enderecos', 'sync_pendencias',
                                            'sync_quebradas', 'sync_atrasadas', ?1, ?2, ?4)
            OR chave LIKE ?3",
        params![MARCA_JUNCAO, OUTRA_LOJA, format!("{PREFIXO_PAR}%"), MARCA_ALVO],
    )?;
    // 0.9.19 (protocolo 4): o que a entrada pelo convite deixou da loja também sai —
    // o pino da raiz e o registro de caixas e convites dela. A identidade deste
    // computador (o arquivo, fora do banco) fica: ela é deste computador, não da loja.
    for t in ["caixa_aprovado", "caixa_retirado", "p4_convite"] {
        tx.execute(&format!("DELETE FROM {t}"), [])?;
    }
    tx.execute("DELETE FROM config WHERE chave IN ('p4_raiz', 'p4_convivencia_p3_ate')", [])?;
    // 010 (T006a, P4; §6, E7): a entrada pelo convite da Beta deixou a linha-raiz e o registro da loja (as contas, as
    // aprovações e as retiradas). Saem pela exceção: os gatilhos barram o `DELETE` nessas tabelas fora dela.
    crate::dados::excecao::com_excecao(&tx, || {
        for t in ["caixa_retirada_chave", "caixa_retirada", "caixa_aprovacao", "conta_evento", "loja_raiz"] {
            tx.execute(&format!("DELETE FROM {t}"), [])?;
        }
        Ok(())
    })?;
    tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    // Faixas de códigos: o que este caixa possa ter recebido não vale mais.
    crate::faixas::nova_geracao(&tx, "desistiu de entrar na loja")?;
    config::gravar(&tx, "sync_geracao", &tempo::novo_id())?;
    // Só nos testes: uma falha no fim da limpeza (a transação inteira volta).
    #[cfg(test)]
    if config::ler(&tx, "juntar_falhar_teste")?.is_some() {
        return Err(Erro::Interno("falha simulada no meio da desistência".into()));
    }
    tx.commit()?;
    crate::registro::anotar(&format!("entrada na loja desfeita: {saiu} registros recebidos saíram"));
    Ok(saiu)
}

fn json_para_sql(v: &Value) -> rusqlite::types::Value {
    use rusqlite::types::Value as V;
    match v {
        Value::Null => V::Null,
        Value::Bool(b) => V::Integer(*b as i64),
        Value::Number(n) => n.as_i64().map(V::Integer).or_else(|| n.as_f64().map(V::Real)).unwrap_or(V::Null),
        Value::String(s) => V::Text(s.clone()),
        outro => V::Text(outro.to_string()),
    }
}
