//! 016 T031 (D1, D2): a triagem das pendências de identificação do XML. **Só lê o banco.**
//!
//! `classificar_pendencia` decide, no estado atual do cadastro, para onde cada pendência vai: certeza (liga sozinha,
//! num lote com Desfazer), peça nova, escolha de quem usa ou o gerente. Nunca lê o `candidatos_json` gravado: as
//! candidatas são sempre as de agora.
//!
//! De qual motor cada ramo herda (D1):
//!
//! | Ramo | Herda de | Observação |
//! |---|---|---|
//! | Disputa da ligação → gerente | `ligar_sozinho` | `decidir` a vê como `fornecedor_ambiguo` |
//! | GTIN ambíguo, fornecedor ambíguo, GTIN contra vínculo | `decidir` | Pedem escolha |
//! | Peça desativada ou serviço | `impedimento_da_peca` | A juntada (raiz) é da triagem |
//! | GTIN único → peça; vínculo único → peça | `decidir` | Aqui viram certeza, com os vetos da D2 |
//! | Código original: 1 → Escolha (D1, R18); mais → `codigo_ambiguo` | `ligar_sozinho` | Lá o 1 liga, se a peça está ativa |
//! | Só símbolos, código fraco, mesma descrição, nova | `criar_compra_com_opcoes` | Com cadastro de novas |
//! | `codigo_repetido`, `codigo_de_outra_peca`, `gtin_ambiguo`, `peca_pelo_gtin` e o código curto | o motivo gravado | Dependem da nota inteira ou da opção marcada, que a pendência não guarda |

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::catalogo::busca::Busca;
use crate::catalogo::codigos::{self, BuscaId};
use crate::erro::Resultado;
use crate::nfe_xml::GtinXml;
use crate::{gtin, texto};

/// D1: o código do fornecedor é o código original de uma só peça. Vai para Escolha ("É esta peça?").
pub const MOTIVO_CODIGO_ORIGINAL: &str = "codigo_original";
/// R1: a pendência já foi ligada por um lote de certezas que quem usa desfez. Não volta a ser certeza sozinha.
pub const MOTIVO_CERTEZA_DESFEITA: &str = "certeza_desfeita";
/// 024 T011: o `detalhe` do item do lote de quem resolveu uma pendência sozinha, fora do assistente. Nos lotes do
/// assistente, ali vai o motivo da triagem.
pub(crate) const SOZINHA: &str = "sozinha";
/// D2: o caso X/Y. Outra pendência do mesmo fornecedor e do mesmo código (ou do mesmo GTIN) tem outra descrição.
const MOTIVO_OUTRA_DESCRICAO: &str = "codigo_repetido";

/// D1 e D2: os motivos que a pendência leva da nota (a nota inteira ou a opção marcada). A triagem não os recalcula:
/// mantém o motivo e manda para Escolha, mesmo que agora uma peça seja achada.
const MOTIVOS_DA_NOTA: [&str; 7] = [
    "codigo_so_de_simbolos",
    "codigo_fraco_sem_gtin",
    "codigo_repetido",
    "descricao_repetida_na_nota",
    "gtin_ambiguo",
    "codigo_de_outra_peca",
    "peca_pelo_gtin",
];

/// Uma pendência como está gravada.
#[derive(Debug, Clone, Default)]
pub struct PendenciaLida {
    pub id: String,
    pub situacao: String,
    pub motivo: String,
    pub fornecedor_id: Option<String>,
    pub fornecedor_documento: String,
    pub codigo_fornecedor: String,
    pub codigo_compacto: String,
    pub descricao: String,
    pub descricao_compacta: String,
    pub gtin_comercial: String,
    pub gtin_tributavel: String,
    pub gtins: Vec<GtinXml>,
    pub chave_nfe: String,
    pub numero_nfe: String,
    pub lote_id: Option<String>,
    pub criado_em: String,
    pub fornecedor_nome: String,
}

const SQL_PENDENCIA: &str = "SELECT id, situacao, motivo, fornecedor_id, fornecedor_documento, codigo_fornecedor,
        codigo_compacto, descricao, descricao_compacta, gtin_comercial, gtin_tributavel, gtins_json, chave_nfe,
        numero_nfe, lote_id, criado_em, fornecedor_nome
   FROM xml_pendencia_identificacao";

