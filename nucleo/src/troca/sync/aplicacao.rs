//! O motor de aplicação: pendências, ligações, `aplicar_dentro`, reaplicar e verificar.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

use super::grupo::{self, TEXTO_MUDANCA_INVALIDA, TEXTO_PENDENCIA_DE_ANTES, TEXTO_PENDENCIA_RENOVADA};
use super::*;
use crate::dados::esquema::Derivado;

/// A chave (`["loja_nome"]`) é de uma configuração da loja?
pub(super) fn config_da_loja(chave: &str) -> bool {
    match serde_json::from_str::<Vec<Value>>(chave).ok().as_deref() {
        Some([Value::String(c)]) => chave_da_loja(c),
        _ => false,
    }
}

/// 010 (T006a, P8; §4.1, §7, F5): numa loja da Beta, o que vem pela troca e é descartado na chegada (sem virar
/// pendência): a `config.loja_id` (a loja é a da linha-raiz), a `config.backup_publica` (as cópias são cifradas para a
/// chave da linha-raiz) e os bloqueios `caixa_retirado:<dispositivo>` (a retirada é a assinada). A
/// `usuario.backup_acesso` sai coluna a coluna ([`coluna_descartada_na_beta`]).
pub(super) fn config_descartada_na_beta(chave: &str) -> bool {
    match serde_json::from_str::<Vec<Value>>(chave).ok().as_deref() {
        Some([Value::String(c)]) => chave_descartada_na_beta(c),
        _ => false,
    }
}

/// A chave da `config` (a da tabela, sem o JSON) que, numa loja da Beta, é descartada na chegada: veja
/// [`config_descartada_na_beta`].
pub(super) fn chave_descartada_na_beta(c: &str) -> bool {
    // 010 (T020, P4; M-1): as ações livres do gerente são um item assinado do registro; a configuração que chega de um
    // caixa é descartada.
    c == "loja_id" || c == "backup_publica" || c == "gerente_livres" || c.starts_with(PREFIXO_RETIRADO)
}

/// 010 (T006a, P8): a coluna que, numa loja da Beta, não é gravada quando chega (fica a daqui).
pub(super) fn coluna_descartada_na_beta(tabela: &str, coluna: &str) -> bool {
    tabela == "usuario" && coluna == "backup_acesso"
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Modo {
    /// Lote que acabou de chegar de outro caixa.
    Normal,
    /// Pendências guardadas sendo tentadas de novo (da cópia guardada).
    Reaplicar,
}

pub(super) enum Falha {
    /// A regra do banco recusou uma alteração do lote (índice na lista): o
    /// lote inteiro é desfeito.
    /// 010 (T024a): `erro` é o detalhe (vai ao registro); `tela` é a frase para a tela (`frase_do_lote`).
    Lote { indice: usize, erro: String, tela: &'static str },
    /// Outro problema (disco, banco ocupado...): nada muda, tenta depois.
    Outra(Erro),
}

impl From<Erro> for Falha {
    fn from(e: Erro) -> Self {
        Falha::Outra(e)
    }
}

impl From<rusqlite::Error> for Falha {
    fn from(e: rusqlite::Error) -> Self {
        Falha::Outra(e.into())
    }
}

/// O erro veio dos dados da alteração (uma regra do banco recusou), não do
/// disco ou do banco ocupado?
pub(super) fn erro_dos_dados(e: &rusqlite::Error) -> bool {
    matches!(e, rusqlite::Error::SqliteFailure(f, _)
        if matches!(f.code, rusqlite::ErrorCode::ConstraintViolation | rusqlite::ErrorCode::TypeMismatch))
}

// 010 (T024a, V8 do 26a, com a emenda E-99 B-1): por que o banco deste caixa recusou uma alteração vinda de outro,
// em palavras simples (o texto do SQLite vai só ao registro).
/// A alteração repete um cadastro que já existe (UNIQUE, PRIMARY KEY). Sem o exemplo, para a linha do caixa caber
/// nos 120 caracteres (emenda E-100; teste `t024a_a_linha_do_lote_cabe_em_120`). Parecer 101 (AJ-6): "deste caixa"
/// fica só para o caixa de onde a alteração veio; o que recusou é "o seu computador".
pub const TEXTO_LOTE_REPETIDO: &str = "Repete um cadastro que já existe no seu computador.";
/// A alteração depende de um cadastro que não veio (FOREIGN KEY).
pub const TEXTO_LOTE_FALTA_DEPENDENCIA: &str = "Depende de um cadastro que não chegou junto.";
/// Outra regra do banco (CHECK, NOT NULL, tipo errado).
pub const TEXTO_LOTE_RECUSADO: &str = "Os dados não passaram na conferência do seu computador.";
/// O começo da linha do caixa de onde veio o lote suspenso (parecer 101, AJ-6; o "não pôde ser aplicada" fica:
/// `testes_0915.rs`).
pub const TEXTO_LOTE_COMECO: &str = "Uma alteração vinda deste caixa não pôde ser aplicada.";

/// Os códigos estendidos do SQLite (`sqlite3.h`): `SQLITE_CONSTRAINT_UNIQUE`, `_PRIMARYKEY` e `_FOREIGNKEY`.
const SQLITE_CONSTRAINT_UNIQUE: i32 = 2067;
const SQLITE_CONSTRAINT_PRIMARYKEY: i32 = 1555;
const SQLITE_CONSTRAINT_FOREIGNKEY: i32 = 787;

/// A frase da tela de uma recusa do banco ao aplicar uma alteração.
pub(super) fn frase_do_lote(e: &rusqlite::Error) -> &'static str {
    match e {
        rusqlite::Error::SqliteFailure(f, _) => match f.extended_code {
            SQLITE_CONSTRAINT_UNIQUE | SQLITE_CONSTRAINT_PRIMARYKEY => TEXTO_LOTE_REPETIDO,
            SQLITE_CONSTRAINT_FOREIGNKEY => TEXTO_LOTE_FALTA_DEPENDENCIA,
            _ => TEXTO_LOTE_RECUSADO,
        },
        _ => TEXTO_LOTE_RECUSADO,
    }
}

/// O que está pendente agora: registros, operações e motivos (para decidir
/// se uma alteração que chega depende de algo pendente).
#[derive(Default, Clone, PartialEq, Eq)]
pub(super) struct Pendentes {
    pub(super) registros: std::collections::HashSet<(String, String)>,
    pub(super) operacoes: std::collections::HashSet<String>,
    /// Preços avulsos inválidos, separados para que uma versão que os supere possa entrar.
    recusados: HashMap<String, Vec<(i64, i64, String)>>,
    /// Fichas recusadas ao trazer os preços do registro. A correção precisa poder chegar antes da ficha.
    esperam_preco: std::collections::HashSet<String>,
}

impl Pendentes {
    pub(super) fn carregar(conn: &Connection) -> Resultado<Pendentes> {
        let mut p = Pendentes::default();
        let mut c = conn.prepare(
            "SELECT tabela, chave, operacao_id, alteracao_id, precedencia, ordem,
                    CASE WHEN tabela = 'produto_preco' AND operacao = 'gravar' AND grupo_total = 0
                              AND grupo_posicao = 0 AND compactada = 0 AND esquema = ?1
                              AND motivo <> 'incompativel_esquema' THEN COALESCE(dados, '') END,
                    esquema = ?1 AND tabela = 'produto' AND motivo = 'erro_aplicacao' AND detalhe = ?2
               FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'",
        )?;
        let mut linhas = c.query(params![estrutura::versao_da_estrutura() as i64, PRECO_GUARDADO])?;
        while let Some(l) = linhas.next()? {
            let (t, k, o) = (l.get(0)?, l.get::<_, String>(1)?, l.get::<_, Option<String>>(2)?);
            if l.get::<_, bool>(7)? {
                p.esperam_preco.insert(k.clone());
            }
            if l.get::<_, Option<String>>(6)?.is_some_and(|s| ler_preco(&s).is_none()) {
                p.recusados.entry(k).or_default().push((l.get(4)?, l.get(5)?, l.get(3)?));
            } else {
                p.registros.insert((t, k));
            }
            if let Some(o) = o {
                p.operacoes.insert(o);
            }
        }
        Ok(p)
    }

    pub(super) fn juntar(&mut self, a: &Alteracao) {
        if a.tabela == "produto_preco"
            && !a.marca.do_grupo()
            && !a.compactada
            && a.operacao == "gravar"
            && a.incompativel.is_none()
            && a.dados.as_deref().is_none_or(|s| ler_preco(s).is_none())
        {
            self.recusados.entry(a.chave.clone()).or_default().push((a.marca.precedencia, a.ordem, a.id.clone()));
        } else {
            self.registros.insert((a.tabela.clone(), a.chave.clone()));
        }
        if let Some(o) = &a.operacao_id {
            self.operacoes.insert(o.clone());
        }
    }

    /// Os registros de uma mudança inteira que ficou pendente (veja `grupo`).
    pub(super) fn juntar_operacao(&mut self, conn: &Connection, op: &str) -> Resultado<()> {
        self.operacoes.insert(op.to_string());
        let mut c = conn.prepare_cached(
            "SELECT tabela, chave, tabela = 'produto' AND motivo = 'erro_aplicacao' AND detalhe = ?2
               FROM sync_pendencia
              WHERE operacao_id = ?1 AND grupo_total > 0 AND lado = 'recebida' AND estado IN ('pendente', 'esperando')",
        )?;
        let mut linhas = c.query(params![op, PRECO_GUARDADO])?;
        while let Some(l) = linhas.next()? {
            let chave: String = l.get(1)?;
            if l.get::<_, bool>(2)? {
                self.esperam_preco.insert(chave.clone());
            }
            self.registros.insert((l.get(0)?, chave));
        }
        Ok(())
    }

    pub(super) fn vazio(&self) -> bool {
        self.registros.is_empty() && self.operacoes.is_empty()
    }
}

/// Ligações (chaves estrangeiras) de uma tabela: (tabela pai, colunas daqui
/// na ordem da chave do pai).
pub(super) type Ligacoes = Vec<(String, Vec<String>)>;

pub(super) fn ligacoes(conn: &Connection, tabela: &str) -> Resultado<Ligacoes> {
    Ok(ligacoes_do_banco(conn, tabela)?.into_iter().map(|l| (l.pai, l.de)).collect())
}

/// Uma ligação, como o banco a conhece: a tabela pai, as colunas daqui e as de lá (`None`: a chave do pai), na mesma
/// ordem, e se apagar o pai apaga também a linha daqui (`ON DELETE CASCADE`).
struct Ligacao {
    pai: String,
    de: Vec<String>,
    para: Vec<Option<String>>,
    cascata: bool,
}

/// Uma linha de `PRAGMA foreign_key_list`: a ligação, a posição da coluna nela, a tabela pai, a coluna daqui, a de lá e
/// o que o banco faz ao apagar o pai.
type LinhaDaLigacao = (i64, i64, String, String, Option<String>, String);

/// As colunas de uma ligação: a posição, a daqui e a de lá.
type ColunasDaLigacao = Vec<(i64, String, Option<String>)>;

/// As ligações da tabela, na ordem em que o banco as numera.
fn ligacoes_do_banco(conn: &Connection, tabela: &str) -> Resultado<Vec<Ligacao>> {
    let mut c = conn.prepare(&format!("PRAGMA foreign_key_list(\"{tabela}\")"))?;
    let linhas: Vec<LinhaDaLigacao> = c
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(6)?)))?
        .collect::<Result<_, _>>()?;
    let mut por_id: std::collections::BTreeMap<i64, (String, bool, ColunasDaLigacao)> = Default::default();
    for (id, seq, pai, de, para, ao_apagar) in linhas {
        por_id
            .entry(id)
            .or_insert_with(|| (pai, ao_apagar.eq_ignore_ascii_case("CASCADE"), Vec::new()))
            .2
            .push((seq, de, para));
    }
    Ok(por_id
        .into_values()
        .map(|(pai, cascata, mut cols)| {
            cols.sort();
            let (de, para) = cols.into_iter().map(|(_, de, para)| (de, para)).unzip();
            Ligacao { pai, de, para, cascata }
        })
        .collect())
}

/// Um registro pai de uma tabela, para saber se ele existe aqui: as colunas daqui que apontam para a chave dele, e a
/// condição que o acha pela chave (`?1`, no formato da chave do registro).
struct Pai {
    tabela: String,
    de: Vec<String>,
    onde: String,
    cascata: bool,
}

/// Os pais das ligações que apontam para a chave de uma tabela que viaja (só esses chegam pela troca).
fn pais(conn: &Connection, ligacoes: Vec<Ligacao>) -> Resultado<Vec<Pai>> {
    let mut pais = Vec::new();
    for l in ligacoes {
        if !TABELAS.contains(&l.pai.as_str()) {
            continue;
        }
        let chave = colunas(conn, &l.pai)?.1;
        let para: Vec<String> = if l.para.iter().all(Option::is_none) {
            chave.clone()
        } else {
            l.para.iter().map(|c| c.clone().unwrap_or_default()).collect()
        };
        if chave.is_empty() || para != chave || para.len() != l.de.len() {
            continue;
        }
        let onde = chave
            .iter()
            .enumerate()
            .map(|(i, c)| format!("\"{c}\" = json_extract(?1, '$[{i}]')"))
            .collect::<Vec<_>>()
            .join(" AND ");
        pais.push(Pai { tabela: l.pai, de: l.de, onde, cascata: l.cascata });
    }
    Ok(pais)
}

/// Os registros recebidos que o gerente arquivou nas pendências: não entraram aqui. Lidos no máximo uma vez por lote, e só
/// quando falta aqui o registro de que uma alteração depende: nenhum índice acha uma arquivada pela tabela e pela chave.
#[derive(Default)]
pub(super) struct Arquivadas {
    alguma: Option<bool>,
    chaves: HashMap<String, std::collections::HashSet<String>>,
}

impl Arquivadas {
    fn alguma(&mut self, conn: &Connection) -> Resultado<bool> {
        if let Some(sim) = self.alguma {
            return Ok(sim);
        }
        let sim = conn
            .prepare_cached(
                "SELECT 1 FROM sync_pendencia INDEXED BY sync_pendencia_estado
                  WHERE estado = 'arquivada_manual' AND lado = 'recebida' LIMIT 1",
            )?
            .exists([])?;
        self.alguma = Some(sim);
        Ok(sim)
    }

    /// O registro desta tabela e desta chave chegou e foi arquivado (a gravação dele).
    fn tem(&mut self, conn: &Connection, tabela: &str, chave: &str) -> Resultado<bool> {
        if !self.chaves.contains_key(tabela) {
            let lidas = conn
                .prepare_cached(
                    "SELECT chave FROM sync_pendencia INDEXED BY sync_pendencia_estado
                      WHERE estado = 'arquivada_manual' AND lado = 'recebida' AND tabela = ?1 AND operacao = 'gravar'",
                )?
                .query_map([tabela], |l| l.get(0))?
                .collect::<Result<_, _>>()?;
            self.chaves.insert(tabela.to_string(), lidas);
        }
        Ok(self.chaves.get(tabela).is_some_and(|c| c.contains(chave)))
    }

    /// Mais uma arquivada neste lote (a parte que chegou de uma mudança que o gerente já tinha arquivado).
    pub(super) fn juntar(&mut self, a: &Alteracao) {
        if a.operacao == "gravar" {
            if let Some(c) = self.chaves.get_mut(&a.tabela) {
                c.insert(a.chave.clone());
            }
        }
    }
}

/// O que fazer com uma alteração que aponta para um registro que o gerente arquivou.
enum DeArquivada {
    /// Não aponta para nenhum: entra.
    Nao,
    /// O preço chegou primeiro. Só ele fica no registro até a peça chegar, inclusive num terceiro caixa.
    PrecoDaPeca,
    /// Espera que o registro chegue de novo.
    Espera,
}

/// O que ficou arquivado da peça `peca` (`chave`: a dela no registro), na ordem em que chegou: a mudança em que ela veio
/// (menos o que se vê que é de outra peça; uma nota de compra nunca vem na mesma mudança de uma peça) e os preços dela, de
/// qualquer mudança. A cópia de outra estrutura do banco não é aplicada.
fn arquivadas_da_peca(conn: &Connection, peca: &str, chave: &str) -> Resultado<Vec<Alteracao>> {
    let mut c = conn.prepare(&format!(
        "SELECT alteracao_id, {COPIA_GUARDADA} FROM sync_pendencia INDEXED BY sync_pendencia_estado
          WHERE estado = 'arquivada_manual' AND lado = 'recebida' AND esquema = ?3
            AND ((tabela = 'produto' AND chave = ?2)
                 OR (tabela = 'produto_preco' AND chave IN (SELECT json_array(?1, numero) FROM tabela_preco))
                 OR (grupo_total > 0 AND tabela <> 'produto'
                     AND operacao_id IN (
                         SELECT operacao_id FROM sync_pendencia p INDEXED BY sync_pendencia_estado
                          WHERE p.estado = 'arquivada_manual' AND p.lado = 'recebida' AND p.grupo_total > 0
                            AND p.tabela = 'produto' AND p.chave = ?2)
                     AND COALESCE(CASE WHEN json_valid(dados) THEN json_extract(dados, '$.produto_id') END, ?1) = ?1))
          ORDER BY criado_em, seq"
    ))?;
    let l =
        c.query_map(params![peca, chave, estrutura::versao_da_estrutura() as i64], |l| ler_guardada(l).map(|g| g.1))?;
    Ok(l.collect::<Result<_, _>>()?)
}

