//! R0 da recuperação do trabalho (parecer da 0.9.19 §3; QT-1, preparado em 14/11/2026): a operação já
//! feita fica no banco, na mesma transação da própria operação.
//!
//! Antes, a lista das chaves já usadas ficava só na memória do serviço: um reinício (no Android, o Qt 6.8
//! reinicia o processo numa recriação da atividade) a apagava. Agora:
//! - a mesma chave com o mesmo pedido devolve o **resultado da primeira vez** (DR-7 (b));
//! - a mesma chave com outro pedido é **recusada** (o engano da tela aparece, em vez de ser engolido);
//! - sem linha (a operação não chegou ao `COMMIT`), a operação é feita normalmente.
//!
//! A linha entra na transação do atendente do comando (`despacho::marcar_feita`): se a transação é
//! desfeita, a marca também é. A unicidade da chave primária arbitra duas tentativas ao mesmo tempo.
//! Este módulo é o único que grava na `operacao_feita` (dono, veja `esquema`).

use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::erro::Resultado;

/// Por quantos dias a chave de uma operação feita fica guardada (DR-5: o mesmo prazo do trabalho
/// guardado; a limpeza é na abertura do banco, nunca no meio de uma operação).
pub const RETENCAO_DIAS: i64 = 30;

/// Uma operação de `NAO_REPETIR` identificada pela chave que a tela mandou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operacao {
    /// SHA-256 de (comando, chave da operação, usuário): o mesmo cálculo de antes na memória.
    pub chave: [u8; 32],
    pub comando: String,
    pub usuario_id: String,
    /// ID do trabalho enviado pela tela, independente da chave da operação.
    pub trabalho_id: String,
    /// A tela mandou o campo `trabalhoId` (mesmo vazio). Sem ele, é o contrato antigo, que só associa pela chave.
    pub trabalho_id_informado: bool,
    pub trabalho_id_invalido: bool,
    /// Versão vista pela tela; os atendentes conferem antes do COMMIT.
    pub resumo_esperado: Option<String>,
    /// SHA-256 dos dados do comando em forma canônica, sem a chave e sem senhas.
    pub pedido: [u8; 32],
    /// QT-1b: a abertura do programa em que a operação acontece (0 = nenhuma: testes, banco em memória).
    pub abertura: i64,
    /// Registro efetivamente criado quando a resposta pública não contém o ID.
    pub documento_id: Option<String>,
    /// O documento que já existia e que a operação reserva: a compra lançada, a venda devolvida.
    reserva_de: Option<String>,
    pub cliente_id: Option<String>,
    /// QT-1b: o que identifica a operação no aviso quando a resposta não diz (tipo e valor: "Sangria · R$ 5,00").
    pub resumo: String,
    /// F-09 (revisão): o pedido tem um campo de senha preenchido. A senha não entra no resumo do pedido; por isso a
    /// mesma chave com um pedido assim nunca é tomada como "a mesma operação" (seria "ok" sem trocar a senha).
    pub tem_senha: bool,
    /// A ficha foi salva sem mudar nada (peça, pessoa e OS): sem rascunho, não há o que concluir.
    pub(crate) sem_mudanca: bool,
    reservas: Option<Vec<(String, String)>>,
}

/// O que já existe no banco para a chave.
#[derive(Debug, PartialEq)]
pub enum Anterior {
    /// Nenhuma operação confirmada com essa chave: fazer.
    Nenhuma,
    /// A mesma operação já foi feita: o resultado da primeira vez.
    Mesma(Value),
    /// A chave já foi usada para outro pedido: recusar.
    Outra,
}

/// A operação a partir do comando, da chave mandada pela tela, do usuário e dos dados.
pub fn identificar(comando: &str, chave_da_tela: &str, usuario_id: &str, dados: &Value) -> Operacao {
    let mut h = Sha256::new();
    h.update(comando.as_bytes());
    h.update([0u8]);
    h.update(chave_da_tela.as_bytes());
    h.update([0u8]);
    h.update(usuario_id.as_bytes());
    let chave: [u8; 32] = h.finalize().into();
    Operacao {
        chave,
        comando: comando.to_string(),
        usuario_id: usuario_id.to_string(),
        trabalho_id: dados["trabalhoId"].as_str().unwrap_or("").trim().to_string(),
        trabalho_id_informado: dados.get("trabalhoId").is_some(),
        trabalho_id_invalido: dados
            .get("trabalhoId")
            .is_some_and(|v| v.as_str().is_none_or(|s| !s.is_empty() && s.trim().is_empty())),
        resumo_esperado: dados["resumoEsperado"].as_str().map(str::to_owned),
        pedido: pedido(dados),
        abertura: 0,
        documento_id: None,
        reserva_de: None,
        cliente_id: dados["clienteId"].as_str().map(str::to_owned),
        resumo: resumo(comando, dados),
        tem_senha: tem_senha(dados),
        sem_mudanca: false,
        reservas: None,
    }
}

/// O pedido tem algum campo de senha preenchido?
fn tem_senha(dados: &Value) -> bool {
    match dados {
        Value::Object(m) => m.iter().any(|(k, v)| {
            (k.to_lowercase().contains("senha") && v.as_str().is_some_and(|s| !s.is_empty())) || tem_senha(v)
        }),
        Value::Array(a) => a.iter().any(tem_senha),
        _ => false,
    }
}

/// F-12 (revisão): um resumo curto do pedido para o aviso, quando a resposta da operação não identifica nada
/// (movimento do caixa, cheques, transferência…): o tipo e o valor, ou a descrição. Nunca senha.
pub fn resumo(comando: &str, dados: &Value) -> String {
    let texto = |k: &str| dados[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let mut partes = Vec::new();
    if let Some(tipo) = texto("tipo").filter(|_| comando == "caixa_movimentar" || comando == "movimento_lancar") {
        let mut c = tipo.chars();
        partes.push(c.next().map(|p| p.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default());
    }
    if let Some(d) = texto("descricao").or_else(|| texto("motivo").filter(|_| comando != "caixa_movimentar")) {
        partes.push(d.chars().take(40).collect());
    }
    if let Some(v) = texto("valor") {
        let v = crate::numeros::ler_dinheiro(&v).ok().flatten().map(crate::numeros::escrever_dinheiro).unwrap_or(v);
        partes.push(format!("R$ {v}"));
    }
    partes.join(" · ")
}

/// SHA-256 dos dados em forma canônica (o `serde_json` deste projeto ordena as chaves dos objetos), sem as
/// chaves de identificação (`chaveOperacao`, `chaveTela`) e sem nenhum campo de senha (a senha do gerente
/// digitada para a operação não fica no banco, nem como resumo).
pub fn pedido(dados: &Value) -> [u8; 32] {
    fn limpar(v: &Value) -> Value {
        match v {
            Value::Object(m) => Value::Object(
                m.iter()
                    .filter(|(k, _)| {
                        let k = k.to_lowercase();
                        k != "chaveoperacao" && k != "chavetela" && !k.contains("senha")
                    })
                    .map(|(k, v)| (k.clone(), limpar(v)))
                    .collect(),
            ),
            Value::Array(a) => Value::Array(a.iter().map(limpar).collect()),
            outro => outro.clone(),
        }
    }
    Sha256::digest(limpar(dados).to_string().as_bytes()).into()
}

/// O que já existe para a operação.
pub fn consultar(conn: &Connection, op: &Operacao) -> Resultado<Anterior> {
    let linha: Option<(Vec<u8>, String)> = conn
        .query_row("SELECT pedido, resultado FROM operacao_feita WHERE chave = ?1", [&op.chave[..]], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;
    Ok(match linha {
        None => Anterior::Nenhuma,
        Some((pedido, _)) if pedido != op.pedido => Anterior::Outra,
        Some((_, resultado)) => Anterior::Mesma(serde_json::from_str(&resultado)?),
    })
}

/// Grava a operação como feita. Chamar DENTRO da transação da operação, antes do `commit`: se ela for
/// desfeita, a marca também é. Uma segunda tentativa com a mesma chave bate na chave primária e a
/// transação inteira dela é desfeita.
pub fn marcar(tx: &Connection, op: &Operacao, resultado: &Value) -> Resultado<()> {
    tx.execute(
        "INSERT INTO operacao_feita (chave, comando, usuario_id, pedido, resultado, feita_em, feita_ms, abertura, resumo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            &op.chave[..],
            op.comando,
            op.usuario_id,
            &op.pedido[..],
            resultado.to_string(),
            crate::tempo::agora(),
            agora_ms(),
            op.abertura,
            op.resumo
        ],
    )?;
    // QT-1b: a operação deixou de estar "em curso" NA MESMA transação em que foi gravada.
    tx.execute("DELETE FROM operacao_em_curso WHERE chave = ?1", [&op.chave[..]])?;
    Ok(())
}

// ------------------------------------------------------------- 016 T092: o rascunho da operação concluída

/// Os comandos que concluem o rascunho de cada tipo (`DR-7` / `REC-5`). 13/12 (a37r): a lista e a marca abaixo
/// moraram na `recuperacao`, e o `despacho` (de quem quase todo domínio depende) passou a depender dela; o núcleo
/// ganhou 12 setas em ciclo (teste `nenhum_ciclo_novo_entre_os_modulos_do_nucleo`). Aqui (este módulo só usa `erro`,
/// `numeros` e `tempo`), a marca continua na mesma transação, sem ciclo.
const TIPOS_E_COMANDOS: &[(&str, &[&str])] = &[
    ("peca", &["produto_salvar", "produto_variacao_criar"]),
    ("pessoa", &["pessoa_salvar"]),
    ("venda", &["venda_concluir", "orcamento_salvar"]),
    ("receber", &["receber_baixar", "receber_lancar"]),
    ("os", &["os_salvar", "os_rascunho_salvar"]),
    ("compra", &["compra_lancar", "compra_importar"]),
    ("devolucao", &["devolucao_gravar"]),
    ("caixa", &["caixa_fechar"]),
    // 024 T118: a queda logo depois do Cadastrar não oferece continuar o que já foi feito.
    ("importacao", &["importar_cadastros"]),
    (
        "janelinha",
        &[
            "dre_meta_salvar",
            "caixa_abrir",
            "caixa_movimentar",
            "encomenda_criar",
            "conta_loja_salvar",
            "movimento_lancar",
            "transferir",
            "pagar_lancar",
        ],
    ),
];

// Estes atendentes confirmam o efeito e chamam `marcar_feita` na mesma transação. Venda e orçamento já reservam a
// conclusão no próprio atendente. Os que podem passar de um lote da troca (recebimento, devolução, compra e OS)
// reservam antes de gravar; o fechamento do caixa manda sempre as mesmas poucas alterações. `compra_importar` confirma
// cada nota separadamente (fica para a próxima fatia).
const CONCLUSOES_ATOMICAS: &[&str] = &[
    "produto_salvar",
    "produto_variacao_criar",
    "pessoa_salvar",
    "receber_baixar",
    "receber_lancar",
    "os_salvar",
    "os_rascunho_salvar",
    "compra_lancar",
    "devolucao_gravar",
    "caixa_fechar",
    "dre_meta_salvar",
    "caixa_abrir",
    "caixa_movimentar",
    "encomenda_criar",
    "conta_loja_salvar",
    "movimento_lancar",
    "transferir",
    "pagar_lancar",
];

/// Na retomada e na conclusão, o titular pode ter incorporado a conta que criou o trabalho.
pub(crate) fn mesmo_dono(conn: &Connection, id: &str, dono: &str) -> Resultado<bool> {
    Ok(id == dono
        || conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM usuario_vinculo WHERE anterior=?1 AND principal=?2)",
            params![dono, id],
            |l| l.get::<_, bool>(0),
        )?)
}