fn da_linha(l: &Row) -> rusqlite::Result<PendenciaLida> {
    let gtins_json: String = l.get(11)?;
    Ok(PendenciaLida {
        id: l.get(0)?,
        situacao: l.get(1)?,
        motivo: l.get(2)?,
        fornecedor_id: l.get(3)?,
        fornecedor_documento: l.get(4)?,
        codigo_fornecedor: l.get(5)?,
        codigo_compacto: l.get(6)?,
        descricao: l.get(7)?,
        descricao_compacta: l.get(8)?,
        gtin_comercial: l.get(9)?,
        gtin_tributavel: l.get(10)?,
        gtins: serde_json::from_str(&gtins_json).unwrap_or_default(),
        chave_nfe: l.get(12)?,
        numero_nfe: l.get(13)?,
        lote_id: l.get(14)?,
        criado_em: l.get(15)?,
        fornecedor_nome: l.get(16)?,
    })
}

/// Uma pendência pelo id (qualquer situação).
pub fn ler_pendencia(conn: &Connection, id: &str) -> Resultado<Option<PendenciaLida>> {
    Ok(conn.query_row(&format!("{SQL_PENDENCIA} WHERE id = ?1"), [id], da_linha).optional()?)
}

impl PendenciaLida {
    /// O código do fornecedor na forma compacta (o gravado; sem ele, calculado).
    fn compacto(&self) -> String {
        if self.codigo_compacto.is_empty() {
            texto::compactar(&self.codigo_fornecedor)
        } else {
            self.codigo_compacto.clone()
        }
    }

    /// A descrição na forma compacta (a gravada; sem ela, calculada).
    fn descricao_chave(&self) -> String {
        if self.descricao_compacta.is_empty() {
            texto::compactar(&self.descricao)
        } else {
            self.descricao_compacta.clone()
        }
    }

    /// O GTIN de reserva (o do item, quando a lista não traz nenhum válido): o comercial, senão o tributável.
    fn gtin_reserva(&self) -> String {
        [&self.gtin_comercial, &self.gtin_tributavel]
            .into_iter()
            .find(|g| !g.is_empty() && gtin::gtin_valido(g))
            .cloned()
            .unwrap_or_default()
    }

    /// Os códigos que a busca por GTIN usa (as mesmas regras de `peca_por_gtins_inequivoco`).
    fn codigos_gtin(&self) -> Vec<codigos::GtinFicha> {
        crate::importar::codigos_da_busca(&self.gtins, &self.gtin_reserva())
    }
}

/// Por onde a certeza achou a peça.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Caminho {
    Gtin,
    CodigoFornecedor,
}

/// Para onde a pendência vai.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "destino", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Destino {
    /// D2: um único caminho para uma só peça ativa, sem veto.
    Certeza { produto_id: String, caminho: Caminho },
    /// Nada achado e nada a conferir: peça nova.
    Nova,
    /// Quem usa escolhe (as candidatas são as de agora).
    Escolha { motivo: String, candidatos: Vec<String> },
    /// A ligação está em disputa entre dois caixas: o gerente decide nas Diferenças.
    Gerente { candidatos: Vec<String> },
}

impl Destino {
    fn escolha(motivo: &str, candidatos: Vec<String>) -> Destino {
        Destino::Escolha { motivo: motivo.to_string(), candidatos }
    }

    /// O texto fixo do destino, para a impressão.
    fn texto(&self) -> String {
        match self {
            Destino::Certeza { produto_id, caminho } => format!("certeza\t{produto_id}\t{caminho:?}"),
            Destino::Nova => "nova".to_string(),
            Destino::Escolha { motivo, candidatos } => format!("escolha\t{motivo}\t{}", candidatos.join(",")),
            Destino::Gerente { candidatos } => format!("gerente\t{}", candidatos.join(",")),
        }
    }

    /// As peças que o destino cita.
    pub fn pecas(&self) -> Vec<String> {
        match self {
            Destino::Certeza { produto_id, .. } => vec![produto_id.clone()],
            Destino::Nova => Vec::new(),
            Destino::Escolha { candidatos, .. } | Destino::Gerente { candidatos } => candidatos.clone(),
        }
    }
}

