//! 016 T032 (D3, D4, D27, D29, D30): o lote das pendências de identificação do XML. Uma resolução em massa (as
//! certezas, as peças novas ou as escolhas), numa transação só (quem chama abre e fecha), que pode ser desfeita (T033).
//!
//! O pedido não leva a lista de ids: leva o filtro da triagem, as desmarcadas, os nomes editados, os descartes e as
//! ligações escolhidas (D30). O núcleo expande o filtro no estado que a impressão garante (D4): se qualquer coisa que
//! decidiu a triagem mudou, nada é gravado.
//!
//! Cada ação:
//! - **ligar:** o vínculo fornecedor+código com `JaLigado::Manter` (e1: nunca tira o código de outra peça) mais os
//!   GTINs do XML. A exceção é a R2: na escolha do `conflito_gtin_fornecedor`, a peça escolhida passa a ter o código
//!   (`PassarPeca`), com o "antes" gravado;
//! - **criar:** estoque zero, custo do XML com o lucro sugerido das tabelas (sem ele, ou sem custo, a peça fica sem
//!   preço de revenda), nome escolhido ou proposto e código da D9.
//! - **descartar:** a pendência fica `'descartada'` e lembrada (D27), com a auditoria `xml_pendencia.descartar`. O
//!   item da compra não é tocado.
//!
//! As exceções (I-7), escritas no item do lote: e1 o código já ligado a outra peça fica onde está; e2 o código
//! repetido ou ambíguo não é ligado; e5 sem código, só os GTINs; e6 "É outra peça" (a peça nova a partir de uma
//! escolha do código original) não liga o código original.
//!
//! 024 T011: a pendência resolvida sozinha, fora do assistente ([`resolver_uma`]), também é um lote, de um item só. As
//! regras dela são as do `importar`; aqui ela ganha o registro que o desfazer usa.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::catalogo::codigos::{self, JaLigado};
use crate::compras::nome_proposto;
use crate::compras::pendencias;
use crate::compras::triagem::{self, Caminho, Classificada, Destino, Filtro, PendenciaLida, SOZINHA};
use crate::dados::operacao_inteira;
use crate::erro::{Erro, Resultado};
use crate::{auditoria, gtin, importar, produtos, tempo, texto};

/// D4: o texto que a tela mostra quando a impressão mudou.
pub const TEXTO_MUDOU: &str = "Os cadastros mudaram desde a conferência. Confira de novo.";
/// D27: o motivo fixo do descarte pelo assistente (DP-13: o motor exige um motivo).
pub const MOTIVO_DESCARTE: &str = "Não é peça de revenda";

/// O pedido do lote (D30). A chave da operação vem pelo despacho.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PedidoLote {
    /// `certezas`, `novas` ou `escolhas`.
    pub tipo: String,
    pub filtro: Filtro,
    /// As linhas que quem usa desmarcou (certezas e novas).
    pub desmarcadas: Vec<String>,
    /// O nome editado de cada peça nova (sem nome, o proposto).
    pub nomes: HashMap<String, String>,
    /// As linhas descartadas ("Não é peça de revenda").
    pub descartes: Vec<String>,
    /// A peça escolhida de cada linha ("Já existe" nas novas; "É esta peça" nas escolhas).
    pub ligacoes: HashMap<String, String>,
    /// As linhas das escolhas que viram peça nova ("É outra peça").
    pub novas: Vec<String>,
    /// As linhas em que a peça escolhida está desativada e quem usa pediu "Reativar a peça" (contrato §4,
    /// `peca_desativada`, opção 1). O "antes" guarda o `ativo` para o desfazer (D5). A peça juntada não volta.
    pub reativar: Vec<String>,
    /// A impressão da triagem que quem usa conferiu.
    pub impressao: String,
}

impl PedidoLote {
    /// Confere o tipo e o que cabe nele, antes de pedir o gerente ou ler o banco (11/12, revisão 18, achado 8): o lote
    /// das certezas só liga as peças certas; descartar, escolher, criar ou reativar ficam com os outros lotes.
    pub fn conferir(&self) -> Resultado<()> {
        match self.tipo.as_str() {
            "certezas" => {
                if !self.descartes.is_empty()
                    || !self.ligacoes.is_empty()
                    || !self.novas.is_empty()
                    || !self.reativar.is_empty()
                {
                    return Err(Erro::campo(
                        "tipo",
                        "O lote das certezas só liga as peças certas. Para descartar, escolher ou criar peças, use os \
                         outros lotes.",
                    ));
                }
                Ok(())
            }
            "novas" | "escolhas" => Ok(()),
            _ => Err(Erro::campo("tipo", "Escolha o tipo do lote: certezas, novas ou escolhas.")),
        }
    }
}

/// O que o lote fez.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoteFeito {
    pub lote_id: String,
    pub tipo: String,
    pub ligadas: i64,
    pub criadas: i64,
    pub descartadas: i64,
    /// As peças criadas com preço em aberto, inclusive as que têm custo.
    pub pecas_criadas: Vec<String>,
    pub preco_aberto: i64,
    /// As irmãs fechadas junto (as pendências iguais de outras notas).
    pub irmas: i64,
    /// D11: os rascunhos de compra que tinham item sem decisão antes do lote e não têm nenhum depois.
    pub destravadas: i64,
    /// D11 (T2-3): delas, as que já podem ser lançadas (as outras esperam a autorização; o Fim as conta à parte).
    pub destravadas_prontas: i64,
}

/// Uma ação decidida para uma linha, antes de gravar.
#[derive(Debug, Clone)]
enum Acao {
    /// `motivo`: o da triagem de agora (só nas escolhas), gravado no `detalhe` do item (R1.26).
    Ligar {
        produto_id: String,
        caminho: &'static str,
        passar: bool,
        liga: bool,
        motivo: String,
    },
    Criar {
        nome: String,
        ligar_codigo: bool,
        motivo: String,
    },
    Descartar,
}

/// O erro de uma linha (D29): diz o que corrigir e em qual linha. Nunca "tente de novo".
fn problema_linha(id: &str, mensagem: impl Into<String>) -> Erro {
    Erro::campo(&format!("linha:{id}"), mensagem)
}

fn nome_da_peca(conn: &Connection, pid: &str) -> Resultado<Option<(String, bool)>> {
    Ok(conn
        .query_row("SELECT nome, ativo FROM produto WHERE id = ?1", [pid], |l| {
            Ok((l.get(0)?, l.get::<_, i64>(1)? != 0))
        })
        .optional()?)
}

/// O nome proposto da peça nova (D9): o resto, quando a descrição traz o código original grudado; senão a descrição.
pub fn nome_proposto(descricao: &str) -> String {
    match nome_proposto::separar_codigo_grudado(descricao) {
        Some(g) => g.resto.to_string(),
        None => texto::limpar(descricao),
    }
}

/// As linhas do lote e o que fazer com cada uma, conferidas contra a triagem de agora.
fn decidir_acoes(
    conn: &Connection,
    pedido: &PedidoLote,
    tri: &triagem::Triagem,
) -> Resultado<Vec<(Classificada, Acao)>> {
    let desmarcadas: BTreeSet<&str> = pedido.desmarcadas.iter().map(String::as_str).collect();
    let descartes: BTreeSet<&str> = pedido.descartes.iter().map(String::as_str).collect();
    let novas: BTreeSet<&str> = pedido.novas.iter().map(String::as_str).collect();
    let por_id: HashMap<&str, &Classificada> = tri.itens.iter().map(|c| (c.pendencia_id.as_str(), c)).collect();

    // As linhas citadas no pedido têm de estar na triagem (pendentes, no filtro). Uma que sumiu é mudança (D4).
    for id in pedido.descartes.iter().chain(pedido.ligacoes.keys()).chain(pedido.novas.iter()) {
        if !por_id.contains_key(id.as_str()) {
            return Err(Erro::campo("impressao", TEXTO_MUDOU));
        }
    }

    let mut saida = Vec::new();
    for c in &tri.itens {
        let id = c.pendencia_id.as_str();
        let acao = match (pedido.tipo.as_str(), &c.destino) {
            ("certezas", Destino::Certeza { produto_id, caminho }) => {
                if desmarcadas.contains(id) {
                    continue;
                }
                let caminho = match caminho {
                    Caminho::Gtin => "gtin",
                    Caminho::CodigoFornecedor => "codigo_fornecedor",
                };
                Acao::Ligar {
                    produto_id: produto_id.clone(),
                    caminho,
                    passar: false,
                    liga: true,
                    motivo: String::new(),
                }
            }
            ("novas", Destino::Nova) => {
                if desmarcadas.contains(id) {
                    continue;
                }
                if descartes.contains(id) {
                    Acao::Descartar
                } else if let Some(pid) = pedido.ligacoes.get(id) {
                    Acao::Ligar {
                        produto_id: pid.clone(),
                        caminho: "escolhida",
                        passar: false,
                        liga: true,
                        motivo: String::new(),
                    }
                } else {
                    Acao::Criar { nome: nome_pedido(pedido, c, conn)?, ligar_codigo: true, motivo: String::new() }
                }
            }
            ("escolhas", Destino::Escolha { motivo, candidatos }) => {
                // 11/12 (n13b_codigo_ambiguo_liga_a_peca…): vale o motivo da triagem de agora, o que o gerente viu. O gravado na pendência pode
                // ter ficado para trás (outra peça ganhou o mesmo código original depois da nota).
                if descartes.contains(id) {
                    Acao::Descartar
                } else if let Some(pid) = pedido.ligacoes.get(id) {
                    let (liga, modo) = ao_ligar(motivo, candidatos, pid);
                    Acao::Ligar {
                        produto_id: pid.clone(),
                        caminho: "escolhida",
                        passar: modo == JaLigado::PassarPeca,
                        liga,
                        motivo: motivo.clone(),
                    }
                } else if novas.contains(id) {
                    let liga = liga_ao_criar(motivo);
                    Acao::Criar { nome: nome_pedido(pedido, c, conn)?, ligar_codigo: liga, motivo: motivo.clone() }
                } else {
                    continue;
                }
            }
            (_, Destino::Gerente { .. }) if pedido.ligacoes.contains_key(id) || descartes.contains(id) => {
                return Err(problema_linha(
                    id,
                    "Esta linha está em disputa entre dois caixas. Escolha em Assistente de XML › \
                     Duplicatas › Diferenças entre caixas.",
                ));
            }
            ("certezas" | "novas" | "escolhas", _) => {
                // Uma linha citada no pedido que agora é de outro monte: a triagem mudou.
                if pedido.ligacoes.contains_key(id) || descartes.contains(id) || novas.contains(id) {
                    return Err(Erro::campo("impressao", TEXTO_MUDOU));
                }
                continue;
            }
            _ => return Err(Erro::campo("tipo", "Escolha o tipo do lote: certezas, novas ou escolhas.")),
        };
        saida.push((c.clone(), acao));
    }
    Ok(saida)
}

