//! Motor de recuperação automática do trabalho em andamento (`0.9.19-dev.1`, Pacote 3: `R1` e `R2`;
//! `REC-1` a `REC-6`, `DR-3` a `DR-7`, `ES-1`, `ES-5` `7a`/`7b` e `T-03`).
//!
//! ## Garantias arquiteturais (`G1`–`G9`)
//! - **Preservado no disco (`G1`):** toda gravação roda em transação `IMMEDIATE` com `PRAGMA synchronous = FULL`
//!   (fixado na abertura do banco). A tela só exibe `"Guardado às HH:MM"` depois que `trabalho_guardar` confirma.
//! - **Duas versões com resumo SHA-256:** ao atualizar um trabalho, a versão anterior íntegra fica em
//!   `estado_anterior_json` + `resumo_anterior_sha256`. Se a versão mais nova estiver corrompida, o motor recupera
//!   automaticamente a versão anterior e registra no diagnóstico; se ambas falharem, marca `sem_conserto` sem
//!   derrubar o programa nem apagar o registro.
//! - **Sanitização de segredos:** senhas, PIN, tokens, segredos e chaves privadas são removidos recursivamente do
//!   JSON antes de gravar no banco.
//! - **Retorno sempre como rascunho (`G3`, `G7`):** recuperar ou abrir um trabalho **nunca** conclui venda,
//!   recebimento, lançamento de compra, ordem de serviço ou cadastro sozinho. Se `chave_operacao` já constar em
//!   `operacao_feita` (`DR-7` / `REC-5`), o motor sinaliza `jaConcluida = true` com o resultado gravado, impedindo
//!   duplicação (`G2`).
//! - **Revalidação contra alterações concorrentes:** para registros já existentes (`alvo_id != ""`), confere o
//!   `atualizado_em` atual da tabela do domínio contra `base_atualizado_em` de quando a edição começou, sinalizando
//!   `conflitoBase = true` se outro caixa alterou ou removeu o registro nesse meio-tempo.
//! - **Isolamento e sigilo (`DR-3` + exceção auditável `7b`, `G8`, `G9`):**
//!   - Usuário **ativo**: só a própria pessoa lista, abre, conclui ou descarta seus trabalhos. O gerente vê apenas
//!     a contagem/existência (`outrosAtivos`), nunca o conteúdo, e qualquer tentativa de abrir trabalho de usuário
//!     ativo alheio é recusada.
//!   - Usuário **desativado** (`usuario.ativo = 0`): o gerente autenticado (com senha do gerente) pode abrir,
//!     concluir ou descartar o trabalho deixado pelo usuário desativado, gravando obrigatoriamente trilha completa
//!     em `auditoria` (`trabalho.gerente_abrir`, `trabalho.gerente_concluir`, `trabalho.gerente_descartar`) com
//!     autor original, gerente responsável, tipo/título, data/hora e motivo.
//! - **Prazo de 30 dias (`DR-5` / `REC-3`):** trabalhos sem atualização há mais de 30 dias aparecem classificados
//!   como `"abandonado"` na lista, mas **nunca** são apagados sozinhos.
//! - **Backup e conflito de origem (`DR-4` / `DR-6` / `REC-4`):** a tabela `trabalho` faz parte do arquivo SQLite
//!   principal e vai junto no backup. Quando um backup do caixa A é restaurado no caixa B (`dispositivo_origem != disp`),
//!   o trabalho fica preservado e sinalizado com `conflitoOrigem = true`, sem transferir nem descartar sozinho, e
//!   não pode ser aberto como se fosse do caixa B.
//! - **Relógio recuado (`T-03`):** se o relógio do computador voltou no tempo em relação a sessões/gravações já
//!   registradas, `relogio_recuado` é marcado e a classificação automática de 30 dias (`abandonado`) fica suspensa
//!   para não rebaixar trabalhos recentes por engano.
//! - **Fechamento durante operação crítica (`ES-1` / `REC-6`):** `avaliar_fechamento` informa o que está em
//!   andamento, distingue o que pode ser cancelado com segurança do que convém esperar terminar, e nunca prende o
//!   usuário indefinidamente.

mod anotacao;
pub mod lembranca;
pub mod motivo;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::erro::{Erro, Resultado};
use crate::{auditoria, registro, tempo, texto};

/// Versão atual do formato de retrato de trabalho.
pub const FORMATO_ATUAL: i64 = 1;

/// Prazo em dias para classificar um trabalho parado como `"abandonado"` (`DR-5`: nunca apagar sozinho).
pub const DIAS_ABANDONADO: i64 = 30;

/// Tolerância (1 minuto) para considerar que o relógio do computador voltou para trás (`T-03`).
const TOLERANCIA_RELOGIO_MS: i64 = 60_000;

/// Tipos de trabalho aceitos pelo motor (`R1`: `peca`; `R2`: `pessoa`, `venda`, `receber`, `os`, `compra`, `guia`;
/// 016 T081 F1: `devolucao`, `etiquetas` e `caixa`, a contagem do fechamento; 016 T036: `pendencias_xml`, o
/// assistente de pendências do XML; 024 T001: `importacao`, `janelinha`, `encomenda`, `financeiro`, `usuario` e
/// `configuracoes`, para o que se digita nas telas que ainda não guardavam nada).
///
/// Nenhum deles muda a regra de quem vê o quê: cada pessoa lista e abre só os seus (`DR-3`), o do financeiro também.
pub const TIPOS_VALIDOS: &[&str] = &[
    "peca",
    "pessoa",
    "venda",
    "receber",
    "os",
    "compra",
    "guia",
    "devolucao",
    "etiquetas",
    "caixa",
    TIPO_PENDENCIAS_XML,
    // A importação de cadastros e a fila de notas de Compras.
    "importacao",
    // O que se escreve numa janelinha antes de confirmar (o motivo, o valor), com a operação como alvo.
    "janelinha",
    "encomenda",
    "financeiro",
    // O cadastro de quem usa o Rustinho. As senhas nunca entram (`sanitizar_estado`).
    "usuario",
    "configuracoes",
];

/// 016 T036 (R1.28, D6): o trabalho do assistente de pendências do XML. É um retrato só por pessoa neste computador,
/// qualquer que seja a nota em que ela parou: o alvo é sempre o mesmo.
pub const TIPO_PENDENCIAS_XML: &str = "pendencias_xml";
const ALVO_PENDENCIAS_XML: &str = "assistente";

/// 016 T036 (E-06): o teto do retrato do assistente. Acima dele a guarda é recusada e o retrato anterior fica.
pub const RETRATO_PENDENCIAS_MAX: usize = 2 * 1024 * 1024;

/// O alvo com que o trabalho é guardado e procurado: no assistente, um só por pessoa.
fn alvo_do_tipo(tipo: &str, alvo_id: &str) -> String {
    if tipo == TIPO_PENDENCIAS_XML {
        ALVO_PENDENCIAS_XML.to_string()
    } else {
        alvo_id.trim().to_string()
    }
}

fn agora_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub use crate::dados::resumo::sha256_hex;

/// 024 T001 (RF-67): esta palavra é o convite de um computador novo ou o código de recuperação, na forma em que o
/// Rustinho os mostra? O convite é uma senha de uso único ("ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3") e o código tem cinco
/// grupos de quatro. As duas formas são conferidas com quem as gera no teste `t001_segredos_colados_no_campo_errado`.
fn parece_convite_ou_codigo(palavra: &str) -> bool {
    // Quem chama já separou: a palavra só tem letras, números e hífens.
    let tamanhos: Vec<usize> = palavra.split('-').map(str::len).collect();
    let tem_letra = palavra.bytes().any(|b| b.is_ascii_alphabetic());
    tem_letra && (tamanhos == [5, 5, 5, 5, 5, 1] || tamanhos == [4; 5])
}

/// 024 T001 (RF-67): o convite ou o código colado por engano num campo qualquer (a busca, o endereço, um motivo) sai do
/// texto; o resto do que a pessoa escreveu fica como estava.
fn sem_convite_nem_codigo(texto: &str) -> String {
    // O QR do convite, lido pela câmera ou colado: `RUST4|convite|loja|...` até o próximo espaço.
    const QR: &str = "RUST4|";
    fn soltar(saida: &mut String, palavra: &mut String) {
        let miolo = palavra.trim_matches('-');
        if parece_convite_ou_codigo(miolo) {
            *palavra = palavra.replacen(miolo, "", 1);
        }
        saida.push_str(palavra);
        palavra.clear();
    }
    let mut saida = String::with_capacity(texto.len());
    let mut palavra = String::new();
    let mut resto = texto;
    while let Some(c) = resto.chars().next() {
        if palavra.is_empty() && resto.get(..QR.len()).is_some_and(|p| p.eq_ignore_ascii_case(QR)) {
            let fim = resto.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')).unwrap_or(resto.len());
            resto = &resto[fim..];
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '-' {
            palavra.push(c);
        } else {
            soltar(&mut saida, &mut palavra);
            saida.push(c);
        }
        resto = &resto[c.len_utf8()..];
    }
    soltar(&mut saida, &mut palavra);
    saida
}

/// Remove recursivamente campos sensíveis (senhas, PIN, tokens, segredos, chaves privadas, chave da rede, convite de
/// computador novo e código de recuperação) antes de persistir. Vale para o rascunho e para a lembrança da tela.
pub fn sanitizar_estado(valor: &Value) -> Value {
    sanitizar_dizendo(valor, "", &mut Vec::new())
}

/// 024 T006: o tipo e o alvo da fila de Compras (`compras::espera`): os caminhos dos arquivos escolhidos e o resumo das
/// notas. Quem a escreve é o núcleo, e nada nela é digitado: ela não passa pelo filtro, porque um nome de arquivo pode ter
/// a forma de um código ("DANF-2026-0012-3456-7890.xml"), e sem ele o arquivo não seria mais achado.
pub(crate) const FILA_DE_COMPRAS: (&str, &str) = ("importacao", "compras");

/// 024 T118: o filtro no retrato inteiro. Na importação de cadastros, os caminhos de `arquivos` ficam como estão: quem os
/// dá é a janela do sistema, e não a digitação. Um nome com a forma de um código ("DANF-2026-0012-3456-7890.xml") sairia
/// do filtro mudado, e ao continuar o Rustinho diria que o arquivo sumiu. O que não é um caminho completo é filtrado.
fn filtrar_retrato(tipo: &str, retrato: &Value, retirados: &mut Vec<String>) -> Value {
    let mut limpo = sanitizar_dizendo(retrato, "", retirados);
    if tipo == FILA_DE_COMPRAS.0 {
        let filtrados = limpo.get_mut("arquivos").and_then(Value::as_array_mut);
        if let (Some(antes), Some(depois)) = (retrato["arquivos"].as_array(), filtrados) {
            for (i, (caminho, fica)) in antes.iter().zip(depois).enumerate() {
                if caminho.as_str().is_some_and(|c| std::path::Path::new(c).is_absolute()) {
                    *fica = caminho.clone();
                    retirados.retain(|campo| *campo != format!("arquivos.{i}"));
                }
            }
        }
    }
    limpo
}

/// 024: o mesmo filtro, dizendo de quais campos saiu um pedaço do texto ("itens.1.serie"), sem repetir o texto. O número
/// de série de uma peça pode ter a forma de um convite: ele também sai (na dúvida, é segredo), mas a tela precisa poder
/// avisar a pessoa. O campo de senha não entra na lista: ele nunca faz parte do retrato, e a tela já sabe disso.
/// `onde`: o caminho deste valor dentro do retrato.
fn sanitizar_dizendo(valor: &Value, onde: &str, retirados: &mut Vec<String>) -> Value {
    fn tokens_da_chave(chave: &str) -> Vec<String> {
        let chars: Vec<char> = chave.trim().chars().collect();
        let mut lista = Vec::new();
        let mut atual = String::new();
        for i in 0..chars.len() {
            let c = chars[i];
            if !c.is_alphanumeric() {
                if !atual.is_empty() {
                    lista.push(std::mem::take(&mut atual));
                }
                continue;
            }
            let ant = if i > 0 { Some(chars[i - 1]) } else { None };
            let prox = chars.get(i + 1).copied();
            let quebra_camel = c.is_uppercase()
                && !atual.is_empty()
                && (ant.is_some_and(char::is_lowercase)
                    || (ant.is_some_and(char::is_uppercase) && prox.is_some_and(char::is_lowercase)));
            if quebra_camel {
                lista.push(std::mem::take(&mut atual));
            }
            for low in c.to_lowercase() {
                atual.push(low);
            }
        }
        if !atual.is_empty() {
            lista.push(atual);
        }
        lista
    }

    fn eh_chave_sensivel(chave: &str) -> bool {
        let k = chave.trim().to_ascii_lowercase();
        let palavras = tokens_da_chave(chave);
        // "codigoDeRecuperacao", "codigo_recuperacao", "Código de recuperação": a mesma palavra.
        let corrida: String = palavras
            .concat()
            .chars()
            .map(|c| match c {
                'ó' => 'o',
                'ç' => 'c',
                'ã' => 'a',
                c => c,
            })
            .collect();
        k.contains("senha")
            || k.contains("password")
            || k.contains("segredo")
            || k.contains("secret")
            || k.contains("token")
            || k == "csc"
            || k.contains("chaveprivada")
            || k.contains("chave_privada")
            || k.contains("chaverede")
            || k.contains("chave_rede")
            || k.contains("convite")
            || (corrida.contains("codigo") && corrida.contains("recuperacao"))
            || palavras.iter().any(|p| p == "pin")
    }
    let dentro = |campo: &str| if onde.is_empty() { campo.to_string() } else { format!("{onde}.{campo}") };
    match valor {
        Value::Object(mapa) => {
            let mut limpo = serde_json::Map::new();
            for (k, v) in mapa {
                if k != "_linhagem16" && !eh_chave_sensivel(k) {
                    limpo.insert(k.clone(), sanitizar_dizendo(v, &dentro(k), retirados));
                }
            }
            Value::Object(limpo)
        }
        Value::Array(lista) => Value::Array(
            lista.iter().enumerate().map(|(i, v)| sanitizar_dizendo(v, &dentro(&i.to_string()), retirados)).collect(),
        ),
        Value::String(t) => {
            let fica = sem_convite_nem_codigo(t);
            if fica != *t {
                retirados.push(onde.to_string());
            }
            Value::String(fica)
        }
        outro => outro.clone(),
    }
}

/// Detecta se o relógio do computador recuou em relação às sessões ou trabalhos já gravados neste caixa (`T-03`).
pub fn relogio_recuado_em(conn: &Connection, dispositivo_atual: &str, agora_epoch_ms: i64) -> Resultado<bool> {
    conferir_hora_local(conn, dispositivo_atual, agora_epoch_ms, false)
}

/// Duas entradas seguidas na hora corrigida deixam de tomar uma sessão
/// antiga no futuro como referência. Uma consulta não conta como entrada.
fn conferir_hora_local(conn: &Connection, dispositivo: &str, agora: i64, entrando: bool) -> Resultado<bool> {
    let limite = agora.saturating_add(TOLERANCIA_RELOGIO_MS);
    let (ultima, maior): (i64, i64) = conn.query_row(
        "SELECT coalesce(max(id), 0), coalesce(max(aberta_ms), 0) FROM
            (SELECT id, aberta_ms FROM sessao_local WHERE dispositivo_id=?1 ORDER BY id DESC LIMIT 2)",
        [dispositivo],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    // Um rascunho pode ter sido guardado durante o salto, sem uma entrada
    // naquela hora. Guardar só os instantes locais suspeitos e a sessão que
    // os encontrou. Uma nova gravação no futuro volta a suspender a classificação.
    let mut consulta = conn.prepare(
        "SELECT DISTINCT guardado_aqui_ms FROM trabalho
          WHERE conflito_origem=0 AND guardado_aqui_ms > ?1 ORDER BY guardado_aqui_ms",
    )?;
    let futuros = consulta.query_map([limite], |l| l.get::<_, i64>(0))?.collect::<std::result::Result<Vec<_>, _>>()?;
    if futuros.is_empty() {
        return Ok(maior > limite);
    }
    let chave = format!("rascunhos_hora_local:{dispositivo}");
    let conhecido = crate::config::ler(conn, &chave)?.and_then(|v| serde_json::from_str::<(i64, Vec<i64>)>(&v).ok());
    if let Some((primeira, vistos)) = conhecido {
        if primeira <= ultima && futuros.iter().all(|ms| vistos.binary_search(ms).is_ok()) {
            return Ok(maior > limite || primeira == ultima);
        }
    }
    if entrando {
        crate::config::gravar(conn, &chave, &serde_json::to_string(&(ultima, futuros))?)?;
    }
    Ok(true)
}

/// Registra a abertura de uma sessão local de usuário (`REC-1` / `T-03`).
pub fn registrar_entrada(conn: &Connection, dispositivo_id: &str, usuario_id: &str) -> Resultado<i64> {
    let ms = agora_ms();
    let quando = tempo::agora();
    conn.execute(
        "INSERT INTO sessao_local (id, dispositivo_id, usuario_id, aberta_em, aberta_ms, limpa, relogio_recuado)
         VALUES ((SELECT COALESCE(MAX(id), 0) + 1 FROM sessao_local), ?1, ?2, ?3, ?4, 0, 0)",
        params![dispositivo_id, usuario_id, quando, ms],
    )?;
    let id = conn.last_insert_rowid();
    let recuado = conferir_hora_local(conn, dispositivo_id, ms, true)?;
    if recuado {
        conn.execute("UPDATE sessao_local SET relogio_recuado=1 WHERE id=?1", [id])?;
    }
    sincronizar_classificacoes(conn, dispositivo_id, recuado)?;
    Ok(id)
}

/// Marca a sessão atual deste dispositivo (a última aberta) como encerrada de forma limpa (`sair` ou fechar janela).
/// Os trabalhos em andamento continuam guardados para a pessoa retomar quando voltar (`ES-5` 7a).
/// T081: só a atual. Uma sessão anterior que caiu (`limpa = 0`) continua marcada como queda até a própria pessoa
/// ver o aviso (`queda_vista`): a saída normal de outra pessoa no mesmo computador não apaga a queda dela.
pub fn encerrar_sessao(conn: &Connection, dispositivo_id: &str) -> Resultado<()> {
    let quando = tempo::agora();
    conn.execute(
        "UPDATE sessao_local SET encerrada_em = COALESCE(encerrada_em, ?1), limpa = 1
          WHERE dispositivo_id = ?2 AND limpa = 0
            AND id = (SELECT MAX(id) FROM sessao_local WHERE dispositivo_id = ?2)",
        params![quando, dispositivo_id],
    )?;
    Ok(())
}

/// Atualiza no banco as marcas persistentes de `conflito_origem` (`DR-6`), `sem_conserto` (`REC-1`)
/// e `abandonado` (`DR-5`, 30 dias, suspenso se `relogio_recuado`).
///
/// 016 T081 F4: as marcas são de cada computador e não vão pela troca (o estrago do disco de um não marca o rascunho
/// inteiro do outro): gravadas sem registrar, num ponto de salvamento (dentro ou fora de uma transação de quem chama).
pub fn sincronizar_classificacoes(conn: &Connection, dispositivo_atual: &str, relogio_recuado: bool) -> Resultado<()> {
    conn.execute_batch("SAVEPOINT classificar_trabalho")?;
    let r = crate::sync::sem_registrar(conn, |c| classificar(c, dispositivo_atual, relogio_recuado));
    match r {
        Ok(()) => {
            conn.execute_batch("RELEASE classificar_trabalho")?;
            Ok(())
        }
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK TO classificar_trabalho; RELEASE classificar_trabalho");
            Err(e)
        }
    }
}

fn classificar(conn: &Connection, dispositivo_atual: &str, relogio_recuado: bool) -> Resultado<()> {
    // DR-6: de outro computador e sem ter vindo pela troca = veio num backup.
    conn.execute(
        "UPDATE trabalho SET conflito_origem = CASE WHEN dispositivo_origem <> ?1 AND pela_troca = 0 THEN 1 ELSE 0 END
          WHERE conflito_origem <> CASE WHEN dispositivo_origem <> ?1 AND pela_troca = 0 THEN 1 ELSE 0 END",
        params![dispositivo_atual],
    )?;
    // Marca em disco linhas cujas duas versões estão corrompidas (`sem_conserto`), preservando-as sem apagar.
    let todas = carregar_linhas(conn, "t.situacao <> 'sem_conserto'", &[])?;
    let mut ids_sem_conserto = Vec::new();
    for l in &todas {
        let principal_ok =
            sha256_hex(&l.estado_json) == l.resumo_sha256 && serde_json::from_str::<Value>(&l.estado_json).is_ok();
        if !principal_ok {
            let ant_ok = match (&l.estado_anterior_json, &l.resumo_anterior_sha256) {
                (Some(aj), Some(as_)) => sha256_hex(aj) == *as_ && serde_json::from_str::<Value>(aj).is_ok(),
                _ => false,
            };
            if !ant_ok {
                ids_sem_conserto.push(l.id.clone());
            }
        }
    }
    for id_ruim in ids_sem_conserto {
        conn.execute("UPDATE trabalho SET situacao = 'sem_conserto' WHERE id = ?1", [&id_ruim])?;
    }
    if !relogio_recuado {
        let corte = tempo::dias_atras(DIAS_ABANDONADO);
        conn.execute(
            "UPDATE trabalho SET situacao = 'abandonado'
              WHERE situacao = 'aberto' AND atualizado_em < ?1",
            params![corte],
        )?;
    }
    Ok(())
}

/// Entrada para guardar um retrato de trabalho em andamento (`REC-1`).
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct GuardarEntrada {
    pub id: String,
    pub tipo: String,
    pub alvo_id: String,
    pub titulo: String,
    /// Ausente mantém a compatibilidade com clientes antigos. "" significa que a linha não existia.
    pub resumo_esperado: Option<String>,
    pub formato_versao: Option<i64>,
    pub estado: Value,
    pub percurso: Value,
    pub base_atualizado_em: String,
    pub chave_operacao: String,
    /// T081: o "Anotar" da janelinha de descartar. O rascunho fica marcado como deixado para depois (sai do "em
    /// andamento"). Guardar de novo sem a marca, a ficha reaberta e mexida, volta a deixá-lo "em andamento".
    pub anotar: bool,
    /// 016: a tela conserva a identidade de um carrinho que pedia conferência (esvaziado e montado de novo).
    /// Só liga a marca; nunca a tira.
    pub exige_conferencia: bool,
    /// 024 T005 (N14): o "Anotar" do gerente sobre o trabalho de um usuário desativado: o id do original. O rascunho nasce
    /// dele, ligado ao original, que fica como estava. Só vale ao nascer: depois a ligação é do rascunho.
    pub anotacao_de: String,
    /// 024 T005 (N14): junto do `anotacaoDe`, a versão do original que a tela abriu (o `resumoSha256` que o
    /// `trabalho_gerente_abrir` devolveu). Concluir ou descartar a anotação só leva junto o original que ainda está nessa
    /// versão. Sem ela, vale a versão guardada neste computador na hora de anotar.
    pub anotacao_resumo: String,
    /// 024 T006: a [`FILA_DE_COMPRAS`], que só o núcleo escreve, vai inteira. Uma tela não consegue pedir isto.
    #[serde(skip)]
    pub e_a_fila_de_compras: bool,
}

/// Resposta confirmada ao guardar um trabalho (`REC-1`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrabalhoGuardado {
    pub id: String,
    pub tipo: String,
    pub alvo_id: String,
    pub titulo: String,
    pub guardado_em: String,
    pub guardado_hora: String,
    pub resumo_sha256: String,
    pub relogio_recuado: bool,
    pub exige_conferencia: bool,
    /// 024: os campos de onde saiu um texto com a forma de um convite ou de um código de recuperação, sem o texto. Vazio
    /// quase sempre. A tela diz à pessoa: aquele pedaço não volta com o rascunho.
    pub retirados: Vec<String>,
}