/// O que a triagem lê uma vez para todas as pendências: as outras pendências (de qualquer situação, para o veto
/// X/Y) e os lotes de certezas desfeitos (R1).
#[derive(Debug, Default)]
pub struct Contexto {
    /// (documento do fornecedor, código compacto) → [(pendência, descrição compacta)].
    por_codigo: HashMap<(String, String), Vec<(String, String)>>,
    /// GTIN → [(pendência, descrição compacta)].
    por_gtin: HashMap<String, Vec<(String, String)>>,
    /// B1 (T033, D-T033-B1): as pendências que passaram por um lote de **certezas** desfeito, pelo retrato do lote
    /// (`pendencias_json`) ou pelo `lote_id` da pendência: a certeza desfeita não volta sozinha. Um lote de peças
    /// novas desfeito não conta (a peça que ele criou foi apagada ou desativada e não volta como candidata).
    /// 024 T011: a pendência que a pessoa resolveu sozinha e desfez conta: abrir o assistente a ligaria de novo, ou à peça
    /// que ela tinha dito que não era. Só o descarte desfeito não conta.
    desfeitas: HashSet<String>,
}

#[cfg(test)]
#[test]
fn mor16_outra_pendencia_com_o_mesmo_gtin_e_nome_diferente() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    b.conn
        .execute(
            "INSERT INTO xml_pendencia_identificacao (id, descricao, gtin_comercial, situacao, criado_em)
         VALUES ('a', 'Filtro', '036000291452', 'pendente', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    let contexto = Contexto::ler(&b.conn).unwrap();
    let mut outra = PendenciaLida {
        id: "b".into(),
        descricao: "Correia".into(),
        gtin_tributavel: "00036000291452".into(),
        ..Default::default()
    };
    assert!(contexto.outra_descricao(&outra));
    outra.gtins.push(GtinXml {
        codigo: outra.gtin_tributavel.clone(),
        tipo: "tributavel".into(),
        origem: "cBarraTrib".into(),
    });
    assert!(!contexto.outra_descricao(&outra));
    outra.gtins[0].codigo = "036000291452".into();
    assert!(contexto.outra_descricao(&outra));
    outra.descricao = "Filtro".into();
    assert!(!contexto.outra_descricao(&outra));
}

impl Contexto {
    pub fn ler(conn: &Connection) -> Resultado<Contexto> {
        let mut ctx = Contexto::default();
        let mut stmt = conn.prepare(SQL_PENDENCIA)?;
        let todas: Vec<PendenciaLida> = stmt.query_map([], da_linha)?.collect::<Result<_, _>>()?;
        for p in todas {
            let desc = p.descricao_chave();
            let compacto = p.compacto();
            if !p.fornecedor_documento.is_empty() && !compacto.is_empty() {
                ctx.por_codigo
                    .entry((p.fornecedor_documento.clone(), compacto))
                    .or_default()
                    .push((p.id.clone(), desc.clone()));
            }
            for chave in p.codigos_gtin().iter().flat_map(codigos::GtinFicha::chaves) {
                ctx.por_gtin.entry(chave).or_default().push((p.id.clone(), desc.clone()));
            }
        }
        let mut stmt = conn.prepare(&format!(
            "WITH ligou AS (
                SELECT l.id, l.pendencias_json FROM xml_lote l
                 WHERE l.estado = 'desfeito'
                   AND (l.tipo = 'certezas'
                        OR EXISTS (SELECT 1 FROM xml_lote_item i
                                    WHERE i.lote_id = l.id AND i.acao <> 'descartar' AND i.detalhe = '{SOZINHA}')))
             SELECT j.value FROM ligou l, json_each(l.pendencias_json) j WHERE json_valid(l.pendencias_json)
             UNION
             SELECT p.id FROM xml_pendencia_identificacao p JOIN ligou l ON l.id = p.lote_id"
        ))?;
        ctx.desfeitas = stmt.query_map([], |l| l.get(0))?.collect::<Result<_, _>>()?;
        Ok(ctx)
    }

    /// D2 (o caso X/Y): outra pendência, de qualquer situação, com o mesmo fornecedor e código ou o mesmo GTIN, tem
    /// outra descrição. Qualquer situação porque, no caso X/Y, a X já foi resolvida (virou peça nova e ligou o
    /// código) quando a Y é triada.
    fn outra_descricao(&self, p: &PendenciaLida) -> bool {
        let desc = p.descricao_chave();
        let difere = |lista: Option<&Vec<(String, String)>>| {
            lista.is_some_and(|l| l.iter().any(|(id, d)| *id != p.id && *d != desc))
        };
        let compacto = p.compacto();
        (!p.fornecedor_documento.is_empty()
            && !compacto.is_empty()
            && difere(self.por_codigo.get(&(p.fornecedor_documento.clone(), compacto))))
            || p.codigos_gtin().iter().flat_map(codigos::GtinFicha::chaves).any(|c| difere(self.por_gtin.get(&c)))
    }
}

