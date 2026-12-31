//! A saída do operador que passa [`DIAS_SEM_USO`] dias sem entrar em nenhum computador da loja.
//!
//! - **Só operador.** Gerente nunca sai por falta de uso. Quem deixou de ser gerente conta a partir desse dia.
//! - **O uso é da conta, e não do computador.** Cada dia de uso é uma linha da `conta_uso`, que viaja. Vale a mais nova.
//! - **O gerente é avisado antes**, em [`DIAS_DE_AVISO`] dias diferentes. Cada dia de aviso também é uma linha. Loja que ficou
//!   fechada, ou computador que voltou depois de meses: a contagem dos avisos recomeça ali.
//! - **Na dúvida, a conta fica:** relógio que não bate com o dos outros computadores, ou loja que não trocou dados hoje.
//! - **Aviso ou saída com a data além de amanhã** veio de um relógio adiantado, e é desfeito para sempre: quando aquela data
//!   chegar, ninguém terá visto o aviso naquele dia, nem a pessoa terá passado aquele tempo sem entrar.
//!
//! A `conta_uso` guarda só fatos, e nunca muda uma linha. Se uma saída vale é uma conta feita com o que está guardado, sem
//! olhar a ordem em que chegou ([`saidas`]): todos os computadores com as mesmas linhas chegam ao mesmo resultado, e um uso
//! que chega depois desfaz a saída. Quem tira ou devolve a pessoa da loja é o passo único das contas
//! (`protocolo4::guardado::refazer_usuarios`), como na saída de um gerente.
//!
//! Quem é gerente, quando deixou de ser e como está a troca de dados vem de quem chama: este módulo não depende deles.

pub(crate) mod relogio;

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};

use crate::erro::Resultado;
use crate::tempo;

/// Sem uso por tantos dias, a conta sai.
pub const DIAS_SEM_USO: i64 = 180;
/// Os últimos dias antes da saída, em que o gerente é avisado.
pub const DIAS_DE_AVISO: i64 = 15;
/// Uma semana: quanto um relógio pode estar adiantado sem a data dele ser posta em dúvida, quanto dura a notícia de outro
/// computador, e quanto a loja pode ficar fechada sem a contagem dos avisos recomeçar.
pub const FOLGA: i64 = 7;
/// Um dia, na diferença entre dois relógios (`sync_par.relogio_ms`).
pub const DIA_MS: i64 = 24 * 60 * 60 * 1000;
/// Quantos dias a data de um aviso ou de uma saída pode estar à frente de hoje: um, a diferença aceita entre dois relógios
/// ([`DIA_MS`]). Mais do que isso, ela veio de um relógio adiantado ([`desfazer_adiantados`]). (Um uso com a data à frente só
/// segura a conta, e por isso tem a [`FOLGA`], maior.)
const ADIANTE: i64 = 1;
/// Quantas vezes um aviso ou uma saída desfeitos podem ser gravados de novo no mesmo dia ([`gravar_de_novo`]). Sem um limite,
/// dois computadores que não concordam sobre a data (o fuso de um deles errado, por exemplo) desfariam um o do outro sem fim;
/// passado o limite, aquele dia não tem aviso nem saída, e a conta fica.
const REGRAVAR: u32 = 2;

/// O que recomeça a contagem de uma conta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    /// O cadastro foi criado.
    Inicio,
    /// A pessoa usou o Rustinho.
    Uso,
    /// Um gerente quis manter a conta.
    Manter,
}

impl Marca {
    fn tipo(self) -> &'static str {
        match self {
            Marca::Inicio => "inicio",
            Marca::Uso => "uso",
            Marca::Manter => "manter",
        }
    }
}

/// Um dia do calendário, contado em dias corridos.
type Dia = i64;

fn dia_de(iso: &str) -> Option<Dia> {
    // (Só a forma que este módulo grava: "2026-12-24".)
    tempo::ler_iso(iso).ok().filter(|d| tempo::iso(*d) == iso).map(|d| i64::from(d.to_julian_day()))
}

fn iso(dia: Dia) -> String {
    i32::try_from(dia).ok().and_then(|d| time::Date::from_julian_day(d).ok()).map(tempo::iso).unwrap_or_default()
}

