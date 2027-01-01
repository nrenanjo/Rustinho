//! Os preços da peça nas tabelas de preço (0.9.20, projeto de peças e preços; decisão do proprietário de 20/12/2026).
//!
//! A regra: o lucro sugerido das tabelas vale para as peças e os serviços já cadastrados e para os novos. A única
//! exceção é quem teve um preço ou um lucro mudado à mão: nele as tabelas não mexem ("Acompanhar tabela principal"
//! desligado), até o gerente ligar de novo.
//!
//! - `produto_preco.protegido` = 1 em alguma linha: a peça não acompanha as tabelas.
//! - Preço vazio (NULL) = sem preço nesta tabela; nunca quer dizer zero (a venda usa o de sempre no lugar).
//! - Mudar um lucro sugerido, reaplicar uma tabela e voltar a acompanhar podem mudar preços já gravados: a pessoa confere
//!   uma prévia ([`Plano`]) e um gerente digita a senha. A gravação refaz o plano dentro da transação: se ele mudou
//!   desde a prévia, nada é gravado.
//!
//! Só este módulo grava na `produto_preco`. Ele não conhece a ficha da peça (`produtos`), as compras nem a troca de
//! dados: elas é que usam este.

use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::Digest;

use crate::config::{self, MudancaNoLucro};
use crate::dados::operacao_inteira;
use crate::erro::{Erro, Resultado};
use crate::{auditoria, numeros, texto};

/// Quantas tabelas de preço existem (1 = a principal, "Revenda").
pub const TABELAS: i64 = 5;
pub(crate) const MAX_PRECO: i64 = 10_000_000_000; // R$ 100 milhões

/// Os campos dos erros que a tela reconhece.
pub const CAMPO_PREVIA: &str = "previaPrecos";
pub const CAMPO_ESTADO: &str = "estadoPrecos";
pub const CAMPO_ACOMPANHA: &str = "acompanha";

pub const TEXTO_PRECOS_MUDARAM: &str =
    "Os preços desta peça mudaram enquanto a ficha estava aberta. Nada foi gravado: \
     confira os preços de agora e salve de novo.";
pub const TEXTO_CONFIRA_PARA_ACOMPANHAR: &str =
    "Para a peça voltar a acompanhar a tabela principal, confira antes os preços que mudam.";
pub const TEXTO_NAO_COMBINAM: &str =
    "O lucro e o preço desta tabela não combinam. Confira os dois antes de salvar. Nada foi gravado.";
pub const TEXTO_PREVIA_MUDOU: &str =
    "Os preços ou as tabelas mudaram depois da conferência. Nada foi gravado: confira de novo antes de confirmar.";
pub const TEXTO_CONFIRA_ANTES: &str = "Confira o que muda nos preços antes de confirmar.";
pub const TEXTO_SO_QUEM_VE: &str =
    "Só quem vê custos e lucros confere estes preços. Peça para um gerente entrar e confirmar.";
pub const TEXTO_UMA_POR_VEZ: &str =
    "São muitos preços para mudar de uma vez neste computador. Nada foi gravado: mude uma tabela por vez.";
pub const TEXTO_DEMOROU: &str =
    "A mudança dos preços demorou demais neste computador. Nada foi gravado: feche outros programas e tente de novo.";

/// Quanto a gravação de uma mudança nas tabelas pode levar; passou disso, nada é gravado.
pub const PRAZO: Duration = Duration::from_secs(5);

/// Quantas mudanças de preço a prévia mostra uma a uma (as contas são sempre de todas).
const MUDANCAS_NA_PREVIA: usize = 200;

// ---------------------------------------------------------------------------
// O que está gravado.
// ---------------------------------------------------------------------------

/// O preço de uma peça numa tabela, como está gravado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Preco {
    pub tabela: i64,
    /// Em centavos. Vazio = sem preço nesta tabela.
    pub preco: Option<i64>,
    /// O % de lucro sobre o custo (× 100).
    pub lucro: Option<i64>,
    /// Mudado à mão.
    pub protegido: bool,
    /// Sobe quando o gerente religa o acompanhamento.
    pub geracao: i64,
}

impl Preco {
    /// O preço que se pode cobrar. O zero de um cadastro antigo conta como sem preço.
    pub(crate) fn valor(&self) -> Option<i64> {
        self.preco.filter(|p| *p > 0)
    }
}