/// Os passos 1 e 2 da classificação: a disputa na chave `(fornecedor, código)`, pela mesma regra da contagem
/// (`pendencias::disputa_da_chave`). Devolve as candidatas da disputa, ou `None`.
fn disputa_da_pendencia(conn: &Connection, p: &PendenciaLida) -> Resultado<Option<Vec<String>>> {
    crate::compras::pendencias::disputa_da_chave(
        conn,
        p.fornecedor_id.as_deref(),
        &p.fornecedor_documento,
        &p.codigo_compacto,
        &p.codigo_fornecedor,
    )
}

/// D1 e D2: o destino da pendência no estado atual. Só lê.
pub fn classificar_pendencia(conn: &Connection, ctx: &Contexto, p: &PendenciaLida) -> Resultado<Destino> {
    // 1 e 2. A ligação em disputa entre dois caixas: o gerente.
    if let Some(candidatos) = disputa_da_pendencia(conn, p)? {
        return Ok(Destino::Gerente { candidatos });
    }
    let compacto = p.compacto();

    // 3. O GTIN válido e o vínculo do fornecedor.
    let codigos_gtin = p.codigos_gtin();
    let gtin_busca =
        if codigos_gtin.is_empty() { BuscaId::Nenhum } else { codigos::pecas_pelos_gtins(conn, &codigos_gtin)? };
    let forn_busca = codigos::peca_por_fornecedor_inequivoco(conn, &p.fornecedor_documento, &p.codigo_fornecedor)?;

    // 4. Ambiguidade, GTIN contra vínculo, peça desativada ou juntada: Escolha.
    if let BuscaId::Ambiguo(c) = &gtin_busca {
        return Ok(Destino::escolha("gtin_ambiguo", c.clone()));
    }
    if let BuscaId::Ambiguo(c) = &forn_busca {
        return Ok(Destino::escolha("fornecedor_ambiguo", c.clone()));
    }
    if let (BuscaId::Unico(g), BuscaId::Unico(f)) = (&gtin_busca, &forn_busca) {
        if g != f {
            return Ok(Destino::escolha("conflito_gtin_fornecedor", vec![g.clone(), f.clone()]));
        }
    }
    let achada = match (&gtin_busca, &forn_busca) {
        (BuscaId::Unico(pid), _) | (_, BuscaId::Unico(pid)) => Some(pid.clone()),
        _ => None,
    };
    if let Some(pid) = &achada {
        let raiz = crate::estoque::raiz(conn, pid)?;
        if raiz != *pid {
            return Ok(Destino::escolha("peca_desativada", vec![raiz]));
        }
        if let Some(motivo) = super::importar::impedimento_da_peca(conn, pid)? {
            return Ok(Destino::escolha(motivo, if motivo == "servico" { vec![] } else { vec![pid.clone()] }));
        }
    }

    // 5. Os vetos da certeza (D2 e R1).
    if MOTIVOS_DA_NOTA.contains(&p.motivo.as_str()) {
        return Ok(Destino::escolha(&p.motivo, achada.into_iter().collect()));
    }
    if let Some(pid) = &achada {
        if ctx.outra_descricao(p) {
            return Ok(Destino::escolha(MOTIVO_OUTRA_DESCRICAO, vec![pid.clone()]));
        }
        if ctx.desfeitas.contains(&p.id) {
            return Ok(Destino::escolha(MOTIVO_CERTEZA_DESFEITA, vec![pid.clone()]));
        }
    }

    // 6. A certeza: (a) o GTIN acha uma só peça e o vínculo não existe ou é o mesmo (o vínculo para outra já foi
    //    para Escolha no passo 4); (b) o vínculo acha uma só peça e o GTIN não existe ou não acha nenhuma.
    let certeza = match (&gtin_busca, &forn_busca) {
        (BuscaId::Unico(g), _) => Some((g.clone(), Caminho::Gtin)),
        (BuscaId::Nenhum, BuscaId::Unico(f)) => Some((f.clone(), Caminho::CodigoFornecedor)),
        _ => None,
    };
    if let Some((produto_id, caminho)) = certeza {
        return Ok(Destino::Certeza { produto_id, caminho });
    }

    // 7. Nada achado.
    if compacto.len() >= 3 {
        let candidatos = codigos::candidatos_por_codigo_original(conn, &compacto)?;
        if let [pid] = candidatos.as_slice() {
            // A candidata única segue a peça achada no passo 4: a juntada leva à que ficou e a desativada não é
            // "É esta peça?" (como o `ligar_se_ativa` do `ligar_sozinho`).
            let raiz = crate::estoque::raiz(conn, pid)?;
            if raiz != *pid {
                return Ok(Destino::escolha("peca_desativada", vec![raiz]));
            }
            if let Some(motivo) = super::importar::impedimento_da_peca(conn, pid)? {
                return Ok(Destino::escolha(motivo, if motivo == "servico" { vec![] } else { candidatos }));
            }
            return Ok(Destino::escolha(MOTIVO_CODIGO_ORIGINAL, candidatos));
        }
        if candidatos.len() > 1 {
            return Ok(Destino::escolha("codigo_ambiguo", candidatos));
        }
    }
    let tem_gtin_valido = codigos_gtin.iter().any(codigos::GtinFicha::valido);
    if compacto.is_empty() && !tem_gtin_valido {
        return Ok(Destino::escolha("codigo_so_de_simbolos", Vec::new()));
    }
    let reserva = p.gtin_reserva();
    let gtins_ficha = crate::importar::gtins_para_ficha(&p.gtins, &reserva);
    if !codigos::tem_identidade_forte(&gtins_ficha, &reserva, &p.codigo_fornecedor) {
        return Ok(Destino::escolha("codigo_fraco_sem_gtin", Vec::new()));
    }
    let mesmas = codigos::pecas_por_descricao_compacta(conn, &p.descricao)?;
    if !mesmas.is_empty() {
        return Ok(Destino::escolha("possivel_duplicata_descricao", mesmas));
    }
    Ok(Destino::Nova)
}

