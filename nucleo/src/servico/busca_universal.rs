//! 016 T120 A. Uma leitura por bloco. Não exportar a ficha completa para o Início.
//! O serviço valida a sessão, a consulta financeira e o olho antes e depois da leitura.
use crate::despacho::{Classe, Comando, Pedido};
use crate::erro::{Erro, Resultado};
use crate::{busca, compras, devolucoes, numeros, oficina, pessoas, recuperacao, texto};
use rusqlite::{params, params_from_iter, Connection, OptionalExtension, Params};
use serde_json::{json, Value};

pub(crate) const COMANDOS: &[Comando] = &[Comando { nome: "busca_universal", classe: Classe::Leitura, funcao: buscar }];

fn linha(id: &str, titulo: &str, detalhe: &str, valor: Option<String>) -> Value {
    let mut item = json!({"id":id, "titulo":titulo, "detalhe":detalhe});
    if let Some(v) = valor {
        item["valor"] = Value::String(v);
    }
    item
}

fn bloco(total: usize, itens: Vec<Value>) -> Value {
    json!({"total":total, "itens":itens})
}

fn juntar(campos: &[&str]) -> String {
    campos.iter().copied().map(str::trim).filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// O bloco com filtro tem a ordem recente da tela Peças. Nunca interfere no
/// reconhecimento do leitor de código, feito exclusivamente pela lista sem filtro.
fn pecas_filtradas(
    p: &mut Pedido<'_>,
    termo: &str,
    limite: usize,
    filtros: &[Value],
    aberto: bool,
) -> Resultado<Value> {
    if !filtros.iter().all(|f| matches!(f.as_str(), Some("minimo" | "sem"))) {
        return Err(Erro::validacao("Escolha um filtro de peças."));
    }
    let c = busca::COMANDOS
        .iter()
        .find(|c| c.nome == "produtos_buscar")
        .ok_or_else(|| Erro::Interno("Lista de peças indisponível".into()))?;
    let lista = (c.funcao)(
        p,
        json!({
            "texto":termo, "limite":limite, "organizacao":{
                "ordem":"recente", "noMinimo":filtros.iter().any(|f|f=="minimo"),"semEstoque":filtros.iter().any(|f|f=="sem")
            }
        }),
    )?;
    let itens = lista["itens"].as_array().ok_or_else(|| Erro::Interno("Resposta de peças inválida".into()))?;
    let resumo = itens
        .iter()
        .map(|i| {
            let detalhe = juntar(&[
                i["codigo"].as_str().unwrap_or_default(),
                i["marca"].as_str().unwrap_or_default(),
                i["local"].as_str().unwrap_or_default(),
            ]);
            linha(
                i["id"].as_str().unwrap_or_default(),
                i["nome"].as_str().unwrap_or_default(),
                &detalhe,
                aberto.then(|| i["preco"].as_str().unwrap_or_default().to_owned()),
            )
        })
        .collect();
    Ok(bloco(lista["totalFiltrado"].as_u64().unwrap_or_default() as usize, resumo))
}

fn buscar(p: &mut Pedido<'_>, dados: Value) -> Resultado<Value> {
    let lista = dados["lista"].as_str().unwrap_or_default();
    let termo = dados["busca"].as_str().unwrap_or_default().trim();
    if !termo.is_empty() && !termo.chars().any(char::is_alphanumeric) {
        return Ok(bloco(0, vec![]));
    }
    let limite = if matches!(lista, "rascunhos" | "vendas") && dados["todos"] == true {
        usize::MAX
    } else {
        dados["limite"].as_u64().unwrap_or(5).clamp(1, 5) as usize
    };
    let aberto = dados["oculto"] == false;
    match lista {
        "pecas" => {
            if let Some(filtros) = dados["filtros"].as_array().filter(|f| !f.is_empty()) {
                return pecas_filtradas(p, termo, limite, filtros, aberto);
            }
            // Os códigos exatos vêm primeiro. Mesmo pedindo uma só linha, verifique se existe a segunda.
            let pagina = busca::buscar_parte(p.conn, termo, false, limite.max(2) as i64, 0, "")?;
            let exato = pagina
                .itens
                .first()
                .filter(|primeiro| {
                    primeiro.codigo_exato && !pagina.itens.get(1).is_some_and(|segundo| segundo.codigo_exato)
                })
                .map(|i| i.id.clone());
            let itens = pagina
                .itens
                .into_iter()
                .take(limite)
                .map(|i| linha(&i.id, &i.nome, &juntar(&[&i.codigo, &i.marca, &i.local]), aberto.then_some(i.preco)))
                .collect();
            let mut r = bloco(pagina.total_filtrado as usize, itens);
            if let Some(id) = exato {
                r["exato"] = Value::String(id);
            }
            Ok(r)
        }
        "oficina" => {
            let ordens = oficina::listar(p.conn, "todas", termo)?;
            let por_data = texto::normalizar(termo).split_whitespace().any(texto::data_de_busca);
            let mut resposta = bloco(
                ordens.len(),
                ordens
                    .into_iter()
                    .take(limite)
                    .map(|i| {
                        linha(
                            &i.id,
                            &juntar(&[&format!("OS {}", i.numero), &i.cliente]),
                            &juntar(&[&i.placa, &i.veiculo, &i.nome_situacao, if por_data { &i.previsao } else { "" }]),
                            aberto.then_some(i.total),
                        )
                    })
                    .collect(),
            );
            if por_data {
                resposta["data"] = json!("Previsão");
            }
            Ok(resposta)
        }
        "compras" => {
            // A mesma lista completa lê o emitente da nota ainda sem fornecedor cadastrado.
            let c = compras::COMANDOS
                .iter()
                .find(|c| c.nome == "compras_listar")
                .ok_or_else(|| Erro::Interno("Lista de compras indisponível".into()))?;
            let r = (c.funcao)(p, json!({"texto":termo, "completa":true}))?;
            let itens = r.as_array().ok_or_else(|| Erro::Interno("Resposta de compras inválida".into()))?;
            let mut resposta = bloco(
                itens.len(),
                itens
                    .iter()
                    .take(limite)
                    .map(|i| {
                        let numero = i["numero"].as_str().unwrap_or_default();
                        let nome = i["fornecedor"].as_str().unwrap_or_default();
                        linha(
                            i["id"].as_str().unwrap_or_default(),
                            &juntar(&[&format!("Compra {numero}"), nome]),
                            &juntar(&[
                                i["emissao"].as_str().unwrap_or_default(),
                                i["situacao"].as_str().unwrap_or_default(),
                            ]),
                            None,
                        )
                    })
                    .collect(),
            );
            if texto::normalizar(termo).split_whitespace().any(texto::data_de_busca) {
                resposta["data"] = json!("Emissão");
            }
            Ok(resposta)
        }
        "devolucoes" => {
            let feitas = devolucoes::listar(p.conn, termo)?;
            Ok(bloco(
                feitas.len(),
                feitas
                    .into_iter()
                    .take(limite)
                    .map(|i| {
                        let mut item = linha(
                            &i.id,
                            &juntar(&[&format!("Devolução {}", i.numero), &i.cliente]),
                            &juntar(&[&format!("Venda {}", i.venda_numero), &i.itens]),
                            aberto.then_some(i.valor),
                        );
                        item["cancelada"] = Value::Bool(i.cancelada);
                        item
                    })
                    .collect(),
            ))
        }
        "fornecedores" | "clientes" => {
            let (papel, mut args) = if lista == "fornecedores" {
                (
                    "p.fornecedor=1 AND p.documento IS NOT ?1",
                    vec![rusqlite::types::Value::from(crate::config::cnpj_configurado(p.conn)?)],
                )
            } else {
                ("p.cliente=1", Vec::new())
            };
            let filtro = pessoas::condicoes_da_busca(termo, &mut args);
            let ordem = if filtro.is_empty() { "p.atualizado_em DESC" } else { "p.nome COLLATE NOCASE" };
            resumo_sql(
                p.conn,
                &format!(
                    "SELECT p.id,p.nome,trim(p.fantasia || ' ' || p.municipio),NULL,0,COUNT(*) OVER()
                   FROM pessoa p WHERE p.ativo=1 AND {papel}{filtro} ORDER BY {ordem},p.id"
                ),
                params_from_iter(args),
                limite,
                false,
            )
        }
        "orcamentos" | "vendas" => {
            let venda = lista == "vendas";
            let tipo = if venda { "venda" } else { "orcamento" };
            let rotulo = if venda { "Venda " } else { "Orçamento " };
            resumo_sql(
                p.conn,
                &format!("SELECT v.id,?2 || v.numero || CASE WHEN v.cliente_nome='' THEN '' ELSE ' · ' || v.cliente_nome END,
                        COALESCE(strftime('%d/%m/%Y',v.criado_em,'localtime'),''),v.total,
                        v.situacao='cancelada',COUNT(*) OVER()
                   FROM venda v
                  WHERE v.tipo=?1 AND (?1='orcamento' OR v.situacao IN ('concluida','cancelada'))
                    AND {}
                  ORDER BY (?1='venda' AND v.situacao='cancelada'),v.criado_em DESC,v.id",crate::vendas::filtro_por_termos(3)),
                params![tipo, rotulo, texto::palavras_json(termo)],
                limite,
                aberto,
            )
        }
        "receber" => {
            let mut args = Vec::new();
            let filtro = pessoas::condicoes_da_busca(termo, &mut args);
            resumo_sql(
                p.conn,
                &format!(
                    "SELECT p.id,p.nome,'Vencimento ' || COALESCE(strftime('%d/%m/%Y',MIN(c.vencimento)),''),
                        SUM(c.valor-c.pago),0,COUNT(*) OVER()
                   FROM conta_receber_saldo c JOIN pessoa p ON p.id=c.cliente_id
                  WHERE c.cancelado_em IS NULL AND c.valor>c.pago{filtro}
                  GROUP BY p.id ORDER BY MIN(c.vencimento),p.nome,p.id"
                ),
                params_from_iter(args),
                limite,
                aberto,
            )
        }
        "encomendas" => resumo_sql(
            p.conn,
            "SELECT e.id,'Encomenda ' || e.numero || ' · ' || e.descricao,e.cliente_nome,NULL,
                    e.situacao='cancelada',COUNT(*) OVER()
               FROM encomenda_saldo e LEFT JOIN produto p ON p.id=e.produto_id
              WHERE NOT EXISTS (SELECT 1 FROM json_each(?1) AS t WHERE instr(normalizar(
                    e.cliente_nome || ' ' || e.descricao || ' ' || COALESCE(p.codigo,'') || ' ' || e.numero),t.value)=0)
              ORDER BY CASE e.situacao WHEN 'chegou' THEN 0 WHEN 'aberta' THEN 1 WHEN 'pedida' THEN 2 ELSE 3 END,
                       e.criado_em DESC,e.id",
            [texto::palavras_json(termo)],
            limite,
            false,
        ),
        "pagar" => pagar(p, termo, limite),
        "cheques" => resumo_sql(
            p.conn,
            "SELECT ch.id,COALESCE(NULLIF(ch.emitente,''),NULLIF(p.nome,''),'Cheque'),
                    CASE WHEN ?2 THEN 'Cheque ' || ch.numero || ' · ' ELSE '' END || ch.banco,
                    ch.valor,0,COUNT(*) OVER()
               FROM cheque ch LEFT JOIN pessoa p ON p.id=ch.cliente_id
              WHERE ch.situacao<>'cancelado'
                AND NOT EXISTS (SELECT 1 FROM json_each(?1) AS t WHERE instr(normalizar(
                     ch.emitente || ' ' || COALESCE(p.nome,'') || ' ' ||
                     CASE WHEN ?2 THEN ch.numero ELSE '' END || ' ' || ch.banco),t.value)=0)
              ORDER BY ch.criado_em DESC,ch.id",
            params![texto::palavras_json(termo), p.financeiro_visivel],
            limite,
            p.financeiro_visivel,
        ),
        "rascunhos" => rascunhos(p, termo, limite, aberto),
        _ => Err(Erro::validacao("Escolha uma lista para pesquisar.")),
    }
}

/// O limite visual vem depois da contagem, inclusive quando uma lista de origem é paginada.
fn resumo_sql(conn: &Connection, sql: &str, args: impl Params, limite: usize, aberto: bool) -> Resultado<Value> {
    let mut stmt = conn.prepare(&format!("{sql} LIMIT {}", i64::try_from(limite).unwrap_or(-1)))?;
    let mut linhas = stmt.query(args)?;
    let mut total = 0;
    let mut itens = Vec::new();
    while let Some(l) = linhas.next()? {
        total = l.get::<_, i64>(5)? as usize;
        let valor = if aberto { l.get::<_, Option<i64>>(3)?.map(numeros::escrever_dinheiro) } else { None };
        let mut item = linha(&l.get::<_, String>(0)?, &l.get::<_, String>(1)?, &l.get::<_, String>(2)?, valor);
        item["cancelada"] = Value::Bool(l.get(4)?);
        itens.push(item);
    }
    Ok(bloco(total, itens))
}

/// Acesso ao Financeiro não autoriza nem a contagem de comissões de terceiros.
/// Sem revelação, o número de documento não serve nem para localizar a conta.
fn pagar(p: &Pedido<'_>, termo: &str, limite: usize) -> Resultado<Value> {
    resumo_sql(p.conn,
        "WITH visiveis AS (
            SELECT c.id,COALESCE(p.nome,'') AS fornecedor,COALESCE(g.nome,'') AS categoria,c.vencimento,
                   CASE WHEN ?3 THEN c.descricao
                        WHEN upper(c.descricao) GLOB 'NF [0-9]*' THEN
                          CASE WHEN instr(c.descricao,' · ')>0 THEN substr(c.descricao,instr(c.descricao,' · ')+3) ELSE '' END
                        ELSE c.descricao END AS descricao,
                   CASE WHEN ?3 THEN c.documento ELSE '' END AS documento,
                   c.valor,c.cancelado_em
              FROM conta_pagar_saldo c LEFT JOIN pessoa p ON p.id=c.fornecedor_id
              LEFT JOIN categoria g ON g.id=c.categoria_id
             WHERE NOT EXISTS (SELECT 1 FROM comissao_fechamento f
                     WHERE f.conta_pagar_id=c.id AND f.usuario_id IS NOT ?2
                       AND f.usuario_id NOT IN (SELECT anterior FROM usuario_vinculo WHERE principal=?2))
         )
         SELECT id,COALESCE(NULLIF(fornecedor,''),NULLIF(descricao,''),'Conta a pagar'),
                CASE WHEN fornecedor<>'' THEN descricao ELSE categoria END,valor,cancelado_em IS NOT NULL,COUNT(*) OVER()
           FROM visiveis
          WHERE NOT EXISTS (SELECT 1 FROM json_each(?1) AS t WHERE instr(normalizar(
                descricao || ' ' || documento || ' ' || fornecedor || ' ' || categoria),t.value)=0)
          ORDER BY vencimento DESC,id",
        params![texto::palavras_json(termo),p.usuario_id,p.financeiro_visivel],limite,p.financeiro_visivel)
}

/// A máscara não deve esconder a placa da OS nem a corrente de um fusível.
/// A exceção vale apenas nos campos de origem, nunca em observações livres.
fn identificacao_publica(campo: &str, palavra: &str) -> bool {
    let b = palavra.trim_matches(|c| matches!(c, '(' | ')' | ',' | '.' | ';' | ':')).as_bytes();
    match campo {
        "placa" if matches!(b.len(), 7 | 8) => {
            let final_placa = b[3..].strip_prefix(b"-").unwrap_or(&b[3..]);
            b[..3].iter().all(u8::is_ascii_alphabetic)
                && final_placa.len() == 4
                && final_placa[0].is_ascii_digit()
                && final_placa[1].is_ascii_alphanumeric()
                && final_placa[2..].iter().all(u8::is_ascii_digit)
        }
        "nome" | "nomePeca" | "descricao" if (2..=5).contains(&b.len()) => {
            b[b.len() - 1].eq_ignore_ascii_case(&b'A') && b[..b.len() - 1].iter().all(u8::is_ascii_digit)
        }
        _ => false,
    }
}

/// Uma observação pode misturar um nome de peça e um segredo indicado pelo
/// próprio usuário. Não usar no índice nem no trecho o que vem desse marcador em diante.
fn texto_do_rascunho(texto_livre: &str, aberto: bool, campo: &str) -> String {
    let mut palavras = Vec::new();
    for palavra in texto_livre.split_whitespace() {
        if palavra.contains('\\') || palavra.starts_with('/') || palavra.contains("://") {
            break;
        }
        let marcada = palavra.split(|c: char| !c.is_alphanumeric()).any(|p| {
            let n = texto::normalizar(p);
            matches!(
                n.as_str(),
                "senha"
                    | "senhas"
                    | "pin"
                    | "token"
                    | "segredo"
                    | "chave"
                    | "password"
                    | "codigo"
                    | "convite"
                    | "credencial"
                    | "passphrase"
                    | "secret"
                    | "pwd"
                    | "login"
            )
        });
        if marcada {
            break;
        }
        if !aberto
            && (palavra.contains('$')
                || (palavra.chars().any(|c| c.is_ascii_digit()) && !identificacao_publica(campo, palavra)))
        {
            if palavras.last() != Some(&"•••") {
                palavras.push("•••");
            }
        } else {
            palavras.push(palavra);
        }
    }
    palavras.join(" ")
}

/// Só campos de texto inseridos pela pessoa. Não percorrer metadados de
/// impressão, caminhos, cópia base, chaves de itens ou dados de pagamento.
fn campos(tipo: &str, valor: &Value, aberto: bool, textos: &mut Vec<String>) {
    let Some(objeto) = valor.as_object() else { return };
    for (nome, v) in objeto {
        let nome = nome.as_str();
        let permitido = match tipo {
            "peca" => matches!(nome, "nome" | "descricao" | "marca" | "local" | "observacoes" | "aplicacao"),
            "pessoa" => {
                matches!(nome, "nome" | "fantasia" | "municipio" | "bairro" | "placa" | "modelo" | "observacoes")
            }
            "venda" | "os" | "encomenda" | "receber" | "devolucao" => matches!(
                nome,
                "nome"
                    | "nomePeca"
                    | "descricao"
                    | "cliente"
                    | "clienteNome"
                    | "clienteTexto"
                    | "campoClienteTexto"
                    | "placa"
                    | "veiculo"
                    | "mecanico"
                    | "defeito"
                    | "observacoes"
                    | "motivo"
                    | "fornecedorNome"
            ),
            "compra" | "financeiro" => {
                matches!(nome, "nome" | "descricao" | "fornecedor" | "fornecedorNome" | "observacoes")
            }
            "etiquetas" => matches!(nome, "nome" | "descricao" | "marca"),
            "usuario" => nome == "nome",
            "caixa" | "janelinha" => matches!(nome, "motivo" | "observacoes"),
            _ => false,
        };
        if permitido {
            if let Some(s) = v.as_str() {
                let t = texto_do_rascunho(s, aberto, nome);
                if !t.is_empty() {
                    textos.push(t);
                }
            }
        }
        let grupo = match tipo {
            "peca" | "pessoa" => matches!(nome, "ficha" | "carros" | "veiculos" | "carroEmEdicao"),
            "venda" => matches!(nome, "carrinho" | "itens" | "orcamentoEmEdicao"),
            "os" => matches!(nome, "entrada" | "itens" | "edicaoItem"),
            "compra" | "devolucao" | "etiquetas" | "encomenda" | "financeiro" => {
                matches!(nome, "itens" | "entrada" | "ficha")
            }
            _ => false,
        };
        if grupo {
            if let Some(itens) = v.as_array() {
                for item in itens {
                    campos(tipo, item, aberto, textos);
                }
            } else {
                campos(tipo, v, aberto, textos);
            }
        }
    }
}

fn trecho(p: &Pedido<'_>, r: &recuperacao::ResumoTrabalho, termos: &[&str], aberto: bool) -> Resultado<Option<String>> {
    if r.usuario_id != p.usuario_id
        || r.usou_versao_anterior
        || r.formato_incompativel
        || r.situacao == "sem_conserto"
        || r.ja_concluida
        || matches!(r.tipo.as_str(), "importacao" | "pendencias_xml" | "configuracoes")
    {
        return Ok(None);
    }
    let atual: Option<String> = p
        .conn
        .prepare_cached(
            "SELECT estado_json FROM trabalho WHERE id=?1 AND resumo_sha256=?2 AND usuario_id=?3 AND tipo=?4",
        )?
        .query_row(params![r.id, r.resumo_sha256, p.usuario_id, r.tipo], |l| l.get(0))
        .optional()?;
    let Some(s) = atual.filter(|s| recuperacao::sha256_hex(s) == r.resumo_sha256) else { return Ok(None) };
    let Ok(estado) = serde_json::from_str::<Value>(&s) else { return Ok(None) };
    let mut textos = Vec::new();
    campos(&r.tipo, &recuperacao::sanitizar_estado(&estado), aberto, &mut textos);
    let mut faltam = termos.to_vec();
    let mut pedacos = Vec::new();
    for campo in &textos {
        let normal = texto::normalizar(campo);
        let antes = faltam.len();
        let mut onde = None;
        faltam.retain(|t| {
            if let Some(pos) = normal.find(t) {
                onde = Some(onde.map_or(pos, |anterior: usize| anterior.min(pos)));
                false
            } else {
                true
            }
        });
        if faltam.len() < antes {
            let inicio = normal[..onde.unwrap_or_default()].chars().count().saturating_sub(12);
            let parte: String = campo.chars().skip(inicio).take(52).collect();
            pedacos.push(parte);
        }
        if faltam.is_empty() {
            return Ok(Some(pedacos.join(" · ").chars().take(80).collect()));
        }
    }
    Ok(None)
}

fn rascunhos(p: &Pedido<'_>, termo: &str, limite: usize, aberto: bool) -> Resultado<Value> {
    // listar delimita autoria e grupos antes de qualquer contagem por texto.
    // A existência de trabalhos de outras pessoas ativas nunca participa da busca.
    let painel = recuperacao::listar(p.conn, p.disp, p.usuario_id, p.gerente)?;
    let normal = texto::normalizar(termo);
    let (datas, termos): (Vec<_>, Vec<_>) = normal.split_whitespace().partition(|t| texto::data_de_busca(t));
    let por_ano = datas.iter().any(|t| t.len() == 5);
    let mut achados = Vec::new();
    for r in painel.meus.into_iter().chain(painel.de_outro_caixa).chain(painel.de_usuarios_desativados) {
        if !datas.iter().all(|d| {
            if d.len() == 7 {
                r.atualizado_texto.get(3..10) == Some(*d)
            } else {
                r.atualizado_texto.starts_with(*d)
            }
        }) {
            continue;
        }
        // Em fichas protegidas o estado do olho comum não substitui a revelação da tela de origem.
        let aberto = aberto && !matches!(r.tipo.as_str(), "financeiro" | "compra" | "caixa" | "configuracoes");
        let limpo = recuperacao::sanitizar_estado(&Value::String(r.titulo.clone()));
        let titulo = texto_do_rascunho(limpo.as_str().unwrap_or_default(), aberto, "titulo");
        let cabecalho = texto::normalizar(&format!("{} {}", titulo, r.tipo_nome));
        let faltam: Vec<&str> = termos.iter().copied().filter(|t| !cabecalho.contains(*t)).collect();
        let mut detalhe = juntar(&[&r.tipo_nome, &r.atualizado_texto]);
        if !faltam.is_empty() {
            let Some(parte) = trecho(p, &r, &faltam, aberto)? else { continue };
            detalhe.push_str(" · contém: ");
            detalhe.push_str(&parte);
        }
        let ano =
            if por_ano { r.atualizado_texto.get(6..10).and_then(|a| a.parse::<u16>().ok()).unwrap_or(0) } else { 0 };
        let nome = if titulo.is_empty() { &r.tipo_nome } else { &titulo };
        achados.push((std::cmp::Reverse(ano), !faltam.is_empty(), linha(&r.id, nome, &detalhe, None)));
    }
    achados.sort_by_key(|(ano, conteudo, _)| (*ano, *conteudo));
    Ok(bloco(achados.len(), achados.into_iter().take(limite).map(|(_, _, item)| item).collect()))
}