/// Os preços gravados da peça, na ordem das tabelas.
pub fn gravados(conn: &Connection, produto_id: &str) -> Resultado<Vec<Preco>> {
    let mut consulta = conn.prepare_cached(
        "SELECT tabela, preco, lucro, protegido, geracao FROM produto_preco WHERE produto_id = ?1 ORDER BY tabela",
    )?;
    let linhas = consulta.query_map([produto_id], |l| {
        Ok(Preco { tabela: l.get(0)?, preco: l.get(1)?, lucro: l.get(2)?, protegido: l.get(3)?, geracao: l.get(4)? })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// A peça teve algum preço ou lucro mudado à mão (não acompanha as tabelas)?
pub fn protegida(linhas: &[Preco]) -> bool {
    linhas.iter().any(|l| l.protegido)
}

/// Grava só as linhas que mudaram. Nenhuma linha é apagada: ficar sem preço numa tabela é gravar o preço vazio.
pub(crate) fn gravar(conn: &Connection, produto_id: &str, antes: &[Preco], depois: &[Preco]) -> Resultado<()> {
    for d in depois {
        match antes.iter().find(|a| a.tabela == d.tabela) {
            Some(a) if a == d => {}
            a => gravar_linha(conn, produto_id, a.is_some(), d)?,
        }
    }
    Ok(())
}

fn gravar_linha(conn: &Connection, produto_id: &str, existe: bool, l: &Preco) -> Resultado<()> {
    let sql = if existe {
        "UPDATE produto_preco SET preco = ?3, lucro = ?4, protegido = ?5, geracao = ?6 WHERE produto_id = ?1 AND tabela = ?2"
    } else {
        "INSERT INTO produto_preco (produto_id, tabela, preco, lucro, protegido, geracao) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"
    };
    conn.prepare_cached(sql)?.execute(params![produto_id, l.tabela, l.preco, l.lucro, l.protegido, l.geracao])?;
    Ok(())
}

/// Os preços de `de` na peça nova `para`, iguais (mais um tamanho ou cor): também se ela acompanha as tabelas.
pub(crate) fn copiar(conn: &Connection, de: &str, para: &str) -> Resultado<()> {
    let base = gravados(conn, de)?;
    let protegido = protegida(&base);
    let mut linhas: Vec<Preco> = base.iter().map(|l| Preco { protegido, geracao: 0, ..*l }).collect();
    let antes = gravados(conn, para)?;
    // O que a peça nova tem a mais do que a base fica vazio (a linha não se apaga).
    for t in 1..=TABELAS {
        let na_base = linhas.iter().any(|l| l.tabela == t);
        if !na_base && (protegido || antes.iter().any(|a| a.tabela == t)) {
            linhas.push(Preco { tabela: t, protegido, ..Default::default() });
        }
    }
    gravar(conn, para, &antes, &linhas)
}

/// A referência ao estado dos preços que a ficha mostrou: muda quando muda o custo, o tipo, o "preço na hora da venda"
/// ou qualquer linha. `com_custos` = false: para quem não vê custo e lucro (nem um resumo deles sai do núcleo).
pub(crate) fn estado(custo: i64, tipo: &str, preco_aberto: bool, linhas: &[Preco], com_custos: bool) -> String {
    let mut t = format!("{tipo}|{preco_aberto}");
    if com_custos {
        t.push_str(&format!("|{custo}"));
    }
    for l in linhas {
        t.push_str(&format!("|{},{:?},{},{}", l.tabela, l.preco, l.protegido, l.geracao));
        if com_custos {
            t.push_str(&format!(",{:?}", l.lucro));
        }
    }
    format!("{}{}", if com_custos { PREFIXO_COM_CUSTOS } else { "v" }, resumo_de(&t))
}

const PREFIXO_COM_CUSTOS: &str = "c";

/// A referência é de uma ficha que mostrava custo e lucro?
pub(crate) fn estado_com_custos(referencia: &str) -> bool {
    referencia.starts_with(PREFIXO_COM_CUSTOS)
}

fn resumo_de(t: &str) -> String {
    sha2::Sha256::digest(t.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

// ---------------------------------------------------------------------------
// A ficha da peça: o que foi digitado e o que fica gravado.
// ---------------------------------------------------------------------------

/// O que a pessoa digitou numa linha da ficha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Digitado {
    Nada,
    Preco,
    Lucro,
}

/// Uma linha de preço como a ficha mandou, já lida.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LinhaDaFicha {
    pub tabela: i64,
    pub preco: Option<i64>,
    pub lucro: Option<i64>,
    /// `None`: a tela não disse o que foi digitado (é visto pela diferença com o gravado).
    pub digitado: Option<Digitado>,
}

/// A edição dos preços de uma peça, para [`Edicao::resolver`].
#[derive(Debug, Default)]
pub(crate) struct Edicao {
    pub nova: bool,
    pub servico: bool,
    pub custo_antes: i64,
    pub custo: i64,
    pub gravados: Vec<Preco>,
    pub linhas: Vec<LinhaDaFicha>,
    /// O lucro sugerido para o tipo da peça, por tabela.
    pub sugestoes: BTreeMap<i64, i64>,
    /// O do outro tipo. A ficha nova vem preenchida com o das peças, e a pessoa pode trocar para serviço depois.
    pub sugestoes_do_outro_tipo: BTreeMap<i64, i64>,
    /// O interruptor "Acompanhar tabela principal"; `None` = a tela não mostra.
    pub acompanha: Option<bool>,
    /// A referência que a ficha mandou ainda é a de agora? `None` = não mandou.
    pub estado_confere: Option<bool>,
}

/// Como uma linha fica: (preço, lucro, foi digitada).
type Resolvida = (Option<i64>, Option<i64>, bool);

impl Edicao {
    /// Os preços que ficam gravados. Digitar um preço ou um lucro (também o mesmo valor de novo) protege as cinco
    /// linhas; só a digitada muda de valor. Sem nada digitado, a peça segue o que já era.
    pub(crate) fn resolver(&self) -> Resultado<Vec<Preco>> {
        let mudaram = || Erro::campo(CAMPO_ESTADO, TEXTO_PRECOS_MUDARAM);
        let vencida = self.estado_confere == Some(false);
        let protegida_antes = protegida(&self.gravados);
        if vencida && !self.nova {
            // A ficha é de antes: só passa se não pede nada nos preços.
            let desligar = self.acompanha == Some(false) && !protegida_antes;
            if self.custo != self.custo_antes || desligar || self.linhas.iter().any(|l| self.pede_algo(l)) {
                return Err(mudaram());
            }
            return Ok(self.gravados.clone());
        }
        let mut digitou = false;
        let mut linhas = Vec::new();
        for tabela in 1..=TABELAS {
            let gravada = self.gravados.iter().find(|g| g.tabela == tabela).copied();
            let da_ficha = self.linhas.iter().find(|l| l.tabela == tabela);
            let (preco, lucro, tocou) = match da_ficha {
                None => {
                    let (p, l) = self.sem_mexer(gravada);
                    (p, l, false)
                }
                Some(f) if self.nova => self.linha_nova(f)?,
                Some(f) => self.linha_existente(f, gravada)?,
            };
            if gravada.map(|g| g.preco) != Some(preco) {
                conferir_preco(tabela, preco)?;
            }
            digitou |= tocou;
            linhas.push((tabela, gravada, preco, lucro));
        }
        if !digitou && self.acompanha == Some(true) && protegida_antes {
            // Voltar a acompanhar muda preços: tem a prévia e a senha próprias (`precos_aplicar`).
            return Err(Erro::campo(CAMPO_ACOMPANHA, TEXTO_CONFIRA_PARA_ACOMPANHAR));
        }
        // Protege (ou uniformiza) as cinco só quando a pessoa mexeu nisto agora: salvar outra coisa da peça não muda
        // nenhuma linha de preço.
        let proteger = digitou || (self.acompanha == Some(false) && !protegida_antes);
        let geracao = self.gravados.iter().map(|g| g.geracao).max().unwrap_or(0);
        Ok(linhas
            .into_iter()
            .filter(|(_, g, preco, lucro)| proteger || g.is_some() || preco.is_some() || lucro.is_some())
            .map(|(tabela, g, preco, lucro)| Preco {
                tabela,
                preco,
                lucro,
                protegido: proteger || g.is_some_and(|g| g.protegido),
                geracao: g.map_or(geracao, |g| g.geracao),
            })
            .collect())
    }

    /// Numa ficha vencida: esta linha traz alguma coisa que não é o que está gravado?
    fn pede_algo(&self, f: &LinhaDaFicha) -> bool {
        match f.digitado {
            Some(d) => d != Digitado::Nada,
            None => {
                let g = self.gravados.iter().find(|g| g.tabela == f.tabela);
                f.preco != g.and_then(|g| g.preco) || (f.lucro.is_some() && f.lucro != g.and_then(|g| g.lucro))
            }
        }
    }

    /// O preço que este lucro dá com o custo da ficha (sem custo, não há).
    fn pelo_lucro(&self, lucro: i64) -> Option<i64> {
        (self.custo > 0).then(|| numeros::preco_por_lucro(self.custo, lucro))
    }

    /// Digitou o preço: o lucro é o que ele dá sobre o custo.
    fn digitou_preco(&self, preco: Option<i64>) -> Resolvida {
        (preco, preco.and_then(|p| numeros::lucro_por_preco(self.custo, p)), true)
    }

    /// Digitou o lucro: fica o percentual escrito, e o preço é calculado uma vez só. Sem custo, o preço fica o da
    /// ficha. Um preço na ficha que não é o do lucro é recusado: o que fica gravado é sempre o que a pessoa viu.
    fn digitou_lucro(&self, f: &LinhaDaFicha) -> Resultado<Resolvida> {
        let Some(lucro) = f.lucro else { return Ok(self.digitou_preco(f.preco)) };
        let campo = format!("lucro{}", f.tabela);
        match self.pelo_lucro(lucro) {
            Some(calculado) if f.preco.is_some_and(|p| p != calculado) => Err(Erro::campo(&campo, TEXTO_NAO_COMBINAM)),
            Some(calculado) => Ok((Some(calculado), Some(lucro), true)),
            None if !(0..=1_000_000).contains(&lucro) => {
                Err(Erro::campo(&campo, "Use um percentual entre 0 e 10.000."))
            }
            None => Ok((f.preco, Some(lucro), true)),
        }
    }

    /// A linha em que ninguém mexeu: fica igual; se o custo mudou, o lucro fica e o preço é refeito (como na tela).
    fn sem_mexer(&self, g: Option<Preco>) -> (Option<i64>, Option<i64>) {
        let (preco, lucro) = g.map_or((None, None), |g| (g.preco, g.lucro));
        if self.custo == self.custo_antes {
            return (preco, lucro);
        }
        match (preco, lucro) {
            (_, Some(l)) if self.custo > 0 => (self.pelo_lucro(l), Some(l)),
            (Some(p), _) => (Some(p), numeros::lucro_por_preco(self.custo, p)),
            sem_preco => sem_preco,
        }
    }

    fn linha_nova(&self, f: &LinhaDaFicha) -> Resultado<Resolvida> {
        // O lucro com que a ficha veio preenchida: sempre o das peças. Num serviço, o das peças ou o dos serviços conta
        // como sugerido; numa peça, o dos serviços só pode ter sido escrito à mão.
        let preenchido = if self.servico { &self.sugestoes_do_outro_tipo } else { &self.sugestoes }.get(&f.tabela);
        let sugerido = |l: i64| self.sugestoes.get(&f.tabela) == Some(&l) || preenchido == Some(&l);
        let apagou = preenchido.is_some() && self.sugestoes.contains_key(&f.tabela);
        // O preço da ficha é o deste lucro?
        let do_lucro = |l: i64| self.pelo_lucro(l).filter(|p| f.preco.is_none_or(|x| x == *p));
        Ok(match f.digitado {
            Some(Digitado::Preco) => self.digitou_preco(f.preco),
            Some(Digitado::Lucro) => self.digitou_lucro(f)?,
            // A tela diz que ninguém digitou: vale se o preço é o do lucro que ela preencheu. Um preço que não é ele só
            // pode ter sido digitado.
            Some(Digitado::Nada) => match (f.preco, f.lucro) {
                (None, None) => (None, None, false),
                (None, Some(_)) if self.custo <= 0 => (None, None, false),
                (_, Some(l)) if do_lucro(l).is_some() => (do_lucro(l), Some(l), false),
                (p, _) => self.digitou_preco(p),
            },
            None => match (f.preco, f.lucro) {
                // Apagou o lucro que veio preenchido, e a tabela tem um para este tipo: não quer preço nesta tabela.
                (None, None) => (None, None, self.custo > 0 && apagou),
                (None, Some(l)) if self.custo <= 0 && sugerido(l) => (None, None, false),
                (_, Some(l)) if do_lucro(l).is_some() => (do_lucro(l), Some(l), !sugerido(l)),
                (None, Some(_)) => self.digitou_lucro(f)?,
                // Sem custo, o lucro escrito à mão fica guardado ao lado do preço.
                (_, Some(l)) if self.custo <= 0 && !sugerido(l) => self.digitou_lucro(f)?,
                (p, _) => self.digitou_preco(p),
            },
        })
    }

    fn linha_existente(&self, f: &LinhaDaFicha, g: Option<Preco>) -> Resultado<Resolvida> {
        let (preco, lucro) = g.map_or((None, None), |g| (g.preco, g.lucro));
        let mesmo_custo = self.custo == self.custo_antes;
        let (segue_preco, segue_lucro) = self.sem_mexer(g);
        match f.digitado {
            // Escrever o mesmo preço, ou o mesmo lucro, de novo não refaz a conta: nada muda por arredondamento.
            Some(Digitado::Preco) if mesmo_custo && f.preco == preco => return Ok((preco, lucro, true)),
            Some(Digitado::Lucro)
                if mesmo_custo
                    && preco.is_some()
                    && lucro.is_some()
                    && f.lucro == lucro
                    && (f.preco.is_none() || f.preco == preco) =>
            {
                return Ok((preco, lucro, true))
            }
            Some(Digitado::Preco) => return Ok(self.digitou_preco(f.preco)),
            Some(Digitado::Lucro) => return self.digitou_lucro(f),
            Some(Digitado::Nada)
                if (f.preco.is_none() || f.preco == segue_preco)
                    && (f.lucro.is_none() || f.lucro == segue_lucro || f.lucro == lucro) =>
            {
                return Ok((segue_preco, segue_lucro, false))
            }
            // A tela diz que ninguém digitou e mostra outro valor: ele não some nem entra sem a pessoa conferir.
            Some(Digitado::Nada) => {
                return Err(Erro::campo(&format!("preco{}", f.tabela), TEXTO_NAO_COMBINAM));
            }
            None => {}
        }
        // A tela não disse o que foi digitado: é o que está diferente do gravado.
        let lucro_igual = f.lucro.is_none() || f.lucro == lucro;
        if mesmo_custo && f.preco == preco {
            return if lucro_igual { Ok((preco, lucro, false)) } else { self.digitou_lucro(f) };
        }
        if !mesmo_custo {
            let lucro_da_ficha = if self.custo > 0 { segue_lucro } else { lucro };
            let igual = f.lucro.is_none() || f.lucro == lucro_da_ficha;
            if igual && (f.preco == segue_preco || f.preco.is_none()) {
                return Ok((segue_preco, segue_lucro, false));
            }
            if f.preco == preco && lucro_igual {
                // Só o custo foi mandado diferente: o preço que a pessoa viu fica, com o lucro refeito.
                return Ok((preco, preco.and_then(|p| numeros::lucro_por_preco(self.custo, p)), false));
            }
        }
        match f.lucro {
            Some(l) if f.preco.is_none() || self.pelo_lucro(l) == f.preco => self.digitou_lucro(f),
            Some(_) if self.custo <= 0 && f.preco == preco && !lucro_igual => self.digitou_lucro(f),
            _ => Ok(self.digitou_preco(f.preco)),
        }
    }
}

fn conferir_preco(tabela: i64, preco: Option<i64>) -> Resultado<()> {
    let campo = format!("preco{tabela}");
    match preco {
        Some(v) if v <= 0 => Err(Erro::campo(&campo, "O preço precisa ser maior que zero.")),
        Some(v) if v > MAX_PRECO => Err(Erro::campo(&campo, "Preço alto demais.")),
        _ => Ok(()),
    }
}

// ---------------------------------------------------------------------------
// A compra: o custo mudou.
// ---------------------------------------------------------------------------

/// O preço que este lucro dá com este custo. Vazio quando a conta não dá um preço que se possa cobrar (um lucro muito
/// negativo pode dar zero).
pub(crate) fn preco_do_lucro(custo: i64, lucro: i64) -> Option<i64> {
    Some(numeros::preco_por_lucro(custo, lucro)).filter(|p| (1..=MAX_PRECO).contains(p))
}

/// O preço com que nasce, numa tabela, a peça que vem de uma nota. Vazio = a tabela não tem lucro sugerido, ou a nota não
/// trouxe o custo (bonificação).
pub(crate) fn da_nota(custo: i64, sugestao: Option<i64>) -> Option<i64> {
    sugestao.filter(|_| custo > 0).and_then(|lucro| preco_do_lucro(custo, lucro))
}

/// A compra atualiza os preços: cada tabela com lucro gravado passa a ter o preço dele com o custo novo, também na
/// peça com preço mudado à mão (o lucro que a pessoa escreveu continua). Se a conta não dá um preço válido, o de agora
/// fica, com o lucro do custo novo. Devolve as frases do que mudou de preço.
pub(crate) fn refazer_pelo_custo(
    conn: &Connection,
    produto_id: &str,
    custo: i64,
    tabelas: &[config::TabelaPreco],
) -> Resultado<Vec<String>> {
    let mut frases = Vec::new();
    for l in gravados(conn, produto_id)? {
        let Some(lucro) = l.lucro else { continue };
        let Some(novo) = preco_do_lucro(custo, lucro) else {
            manter_linha(conn, produto_id, custo, &l)?;
            continue;
        };
        if Some(novo) != l.preco {
            gravar_linha(conn, produto_id, true, &Preco { preco: Some(novo), ..l })?;
            frases.push(frase_do_preco(&nome_da_tabela(tabelas, l.tabela), l.valor(), Some(novo)));
        }
    }
    Ok(frases)
}

/// A compra atualiza os preços e o custo é o mesmo: o preço que já existe não é refeito (a conta mudaria os centavos de
/// um preço escrito à mão). Só a tabela com lucro e ainda sem preço, de uma peça que não tinha custo, ganha o dela.
pub(crate) fn completar_sem_preco(
    conn: &Connection,
    produto_id: &str,
    custo: i64,
    tabelas: &[config::TabelaPreco],
) -> Resultado<Vec<String>> {
    let mut frases = Vec::new();
    for l in gravados(conn, produto_id)?.into_iter().filter(|l| l.valor().is_none()) {
        let Some(novo) = l.lucro.and_then(|lucro| preco_do_lucro(custo, lucro)) else { continue };
        gravar_linha(conn, produto_id, true, &Preco { preco: Some(novo), ..l })?;
        frases.push(frase_do_preco(&nome_da_tabela(tabelas, l.tabela), None, Some(novo)));
    }
    Ok(frases)
}

/// A compra muda o custo e os preços ficam: o lucro gravado passa a ser o do preço sobre o custo novo (D-15: a mesma
/// conta do cadastro). Sem preço na tabela, o lucro escrito à mão continua.
pub(crate) fn manter_com_custo_novo(conn: &Connection, produto_id: &str, custo: i64) -> Resultado<()> {
    for l in gravados(conn, produto_id)? {
        manter_linha(conn, produto_id, custo, &l)?;
    }
    Ok(())
}

fn manter_linha(conn: &Connection, produto_id: &str, custo: i64, l: &Preco) -> Resultado<()> {
    let Some(preco) = l.valor() else { return Ok(()) };
    let lucro = numeros::lucro_por_preco(custo, preco);
    if lucro != l.lucro {
        gravar_linha(conn, produto_id, true, &Preco { lucro, ..*l })?;
    }
    Ok(())
}

fn nome_da_tabela(tabelas: &[config::TabelaPreco], numero: i64) -> String {
    tabelas.iter().find(|t| t.numero == numero).map(|t| t.nome.clone()).unwrap_or_else(|| format!("Tabela {numero}"))
}

fn dinheiro(v: Option<i64>) -> String {
    v.map(numeros::escrever_dinheiro).unwrap_or_else(|| "—".into())
}

fn frase_do_preco(tabela: &str, antes: Option<i64>, depois: Option<i64>) -> String {
    format!("Preço {tabela}: {} → {}", dinheiro(antes), dinheiro(depois))
}

/// A frase do lucro de uma tabela no histórico. Começa com "Lucro": quem não vê custos não a recebe (D-09).
pub(crate) fn frase_do_lucro(tabela: &str, antes: Option<i64>, depois: Option<i64>) -> String {
    let escrito = |v: Option<i64>| v.map(|v| format!("{}%", numeros::escrever_percentual(v))).unwrap_or("—".into());
    format!("Lucro {tabela}: {} → {}", escrito(antes), escrito(depois))
}

// ---------------------------------------------------------------------------
// As tabelas aplicadas às peças: o plano, a prévia e a gravação.
// ---------------------------------------------------------------------------

/// O que a pessoa pediu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alcance {
    /// Mudar o lucro sugerido (Configurações › Vendas): grava junto com as configurações.
    Mudar,
    /// "Reaplicar a tabela": o lucro sugerido de agora, em quem acompanha.
    Reaplicar,
    /// A peça volta a acompanhar a tabela principal.
    Acompanhar(String),
}

/// Quem ficou de fora, e por quê.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeFora {
    pub mudadas_a_mao: i64,
    pub preco_aberto: i64,
    pub sem_custo: i64,
    pub juntadas: i64,
    pub apagadas: i64,
    pub acima_do_limite: i64,
}

#[derive(Debug, Clone)]
struct Mudanca {
    produto_id: String,
    antes: Option<Preco>,
    depois: Preco,
}

impl Mudanca {
    fn muda_o_preco(&self) -> bool {
        self.antes.and_then(|a| a.preco) != self.depois.preco
    }

    fn muda_o_lucro(&self) -> bool {
        self.antes.and_then(|a| a.lucro) != self.depois.lucro
    }
}

/// O que uma mudança nas tabelas faz com os preços gravados. Só lido: gravar é [`Plano::gravar`].
#[derive(Debug, Clone)]
pub struct Plano {
    alcance: Alcance,
    /// Cada lucro sugerido que vale (antes e depois; iguais ao reaplicar e ao voltar a acompanhar).
    lucros: Vec<MudancaNoLucro>,
    pub examinadas: i64,
    pub de_fora: DeFora,
    mudancas: Vec<Mudanca>,
    /// O carimbo, calculado uma vez, depois do plano pronto ([`Plano::carimbo`]).
    carimbo: OnceCell<String>,
}

/// Uma peça como o plano a vê.
struct Alvo {
    id: String,
    custo: i64,
    servico: bool,
    preco_aberto: bool,
    apagada: bool,
    juntada: bool,
}

const SQL_ALVO: &str = "SELECT p.id, p.custo, p.tipo = 'servico', p.preco_aberto,
        EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id),
        EXISTS (SELECT 1 FROM produto_juncao j WHERE j.produto_id = p.id)
   FROM produto p";