/// A alteração depende de algo pendente? (o mesmo registro, a mesma
/// operação comercial ou um registro pai pendente.)
pub(super) fn depende_de_pendente(
    p: &Pendentes,
    a: &Alteracao,
    dados: Option<&serde_json::Map<String, Value>>,
    lig: &Ligacoes,
) -> Option<String> {
    if p.vazio() {
        return None;
    }
    let preco = !p.esperam_preco.is_empty()
        && a.tabela == "produto_preco"
        && dados.is_some_and(|d| p.esperam_preco.contains(&json!([d["produto_id"]]).to_string()));
    let ficha = a.tabela == "produto" && dados.is_some() && a.marca.do_grupo() && p.esperam_preco.contains(&a.chave);
    if !preco && !ficha && p.registros.contains(&(a.tabela.clone(), a.chave.clone())) {
        return Some("outra versão deste registro está pendente".into());
    }
    if a.operacao_id.as_ref().is_some_and(|o| p.operacoes.contains(o)) {
        return Some("outra parte da mesma operação está pendente".into());
    }
    if let Some(d) = dados {
        for (pai, cols) in lig {
            let valores: Option<Vec<Value>> = cols.iter().map(|c| d.get(c).filter(|v| !v.is_null()).cloned()).collect();
            if let Some(v) = valores {
                let chave = serde_json::to_string(&v).unwrap_or_default();
                if !(preco && pai == "produto") && p.registros.contains(&(pai.clone(), chave)) {
                    return Some(format!("o registro de {pai} de que ela depende está pendente"));
                }
            }
        }
    }
    None
}

/// Dados estragados: a alteração não pode ser aplicada como veio.
pub(super) fn invalida(a: &Alteracao, chave_cols: &[String]) -> Option<String> {
    let valores: Vec<Value> = match serde_json::from_str::<Value>(&a.chave) {
        Ok(Value::Array(v)) => v,
        _ => return Some("a chave do registro não é uma lista".into()),
    };
    if valores.len() != chave_cols.len() {
        return Some(format!("a chave tem {} partes e a tabela {} pede {}", valores.len(), a.tabela, chave_cols.len()));
    }
    // T028 (R11-B1 da 007): nenhuma chave das tabelas que viajam pode ser vazia (o SQLite aceita NULL numa chave de
    // texto, e o registro ficaria sem dono).
    if valores.iter().any(Value::is_null) {
        return Some("a chave do registro está vazia".into());
    }
    if a.operacao != "gravar" && a.operacao != "apagar" {
        return Some(format!("operação desconhecida: {}", a.operacao));
    }
    if a.operacao == "gravar" && !a.compactada {
        match a.dados.as_deref().map(serde_json::from_str::<Value>) {
            Some(Ok(Value::Object(m))) => {
                if let Some(k) = chave_cols.iter().find(|k| !m.contains_key(k.as_str())) {
                    return Some(format!("os dados não têm a coluna {k} da chave"));
                }
                if let Some(k) = chave_cols.iter().find(|k| m.get(k.as_str()).is_some_and(Value::is_null)) {
                    return Some(format!("a coluna {k} da chave está vazia nos dados"));
                }
                // T030 (R12-B3 da 007): a chave e os dados saem da mesma linha (`json_array` e `json_object` do
                // gatilho); se não batem, gravar os dados mudaria outro registro e a cadeia de versões ficaria neste.
                // (O texto vazio na chave continua aceito: há chaves compostas antigas com `''`, e recusá-lo deixaria
                // registros legítimos parados para sempre.)
                if let Some(k) =
                    chave_cols.iter().zip(&valores).find(|(k, v)| m.get(k.as_str()) != Some(*v)).map(|p| p.0)
                {
                    return Some(format!("a coluna {k} dos dados não é a da chave"));
                }
            }
            _ => return Some("os dados não são um registro (objeto JSON)".into()),
        }
    }
    None
}

const PRECO_GUARDADO: &str =
    "Não foi possível aplicar um preço guardado. Confira a ficha no outro caixa e tente de novo.";

pub(super) fn ler_preco(texto: &str) -> Option<serde_json::Map<String, Value>> {
    serde_json::from_str(texto).ok().filter(preco_valido)
}

/// A linha da 0044 aceita preço e lucro vazios. Nas cópias antigas, os dois campos de proteção começam em zero.
fn preco_valido(d: &serde_json::Map<String, Value>) -> bool {
    d.get("produto_id").is_some_and(Value::is_string)
        && matches!(d.get("tabela").and_then(Value::as_i64), Some(1..=crate::precos::TABELAS))
        && d.get("preco").is_some_and(|v| v.is_null() || matches!(v.as_i64(), Some(1..=crate::precos::MAX_PRECO)))
        && d.get("lucro").is_some_and(|v| v.is_null() || v.is_i64())
        && d.get("protegido").is_none_or(|v| matches!(v.as_i64(), Some(0 | 1)))
        && d.get("geracao").is_none_or(|v| v.as_i64().is_some_and(|n| n >= 0))
}

/// O pedido já confirmou os recursos e a mesma estrutura nos dois caixas.
pub(super) fn incompatibilidade_atual(a: &Alteracao) -> Option<String> {
    (!a.compactada && !TABELAS.contains(&a.tabela.as_str()))
        .then(|| format!("a tabela {} não existe na versão dele", a.tabela))
}

/// O que o caixa de estrutura `esquema` não consegue gravar (matriz de
/// compatibilidade usada pelos testes históricos, inclusive os de integração).
pub fn incompatibilidade(esquema: i64, a: &Alteracao) -> Option<String> {
    if esquema < 42 && a.tabela == "trabalho_linhagem" {
        return Some("Atualize o Rustinho neste caixa para receber os rascunhos.".into());
    }
    if a.compactada {
        // Versão velha sem dados: só entra na cadeia de versões, nunca é aplicada.
        return None;
    }
    if let Some(motivo) = incompatibilidade_atual(a) {
        return Some(motivo);
    }
    // 0.9.18 (estrutura 24): os GTINs da peça viajam desde o passo 5.2; antes
    // da 24 a tabela não existe. (Com a regra de versão homogênea, um caixa
    // assim nem troca dados; a matriz fica certa para quem a consulta.)
    if esquema < ESQUEMA_GTINS && a.tabela == "produto_gtin" {
        return Some("GTINs da peça: o caixa precisa da versão 0.9.18 ou mais nova".into());
    }
    // 0.9.19 (estrutura 31): as peças juntadas (R13). Antes da 31 a tabela não existe.
    if esquema < ESQUEMA_JUNCAO && a.tabela == "produto_juncao" {
        return Some("peças juntadas: o caixa precisa da versão 0.9.19 ou mais nova".into());
    }
    // 0.9.20 (estrutura 37, 016 T075): a peça apagada. Antes da 37 a tabela não existe.
    if esquema < ESQUEMA_PECA_APAGADA && a.tabela == "produto_apagado" {
        return Some("peças apagadas: o caixa precisa da versão 0.9.20 ou mais nova".into());
    }
    // 0.9.20 (estrutura 37, 016 T081 F4): os rascunhos que seguem a pessoa.
    if esquema < ESQUEMA_RASCUNHOS && (a.tabela == "trabalho" || a.tabela == "trabalho_conclusao") {
        return Some("rascunhos: o caixa precisa da versão 0.9.20 ou mais nova".into());
    }
    // 0.9.20 (estrutura 41, T079): o que o corretor aprendeu com cada pessoa e as escolhas dela.
    if esquema < ESQUEMA_CORRETOR
        && matches!(a.tabela.as_str(), "vocabulario_uso" | "vocabulario_esquecido" | "usuario_preferencia")
    {
        return Some("corretor: o caixa precisa da versão 0.9.20 ou mais nova".into());
    }
    // 0.9.20 (estrutura 48): o uso das contas de operador.
    if esquema < ESQUEMA_USO_DAS_CONTAS && a.tabela == "conta_uso" {
        return Some("uso das contas: o caixa precisa da versão 0.9.20 ou mais nova".into());
    }
    if esquema < ESQUEMA_REPASSE_DESFEITO
        && matches!(
            a.tabela.as_str(),
            "repasse_desfeito"
                | "escolha_deposito"
                | "escolha_estorno"
                | "repasse_cheque"
                | "ordem_acerto"
                | "escolha_acerto"
        )
    {
        return Some(PROTOCOLO_DIFERENTE.into());
    }
    // 0.9.19 (estrutura 30): o acerto do vale usado além do valor. Um caixa sem a coluna gravaria o vale sem ele
    // (o conflito e a compensação voltariam depois de atualizar): fica guardado até ele atualizar (B2 da revisão R6).
    if esquema < ESQUEMA_VALE_ACERTADO && a.tabela == "vale" && a.operacao == "gravar" {
        let acertado = a
            .dados
            .as_deref()
            .and_then(|d| serde_json::from_str::<Value>(d).ok())
            .and_then(|v| v["acertado"].as_i64())
            .unwrap_or(0);
        if acertado != 0 {
            return Some("vale-troca acertado: o caixa precisa da versão 0.9.19 ou mais nova".into());
        }
    }
    // 0.9.15 (estrutura 23): rascunho de OS. Na estrutura 22 o CHECK de
    // ordem_servico.situacao recusa 'rascunho'.
    if esquema < ESQUEMA_RASCUNHO && a.tabela == "ordem_servico" && a.operacao == "gravar" {
        let situacao = a
            .dados
            .as_deref()
            .and_then(|d| serde_json::from_str::<Value>(d).ok())
            .and_then(|v| v["situacao"].as_str().map(str::to_string));
        if situacao.as_deref() == Some("rascunho") {
            return Some("rascunho de ordem de serviço: o caixa precisa da versão 0.9.15 ou mais nova".into());
        }
    }
    None
}

/// As colunas da cópia guardada de uma alteração recebida, na ordem do [`ler_guardada`].
pub(super) const COPIA_GUARDADA: &str =
    "origem, seq, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, \
     historia, compactada, operacao_id, precedencia, grupo_posicao, grupo_total, esquema";

/// Guarda (ou atualiza) uma alteração recebida em `sync_pendencia`, inteira.
pub(super) fn guardar_pendencia(
    conn: &Connection,
    origem: &str,
    a: &Alteracao,
    motivo: &str,
    detalhe: &str,
) -> Resultado<()> {
    let agora = tempo::agora();
    conn.execute(
        "INSERT INTO sync_pendencia (lado, par, alteracao_id, origem, seq, tabela, chave, operacao, dados, dispositivo, quando,
                                     base, ordem, historia, compactada, operacao_id, motivo, detalhe, estado, criado_em, atualizado_em,
                                     precedencia, grupo_posicao, grupo_total, esquema)
         VALUES ('recebida', '', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 'pendente', ?17, ?17,
                 ?18, ?19, ?20, ?21)
         ON CONFLICT (lado, par, alteracao_id) DO UPDATE SET
             motivo = excluded.motivo, detalhe = excluded.detalhe, atualizado_em = excluded.atualizado_em,
             tentativas = sync_pendencia.tentativas + (sync_pendencia.estado = 'pendente')
           WHERE sync_pendencia.estado = 'pendente'",
        params![
            a.id,
            origem,
            a.seq,
            a.tabela,
            a.chave,
            a.operacao,
            a.dados,
            a.dispositivo,
            a.quando,
            a.base,
            a.ordem,
            a.historia,
            a.compactada as i64,
            a.operacao_id,
            motivo,
            detalhe,
            agora,
            a.marca.precedencia,
            a.marca.posicao,
            a.marca.total,
            estrutura::versao_da_estrutura() as i64
        ],
    )?;
    Ok(())
}

/// A pendência que chegou quando este computador ainda tinha outra estrutura do banco chega de novo (veja
/// [`receber_de_novo`]): a cópia guardada passa a ser a de agora, inteira. A que já é da estrutura de agora fica como está.
/// O outro caixa pode já ter tirado o conteúdo dela (`compactar`: outra versão mais nova vale lá, e também vem): então a
/// marca de compactada é a dele, para o registro seguir a cadeia de versões, mas o conteúdo guardado aqui não se perde.
fn renovar_copia(conn: &Connection, a: &Alteracao) -> Resultado<()> {
    conn.prepare_cached(
        "UPDATE sync_pendencia SET dados = COALESCE(?2, dados), base = ?3, ordem = ?4, historia = COALESCE(?5, historia),
                compactada = ?6, operacao_id = ?7,
                precedencia = ?8, grupo_posicao = ?9, grupo_total = ?10, esquema = ?11, detalhe = ?12, atualizado_em = ?13
          WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado = 'pendente' AND esquema <> ?11",
    )?
    .execute(params![
        a.id,
        a.dados,
        a.base,
        a.ordem,
        a.historia,
        a.compactada as i64,
        a.operacao_id,
        a.marca.precedencia,
        a.marca.posicao,
        a.marca.total,
        estrutura::versao_da_estrutura() as i64,
        TEXTO_PENDENCIA_RENOVADA,
        tempo::agora()
    ])?;
    Ok(())
}

/// Etapa B da 0.9.20: o que ficou guardado com outra estrutura do banco (antes de atualizar o Rustinho) não é aplicado da
/// cópia velha, porque pode faltar nela o que a versão de agora pede: é recebido de novo dos outros computadores. Os
/// contadores voltam ao começo uma vez (o texto da pendência diz que já foi pedido); o que já entrou é reconhecido pelo
/// número e não muda nada. Chamado ao abrir o banco: no comum, só lê. Devolve se havia o que receber de novo.
pub fn receber_de_novo(conn: &mut Connection) -> Resultado<bool> {
    let esquema = estrutura::versao_da_estrutura() as i64;
    let ha: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sync_pendencia WHERE lado = 'recebida' AND estado IN ('pendente', 'esperando')
                           AND esquema <> ?1 AND detalhe <> ?2)",
        params![esquema, TEXTO_PENDENCIA_DE_ANTES],
        |l| l.get(0),
    )?;
    if ha {
        let tx = conn.transaction()?;
        tx.execute(
            "UPDATE sync_pendencia SET detalhe = ?2, atualizado_em = ?3
              WHERE lado = 'recebida' AND estado IN ('pendente', 'esperando') AND esquema <> ?1",
            params![esquema, TEXTO_PENDENCIA_DE_ANTES, tempo::agora()],
        )?;
        tx.execute("UPDATE sync_par SET cursor = 0, marca = NULL, geracao = NULL, completo_em = NULL", [])?;
        tx.commit()?;
    }
    Ok(ha)
}

/// Roda com as chaves estrangeiras desligadas (na ordem em que chegam, um item pode vir antes da peça; elas são conferidas
/// no fim) e as religa em qualquer caminho: deu certo, deu erro ou pânico.
pub(super) fn sem_chaves_estrangeiras<T>(
    conn: &mut Connection,
    uso: impl FnOnce(&mut Connection) -> Resultado<T>,
) -> Resultado<T> {
    conn.pragma_update(None, "foreign_keys", false)?;
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| uso(conn)));
    if !conn.is_autocommit() {
        let _ = conn.execute_batch("ROLLBACK");
    }
    let religou = conn.pragma_update(None, "foreign_keys", true);
    let r = match r {
        Ok(r) => r,
        Err(p) => std::panic::resume_unwind(p),
    };
    religou?;
    r
}

/// A alteração já está no registro deste caixa?
pub(super) fn ja_vista(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn.prepare_cached("SELECT 1 FROM alteracao WHERE id = ?1")?.exists([id])?)
}

/// Uma linha guardada: a origem, a alteração e a estrutura do banco em que ela chegou (as colunas: o id e o
/// [`COPIA_GUARDADA`]).
pub(super) fn ler_guardada(l: &rusqlite::Row) -> rusqlite::Result<(String, Alteracao, i64)> {
    Ok((
        l.get(1)?,
        Alteracao {
            id: l.get(0)?,
            seq: l.get(2)?,
            tabela: l.get(3)?,
            chave: l.get(4)?,
            operacao: l.get(5)?,
            dados: l.get(6)?,
            dispositivo: l.get(7)?,
            quando: l.get(8)?,
            base: l.get(9)?,
            ordem: l.get(10)?,
            historia: l.get(11)?,
            compactada: l.get::<_, i64>(12)? != 0,
            operacao_id: l.get(13)?,
            marca: Marca { precedencia: l.get(14)?, posicao: l.get(15)?, total: l.get(16)? },
            incompativel: None,
        },
        l.get(17)?,
    ))
}

pub(super) fn ja_pendente(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn
        .prepare_cached(
            "SELECT 1 FROM sync_pendencia
              WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado IN ('pendente', 'arquivada_manual')",
        )?
        .exists([id])?)
}

pub(super) fn avancar_cursor(tx: &Connection, cursor: Option<&AvancoCursor>) -> Resultado<bool> {
    let Some(c) = cursor else { return Ok(false) };
    if c.para == c.de && c.marca.is_empty() {
        tx.execute(
            "UPDATE sync_par SET geracao = ?2 WHERE dispositivo = ?1 AND (geracao IS NULL OR geracao = '')",
            params![c.dispositivo, c.geracao],
        )?;
        return Ok(true);
    }
    // Só avança se ninguém zerou o cursor no meio (restauração de backup).
    Ok(tx.execute(
        "UPDATE sync_par SET cursor = ?2, marca = ?4, geracao = ?5 WHERE dispositivo = ?1 AND cursor = ?3",
        params![c.dispositivo, c.para, c.de, c.marca, c.geracao],
    )? > 0)
}

