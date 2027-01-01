//! 0.9.19 Beta, fase B (010, T005 P1; desenho da fase B v6 §3.5, E11, E12, E14, F9, F11): o que fica guardado no banco
//! das 5 tabelas da 0035 (`loja_raiz`, `conta_evento`, `caixa_aprovacao`, `caixa_retirada`, `caixa_retirada_chave`) e
//! da `loja_livres` da 0036 (T020): 6 tabelas.
//!
//! - **Só acréscimos:** os gatilhos ([`gatilhos`], postos em dia pelo `sync::criar_gatilhos` no `Banco::preparar` e
//!   depois de toda restauração) barram `UPDATE` e `DELETE` nas 6 tabelas, a não ser durante uma **exceção** do núcleo.
//!   São quatro, mais as limpezas:
//!   - a saída da retirada que deixou de ser canônica;
//!   - a da aprovação com a mesma identidade e resumo maior;
//!   - a da saída de conta que passou das 3 menores do tipo dela (T016);
//!   - a do item `livres` que não é o escolhido (T020, [`aplicar_livres`]);
//!   - e a limpeza da desistência e da restauração, com o [`limpar_saidas`], o [`preferir_as_saidas_deste`] e o
//!     [`limpar_livres_apos_juncao`] (`dados::excecao::com_excecao`).
//! - **A marca da exceção** é a função SQL `rustinho_excecao_do_registro()`, registrada pelo programa em toda conexão
//!   (`banco::registrar_funcoes`), sem `SQLITE_DETERMINISTIC` (F11). Ela é **da conexão** (B6 da revisão
//!   intermediária): só a conexão passada ao `dados::excecao::com_excecao` vê a marca ligada, e só dentro dele; ela volta a
//!   desligar ao sair (mesmo num pânico). A marca mora no `dados::excecao`, e não aqui, para o banco não depender da troca (nem a troca do banco). O
//!   `INSERT OR REPLACE` também não troca nada fora da exceção (B7). Uma conexão sem a função (um programa de
//!   fora) falha de forma visível ao tentar mudar ou apagar uma linha.
//! - **Nada vale só por estar no banco (E12):** a leitura confere de novo as assinaturas ([`raiz`], [`contas`]).

use rusqlite::{params, Connection, OptionalExtension};

use std::collections::{BTreeMap, BTreeSet};

use super::contas::{CorpoEvento, Criacao, EstadoDasContas, Evento, TaxaEscolhida};
use super::formato::Resumo;
use super::hex;
use super::loja::{comparar_raiz, ComparacaoRaiz, LinhaRaiz};
use super::registro_plano::{Aprovacao, EscolhaLivres, Livres, RegistroPlano, RetiradaLoja};
use crate::dados::gatilhos::Gatilho;
use crate::erro::{Erro, Resultado};
use crate::tempo;

/// As 6 tabelas que só aceitam acréscimos (a 6ª, a `loja_livres`, é da 0036; T020).
pub const TABELAS_SO_ACRESCIMO: [&str; 6] =
    ["loja_raiz", "conta_evento", "caixa_aprovacao", "caixa_retirada", "caixa_retirada_chave", "loja_livres"];

/// O número de itens de conta desconhecida na última viagem de cada caixa, na `config` (`<prefixo>:<caixa>`; o aviso de
/// Início usa o maior; 0 apaga). A troca a reexporta (`sync::CHAVE_P4_DESCONHECIDOS`). 010 (T020): mora aqui para o
/// protocolo 4 não depender da troca (o teste de dependências).
pub const CHAVE_DESCONHECIDOS: &str = "p4_assinado_por_desconhecida";

/// O texto do gatilho (vai ao registro do programa; a tela nunca chega aqui pelo caminho normal).
pub const TEXTO_SO_ACRESCIMO: &str = "o registro da loja só aceita acréscimos";

/// Os gatilhos das 6 tabelas, como devem estar no banco (quem os grava é o `sync::criar_gatilhos`, junto com os da
/// troca). Uma tabela que ainda não existe (um banco de estrutura antiga, só nos testes da maquinaria de migração)
/// fica sem gatilho.
pub(crate) fn gatilhos(conn: &Connection) -> Resultado<Vec<Gatilho>> {
    let mut v = Vec::new();
    for tabela in TABELAS_SO_ACRESCIMO {
        let existe: bool = conn.query_row(
            "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = ?1",
            [tabela],
            |l| l.get(0),
        )?;
        if !existe {
            continue;
        }
        for evento in ["UPDATE", "DELETE"] {
            let nome = format!("beta_{tabela}_sem_{}", evento.to_lowercase());
            let sql = format!(
                "CREATE TRIGGER {nome} BEFORE {evento} ON \"{tabela}\" WHEN rustinho_excecao_do_registro() = 0
                 BEGIN SELECT RAISE(ABORT, '{TEXTO_SO_ACRESCIMO}'); END"
            );
            v.push(Gatilho { nome, sql });
        }
        // B7 da revisão intermediária: o `INSERT OR REPLACE` apaga a linha que conflita sem disparar o gatilho de
        // `DELETE` (o SQLite só o dispara com `recursive_triggers`). Aqui, uma linha nova que conflita com uma que já
        // existe (a chave primária, ou o par `chave`, `conta` da aprovação) é ignorada, fora da exceção: nada é trocado.
        let conflito = match tabela {
            "loja_raiz" => "id = NEW.id",
            "caixa_aprovacao" => "resumo = NEW.resumo OR (chave = NEW.chave AND conta = NEW.conta)",
            "caixa_retirada_chave" => "resumo = NEW.resumo AND chave = NEW.chave",
            _ => "resumo = NEW.resumo",
        };
        let nome = format!("beta_{tabela}_sem_troca");
        let sql = format!(
            "CREATE TRIGGER {nome} BEFORE INSERT ON \"{tabela}\"
             WHEN rustinho_excecao_do_registro() = 0 AND EXISTS (SELECT 1 FROM \"{tabela}\" WHERE {conflito})
             BEGIN SELECT RAISE(IGNORE); END"
        );
        v.push(Gatilho { nome, sql });
    }
    Ok(v)
}

// ---------------------------------------------------------------------------
// A linha-raiz.
// ---------------------------------------------------------------------------

/// O que aconteceu ao fixar uma linha-raiz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fixacao {
    /// Era a primeira: ficou guardada e vale para sempre.
    Fixada,
    /// A mesma que já estava: nada muda.
    JaEra,
    /// A mesma chave com outro conteúdo (outra chave das cópias, uma data futura): descartada.
    Descartada,
    /// Outra chave da loja: é outra loja.
    OutraLoja,
}

/// Fixa a linha-raiz (§3.1): a primeira que este computador guarda vale para sempre. Uma linha-raiz que não confere é
/// recusada.
pub fn fixar_raiz(conn: &Connection, raiz: &LinhaRaiz) -> Resultado<Fixacao> {
    if !raiz.valida() {
        return Err(Erro::validacao("A identidade da loja que chegou não confere."));
    }
    // B-1 da revisão curta: primeiro grava (se não houver nenhuma) e depois relê, sem a janela entre ler e gravar em
    // que outra conexão poderia fixar outra linha-raiz (com o gatilho do B7, o `INSERT` que conflita é ignorado sem
    // erro). O que vale é o que ficou guardado.
    let json = serde_json::to_string(raiz).map_err(|e| Erro::Interno(format!("linha-raiz: {e}")))?;
    let gravou = conn.execute(
        "INSERT OR IGNORE INTO loja_raiz (id, json, recebido_em) VALUES (1, ?1, ?2)",
        params![json, tempo::agora()],
    )? == 1;
    let fixada = self::raiz(conn)?.ok_or_else(|| Erro::Interno("a linha-raiz não ficou guardada".into()))?;
    Ok(match comparar_raiz(&fixada, raiz) {
        ComparacaoRaiz::Igual if gravou => Fixacao::Fixada,
        ComparacaoRaiz::Igual => Fixacao::JaEra,
        ComparacaoRaiz::MesmaChaveOutroConteudo => Fixacao::Descartada,
        ComparacaoRaiz::OutraLoja => Fixacao::OutraLoja,
    })
}

/// 010 (T006a, P4; H4): este computador já guarda alguma linha-raiz (mesmo uma que não confere, mexida por fora)?
/// É para a marca de entrada e a desistência, que limpam o que a tentativa deixou, e não para confiar nela.
pub fn tem_linha_raiz(conn: &Connection) -> Resultado<bool> {
    let tem_a_tabela: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'loja_raiz'",
        [],
        |l| l.get(0),
    )?;
    if !tem_a_tabela {
        return Ok(false);
    }
    Ok(conn.query_row("SELECT EXISTS (SELECT 1 FROM loja_raiz)", [], |l| l.get(0))?)
}

/// A linha-raiz fixada neste computador, conferida de novo (E12). Uma linha guardada que não confere (mexida por fora)
/// é um erro: este computador não sabe mais de que loja é, e nada é feito em nome dela.
pub fn raiz(conn: &Connection) -> Resultado<Option<LinhaRaiz>> {
    // Um banco de estrutura antiga aberto sem migrar (o modo seguro de um banco com defeito) não tem a tabela: não
    // tem linha-raiz.
    let tem_a_tabela: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'loja_raiz'",
        [],
        |l| l.get(0),
    )?;
    if !tem_a_tabela {
        return Ok(None);
    }
    let Some(json) =
        conn.query_row("SELECT json FROM loja_raiz WHERE id = 1", [], |l| l.get::<_, String>(0)).optional()?
    else {
        return Ok(None);
    };
    match serde_json::from_str::<LinhaRaiz>(&json) {
        Ok(r) if r.valida() => Ok(Some(r)),
        _ => Err(Erro::campo(CAMPO_REGISTRO_DA_LOJA_ILEGIVEL, TEXTO_REGISTRO_DA_LOJA_ILEGIVEL)),
    }
}

/// Parecer 92 (M-1): o erro da linha-raiz que não se lê. Ele é um texto para a tela, com o que fazer (o `Erro::Interno`
/// de antes virava "Tente de novo", o conselho errado), e o campo marca o caso para quem o trata em silêncio
/// ([`e_registro_ilegivel`]).
pub const CAMPO_REGISTRO_DA_LOJA_ILEGIVEL: &str = "registro_da_loja_ilegivel";

/// O que a tela mostra quando a identidade da loja guardada não se lê.
/// Parecer 111, M-3 (T023): sem palavra técnica e sem culpar a pessoa.
pub const TEXTO_REGISTRO_DA_LOJA_ILEGIVEL: &str =
    "Não foi possível confirmar os dados da loja guardados neste computador. Restaure uma cópia de segurança; se \
     continuar, avise o suporte.";

/// O erro é o da linha-raiz que não se lê ([`raiz`]).
pub fn e_registro_ilegivel(e: &Erro) -> bool {
    e.nome_do_campo() == Some(CAMPO_REGISTRO_DA_LOJA_ILEGIVEL)
}

// ---------------------------------------------------------------------------
// As contas.
// ---------------------------------------------------------------------------

/// Guarda uma criação de conta em `conta_evento` (E14, F9): a primeira com `conta` = ela mesma e `posicao` = 0; as
/// outras com `conta` = o criador e `posicao` = a posição na corrente dele (ela é um evento da corrente do criador).
/// Quem chama guarda só o que conferiu. Devolve se era nova.
pub fn guardar_criacao(conn: &Connection, c: &Criacao) -> Resultado<bool> {
    let id = c.id();
    let (conta, posicao) = if c.primeira() { (id, 0) } else { (c.criador, c.criador_posicao) };
    let json = c.para_json()?;
    let n = conn.execute(
        "INSERT OR IGNORE INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
         VALUES (?1, ?2, ?3, ?4, 'criacao', ?5, ?6)",
        params![hex(&id), hex(&conta), posicao, hex(&c.criador_anterior), json, tempo::agora()],
    )?;
    Ok(n == 1)
}

/// Guarda um evento de conta em `conta_evento`. Quem chama guarda só o que conferiu. Devolve se era novo.
pub fn guardar_evento(conn: &Connection, e: &Evento) -> Resultado<bool> {
    let json = e.para_json()?;
    let n = conn.execute(
        "INSERT OR IGNORE INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![hex(&e.resumo()), hex(&e.conta), e.posicao, hex(&e.anterior), e.corpo.tipo(), json, tempo::agora()],
    )?;
    Ok(n == 1)
}

// ---------------------------------------------------------------------------
// As aprovações.
// ---------------------------------------------------------------------------

/// Guarda uma aprovação em `caixa_aprovacao` (uma por identidade: `chave`, `conta`). Quem chama guarda só o que
/// conferiu. Devolve se era nova.
pub fn guardar_aprovacao(conn: &Connection, a: &Aprovacao) -> Resultado<bool> {
    let tipo = match a {
        Aprovacao::Loja(_) => "loja",
        Aprovacao::Atendente(_) => "atendente",
    };
    let json = a.para_json()?;
    let n = conn.execute(
        "INSERT OR IGNORE INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![hex(&a.resumo()), hex(&a.chave()), hex(&a.conta()), tipo, json],
    )?;
    Ok(n == 1)
}

/// As aprovações guardadas (as que não se leem são descartadas; o registro confere as assinaturas de novo).
pub fn aprovacoes(conn: &Connection) -> Resultado<Vec<Aprovacao>> {
    let mut st = conn.prepare("SELECT json FROM caixa_aprovacao")?;
    let linhas: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(linhas.iter().filter_map(|j| Aprovacao::de_json(j)).collect())
}

/// As criações e os eventos guardados, como estão (sem conferir), e quantas linhas não se leem.
pub fn criacoes_e_eventos(conn: &Connection) -> Resultado<(Vec<Criacao>, Vec<Evento>, usize)> {
    let mut st = conn.prepare("SELECT tipo, json FROM conta_evento")?;
    let linhas: Vec<(String, String)> = st.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut criacoes = Vec::new();
    let mut eventos = Vec::new();
    let mut ilegiveis = 0;
    for (tipo, json) in &linhas {
        if tipo == "criacao" {
            match Criacao::de_json(json) {
                Some(c) => criacoes.push(c),
                None => ilegiveis += 1,
            }
        } else {
            match Evento::de_json(json) {
                Some(e) => eventos.push(e),
                None => ilegiveis += 1,
            }
        }
    }
    Ok((criacoes, eventos, ilegiveis))
}

/// O estado das contas a partir do que está guardado, conferido de novo (E12): uma linha mexida por fora (o JSON
/// estragado, outra assinatura) é descartada, como se tivesse chegado assim.
pub fn contas(conn: &Connection, raiz: &LinhaRaiz) -> Resultado<EstadoDasContas> {
    let (criacoes, eventos, ilegiveis) = criacoes_e_eventos(conn)?;
    let mut estado = EstadoDasContas::calcular(raiz, &criacoes, &eventos);
    estado.descartados += ilegiveis;
    Ok(estado)
}

// ---------------------------------------------------------------------------
// As retiradas e o registro inteiro.
// ---------------------------------------------------------------------------

/// Guarda uma retirada em `caixa_retirada` e as chaves dela em `caixa_retirada_chave`. Quem chama guarda só o que
/// conferiu. Devolve se era nova.
pub fn guardar_retirada(conn: &Connection, x: &RetiradaLoja) -> Resultado<bool> {
    let json = x.para_json()?;
    let resumo = hex(&x.resumo());
    let n = conn.execute(
        "INSERT OR IGNORE INTO caixa_retirada (resumo, conta, json) VALUES (?1, ?2, ?3)",
        params![resumo, hex(&x.conta), json],
    )?;
    for k in &x.chaves {
        conn.execute(
            "INSERT OR IGNORE INTO caixa_retirada_chave (resumo, chave) VALUES (?1, ?2)",
            params![resumo, hex(k)],
        )?;
    }
    Ok(n == 1)
}

/// As retiradas guardadas (as que não se leem são descartadas; o registro confere as assinaturas de novo).
pub fn retiradas(conn: &Connection) -> Resultado<Vec<RetiradaLoja>> {
    let mut st = conn.prepare("SELECT json FROM caixa_retirada")?;
    let linhas: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(linhas.iter().filter_map(|j| RetiradaLoja::de_json(j)).collect())
}

