//! Faltou luz, ou acabou o disco, no meio da gravação: a operação existe inteira ou não existe.
//!
//! Vale para a venda, o recebimento, a devolução, a entrada das notas de compra (que cadastra as peças) e o lançamento
//! da compra. Quatro provas para cada uma:
//!
//! 1. **Queda.** Outro processo (o "filho": este mesmo programa de testes, com [`FILHO`]) faz a operação e para num
//!    ponto escolhido; o teste o mata pelo número do processo (SIGKILL no Linux, `TerminateProcess` no Windows). Quem
//!    diz os pontos é o próprio SQLite: ele avisa a cada comando que começa a rodar, inclusive os dos gatilhos. Assim a
//!    queda não depende de sorte nem da velocidade do computador, e o teste sabe quantas caíram com a gravação começada
//!    e ainda não confirmada (zero reprova).
//! 2. **Falta de luz na confirmação.** O que já foi para o disco é cortado em vários tamanhos, como fica quando a luz
//!    acaba enquanto o SQLite escreve a confirmação.
//! 3. **Disco cheio.** O banco fica sem poder crescer; a tela recebe a frase do disco cheio, nada muda e, com espaço de
//!    novo, o mesmo pedido passa. Assim o espaço falta no meio de um comando (o limite é o do próprio SQLite).
//! 4. **Disco cheio na confirmação.** No computador, é na confirmação que o SQLite escreve no disco, e é nela que o espaço
//!    costuma faltar. O teste conta essas escritas e, da escolhida em diante, o disco recusa todas.
//!
//! No disco cheio, falta espaço também para uma tabela de cada vez: uma gravação que falha e é ignorada apareceria aí. E a
//! resposta nunca desmente o banco: recusada, nada entrou; aceita, entrou o que ela diz que entrou.
//!
//! "Inteira ou não existe" é comparado com todas as tabelas do banco (itens, estoque, pagamentos, parcelas, auditoria,
//! o que vai para os outros caixas e a marca da operação), menos as de [`FORA_DA_FOTO`]. Depois de cada queda, o mesmo
//! pedido, com a mesma chave, é repetido e tem de dar o mesmo resultado, sem nada em dobro.
//!
//! `RUSTINHO_QUEDA_TODOS=1` mata o filho em todos os pontos, um por um, e enche o disco em todas as escritas (demora; a
//! rodada comum escolhe alguns).
//!
//! Dados de mentira.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::time::Duration;

use comum::*;
use rusqlite::functions::{Context, FunctionFlags};
use rusqlite::{ffi, Connection};
use serde_json::{json, Value};

/// A pasta da loja em que o filho grava (sem ela, o teste do filho não faz nada).
const FILHO: &str = "RUSTINHO_QUEDA_FILHO";
/// O ponto em que o filho para e espera a queda.
const PONTO: &str = "RUSTINHO_QUEDA_PONTO";
/// Todos os pontos, um por um.
const TODOS: &str = "RUSTINHO_QUEDA_TODOS";
/// O que o filho escreve na saída quando para.
const AVISO: &str = "@@QUEDA ";
/// Quantos pontos de cada tipo a rodada comum tenta por operação: veja [`pontos`].
const ESPALHADOS: usize = 6;

/// A frase inteira do disco cheio, como a tela a mostra.
const FRASE_DISCO_CHEIO: &str =
    "Não deu para gravar: o disco está cheio. Libere espaço neste computador e tente de novo.";

/// Em quantos pedaços o diário é cortado na falta de luz.
const CORTES: usize = 5;

/// O que não entra na comparação (a tabela, a coluna ou "" para a tabela inteira, e por quê). Todo o resto entra, também
/// as tabelas que forem criadas depois.
const FORA_DA_FOTO: &[(&str, &str, &str)] = &[
    ("operacao_em_curso", "", "diz justamente que houve uma queda (QT-1b)"),
    ("programa_abertura", "", "conta as vezes que o programa abriu"),
    ("sessao_local", "", "as vezes que alguém entrou"),
    ("sqlite_sequence", "", "contadores do SQLite"),
    ("alteracao", "seq", "a ordem, que conta também as vezes que alguém entrou"),
    ("operacao_feita", "abertura", "em qual abertura do programa a operação foi feita"),
    ("operacao_feita", "feita_ms", "a hora"),
];

// ------------------------------------------------------------------------------------------------ o olheiro do SQLite

/// Vê cada comando que o SQLite começa a rodar nesta linha de execução, do pedido armado até o fim dele.
mod olheiro {
    use std::cell::RefCell;
    use std::ffi::{c_char, c_int, c_uint, c_void, CStr};
    use std::path::PathBuf;
    use std::sync::Once;

    use rusqlite::{ffi, Connection};

    /// Um comando que começou a rodar.
    pub struct Marca {
        /// Há uma gravação aberta que já mudou alguma linha e ainda não foi confirmada.
        pub no_meio: bool,
        /// O comando de antes deixou alguma coisa confirmada.
        pub confirmou: bool,
        /// O tamanho do diário do banco (o `-wal`) neste momento.
        pub diario: u64,
        pub sql: String,
    }

    #[derive(Default)]
    struct Olheiro {
        armado: bool,
        parar_em: usize,
        diario: PathBuf,
        /// As linhas mudadas até a última vez em que não havia gravação aberta.
        confirmadas: i64,
        marcas: Vec<Marca>,
        ultima: usize,
    }

    thread_local! {
        static OLHEIRO: RefCell<Olheiro> = RefCell::new(Olheiro::default());
    }

    /// Daqui em diante, toda conexão aberta por este processo avisa o olheiro.
    pub fn ligar() {
        static UMA_VEZ: Once = Once::new();
        // SAFETY: `ao_abrir` só liga o aviso na conexão recém-aberta: não abre nem fecha conexão nenhuma.
        UMA_VEZ.call_once(|| unsafe { rusqlite::auto_extension::register_auto_extension(ao_abrir) }.unwrap());
    }

    /// Conta do zero; ao chegar ao comando `parar_em` (o primeiro é o 1), chama [`super::parar`], que não volta.
    pub fn armar(diario: PathBuf, parar_em: usize) {
        OLHEIRO.with(|o| {
            let mut o = o.borrow_mut();
            *o = Olheiro { armado: true, parar_em, diario, ultima: o.ultima, ..Default::default() };
        });
    }

    /// Para de contar e entrega o que viu.
    pub fn desarmar() -> Vec<Marca> {
        OLHEIRO.with(|o| {
            let mut o = o.borrow_mut();
            o.armado = false;
            std::mem::take(&mut o.marcas)
        })
    }

    /// O comando que está rodando, com o pedido armado.
    pub fn rodando() -> Option<String> {
        OLHEIRO.try_with(|o| o.try_borrow().ok()?.marcas.last().map(|m| m.sql.clone())).ok()?
    }

    /// Usa a conexão do último comando que rodou nesta linha de execução.
    ///
    /// # Safety
    /// Ela tem de continuar aberta: chamar logo depois de um pedido ao serviço, com ele ainda de pé.
    pub unsafe fn na_ultima_conexao<T>(f: impl FnOnce(&Connection) -> T) -> T {
        let db = OLHEIRO.with(|o| o.borrow().ultima) as *mut ffi::sqlite3;
        assert!(!db.is_null(), "nenhum comando rodou nesta linha de execução");
        // A conexão é do serviço: `from_handle` não a fecha no fim.
        f(&Connection::from_handle(db).unwrap())
    }

    unsafe extern "C" fn ao_abrir(
        db: *mut ffi::sqlite3,
        _: *mut *mut c_char,
        _: *const ffi::sqlite3_api_routines,
    ) -> c_int {
        ffi::sqlite3_trace_v2(db, ffi::SQLITE_TRACE_STMT, Some(ao_rodar), std::ptr::null_mut())
    }

    unsafe extern "C" fn ao_rodar(_: c_uint, _: *mut c_void, comando: *mut c_void, texto: *mut c_void) -> c_int {
        let db = ffi::sqlite3_db_handle(comando.cast());
        let aberta = ffi::sqlite3_get_autocommit(db) == 0;
        let mudadas = ffi::sqlite3_total_changes64(db);
        let parar = OLHEIRO.try_with(|o| {
            let Ok(mut o) = o.try_borrow_mut() else { return None };
            o.ultima = db as usize;
            if !o.armado {
                return None;
            }
            if o.marcas.is_empty() {
                o.confirmadas = mudadas;
            }
            let mudou = mudadas > o.confirmadas;
            if !aberta {
                o.confirmadas = mudadas;
            }
            let marca = Marca {
                no_meio: aberta && mudou,
                confirmou: !aberta && mudou,
                diario: std::fs::metadata(&o.diario).map_or(0, |m| m.len()),
                // SAFETY: com `SQLITE_TRACE_STMT`, `texto` é o texto do comando (ou o nome do gatilho).
                sql: unsafe { CStr::from_ptr(texto as *const c_char) }.to_string_lossy().into_owned(),
            };
            o.marcas.push(marca);
            (o.marcas.len() == o.parar_em).then(|| std::mem::take(&mut o.marcas))
        });
        if let Ok(Some(marcas)) = parar {
            super::parar(&marcas, None);
        }
        0
    }
}