/// O que as alterações gravadas mudaram, para acertar no fim do lote, antes do COMMIT.
#[derive(Default)]
pub(super) struct Mudou {
    pub(super) novas: usize,
    gravados: std::collections::HashSet<(String, String)>,
    /// Peça que entrou no grupo e a alteração da ficha a indicar se um preço guardado falhar.
    precos: std::collections::BTreeMap<String, String>,
    /// Os derivados que as alterações aplicadas mudam (passo 5.2): refeitos a partir do que ficou gravado.
    refazer: std::collections::BTreeSet<(Derivado, String)>,
    conclusoes: Vec<String>,
    tabelas: std::collections::BTreeSet<String>,
    usuarios: bool,
}

impl Mudou {
    pub(super) fn juntar(&mut self, outro: Mudou) {
        self.novas += outro.novas;
        self.gravados.extend(outro.gravados);
        self.precos.extend(outro.precos);
        self.refazer.extend(outro.refazer);
        self.conclusoes.extend(outro.conclusoes);
        self.tabelas.extend(outro.tabelas);
        self.usuarios |= outro.usuarios;
    }
}

/// Por que uma alteração de uma mudança inteira não pode entrar (veja `grupo`).
pub(super) struct Recusa {
    pub(super) id: String,
    pub(super) motivo: &'static str,
    pub(super) detalhe: String,
}

/// As colunas (todas, da chave), as ligações de uma tabela e os pais dela que viajam.
struct Tabela {
    todas: Vec<String>,
    chave: Vec<String>,
    lig: Ligacoes,
    pais: Vec<Pai>,
}

/// Uma alteração que passou na conferência.
pub(super) struct Pronta<'a> {
    a: std::borrow::Cow<'a, Alteracao>,
    dados: Option<serde_json::Map<String, Value>>,
    tabela: Arc<Tabela>,
    de_gerente: bool,
    refazer_usuarios: bool,
    /// Este caixa nunca recebeu a peça. Confira de novo na hora de gravar.
    preco_sem_peca: bool,
    substituidos: Vec<String>,
}

impl Pronta<'_> {
    pub(super) fn id(&self) -> &str {
        &self.a.id
    }

    pub(super) fn tabela(&self) -> &str {
        &self.a.tabela
    }

    pub(super) fn chave(&self) -> &str {
        &self.a.chave
    }

    /// A mesma, com a alteração dela (para guardar na memória).
    pub(super) fn dona(self) -> Pronta<'static> {
        Pronta { a: std::borrow::Cow::Owned(self.a.into_owned()), ..self }
    }
}

/// O erro de uma gravação: se é dos dados, foi a alteração `indice` do lote que não pôde entrar.
fn falha_ao_gravar(e: rusqlite::Error, indice: usize) -> Falha {
    if erro_dos_dados(&e) {
        Falha::Lote { indice, erro: e.to_string(), tela: frase_do_lote(&e) }
    } else {
        Falha::Outra(e.into())
    }
}

/// Um lote sendo aplicado, dentro da transação dele.
pub(super) struct Lote<'t> {
    pub(super) tx: &'t Connection,
    pub(super) origem: &'t str,
    pub(super) modo: Modo,
    beta: bool,
    contas: Option<&'t crate::troca::protocolo4::contas::EstadoDasContas>,
    tabelas: HashMap<String, Arc<Tabela>>,
    fichas: Option<HashMap<String, Vec<String>>>,
    /// No lote novo, o que já está pendente; ao reaplicar, começa vazio (as próprias pendências estão sendo tentadas, na
    /// ordem em que chegaram).
    pub(super) pend: Pendentes,
    pub(super) mudou: Mudou,
    ja_guardadas: i64,
    pendentes: usize,
    /// Conferindo ou gravando uma mudança inteira: a recusa de uma parte é da mudança toda, e fica aqui.
    pub(super) em_grupo: bool,
    pub(super) recusa: Option<Recusa>,
    /// As mudanças grandes que chegaram inteiras: entram depois deste lote, cada uma na sua vez.
    pub(super) grandes: Vec<grupo::Grande>,
    /// As mudanças que ficaram pendentes e ainda têm partes por guardar: vão depois deste lote, aos poucos.
    pub(super) a_guardar: Vec<String>,
    /// O que o gerente arquivou e nunca entrou aqui: o que aponta para isso espera (veja `depende_de_arquivada`).
    pub(super) arquivadas: Arquivadas,
}