fn ler_alvo(l: &rusqlite::Row) -> rusqlite::Result<Alvo> {
    Ok(Alvo {
        id: l.get(0)?,
        custo: l.get(1)?,
        servico: l.get(2)?,
        preco_aberto: l.get(3)?,
        apagada: l.get(4)?,
        juntada: l.get(5)?,
    })
}

impl DeFora {
    /// Conta a peça que não recebe preço da tabela. `true` = ficou de fora.
    fn contar(&mut self, a: &Alvo, protegida: bool) -> bool {
        let motivo = if a.apagada {
            &mut self.apagadas
        } else if a.juntada {
            &mut self.juntadas
        } else if protegida {
            &mut self.mudadas_a_mao
        } else if a.preco_aberto {
            &mut self.preco_aberto
        } else if a.custo <= 0 {
            &mut self.sem_custo
        } else {
            return false;
        };
        *motivo += 1;
        true
    }
}

impl Plano {
    /// O plano de mudar os lucros sugeridos (`lucros` vem de `config::mudancas_nos_lucros`).
    pub fn mudar(conn: &Connection, lucros: Vec<MudancaNoLucro>) -> Resultado<Plano> {
        Plano::das_tabelas(conn, Alcance::Mudar, lucros)
    }

    /// O plano de reaplicar uma tabela, para as peças ou para os serviços.
    pub fn reaplicar(conn: &Connection, tabela: i64, servico: bool) -> Resultado<Plano> {
        let tabelas = config::tabelas_preco(conn)?;
        let t = tabelas
            .iter()
            .find(|t| t.numero == tabela)
            .ok_or_else(|| Erro::validacao("Escolha uma tabela de preço."))?;
        let lucro = t.sugestao(servico).ok_or_else(|| {
            Erro::validacao(format!("A tabela {} não tem lucro sugerido. Informe o lucro antes de reaplicar.", t.nome))
        })?;
        let lucros = vec![MudancaNoLucro {
            numero: tabela,
            nome: t.nome.clone(),
            servico,
            antes: Some(lucro),
            depois: Some(lucro),
        }];
        Plano::das_tabelas(conn, Alcance::Reaplicar, lucros)
    }

