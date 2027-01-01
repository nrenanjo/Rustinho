//! Compras: entrada de mercadoria pelo XML da NF-e do fornecedor.
//!
//! Caminho:
//! 1. `criar_compra_com_opcoes` recebe a nota conferida, cadastra o fornecedor (se for novo) e cria um
//!    rascunho. Cada item já tenta se ligar sozinho a uma peça: pelo código
//!    que o fornecedor usou da última vez, pelo código de barras ou pelo
//!    código original/equivalente.
//! 2. Na tela, cada item fica "ligado" a uma peça, "nova" (cadastrar) ou
//!    "ignorar" (não entra no estoque). Dá para informar o frete pago à parte.
//! 3. `lancar` põe tudo no estoque, atualiza o custo (e o preço, se pedido)
//!    e guarda o código do fornecedor para a próxima nota.
//! 4. `estornar` desfaz a entrada no estoque (o custo não volta).
//!
//! Custo de cada peça = (valor dos produtos − desconto + frete + seguro +
//! outras despesas + IPI + ICMS-ST + parte do frete pago à parte) ÷
//! quantidade de peças. O Simples Nacional não aproveita crédito de IPI nem
//! de ICMS-ST, por isso eles entram no custo.

pub(crate) mod cfop;
pub mod espera;
pub mod importar;
pub mod lote;
pub mod nfe_xml;
pub mod nome_proposto;
pub mod pendencias;
mod primeiro_xml;
pub mod reposicao;
#[cfg(test)]
mod testes_xml5a;
pub mod triagem;

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::dados::operacao_inteira;
use crate::erro::{Erro, Resultado};
use crate::nfe_xml::{ItemXml, NotaXml};
use crate::{auditoria, config, documento, estoque, fiscal, numeros, pessoas, precos, produtos, tempo, texto};

// ---------------------------------------------------------------------------
// Importar.
// ---------------------------------------------------------------------------

/// Aviso na ficha já gravada. A importação e o lançamento conferem a loja em `conferir_origem`. Sem os
/// números do CNPJ, para não aparecer na tela com o olho fechado.
pub fn aviso_cnpj(conn: &Connection, destinatario: &str) -> Resultado<String> {
    let loja_cnpj = config::ler(conn, "loja_cnpj")?.unwrap_or_default();
    let destinatario = documento::limpar(destinatario);
    if destinatario.is_empty() {
        return Ok(String::new());
    }
    if loja_cnpj.is_empty() {
        return Ok(
            "Preencha o CNPJ da loja em Configurações para o Rustinho conferir se a nota é mesmo da loja.".into()
        );
    }
    if destinatario == loja_cnpj {
        return Ok(String::new());
    }
    let loja = config::nome_loja(conn)?;
    let loja = if loja.is_empty() { "da loja".to_string() } else { format!("da {loja}") };
    Ok(format!("Esta nota não é {loja}: foi emitida para outro CNPJ. Confira antes de lançar."))
}

/// A nota serve para entrada de compra? (Autorizada pela SEFAZ, de saída do
/// fornecedor, normal, e para o CNPJ da loja.)
pub fn conferir_nota(conn: &Connection, nota: &NotaXml) -> Resultado<()> {
    if !nota.autorizada {
        return Err(Erro::validacao(
            "Este XML não tem a autorização da SEFAZ (ou a nota foi negada). Peça ao fornecedor o XML autorizado, o que vem com o protocolo.",
        ));
    }
    if !nota.incoerencia.is_empty() {
        return Err(Erro::validacao(format!(
            "Este XML parece alterado ou montado à mão: {}. Baixe de novo o XML no portal da SEFAZ ou peça ao fornecedor.",
            nota.incoerencia
        )));
    }
    if let Some(motivo) = motivo_recusa_operacao(nota) {
        return Err(Erro::validacao(motivo));
    }
    conferir_origem(conn, nota)
}

fn conferir_origem(conn: &Connection, nota: &NotaXml) -> Resultado<()> {
    let loja = crate::requisitos::exigir_cnpj_da_loja(conn, crate::requisitos::PARA_COMPRAS)?;
    // Comparar primeiro o emitente. Uma saída da loja não deve ir para a
    // fila de notas de outra empresa, mesmo quando o cliente tem CNPJ.
    if documento::limpar(&nota.emitente.documento) == loja {
        return Err(Erro::validacao("A própria loja emitiu esta nota. Ela não entra em Compras."));
    }
    let destinatario = documento::limpar(&nota.destinatario);
    if destinatario.is_empty() {
        return Err(Erro::validacao("A nota não identifica o destinatário. Confira o XML com o fornecedor."));
    }
    if destinatario != loja {
        let nome = config::nome_loja(conn)?;
        let nome = if nome.is_empty() { "da loja".to_string() } else { format!("da {nome}") };
        return Err(Erro::campo(
            CAMPO_OUTRO_CNPJ,
            format!(
                "Esta nota não é {nome}: foi emitida para outro CNPJ. Confira o CNPJ em Configurações ou peça a nota certa ao fornecedor."
            ),
        ));
    }
    Ok(())
}

/// `campo` da recusa de uma nota emitida para outro CNPJ: a tela mostra a
/// janela de conflito com os dois documentos (`conflito_cnpj`). Nada é gravado.
pub const CAMPO_OUTRO_CNPJ: &str = "nota.outro_cnpj";

use cfop::conserto;
use importar::{cfop_de_venda, motivo_recusa_operacao, natureza_especial, COBRANCA_DA_ENTREGA_FUTURA, ENTREGA_FUTURA};

fn aviso_operacao<'a>(natureza: &str, codigos: impl Iterator<Item = &'a str>) -> String {
    let especiais: std::collections::BTreeSet<_> =
        codigos.filter(|s| !cfop_de_venda(s)).map(|s| if s.is_empty() { "ausente" } else { s }).collect();
    if especiais.is_empty() && !natureza_especial(natureza) {
        return String::new();
    }
    let mut dados = natureza.trim().to_owned();
    if !especiais.is_empty() {
        if !dados.is_empty() {
            dados.push_str(" · ");
        }
        dados.push_str("CFOP ");
        dados.push_str(&especiais.into_iter().collect::<Vec<_>>().join(", "));
    }
    format!("{dados}. Confira se é uma compra e se as peças já entraram no estoque antes de lançar.")
}

/// Quantas notas o aviso da entrega futura cita, no máximo.
const NOTAS_CITADAS: usize = 3;

fn entrega_futura(cfop: &str) -> bool {
    ENTREGA_FUTURA.contains(&cfop.trim())
}

fn cobranca_da_entrega_futura(cfop: &str) -> bool {
    COBRANCA_DA_ENTREGA_FUTURA.contains(&cfop.trim())
}

/// Uma nota da entrega futura, com as chaves de outras notas que o XML dela cita.
struct NotaFutura {
    numero: String,
    emissao: String,
    chave: String,
    citadas: Vec<String>,
}

impl NotaFutura {
    /// Uma cita a chave da outra?
    fn ligada_a(&self, outra: &NotaFutura) -> bool {
        let cita = |a: &NotaFutura, b: &NotaFutura| !b.chave.is_empty() && a.citadas.contains(&b.chave);
        cita(self, outra) || cita(outra, self)
    }
}

/// Uma peça como a nota a traz, para comparar com a de outra nota do mesmo fornecedor.
struct PecaDaNota {
    codigo: String,
    unidade: String,
    produto: String,
    fator: i64,
}

impl PecaDaNota {
    fn do_item(it: &ItemBanco) -> PecaDaNota {
        PecaDaNota {
            codigo: it.codigo_fornecedor.clone(),
            unidade: it.unidade.clone(),
            produto: it.produto_id.clone().unwrap_or_default(),
            fator: it.fator,
        }
    }

    fn mesma_peca(&self, outra: &PecaDaNota) -> bool {
        self.mesmo_codigo(outra) || self.mesmo_produto(outra)
    }

    fn mesmo_codigo(&self, outra: &PecaDaNota) -> bool {
        !self.codigo.is_empty() && self.codigo == outra.codigo
    }

    fn mesmo_produto(&self, outra: &PecaDaNota) -> bool {
        !self.produto.is_empty() && self.produto == outra.produto
    }

    /// Mesmo com o mesmo código e unidade, duas caixas podem trazer quantidades diferentes.
    fn medidas(&self, outra: &PecaDaNota) -> Option<(i64, i64)> {
        if self.mesmo_produto(outra)
            || (self.mesmo_codigo(outra) && self.unidade.trim().eq_ignore_ascii_case(outra.unidade.trim()))
        {
            Some((self.fator.max(1), outra.fator.max(1)))
        } else {
            None
        }
    }
}

/// Tira das duas quantidades o que elas têm em comum, cada uma na unidade da sua nota.
fn casar(a: &mut i64, b: &mut i64, (medida_a, medida_b): (i64, i64)) {
    let pecas = |quanto: i64, medida: i64| i128::from(quanto) * i128::from(medida);
    let comum = pecas(*a, medida_a).min(pecas(*b, medida_b));
    // Só o que casou inteiro vai a zero: a fração que sobra arredonda para cima.
    let sobra = |quanto: i64, medida: i64| {
        let medida_larga = i128::from(medida);
        numeros::saturar((pecas(quanto, medida) - comum + medida_larga - 1) / medida_larga)
    };
    (*a, *b) = (sobra(*a, medida_a), sobra(*b, medida_b));
}

/// Um item da entrega futura numa nota já lançada.
struct ItemFuturo {
    nota: usize,
    entrega: bool,
    no_estoque: bool,
    peca: PecaDaNota,
    /// Quanto dele ainda não achou o par.
    falta: i64,
}

/// O outro lado da entrega futura desta compra: as notas já lançadas que podem ser o par dela e, de cada item delas, o que
/// ainda falta achar o par.
struct OutraPonta {
    notas: Vec<NotaFutura>,
    itens: Vec<ItemFuturo>,
}

impl OutraPonta {
    /// As notas destes itens, da mais nova para a mais antiga: o número e a data.
    fn notas_de(&self, serve: impl Fn(&ItemFuturo) -> bool) -> Vec<(String, String)> {
        let achadas: std::collections::BTreeSet<usize> =
            self.itens.iter().filter(|i| serve(i)).map(|i| i.nota).collect();
        achadas
            .iter()
            .rev()
            .map(|n| (self.notas[*n].numero.clone(), fiscal::data_br(&self.notas[*n].emissao)))
            .collect()
    }

    fn que_entraram(&self) -> Vec<(String, String)> {
        self.notas_de(|i| i.no_estoque)
    }

    /// As notas que ficaram com peças desta remessa em "Não lançar": são estas peças que faltam chegar.
    fn que_esperam(&self, itens: &[ItemBanco]) -> Vec<(String, String)> {
        let desta: Vec<_> = itens.iter().filter(|it| entrega_futura(&it.cfop)).map(PecaDaNota::do_item).collect();
        self.notas_de(|i| !i.no_estoque && i.falta > 0 && desta.iter().any(|p| i.peca.mesma_peca(p)))
    }

    /// Os itens de entrega (a posição na lista) cujas peças já entraram por estas notas: em código e quantidade, cada um
    /// cabe inteiro no que falta chegar das que entraram no estoque. Na dúvida, a peça entra: não conta o item que só cabe
    /// em parte, nem o que uma nota lançada sem as peças ainda espera.
    fn cobertos(&self, itens: &[ItemBanco]) -> Vec<usize> {
        let mut falta: Vec<i64> = self.itens.iter().map(|i| i.falta).collect();
        let mut cobertos = vec![];
        for (n, it) in itens.iter().enumerate().filter(|(_, it)| entrega_futura(&it.cfop)) {
            let peca = PecaDaNota::do_item(it);
            let em_comum: Vec<usize> =
                (0..falta.len()).filter(|f| falta[*f] > 0 && self.itens[*f].peca.mesma_peca(&peca)).collect();
            if em_comum.iter().any(|f| !self.itens[*f].no_estoque) {
                continue;
            }
            let (mut precisa, mut sobra) = (it.quantidade, falta.clone());
            for f in em_comum {
                if let Some(medidas) = peca.medidas(&self.itens[f].peca) {
                    casar(&mut precisa, &mut sobra[f], medidas);
                }
            }
            if precisa == 0 {
                falta = sobra;
                cobertos.push(n);
            }
        }
        cobertos
    }
}

/// Quais itens da compra lançada entraram mesmo no estoque. `marcas` diz o que a escolha de cada um mostra (`false` =
/// "Não lançar"). Quando dois caixas sem rede lançam a mesma compra com escolhas opostas, vale a escolha de um só, e os
/// movimentos dizem o que houve.
fn conferir_marcas(conn: &Connection, id: &str, marcas: &mut [bool]) -> Resultado<()> {
    if let Some(entradas) = estoque::entradas_da_compra(conn, id)? {
        if entradas.is_empty() || marcas.iter().all(|entrou| !entrou) {
            marcas.fill(!entradas.is_empty());
        }
    }
    Ok(())
}

/// A venda para entrega futura vem em duas notas do mesmo fornecedor: a que cobra (5922, 6922) e a que entrega (5117,
/// 6117). As duas são aceitas, e cada uma subiria o estoque. As notas do outro lado, já lançadas, que podem ser o par desta
/// compra. `entrega`: esta é a que entrega.
///
/// Se o XML desta aponta a chave de outra nota, ou o de outra aponta a desta, vale só a chave. Sem ela, vale a peça em comum
/// que ainda falta: a nota já atendida por outra não é o par desta. Cada par se forma primeiro pela chave; depois, entre a
/// que entrou no estoque e a que foi lançada sem as peças; por último (só na entrega, para não calar o aviso na dúvida),
/// entre duas que entraram. Em todos, a mais antiga primeiro.
fn outra_ponta(
    conn: &Connection,
    id: &str,
    fornecedor_id: &str,
    itens: &[ItemBanco],
    entrega: bool,
) -> Resultado<OutraPonta> {
    let cfops = ENTREGA_FUTURA.iter().chain(&COBRANCA_DA_ENTREGA_FUTURA).copied().collect::<Vec<_>>().join("', '");
    let ler = |l: &rusqlite::Row| -> rusqlite::Result<(String, NotaFutura)> {
        let xml: String = l.get(4)?;
        let citadas = nfe_xml::chaves_citadas(&xml);
        Ok((l.get(0)?, NotaFutura { numero: l.get(1)?, emissao: l.get(2)?, chave: l.get(3)?, citadas }))
    };
    let (_, esta) = conn.query_row("SELECT id, numero, emissao, chave, xml FROM compra WHERE id = ?1", [id], ler)?;
    let (ids, notas): (Vec<String>, Vec<NotaFutura>) = conn
        .prepare_cached(&format!(
            "SELECT o.id, o.numero, o.emissao, o.chave, o.xml FROM compra o LEFT JOIN pessoa p ON p.id = o.fornecedor_id
              WHERE o.id <> ?1 AND o.situacao = 'lancada'
                AND (o.fornecedor_id = ?2 OR p.documento = (SELECT NULLIF(documento, '') FROM pessoa WHERE id = ?2))
                AND EXISTS (SELECT 1 FROM compra_item i WHERE i.compra_id = o.id AND TRIM(i.cfop) IN ('{cfops}'))
              ORDER BY o.emissao, o.numero, o.id"
        ))?
        .query_map([id, fornecedor_id], ler)?
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .unzip();

    let desta: Vec<PecaDaNota> = itens
        .iter()
        .filter(|it| if entrega { entrega_futura(&it.cfop) } else { cobranca_da_entrega_futura(&it.cfop) })
        .map(PecaDaNota::do_item)
        .collect();
    let mut futuros: Vec<ItemFuturo> = vec![];
    for (nota, outra) in ids.iter().enumerate() {
        let dela = itens_banco(conn, outra)?;
        let mut entraram: Vec<bool> = dela.iter().map(|i| i.acao != "ignorar").collect();
        conferir_marcas(conn, outra, &mut entraram)?;
        for (it, no_estoque) in dela.iter().zip(entraram) {
            let entrega = entrega_futura(&it.cfop);
            if entrega || cobranca_da_entrega_futura(&it.cfop) {
                let peca = PecaDaNota::do_item(it);
                let falta = if desta.iter().any(|p| peca.mesma_peca(p)) { it.quantidade } else { 0 };
                futuros.push(ItemFuturo { nota, entrega, no_estoque, peca, falta });
            }
        }
    }

    // A entrega que aponta uma nota no XML é só dela.
    let livre = |i: &ItemFuturo| !i.entrega || notas[i.nota].citadas.is_empty();
    let mut falta: Vec<i64> = futuros.iter().map(|i| i.falta).collect();
    let deste_lado: Vec<usize> = (0..falta.len()).filter(|n| falta[*n] > 0 && futuros[*n].entrega == entrega).collect();
    let do_outro: Vec<usize> = (0..falta.len()).filter(|n| falta[*n] > 0 && futuros[*n].entrega != entrega).collect();
    for vez in ["chave", "uma no estoque", "as duas no estoque"] {
        for &a in &deste_lado {
            for &b in &do_outro {
                let (x, y) = (&futuros[a], &futuros[b]);
                let par = match vez {
                    "chave" => notas[x.nota].ligada_a(&notas[y.nota]),
                    "uma no estoque" => livre(x) && livre(y) && x.no_estoque != y.no_estoque,
                    // (A nota que esta remessa aponta no XML não se dá por atendida na dúvida.)
                    _ => livre(x) && livre(y) && entrega && !notas[y.nota].ligada_a(&esta),
                };
                if let Some(medidas) = x.peca.medidas(&y.peca).filter(|_| par && x.nota != y.nota) {
                    let (mut de_a, mut de_b) = (falta[a], falta[b]);
                    casar(&mut de_a, &mut de_b, medidas);
                    (falta[a], falta[b]) = (de_a, de_b);
                }
            }
        }
    }
    let pela_chave = !esta.citadas.is_empty() || notas.iter().any(|n| n.ligada_a(&esta));
    let itens = futuros
        .into_iter()
        .zip(falta)
        .map(|(i, falta)| ItemFuturo { falta, ..i })
        .filter(|i| {
            let dela = &notas[i.nota];
            i.entrega != entrega
                && if pela_chave {
                    dela.ligada_a(&esta)
                } else {
                    i.falta > 0 && (!i.entrega || dela.citadas.is_empty())
                }
        })
        .collect();
    Ok(OutraPonta { notas, itens })
}

/// "nota 10, de 01/12/2026" ou "notas 10 (01/12/2026) e 11 (02/12/2026)" (até `NOTAS_CITADAS`), e se é uma só.
fn citar_notas(nome: &str, notas: &[(String, String)]) -> (String, bool) {
    if let [(numero, data)] = notas {
        return (format!("{nome} {numero}, de {data},"), true);
    }
    let mut citadas: Vec<String> =
        notas.iter().take(NOTAS_CITADAS).map(|(numero, data)| format!("{numero} ({data})")).collect();
    let resto = notas.len() - citadas.len();
    let ultima = if resto > 0 { format!("mais {resto}") } else { citadas.pop().unwrap_or_default() };
    (format!("{nome}s {} e {ultima}", citadas.join(", ")), false)
}

/// Os itens da nota como se fala: "o item 2", "os itens 1, 3 a 5 e 9" (o número é o da tela).
fn citar_itens<'a>(itens: impl Iterator<Item = &'a ItemBanco>) -> String {
    let mut trechos: Vec<(i64, i64)> = vec![];
    for n in itens.map(|it| it.ordem + 1) {
        match trechos.last_mut() {
            Some((_, ate)) if *ate + 1 == n => *ate = n,
            _ => trechos.push((n, n)),
        }
    }
    let mut partes: Vec<String> = trechos
        .iter()
        .flat_map(|&(de, ate)| match ate - de {
            0 => vec![de.to_string()],
            1 => vec![de.to_string(), ate.to_string()],
            _ => vec![format!("{de} a {ate}")],
        })
        .collect();
    let varios = partes.len() > 1 || trechos.iter().any(|(de, ate)| de != ate);
    let ultima = partes.pop().unwrap_or_default();
    let lista = if partes.is_empty() { ultima } else { format!("{} e {ultima}", partes.join(", ")) };
    format!("{} {lista}", if varios { "os itens" } else { "o item" })
}

/// As peças que uma nota lançada deixou para a remessa.
fn frase_das_que_esperam(notas: &[(String, String)]) -> String {
    let (quais, uma) = citar_notas("nota", notas);
    let artigo = if uma { "da" } else { "das" };
    format!("As peças {artigo} {quais} ainda não entraram no estoque: lá elas ficaram em \"Não lançar\".")
}

/// O A pagar já tem, deste fornecedor e fora desta compra, uma conta igual (valor e vencimento) para cada parcela da nota?
fn parcelas_ja_no_pagar(
    conn: &Connection,
    id: &str,
    fornecedor_id: &str,
    duplicatas: &[nfe_xml::Duplicata],
) -> Resultado<bool> {
    let mut igual = conn.prepare_cached(
        "SELECT COUNT(*) FROM conta_pagar c LEFT JOIN pessoa p ON p.id = c.fornecedor_id
          WHERE c.cancelado_em IS NULL AND c.compra_id IS NOT ?1 AND c.valor = ?3 AND c.vencimento = ?4
            AND (c.fornecedor_id = ?2 OR p.documento = (SELECT NULLIF(documento, '') FROM pessoa WHERE id = ?2))",
    )?;
    let mut quantas = HashMap::new();
    for d in duplicatas {
        if d.vencimento.is_empty() {
            return Ok(false);
        }
        *quantas.entry((d.valor, &d.vencimento)).or_insert(0) += 1;
    }
    for ((valor, data), n) in quantas {
        if igual.query_row(params![id, fornecedor_id, valor, data], |l| l.get::<_, i64>(0))? < n {
            return Ok(false);
        }
    }
    Ok(!duplicatas.is_empty())
}

/// O rascunho de uma ponta da entrega futura cita a outra (`outra_ponta`) e diz como lançar esta sem dobrar as peças nem
/// perder as parcelas: em "Não lançar" ficam só os itens que já entraram (`exigir_item_no_estoque` aceita). Na remessa, são
/// os que as notas citadas cobrem; na que cobra, todos, porque o que falta entra com a remessa. Só avisa: quem decide é a
/// pessoa.
fn aviso_entrega_futura(
    conn: &Connection,
    id: &str,
    fornecedor_id: &str,
    itens: &[ItemBanco],
    duplicatas: &[nfe_xml::Duplicata],
) -> Resultado<String> {
    let mut aviso = String::new();
    let gerar: bool = conn.query_row("SELECT gerar_pagar FROM compra WHERE id = ?1", [id], |l| l.get(0))?;
    let vao_ao_pagar = gerar && !duplicatas.is_empty();
    let mut e_da_entrega_futura = false;
    for (entrega, outra, esta) in [(true, "nota", "entrega"), (false, "remessa", "cobrança")] {
        let (desta, resto): (Vec<_>, Vec<_>) = itens.iter().filter(|it| !conserto(&it.cfop)).partition(|it| {
            if entrega {
                entrega_futura(&it.cfop)
            } else {
                cobranca_da_entrega_futura(&it.cfop)
            }
        });
        if desta.is_empty() {
            continue;
        }
        e_da_entrega_futura = true;
        let ponta = outra_ponta(conn, id, fornecedor_id, itens, entrega)?;
        let notas = ponta.que_entraram();
        let cobertos: Vec<&ItemBanco> =
            if entrega { ponta.cobertos(itens).into_iter().map(|n| &itens[n]).collect() } else { desta.clone() };
        if cobertos.is_empty() {
            let esperam = ponta.que_esperam(itens);
            if !esperam.is_empty() {
                let frase = frase_das_que_esperam(&esperam);
                aviso.push_str(&format!(" {frase} Lance esta remessa com as peças."));
            } else if !notas.is_empty() {
                let (quais, uma) = citar_notas(outra, &notas);
                let (inicio, delas) = if uma { ("A", "já entrou") } else { ("As", "já entraram") };
                let dela = if uma { "dela" } else { "delas" };
                aviso.push_str(&format!(
                    " {inicio} {quais} {delas} no estoque, mas as peças ou as quantidades {dela} não cobrem as desta \
                     remessa. Lance esta remessa com as peças e depois confira o estoque."
                ));
            }
            continue;
        }
        if notas.is_empty() {
            continue;
        }
        let (quais, uma) = citar_notas(outra, &notas);
        let (quais, delas) = if uma {
            (format!("As peças da {quais} já entraram no estoque quando ela foi lançada"), "delas")
        } else {
            (format!("As peças das {quais} já entraram no estoque quando elas foram lançadas"), "de alguma delas")
        };
        let todos = cobertos.len() == desta.len();
        let quais = if todos { quais } else { format!("{quais}, mas não são todas as desta remessa") };
        let cfops: std::collections::BTreeSet<&str> = desta.iter().map(|it| it.cfop.trim()).collect();
        let cfops = cfops.into_iter().collect::<Vec<_>>().join(" e ");
        let marcados = cobertos.iter().all(|it| it.acao == "ignorar");
        let faltam_entrar = desta.iter().filter(|it| it.acao == "ignorar").count() > cobertos.len();
        let como = if todos && marcados {
            format!("Os itens de CFOP {cfops} estão em \"Não lançar\"")
        } else if todos && resto.is_empty() {
            format!("Se esta é a {esta} {delas}, marque todos os itens como \"Não lançar\" e lance a nota")
        } else {
            let so = if todos { format!("os itens de CFOP {cfops}") } else { citar_itens(cobertos.iter().copied()) };
            if marcados && !faltam_entrar {
                format!("Em \"Não lançar\" está só o que já entrou ({so}), e o resto entra")
            } else {
                format!("Se esta é a {esta} {delas}, marque como \"Não lançar\" só {so} e lance o resto")
            }
        };
        let efeito = match (vao_ao_pagar, todos && resto.is_empty()) {
            (true, true) => "só as parcelas vão para o A pagar, e ",
            (true, false) => "as parcelas vão para o A pagar, e ",
            (false, true) => "a nota fica encerrada, e ",
            (false, false) => "",
        };
        aviso.push_str(&format!(" {quais}. {como}: {efeito}o estoque não sobe em dobro."));
    }
    if !e_da_entrega_futura || duplicatas.is_empty() {
        return Ok(aviso);
    }
    let parcelas = match (gerar, parcelas_ja_no_pagar(conn, id, fornecedor_id, duplicatas)?) {
        (true, true) => {
            " O A pagar já tem contas deste fornecedor com os mesmos valores e vencimentos: se são as desta nota, \
             desmarque \"Lançar as parcelas no A pagar\"."
        }
        // Sem nenhuma nota para citar, não há o que comparar.
        _ if aviso.is_empty() => "",
        (true, false) if itens.iter().any(|it| entrega_futura(&it.cfop)) => {
            " Esta remessa traz parcelas: confira se não são as que a outra nota já cobrou."
        }
        (false, false) => {
            " As parcelas desta nota só vão para o A pagar com \"Lançar as parcelas no A pagar\" marcado."
        }
        _ => "",
    };
    aviso.push_str(parcelas);
    Ok(aviso)
}

/// A compra com todos os itens em "Não lançar" só se lança na entrega futura, em que as peças vêm (ou vieram) por outra
/// nota: a que cobra, e a que entrega só o que as notas já lançadas puseram no estoque, item por item (`cobertos`). As
/// parcelas ficam ligadas à compra, e o resultado não desconta a mercadoria duas vezes. O item comprado nesta nota,
/// esquecido assim, nunca entraria.
fn exigir_item_no_estoque(
    conn: &Connection,
    id: &str,
    fornecedor_id: &str,
    itens: &[ItemBanco],
    frete_extra: i64,
) -> Resultado<()> {
    const NENHUM: &str = "Nenhum item vai entrar no estoque.";
    if itens.iter().any(|i| i.acao != "ignorar") {
        return Ok(());
    }
    let entregues: Vec<usize> = (0..itens.len()).filter(|n| entrega_futura(&itens[*n].cfop)).collect();
    if entregues.is_empty() && !itens.iter().any(|i| cobranca_da_entrega_futura(&i.cfop)) {
        return Err(Erro::validacao(NENHUM));
    }
    if itens.iter().any(|i| cfop_de_venda(&i.cfop)) {
        return Err(Erro::validacao(format!(
            "{NENHUM} Em \"Não lançar\" ficam só os da entrega futura: ligue ou cadastre os outros itens."
        )));
    }
    if !entregues.is_empty() {
        let ponta = outra_ponta(conn, id, fornecedor_id, itens, true)?;
        let cobertos = ponta.cobertos(itens);
        let faltam: Vec<&ItemBanco> = entregues.iter().filter(|n| !cobertos.contains(n)).map(|n| &itens[*n]).collect();
        if !faltam.is_empty() {
            let esperam = ponta.que_esperam(itens);
            let porque = if !esperam.is_empty() {
                format!("{} Ligue ou cadastre {}.", frase_das_que_esperam(&esperam), citar_itens(faltam.into_iter()))
            } else if !ponta.que_entraram().is_empty() {
                format!(
                    "As notas já lançadas não cobrem todas as peças desta remessa: ligue ou cadastre {}.",
                    citar_itens(faltam.into_iter())
                )
            } else {
                "Não achei a nota que cobrou esta entrega. Se as peças já entraram por ela, descarte esta compra; se não, \
                 ligue ou cadastre os itens."
                    .into()
            };
            return Err(Erro::validacao(format!("{NENHUM} {porque}")));
        }
    }
    // O frete pago à parte só entra no custo da peça que entra: aqui ele sumiria.
    if frete_extra > 0 {
        return Err(Erro::campo(
            "freteExtra",
            if entregues.is_empty() {
                "Nenhum item desta nota entra no estoque, e o frete pago à parte faz parte do custo das peças. Apague-o \
                 aqui e digite-o na remessa, a nota que traz as peças."
            } else {
                "Nenhum item desta remessa entra no estoque, e o frete pago à parte faz parte do custo das peças. Apague-o \
                 aqui: elas já entraram, com o custo delas, pela nota que as cobrou."
            },
        ));
    }
    Ok(())
}

/// O que cada peça (a que ficou, se foi juntada) tem desta compra no estoque, para o estorno tirar. Vale o que os
/// movimentos dizem, e não a marca do item: dois caixas sem rede podem ter lançado a compra com escolhas diferentes. Se
/// cada um pôs as peças, saem as dos dois. O acerto do gerente só cobre as operações que constavam do aviso.
fn pecas_da_compra(conn: &Connection, id: &str) -> Resultado<Vec<(String, i64)>> {
    let mut saem = std::collections::BTreeMap::<String, i64>::new();
    if let Some(entradas) = estoque::entradas_da_compra(conn, id)? {
        let acertados = lancamentos_acertados(conn, id)?;
        let mut juntos = HashMap::<String, i64>::new();
        for (op, pecas) in entradas {
            for (peca, quanto) in pecas {
                if acertados.contains(&op) {
                    let total = juntos.entry(peca).or_default();
                    *total = (*total).max(quanto);
                } else {
                    let total = saem.entry(peca).or_default();
                    *total = numeros::soma([*total, quanto])?;
                }
            }
        }
        for (peca, quanto) in juntos {
            let total = saem.entry(peca).or_default();
            *total = numeros::soma([*total, quanto])?;
        }
    } else {
        for it in itens_banco(conn, id)?.iter().filter(|it| it.acao != "ignorar") {
            if let Some(pid) = &it.produto_id {
                // B3 da R7 (item 9 do desenho v3): o saldo e o registro são os da peça que ficou, se a peça foi juntada.
                let total = saem.entry(estoque::raiz(conn, pid)?).or_default();
                *total = numeros::soma([*total, it.pecas()])?;
            }
        }
    }
    Ok(saem.into_iter().collect())
}

/// A decisão pode chegar a um caixa que só viu o aviso maior, já com outro lançamento.
fn lancamentos_acertados(conn: &Connection, id: &str) -> Resultado<HashSet<String>> {
    let mut consulta = conn.prepare_cached(
        "SELECT perdeu FROM sync_conflito
          WHERE tipo = 'lancamento' AND tabela = 'compra' AND chave = ?1 AND resolvido_em IS NOT NULL
         UNION SELECT perdeu FROM sync_resolucao
          WHERE tabela = 'compra' AND chave = ?1 AND escolha = 'manter' AND ficou = 'aviso:lancamento'",
    )?;
    let mut acertados = HashSet::new();
    for grupo in consulta.query_map([id], |l| l.get::<_, String>(0))? {
        acertados.extend(grupo?.split(',').map(String::from));
    }
    Ok(acertados)
}

/// O que conferir ao estornar esta compra (vazio: nada além do de sempre): a que foi lançada mais de uma vez, com as peças
/// ou com escolhas opostas, e a remessa que deixou as peças em "Não lançar" porque elas entraram por esta nota. A tela
/// mostra antes de confirmar; depois de estornada, a remessa que ainda está assim continua citada.
fn aviso_estorno(
    conn: &Connection,
    id: &str,
    fornecedor_id: &str,
    situacao: &str,
    itens: Vec<ItemBanco>,
) -> Resultado<String> {
    let lancada = situacao == "lancada";
    if !lancada && situacao != "estornada" {
        return Ok(String::new());
    }
    let mut avisos: Vec<String> = vec![];
    let mut entraram: Vec<bool> = itens.iter().map(|i| i.acao != "ignorar").collect();
    let marcada_de_fora = !entraram.contains(&true);
    conferir_marcas(conn, id, &mut entraram)?;
    if lancada && marcada_de_fora && entraram.contains(&true) {
        avisos.push(
            "Os itens desta compra estão em \"Não lançar\", mas o lançamento feito em um dos caixas pôs as peças no \
             estoque: o estorno tira essas peças. Se você já tinha acertado o estoque delas, confira-o depois."
                .into(),
        );
    }
    let entradas = estoque::entradas_da_compra(conn, id)?.unwrap_or_default();
    let vezes = entradas.len();
    if lancada && vezes > 1 {
        let acertados = lancamentos_acertados(conn, id)?;
        let cobertos = entradas.keys().filter(|op| acertados.contains(*op)).count();
        avisos.push(if cobertos == vezes {
            format!(
                "Esta compra foi lançada {vezes} vezes, e o aviso já foi dado por entendido: o estorno tira do estoque as \
                 peças de um lançamento só. Confira o estoque depois."
            )
        } else if cobertos > 0 {
            format!(
                "Esta compra foi lançada {vezes} vezes. O estorno tira as peças de um dos lançamentos já acertados e \
                 as que entraram depois do acerto. Confira o estoque depois."
            )
        } else {
            format!(
                "Esta compra foi lançada {vezes} vezes, em caixas sem comunicação: o estorno tira do estoque as peças de \
                 todos os lançamentos. Se você já acertou o estoque, toque antes em \"Entendi\" no aviso \"Compra lançada \
                 mais de uma vez\"."
            )
        });
    }
    let cobrados: Vec<ItemBanco> = itens
        .into_iter()
        .zip(entraram)
        .filter(|(i, entrou)| *entrou && cobranca_da_entrega_futura(&i.cfop))
        .map(|(i, _)| i)
        .collect();
    if !cobrados.is_empty() {
        let ponta = outra_ponta(conn, id, fornecedor_id, &cobrados, false)?;
        let remessas = ponta.notas_de(|i| !i.no_estoque && i.falta > 0);
        if !remessas.is_empty() {
            let (quais, uma) = citar_notas("remessa", &remessas);
            let (inicio, deixou) = if uma { ("A", "deixou") } else { ("As", "deixaram") };
            let saem = if lancada { "Com o estorno, elas saem" } else { "Com o estorno, elas saíram" };
            let relancar = if uma {
                "estorne também a remessa, importe-a de novo e lance-a com as peças"
            } else {
                "estorne também as remessas, importe-as de novo e lance-as com as peças"
            };
            avisos.push(format!(
                "{inicio} {quais} {deixou} as peças em \"Não lançar\" porque elas entraram por esta nota. {saem}: se as \
                 peças estão na loja, {relancar}."
            ));
        }
    }
    Ok(avisos.join(" "))
}

/// O que a janela de conflito mostra de uma nota emitida para outro CNPJ:
/// os documentos para comparar e a nota para conferir. Só leitura.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflitoCnpj {
    /// O nome do arquivo (dentro de um .zip: "pacote.zip › nota.xml").
    pub arquivo: String,
    /// D-IMG-1: chave de acesso da NF-e (44 dígitos) para deduplicar cópias da mesma nota na tela.
    pub chave: String,
    pub loja_nome: String,
    pub loja_documento: String,
    pub emitente_nome: String,
    pub emitente_documento: String,
    pub destinatario_nome: String,
    pub destinatario_documento: String,
    pub numero: String,
    pub serie: String,
    /// "dd/mm/aaaa"
    pub emissao: String,
    pub total: String,
    pub itens: Vec<ItemConflito>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemConflito {
    pub codigo: String,
    pub descricao: String,
    pub quantidade: String,
    pub unidade: String,
    pub total: String,
}

/// A nota recusada por ser de outro CNPJ, para a janela de conflito. Não
/// muda o cadastro da loja nem grava nada.
pub fn conflito_cnpj(conn: &Connection, arquivo: &str, xml: &str) -> Resultado<ConflitoCnpj> {
    let nota = nfe_xml::ler(xml).map_err(Erro::validacao)?;
    Ok(ConflitoCnpj {
        arquivo: arquivo.to_string(),
        chave: nota.chave.clone(),
        loja_nome: config::nome_loja(conn)?,
        loja_documento: documento::escrever(&config::ler(conn, "loja_cnpj")?.unwrap_or_default()),
        emitente_nome: nota.emitente.nome.clone(),
        emitente_documento: documento::escrever(&nota.emitente.documento),
        destinatario_nome: nota.destinatario_dados.nome.clone(),
        destinatario_documento: documento::escrever(&nota.destinatario),
        numero: nota.numero.clone(),
        serie: nota.serie.clone(),
        emissao: fiscal::data_br(&nota.emissao),
        total: numeros::escrever_dinheiro(nota.total),
        itens: nota
            .itens
            .iter()
            .map(|i| ItemConflito {
                codigo: i.codigo.clone(),
                descricao: i.descricao.clone(),
                quantidade: numeros::escrever_quantidade(i.quantidade),
                unidade: i.unidade.clone(),
                total: numeros::escrever_dinheiro(i.valor_produtos),
            })
            .collect(),
    })
}

/// Importa a NF-e como rascunho de compra. PEND-09: a assinatura do emitente
/// é verificada **antes de qualquer escrita** (nem o fornecedor é cadastrado
/// se a nota for recusada) e a compra nasce com `autorizacao = 'aguardando'`:
/// só pode ser lançada depois de comprovada a autorização da SEFAZ (D7).
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub fn importar_xml(conn: &Connection, dispositivo: &str, usuario_id: &str, xml: &str) -> Resultado<String> {
    let verificada = verificar_para_compra(conn, xml)?;
    if let Some(e) = ja_importada(conn, &verificada.nota)? {
        return Err(e);
    }
    criar_compra(conn, dispositivo, usuario_id, xml, &verificada)
}

/// `campo` da recusa de uma nota que já está em Compras (em rascunho ou lançada). T108 (texto R do proprietário,
/// 21/11/2026): num pacote (pasta, .zip, .rar) ela é contada à parte, como "já estava em Compras", e não é erro.
pub const CAMPO_JA_IMPORTADA: &str = "nota.ja_importada";

/// T108: a nota com a assinatura e a autorização verificadas (PEND-09) e conferida (`conferir_nota`): serve para
/// entrada de compra. Não olha se ela já está em Compras (`ja_importada`). Nada é gravado.
pub(crate) fn verificar_para_compra(conn: &Connection, xml: &str) -> Resultado<nfe_xml::NotaVerificada> {
    let verificada = nfe_xml::ler_verificada(xml, crate::nfe_assinatura::Ancoras::padrao()).map_err(Erro::validacao)?;
    conferir_nota(conn, &verificada.nota)?;
    Ok(verificada)
}

/// T108: a recusa da nota que já está em Compras (não estornada), com quando entrou; `None` se ainda não está.
pub(crate) fn ja_importada(conn: &Connection, nota: &NotaXml) -> Resultado<Option<Erro>> {
    if nota.chave.len() != 44 {
        return Ok(None);
    }
    let ja: Option<(String, String)> = conn
        .query_row(
            "SELECT situacao, criado_em FROM compra WHERE chave = ?1 AND situacao <> 'estornada'",
            [&nota.chave],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    let Some((situacao, quando)) = ja else { return Ok(None) };
    let como = if situacao == "lancada" { "lançada" } else { "importada (em rascunho)" };
    Ok(Some(Erro::campo(
        CAMPO_JA_IMPORTADA,
        format!("A nota {} deste fornecedor já foi {como} em {}.", nota.numero, fiscal::data_local_br(conn, &quando)?),
    )))
}

/// T108: o que a nota de fornecedor é para Compras, pelas MESMAS regras da importação de Compras
/// (`verificar_para_compra` e `ja_importada`), para a importação de cadastros (Peças). Os filtros baratos vêm antes
/// da verificação completa (a assinatura já foi conferida para o cadastro). Nada é gravado.
pub(crate) fn classificar_para_compras(
    conn: &Connection,
    xml: &str,
    nota: &NotaXml,
) -> Resultado<crate::importar::ParaCompras> {
    use crate::importar::ParaCompras;
    if nota.modelo != "55" || !nota.autorizada {
        return Ok(ParaCompras::NaoServe);
    }
    match conferir_nota(conn, nota) {
        Ok(()) => {}
        Err(Erro::Validacao { .. }) => return Ok(ParaCompras::NaoServe),
        Err(e) => return Err(e),
    }
    if ja_importada(conn, nota)?.is_some() {
        return Ok(ParaCompras::Ja);
    }
    // A9 da revisão da T108: as contas do rateio que o `criar_compra` faz; a nota em que elas não fecham não serve
    // (em vez de derrubar a importação de cadastros inteira).
    if ratear_do_cabecalho(nota, nota.itens.clone()).is_err() {
        return Ok(ParaCompras::NaoServe);
    }
    match verificar_para_compra(conn, xml) {
        Ok(v) => Ok(ParaCompras::Nova(Box::new(v))),
        Err(Erro::Validacao { .. }) => Ok(ParaCompras::NaoServe),
        Err(e) => Err(e),
    }
}

/// T111 (A4 — antiduplicidade em lote): códigos e GTINs que aparecem com
/// descrições diferentes entre notas distintas do mesmo pacote importado.
#[derive(Debug, Default)]
pub(crate) struct AmbiguidadesLote {
    emitentes: Vec<(usize, String)>,
    escolhas: pessoas::EscolhasFornecedor,
    /// (documento limpo do fornecedor, código do fornecedor compactado)
    pub codigos: HashSet<(String, String)>,
    /// GTINs (como em `gtins_para_ficha`) com mais de uma descrição no lote.
    pub gtins: HashSet<String>,
}

/// Pré-analisa (somente leitura) todas as notas válidas de um pacote antes de
/// gravar qualquer compra ou peça, detectando códigos de fornecedor e GTINs
/// usados em descrições diferentes entre notas do mesmo pacote.
pub(crate) fn analisar_lote<'a>(loja_cnpj: &str, xmls: impl Iterator<Item = &'a str>) -> AmbiguidadesLote {
    let loja = documento::limpar(loja_cnpj);
    if !documento::cnpj_valido(&loja) {
        return AmbiguidadesLote::default();
    }
    let mut vistos_cod: HashMap<(String, String), HashSet<String>> = HashMap::new();
    let mut vistos_gtin: HashMap<String, HashSet<String>> = HashMap::new();
    let mut emitentes = Vec::new();
    for (indice, xml) in xmls.enumerate() {
        let Ok(nota) = nfe_xml::ler(xml) else { continue };
        if nota.modelo != "55"
            || !nota.autorizada
            || !nota.incoerencia.is_empty()
            || motivo_recusa_operacao(&nota).is_some()
        {
            continue;
        }
        let dest = documento::limpar(&nota.destinatario);
        let doc = documento::limpar(&nota.emitente.documento);
        if dest != loja || doc == loja {
            continue;
        }
        if !doc.is_empty() {
            emitentes.push((indice, doc.clone()));
        }
        for item in nota.itens.iter().filter(|it| !conserto(&it.cfop)) {
            let desc = texto::compactar(&item.descricao);
            let comp = texto::compactar(&item.codigo);
            if !doc.is_empty() && !comp.is_empty() {
                vistos_cod.entry((doc.clone(), comp)).or_default().insert(desc.clone());
            }
            for g in crate::importar::gtins_para_ficha(&item.gtins, &item.gtin) {
                if !g.gtin.is_empty() {
                    for chave in g.chaves() {
                        vistos_gtin.entry(chave).or_default().insert(desc.clone());
                    }
                }
            }
        }
    }
    AmbiguidadesLote {
        emitentes,
        escolhas: Default::default(),
        codigos: vistos_cod.into_iter().filter(|(_, d)| d.len() > 1).map(|(k, _)| k).collect(),
        gtins: vistos_gtin.into_iter().filter(|(_, d)| d.len() > 1).map(|(g, _)| g).collect(),
    }
}

/// Resultado da criação de um rascunho de compra (T111 — Opção C).
pub(crate) struct CompraCriada {
    pub id: String,
    pub numero: String,
    pub pecas_cadastradas: i64,
    pub pendencias_identificacao: i64,
}

/// T108: os testes que já cadastraram as peças usam a compra sem cadastro automático.
#[cfg(any(test, feature = "ancoras-de-teste"))]
pub(crate) fn criar_compra(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    xml: &str,
    verificada: &nfe_xml::NotaVerificada,
) -> Resultado<String> {
    criar_compra_com_opcoes(conn, dispositivo, usuario_id, xml, verificada, false, &AmbiguidadesLote::default())
        .map(|c| c.id)
}

/// T111 (Decisão D-T108 — Opção C): cria o rascunho da compra; quando
/// `cadastrar_novas == true` (importação pela tela Compras), cada item novo com
/// identidade forte e sem conflito/ambiguidade é cadastrado automaticamente com
/// estoque 0 e vínculo ao fornecedor; identificações duvidosas viram registros
/// provisórios em `xml_pendencia_identificacao` preservando todos os dados do XML.
pub(crate) fn criar_compra_com_opcoes(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    xml: &str,
    verificada: &nfe_xml::NotaVerificada,
    cadastrar_novas: bool,
    lote: &AmbiguidadesLote,
) -> Resultado<CompraCriada> {
    let nota = &verificada.nota;
    // A configuração pode mudar entre a prévia da pasta e esta transação.
    conferir_nota(conn, nota)?;
    let prova = &verificada.prova;
    let escolha = lote.escolhas.get(&documento::limpar(&nota.emitente.documento));
    // A ficha sem documento só recebe o CNPJ por escolha de quem confere.
    let adiar = escolha.is_none() && !primeiro_xml::possiveis(conn, &nota.emitente)?.is_empty();
    let fornecedor_id = if adiar {
        String::new()
    } else {
        pessoas::garantir_ficha_da_nota(
            conn,
            dispositivo,
            usuario_id,
            &nota.emitente,
            false,
            "Cadastrado pela nota de compra",
            escolha,
        )?
        .0
    };
    // Para os outros caixas, cada cadastro é uma mudança: o fornecedor, cada peça (com os preços e a ligação dela) e, por
    // último, a nota com todos os itens. Assim ela só aparece inteira, e uma peça que não possa entrar lá não segura as
    // outras.
    operacao_inteira::separar(conn)?;
    let NotaXml { itens, .. } = nota.clone();
    let itens = ratear_do_cabecalho(nota, itens)?;
    let ambiguos = codigos_ambiguos(
        itens.iter().filter(|it| !conserto(&it.cfop)).map(|i| (i.codigo.as_str(), i.descricao.as_str())),
    );
    let gtins_amb = gtins_ambiguos(&itens);
    let forn_doc = documento::limpar(&nota.emitente.documento);
    let forn_nome =
        if nota.emitente.fantasia.is_empty() { nota.emitente.nome.as_str() } else { nota.emitente.fantasia.as_str() };
    let mut pecas_cadastradas = 0i64;
    let mut pendencias_identificacao = 0i64;
    let mut ligacoes = Vec::with_capacity(itens.len());
    let mut descricoes_adiadas = HashMap::new();

    for item in &itens {
        if conserto(&item.cfop) {
            // Preserva a linha da nota sem cadastrar, ligar ou criar pendência.
            ligacoes.push(LigacaoAutomatica {
                acao: "ignorar".into(),
                produto_id: None,
                achado_por: String::new(),
                fator: 1000,
                motivo_pendencia: String::new(),
                candidatos: Vec::new(),
            });
            continue;
        }
        let compacto = texto::compactar(&item.codigo);
        let gtins_ficha = crate::importar::gtins_para_ficha(&item.gtins, &item.gtin);
        let ambiguo = ambiguos.contains(&compacto)
            || (!forn_doc.is_empty() && lote.codigos.contains(&(forn_doc.clone(), compacto.clone())));
        let gtin_ambiguo = gtins_ficha
            .iter()
            .flat_map(produtos::GtinFicha::chaves)
            .any(|chave| gtins_amb.contains(&chave) || lote.gtins.contains(&chave));
        let mut lig = ligar_sozinho(conn, &fornecedor_id, item, ambiguo, gtin_ambiguo)?;

        if cadastrar_novas && lig.acao.is_empty() && lig.motivo_pendencia == "sem_vinculo" {
            let tem_gtin_valido = gtins_ficha.iter().any(produtos::GtinFicha::valido);
            if compacto.is_empty() && !tem_gtin_valido {
                lig.motivo_pendencia = "codigo_so_de_simbolos".into();
            } else if !crate::catalogo::codigos::tem_identidade_forte(&gtins_ficha, &item.gtin, &item.codigo) {
                lig.motivo_pendencia = "codigo_fraco_sem_gtin".into();
            } else {
                let mesmas_desc = crate::catalogo::codigos::pecas_por_descricao_compacta(conn, &item.descricao)?;
                if !mesmas_desc.is_empty() {
                    lig.motivo_pendencia = "possivel_duplicata_descricao".into();
                    lig.candidatos = mesmas_desc;
                } else if !pendencia_aberta_do_item(conn, &forn_doc, &compacto, &texto::compactar(&item.descricao))? {
                    if adiar {
                        // A primeira ainda não tem ficha. Pergunte pela segunda antes de lançar.
                        let descricao = texto::compactar(&importar::nome_limitado(&item.descricao));
                        if !descricao.is_empty()
                            && descricoes_adiadas.entry(descricao).or_insert(compacto.clone()) != &compacto
                        {
                            lig.motivo_pendencia = "descricao_repetida_na_nota".into();
                        } else {
                            lig.acao = "nova".into();
                            lig.achado_por = "adiada".into();
                        }
                    } else {
                        let pid = cadastrar_item_novo(
                            conn,
                            dispositivo,
                            usuario_id,
                            &fornecedor_id,
                            nota,
                            item,
                            &gtins_ficha,
                        )?;
                        // Achado 8: fecha eventual pendência antiga `sem_vinculo` deste item agora cadastrado.
                        crate::compras::pendencias::resolver_pendencias_do_item(
                            conn,
                            &fornecedor_id,
                            &item.codigo,
                            &item.descricao,
                            &pid,
                        )?;
                        operacao_inteira::separar(conn)?;
                        lig = LigacaoAutomatica {
                            acao: "nova".into(),
                            produto_id: Some(pid),
                            achado_por: "importacao".into(),
                            fator: 1000,
                            motivo_pendencia: String::new(),
                            candidatos: Vec::new(),
                        };
                        pecas_cadastradas += 1;
                    }
                }
            }
        }

        // R13: a ligação achada (pelo código, GTIN ou candidato) vai para a raiz se a peça foi juntada.
        if let Some(p) = lig.produto_id.take() {
            lig.produto_id = Some(crate::estoque::raiz(conn, &p)?);
        }
        if lig.acao.is_empty() {
            crate::compras::pendencias::registrar_pendencia_xml(
                conn,
                (!adiar).then_some(fornecedor_id.as_str()),
                &nota.emitente.documento,
                forn_nome,
                &nota.chave,
                &nota.numero,
                &nota.emissao,
                item,
                crate::importar::valor_unitario(item, true),
                &lig.motivo_pendencia,
                &lig.candidatos,
            )?;
            pendencias_identificacao += 1;
        }
        ligacoes.push(lig);
    }

    let id = tempo::novo_id();
    conn.execute(
        "INSERT INTO compra (id, fornecedor_id, chave, numero, serie, emissao, natureza, total_produtos, frete, seguro,
                             desconto, outras, ipi, icms_st, total, destinatario, xml, criado_em, criado_por, dispositivo,
                             xml_verificacao, xml_prova, autorizacao)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20,
                 'verificada', ?21, 'aguardando')",
        params![
            id, (!adiar).then_some(&fornecedor_id), nota.chave, nota.numero, nota.serie, nota.emissao, nota.natureza, nota.total_produtos,
            nota.frete, nota.seguro, nota.desconto, nota.outras, nota.ipi, nota.icms_st, nota.total,
            nota.destinatario, xml, tempo::agora(), usuario_id, dispositivo,
            serde_json::json!({
                "titular": prova.titular, "sujeito": prova.sujeito, "tipo": prova.tipo, "algoritmo": prova.algoritmo,
                "cadeia": prova.cadeia, "raiz": prova.raiz, "avisos": prova.avisos,
            }).to_string()
        ],
    )?;
    for (ordem, (item, lig)) in itens.iter().zip(&ligacoes).enumerate() {
        let gtins_json = serde_json::to_string(&item.gtins).unwrap_or_else(|_| "[]".to_string());
        let pendencia = lig
            .acao
            .is_empty()
            .then(|| serde_json::json!({"motivo":lig.motivo_pendencia, "candidatas":lig.candidatos}).to_string());
        conn.execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, gtin, gtin_tributavel, origem_gtin,
                                      origem_gtin_tributavel, gtins_json, descricao, ncm, cest, cfop, unidade,
                                      origem, cst_icms, cst_pis, quantidade, valor_produtos, frete, seguro, desconto,
                                      outras, ipi, icms_st, acao, produto_id, achado_por, fator, pendencia_inicial)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21,
                     ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30)",
            params![
                tempo::novo_id(),
                id,
                ordem as i64,
                item.codigo,
                item.gtin,
                item.gtin_tributavel,
                item.origem_comercial,
                item.origem_tributavel,
                gtins_json,
                item.descricao,
                item.ncm,
                item.cest,
                item.cfop,
                item.unidade,
                item.origem,
                item.cst_icms,
                item.cst_pis,
                item.quantidade,
                item.valor_produtos,
                item.frete,
                item.seguro,
                item.desconto,
                item.outras,
                item.ipi,
                item.icms_st,
                lig.acao,
                lig.produto_id,
                lig.achado_por,
                lig.fator,
                pendencia
            ],
        )?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "compra.importar",
        "compra",
        &id,
        &[format!("NF {} · {} itens · {}", nota.numero, itens.len(), numeros::escrever_dinheiro(nota.total))],
    )?;
    operacao_inteira::separar(conn)?;
    Ok(CompraCriada { id, numero: nota.numero.clone(), pecas_cadastradas, pendencias_identificacao })
}

fn cadastrar_item_novo(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    fornecedor_id: &str,
    nota: &NotaXml,
    item: &ItemXml,
    gtins: &[produtos::GtinFicha],
) -> Resultado<String> {
    let custo = numeros::soma([
        item.valor_produtos,
        -item.desconto,
        item.frete,
        item.seguro,
        item.outras,
        item.ipi,
        item.icms_st,
    ])?;
    let e = &nota.emitente;
    let nome = if e.fantasia.is_empty() { &e.nome } else { &e.fantasia };
    cadastrar_peca_da_importacao(
        conn,
        dispositivo,
        usuario_id,
        fornecedor_id,
        nome,
        &nota.numero,
        item,
        gtins,
        custo_unitario(custo, item.quantidade),
    )
}

/// Verifica se já existe registro provisório pendente de ambiguidade/conflito
/// para o mesmo fornecedor, código compactado e descrição compactada.
/// Achado 8: ignora pendência antiga `sem_vinculo` (vinda de Peças sem
/// "Peças do fornecedor"), que na Opção C não trava o cadastro automático.
/// 016 T032 (D27, R8): a descartada conta (lembrada): o item não vira peça sozinho.
fn pendencia_aberta_do_item(
    conn: &Connection,
    fornecedor_doc: &str,
    codigo_compacto: &str,
    descricao_compacta: &str,
) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM xml_pendencia_identificacao
          WHERE ((situacao = 'pendente' AND motivo <> 'sem_vinculo') OR situacao = 'descartada')
            AND fornecedor_documento = ?1
            AND codigo_compacto = ?2
            AND descricao_compacta = ?3)",
        params![fornecedor_doc, codigo_compacto, descricao_compacta],
        |l| l.get(0),
    )?)
}

/// T111 (Opção C — Regra 2): cadastra automaticamente uma peça nova a partir
/// de um item inequívoco da NF-e de compra, preservando todos os dados do XML,
/// estoque 0, vínculo ao fornecedor e auditoria `produto.importar_compra`.
#[allow(clippy::too_many_arguments)]
fn cadastrar_peca_da_importacao(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    fornecedor_id: &str,
    fornecedor_nome: &str,
    numero_nfe: &str,
    item: &ItemXml,
    gtins_ficha: &[produtos::GtinFicha],
    custo: i64,
) -> Resultado<String> {
    let f = crate::importar::ficha_do_item(conn, item, &item.gtin, gtins_ficha, custo, false)?;
    let pid = produtos::salvar(conn, dispositivo, usuario_id, &f)?;
    produtos::registrar_gtins_xml(conn, &pid, gtins_ficha)?;
    let compacto = texto::compactar(&item.codigo);
    if !fornecedor_id.is_empty() && !compacto.is_empty() {
        crate::catalogo::codigos::vincular_fornecedor(
            conn,
            fornecedor_id,
            item.codigo.trim(),
            &pid,
            1000,
            crate::catalogo::codigos::JaLigado::Manter,
        )?;
        produtos::atualizar_indice_busca(conn, &pid)?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "produto.importar_compra",
        "produto",
        &pid,
        &[format!(
            "Cadastrada na importação da NF {} · fornecedor {} · código {}",
            numero_nfe,
            fornecedor_nome,
            if item.codigo.trim().is_empty() { "—" } else { item.codigo.trim() }
        )],
    )?;
    Ok(pid)
}

/// Se a nota trouxe frete/seguro/desconto/outras só no total, divide entre
/// os itens pelo valor de cada um.
fn ratear_do_cabecalho(nota: &NotaXml, mut itens: Vec<ItemXml>) -> Resultado<Vec<ItemXml>> {
    let comprados: Vec<_> = itens.iter().enumerate().filter(|(_, it)| !conserto(&it.cfop)).map(|(i, _)| i).collect();
    let pesos: Vec<i64> = comprados.iter().map(|&i| itens[i].valor_produtos.max(0)).collect();
    let mut aplicar = |total: i64, pegar: fn(&mut ItemXml) -> &mut i64| -> Resultado<()> {
        let soma = numeros::soma(itens.iter_mut().map(|i| *pegar(i)))?;
        if soma == 0 && total > 0 {
            for (&i, parte) in comprados.iter().zip(ratear(total, &pesos)) {
                *pegar(&mut itens[i]) = parte;
            }
        }
        Ok(())
    };
    aplicar(nota.frete, |i| &mut i.frete)?;
    aplicar(nota.seguro, |i| &mut i.seguro)?;
    aplicar(nota.desconto, |i| &mut i.desconto)?;
    aplicar(nota.outras, |i| &mut i.outras)?;
    Ok(itens)
}

/// Divide `total` em partes proporcionais aos pesos, sem perder centavos
/// (as sobras vão para os maiores restos).
pub fn ratear(total: i64, pesos: &[i64]) -> Vec<i64> {
    // Somas em i128: nenhuma quantidade de itens "dá a volta" (R-10).
    let soma: i128 = pesos.iter().map(|p| *p as i128).sum();
    if pesos.is_empty() {
        return vec![];
    }
    if soma <= 0 {
        // sem valores: divide igual
        let n = pesos.len() as i64;
        return (0..n).map(|i| total / n + if i < total % n { 1 } else { 0 }).collect();
    }
    let mut partes: Vec<i64> =
        pesos.iter().map(|p| crate::numeros::saturar(total as i128 * *p as i128 / soma)).collect();
    let mut sobra = total as i128 - partes.iter().map(|p| *p as i128).sum::<i128>();
    let mut restos: Vec<(usize, i128)> =
        pesos.iter().enumerate().map(|(i, p)| (i, (total as i128 * *p as i128) % soma)).collect();
    restos.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (i, _) in restos {
        if sobra <= 0 {
            break;
        }
        partes[i] += 1;
        sobra -= 1;
    }
    partes
}

/// D-13: códigos (compactados) que aparecem na mesma nota em itens com
/// descrições diferentes. Esses não ligam sozinhos pelo código do
/// fornecedor nem gravam a ligação ao lançar: são peças diferentes.
fn codigos_ambiguos<'a>(itens: impl Iterator<Item = (&'a str, &'a str)>) -> HashSet<String> {
    let mut vistos: HashMap<String, HashSet<String>> = HashMap::new();
    for (codigo, descricao) in itens {
        let c = texto::compactar(codigo);
        if !c.is_empty() {
            vistos.entry(c).or_default().insert(texto::compactar(descricao));
        }
    }
    vistos.into_iter().filter(|(_, d)| d.len() > 1).map(|(c, _)| c).collect()
}

fn gtins_ambiguos(itens: &[ItemXml]) -> HashSet<String> {
    let mut vistos: HashMap<String, HashSet<String>> = HashMap::new();
    for item in itens.iter().filter(|it| !conserto(&it.cfop)) {
        let desc = texto::compactar(&item.descricao);
        for g in crate::importar::gtins_para_ficha(&item.gtins, &item.gtin) {
            if !g.gtin.is_empty() {
                for chave in g.chaves() {
                    vistos.entry(chave).or_default().insert(desc.clone());
                }
            }
        }
    }
    vistos.into_iter().filter(|(_, d)| d.len() > 1).map(|(g, _)| g).collect()
}

/// N06-b (a): a entrada de compra não liga sozinha uma peça desativada (o
/// estoque entraria numa peça que não aparece na busca nem na reposição). O
/// item vira pendência `peca_desativada`, com a peça como candidata; resolver
/// segue o A07 (reativar a peça ou escolher outra).
fn ligar_se_ativa(conn: &Connection, pid: String, achado_por: &str, fator: i64) -> Resultado<LigacaoAutomatica> {
    if let Some(motivo) = importar::impedimento_da_peca(conn, &pid)? {
        return Ok(LigacaoAutomatica {
            acao: String::new(),
            produto_id: None,
            achado_por: String::new(),
            fator: 1000,
            motivo_pendencia: motivo.into(),
            candidatos: if motivo == "servico" { vec![] } else { vec![pid] },
        });
    }
    Ok(LigacaoAutomatica {
        acao: "ligar".into(),
        produto_id: Some(pid),
        achado_por: achado_por.into(),
        fator,
        motivo_pendencia: String::new(),
        candidatos: Vec::new(),
    })
}

struct LigacaoAutomatica {
    acao: String,
    produto_id: Option<String>,
    achado_por: String,
    fator: i64,
    motivo_pendencia: String,
    candidatos: Vec<String>,
}

/// Tenta achar a peça do item: GTIN exato e inequívoco e vínculo do fornecedor
/// (sem conflito entre eles) → código original/equivalente.
/// Nunca associa automaticamente quando houver ambiguidade nem confunde `cProd`
/// com código interno.
fn ligar_sozinho(
    conn: &Connection,
    fornecedor_id: &str,
    item: &ItemXml,
    ambiguo: bool,
    gtin_ambiguo: bool,
) -> Resultado<LigacaoAutomatica> {
    use crate::catalogo::codigos::BuscaId;

    let compacto = texto::compactar(&item.codigo);
    // R12 (DP-41): o código deste fornecedor está em disputa efetiva entre dois caixas: não liga sozinho; pendência
    // com as candidatas (o gerente escolhe a ligação nas Diferenças, ou resolve a pendência só desta vez).
    if !compacto.is_empty() {
        if let Some(candidatos) = crate::catalogo::codigos::fornecedor_em_disputa(conn, fornecedor_id, &compacto)? {
            return Ok(LigacaoAutomatica {
                acao: String::new(),
                produto_id: None,
                achado_por: String::new(),
                fator: 1000,
                motivo_pendencia: "ligacao_em_disputa".into(),
                candidatos,
            });
        }
    }
    let gtin_busca = if gtin_ambiguo {
        BuscaId::Ambiguo(Vec::new())
    } else {
        crate::importar::peca_por_gtins_inequivoco(conn, &item.gtins, &item.gtin)?
    };
    let forn_ligado: Option<(String, i64)> = if !compacto.is_empty() && !ambiguo {
        crate::catalogo::codigos::vinculo_do_fornecedor(conn, fornecedor_id, &compacto)?
    } else {
        None
    };

    if let BuscaId::Ambiguo(cands) = gtin_busca {
        return Ok(LigacaoAutomatica {
            acao: String::new(),
            produto_id: None,
            achado_por: String::new(),
            fator: 1000,
            motivo_pendencia: "gtin_ambiguo".into(),
            candidatos: cands,
        });
    }

    if let (BuscaId::Unico(pid_gtin), Some((pid_forn, _))) = (&gtin_busca, &forn_ligado) {
        if pid_gtin != pid_forn {
            return Ok(LigacaoAutomatica {
                acao: String::new(),
                produto_id: None,
                achado_por: String::new(),
                fator: 1000,
                motivo_pendencia: "conflito_gtin_fornecedor".into(),
                candidatos: vec![pid_gtin.clone(), pid_forn.clone()],
            });
        }
    }

    // Vínculo prévio do mesmo fornecedor (com o seu fator) quando concorda com o GTIN ou quando não há GTIN.
    if let Some((pid, fator)) = forn_ligado {
        return ligar_se_ativa(conn, pid, "fornecedor", fator);
    }

    // GTIN exato e inequívoco antes de qualquer outra forma.
    if let BuscaId::Unico(pid) = gtin_busca {
        return ligar_se_ativa(conn, pid, "barras", 1000);
    }

    if ambiguo {
        return Ok(LigacaoAutomatica {
            acao: String::new(),
            produto_id: None,
            achado_por: String::new(),
            fator: 1000,
            motivo_pendencia: "codigo_repetido".into(),
            candidatos: Vec::new(),
        });
    }

    if compacto.len() >= 3 {
        let mut candidatos_cod = crate::catalogo::codigos::candidatos_por_codigo_original(conn, &compacto)?;
        if candidatos_cod.len() == 1 {
            return ligar_se_ativa(conn, candidatos_cod.remove(0), "codigo", 1000);
        } else if candidatos_cod.len() > 1 {
            return Ok(LigacaoAutomatica {
                acao: String::new(),
                produto_id: None,
                achado_por: String::new(),
                fator: 1000,
                motivo_pendencia: "codigo_ambiguo".into(),
                candidatos: candidatos_cod,
            });
        }
    }

    Ok(LigacaoAutomatica {
        acao: String::new(),
        produto_id: None,
        achado_por: String::new(),
        fator: 1000,
        motivo_pendencia: "sem_vinculo".into(),
        candidatos: Vec::new(),
    })
}

// ---------------------------------------------------------------------------
// PEND-09: assinatura verificada e autorização da SEFAZ (D5, D7).
// ---------------------------------------------------------------------------

/// Predicado SQL para compras em rascunho (de XML) cuja autorização na SEFAZ
/// ainda não foi comprovada nem negada. Fonte única entre a tela inicial
/// (`avisos::do_dia`) e a tela de Compras (`compras_listar`).
const SQL_AGUARDANDO_AUTORIZACAO: &str = "situacao = 'rascunho' AND xml <> '' \
     AND autorizacao NOT IN ('confirmada_gerente', 'comprovada_sefaz', 'anterior', 'negada')";

/// Diz se a situação de autorização permite lançar a compra no estoque.
pub(crate) fn autorizacao_permite_lancar(tem_xml: bool, autorizacao: &str) -> bool {
    !tem_xml || matches!(autorizacao, "confirmada_gerente" | "comprovada_sefaz" | "anterior")
}

/// T2-3 (D11): o mesmo que [`autorizacao_permite_lancar`], em SQL, sobre a compra `c` (o filtro "Prontas para lançar"
/// vai na consulta, antes do limite). Os testes conferem os dois para todas as situações.
pub(crate) const SQL_AUTORIZACAO_PERMITE: &str =
    "(c.xml = '' OR c.autorizacao IN ('confirmada_gerente', 'comprovada_sefaz', 'anterior'))";

/// D11 (P-7): o item `i` da compra `c` está **sem decisão no estado efetivo**: `acao = ''`, a menos que a leitura o
/// religue como `itens_banco` faz. Sem ficha de fornecedor, só vale o CNPJ da própria chave e a mesma nota.
/// Com ficha, um código sem alfanuméricos também exige a mesma nota. É a fonte única
/// da coluna "pendentes", do filtro "Prontas para lançar" e das notas destravadas pelo lote.
// 016 T094: no rascunho, o item ligado a uma peça apagada conta como sem decisão (como no `itens_banco`).
pub(crate) const SQL_ITEM_SEM_DECISAO: &str = "(NOT rustinho_conserto(i.cfop) AND (
      (c.situacao = 'rascunho' AND i.acao IN ('ligar', 'nova')
      AND i.produto_id IN (SELECT produto_id FROM produto_apagado))
   OR (i.acao = '' AND NOT (i.produto_id IS NULL
      AND c.situacao = 'rascunho'
      AND EXISTS (SELECT 1 FROM xml_pendencia_identificacao x
                    JOIN produto p ON p.id = x.produto_id AND p.ativo = 1 AND p.tipo <> 'servico'
                   WHERE x.fornecedor_id IS c.fornecedor_id
                     AND ((c.fornecedor_id IS NOT NULL AND (x.chave_nfe = c.chave OR x.codigo_compacto <> ''))
                       OR (c.fornecedor_id IS NULL AND length(c.chave) = 44 AND x.chave_nfe = c.chave
                           AND x.fornecedor_documento = upper(substr(c.chave, 7, 14))))
                     AND x.codigo_compacto = rustinho_compactar(i.codigo_fornecedor)
                     AND x.descricao_compacta = rustinho_compactar(i.descricao)
                     AND x.situacao = 'resolvida' AND x.produto_id IS NOT NULL)))))";

/// D11: quantos itens da compra estão sem decisão no estado efetivo (o número que a compra aberta mostra).
#[cfg(test)]
pub fn itens_sem_decisao_efetivos(conn: &Connection, compra_id: &str) -> Resultado<i64> {
    Ok(conn.query_row(
        &format!(
            "SELECT COUNT(*) FROM compra_item i JOIN compra c ON c.id = i.compra_id
              WHERE i.compra_id = ?1 AND {SQL_ITEM_SEM_DECISAO}"
        ),
        [compra_id],
        |l| l.get(0),
    )?)
}

/// D11: os rascunhos com algum item sem decisão no estado efetivo (o lote compara o antes e o depois: as destravadas).
pub(crate) fn rascunhos_com_item_sem_decisao(conn: &Connection) -> Resultado<std::collections::BTreeSet<String>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT c.id FROM compra c
          WHERE c.situacao = 'rascunho'
            AND EXISTS (SELECT 1 FROM compra_item i WHERE i.compra_id = c.id AND {SQL_ITEM_SEM_DECISAO})"
    ))?;
    let ids = stmt.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// D11 e T2-3: das compras dadas, quantas estão prontas para lançar (sem item sem decisão e com a autorização que
/// deixa lançar). As outras esperam a autorização (o Fim do lote as conta à parte).
pub(crate) fn prontas_entre(conn: &Connection, ids: &[String]) -> Resultado<i64> {
    let mut n = 0;
    for id in ids {
        let pronta: bool = conn.query_row(
            &format!(
                "SELECT EXISTS(SELECT 1 FROM compra c WHERE c.id = ?1 AND c.situacao = 'rascunho'
                    AND {SQL_AUTORIZACAO_PERMITE}
                    AND NOT EXISTS (SELECT 1 FROM compra_item i WHERE i.compra_id = c.id AND {SQL_ITEM_SEM_DECISAO}))"
            ),
            [id],
            |l| l.get(0),
        )?;
        n += i64::from(pronta);
    }
    Ok(n)
}

/// Quantas notas de compra em rascunho (de XML) aguardam a conferência da autorização.
pub fn contar_aguardando_autorizacao(conn: &Connection) -> Resultado<i64> {
    Ok(conn.query_row(&format!("SELECT COUNT(*) FROM compra WHERE {SQL_AGUARDANDO_AUTORIZACAO}"), [], |l| l.get(0))?)
}

/// Contagem exata das compras pendentes de conferência ou bloqueadas (O(1) em SQL,
/// sem limite de listagem).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComprasContagem {
    pub aguardando_autorizacao: i64,
    pub negadas: i64,
}

/// Devolve a contagem exata de notas aguardando conferência da autorização e notas bloqueadas.
pub fn contagem(conn: &Connection) -> Resultado<ComprasContagem> {
    let aguardando_autorizacao = contar_aguardando_autorizacao(conn)?;
    let negadas: i64 = conn.query_row(
        "SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho' AND xml <> '' AND autorizacao = 'negada'",
        [],
        |l| l.get(0),
    )?;
    Ok(ComprasContagem { aguardando_autorizacao, negadas })
}

/// Quando houver exatamente uma nota aguardando conferência da autorização,
/// devolve o `id` dela (para a notificação levar direto à conferência).
pub fn unica_aguardando_autorizacao(conn: &Connection) -> Resultado<Option<String>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT id FROM compra WHERE {SQL_AGUARDANDO_AUTORIZACAO} ORDER BY emissao DESC, criado_em DESC LIMIT 2"
    ))?;
    let ids: Vec<String> = stmt.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(if ids.len() == 1 { ids.into_iter().next() } else { None })
}

/// O que se sabe da nota da compra.
pub struct SituacaoFiscal {
    pub tem_xml: bool,
    pub verificacao: String,
    pub prova: serde_json::Value,
    pub autorizacao: String,
    pub dados: serde_json::Value,
}

impl SituacaoFiscal {
    /// Por que a compra não pode ser lançada (None = pode).
    pub fn bloqueio(&self) -> Option<String> {
        if autorizacao_permite_lancar(self.tem_xml, &self.autorizacao) {
            return None;
        }
        match self.autorizacao.as_str() {
            "negada" => Some(
                "Esta nota foi conferida no portal como rejeitada, cancelada ou denegada: ela não pode entrar no estoque nem no financeiro. Descarte a importação."
                    .into(),
            ),
            _ => Some(
                "A autorização desta nota pela SEFAZ ainda não foi comprovada. O gerente precisa conferir a chave no portal da NF-e e registrar a conferência antes de lançar."
                    .into(),
            ),
        }
    }

    pub fn assinatura_texto(&self) -> String {
        if !self.tem_xml {
            return String::new();
        }
        if self.verificacao == "verificada" {
            let tipo = self.prova["tipo"].as_str().unwrap_or("");
            format!(
                "Assinatura digital do emitente conferida{}",
                if tipo.is_empty() { String::new() } else { format!(" · certificado {tipo}") }
            )
        } else {
            "Importada antes da verificação da assinatura digital".into()
        }
    }

    pub fn autorizacao_texto(&self) -> String {
        if !self.tem_xml {
            return String::new();
        }
        match self.autorizacao.as_str() {
            "aguardando" => "Autorização da SEFAZ ainda não comprovada".into(),
            "confirmada_gerente" => format!(
                "Conferência humana do gerente {} no portal da NF-e em {} (não é prova automática da SEFAZ)",
                self.dados["gerente"].as_str().unwrap_or(""),
                self.dados["conferido_em_br"].as_str().unwrap_or("")
            ),
            "negada" => format!(
                "Conferida no portal como {} pelo gerente {}: não pode ser lançada",
                self.dados["situacao"].as_str().unwrap_or("negada"),
                self.dados["gerente"].as_str().unwrap_or("")
            ),
            "comprovada_sefaz" => "Autorização comprovada na SEFAZ".into(),
            _ => String::new(),
        }
    }
}

pub fn situacao_fiscal(conn: &Connection, id: &str) -> Resultado<SituacaoFiscal> {
    let (xml_vazio, verificacao, prova, autorizacao, dados): (bool, String, String, String, String) = conn
        .query_row(
            "SELECT xml = '', xml_verificacao, xml_prova, autorizacao, autorizacao_dados FROM compra WHERE id = ?1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Compra".into()))?;
    let json = |t: &str| serde_json::from_str(t).unwrap_or(serde_json::Value::Null);
    Ok(SituacaoFiscal { tem_xml: !xml_vazio, verificacao, prova: json(&prova), autorizacao, dados: json(&dados) })
}

/// "dd/mm/aaaa hh:mm" → "aaaa-mm-dd hh:mm" (hora local), ou None se inválida.
fn data_hora_local(t: &str) -> Option<String> {
    let (d, h) = t.trim().split_once(' ')?;
    let p: Vec<&str> = d.split('/').collect();
    let q: Vec<&str> = h.trim().split(':').collect();
    if p.len() != 3
        || q.len() != 2
        || p[0].len() != 2
        || p[1].len() != 2
        || p[2].len() != 4
        || q[0].len() != 2
        || q[1].len() != 2
    {
        return None;
    }
    let n = |x: &str| x.parse::<u16>().ok();
    let (dia, mes, ano, hora, minuto) = (n(p[0])?, n(p[1])?, n(p[2])?, n(q[0])?, n(q[1])?);
    let mes_t = time::Month::try_from(mes as u8).ok()?;
    time::Date::from_calendar_date(ano as i32, mes_t, dia as u8).ok()?;
    if hora > 23 || minuto > 59 {
        return None;
    }
    Some(format!("{ano:04}-{mes:02}-{dia:02} {hora:02}:{minuto:02}"))
}

/// O que o gerente conferiu no portal da NF-e (D7).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Conferencia {
    pub id: String,
    /// "autorizada", "rejeitada", "cancelada" ou "denegada".
    pub situacao: String,
    /// Número do protocolo visto no portal (obrigatório para "autorizada").
    #[serde(default)]
    pub protocolo: String,
    /// Data e hora da conferência: "dd/mm/aaaa hh:mm" (hora deste computador).
    pub conferido_em: String,
}

/// D7 (provisória, até o PEND-15): registra a conferência humana do gerente.
/// `gerente_id` tem de ser de um gerente ativo autenticado **no ato** (a API
/// confere a senha). Só "autorizada" com chave e protocolo iguais aos do XML
/// libera; rejeitada/cancelada/denegada gravam `negada`, que nunca mais é
/// liberada por este caminho.
pub fn registrar_conferencia(conn: &Connection, dispositivo: &str, gerente_id: &str, c: &Conferencia) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "compra", &c.id)?;
    let gerente: Option<String> = conn
        .query_row("SELECT nome FROM usuario WHERE id = ?1 AND gerente = 1 AND ativo = 1", [gerente_id], |l| l.get(0))
        .optional()?;
    let Some(gerente) = gerente else {
        return Err(Erro::campo("senha", "Só o gerente pode registrar a conferência da nota no portal."));
    };
    let cab = cabecalho(conn, &c.id)?;
    if cab.situacao != "rascunho" {
        return Err(Erro::validacao("Esta compra não está mais em rascunho."));
    }
    let atual = situacao_fiscal(conn, &c.id)?;
    if !atual.tem_xml {
        return Err(Erro::validacao("Esta compra não veio de um XML."));
    }
    match atual.autorizacao.as_str() {
        "aguardando" => {}
        "negada" => {
            return Err(Erro::validacao(
                "Esta nota já foi registrada como rejeitada, cancelada ou denegada e não pode ser liberada.",
            ))
        }
        _ => return Err(Erro::validacao("A autorização desta nota já está registrada.")),
    }
    let situacao = c.situacao.trim();
    if !matches!(situacao, "autorizada" | "rejeitada" | "cancelada" | "denegada") {
        return Err(Erro::campo("situacao", "Escolha o que o portal mostrou."));
    }
    // Data e hora da conferência: não pode ser no futuro.
    let quando = data_hora_local(&c.conferido_em)
        .ok_or_else(|| Erro::campo("conferidoEm", "Informe a data e a hora da conferência (dd/mm/aaaa hh:mm)."))?;
    let limite: String =
        conn.query_row("SELECT strftime('%Y-%m-%d %H:%M', 'now', 'localtime', '+5 minutes')", [], |l| l.get(0))?;
    if quando > limite {
        return Err(Erro::campo("conferidoEm", "A conferência não pode estar no futuro."));
    }
    let xml: String = conn.query_row("SELECT xml FROM compra WHERE id = ?1", [&c.id], |l| l.get(0))?;
    let nota = nfe_xml::ler(&xml).map_err(Erro::validacao)?;
    let protocolo = documento::digitos(&c.protocolo);
    if situacao == "autorizada" {
        if protocolo.is_empty() {
            return Err(Erro::campo("protocolo", "Digite o número do protocolo de autorização que o portal mostrou."));
        }
        if protocolo != nota.protocolo {
            return Err(Erro::campo(
                "protocolo",
                "Este protocolo não é o desta nota. Confira no portal da NF-e pela chave de acesso.",
            ));
        }
    }
    let novo = if situacao == "autorizada" { "confirmada_gerente" } else { "negada" };
    let dados = serde_json::json!({
        "gerente_id": gerente_id, "gerente": gerente, "situacao": situacao, "chave": nota.chave,
        "protocolo": protocolo, "conferido_em": quando, "conferido_em_br": c.conferido_em.trim(),
        "registrado_em": tempo::agora(), "tipo": "conferencia_humana",
    });
    conn.execute(
        "UPDATE compra SET autorizacao = ?2, autorizacao_dados = ?3 WHERE id = ?1",
        params![c.id, novo, dados.to_string()],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(gerente_id),
        "compra.autorizacao",
        "compra",
        &c.id,
        &[format!(
            "Conferência humana no portal da NF-e (não é prova automática da SEFAZ): {situacao}; chave {}; protocolo {}; conferido em {}; gerente {gerente}",
            nota.chave,
            if protocolo.is_empty() { "-".into() } else { protocolo.clone() },
            c.conferido_em.trim()
        )],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Ler para a tela.
// ---------------------------------------------------------------------------

// A mesma seleção de desfazer_da_compra. Leitura feita na consulta, fora da
// resposta de lançamento que fica gravada para não repetir a operação.
fn encomendas_da_nota(conn: &Connection, id: &str) -> Resultado<Vec<serde_json::Value>> {
    let mut consulta = conn.prepare(
        "SELECT numero, cliente_nome, descricao, avisado_em IS NULL
           FROM encomenda WHERE compra_id = ?1 AND situacao = 'chegou' ORDER BY numero",
    )?;
    let linhas = consulta.query_map([id], |l| {
        Ok(serde_json::json!({
            "numero": l.get::<_, i64>(0)?, "cliente": l.get::<_, String>(1)?,
            "peca": l.get::<_, String>(2)?, "semAviso": l.get::<_, bool>(3)?
        }))
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompraFicha {
    pub id: String,
    pub situacao: String,
    pub fornecedor_id: String,
    pub fornecedor: String,
    pub fornecedor_documento: String,
    pub fornecedor_cidade: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fornecedores_possiveis: Vec<primeiro_xml::Possivel>,
    pub chave: String,
    pub numero: String,
    pub serie: String,
    pub emissao: String,
    pub natureza: String,
    pub total_produtos: String,
    pub frete: String,
    pub ipi: String,
    pub icms_st: String,
    pub desconto: String,
    pub outras: String,
    pub total: String,
    pub frete_extra: String,
    pub atualizar_precos: bool,
    pub observacoes: String,
    /// Aviso quando a nota não é para o CNPJ da loja.
    pub aviso_destinatario: String,
    pub aviso_operacao: String,
    /// O que conferir ao estornar (veja `aviso_estorno`); vazio na maioria das compras.
    pub aviso_estorno: String,
    /// Algum item entra no estoque (no rascunho) ou entrou (na lançada e na estornada)? Falso na nota da entrega futura
    /// lançada só com as parcelas.
    pub entra_no_estoque: bool,
    /// PEND-09: "verificada" (assinatura do emitente conferida) ou
    /// "nao_verificada" (importada antes da verificação, D5).
    pub verificacao: String,
    /// Linha curta sobre a assinatura (ex.: "Assinatura do emitente conferida · A1").
    pub assinatura_texto: String,
    /// "anterior", "aguardando", "confirmada_gerente", "negada", "comprovada_sefaz".
    pub autorizacao: String,
    /// Linha curta sobre a autorização da SEFAZ.
    pub autorizacao_texto: String,
    /// A compra pode ser lançada agora? (só a autorização; os itens à parte)
    pub pode_lancar: bool,
    pub motivo_bloqueio: String,
    pub itens: Vec<ItemFicha>,
    pub pendentes: i64,
    pub novas: i64,
    pub ignorados: i64,
    pub custo_total: String,
    pub lancada_em: String,
    pub lancada_por: String,
    pub historico: Vec<auditoria::Registro>,
    /// Parcelas da nota (duplicatas do XML): "001 · vence 07/11/2026 · R$ 550,25".
    pub duplicatas: Vec<String>,
    pub sem_vencimento: Vec<usize>,
    pub parcelas_divergentes: bool,
    pub total_comprado: String,
    pub diferenca_parcelas: String,
    /// Lançar as duplicatas no A pagar ao lançar a compra.
    pub gerar_pagar: bool,
    /// Já lançada: parcelas no A pagar (quantas).
    pub parcelas_pagar: i64,
    /// Contas que o estorno cancela, ou que ele já cancelou.
    pub parcelas_estorno: i64,
    /// T111 (Achado 9c): em rascunho, há pelo menos uma peça provisória criada
    /// na importação que será removida/desativada ao descartar esta compra?
    pub tem_provisorias_descartaveis: bool,
    /// R2 (`REC-1`): assinatura determinística do estado atual da compra e seus itens
    /// para detectar alterações concorrentes ao retomar um rascunho.
    pub revisao_base: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemFicha {
    pub id: String,
    pub ordem: i64,
    pub codigo_fornecedor: String,
    pub gtin: String,
    pub descricao: String,
    pub ncm: String,
    pub cest: String,
    pub cfop: String,
    pub conserto: bool,
    pub unidade: String,
    pub quantidade: String,
    pub valor_unitario: String,
    pub valor_produtos: String,
    pub despesas: String,
    pub acao: String,
    pub achado_por: String,
    /// T111 (Achado 9b): motivo legível da pendência de identificação quando `acao == ""`.
    pub motivo_pendencia: String,
    pub fator: String,
    /// Quantas peças entram no estoque.
    pub quantidade_pecas: String,
    /// Custo de cada peça, já com frete, IPI e ST.
    pub custo_unitario: String,
    pub monofasico: bool,
    pub peca: Option<PecaLigada>,
    /// "Cadastrar nova" que ainda vai ser cadastrada ao lançar: ela fica sem preço de revenda (a primeira tabela não tem
    /// lucro sugerido, ou o item não tem custo)?
    pub nova_sem_preco: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PecaLigada {
    pub id: String,
    pub codigo: String,
    pub nome: String,
    pub marca: String,
    pub unidade: String,
    pub estoque: String,
    pub custo_atual: String,
    pub preco_atual: String,
    /// Preço de revenda depois da compra (se "atualizar preços" estiver marcado).
    pub preco_novo: String,
    /// Variação do custo em % ("+12,5" / "-3").
    pub variacao_custo: String,
    pub custo_subiu: bool,
    /// O custo novo é menor: a tela pergunta se o preço baixa junto.
    pub custo_baixou: bool,
    /// Escolha da tela: baixar o preço pelo % (true) ou manter (false).
    pub baixar_preco: bool,
    /// Preço se baixar pelo % (para mostrar na pergunta).
    pub preco_se_baixar: String,
}

struct ItemBanco {
    id: String,
    ordem: i64,
    codigo_fornecedor: String,
    gtin: String,
    gtins_json: String,
    descricao: String,
    ncm: String,
    cest: String,
    cfop: String,
    unidade: String,
    origem: i64,
    cst_pis: String,
    quantidade: i64,
    valor_produtos: i64,
    frete: i64,
    seguro: i64,
    desconto: i64,
    outras: i64,
    ipi: i64,
    icms_st: i64,
    acao: String,
    produto_id: Option<String>,
    achado_por: String,
    fator: i64,
    baixar_preco: bool,
    /// 016 T094 (análise 37, achado 3; D-T094 do dono, 13/12): o item do rascunho estava ligado a uma peça que foi
    /// apagada. Na leitura ele volta a pedir a peça (sem decisão), e nada é lançado até escolherem outra.
    peca_apagada: bool,
}

/// O texto do item que voltou a pedir a peça porque a dele foi apagada (T094).
const TEXTO_PECA_APAGADA: &str = "A peça deste item foi apagada. Escolha outra peça ou cadastre uma nova.";

impl ItemBanco {
    fn peca_do_custo(&self) -> Option<&str> {
        if self.acao == "ligar" || (self.acao == "nova" && self.achado_por == "importacao") {
            self.produto_id.as_deref().filter(|id| !id.is_empty())
        } else {
            None
        }
    }

    /// Valor que a loja pagou pelo item, sem o frete pago à parte.
    fn custo_nota(&self) -> Resultado<i64> {
        numeros::soma([
            self.valor_produtos,
            -self.desconto,
            self.frete,
            self.seguro,
            self.outras,
            self.ipi,
            self.icms_st,
        ])
    }
    /// Quantidade de peças (milésimos).
    fn pecas(&self) -> i64 {
        crate::numeros::saturar((self.quantidade as i128 * self.fator as i128 + 500) / 1000)
    }
    fn gtins_ficha(&self) -> Vec<produtos::GtinFicha> {
        serde_json::from_str::<Vec<nfe_xml::GtinXml>>(&self.gtins_json)
            .unwrap_or_default()
            .into_iter()
            .map(|g| produtos::GtinFicha { gtin: g.codigo, tipo: g.tipo, origem: g.origem })
            .collect()
    }
}

fn itens_banco(conn: &Connection, compra_id: &str) -> Resultado<Vec<ItemBanco>> {
    let mut c = conn.prepare_cached(
        "SELECT id, ordem, codigo_fornecedor, gtin, descricao, ncm, cest, cfop, unidade, origem, cst_pis, quantidade,
                valor_produtos, frete, seguro, desconto, outras, ipi, icms_st, acao, produto_id, achado_por, fator,
                baixar_preco, COALESCE(gtins_json, '[]')
           FROM compra_item WHERE compra_id = ?1 ORDER BY ordem",
    )?;
    let linhas = c.query_map([compra_id], |l| {
        Ok(ItemBanco {
            id: l.get(0)?,
            ordem: l.get(1)?,
            codigo_fornecedor: l.get(2)?,
            gtin: l.get(3)?,
            gtins_json: l.get(24)?,
            descricao: l.get(4)?,
            ncm: l.get(5)?,
            cest: l.get(6)?,
            cfop: l.get(7)?,
            unidade: l.get(8)?,
            origem: l.get(9)?,
            cst_pis: l.get(10)?,
            quantidade: l.get(11)?,
            valor_produtos: l.get(12)?,
            frete: l.get(13)?,
            seguro: l.get(14)?,
            desconto: l.get(15)?,
            outras: l.get(16)?,
            ipi: l.get(17)?,
            icms_st: l.get(18)?,
            acao: l.get(19)?,
            produto_id: l.get(20)?,
            achado_por: l.get(21)?,
            fator: l.get(22)?,
            baixar_preco: l.get(23)?,
            peca_apagada: false,
        })
    })?;
    let mut itens: Vec<ItemBanco> = linhas.collect::<Result<_, _>>()?;
    // 016 T094: no rascunho, o item ligado a uma peça apagada volta a pedir a peça (a apagada não recebe estoque, custo
    // nem vínculo de fornecedor). A compra lançada continua mostrando a peça que entrou.
    if itens.iter().any(|i| i.produto_id.is_some() || conserto(&i.cfop)) {
        let fornecedor: Option<(String, String)> = conn
            .query_row(
                "SELECT COALESCE(fornecedor_id, ''), chave FROM compra WHERE id = ?1 AND situacao = 'rascunho'",
                [compra_id],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .optional()?;
        if let Some((fid, chave)) = fornecedor {
            for it in &mut itens {
                // A dev.3 deixou consertos ligados a peças. Só o rascunho muda.
                if conserto(&it.cfop) {
                    it.acao = "ignorar".into();
                    it.produto_id = None;
                    it.achado_por.clear();
                    it.baixar_preco = false;
                    continue;
                }
                let apagada = match &it.produto_id {
                    Some(pid) if it.acao == "ligar" || it.acao == "nova" => produtos::apagada(conn, pid)?,
                    _ => false,
                };
                if apagada {
                    it.acao.clear();
                    it.produto_id = None;
                    it.achado_por.clear();
                    it.peca_apagada = true;
                } else if it.acao == "ligar"
                    && !fid.is_empty()
                    && matches!(it.achado_por.as_str(), "codigo" | "barras" | "fornecedor")
                {
                    // COM-02. Outra compra pode ter ensinado a embalagem depois da importação.
                    // A ficha e o lançamento leem o mesmo fator. Uma escolha manual fica como está.
                    if let Some(pid) = &it.produto_id {
                        let (corrigida, _) = correcao_da_pendencia(conn, &fid, &chave, it, pid)?;
                        let codigo = texto::compactar(corrigida.as_deref().unwrap_or(&it.codigo_fornecedor));
                        if !codigo.is_empty() {
                            if let Some((vpid, fator)) =
                                crate::catalogo::codigos::vinculo_do_fornecedor(conn, &fid, &codigo)?
                            {
                                if vpid == *pid || crate::estoque::raiz(conn, &vpid)? == *pid {
                                    it.fator = fator;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if itens.iter().any(|i| i.acao.is_empty() && i.produto_id.is_none()) {
        if let Some((situacao, fornecedor_id, chave_compra)) = conn
            .query_row(
                "SELECT situacao, COALESCE(fornecedor_id, ''), chave FROM compra WHERE id = ?1",
                [compra_id],
                |l| Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, String>(2)?)),
            )
            .optional()?
        {
            if situacao == "rascunho" {
                // A linha religada já deve mostrar a escolha da peça na prévia.
                // A ordem das linhas da nota não define o preço.
                let baixar: HashSet<String> = itens
                    .iter()
                    .filter(|it| it.baixar_preco)
                    .filter_map(ItemBanco::peca_do_custo)
                    .map(str::to_owned)
                    .collect();
                for it in &mut itens {
                    if it.peca_apagada || !it.acao.is_empty() || it.produto_id.is_some() {
                        continue;
                    }
                    let cod_comp = texto::compactar(&it.codigo_fornecedor);
                    let desc_comp = texto::compactar(&it.descricao);
                    // R9: se o código tem alfanuméricos, religa qualquer rascunho pendente do mesmo
                    // fornecedor + código + descrição (não só a última chave_nfe gravada); código só
                    // de símbolos (A01) continua restrito à chave_nfe exata.
                    let resolvido: Option<(String, String)> = conn
                        .query_row(
                            "SELECT x.produto_id, x.codigo_fornecedor FROM xml_pendencia_identificacao x
                               JOIN produto p ON p.id = x.produto_id AND p.ativo = 1 AND p.tipo <> 'servico'
                              WHERE x.fornecedor_id IS NULLIF(?1, '')
                                AND ((?1 <> '' AND (x.chave_nfe = ?2 OR x.codigo_compacto <> ''))
                                  OR (?1 = '' AND length(?2) = 44 AND x.chave_nfe = ?2
                                      AND x.fornecedor_documento = upper(substr(?2, 7, 14))))
                                AND x.codigo_compacto = ?3 AND x.descricao_compacta = ?4
                                AND x.situacao = 'resolvida' AND x.produto_id IS NOT NULL
                              ORDER BY CASE WHEN x.chave_nfe = ?2 THEN 0 ELSE 1 END, x.resolvido_em DESC
                              LIMIT 1",
                            params![fornecedor_id, chave_compra, cod_comp, desc_comp],
                            |l| Ok((l.get(0)?, l.get(1)?)),
                        )
                        .optional()?;
                    if let Some((pid, codigo_atual)) = resolvido {
                        // 016 T093 (análise 37, achado 2): o item ficou pendente com o fator 1 (a peça estava
                        // desativada, ou sem peça). Religado à peça que o vínculo deste fornecedor já conhece, vale o
                        // fator da embalagem do vínculo (a caixa com 12): sem ele, o estoque e o custo entravam por
                        // unidade e o lançamento ainda gravava o fator 1 por cima do vínculo.
                        // A busca da pendência usa a chave original. A embalagem é a do código conferido.
                        let codigo = texto::compactar(&codigo_atual);
                        if !fornecedor_id.is_empty() && !codigo.is_empty() {
                            if let Some((vpid, fator)) =
                                crate::catalogo::codigos::vinculo_do_fornecedor(conn, &fornecedor_id, &codigo)?
                            {
                                if vpid == pid || crate::estoque::raiz(conn, &vpid)? == pid {
                                    it.fator = fator;
                                }
                            }
                        }
                        it.acao = "ligar".into();
                        it.baixar_preco = baixar.contains(&pid);
                        it.produto_id = Some(pid);
                        if !fornecedor_id.is_empty() {
                            it.achado_por = "fornecedor".into();
                        }
                    }
                }
            }
        }
    }
    Ok(itens)
}

/// Frete pago à parte dividido entre os itens que entram no estoque.
fn frete_extra_por_item(itens: &[ItemBanco], frete_extra: i64) -> Vec<i64> {
    if frete_extra == 0 || itens.iter().all(|i| i.acao == "ignorar") {
        return vec![0; itens.len()];
    }
    let mut pesos: Vec<_> =
        itens.iter().map(|i| if i.acao == "ignorar" { 0 } else { i.valor_produtos.max(0) }).collect();
    if pesos.iter().all(|p| *p == 0) {
        // Só brindes sem valor: rateio igual entre as linhas que entram.
        pesos = itens.iter().map(|i| i64::from(i.acao != "ignorar")).collect();
    }
    ratear(frete_extra, &pesos)
}

/// Custo de uma peça (centavos), arredondado.
fn custo_unitario(custo_total: i64, pecas_milesimos: i64) -> i64 {
    if pecas_milesimos <= 0 {
        return 0;
    }
    crate::numeros::saturar((custo_total as i128 * 1000 + pecas_milesimos as i128 / 2) / pecas_milesimos as i128)
}

/// Total da própria nota por peça, já com o frete rateado. A quantidade inclui
/// a bonificação e a conversão de cada embalagem. Só arredondar ao dividir.
fn custos_da_nota(itens: &[ItemBanco], extras: &[i64]) -> Resultado<Vec<i64>> {
    let mut por_peca = HashMap::<&str, (i64, i64)>::new();
    let mut custos = Vec::with_capacity(itens.len());
    for (it, &extra) in itens.iter().zip(extras) {
        let valor = numeros::soma([it.custo_nota()?, extra])?;
        let pecas = it.pecas();
        custos.push(custo_unitario(valor, pecas));
        if let Some(id) = it.peca_do_custo() {
            let (total, quantidade) = por_peca.entry(id).or_default();
            *total = numeros::soma([*total, valor])?;
            *quantidade = numeros::soma([*quantidade, pecas])?;
        }
    }
    for (it, custo) in itens.iter().zip(&mut custos) {
        if let Some((valor, quantidade)) = it.peca_do_custo().and_then(|id| por_peca.get(id)) {
            *custo = custo_unitario(*valor, *quantidade);
        }
    }
    Ok(custos)
}

struct Cabecalho {
    situacao: String,
    fornecedor_id: String,
    chave: String,
    frete_extra: i64,
    atualizar_precos: bool,
    numero: String,
}

/// A compra que outro computador já lançou não se muda nem se descarta aqui enquanto o lançamento não entra
/// (BUG-20261224-D2VP): as peças, os preços e o A pagar já são os que ele tinha na tela. Também não depois que o gerente
/// arquiva o lançamento que parou no meio: se o resto chegar, ele entra, e a compra mudada ou descartada aqui ficaria
/// diferente da dos outros computadores. Lançar, ela pode (`compra_lancar`), e o gerente é avisado se os dois lançamentos
/// chegarem.
fn exigir_sem_lancamento_a_caminho(conn: &Connection, id: &str) -> Resultado<()> {
    match crate::sync::chegada(conn, id, "compra_lancar")? {
        crate::sync::Chegada::Nada | crate::sync::Chegada::Entrou => Ok(()),
        crate::sync::Chegada::Arquivada => Err(Erro::validacao(
            "Esta compra foi lançada em outro computador, mas o lançamento parou no meio do caminho e foi arquivado. Para \
             ela não ficar diferente nos outros computadores, aqui ela não pode ser mudada nem descartada, só lançada, em \
             Compras. Se você não quer ficar com ela, lance a compra aqui e depois a estorne: as peças e as contas dela \
             saem. Se o resto do outro lançamento chegar, o gerente é avisado.",
        )),
        outra => Err(lancamento_a_caminho(outra)),
    }
}

/// A recusa para a compra cujo lançamento, de outro computador, ainda não entrou aqui.
fn lancamento_a_caminho(chegada: crate::sync::Chegada) -> Erro {
    Erro::validacao(match chegada {
        crate::sync::Chegada::Chegando => {
            "Esta compra já foi lançada em outro computador, e o lançamento está chegando aqui. Em instantes ela aparece \
             lançada. Se demorar, veja se o outro computador está ligado."
        }
        crate::sync::Chegada::NaoEntrou => {
            "Esta compra foi lançada em outro computador, mas o lançamento não pôde entrar aqui. Nos outros computadores ela \
             vale: o que mais for preciso com ela, faça por lá."
        }
        _ => {
            "Esta compra foi lançada em outro computador, e o lançamento ainda não entrou inteiro aqui. O gerente vê o que \
             fazer em Configurações › Simultaneidade › Caixas, nas pendências da troca de dados."
        }
    })
}

fn cabecalho(conn: &Connection, id: &str) -> Resultado<Cabecalho> {
    conn.query_row(
        "SELECT situacao, COALESCE(fornecedor_id, ''), chave, frete_extra, atualizar_precos, numero
           FROM compra WHERE id = ?1",
        [id],
        |l| {
            Ok(Cabecalho {
                situacao: l.get(0)?,
                fornecedor_id: l.get(1)?,
                chave: l.get(2)?,
                frete_extra: l.get(3)?,
                atualizar_precos: l.get(4)?,
                numero: l.get(5)?,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Erro::NaoEncontrado("Compra".into()))
}

/// Peça já foi editada manualmente ou movimentada desde o cadastro?
fn peca_ja_tocada(conn: &Connection, produto_id: &str) -> Resultado<bool> {
    let tempos: Option<(String, String)> = conn
        .query_row("SELECT criado_em, atualizado_em FROM produto WHERE id = ?1", [produto_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;
    let Some((criado_em, atualizado_em)) = tempos else {
        return Ok(false);
    };
    if criado_em != atualizado_em {
        return Ok(true);
    }
    if conn
        .query_row("SELECT EXISTS(SELECT 1 FROM estoque_movimento WHERE produto_id = ?1)", [produto_id], |l| l.get(0))?
    {
        return Ok(true);
    }
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria
          WHERE entidade = 'produto' AND entidade_id = ?1
            AND acao IN ('produto.alterar', 'compra.entrada', 'compra.estornar'))",
        [produto_id],
        |l| l.get(0),
    )?)
}

/// T111 (Achado 9c): esta peça provisória seria removida/desativada ao descartar `compra_id`?
fn peca_provisoria_descartavel(conn: &Connection, compra_id: &str, produto_id: &str) -> Resultado<bool> {
    let ativa: bool = conn
        .query_row("SELECT ativo FROM produto WHERE id = ?1", [produto_id], |l| Ok(l.get::<_, i64>(0)? != 0))
        .optional()?
        .unwrap_or(false);
    if !ativa || peca_ja_tocada(conn, produto_id)? {
        return Ok(false);
    }
    let veio_de_compra: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM auditoria
          WHERE entidade = 'produto' AND entidade_id = ?1 AND acao = 'produto.importar_compra')",
        [produto_id],
        |l| l.get(0),
    )?;
    if !veio_de_compra {
        return Ok(false);
    }
    let em_outra_compra: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM compra_item WHERE produto_id = ?1 AND compra_id <> ?2)",
        params![produto_id, compra_id],
        |l| l.get(0),
    )?;
    if em_outra_compra {
        return Ok(false);
    }
    for sql in [
        "SELECT EXISTS(SELECT 1 FROM venda_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM devolucao_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM ordem_servico_item WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM encomenda WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM produto_codigo_antigo WHERE produto_id = ?1)",
        "SELECT EXISTS(SELECT 1 FROM xml_pendencia_identificacao WHERE produto_id = ?1)",
    ] {
        if conn.query_row(sql, [produto_id], |l| l.get::<_, bool>(0))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// T111 (Achado 9b): motivo da pendência aberta, antes da tradução para a tela.
fn motivo_pendencia_do_item(
    conn: &Connection,
    fornecedor_id: &str,
    fornecedor_doc: &str,
    chave_nfe: &str,
    codigo_fornecedor: &str,
    descricao: &str,
) -> Resultado<Option<String>> {
    let compacto = texto::compactar(codigo_fornecedor);
    let desc_comp = texto::compactar(descricao);
    let motivo: Option<String> = conn
        .query_row(
            "SELECT motivo FROM xml_pendencia_identificacao
              WHERE situacao = 'pendente'
                AND (fornecedor_id = ?1 OR (?2 <> '' AND fornecedor_documento = ?2))
                AND (chave_nfe = ?3 OR codigo_compacto <> '')
                AND codigo_compacto = ?4
                AND descricao_compacta = ?5
              ORDER BY CASE WHEN chave_nfe = ?3 THEN 0 ELSE 1 END, criado_em DESC
              LIMIT 1",
            params![fornecedor_id, fornecedor_doc, chave_nfe, compacto, desc_comp],
            |l| l.get(0),
        )
        .optional()?;
    Ok(motivo)
}

/// T111 (Achado 3a/3b): devolve o código de fornecedor corrigido (e se houve
/// correção de GTIN) quando o item veio de uma pendência resolvida com
/// `corrigir: true`, para `lancar()` não regravar código/GTIN antigos do XML.
fn correcao_da_pendencia(
    conn: &Connection,
    fornecedor_id: &str,
    chave_nfe: &str,
    it: &ItemBanco,
    produto_id: &str,
) -> Resultado<(Option<String>, bool)> {
    if fornecedor_id.is_empty() {
        return Ok((None, false));
    }
    let cod_comp = texto::compactar(&it.codigo_fornecedor);
    let desc_comp = texto::compactar(&it.descricao);
    let achada: Option<(String, String, bool)> = conn
        .query_row(
            "SELECT codigo_fornecedor, gtins_json, motivo = 'gtin_ambiguo'
               FROM xml_pendencia_identificacao
              WHERE fornecedor_id = ?1
                AND (chave_nfe = ?2 OR codigo_compacto <> '')
                AND codigo_compacto = ?3
                AND descricao_compacta = ?4
                AND situacao = 'resolvida'
                AND produto_id = ?5
              ORDER BY CASE WHEN chave_nfe = ?2 THEN 0 ELSE 1 END, resolvido_em DESC
              LIMIT 1",
            params![fornecedor_id, chave_nfe, cod_comp, desc_comp, produto_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    let Some((cod_pend, gtins_pend, repetido)) = achada else {
        return Ok((None, false));
    };
    let mudou_codigo = cod_pend.trim() != it.codigo_fornecedor.trim();
    let mudou_gtin = gtins_pend != it.gtins_json;
    Ok(((mudou_codigo || mudou_gtin).then_some(cod_pend), mudou_gtin || repetido))
}

/// Ficha completa da compra.
pub fn ficha(conn: &Connection, id: &str) -> Resultado<CompraFicha> {
    /// A linha da compra, com o fornecedor, como a ficha lê (A16: no lugar da tupla de 21 campos).
    struct LinhaDaCompra {
        situacao: String,
        fornecedor_id: String,
        fornecedor_nome: String,
        fornecedor_documento: String,
        cidade: String,
        chave: String,
        numero: String,
        serie: String,
        total_produtos: i64,
        frete: i64,
        ipi: i64,
        icms_st: i64,
        desconto: i64,
        outras: i64,
        total: i64,
        frete_extra: i64,
        atualizar_precos: i64,
        emissao: String,
        natureza: String,
        lancada_em: Option<String>,
        destinatario: String,
    }
    let c = conn
        .query_row(
            "SELECT c.situacao, COALESCE(c.fornecedor_id, ''), COALESCE(p.nome, ''), COALESCE(p.documento, ''),
                    COALESCE(p.municipio || CASE WHEN p.uf <> '' THEN ' · ' || p.uf ELSE '' END, ''),
                    c.chave, c.numero, c.serie, c.total_produtos, c.frete, c.ipi, c.icms_st, c.desconto, c.outras,
                    c.total, c.frete_extra, c.atualizar_precos, c.emissao, c.natureza, c.lancada_em,
                    c.destinatario
               FROM compra c LEFT JOIN pessoa p ON p.id = c.fornecedor_id WHERE c.id = ?1",
            [id],
            |l| {
                Ok(LinhaDaCompra {
                    situacao: l.get(0)?,
                    fornecedor_id: l.get(1)?,
                    fornecedor_nome: l.get(2)?,
                    fornecedor_documento: l.get(3)?,
                    cidade: l.get(4)?,
                    chave: l.get(5)?,
                    numero: l.get(6)?,
                    serie: l.get(7)?,
                    total_produtos: l.get(8)?,
                    frete: l.get(9)?,
                    ipi: l.get(10)?,
                    icms_st: l.get(11)?,
                    desconto: l.get(12)?,
                    outras: l.get(13)?,
                    total: l.get(14)?,
                    frete_extra: l.get(15)?,
                    atualizar_precos: l.get(16)?,
                    emissao: l.get(17)?,
                    natureza: l.get(18)?,
                    lancada_em: l.get(19)?,
                    destinatario: l.get(20)?,
                })
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Compra".into()))?;
    let LinhaDaCompra {
        situacao,
        fornecedor_id,
        fornecedor_nome: mut fornecedor,
        fornecedor_documento: mut fdoc,
        mut cidade,
        chave,
        numero,
        serie,
        total_produtos: tprod,
        frete,
        ipi,
        icms_st: st,
        desconto: desc,
        outras,
        total,
        frete_extra,
        atualizar_precos: atualizar,
        emissao,
        natureza,
        lancada_em,
        destinatario,
    } = c;
    let mut fornecedores_possiveis = Vec::new();
    if fornecedor_id.is_empty() && situacao == "rascunho" && !chave.is_empty() {
        let e = primeiro_xml::nota(conn, id)?.emitente;
        fornecedores_possiveis = primeiro_xml::possiveis(conn, &e)?;
        fornecedor = e.nome;
        fdoc = documento::limpar(&e.documento);
        cidade = [e.municipio, e.uf].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
    }
    let atualizar_precos = atualizar != 0;
    let (observacoes, lancada_por): (String, String) = conn.query_row(
        "SELECT c.observacoes, COALESCE(u.nome, '') FROM compra c LEFT JOIN usuario u ON u.id = c.lancada_por WHERE c.id = ?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;

    let itens = itens_banco(conn, id)?;
    let extras = frete_extra_por_item(&itens, frete_extra);
    let custos = custos_da_nota(&itens, &extras)?;
    let sugestao = config::tabelas_preco(conn)?.iter().find(|t| t.numero == 1).and_then(|t| t.sugestao(false));
    let mut lista = Vec::new();
    let (mut pendentes, mut novas, mut ignorados, mut custo_total) = (0, 0, 0, 0_i64);
    let mut tem_provisorias_descartaveis = false;
    for (i, it) in itens.iter().enumerate() {
        let custo_item = numeros::soma([it.custo_nota()?, extras[i]])?;
        if it.acao != "ignorar" {
            custo_total = numeros::somar([custo_total, custo_item]).ok_or_else(numeros::grande_demais)?;
        }
        match it.acao.as_str() {
            "" => pendentes += 1,
            "nova" => novas += 1,
            "ignorar" => ignorados += 1,
            _ => {}
        }
        let pecas = it.pecas();
        let cu = custos[i];
        let peca = match (&it.acao[..], &it.produto_id) {
            ("ligar", Some(pid)) => peca_ligada(conn, pid, cu, atualizar_precos, it.baixar_preco)?,
            // Achado 9d: em rascunho, prévia da peça recém-criada na importação acompanha
            // exatamente `finalizar_peca_importada` (se virgem) ou `atualizar_custo` (se já tocada).
            ("nova", Some(pid)) if situacao == "rascunho" && it.achado_por == "importacao" => {
                if peca_ja_tocada(conn, pid)? {
                    peca_ligada(conn, pid, cu, atualizar_precos, it.baixar_preco)?
                } else {
                    // V2-1: peça provisória virgem ainda não foi consolidada nem editada;
                    // sem lucro gravado (a tabela não tem lucro sugerido), a prévia também fica sem revenda.
                    peca_ligada(conn, pid, cu, true, true)?.map(|mut p| {
                        p.custo_atual.clear();
                        p.variacao_custo.clear();
                        p.custo_subiu = false;
                        p.custo_baixou = false;
                        p.baixar_preco = false;
                        p.preco_atual = p.preco_novo.clone();
                        p
                    })
                }
            }
            // D-06: depois de lançada, o item "peça nova" mostra a peça criada.
            ("nova", Some(pid)) => peca_ligada(conn, pid, cu, false, false)?,
            _ => None,
        };
        if situacao == "rascunho" && !tem_provisorias_descartaveis {
            if let Some(pid) = &it.produto_id {
                if peca_provisoria_descartavel(conn, id, pid)? {
                    tem_provisorias_descartaveis = true;
                }
            }
        }
        let motivo_pendencia = if it.peca_apagada {
            TEXTO_PECA_APAGADA.to_string()
        } else if it.acao.is_empty() {
            motivo_pendencia_do_item(conn, &fornecedor_id, &fdoc, &chave, &it.codigo_fornecedor, &it.descricao)?
                .map(|m| crate::importar::motivo_legivel(&m).to_string())
                .unwrap_or_default()
        } else {
            String::new()
        };
        lista.push(ItemFicha {
            id: it.id.clone(),
            ordem: it.ordem + 1,
            codigo_fornecedor: it.codigo_fornecedor.clone(),
            gtin: it.gtin.clone(),
            descricao: it.descricao.clone(),
            ncm: it.ncm.clone(),
            cest: it.cest.clone(),
            cfop: it.cfop.clone(),
            conserto: it.acao == "ignorar" && conserto(&it.cfop),
            unidade: it.unidade.clone(),
            quantidade: numeros::escrever_quantidade(it.quantidade),
            valor_unitario: numeros::escrever_dinheiro(custo_unitario(it.valor_produtos, it.quantidade)),
            valor_produtos: numeros::escrever_dinheiro(it.valor_produtos),
            despesas: numeros::escrever_dinheiro(custo_item - it.valor_produtos),
            acao: it.acao.clone(),
            achado_por: it.achado_por.clone(),
            motivo_pendencia,
            fator: numeros::escrever_quantidade(it.fator),
            quantidade_pecas: numeros::escrever_quantidade(pecas),
            custo_unitario: numeros::escrever_dinheiro(cu),
            monofasico: it.cst_pis == "04",
            nova_sem_preco: it.acao == "nova" && peca.is_none() && precos::da_nota(cu, sugestao).is_none(),
            peca,
        });
    }
    let aviso_destinatario = aviso_cnpj(conn, &destinatario)?;
    let mut aviso_operacao = aviso_operacao(&natureza, itens.iter().map(|it| it.cfop.as_str()));
    let fiscal_xml = situacao_fiscal(conn, id)?;
    let mut duplicatas = crate::pagar::duplicatas_da_compra(conn, id)?;
    if situacao == "rascunho" {
        aviso_operacao.push_str(&aviso_entrega_futura(conn, id, &fornecedor_id, &itens, &duplicatas)?);
    }
    let (total_comprado, diferenca) = conferir_parcelas(&duplicatas, total, &itens)?;
    let mut entram: Vec<bool> = itens.iter().map(|it| it.acao != "ignorar").collect();
    if situacao != "rascunho" {
        conferir_marcas(conn, id, &mut entram)?;
    }
    let aviso_estorno = aviso_estorno(conn, id, &fornecedor_id, &situacao, itens)?;
    let (parcelas_pagar, canceladas): (i64, i64) = conn.query_row(
        "SELECT COUNT(*) FILTER (WHERE cancelado_em IS NULL),
                COUNT(*) FILTER (WHERE cancelado_em IS NOT NULL AND motivo_cancelamento = 'Compra estornada')
           FROM conta_pagar WHERE compra_id = ?1",
        [id],
        |l| Ok((l.get(0)?, l.get(1)?)),
    )?;
    let parcelas_estorno = if situacao == "estornada" { canceladas } else { parcelas_pagar };
    if situacao != "rascunho" {
        for (i, d) in duplicatas.iter_mut().enumerate().filter(|(_, d)| d.vencimento.is_empty()) {
            d.vencimento = conn.query_row(
                "SELECT vencimento FROM conta_pagar WHERE compra_id = ?1 AND parcela = ?2 ORDER BY criado_em DESC LIMIT 1",
                params![id, i as i64 + 1], |l| l.get(0),
            ).optional()?.unwrap_or_default();
        }
    }
    Ok(CompraFicha {
        id: id.to_string(),
        situacao,
        fornecedor_id,
        fornecedor,
        fornecedor_documento: documento::escrever(&fdoc),
        fornecedor_cidade: cidade,
        fornecedores_possiveis,
        chave,
        numero,
        serie,
        emissao: fiscal::data_br(&emissao),
        natureza,
        total_produtos: numeros::escrever_dinheiro(tprod),
        frete: numeros::escrever_dinheiro(frete),
        ipi: numeros::escrever_dinheiro(ipi),
        icms_st: numeros::escrever_dinheiro(st),
        desconto: numeros::escrever_dinheiro(desc),
        outras: numeros::escrever_dinheiro(outras),
        total: numeros::escrever_dinheiro(total),
        frete_extra: if frete_extra > 0 { numeros::escrever_dinheiro(frete_extra) } else { String::new() },
        atualizar_precos,
        observacoes,
        aviso_destinatario,
        aviso_operacao,
        aviso_estorno,
        entra_no_estoque: entram.contains(&true),
        verificacao: fiscal_xml.verificacao.clone(),
        assinatura_texto: fiscal_xml.assinatura_texto(),
        autorizacao: fiscal_xml.autorizacao.clone(),
        autorizacao_texto: fiscal_xml.autorizacao_texto(),
        pode_lancar: fiscal_xml.bloqueio().is_none(),
        motivo_bloqueio: fiscal_xml.bloqueio().unwrap_or_default(),
        itens: lista,
        pendentes,
        novas,
        ignorados,
        custo_total: numeros::escrever_dinheiro(custo_total),
        lancada_em: lancada_em.unwrap_or_default(),
        lancada_por,
        historico: auditoria::historico(conn, "compra", id, 20)?,
        sem_vencimento: duplicatas.iter().enumerate().filter_map(|(i, d)| d.vencimento.is_empty().then_some(i)).collect(),
        parcelas_divergentes: diferenca != 0,
        total_comprado: numeros::escrever_dinheiro(total_comprado),
        diferenca_parcelas: if diferenca != 0 { numeros::escrever_dinheiro(diferenca) } else { String::new() },
        duplicatas: duplicatas
            .iter()
            .map(|d| {
                [
                    d.numero.clone(),
                    if d.vencimento.is_empty() { "sem vencimento na nota".into() } else { format!("vence {}", fiscal::data_br(&d.vencimento)) },
                    format!("R$ {}", numeros::escrever_dinheiro(d.valor)),
                ]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
            })
            .collect(),
        gerar_pagar: conn.query_row("SELECT gerar_pagar FROM compra WHERE id = ?1", [id], |l| l.get(0))?,
        parcelas_pagar,
        parcelas_estorno,
        tem_provisorias_descartaveis,
        revisao_base: conn
            .query_row(
                "SELECT c.situacao || '|' || COALESCE(c.lancada_em, '') || '|' || COALESCE(c.criado_em, '') || '|' ||
                        c.frete_extra || '|' || c.atualizar_precos || '|' || c.observacoes || '|' ||
                        c.autorizacao || '|' || COALESCE(c.autorizacao_dados, '') || '|' ||
                        COALESCE((SELECT GROUP_CONCAT(
                            ci.ordem || ':' || ci.acao || ':' || COALESCE(ci.produto_id, '') || ':' || ci.fator || ':' || ci.baixar_preco,
                            ';'
                        ) FROM (SELECT ordem, acao, produto_id, fator, baixar_preco FROM compra_item WHERE compra_id = c.id ORDER BY ordem) ci), '')
                   FROM compra c WHERE c.id = ?1",
                [id],
                |l| l.get(0),
            )
            .unwrap_or_default(),
    })
}

fn peca_ligada(
    conn: &Connection,
    produto_id: &str,
    custo_novo: i64,
    atualizar_precos: bool,
    baixar_preco: bool,
) -> Resultado<Option<PecaLigada>> {
    let p: Option<(String, String, String, String, i64)> = conn
        .query_row("SELECT codigo, nome, marca, unidade, custo FROM produto WHERE id = ?1", [produto_id], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?))
        })
        .optional()?;
    let Some((codigo, nome, marca, unidade, custo)) = p else { return Ok(None) };
    let preco = precos::gravados(conn, produto_id)?.into_iter().find(|p| p.tabela == 1);
    let preco_atual = preco.and_then(|p| p.preco).unwrap_or(0);
    let custo_baixou = custo > 0 && custo_novo > 0 && custo_novo < custo;
    let pelo_lucro = match preco.and_then(|p| p.lucro) {
        // Com o mesmo custo o preço que já existe não é refeito (veja `atualizar_custo`).
        Some(lucro) if custo_novo > 0 && (custo_novo != custo || preco_atual == 0) => {
            precos::preco_do_lucro(custo_novo, lucro).unwrap_or(preco_atual)
        }
        _ => preco_atual,
    };
    let preco_novo = if !atualizar_precos || (custo_baixou && !baixar_preco) { preco_atual } else { pelo_lucro };
    let variacao = if custo > 0 && custo_novo > 0 {
        let v = (custo_novo - custo) as f64 * 100.0 / custo as f64;
        let v = (v * 10.0).round() / 10.0;
        if v == 0.0 {
            String::new()
        } else {
            let t = format!("{v:+.1}").replace('.', ",");
            t.trim_end_matches(",0").to_string()
        }
    } else {
        String::new()
    };
    Ok(Some(PecaLigada {
        id: produto_id.to_string(),
        codigo,
        nome,
        marca,
        unidade,
        estoque: numeros::escrever_quantidade(estoque::saldo(conn, produto_id)?),
        custo_atual: if custo > 0 { numeros::escrever_dinheiro(custo) } else { String::new() },
        preco_atual: if preco_atual > 0 { numeros::escrever_dinheiro(preco_atual) } else { String::new() },
        preco_novo: if preco_novo > 0 { numeros::escrever_dinheiro(preco_novo) } else { String::new() },
        custo_subiu: custo > 0 && custo_novo > custo,
        variacao_custo: variacao,
        custo_baixou,
        baixar_preco,
        preco_se_baixar: if pelo_lucro > 0 { numeros::escrever_dinheiro(pelo_lucro) } else { String::new() },
    }))
}

// ---------------------------------------------------------------------------
// Mudar o rascunho.
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompraEntrada {
    pub id: String,
    /// Distingue o 1 digitado do 1 que veio de um rascunho antigo, inclusive ao salvar outro campo.
    pub fatores_editados: Option<HashSet<String>>,
    /// A escolha mostrada antes da edição. Uma tela antiga não pode religar a peça anterior.
    pub escolhas_conferidas: Option<HashMap<String, (String, String)>>,
    pub baixas_conferidas: HashMap<String, bool>,
    pub vencimentos: Vec<String>,
    pub frete_extra: String,
    pub atualizar_precos: bool,
    pub observacoes: String,
    pub itens: Vec<ItemEntrada>,
    pub gerar_pagar: bool,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemEntrada {
    pub id: String,
    pub acao: String,
    pub produto_id: String,
    pub fator: String,
    /// Quando o custo baixou: baixar o preço junto?
    pub baixar_preco: bool,
}

/// Peças atualmente ligadas aos itens de uma compra em rascunho: (produto_id, codigo_fornecedor).
pub(crate) fn ligados_no_rascunho(conn: &Connection, compra_id: &str) -> Resultado<Vec<(String, String)>> {
    let mut stmt = conn.prepare_cached(
        "SELECT produto_id, codigo_fornecedor FROM compra_item WHERE compra_id = ?1 AND produto_id IS NOT NULL",
    )?;
    let linhas = stmt.query_map([compra_id], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    Ok(linhas)
}

/// T111 (A5): após `atualizar`, remove peças provisórias (criadas na importação
/// de compra) que deixaram de ser referenciadas por esta compra e ficaram órfãs.
pub(crate) fn limpar_provisorios_removidos(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    compra_id: &str,
    antes: &[(String, String)],
) -> Resultado<()> {
    if antes.is_empty() {
        return Ok(());
    }
    let cab = cabecalho(conn, compra_id)?;
    let mut vistos = HashSet::new();
    for (pid, cod_forn) in antes {
        if vistos.insert(pid.clone()) && crate::sync::exigir_editavel(conn, "produto", pid).is_ok() {
            produtos::remover_provisorio_se_orfao(conn, dispositivo, usuario_id, pid, &cab.fornecedor_id, cod_forn)?;
        }
    }
    Ok(())
}

/// Grava as escolhas da tela (só em rascunho), preservando peças criadas na
/// importação (Opção C) quando o item continua como `nova`.
pub fn atualizar(conn: &Connection, e: &CompraEntrada) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "compra", &e.id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", &e.id)?;
    exigir_rascunho(conn, &e.id)?;
    exigir_sem_lancamento_a_caminho(conn, &e.id)?;
    gravar_escolhas(conn, e)
}

/// O mesmo, no lançamento, que já conferiu o que chegou de outro computador (`compra_lancar`): a compra cujo lançamento
/// de outro computador foi arquivado não se muda aqui, mas pode ser lançada.
pub fn atualizar_para_lancar(conn: &Connection, e: &CompraEntrada) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "compra", &e.id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", &e.id)?;
    exigir_rascunho(conn, &e.id)?;
    gravar_escolhas(conn, e)
}

fn exigir_rascunho(conn: &Connection, id: &str) -> Resultado<()> {
    if cabecalho(conn, id)?.situacao != "rascunho" {
        return Err(Erro::validacao("Esta compra já foi lançada e não pode mais ser mudada."));
    }
    Ok(())
}

/// A tela manda só a resposta. Frete, observação e escolhas dos itens podem ter
/// mudado em outro caixa e não são regravados a partir de uma cópia antiga.
fn responder_fornecedor(conn: &Connection, dispositivo: &str, usuario: &str, id: &str, escolha: &str) -> Resultado<()> {
    let cab = cabecalho(conn, id)?;
    if cab.situacao == "estornada" {
        return Err(Erro::validacao("Esta compra já foi estornada."));
    }
    if cab.situacao != "rascunho" {
        return Err(Erro::validacao("Esta compra já foi lançada."));
    }
    if situacao_fiscal(conn, id)?.autorizacao == "negada" {
        return Err(Erro::validacao("Esta nota foi cancelada ou recusada."));
    }
    if !cab.fornecedor_id.is_empty() {
        return Err(Erro::validacao("Já escolheram o fornecedor desta compra. Abra a compra de novo."));
    }
    exigir_sem_lancamento_a_caminho(conn, id)?;
    crate::sync::exigir_editavel(conn, "compra", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", id)?;
    let nota = primeiro_xml::nota(conn, id)?;
    let e = &nota.emitente;
    let doc = documento::limpar(&e.documento);
    if !documento::cnpj_valido(&doc) {
        return Err(Erro::validacao("O CNPJ da nota é inválido."));
    }
    conferir_nota(conn, &nota)?;
    if cab.chave != nota.chave {
        return Err(Erro::validacao("A nota mudou. Abra a compra de novo."));
    }
    if primeiro_xml::ja_tem_ficha(conn, &doc)? {
        return Err(Erro::validacao("Outro caixa já colocou este CNPJ em outra ficha."));
    }
    let fid = if escolha.is_empty() {
        pessoas::garantir_fornecedor(conn, dispositivo, usuario, e)?.0
    } else {
        crate::sync::exigir_editavel(conn, "pessoa", escolha)?;
        let f = pessoas::ficha(conn, escolha)?;
        if !f.ativo || !f.fornecedor {
            return Err(Erro::validacao("A ficha está inativa ou deixou de ser de fornecedor."));
        }
        if !f.documento.is_empty() {
            return Err(Erro::validacao("A ficha já tem um documento. Confira o cadastro."));
        }
        if !primeiro_xml::possiveis(conn, e)?.iter().any(|p| p.id == escolha) {
            return Err(Erro::validacao("O nome da ficha mudou. Confira o fornecedor."));
        }
        pessoas::completar_fornecedor(conn, dispositivo, usuario, f, e)?;
        escolha.to_owned()
    };
    atribuir_fornecedor(conn, dispositivo, usuario, id, &fid, &nota)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario),
        "compra.fornecedor",
        "compra",
        id,
        &[if escolha.is_empty() {
            "Escolheu outro fornecedor".into()
        } else {
            "Completou a ficha do fornecedor".into()
        }],
    )?;
    operacao_inteira::separar_inteira(conn)
}

fn atribuir_fornecedor(
    conn: &Connection,
    dispositivo: &str,
    usuario: &str,
    id: &str,
    fid: &str,
    nota: &NotaXml,
) -> Resultado<()> {
    conn.execute("UPDATE compra SET fornecedor_id=?2 WHERE id=?1", params![id, fid])?;
    pendencias::dar_fornecedor(conn, fid, &documento::limpar(&nota.emitente.documento), &nota.chave)?;
    // A escolha do Assistente ainda é local. Grave-a na compra antes de
    // procurar as peças do fornecedor, para os outros caixas também a receberem.
    // Com o fornecedor já na compra, ela traz a embalagem que ele usa.
    for it in itens_banco(conn, id)? {
        if it.acao == "ligar" && it.produto_id.is_some() {
            conn.execute(
                "UPDATE compra_item SET acao='ligar', produto_id=?2, baixar_preco=?3, fator=?4, achado_por=?5
                  WHERE id=?1 AND acao='' AND produto_id IS NULL",
                params![it.id, it.produto_id, it.baixar_preco, it.fator, it.achado_por],
            )?;
        }
    }
    rever_itens_do_fornecedor(conn, dispositivo, usuario, id, fid, nota)
}

fn rever_itens_do_fornecedor(
    conn: &Connection,
    dispositivo: &str,
    usuario: &str,
    id: &str,
    fid: &str,
    nota: &NotaXml,
) -> Resultado<()> {
    let itens = ratear_do_cabecalho(nota, nota.itens.clone())?;
    let ambiguos = codigos_ambiguos(
        itens.iter().filter(|it| !conserto(&it.cfop)).map(|i| (i.codigo.as_str(), i.descricao.as_str())),
    );
    let gtins = gtins_ambiguos(&itens);
    let mut pendentes = conn.prepare(
        "SELECT id,ordem,achado_por,coalesce(json_extract(pendencia_inicial,'$.motivo'),''),fator
           FROM compra_item WHERE compra_id=?1 AND produto_id IS NULL AND NOT rustinho_conserto(cfop) AND
           (acao='' OR (acao='nova' AND achado_por='adiada')) ORDER BY ordem",
    )?;
    let linhas = pendentes
        .query_map([id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u32>(1)? as usize,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (iid, ordem, origem, motivo, fator) in linhas {
        let item = itens.get(ordem).ok_or_else(|| Erro::validacao("Os itens da nota mudaram."))?;
        let gtins_ficha = importar::gtins_para_ficha(&item.gtins, &item.gtin);
        let ambiguo = motivo == "codigo_repetido" || ambiguos.contains(&texto::compactar(&item.codigo));
        let gtin_ambiguo = motivo == "gtin_ambiguo"
            || gtins_ficha.iter().flat_map(produtos::GtinFicha::chaves).any(|k| gtins.contains(&k));
        let mut lig = ligar_sozinho(conn, fid, item, ambiguo, gtin_ambiguo)?;
        if origem == "adiada" && lig.motivo_pendencia == "sem_vinculo" {
            let mesmas = crate::catalogo::codigos::pecas_por_descricao_compacta(conn, &item.descricao)?;
            if mesmas.is_empty() {
                let pid = cadastrar_item_novo(conn, dispositivo, usuario, fid, nota, item, &gtins_ficha)?;
                lig.acao = "nova".into();
                lig.achado_por = "importacao".into();
                lig.produto_id = Some(pid);
            } else {
                lig.motivo_pendencia = "possivel_duplicata_descricao".into();
                lig.candidatos = mesmas;
            }
        }
        if let Some(pid) = &lig.produto_id {
            let raiz = estoque::raiz(conn, pid)?;
            pendencias::resolver_pendencias_do_item(conn, fid, &item.codigo, &item.descricao, &raiz)?;
            lig.produto_id = Some(raiz);
        } else if lig.motivo_pendencia != "sem_vinculo" {
            pendencias::registrar_pendencia_xml(
                conn,
                Some(fid),
                &nota.emitente.documento,
                &nota.emitente.nome,
                &nota.chave,
                &nota.numero,
                &nota.emissao,
                item,
                importar::valor_unitario(item, true),
                &lig.motivo_pendencia,
                &lig.candidatos,
            )?;
        }
        if fator != 1000 {
            lig.fator = fator;
            if lig.acao == "ligar" {
                lig.achado_por.clear();
            }
        }
        conn.execute(
            "UPDATE compra_item SET acao=?2,produto_id=?3,achado_por=?4,fator=?5 WHERE id=?1",
            params![iid, lig.acao, lig.produto_id, lig.achado_por, lig.fator],
        )?;
    }
    Ok(())
}

/// Guarda também o conserto da dev.3 quando a tela envia só parte da nota.
fn guardar_consertos(conn: &Connection, id: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE compra_item SET acao='ignorar', produto_id=NULL, achado_por='', baixar_preco=0
          WHERE compra_id=?1 AND rustinho_conserto(cfop)
            AND (acao<>'ignorar' OR produto_id IS NOT NULL OR achado_por<>'' OR baixar_preco<>0)",
        [id],
    )?;
    Ok(())
}

/// As escolhas da tela, gravadas depois das conferências de `atualizar` ou de `atualizar_para_lancar`.
fn gravar_escolhas(conn: &Connection, e: &CompraEntrada) -> Resultado<()> {
    let frete_extra = numeros::ler_dinheiro(&e.frete_extra).map_err(|m| Erro::campo("freteExtra", m))?.unwrap_or(0);
    if frete_extra < 0 {
        return Err(Erro::campo("freteExtra", "O frete não pode ser negativo."));
    }
    let observacoes = e.observacoes.trim().to_string();
    if texto::tamanho(&observacoes) > 1000 {
        return Err(Erro::campo("observacoes", "Use no máximo 1000 caracteres."));
    }
    let atuais: HashMap<_, _> = itens_banco(conn, &e.id)?.into_iter().map(|v| (v.id.clone(), v)).collect();
    if let Some(antes) = &e.escolhas_conferidas {
        for it in &e.itens {
            let confere = antes.get(&it.id).zip(atuais.get(&it.id)).is_some_and(|((acao, produto), atual)| {
                *acao == atual.acao && produto == atual.produto_id.as_deref().unwrap_or("")
            });
            if !confere {
                return Err(Erro::campo(
                    "escolhaMudou",
                    "A peça deste item mudou. Confira a peça e a quantidade antes de continuar.",
                ));
            }
            if e.fatores_editados.as_ref().is_some_and(|ids| !ids.contains(&it.id))
                && it.fator != numeros::escrever_quantidade(atuais[&it.id].fator)
            {
                return Err(Erro::campo(
                    "escolhaMudou",
                    "A quantidade por embalagem mudou. Confira a compra antes de continuar.",
                ));
            }
            if let Some(&baixar) = e.baixas_conferidas.get(&it.id) {
                if atuais[&it.id].baixar_preco != baixar {
                    return Err(Erro::campo(
                        "escolhaMudou",
                        "A escolha de baixar o preço mudou. Confira os preços da compra antes de continuar.",
                    ));
                }
            }
        }
    }
    // A escolha acompanha a peça da nota. Ligar mais uma linha não é
    // decidir o preço de novo, nem levar a decisão de uma peça para outra.
    let mut baixar: HashSet<&str> =
        atuais.values().filter(|it| it.baixar_preco).filter_map(ItemBanco::peca_do_custo).collect();
    let mut alteradas = HashSet::new();
    for it in &e.itens {
        let Some(atual) = atuais.get(&it.id) else { continue };
        let Some(pid) = atual.peca_do_custo() else { continue };
        if it.acao == atual.acao && it.produto_id == pid && it.baixar_preco != atual.baixar_preco {
            alteradas.insert(pid);
            if it.baixar_preco {
                baixar.insert(pid);
            } else {
                baixar.remove(pid);
            }
        }
    }
    conn.execute(
        "UPDATE compra SET frete_extra = ?2, atualizar_precos = ?3, observacoes = ?4, gerar_pagar = ?5 WHERE id = ?1",
        params![e.id, frete_extra, e.atualizar_precos, observacoes, e.gerar_pagar],
    )?;
    for (i, it) in e.itens.iter().enumerate() {
        let acao = it.acao.as_str();
        if let Some(atual) = atuais.get(&it.id).filter(|v| conserto(&v.cfop)) {
            if acao != "ignorar"
                || !it.produto_id.is_empty()
                || it.baixar_preco
                || it.fator != numeros::escrever_quantidade(atual.fator)
            {
                return Err(Erro::validacao("A peça de conserto permanece na nota e não entra no estoque."));
            }
            continue;
        }
        if !["", "ligar", "nova", "ignorar"].contains(&acao) {
            return Err(Erro::Interno(format!("ação desconhecida: {acao}")));
        }
        // Em branco não é 1: a caixa com 12 peças entraria como uma só, com o custo 12 vezes maior.
        let fator = numeros::ler_quantidade(&it.fator)
            .map_err(|m| {
                Erro::campo(&format!("itens.{i}.fator"), format!("Quantas peças vêm em cada unidade da nota? {m}"))
            })?
            .unwrap_or(0);
        if fator <= 0 || fator > 10_000_000 {
            return Err(Erro::campo(
                &format!("itens.{i}.fator"),
                "Quantas peças vêm em cada unidade da nota? (1 ou mais)",
            ));
        }
        let atual: Option<(String, Option<String>, String, i64)> = conn
            .query_row(
                "SELECT acao, produto_id, achado_por, fator FROM compra_item WHERE id = ?1 AND compra_id = ?2",
                params![it.id, e.id],
                |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
            )
            .optional()?;
        let Some((acao_antes, prod_antes, achado_antes, fator_antes)) = atual else {
            return Err(Erro::Interno("item não pertence à compra".into()));
        };
        // A ficha antiga não pode desfazer outra decisão nem trocar a provisória confirmada.
        if acao == "nova"
            && !it.produto_id.is_empty()
            && (acao_antes != "nova"
                || achado_antes != "importacao"
                || prod_antes.as_deref() != Some(it.produto_id.as_str()))
        {
            return Err(Erro::campo(
                "pecaApagada",
                "A decisão sobre esta peça mudou. Reabra a compra e confira o item antes de lançar.",
            ));
        }
        let editado = e.fatores_editados.as_ref().map_or(fator != fator_antes, |ids| ids.contains(&it.id));
        // Uma tela aberta antes da última edição não tem uma nova decisão sobre a embalagem.
        let mut fator = if !editado && acao == acao_antes && prod_antes.as_deref().unwrap_or("") == it.produto_id {
            fator_antes
        } else {
            fator
        };
        let (produto_id, achado_por) = if acao == "ligar" {
            if it.produto_id.is_empty() {
                return Err(Erro::campo(&format!("itens.{i}.produto"), "Escolha a peça."));
            }
            let servico: bool = conn
                .query_row("SELECT tipo = 'servico' FROM produto WHERE id = ?1", [&it.produto_id], |l| l.get(0))
                .optional()?
                .ok_or_else(|| Erro::NaoEncontrado("Peça".into()))?;
            if servico {
                return Err(Erro::campo(&format!("itens.{i}.produto"), importar::motivo_legivel("servico")));
            }
            // 016 T094: a peça apagada não volta a ser escolhida (a tela velha ainda podia mandá-la).
            if produtos::apagada(conn, &it.produto_id)? {
                return Err(Erro::campo(&format!("itens.{i}.produto"), TEXTO_PECA_APAGADA));
            }
            // Como na troca manual de peça, a edição da embalagem encerra a ligação automática deste item.
            let ach = if !editado && prod_antes.as_deref() == Some(it.produto_id.as_str()) {
                achado_antes.clone()
            } else if !editado && acao_antes.is_empty() && prod_antes.is_none() {
                // A resolução do assistente aparece na ficha antes de ser gravada no rascunho.
                // Reconhecer a mesma escolha sem converter o fator sugerido em edição manual.
                if let Some(atual) =
                    atuais.get(&it.id).filter(|v| v.acao == "ligar" && v.produto_id.as_deref() == Some(&it.produto_id))
                {
                    fator = atual.fator;
                    atual.achado_por.clone()
                } else {
                    String::new()
                }
            } else {
                String::new()
            };
            // R13: escolher uma peça juntada liga à peça que ficou.
            (Some(crate::estoque::raiz(conn, &it.produto_id)?), ach)
        } else if acao == "nova" && acao_antes == "nova" && achado_antes == "adiada" {
            (None, achado_antes.clone())
        } else if acao == "nova" && acao_antes == "nova" && achado_antes == "importacao" {
            // 016 T094: a provisória apagada não volta pela "peça nova".
            let disponivel = if let Some(pid) = &prod_antes {
                conn.query_row(
                    "SELECT EXISTS(SELECT 1 FROM produto p WHERE p.id = ?1
                       AND NOT EXISTS (SELECT 1 FROM produto_apagado a WHERE a.produto_id = p.id))",
                    [pid],
                    |l| l.get::<_, bool>(0),
                )?
            } else {
                false
            };
            // Identificador na entrada: a ficha ainda prometia confirmar aquela provisória. A exclusão dela não vira o
            // cadastro de outra peça.
            if !it.produto_id.is_empty() && !disponivel {
                return Err(Erro::campo(
                    "pecaApagada",
                    "A peça deste item foi apagada. Confira a compra e escolha outra peça ou cadastre uma nova.",
                ));
            }
            if disponivel {
                (prod_antes.clone(), "importacao".into())
            } else {
                (None, String::new())
            }
        } else {
            (None, String::new())
        };
        // A ficha mostra a peça apagada como pendente; a referência antiga fica na linha até a pessoa decidir.
        let conservar_pedido = acao.is_empty()
            && match (acao_antes.as_str(), prod_antes.as_deref()) {
                ("ligar" | "nova", Some(pid)) => produtos::apagada(conn, pid)?,
                _ => false,
            };
        let (acao_gravar, produto_id, achado_por) = if conservar_pedido {
            (acao_antes.as_str(), prod_antes.clone(), achado_antes.clone())
        } else {
            (acao, produto_id, achado_por)
        };
        let baixar_preco = produto_id.as_deref().is_some_and(|id| baixar.contains(id));
        conn.execute(
            "UPDATE compra_item SET acao = ?3, produto_id = ?4, fator = ?5, baixar_preco = ?6, achado_por = ?7
              WHERE id = ?1 AND compra_id = ?2",
            params![it.id, e.id, acao_gravar, produto_id, fator, baixar_preco, achado_por],
        )?;
    }
    // Também no comando que edita apenas uma parte das linhas.
    if atuais.values().any(|i| conserto(&i.cfop)) {
        guardar_consertos(conn, &e.id)?;
    }
    for pid in alteradas {
        conn.execute(
            "UPDATE compra_item SET baixar_preco=?3 WHERE compra_id=?1 AND produto_id=?2 AND baixar_preco<>?3",
            params![e.id, pid, baixar.contains(pid)],
        )?;
    }
    Ok(())
}

/// R13 (F3): os itens desta compra ligados a uma peça juntada passam para a raiz (a peça que ficou).
fn itens_pela_raiz(conn: &Connection, compra_id: &str) -> Resultado<()> {
    let itens: Vec<(String, String)> = conn
        .prepare(
            "SELECT id, produto_id FROM compra_item WHERE compra_id = ?1
               AND produto_id IN (SELECT produto_id FROM produto_juncao)",
        )?
        .query_map([compra_id], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (item, peca) in itens {
        let raiz = crate::estoque::raiz(conn, &peca)?;
        conn.execute("UPDATE compra_item SET produto_id = ?2 WHERE id = ?1", params![item, raiz])?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Lançar e estornar.
// ---------------------------------------------------------------------------

/// Resumo do que o lançamento fez.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lancamento {
    pub pecas_novas: i64,
    pub itens_estoque: i64,
    pub precos_atualizados: i64,
    /// Parcelas lançadas no A pagar.
    pub parcelas_pagar: i64,
    /// Encomendas de clientes que chegaram nesta compra.
    pub encomendas: i64,
}

/// A parcela é sempre a do XML. Em nota mista, comparar com as linhas
/// compradas, incluindo despesas e desconto da nota. O frete pago à parte
/// não integra a dívida com o fornecedor.
fn conferir_parcelas(duplicatas: &[nfe_xml::Duplicata], total_nota: i64, itens: &[ItemBanco]) -> Resultado<(i64, i64)> {
    let total = if itens.iter().any(|i| conserto(&i.cfop)) {
        let mut soma = 0;
        for item in itens.iter().filter(|i| !conserto(&i.cfop)) {
            soma = numeros::soma([soma, item.custo_nota()?])?;
        }
        soma
    } else {
        total_nota
    };
    let diferenca = if duplicatas.is_empty() {
        0
    } else {
        numeros::soma(duplicatas.iter().map(|d| d.valor))?.checked_sub(total).ok_or_else(numeros::grande_demais)?
    };
    Ok((total, diferenca))
}

/// Põe a compra no estoque.
pub fn lancar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<Lancamento> {
    lancar_com_parcelas(conn, dispositivo, usuario_id, id, &[], false)
}

fn lancar_com_parcelas(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    vencimentos: &[String],
    autorizado: bool,
) -> Resultado<Lancamento> {
    crate::sync::exigir_editavel(conn, "compra", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", id)?;
    let mut cab = cabecalho(conn, id)?;
    if cab.situacao != "rascunho" {
        return Err(Erro::validacao("Esta compra já foi lançada."));
    }
    // Pode ter chegado de outro caixa depois da importação deste rascunho.
    if !cab.chave.is_empty()
        && conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM compra WHERE chave = ?1 AND situacao = 'lancada' AND id <> ?2)",
            params![cab.chave, id],
            |l| l.get::<_, bool>(0),
        )?
    {
        return Err(Erro::validacao("Esta nota já foi lançada em outra compra."));
    }
    // A loja ou a ficha podem mudar enquanto a nota aguarda conferência.
    // Verificar também quando nenhum item vai gravar um código de fornecedor.
    let xml: String = conn.query_row("SELECT xml FROM compra WHERE id = ?1", [id], |l| l.get(0))?;
    let emitente = if xml.is_empty() {
        None
    } else {
        let nota = nfe_xml::ler(&xml).map_err(Erro::validacao)?;
        conferir_nota(conn, &nota)?;
        if cab.fornecedor_id.is_empty() {
            if let Some(motivo) = situacao_fiscal(conn, id)?.bloqueio() {
                return Err(Erro::validacao(motivo));
            }
            if !documento::cnpj_valido(&documento::limpar(&nota.emitente.documento)) {
                return Err(Erro::validacao("O CNPJ da nota é inválido."));
            }
            cab.fornecedor_id = pessoas::garantir_fornecedor(conn, dispositivo, usuario_id, &nota.emitente)?.0;
            atribuir_fornecedor(conn, dispositivo, usuario_id, id, &cab.fornecedor_id, &nota)?;
        }
        Some(nota.emitente)
    };
    crate::cadastros::fornecedor::conferir_selecao_fornecedor(conn, &cab.fornecedor_id, "fornecedorId")?;
    if let Some(emitente) = emitente {
        let doc = documento::limpar(&emitente.documento);
        if pessoas::conferir_fornecedor(conn, &doc, &emitente.nome, Some(&cab.fornecedor_id))?.is_some() {
            return Err(Erro::campo(
                "fornecedorId",
                "A ficha do fornecedor mudou. Confira se está ativa e se o documento é o mesmo de quem emitiu a nota.",
            ));
        }
    }
    // R13 (F3): o item ligado a uma peça que foi juntada (inclusive a juntada em outro caixa depois do rascunho) entra
    // na peça que ficou.
    itens_pela_raiz(conn, id)?;
    // PEND-09 / D7: porta única do estoque, do custo e do financeiro.
    if let Some(motivo) = situacao_fiscal(conn, id)?.bloqueio() {
        return Err(Erro::validacao(motivo));
    }
    let mut duplicatas = crate::pagar::duplicatas_da_compra(conn, id)?;
    for (i, d) in duplicatas.iter_mut().enumerate() {
        if d.vencimento.is_empty() {
            d.vencimento = fiscal::ler_data(vencimentos.get(i).map(String::as_str).unwrap_or_default())
                .ok()
                .flatten()
                .ok_or_else(|| {
                    Erro::campo(
                        "vencimentos",
                        format!("Informe uma data válida para o vencimento da parcela {}.", i + 1),
                    )
                })?;
        }
    }
    let total = conn.query_row("SELECT total FROM compra WHERE id = ?1", [id], |l| l.get(0))?;
    let mut itens = itens_banco(conn, id)?;
    if itens.iter().any(|it| conserto(&it.cfop)) {
        guardar_consertos(conn, id)?;
    }
    // Nenhuma autorização de gerente resolve uma nota que não pode entrar.
    exigir_item_no_estoque(conn, id, &cab.fornecedor_id, &itens, cab.frete_extra)?;
    let (_, diferenca) = conferir_parcelas(&duplicatas, total, &itens)?;
    if !autorizado && diferenca != 0 {
        return Err(Erro::campo(
            "gerente",
            "A soma das parcelas difere do total da compra. Peça a senha de um gerente.",
        ));
    }
    if let Some(p) = itens.iter().find(|i| i.acao.is_empty()) {
        if p.peca_apagada {
            return Err(Erro::validacao(format!(
                "A peça do item {} ({}) foi apagada. Escolha outra peça ou cadastre uma nova antes de lançar.",
                p.ordem + 1,
                p.descricao
            )));
        }
        return Err(Erro::validacao(format!(
            "Falta decidir o item {} ({}): ligar a uma peça, cadastrar como nova ou não lançar.",
            p.ordem + 1,
            p.descricao
        )));
    }
    for it in &mut itens {
        if it.acao == "ignorar" {
            continue;
        }
        let pecas = it.pecas();
        if pecas <= 0 {
            return Err(Erro::validacao(format!(
                "A quantidade do item {} ficou em zero. Confira quantas peças vêm na embalagem.",
                it.ordem + 1
            )));
        }
        if let Some(pid) = it.peca_do_custo() {
            match importar::impedimento_da_peca(conn, pid)? {
                Some("servico") => return Err(Erro::validacao(importar::motivo_legivel("servico"))),
                Some(_) if it.acao == "ligar" => {
                    return Err(Erro::validacao(format!(
                        "A peça do item {} está desativada. Reative a peça ou escolha outra.",
                        it.ordem + 1
                    )));
                }
                _ => {}
            }
        }
        if pecas % 1000 != 0 {
            // A peça nova com embalagem convertida passa a ser vendida por unidade.
            let unidade = match it.peca_do_custo() {
                Some(pid) if it.acao == "ligar" || peca_ja_tocada(conn, pid)? => {
                    conn.query_row("SELECT unidade FROM produto WHERE id = ?1", [pid], |l| l.get::<_, String>(0))?
                }
                _ if it.fator == 1000 => crate::unidades::de_fora(&it.unidade),
                _ => "UN".into(),
            };
            if !crate::unidades::fracionada(conn, &unidade)? {
                return Err(Erro::validacao(format!(
                    "O item {} não aceita fração em {unidade}. Confira a quantidade por embalagem.",
                    it.ordem + 1
                )));
            }
        }
        // A nota e a pendência conservam o código duvidoso. A peça não o herda.
        if (!it.gtin.is_empty() || it.gtins_json != "[]")
            && motivo_pendencia_do_item(conn, &cab.fornecedor_id, "", &cab.chave, &it.codigo_fornecedor, &it.descricao)?
                .as_deref()
                == Some("gtin_ambiguo")
        {
            it.gtin.clear();
            it.gtins_json = "[]".into();
        }
    }
    let fornecedor: String = conn
        .query_row("SELECT nome FROM pessoa WHERE id = ?1", [&cab.fornecedor_id], |l| l.get(0))
        .optional()?
        .unwrap_or_default();
    let extras = frete_extra_por_item(&itens, cab.frete_extra);
    let custos = custos_da_nota(&itens, &extras)?;
    let mut atualizadas = HashSet::new();
    let motivo = format!("Compra NF {} · {}", cab.numero, fornecedor);
    let tabelas = config::tabelas_preco(conn)?;
    let mut resumo =
        Lancamento { pecas_novas: 0, itens_estoque: 0, precos_atualizados: 0, parcelas_pagar: 0, encomendas: 0 };
    let mut entraram: Vec<(String, i64)> = Vec::new();
    let ambiguos = codigos_ambiguos(
        itens.iter().filter(|it| !conserto(&it.cfop)).map(|i| (i.codigo_fornecedor.as_str(), i.descricao.as_str())),
    );

    for (i, it) in itens.iter().enumerate() {
        // O conserto não é compra: a pendência que tem o mesmo código é da peça comprada, e continua aberta.
        if conserto(&it.cfop) {
            continue;
        }
        if it.acao == "ignorar" {
            // Achado 8: fecha pendência de identificação exclusiva de item ignorado no lançamento.
            crate::compras::pendencias::fechar_pendencia_item_ignorado(
                conn,
                &cab.fornecedor_id,
                &cab.chave,
                &it.codigo_fornecedor,
                &it.descricao,
            )?;
            continue;
        }
        let pecas = it.pecas();
        let custo = custos[i];
        let primeira = it.peca_do_custo().is_none_or(|pid| atualizadas.insert(pid));
        let mut detalhes = Vec::new();
        let produto_id = if it.acao == "nova" {
            if it.achado_por == "importacao" {
                if let Some(pid) = &it.produto_id {
                    let estado: Option<(bool, String)> = conn
                        .query_row("SELECT ativo, nome FROM produto WHERE id = ?1", [pid], |l| {
                            Ok((l.get::<_, i64>(0)? != 0, l.get(1)?))
                        })
                        .optional()?;
                    if let Some((ativa, nome)) = estado {
                        if !ativa {
                            return Err(Erro::validacao(format!(
                                "A peça \"{nome}\" cadastrada na importação está desativada. Reative-a ou troque a peça antes de lançar."
                            )));
                        }
                        if primeira && !peca_ja_tocada(conn, pid)? {
                            resumo.pecas_novas += 1;
                            detalhes =
                                finalizar_peca_importada(conn, dispositivo, usuario_id, pid, it, custo, &tabelas)?;
                        } else if primeira {
                            // A1 / A6 (D-09): peça já movimentada por outra nota ou editada manualmente;
                            // nunca recria e respeita a regra de atualização de preços do gerente.
                            let (d, mudou_preco) = atualizar_custo(
                                conn,
                                dispositivo,
                                usuario_id,
                                pid,
                                custo,
                                cab.atualizar_precos,
                                it.baixar_preco,
                                &tabelas,
                            )?;
                            if mudou_preco {
                                resumo.precos_atualizados += 1;
                            }
                            detalhes = d;
                        }
                        pid.clone()
                    } else {
                        resumo.pecas_novas += 1;
                        let pid = cadastrar_peca(conn, dispositivo, usuario_id, it, custo)?;
                        conn.execute("UPDATE compra_item SET produto_id = ?2 WHERE id = ?1", params![it.id, pid])?;
                        pid
                    }
                } else {
                    resumo.pecas_novas += 1;
                    let pid = cadastrar_peca(conn, dispositivo, usuario_id, it, custo)?;
                    conn.execute("UPDATE compra_item SET produto_id = ?2 WHERE id = ?1", params![it.id, pid])?;
                    pid
                }
            } else {
                resumo.pecas_novas += 1;
                let pid = cadastrar_peca(conn, dispositivo, usuario_id, it, custo)?;
                conn.execute("UPDATE compra_item SET produto_id = ?2 WHERE id = ?1", params![it.id, pid])?;
                pid
            }
        } else {
            let pid = it.produto_id.clone().ok_or_else(|| Erro::Interno("item ligado sem peça".into()))?;
            conn.execute(
                "UPDATE compra_item
                    SET acao = 'ligar', produto_id = ?2, fator = ?3, achado_por = ?4
                  WHERE id = ?1",
                params![it.id, pid, it.fator, it.achado_por],
            )?;
            if primeira {
                let (d, mudou_preco) = atualizar_custo(
                    conn,
                    dispositivo,
                    usuario_id,
                    &pid,
                    custo,
                    cab.atualizar_precos,
                    it.baixar_preco,
                    &tabelas,
                )?;
                if mudou_preco {
                    resumo.precos_atualizados += 1;
                }
                detalhes = d;
            }
            pid
        };
        // Achado 3a/3b: se o usuário corrigiu identificação na pendência, respeita o
        // código e os GTINs corrigidos em vez de regravar os valores antigos do XML.
        let (correcao, pular_gtin_xml) = correcao_da_pendencia(conn, &cab.fornecedor_id, &cab.chave, it, &produto_id)?;
        if !pular_gtin_xml {
            produtos::registrar_gtins_xml(conn, &produto_id, &it.gtins_ficha())?;
        }
        crate::compras::pendencias::resolver_pendencias_do_item(
            conn,
            &cab.fornecedor_id,
            &it.codigo_fornecedor,
            &it.descricao,
            &produto_id,
        )?;
        let antes = estoque::saldo(conn, &produto_id)?;
        estoque::lancar(conn, dispositivo, Some(usuario_id), &produto_id, pecas, "compra", &motivo)?;
        detalhes.insert(
            0,
            format!(
                "Estoque: {} → {} (+{})",
                numeros::escrever_quantidade(antes),
                numeros::escrever_quantidade(antes + pecas),
                numeros::escrever_quantidade(pecas)
            ),
        );
        detalhes.push(motivo.clone());
        auditoria::registrar(conn, dispositivo, Some(usuario_id), "compra.entrada", "produto", &produto_id, &detalhes)?;
        resumo.itens_estoque += 1;
        match entraram.iter_mut().find(|e| e.0 == produto_id) {
            Some(e) => e.1 += pecas,
            None => entraram.push((produto_id.clone(), pecas)),
        }
        let (cod_vincular, foi_corrigido) = match &correcao {
            Some(cod_corr) => (cod_corr.as_str(), true),
            None => (it.codigo_fornecedor.as_str(), false),
        };
        let compacto = texto::compactar(cod_vincular);
        if !cab.fornecedor_id.is_empty() && !compacto.is_empty() && (foi_corrigido || !ambiguos.contains(&compacto)) {
            crate::catalogo::codigos::vincular_fornecedor(
                conn,
                &cab.fornecedor_id,
                cod_vincular,
                &produto_id,
                it.fator,
                if foi_corrigido {
                    crate::catalogo::codigos::JaLigado::ManterPecaAtualizarFator
                } else {
                    crate::catalogo::codigos::JaLigado::PassarPecaEFator
                },
            )?;
            produtos::atualizar_indice_busca(conn, &produto_id)?;
        }
    }
    conn.execute(
        "UPDATE compra SET situacao = 'lancada', lancada_em = ?2, lancada_por = ?3 WHERE id = ?1",
        params![id, tempo::agora(), usuario_id],
    )?;
    resumo.parcelas_pagar = crate::pagar::criar_da_compra(conn, dispositivo, usuario_id, id, &duplicatas)? as i64;
    resumo.encomendas = crate::encomendas::chegou_na_compra(conn, dispositivo, usuario_id, id, &entraram)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "compra.lancar",
        "compra",
        id,
        &[format!(
            "{} itens no estoque · {} peças novas · {} preços atualizados",
            resumo.itens_estoque, resumo.pecas_novas, resumo.precos_atualizados
        )],
    )?;
    Ok(resumo)
}

/// Troca o custo da peça e, se pedido, o preço das tabelas que têm % de
/// lucro. Se o custo baixou, o preço só baixa quando `baixar_preco`.
/// Devolve as frases do que mudou e se algum preço mudou.
#[allow(clippy::too_many_arguments)]
fn atualizar_custo(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    produto_id: &str,
    custo: i64,
    atualizar_precos: bool,
    baixar_preco: bool,
    tabelas: &[config::TabelaPreco],
) -> Resultado<(Vec<String>, bool)> {
    let antes: i64 = conn.query_row("SELECT custo FROM produto WHERE id = ?1", [produto_id], |l| l.get(0))?;
    // R5 (D-AUD-4, decisão do proprietário de 25/11/2026): a compra com custo zero (bonificação do fornecedor) não
    // troca o custo da peça, nem o preço, nem o % de lucro. Antes o custo ia a zero e o lucro no DRE ficava maior
    // do que é. A entrada no estoque continua; o registro da compra diz que foi bonificação.
    if custo == 0 && antes > 0 {
        return Ok((
            vec![format!(
                "Bonificação (custo zero): o custo da peça continua R$ {}",
                numeros::escrever_dinheiro(antes)
            )],
            false,
        ));
    }
    let baixou = antes > 0 && custo < antes;
    let atualizar_precos = atualizar_precos && (!baixou || baixar_preco);
    let mut detalhes = Vec::new();
    if antes != custo {
        detalhes.push(format!(
            "Custo: {} → {}",
            if antes > 0 { numeros::escrever_dinheiro(antes) } else { "—".into() },
            numeros::escrever_dinheiro(custo)
        ));
    }
    let mut mudou_preco = false;
    if custo == antes {
        // O mesmo custo não refaz o preço: o lucro gravado tem duas casas, e a conta mudaria em centavos, em silêncio,
        // um preço escrito à mão (custo 1.000,00 e preço 1.333,33 virariam 1.333,30). A tabela com lucro e ainda sem
        // preço ganha o dela.
        if atualizar_precos && custo > 0 {
            let frases = precos::completar_sem_preco(conn, produto_id, custo, tabelas)?;
            mudou_preco = !frases.is_empty();
            detalhes.extend(frases);
        }
    } else if atualizar_precos && custo > 0 {
        let sem_preco = |conn| -> Resultado<bool> {
            Ok(!precos::gravados(conn, produto_id)?.iter().any(|l| l.tabela == 1 && l.valor().is_some()))
        };
        let faltava = sem_preco(conn)?;
        let frases = precos::refazer_pelo_custo(conn, produto_id, custo, tabelas)?;
        mudou_preco = !frases.is_empty();
        detalhes.extend(frases);
        // A peça sem preço pede o valor na hora da venda. Quem respondeu "passa a ser R$ x" escolheu o preço, e a venda
        // passa a usar o escolhido. Com o preço já gravado, a marca é da pessoa e fica.
        if baixou
            && faltava
            && !sem_preco(conn)?
            && conn.execute("UPDATE produto SET preco_aberto = 0 WHERE id = ?1 AND preco_aberto <> 0", [produto_id])?
                > 0
        {
            detalhes.push("Preço na hora da venda: sim → não".into());
        }
    } else if custo > 0 {
        // Sem atualizar o preço, o % de lucro muda (o preço fica). D-15: a
        // mesma conta do cadastro (`numeros::lucro_por_preco`), que arredonda
        // certo também com o preço abaixo do custo.
        precos::manter_com_custo_novo(conn, produto_id, custo)?;
    }
    if !detalhes.is_empty() {
        conn.execute(
            "UPDATE produto SET custo = ?2, atualizado_em = ?3, atualizado_por = ?4, dispositivo = ?5 WHERE id = ?1",
            params![produto_id, custo, tempo::agora(), usuario_id, dispositivo],
        )?;
    }
    Ok((detalhes, mudou_preco))
}

/// T111 (Opção C): finaliza a peça recém-criada na importação ao lançar sua
/// primeira compra (sem movimentos nem edição manual): aplica unidade UN se
/// houve fator > 1 e o custo real. Só recalcula preços com margem já gravada.
fn finalizar_peca_importada(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    produto_id: &str,
    it: &ItemBanco,
    custo: i64,
    tabelas: &[config::TabelaPreco],
) -> Resultado<Vec<String>> {
    let (antes, unidade_antes): (i64, String) =
        conn.query_row("SELECT custo, unidade FROM produto WHERE id = ?1", [produto_id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })?;
    let mut detalhes = Vec::new();
    let mudar_unidade = it.fator != 1000 && unidade_antes != "UN";
    if antes != custo {
        detalhes.push(format!(
            "Custo: {} → {}",
            if antes > 0 { numeros::escrever_dinheiro(antes) } else { "—".into() },
            numeros::escrever_dinheiro(custo)
        ));
    }
    if custo > 0 {
        detalhes.extend(precos::refazer_pelo_custo(conn, produto_id, custo, tabelas)?);
    }
    if mudar_unidade || antes != custo || !detalhes.is_empty() {
        conn.execute(
            "UPDATE produto SET custo = ?2, unidade = CASE WHEN ?6 THEN 'UN' ELSE unidade END,
                    atualizado_em = ?3, atualizado_por = ?4, dispositivo = ?5
              WHERE id = ?1",
            params![produto_id, custo, tempo::agora(), usuario_id, dispositivo, mudar_unidade],
        )?;
    }
    Ok(detalhes)
}

/// Cadastra uma peça nova com os dados do item da nota.
fn cadastrar_peca(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    it: &ItemBanco,
    custo: i64,
) -> Resultado<String> {
    let dados = crate::importar::DadosDoXml {
        unidade: if it.fator == 1000 { &it.unidade } else { "UN" },
        ncm: &it.ncm,
        cest: &it.cest,
        origem_fiscal: it.origem,
        cst_pis: &it.cst_pis,
        valor_unitario: custo,
        venda_da_loja: false,
    };
    // A compra digitada continua exigindo nome. O fator já converteu a quantidade para unidades.
    let f = crate::importar::ficha_do_xml(
        conn,
        crate::importar::nome_limitado(&it.descricao),
        &dados,
        &it.gtin,
        &it.gtins_ficha(),
    )?;
    let id = produtos::salvar(conn, dispositivo, usuario_id, &f)?;
    produtos::registrar_gtins_xml(conn, &id, &f.gtins)?;
    Ok(id)
}

/// R13 (DP-42): os itens das compras em rascunho que são da peça juntada (D) passam para a raiz (K) (lançar não
/// mexe no estoque nem no custo de D).
pub fn passar_para_juncao(conn: &Connection, d: &str, k: &str) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE compra_item SET produto_id = ?2 WHERE produto_id = ?1
           AND compra_id IN (SELECT id FROM compra WHERE situacao = 'rascunho')",
        params![d, k],
    )?)
}

/// 016 T033 (D5): o desfazer do lote de pendências do XML solta os itens das compras em rascunho que apontavam para as
/// peças criadas pelo lote (voltam a "sem decisão"). A compra lançada ou estornada nunca é tocada. Para os outros caixas,
/// cada nota é uma mudança: os itens dela voltam juntos.
pub(crate) fn soltar_pecas_dos_rascunhos(conn: &Connection, pecas: &[String]) -> Resultado<usize> {
    let pecas = serde_json::to_string(pecas)?;
    let notas: Vec<String> = conn
        .prepare(
            "SELECT id FROM compra WHERE situacao = 'rascunho' AND id IN (
                SELECT compra_id FROM compra_item WHERE produto_id IN (SELECT value FROM json_each(?1))) ORDER BY id",
        )?
        .query_map([&pecas], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    let mut soltos = 0;
    for nota in &notas {
        soltos += conn.execute(
            "UPDATE compra_item SET acao = '', produto_id = NULL, achado_por = ''
              WHERE compra_id = ?1 AND produto_id IN (SELECT value FROM json_each(?2))",
            [nota, &pecas],
        )?;
        operacao_inteira::separar_inteira(conn)?;
    }
    Ok(soltos)
}

/// A compra já estornada em outro computador, que aqui ainda aparece lançada: estornada de novo, as peças sairiam duas vezes
/// do estoque.
const JA_ESTORNADA: crate::sync::Desfeito = crate::sync::Desfeito {
    comando: crate::operacoes::ESTORNAR_COMPRA,
    fato: "Esta compra já foi estornada",
    em_instantes: "Em instantes ela aparece estornada aqui.",
    por_la: "Nos outros computadores ela já está estornada: o que mais for preciso, faça por lá.",
    aqui_tambem: "",
};

/// Desfaz a entrada no estoque (`pecas_da_compra`). O custo e os preços não voltam (podem ter
/// mudado de novo depois).
pub fn estornar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    crate::sync::exigir_editavel(conn, "compra", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", id)?;
    let cab = cabecalho(conn, id)?;
    if cab.situacao != "lancada" {
        return Err(Erro::validacao("Só dá para estornar uma compra lançada."));
    }
    JA_ESTORNADA.exigir(conn, id)?;
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo do estorno."));
    }
    // 0915-L (R14): as contas a pagar da compra conferidas antes de mudar qualquer coisa.
    crate::sync::exigir_filhos_prontos(conn, "conta_pagar", "compra_id", id)?;
    let pecas = pecas_da_compra(conn, id)?;
    for (peca, _) in &pecas {
        if importar::impedimento_da_peca(conn, peca)? == Some("servico") {
            return Err(Erro::validacao(
                "Uma peça desta compra virou serviço. Volte o cadastro para peça antes de estornar.",
            ));
        }
    }
    crate::pagar::cancelar_da_compra(conn, usuario_id, id)?;
    crate::encomendas::desfazer_da_compra(conn, dispositivo, usuario_id, id)?;
    let conferir = aviso_estorno(conn, id, &cab.fornecedor_id, &cab.situacao, itens_banco(conn, id)?)?;
    let texto_motivo = format!("Estorno da compra NF {} · {motivo}", cab.numero);
    for (peca, quanto) in pecas {
        let antes = estoque::saldo(conn, &peca)?;
        estoque::lancar(conn, dispositivo, Some(usuario_id), &peca, -quanto, "estorno_compra", &texto_motivo)?;
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "compra.estornar",
            "produto",
            &peca,
            &[
                format!(
                    "Estoque: {} → {} (−{})",
                    numeros::escrever_quantidade(antes),
                    numeros::escrever_quantidade(antes - quanto),
                    numeros::escrever_quantidade(quanto)
                ),
                texto_motivo.clone(),
            ],
        )?;
    }
    conn.execute("UPDATE compra SET situacao = 'estornada' WHERE id = ?1", [id])?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "compra.estornar",
        "compra",
        id,
        &[vec![format!("Motivo: {motivo}")], if conferir.is_empty() { vec![] } else { vec![conferir] }].concat(),
    )?;
    Ok(())
}

/// Apaga uma compra em rascunho (nada foi para o estoque). O-4: a auditoria
/// dela fica (quem importou e quando) e ganha uma linha dizendo que o
/// rascunho foi descartado; o rascunho não vira compra lançada.
pub fn excluir_rascunho(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<()> {
    // Achado 8a: bloqueia descarte se a compra ou algum item tiver referência inconsistente no sync.
    crate::sync::exigir_editavel(conn, "compra", id)?;
    crate::sync::exigir_filhos_editaveis(conn, "compra_item", "compra_id", id)?;
    let cab = cabecalho(conn, id)?;
    if cab.situacao != "rascunho" {
        return Err(Erro::validacao("Só dá para descartar uma compra que ainda não foi lançada."));
    }
    exigir_sem_lancamento_a_caminho(conn, id)?;
    // T111 (A5): coleta antes do DELETE as peças ligadas neste rascunho; após
    // apagar a compra, remove somente as que nasceram de importação de compra e
    // ficaram órfãs (sem outros rascunhos, movimentos, vendas ou edições).
    let ligadas: Vec<(String, String)> = conn
        .prepare(
            "SELECT produto_id, codigo_fornecedor FROM compra_item WHERE compra_id = ?1 AND produto_id IS NOT NULL",
        )?
        .query_map([id], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    conn.execute("DELETE FROM compra WHERE id = ?1", [id])?;
    // Achado 8b: remove pendências abertas exclusivas da nota descartada.
    crate::compras::pendencias::limpar_pendencias_da_nota_descartada(conn, &cab.chave)?;
    let mut vistos = HashSet::new();
    for (pid, cod_forn) in ligadas {
        if vistos.insert(pid.clone()) && crate::sync::exigir_editavel(conn, "produto", &pid).is_ok() {
            produtos::remover_provisorio_se_orfao(conn, dispositivo, usuario_id, &pid, &cab.fornecedor_id, &cod_forn)?;
        }
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "compra.descartar",
        "compra",
        id,
        &[format!("Rascunho da NF {} descartado (nada foi para o estoque)", cab.numero)],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Lista.
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CompraResumo {
    pub id: String,
    pub fornecedor: String,
    pub numero: String,
    pub emissao: String,
    pub itens: i64,
    pub pendentes: i64,
    pub total: String,
    pub situacao: String,
    pub autorizacao: String,
    pub pode_lancar: bool,
}

pub fn listar(conn: &Connection, busca: &str, limite: i64) -> Resultado<Vec<CompraResumo>> {
    listar_filtrada(conn, busca, "", limite)
}

pub fn listar_filtrada(conn: &Connection, busca: &str, filtro: &str, limite: i64) -> Resultado<Vec<CompraResumo>> {
    consultar_lista(conn, busca, filtro, limite.clamp(1, 5000))
}

fn consultar_lista(conn: &Connection, busca: &str, filtro: &str, limite: i64) -> Resultado<Vec<CompraResumo>> {
    let clausula_filtro = match filtro.trim() {
        "" | "todas" => "1 = 1",
        "aguardando_autorizacao" => {
            "c.situacao = 'rascunho' AND c.xml <> '' \
             AND c.autorizacao NOT IN ('confirmada_gerente', 'comprovada_sefaz', 'anterior', 'negada')"
        }
        "rascunho" => "c.situacao = 'rascunho'",
        "lancada" => "c.situacao = 'lancada'",
        "negada" => "c.situacao = 'rascunho' AND c.xml <> '' AND c.autorizacao = 'negada'",
        // D11 (T2-3 e T2-22): pronta = rascunho sem item sem decisão no estado efetivo e com a autorização que deixa
        // lançar; vai no WHERE, antes do LIMIT.
        "prontas" => {
            "c.situacao = 'rascunho' AND {AUTORIZACAO}
             AND NOT EXISTS (SELECT 1 FROM compra_item i WHERE i.compra_id = c.id AND {SEM_DECISAO})"
        }
        _ => return Err(Erro::validacao("Filtro de compras inválido.")),
    };
    let clausula_filtro = clausula_filtro
        .replace("{AUTORIZACAO}", SQL_AUTORIZACAO_PERMITE)
        .replace("{SEM_DECISAO}", SQL_ITEM_SEM_DECISAO);
    let busca = texto::busca_por_campos(busca, "nf");
    let ordem = if busca.datas.iter().any(|t| t.len() == 5) {
        "c.emissao DESC, c.criado_em DESC, c.id"
    } else {
        "CASE c.situacao WHEN 'rascunho' THEN 0 ELSE 1 END, c.emissao DESC, c.criado_em DESC, c.id"
    };
    let datas = serde_json::to_string(&busca.datas)?;
    // Chave completa é exata. Nunca achá-la por acaso em outra parte da nota.
    let chave = busca.palavras.iter().find(|p| p.len() == 44 && p.bytes().all(|b| b.is_ascii_digit()));
    let sql = format!(
        "SELECT c.id, COALESCE(p.nome, ''), c.numero, c.emissao,
                (SELECT COUNT(*) FROM compra_item i WHERE i.compra_id = c.id),
                (SELECT COUNT(*) FROM compra_item i WHERE i.compra_id = c.id AND {SQL_ITEM_SEM_DECISAO}),
                c.total, c.situacao, c.autorizacao, c.xml <> '', CASE WHEN c.fornecedor_id IS NULL THEN c.xml END,
                COALESCE(p.busca,''),c.chave,
                CASE WHEN ?4 THEN (SELECT group_concat(i.descricao, ' ') FROM compra_item i WHERE i.compra_id=c.id) END
           FROM compra c LEFT JOIN pessoa p ON p.id = c.fornecedor_id
          WHERE ({clausula_filtro})
            AND (?1 IS NULL OR c.numero=?1)
            AND (?2 IS NULL OR c.chave=?2)
            AND NOT EXISTS (SELECT 1 FROM json_each(?3) d
                              WHERE strftime('%Y',c.emissao) IS NULL OR d.value NOT IN
                                (strftime('%d/%m',c.emissao),strftime('%d/%m/%Y',c.emissao),strftime('%m/%Y',c.emissao)))
          ORDER BY {ordem}"
    );
    let mut c = conn.prepare(&sql)?;
    let mut linhas = c.query(params![busca.numero, chave, datas, !busca.palavras.is_empty()])?;
    let mut resultado = Vec::new();
    let palavras: Vec<_> = busca.palavras.iter().map(|p| (p.as_str(), texto::compactar(p))).collect();
    // O emitente sem ficha só existe na nota. Aplicar o limite depois de buscar nos
    // campos permitidos, sem consultar o destinatário, o protocolo ou o XML como texto.
    while limite < 0 || resultado.len() < limite as usize {
        let Some(l) = linhas.next()? else { break };
        let numero: String = l.get(2)?;
        let mut fornecedor: String = l.get(1)?;
        let mut campos: String = l.get(11)?;
        if let Some(xml) = l.get::<_, Option<String>>(10)?.filter(|s| !s.is_empty()) {
            if let Ok(nota) = nfe_xml::ler(&xml) {
                let e = nota.emitente;
                fornecedor = e.nome;
                campos = format!("{} {} {} {}", fornecedor, e.fantasia, e.documento, e.telefone);
            }
        }
        if !palavras.is_empty() {
            let chave: String = l.get(12)?;
            let itens = l.get::<_, Option<String>>(13)?.unwrap_or_default();
            let texto = texto::normalizar(&format!("{campos} {itens}"));
            if !palavras.iter().all(|(palavra, compacta)| {
                numero.contains(*palavra)
                    || chave.contains(*palavra)
                    || texto.contains(*palavra)
                    || (compacta.as_str() != *palavra && texto.contains(compacta.as_str()))
            }) {
                continue;
            }
        }
        let autorizacao: String = l.get(8)?;
        let tem_xml: bool = l.get(9)?;
        let pode_lancar = autorizacao_permite_lancar(tem_xml, &autorizacao);
        resultado.push(CompraResumo {
            id: l.get(0)?,
            fornecedor,
            numero,
            emissao: fiscal::data_br(&l.get::<_, String>(3)?),
            itens: l.get(4)?,
            pendentes: l.get(5)?,
            total: numeros::escrever_dinheiro(l.get(6)?),
            situacao: l.get(7)?,
            autorizacao,
            pode_lancar,
        });
    }
    Ok(resultado)
}

/// Só nos testes: libera uma compra como faria o gerente (D7), pelo mesmo
/// caminho do programa (`registrar_conferencia`).
#[cfg(test)]
pub(crate) fn liberar_para_teste(c: &Connection, d: &str, id: &str) {
    let g: String = match c
        .query_row("SELECT id FROM usuario WHERE gerente = 1 AND ativo = 1 LIMIT 1", [], |l| l.get(0))
        .optional()
        .unwrap()
    {
        Some(g) => g,
        None => {
            let g = crate::usuarios::criar(c, d, "Gerente de teste", "Gerente-teste-123", true).unwrap().id;
            crate::usuarios::definir_gerente(c, &g, true).unwrap();
            g
        }
    };
    let agora: String = c.query_row("SELECT strftime('%d/%m/%Y %H:%M', 'now', 'localtime')", [], |l| l.get(0)).unwrap();
    let conf = Conferencia {
        id: id.into(),
        situacao: "autorizada".into(),
        protocolo: "135260000000001".into(),
        conferido_em: agora,
    };
    registrar_conferencia(c, d, &g, &conf).unwrap();
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos das compras (notas de entrada) (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde_json::{json, Value};

    use crate::compras::espera;
    use crate::despacho::{ler, marcar_feita, Classe, Comando, Estorno, Id, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::nfe_xml;
    use crate::{arquivos, compras, importar};

    #[derive(Default, serde::Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct EntradaComprasListar {
        completa: bool,
        texto: String,
        limite: Option<i64>,
        filtro: String,
    }

    #[derive(Default, serde::Deserialize)]
    #[serde(rename_all = "camelCase", default)]
    struct EntradaCompraImportar {
        caminho: String,
        caminhos: Vec<String>,
        fornecedores_escolhidos: crate::pessoas::EscolhasFornecedor,
        /// 024 T006: a tela mostra o que está esperando (`compras_espera`); sem isto, nada fica guardado.
        guardar_espera: bool,
    }

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "compras_contagem", classe: Classe::Leitura, funcao: compras_contagem },
        Comando { nome: "compras_listar", classe: Classe::Leitura, funcao: compras_listar },
        Comando { nome: "compra_importar", classe: Classe::Caixa, funcao: compra_importar },
        Comando { nome: "compras_espera", classe: Classe::Leitura, funcao: compras_espera },
        Comando { nome: "compras_espera_guardar", classe: Classe::Caixa, funcao: compras_espera_guardar },
        Comando { nome: "compras_espera_nota", classe: Classe::Leitura, funcao: compras_espera_nota },
        Comando { nome: "compras_espera_tirar", classe: Classe::Caixa, funcao: compras_espera_tirar },
        Comando { nome: "compra_abrir", classe: Classe::Leitura, funcao: compra_abrir },
        Comando { nome: "compra_atualizar", classe: Classe::Caixa, funcao: compra_atualizar },
        Comando { nome: "compra_lancar", classe: Classe::Caixa, funcao: compra_lancar },
        Comando { nome: "compra_estornar", classe: Classe::Gerente("estornar"), funcao: compra_estornar },
        Comando { nome: "compra_descartar", classe: Classe::Caixa, funcao: compra_descartar },
        // T-2 (a): a prévia lê os arquivos da importação, que é do gerente;
        // só com a senha (a da tela, DP-52 (b)) ou quem a loja liberou.
        Comando {
            nome: "importar_previa",
            classe: Classe::ConsultaDoGerente("configuracoes"),
            funcao: importar_previa,
        },
        Comando { nome: "importar_cadastros", classe: Classe::Gerente("configuracoes"), funcao: importar_cadastros },
    ];

    fn compras_contagem(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        Ok(json!(compras::contagem(p.conn)?))
    }

    fn compras_listar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: EntradaComprasListar = ler(dados)?;
        let limite = if d.completa { -1 } else { d.limite.unwrap_or(300).clamp(1, 5000) };
        Ok(json!(compras::consultar_lista(p.conn, &d.texto, &d.filtro, limite)?))
    }

    // Um arquivo escolhido: um XML, um .zip ou .rar com várias notas,
    // ou uma pasta. Cada nota vira uma compra; o que falhar vem em "erros".
    //
    // T108 (texto R do proprietário, 21/11/2026): num pacote (pasta, .zip, .rar), a nota que já está em Compras é
    // contada à parte ("jaEmCompras"), não é erro; o XML sozinho repetido continua recusado. O que é de Peças (o
    // fornecedor; o item sem peça vai para as pendências que a tela de Peças mostra) segue como antes.
    fn compra_importar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        // Este comando importa cada nota em sua própria transação e não nasce de um trabalho da TelaCompra. Não
        // aceitar um vínculo cuja marca seria gravada somente depois dos commits das notas.
        if dados["trabalhoId"].as_str().is_some_and(|id| !id.trim().is_empty()) {
            return Err(crate::erro::Erro::campo(
                "trabalhoId",
                "A importação em lote não conclui um rascunho de compra.",
            ));
        }
        let d: EntradaCompraImportar = ler(dados)?;
        // Achado 2: aceita tanto `{ caminho }` quanto `{ caminhos: [...] }` (seleção múltipla/arraste)
        // para que `analisar_lote` e `pacote` vejam o lote inteiro de uma vez.
        let entradas: Vec<String> = if !d.caminhos.is_empty() {
            d.caminhos.into_iter().filter(|c| !c.trim().is_empty()).collect()
        } else if !d.caminho.trim().is_empty() {
            vec![d.caminho]
        } else {
            Vec::new()
        };
        if entradas.is_empty() {
            return Err(Erro::validacao("Escolha o arquivo XML da nota."));
        }
        // 0.9.17: sem o CNPJ da loja (ou com um inválido) não importa:
        // a tela leva a Configurações › Loja e volta com os arquivos.
        let loja_cnpj = crate::requisitos::exigir_cnpj_da_loja(p.conn, crate::requisitos::PARA_COMPRAS);
        if loja_cnpj.is_err() && d.guardar_espera {
            let tx = p.conn.transaction()?;
            espera::esperar_o_cnpj(&tx, p.disp, p.usuario_id, &entradas)?;
            tx.commit()?;
        }
        let loja_cnpj = loja_cnpj?;
        // Uma extensão recusada tem motivo definitivo. Não devolver o lote inteiro
        // à fila por causa dela. O arquivo ausente ainda pode voltar ao lugar.
        let lista = if d.guardar_espera { arquivos::xmls_da_fila(&entradas)? } else { arquivos::xmls(&entradas)? };
        // T111 (A4): pré-analisa o pacote inteiro para detectar códigos e GTINs ambíguos entre notas.
        let mut lote = compras::analisar_lote(
            &loja_cnpj,
            lista.iter().map(|x| if x.erro.is_empty() { x.texto.as_str() } else { "" }),
        );
        lote.escolhas = d.fornecedores_escolhidos;
        // Antes da primeira transação, conferir apenas os documentos ambíguos.
        // Não expor fichas a partir de documento sem assinatura ou de outra loja.
        let mut conferidos = std::collections::HashSet::new();
        let mut pendentes = Vec::new();
        for (i, doc) in &lote.emitentes {
            if conferidos.contains(doc) {
                continue;
            }
            if let Some(mut grupo) = crate::pessoas::conferir_fornecedor(p.conn, doc, "", lote.escolhas.get(doc))? {
                let v = match compras::verificar_para_compra(p.conn, &lista[*i].texto) {
                    Ok(v) => v,
                    Err(Erro::Validacao { .. }) => continue,
                    Err(e) => return Err(e),
                };
                if compras::ja_importada(p.conn, &v.nota)?.is_some() {
                    continue;
                }
                grupo.nome = v.nota.emitente.nome;
                pendentes.push(grupo);
            }
            conferidos.insert(doc.clone());
        }
        if !pendentes.is_empty() {
            // T059-R9: a escolha é uma consulta sem efeito. Não guardar as
            // fichas na lista de operações concluídas enquanto se decide.
            return Ok(json!({ "compras": [], "erros": [], "conflitos": [], "fornecedoresConferir": pendentes }));
        }
        // T108 / T111: múltiplos arquivos, pasta ou arquivo compactado são tratados como pacote.
        let pacote = entradas.len() > 1
            || lista.len() > 1
            || lista.iter().any(|x| x.nome.contains(" › "))
            // N4 da 2ª conferência: o caminho como o `arquivos` o lê (aceita `file://` e `%xx`).
            || entradas.iter().any(|c| arquivos::caminho_local(c).is_dir());
        let mut fichas = Vec::new();
        let mut erros = Vec::new();
        // Notas emitidas para outro CNPJ: não entram; a tela mostra a
        // janela de conflito para conferir ou descartar.
        let mut conflitos = Vec::new();
        let mut de_outro_cnpj = Vec::new();
        let mut ja_em_compras = 0i64;
        let mut pecas_cadastradas = 0i64;
        let mut pendencias_identificacao = 0i64;
        for x in lista {
            if !x.erro.is_empty() {
                erros.push(format!("{}: {}", x.nome, x.erro));
                continue;
            }
            // As notas de antes já estão confirmadas: daqui em diante, o que falhar não vira erro do comando inteiro.
            let guardar_lote = d.guardar_espera && pacote && fichas.is_empty();
            match importar_nota(p, &x.texto, &lote, pacote, guardar_lote.then_some(entradas.as_slice())) {
                Ok((c, ficha)) => {
                    pecas_cadastradas += c.pecas_cadastradas;
                    pendencias_identificacao += c.pendencias_identificacao;
                    fichas.push(ficha);
                }
                // Dentro de um pacote, eventos (cancelamento, carta de
                // correção) e outros XMLs que não são nota são pulados. T081
                // (OPUS-C-3): o XML que nem abre (a nota cortada ao meio, o
                // arquivo estragado) não é pulado: vem em `erros`.
                Err(e)
                    if pacote
                        && ["não é de uma NF-e", "resumo ou um evento", "CT-e"]
                            .iter()
                            .any(|t| e.to_string().contains(t)) => {}
                Err(e) if e.nome_do_campo() == Some(compras::CAMPO_OUTRO_CNPJ) => {
                    let conflito = compras::conflito_cnpj(p.conn, &x.nome, &x.texto).map(|c| json!(c));
                    match conflito.and_then(|c| Ok((espera::Nota::nova(c.clone(), &x)?, c))) {
                        Ok((nota, conflito)) => {
                            de_outro_cnpj.push(nota);
                            conflitos.push(conflito);
                        }
                        Err(e) => erros.push(nao_entrou(&x.nome, &e)),
                    }
                }
                // T108: a nota que já está em Compras, num pacote, é contada (não é erro).
                Err(e) if pacote && e.nome_do_campo() == Some(compras::CAMPO_JA_IMPORTADA) => ja_em_compras += 1,
                Err(e) => erros.push(nao_entrou(&x.nome, &e)),
            }
        }
        if fichas.is_empty() && erros.is_empty() && conflitos.is_empty() && ja_em_compras == 0 {
            let motivo = "Não achei nenhuma NF-e nesse arquivo.";
            if !d.guardar_espera {
                return Err(Erro::validacao(motivo));
            }
            erros.push(motivo.into());
        }
        // Com alguma nota em Compras, a resposta tem de dizer que ela entrou, mesmo que não dê para gravar mais nada (o
        // disco encheu): "não deu para gravar" seria mentira, e a falha das duas gravações abaixo fica no registro
        // técnico. O que a espera guardaria vai na resposta, e repetir não duplica (a chave de acesso de cada nota).
        let entrou = !fichas.is_empty();
        if d.guardar_espera {
            let guardar = || -> Resultado<()> {
                let tx = p.conn.transaction()?;
                espera::depois_de_importar(&tx, p.disp, p.usuario_id, &entradas, de_outro_cnpj, &erros)?;
                Ok(tx.commit()?)
            };
            match guardar() {
                Err(e) if entrou => {
                    crate::registro::anotar(&format!("compra_importar: a espera não foi guardada: {e}"))
                }
                r => r?,
            }
        }
        let mut resposta = json!({ "compras": fichas, "erros": erros, "conflitos": conflitos });
        // T108 / T111: só quando > 0 (a resposta de antes fica igual).
        if ja_em_compras > 0 {
            resposta["jaEmCompras"] = json!(ja_em_compras);
        }
        if pecas_cadastradas > 0 {
            resposta["pecasCadastradas"] = json!(pecas_cadastradas);
        }
        if pendencias_identificacao > 0 {
            resposta["pendenciasIdentificacao"] = json!(pendencias_identificacao);
        }
        // R0, EXCEÇÃO documentada: um pacote grava uma transação por nota; a marca vai numa transação
        // própria no fim. Cada nota já é recusada se repetida (a chave de acesso de 44 dígitos, acima).
        // T059-R9: notas recusadas por outro CNPJ nunca são gravadas no banco, nem por 30 dias em
        // `operacao_feita` (se só houve conflitos/erros, não cria linha; em lote misto, grava sem o
        // payload de `conflitos`), honrando literalmente "A nota não foi importada e nada foi gravado".
        if entrou {
            let mut resposta_registro = resposta.clone();
            resposta_registro["conflitos"] = json!([]);
            let mut marcar = || -> Resultado<()> {
                let tx = p.conn.transaction()?;
                marcar_feita(&tx, p.operacao.as_ref(), &resposta_registro)?;
                Ok(tx.commit()?)
            };
            if let Err(e) = marcar() {
                crate::registro::anotar(&format!("compra_importar: a operação não foi marcada: {e}"));
            }
        }
        Ok(resposta)
    }

    /// Uma nota, na transação dela: a compra e o que a resposta mostra dela. Se falhar, até na confirmação (é onde o disco
    /// cheio aparece), nada dela fica em Compras.
    fn importar_nota(
        p: &mut Pedido,
        xml: &str,
        lote: &compras::AmbiguidadesLote,
        pacote: bool,
        guardar_lote: Option<&[String]>,
    ) -> Resultado<(compras::CompraCriada, Value)> {
        let tx = p.conn.transaction()?;
        let v = compras::verificar_para_compra(&tx, xml)?;
        if let Some(e) = compras::ja_importada(&tx, &v.nota)? {
            return Err(e);
        }
        // Junto da primeira nota aceita, conservar os caminhos até o resultado do lote.
        // Após uma queda a pessoa pode repetir. A chave da nota impede nova entrada.
        if let Some(arquivos) = guardar_lote {
            espera::esperar_o_cnpj(&tx, p.disp, p.usuario_id, arquivos)?;
        }
        let c = compras::criar_compra_com_opcoes(&tx, p.disp, p.usuario_id, xml, &v, true, lote)?;
        // T110-N8: em pacote (pasta, .zip/.rar ou seleção múltipla), devolve só o resumo enxuto (`id` + `numero`) para
        // evitar carregar centenas/milhares de fichas completas na memória de uma só vez.
        let ficha = if pacote { json!({ "id": c.id, "numero": c.numero }) } else { json!(compras::ficha(&tx, &c.id)?) };
        tx.commit()?;
        Ok((c, ficha))
    }

    /// O arquivo que não entrou e o motivo. O-2 (7.3): como no "Trazer cadastros", o erro do banco vai curto para a tela; o
    /// detalhe (o texto do SQLite) fica no registro técnico.
    fn nao_entrou(arquivo: &str, e: &Erro) -> String {
        if matches!(e, Erro::Banco(_) | Erro::Interno(_)) {
            crate::registro::anotar(&format!("compra_importar: {e}"));
        }
        format!("{arquivo}: {}", e.para_a_tela())
    }

    // 024 T006: o que está esperando em Compras. Nada é importado por aqui.
    fn compras_espera(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        espera::para_a_tela(p.conn, p.disp, p.usuario_id)
    }

    // A seleção pertence à pessoa no caixa atual. Guardar antes da leitura
    // demorada cobre também um pacote em que nenhuma nota serve para compra.
    fn compras_espera_guardar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: EntradaCompraImportar = ler(dados)?;
        let arquivos: Vec<_> = d.caminhos.into_iter().filter(|c| !c.trim().is_empty()).collect();
        if arquivos.is_empty() {
            return Err(Erro::validacao("Escolha o arquivo XML da nota."));
        }
        let tx = p.conn.transaction()?;
        espera::esperar_o_cnpj(&tx, p.disp, p.usuario_id, &arquivos)?;
        tx.commit()?;
        Ok(json!({}))
    }

    // Uma nota de outro CNPJ com os itens, relidos do arquivo. Se ele sumiu, o resumo e o `aviso` com o nome dele.
    fn compras_espera_nota(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let nota = espera::nota(p.conn, p.disp, p.usuario_id, &d.id)?;
        let mut resposta = nota.para_a_tela();
        let (itens, aviso) = match nota.reler() {
            Some(x) => {
                let lida = json!(compras::conflito_cnpj(p.conn, &x.nome, &x.texto)?);
                resposta["lojaNome"] = lida["lojaNome"].clone();
                resposta["lojaDocumento"] = lida["lojaDocumento"].clone();
                (lida["itens"].clone(), String::new())
            }
            None => (json!([]), nota.aviso_dos_arquivos()),
        };
        resposta["itens"] = itens;
        resposta["aviso"] = json!(aviso);
        Ok(resposta)
    }

    fn compras_espera_tirar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: espera::Tirar = ler(dados)?;
        let tx = p.conn.transaction()?;
        espera::tirar(&tx, p.disp, p.usuario_id, &d)?;
        tx.commit()?;
        espera::para_a_tela(p.conn, p.disp, p.usuario_id)
    }

    // T108 (texto R): o "Trazer cadastros pelo XML" (Peças), aqui porque também leva as notas de compra a Compras
    // (só este módulo conhece as regras de Compras; o `importar` não depende dele). Mesmo nome, entrada, resposta e
    // permissão de antes (vieram do `importar::comandos`).
    fn importar_previa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        // P-5: sem nenhuma opção no pedido, a prévia supõe todas marcadas.
        let com_opcoes = ["clientes", "fornecedores", "pecasLoja", "pecasFornecedor", "compras"]
            .iter()
            .any(|k| dados.get(k).is_some());
        let mut d: importar::Entrada = ler(dados)?;
        if !com_opcoes {
            d = importar::Entrada {
                arquivos: d.arquivos,
                fornecedores_escolhidos: d.fornecedores_escolhidos,
                ..importar::Entrada::todas()
            };
        }
        let classificar = compras::classificar_para_compras;
        let criar = |_: &rusqlite::Connection, _: &str, _: &nfe_xml::NotaVerificada| -> Resultado<()> {
            Err(Erro::Interno("a prévia não grava".into()))
        };
        let gancho = importar::GanchoCompras { classificar: &classificar, criar: &criar };
        Ok(json!(importar::previa_com_compras(p.conn, &d, Some(&gancho))?))
    }

    fn importar_cadastros(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: importar::Entrada = ler(dados)?;
        let (disp, usuario) = (p.disp, p.usuario_id);
        let tx = p.conn.transaction()?;
        let classificar = compras::classificar_para_compras;
        let lote = compras::AmbiguidadesLote { escolhas: d.fornecedores_escolhidos.clone(), ..Default::default() };
        let criar = |c: &rusqlite::Connection, xml: &str, v: &nfe_xml::NotaVerificada| -> Resultado<()> {
            let adiadas = d.pecas_fornecedor && !compras::primeiro_xml::possiveis(c, &v.nota.emitente)?.is_empty();
            compras::criar_compra_com_opcoes(c, disp, usuario, xml, v, adiadas, &lote).map(|_| ())
        };
        let gancho = importar::GanchoCompras { classificar: &classificar, criar: &criar };
        let r = importar::importar_com_compras(&tx, disp, usuario, &d, Some(&gancho))?;
        let resposta = json!(r);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn compra_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let encomendas = dados["comEncomendas"] == true;
        let d: Id = ler(dados)?;
        let mut ficha = json!(compras::ficha(p.conn, &d.id)?);
        if encomendas && ficha["situacao"] == "lancada" {
            ficha["encomendas"] = Value::Array(compras::encomendas_da_nota(p.conn, &d.id)?);
        }
        Ok(ficha)
    }

    fn compra_atualizar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        if dados.get("respostaFornecedor").is_some() {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase", deny_unknown_fields)]
            struct Resposta {
                id: String,
                resposta_fornecedor: String,
            }
            let d: Resposta = ler(dados)?;
            let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            compras::responder_fornecedor(&tx, p.disp, p.usuario_id, &d.id, &d.resposta_fornecedor)?;
            let ficha = json!(compras::ficha(&tx, &d.id)?);
            tx.commit()?;
            return Ok(ficha);
        }
        let d: compras::CompraEntrada = ler(dados)?;
        let tx = p.conn.transaction()?;
        let ligadas_antes = compras::ligados_no_rascunho(&tx, &d.id)?;
        compras::atualizar(&tx, &d)?;
        compras::limpar_provisorios_removidos(&tx, p.disp, p.usuario_id, &d.id, &ligadas_antes)?;
        tx.commit()?;
        Ok(json!(compras::ficha(p.conn, &d.id)?))
    }

    fn compra_lancar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: compras::CompraEntrada = ler(dados)?;
        // 0915-N / D-09: a compra que muda o preço de venda de uma
        // peça já cadastrada ("os preços seguem o % de lucro") é do
        // gerente, como no cadastro. Confere antes (sem efeito) e
        // decide depois de saber se algum preço mudou: sem a senha,
        // nada é lançado (a transação volta inteira).
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let sem_precos = p.acesso.exigir(&tx, "precos").err();
        let autorizado = p.acesso.gerente_autorizou(&tx, p.gerente)?;
        crate::operacoes::reservar_documento(&tx, p.operacao.as_mut(), &d.id)?;
        // Lançada (ou estornada) por outra operação, mesmo que o resto dela ainda esteja chegando. A que parou no meio é
        // com o gerente; depois que ele a arquiva, a compra pode ser lançada aqui.
        match crate::sync::chegada(&tx, &d.id, "compra_lancar")? {
            crate::sync::Chegada::Nada | crate::sync::Chegada::Arquivada => {}
            crate::sync::Chegada::Entrou | crate::sync::Chegada::Chegando => {
                return Err(Erro::validacao("Esta compra já foi lançada."))
            }
            outra => return Err(compras::lancamento_a_caminho(outra)),
        }
        let ligadas_antes = compras::ligados_no_rascunho(&tx, &d.id)?;
        compras::atualizar_para_lancar(&tx, &d)?;
        compras::limpar_provisorios_removidos(&tx, p.disp, p.usuario_id, &d.id, &ligadas_antes)?;
        let r = compras::lancar_com_parcelas(&tx, p.disp, p.usuario_id, &d.id, &d.vencimentos, autorizado)?;
        if r.precos_atualizados > 0 {
            if let Some(e) = sem_precos {
                return Err(e);
            }
        }
        let resposta = json!({ "resumo": r, "compra": compras::ficha(&tx, &d.id)? });
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar_com_a_reserva(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn compra_estornar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "compra_estornar", &dados)?;
        let d: Estorno = ler(dados)?;
        crate::operacoes::reservar_desfazer(&tx, p.operacao.as_ref(), &d.id)?;
        compras::estornar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = json!(compras::ficha(&tx, &d.id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        crate::dados::operacao_inteira::numerar_com_a_reserva(&tx)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn compra_descartar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let tx = p.conn.transaction()?;
        compras::excluir_rascunho(&tx, p.disp, p.usuario_id, &d.id)?;
        tx.commit()?;
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::usuarios;
    use crate::vendas;

    #[test]
    fn rev4_identificar_a_peca_nao_confirma_o_codigo_de_barras_repetido() {
        for caminho in ["lote", "pendencia", "compra"] {
            let (b, u) = base();
            let c = &b.conn;
            let mut v = verificar_para_compra(c, nfe_xml::EXEMPLO).unwrap();
            let outro = v.nota.itens[0].clone();
            v.nota.itens[1].gtins = outro.gtins.clone();
            v.nota.itens[1].gtin = outro.gtin.clone();
            let id = criar_compra(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, &v).unwrap();
            so_com_o_item(c, &id, 0);
            let p =
                importar::listar_pendencias(c).unwrap().into_iter().find(|p| p.descricao == outro.descricao).unwrap();
            assert_eq!(p.motivo, "gtin_ambiguo");
            let pid = peca(&b, &u, "Peça para associar", "", "", "1");
            let livre = || {
                let n: i64 = c
                    .query_row("SELECT COUNT(*) FROM produto_gtin WHERE produto_id = ?1", [&pid], |l| l.get(0))
                    .unwrap();
                assert_eq!(n, 0, "{caminho}");
            };
            if caminho == "lote" {
                let pedido = lote::PedidoLote {
                    tipo: "escolhas".into(),
                    impressao: triagem::triagem(c, &Default::default()).unwrap().impressao,
                    ligacoes: HashMap::from([(p.id, pid.clone())]),
                    ..Default::default()
                };
                lote::aplicar(c, &b.dispositivo, &u, &pedido).unwrap();
                livre();
            } else if caminho == "pendencia" {
                let d = importar::ResolverPendencia {
                    id: p.id,
                    acao: "ligar".into(),
                    produto_id: pid.clone(),
                    ..Default::default()
                };
                importar::resolver_pendencia(c, &b.dispositivo, &u, &d).unwrap();
                livre();
            } else {
                c.execute("UPDATE compra_item SET acao = 'ligar', produto_id = ?1", [&pid]).unwrap();
            }
            lancar_conferida(&b, &u, &id).unwrap();
            livre();
        }
    }

    #[test]
    fn rev4_servico_nao_vira_peca_nem_certeza_do_assistente() {
        let (b, u) = base();
        let c = &b.conn;
        let nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
        let mut f = produtos::ficha_nova(c).unwrap();
        f.tipo = "servico".into();
        f.nome = "Serviço de teste".into();
        f.preco_aberto = true;
        f.codigo_barras = nota.itens[0].gtin.clone();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        assert_eq!(ficha(c, &id).unwrap().itens[0].acao, "");
        let tri = triagem::triagem(c, &Default::default()).unwrap();
        assert_eq!(tri.contagem.certezas, 0);
        let p = importar::listar_pendencias(c)
            .unwrap()
            .into_iter()
            .find(|p| p.descricao == nota.itens[0].descricao)
            .unwrap();
        let ligar =
            importar::ResolverPendencia { id: p.id, acao: "ligar".into(), produto_id: pid, ..Default::default() };
        assert!(importar::resolver_pendencia(c, &b.dispositivo, &u, &ligar).is_err());
    }

    #[test]
    fn rev4_lancamento_nao_usa_embalagem_diferente_da_conferida_na_tela() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Venda", "6102");
        so_com_o_item(c, &id, 0);
        let it = ficha(c, &id).unwrap().itens.remove(0);
        let mut tela = CompraEntrada {
            id: id.clone(),
            escolhas_conferidas: Some(HashMap::from([(it.id.clone(), (it.acao.clone(), String::new()))])),
            fatores_editados: Some(HashSet::new()),
            itens: vec![ItemEntrada { id: it.id, acao: it.acao, fator: it.fator, ..Default::default() }],
            ..Default::default()
        };
        c.execute("UPDATE compra_item SET fator = 12000", []).unwrap();
        assert!(matches!(atualizar_para_lancar(c, &tela), Err(Erro::Validacao { .. })));
        assert_eq!(ficha(c, &id).unwrap().itens[0].fator, "12");
        tela.itens[0].fator = "12".into();
        atualizar_para_lancar(c, &tela).unwrap();
    }

    #[test]
    fn rev4_lancamento_reconfere_peca_que_mudou_depois_da_importacao() {
        for mudanca in ["tipo = 'servico'", "ativo = 0"] {
            let (b, u) = base();
            let c = &b.conn;
            let nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
            let pid = peca(&b, &u, "Peça de teste", &nota.itens[0].gtin, "", "1");
            let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            so_com_o_item(c, &id, 0);
            assert_eq!(ficha(c, &id).unwrap().itens[0].acao, "ligar");
            c.execute(&format!("UPDATE produto SET {mudanca} WHERE id = ?1"), [&pid]).unwrap();
            liberar_para_teste(c, &b.dispositivo, &id);
            let antes = retrato(c);
            assert!(lancar(c, &b.dispositivo, &u, &id).is_err(), "{mudanca}");
            assert_eq!(retrato(c), antes);
            assert_eq!(ficha(c, &id).unwrap().situacao, "rascunho");
        }
    }

    #[test]
    fn rev4_estorno_tira_tambem_o_lancamento_que_chegou_depois_do_acerto() {
        let (b, u) = base();
        let c = &b.conn;
        let pid = peca(&b, &u, "Peça para estorno", "", "", "1");
        let id = exemplo_com(&b, &u, "Venda", "6102");
        c.execute("UPDATE compra SET situacao = 'lancada'", []).unwrap();
        for caixa in ["a", "b", "c"] {
            estoque::lancar(c, caixa, Some(&u), &pid, 1000, "compra", "teste").unwrap();
            c.execute(
                "UPDATE alteracao SET operacao_id = ?1 WHERE seq = (SELECT MAX(seq) FROM alteracao
                   WHERE tabela = 'estoque_movimento')",
                [caixa],
            )
            .unwrap();
            c.execute(
                "INSERT INTO alteracao (id, tabela, chave, operacao, dispositivo, quando, operacao_id)
                 VALUES (?1, 'compra', json_array(?2), 'gravar', ?1, '', ?1)",
                params![caixa, id],
            )
            .unwrap();
        }
        // O acerto de a+b deixou uma só entrada. A de c ainda não foi acertada.
        estoque::lancar(c, &b.dispositivo, Some(&u), &pid, -1000, "ajuste", "teste").unwrap();
        c.execute(
            "INSERT INTO sync_conflito (tipo, tabela, chave, ficou, perdeu, dispositivo, quando, resolvido_em)
             VALUES ('lancamento','compra',?1,'','a,b','','','feito'), ('lancamento','compra',?1,'','a,b,c','','',NULL)",
            [&id],
        ).unwrap();
        assert_eq!(estoque::entradas_da_compra(c, &id).unwrap().unwrap().len(), 3);
        assert_eq!(estoque::saldo(c, &pid).unwrap(), 2000);
        let aviso = ficha(c, &id).unwrap().aviso_estorno;
        let local = pecas_da_compra(c, &id).unwrap();
        // Outro caixa recebeu a decisão junto com os três lançamentos, sem ver o aviso do par.
        c.execute("DELETE FROM sync_conflito WHERE perdeu = 'a,b'", []).unwrap();
        c.execute(
            "INSERT INTO sync_resolucao (id,tabela,chave,ficou,perdeu,escolha,quando)
             VALUES ('acerto','compra',?1,'aviso:lancamento','a,b','manter','feito')",
            [&id],
        )
        .unwrap();
        let remoto = pecas_da_compra(c, &id).unwrap();
        estornar(c, &b.dispositivo, &u, &id, "Teste").unwrap();
        assert_eq!(local, [(pid.clone(), 2000)]);
        assert_eq!(local, remoto);
        assert_eq!(estoque::saldo(c, &pid).unwrap(), 0);
        assert!(aviso.contains("depois do acerto"));
    }

    #[test]
    fn rev4_frete_pago_em_brindes_nao_some_nem_vai_para_o_ignorado() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Bonificação", "5910");
        let mut itens = itens_banco(c, &id).unwrap();
        itens[0].acao = "ignorar".into();
        itens[1].valor_produtos = 0;
        itens[2].valor_produtos = 0;
        assert_eq!(frete_extra_por_item(&itens, 101), [0, 51, 50]);
    }

    #[test]
    fn rev4_estoque_inteiro_recusa_meia_peca_mas_aceita_meio_metro() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Venda", "6102");
        so_com_o_item(c, &id, 0);
        let pid = peca(&b, &u, "Peça inteira", "", "", "1");
        c.execute("UPDATE compra_item SET quantidade = 1000, fator = 500, acao = 'ligar', produto_id = ?1", [&pid])
            .unwrap();
        liberar_para_teste(c, &b.dispositivo, &id);
        let antes = retrato(c);
        assert!(lancar(c, &b.dispositivo, &u, &id).is_err());
        assert_eq!(retrato(c), antes);
        c.execute("UPDATE produto SET unidade = 'MT' WHERE id = ?1", [&pid]).unwrap();
        lancar(c, &b.dispositivo, &u, &id).unwrap();
        assert_eq!(estoque::saldo(c, &pid).unwrap(), 500);
    }

    #[test]
    fn rev4_estorno_sem_estoque_distingue_quando_nao_ha_contas() {
        for gerar in [false, true] {
            let (b, u) = base();
            let c = &b.conn;
            let id = exemplo_com(&b, &u, "Entrega futura", "5922");
            marcar(c, &id, "ignorar");
            c.execute("UPDATE compra SET gerar_pagar = ?1", [gerar]).unwrap();
            let resumo = lancar_conferida(&b, &u, &id).unwrap();
            assert_eq!(resumo.itens_estoque, 0);
            let contas = if gerar { 2 } else { 0 };
            assert_eq!(resumo.parcelas_pagar, contas);
            assert_eq!(campo_da_ficha(c, &id, "parcelasEstorno"), contas);
            estornar(c, &b.dispositivo, &u, &id, "Teste").unwrap();
            assert_eq!(campo_da_ficha(c, &id, "parcelasEstorno"), contas);
            assert_eq!(ficha(c, &id).unwrap().parcelas_pagar, 0);
        }
    }

    #[test]
    fn rev4_estorno_nao_cancela_contas_se_a_peca_virou_servico() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Venda", "6102");
        so_com_o_item(c, &id, 0);
        lancar_conferida(&b, &u, &id).unwrap();
        let pid = itens_banco(c, &id).unwrap().remove(0).produto_id.unwrap();
        let saldo = estoque::saldo(c, &pid).unwrap();
        estoque::lancar(c, &b.dispositivo, Some(&u), &pid, -saldo, "ajuste", "teste").unwrap();
        c.execute("UPDATE produto SET tipo = 'servico' WHERE id = ?1", [&pid]).unwrap();
        let antes = retrato(c);
        assert!(estornar(c, &b.dispositivo, &u, &id, "Teste").is_err());
        assert_eq!(retrato(c), antes);
        assert_eq!(ficha(c, &id).unwrap().situacao, "lancada");
    }

    #[test]
    fn rev4_embalagem_que_arredonda_para_zero_nao_lanca() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Venda", "6102");
        so_com_o_item(c, &id, 0);
        c.execute("UPDATE compra_item SET quantidade = 10, fator = 10", []).unwrap();
        liberar_para_teste(c, &b.dispositivo, &id);
        let antes = retrato(c);
        assert!(lancar(c, &b.dispositivo, &u, &id).is_err());
        assert_eq!(retrato(c), antes);
    }

    #[test]
    fn rev4_remessa_com_mais_pecas_por_caixa_nao_esta_coberta() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Entrega futura", "5922");
        so_com_o_item(c, &id, 0);
        lancar_conferida(&b, &u, &id).unwrap();
        copiar_compra(c, &id, "envio", "222", "2026-12-30", "Remessa", "5117");
        c.execute("UPDATE compra_item SET fator = fator * 2 WHERE compra_id = 'envio'", []).unwrap();
        assert!(!manda_deixar_de_fora(&aviso_de(c, "envio")));
        c.execute("UPDATE compra_item SET produto_id = NULL WHERE compra_id = 'envio'", []).unwrap();
        assert!(recusa_sem_itens(&b, &u, "envio").contains("ligue ou cadastre"));
    }

    #[test]
    fn rev4_uma_conta_nao_confirma_duas_parcelas_iguais_nem_data_ausente() {
        let (b, u) = base();
        let c = &b.conn;
        let id = exemplo_com(&b, &u, "Entrega futura", "6922");
        marcar(c, &id, "ignorar");
        lancar_conferida(&b, &u, &id).unwrap();
        let fid = cabecalho(c, &id).unwrap().fornecedor_id;
        let mut parcelas = crate::pagar::duplicatas_da_compra(c, &id).unwrap();
        let iguais = |ds: &[nfe_xml::Duplicata]| parcelas_ja_no_pagar(c, "outra", &fid, ds).unwrap();
        assert!(iguais(&parcelas));
        parcelas[1] = parcelas[0].clone();
        assert!(!iguais(&parcelas));
        parcelas[0].vencimento.clear();
        assert!(!iguais(&parcelas[..1]));
    }

    #[test]
    fn rev4_retorno_do_conserto_nao_compra_de_novo_a_peca_da_loja() {
        let (b, u) = base();
        let c = &b.conn;
        for cfop in ["5916", "6916"] {
            let mut v = verificar_para_compra(c, nfe_xml::EXEMPLO).unwrap();
            v.nota.itens[0].cfop = cfop.into();
            let id = criar_compra(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, &v).unwrap();
            let f = ficha(c, &id).unwrap();
            assert!(f.itens[0].conserto && f.itens[0].acao == "ignorar");
            assert!(!f.itens[1].conserto);
            excluir_rascunho(c, &b.dispositivo, &u, &id).unwrap();
        }
    }

    #[test]
    fn mor16_compra_preserva_a_duvida_quando_muda_a_descricao() {
        let itens = [("Filtro", "036000291452"), ("Correia", "0036000291452")].map(|(nome, g)| ItemXml {
            descricao: nome.into(),
            gtin: g.into(),
            ..Default::default()
        });
        assert_eq!(gtins_ambiguos(&itens).len(), 1);
        let mut itens = itens;
        itens[1].gtins.push(nfe_xml::GtinXml {
            codigo: itens[1].gtin.clone(),
            tipo: "comercial".into(),
            origem: "cBarra".into(),
        });
        assert!(gtins_ambiguos(&itens).is_empty());
        itens[1].gtins[0].codigo = itens[0].gtin.clone();
        assert!(!gtins_ambiguos(&itens).is_empty());
    }

    /// R-10: pesos enormes no rateio não estouram e não perdem centavo.
    #[test]
    fn rateio_com_pesos_enormes() {
        let partes = ratear(4000, &[i64::MAX, i64::MAX, 1]);
        assert_eq!(partes.iter().sum::<i64>(), 4000);
        let partes = ratear(numeros::SOMA_MAXIMA, &vec![i64::MAX / 2; 1000]);
        assert_eq!(partes.iter().map(|p| *p as i128).sum::<i128>(), numeros::SOMA_MAXIMA as i128);
    }

    #[test]
    fn so_entra_nota_autorizada_de_compra_para_a_loja() {
        let b = Banco::em_memoria().unwrap();
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        let ex = nfe_xml::EXEMPLO;
        let ler = |x: &str| nfe_xml::ler(x).unwrap();
        assert_eq!(ler(ex).incoerencia, "");
        assert!(conferir_nota(&b.conn, &ler(ex)).is_ok());
        // C-8 da R6: o XML "autorizado com alerta" (cStat 120, NT 2026.002) entra na compra.
        assert!(conferir_nota(&b.conn, &ler(&ex.replace("<cStat>100</cStat>", "<cStat>120</cStat>"))).is_ok());
        let sem_protocolo = ex.replace("<cStat>100</cStat>", "<cStat>110</cStat>");
        assert!(conferir_nota(&b.conn, &ler(&sem_protocolo)).unwrap_err().to_string().contains("autorização"));
        let entrada = ex.replace("<tpNF>1</tpNF>", "<tpNF>0</tpNF>");
        assert!(conferir_nota(&b.conn, &ler(&entrada)).unwrap_err().to_string().contains("entrada"));
        let devolucao = ex.replace("<finNFe>1</finNFe>", "<finNFe>4</finNFe>");
        // XML alterado ou montado: o que não bate é recusado (C-04).
        for (troca, por, motivo) in [
            ("<nNF>12345</nNF>", "<nNF>12346</nNF>", "número"),
            ("<CNPJ>11222333000181</CNPJ>", "<CNPJ>11222333000262</CNPJ>", "CNPJ do fornecedor"),
            (
                "<chNFe>35261011222333000181550010000123451000000014",
                "<chNFe>35261011222333000181550010000123461000000010",
                "outra nota",
            ),
            ("<digVal>", "<digVal>AAAA", "resumo"),
            ("<nProt>135260000000001</nProt>", "", "sem número"),
            ("1000000014\" versao", "1000000015\" versao", "dígito"),
        ] {
            let x = ex.replace(troca, por);
            assert_ne!(x, ex, "{troca}");
            let e = conferir_nota(&b.conn, &ler(&x)).unwrap_err().to_string();
            assert!(e.contains("alterado") && e.contains(motivo), "{motivo}: {e}");
        }
        let inicio = ex.find("<Signature").unwrap();
        let fim = ex.find("</Signature>").unwrap() + "</Signature>".len();
        let sem_assinatura = format!("{}{}", &ex[..inicio], &ex[fim..]);
        assert!(conferir_nota(&b.conn, &ler(&sem_assinatura)).unwrap_err().to_string().contains("assinatura"));
        assert_eq!(nfe_xml::digito_da_chave("3526101122233300018155001000012345100000001"), Some(4));
        assert!(conferir_nota(&b.conn, &ler(&devolucao)).unwrap_err().to_string().contains("devolução"));
        // CNPJ da loja preenchido e diferente do destinatário.
        config::gravar(&b.conn, "loja_cnpj", "12345678000195").unwrap();
        assert!(conferir_nota(&b.conn, &ler(ex)).unwrap_err().to_string().contains("outro CNPJ"));
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        assert!(conferir_nota(&b.conn, &ler(ex)).is_ok());
    }

    /// A-20 (PEND-09): o antigo "limite conhecido" agora é RECUSADO. 10 peças
    /// a R$ 52,00 viram 1000 peças a R$ 1,00, mantendo a chave, o
    /// `DigestValue`, o `digVal` e o protocolo: a coerência entre campos não
    /// vê a troca, mas o resumo do conteúdo assinado vê. Nada é gravado.
    #[test]
    fn a20_xml_adulterado_com_resumos_mantidos_e_recusado_sem_gravar_nada() {
        let (b, u) = base();
        let original = nfe_xml::EXEMPLO;
        let adulterado = original.replace("<qCom>10.0000</qCom>", "<qCom>1000.0000</qCom>").replace(
            "<vUnCom>52.0000000000</vUnCom><vProd>520.00</vProd>",
            "<vUnCom>1.0000000000</vUnCom><vProd>1000.00</vProd>",
        );
        assert_ne!(adulterado, original);
        // A coerência entre campos continua sem ver a troca (por isso não é prova).
        assert_eq!(nfe_xml::ler(&adulterado).unwrap().incoerencia, "");
        let antes = retrato(&b.conn);
        let e = importar_xml(&b.conn, &b.dispositivo, &u, &adulterado).unwrap_err().to_string();
        assert!(e.contains("alterada depois da assinatura"), "{e}");
        assert_eq!(retrato(&b.conn), antes, "nada pode ser gravado");
    }

    /// Contagem de tudo que uma importação ou um lançamento poderia mudar.
    fn retrato(c: &Connection) -> Vec<(String, i64)> {
        let mut v = Vec::new();
        for t in
            ["compra", "compra_item", "pessoa", "produto", "estoque_movimento", "conta_pagar", "auditoria", "alteracao"]
        {
            v.push((t.to_string(), c.query_row(&format!("SELECT count(*) FROM {t}"), [], |l| l.get(0)).unwrap()));
        }
        v.push(("custo".into(), c.query_row("SELECT COALESCE(sum(custo), 0) FROM produto", [], |l| l.get(0)).unwrap()));
        v.push((
            "estoque".into(),
            c.query_row("SELECT COALESCE(sum(quantidade), 0) FROM estoque_movimento", [], |l| l.get(0)).unwrap(),
        ));
        v
    }

    fn fixture(nome: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/pki/xml/{nome}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// A-24: cada nota recusada pelo verificador não grava NADA (nem o
    /// fornecedor, que antes era cadastrado logo no começo da importação).
    #[test]
    fn a24_atomicidade_de_toda_recusa_da_assinatura() {
        let (b, u) = base();
        let recusadas = [
            "ku_ausente.xml",
            "ku_nao_critica.xml",
            "ku_sem_ds.xml",
            "ku_sem_nr.xml",
            "eku_ausente.xml",
            "eku_so_servidor.xml",
            "politica_a4.xml",
            "politica_ausente.xml",
            "politica_ssl.xml",
            "folha_ca.xml",
            "cnpj_outra_raiz.xml",
            "sem_cnpj.xml",
            "vencido_antes_emissao.xml",
            "comeca_depois_emissao.xml",
            "vence_antes_recebimento.xml",
            "rsa1024.xml",
            "homologacao.xml",
            "autoassinado.xml",
            "raiz_falsa_mesmo_nome.xml",
            "ac_sem_keycertsign.xml",
            "ac_vence_no_recebimento.xml",
            "raiz_vence_no_recebimento.xml",
            "certificado_trocado.xml",
            "adulterada_reassinada_propria.xml",
            "cpf_outro.xml",
        ];
        let antes = retrato(&b.conn);
        for nome in recusadas {
            let e = importar_xml(&b.conn, &b.dispositivo, &u, &fixture(nome));
            assert!(e.is_err(), "{nome} deveria ser recusada");
            assert_eq!(retrato(&b.conn), antes, "{nome} gravou algo");
        }
        // Malformados também.
        for x in ["", "<nfeProc/>", "lixo", &nfe_xml::EXEMPLO[..800]] {
            assert!(importar_xml(&b.conn, &b.dispositivo, &u, x).is_err());
            assert_eq!(retrato(&b.conn), antes);
        }
    }

    /// A-26: nota válida vira rascunho verificado, aguardando a autorização.
    #[test]
    fn a26_nota_valida_vira_rascunho_verificado_aguardando_autorizacao() {
        let (b, u) = base();
        let id = importar_xml(&b.conn, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let f = ficha(&b.conn, &id).unwrap();
        assert_eq!(f.verificacao, "verificada");
        assert_eq!(f.autorizacao, "aguardando");
        assert!(!f.pode_lancar);
        assert!(f.assinatura_texto.contains("conferida"), "{}", f.assinatura_texto);
        assert!(f.autorizacao_texto.contains("não comprovada"), "{}", f.autorizacao_texto);
        let prova: String =
            b.conn.query_row("SELECT xml_prova FROM compra WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
        assert!(prova.contains("11222333000181") && prova.contains("AC de TESTE"), "{prova}");
    }

    /// PEND-19: nota de fornecedor com CNPJ alfanumérico entra de ponta a
    /// ponta: verificação, fornecedor cadastrado com letras, conferência e lançamento.
    #[test]
    fn pend19_compra_de_fornecedor_com_cnpj_alfanumerico() {
        let (b, u) = base();
        let c = &b.conn;
        let (g, _) = gerente_e_operador(&b);
        let id = importar_xml(c, &b.dispositivo, &u, &fixture("r13_alfa_venda.xml")).unwrap();
        let f = ficha(c, &id).unwrap();
        assert_eq!(f.verificacao, "verificada");
        assert_eq!(f.chave, "35261012ABC34501DE35550010000123451000000015");
        let doc: String = c
            .query_row(
                "SELECT p.documento FROM compra k JOIN pessoa p ON p.id = k.fornecedor_id WHERE k.id = ?1",
                [&id],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(doc, "12ABC34501DE35");
        assert_eq!(crate::documento::escrever(&doc), "12.ABC.345/01DE-35");
        // A mesma nota de novo é reconhecida pela chave com letras.
        assert!(importar_xml(c, &b.dispositivo, &u, &fixture("r13_alfa_venda.xml")).is_err());
        for it in f.itens {
            c.execute("UPDATE compra_item SET acao = 'nova' WHERE id = ?1", [&it.id]).unwrap();
        }
        registrar_conferencia(c, &b.dispositivo, &g, &conferencia(&id, "autorizada", "135260000000001", &agora_br(c)))
            .unwrap();
        lancar(c, &b.dispositivo, &u, &id).unwrap();
        // Outra raiz no certificado: recusada sem gravar nada.
        let antes = retrato(c);
        assert!(importar_xml(c, &b.dispositivo, &u, &fixture("alfa_cert_outra_raiz.xml")).is_err());
        assert_eq!(retrato(c), antes);
    }

    fn gerente_e_operador(b: &Banco) -> (String, String) {
        let g = usuarios::criar(&b.conn, &b.dispositivo, "Gerente Ana", "Ana-senha-12345", true).unwrap();
        usuarios::definir_gerente(&b.conn, &g.id, true).unwrap();
        let o = usuarios::criar(&b.conn, &b.dispositivo, "Operador Bia", "Bia-senha-1234", true).unwrap();
        (g.id, o.id)
    }

    fn conferencia(id: &str, situacao: &str, protocolo: &str, quando: &str) -> Conferencia {
        Conferencia {
            id: id.into(),
            situacao: situacao.into(),
            protocolo: protocolo.into(),
            conferido_em: quando.into(),
        }
    }

    fn agora_br(c: &Connection) -> String {
        c.query_row("SELECT strftime('%d/%m/%Y %H:%M', 'now', 'localtime')", [], |l| l.get(0)).unwrap()
    }

    /// A-34, A-35: `lancar` é a porta única e respeita a autorização.
    #[test]
    fn a34_a35_lancar_exige_autorizacao_comprovada_e_negada_nunca_libera() {
        let (b, u) = base();
        let c = &b.conn;
        let (g, _) = gerente_e_operador(&b);
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        for it in ficha(c, &id).unwrap().itens {
            c.execute("UPDATE compra_item SET acao = 'nova' WHERE id = ?1", [&it.id]).unwrap();
        }
        let antes = retrato(c);
        let e = lancar(c, &b.dispositivo, &u, &id).unwrap_err().to_string();
        assert!(e.contains("autorização desta nota pela SEFAZ ainda não foi comprovada"), "{e}");
        assert_eq!(retrato(c), antes, "lançamento recusado não muda estoque, custo nem financeiro");
        // Rejeitada no portal: negada para sempre.
        registrar_conferencia(c, &b.dispositivo, &g, &conferencia(&id, "cancelada", "", &agora_br(c))).unwrap();
        assert_eq!(ficha(c, &id).unwrap().autorizacao, "negada");
        let e = lancar(c, &b.dispositivo, &u, &id).unwrap_err().to_string();
        assert!(e.contains("não pode entrar no estoque"), "{e}");
        let e = registrar_conferencia(
            c,
            &b.dispositivo,
            &g,
            &conferencia(&id, "autorizada", "135260000000001", &agora_br(c)),
        )
        .unwrap_err()
        .to_string();
        assert!(e.contains("não pode ser liberada"), "{e}");
        assert!(lancar(c, &b.dispositivo, &u, &id).is_err());
    }

    /// A-36, A-44, A-45, A-46: a conferência humana do gerente (D7).
    #[test]
    fn a36_a46_conferencia_do_gerente() {
        let (b, u) = base();
        let c = &b.conn;
        let (g, o) = gerente_e_operador(&b);
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let agora = agora_br(c);
        let erro =
            |quem: &str, x: Conferencia| registrar_conferencia(c, &b.dispositivo, quem, &x).unwrap_err().to_string();
        // Operador não registra (A-44).
        assert!(erro(&o, conferencia(&id, "autorizada", "135260000000001", &agora)).contains("Só o gerente"));
        // Protocolo ausente, diferente do XML (A-44).
        assert!(erro(&g, conferencia(&id, "autorizada", "", &agora)).contains("protocolo"));
        assert!(erro(&g, conferencia(&id, "autorizada", "135260000000002", &agora)).contains("não é o desta nota"));
        // Data e hora: ausente, inválida, no futuro (A-44).
        assert!(erro(&g, conferencia(&id, "autorizada", "135260000000001", "")).contains("data e a hora"));
        assert!(
            erro(&g, conferencia(&id, "autorizada", "135260000000001", "31/02/2026 10:00")).contains("data e a hora")
        );
        assert!(erro(&g, conferencia(&id, "autorizada", "135260000000001", "01/01/2099 10:00")).contains("futuro"));
        // Situação desconhecida.
        assert!(erro(&g, conferencia(&id, "talvez", "135260000000001", &agora)).contains("portal mostrou"));
        // Nada disso mudou a compra.
        assert_eq!(ficha(c, &id).unwrap().autorizacao, "aguardando");
        // Certo: libera, com rótulo e auditoria (A-36, A-46).
        registrar_conferencia(c, &b.dispositivo, &g, &conferencia(&id, "autorizada", "1352 6000 0000 001", &agora))
            .unwrap();
        let f = ficha(c, &id).unwrap();
        assert_eq!(f.autorizacao, "confirmada_gerente");
        assert!(f.pode_lancar);
        assert!(f.autorizacao_texto.contains("Conferência humana do gerente Gerente Ana"), "{}", f.autorizacao_texto);
        assert!(f.autorizacao_texto.contains("não é prova automática da SEFAZ"));
        let trilha: String = c
            .query_row(
                "SELECT detalhes FROM auditoria WHERE acao = 'compra.autorizacao' AND entidade_id = ?1",
                [&id],
                |l| l.get(0),
            )
            .unwrap();
        assert!(
            trilha.contains("Conferência humana")
                && trilha.contains("135260000000001")
                && trilha.contains("Gerente Ana"),
            "{trilha}"
        );
        assert!(trilha.contains("35261011222333000181550010000123451000000014"), "{trilha}");
        let dados: String =
            c.query_row("SELECT autorizacao_dados FROM compra WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
        assert!(
            dados.contains(&g) && dados.contains("conferencia_humana") && dados.contains("registrado_em"),
            "{dados}"
        );
        // Já registrada: não registra de novo.
        assert!(erro(&g, conferencia(&id, "cancelada", "", &agora)).contains("já está registrada"));
        // E agora lança (os itens ainda precisam de decisão, como antes).
        for it in &f.itens {
            c.execute("UPDATE compra_item SET acao = 'nova' WHERE id = ?1", [&it.id]).unwrap();
        }
        lancar(c, &b.dispositivo, &u, &id).unwrap();
    }

    /// D5: compras de antes desta versão não são bloqueadas.
    #[test]
    fn d5_compra_anterior_nao_e_bloqueada() {
        let (b, u) = base();
        let c = &b.conn;
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        c.execute(
            "UPDATE compra SET xml_verificacao = 'nao_verificada', autorizacao = 'anterior' WHERE id = ?1",
            [&id],
        )
        .unwrap();
        let f = ficha(c, &id).unwrap();
        assert!(f.pode_lancar);
        assert!(f.assinatura_texto.contains("antes da verificação"), "{}", f.assinatura_texto);
    }

    /// T111 (divergência Início ↔ Compras): a listagem devolve `autorizacao` e
    /// `podeLancar` reais e filtra `aguardando_autorizacao` pela mesma regra do aviso.
    #[test]
    fn t111_lista_e_filtro_aguardando_autorizacao_coincidem_com_aviso() {
        let (b, u) = base();
        let c = &b.conn;
        let g = usuarios::criar(c, &b.dispositivo, "Gerente Ana", "Gerente-123", true).unwrap().id;
        usuarios::definir_gerente(c, &g, true).unwrap();
        let id1 = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        // Resolve todos os itens da nota 1 (pendentes == 0), mantendo autorizacao = 'aguardando':
        // a lista NÃO pode marcar podeLancar = true.
        c.execute("UPDATE compra_item SET acao = 'nova' WHERE compra_id = ?1", [&id1]).unwrap();
        let todas = listar(c, "", 300).unwrap();
        assert_eq!(todas.len(), 1);
        assert_eq!(todas[0].pendentes, 0);
        assert_eq!(todas[0].autorizacao, "aguardando");
        assert!(!todas[0].pode_lancar, "sem conferência, não pode aparecer pronta para lançar");
        assert_eq!(contar_aguardando_autorizacao(c).unwrap(), 1);
        let ct1 = contagem(c).unwrap();
        assert_eq!((ct1.aguardando_autorizacao, ct1.negadas), (1, 0));
        assert_eq!(unica_aguardando_autorizacao(c).unwrap().as_deref(), Some(id1.as_str()));
        let filtradas = listar_filtrada(c, "", "aguardando_autorizacao", 300).unwrap();
        assert_eq!(filtradas.len(), 1);
        assert_eq!(filtradas[0].id, id1);

        // Segunda nota em rascunho aguardando conferência: `unica_aguardando_autorizacao` vira None.
        let id2 = "cp-t111-segunda".to_string();
        c.execute(
            "INSERT INTO compra (id, fornecedor_id, chave, numero, serie, emissao, natureza, total_produtos, frete,
                                 seguro, desconto, outras, ipi, icms_st, total, destinatario, xml, criado_em,
                                 criado_por, dispositivo, xml_verificacao, xml_prova, autorizacao, situacao)
             SELECT ?1, fornecedor_id, '35261011222333000181550010000123461000000022', '12346', serie, emissao,
                    natureza, total_produtos, frete, seguro, desconto, outras, ipi, icms_st, total, destinatario,
                    xml, criado_em, criado_por, dispositivo, xml_verificacao, xml_prova, 'aguardando', 'rascunho'
               FROM compra WHERE id = ?2",
            params![&id2, &id1],
        )
        .unwrap();
        assert_eq!(contar_aguardando_autorizacao(c).unwrap(), 2);
        assert_eq!(unica_aguardando_autorizacao(c).unwrap(), None);
        assert_eq!(listar_filtrada(c, "", "aguardando_autorizacao", 300).unwrap().len(), 2);

        assert_eq!(listar_filtrada(c, "", "aguardando_autorizacao", 1).unwrap().len(), 1);
        assert_eq!(consultar_lista(c, "", "aguardando_autorizacao", -1).unwrap().len(), 2);
        assert!(consultar_lista(c, "", "negada", -1).unwrap().is_empty());

        // Confirma nota 1 pelo gerente: sai de aguardando_autorizacao e vira pode_lancar = true.
        let agora: String =
            c.query_row("SELECT strftime('%d/%m/%Y %H:%M', 'now', 'localtime')", [], |l| l.get(0)).unwrap();
        registrar_conferencia(
            c,
            &b.dispositivo,
            &g,
            &Conferencia {
                id: id1.clone(),
                situacao: "autorizada".into(),
                protocolo: "135260000000001".into(),
                conferido_em: agora.clone(),
            },
        )
        .unwrap();
        assert_eq!(contar_aguardando_autorizacao(c).unwrap(), 1);
        assert_eq!(unica_aguardando_autorizacao(c).unwrap().as_deref(), Some(id2.as_str()));
        let apos = listar(c, "", 300).unwrap();
        let n1 = apos.iter().find(|x| x.id == id1).unwrap();
        assert_eq!(n1.autorizacao, "confirmada_gerente");
        assert!(n1.pode_lancar);

        // Confere nota 2 como cancelada: sai de aguardando_autorizacao, vai para `negada` e segue bloqueada.
        registrar_conferencia(
            c,
            &b.dispositivo,
            &g,
            &Conferencia {
                id: id2.clone(),
                situacao: "cancelada".into(),
                protocolo: String::new(),
                conferido_em: agora,
            },
        )
        .unwrap();
        assert_eq!(contar_aguardando_autorizacao(c).unwrap(), 0);
        let ct_fim = contagem(c).unwrap();
        assert_eq!((ct_fim.aguardando_autorizacao, ct_fim.negadas), (0, 1));
        assert!(listar_filtrada(c, "", "aguardando_autorizacao", 300).unwrap().is_empty());
        let negadas = listar_filtrada(c, "", "negada", 300).unwrap();
        assert_eq!(negadas.len(), 1);
        assert_eq!(negadas[0].id, id2);
        assert_eq!(negadas[0].autorizacao, "negada");
        assert!(!negadas[0].pode_lancar);

        // Filtro desconhecido é recusado com erro de validação.
        assert!(listar_filtrada(c, "", "inexistente", 300).is_err());
    }

    #[test]
    fn rateio_sem_perder_centavos() {
        assert_eq!(ratear(100, &[1, 1, 1]), vec![34, 33, 33]);
        assert_eq!(ratear(4000, &[52000, 16000, 36000]).iter().sum::<i64>(), 4000);
        assert_eq!(ratear(1000, &[52000, 16000, 36000]), vec![500, 154, 346]);
        assert_eq!(ratear(10, &[0, 0]), vec![5, 5]);
        assert!(ratear(10, &[]).is_empty());
    }

    #[test]
    fn custo_por_peca() {
        assert_eq!(custo_unitario(54050, 10_000), 5405);
        assert_eq!(custo_unitario(1000, 3000), 333);
        assert_eq!(custo_unitario(1000, 0), 0);
    }

    fn base() -> (Banco, String) {
        let b = Banco::em_memoria().unwrap();
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        let u = usuarios::criar(&b.conn, &b.dispositivo, "Maria", "1234", true).unwrap();
        (b, u.id)
    }

    #[test]
    fn encomendas_da_nota_so_mostra_as_que_voltam_a_esperar() {
        let (b, _) = base();
        b.conn
            .execute(
                "INSERT INTO encomenda(id, numero, cliente_nome, descricao, quantidade, situacao, compra_id,
                                   avisado_em, criado_em, atualizado_em, dispositivo)
             VALUES ('a', 12, 'Ana', 'Filtro', 1000, 'chegou', 'n', NULL, '1', '1', 'd'),
                    ('b', 14, 'Bia', 'Óleo', 1000, 'chegou', 'n', '2', '1', '2', 'd'),
                    ('c', 15, 'Caio', 'Kit', 1000, 'entregue', 'n', NULL, '1', '1', 'd'),
                    ('d', 16, 'Davi', 'Pino', 1000, 'chegou', 'outra', NULL, '1', '1', 'd')",
                [],
            )
            .unwrap();
        let itens = encomendas_da_nota(&b.conn, "n").unwrap();
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0], serde_json::json!({"numero":12,"cliente":"Ana","peca":"Filtro","semAviso":true}));
        assert_eq!(itens[1]["semAviso"], false);
    }

    fn fornecedores_pec03(c: &Connection, d: &str) -> String {
        let doc = documento::limpar(&nfe_xml::ler(nfe_xml::EXEMPLO).unwrap().emitente.documento);
        for (id, ativo) in [("inativa", false), ("escolhida", true)] {
            c.execute(
                "INSERT INTO pessoa(id, codigo, fornecedor, tipo, nome, documento, ativo, criado_em, atualizado_em, dispositivo)
                 VALUES (?1, ?1, 1, 'J', ?1, ?2, ?3, ?4, ?4, ?5)",
                params![id, doc, ativo, tempo::agora(), d],
            )
            .unwrap();
        }
        doc
    }

    fn conferir_gtin_repetido_em_duas_notas(caminho: &str) {
        use serde_json::{json, Value};
        fn comando(s: &mut crate::Servico, nome: &str, dados: Value) -> Value {
            let resposta =
                crate::apoio_chave::chamar(crate::api::NAO_REPETIR, nome, &dados.to_string(), |d| s.chamar(nome, d));
            let r: Value = serde_json::from_str(&resposta).unwrap();
            assert_eq!(r["ok"], true, "{nome}: {r}");
            r["dados"].clone()
        }

        let xml = nfe_xml::EXEMPLO;
        let gtin = "7891234567895";
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
        let caminho_gtin = pasta.join("pki/xml/r13_gtin.xml");
        let outra = std::fs::read_to_string(&caminho_gtin).unwrap();
        let ancoras = crate::nfe_assinatura::Ancoras::padrao();
        let a = nfe_xml::ler_verificada(xml, ancoras).unwrap().nota;
        let b = nfe_xml::ler_verificada(&outra, ancoras).unwrap().nota;
        assert_ne!(a.chave, b.chave);
        assert_ne!(a.itens[0].codigo, b.itens[0].codigo);
        assert_ne!(a.itens[0].descricao, b.itens[0].descricao);
        assert_eq!(a.itens[0].gtin, gtin);
        assert_eq!(b.itens[0].gtin, gtin);
        let pacote = analisar_lote("11444777000161", [xml, outra.as_str()].into_iter());
        assert!(pacote.gtins.contains(&format!("t:{gtin}")));
        assert!(pacote.gtins.contains(&format!("g:{}", crate::gtin::chave(gtin))));
        assert!(pacote.codigos.is_empty());
        let mut s = crate::Servico::em_memoria().unwrap();
        comando(
            &mut s,
            "configurar_inicio",
            json!({
                "loja":"Loja", "caixa":"Caixa 1", "nome":"Ana", "senha":"12345678", "senha2":"12345678"
            }),
        );
        config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11444777000161").unwrap();
        let r = comando(
            &mut s,
            "compra_importar",
            json!({
                "caminhos":[pasta.join("pki/xml/r13_venda.xml"), &caminho_gtin]
            }),
        );
        assert_eq!(r["erros"], json!([]), "{r}");
        assert_eq!(r["conflitos"], json!([]), "{r}");
        assert_eq!(r["compras"].as_array().unwrap().len(), 2, "{r}");
        assert_eq!(r["pendenciasIdentificacao"], 2, "{r}");
        let b = s.banco_para_teste();
        let c = &b.conn;
        let (id, u): (String, String) = c
            .query_row("SELECT id, criado_por FROM compra WHERE numero='12345'", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        let pendentes = crate::importar::listar_pendencias(c).unwrap();
        assert_eq!(pendentes.len(), 2);
        for nota in [&a, &nfe_xml::ler_verificada(&outra, ancoras).unwrap().nota] {
            let desta: Vec<_> = pendentes.iter().filter(|p| p.chave_nfe == nota.chave).collect();
            assert_eq!(desta.len(), 1);
            assert_eq!(desta[0].motivo, "gtin_ambiguo");
            assert_eq!(desta[0].gtin_comercial, gtin);
        }
        let p = pendentes.into_iter().find(|p| p.chave_nfe == a.chave).unwrap();
        assert_eq!(p.motivo, "gtin_ambiguo");
        let livre = || {
            let n: i64 = c
                .query_row(
                    "SELECT (SELECT count(*) FROM produto WHERE codigo_barras=?1)
                      + (SELECT count(*) FROM produto_gtin WHERE gtin=?1)",
                    [gtin],
                    |l| l.get(0),
                )
                .unwrap();
            assert_eq!(n, 0);
        };
        livre();
        if caminho == "compras" {
            let item = &itens_banco(c, &id).unwrap()[0];
            assert!(item.acao.is_empty() && item.produto_id.is_none());
            atualizar(
                c,
                &CompraEntrada {
                    id: id.clone(),
                    observacoes: "Conferir a embalagem".into(),
                    itens: vec![ItemEntrada {
                        id: item.id.clone(),
                        acao: "nova".into(),
                        fator: "1".into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            )
            .unwrap();
            liberar_para_teste(c, &b.dispositivo, &id);
            assert_eq!(lancar(c, &b.dispositivo, &u, &id).unwrap().itens_estoque, 3);
            livre();
            let ficha = ficha(c, &id).unwrap();
            assert_eq!(ficha.observacoes, "Conferir a embalagem");
            assert_eq!(ficha.itens[0].gtin, gtin);
            assert!(ficha.itens[0].peca.is_some());
            assert_eq!(crate::importar::contar_pendencias(c), 1);
            return;
        }
        let pid = if caminho == "individual" {
            let vista = lote::abrir_uma(c, &p.id).unwrap().unwrap();
            assert!(vista.proposta.codigo_barras.is_empty());
            let d = crate::importar::ResolverPendencia {
                id: p.id,
                acao: "nova".into(),
                impressao: vista.impressao,
                ..Default::default()
            };
            lote::resolver_uma(c, &b.dispositivo, &u, &d).unwrap().produto_id
        } else {
            let pedido = lote::PedidoLote {
                tipo: "escolhas".into(),
                novas: vec![p.id],
                impressao: triagem::triagem(c, &Default::default()).unwrap().impressao,
                ..Default::default()
            };
            lote::aplicar(c, &b.dispositivo, &u, &pedido).unwrap().pecas_criadas.pop().unwrap()
        };
        livre();
        liberar_para_teste(c, &b.dispositivo, &id);
        assert_eq!(itens_banco(c, &id).unwrap()[0].produto_id.as_ref(), Some(&pid));
        assert_eq!(lancar(c, &b.dispositivo, &u, &id).unwrap().itens_estoque, 3);
        livre();
    }

    fn conferir_rascunho_apos_mudanca(mudanca: &str) {
        let (b, u) = base();
        let c = &b.conn;
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        liberar_para_teste(c, &b.dispositivo, &id);
        c.execute("UPDATE compra_item SET acao='nova', codigo_fornecedor='' WHERE compra_id=?1", [&id]).unwrap();
        c.execute("UPDATE compra SET gerar_pagar=1 WHERE id=?1", [&id]).unwrap();
        let nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
        let fornecedor = cabecalho(c, &id).unwrap().fornecedor_id;
        let emitente = documento::limpar(&nota.emitente.documento);
        let loja = documento::limpar(&nota.destinatario);
        match mudanca {
            "fornecedor" => {
                c.execute("UPDATE pessoa SET documento=?1 WHERE id=?2", params![loja, fornecedor]).unwrap();
            }
            "terceiro" | "sem_documento" => {
                let novo = if mudanca == "terceiro" { "12ABC34501DE35" } else { "" };
                c.execute("UPDATE pessoa SET documento=?1 WHERE id=?2", params![novo, fornecedor]).unwrap();
            }
            "inativo" => {
                c.execute("UPDATE pessoa SET ativo=0 WHERE id=?1", [&fornecedor]).unwrap();
            }
            "emitente" => config::gravar(c, "loja_cnpj", &emitente).unwrap(),
            "outra" => config::gravar(c, "loja_cnpj", "12ABC34501DE35").unwrap(),
            "vazia" => config::gravar(c, "loja_cnpj", "").unwrap(),
            _ => unreachable!(),
        }
        let antes = retrato(c);
        let erro = lancar(c, &b.dispositivo, &u, &id).unwrap_err().to_string();
        if matches!(mudanca, "terceiro" | "sem_documento" | "inativo") {
            assert!(erro.contains("fornecedor") && erro.contains("nota"), "{erro}");
        } else {
            assert!(erro.contains("loja"), "{erro}");
        }
        assert_eq!(retrato(c), antes);
        assert_eq!(cabecalho(c, &id).unwrap().situacao, "rascunho");
        config::gravar(c, "loja_cnpj", &loja).unwrap();
        c.execute("UPDATE pessoa SET documento=?1, ativo=1 WHERE id=?2", params![emitente, fornecedor]).unwrap();
        let r = lancar(c, &b.dispositivo, &u, &id).unwrap();
        assert_eq!(r.itens_estoque, 3);
        assert_eq!(r.parcelas_pagar, 2);
    }

    #[test]
    fn r13_rascunho_sem_codigo_reconfere_ficha_do_fornecedor() {
        conferir_rascunho_apos_mudanca("fornecedor");
    }

    #[test]
    fn r13_rascunho_nao_lanca_para_terceiro_apos_editar_ficha() {
        conferir_rascunho_apos_mudanca("terceiro");
    }

    #[test]
    fn r13_rascunho_nao_lanca_apos_retirar_documento_da_ficha() {
        conferir_rascunho_apos_mudanca("sem_documento");
    }

    #[test]
    fn r13_rascunho_nao_lanca_apos_desativar_ficha() {
        conferir_rascunho_apos_mudanca("inativo");
    }

    #[test]
    fn r13_rascunho_sem_codigo_reconfere_o_emitente() {
        conferir_rascunho_apos_mudanca("emitente");
    }

    #[test]
    fn r13_rascunho_sem_codigo_reconfere_o_destinatario() {
        conferir_rascunho_apos_mudanca("outra");
    }

    #[test]
    fn r13_rascunho_sem_codigo_exige_documento() {
        conferir_rascunho_apos_mudanca("vazia");
    }

    #[test]
    fn r13_gtin_repetido_lote() {
        conferir_gtin_repetido_em_duas_notas("lote");
    }

    #[test]
    fn r13_gtin_repetido_individual() {
        conferir_gtin_repetido_em_duas_notas("individual");
    }

    #[test]
    fn r13_gtin_repetido_compras() {
        conferir_gtin_repetido_em_duas_notas("compras");
    }

    #[test]
    fn r13_emitente_igual_a_loja_nao_e_fornecedor_mesmo_quando_destinatario_bate() {
        let (b, _) = base();
        let mut nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
        nota.destinatario = nota.emitente.documento.clone();
        config::gravar(&b.conn, "loja_cnpj", &nota.destinatario).unwrap();
        let erro = conferir_nota(&b.conn, &nota).expect_err("operação interna");
        assert!(erro.to_string().contains("própria loja"));
        assert_ne!(erro.nome_do_campo(), Some(CAMPO_OUTRO_CNPJ));
    }

    #[test]
    fn r13_cabecalho_sem_rateio_nao_cobra_conserto() {
        let mut nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
        for it in &mut nota.itens {
            it.frete = 0;
            it.desconto = 0;
        }
        nota.desconto = 333;
        nota.frete = 1001;
        for cfop in ["5915", "6915"] {
            nota.itens[2].cfop = cfop.to_string();
            let r = ratear_do_cabecalho(&nota, nota.itens.clone()).unwrap();
            assert_eq!((r[2].frete, r[2].desconto), (0, 0));
            assert_eq!(r[0].frete + r[1].frete, 1001);
            assert_eq!(r[0].desconto + r[1].desconto, 333);
        }
    }

    #[test]
    fn r13_codigo_de_operacao_ilegivel_em_uma_ou_todas_as_linhas() {
        let (b, _) = base();
        for cfop in ["", "A1A1", "0000", "610", "61020"] {
            for n in [1, 3] {
                let novo = format!("<CFOP>{cfop}</CFOP>");
                let xml = nfe_xml::EXEMPLO.replacen("<CFOP>6102</CFOP>", &novo, n);
                let nota = nfe_xml::ler(&xml).unwrap();
                assert_eq!(nota.itens.iter().filter(|it| it.cfop == cfop).count(), n);
                assert!(conferir_nota(&b.conn, &nota).is_err(), "{n} linhas com '{cfop}'");
                assert!(analisar_lote(&nota.destinatario, [xml.as_str()].into_iter()).emitentes.is_empty());
            }
        }
    }

    #[test]
    fn r13_venda_sem_cfop_ou_so_com_remessa_nao_abre_compra() {
        let (b, _) = base();
        for cfop in ["", "5901", "6901"] {
            let campo = if cfop.is_empty() { String::new() } else { format!("<CFOP>{cfop}</CFOP>") };
            let xml = nfe_xml::EXEMPLO.replace("<CFOP>6102</CFOP>", &campo);
            let nota = nfe_xml::ler(&xml).unwrap();
            assert!(nota.itens.iter().all(|i| i.cfop == cfop));
            assert!(conferir_nota(&b.conn, &nota).is_err(), "CFOP '{cfop}'");
            assert!(analisar_lote(&nota.destinatario, [xml.as_str()].into_iter()).emitentes.is_empty());
        }
    }

    /// O brinde e a entrega do que já foi faturado são mercadoria que chega: a nota serve para Compras, com o aviso de conferir.
    #[test]
    fn r13_remessa_de_brinde_ou_de_entrega_futura_serve_para_compra_com_aviso() {
        let (b, _) = base();
        for (natureza, cfop) in
            [("REMESSA EM BONIFICACAO", "6910"), ("Remessa de brinde", "5910"), ("Remessa - entrega futura", "6117")]
        {
            // O XML de exemplo é assinado: muda-se a nota já lida.
            let mut nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
            nota.natureza = natureza.into();
            nota.itens.iter_mut().for_each(|i| i.cfop = cfop.into());
            conferir_nota(&b.conn, &nota).unwrap();
            let aviso = aviso_operacao(&nota.natureza, nota.itens.iter().map(|i| i.cfop.as_str()));
            assert!(aviso.contains(natureza) && aviso.contains(cfop), "{aviso}");
            // A mesma natureza sem esse código continua fora: não dá para saber se a mercadoria fica.
            nota.itens.iter_mut().for_each(|i| i.cfop = "5949".into());
            assert!(conferir_nota(&b.conn, &nota).is_err());
        }
    }

    /// Um brinde no meio não libera a remessa: a nota só serve se nenhum item tiver de voltar ao fornecedor.
    #[test]
    fn r13_um_brinde_nao_libera_a_demonstracao_nem_as_outras_saidas() {
        let (b, _) = base();
        let conferir = |natureza: &str, cfops: [&str; 3]| {
            // O XML de exemplo é assinado: muda-se a nota já lida.
            let mut nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
            nota.natureza = natureza.into();
            nota.itens.iter_mut().zip(cfops).for_each(|(i, cfop)| i.cfop = cfop.into());
            conferir_nota(&b.conn, &nota).map_err(|e| e.to_string())
        };
        for cfops in [
            ["5910", "5912", "5912"],
            ["6912", "6912", "6910"],
            ["5910", "5949", "5102"],
            ["6910", "6910", "6949"],
            ["5117", "5117", "5912"],
            ["5910", "5901", "5910"],
            ["5910", "5917", "5910"],
            // A amostra sozinha não é compra: só cabe junto do que chega para ficar.
            ["5911", "5911", "5911"],
            ["5910", "5911", "5912"],
        ] {
            for natureza in ["Remessa", "REMESSA EM BONIFICACAO", "Remessa de brinde e demonstração"] {
                let erro = conferir(natureza, cfops).expect_err(&format!("{natureza} {cfops:?}"));
                assert!(erro.contains("A nota indica remessa ou movimentação sem compra."), "{erro}");
            }
        }
        for cfops in [
            ["5910", "5910", "5910"],
            ["6910", "6102", "6403"],
            ["5117", "5910", "5405"],
            ["6117", "6117", "6922"],
            ["5910", "5916", "5916"],
            ["5910", "5102", "5915"],
            // A amostra grátis também fica na loja (revisão de 30/12/2026).
            ["5910", "5911", "5910"],
            ["6911", "6910", "6911"],
        ] {
            conferir("Remessa", cfops).unwrap_or_else(|e| panic!("{cfops:?}: {e}"));
        }
    }

    #[test]
    fn r13_entrada_ou_tipo_desconhecido_nao_entram_na_compra_nem_na_escolha_de_ficha() {
        let (b, _) = base();
        let loja = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap().destinatario;
        for tipo in ["0", "", "2"] {
            let xml = nfe_xml::EXEMPLO.replace("<tpNF>1</tpNF>", &format!("<tpNF>{tipo}</tpNF>"));
            let nota = nfe_xml::ler(&xml).unwrap();
            assert_eq!(nota.tipo, tipo);
            assert!(conferir_nota(&b.conn, &nota).is_err(), "tipo {tipo}");
            assert!(analisar_lote(&loja, [xml.as_str()].into_iter()).emitentes.is_empty());
        }
    }

    #[test]
    fn r13_documento_invalido_ou_retirado_entre_conferencia_e_compra() {
        let (b, u) = base();
        let xml = nfe_xml::EXEMPLO;
        let nota = nfe_xml::ler(xml).unwrap();
        config::gravar(&b.conn, "loja_cnpj", &nota.destinatario).unwrap();
        let v = verificar_para_compra(&b.conn, xml).unwrap();
        for doc in ["", "123", "00000000000000"] {
            config::gravar(&b.conn, "loja_cnpj", doc).unwrap();
            let e = criar_compra(&b.conn, &b.dispositivo, &u, xml, &v).expect_err("exigir CNPJ válido");
            assert_eq!(e.nome_do_campo(), Some(crate::requisitos::CAMPO_CNPJ_DA_LOJA));
            assert!(analisar_lote(doc, [xml].into_iter()).emitentes.is_empty());
            assert!(verificar_para_compra(&b.conn, xml).is_err());
        }
    }

    #[test]
    fn r13_mudar_a_loja_depois_da_previa_nao_cadastra_fornecedor() {
        let (b, u) = base();
        let xml = nfe_xml::EXEMPLO;
        let nota = nfe_xml::ler(xml).unwrap();
        config::gravar(&b.conn, "loja_cnpj", &nota.destinatario).unwrap();
        let v = verificar_para_compra(&b.conn, xml).unwrap();
        config::gravar(&b.conn, "loja_cnpj", &nota.emitente.documento).unwrap();
        let erro = criar_compra(&b.conn, &b.dispositivo, &u, xml, &v).expect_err("reconferir");
        assert!(erro.to_string().contains("própria loja"));
        for tabela in ["pessoa", "produto", "compra"] {
            let sql = format!("SELECT COUNT(*) FROM {tabela}");
            assert_eq!(b.conn.query_row(&sql, [], |r| r.get::<_, i64>(0)).unwrap(), 0, "{tabela}");
        }
    }

    #[test]
    fn r13_lote_desconsidera_sem_destinatario_antes_da_escolha_de_fornecedor() {
        let xml = include_str!("../../tests/pki/xml/com12_sem_destinatario.xml");
        let nota = nfe_xml::ler(xml).unwrap();
        assert!(nota.destinatario.is_empty());
        assert!(nota.incoerencia.is_empty() && nota.autorizada);
        let lote = analisar_lote("11444777000161", [xml].into_iter());
        assert!(lote.emitentes.is_empty() && lote.gtins.is_empty() && lote.codigos.is_empty());
    }

    #[test]
    fn pec03_compra_com_duas_fichas_exige_escolha_mesmo_com_uma_inativa() {
        let (b, u) = base();
        fornecedores_pec03(&b.conn, &b.dispositivo);
        let erro = importar_xml(&b.conn, &b.dispositivo, &u, nfe_xml::EXEMPLO).expect_err("exige ficha ativa");
        assert_eq!(erro.nome_do_campo(), Some("fornecedorEscolhido"));
        assert_eq!(b.conn.query_row("SELECT COUNT(*) FROM compra", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    #[test]
    fn pec03_previa_da_pasta_mostra_as_duas_fichas_antes_de_gravar() {
        let (b, u) = base();
        let doc = fornecedores_pec03(&b.conn, &b.dispositivo);
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        let pasta = std::env::temp_dir().join(format!("rustinho-pec03-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("nota.xml"), nfe_xml::EXEMPLO).unwrap();
        let e = crate::importar::Entrada {
            arquivos: vec![pasta.display().to_string()],
            ..crate::importar::Entrada::todas()
        };
        let p = serde_json::to_value(crate::importar::previa_com_compras(&b.conn, &e, None).unwrap()).unwrap();
        let pendente = &p["fornecedoresConferir"][0];
        assert_eq!(pendente["documento"], doc);
        assert_eq!(pendente["fichas"].as_array().unwrap().len(), 2);
        assert!(pendente["fichas"].as_array().unwrap().iter().any(|f| f["id"] == "inativa" && f["ativo"] == false));
        assert!(crate::importar::importar_com_compras(&b.conn, &b.dispositivo, &u, &e, None).is_err());
        assert_eq!(b.conn.query_row("SELECT COUNT(*) FROM produto", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    }

    /// A11 da revisão da T108: a prévia e a importação de cadastros com as notas de compra dão o MESMO resumo (as
    /// categorias `compra.*` incluídas), com a opção marcada e desmarcada.
    #[test]
    fn t108_previa_igual_ao_resultado_com_as_compras() {
        for compras in [true, false] {
            let (b, u) = base();
            config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
            let pasta = std::env::temp_dir().join(format!("rustinho-t108-resumo-{}", tempo::novo_id()));
            std::fs::create_dir_all(&pasta).unwrap();
            std::fs::write(pasta.join("nota.xml"), nfe_xml::EXEMPLO).unwrap();
            let e = crate::importar::Entrada {
                arquivos: vec![pasta.display().to_string()],
                fornecedores: true,
                pecas_fornecedor: true,
                compras,
                ..Default::default()
            };
            let classificar = classificar_para_compras;
            let criar = |c: &Connection, xml: &str, v: &nfe_xml::NotaVerificada| -> Resultado<()> {
                criar_compra(c, &b.dispositivo, &u, xml, v).map(|_| ())
            };
            let gancho = crate::importar::GanchoCompras { classificar: &classificar, criar: &criar };
            let previa = crate::importar::previa_com_compras(&b.conn, &e, Some(&gancho)).unwrap();
            let feito = crate::importar::importar_com_compras(&b.conn, &b.dispositivo, &u, &e, Some(&gancho)).unwrap();
            assert_eq!(previa.resumo, feito.resumo, "compras = {compras}");
            let codigo = if compras { "compra.nova" } else { "compra.nao_importada" };
            assert!(previa.resumo.categorias.iter().any(|c| c.codigo == codigo && c.quantidade == 1), "{compras}");
            let n: i64 = b.conn.query_row("SELECT COUNT(*) FROM compra", [], |l| l.get(0)).unwrap();
            assert_eq!(n, i64::from(compras), "compras = {compras}");
            std::fs::remove_dir_all(pasta).ok();
        }
    }

    /// COM-12. A NF-e de teste tem protocolo e assinatura fictícios. Foi criada com
    /// gerar_acervo.nota(F1, ..., None, ..., 512, 2), sem destinatário.
    #[test]
    fn com12_lote_sem_destinatario_nao_cria_compra_mesmo_com_opcao_de_cadastros() {
        for incluir in [false, true] {
            let (b, u) = base();
            config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
            let mut e = crate::importar::Entrada {
                arquivos: vec![format!("{}/tests/pki/xml/com12_sem_destinatario.xml", env!("CARGO_MANIFEST_DIR"))],
                compras: true,
                fornecedores: true,
                pecas_fornecedor: true,
                incluir_outro_destinatario: incluir,
                ..Default::default()
            };
            let criar = |c: &Connection, xml: &str, v: &nfe_xml::NotaVerificada| -> Resultado<()> {
                criar_compra(c, &b.dispositivo, &u, xml, v).map(|_| ())
            };
            let gancho = crate::importar::GanchoCompras { classificar: &classificar_para_compras, criar: &criar };
            let previa = crate::importar::previa_com_compras(&b.conn, &e, Some(&gancho)).unwrap();
            assert_eq!(previa.notas_outro_destinatario, 1);
            e.carimbo = previa.carimbo;
            let feito = crate::importar::importar_com_compras(&b.conn, &b.dispositivo, &u, &e, Some(&gancho)).unwrap();
            let n: i64 = b.conn.query_row("SELECT COUNT(*) FROM compra", [], |l| l.get(0)).unwrap();
            assert_eq!((previa.compras_novas, feito.compras, n), (0, 0, 0));
            assert_eq!(previa.compras_nao_serve, 1);
            assert_eq!(previa.resumo, feito.resumo);
        }
    }

    #[test]
    fn com12_incluir_sem_destinatario_nao_substitui_custo_da_ficha() {
        let (b, u) = base();
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        crate::faixas::comecar_loja(&b.conn).unwrap();
        let mut e = crate::importar::Entrada {
            arquivos: vec![format!("{}/tests/pki/xml/com12_sem_destinatario.xml", env!("CARGO_MANIFEST_DIR"))],
            fornecedores: true,
            pecas_fornecedor: true,
            incluir_outro_destinatario: true,
            ..Default::default()
        };
        e.carimbo = crate::importar::previa_com(&b.conn, &e).unwrap().carimbo;
        let feito = crate::importar::importar(&b.conn, &b.dispositivo, &u, &e).unwrap();
        assert_eq!(feito.pecas, 1);
        let pid: String =
            b.conn.query_row("SELECT id FROM produto WHERE nome='PECA DE TESTE'", [], |l| l.get(0)).unwrap();
        let custo =
            || b.conn.query_row("SELECT custo FROM produto WHERE id=?1", [&pid], |l| l.get::<_, i64>(0)).unwrap();
        assert_eq!(custo(), 100);
        b.conn.execute("UPDATE produto SET custo=237 WHERE id=?1", [&pid]).unwrap();
        assert!(crate::importar::importar(&b.conn, &b.dispositivo, &u, &e).is_err());
        e.carimbo = crate::importar::previa_com(&b.conn, &e).unwrap().carimbo;
        let refeito = crate::importar::importar(&b.conn, &b.dispositivo, &u, &e).unwrap();
        assert_eq!(refeito.pecas, 0);
        assert_eq!(custo(), 237);
    }

    /// N2 da 2ª conferência da T108: "prévia = resultado" também com a nota que já está em Compras (`compra.ja`) e
    /// com a que não serve para Compras (`compra.nao_serve`, a nota para outro CNPJ).
    #[test]
    fn t108_previa_igual_ao_resultado_com_ja_e_nao_serve() {
        for caso in ["ja", "nao_serve"] {
            let (b, u) = base();
            let cnpj = if caso == "ja" { "11444777000161" } else { "12345678000195" };
            config::gravar(&b.conn, "loja_cnpj", cnpj).unwrap();
            if caso == "ja" {
                importar_xml(&b.conn, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            }
            let pasta = std::env::temp_dir().join(format!("rustinho-t108-{caso}-{}", tempo::novo_id()));
            std::fs::create_dir_all(&pasta).unwrap();
            std::fs::write(pasta.join("nota.xml"), nfe_xml::EXEMPLO).unwrap();
            let e = crate::importar::Entrada {
                arquivos: vec![pasta.display().to_string()],
                fornecedores: true,
                pecas_fornecedor: true,
                compras: true,
                ..Default::default()
            };
            let classificar = classificar_para_compras;
            let criar = |c: &Connection, xml: &str, v: &nfe_xml::NotaVerificada| -> Resultado<()> {
                criar_compra(c, &b.dispositivo, &u, xml, v).map(|_| ())
            };
            let gancho = crate::importar::GanchoCompras { classificar: &classificar, criar: &criar };
            let previa = crate::importar::previa_com_compras(&b.conn, &e, Some(&gancho)).unwrap();
            let feito = crate::importar::importar_com_compras(&b.conn, &b.dispositivo, &u, &e, Some(&gancho)).unwrap();
            assert_eq!(previa.resumo, feito.resumo, "{caso}");
            let codigo = format!("compra.{caso}");
            assert!(previa.resumo.categorias.iter().any(|c| c.codigo == codigo && c.quantidade == 1), "{caso}");
            assert_eq!(feito.compras, 0, "{caso}");
            std::fs::remove_dir_all(pasta).ok();
        }
    }

    /// A9 da revisão da T108 (N2 da 2ª conferência): a nota em que as contas do rateio não fecham não serve para
    /// Compras (em vez de derrubar a importação de cadastros inteira na hora de criar a compra).
    #[test]
    fn t108_nota_que_nao_fecha_a_conta_nao_serve_para_compras() {
        let (b, _u) = base();
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        let mut nota = nfe_xml::ler(nfe_xml::EXEMPLO).unwrap();
        assert!(matches!(
            classificar_para_compras(&b.conn, nfe_xml::EXEMPLO, &nota).unwrap(),
            crate::importar::ParaCompras::Nova(_)
        ));
        nota.frete = 100;
        for it in nota.itens.iter_mut() {
            it.frete = numeros::SOMA_MAXIMA;
        }
        assert!(ratear_do_cabecalho(&nota, nota.itens.clone()).is_err(), "o caso precisa estourar a conta");
        assert!(matches!(
            classificar_para_compras(&b.conn, nfe_xml::EXEMPLO, &nota).unwrap(),
            crate::importar::ParaCompras::NaoServe
        ));
    }

    /// A9 da revisão da T108 (N2 da 2ª conferência): se a compra de uma nota não puder ser criada, nada é gravado e
    /// o aviso diz de qual arquivo.
    #[test]
    fn t108_erro_da_compra_diz_o_arquivo_e_nada_fica() {
        let (b, u) = base();
        config::gravar(&b.conn, "loja_cnpj", "11444777000161").unwrap();
        let pasta = std::env::temp_dir().join(format!("rustinho-t108-erro-{}", tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("nota-ruim.xml"), nfe_xml::EXEMPLO).unwrap();
        let e = crate::importar::Entrada {
            arquivos: vec![pasta.display().to_string()],
            fornecedores: true,
            pecas_fornecedor: true,
            compras: true,
            ..Default::default()
        };
        let classificar = classificar_para_compras;
        let criar = |_: &Connection, _: &str, _: &nfe_xml::NotaVerificada| -> Resultado<()> {
            Err(Erro::validacao("a conta não fecha"))
        };
        let gancho = crate::importar::GanchoCompras { classificar: &classificar, criar: &criar };
        b.conn.execute_batch("SAVEPOINT t108").unwrap();
        let erro = crate::importar::importar_com_compras(&b.conn, &b.dispositivo, &u, &e, Some(&gancho)).unwrap_err();
        b.conn.execute_batch("ROLLBACK TO t108; RELEASE t108").unwrap();
        assert!(erro.to_string().starts_with("nota-ruim.xml: "), "{erro}");
        let pecas: i64 = b.conn.query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
        assert_eq!(pecas, 0, "a transação de quem chama volta inteira");
        std::fs::remove_dir_all(pasta).ok();
    }

    fn peca(b: &Banco, u: &str, nome: &str, barras: &str, original: &str, custo: &str) -> String {
        let mut f = produtos::ficha_nova(&b.conn).unwrap();
        f.nome = nome.into();
        f.codigo_barras = barras.into();
        f.codigo_original = original.into();
        f.custo = custo.into();
        produtos::salvar(&b.conn, &b.dispositivo, u, &f).unwrap()
    }

    /// R5 (D-AUD-4, decisão do proprietário de 25/11/2026): a compra com custo zero (bonificação) não troca o custo
    /// da peça, nem o preço, nem o % de lucro, com ou sem "atualizar os preços"; o registro diz que foi bonificação.
    /// Antes o custo ia a zero (e o lucro no DRE ficava maior do que é).
    #[test]
    fn r5_bonificacao_com_custo_zero_nao_troca_o_custo() {
        let (b, u) = base();
        let c = &b.conn;
        let pid = peca(&b, &u, "Palheta", "", "", "50");
        let tabelas = config::tabelas_preco(c).unwrap();
        let ler = || -> (i64, Vec<(i64, Option<i64>)>) {
            let custo = c.query_row("SELECT custo FROM produto WHERE id = ?1", [&pid], |l| l.get(0)).unwrap();
            let precos = c
                .prepare("SELECT preco, lucro FROM produto_preco WHERE produto_id = ?1 ORDER BY tabela")
                .unwrap()
                .query_map([&pid], |l| Ok((l.get(0)?, l.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            (custo, precos)
        };
        let antes = ler();
        assert_eq!(antes.0, 5_000);
        for atualizar_precos in [false, true] {
            let (detalhes, mudou_preco) =
                atualizar_custo(c, &b.dispositivo, &u, &pid, 0, atualizar_precos, true, &tabelas).unwrap();
            assert!(!mudou_preco);
            assert_eq!(detalhes, ["Bonificação (custo zero): o custo da peça continua R$ 50,00"]);
            assert_eq!(ler(), antes, "atualizar os preços: {atualizar_precos}");
        }
        // Um custo de verdade continua trocando o custo.
        atualizar_custo(c, &b.dispositivo, &u, &pid, 6_000, false, false, &tabelas).unwrap();
        assert_eq!(ler().0, 6_000);
    }

    /// D-15: o % de lucro refeito quando a compra muda o custo e o preço
    /// fica é a mesma conta do cadastro, também abaixo do custo.
    #[test]
    fn d15_lucro_abaixo_do_custo() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Peça de teste".into();
        f.custo = "5,00".into();
        f.precos[0].preco = "8,00".into();
        f.precos[0].lucro = String::new();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        for (custo, esperado) in [(1000, -2000), (1100, -2727), (300, 16667), (800, 0), (1, 7_990_000)] {
            atualizar_custo(c, &b.dispositivo, &u, &pid, custo, false, false, &tabelas).unwrap();
            let lucro: i64 = c
                .query_row("SELECT lucro FROM produto_preco WHERE produto_id = ?1 AND tabela = 1", [&pid], |l| l.get(0))
                .unwrap();
            assert_eq!(Some(lucro), numeros::lucro_por_preco(custo, 800), "custo {custo}");
            assert_eq!(lucro, esperado, "custo {custo}");
        }
    }

    /// 0.9.20 (peças e preços): a compra que atualiza os preços usa o lucro gravado, também na peça de preço mudado à
    /// mão (custo de 10 para 12, a Revenda de 15 vai a 18). Sem atualizar, o preço fica e o lucro passa a ser o do
    /// custo novo. A tabela sem preço continua sem, e o lucro escrito nela não se perde. A proteção nunca muda.
    #[test]
    fn a_compra_usa_o_lucro_gravado_e_conserva_a_protecao() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Peça de teste".into();
        f.custo = "10,00".into();
        f.precos[0].lucro = "50".into();
        f.precos[0].preco = "15,00".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        c.execute("UPDATE produto_preco SET lucro = 2000 WHERE produto_id = ?1 AND tabela = 3", [&pid]).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let ler = || -> Vec<(Option<i64>, Option<i64>, bool)> {
            precos::gravados(c, &pid).unwrap().iter().map(|l| (l.preco, l.lucro, l.protegido)).collect()
        };
        let vazia = (None, None, true);
        assert_eq!(ler(), [(Some(1500), Some(5000), true), vazia, (None, Some(2000), true), vazia, vazia]);
        // Sem atualizar os preços.
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 1200, false, false, &tabelas).unwrap();
        assert_eq!((d.len(), mudou), (1, false), "{d:?}");
        assert_eq!(ler(), [(Some(1500), Some(2500), true), vazia, (None, Some(2000), true), vazia, vazia]);
        // O custo baixou e a pessoa não pediu para baixar o preço: fica, com o lucro do custo novo.
        atualizar_custo(c, &b.dispositivo, &u, &pid, 1000, true, false, &tabelas).unwrap();
        assert_eq!(ler()[0], (Some(1500), Some(5000), true));
        // Atualizando.
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 1200, true, false, &tabelas).unwrap();
        assert!(mudou && d.contains(&"Preço Revenda: 15,00 → 18,00".to_string()), "{d:?}");
        assert_eq!(ler(), [(Some(1800), Some(5000), true), vazia, (Some(1440), Some(2000), true), vazia, vazia]);
        // A bonificação não mexe em nada.
        let antes = ler();
        atualizar_custo(c, &b.dispositivo, &u, &pid, 0, true, true, &tabelas).unwrap();
        assert_eq!(ler(), antes);
    }

    /// 0.9.20: comprar de novo pelo mesmo custo não muda em centavos um preço escrito à mão (o lucro gravado tem duas
    /// casas: 33,33% de 1.000,00 daria 1.333,30). A tela da compra diz o mesmo.
    #[test]
    fn a_compra_pelo_mesmo_custo_nao_arredonda_o_preco() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Motor".into();
        f.custo = "1.000,00".into();
        f.precos[0].preco = "1.333,33".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let l = peca_ligada(c, &pid, 100_000, true, false).unwrap().unwrap();
        assert_eq!((l.preco_atual.as_str(), l.preco_novo.as_str()), ("1.333,33", "1.333,33"));
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 100_000, true, false, &tabelas).unwrap();
        assert_eq!((d, mudou), (Vec::new(), false));
        assert_eq!(precos::gravados(c, &pid).unwrap()[0].preco, Some(133_333));
    }

    /// 0.9.20 (ressalva da revisão dos preços): o lucro escrito numa tabela sem preço, numa peça ainda sem custo, vira
    /// preço na primeira compra que atualiza os preços, também quando o custo já tinha entrado, igual, numa compra que
    /// não atualizou. O preço que já existe não é refeito em centavos. Sem atualizar os preços, nada muda.
    #[test]
    fn o_lucro_sem_preco_vira_preco_na_compra_pelo_mesmo_custo() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Correia".into();
        f.precos[0].preco = "1.333,33".into();
        f.precos[1].lucro = "60".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let ler = || -> Vec<(Option<i64>, Option<i64>)> {
            precos::gravados(c, &pid).unwrap().iter().take(3).map(|l| (l.preco, l.lucro)).collect()
        };
        for _ in 0..2 {
            atualizar_custo(c, &b.dispositivo, &u, &pid, 100_000, false, false, &tabelas).unwrap();
            assert_eq!(ler(), [(Some(133_333), Some(3333)), (None, Some(6000)), (None, None)]);
        }
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 100_000, true, false, &tabelas).unwrap();
        assert_eq!(ler(), [(Some(133_333), Some(3333)), (Some(160_000), Some(6000)), (None, None)]);
        assert_eq!((d, mudou), (vec!["Preço Tabela 2: — → 1.600,00".to_string()], true));
        // A Revenda sem preço (preço na hora da venda): a tela da compra diz o preço que vai entrar.
        c.execute("UPDATE produto_preco SET preco = NULL, lucro = 5000 WHERE produto_id = ?1 AND tabela = 1", [&pid])
            .unwrap();
        let l = peca_ligada(c, &pid, 100_000, true, false).unwrap().unwrap();
        assert_eq!((l.preco_atual.as_str(), l.preco_novo.as_str()), ("", "1.500,00"));
        let l = peca_ligada(c, &pid, 100_000, false, false).unwrap().unwrap();
        assert_eq!(l.preco_novo.as_str(), "");
    }

    /// O custo baixou e a peça tem lucro, mas ainda não tem preço: a compra oferece o preço dele, e a peça só o ganha se a
    /// pessoa escolher. A peça com preço e sem lucro não tem o que oferecer além do próprio preço.
    #[test]
    fn o_custo_baixou_e_a_peca_so_tem_o_lucro() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Correia".into();
        f.custo = "100,00".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        c.execute("UPDATE produto_preco SET preco = NULL, lucro = 5000 WHERE produto_id = ?1 AND tabela = 1", [&pid])
            .unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let ver = |baixar| {
            let l = peca_ligada(c, &pid, 8_000, true, baixar).unwrap().unwrap();
            assert!(l.custo_baixou);
            (l.preco_atual, l.preco_novo, l.preco_se_baixar)
        };
        let escrito = |a: &str, n: &str, s: &str| (a.to_string(), n.to_string(), s.to_string());
        assert_eq!(ver(false), escrito("", "", "120,00"));
        assert_eq!(ver(true), escrito("", "120,00", "120,00"));
        // A peça sem preço pede o valor na hora da venda (o cadastro exige a marca).
        c.execute("UPDATE produto SET preco_aberto = 1 WHERE id = ?1", [&pid]).unwrap();
        let na_venda = || {
            let item = vendas::ItemEntrada { produto_id: pid.clone(), quantidade: "1".into(), ..Default::default() };
            let e = vendas::VendaEntrada { itens: vec![item], tabela: 1, ..Default::default() };
            let i = vendas::calcular(c, &e).unwrap().itens.remove(0);
            (i.preco, i.erro)
        };
        let frase = "Preço na hora da venda: sim → não".to_string();
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 9_000, true, false, &tabelas).unwrap();
        assert_eq!((mudou, precos::gravados(c, &pid).unwrap()[0].preco), (false, None), "ninguém escolheu");
        assert!(!d.contains(&frase) && na_venda().1.contains("Digite o preço"), "sem escolha, a venda pede o valor");
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 8_000, true, true, &tabelas).unwrap();
        assert_eq!((mudou, precos::gravados(c, &pid).unwrap()[0].preco), (true, Some(12_000)));
        assert!(d.contains(&frase), "a troca fica no histórico: {d:?}");
        assert_eq!(na_venda(), ("120,00".to_string(), String::new()), "a venda usa o preço escolhido");
        // Com o preço já gravado, "Preço digitado na hora da venda" é escolha da pessoa, e baixar o preço não a desfaz.
        c.execute("UPDATE produto SET preco_aberto = 1 WHERE id = ?1", [&pid]).unwrap();
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 7_500, true, true, &tabelas).unwrap();
        assert_eq!((mudou, precos::gravados(c, &pid).unwrap()[0].preco), (true, Some(11_250)));
        assert!(!d.contains(&frase) && na_venda().1.contains("Digite o preço"), "a marca da pessoa continua");
        // O custo subiu: ninguém perguntou nada, e a marca também não muda em silêncio.
        c.execute("UPDATE produto_preco SET preco = NULL WHERE produto_id = ?1 AND tabela = 1", [&pid]).unwrap();
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 7_600, true, false, &tabelas).unwrap();
        assert_eq!((mudou, precos::gravados(c, &pid).unwrap()[0].preco), (true, Some(11_400)));
        assert!(!d.contains(&frase) && na_venda().1.contains("Digite o preço"), "sem pergunta, a marca fica");
        // Só o preço, sem lucro: o "se baixar" é o próprio preço, e nunca um valor vazio ou inventado.
        c.execute("UPDATE produto_preco SET preco = 15000, lucro = NULL WHERE produto_id = ?1 AND tabela = 1", [&pid])
            .unwrap();
        let l = peca_ligada(c, &pid, 7_000, true, true).unwrap().unwrap();
        assert_eq!((l.preco_atual, l.preco_novo, l.preco_se_baixar), escrito("150,00", "150,00", "150,00"));
    }

    /// O preço zero de um cadastro antigo é o mesmo que não ter preço: a compra faz o que a tela dela disse, a venda
    /// passa a usar o preço escolhido, e quem escolhe continuar sem preço não perde o lucro da peça.
    #[test]
    fn o_preco_zero_conta_como_sem_preco() {
        let (b, u) = base();
        let c = &b.conn;
        let tabelas = config::tabelas_preco(c).unwrap();
        // (o custo da nota, a pessoa escolheu "passa a ser")
        for (custo, baixar) in [(8_000, true), (8_000, false), (10_000, false), (12_000, false)] {
            let mut resultados = Vec::new();
            for preco in [Some(0), None] {
                let mut f = produtos::ficha_nova(c).unwrap();
                f.nome = "Correia".into();
                f.custo = "100,00".into();
                let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
                c.execute(
                    "UPDATE produto_preco SET preco = ?2, lucro = 5000 WHERE produto_id = ?1 AND tabela = 1",
                    params![pid, preco],
                )
                .unwrap();
                c.execute("UPDATE produto SET preco_aberto = 1 WHERE id = ?1", [&pid]).unwrap();
                let tela = peca_ligada(c, &pid, custo, true, baixar).unwrap().unwrap().preco_novo;
                let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, custo, true, baixar, &tabelas).unwrap();
                let l = precos::gravados(c, &pid).unwrap()[0];
                let gravado = l.preco.filter(|p| *p > 0);
                let caso = format!("custo {custo}, escolheu {baixar}, preço {preco:?}: {d:?}");
                assert_eq!(gravado.map(numeros::escrever_dinheiro).unwrap_or_default(), tela, "a tela disse; {caso}");
                assert_eq!((mudou, l.lucro), (gravado.is_some(), Some(5000)), "{caso}");
                let marca: bool =
                    c.query_row("SELECT preco_aberto FROM produto WHERE id = ?1", [&pid], |l| l.get(0)).unwrap();
                let item = vendas::ItemEntrada { produto_id: pid, quantidade: "1".into(), ..Default::default() };
                let e = vendas::VendaEntrada { itens: vec![item], tabela: 1, ..Default::default() };
                let i = vendas::calcular(c, &e).unwrap().itens.remove(0);
                assert_eq!((marca, i.erro.is_empty()), (!baixar, baixar), "a venda; {caso}");
                resultados.push((gravado, marca, i.preco, i.erro, d));
            }
            assert_eq!(resultados[0], resultados[1], "zero e vazio, com custo {custo}");
        }
    }

    /// A marca "Preço digitado na hora da venda" só sai se a peça ganhou o preço da venda. A que só tem lucro noutra
    /// tabela continua pedindo o valor.
    #[test]
    fn a_marca_so_sai_quando_a_peca_ganha_o_preco_de_revenda() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Correia".into();
        f.custo = "100,00".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        c.execute("UPDATE produto_preco SET preco = NULL, lucro = NULL WHERE produto_id = ?1", [&pid]).unwrap();
        c.execute("INSERT INTO produto_preco (produto_id, tabela, lucro) VALUES (?1, 2, 5000)", [&pid]).unwrap();
        c.execute("UPDATE produto SET preco_aberto = 1 WHERE id = ?1", [&pid]).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 8_000, true, true, &tabelas).unwrap();
        let precos: Vec<Option<i64>> = precos::gravados(c, &pid).unwrap().iter().take(2).map(|l| l.preco).collect();
        assert_eq!((mudou, precos), (true, vec![None, Some(12_000)]));
        let marca: bool = c.query_row("SELECT preco_aberto FROM produto WHERE id = ?1", [&pid], |l| l.get(0)).unwrap();
        assert!(marca && !d.iter().any(|x| x.starts_with("Preço na hora da venda")), "a marca saiu: {d:?}");
    }

    /// 0.9.20: o lucro negativo de um preço muito abaixo do custo daria zero com o custo novo. Preço zero nunca é
    /// gravado: o preço fica como está, com o lucro do custo novo, e a tela da compra diz o mesmo.
    #[test]
    fn a_compra_nunca_grava_preco_zero() {
        let (b, u) = base();
        let c = &b.conn;
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Brinde".into();
        f.custo = "100,00".into();
        f.precos[0].preco = "0,10".into();
        let pid = produtos::salvar(c, &b.dispositivo, &u, &f).unwrap();
        let tabelas = config::tabelas_preco(c).unwrap();
        let l = peca_ligada(c, &pid, 100, true, true).unwrap().unwrap();
        assert_eq!((l.preco_novo.as_str(), l.preco_se_baixar.as_str()), ("0,10", "0,10"));
        let (d, mudou) = atualizar_custo(c, &b.dispositivo, &u, &pid, 100, true, true, &tabelas).unwrap();
        assert_eq!((d.len(), mudou), (1, false), "só o custo mudou: {d:?}");
        let l = precos::gravados(c, &pid).unwrap()[0];
        assert_eq!((l.preco, l.lucro), (Some(10), Some(-9_000)));
    }

    /// O-4 (R-12 da 0.9.14): descartar um rascunho de compra guarda a
    /// auditoria dele (e mais uma linha dizendo que foi descartado), e o
    /// descartado não conta como compra lançada.
    #[test]
    fn o4_descartar_rascunho_preserva_a_auditoria() {
        let (b, u) = base();
        let c = &b.conn;
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let contar = |sql: &str| -> i64 { c.query_row(sql, [&id], |l| l.get(0)).unwrap() };
        let antes = contar("SELECT COUNT(*) FROM auditoria WHERE entidade = 'compra' AND entidade_id = ?1");
        assert!(antes >= 1, "a importação deixou auditoria");
        excluir_rascunho(c, &b.dispositivo, &u, &id).unwrap();
        assert_eq!(
            contar("SELECT COUNT(*) FROM auditoria WHERE entidade = 'compra' AND entidade_id = ?1 AND acao = 'compra.importar'"),
            1,
            "a auditoria da importação continua"
        );
        assert_eq!(
            contar("SELECT COUNT(*) FROM auditoria WHERE entidade = 'compra' AND entidade_id = ?1 AND acao = 'compra.descartar'"),
            1,
            "o descarte fica registrado"
        );
        assert_eq!(contar("SELECT COUNT(*) FROM compra WHERE id = ?1"), 0, "o rascunho saiu");
        assert!(listar(c, "", 50).unwrap().is_empty(), "não aparece como compra");
        let lancadas: i64 =
            c.query_row("SELECT COUNT(*) FROM compra WHERE situacao <> 'rascunho'", [], |l| l.get(0)).unwrap();
        assert_eq!(lancadas, 0, "nada virou compra lançada");
        assert_eq!(c.query_row("SELECT COUNT(*) FROM estoque_movimento", [], |l| l.get::<_, i64>(0)).unwrap(), 0);
        assert_eq!(c.query_row("SELECT COUNT(*) FROM conta_pagar", [], |l| l.get::<_, i64>(0)).unwrap(), 0);
    }

    /// O campo da quantidade em branco não vira 1: a nota continua com as peças que cada caixa tem.
    #[test]
    fn quantidade_em_branco_nao_vira_uma_peca() {
        let (b, u) = base();
        let c = &b.conn;
        let pastilha = peca(&b, &u, "Pastilha dianteira Cobreq", "", "N-1100", "38,00");
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let item = ficha(c, &id).unwrap().itens[1].id.clone();
        let gravar = |fator: &str| {
            let ligar = ItemEntrada {
                id: item.clone(),
                acao: "ligar".into(),
                produto_id: pastilha.clone(),
                fator: fator.into(),
                baixar_preco: false,
            };
            atualizar(c, &CompraEntrada { id: id.clone(), itens: vec![ligar], ..Default::default() })
        };
        gravar("12").unwrap();
        let antes = ficha(c, &id).unwrap();
        assert_eq!((antes.itens[1].fator.as_str(), antes.itens[1].quantidade_pecas.as_str()), ("12", "48"));
        for vazio in ["", "  ", "10%", "R$ 10", "R$", "%"] {
            let e = gravar(vazio).expect_err(vazio);
            assert!(e.to_string().contains("Quantas peças vêm em cada unidade da nota?"), "{vazio:?}: {e}");
            let f = ficha(c, &id).unwrap();
            assert_eq!(f.itens[1].quantidade_pecas, "48", "{vazio:?}");
            assert_eq!(f.itens[1].custo_unitario, antes.itens[1].custo_unitario, "{vazio:?}");
        }
        gravar("1").unwrap();
        assert_eq!(ficha(c, &id).unwrap().itens[1].quantidade_pecas, "4");
    }

    #[test]
    fn com08_descartar_nota_nao_deixa_motivo_de_codigo_repetido() {
        let (b, u) = base();
        let c = &b.conn;
        let mut v = nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        v.nota.itens = vec![ItemXml {
            cfop: "6102".into(),
            codigo: "AMOSTRA-1".into(),
            descricao: "Peça teste".into(),
            unidade: "UN".into(),
            quantidade: 1000,
            valor_produtos: 1200,
            ..Default::default()
        }];
        let criar = |v: &nfe_xml::NotaVerificada| {
            criar_compra_com_opcoes(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, v, false, &AmbiguidadesLote::default())
                .unwrap()
                .id
        };
        let motivo = || {
            c.query_row(
                "SELECT motivo FROM xml_pendencia_identificacao WHERE descricao='Peça teste' AND situacao='pendente'",
                [],
                |r| r.get::<_, String>(0),
            )
            .unwrap()
        };
        v.nota.emissao = "2026-03-01".into();
        criar(&v);
        assert_eq!(motivo(), "sem_vinculo");
        v.nota.chave = "dezembro".into();
        v.nota.emissao = "2026-12-01".into();
        v.nota.itens.push(ItemXml { descricao: "Outra peça".into(), ..v.nota.itens[0].clone() });
        let outra = criar(&v);
        assert_eq!(motivo(), "codigo_repetido");
        let mut nova = v.clone();
        nova.nota.chave = "janeiro".into();
        nova.nota.emissao = "2027-01-01".into();
        nova.nota.itens = vec![v.nota.itens[0].clone()];
        let janeiro = criar(&nova);
        assert_eq!(motivo(), "sem_vinculo", "a nota mais nova não repete o código");
        excluir_rascunho(c, &b.dispositivo, &u, &janeiro).unwrap();
        assert_eq!(motivo(), "codigo_repetido");
        excluir_rascunho(c, &b.dispositivo, &u, &outra).unwrap();
        assert_eq!(motivo(), "sem_vinculo");
    }

    #[test]
    fn com08_pendencia_volta_ao_rascunho_mais_recente_que_sobrou() {
        let (b, u) = base();
        let c = &b.conn;
        let ver = nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        let criar = |mes: i64| {
            let mut v = ver.clone();
            v.nota.chave = format!("teste-{mes}");
            v.nota.emissao = format!("2026-{mes:02}-01");
            v.nota.numero = mes.to_string();
            v.nota.itens = vec![ItemXml {
                cfop: "6102".into(),
                codigo: "X1".into(),
                descricao: "Amostra teste".into(),
                unidade: "UN".into(),
                quantidade: mes * 1000,
                valor_produtos: mes * mes * 100,
                frete: mes * 10,
                ncm: format!("{mes:08}"),
                ..Default::default()
            }];
            criar_compra_com_opcoes(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, &v, false, &AmbiguidadesLote::default())
                .unwrap()
                .id
        };
        let conferir = |mes: i64| {
            let origem:String=c.query_row("SELECT chave_nfe||'/'||numero_nfe||'/'||emissao_nfe||'/'||quantidade||'/'||valor_unitario||'/'||ncm
                FROM xml_pendencia_identificacao WHERE situacao='pendente' AND codigo_fornecedor='X1'",[],|r|r.get(0)).unwrap();
            assert_eq!(
                origem,
                format!("teste-{mes}/{mes}/2026-{mes:02}-01/{}/{}/{mes:08}", mes * 1000, mes * 100 + 10)
            );
        };
        criar(1);
        criar(3);
        let dezembro = criar(12);
        conferir(12);
        excluir_rascunho(c, &b.dispositivo, &u, &dezembro).unwrap();
        conferir(3);
        criar(7);
        conferir(7);
        pendencias::fechar_pendencia_item_ignorado(
            c,
            &c.query_row("SELECT fornecedor_id FROM compra WHERE chave='teste-7'", [], |r| r.get::<_, String>(0))
                .unwrap(),
            "teste-7",
            "X1",
            "Amostra teste",
        )
        .unwrap();
        conferir(3);
    }

    #[test]
    fn com08_ignorar_na_compra_antiga_conserva_pendencia_de_cadastros() {
        let (b, u) = base();
        let c = &b.conn;
        let mut v = nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        v.nota.chave = "teste-marco".into();
        v.nota.emissao = "2026-03-01".into();
        v.nota.itens = vec![ItemXml {
            cfop: "6102".into(),
            codigo: "X1".into(),
            descricao: "Amostra teste".into(),
            unidade: "UN".into(),
            quantidade: 1000,
            valor_produtos: 100,
            ..Default::default()
        }];
        let id =
            criar_compra_com_opcoes(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, &v, false, &AmbiguidadesLote::default())
                .unwrap()
                .id;
        let (fid, doc): (String, String) = c
            .query_row(
                "SELECT fornecedor_id, fornecedor_documento FROM xml_pendencia_identificacao WHERE chave_nfe=?1",
                [&v.nota.chave],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        let pendencia = pendencias::registrar_pendencia_xml(
            c,
            Some(&fid),
            &doc,
            "Teste",
            "teste-dezembro",
            "12",
            "2026-12-01",
            &v.nota.itens[0],
            300,
            "codigo_fraco_sem_gtin",
            &[],
        )
        .unwrap();
        c.execute("UPDATE compra_item SET acao='ignorar' WHERE compra_id=?1", [&id]).unwrap();
        pendencias::fechar_pendencia_item_ignorado(c, &fid, &v.nota.chave, "X1", "Amostra teste").unwrap();
        let atual: Option<(String, i64)> = c
            .query_row(
                "SELECT chave_nfe,valor_unitario FROM xml_pendencia_identificacao WHERE id=?1 AND situacao='pendente'",
                [&pendencia],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap();
        assert_eq!(atual, Some(("teste-dezembro".into(), 300)));
    }

    #[test]
    fn com08_pendencia_conserva_nota_mais_recente_independente_da_ordem() {
        for inverter in [false, true] {
            let (b, _) = base();
            let c = &b.conn;
            let registrar = |data: &str, valor: i64, chave: &str| {
                let item = ItemXml {
                    codigo: "X1".into(),
                    descricao: "Amostra teste".into(),
                    quantidade: valor,
                    unidade: "UN".into(),
                    ..Default::default()
                };
                pendencias::registrar_pendencia_xml(
                    c,
                    None,
                    "",
                    "Teste",
                    chave,
                    chave,
                    data,
                    &item,
                    valor,
                    "codigo_fraco_sem_gtin",
                    &[],
                )
                .unwrap()
            };
            let antiga = || registrar("2026-03-01", 2000, "anterior");
            let nova = || registrar("2026-12-01", 3000, "atual");
            let (a, b) = if inverter { (nova(), antiga()) } else { (antiga(), nova()) };
            assert_eq!(a, b);
            let ler = || {
                c.query_row(
                "SELECT emissao_nfe,chave_nfe,numero_nfe,quantidade,valor_unitario FROM xml_pendencia_identificacao WHERE id=?1",
                [&a],|r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,String>(2)?,r.get::<_,i64>(3)?,r.get::<_,i64>(4)?))).unwrap()
            };
            assert_eq!(ler(), ("2026-12-01".into(), "atual".into(), "atual".into(), 3000, 3000));
            assert_eq!(registrar("2026-12-01", 4000, "mesmo dia"), a);
            assert_eq!(ler(), ("2026-12-01".into(), "mesmo dia".into(), "mesmo dia".into(), 4000, 4000));
        }
    }

    #[test]
    fn com05_brinde_entra_na_media_da_mesma_peca() {
        let (b, u) = base();
        let c = &b.conn;
        let pid = peca(&b, &u, "Peça e brinde", "", "", "8");
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        liberar_para_teste(c, &b.dispositivo, &id);
        c.execute(
            "UPDATE compra_item SET acao = 'ligar', produto_id = ?1, fator = 1000, quantidade = 1000,
             valor_produtos = CASE WHEN ordem = 0 THEN 1200 ELSE 0 END,
             frete = 0, seguro = 0, desconto = 0, outras = 0, ipi = 0, icms_st = 0,
             achado_por = 'manual' WHERE compra_id = ?2",
            params![pid, id],
        )
        .unwrap();
        lancar(c, &b.dispositivo, &u, &id).unwrap();
        let custo: i64 = c.query_row("SELECT custo FROM produto WHERE id = ?1", [&pid], |l| l.get(0)).unwrap();
        assert_eq!(custo, 400);
    }

    #[test]
    fn com05_media_das_pecas_da_nota_independe_da_ordem() {
        for inverter in [false, true] {
            let (b, u) = base();
            let c = &b.conn;
            let pid = peca(&b, &u, "Item da nota", "", "", "7");
            let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            liberar_para_teste(c, &b.dispositivo, &id);
            let mut itens = itens_banco(c, &id).unwrap();
            assert_eq!(itens.len(), 3);
            if inverter {
                itens.reverse();
            }
            c.execute("UPDATE compra_item SET acao = 'ignorar' WHERE compra_id = ?1", [&id]).unwrap();
            for (i, quantidade, fator, valor) in [(0usize, 10_000, 10_000, 100_000), (1, 2_000, 1000, 3600)] {
                c.execute(
                    "UPDATE compra_item SET acao = 'ligar', produto_id = ?1, fator = ?2, quantidade = ?3,
                     valor_produtos = ?4, frete = 0, seguro = 0, desconto = 0, outras = 0, ipi = 0, icms_st = 0,
                     achado_por = 'manual' WHERE id = ?5",
                    params![pid, fator, quantidade, valor, itens[i].id],
                )
                .unwrap();
            }
            let f = ficha(c, &id).unwrap();
            let custos: Vec<_> =
                f.itens.iter().filter(|it| it.acao == "ligar").map(|it| it.custo_unitario.as_str()).collect();
            let r = lancar(c, &b.dispositivo, &u, &id).unwrap();
            assert_eq!(r.itens_estoque, 2);
            assert_eq!(estoque::saldo(c, &pid).unwrap(), 102_000);
            let custo: i64 = c.query_row("SELECT custo FROM produto WHERE id = ?1", [&pid], |l| l.get(0)).unwrap();
            assert_eq!((custo, custos), (1016, vec!["10,16", "10,16"]));
            assert!(r.precos_atualizados <= 1);
        }
    }

    #[test]
    fn com03_nota_lancada_que_chegou_depois_do_rascunho() {
        let (b, u) = base();
        let c = &b.conn;
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        c.execute("UPDATE compra_item SET acao = 'nova' WHERE compra_id = ?1", [&id]).unwrap();
        liberar_para_teste(c, &b.dispositivo, &id);
        // O outro lançamento já chegou pela troca. O rascunho é de antes.
        c.execute(
            "INSERT INTO compra (id, chave, situacao, criado_em, dispositivo)
             SELECT 'outra', chave, 'lancada', criado_em, 'outro' FROM compra WHERE id = ?1",
            [&id],
        )
        .unwrap();
        let antes = retrato(c);
        let erro = lancar(c, &b.dispositivo, &u, &id).unwrap_err().to_string();
        assert!(erro.contains("já foi lançada"), "{erro}");
        assert_eq!(retrato(c), antes);
        assert_eq!(ficha(c, &id).unwrap().situacao, "rascunho");
        c.execute("UPDATE compra SET situacao = 'estornada' WHERE id = 'outra'", []).unwrap();
        assert!(lancar(c, &b.dispositivo, &u, &id).unwrap().itens_estoque > 0);
    }

    #[test]
    fn com15_cadastro_automatico_nao_grava_codigo_que_o_xml_recusa() {
        let (b, u) = base();
        let c = &b.conn;
        let it = ItemXml { descricao: "Peça de teste".into(), gtin: "0000000000024".into(), ..Default::default() };
        let gtins: Vec<_> = [
            (&*it.gtin, "comercial", "cEAN"),
            ("AB", "tributavel", "cBarraTrib"),
            ("0000000000025", "tributavel", "cEANTrib"),
            ("AB12", "comercial", "cBarra"),
        ]
        .into_iter()
        .map(|(gtin, tipo, origem)| produtos::GtinFicha { gtin: gtin.into(), tipo: tipo.into(), origem: origem.into() })
        .collect();
        let id = cadastrar_peca_da_importacao(c, &b.dispositivo, &u, "", "", "", &it, &gtins, 1000).unwrap();
        let f = produtos::ficha(c, &id).unwrap();
        assert_eq!(f.codigo_barras, it.gtin);
        assert_eq!(f.gtins.iter().map(|g| g.gtin.as_str()).collect::<Vec<_>>(), [it.gtin.as_str(), "AB12"]);
        for g in &gtins[1..3] {
            assert!(matches!(
                crate::catalogo::codigos::pecas_pelos_gtins(c, std::slice::from_ref(g)).unwrap(),
                crate::catalogo::codigos::BuscaId::Nenhum
            ));
        }
    }

    #[test]
    fn com15_fator_da_compra_converte_a_unidade_e_exige_nome() {
        let (b, u) = base();
        let c = &b.conn;
        let compra = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let mut it = itens_banco(c, &compra).unwrap().remove(0);
        it.fator = 12000;
        it.unidade = "CX".into();
        let descricao = std::mem::take(&mut it.descricao);
        assert!(matches!(cadastrar_peca(c, &b.dispositivo, &u, &it, 0),
            Err(Erro::Validacao { campo: Some(campo), .. }) if campo == "nome"));
        it.descricao = descricao;
        let id = cadastrar_peca(c, &b.dispositivo, &u, &it, 0).unwrap();
        let f = produtos::ficha(c, &id).unwrap();
        assert_eq!(f.unidade, "UN");
        assert!(f.preco_aberto);
    }

    #[test]
    fn com04_nova_na_compra_so_guarda_gtin_livre() {
        let (b, u) = base();
        let c = &b.conn;
        let compra = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let mut it = itens_banco(c, &compra).unwrap().remove(0);
        let ocupado = "0000000000017";
        let livre = "0000000000024";
        let original = peca(&b, &u, "Outra", ocupado, "", "10");
        it.gtin = livre.into();
        it.gtins_json = serde_json::json!([
            {"codigo":livre, "tipo":"comercial", "origem":"cEAN"},
            {"codigo":ocupado, "tipo":"tributavel", "origem":"cEANTrib"}
        ])
        .to_string();
        let nova = cadastrar_peca(c, &b.dispositivo, &u, &it, 1000).unwrap();
        produtos::registrar_gtins_xml(c, &nova, &it.gtins_ficha()).unwrap();
        let f = produtos::ficha(c, &nova).unwrap();
        assert!(f.gtins.iter().any(|g| g.gtin == livre));
        assert!(!f.gtins.iter().any(|g| g.gtin == ocupado));
        assert_eq!(produtos::ficha(c, &original).unwrap().codigo_barras, ocupado);
    }

    #[test]
    fn com05_religacao_pelo_assistente_ja_mostra_o_preco_da_peca_na_previa() {
        let (b, u) = base();
        let c = &b.conn;
        let p = peca(&b, &u, "Peça de teste", "", "", "500");
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let linhas = itens_banco(c, &id).unwrap();
        let primeira = &linhas[0];
        c.execute("UPDATE compra SET atualizar_precos=1 WHERE id=?1", [&id]).unwrap();
        c.execute("UPDATE compra_item SET acao='',produto_id=NULL,baixar_preco=0 WHERE compra_id=?1", [&id]).unwrap();
        c.execute(
            "UPDATE compra_item SET acao='ligar',produto_id=?2,baixar_preco=1 WHERE id=?1",
            params![linhas[1].id, p],
        )
        .unwrap();
        c.execute(
            "INSERT INTO xml_pendencia_identificacao
            (id, fornecedor_documento, fornecedor_id, codigo_fornecedor, codigo_compacto, descricao,
             descricao_compacta, motivo, situacao, produto_id, chave_nfe, criado_em)
            SELECT 'teste-com05','',fornecedor_id,?2,?3,?4,?5,'sem_correspondencia','resolvida',?6,chave,?7
            FROM compra WHERE id=?1",
            params![
                id,
                primeira.codigo_fornecedor,
                texto::compactar(&primeira.codigo_fornecedor),
                primeira.descricao,
                texto::compactar(&primeira.descricao),
                p,
                tempo::agora()
            ],
        )
        .unwrap();
        let f = ficha(c, &id).unwrap();
        let a = f.itens[0].peca.as_ref().unwrap();
        let b = f.itens[1].peca.as_ref().unwrap();
        assert!(b.baixar_preco);
        assert_eq!(a.preco_novo, b.preco_novo);
        assert!(a.baixar_preco);
    }

    #[test]
    fn com05_escolha_de_baixar_preco_acompanha_peca_e_nao_linha() {
        for inverter in [false, true] {
            let (b, u) = base();
            let c = &b.conn;
            let p = peca(&b, &u, "Peça A", "", "", "100");
            let q = peca(&b, &u, "Peça B", "", "", "100");
            let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            let mut linhas = itens_banco(c, &id).unwrap();
            if inverter {
                linhas.reverse();
            }
            let (i, j) = (&linhas[0].id, &linhas[1].id);
            c.execute("UPDATE compra_item SET acao='',produto_id=NULL,baixar_preco=0 WHERE compra_id=?1", [&id])
                .unwrap();
            c.execute("UPDATE compra_item SET acao='ligar',produto_id=?2,baixar_preco=1 WHERE id=?1", params![j, p])
                .unwrap();
            let ligar = |linha: &str, produto: &str, antes: (&str, &str), baixar: bool| {
                let e: CompraEntrada = serde_json::from_value(serde_json::json!({
                    "id":id, "escolhasConferidas":{(linha):antes}, "atualizarPrecos":true,
                    "itens":[{"id":linha,"acao":"ligar","produtoId":produto,"fator":"1","baixarPreco":baixar}]
                }))
                .unwrap();
                atualizar(c, &e).unwrap();
            };
            ligar(i, &p, ("", ""), false);
            let f = ficha(c, &id).unwrap();
            let ligadas: Vec<_> = f.itens.iter().filter_map(|it| it.peca.as_ref()).collect();
            assert_eq!(ligadas.len(), 2);
            assert!(ligadas.iter().all(|x| x.baixar_preco));
            assert_eq!(ligadas[0].preco_novo, ligadas[1].preco_novo);
            ligar(i, &q, ("ligar", &p), true);
            let f = ficha(c, &id).unwrap();
            let escolha =
                |linha: &str| f.itens.iter().find(|it| it.id == linha).unwrap().peca.as_ref().unwrap().baixar_preco;
            assert!(!escolha(i));
            assert!(escolha(j));
        }
    }

    #[test]
    fn com05_ficha_antiga_nao_desfaz_escolha_de_baixar_preco() {
        let (b, u) = base();
        let c = &b.conn;
        let pid = peca(&b, &u, "Pastilha dianteira", "", "N-1100", "38,00");
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let aberta = ficha(c, &id).unwrap();
        let it = &aberta.itens[1];
        assert!(!it.peca.as_ref().unwrap().baixar_preco);
        let entrada = |antes: bool, baixar: bool| -> CompraEntrada {
            serde_json::from_value(serde_json::json!({
                "id":id, "fatoresEditados":[], "baixasConferidas":{(it.id.clone()):antes},
                "escolhasConferidas":{(it.id.clone()):["ligar",pid]},
                "itens":[{"id":it.id, "produtoId":pid, "acao":"ligar", "fator":it.fator,"baixarPreco":baixar}]
            }))
            .unwrap()
        };
        atualizar(c, &entrada(false, true)).unwrap();
        for gravar in [atualizar, atualizar_para_lancar] {
            assert!(gravar(c, &entrada(false, false)).is_err());
            assert!(ficha(c, &id).unwrap().itens[1].peca.as_ref().unwrap().baixar_preco);
        }
        atualizar(c, &entrada(true, false)).unwrap();
        assert!(!ficha(c, &id).unwrap().itens[1].peca.as_ref().unwrap().baixar_preco);
    }

    #[test]
    fn com02_mudanca_de_peca_depois_da_previa_pede_nova_conferencia() {
        let (b, u) = base();
        let c = &b.conn;
        let primeira = peca(&b, &u, "Pastilha dianteira", "", "N-1100", "38,00");
        let segunda = peca(&b, &u, "Pastilha traseira", "", "N-2200", "44,00");
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let aberta = ficha(c, &id).unwrap();
        let it = &aberta.itens[1];
        assert_eq!(it.peca.as_ref().unwrap().id, primeira);
        let entrada = |pid: &str, fator: &str, editou: bool| -> CompraEntrada {
            let editados = if editou { vec![it.id.as_str()] } else { vec![] };
            serde_json::from_value(serde_json::json!({
                "id":id, "fatoresEditados":editados, "observacoes":if editou { "Nova" } else { "Anterior" },
                "escolhasConferidas":{(it.id.clone()):["ligar",primeira]},
                "itens":[{"id":it.id, "produtoId":pid, "acao":"ligar", "fator":fator}]
            }))
            .unwrap()
        };
        atualizar(c, &entrada(&segunda, "12", true)).unwrap();
        let antiga = entrada(&primeira, "1", false);
        for gravar in [atualizar, atualizar_para_lancar] {
            assert!(gravar(c, &antiga).is_err(), "a tela antiga repôs a peça e a embalagem");
            let agora = ficha(c, &id).unwrap();
            assert_eq!(agora.observacoes, "Nova");
            assert_eq!(agora.itens[1].peca.as_ref().unwrap().id, segunda);
            assert_eq!(agora.itens[1].fator, "12");
            assert_eq!(agora.itens[1].quantidade_pecas, "48");
        }
    }

    #[test]
    fn com02_mesmo_rascunho_preserva_embalagem_salva_por_outra_tela() {
        use crate::catalogo::codigos::vinculo_do_fornecedor;
        for (guardar, redigitar) in [(true, false), (false, false), (true, true)] {
            let (b, u) = base();
            let c = &b.conn;
            let pid = peca(&b, &u, "Pastilha dianteira Cobreq", "", "N-1100", "38,00");
            let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            let aberta = ficha(c, &id).unwrap();
            let it = &aberta.itens[1];
            assert_eq!(it.fator, "1");
            let entrada = |fator: &str, editou: bool| CompraEntrada {
                id: id.clone(),
                fatores_editados: Some(if editou { HashSet::from([it.id.clone()]) } else { HashSet::new() }),
                itens: vec![ItemEntrada {
                    id: it.id.clone(),
                    acao: it.acao.clone(),
                    produto_id: pid.clone(),
                    fator: fator.into(),
                    baixar_preco: false,
                }],
                ..Default::default()
            };
            // A outra tela salva a embalagem depois que a primeira já abriu.
            atualizar(c, &entrada("12", true)).unwrap();
            assert_eq!(ficha(c, &id).unwrap().itens[1].fator, "12");
            if guardar {
                let mut antiga = entrada(&it.fator, false);
                antiga.observacoes = "Conferido".into();
                atualizar(c, &antiga).unwrap();
                assert_eq!(ficha(c, &id).unwrap().itens[1].fator, "12");
            }
            atualizar_para_lancar(c, &entrada(&it.fator, redigitar)).unwrap();
            let esperado = if redigitar { 1000 } else { 12000 };
            c.execute("UPDATE compra_item SET acao = 'ignorar' WHERE compra_id = ?1 AND id <> ?2", params![id, it.id])
                .unwrap();
            liberar_para_teste(c, &b.dispositivo, &id);
            lancar(c, &b.dispositivo, &u, &id).unwrap();
            assert_eq!(estoque::saldo(c, &pid).unwrap(), 4 * esperado);
            let fid = cabecalho(c, &id).unwrap().fornecedor_id;
            let codigo = texto::compactar(&it.codigo_fornecedor);
            assert_eq!(vinculo_do_fornecedor(c, &fid, &codigo).unwrap().unwrap().1, esperado);
        }
    }

    #[test]
    fn com02_rascunho_rele_embalagem_e_respeita_escolha_manual() {
        use crate::catalogo::codigos::{vincular_fornecedor, vinculo_do_fornecedor, JaLigado};
        for manual in [false, true] {
            let (b, u) = base();
            let c = &b.conn;
            let pid = peca(&b, &u, "Pastilha dianteira Cobreq", "", "N-1100", "38,00");
            let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
            let f = ficha(c, &id).unwrap();
            let it = &f.itens[1];
            assert_eq!((&*it.acao, &*it.fator), ("ligar", "1"));
            let entrada = |fator: &str| CompraEntrada {
                id: id.clone(),
                itens: vec![ItemEntrada {
                    id: it.id.clone(),
                    acao: "ligar".into(),
                    produto_id: pid.clone(),
                    fator: fator.into(),
                    baixar_preco: false,
                }],
                ..Default::default()
            };
            atualizar(c, &entrada(if manual { "3" } else { "1" })).unwrap();
            let fid = cabecalho(c, &id).unwrap().fornecedor_id;
            let codigo = &it.codigo_fornecedor;
            vincular_fornecedor(c, &fid, codigo, &pid, 12000, JaLigado::PassarPecaEFator).unwrap();
            let atual = ficha(c, &id).unwrap();
            let fator = if manual { "3" } else { "12" };
            assert_eq!(atual.itens[1].fator, fator);
            assert_eq!(atual.itens[1].quantidade_pecas, if manual { "12" } else { "48" });
            // O lançamento pode receber os campos antigos, sem edição do fator.
            atualizar_para_lancar(c, &entrada(if manual { "3" } else { "1" })).unwrap();
            c.execute("UPDATE compra_item SET acao = 'ignorar' WHERE compra_id = ?1 AND id <> ?2", params![id, it.id])
                .unwrap();
            liberar_para_teste(c, &b.dispositivo, &id);
            lancar(c, &b.dispositivo, &u, &id).unwrap();
            assert_eq!(estoque::saldo(c, &pid).unwrap(), if manual { 12000 } else { 48000 });
            let ligado = vinculo_do_fornecedor(c, &fid, &texto::compactar(codigo)).unwrap().unwrap();
            assert_eq!(ligado.1, if manual { 3000 } else { 12000 });
            assert_eq!(ficha(c, &id).unwrap().itens[1].fator, fator);
        }
    }

    #[test]
    fn importa_liga_lanca_e_estorna() {
        let (b, u) = base();
        let c = &b.conn;
        let rolamento = peca(&b, &u, "Rolamento roda traseira", "7891234567895", "32206", "50,00");
        let pastilha = peca(&b, &u, "Pastilha dianteira Cobreq", "", "N-1100", "38,00");

        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        // a mesma nota de novo é recusada
        let e = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap_err();
        assert!(e.to_string().contains("já foi"), "{e}");

        let f = ficha(c, &id).unwrap();
        assert_eq!(f.situacao, "rascunho");
        assert_eq!(f.fornecedor, "DISTRIBUIDORA DE AUTOPECAS EXEMPLO LTDA");
        assert_eq!(f.itens.len(), 3);
        assert_eq!(f.itens[0].acao, "ligar");
        assert_eq!(f.itens[0].achado_por, "barras");
        assert_eq!(f.itens[1].acao, "ligar");
        assert_eq!(f.itens[1].achado_por, "codigo");
        assert_eq!(f.itens[2].acao, "");
        assert_eq!(f.pendentes, 1);
        // rolamento: (520 + 20 frete + 20,50 IPI) / 10 = 56,05
        assert_eq!(f.itens[0].custo_unitario, "56,05");
        assert_eq!(f.itens[0].peca.as_ref().unwrap().preco_novo, "112,10");
        assert!(f.itens[0].peca.as_ref().unwrap().custo_subiu);
        assert!(f.itens[2].monofasico);

        // não lança com item pendente
        assert!(lancar(c, &b.dispositivo, &u, &id).is_err());

        // óleo vira peça nova; caixa da pastilha vem com 2 jogos; frete à parte de R$ 10,40
        atualizar(
            c,
            &CompraEntrada {
                id: id.clone(),
                frete_extra: "10,40".into(),
                fatores_editados: None,
                escolhas_conferidas: None,
                baixas_conferidas: HashMap::new(),
                vencimentos: vec![],
                atualizar_precos: true,
                observacoes: String::new(),
                gerar_pagar: true,
                itens: vec![
                    ItemEntrada {
                        id: f.itens[0].id.clone(),
                        acao: "ligar".into(),
                        produto_id: rolamento.clone(),
                        fator: "1".into(),
                        baixar_preco: false,
                    },
                    ItemEntrada {
                        id: f.itens[1].id.clone(),
                        acao: "ligar".into(),
                        produto_id: pastilha.clone(),
                        fator: "2".into(),
                        baixar_preco: false,
                    },
                    ItemEntrada {
                        id: f.itens[2].id.clone(),
                        acao: "nova".into(),
                        produto_id: String::new(),
                        fator: "1".into(),
                        baixar_preco: false,
                    },
                ],
            },
        )
        .unwrap();
        let f = ficha(c, &id).unwrap();
        assert_eq!(f.itens[1].quantidade_pecas, "8");
        // frete extra 10,40 rateado: 520/1040 → 5,20 ; 160/1040 → 1,60 ; 360/1040 → 3,60
        assert_eq!(f.itens[0].custo_unitario, "56,57");
        assert_eq!(f.itens[1].custo_unitario, "21,45");
        assert_eq!(f.custo_total, "1.110,90");

        assert_eq!(f.duplicatas, ["001 · vence 07/11/2026 · R$ 550,25", "002 · vence 07/12/2026 · R$ 550,25"]);
        assert!(f.gerar_pagar);
        liberar_para_teste(c, &b.dispositivo, &id);
        let r = lancar(c, &b.dispositivo, &u, &id).unwrap();
        assert_eq!((r.itens_estoque, r.pecas_novas), (3, 1));
        // as duplicatas foram para o A pagar
        assert_eq!(r.parcelas_pagar, 2);
        let a_pagar = crate::pagar::painel(c, "12345", "abertas").unwrap();
        assert_eq!(a_pagar.parcelas.len(), 2);
        assert_eq!(a_pagar.parcelas[0].documento, "12345/001");
        assert_eq!(a_pagar.parcelas[0].categoria, "Fornecedores (peças)");
        assert_eq!(a_pagar.parcelas[1].parcela, "2/2");
        // com parcela paga, não estorna a compra
        let pago = crate::pagar::pagar(
            c,
            &b.dispositivo,
            &u,
            &crate::pagar::PagamentoEntrada {
                conta_id: a_pagar.parcelas[0].id.clone(),
                forma: "boleto".into(),
                origem: "caixa-geral".into(),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(estornar(c, &b.dispositivo, &u, &id, "Nota devolvida")
            .unwrap_err()
            .to_string()
            .contains("parcela paga"));
        crate::pagar::estornar(c, &b.dispositivo, &u, &pago, "engano").unwrap();
        assert_eq!(estoque::saldo(c, &rolamento).unwrap(), 10_000);
        assert_eq!(estoque::saldo(c, &pastilha).unwrap(), 8_000);
        let ficha_rol = produtos::ficha(c, &rolamento).unwrap();
        assert_eq!(ficha_rol.custo, "56,57");
        assert_eq!(ficha_rol.precos[0].preco, "113,14");
        // a pastilha ficou mais barata (38,00 → 21,45) e o preço foi mantido
        let ficha_pas = produtos::ficha(c, &pastilha).unwrap();
        assert_eq!(ficha_pas.custo, "21,45");
        assert_eq!(ficha_pas.precos[0].preco, "76,00");
        assert!(ficha_rol.historico[0].detalhes.iter().any(|d| d.contains("Compra NF 12345")));
        assert!(ficha_rol.historico[0].detalhes[0].starts_with("Estoque: 0 → 10"));
        assert_eq!(ficha_rol.fornecedores.len(), 1);

        // peça nova do óleo: monofásica, NCM e CEST da nota, custo e preço pelo lucro padrão (100%)
        let oleo_id: String = c
            .query_row("SELECT produto_id FROM compra_item WHERE compra_id = ?1 AND ordem = 2", [&id], |l| l.get(0))
            .unwrap();
        let oleo = produtos::ficha(c, &oleo_id).unwrap();
        assert!(oleo.monofasico);
        assert_eq!(oleo.ncm, "27101932");
        // (360 + 10 frete + 3,60 do frete à parte) / 12 = 31,13
        assert_eq!(oleo.custo, "31,13");
        assert_eq!(oleo.precos[0].preco, "62,26");
        assert_eq!(oleo.estoque, "12");

        // a próxima nota do mesmo fornecedor liga sozinha pelo código dele
        estornar(c, &b.dispositivo, &u, &id, "Nota devolvida").unwrap();
        assert_eq!(estoque::saldo(c, &pastilha).unwrap(), 0);
        assert!(crate::pagar::painel(c, "12345", "abertas").unwrap().parcelas.is_empty(), "parcelas saíram");
        let id2 = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let f2 = ficha(c, &id2).unwrap();
        assert!(f2.itens.iter().all(|i| i.acao == "ligar" && i.achado_por == "fornecedor"));
        assert_eq!(f2.itens[1].fator, "2");
        assert_eq!(listar(c, "", 50).unwrap().len(), 2);
        assert_eq!(listar(c, "pastilha", 50).unwrap().len(), 2);
        excluir_rascunho(c, &b.dispositivo, &u, &id2).unwrap();
        assert_eq!(listar(c, "", 50).unwrap().len(), 1);
    }

    #[test]
    fn com13_avisa_operacao_especial_sem_impedir_conferencia() {
        let (b, u) = base();
        let c = &b.conn;
        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let aviso = || serde_json::to_value(ficha(c, &id).unwrap()).unwrap()["avisoOperacao"].clone();
        assert_eq!(aviso(), "");
        for codigo in ["5922", "5117", "6910", "5915"] {
            c.execute("UPDATE compra_item SET cfop=?1 WHERE compra_id=?2 AND ordem=1", params![codigo, id]).unwrap();
            assert!(aviso().as_str().unwrap().contains(codigo));
        }
        c.execute("UPDATE compra_item SET cfop='6102' WHERE compra_id=?1", [&id]).unwrap();
        c.execute("UPDATE compra SET natureza='Remessa para conserto' WHERE id=?1", [&id]).unwrap();
        assert!(aviso().as_str().unwrap().contains("Remessa para conserto"));
    }

    /// Uma chave de acesso inventada (NF-e, modelo 55) para a nota de número `numero`.
    fn chave_de(numero: &str) -> String {
        format!("3526121122233300018155001{numero:0>9}1000000000")
    }

    /// Outra compra do mesmo fornecedor, copiada da `de`, com outra chave, outro número e todos os itens com o `cfop`.
    fn copiar_compra(c: &Connection, de: &str, id: &str, numero: &str, emissao: &str, natureza: &str, cfop: &str) {
        let chave = chave_de(numero);
        c.execute(
            "INSERT INTO compra (id, fornecedor_id, chave, numero, serie, emissao, natureza, total_produtos, frete, seguro,
                                 desconto, outras, ipi, icms_st, total, destinatario, xml, criado_em, criado_por, dispositivo,
                                 xml_verificacao, xml_prova, autorizacao, situacao)
             SELECT ?2, fornecedor_id, ?3, ?4, serie, ?5, ?6, total_produtos, frete, seguro, desconto, outras, ipi, icms_st,
                    total, destinatario, replace(xml, chave, ?3), criado_em, criado_por, dispositivo, xml_verificacao,
                    xml_prova, autorizacao, 'rascunho'
               FROM compra WHERE id = ?1",
            params![de, id, chave, numero, emissao, natureza],
        )
        .unwrap();
        c.execute(
            "INSERT INTO compra_item (id, compra_id, ordem, codigo_fornecedor, descricao, cfop, unidade, quantidade,
                                      valor_produtos, acao, produto_id, fator)
             SELECT ?2 || '-' || ordem, ?2, ordem, codigo_fornecedor, descricao, ?3, unidade, quantidade, valor_produtos,
                    'nova', produto_id, fator
               FROM compra_item WHERE compra_id = ?1",
            params![de, id, cfop],
        )
        .unwrap();
    }

    /// A nota de exemplo, em rascunho, com esta natureza, todos os itens com o `cfop` e cada um como peça nova.
    fn exemplo_com(b: &Banco, u: &str, natureza: &str, cfop: &str) -> String {
        let id = importar_xml(&b.conn, &b.dispositivo, u, nfe_xml::EXEMPLO).unwrap();
        b.conn.execute("UPDATE compra SET natureza = ?1 WHERE id = ?2", [natureza, &id]).unwrap();
        b.conn.execute("UPDATE compra_item SET cfop = ?1, acao = 'nova' WHERE compra_id = ?2", [cfop, &id]).unwrap();
        id
    }

    /// Lança a compra de verdade. O lançamento confere o XML: numa cópia, volta o de exemplo, que é assinado.
    fn lancar_conferida(b: &Banco, u: &str, id: &str) -> Resultado<Lancamento> {
        b.conn.execute("UPDATE compra SET xml = ?1 WHERE id = ?2", [nfe_xml::EXEMPLO, id]).unwrap();
        if situacao_fiscal(&b.conn, id).unwrap().bloqueio().is_some() {
            liberar_para_teste(&b.conn, &b.dispositivo, id);
        }
        lancar(&b.conn, &b.dispositivo, u, id)
    }

    fn marcar(c: &Connection, id: &str, acao: &str) {
        c.execute("UPDATE compra_item SET acao = ?1 WHERE compra_id = ?2", [acao, id]).unwrap();
    }

    fn aviso_de(c: &Connection, id: &str) -> String {
        ficha(c, id).unwrap().aviso_operacao
    }

    /// O que o XML da compra diz a mais: a chave da nota de número `numero`.
    fn apontar(c: &Connection, id: &str, numero: &str) {
        c.execute(
            "UPDATE compra SET xml = xml || ?1 WHERE id = ?2",
            [format!("<!-- <refNFe>{}</refNFe> -->", chave_de(numero)), id.into()],
        )
        .unwrap();
    }

    /// A nota de faturamento da venda para entrega futura (5922, 6922) já lançada subiu o estoque. Quando chega a remessa
    /// dessas peças (5117, 6117), o aviso cita a nota, com o número e a data, e não impede o lançamento.
    #[test]
    fn com13_remessa_de_entrega_futura_cita_a_nota_que_ja_entrou() {
        let (b, u) = base();
        let c = &b.conn;
        let faturada = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        let da_nota = ficha(c, &faturada).unwrap();
        copiar_compra(c, &faturada, "entrega", "777", "2026-12-20", "Remessa - entrega futura", "6117");
        // (Esta prova é das peças: as parcelas repetidas têm a delas.)
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'entrega'", []).unwrap();
        let aviso = |id: &str| aviso_de(c, id);
        let cita = format!("nota {}, de {}", da_nota.numero, da_nota.emissao);

        // Em rascunho, a nota ainda não mexeu no estoque: só o aviso de sempre.
        assert!(aviso("entrega").contains("Confira se é uma compra"), "{}", aviso("entrega"));
        assert!(!aviso("entrega").contains(&cita), "{}", aviso("entrega"));

        lancar_conferida(&b, &u, &faturada).unwrap();
        let a = aviso("entrega");
        assert!(a.contains("Remessa - entrega futura · CFOP 6117. Confira se é uma compra"), "{a}");
        let entrou = format!(
            "As peças da {cita}, já entraram no estoque quando ela foi lançada. Se esta é a entrega delas, marque todos os \
             itens como \"Não lançar\" e lance a nota:"
        );
        assert!(a.contains(&entrou) && a.contains("o estoque não sobe em dobro"), "{a}");
        // O aviso é da entrega: uma compra comum do mesmo fornecedor não o mostra.
        copiar_compra(c, &faturada, "comum", "778", "2026-12-21", "VENDA", "6102");
        assert_eq!(aviso("comum"), "");

        // Outra nota faturada do mesmo fornecedor, com outras peças, não se confunde com esta...
        copiar_compra(c, &faturada, "outra", "555", "2026-12-10", "Venda para entrega futura", "5922");
        let trocar_codigos =
            "UPDATE compra_item SET codigo_fornecedor = ?1 || ordem, produto_id = NULL WHERE compra_id = ?2";
        c.execute(trocar_codigos, ["OUTRA-", "outra"]).unwrap();
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'outra'", []).unwrap();
        assert!(aviso("entrega").contains(&cita) && !aviso("entrega").contains("nota 555"), "{}", aviso("entrega"));
        // ... a não ser que a remessa diga, no XML, que é dela: aí vale só a chave.
        apontar(c, "entrega", "555");
        let a = aviso("entrega");
        assert!(a.contains("nota 555, de 10/12/2026") && !a.contains(&cita), "{a}");

        // O que não entrou no estoque não é citado: o item não lançado, a nota estornada e a de outro fornecedor.
        marcar(c, "outra", "ignorar");
        assert!(aviso("entrega").ends_with("antes de lançar."), "{}", aviso("entrega"));
        marcar(c, "outra", "nova");
        assert!(aviso("entrega").contains("nota 555"), "{}", aviso("entrega"));
        c.execute("UPDATE compra SET situacao = 'estornada' WHERE id = 'outra'", []).unwrap();
        assert!(aviso("entrega").ends_with("antes de lançar."), "{}", aviso("entrega"));
        c.execute(
            "INSERT INTO pessoa (id, codigo, fornecedor, tipo, nome, documento, criado_em, atualizado_em, dispositivo)
             VALUES ('outro', '990', 1, 'J', 'Outro fornecedor', '99888777000100', ?1, ?1, ?2)",
            params![tempo::agora(), b.dispositivo],
        )
        .unwrap();
        c.execute("UPDATE compra SET situacao = 'lancada', fornecedor_id = 'outro' WHERE id = 'outra'", []).unwrap();
        assert!(!aviso("entrega").contains("555"), "{}", aviso("entrega"));
        // A mesma empresa em duas fichas é o mesmo fornecedor.
        let documento = documento::limpar(&da_nota.fornecedor_documento);
        c.execute("UPDATE pessoa SET documento = ?1 WHERE id = 'outro'", [&documento]).unwrap();
        assert!(aviso("entrega").contains("nota 555"), "{}", aviso("entrega"));

        // O aviso não trava: quem decide lançar é a pessoa.
        c.execute("UPDATE compra SET situacao = 'estornada' WHERE id = 'outra'", []).unwrap();
        let r = lancar_conferida(&b, &u, "entrega").unwrap();
        assert_eq!(r.itens_estoque, 3);
    }

    /// Na ordem inversa, a entrega (6117) foi lançada primeiro e subiu o estoque. A nota que a cobra (6922), quando chega,
    /// cita a remessa e diz como lançar só as parcelas. Também não trava.
    #[test]
    fn com13_nota_da_entrega_futura_cita_a_remessa_que_ja_entrou() {
        let (b, u) = base();
        let c = &b.conn;
        let entrega = exemplo_com(&b, &u, "Remessa - entrega futura", "6117");
        // Esta remessa não cobrou nada: as parcelas vêm na nota de cobrança.
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = ?1", [&entrega]).unwrap();
        let da_entrega = ficha(c, &entrega).unwrap();
        copiar_compra(c, &entrega, "cobranca", "777", "2026-12-20", "Venda para entrega futura", "6922");
        let aviso = |id: &str| aviso_de(c, id);
        assert!(aviso("cobranca").ends_with("antes de lançar."), "{}", aviso("cobranca"));

        lancar_conferida(&b, &u, &entrega).unwrap();
        let a = aviso("cobranca");
        assert!(a.starts_with("Venda para entrega futura · CFOP 6922. Confira se é uma compra"), "{a}");
        let entrou = format!(
            "As peças da remessa {}, de {}, já entraram no estoque quando ela foi lançada. Se esta é a cobrança delas, \
             marque todos os itens como \"Não lançar\" e lance a nota:",
            da_entrega.numero, da_entrega.emissao
        );
        assert!(!ficha(c, "cobranca").unwrap().duplicatas.is_empty(), "a nota traz parcelas");
        let so_parcelas = " só as parcelas vão para o A pagar, e o estoque não sobe em dobro.";
        assert!(a.ends_with(&format!("{entrou}{so_parcelas}")), "{a}");
        // As palavras são as da tela.
        let tela = |arq: &str| {
            std::fs::read_to_string(format!("{}/../app/qml/{arq}", env!("CARGO_MANIFEST_DIR"))).expect("a tela abre")
        };
        assert!(tela("LinhaItemCompra.qml").contains("\"Não lançar\""));
        assert!(tela("TelaCompra.qml").contains("\"Lançar as parcelas no A pagar\""));

        // Com os itens já marcados, a confirmação de lançar diz o que vai acontecer.
        marcar(c, "cobranca", "ignorar");
        let a = aviso("cobranca");
        let marcados = "Os itens de CFOP 6922 estão em \"Não lançar\":";
        assert!(a.ends_with(&format!("{marcados}{so_parcelas}")) && !manda_deixar_de_fora(&a), "{a}");
        // Com a opção das parcelas desmarcada, nada iria para o A pagar: o aviso diz.
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'cobranca'", []).unwrap();
        let a = aviso("cobranca");
        assert!(a.contains("a nota fica encerrada") && !a.contains("só as parcelas"), "{a}");
        assert!(a.ends_with("só vão para o A pagar com \"Lançar as parcelas no A pagar\" marcado."), "{a}");
        c.execute("UPDATE compra SET gerar_pagar = 1 WHERE id = 'cobranca'", []).unwrap();
        marcar(c, "cobranca", "nova");
        // Sem parcelas na nota, ela só se encerra.
        c.execute("UPDATE compra SET xml = '' WHERE id = 'cobranca'", []).unwrap();
        assert!(ficha(c, "cobranca").unwrap().duplicatas.is_empty());
        let encerra = " a nota fica encerrada, e o estoque não sobe em dobro.";
        assert!(aviso("cobranca").ends_with(&format!("{entrou}{encerra}")), "{}", aviso("cobranca"));

        // A remessa de outras peças só é citada se o XML dela disser que é desta nota.
        copiar_compra(c, &entrega, "outra", "555", "2026-12-10", "Remessa - entrega futura", "5117");
        c.execute(
            "UPDATE compra_item SET codigo_fornecedor = 'OUTRA-' || ordem, produto_id = NULL WHERE compra_id = 'outra'",
            [],
        )
        .unwrap();
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'outra'", []).unwrap();
        assert!(!aviso("cobranca").contains("555"), "{}", aviso("cobranca"));
        apontar(c, "outra", "777");
        assert!(aviso("cobranca").contains("da remessa 555, de 10/12/2026"), "{}", aviso("cobranca"));
        // Ela é o par, mesmo lançada sem as peças: a outra remessa, com as mesmas peças, não entra no lugar.
        marcar(c, "outra", "ignorar");
        assert!(aviso("cobranca").ends_with("antes de lançar."), "{}", aviso("cobranca"));

        // Não trava: a nota pode ser lançada com as peças.
        assert_eq!(lancar_conferida(&b, &u, "cobranca").unwrap().itens_estoque, 3);
    }

    /// Revisão de 30/12/2026: a remessa entrou no estoque, e a nota que a cobra é lançada com todos os itens em "Não
    /// lançar". Só as parcelas vão para o A pagar, ligadas à compra: o resultado (DRE) não desconta a mercadoria duas
    /// vezes, como descontaria a conta digitada à mão, sem categoria.
    #[test]
    fn com13_a_nota_que_cobra_lanca_so_as_parcelas() {
        use crate::dre::{apurar_dre, Filtro};
        let (b, u) = base();
        let c = &b.conn;
        let entrega = exemplo_com(&b, &u, "Remessa - entrega futura", "6117");
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = ?1", [&entrega]).unwrap();
        lancar_conferida(&b, &u, &entrega).unwrap();
        copiar_compra(c, &entrega, "cobranca", "777", "2026-12-20", "Venda para entrega futura", "6922");
        marcar(c, "cobranca", "ignorar");
        c.execute("UPDATE compra_item SET produto_id = NULL WHERE compra_id = 'cobranca'", []).unwrap();

        let dre = || {
            // Os vencimentos das parcelas do exemplo (07/11 e 07/12/2026) estão no período.
            let f = Filtro {
                periodo: "personalizado".into(),
                de: "01/10/2026".into(),
                ate: "31/12/2026".into(),
                ..Default::default()
            };
            apurar_dre(c, &f).unwrap().numeros
        };
        let resultado = || (dre().sem_classificacao, dre().cmv, dre().resultado);
        // Cada peça com o saldo, o custo e os preços; e quantos movimentos de estoque há.
        let pecas = || -> Vec<(String, i64, String, String)> {
            let ids: Vec<String> = c
                .prepare("SELECT id FROM produto ORDER BY id")
                .unwrap()
                .query_map([], |l| l.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            ids.into_iter()
                .map(|id| {
                    let f = produtos::ficha(c, &id).unwrap();
                    let precos = f.precos.iter().map(|p| p.preco.clone()).collect::<Vec<_>>().join("|");
                    (id.clone(), estoque::saldo(c, &id).unwrap(), f.custo, precos)
                })
                .collect()
        };
        let comprado = || crate::painel::fornecedores(c, 30).unwrap().total;
        let (resultado_antes, pecas_antes, comprado_antes) = (resultado(), pecas(), comprado());
        assert_eq!(pecas_antes.len(), 3);
        assert!(pecas_antes.iter().all(|p| p.1 > 0), "{pecas_antes:?}");

        // Lançada, a nota sai dos rascunhos e não mexe no estoque, no custo, no preço nem no resultado.
        let r = lancar_conferida(&b, &u, "cobranca").unwrap();
        assert_eq!((r.itens_estoque, r.pecas_novas, r.precos_atualizados, r.parcelas_pagar), (0, 0, 0, 2));
        let f = ficha(c, "cobranca").unwrap();
        assert_eq!((f.situacao.as_str(), f.parcelas_pagar, f.ignorados), ("lancada", 2, 3));
        assert!(f.aviso_operacao.ends_with("antes de lançar."), "encerrada, não pede mais nada: {}", f.aviso_operacao);
        let rascunhos: i64 =
            c.query_row("SELECT COUNT(*) FROM compra WHERE situacao = 'rascunho'", [], |l| l.get(0)).unwrap();
        assert_eq!((rascunhos, contagem(c).unwrap().aguardando_autorizacao), (0, 0), "nada fica pendente");
        assert_eq!(pecas(), pecas_antes, "estoque, custo e preços intactos");
        assert_eq!(resultado(), resultado_antes, "o resultado não muda");
        assert_eq!(comprado(), comprado_antes, "o total comprado do fornecedor não conta a mercadoria duas vezes");

        // O A pagar: as parcelas da nota, com o fornecedor, a categoria e o documento certos.
        let a_pagar = || crate::pagar::painel(c, "777", "abertas").unwrap().parcelas;
        let parcelas: Vec<_> = a_pagar().into_iter().map(|p| (p.documento, p.valor, p.categoria)).collect();
        let certa = |n: &str| (format!("777/{n}"), "550,25".to_string(), "Fornecedores (peças)".to_string());
        assert_eq!(parcelas, [certa("001"), certa("002")]);
        let ligadas: i64 =
            c.query_row("SELECT COUNT(*) FROM conta_pagar WHERE compra_id = 'cobranca'", [], |l| l.get(0)).unwrap();
        assert_eq!(ligadas, 2);

        // Repetir não dobra as parcelas.
        let e = lancar(c, &b.dispositivo, &u, "cobranca").unwrap_err().to_string();
        assert!(e.contains("já foi lançada"), "{e}");
        let duplicatas = crate::pagar::duplicatas_da_compra(c, "cobranca").unwrap();
        let outra_vez = crate::pagar::criar_da_compra(c, &b.dispositivo, &u, "cobranca", &duplicatas).unwrap();
        assert_eq!((outra_vez, a_pagar().len()), (0, 2));

        // Desfazer a compra tira as parcelas e não tira peça nenhuma do estoque.
        estornar(c, &b.dispositivo, &u, "cobranca", "Engano").unwrap();
        assert!(a_pagar().is_empty(), "as parcelas saíram");
        assert_eq!(pecas(), pecas_antes, "o estoque é o da remessa");
        assert_eq!(resultado(), resultado_antes);

        // O que o aviso de antes mandava (a conta digitada à mão) descontava a mercadoria do resultado.
        let a_mao = crate::pagar::LancamentoEntrada {
            descricao: "NF 777".into(),
            valor: "1.100,50".into(),
            parcelas: 1,
            primeiro_vencimento: "07/11/2026".into(),
            ..Default::default()
        };
        crate::pagar::lancar(c, &b.dispositivo, &u, &a_mao).unwrap();
        assert_eq!(resultado().2, resultado_antes.2 - 110_050, "a prova enxerga a conta sem categoria");
    }

    /// Só a entrega futura se lança sem nenhum item no estoque. Nas outras notas, a recusa de sempre continua.
    #[test]
    fn com13_sem_item_no_estoque_so_a_entrega_futura() {
        const NENHUM: &str = "Nenhum item vai entrar no estoque.";
        let (b, u) = base();
        let c = &b.conn;
        let nota = exemplo_com(&b, &u, "VENDA", "6102");
        marcar(c, &nota, "ignorar");
        let recusa = |cfops: [&str; 3]| {
            for (ordem, cfop) in cfops.iter().enumerate() {
                c.execute(
                    "UPDATE compra_item SET cfop = ?1 WHERE compra_id = ?2 AND ordem = ?3",
                    params![cfop, nota, ordem as i64],
                )
                .unwrap();
            }
            let e = lancar_conferida(&b, &u, &nota).unwrap_err().to_string();
            assert!(e.contains(NENHUM), "{cfops:?}: {e}");
            assert_eq!(ficha(c, &nota).unwrap().situacao, "rascunho", "{cfops:?}");
            e
        };
        for cfops in [["6102", "6102", "6102"], ["5910", "5910", "5910"], ["6102", "5910", "5916"]] {
            assert!(recusa(cfops).ends_with(NENHUM), "{cfops:?}");
        }
        // Na nota mista, os itens comprados precisam de uma decisão: esquecidos, nem o estoque os teria.
        for cfops in [["6922", "6922", "6102"], ["6117", "6102", "6117"]] {
            let e = recusa(cfops);
            assert!(e.ends_with("ligue ou cadastre os outros itens."), "{cfops:?}: {e}");
        }
        // A remessa cujas peças ainda não entraram por outra nota: encerrada assim, elas nunca entrariam.
        let e = recusa(["6117", "6117", "6117"]);
        assert!(e.contains("Não achei a nota que cobrou esta entrega.") && e.contains("descarte esta compra"), "{e}");
        // A nota que cobra vai sozinha: as peças vêm com a remessa.
        c.execute("UPDATE compra_item SET cfop = '6922' WHERE compra_id = ?1", [&nota]).unwrap();
        let r = lancar_conferida(&b, &u, &nota).unwrap();
        assert_eq!((r.itens_estoque, r.parcelas_pagar), (0, 2));
        // E a remessa que chega depois entra com as peças, sem o aviso de estoque em dobro.
        copiar_compra(c, &nota, "entrega", "777", "2026-12-20", "Remessa - entrega futura", "6117");
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'entrega'", []).unwrap();
        let a = aviso_de(c, "entrega");
        assert!(a.ends_with("Lance esta remessa com as peças.") && !a.contains("em dobro"), "{a}");
        assert_eq!(lancar_conferida(&b, &u, "entrega").unwrap().itens_estoque, 3);
    }

    /// Nota mista: só os itens da entrega futura ficam em "Não lançar". Os comprados agora entram, e as parcelas também.
    #[test]
    fn com13_na_nota_mista_so_os_itens_da_entrega_futura_ficam_de_fora() {
        let (b, u) = base();
        let c = &b.conn;
        let entrega = exemplo_com(&b, &u, "Remessa - entrega futura", "6117");
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = ?1", [&entrega]).unwrap();
        lancar_conferida(&b, &u, &entrega).unwrap();
        copiar_compra(c, &entrega, "cobranca", "777", "2026-12-20", "Venda", "6922");
        // O último item foi comprado agora.
        c.execute("UPDATE compra_item SET cfop = '6102' WHERE compra_id = 'cobranca' AND ordem = 2", []).unwrap();
        let a = aviso_de(c, "cobranca");
        let so_os_certos = "Se esta é a cobrança delas, marque como \"Não lançar\" só os itens de CFOP 6922 e lance o \
                            resto: as parcelas vão para o A pagar, e o estoque não sobe em dobro.";
        assert!(a.ends_with(so_os_certos), "{a}");
        let antes = contar_pecas_no_estoque(c);
        c.execute(
            "UPDATE compra_item SET acao = 'ignorar', produto_id = NULL WHERE compra_id = 'cobranca' AND ordem < 2",
            [],
        )
        .unwrap();
        let r = lancar_conferida(&b, &u, "cobranca").unwrap();
        assert_eq!((r.itens_estoque, r.parcelas_pagar), (1, 2));
        assert_eq!(contar_pecas_no_estoque(c) - antes, 12_000, "só o óleo, comprado agora");

        // Do outro lado: a remessa com itens já cobrados e itens comprados agora. A de conserto não conta como comprada.
        let (b, u) = base();
        let c = &b.conn;
        let faturada = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        lancar_conferida(&b, &u, &faturada).unwrap();
        copiar_compra(c, &faturada, "entrega", "777", "2026-12-20", "Remessa", "5117");
        c.execute("UPDATE compra_item SET cfop = '5102' WHERE compra_id = 'entrega' AND ordem = 2", []).unwrap();
        let a = aviso_de(c, "entrega");
        assert!(a.contains("marque como \"Não lançar\" só os itens de CFOP 5117 e lance o resto:"), "{a}");
        c.execute("UPDATE compra_item SET cfop = '5915' WHERE compra_id = 'entrega' AND ordem = 2", []).unwrap();
        let a = aviso_de(c, "entrega");
        assert!(a.contains("marque todos os itens como \"Não lançar\" e lance a nota:"), "{a}");
    }

    fn contar_pecas_no_estoque(c: &Connection) -> i64 {
        c.query_row("SELECT COALESCE(SUM(quantidade), 0) FROM estoque_movimento", [], |l| l.get(0)).unwrap()
    }

    /// A remessa que traz parcelas próprias: o aviso fala delas. Lançada com todos os itens em "Não lançar", elas vão para
    /// o A pagar; se o A pagar já tem contas iguais, o aviso diz para não dobrar.
    #[test]
    fn com13_a_remessa_com_parcelas_proprias_fala_delas() {
        let (b, u) = base();
        let c = &b.conn;
        let faturada = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = ?1", [&faturada]).unwrap();
        lancar_conferida(&b, &u, &faturada).unwrap();
        copiar_compra(c, &faturada, "entrega", "777", "2026-12-20", "Remessa - entrega futura", "6117");
        let a = aviso_de(c, "entrega");
        assert!(a.contains(" só as parcelas vão para o A pagar, e o estoque não sobe em dobro."), "{a}");
        let proprias = " Esta remessa traz parcelas: confira se não são as que a outra nota já cobrou.";
        assert!(a.ends_with(proprias), "{a}");

        // As mesmas parcelas já estão no A pagar (a nota que cobrou as lançou): lançadas de novo, dobrariam.
        let estoque_antes = contar_pecas_no_estoque(c);
        let duplicatas = crate::pagar::duplicatas_da_compra(c, &faturada).unwrap();
        c.execute("UPDATE compra SET gerar_pagar = 1 WHERE id = ?1", [&faturada]).unwrap();
        assert_eq!(crate::pagar::criar_da_compra(c, &b.dispositivo, &u, &faturada, &duplicatas).unwrap(), 2);
        let iguais =
            " O A pagar já tem contas deste fornecedor com os mesmos valores e vencimentos: se são as desta nota, \
                      desmarque \"Lançar as parcelas no A pagar\".";
        assert!(aviso_de(c, "entrega").ends_with(iguais), "{}", aviso_de(c, "entrega"));
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'entrega'", []).unwrap();
        let a = aviso_de(c, "entrega");
        assert!(a.ends_with(" a nota fica encerrada, e o estoque não sobe em dobro."), "{a}");
        // Uma conta cancelada, ou uma só das parcelas, não basta.
        c.execute("UPDATE compra SET gerar_pagar = 1 WHERE id = 'entrega'", []).unwrap();
        c.execute(
            "UPDATE conta_pagar SET cancelado_em = ?1, cancelado_por = ?2, motivo_cancelamento = 'Engano' WHERE parcela = 1",
            [tempo::agora(), u.clone()],
        )
        .unwrap();
        assert!(aviso_de(c, "entrega").ends_with(proprias), "{}", aviso_de(c, "entrega"));

        // Lançada, a remessa se encerra: só as parcelas, e nada no estoque.
        marcar(c, "entrega", "ignorar");
        c.execute("UPDATE compra_item SET produto_id = NULL WHERE compra_id = 'entrega'", []).unwrap();
        let r = lancar_conferida(&b, &u, "entrega").unwrap();
        assert_eq!((r.itens_estoque, r.parcelas_pagar), (0, 2));
        assert_eq!(contar_pecas_no_estoque(c), estoque_antes);
    }

    /// O aviso só cita nota com relação de verdade: a chave que o XML aponta ou, sem ela, a peça em comum que ainda falta
    /// chegar.
    #[test]
    fn com13_o_aviso_so_cita_nota_com_relacao_de_verdade() {
        let (b, u) = base();
        let c = &b.conn;
        let antiga = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        lancar_conferida(&b, &u, &antiga).unwrap();
        let numero = ficha(c, &antiga).unwrap().numero;
        copiar_compra(c, &antiga, "entrega", "777", "2026-12-20", "Remessa - entrega futura", "6117");
        c.execute("UPDATE compra_item SET produto_id = NULL WHERE compra_id = 'entrega'", []).unwrap();
        // (Esta prova é das peças: as parcelas repetidas têm a delas.)
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'entrega'", []).unwrap();
        let cita = |numero: &str| aviso_de(c, "entrega").contains(&format!("nota {numero}, de "));
        assert!(cita(&numero));

        // A remessa aponta uma nota que não foi lançada aqui: as peças dela não entraram, e a antiga não é ela.
        let sem_chave: String = c.query_row("SELECT xml FROM compra WHERE id = 'entrega'", [], |l| l.get(0)).unwrap();
        apontar(c, "entrega", "900");
        assert!(aviso_de(c, "entrega").ends_with("antes de lançar."), "{}", aviso_de(c, "entrega"));
        c.execute("UPDATE compra SET xml = ?1 WHERE id = 'entrega'", [&sem_chave]).unwrap();
        // Sem nenhuma peça em comum, também não há relação.
        c.execute(
            "UPDATE compra_item SET codigo_fornecedor = 'NOVA-' || codigo_fornecedor WHERE compra_id = 'entrega'",
            [],
        )
        .unwrap();
        assert!(aviso_de(c, "entrega").ends_with("antes de lançar."), "{}", aviso_de(c, "entrega"));
        c.execute(
            "UPDATE compra_item SET codigo_fornecedor = substr(codigo_fornecedor, 6) WHERE compra_id = 'entrega'",
            [],
        )
        .unwrap();
        assert!(cita(&numero));

        // Metade foi entregue por outra remessa, já encerrada: a outra metade ainda pode ser esta.
        copiar_compra(c, &antiga, "primeira", "601", "2026-11-05", "Remessa - entrega futura", "6117");
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'primeira'", []).unwrap();
        c.execute(
            "UPDATE compra_item SET acao = 'ignorar', quantidade = quantidade / 2 WHERE compra_id = 'primeira'",
            [],
        )
        .unwrap();
        assert!(cita(&numero));
        // Entregue inteira, ela já foi atendida: esta remessa é de outra compra.
        c.execute("UPDATE compra_item SET quantidade = quantidade * 2 WHERE compra_id = 'primeira'", []).unwrap();
        assert!(aviso_de(c, "entrega").ends_with("antes de lançar."), "{}", aviso_de(c, "entrega"));
        // O mesmo se a outra remessa entrou com as peças.
        marcar(c, "primeira", "nova");
        assert!(aviso_de(c, "entrega").ends_with("antes de lançar."), "{}", aviso_de(c, "entrega"));
        // A cobrança nova, já lançada, é a que falta entregar. A antiga continua atendida.
        copiar_compra(c, &antiga, "nova", "700", "2026-12-01", "Venda para entrega futura", "6922");
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'nova'", []).unwrap();
        assert!(cita("700") && !cita(&numero), "{}", aviso_de(c, "entrega"));
        // A primeira remessa diz, no XML, que é da nova: a que falta entregar passa a ser a antiga.
        apontar(c, "primeira", "700");
        assert!(cita(&numero) && !cita("700"), "{}", aviso_de(c, "entrega"));
        // Uma remessa que entrou com as peças e é de outra cobrança, lançada só com as parcelas, não atende a nova.
        let outro_xml = "UPDATE compra SET xml = ?1 WHERE id = 'primeira'";
        c.execute(outro_xml, [&sem_chave.replace(&chave_de("777"), &chave_de("601"))]).unwrap();
        c.execute("UPDATE compra SET situacao = 'estornada' WHERE id = ?1", [&antiga]).unwrap();
        assert!(!cita("700"), "{}", aviso_de(c, "entrega"));
        copiar_compra(c, &antiga, "parcelas", "710", "2026-12-05", "Venda para entrega futura", "6922");
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'parcelas'", []).unwrap();
        marcar(c, "parcelas", "ignorar");
        assert!(cita("700"), "{}", aviso_de(c, "entrega"));

        // Várias em aberto: as três mais novas e quantas mais.
        for (id, n, dia) in [("n1", "701", "02"), ("n2", "702", "03"), ("n3", "703", "04")] {
            copiar_compra(c, &antiga, id, n, &format!("2026-12-{dia}"), "Venda para entrega futura", "6922");
            c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = ?1", [id]).unwrap();
        }
        let a = aviso_de(c, "entrega");
        let varias = "As peças das notas 703 (04/12/2026), 702 (03/12/2026), 701 (02/12/2026) e mais 1 já entraram no \
                      estoque quando elas foram lançadas. Se esta é a entrega de alguma delas, marque todos os itens";
        assert!(a.contains(varias), "{a}");
    }

    fn campo_da_ficha(c: &Connection, id: &str, campo: &str) -> serde_json::Value {
        serde_json::to_value(ficha(c, id).unwrap()).unwrap()[campo].clone()
    }

    fn manda_deixar_de_fora(aviso: &str) -> bool {
        aviso.contains("marque todos") || aviso.contains("marque como")
    }

    /// Só o item desta posição fica na compra.
    fn so_com_o_item(c: &Connection, id: &str, ordem: i64) {
        c.execute("DELETE FROM compra_item WHERE compra_id = ?1 AND ordem <> ?2", params![id, ordem]).unwrap();
    }

    /// A recusa de lançar a compra com todos os itens em "Não lançar". Nada fica gravado.
    #[track_caller]
    fn recusa_sem_itens(b: &Banco, u: &str, id: &str) -> String {
        marcar(&b.conn, id, "ignorar");
        let antes = contar_pecas_no_estoque(&b.conn);
        let e = lancar_conferida(b, u, id).unwrap_err().to_string();
        assert_eq!(
            (ficha(&b.conn, id).unwrap().situacao.as_str(), contar_pecas_no_estoque(&b.conn)),
            ("rascunho", antes)
        );
        marcar(&b.conn, id, "nova");
        e
    }

    /// Segunda revisão de 30/12/2026: uma peça em comum com uma cobrança antiga não faz a remessa inteira ficar de fora. A
    /// cobrança dela foi lançada só com as parcelas e espera as peças: o aviso manda lançar com elas, e o núcleo não aceita
    /// a remessa toda em "Não lançar" (as peças nunca entrariam).
    #[test]
    fn com13_a_remessa_da_nota_lancada_so_com_as_parcelas_entra_com_as_pecas() {
        let (b, u) = base();
        let c = &b.conn;
        // A antiga entrou com o rolamento, e a remessa dela foi descartada, como o aviso de antes mandava.
        let antiga = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        copiar_compra(c, &antiga, "nova", "200", "2026-12-20", "Venda para entrega futura", "6922");
        copiar_compra(c, &antiga, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
        so_com_o_item(c, &antiga, 0);
        lancar_conferida(&b, &u, &antiga).unwrap();
        let numero = ficha(c, &antiga).unwrap().numero;
        marcar(c, "nova", "ignorar");
        assert_eq!(lancar_conferida(&b, &u, "nova").unwrap().itens_estoque, 0);

        let a = aviso_de(c, "remessa");
        let lance = " As peças da nota 200, de 20/12/2026, ainda não entraram no estoque: lá elas ficaram em \"Não \
                     lançar\". Lance esta remessa com as peças.";
        assert!(a.contains(lance), "{a}");
        assert!(!manda_deixar_de_fora(&a) && !a.contains(&format!("nota {numero},")), "{a}");
        let e = recusa_sem_itens(&b, &u, "remessa");
        assert!(e.contains("As peças da nota 200, de 20/12/2026, ainda não entraram"), "{e}");
        assert!(e.ends_with("Ligue ou cadastre os itens 1 a 3."), "{e}");
        let antes = contar_pecas_no_estoque(c);
        assert_eq!(lancar_conferida(&b, &u, "remessa").unwrap().itens_estoque, 3);
        assert_eq!(contar_pecas_no_estoque(c) - antes, 30_000 - 4_000, "as peças da remessa entram: 10, 4 e 12");
    }

    /// As notas já lançadas cobrem só uma parte da remessa: o aviso diz quais itens ficam de fora, e só eles. Na dúvida, a
    /// peça entra.
    #[test]
    fn com13_a_remessa_coberta_em_parte_so_deixa_de_fora_o_que_ja_entrou() {
        let (b, u) = base();
        let c = &b.conn;
        let antiga = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        copiar_compra(c, &antiga, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
        so_com_o_item(c, &antiga, 0);
        lancar_conferida(&b, &u, &antiga).unwrap();
        let nota = ficha(c, &antiga).unwrap();
        let cita = format!("nota {}, de {},", nota.numero, nota.emissao);

        let a = aviso_de(c, "remessa");
        let em_parte = format!(
            " As peças da {cita} já entraram no estoque quando ela foi lançada, mas não são todas as desta remessa. Se esta \
             é a entrega delas, marque como \"Não lançar\" só o item 1 e lance o resto: as parcelas vão para o A pagar, e o \
             estoque não sobe em dobro."
        );
        assert!(a.contains(&em_parte), "{a}");
        let e = recusa_sem_itens(&b, &u, "remessa");
        assert!(e.ends_with("não cobrem todas as peças desta remessa: ligue ou cadastre os itens 2 e 3."), "{e}");

        // Uma unidade a mais do que a nota cobrou: não se sabe de onde ela é. O aviso cita a nota e não manda deixar de fora.
        let quantidade = |q: i64| {
            c.execute("UPDATE compra_item SET quantidade = ?1 WHERE id = 'remessa-0'", [q]).unwrap();
        };
        quantidade(11_000);
        let a = aviso_de(c, "remessa");
        assert!(a.contains(&format!(" A {cita} já entrou no estoque, mas as peças ou as quantidades dela não")), "{a}");
        assert!(
            a.contains("Lance esta remessa com as peças e depois confira o estoque.") && !manda_deixar_de_fora(&a),
            "{a}"
        );
        assert!(recusa_sem_itens(&b, &u, "remessa").ends_with("ligue ou cadastre os itens 1 a 3."));

        // A mesma peça em duas linhas da remessa: 6 e 4 cabem nas 10 cobradas; 6 e 5, só a primeira.
        quantidade(6_000);
        let segunda = |q: i64| {
            c.execute(
                "UPDATE compra_item SET quantidade = ?1, produto_id = NULL,
                        codigo_fornecedor = (SELECT codigo_fornecedor FROM compra_item WHERE id = 'remessa-0'),
                        unidade = (SELECT unidade FROM compra_item WHERE id = 'remessa-0') WHERE id = 'remessa-1'",
                [q],
            )
            .unwrap();
        };
        segunda(4_000);
        assert!(aviso_de(c, "remessa").contains("só os itens 1 e 2 e lance"), "{}", aviso_de(c, "remessa"));
        segunda(5_000);
        assert!(aviso_de(c, "remessa").contains("só o item 1 e lance"), "{}", aviso_de(c, "remessa"));

        // Outro código, com a mesma peça ligada, na caixa com 5: duas caixas são as 10. Sem a ligação, não dá para saber.
        so_com_o_item(c, "remessa", 0);
        let caixa = "UPDATE compra_item SET codigo_fornecedor = 'CX-5', unidade = 'CX', fator = 5000, quantidade = ?1,
                            produto_id = (SELECT produto_id FROM compra_item WHERE compra_id = ?2) WHERE id = 'remessa-0'";
        c.execute(caixa, params![2_000, antiga]).unwrap();
        assert!(aviso_de(c, "remessa").contains("marque todos os itens"), "{}", aviso_de(c, "remessa"));
        c.execute(caixa, params![3_000, antiga]).unwrap();
        assert!(!manda_deixar_de_fora(&aviso_de(c, "remessa")), "{}", aviso_de(c, "remessa"));
        // O mesmo código, noutra embalagem e sem a ligação: não dá para comparar as quantidades.
        c.execute(
            "UPDATE compra_item SET produto_id = NULL, quantidade = 1000,
                    codigo_fornecedor = (SELECT codigo_fornecedor FROM compra_item WHERE compra_id = ?1)
              WHERE id = 'remessa-0'",
            [&antiga],
        )
        .unwrap();
        assert!(!manda_deixar_de_fora(&aviso_de(c, "remessa")), "{}", aviso_de(c, "remessa"));
        assert!(recusa_sem_itens(&b, &u, "remessa").ends_with("ligue ou cadastre o item 1."));
    }

    /// A cobrança entrou no estoque com um item deixado em "Não lançar": na remessa, com a chave dela no XML ou sem, esse
    /// item é o que falta entrar.
    #[test]
    fn com13_o_item_que_a_cobranca_deixou_de_fora_entra_pela_remessa() {
        for com_a_chave in [false, true] {
            let (b, u) = base();
            let c = &b.conn;
            let cobranca = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
            copiar_compra(c, &cobranca, "cobrada", "200", "2026-12-20", "Venda para entrega futura", "6922");
            copiar_compra(c, &cobranca, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
            c.execute("UPDATE compra_item SET acao = 'ignorar' WHERE id = 'cobrada-1'", []).unwrap();
            assert_eq!(lancar_conferida(&b, &u, "cobrada").unwrap().itens_estoque, 2);
            if com_a_chave {
                apontar(c, "remessa", "200");
            }
            let a = aviso_de(c, "remessa");
            assert!(a.contains("marque como \"Não lançar\" só os itens 1 e 3 e lance o resto:"), "{com_a_chave}: {a}");
            // Feito o que o aviso pede, a confirmação diz o que vai acontecer, e o item que faltava entra.
            c.execute("UPDATE compra_item SET acao = 'ignorar' WHERE id IN ('remessa-0', 'remessa-2')", []).unwrap();
            let a = aviso_de(c, "remessa");
            let feito = " Em \"Não lançar\" está só o que já entrou (os itens 1 e 3), e o resto entra: ";
            assert!(a.contains(feito) && !manda_deixar_de_fora(&a), "{com_a_chave}: {a}");
            assert_eq!(lancar_conferida(&b, &u, "remessa").unwrap().itens_estoque, 1, "{com_a_chave}");
        }
    }

    /// A cobrança foi lançada só com as parcelas, e a remessa traz as mesmas duplicatas: lançadas de novo, a loja pagaria
    /// duas vezes. O aviso diz, também sem nenhuma nota para citar.
    #[test]
    fn com13_a_remessa_que_repete_as_parcelas_avisa() {
        const IGUAIS: &str =
            " O A pagar já tem contas deste fornecedor com os mesmos valores e vencimentos: se são as \
                              desta nota, desmarque \"Lançar as parcelas no A pagar\".";
        let (b, u) = base();
        let c = &b.conn;
        let cobranca = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        copiar_compra(c, &cobranca, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
        assert!(aviso_de(c, "remessa").ends_with("antes de lançar."), "{}", aviso_de(c, "remessa"));
        marcar(c, &cobranca, "ignorar");
        assert_eq!(lancar_conferida(&b, &u, &cobranca).unwrap().parcelas_pagar, 2);
        assert!(aviso_de(c, "remessa").ends_with(IGUAIS), "{}", aviso_de(c, "remessa"));
        // Com a opção desmarcada, o aviso se cala: nada iria em dobro.
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'remessa'", []).unwrap();
        assert!(aviso_de(c, "remessa").ends_with("Lance esta remessa com as peças."), "{}", aviso_de(c, "remessa"));
        c.execute("UPDATE compra SET gerar_pagar = 1 WHERE id = 'remessa'", []).unwrap();
        // As peças da remessa são outras: não há nota para citar, e as contas são as mesmas.
        c.execute(
            "UPDATE compra_item SET codigo_fornecedor = 'X-' || ordem, produto_id = NULL WHERE compra_id = 'remessa'",
            [],
        )
        .unwrap();
        let a = aviso_de(c, "remessa");
        assert!(a.ends_with(&format!("antes de lançar.{IGUAIS}")), "{a}");
        // Valores diferentes dos do A pagar, com a nota citada: é para conferir.
        c.execute("UPDATE compra_item SET codigo_fornecedor = (SELECT codigo_fornecedor FROM compra_item x WHERE x.compra_id = ?1 AND x.ordem = compra_item.ordem) WHERE compra_id = 'remessa'", [&cobranca]).unwrap();
        c.execute("UPDATE conta_pagar SET valor = valor + 1", []).unwrap();
        let a = aviso_de(c, "remessa");
        assert!(a.ends_with(" Esta remessa traz parcelas: confira se não são as que a outra nota já cobrou."), "{a}");
    }

    /// A remessa ficou com as peças em "Não lançar" porque elas entraram pela nota que cobrou. Ao estornar essa nota, as
    /// peças saem: a compra diz, antes e depois, qual remessa é.
    #[test]
    fn com13_estornar_a_nota_diz_qual_remessa_ficou_sem_as_pecas() {
        let (b, u) = base();
        let c = &b.conn;
        let cobranca = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        let aviso = |id: &str| campo_da_ficha(c, id, "avisoEstorno");
        assert_eq!(aviso(&cobranca), "", "em rascunho não há o que estornar");
        assert_eq!(campo_da_ficha(c, &cobranca, "entraNoEstoque"), true);
        copiar_compra(c, &cobranca, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
        copiar_compra(c, &cobranca, "outra", "300", "2026-12-29", "Venda para entrega futura", "6922");
        lancar_conferida(&b, &u, &cobranca).unwrap();
        assert_eq!(aviso(&cobranca), "", "nenhuma remessa depende dela");
        marcar(c, "remessa", "ignorar");
        c.execute("UPDATE compra SET gerar_pagar = 0 WHERE id = 'remessa'", []).unwrap();
        assert_eq!(campo_da_ficha(c, "remessa", "entraNoEstoque"), false);
        lancar_conferida(&b, &u, "remessa").unwrap();
        assert_eq!(campo_da_ficha(c, "remessa", "entraNoEstoque"), false, "a tela não fala de peças");
        assert_eq!(campo_da_ficha(c, &cobranca, "entraNoEstoque"), true);
        assert_eq!(aviso("remessa"), "", "estornar a remessa não tira peça nenhuma");

        let diz = |agora: &str| {
            format!(
                "A remessa 201, de 28/12/2026, deixou as peças em \"Não lançar\" porque elas entraram por esta nota. Com o \
                 estorno, elas {agora}: se as peças estão na loja, estorne também a remessa, importe-a de novo e lance-a com \
                 as peças."
            )
        };
        assert_eq!(aviso(&cobranca), diz("saem"));
        // Outra cobrança das mesmas peças, também no estoque, cobre a remessa: nada a avisar.
        c.execute("UPDATE compra SET situacao = 'lancada' WHERE id = 'outra'", []).unwrap();
        assert_eq!(aviso(&cobranca), "");
        c.execute("UPDATE compra SET situacao = 'rascunho' WHERE id = 'outra'", []).unwrap();

        estornar(c, &b.dispositivo, &u, &cobranca, "Nota trocada").unwrap();
        assert_eq!(contar_pecas_no_estoque(c), 0);
        assert_eq!(aviso(&cobranca), diz("saíram"));
        let historico = campo_da_ficha(c, &cobranca, "historico").to_string();
        assert!(historico.contains("A remessa 201, de 28/12/2026,"), "{historico}");
        estornar(c, &b.dispositivo, &u, "remessa", "Para importar de novo").unwrap();
        assert_eq!(aviso(&cobranca), "", "resolvido");
    }

    /// O frete pago à parte entra no custo das peças. Sem nenhuma peça para entrar, ele sumiria: a recusa diz onde digitá-lo.
    #[test]
    fn com13_frete_a_parte_sem_nenhuma_peca_e_recusado() {
        let (b, u) = base();
        let c = &b.conn;
        let cobranca = exemplo_com(&b, &u, "Venda para entrega futura", "6922");
        copiar_compra(c, &cobranca, "remessa", "201", "2026-12-28", "Remessa - entrega futura", "6117");
        let com_frete = |id: &str| {
            c.execute("UPDATE compra SET frete_extra = 30000 WHERE id = ?1", [id]).unwrap();
            marcar(c, id, "ignorar");
            match lancar_conferida(&b, &u, id) {
                Err(Erro::Validacao { campo, mensagem }) => (campo.unwrap_or_default(), mensagem),
                outro => panic!("{:?}", outro.map(|r| r.itens_estoque)),
            }
        };
        let (campo, mensagem) = com_frete(&cobranca);
        assert_eq!(campo, "freteExtra");
        assert!(mensagem.contains("Apague-o aqui e digite-o na remessa, a nota que traz as peças."), "{mensagem}");
        assert_eq!(ficha(c, &cobranca).unwrap().situacao, "rascunho");
        // Com as peças, ele entra no custo, como sempre.
        marcar(c, &cobranca, "nova");
        assert_eq!(lancar_conferida(&b, &u, &cobranca).unwrap().itens_estoque, 3);
        let (campo, mensagem) = com_frete("remessa");
        assert_eq!(campo, "freteExtra");
        assert!(mensagem.contains("elas já entraram, com o custo delas, pela nota que as cobrou."), "{mensagem}");
        c.execute("UPDATE compra SET frete_extra = 0 WHERE id = 'remessa'", []).unwrap();
        assert_eq!(lancar_conferida(&b, &u, "remessa").unwrap().itens_estoque, 0);
    }

    /// A remessa com demonstração que já estava em rascunho é recusada ao lançar. A recusa diz com quem conferir, e o
    /// rascunho fica como estava, com o que a pessoa tinha guardado.
    #[test]
    fn r13_rascunho_recusado_ao_lancar_nao_se_perde() {
        use serde_json::{json, Value};
        let mut s = crate::Servico::em_memoria().unwrap();
        let mut chamar = |nome: &str, dados: Value| -> Value {
            let r =
                crate::apoio_chave::chamar(crate::api::NAO_REPETIR, nome, &dados.to_string(), |d| s.chamar(nome, d));
            if nome == "configurar_inicio" {
                config::gravar(&s.banco_para_teste().conn, "loja_cnpj", "11444777000161").unwrap();
            } else if nome == "compra_importar" {
                let xml = nfe_xml::EXEMPLO
                    .replace("<natOp>VENDA DE MERCADORIA</natOp>", "<natOp>Remessa de brinde e demonstração</natOp>")
                    .replacen("<CFOP>6102</CFOP>", "<CFOP>6910</CFOP>", 1)
                    .replace("<CFOP>6102</CFOP>", "<CFOP>6912</CFOP>");
                assert!(xml.contains("6910") && xml.contains("6912") && xml.contains("demonstração"));
                s.banco_para_teste().conn.execute("UPDATE compra SET xml = ?1", [xml]).unwrap();
            }
            serde_json::from_str(&r).unwrap()
        };
        let inicio =
            json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "12345678", "senha2": "12345678" });
        assert_eq!(chamar("configurar_inicio", inicio)["ok"], true);
        let venda = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/pki/xml/r13_venda.xml");
        let id = chamar("compra_importar", json!({ "caminhos": [venda] }))["dados"]["compras"][0]["id"].clone();
        let salvo = chamar("compra_atualizar", json!({ "id": id, "observacoes": "guardar na prateleira 3" }));
        assert_eq!(salvo["ok"], true, "{salvo}");
        let antes = chamar("compra_abrir", json!({ "id": id }))["dados"].clone();
        assert_eq!((&antes["situacao"], antes["itens"].as_array().unwrap().len()), (&json!("rascunho"), 3), "{antes}");

        let r = chamar("compra_lancar", json!({ "id": id, "observacoes": "outra" }));
        assert_eq!(r["ok"], false, "{r}");
        let recusa = "A nota indica remessa ou movimentação sem compra. Confira com o fornecedor.";
        assert_eq!(r["erro"], recusa, "{r}");
        let depois = chamar("compra_abrir", json!({ "id": id }))["dados"].clone();
        assert_eq!(depois["observacoes"], "guardar na prateleira 3");
        assert_eq!(depois, antes, "o rascunho fica como estava");
    }

    #[test]
    fn aviso_de_cnpj_de_outra_empresa() {
        let b = Banco::em_memoria().unwrap();
        assert!(aviso_cnpj(&b.conn, "11.222.333/0001-81").unwrap().starts_with("Preencha"));
        config::gravar(&b.conn, "loja_cnpj", "11222333000181").unwrap();
        config::gravar(&b.conn, "loja_nome", "LOJA MODELO").unwrap();
        assert_eq!(aviso_cnpj(&b.conn, "11.222.333/0001-81").unwrap(), "");
        let a = aviso_cnpj(&b.conn, "99888777000100").unwrap();
        assert!(a.contains("não é da LOJA MODELO") && !a.contains("9988"), "{a}");
        assert_eq!(aviso_cnpj(&b.conn, "").unwrap(), "");
    }

    /// N06-b (a), decisão do proprietário de 12/11: a entrada de compra pelo
    /// XML não liga sozinha uma peça desativada, achada pelo GTIN, pelo código
    /// original ou pelo vínculo do fornecedor. O item fica sem peça (a compra
    /// não lança assim) e vira pendência `peca_desativada`, com a peça como
    /// candidata. A peça ativa continua ligando como antes.
    #[test]
    fn n06b_compra_nao_liga_sozinha_peca_desativada() {
        let (b, u) = base();
        let c = &b.conn;
        let rolamento = peca(&b, &u, "Rolamento roda traseira", "7891234567895", "32206", "50,00");
        let pastilha = peca(&b, &u, "Pastilha dianteira Cobreq", "", "N-1100", "38,00");
        c.execute("UPDATE produto SET ativo = 0", []).unwrap();

        let id = importar_xml(c, &b.dispositivo, &u, nfe_xml::EXEMPLO).unwrap();
        let f = ficha(c, &id).unwrap();
        assert_eq!(f.itens.len(), 3);
        for i in 0..2 {
            assert_eq!(f.itens[i].acao, "", "item {i} ligou sozinho numa peça desativada");
        }
        assert!(lancar(c, &b.dispositivo, &u, &id).is_err(), "a compra não lança com o item sem peça");
        let pend = |pid: &str| -> i64 {
            c.query_row(
                "SELECT COUNT(*) FROM xml_pendencia_identificacao
                  WHERE situacao = 'pendente' AND motivo = 'peca_desativada' AND candidatos_json LIKE ?1",
                [format!("%{pid}%")],
                |l| l.get(0),
            )
            .unwrap()
        };
        assert_eq!(pend(&rolamento), 1, "pelo GTIN");
        assert_eq!(pend(&pastilha), 1, "pelo código original");

        // Pelo vínculo do fornecedor (sem GTIN na nota).
        let fid: String = c.query_row("SELECT fornecedor_id FROM compra WHERE id = ?1", [&id], |l| l.get(0)).unwrap();
        crate::catalogo::codigos::vincular_fornecedor(
            c,
            &fid,
            "XYZ-1",
            &rolamento,
            1000,
            crate::catalogo::codigos::JaLigado::Manter,
        )
        .unwrap();
        let item = ItemXml { codigo: "XYZ-1".into(), descricao: "ROLAMENTO".into(), ..Default::default() };
        let l = ligar_sozinho(c, &fid, &item, false, false).unwrap();
        assert_eq!((l.acao.as_str(), l.motivo_pendencia.as_str()), ("", "peca_desativada"));
        assert_eq!(l.candidatos, vec![rolamento.clone()]);

        // Reativada, a mesma busca liga como antes.
        c.execute("UPDATE produto SET ativo = 1 WHERE id = ?1", [&rolamento]).unwrap();
        let l = ligar_sozinho(c, &fid, &item, false, false).unwrap();
        assert_eq!((l.acao.as_str(), l.produto_id.as_deref()), ("ligar", Some(rolamento.as_str())));
        assert_eq!(l.achado_por, "fornecedor");
    }

    /// T111 (Opção C — Regra 3/4 + A01): item com código só de símbolos ("---") sem GTIN não cadastra peça
    /// automática; vira registro provisório `codigo_so_de_simbolos`. E descrição > 120 caracteres com peça já
    /// existente no banco vai para `possivel_duplicata_descricao` sem duplicar.
    #[test]
    fn t111_simbolos_e_descricao_longa_viram_registro_provisorio() {
        let (b, u) = base();
        let c = &b.conn;
        let nome_longo = format!("{} FIM", "A".repeat(125));
        let existente = peca(&b, &u, &nome_longo[..120], "", "", "20,00");

        let mut verificada =
            nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        verificada.nota.itens = vec![
            ItemXml {
                cfop: "6102".into(),
                codigo: "---".into(),
                descricao: "PECA SO DE SIMBOLOS TESTE".into(),
                unidade: "UN".into(),
                quantidade: 1000,
                valor_produtos: 5000,
                ..Default::default()
            },
            ItemXml {
                cfop: "6102".into(),
                codigo: "COD-NOVO-123".into(),
                descricao: nome_longo,
                unidade: "UN".into(),
                quantidade: 1000,
                valor_produtos: 2000,
                ..Default::default()
            },
        ];
        let criada = criar_compra_com_opcoes(
            c,
            &b.dispositivo,
            &u,
            nfe_xml::EXEMPLO,
            &verificada,
            true,
            &AmbiguidadesLote::default(),
        )
        .unwrap();
        assert_eq!((criada.pecas_cadastradas, criada.pendencias_identificacao), (0, 2));
        let total_pecas: i64 = c.query_row("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap();
        assert_eq!(total_pecas, 1, "nenhuma peça nova foi criada para itens duvidosos");
        let motivo_simb: String = c
            .query_row("SELECT motivo FROM xml_pendencia_identificacao WHERE codigo_fornecedor = '---'", [], |l| {
                l.get(0)
            })
            .unwrap();
        assert_eq!(motivo_simb, "codigo_so_de_simbolos");
        let (motivo_dup, cands): (String, String) = c
            .query_row(
                "SELECT motivo, candidatos_json FROM xml_pendencia_identificacao WHERE codigo_fornecedor = 'COD-NOVO-123'",
                [],
                |l| Ok((l.get(0)?, l.get(1)?)),
            )
            .unwrap();
        assert_eq!(motivo_dup, "possivel_duplicata_descricao");
        assert!(cands.contains(&existente), "candidata de 120 chars: {cands}");
    }

    /// Achado 1 (Crítico — Hydrogen) e Achado 7.1 (Dois fornecedores pelo mesmo GTIN):
    /// - item com custo == 0 (bonificação/brinde) cadastra com `preco_aberto = 1` sem abortar a NF-e;
    /// - resolver pendência com `valor_unitario == 0` também cadastra com `preco_aberto = 1`;
    /// - dois fornecedores distintos compartilhando o mesmo GTIN: descartar a 1ª e depois a 2ª nota limpa a peça sem zumbi.
    #[test]
    fn t111_h1_custo_zero_e_h7_dois_fornecedores_mesmo_gtin() {
        let (b, u) = base();
        let c = &b.conn;

        // H1a: bonificação (custo == 0) + item pago na mesma NF-e não aborta a transação!
        let mut ver = nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        ver.nota.itens = vec![
            ItemXml {
                cfop: "6910".into(),
                codigo: "BRINDE-01".into(),
                descricao: "ADESIVO PROMOCIONAL BONIFICACAO".into(),
                unidade: "UN".into(),
                quantidade: 1000,
                valor_produtos: 0,
                ..Default::default()
            },
            ItemXml {
                cfop: "6102".into(),
                codigo: "ITEM-PAGO-02".into(),
                descricao: "FILTRO DE COMBUSTIVEL NORMAL".into(),
                unidade: "UN".into(),
                quantidade: 1000,
                valor_produtos: 5000,
                ..Default::default()
            },
        ];
        let criada =
            criar_compra_com_opcoes(c, &b.dispositivo, &u, nfe_xml::EXEMPLO, &ver, true, &AmbiguidadesLote::default())
                .expect("H1: item de custo zero não pode derrubar a NF-e!");
        assert_eq!(criada.pecas_cadastradas, 2);
        let preco_aberto: i64 = c
            .query_row("SELECT preco_aberto FROM produto WHERE nome = 'ADESIVO PROMOCIONAL BONIFICACAO'", [], |l| {
                l.get(0)
            })
            .unwrap();
        assert_eq!(preco_aberto, 1, "H1: brinde sem custo nasce com preço na hora da venda");

        // H1b: resolver pendência com valor_unitario == 0 como "nova" funciona!
        let pend_id = crate::compras::pendencias::registrar_pendencia_xml(
            c,
            None,
            "11222333000181",
            "FORN TESTE",
            "35261011222333000181550010000123451000000014",
            "12345",
            "2026-10-08",
            &ItemXml {
                codigo: "X1".into(),
                descricao: "AMOSTRA GRATIS TESTE".into(),
                unidade: "UN".into(),
                quantidade: 1000,
                valor_produtos: 0,
                ..Default::default()
            },
            0,
            "codigo_fraco_sem_gtin",
            &[],
        )
        .unwrap();
        let res = crate::importar::resolver_pendencia(
            c,
            &b.dispositivo,
            &u,
            &crate::importar::ResolverPendencia {
                id: pend_id,
                acao: "nova".into(),
                produto_id: String::new(),
                ..Default::default()
            },
        )
        .expect("H1b: resolver pendência com valor_unitario == 0 não pode falhar!");
        let pa_pend: i64 =
            c.query_row("SELECT preco_aberto FROM produto WHERE id = ?1", [&res.produto_id], |l| l.get(0)).unwrap();
        assert_eq!(pa_pend, 1);

        // H7.1: Dois fornecedores distintos pelo mesmo GTIN; descarta 1ª e depois 2ª → limpa sem zumbi!
        let (b2, u2) = base();
        let c2 = &b2.conn;
        let mut ver_a = nfe_xml::ler_verificada(nfe_xml::EXEMPLO, crate::nfe_assinatura::Ancoras::padrao()).unwrap();
        ver_a.nota.chave = "35261011222333000181550010000000011000000011".into();
        ver_a.nota.emitente.documento = "11222333000181".into();
        ver_a.nota.itens = vec![ItemXml {
            cfop: "6102".into(),
            codigo: "A-100".into(),
            gtin: "7891234567895".into(),
            gtin_comercial: "7891234567895".into(),
            descricao: "ROLAMENTO COMPARTILHADO GTIN".into(),
            unidade: "UN".into(),
            quantidade: 1000,
            valor_produtos: 5000,
            ..Default::default()
        }];
        let ca = criar_compra_com_opcoes(
            c2,
            &b2.dispositivo,
            &u2,
            nfe_xml::EXEMPLO,
            &ver_a,
            true,
            &AmbiguidadesLote::default(),
        )
        .unwrap()
        .id;
        let mut ver_b = ver_a.clone();
        ver_b.nota.chave = "35261033444555000181550010000000021000000022".into();
        ver_b.nota.emitente.documento = "33444555000181".into();
        ver_b.nota.emitente.nome = "OUTRO FORNECEDOR LTDA".into();
        ver_b.nota.itens[0].codigo = "B-200".into();
        let cb = criar_compra_com_opcoes(
            c2,
            &b2.dispositivo,
            &u2,
            nfe_xml::EXEMPLO,
            &ver_b,
            true,
            &AmbiguidadesLote::default(),
        )
        .unwrap()
        .id;
        assert_eq!(c2.query_row::<i64, _, _>("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap(), 1);
        excluir_rascunho(c2, &b2.dispositivo, &u2, &ca).unwrap();
        assert_eq!(
            c2.query_row::<i64, _, _>("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap(),
            1,
            "peça preservada enquanto compra B está aberta"
        );
        excluir_rascunho(c2, &b2.dispositivo, &u2, &cb).unwrap();
        assert_eq!(
            c2.query_row::<i64, _, _>("SELECT COUNT(*) FROM produto", [], |l| l.get(0)).unwrap(),
            0,
            "H7.1: zumbi ficou no banco ao descartar a 2ª compra de outro fornecedor!"
        );
    }
}