/// Quais pendências a triagem olha (vazio: todas as pendentes).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Filtro {
    pub fornecedor_documento: Option<String>,
    pub chave_nfe: Option<String>,
}

/// Uma pendência triada.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Classificada {
    pub pendencia_id: String,
    pub fornecedor_documento: String,
    #[serde(flatten)]
    pub destino: Destino,
    /// A impressão desta pendência (o lote confere linha a linha, T032).
    pub impressao: String,
}

/// Quantas pendências vão para cada monte.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Contagem {
    pub certezas: i64,
    pub novas: i64,
    pub escolhas: i64,
    pub gerente: i64,
}

impl Contagem {
    fn somar(&mut self, d: &Destino) {
        match d {
            Destino::Certeza { .. } => self.certezas += 1,
            Destino::Nova => self.novas += 1,
            Destino::Escolha { .. } => self.escolhas += 1,
            Destino::Gerente { .. } => self.gerente += 1,
        }
    }
}

/// O resultado da triagem.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Triagem {
    pub itens: Vec<Classificada>,
    pub contagem: Contagem,
    /// Motivo → quantas Escolhas.
    pub por_motivo: BTreeMap<String, i64>,
    /// Documento do fornecedor → contagem.
    pub por_fornecedor: BTreeMap<String, Contagem>,
    /// sha256 das impressões de todas as pendências triadas, em ordem de id.
    pub impressao: String,
    /// sha256 dos ids das certezas, em ordem, + "\0" + a impressão (a chave do lote de certezas, T032).
    pub chave_certezas: String,
}

impl Triagem {
    pub fn certezas(&self) -> impl Iterator<Item = &Classificada> {
        self.itens.iter().filter(|c| matches!(c.destino, Destino::Certeza { .. }))
    }
}