/// Os comandos que concluem o rascunho do tipo (vazio para um tipo desconhecido).
pub fn comandos_do_tipo(tipo: &str) -> &'static [&'static str] {
    TIPOS_E_COMANDOS.iter().find(|(t, _)| *t == tipo).map(|(_, c)| *c).unwrap_or(&[])
}

/// Os tipos de rascunho que um comando conclui.
pub fn tipos_que_se_concluem() -> impl Iterator<Item = &'static str> {
    TIPOS_E_COMANDOS.iter().map(|(tipo, _)| *tipo)
}

pub fn trabalho_compartilhado(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(
             SELECT 1 FROM trabalho t
              WHERE t.id = ?1
                AND (t.pela_troca<>0 OR t.editado_fora<>0))",
        [id],
        |l| l.get(0),
    )?)
}

/// 016 T092 (análise 37, achado 1): a operação concluída marca, NA MESMA transação, o rascunho desta pessoa com a mesma
/// chave (o resumo e a resposta da primeira vez). A `operacao_feita` é de cada computador; a marca viaja com o rascunho,
/// e o outro computador da loja reconhece a operação já concluída em vez de deixar fazê-la de novo pelo "Continuar".
/// Chamada por `despacho::marcar_feita`; um comando que não conclui rascunho nenhum não acha linha e não muda nada.
pub fn marcar_rascunho_concluido(tx: &Connection, op: &Operacao, resposta: &Value) -> Resultado<()> {
    // O recebimento, a devolução, a compra e a OS já passaram por todos os controles antes do efeito.
    // Completa exatamente as linhas reservadas por esta transação.
    if let Some(linhas) = &op.reservas {
        let doc =
            resposta["id"].as_str().or(op.documento_id.as_deref()).filter(|s| !s.is_empty()).ok_or_else(|| {
                crate::erro::Erro::validacao(
                    "Não consegui confirmar o valor. Confira a conta do cliente antes de continuar.",
                )
            })?;

        for (reserva, id) in linhas {
            completar_conclusao(tx, std::slice::from_ref(reserva), doc, resposta)?;

            if !id.is_empty() {
                tx.execute(
                    "UPDATE trabalho
                        SET concluida_resumo=?1, concluida_resultado=?2
                      WHERE id=?3",
                    params![op.resumo, resposta.to_string(), id],
                )?;
            }
        }

        return Ok(());
    }

    publicar(tx, op, resposta, None)
}

pub(crate) fn reservar_recebimento(tx: &Connection, op: &mut Operacao) -> Resultado<()> {
    let mut linhas = vec![];
    publicar(tx, op, &Value::Null, Some(&mut linhas))?;
    op.reservas = Some(linhas);
    Ok(())
}

/// A mesma reserva do recebimento, para a devolução, a compra e a OS: chamar antes da primeira gravação da operação.
/// A troca de dados leva uma operação grande em mais de um lote, e a reserva vai no primeiro: o computador que só
/// recebeu uma parte já recusa concluir o mesmo rascunho. O `marcar_feita` completa a reserva no fim; se a operação
/// falhar no meio, a transação desfaz a reserva junto. Sem operação (comando sem chave), não faz nada.
pub(crate) fn reservar_antes_de_gravar(tx: &Connection, op: Option<&mut Operacao>) -> Resultado<()> {
    op.map_or(Ok(()), |op| reservar_recebimento(tx, op))
}

/// O id da reserva de um documento que já existe antes da operação começa por ele, para a procura ser pela chave da
/// tabela (que só cresce).
pub(crate) fn inicio_da_reserva(documento_id: &str) -> String {
    format!("doc-{documento_id}-")
}

/// A chave, no registro das alterações, é a da reserva de um documento?
pub(crate) fn chave_de_reserva(chave: &str) -> bool {
    chave.starts_with("[\"doc-")
}

/// O documento de uma reserva, pelo id dela (o começo, o documento e um id novo).
pub(crate) fn documento_da_reserva(id: &str) -> Option<&str> {
    let (documento, novo) = id.strip_prefix("doc-")?.split_at_checked(id.len().checked_sub(4 + 1 + ID_NOVO)?)?;
    novo.starts_with('-').then_some(documento)
}

/// O tamanho de um id novo (`tempo::novo_id`).
const ID_NOVO: usize = 36;

/// A mesma reserva, para o documento que está na lista de todos e só se conclui uma vez (a compra): outra pessoa, no
/// outro computador, não tem o rascunho de quem começou. Quem chama confere depois se outra operação já o reservou
/// (`sync::chegada`).
pub(crate) fn reservar_documento(tx: &Connection, op: Option<&mut Operacao>, documento_id: &str) -> Resultado<()> {
    let Some(op) = op else { return Ok(()) };
    op.documento_id = Some(documento_id.to_string());
    reservar_sobre(tx, Some(op), documento_id)
}

/// A mesma reserva, da operação que cria outro documento a partir deste (a devolução de uma venda): o outro computador
/// sabe de qual venda é a devolução que ainda está chegando.
pub(crate) fn reservar_sobre(tx: &Connection, op: Option<&mut Operacao>, documento_id: &str) -> Resultado<()> {
    let Some(op) = op else { return Ok(()) };
    op.reserva_de = Some(documento_id.to_string());
    reservar_recebimento(tx, op)
}

/// Os comandos que desfazem, uma vez só, um documento que está na lista de todos: a devolução, a venda, a compra.
pub(crate) const DESFAZER_DEVOLUCAO: &str = "devolucao_desfazer";
pub(crate) const CANCELAR_VENDA: &str = "venda_cancelar";
pub(crate) const ESTORNAR_COMPRA: &str = "compra_estornar";

/// A reserva da operação que desfaz um documento, com o mesmo começo das outras (veja [`inicio_da_reserva`]): chamar antes
/// da primeira gravação. Não há rascunho a concluir, então ela já nasce completa, e o `marcar_feita` não mexe nela.
pub(crate) fn reservar_desfazer(tx: &Connection, op: Option<&Operacao>, documento_id: &str) -> Resultado<()> {
    let Some(op) = op else { return Ok(()) };
    tx.execute(
        "INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
         VALUES (?1, '', ?2, ?3, ?4, ?5, ?6, json_object('id', ?5), ?7)",
        params![
            format!("{}{}", inicio_da_reserva(documento_id), crate::tempo::novo_id()),
            op.comando,
            hex_da_operacao(op),
            op.usuario_id,
            documento_id,
            op.resumo,
            crate::tempo::agora()
        ],
    )?;
    Ok(())
}