    fn das_tabelas(conn: &Connection, alcance: Alcance, lucros: Vec<MudancaNoLucro>) -> Resultado<Plano> {
        let mut plano = Plano {
            alcance,
            lucros,
            examinadas: 0,
            de_fora: DeFora::default(),
            mudancas: Vec::new(),
            carimbo: OnceCell::new(),
        };
        // Tirar a sugestão não muda preço nenhum: os gravados ficam.
        let valem: Vec<(i64, bool, i64)> =
            plano.lucros.iter().filter_map(|m| m.depois.map(|l| (m.numero, m.servico, l))).collect();
        if valem.is_empty() {
            return Ok(plano);
        }
        let mut por_peca: BTreeMap<String, Vec<Preco>> = BTreeMap::new();
        let mut consulta =
            conn.prepare("SELECT produto_id, tabela, preco, lucro, protegido, geracao FROM produto_preco")?;
        let linhas = consulta.query_map([], |l| {
            Ok((
                l.get::<_, String>(0)?,
                Preco {
                    tabela: l.get(1)?,
                    preco: l.get(2)?,
                    lucro: l.get(3)?,
                    protegido: l.get(4)?,
                    geracao: l.get(5)?,
                },
            ))
        })?;
        for l in linhas {
            let (id, preco) = l?;
            por_peca.entry(id).or_default().push(preco);
        }
        let mut consulta = conn.prepare(&format!("{SQL_ALVO} ORDER BY p.id"))?;
        for a in consulta.query_map([], ler_alvo)? {
            let a = a?;
            if !valem.iter().any(|(_, servico, _)| *servico == a.servico) {
                continue;
            }
            plano.examinadas += 1;
            let gravados = por_peca.get(&a.id).map(Vec::as_slice).unwrap_or_default();
            if plano.de_fora.contar(&a, protegida(gravados)) {
                continue;
            }
            let geracao = gravados.iter().map(|g| g.geracao).max().unwrap_or(0);
            for (tabela, _, lucro) in valem.iter().filter(|(_, servico, _)| *servico == a.servico) {
                let antes = gravados.iter().find(|g| g.tabela == *tabela).copied();
                plano.anotar(&a, antes, *tabela, Some(*lucro), antes.map_or(geracao, |g| g.geracao));
            }
        }
        Ok(plano)
    }