/// Nome amigável do tipo de trabalho para exibição na tela.
pub fn nome_do_tipo(tipo: &str) -> &'static str {
    match tipo {
        "peca" => "Ficha de peça",
        "pessoa" => "Cadastro de cliente ou fornecedor",
        "venda" => "Venda em andamento",
        "receber" => "Recebimento de crediário",
        "os" => "Ordem de serviço",
        "compra" => "Conferência de nota de compra",
        "guia" => "Percurso de navegação guiada",
        "devolucao" => "Devolução de venda",
        "etiquetas" => "Impressão de etiquetas",
        "caixa" => "Fechamento do caixa",
        TIPO_PENDENCIAS_XML => "Pendências de identificação",
        "importacao" => "Importação de arquivos",
        "janelinha" => "Anotação",
        "encomenda" => "Encomenda",
        "financeiro" => "Financeiro",
        "usuario" => "Cadastro de usuário",
        "configuracoes" => "Configurações",
        _ => "Trabalho guardado",
    }
}

/// O próximo passo de quem tenta guardar um trabalho deste tipo que já acabou.
fn o_que_fazer_depois(tipo: &str) -> &'static str {
    match tipo {
        "venda" => "Comece um carrinho novo.",
        "devolucao" => "Comece uma devolução nova.",
        "receber" => "Comece um recebimento novo.",
        "compra" => "Abra a compra de novo em Compras.",
        "os" => "Abra a ordem de serviço de novo.",
        "caixa" => "Confira o fechamento em Caixa.",
        "peca" => "Abra a peça de novo em Peças.",
        "pessoa" => "Abra o cadastro de novo.",
        "importacao" => "Comece uma importação nova.",
        "janelinha" => "Abra de novo o que você estava preenchendo.",
        _ => "Comece um trabalho novo.",
    }
}

fn hora_local_curta(conn: &Connection, quando_utc: &str) -> String {
    conn.query_row("SELECT COALESCE(strftime('%H:%M', ?1, 'localtime'), '')", [quando_utc], |l| l.get::<_, String>(0))
        .unwrap_or_default()
}

fn data_hora_local(conn: &Connection, quando_utc: &str) -> String {
    conn.query_row("SELECT COALESCE(strftime('%d/%m/%Y às %H:%M', ?1, 'localtime'), ?1)", [quando_utc], |l| {
        l.get::<_, String>(0)
    })
    .unwrap_or_else(|_| quando_utc.to_string())
}

/// Busca a revisão atual do registro alvo no banco (quando `alvo_id` não é vazio).
/// Devolve `(existe, assinatura_atual)`.
pub fn estado_base_no_banco(conn: &Connection, tipo: &str, alvo_id: &str) -> Resultado<(bool, String)> {
    let id = alvo_id.trim();
    if id.is_empty() {
        return Ok((true, String::new()));
    }
    let sql = match tipo {
        "peca" => "SELECT COALESCE(atualizado_em, criado_em, '') FROM produto WHERE id = ?1",
        "pessoa" => "SELECT COALESCE(atualizado_em, criado_em, '') FROM pessoa WHERE id = ?1",
        "os" => "SELECT COALESCE(atualizado_em, criado_em, '') FROM ordem_servico WHERE id = ?1",
        "compra" => {
            "SELECT c.situacao || '|' || COALESCE(c.lancada_em, '') || '|' || COALESCE(c.criado_em, '') || '|' ||
                    c.frete_extra || '|' || c.atualizar_precos || '|' || c.observacoes || '|' ||
                    c.autorizacao || '|' || COALESCE(c.autorizacao_dados, '') || '|' ||
                    COALESCE((SELECT GROUP_CONCAT(
                        ci.ordem || ':' || ci.acao || ':' || COALESCE(ci.produto_id, '') || ':' || ci.fator || ':' || ci.baixar_preco,
                        ';'
                    ) FROM (SELECT ordem, acao, produto_id, fator, baixar_preco FROM compra_item WHERE compra_id = c.id ORDER BY ordem) ci), '')
               FROM compra c WHERE c.id = ?1"
        }
        "receber" => {
            "SELECT COALESCE(p.atualizado_em, p.criado_em, '') || '|' ||
                    COALESCE((SELECT COUNT(*) || ':' || COALESCE(MAX(criado_em), '') || ':' ||
                                     COALESCE(MAX(COALESCE(cancelado_em, '')), '') || ':' ||
                                     COALESCE(SUM(CASE WHEN cancelado_em IS NULL THEN valor ELSE 0 END), 0)
                                FROM conta_receber WHERE cliente_id = p.id), '') || '|' ||
                    COALESCE((SELECT COUNT(*) || ':' || COALESCE(MAX(criado_em), '') || ':' ||
                                     COALESCE(MAX(COALESCE(estornado_em, '')), '') || ':' ||
                                     COALESCE(SUM(CASE WHEN estornado_em IS NULL THEN valor ELSE 0 END), 0)
                                FROM recebimento WHERE cliente_id = p.id), '')
               FROM pessoa p WHERE p.id = ?1"
        }
        _ => return Ok((true, String::new())),
    };
    let achado: Option<String> = conn.query_row(sql, [id], |l| l.get(0)).optional()?;
    Ok(match achado {
        Some(ts) => (true, ts),
        None => (false, String::new()),
    })
}

// 016 T092: a lista dos comandos que concluem cada tipo de rascunho e a marca do rascunho concluído ficam em
// `operacoes::{comandos_do_tipo, marcar_rascunho_concluido}` (13/12, a37r: daqui, o `despacho` fechava 12 ciclos).

/// A conclusão do rascunho: a `operacao_feita` deste computador ou, sem ela, a marca que veio com o rascunho (T092).
fn concluida_da_linha(conn: &Connection, l: &LinhaBruta) -> Resultado<Option<(String, Value)>> {
    if let Some(achada) = crate::operacoes::conclusao_do_trabalho(conn, &l.id)? {
        return Ok(Some(achada));
    }
    if let Some(r) = crate::operacoes::pela_chave(conn, &l.id)? {
        return Ok(Some(r));
    }
    if let Some(achada) = operacao_ja_concluida(conn, &l.tipo, &l.chave_operacao, &l.usuario_id)? {
        return Ok(Some(achada));
    }
    Ok(l.concluida_resultado
        .as_deref()
        .map(|r| (l.concluida_resumo.clone(), serde_json::from_str(r).unwrap_or(Value::Null))))
}

/// Verifica se a `chave_operacao` associada ao trabalho já foi concluída em `operacao_feita` (`DR-7` / `REC-5`).
fn operacao_ja_concluida(
    conn: &Connection,
    tipo: &str,
    chave_da_tela: &str,
    usuario_id: &str,
) -> Resultado<Option<(String, Value)>> {
    let chave_limpa = chave_da_tela.trim();
    if chave_limpa.is_empty() {
        return Ok(None);
    }
    for cmd in crate::operacoes::comandos_do_tipo(tipo) {
        let op = crate::operacoes::identificar(cmd, chave_limpa, usuario_id, &Value::Null);
        let linha: Option<(String, String)> = conn
            .query_row(
                "SELECT resultado, resumo FROM operacao_feita WHERE chave = ?1 AND sem_efeito=0",
                [&op.chave[..]],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .optional()?;
        if let Some((resultado_txt, resumo)) = linha {
            let val = serde_json::from_str(&resultado_txt).unwrap_or(Value::Null);
            return Ok(Some((resumo, val)));
        }
    }
    Ok(None)
}

/// Guarda (cria ou atualiza) o retrato de um trabalho em andamento (`REC-1`).
/// Roda dentro da transação aberta pelo comando (`mod comandos`).
pub fn guardar(
    conn: &Connection,
    dispositivo_id: &str,
    usuario_id: &str,
    d: GuardarEntrada,
) -> Resultado<TrabalhoGuardado> {
    guardar_retrato(conn, dispositivo_id, usuario_id, d, false)
}

// O caixa pode anotar outros campos depois que a loja restringiu os preços.
// A cópia filtrada que ele recebeu não substitui o que já estava guardado.
fn preservar_custos(antes: &Value, agora: &mut Value) {
    if !agora.is_object() || !antes.is_object() {
        return;
    }
    if antes["custo"].is_string() && agora["custo"].as_str().is_none_or(str::is_empty) {
        agora["custo"] = antes["custo"].clone();
    }
    if let (Some(velhas), Some(novas)) =
        (antes["precos"].as_array(), agora.get_mut("precos").and_then(Value::as_array_mut))
    {
        for nova in novas.iter_mut().filter(|n| n.is_object()) {
            let Some(velha) = velhas.iter().find(|v| v["tabela"] == nova["tabela"]) else { continue };
            if nova["digitado"] == "preco" && nova["preco"] != velha["preco"] {
                continue;
            }
            if velha["lucro"].is_string() && nova["lucro"].as_str().is_none_or(str::is_empty) {
                nova["lucro"] = velha["lucro"].clone();
                if velha["digitado"] == "lucro" {
                    nova["digitado"] = json!("lucro");
                    nova["preco"] = velha["preco"].clone();
                }
            }
        }
    }
}

fn guardar_retrato(
    conn: &Connection,
    dispositivo_id: &str,
    usuario_id: &str,
    d: GuardarEntrada,
    campos_ocultos: bool,
) -> Resultado<TrabalhoGuardado> {
    let tipo = d.tipo.trim().to_ascii_lowercase();
    if !TIPOS_VALIDOS.contains(&tipo.as_str()) {
        return Err(Erro::validacao(format!("Tipo de trabalho desconhecido: {tipo}.")));
    }
    if !d.estado.is_object() {
        return Err(Erro::validacao("O retrato do trabalho precisa ser um objeto JSON válido."));
    }

    if !d.id.trim().is_empty()
        && conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho WHERE id=?1 AND
             (usuario_id=?2 OR usuario_id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2)) AND tipo<>?3)",
            params![d.id.trim(), usuario_id, tipo],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err(Erro::campo("trabalhoId", "Este rascunho pertence a outra tela."));
    }
    let alvo_id = alvo_do_tipo(&tipo, &d.alvo_id);
    let formato_versao = d.formato_versao.unwrap_or(FORMATO_ATUAL);
    if formato_versao <= 0 || formato_versao > FORMATO_ATUAL {
        return Err(Erro::validacao(format!(
            "Versão de formato do trabalho ({formato_versao}) incompatível com esta versão do Rustinho ({FORMATO_ATUAL})."
        )));
    }
    // Mutáveis só pela origem guardada do trabalho (revisão 12, 2.3.A.2), que volta ao retrato ao regravar.
    let mut retirados = Vec::new();
    let mut estado_limpo =
        if d.e_a_fila_de_compras { d.estado.clone() } else { filtrar_retrato(&tipo, &d.estado, &mut retirados) };
    // 024 T005: a versão do original que o gerente viu é só do núcleo (`anotacao::VISTA`); a da tela não vale.
    if let Some(retrato) = estado_limpo.as_object_mut() {
        retrato.remove(anotacao::VISTA);
    }
    // De onde este rascunho parte: o que a tela diz ou, na anotação do gerente, o trabalho do usuário desativado.
    let mut parte_de = d.estado["origemTrabalhoId"].as_str().unwrap_or_default().to_string();
    let mut base_do_original = String::new();
    let nova = d.id.trim().is_empty();
    if nova && !d.anotacao_de.trim().is_empty() {
        parte_de = d.anotacao_de.trim().to_string();
        let original = anotacao::nova(conn, dispositivo_id, usuario_id, &parte_de, &tipo)?;
        // As origens do original são do usuário que o escreveu.
        crate::operacoes::conferir_origens(conn, &parte_de, &original.dono, &tipo)?;
        estado_limpo["origemTrabalhoId"] = json!(parte_de);
        let pedida = d.anotacao_resumo.trim();
        // Uma versão que não é um resumo nunca é igual à do original: ele fica.
        let vista = if pedida.is_empty() {
            original.resumo
        } else if pedida.len() == 64 && pedida.bytes().all(|b| b.is_ascii_hexdigit()) {
            pedida.to_ascii_lowercase()
        } else {
            "desconhecida".to_string()
        };
        estado_limpo[anotacao::VISTA] = json!(vista);
        base_do_original = original.base_atualizado_em;
    } else if nova {
        if let Some(pai) = estado_limpo["origemTrabalhoId"].as_str().map(str::trim).filter(|s| !s.is_empty()) {
            crate::operacoes::conferir_origens(conn, pai, usuario_id, &tipo)?;
            let raiz = crate::operacoes::origem_do_carrinho(conn, pai)?;
            estado_limpo["origemTrabalhoId"] = json!(raiz);
        }
    }
    let mut estado_json = serde_json::to_string(&estado_limpo)?;
    if let Some(origem) = estado_limpo["origemTrabalhoId"].as_str().filter(|id| !id.trim().is_empty()) {
        if crate::operacoes::conclusao_do_trabalho(conn, origem)?.is_some() {
            return Err(Erro::validacao(
                "Este trabalho já foi concluído. Confira o que foi gravado antes de continuar.",
            ));
        }
    }
    if tipo == TIPO_PENDENCIAS_XML && estado_json.len() > RETRATO_PENDENCIAS_MAX {
        // Recusa antes de gravar: o retrato anterior continua guardado.
        return Err(Erro::validacao(
            "O trabalho ficou grande demais para guardar de uma vez. O que já estava guardado continua guardado.",
        ));
    }
    let mut resumo_sha256 = sha256_hex(&estado_json);

    let percurso_limpo =
        if d.percurso.is_array() { sanitizar_dizendo(&d.percurso, "percurso", &mut retirados) } else { json!([]) };
    let percurso_json = serde_json::to_string(&percurso_limpo)?;

    let titulo_limpo = sem_convite_nem_codigo(&d.titulo);
    if titulo_limpo != d.titulo {
        retirados.push("titulo".into());
    }
    let titulo_limpo = texto::limpar(&titulo_limpo);
    let titulo = if titulo_limpo.is_empty() {
        nome_do_tipo(&tipo).to_string()
    } else {
        titulo_limpo.chars().take(120).collect()
    };

    let base_atualizado_em = if !d.base_atualizado_em.trim().is_empty() {
        d.base_atualizado_em.trim().to_string()
    } else if !base_do_original.is_empty() {
        base_do_original
    } else {
        estado_base_no_banco(conn, &tipo, &alvo_id)?.1
    };

    let ms = agora_ms();
    let recuado = relogio_recuado_em(conn, dispositivo_id, ms)?;
    let agora = tempo::agora();

    // Procura o trabalho pelo id informado. Linhas `sem_conserto` ou de outro caixa (`conflito_origem <> 0`) nunca
    // são sobrescritas silenciosamente (ficam preservadas no banco para conferência/suporte).
    // 016 T081 F4: o rascunho que veio pela troca é da pessoa e continua aqui.
    // 016 T096 (B8 da rev016-codigo-1): sem id, a ficha começa outro trabalho; o anterior continua nos Rascunhos.
    // Só o assistente das pendências (um retrato por pessoa) continua a ser achado pela chave.
    if !d.id.trim().is_empty() && crate::operacoes::conclusao_do_trabalho(conn, d.id.trim())?.is_some() {
        return Err(Erro::validacao(format!("Este trabalho já foi concluído. {}", o_que_fazer_depois(&tipo))));
    }
    let existente: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT id, estado_json, resumo_sha256, base_atualizado_em FROM trabalho
              WHERE situacao IN ('aberto', 'abandonado') AND conflito_origem = 0
                AND (usuario_id = ?1 OR usuario_id IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1))
                AND (dispositivo_origem = ?2 OR pela_troca <> 0)
                AND ((?5 <> '' AND id = ?5)
                     OR (?5 = '' AND tipo = 'pendencias_xml' AND tipo = ?3 AND alvo_id = ?4))
              ORDER BY (?5 <> '' AND id = ?5) DESC, atualizado_ms DESC
              LIMIT 1",
            params![usuario_id, dispositivo_id, tipo, alvo_id, d.id.trim()],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?;

    // Revisão 11, 3.7: o cliente antigo não sobrescreve a versão recebida de outro caixa sem dizer qual retrato viu.
    exigir_resumo_se_compartilhado(conn, d.id.trim(), d.resumo_esperado.as_deref())?;
    if let Some(esperado) = d.resumo_esperado.as_deref() {
        let atual = existente.as_ref().map(|(_, _, resumo, _)| resumo.as_str());
        let esperado = if esperado.is_empty() { None } else { Some(esperado) };
        if atual != esperado {
            return Err(Erro::campo("resumoEsperado", TRABALHO_MUDOU));
        }
    }

    // Carrinho com id que sumiu (apagado em outro caixa com a tela aberta): a marca da conferência não pode se
    // perder na recriação. Se a linha ainda existe, herda a marca dela; se sumiu, pede a conferência.
    if existente.is_none()
        && !d.id.trim().is_empty()
        && matches!(tipo.as_str(), "receber" | "devolucao" | "caixa" | "compra" | TIPO_PENDENCIAS_XML)
    {
        return Err(Erro::campo("trabalhoId", "Rascunho indisponível. Confira os registros antes de continuar."));
    }
    let recriado = existente.is_none() && tipo == "venda" && !d.id.trim().is_empty();
    let exige_recriado: bool = recriado
        && conn.query_row(
            "SELECT COALESCE((SELECT exige_conferencia FROM trabalho WHERE id = ?1), 1)",
            [d.id.trim()],
            |l| l.get::<_, i64>(0),
        )? != 0;

    let id = match existente {
        Some((id_atual, est_ant, sha_ant, base_ant)) => {
            // Só promove a versão anterior para o slot de fallback se ela estiver íntegra (SHA-256 bate).
            let ant_integra = sha256_hex(&est_ant) == sha_ant;
            // Revisão 12, 2.3.A.2: a origem é do trabalho, não da tela. A tela que remonta o formulário regrava só os
            // campos que conhece; a origem guardada volta ao retrato (sem o campo, vazia ou trocada) e o resumo é o do
            // que foi gravado. Sem nada legível, segue sem origem: nunca recusa por isso.
            let mut voltou = false;
            if ant_integra && campos_ocultos && tipo == "peca" {
                let antes: Value = serde_json::from_str(&est_ant)?;
                preservar_custos(&antes, &mut estado_limpo);
                for campo in ["ficha", "base"] {
                    if let Some(ficha) = estado_limpo.get_mut(campo) {
                        preservar_custos(&antes[campo], ficha);
                    }
                }
                voltou = true;
            }
            if let Some(origem) = crate::operacoes::origem_guardada(conn, &id_atual)? {
                if crate::operacoes::conclusao_do_trabalho(conn, &origem)?.is_some() {
                    return Err(Erro::validacao(
                        "Este trabalho já foi concluído. Confira o que foi gravado antes de continuar.",
                    ));
                }
                if estado_limpo["origemTrabalhoId"].as_str() != Some(origem.as_str()) {
                    if let Some(retrato) = estado_limpo.as_object_mut() {
                        retrato.insert("origemTrabalhoId".into(), json!(origem));
                        voltou = true;
                    }
                }
            }
            // 024 T005: na anotação do gerente, a versão do original que ele viu também volta (a do retrato guardado).
            if let Some(vista) = ant_integra.then(|| anotacao::vista_no_retrato(&est_ant)).flatten() {
                if let Some(retrato) = estado_limpo.as_object_mut() {
                    retrato.insert(anotacao::VISTA.into(), json!(vista));
                    voltou = true;
                }
            }
            if voltou {
                estado_json = serde_json::to_string(&estado_limpo)?;
                if tipo == TIPO_PENDENCIAS_XML && estado_json.len() > RETRATO_PENDENCIAS_MAX {
                    return Err(Erro::validacao(
                        "O trabalho ficou grande demais para guardar de uma vez. O que já estava guardado continua guardado.",
                    ));
                }
                resumo_sha256 = sha256_hex(&estado_json);
            }
            if let Some(pai) = estado_limpo["origemTrabalhoId"].as_str().map(str::trim).filter(|p| !p.is_empty()) {
                // 024 T005 (N14): a anotação do gerente confere desde ela mesma. É só por ela que a origem no trabalho do
                // usuário desativado vale (`operacoes::conferir_origens`).
                let desde = if crate::operacoes::dono_do_que_o_gerente_anotou(conn, pai, usuario_id)?.is_some() {
                    id_atual.as_str()
                } else {
                    pai
                };
                crate::operacoes::conferir_origens(conn, desde, usuario_id, &tipo)?;
            }
            let base_final = if d.base_atualizado_em.trim().is_empty() && !base_ant.is_empty() {
                base_ant
            } else {
                base_atualizado_em
            };
            if ant_integra {
                conn.execute(
                    "UPDATE trabalho
                        SET titulo = ?1,
                            formato_versao = ?2,
                            estado_anterior_json = estado_json,
                            resumo_anterior_sha256 = resumo_sha256,
                            estado_json = ?3,
                            resumo_sha256 = ?4,
                            percurso_json = ?5,
                            base_atualizado_em = ?6,
                            concluida_resumo = CASE WHEN chave_operacao = ?7 THEN concluida_resumo ELSE '' END,
                            concluida_resultado = CASE WHEN chave_operacao = ?7 THEN concluida_resultado ELSE NULL END,
                            chave_operacao = ?7,
                            situacao = 'aberto',
                            conflito_origem = 0,
                            atualizado_em = ?8,
                            atualizado_ms = ?9,
                            guardado_aqui_ms = ?9,
                            anotado = ?11
                      WHERE id = ?10",
                    params![
                        titulo,
                        formato_versao,
                        estado_json,
                        resumo_sha256,
                        percurso_json,
                        base_final,
                        d.chave_operacao.trim(),
                        agora,
                        ms,
                        id_atual,
                        i64::from(d.anotar)
                    ],
                )?;
            } else {
                conn.execute(
                    "UPDATE trabalho
                        SET titulo = ?1,
                            formato_versao = ?2,
                            estado_json = ?3,
                            resumo_sha256 = ?4,
                            percurso_json = ?5,
                            base_atualizado_em = ?6,
                            concluida_resumo = CASE WHEN chave_operacao = ?7 THEN concluida_resumo ELSE '' END,
                            concluida_resultado = CASE WHEN chave_operacao = ?7 THEN concluida_resultado ELSE NULL END,
                            chave_operacao = ?7,
                            situacao = 'aberto',
                            conflito_origem = 0,
                            atualizado_em = ?8,
                            atualizado_ms = ?9,
                            guardado_aqui_ms = ?9,
                            anotado = ?11
                      WHERE id = ?10",
                    params![
                        titulo,
                        formato_versao,
                        estado_json,
                        resumo_sha256,
                        percurso_json,
                        base_final,
                        d.chave_operacao.trim(),
                        agora,
                        ms,
                        id_atual,
                        i64::from(d.anotar)
                    ],
                )?;
            }
            id_atual
        }
        None => {
            // Revisão 12, 2.3.A.1: a cópia nasce com a origem no próprio ID. Retirada a linha (em qualquer caixa), a
            // conclusão do trabalho continua achada pelo ID que a tela ainda tem, e a venda segue sem recusa.
            let novo_id = match estado_limpo["origemTrabalhoId"].as_str().map(str::trim).filter(|o| !o.is_empty()) {
                Some(origem) => format!("versao:{}:{}", crate::operacoes::raiz_do_trabalho(origem), tempo::novo_id()),
                None => tempo::novo_id(),
            };
            conn.execute(
                "INSERT INTO trabalho (
                    id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                    estado_json, resumo_sha256, estado_anterior_json, resumo_anterior_sha256,
                    percurso_json, base_atualizado_em, chave_operacao, situacao, conflito_origem,
                    criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms, anotado, exige_conferencia
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, NULL, ?10, ?11, ?12, 'aberto', 0, ?13, ?13, ?14, ?14, ?15, ?16)",
                params![
                    novo_id,
                    usuario_id,
                    dispositivo_id,
                    tipo,
                    alvo_id,
                    titulo,
                    formato_versao,
                    estado_json,
                    resumo_sha256,
                    percurso_json,
                    base_atualizado_em,
                    d.chave_operacao.trim(),
                    agora,
                    ms,
                    i64::from(d.anotar),
                    i64::from(exige_recriado)
                ],
            )?;
            novo_id
        }
    };

    let mut herda = false;
    if tipo == "venda" {
        if nova && !parte_de.is_empty() {
            herda = crate::operacoes::precisa_conferir(conn, &parte_de)?;
        }
        herda |= crate::operacoes::precisa_conferir(conn, &id)?;
    }
    if (d.exige_conferencia || herda) && tipo == "venda" {
        conn.execute("UPDATE trabalho SET exige_conferencia = 1 WHERE id = ?1 AND exige_conferencia = 0", [&id])?;
    }
    let guardado_hora = hora_local_curta(conn, &agora);
    let exige_conferencia: bool =
        conn.query_row("SELECT exige_conferencia FROM trabalho WHERE id = ?1", [&id], |l| l.get::<_, i64>(0))? != 0;
    if tipo == "venda" {
        crate::operacoes::registrar_vinculo(conn, &id, false)?;
    }
    Ok(TrabalhoGuardado {
        id,
        exige_conferencia,
        tipo,
        alvo_id,
        titulo,
        guardado_em: agora,
        guardado_hora,
        resumo_sha256,
        relogio_recuado: recuado,
        retirados,
    })
}