fn publicar(
    tx: &Connection,
    op: &Operacao,
    resposta: &Value,
    mut previas: Option<&mut Vec<(String, String)>>,
) -> Resultado<()> {
    let tipos: Vec<&str> =
        TIPOS_E_COMANDOS.iter().filter(|(_, cmds)| cmds.contains(&op.comando.as_str())).map(|(t, _)| *t).collect();
    // Nunca vincular uma chamada antiga (ou uma abertura sem troco) a outra anotação da pessoa.
    if tipos.is_empty() || (tipos.contains(&"janelinha") && !op.trabalho_id_informado) {
        return Ok(());
    }
    if op.trabalho_id_invalido {
        return Err(crate::erro::Erro::campo("trabalhoId", "Abra o trabalho em Rascunhos antes de confirmar."));
    }
    if let Some(esperado) = op.resumo_esperado.as_deref() {
        let atual: Option<String> = tx
            .query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [&op.trabalho_id], |l| l.get(0))
            .optional()?;
        let esperado = if esperado.is_empty() { None } else { Some(esperado) };
        if atual.as_deref() != esperado {
            return Err(crate::erro::Erro::campo(
                "resumoEsperado",
                "Este trabalho mudou. Abra a versão guardada antes de concluir.",
            ));
        }
    }
    let resultado = resposta.to_string();
    let atomica = CONCLUSOES_ATOMICAS.contains(&op.comando.as_str());
    let operacao_hex = hex_da_operacao(op);
    // O identificador do efeito é o do que foi gravado, quando a resposta o traz; dois efeitos sem rede recebem
    // identificadores distintos.
    let efeito_id = resposta["id"]
        .as_str()
        .or_else(|| resposta["compra"]["id"].as_str())
        .or_else(|| resposta["sessao"]["id"].as_str())
        .or_else(|| op.documento_id.as_deref())
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| if previas.is_some() { String::new() } else { crate::tempo::novo_id() });
    let id_da_linha = |reservando: bool| {
        let documento = op.reserva_de.as_deref().unwrap_or(&efeito_id);
        let inicio = if reservando && !documento.is_empty() { inicio_da_reserva(documento) } else { String::new() };
        format!("{inicio}{}", crate::tempo::novo_id())
    };
    for tipo in tipos {
        // Uma identidade explícita retirada nunca autoriza uma conclusão nova.
        // Sem o campo, a compatibilidade antiga usa a chave.
        let candidatos: Vec<(String, bool)> = if atomica && !op.trabalho_id.is_empty() {
            // Revisão 11, 3.7: um trabalho que passou por outro caixa só se conclui dizendo qual versão a tela viu.
            if op.resumo_esperado.is_none() {
                if trabalho_compartilhado(tx, &op.trabalho_id)? {
                    return Err(crate::erro::Erro::campo(
                        "resumoEsperado",
                        "Este trabalho também foi alterado em outro caixa. Atualize o aplicativo e abra a versão guardada antes de confirmar.",
                    ));
                }
            }
            let linha: Option<(String, String, bool)> = tx
                .query_row(
                    "SELECT tipo, usuario_id, concluida_resultado IS NOT NULL FROM trabalho WHERE id = ?1",
                    [&op.trabalho_id],
                    |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
                )
                .optional()?;
            let marcada = if let Some((tipo_da_linha, autor, marcada)) = linha {
                if tipo_da_linha != tipo {
                    return Err(crate::erro::Erro::validacao("O trabalho informado não pertence a esta operação."));
                }
                if !mesmo_dono(tx, &op.usuario_id, &autor)? {
                    let gerente_do_inativo: bool = tx.query_row(
                        "SELECT EXISTS(
                            SELECT 1 FROM usuario autor, usuario gerente
                             WHERE autor.id = ?1 AND autor.ativo = 0
                               AND gerente.id = ?2 AND gerente.ativo = 1 AND gerente.gerente = 1
                         )",
                        params![autor, op.usuario_id],
                        |l| l.get(0),
                    )?;
                    if !gerente_do_inativo {
                        return Err(crate::erro::Erro::validacao(
                            "Só o autor ou um gerente ativo pode concluir o trabalho de um usuário desativado.",
                        ));
                    }
                    if tipo == "receber" {
                        let alvo: String =
                            tx.query_row("SELECT alvo_id FROM trabalho WHERE id=?1", [&op.trabalho_id], |l| l.get(0))?;
                        let e = retratos_integros(tx, &op.trabalho_id)?
                            .into_iter()
                            .next()
                            .filter(Value::is_object)
                            .ok_or_else(|| {
                                crate::erro::Erro::campo(
                                    "trabalhoId",
                                    "Não foi possível conferir o cliente do rascunho.",
                                )
                            })?;
                        let cliente = e["lancar"]["cliente"]
                            .as_str()
                            .filter(|s| !s.is_empty())
                            .or_else(|| e["clienteId"].as_str().filter(|s| !s.is_empty()))
                            .unwrap_or(&alvo);
                        if !cliente.is_empty() && op.cliente_id.as_deref() != Some(cliente) {
                            return Err(crate::erro::Erro::campo(
                                "clienteId",
                                "O cliente mudou. Confira o trabalho nos Rascunhos.",
                            ));
                        }
                    }
                }
                marcada
            } else {
                if conclusao_do_trabalho(tx, &op.trabalho_id)?.is_none() {
                    return Err(crate::erro::Erro::campo(
                        "trabalhoId",
                        "Rascunho indisponível. Confira o que foi gravado antes de continuar.",
                    ));
                }
                false
            };
            vec![(op.trabalho_id.clone(), marcada)]
        } else if tipo == "venda" && op.trabalho_id.is_empty() {
            trabalhos_da_operacao(tx, op)?
        } else {
            let mut st = tx.prepare_cached(
                "SELECT id, chave_operacao, concluida_resultado IS NOT NULL FROM trabalho
                  WHERE usuario_id = ?1 AND tipo = ?2 AND TRIM(chave_operacao) <> ''",
            )?;
            let linhas = st.query_map(params![op.usuario_id, tipo], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
            let linhas: Vec<(String, String, bool)> = linhas.collect::<Result<_, _>>()?;
            linhas
                .into_iter()
                .filter(|(_, chave, _)| {
                    identificar(&op.comando, chave.trim(), &op.usuario_id, &Value::Null).chave == op.chave
                })
                .map(|(id, _, marcada)| (id, marcada))
                .collect()
        };
        // Revisão 11, 3.7: o contrato antigo (sem o campo trabalhoId) só se reconhece pela linha do rascunho. Retirada
        // a linha, ele não pode confirmar de novo o que já foi concluído nem operar trabalho compartilhado às cegas.
        if (atomica || tipo == "venda") && !op.trabalho_id_informado && candidatos.is_empty() {
            // A venda já passou por exigir_trabalho_livre antes da própria reserva.
            let repetida: bool = tipo != "venda"
                && tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE operacao_hex = ?1)",
                    [&operacao_hex],
                    |l| l.get(0),
                )?;
            if repetida {
                return Err(crate::erro::Erro::validacao(
                    "Este trabalho já foi concluído. Confira o que foi gravado antes de repetir.",
                ));
            }
            let compartilhado: bool = tx.query_row(
                "SELECT EXISTS(
                     SELECT 1 FROM trabalho WHERE usuario_id = ?1 AND tipo = ?2
                 )
                 OR EXISTS(
                     SELECT 1 FROM trabalho_conclusao WHERE operador_id = ?1 AND comando = ?3
                       AND trabalho_id <> ''
                 )
                 OR EXISTS(
                     SELECT 1 FROM trabalho_conclusao c
                     WHERE ?2='venda' AND c.comando IN ('venda_concluir','orcamento_salvar')
                       AND c.trabalho_id<>''
                       AND (c.operador_id=?1
                            OR c.id LIKE 'gerente-%' OR c.id LIKE 'copia-gerente-%'
                            OR EXISTS(
                                SELECT 1 FROM auditoria a
                                 WHERE a.entidade='trabalho' AND a.entidade_id=c.trabalho_id
                                   AND a.acao='trabalho.gerente_concluir'
                            )
                            OR (c.id NOT LIKE 'autor-%' AND c.id NOT LIKE 'copia-autor-%')
                            OR EXISTS(
                         SELECT 1 FROM trabalho_conclusao par
                          WHERE par.trabalho_id=c.trabalho_id AND par.documento_id=c.documento_id
                            AND par.operacao_hex<>c.operacao_hex
                            AND c.id NOT LIKE '%-chave' AND par.id NOT LIKE '%-chave'
                       ))
                 )
                 OR EXISTS(
                     SELECT 1 FROM trabalho_conclusao c
                     LEFT JOIN recebimento r ON r.id = c.documento_id
                     LEFT JOIN conta_receber d ON d.id = c.documento_id
                      WHERE ?2 = 'receber' AND c.comando = ?3 AND c.trabalho_id <> ''
                        AND COALESCE(r.cliente_id, d.cliente_id, ?4) = ?4
                 )
                 OR (
                     EXISTS(
                         SELECT 1 FROM usuario
                          WHERE id = ?1 AND ativo = 1 AND gerente = 1
                     )
                     AND (
                         EXISTS(
                             SELECT 1 FROM trabalho t
                             JOIN usuario u ON u.id = t.usuario_id
                              WHERE t.tipo = ?2 AND u.ativo = 0
                         )
                         OR EXISTS(
                             SELECT 1 FROM trabalho_conclusao
                              WHERE trabalho_id <> '' AND comando = ?3
                         )
                     )
                 )",
                params![op.usuario_id, tipo, op.comando, op.cliente_id],
                |l| l.get(0),
            )?;
            if compartilhado {
                return Err(crate::erro::Erro::campo(
                    "trabalhoId",
                    "Não foi possível conferir se este trabalho já foi concluído. Atualize o aplicativo e confira os Rascunhos antes de continuar.",
                ));
            }
        }
        if atomica
            && (op.trabalho_id_informado || !candidatos.is_empty())
            && tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE operacao_hex=?1)",
                [&operacao_hex],
                |l| l.get::<_, bool>(0),
            )?
        {
            return Err(crate::erro::Erro::validacao("Este trabalho já foi concluído. Confira os registros."));
        }

        if atomica && candidatos.is_empty() {
            if op.sem_mudanca {
                // A resposta e a chave continuam disponíveis para repetições locais.
                tx.execute("UPDATE operacao_feita SET sem_efeito=1 WHERE chave=?1", [&op.chave[..]])?;
                continue;
            }
            let reserva = id_da_linha(previas.is_some());
            if let Some(v) = previas.as_mut() {
                v.push((reserva.clone(), String::new()));
            }
            tx.execute(
                "INSERT INTO trabalho_conclusao
              (id,trabalho_id,comando,operacao_hex,operador_id,documento_id,resumo,resultado,feita_em)
              VALUES (?1,'',?2,?3,?4,?5,?6,CASE WHEN ?5='' THEN ?7 ELSE json_object('id',?5) END,?8)",
                params![
                    reserva,
                    op.comando,
                    operacao_hex,
                    op.usuario_id,
                    efeito_id,
                    op.resumo,
                    resultado,
                    crate::tempo::agora()
                ],
            )?;
        }
        for (id, ja_concluida) in candidatos {
            if tipo == "caixa"
                && tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM trabalho WHERE id=?1 AND alvo_id<>'' AND alvo_id<>?2)",
                    params![id, efeito_id],
                    |l| l.get::<_, bool>(0),
                )?
            {
                return Err(crate::erro::Erro::campo("trabalhoId", "A contagem pertence a outro caixa."));
            }
            if atomica {
                let origem = origem_do_carrinho(tx, &id)?;
                let anterior: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE trabalho_id IN (?1, ?2))",
                    params![id, origem],
                    |l| l.get(0),
                )?;
                if ja_concluida || anterior {
                    return Err(crate::erro::Erro::validacao(
                        "Este trabalho já foi concluído. Confira o que foi gravado antes de repetir.",
                    ));
                }

                if matches!(tipo, "receber" | "caixa" | "devolucao" | "compra") {
                    let autor: String =
                        tx.query_row("SELECT usuario_id FROM trabalho WHERE id=?1", [&id], |l| l.get(0))?;
                    conferir_origens(tx, &id, &autor, tipo)?;
                }
                if op.trabalho_id.is_empty() && trabalho_compartilhado(tx, &id)? {
                    return Err(crate::erro::Erro::campo("resumoEsperado", "Abra a versão guardada para confirmar."));
                }
                let reserva = id_da_linha(previas.is_some());
                if let Some(v) = previas.as_mut() {
                    v.push((reserva.clone(), id.clone()));
                }
                tx.execute(
                    "INSERT INTO trabalho_conclusao
                     (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                    params![
                        reserva,
                        // Revisão 11, 2.3.A: a identidade comum (a origem da cópia), para a trava valer nos dois sentidos.
                        &origem,
                        &op.comando,
                        &operacao_hex,
                        &op.usuario_id,
                        &efeito_id,
                        &op.resumo,
                        &resultado,
                        crate::tempo::agora()
                    ],
                )?;
            }
            if previas.is_none() && !ja_concluida {
                tx.execute(
                    "UPDATE trabalho SET concluida_resumo = ?1, concluida_resultado = ?2 WHERE id = ?3",
                    params![op.resumo, resultado, id],
                )?;
            }
        }
    }
    Ok(())
}