#[cfg(test)]
thread_local! {
    /// O dia de hoje dos testes.
    pub(crate) static HOJE_DE_TESTE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// O dia de hoje, no horário daqui.
pub fn hoje(conn: &Connection) -> Resultado<String> {
    #[cfg(test)]
    if let Some(h) = HOJE_DE_TESTE.with(|h| h.borrow().clone()) {
        return Ok(h);
    }
    Ok(conn.query_row("SELECT date('now', 'localtime')", [], |l| l.get(0))?)
}

fn dia_de_hoje(conn: &Connection) -> Resultado<Dia> {
    let h = hoje(conn)?;
    dia_de(&h).ok_or_else(|| crate::erro::Erro::Interno(format!("o dia de hoje não se lê: {h}")))
}

/// Grava uma linha, se ela ainda não existe. Devolve se gravou.
fn gravar(conn: &Connection, usuario_id: &str, tipo: &str, dia: Dia, conhecido: &str) -> Resultado<bool> {
    Ok(conn.execute(
        "INSERT INTO conta_uso (usuario_id, tipo, dia, conhecido) VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO NOTHING",
        params![usuario_id, tipo, iso(dia), conhecido],
    )? > 0)
}

/// Recomeça a contagem da conta hoje. No mesmo dia, a segunda vez não grava nada. Com o relógio daqui atrasado, grava também o
/// dia que é hoje para os outros computadores: para eles, a data daqui pareceria um uso antigo. Devolve se gravou.
pub fn marcar(conn: &Connection, usuario_id: &str, marca: Marca) -> Resultado<bool> {
    let hoje = dia_de_hoje(conn)?;
    let mut gravou = gravar(conn, usuario_id, marca.tipo(), hoje, "")?;
    let adiantado: Option<i64> = conn.query_row(
        "SELECT MAX(relogio_ms) FROM sync_par WHERE relogio_ms > ?1 AND date(sincronizado_em, 'localtime') >= ?2",
        params![DIA_MS, iso(hoje - FOLGA)],
        |l| l.get(0),
    )?;
    if let Some(ms) = adiantado {
        gravou |= gravar(conn, usuario_id, marca.tipo(), hoje + (ms + DIA_MS - 1) / DIA_MS, "")?;
    }
    Ok(gravou)
}

/// O que se guardou de uma conta.
#[derive(Default)]
struct Conta {
    /// Cada dia em que a contagem recomeçou, e quando ele apareceu aqui, se veio adiantado.
    usos: Vec<(Dia, Option<Dia>)>,
    /// O dia de cada aviso, e o `conhecido` dele (vazio; com um número, se uma linha igual foi desfeita).
    avisos: Vec<(Dia, String)>,
    /// O dia de cada saída, e o que se conhecia.
    saidas: Vec<(Dia, String)>,
    /// Os avisos e as saídas desfeitos: (tipo, dia, conhecido).
    desfeitos: BTreeSet<(String, Dia, String)>,
}

impl Conta {
    /// Esta linha de aviso ou de saída não foi desfeita.
    fn vale(&self, tipo: &str, dia: Dia, conhecido: &str) -> bool {
        !self.desfeitos.contains(&(tipo.to_string(), dia, conhecido.to_string()))
    }

    /// Os dias de aviso que valem.
    fn dias_de_aviso(&self) -> BTreeSet<Dia> {
        self.avisos.iter().filter(|(dia, k)| self.vale("aviso", *dia, k)).map(|a| a.0).collect()
    }

    /// O último dia de uso. Uma data adiantada além da folga vale o dia em que apareceu aqui: ela não segura a conta até lá.
    /// `gerente_ate`: até quando a pessoa foi gerente. (Adiantada, essa data também é uma linha: [`conferir`].) Nada: não se
    /// sabe, e a conta fica.
    fn ultimo_uso(&self, hoje: Dia, gerente_ate: Option<Dia>) -> Option<Dia> {
        let usos = self.usos.iter().map(|(dia, visto)| if *dia > hoje + FOLGA { visto.unwrap_or(hoje) } else { *dia });
        usos.chain(gerente_ate.filter(|g| *g <= hoje + FOLGA)).max()
    }

    /// Alguma saída desta conta vale? Vale enquanto nada mais novo do que ela conhecia apareceu.
    fn saiu(&self, hoje: Dia, gerente_ate: Option<Dia>) -> bool {
        self.saidas.iter().filter(|(dia, k)| self.vale("saida", *dia, k)).any(|(dia, conhecido)| {
            // (Depois do último dia vêm os dias adiantados já levados em conta e, se houver, o número da linha.)
            let mut dias = conhecido.split(' ').map(dia_de);
            let Some(Some(base)) = dias.next() else { return false };
            let adiantados: Vec<Dia> = dias.flatten().collect();
            // Com a data à frente de amanhã, não vale; quem confere sem dúvida no relógio a desfaz para sempre.
            *dia <= hoje + ADIANTE
                && self.usos.iter().map(|u| u.0).chain(gerente_ate).all(|uso| uso <= base || adiantados.contains(&uso))
        })
    }

    /// Em quantos dias, antes de hoje, o gerente foi avisado, sem um vão maior que a folga. (Um uso já deixa um vão desses: o
    /// aviso seguinte só vem depois de mais de cinco meses.)
    fn dias_avisados(&self, hoje: Dia) -> i64 {
        let mut depois = hoje;
        let mut quantos = 0;
        for dia in self.dias_de_aviso().range(..hoje).rev() {
            if depois - dia > FOLGA {
                break;
            }
            quantos += 1;
            depois = *dia;
        }
        quantos
    }

    /// Quantos dias faltam para a saída. Só depois de todos os dias de aviso.
    fn faltam(&self, hoje: Dia, ultimo_uso: Dia) -> i64 {
        (DIAS_SEM_USO - (hoje - ultimo_uso)).max(DIAS_DE_AVISO - self.dias_avisados(hoje)).max(0)
    }
}

/// As contas guardadas; com `so`, só a desta pessoa.
fn ler(conn: &Connection, so: Option<&str>) -> Resultado<BTreeMap<String, Conta>> {
    let mut st = conn.prepare(
        "SELECT usuario_id, tipo, dia, conhecido, visto_em FROM conta_uso WHERE ?1 IS NULL OR usuario_id = ?1",
    )?;
    let mut linhas = st.query([so])?;
    let desde = crate::config::ler(conn, "contas_avisos_desde")?.as_deref().and_then(dia_de);
    let mut contas: BTreeMap<String, Conta> = BTreeMap::new();
    while let Some(l) = linhas.next()? {
        let (id, tipo, dia): (String, String, String) = (l.get(0)?, l.get(1)?, l.get(2)?);
        // (Um dia que não se lê não é deste programa.)
        let Some(dia) = dia_de(&dia) else { continue };
        let conta = contas.entry(id).or_default();
        match tipo.as_str() {
            "aviso" if desde.is_none_or(|inicio| dia >= inicio) => conta.avisos.push((dia, l.get(3)?)),
            "saida" => conta.saidas.push((dia, l.get(3)?)),
            "desfeito" => {
                let linha: String = l.get(3)?;
                let (tipo, conhecido) = linha.split_once(' ').unwrap_or((&linha, ""));
                conta.desfeitos.insert((tipo.to_string(), dia, conhecido.to_string()));
            }
            "inicio" | "uso" | "manter" => {
                conta.usos.push((dia, l.get::<_, Option<String>>(4)?.as_deref().and_then(dia_de)));
            }
            _ => {}
        }
    }
    // As linhas anteriores ao acerto, inclusive as datadas de amanhã, não
    // provam que o gerente foi avisado depois. A marca é local e permite que
    // gravar_de_novo registre um novo aviso real sem substituir o histórico.
    for (id, dia, k) in relogio::avisos_anteriores(conn)? {
        if let (Some(conta), Some(dia)) = (contas.get_mut(&id), dia_de(&dia)) {
            conta.desfeitos.insert(("aviso".to_string(), dia, k));
        }
    }
    Ok(contas)
}

/// Quem deixou de ser gerente, e o instante em que isso valeu (RFC 3339), por id do cadastro. Quem sabe é o `protocolo4`.
pub type DeixaramDeSerGerente = BTreeMap<String, String>;

/// O dia em que a pessoa deixou de ser gerente. O que não se lê vale hoje: a conta fica.
fn gerente_ate(conn: &Connection, id: &str, deixaram: &DeixaramDeSerGerente, hoje: Dia) -> Resultado<Option<Dia>> {
    let Some(instante) = deixaram.get(id) else { return Ok(None) };
    let dia: Option<String> = conn.query_row("SELECT date(?1, 'localtime')", [instante], |l| l.get(0))?;
    Ok(Some(dia.as_deref().and_then(dia_de).unwrap_or(hoje)))
}

/// As contas com alguma saída por falta de uso guardada, e se ela vale agora (`false`: foi desfeita, por um uso mais novo ou
/// porque a data era de um relógio adiantado).
pub fn saidas(conn: &Connection, deixaram: &DeixaramDeSerGerente) -> Resultado<BTreeMap<String, bool>> {
    // (Um banco de antes da 0048 com defeito abre sem ser atualizado, só para consulta: nele ninguém saiu assim.)
    let ha: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE name = 'conta_uso')", [], |l| l.get(0))?;
    if !ha {
        return Ok(BTreeMap::new());
    }
    let tem: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM conta_uso WHERE tipo = 'saida')", [], |l| l.get(0))?;
    let (pausado, mut r) = relogio::situacao(conn)?;
    if pausado || !tem {
        return Ok(r);
    }
    let hoje = dia_de_hoje(conn)?;
    for (id, conta) in ler(conn, None)? {
        if !conta.saidas.is_empty() {
            let vale = conta.saiu(hoje, gerente_ate(conn, &id, deixaram, hoje)?);
            *r.entry(id).or_default() |= vale;
        }
    }
    Ok(r)
}