impl<'t> Lote<'t> {
    /// Só para uma mudança inteira, fora de um lote. (Ela nunca traz `usuario` nem `config`: nem o estado das contas nem
    /// o que a Beta descarta contam aqui.)
    pub(super) fn da_mudanca(tx: &'t Connection, pend: Pendentes) -> Lote<'t> {
        Lote {
            tx,
            origem: "",
            modo: Modo::Normal,
            beta: false,
            contas: None,
            tabelas: HashMap::new(),
            fichas: None,
            pend,
            mudou: Mudou::default(),
            ja_guardadas: 0,
            pendentes: 0,
            em_grupo: true,
            recusa: None,
            grandes: Vec::new(),
            a_guardar: Vec::new(),
            arquivadas: Arquivadas::default(),
        }
    }

    /// Mais uma pendência deste caixa (uma mudança inteira conta como uma), se ainda cabe.
    pub(super) fn contar_pendencia(&mut self) -> Result<(), Falha> {
        if self.modo == Modo::Normal && self.ja_guardadas + self.pendentes as i64 >= PENDENCIAS_MAXIMAS {
            return Err(Falha::Outra(Erro::validacao(format!(
                "Há {PENDENCIAS_MAXIMAS} alterações deste caixa guardadas sem conseguir aplicar. A troca com ele parou até \
                 o gerente olhar as pendências em Configurações › Simultaneidade › Caixas."
            ))));
        }
        self.pendentes += 1;
        Ok(())
    }
}

/// A alteração não pode entrar agora: fica guardada, e as que dependem dela também. Numa mudança inteira, quem guarda
/// (todas as partes) é o `grupo`.
fn guardar(lote: &mut Lote, a: &Alteracao, motivo: &'static str, detalhe: &str) -> Result<(), Falha> {
    if lote.em_grupo {
        lote.recusa = Some(Recusa { id: a.id.clone(), motivo, detalhe: detalhe.to_string() });
        return Ok(());
    }
    lote.contar_pendencia()?;
    guardar_pendencia(lote.tx, lote.origem, a, motivo, detalhe)?;
    lote.pend.juntar(a);
    Ok(())
}

pub(super) fn aplicar_dentro(
    conn: &mut Connection,
    lista: &[Alteracao],
    origem: &str,
    cursor: Option<&AvancoCursor>,
    modo: Modo,
) -> Result<Aplicacao, Falha> {
    aplicar_com_pendencias(conn, lista, origem, cursor, modo, Pendentes::default(), &mut vec![])
}

type RecusaDoBanco = (usize, String, &'static str);

fn aplicar_com_pendencias(
    conn: &mut Connection,
    lista: &[Alteracao],
    origem: &str,
    cursor: Option<&AvancoCursor>,
    modo: Modo,
    bloqueadas: Pendentes,
    recusas: &mut Vec<RecusaDoBanco>,
) -> Result<Aplicacao, Falha> {
    // 010 (T018; desenho A §8.2, B-20): o estado das contas para o gancho da `usuario` vem da memória (presa ao resumo
    // do registro), obtido ANTES da transação do lote: nada que segura as vendas espera por uma conferência de
    // assinaturas.
    let contas = crate::troca::protocolo4::acao::estado_e_resumo(conn)?;
    #[cfg(test)]
    ganchos_de_teste::rodar(&ganchos_de_teste::ANTES_DO_LOTE, conn);
    if let Some(balcao) = crate::dados::vez::Balcao::de(conn) {
        balcao.deixar_passar();
    }
    let tx = conn.transaction()?;
    crate::cadastros::sem_uso::relogio::proteger_recuo(&tx)?;
    tx.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    // 010 (T006a, P8): numa loja da Beta, o que chega e é descartado.
    let beta = crate::troca::protocolo4::guardado::tem_linha_raiz(&tx)?;
    // 010 (T018, parecer 77, B-5): numa loja da Beta sem o estado das contas (a linha-raiz existe, mas não se lê), o
    // gancho da `usuario` não teria como corrigir nada: o lote inteiro é recusado (a transação é desfeita), em vez de
    // deixar entrar uma linha com `gerente = 1` forjada. Pela rede isso nem chega aqui (o `fio` recusa a conexão).
    if beta && contas.is_none() {
        crate::registro::anotar("T018: lote recusado: a linha-raiz desta loja não se lê");
        // Parecer 111, M-3 (T023): o mesmo texto da abertura, sem "mexido por fora".
        return Err(Erro::Interno(crate::troca::protocolo4::guardado::TEXTO_REGISTRO_DA_LOJA_ILEGIVEL.into()).into());
    }
    // 010 (T018; B-30): o resumo relido dentro da transação. Se mudou, o gancho usa o estado já obtido, e o passo único
    // roda de novo depois do commit.
    let registro_mudou = match &contas {
        Some((_, usado)) => crate::troca::protocolo4::guardado::resumo_do_registro(&tx)? != *usado,
        None => false,
    };
    let mut lote = Lote {
        tx: &tx,
        origem,
        modo,
        beta,
        contas: contas.as_ref().map(|(estado, _)| &**estado),
        tabelas: HashMap::new(),
        fichas: None,
        pend: if modo == Modo::Normal { Pendentes::carregar(&tx)? } else { bloqueadas },
        mudou: Mudou::default(),
        ja_guardadas: tx.query_row(
            &format!(
                "SELECT {UMA_POR_MUDANCA} FROM sync_pendencia
                  WHERE lado = 'recebida' AND estado = 'pendente' AND origem = ?1"
            ),
            [origem],
            |l| l.get(0),
        )?,
        pendentes: 0,
        em_grupo: false,
        recusa: None,
        grandes: Vec::new(),
        a_guardar: Vec::new(),
        arquivadas: Arquivadas::default(),
    };
    let ultimas = grupo::ultimas_do_lote(lista);
    for (indice, a) in lista.iter().enumerate() {
        if a.marca.do_grupo() {
            if a.tabela == "produto" && a.operacao == "gravar" {
                if let Some(fichas) = &mut lote.fichas {
                    fichas.entry(a.chave.clone()).or_default().push(a.id.clone());
                }
            }
            grupo::receber(&mut lote, a, ultimas.contains(&indice), indice)?;
        } else if modo == Modo::Reaplicar {
            // Depois de uma recusa, localizar as outras na mesma passagem.
            // Cada tentativa inclui o histórico e a baixa da pendência.
            tx.execute_batch("SAVEPOINT reavaliar")?;
            let resultado = match lote.conferir(a)? {
                Some(pronta) => lote.gravar(&pronta, indice),
                None => Ok(()),
            };
            match resultado {
                Ok(()) => tx.execute_batch("RELEASE reavaliar")?,
                Err(Falha::Outra(e)) => return Err(Falha::Outra(e)),
                Err(Falha::Lote { indice, erro, tela }) => {
                    tx.execute_batch("ROLLBACK TO reavaliar; RELEASE reavaliar")?;
                    recusas.push((indice, erro, tela));
                }
            }
        } else if let Some(pronta) = lote.conferir(a)? {
            lote.gravar(&pronta, indice)?;
        }
    }
    // Nenhuma parte das operações recusadas nem seus derivados sai desta
    // transação. A próxima passagem só recebe as independentes.
    if let Some((indice, erro, tela)) = recusas.pop() {
        return Err(Falha::Lote { indice, erro, tela });
    }
    let Lote { mudou, pendentes, grandes, a_guardar, .. } = lote;
    if let Some((tabela, chave, erro)) = acertar_derivados_e_ligacoes(&tx, &mudou)? {
        let indice = lista
            .iter()
            .position(|a| a.tabela == tabela && a.chave == chave)
            .or_else(|| lista.iter().position(|a| a.tabela == tabela))
            .unwrap_or(0);
        return Err(Falha::Lote { indice, erro, tela: TEXTO_LOTE_FALTA_DEPENDENCIA });
    }
    // 017 (T003): chegou a linha de alguém que deixou de ser gerente ou saiu: o passo único a acerta, com o log já gravado,
    // na mesma transação (se o registro mudou no meio, ele roda de novo depois do commit, com o estado novo).
    // 0.9.20: também quando chega o uso de uma conta, ou a linha dela: a saída por falta de uso vale ou é desfeita aqui.
    let refazer = mudou.usuarios || ["usuario", "conta_uso"].iter().any(|t| mudou.tabelas.contains(*t));
    if let Some((estado, _)) = contas.as_ref().filter(|_| refazer) {
        crate::troca::protocolo4::guardado::refazer_usuarios(&tx, estado)?;
    }
    // 016 (B1): o aviso e o cursor do lote valem juntos, mesmo se o programa cair depois do COMMIT.
    if !mudou.conclusoes.is_empty() {
        detectar_conclusoes_repetidas(&tx, Some(&mudou.conclusoes))?;
    }
    let avancou = avancar_cursor(&tx, cursor)?;
    limpar_conflitos(&tx)?;
    tx.execute("UPDATE sync_estado SET aplicando = 0 WHERE id = 1", [])?;
    tx.commit()?;
    // 010 (T018; desenho A §8.2, B-30): o registro mudou entre a leitura do estado e a transação do lote (uma passada
    // do registro gravou no meio, e o passo único dela pode ter rodado antes de o lote regravar a `usuario` com o
    // estado velho): o passo único roda de novo, agora.
    if registro_mudou {
        // Parecer 77, B-5: o lote já valeu (commit feito). Uma falha aqui não pode virar "a troca falhou" (quem chama
        // repetiria um lote já aplicado): fica anotada. A nova tentativa vem com o passo único do fim da passada que
        // mudou o registro, se ela ainda não terminou; se já terminou, só na próxima mudança do registro ou na próxima
        // abertura (`Banco::preparar`). Até lá a linha fica com menos privilégio, nunca com mais (parecer 79, R-3).
        if let Err(e) = passo_unico_depois_do_commit(conn) {
            crate::registro::anotar(&format!(
                "T018: o passo único depois do lote falhou (fica para o da passada): {e}"
            ));
        }
    }
    terminar_de_guardar_as(conn, &a_guardar);
    // Só agora, com o lote já confirmado: cada mudança grande entra numa transação só dela, que dá a vez ao balcão.
    let mut feito = Aplicacao { novas: mudou.novas, pendentes, avancou, ..Aplicacao::default() };
    for grande in grandes {
        match grupo::entrar(conn, grande) {
            Ok(grupo::Entrada::Entrou(n)) => {
                feito.novas += n;
                feito.grandes += 1;
            }
            Ok(grupo::Entrada::Guardada) => feito.pendentes += 1,
            Ok(grupo::Entrada::Depois) => {}
            // O lote já valeu, e ela continua guardada inteira: a próxima volta tenta de novo.
            Err(e) => crate::registro::anotar_limitado(
                "mudanca_grande",
                &format!("troca de dados: a mudança grande de preços não entrou agora: {e}"),
            ),
        }
    }
    Ok(feito)
}

/// O resto das mudanças grandes que o lote deixou pendentes, com o lote já confirmado. Uma falha aqui não desfaz nada: a
/// próxima volta da troca continua (veja `grupo::entrar_as_que_chegaram`).
fn terminar_de_guardar_as(conn: &Connection, ops: &[String]) {
    for op in ops {
        if let Err(e) = grupo::terminar_de_guardar(conn, op) {
            crate::registro::anotar_limitado(
                "mudanca_grande",
                &format!("troca de dados: a mudança pendente ainda tem partes por guardar: {e}"),
            );
        }
    }
}

/// No fim do que foi gravado, antes do COMMIT: refaz os derivados e confere que um registro que aponta para outro gravado
/// junto o encontra (o pai que ainda não chegou é normal: R-05). Devolve a tabela que não encontra o pai, e o erro.
pub(super) fn acertar_derivados_e_ligacoes(
    tx: &Connection,
    mudou: &Mudou,
) -> Resultado<Option<(String, String, String)>> {
    for (derivado, id) in &mudou.refazer {
        if *derivado == Derivado::IndiceDaPeca {
            crate::catalogo::codigos::Retiradas::ler(tx, id)?.desligar(tx, id)?;
        }
        refazer_derivado(tx, *derivado, id)?;
    }
    for tabela in &mudou.tabelas {
        let mut c = tx.prepare(&format!("PRAGMA foreign_key_check(\"{tabela}\")"))?;
        let violacoes: Vec<(String, Option<i64>, String, i64)> =
            c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
        drop(c);
        for (_, linha, pai, fk) in violacoes {
            let Some(linha) = linha else { continue };
            let lig = ligacoes(tx, tabela)?;
            let Some((_, cols)) = lig.get(fk as usize).or_else(|| lig.iter().find(|(p, _)| *p == pai)) else {
                continue;
            };
            let sel = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
            let falta: String =
                tx.query_row(&format!("SELECT json_array({sel}) FROM \"{tabela}\" WHERE rowid = ?1"), [linha], |l| {
                    l.get(0)
                })?;
            if mudou.gravados.contains(&(pai.clone(), falta.clone())) {
                let erro = format!("{tabela} aponta para {pai} {falta}, gravado neste lote, e não o encontra");
                let pk = colunas(tx, tabela)?.1.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(",");
                let chave =
                    tx.query_row(&format!("SELECT json_array({pk}) FROM \"{tabela}\" WHERE rowid=?1"), [linha], |l| {
                        l.get(0)
                    })?;
                return Ok(Some((tabela.clone(), chave, erro)));
            }
        }
    }
    // Também nos grupos grandes, decisões e estornos podem chegar em qualquer ordem.
    if ["escolha_deposito", "movimento_conta", "pagamento", "repasse_cheque"].iter().any(|t| mudou.tabelas.contains(*t))
    {
        crate::dados::baixas::rever_depositos(tx)?;
    }
    if ["escolha_acerto", "ordem_acerto", "vale", "venda_pagamento", "venda"].iter().any(|t| mudou.tabelas.contains(*t))
    {
        crate::dados::vales::rever_escolhas_acerto(tx)?;
    }
    Ok(None)
}

impl Lote<'_> {
    /// As colunas e as ligações da tabela (lidas uma vez por lote).
    fn tabela(&mut self, nome: &str) -> Resultado<Arc<Tabela>> {
        if let Some(t) = self.tabelas.get(nome) {
            return Ok(t.clone());
        }
        let (todas, chave) = colunas(self.tx, nome)?;
        let ligacoes = ligacoes_do_banco(self.tx, nome)?;
        let lig = ligacoes.iter().map(|l| (l.pai.clone(), l.de.clone())).collect();
        let t = Arc::new(Tabela { todas, chave, lig, pais: pais(self.tx, ligacoes)? });
        self.tabelas.insert(nome.to_string(), t.clone());
        Ok(t)
    }

    /// A alteração aponta para um registro que não existe aqui, nunca existiu (não está no registro) e cuja chegada o
    /// gerente arquivou? Então ela não entra: entraria pela metade (uma nota sem a peça de um item, a ligação de uma peça
    /// que não há), e nada mais a completaria. Fica pendente, e entra sozinha se esse registro chegar de novo.
    ///
    /// Numa mudança inteira valem todas as ligações dela. Fora de uma, só as que o banco desfaz junto com o pai (`ON
    /// DELETE CASCADE`), que só existem por ele: uma venda que só lembra a peça entra.
    ///
    /// O preço não segura ninguém: as tabelas valem para todas as peças (dono, 20/12/2026), e a mudança delas entra sem as
    /// linhas da peça arquivada. A nota de compra espera inteira: é o item dela que aponta para a peça.
    fn depende_de_arquivada(
        &mut self,
        a: &Alteracao,
        dados: Option<&serde_json::Map<String, Value>>,
        tabela: &Tabela,
    ) -> Resultado<DeArquivada> {
        let Some(d) = dados else { return Ok(DeArquivada::Nao) };
        if tabela.pais.is_empty() {
            return Ok(DeArquivada::Nao);
        }
        // Quem repassa a tabela pode ter arquivado a peça. Este caixa ainda não a viu nem tem a pendência dela.
        let arquivadas = self.arquivadas.alguma(self.tx)?;
        if !arquivadas && a.tabela != "produto_preco" {
            return Ok(DeArquivada::Nao);
        }
        let mut depende = DeArquivada::Nao;
        let em_grupo = self.em_grupo;
        let op = a.operacao_id.as_deref().filter(|_| em_grupo);
        for pai in tabela.pais.iter().filter(|p| em_grupo || p.cascata) {
            let preco = a.tabela == "produto_preco" && pai.tabela == "produto";
            if !preco && !arquivadas {
                continue;
            }
            let valores: Option<Vec<Value>> =
                pai.de.iter().map(|c| d.get(c).filter(|v| !v.is_null()).cloned()).collect();
            let Some(valores) = valores else { continue };
            let chave = serde_json::to_string(&valores)?;
            // O que existe aqui, que é quase tudo, se acha pela chave: só pelo que falta se leem as arquivadas.
            if self
                .tx
                .prepare_cached(&format!("SELECT 1 FROM \"{}\" WHERE {}", pai.tabela, pai.onde))?
                .exists([&chave])?
                || (!preco && !self.arquivadas.tem(self.tx, &pai.tabela, &chave)?)
                || self
                    .tx
                    .prepare_cached("SELECT 1 FROM alteracao WHERE tabela = ?1 AND chave = ?2 LIMIT 1")?
                    .exists(params![pai.tabela, chave])?
                || (!preco && self.vem_junto(a, &pai.tabela, &chave)?)
            {
                continue;
            }
            if !preco {
                return Ok(DeArquivada::Espera);
            }
            // Se a ficha já chegou e só espera o resto de outra mudança, o preço entra
            // e a referência fica esperando a ficha (R-05). A peça arquivada continua de fora.
            let arquivada = arquivadas && self.arquivadas.tem(self.tx, &pai.tabela, &chave)?;
            if !self.ficha_guardada(&chave, op, arquivada)? {
                depende = DeArquivada::PrecoDaPeca;
            }
        }
        Ok(depende)
    }

    /// Indexe as fichas uma vez por lote. O estado pode mudar no mesmo lote, por isso consulte cada candidata pelo id.
    fn ficha_guardada(&mut self, chave: &str, op: Option<&str>, arquivada: bool) -> Resultado<bool> {
        if self.fichas.is_none() {
            let mut fichas = HashMap::<String, Vec<String>>::new();
            let mut c = self.tx.prepare_cached(
                "SELECT chave, alteracao_id FROM sync_pendencia INDEXED BY sync_pendencia_estado
                  WHERE estado IN ('esperando', 'pendente') AND lado = 'recebida'
                    AND tabela = 'produto' AND operacao = 'gravar'",
            )?;
            let mut linhas = c.query([])?;
            while let Some(l) = linhas.next()? {
                fichas.entry(l.get(0)?).or_default().push(l.get(1)?);
            }
            self.fichas = Some(fichas);
        }
        let Some(ids) = self.fichas.as_ref().and_then(|f| f.get(chave)) else { return Ok(false) };
        let mut c = self.tx.prepare_cached(
            "SELECT 1 FROM sync_pendencia WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1
                AND tabela = 'produto' AND operacao = 'gravar' AND chave = ?2
                AND estado IN ('esperando', 'pendente')
                AND ((grupo_total > 0 AND operacao_id = ?3) OR (estado = 'esperando' AND NOT ?4))",
        )?;
        for id in ids {
            if c.exists(params![id, chave, op, arquivada])? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Numa mudança inteira, o registro pode vir nela mesma (o gerente arquivou uma versão anterior).
    fn vem_junto(&self, a: &Alteracao, tabela: &str, chave: &str) -> Resultado<bool> {
        let Some(op) = a.operacao_id.as_deref().filter(|_| self.em_grupo) else { return Ok(false) };
        Ok(self
            .tx
            .prepare_cached(
                "SELECT 1 FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
                  WHERE operacao_id = ?1 AND estado IN ('pendente', 'esperando') AND grupo_total > 0
                    AND lado = 'recebida' AND tabela = ?2 AND chave = ?3 AND operacao = 'gravar' LIMIT 1",
            )?
            .exists(params![op, tabela, chave])?)
    }

    /// Só a conferência: `None` quando não há o que gravar (descartada de propósito, já vista) ou quando ela ficou guardada.
    pub(super) fn conferir<'a>(&mut self, a: &'a Alteracao) -> Result<Option<Pronta<'a>>, Falha> {
        let (tx, modo) = (self.tx, self.modo);
        if !TABELAS.contains(&a.tabela.as_str()) {
            guardar(
                self,
                a,
                "incompativel_esquema",
                &format!("a tabela {} não existe nesta versão do Rustinho", a.tabela),
            )?;
            return Ok(None);
        }
        // Etapa B da 0.9.20: a numeração estragada não deixa juntar as partes, e a alteração não entra sozinha.
        if !self.em_grupo && a.marca.do_grupo() {
            guardar(self, a, "invalida", TEXTO_MUDANCA_INVALIDA)?;
            return Ok(None);
        }
        // D-16: da tabela de configurações só chegam as da loja (as mesmas
        // que os gatilhos mandam); as deste computador nunca vêm da rede.
        // Descarte de propósito: não vira pendência.
        // 010 (T008, P5): na reaplicação, a pendência do que é descartado sai da fila (resolvida): senão ficaria
        // pendente para sempre (achado pelo teste `t008_reaplicar_o_que_a_beta_descarta`).
        if a.tabela == "config" && !config_da_loja(&a.chave) {
            if modo == Modo::Reaplicar {
                marcar_resolvida(tx, &a.id)?;
            }
            return Ok(None);
        }
        if self.beta && a.tabela == "config" && config_descartada_na_beta(&a.chave) {
            if modo == Modo::Reaplicar {
                marcar_resolvida(tx, &a.id)?;
            }
            return Ok(None);
        }
        // 010 (T018; desenho A §8.1 e §8.2): o gancho da `usuario`, antes de "já vista" e também na reaplicação, antes
        // do log: o `gerente` corrigido pelo estado das contas (o log já o guarda corrigido, para não repassar o
        // forjado); na linha de um gerente a tabela fica ativa e com o marcador. O `ativo` e o `senha_hash` vão ao log
        // como chegaram (M-3; 017, v2.2 A1): se a pessoa deixar de ser gerente, é deles que a linha é refeita. O `apagar`
        // de uma linha com conta é descartado (na reaplicação, a pendência sai resolvida).
        let mut de_gerente = false;
        let mut refazer_usuarios = false;
        let a = match self.contas {
            Some(estado) if a.tabela == "usuario" => match gancho_da_usuario(estado, a) {
                GanchoDaUsuario::Igual => std::borrow::Cow::Borrowed(a),
                GanchoDaUsuario::Descartar => {
                    if modo == Modo::Reaplicar {
                        marcar_resolvida(tx, &a.id)?;
                    }
                    return Ok(None);
                }
                GanchoDaUsuario::Corrigida { alteracao, linha } => {
                    de_gerente = linha == LinhaDaTabela::Gerente;
                    refazer_usuarios = linha == LinhaDaTabela::Refazer;
                    alteracao.map_or(std::borrow::Cow::Borrowed(a), std::borrow::Cow::Owned)
                }
            },
            _ => std::borrow::Cow::Borrowed(a),
        };
        // Já vista (reenvio, a própria alteração voltando, backup restaurado
        // em outro caixa): nada a fazer, nem aviso. Pelo id, não pela data
        // (o log guarda o id de toda versão, mesmo compactada). Uma alteração
        // deste caixa que ele não tem mais (perdeu ao restaurar um backup)
        // volta dos outros e é aplicada.
        if ja_vista(tx, &a.id)? {
            // (A parte de uma mudança inteira só se resolve com ela: veja `grupo::encerrar`.)
            if modo == Modo::Reaplicar && !self.em_grupo {
                marcar_resolvida(tx, &a.id)?;
            }
            return Ok(None);
        }
        // Já guardada como pendência (o mesmo lote chegando de novo).
        if !self.em_grupo && modo == Modo::Normal && ja_pendente(tx, &a.id)? {
            if a.compactada
                && a.dados.is_none()
                && a.tabela == "produto_preco"
                && a.operacao == "gravar"
                && a.incompativel.is_none()
                && self.pend.recusados.get(&a.chave).is_some_and(|lista| {
                    lista.iter().any(|(p, o, id)| (*p, *o, id) == (a.marca.precedencia, a.ordem, &a.id))
                })
            {
                self.registrar_recusado(&a.id)?;
            } else {
                renovar_copia(tx, &a)?;
            }
            return Ok(None);
        }
        if let Some(m) = &a.incompativel {
            guardar(self, &a, "incompativel_esquema", m)?;
            return Ok(None);
        }
        let tabela = self.tabela(&a.tabela)?;
        if let Some(m) = invalida(&a, &tabela.chave) {
            let detalhe = if matches!(a.tabela.as_str(), "produto" | "produto_preco" | "tabela_preco") {
                crate::registro::anotar_limitado(&format!("pendencia:{}", a.id), &m);
                if a.tabela == "produto" && !a.marca.do_grupo() {
                    "Não foi possível ler o cadastro desta peça. Confira a ficha no outro caixa"
                } else {
                    "Não foi possível ler esta mudança. Confira a ficha ou os preços no outro caixa."
                }
            } else {
                &m
            };
            guardar(self, &a, "invalida", detalhe)?;
            return Ok(None);
        }
        let dados: Option<serde_json::Map<String, Value>> = if a.operacao == "gravar" && !a.compactada {
            match a.dados.as_deref().map(serde_json::from_str::<Value>) {
                Some(Ok(Value::Object(m))) => Some(m),
                _ => None,
            }
        } else {
            None
        };
        // Nem uma gravação nem um descarte de outro caixa podem tocar a fila local.
        if a.tabela == "trabalho"
            && (dados.as_ref().is_some_and(|m| {
                m.get("tipo").and_then(Value::as_str) == Some("importacao")
                    && m.get("alvo_id").and_then(Value::as_str) == Some("compras")
            }) || tx.prepare_cached(
                "SELECT 1 FROM trabalho WHERE id = json_extract(?1, '$[0]') AND tipo = 'importacao' AND alvo_id = 'compras'",
            )?.exists([&a.chave])?)
        {
            if modo == Modo::Reaplicar {
                marcar_resolvida(tx, &a.id)?;
            }
            return Ok(None);
        }
        if a.tabela == "produto_preco" && dados.as_ref().is_some_and(|d| !preco_valido(d)) {
            guardar(self, &a, "erro_aplicacao", "Este preço não pôde entrar. Confira a ficha no outro caixa.")?;
            return Ok(None);
        }
        if let Some(m) = depende_de_pendente(&self.pend, &a, dados.as_ref(), &tabela.lig) {
            guardar(self, &a, "dependencia_suspensa", &m)?;
            return Ok(None);
        }
        // Uma ficha avulsa não pode desfazer o lote que traz a correção. No grupo, confira só no fim.
        let avulsa = dados.as_ref().filter(|_| !self.em_grupo && a.tabela == "produto");
        if let Some(id) = avulsa.and_then(|d| d["id"].as_str()) {
            if !self.tem_a_peca(Some(id))? && self.precos_guardados(id)?.iter().any(|s| ler_preco(s).is_none()) {
                self.pend.esperam_preco.insert(a.chave.clone());
                guardar(self, &a, "erro_aplicacao", PRECO_GUARDADO)?;
                return Ok(None);
            }
        }
        let depende = self.depende_de_arquivada(&a, dados.as_ref(), &tabela)?;
        if matches!(depende, DeArquivada::Espera) {
            guardar(self, &a, "dependencia_suspensa", espera::TEXTO_DEPENDE_DE_ARQUIVADA)?;
            return Ok(None);
        }
        let preco_sem_peca = matches!(depende, DeArquivada::PrecoDaPeca);
        // Revisão 12, §4: o retrato ilegível (o recebido ou o deste caixa) não entra no log nem desfaz o lote. Fica
        // guardado como pendência para conferência; o cursor avança e o resto do lote segue.
        if a.tabela == "trabalho" && !a.compactada {
            let retrato_valido = |texto: &str| -> bool {
                serde_json::from_str::<Value>(texto)
                    .ok()
                    .and_then(|linha| linha["estado_json"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()))
                    .is_some_and(|estado| estado.is_object())
            };
            let ultima = versao_atual(tx, &a.tabela, &a.chave)?;
            let recebido_ruim = a.operacao == "gravar" && !a.dados.as_deref().is_some_and(retrato_valido);
            let local_ruim =
                ultima.as_ref().and_then(|v| v.dados.as_deref()).is_some_and(|texto| !retrato_valido(texto));
            if recebido_ruim || local_ruim {
                let motivo = if recebido_ruim {
                    "Não foi possível ler o rascunho recebido. Ele ficou guardado para conferência."
                } else {
                    "Não foi possível conferir o rascunho deste computador. A outra versão ficou guardada."
                };
                guardar(self, &a, "invalida", motivo)?;
                return Ok(None);
            }
        }
        let mut substituidos = Vec::new();
        if a.tabela == "produto_preco" && !a.compactada {
            if let Some(lista) = self.pend.recusados.get(&a.chave) {
                for (p, o, id) in lista {
                    if (a.marca.precedencia, a.ordem, &a.id) > (*p, *o, id) {
                        substituidos.push(id.clone());
                    }
                }
            }
        }
        Ok(Some(Pronta { a, dados, tabela, de_gerente, refazer_usuarios, preco_sem_peca, substituidos }))
    }

    /// Só a linhagem viaja. O conteúdo original fica no histórico da pendência.
    fn registrar_recusado(&mut self, id: &str) -> Resultado<()> {
        let mut c = self.tx.prepare_cached(
            "INSERT INTO alteracao (id, tabela, chave, operacao, dispositivo, quando, base, ordem, compactada,
                                    operacao_id, precedencia)
             SELECT alteracao_id, tabela, chave, operacao, dispositivo, quando, base, ordem, 1, operacao_id, precedencia
               FROM sync_pendencia WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado = 'pendente'",
        )?;
        self.mudou.novas += c.execute([id])?;
        marcar_resolvida(self.tx, id)
    }

