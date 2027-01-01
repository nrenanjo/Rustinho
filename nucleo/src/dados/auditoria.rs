//! Histórico de quem fez o quê (auditoria).

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::erro::Resultado;
use crate::tempo;

/// Registra uma ação. `detalhes` são frases curtas, como
/// "Preço Revenda: 85,00 → 89,90".
pub fn registrar(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: Option<&str>,
    acao: &str,
    entidade: &str,
    entidade_id: &str,
    detalhes: &[String],
) -> Resultado<()> {
    // Guardado: mudar uma tabela de preço grava uma linha destas para cada peça.
    conn.prepare_cached(
        "INSERT INTO auditoria (id, quando, usuario_id, dispositivo, acao, entidade, entidade_id, detalhes)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )?
    .execute(params![
        tempo::novo_id(),
        tempo::agora(),
        usuario_id,
        dispositivo,
        acao,
        entidade,
        entidade_id,
        serde_json::to_string(detalhes).unwrap_or_default(),
    ])?;
    Ok(())
}

/// Um item do histórico, pronto para mostrar.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Registro {
    pub quando: String,
    pub usuario: String,
    pub acao: String,
    /// Frase curta: "cadastrou a peça", "alterou"...
    pub descricao: String,
    pub detalhes: Vec<String>,
}