/// 016 (B2): reconstrói as conclusões de bancos anteriores à 0040 antes da limpeza local e da primeira publicação.
/// A chave usa o autor original do trabalho; uma operação pode corresponder a vários IDs guardados. Idempotente.
pub fn reconciliar_antigas(tx: &Connection) -> Resultado<usize> {
    let trabalhos: Vec<(String, String, String, String)> = tx
        .prepare("SELECT id, tipo, chave_operacao, usuario_id FROM trabalho WHERE tipo='venda' OR TRIM(chave_operacao) <> ''")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    // A operação antiga pertence a quem a executou, inclusive um gerente que terminou o trabalho de outra pessoa.
    let operadores: Vec<String> = tx
        .prepare("SELECT DISTINCT usuario_id FROM operacao_feita")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut inseridas = 0;
    for (id, tipo, chave, autor) in trabalhos {
        for &comando in comandos_do_tipo(&tipo) {
            if VARIAS_TRANSACOES.contains(&comando) {
                continue;
            }
            let mut chaves = std::collections::BTreeSet::new();
            if !chave.trim().is_empty() {
                chaves.insert(chave.trim().to_owned());
            }
            if tipo == "venda" {
                let campo = if comando == "orcamento_salvar" { "chaveOrcamento" } else { "chaveVenda" };
                for e in retratos_integros(tx, &id)?.into_iter().filter(Value::is_object) {
                    if let Some(k) = e[campo].as_str().map(str::trim).filter(|k| !k.is_empty()) {
                        chaves.insert(k.to_owned());
                    }
                }
            }
            for chave in chaves {
                for operador in &operadores {
                    let op = identificar(comando, chave.trim(), operador, &Value::Null);
                    let feita: Option<(String, String, String)> = tx
                        .query_row(
                            "SELECT resultado, resumo, feita_em FROM operacao_feita WHERE chave = ?1 AND sem_efeito=0",
                            [&op.chave[..]],
                            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
                        )
                        .optional()?;
                    let Some((resultado, resumo, feita_em)) = feita else { continue };
                    let documento_id = serde_json::from_str::<Value>(&resultado)
                        .ok()
                        .and_then(|resposta| {
                            resposta["id"]
                                .as_str()
                                .or_else(|| resposta["compra"]["id"].as_str())
                                .or_else(|| resposta["sessao"]["id"].as_str())
                                .map(str::to_owned)
                        })
                        .unwrap_or_default();
                    let hex = hex_da_operacao(&op);
                    let origem = origem_do_carrinho(tx, &id)?;
                    inseridas += tx.execute(
                        "INSERT INTO trabalho_conclusao
                     (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                     SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9
                      WHERE NOT EXISTS
                        (SELECT 1 FROM trabalho_conclusao WHERE trabalho_id = ?2 AND operacao_hex = ?4)",
                        params![
                            {
                                let id_novo = crate::tempo::novo_id();
                                let prefixo = if origem != id { "copia-" } else { "" };
                                let gerente = if tipo == "venda" && &autor != operador {
                                    "gerente-"
                                } else if tipo == "venda" {
                                    "autor-"
                                } else {
                                    ""
                                };
                                format!("{prefixo}{gerente}{id_novo}")
                            },
                            origem,
                            comando,
                            hex,
                            operador,
                            documento_id,
                            resumo,
                            resultado,
                            feita_em
                        ],
                    )?;
                }
            }
        }
    }

    // Sem documento identificável, conserva a identidade.
    // Documentos históricos diferentes continuam distinguíveis.
    inseridas += tx.execute(
        "WITH antigas AS (
            SELECT o.*, lower(hex(o.chave)) AS h,
              CASE WHEN json_valid(o.resultado) THEN
                coalesce(
                    json_extract(o.resultado,'$.id'),
                    json_extract(o.resultado,'$.compra.id'),
                    json_extract(o.resultado,'$.sessao.id'),
                    ''
                )
              ELSE '' END AS doc
            FROM (SELECT * FROM operacao_feita WHERE sem_efeito=0) o
            WHERE o.comando IN ('venda_concluir','orcamento_salvar')
               OR o.comando IN (SELECT value FROM json_each(?1))
         )
         INSERT OR IGNORE INTO trabalho_conclusao
              (id,trabalho_id,comando,operacao_hex,operador_id,
               documento_id,resumo,resultado,feita_em)
         SELECT 'hist-'||h||'-'||doc,'',comando,h,usuario_id,
                doc,coalesce(resumo,''),CASE WHEN doc='' THEN 'null' ELSE json_object('id',doc) END,feita_em
           FROM antigas a
          WHERE NOT EXISTS(
              SELECT 1 FROM trabalho_conclusao c
               WHERE c.operacao_hex=a.h
                 AND (a.doc='' OR c.documento_id=a.doc)
          )",
        [serde_json::to_string(CONCLUSOES_ATOMICAS)?],
    )?;
    Ok(inseridas)
}

/// Identidade estável da operação, independente do usuário que abriu o trabalho.
fn hex_da_operacao(op: &Operacao) -> String {
    op.chave.iter().map(|b| format!("{b:02x}")).collect()
}

fn trabalhos_da_operacao(conn: &Connection, op: &Operacao) -> Resultado<Vec<(String, bool)>> {
    let mut st = conn.prepare(
        "SELECT id,concluida_resultado IS NOT NULL FROM trabalho
                 WHERE usuario_id=?1 AND tipo='venda'",
    )?;
    let mut achados = Vec::new();
    for l in st.query_map([&op.usuario_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, bool>(1)?)))? {
        let (id, marcada) = l?;
        if identidades_do_autor(conn, &id)?
            .iter()
            .any(|(cmd, _, hex)| *cmd == op.comando.as_str() && *hex == hex_da_operacao(op))
        {
            achados.push((id, marcada));
        }
    }
    Ok(achados)
}

/// O trabalho de origem escrito no próprio ID da cópia: "versao:<origem>:<id>", também em cópia de cópia
/// ("versao:versao:<origem>:<a>:<b>"). Um ID sem o prefixo (ou sem origem depois dele) é a própria raiz. Vale mesmo
/// quando a linha da cópia já saiu do banco: a conclusão do trabalho continua achada pelo ID que a tela tem.
pub fn raiz_do_trabalho(trabalho_id: &str) -> &str {
    let mut resto = trabalho_id;
    while let Some(depois) = resto.strip_prefix("versao:") {
        resto = depois;
    }
    if resto.len() == trabalho_id.len() {
        return trabalho_id;
    }
    let raiz = resto.split_once(':').map_or(resto, |(raiz, _)| raiz);
    if raiz.trim().is_empty() {
        trabalho_id
    } else {
        raiz
    }
}