/// O registro plano calculado do que está guardado (as contas, as aprovações e as retiradas), conferido de novo (E12).
/// 010 (T008, P1; desenho da fase B v6 §8): o resumo do registro guardado: o SHA-256 da lista ordenada dos resumos de
/// tudo o que está guardado (criações e eventos das contas, aprovações e retiradas), cada um com o prefixo do tipo e
/// o tamanho fixo. É calculado do banco a cada uso (uma leitura de índices, sem conferir assinatura): assim nunca
/// fica velho, e não há invalidação a esquecer; o que é caro (a cópia do registro em JSON) é que fica na memória,
/// presa a este resumo. Sem as tabelas da Beta: o resumo do vazio.
pub fn resumo_do_registro(conn: &Connection) -> Resultado<super::formato::Resumo> {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"rustinho/p4/resumo-do-registro\0");
    for (tipo, sql) in [
        (b'e', "SELECT resumo FROM conta_evento ORDER BY resumo"),
        (b'a', "SELECT resumo FROM caixa_aprovacao ORDER BY resumo"),
        (b'x', "SELECT resumo FROM caixa_retirada ORDER BY resumo"),
        // 010 (T020, P3): o item `livres` escolhido, com o prefixo próprio.
        (b'l', "SELECT resumo FROM loja_livres ORDER BY resumo"),
    ] {
        let mut st = match conn.prepare(sql) {
            Ok(st) => st,
            Err(rusqlite::Error::SqliteFailure(_, Some(m))) if m.contains("no such table") => continue,
            Err(e) => return Err(e.into()),
        };
        let linhas = st.query_map([], |l| l.get::<_, String>(0))?;
        for r in linhas {
            let r = r?;
            h.update([tipo]);
            h.update(r.as_bytes());
            h.update([0]);
        }
    }
    Ok(h.finalize().into())
}

pub fn registro(conn: &Connection, raiz: &LinhaRaiz) -> Resultado<(EstadoDasContas, RegistroPlano)> {
    let contas = contas(conn, raiz)?;
    let reg = RegistroPlano::calcular(raiz, &contas, &aprovacoes(conn)?, &retiradas(conn)?);
    Ok((contas, reg))
}

/// 010 (T006a; aviso da revisão 14): guarda a aprovação escolhida da identidade dela (`chave`, `conta`). Se já há
/// outra guardada com a mesma identidade e resumo maior, a de menor resumo entra pela exceção, no lugar da outra (o
/// `UNIQUE (chave, conta)` ficaria com a primeira que chegou). Devolve se mudou algo.
pub fn guardar_aprovacao_escolhida(conn: &Connection, a: &Aprovacao) -> Resultado<bool> {
    if guardar_aprovacao(conn, a)? {
        return Ok(true);
    }
    let resumo = hex(&a.resumo());
    let guardada: Option<String> = conn
        .query_row(
            "SELECT resumo FROM caixa_aprovacao WHERE chave = ?1 AND conta = ?2",
            params![hex(&a.chave()), hex(&a.conta())],
            |l| l.get(0),
        )
        .optional()?;
    match guardada {
        // O hexadecimal em minúsculas, do mesmo tamanho, tem a mesma ordem dos bytes.
        Some(outra) if outra.len() == resumo.len() && outra > resumo => {
            crate::dados::excecao::com_excecao(conn, || {
                conn.execute("DELETE FROM caixa_aprovacao WHERE resumo = ?1", [&outra])?;
                guardar_aprovacao(conn, a)
            })
        }
        _ => Ok(false),
    }
}

/// 010 (T006a; E7, D7): aplica o registro que chegou (no ingresso; na troca, a T008). Junta o que chegou ao que já está
/// guardado, calcula o estado (o ponto fixo: contas, aprovações, retiradas) e guarda **só o que vale**: as cópias de
/// criações e eventos que conferem, as aprovações escolhidas e as retiradas do conjunto canônico. O que não vale não
/// fica. Devolve o estado e o registro de depois. Quem chama dá a transação (no ingresso, se a própria chave não ficar
/// autorizada, tudo é desfeito).
pub fn aplicar(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes_novas: &[Aprovacao],
    retiradas_novas: &[RetiradaLoja],
) -> Resultado<(EstadoDasContas, RegistroPlano)> {
    aplicar_com_relato(conn, raiz, criacoes, eventos, aprovacoes_novas, retiradas_novas).map(|(e, r, _)| (e, r))
}

/// O que chegou, conferido contra o guardado, sem gravar nada (010, T007 e T008).
struct Conferido {
    guardadas: Vec<Criacao>,
    guardados: Vec<Evento>,
    /// O que chegou, sem o que a memória de recusas já recusou de vez.
    criacoes: Vec<Criacao>,
    eventos: Vec<Evento>,
    aprovacoes: Vec<Aprovacao>,
    retiradas: Vec<RetiradaLoja>,
    /// Quantas retiradas guardadas vêm antes das que chegaram na lista do `reg`.
    retiradas_guardadas: usize,
    estado: EstadoDasContas,
    reg: RegistroPlano,
}

/// Confere o que chegou contra o guardado (os tetos só para o que chegou; o guardado nunca sai) e põe as recusas
/// definitivas na memória de recusas (o que só espera não vai). Não grava no banco.
fn conferir(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes_novas: &[Aprovacao],
    retiradas_novas: &[RetiradaLoja],
    herdadas: &BTreeSet<Resumo>,
) -> Resultado<Conferido> {
    // 010 (T007, P3): o que já foi recusado de vez neste processo nem é conferido de novo.
    use super::recusas;
    // Revisão 24, B9: as recusas valem só para esta linha-raiz.
    let da = raiz.resumo();
    let fora = |json: Resultado<String>| json.map(|j| recusas::recusado(&da, &j)).unwrap_or(true);
    let criacoes: Vec<Criacao> = criacoes.iter().filter(|c| !fora(c.para_json())).cloned().collect();
    // 010 (T015, P4; M-6, opção (a)): as passagens não passam pelo filtro da memória. Uma passagem recusada de vez numa
    // passada anterior é conferida e recusada de novo neste cálculo, e assim libera o aceitar que a cita, como num
    // computador que viu as duas juntas. Ela continua indo à memória (para todo o resto).
    let eventos: Vec<Evento> = eventos
        .iter()
        .filter(|e| matches!(e.corpo, CorpoEvento::PassarVagas(_)) || !fora(e.para_json()))
        .cloned()
        .collect();
    let aprovacoes_n: Vec<Aprovacao> = aprovacoes_novas.iter().filter(|a| !fora(a.para_json())).cloned().collect();
    let retiradas_n: Vec<RetiradaLoja> = retiradas_novas.iter().filter(|x| !fora(x.para_json())).cloned().collect();
    let (guardadas, guardados, _) = criacoes_e_eventos(conn)?;
    // 010 (T007, P1): os tetos valem só para o que chegou; o guardado nunca sai (doc 23 §4.2 v15).
    // T015 (P4; M-9): na gravação, as passagens que a fase 1 recusou pelo conteúdo vêm herdadas.
    let estado =
        EstadoDasContas::calcular_com_novos_herdando(raiz, &guardadas, &guardados, &criacoes, &eventos, herdadas);
    let guardadas_a = aprovacoes(conn)?;
    let mut todas_x = retiradas(conn)?;
    let retiradas_guardadas = todas_x.len();
    todas_x.extend(retiradas_n.iter().cloned());
    // 010 (T007, P2): os tetos das aprovações valem só para as novas; a retirada nunca é recusada por falta de lugar.
    let reg = RegistroPlano::calcular_com_novas(raiz, &estado, &guardadas_a, &aprovacoes_n, &todas_x);
    // T007, P3, e T008, revisão 24, A2: as recusas definitivas do que chegou (teto, forma, assinatura, posição) ficam
    // na memória, pelo que o cálculo já conferiu (sem conferir de novo); o que só espera, e as cópias excedentes (que
    // nem foram conferidas), não.
    let lembrar = |json: Resultado<String>| {
        if let Ok(j) = json {
            recusas::lembrar(&da, &j);
        }
    };
    // Revisão 27, B-7: os recusados por teto num conjunto (a busca na lista era linear, por item que chegou).
    let teto_contas: std::collections::BTreeSet<_> = estado.recusados_teto.iter().copied().collect();
    let teto_aprovacoes: std::collections::BTreeSet<_> = reg.recusados_teto.iter().copied().collect();
    for c in &criacoes {
        let id = c.id();
        if teto_contas.contains(&id) || estado.criacoes_recusadas.contains(&(id, c.assinaturas())) {
            lembrar(c.para_json());
        }
    }
    for e in &eventos {
        let resumo = e.resumo();
        if teto_contas.contains(&resumo) || estado.eventos_recusados.contains(&(resumo, e.assinatura)) {
            lembrar(e.para_json());
        }
    }
    for (i, a) in aprovacoes_n.iter().enumerate() {
        if teto_aprovacoes.contains(&a.resumo()) || reg.aprovacoes_recusadas.contains(&i) {
            lembrar(a.para_json());
        }
    }
    for (i, x) in retiradas_n.iter().enumerate() {
        if reg.retiradas_recusadas.contains(&(retiradas_guardadas + i)) {
            lembrar(x.para_json());
        }
    }
    Ok(Conferido {
        guardadas,
        guardados,
        criacoes,
        eventos,
        aprovacoes: aprovacoes_n,
        retiradas: retiradas_n,
        retiradas_guardadas,
        estado,
        reg,
    })
}

/// O que chegou, por tipo: as criações, os eventos, as aprovações e as retiradas.
pub type Chegada = (Vec<Criacao>, Vec<Evento>, Vec<Aprovacao>, Vec<RetiradaLoja>);

/// 010 (T008, revisão 24, A2): a conferência **sem gravar**, para rodar antes da transação de gravação (que já começa
/// reservando a gravação, D-05: o que se confere dentro dela segura as vendas). Põe as recusas definitivas na memória
/// e devolve o que chegou sem elas e sem as cópias excedentes; a gravação, depois, confere de novo só o que sobrou.
/// É seguro porque essas recusas não dependem do estado (são fixas pelo conteúdo); o teto depende do guardado e fica
/// para a gravação decidir.
#[cfg(test)]
pub fn sem_os_recusados(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes: &[Aprovacao],
    retiradas: &[RetiradaLoja],
) -> Resultado<Chegada> {
    sem_os_recusados_e_herdadas(conn, raiz, criacoes, eventos, aprovacoes, retiradas).map(|(c, _)| c)
}

/// 010 (T015, P4; desenho A §5.2, M-9, B-38(a)): o mesmo, e também o conjunto das passagens recusadas **pelo
/// conteúdo** nesta conferência (a forma, a posição, o saldo, o teto), preenchido pelo próprio cálculo e nunca pelo
/// `eventos_recusados` inteiro (que mistura a recusa pela assinatura). Elas saem da entrada da fase 2, que as herda
/// como recusadas sem conferir de novo ([`aplicar_com_relato_herdando`]).
pub fn sem_os_recusados_e_herdadas(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes: &[Aprovacao],
    retiradas: &[RetiradaLoja],
) -> Resultado<(Chegada, BTreeSet<Resumo>)> {
    let k = conferir(conn, raiz, criacoes, eventos, aprovacoes, retiradas, &BTreeSet::new())?;
    let e = &k.estado;
    let herdadas = e.passagens_recusadas.clone();
    let criacoes = k
        .criacoes
        .into_iter()
        .filter(|c| {
            let chave = (c.id(), c.assinaturas());
            !e.criacoes_recusadas.contains(&chave) && !e.criacoes_excedentes.contains(&chave)
        })
        .collect();
    let eventos = k
        .eventos
        .into_iter()
        .filter(|v| {
            let chave = (v.resumo(), v.assinatura);
            !e.eventos_recusados.contains(&chave)
                && !e.eventos_excedentes.contains(&chave)
                && !herdadas.contains(&chave.0)
        })
        .collect();
    let aprovacoes = k
        .aprovacoes
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !k.reg.aprovacoes_recusadas.contains(i))
        .map(|(_, a)| a)
        .collect();
    let retiradas = k
        .retiradas
        .into_iter()
        .enumerate()
        .filter(|(i, _)| !k.reg.retiradas_recusadas.contains(&(k.retiradas_guardadas + i)))
        .map(|(_, x)| x)
        .collect();
    Ok(((criacoes, eventos, aprovacoes, retiradas), herdadas))
}

/// 010 (T008, P3): o mesmo que [`aplicar`], e também quantos itens que chegaram ficaram de fora por serem de uma conta
/// que este computador não conhece (ou por esperarem um anterior que não veio): é o aviso "há coisas assinadas por
/// uma conta que este computador não conhece" (doc 23 §4.2 v15, V9-M1, V10-M2). O guardado é sempre fechado; esse
/// número só existe na chegada.
pub fn aplicar_com_relato(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes_novas: &[Aprovacao],
    retiradas_novas: &[RetiradaLoja],
) -> Resultado<(EstadoDasContas, RegistroPlano, usize)> {
    aplicar_com_relato_herdando(conn, raiz, criacoes, eventos, aprovacoes_novas, retiradas_novas, &BTreeSet::new())
}

/// 010 (T015, P4; M-9): o mesmo, com as passagens que a fase 1 recusou pelo conteúdo (`herdadas`), que liberam as
/// citações sem conferir de novo. O que está aplicado no guardado vence o herdado (B-41).
pub fn aplicar_com_relato_herdando(
    conn: &Connection,
    raiz: &LinhaRaiz,
    criacoes: &[Criacao],
    eventos: &[Evento],
    aprovacoes_novas: &[Aprovacao],
    retiradas_novas: &[RetiradaLoja],
    herdadas: &BTreeSet<Resumo>,
) -> Resultado<(EstadoDasContas, RegistroPlano, usize)> {
    let Conferido { guardadas, guardados, criacoes, eventos, estado, reg, .. } =
        conferir(conn, raiz, criacoes, eventos, aprovacoes_novas, retiradas_novas, herdadas)?;
    let mut cs = guardadas;
    cs.extend(criacoes);
    let mut es = guardados;
    es.extend(eventos);
    let (boas_c, boas_e) = estado.copias_que_valem(raiz, &cs, &es);
    for c in boas_c {
        guardar_criacao(conn, c)?;
    }
    for e in boas_e {
        guardar_evento(conn, e)?;
    }
    for a in reg.aprovacoes.values() {
        guardar_aprovacao_escolhida(conn, a)?;
    }
    for x in reg.retiradas.values() {
        guardar_retirada(conn, x)?;
    }
    // 010 (T006a, P5): o conjunto canônico guardado. A retirada guardada que confere, mas deixou de ser a escolhida de
    // toda chave dela (todas conhecidas aqui), sai pela exceção. Uma que lista uma chave ainda desconhecida fica: ela
    // pode ser a escolhida quando a aprovação dessa chave chegar.
    for x in retiradas(conn)? {
        let resumo = x.resumo();
        if reg.retiradas.contains_key(&resumo)
            || x.confere(raiz, &estado) != super::registro_plano::Confere::Sim
            || !x.chaves.iter().all(|k| reg.conhecidas.contains(k))
        {
            continue;
        }
        let r = hex(&resumo);
        crate::dados::excecao::com_excecao(conn, || {
            conn.execute("DELETE FROM caixa_retirada_chave WHERE resumo = ?1", [&r])?;
            conn.execute("DELETE FROM caixa_retirada WHERE resumo = ?1", [&r])?;
            Ok(())
        })?;
    }
    // 010 (T016; desenho A §6.2): a saída guardada que deixou de estar entre as 3 menores do tipo dela sai pela exceção
    // (a terceira, ao lado da retirada canônica e da aprovação de mesma identidade).
    // Parecer 52, M-3: só quando as escolhidas da conta estão de fato no banco (uma linha forjada com o mesmo resumo da
    // que empurra bloquearia a gravação dela, e a empurrada sumiria sem a outra entrar).
    let guardada = |r: &Resumo| -> Resultado<bool> {
        let json: Option<String> =
            conn.query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [hex(r)], |l| l.get(0)).optional()?;
        Ok(json.and_then(|j| Evento::de_json(&j)).is_some_and(|e| e.corpo.saida() && e.resumo() == *r))
    };
    for resumo in &estado.saidas_fora {
        let Some(conta) = es.iter().find(|e| e.resumo() == *resumo).map(|e| e.conta) else { continue };
        let escolhidas = estado.conta(&conta).map(|c| c.saidas.iter().map(|s| s.2).collect::<Vec<_>>());
        let mut todas = true;
        for s in escolhidas.unwrap_or_default() {
            todas &= guardada(&s)?;
        }
        if !todas {
            continue;
        }
        let r = hex(resumo);
        crate::dados::excecao::com_excecao(conn, || {
            Ok(conn.execute("DELETE FROM conta_evento WHERE resumo = ?1", [&r])?)
        })?;
    }
    // T015 (P5; B-35): o que está segurado por citação ausente (e o que depende disso) não é de conta desconhecida.
    let desconhecidos = estado.esperando - estado.segurados + reg.de_conta_desconhecida;
    let (e, r) = registro(conn, raiz)?;
    apagar_desconhecidos_de_retirados(conn, &r)?;
    // 010 (T018; desenho A §8.2): o passo único no fim de toda junção (a viagem e o ingresso).
    refazer_usuarios(conn, &e)?;
    Ok((e, r, desconhecidos))
}