/// Últimos registros de uma entidade (uma peça, um usuário...).
pub fn historico(conn: &Connection, entidade: &str, entidade_id: &str, limite: i64) -> Resultado<Vec<Registro>> {
    let mut consulta = conn.prepare_cached(
        "SELECT a.quando, COALESCE(u.nome, ''), a.acao, a.detalhes
           FROM auditoria a LEFT JOIN usuario u ON u.id = a.usuario_id
          WHERE a.entidade = ?1 AND a.entidade_id = ?2
          ORDER BY a.quando DESC, a.id DESC
          LIMIT ?3",
    )?;
    let linhas = consulta.query_map(params![entidade, entidade_id, limite], |l| {
        let acao: String = l.get(2)?;
        let detalhes: String = l.get(3)?;
        Ok(Registro {
            quando: l.get(0)?,
            usuario: l.get(1)?,
            descricao: descrever(&acao).to_string(),
            acao,
            detalhes: serde_json::from_str(&detalhes).unwrap_or_default(),
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Um item da auditoria geral (Configurações › Simultaneidade › Histórico).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistroGeral {
    /// "27/10/2026 08:18" no horário daqui.
    pub quando: String,
    pub usuario: String,
    pub dispositivo: String,
    pub acao: String,
    pub descricao: String,
    pub detalhes: Vec<String>,
    /// 9b (C8, dev3.3): de que registro é o evento (para o Histórico filtrar pelo registro exato).
    pub entidade: String,
    pub entidade_id: String,
}

/// Os últimos registros da loja toda (de todos os caixas que já trocaram
/// dados com este), do mais novo para o mais velho.
pub fn recentes(conn: &Connection, limite: i64) -> Resultado<Vec<RegistroGeral>> {
    let mut consulta = conn.prepare_cached(
        "SELECT COALESCE(strftime('%d/%m/%Y %H:%M', a.quando, 'localtime'), a.quando),
                COALESCE(u.nome, ''), a.dispositivo, a.acao, a.detalhes, a.entidade, a.entidade_id
           FROM auditoria a LEFT JOIN usuario u ON u.id = a.usuario_id
          ORDER BY a.quando DESC, a.id DESC
          LIMIT ?1",
    )?;
    let linhas = consulta.query_map(params![limite], |l| {
        let acao: String = l.get(3)?;
        let detalhes: String = l.get(4)?;
        Ok(RegistroGeral {
            quando: l.get(0)?,
            usuario: l.get(1)?,
            dispositivo: l.get(2)?,
            descricao: descrever(&acao).to_string(),
            acao,
            detalhes: serde_json::from_str(&detalhes).unwrap_or_default(),
            entidade: l.get(5)?,
            entidade_id: l.get(6)?,
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Vínculo do fechamento, inclusive quando mudaram a descrição ou categoria da conta.
pub(crate) fn comissoes_de_outros(
    conn: &Connection,
    apenas: Option<&str>,
) -> Resultado<std::collections::BTreeMap<String, String>> {
    let Some(quem) = apenas else { return Ok(Default::default()) };
    let mut q = conn.prepare_cached(
        "SELECT f.conta_pagar_id,c.vencimento FROM comissao_fechamento f
        JOIN conta_pagar c ON c.id=f.conta_pagar_id WHERE f.usuario_id IS NOT ?1 AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1)",
    )?;
    let linhas = q.query_map([quem], |l| Ok((l.get(0)?, l.get(1)?)))?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// O registro completo permanece no banco. O histórico do caixa filtra antes de serializar.
pub(crate) fn recentes_para(conn: &Connection, limite: i64, apenas: Option<&str>) -> Resultado<Vec<RegistroGeral>> {
    let mut lista = recentes(conn, limite)?;
    let Some(eu) = apenas else { return Ok(lista) };
    let ocultas = comissoes_de_outros(conn, Some(eu))?;
    let antigos = conn
        .prepare("SELECT anterior FROM usuario_vinculo WHERE principal=?1")?
        .query_map([eu], |l| l.get::<_, String>(0))?
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    let mut q = conn.prepare_cached(
        "SELECT m.motivo FROM caixa_movimento m JOIN pagamento p
        ON p.caixa_movimento_id=m.id OR (m.origem_tipo='pagamento_estornado' AND p.id=m.origem_id)
        JOIN comissao_fechamento f ON f.conta_pagar_id=p.conta_pagar_id WHERE f.usuario_id IS NOT ?1 AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1)
        UNION SELECT m.descricao FROM movimento_conta m JOIN pagamento p
        ON m.origem_tipo='pagamento_estornado' AND p.id=m.origem_id
        JOIN comissao_fechamento f ON f.conta_pagar_id=p.conta_pagar_id WHERE f.usuario_id IS NOT ?1 AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?1)",
    )?;
    let motivos =
        q.query_map([eu], |l| l.get::<_, String>(0))?.collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    lista.retain_mut(|r| {
        if r.acao.starts_with("comissao.") {
            return r.entidade == "usuario" && (r.entidade_id == eu || antigos.contains(&r.entidade_id));
        }
        if r.entidade == "conta_pagar" && ocultas.contains_key(&r.entidade_id) {
            return false;
        }
        if matches!(r.acao.as_str(), "caixa.sangria" | "caixa.suprimento" | "caixa.caixa_fechado") {
            for detalhe in &r.detalhes {
                if let Some((_, motivo)) = detalhe.split_once(" · ") {
                    if motivos.contains(motivo)
                        || motivo
                            .strip_prefix("Estorno do pagamento: ")
                            .is_some_and(|s| motivos.contains(&format!("Pagamento: {s}")))
                    {
                        return false;
                    }
                }
            }
        }
        if r.entidade == "produto" || (r.entidade == "usuario" && r.entidade_id != eu) {
            r.detalhes.retain(|d| !d.to_lowercase().starts_with("comissão"));
        }
        true
    });
    Ok(lista)
}

/// A reserva sobrevive à restauração. Repor o registro original se ainda
/// não estava na cópia, com os gatilhos de sincronização já ativos.
pub(crate) fn repor_transferencias(atual: &Connection, copia: &Connection) -> Resultado<()> {
    let mut consulta = atual.prepare(
        "SELECT id,quando,usuario_id,dispositivo,acao,entidade,entidade_id,detalhes
         FROM auditoria WHERE acao='fiscal.serie_transferida'",
    )?;
    let mut gravar = copia.prepare(
        "INSERT INTO auditoria(id,quando,usuario_id,dispositivo,acao,entidade,entidade_id,detalhes)
         VALUES (?,?,?,?,?,?,?,?) ON CONFLICT(id) DO NOTHING",
    )?;
    let mut linhas = consulta.query([])?;
    while let Some(linha) = linhas.next()? {
        for i in 0..8 {
            gravar.raw_bind_parameter(i + 1, linha.get::<_, rusqlite::types::Value>(i)?)?;
        }
        gravar.raw_execute()?;
    }
    Ok(())
}

fn descrever(acao: &str) -> &'static str {
    match acao {
        "produto.criar" => "cadastrou a peça",
        "produto.alterar" => "alterou",
        "estoque.ajustar" => "ajustou o estoque",
        "usuario.criar" => "criou o usuário",
        "pessoa.criar" => "cadastrou",
        "pessoa.alterar" => "alterou",
        "compra.fornecedor" => "escolheu o fornecedor da compra",
        "compra.importar" => "importou o XML",
        "compra.entrada" => "deu entrada pela compra",
        "compra.lancar" => "lançou no estoque",
        "compra.estornar" => "estornou",
        "compra.descartar" => "descartou o rascunho da compra",
        // R9 e B-N4 da revisão R2 da 006 (25/11/2026): a troca de dados ligada, desligada e a senha da rede trocada.
        "troca.ligar" => "ligou a troca de dados",
        "troca.desligar" => "desligou a troca de dados",
        "troca.senha" => "trocou a senha da rede",
        // R6 (D-AUD-5, 25/11/2026): o descarte da pendência de identificação do XML, com o motivo.
        "xml_pendencia.descartar" => "descartou a pendência do XML",
        // 016 T032 (N-17): o lote de pendências do XML aplicado de uma vez.
        "xml_lote.aplicar" => "resolveu um lote de pendências do XML",
        // 016 T033 (D5): o lote desfeito.
        "xml_lote.desfazer" => "desfez um lote de pendências do XML",
        "fiscal.regras" => "mudou as regras de ST",
        "fiscal.catalogo" => "corrigiu as regras de ST que vêm com o programa",
        "fiscal.ligar" => "ligou o uso do certificado A3 e a integração fiscal",
        "fiscal.ambiente" => "trocou o ambiente fiscal",
        "fiscal.descoberta" => "confirmou um dado fiscal tirado das notas da loja",
        "fiscal.serie_transferida" => "transferiu uma série de notas para outro caixa",
        "fiscal.desligar" => "desligou o uso do certificado A3 e a integração fiscal",
        "usuario.alterar" => "alterou o usuário",
        "relogio.recuo" => "registrou o recuo do relógio e suspendeu a contagem de inatividade",
        "relogio.confirmar" => "conferiu a data e a hora do computador",
        "usuario.senha_errada" => "autorizou uma tentativa com senha de caixa incorreta",
        "usuario.senha_fora_da_politica" => "entrou com senha fora da política",
        "receber.lancar" => "lançou dívida",
        "receber.receber" => "recebeu",
        "receber.estornar" => "estornou um pagamento",
        "receber.cancelar" => "tirou uma dívida",
        "venda.cancelar" => "cancelou a venda",
        "orcamento.cancelar" => "cancelou o orçamento",
        "pagar.lancar" => "lançou conta a pagar",
        "pagar.alterar" => "corrigiu a conta",
        "pagar.cancelar" => "tirou a conta",
        "pagar.pagar" => "pagou",
        "pagar.estornar" => "estornou um pagamento",
        "pagar.conferir_estorno" => "conferiu o destino do estorno de um pagamento",
        "financeiro.conta" => "salvou a conta da loja",
        "financeiro.movimento" => "lançou movimento",
        "financeiro.transferir" => "transferiu",
        "financeiro.conferir" => "conferiu o saldo",
        "financeiro.estornar" => "estornou movimento",
        "cheque.depositar" => "depositou o cheque",
        "cheque.repassar" => "repassou o cheque",
        "cheque.devolver" => "registrou cheque devolvido",
        "cheque.desfazer" => "voltou o cheque para a carteira",
        "cheque.desfazer_devolucao" => "desfez a devolução do cheque",
        "conflito.compensar" => "fez a compensação pronta do conflito entre caixas",
        "vale.acertar" => "acertou o vale-troca usado além do valor",
        "produto.juntar" => "juntou a peça cadastrada em dobro",
        "produto.juntar_completar" => "completou a junção da peça",
        "produto.juncao_escolher" => "escolheu em qual peça a juntada fica",
        "produto.juncao_reativar" => "tirou a peça do círculo de junções",
        "comissao.alterar" => "alterou o percentual de comissão",
        "comissao.fechar" => "fechou a comissão",
        "comissao.reabrir" => "desfez o fechamento da comissão",
        "encomenda.criar" => "anotou a encomenda",
        "encomenda.pedir" => "pediu a encomenda",
        "encomenda.chegou" => "marcou que a encomenda chegou",
        "encomenda.entregar" => "entregou a encomenda",
        "encomenda.cancelar" => "cancelou a encomenda",
        "encomenda.voltar" => "voltou a encomenda para falta pedir",
        "encomenda.chegou_compra" => "recebeu a encomenda pela compra",
        "encomenda.voltou_estorno" => "voltou a encomenda a esperar (compra estornada)",
        "encomenda.voltou_venda" => "voltou a encomenda a “chegou” (venda cancelada)",
        "estoque.dias" => "mudou os dias da sugestão de compra",
        "backup.restaurar" => "restaurou um backup",
        "caixa.abrir" => "abriu o caixa",
        "caixa.fechar" => "fechou o caixa",
        "caixa.caixa_fechado" => "lançou no Caixa geral (caixa fechado)",
        "caixa.retirar" => "retirou um caixa da loja",
        // Protocolo 4 (0.9.19-dev.2): a aprovação de caixas pelo gerente.
        "aprovar_caixa_raiz" => "registrou o primeiro caixa da loja (aprova os outros)",
        "aprovar_caixa" => "aprovou um caixa na loja (pelo convite)",
        "retirar_caixa_por_chave" => "retirou um caixa da loja",
        "p4_convite_gerado" => "gerou um convite para um caixa novo",
        "p4_convite_cancelado" => "cancelou um convite de caixa novo",
        "p4_convivencia_p3" => "mudou a liberação dos caixas antigos",
        "p4_identidade_nova" => "gerou uma identidade nova para este caixa",
        "p4_aprovar_este_computador" => "aprovou este computador na loja (sem outro computador autorizado)",
        "caixa.readmitir" => "readmitiu um caixa na loja",
        "caixa.sangria" => "fez uma sangria",
        "caixa.suprimento" => "fez um suprimento",
        // 016 T076: o caixa da loja toda (o computador da gaveta escolhido, trocado ou desligado).
        "caixa.loja_toda" => "mudou o caixa da loja toda",
        "loja.documentos" => "informou os dados da loja",
        "categoria.criar" => "criou a categoria",
        "categoria.alterar" => "alterou a categoria",
        "codigos.assumir" => "passou a distribuir as faixas de códigos",
        "codigos.caixa_novo" => "registrou este banco como caixa novo",
        "codigos.computador" => "confirmou o computador deste caixa",
        "codigos.definir" => "deu código aos cadastros a definir",
        "compra.autorizacao" => "conferiu a nota no portal da NF-e",
        "conflito.resolver" => "resolveu uma diferença entre caixas",
        "conflito.manter_todos" => "deixou as diferenças entre caixas como estão",
        "dre.classificacao" => "classificou as categorias do resultado",
        "dre.meta" => "mudou uma meta do resultado",
        "gerente.aperto" => "confirmou a senha do gerente",
        "gerente.liberar" => "digitou a senha do gerente",
        "olho.revelar" => "revelou dados protegidos",
        "gerente.senha_errada" => "errou a senha do gerente",
        "gerente.salvar" => "mudou quem é gerente ou o que só o gerente pode",
        "os.criar" => "abriu a OS",
        "os.situacao" => "mudou a etapa da OS",
        "os.entregar" => "entregou a OS",
        "os.cancelar" => "cancelou a OS",
        "os.devolver_diferenca" => "registrou a devolução da diferença na ordem de serviço",
        "os.conferir_devolucao" => "conferiu uma devolução repetida na ordem de serviço",
        "os.rascunho" => "salvou um rascunho de OS",
        "os.rascunho_excluir" => "excluiu um rascunho de OS",
        "os.alterar" => "alterou a OS",
        "pendencia.arquivar" => "arquivou uma pendência da troca de dados",
        "pessoa.codigo" => "deu código novo ao cadastro",
        "precos.regras" => "mudou a regra de preço",
        // 0.9.20: as tabelas de preço valem para as peças já cadastradas, menos as de preço mudado à mão.
        "precos.reaplicar" => "reaplicou a tabela de preço",
        "precos.tabela" => "mudou o preço pela tabela",
        "precos.acompanhar" => "voltou a acompanhar a tabela de preço",
        "produto.codigo" => "deu código novo à peça",
        "produto.defeito" => "registrou peça com defeito",
        "produto.importar" => "importou cadastros",
        "produto.importar_compra" => "cadastrou peça ao importar compra",
        "produto.desfazer_provisorio" => "removeu peça provisória ao desfazer compra",
        "produto.gtin_importado" => "gravou GTIN do XML na peça",
        "produto.retirar_fornecedor" => "retirou o código do fornecedor",
        "produto.retirar_gtin" | "produto.retirar_barras" => "retirou códigos de barras da peça",
        "unidade.criar" => "cadastrou a unidade",
        // 016 T074 e T075: apagar uma unidade de medida e apagar uma peça.
        "unidade.apagar" => "apagou a unidade",
        "produto.apagar" => "apagou a peça",
        "referencia.aceitar" => "aceitou um registro incompleto como está",
        "trabalho.descartar" => "descartou rascunho de trabalho",
        "trabalho.gerente_abrir" => "abriu trabalho guardado de usuário desativado",
        "trabalho.gerente_anotar" => "anotou mudanças no trabalho guardado de usuário desativado",
        "trabalho.gerente_concluir" => "concluiu trabalho guardado de usuário desativado",
        "trabalho.gerente_descartar" => "descartou trabalho guardado de usuário desativado",
        "venda.devolucao" => "registrou troca ou devolução",
        "venda.devolucao_desfeita" => "desfez a troca ou devolução",
        // BUG-20261224-D2VP: a devolução feita enquanto outra da mesma venda estava arquivada no meio do caminho.
        "venda.devolucao_por_cima" => "registrou devolução enquanto outra da mesma venda estava arquivada",
        "entrar" => "entrou",
        "sair" => "saiu",
        _ => "registrou",
    }
}

#[cfg(test)]
mod testes {
    use super::descrever;

    #[test]
    fn dad10_historico_geral_ordenado_sem_tabela_temporaria() {
        let b = crate::banco::Banco::em_memoria().unwrap();
        for id in ["a", "b", "c"] {
            b.conn
                .execute(
                    "INSERT INTO auditoria (id, quando, dispositivo, acao, entidade_id)
                 VALUES (?1, '2099-01-01T09:00:00Z', 'teste', 'teste', ?1)",
                    [id],
                )
                .unwrap();
        }
        let ultimos = super::recentes(&b.conn, 2).unwrap();
        assert_eq!((&*ultimos[0].entidade_id, &*ultimos[1].entidade_id), ("c", "b"));
        let mut consulta = b
            .conn
            .prepare(
                "EXPLAIN QUERY PLAN SELECT a.quando, a.id, a.acao, u.nome
               FROM auditoria a LEFT JOIN usuario u ON u.id = a.usuario_id
              ORDER BY a.quando DESC, a.id DESC LIMIT 300",
            )
            .unwrap();
        let plano = consulta
            .query_map([], |l| l.get::<_, String>(3))
            .unwrap()
            .collect::<rusqlite::Result<Vec<_>>>()
            .unwrap()
            .join(" ");
        assert!(!plano.contains("TEMP B-TREE"), "{plano}");
    }

    /// As ações que o código grava a partir de uma variável (não dá para ler do texto).
    // B-R3-1 da revisão R3 da 006: as ações da troca de dados (R9, B-N4) também vão por uma variável.
    const PELA_VARIAVEL: &[&str] =
        &["caixa.sangria", "caixa.suprimento", "troca.ligar", "troca.desligar", "troca.senha"];

    /// O 4º argumento de cada `auditoria::registrar(` no código do núcleo: os
    /// textos "dominio.acao" que aparecem nele.
    fn acoes_gravadas() -> Vec<(String, String)> {
        fn ler(dir: &std::path::Path, saida: &mut Vec<(String, String)>) {
            for e in std::fs::read_dir(dir).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    ler(&p, saida);
                    continue;
                }
                if p.extension().and_then(|x| x.to_str()) != Some("rs") {
                    continue;
                }
                let t = std::fs::read_to_string(&p).unwrap();
                for (i, _) in t.match_indices("auditoria::registrar(") {
                    let resto = &t[i + "auditoria::registrar(".len()..];
                    let (mut nivel, mut virgulas, mut inicio) = (0i32, 0, 0);
                    let mut arg = "";
                    for (j, c) in resto.char_indices() {
                        match c {
                            '(' | '[' | '{' => nivel += 1,
                            ')' | ']' | '}' if nivel == 0 => break,
                            ')' | ']' | '}' => nivel -= 1,
                            ',' if nivel == 0 => {
                                virgulas += 1;
                                if virgulas == 3 {
                                    inicio = j + 1;
                                } else if virgulas == 4 {
                                    arg = &resto[inicio..j];
                                    break;
                                }
                            }
                            _ => {}
                        }
                    }
                    for parte in arg.split('"').skip(1).step_by(2) {
                        if parte.contains('.') && parte.chars().all(|c| c.is_ascii_lowercase() || c == '.' || c == '_')
                        {
                            saida.push((parte.to_string(), p.display().to_string()));
                        }
                    }
                }
            }
        }
        let mut v = Vec::new();
        ler(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut v);
        v
    }

    /// Toda ação gravada tem uma frase no Histórico (sem cair no "registrou").
    #[test]
    fn toda_acao_gravada_tem_descricao_no_historico() {
        let acoes = acoes_gravadas();
        assert!(acoes.len() > 60, "a leitura do código achou poucas ações: {}", acoes.len());
        let mut faltam: Vec<String> = acoes
            .iter()
            .map(|(a, _)| a.as_str())
            .chain(PELA_VARIAVEL.iter().copied())
            .filter(|a| descrever(a) == descrever("?"))
            .map(|a| a.to_string())
            .collect();
        faltam.sort();
        faltam.dedup();
        assert!(faltam.is_empty(), "ações sem frase no Histórico: {faltam:?}");
    }

    /// 010 (T024a, V10 do 26a): o Histórico não fala "pela chave" (termo técnico). A ação antiga
    /// `retirar_caixa_por_chave` continua gravada nas linhas de antes; só a frase muda.
    #[test]
    fn t024a_o_historico_nao_fala_pela_chave() {
        assert_eq!(descrever("retirar_caixa_por_chave"), "retirou um caixa da loja");
        let acoes = acoes_gravadas();
        let com_chave: Vec<&str> = acoes
            .iter()
            .map(|(a, _)| a.as_str())
            .chain(PELA_VARIAVEL.iter().copied())
            .chain(["retirar_caixa_por_chave"])
            .filter(|a| {
                let f = descrever(a).to_lowercase();
                f.contains("pela chave") || f.contains("chave dele")
            })
            .collect();
        assert!(com_chave.is_empty(), "frases do Histórico com \"pela chave\": {com_chave:?}");
    }
}
