//! As mudanças que ainda esperam (veja `grupo`), vistas pelas pontas: quais são, de quem vêm, se já chegaram inteiras ou
//! se pararam no meio, e o que dizer delas ao gerente.
//!
//! A tela, os avisos e cada volta da troca perguntam por elas o tempo todo, e uma mudança pode ter 100 mil partes. Aqui
//! nada lê a mudança toda: de cada uma se olham, pelos índices, as primeiras e as últimas partes que chegaram.

use super::*;

/// A mudança de preços que parou no meio, porque o caixa que a mandava já não está na loja.
pub const TEXTO_PAROU_SAIU_DA_LOJA: &str =
    "O caixa que mandava esta mudança de preços saiu da loja antes de mandar tudo. Os preços daqui não mudaram. Para ter \
     os preços novos, arquive esta mudança primeiro e depois use \"Reaplicar uma tabela\", em Configurações › Tabelas \
     de preço, ou a ficha da peça.";
/// A que parou no meio, porque o caixa que a fez voltou de uma cópia de segurança de antes dela.
pub const TEXTO_PAROU_VOLTOU_DE_COPIA: &str =
    "O caixa que fez esta mudança de preços voltou de uma cópia de segurança de antes dela, e o resto não vem mais. Os \
     preços daqui não mudaram. Para ter os preços novos, arquive esta mudança primeiro e depois use \
     \"Reaplicar uma tabela\", em Configurações › Tabelas de preço, ou a ficha da peça.";
/// A que parou no meio e não se sabe por quê (o caixa pode só estar desligado).
pub const TEXTO_PAROU_SEM_NOTICIA: &str =
    "Esta mudança de preços parou de chegar no meio. Os preços daqui não mudaram. Se o caixa que a mandava ainda está na \
     loja, ligue-o: o resto chega sozinho. Se não está, arquive esta mudança primeiro e depois use \
     \"Reaplicar uma tabela\", em Configurações › Tabelas de preço, ou a ficha da peça.";
/// A que parou no meio, depois que o gerente a arquivou (vale para os preços, para uma peça e para uma nota de compra).
pub const TEXTO_ARQUIVADA_NO_MEIO: &str =
    "Parou de chegar no meio e foi arquivada. Nada dela entrou aqui, e tudo continuou como estava.";

/// A mudança que já chegou toda e espera uma folga do balcão (também na linha do caixa que a mandou).
pub const TEXTO_MUDANCA_CHEGOU: &str =
    "Uma mudança grande deste caixa já chegou inteira e vai entrar assim que o balcão tiver uma folga. Até lá, o estoque \
     daqui fica como está, e as vendas saem pelos preços de antes.";
/// A operação que começa por uma reserva e não pôde entrar aqui, ou que o gerente arquivou: nos outros caixas, vale.
pub const TEXTO_VALE_NOS_OUTROS: &str =
    "Nos outros caixas isto continua valendo. O que mais for preciso nesta venda ou nesta compra, faça por lá.";

/// As mudanças que esperam, sem ler nenhuma: o índice das partes é lido aos saltos, um por mudança. (Aos pares: a
/// mudança, e se uma parte dela já é uma pendência.)
const QUE_ESPERAM: &str = "WITH RECURSIVE m (op) AS (
         SELECT (SELECT operacao_id FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
                  WHERE grupo_total > 0 AND operacao_id > '' ORDER BY operacao_id LIMIT 1)
         UNION ALL
         SELECT (SELECT operacao_id FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
                  WHERE grupo_total > 0 AND operacao_id > m.op ORDER BY operacao_id LIMIT 1)
           FROM m WHERE m.op IS NOT NULL)
     SELECT op, EXISTS (SELECT 1 FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
                         WHERE operacao_id = m.op AND estado = 'pendente' AND grupo_total > 0)
       FROM m
      WHERE op IS NOT NULL
        AND EXISTS (SELECT 1 FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
                     WHERE operacao_id = m.op AND estado = 'esperando' AND grupo_total > 0)";