fn nome_pedido(pedido: &PedidoLote, c: &Classificada, conn: &Connection) -> Resultado<String> {
    let id = c.pendencia_id.as_str();
    let nome = match pedido.nomes.get(id) {
        Some(n) => texto::limpar(n),
        None => {
            let p = triagem::ler_pendencia(conn, id)?.ok_or_else(|| Erro::campo("impressao", TEXTO_MUDOU))?;
            nome_proposto(&p.descricao)
        }
    };
    if nome.is_empty() {
        return Err(problema_linha(id, "Escreva um nome para esta peça."));
    }
    if texto::tamanho(&nome) > 120 {
        return Err(problema_linha(id, "O nome da peça pode ter no máximo 120 letras."));
    }
    Ok(nome)
}

#[test]
fn mor16_conferir_duplicidade_entre_comercial_e_tributavel() {
    let a = Acao::Criar { nome: "Filtro".into(), ligar_codigo: false, motivo: String::new() };
    let b = Acao::Criar { nome: "Correia".into(), ligar_codigo: false, motivo: String::new() };
    let x = PendenciaLida { id: "a".into(), gtin_comercial: "036000291452".into(), ..Default::default() };
    let mut y = PendenciaLida { id: "b".into(), gtin_tributavel: "00036000291452".into(), ..Default::default() };
    assert!(recusar_duplicidade(&[(x.clone(), &a), (y.clone(), &b)]).is_err());
    let proprio = crate::nfe_xml::GtinXml {
        codigo: y.gtin_tributavel.clone(),
        origem: "cBarraTrib".into(),
        tipo: "tributavel".into(),
    };
    let z = PendenciaLida { gtins: vec![proprio], ..y.clone() };
    assert!(recusar_duplicidade(&[(x.clone(), &a), (z, &b)]).is_ok());
    y.gtin_tributavel = "96385074".into();
    assert!(recusar_duplicidade(&[(x, &a), (y, &b)]).is_ok());
}

#[test]
fn n19_par_independe_do_nome_quando_fornecedor_e_codigo_coincidem() {
    let a = Acao::Criar { nome: "Filtro".into(), ligar_codigo: false, motivo: String::new() };
    let b = Acao::Criar { nome: "Correia".into(), ligar_codigo: false, motivo: String::new() };
    let primeira = PendenciaLida {
        id: "a".into(),
        fornecedor_documento: "fornecedor A".into(),
        codigo_fornecedor: "PEC-01".into(),
        descricao: "Um filtro".into(),
        ..Default::default()
    };
    let mut segunda = PendenciaLida {
        id: "b".into(),
        codigo_fornecedor: "pec 01".into(),
        descricao: "Uma correia".into(),
        ..primeira.clone()
    };
    let erro = recusar_duplicidade(&[(primeira.clone(), &a), (segunda.clone(), &b)]).unwrap_err();
    assert_eq!(erro.nome_do_campo(), Some(r#"linhas:["b","a"]"#));
    segunda.fornecedor_documento = "fornecedor B".into();
    assert!(recusar_duplicidade(&[(primeira, &a), (segunda, &b)]).is_ok());
}

/// D29: duas peças novas do lote que parecem a mesma (o mesmo GTIN, o mesmo fornecedor+código ou a mesma descrição).
fn recusar_duplicidade(linhas: &[(PendenciaLida, &Acao)]) -> Resultado<()> {
    let mut vistos: HashMap<String, (&str, String)> = HashMap::new();
    for (p, acao) in linhas {
        let Acao::Criar { nome, .. } = acao else { continue };
        let mut chaves: Vec<String> = Vec::new();
        let lista = importar::codigos_da_busca(&p.gtins, "");
        for g in &lista {
            if gtin::gtin_valido(&g.gtin) {
                chaves.extend(g.chaves());
            }
        }
        for g in [&p.gtin_comercial, &p.gtin_tributavel] {
            if !lista.iter().any(|item| &item.gtin == g) && gtin::gtin_valido(g) {
                chaves.extend(crate::catalogo::codigos::chaves(g, "cEAN"));
            }
        }
        let compacto = texto::compactar(&p.codigo_fornecedor);
        if !compacto.is_empty() {
            chaves.push(format!("c:{}:{compacto}", p.fornecedor_documento));
        }
        let desc = texto::compactar(&p.descricao);
        if !desc.is_empty() {
            chaves.push(format!("d:{desc}"));
        }
        chaves.sort();
        chaves.dedup();
        for k in chaves {
            if let Some((outra, outro_nome)) = vistos.get(&k) {
                if *outra != p.id.as_str() {
                    // D29. A tela põe o foco nesta linha e sinaliza também a
                    // primeira. Os nomes podem ter mudado nas duas linhas.
                    return Err(Erro::campo(
                        &format!("linhas:{}", json!([p.id, outra])),
                        format!(
                            "Esta linha e a de {outro_nome} parecem a mesma peça. Desmarque uma ou escolha 'Já existe'."
                        ),
                    ));
                }
            }
            vistos.insert(k, (p.id.as_str(), nome.clone()));
        }
    }
    Ok(())
}

/// O "antes" de uma peça tocada (o desfazer devolve; D5).
fn antes_da_peca(conn: &Connection, pid: &str) -> Resultado<Value> {
    let linha: Option<(i64, String, String)> = conn
        .query_row("SELECT ativo, codigo_barras, atualizado_em FROM produto WHERE id = ?1", [pid], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?))
        })
        .optional()?;
    let mut stmt = conn.prepare_cached("SELECT id FROM produto_gtin WHERE produto_id = ?1 ORDER BY id")?;
    let gtins: Vec<String> = stmt.query_map([pid], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(match linha {
        Some((ativo, barras, atualizado)) => {
            json!({"ativo": ativo, "codigoBarras": barras, "atualizadoEm": atualizado, "gtins": gtins})
        }
        None => Value::Null,
    })
}

/// As pendências que apontam para a peça, em ordem: o retrato do "depois" que o desfazer compara para saber se outro
/// lote ou outra resolução usou a peça (exato, sem depender do relógio de segundos nem do relógio de outro caixa).
fn pendencias_da_peca(conn: &Connection, pid: &str) -> Resultado<Vec<String>> {
    let mut stmt =
        conn.prepare_cached("SELECT id FROM xml_pendencia_identificacao WHERE produto_id = ?1 ORDER BY id")?;
    let ids: Vec<String> = stmt.query_map([pid], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// O "antes" de um vínculo fornecedor+código (null: não existia).
fn antes_do_vinculo(conn: &Connection, fid: &str, compacto: &str) -> Resultado<Value> {
    let linha: Option<(String, String, i64, String)> = conn
        .query_row(
            "SELECT codigo, produto_id, fator, atualizado_em FROM produto_fornecedor
              WHERE fornecedor_id = ?1 AND codigo_compacto = ?2",
            params![fid, compacto],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)),
        )
        .optional()?;
    Ok(match linha {
        Some((codigo, pid, fator, atualizado)) => {
            json!({"codigo": codigo, "produtoId": pid, "fator": fator, "atualizadoEm": atualizado})
        }
        None => Value::Null,
    })
}

/// O fornecedor da pendência: o gravado, senão a pessoa pelo documento.
fn fornecedor(conn: &Connection, p: &PendenciaLida) -> Resultado<Option<String>> {
    Ok(match p.fornecedor_id.as_deref().filter(|f| !f.is_empty()) {
        Some(f) => Some(f.to_string()),
        None if !p.fornecedor_documento.is_empty() => importar::pessoa_existe(conn, &p.fornecedor_documento)?,
        None => None,
    })
}

/// Os motivos em que o código do fornecedor não é ligado (e2).
const CODIGO_NAO_LIGA: [&str; 4] = ["codigo_repetido", "codigo_ambiguo", "fornecedor_ambiguo", "codigo_de_outra_peca"];

/// "É esta peça", numa escolha: se o código do fornecedor é ligado e se ele passa de peça. Vale no lote e na aba (024 T119).
fn ao_ligar(motivo: &str, candidatos: &[String], pid: &str) -> (bool, JaLigado) {
    // R2: só na opção 1 do conflito GTIN × vínculo (a peça do GTIN) o código passa de peça.
    let passar = motivo == "conflito_gtin_fornecedor" && candidatos.first().is_some_and(|c| c == pid);
    (!CODIGO_NAO_LIGA.contains(&motivo), if passar { JaLigado::PassarPeca } else { JaLigado::Manter })
}

/// "É outra peça", numa escolha. e2 e e6: num código repetido ou compartilhado (o código do fornecedor é o código original de
/// outra peça), cadastra sem ligar o código; se vier de novo, pergunta outra vez.
fn liga_ao_criar(motivo: &str) -> bool {
    !CODIGO_NAO_LIGA.contains(&motivo) && motivo != triagem::MOTIVO_CODIGO_ORIGINAL
}

