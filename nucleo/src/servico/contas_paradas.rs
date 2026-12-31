//! O operador que passou 180 dias sem entrar: a conferência de tempos em tempos e o "Manter a conta". As regras estão em
//! `cadastros::sem_uso`; aqui se junta o que elas precisam saber da loja (as contas dos gerentes e a troca de dados).

use std::collections::BTreeSet;

use rusqlite::{params, Connection, OptionalExtension};

use crate::cadastros::sem_uso::{self, Loja, Marca, DIA_MS, FOLGA};
use crate::erro::{Erro, Resultado};
use crate::troca::protocolo4::contas::EstadoDasContas;
use crate::troca::protocolo4::{acao, guardado, substituta};
use crate::{auditoria, usuarios};

pub const TEXTO_SO_GERENTE_MANTEM: &str = "Só um gerente pode manter esta conta.";
pub const TEXTO_JA_NAO_E_OPERADOR: &str = "Esta pessoa agora é gerente, e a conta dela não sai por falta de uso.";

/// Como está a troca de dados com os outros computadores da loja, pelo registro assinado dela (o banco que voltou de uma
/// cópia de segurança esquece com quem trocava dados, mas não quem é da loja).
///
/// Quem deu notícia nos últimos dias tem de ter entregado tudo hoje antes de alguém sair. Quem está há mais tempo sem dar
/// notícia não segura a saída, desde que haja outro em contato: um computador quebrado, que ninguém retirou da loja, deixaria
/// as contas abertas para sempre. Se alguém trabalhou nele, o uso desfaz a saída quando chegar.
struct Troca {
    relogio_em_duvida: bool,
    em_contato: bool,
    em_dia: bool,
}

fn da_troca(conn: &Connection, dispositivo: &str) -> Resultado<Troca> {
    let outros: BTreeSet<String> = match guardado::raiz(conn)? {
        None => BTreeSet::new(),
        Some(raiz) => {
            let (_, registro) = guardado::registro(conn, &raiz)?;
            let dispositivos = registro.aprovacoes.values().map(|a| a.dispositivo());
            dispositivos
                .filter(|d| *d != dispositivo && !registro.dispositivo_retirado(d))
                .map(str::to_string)
                .collect()
        }
    };
    let so_este = outros.is_empty();
    let mut t = Troca { relogio_em_duvida: false, em_contato: so_este, em_dia: so_este };
    let mut falta_receber = false;
    let hoje = sem_uso::hoje(conn)?;
    for d in outros {
        let par: Option<(i64, bool, bool)> = conn
            .query_row(
                "SELECT relogio_ms, COALESCE(date(sincronizado_em, 'localtime') BETWEEN date(?2, ?3) AND date(?2, ?4), 0),
                        COALESCE(date(completo_em, 'localtime') = ?2, 0)
                   FROM sync_par WHERE dispositivo = ?1",
                params![d, hoje, format!("-{FOLGA} days"), format!("+{FOLGA} days")],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
            )
            .optional()?;
        let Some((relogio_ms, recente, completo)) = par else { continue };
        t.relogio_em_duvida |= recente && !(-DIA_MS..=DIA_MS).contains(&relogio_ms);
        t.em_contato |= recente;
        falta_receber |= recente && !completo;
    }
    t.em_dia = t.em_contato && !falta_receber;
    Ok(t)
}