// ------------------------------------------------------------------------------------------------- o disco que enche

/// O disco de verdade, que passa a recusar as escritas do banco feitas nesta linha de execução quando o teste pede.
mod disco {
    use std::cell::RefCell;
    use std::ffi::{c_int, c_void};
    use std::sync::{Once, OnceLock};

    use rusqlite::ffi;

    /// O que passou pelo disco, de [`encher`] até [`esvaziar`].
    #[derive(Default)]
    pub struct Uso {
        /// Quantas escritas no diário do banco (o `-wal`) couberam.
        pub escritas: usize,
        /// Destas, as que fecham uma confirmação (sem ela, a gravação não vale).
        pub confirmacoes: Vec<usize>,
        /// O comando que rodava quando o disco recusou a primeira.
        pub recusou: Option<String>,
    }

    struct Disco {
        cabem: usize,
        uso: Uso,
    }

    type Abrir = unsafe extern "C" fn(
        *mut ffi::sqlite3_vfs,
        ffi::sqlite3_filename,
        *mut ffi::sqlite3_file,
        c_int,
        *mut c_int,
    ) -> c_int;

    /// Como o SQLite mexe num arquivo: o jeito dele e o mesmo com a nossa escrita.
    type Jeitos = OnceLock<[ffi::sqlite3_io_methods; 2]>;

    static ABRIR: OnceLock<Abrir> = OnceLock::new();
    static BANCO: Jeitos = OnceLock::new();
    static DIARIO: Jeitos = OnceLock::new();

    thread_local! {
        static DISCO: RefCell<Option<Disco>> = const { RefCell::new(None) };
    }

    /// Daqui em diante, os bancos que este processo abrir passam por aqui.
    pub fn ligar() {
        static UMA_VEZ: Once = Once::new();
        // SAFETY: é uma cópia do disco padrão do SQLite, só com a abertura trocada, e fica de pé até o processo acabar.
        UMA_VEZ.call_once(|| unsafe {
            let mut nosso = *ffi::sqlite3_vfs_find(std::ptr::null());
            ABRIR.set(nosso.xOpen.unwrap()).unwrap();
            nosso.pNext = std::ptr::null_mut();
            nosso.zName = c"disco-que-enche".as_ptr();
            nosso.xOpen = Some(abrir);
            assert_eq!(ffi::sqlite3_vfs_register(Box::leak(Box::new(nosso)), 1), ffi::SQLITE_OK);
        });
    }

    /// Só cabem mais `cabem` escritas no diário; depois delas, nenhuma, nem no banco.
    pub fn encher(cabem: usize) {
        DISCO.with(|d| *d.borrow_mut() = Some(Disco { cabem, uso: Uso::default() }));
    }

    /// Há espaço de novo.
    pub fn esvaziar() -> Uso {
        DISCO.with(|d| d.borrow_mut().take()).unwrap().uso
    }

    unsafe extern "C" fn abrir(
        vfs: *mut ffi::sqlite3_vfs,
        nome: ffi::sqlite3_filename,
        arquivo: *mut ffi::sqlite3_file,
        opcoes: c_int,
        como_ficou: *mut c_int,
    ) -> c_int {
        let r = ABRIR.get().unwrap()(vfs, nome, arquivo, opcoes, como_ficou);
        let (jeitos, escrever): (_, unsafe extern "C" fn(_, _, _, _) -> _) = match opcoes {
            o if o & ffi::SQLITE_OPEN_WAL != 0 => (&DIARIO, escrever_no_diario),
            o if o & ffi::SQLITE_OPEN_MAIN_DB != 0 => (&BANCO, escrever_no_banco),
            _ => return r,
        };
        if r == ffi::SQLITE_OK {
            let arquivo = &mut *arquivo;
            let dele = *arquivo.pMethods;
            let nosso = ffi::sqlite3_io_methods { xWrite: Some(escrever), ..dele };
            arquivo.pMethods = &jeitos.get_or_init(|| [dele, nosso])[1];
        }
        r
    }

    unsafe extern "C" fn escrever_no_diario(
        arquivo: *mut ffi::sqlite3_file,
        dados: *const c_void,
        tamanho: c_int,
        lugar: ffi::sqlite3_int64,
    ) -> c_int {
        // Cada página vem depois de um cabeçalho de 24 bytes; do quinto ao oitavo, zero em todas menos na última da
        // confirmação.
        let fecha = tamanho == 24 && dados.cast::<[u8; 4]>().add(1).read() != [0; 4];
        if cabe(|d| {
            if fecha {
                d.uso.confirmacoes.push(d.uso.escritas);
            }
            d.uso.escritas += 1;
        }) {
            return DIARIO.get().unwrap()[0].xWrite.unwrap()(arquivo, dados, tamanho, lugar);
        }
        ffi::SQLITE_FULL
    }

    unsafe extern "C" fn escrever_no_banco(
        arquivo: *mut ffi::sqlite3_file,
        dados: *const c_void,
        tamanho: c_int,
        lugar: ffi::sqlite3_int64,
    ) -> c_int {
        if cabe(|_| {}) {
            return BANCO.get().unwrap()[0].xWrite.unwrap()(arquivo, dados, tamanho, lugar);
        }
        ffi::SQLITE_FULL
    }

    fn cabe(anotar: impl FnOnce(&mut Disco)) -> bool {
        let visto = DISCO.try_with(|d| {
            let mut d = d.borrow_mut();
            let Some(d) = d.as_mut() else { return true };
            let cabe = d.uso.escritas < d.cabem;
            if cabe {
                anotar(d);
            } else if d.uso.recusou.is_none() {
                d.uso.recusou = Some(super::olheiro::rodando().unwrap_or_default());
            }
            cabe
        });
        visto.unwrap_or(true)
    }
}

// ----------------------------------------------------------------------------------------------------------- o filho

/// O filho: abre a loja, entra, faz a operação e para no ponto pedido (ou depois da resposta) à espera da queda.
#[test]
fn filho_grava_ate_cair() {
    let Some(pasta) = std::env::var_os(FILHO).map(PathBuf::from) else { return };
    // Se quem o abriu sumir, ele não fica para sempre.
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(120));
        eprintln!("ninguém derrubou o filho");
        std::process::exit(3);
    });
    olheiro::ligar();
    let mut l = Loja::abrir_em(&pasta, false);
    mostrar_o_motivo();
    l.entrar("Ana", SENHA_ANA);
    let pedido: Value = serde_json::from_slice(&std::fs::read(pasta.join("pedido.json")).unwrap()).unwrap();
    olheiro::armar(diario(&l.db), std::env::var(PONTO).unwrap().parse().unwrap());
    let r = l.chamar(pedido["comando"].as_str().unwrap(), pedido["dados"].clone());
    parar(&olheiro::desarmar(), Some(r));
}