/// Aplica o lote. **Quem chama abre a transação** e a fecha depois de marcar a operação (D3).
pub fn aplicar(conn: &Connection, dispositivo: &str, usuario_id: &str, pedido: &PedidoLote) -> Resultado<LoteFeito> {
    pedido.conferir()?;
    // 1 e 2. A triagem de agora e a impressão (D4).
    let tri = triagem::triagem(conn, &pedido.filtro)?;
    if tri.impressao != pedido.impressao {
        return Err(Erro::campo("impressao", TEXTO_MUDOU));
    }
    // 3. As ações, linha a linha (D29).
    let acoes = decidir_acoes(conn, pedido, &tri)?;
    if acoes.is_empty() {
        return Err(Erro::validacao("Nenhuma linha marcada para este lote."));
    }
    let mut lidas: Vec<(PendenciaLida, &Acao)> = Vec::with_capacity(acoes.len());
    for (c, acao) in &acoes {
        let p = triagem::ler_pendencia(conn, &c.pendencia_id)?.ok_or_else(|| Erro::campo("impressao", TEXTO_MUDOU))?;
        if let Acao::Ligar { produto_id, .. } = acao {
            if importar::impedimento_da_peca(conn, produto_id)? == Some("servico") {
                return Err(problema_linha(&p.id, importar::motivo_legivel("servico")));
            }
            // 11/12 (revisão 18, achado 1): a peça apagada não volta, nem pela reativação (DP-42).
            if produtos::apagada(conn, produto_id)? {
                let nome = nome_da_peca(conn, produto_id)?.map(|(n, _)| n).unwrap_or_default();
                return Err(problema_linha(
                    &p.id,
                    format!("A peça \"{nome}\" foi apagada e não volta. Escolha outra."),
                ));
            }
            match nome_da_peca(conn, produto_id)? {
                None => return Err(problema_linha(&p.id, "A peça escolhida não existe mais. Escolha outra.")),
                Some((nome, false)) => {
                    // 11/12 (revisão Sonnet da T032, achado 4): a peça juntada não volta pela reativação (R13, DP-42):
                    // liga-se à peça que ficou.
                    let juntada = conn
                        .query_row("SELECT 1 FROM produto_juncao WHERE produto_id = ?1", [produto_id], |_| Ok(()))
                        .optional()?
                        .is_some();
                    if juntada {
                        return Err(problema_linha(
                            &p.id,
                            format!("A peça \"{nome}\" foi juntada com outra. Escolha a peça que ficou."),
                        ));
                    }
                    if !pedido.reativar.contains(&p.id) {
                        return Err(problema_linha(
                            &p.id,
                            format!("A peça \"{nome}\" está desativada. Reative a peça ou escolha outra."),
                        ));
                    }
                }
                Some(_) => {}
            }
        }
        lidas.push((p, acao));
    }
    // 4. A duplicidade interna das peças novas (D29).
    recusar_duplicidade(&lidas)?;

    // D11: os rascunhos com item sem decisão antes do lote (as destravadas são os que deixam de ter).
    let travadas_antes = crate::compras::rascunhos_com_item_sem_decisao(conn)?;

    // 5. O lote.
    let lote_id = abrir_lote(conn, &pedido.tipo, usuario_id, dispositivo)?;

    // 6 a 9. As ações, o "antes", as pendências.
    let mut antes_pecas: BTreeMap<String, Value> = BTreeMap::new();
    let mut antes_vinculos: BTreeMap<String, Value> = BTreeMap::new();
    let mut criadas: Vec<String> = Vec::new();
    let mut pendencias_do_lote: Vec<String> = Vec::new();
    let (mut ligadas, mut descartadas, mut irmas, mut preco_aberto) = (0i64, 0i64, 0i64, 0i64);
    let do_lote: BTreeSet<&str> = lidas.iter().map(|(p, _)| p.id.as_str()).collect();
    for (ordem, (p, acao)) in lidas.iter().enumerate() {
        let fid = fornecedor(conn, p)?;
        let compacto = texto::compactar(&p.codigo_fornecedor);
        let (acao_txt, produto_id, caminho, resultado, detalhe): (&str, Option<String>, &str, String, String) =
            match acao {
                Acao::Descartar => {
                    pendencias::descartar_no_lote(
                        conn,
                        dispositivo,
                        usuario_id,
                        &p.id,
                        MOTIVO_DESCARTE,
                        Some(&lote_id),
                    )?;
                    descartadas += 1;
                    ("descartar", None, "descartada", "descartada".into(), String::new())
                }
                Acao::Ligar { produto_id, caminho, passar, liga, motivo } => {
                    let pid = crate::estoque::raiz(conn, produto_id)?;
                    antes_pecas.entry(pid.clone()).or_insert(antes_da_peca(conn, &pid)?);
                    // 11/12 (revisão Sonnet da T032, achado 4; contrato §4): "Reativar a peça" a devolve à busca e à
                    // venda, com o histórico dela; o "antes" acima já guardou o `ativo` para o desfazer (D5, N-28).
                    let reativada =
                        pedido.reativar.contains(&p.id) && produtos::reativar(conn, &pid, usuario_id, dispositivo)?;
                    let resultado = ligar_codigo(
                        conn,
                        fid.as_deref(),
                        p,
                        &pid,
                        if *passar { JaLigado::PassarPeca } else { JaLigado::Manter },
                        &mut antes_vinculos,
                        *liga,
                    )?;
                    if p.motivo != "gtin_ambiguo" && motivo != "gtin_ambiguo" {
                        gravar_gtins(conn, p, &pid)?;
                    }
                    // 11/12 (revisão Sonnet da T032, achado 3; R1.23, N-17): o lote e cada peça. A peça ligada
                    // também fica com o registro no Histórico dela, como no fluxo de antes ("associada").
                    auditoria::registrar(
                        conn,
                        dispositivo,
                        Some(usuario_id),
                        "produto.importar",
                        "produto",
                        &pid,
                        &[format!(
                            "Pendência XML resolvida (ligada pelo lote) · fornecedor {} · código {} · {resultado}{}",
                            p.fornecedor_documento,
                            if p.codigo_fornecedor.is_empty() { "—" } else { &p.codigo_fornecedor },
                            if reativada { " · peça reativada pelo lote" } else { "" }
                        )],
                    )?;
                    ligadas += 1;
                    ("ligar", Some(pid), *caminho, resultado, motivo.clone())
                }
                Acao::Criar { nome, ligar_codigo: liga, motivo } => {
                    let (pid, aberto) = criar_peca(conn, dispositivo, usuario_id, p, nome, motivo)?;
                    if aberto {
                        preco_aberto += 1;
                    }
                    let resultado =
                        ligar_codigo(conn, fid.as_deref(), p, &pid, JaLigado::Manter, &mut antes_vinculos, *liga)?;
                    criadas.push(pid.clone());
                    ("criar", Some(pid), "nova", resultado, motivo.clone())
                }
            };
        conn.execute(
            SQL_NOVO_ITEM,
            params![lote_id, ordem as i64, p.id, acao_txt, produto_id, caminho, resultado, detalhe],
        )?;
        pendencias_do_lote.push(p.id.clone());
        if let Some(pid) = &produto_id {
            pendencias::marcar_resolvida_no_lote(conn, &p.id, pid, &lote_id, acao_txt, usuario_id, dispositivo)?;
            if let Some(f) = &fid {
                if !compacto.is_empty() {
                    let fechadas = pendencias::resolver_irmas_no_lote(
                        conn,
                        f,
                        &p.codigo_fornecedor,
                        &p.descricao,
                        pid,
                        &lote_id,
                        usuario_id,
                        dispositivo,
                        &do_lote,
                    )?;
                    irmas += fechadas.len() as i64;
                    pendencias_do_lote.extend(fechadas);
                }
            }
        }
        // Nos outros caixas, cada peça é uma mudança, com os preços e a ligação dela: aparece inteira ou não aparece, e a
        // que não puder entrar lá não segura as outras do lote.
        operacao_inteira::separar_inteira(conn)?;
    }

    // 11. As notas destravadas (D11), pela mesma regra da coluna "pendentes" e do filtro "Prontas para lançar".
    let travadas_depois = crate::compras::rascunhos_com_item_sem_decisao(conn)?;
    let destravadas: Vec<String> = travadas_antes.difference(&travadas_depois).cloned().collect();
    let destravadas_prontas = crate::compras::prontas_entre(conn, &destravadas)?;
    // 8. O registro que o desfazer usa.
    let mais = ("destravadas", json!(destravadas));
    gravar_registro(conn, &lote_id, &antes_pecas, &antes_vinculos, &criadas, &pendencias_do_lote, mais)?;

    // 10. A auditoria do lote.
    let criadas_n = criadas.len() as i64;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "xml_lote.aplicar",
        "xml_lote",
        &lote_id,
        &[format!(
            "Lote de {}: {ligadas} ligada(s), {criadas_n} peça(s) nova(s), {descartadas} descartada(s), {irmas} igual(is) \
             de outras notas",
            pedido.tipo
        )],
    )?;
    Ok(LoteFeito {
        lote_id,
        tipo: pedido.tipo.clone(),
        ligadas,
        criadas: criadas_n,
        descartadas,
        pecas_criadas: criadas,
        preco_aberto,
        irmas,
        destravadas: destravadas.len() as i64,
        destravadas_prontas,
    })
}

fn abrir_lote(conn: &Connection, tipo: &str, usuario_id: &str, dispositivo: &str) -> Resultado<String> {
    let lote_id = tempo::novo_id();
    conn.execute(
        "INSERT INTO xml_lote (id, tipo, usuario, dispositivo, quando) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![lote_id, tipo, usuario_id, dispositivo, tempo::agora()],
    )?;
    Ok(lote_id)
}

const SQL_NOVO_ITEM: &str =
    "INSERT INTO xml_lote_item (lote_id, ordem, pendencia_id, acao, produto_id, caminho, resultado, detalhe)
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";

/// Grava no lote o "antes", o "depois" (o estado em que ele deixou as peças e os vínculos: o desfazer recusa se algo
/// mudou depois, I-5), as peças criadas e as pendências. `mais`: o que só um dos dois caminhos guarda.
fn gravar_registro(
    conn: &Connection,
    lote_id: &str,
    antes_pecas: &BTreeMap<String, Value>,
    antes_vinculos: &BTreeMap<String, Value>,
    criadas: &[String],
    pendencias_do_lote: &[String],
    mais: (&str, Value),
) -> Resultado<()> {
    let mut depois_pecas: BTreeMap<&str, Value> = BTreeMap::new();
    for pid in antes_pecas.keys().chain(criadas) {
        let mut depois = antes_da_peca(conn, pid)?;
        if let Some(o) = depois.as_object_mut() {
            o.insert("pendencias".into(), json!(pendencias_da_peca(conn, pid)?));
        }
        depois_pecas.insert(pid, depois);
    }
    let mut depois_vinculos: BTreeMap<&str, Value> = BTreeMap::new();
    for chave in antes_vinculos.keys() {
        let (fid, compacto) = chave.split_once('\t').unwrap_or((chave.as_str(), ""));
        depois_vinculos.insert(chave, antes_do_vinculo(conn, fid, compacto)?);
    }
    let mut antes = json!({
        "pecas": antes_pecas,
        "vinculos": antes_vinculos,
        "depoisPecas": depois_pecas,
        "depoisVinculos": depois_vinculos,
    });
    antes[mais.0] = mais.1;
    conn.execute(
        "UPDATE xml_lote SET antes_json = ?2, pecas_criadas_json = ?3, pendencias_json = ?4 WHERE id = ?1",
        params![lote_id, antes.to_string(), json!(criadas).to_string(), json!(pendencias_do_lote).to_string()],
    )?;
    Ok(())
}

/// 024 T119: a pendência que a pessoa abriu na importação: os dados do XML e, do cadastro de agora, por que ela espera, as
/// peças parecidas e com que dados a peça nova nasceria. `None`: ela não espera mais.
pub fn abrir_uma(conn: &Connection, id: &str) -> Resultado<Option<PendenciaAberta>> {
    let Some(mut dados) = importar::pendencias_abertas(conn, Some(id))?.pop() else { return Ok(None) };
    let Some(p) = triagem::ler_pendencia(conn, id)? else { return Ok(None) };
    let (destino, impressao) = triagem::de_agora(conn, &p)?;
    // O motivo e as candidatas gravados são os do dia da nota.
    dados.motivo = if let Destino::Escolha { motivo, .. } = &destino { motivo.clone() } else { String::new() };
    dados.motivo_texto = importar::motivo_legivel(&dados.motivo).to_string();
    dados.candidatos =
        destino.pecas().iter().filter_map(|c| importar::candidata(conn, c).transpose()).collect::<Result<_, _>>()?;
    let reserva = if p.gtin_comercial.is_empty() { &p.gtin_tributavel } else { &p.gtin_comercial };
    let proposta = Proposta {
        nome: nome_proposto(&p.descricao),
        codigo_fornecedor: p.codigo_fornecedor.trim().to_string(),
        codigo_barras: if p.motivo == "gtin_ambiguo" || dados.motivo == "gtin_ambiguo" {
            String::new()
        } else if crate::catalogo::codigos::pode_ser_principal(reserva, &importar::gtins_para_ficha(&p.gtins, reserva))
        {
            importar::barras_propostas(conn, reserva)?
        } else {
            String::new()
        },
        unidade: crate::unidades::de_fora(&dados.unidade),
    };
    Ok(Some(PendenciaAberta { dados, destino: triagem::nome_do_destino(&destino), proposta, impressao }))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendenciaAberta {
    #[serde(flatten)]
    pub dados: importar::PendenciaXml,
    pub destino: &'static str,
    /// Devolvida sem mudar, é o mesmo que cadastrar sem corrigir nada.
    pub proposta: Proposta,
    /// Vai junto da decisão: se os cadastros mudaram desde então, ela não vale.
    pub impressao: String,
}

/// Como a peça nova nasce do XML.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Proposta {
    pub nome: String,
    pub codigo_fornecedor: String,
    pub codigo_barras: String,
    pub unidade: String,
}