    /// O plano de uma peça voltar a acompanhar a tabela principal: as cinco linhas perdem a marca, com uma geração
    /// acima da maior da peça, e recebem o preço das tabelas que têm lucro sugerido (se ela tem custo e não é de preço
    /// na hora da venda). As outras ficam com o preço que têm.
    pub fn acompanhar(conn: &Connection, produto_id: &str) -> Resultado<Plano> {
        let a = conn
            .query_row(&format!("{SQL_ALVO} WHERE p.id = ?1"), [produto_id], ler_alvo)
            .optional()?
            .filter(|a| !a.apagada)
            .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;
        let gravados = gravados(conn, produto_id)?;
        if !protegida(&gravados) {
            return Err(Erro::campo(CAMPO_ACOMPANHA, "Esta peça já acompanha a tabela principal."));
        }
        let tabelas = config::tabelas_preco(conn)?;
        let mut plano = Plano {
            alcance: Alcance::Acompanhar(produto_id.to_string()),
            lucros: Vec::new(),
            examinadas: 1,
            de_fora: DeFora::default(),
            mudancas: Vec::new(),
            carimbo: OnceCell::new(),
        };
        let fora = plano.de_fora.contar(&a, false);
        // Acima da maior conhecida, também a que chegou de outro caixa e perdeu: a proteção de antes não volta a valer.
        let geracao = operacao_inteira::geracao_dos_precos(conn, produto_id)? + 1;
        for t in &tabelas {
            let sugestao = t.sugestao(a.servico);
            if sugestao.is_some() {
                plano.lucros.push(MudancaNoLucro {
                    numero: t.numero,
                    nome: t.nome.clone(),
                    servico: a.servico,
                    antes: sugestao,
                    depois: sugestao,
                });
            }
            let antes = gravados.iter().find(|g| g.tabela == t.numero).copied();
            plano.anotar(&a, antes, t.numero, sugestao.filter(|_| !fora), geracao);
        }
        Ok(plano)
    }

