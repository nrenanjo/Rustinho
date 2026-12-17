//! Abertura do banco de dados SQLite e atualização da sua estrutura.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::erro::{Erro, Resultado};
use crate::tempo;

/// Cada arquivo SQL é uma versão da estrutura do banco. Novas versões entram
/// no fim da lista; as antigas nunca mudam.
pub(crate) const MIGRACOES: &[&str] = &[
    include_str!("../migracoes/0001_inicial.sql"),
    include_str!("../migracoes/0002_pessoas_compras_fiscal.sql"),
    include_str!("../migracoes/0003_vendas_caixa_sync.sql"),
    include_str!("../migracoes/0004_crediario.sql"),
    include_str!("../migracoes/0005_financeiro.sql"),
    include_str!("../migracoes/0006_encomendas.sql"),
    include_str!("../migracoes/0007_devolucoes.sql"),
    include_str!("../migracoes/0008_oficina.sql"),
    include_str!("../migracoes/0009_cadastro.sql"),
    include_str!("../migracoes/0010_gerente.sql"),
    include_str!("../migracoes/0011_backup_conflitos.sql"),
    include_str!("../migracoes/0012_historia_das_alteracoes.sql"),
    include_str!("../migracoes/0013_faixas_de_codigo.sql"),
    include_str!("../migracoes/0014_codigo_confirmado.sql"),
    include_str!("../migracoes/0015_codigo_das_pessoas.sql"),
    include_str!("../migracoes/0016_codigo_das_pessoas_confirmado.sql"),
    include_str!("../migracoes/0017_referencias_com_prova.sql"),
    include_str!("../migracoes/0018_situacao_da_senha.sql"),
    include_str!("../migracoes/0019_caminhos_da_rede.sql"),
    include_str!("../migracoes/0020_verificacao_da_nfe.sql"),
    include_str!("../migracoes/0021_dre_gerencial.sql"),
    include_str!("../migracoes/0022_caixa_fechado.sql"),
    include_str!("../migracoes/0023_rascunho_e_pendencias.sql"),
    include_str!("../migracoes/0024_gtins_e_pendencias_xml.sql"),
    include_str!("../migracoes/0025_indices_e_busca_normalizada.sql"),
    include_str!("../migracoes/0026_caixas_aprovados.sql"),
    include_str!("../migracoes/0027_operacao_feita.sql"),
    include_str!("../migracoes/0028_recuperacao_trabalho.sql"),
    include_str!("../migracoes/0029_protocolo4_identidade.sql"),
    include_str!("../migracoes/0030_regras_etapa4.sql"),
    include_str!("../migracoes/0031_produto_juncao.sql"),
    include_str!("../migracoes/0032_regras_st_com_fonte.sql"),
    include_str!("../migracoes/0033_nota_fiscal.sql"),
    include_str!("../migracoes/0034_raiz_no_circulo.sql"),
    include_str!("../migracoes/0035_beta_chave_da_loja.sql"),
    include_str!("../migracoes/0036_beta_livres.sql"),
    include_str!("../migracoes/0037_estrutura_0920.sql"),
    include_str!("../migracoes/0038_pendencias_e_recuperacao.sql"),
    include_str!("../migracoes/0039_indice_pendencias_resolvidas.sql"),
    include_str!("../migracoes/0040_rascunho_concluido.sql"),
    include_str!("../migracoes/0041_corretor.sql"),
    include_str!("../migracoes/0042_linhagem.sql"),
    include_str!("../migracoes/0043_sem_efeito.sql"),
];

/// 010 (M-30, doc 23 v15 §4.1): a primeira estrutura da 0.9.19 Beta. Um banco de estrutura anterior **com dados** (algum
/// usuário) é recusado antes de qualquer migração: a Beta é só para lojas novas e não converte lojas antigas. Sem dados
/// (um banco novo da Beta interrompido na primeira abertura), ele continua migrando (F7 do desenho da fase B).
pub const PRIMEIRA_ESTRUTURA_DA_BETA: usize = 35;

/// O campo do erro "antes da Beta": o marcador estável que o núcleo, as cópias e a tela reconhecem (I7 do desenho).
pub const CAMPO_ANTES_DA_BETA: &str = "antes_da_beta";

/// O que a tela mostra quando o banco é de antes da Beta.
pub const TEXTO_ANTES_DA_BETA: &str = "Esta loja é de uma versão anterior do Rustinho. A Beta é só para lojas novas: \
     seus dados não foram mexidos. Use a versão em que esta loja foi criada.";

/// 010 (T024b, V2): o marcador dos dados de uma versão mais nova do Rustinho (a tela mostra "Fechar o Rustinho").
pub const CAMPO_VERSAO_MAIS_NOVA: &str = "versao_mais_nova";

/// O que a tela mostra quando os dados são de uma versão mais nova (o número da estrutura vai só ao registro).
pub const TEXTO_VERSAO_MAIS_NOVA: &str =
    "Estes dados são de uma versão mais nova do Rustinho. Instale a versão mais nova.";

/// 010 (T024b, V2): a recusa dos dados de uma versão mais nova. O registro leva onde estão os dados e a estrutura.
fn erro_da_versao_mais_nova(onde: &str, estrutura: i64) -> Erro {
    crate::registro::anotar(&format!(
        "abertura recusada, sem nada gravado: {onde} é de uma versão mais nova do Rustinho (estrutura {estrutura}; esta \
         versão vai até a {})",
        MIGRACOES.len()
    ));
    Erro::campo(CAMPO_VERSAO_MAIS_NOVA, TEXTO_VERSAO_MAIS_NOVA)
}

/// Primeira linha da migração que recria tabelas: ela roda com as chaves
/// estrangeiras desligadas (veja `aplicar_migracao`).
const SEM_CHAVES_ESTRANGEIRAS: &str = "-- rustinho: sem_chaves_estrangeiras";

/// Número da estrutura mais nova que este Rustinho conhece.
pub fn versao_da_estrutura() -> usize {
    MIGRACOES.len()
}

// ---------------------------------------------------------------------------
// N01 (dev.3.3, DP-50): a linhagem da estrutura, conferida pelo conteúdo.
// ---------------------------------------------------------------------------

/// A forma de uma estrutura, pelo conteúdo: (tipo, nome) → o que importa de
/// cada objeto. Tabela: as colunas (nome, tipo, não nulo, posição na chave).
/// Índice: a tabela, se é único e as colunas. Visão: a tabela. NÃO o texto do
/// CREATE, que versões diferentes do SQLite reescrevem: um banco legítimo,
/// atualizado ao longo do tempo por Rustinhos antigos, não pode ser recusado
/// por isso. Sem gatilhos: nenhuma migração cria gatilho (o programa os cria
/// ao abrir, `sync::criar_gatilhos`).
type Forma = BTreeMap<(String, String), String>;

fn forma(conn: &Connection) -> Resultado<Forma> {
    let objetos: Vec<(String, String, String)> = conn
        .prepare("SELECT type, name, tbl_name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' AND type <> 'trigger'")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut f = Forma::new();
    for (tipo, nome, tabela) in objetos {
        let descricao = match tipo.as_str() {
            "table" => conn
                .prepare("SELECT name, upper(type), \"notnull\", pk FROM pragma_table_info(?1) ORDER BY cid")?
                .query_map([&nome], |l| {
                    Ok(format!(
                        "{}|{}|{}|{}",
                        l.get::<_, String>(0)?,
                        l.get::<_, String>(1)?,
                        l.get::<_, i64>(2)?,
                        l.get::<_, i64>(3)?
                    ))
                })?
                .collect::<Result<Vec<_>, _>>()?
                .join(";"),
            "index" => {
                let unico: i64 = conn
                    .query_row("SELECT \"unique\" FROM pragma_index_list(?1) WHERE name = ?2", [&tabela, &nome], |l| {
                        l.get(0)
                    })
                    .optional()?
                    .unwrap_or(0);
                let colunas: Vec<String> = conn
                    .prepare("SELECT coalesce(name, '(expressão)') FROM pragma_index_info(?1) ORDER BY seqno")?
                    .query_map([&nome], |l| l.get(0))?
                    .collect::<Result<_, _>>()?;
                format!("{tabela}|{unico}|{}", colunas.join(","))
            }
            _ => tabela,
        };
        f.insert((tipo, nome), descricao);
    }
    Ok(f)
}

/// A forma que as migrações 0001..`n` deixam, aplicadas num banco na
/// memória como num banco de verdade (uma vez por número enquanto o programa
/// está aberto).
fn forma_esperada(n: usize) -> Resultado<Forma> {
    static GUARDADAS: Mutex<BTreeMap<usize, Forma>> = Mutex::new(BTreeMap::new());
    if let Some(f) = GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).get(&n) {
        return Ok(f.clone());
    }
    let mut c = Connection::open_in_memory()?;
    c.pragma_update(None, "foreign_keys", true)?;
    registrar_funcoes(&c)?;
    for (i, sql) in MIGRACOES.iter().enumerate().take(n) {
        aplicar_migracao(&mut c, i, sql)?;
    }
    let f = forma(&c)?;
    GUARDADAS.lock().unwrap_or_else(|e| e.into_inner()).insert(n, f.clone());
    Ok(f)
}

fn diferencas_de_forma(esperada: &Forma, real: &Forma) -> Vec<String> {
    let mut d = Vec::new();
    for (k, v) in esperada {
        match real.get(k) {
            None => d.push(format!("falta {} {}", k.0, k.1)),
            Some(r) if r != v => d.push(format!("{} {} diferente", k.0, k.1)),
            _ => {}
        }
    }
    for k in real.keys().filter(|k| !esperada.contains_key(*k)) {
        d.push(format!("sobra {} {}", k.0, k.1));
    }
    d
}

/// O que a tela mostra quando o banco não é desta linha de versões.
pub const TEXTO_OUTRA_LINHA: &str = "Este banco de dados não é de uma versão do Rustinho que este programa \
     reconhece (parece de outra linha de versões, como a 0.9.18-dev.3, ou foi mudado fora do Rustinho). Nada foi \
     alterado nele. Use o Rustinho que criou este banco, ou restaure um backup, e chame o suporte.";

/// N01 (DP-50): antes de qualquer gravação (da cópia, da migração e até do
/// diário WAL), confere a estrutura do arquivo pelo conteúdo, só lendo. O
/// número (`user_version`) sozinho não basta: o 24 tem duas estruturas
/// publicadas (esta linha e a dev.3). Banco da linha dev.3 ou de estrutura
/// desconhecida é recusado sem nada gravado; o detalhe vai para o registro.
/// Número maior que o desta versão: se o banco tem tudo o que esta versão
/// conhece, igual, é de um Rustinho mais novo desta linha ("versão mais
/// nova"); senão, é de outra linha.
pub(crate) fn conferir_linhagem(caminho: &Path) -> Resultado<()> {
    conferir_linhagem_com(caminho, estruturas_antigas_no_teste())
}

#[cfg(any(test, feature = "ancoras-de-teste"))]
thread_local!(static ESTRUTURAS_ANTIGAS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });

/// Só nos testes da maquinaria de estruturas antigas (a migração, o modo seguro, a restauração de uma cópia antiga):
/// enquanto a guarda viver, nesta linha de execução, um banco de antes da Beta é aceito. O caminho de produção sempre
/// recusa, e os testes da recusa não usam a guarda. Cada teste roda na própria linha de execução.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn estruturas_antigas_neste_teste() -> impl Drop {
    struct Guarda;
    impl Drop for Guarda {
        fn drop(&mut self) {
            ESTRUTURAS_ANTIGAS.with(|e| e.set(false));
        }
    }
    ESTRUTURAS_ANTIGAS.with(|e| e.set(true));
    Guarda
}

pub(crate) fn estruturas_antigas_no_teste() -> bool {
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    {
        ESTRUTURAS_ANTIGAS.with(|e| e.get())
    }
    #[cfg(not(any(test, feature = "ancoras-de-teste")))]
    {
        false
    }
}

/// A regra da recusa ao abrir (M-30): estrutura de antes da Beta e com usuário. Sem usuário, o banco migra.
fn recusa_antes_da_beta(v: i64, tem_dados: bool) -> bool {
    usize::try_from(v).is_ok_and(|k| (1..PRIMEIRA_ESTRUTURA_DA_BETA).contains(&k)) && tem_dados
}