fn que_esperam(conn: &Connection, ja_pendentes: bool) -> Resultado<Vec<String>> {
    let lista: Vec<(String, bool)> =
        conn.prepare_cached(QUE_ESPERAM)?.query_map([], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(lista.into_iter().filter(|(_, pendente)| *pendente == ja_pendentes).map(|(op, _)| op).collect())
}

/// As mudanças que já são uma pendência, mas ainda têm partes à espera de ser guardadas com ela (o Rustinho fechou no
/// meio; veja `grupo::terminar_de_guardar`).
pub(super) fn guardadas_pela_metade(conn: &Connection) -> Resultado<Vec<String>> {
    que_esperam(conn, true)
}

/// Quantas partes se olham de cada ponta. Uma mudança pequena é vista inteira. Uma grande vem de um caixa por vez, em
/// milhares de partes seguidas: as duas pontas dizem de quem ela veio.
const PONTA: i64 = 50;

/// Uma mudança que ainda espera.
pub(super) struct Espera {
    pub(super) op: String,
    pub(super) total: i64,
    /// Chegou toda, e só espera uma folga do balcão (veja [`chegou_inteira`]).
    pub(super) chegou: bool,
    /// De quem veio, sem repetir (vazio: de um caixa que voltou de uma cópia).
    origens: Vec<String>,
    /// O caixa que a fez.
    dispositivo: String,
    /// A parte que a representa na lista: a primeira.
    primeira: String,
    /// Quando mexeram nela, e há quantas horas chegou a última parte.
    mexida: String,
    horas: f64,
}

impl Espera {
    pub(super) fn vem_de(&self, caixa: &str) -> bool {
        self.origens.iter().any(|o| o == caixa)
    }
}

/// As mudanças que ainda esperam, das que não são uma pendência.
pub(super) fn as_que_esperam(conn: &Connection) -> Resultado<Vec<Espera>> {
    que_esperam(conn, false)?.into_iter().map(|op| pelas_pontas(conn, op)).collect()
}

fn pelas_pontas(conn: &Connection, op: String) -> Resultado<Espera> {
    let (primeira, total, chegou) = conn
        .prepare_cached(
            "SELECT alteracao_id, grupo_total, tentativas > 0 AND esquema = ?2
               FROM sync_pendencia INDEXED BY sync_pendencia_grupo
              WHERE operacao_id = ?1 AND grupo_total > 0 AND estado = 'esperando' ORDER BY grupo_posicao LIMIT 1",
        )?
        .query_row(params![op, estrutura::versao_da_estrutura() as i64], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
    let mut e = Espera {
        op,
        total,
        chegou,
        origens: Vec::new(),
        dispositivo: String::new(),
        primeira,
        mexida: String::new(),
        horas: f64::MAX,
    };
    // (No índice, as partes no mesmo estado estão na ordem em que chegaram.)
    for ordem in ["", "DESC"] {
        let mut c = conn.prepare_cached(&format!(
            "SELECT origem, dispositivo, atualizado_em, COALESCE((julianday('now') - julianday(criado_em)) * 24, 0)
               FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
              WHERE operacao_id = ?1 AND estado = 'esperando' AND grupo_total > 0 ORDER BY rowid {ordem} LIMIT ?2"
        ))?;
        let mut linhas = c.query(params![e.op, PONTA])?;
        while let Some(l) = linhas.next()? {
            let origem: String = l.get(0)?;
            if !e.vem_de(&origem) {
                e.origens.push(origem);
            }
            e.dispositivo = l.get(1)?;
            e.mexida = e.mexida.max(l.get(2)?);
            e.horas = e.horas.min(l.get(3)?);
        }
    }
    Ok(e)
}

/// A mudança chegou toda e vai entrar assim que puder: a parte que a representa guarda isto, para ninguém ter de contar
/// as partes de novo. (A que chega outra vez, depois de atualizar o Rustinho, começa a conta do zero.)
pub(super) fn chegou_inteira(conn: &Connection, op: &str) -> Resultado<()> {
    conn.prepare_cached(
        "UPDATE sync_pendencia SET tentativas = 1, detalhe = ?2
          WHERE operacao_id = ?1 AND grupo_total > 0 AND estado = 'esperando' AND tentativas = 0
            AND grupo_posicao = (SELECT MIN(grupo_posicao) FROM sync_pendencia
                                  WHERE operacao_id = ?1 AND grupo_total > 0 AND estado = 'esperando')",
    )?
    .execute(params![op, TEXTO_MUDANCA_CHEGOU])?;
    Ok(())
}

/// Quantas mudanças ainda esperam. `origem`: só as que vêm deste caixa; `None`: de todos, fora os que já saíram da loja (o
/// resto delas não vem mais por eles).
pub(super) fn esperando(conn: &Connection, origem: Option<&str>) -> Resultado<i64> {
    let mut n = 0;
    for e in as_que_esperam(conn)? {
        n += match origem {
            Some(o) => e.vem_de(o),
            None => alguem_ainda_manda(conn, &e)?,
        } as i64;
    }
    Ok(n)
}

fn alguem_ainda_manda(conn: &Connection, e: &Espera) -> Resultado<bool> {
    for o in e.origens.iter().filter(|o| !o.is_empty()) {
        if !retirado(conn, o)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Uma mudança que parou no meio: o resto dela não vem mais, ou não vem há muito tempo. O gerente a vê nas pendências e
/// pode arquivá-la. Ela continua à espera (se o resto chegar, entra) e não segura nada: nem as outras mudanças destes
/// preços, nem a nova aplicação da tabela.
pub(super) struct Parada {
    pub op: String,
    /// De quem veio (vazio: não se sabe mais; vale o caixa que a fez).
    pub caixa: String,
    /// A parte que a representa na lista: a primeira.
    pub alteracao_id: String,
    pub texto: String,
}

#[derive(Clone, Copy)]
enum PorQue {
    SaiuDaLoja,
    VoltouDeCopia,
    SemNoticia,
}

/// As mudanças que pararam no meio: o caixa que a mandava saiu da loja; ou voltou de uma cópia, já mandou de novo tudo o
/// que tem e ela não se completou; ou não chega mais nada dela há [`ATRASO_AVISO_HORAS`]. (A que já chegou toda não parou:
/// só espera a vez dela.)
pub(super) fn paradas(conn: &Connection) -> Resultado<Vec<Parada>> {
    let mut lista = Vec::new();
    for e in as_que_esperam(conn)?.into_iter().filter(|e| !e.chegou) {
        let por_que = if !e.vem_de("") && !alguem_ainda_manda(conn, &e)? {
            PorQue::SaiuDaLoja
        } else if e.vem_de("") && mandou_tudo_de_novo(conn, &e)? {
            PorQue::VoltouDeCopia
        } else if e.horas >= ATRASO_AVISO_HORAS as f64 {
            PorQue::SemNoticia
        } else {
            continue;
        };
        let texto = o_que_traz(conn, &e.op, e.total)?.texto_da_parada(por_que);
        let caixa = e.origens.iter().find(|o| !o.is_empty()).unwrap_or(&e.dispositivo).clone();
        lista.push(Parada { op: e.op, caixa, alteracao_id: e.primeira, texto });
    }
    Ok(lista)
}

/// O que se sabe, neste computador, do que foi feito com um documento que está na lista de todos e aqui ainda pode parecer
/// intocado: a devolução de uma venda, o lançamento de uma compra, e desfazer a devolução, a venda ou a compra (as
/// operações que começam por uma reserva dele). Na ordem do que mais prende o documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Chegada {
    /// Não se sabe de nada.
    Nada,
    /// Parou no meio, e o gerente arquivou: nada dela entrou aqui, e o documento está livre. Se o resto um dia chegar, ela
    /// entra assim mesmo, e o que se fez aqui com o documento enquanto isso também vale (`grupo::volta_a_esperar`).
    Arquivada,
    /// Já está aqui, inteiro.
    Entrou,
    /// Ainda está a caminho.
    Chegando,
    /// Parou no meio, ou chegou inteira e não pôde entrar: o gerente resolve nas pendências.
    ComOGerente,
    /// Chegou inteira, não pôde entrar, e o gerente arquivou: nos outros computadores ela vale, e o documento só se mexe
    /// por lá.
    NaoEntrou,
}

/// Alguma coisa do que a operação `a` fez já está no registro daqui (e não só o aviso dela).
pub(super) const ENTROU: &str = "EXISTS (SELECT 1 FROM alteracao x
     WHERE x.operacao_id = a.operacao_id AND x.tabela NOT IN ('config', 'usuario', 'trabalho', 'trabalho_conclusao'))";

/// Uma operação que começou por uma reserva do documento: qual foi, o comando que a fez e em que pé está aqui.
pub struct Feita {
    pub operacao: String,
    pub comando: String,
    pub chegada: Chegada,
}

/// Em que pé está o que este comando já fez com o documento, fora o que se faz agora, nesta transação (o que mais o prende).
///
/// Quem recebe a reserva a guarda com as partes que faltam (`grupo`), também o caixa que só tem a reserva, porque a recebeu
/// do que ainda não tem tudo. Dali em diante conta quando chegou aqui a última parte, e não a hora do caixa que a fez. O
/// documento não se solta sozinho: outro caixa pode ainda estar recebendo o resto. Só o gerente o solta, nas pendências.
pub fn chegada(conn: &Connection, documento_id: &str, comando: &str) -> Resultado<Chegada> {
    let feitas = chegadas(conn, documento_id)?.into_iter().filter(|f| f.comando == comando);
    Ok(feitas.map(|f| f.chegada).max().unwrap_or(Chegada::Nada))
}

/// O mesmo, operação por operação, de todos os comandos.
pub fn chegadas(conn: &Connection, documento_id: &str) -> Resultado<Vec<Feita>> {
    let guardada = |quais: &str| {
        format!(
            "EXISTS (SELECT 1 FROM sync_pendencia p INDEXED BY sync_pendencia_grupo_estado
                      WHERE p.operacao_id = a.operacao_id AND p.grupo_total > 0 AND {quais})"
        )
    };
    // (`CROSS JOIN`: primeiro as reservas deste documento, que são poucas. Sem ele, o SQLite começaria por todas as
    // conclusões que a loja já fez.)
    #[allow(clippy::type_complexity)]
    let operacoes: Vec<(String, String, bool, bool, bool, bool)> = conn
        .prepare_cached(&format!(
            "SELECT a.operacao_id, c.comando, {ENTROU}, {}, {}, {}
               FROM trabalho_conclusao c CROSS JOIN alteracao a
              WHERE c.id >= ?1 AND c.id < ?1 || '~'
                AND a.tabela = 'trabalho_conclusao' AND a.chave = json_array(c.id)
                AND a.operacao_id <> rustinho_operacao()
              GROUP BY a.operacao_id",
            guardada("p.estado = 'arquivada_manual' AND p.detalhe = ?2"),
            guardada("p.estado = 'arquivada_manual' AND p.detalhe <> ?2"),
            guardada("p.estado = 'pendente'"),
        ))?
        .query_map(params![crate::operacoes::inicio_da_reserva(documento_id), TEXTO_ARQUIVADA_NO_MEIO], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?))
        })?
        .collect::<Result<_, _>>()?;
    let mut lista = Vec::with_capacity(operacoes.len());
    for (operacao, comando, entrou, arquivada_no_meio, arquivada_inteira, pendente) in operacoes {
        let chegada = if entrou {
            Chegada::Entrou
        } else if arquivada_inteira {
            Chegada::NaoEntrou
        } else if arquivada_no_meio {
            Chegada::Arquivada
        } else if pendente || paradas(conn)?.iter().any(|p| p.op == operacao) {
            Chegada::ComOGerente
        } else {
            Chegada::Chegando
        };
        lista.push(Feita { operacao, comando, chegada });
    }
    Ok(lista)
}

