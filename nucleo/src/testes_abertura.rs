//! A abertura sem espera (22/12/2026: três minutos em "Abrindo o Rustinho…").
//!
//! Cada confirmação do banco espera o disco (`synchronous = FULL`). A abertura apagava e recriava todos os gatilhos,
//! um a um e fora de transação: mais de 300 esperas para deixar tudo como já estava. Com o disco ocupado, minutos.
//!
//! O que estes testes fixam é o **número de confirmações**, nunca o tempo:
//! - a abertura comum não regrava gatilho nenhum, e só anota no banco que o programa abriu;
//! - o gatilho que falta, foi mexido ou é de outra versão volta ao certo, ao abrir e depois de restaurar;
//! - a troca dos gatilhos é inteira ou nada, em qualquer ponto em que o computador se apague;
//! - com outra conexão gravando (a troca de dados, o backup), quem tem o que gravar espera a vez, e não falha.
//!
//! Contar: com uma leitura parada no começo do diário (`-wal`), nada dele é passado para o banco nem reaproveitado, e
//! cada confirmação de qualquer conexão deixa nele um quadro marcado (o tamanho do banco, no cabeçalho do quadro).

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rusqlite::Connection;

use crate::banco::Banco;
use crate::erro::Resultado;
use crate::Servico;