/// Avisa onde está e espera a queda.
fn parar(marcas: &[olheiro::Marca], resposta: Option<Value>) -> ! {
    let lista: Vec<Value> = marcas
        .iter()
        .map(|m| json!({ "noMeio": m.no_meio, "confirmou": m.confirmou, "diario": m.diario, "sql": m.sql }))
        .collect();
    println!("{AVISO}{}", json!({ "marcas": lista, "resposta": resposta }));
    loop {
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// Onde o filho estava quando caiu.
struct Queda {
    marcas: Vec<olheiro::Marca>,
    /// Só se a operação já tinha respondido.
    resposta: Option<Value>,
}

impl Queda {
    fn no_meio(&self) -> bool {
        self.resposta.is_none() && self.marcas.last().is_some_and(|m| m.no_meio)
    }

    fn onde(&self) -> String {
        match (&self.resposta, self.marcas.last()) {
            (Some(_), _) => "depois da resposta".into(),
            (None, Some(m)) => {
                format!("no comando {} ({})", self.marcas.len(), m.sql.chars().take(80).collect::<String>())
            }
            (None, None) => "antes de começar".into(),
        }
    }
}

/// Abre o filho em `pasta`, espera ele chegar ao ponto e o mata pelo número.
fn derrubar(pasta: &Path, ponto: usize) -> Queda {
    let mut filho = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "filho_grava_ate_cair", "--nocapture", "--test-threads=1"])
        .env(FILHO, pasta)
        .env(PONTO, ponto.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut saida = String::new();
    let mut aviso = None;
    for linha in BufReader::new(filho.stdout.take().unwrap()).lines() {
        let linha = linha.unwrap();
        // A linha pode vir depois do "test … " do programa de testes.
        if let Some(i) = linha.find(AVISO) {
            aviso = Some(serde_json::from_str::<Value>(&linha[i + AVISO.len()..]).unwrap());
            break;
        }
        saida += &linha;
        saida.push('\n');
    }
    let Some(aviso) = aviso else {
        let fim = filho.wait_with_output().unwrap();
        panic!("o filho acabou sozinho ({}):\n{saida}\n{}", fim.status, String::from_utf8_lossy(&fim.stderr));
    };
    filho.kill().unwrap();
    assert!(morreu_de_repente(filho.wait().unwrap()), "o filho tinha de morrer pela queda");
    let marca = |m: &Value| olheiro::Marca {
        no_meio: m["noMeio"] == true,
        confirmou: m["confirmou"] == true,
        diario: m["diario"].as_u64().unwrap(),
        sql: m["sql"].as_str().unwrap().into(),
    };
    let marcas = aviso["marcas"].as_array().unwrap().iter().map(marca).collect();
    Queda { marcas, resposta: Some(aviso["resposta"].clone()).filter(|r| !r.is_null()) }
}

#[cfg(unix)]
fn morreu_de_repente(s: ExitStatus) -> bool {
    std::os::unix::process::ExitStatusExt::signal(&s) == Some(libc::SIGKILL)
}

#[cfg(not(unix))]
fn morreu_de_repente(s: ExitStatus) -> bool {
    !s.success()
}

// ------------------------------------------------------------------------------------------------------ a foto do banco

type Foto = BTreeMap<String, Vec<String>>;

fn diario(db: &Path) -> PathBuf {
    let mut nome = db.as_os_str().to_owned();
    nome.push("-wal");
    nome.into()
}

fn abrir(db: &Path) -> Connection {
    let c = Connection::open(db).unwrap();
    c.busy_timeout(Duration::from_secs(30)).unwrap();
    c
}

/// Todas as linhas de todas as tabelas, menos as de [`FORA_DA_FOTO`], como estão no banco.
fn linhas_das_tabelas(c: &Connection) -> Foto {
    let nomes = |sql: &str, coluna: usize| -> Vec<String> {
        c.prepare(sql).unwrap().query_map([], |l| l.get(coluna)).unwrap().collect::<Result<_, _>>().unwrap()
    };
    let mut f = Foto::new();
    for t in nomes("SELECT name FROM sqlite_master WHERE type = 'table'", 0) {
        let fora = |coluna: &str| FORA_DA_FOTO.iter().any(|(tabela, col, _)| *tabela == t && *col == coluna);
        if !fora("") {
            let campos: Vec<String> = nomes(&format!("PRAGMA table_info({t})"), 1)
                .iter()
                .filter(|n| !fora(n))
                .map(|n| format!("'{n}=' || quote({n})"))
                .collect();
            f.insert(t.clone(), nomes(&format!("SELECT {} FROM {t}", campos.join(" || ' ' || ")), 0));
        }
    }
    f
}

/// As linhas do banco, em ordem, sem o registro de quem entrou e saiu (depois da queda se entra mais uma vez) e sem o contador
/// dos códigos das peças (um código dado e perdido na queda é pulado de propósito: veja `catalogo::faixas`). O que muda a
/// cada vez que se faz a mesma coisa vira um sinal: veja [`sem_o_que_muda`]. A hora que o caixa viu por último muda a cada
/// abertura e também vira um sinal; a pausa e as contas que estão fora, na mesma linha, continuam comparadas: veja
/// [`sem_a_hora_do_relogio`].
fn foto(c: &Connection, conhecidos: &BTreeSet<String>) -> Foto {
    let mut f = linhas_das_tabelas(c);
    for (tabela, linhas) in &mut f {
        linhas.retain(|l| match tabela.as_str() {
            "auditoria" => !["entrar", "sair"].iter().any(|a| l.contains(&format!(" acao='{a}' "))),
            "alteracao" => !["entrar", "sair"].iter().any(|a| l.contains(&format!("\"acao\":\"{a}\""))),
            "config" => !l.contains("chave='codigos_"),
            _ => true,
        });
        if tabela == "config" {
            linhas.iter_mut().for_each(|l| *l = sem_a_hora_do_relogio(l));
        }
        linhas.iter_mut().for_each(|l| *l = sem_o_que_muda(l, |id| conhecidos.contains(id)));
        linhas.sort();
    }
    f
}

/// Só na linha do relógio das contas (016 T102, `cadastros::sem_uso::relogio`), troca por um sinal o instante em
/// milissegundos. Nada mais dessa linha sai da comparação, nem número algum das outras linhas de `config`.
fn sem_a_hora_do_relogio(linha: &str) -> String {
    const MS: &str = "\"ms\":";
    if !linha.contains("chave='contas_relogio_local'") {
        return linha.to_string();
    }
    let mut partes = linha.split(MS);
    let mut saida = partes.next().unwrap_or_default().to_string();
    for parte in partes {
        let resto = parte.trim_start_matches(|c: char| c.is_ascii_digit());
        assert!(resto.len() < parte.len(), "o instante do relógio não é um número: {linha}");
        saida += MS;
        saida += "<instante>";
        saida += resto;
    }
    saida
}

/// Só o instante sai: a pausa, as contas de fora e as outras linhas de `config` continuam na comparação.
#[test]
fn so_a_hora_do_relogio_sai_da_foto() {
    let linha = |ms: &str, pausa: &str, fora: &str| {
        format!("chave='contas_relogio_local' valor='{{\"maior\":{{\"ms\":{ms},\"local\":\"x\"}},\"pausa\":{pausa},\"fora\":{fora}}}'")
    };
    let foto = |ms, pausa, fora| sem_a_hora_do_relogio(&linha(ms, pausa, fora));
    let certa = foto("1798594263289", "null", "{}");
    assert_eq!(certa, linha("<instante>", "null", "{}"));
    assert_eq!(certa, foto("1798594267128", "null", "{}"));
    let pausa = "{\"id\":\"a\",\"observado\":{\"ms\":5,\"local\":\"x\"}}";
    assert_ne!(certa, foto("1798594263289", pausa, "{}"));
    assert_ne!(certa, foto("1798594263289", "null", "{\"conta\":[\"a\",\"b\"]}"));
    let outra = "chave='caixa_loja' valor='{\"ms\":1798594263289}'";
    assert_eq!(sem_a_hora_do_relogio(outra), outra);
}

/// Os números sorteados (os ids) que já estão no banco.
fn sorteados(c: &Connection) -> BTreeSet<String> {
    let mut achados = BTreeSet::new();
    for linha in linhas_das_tabelas(c).values().flatten() {
        sem_o_que_muda(linha, |id| achados.insert(id.to_string()));
    }
    achados
}

/// Troca por um sinal os dias, as horas, os números sorteados que não são `conhecido` e os códigos das peças e das
/// pessoas novas (cada cópia da loja dá os dela, com outro prefixo: veja [`tem_um_codigo`]).
fn sem_o_que_muda(texto: &str, mut conhecido: impl FnMut(&str) -> bool) -> String {
    let mut saida = String::with_capacity(texto.len());
    let mut resto = texto;
    // Todas as formas começam por um algarismo (hexadecimal ou não): o que vem antes passa direto.
    while let Some(i) = resto.find(|c: char| c.is_ascii_hexdigit()) {
        saida += &resto[..i];
        resto = &resto[i..];
        if let Some(id) = tem_a_forma(resto, "xxxxxxxx-xxxx-xxxx-xxxx-xxxxxxxxxxxx") {
            saida += if conhecido(id) { id } else { "<novo>" };
            resto = &resto[id.len()..];
        } else if let Some(dia) = tem_a_forma(resto, "dddd-dd-dd").or_else(|| tem_a_forma(resto, "dd/dd/dddd")) {
            saida += "<dia>";
            resto = &resto[dia.len()..];
        } else if let Some(hora) = tem_a_forma(resto, "dd:dd") {
            saida += "<hora>";
            resto = resto[hora.len()..].trim_start_matches(|c: char| c.is_ascii_digit() || ":.".contains(c));
        } else if let Some(codigo) = tem_um_codigo(resto).filter(|_| !saida.ends_with(|c: char| c.is_alphanumeric())) {
            saida += "<código>";
            resto = &resto[codigo.len()..];
        } else {
            saida += &resto[..1];
            resto = &resto[1..];
        }
    }
    saida + resto
}

/// O código automático no começo de `texto`, se ele é uma palavra inteira: "C", os doze símbolos do prefixo do caixa, o
/// hífen e a contagem (`catalogo::faixas::prefixo`), ou o mesmo em minúsculas, com e sem o hífen, como a busca guarda.
fn tem_um_codigo(texto: &str) -> Option<&str> {
    let fim = texto.find(|c: char| !c.is_ascii_alphanumeric() && c != '-').unwrap_or(texto.len());
    let palavra = &texto[..fim];
    let (prefixo, contagem) = palavra.split_once('-').or_else(|| palavra.split_at_checked(13))?;
    let caixa = |c: char| c.is_ascii_uppercase() == palavra.starts_with('C') || c.is_ascii_digit();
    let certo = prefixo.len() == 13
        && prefixo.starts_with(['C', 'c'])
        && prefixo.chars().all(|c| c.is_ascii_alphanumeric() && caixa(c))
        && (4..=6).contains(&contagem.len())
        && contagem.bytes().all(|b| b.is_ascii_digit());
    certo.then_some(palavra)
}

/// Só o código automático vira um sinal: o que a pessoa digitou, o de barras e um pedaço de outra palavra ficam.
#[test]
fn so_o_codigo_automatico_vira_um_sinal() {
    let troca = |t: &str| sem_o_que_muda(t, |_| true);
    assert_eq!(troca("codigo='C7FG0J2V1WMHG-0001' x"), "codigo='<código>' x");
    assert_eq!(
        troca("busca='filtro c7fg0j2v1wmhg-0012 c7fg0j2v1wmhg0012 789'"),
        "busca='filtro <código> <código> 789'"
    );
    for fica in [
        "'7891234567895'",
        "'C-0001'",
        "'C7FG0J2V1WMHG'",
        "'C7FG0J2V1WMHG-A001'",
        "'xC7FG0J2V1WMHG-0001'",
        "'C7FG0J2V1WMHG-00011234'",
        "'C7fG0J2V1WMHG-0001'",
    ] {
        assert_eq!(troca(fica), fica);
    }
}

/// O começo de `texto`, se ele tem esta forma (`x`: algarismo hexadecimal; `d`: algarismo; o resto, igual).
fn tem_a_forma<'a>(texto: &'a str, forma: &str) -> Option<&'a str> {
    let inicio = texto.as_bytes().get(..forma.len())?;
    let serve = inicio.iter().zip(forma.bytes()).all(|(c, f)| match f {
        b'x' => c.is_ascii_hexdigit(),
        b'd' => c.is_ascii_digit(),
        f => *c == f,
    });
    serve.then(|| &texto[..forma.len()])
}