/// O que dizer a quem mexe num documento, ou no dinheiro dele, que já foi desfeito em outro computador (a devolução
/// desfeita, a venda cancelada, a compra estornada) enquanto isso não entra aqui: até lá, ele ainda parece valer. As frases
/// são de quem pergunta, porque a mesma venda cancelada é uma coisa para quem devolve e outra para quem recebe a parcela.
pub struct Desfeito {
    pub comando: &'static str,
    /// O que houve: "Esta venda já foi cancelada".
    pub fato: &'static str,
    /// Enquanto chega: "Em instantes ela aparece cancelada aqui."
    pub em_instantes: &'static str,
    /// A que não pôde entrar aqui e só vale nos outros computadores: onde fazer o que for preciso.
    pub por_la: &'static str,
    /// A que parou no meio e o gerente arquivou: o que fazer aqui. (Vazio: é o que a pessoa está fazendo, e pode; se o
    /// resto chegar um dia, o gerente é avisado de que foi feito duas vezes.)
    pub aqui_tambem: &'static str,
}

impl Desfeito {
    pub fn aviso(&self, conn: &Connection, documento_id: &str) -> Resultado<Option<String>> {
        let Desfeito { fato, em_instantes, por_la, aqui_tambem, .. } = self;
        Ok(match chegada(conn, documento_id, self.comando)? {
            Chegada::Nada | Chegada::Entrou => None,
            Chegada::Arquivada if aqui_tambem.is_empty() => None,
            Chegada::Arquivada => Some(format!(
                "{fato} em outro computador, mas isso parou no meio do caminho e foi arquivado. {aqui_tambem}"
            )),
            Chegada::Chegando => Some(format!(
                "{fato}, e isso está chegando do outro computador. {em_instantes} Se demorar, veja se o outro computador \
                 está ligado."
            )),
            Chegada::ComOGerente => Some(format!(
                "{fato} em outro computador, e isso ainda não entrou inteiro aqui. O gerente vê o que fazer em \
                 Configurações › Simultaneidade › Caixas, em Pendências da troca de dados."
            )),
            Chegada::NaoEntrou => {
                Some(format!("{fato} em outro computador, mas isso não pôde entrar aqui. {por_la}"))
            }
        })
    }

