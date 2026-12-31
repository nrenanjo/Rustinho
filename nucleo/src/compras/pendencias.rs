//! Pendências de identificação dos itens das notas de compra (dev.3.3, passo
//! 3.4; contrato C4 da `ARQUITETURA_ALVO_RUSTINHO.md`): o único módulo que
//! grava em `xml_pendencia_identificacao`, com o mesmo comportamento de antes
//! (as funções vieram do `importar`). A lista, a contagem e a resolução pela
//! tela continuam no `importar`, que chama estas. O descarte com motivo e o
//! fechamento pela decisão de outro caixa são da fase 4 (4.5) e 5 (5.3).
//! 016 (R1.33): a contagem única do assistente e a das disputas ficam aqui, só
//! de leitura, para o `importar`, a `triagem`, os avisos, o menu e os
//! requisitos as usarem sem ciclo entre eles.

use rusqlite::{params, Connection, OptionalExtension};

use crate::erro::{Erro, Resultado};
use crate::nfe_xml::ItemXml;
use crate::{auditoria, documento, tempo, texto};

/// 016 (D1 e D2, passos 1 e 2 da triagem): a disputa entre caixas na chave `(fornecedor, código)` de uma pendência. O
/// fornecedor é o gravado; sem ele, a pessoa pelo documento (como o `importar::pessoa_existe`). A chave é o código
/// compacto gravado; sem ele, o código do fornecedor compactado. Devolve as peças candidatas, ou `None`.
pub(crate) fn disputa_da_chave(
    conn: &Connection,
    fornecedor_id: Option<&str>,
    fornecedor_documento: &str,
    codigo_compacto: &str,
    codigo_fornecedor: &str,
) -> Resultado<Option<Vec<String>>> {
    let fid: Option<String> = match fornecedor_id.filter(|f| !f.is_empty()) {
        Some(f) => Some(f.to_string()),
        None if !fornecedor_documento.is_empty() => conn
            .query_row("SELECT id FROM pessoa WHERE documento = ?1 AND documento <> ''", [fornecedor_documento], |l| {
                l.get(0)
            })
            .optional()?,
        None => None,
    };
    let compacto =
        if codigo_compacto.is_empty() { texto::compactar(codigo_fornecedor) } else { codigo_compacto.to_string() };
    match fid {
        Some(f) if !compacto.is_empty() => crate::catalogo::codigos::fornecedor_em_disputa(conn, &f, &compacto),
        _ => Ok(None),
    }
}

/// R1.33 e D24 (P-23): o número único de pendências que o assistente resolve: as `'pendente'` fora da disputa entre
/// caixas (as disputas aparecem só na notificação `conflitos`; as descartadas não são `'pendente'`). Alimenta o aviso
/// `xml_pendencias`, o selo do menu e a faixa de Peças.
pub fn contar_para_assistente(conn: &Connection) -> Resultado<i64> {
    Ok(contagem_dos_avisos(conn)?.0)
}

/// A mesma leitura separa o que vai ao assistente do que espera o gerente.
pub(crate) fn contagem_dos_avisos(conn: &Connection) -> Resultado<(i64, i64)> {
    let total: i64 =
        conn.query_row("SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'", [], |l| {
            l.get(0)
        })?;
    let disputas = contar_em_disputa(conn)?;
    Ok((total - disputas, disputas))
}

