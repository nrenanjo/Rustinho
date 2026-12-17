//! O motor de aplicação: pendências, ligações, `aplicar_dentro`, reaplicar e verificar.
//!
//! Parte do `troca::sync` (passo 5.1: o texto veio do sync.rs sem mudança,
//! fora a visibilidade `pub(super)`, que tem o mesmo alcance de antes).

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
#[derive(Default)]
pub(super) struct Pendentes {
    pub(super) registros: std::collections::HashSet<(String, String)>,
    pub(super) operacoes: std::collections::HashSet<String>,
}

impl Pendentes {
    pub(super) fn carregar(conn: &Connection) -> Resultado<Pendentes> {
        let mut p = Pendentes::default();
        let mut c = conn.prepare(
            "SELECT tabela, chave, operacao_id FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'",
        )?;
        for l in
            c.query_map([], |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, Option<String>>(2)?)))?
        {
            let (t, k, o) = l?;
            p.registros.insert((t, k));
            if let Some(o) = o {
                p.operacoes.insert(o);
            }
        }
        Ok(p)
    }

    pub(super) fn juntar(&mut self, a: &Alteracao) {
        self.registros.insert((a.tabela.clone(), a.chave.clone()));
        if let Some(o) = &a.operacao_id {
            self.operacoes.insert(o.clone());
        }
    }

    pub(super) fn vazio(&self) -> bool {
        self.registros.is_empty() && self.operacoes.is_empty()
    }
}

/// Ligações (chaves estrangeiras) de uma tabela: (tabela pai, colunas daqui
/// na ordem da chave do pai).
pub(super) type Ligacoes = Vec<(String, Vec<String>)>;

pub(super) fn ligacoes(conn: &Connection, tabela: &str) -> Resultado<Ligacoes> {
    let mut c = conn.prepare(&format!("PRAGMA foreign_key_list(\"{tabela}\")"))?;
    let linhas: Vec<(i64, i64, String, String)> =
        c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut por_id: std::collections::BTreeMap<i64, (String, Vec<(i64, String)>)> = Default::default();
    for (id, seq, pai, de) in linhas {
        por_id.entry(id).or_insert_with(|| (pai, Vec::new())).1.push((seq, de));
    }
    Ok(por_id
        .into_values()
        .map(|(pai, mut cols)| {
            cols.sort();
            (pai, cols.into_iter().map(|c| c.1).collect())
        })
        .collect())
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
    if p.registros.contains(&(a.tabela.clone(), a.chave.clone())) {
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
                if p.registros.contains(&(pai.clone(), chave)) {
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

/// O que o caixa de estrutura `esquema` não consegue gravar (matriz de
/// compatibilidade por versão). `None` = pode mandar.
pub fn incompatibilidade(esquema: i64, a: &Alteracao) -> Option<String> {
    if esquema < 42 && a.tabela == "trabalho_linhagem" {
        return Some("Atualize o Rustinho neste caixa para receber os rascunhos.".into());
    }
    if a.compactada {
        // Versão velha sem dados: só entra na cadeia de versões, nunca é aplicada.
        return None;
    }
    if !TABELAS.contains(&a.tabela.as_str()) {
        return Some(format!("a tabela {} não existe na versão dele", a.tabela));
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
                                     base, ordem, historia, compactada, operacao_id, motivo, detalhe, estado, criado_em, atualizado_em)
         VALUES ('recebida', '', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, 'pendente', ?17, ?17)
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
            agora
        ],
    )?;
    Ok(())
}

pub(super) fn ja_pendente(conn: &Connection, id: &str) -> Resultado<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM sync_pendencia WHERE lado = 'recebida' AND alteracao_id = ?1 AND estado IN ('pendente', 'arquivada_manual')",
            [id],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false))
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