/// Revisão 12, 2.3.A.2: a origem já guardada deste trabalho. Lê só as versões íntegras (o SHA-256 bate), a atual
/// antes da anterior, e, sem elas, a origem escrita no ID da cópia. Nada legível: `None`.
fn retratos_integros(conn: &Connection, id: &str) -> Resultado<Vec<Value>> {
    let linha: Option<(String, String, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT estado_json, resumo_sha256, estado_anterior_json, resumo_anterior_sha256 FROM trabalho WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?;

    let mut versoes: Vec<(String, Option<String>)> = Vec::new();
    if let Some((atual, sha, anterior, sha_anterior)) = linha {
        versoes.push((atual, Some(sha)));
        if let Some(anterior) = anterior {
            versoes.push((anterior, sha_anterior));
        }
    }
    Ok(versoes
        .into_iter()
        .filter(|(retrato, sha)| {
            sha.as_deref()
                == Some(
                    Sha256::digest(retrato.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>().as_str(),
                )
        })
        .filter_map(|(retrato, _)| serde_json::from_str::<Value>(&retrato).ok())
        .collect())
}

pub(crate) fn origem_guardada(conn: &Connection, id: &str) -> Resultado<Option<String>> {
    let da_versao = retratos_integros(conn, id)?
        .into_iter()
        .find_map(|v| v["origemTrabalhoId"].as_str().map(str::trim).filter(|o| !o.is_empty()).map(str::to_owned));
    let pelo_id = Some(raiz_do_trabalho(id)).filter(|raiz| *raiz != id).map(str::to_owned);
    if da_versao.is_none() && !id.is_empty() {
        let retirada: Option<String> = conn
            .query_row(
                "SELECT min(raiz) FROM trabalho_linhagem
            WHERE trabalho_id=?1 AND retirada=1
              AND NOT EXISTS(SELECT 1 FROM trabalho WHERE id=?1)
            HAVING count(DISTINCT raiz)=1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if retirada.is_some() {
            return Ok(retirada);
        }
    }
    Ok(da_versao.or(pelo_id))
}

pub(crate) fn conferir_origens(tx: &Connection, inicio: &str, autor: &str, tipo: &str) -> Resultado<()> {
    use crate::erro::Erro;
    if !matches!(tipo, "receber" | "caixa" | "devolucao" | "compra") {
        return Ok(());
    }
    let mut id = inicio.trim().to_owned();
    let mut autor = autor.to_owned();
    let mut vistos = std::collections::HashSet::new();
    let mut primeiro = true;
    loop {
        // 024 T005 (N14): a anotação do gerente parte do trabalho de um usuário desativado, conferido quando ela nasceu
        // (o histórico diz). Dali para trás, as origens são do usuário. Só no passo que sai de um rascunho do gerente: um
        // trabalho novo que aponta direto para o original não é a anotação e é recusado.
        if !primeiro {
            if let Some(outro) = dono_do_que_o_gerente_anotou(tx, &id, &autor)? {
                autor = outro;
            }
        }
        primeiro = false;
        if !vistos.insert(id.clone()) {
            return Err(Erro::campo(
                "trabalhoId",
                "Não consegui abrir esta cópia. Em Rascunhos, escolha outra versão.",
            ));
        }
        if !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho WHERE id=?1 AND usuario_id=?2
                  AND tipo=?3 AND conflito_origem=0
                  AND (pela_troca<>0 OR dispositivo_origem=(
                    SELECT valor FROM config WHERE chave='dispositivo_id')))
            OR (NOT EXISTS(SELECT 1 FROM trabalho WHERE id=?1)
                AND EXISTS(SELECT 1 FROM trabalho_linhagem
                    WHERE trabalho_id=?1 AND usuario_id=?2 AND tipo=?3 AND retirada=1)
                AND NOT EXISTS(SELECT 1 FROM trabalho_linhagem l
                    WHERE l.trabalho_id=?1 AND (l.usuario_id<>?2 OR l.tipo<>?3
                    OR EXISTS(SELECT 1 FROM trabalho_conclusao
                              WHERE trabalho_id IN (?1,l.raiz))
                    OR EXISTS(SELECT 1 FROM json_each(l.chaves) k JOIN trabalho_conclusao z
                              ON z.operacao_hex=json_extract(k.value,'$[1]'))))
                AND (SELECT count(DISTINCT raiz) FROM trabalho_linhagem
                    WHERE trabalho_id=?1 AND retirada=1)=1)",
            params![id, autor, tipo],
            |r| r.get::<_, bool>(0),
        )? {
            return Err(Erro::campo(
                "trabalhoId",
                "Não consegui confirmar esta cópia. Abra Rascunhos e confira se o trabalho já foi concluído.",
            ));
        }
        let Some(pai) = origem_guardada(tx, &id)? else { break };
        if pai == id {
            break;
        }
        id = pai;
    }
    Ok(())
}

/// 024 T005 (N14): de quem é o trabalho `id`, se este gerente o anotou (o histórico diz).
pub(crate) fn dono_do_que_o_gerente_anotou(tx: &Connection, id: &str, gerente: &str) -> Resultado<Option<String>> {
    Ok(tx.query_row(
        "SELECT CASE WHEN EXISTS(SELECT 1 FROM auditoria
                                  WHERE entidade='trabalho' AND entidade_id=?1 AND usuario_id=?2
                                    AND acao='trabalho.gerente_anotar')
                THEN COALESCE((SELECT usuario_id FROM trabalho WHERE id=?1),
                              (SELECT usuario_id FROM trabalho_linhagem WHERE trabalho_id=?1 AND retirada=1 LIMIT 1))
                END",
        params![id, gerente],
        |l| l.get(0),
    )?)
}

pub(crate) fn origem_do_carrinho(conn: &Connection, trabalho_id: &str) -> Resultado<String> {
    let mut id = trabalho_id.to_owned();
    let mut vistos = std::collections::HashSet::new();
    while vistos.insert(id.clone()) {
        let Some(pai) = origem_guardada(conn, &id)? else { break };
        if pai == id {
            break;
        }
        id = pai;
    }
    Ok(raiz_do_trabalho(&id).to_owned())
}

