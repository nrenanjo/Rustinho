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
//!
//! **Na Beta (010; T006b, P5):** a identidade da loja é a linha-raiz (assinada pela chave da loja), e a `config.loja_id`
//! não vale mais. A outra loja é recusada antes, no canal (a chave fora do registro) e pela linha-raiz da 1ª mensagem;
//! a [`decidir`] ficou só com a regra do caixa novo (ele só recebe, e nada dele é aplicado). A loja escolhida na
//! entrada (`juntar_alvo`) e a confirmação por caixa (`loja_par:`) saíram: a linha-raiz já diz qual é a loja.

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{config, sync, tempo};

/// Recurso da troca de dados: este caixa confere a loja.
pub const RECURSO: &str = "loja-v1";
/// Marca deste computador: começou a entrar numa loja (a entrada pelo convite; T006b, D15: o `sync_juntar` saiu).
const MARCA_JUNCAO: &str = "juntar_tentativa";
/// Marcas de antes (T006b, P5: a loja escolhida na entrada e a confirmação por caixa saíram); a desistência ainda as
/// limpa de um banco que as tenha.
const MARCA_ALVO: &str = "juntar_alvo";
const PREFIXO_PAR: &str = "loja_par:";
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

/// A senha da rede mudou: a recusa de antes não vale mais para o aviso.
pub fn esquecer_recusa(conn: &Connection) -> Resultado<()> {
    conn.execute("DELETE FROM config WHERE chave = ?1", [OUTRA_LOJA])?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Entrar numa loja que já existe (e desistir).
// ---------------------------------------------------------------------------

/// Este computador começou a entrar numa loja (a marca da junção; na Beta, a linha-raiz já diz isso).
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
    // pelo convite da Beta, mesmo antes de chegar qualquer dado), ao lado da marca da junção e do que veio de outro
    // caixa. (T006b, P5: a loja escolhida de antes, `juntar_alvo`, saiu; um banco 0.9.18 nem abre na Beta.)
    Ok(sem_usuarios(conn)?
        && (config::ler(conn, MARCA_JUNCAO)?.is_some()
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
    let marcado =
        config::ler(conn, MARCA_JUNCAO)?.is_some() || crate::troca::protocolo4::guardado::tem_linha_raiz(conn)?;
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
    // 010 (revisão 24, B3): também o que a viagem do registro de caixas anotou de cada caixa da loja (o último registro
    // visto e os itens de conta desconhecida, que davam o aviso de Início).
    tx.execute(
        "DELETE FROM config WHERE chave IN ('sync_ligado', 'sync_senha', 'sync_enderecos', 'sync_pendencias',
                                            'sync_quebradas', 'sync_atrasadas', ?1, ?2, ?4)
            OR chave LIKE ?3 OR chave LIKE 'p4_registro_visto:%' OR chave LIKE ?5",
        params![
            MARCA_JUNCAO,
            OUTRA_LOJA,
            format!("{PREFIXO_PAR}%"),
            MARCA_ALVO,
            format!("{}:%", crate::sync::CHAVE_P4_DESCONHECIDOS)
        ],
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
        // T020 (P3): e o item `livres` (a 0036).
        for t in
            ["caixa_retirada_chave", "caixa_retirada", "caixa_aprovacao", "conta_evento", "loja_livres", "loja_raiz"]
        {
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