/// O que quem chama sabe da loja, para a conferência.
pub struct Loja<'a> {
    pub deixaram: &'a DeixaramDeSerGerente,
    /// Há um gerente com a sessão aberta neste computador. Um operador com a sessão aberta já tem o uso de hoje guardado.
    pub gerente_aqui: bool,
    /// O relógio daqui e o de outro computador não batem.
    pub relogio_em_duvida: bool,
    /// Trocou dados com algum outro computador nos últimos dias, ou a loja só tem este.
    pub em_contato: bool,
    /// Recebeu hoje tudo o que os outros computadores em contato tinham, ou a loja só tem este.
    pub em_dia: bool,
}

/// A conferência de tempos em tempos: anota o dia de aviso e tira quem passou do prazo. Devolve quem saiu agora; quem chama
/// refaz as contas em seguida, na mesma transação.
pub fn conferir(conn: &Connection, loja: &Loja) -> Resultado<Vec<String>> {
    let hoje = dia_de_hoje(conn)?;
    if loja.relogio_em_duvida || !loja.em_contato || relogio::em_pausa(conn)? {
        return Ok(Vec::new());
    }
    let operadores = operadores(conn)?;
    // Quem deixou de ser gerente com o relógio adiantado: a data dele também é limitada ao dia em que apareceu aqui.
    for (id, _) in &operadores {
        if let Some(dia) = gerente_ate(conn, id, loja.deixaram, hoje)?.filter(|g| *g > hoje + FOLGA) {
            gravar(conn, id, Marca::Inicio.tipo(), dia, "")?;
        }
    }
    conn.execute(
        "UPDATE conta_uso SET visto_em = ?1 WHERE visto_em IS NULL AND dia > ?2 AND tipo IN ('inicio', 'uso', 'manter')",
        [iso(hoje), iso(hoje + FOLGA)],
    )?;
    desfazer_adiantados(conn, hoje)?;
    let mut sairam = Vec::new();
    let mut contas = ler(conn, None)?;
    for (id, _) in operadores {
        // Quem nasceu gerente (o primeiro da loja, ou a conta que entrou no lugar de outra) não tem linha nenhuma: conta do dia
        // em que deixou de ser. Um operador sem nada: o começo dele ainda não chegou de outro computador, e a conta fica.
        let conta = contas.remove(&id).unwrap_or_default();
        let Some(uso) = conta.ultimo_uso(hoje, gerente_ate(conn, &id, loja.deixaram, hoje)?) else { continue };
        if hoje - uso < DIAS_SEM_USO - DIAS_DE_AVISO {
            continue;
        }
        if conta.faltam(hoje, uso) == 0 && loja.em_dia {
            let adiantados = conta.usos.iter().map(|u| u.0).filter(|d| *d > hoje + FOLGA).collect::<BTreeSet<_>>();
            let conhecido: Vec<String> = std::iter::once(uso).chain(adiantados).map(iso).collect();
            if gravar_de_novo(conn, &conta, &id, "saida", hoje, &conhecido.join(" "))? {
                sairam.push(id);
            }
        } else if loja.gerente_aqui {
            // Só conta o dia em que havia um gerente para ver o aviso.
            gravar_de_novo(conn, &conta, &id, "aviso", hoje, "")?;
        }
    }
    Ok(sairam)
}