    /// Grava uma alteração conferida: no registro e, se for a versão que vale, na tabela dela. O preço da peça que o gerente
    /// arquivou vai só para o registro: os outros caixas o recebem daqui, e ele vem com a peça, se ela voltar.
    pub(super) fn gravar(&mut self, pronta: &Pronta, indice: usize) -> Result<(), Falha> {
        #[cfg(test)]
        std::thread::sleep(ganchos_de_teste::DEMORA.with(|d| d.get()));
        let tx = self.tx;
        let a: &Alteracao = &pronta.a;
        let chave = &pronta.tabela.chave;
        let dados = pronta.dados.as_ref();
        // Mesmo uma versão que perdeu na ordem geral pode conter a senha mais nova.
        self.mudou.usuarios |= pronta.refazer_usuarios || pronta.a.tabela == "usuario";
        // A versão que vale agora deste registro, neste caixa (a compactada só entra para a cadeia).
        for id in &pronta.substituidos {
            self.registrar_recusado(id)?;
        }
        let ultima = if a.compactada { None } else { versao_atual(tx, &a.tabela, &a.chave)? };
        if self.modo == Modo::Reaplicar {
            marcar_resolvida(tx, &a.id)?;
        }
        // (Entre a conferência de uma mudança grande e a gravação dela, a peça pode ter voltado.)
        let de_fora = pronta.preco_sem_peca && !self.tem_a_peca(dados.and_then(|d| d["produto_id"].as_str()))?;
        self.mudou.tabelas.insert(a.tabela.clone());
        if a.tabela == "trabalho" {
            tx.execute(
                "UPDATE trabalho SET editado_fora=1
                WHERE id=json_extract(?1,'$[0]') AND editado_fora=0
                  AND ?2<>coalesce((SELECT valor FROM config WHERE chave='dispositivo_id'),'')",
                params![a.chave, a.dispositivo],
            )?;
        }
        if a.operacao == "gravar" && !a.compactada {
            self.mudou.gravados.insert((a.tabela.clone(), a.chave.clone()));
        }
        // Versão velha sem dados (o outro caixa compactou): entra só para a
        // cadeia de versões. Já perdeu lá para outra, que também vem.
        if a.compactada {
            tx.execute(
                "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, historia, compactada, operacao_id,
                                        precedencia)
                 VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, NULL, 1, ?9, ?10)",
                params![a.id, a.tabela, a.chave, a.operacao, a.dispositivo, a.quando, a.base, a.ordem, a.operacao_id,
                        a.marca.precedencia],
            )?;
            self.mudou.novas += 1;
            return Ok(());
        }
        // A versão atual já foi lida antes da conferência e da entrada no log.
        tx.prepare_cached(
            "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, historia, operacao_id,
                                    precedencia, grupo_posicao, grupo_total)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )?
        .execute(params![
            a.id,
            a.tabela,
            a.chave,
            a.operacao,
            a.dados,
            a.dispositivo,
            a.quando,
            a.base,
            a.ordem,
            a.historia,
            a.operacao_id,
            a.marca.precedencia,
            a.marca.posicao,
            a.marca.total
        ])?;
        self.mudou.novas += 1;
        let chegou = Versao {
            id: a.id.clone(),
            dispositivo: a.dispositivo.clone(),
            base: a.base.clone(),
            dados: a.dados.clone(),
            ordem: a.ordem,
            historia: a.historia.clone(),
            precedencia: a.marca.precedencia,
        };
        if let Some(u) = &ultima {
            let ganhou = chegou.vale_mais_que(u);
            // Feitas sem uma ver a outra, ou sem como saber: fica anotado para
            // o gerente, com as duas guardadas. Uma feita depois da outra
            // (mesmo com o relógio atrasado) não é conflito.
            let r = relacao(tx, &chegou, u)?;
            // 016 T081 F4: o trabalho é da pessoa. Uma edição concorrente vira outro rascunho dela, sem abrir um
            // conflito de conteúdo para o gerente.
            if a.tabela == "trabalho" && matches!(r, Relacao::Concorrente | Relacao::Incerta) {
                let (ficou, perdeu) = if ganhou { (&chegou, u) } else { (u, &chegou) };
                let guardar = if ficou.dados.is_none() || perdeu.dados.is_some() { perdeu } else { ficou };
                if guardar.dados.is_some()
                    && (ficou.dados.is_none()
                        || perdeu.dados.is_none()
                        || !diferencas(ficou.dados.as_deref(), perdeu.dados.as_deref()).is_empty())
                {
                    preservar_versao_do_autor(tx, &a.chave, guardar)?;
                }
            }
            if matches!(r, Relacao::Concorrente | Relacao::Incerta) && a.tabela != "auditoria" && a.tabela != "trabalho"
            {
                let (ficou, perdeu) = if ganhou { (&chegou, u) } else { (u, &chegou) };
                // Uma versão antiga inválida não é uma opção para o gerente.
                let invalido =
                    a.tabela == "produto_preco" && u.dados.as_deref().is_some_and(|s| ler_preco(s).is_none());
                if !invalido && !diferencas(ficou.dados.as_deref(), perdeu.dados.as_deref()).is_empty() {
                    anotar_conflito(tx, &a.tabela, &a.chave, ficou, perdeu, r)?;
                }
            }
            if !ganhou {
                return Ok(());
            }
        }
        // A disputa já foi anotada. Para a ficha que entra neste grupo, grave só o preço final.
        if de_fora
            || (a.tabela == "produto_preco"
                && dados.and_then(|d| d["produto_id"].as_str()).is_some_and(|id| self.mudou.precos.contains_key(id)))
        {
            return Ok(());
        }
        let valores_chave: Vec<Value> = serde_json::from_str(&a.chave).map_err(Erro::from)?;
        if let Some((coluna, derivado)) = crate::dados::esquema::alimenta(&a.tabela) {
            for id in donos_do_derivado(tx, &a.tabela, chave, &valores_chave, coluna, dados)? {
                self.mudou.refazer.insert((derivado, id));
            }
        }
        let falha = |e: rusqlite::Error| falha_ao_gravar(e, indice);
        if a.operacao == "apagar" {
            let onde = chave
                .iter()
                .enumerate()
                .map(|(i, c)| format!("\"{c}\" = ?{}", i + 1))
                .collect::<Vec<_>>()
                .join(" AND ");
            tx.execute(
                &format!("DELETE FROM \"{}\" WHERE {onde}", a.tabela),
                params_from_iter(valores_chave.iter().map(para_sql)),
            )
            .map_err(falha)?;
            return Ok(());
        }
        let Some(dados) = dados else { return Ok(()) };
        let mut dados = std::borrow::Cow::Borrowed(dados);
        // 010 (T018; §8.2): só a tabela recebe o marcador e o `ativo` do gerente (o log ficou com o que chegou).
        if pronta.de_gerente {
            let dados = dados.to_mut();
            dados.insert("ativo".to_string(), json!(1));
            dados.insert("senha_hash".to_string(), Value::String(crate::usuarios::MARCADOR_DE_GERENTE.to_string()));
        }
        // A peça que o gerente tinha arquivado: agora ela existe aqui, e o que ficou guardado vem com ela.
        let peca = valores_chave.first().and_then(|v| v.as_str()).filter(|_| a.tabela == "produto");
        let voltou = peca.is_some()
            && self.arquivadas.alguma(tx)?
            && !self.tem_a_peca(peca)?
            && self.arquivadas.tem(tx, &a.tabela, &a.chave)?;
        self.por_na_tabela(&a.tabela, &pronta.tabela, &dados).map_err(falha)?;
        if a.tabela == "auditoria"
            && matches!(
                dados.get("acao").and_then(Value::as_str),
                Some("produto.retirar_gtin" | "produto.retirar_barras")
            )
        {
            if let Some(id) = dados.get("entidade_id").and_then(Value::as_str) {
                self.mudou.refazer.insert((Derivado::IndiceDaPeca, id.to_string()));
            }
        }
        if let Some(peca) = peca.filter(|_| voltou || ultima.is_none()) {
            if voltou {
                self.trazer_a_peca(peca, &a.chave)?;
            }
            if self.em_grupo {
                self.mudou.precos.insert(peca.to_string(), a.id.clone());
            } else {
                self.trazer_precos(peca, indice)?;
            }
        }
        if a.tabela == "trabalho_conclusao" {
            if let Some(id) = dados["id"].as_str() {
                self.mudou.conclusoes.push(id.to_string());
            }
        }
        // 016 T081 F4: o rascunho de outro computador que chegou é da pessoa (não de backup: DR-6). O que volta para o
        // computador que o começou continua dele, sem a marca.
        if a.tabela == "trabalho" {
            tx.execute(
                "UPDATE trabalho SET pela_troca = 1
                  WHERE id = ?1 AND pela_troca = 0
                    AND dispositivo_origem <> COALESCE((SELECT valor FROM config WHERE chave = 'dispositivo_id'), '')",
                params_from_iter(valores_chave.iter().map(para_sql)),
            )
            .map_err(falha)?;
        }
        Ok(())
    }

    /// Põe na tabela dela a linha de uma versão que vale.
    fn por_na_tabela(
        &self,
        nome: &str,
        tabela: &Tabela,
        dados: &serde_json::Map<String, Value>,
    ) -> Result<(), rusqlite::Error> {
        // Só as colunas que existem aqui (um caixa com versão mais nova pode ter
        // mais) e que viajam: a derivada e a local que vierem (de um log de
        // antes da 5.2) são ignoradas; a derivada é refeita aqui.
        let (todas, chave) = (&tabela.todas, &tabela.chave);
        let cols: Vec<&String> = todas
            .iter()
            .filter(|c| dados.contains_key(c.as_str()) && crate::dados::esquema::coluna_viaja(nome, c))
            .filter(|c| !(self.beta && coluna_descartada_na_beta(nome, c)))
            .collect();
        let nomes = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let marcas = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ");
        let atualizar: Vec<String> =
            cols.iter().filter(|c| !chave.contains(c)).map(|c| format!("\"{c}\" = excluded.\"{c}\"")).collect();
        let conflito = if atualizar.is_empty() {
            "DO NOTHING".to_string()
        } else {
            format!("DO UPDATE SET {}", atualizar.join(", "))
        };
        // A mesma linha (pela chave natural) já gravada aqui com outro id: fica
        // a daqui; a que chegou fica só no log (passo 5.2, PEND-35).
        let repetida =
            if crate::dados::esquema::chave_natural(nome).is_some() { " ON CONFLICT DO NOTHING" } else { "" };
        let sql = format!(
            "INSERT INTO \"{nome}\" ({nomes}) VALUES ({marcas}) ON CONFLICT ({}) {conflito}{repetida}",
            chave.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
        );
        self.tx.prepare_cached(&sql)?.execute(params_from_iter(cols.iter().map(|c| para_sql(&dados[c.as_str()]))))?;
        Ok(())
    }

    fn tem_a_peca(&self, id: Option<&str>) -> Resultado<bool> {
        Ok(self.tx.prepare_cached("SELECT 1 FROM produto WHERE id = ?1")?.exists([id])?)
    }

    /// A peça que o gerente tinha arquivado chegou de novo e entrou: vem com ela o que ficou guardado, para ela não ficar
    /// aqui sem preço, sem código ou com o estoque errado. Primeiro o que está arquivado, parte por parte: a que não pode
    /// entrar continua arquivada, e não segura a peça.
    fn trazer_a_peca(&mut self, peca: &str, chave: &str) -> Result<(), Falha> {
        for a in arquivadas_da_peca(self.tx, peca, chave)? {
            // (A mudança que cria um tamanho ou uma cor mexe em duas peças, e a que apaga não diz de quem era.)
            let dela = a.operacao != "apagar" || self.e_da_peca(&a, peca)?;
            if dela && self.entra_sozinha(&a)? {
                self.tx.execute(
                    "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2
                      WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado = 'arquivada_manual'",
                    params![a.id, tempo::agora()],
                )?;
            }
        }
        Ok(())
    }

    /// A correção do preço pode vir depois da ficha, ainda na mesma mudança.
    pub(super) fn concluir_precos(&mut self, indice: usize) -> Result<(), (String, Falha)> {
        for (peca, id) in std::mem::take(&mut self.mudou.precos) {
            self.trazer_precos(&peca, indice).map_err(|e| (id, e))?;
        }
        Ok(())
    }

    fn precos_guardados(&self, peca: &str) -> Resultado<Vec<String>> {
        let precos: Vec<String> = self
            .tx
            .prepare_cached(
                "SELECT json_array(?1, t.numero) FROM tabela_preco t
                  WHERE EXISTS (SELECT 1 FROM alteracao a
                                 WHERE a.tabela = 'produto_preco' AND a.chave = json_array(?1, t.numero))",
            )?
            .query_map([peca], |l| l.get(0))?
            .collect::<Result<_, _>>()?;
        let mut dados = Vec::new();
        for chave in precos {
            if let Some(texto) = versao_atual(self.tx, "produto_preco", &chave)?.and_then(|v| v.dados) {
                dados.push(texto);
            }
        }
        Ok(dados)
    }

    /// Também no terceiro caixa, use a versão que venceu enquanto o cadastro ainda não estava aqui.
    fn trazer_precos(&mut self, peca: &str, indice: usize) -> Result<(), Falha> {
        let precos = self.precos_guardados(peca)?;
        if precos.is_empty() {
            return Ok(());
        }
        let tabela = self.tabela("produto_preco")?;
        for texto in precos {
            // Este preço já está no registro. A ficha fica pendente para tentar de novo com ele.
            let recusa = |erro| Falha::Lote { indice, erro, tela: PRECO_GUARDADO };
            let dados = ler_preco(&texto).ok_or_else(|| recusa("Preço inválido no registro".into()))?;
            self.por_na_tabela("produto_preco", &tabela, &dados).map_err(|e| {
                if erro_dos_dados(&e) {
                    recusa(e.to_string())
                } else {
                    e.into()
                }
            })?;
        }
        Ok(())
    }

    /// O registro de que a alteração fala está aqui, e é desta peça?
    fn e_da_peca(&mut self, a: &Alteracao, peca: &str) -> Resultado<bool> {
        let tabela = self.tabela(&a.tabela)?;
        if !tabela.todas.iter().any(|c| c == "produto_id") {
            return Ok(false);
        }
        let onde: String = (tabela.chave.iter().enumerate())
            .map(|(i, c)| format!(" AND \"{c}\" = json_extract(?2, '$[{i}]')"))
            .collect();
        Ok(self
            .tx
            .prepare_cached(&format!("SELECT 1 FROM \"{}\" WHERE produto_id = ?1{onde}", a.tabela))?
            .exists([peca, &a.chave])?)
    }

    /// Uma alteração arquivada, fora da mudança em que veio. `false`: ainda não pode entrar.
    fn entra_sozinha(&mut self, a: &Alteracao) -> Result<bool, Falha> {
        if ja_vista(self.tx, &a.id)? {
            return Ok(true);
        }
        // (Conferida como parte de uma mudança: a recusa não vira uma pendência nova.)
        let em_grupo = std::mem::replace(&mut self.em_grupo, true);
        let conferida = self.conferir(a);
        self.em_grupo = em_grupo;
        match conferida? {
            Some(pronta) => self.sem_parar(|lote| lote.gravar(&pronta, 0)),
            None => Ok(false),
        }
    }

    /// Faz uma gravação que não pode segurar o que está em volta: se uma regra do banco a recusar, só ela é desfeita
    /// (`false`).
    fn sem_parar(&mut self, gravar: impl FnOnce(&mut Self) -> Result<(), Falha>) -> Result<bool, Falha> {
        self.tx.execute_batch("SAVEPOINT uma_so")?;
        let antes = std::mem::take(&mut self.mudou);
        let r = gravar(self);
        let feito = std::mem::replace(&mut self.mudou, antes);
        match r {
            Ok(()) => {
                self.tx.execute_batch("RELEASE uma_so")?;
                self.mudou.juntar(feito);
                Ok(true)
            }
            Err(Falha::Lote { erro, .. }) => {
                self.tx.execute_batch("ROLLBACK TO uma_so; RELEASE uma_so")?;
                crate::registro::anotar_limitado(
                    "peca_que_voltou",
                    &format!("troca de dados: a peça voltou sem uma parte: {erro}"),
                );
                Ok(false)
            }
            Err(outra) => Err(outra),
        }
    }
}

/// 010 (T018; desenho A §8.1 e §8.2): o que o gancho faz com uma alteração da `usuario` que chegou.
enum GanchoDaUsuario {
    /// Nada a corrigir.
    Igual,
    /// O `apagar` de uma linha ligada a uma conta: descartado (doc 23 §4.3).
    Descartar,
    /// A alteração com o `gerente` corrigido pelo estado (`None`: já estava certo), e o que a tabela recebe. O `ativo`
    /// legível e o `senha_hash` vão ao log como chegaram (M-3; 017, v2.2 A1).
    Corrigida { alteracao: Option<Alteracao>, linha: LinhaDaTabela },
}

/// 017 (T003): o que a tabela `usuario` recebe de uma alteração que passou pelo gancho.
#[derive(Clone, Copy, PartialEq, Eq)]
enum LinhaDaTabela {
    /// A linha não tem conta: o que chegou.
    ComoChegou,
    /// A linha é de um gerente: ativa e com o marcador no `senha_hash`.
    Gerente,
    /// As contas da linha saíram: o que chegou, e o passo único acerta antes do commit.
    Refazer,
}