/// R1.10 (N-33): quantas `'pendente'` têm a ligação do fornecedor em disputa entre caixas (o gerente escolhe nas
/// Diferenças entre caixas; o requisito `pecas.disputa` espera chegar a zero). Sem nenhum conflito aberto de ligação
/// do fornecedor não há disputa possível, e nada é lido linha a linha.
///
/// Revisão 22 (achado 3): os conflitos abertos são lidos uma vez só, e a classificação (`disputa_da_chave`) roda só
/// para a pendência cuja chave tem conflito aberto; antes cada pendente percorria todos os conflitos (a tabela não
/// tem índice pela chave). O resultado é o mesmo: sem conflito na chave a resposta era sempre "sem disputa".
pub fn contar_em_disputa(conn: &Connection) -> Resultado<i64> {
    let abertas: std::collections::HashSet<(String, String)> = conn
        .prepare(
            "SELECT DISTINCT CAST(json_extract(chave, '$[0]') AS TEXT), CAST(json_extract(chave, '$[1]') AS TEXT)
               FROM sync_conflito
              WHERE tabela = 'produto_fornecedor' AND resolvido_em IS NULL AND json_valid(chave)",
        )?
        .query_map([], |l| Ok((l.get::<_, Option<String>>(0)?, l.get::<_, Option<String>>(1)?)))?
        .filter_map(|r| match r {
            Ok((Some(f), Some(c))) => Some(Ok((f, c))),
            Ok(_) => None,
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_, _>>()?;
    if abertas.is_empty() {
        return Ok(0);
    }
    // Os documentos dos fornecedores com conflito aberto: a pendência sem fornecedor gravado só pode estar em
    // disputa se o documento dela for de um deles.
    let mut documentos = std::collections::HashSet::new();
    let mut doc_do = conn.prepare_cached("SELECT documento FROM pessoa WHERE id = ?1 AND documento <> ''")?;
    for f in abertas.iter().map(|(f, _)| f).collect::<std::collections::HashSet<_>>() {
        if let Some(d) = doc_do.query_row([f], |l| l.get::<_, String>(0)).optional()? {
            documentos.insert(d);
        }
    }
    let mut stmt = conn.prepare(
        "SELECT fornecedor_id, fornecedor_documento, codigo_compacto, codigo_fornecedor
           FROM xml_pendencia_identificacao WHERE situacao = 'pendente'",
    )?;
    let chaves: Vec<(Option<String>, String, String, String)> =
        stmt.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    let mut em_disputa = 0;
    for (fid, doc, compacto, codigo) in &chaves {
        let pode = match fid.as_deref().filter(|f| !f.is_empty()) {
            Some(f) => {
                let c = if compacto.is_empty() { texto::compactar(codigo) } else { compacto.clone() };
                abertas.contains(&(f.to_string(), c))
            }
            None => !doc.is_empty() && documentos.contains(doc),
        };
        if pode && disputa_da_chave(conn, fid.as_deref(), doc, compacto, codigo)?.is_some() {
            em_disputa += 1;
        }
    }
    Ok(em_disputa)
}

/// R6 (D-AUD-5, decisão do proprietário de 25/11/2026): descarta uma pendência de identificação aberta, com o
/// motivo. A pendência sai da lista (importar um ano de notas não deixa milhares dela para sempre), e o que ela
/// dizia (fornecedor, código, descrição, nota) fica no registro, com o motivo e quem descartou. Quem pode: o
/// gerente (DP-13, alternativa recomendada; a permissão é conferida no comando).
///
/// 016 T032 (D27): o descarte não apaga mais a pendência: ela fica `'descartada'`, LEMBRADA (a mesma não volta na
/// próxima nota, veja [`registrar_pendencia_xml`]), com quem, onde, o motivo e o lote (o desfazer a traz de volta). O
/// item da compra não é decidido (T2-5). A auditoria é a de sempre.
pub(crate) fn descartar_no_lote(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    motivo: &str,
    lote_id: Option<&str>,
) -> Resultado<()> {
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga por que descartar esta pendência."));
    }
    if texto::tamanho(&motivo) > 200 {
        return Err(Erro::campo("motivo", "Use no máximo 200 letras."));
    }
    let linha: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT fornecedor_nome, codigo_fornecedor, descricao, numero_nfe, chave_nfe
               FROM xml_pendencia_identificacao WHERE id = ?1 AND situacao = 'pendente'",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    let Some((fornecedor, codigo, descricao, numero, chave)) = linha else {
        return Err(Erro::validacao("Esta pendência já foi resolvida ou descartada."));
    };
    conn.execute(
        "UPDATE xml_pendencia_identificacao
            SET situacao = 'descartada', resolvido_em = ?2, resolvido_por = ?3, dispositivo = ?4, lote_id = ?5,
                acao_resolucao = 'descartar', motivo_descarte = ?6
          WHERE id = ?1",
        params![id, tempo::agora(), usuario_id, dispositivo, lote_id, motivo],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "xml_pendencia.descartar",
        "xml_pendencia",
        id,
        &[
            format!("{fornecedor} · código {codigo} · {descricao}"),
            format!("NF-e {numero} ({chave})"),
            format!("Motivo: {motivo}"),
        ],
    )?;
    Ok(())
}

