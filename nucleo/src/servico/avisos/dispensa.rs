//! 024 T004 (`04` §2.2 e §2.3): a pessoa dispensa um aviso, e o núcleo decide quando ele volta, pela classe:
//!
//! - **pede ação e do dia:** em 45 minutos, enquanto o problema durar (o do dia, desde a decisão do dono de 25/12/2026,
//!   T161). A meia-noite não muda esse tempo;
//! - **notícia e só informa:** não volta mais naquela ocorrência (a `marca`: o lote, a hora); outra ocorrência aparece (a
//!   dos registros atrasados na troca é o conjunto que a pessoa viu: [`vale_para_os_atrasos`]);
//! - **estado** (o modo seguro): não se dispensa;
//! - **`tela.<assunto>`:** o que só uma tela sabe. O núcleo conta os mesmos 45 minutos e diz quais ainda estão no prazo.
//!
//! A dispensa é de quem clicou, neste computador, e não vai para os outros. É só do recado: nunca resolve nem libera
//! nada. Na dúvida o aviso aparece: o relógio voltou, o problema piorou de grau, a hora gravada não se lê. No modo seguro
//! nada é gravado, e isso não é erro.

use rusqlite::{params, Connection};

use super::{Aviso, ACAO, ATENCAO, CRITICA, DIA, ESTADO, INFORMA, NOTICIA};
use crate::erro::{Erro, Resultado};

/// O começo do `id` dos avisos que só a tela conhece.
const DA_TELA: &str = "tela.";

/// 45 minutos, em segundos.
const VOLTA_EM: i64 = 45 * 60;

pub struct Dispensa {
    aviso: String,
    marca: String,
    grau: i64,
    /// Instante da dispensa em UTC, no mesmo relógio usado para medir o prazo.
    em: String,
    /// Há quantos segundos. Negativo: o relógio voltou. Nada: a hora gravada não se lê.
    ha: Option<i64>,
}

impl Dispensa {
    fn no_prazo(&self, classe: &str) -> bool {
        match classe {
            NOTICIA | INFORMA => true,
            ESTADO => false,
            _ => self.ha.is_some_and(|ha| (0..VOLTA_EM).contains(&ha)),
        }
    }
}

/// Quanto maior, pior.
fn grau(a: &Aviso) -> i64 {
    match a.categoria.as_str() {
        _ if a.grave => 3,
        CRITICA => 2,
        ATENCAO => 1,
        _ => 0,
    }
}