/// O que a decisão faz com o código do fornecedor: o mesmo que no lote do assistente (024 T119).
fn regra_do_codigo(p: &PendenciaLida, destino: &Destino, d: &importar::ResolverPendencia) -> importar::RegraDoCodigo {
    let pid = d.produto_id.trim();
    let da_nota = texto::compactar(&p.codigo_fornecedor);
    let corrigido = texto::compactar(&importar::codigo_para_ligar(d, &p.codigo_fornecedor)) != da_nota;
    let recusa_o_de_outra = d.acao.trim() != "ligar" && corrigido;
    let (liga, ja_ligado) = match destino {
        // O código que a pessoa escreveu no lugar do da nota é o que ela quer ligar.
        _ if recusa_o_de_outra => (true, JaLigado::Manter),
        Destino::Escolha { motivo, candidatos } if d.acao.trim() == "ligar" => ao_ligar(motivo, candidatos, pid),
        Destino::Escolha { motivo, .. } => (liga_ao_criar(motivo), JaLigado::Manter),
        // "Não é a peça que o Rustinho achou, é esta": o código passa para ela.
        Destino::Certeza { produto_id, .. } if d.acao.trim() == "ligar" && produto_id != pid => {
            (true, JaLigado::PassarPeca)
        }
        _ => (true, JaLigado::Manter),
    };
    importar::RegraDoCodigo { liga, ja_ligado, recusa_o_de_outra }
}

/// 024 T011: resolve uma pendência (ligar, peça nova ou descartar, com as mensagens do `importar`) como um lote de um item,
/// para o "Desfazer" valer para ela. O lote é do tipo `escolhas`: os avisos do Início falam só dos lotes do assistente
/// (`certezas` e `novas`), e uma resolução dessas não esconde o último deles. **Quem chama abre a transação** e a fecha
/// depois de marcar a operação.
pub fn resolver_uma(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    d: &importar::ResolverPendencia,
) -> Resultado<importar::PendenciaResolvida> {
    let pedida = d.acao.trim();
    // O que ela pode mudar, como está agora. A pendência que não existe, o `importar` recusa.
    let p = triagem::ler_pendencia(conn, &d.id)?.unwrap_or_default();
    let (destino, impressao) = triagem::de_agora(conn, &p)?;
    if p.situacao == "pendente" && !d.impressao.is_empty() && d.impressao != impressao {
        return Err(Erro::campo("impressao", TEXTO_MUDOU));
    }
    // Quem mandou a impressão viu a triagem de agora: a decisão vale como a mesma no assistente.
    let codigo = (!d.impressao.is_empty()).then(|| regra_do_codigo(&p, &destino, d));
    let liga = codigo.is_none_or(|c| c.liga);
    let (codigo_da_nota, gtins_da_nota) = pendencias::identificacao(conn, &d.id)?.unwrap_or_default();
    let compacto = texto::compactar(&importar::codigo_para_ligar(d, &p.codigo_fornecedor));
    let fid = fornecedor(conn, &p)?.filter(|_| pedida != "descartar" && liga && !compacto.is_empty());
    let mut antes_vinculos: BTreeMap<String, Value> = BTreeMap::new();
    if let Some(fid) = &fid {
        antes_vinculos.insert(format!("{fid}\t{compacto}"), antes_do_vinculo(conn, fid, &compacto)?);
    }
    let mut antes_pecas: BTreeMap<String, Value> = BTreeMap::new();
    if pedida == "ligar" {
        let pid = d.produto_id.trim();
        antes_pecas.insert(pid.to_string(), antes_da_peca(conn, pid)?);
    }

    let lote_id = abrir_lote(conn, "escolhas", usuario_id, dispositivo)?;
    let gtin_ambiguo =
        p.motivo == "gtin_ambiguo" || matches!(&destino, Destino::Escolha { motivo, .. } if motivo == "gtin_ambiguo");
    let no_lote = importar::NoLote { id: &lote_id, codigo, gtin_ambiguo };
    let mut feita = importar::resolver_no_lote(conn, dispositivo, usuario_id, d, Some(&no_lote))?;

    let pid = feita.produto_id.as_str();
    let (acao, caminho) = match pedida {
        "descartar" => ("descartar", "descartada"),
        "ligar" => ("ligar", "escolhida"),
        _ => ("criar", "nova"),
    };
    let mut saiu_de = String::new();
    let resultado = match &fid {
        _ if acao == "descartar" => "descartada".to_string(),
        _ if compacto.is_empty() => "sem_codigo".into(),
        _ if !liga => "codigo_nao_ligado".into(),
        None => "sem_fornecedor".into(),
        Some(fid) => {
            let era_de = antes_vinculos.values().next().map(|v| txt(v, "produtoId")).unwrap_or_default();
            let gravou = era_de != txt(&antes_do_vinculo(conn, fid, &compacto)?, "produtoId");
            if gravou && !era_de.is_empty() {
                saiu_de = importar::candidata(conn, &era_de)?.map(|c| c.nome).unwrap_or_default();
            }
            resultado_da_ligacao(conn, fid, &compacto, pid, gravou)?
        }
    };
    let da_peca = (!pid.is_empty()).then_some(pid);
    conn.execute(SQL_NOVO_ITEM, params![lote_id, 0, d.id, acao, da_peca, caminho, resultado, SOZINHA])?;
    let criadas: Vec<String> = if acao == "criar" { vec![pid.to_string()] } else { Vec::new() };
    let do_lote = pendencias::do_lote(conn, &lote_id)?;
    let nota = json!({ &d.id: { "codigo": codigo_da_nota, "gtins": gtins_da_nota, "ligado": compacto } });
    gravar_registro(conn, &lote_id, &antes_pecas, &antes_vinculos, &criadas, &do_lote, ("daNota", nota))?;
    feita.ligacao = resultado;
    feita.saiu_de = saiu_de;
    Ok(feita)
}

/// Liga o código do fornecedor à peça, guardando o "antes". Devolve o resultado do item (I-7).
fn ligar_codigo(
    conn: &Connection,
    fid: Option<&str>,
    p: &PendenciaLida,
    pid: &str,
    modo: JaLigado,
    antes: &mut BTreeMap<String, Value>,
    liga: bool,
) -> Resultado<String> {
    let compacto = texto::compactar(&p.codigo_fornecedor);
    if compacto.is_empty() {
        return Ok("sem_codigo".into()); // e5
    }
    let Some(fid) = fid else {
        return Ok("sem_fornecedor".into());
    };
    // 11/12 (revisão Sonnet da T032, achado 1): a decisão chega em `liga`, tirada da triagem de agora. O motivo
    // gravado na pendência não é autoridade (I-7, D1 da T031): pode ter ficado para trás nas duas direções.
    if !liga {
        return Ok("codigo_nao_ligado".into()); // e2 e e6
    }
    if codigos::fornecedor_em_disputa(conn, fid, &compacto)?.is_some() {
        return Ok("em_disputa".into());
    }
    let chave = format!("{fid}\t{compacto}");
    if let std::collections::btree_map::Entry::Vacant(v) = antes.entry(chave) {
        v.insert(antes_do_vinculo(conn, fid, &compacto)?);
    }
    let gravou = codigos::vincular_fornecedor(conn, fid, p.codigo_fornecedor.trim(), pid, 1000, modo)?;
    produtos::atualizar_indice_busca(conn, pid)?;
    resultado_da_ligacao(conn, fid, &compacto, pid, gravou)
}

fn resultado_da_ligacao(conn: &Connection, fid: &str, compacto: &str, pid: &str, gravou: bool) -> Resultado<String> {
    if gravou {
        return Ok("ligado".into());
    }
    // e1: o código já estava ligado (à mesma peça, ou a outra, que fica). Pelo ponto único (R12): a chave em
    // disputa conta como não ligada (o gerente escolhe nas Diferenças).
    let atual = codigos::vinculo_do_fornecedor(conn, fid, compacto)?.map(|(peca, _)| peca);
    Ok(match atual {
        Some(a) if a == pid => "ja_ligado".into(),
        Some(_) => "codigo_de_outra_peca".into(),
        None => "nao_ligado".into(),
    })
}

/// Os GTINs do XML na peça (os de outra peça ficam onde estão).
fn gravar_gtins(conn: &Connection, p: &PendenciaLida, pid: &str) -> Resultado<()> {
    let reserva =
        [&p.gtin_comercial, &p.gtin_tributavel].into_iter().find(|g| !g.is_empty()).cloned().unwrap_or_default();
    let fichas = importar::gtins_para_ficha(&p.gtins, &reserva);
    produtos::registrar_gtins_xml(conn, pid, &fichas)?;
    Ok(())
}

/// A peça nova da pendência (D8, D9): a ficha do XML, o nome do pedido e o código original grudado.
fn criar_peca(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    p: &PendenciaLida,
    nome: &str,
    motivo: &str,
) -> Resultado<(String, bool)> {
    let x: (String, String, String, i64, String, i64) = conn.query_row(
        "SELECT unidade, ncm, cest, origem_fiscal, cst_pis, valor_unitario FROM xml_pendencia_identificacao WHERE id = ?1",
        [&p.id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)),
    )?;
    let dados = importar::DadosDoXml {
        unidade: &x.0,
        ncm: &x.1,
        cest: &x.2,
        origem_fiscal: x.3,
        cst_pis: &x.4,
        valor_unitario: x.5,
        venda_da_loja: importar::venda_da_loja(&p.fornecedor_documento, &p.fornecedor_nome),
    };
    let (reserva, gtins) = if p.motivo == "gtin_ambiguo" || motivo == "gtin_ambiguo" {
        ("", Vec::new())
    } else {
        let g = if p.gtin_comercial.is_empty() { &p.gtin_tributavel } else { &p.gtin_comercial };
        (g.as_str(), importar::gtins_para_ficha(&p.gtins, g))
    };
    let mut f = importar::ficha_do_xml(conn, importar::nome_do_xml(nome), &dados, reserva, &gtins)?;
    if let Some(g) = nome_proposto::separar_codigo_grudado(&p.descricao) {
        f.codigo_original = g.codigo.to_string();
    }
    let aberto = f.preco_aberto;
    let pid = importar::salvar_peca_do_xml(conn, dispositivo, usuario_id, f)?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "produto.importar",
        "produto",
        &pid,
        &[format!(
            "Pendência XML resolvida (peça nova, pelo lote) · fornecedor {} · código {}",
            p.fornecedor_documento,
            if p.codigo_fornecedor.is_empty() { "—" } else { &p.codigo_fornecedor }
        )],
    )?;
    Ok((pid, aberto))
}

/// Um lote, como a lista "Ver o que foi feito" mostra (D25).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoteResumo {
    pub id: String,
    pub tipo: String,
    pub usuario: String,
    pub quando: String,
    pub estado: String,
    pub itens: i64,
    /// 024 T011: a pendência resolvida sozinha, fora do assistente.
    pub sozinha: bool,
}