/// Abre a pendência de identificação de um item da nota (ou atualiza a que
/// já está aberta para o mesmo fornecedor, código e descrição: não duplica).
/// `valor_unitario`: o do item com os impostos (`importar::valor_unitario`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn registrar_pendencia_xml(
    conn: &Connection,
    fornecedor_id: Option<&str>,
    fornecedor_doc: &str,
    fornecedor_nome: &str,
    chave_nfe: &str,
    numero_nfe: &str,
    emissao_nfe: &str,
    item: &ItemXml,
    valor_unitario: i64,
    motivo: &str,
    candidatos: &[String],
) -> Resultado<String> {
    let doc_limpo = documento::limpar(fornecedor_doc);
    let compacto = texto::compactar(&item.codigo);
    let desc_comp = texto::compactar(&item.descricao);
    let gtins_json = serde_json::to_string(&item.gtins).unwrap_or_else(|_| "[]".to_string());
    let candidatos_json = serde_json::to_string(candidatos).unwrap_or_else(|_| "[]".to_string());
    let v_unit = valor_unitario;

    // 016 T032 (D27): o item descartado fica lembrado: a mesma pendência não volta. Lembra pelo fornecedor + código
    // compacto + descrição compacta (sem código, pelo fornecedor + descrição): o código que o fornecedor reusou numa
    // peça de outra descrição volta a ser perguntado.
    if let Some(id) = descartada_lembrada(conn, &doc_limpo, &compacto, &desc_comp)? {
        return Ok(id);
    }

    // Se já foi resolvida anteriormente para o mesmo fornecedor + código (sem ambiguidade),
    // ou se já existe pendência aberta para o mesmo fornecedor + código + descrição, não duplica.
    let mut stmt = conn.prepare_cached(
        "SELECT id, descricao FROM xml_pendencia_identificacao
          WHERE situacao = 'pendente'
            AND fornecedor_documento = ?1
            AND codigo_compacto = ?2",
    )?;
    let abertas: Vec<(String, String)> =
        stmt.query_map(params![doc_limpo, compacto], |l| Ok((l.get(0)?, l.get(1)?)))?.collect::<Result<_, _>>()?;
    if let Some((id_existente, _)) = abertas.into_iter().find(|(_, d)| texto::compactar(d) == desc_comp) {
        // A emissão da nota vem validada em AAAA-MM-DD. Reimportar uma nota
        // anterior não troca a origem, a quantidade nem o custo que a tela mostra.
        conn.execute(
            "update xml_pendencia_identificacao
                set fornecedor_id = COALESCE(?2, fornecedor_id),
                    fornecedor_nome = CASE WHEN ?3 <> '' THEN ?3 ELSE fornecedor_nome END,
                    chave_nfe = CASE WHEN ?4 <> '' THEN ?4 ELSE chave_nfe END,
                    numero_nfe = CASE WHEN ?5 <> '' THEN ?5 ELSE numero_nfe END,
                    emissao_nfe = CASE WHEN ?6 <> '' THEN ?6 ELSE emissao_nfe END,
                    gtin_comercial = ?7,
                    origem_comercial = ?8,
                    gtin_tributavel = ?9,
                    origem_tributavel = ?10,
                    gtins_json = ?11,
                    ncm = ?12,
                    cest = ?13,
                    cfop = ?14,
                    unidade = ?15,
                    origem_fiscal = ?16,
                    cst_icms = ?17,
                    cst_pis = ?18,
                    quantidade = ?19,
                    valor_unitario = ?20,
                    motivo = CASE WHEN ?21 = 'sem_vinculo' AND motivo <> 'sem_vinculo'
                        AND chave_nfe = ?4 AND emissao_nfe = ?6 THEN motivo ELSE ?21 END,
                    candidatos_json = CASE WHEN ?21 = 'sem_vinculo' AND motivo <> 'sem_vinculo'
                        AND chave_nfe = ?4 AND emissao_nfe = ?6 THEN candidatos_json ELSE ?22 END
              where id = ?1 AND emissao_nfe <= ?6",
            params![
                id_existente,
                fornecedor_id,
                fornecedor_nome,
                chave_nfe,
                numero_nfe,
                emissao_nfe,
                item.gtin_comercial,
                item.origem_comercial,
                item.gtin_tributavel,
                item.origem_tributavel,
                gtins_json,
                item.ncm,
                item.cest,
                item.cfop,
                item.unidade,
                item.origem,
                item.cst_icms,
                item.cst_pis,
                item.quantidade,
                v_unit,
                motivo,
                candidatos_json,
            ],
        )?;
        return Ok(id_existente);
    }

    let id = tempo::novo_id();
    conn.execute(
        "insert into xml_pendencia_identificacao (
            id, fornecedor_id, fornecedor_documento, fornecedor_nome, chave_nfe, numero_nfe, emissao_nfe,
            codigo_fornecedor, codigo_compacto, gtin_comercial, origem_comercial, gtin_tributavel, origem_tributavel,
            gtins_json, descricao, descricao_compacta, ncm, cest, cfop, unidade, origem_fiscal, cst_icms, cst_pis, quantidade,
            valor_unitario, motivo, candidatos_json, situacao, criado_em
         ) values (
            ?1, ?2, ?3, ?4, ?5, ?6, ?7,
            ?8, ?9, ?10, ?11, ?12, ?13,
            ?14, ?15, ?28, ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23,
            ?24, ?25, ?26, 'pendente', ?27
         )",
        params![
            id,
            fornecedor_id,
            doc_limpo,
            fornecedor_nome,
            chave_nfe,
            numero_nfe,
            emissao_nfe,
            item.codigo.trim(),
            compacto,
            item.gtin_comercial,
            item.origem_comercial,
            item.gtin_tributavel,
            item.origem_tributavel,
            gtins_json,
            texto::limpar(&item.descricao),
            item.ncm,
            item.cest,
            item.cfop,
            item.unidade,
            item.origem,
            item.cst_icms,
            item.cst_pis,
            item.quantidade,
            v_unit,
            motivo,
            candidatos_json,
            tempo::agora(),
            desc_comp,
        ],
    )?;
    Ok(id)
}