/// As identidades que o autor do rascunho teria usado: (comando, autor, hex). Quem retoma o carrinho pode ser outra
/// pessoa (um gerente), e a conclusão antiga, de antes do rascunho viajar, só se reconhece pela chave do autor.
fn identidades_do_autor(tx: &Connection, trabalho_id: &str) -> Resultado<Vec<(&'static str, String, String)>> {
    let linha: Option<(String, String)> = tx
        .query_row("SELECT usuario_id,chave_operacao FROM trabalho WHERE id=?1 AND tipo='venda'", [trabalho_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;

    let Some((autor, chave)) = linha else { return Ok(vec![]) };
    let estados = retratos_integros(tx, trabalho_id)?;
    let mut identidades = Vec::new();
    for &comando in comandos_do_tipo("venda") {
        let campo = if comando == "orcamento_salvar" { "chaveOrcamento" } else { "chaveVenda" };
        let mut usadas = std::collections::BTreeSet::new();
        for c in std::iter::once(chave.as_str()).chain(estados.iter().filter_map(|e| e[campo].as_str())) {
            let c = c.trim();
            if !c.is_empty() && usadas.insert(c) {
                let hex = hex_da_operacao(&identificar(comando, c, &autor, &Value::Null));
                identidades.push((comando, autor.clone(), hex));
            }
        }
    }
    identidades.dedup();
    Ok(identidades)
}

pub(crate) fn precisa_conferir(tx: &Connection, inicio: &str) -> Resultado<bool> {
    let mut id = inicio.trim().to_string();
    let mut vistos = std::collections::HashSet::new();
    while !id.is_empty() {
        if !vistos.insert(id.clone()) {
            return Ok(true);
        }
        let marca: Option<bool> = tx
            .query_row("SELECT exige_conferencia<>0 FROM trabalho WHERE id=?1 AND tipo='venda'", [&id], |r| r.get(0))
            .optional()?;
        if marca == Some(true) {
            return Ok(true);
        }
        if marca.is_none() {
            if !tx.query_row(
                "SELECT coalesce(max(conferir),1)=0 AND count(DISTINCT raiz)=1
            FROM trabalho_linhagem WHERE trabalho_id=?1 AND tipo='venda' AND retirada=1",
                [&id],
                |r| r.get::<_, bool>(0),
            )? {
                return Ok(true);
            }
        }
        let Some(pai) = origem_guardada(tx, &id)? else { break };
        if pai == id {
            break;
        }
        id = pai;
    }
    Ok(false)
}

/// Carrinhos anteriores à atualização só podem ser usados depois da conferência em Vendas.
pub fn exigir_conferencia(tx: &Connection, trabalho_id: &str, conferido: bool) -> Resultado<()> {
    if !conferido && !trabalho_id.trim().is_empty() {
        let antigo = precisa_conferir(tx, trabalho_id)?;
        if antigo {
            return Err(crate::erro::Erro::validacao(
                "Este carrinho pode já ter sido vendido. Confira em Trocas e devoluções antes de continuar.",
            ));
        }
    }
    Ok(())
}

/// Recusa a conclusão antes de qualquer efeito financeiro. Sem trabalhoId, preserva o contrato dos clientes antigos;
/// a chave ainda é verificada contra conclusões recebidas.
pub fn exigir_trabalho_livre(
    tx: &Connection,
    trabalho_id: &str,
    operador_id: &str,
    gerente: bool,
    op: Option<&Operacao>,
) -> Resultado<()> {
    use crate::erro::Erro;
    let id = trabalho_id.trim();
    let hex = op.map(hex_da_operacao).unwrap_or_default();
    let origem = if id.is_empty() { String::new() } else { origem_do_carrinho(tx, id)? };
    let concluida: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao
          WHERE (?1 <> '' AND trabalho_id IN (?1, ?3)) OR (?2 <> '' AND operacao_hex = ?2))",
        params![id, hex, origem],
        |l| l.get(0),
    )?;
    let mut do_autor = false;
    for (_, _, hex) in familia(tx, id)? {
        do_autor |=
            tx.query_row("SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE operacao_hex = ?1)", [&hex], |l| {
                l.get::<_, bool>(0)
            })?;
    }
    if concluida || do_autor {
        return Err(Erro::validacao(
            "Este trabalho já foi concluído em outro caixa ou por outra pessoa. Confira a conclusão antes de vender de novo.",
        ));
    }
    // A marca antiga, na própria linha do rascunho, também impede a repetição.
    let marcada = if id.is_empty() {
        match op {
            Some(op) => trabalhos_da_operacao(tx, op)?.iter().any(|(_, marcada)| *marcada),
            None => false,
        }
    } else {
        tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho WHERE id = ?1 AND concluida_resultado IS NOT NULL)",
            [id],
            |l| l.get(0),
        )?
    };
    if marcada {
        return Err(Erro::validacao(
            "Este trabalho já foi concluído em outro caixa ou por outra pessoa. Confira a conclusão antes de vender de novo.",
        ));
    }
    if id.is_empty() {
        if let Some(op) = op {
            for (trab, _) in trabalhos_da_operacao(tx, op)? {
                exigir_conferencia(tx, &trab, false)?;
                if trab.trim().is_empty() {
                    return Err(Erro::campo("trabalhoId", "Abra o carrinho em Rascunhos antes de confirmar."));
                }
                exigir_trabalho_livre(tx, &trab, operador_id, gerente, Some(op))?;
                if trabalho_compartilhado(tx, &trab)? {
                    return Err(Erro::campo("resumoEsperado", "Abra o carrinho guardado antes de confirmar."));
                }
            }
        }
        return Ok(());
    }
    if op.is_none() {
        return Err(Erro::validacao("Confira em Rascunhos se este trabalho já foi concluído."));
    }

    if op.is_some_and(|o| o.resumo_esperado.is_none()) && trabalho_compartilhado(tx, id)? {
        return Err(Erro::campo("resumoEsperado", "Abra a versão guardada antes de confirmar."));
    }
    let linha: Option<(String, bool, bool)> = tx
        .query_row(
            "SELECT t.usuario_id, u.ativo = 1, t.conflito_origem <> 0
               FROM trabalho t JOIN usuario u ON u.id = t.usuario_id
              WHERE t.id = ?1 AND t.tipo = 'venda' AND t.situacao IN ('aberto', 'abandonado')",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    let Some((autor, ativo, conflito_origem)) = linha else {
        return Err(Erro::validacao("Este trabalho já não está guardado. Abra um carrinho novo."));
    };
    if conflito_origem {
        return Err(Erro::validacao("Este trabalho veio de um backup de outro computador."));
    }
    if !mesmo_dono(tx, operador_id, &autor)? {
        let gerente_ativo: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM usuario WHERE id = ?1 AND ativo = 1 AND gerente = 1)",
            [operador_id],
            |l| l.get(0),
        )?;
        if ativo || !gerente || !gerente_ativo {
            return Err(Erro::validacao(
                "Só o autor ou um gerente ativo pode concluir o trabalho de um usuário desativado.",
            ));
        }
    }
    Ok(())
}

/// A identidade viaja primeiro, inclusive quando a venda passa de um lote da troca; a própria transação desfaz a
/// reserva se a conclusão falhar. A linha fica mesmo quando o rascunho é apagado depois do COMMIT.
pub fn reservar_conclusao(tx: &Connection, trabalho_id: &str, op: Option<&Operacao>) -> Resultado<Vec<String>> {
    let Some(op) = op else {
        if trabalho_id.trim().is_empty() {
            return Ok(Vec::new());
        }
        return Err(crate::erro::Erro::validacao("Confira em Rascunhos se este trabalho já foi concluído."));
    };
    let trabalhos: Vec<String> = if trabalho_id.trim().is_empty() {
        trabalhos_da_operacao(tx, op)?.into_iter().map(|(id, _)| id).collect()
    } else {
        vec![trabalho_id.trim().to_string()]
    };

    let trabalhos = if trabalhos.is_empty() { vec![String::new()] } else { trabalhos };
    let mut reservas = Vec::new();
    for trabalho in trabalhos {
        let origem = origem_do_carrinho(tx, &trabalho)?;
        // O gerente pode concluir um carrinho sem chave da autora.
        // A reserva identifica essa situação mesmo antes da retirada.
        let por_gerente: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho WHERE id=?1 AND tipo='venda' AND usuario_id<>?2)",
            params![trabalho, op.usuario_id],
            |r| r.get(0),
        )?;
        let nova_reserva = || {
            let uuid = crate::tempo::novo_id();
            let uuid = if por_gerente { format!("gerente-{uuid}") } else { format!("autor-{uuid}") };
            if trabalho == origem {
                uuid
            } else {
                format!("copia-{uuid}")
            }
        };
        let id = nova_reserva();
        tx.execute(
            "INSERT INTO trabalho_conclusao
             (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
             VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, 'null', ?7)",
            params![id, origem, op.comando, hex_da_operacao(op), op.usuario_id, op.resumo, crate::tempo::agora()],
        )?;
        reservas.push(id);
        // Uma conclusão pode ser reconhecida por outras chaves do mesmo carrinho.
        // O comando e o operador descrevem o efeito real. O hash identifica a tentativa.
        let chaves = familia(tx, &trabalho)?;
        let mut vistas = std::collections::HashSet::from([hex_da_operacao(op)]);
        for (comando, autor, hex) in chaves {
            if !vistas.insert(hex.clone()) {
                continue;
            }
            let mut id = nova_reserva();
            if comando != op.comando || autor == op.usuario_id {
                id.push_str("-chave");
            } else {
                id.push_str("-ref");
            }
            tx.execute(
                "INSERT INTO trabalho_conclusao
                 (id, trabalho_id, comando, operacao_hex, operador_id, documento_id, resumo, resultado, feita_em)
                 VALUES (?1, ?2, ?3, ?4, ?5, '', ?6, 'null', ?7)",
                params![id, origem, op.comando, hex, op.usuario_id, op.resumo, crate::tempo::agora()],
            )?;
            reservas.push(id);
        }
    }
    Ok(reservas)
}

/// Completa as mesmas linhas depois de gravar os efeitos e montar a resposta.
pub fn completar_conclusao(
    tx: &Connection,
    reservas: &[String],
    documento_id: &str,
    resposta: &Value,
) -> Resultado<()> {
    for id in reservas {
        tx.execute(
            "UPDATE trabalho_conclusao SET documento_id=?2,resultado=CASE WHEN trabalho_id='' OR (id LIKE '%-chave' OR id LIKE '%-ref') THEN json_object('id',?2) ELSE ?3 END WHERE id=?1",
            params![id, documento_id, resposta.to_string()],
        )?;
    }
    Ok(())
}