fn pasta_nova(nome: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("rustinho-abertura-{nome}-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

/// Uma loja pronta, num arquivo: a gerente Ana, a linha-raiz, a conta dela, uma peça e um cliente; o programa já
/// abriu e fechou duas vezes (o que se faz uma vez só já foi feito).
fn loja_pronta(pasta: &Path) -> PathBuf {
    let db = pasta.join("rustinho.db");
    let b = Banco::abrir(&db).unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1111");
    crate::faixas::para_testes::peca(&b, &ana, "Filtro de óleo");
    crate::sync::apoio_beta::cliente(&b, &ana, "Oficina do Zé");
    drop(b);
    for _ in 0..2 {
        drop(Servico::abrir_para_teste(&db, false).unwrap());
    }
    db
}

/// Conta as confirmações desde aqui (veja o começo do arquivo).
struct Contador {
    db: PathBuf,
    leitura: Connection,
}

impl Contador {
    fn novo(db: &Path) -> Contador {
        let leitura = Connection::open(db).unwrap();
        let resto: i64 = leitura.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |l| l.get(1)).unwrap();
        assert_eq!(resto, 0, "o diário começa vazio");
        leitura.execute_batch("BEGIN; SELECT COUNT(*) FROM sqlite_master;").unwrap();
        Contador { db: db.to_path_buf(), leitura }
    }

    /// Onde termina cada confirmação dentro do diário, em bytes.
    fn confirmacoes(&self) -> Vec<usize> {
        let diario = self.diario();
        if diario.is_empty() {
            return Vec::new();
        }
        let numero = |i: usize| u32::from_be_bytes(diario[i..i + 4].try_into().unwrap()) as usize;
        let quadro = 24 + numero(8);
        let marca = &diario[16..24];
        assert_eq!((diario.len() - 32) % quadro, 0, "o diário tem só quadros inteiros");
        (32..diario.len())
            .step_by(quadro)
            .inspect(|i| assert_eq!(&diario[i + 8..i + 16], marca, "o diário não recomeçou no meio da contagem"))
            .filter(|i| numero(i + 4) != 0)
            .map(|i| i + quadro)
            .collect()
    }

    fn diario(&self) -> Vec<u8> {
        std::fs::read(self.db.with_extension("db-wal")).unwrap_or_default()
    }

    /// O banco como ficaria no disco se o computador se apagasse logo depois de cada confirmação (e antes da primeira).
    fn em_cada_queda(&self, pasta: &Path, mut ver: impl FnMut(usize, &Connection)) {
        let diario = self.diario();
        let cortes: Vec<usize> = std::iter::once(0).chain(self.confirmacoes()).collect();
        for (n, corte) in cortes.into_iter().enumerate() {
            let db = pasta.join(format!("queda-{n}.db"));
            std::fs::copy(&self.db, &db).unwrap();
            std::fs::write(db.with_extension("db-wal"), &diario[..corte]).unwrap();
            let c = Connection::open(&db).unwrap();
            ver(n, &c);
            drop(c);
            std::fs::remove_file(&db).unwrap();
        }
    }

    fn acabar(self) {
        self.leitura.execute_batch("COMMIT").unwrap();
    }
}

/// Os gatilhos guardados no banco: o nome → (a linha em que está, a tabela, o texto).
fn gatilhos(c: &Connection) -> BTreeMap<String, (i64, String, String)> {
    c.prepare("SELECT name, rowid, tbl_name, sql FROM sqlite_master WHERE type = 'trigger'")
        .unwrap()
        .query_map([], |l| Ok((l.get(0)?, (l.get(1)?, l.get(2)?, l.get(3)?))))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// O mesmo, sem a linha: o que cada gatilho é.
fn conteudo(c: &Connection) -> BTreeMap<String, (String, String)> {
    gatilhos(c).into_iter().map(|(nome, (_, tabela, sql))| (nome, (tabela, sql))).collect()
}

fn estrutura(c: &Connection) -> i64 {
    c.query_row("PRAGMA schema_version", [], |l| l.get(0)).unwrap()
}

fn abrir_sem_o_programa(db: &Path) -> Connection {
    let c = Connection::open(db).unwrap();
    crate::banco::registrar_funcoes(&c).unwrap();
    c
}

/// Um gatilho `nome` com o mesmo nome e a mesma tabela, mas que não faz nada.
fn vazio(nome: &str, tabela: &str) -> String {
    format!("DROP TRIGGER {nome}; CREATE TRIGGER {nome} AFTER INSERT ON \"{tabela}\" WHEN 0 BEGIN SELECT 1; END;")
}

/// Põe no lugar de cada gatilho o de uma versão antiga: o mesmo nome e a mesma tabela, com outro texto.
fn envelhecer(c: &Connection) {
    let mut sql = String::from("BEGIN;");
    for (nome, (_, texto)) in conteudo(c) {
        let antigo = texto.replacen("BEGIN", "BEGIN SELECT 'versão antiga';", 1);
        sql.push_str(&format!("DROP TRIGGER {nome}; {antigo};"));
    }
    sql.push_str("COMMIT;");
    c.execute_batch(&sql).unwrap();
    assert!(conteudo(c).values().all(|(_, texto)| texto.contains("versão antiga")));
}

/// Os estragos: falta, não faz nada, está em outra tabela, e tem uma palavra trocada por outra do mesmo tamanho.
fn estragar(c: &Connection) -> [&'static str; 8] {
    c.execute_batch(&format!(
        "DROP TRIGGER sync_venda_i;
         DROP TRIGGER beta_conta_evento_sem_delete;
         DROP TRIGGER orcamento_apos_chegada;
         {}
         {}
         {}
         {}",
        vazio("orcamento_apos_mudanca", "venda"),
        vazio("sync_produto_u", "produto"),
        vazio("beta_loja_raiz_sem_update", "loja_raiz"),
        vazio("sync_pessoa_d", "venda"),
    ))
    .unwrap();
    let texto = conteudo(c)["sync_cheque_u"].1.replace("'gravar'", "'apagar'");
    assert_ne!(texto, conteudo(c)["sync_cheque_u"].1);
    c.execute_batch(&format!("DROP TRIGGER sync_cheque_u; {texto};")).unwrap();
    [
        "sync_venda_i",
        "beta_conta_evento_sem_delete",
        "orcamento_apos_chegada",
        "orcamento_apos_mudanca",
        "sync_produto_u",
        "beta_loja_raiz_sem_update",
        "sync_pessoa_d",
        "sync_cheque_u",
    ]
}

thread_local! {
    /// A outra conexão, no meio de uma gravação (veja [`com_outra_gravando`]).
    static OUTRA: RefCell<Option<Connection>> = const { RefCell::new(None) };
    static ESPERAS: Cell<u32> = const { Cell::new(0) };
}

/// Roda `chamada` em `c` com outra conexão no meio de uma gravação, que só termina quando `c` a espera (o SQLite avisa
/// quem espera a vez). Não depende do relógio: quem falha na hora, sem esperar, acha a outra ainda gravando. Devolve
/// também quantas vezes `c` esperou.
fn com_outra_gravando<T>(db: &Path, c: &Connection, chamada: impl FnOnce(&Connection) -> T) -> (T, u32) {
    fn esperar(_: i32) -> bool {
        ESPERAS.set(ESPERAS.get() + 1);
        match OUTRA.take() {
            Some(outra) => outra.execute_batch("COMMIT").is_ok(),
            None => false,
        }
    }
    let outra = abrir_sem_o_programa(db);
    outra.execute_batch("BEGIN IMMEDIATE").unwrap();
    crate::config::gravar(&outra, "gravado_pela_outra", &crate::tempo::novo_id()).unwrap();
    OUTRA.set(Some(outra));
    ESPERAS.set(0);
    c.busy_handler(Some(esperar)).unwrap();
    let r = chamada(c);
    c.busy_timeout(std::time::Duration::from_secs(5)).unwrap();
    drop(OUTRA.take());
    (r, ESPERAS.get())
}

/// Item 1: com tudo no lugar, abrir não mexe em gatilho nenhum.
#[test]
fn a_abertura_comum_nao_regrava_nenhum_gatilho() {
    let pasta = pasta_nova("comum");
    let db = loja_pronta(&pasta);
    let c = Connection::open(&db).unwrap();
    let (antes, versao) = (gatilhos(&c), estrutura(&c));
    assert!(antes.len() > 150, "os gatilhos da troca e os do registro da loja: {}", antes.len());
    drop(c);
    for _ in 0..3 {
        drop(Servico::abrir_para_teste(&db, false).unwrap());
    }
    let c = Connection::open(&db).unwrap();
    assert_eq!(gatilhos(&c), antes, "os mesmos gatilhos, nas mesmas linhas");
    assert_eq!(estrutura(&c), versao, "a estrutura do banco não foi regravada");
    drop(c);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 3: as confirmações da abertura inteira de um banco pronto. Só fica a que tem o que dizer: o programa abriu
/// (é ela que avisa, na abertura seguinte, que a anterior não fechou direito).
#[test]
fn as_confirmacoes_da_abertura_de_um_banco_pronto() {
    let pasta = pasta_nova("confirmacoes");
    let db = loja_pronta(&pasta);

    let contador = Contador::novo(&db);
    let b = Banco::abrir(&db).unwrap();
    let do_banco = contador.confirmacoes().len();
    let firme: i64 = b.conn.query_row("PRAGMA synchronous", [], |l| l.get(0)).unwrap();
    assert_eq!(firme, 2, "o que é confirmado continua esperando o disco (FULL)");
    // A própria contagem: uma gravação é uma confirmação.
    crate::config::gravar(&b.conn, "teste_da_contagem", "1").unwrap();
    assert_eq!(contador.confirmacoes().len(), do_banco + 1, "a contagem enxerga uma confirmação");
    drop(b);
    contador.acabar();

    let contador = Contador::novo(&db);
    let s = Servico::abrir_para_teste(&db, false).unwrap();
    let do_servico = contador.confirmacoes().len();
    drop(s);
    contador.acabar();

    println!("confirmações da abertura: Banco::abrir {do_banco}, Servico::abrir {do_servico}");
    assert_eq!((do_banco, do_servico), (0, 1), "(Banco::abrir, Servico::abrir)");
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 1: o que falta, foi mexido, é de outra versão ou está na tabela errada volta ao certo na abertura, numa
/// confirmação só, e os outros nem são tocados.
#[test]
fn o_gatilho_errado_volta_ao_certo_na_abertura_e_so_ele() {
    let pasta = pasta_nova("errado");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let certos = conteudo(&c);
    let mexidos = estragar(&c);
    let antes = gatilhos(&c);
    assert_ne!(conteudo(&c), certos);
    drop(c);

    let contador = Contador::novo(&db);
    let b = Banco::abrir(&db).unwrap();
    for nome in ["orcamento_apos_chegada", "orcamento_apos_mudanca"] {
        assert_eq!(conteudo(&b.conn).get(nome), certos.get(nome), "faltou recompor {nome}");
    }
    assert_eq!(conteudo(&b.conn), certos, "todos voltaram ao certo");
    assert_eq!(contador.confirmacoes().len(), 1, "numa confirmação só");
    for (nome, agora) in gatilhos(&b.conn) {
        if !mexidos.contains(&nome.as_str()) {
            assert_eq!(Some(&agora), antes.get(&nome), "{nome} estava certo e não foi tocado");
        }
    }
    drop(b);
    contador.acabar();
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 1: os gatilhos que voltaram funcionam (a alteração é registrada, e o registro da loja continua só aceitando
/// acréscimos), e um gatilho que não é do Rustinho fica como está.
#[test]
fn os_gatilhos_que_voltam_funcionam_e_o_de_fora_fica() {
    let pasta = pasta_nova("funcionam");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    estragar(&c);
    c.execute_batch("CREATE TRIGGER de_fora AFTER INSERT ON produto WHEN 0 BEGIN SELECT 1; END;").unwrap();
    let de_fora = gatilhos(&c)["de_fora"].clone();
    drop(c);

    let b = Banco::abrir(&db).unwrap();
    assert_eq!(gatilhos(&b.conn)["de_fora"], de_fora, "o gatilho de fora não é nosso");
    let registradas = |c: &Connection| -> i64 {
        c.query_row("SELECT COUNT(*) FROM alteracao WHERE tabela = 'produto'", [], |l| l.get(0)).unwrap()
    };
    let antes = registradas(&b.conn);
    b.conn.execute("UPDATE produto SET nome = 'Filtro de ar'", []).unwrap();
    assert_eq!(registradas(&b.conn), antes + 1, "a mudança da peça vai para os outros caixas");
    let raiz = b.conn.execute("UPDATE loja_raiz SET json = '{}'", []).unwrap_err().to_string();
    assert!(raiz.contains(crate::troca::protocolo4::guardado::TEXTO_SO_ACRESCIMO), "{raiz}");
    b.conn.execute("DELETE FROM conta_evento", []).unwrap_err();
    // Uma venda chega de outro caixa e, em seguida, chega o cancelamento.
    let situacao =
        || -> String { b.conn.query_row("SELECT situacao FROM venda WHERE id='o-din20'", [], |l| l.get(0)).unwrap() };
    b.conn
        .execute_batch(
            "UPDATE sync_estado SET aplicando=1 WHERE id=1;
             INSERT INTO venda (id,tipo,numero,dispositivo,caixa_nome,situacao,subtotal,total,criado_em,orcamento_id,validade)
             VALUES ('o-din20','orcamento',1,'teste','Teste','aberto',100,100,'2026-01-01',NULL,'2026-01-10'),
                    ('v-din20','venda',2,'teste','Teste','concluida',100,100,'2026-01-02','o-din20',NULL);",
        )
        .unwrap();
    assert_eq!(situacao(), "vendido");
    b.conn.execute("UPDATE venda SET situacao='cancelada' WHERE id='v-din20'", []).unwrap();
    assert_eq!(situacao(), "aberto");
    let original: (i64, String) = b
        .conn
        .query_row("SELECT total,validade FROM venda WHERE id='o-din20'", [], |l| Ok((l.get(0)?, l.get(1)?)))
        .unwrap();
    assert_eq!(original, (100, "2026-01-10".into()));
    b.conn.execute("UPDATE sync_estado SET aplicando=0 WHERE id=1", []).unwrap();
    drop(b);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 1: depois de uma restauração os gatilhos são os certos, mesmo que os da cópia estejam errados; e também quando
/// a restauração caiu no meio e termina ao abrir.
#[test]
fn depois_de_restaurar_os_gatilhos_sao_os_certos() {
    let _vez = crate::backup::testes::um_por_vez();
    for caiu in [false, true] {
        let pasta = pasta_nova(if caiu { "restaurar-caiu" } else { "restaurar" });
        let db = loja_pronta(&pasta);
        let c = abrir_sem_o_programa(&db);
        let certos = conteudo(&c);
        estragar(&c);
        drop(c);
        let copia = crate::backup::fazer(&db, false).expect("a cópia").arquivo;
        let mut b = Banco::abrir(&db).unwrap();
        assert_eq!(conteudo(&b.conn), certos);
        crate::backup::queda_de_teste::ETAPA.with(|e| e.set(if caiu { "depois_da_troca" } else { "" }));
        let r = crate::backup::restaurar(&mut b.conn, Some(&db), &copia, false, "1111");
        crate::backup::queda_de_teste::ETAPA.with(|e| e.set(""));
        assert_eq!(r.is_err(), caiu);
        if caiu {
            assert_ne!(conteudo(&b.conn), certos, "o banco que entrou tem os gatilhos errados da cópia");
            drop(b);
            b = Banco::abrir(&db).unwrap();
            assert!(
                crate::config::ler(&b.conn, crate::backup::RESTAURACAO_INTERROMPIDA).unwrap().is_some(),
                "terminou ao abrir"
            );
        }
        assert_eq!(conteudo(&b.conn), certos, "caiu no meio: {caiu}");
        drop(b);
        std::fs::remove_dir_all(&pasta).unwrap();
    }
}

/// Item 2: o computador se apaga em qualquer ponto da troca dos gatilhos: o banco fica com todos os de antes ou com
/// todos os novos, nunca com parte deles.
#[test]
fn a_queda_no_meio_nao_deixa_o_banco_sem_parte_dos_gatilhos() {
    let pasta = pasta_nova("queda");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let novos = conteudo(&c);
    envelhecer(&c);
    let antigos = conteudo(&c);
    assert_eq!(antigos.keys().collect::<Vec<_>>(), novos.keys().collect::<Vec<_>>());

    let contador = Contador::novo(&db);
    crate::sync::criar_gatilhos(&c).unwrap();
    assert_eq!(conteudo(&c), novos);
    let mut estados = Vec::new();
    contador.em_cada_queda(&pasta, |n, c| {
        let ficou = conteudo(c);
        let faltam: Vec<&String> = novos.keys().filter(|nome| !ficou.contains_key(*nome)).collect();
        assert!(faltam.is_empty(), "apagando depois da confirmação {n}, faltam {faltam:?}");
        assert!(ficou == antigos || ficou == novos, "apagando depois da confirmação {n}, ficou uma mistura");
        estados.push(ficou == novos);
    });
    assert_eq!(estados, [false, true], "antes: os antigos; depois da única confirmação: os novos");
    drop(c);
    contador.acabar();
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 2: uma falha no meio da troca (aqui, um gatilho que o banco não deixa criar) desfaz só ela. Vale sozinha e
/// dentro da transação de quem chamou, que continua aberta e com o que já tinha feito.
#[test]
fn a_falha_no_meio_desfaz_a_troca_e_conserva_a_transacao_de_fora() {
    use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
    let pasta = pasta_nova("falha");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let novos = conteudo(&c);
    envelhecer(&c);
    let antigos = conteudo(&c);
    // Um do meio, e o último de todos (o do registro da loja: a mesma transação vale para os dois grupos).
    for proibido in ["sync_venda_u", "beta_loja_livres_sem_troca"] {
        for dentro in [false, true] {
            if dentro {
                c.execute_batch("BEGIN IMMEDIATE").unwrap();
                crate::config::gravar(&c, "feito_antes", proibido).unwrap();
            }
            c.authorizer(Some(move |a: AuthContext<'_>| match a.action {
                AuthAction::CreateTrigger { trigger_name, .. } if trigger_name == proibido => Authorization::Deny,
                _ => Authorization::Allow,
            }))
            .unwrap();
            let r = crate::sync::criar_gatilhos(&c);
            c.authorizer(None::<fn(AuthContext<'_>) -> Authorization>).unwrap();
            assert!(r.is_err(), "{proibido}: o erro chega a quem chamou");
            assert_eq!(c.is_autocommit(), !dentro, "{proibido}: a transação de fora fica como estava");
            assert!(
                conteudo(&c) == antigos,
                "{proibido}, dentro de outra transação: {dentro}: ficou uma parte trocada"
            );
            if dentro {
                c.execute_batch("COMMIT").unwrap();
                let feito = crate::config::ler(&c, "feito_antes").unwrap();
                assert_eq!(feito.as_deref(), Some(proibido), "o que já tinha sido feito continua");
            }
        }
    }
    // Sem o impedimento, dentro de outra transação: vale junto com ela, e desfazer a de fora desfaz tudo.
    c.execute_batch("BEGIN IMMEDIATE").unwrap();
    crate::sync::criar_gatilhos(&c).unwrap();
    assert!(conteudo(&c) == novos);
    c.execute_batch("ROLLBACK").unwrap();
    assert!(conteudo(&c) == antigos);
    crate::sync::criar_gatilhos(&c).unwrap();
    assert!(conteudo(&c) == novos && c.is_autocommit());
    drop(c);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Item 3: o que deixou de ser confirmado à toa continua valendo quando há o que gravar: as regras que vêm com o
/// programa entram, e a marca que faz os gatilhos não registrarem, se ficou ligada, desliga na abertura.
#[test]
fn o_que_nao_e_confirmado_a_toa_ainda_e_gravado_quando_muda() {
    let pasta = pasta_nova("muda");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let regras = |c: &Connection| -> i64 {
        c.query_row("SELECT COUNT(*) FROM regra_st WHERE origem = 'rustinho'", [], |l| l.get(0)).unwrap()
    };
    let catalogo = crate::config::ler(&c, crate::fiscal::CHAVE_CATALOGO).unwrap();
    assert!(regras(&c) > 0 && catalogo.is_some());
    c.execute_batch(
        "UPDATE sync_estado SET aplicando = 1;
         DELETE FROM regra_st WHERE origem = 'rustinho';
         DELETE FROM config WHERE chave LIKE 'regras_st_catalogo%';",
    )
    .unwrap();
    drop(c);

    let b = Banco::abrir(&db).unwrap();
    let aplicando = |c: &Connection| -> i64 {
        c.query_row("SELECT aplicando FROM sync_estado WHERE id = 1", [], |l| l.get(0)).unwrap()
    };
    assert_eq!(aplicando(&b.conn), 0, "os gatilhos voltam a registrar");
    assert!(regras(&b.conn) > 0, "as regras do programa entraram");
    assert_eq!(crate::config::ler(&b.conn, crate::fiscal::CHAVE_CATALOGO).unwrap(), catalogo);
    // Só a marca, sem nenhuma regra a pôr.
    b.conn.execute("UPDATE sync_estado SET aplicando = 1", []).unwrap();
    drop(b);
    let b = Banco::abrir(&db).unwrap();
    assert_eq!(aplicando(&b.conn), 0, "a marca que ficou ligada desliga na abertura");
    drop(b);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Com outra conexão gravando, o que falta (só ele, ou junto com o que está diferente) espera a vez e volta ao certo:
/// senão o programa não abriria, ou a restauração ficaria por terminar. Com tudo no lugar, nem precisa esperar.
#[test]
fn os_gatilhos_esperam_a_vez_quando_outra_conexao_esta_gravando() {
    let pasta = pasta_nova("vez-dos-gatilhos");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let certos = conteudo(&c);
    let falta = |c: &Connection| c.execute_batch("DROP TRIGGER sync_venda_i").unwrap();
    let falta_da_loja = |c: &Connection| c.execute_batch("DROP TRIGGER beta_loja_livres_sem_troca").unwrap();
    let diferente = |c: &Connection| c.execute_batch(&vazio("sync_produto_u", "produto")).unwrap();
    let todos_faltam = |c: &Connection| {
        let sql: String = conteudo(c).keys().map(|nome| format!("DROP TRIGGER {nome};")).collect();
        c.execute_batch(&format!("BEGIN; {sql} COMMIT;")).unwrap();
    };
    let varios = |c: &Connection| {
        estragar(c);
    };
    type Caso<'a> = (&'a str, &'a dyn Fn(&Connection));
    let casos: [Caso; 5] = [
        ("falta um", &falta),
        ("falta um do registro da loja", &falta_da_loja),
        ("um está diferente", &diferente),
        ("faltam todos", &todos_faltam),
        ("uns faltam e outros estão diferentes", &varios),
    ];
    for (caso, estrago) in casos {
        estrago(&c);
        assert!(conteudo(&c) != certos, "{caso}");
        let (r, esperas) = com_outra_gravando(&db, &c, crate::sync::criar_gatilhos);
        assert!(r.is_ok(), "{caso}: falhou em vez de esperar a vez: {r:?}");
        assert_eq!(esperas, 1, "{caso}: a outra terminou a gravação dela, e só então esta gravou");
        assert!(conteudo(&c) == certos && c.is_autocommit(), "{caso}: tudo voltou ao certo");
    }
    let (r, esperas) = com_outra_gravando(&db, &c, crate::sync::criar_gatilhos);
    assert!(r.is_ok() && esperas == 0, "com tudo no lugar não há o que esperar: {r:?}, {esperas}");
    drop(c);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Na entrada da pessoa, os rascunhos são classificados (de outro computador, sem conserto, abandonado). Quem chama
/// segue em frente se isso falhar; por isso, com outra conexão gravando, a classificação tem de esperar a vez.
#[test]
fn a_classificacao_dos_rascunhos_na_entrada_espera_a_vez() {
    let pasta = pasta_nova("vez-dos-rascunhos");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let agora = crate::tempo::agora();
    let certo = crate::recuperacao::sha256_hex("{}");
    for (id, de, resumo, quando) in [
        ("em-dia", "este", certo.as_str(), agora.as_str()),
        ("de-outro", "outro", certo.as_str(), agora.as_str()),
        ("estragado", "este", "x", agora.as_str()),
        ("antigo", "este", certo.as_str(), "2020-01-01T00:00:00Z"),
    ] {
        c.execute(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, alvo_id, estado_json, resumo_sha256,
                                   criado_em, atualizado_em)
             VALUES (?1, 'ana', ?2, 'venda', ?1, '{}', ?3, ?4, ?4)",
            [id, de, resumo, quando],
        )
        .unwrap();
    }
    let (r, esperas) =
        com_outra_gravando(&db, &c, |c| crate::recuperacao::sincronizar_classificacoes(c, "este", false));
    assert!(r.is_ok(), "falhou em vez de esperar a vez: {r:?}");
    assert_eq!(esperas, 1);
    let ficou = |id: &str| -> (String, i64) {
        c.query_row("SELECT situacao, conflito_origem FROM trabalho WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .unwrap()
    };
    assert_eq!(ficou("em-dia"), ("aberto".into(), 0));
    assert_eq!(ficou("de-outro"), ("aberto".into(), 1));
    assert_eq!(ficou("estragado"), ("sem_conserto".into(), 0));
    assert_eq!(ficou("antigo"), ("abandonado".into(), 0));
    drop(c);
    std::fs::remove_dir_all(&pasta).unwrap();
}

/// Gravar sem registrar, dizendo se há o que confirmar, também espera a vez, mesmo numa transação que não reservou a
/// gravação ao começar; e a resposta é a certa: nada gravado, algo gravado, ou a marca que tinha ficado ligada.
#[test]
fn gravar_sem_registrar_espera_a_vez_e_diz_se_gravou() {
    let pasta = pasta_nova("vez-das-regras");
    let db = loja_pronta(&pasta);
    let c = abrir_sem_o_programa(&db);
    let nada = |_: &Connection| -> Resultado<()> { Ok(()) };
    let algo = |c: &Connection| crate::config::gravar(c, "loja_nome", "Auto Peças do Zé");
    type Caso<'a> = (&'a str, i64, &'a dyn Fn(&Connection) -> Resultado<()>, bool);
    let casos: [Caso; 3] = [("nada", 0, &nada, false), ("algo", 0, &algo, true), ("só a marca ligada", 1, &nada, true)];
    let registradas =
        |c: &Connection| -> i64 { c.query_row("SELECT COUNT(*) FROM alteracao", [], |l| l.get(0)).unwrap() };
    for (caso, marca, uso, gravou) in casos {
        c.execute("UPDATE sync_estado SET aplicando = ?1 WHERE id = 1", [marca]).unwrap();
        let antes = registradas(&c);
        let (r, esperas) = com_outra_gravando(&db, &c, |c| {
            c.execute_batch("BEGIN").unwrap();
            let r = crate::sync::sem_registrar_dizendo(c, uso);
            c.execute_batch("COMMIT").unwrap();
            r
        });
        assert_eq!(r.expect(caso), ((), gravou), "{caso}");
        assert_eq!(esperas, 1, "{caso}");
        let aplicando: i64 = c.query_row("SELECT aplicando FROM sync_estado", [], |l| l.get(0)).unwrap();
        assert_eq!((aplicando, registradas(&c)), (0, antes), "{caso}: a marca desligada, e nada para os outros caixas");
    }
    drop(c);
    std::fs::remove_dir_all(&pasta).unwrap();
}
