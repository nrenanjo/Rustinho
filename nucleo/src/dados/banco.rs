//! Abertura do banco de dados SQLite e atualização da sua estrutura.

use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};

use crate::dados::estrutura::{conferir_ao_abrir, conferir_linhagem};
use crate::erro::{Erro, Resultado};
use crate::tempo;

#[cfg(any(test, feature = "ancoras-de-teste"))]
pub use crate::dados::estrutura::estruturas_antigas_neste_teste;
pub(crate) use crate::dados::estrutura::migrar;
#[cfg(test)]
pub(crate) use crate::dados::estrutura::{conferir_estrutura, migrar_ate};
pub use crate::dados::estrutura::{
    conferir_integridade, defeito, e_de_antes_da_beta, registrar_funcoes, versao_da_estrutura, CAMPO_ANTES_DA_BETA,
    CAMPO_VERSAO_MAIS_NOVA, PRIMEIRA_ESTRUTURA_DA_BETA, TEXTO_ANTES_DA_BETA, TEXTO_OUTRA_LINHA, TEXTO_VERSAO_MAIS_NOVA,
};
pub use crate::dados::estrutura::{restauracao_pela_metade, RESTAURACAO_PELA_METADE};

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
        crate::usuarios::datar_senhas_antigas(&conn)?;
        // FIS-P6 (0.9.19, etapa 3): as regras de ST que vêm com o programa (uma vez por versão do catálogo).
        // B6 da R1: um erro aqui não impede abrir o banco (a venda não para por causa do catálogo): fica anotado, nada
        // do catálogo é gravado (a transação se desfaz) e a próxima abertura tenta de novo.
        {
            let tx = conn.transaction()?;
            match crate::sync::sem_registrar_dizendo(&tx, crate::fiscal::carregar_regras_do_programa) {
                Ok((_, true)) => tx.commit()?,
                // O comum: as regras desta versão já estão no banco. Nada a confirmar no disco.
                Ok((_, false)) => tx.rollback()?,
                Err(e) => {
                    drop(tx);
                    crate::registro::anotar(&format!("regras de ST do programa: não aplicadas nesta abertura: {e}"));
                }
            }
        }
        crate::backup::limpar_chave_antiga(&conn)?;
        // Códigos das peças: arquivo ao lado do banco, distribuidor e
        // peças com código a definir (veja `atribuicao`).
        crate::atribuicao::preparar(&mut conn, computador.as_deref())?;
        // 010 (T018; desenho A §8.2, B-17): o passo único ao abrir (a `usuario` fica igual ao estado das contas; o
        // banco que veio da B ganha o marcador no lugar do resumo da senha do gerente).
        // O estado vem da memória (presa ao resumo do registro, B-4); a gravação, numa transação só (regra C5: quem
        // abre a transação é o banco, e o domínio a recebe).
        if let Some(estado) = crate::troca::protocolo4::acao::estado_em_memoria(&conn)? {
            let tx = conn.transaction()?;
            // Antes de reconstruir, registrar só um recuo. A referência da
            // abertura normal acompanha a gravação da sessão no serviço.
            crate::cadastros::sem_uso::relogio::proteger_recuo(&tx)?;
            crate::troca::protocolo4::guardado::refazer_usuarios(&tx, &estado)?;
            tx.commit()?;
        }
        // 0.9.20 (peças e preços, etapa B): as alterações guardadas antes de atualizar o Rustinho são recebidas de novo.
        crate::sync::receber_de_novo(&mut conn)?;
        // 010 (T005 P3, E7): o `loja::garantir_ao_abrir` saiu: não se cria loja sem senha. A loja nasce só na criação
        // (`loja::criar_da_beta`), com a chave dela.
        Ok(Banco { conn, dispositivo, caminho, defeito: None })
    }
}