/// 016 T032 (D27): a pendência descartada que lembra este item (fornecedor + código compacto + descrição compacta;
/// sem código, fornecedor + descrição). Sem fornecedor não lembra nada.
pub(crate) fn descartada_lembrada(
    conn: &Connection,
    fornecedor_doc: &str,
    codigo_compacto: &str,
    descricao_compacta: &str,
) -> Resultado<Option<String>> {
    if fornecedor_doc.is_empty() {
        return Ok(None);
    }
    Ok(conn
        .query_row(
            "SELECT id FROM xml_pendencia_identificacao
              WHERE situacao = 'descartada' AND fornecedor_documento = ?1 AND codigo_compacto = ?2
                AND descricao_compacta = ?3
              ORDER BY resolvido_em DESC, id LIMIT 1",
            params![fornecedor_doc, codigo_compacto, descricao_compacta],
            |l| l.get(0),
        )
        .optional()?)
}

/// 016 T032: fecha a pendência pelo lote (`resolvida`, com a peça, quem, onde, a ação e o lote).
pub(crate) fn marcar_resolvida_no_lote(
    conn: &Connection,
    id: &str,
    produto_id: &str,
    lote_id: &str,
    acao: &str,
    usuario_id: &str,
    dispositivo: &str,
) -> Resultado<()> {
    conn.execute(
        "UPDATE xml_pendencia_identificacao
            SET situacao = 'resolvida', produto_id = ?2, resolvido_em = ?3, lote_id = ?4, acao_resolucao = ?5,
                resolvido_por = ?6, dispositivo = ?7
          WHERE id = ?1",
        params![id, produto_id, tempo::agora(), lote_id, acao, usuario_id, dispositivo],
    )?;
    Ok(())
}