pub(super) fn aplicar_dentro(
    conn: &mut Connection,
    lista: &[Alteracao],
    origem: &str,
    cursor: Option<&AvancoCursor>,
    modo: Modo,
) -> Result<Aplicacao, Falha> {
    // 010 (T018; desenho A §8.2, B-20): o estado das contas para o gancho da `usuario` vem da memória (presa ao resumo
    // do registro), obtido ANTES da transação do lote: nada que segura as vendas espera por uma conferência de
    // assinaturas.
    let contas = crate::troca::protocolo4::acao::estado_e_resumo(conn)?;
    #[cfg(test)]
    ganchos_de_teste::rodar(&ganchos_de_teste::ANTES_DO_LOTE, conn);
    let tx = conn.transaction()?;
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
    let mut novas = 0;
    let mut pendentes_agora = 0;
    let mut colunas_cache: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();
    let mut ligacoes_cache: HashMap<String, Ligacoes> = HashMap::new();
    // No lote novo, o que já está pendente; ao reaplicar, começa vazio (as
    // próprias pendências estão sendo tentadas, na ordem em que chegaram).
    let mut pend = if modo == Modo::Normal { Pendentes::carregar(&tx)? } else { Pendentes::default() };
    let mut gravados_no_lote: std::collections::HashSet<(String, String)> = Default::default();
    // Os derivados que as alterações aplicadas mudam (passo 5.2): refeitos
    // aqui, antes do COMMIT, a partir do que ficou gravado.
    let mut refazer: std::collections::BTreeSet<(Derivado, String)> = Default::default();
    let mut recebidas = Vec::<String>::new();
    let mut tabelas_tocadas: std::collections::BTreeSet<String> = Default::default();
    let ja_guardadas: i64 = tx.query_row(
        "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente' AND origem = ?1",
        [origem],
        |l| l.get(0),
    )?;
    let mut guardar = |tx: &Connection, a: &Alteracao, motivo: &str, detalhe: &str| -> Result<(), Falha> {
        if modo == Modo::Normal && ja_guardadas + pendentes_agora as i64 >= PENDENCIAS_MAXIMAS {
            return Err(Falha::Outra(Erro::validacao(format!(
                "Há {PENDENCIAS_MAXIMAS} alterações deste caixa guardadas sem conseguir aplicar. A troca com ele parou até \
                 o gerente olhar as pendências em Configurações › Caixas da loja."
            ))));
        }
        guardar_pendencia(tx, origem, a, motivo, detalhe)?;
        pendentes_agora += 1;
        Ok(())
    };
    for (indice, a) in lista.iter().enumerate() {
        if !TABELAS.contains(&a.tabela.as_str()) {
            guardar(
                &tx,
                a,
                "incompativel_esquema",
                &format!("a tabela {} não existe nesta versão do Rustinho", a.tabela),
            )?;
            pend.juntar(a);
            continue;
        }
        // D-16: da tabela de configurações só chegam as da loja (as mesmas
        // que os gatilhos mandam); as deste computador nunca vêm da rede.
        // Descarte de propósito: não vira pendência.
        // 010 (T008, P5): na reaplicação, a pendência do que é descartado sai da fila (resolvida): senão ficaria
        // pendente para sempre (achado pelo teste `t008_reaplicar_o_que_a_beta_descarta`).
        if a.tabela == "config" && !config_da_loja(&a.chave) {
            if modo == Modo::Reaplicar {
                marcar_resolvida(&tx, &a.id)?;
            }
            continue;
        }
        if beta && a.tabela == "config" && config_descartada_na_beta(&a.chave) {
            if modo == Modo::Reaplicar {
                marcar_resolvida(&tx, &a.id)?;
            }
            continue;
        }
        // 010 (T018; desenho A §8.1 e §8.2): o gancho da `usuario`, antes de "já vista" e também na reaplicação, antes
        // do log: `gerente` e `ativo` corrigidos pelo estado das contas (o log já os guarda corrigidos, para não
        // repassar o forjado); na linha com conta a tabela recebe o marcador, e o `senha_hash` vai ao log como chegou
        // (M-3). O `apagar` de uma linha com conta é descartado (na reaplicação, a pendência sai resolvida).
        let corrigida;
        let mut marcador_na_tabela = false;
        let a = match &contas {
            Some((estado, _)) if a.tabela == "usuario" => match gancho_da_usuario(estado, a) {
                GanchoDaUsuario::Igual => a,
                GanchoDaUsuario::Descartar => {
                    if modo == Modo::Reaplicar {
                        marcar_resolvida(&tx, &a.id)?;
                    }
                    continue;
                }
                GanchoDaUsuario::Corrigida { alteracao, marcador } => {
                    marcador_na_tabela = marcador;
                    match alteracao {
                        Some(c) => {
                            corrigida = c;
                            &corrigida
                        }
                        None => a,
                    }
                }
            },
            _ => a,
        };
        // Já vista (reenvio, a própria alteração voltando, backup restaurado
        // em outro caixa): nada a fazer, nem aviso. Pelo id, não pela data
        // (o log guarda o id de toda versão, mesmo compactada). Uma alteração
        // deste caixa que ele não tem mais (perdeu ao restaurar um backup)
        // volta dos outros e é aplicada.
        let ja: bool =
            tx.query_row("SELECT 1 FROM alteracao WHERE id = ?1", [&a.id], |_| Ok(true)).optional()?.unwrap_or(false);
        if ja {
            if modo == Modo::Reaplicar {
                marcar_resolvida(&tx, &a.id)?;
            }
            continue;
        }
        // Já guardada como pendência (o mesmo lote chegando de novo).
        if modo == Modo::Normal && ja_pendente(&tx, &a.id)? {
            continue;
        }
        if let Some(m) = &a.incompativel {
            guardar(&tx, a, "incompativel_esquema", m)?;
            pend.juntar(a);
            continue;
        }
        if !colunas_cache.iter().any(|c| c.0 == a.tabela) {
            let (todas, chave) = colunas(&tx, &a.tabela)?;
            colunas_cache.push((a.tabela.clone(), todas, chave));
        }
        let Some((_, todas, chave)) = colunas_cache.iter().find(|c| c.0 == a.tabela) else { continue };
        if let Some(m) = invalida(a, chave) {
            guardar(&tx, a, "invalida", &m)?;
            pend.juntar(a);
            continue;
        }
        let dados: Option<serde_json::Map<String, Value>> = if a.operacao == "gravar" && !a.compactada {
            match a.dados.as_deref().map(serde_json::from_str::<Value>) {
                Some(Ok(Value::Object(m))) => Some(m),
                _ => None,
            }
        } else {
            None
        };
        if !ligacoes_cache.contains_key(&a.tabela) {
            let l = ligacoes(&tx, &a.tabela)?;
            ligacoes_cache.insert(a.tabela.clone(), l);
        }
        if let Some(m) = depende_de_pendente(&pend, a, dados.as_ref(), &ligacoes_cache[&a.tabela]) {
            guardar(&tx, a, "dependencia_suspensa", &m)?;
            pend.juntar(a);
            continue;
        }
        // A versão que vale agora deste registro, neste caixa (a compactada só entra para a cadeia).
        let ultima = if a.compactada { None } else { versao_atual(&tx, &a.tabela, &a.chave)? };
        // Revisão 12, §4: o retrato ilegível (o recebido ou o deste caixa) não entra no log nem desfaz o lote. Fica
        // guardado como pendência para conferência; o cursor avança e o resto do lote segue.
        if a.tabela == "trabalho" && !a.compactada {
            let retrato_valido = |texto: &str| -> bool {
                serde_json::from_str::<Value>(texto)
                    .ok()
                    .and_then(|linha| linha["estado_json"].as_str().and_then(|s| serde_json::from_str::<Value>(s).ok()))
                    .is_some_and(|estado| estado.is_object())
            };
            let recebido_ruim = a.operacao == "gravar" && !a.dados.as_deref().is_some_and(retrato_valido);
            let local_ruim =
                ultima.as_ref().and_then(|v| v.dados.as_deref()).is_some_and(|texto| !retrato_valido(texto));
            if recebido_ruim || local_ruim {
                let motivo = if recebido_ruim {
                    "Não foi possível ler o rascunho recebido. Ele ficou guardado para conferência."
                } else {
                    "Não foi possível conferir o rascunho deste computador. A outra versão ficou guardada."
                };
                guardar(&tx, a, "invalida", motivo)?;
                pend.juntar(a);
                continue;
            }
        }
        if modo == Modo::Reaplicar {
            marcar_resolvida(&tx, &a.id)?;
        }
        tabelas_tocadas.insert(a.tabela.clone());
        if a.tabela == "trabalho" {
            tx.execute(
                "UPDATE trabalho SET editado_fora=1
                WHERE id=json_extract(?1,'$[0]') AND editado_fora=0
                  AND ?2<>coalesce((SELECT valor FROM config WHERE chave='dispositivo_id'),'')",
                params![a.chave, a.dispositivo],
            )?;
        }
        if a.operacao == "gravar" && !a.compactada {
            gravados_no_lote.insert((a.tabela.clone(), a.chave.clone()));
        }
        // Versão velha sem dados (o outro caixa compactou): entra só para a
        // cadeia de versões. Já perdeu lá para outra, que também vem.
        if a.compactada {
            tx.execute(
                "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, historia, compactada, operacao_id)
                 VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7, ?8, NULL, 1, ?9)",
                params![a.id, a.tabela, a.chave, a.operacao, a.dispositivo, a.quando, a.base, a.ordem, a.operacao_id],
            )?;
            novas += 1;
            continue;
        }
        // A versão atual já foi lida antes da conferência e da entrada no log.
        tx.execute(
            "INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, historia, operacao_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![a.id, a.tabela, a.chave, a.operacao, a.dados, a.dispositivo, a.quando, a.base, a.ordem, a.historia, a.operacao_id],
        )?;
        novas += 1;
        let chegou = Versao {
            id: a.id.clone(),
            dispositivo: a.dispositivo.clone(),
            base: a.base.clone(),
            dados: a.dados.clone(),
            ordem: a.ordem,
            historia: a.historia.clone(),
        };
        if let Some(u) = &ultima {
            let ganhou = chegou.vale_mais_que(u);
            // Feitas sem uma ver a outra, ou sem como saber: fica anotado para
            // o gerente, com as duas guardadas. Uma feita depois da outra
            // (mesmo com o relógio atrasado) não é conflito.
            let r = relacao(&tx, &chegou, u)?;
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
                    preservar_versao_do_autor(&tx, &a.chave, guardar)?;
                }
            }
            if matches!(r, Relacao::Concorrente | Relacao::Incerta) && a.tabela != "auditoria" && a.tabela != "trabalho"
            {
                let (ficou, perdeu) = if ganhou { (&chegou, u) } else { (u, &chegou) };
                if !diferencas(ficou.dados.as_deref(), perdeu.dados.as_deref()).is_empty() {
                    anotar_conflito(&tx, &a.tabela, &a.chave, ficou, perdeu, r)?;
                }
            }
            if !ganhou {
                continue;
            }
        }
        let valores_chave: Vec<Value> = serde_json::from_str(&a.chave).map_err(Erro::from)?;
        if let Some((coluna, derivado)) = crate::dados::esquema::alimenta(&a.tabela) {
            for id in donos_do_derivado(&tx, &a.tabela, chave, &valores_chave, coluna, dados.as_ref())? {
                refazer.insert((derivado, id));
            }
        }
        let falha = |e: rusqlite::Error| -> Falha {
            if erro_dos_dados(&e) {
                Falha::Lote { indice, erro: e.to_string(), tela: frase_do_lote(&e) }
            } else {
                Falha::Outra(e.into())
            }
        };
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
            continue;
        }
        let Some(mut dados) = dados else { continue };
        // 010 (T018; §8.2): só a tabela recebe o marcador (o log ficou com o que chegou).
        if marcador_na_tabela {
            dados.insert("senha_hash".to_string(), Value::String(crate::usuarios::MARCADOR_DE_GERENTE.to_string()));
        }
        // Só as colunas que existem aqui (um caixa com versão mais nova pode ter
        // mais) e que viajam: a derivada e a local que vierem (de um log de
        // antes da 5.2) são ignoradas; a derivada é refeita aqui.
        let cols: Vec<&String> = todas
            .iter()
            .filter(|c| dados.contains_key(c.as_str()) && crate::dados::esquema::coluna_viaja(&a.tabela, c))
            .filter(|c| !(beta && coluna_descartada_na_beta(&a.tabela, c)))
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
            if crate::dados::esquema::chave_natural(&a.tabela).is_some() { " ON CONFLICT DO NOTHING" } else { "" };
        let sql = format!(
            "INSERT INTO \"{}\" ({nomes}) VALUES ({marcas}) ON CONFLICT ({}) {conflito}{repetida}",
            a.tabela,
            chave.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ")
        );
        tx.execute(&sql, params_from_iter(cols.iter().map(|c| para_sql(&dados[c.as_str()])))).map_err(falha)?;
        if a.tabela == "trabalho_conclusao" {
            if let Some(id) = dados["id"].as_str() {
                recebidas.push(id.to_string());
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
    }
    for (derivado, id) in &refazer {
        refazer_derivado(&tx, *derivado, id)?;
    }
    // Antes do COMMIT: um registro que aponta para outro gravado neste mesmo
    // lote tem de encontrá-lo (o pai que ainda não chegou é normal: R-05).
    for tabela in &tabelas_tocadas {
        let mut c = tx.prepare(&format!("PRAGMA foreign_key_check(\"{tabela}\")"))?;
        let violacoes: Vec<(String, Option<i64>, String, i64)> =
            c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
        drop(c);
        for (_, linha, pai, fk) in violacoes {
            let Some(linha) = linha else { continue };
            let lig = ligacoes(&tx, tabela)?;
            let Some((_, cols)) = lig.get(fk as usize).or_else(|| lig.iter().find(|(p, _)| *p == pai)) else {
                continue;
            };
            let sel = cols.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
            let falta: String =
                tx.query_row(&format!("SELECT json_array({sel}) FROM \"{tabela}\" WHERE rowid = ?1"), [linha], |l| {
                    l.get(0)
                })?;
            if gravados_no_lote.contains(&(pai.clone(), falta.clone())) {
                let indice = lista.iter().position(|a| a.tabela == *tabela).unwrap_or(0);
                return Err(Falha::Lote {
                    indice,
                    erro: format!("{tabela} aponta para {pai} {falta}, gravado neste lote, e não o encontra"),
                    tela: TEXTO_LOTE_FALTA_DEPENDENCIA,
                });
            }
        }
    }
    // 016 (B1): o aviso e o cursor do lote valem juntos, mesmo se o programa cair depois do COMMIT.
    if !recebidas.is_empty() {
        detectar_conclusoes_repetidas(&tx, Some(&recebidas))?;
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
    Ok(Aplicacao { novas, pendentes: pendentes_agora, avancou, suspenso: false })
}

/// 010 (T018; desenho A §8.1 e §8.2): o que o gancho faz com uma alteração da `usuario` que chegou.
enum GanchoDaUsuario {
    /// Nada a corrigir.
    Igual,
    /// O `apagar` de uma linha ligada a uma conta: descartado (doc 23 §4.3).
    Descartar,
    /// A alteração com `gerente` e `ativo` corrigidos pelo estado (`None`: já estavam certos), e se a tabela recebe o
    /// marcador no `senha_hash` (a linha tem conta). O `senha_hash` vai ao log como chegou (M-3).
    Corrigida { alteracao: Option<Alteracao>, marcador: bool },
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
        Some(d) => {
            por(&mut m, "gerente", d.gerente);
            por(&mut m, "ativo", d.ativo);
        }
        None => {
            // Sem conta, nunca gerente (M-16 a M-24).
            if m.contains_key("gerente") {
                por(&mut m, "gerente", false);
            }
            // Sem conta, o `ativo` legível fica como veio; o ilegível vira 0 (inativo), com anotação.
            if m.get("ativo").is_some_and(|v| canonico(v).is_none()) {
                crate::registro::anotar("T023: um usuário chegou com o 'ativo' ilegível; fica inativo");
                por(&mut m, "ativo", false);
            }
        }
    }
    let alteracao = mudou.then(|| Alteracao { dados: Some(Value::Object(m).to_string()), ..a.clone() });
    if alteracao.is_none() && derivadas.is_none() {
        return GanchoDaUsuario::Igual;
    }
    GanchoDaUsuario::Corrigida { alteracao, marcador: derivadas.is_some() }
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

    thread_local! {
        /// Depois de o lote obter o estado e antes de a transação dele começar (B-30).
        pub(crate) static ANTES_DO_LOTE: RefCell<Option<Gancho>> = RefCell::new(None);
        /// Depois de o passo único (depois do commit) obter o estado e antes da transação curta dele (B-37).
        pub(crate) static ANTES_DA_CURTA: RefCell<Option<Gancho>> = RefCell::new(None);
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
          WHERE lado = 'recebida' AND alteracao_id = ?1 AND estado = 'pendente'",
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
        let ja: bool =
            tx.query_row("SELECT 1 FROM alteracao WHERE id = ?1", [&a.id], |_| Ok(true)).optional()?.unwrap_or(false);
        if ja || ja_pendente(&tx, &a.id)? {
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
    let avancou = avancar_cursor(&tx, cursor)?;
    if !origem.is_empty() {
        tx.execute(
            "UPDATE sync_par SET erro = ?2 WHERE dispositivo = ?1",
            // 010 (T024a, E-99 M-3): curta, com a frase (o "não pôde ser aplicada" fica: `testes_0915.rs`).
            params![origem, format!("{TEXTO_LOTE_COMECO} {tela}")],
        )?;
    }
    tx.commit()?;
    Ok(Aplicacao { novas: 0, pendentes, avancou, suspenso: true })
}

/// Tenta de novo, a partir da cópia guardada, as pendências recebidas (na
/// ordem em que chegaram). Tudo numa transação: se uma regra do banco ainda
/// recusar alguma, nada muda e cada uma ganha uma tentativa a mais. As que
/// continuam sem poder (dados estragados, dependência) seguem pendentes.
/// Devolve quantas foram aplicadas.
pub fn reaplicar_pendencias(conn: &mut Connection) -> Resultado<usize> {
    let lista: Vec<(String, Alteracao)> = {
        let mut c = conn.prepare(
            "SELECT origem, seq, alteracao_id, tabela, chave, operacao, dados, dispositivo, quando, base, ordem, historia,
                    compactada, operacao_id
               FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente' ORDER BY criado_em, seq",
        )?;
        let l = c.query_map([], |l| {
            Ok((
                l.get::<_, String>(0)?,
                Alteracao {
                    seq: l.get(1)?,
                    id: l.get(2)?,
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
                    incompativel: None,
                },
            ))
        })?;
        l.collect::<Result<_, _>>()?
    };
    if lista.is_empty() {
        return Ok(0);
    }
    let antes: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'",
        [],
        |l| l.get(0),
    )?;
    let alteracoes: Vec<Alteracao> = lista.iter().map(|(_, a)| a.clone()).collect();
    conn.pragma_update(None, "foreign_keys", false)?;
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        aplicar_dentro(conn, &alteracoes, "", None, Modo::Reaplicar)
    }));
    if !conn.is_autocommit() {
        let _ = conn.execute_batch("ROLLBACK");
    }
    let religou = conn.pragma_update(None, "foreign_keys", true);
    let r = match r {
        Ok(r) => r,
        Err(p) => std::panic::resume_unwind(p),
    };
    religou?;
    match r {
        Ok(_) => {
            let depois: i64 = conn.query_row(
                "SELECT COUNT(*) FROM sync_pendencia WHERE lado = 'recebida' AND estado = 'pendente'",
                [],
                |l| l.get(0),
            )?;
            Ok((antes - depois).max(0) as usize)
        }
        Err(Falha::Lote { indice, erro, tela }) => {
            let agora = tempo::agora();
            let tx = conn.transaction()?;
            tx.execute(
                "UPDATE sync_pendencia SET tentativas = tentativas + 1, atualizado_em = ?1
                  WHERE lado = 'recebida' AND estado = 'pendente'",
                [&agora],
            )?;
            if let Some(a) = alteracoes.get(indice) {
                // 010 (T024a): o detalhe vai ao registro (uma linha enquanto ele não muda; E-99, M-4); a tela, a frase.
                crate::registro::anotar_limitado(
                    &format!("pendencia:{}", a.id),
                    &format!("troca de dados: pendência {} ainda recusada: {erro}", a.id),
                );
                tx.execute(
                    "UPDATE sync_pendencia SET ultimo_erro = ?2 WHERE lado = 'recebida' AND alteracao_id = ?1",
                    params![a.id, tela],
                )?;
            }
            tx.commit()?;
            Ok(0)
        }
        Err(Falha::Outra(e)) => Err(e),
    }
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
    // R-03: parcela recebida (ou conta paga) mais de uma vez e vale-troca usado
    // além do valor, por caixas sem rede.
    detectar_pago_a_mais(conn)?;
    // 010 (T018; desenho A §9): o C-06 saiu. Ele punha o usuário mais antigo como gerente quando a loja ficava sem
    // gerente, o que criaria um gerente sem conta, num vaivém com o validador da `usuario`. No lugar, o aviso
    // `p4.loja_sem_gerente` (servico/avisos.rs). Os itens `gerente` já gravados em `sync_conflito` ficam (histórico);
    // nenhum novo é gravado.
    Ok(())
}