/// 010 (T018; §8.2): o gancho da `usuario`. Só consulta o mapa `usuario_id → contas` do estado já calculado (nenhuma
/// conferência de assinatura aqui dentro, B-20). Nunca descarta nem pendura uma gravação: corrige e aceita o resto.
fn gancho_da_usuario(estado: &crate::troca::protocolo4::contas::EstadoDasContas, a: &Alteracao) -> GanchoDaUsuario {
    let id = serde_json::from_str::<Vec<Value>>(&a.chave)
        .ok()
        .and_then(|v| v.first().and_then(|x| x.as_str().map(str::to_string)));
    let Some(id) = id else { return GanchoDaUsuario::Igual };
    let derivadas = estado.derivadas_da_linha(&id);
    if a.operacao == "apagar" {
        return if derivadas.is_some() { GanchoDaUsuario::Descartar } else { GanchoDaUsuario::Igual };
    }
    if a.operacao != "gravar" || a.compactada {
        return GanchoDaUsuario::Igual;
    }
    let Some(Ok(Value::Object(mut m))) = a.dados.as_deref().map(serde_json::from_str::<Value>) else {
        return GanchoDaUsuario::Igual;
    };
    // Parecer 109, A-1 (T023): só bool, 0 ou 1 valem como o valor de `gerente` e `ativo` (`como_01`). Qualquer outro
    // (2, "1", 1.0, "sim", 1.5, [1]) é reescrito como o inteiro certo: a afinidade INTEGER guardaria 1 ou 2 (um operador
    // com cara de gerente), e um texto ou uma fração impediriam o banco de abrir.
    let canonico = crate::troca::protocolo4::guardado::como_01;
    let mut mudou = false;
    let mut por = |m: &mut serde_json::Map<String, Value>, campo: &str, valor: bool| {
        let atual = m.get(campo);
        if atual.and_then(canonico) != Some(valor) {
            let novo = if matches!(atual, Some(Value::Bool(_))) { json!(valor) } else { json!(valor as i64) };
            m.insert(campo.to_string(), novo);
            mudou = true;
        }
    };
    match derivadas {
        Some(d) => por(&mut m, "gerente", d.gerente),
        // Sem conta, nunca gerente (M-16 a M-24).
        None if m.contains_key("gerente") => por(&mut m, "gerente", false),
        None => {}
    }
    // O `ativo` legível fica como veio; o ilegível vira 0 (inativo), com anotação. 017 (v2.2, A1): também na linha com conta
    // (a tabela de um gerente fica ativa de qualquer jeito).
    if m.get("ativo").is_some_and(|v| canonico(v).is_none()) {
        crate::registro::anotar("T023: um usuário chegou com o 'ativo' ilegível; no registro, fica inativo");
        por(&mut m, "ativo", false);
    }
    let alteracao = mudou.then(|| Alteracao { dados: Some(Value::Object(m).to_string()), ..a.clone() });
    if alteracao.is_none() && derivadas.is_none() {
        return GanchoDaUsuario::Igual;
    }
    let linha = match derivadas {
        None => LinhaDaTabela::ComoChegou,
        Some(d) if d.gerente => LinhaDaTabela::Gerente,
        Some(_) => LinhaDaTabela::Refazer,
    };
    GanchoDaUsuario::Corrigida { alteracao, linha }
}

/// 010 (T018; desenho A §8.2, B-30 e B-37): o passo único depois do commit do lote, com o estado do resumo novo
/// (obtido fora de transação) e uma transação curta só para as colunas derivadas. A transação curta relê o resumo: se
/// outra passada gravou no meio, desfaz, obtém o estado de novo e repete (até 3 vezes; depois, fica para o passo único
/// do fim da passada que mudou o registro, que sempre roda).
fn passo_unico_depois_do_commit(conn: &mut Connection) -> Resultado<()> {
    use crate::troca::protocolo4::{acao, guardado};
    for _ in 0..3 {
        let Some((estado, resumo)) = acao::estado_e_resumo(conn)? else { return Ok(()) };
        #[cfg(test)]
        ganchos_de_teste::rodar(&ganchos_de_teste::ANTES_DA_CURTA, conn);
        let tx = conn.transaction()?;
        if guardado::resumo_do_registro(&tx)? != resumo {
            continue;
        }
        guardado::refazer_usuarios(&tx, &estado)?;
        tx.commit()?;
        return Ok(());
    }
    crate::registro::anotar(
        "T018: o registro mudou três vezes durante o passo único depois do lote; fica para o da passada",
    );
    Ok(())
}

/// 010 (T018): pontos só de teste para fazer uma passada do registro gravar no meio (testes 1c e 1d do §8.5). Cada
/// gancho roda uma vez e sai.
#[cfg(test)]
pub(crate) mod ganchos_de_teste {
    use std::cell::RefCell;

    pub(crate) type Gancho = Box<dyn FnMut(&mut rusqlite::Connection)>;
    /// O que roda várias vezes, e só olha.
    pub(crate) type Olhar = Box<dyn FnMut(&rusqlite::Connection)>;

    thread_local! {
        /// Depois de o lote obter o estado e antes de a transação dele começar (B-30).
        pub(crate) static ANTES_DO_LOTE: RefCell<Option<Gancho>> = RefCell::new(None);
        /// Depois de o passo único (depois do commit) obter o estado e antes da transação curta dele (B-37).
        pub(crate) static ANTES_DA_CURTA: RefCell<Option<Gancho>> = RefCell::new(None);
        /// Depois de a mudança grande ser conferida e antes de ela começar a gravar.
        pub(crate) static ANTES_DE_GRAVAR_A_GRANDE: RefCell<Option<Gancho>> = RefCell::new(None);
        /// Quanto cada alteração demora a mais para gravar (um computador muito mais lento).
        pub(crate) static DEMORA: std::cell::Cell<std::time::Duration> =
            const { std::cell::Cell::new(std::time::Duration::ZERO) };
        /// Quantas vezes o banco olhou para o balcão enquanto gravava uma mudança grande: conta as operações dele.
        pub(crate) static OLHADAS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
        /// Quantas partes guardadas foram lidas para pôr as mudanças inteiras.
        pub(crate) static PARTES_LIDAS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
        /// Antes de cada tanto de partes de uma mudança grande que ficou pendente (veja `grupo::terminar_de_guardar`).
        pub(crate) static ENTRE_PEDACOS: RefCell<Option<Olhar>> = const { RefCell::new(None) };
    }

    pub(crate) fn entre_pedacos(conn: &rusqlite::Connection) {
        ENTRE_PEDACOS.with(|g| g.borrow_mut().iter_mut().for_each(|g| g(conn)));
    }

    pub(crate) fn rodar(
        qual: &'static std::thread::LocalKey<RefCell<Option<Gancho>>>,
        conn: &mut rusqlite::Connection,
    ) {
        if let Some(mut g) = qual.with(|g| g.borrow_mut().take()) {
            g(conn);
        }
    }
}

/// O dono refaz um derivado (passo 5.2, DP-15). Sem `_`: um derivado novo no
/// `dados::esquema` não compila sem dizer aqui quem o refaz.
pub(super) fn refazer_derivado(conn: &Connection, derivado: Derivado, id: &str) -> Resultado<()> {
    match derivado {
        // A peça pode ainda não ter chegado (R-05): refeito quando ela chegar.
        Derivado::IndiceDaPeca => {
            crate::catalogo::codigos::refazer_indice(conn, id)?;
        }
    }
    Ok(())
}

/// Refaz todos os derivados de todas as linhas donas (N-I1: depois de
/// restaurar um backup, que pode ser de antes da 5.2, com o índice velho do
/// D01; veja `backup::Pendente::aplicar`). Só mexe em colunas que não viajam:
/// não grava alteração. Devolve quantas linhas.
pub fn refazer_todos_os_derivados(conn: &Connection) -> Resultado<usize> {
    let mut derivados: Vec<Derivado> = crate::dados::esquema::ALIMENTAM.iter().map(|a| a.2).collect();
    derivados.sort();
    derivados.dedup();
    let mut n = 0;
    for d in derivados {
        n += refazer_derivado_de_todas(conn, d)?;
    }
    Ok(n)
}

// Só nos testes (RC2-5): quantas vezes um derivado foi refeito para todas as
// linhas, nesta linha de execução (o teste e o que ele chama rodam nela).
#[cfg(test)]
thread_local! {
    pub(crate) static REFEITOS_DE_TODAS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Refaz o derivado de todas as linhas donas (R-1: na primeira abertura com a
/// 5.2, veja `registro::registrar_as_que_passaram_a_viajar`). Sem `_`, como
/// [`refazer_derivado`].
pub(super) fn refazer_derivado_de_todas(conn: &Connection, derivado: Derivado) -> Resultado<usize> {
    #[cfg(test)]
    REFEITOS_DE_TODAS.with(|c| c.set(c.get() + 1));
    match derivado {
        Derivado::IndiceDaPeca => crate::catalogo::codigos::refazer_todos_os_indices(conn),
    }
}

/// As linhas donas do derivado que uma alteração de `tabela` muda: a da linha
/// como está aqui (antes de aplicar) e a da que chegou.
pub(super) fn donos_do_derivado(
    conn: &Connection,
    tabela: &str,
    chave: &[String],
    valores_chave: &[Value],
    coluna: &str,
    dados: Option<&serde_json::Map<String, Value>>,
) -> Resultado<Vec<String>> {
    let onde = chave.iter().enumerate().map(|(i, c)| format!("\"{c}\" = ?{}", i + 1)).collect::<Vec<_>>().join(" AND ");
    let antes: Option<Option<String>> = conn
        .query_row(
            &format!("SELECT \"{coluna}\" FROM \"{tabela}\" WHERE {onde}"),
            params_from_iter(valores_chave.iter().map(para_sql)),
            |l| l.get(0),
        )
        .optional()?;
    let mut ids: Vec<String> = antes.flatten().into_iter().collect();
    if let Some(Value::String(id)) = dados.and_then(|d| d.get(coluna)) {
        if !ids.contains(id) {
            ids.push(id.clone());
        }
    }
    Ok(ids)
}

pub(super) fn marcar_resolvida(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE sync_pendencia SET estado = 'resolvida', resolvido_em = ?2, atualizado_em = ?2
          WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND estado = 'pendente'",
        params![id, tempo::agora()],
    )?;
    Ok(())
}

/// O lote foi desfeito (uma regra do banco recusou a alteração `indice`).
/// Numa transação nova: o lote inteiro vai para as pendências (a que falhou
/// com o erro; as outras como suspensas junto) e a numeração avança, para a
/// troca seguir com os lotes seguintes. Nada do lote entra nas tabelas.
/// 010 (T024a): `erro` é o detalhe (só vai ao registro); `tela` é a frase gravada na pendência e no caixa.
pub(super) fn suspender_lote(
    conn: &mut Connection,
    lista: &[Alteracao],
    origem: &str,
    indice: usize,
    erro: &str,
    tela: &str,
    cursor: Option<&AvancoCursor>,
) -> Resultado<Aplicacao> {
    crate::registro::anotar(&format!("troca de dados: lote de {} alterações suspenso: {erro}", lista.len()));
    let tx = conn.transaction()?;
    let beta = crate::troca::protocolo4::guardado::tem_linha_raiz(&tx)?;
    let mut pendentes = 0;
    for (i, a) in lista.iter().enumerate() {
        if a.tabela == "config" && !config_da_loja(&a.chave) {
            continue;
        }
        if beta && a.tabela == "config" && config_descartada_na_beta(&a.chave) {
            continue;
        }
        if ja_vista(&tx, &a.id)? || ja_pendente(&tx, &a.id)? {
            continue;
        }
        // Etapa B da 0.9.20: a parte de uma mudança inteira espera as outras (as que já se completaram vêm logo abaixo).
        if a.marca.do_grupo() && a.operacao_id.is_some() {
            grupo::esperar_do_lote_suspenso(&tx, origem, a)?;
            continue;
        }
        if i == indice {
            guardar_pendencia(&tx, origem, a, "erro_aplicacao", tela)?;
            tx.execute(
                "UPDATE sync_pendencia SET ultimo_erro = ?2 WHERE lado = 'recebida' AND alteracao_id = ?1",
                params![a.id, tela],
            )?;
        } else {
            guardar_pendencia(
                &tx,
                origem,
                a,
                "dependencia_suspensa",
                "suspensa junto com o lote em que outra alteração falhou",
            )?;
        }
        pendentes += 1;
    }
    let culpada = lista.get(indice).filter(|a| a.marca.do_grupo());
    let mut a_guardar = Vec::new();
    pendentes += grupo::suspender_as_do_lote(&tx, lista, culpada, tela, &mut a_guardar)?;
    let avancou = avancar_cursor(&tx, cursor)?;
    if !origem.is_empty() {
        tx.execute(
            "UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1",
            // 010 (T024a, E-99 M-3): curta, com a frase (o "não pôde ser aplicada" fica: `testes_0915.rs`).
            params![origem, format!("{TEXTO_LOTE_COMECO} {tela}")],
        )?;
    }
    tx.commit()?;
    terminar_de_guardar_as(conn, &a_guardar);
    Ok(Aplicacao { pendentes, avancou, suspenso: true, ..Aplicacao::default() })
}

/// Tenta de novo, a partir da cópia guardada, as pendências recebidas (na
/// ordem em que chegaram). Se o banco recusar um dado, a transação volta
/// inteira. Repete sem a operação recusada, mantendo suas dependências
/// suspensas. Uma falha geral continua interrompendo a reaplicação.
/// Devolve quantas foram aplicadas.
///
/// 0.9.20 (etapa B): uma mudança de preços inteira é uma só na lista (a
/// primeira parte dela representa todas; veja `grupo`), e a que não pode
/// entrar não segura as outras. As que chegaram em outra estrutura do banco
/// não são aplicadas da cópia guardada (veja [`receber_de_novo`]).
pub fn reaplicar_pendencias(conn: &mut Connection) -> Resultado<usize> {
    let mut resolvidas = 0;
    let mut bloqueadas = Pendentes::default();
    let mut recusadas = std::collections::HashSet::new();
    loop {
        let (n, grandes) = reaplicar_uma_vez(conn, &mut bloqueadas, &mut recusadas)?;
        resolvidas += n;
        // A mudança grande entra depois das outras: as que dependiam dela têm de ser tentadas de novo.
        if grandes == 0 {
            return Ok(resolvidas);
        }
    }
}

/// Uma operação, suas outras versões e seus descendentes podem ter chegado
/// em qualquer ordem. Segue cada ligação uma vez antes de repetir o lote.
fn separar_dependentes(
    conn: &Connection,
    lista: &[Alteracao],
    bloqueadas: &mut Pendentes,
    recusadas: &mut std::collections::HashSet<String>,
) -> Resultado<()> {
    let mut ligacoes_por_tabela = HashMap::new();
    let mut dependentes: HashMap<(String, String), Vec<usize>> = HashMap::new();
    let mut partes = conn.prepare(
        "SELECT tabela, chave, dados FROM sync_pendencia
          WHERE lado = 'recebida' AND operacao_id = ?1 AND grupo_total > 0
            AND estado IN ('pendente', 'esperando') AND esquema = ?2 AND alteracao_id <> ?3",
    )?;
    for (i, a) in lista.iter().enumerate() {
        if let Some(op) = a.operacao_id.as_ref().filter(|o| !o.is_empty()) {
            dependentes.entry((String::new(), op.clone())).or_default().push(i);
        }
        // Só uma linha representa o grupo na fila. As demais podem tanto
        // depender de outra operação quanto ter dependentes próprios.
        let mut indexar = |tabela: &str, chave: &str, dados: Option<&str>| -> Resultado<()> {
            dependentes.entry((tabela.to_owned(), chave.to_owned())).or_default().push(i);
            if !TABELAS.contains(&tabela) {
                return Ok(());
            }
            let Some(d) = dados.and_then(|s| serde_json::from_str::<serde_json::Map<String, Value>>(s).ok()) else {
                return Ok(());
            };
            if !ligacoes_por_tabela.contains_key(tabela) {
                let mut lig = ligacoes(conn, tabela)?;
                // A ordem também conserva o nome avulso. A referência opcional
                // ao cadastro não é uma chave estrangeira no banco.
                if tabela == "ordem_servico" {
                    lig.push(("pessoa".into(), vec!["cliente_id".into()]));
                }
                ligacoes_por_tabela.insert(tabela.to_owned(), lig);
            }
            for (pai, cols) in &ligacoes_por_tabela[tabela] {
                let valores: Option<Vec<_>> = cols.iter().map(|c| d.get(c).filter(|v| !v.is_null())).collect();
                if let Some(v) = valores {
                    dependentes.entry((pai.clone(), json!(v).to_string())).or_default().push(i);
                }
            }
            Ok(())
        };
        indexar(&a.tabela, &a.chave, a.dados.as_deref())?;
        if let Some(op) = a.operacao_id.as_deref().filter(|op| !op.is_empty() && a.marca.do_grupo()) {
            let mut linhas = partes.query(params![op, estrutura::versao_da_estrutura() as i64, a.id])?;
            while let Some(l) = linhas.next()? {
                indexar(&l.get::<_, String>(0)?, &l.get::<_, String>(1)?, l.get::<_, Option<String>>(2)?.as_deref())?;
            }
        }
    }
    let mut fila: Vec<_> = bloqueadas.registros.iter().cloned().collect();
    fila.extend(bloqueadas.operacoes.iter().map(|op| (String::new(), op.clone())));
    while let Some(chave) = fila.pop() {
        for i in dependentes.remove(&chave).into_iter().flatten() {
            let a = &lista[i];
            if !recusadas.insert(a.id.clone()) {
                continue;
            }
            fila.push((a.tabela.clone(), a.chave.clone()));
            if let Some(op) = a.operacao_id.as_ref().filter(|o| !o.is_empty()) {
                fila.push((String::new(), op.clone()));
                if a.marca.do_grupo() {
                    bloqueadas.juntar_operacao(conn, op)?;
                    fila.extend(bloqueadas.registros.iter().cloned());
                }
            }
            bloqueadas.juntar(a);
        }
    }
    Ok(())
}

/// Quantas pendências deixaram de ser, e quantas eram mudanças grandes de preços.
fn reaplicar_uma_vez(
    conn: &mut Connection,
    bloqueadas: &mut Pendentes,
    recusadas: &mut std::collections::HashSet<String>,
) -> Resultado<(usize, usize)> {
    let mut alteracoes: Vec<Alteracao> = {
        let mut c = conn.prepare(&format!(
            "SELECT alteracao_id, {COPIA_GUARDADA}
               FROM (SELECT *, ROW_NUMBER() OVER (PARTITION BY CASE WHEN grupo_total > 0 AND operacao_id <> ''
                                                                    THEN operacao_id ELSE alteracao_id END
                                                  ORDER BY criado_em, seq) AS n
                       FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente' AND esquema = ?1)
              WHERE n = 1 ORDER BY criado_em, seq"
        ))?;
        let l = c.query_map([estrutura::versao_da_estrutura() as i64], |l| ler_guardada(l).map(|g| g.1))?;
        l.collect::<Result<_, _>>()?
    };
    alteracoes.retain(|a| !recusadas.contains(&a.id));
    if alteracoes.is_empty() {
        return Ok((0, 0));
    }
    let contar = |conn: &Connection| {
        conn.query_row(
            &format!("SELECT {UMA_POR_MUDANCA} FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'"),
            [],
            |l| l.get::<_, i64>(0),
        )
    };
    let antes = contar(conn)?;
    while !alteracoes.is_empty() {
        let mut falhas = Vec::new();
        let r = sem_chaves_estrangeiras(conn, |conn| {
            Ok(aplicar_com_pendencias(conn, &alteracoes, "", None, Modo::Reaplicar, bloqueadas.clone(), &mut falhas))
        })?;
        match r {
            Ok(feito) => return Ok(((antes - contar(conn)?).max(0) as usize, feito.grandes)),
            Err(Falha::Outra(e)) => return Err(e),
            Err(Falha::Lote { indice, erro, tela }) => falhas.push((indice, erro, tela)),
        };
        let tx = conn.transaction()?;
        for (indice, erro, tela) in falhas {
            let a = alteracoes.get(indice).ok_or_else(|| Erro::Interno(erro.clone()))?;
            crate::registro::anotar_limitado(
                &format!("pendencia:{}", a.id),
                &format!("troca de dados: pendência {} ainda recusada: {erro}", a.id),
            );
            // Só a linha recusada recebe a falha. As outras partes da operação
            // ficam intactas e não podem reaparecer em uma passada de preços.
            tx.execute(
                "UPDATE sync_pendencia SET ultimo_erro=?2, tentativas=tentativas+1, atualizado_em=?3
              WHERE lado='recebida' AND estado='pendente' AND alteracao_id=?1 AND esquema=?4",
                params![a.id, tela, tempo::agora(), estrutura::versao_da_estrutura() as i64],
            )?;
            bloqueadas.juntar(a);
        }
        separar_dependentes(&tx, &alteracoes, bloqueadas, recusadas)?;
        tx.commit()?;
        alteracoes.retain(|linha| !recusadas.contains(&linha.id));
    }
    Ok((0, 0))
}

/// Depois de juntar os dados dos caixas, confere o que nenhuma alteração
/// sozinha mostra:
/// - o mesmo orçamento virou venda em dois caixas sem rede (F-12): fica
///   anotado para o gerente cancelar a que sobrou;
/// - a mesma nota (chave da NF-e) entrou em mais de um caixa sem rede (G05,
///   passo 5.4): fica anotado para o gerente, do mesmo jeito;
/// - (010, T018) a loja sem gerente já não promove ninguém (o C-06 saiu): o
///   aviso `p4.loja_sem_gerente` mostra.
pub fn verificar_depois(conn: &Connection) -> Resultado<()> {
    let situacao = |conn: &Connection| -> Resultado<(i64, String)> {
        Ok(conn.query_row(
            "SELECT COALESCE(MAX(id), 0), COALESCE(group_concat(CASE WHEN resolvido_em IS NULL AND tipo <> 'registro' THEN perdeu END), '')
               FROM sync_conflito",
            [],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )?)
    };
    let antes = situacao(conn)?;
    let repetidos: Vec<(String, String)> = {
        let mut c = conn.prepare(
            "SELECT orcamento_id, group_concat(id, ',') FROM
               (SELECT orcamento_id, id FROM venda
                 WHERE tipo = 'venda' AND situacao = 'concluida' AND orcamento_id IS NOT NULL ORDER BY id)
              GROUP BY orcamento_id HAVING COUNT(*) > 1",
        )?;
        let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
        l.collect::<Result<_, _>>()?
    };
    for (orcamento, vendas) in repetidos {
        // Numa gravação só (N-F54-2): duas conferências ao mesmo tempo no
        // mesmo banco (o motor e uma troca pedida à mão) não anotam duas vezes.
        let primeira = vendas.split(',').next().unwrap_or_default().to_string();
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT 'venda', ?1, ?2, ?3, '', ?4, 'orcamento'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito WHERE tipo = 'orcamento' AND chave = ?1 AND perdeu = ?3)",
            params![orcamento, primeira, vendas, tempo::agora()],
        )?;
    }
    // 016 (B1): o mesmo carrinho concluído em dois caixas sem rede: avisa e preserva tudo.
    detectar_conclusoes_repetidas(conn, None)?;
    detectar_nota_repetida(conn)?;
    detectar_feitas_de_novo(conn)?;
    detectar_devolucao_de_novo(conn)?;
    // R-03: parcela recebida (ou conta paga) mais de uma vez e vale-troca usado
    // além do valor, por caixas sem rede. (Por último: também encerra os avisos, dela e da devolução feita de novo, do que
    // já foi corrigido.)
    detectar_pago_a_mais(conn)?;
    // 010 (T018; desenho A §9): o C-06 saiu. Ele punha o usuário mais antigo como gerente quando a loja ficava sem
    // gerente, o que criaria um gerente sem conta, num vaivém com o validador da `usuario`. No lugar, o aviso
    // `p4.loja_sem_gerente` (servico/avisos.rs). Os itens `gerente` já gravados em `sync_conflito` ficam (histórico);
    // nenhum novo é gravado.
    // O aviso anotado agora pode já ter sido entendido pelo gerente em outro caixa: quem entra na loja depois recebe a
    // decisão antes de ter o que decidir.
    if situacao(conn)? != antes {
        fechar_decididos(conn)?;
    }
    Ok(())
}