/// Resumo de um item de trabalho na lista `"Continuar de onde parou?"`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumoTrabalho {
    pub id: String,
    /// A versão que a tela viu: volta como `resumoEsperado` em quem for alterar ou concluir.
    pub resumo_sha256: String,
    pub usuario_id: String,
    pub usuario_nome: String,
    pub usuario_ativo: bool,
    pub dispositivo_origem: String,
    pub tipo: String,
    pub tipo_nome: String,
    pub alvo_id: String,
    pub titulo: String,
    pub formato_versao: i64,
    pub formato_incompativel: bool,
    pub situacao: String,
    pub conflito_origem: bool,
    pub conflito_base: bool,
    pub motivo_conflito: String,
    /// 016 T081 F5: o conflito é só o cadastro ter mudado depois do rascunho (ele existe). A ficha de peça e a de
    /// pessoa resolvem campo a campo, sem o aviso.
    pub cadastro_mudou: bool,
    pub usou_versao_anterior: bool,
    pub exige_conferencia: bool,
    pub ja_concluida: bool,
    /// Revisão 11, 3.1: a versão preservada (cópia concorrente) tem identidade estável; o título pode ser editado.
    /// Concluída a operação, ela continua aberta para conferência.
    pub versao_preservada: bool,
    pub resumo_concluida: String,
    pub criado_em: String,
    pub atualizado_em: String,
    pub atualizado_texto: String,
    /// T081: deixado para depois pelo "Anotar".
    pub anotado: bool,
    /// T081: a ficha ainda está aberta: o rascunho foi guardado nesta sessão da pessoa, neste computador, e não foi
    /// anotado. Some sozinho quando a ficha é salva (`trabalho_concluir`). Só o `listar` calcula; fora dele, `false`.
    pub em_andamento: bool,
    /// 016 T095 (análise 37, achado 5): no rascunho do fechamento (`caixa`), a sessão de caixa dele já foi fechada
    /// (onde quer que tenha sido). Só então a contagem anotada deixa de servir; aberta em outro computador, na gaveta
    /// da loja ou ainda não chegada pela troca, a contagem fica nos Rascunhos.
    pub caixa_fechado: bool,
    /// 024 T005: o motivo do descarte que quem está vendo escreveu e ainda não confirmou. Só o `listar` preenche.
    pub motivo_descarte: String,
    /// 024 T005 (N14): este rascunho é a anotação de um gerente: o id do trabalho do usuário desativado. Vazio nos outros.
    pub anotacao_de: String,
    /// 024 T005 (N14): no trabalho de um usuário desativado, a anotação mais nova do gerente que está vendo, se há.
    pub anotacao_id: String,
    /// 024: os campos de onde o filtro dos segredos tirou um texto ao abrir este rascunho (o de uma versão que ainda não
    /// tinha o filtro). O mesmo de `TrabalhoGuardado::retirados`.
    pub retirados: Vec<String>,
}

/// 016 T095: a sessão de caixa do rascunho de fechamento existe aqui e já foi fechada.
fn caixa_do_rascunho_fechado(conn: &Connection, sessao_id: &str) -> Resultado<bool> {
    if sessao_id.trim().is_empty() {
        return Ok(false);
    }
    Ok(conn
        .query_row("SELECT fechado_em IS NOT NULL FROM caixa_sessao WHERE id = ?1", [sessao_id.trim()], |l| l.get(0))
        .optional()?
        .unwrap_or(false))
}

/// Contagem de trabalhos de outros usuários ativos (`DR-3`: o gerente vê só que existem, sem abrir).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResumoOutrosAtivos {
    pub usuarios_com_trabalho: i64,
    pub total_trabalhos: i64,
}

/// Painel completo retornado por `trabalho_listar`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PainelTrabalhos {
    /// Trabalhos do próprio usuário neste caixa (`dispositivo_origem == disp`).
    pub meus: Vec<ResumoTrabalho>,
    /// Trabalhos que vieram num backup restaurado de outro caixa (`DR-6`: preservados e sinalizados).
    pub de_outro_caixa: Vec<ResumoTrabalho>,
    /// Só para gerente (`7b`): trabalhos deixados por usuários **desativados** (`usuario.ativo = 0`).
    pub de_usuarios_desativados: Vec<ResumoTrabalho>,
    /// Só para gerente (`DR-3`): existência de trabalhos de outros usuários **ativos** (sem mostrar conteúdo).
    pub outros_ativos: ResumoOutrosAtivos,
    /// A sessão anterior deste computador foi interrompida sem fechamento limpo?
    pub houve_interrupcao: bool,
    /// O relógio do computador recuou em relação às gravações anteriores (`T-03`)?
    pub relogio_recuado: bool,
    /// T081 ("nada se perde"): a sessão anterior desta pessoa neste computador caiu (travamento, falta de energia) e
    /// estes rascunhos dela ficaram abertos nela, o mais recente primeiro. A entrada avisa uma vez, com Continuar;
    /// `trabalho_queda_vista` faz o aviso não voltar. Os rascunhos continuam em `meus`.
    pub deixados_na_queda: Vec<String>,
}

/// Detalhe completo de um trabalho aberto para retomada (`trabalho_abrir` ou `trabalho_gerente_abrir`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrabalhoAberto {
    pub resumo: ResumoTrabalho,
    /// Retrato completo dos campos da tela (`Value::Null` se `sem_conserto`, `formato_incompativel` ou `ja_concluida`).
    pub estado: Value,
    /// Percurso da navegação contextual associado.
    pub percurso: Value,
    /// Sempre `true`: nenhuma recuperação conclui operação sozinha (`G3`, `G7`).
    pub rascunho: bool,
    /// Se `ja_concluida == true`, o resultado que `operacao_feita` guardou na primeira vez (`DR-7`).
    pub resultado_concluida: Value,
}

struct LinhaBruta {
    id: String,
    usuario_id: String,
    usuario_nome: String,
    usuario_ativo: bool,
    dispositivo_origem: String,
    tipo: String,
    alvo_id: String,
    titulo: String,
    formato_versao: i64,
    estado_json: String,
    resumo_sha256: String,
    estado_anterior_json: Option<String>,
    resumo_anterior_sha256: Option<String>,
    percurso_json: String,
    base_atualizado_em: String,
    chave_operacao: String,
    situacao: String,
    conflito_origem: bool,
    criado_em: String,
    atualizado_em: String,
    anotado: bool,
    /// 016 T081 F4: veio pela troca (é da pessoa, começado no outro computador) — não é cópia de backup.
    pela_troca: bool,
    /// 016 T081 F4: a última vez que foi guardado NESTE computador ("em andamento" e a queda são de cada um).
    guardado_aqui_ms: i64,
    /// 016 T092 (0040): a operação deste rascunho foi concluída (em qualquer computador da loja): o resumo e a resposta
    /// da primeira vez, gravados na transação da operação e vindos com o rascunho pela troca.
    concluida_resumo: String,
    concluida_resultado: Option<String>,
    exige_conferencia: bool,
}

/// 016 T081 F4: de outro computador sem ter vindo pela troca = veio num backup (`DR-6`).
fn de_outro_caixa(l: &LinhaBruta, dispositivo_atual: &str) -> bool {
    l.conflito_origem || (l.dispositivo_origem != dispositivo_atual && !l.pela_troca)
}

/// Avalia a integridade (2 versões + SHA-256), compatibilidade de formato, prazo de 30 dias (`DR-5`),
/// conflito de origem (`DR-6`), conflito com o banco (`base_atualizado_em`) e conclusão prévia (`DR-7`).
fn avaliar_linha(
    conn: &Connection,
    dispositivo_atual: &str,
    relogio_recuado: bool,
    l: &LinhaBruta,
) -> Resultado<(ResumoTrabalho, Value, Value, Value)> {
    let conflito_origem = de_outro_caixa(l, dispositivo_atual);
    let formato_incompativel = l.formato_versao <= 0 || l.formato_versao > FORMATO_ATUAL;

    let mut usou_versao_anterior = false;
    let mut sem_conserto = l.situacao == "sem_conserto";
    let mut estado_val = Value::Null;
    let mut retirados = Vec::new();
    let mut limpar = |v: Value| {
        if (&*l.tipo, &*l.alvo_id) == FILA_DE_COMPRAS {
            v
        } else {
            filtrar_retrato(&l.tipo, &v, &mut retirados)
        }
    };

    if !formato_incompativel {
        if sha256_hex(&l.estado_json) == l.resumo_sha256 {
            if let Ok(v) = serde_json::from_str::<Value>(&l.estado_json) {
                estado_val = limpar(v);
                sem_conserto = false;
            } else {
                sem_conserto = true;
            }
        } else {
            sem_conserto = true;
        }

        if sem_conserto {
            if let (Some(ant_json), Some(ant_sha)) = (&l.estado_anterior_json, &l.resumo_anterior_sha256) {
                if sha256_hex(ant_json) == *ant_sha {
                    if let Ok(v) = serde_json::from_str::<Value>(ant_json) {
                        estado_val = limpar(v);
                        sem_conserto = false;
                        usou_versao_anterior = true;
                        registro::anotar(&format!(
                            "recuperação do trabalho {}: versão mais nova corrompida; restaurada a versão anterior íntegra",
                            l.id
                        ));
                    }
                }
            }
            if sem_conserto {
                registro::anotar(&format!(
                    "recuperação do trabalho {}: estado corrompido e sem versão anterior válida (marcado sem_conserto)",
                    l.id
                ));
            }
        }
    }

    let corte_30d = tempo::dias_atras(DIAS_ABANDONADO);
    let situacao = if sem_conserto {
        "sem_conserto".to_string()
    } else if l.situacao == "abandonado" || (!relogio_recuado && l.atualizado_em < corte_30d) {
        "abandonado".to_string()
    } else {
        "aberto".to_string()
    };

    let (existe_base, atual_no_banco) = estado_base_no_banco(conn, &l.tipo, &l.alvo_id)?;
    let (conflito_base, motivo_conflito) = if conflito_origem {
        (
            false,
            "Este rascunho foi começado em outro computador e veio na restauração do backup. Ele fica preservado aqui para conferência, sem mudar de caixa sozinho."
                .to_string(),
        )
    } else if !l.alvo_id.trim().is_empty() && !existe_base {
        (
            true,
            "O cadastro que você estava editando não está mais na loja. Confira antes de salvar, para não cadastrar de novo por engano."
                .to_string(),
        )
    } else if !l.alvo_id.trim().is_empty()
        && !l.base_atualizado_em.trim().is_empty()
        && !atual_no_banco.is_empty()
        && atual_no_banco != l.base_atualizado_em
    {
        let detalhe = if atual_no_banco.contains('|') {
            "Este cadastro foi alterado depois que o rascunho começou. Confira as diferenças na tela antes de confirmar: nada foi gravado por cima."
                .to_string()
        } else {
            format!(
                "Este cadastro foi alterado depois que o rascunho começou (última alteração em {}). Confira as diferenças na tela antes de confirmar: nada foi gravado por cima.",
                data_hora_local(conn, &atual_no_banco)
            )
        };
        (true, detalhe)
    } else {
        (false, String::new())
    };
    let cadastro_mudou = conflito_base && existe_base && !l.alvo_id.trim().is_empty();

    let (ja_concluida, resumo_concluida, resultado_concluida) = match concluida_da_linha(conn, l)? {
        Some((res, val)) => (true, res, val),
        None => (false, String::new(), Value::Null),
    };

    let percurso_val = serde_json::from_str::<Value>(&l.percurso_json)
        .ok()
        .filter(Value::is_array)
        .map(|v| sanitizar_estado(&v))
        .unwrap_or_else(|| json!([]));

    let resumo = ResumoTrabalho {
        id: l.id.clone(),
        resumo_sha256: l.resumo_sha256.clone(),
        usuario_id: l.usuario_id.clone(),
        usuario_nome: l.usuario_nome.clone(),
        usuario_ativo: l.usuario_ativo,
        dispositivo_origem: l.dispositivo_origem.clone(),
        tipo: l.tipo.clone(),
        tipo_nome: nome_do_tipo(&l.tipo).to_string(),
        alvo_id: l.alvo_id.clone(),
        titulo: l.titulo.clone(),
        formato_versao: l.formato_versao,
        formato_incompativel,
        situacao,
        conflito_origem,
        conflito_base,
        motivo_conflito,
        cadastro_mudou,
        usou_versao_anterior,
        exige_conferencia: l.exige_conferencia,
        ja_concluida,
        versao_preservada: l.id.starts_with("versao:")
            || estado_val["origemTrabalhoId"].as_str().is_some_and(|id| !id.trim().is_empty() && id.trim()!=l.id.as_str())
            // A conclusão sobre a cópia não marcou o original divergente.
            || ((matches!(l.tipo.as_str(), "receber" | "peca" | "pessoa" | "os" | "compra" | "devolucao" | "caixa")
                || (l.tipo == "venda" && conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE trabalho_id=?1 AND id LIKE 'copia-%')",
                    [&l.id], |r| r.get::<_,bool>(0))?))
                && ja_concluida
                && (l.tipo == "venda" || l.concluida_resultado.is_none())
                && crate::operacoes::conclusao_legivel(conn, &l.id)?),
        resumo_concluida,
        criado_em: l.criado_em.clone(),
        atualizado_em: l.atualizado_em.clone(),
        atualizado_texto: data_hora_local(conn, &l.atualizado_em),
        anotado: l.anotado,
        em_andamento: false,
        caixa_fechado: l.tipo == "caixa" && caixa_do_rascunho_fechado(conn, &l.alvo_id)?,
        motivo_descarte: String::new(),
        // Só a cópia tem origem, e a origem está no próprio id.
        anotacao_de: if l.id.starts_with("versao:") {
            anotacao::original_de(conn, &l.id, &l.usuario_id)?.unwrap_or_default()
        } else {
            String::new()
        },
        anotacao_id: String::new(),
        retirados,
    };
    Ok((resumo, estado_val, percurso_val, resultado_concluida))
}

