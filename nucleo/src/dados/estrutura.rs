//! Estrutura, migrações SQLite e verificações do arquivo do banco.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusqlite::{Connection, OpenFlags, OptionalExtension};

use crate::erro::{Erro, Resultado};
use crate::tempo;

/// Arquivo ao lado do banco que diz "restauração pela metade" (D-08).
pub fn marca_da_restauracao(caminho_db: &Path) -> PathBuf {
    let mut nome = caminho_db.as_os_str().to_owned();
    nome.push(".restaurando");
    PathBuf::from(nome)
}

/// Uma restauração de backup trocou este banco e não terminou (a marca ao
/// lado dele, D-08): até ela terminar ao abrir, a troca de dados não usa o
/// banco e nada é gravado nele (0.9.18).
pub fn restauracao_pela_metade(caminho: &Path) -> bool {
    marca_da_restauracao(caminho).exists()
}

/// O motivo, para a tela e para a troca de dados.
pub const RESTAURACAO_PELA_METADE: &str = "O backup foi copiado, mas a restauração não terminou. Feche e abra o \
     Rustinho: ela termina ao abrir. Até lá nada é gravado e a troca de dados fica parada.";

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
    include_str!("../migracoes/0044_precos_e_tabelas.sql"),
    include_str!("../migracoes/0045_lembranca_da_tela.sql"),
    include_str!("../migracoes/0046_precos_na_troca.sql"),
    include_str!("../migracoes/0047_avisos_e_rascunhos.sql"),
    include_str!("../migracoes/0048_uso_das_contas.sql"),
    include_str!("../migracoes/0049_devolucao_cheques.sql"),
    include_str!("../migracoes/0050_senha_usuario.sql"),
    include_str!("../migracoes/0051_nomes_usuario.sql"),
    include_str!("../migracoes/0052_vinculo_usuario.sql"),
    include_str!("../migracoes/0053_entregas.sql"),
    include_str!("../migracoes/0054_repasse.sql"),
    include_str!("../migracoes/0055_conferencias.sql"),
    include_str!("../migracoes/0056_laya.sql"),
    include_str!("../migracoes/0057_taxa_usuario.sql"),
];

/// Nos testes: o mesmo banco, na estrutura `n` de verdade (a das migrações até ela), com o que cabe nela.
#[cfg(test)]
pub(crate) fn refazer_na_estrutura(caminho: &Path, n: usize) {
    let novo = caminho.with_extension("na-estrutura-antiga");
    let mut c = Connection::open(&novo).unwrap();
    registrar_funcoes(&c).unwrap();
    migrar_ate(&mut c, n).unwrap();
    c.pragma_update(None, "foreign_keys", false).unwrap();
    c.execute("ATTACH ?1 AS atual", [caminho.to_str().unwrap()]).unwrap();
    let ler = |sql: &str| -> Vec<(String, String)> {
        let mut l = c.prepare(sql).unwrap();
        let linhas = l.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
        linhas.collect::<Result<_, _>>().unwrap()
    };
    // Sem os gatilhos, que registrariam a cópia como mudança; eles voltam no fim.
    let gatilhos = ler("SELECT name, sql FROM main.sqlite_master WHERE type='trigger'");
    for (nome, _) in &gatilhos {
        c.execute_batch(&format!("DROP TRIGGER main.\"{nome}\"")).unwrap();
    }
    let tabelas = ler("SELECT name, (SELECT group_concat('\"'||a.name||'\"') FROM pragma_table_info(m.name,'main') a
                                      JOIN pragma_table_info(m.name,'atual') b ON b.name=a.name)
                         FROM main.sqlite_master m WHERE type='table' AND name NOT LIKE 'sqlite_%'
                          AND name IN (SELECT name FROM atual.sqlite_master WHERE type='table')");
    for (nome, colunas) in &tabelas {
        c.execute_batch(&format!(
            "DELETE FROM main.\"{nome}\"; INSERT INTO main.\"{nome}\" ({colunas}) SELECT {colunas} FROM atual.\"{nome}\""
        ))
        .unwrap();
    }
    for (_, sql) in &gatilhos {
        c.execute_batch(sql).unwrap();
    }
    c.execute_batch("DETACH atual").unwrap();
    c.close().unwrap();
    for sobra in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sobra}", caminho.display()));
    }
    std::fs::rename(&novo, caminho).unwrap();
}