/// 016 (B1): o mesmo carrinho concluído em dois caixas sem rede: avisa e preserva tudo.
fn detectar_conclusoes_repetidas(conn: &Connection, lote: Option<&[String]>) -> Resultado<()> {
    let conclusoes: Vec<(String, String, bool)> = {
        let filtro = |col: &str| {
            if lote.is_none() {
                String::new()
            } else {
                format!(" AND {col} IN (SELECT {col} FROM trabalho_conclusao WHERE id IN (SELECT value FROM json_each(?1)))")
            }
        };
        let (por_trabalho, por_operacao) = (filtro("trabalho_id"), filtro("operacao_hex"));
        let sql = format!(
            "SELECT trabalho_id, group_concat(documento_id, ','), MIN(meta) FROM
               (SELECT trabalho_id, documento_id, MIN(comando = 'dre_meta_salvar') AS meta FROM trabalho_conclusao
                 WHERE documento_id <> '' AND trabalho_id <> '' {por_trabalho}
                 GROUP BY trabalho_id, documento_id ORDER BY trabalho_id, documento_id)
              GROUP BY trabalho_id HAVING COUNT(*) > 1
             UNION ALL
             -- A mesma operação (comando, chave e pessoa) com dois documentos, inclusive a antiga sem rascunho.
             SELECT CASE WHEN MAX(trabalho_id) = '' THEN operacao_hex ELSE MAX(trabalho_id) END,
                    group_concat(documento_id, ','), MIN(meta) FROM
               (SELECT operacao_hex, documento_id, MAX(trabalho_id) AS trabalho_id,
                       MIN(comando = 'dre_meta_salvar') AS meta FROM trabalho_conclusao
                 WHERE documento_id <> '' {por_operacao} GROUP BY operacao_hex, documento_id ORDER BY operacao_hex, documento_id)
              GROUP BY operacao_hex HAVING COUNT(*) > 1",
        );
        let mut c = conn.prepare(&sql)?;
        let ids = lote.map(serde_json::to_string).transpose()?;
        let l = c.query_map(rusqlite::params_from_iter(ids.iter()), |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
        l.collect::<Result<_, _>>()?
    };
    let avisos: Vec<(String, String)> = conn
        .prepare("SELECT chave, perdeu FROM sync_conflito WHERE tipo = 'trabalho_conclusao'")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (trabalho, documentos, meta) in &conclusoes {
        // Os mesmos ids de metas podem voltar em outro rascunho.
        let tabela = if *meta { "meta" } else { "venda" };
        let ids: Vec<&str> = documentos.split(',').collect();
        let grupos = conclusoes.iter().map(|(t, d, _)| (t, d)).chain(avisos.iter().map(|(t, d)| (t, d)));
        let coberto = grupos.filter(|(t, _)| !*meta || *t == trabalho).any(|(_, outros)| {
            let outros_ids: Vec<&str> = outros.split(',').collect();
            outros_ids.len() > ids.len() && ids.iter().all(|id| outros_ids.contains(id))
        });
        if coberto {
            continue;
        }
        let primeiro = documentos.split(',').next().unwrap_or_default();
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT ?5, ?1, ?2, ?3, '', ?4, 'trabalho_conclusao'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito
                                WHERE tipo = 'trabalho_conclusao' AND perdeu = ?3 AND (?5 <> 'meta' OR chave = ?1))",
            params![trabalho, primeiro, documentos, tempo::agora(), tabela],
        )?;
        for (chave, menor) in &avisos {
            if *meta && chave != trabalho {
                continue;
            }
            let anteriores: Vec<_> = menor.split(',').collect();
            if anteriores.len() < ids.len() && anteriores.iter().all(|id| ids.contains(id)) {
                conn.execute(
                    "UPDATE sync_conflito SET resolvido_em = ?1, resolucao = 'Reunido ao aviso mais completo.'
                      WHERE tipo = 'trabalho_conclusao' AND resolvido_em IS NULL AND perdeu = ?2 AND chave = ?3",
                    params![tempo::agora(), menor, chave],
                )?;
            }
        }
    }
    Ok(())
}

/// G05 (passo 5.4): a mesma nota (chave da NF-e) em mais de uma compra não
/// estornada. No mesmo caixa a segunda importação é recusada
/// (`compras::importar_xml`); em caixas sem rede as duas entram, porque a
/// 0003 tirou a unicidade do banco de propósito (para os caixas trabalharem
/// sem rede). Vira um item para o gerente, como o orçamento vendido duas
/// vezes (F-12): sem "usar a do outro caixa", e nada é estornado nem
/// descartado sozinho. O gerente corrige pela tela de Compras (estornar a
/// lançada que sobrou, descartar o rascunho), o que já fica no histórico. O
/// mesmo conjunto de compras não volta a ser anotado; um conjunto novo (uma
/// terceira compra com a mesma chave) vira um item novo.
pub(super) fn detectar_nota_repetida(conn: &Connection) -> Resultado<()> {
    let repetidas: Vec<(String, String)> = {
        let mut c = conn.prepare(
            "SELECT chave, group_concat(id, ',') FROM
               (SELECT chave, id FROM compra WHERE chave <> '' AND situacao <> 'estornada' ORDER BY id)
              GROUP BY chave HAVING COUNT(*) > 1",
        )?;
        let l = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
        l.collect::<Result<_, _>>()?
    };
    for (chave, compras) in repetidas {
        // Numa gravação só (N-F54-2): duas conferências ao mesmo tempo no
        // mesmo banco não anotam duas vezes.
        let primeira = compras.split(',').next().unwrap_or_default().to_string();
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT 'compra', ?1, ?2, ?3, '', ?4, 'nota'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito WHERE tipo = 'nota' AND chave = ?1 AND perdeu = ?3)",
            params![chave, primeira, compras, tempo::agora()],
        )?;
    }
    Ok(())
}

/// BUG-20261224-D2VP: o que só se faz uma vez com cada documento (lançar uma compra ou estorná-la, desfazer uma devolução,
/// cancelar uma venda), feito mais de uma vez por caixas sem rede (ou porque voltou o caixa cuja operação tinha parado no
/// meio, e outro já a tinha feito de novo). Cada vez mexeu no estoque e nas contas. Vira um item para o gerente, como a
/// nota repetida: nada é desfeito sozinho, e o mesmo conjunto de operações não volta a ser anotado.
fn detectar_feitas_de_novo(conn: &Connection) -> Resultado<()> {
    let comandos: Vec<&str> = FEITAS_DE_NOVO.iter().map(|f| f.0).collect();
    let repetidas: Vec<(String, String, String)> = conn
        .prepare_cached(&format!(
            "WITH reserva (id, comando, documento) AS MATERIALIZED (
                 SELECT id, comando, documento_id FROM trabalho_conclusao
                  WHERE id >= 'doc-' AND id < 'doc-~' AND comando IN (SELECT value FROM json_each(?1)))
             SELECT comando, documento, group_concat(op, ',') FROM (
                 SELECT DISTINCT r.comando, r.documento, a.operacao_id AS op
                   FROM reserva r CROSS JOIN alteracao a
                  WHERE (r.comando, r.documento) IN
                        (SELECT comando, documento FROM reserva GROUP BY comando, documento HAVING COUNT(*) > 1)
                    AND a.tabela = 'trabalho_conclusao' AND a.chave = json_array(r.id) AND {}
                  ORDER BY r.comando, r.documento, a.operacao_id)
              GROUP BY comando, documento HAVING COUNT(*) > 1",
            espera::ENTROU
        ))?
        .query_map([serde_json::to_string(&comandos)?], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (comando, documento, operacoes) in repetidas {
        let Some((_, tabela, tipo, _)) = FEITAS_DE_NOVO.iter().find(|f| f.0 == comando) else { continue };
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT ?1, ?2, '', ?3, '', ?4, ?5
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito WHERE tipo = ?5 AND chave = ?2 AND perdeu = ?3)",
            params![tabela, documento, operacoes, tempo::agora(), tipo],
        )?;
    }
    Ok(())
}

/// BUG-20261224-D2VP: a devolução que parou no meio, foi arquivada num computador e ali foi feita outra devolução da mesma
/// venda; depois o resto da primeira chegou, e as duas valem. Se as peças devolvidas passam das vendidas, o aviso é o
/// `devolvido_a_mais`; se não passam (a parcial feita de novo), só a devolução feita por cima diz que pode ser a mesma (o
/// Histórico dela leva as que estavam arquivadas ali, `devolucoes::anotar_por_cima`). Vira um item para o gerente em todos os
/// computadores, quando as duas chegam; nada é desfeito sozinho, e o mesmo par não volta a ser anotado.
///
/// O que cada computador mostra só depende do que aconteceu, e não de qual notícia chegou primeiro: se uma das duas já foi
/// desfeita, ou a venda já tem outro aviso, o item é anotado assim mesmo (o do par desfeito é logo dado por corrigido, em
/// [`detectar_pago_a_mais`]). Só o par que sozinho passa das vendidas fica com o `devolvido_a_mais`.
fn detectar_devolucao_de_novo(conn: &Connection) -> Resultado<()> {
    // Parte das linhas do Histórico (`devolucoes::anotar_por_cima`), que são raras, e não de todas as vendas: cada uma é
    // da mesma operação que a devolução feita por cima, e a entidade dela é a operação da que estava arquivada. (`CROSS
    // JOIN`: nessa ordem, cada passo é uma procura pelo índice. Sem ele, o SQLite começaria por todas as devoluções da
    // loja, e para cada uma voltaria a todas: a conferência, que roda no fim de toda troca de dados, ficaria mais lenta a
    // cada devolução, com o quadrado delas.)
    let pares: Vec<(String, String)> = conn
        .prepare_cached(
            "SELECT DISTINCT d.venda_id, x.id || ',' || d.id
               FROM auditoria au INDEXED BY auditoria_entidade
              CROSS JOIN alteracao a1 CROSS JOIN alteracao a2 CROSS JOIN devolucao d
              CROSS JOIN alteracao a3 CROSS JOIN devolucao x
              WHERE au.entidade = 'operacao' AND au.acao = 'venda.devolucao_por_cima'
                AND a1.tabela = 'auditoria' AND a1.chave = json_array(au.id)
                AND a2.operacao_id = a1.operacao_id AND a2.tabela = 'devolucao'
                AND d.id = json_extract(a2.chave, '$[0]')
                AND a3.operacao_id = au.entidade_id AND a3.tabela = 'devolucao'
                AND x.id = json_extract(a3.chave, '$[0]')
                AND x.venda_id = d.venda_id AND x.id <> d.id
                AND NOT EXISTS (SELECT 1 FROM sync_conflito k WHERE k.tipo = 'devolucao_de_novo'
                                   AND k.chave = d.venda_id AND k.perdeu = x.id || ',' || d.id)
                AND NOT EXISTS (SELECT 1 FROM venda_item i CROSS JOIN devolucao_item di
                                 WHERE i.venda_id = d.venda_id AND di.venda_item_id = i.id
                                   AND di.devolucao_id IN (x.id, d.id)
                                 GROUP BY i.id HAVING SUM(di.quantidade) > i.quantidade)",
        )?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (venda, par) in pares {
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT 'venda', ?1, '', ?2, '', ?3, 'devolucao_de_novo'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito
                                 WHERE tipo = 'devolucao_de_novo' AND chave = ?1 AND perdeu = ?2)",
            params![venda, par, tempo::agora()],
        )?;
    }
    Ok(())
}