/// 010 (T009b; emenda do parecer 89, B1): o banco em `caminho` é uma loja de antes da Beta, que a abertura recusaria
/// com o `CAMPO_ANTES_DA_BETA`? Só lê (abre só para leitura); sem o arquivo, `false`. Um arquivo que não é banco dá
/// erro. B-6 do parecer 114: num banco em WAL sem o `-shm`, o SQLite cria o `-shm` e um `-wal` vazio mesmo só lendo
/// (o `.db` não muda); a guarda da loja antiga leva os dois junto (o teste `t023_a_sonda_na_pasta_virgem`).
pub fn e_de_antes_da_beta(caminho: &Path) -> Resultado<bool> {
    if std::fs::symlink_metadata(caminho).is_err() {
        return Ok(false);
    }
    let conn =
        Connection::open_with_flags(caminho, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    let v: i64 = conn.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    // A mesma leitura da abertura (H12: erro ao ler a `usuario` conta como "com dados").
    let tem_dados =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM usuario)", [], |l| l.get::<_, bool>(0)).unwrap_or(true);
    Ok(recusa_antes_da_beta(v, tem_dados))
}

/// `aceitar_antes_da_beta` só sob a guarda dos testes (`estruturas_antigas_neste_teste`); o caminho de produção sempre
/// recusa.
fn conferir_linhagem_com(caminho: &Path, aceitar_antes_da_beta: bool) -> Resultado<()> {
    if !caminho.exists() {
        return Ok(());
    }
    let (v, real, tem_dados) = {
        let conn =
            Connection::open_with_flags(caminho, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
        registrar_funcoes(&conn)?;
        let v: i64 = conn.query_row("PRAGMA user_version", [], |l| l.get(0))?;
        // H12 do desenho: um erro ao ler a `usuario` (tabela ausente, banco com defeito) conta como "com dados" (a
        // recusa conservadora).
        let tem_dados =
            conn.query_row("SELECT EXISTS (SELECT 1 FROM usuario)", [], |l| l.get::<_, bool>(0)).unwrap_or(true);
        (v, forma(&conn)?, tem_dados)
    };
    if v == 0 && real.is_empty() {
        return Ok(()); // arquivo novo, ainda sem estrutura
    }
    if !aceitar_antes_da_beta && recusa_antes_da_beta(v, tem_dados) {
        crate::registro::anotar(&format!(
            "banco recusado ao abrir, sem nada gravado (antes da Beta): {} tem a estrutura {v}, anterior à {}",
            caminho.display(),
            PRIMEIRA_ESTRUTURA_DA_BETA
        ));
        return Err(Erro::campo(CAMPO_ANTES_DA_BETA, TEXTO_ANTES_DA_BETA));
    }
    let n = MIGRACOES.len();
    let (esperada, numero) = match usize::try_from(v) {
        Ok(k) if (1..=n).contains(&k) => (forma_esperada(k)?, k),
        Ok(k) if k > n => {
            let e = forma_esperada(n)?;
            if e.iter().all(|(chave, f)| real.get(chave) == Some(f)) {
                return Err(erro_da_versao_mais_nova(&caminho.display().to_string(), v));
            }
            (e, n)
        }
        _ => (Forma::new(), 0),
    };
    if real == esperada {
        return Ok(());
    }
    let d = diferencas_de_forma(&esperada, &real);
    crate::registro::anotar(&format!(
        "banco recusado ao abrir, sem nada gravado (N01): {} tem o número {v} e uma estrutura que não é a {numero} \
         desta linha ({} diferenças: {})",
        caminho.display(),
        d.len(),
        d.iter().take(8).cloned().collect::<Vec<_>>().join("; ")
    ));
    Err(Erro::validacao(TEXTO_OUTRA_LINHA))
}

/// Conexão com o banco mais a identidade deste computador.
pub struct Banco {
    pub conn: Connection,
    /// Identificador único deste computador (caixa), criado na primeira vez.
    pub dispositivo: String,
    /// Onde o arquivo está (vazio para banco em memória, usado nos testes).
    pub caminho: Option<PathBuf>,
    /// A3: o defeito de integridade achado ao abrir. Com defeito o banco abre
    /// em **modo seguro**: só leitura (`query_only`), sem migração, gatilhos,
    /// faixas nem troca de dados; nada é gravado até restaurar um backup bom
    /// e abrir de novo. None = conferido e íntegro (ou banco em memória).
    pub defeito: Option<String>,
}

impl Banco {
    /// Abre (ou cria) o banco no arquivo indicado.
    pub fn abrir(caminho: &Path) -> Resultado<Banco> {
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta)
                .map_err(|e| Erro::Interno(format!("não foi possível criar a pasta {}: {e}", pasta.display())))?;
        }
        // N01 (dev.3.3): a estrutura é conferida pelo conteúdo antes de tudo,
        // só lendo: banco de outra linha ou desconhecido é recusado sem gravar; e (010) um banco de antes da Beta com
        // dados também.
        conferir_linhagem(caminho)?;
        // Banco de uma versão anterior: cópia conferida antes de mexer na
        // estrutura, e volta da cópia se algo der errado (veja `migracao`).
        // RVI-03: um banco de versão anterior é conferido antes da cópia e da
        // atualização; com defeito, a atualização não roda e ele abre em modo
        // seguro na estrutura antiga, sem nada mexido.
        let defeito_antes = crate::migracao::atualizar_com_copia(caminho)?;
        let conn = Connection::open(caminho)?;
        // FALHA-06 / A3: o banco é conferido antes de qualquer gravação (até
        // antes de mudar o diário). Com defeito, modo seguro.
        if let Some(defeito) = defeito_antes.or_else(|| conferir_ao_abrir(&conn, caminho)) {
            return Self::preparar_seguro(conn, caminho.to_path_buf(), defeito);
        }
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::preparar(conn, Some(caminho.to_path_buf()), crate::computador::atual())
    }

    /// A3: banco com defeito de integridade. Só leitura: nada da preparação
    /// de sempre (estrutura, gatilhos, registro inicial, faixas, identidade),
    /// que grava. O arquivo fica como está, para restaurar ou para o suporte.
    fn preparar_seguro(conn: Connection, caminho: PathBuf, defeito: String) -> Resultado<Banco> {
        conn.pragma_update(None, "query_only", true)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // Transação comum (a de reservar a gravação não serve sem gravar).
        let mut conn = conn;
        conn.set_transaction_behavior(rusqlite::TransactionBehavior::Deferred);
        registrar_funcoes(&conn)?;
        let dispositivo = crate::config::ler(&conn, "dispositivo_id").ok().flatten().unwrap_or_default();
        crate::registro::anotar("banco aberto em modo seguro (defeito de integridade): nada é gravado até restaurar");
        Ok(Banco { conn, dispositivo, caminho: Some(caminho), defeito: Some(defeito) })
    }

    /// A3: em modo seguro (banco com defeito)?
    pub fn em_modo_seguro(&self) -> bool {
        self.defeito.is_some()
    }

    /// Só nos testes: abre o banco como se este fosse o computador de
    /// identidade `computador` (None = o sistema não informa a identidade).
    #[cfg(test)]
    pub(crate) fn abrir_em(caminho: &Path, computador: Option<&str>) -> Resultado<Banco> {
        let conn = Connection::open(caminho)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        Self::preparar(conn, Some(caminho.to_path_buf()), computador.map(crate::computador::impressao))
    }

    /// Banco temporário em memória (para testes).
    pub fn em_memoria() -> Resultado<Banco> {
        // Um banco em memória não vai para outro computador: a identidade
        // é sempre a mesma (assim os testes não dependem de onde rodam).
        Self::preparar(Connection::open_in_memory()?, None, Some(crate::computador::impressao("em-memoria")))
    }

    fn preparar(mut conn: Connection, caminho: Option<PathBuf>, computador: Option<String>) -> Resultado<Banco> {
        conn.pragma_update(None, "foreign_keys", true)?;
        // R0 (QT-1): o que foi respondido como feito está no disco (o `COMMIT` só volta depois de gravado).
        conn.pragma_update(None, "synchronous", "FULL")?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        // D-05: a transação já começa reservando a gravação. Assim, se outra
        // conexão (a troca de dados, o backup) estiver gravando, esta espera
        // a vez em vez de falhar no meio com "database is locked".
        conn.set_transaction_behavior(rusqlite::TransactionBehavior::Immediate);
        registrar_funcoes(&conn)?;
        migrar(&mut conn)?;
        // 016 (B2): antes da limpeza das operações antigas, as conclusões delas passam para a `trabalho_conclusao`.
        let tx = conn.transaction()?;
        crate::operacoes::reconciliar_antigas(&tx)?;
        tx.commit()?;
        // D-08: restauração que caiu no meio termina antes de tudo (a
        // identidade deste computador volta antes de ser lida).
        if let Some(c) = &caminho {
            crate::backup::terminar_restauracao_pela_metade(&mut conn, c)?;
        }
        // R0 (QT-1): as chaves das operações feitas há mais de 30 dias saem, só na abertura.
        crate::operacoes::limpar_antigas(&conn, crate::operacoes::RETENCAO_DIAS)?;
        let dispositivo = garantir_dispositivo(&conn)?;
        crate::sync::criar_gatilhos(&conn)?;
        crate::sync::registrar_existentes(&conn)?;
        // FIS-P6 (0.9.19, etapa 3): as regras de ST que vêm com o programa (uma vez por versão do catálogo).
        // B6 da R1: um erro aqui não impede abrir o banco (a venda não para por causa do catálogo): fica anotado, nada
        // do catálogo é gravado (a transação se desfaz) e a próxima abertura tenta de novo.
        {
            let tx = conn.transaction()?;
            match crate::sync::sem_registrar(&tx, crate::fiscal::carregar_regras_do_programa) {
                Ok(_) => tx.commit()?,
                Err(e) => {
                    drop(tx);
                    crate::registro::anotar(&format!("regras de ST do programa: não aplicadas nesta abertura: {e}"));
                }
            }
        }
        crate::backup::limpar_chave_antiga(&conn)?;
        // Códigos das peças: arquivo ao lado do banco, distribuidor e
        // peças com código a definir (veja `faixas`).
        crate::faixas::preparar(&mut conn, computador.as_deref())?;
        // 010 (T018; desenho A §8.2, B-17): o passo único ao abrir (a `usuario` fica igual ao estado das contas; o
        // banco que veio da B ganha o marcador no lugar do resumo da senha do gerente).
        // O estado vem da memória (presa ao resumo do registro, B-4); a gravação, numa transação só (regra C5: quem
        // abre a transação é o banco, e o domínio a recebe).
        if let Some(estado) = crate::troca::protocolo4::acao::estado_em_memoria(&conn)? {
            let tx = conn.transaction()?;
            crate::troca::protocolo4::guardado::refazer_usuarios(&tx, &estado)?;
            tx.commit()?;
        }
        // 010 (T005 P3, E7): o `loja::garantir_ao_abrir` saiu: não se cria loja sem senha. A loja nasce só na criação
        // (`loja::criar_da_beta`), com a chave dela.
        Ok(Banco { conn, dispositivo, caminho, defeito: None })
    }
}

/// FALHA-06: defeitos de integridade achados ao abrir, por banco (só nesta
/// execução do programa; ao abrir de novo, confere de novo).
fn defeitos() -> &'static std::sync::Mutex<std::collections::HashMap<PathBuf, String>> {
    static M: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<PathBuf, String>>> =
        std::sync::OnceLock::new();
    M.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// `PRAGMA quick_check` ao abrir. Devolve o defeito (None = íntegro). A
/// conferência que nem consegue rodar também conta como defeito (integridade
/// não comprovada). Com defeito (decisão A3 do dono, 0.9.15): modo seguro —
/// o banco abre só para consulta e para restaurar um backup; o registro anota,
/// o Início mostra o aviso crítico, a troca de dados e os backups automáticos
/// não rodam e uma cópia feita dele é só para o suporte (veja `backup`).
fn conferir_ao_abrir(conn: &Connection, caminho: &Path) -> Option<String> {
    conferir_com(conn, caminho, "quick_check")
}

/// A conferência (`quick_check` ou `integrity_check`, a completa), anotando o
/// defeito deste banco (veja `defeito`).
fn conferir_com(conn: &Connection, caminho: &Path, pragma: &str) -> Option<String> {
    let r: String = conn
        .query_row(&format!("PRAGMA {pragma}"), [], |l| l.get(0))
        .unwrap_or_else(|e| format!("não deu para conferir: {e}"));
    let mut m = defeitos().lock().unwrap_or_else(|e| e.into_inner());
    if r == "ok" {
        m.remove(caminho);
        None
    } else {
        let resumo: String = r.lines().find(|l| !l.starts_with("***")).unwrap_or(&r).chars().take(200).collect();
        crate::registro::anotar(&format!("banco com defeito de integridade ({pragma}): {resumo}"));
        m.insert(caminho.to_path_buf(), resumo.clone());
        Some(resumo)
    }
}