    /// Uma linha do plano. `lucro` vazio = o preço e o lucro ficam. A linha que já está assim não entra; a que dá o
    /// mesmo preço com outro lucro entra (o lucro gravado passa a ser o da tabela).
    fn anotar(&mut self, a: &Alvo, antes: Option<Preco>, tabela: i64, lucro: Option<i64>, geracao: i64) {
        let atual = antes.unwrap_or(Preco { tabela, ..Default::default() });
        let mut depois = Preco { protegido: false, geracao, ..atual };
        if let Some(l) = lucro {
            match preco_do_lucro(a.custo, l) {
                Some(preco) => {
                    depois.preco = Some(preco);
                    depois.lucro = Some(l);
                }
                None => self.de_fora.acima_do_limite += 1,
            }
        }
        let religar = matches!(self.alcance, Alcance::Acompanhar(_));
        if antes != Some(depois) && (religar || depois != atual) {
            self.mudancas.push(Mudanca { produto_id: a.id.clone(), antes, depois });
        }
    }

    /// O plano grava alguma coisa nos preços?
    pub fn grava_algo(&self) -> bool {
        !self.mudancas.is_empty()
    }

    /// O plano precisa da prévia conferida e da senha de um gerente? Mudar um lucro sugerido, sempre (mesmo quando
    /// nenhum preço gravado muda: a pessoa vê quem ficou de fora). Os outros, se gravam alguma coisa.
    pub fn precisa_confirmar(&self) -> bool {
        self.grava_algo() || (self.alcance == Alcance::Mudar && !self.lucros.is_empty())
    }

    /// Quantas peças têm alguma linha gravada.
    fn alcancadas(&self) -> usize {
        self.por_peca().len()
    }