// --------------------------------------------------------------------------------------------------- as quatro provas

/// Uma operação e a loja pronta para ela (com o Rustinho fechado).
struct Caso {
    nome: &'static str,
    loja: Loja,
    comando: &'static str,
    dados: Value,
    /// Vazio: a operação é uma coisa só. A entrada de várias notas confirma uma nota de cada vez, e a marca da operação
    /// depois de todas: aqui, os pedidos com cada combinação de notas (no lugar 0, só a primeira; no 1, só a segunda; no
    /// 2, as duas; no 3, só a terceira...), menos o de todas. Cada nota tem de estar inteira.
    por_partes: Vec<Value>,
    /// O que a operação inteira deixa no banco: (consulta, a conta certa).
    deixa: Vec<(String, i64)>,
}

/// O caso e o que se espera do banco depois de cada prova.
struct Prova<'a> {
    caso: &'a Caso,
    conhecidos: BTreeSet<String>,
    /// As fotos em que o banco pode estar: sem a operação, com cada combinação de partes inteiras e com ela toda.
    estados: Vec<Foto>,
}

fn provar(mut caso: Caso) {
    olheiro::ligar();
    disco::ligar();
    caso.loja.fechar();
    // O Rustinho guarda as horas em segundos. No segundo do preparo, a operação regravaria alguns vínculos com a mesma hora
    // (sem mudança para o histórico) e deixaria menos linhas do que em qualquer outro.
    std::thread::sleep(Duration::from_millis(1100));
    // Sem folga nas páginas, a operação precisa de espaço novo logo no começo (para o disco cheio pegar no meio).
    let c = abrir(&caso.loja.db);
    c.execute_batch("VACUUM").unwrap();
    let conhecidos = sorteados(&c);
    drop(c);
    std::fs::write(
        caso.loja.pasta.join("pedido.json"),
        json!({ "comando": caso.comando, "dados": caso.dados }).to_string(),
    )
    .unwrap();

    let mut p = Prova { caso: &caso, conhecidos, estados: Vec::new() };
    // Sem a operação, e com cada combinação de partes.
    let l = p.copiar();
    p.estados.push(p.reabrir(&l).1);
    for parte in &caso.por_partes {
        let l = p.copiar();
        let mut aberta = p.reabrir(&l).0;
        aberta.ok(caso.comando, parte.clone());
        p.estados.push(p.foto(&aberta));
    }
    // Inteira: a queda depois da resposta.
    let l = p.copiar();
    let inteira = derrubar(&l.pasta, usize::MAX);
    let r = inteira.resposta.as_ref().unwrap();
    assert!(r["ok"] == true && r["dados"]["erros"].as_array().is_none_or(Vec::is_empty), "{}: {r}", caso.nome);
    let no_disco = [&l.db, &diario(&l.db)].map(|a| std::fs::read(a).unwrap());
    let (aberta, depois) = p.reabrir(&l);
    for (sql, certo) in &caso.deixa {
        assert_eq!(aberta.numero(sql), *certo, "{}: {sql}", caso.nome);
    }
    assert!(!p.estados.contains(&depois), "{}: a operação não mudou nada", caso.nome);
    p.estados.push(depois);
    drop(aberta);

    let quedas = p.quedas(&inteira.marcas);
    let cortes = p.falta_de_luz(&l, &no_disco, inteira.marcas[0].diario);
    let cheios = p.disco_cheio();
    let mut l = p.outra_loja();
    let na_confirmacao = p.disco_cheio_na_confirmacao(&mut l);
    let por_tabela = p.sem_espaco_numa_tabela(&mut l);
    // Nada disso ficou no banco: aberto de novo, ele está como antes, e a operação passa.
    l.fechar();
    assert_eq!(p.conferir(&l, "com espaço de novo"), 0, "{}", caso.nome);
    println!("{}: {quedas}; {cortes}; {cheios}; {na_confirmacao}; {por_tabela}", caso.nome);
}