fn hex(h: Sha256) -> String {
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

/// A impressão de uma pendência: ela, o destino e as linhas do banco que o decidiram (as peças citadas, os vínculos
/// do código, as peças dos GTINs e os conflitos abertos da chave). Se qualquer uma mudar, a impressão muda.
fn impressao_da_pendencia(conn: &Connection, p: &PendenciaLida, destino: &Destino) -> Resultado<String> {
    let mut h = Sha256::new();
    let mut linha = |s: String| {
        h.update(s.as_bytes());
        h.update(b"\n");
    };
    linha(format!("p\t{}\t{}\t{}\t{}", p.id, p.situacao, p.lote_id.clone().unwrap_or_default(), p.motivo));
    linha(format!("d\t{}", destino.texto()));
    // T099 (Astra #8): os dados da nota que a aplicação do lote grava na peça (lote.rs) e os que identificam o item.
    // Reimportar a nota entre a prévia e o clique muda a impressão, e o lote é recusado como "mudou".
    let dados: Option<String> = conn
        .query_row(
            "SELECT json_array(descricao, codigo_fornecedor, gtins_json, unidade, ncm, cest, origem_fiscal, cst_pis,
                    valor_unitario, quantidade, fornecedor_id)
               FROM xml_pendencia_identificacao WHERE id = ?1",
            [&p.id],
            |l| l.get(0),
        )
        .optional()?;
    linha(format!("x\t{}", dados.unwrap_or_default()));
    let pecas: BTreeSet<String> = destino.pecas().into_iter().collect();
    for pid in pecas {
        let estado: Option<(i64, String)> = conn
            .query_row("SELECT ativo, atualizado_em FROM produto WHERE id = ?1", [&pid], |l| Ok((l.get(0)?, l.get(1)?)))
            .optional()?;
        let raiz = crate::estoque::raiz(conn, &pid)?;
        linha(format!("peca\t{pid}\t{estado:?}\t{raiz}"));
    }
    let compacto = p.compacto();
    let mut stmt = conn.prepare_cached(
        "SELECT f.fornecedor_id, f.produto_id, f.fator FROM produto_fornecedor f JOIN pessoa p ON p.id = f.fornecedor_id
          WHERE p.documento = ?1 AND f.codigo_compacto = ?2 ORDER BY 1, 2",
    )?;
    let vinculos: Vec<(String, String, i64)> = stmt
        .query_map(params![p.fornecedor_documento, compacto], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (f, pid, fator) in &vinculos {
        linha(format!("v\t{f}\t{pid}\t{fator}"));
        let conflitos: i64 = conn.query_row(
            "SELECT count(*) FROM sync_conflito WHERE tabela = 'produto_fornecedor' AND resolvido_em IS NULL
               AND chave = json_array(?1, ?2)",
            params![f, compacto],
            |l| l.get(0),
        )?;
        linha(format!("c\t{f}\t{conflitos}"));
    }
    for c in p.codigos_gtin() {
        let pecas = codigos::ids_com_codigo(conn, &c.gtin, &c.origem)?;
        linha(format!("g\t{}\t{}\t{}", c.origem, c.gtin, pecas.join(",")));
    }
    Ok(hex(h))
}

/// 024 T119: o destino de agora de uma pendência só, com a impressão dela (a mesma que a triagem dá). Só lê.
pub fn de_agora(conn: &Connection, p: &PendenciaLida) -> Resultado<(Destino, String)> {
    let destino = classificar_pendencia(conn, &Contexto::ler(conn)?, p)?;
    let impressao = impressao_da_pendencia(conn, p, &destino)?;
    Ok((destino, impressao))
}

/// D1: a triagem das pendências pendentes (pelo filtro). Só lê.
pub fn triagem(conn: &Connection, filtro: &Filtro) -> Resultado<Triagem> {
    let ctx = Contexto::ler(conn)?;
    let mut stmt = conn.prepare(&format!(
        "{SQL_PENDENCIA} WHERE situacao = 'pendente'
            AND (?1 IS NULL OR fornecedor_documento = ?1) AND (?2 IS NULL OR chave_nfe = ?2)
          ORDER BY id"
    ))?;
    let pendencias: Vec<PendenciaLida> =
        stmt.query_map(params![filtro.fornecedor_documento, filtro.chave_nfe], da_linha)?.collect::<Result<_, _>>()?;
    let mut itens = Vec::with_capacity(pendencias.len());
    let mut contagem = Contagem::default();
    let mut por_motivo: BTreeMap<String, i64> = BTreeMap::new();
    let mut por_fornecedor: BTreeMap<String, Contagem> = BTreeMap::new();
    let mut geral = Sha256::new();
    for p in &pendencias {
        let destino = classificar_pendencia(conn, &ctx, p)?;
        let impressao = impressao_da_pendencia(conn, p, &destino)?;
        geral.update(format!("{}:{impressao}\n", p.id).as_bytes());
        contagem.somar(&destino);
        por_fornecedor.entry(p.fornecedor_documento.clone()).or_default().somar(&destino);
        if let Destino::Escolha { motivo, .. } = &destino {
            *por_motivo.entry(motivo.clone()).or_default() += 1;
        }
        itens.push(Classificada {
            pendencia_id: p.id.clone(),
            fornecedor_documento: p.fornecedor_documento.clone(),
            destino,
            impressao,
        });
    }
    let impressao = hex(geral);
    let mut chave = Sha256::new();
    let ids: Vec<&str> = itens
        .iter()
        .filter(|c| matches!(c.destino, Destino::Certeza { .. }))
        .map(|c| c.pendencia_id.as_str())
        .collect();
    chave.update(ids.join("\n").as_bytes());
    chave.update(b"\0");
    chave.update(impressao.as_bytes());
    Ok(Triagem { itens, contagem, por_motivo, por_fornecedor, impressao, chave_certezas: hex(chave) })
}

// ------------------------------------------------------------------------------------------- a página (T034)

/// R1.31: o maior tamanho de uma página.
pub const PAGINA_MAX: usize = 200;

/// R1.31: onde a página parou. A ordem é `criado_em DESC, id ASC`; o `id` desempata as pendências criadas no mesmo
/// instante (M-42), para nenhuma repetir nem faltar na divisa das páginas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub criado_em: String,
    pub id: String,
}