/// RVI-03: confere o arquivo do banco antes de atualizar a estrutura (nada é
/// gravado nele). `completa` = `integrity_check` (depois de a cópia falhar).
/// Devolve o defeito (None = íntegro).
pub(crate) fn conferir_arquivo(caminho: &Path, completa: bool) -> Option<String> {
    match Connection::open(caminho) {
        Ok(conn) => conferir_com(&conn, caminho, if completa { "integrity_check" } else { "quick_check" }),
        Err(e) => {
            let resumo = format!("não deu para conferir: {e}");
            crate::registro::anotar(&format!("banco com defeito de integridade: {resumo}"));
            defeitos().lock().unwrap_or_else(|e| e.into_inner()).insert(caminho.to_path_buf(), resumo.clone());
            Some(resumo)
        }
    }
}

/// O defeito de integridade achado ao abrir este banco (None = íntegro ou
/// não conferido).
pub fn defeito(caminho: &Path) -> Option<String> {
    defeitos().lock().unwrap_or_else(|e| e.into_inner()).get(caminho).cloned()
}

/// Uma restauração de backup trocou este banco e não terminou (a marca ao
/// lado dele, D-08): até ela terminar ao abrir, a troca de dados não usa o
/// banco e nada é gravado nele (0.9.18).
pub fn restauracao_pela_metade(caminho: &Path) -> bool {
    crate::backup::marca_da_restauracao(caminho).exists()
}

/// O motivo, para a tela e para a troca de dados.
pub const RESTAURACAO_PELA_METADE: &str = "O backup foi copiado, mas a restauração não terminou. Feche e abra o \
     Rustinho: ela termina ao abrir. Até lá nada é gravado e a troca de dados fica parada.";

/// A3: a gravação foi recusada porque o banco está só para leitura (modo seguro)?
pub fn erro_de_somente_leitura(e: &Erro) -> bool {
    matches!(e, Erro::Banco(rusqlite::Error::SqliteFailure(f, _)) if f.code == rusqlite::ErrorCode::ReadOnly)
}

/// Confere a integridade de uma conexão (`quick_check`). Erro com o resumo.
pub fn conferir_integridade(conn: &Connection) -> Resultado<()> {
    let r: String = conn.query_row("PRAGMA quick_check", [], |l| l.get(0))?;
    if r == "ok" {
        Ok(())
    } else {
        Err(Erro::Interno(r.lines().next().unwrap_or_default().chars().take(200).collect()))
    }
}

/// Funções do Rustinho dentro do SQLite: `normalizar(texto)` (sem acento,
/// minúsculas), `rustinho_id()` (UUID v7), `rustinho_agora()` (UTC) e
/// `rustinho_conexao()` (o número desta conexão).
/// Precisam ser registradas em toda conexão (os gatilhos da sincronização
/// usam as duas últimas).
pub fn registrar_funcoes(conn: &Connection) -> Resultado<()> {
    use rusqlite::functions::FunctionFlags;
    let deterministica = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC;
    conn.create_scalar_function("normalizar", 1, deterministica, |ctx| {
        let t: Option<String> = ctx.get(0)?;
        Ok(t.map(|t| crate::texto::normalizar(&t)).unwrap_or_default())
    })?;
    // 016 (T035, D11): o código e a descrição na forma compacta, os mesmos de `texto::compactar` (a coluna
    // "pendentes" de Compras e o filtro "Prontas para lançar" usam o estado efetivo dos itens, como `itens_banco`).
    conn.create_scalar_function("rustinho_compactar", 1, deterministica, |ctx| {
        let t: Option<String> = ctx.get(0)?;
        Ok(t.map(|t| crate::texto::compactar(&t)).unwrap_or_default())
    })?;
    conn.create_scalar_function("rustinho_id", 0, FunctionFlags::SQLITE_UTF8, |_| Ok(tempo::novo_id()))?;
    // PEND-39 (7.5): um número desta conexão, nunca repetido enquanto o
    // programa roda. A busca guarda a contagem de peças por conexão e a refaz
    // só quando o banco muda (`busca::total_guardado`).
    static PROXIMA_CONEXAO: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1);
    let conexao = PROXIMA_CONEXAO.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    conn.create_scalar_function("rustinho_conexao", 0, deterministica, move |_| Ok(conexao))?;
    // 010 (T005, F11; B6 da revisão intermediária): a marca das exceções do registro da loja, desta conexão (as 5
    // tabelas da 0035 só aceitam acréscimos; os gatilhos estão em `protocolo4::guardado`). Não é determinística: o
    // valor muda durante a conexão.
    conn.create_scalar_function("rustinho_excecao_do_registro", 0, FunctionFlags::SQLITE_UTF8, move |_| {
        Ok(i64::from(super::excecao::ligada_para(conexao)))
    })?;
    conn.create_scalar_function("rustinho_agora", 0, FunctionFlags::SQLITE_UTF8, |_| Ok(tempo::agora()))?;
    // Operação comercial (0.9.15): todas as alterações gravadas na mesma
    // transação recebem o mesmo id (uma venda com itens, pagamentos e
    // movimentos). O id nasce no primeiro uso e acaba no COMMIT ou ROLLBACK;
    // uma gravação fora de transação é uma operação sozinha.
    let operacao: std::sync::Arc<std::sync::Mutex<Option<String>>> = Default::default();
    let atual = operacao.clone();
    conn.create_scalar_function("rustinho_operacao", 0, FunctionFlags::SQLITE_UTF8, move |_| {
        let mut o = atual.lock().unwrap_or_else(|e| e.into_inner());
        Ok(o.get_or_insert_with(tempo::novo_id).clone())
    })?;
    let ao_confirmar = operacao.clone();
    conn.commit_hook(Some(move || {
        *ao_confirmar.lock().unwrap_or_else(|e| e.into_inner()) = None;
        false
    }))?;
    let ao_desfazer = operacao;
    conn.rollback_hook(Some(move || {
        *ao_desfazer.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }))?;
    // História de uma alteração nova: a base e o que ela já conhecia (R-08).
    conn.create_scalar_function("rustinho_historia", 3, deterministica, |ctx| {
        let base: Option<String> = ctx.get(0)?;
        let historia: Option<String> = ctx.get(1)?;
        let base_da_base: Option<String> = ctx.get(2)?;
        Ok(crate::sync::historia_nova(base.as_deref(), historia.as_deref(), base_da_base.as_deref()))
    })?;
    Ok(())
}

/// 7.6 (H09): uma conexão só de leitura com o banco, para a tarefa de leitura
/// (`consulta::Leitor`). Duas travas: aberta só para leitura
/// (`SQLITE_OPEN_READ_ONLY`) e com `query_only`, então nada que passe por ela
/// grava. Espera a vez como as outras (5 s) e tem as funções do Rustinho (a
/// busca usa `normalizar` e `rustinho_conexao`). Em WAL, ela lê o último
/// retrato confirmado sem parar quem grava.
pub fn conexao_de_leitura(caminho: &Path) -> Resultado<Connection> {
    use rusqlite::OpenFlags;
    let conn =
        Connection::open_with_flags(caminho, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    conn.pragma_update(None, "query_only", true)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    registrar_funcoes(&conn)?;
    Ok(conn)
}

/// Aplica as versões da estrutura que ainda não foram aplicadas.
pub(crate) fn migrar(conn: &mut Connection) -> Resultado<()> {
    let versao: usize = conn.query_row("PRAGMA user_version", [], |l| l.get::<_, i64>(0))? as usize;
    if versao > MIGRACOES.len() {
        return Err(erro_da_versao_mais_nova(conn.path().unwrap_or("(sem caminho)"), versao as i64));
    }
    for (i, sql) in MIGRACOES.iter().enumerate().skip(versao) {
        aplicar_migracao(conn, i, sql)?;
    }
    Ok(())
}

/// Roda uma migração numa transação. A que recria tabelas (primeira linha
/// `SEM_CHAVES_ESTRANGEIRAS`) roda com `foreign_keys = OFF` e
/// `legacy_alter_table = ON`: com as chaves ligadas, o DROP TABLE da tabela
/// velha faria um DELETE implícito e o ON DELETE CASCADE apagaria os filhos.
/// `foreign_keys` só muda fora de transação, então é desligado antes e
/// religado depois, em qualquer caminho (deu certo, deu erro ou pânico).
/// Antes do COMMIT confere que nenhuma tabela perdeu ou ganhou registros e
/// que nenhuma referência nova ficou sem par.
fn aplicar_migracao(conn: &mut Connection, i: usize, sql: &str) -> Resultado<()> {
    if !sql.starts_with(SEM_CHAVES_ESTRANGEIRAS) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as i64)?;
        tx.commit()?;
        return Ok(());
    }
    let chaves: i64 = conn.query_row("PRAGMA foreign_keys", [], |l| l.get(0))?;
    let legado: i64 = conn.query_row("PRAGMA legacy_alter_table", [], |l| l.get(0))?;
    conn.pragma_update(None, "foreign_keys", false)?;
    conn.pragma_update(None, "legacy_alter_table", true)?;
    let desligado: i64 = conn.query_row("PRAGMA foreign_keys", [], |l| l.get(0))?;
    let r = if desligado != 0 {
        Ok(Err(Erro::Interno("não deu para desligar as chaves estrangeiras para a migração".into())))
    } else {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| migracao_sem_chaves(conn, i, sql)))
    };
    // Volta como estava, aconteça o que acontecer.
    if !conn.is_autocommit() {
        let _ = conn.execute_batch("ROLLBACK");
    }
    let voltou = conn.pragma_update(None, "legacy_alter_table", legado != 0).and_then(|_| {
        conn.pragma_update(None, "foreign_keys", chaves != 0)?;
        conn.query_row("PRAGMA foreign_keys", [], |l| l.get::<_, i64>(0))
    });
    let r = match r {
        Ok(r) => r,
        Err(panico) => std::panic::resume_unwind(panico),
    };
    match voltou {
        Ok(v) if v == chaves => r,
        Ok(_) | Err(_) => {
            Err(Erro::Interno("as chaves estrangeiras não voltaram a ficar como estavam depois da migração".into()))
        }
    }
}

fn migracao_sem_chaves(conn: &mut Connection, i: usize, sql: &str) -> Resultado<()> {
    let tx = conn.transaction()?;
    let contagens_antes = crate::migracao::contagens(&tx)?;
    let referencias_antes = crate::migracao::referencias(&tx)?;
    tx.execute_batch(sql)?;
    let depois: std::collections::HashMap<String, i64> = crate::migracao::contagens(&tx)?.into_iter().collect();
    for (tabela, n) in &contagens_antes {
        // Tabela recriada com outro nome (a "_nova") não conta; a de nome
        // igual tem de ter os mesmos registros.
        if let Some(m) = depois.get(tabela) {
            if m != n {
                return Err(Erro::Interno(format!(
                    "migração {}: a tabela {tabela} tinha {n} registros e ficaria com {m}; nada foi mudado",
                    i + 1
                )));
            }
        } else if *n > 0 {
            return Err(Erro::Interno(format!(
                "migração {}: a tabela {tabela} ({n} registros) sumiria; nada foi mudado",
                i + 1
            )));
        }
    }
    let referencias_depois = crate::migracao::referencias(&tx)?;
    if referencias_depois != referencias_antes {
        return Err(Erro::Interno(format!(
            "migração {}: mudariam as referências que não batem ({referencias_antes:?} → {referencias_depois:?}); nada foi mudado",
            i + 1
        )));
    }
    tx.pragma_update(None, "user_version", (i + 1) as i64)?;
    #[cfg(any(test, feature = "ancoras-de-teste"))]
    if std::env::var("RUSTINHO_TESTE_MIGRACAO_CAIR").is_ok_and(|v| v == "dentro_da_transacao") {
        std::process::abort();
    }
    tx.commit()?;
    Ok(())
}