impl Prova<'_> {
    /// Uma cópia da loja do caso, só para uma prova.
    fn copiar(&self) -> Loja {
        copiar_loja(&self.caso.loja.pasta, self.caso.nome)
    }

    fn foto(&self, l: &Loja) -> Foto {
        let mut f = foto(&l.conexao(), &self.conhecidos);
        if !self.caso.por_partes.is_empty() {
            f.remove("operacao_feita");
        }
        f
    }

    /// O Rustinho aberto de novo na mesma pasta, com a Ana, e a foto do que ele achou.
    fn reabrir(&self, l: &Loja) -> (Loja, Foto) {
        let mut aberta = Loja::abrir_em(&l.pasta, false);
        aberta.entrar("Ana", SENHA_ANA);
        let f = self.foto(&aberta);
        (aberta, f)
    }

    /// Em qual dos estados inteiros o banco está. Pela metade reprova, com a diferença.
    fn qual_estado(&self, f: &Foto, onde: &str) -> usize {
        self.estados.iter().position(|e| e == f).unwrap_or_else(|| {
            let d: Vec<String> = self
                .estados
                .iter()
                .enumerate()
                .map(|(i, e)| format!("do estado {i}:\n  {}", diferencas(e, f).join("\n  ")))
                .collect();
            panic!("{}, {onde}: ficou pela metade. Diferenças\n{}", self.caso.nome, d.join("\n"))
        })
    }

    /// Depois da queda: o banco abre íntegro, com a operação inteira ou sem ela; o mesmo pedido, repetido, passa e
    /// não deixa nada em dobro. Devolve o estado em que a queda deixou o banco.
    fn conferir(&self, l: &Loja, onde: &str) -> usize {
        let nome = self.caso.nome;
        let (mut aberta, f) = self.reabrir(l);
        integro(&aberta, nome, onde);
        let estado = self.qual_estado(&f, onde);
        self.repetir(&mut aberta, estado, onde);
        estado
    }

    /// O mesmo pedido, de novo, no banco que está neste estado: passa e fica inteiro, sem nada em dobro.
    fn repetir(&self, aberta: &mut Loja, estado: usize, onde: &str) {
        let nome = self.caso.nome;
        let r = aberta.chamar(self.caso.comando, self.caso.dados.clone());
        let ultimo = self.estados.len() - 1;
        if self.caso.por_partes.is_empty() {
            assert_eq!(r["ok"], true, "{nome}, {onde}: repetida, não passou: {r}");
            assert_eq!(r["repetida"] == true, estado == ultimo, "{nome}, {onde}: {r}");
        }
        assert_eq!(
            self.qual_estado(&self.foto(aberta), &format!("{onde}, repetida")),
            ultimo,
            "{nome}, {onde}: repetida, a operação não ficou inteira ({r})"
        );
    }

    /// A primeira prova: o filho cai em pontos espalhados pela operação.
    fn quedas(&self, marcas: &[olheiro::Marca]) -> String {
        let (mut no_meio, mut sem, mut com) = (0, 0, 0);
        let pontos = pontos(marcas);
        for ponto in &pontos {
            let l = self.copiar();
            let q = derrubar(&l.pasta, *ponto);
            no_meio += usize::from(q.no_meio());
            let estado = self.conferir(&l, &format!("queda {}", q.onde()));
            sem += usize::from(estado == 0);
            com += usize::from(estado > 0);
        }
        assert!(no_meio > 0, "{}: nenhuma queda caiu no meio da gravação", self.caso.nome);
        assert!(sem > 0 && com > 0, "{}: as quedas não pegaram os dois lados ({sem} e {com})", self.caso.nome);
        format!(
            "{} quedas em {} comandos, {no_meio} no meio da gravação ({sem} sem a operação, {com} com ela)",
            pontos.len(),
            marcas.len()
        )
    }

    /// A segunda: a luz acaba enquanto o SQLite escreve o diário, e do que ele escreveu na operação sobra só um pedaço. O
    /// banco e o diário voltam para a mesma pasta (noutra, o Rustinho os trata como uma cópia da loja).
    fn falta_de_luz(&self, l: &Loja, [banco, inteiro]: &[Vec<u8>; 2], comeco: u64) -> String {
        let (comeco, fim) = (comeco as usize, inteiro.len());
        assert!(fim > comeco, "{}: a operação não passou pelo diário", self.caso.nome);
        let mut sem = 0;
        let cortes: Vec<usize> = (1..CORTES).map(|i| comeco + (fim - comeco) * i / CORTES).chain([fim - 1]).collect();
        for tamanho in &cortes {
            std::fs::write(&l.db, banco).unwrap();
            std::fs::write(diario(&l.db), &inteiro[..*tamanho]).unwrap();
            let estado = self.conferir(l, &format!("falta de luz com {tamanho} de {fim} do diário"));
            sem += usize::from(estado + 1 < self.estados.len());
        }
        assert!(sem > 0, "{}: nenhum corte pegou a confirmação", self.caso.nome);
        format!("{} cortes do diário ({sem} sem a operação toda)", cortes.len())
    }

    /// A terceira: o banco não pode crescer mais que `folga` páginas, e a folga aumenta até a operação caber. Uma operação
    /// pequena pode caber toda no que sobra das últimas páginas, e aí o disco não enche. Cada saída e entrada da Ana, que não
    /// vão para a foto, ocupam um pouco dessa sobra: ela entra mais vezes até faltar espaço no meio da gravação.
    fn disco_cheio(&self) -> String {
        const ATE: usize = 20;
        (0..ATE)
            .find_map(|entradas| self.disco_cheio_depois_de(entradas))
            .unwrap_or_else(|| panic!("{}: o disco nunca encheu no meio da gravação", self.caso.nome))
    }

    /// `None` se o disco não encheu no meio da gravação.
    fn disco_cheio_depois_de(&self, entradas: usize) -> Option<String> {
        let nome = self.caso.nome;
        let l = self.copiar();
        let (mut aberta, f) = self.reabrir(&l);
        for _ in 0..entradas {
            aberta.entrar("Ana", SENHA_ANA);
        }
        let mut estado = self.qual_estado(&f, "antes do disco cheio");
        let mut dados = self.caso.dados.clone();
        let (mut recusas, mut no_meio) = (0, 0);
        let mut tamanho = None;
        for folga in 0.. {
            aberta.ok("caixa_estado", json!({}));
            // SAFETY: o serviço de `aberta`, que acabou de atender o pedido acima, continua aberto.
            unsafe {
                olheiro::na_ultima_conexao(|c| {
                    let numero = |sql: &str| c.query_row(sql, [], |l| l.get::<_, i64>(0)).unwrap();
                    let cheio = *tamanho.get_or_insert_with(|| numero("PRAGMA page_count")) + folga;
                    assert_eq!(numero(&format!("PRAGMA max_page_count = {cheio}")), cheio, "{nome}: o limite pegou");
                })
            };
            let notas = notas_em_compras(&aberta);
            olheiro::armar(diario(&aberta.db), usize::MAX);
            let r = aberta.chamar(self.caso.comando, dados.clone());
            let marcas = olheiro::desarmar();
            let onde = format!("disco cheio com {folga} páginas de folga");
            let agora = self.sem_mentir(&aberta, &r, &notas, &onde);
            if recusa(&r).is_none() {
                assert_eq!(agora, self.estados.len() - 1, "{nome}, {onde}: passou sem estar inteira ({r})");
                break;
            }
            // No número do estado, cada parte é um algarismo binário.
            assert_eq!(agora & estado, estado, "{nome}, {onde}: perdeu o que já estava gravado");
            estado = agora;
            if r["ok"] == true {
                // As notas que couberam entraram e a tela já respondeu: tentar de novo é outro pedido.
                dados["chaveOperacao"] = json!(format!("outra-{folga}"));
            }
            recusas += 1;
            no_meio += usize::from(marcas.iter().any(|m| m.no_meio));
            assert!(folga < 2000, "{nome}: com {folga} páginas de folga, a operação ainda não coube");
        }
        integro(&aberta, nome, "com espaço de novo");
        (no_meio > 0).then(|| format!("{recusas} vezes com o disco cheio, {no_meio} no meio da gravação"))
    }

    /// Com o disco cheio, a frase certa, e a resposta diz o que ficou no banco: recusada, nada mudou; aceita, está inteira
    /// (na entrada das notas, as que ela diz que entraram, e um motivo para cada uma que não). Devolve o estado do banco.
    fn sem_mentir(&self, l: &Loja, r: &Value, notas_de_antes: &BTreeSet<String>, onde: &str) -> usize {
        let nome = self.caso.nome;
        let estado = self.qual_estado(&self.foto(l), onde);
        if let Some(frase) = recusa(r) {
            assert!(frase.ends_with(FRASE_DISCO_CHEIO), "{nome}, {onde}: a tela recebeu \"{frase}\"");
        }
        if !self.caso.por_partes.is_empty() {
            let arquivos = self.caso.dados["caminhos"].as_array().unwrap().len();
            as_notas_da_resposta(l, r, notas_de_antes, arquivos, &format!("{nome}, {onde}"));
        } else if r["ok"] == true {
            assert_eq!(estado, self.estados.len() - 1, "{nome}, {onde}: disse que gravou, e não gravou ({r})");
        } else {
            assert_eq!(estado, 0, "{nome}, {onde}: recusou e gravou");
        }
        estado
    }

    /// A quarta: o disco enche em cada confirmação e logo depois dela. `l` é a loja aberta e, no fim, está como no começo.
    fn disco_cheio_na_confirmacao(&self, l: &mut Loja) -> String {
        let (nome, ultimo) = (self.caso.nome, self.estados.len() - 1);
        let (_, uso) = self.gravar_ate_encher(&mut self.outra_loja(), usize::MAX);
        let pontos = escritas_para_encher(&uso);
        let (mut recusas, mut na_confirmacao, mut em_parte) = (0, 0, 0);
        for cabem in &pontos {
            let onde = format!("disco cheio na escrita {cabem} de {}", uso.escritas);
            let (r, uso) = self.gravar_ate_encher(l, *cabem);
            let estado = self.sem_mentir(l, &r, &BTreeSet::new(), &onde);
            recusas += usize::from(recusa(&r).is_some());
            na_confirmacao += usize::from(estado != ultimo && uso.recusou.is_some_and(|sql| sql == "COMMIT"));
            em_parte += usize::from(estado != 0 && estado != ultimo);
            // Com espaço de novo, o mesmo pedido passa. Se nada entrou, a loja serve para a próxima vez.
            if estado != 0 {
                self.repetir(l, estado, &onde);
                *l = self.outra_loja();
            }
        }
        assert!(na_confirmacao > 0, "{nome}: o disco nunca encheu na confirmação");
        assert_eq!(em_parte > 0, !self.caso.por_partes.is_empty(), "{nome}: {em_parte} vezes com só uma parte");
        format!("{recusas} vezes com o disco cheio ao confirmar, {na_confirmacao} na confirmação dela")
    }

    /// Uma cópia da loja, com o Rustinho aberto e a Ana.
    fn outra_loja(&self) -> Loja {
        let mut l = self.copiar();
        l.reabrir();
        l.entrar("Ana", SENHA_ANA);
        l
    }

    fn gravar_ate_encher(&self, l: &mut Loja, cabem: usize) -> (Value, disco::Uso) {
        chamar_ate_encher(l, self.caso.comando, &self.caso.dados, cabem)
    }

    /// Falta espaço só para uma tabela: a operação que ignorasse essa falha ficaria sem o que ia nela. `l`, como acima.
    fn sem_espaco_numa_tabela(&self, l: &mut Loja) -> String {
        let nome = self.caso.nome;
        let (antes, depois) = (&self.estados[0], self.estados.last().unwrap());
        let tabelas: Vec<&String> = depois.keys().filter(|t| antes.get(*t) != depois.get(*t)).collect();
        assert!(tabelas.len() > 3, "{nome}: só mudou {tabelas:?}");
        for tabela in &tabelas {
            let onde = format!("sem espaço para {tabela}");
            l.ok("caixa_estado", json!({}));
            // SAFETY: o serviço de `l`, que acabou de atender o pedido acima, continua aberto.
            unsafe { olheiro::na_ultima_conexao(|c| tirar_o_espaco(c, tabela)) };
            let r = l.chamar(self.caso.comando, self.caso.dados.clone());
            assert!(recusa(&r).is_some(), "{nome}, {onde}: a falha foi ignorada ({r})");
            if self.sem_mentir(l, &r, &BTreeSet::new(), &onde) != 0 {
                *l = self.outra_loja();
                continue;
            }
            l.ok("caixa_estado", json!({}));
            // SAFETY: como acima.
            unsafe { olheiro::na_ultima_conexao(devolver_o_espaco) };
        }
        format!("sem espaço em cada uma de {} tabelas", tabelas.len())
    }
}

/// Faz o pedido com espaço no disco para `cabem` escritas do diário.
fn chamar_ate_encher(l: &mut Loja, comando: &str, dados: &Value, cabem: usize) -> (Value, disco::Uso) {
    olheiro::armar(diario(&l.db), usize::MAX);
    disco::encher(cabem);
    let r = l.chamar(comando, dados.clone());
    let uso = disco::esvaziar();
    olheiro::desarmar();
    (r, uso)
}