/// 016 (B1): o mesmo carrinho concluído em dois caixas sem rede: avisa e preserva tudo.
fn detectar_conclusoes_repetidas(conn: &Connection, lote: Option<&[String]>) -> Resultado<()> {
    let conclusoes: Vec<(String, String)> = {
        let filtro = |col: &str| {
            if lote.is_none() {
                String::new()
            } else {
                format!(" AND {col} IN (SELECT {col} FROM trabalho_conclusao WHERE id IN (SELECT value FROM json_each(?1)))")
            }
        };
        let (por_trabalho, por_operacao) = (filtro("trabalho_id"), filtro("operacao_hex"));
        let sql=format!(
            "SELECT trabalho_id, group_concat(documento_id, ',') FROM
               (SELECT DISTINCT trabalho_id, documento_id FROM trabalho_conclusao
                 WHERE documento_id <> '' AND trabalho_id <> '' {por_trabalho} ORDER BY trabalho_id, documento_id)
              GROUP BY trabalho_id HAVING COUNT(*) > 1
             UNION ALL
             -- A mesma operação (comando, chave e pessoa) com dois documentos, inclusive a antiga sem rascunho.
             SELECT CASE WHEN MAX(trabalho_id) = '' THEN operacao_hex ELSE MAX(trabalho_id) END,
                    group_concat(documento_id, ',') FROM
               (SELECT operacao_hex, documento_id, MAX(trabalho_id) AS trabalho_id FROM trabalho_conclusao
                 WHERE documento_id <> '' {por_operacao} GROUP BY operacao_hex, documento_id ORDER BY operacao_hex, documento_id)
              GROUP BY operacao_hex HAVING COUNT(*) > 1",
        );
        let mut c = conn.prepare(&sql)?;
        let ids = lote.map(serde_json::to_string).transpose()?;
        let l = c.query_map(rusqlite::params_from_iter(ids.iter()), |l| Ok((l.get(0)?, l.get(1)?)))?;
        l.collect::<Result<_, _>>()?
    };
    let avisos: Vec<String> = conn
        .prepare("SELECT perdeu FROM sync_conflito WHERE tipo = 'trabalho_conclusao'")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for (trabalho, documentos) in &conclusoes {
        let ids: Vec<&str> = documentos.split(',').collect();
        let coberto = conclusoes.iter().map(|(_, d)| d).chain(avisos.iter()).any(|outros| {
            let outros_ids: Vec<&str> = outros.split(',').collect();
            outros_ids.len() > ids.len() && ids.iter().all(|id| outros_ids.contains(id))
        });
        if coberto {
            continue;
        }
        let primeiro = documentos.split(',').next().unwrap_or_default();
        conn.execute(
            "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
             SELECT 'venda', ?1, ?2, ?3, '', ?4, 'trabalho_conclusao'
              WHERE NOT EXISTS (SELECT 1 FROM sync_conflito
                                WHERE tipo = 'trabalho_conclusao' AND perdeu = ?3)",
            params![trabalho, primeiro, documentos, tempo::agora()],
        )?;
        for menor in &avisos {
            let anteriores: Vec<_> = menor.split(',').collect();
            if anteriores.len() < ids.len() && anteriores.iter().all(|id| ids.contains(id)) {
                conn.execute(
                    "UPDATE sync_conflito SET resolvido_em = ?1, resolucao = 'Reunido ao aviso mais completo.'
                      WHERE tipo = 'trabalho_conclusao' AND resolvido_em IS NULL AND perdeu = ?2",
                    params![tempo::agora(), menor],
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

/// R-03: o que só aparece depois de juntar os dados de caixas que ficaram sem
/// rede — cada um conferiu o saldo com o que sabia:
/// - parcela a receber recebida mais de uma vez (o pago passa do valor);
/// - conta a pagar paga mais de uma vez;
/// - vale-troca usado além do valor.
///
/// Vira um conflito para o gerente, com as operações envolvidas (nada é
/// apagado nem estornado sozinho: os pagamentos de cada caixa ficam). O
/// gerente corrige pela tela de cada coisa (estorno no Receber ou no Pagar,
/// cancelamento da venda), o que já fica no histórico; quando a conta deixa
/// de passar do valor, o conflito é dado por corrigido.
pub(super) fn detectar_pago_a_mais(conn: &Connection) -> Resultado<()> {
    let agora = tempo::agora();
    for (tabela, tipo, achar, operacoes) in CONTAS_A_MAIS {
        let ids: Vec<String> = conn.prepare(achar)?.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
        for id in ids {
            // Numa gravação só (RC3-1, como a N-F54-2): duas conferências ao
            // mesmo tempo no mesmo banco não anotam a mesma conta duas vezes.
            let ops: String = conn.query_row(operacoes, [&id], |l| l.get::<_, Option<String>>(0))?.unwrap_or_default();
            conn.execute(
                "INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, tipo)
                 SELECT ?1, ?2, '', ?3, '', ?4, ?5
                  WHERE NOT EXISTS (SELECT 1 FROM sync_conflito
                                     WHERE tipo = ?5 AND tabela = ?1 AND chave = ?2 AND resolvido_em IS NULL)",
                params![tabela, id, ops, agora, tipo],
            )?;
        }
    }
    // Os que o gerente já corrigiu (a conta não passa mais do valor).
    let abertos: Vec<(i64, String, String, String)> = conn
        .prepare("SELECT id, tipo, tabela, chave FROM sync_conflito WHERE tipo IN ('pago_a_mais', 'vale_a_mais') AND resolvido_em IS NULL")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    for (id, tipo, tabela, chave) in abertos {
        if !ainda_a_mais(conn, &tipo, &tabela, &chave)? {
            conn.execute(
                "UPDATE sync_conflito SET resolvido_em = ?2, resolvido_por = NULL, resolucao = ?3 WHERE id = ?1",
                params![id, agora, TEXTO_CORRIGIDO],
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

/// De quanto em quanto tempo um caixa compara o resumo com cada outro (o
/// cálculo lê inteiras as tabelas que viajam: medido em 0,37 s na loja de 20
/// mil peças, em release, sem segurar a escrita; frente F54).
pub(super) const RESUMO_INTERVALO: Duration = Duration::from_secs(10 * 60);

/// Linhas que cada banco cria sozinho ao nascer (pela estrutura, sem passar
/// pela troca), com o mesmo id em todos e a hora de cada computador: (tabela,
/// chave como no log). Só entram no resumo depois de viajar uma vez (alguém
/// mexeu nelas); antes, a diferença é só a hora em que cada banco nasceu.
pub(super) const NASCEM_EM_CADA_BANCO: &[(&str, &str)] = &[("conta_loja", "[\"caixa-geral\"]")];

/// Quando este caixa comparou o resumo com cada outro (banco, outro caixa).
static ULTIMO_RESUMO: Mutex<Vec<(PathBuf, String, Instant)>> = Mutex::new(Vec::new());

/// Está na hora de comparar o resumo com este outro caixa? (Uma vez a cada
/// [`RESUMO_INTERVALO`]; só nos testes, `sync_resumo_teste` = "sempre".)
pub(super) fn hora_do_resumo(conn: &Connection, caminho: &Path, outro: &str) -> bool {
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    if config::ler(conn, "sync_resumo_teste").ok().flatten().as_deref() == Some("sempre") {
        return true;
    }
    let _ = conn;
    let lista = ULTIMO_RESUMO.lock().unwrap_or_else(|e| e.into_inner());
    !lista.iter().any(|(c, o, quando)| c == caminho && o == outro && quando.elapsed() < RESUMO_INTERVALO)
}

/// Anota que o resumo foi comparado agora com este outro caixa.
pub(super) fn resumo_comparado(caminho: &Path, outro: &str) {
    let mut lista = ULTIMO_RESUMO.lock().unwrap_or_else(|e| e.into_inner());
    lista.retain(|(c, o, _)| !(c == caminho && o == outro));
    lista.push((caminho.to_path_buf(), outro.to_string(), Instant::now()));
}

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
                .map(|c| format!("\"{c}\""))
                .collect(),
        };
        let chave_sql = chave.iter().map(|c| format!("\"{c}\"")).collect::<Vec<_>>().join(", ");
        let mut c = conn.prepare(&format!(
            "SELECT json_array({}), json_array({chave_sql}){} FROM \"{tabela}\"",
            cols.join(", "),
            if *tabela == "config" { ", chave" } else { ", ''" }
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
/// em Simultaneidade › Diferenças ("Conferência entre caixas"), uma vez para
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

/// Uma cópia por versão perdedora, com ID estável em todos os computadores. O autor original permanece dono dela; a
/// aplicação da troca não registra outra alteração para essa cópia.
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
    conn.execute(
        "INSERT OR IGNORE INTO trabalho
         (id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
          estado_json, resumo_sha256, percurso_json, base_atualizado_em, chave_operacao,
          situacao, conflito_origem, criado_em, atualizado_em, atualizado_ms,
          guardado_aqui_ms, anotado, pela_troca, exige_conferencia)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                 'aberto', 0, ?13, ?14, ?15, 0, 1, 1, ?16)",
        params![
            format!("versao:{id_origem}:{}", versao.id),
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
            tempo::agora(),
            m.get("atualizado_ms").and_then(Value::as_i64).unwrap_or(0),
            if campo("tipo") == "venda" { 1 } else { m.get("exige_conferencia").and_then(Value::as_i64).unwrap_or(0) }
        ],
    )?;
    Ok(())
}