/// Confere a estrutura que as migrações recentes deviam deixar (pela
/// definição real no banco, não só por contagens). Usada na conferência
/// depois de atualizar um banco antigo.
pub(crate) fn conferir_estrutura(conn: &Connection) -> Resultado<()> {
    let v: i64 = conn.query_row("PRAGMA user_version", [], |l| l.get(0))?;
    if v < 23 {
        return Ok(());
    }
    let sql: String =
        conn.query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'ordem_servico'", [], |l| {
            l.get(0)
        })?;
    if !sql.contains("'rascunho'") {
        return Err(Erro::Interno("ordem_servico não aceita a situação rascunho".into()));
    }
    let ligacoes: Vec<(String, String, String, String)> = conn
        .prepare("SELECT \"table\", \"from\", \"to\", on_delete FROM pragma_foreign_key_list('ordem_servico_item')")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    if !ligacoes.iter().any(|(t, de, para, ao_apagar)| {
        t == "ordem_servico" && de == "ordem_id" && para == "id" && ao_apagar == "CASCADE"
    }) {
        return Err(Erro::Interno(format!("ordem_servico_item perdeu a ligação com ordem_servico: {ligacoes:?}")));
    }
    for indice in ["ordem_servico_situacao", "ordem_servico_placa", "ordem_servico_venda", "ordem_servico_item_ordem"] {
        let tem: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'index' AND name = ?1",
            [indice],
            |l| l.get(0),
        )?;
        if !tem {
            return Err(Erro::Interno(format!("o índice {indice} sumiu")));
        }
    }
    let tem_nova: bool =
        conn.query_row("SELECT COUNT(*) > 0 FROM sqlite_master WHERE name = 'ordem_servico_nova'", [], |l| l.get(0))?;
    if tem_nova {
        return Err(Erro::Interno("sobrou a tabela ordem_servico_nova".into()));
    }
    let operacao: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM pragma_table_info('alteracao') WHERE name = 'operacao_id'",
        [],
        |l| l.get(0),
    )?;
    let pendencia: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'sync_pendencia'",
        [],
        |l| l.get(0),
    )?;
    if !operacao || !pendencia {
        return Err(Erro::Interno("faltam operacao_id ou sync_pendencia".into()));
    }
    if v >= 24 {
        for tabela in ["produto_gtin", "xml_pendencia_identificacao"] {
            let tem: bool = conn.query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [tabela],
                |l| l.get(0),
            )?;
            if !tem {
                return Err(Erro::Interno(format!("falta a tabela {tabela}")));
            }
        }
    }
    // 0025 (passo 7.5): os índices de desempenho e o nome sem acento gravado.
    if v >= 25 {
        let tem_coluna: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('produto') WHERE name = 'nome_normalizado'",
            [],
            |l| l.get(0),
        )?;
        if !tem_coluna {
            return Err(Erro::Interno("falta a coluna produto.nome_normalizado".into()));
        }
        for indice in ["estoque_movimento_produto_tipo_data", "produto_alteradas_por_ultimo", "produto_texto_de_busca"]
        {
            let tem: bool = conn.query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'index' AND name = ?1",
                [indice],
                |l| l.get(0),
            )?;
            if !tem {
                return Err(Erro::Interno(format!("falta o índice {indice}")));
            }
        }
    }
    // 0026 (protocolo 4, etapa 2): o registro de caixas aprovados e retirados.
    if v >= 26 {
        for tabela in ["caixa_aprovado", "caixa_retirado"] {
            let tem: bool = conn.query_row(
                "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
                [tabela],
                |l| l.get(0),
            )?;
            if !tem {
                return Err(Erro::Interno(format!("falta a tabela {tabela}")));
            }
        }
    }
    // 0027 (R0 da recuperação), 0028 (R1/R2 da recuperação, 0.9.19-dev.1) e 0029
    // (protocolo 4: `dispositivo` na aprovação, I3, e os convites, A6). Checklist §6,
    // item 5, de `docs/MIGRACOES.md` (F-13 da revisão de entrada da dev.2).
    let objetos: &[(i64, &str, &str)] = &[
        (27, "table", "operacao_feita"),
        (27, "index", "operacao_feita_quando"),
        (27, "index", "operacao_feita_abertura"),
        (27, "table", "operacao_em_curso"),
        (27, "table", "programa_abertura"),
        (27, "table", "fechamento_visto"),
        (28, "table", "trabalho"),
        (28, "index", "trabalho_usuario_situacao"),
        (28, "index", "trabalho_unico_chave"),
        (28, "table", "sessao_local"),
        (28, "index", "sessao_local_disp"),
        (29, "table", "p4_convite"),
        (29, "index", "idx_p4_convite_expira"),
        // 0035 (010, a primeira estrutura da Beta): a linha-raiz, os eventos das contas e o registro plano.
        (35, "table", "loja_raiz"),
        (35, "table", "conta_evento"),
        (35, "index", "conta_evento_conta"),
        (35, "table", "caixa_aprovacao"),
        (35, "table", "caixa_retirada"),
        (35, "table", "caixa_retirada_chave"),
        (35, "index", "caixa_retirada_chave_chave"),
        // 0036 (010, fase A, T020): o item `livres` escolhido do registro plano.
        (36, "table", "loja_livres"),
        // 0037 (0.9.20, 016 T075): a marca da peça apagada que tem história.
        (37, "table", "produto_apagado"),
        // 0038 (016 T030, revisão 33 M2): a tabela das pendências foi refeita, e os lotes da importação nasceram.
        (38, "table", "xml_lote"),
        (38, "table", "xml_lote_item"),
        (38, "index", "xml_lote_quando"),
        (38, "index", "xml_lote_item_pendencia"),
        (38, "index", "xml_pendencia_situacao"),
        (38, "index", "xml_pendencia_fornecedor"),
        // 0039 (016 T035): as pendências resolvidas por fornecedor, código e descrição.
        (39, "index", "xml_pendencia_resolvida"),
        // 0041 (T079): o que o corretor aprende com cada pessoa e as escolhas dela.
        (41, "table", "vocabulario_uso"),
        (41, "index", "vocabulario_uso_chave"),
        (41, "index", "vocabulario_uso_documento"),
        (41, "table", "vocabulario_esquecido"),
        (41, "index", "vocabulario_esquecido_chave"),
        (41, "table", "usuario_preferencia"),
        (41, "index", "usuario_preferencia_chave"),
        (42, "table", "trabalho_linhagem"),
        (42, "index", "linhagem_id"),
        (42, "index", "linhagem_raiz"),
    ];
    for (desde, tipo, nome) in objetos {
        if v < *desde {
            continue;
        }
        // 0037 (016 T081 F4): o índice único dos rascunhos foi refeito com outro nome (sem o alvo vazio e sem as
        // linhas da troca); nome novo porque nenhuma migração reaproveita nome. 0040 (016 T096): deixou de ser único
        // (o anotado e o de queda da mesma peça coexistem) e ganhou outro nome.
        let nome = match *nome {
            "trabalho_unico_chave" if v >= 40 => &"trabalho_chave",
            "trabalho_unico_chave" if v >= 37 => &"trabalho_chave_aberta",
            _ => nome,
        };
        let tem: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = ?1 AND name = ?2",
            [tipo, nome],
            |l| l.get(0),
        )?;
        if !tem {
            return Err(Erro::Interno(format!(
                "falta {} {nome}",
                if *tipo == "table" { "a tabela" } else { "o índice" }
            )));
        }
    }
    if v >= 43 {
        conn.prepare("SELECT sem_efeito FROM operacao_feita LIMIT 0")?;
    }
    if v >= 42 {
        conn.prepare("SELECT editado_fora FROM trabalho LIMIT 0")?;
    }
    if v >= 29 {
        let tem_coluna: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('caixa_aprovado') WHERE name = 'dispositivo'",
            [],
            |l| l.get(0),
        )?;
        if !tem_coluna {
            return Err(Erro::Interno("falta a coluna caixa_aprovado.dispositivo".into()));
        }
    }
    if v >= 35 {
        let tem_coluna: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM pragma_table_info('p4_convite') WHERE name = 'autorizacao'",
            [],
            |l| l.get(0),
        )?;
        if !tem_coluna {
            return Err(Erro::Interno("falta a coluna p4_convite.autorizacao".into()));
        }
    }
    // 0038 (016 T030, revisão 33 M2): a tabela refeita aceita 'descartada', tem as colunas novas e não deixou a de
    // passagem para trás.
    if v >= 38 {
        let sql: String = conn.query_row(
            "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'xml_pendencia_identificacao'",
            [],
            |l| l.get(0),
        )?;
        if !sql.contains("'descartada'") {
            return Err(Erro::Interno("xml_pendencia_identificacao não aceita a situação descartada".into()));
        }
        for coluna in ["resolvido_por", "dispositivo", "lote_id", "acao_resolucao", "motivo_descarte"] {
            let tem: bool = conn.query_row(
                "SELECT COUNT(*) > 0 FROM pragma_table_info('xml_pendencia_identificacao') WHERE name = ?1",
                [coluna],
                |l| l.get(0),
            )?;
            if !tem {
                return Err(Erro::Interno(format!("falta a coluna xml_pendencia_identificacao.{coluna}")));
            }
        }
        let sobrou: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master WHERE name = 'xml_pendencia_identificacao_nova'",
            [],
            |l| l.get(0),
        )?;
        if sobrou {
            return Err(Erro::Interno("sobrou a tabela xml_pendencia_identificacao_nova".into()));
        }
    }
    Ok(())
}

/// Só nos testes: leva a estrutura até a versão `ate` (para simular um
/// banco de uma versão antiga do Rustinho).
#[cfg(test)]
pub(crate) fn migrar_ate(conn: &mut Connection, ate: usize) -> Resultado<()> {
    for (i, sql) in MIGRACOES.iter().enumerate().take(ate) {
        aplicar_migracao(conn, i, sql)?;
    }
    Ok(())
}

/// Lê (ou cria na primeira vez) o identificador deste computador.
fn garantir_dispositivo(conn: &Connection) -> Resultado<String> {
    let atual: Option<String> =
        conn.query_row("SELECT valor FROM config WHERE chave = 'dispositivo_id'", [], |l| l.get(0)).optional()?;
    if let Some(id) = atual {
        return Ok(id);
    }
    let id = tempo::novo_id();
    conn.execute("INSERT INTO config (chave, valor) VALUES ('dispositivo_id', ?1)", [&id])?;
    Ok(id)
}

/// Onde o banco fica por padrão:
/// - Linux: `~/.local/share/rustinho/rustinho.db`
/// - Windows: `%LOCALAPPDATA%\Rustinho\rustinho.db`
///
/// A variável de ambiente `RUSTINHO_DADOS` troca a pasta (útil para testes;
/// o app de Android usa para apontar a pasta do aplicativo).
///
/// No Rustinho portátil (veja `portatil`), sempre `dados/` ao lado do
/// executável: nem a pasta de sempre nem `RUSTINHO_DADOS` valem.
pub fn caminho_padrao() -> PathBuf {
    if let Some(raiz) = crate::portatil::raiz() {
        return crate::portatil::caminho_do_banco(raiz);
    }
    let pasta = if let Some(p) = std::env::var_os("RUSTINHO_DADOS").filter(|p| !p.is_empty()) {
        PathBuf::from(p)
    } else if let Some(p) = std::env::var_os("LOCALAPPDATA").filter(|p| cfg!(windows) && !p.is_empty()) {
        PathBuf::from(p).join("Rustinho")
    } else if let Some(p) = std::env::var_os("XDG_DATA_HOME").filter(|p| !p.is_empty()) {
        PathBuf::from(p).join("rustinho")
    } else if let Some(casa) = std::env::var_os("HOME") {
        PathBuf::from(casa).join(".local/share/rustinho")
    } else {
        PathBuf::from("dados")
    };
    pasta.join("rustinho.db")
}

#[cfg(test)]
mod testes {
    use super::*;