/// Quantas escritas cabem em cada prova: nenhuma, a metade e, em cada confirmação, até a última página dela (que falha) e
/// até o fim dela (falha a escrita seguinte).
fn escritas_para_encher(uso: &disco::Uso) -> Vec<usize> {
    if std::env::var_os(TODOS).is_some() {
        return (0..uso.escritas).collect();
    }
    let mut p = BTreeSet::from([0, uso.escritas / 2]);
    p.extend(uso.confirmacoes.iter().flat_map(|n| [*n, n + 2]));
    p.into_iter().filter(|n| *n < uso.escritas).collect()
}

/// Daqui em diante, nesta conexão, gravar em `tabela` é como o disco cheio: a gravação falha com o erro dele.
fn tirar_o_espaco(c: &Connection, tabela: &str) {
    let como = FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_INNOCUOUS;
    let falhar = |_: &Context| -> rusqlite::Result<i64> {
        Err(rusqlite::Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_FULL), None))
    };
    c.create_scalar_function("sem_espaco", 0, como, falhar).unwrap();
    for acao in ["INSERT", "UPDATE", "DELETE"] {
        c.execute_batch(&format!(
            "CREATE TEMP TRIGGER sem_espaco_{acao} BEFORE {acao} ON main.{tabela} BEGIN SELECT sem_espaco(); END"
        ))
        .unwrap();
    }
}

fn devolver_o_espaco(c: &Connection) {
    for acao in ["INSERT", "UPDATE", "DELETE"] {
        c.execute_batch(&format!("DROP TRIGGER temp.sem_espaco_{acao}")).unwrap();
    }
}

fn notas_em_compras(l: &Loja) -> BTreeSet<String> {
    let c = l.conexao();
    let mut s = c.prepare("SELECT numero FROM compra").unwrap();
    let numeros = s.query_map([], |l| l.get(0)).unwrap();
    numeros.collect::<Result<_, _>>().unwrap()
}

/// As notas em Compras são as de antes e as que a resposta diz que entraram, e cada arquivo tem a sua linha nela; recusada,
/// nenhuma entrou.
fn as_notas_da_resposta(l: &Loja, r: &Value, de_antes: &BTreeSet<String>, arquivos: usize, onde: &str) {
    let lista = |nome: &str| r["dados"][nome].as_array().map_or(&[][..], Vec::as_slice);
    let novas = lista("compras").iter().map(|c| c["numero"].as_str().unwrap().to_string());
    let ditas: BTreeSet<String> = de_antes.iter().cloned().chain(novas).collect();
    assert_eq!(notas_em_compras(l), ditas, "{onde}: a resposta desmente o que ficou em Compras ({r})");
    if r["ok"] == true {
        let contados = lista("compras").len() + lista("erros").len() + lista("conflitos").len();
        let ja_estavam = r["dados"]["jaEmCompras"].as_u64().unwrap_or(0) as usize;
        assert_eq!(contados + ja_estavam, arquivos, "{onde}: falta um arquivo na resposta ({r})");
    }
}

/// O banco abre sem defeito e sem linha solta.
fn integro(l: &Loja, nome: &str, onde: &str) {
    let c = l.conexao();
    let texto: String = c.query_row("PRAGMA integrity_check", [], |l| l.get(0)).unwrap();
    assert_eq!(texto, "ok", "{nome}, {onde}: o banco ficou com defeito");
    let soltas: i64 = c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |l| l.get(0)).unwrap();
    assert_eq!(soltas, 0, "{nome}, {onde}: linhas soltas");
}

/// A frase que a tela mostra quando a operação não passou (na entrada das notas, a da nota que não entrou).
fn recusa(r: &Value) -> Option<String> {
    if r["ok"] == true {
        return r["dados"]["erros"].as_array()?.first().map(|e| e.as_str().unwrap().to_string());
    }
    Some(r["erro"].as_str().unwrap().to_string())
}

fn copiar_loja(de: &Path, nome: &str) -> Loja {
    fn copiar(de: &Path, para: &Path) {
        std::fs::create_dir_all(para).unwrap();
        for e in std::fs::read_dir(de).unwrap().flatten() {
            let nome = e.file_name();
            // O `-shm` é a memória do SQLite, e a luz a leva embora; a trava é de quem está aberto.
            if e.path().is_dir() {
                copiar(&e.path(), &para.join(nome));
            } else if !["-shm", ".trava"].iter().any(|fim| nome.to_string_lossy().ends_with(fim)) {
                std::fs::copy(e.path(), para.join(nome)).unwrap();
            }
        }
    }
    let pasta = pasta_nova(nome);
    copiar(de, &pasta);
    Loja { s: None, db: pasta.join("rustinho.db"), pasta, dona: true }
}

/// Os pontos em que o filho cai: o primeiro e o último comando, outros espalhados pela operação e os de maior risco, em
/// volta de cada confirmação (o comando que a faz, ainda sem fazer, e o seguinte, com ela feita).
fn pontos(marcas: &[olheiro::Marca]) -> Vec<usize> {
    let todos: Vec<usize> = (1..=marcas.len()).collect();
    if std::env::var_os(TODOS).is_some() {
        return todos;
    }
    let confirmacoes: Vec<usize> = todos.iter().copied().filter(|n| marcas[n - 1].confirmou).collect();
    let mut p = BTreeSet::from([1, marcas.len()]);
    p.extend(espalhados(&todos));
    p.extend(espalhados(&confirmacoes).flat_map(|n| [n - 1, n]));
    p.into_iter().collect()
}

/// Até [`ESPALHADOS`] desta lista, com a mesma distância entre eles.
fn espalhados(lista: &[usize]) -> impl Iterator<Item = usize> + '_ {
    let quantos = lista.len().min(ESPALHADOS);
    (0..quantos).map(move |i| lista[(2 * i + 1) * lista.len() / (2 * quantos)])
}

// -------------------------------------------------------------------------------------------------------- as operações

fn loja_nova(nome: &str) -> Loja {
    let l = Loja::nova(nome);
    mostrar_o_motivo();
    l
}

/// Em `--release`, o Rustinho aberto só anota onde houve um pânico. Aqui, o motivo da reprovação volta a aparecer.
fn mostrar_o_motivo() {
    drop(std::panic::take_hook());
}

/// Uma loja com o caixa aberto, a cliente Dora e seis peças de R$ 50,00.
fn loja_com_pecas(nome: &str) -> (Loja, String, Vec<String>) {
    let mut l = loja_nova(nome);
    let dora = l.pessoa("cliente", "Dora do Táxi");
    let pecas = ["Correia", "Vela", "Filtro de ar", "Pastilha", "Lâmpada", "Bieleta"];
    let pecas = pecas.iter().map(|n| l.peca(n, "20", "50", "10")).collect();
    l.abrir_caixa();
    (l, dora, pecas)
}

/// Seis peças pagas em dinheiro, Pix e três parcelas no crediário.
fn pedido_da_venda(dora: &str, pecas: &[String], chave: &str) -> Value {
    let itens: Vec<Value> = pecas.iter().map(|p| json!({ "produtoId": p, "quantidade": "1" })).collect();
    json!({
        "itens": itens, "tabela": 1, "clienteId": dora, "parcelas": 3, "chaveOperacao": chave,
        "pagamentos": [{ "forma": "dinheiro", "valor": "100" }, { "forma": "pix", "valor": "50" },
                       { "forma": "crediario", "valor": "150" }],
    })
}

fn conta(sql: &str, certo: i64) -> (String, i64) {
    (format!("SELECT COUNT(*) FROM {sql}"), certo)
}

fn estoque(certo: i64) -> (String, i64) {
    ("SELECT SUM(quantidade) / 1000 FROM estoque_movimento".into(), certo)
}

#[test]
fn a_venda_fica_inteira_ou_nao_existe() {
    let (loja, dora, pecas) = loja_com_pecas("venda");
    provar(Caso {
        nome: "venda",
        loja,
        comando: "venda_concluir",
        dados: pedido_da_venda(&dora, &pecas, "venda-1"),
        por_partes: vec![],
        deixa: vec![
            conta("venda", 1),
            conta("venda_item", 6),
            conta("venda_pagamento", 3),
            conta("conta_receber", 3),
            conta("estoque_movimento WHERE tipo = 'venda'", 6),
            estoque(54),
            conta("operacao_feita WHERE comando = 'venda_concluir'", 1),
        ],
    });
}

#[test]
fn a_venda_que_vem_do_rascunho_fica_inteira_ou_nao_existe() {
    let (mut loja, dora, pecas) = loja_com_pecas("rascunho");
    let mut dados = pedido_da_venda(&dora, &pecas, "rascunho-1");
    let guardar = json!({ "tipo": "venda", "titulo": "Carrinho", "estado": { "itens": dados["itens"] } });
    dados["trabalhoId"] = loja.ok("trabalho_guardar", guardar)["id"].clone();
    provar(Caso {
        nome: "venda do rascunho",
        loja,
        comando: "venda_concluir",
        dados,
        por_partes: vec![],
        deixa: vec![conta("venda", 1), conta("trabalho_conclusao WHERE comando = 'venda_concluir'", 1), estoque(54)],
    });
}