/// Desfaz, para sempre, os avisos e as saídas com a data além de amanhã: vieram de um relógio adiantado, que depois foi
/// acertado (ou de outro computador, com o relógio adiantado). Sem isso, eles voltariam a valer quando a data chegasse, sem
/// aviso de verdade. A linha que desfaz também viaja: quem só recebe o aviso depois da data deixa de contar com ele também.
fn desfazer_adiantados(conn: &Connection, hoje: Dia) -> Resultado<()> {
    conn.execute(
        "INSERT INTO conta_uso (usuario_id, tipo, dia, conhecido)
         SELECT usuario_id, 'desfeito', dia, CASE conhecido WHEN '' THEN tipo ELSE tipo || ' ' || conhecido END
           FROM conta_uso WHERE tipo IN ('aviso', 'saida') AND dia > ?1
         ON CONFLICT DO NOTHING",
        [iso(hoje + ADIANTE)],
    )?;
    Ok(())
}

/// Grava um aviso ou uma saída. Se uma linha igual foi desfeita (veio de um relógio adiantado, com a data de hoje), esta leva
/// um número no fim do `conhecido`: a de agora vale, e a desfeita continua sem valer. Até [`REGRAVAR`] vezes. Devolve se
/// gravou.
fn gravar_de_novo(
    conn: &Connection,
    conta: &Conta,
    id: &str,
    tipo: &str,
    dia: Dia,
    conhecido: &str,
) -> Resultado<bool> {
    let linha = |n: u32| match n {
        0 => conhecido.to_string(),
        _ if conhecido.is_empty() => format!("#{n}"),
        _ => format!("{conhecido} #{n}"),
    };
    let Some(livre) = (0..=REGRAVAR).map(linha).find(|k| conta.vale(tipo, dia, k)) else { return Ok(false) };
    gravar(conn, id, tipo, dia, &livre)
}