fn primeira_conclusao(conn: &Connection, trabalho_id: &str) -> Resultado<Option<(String, String)>> {
    let origem = origem_do_carrinho(conn, trabalho_id)?;
    let linha: Option<(String, String)> = conn
        .query_row(
            "SELECT resumo, resultado FROM trabalho_conclusao
              WHERE trabalho_id IN (?1, ?2) ORDER BY (id LIKE '%-chave' OR id LIKE '%-ref'), feita_em, id LIMIT 1",
            params![trabalho_id, origem],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    Ok(linha)
}

/// T092: JSON null é uma resposta válida, inclusive no lançamento de dívida.
/// Uma resposta corrompida conserva a conclusão, mas não identifica um original preservado.
pub(crate) fn conclusao_legivel(conn: &Connection, trabalho_id: &str) -> Resultado<bool> {
    Ok(primeira_conclusao(conn, trabalho_id)?
        .is_some_and(|(_, resultado)| serde_json::from_str::<Value>(&resultado).is_ok()))
}

pub fn conclusao_do_trabalho(conn: &Connection, trabalho_id: &str) -> Resultado<Option<(String, Value)>> {
    let linha = primeira_conclusao(conn, trabalho_id)?;
    // A resposta ilegível não libera a repetição nem derruba a lista.
    Ok(linha.map(|(resumo, resultado)| (resumo, serde_json::from_str(&resultado).unwrap_or(Value::Null))))
}

// ------------------------------------------------------------- QT-1b: o aviso de fechamento inesperado

/// Comandos de várias transações (um pacote de notas grava nota por nota): se o programa caiu no meio, pode ter
/// gravado parte. No aviso, ficam como "confira", nunca como "não concluída". A lista é conferida contra o código
/// dos atendentes (teste `rev_f11_varias_transacoes_bate_com_o_codigo`): a importação de cadastros é UMA transação.
pub const VARIAS_TRANSACOES: &[&str] = &["compra_importar"];

/// Milissegundos do relógio: só a ordem e a hora no aviso. Quem decide o que entra no aviso é o número da abertura.
fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// A operação vai começar: fica registrada como "em curso" (transação própria, antes do comando). Sai na
/// mesma transação que a grava (`marcar`) ou, se o comando falhar de forma limpa, por `desistir`.
pub fn iniciar(conn: &Connection, op: &Operacao) -> Resultado<()> {
    conn.execute(
        "INSERT OR REPLACE INTO operacao_em_curso (chave, comando, usuario_id, iniciada_em, iniciada_ms, abertura, resumo)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![&op.chave[..], op.comando, op.usuario_id, crate::tempo::agora(), agora_ms(), op.abertura, op.resumo],
    )?;
    Ok(())
}

/// O comando devolveu um erro (a transação dele foi desfeita): não fica "em curso". A importação de compras só devolve
/// erro se nenhuma nota entrou; com alguma em Compras, a resposta diz quais.
pub fn desistir(conn: &Connection, op: &Operacao) -> Resultado<()> {
    conn.execute("DELETE FROM operacao_em_curso WHERE chave = ?1", [&op.chave[..]])?;
    Ok(())
}

/// Abertura do programa: ganha o próximo número (1, 2, 3…). As aberturas anteriores que não fecharam pelo caminho
/// normal (ou que tiveram erro interno) continuam guardadas até cada pessoa conferir: duas quedas seguidas não
/// apagam a primeira (F-01), e o relógio não decide nada (F-03). Devolve o número desta abertura.
pub fn abrir_sessao(conn: &Connection) -> Resultado<i64> {
    conn.execute(
        "INSERT INTO programa_abertura (numero, aberta_em, aberta_ms)
         VALUES ((SELECT COALESCE(MAX(numero), 0) + 1 FROM programa_abertura), ?1, ?2)",
        params![crate::tempo::agora(), agora_ms()],
    )?;
    Ok(conn.query_row("SELECT MAX(numero) FROM programa_abertura", [], |l| l.get(0))?)
}

/// O número da abertura que está correndo (a maior; 0 se nenhuma).
pub fn abertura_atual(conn: &Connection) -> Resultado<i64> {
    Ok(conn.query_row("SELECT COALESCE(MAX(numero), 0) FROM programa_abertura", [], |l| l.get(0))?)
}

/// Encerramento limpo (o fechar da janela, o fim do serviço). Uma abertura com erro interno não vira limpa.
pub fn fechar_sessao(conn: &Connection, abertura: i64) -> Resultado<()> {
    conn.execute("UPDATE programa_abertura SET limpa = 1 WHERE numero = ?1 AND com_erro = 0", [abertura])?;
    Ok(())
}

/// F-04 (revisão): houve um erro interno (pânico) nesta abertura. A transação foi desfeita; a operação fica "em
/// curso" (não concluída) e a abertura seguinte avisa, mesmo que esta feche pela janela.
pub fn marcar_erro(conn: &Connection, abertura: i64) -> Resultado<()> {
    conn.execute("UPDATE programa_abertura SET com_erro = 1 WHERE numero = ?1", [abertura])?;
    Ok(())
}

/// F-02 (revisão): a tela recebeu a resposta destas operações (houve outra chamada depois delas: as chamadas são
/// uma de cada vez). O que a tela já mostrou não é motivo de aviso depois de uma queda.
pub fn entregar(conn: &Connection, chaves: &[[u8; 32]]) -> Resultado<()> {
    let mut s = conn.prepare_cached("UPDATE operacao_feita SET entregue = 1 WHERE chave = ?1 AND entregue = 0")?;
    for c in chaves {
        s.execute([&c[..]])?;
    }
    Ok(())
}

/// Uma linha do aviso.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Linha {
    /// "gravada", "nao_concluida" ou "confira".
    pub classe: &'static str,
    pub comando: String,
    pub quando: String,
    /// Só nas gravadas: a resposta da primeira vez (número, total…).
    pub resultado: Option<Value>,
    /// O tipo e o valor do pedido (quando a resposta não identifica a operação).
    pub resumo: String,
}

/// Quando a queda de uma abertura foi vista: quando começou a abertura seguinte (N-04 da re-revisão). Sem a
/// seguinte, quando ela mesma começou.
const VISTA_EM: &str = "COALESCE((SELECT b.aberta_em FROM programa_abertura b WHERE b.numero > a.numero
                                  ORDER BY b.numero LIMIT 1), a.aberta_em)";

/// As aberturas que caíram (não fecharam direito ou tiveram erro interno), anteriores a `atual`, que esta pessoa
/// ainda não conferiu, vistas nos últimos `RETENCAO_DIAS` dias: (número, quando abriu). N-04 da re-revisão: o prazo
/// conta de quando a queda foi vista, e não de quando a abertura começou (o programa aberto por mais de um mês, ou
/// um relógio atrasado na hora de abrir, não podem esconder uma queda de hoje).
fn caidas(conn: &Connection, atual: i64, usuario_id: &str) -> Resultado<Vec<(i64, String)>> {
    let mut s = conn.prepare(&format!(
        "SELECT numero, aberta_em FROM programa_abertura a
          WHERE numero < ?1 AND (limpa = 0 OR com_erro = 1) AND {VISTA_EM} >= ?3
            AND NOT EXISTS (SELECT 1 FROM fechamento_visto v WHERE v.usuario_id = ?2 AND v.abertura = a.numero)
          ORDER BY numero"
    ))?;
    let lista = s
        .query_map(params![atual, usuario_id, crate::tempo::dias_atras(RETENCAO_DIAS)], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<Vec<(i64, String)>, _>>()?;
    Ok(lista)
}

/// O que ficou sem confirmação nas aberturas que caíram, para esta pessoa (o gerente vê de todos): as operações
/// gravadas que a tela não chegou a mostrar (F-02), as que começaram e não terminaram, e as de várias transações
/// ("confira"). `None` quando não há nada a mostrar. Devolve também quando abriu a abertura mais antiga e o número
/// da mais nova (o id do aviso).
pub fn fechamento(
    conn: &Connection,
    usuario_id: &str,
    gerente: bool,
    atual: i64,
) -> Resultado<Option<(String, i64, Vec<Linha>)>> {
    let lista = caidas(conn, atual, usuario_id)?;
    if lista.is_empty() {
        return Ok(None);
    }
    let numeros = lista.iter().map(|(n, _)| n.to_string()).collect::<Vec<_>>().join(",");
    let quem = if gerente { "" } else { usuario_id };
    let mut linhas = Vec::new();
    // As aberturas que têm linha para esta pessoa (N-03 da re-revisão): só elas decidem o "Desde" e o id.
    let mut com_linha = std::collections::BTreeSet::new();
    // TODAS as gravadas que a tela não mostrou, na ordem (N-02 da re-revisão: cortar justamente o que o aviso deve
    // mostrar escondia vendas sem confirmação, e o "Conferi" as dava por vistas). São poucas por abertura.
    let mut s = conn.prepare(&format!(
        "SELECT comando, feita_em, resultado, resumo, abertura FROM operacao_feita
          WHERE abertura IN ({numeros}) AND entregue = 0 AND (?1 = '' OR usuario_id = ?1)
          ORDER BY abertura, feita_ms"
    ))?;
    for l in s.query_map(params![quem], |l| {
        Ok((
            l.get::<_, String>(0)?,
            l.get::<_, String>(1)?,
            l.get::<_, String>(2)?,
            l.get::<_, String>(3)?,
            l.get::<_, i64>(4)?,
        ))
    })? {
        let (comando, quando, resultado, resumo, abertura) = l?;
        com_linha.insert(abertura);
        linhas.push(Linha {
            classe: "gravada",
            comando,
            quando,
            resultado: serde_json::from_str(&resultado).ok(),
            resumo,
        });
    }
    let mut s = conn.prepare(&format!(
        "SELECT comando, iniciada_em, resumo, abertura FROM operacao_em_curso
          WHERE abertura IN ({numeros}) AND (?1 = '' OR usuario_id = ?1) ORDER BY abertura, iniciada_ms"
    ))?;
    for l in s.query_map(params![quem], |l| {
        Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, String>(2)?, l.get::<_, i64>(3)?))
    })? {
        let (comando, quando, resumo, abertura) = l?;
        com_linha.insert(abertura);
        let classe = if VARIAS_TRANSACOES.contains(&comando.as_str()) { "confira" } else { "nao_concluida" };
        linhas.push(Linha { classe, comando, quando, resultado: None, resumo });
    }
    // N-03: a queda sem nada a mostrar (no Android, toda morte em segundo plano) não muda o "Desde" nem o id (o
    // minimizar da pessoa continua valendo).
    let (Some(&primeira), Some(&ultima)) = (com_linha.first(), com_linha.last()) else {
        return Ok(None);
    };
    let desde = lista.iter().find(|(n, _)| *n == primeira).map(|(_, q)| q.clone()).unwrap_or_default();
    Ok(Some((desde, ultima, linhas)))
}