/// A Dora com três parcelas de R$ 50,00.
fn loja_com_parcelas(nome: &str) -> (Loja, String, Vec<String>) {
    let (mut l, dora, pecas) = loja_com_pecas(nome);
    l.ok("venda_concluir", pedido_da_venda(&dora, &pecas, "a-prazo"));
    let parcelas = l
        .conexao()
        .prepare("SELECT id FROM conta_receber ORDER BY vencimento")
        .unwrap()
        .query_map([], |l| l.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    (l, dora, parcelas)
}

#[test]
fn o_recebimento_de_uma_parcela_fica_inteiro_ou_nao_existe() {
    let (loja, dora, parcelas) = loja_com_parcelas("uma-parcela");
    provar(Caso {
        nome: "recebimento de uma parcela",
        loja,
        comando: "receber_baixar",
        dados: json!({ "clienteId": dora, "contas": [parcelas[0]], "valor": "50", "forma": "dinheiro",
                       "chaveOperacao": "uma-1" }),
        por_partes: vec![],
        deixa: vec![
            conta("recebimento", 1),
            conta("recebimento_parcela", 1),
            conta("conta_receber_saldo WHERE pago = valor", 1),
            conta("operacao_feita WHERE comando = 'receber_baixar'", 1),
        ],
    });
}

#[test]
fn o_recebimento_de_varias_parcelas_fica_inteiro_ou_nao_existe() {
    let (loja, dora, _) = loja_com_parcelas("varias-parcelas");
    provar(Caso {
        nome: "recebimento de várias parcelas",
        loja,
        comando: "receber_baixar",
        dados: json!({ "clienteId": dora, "contas": [], "valor": "120", "forma": "pix", "chaveOperacao": "varias-1" }),
        por_partes: vec![],
        deixa: vec![
            conta("recebimento", 1),
            conta("recebimento_parcela", 3),
            ("SELECT SUM(valor - pago) FROM conta_receber_saldo".into(), 3000),
        ],
    });
}

#[test]
fn a_devolucao_fica_inteira_ou_nao_existe() {
    let (mut loja, dora, pecas) = loja_com_pecas("devolucao");
    let mut venda = pedido_da_venda(&dora, &pecas, "vendida");
    venda["pagamentos"] = json!([{ "forma": "dinheiro", "valor": "300" }]);
    let venda = loja.ok("venda_concluir", venda)["id"].clone();
    let itens: Vec<Value> = loja.ok("devolucao_venda", json!({ "id": venda }))["itens"]
        .as_array()
        .unwrap()
        .iter()
        .take(4)
        .map(|i| json!({ "vendaItemId": i["vendaItemId"], "quantidade": "1", "defeito": false }))
        .collect();
    provar(Caso {
        nome: "devolução",
        loja,
        comando: "devolucao_gravar",
        dados: json!({ "vendaId": venda, "destino": "vale", "motivo": "não serviu", "itens": itens,
                       "chaveOperacao": "devolucao-1" }),
        por_partes: vec![],
        deixa: vec![
            conta("devolucao", 1),
            conta("devolucao_item", 4),
            ("SELECT SUM(valor) FROM vale".into(), 20000),
            estoque(58),
            conta("operacao_feita WHERE comando = 'devolucao_gravar'", 1),
        ],
    });
}

/// Três notas de compra de uma vez, com peças que a loja não tinha: cada nota entra inteira, com as peças dela.
#[test]
fn cada_nota_de_compra_entra_inteira_ou_nao_entra() {
    let loja = loja_nova("notas");
    cnpj_da_nota_de_exemplo(&loja);
    // De três fornecedores: sem código repetido entre elas, cada uma entra igual, sozinha ou com as outras.
    let testes = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let notas = [
        "pki/xml/r13_venda.xml",
        "pki/xml/acervo/exportacao/compras/nf501.xml",
        "pki/xml/codigos/nf601_patral_00008373.xml",
    ];
    let notas = notas.map(|n| testes.join(n).display().to_string());
    // Em `quais`, cada nota é um algarismo binário.
    let pedido = |quais: usize| {
        let escolhidas: Vec<&String> = (0..3).filter(|n| quais >> n & 1 == 1).map(|n| &notas[n]).collect();
        json!({ "caminhos": escolhidas, "chaveOperacao": format!("notas-{quais}") })
    };
    provar(Caso {
        nome: "entrada das notas de compra",
        comando: "compra_importar",
        dados: pedido(0b111),
        por_partes: (1..0b111).map(pedido).collect(),
        deixa: vec![conta("compra", 3), conta("estoque_movimento", 0)],
        loja,
    });
}

/// O que se viu com o disco enchendo em cada ponto da entrada das notas.
#[derive(Default)]
struct ComODiscoCheio {
    /// A tela recebeu a recusa, e nada entrou.
    recusadas: usize,
    /// Todas as notas entraram, e faltou espaço para a lista do que ficou esperando.
    sem_espera: usize,
    /// Só faltou espaço para a marca da operação.
    sem_marca: usize,
}

/// O disco enche em cada confirmação da entrada destes arquivos numa loja com este CNPJ. A resposta diz o que entrou e, com
/// espaço de novo, repetir completa sem nada em dobro. `certo`: quantos entram, quantos são de outro CNPJ e quantos não
/// servem.
fn notas_com_o_disco_cheio(nome: &str, cnpj: &str, arquivos: &[(&str, String)], certo: [usize; 3]) -> ComODiscoCheio {
    olheiro::ligar();
    disco::ligar();
    let mut loja = loja_nova(nome);
    loja.executar(&format!("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '{cnpj}')"));
    let caminhos: Vec<PathBuf> = arquivos.iter().map(|(nome, _)| loja.pasta.join(nome)).collect();
    for (caminho, (_, xml)) in caminhos.iter().zip(arquivos) {
        std::fs::write(caminho, xml).unwrap();
    }
    loja.fechar();
    let dados = json!({ "caminhos": caminhos, "guardarEspera": true, "chaveOperacao": "notas-1" });
    let outra_loja = || {
        let mut l = copiar_loja(&loja.pasta, nome);
        l.reabrir();
        l.entrar("Ana", SENHA_ANA);
        l
    };
    let ficou = |l: &mut Loja| {
        let pecas = l.numero("SELECT COUNT(*) FROM produto");
        ((notas_em_compras(l), pecas), l.ok("compras_espera", json!({})))
    };
    let mut l = outra_loja();
    let vazia = ficou(&mut l);
    let (certa, uso) = chamar_ate_encher(&mut l, "compra_importar", &dados, usize::MAX);
    let quantos = ["compras", "conflitos", "erros"].map(|n| certa["dados"][n].as_array().map_or(0, Vec::len));
    assert_eq!(quantos, certo, "{nome}: {certa}");
    let inteira = ficou(&mut l);
    let com_espaco_de_novo = |l: &mut Loja, onde: &str| {
        l.ok("compra_importar", dados.clone());
        let depois = ficou(l);
        assert_eq!(depois.0, inteira.0, "{onde}: repetida, a entrada das notas não ficou como a de uma vez só");
        // Uma nota sozinha que já está em Compras é recusada com o motivo, que fica na lista.
        if arquivos.len() > 1 {
            assert_eq!(depois.1, inteira.1, "{onde}: repetida, a lista do que espera não ficou como a de uma vez só");
        }
    };
    let mut visto = ComODiscoCheio::default();
    l = outra_loja();
    for cabem in escritas_para_encher(&uso) {
        let onde = format!("{nome}, disco cheio na escrita {cabem} de {}", uso.escritas);
        let (r, _) = chamar_ate_encher(&mut l, "compra_importar", &dados, cabem);
        as_notas_da_resposta(&l, &r, &BTreeSet::new(), arquivos.len(), &onde);
        let agora = ficou(&mut l);
        if r["ok"] == true {
            assert_eq!(r["dados"]["conflitos"], certa["dados"]["conflitos"], "{onde}: {r}");
            if agora.0 == vazia.0 {
                assert_eq!(agora.1, inteira.1, "{onde}: nada entrou, a lista não foi guardada, e a tela não soube");
            } else if agora.0 == inteira.0 {
                let marcadas = l.numero("SELECT COUNT(*) FROM operacao_feita WHERE comando = 'compra_importar'");
                visto.sem_espera += usize::from(agora.1 != inteira.1);
                visto.sem_marca += usize::from(agora.1 == inteira.1 && marcadas == 0);
            }
        } else {
            assert_eq!(r["erro"], FRASE_DISCO_CHEIO, "{onde}");
            assert_eq!(agora, vazia, "{onde}: recusou e gravou");
            visto.recusadas += 1;
        }
        integro(&l, nome, &onde);
        // Se nada mudou, a loja serve para a próxima vez.
        if agora != vazia {
            com_espaco_de_novo(&mut l, &onde);
            l = outra_loja();
        }
    }
    com_espaco_de_novo(&mut l, &format!("{nome}, depois das recusas"));
    visto
}

/// O destinatário das notas de exemplo.
const CNPJ_DAS_NOTAS: &str = "11444777000161";

fn nota_do_acervo(arquivo: &str) -> String {
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras");
    std::fs::read_to_string(acervo.join(arquivo)).unwrap()
}

#[test]
fn mor02_queda_sem_nenhuma_nota_aceita() {
    let mut l = loja_nova("mor02-recusa");
    l.executar("INSERT INTO config (chave, valor) VALUES ('loja_cnpj','12345678000195')");
    let ruim = l.pasta.join("incompleta.xml");
    std::fs::write(&ruim, &XML_COMPRA[..XML_COMPRA.len() / 2]).unwrap();
    let arquivos =
        [Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras/nf501.xml"), ruim];
    let dados = json!({"caminhos":arquivos,"guardarEspera":true,"chaveOperacao":"recusa-mor02"});
    let preparou = l.chamar("compras_espera_guardar", json!({"caminhos":arquivos}));
    l.fechar();
    let pedido = json!({"comando":"compra_importar","dados":dados});
    std::fs::write(l.pasta.join("pedido.json"), pedido.to_string()).unwrap();
    let controle = copiar_loja(&l.pasta, "mor02-sem-entrada");
    let completa = derrubar(&controle.pasta, usize::MAX);
    let r = completa.resposta.unwrap();
    for tipo in ["conflitos", "erros"] {
        assert_eq!(r["dados"][tipo].as_array().map(Vec::len), Some(1), "{tipo}");
    }
    let meio = completa.marcas.iter().rposition(|m| m.no_meio && m.sql == "COMMIT").expect("antes de confirmar") + 1;
    assert!(derrubar(&l.pasta, meio).resposta.is_none());
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    assert!(notas_em_compras(&l).is_empty());
    let fila = l.ok("compras_espera", json!({}));
    assert_eq!(fila["arquivos"].as_array().unwrap().len(), 2, "retomar o lote recusado");
    assert_eq!(preparou["ok"], true);
}

#[test]
fn mor02_queda_entre_primeira_nota_e_resposta_da_fila() {
    for tem_cnpj in [false, true] {
        let mut l = loja_nova("mor02");
        // A loja é a compradora da `outra`. A nf501 é compra de outro CNPJ: o conflito. (Se a loja fosse a que emitiu a
        // `outra`, ela seria venda própria, que não entra em Compras nem como conflito: R13.)
        if tem_cnpj {
            l.executar("INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_cnpj', '77888999000181')");
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao");
        let ruim = l.pasta.join("incompleta.xml");
        std::fs::write(&ruim, &XML_COMPRA[..XML_COMPRA.len() / 2]).unwrap();
        // A mesma nota sintética e protocolo da prova t059_r9 de importacao_compartilhada.
        let nf = std::fs::read_to_string(dir.join("vendas/nf13.xml")).unwrap();
        let outra = l.pasta.join("outra.xml");
        let nota = &nf[nf.find("<NFe").unwrap()..];
        let chave = nota.split_once("Id=\"NFe").unwrap().1.split('"').next().unwrap();
        let resumo = nota.split_once("<DigestValue>").unwrap().1.split('<').next().unwrap();
        std::fs::write(&outra,format!(r#"<nfeProc xmlns="http://www.portalfiscal.inf.br/nfe" versao="4.00">{nota}<protNFe versao="4.00"><infProt><chNFe>{chave}</chNFe><cStat>100</cStat><dhRecbto>2026-09-25T10:01:00-03:00</dhRecbto><nProt>135260000000013</nProt><digVal>{resumo}</digVal></infProt></protNFe></nfeProc>"#)).unwrap();
        let arquivos = [outra, dir.join("compras/nf501.xml"), ruim];
        let dados = json!({"caminhos":arquivos,"guardarEspera":true,"chaveOperacao":"queda-mor02"});
        let pedido = json!({"comando":"compra_importar","dados":dados});
        l.fechar();
        std::fs::write(l.pasta.join("pedido.json"), pedido.to_string()).unwrap();
        let controle = copiar_loja(&l.pasta, "controle-mor02");
        let completa = derrubar(&controle.pasta, usize::MAX);
        let r = completa.resposta.unwrap();
        if tem_cnpj {
            for tipo in ["compras", "conflitos", "erros"] {
                assert_eq!(r["dados"][tipo].as_array().map(Vec::len), Some(1), "{tipo} na mistura");
            }
            let inseriu =
                completa.marcas.iter().position(|m| m.sql.contains("INSERT INTO compra (")).expect("inserção");
            let apos_primeira = inseriu
                + completa.marcas[inseriu..].iter().position(|m| m.confirmou).expect("primeira confirmação")
                + 1;
            let queda = derrubar(&l.pasta, apos_primeira);
            assert!(queda.resposta.is_none());
        } else {
            assert_eq!(r["campo"], "requisito:loja.cnpj");
            // A guarda terminou. A interface não recebeu a resposta do processo.
            derrubar(&l.pasta, usize::MAX);
        }
        l.reabrir();
        l.entrar("Ana", SENHA_ANA);
        assert_eq!(notas_em_compras(&l).len(), usize::from(tem_cnpj));
        let fila = l.ok("compras_espera", json!({}));
        assert_eq!(
            fila["arquivos"].as_array().unwrap().len(),
            3,
            "a espera sobreviveu à queda, com cadastro {tem_cnpj}"
        );
        if tem_cnpj {
            let r = l.ok(
                "compra_importar",
                json!({"caminhos":arquivos,"guardarEspera":true,"chaveOperacao":"repetir-mor02"}),
            );
            assert_eq!(r["jaEmCompras"], 1);
            assert_eq!(notas_em_compras(&l).len(), 1);
            let fila = l.ok("compras_espera", json!({}));
            for (campo, n) in [("arquivos", 0), ("notas", 1), ("recusados", 1)] {
                assert_eq!(fila[campo].as_array().unwrap().len(), n, "{campo}");
            }
        }
    }
}

#[test]
fn a_nota_que_entrou_aparece_na_resposta_com_o_disco_cheio() {
    let arquivos = [("a.xml", XML_COMPRA.to_string())];
    let visto = notas_com_o_disco_cheio("uma-nota", CNPJ_DAS_NOTAS, &arquivos, [1, 0, 0]);
    assert!(visto.sem_marca > 0, "o disco nunca encheu entre a nota e a marca");
}

#[test]
fn as_notas_que_entraram_aparecem_na_resposta_com_o_disco_cheio() {
    // A cortada ao meio não entra, e o motivo vai para a lista do que espera.
    let cortada = XML_COMPRA[..XML_COMPRA.len() / 2].to_string();
    let arquivos = [("a.xml", XML_COMPRA.to_string()), ("b.xml", nota_do_acervo("nf501.xml")), ("c.xml", cortada)];
    let visto = notas_com_o_disco_cheio("varias-notas", CNPJ_DAS_NOTAS, &arquivos, [2, 0, 1]);
    assert!(visto.sem_espera > 0, "o disco nunca encheu entre as notas e a lista do que espera");
    assert!(visto.sem_marca > 0, "o disco nunca encheu entre a lista e a marca");
}

/// Aqui nada entra em Compras: sem espaço para guardar a lista, a pessoa fica sabendo.
#[test]
fn as_notas_de_outro_cnpj_nao_somem_com_o_disco_cheio() {
    let arquivos = [("a.xml", nota_do_acervo("nf501.xml")), ("b.xml", nota_do_acervo("nf502.xml"))];
    let visto = notas_com_o_disco_cheio("outro-cnpj", "12345678000195", &arquivos, [0, 2, 0]);
    assert!(visto.recusadas > 0, "o disco nunca encheu antes da lista do que espera");
}

#[test]
fn o_lancamento_da_compra_fica_inteiro_ou_nao_existe() {
    let mut loja = loja_nova("lancamento");
    cnpj_da_nota_de_exemplo(&loja);
    let nota = loja.pasta.join("nota.xml");
    std::fs::write(&nota, XML_COMPRA).unwrap();
    let id = loja.ok("compra_importar", json!({ "caminho": nota }))["compras"][0]["id"].clone();
    loja.ok(
        "compra_conferir_autorizacao",
        json!({ "id": id, "situacao": "autorizada", "protocolo": "135260000000001", "conferidoEm": "08/10/2026 11:00",
                "senha": SENHA_ANA }),
    );
    let itens: Vec<Value> = loja.ok("compra_abrir", json!({ "id": id }))["itens"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            json!({ "id": i["id"], "acao": i["acao"], "produtoId": i["peca"]["id"], "fator": i["fator"],
                    "baixarPreco": false })
        })
        .collect();
    provar(Caso {
        nome: "lançamento da compra",
        loja,
        comando: "compra_lancar",
        dados: json!({ "id": id, "itens": itens, "gerarPagar": true, "atualizarPrecos": true,
                       "chaveOperacao": "lancar-1" }),
        por_partes: vec![],
        deixa: vec![
            conta("compra WHERE situacao = 'lancada'", 1),
            conta("estoque_movimento WHERE tipo = 'compra'", 3),
            conta("conta_pagar", 2),
            conta("operacao_feita WHERE comando = 'compra_lancar'", 1),
        ],
    });
}