/// A3: a gravação foi recusada porque o banco está só para leitura (modo seguro)?
pub fn erro_de_somente_leitura(e: &Erro) -> bool {
    matches!(e, Erro::Banco(rusqlite::Error::SqliteFailure(f, _)) if f.code == rusqlite::ErrorCode::ReadOnly)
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
    use crate::dados::estrutura::{aplicar_migracao, MIGRACOES};
    use std::collections::BTreeMap;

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

    /// O SQLite é montado sem o contador de memória (`.cargo/config.toml`). Com ele, cada pedaço de memória passa por uma
    /// trava única do programa: os bancos abertos ao mesmo tempo esperavam uns pelos outros, e a conexão entre caixas
    /// vencia o prazo só abrindo o banco. Reprova se a opção se perder em algum jeito de montar (também no Windows).
    #[test]
    fn o_sqlite_nao_conta_a_memoria() {
        let conn = Connection::open_in_memory().unwrap();
        let mut c = conn.prepare("SELECT compile_options FROM pragma_compile_options").unwrap();
        let opcoes: Vec<String> = c.query_map([], |l| l.get(0)).unwrap().map(|o| o.unwrap()).collect();
        assert!(opcoes.iter().any(|o| o.strip_prefix("DEFAULT_MEMSTATUS=") == Some("0")), "{opcoes:?}");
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

    #[test]
    fn dad12_ao_abrir_sem_usuarios_nao_leva_credenciais_para_a_copia() {
        let pasta = std::env::temp_dir().join(format!("rustinho-dad12-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("teste.db");
        {
            let b = Banco::abrir(&caminho).unwrap();
            for chave in ["backup_senha", "backup_chave", "caixa_nome"] {
                crate::config::gravar(&b.conn, chave, "amostra").unwrap();
            }
        }
        let b = Banco::abrir(&caminho).unwrap();
        for chave in ["backup_senha", "backup_chave"] {
            assert!(crate::config::ler(&b.conn, chave).unwrap().is_none(), "sobrou {chave}");
        }
        assert_eq!(crate::config::ler(&b.conn, "caixa_nome").unwrap().as_deref(), Some("amostra"));
        let foto = pasta.join("copia.db");
        b.conn.execute("VACUUM INTO ?1", [foto.display().to_string()]).unwrap();
        let c = Connection::open_with_flags(&foto, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let vazou: bool = c
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM alteracao WHERE tabela='config' AND dados IS NOT NULL
             AND chave IN (json_array('backup_senha'),json_array('backup_chave')))",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert!(!vazou, "o histórico da cópia contém credenciais");
    }

    /// 010 (T002, M-30 e F7/H12 do desenho da fase B): um banco de estrutura anterior à Beta **com dados** (algum
    /// usuário) é recusado pelo caminho de produção, com o marcador "antes da Beta", e o arquivo fica igual; **sem
    /// dados** (um banco novo da Beta interrompido na primeira abertura), ele continua migrando até a estrutura da Beta.
    /// A `usuario` que não dá para ler conta como "com dados". Um banco novo migra até a 35 e abre de novo.
    #[test]
    fn beta_recusa_o_banco_antigo_com_dados_e_migra_o_sem_dados() {
        let usuario = "INSERT INTO usuario (id, nome, senha_hash, ativo, criado_em, atualizado_em, dispositivo)
             VALUES ('u1', 'Dona', 'x', 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z', 'caixa-antigo');";
        // A 43 é a da 0.9.20-dev.2: desde a 44 ela também é de antes (veja `PRIMEIRA_ESTRUTURA_DA_BETA`).
        for k in [27usize, 28, 34, 35, 43] {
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

    #[test]
    fn senha_unica_migracao_do_caixa_busca_primeira_aparicao_da_senha() {
        let caminho = arquivo_n01("senha-antiga");
        let id = "operador-sintetico";
        {
            let mut c = Connection::open(&caminho).unwrap();
            registrar_funcoes(&c).unwrap();
            crate::dados::estrutura::migrar_ate(&mut c, 49).unwrap();
            garantir_dispositivo(&c).unwrap();
            crate::sync::criar_gatilhos(&c).unwrap();
            crate::sync::registrar_existentes(&c).unwrap();
            let hash = crate::usuarios::argon2_hash_para_teste("teste-1234");
            c.execute(
                "INSERT INTO usuario (id,nome,senha_hash,ativo,criado_em,atualizado_em,dispositivo)
                       VALUES (?1,'Caio',?2,1,'2026-01-01','2026-01-01','local')",
                rusqlite::params![id, hash],
            )
            .unwrap();
            c.execute("UPDATE alteracao SET quando='2026-01-01T00:00:00Z' WHERE tabela='usuario'", []).unwrap();
            c.execute("UPDATE usuario SET nome = 'Caio Centro' WHERE id=?1", [id]).unwrap();
        }
        for _ in 0..2 {
            let b = Banco::abrir(&caminho).unwrap();
            let em: i64 = b.conn.query_row("SELECT senha_em FROM usuario WHERE id=?1", [id], |l| l.get(0)).unwrap();
            assert_eq!(em, 1767225600000000);
            assert_eq!(crate::usuarios::conferir_senha(&b.conn, id, "teste-1234").unwrap().nome, "Caio Centro");
        }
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
            ("venda", "ordem_entrega"),
            ("pagamento", "repasse_id"),
            ("compra_item", "pendencia_inicial"),
            ("estoque_movimento", "contagens_anteriores"),
            ("caixa_sessao", "repasses_desfeitos_em_aberto"),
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
        // as escolhas do corretor. A 0044: a peça que acompanha as tabelas de preço e o lucro dos serviços.
        // A 0045: a lembrança da tela (024 T002). A 0046: os preços na troca entre os caixas. A 0047: os avisos
        // dispensados e o motivo do descarte ainda não confirmado (024 T004 e T005). A 0048: o uso das contas de operador.
        // A 0049 liga o cheque devolvido ao cliente e a dívida da diferença.
        // 0050 separa o instante da senha das demais mudanças do cadastro.
        // 0051 conserva o nome original e 0052 projeta os vínculos entre cadastros.
        // 0053 guarda as entregas, 0054 o repasse, e 0055 as conferências após a troca.
        // 0056 guarda o que o Laya aprende. 0057 separa o instante da taxa de comissão.
        assert_eq!(MIGRACOES.len(), 57);
    }

    /// 0.9.20 (peças e preços): a 0044 refaz a `produto_preco` sem perder nem mudar nenhum preço. Acompanha as tabelas
    /// só a peça em que todo lucro gravado é o sugerido; na dúvida, fica protegida. O preço passa a poder ficar vazio,
    /// e apagar a peça continua apagando os preços dela.
    #[test]
    fn migracao_0044_conserva_os_precos_e_protege_na_duvida() {
        let mut c = Connection::open_in_memory().unwrap();
        c.pragma_update(None, "foreign_keys", true).unwrap();
        registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 43).unwrap();
        c.execute_batch(
            "UPDATE tabela_preco SET lucro_padrao = 6000 WHERE numero = 2;
             INSERT INTO produto (id, codigo, nome, custo, criado_em, atualizado_em, dispositivo)
             VALUES ('segue', '1', 'A', 1000, '', '', 'd'), ('uma', '2', 'B', 1000, '', '', 'd'), ('sem', '3', 'C', 0, '', '', 'd');
             INSERT INTO produto_preco (produto_id, tabela, preco, lucro)
             VALUES ('segue', 1, 2000, 10000), ('segue', 2, 1600, 6000), ('uma', 1, 2000, 10000), ('uma', 2, 1599, 5990),
                    ('sem', 1, 3000, NULL);",
        )
        .unwrap();
        let ler = |c: &Connection, colunas: &str| -> Vec<String> {
            c.prepare(&format!("SELECT {colunas} FROM produto_preco ORDER BY produto_id, tabela"))
                .unwrap()
                .query_map([], |l| l.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap()
        };
        let valores = "produto_id || tabela || ':' || preco || ':' || ifnull(lucro, '-')";
        let antes = ler(&c, valores);
        migrar(&mut c).unwrap();
        assert_eq!(ler(&c, valores), antes, "nenhum preço mudou");
        assert_eq!(
            ler(&c, "produto_id || tabela || protegido || geracao"),
            ["segue100", "segue200", "sem110", "uma110", "uma210"],
            "protegidas: a de um lucro diferente (as duas linhas) e a sem lucro"
        );
        crate::dados::estrutura::conferir_estrutura(&c).unwrap();
        let servico: Option<i64> =
            c.query_row("SELECT max(lucro_servico) FROM tabela_preco", [], |l| l.get(0)).unwrap();
        assert_eq!(servico, None, "o lucro dos serviços começa vazio");
        c.execute("INSERT INTO produto_preco (produto_id, tabela, preco) VALUES ('sem', 2, NULL)", []).unwrap();
        c.execute("DELETE FROM produto WHERE id = 'sem'", []).unwrap();
        let sobrou: i64 =
            c.query_row("SELECT COUNT(*) FROM produto_preco WHERE produto_id = 'sem'", [], |l| l.get(0)).unwrap();
        assert_eq!(sobrou, 0);
        let ligadas: i64 = c.query_row("PRAGMA foreign_keys", [], |l| l.get(0)).unwrap();
        assert_eq!(ligadas, 1, "as chaves estrangeiras voltaram a valer");
    }

    /// 0.9.20 (etapa B): a 0046 não muda qual versão de cada preço vale (nem se a que valia não é a protegida), e o que
    /// estava guardado sem aplicar continua igual, na mesma ordem, para ser recebido de novo.
    #[test]
    fn migracao_0046_conserva_a_versao_que_vale_e_o_que_esta_guardado() {
        let mut c = Connection::open_in_memory().unwrap();
        registrar_funcoes(&c).unwrap();
        migrar_ate(&mut c, 45).unwrap();
        c.execute_batch(
            r#"INSERT INTO alteracao (id, tabela, chave, operacao, dados, dispositivo, quando, ordem, compactada) VALUES
             ('a1', 'produto_preco', '["p",1]', 'gravar', '{"geracao":0,"protegido":1}', 'd', '', 1, 0),
             ('a2', 'produto_preco', '["p",1]', 'gravar', '{"geracao":0,"protegido":0}', 'd', '', 2, 0),
             ('b1', 'produto_preco', '["p",2]', 'gravar', '{"geracao":3,"protegido":0}', 'd', '', 1, 0),
             ('b2', 'produto_preco', '["p",2]', 'apagar', NULL, 'd', '', 2, 0),
             ('c1', 'produto_preco', '["p",3]', 'gravar', '{"preco":100}', 'd', '', 1, 0),
             ('d1', 'produto', '["p"]', 'gravar', '{"geracao":9,"protegido":1}', 'd', '', 1, 0);
             INSERT INTO sync_pendencia (lado, par, alteracao_id, tabela, dados, motivo, detalhe, estado, tentativas, criado_em, atualizado_em)
             VALUES ('recebida', '', 'z', 'produto', '{}', 'invalida', 'texto', 'pendente', 4, '2', '2'),
                    ('nao_enviada', 'x', 'a', 'produto', NULL, 'incompativel_esquema', '', 'arquivada_manual', 0, '1', '1');"#,
        )
        .unwrap();
        let ler = |c: &Connection, sql: &str| -> Vec<String> {
            c.prepare(sql).unwrap().query_map([], |l| l.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
        };
        let guardadas =
            "SELECT concat_ws('|', lado, par, alteracao_id, tabela, dados, motivo, detalhe, estado, tentativas,
                                criado_em) FROM sync_pendencia ORDER BY rowid";
        let antes = ler(&c, guardadas);
        migrar(&mut c).unwrap();
        crate::dados::estrutura::conferir_estrutura(&c).unwrap();
        assert_eq!((ler(&c, guardadas), antes.len()), (antes, 2));
        assert_eq!(ler(&c, "SELECT DISTINCT CAST(esquema AS TEXT) FROM sync_pendencia"), ["0"]);
        assert_eq!(
            ler(&c, "SELECT id || ':' || precedencia FROM alteracao ORDER BY id"),
            ["a1:1", "a2:1", "b1:6", "b2:6", "c1:0", "d1:0"]
        );
        assert_eq!(
            ler(
                &c,
                "SELECT id FROM (SELECT id, chave, ROW_NUMBER() OVER (PARTITION BY chave
                                 ORDER BY precedencia DESC, ordem DESC, id DESC) AS n
                                   FROM alteracao WHERE tabela = 'produto_preco') WHERE n = 1 ORDER BY chave"
            ),
            ["a2", "b2", "c1"],
            "a versão que valia continua valendo"
        );
        c.execute("UPDATE sync_pendencia SET estado = 'esperando'", []).unwrap();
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

    /// O mesmo, com as duas tabelas da 0047, uma de cada vez: a do que cada pessoa dispensou e a do motivo por confirmar.
    #[test]
    fn a_conferencia_acusa_a_falta_das_tabelas_da_0047() {
        for tabela in ["aviso_dispensado", "trabalho_motivo"] {
            let b = Banco::em_memoria().unwrap();
            conferir_estrutura(&b.conn).expect("banco novo completo passa");
            b.conn.execute_batch(&format!("DROP TABLE {tabela};")).unwrap();
            let e = conferir_estrutura(&b.conn).expect_err(tabela).to_string();
            assert!(e.contains(tabela), "o motivo diz qual falta: {e}");
        }
    }

    #[test]
    fn a_conferencia_acusa_a_falta_do_que_a_0048_criou() {
        let conta_uso = ("DROP TABLE conta_uso", "conta_uso");
        for (sql, o_que) in [conta_uso, ("ALTER TABLE sync_par DROP COLUMN relogio_ms", "relogio_ms")] {
            let b = Banco::em_memoria().unwrap();
            conferir_estrutura(&b.conn).expect("banco novo completo passa");
            b.conn.execute_batch(sql).unwrap();
            let e = conferir_estrutura(&b.conn).expect_err(o_que).to_string();
            assert!(e.contains(o_que), "o motivo diz qual falta: {e}");
        }
    }

    /// 0048: a loja que já existe começa a contar no dia em que atualiza. Cada cadastro ganha um começo, com a data de hoje, e
    /// ele vai uma vez só para os outros caixas; abrir de novo não grava nada.
    #[test]
    fn a_0048_comeca_a_contar_no_dia_da_atualizacao() {
        let _antigas = crate::dados::banco::estruturas_antigas_neste_teste();
        let pasta = pasta_75("uso");
        let db = loja_v24(&pasta);
        let ha_anos = "UPDATE usuario SET ultimo_acesso = '2020-01-01 08:00:00'";
        Connection::open(&db).unwrap().execute(ha_anos, []).unwrap();
        let fotografar = || {
            let b = Banco::abrir(&db).unwrap();
            assert!(!b.em_modo_seguro(), "{:?}", b.defeito);
            let ler = |sql: &str| -> i64 { b.conn.query_row(sql, [], |l| l.get(0)).unwrap() };
            let hoje = "tipo = 'inicio' AND dia = date('now', 'localtime') AND conhecido = ''";
            [
                ler("SELECT COUNT(*) FROM usuario"),
                ler("SELECT COUNT(*) FROM conta_uso"),
                ler(&format!("SELECT COUNT(DISTINCT usuario_id) FROM conta_uso WHERE {hoje}")),
                ler("SELECT COUNT(*) FROM alteracao WHERE tabela = 'conta_uso'"),
                ler("SELECT COUNT(*) FROM usuario WHERE ativo = 1"),
            ]
        };
        let primeira = fotografar();
        assert!(primeira[0] > 0, "a loja de teste tem cadastros");
        assert_eq!(primeira[1..4], [primeira[0]; 3], "um começo por cadastro, com a data de hoje, que vai uma vez");
        assert_eq!(fotografar(), primeira, "abrir de novo não grava nada");
        let _ = std::fs::remove_dir_all(&pasta);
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
        let mut depois = conteudo(&b.conn, &colunas);
        // 0048: cada cadastro começa a contar os dias sem uso, e só isso vai para os outros caixas.
        let log = depois.get_mut("alteracao").unwrap();
        let (do_uso, resto): (Vec<_>, Vec<_>) = log.drain(..).partition(|l| l.contains("|'conta_uso'|"));
        assert_eq!(do_uso.len(), antes["usuario"].len(), "um começo por cadastro: {do_uso:?}");
        *log = resto;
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