    fn por_peca(&self) -> BTreeMap<&str, Vec<&Mudanca>> {
        let mut m: BTreeMap<&str, Vec<&Mudanca>> = BTreeMap::new();
        for x in &self.mudancas {
            m.entry(&x.produto_id).or_default().push(x);
        }
        m
    }

    /// O carimbo da prévia: o plano inteiro (os percentuais, quem fica de fora e cada linha, antes e depois). Se
    /// qualquer coisa dele mudar entre a prévia e a gravação, o carimbo é outro.
    pub fn carimbo(&self) -> &str {
        self.carimbo.get_or_init(|| {
            let mut t = format!("{:?}|{:?}|{}|{:?}", self.alcance, self.lucros, self.examinadas, self.de_fora);
            for m in &self.mudancas {
                t.push_str(&format!("|{},{:?},{:?}", m.produto_id, m.antes, m.depois));
            }
            resumo_de(&t)
        })
    }

    /// A gravação só segue com a prévia deste mesmo plano.
    pub fn conferir_previa(&self, previa: &str) -> Resultado<()> {
        if previa.trim().is_empty() {
            let texto = match self.alcancadas() {
                0 => TEXTO_CONFIRA_ANTES.to_string(),
                n => format!(
                    "Esta mudança também vale para {n} {} no cadastro. Confira os preços antes de confirmar.",
                    self.nome(n as i64)
                ),
            };
            return Err(Erro::campo(CAMPO_PREVIA, texto));
        }
        if previa.trim() != self.carimbo() {
            return Err(Erro::campo(CAMPO_PREVIA, TEXTO_PREVIA_MUDOU));
        }
        Ok(())
    }

    /// "peça", "peças", "serviço"... conforme o que a mudança alcança.
    fn nome(&self, n: i64) -> &'static str {
        let servico = self.lucros.iter().any(|l| l.servico);
        let peca = self.lucros.iter().any(|l| !l.servico);
        match (peca, servico, n == 1) {
            (true, true, true) => "peça ou serviço que já está",
            (true, true, false) => "peças e serviços que já estão",
            (false, true, true) => "serviço que já está",
            (false, true, false) => "serviços que já estão",
            (_, _, true) => "peça que já está",
            (_, _, false) => "peças que já estão",
        }
    }

    /// A prévia para a tela (só para quem vê custos).
    pub fn para_a_tela(&self, conn: &Connection) -> Resultado<Value> {
        let tabelas = config::tabelas_preco(conn)?;
        let com_preco: Vec<&Mudanca> = self.mudancas.iter().filter(|m| m.muda_o_preco()).collect();
        let pecas_com_preco: std::collections::BTreeSet<&str> =
            com_preco.iter().map(|m| m.produto_id.as_str()).collect();
        let mut nomes = BTreeMap::new();
        if !pecas_com_preco.is_empty() {
            let mut consulta =
                conn.prepare("SELECT id, codigo, nome FROM produto WHERE id IN (SELECT value FROM json_each(?1))")?;
            let linhas = consulta.query_map([serde_json::to_string(&pecas_com_preco)?], |l| {
                let nome: String = l.get(2)?;
                Ok((l.get::<_, String>(0)?, (texto::normalizar(&nome), l.get::<_, String>(1)?, nome)))
            })?;
            for linha in linhas {
                let (id, ficha) = linha?;
                nomes.insert(id, ficha);
            }
        }
        let mut lista = Vec::with_capacity(com_preco.len());
        for m in &com_preco {
            let (chave, codigo, nome) = nomes.get(&m.produto_id).ok_or(rusqlite::Error::QueryReturnedNoRows)?;
            lista.push((chave, codigo, nome, *m));
        }
        lista.sort_by(|a, b| (a.0, a.1, a.3.depois.tabela).cmp(&(b.0, b.1, b.3.depois.tabela)));
        lista.truncate(MUDANCAS_NA_PREVIA);
        let percentual = |v: Option<i64>| v.map(numeros::escrever_percentual).unwrap_or_default();
        let valor = |v: Option<i64>| v.map(numeros::escrever_dinheiro).unwrap_or_default();
        Ok(json!({
            "previa": self.carimbo(),
            "precisaConfirmar": self.precisa_confirmar(),
            "lucros": self.lucros.iter().map(|l| json!({
                "tabela": l.numero, "nome": l.nome, "servico": l.servico,
                "antes": percentual(l.antes), "depois": percentual(l.depois),
            })).collect::<Vec<_>>(),
            "examinadas": self.examinadas,
            "alcancadas": self.alcancadas(),
            "pecasComPrecoNovo": pecas_com_preco.len(),
            "precosNovos": com_preco.len(),
            "deFora": self.de_fora,
            "mudancas": lista.iter().map(|(_, codigo, nome, m)| json!({
                "produtoId": m.produto_id, "codigo": codigo, "nome": nome, "tabela": m.depois.tabela,
                "nomeTabela": nome_da_tabela(&tabelas, m.depois.tabela),
                "antes": valor(m.antes.and_then(|a| a.preco)), "depois": valor(m.depois.preco),
            })).collect::<Vec<_>>(),
        }))
    }

    /// Grava o plano (a transação é de quem chama) com a auditoria: uma linha na história de cada peça e uma da regra.
    /// `comecou`: quando a operação começou; passou do `prazo`, erro (quem chama desfaz tudo).
    pub fn gravar(
        &self,
        conn: &Connection,
        dispositivo: &str,
        usuario_id: &str,
        comecou: Instant,
        prazo: Duration,
    ) -> Resultado<()> {
        let no_prazo = || {
            if comecou.elapsed() <= prazo {
                return Ok(());
            }
            let varias = self.lucros.len() > 1 && self.alcance == Alcance::Mudar;
            Err(Erro::campo(CAMPO_PREVIA, if varias { TEXTO_UMA_POR_VEZ } else { TEXTO_DEMOROU }))
        };
        let tabelas = config::tabelas_preco(conn)?;
        let religar = matches!(self.alcance, Alcance::Acompanhar(_));
        for (i, (id, linhas)) in self.por_peca().into_iter().enumerate() {
            if i % 64 == 0 {
                no_prazo()?;
            }
            let mut frases = Vec::new();
            if religar {
                frases.push("Acompanhar tabela principal: não → sim".to_string());
            }
            for m in linhas {
                gravar_linha(conn, id, m.antes.is_some(), &m.depois)?;
                let nome = nome_da_tabela(&tabelas, m.depois.tabela);
                if m.muda_o_preco() {
                    frases.push(frase_do_preco(&nome, m.antes.and_then(|a| a.preco), m.depois.preco));
                } else if m.muda_o_lucro() {
                    frases.push(frase_do_lucro(&nome, m.antes.and_then(|a| a.lucro), m.depois.lucro));
                }
            }
            let acao = if religar { "precos.acompanhar" } else { "precos.tabela" };
            auditoria::registrar(conn, dispositivo, Some(usuario_id), acao, "produto", id, &frases)?;
        }
        if !religar {
            let mut frases: Vec<String> = self.lucros.iter().map(|l| self.frase_da_regra(l)).collect();
            if self.grava_algo() {
                let precos = self.mudancas.iter().filter(|m| m.muda_o_preco()).count();
                frases.push(format!("Preços que mudaram: {precos}"));
                frases.push(format!("Ficaram como estavam (preço mudado à mão): {}", self.de_fora.mudadas_a_mao));
            }
            let acao = if self.alcance == Alcance::Mudar { "precos.regras" } else { "precos.reaplicar" };
            auditoria::registrar(conn, dispositivo, Some(usuario_id), acao, "config", "tabela_preco", &frases)?;
        }
        no_prazo()
    }

    fn frase_da_regra(&self, l: &MudancaNoLucro) -> String {
        if self.alcance == Alcance::Mudar {
            return l.texto();
        }
        format!(
            "Tabela {}{}: {}%",
            l.nome,
            if l.servico { " (serviço)" } else { "" },
            l.depois.map(numeros::escrever_percentual).unwrap_or_default()
        )
    }
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