/// 010 (T018; desenho A §8.2, V7-B6): grava `uso` sem registrar nada no log da troca e devolve a marca `aplicando` ao
/// valor que ela tinha (e não a 0, como o `sync::sem_registrar`): dentro de um lote da troca (a marca já ligada), o
/// resto do lote continua sem virar alteração local. Fica aqui (e não no `sync`) porque o `protocolo4` não depende do
/// `sync` (seria um ciclo novo entre os módulos).
pub(crate) fn sem_registrar_mantendo<T>(
    conn: &Connection,
    uso: impl FnOnce(&Connection) -> Resultado<T>,
) -> Resultado<T> {
    let antes: i64 = conn.query_row("SELECT aplicando FROM sync_estado WHERE id = 1", [], |l| l.get(0))?;
    conn.execute("UPDATE sync_estado SET aplicando = 1 WHERE id = 1", [])?;
    // Parecer 77, B-11: a marca volta ao valor de antes também quando `uso` falha (quem chama pode seguir na mesma
    // transação, e nada dela pode deixar de ir ao log por engano).
    let r = uso(conn);
    conn.execute("UPDATE sync_estado SET aplicando = ?1 WHERE id = 1", [antes])?;
    r
}

/// 0.9.20: uma senha com que a pessoa entra como caixa.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SenhaDeCaixa {
    /// Quando foi criada (em nanossegundos).
    pub quando: i128,
    /// O que vai na ficha: o resumo da senha ou a marca de quem deixou a gerência.
    pub hash: String,
}

/// A última senha da ficha `cadastro`. `com_marcas`: também a marca de quem virou gerente, ou deixou de ser, e cuja conta ainda
/// não chegou.
fn senha_da_ficha(conn: &Connection, cadastro: &str, com_marcas: bool) -> Resultado<Option<SenhaDeCaixa>> {
    Ok(conn
        .prepare_cached(
            "SELECT json_extract(dados,'$.senha_hash'), json_extract(dados,'$.senha_em')
           FROM alteracao WHERE tabela='usuario' AND chave=json_array(?1) AND compactada=0
            AND json_valid(dados) AND json_type(dados,'$.senha_em')='integer' AND json_extract(dados,'$.senha_em')>0
            AND json_type(dados,'$.senha_hash')='text' AND (?2 OR json_extract(dados,'$.senha_hash') LIKE '$argon2id$%')
          ORDER BY json_extract(dados,'$.senha_em') DESC, ordem DESC, id DESC LIMIT 1",
        )?
        .query_row(params![cadastro, com_marcas], |l| {
            Ok(SenhaDeCaixa { hash: l.get(0)?, quando: i128::from(l.get::<_, i64>(1)?) * 1000 })
        })
        .optional()?)
}

/// 0.9.20: a última senha das fichas da pessoa, entre todas as que foram reunidas ([`senha_da_ficha`]).
fn senha_das_fichas(
    conn: &Connection,
    estado: &EstadoDasContas,
    id: &str,
    com_marcas: bool,
) -> Resultado<Option<SenhaDeCaixa>> {
    let mut ultima = None;
    for cadastro in estado.cadastros_da_pessoa(id) {
        ultima = ultima.max(senha_da_ficha(conn, cadastro, com_marcas)?);
    }
    Ok(ultima)
}