/// Os operadores que entram na loja: (id, nome).
fn operadores(conn: &Connection) -> Resultado<Vec<(String, String)>> {
    let mut st =
        conn.prepare("SELECT id, nome FROM usuario WHERE ativo = 1 AND gerente = 0 ORDER BY nome COLLATE NOCASE, id")?;
    let linhas = st.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Uma conta que vai sair da loja.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parada {
    pub usuario_id: String,
    pub nome: String,
    /// Há quantos dias a pessoa não entra.
    pub sem_uso: i64,
    /// Quantos dias faltam (pelo menos 1: a de hoje já teria saído).
    pub faltam: i64,
}

/// As contas com um aviso anotado hoje, da que sai antes para a que sai depois. Só lê.
pub fn a_avisar(conn: &Connection, deixaram: &DeixaramDeSerGerente) -> Resultado<Vec<Parada>> {
    let hoje = dia_de_hoje(conn)?;
    let tem: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM conta_uso WHERE tipo = 'aviso' AND dia = ?1)", [iso(hoje)], |l| {
            l.get(0)
        })?;
    if !tem {
        return Ok(Vec::new());
    }
    let contas = ler(conn, None)?;
    let mut lista = Vec::new();
    for (id, nome) in operadores(conn)? {
        let Some(conta) = contas.get(&id).filter(|c| c.dias_de_aviso().contains(&hoje)) else { continue };
        let Some(uso) = conta.ultimo_uso(hoje, gerente_ate(conn, &id, deixaram, hoje)?) else { continue };
        let sem_uso = hoje - uso;
        if sem_uso >= DIAS_SEM_USO - DIAS_DE_AVISO {
            lista.push(Parada { usuario_id: id, nome, sem_uso, faltam: conta.faltam(hoje, uso).max(1) });
        }
    }
    lista.sort_by_key(|p| p.faltam);
    Ok(lista)
}

/// Este cadastro é de um operador? (`None`: não existe.)
pub fn de_operador(conn: &Connection, usuario_id: &str) -> Resultado<Option<bool>> {
    Ok(conn.query_row("SELECT gerente = 0 FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0)).optional()?)
}