#[cfg(test)]
thread_local! {
    pub(crate) static ANTES_DE_APLICAR: std::cell::Cell<Option<fn(&rusqlite::Connection)>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn antes_de_aplicar(conn: &rusqlite::Connection) {
    ANTES_DE_APLICAR.with(|a| {
        if let Some(mudar) = a.take() {
            mudar(conn);
        }
    });
}

mod comandos {
    use std::time::Instant;

    use serde::Deserialize;
    use serde_json::{json, Value};

    use super::Plano;
    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{config, precos};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "precos_previa", classe: Classe::Leitura, funcao: precos_previa },
        Comando { nome: "precos_aplicar", classe: Classe::Gerente("precos"), funcao: precos_aplicar },
    ];

    /// `acao`: "mudar" (com `tabelas`, os lucros como a tela mostra; quem grava é o `config_salvar`), "reaplicar" (com
    /// `tabela` e `servico`) ou "acompanhar" (com `produtoId`). `previa`: o carimbo da prévia conferida.
    #[derive(Deserialize, Default)]
    #[serde(default, rename_all = "camelCase")]
    struct Entrada {
        acao: String,
        tabelas: Vec<config::TabelaEntrada>,
        tabela: i64,
        servico: bool,
        produto_id: String,
        previa: String,
    }

    fn plano(conn: &rusqlite::Connection, e: &Entrada) -> Resultado<Plano> {
        match e.acao.as_str() {
            "mudar" => Plano::mudar(conn, config::mudancas_nos_lucros(conn, &e.tabelas)?),
            "reaplicar" => Plano::reaplicar(conn, e.tabela, e.servico),
            "acompanhar" => Plano::acompanhar(conn, &e.produto_id),
            outra => Err(Erro::Interno(format!("ação de preços desconhecida: {outra}"))),
        }
    }

    /// D-09: a prévia mostra lucros, e o preço novo diz o custo: só para quem vê custos.
    fn so_quem_ve_custos(p: &mut Pedido, e: &Entrada) -> Resultado<()> {
        let ve = if e.acao == "acompanhar" { p.pode_sem_senha("custos_ficha")? } else { p.ve_custos()? };
        if ve {
            return Ok(());
        }
        Err(Erro::campo("gerente", precos::TEXTO_SO_QUEM_VE))
    }

    fn precos_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let e: Entrada = ler(dados)?;
        so_quem_ve_custos(p, &e)?;
        plano(p.conn, &e)?.para_a_tela(p.conn)
    }

    /// Só aplica o que foi conferido na prévia. O gerente conectado já se identificou.
    fn precos_aplicar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let e: Entrada = ler(dados)?;
        so_quem_ve_custos(p, &e)?;
        if e.acao == "mudar" {
            return Err(Erro::Interno("os lucros sugeridos são gravados pelo config_salvar".into()));
        }
        let comecou = Instant::now();
        let antes = plano(p.conn, &e)?;
        antes.conferir_previa(&e.previa)?;
        if antes.precisa_confirmar() && !p.gerente {
            p.exigir_senha("precos")?;
        }
        #[cfg(test)]
        super::antes_de_aplicar(p.conn);
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        p.acesso.conferir_sessao_ativa(&tx)?;
        p.acesso.exigir(&tx, "precos")?;
        let permissao = if e.acao == "acompanhar" { "custos_ficha" } else { "resultados" };
        if !p.acesso.pode_sem_senha(&tx, permissao)? {
            return Err(Erro::campo("gerente", precos::TEXTO_SO_QUEM_VE));
        }
        if antes.precisa_confirmar() && !p.gerente {
            p.acesso.exigir_senha(&tx, "precos")?;
        }
        let agora = plano(&tx, &e)?;
        agora.conferir_previa(&e.previa)?;
        if agora.grava_algo() {
            agora.gravar(&tx, p.disp, p.usuario_id, comecou, precos::PRAZO)?;
        }
        let resposta = json!({ "alcancadas": agora.alcancadas(), "deFora": agora.de_fora });
        // Os outros caixas só mudam os preços quando a mudança toda chegar.
        crate::dados::operacao_inteira::numerar(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }
}