/// 010 (M-30, doc 23 v15 §4.1): a primeira estrutura da 0.9.19 Beta. Um banco de estrutura anterior **com dados** (algum
/// usuário) é recusado antes de qualquer migração: a Beta é só para lojas novas e não converte lojas antigas. Sem dados
/// (um banco novo da Beta interrompido na primeira abertura), ele continua migrando (F7 do desenho da fase B).
///
/// 0.9.20 (projeto de peças e preços; decisão do proprietário de 19/12/2026: enquanto o Rustinho é experimental, os
/// bancos antigos não são convertidos): era a 35 e passou a ser a 44, a primeira em que a peça guarda se acompanha as
/// tabelas de preço. Num banco anterior não dá para saber quais preços foram mudados à mão. A loja antiga continua
/// intacta: ela é guardada ao lado, sem mudança (`servico::loja_antiga`).
pub const PRIMEIRA_ESTRUTURA_DA_BETA: usize = 44;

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
/// por isso. A comparação não inclui os gatilhos da troca criados ao abrir
/// nem os de situação de orçamento da estrutura 0055.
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

/// A estrutura `real` pode ser uma versão seguinte da `esperada`: cada tabela continua lá, com todas as colunas que tinha.
/// Uma versão nova acrescenta colunas e troca índices; por isso não se exige a forma igual.
fn continua(esperada: &Forma, real: &Forma) -> bool {
    esperada.iter().filter(|((tipo, _), _)| tipo == "table").all(|(chave, colunas)| {
        real.get(chave).is_some_and(|r| {
            let tem: std::collections::HashSet<&str> = r.split(';').collect();
            colunas.split(';').all(|c| tem.contains(c))
        })
    })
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
/// Número maior que o desta versão: se o banco tem todas as tabelas e colunas
/// que esta versão conhece, é de um Rustinho mais novo desta linha ("versão
/// mais nova"); senão, é de outra linha.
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
            if continua(&e, &real) {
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
pub(super) fn conferir_ao_abrir(conn: &Connection, caminho: &Path) -> Option<String> {
    conferir_com(conn, caminho, "quick_check")
}

/// Na estrutura atual, a conferência geral pode informar "ok" mesmo com
/// defeito na lista de páginas livres. Conferir o esquema explicitamente
/// também no modo completo e nas cópias, sem dispensar o exame geral.
fn resultado_da_conferencia(conn: &Connection, pragma: &str) -> rusqlite::Result<String> {
    // Todas as provas precisam enxergar o mesmo instante, inclusive durante
    // uma gravação em WAL. Respeitar a transação já aberta por quem chamou.
    if !conn.is_autocommit() {
        return conferir_na_leitura(conn, pragma);
    }
    let leitura = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Deferred)?;
    let resultado = conferir_na_leitura(&leitura, pragma)?;
    leitura.commit()?;
    Ok(resultado)
}

fn conferir_na_leitura(conn: &Connection, pragma: &str) -> rusqlite::Result<String> {
    let geral: String = conn.query_row(&format!("PRAGMA {pragma}"), [], |l| l.get(0))?;
    if geral != "ok" {
        return Ok(geral);
    }
    let esquema: String = conn.query_row("PRAGMA main.quick_check(sqlite_schema)", [], |l| l.get(0))?;
    if esquema != "ok" {
        return Ok(esquema);
    }
    // Uma visão na primeira posição pode tornar a prova geral parcial no SQLite.
    // Para o formato do Rustinho (sem auto_vacuum), cada página é de uma árvore,
    // está livre ou é reservada ao bloqueio em 1 GiB. Medir na mesma leitura.
    let soltas: i64 = conn
        .query_row(
            "SELECT page_count - freelist_count - usadas - (page_count > 1073741824 / page_size)
           FROM (SELECT COALESCE(SUM(pageno),0) AS usadas FROM temp.dbstat('main',1))
           CROSS JOIN pragma_page_count CROSS JOIN pragma_freelist_count
           CROSS JOIN pragma_page_size CROSS JOIN pragma_auto_vacuum
          WHERE auto_vacuum = 0",
            [],
            |l| l.get(0),
        )
        .optional()?
        .unwrap_or(0);
    if soltas != 0 {
        return Ok(format!("Páginas sem referência na conferência do banco ({soltas})"));
    }
    Ok(esquema)
}

/// A conferência (`quick_check` ou `integrity_check`, a completa), anotando o
/// defeito deste banco (veja `defeito`).
fn conferir_com(conn: &Connection, caminho: &Path, pragma: &str) -> Option<String> {
    let r = resultado_da_conferencia(conn, pragma).unwrap_or_else(|e| format!("não deu para conferir: {e}"));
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

/// Confere a integridade de uma conexão (`quick_check`). Erro com o resumo.
pub fn conferir_integridade(conn: &Connection) -> Resultado<()> {
    let r = resultado_da_conferencia(conn, "quick_check")?;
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
    // A entrega da ordem preserva os acentos e ignora espaços e maiúsculas.
    // O lower do SQLite só converte as letras ASCII.
    conn.create_scalar_function("rustinho_nome_avulso", 1, deterministica, |ctx| {
        Ok(crate::texto::limpar(&ctx.get::<String>(0)?).to_lowercase())
    })?;
    // 016 (T035, D11): o código e a descrição na forma compacta, os mesmos de `texto::compactar` (a coluna
    // "pendentes" de Compras e o filtro "Prontas para lançar" usam o estado efetivo dos itens, como `itens_banco`).
    conn.create_scalar_function("rustinho_compactar", 1, deterministica, |ctx| {
        let t: Option<String> = ctx.get(0)?;
        Ok(t.map(|t| crate::texto::compactar(&t)).unwrap_or_default())
    })?;
    // A lista de compras e o Painel seguem a mesma regra da nota aberta.
    conn.create_scalar_function("rustinho_conserto", 1, deterministica, |ctx| {
        Ok(crate::compras::cfop::conserto(&ctx.get::<String>(0)?))
    })?;
    // O índice guarda a grafia da ficha. Expandir só a chave procurada nas buscas pontuais.
    conn.create_scalar_function("rustinho_formas_gtin", 1, deterministica, |ctx| {
        let codigo: String = ctx.get(0)?;
        Ok(serde_json::json!(crate::gtin::formas(&codigo)).to_string())
    })?;
    conn.create_scalar_function("rustinho_chave_gtin", 1, deterministica, |ctx| {
        Ok(crate::gtin::chave(&ctx.get::<String>(0)?))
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
    // Numa transação com muitos cadastros que não dependem uns dos outros, cada um é uma operação (`operacao_inteira`).
    let acabou = operacao.clone();
    conn.create_scalar_function("rustinho_operacao_acabou", 0, FunctionFlags::SQLITE_UTF8, move |_| {
        *acabou.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(1)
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
        Ok(crate::troca::historia::historia_nova(base.as_deref(), historia.as_deref(), base_da_base.as_deref()))
    })?;
    Ok(())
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
pub(super) fn aplicar_migracao(conn: &mut Connection, i: usize, sql: &str) -> Resultado<()> {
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
    let contagens_antes = contagens(&tx)?;
    let referencias_antes = referencias(&tx)?;
    tx.execute_batch(sql)?;
    let depois: std::collections::HashMap<String, i64> = contagens(&tx)?.into_iter().collect();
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
    let referencias_depois = referencias(&tx)?;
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
        // 0045 (024 T002): a lembrança da tela.
        (45, "table", "lembranca_tela"),
        // 0047 (024 T004 e T005): o que cada pessoa dispensou e o motivo do descarte ainda não confirmado.
        (47, "table", "aviso_dispensado"),
        (47, "table", "trabalho_motivo"),
        // 0048: o uso das contas de operador.
        (48, "table", "conta_uso"),
        (49, "index", "cheque_da_devolucao"),
        (49, "index", "parcela_da_devolucao"),
        (49, "index", "auditoria_recentes"),
        (55, "table", "repasse_desfeito"),
        (55, "table", "escolha_deposito"),
        (55, "table", "escolha_estorno"),
        (55, "table", "ordem_acerto"),
        (55, "table", "escolha_acerto"),
        (55, "table", "repasse_cheque"),
        // 0056 (025): o que o Laya aprende com o uso.
        (56, "table", "laya_escolha"),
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
    // 0044 (0.9.20, projeto de peças e preços): o preço pode ficar vazio, a peça guarda se acompanha as tabelas e a
    // tabela tem o lucro dos serviços; a de passagem não fica para trás.
    if v >= 44 {
        conn.prepare("SELECT protegido, geracao FROM produto_preco LIMIT 0")?;
        conn.prepare("SELECT lucro_servico FROM tabela_preco LIMIT 0")?;
        let obrigatorio: bool = conn.query_row(
            "SELECT \"notnull\" FROM pragma_table_info('produto_preco') WHERE name = 'preco'",
            [],
            |l| l.get(0),
        )?;
        if obrigatorio {
            return Err(Erro::Interno("produto_preco.preco não aceita ficar vazio".into()));
        }
        let ao_apagar: Option<String> = conn
            .query_row(
                "SELECT on_delete FROM pragma_foreign_key_list('produto_preco') WHERE \"table\" = 'produto'",
                [],
                |l| l.get(0),
            )
            .optional()?;
        if ao_apagar.as_deref() != Some("CASCADE") {
            return Err(Erro::Interno("produto_preco perdeu a ligação com produto".into()));
        }
        let sobrou: bool =
            conn.query_row("SELECT COUNT(*) > 0 FROM sqlite_master WHERE name = 'produto_preco_nova'", [], |l| {
                l.get(0)
            })?;
        if sobrou {
            return Err(Erro::Interno("sobrou a tabela produto_preco_nova".into()));
        }
    }
    // 0046 (etapa B): a versão do preço e a parte da mudança inteira, no registro e no que espera; a de passagem não fica.
    if v >= 46 {
        conn.prepare("SELECT precedencia, grupo_posicao, grupo_total FROM alteracao LIMIT 0")?;
        conn.prepare("SELECT precedencia, grupo_posicao, grupo_total, esquema FROM sync_pendencia LIMIT 0")?;
        for (nome, existe) in
            [("alteracao_preco", true), ("sync_pendencia_grupo", true), ("sync_pendencia_nova", false)]
        {
            let tem: bool =
                conn.query_row("SELECT COUNT(*) > 0 FROM sqlite_master WHERE name = ?1", [nome], |l| l.get(0))?;
            if tem != existe {
                return Err(Erro::Interno(format!(
                    "{} {nome}",
                    if existe { "falta o índice" } else { "sobrou a tabela" }
                )));
            }
        }
    }
    if v >= 55 {
        conn.prepare("SELECT retorno_carteira,caixa_repasse,uso_repasse FROM cheque LIMIT 0")?;
        conn.prepare("SELECT escolha_deposito_id,antes_da_escolha FROM pagamento LIMIT 0")?;
        conn.prepare("SELECT id FROM escolha_deposito_anulada LIMIT 0")?;
        conn.prepare("SELECT escolha_deposito_id FROM movimento_conta LIMIT 0")?;
        conn.prepare("SELECT vendas_antes_da_troca FROM ordem_servico LIMIT 0")?;
        conn.prepare("SELECT produto_id,id FROM contagem_atual LIMIT 0")?;
        conn.prepare("SELECT cheque_id FROM deposito_a_conferir LIMIT 0")?;
        conn.prepare("SELECT pagamento_id,entrada_id,destino,valor FROM entrada_estorno_pagamento LIMIT 0")?;
        conn.prepare("SELECT pagamento_id,entrada_id,usuario_id,data,quando FROM saida_estorno_repetido LIMIT 0")?;
        conn.prepare("SELECT primeiro,segundo FROM comissao_sobreposta LIMIT 0")?;
        conn.prepare("SELECT ordem_id,passou,outro_cliente,desconto FROM ordem_entrega_a_mais LIMIT 0")?;
        conn.prepare(
            "SELECT id,ordem_id,valor,forma,vale_id,usuario_id,dispositivo,quando,caixa_nome,
                     situacao,conferido_em,conferido_por,escolha_id FROM ordem_acerto LIMIT 0",
        )?;
        conn.prepare("SELECT id,ordem_id,acerto_id,rodada FROM escolha_acerto_anulada LIMIT 0")?;
        conn.prepare("SELECT id,ordem_id FROM escolha_acerto_incompleta LIMIT 0")?;
        conn.prepare("SELECT id,acerto_id,decisao,quando,usuario_id,vale_id FROM escolha_acerto_vigente LIMIT 0")?;
        conn.prepare("SELECT escolha_acerto_id FROM vale LIMIT 0")?;
    }
    if v >= 57 {
        conn.prepare("SELECT comissao_em FROM usuario LIMIT 0")?;
    }
    if v >= 54 {
        conn.prepare("SELECT saldo,fornecedor_id,repasse_id FROM credito_fornecedor LIMIT 0")?;
    }
    if v >= 53 {
        conn.prepare("SELECT base_comissao FROM devolucao_item LIMIT 0")?;
        conn.prepare("SELECT falta FROM encomenda_saldo LIMIT 0")?;
        conn.prepare("SELECT id,quantidade FROM ordem_encomenda LIMIT 0")?;
        conn.prepare("SELECT ordem_id,ordem_entrega,ordem_desconto FROM venda LIMIT 0")?;
    }
    if v >= 52 {
        conn.prepare("SELECT anterior,principal FROM usuario_vinculo LIMIT 0")?;
    }
    if v >= 51 {
        conn.prepare("SELECT nome_origem FROM usuario LIMIT 0")?;
    }
    if v >= 50 {
        conn.prepare("SELECT senha_em FROM usuario LIMIT 0")?;
    }
    if v >= 49 {
        conn.prepare("SELECT devolucao_id FROM cheque LIMIT 0")?;
        conn.prepare("SELECT cheque, diferenca FROM devolucao LIMIT 0")?;
        conn.prepare("SELECT devolucao_id FROM conta_receber LIMIT 0")?;
    }
    if v >= 48 {
        conn.prepare("SELECT visto_em FROM conta_uso LIMIT 0")?;
        conn.prepare("SELECT relogio_ms FROM sync_par LIMIT 0")?;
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

/// Quantos registros cada tabela tem (as tabelas do Rustinho).
pub(crate) fn contagens(conn: &Connection) -> Resultado<Vec<(String, i64)>> {
    let tabelas: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?
        .query_map([], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::new();
    for t in tabelas {
        let n: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM \"{}\"", t.replace('"', "")), [], |l| l.get(0))?;
        lista.push((t, n));
    }
    Ok(lista)
}

/// Referências que não batem, agrupadas por (tabela, tabela que falta).
pub(crate) fn referencias(conn: &Connection) -> Resultado<Vec<(String, String, i64)>> {
    Ok(conn
        .prepare("SELECT \"table\", parent, COUNT(*) FROM pragma_foreign_key_check GROUP BY 1, 2 ORDER BY 1, 2")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?)
}