    /// Parecer 113, M-4 (T023): as migrações 0029 a 0036 foram publicadas na 0.9.19-dev.2 (que termina na estrutura
    /// 36) e não mudam mais de conteúdo (`docs/MIGRACOES.md`): um complemento vira a 0037. As somas são as do
    /// `v0.9.19-dev.2`, conferidas contra a etiqueta.
    #[test]
    fn t023_as_migracoes_publicadas_na_dev2_nao_mudam() {
        use sha2::{Digest, Sha256};
        let publicadas = [
            (29, "e4867830c61a10bedc0606a5fa1457c75a5b1cda78ac2acea9c1140fc25bf7b9"),
            (30, "e8d2fbe053a73e8fb1444d00cd40e77189d05af57d9c05c7d560645d6922a3c5"),
            (31, "0bb715195e03d70a3f5d16d930947f31279bc54b09f4df9db128cc19cc91ab9c"),
            (32, "9302331803db4186ac567f5fc7f66583a10eae00633e01d1274666495fa60112"),
            (33, "9af089ca4d6a469f3715b9dff20480f0f52f24116d4c2dfb4538a9d664850222"),
            (34, "7d2a560aad7f6e9048a05607e6cc8b1dd79e95486870aa5aa846c6d3d59765a9"),
            (35, "d818613c9bcf513658668427641a612658491a44e84c9b3c59c8f18b32b41f18"),
            (36, "7748c25160a9e9b950be44cbf5e7697824602edcfc7ea876e68588fd778550a2"),
        ];
        for (numero, soma) in publicadas {
            let texto = MIGRACOES[numero - 1];
            let agora: String = Sha256::digest(texto.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
            assert_eq!(agora, soma, "a migração {numero:04} mudou depois de publicada: faça uma 0037");
        }
    }

    fn arquivo_n01(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustinho-n01-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p.join("rustinho.db")
    }

    /// N01: nenhuma estrutura desta linha (0001 a 00NN, como as versões
    /// publicadas deixaram) é recusada pela conferência; e ela é rápida.
    #[test]
    fn n01_todas_as_estruturas_desta_linha_passam() {
        let inicio = std::time::Instant::now();
        for k in 1..=MIGRACOES.len() {
            let db = arquivo_n01(&format!("e{k}"));
            {
                let mut c = Connection::open(&db).unwrap();
                c.pragma_update(None, "foreign_keys", true).unwrap();
                registrar_funcoes(&c).unwrap();
                for (i, sql) in MIGRACOES.iter().enumerate().take(k) {
                    aplicar_migracao(&mut c, i, sql).unwrap();
                }
            }
            conferir_linhagem(&db).unwrap_or_else(|e| panic!("a estrutura {k} desta linha foi recusada: {e}"));
        }
        let novo = arquivo_n01("novo");
        conferir_linhagem(&novo).unwrap();
        drop(Connection::open(&novo).unwrap());
        conferir_linhagem(&novo).expect("arquivo vazio (banco novo) passa");
        eprintln!("N01: {} estruturas conferidas em {:?}", MIGRACOES.len(), inicio.elapsed());
    }

    /// N01: número maior que o desta versão, com tudo o que ela conhece igual,
    /// é de um Rustinho mais novo desta linha (a mensagem continua essa).
    #[test]
    fn n01_banco_de_um_rustinho_mais_novo_desta_linha() {
        let db = arquivo_n01("mais-novo");
        {
            let mut c = Connection::open(&db).unwrap();
            registrar_funcoes(&c).unwrap();
            for (i, sql) in MIGRACOES.iter().enumerate() {
                aplicar_migracao(&mut c, i, sql).unwrap();
            }
            c.execute_batch("CREATE TABLE tabela_de_uma_versao_futura (id TEXT PRIMARY KEY)").unwrap();
            c.pragma_update(None, "user_version", (MIGRACOES.len() + 1) as i64).unwrap();
        }
        let e = conferir_linhagem(&db).unwrap_err().to_string();
        assert!(e.contains("mais nova"), "{e}");
    }

    #[test]
    fn cria_estrutura_e_dispositivo() {
        let banco = Banco::em_memoria().unwrap();
        let versao: i64 = banco.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao as usize, MIGRACOES.len());
        assert_eq!(banco.dispositivo.len(), 36);
        let tabelas: i64 = banco.conn.query_row("SELECT COUNT(*) FROM tabela_preco", [], |l| l.get(0)).unwrap();
        assert_eq!(tabelas, 5);
    }

    /// 010 (T002, M-30 e F7/H12 do desenho da fase B): um banco de estrutura anterior à Beta **com dados** (algum
    /// usuário) é recusado pelo caminho de produção, com o marcador "antes da Beta", e o arquivo fica igual; **sem
    /// dados** (um banco novo da Beta interrompido na primeira abertura), ele continua migrando até a estrutura da Beta.
    /// A `usuario` que não dá para ler conta como "com dados". Um banco novo migra até a 35 e abre de novo.
    #[test]
    fn beta_recusa_o_banco_antigo_com_dados_e_migra_o_sem_dados() {
        let usuario = "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
             VALUES ('u1', 'Dona', 'x', 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'caixa-antigo');";
        for k in [27usize, 28, 34] {
            for caso in ["com dados", "sem dados", "sem a tabela de usuários"] {
                let pasta = std::env::temp_dir().join(format!("rustinho-beta-{k}-{}", tempo::novo_id()));
                std::fs::create_dir_all(&pasta).unwrap();
                let caminho = pasta.join("rustinho.db");
                {
                    let mut c = Connection::open(&caminho).unwrap();
                    registrar_funcoes(&c).unwrap();
                    migrar_ate(&mut c, k).unwrap();
                    match caso {
                        "com dados" => c.execute_batch(usuario).unwrap(),
                        "sem a tabela de usuários" => c.execute_batch("DROP TABLE usuario;").unwrap(),
                        _ => {}
                    }
                }
                let antes = std::fs::read(&caminho).unwrap();
                let r = Banco::abrir(&caminho);
                if caso == "sem dados" {
                    let b = r.unwrap_or_else(|e| panic!("estrutura {k} sem dados: devia migrar: {e}"));
                    let v: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
                    // Migra até a mais nova (a 36 desde a fase A; T020).
                    assert_eq!(v as usize, MIGRACOES.len(), "estrutura {k} sem dados");
                } else {
                    match r {
                        Err(Erro::Validacao { campo: Some(c), mensagem }) => {
                            assert_eq!(c, CAMPO_ANTES_DA_BETA, "estrutura {k} {caso}");
                            assert_eq!(mensagem, TEXTO_ANTES_DA_BETA);
                        }
                        outro => panic!("estrutura {k} {caso}: esperava a recusa antes da Beta: {:?}", outro.err()),
                    }
                    assert_eq!(std::fs::read(&caminho).unwrap(), antes, "estrutura {k} {caso}: o arquivo mudou");
                }
                let _ = std::fs::remove_dir_all(&pasta);
            }
        }
        // O banco novo: migra até a estrutura da Beta e abre de novo.
        let pasta = std::env::temp_dir().join(format!("rustinho-beta-novo-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        drop(Banco::abrir(&caminho).unwrap());
        let b = Banco::abrir(&caminho).expect("o banco novo da Beta abre de novo");
        let v: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(v as usize, MIGRACOES.len());
        assert!(MIGRACOES.len() >= PRIMEIRA_ESTRUTURA_DA_BETA);
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Banco da 0.9.1 (estrutura 9, com a senha do backup em claro e o log
    /// sem "base") abre na 0.9.11 sem perder nada: o primeiro usuário vira
    /// gerente, a senha do backup sai do banco, a troca de dados continua e
    /// reabrir não muda nada.
    #[test]
    fn banco_da_091_abre_sem_perder_nada() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let pasta = std::env::temp_dir().join(format!("rustinho-migracao-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db");
        {
            let mut c = Connection::open(&caminho).unwrap();
            registrar_funcoes(&c).unwrap();
            for (i, sql) in MIGRACOES.iter().take(9).enumerate() {
                let tx = c.transaction().unwrap();
                tx.execute_batch(sql).unwrap();
                tx.pragma_update(None, "user_version", (i + 1) as i64).unwrap();
                tx.commit().unwrap();
            }
            let hash = crate::usuarios::argon2_hash_para_teste("1234");
            c.execute_batch(&format!(
                "INSERT INTO config (chave, valor) VALUES ('dispositivo_id', 'caixa-antigo'), ('loja_nome', 'Loja Antiga'),
                        ('backup_senha', 'segredo-antigo'), ('sync_inicio', 'x');
                 INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
                 VALUES ('u1', 'Dona', '{hash}', 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'caixa-antigo'),
                        ('u2', 'Caixa', '{hash}', 1, '2026-02-01T00:00:00Z', '2026-02-01T00:00:00Z', 'caixa-antigo');
                 INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
                 VALUES ('p1', '1', 'Pastilha', 4000, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'caixa-antigo');
                 INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando)
                 VALUES ('01990000-0000-7000-8000-000000000001', 'produto', '[\"p1\"]', 'gravar', '{{}}', 'caixa-antigo', 'x');"
            ))
            .unwrap();
        }
        let b = Banco::abrir(&caminho).unwrap();
        let versao: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao as usize, MIGRACOES.len());
        assert_eq!(b.dispositivo, "caixa-antigo");
        assert_eq!(crate::config::nome_loja(&b.conn).unwrap(), "Loja Antiga");
        assert!(crate::usuarios::buscar(&b.conn, "u1").unwrap().gerente, "o primeiro vira gerente");
        assert!(!crate::usuarios::buscar(&b.conn, "u2").unwrap().gerente);
        assert!(crate::usuarios::conferir_senha(&b.conn, "u1", "1234").is_ok(), "a senha continua valendo");
        assert!(crate::config::ler(&b.conn, "backup_senha").unwrap().is_none(), "a senha do backup saiu do banco");
        assert_eq!(crate::produtos::ficha(&b.conn, "p1").unwrap().nome, "Pastilha");
        let antigas: i64 =
            b.conn.query_row("SELECT COUNT(*) FROM alteracao WHERE base IS NULL", [], |l| l.get(0)).unwrap();
        assert!(antigas >= 1, "o log antigo continua (sem base)");
        // Mexer depois anota a base.
        b.conn.execute("UPDATE produto SET nome = 'Pastilha nova' WHERE id = 'p1'", []).unwrap();
        let base: Option<String> = b
            .conn
            .query_row(
                "SELECT base FROM alteracao WHERE tabela = 'produto' ORDER BY ordem DESC, id DESC LIMIT 1",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert!(base.is_some());
        assert_eq!(crate::sync::pendencias(&b.conn).unwrap(), 0);
        drop(b);
        // Reabrir: nada muda.
        let b = Banco::abrir(&caminho).unwrap();
        let usuarios: i64 = b.conn.query_row("SELECT COUNT(*) FROM usuario", [], |l| l.get(0)).unwrap();
        assert_eq!(usuarios, 2);
        drop(b);
        std::fs::remove_dir_all(pasta).ok();
    }

    #[test]
    fn reabrir_mantem_dispositivo() {
        let pasta = std::env::temp_dir().join(format!("rustinho-teste-{}", tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let id = Banco::abrir(&caminho).unwrap().dispositivo;
        let de_novo = Banco::abrir(&caminho).unwrap().dispositivo;
        assert_eq!(id, de_novo);
        std::fs::remove_dir_all(pasta).ok();
    }

    /// R5-T11 · R5-1: a migração 16 → 17 preserva os pares e as referências
    /// que já existiam (inclusive as que a regra antiga chamou de
    /// inconsistentes por tempo); a próxima conferência as reavalia só por prova.
    #[test]
    fn r5_t11_migracao_17_preserva_pares_e_referencias() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 16).unwrap();
        c.execute(
            "INSERT INTO sync_par (dispositivo, nome, endereco, cursor) VALUES ('d1', 'Caixa 2', '10.0.0.2:47810', 7)",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde)
             VALUES ('produto_aplicacao', '[\"ap1\"]', 'produto', '[\"x\"]', 'inconsistente', '2020-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
        migrar(&mut c).unwrap();
        let (cursor, completo): (i64, Option<String>) = c
            .query_row("SELECT cursor, completo_em FROM sync_par WHERE dispositivo = 'd1'", [], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert_eq!((cursor, completo), (7, None));
        let (estado, motivo): (String, String) =
            c.query_row("SELECT estado, motivo FROM sync_referencia", [], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
        assert_eq!(
            (estado.as_str(), motivo.as_str()),
            ("esperando", ""),
            "sem prova, deixa de bloquear já na migração"
        );
        let versao: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao as usize, MIGRACOES.len());
    }

    /// T-24 · CA-F3: a migração 18 → 19 preserva os pares e os endereços deles
    /// (que viram o primeiro caminho de cada um).
    #[test]
    fn t24_migracao_19_preserva_pares_e_enderecos() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 18).unwrap();
        c.execute(
            "INSERT INTO sync_par (dispositivo, nome, endereco, cursor, marca) VALUES ('d1', 'Caixa 2', '10.0.0.2:47810', 7, 'm1')",
            [],
        )
        .unwrap();
        c.execute("INSERT INTO sync_par (dispositivo, nome, endereco, cursor) VALUES ('d2', 'Caixa 3', '', 3)", [])
            .unwrap();
        migrar(&mut c).unwrap();
        let (cursor, marca): (i64, String) = c
            .query_row("SELECT cursor, marca FROM sync_par WHERE dispositivo = 'd1'", [], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert_eq!((cursor, marca.as_str()), (7, "m1"), "contador e marca intactos");
        let linhas: Vec<(String, String, i64)> = c
            .prepare("SELECT endereco, dispositivo, digitado FROM sync_endereco")
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            linhas,
            vec![("10.0.0.2:47810".to_string(), "d1".to_string(), 0)],
            "par sem endereço não vira caminho"
        );
        let versao: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao as usize, MIGRACOES.len());
        assert!(MIGRACOES.len() >= 19);
    }
    /// A-27 (PEND-09): a migração 19 → 20 só marca as compras de antes
    /// (`nao_verificada` / `anterior`, D5): nada é apagado nem bloqueado.
    #[test]
    fn a27_migracao_20_marca_as_compras_antigas_sem_bloquear() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 19).unwrap();
        for (id, situacao) in [("c1", "rascunho"), ("c2", "lancada")] {
            c.execute(
                "INSERT INTO compra (id, chave, numero, situacao, xml, criado_em, dispositivo)
                 VALUES (?1, ?1, '1', ?2, '<nfeProc/>', '2026-01-01T00:00:00Z', 'd')",
                [id, situacao],
            )
            .unwrap();
        }
        migrar(&mut c).unwrap();
        let linhas: Vec<(String, String, String, String)> = c
            .prepare("SELECT id, situacao, xml_verificacao, autorizacao FROM compra ORDER BY id")
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(
            linhas,
            vec![
                ("c1".into(), "rascunho".into(), "nao_verificada".into(), "anterior".into()),
                ("c2".into(), "lancada".into(), "nao_verificada".into(), "anterior".into()),
            ]
        );
        assert!(MIGRACOES.len() >= 20);
    }