/// O que esta pessoa dispensou neste computador, pelo nome do aviso.
pub fn desta_pessoa(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Vec<Dispensa>> {
    let mut st = conn.prepare(
        "SELECT aviso, marca, grau, CAST(strftime('%s', 'now') AS INTEGER) - CAST(strftime('%s', dispensado_em) AS INTEGER),
                dispensado_em
           FROM aviso_dispensado WHERE dispositivo_id = ?1 AND usuario_id = ?2 ORDER BY aviso, marca",
    )?;
    let linhas = st.query_map([dispositivo, usuario_id], |l| {
        Ok(Dispensa { aviso: l.get(0)?, marca: l.get(1)?, grau: l.get(2)?, ha: l.get(3)?, em: l.get(4)? })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Este aviso, nesta ocorrência e neste grau, está dispensado e ainda no prazo? A ocorrência do lembrete do dia é o dia: o
/// dispensado às 23h50 é o mesmo lembrete às 0h10.
pub fn vale(dispensas: &[Dispensa], a: &Aviso) -> bool {
    let mesma = |d: &Dispensa| d.marca == a.marca || a.classe == DIA;
    dispensas.iter().any(|d| d.aviso == a.id && mesma(d) && d.grau >= grau(a) && d.no_prazo(&a.classe))
}

/// O aviso dos registros atrasados na troca, já dispensado: a `marca` dele é a hora do atraso mais novo, e um registro a
/// mais do mesmo caixa, que já esperava naquela hora e completa as 24 horas pouco depois, não é outra ocorrência. A
/// dispensa vale para o conjunto que a pessoa viu: os registros que estavam no aviso e os que já esperavam, dos mesmos
/// caixas. Aparece o que começou a esperar depois do gesto (por mais antigo que seja o atraso que ficou), o de outro caixa
/// (a origem que não dá para saber conta como outro) e o que vier depois de os vistos se resolverem.
pub fn vale_para_os_atrasos(conn: &Connection, dispensas: &[Dispensa], a: &Aviso) -> Resultado<bool> {
    let vistos = dispensas.iter().filter(|d| d.aviso == a.id && d.grau >= grau(a) && d.no_prazo(&a.classe));
    let Some(d) = vistos.max_by(|a, b| a.marca.cmp(&b.marca)) else { return Ok(false) };
    let ate = d.marca.as_str();
    // Até quando um registro dos caixas vistos já esperava. O relógio voltou, ou a hora não se lê: só os do aviso.
    let ja_esperava = if d.ha.is_some_and(|ha| ha >= 0) { d.em.as_str().max(ate) } else { ate };
    let mut st = conn.prepare(
        "SELECT caixa, MIN(desde), MAX(desde) FROM (
            SELECT r.desde, COALESCE((SELECT x.dispositivo FROM alteracao x
                                       WHERE x.tabela = r.tabela AND x.chave = json(r.chave)
                                       ORDER BY x.precedencia DESC, x.ordem DESC, x.id DESC LIMIT 1), '') AS caixa
              FROM sync_referencia r
             WHERE r.estado = 'esperando' AND (julianday('now') - julianday(r.desde)) * 24 >= 24)
          GROUP BY caixa",
    )?;
    let mut linhas = st.query([])?;
    let mut algum = false;
    while let Some(l) = linhas.next()? {
        let (caixa, primeiro, ultimo): (String, String, String) = (l.get(0)?, l.get(1)?, l.get(2)?);
        let do_caixa_visto = !caixa.is_empty() && primeiro.as_str() <= ate;
        if ultimo.as_str() > if do_caixa_visto { ja_esperava } else { ate } {
            return Ok(false);
        }
        algum = true;
    }
    Ok(algum)
}

/// Os assuntos da tela que esta pessoa dispensou e ainda estão no prazo.
pub fn da_tela(conn: &Connection, dispositivo: &str, usuario_id: &str) -> Resultado<Vec<String>> {
    let dispensas = desta_pessoa(conn, dispositivo, usuario_id)?;
    Ok(dispensas.into_iter().filter(|d| d.aviso.starts_with(DA_TELA) && d.no_prazo(ACAO)).map(|d| d.aviso).collect())
}

/// Dispensa um aviso dos que esta pessoa está vendo (`atuais`), ou um assunto da tela. `marca`: a que estava na tela; sem
/// ela, a do aviso de agora. Devolve `false`, sem erro, quando não há o que dispensar: o problema já acabou, ou o aviso é
/// de estado. Quem chama abre a transação.
pub fn dispensar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    atuais: &[Aviso],
    id: &str,
    marca: Option<&str>,
) -> Resultado<bool> {
    let id = id.trim();
    if id.is_empty() || id == DA_TELA {
        return Err(Erro::validacao("Não deu para saber qual aviso tirar da tela."));
    }
    let (marca, grau, classe) = if id.starts_with(DA_TELA) {
        ("", 0, ACAO)
    } else {
        match atuais.iter().find(|a| a.id == id && a.classe != ESTADO) {
            Some(a) => (marca.unwrap_or(&a.marca), grau(a), a.classe.as_str()),
            None => return Ok(false),
        }
    };
    if !matches!(classe, NOTICIA | INFORMA) {
        // A ocorrência de antes não volta: guardar a dispensa dela só encheria o banco.
        conn.execute(
            "DELETE FROM aviso_dispensado WHERE dispositivo_id = ?1 AND usuario_id = ?2 AND aviso = ?3 AND marca <> ?4",
            params![dispositivo, usuario_id, id, marca],
        )?;
    }
    // Na virada do segundo, dois relógios com precisões diferentes podem simular um recuo.
    conn.execute(
        "INSERT INTO aviso_dispensado (dispositivo_id, usuario_id, aviso, marca, grau, dispensado_em)
         VALUES (?1, ?2, ?3, ?4, ?5, strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
         ON CONFLICT (dispositivo_id, usuario_id, aviso, marca)
         DO UPDATE SET grau = excluded.grau, dispensado_em = excluded.dispensado_em",
        params![dispositivo, usuario_id, id, marca, grau],
    )?;
    Ok(true)
}

#[cfg(test)]
#[path = "testes_dispensa.rs"]
mod testes;