/// 016 T033 (D5, B1): o desfazer do lote devolve a pendência a `pendente`, com o `lote_id` (a certeza desfeita não volta
/// sozinha). Só a do próprio lote. Devolve quantas voltaram.
pub(crate) fn reabrir_do_lote(conn: &Connection, id: &str, lote_id: &str, dispositivo: &str) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE xml_pendencia_identificacao
            SET situacao = 'pendente', produto_id = NULL, resolvido_em = NULL, resolvido_por = '',
                acao_resolucao = '', motivo_descarte = '', dispositivo = ?3
          WHERE id = ?1 AND lote_id = ?2",
        params![id, lote_id, dispositivo],
    )?)
}

/// 024 T011: as pendências que têm o número deste lote.
pub(crate) fn do_lote(conn: &Connection, lote_id: &str) -> Resultado<Vec<String>> {
    let mut stmt = conn.prepare_cached("SELECT id FROM xml_pendencia_identificacao WHERE lote_id = ?1 ORDER BY id")?;
    let ids = stmt.query_map([lote_id], |l| l.get(0))?.collect::<Result<_, _>>()?;
    Ok(ids)
}

/// 024 T011: o código do fornecedor e os GTINs como estão gravados na pendência: a peça nova com a identificação corrigida
/// troca os dois ([`marcar_resolvida_com_correcao`]), e o desfazer os devolve.
pub(crate) fn identificacao(conn: &Connection, id: &str) -> Resultado<Option<(String, String)>> {
    Ok(conn
        .query_row("SELECT codigo_fornecedor, gtins_json FROM xml_pendencia_identificacao WHERE id = ?1", [id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?)
}

/// A nota ganhou o fornecedor: as pendências dela também.
pub(super) fn dar_fornecedor(conn: &Connection, fornecedor: &str, documento: &str, chave: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE xml_pendencia_identificacao SET fornecedor_id = ?1
          WHERE fornecedor_documento = ?2 AND fornecedor_id IS NULL AND chave_nfe = ?3",
        params![fornecedor, documento, chave],
    )?;
    Ok(())
}

pub(crate) fn voltar_identificacao(conn: &Connection, id: &str, codigo: &str, gtins_json: &str) -> Resultado<()> {
    conn.execute(
        "UPDATE xml_pendencia_identificacao SET codigo_fornecedor = ?2, gtins_json = ?3 WHERE id = ?1",
        params![id, codigo, gtins_json],
    )?;
    Ok(())
}

/// 016 T032 (D5): as irmãs (as pendentes do mesmo fornecedor, código e descrição) fechadas pelo lote, com o lote. O
/// mesmo filtro de [`resolver_pendencias_do_item`]. Devolve os ids fechados.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolver_irmas_no_lote(
    conn: &Connection,
    fornecedor_id: &str,
    codigo_fornecedor: &str,
    descricao: &str,
    produto_id: &str,
    lote_id: &str,
    usuario_id: &str,
    dispositivo: &str,
    do_lote: &std::collections::BTreeSet<&str>,
) -> Resultado<Vec<String>> {
    let compacto = texto::compactar(codigo_fornecedor);
    if compacto.is_empty() {
        return Ok(Vec::new());
    }
    let desc_comp = texto::compactar(descricao);
    let doc: String = conn
        .query_row("SELECT documento FROM pessoa WHERE id = ?1", [fornecedor_id], |l| l.get(0))
        .optional()?
        .unwrap_or_default();
    let mut stmt = conn.prepare_cached(
        "SELECT id, descricao FROM xml_pendencia_identificacao
          WHERE situacao = 'pendente'
            AND (fornecedor_id = ?1 OR (?2 <> '' AND fornecedor_documento = ?2))
            AND codigo_compacto = ?3",
    )?;
    let linhas: Vec<(String, String)> = stmt
        .query_map(params![fornecedor_id, doc, compacto], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let mut fechadas = Vec::new();
    for (id, desc) in linhas {
        // 11/12 (revisão Sonnet da T032, nota 6): uma linha do próprio lote não é irmã: fica com a ação dela (e não
        // é contada duas vezes).
        if do_lote.contains(id.as_str()) {
            continue;
        }
        if texto::compactar(&desc) == desc_comp {
            marcar_resolvida_no_lote(conn, &id, produto_id, lote_id, "irma", usuario_id, dispositivo)?;
            fechadas.push(id);
        }
    }
    Ok(fechadas)
}

/// Fecha as pendências abertas do mesmo fornecedor, código e descrição com a
/// peça escolhida. A06 (D-13): antes, a descrição só contava quando o motivo era
/// "código repetido", e uma resolução fechava as pendências de outra peça.
pub(crate) fn resolver_pendencias_do_item(
    conn: &Connection,
    fornecedor_id: &str,
    codigo_fornecedor: &str,
    descricao: &str,
    produto_id: &str,
) -> Resultado<()> {
    let compacto = texto::compactar(codigo_fornecedor);
    // A01 (e G04, sem mudar o esquema): um código só de símbolos ("---")
    // compacta para vazio e não identifica item nenhum; fechar "as do mesmo
    // código" fecharia as de outros itens. Quem chamou fecha a sua à parte.
    if compacto.is_empty() {
        return Ok(());
    }
    let desc_comp = texto::compactar(descricao);
    let doc: String = conn
        .query_row("SELECT documento FROM pessoa WHERE id = ?1", [fornecedor_id], |l| l.get(0))
        .optional()?
        .unwrap_or_default();
    let mut stmt = conn.prepare_cached(
        "SELECT id, descricao FROM xml_pendencia_identificacao
          WHERE situacao = 'pendente'
            AND (fornecedor_id = ?1 OR (?2 <> '' AND fornecedor_documento = ?2))
            AND codigo_compacto = ?3",
    )?;
    let linhas: Vec<(String, String)> = stmt
        .query_map(params![fornecedor_id, doc, compacto], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    let agora = tempo::agora();
    for (pid_pend, desc_pend) in linhas {
        if texto::compactar(&desc_pend) == desc_comp {
            conn.execute(
                "update xml_pendencia_identificacao
                    set situacao = 'resolvida', produto_id = ?2, resolvido_em = ?3
                  where id = ?1",
                params![pid_pend, produto_id, agora],
            )?;
        }
    }
    Ok(())
}

/// Marca a pendência como resolvida com a peça escolhida.
pub(crate) fn marcar_resolvida(conn: &Connection, id: &str, produto_id: &str, agora: &str) -> Resultado<()> {
    conn.execute(
        "update xml_pendencia_identificacao
            set situacao = 'resolvida', produto_id = ?2, resolvido_em = ?3
          where id = ?1",
        params![id, produto_id, agora],
    )?;
    Ok(())
}

/// T111 (Achado 3): marca a pendência como resolvida gravando o código do
/// fornecedor corrigido pelo usuário (inclusive vazio `""`) e limpando os
/// GTINs antigos quando o usuário editou a identificação, preservando
/// `codigo_compacto` original para que os rascunhos de compra em aberto sejam
/// religados e saibam que não devem regravar o código/GTIN antigos do XML.
pub(crate) fn marcar_resolvida_com_correcao(
    conn: &Connection,
    id: &str,
    produto_id: &str,
    agora: &str,
    codigo_corrigido: &str,
    gtins_json_corrigido: &str,
) -> Resultado<()> {
    conn.execute(
        "update xml_pendencia_identificacao
            set situacao = 'resolvida', produto_id = ?2, resolvido_em = ?3,
                codigo_fornecedor = ?4, gtins_json = ?5
          where id = ?1",
        params![id, produto_id, agora, codigo_corrigido, gtins_json_corrigido],
    )?;
    Ok(())
}

/// Verifica se existe algum item pendente (`acao = ''`) em outra compra em
/// rascunho aguardando a mesma combinação `(fornecedor_id, codigo_compacto,
/// descricao_compacta)`. Devolve o item da nota de emissão mais recente.
fn outro_rascunho_pendente(
    conn: &Connection,
    chave_excluir: &str,
    fornecedor_id: &str,
    codigo_compacto: &str,
    descricao_compacta: &str,
) -> Resultado<Option<String>> {
    if fornecedor_id.is_empty() {
        return Ok(None);
    }
    let mut stmt = conn.prepare_cached(
        "SELECT i.id, i.codigo_fornecedor, i.descricao
           FROM compra_item i JOIN compra c ON c.id = i.compra_id
          WHERE c.situacao = 'rascunho'
            AND c.chave <> ?1
            AND c.fornecedor_id = ?2
            AND i.acao = ''
          ORDER BY c.emissao DESC, c.criado_em DESC, c.id DESC, i.ordem DESC",
    )?;
    let linhas = stmt.query_map(params![chave_excluir, fornecedor_id], |l| {
        Ok((l.get::<_, String>(0)?, l.get::<_, String>(1)?, l.get::<_, String>(2)?))
    })?;
    for linha in linhas {
        let (id, cod, desc) = linha?;
        if texto::compactar(&cod) == codigo_compacto && texto::compactar(&desc) == descricao_compacta {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

/// A origem e os dados usados para criar a ficha têm de vir do mesmo item.
/// Usar a unidade da nota, sem aplicar conversão de embalagem nem frete extra.
fn retomar_item(conn: &Connection, pendencia: &str, item: &str) -> Resultado<()> {
    let dados = conn.query_row(
        "SELECT quantidade, valor_produtos, frete, seguro, outras, ipi, icms_st, desconto
           FROM compra_item WHERE id = ?1",
        [item],
        |r| {
            Ok(ItemXml {
                quantidade: r.get(0)?,
                valor_produtos: r.get(1)?,
                frete: r.get(2)?,
                seguro: r.get(3)?,
                outras: r.get(4)?,
                ipi: r.get(5)?,
                icms_st: r.get(6)?,
                desconto: r.get(7)?,
                ..Default::default()
            })
        },
    )?;
    let valor = crate::nfe_xml::valor_unitario(&dados, true);
    conn.execute(
        "UPDATE xml_pendencia_identificacao AS pend
            SET chave_nfe=c.chave, numero_nfe=c.numero, emissao_nfe=c.emissao,
                descricao=i.descricao, codigo_fornecedor=i.codigo_fornecedor,
                motivo=COALESCE(json_extract(i.pendencia_inicial,'$.motivo'),'sem_vinculo'),
                candidatos_json=COALESCE(json_extract(i.pendencia_inicial,'$.candidatas'),'[]'),
                quantidade=i.quantidade, valor_unitario=?3, unidade=i.unidade,
                gtin_comercial=CASE WHEN i.origem_gtin='' AND i.gtin=i.gtin_tributavel THEN '' ELSE i.gtin END,
                origem_comercial=i.origem_gtin, gtin_tributavel=i.gtin_tributavel,
                origem_tributavel=i.origem_gtin_tributavel, gtins_json=i.gtins_json,
                ncm=i.ncm, cest=i.cest, cfop=i.cfop, origem_fiscal=i.origem, cst_icms=i.cst_icms, cst_pis=i.cst_pis
           FROM compra_item i JOIN compra c ON c.id=i.compra_id
          WHERE pend.id=?1 AND i.id=?2",
        params![pendencia, item, valor],
    )?;
    Ok(())
}

/// T111 (Achado 8): após descartar um rascunho de compra, remove as pendências
/// abertas ligadas exclusivamente àquela NF-e (se outro rascunho ainda depende
/// do mesmo item, retoma os dados dessa outra compra).
pub(crate) fn limpar_pendencias_da_nota_descartada(conn: &Connection, chave_nfe: &str) -> Resultado<()> {
    if chave_nfe.is_empty() {
        return Ok(());
    }
    let mut stmt = conn.prepare_cached(
        "SELECT id, COALESCE(fornecedor_id, ''), codigo_compacto, descricao_compacta
           FROM xml_pendencia_identificacao
          WHERE situacao = 'pendente' AND chave_nfe = ?1",
    )?;
    let linhas: Vec<(String, String, String, String)> =
        stmt.query_map([chave_nfe], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?)))?.collect::<Result<_, _>>()?;
    for (pid, fid, cod_comp, desc_comp) in linhas {
        if let Some(item) = outro_rascunho_pendente(conn, chave_nfe, &fid, &cod_comp, &desc_comp)? {
            retomar_item(conn, &pid, &item)?;
        } else {
            conn.execute("delete from xml_pendencia_identificacao where id = ?1", [&pid])?;
        }
    }
    Ok(())
}

/// T111 (Achado 8): quando um item pendente é marcado como `"ignorar"` e a
/// compra é lançada, remove a pendência aberta daquele item caso nenhum outro
/// rascunho de compra esteja esperando por ele.
pub(crate) fn fechar_pendencia_item_ignorado(
    conn: &Connection,
    fornecedor_id: &str,
    chave_nfe: &str,
    codigo_fornecedor: &str,
    descricao: &str,
) -> Resultado<()> {
    let compacto = texto::compactar(codigo_fornecedor);
    let desc_comp = texto::compactar(descricao);
    let doc: String = if fornecedor_id.is_empty() {
        String::new()
    } else {
        conn.query_row("SELECT documento FROM pessoa WHERE id = ?1", [fornecedor_id], |l| l.get(0))
            .optional()?
            .unwrap_or_default()
    };
    // Trazer cadastros também cria pendências, sem um rascunho em Compras.
    // Ignorar uma linha daqui não encerra a de outra nota com o mesmo código.
    let mut stmt = conn.prepare_cached(
        "SELECT id FROM xml_pendencia_identificacao
          WHERE situacao = 'pendente'
            AND (fornecedor_id = ?1 OR (?2 <> '' AND fornecedor_documento = ?2))
            AND chave_nfe = ?3
            AND codigo_compacto = ?4
            AND descricao_compacta = ?5",
    )?;
    let ids: Vec<String> = stmt
        .query_map(params![fornecedor_id, doc, chave_nfe, compacto, desc_comp], |l| l.get(0))?
        .collect::<Result<_, _>>()?;
    if ids.is_empty() {
        return Ok(());
    }
    if let Some(item) = outro_rascunho_pendente(conn, chave_nfe, fornecedor_id, &compacto, &desc_comp)? {
        for pid in ids {
            retomar_item(conn, &pid, &item)?;
        }
    } else {
        for pid in ids {
            conn.execute("delete from xml_pendencia_identificacao where id = ?1", [&pid])?;
        }
    }
    Ok(())
}

/// R13 (DP-42): as pendências de identificação do XML deste caixa que apontam para a peça juntada (D) passam para a
/// raiz (K), no produto e na lista de candidatas. (São locais: cada caixa acerta as dele; a raiz na entrada cobre o
/// resto.)
pub fn passar_para_juncao(conn: &Connection, d: &str, k: &str) -> Resultado<usize> {
    let a = conn.execute(
        "UPDATE xml_pendencia_identificacao SET produto_id = ?2 WHERE produto_id = ?1",
        rusqlite::params![d, k],
    )?;
    let b = conn.execute(
        "UPDATE xml_pendencia_identificacao SET candidatos_json = replace(candidatos_json, '\"' || ?1 || '\"', '\"' || ?2 || '\"')
          WHERE instr(candidatos_json, '\"' || ?1 || '\"') > 0",
        rusqlite::params![d, k],
    )?;
    Ok(a + b)
}