/// 0.9.20: a senha com que a pessoa entra como caixa: a criada por último, entre as das fichas dela e a que ela tinha ao
/// deixar a gerência. `None` se nenhuma tem data (só as gravadas pela dev.3).
pub(crate) fn senha_de_caixa(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<Option<SenhaDeCaixa>> {
    let sem_senha = |quando| SenhaDeCaixa { quando, hash: crate::usuarios::SEM_SENHA_DEFINIDA.into() };
    let ao_sair = estado
        .senha_depois_da_retirada(id)
        .map(|(quando, _, hash)| SenhaDeCaixa { quando, hash })
        .or_else(|| estado.senha_trocada_por_outra(id).map(sem_senha));
    let das_fichas = senha_das_fichas(conn, estado, id, false)?;
    if das_fichas.is_none() {
        // A que a dev.3 redefiniu depois da saída está na versão que vale, sem data.
        for cadastro in estado.cadastros_da_pessoa(id) {
            let senha = versao_que_vale(conn, cadastro)?.and_then(|v| v.senha);
            if let Some(hash) = senha.filter(|s| !s.starts_with(crate::usuarios::MARCADOR_DE_CAIXA_POR_RETIRADA)) {
                return Ok(Some(SenhaDeCaixa { quando: ao_sair.map_or(0, |s| s.quando), hash }));
            }
        }
    }
    // No empate, a de quem saiu: ela foi escolhida já sabendo da outra.
    Ok(das_fichas.filter(|f| ao_sair.as_ref().is_none_or(|s| f.quando > s.quando)).or(ao_sair))
}

/// 0.9.20: o cargo da pessoa precisa da decisão de um gerente? Duas coisas o põem em dúvida, e até lá ela entra como caixa,
/// com a senha devolvida:
/// - alguém lhe deu uma senha de caixa sem saber da promoção, e quem a promoveu também não sabia dela. Se isso acontecesse com
///   todos os gerentes, o promovido há mais tempo continuaria: a loja nunca fica sem nenhum;
/// - dois gerentes escolheram cargos opostos ao mesmo tempo ([`EstadoDasContas::cargo_a_confirmar`]).
pub(crate) fn cargo_pendente(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<Option<SenhaDeCaixa>> {
    let pendente = estado.cargo_a_confirmar(id) || {
        let mut outro_fica = false;
        let mut primeiro = None;
        let minha = senha_de_caixa_desconhecida(conn, estado, id)?;
        for desta in estado.gerentes().filter(|_| minha) {
            outro_fica = outro_fica || !senha_de_caixa_desconhecida(conn, estado, desta.2)?;
            primeiro = Some(primeiro.map_or(desta, |p| desta.min(p)));
        }
        minha && (outro_fica || primeiro.is_none_or(|(_, _, pessoa)| pessoa != id))
    };
    if !pendente {
        return Ok(None);
    }
    let sem_senha = || SenhaDeCaixa { quando: 0, hash: crate::usuarios::SEM_SENHA_DEFINIDA.into() };
    Ok(Some(senha_de_caixa(conn, estado, id)?.unwrap_or_else(sem_senha)))
}

/// Alguém deu à pessoa uma senha de caixa que quem a promoveu não conhecia? No cadastro da promoção, a data que ela assinou
/// diz qual ele já conhecia (sem ela, não há o que comparar). Nos reunidos depois, só conta uma senha mais nova que a de
/// gerente e que quem os juntou também não conhecia: a junção sozinha nunca tira a gerência de ninguém.
fn senha_de_caixa_desconhecida(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<bool> {
    let Some(conta) = estado.conta_da_senha(id).and_then(|c| estado.conta(&c)) else { return Ok(false) };
    let Some(data) = estado.data_da_senha(id) else { return Ok(false) };
    let dos_reunidos = estado.data_das_juncoes(id).map_or(data, |j| j.max(data));
    for cadastro in estado.cadastros_da_pessoa(id) {
        let conhecida = if cadastro == conta.cadastro {
            conta.senha_caixa_em.map_or(i128::MAX, |em| i128::from(em) * 1000)
        } else {
            dos_reunidos
        };
        if senha_da_ficha(conn, cadastro, false)?.is_some_and(|s| s.quando > conhecida) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// 010 (T018; desenho A §8.2): o passo único "refazer as colunas derivadas" da `usuario` pelo `estado` das contas: a linha
/// de um gerente fica gerente, ativa e com o marcador no `senha_hash`; a linha sem conta deixa de ser gerente.
/// 017 (T003; desenho v2, S13): a linha em que todas as contas saíram deixa de ser gerente e perde o marcador. Quem saiu
/// da loja fica inativo; quem só deixou de ser gerente é um operador comum, com o `ativo` e a senha da versão da linha
/// que vale no log ([`versao_que_vale`]).
/// 0.9.20: o operador que saiu por falta de uso também fica inativo aqui; se a saída foi desfeita (um uso mais novo chegou, um
/// gerente manteve a conta), ele volta ao `ativo` do log. Gerente nunca sai assim.
/// Idempotente: compara antes e só escreve o que mudou, sem gravar alteração no log (nada disto viaja: cada caixa
/// refaz igual a partir do mesmo estado e do mesmo log). Devolve quantas linhas mudou.
pub fn refazer_usuarios(conn: &Connection, estado: &EstadoDasContas) -> Resultado<usize> {
    refazer_com_conta_mantida(conn, estado, None)
}

/// O gerente pode manter uma conta que saiu depois da cópia restaurada.
/// Continua valendo a ficha, inclusive a desativação manual ou a saída da loja.
pub(crate) fn refazer_com_conta_mantida(
    conn: &Connection,
    estado: &EstadoDasContas,
    mantida: Option<&str>,
) -> Resultado<usize> {
    let anteriores = conn
        .prepare("SELECT anterior FROM usuario_vinculo WHERE principal IS NOT NULL")?
        .query_map([], |r| r.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    let mut voltando = std::collections::BTreeSet::new();
    for id in anteriores {
        if !estado.vinculos.contains_key(&id) {
            conn.execute("UPDATE usuario_vinculo SET principal=NULL WHERE anterior=?1", [&id])?;
            voltando.insert(id);
        }
    }
    for (anterior, principal) in &estado.vinculos {
        conn.execute(
            "INSERT INTO usuario_vinculo(anterior,principal) VALUES(?1,?2)
            ON CONFLICT(anterior) DO UPDATE SET principal=excluded.principal WHERE principal IS NOT excluded.principal",
            params![anterior, principal],
        )?;
    }
    use super::contas::SituacaoDaLinha;
    use rusqlite::types::ValueRef;
    // Parecer 109, A-2 (T023): `gerente` e `ativo` são lidos sem tipo (`como_01_sql`): um valor não canônico já
    // gravado (texto, fração, 2) nunca impede a abertura; ele é curado aqui. O `senha_hash` que não é texto conta
    // como "não é o marcador".
    type Linha = (String, Option<bool>, Option<bool>, Option<String>);
    let linhas: Vec<Linha> = conn
        .prepare("SELECT id, gerente, ativo, senha_hash FROM usuario")?
        .query_map([], |l| {
            let senha = match l.get_ref(3)? {
                ValueRef::Text(t) => std::str::from_utf8(t).ok().map(str::to_string),
                _ => None,
            };
            Ok((l.get(0)?, como_01_sql(l.get_ref(1)?), como_01_sql(l.get_ref(2)?), senha))
        })?
        .collect::<Result<_, _>>()?;
    let por_falta_de_uso = crate::cadastros::sem_uso::saidas(conn, &estado.deixaram_de_ser_gerente())?;
    let mut mudar = Vec::new();
    for (id, gerente, ativo, senha) in linhas {
        // O nome e a situação continuam seguindo a ordem geral da troca. A senha tem data própria.
        let da_senha = |s: SenhaDeCaixa| (Some(s.hash), i64::try_from(s.quando / 1000).ok());
        // O que a linha tem de ser; a senha `None` fica como está.
        let (g, a, (s, instante)) = match estado.situacao_da_linha(&id) {
            SituacaoDaLinha::Gerente => match cargo_pendente(conn, estado, &id)? {
                Some(senha) => (false, true, da_senha(senha)),
                None => {
                    let hash = crate::usuarios::MARCADOR_DE_GERENTE.to_string();
                    let data = estado.data_da_senha(&id);
                    (
                        true,
                        true,
                        data.map_or((Some(hash.clone()), None), |quando| da_senha(SenhaDeCaixa { quando, hash })),
                    )
                }
            },
            SituacaoDaLinha::OperadorPorSaida { senha_inicial } => {
                let a = ligada(conn, estado, &id, ativo)?;
                if a.is_none() && ativo != Some(false) {
                    crate::registro::anotar("T023: um usuário estava com o 'ativo' ilegível; fica inativo");
                }
                let senha = senha_de_caixa(conn, estado, &id)?;
                (false, a.unwrap_or(false), senha.map_or((Some(senha_inicial), None), da_senha))
            }
            SituacaoDaLinha::SaiuDaLoja => {
                let versao = versao_que_vale(conn, &id)?;
                let em = versao.as_ref().and_then(|v| v.senha_em);
                let senha = versao.and_then(|v| v.senha);
                (false, false, (Some(senha.unwrap_or_else(|| crate::usuarios::SEM_SENHA_DEFINIDA.to_string())), em))
            }
            SituacaoDaLinha::SemConta => {
                if ativo.is_none() {
                    crate::registro::anotar("T023: um usuário estava com o 'ativo' ilegível; fica inativo");
                }
                let mut a = ativo.unwrap_or(false);
                let reunida = estado.cadastros_da_pessoa(&id).nth(1).is_some();
                if reunida
                    || !a
                        && (mantida == Some(id.as_str())
                            || voltando.contains(&id)
                            || por_falta_de_uso.get(&id) == Some(&false))
                {
                    a = ligada(conn, estado, &id, None)?.unwrap_or(false);
                }
                (false, a, senha_das_fichas(conn, estado, &id, true)?.map_or((None, None), da_senha))
            }
        };
        let a = a && (g || por_falta_de_uso.get(&id) != Some(&true));
        let s = s.filter(|s| senha.as_ref() != Some(s));
        let difere = |sql: &str, p: &[&dyn rusqlite::ToSql]| conn.query_row(sql, p, |l| l.get::<_, bool>(0));
        let ajustar_data = match instante {
            Some(em) => difere("SELECT senha_em IS NOT ?2 FROM usuario WHERE id=?1", params![id, em])?,
            None => false,
        };
        let mut taxa = taxa(conn, estado, &id)?;
        if let Some(t) = taxa {
            let sql = "SELECT comissao IS NOT ?2 OR comissao_em IS NOT ?3 FROM usuario WHERE id=?1";
            if !difere(sql, params![id, t.valor, t.em])? {
                taxa = None;
            }
        }
        if gerente != Some(g) || ativo != Some(a) || s.is_some() || ajustar_data || taxa.is_some() {
            mudar.push((id, g, a, s, instante, taxa));
        }
    }
    if mudar.is_empty() {
        return Ok(0);
    }
    sem_registrar_mantendo(conn, |c| {
        for (id, gerente, ativo, senha, instante, taxa) in &mudar {
            if let Some(t) = taxa {
                c.execute("UPDATE usuario SET comissao=?2, comissao_em=?3 WHERE id=?1", params![id, t.valor, t.em])?;
            }
            if let Some(em) = instante {
                c.execute("UPDATE usuario SET senha_em=?2 WHERE id=?1", params![id, em])?;
            }
            c.execute(
                "UPDATE usuario SET gerente = ?2, ativo = ?3, senha_hash = COALESCE(?4, senha_hash) WHERE id = ?1",
                params![id, gerente, ativo, senha],
            )?;
        }
        Ok(())
    })?;
    Ok(mudar.len())
}

/// 0.9.20: a taxa de comissão deste cadastro, se ele foi reunido a outros: a escolhida por último, entre as fichas da pessoa e
/// as junções. O que já não está à vista fica com a própria, a das vendas antigas dele. `None`: a ficha não muda.
fn taxa(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<Option<TaxaEscolhida>> {
    let da_ficha = |cadastro: &str| -> Resultado<_> { Ok(versao_que_vale(conn, cadastro)?.map(|v| v.taxa)) };
    if estado.vinculos.contains_key(id) {
        return da_ficha(id);
    }
    if estado.cadastros_da_pessoa(id).nth(1).is_none() {
        return Ok(None);
    }
    // No empate (as da dev.3 não têm data), a do cadastro à vista, que é o primeiro.
    let mut ultima = da_ficha(id)?;
    for outra in estado.cadastros_da_pessoa(id).skip(1).map(da_ficha).chain([Ok(estado.taxa_das_juncoes(id))]) {
        if let Some(outra) = outra?.filter(|o| ultima.is_none_or(|u| o.em > u.em)) {
            ultima = Some(outra);
        }
    }
    Ok(ultima)
}

/// A ficha da pessoa caixa está ligada, na versão que vale no log? Com cadastros reunidos, todos têm de estar: o que alguém
/// desligou em outro computador vale para a pessoa inteira, até um gerente a trazer de volta. `na_ficha`: o que a linha diz,
/// se ela não está no log.
fn ligada(conn: &Connection, estado: &EstadoDasContas, id: &str, na_ficha: Option<bool>) -> Resultado<Option<bool>> {
    for cadastro in estado.cadastros_da_pessoa(id) {
        let desta = match versao_que_vale(conn, cadastro)? {
            Some(v) => v.ativo,
            None if cadastro == id => na_ficha,
            None => Some(true),
        };
        if desta != Some(true) {
            return Ok(desta);
        }
    }
    Ok(Some(true))
}

/// 0.9.20: um gerente traz a pessoa de volta, ou a mantém como caixa: a ficha dela fica ligada em todos os cadastros
/// reunidos, no log. Quem chama refaz depois as colunas ([`refazer_usuarios`]).
pub(crate) fn religar(conn: &Connection, estado: &EstadoDasContas, id: &str) -> Resultado<()> {
    for cadastro in estado.cadastros_da_pessoa(id) {
        if versao_que_vale(conn, cadastro)?.is_some_and(|v| v.ativo != Some(true)) {
            crate::usuarios::religar(conn, cadastro)?;
        }
    }
    Ok(())
}

/// 017 (T003): o que a versão da linha da `usuario` que vale no log traz para quem não é mais gerente.
struct VersaoDaLinha {
    /// `None`: ausente ou ilegível.
    ativo: Option<bool>,
    taxa: TaxaEscolhida,
    senha_em: Option<i64>,
    /// Uma senha de operador: nunca o marcador nem o aviso de que falta definir (v2.1, N-2 (a)).
    senha: Option<String>,
}

/// 017 (T003; desenho v2 §1.3.3; v2.1, N-2; v2.2, A1): a versão que vale da linha `id` no log (a de maior ordem e, no
/// empate, a de maior id: a mesma da troca, dos gatilhos e da compactação). O log guarda o `ativo` e o `senha_hash` como
/// chegaram, e a tabela, enquanto a pessoa era gerente, não: por isso quem deixou de ser gerente é lido daqui. Assim o
/// resultado depende só dos registros e das alterações que o computador tem, e nunca de qual chegou primeiro.
fn versao_que_vale(conn: &Connection, id: &str) -> Resultado<Option<VersaoDaLinha>> {
    let dados: Option<Option<String>> = conn
        .query_row(
            "SELECT dados FROM alteracao WHERE tabela = 'usuario' AND chave = json_array(?1) AND compactada = 0
              ORDER BY ordem DESC, id DESC LIMIT 1",
            [id],
            |l| l.get(0),
        )
        .optional()?;
    let Some(Ok(serde_json::Value::Object(m))) = dados.flatten().map(|d| serde_json::from_str(&d)) else {
        return Ok(None);
    };
    let guardada = m.get("senha_hash").and_then(|v| v.as_str());
    let senha = guardada.filter(|s| {
        !s.is_empty() && *s != crate::usuarios::MARCADOR_DE_GERENTE && *s != crate::usuarios::SEM_SENHA_DEFINIDA
    });
    // 017 (T004; N-16): a versão com o marcador foi gravada quando a pessoa era gerente, e um gerente está sempre ativo:
    // um "desativado" nela é de um programa estragado ou forjado, e não vale depois da saída. O marcador vai ao log como
    // chegou (o `gerente`, não: cada computador o corrige pelo estado que tem), então a decisão é a mesma em todos.
    let de_gerente = guardada == Some(crate::usuarios::MARCADOR_DE_GERENTE);
    let ativo = if de_gerente { Some(true) } else { m.get("ativo").and_then(como_01) };
    let numero = |campo: &str| m.get(campo).and_then(serde_json::Value::as_i64);
    let taxa = TaxaEscolhida { em: numero("comissao_em").unwrap_or_default(), valor: numero("comissao") };
    Ok(Some(VersaoDaLinha { ativo, taxa, senha_em: numero("senha_em"), senha: senha.map(str::to_string) }))
}

/// Parecer 109, A-1 (T023): o valor de `gerente` ou `ativo` que chegou pela troca, se for canônico (verdadeiro ou
/// falso, 0 ou 1). Qualquer outro (2, "1", 1.0, "sim", 1.5, [1]) dá `None`, e quem chama o reescreve.
pub(crate) fn como_01(v: &serde_json::Value) -> Option<bool> {
    match v {
        serde_json::Value::Bool(b) => Some(*b),
        serde_json::Value::Number(n) => match n.as_i64() {
            Some(0) if !n.is_f64() => Some(false),
            Some(1) if !n.is_f64() => Some(true),
            _ => None,
        },
        _ => None,
    }
}

/// Parecer 109, A-2 (T023): o mesmo, para o que está guardado: só o inteiro 0 ou 1.
pub(crate) fn como_01_sql(v: rusqlite::types::ValueRef<'_>) -> Option<bool> {
    match v {
        rusqlite::types::ValueRef::Integer(0) => Some(false),
        rusqlite::types::ValueRef::Integer(1) => Some(true),
        _ => None,
    }
}

/// 010 (T009, P(-1); B-6 das revisões 27 e 29): o número de itens de conta desconhecida que um caixa deu (o aviso de
/// Início) sai quando esse caixa deixa de estar autorizado (todas as chaves dele retiradas): ele não faz mais viagem
/// nenhuma, e o aviso ficaria aceso sem o usuário poder resolver.
fn apagar_desconhecidos_de_retirados(conn: &Connection, reg: &RegistroPlano) -> Resultado<()> {
    let prefixo = format!("{CHAVE_DESCONHECIDOS}:");
    let chaves: Vec<String> = conn
        .prepare("SELECT chave FROM config WHERE chave LIKE ?1")?
        .query_map([format!("{prefixo}%")], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    for chave in chaves {
        let dispositivo = &chave[prefixo.len()..];
        let (autorizadas, retiradas) = reg.chaves_do_dispositivo(dispositivo);
        if autorizadas.is_empty() && !retiradas.is_empty() {
            conn.execute("DELETE FROM config WHERE chave = ?1", [&chave])?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// A restauração.
// ---------------------------------------------------------------------------

/// As linhas das 4 tabelas do registro que só crescem (`conta_evento`, `caixa_aprovacao`, `caixa_retirada`,
/// `caixa_retirada_chave`), para a restauração juntar as deste computador às da cópia (§7: o que estava retirado
/// continua retirado). A `loja_raiz` é conferida à parte (a da cópia tem de ser a deste computador).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LinhasDoRegistro {
    conta_evento: Vec<(String, String, i64, String, String, String, String)>,
    caixa_aprovacao: Vec<(String, String, String, String, String)>,
    caixa_retirada: Vec<(String, String, String)>,
    caixa_retirada_chave: Vec<(String, String)>,
    /// 010 (T020, P3; B-18): as linhas da `loja_livres` (a 0036). Com `serde(default)`, um `Pendente` gravado antes
    /// (uma restauração interrompida e retomada) continua legível.
    #[serde(default)]
    loja_livres: Vec<(String, String, i64, String)>,
}

/// As linhas do registro deste banco (vazias se ele ainda não tem as tabelas).
pub fn linhas_do_registro(conn: &Connection) -> Resultado<LinhasDoRegistro> {
    let tem: bool = conn.query_row(
        "SELECT COUNT(*) = 4 FROM sqlite_master WHERE type = 'table' AND name IN \
         ('conta_evento', 'caixa_aprovacao', 'caixa_retirada', 'caixa_retirada_chave')",
        [],
        |l| l.get(0),
    )?;
    if !tem {
        return Ok(LinhasDoRegistro::default());
    }
    let mut r = LinhasDoRegistro::default();
    let mut st = conn.prepare("SELECT resumo, conta, posicao, anterior, tipo, json, recebido_em FROM conta_evento")?;
    r.conta_evento = st
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?)))?
        .collect::<Result<_, _>>()?;
    let mut st = conn.prepare("SELECT resumo, chave, conta, tipo, json FROM caixa_aprovacao")?;
    r.caixa_aprovacao =
        st.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)))?.collect::<Result<_, _>>()?;
    let mut st = conn.prepare("SELECT resumo, conta, json FROM caixa_retirada")?;
    r.caixa_retirada = st.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?.collect::<Result<_, _>>()?;
    let mut st = conn.prepare("SELECT resumo, chave FROM caixa_retirada_chave")?;
    r.caixa_retirada_chave = st.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    // T020 (P3): a `loja_livres` é da 0036; um banco da 35 não a tem.
    let tem_livres: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'loja_livres'",
        [],
        |l| l.get(0),
    )?;
    if tem_livres {
        let mut st = conn.prepare("SELECT resumo, conta, geracao, json FROM loja_livres")?;
        r.loja_livres =
            st.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    }
    Ok(r)
}

/// Junta as linhas guardadas antes da restauração às da cópia (só acrescenta; a leitura confere tudo de novo, E12).
pub fn juntar_linhas(conn: &Connection, r: &LinhasDoRegistro) -> Resultado<()> {
    for (a, b, c, d, e, f, g) in &r.conta_evento {
        conn.execute(
            "INSERT OR IGNORE INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![a, b, c, d, e, f, g],
        )?;
    }
    for (a, b, c, d, e) in &r.caixa_aprovacao {
        conn.execute(
            "INSERT OR IGNORE INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![a, b, c, d, e],
        )?;
    }
    for (a, b, c) in &r.caixa_retirada {
        conn.execute(
            "INSERT OR IGNORE INTO caixa_retirada (resumo, conta, json) VALUES (?1, ?2, ?3)",
            params![a, b, c],
        )?;
    }
    for (a, b) in &r.caixa_retirada_chave {
        conn.execute("INSERT OR IGNORE INTO caixa_retirada_chave (resumo, chave) VALUES (?1, ?2)", params![a, b])?;
    }
    // T020 (P3; M-7): os itens `livres` deste computador também (só acrescenta); a escolha roda depois, na limpeza
    // ([`limpar_livres_apos_juncao`]).
    for (a, b, c, d) in &r.loja_livres {
        conn.execute(
            "INSERT OR IGNORE INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, ?3, ?4)",
            params![a, b, c, d],
        )?;
    }
    Ok(())
}

/// Só nos testes: a limpeza sem as linhas deste computador (como se ele não tivesse nenhum item `livres`).
#[cfg(test)]
pub fn limpar_livres(conn: &Connection) -> Resultado<()> {
    limpar_livres_apos_juncao(conn, &LinhasDoRegistro::default())
}

/// 010 (T020, P3; desenho A §10.3, M-7): na restauração, depois do [`juntar_linhas`] e na mesma transação, a
/// `loja_livres` fica só com o escolhido entre os itens que conferem contra a linha-raiz e o estado; os outros saem pela
/// exceção. `locais` são as linhas guardadas deste computador antes da restauração: entram na escolha mesmo quando uma
/// linha da cópia ocupou o resumo delas no `INSERT OR IGNORE`. Sem a linha-raiz, ou com ela ilegível, não faz nada
/// (como a B).
pub fn limpar_livres_apos_juncao(conn: &Connection, locais: &LinhasDoRegistro) -> Resultado<()> {
    if !tem_linha_raiz(conn)? {
        return Ok(());
    }
    let raiz = match raiz(conn) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(()),
        Err(e) if e_registro_ilegivel(&e) => return Ok(()),
        Err(e) => return Err(e),
    };
    let estado = contas(conn, &raiz)?;
    // INSERT OR IGNORE pode ter mantido a versão da cópia quando as colunas resumo
    // colidem. Reunir também o conteúdo original local antes de escolher uma única vez.
    let mut todos = livres_guardados(conn)?;
    todos.extend(locais.loja_livres.iter().filter_map(|(_, _, _, json)| Livres::de_json(json)));
    let escolhido = EscolhaLivres::calcular(&raiz, &estado, &todos).escolhido;
    guardar_livres_escolhido(conn, escolhido.as_ref())
}

/// 010 (T016, parecer 52, M-3): na restauração, **antes** do [`juntar_linhas`], uma linha da cópia com o mesmo resumo de
/// uma saída deste computador e outro conteúdo (uma forjada, ou uma disfarçada com outra marca e o JSON ilegível) sai
/// pela exceção, para a saída deste computador entrar no lugar. Sem isso, o `INSERT OR IGNORE` ficava com a da cópia,
/// e o PK bloqueado impedia a saída legítima de voltar até pela troca. Só as saídas deste computador (que ele guardou
/// depois de conferir) contam. Devolve quantas linhas da cópia saíram.
pub fn preferir_as_saidas_deste(conn: &Connection, r: &LinhasDoRegistro) -> Resultado<usize> {
    let mut tirar = Vec::new();
    let chaves: std::collections::BTreeMap<_, _> = r
        .conta_evento
        .iter()
        .filter(|l| l.4 == "criacao")
        .filter_map(|l| Criacao::de_json(&l.5))
        .map(|c| (c.id(), c.chave_nova))
        .collect();
    for (resumo, _, _, _, _, json, _) in &r.conta_evento {
        // Parecer 54, M-2: só a linha local que **lê** como saída, com o resumo igual ao da coluna, vence; pela marca da
        // coluna, uma local estragada tiraria a boa da cópia, e as duas sumiriam.
        let Some(local) = Evento::de_json(json).filter(|e| hex(&e.resumo()) == *resumo) else { continue };
        let retirada = matches!(local.corpo, super::contas::CorpoEvento::RetirarGerencia(_));
        if !local.corpo.saida() && !retirada {
            continue;
        }
        let da_copia: Option<String> =
            conn.query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [resumo], |l| l.get(0)).optional()?;
        if da_copia.is_some_and(|j| j != *json)
            && chaves.get(&local.conta).is_some_and(|chave| {
                super::formato::conferir(
                    super::formato::DominioBeta::ContaEvento,
                    chave,
                    &local.corpo_assinado(),
                    &local.assinatura,
                )
            })
        {
            tirar.push(resumo.clone());
        }
    }
    crate::dados::excecao::com_excecao(conn, || {
        for r in &tirar {
            conn.execute("DELETE FROM conta_evento WHERE resumo = ?1", [r])?;
        }
        Ok(())
    })?;
    Ok(tirar.len())
}

// ---------------------------------------------------------------------------
// O item `livres` (010, T020; desenho A §10.3).
// ---------------------------------------------------------------------------

/// Os itens `livres` guardados (as linhas que não se leem são ignoradas; a escolha confere tudo de novo, E12).
pub fn livres_guardados(conn: &Connection) -> Resultado<Vec<Livres>> {
    let tem: bool = conn.query_row(
        "SELECT COUNT(*) > 0 FROM sqlite_master WHERE type = 'table' AND name = 'loja_livres'",
        [],
        |l| l.get(0),
    )?;
    if !tem {
        return Ok(Vec::new());
    }
    let mut st = conn.prepare("SELECT json FROM loja_livres")?;
    let linhas: Vec<String> = st.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(linhas.iter().filter_map(|j| Livres::de_json(j)).collect())
}

/// 010 (T020, P2): o item `livres` escolhido neste computador, conferido de novo.
pub fn livres(conn: &Connection, raiz: &LinhaRaiz, estado: &EstadoDasContas) -> Resultado<Option<Livres>> {
    Ok(EscolhaLivres::calcular(raiz, estado, &livres_guardados(conn)?).escolhido)
}

/// 010 (T020, P2; M-1, M-7): aplica os itens `livres` que chegaram (`novos`) ao que está guardado, pelo `estado` já
/// calculado. A `loja_livres` fica com um item só, o escolhido (o de maior geração e, no empate, o de menor resumo,
/// entre os que conferem); as outras linhas saem pela exceção (a quarta). Os novos recusados de vez (a forma, as
/// assinaturas, outra loja, ou o que perdeu a escolha) vão à memória de recusas; os de conta desconhecida esperam (não
/// são guardados nem lembrados). Devolve quantos novos esperam (o número dos desconhecidos, B-19). Com `novos` vazio, é
/// a limpeza da restauração: escolhe só entre os guardados que conferem e tira o resto.
pub fn aplicar_livres(
    conn: &Connection,
    raiz: &LinhaRaiz,
    estado: &EstadoDasContas,
    novos: &[Livres],
) -> Resultado<usize> {
    let da = raiz.resumo();
    let novos =
        novos.iter().filter(|l| l.para_json().is_ok_and(|j| !super::recusas::recusado(&da, &j))).cloned().collect();
    aplicar_livres_com(conn, raiz, estado, novos, None)
}

/// Cada item conhecido passou pelas duas assinaturas antes da reserva. A conta e sua
/// chave ainda precisam pertencer ao estado validado da gravação.
pub(crate) struct LivresDaViagem {
    raiz: Resumo,
    itens: Vec<Livres>,
    chaves: BTreeMap<Resumo, super::Chave>,
    esperando: BTreeSet<(Resumo, Resumo)>,
}

impl LivresDaViagem {
    pub(crate) fn preparar(
        conn: &Connection,
        raiz: &LinhaRaiz,
        recebidas: &[Criacao],
        livres: Vec<Livres>,
    ) -> Resultado<Self> {
        let da = raiz.resumo();
        let mut lote = Self { raiz: da, itens: Vec::new(), chaves: BTreeMap::new(), esperando: BTreeSet::new() };
        if livres.is_empty() {
            return Ok(lote);
        }
        // O id de criação é um resumo que inclui a chave. As criações brutas são
        // pistas para a verificação, nunca prova de que a conta vale.
        let mut consulta = conn.prepare("SELECT json FROM conta_evento WHERE tipo='criacao'")?;
        let mut linhas = consulta.query([])?;
        while let Some(linha) = linhas.next()? {
            if let Some(c) = Criacao::de_json(&linha.get::<_, String>(0)?) {
                lote.chaves.insert(c.id(), c.chave_nova);
            }
        }
        for c in recebidas {
            lote.chaves.insert(c.id(), c.chave_nova);
        }
        let mut vistos = BTreeSet::new();
        let mut validos = BTreeSet::new();
        for l in livres {
            let Ok(json) = l.para_json() else { continue };
            if !vistos.insert(json.clone()) || super::recusas::recusado(&da, &json) {
                continue;
            }
            if !l.confere_a_loja(raiz) {
                super::recusas::lembrar(&da, &json);
                continue;
            }
            let Some(chave) = lote.chaves.get(&l.conta) else {
                lote.esperando.insert((l.conta, l.resumo()));
                continue;
            };
            if !l.assinatura_da_conta_confere(chave) {
                super::recusas::lembrar(&da, &json);
                continue;
            }
            if validos.insert(l.resumo()) {
                lote.itens.push(l);
            }
        }
        Ok(lote)
    }

    pub(crate) fn aplicar(self, conn: &Connection, raiz: &LinhaRaiz, estado: &EstadoDasContas) -> Resultado<usize> {
        if self.raiz != raiz.resumo() {
            return Err(Erro::validacao("A loja mudou durante a troca."));
        }
        if self.esperando.iter().any(|(conta, _)| estado.conta(conta).is_some()) {
            // Outra escrita concluiu uma criação entre a leitura e a reserva. A transação
            // será desfeita, inclusive registroVisto, para a próxima troca conferir a chave.
            return Err(Erro::validacao(
                "O registro de gerentes mudou durante a troca. A próxima troca tenta de novo.",
            ));
        }
        let esperando = self.esperando.len();
        Ok(esperando + aplicar_livres_com(conn, raiz, estado, self.itens, Some(&self.chaves))?)
    }
}

fn aplicar_livres_com(
    conn: &Connection,
    raiz: &LinhaRaiz,
    estado: &EstadoDasContas,
    novos: Vec<Livres>,
    conferidas: Option<&BTreeMap<Resumo, super::Chave>>,
) -> Resultado<usize> {
    use super::recusas;
    let da = raiz.resumo();
    let guardados = livres_guardados(conn)?;
    let g = guardados.len();
    let mut todos = guardados;
    todos.extend(novos);
    let completos = if conferidas.is_some() { g } else { todos.len() };
    let escolha = EscolhaLivres::calcular_com(raiz, estado, &todos, completos, conferidas);
    for &i in escolha.recusados.iter().filter(|&&i| i >= g) {
        if let Ok(j) = todos[i].para_json() {
            recusas::lembrar(&da, &j);
        }
    }
    guardar_livres_escolhido(conn, escolha.escolhido.as_ref())?;
    Ok(escolha.esperando.iter().filter(|&&i| i >= g).count())
}

fn guardar_livres_escolhido(conn: &Connection, escolhido: Option<&Livres>) -> Resultado<()> {
    // Parecer 58, M-1: fica só a linha que é exatamente o escolhido (o resumo **e** o JSON). A que ocupa o resumo dele
    // com outro conteúdo (uma forjada, ou estragada) também sai, **antes** de o escolhido entrar; pelo resumo só, ela
    // ficava no lugar, e o legítimo nunca entrava.
    let fica: Option<(String, String)> =
        escolhido.map(|l| Ok::<_, Erro>((hex(&l.resumo()), l.para_json()?))).transpose()?;
    let linhas: Vec<(String, String)> = conn
        .prepare("SELECT resumo, json FROM loja_livres")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let tirar: Vec<String> =
        linhas.into_iter().filter(|linha| fica.as_ref() != Some(linha)).map(|(resumo, _)| resumo).collect();
    if !tirar.is_empty() {
        crate::dados::excecao::com_excecao(conn, || {
            for r in &tirar {
                conn.execute("DELETE FROM loja_livres WHERE resumo = ?1", [r])?;
            }
            Ok(())
        })?;
    }
    if let (Some(l), Some((resumo, json))) = (escolhido, &fica) {
        conn.execute(
            "INSERT OR IGNORE INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, ?3, ?4)",
            params![resumo, hex(&l.conta), l.geracao, json],
        )?;
    }
    Ok(())
}

/// Os nomes dos dois tipos de saída na coluna `tipo` da `conta_evento`.
const TIPOS_DE_SAIDA: [&str; 2] = ["deixar_de_ser_gerente", "sair_da_loja"];

/// 010 (T016; desenho A §6.2, M-7, B-31): na restauração, depois do [`juntar_linhas`] (que só acrescenta) e na mesma
/// transação, confere tudo contra a linha-raiz guardada e deixa em cada conta só as 3 menores saídas de cada tipo
/// **que conferem**. Tira pela exceção as linhas de saída que sobram e as que não conferem (a assinatura, a conta, o
/// JSON ilegível, ou a coluna `resumo` diferente do resumo do JSON). **O alcance é só as saídas:** as outras linhas que
/// não conferem ficam, guardadas e ignoradas pelo cálculo, como na B (E12). Sem a linha-raiz, ou com ela ilegível, não
/// faz nada (a B restaura assim, M2). Devolve quantas linhas saíram.
pub fn limpar_saidas(conn: &Connection) -> Resultado<usize> {
    // Parecer 52, M-2: só a falta da linha-raiz e a linha ilegível são silenciosas; um erro do banco sobe.
    if !tem_linha_raiz(conn)? {
        return Ok(0);
    }
    // Parecer 54, B-3: a linha ilegível é silenciosa (`e_registro_ilegivel`, como a B restaura); o erro do banco sobe.
    let raiz = match raiz(conn) {
        Ok(Some(r)) => r,
        Ok(None) => return Ok(0),
        Err(e) if e_registro_ilegivel(&e) => return Ok(0),
        Err(e) => return Err(e),
    };
    let (criacoes, eventos, _) = criacoes_e_eventos(conn)?;
    let estado = EstadoDasContas::calcular(&raiz, &criacoes, &eventos);
    let valem: BTreeSet<Resumo> = estado.contas.values().flat_map(|c| c.saidas.iter().map(|s| s.2)).collect();
    let linhas: Vec<(String, String, String)> = conn
        .prepare("SELECT resumo, tipo, json FROM conta_evento WHERE tipo <> 'criacao'")?
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    let mut tirar = Vec::new();
    for (resumo, tipo, json) in linhas {
        let pela_coluna = TIPOS_DE_SAIDA.contains(&tipo.as_str());
        let fica = match Evento::de_json(&json) {
            // O JSON ilegível sai só se a coluna diz que é saída.
            None => !pela_coluna,
            Some(e) => {
                let certo = hex(&e.resumo()) == resumo;
                if e.corpo.saida() {
                    // A saída fica se a coluna `resumo` é a dela e ela está entre as escolhidas.
                    certo && valem.contains(&e.resumo())
                } else {
                    // Parecer 52, M-1: um evento que não é saída fica (fora do alcance; E12), mesmo com a coluna `tipo`
                    // trocada, desde que a coluna `resumo` seja a dele. Com o resumo trocado e a marca de saída, sai.
                    certo || !pela_coluna
                }
            }
        };
        if !fica {
            tirar.push(resumo);
        }
    }
    crate::dados::excecao::com_excecao(conn, || {
        for r in &tirar {
            conn.execute("DELETE FROM conta_evento WHERE resumo = ?1", [r])?;
        }
        Ok(())
    })?;
    Ok(tirar.len())
}

#[cfg(test)]
mod testes {
    use super::super::contas::{CorpoEvento, Criador, VAGAS_PADRAO};
    use super::super::formato::NENHUM;
    use super::super::loja::{self, publica_de, Cadeados, Finalidade, Pacote};
    use super::*;
    use crate::banco::Banco;
    use crate::dados::excecao::{com_excecao, excecao_ligada};
    use crate::erro::Resultado;

    const LOJA: &str = loja::testes::LOJA;
    const DATA: &str = loja::testes::DATA;
    const ANA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000001";
    const BIA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000002";

    /// 010 (T018, parecer 77, B-11): quando o uso falha, a marca `aplicando` volta ao valor de antes (aqui, 0), e o
    /// erro chega a quem chamou.
    #[test]
    fn t018_a_marca_volta_tambem_no_erro() {
        let b = Banco::em_memoria().unwrap();
        let aplicando = |c: &Connection| -> i64 {
            c.query_row("SELECT aplicando FROM sync_estado WHERE id = 1", [], |l| l.get(0)).unwrap()
        };
        assert_eq!(aplicando(&b.conn), 0);
        let r: Resultado<()> = sem_registrar_mantendo(&b.conn, |_| Err(Erro::Interno("falhou de propósito".into())));
        assert!(r.is_err(), "o erro chega a quem chamou");
        assert_eq!(aplicando(&b.conn), 0, "a marca voltou");
    }

    fn cadeados(p: &Pacote) -> Cadeados {
        let chave = publica_de(&p.par_conta().unwrap());
        Cadeados::novo(vec![(Finalidade::Senha, loja::fechar(p, "s", Finalidade::Senha, LOJA, &chave).unwrap())])
            .unwrap()
    }

    /// A Ana (a primeira) e a Bia (criada pela Ana), com a linha-raiz.
    fn loja_com_duas() -> (LinhaRaiz, Vec<Criacao>, Vec<Evento>) {
        let pa = Pacote::novo().unwrap();
        let ca = cadeados(&pa);
        let ia = Criacao::assinar(
            &pa.par_loja().unwrap(),
            &pa.par_conta().unwrap(),
            None,
            LOJA,
            ANA,
            0,
            false,
            NENHUM,
            ca.resumo(),
            DATA,
        );
        let id_ana = ia.id();
        let raiz = LinhaRaiz::assinar(&pa.par_loja().unwrap(), LOJA, id_ana, pa.publica_copias(), DATA);
        let ea = Evento::assinar(&pa.par_conta().unwrap(), id_ana, (0, id_ana), CorpoEvento::Cadeados(ca), DATA);
        let pb = pa.para_conta_nova().unwrap();
        let cb = cadeados(&pb);
        let par_ana = pa.par_conta().unwrap();
        let criador = Criador { par: &par_ana, conta: id_ana, ponta: (1, ea.resumo()) };
        let ib = Criacao::assinar(
            &pb.par_loja().unwrap(),
            &pb.par_conta().unwrap(),
            Some(&criador),
            LOJA,
            BIA,
            VAGAS_PADRAO,
            false,
            NENHUM,
            cb.resumo(),
            DATA,
        );
        let id_bia = ib.id();
        let eb = Evento::assinar(&pb.par_conta().unwrap(), id_bia, (0, id_bia), CorpoEvento::Cadeados(cb), DATA);
        (raiz, vec![ia, ib], vec![ea, eb])
    }

    /// 010 (T008, P1): o resumo do registro é o mesmo para o mesmo conteúdo (em qualquer ordem de gravação), muda a
    /// cada item guardado e não confunde um tipo com outro; sem as tabelas, é o do vazio.
    #[test]
    fn t008_o_resumo_do_registro() {
        let (raiz, cs, es) = loja_com_duas();
        let a = Banco::em_memoria().unwrap();
        let b = Banco::em_memoria().unwrap();
        let vazio = resumo_do_registro(&a.conn).unwrap();
        assert_eq!(resumo_do_registro(&b.conn).unwrap(), vazio);
        fixar_raiz(&a.conn, &raiz).unwrap();
        fixar_raiz(&b.conn, &raiz).unwrap();
        // Em A, na ordem; em B, ao contrário.
        let mut vistos = vec![vazio];
        for c in &cs {
            guardar_criacao(&a.conn, c).unwrap();
            let r = resumo_do_registro(&a.conn).unwrap();
            assert!(!vistos.contains(&r), "cada item guardado muda o resumo");
            vistos.push(r);
        }
        for e in &es {
            guardar_evento(&a.conn, e).unwrap();
            let r = resumo_do_registro(&a.conn).unwrap();
            assert!(!vistos.contains(&r));
            vistos.push(r);
        }
        for e in es.iter().rev() {
            guardar_evento(&b.conn, e).unwrap();
        }
        for c in cs.iter().rev() {
            guardar_criacao(&b.conn, c).unwrap();
        }
        assert_eq!(resumo_do_registro(&a.conn).unwrap(), resumo_do_registro(&b.conn).unwrap(), "a ordem não importa");
        // O mesmo resumo de texto noutra tabela é outro registro (o prefixo do tipo).
        let x = Banco::em_memoria().unwrap();
        let y = Banco::em_memoria().unwrap();
        x.conn
            .execute(
                "INSERT INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES ('aa', 'k', 'c', 'loja', '{}')",
                [],
            )
            .unwrap();
        y.conn.execute("INSERT INTO caixa_retirada (resumo, conta, json) VALUES ('aa', 'c', '{}')", []).unwrap();
        assert_ne!(resumo_do_registro(&x.conn).unwrap(), resumo_do_registro(&y.conn).unwrap());
    }

    /// F11: as 5 tabelas só aceitam acréscimos; dentro da exceção do núcleo, a mudança passa; uma conexão sem a função
    /// (um programa de fora) falha de forma visível.
    #[test]
    fn as_cinco_tabelas_so_aceitam_acrescimos() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        c.execute_batch(
            "INSERT INTO loja_raiz (id, json, recebido_em) VALUES (1, '{}', 'x');
             INSERT INTO conta_evento VALUES ('r', 'c', 0, 'a', 'criacao', '{}', 'x');
             INSERT INTO caixa_aprovacao VALUES ('r', 'k', 'c', 'loja', '{}');
             INSERT INTO caixa_retirada VALUES ('r', 'c', '{}');
             INSERT INTO caixa_retirada_chave VALUES ('r', 'k');
             INSERT INTO loja_livres VALUES ('r', 'c', 1, '{}');",
        )
        .unwrap();
        for t in TABELAS_SO_ACRESCIMO {
            let coluna = if t == "caixa_retirada_chave" { "chave" } else { "json" };
            let mudar = format!("UPDATE \"{t}\" SET {coluna} = {coluna}");
            let apagar = format!("DELETE FROM \"{t}\"");
            for sql in [&mudar, &apagar] {
                let e = c.execute(sql, []).unwrap_err().to_string();
                assert!(e.contains(TEXTO_SO_ACRESCIMO), "{t}: {e}");
            }
            com_excecao(c, || Ok(c.execute(&mudar, [])?)).unwrap();
            assert!(!excecao_ligada(), "a marca desliga ao sair");
        }
        // Dentro da exceção, o DELETE passa; fora, de novo barrado.
        com_excecao(c, || Ok(c.execute("DELETE FROM caixa_retirada_chave", [])?)).unwrap();
        assert!(c.execute("DELETE FROM caixa_retirada", []).is_err());
        // A marca volta ao desligado mesmo num erro dentro da exceção.
        let r: Resultado<()> = com_excecao(c, || Err(Erro::validacao("x")));
        assert!(r.is_err() && !excecao_ligada());
        // Uma conexão de fora (sem a função do programa): a mudança falha, e não passa em silêncio.
        let caminho = std::env::temp_dir().join(format!("rustinho-guardado-{}.db", tempo::novo_id()));
        {
            let p = Banco::abrir(&caminho).unwrap();
            p.conn.execute("INSERT INTO caixa_retirada VALUES ('r', 'c', '{}')", []).unwrap();
        }
        let fora = Connection::open(&caminho).unwrap();
        let e = fora.execute("DELETE FROM caixa_retirada", []).unwrap_err().to_string();
        assert!(e.contains("rustinho_excecao_do_registro"), "{e}");
        assert_eq!(fora.query_row("SELECT COUNT(*) FROM caixa_retirada", [], |l| l.get::<_, i64>(0)).unwrap(), 1);
        drop(fora);
        for suf in ["", "-wal", "-shm", ".codigos"] {
            let _ = std::fs::remove_file(format!("{}{suf}", caminho.display()));
        }
    }

    /// B6 da revisão intermediária: a marca é da conexão. Dentro da exceção de uma conexão, outra conexão na mesma linha
    /// de execução continua barrada; e a marca volta a desligar mesmo num pânico dentro da exceção.
    #[test]
    fn a_marca_e_da_conexao_e_volta_no_panico() {
        let caminho = std::env::temp_dir().join(format!("rustinho-marca-{}.db", tempo::novo_id()));
        let a = Banco::abrir(&caminho).unwrap();
        let b = Banco::abrir(&caminho).unwrap();
        a.conn.execute("INSERT INTO caixa_retirada VALUES ('r', 'c', '{}')", []).unwrap();
        let r = com_excecao(&a.conn, || Ok(b.conn.execute("DELETE FROM caixa_retirada", [])?));
        assert!(r.unwrap_err().to_string().contains(TEXTO_SO_ACRESCIMO), "a outra conexão continua barrada");
        let volta = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _: Resultado<()> = com_excecao(&a.conn, || panic!("de propósito"));
        }));
        assert!(volta.is_err());
        assert!(!excecao_ligada(), "a marca desligou no pânico");
        assert!(a.conn.execute("DELETE FROM caixa_retirada", []).is_err(), "e a própria conexão volta a ser barrada");
        com_excecao(&a.conn, || Ok(a.conn.execute("DELETE FROM caixa_retirada", [])?)).unwrap();
        drop((a, b));
        for suf in ["", "-wal", "-shm", ".codigos"] {
            let _ = std::fs::remove_file(format!("{}{suf}", caminho.display()));
        }
    }

    /// B7 da revisão intermediária: o `INSERT OR REPLACE` não troca nada fora da exceção (nem pela chave primária, nem
    /// pelo par `chave`, `conta` da aprovação); dentro dela, troca.
    #[test]
    fn o_replace_nao_troca_nada() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        c.execute_batch(
            "INSERT INTO conta_evento VALUES ('r', 'c', 0, 'a', 'criacao', 'original', 'x');
             INSERT INTO caixa_aprovacao VALUES ('a1', 'k', 'c', 'loja', 'original');
             INSERT INTO loja_raiz VALUES (1, 'original', 'x');
             INSERT INTO loja_livres VALUES ('l', 'c', 1, 'original');",
        )
        .unwrap();
        c.execute_batch(
            "INSERT OR REPLACE INTO conta_evento VALUES ('r', 'c', 0, 'a', 'criacao', 'trocado', 'x');
             INSERT OR REPLACE INTO caixa_aprovacao VALUES ('a2', 'k', 'c', 'loja', 'trocado');
             INSERT OR REPLACE INTO loja_raiz VALUES (1, 'trocado', 'x');
             INSERT OR REPLACE INTO loja_livres VALUES ('l', 'c', 2, 'trocado');",
        )
        .unwrap();
        let um = |sql: &str| c.query_row(sql, [], |l| l.get::<_, String>(0)).unwrap();
        // Parecer 58, B-5: a `loja_livres` (a 0036) também.
        assert_eq!(um("SELECT json FROM loja_livres"), "original");
        assert_eq!(um("SELECT json FROM conta_evento"), "original");
        assert_eq!(um("SELECT group_concat(resumo || json) FROM caixa_aprovacao"), "a1original");
        assert_eq!(um("SELECT json FROM loja_raiz"), "original");
        com_excecao(c, || Ok(c.execute("INSERT OR REPLACE INTO loja_raiz VALUES (1, 'trocado', 'x')", [])?)).unwrap();
        assert_eq!(um("SELECT json FROM loja_raiz"), "trocado", "dentro da exceção, troca");
    }

    /// B10 da revisão intermediária: uma linha-raiz válida, da mesma chave da loja e com outro conteúdo (outra conta
    /// primeira), é descartada, e a fixada continua.
    #[test]
    fn a_linha_raiz_da_mesma_chave_com_outro_conteudo_e_descartada() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let p = Pacote::novo().unwrap();
        let primeira = LinhaRaiz::assinar(&p.par_loja().unwrap(), LOJA, [5; 32], p.publica_copias(), DATA);
        let outra = LinhaRaiz::assinar(&p.par_loja().unwrap(), LOJA, [6; 32], p.publica_copias(), DATA);
        assert!(primeira.valida() && outra.valida());
        assert_eq!(fixar_raiz(c, &primeira).unwrap(), Fixacao::Fixada);
        assert_eq!(fixar_raiz(c, &outra).unwrap(), Fixacao::Descartada);
        assert_eq!(super::raiz(c).unwrap().as_ref(), Some(&primeira));
    }

    /// B-1 da revisão curta: duas conexões no mesmo banco. A primeira fixa; a segunda, com outra loja, recebe "outra
    /// loja"; com a mesma, "já era" (e não "fixada"); o que vale é sempre o que ficou guardado.
    #[test]
    fn fixar_a_linha_raiz_por_duas_conexoes() {
        let caminho = std::env::temp_dir().join(format!("rustinho-fixar-{}.db", tempo::novo_id()));
        let a = Banco::abrir(&caminho).unwrap();
        let b = Banco::abrir(&caminho).unwrap();
        let (raiz, _, _) = loja_com_duas();
        let (outra, _, _) = loja_com_duas();
        assert_eq!(fixar_raiz(&a.conn, &raiz).unwrap(), Fixacao::Fixada);
        assert_eq!(fixar_raiz(&b.conn, &outra).unwrap(), Fixacao::OutraLoja);
        assert_eq!(fixar_raiz(&b.conn, &raiz).unwrap(), Fixacao::JaEra);
        assert_eq!(super::raiz(&b.conn).unwrap().as_ref(), Some(&raiz));
        drop((a, b));
        for suf in ["", "-wal", "-shm", ".codigos"] {
            let _ = std::fs::remove_file(format!("{}{suf}", caminho.display()));
        }
    }

    /// §3.1: a primeira linha-raiz fica; a mesma de novo não muda nada; a de mesma chave e outro conteúdo é
    /// descartada; outra chave é outra loja; a que não confere é recusada.
    #[test]
    fn a_linha_raiz_fixada() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let (raiz, _, _) = loja_com_duas();
        assert_eq!(super::raiz(c).unwrap(), None);
        assert_eq!(fixar_raiz(c, &raiz).unwrap(), Fixacao::Fixada);
        assert_eq!(fixar_raiz(c, &raiz).unwrap(), Fixacao::JaEra);
        assert_eq!(super::raiz(c).unwrap().as_ref(), Some(&raiz));
        let (outra, _, _) = loja_com_duas();
        assert_eq!(fixar_raiz(c, &outra).unwrap(), Fixacao::OutraLoja);
        let mut estragada = raiz.clone();
        estragada.criada_em = "2099-01-01T00:00:00Z".into();
        assert!(fixar_raiz(c, &estragada).is_err(), "não confere: recusada");
        assert_eq!(super::raiz(c).unwrap().as_ref(), Some(&raiz), "nada mudou");
    }

    /// Um banco sem a tabela `loja_raiz` (uma estrutura antiga aberta sem migrar, como no modo seguro) não tem
    /// linha-raiz: a leitura responde "nenhuma", e não um erro (o `loja::id` de um banco assim continua funcionando).
    #[test]
    fn sem_a_tabela_nao_ha_linha_raiz() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE config (chave TEXT PRIMARY KEY, valor TEXT)").unwrap();
        assert_eq!(super::raiz(&c).unwrap(), None);
        assert_eq!(crate::loja::id(&c).unwrap(), "");
    }

    /// §7: as linhas do registro guardadas antes voltam por cima das da cópia (só acrescenta): o que só este computador
    /// tinha continua, e o que a cópia tinha também.
    #[test]
    fn as_linhas_do_registro_voltam_por_cima() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        c.execute_batch(
            "INSERT INTO conta_evento VALUES ('r1', 'c', 0, 'a', 'criacao', '{}', 'x');
             INSERT INTO caixa_aprovacao VALUES ('a1', 'k1', 'c', 'loja', '{}');
             INSERT INTO caixa_retirada VALUES ('x1', 'c', '{}');
             INSERT INTO caixa_retirada_chave VALUES ('x1', 'k1');",
        )
        .unwrap();
        let antes = linhas_do_registro(c).unwrap();
        // B-5 da revisão curta: uma retirada com duas chaves (o mesmo resumo) volta inteira.
        let mut antes = antes;
        antes.caixa_retirada_chave.push(("x1".into(), "k2".into()));
        // A cópia: só a r2 (sem a retirada de depois).
        com_excecao(c, || {
            c.execute_batch(
                "DELETE FROM conta_evento; DELETE FROM caixa_aprovacao; DELETE FROM caixa_retirada;
                 DELETE FROM caixa_retirada_chave;
                 INSERT INTO conta_evento VALUES ('r2', 'c', 1, 'r1', 'cadeados', '{}', 'x');",
            )?;
            Ok(())
        })
        .unwrap();
        juntar_linhas(c, &antes).unwrap();
        juntar_linhas(c, &antes).unwrap();
        let n = |sql: &str| c.query_row(sql, [], |l| l.get::<_, i64>(0)).unwrap();
        assert_eq!(n("SELECT COUNT(*) FROM conta_evento"), 2);
        assert_eq!(n("SELECT COUNT(*) FROM caixa_retirada_chave WHERE chave = 'k1'"), 1, "a retirada continua");
        assert_eq!(n("SELECT COUNT(*) FROM caixa_aprovacao WHERE resumo = 'a1'"), 1, "a aprovação continua");
        assert_eq!(n("SELECT COUNT(*) FROM caixa_retirada_chave WHERE resumo = 'x1'"), 2, "as duas chaves da retirada");
        let vazio = Connection::open_in_memory().unwrap();
        assert_eq!(linhas_do_registro(&vazio).unwrap(), LinhasDoRegistro::default());
    }

    /// E12: a linha-raiz mexida por fora (a assinatura não confere mais) não vale: a leitura é um erro, e não "sem
    /// loja".
    #[test]
    fn a_linha_raiz_mexida_por_fora_nao_vale() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let (raiz, _, _) = loja_com_duas();
        fixar_raiz(c, &raiz).unwrap();
        let mut mexida = raiz.clone();
        mexida.publica_copias = [9; 32];
        let json = serde_json::to_string(&mexida).unwrap();
        com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET json = ?1", [json])?)).unwrap();
        assert!(super::raiz(c).is_err());
    }

    /// E14 e F9: a primeira criação fica com `conta` = ela mesma e `posicao` = 0; a da Bia, com `conta` = a Ana e a
    /// posição dela na corrente da Ana. O estado lido do banco é o calculado. E12: uma linha mexida por fora é
    /// descartada na leitura.
    #[test]
    fn as_contas_guardadas_e_lidas_de_novo() {
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let (raiz, criacoes, eventos) = loja_com_duas();
        fixar_raiz(c, &raiz).unwrap();
        for x in &criacoes {
            assert!(guardar_criacao(c, x).unwrap());
            assert!(!guardar_criacao(c, x).unwrap(), "a mesma de novo não entra");
        }
        for e in &eventos {
            assert!(guardar_evento(c, e).unwrap());
        }
        let linha = |resumo: &[u8; 32]| -> (String, i64) {
            c.query_row("SELECT conta, posicao FROM conta_evento WHERE resumo = ?1", [hex(resumo)], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap()
        };
        let (ana, bia) = (criacoes[0].id(), criacoes[1].id());
        assert_eq!(linha(&ana), (hex(&ana), 0));
        assert_eq!(linha(&bia), (hex(&ana), 2));
        let estado = contas(c, &raiz).unwrap();
        assert_eq!(estado, EstadoDasContas::calcular(&raiz, &criacoes, &eventos));
        assert_eq!(estado.contas.len(), 2);
        // A criação da Bia mexida por fora (o usuário trocado, sem assinar de novo): descartada na leitura.
        let mut mexida = criacoes[1].clone();
        mexida.usuario_id = ANA.into();
        let json = serde_json::to_string(&mexida).unwrap();
        com_excecao(c, || {
            Ok(c.execute("UPDATE conta_evento SET json = ?1 WHERE resumo = ?2", params![json, hex(&bia)])?)
        })
        .unwrap();
        let estado = contas(c, &raiz).unwrap();
        assert_eq!(estado.contas.len(), 1, "a Bia não vale mais");
        assert!(estado.descartados >= 1);
        // Um JSON estragado também.
        com_excecao(c, || Ok(c.execute("UPDATE conta_evento SET json = 'x' WHERE resumo = ?1", [hex(&bia)])?)).unwrap();
        assert!(contas(c, &raiz).unwrap().descartados >= 1);
    }

    // ----- T016: as saídas no banco (desenho A §6) -----

    /// A Ana sozinha (a criação e os cadeados), com o pacote dela.
    struct LojaDaAna {
        raiz: LinhaRaiz,
        criacao: Criacao,
        cadeados: Evento,
        pacote: Pacote,
    }

    fn loja_da_ana() -> LojaDaAna {
        let pacote = Pacote::novo().unwrap();
        let ca = cadeados(&pacote);
        let criacao = Criacao::assinar(
            &pacote.par_loja().unwrap(),
            &pacote.par_conta().unwrap(),
            None,
            LOJA,
            ANA,
            0,
            false,
            NENHUM,
            ca.resumo(),
            DATA,
        );
        let id = criacao.id();
        let raiz = LinhaRaiz::assinar(&pacote.par_loja().unwrap(), LOJA, id, pacote.publica_copias(), DATA);
        let cadeados = Evento::assinar(&pacote.par_conta().unwrap(), id, (0, id), CorpoEvento::Cadeados(ca), DATA);
        LojaDaAna { raiz, criacao, cadeados, pacote }
    }

    impl LojaDaAna {
        /// Um computador da loja (num banco novo), com a Ana gravada.
        fn computador(&self) -> Banco {
            let b = Banco::em_memoria().unwrap();
            fixar_raiz(&b.conn, &self.raiz).unwrap();
            let (c, e) = (std::slice::from_ref(&self.criacao), std::slice::from_ref(&self.cadeados));
            aplicar(&b.conn, &self.raiz, c, e, &[], &[]).unwrap();
            b
        }

        /// Uma "sair da loja" da Ana na `posicao`, com o anterior `[n; 32]` (que nunca chegou).
        fn sair(&self, posicao: u32, n: u8) -> Evento {
            Evento::assinar(
                &self.pacote.par_conta().unwrap(),
                self.criacao.id(),
                (posicao - 1, [n; 32]),
                CorpoEvento::SairDaLoja(super::super::contas::SairDaLoja { outras: vec![], vistas: vec![[n; 16]] }),
                DATA,
            )
        }
    }

    /// Como a viagem: a conferência sem gravar (a fase 1) e a gravação (a fase 2).
    fn chegar(c: &Connection, raiz: &LinhaRaiz, es: &[Evento]) {
        let ((cs, es, a, x), herdadas) = sem_os_recusados_e_herdadas(c, raiz, &[], es, &[], &[]).unwrap();
        aplicar_com_relato_herdando(c, raiz, &cs, &es, &a, &x, &herdadas).unwrap();
    }

    /// Os resumos das linhas de saída guardadas, em ordem.
    fn saidas_guardadas(c: &Connection) -> Vec<String> {
        let mut st = c
            .prepare("SELECT resumo FROM conta_evento WHERE tipo IN ('sair_da_loja', 'deixar_de_ser_gerente') ORDER BY resumo")
            .unwrap();
        st.query_map([], |l| l.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
    }

    /// 010 (T016; §6.5, itens 1 e 2, e o B-3 do parecer 44): pela gravação, uma saída por passada, em ordens opostas,
    /// o banco acaba com as mesmas 3 menores (a saída vale sem o anterior); a guardada empurrada sai pela exceção, e a
    /// nova que sobra vai à memória de recusas.
    #[test]
    fn t016_a_gravacao_guarda_as_tres_menores() {
        let l = loja_da_ana();
        let cinco: Vec<Evento> = (0..5u8).map(|i| l.sair(2 + u32::from(i), 60 + i)).collect();
        let mut esperado: Vec<String> = cinco[..3].iter().map(|e| hex(&e.resumo())).collect();
        esperado.sort_unstable();
        // Da menor para a maior: a 4ª e a 5ª chegam com 3 menores guardadas, e são recusadas de vez.
        let crescente = l.computador();
        for e in &cinco {
            chegar(&crescente.conn, &l.raiz, std::slice::from_ref(e));
        }
        assert_eq!(saidas_guardadas(&crescente.conn), esperado);
        for e in &cinco[3..] {
            assert!(super::super::recusas::recusado(&l.raiz.resumo(), &e.para_json().unwrap()), "vai à memória");
        }
        // Da maior para a menor: cada uma empurra a maior guardada, que sai do banco (e não vai à memória).
        let l2 = loja_da_ana();
        let cinco2: Vec<Evento> = (0..5u8).map(|i| l2.sair(2 + u32::from(i), 60 + i)).collect();
        let mut esperado2: Vec<String> = cinco2[..3].iter().map(|e| hex(&e.resumo())).collect();
        esperado2.sort_unstable();
        let decrescente = l2.computador();
        for e in cinco2.iter().rev() {
            chegar(&decrescente.conn, &l2.raiz, std::slice::from_ref(e));
        }
        assert_eq!(saidas_guardadas(&decrescente.conn), esperado2);
        for e in &cinco2[3..] {
            assert!(!super::super::recusas::recusado(&l2.raiz.resumo(), &e.para_json().unwrap()));
        }
        // E o estado lido do banco é o mesmo de quem recebeu tudo de uma vez.
        let junto = l2.computador();
        chegar(&junto.conn, &l2.raiz, &cinco2);
        assert_eq!(saidas_guardadas(&junto.conn), esperado2);
        assert_eq!(contas(&junto.conn, &l2.raiz).unwrap(), contas(&decrescente.conn, &l2.raiz).unwrap());
    }

    /// 010 (T016; §6.5, item 6): a saída de uma conta que este computador não conhece não é guardada.
    #[test]
    fn t016_a_saida_de_conta_desconhecida_nao_e_guardada() {
        let l = loja_da_ana();
        let c = l.computador();
        let estranha = Evento::assinar(
            &Pacote::novo().unwrap().par_conta().unwrap(),
            [0x77; 32],
            (1, [0x77; 32]),
            CorpoEvento::SairDaLoja(super::super::contas::SairDaLoja { outras: vec![], vistas: vec![] }),
            DATA,
        );
        chegar(&c.conn, &l.raiz, std::slice::from_ref(&estranha));
        assert!(saidas_guardadas(&c.conn).is_empty());
    }

    /// 010 (T016; §6.5, item 9, B-7): a cópia tem 3 saídas e este computador tem outras 2, menores. Entre o
    /// `juntar_linhas` e a limpeza há 5 linhas, e a leitura não quebra (escolhe as 3); depois da limpeza ficam as 3
    /// menores, iguais às de um computador que recebeu tudo pela troca.
    #[test]
    fn t016_juntar_linhas_com_mais_de_3_saidas() {
        let l = loja_da_ana();
        let (de_ca, da_copia) = ([l.sair(2, 1), l.sair(3, 2)], [l.sair(5, 3), l.sair(6, 4), l.sair(7, 5)]);
        let este = l.computador();
        chegar(&este.conn, &l.raiz, &de_ca);
        let copia = l.computador();
        chegar(&copia.conn, &l.raiz, &da_copia);
        // A restauração: o banco da cópia entra, e as linhas deste computador são juntadas.
        let antes = linhas_do_registro(&este.conn).unwrap();
        juntar_linhas(&copia.conn, &antes).unwrap();
        assert_eq!(saidas_guardadas(&copia.conn).len(), 5, "entre o juntar e a limpeza");
        let lido = contas(&copia.conn, &l.raiz).unwrap();
        let ps: Vec<u32> = lido.conta(&l.criacao.id()).unwrap().saidas.iter().map(|s| s.1).collect();
        assert_eq!(ps, vec![2, 3, 5], "a leitura escolhe as 3");
        assert_eq!(limpar_saidas(&copia.conn).unwrap(), 2);
        let pela_troca = l.computador();
        let mut todas = de_ca.to_vec();
        todas.extend(da_copia);
        chegar(&pela_troca.conn, &l.raiz, &todas);
        assert_eq!(saidas_guardadas(&copia.conn), saidas_guardadas(&pela_troca.conn));
        assert_eq!(limpar_saidas(&copia.conn).unwrap(), 0, "a segunda limpeza não tira nada");
    }

    /// 010 (T016; §6.5, item 9b, M-7): a cópia traz duas `sair_da_loja` de posição menor com a assinatura inválida, e
    /// um `cadeados` forjado. Depois da restauração, as 3 legítimas deste computador continuam, as saídas forjadas
    /// saem, e o `cadeados` forjado fica (o alcance da exceção é só as saídas, E12).
    #[test]
    fn t016_a_copia_com_saidas_forjadas_nao_tira_as_legitimas() {
        let l = loja_da_ana();
        let legitimas = [l.sair(5, 1), l.sair(6, 2), l.sair(7, 3)];
        let este = l.computador();
        chegar(&este.conn, &l.raiz, &legitimas);
        let copia = l.computador();
        let outra = Pacote::novo().unwrap().par_conta().unwrap();
        let forjar = |posicao: u32, n: u8| {
            Evento::assinar(
                &outra,
                l.criacao.id(),
                (posicao - 1, [n; 32]),
                CorpoEvento::SairDaLoja(super::super::contas::SairDaLoja { outras: vec![], vistas: vec![] }),
                DATA,
            )
        };
        let forjadas = [forjar(1, 7), forjar(2, 8)];
        for f in &forjadas {
            assert!(guardar_evento(&copia.conn, f).unwrap(), "gravada por fora, sem conferir");
        }
        let cadeados_forjado = Evento::assinar(
            &outra,
            l.criacao.id(),
            (1, l.cadeados.resumo()),
            CorpoEvento::Cadeados(cadeados(&l.pacote)),
            DATA,
        );
        assert!(guardar_evento(&copia.conn, &cadeados_forjado).unwrap());
        // Parecer 52, M-1: uma linha marcada como saída na coluna `tipo`, com o JSON de outro tipo (aqui, um `cadeados`
        // forjado) e a coluna `resumo` certa, fica: fora do alcance, guardada e ignorada pelo cálculo (E12).
        let disfarcada =
            Evento::assinar(&outra, l.criacao.id(), (1, [0x42; 32]), CorpoEvento::Cadeados(cadeados(&l.pacote)), DATA);
        copia
            .conn
            .execute(
                "INSERT INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
                 VALUES (?1, ?2, 2, ?3, 'sair_da_loja', ?4, ?5)",
                params![
                    hex(&disfarcada.resumo()),
                    hex(&l.criacao.id()),
                    hex(&[0x42; 32]),
                    disfarcada.para_json().unwrap(),
                    DATA
                ],
            )
            .unwrap();
        juntar_linhas(&copia.conn, &linhas_do_registro(&este.conn).unwrap()).unwrap();
        assert_eq!(limpar_saidas(&copia.conn).unwrap(), 2, "as duas forjadas");
        let marcada = hex(&disfarcada.resumo());
        assert!(existe(&copia.conn, &marcada), "a marcada com o JSON de outro tipo fica (E12)");
        let mut esperado: Vec<String> = legitimas.iter().map(|e| hex(&e.resumo())).collect();
        esperado.sort_unstable();
        let saidas: Vec<String> = saidas_guardadas(&copia.conn).into_iter().filter(|r| *r != marcada).collect();
        assert_eq!(saidas, esperado, "as legítimas ficam");
        let fica: i64 = copia
            .conn
            .query_row("SELECT COUNT(*) FROM conta_evento WHERE resumo = ?1", [hex(&cadeados_forjado.resumo())], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(fica, 1, "o cadeados forjado fica (guardado e ignorado)");
    }

    /// 010 (T016; §6.5, item 10, B-7): fora da exceção, o `DELETE` na `conta_evento` e na `loja_raiz` falha; dentro
    /// dela (a limpeza), só a saída que sobra sai.
    #[test]
    fn t016_o_apagar_de_conta_evento_e_loja_raiz_e_barrado() {
        let l = loja_da_ana();
        let c = l.computador();
        let s = l.sair(2, 1);
        chegar(&c.conn, &l.raiz, std::slice::from_ref(&s));
        for sql in ["DELETE FROM conta_evento WHERE resumo = ?1", "DELETE FROM loja_raiz WHERE ?1 IS NOT NULL"] {
            let e = c.conn.execute(sql, [hex(&s.resumo())]);
            assert!(e.is_err(), "barrado: {sql}");
        }
        assert_eq!(saidas_guardadas(&c.conn).len(), 1);
        assert!(raiz(&c.conn).unwrap().is_some());
    }

    /// Uma linha crua na `conta_evento` (sem conferir), para os testes da limpeza.
    fn inserir(c: &Connection, resumo: &str, conta: &Resumo, tipo: &str, json: &str) {
        c.execute(
            "INSERT INTO conta_evento (resumo, conta, posicao, anterior, tipo, json, recebido_em)
             VALUES (?1, ?2, 9, ?3, ?4, ?5, ?6)",
            params![resumo, hex(conta), hex(&[0; 32]), tipo, json, DATA],
        )
        .unwrap();
    }

    fn existe(c: &Connection, resumo: &str) -> bool {
        c.query_row("SELECT COUNT(*) FROM conta_evento WHERE resumo = ?1", [resumo], |r| r.get::<_, i64>(0)).unwrap()
            == 1
    }

    /// 010 (T016, parecer 52, M-2): sem a linha-raiz, a limpeza não faz nada, nem com saídas guardadas (como a B, que
    /// restaura assim).
    #[test]
    fn t016_sem_a_linha_raiz_a_limpeza_nao_faz_nada() {
        let l = loja_da_ana();
        let b = Banco::em_memoria().unwrap();
        let s = l.sair(2, 1);
        inserir(&b.conn, &hex(&s.resumo()), &l.criacao.id(), "sair_da_loja", &s.para_json().unwrap());
        inserir(&b.conn, &hex(&[5; 32]), &l.criacao.id(), "sair_da_loja", "x");
        assert_eq!(limpar_saidas(&b.conn).unwrap(), 0);
        assert!(existe(&b.conn, &hex(&s.resumo())) && existe(&b.conn, &hex(&[5; 32])), "nada saiu");
    }

    /// 010 (T016, parecer 52, M-1 e M-2): o alcance da limpeza.
    /// - (M-1) o `cadeados` legítimo com a coluna `tipo` trocada para saída fica (o cálculo usa o JSON; E12);
    /// - (M-2) a saída legítima numa linha com a coluna `resumo` de outro sai, e a linha certa dela fica;
    /// - (M-2) o JSON ilegível com a marca de cada um dos dois tipos de saída sai; com a marca de outro tipo, fica.
    #[test]
    fn t016_o_alcance_da_limpeza() {
        let l = loja_da_ana();
        let c = l.computador();
        let s = l.sair(2, 1);
        chegar(&c.conn, &l.raiz, std::slice::from_ref(&s));
        let cad = hex(&l.cadeados.resumo());
        com_excecao(&c.conn, || {
            Ok(c.conn.execute("UPDATE conta_evento SET tipo = 'sair_da_loja' WHERE resumo = ?1", [&cad])?)
        })
        .unwrap();
        let conta = l.criacao.id();
        let outro = hex(&[0x99; 32]);
        inserir(&c.conn, &outro, &conta, "sair_da_loja", &s.para_json().unwrap());
        inserir(&c.conn, &hex(&[0x31; 32]), &conta, "sair_da_loja", "x");
        inserir(&c.conn, &hex(&[0x32; 32]), &conta, "deixar_de_ser_gerente", "y");
        inserir(&c.conn, &hex(&[0x33; 32]), &conta, "cadeados", "z");
        assert_eq!(limpar_saidas(&c.conn).unwrap(), 3);
        assert!(existe(&c.conn, &cad), "o cadeados com a marca trocada fica");
        assert!(existe(&c.conn, &hex(&s.resumo())), "a saída na linha certa fica");
        assert!(!existe(&c.conn, &outro), "a saída com o resumo de outro sai");
        assert!(
            !existe(&c.conn, &hex(&[0x31; 32])) && !existe(&c.conn, &hex(&[0x32; 32])),
            "as ilegíveis marcadas saem"
        );
        assert!(existe(&c.conn, &hex(&[0x33; 32])), "a ilegível de outro tipo fica (E12)");
        assert!(contas(&c.conn, &l.raiz).unwrap().conta(&conta).unwrap().cadeados.is_some(), "a Ana continua igual");
    }

    /// 010 (T016, parecer 52, M-3, item 2): a cópia traz, com o resumo de uma saída legítima deste computador, uma linha
    /// disfarçada (outra marca e o JSON ilegível). Depois da restauração (a limpeza, a preferência e o juntar), a linha
    /// deste computador está no lugar.
    #[test]
    fn t016_a_saida_deste_vence_a_disfarcada_da_copia() {
        let l = loja_da_ana();
        let s = l.sair(2, 1);
        let este = l.computador();
        chegar(&este.conn, &l.raiz, std::slice::from_ref(&s));
        let copia = l.computador();
        inserir(&copia.conn, &hex(&s.resumo()), &l.criacao.id(), "cadeados", "x");
        let antes = linhas_do_registro(&este.conn).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        assert_eq!(preferir_as_saidas_deste(&copia.conn, &antes).unwrap(), 1);
        juntar_linhas(&copia.conn, &antes).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        let json: String = copia
            .conn
            .query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [hex(&s.resumo())], |r| r.get(0))
            .unwrap();
        assert_eq!(json, s.para_json().unwrap(), "a saída deste computador");
        let ps: Vec<u32> =
            contas(&copia.conn, &l.raiz).unwrap().conta(&l.criacao.id()).unwrap().saidas.iter().map(|x| x.1).collect();
        assert_eq!(ps, vec![2]);
    }

    /// 010 (T016, parecer 54, M-2): a linha local com a marca de saída e o JSON estragado não tira a saída boa da cópia
    /// no mesmo resumo (o `preferir` só vale para a local que lê como saída). Depois da restauração, a boa fica.
    #[test]
    fn t016_a_local_estragada_nao_tira_a_boa_da_copia() {
        let l = loja_da_ana();
        let s = l.sair(2, 1);
        let copia = l.computador();
        chegar(&copia.conn, &l.raiz, std::slice::from_ref(&s));
        let este = l.computador();
        inserir(&este.conn, &hex(&s.resumo()), &l.criacao.id(), "sair_da_loja", "estragado");
        let antes = linhas_do_registro(&este.conn).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        assert_eq!(preferir_as_saidas_deste(&copia.conn, &antes).unwrap(), 0, "a boa da cópia fica");
        juntar_linhas(&copia.conn, &antes).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        let json: String = copia
            .conn
            .query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [hex(&s.resumo())], |r| r.get(0))
            .unwrap();
        assert_eq!(json, s.para_json().unwrap());
    }

    /// 010 (T016b, parecer 56, B-1): a linha local lê como uma saída boa, mas está no resumo de **outra** saída (a da
    /// cópia). O `preferir` não a deixa vencer (o resumo do JSON tem de ser o da coluna); sem essa conferência, a saída
    /// da cópia saía, a local era tirada depois pela limpeza (a coluna errada), e as duas sumiam.
    #[test]
    fn t016b_a_local_com_outro_resumo_nao_tira_a_da_copia() {
        let l = loja_da_ana();
        let s = l.sair(2, 1);
        let outra = l.sair(3, 2);
        let copia = l.computador();
        chegar(&copia.conn, &l.raiz, std::slice::from_ref(&s));
        let este = l.computador();
        inserir(&este.conn, &hex(&s.resumo()), &l.criacao.id(), "sair_da_loja", &outra.para_json().unwrap());
        let antes = linhas_do_registro(&este.conn).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        assert_eq!(preferir_as_saidas_deste(&copia.conn, &antes).unwrap(), 0, "a da cópia fica");
        juntar_linhas(&copia.conn, &antes).unwrap();
        limpar_saidas(&copia.conn).unwrap();
        let json: String = copia
            .conn
            .query_row("SELECT json FROM conta_evento WHERE resumo = ?1", [hex(&s.resumo())], |r| r.get(0))
            .unwrap();
        assert_eq!(json, s.para_json().unwrap());
    }

    /// 010 (T016, parecer 54, B-3): o erro do banco na leitura da linha-raiz sobe (aqui, a tabela sem a coluna `json`);
    /// só a falta da linha e a linha ilegível são silenciosas.
    #[test]
    fn t016_o_erro_do_banco_na_limpeza_sobe() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch("CREATE TABLE loja_raiz (id INTEGER PRIMARY KEY); INSERT INTO loja_raiz VALUES (1);").unwrap();
        assert!(limpar_saidas(&c).is_err());
        // A linha ilegível: silenciosa.
        let b = Banco::em_memoria().unwrap();
        b.conn.execute("INSERT INTO loja_raiz (id, json, recebido_em) VALUES (1, 'x', 'x')", []).unwrap();
        assert_eq!(limpar_saidas(&b.conn).unwrap(), 0);
    }

    /// 010 (T016, parecer 52, M-3, item 3): uma linha forjada ocupa o resumo da saída que empurraria a maior guardada.
    /// A gravação não consegue guardar a nova, e então a empurrada não sai: o banco continua com as 3.
    #[test]
    fn t016_a_empurrada_so_sai_quando_a_nova_entra() {
        let l = loja_da_ana();
        let c = l.computador();
        let tres = [l.sair(3, 1), l.sair(4, 2), l.sair(5, 3)];
        chegar(&c.conn, &l.raiz, &tres);
        let menor = l.sair(2, 4);
        inserir(&c.conn, &hex(&menor.resumo()), &l.criacao.id(), "cadeados", "x");
        chegar(&c.conn, &l.raiz, std::slice::from_ref(&menor));
        for t in &tres {
            assert!(existe(&c.conn, &hex(&t.resumo())), "as 3 continuam guardadas");
        }
    }

    /// 010 (T016, parecer 52, B-6): no banco, o outro tipo (`deixar_de_ser_gerente`) e o empate na posição (pelo
    /// resumo), em passadas de uma em uma, nas duas ordens.
    #[test]
    fn t016_o_empate_e_o_outro_tipo_no_banco() {
        let l = loja_da_ana();
        let senha = crate::cadastros::usuarios::argon2_hash_para_teste("balcao-1");
        let deixar = |n: u8| {
            Evento::assinar(
                &l.pacote.par_conta().unwrap(),
                l.criacao.id(),
                (2, [n; 32]),
                CorpoEvento::DeixarDeSerGerente(super::super::contas::DeixarDeSerGerente {
                    outras: vec![],
                    vistas: vec![],
                    senha_operador: senha.clone(),
                }),
                DATA,
            )
        };
        let quatro: Vec<Evento> = (1..=4).map(deixar).collect();
        let mut menores: Vec<String> = quatro.iter().map(|e| hex(&e.resumo())).collect();
        menores.sort_unstable();
        menores.truncate(3);
        for inverter in [false, true] {
            let c = l.computador();
            let mut v = quatro.clone();
            if inverter {
                v.reverse();
            }
            for e in &v {
                chegar(&c.conn, &l.raiz, std::slice::from_ref(e));
            }
            assert_eq!(saidas_guardadas(&c.conn), menores, "inverter = {inverter}");
        }
    }

    // ----- T020, P2: o item `livres` no banco (desenho A §10.3 e §10.6) -----

    impl LojaDaAna {
        /// Um item `livres` da Ana, com a `geracao` e as `acoes` (nomes do `ACOES_DO_GERENTE`), na data `quando`.
        fn livres(&self, geracao: u32, acoes: &[&str], quando: &str) -> Livres {
            Livres::assinar(
                &self.pacote.par_loja().unwrap(),
                &self.pacote.par_conta().unwrap(),
                self.criacao.id(),
                LOJA,
                geracao,
                acoes.iter().map(|a| a.to_string()).collect(),
                quando,
            )
        }
    }

    fn linhas_livres(c: &Connection) -> Vec<String> {
        c.prepare("SELECT resumo FROM loja_livres ORDER BY resumo")
            .unwrap()
            .query_map([], |l| l.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    /// 010 (T020, §10.6 item 8; M-1): duas gerações, e dois itens da mesma geração, aplicados em ordens e passadas
    /// diferentes em dois computadores: o escolhido é o mesmo (a maior geração e, no empate, o menor resumo), e a
    /// `loja_livres` guarda um item só.
    #[test]
    fn t020_o_livres_nas_duas_ordens() {
        let l = loja_da_ana();
        // Parecer 58, B-3: cada ordem tem os seus itens (a data muda), para a memória de recusas de uma ordem não
        // ajudar a seguinte: o perdedor é recusado pela escolha em cada uma.
        for n in 0..3u8 {
            let g1 = l.livres(1, &[], &format!("2026-12-03T0{n}:00:00Z"));
            let g2a = l.livres(2, &["backup"], &format!("2026-12-03T1{n}:00:00Z"));
            let g2b = l.livres(2, &["estornar"], &format!("2026-12-03T1{n}:00:01Z"));
            let (esperado, perdedor) =
                if g2a.resumo() < g2b.resumo() { (g2a.clone(), g2b.clone()) } else { (g2b.clone(), g2a.clone()) };
            let passadas: Vec<Vec<Livres>> = match n {
                0 => vec![vec![g1.clone()], vec![g2a.clone()], vec![g2b.clone()]],
                1 => vec![vec![g2b.clone(), g2a.clone()], vec![g1.clone()]],
                _ => vec![vec![g2a.clone(), g1.clone(), g2b.clone()]],
            };
            assert!(!super::super::recusas::recusado(&l.raiz.resumo(), &perdedor.para_json().unwrap()));
            let c = l.computador();
            let estado = contas(&c.conn, &l.raiz).unwrap();
            for p in &passadas {
                aplicar_livres(&c.conn, &l.raiz, &estado, p).unwrap();
            }
            assert_eq!(linhas_livres(&c.conn), vec![hex(&esperado.resumo())], "ordem {n}: um item só, o escolhido");
            assert_eq!(livres(&c.conn, &l.raiz, &estado).unwrap(), Some(esperado.clone()));
        }
    }

    /// Mutante M6c da campanha `opus_0412_mut3`: o lote preparado contra uma linha-raiz não se aplica contra outra. Pela
    /// viagem a raiz é a mesma (e a transação a confere de novo antes), então a guarda é uma segunda proteção, e o teste
    /// chama o `aplicar` direto, com a raiz de outra loja: recusa e não guarda nada.
    #[test]
    fn t020_o_lote_de_livres_nao_se_aplica_em_outra_raiz() {
        let l = loja_da_ana();
        let outra = loja_da_ana();
        assert_ne!(l.raiz.resumo(), outra.raiz.resumo());
        let c = l.computador();
        let estado = contas(&c.conn, &l.raiz).unwrap();
        let lote = LivresDaViagem::preparar(&c.conn, &l.raiz, &[], vec![l.livres(1, &[], DATA)]).unwrap();
        assert_eq!(lote.itens.len(), 1, "o item conferiu na preparação");
        match lote.aplicar(&c.conn, &outra.raiz, &estado) {
            Err(Erro::Validacao { mensagem, .. }) => assert_eq!(mensagem, "A loja mudou durante a troca."),
            r => panic!("devia recusar: {r:?}"),
        }
        assert!(linhas_livres(&c.conn).is_empty(), "nada guardado");
    }

    /// Parecer 75, N-14 (mutante N1): cópias idênticas do mesmo `livres` não pagam a conferência das assinaturas de
    /// novo no `preparar` (a deduplicação pelo JSON vem antes). O resultado seria o mesmo sem ela (a N1b deduplica pelo
    /// resumo), por isso o teste mede o custo: 20 cópias conferem tanto quanto uma.
    #[test]
    fn t020_copias_identicas_do_livres_conferem_uma_vez() {
        let l = loja_da_ana();
        let c = l.computador();
        let item = l.livres(1, &[], DATA);
        let medir = |n: usize| {
            let antes = super::super::formato::conferencias();
            let lote = LivresDaViagem::preparar(&c.conn, &l.raiz, &[], vec![item.clone(); n]).unwrap();
            assert_eq!(lote.itens.len(), 1, "{n} cópias: um item só");
            super::super::formato::conferencias() - antes
        };
        let uma = medir(1);
        assert!(uma > 0, "a cópia única confere as assinaturas");
        assert_eq!(medir(20), uma, "20 cópias idênticas conferem tanto quanto uma");
    }

    /// 010 (T020, §10.6 item 10; M-1, B-19): o item de uma conta que este computador não conhece espera: não é guardado,
    /// não vai à memória de recusas e entra no número dos desconhecidos.
    #[test]
    fn t020_o_livres_de_conta_desconhecida_espera() {
        let l = loja_da_ana();
        let outra = Pacote::novo().unwrap();
        let estranho = Livres::assinar(
            &l.pacote.par_loja().unwrap(),
            &outra.par_conta().unwrap(),
            [0x77; 32],
            LOJA,
            3,
            vec![],
            DATA,
        );
        let c = l.computador();
        let estado = contas(&c.conn, &l.raiz).unwrap();
        assert_eq!(aplicar_livres(&c.conn, &l.raiz, &estado, std::slice::from_ref(&estranho)).unwrap(), 1);
        assert!(linhas_livres(&c.conn).is_empty());
        assert!(!super::super::recusas::recusado(&l.raiz.resumo(), &estranho.para_json().unwrap()));
    }

    /// 010 (T020, §10.6 item 11; M-1): o item de outra loja, com a geração acima de 1 milhão, ou com a assinatura da
    /// conta errada, é recusado de vez (vai à memória) e não é guardado; o que perde a escolha também vai à memória.
    #[test]
    fn t020_o_livres_ruim_e_recusado() {
        let l = loja_da_ana();
        let outra_loja = Livres::assinar(
            &l.pacote.par_loja().unwrap(),
            &l.pacote.par_conta().unwrap(),
            l.criacao.id(),
            "outra-loja",
            2,
            vec![],
            DATA,
        );
        let acima = l.livres(1_000_001, &[], DATA);
        let mut conta_errada = l.livres(5, &[], DATA);
        conta_errada.assinatura_conta[0] ^= 1;
        let bom = l.livres(3, &[], DATA);
        let perde = l.livres(2, &[], DATA);
        let c = l.computador();
        let estado = contas(&c.conn, &l.raiz).unwrap();
        let todos = [outra_loja, acima, conta_errada, bom.clone(), perde];
        assert_eq!(aplicar_livres(&c.conn, &l.raiz, &estado, &todos).unwrap(), 0);
        assert_eq!(linhas_livres(&c.conn), vec![hex(&bom.resumo())]);
        let da = l.raiz.resumo();
        for (i, x) in todos.iter().enumerate() {
            let lembrado = super::super::recusas::recusado(&da, &x.para_json().unwrap());
            assert_eq!(lembrado, x.resumo() != bom.resumo(), "item {i}");
        }
    }

    /// 010 (T020, §10.6 item 14; M-7): a cópia tem uma geração menor que a deste computador; depois do `juntar_linhas` e
    /// da limpeza (aqui sem as linhas locais; o caminho inteiro da restauração, com elas, está nos testes `t020_` do
    /// `backup.rs`), a maior continua a escolhida, e a `loja_livres` guarda um item só.
    #[test]
    fn t020_a_restauracao_junta_o_livres() {
        let l = loja_da_ana();
        let velho = l.livres(1, &[], DATA);
        let novo = l.livres(3, &["backup"], DATA);
        let este = l.computador();
        let estado = contas(&este.conn, &l.raiz).unwrap();
        aplicar_livres(&este.conn, &l.raiz, &estado, std::slice::from_ref(&novo)).unwrap();
        let copia = l.computador();
        aplicar_livres(&copia.conn, &l.raiz, &estado, std::slice::from_ref(&velho)).unwrap();
        juntar_linhas(&copia.conn, &linhas_do_registro(&este.conn).unwrap()).unwrap();
        assert_eq!(linhas_livres(&copia.conn).len(), 2, "entre o juntar e a limpeza");
        limpar_livres(&copia.conn).unwrap();
        assert_eq!(linhas_livres(&copia.conn), vec![hex(&novo.resumo())]);
    }

    /// 010 (T020, M-7): o `juntar_linhas` só acrescenta os itens `livres` deste computador; o que a cópia já tinha
    /// fica (a escolha e a saída dos outros são da limpeza, [`limpar_livres_apos_juncao`]).
    #[test]
    fn t020_juntar_linhas_so_acrescenta_os_livres() {
        let este = Banco::em_memoria().unwrap();
        let copia = Banco::em_memoria().unwrap();
        crate::faixas::para_testes::configurar_da_beta(&este, "Caixa 1", "1234");
        crate::faixas::para_testes::configurar_da_beta(&copia, "Caixa 2", "1234");
        copia
            .conn
            .execute("INSERT INTO loja_livres (resumo, conta, geracao, json) VALUES ('rascunho', '', 2, '{}')", [])
            .unwrap();
        juntar_linhas(&copia.conn, &linhas_do_registro(&este.conn).unwrap()).unwrap();
        assert_eq!(
            copia
                .conn
                .query_row("SELECT COUNT(*) FROM loja_livres WHERE resumo='rascunho'", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            1
        );
    }

    #[test]
    fn t020_as_linhas_de_antes_da_0036_continuam_legiveis() {
        let antigas = r#"{"conta_evento":[],"caixa_aprovacao":[],"caixa_retirada":[],"caixa_retirada_chave":[]}"#;
        let r: LinhasDoRegistro = serde_json::from_str(antigas).unwrap();
        assert_eq!(r, LinhasDoRegistro::default());
    }

    /// 010 (T020, §10.6 item 14b; M-7): na restauração, a `loja_livres` com mais de um item (o legítimo e um forjado de
    /// geração 999.999, com a assinatura inválida) fica só com o legítimo: a escolha é só entre os que conferem.
    #[test]
    fn t020_a_limpeza_escolhe_so_entre_os_que_conferem() {
        let l = loja_da_ana();
        let bom = l.livres(4, &["backup"], DATA);
        let mut forjado = l.livres(999_999, &[], DATA);
        forjado.assinatura_loja[0] ^= 1;
        let c = l.computador();
        let estado = contas(&c.conn, &l.raiz).unwrap();
        aplicar_livres(&c.conn, &l.raiz, &estado, std::slice::from_ref(&bom)).unwrap();
        c.conn
            .execute(
                "INSERT INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, 999999, ?3)",
                params![hex(&forjado.resumo()), hex(&l.criacao.id()), forjado.para_json().unwrap()],
            )
            .unwrap();
        assert_eq!(livres(&c.conn, &l.raiz, &estado).unwrap(), Some(bom.clone()), "a leitura tolera os dois");
        aplicar_livres(&c.conn, &l.raiz, &estado, &[]).unwrap();
        assert_eq!(linhas_livres(&c.conn), vec![hex(&bom.resumo())]);
    }

    /// 010 (T020, parecer 58, M-1): uma linha estragada (a assinatura trocada) ocupa o resumo do item que vence. Quando
    /// o item legítimo chega, a linha estragada sai, e ele entra; antes, o filtro era só pelo resumo, o legítimo nunca
    /// entrava, e o resumo do registro ficava igual ao dos outros (a troca nunca o mandava de novo).
    #[test]
    fn t020_o_lixo_no_resumo_do_escolhido_sai() {
        let l = loja_da_ana();
        let bom = l.livres(4, &["backup"], DATA);
        let mut estragado = bom.clone();
        estragado.assinatura_loja[0] ^= 1;
        let c = l.computador();
        let estado = contas(&c.conn, &l.raiz).unwrap();
        c.conn
            .execute(
                "INSERT INTO loja_livres (resumo, conta, geracao, json) VALUES (?1, ?2, 4, ?3)",
                params![hex(&bom.resumo()), hex(&l.criacao.id()), estragado.para_json().unwrap()],
            )
            .unwrap();
        aplicar_livres(&c.conn, &l.raiz, &estado, std::slice::from_ref(&bom)).unwrap();
        assert_eq!(livres(&c.conn, &l.raiz, &estado).unwrap(), Some(bom.clone()));
        let json: String = c.conn.query_row("SELECT json FROM loja_livres", [], |r| r.get(0)).unwrap();
        assert_eq!(json, bom.para_json().unwrap(), "o JSON legítimo");
    }
}