/// O pedido de uma página: o filtro da triagem, o monte (vazio: todos), onde a anterior parou e quantas.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PedidoPagina {
    #[serde(flatten)]
    pub filtro: Filtro,
    /// "certeza", "nova", "escolha" ou "gerente".
    pub destino: Option<String>,
    /// 024 T011: o texto digitado, em todas as pendências pendentes do filtro, e não só nas já carregadas.
    pub busca: Option<String>,
    pub depois_de: Option<Cursor>,
    /// Até `PAGINA_MAX`; vazio ou maior: `PAGINA_MAX`.
    pub quantidade: Option<usize>,
}

/// Uma linha da página: a pendência, o destino de agora (com as candidatas), o nome proposto (D9) e a marca "vale
/// conferir" (D10). O `no_xml` é sempre a descrição como veio: o Rustinho nunca escreve um nome que não esteja nele.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinhaDaPagina {
    pub pendencia_id: String,
    pub criado_em: String,
    pub motivo_gravado: String,
    pub fornecedor_documento: String,
    pub fornecedor_nome: String,
    pub codigo_fornecedor: String,
    pub numero_nfe: String,
    #[serde(flatten)]
    pub destino: Destino,
    pub nome_proposto: String,
    /// D9: o código original tirado da descrição (vazio fora da regra).
    pub codigo_original: String,
    pub no_xml: String,
    pub vale_conferir: bool,
}

/// Uma página e onde ela parou (vazio: acabou).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pagina {
    pub itens: Vec<LinhaDaPagina>,
    pub depois_de: Option<Cursor>,
    /// 024 T119: quantas a pessoa resolve (as do aviso e do selo) e quantas esperam o gerente, no cadastro inteiro.
    pub total: i64,
    pub com_gerente: i64,
}

pub fn nome_do_destino(d: &Destino) -> &'static str {
    match d {
        Destino::Certeza { .. } => "certeza",
        Destino::Nova => "nova",
        Destino::Escolha { .. } => "escolha",
        Destino::Gerente { .. } => "gerente",
    }
}

/// R1.31: a consulta da página (o teste confere o plano com os índices da 0038).
pub(crate) fn sql_pagina() -> String {
    format!(
        "{SQL_PENDENCIA} WHERE situacao = 'pendente'
            AND (?1 IS NULL OR fornecedor_documento = ?1) AND (?2 IS NULL OR chave_nfe = ?2)
            AND (?3 IS NULL OR criado_em < ?3 OR (criado_em = ?3 AND id > ?4))
          ORDER BY criado_em DESC, id ASC LIMIT ?5"
    )
}