/// D25: os lotes deste computador, do mais novo para o mais antigo. 024 T011: os do assistente primeiro. As pendências
/// resolvidas sozinhas podem ser muitas e vêm todas depois deles.
pub fn listar(conn: &Connection) -> Resultado<Vec<LoteResumo>> {
    let mut stmt = conn.prepare(&format!(
        "SELECT l.id, l.tipo, COALESCE(u.nome, l.usuario), l.quando, l.estado,
                (SELECT COUNT(*) FROM xml_lote_item i WHERE i.lote_id = l.id),
                EXISTS(SELECT 1 FROM xml_lote_item i WHERE i.lote_id = l.id AND i.detalhe = '{SOZINHA}') AS sozinha
           FROM xml_lote l LEFT JOIN usuario u ON u.id = l.usuario
          ORDER BY sozinha, l.quando DESC, l.id DESC",
    ))?;
    let v = stmt
        .query_map([], |l| {
            Ok(LoteResumo {
                id: l.get(0)?,
                tipo: l.get(1)?,
                usuario: l.get(2)?,
                quando: l.get(3)?,
                estado: l.get(4)?,
                itens: l.get(5)?,
                sozinha: l.get(6)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

/// Um item do lote (D25): o XML, a peça e o caminho.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoteItem {
    pub pendencia_id: String,
    pub acao: String,
    pub caminho: String,
    pub resultado: String,
    /// O motivo da triagem que decidiu a linha (R1.26): diz qual frase da exceção mostrar. [`SOZINHA`]: não houve triagem.
    pub detalhe: String,
    pub descricao: String,
    pub fornecedor: String,
    pub codigo_fornecedor: String,
    pub produto_id: Option<String>,
    pub produto_nome: String,
}

/// D25: os itens de um lote, na ordem.
pub fn itens(conn: &Connection, lote_id: &str) -> Resultado<Vec<LoteItem>> {
    let mut stmt = conn.prepare(
        "SELECT i.pendencia_id, i.acao, i.caminho, i.resultado, COALESCE(i.detalhe, ''), COALESCE(x.descricao, ''),
                COALESCE(NULLIF(x.fornecedor_nome, ''), x.fornecedor_documento, ''), COALESCE(x.codigo_fornecedor, ''),
                i.produto_id, COALESCE(p.nome, '')
           FROM xml_lote_item i
           LEFT JOIN xml_pendencia_identificacao x ON x.id = i.pendencia_id
           LEFT JOIN produto p ON p.id = i.produto_id
          WHERE i.lote_id = ?1
          ORDER BY i.ordem",
    )?;
    let v = stmt
        .query_map([lote_id], |l| {
            Ok(LoteItem {
                pendencia_id: l.get(0)?,
                acao: l.get(1)?,
                caminho: l.get(2)?,
                resultado: l.get(3)?,
                detalhe: l.get(4)?,
                descricao: l.get(5)?,
                fornecedor: l.get(6)?,
                codigo_fornecedor: l.get(7)?,
                produto_id: l.get(8)?,
                produto_nome: l.get(9)?,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(v)
}

// ------------------------------------------------------------- o desfazer (T033)

/// O que o desfazer fez (D5, R1.25). `ja_desfeito`: o lote já estava desfeito e nada mudou (idempotente, N-30).
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoteDesfeito {
    pub lote_id: String,
    pub ja_desfeito: bool,
    /// Quem desfez e quando (contrato §6: "Desfeito por <nome> em <dia> às <hora>.").
    pub desfeito_por: String,
    pub desfeito_em: String,
    /// As peças criadas pelo lote apagadas (um caixa só) ou desativadas (vários caixas).
    pub pecas_apagadas: i64,
    pub pecas_desativadas: i64,
    /// As ligações (vínculo fornecedor+código) devolvidas ao "antes".
    pub ligacoes: i64,
    /// As pendências que voltaram a `'pendente'` (inclusive as irmãs e as descartadas).
    pub pendencias: i64,
    /// Os itens de compra em rascunho que voltaram a "sem decisão".
    pub itens_de_compra: i64,
}

/// O começo da frase de quando o lote não pode mais ser desfeito (contrato §6).
fn nao_da(nome: &str, porque: &str) -> Erro {
    Erro::validacao(format!("Não dá mais para desfazer: a peça {nome} já {porque}"))
}

/// O lote tem descarte? (o desfazer dele pede o gerente, como o lote pediu; D5, N-30.)
pub fn lote_tem_descarte(conn: &Connection, lote_id: &str) -> Resultado<bool> {
    Ok(conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM xml_lote_item WHERE lote_id = ?1 AND acao = 'descartar')",
        [lote_id],
        |l| l.get(0),
    )?)
}

/// Um texto do "antes" (JSON), ou vazio.
fn txt(v: &Value, campo: &str) -> String {
    v.get(campo).and_then(Value::as_str).unwrap_or_default().to_string()
}

/// I-5: o que impede o desfazer em uma peça do lote, depois de `quando` (a peça criada pelo lote: qualquer uso). O
/// "depois" é o estado em que o lote deixou a peça: qualquer diferença é mudança feita fora do lote ou por outro.
/// `guardados`: o estado dos trabalhos guardados para continuar, lido uma vez por lote (revisão 22, achado 2).
fn conferir_peca(
    conn: &Connection,
    quando: &str,
    pid: &str,
    criada: bool,
    depois: &Value,
    guardados: &Guardados,
) -> Resultado<()> {
    let Some((nome, atualizado, ativo, barras)): Option<(String, String, i64, String)> = conn
        .query_row("SELECT nome, atualizado_em, ativo, codigo_barras FROM produto WHERE id = ?1", [pid], |l| {
            Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))
        })
        .optional()?
    else {
        return Err(Erro::validacao("Não dá mais para desfazer: uma peça deste lote não existe mais."));
    };
    let nome = format!("\"{nome}\"");
    let uso = |sql: &str| -> Resultado<bool> {
        Ok(conn.query_row(sql, params![pid, quando, criada], |l| l.get::<_, bool>(0))?)
    };
    // As vendas, as devoluções, as ordens de serviço e as encomendas.
    for sql in [
        "SELECT EXISTS(SELECT 1 FROM venda_item i JOIN venda v ON v.id = i.venda_id
                        WHERE i.produto_id = ?1 AND (?3 OR v.criado_em >= ?2))",
        "SELECT EXISTS(SELECT 1 FROM devolucao_item i JOIN devolucao d ON d.id = i.devolucao_id
                        WHERE i.produto_id = ?1 AND (?3 OR d.criado_em >= ?2))",
        "SELECT EXISTS(SELECT 1 FROM ordem_servico_item i JOIN ordem_servico o ON o.id = i.ordem_id
                        WHERE i.produto_id = ?1 AND (?3 OR o.atualizado_em >= ?2))",
        "SELECT EXISTS(SELECT 1 FROM encomenda WHERE produto_id = ?1 AND (?3 OR atualizado_em >= ?2 OR criado_em >= ?2))",
    ] {
        if uso(sql)? {
            return Err(nao_da(&nome, "foi vendida."));
        }
    }
    if uso("SELECT EXISTS(SELECT 1 FROM compra_item i JOIN compra c ON c.id = i.compra_id
                        WHERE i.produto_id = ?1 AND c.situacao IN ('lancada', 'estornada')
                          AND (?3 OR COALESCE(c.lancada_em, '') >= ?2))")?
    {
        return Err(nao_da(&nome, "entrou numa compra lançada."));
    }
    if uso("SELECT EXISTS(SELECT 1 FROM estoque_movimento WHERE produto_id = ?1 AND (?3 OR criado_em >= ?2))")? {
        return Err(nao_da(&nome, "teve o estoque mudado."));
    }
    if uso("SELECT EXISTS(SELECT 1 FROM produto_juncao
                        WHERE (produto_id = ?1 OR para_id = ?1) AND (?3 OR em >= ?2))")?
    {
        return Err(nao_da(&nome, "foi juntada com outra."));
    }
    // D-T033-guardado (revisão 19, D6): a peça criada que está numa venda, OS ou compra guardada para continuar (como
    // na T075). Apagá-la deixaria o trabalho guardado apontando para uma peça que não existe mais.
    if criada && guardados.citam(pid) {
        return Err(nao_da(&nome, "está numa venda, OS ou compra guardada para continuar."));
    }
    // A peça alterada: o código antigo, a auditoria de alteração ou de compra, e o "depois" do lote (a data de
    // alteração, o `ativo`, o código de barras e os GTINs).
    let alterada =
        uso("SELECT EXISTS(SELECT 1 FROM produto_codigo_antigo WHERE produto_id = ?1 AND (?3 OR trocado_em >= ?2))")?
            || uso("SELECT EXISTS(SELECT 1 FROM auditoria
                            WHERE entidade = 'produto' AND entidade_id = ?1
                              AND acao IN ('produto.alterar', 'compra.entrada', 'compra.estornar')
                              AND (?3 OR quando >= ?2))")?
            || atualizado != txt(depois, "atualizadoEm")
            || Some(ativo) != depois.get("ativo").and_then(Value::as_i64)
            || barras != txt(depois, "codigoBarras")
            || gtins_da_peca(conn, pid)? != lista(depois.get("gtins"));
    if alterada {
        return Err(nao_da(&nome, "foi alterada depois."));
    }
    // A peça usada por outro lote ou por outra resolução: uma pendência que aponta para ela e não estava no retrato do
    // "depois" (11/12: a comparação por `resolvido_em >= quando` contava, no mesmo segundo, o lote anterior).
    let no_retrato = lista(depois.get("pendencias"));
    if pendencias_da_peca(conn, pid)?.iter().any(|id| !no_retrato.contains(id)) {
        return Err(nao_da(&nome, "foi usada por outro lote."));
    }
    Ok(())
}

/// Revisão 22 (achado 2, E-07): o estado dos trabalhos guardados (venda, OS, compra), lido uma vez por lote. A pergunta
/// é a de antes (o texto de algum deles contém o id da peça?), mas sem percorrer todos os textos a cada peça: o id
/// (UUID, 36 letras de `0-9a-f` e `-`) só aparece dentro de um trecho feito dessas letras, então basta comparar com os
/// trechos de 36 letras e procurar dentro dos maiores. Um id de outro formato é procurado como antes, texto a texto.
pub(crate) struct Guardados {
    textos: Vec<String>,
    trechos: std::collections::HashSet<String>,
    maiores: Vec<String>,
}

const TAMANHO_DO_ID: usize = 36;

fn letra_de_id(c: char) -> bool {
    c.is_ascii_hexdigit() || c == '-'
}

impl Guardados {
    pub(crate) fn de(textos: Vec<String>) -> Self {
        let mut trechos = std::collections::HashSet::new();
        let mut maiores = Vec::new();
        for t in &textos {
            for trecho in t.split(|c: char| !letra_de_id(c)) {
                match trecho.len().cmp(&TAMANHO_DO_ID) {
                    std::cmp::Ordering::Equal => {
                        trechos.insert(trecho.to_string());
                    }
                    std::cmp::Ordering::Greater => maiores.push(trecho.to_string()),
                    std::cmp::Ordering::Less => {}
                }
            }
        }
        Guardados { textos, trechos, maiores }
    }

    /// Algum trabalho guardado cita a peça (o mesmo que `textos.iter().any(|e| e.contains(pid))`).
    pub(crate) fn citam(&self, pid: &str) -> bool {
        if pid.len() != TAMANHO_DO_ID || !pid.chars().all(letra_de_id) {
            return self.textos.iter().any(|e| e.contains(pid));
        }
        self.trechos.contains(pid) || self.maiores.iter().any(|m| m.contains(pid))
    }
}

/// Os ids dos GTINs da peça, em ordem.
fn gtins_da_peca(conn: &Connection, pid: &str) -> Resultado<Vec<String>> {
    let mut stmt = conn.prepare_cached("SELECT id FROM produto_gtin WHERE produto_id = ?1 ORDER BY id")?;
    let v = stmt.query_map([pid], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(v)
}

/// Uma lista de textos do JSON.
fn lista(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// T099 (R3 da revisão): o registro do lote bate com o que o banco diz que o lote fez? O registro que se lê mas veio
/// incompleto (uma lista vazia ou sem uma parte, um campo que falta) deixava a pendência resolvida, a peça criada ou o
/// código na peça errada, e o lote ficava "desfeito"; e um "antes" sem os GTINs da peça tirava os que ela já tinha. As
/// pendências que o lote resolveu guardam o número dele: cada uma tem de estar no registro, com o que o desfazer usa.
fn conferir_registro(
    conn: &Connection,
    lote_id: &str,
    antes: &Value,
    criadas: &[String],
    pendencias_do_lote: &[String],
) -> Resultado<()> {
    struct Resolvida {
        p: PendenciaLida,
        acao: String,
        produto_id: String,
        resultado: Option<String>,
        sozinha: bool,
    }
    let mut stmt = conn.prepare_cached(
        "SELECT p.id, p.acao_resolucao, COALESCE(i.produto_id, ''), p.codigo_fornecedor, i.resultado,
                COALESCE(i.detalhe, ''), p.fornecedor_id, p.fornecedor_documento
           FROM xml_pendencia_identificacao p
           LEFT JOIN xml_lote_item i ON i.lote_id = p.lote_id AND i.pendencia_id = p.id
          WHERE p.lote_id = ?1 AND p.situacao IN ('resolvida', 'descartada')",
    )?;
    let resolvidas: Vec<Resolvida> = stmt
        .query_map([lote_id], |l| {
            Ok(Resolvida {
                p: PendenciaLida {
                    id: l.get(0)?,
                    codigo_fornecedor: l.get(3)?,
                    fornecedor_id: l.get(6)?,
                    fornecedor_documento: l.get(7)?,
                    ..Default::default()
                },
                acao: l.get(1)?,
                produto_id: l.get(2)?,
                resultado: l.get(4)?,
                sozinha: l.get::<_, String>(5)? == SOZINHA,
            })
        })?
        .collect::<Result<_, _>>()?;
    // Nenhuma pendência com o número do lote: não há o que comparar.
    if resolvidas.is_empty() {
        return Ok(());
    }
    let incompleto = || Erro::validacao(TEXTO_REGISTRO_DANIFICADO);
    let mapa = |campo: &str| antes.get(campo).and_then(Value::as_object).ok_or_else(incompleto);
    let (pecas, depois_pecas) = (mapa("pecas")?, mapa("depoisPecas")?);
    let (vinculos, depois_vinculos) = (mapa("vinculos")?, mapa("depoisVinculos")?);
    let peca_inteira = |v: &Value| {
        v["ativo"].is_i64()
            && v["codigoBarras"].is_string()
            && v["atualizadoEm"].is_string()
            && v["gtins"].as_array().is_some_and(|g| g.iter().all(Value::is_string))
    };
    // Sem ligação, o valor é nulo.
    let vinculo_inteiro =
        |v: &Value| v.is_null() || (v["codigo"].is_string() && v["produtoId"].is_string() && v["fator"].is_i64());
    let inteiro = pecas.values().chain(depois_pecas.values()).all(peca_inteira)
        && vinculos.values().chain(depois_vinculos.values()).all(vinculo_inteiro)
        && pecas.keys().chain(criadas).all(|pid| depois_pecas.contains_key(pid))
        && vinculos.len() == depois_vinculos.len()
        && vinculos.keys().all(|chave| depois_vinculos.contains_key(chave));
    let listadas: BTreeSet<&str> = pendencias_do_lote.iter().map(String::as_str).collect();
    // O que o desfazer usa de cada pendência.
    let bate = |r: &Resolvida| -> Resultado<bool> {
        let da_nota = &antes["daNota"][r.p.id.as_str()];
        if !listadas.contains(r.p.id.as_str())
            || (r.sozinha && ["codigo", "gtins", "ligado"].iter().any(|campo| !da_nota[*campo].is_string()))
        {
            return Ok(false);
        }
        let da_peca = match r.acao.as_str() {
            "ligar" => pecas.contains_key(&r.produto_id),
            "criar" => criadas.contains(&r.produto_id),
            _ => true,
        };
        Ok(da_peca
            && match r.resultado.as_deref() {
                // A ligação é do par: dois fornecedores podem usar o mesmo código.
                Some("ligado") => {
                    let codigo =
                        if r.sozinha { txt(da_nota, "ligado") } else { texto::compactar(&r.p.codigo_fornecedor) };
                    let gravado = r.p.fornecedor_id.as_deref().is_some_and(|f| !f.is_empty());
                    match fornecedor(conn, &r.p)? {
                        Some(f) if gravado || antes_do_vinculo(conn, &f, &codigo)?["produtoId"] == r.produto_id => {
                            vinculos.contains_key(&format!("{f}\t{codigo}"))
                        }
                        // O fornecedor achado pelo documento, e o documento mudou de cadastro depois do lote: só dá para
                        // conferir o código e a peça.
                        _ => depois_vinculos
                            .iter()
                            .any(|(c, v)| c.ends_with(&format!("\t{codigo}")) && v["produtoId"] == r.produto_id),
                    }
                }
                Some(_) => true,
                // Só a irmã (a igual de outra nota) não tem item no lote.
                None => r.acao == "irma",
            })
    };
    for r in &resolvidas {
        if !inteiro || !bate(r)? {
            return Err(incompleto());
        }
    }
    Ok(())
}

/// 024 T011: o que voltou ganha uma data de alteração nova (a troca entre os caixas precisa dela). Os outros lotes deste
/// computador que guardaram o mesmo estado passam a ter a data nova. Sem isso, o lote anterior da mesma peça diria para
/// sempre que ela "já foi alterada depois", sem ninguém ter mexido nela.
fn acompanhar_a_volta(
    conn: &Connection,
    lote_id: &str,
    pecas: &serde_json::Map<String, Value>,
    vinculos: &serde_json::Map<String, Value>,
) -> Resultado<()> {
    // Todos os campos do estado, com ou sem a data, são os mesmos? (O "depois" da peça tem um campo a mais.)
    fn mesmo(guardado: &Value, estado: &Value, com_a_data: bool) -> bool {
        estado.as_object().is_some_and(|e| {
            e.iter().all(|(campo, v)| (campo == "atualizadoEm" && !com_a_data) || guardado.get(campo) == Some(v))
        })
    }
    // O estado que voltou e como ele ficou, só com a data de diferença. As chaves das peças e das ligações não se misturam.
    let mut voltas: HashMap<&str, (&Value, Value)> = HashMap::new();
    for (pid, velho) in pecas {
        voltas.insert(pid, (velho, antes_da_peca(conn, pid)?));
    }
    for (chave, velho) in vinculos {
        let (fid, compacto) = chave.split_once('\t').unwrap_or((chave.as_str(), ""));
        voltas.insert(chave, (velho, antes_do_vinculo(conn, fid, compacto)?));
    }
    voltas.retain(|_, (velho, novo)| mesmo(novo, velho, false) && !mesmo(novo, velho, true));
    if voltas.is_empty() {
        return Ok(());
    }
    let mut stmt = conn.prepare_cached("SELECT id, antes_json FROM xml_lote WHERE estado = 'feito' AND id <> ?1")?;
    let outros: Vec<(String, String)> =
        stmt.query_map([lote_id], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    for (id, texto) in outros {
        // O registro que não se lê fica como está: o desfazer dele já diz que está incompleto.
        let Ok(mut registro) = serde_json::from_str::<Value>(&texto) else { continue };
        let mut mudou = false;
        for mapa in ["pecas", "depoisPecas", "vinculos", "depoisVinculos"] {
            let Some(guardados) = registro.get_mut(mapa).and_then(Value::as_object_mut) else { continue };
            for (chave, guardado) in guardados {
                if let Some((velho, novo)) = voltas.get(chave.as_str()) {
                    if mesmo(guardado, velho, true) {
                        guardado["atualizadoEm"] = novo["atualizadoEm"].clone();
                        mudou = true;
                    }
                }
            }
        }
        if mudou {
            conn.execute("UPDATE xml_lote SET antes_json = ?2 WHERE id = ?1", params![id, registro.to_string()])?;
        }
    }
    Ok(())
}

/// T039 M4. O assistente guarda as peças do lote para descontá-las do resumo ao desfazer.
/// Só essa contagem é dispensada na consulta. Uma escolha pendente da mesma peça continua
/// impedindo o desfazer, assim como qualquer outro trabalho. O retrato no banco fica intacto.
fn sem_contagem_do_lote(texto: String, lote_id: &str, criadas: &BTreeSet<&str>) -> String {
    let Ok(mut estado) = serde_json::from_str::<Value>(&texto) else { return texto };
    let Some(pecas) = estado
        .get_mut("lotesDaSessao")
        .and_then(|lotes| lotes.get_mut(lote_id))
        .and_then(|lote| lote.get_mut("pecas"))
        .and_then(Value::as_array_mut)
    else {
        return texto;
    };
    if pecas.len() != criadas.len() || pecas.iter().filter_map(Value::as_str).collect::<BTreeSet<_>>() != *criadas {
        return texto;
    }
    pecas.clear();
    if let Some(total) = estado.get_mut("pecasCriadas").and_then(Value::as_array_mut) {
        total.retain(|p| !p.as_str().is_some_and(|id| criadas.contains(id)));
    }
    estado.to_string()
}

/// O passo 1 do [`desfazer`] (I-5): as guardas. Só lê; `Erro::Validacao` com a frase de por que não dá.
fn guardas_do_desfazer(
    conn: &Connection,
    lote_id: &str,
    quando: &str,
    antes: &Value,
    criadas: &[String],
    pendencias_do_lote: &[String],
) -> Resultado<()> {
    conferir_registro(conn, lote_id, antes, criadas, pendencias_do_lote)?;
    let vazio = serde_json::Map::new();
    let antes_pecas = antes.get("pecas").and_then(Value::as_object).unwrap_or(&vazio);
    let depois_pecas = antes.get("depoisPecas").and_then(Value::as_object).unwrap_or(&vazio);
    let depois_vinculos = antes.get("depoisVinculos").and_then(Value::as_object).unwrap_or(&vazio);
    let mut pecas: BTreeSet<&str> = antes_pecas.keys().map(String::as_str).collect();
    let ids_criadas: BTreeSet<_> = criadas.iter().map(String::as_str).collect();
    pecas.extend(ids_criadas.iter().copied());
    // Os trabalhos guardados (venda, OS, compra) só importam para as peças criadas: lidos uma vez (antes, um
    // `instr` em todos eles por peça).
    let guardados = Guardados::de(if criadas.is_empty() {
        Vec::new()
    } else {
        let mut stmt =
            conn.prepare_cached("SELECT tipo, estado_json FROM trabalho WHERE situacao IN ('aberto', 'abandonado')")?;
        let v = stmt
            .query_map([], |l| {
                let tipo: String = l.get(0)?;
                let texto = l.get(1)?;
                Ok(if tipo == crate::recuperacao::TIPO_PENDENCIAS_XML {
                    sem_contagem_do_lote(texto, lote_id, &ids_criadas)
                } else {
                    texto
                })
            })?
            .collect::<Result<_, _>>()?;
        v
    });
    for pid in &pecas {
        let criada = ids_criadas.contains(pid);
        let depois = depois_pecas.get(*pid).unwrap_or(&Value::Null);
        conferir_peca(conn, quando, pid, criada, depois, &guardados)?;
    }
    for (chave, depois) in depois_vinculos {
        let (fid, compacto) = chave.split_once('\t').unwrap_or((chave.as_str(), ""));
        if antes_do_vinculo(conn, fid, compacto)? != *depois {
            let pid = txt(depois, "produtoId");
            let nome = nome_da_peca(conn, &pid)?.map(|(n, _)| n).unwrap_or_default();
            return Err(nao_da(&format!("\"{nome}\""), "foi usada por outro lote."));
        }
    }
    // A peça criada só leva as ligações do próprio lote (outra ligação nela é uso de fora).
    for pid in criadas {
        let mut stmt = conn.prepare_cached(
            "SELECT fornecedor_id || char(9) || codigo_compacto FROM produto_fornecedor WHERE produto_id = ?1",
        )?;
        let chaves: Vec<String> = stmt.query_map([pid], |l| l.get(0))?.collect::<Result<_, _>>()?;
        if chaves.iter().any(|c| !depois_vinculos.contains_key(c)) {
            let nome = nome_da_peca(conn, pid)?.map(|(n, _)| n).unwrap_or_default();
            return Err(nao_da(&format!("\"{nome}\""), "foi usada por outro lote."));
        }
    }
    for id in pendencias_do_lote {
        let ainda: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM xml_pendencia_identificacao
                            WHERE id = ?1 AND lote_id = ?2 AND situacao IN ('resolvida', 'descartada'))",
            params![id, lote_id],
            |l| l.get(0),
        )?;
        if !ainda {
            return Err(Erro::validacao(
                "Não dá mais para desfazer: um item deste lote foi resolvido de outro jeito depois.",
            ));
        }
    }
    Ok(())
}

/// D24 (T4-3): o lote de uma notificação do Início (`xml_certezas` ou `xml_lote_feito`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoteDoAviso {
    pub lote_id: String,
    /// As pendências ligadas a peças que já existiam.
    pub ligadas: i64,
    /// As peças cadastradas pelo lote.
    pub criadas: i64,
    /// As notas de compra destravadas (D11).
    pub destravadas: i64,
}

/// D24: o lote mais recente do tipo (`certezas` ou `novas`), se ele está `feito`, ainda pode ser desfeito e não foi
/// visto neste computador (a tabela é local). Um lote mais novo já visto ou desfeito esconde os mais velhos: a
/// notificação fala sempre do último lote.
pub fn lote_do_aviso(conn: &Connection, tipo: &str) -> Resultado<Option<LoteDoAviso>> {
    let linha: Option<(String, String, i64, String, String)> = conn
        .query_row(
            "SELECT id, estado, visto, pecas_criadas_json, antes_json FROM xml_lote
              WHERE tipo = ?1 ORDER BY quando DESC, id DESC LIMIT 1",
            [tipo],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    let Some((lote_id, estado, visto, criadas_json, antes_json)) = linha else {
        return Ok(None);
    };
    if estado != "feito" || visto != 0 || !pode_desfazer(conn, &lote_id)? {
        return Ok(None);
    }
    let ligadas: i64 =
        conn.query_row("SELECT COUNT(*) FROM xml_lote_item WHERE lote_id = ?1 AND acao = 'ligar'", [&lote_id], |l| {
            l.get(0)
        })?;
    let criadas = serde_json::from_str::<Vec<String>>(&criadas_json).map(|v| v.len()).unwrap_or(0) as i64;
    let antes: Value = serde_json::from_str(&antes_json).unwrap_or(Value::Null);
    let destravadas = antes.get("destravadas").and_then(Value::as_array).map(|v| v.len()).unwrap_or(0) as i64;
    Ok(Some(LoteDoAviso { lote_id, ligadas, criadas, destravadas }))
}

/// D24 (T4-3): "Ver a lista" ou "Entendi" na notificação: o lote fica visto neste computador e ela some.
pub fn marcar_visto(conn: &Connection, lote_id: &str) -> Resultado<bool> {
    Ok(conn.execute("UPDATE xml_lote SET visto = 1 WHERE id = ?1 AND visto = 0", [lote_id])? > 0)
}

/// D24: o lote ainda pode ser desfeito? (está `feito` e as guardas do [`desfazer`] passam). Só lê: a notificação
/// `xml_certezas` some quando não dá mais. Um lote que não está neste computador também dá `false`.
/// Revisão 22 (achado 2): a resposta fica guardada até o banco mudar (`contagem::resposta_guardada`); o Início pergunta
/// a cada abertura e a cada clique, e as guardas custam umas 13 consultas por peça.
pub fn pode_desfazer(conn: &Connection, lote_id: &str) -> Resultado<bool> {
    crate::catalogo::contagem::resposta_guardada(conn, &format!("lote:{lote_id}"), || {
        pode_desfazer_agora(conn, lote_id)
    })
}

/// T099 (Astra #9): o registro do lote lido sem adivinhar. Um JSON que não se lê (banco danificado) recusava nada e
/// desfazia nada, e o lote ficava "desfeito". Agora o desfazer recusa, sem mudar nada. O que se lê e não bate com o
/// banco, o [`conferir_registro`] recusa.
const TEXTO_REGISTRO_DANIFICADO: &str =
    "Não dá para desfazer este lote: o registro dele neste computador está incompleto. Nada foi mudado.";

fn ler_registro_do_lote(
    antes_json: &str,
    criadas_json: &str,
    pendencias_json: &str,
) -> Resultado<(Value, Vec<String>, Vec<String>)> {
    let antes: Value = serde_json::from_str(antes_json).map_err(|_| Erro::validacao(TEXTO_REGISTRO_DANIFICADO))?;
    if !antes.is_object() {
        return Err(Erro::validacao(TEXTO_REGISTRO_DANIFICADO));
    }
    let criadas: Vec<String> =
        serde_json::from_str(criadas_json).map_err(|_| Erro::validacao(TEXTO_REGISTRO_DANIFICADO))?;
    let pendencias: Vec<String> =
        serde_json::from_str(pendencias_json).map_err(|_| Erro::validacao(TEXTO_REGISTRO_DANIFICADO))?;
    Ok((antes, criadas, pendencias))
}

fn pode_desfazer_agora(conn: &Connection, lote_id: &str) -> Resultado<bool> {
    let linha: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT estado, quando, antes_json, pecas_criadas_json, pendencias_json FROM xml_lote WHERE id = ?1",
            [lote_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    let Some((estado, quando, antes_json, criadas_json, pendencias_json)) = linha else {
        return Ok(false);
    };
    if estado != "feito" {
        return Ok(false);
    }
    let (antes, criadas, pendencias_do_lote) = match ler_registro_do_lote(&antes_json, &criadas_json, &pendencias_json)
    {
        Ok(r) => r,
        Err(Erro::Validacao { .. }) => return Ok(false),
        Err(e) => return Err(e),
    };
    match guardas_do_desfazer(conn, lote_id, &quando, &antes, &criadas, &pendencias_do_lote) {
        Ok(()) => Ok(true),
        Err(Erro::Validacao { .. }) => Ok(false),
        Err(e) => Err(e),
    }
}

/// D5 e R1.25: desfaz o lote. **Quem chama abre a transação** e a fecha depois de marcar a operação (I-2).
///
/// Confere tudo antes de mexer (I-5): qualquer uso de uma peça do lote depois dele, qualquer ligação ou GTIN mudado
/// fora dele e qualquer pendência dele mudada por outro recusam o desfazer, sem mudar nada. Depois:
/// - as pendências do lote (inclusive as irmãs e as descartadas) voltam a `'pendente'`, com o `lote_id` (a triagem
///   sabe que a certeza foi desfeita, B1);
/// - os itens de compra **em rascunho** que apontavam para as peças criadas voltam a "sem decisão";
/// - as ligações voltam ao "antes" (a que não existia some; a tirada de outra peça volta para ela);
/// - a peça ligada volta ao `ativo`, ao código de barras e aos GTINs do "antes";
/// - a peça criada é apagada, ou desativada quando há vários caixas (ela pode já estar em outro caixa), sempre com
///   `produto.desfazer_provisorio` (ela nunca volta como candidata).
pub fn desfazer(conn: &Connection, dispositivo: &str, usuario_id: &str, lote_id: &str) -> Resultado<LoteDesfeito> {
    desfazer_conferido(conn, dispositivo, usuario_id, lote_id, None)
}

fn desfazer_conferido(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    lote_id: &str,
    desativar_criadas: Option<bool>,
) -> Resultado<LoteDesfeito> {
    type Linha = (String, String, String, String, String, String, Option<String>, String);
    let linha: Option<Linha> = conn
        .query_row(
            "SELECT l.tipo, l.estado, l.quando, l.antes_json, l.pecas_criadas_json, l.pendencias_json, l.desfeito_em,
                    COALESCE(u.nome, l.desfeito_por)
               FROM xml_lote l LEFT JOIN usuario u ON u.id = l.desfeito_por
              WHERE l.id = ?1",
            [lote_id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?)),
        )
        .optional()?;
    let Some((tipo, estado, quando, antes_json, criadas_json, pendencias_json, desfeito_em, desfeito_por)) = linha
    else {
        return Err(Erro::validacao("Este lote não está neste computador."));
    };
    if estado == "desfeito" {
        return Ok(LoteDesfeito {
            lote_id: lote_id.to_string(),
            ja_desfeito: true,
            desfeito_por,
            desfeito_em: desfeito_em.unwrap_or_default(),
            ..Default::default()
        });
    }
    let (antes, criadas, pendencias_do_lote) = ler_registro_do_lote(&antes_json, &criadas_json, &pendencias_json)?;
    let vazio = serde_json::Map::new();
    let antes_pecas = antes.get("pecas").and_then(Value::as_object).unwrap_or(&vazio);
    let antes_vinculos = antes.get("vinculos").and_then(Value::as_object).unwrap_or(&vazio);
    let depois_vinculos = antes.get("depoisVinculos").and_then(Value::as_object).unwrap_or(&vazio);

    // 1. As guardas (I-5): nada muda se qualquer uma recusar.
    guardas_do_desfazer(conn, lote_id, &quando, &antes, &criadas, &pendencias_do_lote)?;

    // Outro caixa pode ter sido reconhecido enquanto a pergunta estava aberta.
    let varios = produtos::varios_caixas(conn, dispositivo)?;
    if !criadas.is_empty() && desativar_criadas.is_some_and(|confirmado| confirmado != varios) {
        return Err(Erro::campo("lote", "A lista de caixas mudou. Confira o lote de novo antes de desfazer."));
    }

    let agora = tempo::agora();
    let mut feito = LoteDesfeito { lote_id: lote_id.to_string(), ..Default::default() };

    // 2. As pendências, com o `lote_id` (B1: a certeza desfeita não volta sozinha).
    for id in &pendencias_do_lote {
        feito.pendencias += pendencias::reabrir_do_lote(conn, id, lote_id, dispositivo)? as i64;
        // A identificação que a pessoa corrigiu ao cadastrar volta a ser a da nota.
        if let Some(da_nota) = antes.get("daNota").and_then(|d| d.get(id)) {
            pendencias::voltar_identificacao(conn, id, &txt(da_nota, "codigo"), &txt(da_nota, "gtins"))?;
        }
    }

    // Nos outros caixas, daqui em diante são várias mudanças, cada uma inteira: as notas em rascunho, uma a uma, e depois as
    // peças, cada uma com as ligações e os códigos dela. Nesta ordem, nenhuma nota fica com um item de uma peça já tirada,
    // e a mudança que não puder entrar lá não segura as outras.
    // 3. Os itens de compra em rascunho que apontavam para as peças criadas (a compra lançada nunca é tocada).
    feito.itens_de_compra = crate::compras::soltar_pecas_dos_rascunhos(conn, &criadas)? as i64;

    let mut ligacoes_de: BTreeMap<String, Vec<(&String, &Value)>> = BTreeMap::new();
    for (chave, velho) in antes_vinculos {
        let pid = depois_vinculos.get(chave).map(|d| txt(d, "produtoId")).unwrap_or_default();
        ligacoes_de.entry(pid).or_default().push((chave, velho));
    }
    let mut reindexar: BTreeSet<String> = BTreeSet::new();
    let novas: BTreeSet<&String> = criadas.iter().collect();
    let do_lote: BTreeSet<&String> = antes_pecas.keys().chain(&criadas).collect();
    let sem_peca: Vec<String> = ligacoes_de.keys().filter(|pid| !do_lote.contains(pid)).cloned().collect();
    for pid in do_lote.into_iter().chain(&sem_peca) {
        // 4. As ligações voltam ao "antes".
        for (chave, velho) in ligacoes_de.remove(pid).unwrap_or_default() {
            if voltar_ligacao(conn, chave, velho, &agora, &mut reindexar)? {
                reindexar.insert(pid.clone());
                feito.ligacoes += 1;
            }
        }
        if novas.contains(pid) {
            // 6. A peça criada: apagada, ou desativada com vários caixas.
            if produtos::tirar_peca_provisoria(conn, dispositivo, usuario_id, pid, varios, "lote de pendências do XML")?
            {
                feito.pecas_desativadas += 1;
            } else {
                feito.pecas_apagadas += 1;
            }
        } else if let Some(velho) = antes_pecas.get(pid).filter(|velho| !velho.is_null()) {
            // 5. A peça ligada: o `ativo`, o código de barras e os GTINs do "antes".
            let manter = lista(velho.get("gtins"));
            let mut stmt = conn.prepare_cached("SELECT id FROM produto_gtin WHERE produto_id = ?1")?;
            let atuais: Vec<String> = stmt.query_map([pid], |l| l.get(0))?.collect::<Result<_, _>>()?;
            for g in atuais.iter().filter(|g| !manter.contains(g)) {
                codigos::tirar_gtin(conn, g)?;
            }
            let ativo = velho.get("ativo").and_then(Value::as_i64).unwrap_or(1);
            produtos::voltar_ativo_e_barras(conn, pid, ativo, &txt(velho, "codigoBarras"), usuario_id, dispositivo)?;
            reindexar.insert(pid.clone());
        }
        operacao_inteira::separar_inteira(conn)?;
    }
    for pid in reindexar.iter().filter(|pid| !pid.is_empty() && !novas.contains(pid)) {
        codigos::refazer_indice(conn, pid)?;
        produtos::atualizar_indice_busca(conn, pid)?;
    }

    // 7. Os outros lotes, o próprio e a auditoria.
    acompanhar_a_volta(conn, lote_id, antes_pecas, antes_vinculos)?;
    conn.execute(
        "UPDATE xml_lote SET estado = 'desfeito', desfeito_em = ?2, desfeito_por = ?3 WHERE id = ?1",
        params![lote_id, agora, usuario_id],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "xml_lote.desfazer",
        "xml_lote",
        lote_id,
        &[format!(
            "Lote de {tipo} desfeito: {} peça(s) apagada(s), {} desativada(s), {} ligação(ões) de volta, {} \
             pendência(s) de volta, {} item(ns) de compra sem decisão",
            feito.pecas_apagadas, feito.pecas_desativadas, feito.ligacoes, feito.pendencias, feito.itens_de_compra
        )],
    )?;
    feito.desfeito_em = agora;
    feito.desfeito_por = conn
        .query_row("SELECT nome FROM usuario WHERE id = ?1", [usuario_id], |l| l.get(0))
        .optional()?
        .unwrap_or_else(|| usuario_id.to_string());
    Ok(feito)
}

/// Uma ligação volta ao "antes" do lote (sem "antes", some). `false`: o lote não a mudou (já estava ligada assim).
fn voltar_ligacao(
    conn: &Connection,
    chave: &str,
    velho: &Value,
    agora: &str,
    reindexar: &mut BTreeSet<String>,
) -> Resultado<bool> {
    let (fid, compacto) = chave.split_once('\t').unwrap_or((chave, ""));
    if antes_do_vinculo(conn, fid, compacto)? == *velho {
        return Ok(false);
    }
    // A peça dona do "antes" pode ter mudado depois do lote (revisão 20, D-1):
    // - apagada num caixa só (a linha some) ou com vários caixas (fica a marca `produto_apagado`): o vínculo some
    //   com ela, como na T075 (a próxima compra com o mesmo código não cai numa peça apagada);
    // - juntada em outra: o vínculo vai para a raiz, como faz a junção (a peça juntada não guarda vínculo).
    let dono = if velho.is_null() {
        None
    } else {
        let antigo = txt(velho, "produtoId");
        let existe = conn.query_row("SELECT 1 FROM produto WHERE id = ?1", [&antigo], |_| Ok(())).optional()?.is_some();
        if existe {
            let raiz = crate::catalogo::estoque::raiz(conn, &antigo)?;
            (!crate::catalogo::produtos::apagada(conn, &raiz)?).then_some(raiz)
        } else {
            None
        }
    };
    if let Some(pid) = dono {
        let fator = velho.get("fator").and_then(Value::as_i64).unwrap_or(1000);
        codigos::voltar_vinculo_do_fornecedor(conn, fid, compacto, Some((&txt(velho, "codigo"), &pid, fator)), agora)?;
        reindexar.insert(pid);
    } else {
        codigos::voltar_vinculo_do_fornecedor(conn, fid, compacto, None, agora)?;
    }
    Ok(true)
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos do assistente de pendências (T032): a triagem, o lote e a lista do que foi feito (D25).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use super::{abrir_uma, aplicar, desfazer_conferido, itens, listar, lote_tem_descarte, resolver_uma, PedidoLote};
    use crate::compras::triagem::{self, Filtro};
    use crate::despacho::{ler, marcar_feita, Classe, Comando, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::{importar, texto};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "xml_lote_aplicar", classe: Classe::Caixa, funcao: xml_lote_aplicar },
        Comando { nome: "xml_lote_desfazer", classe: Classe::Caixa, funcao: xml_lote_desfazer },
        Comando { nome: "xml_lote_itens", classe: Classe::Leitura, funcao: xml_lote_itens },
        Comando { nome: "xml_lote_listar", classe: Classe::Leitura, funcao: xml_lote_listar },
        Comando { nome: "xml_pendencia_abrir", classe: Classe::Leitura, funcao: xml_pendencia_abrir },
        Comando { nome: "xml_pendencia_resolver", classe: Classe::Caixa, funcao: xml_pendencia_resolver },
        Comando { nome: "xml_pendencias_pagina", classe: Classe::Leitura, funcao: xml_pendencias_pagina },
        Comando { nome: "xml_triagem", classe: Classe::Leitura, funcao: xml_triagem },
    ];

    /// R1.31 (T034): uma página de até 200 pendências, em ordem estável.
    fn xml_pendencias_pagina(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: triagem::PedidoPagina = ler(dados)?;
        Ok(json!(triagem::pagina(p.conn, &d)?))
    }

    fn xml_triagem(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let f: Filtro = ler(dados)?;
        Ok(json!(triagem::triagem(p.conn, &f)?))
    }

    fn xml_lote_aplicar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: PedidoLote = ler(dados)?;
        d.conferir()?;
        // D23: o descarte entra no lote em que foi decidido, com o gerente uma vez por lote (R6, DP-13).
        if !d.descartes.is_empty() {
            p.exigir("pendencia_xml")?;
        }
        let tx = p.conn.transaction()?;
        let r = aplicar(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(r);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    /// 024 T119: uma pendência aberta (nada: ela não espera mais).
    fn xml_pendencia_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        #[derive(Deserialize)]
        struct D {
            id: String,
        }
        let d: D = ler(dados)?;
        Ok(json!(abrir_uma(p.conn, &d.id)?))
    }

    fn xml_pendencia_resolver(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: importar::ResolverPendencia = ler(dados)?;
        // R6 (D-AUD-5) e DP-13 (alternativa recomendada): descartar a pendência é do gerente, com motivo. O motivo
        // vazio é recusado antes de pedir a senha (B-N1 da revisão R2: o gerente não digita a senha à toa).
        if d.acao == "descartar" {
            let motivo = texto::limpar(&d.motivo);
            if motivo.is_empty() {
                return Err(Erro::campo("motivo", "Diga por que descartar esta pendência."));
            }
            // B-R3-3 da revisão R3: o motivo comprido também é recusado antes da senha.
            if texto::tamanho(&motivo) > 200 {
                return Err(Erro::campo("motivo", "Use no máximo 200 letras."));
            }
            p.exigir("pendencia_xml")?;
        }
        let tx = p.conn.transaction()?;
        let r = resolver_uma(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(r);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn xml_lote_listar(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        Ok(json!(listar(p.conn)?))
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct QualLote {
        lote: String,
        #[serde(default)]
        prever_desfazer: bool,
        desativar_criadas: Option<bool>,
    }

    /// D5 e R1.25: desfaz o lote, uma vez só (a chave da operação; o lote já desfeito responde `jaDesfeito`). O lote
    /// que descartou pede o gerente para desfazer, como pediu para fazer (D23).
    fn xml_lote_desfazer(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: QualLote = ler(dados)?;
        let feito: bool = p.conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM xml_lote WHERE id = ?1 AND estado = 'feito')",
            [&d.lote],
            |l| l.get(0),
        )?;
        if feito && lote_tem_descarte(p.conn, &d.lote)? {
            p.exigir("pendencia_xml")?;
        }
        let tx = p.conn.transaction()?;
        let r = desfazer_conferido(&tx, p.disp, p.usuario_id, &d.lote, d.desativar_criadas)?;
        let resposta = json!(r);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn xml_lote_itens(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: QualLote = ler(dados)?;
        let itens = itens(p.conn, &d.lote)?;
        if d.prever_desfazer {
            let varios = crate::produtos::varios_caixas(p.conn, p.disp)?;
            return Ok(json!({"itens":itens,"desativarCriadas":varios}));
        }
        Ok(json!(itens))
    }
}