    /// O mesmo, já como a recusa.
    pub fn exigir(&self, conn: &Connection, documento_id: &str) -> Resultado<()> {
        self.aviso(conn, documento_id)?.map_or(Ok(()), |aviso| Err(Erro::validacao(aviso)))
    }
}

/// As linhas de uma tabela que a operação trouxe e que ainda estão guardadas aqui, esperando o resto, com o gerente ou
/// arquivadas (como chegaram).
pub fn guardadas(conn: &Connection, operacao_id: &str, tabela: &str) -> Resultado<Vec<Value>> {
    let linhas: Vec<Option<String>> = conn
        .prepare_cached(
            "SELECT dados FROM sync_pendencia INDEXED BY sync_pendencia_grupo_estado
              WHERE operacao_id = ?1 AND grupo_total > 0 AND tabela = ?2 AND estado <> 'resolvida'",
        )?
        .query_map(params![operacao_id, tabela], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    // (A que não se lê vem vazia: quem pergunta não a toma por uma que não muda nada.)
    Ok(linhas.into_iter().map(|d| d.and_then(|d| serde_json::from_str(&d).ok()).unwrap_or(Value::Null)).collect())
}

fn mandou_tudo_de_novo(conn: &Connection, e: &Espera) -> Resultado<bool> {
    Ok(conn
        .prepare_cached("SELECT 1 FROM sync_par WHERE dispositivo = ?1 AND completo_em > ?2")?
        .exists(params![e.dispositivo, e.mexida])?)
}

/// O nome, na lista das pendências, da mudança que só liga ou solta os códigos de uma peça.
pub(super) const CODIGOS_DE_UMA_PECA: &str = "Códigos de uma peça";
/// O da nota de compra.
pub(super) const NOTA_DE_COMPRA: &str = "Nota de compra";
/// O da mudança de preços e o da peça que veio com os preços dela.
pub(super) const MUDANCA_DE_PRECOS: &str = "Mudança de preços";
pub(super) const PECA_E_PRECOS: &str = "Peça e os preços dela";
/// O das operações que começam por uma reserva (veja [`chegada`]).
pub(super) const DEVOLUCAO: &str = "Devolução";
pub(super) const LANCAMENTO: &str = "Lançamento de compra";
pub(super) const DEVOLUCAO_DESFEITA: &str = "Devolução desfeita";
pub(super) const CANCELAMENTO: &str = "Cancelamento de venda";
pub(super) const ESTORNO: &str = "Estorno de compra";
/// A mudança de preços que chegou inteira e espera por outra coisa que ainda não pôde entrar.
pub const TEXTO_PRECOS_ESPERAM_OUTRA: &str =
    "Esta mudança de preços chegou inteira e espera por outra pendência, como o cadastro de uma das peças dela. Quando a \
     outra entrar aqui, ou for arquivada, os preços das outras peças entram sozinhos.";
/// O que mais se perde ao arquivar uma mudança de preços, além do que não pôde entrar.
pub const TEXTO_ARQUIVAR_PRECOS: &str =
    "Arquivar esta pendência deixa de fora os preços de todas as peças desta mudança, e não só o que não pôde entrar.";
/// O mesmo, na mudança de uma peça que usa um cadastro arquivado.
pub const TEXTO_ARQUIVAR_PECA: &str =
    "Arquivar esta pendência deixa de fora tudo o que esta mudança traz da peça, com os preços dela.";
/// A peça arquivada cujos preços mudaram depois: a pendência que já existe diz onde eles estão.
pub const TEXTO_PRECOS_COM_A_ARQUIVADA: &str =
    "Os preços que mudaram depois ficaram guardados. Se alguém salvar a ficha em outro caixa, mesmo que só mude o \
     preço, a peça pode voltar aqui. Confira os preços e o estoque quando ela voltar.";
/// A peça arquivada que voltou, menos um preço dela (o que chegou estragado, por exemplo).
pub const TEXTO_VOLTOU_SEM_UM_PRECO: &str =
    "Esta peça já voltou, mas um dos preços dela não pôde entrar aqui. Confira os preços na ficha dela, em Peças.";
/// A nota de compra que chegou inteira e espera por outra coisa que ainda não pôde entrar.
pub const TEXTO_NOTA_ESPERA_OUTRA: &str =
    "Esta nota de compra chegou inteira e espera por outra pendência, como uma peça dela ou o fornecedor. Quando a outra \
     entrar aqui, a nota aparece sozinha em Compras, com todos os itens.";
/// O que chegou e usa um cadastro que o gerente arquivou nas pendências (que, por isso, não existe aqui).
pub const TEXTO_DEPENDE_DE_ARQUIVADA: &str =
    "Esta mudança usa um cadastro que foi arquivado nas pendências deste caixa e, por isso, não existe aqui. Para não \
     entrar faltando um pedaço, ela espera. Se esse cadastro mudar no caixa de onde veio, ele chega de novo, e esta \
     mudança entra sozinha. Se não for usá-la aqui, arquive esta pendência.";
/// A nota de compra que usa uma peça ou um fornecedor que o gerente arquivou nas pendências.
pub const TEXTO_NOTA_ESPERA_ARQUIVADA: &str =
    "Esta nota de compra usa uma peça ou um fornecedor que foi arquivado nas pendências deste caixa e, por isso, não \
     existe aqui. Para não aparecer faltando um pedaço, a nota espera; no caixa de onde veio, ela continua inteira. Se \
     esse cadastro mudar lá, ele chega de novo, e a nota aparece sozinha em Compras, com todos os itens. Se não for \
     usá-la aqui, arquive esta pendência.";

/// O mesmo, da que o gerente arquivou no meio (`grupo::volta_a_esperar`).
pub const TEXTO_SE_O_RESTO_CHEGAR: &str =
    "Se um dia o resto chegar, ela entra aqui também. Se, enquanto isso, a mesma coisa for feita de novo aqui, o gerente é \
     avisado em Diferenças entre caixas, para conferir.";

/// O que uma mudança traz, para quem lê na tela.
pub(super) enum Traz {
    /// Os preços de uma ou de muitas peças que a loja já tem.
    Precos,
    /// A ficha de uma peça. Desfazer uma ligação da nota também pode mudar a ficha, sem trazer preços.
    Peca {
        nome: String,
        ja_existe: bool,
        com_precos: bool,
    },
    /// Os códigos de uma peça que a loja já tem (o do fornecedor e os de barras), sem mexer nos preços.
    Codigos {
        nome: String,
    },
    /// Uma nota de compra, com os itens dela (vazio: o que ainda não chegou, ou não se lê). `ja_existe`: a nota já está
    /// aqui, e o que muda são os itens dela.
    Compra {
        numero: String,
        fornecedor: String,
        ja_existe: bool,
    },
    /// O lançamento de uma nota de compra que a loja já tem.
    Lancamento {
        numero: String,
        fornecedor: String,
    },
    /// A devolução de uma venda (o número e o caixa dela).
    Devolucao {
        venda: String,
    },
    /// O que desfaz uma devolução (da venda), uma venda ou o lançamento de uma compra.
    DevolucaoDesfeita {
        venda: String,
    },
    Cancelamento {
        venda: String,
    },
    Estorno {
        numero: String,
        fornecedor: String,
    },
}

/// Uma ficha tem poucas partes. Daí para cima, é uma nota de compra ou a mudança de uma tabela.
const PARTES_DE_UMA_FICHA: i64 = 200;
/// Quantas partes bastam para reconhecer uma nota de compra: ela começa pela nota, e quase tudo nela são os itens.
const PARTES_DO_COMECO: i64 = 10;

pub(super) fn o_que_traz(conn: &Connection, op: &str, total: i64) -> Resultado<Traz> {
    if let Some(traz) = pela_reserva(conn, op)? {
        return Ok(traz);
    }
    if let Some(compra) = nota_de_compra(conn, op)? {
        return Ok(compra);
    }
    if total > PARTES_DE_UMA_FICHA {
        return Ok(Traz::Precos);
    }
    // As partes podem ter chegado estragadas: o que não se lê fica sem nome.
    let partes: Vec<(String, String, bool)> = conn
        .prepare_cached(
            "SELECT p.tabela,
                    COALESCE(CAST(CASE WHEN json_valid(p.dados) THEN json_extract(p.dados, '$.nome') END AS TEXT), ''),
                    EXISTS (SELECT 1 FROM produto x
                             WHERE x.id = CASE WHEN json_valid(p.chave) THEN json_extract(p.chave, '$[0]') END)
               FROM sync_pendencia p INDEXED BY sync_pendencia_grupo
              WHERE p.operacao_id = ?1 AND p.grupo_total > 0 AND p.tabela IN ('produto', 'tabela_preco')
              ORDER BY p.grupo_posicao LIMIT ?2",
        )?
        .query_map(params![op, PARTES_DE_UMA_FICHA], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    if partes.iter().any(|(tabela, ..)| tabela == "tabela_preco") {
        return Ok(Traz::Precos);
    }
    // Com duas peças (uma variação criada a partir de outra), a que importa é a nova.
    let peca = partes.iter().find(|(.., existe)| !existe).or(partes.first());
    if let Some((_, nome, existe)) = peca {
        let com_precos = !*existe
            || conn
                .prepare_cached(
                    "SELECT 1 FROM sync_pendencia INDEXED BY sync_pendencia_grupo
                      WHERE operacao_id = ?1 AND grupo_total > 0 AND tabela = 'produto_preco' LIMIT 1",
                )?
                .exists([op])?;
        return Ok(Traz::Peca { nome: nome.clone(), ja_existe: *existe, com_precos });
    }
    codigos_de_uma_peca(conn, op)
}

/// Sem a peça e sem uma tabela: se há um preço, são os preços; se só há códigos, são os de uma peça.
fn codigos_de_uma_peca(conn: &Connection, op: &str) -> Resultado<Traz> {
    let (precos, codigos, nome): (bool, bool, Option<String>) = conn
        .prepare_cached(
            "SELECT TOTAL(tabela = 'produto_preco') > 0, TOTAL(tabela IN ('produto_fornecedor', 'produto_gtin')) > 0,
                    MAX((SELECT nome FROM produto
                          WHERE id = CASE WHEN json_valid(dados) THEN json_extract(dados, '$.produto_id') END))
               FROM (SELECT tabela, dados FROM sync_pendencia INDEXED BY sync_pendencia_grupo
                      WHERE operacao_id = ?1 AND grupo_total > 0 ORDER BY grupo_posicao LIMIT ?2)",
        )?
        .query_row(params![op, PARTES_DE_UMA_FICHA], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?;
    Ok(if codigos && !precos { Traz::Codigos { nome: nome.unwrap_or_default() } } else { Traz::Precos })
}

/// O que a reserva da operação diz dela. (Ela não espera com as outras partes: já está no registro.)
fn pela_reserva(conn: &Connection, op: &str) -> Resultado<Option<Traz>> {
    let reserva: Option<(String, String)> = conn
        .prepare_cached(
            "SELECT json_extract(dados, '$.comando'), json_extract(dados, '$.id') FROM alteracao
              WHERE operacao_id = ?1 AND tabela = 'trabalho_conclusao' AND json_valid(dados) ORDER BY seq LIMIT 1",
        )?
        .query_row([op], |l| Ok((l.get(0)?, l.get(1)?)))
        .optional()?;
    let Some((comando, id)) = reserva else { return Ok(None) };
    let documento = crate::operacoes::documento_da_reserva(&id).unwrap_or_default();
    Ok(match comando.as_str() {
        "compra_lancar" | crate::operacoes::ESTORNAR_COMPRA => {
            let nota: Option<(String, String)> = conn
                .prepare_cached(
                    "SELECT COALESCE(c.numero, ''), COALESCE(p.nome, '')
                       FROM compra c LEFT JOIN pessoa p ON p.id = c.fornecedor_id WHERE c.id = ?1",
                )?
                .query_row([documento], |l| Ok((l.get(0)?, l.get(1)?)))
                .optional()?;
            let (numero, fornecedor) = nota.unwrap_or_default();
            Some(if comando == "compra_lancar" {
                Traz::Lancamento { numero, fornecedor }
            } else {
                Traz::Estorno { numero, fornecedor }
            })
        }
        "devolucao_gravar" | crate::operacoes::DESFAZER_DEVOLUCAO | crate::operacoes::CANCELAR_VENDA => {
            let venda: Option<(i64, String)> = conn
                .prepare_cached(
                    "SELECT numero, COALESCE(caixa_nome, '') FROM venda
                      WHERE id = COALESCE((SELECT venda_id FROM devolucao WHERE id = ?1), ?1)",
                )?
                .query_row([documento], |l| Ok((l.get(0)?, l.get(1)?)))
                .optional()?;
            let venda = venda.map_or(String::new(), |(numero, caixa)| match caixa.trim() {
                "" => format!("Nº {numero}"),
                caixa => format!("Nº {numero}, do {caixa}"),
            });
            Some(match comando.as_str() {
                "devolucao_gravar" => Traz::Devolucao { venda },
                crate::operacoes::DESFAZER_DEVOLUCAO => Traz::DevolucaoDesfeita { venda },
                _ => Traz::Cancelamento { venda },
            })
        }
        _ => None,
    })
}

fn nota_de_compra(conn: &Connection, op: &str) -> Resultado<Option<Traz>> {
    // Se só vieram itens (o desfazer do lote do XML solta os de uma nota em rascunho), a nota é a que já está aqui.
    let comeco: Vec<(String, String, String, bool)> = conn
        .prepare_cached(
            "SELECT p.tabela, COALESCE(CAST(json_extract(p.nota, '$.numero') AS TEXT), c.numero, ''),
                    COALESCE((SELECT nome FROM pessoa
                               WHERE id = COALESCE(json_extract(p.nota, '$.fornecedor_id'), c.fornecedor_id)), ''),
                    c.id IS NOT NULL
               FROM (SELECT tabela, grupo_posicao, CASE WHEN tabela = 'compra' AND json_valid(dados) THEN dados END AS nota,
                            CASE WHEN tabela = 'compra_item' AND json_valid(dados)
                                 THEN json_extract(dados, '$.compra_id') END AS do_item
                       FROM sync_pendencia INDEXED BY sync_pendencia_grupo
                      WHERE operacao_id = ?1 AND grupo_total > 0 ORDER BY grupo_posicao LIMIT ?2) AS p
               LEFT JOIN compra c ON c.id = COALESCE(p.do_item, json_extract(p.nota, '$.id'))
              ORDER BY p.grupo_posicao",
        )?
        .query_map(params![op, PARTES_DO_COMECO], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?
        .collect::<Result<_, _>>()?;
    let da_nota = comeco.iter().position(|(tabela, ..)| tabela == "compra");
    let achou = da_nota.or(comeco.iter().position(|(tabela, ..)| tabela == "compra_item"));
    Ok(achou.map(|i| Traz::Compra {
        numero: comeco[i].1.clone(),
        fornecedor: comeco[i].2.clone(),
        ja_existe: comeco[i].3,
    }))
}

pub(super) enum AvisoDaPeca {
    Guardada,
    Voltou(&'static str),
}

/// A ficha ainda está guardada ou a peça voltou sem parte do que veio com ela.
pub(super) fn da_peca_arquivada(conn: &Connection, id: &str, op: Option<&str>) -> Resultado<Option<AvisoDaPeca>> {
    let pecas: Vec<String> = match op {
        Some(op) => conn
            .prepare_cached(
                "SELECT DISTINCT chave FROM sync_pendencia INDEXED BY sync_pendencia_grupo
                  WHERE operacao_id = ?1 AND grupo_total > 0 AND grupo_total <= ?2 AND tabela = 'produto'",
            )?
            .query_map(params![op, PARTES_DE_UMA_FICHA], |l| l.get(0))?
            .collect::<Result<_, _>>()?,
        None => conn
            .prepare_cached(
                "SELECT chave FROM sync_pendencia
                  WHERE lado = 'recebida' AND par = '' AND alteracao_id = ?1 AND tabela = 'produto'",
            )?
            .query_map([id], |l| l.get(0))?
            .collect::<Result<_, _>>()?,
    };
    // Um preço da peça ?1 no registro (que nunca esteve aqui) ou, da que está, um que veio com ela e não chegou à ficha.
    let mut mudaram = conn.prepare_cached(
        "SELECT 1 FROM tabela_preco t
           JOIN alteracao a ON a.tabela = 'produto_preco' AND a.chave = json_array(json_extract(?1, '$[0]'), t.numero)
          WHERE NOT EXISTS (SELECT 1 FROM produto WHERE id = json_extract(?1, '$[0]'))
            AND NOT EXISTS (SELECT 1 FROM alteracao WHERE tabela = 'produto' AND chave = ?1) LIMIT 1",
    )?;
    let mut faltam = conn.prepare_cached(
        "SELECT COUNT(DISTINCT t.numero) FROM sync_pendencia p INDEXED BY sync_pendencia_grupo
           JOIN tabela_preco t ON p.chave = json_array(json_extract(?1, '$[0]'), t.numero)
          WHERE p.operacao_id = ?2 AND p.grupo_total > 0 AND p.tabela = 'produto_preco'
            AND p.lado = 'recebida' AND p.operacao = 'gravar' AND p.estado = 'arquivada_manual'
            AND NOT EXISTS (SELECT 1 FROM produto_preco x
                             WHERE x.produto_id = json_extract(?1, '$[0]') AND x.tabela = t.numero)",
    )?;
    // Outro movimento pode até dar o mesmo saldo. Confira a entrada pelo id dela.
    let mut estoque = conn.prepare_cached(
        "SELECT 1 FROM sync_pendencia p INDEXED BY sync_pendencia_grupo
          WHERE p.operacao_id = ?2 AND p.grupo_total > 0 AND p.tabela = 'estoque_movimento'
            AND p.lado = 'recebida' AND p.operacao = 'gravar' AND p.estado = 'arquivada_manual'
            AND CASE WHEN json_valid(p.dados) THEN json_extract(p.dados, '$.produto_id') END = json_extract(?1, '$[0]')
            AND NOT EXISTS (SELECT 1 FROM estoque_movimento m
                             WHERE m.id = CASE WHEN json_valid(p.chave) THEN json_extract(p.chave, '$[0]') END
                               AND m.produto_id = json_extract(?1, '$[0]')) LIMIT 1",
    )?;
    // A ficha arquivada entrou com a volta. Se era de outra estrutura, procure a versão feita sobre a inclusão.
    let mut voltou = conn.prepare_cached(
        "SELECT 1 FROM sync_pendencia p INDEXED BY sync_pendencia_grupo
          WHERE p.operacao_id = ?2 AND p.grupo_total > 0 AND p.lado = 'recebida' AND p.arquivada_motivo <> ''
            AND p.tabela = 'produto' AND p.chave = ?1 AND p.operacao = 'gravar'
            AND EXISTS (SELECT 1 FROM produto WHERE id = json_extract(?1, '$[0]'))
            AND (p.estado = 'resolvida' OR (p.base IS NULL AND EXISTS (
                SELECT 1 FROM alteracao a WHERE a.tabela = 'produto' AND a.chave = ?1 AND a.base = p.alteracao_id)))",
    )?;
    let mut aviso = None;
    for peca in pecas.iter().filter(|p| serde_json::from_str::<Vec<String>>(p).is_ok()) {
        if mudaram.exists([peca])? {
            aviso = Some(AvisoDaPeca::Guardada);
        }
        if op.is_none() || !voltou.exists(params![peca, op])? {
            continue;
        }
        let n: i64 = faltam.query_row(params![peca, op], |l| l.get(0))?;
        let texto = match (n, estoque.exists(params![peca, op])?) {
            (0, false) => continue,
            (1, false) => TEXTO_VOLTOU_SEM_UM_PRECO,
            (_, false) => "Esta peça já voltou, mas faltam preços. Confira os preços na ficha dela, em Peças.",
            (0, true) => "Esta peça já voltou, mas falta um movimento de estoque. Confira o estoque em Peças.",
            (1, true) => "Esta peça já voltou, mas faltam um preço e um movimento de estoque. Confira os preços e o estoque em Peças.",
            (_, true) => "Esta peça já voltou, mas faltam preços e um movimento de estoque. Confira os preços e o estoque em Peças.",
        };
        return Ok(Some(AvisoDaPeca::Voltou(texto)));
    }
    Ok(aviso)
}

impl Traz {
    /// O nome da mudança na lista.
    pub(super) fn nome(&self) -> &'static str {
        match self {
            Traz::Precos => MUDANCA_DE_PRECOS,
            Traz::Peca { com_precos: false, .. } => "Cadastro de peça",
            Traz::Peca { .. } => PECA_E_PRECOS,
            Traz::Codigos { .. } => CODIGOS_DE_UMA_PECA,
            Traz::Compra { .. } => NOTA_DE_COMPRA,
            Traz::Lancamento { .. } => LANCAMENTO,
            Traz::Devolucao { .. } => DEVOLUCAO,
            Traz::DevolucaoDesfeita { .. } => DEVOLUCAO_DESFEITA,
            Traz::Cancelamento { .. } => CANCELAMENTO,
            Traz::Estorno { .. } => ESTORNO,
        }
    }

    fn texto_da_parada(&self, por_que: PorQue) -> String {
        // O que ela é (com a vírgula que a frase pede), como as coisas ficaram aqui, e o que fazer se o resto não vem
        // (arquivar primeiro: o que chegar dela depois é arquivado também, e não entra por cima do que se fez à mão; menos
        // a devolução, o lançamento e o que os desfaz, que aconteceram na loja: esses entram, com um aviso se for em dobro).
        let (ela, como_ficou, o_que_fazer) = match self {
            Traz::Precos => {
                return match por_que {
                    PorQue::SaiuDaLoja => TEXTO_PAROU_SAIU_DA_LOJA,
                    PorQue::VoltouDeCopia => TEXTO_PAROU_VOLTOU_DE_COPIA,
                    PorQue::SemNoticia => TEXTO_PAROU_SEM_NOTICIA,
                }
                .to_string()
            }
            Traz::Peca { nome, ja_existe, com_precos } => {
                let nome = nome.trim();
                let peca = if nome.is_empty() { "uma peça".to_string() } else { format!("a peça \"{nome}\"") };
                let (como_ficou, o_que_fazer) = if *ja_existe {
                    (
                        "Aqui, a peça e os preços dela continuam como estavam.",
                        "confira a ficha dela em Peças: assim o que você acertar nela não muda mais tarde",
                    )
                } else {
                    (
                        "Ela ainda não foi cadastrada aqui.",
                        "cadastre-a em Peças, se for usar: assim ela não fica cadastrada duas vezes",
                    )
                };
                let ela = if *com_precos { format!("{peca}, com os preços dela,") } else { peca };
                (ela, como_ficou, o_que_fazer)
            }
            Traz::Codigos { nome } => {
                let da_peca = match nome.trim() {
                    "" => "os códigos de uma peça".to_string(),
                    n => format!("os códigos da peça \"{n}\""),
                };
                (
                    da_peca,
                    "Aqui, a peça continua como estava.",
                    "confira a ficha dela em Peças: assim o que você acertar nela não muda mais tarde",
                )
            }
            Traz::Compra { numero, fornecedor, ja_existe } => {
                let nota = nota_com_fornecedor("uma nota de compra", "a nota de compra", numero, fornecedor);
                let (como_ficou, o_que_fazer) = if *ja_existe {
                    ("Aqui, ela continua como estava.", "confira os itens dela em Compras")
                } else {
                    (
                        "Ela ainda não aparece em Compras aqui.",
                        "importe o XML dela em Compras: assim a nota não entra duas vezes",
                    )
                };
                (nota, como_ficou, o_que_fazer)
            }
            Traz::Lancamento { numero, fornecedor } => (
                nota_com_fornecedor(
                    "o lançamento de uma nota de compra",
                    "o lançamento da nota de compra",
                    numero,
                    fornecedor,
                ),
                "Aqui, o estoque, os preços e o A pagar continuam como estavam.",
                "lance-a em Compras",
            ),
            Traz::Devolucao { venda } => (
                match venda.as_str() {
                    "" => "uma devolução".to_string(),
                    v => format!("uma devolução da venda {v},"),
                },
                "Aqui, o estoque, os vales e a conta do cliente continuam como estavam.",
                "confira com o cliente o que ele já recebeu; se for o caso, faça a devolução aqui e recolha o vale-troca \
                 antigo",
            ),
            Traz::DevolucaoDesfeita { venda } => (
                match venda.as_str() {
                    "" => "a notícia de que uma devolução foi desfeita,".to_string(),
                    v => format!("a notícia de que foi desfeita uma devolução da venda {v},"),
                },
                "Aqui, ela ainda vale, e o estoque, os vales e a conta do cliente continuam como estavam.",
                "desfaça-a aqui também, em Trocas e devoluções",
            ),
            Traz::Cancelamento { venda } => (
                match venda.as_str() {
                    "" => "o cancelamento de uma venda".to_string(),
                    v => format!("o cancelamento da venda {v},"),
                },
                "Aqui, a venda ainda vale, e o estoque e a conta do cliente continuam como estavam.",
                "cancele a venda aqui também",
            ),
            Traz::Estorno { numero, fornecedor } => (
                nota_com_fornecedor(
                    "o estorno de uma nota de compra",
                    "o estorno da nota de compra",
                    numero,
                    fornecedor,
                ),
                "Aqui, a compra ainda está lançada, e o estoque e o A pagar continuam como estavam.",
                "estorne-a aqui também, em Compras",
            ),
        };
        let o_que_houve = match por_que {
            PorQue::SaiuDaLoja => format!("O caixa que mandava {ela} saiu da loja antes de mandar tudo."),
            PorQue::VoltouDeCopia => {
                format!("O caixa que mandava {ela} voltou de uma cópia de segurança, e o resto não vem mais.")
            }
            PorQue::SemNoticia => {
                format!("Este caixa estava recebendo {}, e o resto parou de chegar.", ela.trim_end_matches(','))
            }
        };
        let o_que_fazer = match por_que {
            PorQue::SemNoticia => format!(
                "Se o caixa que a mandava ainda está na loja, ligue-o: o resto chega sozinho. Se não está, arquive esta \
                 pendência primeiro e depois {o_que_fazer}."
            ),
            _ => format!("Arquive esta pendência primeiro e depois {o_que_fazer}."),
        };
        format!("{o_que_houve} {como_ficou} {o_que_fazer}")
    }
}

/// "a nota de compra 101, de Fulano," (com a vírgula que a frase pede).
fn nota_com_fornecedor(sem_numero: &str, com_numero: &str, numero: &str, fornecedor: &str) -> String {
    let nota = match numero.trim() {
        "" => sem_numero.to_string(),
        n => format!("{com_numero} {n}"),
    };
    match fornecedor.trim() {
        "" => nota,
        f => format!("{nota}, de {f},"),
    }
}