/// R-03: o que só aparece depois de juntar os dados de caixas que ficaram sem
/// rede — cada um conferiu o saldo com o que sabia:
/// - parcela a receber recebida mais de uma vez (o pago passa do valor);
/// - conta a pagar paga mais de uma vez;
/// - vale-troca usado além do valor;
/// - a mesma peça devolvida mais vezes do que foi vendida (ou devolvida numa venda que outro caixa cancelou).
///
/// Vira um conflito para o gerente, com as operações envolvidas (nada é
/// apagado nem estornado sozinho: os pagamentos de cada caixa ficam). O
/// gerente corrige pela tela de cada coisa (estorno no Receber ou no Pagar,
/// cancelamento da venda), o que já fica no histórico; quando a conta deixa
/// de passar do valor, o conflito é dado por corrigido. O que ele deu por
/// entendido não volta enquanto as operações forem as mesmas.
pub(super) fn detectar_pago_a_mais(conn: &Connection) -> Resultado<()> {
    let agora = tempo::agora();
    for (tabela, tipo, achar, operacoes) in CONTAS_A_MAIS {
        let ids: Vec<String> = conn.prepare(achar)?.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
        for id in ids {
            // Numa gravação só (RC3-1, como a N-F54-2): duas conferências ao
            // mesmo tempo no mesmo banco não anotam a mesma conta duas vezes.
            let ops: String = conn.query_row(operacoes, [&id], |l| l.get::<_, Option<String>>(0))?.unwrap_or_default();
            // O item já aberto passa a falar das operações de agora: elas chegam uma a uma, em cada caixa numa ordem, e a
            // decisão do gerente num deles só fecha o item dos outros se ele fala das mesmas.
            conn.execute(
                "UPDATE sync_conflito SET perdeu = ?3
                  WHERE tipo = ?4 AND tabela = ?1 AND chave = ?2 AND resolvido_em IS NULL AND perdeu <> ?3",
                params![tabela, id, ops, tipo],
            )?;
            conn.execute(
                "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
                 SELECT ?1, ?2, '', ?3, '', ?4, ?5
                  WHERE NOT EXISTS (SELECT 1 FROM sync_conflito k
                                     WHERE tipo = ?5 AND tabela = ?1 AND chave = ?2
                                       AND (resolvido_em IS NULL
                                            OR (perdeu = ?3 AND EXISTS (
                                                    SELECT 1 FROM sync_resolucao r
                                                     WHERE r.perdeu = ?3 AND r.tabela = ?1 AND r.chave = ?2
                                                       AND r.escolha = 'manter' AND r.ficou IN ('', 'aviso:' || ?5)))))",
                params![tabela, id, ops, agora, tipo],
            )?;
        }
    }
    // Os que o gerente já corrigiu (a conta não passa mais do valor).
    let abertos: Vec<(i64, String, String, String, String)> = conn
        .prepare(&format!(
            "SELECT id, tipo, tabela, chave, perdeu FROM sync_conflito
              WHERE tipo IN ({TIPOS_A_MAIS}) AND resolvido_em IS NULL"
        ))?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?
        .collect::<Result<_, _>>()?;
    for (id, tipo, tabela, chave, perdeu) in abertos {
        if !ainda_a_mais(conn, &tipo, &tabela, &chave, &perdeu)? {
            conn.execute(
                "UPDATE sync_conflito SET resolvido_em = ?2, resolvido_por = NULL, resolucao = ?3 WHERE id = ?1",
                params![id, agora, texto_corrigido(&tipo)],
            )?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Passo 5.4, parte 1 (PEND-35): resumo por tabela, a conferência entre dois
// caixas em dia um com o outro.
// ---------------------------------------------------------------------------

/// Versão do cálculo do resumo: só se comparam resumos da mesma versão e das
/// mesmas classes ([`RECURSO_CLASSES`]); um caixa que não manda o resumo (de
/// versão anterior) simplesmente não compara (não troca menos dados).
pub const RESUMO_VERSAO: &str = "resumo-v1";

/// Linhas que cada banco cria sozinho ao nascer (pela estrutura, sem passar
/// pela troca), com o mesmo id em todos e a hora de cada computador: (tabela,
/// chave como no log). Só entram no resumo depois de viajar uma vez (alguém
/// mexeu nelas); antes, a diferença é só a hora em que cada banco nasceu.
pub(super) const NASCEM_EM_CADA_BANCO: &[(&str, &str)] = &[("conta_loja", "[\"caixa-geral\"]")];

/// Contagem e soma de verificação de cada tabela que viaja: as colunas que
/// viajam em JSON (na ordem da tabela; na `config`, só as da loja), SHA-256 de
/// cada linha e a soma dos 8 primeiros bytes, módulo 2^64 (não depende da
/// ordem; uma linha a mais, a menos ou diferente muda a soma).
///
/// Na tabela com chave natural, só as colunas da chave natural (RC2-1): o
/// mesmo dado pode estar gravado em cada caixa com o seu id, a sua hora e a
/// sua ordem (o mesmo GTIN gravado pelas notas de cada caixa; ao receber, a
/// linha daqui fica, veja `dados::esquema::CHAVES_NATURAIS`), e só a chave
/// natural é igual nos caixas em dia.
pub fn resumo_das_tabelas(conn: &Connection) -> Resultado<Value> {
    // BUG-20261130-RESB: numa loja da Beta, o que a chegada descarta de propósito (P8: a `config.loja_id`, a
    // `config.backup_publica`, os `caixa_retirado:` e a `usuario.backup_acesso`) é de cada computador e fica fora do
    // resumo; senão, dois computadores em dia "diferem" a cada comparação. Um erro ao ler a linha-raiz conta como Beta
    // (o mesmo do `tem_raiz_fixada`): no pior caso, o resumo deixa de comparar o que a Beta descarta.
    let beta = !matches!(crate::troca::protocolo4::guardado::tem_linha_raiz(conn), Ok(false));
    let mut tabelas = serde_json::Map::new();
    for tabela in TABELAS {
        let (todas, chave) = colunas(conn, tabela)?;
        let cols: Vec<String> = match crate::dados::esquema::chave_natural(tabela) {
            Some(natural) => natural.iter().map(|c| format!("\"{c}\"")).collect(),
            None => que_viajam(tabela, &todas)
                .into_iter()
                .filter(|c| !(beta && coluna_descartada_na_beta(tabela, c)))
                .map(|c| {
                    // A classificação de 30 dias é local e fica suspensa quando o relógio recua.
                    if *tabela == "trabalho" && c == "situacao" {
                        "CASE WHEN situacao='abandonado' THEN 'aberto' ELSE situacao END".into()
                    } else {
                        format!("\"{c}\"")
                    }
                })
                .collect(),
        };
        let chave_sql = chave.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let mut c = conn.prepare(&format!(
            "SELECT json_array({}), json_array({chave_sql}){} FROM \"{tabela}\" t WHERE 1=1{}",
            cols.join(", "),
            if *tabela == "config" { ", chave" } else { ", ''" },
            filtro_da_linha(tabela, "t")
        ))?;
        let mut linhas = c.query([])?;
        let (mut n, mut soma) = (0u64, 0u64);
        while let Some(l) = linhas.next()? {
            if *tabela == "config" {
                let c: String = l.get(2)?;
                if !chave_da_loja(&c) || (beta && chave_descartada_na_beta(&c)) {
                    continue;
                }
            }
            let k: String = l.get(1)?;
            if NASCEM_EM_CADA_BANCO.iter().any(|(t, ch)| t == tabela && *ch == k) {
                let viajou: bool = conn
                    .query_row(
                        "SELECT 1 FROM alteracao WHERE tabela = ?1 AND chave = ?2 LIMIT 1",
                        params![tabela, k],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false);
                if !viajou {
                    continue;
                }
            }
            let h = Sha256::digest(l.get::<_, String>(0)?.as_bytes());
            let mut oito = [0u8; 8];
            oito.copy_from_slice(&h[..8]);
            soma = soma.wrapping_add(u64::from_le_bytes(oito));
            n += 1;
        }
        tabelas.insert(tabela.to_string(), json!([n, format!("{soma:016x}")]));
    }
    Ok(Value::Object(tabelas))
}

/// O resumo deste caixa e onde ele está em relação ao `outro` caixa, lidos
/// juntos numa leitura (no modo WAL a leitura não segura a escrita: o balcão
/// grava enquanto isso): a numeração deste caixa, até onde ele já recebeu do
/// outro e quantas alterações recebidas estão guardadas sem aplicar.
pub(super) fn resumo_agora(conn: &Connection, outro: &str) -> Resultado<Value> {
    let dentro = !conn.is_autocommit();
    if !dentro {
        conn.execute_batch("BEGIN")?;
    }
    let r = (|| -> Resultado<Value> {
        let seq = seq_maxima(conn)?;
        let cursor: i64 = conn
            .query_row("SELECT cursor FROM sync_par WHERE dispositivo = ?1", [outro], |l| l.get(0))
            .optional()?
            .unwrap_or(0);
        let pendentes: i64 = conn.query_row(
            "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'",
            [],
            |l| l.get(0),
        )?;
        // Etapa B da 0.9.20: a mudança de preços que ainda chega aos poucos também é uma diferença conhecida.
        let pendentes = pendentes + espera::esperando(conn, None)?;
        // 010 (T022, P4; B-4 do parecer 77): o resumo do registro de contas e de caixas. O passo único muda a `usuario`
        // pelo registro, sem log; com registros diferentes, a `usuario` pode diferir sem nenhuma alteração perdida.
        let registro = crate::troca::protocolo4::hex(&crate::troca::protocolo4::guardado::resumo_do_registro(conn)?);
        Ok(json!({ "versao": RESUMO_VERSAO, "classes": RECURSO_CLASSES, "seqMaxima": seq, "cursorDoOutro": cursor,
                   "pendencias": pendentes, "registro": registro, "tabelas": resumo_das_tabelas(conn)? }))
    })();
    if !dentro {
        let _ = conn.execute_batch("COMMIT");
    }
    r
}

/// Dá para comparar os dois resumos? Mesma versão e mesmas classes, os dois
/// caixas em dia um com o outro (cada um já recebeu tudo o que o outro tinha
/// quando tirou o resumo) e nada guardado sem aplicar (uma pendência é uma
/// diferença conhecida, já mostrada ao gerente).
///
/// 010 (T022, P4): e o mesmo registro de contas e de caixas nos dois. Com registros diferentes, a `usuario` difere sem
/// defeito (o passo único a refaz pelo registro, sem log), e a viagem acerta o registro sozinha. Um caixa de versão
/// anterior não manda o campo: não compara (o lado seguro, sem conflito falso). Dois caixas com registros diferentes
/// para sempre deixam de ter os resumos conferidos.
pub(super) fn resumos_comparaveis(meu: &Value, dele: &Value) -> bool {
    meu["registro"].is_string()
        && meu["registro"] == dele["registro"]
        && meu["versao"] == dele["versao"]
        && meu["classes"] == dele["classes"]
        && meu["seqMaxima"].is_i64()
        && meu["cursorDoOutro"] == dele["seqMaxima"]
        && dele["cursorDoOutro"] == meu["seqMaxima"]
        && meu["pendencias"].as_i64() == Some(0)
        && dele["pendencias"].as_i64() == Some(0)
}

/// Compara o resumo deste caixa com o do `outro` (só quando dá: veja
/// [`resumos_comparaveis`]). Cada tabela diferente vira um item para o gerente
/// em Assistente de XML › Duplicatas › Diferenças entre caixas, uma vez para
/// cada diferença. Não decide nada: nenhum dado é mudado. Devolve quantas
/// tabelas diferem.
pub(super) fn comparar_resumos(conn: &Connection, outro: &str, meu: &Value, dele: &Value) -> Resultado<usize> {
    if !resumos_comparaveis(meu, dele) {
        return Ok(0);
    }
    let mut diferentes = 0;
    for tabela in TABELAS {
        let (aqui, la) = (&meu["tabelas"][*tabela], &dele["tabelas"][*tabela]);
        if la.is_null() || aqui == la {
            continue;
        }
        diferentes += 1;
        let marca = format!(
            "{}|{}|{}|{}",
            aqui[0].as_u64().unwrap_or(0),
            aqui[1].as_str().unwrap_or(""),
            la[0].as_u64().unwrap_or(0),
            la[1].as_str().unwrap_or("")
        );
        // Numa gravação só: este caixa pode comparar com o mesmo outro como
        // quem pede e como quem responde ao mesmo tempo.
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT ?1, ?2, '', ?3, ?2, ?4, 'resumo'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito
                                 WHERE tipo = 'resumo' AND tabela = ?1 AND chave = ?2 AND perdeu = ?3)",
            params![tabela, outro, marca, tempo::agora()],
        )?;
    }
    Ok(diferentes)
}

/// Uma cópia por versão perdedora. A cópia e sua primeira alteração têm o mesmo ID em todos os caixas,
/// mesmo quando a troca só chega depois que a versão perdedora já foi compactada.
fn preservar_versao_do_autor(conn: &Connection, chave: &str, versao: &Versao) -> Resultado<()> {
    let Some(dados) = versao.dados.as_deref() else { return Ok(()) };
    let valor: Value = serde_json::from_str(dados).map_err(Erro::from)?;
    let Some(m) = valor.as_object() else { return Ok(()) };
    let origem: Vec<String> = serde_json::from_str(chave).map_err(Erro::from)?;
    let Some(id_origem) = origem.first() else { return Ok(()) };
    let campo = |nome: &str| m.get(nome).and_then(Value::as_str).unwrap_or("").to_string();
    let mut estado: Value = serde_json::from_str(&campo("estado_json")).map_err(Erro::from)?;
    let Some(retrato) = estado.as_object_mut() else { return Ok(()) };
    let primeira_origem = retrato
        .get("origemTrabalhoId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())
        .unwrap_or(id_origem)
        .to_string();
    retrato.insert("origemTrabalhoId".into(), Value::String(primeira_origem));
    let estado_json = serde_json::to_string(&estado).map_err(Erro::from)?;
    let resumo = Sha256::digest(estado_json.as_bytes()).iter().map(|b| format!("{b:02x}")).collect::<String>();
    let tipo = campo("tipo");
    let id_da_copia = format!("versao:{id_origem}:{}", versao.id);
    let inseriu = conn.execute(
        "INSERT OR IGNORE INTO trabalho
         (id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
          estado_json, resumo_sha256, percurso_json, base_atualizado_em, chave_operacao,
          situacao, conflito_origem, criado_em, atualizado_em, atualizado_ms,
          guardado_aqui_ms, anotado, pela_troca, exige_conferencia)
         SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                'aberto', 0, ?13, ?14, ?15, 0, 1, 1, ?16
          WHERE NOT EXISTS (SELECT 1 FROM alteracao WHERE tabela='trabalho' AND chave=json_array(?1))",
        params![
            id_da_copia,
            campo("usuario_id"),
            campo("dispositivo_origem"),
            tipo,
            campo("alvo_id"),
            format!("Outra versão · {}", campo("titulo")),
            m.get("formato_versao").and_then(Value::as_i64).unwrap_or(1),
            estado_json,
            resumo,
            campo("percurso_json"),
            campo("base_atualizado_em"),
            campo("chave_operacao"),
            campo("criado_em"),
            campo("atualizado_em"),
            m.get("atualizado_ms").and_then(Value::as_i64).unwrap_or(0),
            if campo("tipo") == "venda" { 1 } else { m.get("exige_conferencia").and_then(Value::as_i64).unwrap_or(0) }
        ],
    )?;
    if inseriu != 0 {
        // Os gatilhos estão suspensos durante a troca. Publicar só a nova cópia, sem repetir a edição original.
        let (todas, chave) = colunas(conn, "trabalho")?;
        let (k, d) = expressoes("trabalho", &que_viajam("trabalho", &todas), &chave, "t");
        conn.execute(
            &format!(
                "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, ordem)
                 SELECT t.id, 'trabalho', {k}, 'gravar', {d}, ?2, t.atualizado_em, 1
                   FROM trabalho t WHERE t.id=?1{}",
                filtro_da_linha("trabalho", "t")
            ),
            params![id_da_copia, versao.dispositivo],
        )?;
    }
    // 024 T005: o motivo do descarte escrito neste computador vai junto: se o original sair, é a cópia que sobra.
    conn.execute(
        "INSERT OR IGNORE INTO trabalho_motivo (trabalho_id, usuario_id, motivo, atualizado_em)
         SELECT ?1, usuario_id, motivo, atualizado_em FROM trabalho_motivo WHERE trabalho_id = ?2
            AND EXISTS (SELECT 1 FROM trabalho WHERE id=?1)",
        [&id_da_copia, id_origem],
    )?;
    Ok(())
}