/// A conferência: quem está com a sessão aberta usou o Rustinho hoje; o gerente é avisado de quem vai sair; quem passou do
/// prazo sai. `sessao`: quem está dentro, e se é gerente. Sem a chave da loja (uma entrada pela metade), nada acontece. Dentro
/// da transação de quem chama.
pub fn conferir(tx: &Connection, dispositivo: &str, sessao: Option<(&str, bool)>) -> Resultado<()> {
    let Some(estado) = acao::estado_em_memoria(tx)? else { return Ok(()) };
    let pausado = sem_uso::relogio::anotar(tx)?;
    if let Some((id, _)) = sessao {
        if sem_uso::de_operador(tx, id)? == Some(true) {
            sem_uso::marcar(tx, id, Marca::Uso)?;
        }
    }
    if pausado {
        return Ok(());
    }
    let Troca { relogio_em_duvida, em_contato, em_dia } = da_troca(tx, dispositivo)?;
    let deixaram = estado.deixaram_de_ser_gerente();
    let gerente_aqui = sessao.is_some_and(|(_, gerente)| gerente);
    let loja = Loja { deixaram: &deixaram, gerente_aqui, relogio_em_duvida, em_contato, em_dia };
    for id in sem_uso::conferir(tx, &loja)? {
        let detalhe = format!("Saiu da loja: {} dias sem entrar em nenhum computador", sem_uso::DIAS_SEM_USO);
        auditoria::registrar(tx, dispositivo, None, "usuario.alterar", "usuario", &id, &[detalhe])?;
    }
    // Também quando nada foi gravado agora: o relógio pode ter sido acertado, e uma saída com a data errada não vale mais.
    if !sem_uso::saidas(tx, &deixaram)?.is_empty() {
        refazer(tx, &estado)?;
    }
    Ok(())
}

/// Só a sessão de um gerente pode confirmar o relógio deste computador.
pub(crate) fn confirmar_relogio(tx: &Connection, dispositivo: &str, gerente: &str, alvo: &str) -> Resultado<()> {
    let estado =
        acao::estado_em_memoria(tx)?.ok_or_else(|| Erro::validacao("Entre na loja para conferir o relógio."))?;
    if !matches!(estado.situacao_da_linha(gerente), crate::troca::protocolo4::contas::SituacaoDaLinha::Gerente) {
        return Err(Erro::validacao("Só um gerente pode confirmar a data e a hora."));
    }
    let troca = da_troca(tx, dispositivo)?;
    if troca.relogio_em_duvida || !troca.em_contato || !troca.em_dia {
        return Err(Erro::validacao("Confira os relógios dos caixas e aguarde a troca de dados de hoje."));
    }
    sem_uso::relogio::confirmar(tx, dispositivo, gerente, alvo)
}

/// O passo único das contas. Quem voltou pode ter o mesmo nome de um cadastro novo.
fn refazer(conn: &Connection, estado: &EstadoDasContas) -> Resultado<()> {
    if guardado::refazer_usuarios(conn, estado)? > 0 {
        usuarios::resolver_nomes_repetidos(conn, &substituta::nomes_das_contas(conn)?)?;
    }
    Ok(())
}

/// O botão "Manter a conta": a contagem dos dias recomeça hoje, em todos os computadores. Vale também se a conta acabou de
/// sair. Dentro da transação de quem chama.
pub fn manter(tx: &Connection, dispositivo: &str, gerente_id: &str, usuario_id: &str) -> Resultado<()> {
    match sem_uso::de_operador(tx, usuario_id)? {
        Some(true) => {}
        Some(false) => return Err(Erro::validacao(TEXTO_JA_NAO_E_OPERADOR)),
        None => return Err(Erro::NaoEncontrado("Usuário".into())),
    }
    let retida = sem_uso::relogio::manter(tx, usuario_id)?;
    if sem_uso::marcar(tx, usuario_id, Marca::Manter)? || retida {
        let detalhe = "Conta mantida: os dias sem uso recomeçam".to_string();
        auditoria::registrar(tx, dispositivo, Some(gerente_id), "usuario.alterar", "usuario", usuario_id, &[detalhe])?;
    }
    if let Some(estado) = acao::estado_em_memoria(tx)? {
        if retida {
            if guardado::refazer_com_conta_mantida(tx, &estado, Some(usuario_id))? > 0 {
                usuarios::resolver_nomes_repetidos(tx, &substituta::nomes_das_contas(tx)?)?;
            }
        } else {
            refazer(tx, &estado)?;
        }
    }
    Ok(())
}