    /// DRE gerencial: a migração 20 → 21 sugere a classificação das
    /// categorias de fábrica, deixa as criadas pela loja sem classificação e
    /// não inventa competência para as contas que já existiam.
    #[test]
    fn migracao_21_dre_nao_inventa_nada() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 20).unwrap();
        c.execute(
            "INSERT INTO categoria (id, nome, tipo, ordem, atualizado_em) VALUES ('cat-loja', 'Brindes', 'despesa', 99, 'x')",
            [],
        )
        .unwrap();
        c.execute(
            "INSERT INTO conta_pagar (id, categoria_id, descricao, valor, vencimento, criado_em, dispositivo)
             VALUES ('p1', 'cat-aluguel', 'Aluguel', 1000, '2026-10-05', '2026-10-01T00:00:00Z', 'd')",
            [],
        )
        .unwrap();
        migrar(&mut c).unwrap();
        let g = |id: &str| -> Option<String> {
            c.query_row("SELECT dre_grupo FROM categoria WHERE id = ?1", [id], |l| l.get(0)).unwrap()
        };
        assert_eq!(g("cat-aluguel").as_deref(), Some("fixa"));
        assert_eq!(g("cat-fornecedores").as_deref(), Some("estoque"));
        assert_eq!(g("cat-loja"), None, "categoria da loja: sem classificação");
        let comp: Option<String> =
            c.query_row("SELECT competencia FROM conta_pagar WHERE id = 'p1'", [], |l| l.get(0)).unwrap();
        assert_eq!(comp, None);
        let metas: i64 = c.query_row("SELECT COUNT(*) FROM meta", [], |l| l.get(0)).unwrap();
        assert_eq!(metas, 0);
        assert!(MIGRACOES.len() >= 21);
    }

    /// D-14: a migração 21 → 22 só acrescenta colunas (com valor de fábrica):
    /// vendas, recebimentos, devoluções e movimentos que já existiam ficam
    /// iguais e continuam contando no caixa deles como antes.
    #[test]
    fn d14_migracao_22_nao_muda_o_que_existia() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        crate::banco::registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 21).unwrap();
        c.execute_batch(
            "INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, valor_inicial, fechado_em, contado, esperado)
             VALUES ('s1', 'd', 'Caixa 1', '2026-10-01T10:00:00Z', 5000, '2026-10-01T20:00:00Z', 15000, 15000);
             INSERT INTO caixa_movimento (id, sessao_id, tipo, valor, motivo, criado_em)
             VALUES ('m1', 's1', 'sangria', 1000, 'banco', '2026-10-01T12:00:00Z');",
        )
        .unwrap();
        migrar(&mut c).unwrap();
        let (tipo, id): (String, Option<String>) = c
            .query_row("SELECT origem_tipo, origem_id FROM caixa_movimento WHERE id = 'm1'", [], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert_eq!((tipo.as_str(), id), ("", None));
        let esperado: i64 = c.query_row("SELECT esperado FROM caixa_sessao WHERE id = 's1'", [], |l| l.get(0)).unwrap();
        assert_eq!(esperado, 15000);
        for (t, col) in [
            ("venda", "cancelado_apos_fechar"),
            ("recebimento", "estornado_apos_fechar"),
            ("devolucao", "desfeita_apos_fechar"),
        ] {
            let n: i64 = c
                .query_row(&format!("SELECT COUNT(*) FROM pragma_table_info('{t}') WHERE name = '{col}'"), [], |l| {
                    l.get(0)
                })
                .unwrap();
            assert_eq!(n, 1, "{t}.{col}");
        }
        // A 0.9.15 acrescentou a 0023 e a 0.9.18 acrescentou a 0024; a
        // dev.3.3, a 0025 (passo 7.5: índices e busca), a 0026 (registro de
        // caixas do protocolo 4, etapa 2) e a 0027 (R0 e QT-1b: a operação já
        // feita e o aviso de fechamento inesperado). Números provisórios (MIG-1 (a)).
        // A 0.9.19 (etapa 3) acrescentou a 0032 (as regras de ST com a fonte) e a 0033 (a nota fiscal).
        // A Beta: a 0035 (a fase B) e a 0036 (a fase A, o item `livres`; T020).
        // A 0.9.20 (016): a 0037 (T075, a peça apagada; a T076 acrescenta o caixa da loja na mesma) e a 0038 (T030, as
        // pendências do XML com quem resolveu e os lotes que se desfazem) e a 0039 (T035, o índice das resolvidas).
        // A 0040 (T092, análise 37): o rascunho sabe que a operação dele foi concluída. A 0041 (T079): o vocabulário e
        // as escolhas do corretor.
        assert_eq!(MIGRACOES.len(), 43);
    }

    /// 016 (T030, N-37, R1.32, D3): a migração das pendências da importação de XML. Com 1.000 pendências na estrutura
    /// 37, ela refaz a tabela (o CHECK novo aceita `'descartada'`) sem perder nem mudar nada: a mesma contagem e os
    /// mesmos valores em cada coluna de antes; os dois índices ficam com as mesmas colunas; as colunas novas nascem
    /// vazias; `xml_lote` e `xml_lote_item` nascem vazias; nenhuma tabela de passagem sobra; rodar de novo não muda
    /// nada. Mutantes: M-40 (sem `'descartada'` no CHECK) e M-41 (sem um dos índices).
    #[test]
    fn n37_migracao_das_pendencias_xml_refaz_a_tabela_sem_perder_nada() {
        use rusqlite::types::Value;
        const TABELA: &str = "xml_pendencia_identificacao";
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 37).unwrap();
        // 1.000 pendências com valores diferentes em todas as 39 colunas (um quarto já resolvida, algumas com NULL).
        // Revisão 33, M1: fornecedor_id e produto_id (as duas com chave estrangeira) também vêm preenchidos, apontando
        // para pessoas e peças de verdade, para que a cópia que as perdesse reprove aqui.
        c.execute_batch(
            "INSERT INTO pessoa (id, codigo, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('f1', 'F1', 'Fornecedor um', 'x', 'x', 'd'), ('f2', 'F2', 'Fornecedor dois', 'x', 'x', 'd');
             INSERT INTO produto (id, codigo, nome, criado_em, atualizado_em, dispositivo)
             VALUES ('pr1', 'P1', 'Pastilha', 'x', 'x', 'd'), ('pr2', 'P2', 'Disco', 'x', 'x', 'd');
             WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1000)
             INSERT INTO xml_pendencia_identificacao (
                 id, fornecedor_documento, fornecedor_nome, chave_nfe, numero_nfe, emissao_nfe, codigo_fornecedor,
                 codigo_compacto, gtin_comercial, origem_comercial, gtin_tributavel, origem_tributavel, gtins_json,
                 descricao, descricao_compacta, ncm, cest, cfop, unidade, origem_mercadoria, origem_fiscal, cst_icms,
                 cst_pis, quantidade, valor_unitario, valor_produtos, frete, seguro, desconto, outras, ipi, icms_st,
                 motivo, candidatos_json, situacao, criado_em, resolvido_em, fornecedor_id, produto_id)
             SELECT printf('p%04d', i), printf('%014d', i % 37), 'Fornecedor ' || (i % 37), printf('chave%d', i),
                    i, '2026-12-' || (1 + i % 28), 'COD-' || i, 'cod' || i, printf('789%010d', i), 'cEAN',
                    printf('790%010d', i), 'cEANTrib', '[\"' || i || '\"]', 'Peça número ' || i, 'peca numero ' || i,
                    '8708' || (i % 10000), '01.' || i, '5102', 'UN', i % 9, i % 3, '00', '01', 1000 * i, 37 * i,
                    370 * i, i % 7, i % 5, i % 11, i % 13, i % 17, i % 19, 'motivo ' || i, '[]',
                    CASE WHEN i % 4 = 0 THEN 'resolvida' ELSE 'pendente' END, printf('2026-12-10T%02d:00', i % 24),
                    CASE WHEN i % 4 = 0 THEN '2026-12-11' END,
                    CASE i % 3 WHEN 0 THEN 'f1' WHEN 1 THEN 'f2' END,
                    CASE i % 4 WHEN 0 THEN 'pr1' WHEN 1 THEN 'pr2' END
               FROM n;",
        )
        .unwrap();
        let ligadas: (i64, i64) = c
            .query_row("SELECT COUNT(fornecedor_id), COUNT(produto_id) FROM xml_pendencia_identificacao", [], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert!(ligadas.0 > 600 && ligadas.1 > 400, "o teste precisa de pendências ligadas: {ligadas:?}");
        let colunas = |c: &Connection, t: &str| -> Vec<String> {
            c.prepare(&format!("SELECT name FROM pragma_table_info('{t}') ORDER BY cid"))
                .unwrap()
                .query_map([], |l| l.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let de_antes = colunas(&c, TABELA);
        assert_eq!(de_antes.len(), 39, "a tabela da 0024 tem 39 colunas");
        let linhas = |c: &Connection| -> Vec<Vec<Value>> {
            let sql = format!("SELECT {} FROM {TABELA} ORDER BY id", de_antes.join(", "));
            let mut st = c.prepare(&sql).unwrap();
            let n = de_antes.len();
            st.query_map([], |l| (0..n).map(|i| l.get::<_, Value>(i)).collect::<Result<Vec<_>, _>>())
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let indices = |c: &Connection| -> Vec<(String, String)> {
            c.prepare(
                "SELECT il.name, (SELECT group_concat(name, ',') FROM pragma_index_info(il.name))
                   FROM pragma_index_list(?1) il WHERE il.origin = 'c' ORDER BY il.name",
            )
            .unwrap()
            .query_map([TABELA], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
        };
        // Revisão 33, B1: a forma de cada coluna (tipo, NOT NULL, padrão, chave) e as chaves estrangeiras, além do nome.
        let forma = |c: &Connection| -> Vec<(String, String, i64, Option<String>, i64)> {
            c.prepare(&format!(
                "SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info('{TABELA}') ORDER BY cid"
            ))
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
        };
        let estrangeiras = |c: &Connection| -> Vec<(String, String, String, String, String)> {
            c.prepare(&format!(
                "SELECT \"table\", \"from\", \"to\", on_update, on_delete FROM pragma_foreign_key_list('{TABELA}')
                  ORDER BY \"from\""
            ))
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
        };
        let forma_antes = forma(&c);
        let estrangeiras_antes = estrangeiras(&c);
        assert_eq!(estrangeiras_antes.len(), 2, "a 0024 liga fornecedor_id e produto_id");
        let antes = linhas(&c);
        let indices_antes = indices(&c);
        assert_eq!(antes.len(), 1000);
        assert_eq!(
            indices_antes,
            [
                ("xml_pendencia_fornecedor".to_string(), "fornecedor_documento,codigo_compacto".to_string()),
                ("xml_pendencia_situacao".to_string(), "situacao,criado_em".to_string()),
            ]
        );
        let contagens_antes = crate::migracao::contagens(&c).unwrap();

        migrar(&mut c).unwrap();
        let versao: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert!(versao >= 38, "a estrutura ficou na {versao}: falta a migração das pendências (T030)");

        // A mesma contagem e os mesmos valores, coluna por coluna; os índices com as mesmas colunas, mais o da 0039
        // (T035: as pendências resolvidas por fornecedor, código e descrição).
        let mut indices_antes = indices_antes;
        indices_antes.push((
            "xml_pendencia_resolvida".to_string(),
            "fornecedor_id,situacao,codigo_compacto,descricao_compacta".to_string(),
        ));
        indices_antes.sort();
        assert_eq!(linhas(&c), antes, "a migração mudou algum valor das pendências");
        assert_eq!(indices(&c), indices_antes, "um índice das pendências sumiu ou mudou (M-41)");
        let depois: std::collections::HashMap<String, i64> =
            crate::migracao::contagens(&c).unwrap().into_iter().collect();
        for (t, n) in &contagens_antes {
            assert_eq!(depois.get(t), Some(n), "{t} mudou de contagem");
        }
        // As colunas novas (D3), no fim e vazias.
        let novas = ["resolvido_por", "dispositivo", "lote_id", "acao_resolucao", "motivo_descarte"];
        let agora = colunas(&c, TABELA);
        assert_eq!(&agora[..de_antes.len()], &de_antes[..], "as colunas de antes mudaram de ordem");
        assert_eq!(&agora[de_antes.len()..], &novas[..]);
        assert_eq!(
            &forma(&c)[..de_antes.len()],
            &forma_antes[..],
            "tipo, NOT NULL, padrão ou chave de uma coluna mudou"
        );
        assert_eq!(estrangeiras(&c), estrangeiras_antes, "as chaves estrangeiras das pendências mudaram");
        for col in novas {
            let cheias: i64 = c
                .query_row(&format!("SELECT COUNT(*) FROM {TABELA} WHERE {col} IS NOT NULL AND {col} <> ''"), [], |l| {
                    l.get(0)
                })
                .unwrap();
            assert_eq!(cheias, 0, "{col} nasce vazia");
        }
        // As tabelas novas, vazias; nenhuma tabela de passagem sobra.
        assert_eq!(depois.get("xml_lote"), Some(&0));
        assert_eq!(depois.get("xml_lote_item"), Some(&0));
        let sobra: i64 = c
            .query_row("SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'xml_pendencia_identificacao_%'", [], |l| {
                l.get(0)
            })
            .unwrap();
        assert_eq!(sobra, 0, "sobrou tabela de passagem");
        conferir_estrutura(&c).unwrap();

        // O CHECK: aceita 'descartada' (M-40) e continua recusando o que não existe.
        c.execute(
            &format!("UPDATE {TABELA} SET situacao = 'descartada', motivo_descarte = 'x' WHERE id = 'p0001'"),
            [],
        )
        .expect("o CHECK novo aceita 'descartada' (M-40)");
        let recusa = c.execute(&format!("UPDATE {TABELA} SET situacao = 'outra' WHERE id = 'p0002'"), []);
        assert!(recusa.is_err(), "o CHECK aceitou uma situação que não existe");
        c.execute(&format!("UPDATE {TABELA} SET situacao = 'pendente', motivo_descarte = '' WHERE id = 'p0001'"), [])
            .unwrap();

        // Rodar de novo não muda nada.
        migrar(&mut c).unwrap();
        let versao2: i64 = c.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        assert_eq!(versao2, versao);
        assert_eq!(linhas(&c), antes);
        assert_eq!(indices(&c), indices_antes);
    }

    /// 016 (T030, revisão 33 M2): a conferência da estrutura acusa um banco na 38 ou depois a que falte o que a 0038
    /// e a 0039 criaram (cada tabela, cada índice e cada coluna nova das pendências) ou que aceite só as situações
    /// antigas. Antes da M2, `conferir_estrutura` não olhava nada da 0038 e passava com tudo isso faltando.
    #[test]
    fn t030_r33_m2_conferir_estrutura_olha_a_0038() {
        let novo = || {
            let mut c = Connection::open_in_memory().unwrap();
            registrar_funcoes(&c).unwrap();
            migrar(&mut c).unwrap();
            conferir_estrutura(&c).expect("a estrutura completa passa");
            c
        };
        for (objeto, tipo) in [
            ("xml_lote_item", "TABLE"),
            ("xml_lote", "TABLE"),
            ("xml_lote_quando", "INDEX"),
            ("xml_lote_item_pendencia", "INDEX"),
            ("xml_pendencia_situacao", "INDEX"),
            ("xml_pendencia_fornecedor", "INDEX"),
            ("xml_pendencia_resolvida", "INDEX"),
        ] {
            let c = novo();
            c.execute_batch(&format!("DROP {tipo} {objeto};")).unwrap();
            assert!(conferir_estrutura(&c).is_err(), "a conferência não viu que faltava {objeto}");
        }
        for coluna in ["resolvido_por", "dispositivo", "lote_id", "acao_resolucao", "motivo_descarte"] {
            let c = novo();
            c.execute_batch(&format!("ALTER TABLE xml_pendencia_identificacao DROP COLUMN {coluna};")).unwrap();
            assert!(conferir_estrutura(&c).is_err(), "a conferência não viu que faltava a coluna {coluna}");
        }
        let c = novo();
        c.execute_batch("CREATE TABLE xml_pendencia_identificacao_nova (id TEXT);").unwrap();
        assert!(conferir_estrutura(&c).is_err(), "a conferência não viu a tabela de passagem que sobrou");
    }

    /// Protocolo 4, etapa 2: a migração 25 → 26 só cria o registro de caixas
    /// aprovados e retirados, vazio; nenhuma tabela que existia ganha ou perde
    /// registros. E um banco na estrutura 25 (e um na 24, dev.3.1 a dev.3.3,
    /// que passa pela 0025 do passo 7.5 e pela 0026) abre pelo caminho de
    /// sempre (cópia, conferência, atualização) sem cair no modo seguro. (Na
    /// frente-p4, bbeac46, era a migração 23 → 24; na preparação `prod-p4` e
    /// na integração, a 24 → 25.)
    #[test]
    fn p4_migracao_26_cria_o_registro_de_caixas_sem_mexer_no_resto() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let semear = |c: &Connection| {
            c.execute_batch(
                "INSERT INTO config (chave, valor) VALUES ('dispositivo_id', 'caixa-dev32'),
                        ('loja_nome', 'Loja dev.3.2'), ('loja_id', 'loja-dev32');
                 INSERT INTO sync_par (dispositivo, nome, endereco, cursor)
                 VALUES ('d2', 'Caixa 2', '10.0.0.2:47810', 5);",
            )
            .unwrap();
        };
        let novas = ["caixa_aprovado", "caixa_retirado"];
        for estrutura in [25, 24] {
            // A migração sozinha (em memória).
            let mut c = Connection::open_in_memory().unwrap();
            c.pragma_update(None, "foreign_keys", true).unwrap();
            registrar_funcoes(&c).unwrap();
            migrar_ate(&mut c, estrutura).unwrap();
            semear(&c);
            let antes = crate::migracao::contagens(&c).unwrap();
            assert!(
                antes.iter().all(|(t, _)| !novas.contains(&t.as_str())),
                "as tabelas ainda não existem na {estrutura}"
            );
            migrar(&mut c).unwrap();
            let depois: std::collections::HashMap<String, i64> =
                crate::migracao::contagens(&c).unwrap().into_iter().collect();
            for (t, n) in &antes {
                assert_eq!(depois.get(t), Some(n), "{t} (da estrutura {estrutura})");
            }
            for t in novas {
                assert_eq!(depois.get(t), Some(&0), "{t} criada vazia");
            }
            let colunas = |t: &str| -> Vec<String> {
                c.prepare(&format!("SELECT name FROM pragma_table_info('{t}') ORDER BY cid"))
                    .unwrap()
                    .query_map([], |l| l.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap()
            };
            assert_eq!(
                colunas("caixa_aprovado"),
                [
                    "chave",
                    "aprovador",
                    "chave_troca",
                    "loja_id",
                    "nome",
                    "gerente",
                    "aprovado_em",
                    "assinatura",
                    "dispositivo",
                ]
            );
            assert_eq!(
                colunas("caixa_retirado"),
                ["chave", "retirador", "loja_id", "motivo", "gerente", "retirado_em", "assinatura"]
            );
            assert_eq!(
                colunas("p4_convite"),
                [
                    "id",
                    "loja_id",
                    "segredo_hash",
                    "segredo_ativo",
                    "codigo_pedido",
                    "nome_caixa",
                    "gerente",
                    "criado_em",
                    "expira_em",
                    "usado_em",
                    "chave_aprovada",
                    // 010 (a 0035): a autorização da loja para este caixa atender.
                    "autorizacao",
                ]
            );
            conferir_estrutura(&c).unwrap();
            assert!(MIGRACOES.len() >= 26);
            // Um arquivo na estrutura anterior de verdade, aberto pelo caminho de sempre.
            let pasta = std::env::temp_dir().join(format!("rustinho-migracao-26-{estrutura}-{}", tempo::novo_id()));
            std::fs::create_dir_all(&pasta).unwrap();
            let caminho = pasta.join("rustinho.db");
            {
                let mut c = Connection::open(&caminho).unwrap();
                registrar_funcoes(&c).unwrap();
                migrar_ate(&mut c, estrutura).unwrap();
                semear(&c);
            }
            let b = Banco::abrir(&caminho).unwrap();
            assert!(!b.em_modo_seguro());
            let versao: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
            assert_eq!(versao as usize, MIGRACOES.len());
            assert_eq!(b.dispositivo, "caixa-dev32");
            // T006b (P5): a `loja::id` é só a da linha-raiz; aqui a migração só preserva a `config` como estava.
            assert_eq!(crate::config::ler(&b.conn, "loja_id").unwrap().as_deref(), Some("loja-dev32"));
            let cursor: i64 =
                b.conn.query_row("SELECT cursor FROM sync_par WHERE dispositivo = 'd2'", [], |l| l.get(0)).unwrap();
            assert_eq!(cursor, 5);
            for t in novas {
                let n: i64 = b.conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap();
                assert_eq!(n, 0, "{t}");
            }
            drop(b);
            std::fs::remove_dir_all(pasta).ok();
        }
    }

    /// Protocolo 4, etapa 2 (checklist das migrações, item 6: restaurar um
    /// backup antigo): um backup feito numa estrutura anterior à 0026 (a 25 e
    /// a 24, dev.3.1 a dev.3.3) restaura num Rustinho com a 0026. O banco do
    /// backup volta inteiro, é atualizado na hora (o registro de caixas nasce
    /// vazio) e abre de novo sem cair no modo seguro.
    #[test]
    fn p4_backup_de_estrutura_anterior_restaura_e_atualiza_para_a_26() {
        let _vez = crate::backup::testes::um_por_vez();
        // 010 (T002 e T005): a maquinaria das estruturas antigas, sob a guarda (a Beta recusa a cópia de antes dela).
        let _antigas = estruturas_antigas_neste_teste();
        for estrutura in [25, 24] {
            let pasta = std::env::temp_dir().join(format!("rustinho-p4-backup{estrutura}-{}", tempo::novo_id()));
            let antigo = pasta.join("antigo").join("rustinho.db");
            let atual = pasta.join("atual").join("rustinho.db");
            std::fs::create_dir_all(antigo.parent().unwrap()).unwrap();
            {
                let mut c = Connection::open(&antigo).unwrap();
                registrar_funcoes(&c).unwrap();
                migrar_ate(&mut c, estrutura).unwrap();
                c.execute_batch(
                    "INSERT INTO config (chave, valor) VALUES ('dispositivo_id', 'caixa-do-backup'),
                            ('loja_nome', 'Loja do backup 24'), ('loja_id', 'loja-24');
                     INSERT INTO sync_par (dispositivo, nome, endereco, cursor)
                     VALUES ('d2', 'Caixa 2', '10.0.0.2:47810', 7);",
                )
                .unwrap();
            }
            let feito = crate::backup::fazer(&antigo, false).unwrap();
            let mut b = Banco::abrir(&atual).unwrap();
            let info = crate::backup::restaurar(&mut b.conn, Some(&atual), &feito.arquivo, false, "").unwrap();
            assert_eq!(info.estrutura as usize, estrutura, "o backup é da estrutura {estrutura}");
            let versao: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
            assert_eq!(versao as usize, MIGRACOES.len(), "atualizado na restauração");
            conferir_estrutura(&b.conn).unwrap();
            assert_eq!(crate::config::nome_loja(&b.conn).unwrap(), "Loja do backup 24");
            for t in ["caixa_aprovado", "caixa_retirado"] {
                let n: i64 = b.conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap();
                assert_eq!(n, 0, "{t} nasce vazia");
            }
            drop(b);
            let b = Banco::abrir(&atual).unwrap();
            assert!(!b.em_modo_seguro(), "{:?}", b.defeito);
            assert_eq!(crate::config::nome_loja(&b.conn).unwrap(), "Loja do backup 24");
            drop(b);
            std::fs::remove_dir_all(pasta).ok();
        }
    }

    // ------------------------------------------------------------------
    // Passo 7.5: a migração 0025 (índices e busca normalizada).
    // ------------------------------------------------------------------

    /// Uma loja na estrutura 24 (dev.3.1 a dev.3.3, como a versão anterior
    /// grava): loja, caixa, a gerente Ana (senha 1234) com a chave do backup,
    /// a troca de dados ligada (os gatilhos e o log), e peças com acento e
    /// maiúsculas, com estoque.
    fn loja_v24(pasta: &Path) -> PathBuf {
        let db = pasta.join("rustinho.db");
        let mut c = Connection::open(&db).unwrap();
        c.pragma_update(None, "journal_mode", "WAL").unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 24).unwrap();
        crate::config::gravar(&c, "dispositivo_id", "caixa-v24").unwrap();
        crate::config::gravar(&c, "loja_nome", "Loja v24").unwrap();
        crate::config::gravar(&c, "caixa_nome", "Caixa 1").unwrap();
        crate::sync::criar_gatilhos(&c).unwrap();
        crate::config::gravar(&c, "sync_inicio", "2026-11-01T00:00:00Z").unwrap();
        let u = crate::usuarios::criar(&c, "caixa-v24", "Ana", "1234", true).unwrap();
        crate::usuarios::definir_gerente(&c, &u.id, true).unwrap();
        for (i, nome) in ["Óleo 5W30 sintético", "ÁGUA destilada", "pastilha FRAS-LE", "Correia 8PK 1515", "Ácido"]
            .iter()
            .enumerate()
        {
            c.execute(
                "INSERT INTO produto (id, codigo, nome, busca, codigos, custo, criado_em, atualizado_em, dispositivo)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1000, '2026-10-01T10:00:00Z', '2026-10-01T10:00:00Z', 'caixa-v24')",
                rusqlite::params![
                    format!("p{i}"),
                    format!("{}", 100 + i),
                    nome,
                    crate::texto::normalizar(nome),
                    format!(" {} ", 100 + i)
                ],
            )
            .unwrap();
            c.execute(
                "INSERT INTO estoque_movimento (id, produto_id, quantidade, tipo, dispositivo, criado_em)
                 VALUES (?1, ?2, 5000, 'inicial', 'caixa-v24', '2026-10-01T10:00:00Z')",
                [format!("m{i}"), format!("p{i}")],
            )
            .unwrap();
        }
        c.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
        db
    }

    /// As tabelas da loja que a 0025 não pode mudar, com as colunas que elas
    /// têm na estrutura 24: tabela → linhas (em ordem de rowid, como texto).
    const TABELAS_DA_LOJA: &[&str] =
        &["produto", "produto_preco", "estoque_movimento", "produto_gtin", "usuario", "pessoa", "alteracao"];

    fn conteudo(c: &Connection, colunas: &BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
        colunas
            .iter()
            .map(|(t, cols)| {
                let lista = cols.iter().map(|x| format!("quote(\"{x}\")")).collect::<Vec<_>>().join(" || '|' || ");
                let linhas: Vec<String> = c
                    .prepare(&format!("SELECT {lista} FROM \"{t}\" ORDER BY rowid"))
                    .unwrap()
                    .query_map([], |l| l.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                (t.clone(), linhas)
            })
            .collect()
    }

    fn colunas_de(c: &Connection) -> BTreeMap<String, Vec<String>> {
        TABELAS_DA_LOJA
            .iter()
            .map(|t| {
                let cols: Vec<String> = c
                    .prepare(&format!("SELECT name FROM pragma_table_info('{t}') ORDER BY cid"))
                    .unwrap()
                    .query_map([], |l| l.get(0))
                    .unwrap()
                    .collect::<Result<_, _>>()
                    .unwrap();
                (t.to_string(), cols)
            })
            .collect()
    }

    /// F-13 (revisão de entrada da dev.2): `conferir_estrutura` acusa a falta do que
    /// as migrações 0027 a 0029 deixam (checklist §6, item 5, de `docs/MIGRACOES.md`).
    #[test]
    fn f13_conferir_estrutura_acusa_o_que_falta_das_migracoes_27_a_29() {
        let falta = |sql: &str| {
            let b = Banco::abrir(&pasta_75("f13").join("rustinho.db")).unwrap();
            conferir_estrutura(&b.conn).expect("banco novo completo passa");
            b.conn.execute_batch(sql).unwrap();
            conferir_estrutura(&b.conn).is_err()
        };
        assert!(falta("DROP TABLE p4_convite;"), "0029: a tabela dos convites");
        assert!(falta("DROP INDEX idx_p4_convite_expira;"), "0029: o índice dos convites");
        assert!(
            falta("ALTER TABLE caixa_aprovado DROP COLUMN dispositivo;"),
            "0029: a coluna dispositivo da aprovação (I3)"
        );
        assert!(falta("DROP TABLE sessao_local;"), "0028");
        assert!(falta("DROP INDEX trabalho_chave;"), "0028, refeito na 0037 e na 0040");
        assert!(falta("DROP TABLE operacao_em_curso;"), "0027");
    }

    fn pasta_75(nome: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("rustinho-m25-{nome}-{}", tempo::novo_id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    /// Passo 7.5: a migração 24 → 25 não muda nada do que existia. Um banco
    /// na estrutura 24 abre pelo caminho de sempre (cópia conferida e
    /// atualização, até a 26: a 0026 do protocolo 4 vem depois), sem modo
    /// seguro; as tabelas da loja ficam com os mesmos
    /// registros e os mesmos valores nas colunas que já existiam; e o log da
    /// troca de dados não ganha nada (o que a 0025 grava não é alteração da
    /// loja e não vai para os outros caixas).
    ///
    /// Menos as colunas derivadas da peça (`busca`, `codigos`): a loja de teste
    /// já trocava dados antes da 5.2 (tem a marca `sync_inicio`, sem a
    /// `sync_inicio:produto_gtin`), e a primeira abertura com a 5.2 as refaz
    /// (R-1). Elas ficam as que o dono grava (refazer de novo não muda nada).
    #[test]
    fn m25_nao_muda_o_que_existia() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let pasta = pasta_75("igual");
        let db = loja_v24(&pasta);
        let (colunas, antes) = {
            let c = Connection::open(&db).unwrap();
            let colunas = sem_as_derivadas(colunas_de(&c));
            let antes = conteudo(&c, &colunas);
            (colunas, antes)
        };
        assert!(antes["alteracao"].len() > 5, "a loja de teste tem log da troca");
        let b = Banco::abrir(&db).unwrap();
        assert!(!b.em_modo_seguro(), "{:?}", b.defeito);
        let v: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        // A estrutura final é a da última migração (integração: a 0027 do QT-1 veio depois da 0026).
        assert_eq!(v, MIGRACOES.len() as i64);
        conferir_estrutura(&b.conn).unwrap();
        let depois = conteudo(&b.conn, &colunas);
        for t in TABELAS_DA_LOJA {
            assert_eq!(antes[*t], depois[*t], "a tabela {t} mudou com a 0025");
        }
        nome_normalizado_preenchido(&b.conn);
        let derivadas = |c: &Connection| -> Vec<(String, String)> {
            c.prepare("SELECT busca, codigos FROM produto ORDER BY rowid")
                .unwrap()
                .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let ao_abrir = derivadas(&b.conn);
        crate::catalogo::codigos::refazer_todos_os_indices(&b.conn).unwrap();
        assert_eq!(derivadas(&b.conn), ao_abrir, "a primeira abertura com a 5.2 não refez o índice (R-1)");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// As colunas de cada tabela, menos as derivadas (`dados::esquema::COLUNAS`).
    fn sem_as_derivadas(mut colunas: BTreeMap<String, Vec<String>>) -> BTreeMap<String, Vec<String>> {
        use crate::dados::esquema::{ClasseDaColuna, COLUNAS};
        for (t, cols) in colunas.iter_mut() {
            cols.retain(|c| {
                !COLUNAS.iter().any(|x| x.tabela == t && x.nome == c && matches!(x.classe, ClasseDaColuna::Derivada(_)))
            });
        }
        colunas
    }

    /// B04: a 0025 preenche o nome sem acento de todas as peças que já
    /// existiam com o mesmo `normalizar` do programa.
    fn nome_normalizado_preenchido(c: &Connection) {
        let pecas: Vec<(String, String)> = c
            .prepare("SELECT nome, nome_normalizado FROM produto ORDER BY rowid")
            .unwrap()
            .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(pecas.len(), 5);
        for (nome, normalizado) in pecas {
            assert_eq!(normalizado, crate::texto::normalizar(&nome), "{nome}");
        }
    }

    /// Repete enquanto outro teste estiver fazendo backup (a vez é uma só no
    /// programa inteiro, como na tela).
    fn na_vez<T>(mut f: impl FnMut() -> Resultado<T>) -> T {
        for _ in 0..1200 {
            match f() {
                Err(e) if e.to_string().contains("em andamento") => {
                    std::thread::sleep(std::time::Duration::from_millis(50))
                }
                r => return r.unwrap(),
            }
        }
        panic!("o backup ficou ocupado por um minuto")
    }

    /// Passo 7.5: um backup feito na estrutura 24 (antes da atualização)
    /// restaura num Rustinho com a 0025: o banco do backup volta inteiro e é
    /// atualizado para a 26 (a 0026 do protocolo 4 vem depois) pelo caminho
    /// da restauração, sem gravar nada no log da troca de dados.
    ///
    /// Menos as colunas derivadas da peça (`busca`, `codigos`): a restauração
    /// as refaz (N-I1; o backup pode ser de antes da 5.2, com o índice velho).
    /// Elas ficam as que o dono grava (refazer de novo não muda nada).
    #[test]
    fn m25_backup_da_estrutura_24_restaura_e_atualiza() {
        // 010 (T002): a maquinaria de estruturas antigas, que a Beta recusa (a recusa tem os testes dela).
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let _vez = crate::backup::testes::um_por_vez();
        let pasta = pasta_75("backup");
        let db = loja_v24(&pasta);
        let (colunas, antes) = {
            let c = Connection::open(&db).unwrap();
            let colunas = sem_as_derivadas(colunas_de(&c));
            (colunas.clone(), conteudo(&c, &colunas))
        };
        let feito = na_vez(|| crate::backup::fazer(&db, false));
        let mut b = Banco::abrir(&db).unwrap();
        // Depois do backup e da atualização, a loja muda.
        b.conn.execute("UPDATE produto SET nome = 'Outro nome' WHERE id = 'p0'", []).unwrap();
        b.conn.execute("DELETE FROM estoque_movimento WHERE id = 'm1'", []).unwrap();
        na_vez(|| crate::backup::restaurar(&mut b.conn, Some(&db), &feito.arquivo, false, "1234"));
        let v: i64 = b.conn.query_row("PRAGMA user_version", [], |l| l.get(0)).unwrap();
        // A estrutura final é a da última migração (integração: a 0027 do QT-1 veio depois da 0026).
        assert_eq!(v, MIGRACOES.len() as i64);
        conferir_estrutura(&b.conn).unwrap();
        let depois = conteudo(&b.conn, &colunas);
        for t in ["produto", "produto_preco", "estoque_movimento", "produto_gtin", "pessoa"] {
            assert_eq!(antes[t], depois[t], "a tabela {t} não voltou igual ao backup");
        }
        let do_log =
            |c: &[String]| c.iter().filter(|l| l.contains("'produto'") || l.contains("'estoque_movimento'")).count();
        assert_eq!(do_log(&antes["alteracao"]), do_log(&depois["alteracao"]), "o log da troca ganhou registros");
        nome_normalizado_preenchido(&b.conn);
        let derivadas = |c: &Connection| -> Vec<(String, String)> {
            c.prepare("SELECT busca, codigos FROM produto ORDER BY rowid")
                .unwrap()
                .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let restauradas = derivadas(&b.conn);
        crate::catalogo::codigos::refazer_todos_os_indices(&b.conn).unwrap();
        assert_eq!(derivadas(&b.conn), restauradas, "a restauração não refez o índice (N-I1)");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
    }
}