fn carregar_linhas(
    conn: &Connection,
    filtro_sql: &str,
    params_sql: &[&dyn rusqlite::ToSql],
) -> Resultado<Vec<LinhaBruta>> {
    let sql = format!(
        "SELECT t.id, t.usuario_id, COALESCE(u.nome, 'Usuário'), COALESCE(u.ativo, 0),
                t.dispositivo_origem, t.tipo, t.alvo_id, t.titulo, t.formato_versao,
                t.estado_json, t.resumo_sha256, t.estado_anterior_json, t.resumo_anterior_sha256,
                t.percurso_json, t.base_atualizado_em, t.chave_operacao, t.situacao,
                t.conflito_origem, t.criado_em, t.atualizado_em, t.atualizado_ms, t.anotado,
                t.pela_troca, t.guardado_aqui_ms, t.concluida_resumo, t.concluida_resultado,
                t.exige_conferencia
           FROM trabalho t
           LEFT JOIN usuario_vinculo j ON j.anterior=t.usuario_id
           LEFT JOIN usuario u ON u.id = COALESCE(j.principal,t.usuario_id)
          WHERE {filtro_sql}
          ORDER BY t.atualizado_ms DESC, t.atualizado_em DESC, t.id DESC"
    );
    let mut st = conn.prepare(&sql)?;
    let linhas = st
        .query_map(params_sql, |l| {
            Ok(LinhaBruta {
                id: l.get(0)?,
                usuario_id: l.get(1)?,
                usuario_nome: l.get(2)?,
                usuario_ativo: l.get::<_, i64>(3)? != 0,
                dispositivo_origem: l.get(4)?,
                tipo: l.get(5)?,
                alvo_id: l.get(6)?,
                titulo: l.get(7)?,
                formato_versao: l.get(8)?,
                estado_json: l.get(9)?,
                resumo_sha256: l.get(10)?,
                estado_anterior_json: l.get(11)?,
                resumo_anterior_sha256: l.get(12)?,
                percurso_json: l.get(13)?,
                base_atualizado_em: l.get(14)?,
                chave_operacao: l.get(15)?,
                situacao: l.get(16)?,
                conflito_origem: l.get::<_, i64>(17)? != 0,
                criado_em: l.get(18)?,
                atualizado_em: l.get(19)?,
                anotado: l.get::<_, i64>(21)? != 0,
                pela_troca: l.get::<_, i64>(22)? != 0,
                guardado_aqui_ms: l.get(23)?,
                concluida_resumo: l.get(24)?,
                concluida_resultado: l.get(25)?,
                exige_conferencia: l.get::<_, i64>(26)? != 0,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    Ok(linhas)
}

/// 7b: os trabalhos deixados por usuários **desativados** (`u.ativo = 0`) neste computador, para um gerente.
/// 024 T005 (N7): é a mesma conta do aviso.
pub fn dos_desativados(conn: &Connection, dispositivo_atual: &str, gerente_id: &str) -> Resultado<Vec<ResumoTrabalho>> {
    let linhas = carregar_linhas(
        conn,
        "t.usuario_id <> ?1 AND (t.dispositivo_origem = ?2 OR t.pela_troca <> 0) AND t.conflito_origem = 0 AND COALESCE(u.ativo, 0) = 0 AND t.tipo <> 'pendencias_xml'",
        &[&gerente_id, &dispositivo_atual],
    )?;
    if linhas.is_empty() {
        return Ok(Vec::new());
    }
    let recuado = relogio_recuado_em(conn, dispositivo_atual, agora_ms())?;
    let mut lista = Vec::new();
    for l in &linhas {
        let (mut resumo, ..) = avaliar_linha(conn, dispositivo_atual, recuado, l)?;
        resumo.anotacao_id = anotacao_do_gerente(conn, &l.id, gerente_id)?;
        lista.push(resumo);
    }
    Ok(lista)
}

/// A anotação mais nova deste gerente sobre este trabalho; vazio quando não há.
fn anotacao_do_gerente(conn: &Connection, original: &str, gerente_id: &str) -> Resultado<String> {
    let ligadas = anotacao::deste(conn, original)?;
    Ok(ligadas.into_iter().find(|(_, autor)| autor == gerente_id).map(|(id, _)| id).unwrap_or_default())
}

/// Lista os trabalhos disponíveis para quem está conectado (`REC-1` a `REC-5`).
/// Puramente leitura (`SELECT`), seguro também em conexões `query_only`.
pub fn listar(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    gerente: bool,
) -> Resultado<PainelTrabalhos> {
    let instante = agora_ms();
    let recuado = relogio_recuado_em(conn, dispositivo_atual, instante)?;

    // T081: as duas últimas sessões desta pessoa neste computador (a de agora e a anterior), pelo começo (ms) e pela
    // marca de fechamento: `limpa = 0` na anterior é queda (travou, faltou energia), ainda não avisada.
    let sessoes: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT aberta_ms, limpa FROM sessao_local
              WHERE dispositivo_id = ?1 AND usuario_id = ?2
              ORDER BY id DESC
              LIMIT 2",
        )?
        .query_map(params![dispositivo_atual, usuario_id], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let inicio_agora = sessoes.first().map(|s| s.0);
    let inicio_queda = sessoes.get(1).filter(|s| s.1 == 0).map(|s| s.0);

    let proprias = carregar_linhas(conn, "COALESCE(j.principal,t.usuario_id) = ?1", &[&usuario_id])?;
    let mut meus = Vec::new();
    let mut de_outro_caixa = Vec::new();
    let mut deixados_na_queda = Vec::new();
    for l in &proprias {
        let (mut resumo, ..) = avaliar_linha(conn, dispositivo_atual, recuado, l)?;
        if resumo.conflito_origem {
            de_outro_caixa.push(resumo);
        } else {
            let aberto = resumo.situacao == "aberto" && !resumo.ja_concluida && !l.anotado;
            if let Some(agora) = inicio_agora {
                // 016 T081 F4: pelo que foi guardado NESTE computador (o que veio da troca não é "em andamento" aqui).
                // Até confirmar a correção do relógio, proteger o trabalho que pode estar aberto.
                // Confirmada, a data antiga adiantada não pertence a esta entrada.
                resumo.em_andamento = aberto
                    && l.guardado_aqui_ms >= agora
                    && (recuado || l.guardado_aqui_ms <= instante.saturating_add(TOLERANCIA_RELOGIO_MS));
                if let Some(queda) = inicio_queda {
                    if aberto && l.guardado_aqui_ms >= queda && l.guardado_aqui_ms < agora {
                        deixados_na_queda.push(resumo.id.clone());
                    }
                }
            }
            meus.push(resumo);
        }
    }

    let mut de_usuarios_desativados = Vec::new();
    let mut outros_ativos = ResumoOutrosAtivos { usuarios_com_trabalho: 0, total_trabalhos: 0 };

    if gerente {
        // DR-3 + DR-6: trabalhos de outro caixa vindos em backup de terceiros só mostram detalhes
        // quando pertencem a usuários DESATIVADOS (7b). Trabalhos de outros usuários ATIVOS nunca
        // expõem título nem conteúdo ao gerente (entram apenas na contagem agregada `outros_ativos`).
        let outros_caixas = carregar_linhas(
            conn,
            "t.usuario_id <> ?1 AND COALESCE(u.ativo, 0) = 0 AND t.tipo <> 'pendencias_xml' AND (t.conflito_origem <> 0 OR (t.dispositivo_origem <> ?2 AND t.pela_troca = 0))",
            &[&usuario_id, &dispositivo_atual],
        )?;
        for l in &outros_caixas {
            let (resumo, ..) = avaliar_linha(conn, dispositivo_atual, recuado, l)?;
            de_outro_caixa.push(resumo);
        }

        de_usuarios_desativados = dos_desativados(conn, dispositivo_atual, usuario_id)?;

        // DR-3: para usuários ATIVOS diferentes do gerente atual (locais ou de backup),
        // só a contagem/existência, sem abrir nem listar títulos/conteúdo. 016 T036 (D6): o retrato do assistente de
        // pendências fica só na contagem, mesmo o de quem foi desativado.
        let (usuarios_cnt, total_cnt): (i64, i64) = conn.query_row(
            "SELECT COUNT(DISTINCT t.usuario_id), COUNT(*)
               FROM trabalho t
               LEFT JOIN usuario_vinculo j ON j.anterior=t.usuario_id
               JOIN usuario u ON u.id = COALESCE(j.principal,t.usuario_id)
              WHERE u.id <> ?1 AND (u.ativo = 1 OR t.tipo = 'pendencias_xml')",
            params![usuario_id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )?;
        outros_ativos = ResumoOutrosAtivos { usuarios_com_trabalho: usuarios_cnt, total_trabalhos: total_cnt };
    }

    // 024 T005: o motivo por confirmar de cada um. Se não der para ler (um banco com defeito, de antes da 0047), a lista
    // aparece sem ele.
    let motivos = motivo::desta_pessoa(conn, usuario_id).unwrap_or_else(|e| {
        registro::anotar(&format!("motivos por confirmar: {e}"));
        Default::default()
    });
    for r in meus.iter_mut().chain(&mut de_outro_caixa).chain(&mut de_usuarios_desativados) {
        r.motivo_descarte = motivos.get(&r.id).cloned().unwrap_or_default();
    }

    // Houve interrupção na sessão ou abertura IMEDIATAMENTE anterior deste dispositivo?
    let abertura_atual = crate::operacoes::abertura_atual(conn).unwrap_or(0);
    let sessao_interrompida: bool = conn
        .query_row(
            "SELECT limpa = 0 FROM sessao_local
              WHERE dispositivo_id = ?1
              ORDER BY id DESC
              LIMIT 1 OFFSET 1",
            params![dispositivo_atual],
            |l| l.get(0),
        )
        .optional()?
        .unwrap_or(false);
    let programa_caiu: bool = abertura_atual > 1
        && conn
            .query_row(
                "SELECT (limpa = 0 OR com_erro = 1) FROM programa_abertura
                  WHERE numero < ?1
                  ORDER BY numero DESC
                  LIMIT 1",
                params![abertura_atual],
                |l| l.get(0),
            )
            .optional()?
            .unwrap_or(false);

    Ok(PainelTrabalhos {
        meus,
        de_outro_caixa,
        de_usuarios_desativados,
        outros_ativos,
        houve_interrupcao: sessao_interrompida || programa_caiu,
        relogio_recuado: recuado,
        deixados_na_queda,
    })
}

/// T081: o aviso "Você tinha N rascunho(s) em andamento" já foi mostrado. A sessão anterior que caiu, desta pessoa
/// neste computador, fica marcada (`limpa = 2`: caiu e já foi avisada), e o aviso não volta. Os rascunhos ficam.
pub fn queda_vista(conn: &Connection, dispositivo_atual: &str, usuario_id: &str) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE sessao_local SET limpa = 2
          WHERE dispositivo_id = ?1 AND usuario_id = ?2 AND limpa = 0
            AND id < (SELECT MAX(id) FROM sessao_local WHERE dispositivo_id = ?1 AND usuario_id = ?2)",
        params![dispositivo_atual, usuario_id],
    )?)
}

use crate::operacoes::mesmo_dono;

/// Puramente leitura (`SELECT`).
pub fn abrir_meu(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    id: &str,
    tipo: &str,
    alvo_id: &str,
) -> Resultado<Option<TrabalhoAberto>> {
    let linhas = if !id.trim().is_empty() {
        carregar_linhas(conn, "t.id = ?1", &[&id.trim()])?
    } else {
        let t = tipo.trim();
        let a = alvo_do_tipo(t, alvo_id);
        let a = a.as_str();
        carregar_linhas(
            conn,
            "COALESCE(j.principal,t.usuario_id) = ?1 AND (t.dispositivo_origem = ?2 OR t.pela_troca <> 0) AND t.tipo = ?3 AND t.alvo_id = ?4 AND t.situacao IN ('aberto', 'abandonado')",
            &[&usuario_id, &dispositivo_atual, &t, &a],
        )?
    };
    let Some(l) = linhas.first() else {
        return Ok(None);
    };
    if !mesmo_dono(conn, usuario_id, &l.usuario_id)? {
        return Err(Erro::validacao(
            "Este trabalho pertence a outro usuário. Pelo sigilo do trabalho em andamento, só quem começou pode abrir.",
        ));
    }
    let recuado = relogio_recuado_em(conn, dispositivo_atual, agora_ms())?;
    let (resumo, estado_val, percurso_val, resultado_concluida) = avaliar_linha(conn, dispositivo_atual, recuado, l)?;
    if resumo.conflito_origem {
        return Err(Erro::validacao(
            "Este trabalho foi começado no computador anterior e veio de um backup restaurado. Ele não passa sozinho para este computador; quem começou pode descartá-lo no Início.",
        ));
    }
    // Revisão 11, 3.1: a versão preservada continua aberta para conferência pela identidade, não pelo título.
    let estado = if resumo.situacao == "sem_conserto"
        || resumo.formato_incompativel
        || (resumo.ja_concluida && !resumo.versao_preservada)
    {
        Value::Null
    } else {
        estado_val
    };
    Ok(Some(TrabalhoAberto { resumo, estado, percurso: percurso_val, rascunho: true, resultado_concluida }))
}

const TRABALHO_MUDOU: &str = "Este trabalho mudou em outro caixa. Abra a versão guardada antes de continuar.";

/// Na transação do efeito, confere autoria, destino e a versão completa exibida na tela.
pub(crate) fn janelinha_para_salvar(
    conn: &Connection,
    disp: &str,
    usuario: &str,
    alvo: &str,
    dados: &Value,
) -> Resultado<TrabalhoAberto> {
    let erro = || Erro::campo("trabalhoId", "Confira o rascunho antes de salvar.");
    let id = dados["trabalhoId"].as_str().unwrap_or_default().trim();
    if id.is_empty() || dados["chaveOperacao"].as_str().unwrap_or_default().trim().is_empty() {
        return Err(erro());
    }
    let t = abrir_meu(conn, disp, usuario, id, "", "")?.ok_or_else(erro)?;
    if t.resumo.tipo != "janelinha"
        || t.resumo.alvo_id != alvo
        || t.resumo.ja_concluida
        || t.resumo.usou_versao_anterior
        || !t.estado.is_object()
    {
        return Err(erro());
    }
    if dados["resumoEsperado"] != t.resumo.resumo_sha256 {
        return Err(Erro::campo("resumoEsperado", TRABALHO_MUDOU));
    }
    Ok(t)
}

/// A mesma conferência das categorias, dentro da transação da operação. Sem trabalho, valem
/// as chamadas antigas e as confirmações sem preenchimento (por exemplo, abrir sem troco).
pub(crate) fn confirmar_janelinha(
    tx: &Connection,
    disp: &str,
    usuario: &str,
    comando: &str,
    dados: &Value,
) -> Resultado<()> {
    if dados.get("trabalhoId").is_none() {
        return Ok(());
    }
    let t = janelinha_para_salvar(tx, disp, usuario, comando, dados)?;
    let e = &t.estado;
    let campos: &[&str] = match comando {
        "caixa_abrir" => &["valor"],
        "caixa_movimentar" => &["tipo", "valor", "motivo", "conta"],
        "encomenda_criar" => {
            &["clienteId", "clienteNome", "telefone", "produtoId", "descricao", "quantidade", "observacoes"]
        }
        "cheque_devolver" => &["id", "motivo", "divida"],
        "movimento_lancar" => &["contaId", "tipo", "valor", "data", "descricao", "categoriaId"],
        "transferir" => &["de", "para", "valor", "data", "descricao"],
        "conta_loja_salvar" => &["id", "nome", "tipo", "saldoInicial", "ativo"],
        "pagar_alterar" => {
            &["id", "descricao", "categoriaId", "documento", "valor", "vencimento", "competencia", "observacoes"]
        }
        "pagar_lancar" => &[
            "fornecedorId",
            "categoriaId",
            "descricao",
            "documento",
            "valor",
            "parcelas",
            "primeiroVencimento",
            "competencia",
        ],
        _ => &["id", "motivo"],
    };
    if e["chave"] != dados["chaveOperacao"]
        || campos.iter().any(|&k| e.get(k).is_none() || e.get(k) != dados.get(k))
        || (comando == "cheque_repassar" && (dados.get("contas").is_some() || dados.get("fornecedorId").is_some()))
    {
        return Err(Erro::campo("trabalhoId", "Confira o que ficou nos Rascunhos antes de confirmar."));
    }
    if comando == "caixa_movimentar"
        && !tx
            .prepare("SELECT 1 FROM caixa_sessao WHERE id=?1 AND dispositivo=?2 AND fechado_em IS NULL")?
            .exists(params![e["sessao"].as_str(), disp])?
    {
        return Err(Erro::campo("sessao", "O caixa mudou. Confira a gaveta antes de continuar."));
    }
    if comando == "caixa_abrir" {
        let ultimo: Option<String> = tx.query_row(
            "SELECT id FROM caixa_sessao WHERE dispositivo=?1 AND fechado_em IS NOT NULL ORDER BY aberto_em DESC, id LIMIT 1",
            [disp], |l| l.get(0),
        ).optional()?;
        if e["computador"] != disp || e["fechamento"] != ultimo.unwrap_or_default() {
            return Err(Erro::campo("sessao", "A gaveta mudou. Confira o caixa antes de abrir."));
        }
    }
    // Lançamentos ganham a marca da meta em marcar_feita. As demais
    // operações já têm um documento único e retiram a anotação aqui, como a categoria.
    if !crate::operacoes::comandos_do_tipo("janelinha").contains(&comando) {
        concluir(tx, disp, usuario, &t.resumo.id, "janelinha", comando, true)?;
    }
    Ok(())
}

/// Confere a versão dentro da mesma transação que vai alterar ou concluir o trabalho.
/// O resumo vazio representa ausência da linha; campo omitido não chama esta função.
pub fn conferir_resumo(conn: &Connection, id: &str, esperado: &str) -> Resultado<()> {
    let atual: Option<String> =
        conn.query_row("SELECT resumo_sha256 FROM trabalho WHERE id = ?1", [id.trim()], |l| l.get(0)).optional()?;
    let esperado = if esperado.is_empty() { None } else { Some(esperado) };
    if atual.as_deref() != esperado {
        return Err(Erro::campo("resumoEsperado", TRABALHO_MUDOU));
    }
    Ok(())
}

/// Revisão 11, 3.7: um cliente antigo não sobrescreve nem retira uma versão recebida de outro caixa sem dizer qual
/// retrato viu. A ausência da linha continua sendo tratada pelo comando que chamou esta função.
pub fn exigir_resumo_se_compartilhado(conn: &Connection, id: &str, esperado: Option<&str>) -> Resultado<()> {
    let id = id.trim();
    if id.is_empty() || esperado.is_some() {
        return Ok(());
    }
    // A consulta mora em `operacoes` (abaixo desta camada): a conclusão atômica também a usa, sem subir até aqui.
    if crate::operacoes::trabalho_compartilhado(conn, id)? {
        return Err(Erro::campo(
            "resumoEsperado",
            "Este trabalho também foi alterado em outro caixa. Atualize o aplicativo e abra a versão guardada antes de alterar ou retirar.",
        ));
    }
    Ok(())
}

/// O trabalho do próprio usuário sai dos Rascunhos: a operação dele foi concluída, ou a pessoa desfez tudo e não sobrou
/// nada para guardar. 024 T005 (N14): se este é a anotação de um gerente e a operação foi mesmo concluída, o trabalho do
/// usuário desativado sai junto, com o registro. O núcleo sabe quando a operação grava a conclusão (venda, recebimento,
/// cadastro, OS, compra, devolução e caixa); nos outros tipos, a tela diz (`concluido`).
pub fn concluir(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    id: &str,
    tipo: &str,
    alvo_id: &str,
    concluido: bool,
) -> Resultado<bool> {
    let concluiu = concluido || crate::operacoes::conclusao_do_trabalho(conn, id.trim())?.is_some();
    let junto = if concluiu { anotacao::encerra_junto(conn, dispositivo_atual, usuario_id, id.trim())? } else { None };
    let saiu = concluir_meu(conn, dispositivo_atual, usuario_id, id, tipo, alvo_id)?;
    if let Some(original) = junto.filter(|_| saiu) {
        let motivo = "Concluído pela anotação do gerente";
        gerente_concluir_desativado(conn, dispositivo_atual, usuario_id, &original, motivo)?;
    }
    Ok(saiu)
}

/// Remove o trabalho do próprio usuário quando a operação dele é concluída normalmente (`REC-1`).
pub fn concluir_meu(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    id: &str,
    tipo: &str,
    alvo_id: &str,
) -> Resultado<bool> {
    let apagados = if !id.trim().is_empty() {
        let dono: Option<(String, String, bool)> = conn
            .query_row(
                "SELECT usuario_id, dispositivo_origem, pela_troca <> 0 FROM trabalho WHERE id = ?1",
                [id.trim()],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
            )
            .optional()?;
        if let Some((u, disp, pela_troca)) = dono {
            if !mesmo_dono(conn, usuario_id, &u)? {
                return Err(Erro::validacao("Só o próprio usuário pode encerrar este trabalho."));
            }
            if disp != dispositivo_atual && !pela_troca {
                return Err(Erro::validacao(
                    "Este trabalho veio de outro caixa no backup e não pode ser encerrado como se fosse deste caixa.",
                ));
            }
        }
        crate::operacoes::antes_de_retirar(conn, id.trim())?;
        conn.execute(
            "DELETE FROM trabalho WHERE id = ?1 AND (usuario_id = ?2 OR usuario_id IN
              (SELECT anterior FROM usuario_vinculo WHERE principal=?2)) AND (dispositivo_origem = ?3 OR pela_troca <> 0)",
            params![id.trim(), usuario_id, dispositivo_atual],
        )?
    } else if tipo.trim() == TIPO_PENDENCIAS_XML {
        // 016 (T036, revisão 22): o alvo como o `guardar` e o `abrir_meu` o gravam (o assistente tem alvo próprio).
        let alvo = alvo_do_tipo(tipo.trim(), alvo_id);
        conn.execute(
            "DELETE FROM trabalho WHERE usuario_id = ?1 AND (dispositivo_origem = ?2 OR pela_troca <> 0)
                AND tipo = ?3 AND alvo_id = ?4 AND conflito_origem = 0",
            params![usuario_id, dispositivo_atual, tipo.trim(), alvo],
        )?
    } else {
        // 016 (B8): pela chave nada sai; o descarte de um trabalho vai sempre pelo id.
        0
    };
    Ok(apagados > 0)
}

/// Descarta o trabalho do próprio usuário, exigindo confirmação na tela e gravando no histórico (`REC-1`, `G9`).
pub fn descartar_meu(
    conn: &Connection,
    dispositivo_atual: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<()> {
    let id_limpo = id.trim();
    if id_limpo.is_empty() {
        return Err(Erro::validacao("Informe qual trabalho deve ser descartado."));
    }
    let linhas = carregar_linhas(conn, "t.id = ?1", &[&id_limpo])?;
    let Some(l) = linhas.first() else {
        return Err(Erro::validacao("Este trabalho já não está mais na lista."));
    };
    if !mesmo_dono(conn, usuario_id, &l.usuario_id)? {
        return Err(Erro::validacao(
            "Este trabalho pertence a outro usuário. Pelo sigilo do trabalho em andamento, só quem começou pode descartar.",
        ));
    }
    let m = texto::limpar(motivo);
    // 024 T005 (N14): a anotação do gerente e o trabalho do usuário desativado saem juntos.
    let junto = anotacao::encerra_junto(conn, dispositivo_atual, usuario_id, id_limpo)?;
    if junto.is_some() && m.chars().count() < 3 {
        return Err(Erro::campo(
            "motivo",
            "Este rascunho está ligado ao trabalho de um usuário desativado, e os dois saem juntos. Escreva o motivo (pelo menos 3 letras) para ficar no histórico.",
        ));
    }
    // Um rascunho que veio de outro computador na restauração não é descartado sozinho, mas quem o começou pode
    // descartá-lo (parecer 121 M-5: sem isso ele ficava no Início para sempre).
    crate::operacoes::antes_de_retirar(conn, id_limpo)?;
    conn.execute("DELETE FROM trabalho WHERE id = ?1", [id_limpo])?;
    let mut detalhes = vec![format!("{}: {}", nome_do_tipo(&l.tipo), l.titulo)];
    if !m.is_empty() {
        detalhes.push(format!("Motivo: {m}"));
    }
    auditoria::registrar(
        conn,
        dispositivo_atual,
        Some(usuario_id),
        "trabalho.descartar",
        "trabalho",
        id_limpo,
        &detalhes,
    )?;
    if let Some(original) = junto {
        gerente_descartar_desativado(conn, dispositivo_atual, usuario_id, &original, &m)?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Exceção restrita e auditável 7b (ES-5b / REC-2): trabalho de usuário desativado
// ---------------------------------------------------------------------------

fn validar_acesso_gerente_7b(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    id: &str,
) -> Resultado<(LinhaBruta, String)> {
    let id_limpo = id.trim();
    if id_limpo.is_empty() {
        return Err(Erro::validacao("Informe qual trabalho do usuário desativado deseja acessar."));
    }
    let linhas = carregar_linhas(conn, "t.id = ?1", &[&id_limpo])?;
    let Some(l) = linhas.into_iter().next() else {
        return Err(Erro::validacao("Este trabalho já não está mais guardado neste caixa."));
    };
    if de_outro_caixa(&l, dispositivo_atual) {
        return Err(Erro::validacao("Este trabalho foi começado em outro computador e veio de um backup restaurado."));
    }
    // 016 T036 (D6): o trabalho do assistente de pendências é só de quem começou; o gerente vê só a contagem.
    if l.tipo == TIPO_PENDENCIAS_XML && l.usuario_id != gerente_id {
        return Err(Erro::validacao(
            "Este trabalho é a conferência de pendências de outra pessoa. Pelo sigilo, só quem começou pode abrir.",
        ));
    }
    // Regra DR-3 + 7b: se o usuário está ATIVO (e não é o próprio gerente), acesso é estritamente proibido!
    if l.usuario_ativo && l.usuario_id != gerente_id {
        return Err(Erro::validacao(
            "Este trabalho pertence a um usuário ativo. Pela regra de sigilo, o gerente só pode abrir trabalhos de usuários que foram desativados.",
        ));
    }
    let (nome_gerente, eh_gerente_ativo): (String, bool) = conn
        .query_row("SELECT nome, ativo = 1 AND gerente = 1 FROM usuario WHERE id = ?1", [gerente_id], |r| {
            Ok((r.get(0)?, r.get(1)?))
        })
        .optional()?
        .unwrap_or_else(|| ("Gerente".to_string(), false));
    if !eh_gerente_ativo {
        return Err(Erro::campo("gerente", "Só um gerente ativo pode acessar o trabalho de um usuário desativado."));
    }
    Ok((l, nome_gerente))
}

/// `7b` (`REC-2`): o gerente abre o trabalho de um usuário **desativado**, gravando trilha auditável completa.
pub fn gerente_abrir_desativado(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<TrabalhoAberto> {
    let (l, nome_gerente) = validar_acesso_gerente_7b(conn, dispositivo_atual, gerente_id, id)?;
    let motivo_limpo = texto::limpar(motivo);
    let motivo_final = if motivo_limpo.is_empty() {
        "Conferência de trabalho deixado por usuário desativado".to_string()
    } else {
        motivo_limpo
    };
    let recuado = relogio_recuado_em(conn, dispositivo_atual, agora_ms())?;
    let (mut resumo, estado_val, percurso_val, resultado_concluida) =
        avaliar_linha(conn, dispositivo_atual, recuado, &l)?;
    let detalhes = vec![
        format!("Autor original: {} ({})", l.usuario_nome, l.usuario_id),
        format!("Gerente responsável: {nome_gerente} ({gerente_id})"),
        format!("Trabalho: {} · {}", nome_do_tipo(&l.tipo), l.titulo),
        format!("Ação: abriu para conferência · Motivo: {motivo_final}"),
    ];
    auditoria::registrar(
        conn,
        dispositivo_atual,
        Some(gerente_id),
        "trabalho.gerente_abrir",
        "trabalho",
        &l.id,
        &detalhes,
    )?;
    resumo.anotacao_id = anotacao_do_gerente(conn, &l.id, gerente_id)?;
    let estado = if resumo.situacao == "sem_conserto"
        || resumo.formato_incompativel
        || (resumo.ja_concluida && !resumo.versao_preservada)
    {
        Value::Null
    } else {
        estado_val
    };
    Ok(TrabalhoAberto { resumo, estado, percurso: percurso_val, rascunho: true, resultado_concluida })
}

/// `7b` (`REC-2`): o gerente registra a conclusão do trabalho deixado por um usuário **desativado**
/// (após finalizar a operação na tela), removendo o rascunho e gravando trilha auditável completa.
pub fn gerente_concluir_desativado(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<()> {
    let (l, nome_gerente) = validar_acesso_gerente_7b(conn, dispositivo_atual, gerente_id, id)?;
    // 016 (B7): a contagem de um caixa ainda aberto não sai por causa do fechamento de outro.
    if l.tipo == "caixa" && !caixa_do_rascunho_fechado(conn, &l.alvo_id)? {
        return Err(Erro::validacao("A contagem só sai dos Rascunhos depois que o caixa dela for fechado."));
    }
    let motivo_limpo = texto::limpar(motivo);
    let motivo_final = if motivo_limpo.is_empty() {
        "Conclusão de trabalho deixado por usuário desativado".to_string()
    } else {
        motivo_limpo
    };
    let anotacoes = anotacao::deste(conn, &l.id)?;
    crate::operacoes::antes_de_retirar(conn, &l.id)?;
    conn.execute("DELETE FROM trabalho WHERE id = ?1", [&l.id])?;
    let detalhes = vec![
        format!("Autor original: {} ({})", l.usuario_nome, l.usuario_id),
        format!("Gerente responsável: {nome_gerente} ({gerente_id})"),
        format!("Trabalho: {} · {}", nome_do_tipo(&l.tipo), l.titulo),
        format!("Ação: concluiu o trabalho · Motivo: {motivo_final}"),
    ];
    auditoria::registrar(
        conn,
        dispositivo_atual,
        Some(gerente_id),
        "trabalho.gerente_concluir",
        "trabalho",
        &l.id,
        &detalhes,
    )?;
    let motivo = "O trabalho ligado a esta anotação foi concluído";
    anotacao::encerrar_as_minhas(conn, dispositivo_atual, gerente_id, &anotacoes, motivo)
}

/// `7b` (`REC-2`): o gerente descarta o trabalho deixado por um usuário **desativado**, com motivo obrigatório
/// e trilha auditável completa.
pub fn gerente_descartar_desativado(
    conn: &Connection,
    dispositivo_atual: &str,
    gerente_id: &str,
    id: &str,
    motivo: &str,
) -> Resultado<()> {
    let (l, nome_gerente) = validar_acesso_gerente_7b(conn, dispositivo_atual, gerente_id, id)?;
    let motivo_limpo = texto::limpar(motivo);
    if motivo_limpo.chars().count() < 3 {
        return Err(Erro::campo(
            "motivo",
            "Informe o motivo do descarte (pelo menos 3 letras) para ficar no histórico.",
        ));
    }
    let anotacoes = anotacao::deste(conn, &l.id)?;
    if anotacoes.iter().any(|(_, autor)| autor != gerente_id) {
        return Err(Erro::validacao(
            "Há uma anotação de outro gerente ligada a este trabalho. Ela precisa ser concluída ou descartada antes, para nada do que ele escreveu se perder.",
        ));
    }
    crate::operacoes::antes_de_retirar(conn, &l.id)?;
    conn.execute("DELETE FROM trabalho WHERE id = ?1", [&l.id])?;
    let detalhes = vec![
        format!("Autor original: {} ({})", l.usuario_nome, l.usuario_id),
        format!("Gerente responsável: {nome_gerente} ({gerente_id})"),
        format!("Trabalho: {} · {}", nome_do_tipo(&l.tipo), l.titulo),
        format!("Ação: descartou o trabalho · Motivo: {motivo_limpo}"),
    ];
    auditoria::registrar(
        conn,
        dispositivo_atual,
        Some(gerente_id),
        "trabalho.gerente_descartar",
        "trabalho",
        &l.id,
        &detalhes,
    )?;
    anotacao::encerrar_as_minhas(conn, dispositivo_atual, gerente_id, &anotacoes, &motivo_limpo)
}

// ---------------------------------------------------------------------------
// REC-6 / ES-1: Fechar a janela durante uma operação crítica
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct AvaliarFechamentoEntrada {
    pub comando_ativo: String,
    pub tela_ativa: String,
    pub tem_rascunho_aberto: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AvaliacaoFechamento {
    pub em_andamento: bool,
    pub categoria: String,
    pub pode_cancelar_com_seguranca: bool,
    pub titulo: String,
    pub explicacao: String,
    pub texto_continuar: String,
    pub texto_sair: String,
}

/// O que está rodando, em palavras de quem usa: o nome interno do comando nunca aparece na tela.
fn o_que_esta_rodando(comando: &str) -> &'static str {
    match comando {
        "entrar" | "gerente_liberar" | "compra_conferir_autorizacao" | "fiscal_ligar" | "fiscal_ambiente_trocar" => {
            "A conferência da senha"
        }
        _ => "Uma operação",
    }
}

/// Avalia se há uma operação crítica em andamento ao pedir para fechar a janela (`ES-1` / `REC-6`).
/// - Explica claramente o que está em andamento;
/// - Quando dá para cancelar com segurança (backup comum, importação em lote entre itens, rascunho), oferece cancelar;
/// - Quando a operação é uma transação única ou troca de banco (`venda_concluir`, `receber_baixar`, `backup_restaurar`),
///   explica que precisa terminar para não deixar dúvida, mas **nunca prende a janela para sempre** (`texto_sair`
///   sempre presente após confirmação).
pub fn avaliar_fechamento(conn: &Connection, d: &AvaliarFechamentoEntrada) -> Resultado<AvaliacaoFechamento> {
    let mut cmd = d.comando_ativo.trim().to_string();
    let mut resumo_em_curso = String::new();
    if cmd.is_empty() {
        if let Some((c, r)) = conn
            .query_row(
                // Só as operações desta abertura: a linha deixada por uma abertura que caiu não está gravando agora.
                "SELECT comando, resumo FROM operacao_em_curso WHERE abertura = ?1 ORDER BY iniciada_ms DESC LIMIT 1",
                [crate::dados::operacoes::abertura_atual(conn)?],
                |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?)),
            )
            .optional()?
        {
            cmd = c;
            resumo_em_curso = r;
        }
    }

    if !cmd.is_empty() {
        let complemento =
            if resumo_em_curso.trim().is_empty() { String::new() } else { format!(" ({})", resumo_em_curso.trim()) };
        let av = match cmd.as_str() {
            "venda_concluir" | "receber_baixar" | "receber_lancar" | "devolucao_gravar" | "caixa_fechar"
            | "caixa_movimentar" | "pagar_pagar" | "compra_lancar" | "os_salvar" => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "transacao_critica".into(),
                pode_cancelar_com_seguranca: false,
                titulo: "Uma gravação importante está terminando".into(),
                explicacao: format!(
                    "O Rustinho está gravando a operação{complemento} neste instante. Ela precisa terminar para que o dinheiro e o estoque fiquem certos. Se a gravação travou e você precisar sair mesmo assim, o Rustinho desfaz o que não terminou e o seu rascunho mais recente continua guardado."
                ),
                texto_continuar: "Esperar terminar".into(),
                texto_sair: "Sair mesmo assim".into(),
            },
            // 016 T036 (T3-3): o lote de pendências grava as peças, os vínculos e as notas de uma vez.
            "xml_lote_aplicar" | "xml_lote_desfazer" => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "transacao_critica".into(),
                pode_cancelar_com_seguranca: false,
                titulo: "Uma gravação importante está terminando".into(),
                explicacao: format!(
                    "O Rustinho está gravando as pendências escolhidas{complemento} neste instante. Ela precisa terminar para que as peças e as notas fiquem certas. Se a gravação travou e você precisar sair mesmo assim, o Rustinho desfaz o que não terminou e a sua conferência continua guardada."
                ),
                texto_continuar: "Esperar terminar".into(),
                texto_sair: "Sair mesmo assim".into(),
            },
            "compra_importar" | "importar_cadastros" => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "importacao".into(),
                pode_cancelar_com_seguranca: true,
                titulo: "Uma importação de arquivos está em andamento".into(),
                explicacao: format!(
                    "O Rustinho está importando os arquivos escolhidos{complemento}. Dá para cancelar e fechar com segurança: as notas já confirmadas ficam guardadas e as restantes podem ser importadas depois, sem duplicar nada."
                ),
                texto_continuar: "Continuar importando".into(),
                texto_sair: "Cancelar importação e sair".into(),
            },
            "backup_restaurar" => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "restauracao_backup".into(),
                pode_cancelar_com_seguranca: false,
                titulo: "A restauração do backup está em andamento".into(),
                explicacao: "O Rustinho está trocando os dados da loja pela cópia do backup. Essa etapa precisa terminar; se o programa for fechado agora, a restauração termina sozinha na próxima vez que o Rustinho abrir (nada fica misturado)."
                    .into(),
                texto_continuar: "Esperar a restauração".into(),
                texto_sair: "Sair mesmo assim".into(),
            },
            "backup_agora" | "backup_ao_fechar" | "backup_automatico" => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "backup".into(),
                pode_cancelar_com_seguranca: true,
                titulo: "Um backup está sendo gravado".into(),
                explicacao: "O Rustinho está gerando uma cópia de segurança dos dados da loja. Você pode esperar alguns segundos até terminar ou cancelar a cópia agora (os dados da loja e os backups anteriores continuam intactos)."
                    .into(),
                texto_continuar: "Esperar o backup".into(),
                texto_sair: "Cancelar backup e sair".into(),
            },
            outro => AvaliacaoFechamento {
                em_andamento: true,
                categoria: "operacao".into(),
                pode_cancelar_com_seguranca: true,
                titulo: "Há uma operação em andamento".into(),
                explicacao: format!(
                    "{}{complemento} ainda não terminou. Você pode esperar terminar ou fechar o Rustinho agora (o trabalho já guardado continua preservado).",
                    o_que_esta_rodando(outro)
                ),
                texto_continuar: "Esperar terminar".into(),
                texto_sair: "Fechar agora".into(),
            },
        };
        return Ok(av);
    }

    if d.tem_rascunho_aberto {
        let tela = d.tela_ativa.trim();
        let onde = if tela.is_empty() { "desta tela".to_string() } else { format!("da tela {tela}") };
        return Ok(AvaliacaoFechamento {
            em_andamento: true,
            categoria: "rascunho_guardado".into(),
            pode_cancelar_com_seguranca: true,
            titulo: "Fechar o Rustinho com trabalho em andamento?".into(),
            explicacao: format!(
                "O preenchimento {onde} já está guardado neste caixa. Ao entrar de novo, o Rustinho oferece “Continuar de onde parou?” como rascunho, sem concluir nada sozinho."
            ),
            texto_continuar: "Continuar trabalhando".into(),
            texto_sair: "Guardar e sair".into(),
        });
    }

    Ok(AvaliacaoFechamento {
        em_andamento: false,
        categoria: String::new(),
        pode_cancelar_com_seguranca: true,
        titulo: String::new(),
        explicacao: String::new(),
        texto_continuar: String::new(),
        texto_sair: "Sair".into(),
    })
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::Resultado;
    use crate::recuperacao::{self, GuardarEntrada};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "trabalho_abrir", classe: Classe::Leitura, funcao: trabalho_abrir },
        Comando { nome: "trabalho_concluir", classe: Classe::Caixa, funcao: trabalho_concluir },
        Comando { nome: "trabalho_descartar", classe: Classe::Caixa, funcao: trabalho_descartar },
        Comando { nome: "trabalho_gerente_abrir", classe: Classe::Gerente("usuarios"), funcao: trabalho_gerente_abrir },
        Comando {
            nome: "trabalho_gerente_concluir",
            classe: Classe::Gerente("usuarios"),
            funcao: trabalho_gerente_concluir,
        },
        Comando {
            nome: "trabalho_gerente_descartar",
            classe: Classe::Gerente("usuarios"),
            funcao: trabalho_gerente_descartar,
        },
        Comando { nome: "trabalho_guardar", classe: Classe::Caixa, funcao: trabalho_guardar },
        Comando { nome: "trabalho_listar", classe: Classe::Leitura, funcao: trabalho_listar },
        Comando { nome: "trabalho_motivo_guardar", classe: Classe::Caixa, funcao: trabalho_motivo_guardar },
        Comando { nome: "trabalho_queda_vista", classe: Classe::Caixa, funcao: trabalho_queda_vista },
    ];

    /// 024 T005: o motivo do descarte, enquanto a pessoa escreve. `retirados`, como no `trabalho_guardar`.
    fn trabalho_motivo_guardar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AcaoTrabalhoEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let retirou = recuperacao::motivo::guardar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        tx.commit()?;
        Ok(json!({ "guardado": true, "retirados": if retirou { vec!["motivo"] } else { vec![] } }))
    }

    fn trabalho_queda_vista(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        let n = recuperacao::queda_vista(p.conn, p.disp, p.usuario_id)?;
        Ok(json!({ "marcadas": n }))
    }

    fn trabalho_guardar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        // A tela pode ter aberto antes da liberação. Essa indicação só conserva
        // o que já estava guardado e nunca concede permissão para ler os campos.
        let abriu_sem_custos = dados["camposOcultos"].as_bool() == Some(true);
        let d: GuardarEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let ocultos = d.tipo.trim().eq_ignore_ascii_case("peca")
            && (abriu_sem_custos || !p.acesso.pode_sem_senha(&tx, "custos_ficha")?);
        let r = recuperacao::guardar_retrato(&tx, p.disp, p.usuario_id, d, ocultos)?;
        tx.commit()?;
        Ok(json!(r))
    }

    fn trabalho_listar(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        Ok(json!(recuperacao::listar(p.conn, p.disp, p.usuario_id, p.gerente)?))
    }

    fn trabalho_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AbrirEntrada = ler(dados)?;
        let mut aberto = recuperacao::abrir_meu(p.conn, p.disp, p.usuario_id, &d.id, &d.tipo, &d.alvo_id)?;
        if let Some(r) = aberto.as_mut().filter(|r| r.resumo.tipo == "peca") {
            if !p.pode_sem_senha("custos_ficha")? {
                crate::produtos::restringir_ficha_guardada(&mut r.estado);
                for campo in ["ficha", "base"] {
                    if let Some(f) = r.estado.get_mut(campo) {
                        crate::produtos::restringir_ficha_guardada(f);
                    }
                }
                crate::produtos::restringir_ficha_guardada(&mut r.resultado_concluida);
            }
        }
        Ok(json!(aberto))
    }

    fn trabalho_concluir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AbrirEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        recuperacao::exigir_resumo_se_compartilhado(&tx, &d.id, d.resumo_esperado.as_deref())?;
        if let Some(esperado) = d.resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &d.id, esperado)?;
        }
        let removido = recuperacao::concluir(&tx, p.disp, p.usuario_id, &d.id, &d.tipo, &d.alvo_id, d.concluido)?;
        tx.commit()?;
        Ok(json!({ "removido": removido }))
    }

    fn trabalho_descartar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AcaoTrabalhoEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        recuperacao::exigir_resumo_se_compartilhado(&tx, &d.id, d.resumo_esperado.as_deref())?;
        if let Some(esperado) = d.resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &d.id, esperado)?;
        }
        recuperacao::descartar_meu(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        tx.commit()?;
        Ok(json!({ "descartado": true }))
    }

    fn trabalho_gerente_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AcaoTrabalhoEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let aberto = recuperacao::gerente_abrir_desativado(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        tx.commit()?;
        Ok(json!(aberto))
    }

    fn trabalho_gerente_concluir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AcaoTrabalhoEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        recuperacao::exigir_resumo_se_compartilhado(&tx, &d.id, d.resumo_esperado.as_deref())?;
        if let Some(esperado) = d.resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &d.id, esperado)?;
        }
        recuperacao::gerente_concluir_desativado(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        tx.commit()?;
        Ok(json!({ "concluido": true }))
    }

    fn trabalho_gerente_descartar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: AcaoTrabalhoEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        recuperacao::exigir_resumo_se_compartilhado(&tx, &d.id, d.resumo_esperado.as_deref())?;
        if let Some(esperado) = d.resumo_esperado.as_deref() {
            recuperacao::conferir_resumo(&tx, &d.id, esperado)?;
        }
        recuperacao::gerente_descartar_desativado(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        tx.commit()?;
        Ok(json!({ "descartado": true }))
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct AbrirEntrada {
        id: String,
        tipo: String,
        alvo_id: String,
        resumo_esperado: Option<String>,
        /// 024 T005 (N14), só no `trabalho_concluir`: a operação foi mesmo concluída (veja [`recuperacao::concluir`]).
        concluido: bool,
    }

    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct AcaoTrabalhoEntrada {
        id: String,
        motivo: String,
        resumo_esperado: Option<String>,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::usuarios;

    #[test]
    fn dad11_abrir_consulta_a_conclusao_uma_vez() {
        use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        let b = Banco::em_memoria().unwrap();
        let gerente = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "1234", true).unwrap();
        usuarios::definir_gerente(&b.conn, &gerente.id, true).unwrap();
        let caixa = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "4321", true).unwrap();
        let g = guardar(
            &b.conn,
            &b.dispositivo,
            &caixa.id,
            GuardarEntrada {
                tipo: "os".into(),
                titulo: "OS de teste".into(),
                estado: json!({"defeito": "freio"}),
                ..Default::default()
            },
        )
        .unwrap();
        let leituras = Arc::new(AtomicUsize::new(0));
        let contador = Arc::clone(&leituras);
        b.conn
            .authorizer(Some(move |ctx: AuthContext<'_>| {
                if let AuthAction::Read { table_name: "trabalho_conclusao", column_name: "resultado" } = ctx.action {
                    contador.fetch_add(1, Ordering::Relaxed);
                }
                Authorization::Allow
            }))
            .unwrap();
        let meu = abrir_meu(&b.conn, &b.dispositivo, &caixa.id, &g.id, "", "").unwrap().unwrap();
        let pelo_autor = leituras.swap(0, Ordering::Relaxed);
        usuarios::alterar(&b.conn, &caixa.id, "Bia", false, None).unwrap();
        leituras.store(0, Ordering::Relaxed);
        let outro = gerente_abrir_desativado(&b.conn, &b.dispositivo, &gerente.id, &g.id, "Conferir OS").unwrap();
        assert_eq!(meu.estado["defeito"], "freio");
        assert_eq!(meu.estado, outro.estado);
        assert_eq!((pelo_autor, leituras.load(Ordering::Relaxed)), (1, 1));
    }

    #[test]
    fn rec1_duas_versoes_sha256_sanitizacao_e_fallback_de_corrupcao() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();

        // 1ª versão: com campos sensíveis que devem ser sanitizados antes de ir para o disco.
        let g1 = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                tipo: "peca".into(),
                alvo_id: String::new(),
                titulo: "Filtro de óleo 5W30".into(),
                estado: json!({
                    "nome": "Filtro de óleo 5W30",
                    "custo": "25,00",
                    "senhaGerente": "segredo-que-nunca-entra",
                    "pin": "9999",
                    "aninhado": { "token": "abc", "marca": "Tecfil" }
                }),
                percurso: json!([{ "tela": "TelaPecas", "senha": "123" }]),
                ..Default::default()
            },
        )
        .unwrap();

        let gravado_cru: String =
            b.conn.query_row("SELECT estado_json FROM trabalho WHERE id = ?1", [&g1.id], |l| l.get(0)).unwrap();
        assert!(!gravado_cru.contains("segredo-que-nunca-entra"), "senha vazou no banco: {gravado_cru}");
        assert!(!gravado_cru.contains("9999"), "pin vazou no banco: {gravado_cru}");
        assert!(!gravado_cru.contains("abc"), "token vazou no banco: {gravado_cru}");
        assert!(gravado_cru.contains("Tecfil"));

        // 2ª versão: move a 1ª para estado_anterior_json.
        let g2 = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                id: g1.id.clone(),
                tipo: "peca".into(),
                alvo_id: String::new(),
                titulo: "Filtro de óleo 5W30 Turbo".into(),
                estado: json!({
                    "nome": "Filtro de óleo 5W30 Turbo",
                    "custo": "29,90"
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(g1.id, g2.id, "atualiza o mesmo trabalho");

        // Corrompe estado_json da 2ª versão: abrir_meu deve recuperar automaticamente a 1ª versão!
        b.conn
            .execute("UPDATE trabalho SET estado_json = '{\"nome\":\"corrompido\"}' WHERE id = ?1", [&g1.id])
            .unwrap();
        let rec = abrir_meu(&b.conn, &b.dispositivo, &u.id, &g1.id, "", "").unwrap().unwrap();
        assert!(rec.resumo.usou_versao_anterior, "deve acusar que usou a versão anterior íntegra");
        assert_eq!(rec.resumo.situacao, "aberto");
        assert_eq!(rec.estado["nome"], "Filtro de óleo 5W30");
        assert_eq!(rec.estado["custo"], "25,00");
        assert!(rec.rascunho);

        // Corrompe também a versão anterior: vira sem_conserto sem pânico e sem apagar a linha.
        b.conn.execute("UPDATE trabalho SET estado_anterior_json = 'estrago' WHERE id = ?1", [&g1.id]).unwrap();
        let rec2 = abrir_meu(&b.conn, &b.dispositivo, &u.id, &g1.id, "", "").unwrap().unwrap();
        assert_eq!(rec2.resumo.situacao, "sem_conserto");
        assert_eq!(rec2.estado, Value::Null);
    }

    #[test]
    fn rec2_dr3_isolamento_entre_ativos_e_excecao_auditavel_7b_para_desativado() {
        let b = Banco::em_memoria().unwrap();
        let gerente = usuarios::criar(&b.conn, &b.dispositivo, "Gerente Ana", "12345678", true).unwrap();
        usuarios::definir_gerente(&b.conn, &gerente.id, true).unwrap();
        let caixa_ativo = usuarios::criar(&b.conn, &b.dispositivo, "Carlos", "12345678", true).unwrap();
        let caixa_saiu = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "12345678", true).unwrap();

        let t_carlos = guardar(
            &b.conn,
            &b.dispositivo,
            &caixa_ativo.id,
            GuardarEntrada {
                tipo: "venda".into(),
                titulo: "Venda de Carlos".into(),
                estado: json!({ "carrinho": [{ "produtoId": "p1", "quantidade": "2" }] }),
                ..Default::default()
            },
        )
        .unwrap();
        let t_bia = guardar(
            &b.conn,
            &b.dispositivo,
            &caixa_saiu.id,
            GuardarEntrada {
                tipo: "os".into(),
                titulo: "OS Gol placa ABC-1234".into(),
                estado: json!({ "placa": "ABC-1234", "defeito": "Freio" }),
                ..Default::default()
            },
        )
        .unwrap();

        // Enquanto ambos estão ativos:
        // 1) Carlos só vê o dele.
        let p_carlos = listar(&b.conn, &b.dispositivo, &caixa_ativo.id, false).unwrap();
        assert_eq!(p_carlos.meus.len(), 1);
        assert_eq!(p_carlos.meus[0].id, t_carlos.id);
        assert!(p_carlos.de_usuarios_desativados.is_empty());

        // 2) Gerente Ana vê apenas a contagem de 2 usuários ativos com 2 trabalhos (DR-3), e NÃO pode abrir nenhum!
        let p_ana = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert!(p_ana.meus.is_empty());
        assert!(p_ana.de_usuarios_desativados.is_empty());
        assert_eq!(p_ana.outros_ativos.usuarios_com_trabalho, 2);
        assert_eq!(p_ana.outros_ativos.total_trabalhos, 2);
        assert!(
            gerente_abrir_desativado(&b.conn, &b.dispositivo, &gerente.id, &t_carlos.id, "tentativa").is_err(),
            "DR-3: gerente não pode abrir trabalho de usuário ativo"
        );
        assert!(
            gerente_descartar_desativado(&b.conn, &b.dispositivo, &gerente.id, &t_carlos.id, "motivo valido").is_err(),
            "DR-3: gerente não pode descartar trabalho de usuário ativo"
        );

        // 3) Agora Bia é desativada (7b):
        usuarios::alterar(&b.conn, &caixa_saiu.id, "Bia", false, None).unwrap();
        let p_ana2 = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert_eq!(p_ana2.outros_ativos.usuarios_com_trabalho, 1);
        assert_eq!(p_ana2.de_usuarios_desativados.len(), 1);
        assert_eq!(p_ana2.de_usuarios_desativados[0].id, t_bia.id);

        // Gerente abre o trabalho de Bia (usuária desativada) e grava auditoria completa:
        let aberto =
            gerente_abrir_desativado(&b.conn, &b.dispositivo, &gerente.id, &t_bia.id, "Terminar OS da Bia").unwrap();
        assert_eq!(aberto.estado["placa"], "ABC-1234");
        assert!(aberto.rascunho);

        // Gerente descarta com motivo:
        gerente_descartar_desativado(&b.conn, &b.dispositivo, &gerente.id, &t_bia.id, "Cliente desistiu do orçamento")
            .unwrap();
        let hist = auditoria::historico(&b.conn, "trabalho", &t_bia.id, 10).unwrap();
        assert_eq!(hist.len(), 2, "abertura + descarte auditados: {hist:?}");
        assert_eq!(hist[0].acao, "trabalho.gerente_descartar");
        assert!(hist[0].detalhes.iter().any(|d| d.contains("Bia") && d.contains("Autor original")));
        assert!(hist[0].detalhes.iter().any(|d| d.contains("Gerente Ana") && d.contains("Gerente responsável")));
        assert!(hist[0].detalhes.iter().any(|d| d.contains("Cliente desistiu do orçamento")));
        assert_eq!(hist[1].acao, "trabalho.gerente_abrir");
    }

    #[test]
    fn dad09_retomar_a_classificacao_apos_duas_entradas_coerentes_sem_perder_o_historico() {
        for com_trabalho_futuro in [false, true] {
            let b = Banco::em_memoria().unwrap();
            let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
            let guardar_um = |nome: &str| {
                guardar(
                    &b.conn,
                    &b.dispositivo,
                    &u.id,
                    GuardarEntrada {
                        tipo: "pessoa".into(),
                        titulo: nome.into(),
                        estado: json!({"nome":nome}),
                        ..Default::default()
                    },
                )
                .unwrap()
                .id
            };
            let antigo = guardar_um("Teste antigo");
            let recente = guardar_um("Teste recente");
            let estado = |id: &str| {
                b.conn.query_row("SELECT situacao FROM trabalho WHERE id=?1", [id], |l| l.get::<_, String>(0)).unwrap()
            };
            b.conn
                .execute("UPDATE trabalho SET atualizado_em=?1 WHERE id=?2", params![tempo::dias_atras(35), antigo])
                .unwrap();
            let futuro = agora_ms() + 366 * 86_400_000;
            if com_trabalho_futuro {
                b.conn
                    .execute("UPDATE trabalho SET guardado_aqui_ms=?1 WHERE id=?2", params![futuro, recente])
                    .unwrap();
            } else {
                b.conn
                    .execute(
                        "INSERT INTO sessao_local(id,dispositivo_id,usuario_id,aberta_em,aberta_ms,limpa)
                    VALUES(1,?1,?2,?3,?4,1)",
                        params![b.dispositivo, u.id, tempo::agora(), futuro],
                    )
                    .unwrap();
            }
            registrar_entrada(&b.conn, &b.dispositivo, &u.id).unwrap();
            for _ in 0..3 {
                assert!(listar(&b.conn, &b.dispositivo, &u.id, false).unwrap().relogio_recuado);
                assert_eq!(estado(&antigo), "aberto");
            }
            encerrar_sessao(&b.conn, &b.dispositivo).unwrap();
            registrar_entrada(&b.conn, &b.dispositivo, &u.id).unwrap();
            let p = listar(&b.conn, &b.dispositivo, &u.id, false).unwrap();
            assert!(!p.relogio_recuado);
            assert_eq!(estado(&antigo), "abandonado");
            assert_eq!(estado(&recente), "aberto");
            assert_eq!(p.meus.len(), 2);
            if com_trabalho_futuro {
                let atual = guardar_um("Teste nesta sessão");
                let painel = listar(&b.conn, &b.dispositivo, &u.id, false).unwrap();
                let em_uso = |id: &str| painel.meus.iter().find(|r| r.id == id).unwrap().em_andamento;
                assert!(em_uso(&atual), "proteger o trabalho desta sessão");
                assert!(!em_uso(&recente), "a data futura de outra sessão não pode ocultar Descartar");
            }
            let n: i64 = b
                .conn
                .query_row("SELECT count(*) FROM sessao_local WHERE aberta_ms=?1", [futuro], |l| l.get(0))
                .unwrap();
            assert_eq!(n, if com_trabalho_futuro { 0 } else { 1 });
            assert!(relogio_recuado_em(&b.conn, &b.dispositivo, agora_ms() - 120_000).unwrap());
            b.conn
                .execute("UPDATE trabalho SET guardado_aqui_ms=?1 WHERE id=?2", params![futuro - 5_000, recente])
                .unwrap();
            assert!(listar(&b.conn, &b.dispositivo, &u.id, false).unwrap().relogio_recuado);
        }
    }

    #[test]
    fn rec3_dr5_trinta_dias_vira_abandonado_sem_apagar_e_t03_relogio_recuado_protege() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let g = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                tipo: "pessoa".into(),
                titulo: "Cliente Oficina Zé".into(),
                estado: json!({ "nome": "Oficina Zé" }),
                ..Default::default()
            },
        )
        .unwrap();

        // Retrocede atualizado_em do trabalho para 35 dias atrás:
        let antigo = tempo::dias_atras(35);
        b.conn.execute("UPDATE trabalho SET atualizado_em = ?1 WHERE id = ?2", params![antigo, g.id]).unwrap();

        // Caso T-03: se o relógio recuou (há uma sessão no futuro), NÃO marca como abandonado por engano!
        let futuro_ms = agora_ms() + 3_600_000;
        b.conn
            .execute(
                "INSERT INTO sessao_local (id, dispositivo_id, usuario_id, aberta_em, aberta_ms, limpa)
                 VALUES (1, ?1, ?2, ?3, ?4, 1)",
                params![b.dispositivo, u.id, tempo::agora(), futuro_ms],
            )
            .unwrap();
        let p_recuado = listar(&b.conn, &b.dispositivo, &u.id, false).unwrap();
        assert!(p_recuado.relogio_recuado);
        assert_eq!(p_recuado.meus[0].situacao, "aberto", "T-03: relógio recuado não rebaixa para abandonado");

        // Com relógio normal: aparece como "abandonado" e continua no banco (nunca apagado sozinho).
        b.conn.execute("DELETE FROM sessao_local", []).unwrap();
        sincronizar_classificacoes(&b.conn, &b.dispositivo, false).unwrap();
        let p_normal = listar(&b.conn, &b.dispositivo, &u.id, false).unwrap();
        assert!(!p_normal.relogio_recuado);
        assert_eq!(p_normal.meus.len(), 1);
        assert_eq!(p_normal.meus[0].situacao, "abandonado");
        let ainda_abre = abrir_meu(&b.conn, &b.dispositivo, &u.id, &g.id, "", "").unwrap().unwrap();
        assert_eq!(ainda_abre.estado["nome"], "Oficina Zé");
    }

    #[test]
    fn rec4_dr6_backup_de_outro_caixa_preserva_e_sinaliza_conflito_origem() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let g = guardar(
            &b.conn,
            "caixa-origem-A",
            &u.id,
            GuardarEntrada {
                tipo: "venda".into(),
                titulo: "Venda começada no Caixa A".into(),
                estado: json!({ "carrinho": [{ "produtoId": "p1", "quantidade": "1" }] }),
                ..Default::default()
            },
        )
        .unwrap();

        // Agora o banco é aberto no Caixa B (`b.dispositivo` != "caixa-origem-A"):
        sincronizar_classificacoes(&b.conn, &b.dispositivo, false).unwrap();
        let p = listar(&b.conn, &b.dispositivo, &u.id, true).unwrap();
        assert!(p.meus.is_empty(), "não entra como trabalho local do Caixa B");
        assert_eq!(p.de_outro_caixa.len(), 1, "fica preservado e sinalizado em de_outro_caixa");
        assert!(p.de_outro_caixa[0].conflito_origem);
        assert_eq!(p.de_outro_caixa[0].dispositivo_origem, "caixa-origem-A");
        assert!(
            abrir_meu(&b.conn, &b.dispositivo, &u.id, &g.id, "", "").is_err(),
            "DR-6: não abre no Caixa B trabalho começado no Caixa A"
        );

        // T023, parecer 121 M-5: o rascunho do computador anterior tem saída. Quem o começou descarta (a tela pede
        // confirmação); outra pessoa não (sigilo). Não muda de caixa sozinho, mas também não fica para sempre.
        let bia = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "12345678", false).unwrap();
        assert!(descartar_meu(&b.conn, &b.dispositivo, &bia.id, &g.id, "x").is_err(), "sigilo: só quem começou");
        descartar_meu(&b.conn, &b.dispositivo, &u.id, &g.id, "Descartado pelo usuário no Início").unwrap();
        assert!(listar(&b.conn, &b.dispositivo, &u.id, true).unwrap().de_outro_caixa.is_empty());
    }

    /// T023, parecer 121 B-2: os textos que podem chegar à tela não levam os códigos do plano (DR-6, DR-3, 7b).
    #[test]
    fn t023_textos_da_recuperacao_sem_codigos_do_plano() {
        let fonte = include_str!("mod.rs");
        let producao = fonte.split("#[cfg(test)]").next().unwrap();
        let achados: Vec<String> = producao
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim_start().starts_with("//") && l.contains('"'))
            .filter(|(_, l)| ["DR-", "REC-", "(7b)", "`"].iter().any(|c| l.contains(c)))
            .map(|(i, l)| format!("mod.rs:{}: {}", i + 1, l.trim()))
            .collect();
        assert!(achados.is_empty(), "{}", achados.join("\n"));
    }

    /// T039 M11: o cadastro que o rascunho editava não existe mais: a frase é a da tela, sem "banco de dados".
    #[test]
    fn t039_m11_cadastro_que_sumiu_tem_a_frase_da_tela() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let g = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                tipo: "peca".into(),
                alvo_id: "peca-que-nao-existe-mais".into(),
                titulo: "Filtro de ar".into(),
                estado: json!({ "ficha": { "nome": "Filtro de ar" } }),
                ..Default::default()
            },
        )
        .unwrap();
        let rec = abrir_meu(&b.conn, &b.dispositivo, &u.id, &g.id, "", "").unwrap().unwrap();
        assert!(rec.resumo.conflito_base, "o cadastro sumiu: é conflito");
        assert_eq!(
            rec.resumo.motivo_conflito,
            "O cadastro que você estava editando não está mais na loja. Confira antes de salvar, para não cadastrar de novo por engano."
        );
        assert!(!rec.resumo.motivo_conflito.contains("banco de dados"));
    }

    #[test]
    fn rec6_es1_avaliar_fechamento_explica_operacao_e_nao_prende_usuario() {
        let b = Banco::em_memoria().unwrap();
        let v = avaliar_fechamento(
            &b.conn,
            &AvaliarFechamentoEntrada { comando_ativo: "venda_concluir".into(), ..Default::default() },
        )
        .unwrap();
        assert!(v.em_andamento);
        assert!(!v.pode_cancelar_com_seguranca);
        assert!(!v.texto_sair.is_empty(), "ES-1: nunca prende a janela sem opção de saída");

        let imp = avaliar_fechamento(
            &b.conn,
            &AvaliarFechamentoEntrada { comando_ativo: "compra_importar".into(), ..Default::default() },
        )
        .unwrap();
        assert!(imp.em_andamento);
        assert!(imp.pode_cancelar_com_seguranca);
        assert!(imp.explicacao.contains("cancelar"));

        let bkp = avaliar_fechamento(
            &b.conn,
            &AvaliarFechamentoEntrada { comando_ativo: "backup_agora".into(), ..Default::default() },
        )
        .unwrap();
        assert!(bkp.em_andamento);
        assert!(bkp.pode_cancelar_com_seguranca);
    }

    /// Revisão 22 (achado 8): nenhum texto do fechamento usa palavra técnica ("banco", "transação", "SQL").
    #[test]
    fn r22_fechamento_sem_palavra_tecnica() {
        let b = Banco::em_memoria().unwrap();
        for cmd in [
            "venda_concluir",
            "xml_lote_aplicar",
            "xml_lote_desfazer",
            "compra_importar",
            "backup_restaurar",
            "backup_agora",
        ] {
            let a = avaliar_fechamento(
                &b.conn,
                &AvaliarFechamentoEntrada {
                    comando_ativo: cmd.into(),
                    tem_rascunho_aberto: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let tudo = format!("{} {} {} {}", a.titulo, a.explicacao, a.texto_continuar, a.texto_sair).to_lowercase();
            for palavra in ["banco", "transação", "transacao", "sql", "sqlite"] {
                assert!(!tudo.contains(palavra), "{cmd}: \"{palavra}\" em {tudo:?}");
            }
        }
    }

    /// T023, pareceres 121 M-2/M-3 e 122 M-2/M-3/B-5: a linha que sobrou de uma queda (abertura anterior) não vira
    /// "gravando neste instante"; nenhum nome interno de comando aparece; sem tela, a frase não quebra.
    #[test]
    fn t023_fechamento_sem_linha_velha_sem_nome_interno() {
        use crate::dados::operacoes;
        let b = Banco::em_memoria().unwrap();
        let caiu = operacoes::abrir_sessao(&b.conn).unwrap();
        b.conn
            .execute(
                "INSERT INTO operacao_em_curso (chave, comando, usuario_id, iniciada_em, iniciada_ms, abertura, resumo)
                 VALUES (x'01', 'venda_concluir', 'u', '2026-12-07T10:00:00', 1, ?1, 'Venda · R$ 150,00')",
                [caiu],
            )
            .unwrap();
        let agora = operacoes::abrir_sessao(&b.conn).unwrap();
        let v = avaliar_fechamento(&b.conn, &AvaliarFechamentoEntrada::default()).unwrap();
        assert!(!v.em_andamento, "a venda da abertura que caiu não está gravando agora: {v:?}");
        b.conn.execute("UPDATE operacao_em_curso SET abertura = ?1", [agora]).unwrap();
        let v = avaliar_fechamento(&b.conn, &AvaliarFechamentoEntrada::default()).unwrap();
        assert!(v.em_andamento && v.explicacao.contains("R$ 150,00"), "a desta abertura continua avisando: {v:?}");

        for cmd in ["entrar", "gerente_liberar", "fiscal_ligar", "operacao_em_andamento", "comando_que_ninguem_conhece"]
        {
            let a = avaliar_fechamento(
                &b.conn,
                &AvaliarFechamentoEntrada { comando_ativo: cmd.into(), ..Default::default() },
            )
            .unwrap();
            assert!(a.em_andamento && !a.texto_sair.is_empty(), "{cmd}: {a:?}");
            for t in [&a.titulo, &a.explicacao] {
                assert!(!t.contains('_') && !t.contains('“') && !t.contains(cmd), "{cmd}: nome interno na tela: {t}");
            }
        }

        b.conn.execute("DELETE FROM operacao_em_curso", []).unwrap();
        let r =
            avaliar_fechamento(&b.conn, &AvaliarFechamentoEntrada { tem_rascunho_aberto: true, ..Default::default() })
                .unwrap();
        assert!(r.em_andamento && !r.explicacao.contains("em na tela"), "{r:?}");
    }

    #[test]
    fn rec1_revalida_conflito_base_quando_cadastro_muda_no_banco_e_rec5_integra_operacao_feita() {
        let mut s = crate::Servico::em_memoria().unwrap();
        let chamar = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
            let txt = crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| s.chamar(cmd, x));
            serde_json::from_str(&txt).unwrap()
        };
        assert_eq!(
            chamar(
                &mut s,
                "configurar_inicio",
                json!({ "loja": "Loja R1", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" })
            )["ok"],
            true
        );

        // Cria uma peça inicial para editar:
        let mut f = chamar(&mut s, "produto_novo", json!({}))["dados"].clone();
        f["nome"] = json!("Pastilha Dianteira");
        f["custo"] = json!("40,00");
        let peca = chamar(&mut s, "produto_salvar", f)["dados"].clone();
        let pid = peca["id"].as_str().unwrap().to_string();
        let base_ts = peca["atualizadoEm"].as_str().unwrap().to_string();

        // Guarda um rascunho de edição dessa peça com a chave "chave-peca-r5":
        let g = chamar(
            &mut s,
            "trabalho_guardar",
            json!({
                "tipo": "peca",
                "alvoId": pid,
                "titulo": "Pastilha Dianteira Editada",
                "estado": { "ficha": { "id": pid, "nome": "Pastilha Dianteira Editada" } },
                "baseAtualizadoEm": base_ts,
                "chaveOperacao": "chave-peca-r5"
            }),
        );
        assert_eq!(g["ok"], true, "{g}");
        let tid = g["dados"]["id"].as_str().unwrap().to_string();

        // Simula alteração concorrente (de outro caixa) mudando atualizado_em da peça no banco:
        s.banco_para_teste()
            .conn
            .execute("UPDATE produto SET atualizado_em = '2099-01-01T12:00:00Z' WHERE id = ?1", [&pid])
            .unwrap();

        let aberto = chamar(&mut s, "trabalho_abrir", json!({ "id": tid }))["dados"].clone();
        assert_eq!(aberto["rascunho"], true, "G7: volta sempre como rascunho");
        assert_eq!(aberto["resumo"]["conflitoBase"], true, "deve detectar que a peça mudou no banco");
        assert!(aberto["resumo"]["motivoConflito"]
            .as_str()
            .unwrap()
            .contains("alterado depois que o rascunho começou"));
        // T081 F5: a ficha resolve campo a campo; o caso fica marcado.
        assert_eq!(aberto["resumo"]["cadastroMudou"], true, "{aberto}");

        // REC-5 / DR-7: se a operação com a mesma chaveOperacao ("chave-peca-r5") já foi concluída em operacao_feita:
        let mut f2 = peca;
        f2["nome"] = json!("Pastilha Dianteira Editada");
        f2["chaveOperacao"] = json!("chave-peca-r5");
        let salvo: Value = serde_json::from_str(&s.chamar("produto_salvar", &f2.to_string())).unwrap();
        assert_eq!(salvo["ok"], true, "{salvo}");

        let aberto_depois = chamar(&mut s, "trabalho_abrir", json!({ "id": tid }))["dados"].clone();
        assert_eq!(aberto_depois["resumo"]["jaConcluida"], true, "REC-5: reconhece que a chave já foi concluída");
        assert_eq!(aberto_depois["estado"], Value::Null, "não devolve formulário para não induzir reenvio");
        assert_eq!(aberto_depois["resultadoConcluida"]["nome"], "Pastilha Dianteira Editada");
    }

    /// 016 T081 F1, item 2 (dono, 09/12, "nada se perde"): a devolução, a lista de etiquetas e a contagem do
    /// fechamento do caixa guardam rascunho; o nome aparece nos Rascunhos, e o fechamento feito com a mesma chave
    /// é reconhecido como já concluído (o "Continuar" não fecha de novo).
    #[test]
    fn t081_devolucao_etiquetas_e_caixa_guardam_rascunho() {
        let mut s = crate::Servico::em_memoria().unwrap();
        let chamar = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
            let txt = crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| s.chamar(cmd, x));
            serde_json::from_str(&txt).unwrap()
        };
        assert_eq!(
            chamar(
                &mut s,
                "configurar_inicio",
                json!({ "loja": "Loja F1", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" })
            )["ok"],
            true
        );
        let abriu = chamar(&mut s, "caixa_abrir", json!({ "valor": "100" }));
        assert_eq!(abriu["ok"], true, "{abriu}");

        let mut ids = Vec::new();
        for (tipo, nome) in [
            ("devolucao", "Devolução de venda"),
            ("etiquetas", "Impressão de etiquetas"),
            ("caixa", "Fechamento do caixa"),
        ] {
            let g = chamar(
                &mut s,
                "trabalho_guardar",
                json!({
                    "tipo": tipo,
                    "alvoId": "",
                    "titulo": format!("Rascunho de {tipo}"),
                    "estado": { "motivo": "Peça errada", "contado": "123,45" },
                    "baseAtualizadoEm": "",
                    "chaveOperacao": format!("chave-{tipo}")
                }),
            );
            assert_eq!(g["ok"], true, "{tipo}: {g}");
            let id = g["dados"]["id"].as_str().unwrap().to_string();
            let aberto = chamar(&mut s, "trabalho_abrir", json!({ "id": id }))["dados"].clone();
            assert_eq!(aberto["resumo"]["tipoNome"], nome, "{aberto}");
            assert_eq!(aberto["estado"]["contado"], "123,45", "{aberto}");
            assert_eq!(aberto["resumo"]["jaConcluida"], false, "{aberto}");
            ids.push(id);
        }

        // O caixa foi fechado com a chave do rascunho (a queda veio depois de fechar): o rascunho não fecha de novo.
        let fechou: Value = serde_json::from_str(&s.chamar(
            "caixa_fechar",
            &json!({ "valor": "100", "motivo": "", "chaveOperacao": "chave-caixa" }).to_string(),
        ))
        .unwrap();
        assert_eq!(fechou["ok"], true, "{fechou}");
        let caixa = chamar(&mut s, "trabalho_abrir", json!({ "id": ids[2] }))["dados"].clone();
        assert_eq!(caixa["resumo"]["jaConcluida"], true, "{caixa}");
        let dev = chamar(&mut s, "trabalho_abrir", json!({ "id": ids[0] }))["dados"].clone();
        assert_eq!(dev["resumo"]["jaConcluida"], false, "{dev}");
    }

    #[test]
    fn rec4_backup_real_leva_rascunho_e_restaurar_em_outro_caixa_sinaliza_conflito() {
        let _vez = crate::backup::testes::um_por_vez();
        let pasta = std::env::temp_dir().join(format!("rustinho-rec4-bkp-{}-{}", std::process::id(), tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let db = pasta.join("rustinho.db");

        let disp_a: String;
        let tid: String;
        {
            let mut s = crate::Servico::abrir_para_teste(&db, false).unwrap();
            let chamar = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
                let txt =
                    crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| s.chamar(cmd, x));
                serde_json::from_str(&txt).unwrap()
            };
            chamar(
                &mut s,
                "configurar_inicio",
                json!({ "loja": "Loja Backup R1", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" }),
            );
            disp_a = s.banco_para_teste().dispositivo.clone();
            let g = chamar(
                &mut s,
                "trabalho_guardar",
                json!({
                    "tipo": "venda",
                    "titulo": "Carrinho no Caixa 1",
                    "estado": { "carrinho": [{ "produtoId": "p1", "quantidade": "3" }] }
                }),
            );
            assert_eq!(g["ok"], true, "{g}");
            tid = g["dados"]["id"].as_str().unwrap().to_string();
        }

        // Faz o backup consistente do Caixa 1 (DR-4: leva `trabalho` junto):
        let feito = crate::backup::fazer(&db, false).expect("backup com trabalho em andamento");

        // Restaura esse backup num segundo caixa (Caixa 2, com dispositivo_id diferente):
        let pasta_b = pasta.join("caixa2");
        std::fs::create_dir_all(&pasta_b).unwrap();
        let db_b = pasta_b.join("rustinho.db");
        {
            // 010 (B8 da revisão intermediária): na Beta, o segundo caixa recebe a cópia vazio (a reinstalação, pelas
            // boas-vindas); um computador com loja pelo caminho de antes recusaria a cópia de uma loja da Beta.
            let mut b2 = Banco::abrir(&db_b).unwrap();
            let disp_b = b2.dispositivo.clone();
            assert_ne!(disp_a, disp_b);
            crate::backup::restaurar(&mut b2.conn, Some(&db_b), &feito.arquivo, false, "12345678").unwrap();
        }
        {
            let b2 = Banco::abrir(&db_b).unwrap();
            let ana_id: String = b2.conn.query_row("SELECT id FROM usuario LIMIT 1", [], |l| l.get(0)).unwrap();
            let painel = listar(&b2.conn, &b2.dispositivo, &ana_id, true).unwrap();
            assert!(painel.meus.is_empty(), "DR-6: não abre como trabalho local do Caixa 2");
            assert_eq!(painel.de_outro_caixa.len(), 1, "DR-4 + DR-6: preservado e sinalizado em de_outro_caixa");
            assert_eq!(painel.de_outro_caixa[0].id, tid);
            assert!(painel.de_outro_caixa[0].conflito_origem);
            assert_eq!(painel.de_outro_caixa[0].dispositivo_origem, disp_a);
        }

        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn rec1_compra_e_receber_revalidam_base_real_sem_coluna_inexistente() {
        let mut s = crate::Servico::em_memoria().unwrap();
        let chamar = |s: &mut crate::Servico, cmd: &str, d: Value| -> Value {
            let txt = crate::apoio_chave::chamar(crate::api::NAO_REPETIR, cmd, &d.to_string(), |x| s.chamar(cmd, x));
            serde_json::from_str(&txt).unwrap()
        };
        assert_eq!(
            chamar(
                &mut s,
                "configurar_inicio",
                json!({ "loja": "Loja R2", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" })
            )["ok"],
            true
        );

        // 1) Cria cliente e parcela em conta_receber e valida tipo = "receber":
        let mut p = chamar(&mut s, "pessoa_nova", json!({ "papel": "cliente" }))["dados"].clone();
        p["nome"] = json!("Oficina Teste R2");
        let cli = chamar(&mut s, "pessoa_salvar", p)["dados"].clone();
        let cli_id = cli["id"].as_str().unwrap().to_string();
        assert_eq!(
            chamar(
                &mut s,
                "receber_lancar",
                json!({ "clienteId": cli_id, "descricao": "Caderno", "valor": "100,00", "parcelas": 1, "primeiroVencimento": "" })
            )["ok"],
            true
        );
        let conta = chamar(&mut s, "receber_cliente", json!({ "id": cli_id, "todas": false }))["dados"].clone();
        let base_rec = conta["revisaoBase"].as_str().unwrap().to_string();
        assert!(!base_rec.is_empty(), "ClienteConta deve expor revisaoBase");

        let gr = chamar(
            &mut s,
            "trabalho_guardar",
            json!({
                "tipo": "receber",
                "alvoId": cli_id,
                "titulo": "Recebimento · Oficina Teste R2",
                "estado": { "clienteId": cli_id, "marcadas": [] },
                "baseAtualizadoEm": base_rec
            }),
        );
        assert_eq!(gr["ok"], true, "{gr}");
        let rid = gr["dados"]["id"].as_str().unwrap().to_string();
        let ab_ok = chamar(&mut s, "trabalho_abrir", json!({ "id": rid }))["dados"].clone();
        assert_eq!(ab_ok["resumo"]["conflitoBase"], false, "sem mudança na conta não há conflito");
        assert_eq!(ab_ok["resumo"]["cadastroMudou"], false, "T081 F5: sem conflito, nada a resolver");

        // Lança nova dívida no crediário (muda conta_receber sem mexer em pessoa.atualizado_em). A tela de hoje manda
        // `trabalhoId` (vazio fora de um rascunho); sem o campo, a revisão 11 (3.7) recusa o contrato antigo.
        assert_eq!(
            chamar(
                &mut s,
                "receber_lancar",
                json!({ "clienteId": cli_id, "descricao": "Peça extra", "valor": "50,00", "parcelas": 1,
                        "primeiroVencimento": "", "trabalhoId": "" })
            )["ok"],
            true
        );
        let ab_conf = chamar(&mut s, "trabalho_abrir", json!({ "id": rid }))["dados"].clone();
        assert_eq!(
            ab_conf["resumo"]["conflitoBase"], true,
            "novo lançamento em conta_receber deve disparar conflitoBase"
        );
        assert!(!ab_conf["resumo"]["motivoConflito"].as_str().unwrap().contains('|'));

        // 2) Insere compra + compra_item no banco e valida tipo = "compra" (sem coluna inexistente `conferida_em`):
        let disp = s.banco_para_teste().dispositivo.clone();
        {
            let conn = &s.banco_para_teste().conn;
            conn.execute(
                "INSERT INTO compra (id, chave, numero, serie, emissao, fornecedor_id, total_produtos, total, situacao, dispositivo, criado_em)
                 VALUES ('cmp-r2', '35261112345678000199550010000001231000000010', '123', '1', '2026-11-20', ?1, 10000, 10000, 'rascunho', ?2, '2026-11-20T10:00:00Z')",
                params![cli_id, disp],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, unidade, quantidade, valor_produtos, acao, fator)
                 VALUES ('ci-r2-1', 'cmp-r2', 0, 'F01', 'Filtro teste', 'UN', 1000, 10000, 'nova', 1000)",
                [],
            )
            .unwrap();
        }
        let cmp = chamar(&mut s, "compra_abrir", json!({ "id": "cmp-r2" }))["dados"].clone();
        let base_cmp = cmp["revisaoBase"].as_str().unwrap().to_string();
        assert!(!base_cmp.is_empty(), "CompraFicha deve expor revisaoBase");

        let gc = chamar(
            &mut s,
            "trabalho_guardar",
            json!({
                "tipo": "compra",
                "alvoId": "cmp-r2",
                "titulo": "NF 123 · Fornecedor",
                "estado": { "compraId": "cmp-r2", "observacoes": "conferindo" },
                "baseAtualizadoEm": base_cmp
            }),
        );
        assert_eq!(gc["ok"], true, "guardar tipo compra não pode falhar no SQLite: {gc}");
        let cid = gc["dados"]["id"].as_str().unwrap().to_string();

        // Listar o painel no Início com trabalho de compra deve funcionar sem erro:
        let painel = chamar(&mut s, "trabalho_listar", json!({}));
        assert_eq!(painel["ok"], true, "trabalho_listar com compra deve funcionar: {painel}");
        let ab_cmp = chamar(&mut s, "trabalho_abrir", json!({ "id": cid }))["dados"].clone();
        assert_eq!(ab_cmp["resumo"]["conflitoBase"], false);

        // Alteração concorrente no item da compra dispara conflitoBase:
        s.banco_para_teste().conn.execute("UPDATE compra_item SET acao = 'ignorar' WHERE id = 'ci-r2-1'", []).unwrap();
        let ab_cmp_conf = chamar(&mut s, "trabalho_abrir", json!({ "id": cid }))["dados"].clone();
        assert_eq!(ab_cmp_conf["resumo"]["conflitoBase"], true, "alteração em compra_item deve disparar conflitoBase");
        assert!(!ab_cmp_conf["resumo"]["motivoConflito"].as_str().unwrap().contains('|'));
    }

    #[test]
    fn rec1_sanitizacao_chave_rede_e_pin_camel_case_e_sem_conserto_preservado() {
        let b = Banco::em_memoria().unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();

        let g1 = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                tipo: "peca".into(),
                titulo: "Teste segredos".into(),
                estado: json!({
                    "nome": "Correia",
                    "chave_rede": "SEGREDO-REDE-1",
                    "chaveRede": "SEGREDO-REDE-2",
                    "pinGerente": "4321",
                    "PINGerente": "8765",
                    "password": "pw",
                    "apiSecret": "sec",
                    "pino": "Pino de pistão 22mm"
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let cru: String =
            b.conn.query_row("SELECT estado_json FROM trabalho WHERE id = ?1", [&g1.id], |l| l.get(0)).unwrap();
        assert!(!cru.contains("SEGREDO-REDE-1") && !cru.contains("SEGREDO-REDE-2"), "chave_rede vazou: {cru}");
        assert!(!cru.contains("4321") && !cru.contains("8765"), "pin camelCase vazou: {cru}");
        assert!(!cru.contains("\"pw\"") && !cru.contains("\"sec\""), "password/secret vazou: {cru}");
        assert!(cru.contains("Pino de pistão 22mm"), "campo comum 'pino' não pode ser apagado: {cru}");

        // Corrompe o estado e sincroniza classificações -> persiste 'sem_conserto' no SQLite:
        b.conn.execute("UPDATE trabalho SET estado_json = 'corrompido' WHERE id = ?1", [&g1.id]).unwrap();
        sincronizar_classificacoes(&b.conn, &b.dispositivo, false).unwrap();
        let sit: String =
            b.conn.query_row("SELECT situacao FROM trabalho WHERE id = ?1", [&g1.id], |l| l.get(0)).unwrap();
        assert_eq!(sit, "sem_conserto", "sem_conserto deve ser persistido no banco");

        // Novo trabalho com mesma chave E mesmo `id` obsoleto (B3) NÃO colide em PK nem sobrescreve o sem_conserto:
        let g2 = guardar(
            &b.conn,
            &b.dispositivo,
            &u.id,
            GuardarEntrada {
                id: g1.id.clone(),
                tipo: "peca".into(),
                titulo: "Nova peça limpa".into(),
                estado: json!({ "nome": "Nova peça limpa" }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_ne!(g1.id, g2.id, "novo trabalho deve gerar novo id preservando a linha corrompida");
        let total: i64 = b.conn.query_row("SELECT COUNT(*) FROM trabalho", [], |l| l.get(0)).unwrap();
        assert_eq!(total, 2, "linha sem_conserto preservada junto com a nova");
    }

    #[test]
    fn rec2_dr3_outro_caixa_ativo_nao_vaza_e_relogio_e_interrupcao_isolados() {
        let b = Banco::em_memoria().unwrap();
        let gerente = usuarios::criar(&b.conn, &b.dispositivo, "Gerente Ana", "12345678", true).unwrap();
        usuarios::definir_gerente(&b.conn, &gerente.id, true).unwrap();
        let carlos = usuarios::criar(&b.conn, &b.dispositivo, "Carlos", "12345678", true).unwrap();

        // Trabalho de Carlos (ATIVO) vindo de outro caixa em backup:
        guardar(
            &b.conn,
            "caixa-backup-antigo",
            &carlos.id,
            GuardarEntrada {
                tipo: "venda".into(),
                titulo: "Venda secreta do Carlos".into(),
                estado: json!({ "cliente": "Sigiloso" }),
                ..Default::default()
            },
        )
        .unwrap();
        sincronizar_classificacoes(&b.conn, &b.dispositivo, false).unwrap();

        // Gerente NÃO pode ver título de Carlos (ativo) em de_outro_caixa (DR-3):
        let p = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert!(
            p.de_outro_caixa.is_empty(),
            "DR-3: trabalho de outro usuário ativo em backup não pode vazar em de_outro_caixa"
        );
        assert_eq!(p.outros_ativos.usuarios_com_trabalho, 1);
        assert_eq!(p.outros_ativos.total_trabalhos, 1);

        // Após desativar Carlos (7b), o gerente passa a enxergar em de_outro_caixa:
        usuarios::alterar(&b.conn, &carlos.id, "Carlos", false, None).unwrap();
        let p2 = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert_eq!(p2.de_outro_caixa.len(), 1);
        assert_eq!(p2.outros_ativos.total_trabalhos, 0);

        // Achado #13: sessão com relógio adiantado de OUTRO caixa não marca relogio_recuado no caixa atual:
        let futuro_ms = agora_ms() + 7_200_000;
        b.conn
            .execute(
                "INSERT INTO sessao_local (id, dispositivo_id, usuario_id, aberta_em, aberta_ms, limpa)
                 VALUES (10, 'outro-caixa-adiantado', ?1, ?2, ?3, 1)",
                params![gerente.id, tempo::agora(), futuro_ms],
            )
            .unwrap();
        assert!(!relogio_recuado_em(&b.conn, &b.dispositivo, agora_ms()).unwrap());

        // Achado #12: queda antiga + encerramento limpo subsequente não mantém houve_interrupcao para sempre:
        b.conn
            .execute(
                "INSERT INTO sessao_local (id, dispositivo_id, usuario_id, aberta_em, aberta_ms, limpa)
                 VALUES (11, ?1, ?2, ?3, ?4, 0)",
                params![b.dispositivo, gerente.id, tempo::agora(), agora_ms() - 5000],
            )
            .unwrap();
        registrar_entrada(&b.conn, &b.dispositivo, &gerente.id).unwrap();
        let p_queda = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert!(p_queda.houve_interrupcao, "sessão imediatamente anterior caiu (limpa = 0)");

        encerrar_sessao(&b.conn, &b.dispositivo).unwrap();
        registrar_entrada(&b.conn, &b.dispositivo, &gerente.id).unwrap();
        let p_limpo = listar(&b.conn, &b.dispositivo, &gerente.id, true).unwrap();
        assert!(!p_limpo.houve_interrupcao, "após encerramento limpo, sessão seguinte não acusa interrupção antiga");
    }

    // ---------------------------------------------------------------- 016 T036 (R1.28, D6): o trabalho do assistente

    /// O retrato do assistente de pendências, no formato que a tela (T038) guarda: a nota onde parou, a página, as
    /// marcas, os nomes editados e as puladas. Nenhuma dessas chaves pode ser apagada pelo sanitizador.
    fn retrato_assistente(marcas: usize, nomes: usize, nota: &str) -> Value {
        let marcas: Vec<Value> = (0..marcas).map(|i| json!(format!("pendencia-{i:05}"))).collect();
        let mut mapa = serde_json::Map::new();
        for i in 0..nomes {
            mapa.insert(
                format!("pendencia-{i:05}"),
                json!(format!("Filtro de óleo do motor 1.0 8V, edição {i} com o nome que a pessoa escreveu")),
            );
        }
        json!({
            "versao": 1,
            "chaveDaNota": nota,
            "pagina": 3,
            "filtro": "todas",
            "marcas": marcas,
            "nomes": Value::Object(mapa),
            "puladas": ["pendencia-00007", "pendencia-00009"],
            "ultimoCursor": { "criadoEm": "2026-12-11T10:00:00", "id": "pendencia-00050" }
        })
    }

    fn guardar_assistente(b: &Banco, usuario: &str, alvo: &str, estado: Value) -> Resultado<TrabalhoGuardado> {
        guardar(
            &b.conn,
            &b.dispositivo,
            usuario,
            GuardarEntrada {
                tipo: "pendencias_xml".into(),
                alvo_id: alvo.into(),
                titulo: "Pendências de identificação".into(),
                estado,
                ..Default::default()
            },
        )
    }

    /// N-40 (sigilo): o tipo existe, o retrato volta inteiro depois de reabrir o banco (a queda), só quem começou
    /// lista e abre, o gerente vê só a contagem (nem o desativado ele abre), e nada vai para a `alteracao`.
    #[test]
    fn n40_sigilo_do_trabalho_do_assistente() {
        let pasta = std::env::temp_dir().join(format!("rustinho-n40-{}-{}", std::process::id(), tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        let (ana_id, bia_id, gerente_id, tid);
        let retrato = retrato_assistente(40, 12, "35261200000000000000550010000001231000001234");
        {
            let b = Banco::abrir(&caminho).unwrap();
            let gerente = usuarios::criar(&b.conn, &b.dispositivo, "Gerente Gil", "12345678", true).unwrap();
            usuarios::definir_gerente(&b.conn, &gerente.id, true).unwrap();
            let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
            let bia = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "12345678", true).unwrap();
            let alteracoes_antes: i64 = b.conn.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap();
            let g = guardar_assistente(&b, &ana.id, "", retrato.clone()).expect("o tipo pendencias_xml é aceito");
            let alteracoes_depois: i64 = b.conn.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap();
            assert_eq!(alteracoes_antes, alteracoes_depois, "o trabalho do assistente não viaja (nada em alteracao)");
            (ana_id, bia_id, gerente_id, tid) = (ana.id, bia.id, gerente.id, g.id);
        }
        // A queda: o banco é aberto de novo e o retrato volta igual, com todas as chaves.
        let b = Banco::abrir(&caminho).unwrap();
        let painel = listar(&b.conn, &b.dispositivo, &ana_id, false).unwrap();
        assert_eq!(painel.meus.len(), 1, "a Ana vê o próprio trabalho");
        assert_eq!(painel.meus[0].tipo_nome, "Pendências de identificação");
        let aberto = abrir_meu(&b.conn, &b.dispositivo, &ana_id, "", "pendencias_xml", "").unwrap().unwrap();
        assert_eq!(aberto.estado, retrato, "o retrato volta inteiro: nenhuma chave some no sanitizador");
        assert_eq!(aberto.resumo.id, tid);

        // Outro usuário não lista nem abre.
        let p_bia = listar(&b.conn, &b.dispositivo, &bia_id, false).unwrap();
        assert!(p_bia.meus.is_empty(), "a Bia não vê o trabalho da Ana");
        assert!(abrir_meu(&b.conn, &b.dispositivo, &bia_id, &tid, "", "").is_err(), "a Bia não abre pelo id");
        assert!(
            abrir_meu(&b.conn, &b.dispositivo, &bia_id, "", "pendencias_xml", "").unwrap().is_none(),
            "pelo tipo, a Bia só acharia o dela"
        );

        // O gerente vê só a contagem, com a Ana ativa e também depois que ela sai.
        let p_g = listar(&b.conn, &b.dispositivo, &gerente_id, true).unwrap();
        assert_eq!(p_g.outros_ativos.total_trabalhos, 1);
        assert!(gerente_abrir_desativado(&b.conn, &b.dispositivo, &gerente_id, &tid, "ver").is_err());
        usuarios::alterar(&b.conn, &ana_id, "Ana", false, None).unwrap();
        let p_g2 = listar(&b.conn, &b.dispositivo, &gerente_id, true).unwrap();
        assert!(
            p_g2.de_usuarios_desativados.iter().all(|r| r.id != tid) && p_g2.de_outro_caixa.iter().all(|r| r.id != tid),
            "nem da pessoa desativada o gerente vê o retrato do assistente"
        );
        assert_eq!(p_g2.outros_ativos.total_trabalhos, 1, "ele continua só na contagem");
        assert!(
            gerente_abrir_desativado(&b.conn, &b.dispositivo, &gerente_id, &tid, "conferir").is_err(),
            "o gerente não abre o retrato do assistente nem de quem saiu"
        );

        // Nem a cópia inteira da troca (a primeira vez, ou a ressincronização) nem o descarte levam o retrato.
        let do_trabalho = |b: &Banco| -> i64 {
            b.conn.query_row("SELECT COUNT(*) FROM alteracao WHERE tabela = 'trabalho'", [], |l| l.get(0)).unwrap()
        };
        b.conn.execute("DELETE FROM config WHERE chave LIKE 'sync_inicio%'", []).unwrap();
        crate::sync::registrar_existentes(&b.conn).unwrap();
        assert_eq!(do_trabalho(&b), 0, "a cópia inteira da troca não leva o retrato do assistente");
        usuarios::alterar(&b.conn, &ana_id, "Ana", true, None).unwrap();
        descartar_meu(&b.conn, &b.dispositivo, &ana_id, &tid, "terminei").unwrap();
        assert_eq!(do_trabalho(&b), 0, "nem o descarte viaja");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// N-47 (as costuras): um retrato só por pessoa (guardar 2× e em notas diferentes), o teto de 2 MiB sem perder o
    /// anterior, o nome do tipo, a contagem no fechamento e o lote em curso como gravação importante (T3-3).
    #[test]
    fn n47_costuras_do_trabalho_do_assistente() {
        let b = Banco::em_memoria().unwrap();
        let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let bia = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "12345678", true).unwrap();
        let g1 = guardar_assistente(&b, &ana.id, "", retrato_assistente(5, 1, "nota-1")).unwrap();
        let g2 = guardar_assistente(&b, &ana.id, "", retrato_assistente(6, 1, "nota-1")).unwrap();
        let g3 = guardar_assistente(&b, &ana.id, "nota-2", retrato_assistente(7, 2, "nota-2")).unwrap();
        guardar_assistente(&b, &bia.id, "nota-3", retrato_assistente(1, 0, "nota-3")).unwrap();
        let da_ana: i64 = b
            .conn
            .query_row(
                "SELECT COUNT(*) FROM trabalho WHERE usuario_id = ?1 AND tipo = 'pendencias_xml'",
                [&ana.id],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(da_ana, 1, "um retrato só por pessoa, mesmo em notas diferentes");
        assert!(g1.id == g2.id && g2.id == g3.id, "o mesmo trabalho é atualizado");
        let total: i64 =
            b.conn.query_row("SELECT COUNT(*) FROM trabalho WHERE tipo = 'pendencias_xml'", [], |l| l.get(0)).unwrap();
        assert_eq!(total, 2, "cada pessoa tem o seu");

        // O teto: acima de 2 MiB é recusado, e o anterior fica.
        let grande = json!({ "versao": 1, "nomes": { "p": "x".repeat(2 * 1024 * 1024 + 10) } });
        assert!(guardar_assistente(&b, &ana.id, "", grande).is_err(), "retrato acima de 2 MiB é recusado");
        let aberto = abrir_meu(&b.conn, &b.dispositivo, &ana.id, &g3.id, "", "").unwrap().unwrap();
        assert_eq!(aberto.estado, retrato_assistente(7, 2, "nota-2"), "o retrato anterior continua guardado");

        assert_eq!(nome_do_tipo("pendencias_xml"), "Pendências de identificação");

        // O fechamento: o lote em curso é gravação importante; o rascunho conta como os outros.
        use crate::dados::operacoes;
        let abertura = operacoes::abrir_sessao(&b.conn).unwrap();
        for cmd in ["xml_lote_aplicar", "xml_lote_desfazer"] {
            b.conn.execute("DELETE FROM operacao_em_curso", []).unwrap();
            b.conn
                .execute(
                    "INSERT INTO operacao_em_curso (chave, comando, usuario_id, iniciada_em, iniciada_ms, abertura, resumo)
                     VALUES (x'02', ?1, 'u', '2026-12-11T10:00:00', 1, ?2, '')",
                    params![cmd, abertura],
                )
                .unwrap();
            let v = avaliar_fechamento(&b.conn, &AvaliarFechamentoEntrada::default()).unwrap();
            assert_eq!(v.categoria, "transacao_critica", "{cmd}: o lote em curso é uma gravação importante: {v:?}");
            assert!(!v.pode_cancelar_com_seguranca && !v.texto_sair.is_empty(), "{cmd}: {v:?}");
            assert!(!v.explicacao.contains('_') && !v.explicacao.contains(cmd), "{cmd}: nome interno: {v:?}");
            let pelo_nome = avaliar_fechamento(
                &b.conn,
                &AvaliarFechamentoEntrada { comando_ativo: cmd.into(), ..Default::default() },
            )
            .unwrap();
            assert_eq!(pelo_nome.categoria, "transacao_critica", "{cmd} pelo comando ativo");
        }
        b.conn.execute("DELETE FROM operacao_em_curso", []).unwrap();
        let r = avaliar_fechamento(
            &b.conn,
            &AvaliarFechamentoEntrada {
                tela_ativa: "Pendências de identificação".into(),
                tem_rascunho_aberto: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(r.categoria, "rascunho_guardado", "o trabalho do assistente conta como os outros: {r:?}");
    }

    /// N-47b (revisão 22, achado 1): concluir o assistente pelo tipo, sem o id e com qualquer alvo (vazio, a nota),
    /// apaga o retrato, como o `guardar` e o `abrir_meu` o acham; o de outra pessoa fica.
    #[test]
    fn n47b_concluir_o_assistente_pelo_tipo_com_qualquer_alvo() {
        let b = Banco::em_memoria().unwrap();
        let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let bia = usuarios::criar(&b.conn, &b.dispositivo, "Bia", "12345678", true).unwrap();
        guardar_assistente(&b, &bia.id, "nota-9", retrato_assistente(1, 0, "nota-9")).unwrap();
        for alvo in ["", "nota-1", "assistente"] {
            guardar_assistente(&b, &ana.id, "nota-1", retrato_assistente(2, 1, "nota-1")).unwrap();
            assert!(
                abrir_meu(&b.conn, &b.dispositivo, &ana.id, "", "pendencias_xml", alvo).unwrap().is_some(),
                "alvo {alvo:?}: o abrir pelo tipo acha o retrato"
            );
            let apagou = concluir_meu(&b.conn, &b.dispositivo, &ana.id, "", "pendencias_xml", alvo).unwrap();
            assert!(apagou, "alvo {alvo:?}: o concluir pelo tipo apaga o retrato");
            assert!(abrir_meu(&b.conn, &b.dispositivo, &ana.id, "", "pendencias_xml", alvo).unwrap().is_none());
        }
        let da_bia: i64 =
            b.conn.query_row("SELECT COUNT(*) FROM trabalho WHERE usuario_id = ?1", [&bia.id], |l| l.get(0)).unwrap();
        assert_eq!(da_bia, 1, "o retrato da outra pessoa fica");
    }

    /// E-06: guardar o retrato com 2.000 marcas e 300 nomes editados fica abaixo de 200 ms e de 2 MiB.
    #[test]
    #[ignore = "ensaio E-06: rodar em release (cargo test --release -- --ignored e06)"]
    fn e06_ensaio_retrato_do_assistente() {
        let b = Banco::em_memoria().unwrap();
        let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "12345678", true).unwrap();
        let retrato = retrato_assistente(2000, 300, "nota-e06");
        let tamanho = serde_json::to_string(&retrato).unwrap().len();
        guardar_assistente(&b, &ana.id, "", retrato.clone()).unwrap();
        let mut pior = std::time::Duration::ZERO;
        for _ in 0..10 {
            let t = std::time::Instant::now();
            guardar_assistente(&b, &ana.id, "", retrato.clone()).unwrap();
            pior = pior.max(t.elapsed());
        }
        println!("E-06: retrato de {tamanho} bytes; o pior de 10 guardas: {pior:?}");
        assert!(tamanho < 2 * 1024 * 1024, "E-06: retrato de {tamanho} bytes");
        assert!(pior.as_millis() <= 200, "E-06: {pior:?}");
    }
}