/// S2 (decisão de 15/11/2026; ON-03 da revisão do QT-1): a queda mais nova que esta pessoa não conferiu, vista HOJE
/// (a abertura seguinte começou hoje), quando as quedas que ela não conferiu não deixaram nada a mostrar para
/// NINGUÉM (nem gravada sem a tela confirmar, nem começada e não terminada). Devolve (número da abertura, quando a
/// queda foi vista); `None` no resto (aí vale o aviso de fechamento inesperado, ou nada).
pub fn queda_sem_pendencia(conn: &Connection, usuario_id: &str, atual: i64) -> Resultado<Option<(i64, String)>> {
    if fechamento(conn, usuario_id, true, atual)?.is_some() {
        return Ok(None);
    }
    let Some((ultima, _)) = caidas(conn, atual, usuario_id)?.pop() else {
        return Ok(None);
    };
    let vista = conn
        .query_row(
            &format!(
                "SELECT {VISTA_EM} FROM programa_abertura a
                  WHERE a.numero = ?1 AND date({VISTA_EM}, 'localtime') = date('now', 'localtime')"
            ),
            [ultima],
            |l| l.get::<_, String>(0),
        )
        .optional()?;
    Ok(vista.map(|v| (ultima, v)))
}

/// Esta pessoa conferiu o aviso: as aberturas que caíram e que ela via somem PARA ELA. Nada é apagado (F-10: o
/// "Conferi" do caixa não tira do gerente a operação interrompida do caixa); a limpeza é por prazo.
pub fn fechamento_visto(conn: &Connection, usuario_id: &str, atual: i64) -> Resultado<()> {
    for (numero, _) in caidas(conn, atual, usuario_id)? {
        conn.execute(
            "INSERT OR IGNORE INTO fechamento_visto (usuario_id, abertura) VALUES (?1, ?2)",
            params![usuario_id, numero],
        )?;
    }
    Ok(())
}

/// Depois de restaurar um backup (na transação que termina a restauração, também a que termina ao abrir depois de
/// uma queda): as aberturas que vieram na cópia (e as operações em curso da hora do backup) não valem para este
/// banco: todas viram encerradas e as em curso saem. Sem isso, virariam um aviso falso de fechamento inesperado.
/// As operações gravadas que vieram no backup ficam (o R0 delas continua valendo). Quem restaurou abre uma
/// abertura nova em seguida (`abrir_sessao`).
pub fn depois_de_restaurar(conn: &Connection) -> Resultado<()> {
    conn.execute("DELETE FROM operacao_em_curso", [])?;
    conn.execute("UPDATE programa_abertura SET limpa = 1, com_erro = 0", [])?;
    Ok(())
}

/// A operação já está marcada?
pub fn marcada(conn: &Connection, op: &Operacao) -> Resultado<bool> {
    Ok(conn
        .query_row("SELECT 1 FROM operacao_feita WHERE chave = ?1", [&op.chave[..]], |_| Ok(()))
        .optional()?
        .is_some())
}

/// Tira as chaves com mais de `dias` dias, e o que do aviso ficou velho (O-04 da revisão: as operações em curso,
/// as aberturas e as conferências). Só na abertura do banco.
pub fn limpar_antigas(conn: &Connection, dias: i64) -> Resultado<usize> {
    let limite = crate::tempo::dias_atras(dias);
    // N-04 da re-revisão: a abertura vence `dias` depois de a queda ser vista (a seguinte começou), e não depois de
    // ela mesma começar; a atual nunca.
    conn.execute(
        &format!(
            "DELETE FROM programa_abertura AS a WHERE a.numero < (SELECT MAX(numero) FROM programa_abertura)
               AND {VISTA_EM} < ?1"
        ),
        [&limite],
    )?;
    // As chaves velhas saem, menos as gravadas sem entrega de uma abertura ainda no prazo (são linhas do aviso).
    let n = conn.execute(
        "DELETE FROM operacao_feita WHERE feita_em < ?1
           AND (entregue = 1 OR abertura NOT IN (SELECT numero FROM programa_abertura))",
        [&limite],
    )?;
    conn.execute(
        "DELETE FROM operacao_em_curso WHERE iniciada_em < ?1 AND abertura NOT IN (SELECT numero FROM programa_abertura)",
        [&limite],
    )?;
    conn.execute("DELETE FROM fechamento_visto WHERE abertura NOT IN (SELECT numero FROM programa_abertura)", [])?;
    Ok(n)
}

type Identidades = std::collections::BTreeSet<(&'static str, String, String)>;

fn parentes(c: &Connection, raiz: &str, u: &str) -> Resultado<Vec<String>> {
    let mut ids = vec![];
    let mut q = c.prepare(
        "SELECT id FROM trabalho
          WHERE tipo='venda' AND usuario_id=?1 AND conflito_origem=0
            AND (pela_troca<>0 OR dispositivo_origem=(
                SELECT valor FROM config WHERE chave='dispositivo_id'
            ))",
    )?;

    for id in q.query_map([u], |r| r.get::<_, String>(0))? {
        let id = id?;
        if origem_do_carrinho(c, &id)? == raiz {
            ids.push(id);
        }
    }

    Ok(ids)
}

fn reunir(c: &Connection, raiz: &str, u: &str) -> Resultado<Identidades> {
    let mut todas = Identidades::new();

    for id in parentes(c, raiz, u)? {
        todas.extend(identidades_do_autor(c, &id)?);
    }
    let mut q = c.prepare(
        "SELECT chaves FROM trabalho_linhagem
        WHERE raiz=?1 AND usuario_id=?2 AND tipo='venda'",
    )?;
    for linha in q.query_map(params![raiz, u], |r| r.get::<_, String>(0))? {
        for (nome, h) in serde_json::from_str::<Vec<(String, String)>>(&linha?)? {
            if let Some(&cmd) = comandos_do_tipo("venda").iter().find(|&&cmd| cmd == nome) {
                todas.insert((cmd, u.to_owned(), h));
            }
        }
    }
    Ok(todas)
}

// A mesma coleção atende à validação, à reserva e à recuperação.
fn familia(c: &Connection, id: &str) -> Resultado<Identidades> {
    let mut todas = Identidades::new();

    if id.is_empty() {
        return Ok(todas);
    }

    let linha: Option<(String, String, String)> = c
        .query_row("SELECT tipo,usuario_id,chave_operacao FROM trabalho WHERE id=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()?;

    if let Some((tipo, u, k)) = linha {
        if tipo == "venda" {
            todas.extend(identidades_do_autor(c, id)?);
            todas.extend(reunir(c, &origem_do_carrinho(c, id)?, &u)?);
        } else if !k.trim().is_empty() {
            for &cmd in comandos_do_tipo(&tipo) {
                if CONCLUSOES_ATOMICAS.contains(&cmd) {
                    todas.insert((cmd, u.clone(), hex_da_operacao(&identificar(cmd, k.trim(), &u, &Value::Null))));
                }
            }
        }
    }

    Ok(todas)
}

pub(crate) fn antes_de_retirar(c: &Connection, id: &str) -> Resultado<()> {
    registrar_vinculo(c, id, true)
}

// Uma linha por conjunto distinto. Nenhum campo de formulário.
pub(crate) fn registrar_vinculo(c: &Connection, id: &str, retirada: bool) -> Resultado<()> {
    let linha: Option<(String, String, bool, bool)> = c
        .query_row(
            "SELECT usuario_id,tipo,exige_conferencia<>0,concluida_resultado IS NOT NULL
           FROM trabalho WHERE id=?1 AND conflito_origem=0
             AND tipo IN ('venda','receber','devolucao','caixa','compra')
             AND (pela_troca<>0 OR dispositivo_origem=(
                SELECT valor FROM config WHERE chave='dispositivo_id'))",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((u, tipo, marca, feita)) = linha else { return Ok(()) };
    let raiz = origem_do_carrinho(c, id)?;
    if tipo != "venda"
        && (!retirada
            || feita
            || conclusao_do_trabalho(c, id)?.is_some()
            || pela_chave(c, id)?.is_some()
            || conferir_origens(c, id, &u, &tipo).is_err()
            || !retratos_integros(c, id)?.iter().any(Value::is_object))
    {
        return Ok(());
    }
    let ids = if tipo == "venda" { identidades_do_autor(c, id)? } else { familia(c, id)?.into_iter().collect() };
    let chaves: Vec<_> = ids.into_iter().map(|(cmd, _, h)| (cmd, h)).collect();
    c.execute(
        "INSERT INTO trabalho_linhagem
         (id,trabalho_id,raiz,usuario_id,tipo,conferir,retirada,chaves)
        SELECT ?1,?2,?3,?4,?5,?6,?7,?8 WHERE NOT EXISTS(
         SELECT 1 FROM trabalho_linhagem WHERE trabalho_id=?2 AND raiz=?3
         AND usuario_id=?4 AND tipo=?5 AND conferir=?6 AND retirada=?7 AND chaves=?8)",
        params![crate::tempo::novo_id(), id, raiz, u, tipo, marca, retirada, serde_json::to_string(&chaves)?],
    )?;
    Ok(())
}
// I1. A conclusão pode ter chegado apenas pela identidade da operação,
// inclusive em bancos anteriores à existência do respectivo rascunho.
pub(crate) fn pela_chave(c: &Connection, id: &str) -> Resultado<Option<(String, Value)>> {
    for (_, _, h) in familia(c, id)? {
        let achado: Option<(String, String)> = c
            .query_row(
                "SELECT resumo,resultado FROM trabalho_conclusao
              WHERE operacao_hex=?1
              ORDER BY documento_id='',feita_em,(id LIKE '%-chave' OR id LIKE '%-ref'),id LIMIT 1",
                [h],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;

        if let Some((s, v)) = achado {
            return Ok(Some((s, serde_json::from_str(&v).unwrap_or(Value::Null))));
        }
    }

    Ok(None)
}