/// 024 T011: a pendência casa com o texto digitado? No que a linha mostra (a descrição, o fornecedor, o código dele e a
/// nota), nos códigos de barras e no documento do fornecedor.
fn casa_com(busca: &mut Busca, p: &PendenciaLida) -> bool {
    let texto = format!("{} {} {} nf {}", p.descricao, p.fornecedor_nome, p.codigo_fornecedor, p.numero_nfe);
    let codigos: Vec<String> = [&p.codigo_fornecedor, &p.gtin_comercial, &p.gtin_tributavel]
        .into_iter()
        .chain(p.gtins.iter().map(|g| &g.codigo))
        .map(|c| texto::compactar(c))
        .filter(|c| !c.is_empty())
        .collect();
    busca.acha(&texto, &codigos, &p.fornecedor_documento)
}

/// R1.31: uma página das pendências pendentes, em ordem estável. Com o filtro de monte ou a busca, varre (de
/// `PAGINA_MAX` em `PAGINA_MAX`) até juntar a página ou acabar; o cursor devolvido é o da última pendência olhada,
/// mesmo que ela não tenha entrado, para a próxima página não olhar de novo. Só lê.
pub fn pagina(conn: &Connection, pedido: &PedidoPagina) -> Resultado<Pagina> {
    // Revisão 20 (N-4): o contrato diz "destino vazio = todos"; o monte vazio vale como nenhum filtro.
    let monte = pedido.destino.as_deref().filter(|d| !d.is_empty());
    if let Some(d) = monte {
        if !["certeza", "nova", "escolha", "gerente"].contains(&d) {
            return Err(crate::erro::Erro::validacao("Escolha um monte que existe."));
        }
    }
    // Revisão 20 (N-4): quantidade 0 é "sem número", como a ausente: a página cheia, não uma pendência só.
    let quantidade = match pedido.quantidade {
        None | Some(0) => PAGINA_MAX,
        Some(q) => q.min(PAGINA_MAX),
    };
    let mut busca = pedido.busca.as_deref().and_then(Busca::nova);
    let com_gerente = crate::compras::pendencias::contar_em_disputa(conn)?;
    let total = crate::importar::contar_pendencias_ou_erro(conn)? - com_gerente;
    let ctx = Contexto::ler(conn)?;
    let mut stmt = conn.prepare_cached(&sql_pagina())?;
    // Uma a mais: a página cheia já sabe se sobrou alguma.
    let por_vez = PAGINA_MAX + 1;
    let mut cursor = pedido.depois_de.clone();
    let mut itens = Vec::with_capacity(quantidade);
    loop {
        let (c_em, c_id) = match &cursor {
            Some(c) => (Some(c.criado_em.as_str()), Some(c.id.as_str())),
            None => (None, None),
        };
        let lote: Vec<PendenciaLida> = stmt
            .query_map(
                params![pedido.filtro.fornecedor_documento, pedido.filtro.chave_nfe, c_em, c_id, por_vez as i64],
                da_linha,
            )?
            .collect::<Result<_, _>>()?;
        let acabou = lote.len() < por_vez;
        for p in lote {
            let serve = busca.as_mut().is_none_or(|b| casa_com(b, &p));
            if serve && itens.len() == quantidade {
                return Ok(Pagina { itens, depois_de: cursor, total, com_gerente });
            }
            cursor = Some(Cursor { criado_em: p.criado_em.clone(), id: p.id.clone() });
            if !serve {
                continue;
            }
            let destino = classificar_pendencia(conn, &ctx, &p)?;
            if monte.is_some_and(|d| d != nome_do_destino(&destino)) {
                continue;
            }
            let (nome_proposto, codigo_original) = match super::nome_proposto::separar_codigo_grudado(&p.descricao) {
                Some(g) => (g.resto.to_string(), g.codigo.to_string()),
                None => (p.descricao.clone(), String::new()),
            };
            itens.push(LinhaDaPagina {
                vale_conferir: super::nome_proposto::vale_conferir(&nome_proposto),
                pendencia_id: p.id,
                criado_em: p.criado_em,
                motivo_gravado: p.motivo,
                fornecedor_documento: p.fornecedor_documento,
                fornecedor_nome: p.fornecedor_nome,
                codigo_fornecedor: p.codigo_fornecedor,
                numero_nfe: p.numero_nfe,
                destino,
                nome_proposto,
                codigo_original,
                no_xml: p.descricao,
            });
        }
        if acabou {
            return Ok(Pagina { itens, depois_de: None, total, com_gerente });
        }
    }
}
