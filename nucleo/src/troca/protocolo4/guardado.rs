//! 0.9.19 Beta, fase B (010, T005 P1; desenho da fase B v6 §3.5, E11, E12, E14, F9, F11): o que fica guardado no banco
//! das 5 tabelas da 0035 (`loja_raiz`, `conta_evento`, `caixa_aprovacao`, `caixa_retirada`, `caixa_retirada_chave`).
//!
//! - **Só acréscimos:** os gatilhos ([`criar_gatilhos`], chamados pelo `sync::criar_gatilhos` no `Banco::preparar` e
//!   depois de toda restauração) barram `UPDATE` e `DELETE` nas 5 tabelas, a não ser durante uma **exceção** do núcleo:
//!   a saída da retirada que deixou de ser canônica, a da aprovação com a mesma identidade e resumo
//!   maior, e a limpeza da desistência e da restauração (`banco::com_excecao`).
//! - **A marca da exceção** é a função SQL `rustinho_excecao_do_registro()`, registrada pelo programa em toda conexão
//!   (`banco::registrar_funcoes`), sem `SQLITE_DETERMINISTIC` (F11). Ela lê uma marca desta linha de execução, que só o
//!   `banco::com_excecao` liga, e que volta a desligar ao sair (mesmo num pânico). A marca mora no `banco`, e não aqui,
//!   para o banco não depender da troca. Uma conexão sem a função (um programa de
//!   fora) falha de forma visível ao tentar mudar ou apagar uma linha.
//! - **Nada vale só por estar no banco (E12):** a leitura confere de novo as assinaturas ([`raiz`], [`contas`]).

use rusqlite::{params, Connection, OptionalExtension};

use super::contas::{Criacao, EstadoDasContas, Evento};
use super::hex;
use super::loja::{comparar_raiz, ComparacaoRaiz, LinhaRaiz};
use super::registro_plano::Aprovacao;
use crate::erro::{Erro, Resultado};
use crate::tempo;

/// As 5 tabelas que só aceitam acréscimos.
pub const TABELAS_SO_ACRESCIMO: [&str; 5] =
    ["loja_raiz", "conta_evento", "caixa_aprovacao", "caixa_retirada", "caixa_retirada_chave"];

/// O texto do gatilho (vai ao registro do programa; a tela nunca chega aqui pelo caminho normal).
pub const TEXTO_SO_ACRESCIMO: &str = "o registro da loja só aceita acréscimos";

/// Cria (de novo) os gatilhos das 5 tabelas. Uma tabela que ainda não existe (um banco de estrutura antiga, só nos
/// testes da maquinaria de migração) fica sem gatilho.
pub fn criar_gatilhos(conn: &Connection) -> Resultado<()> {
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
            conn.execute_batch(&format!(
                "DROP TRIGGER IF EXISTS {nome};
                 CREATE TRIGGER {nome} BEFORE {evento} ON \"{tabela}\" WHEN rustinho_excecao_do_registro() = 0
                 BEGIN SELECT RAISE(ABORT, '{TEXTO_SO_ACRESCIMO}'); END;"
            ))?;
        }
    }
    Ok(())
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
    match self::raiz(conn)? {
        Some(fixada) => Ok(match comparar_raiz(&fixada, raiz) {
            ComparacaoRaiz::Igual => Fixacao::JaEra,
            ComparacaoRaiz::MesmaChaveOutroConteudo => Fixacao::Descartada,
            ComparacaoRaiz::OutraLoja => Fixacao::OutraLoja,
        }),
        None => {
            let json = serde_json::to_string(raiz).map_err(|e| Erro::Interno(format!("linha-raiz: {e}")))?;
            conn.execute(
                "INSERT INTO loja_raiz (id, json, recebido_em) VALUES (1, ?1, ?2)",
                params![json, tempo::agora()],
            )?;
            Ok(Fixacao::Fixada)
        }
    }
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
        _ => Err(Erro::Interno(
            "A identidade da loja guardada neste computador não confere (o banco foi mexido por fora). Restaure uma \
             cópia de segurança."
                .into(),
        )),
    }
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
    Ok(())
}

#[cfg(test)]
mod testes {
    use super::super::contas::{CorpoEvento, Criador, VAGAS_PADRAO};
    use super::super::formato::NENHUM;
    use super::super::loja::{self, publica_de, Cadeados, Finalidade, Pacote};
    use super::*;
    use crate::banco::{com_excecao, excecao_ligada, Banco};

    const LOJA: &str = loja::testes::LOJA;
    const DATA: &str = loja::testes::DATA;
    const ANA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000001";
    const BIA: &str = "0193a1b2-c3d4-7e5f-8a9b-000000000002";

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
             INSERT INTO caixa_retirada_chave VALUES ('r', 'k');",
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
            com_excecao(|| Ok(c.execute(&mudar, [])?)).unwrap();
            assert!(!excecao_ligada(), "a marca desliga ao sair");
        }
        // Dentro da exceção, o DELETE passa; fora, de novo barrado.
        com_excecao(|| Ok(c.execute("DELETE FROM caixa_retirada_chave", [])?)).unwrap();
        assert!(c.execute("DELETE FROM caixa_retirada", []).is_err());
        // A marca volta ao desligado mesmo num erro dentro da exceção.
        let r: Resultado<()> = com_excecao(|| Err(Erro::validacao("x")));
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
             INSERT INTO caixa_retirada VALUES ('x1', 'c', '{}');
             INSERT INTO caixa_retirada_chave VALUES ('x1', 'k1');",
        )
        .unwrap();
        let antes = linhas_do_registro(c).unwrap();
        // A cópia: só a r2 (sem a retirada de depois).
        com_excecao(|| {
            c.execute_batch(
                "DELETE FROM conta_evento; DELETE FROM caixa_retirada; DELETE FROM caixa_retirada_chave;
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
        com_excecao(|| Ok(c.execute("UPDATE loja_raiz SET json = ?1", [json])?)).unwrap();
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
        com_excecao(|| Ok(c.execute("UPDATE conta_evento SET json = ?1 WHERE resumo = ?2", params![json, hex(&bia)])?))
            .unwrap();
        let estado = contas(c, &raiz).unwrap();
        assert_eq!(estado.contas.len(), 1, "a Bia não vale mais");
        assert!(estado.descartados >= 1);
        // Um JSON estragado também.
        com_excecao(|| Ok(c.execute("UPDATE conta_evento SET json = 'x' WHERE resumo = ?1", [hex(&bia)])?)).unwrap();
        assert!(contas(c, &raiz).unwrap().descartados >= 1);
    }
}
