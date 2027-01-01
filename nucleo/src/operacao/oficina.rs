//! Ordem de serviço da oficina.
//!
//! Rascunho (0.9.15): ao sair da Nova OS sem terminar, "Salvar rascunho"
//! guarda o que foi preenchido e os itens, sem número e sem exigir cliente
//! ou carro. O rascunho aparece em "Abertas" e "Todas" e, ao salvar de
//! verdade, vira orçamento com número (o mesmo registro, sem duplicar).
//! Rascunho novo só quando todos os caixas da loja confirmaram uma versão
//! que entende rascunho (veja `sync::bloqueios_de_rascunho`).
//!
//! A OS tem o cliente, o carro (placa, modelo e km), o que o cliente
//! reclamou, as peças e os serviços (mão de obra). Caminho:
//! **orçamento → aprovada (em serviço) → pronta → entregue**.
//!
//! As peças só saem do estoque na entrega: aí a OS vira uma venda (no
//! Vender, com todas as formas de pagamento). Se a venda for cancelada, a
//! OS volta para "pronta".

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::dados::vales::{self, rever_escolhas_acerto};
use crate::erro::{Erro, Resultado};
pub use crate::sync::acertos_ordem::ConferenciaAcertos;
use crate::sync::acertos_ordem::{conferencia_acertos, previa_acerto, versao_saldo};
use crate::{auditoria, config, documento, estoque, fiscal, numeros, tempo, texto, unidades};

pub const SITUACOES: &[(&str, &str)] = &[
    ("rascunho", "Rascunho"),
    ("orcamento", "Orçamento"),
    ("aprovada", "Em serviço"),
    ("pronta", "Pronta"),
    ("entregue", "Entregue"),
    ("cancelada", "Cancelada"),
];

pub fn nome_situacao(s: &str) -> &'static str {
    SITUACOES.iter().find(|x| x.0 == s).map(|x| x.1).unwrap_or("")
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ItemEntradaOs {
    /// peca ou servico
    pub tipo: String,
    pub produto_id: String,
    pub descricao: String,
    pub quantidade: String,
    pub preco: String,
    pub desconto: String,
}

#[derive(Debug, Default, Clone, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Entrada {
    /// Vazio = OS nova.
    pub id: String,
    pub versao_saldo: String,
    pub cliente_id: String,
    pub cliente_nome: String,
    pub telefone: String,
    pub placa: String,
    pub veiculo: String,
    pub km: String,
    pub defeito: String,
    pub diagnostico: String,
    pub observacoes: String,
    pub mecanico_id: String,
    /// "dd/mm/aaaa"
    pub previsao: String,
    pub desconto: String,
    pub itens: Vec<ItemEntradaOs>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemOs {
    pub tipo: String,
    pub produto_id: String,
    pub codigo: String,
    pub descricao: String,
    pub unidade: String,
    pub quantidade: String,
    pub preco: String,
    pub desconto: String,
    pub total: String,
    /// Peça: quanto tem no estoque e se falta.
    pub estoque: String,
    pub falta: bool,
    pub erro: String,
    #[serde(skip)]
    v_quantidade: i64,
    #[serde(skip)]
    v_preco: i64,
    #[serde(skip)]
    v_desconto: i64,
    #[serde(skip)]
    v_total: i64,
    #[serde(skip)]
    v_tabela: i64,
    #[serde(skip)]
    v_limite: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calculo {
    pub itens: Vec<ItemOs>,
    pub numero_whatsapp: String,
    pub pecas: String,
    pub servicos: String,
    pub desconto: String,
    pub total: String,
    pub erro: String,
    pub campo: String,
    #[serde(skip)]
    v_desconto: i64,
}

fn multiplicar(quantidade: i64, preco: i64) -> i64 {
    crate::numeros::saturar((quantidade as i128 * preco as i128 + 500) / 1000)
}

use crate::numeros::ler_desconto;

/// Confere e soma os itens. Não grava nada.
pub fn calcular(conn: &Connection, e: &Entrada) -> Resultado<Calculo> {
    conferir(conn, e, true)
}

/// `inteiras`: recusa a quantidade com vírgula da peça que se vende inteira, como a venda. O rascunho guarda o que foi
/// digitado, e a ordem que já terminou mostra o que foi feito: nos dois, ela passa.
fn conferir(conn: &Connection, e: &Entrada, inteiras: bool) -> Resultado<Calculo> {
    let mut itens = Vec::new();
    let mut falha: Option<(String, String)> = None;
    let mut falhou = |c: String, m: String| {
        if falha.is_none() {
            falha = Some((c, m));
        }
    };
    if e.itens.len() > 200 {
        return Err(Erro::validacao("Use no máximo 200 itens por OS."));
    }
    for (i, it) in e.itens.iter().enumerate() {
        let campo = format!("itens.{i}");
        let avulso = it.tipo == "servico" && it.produto_id.is_empty();
        let produto_id = if avulso { String::new() } else { estoque::raiz(conn, &it.produto_id)? };
        let (codigo, descricao, unidade, preco_tabela, peca, limite) = if avulso {
            (
                String::new(),
                texto::limpar(&it.descricao).chars().take(120).collect::<String>(),
                "SV".to_owned(),
                0,
                false,
                None,
            )
        } else {
            conn.prepare_cached(&format!(
                "SELECT p.codigo,p.nome,p.unidade,CASE WHEN p.preco_aberto=1 THEN 0 ELSE COALESCE({},0) END,
                        p.tipo<>'servico',p.desconto_maximo
                 FROM produto p WHERE p.id=?1",
                crate::produtos::SQL_PRECO_1
            ))?
            .query_row([&produto_id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?)))
            .optional()?
            .ok_or_else(|| Erro::NaoEncontrado("Peça ou serviço".into()))?
        };
        let estoque_atual = if peca { estoque::saldo(conn, &produto_id)? } else { 0 };
        let mut erro = String::new();
        if descricao.is_empty() {
            erro = "Diga qual é o serviço.".into();
        }
        let quantidade = match numeros::ler_quantidade(&it.quantidade) {
            Ok(Some(q)) if q > 1_000_000_000 => {
                erro = "Quantidade grande demais.".into();
                0
            }
            Ok(Some(q)) if q > 0 => q,
            Ok(None) if !peca => 1000,
            Ok(_) => {
                erro = "Quantidade precisa ser maior que zero.".into();
                0
            }
            Err(m) => {
                erro = m;
                0
            }
        };
        if peca && inteiras && erro.is_empty() {
            let recusa = unidades::recusa_quebrada(&unidade, unidades::fracionada(conn, &unidade)?, quantidade);
            erro = recusa.unwrap_or_default();
        }
        let preco = match numeros::ler_dinheiro(&it.preco) {
            Ok(Some(v)) if v > 100_000_000_000 => {
                erro = "Preço grande demais.".into();
                0
            }
            Ok(Some(v)) if v >= 0 => v,
            Ok(Some(_)) => {
                erro = "O preço não pode ser negativo.".into();
                0
            }
            Ok(None) => preco_tabela,
            Err(m) => {
                erro = m;
                0
            }
        };
        let bruto = multiplicar(quantidade, preco);
        let desconto = match ler_desconto(&it.desconto, bruto) {
            Ok(d) if d > bruto => {
                erro = "O desconto é maior que o valor do item.".into();
                0
            }
            Ok(d) => d,
            Err(m) => {
                erro = m;
                0
            }
        };
        if !erro.is_empty() {
            // A unidade e o preço são os da ficha atual. O erro identifica a linha
            // que a pessoa ainda vê na ordem aberta antes da junção.
            let nome_anterior = if produto_id != it.produto_id {
                conn.query_row("SELECT nome FROM produto WHERE id=?1", [&it.produto_id], |l| l.get::<_, String>(0))
                    .optional()?
            } else {
                None
            };
            let linha = nome_anterior.as_deref().unwrap_or(&descricao);
            falhou(campo, format!("{}: {erro}", if linha.is_empty() { "Serviço" } else { linha }));
        }
        // A mesma peça duas vezes conta junto para o estoque.
        let ja = numeros::soma(
            itens.iter().filter(|x: &&ItemOs| x.tipo == "peca" && x.produto_id == produto_id).map(|x| x.v_quantidade),
        )?;
        itens.push(ItemOs {
            tipo: if peca { "peca".into() } else { "servico".into() },
            produto_id,
            codigo,
            descricao,
            unidade,
            quantidade: numeros::escrever_quantidade(quantidade),
            preco: numeros::escrever_dinheiro(preco),
            desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
            total: numeros::escrever_dinheiro(bruto - desconto),
            estoque: if peca { numeros::escrever_quantidade(estoque_atual) } else { String::new() },
            falta: peca && ja + quantidade > estoque_atual,
            erro,
            v_quantidade: quantidade,
            v_preco: preco,
            v_desconto: desconto,
            v_total: bruto - desconto,
            v_tabela: preco_tabela,
            v_limite: limite,
        });
    }
    let pecas = numeros::somar(itens.iter().filter(|i| i.tipo == "peca").map(|i| i.v_total))
        .ok_or_else(numeros::grande_demais)?;
    let servicos = numeros::somar(itens.iter().filter(|i| i.tipo == "servico").map(|i| i.v_total))
        .ok_or_else(numeros::grande_demais)?;
    let _ = numeros::somar([pecas, servicos]).ok_or_else(numeros::grande_demais)?;
    let desconto = match ler_desconto(&e.desconto, pecas + servicos) {
        Ok(d) if d > pecas + servicos => {
            falhou("desconto".into(), "O desconto é maior que o total.".into());
            0
        }
        Ok(d) => d,
        Err(m) => {
            falhou("desconto".into(), m);
            0
        }
    };
    let (campo, erro) = falha.unwrap_or_default();
    Ok(Calculo {
        itens,
        numero_whatsapp: documento::numero_whatsapp(&e.telefone).unwrap_or_default(),
        pecas: numeros::escrever_dinheiro(pecas),
        servicos: numeros::escrever_dinheiro(servicos),
        desconto: numeros::escrever_dinheiro(desconto),
        total: numeros::escrever_dinheiro(pecas + servicos - desconto),
        erro,
        campo,
        v_desconto: desconto,
    })
}

fn situacao_de(conn: &Connection, id: &str) -> Resultado<(String, i64)> {
    conn.query_row("SELECT situacao, numero FROM ordem_servico WHERE id = ?1", [id], |l| Ok((l.get(0)?, l.get(1)?)))
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Ordem de serviço".into()))
}

/// Grava a OS (nova ou alterada). Devolve o id.
pub fn salvar(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &Entrada) -> Resultado<String> {
    let gerente = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM usuario WHERE id=?1 AND ativo=1 AND gerente=1)",
        [usuario_id],
        |l| l.get(0),
    )?;
    salvar_com_permissao(conn, dispositivo, usuario_id, e, gerente)
}

#[derive(PartialEq, Eq, Hash)]
struct LinhaCombinada {
    produto: String,
    avulso: String,
    quantidade: i64,
    preco: i64,
    desconto: i64,
}

// Só o saldo de uma ordem já salva foi aprovado. Um rascunho não autoriza desconto.
fn precos_gravados(conn: &Connection, id: &str) -> Resultado<std::collections::HashMap<LinhaCombinada, Vec<i64>>> {
    let mut mapa = std::collections::HashMap::new();
    if id.is_empty() {
        return Ok(mapa);
    }
    let geral: Option<i64> = conn
        .query_row(
            "SELECT desconto_restante FROM ordem_saldo WHERE id=?1 AND situacao IN ('orcamento','aprovada','pronta')",
            [id],
            |l| l.get(0),
        )
        .optional()?;
    let Some(geral) = geral else { return Ok(mapa) };
    let linhas = conn
        .prepare(
            "SELECT COALESCE(produto_id,''), CASE WHEN produto_id IS NULL THEN descricao ELSE '' END,
                falta, preco, desconto_restante FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0 ORDER BY ordem",
        )?
        .query_map([id], |l| {
            Ok(LinhaCombinada {
                produto: l.get(0)?,
                avulso: l.get(1)?,
                quantidade: l.get(2)?,
                preco: l.get(3)?,
                desconto: l.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;
    let totais: Vec<_> = linhas.iter().map(|l| multiplicar(l.quantidade, l.preco) - l.desconto).collect();
    for (linha, parte) in linhas.into_iter().zip(super::rateio::ratear_desconto(geral, &totais)) {
        mapa.entry(linha).or_default().push(parte);
    }
    Ok(mapa)
}

/// O que já estava combinado na ordem vale para o cliente dela: com outro cliente, cada linha é conferida como nova
/// (senão, bastava trocar o nome para levar o desconto que o gerente deu a outra pessoa).
fn conferir_precos(conn: &Connection, e: &Entrada, c: &Calculo, gerente: bool) -> Resultado<()> {
    let mut gravadas =
        if gerente || troca_o_cliente(conn, e)? { Default::default() } else { precos_gravados(conn, &e.id)? };
    let totais: Vec<_> = c.itens.iter().map(|i| i.v_total).collect();
    let partes = super::rateio::ratear_desconto(c.v_desconto, &totais);
    for (n, i) in c.itens.iter().enumerate() {
        if i.v_preco <= 0 {
            return Err(Erro::campo(&format!("itens.{n}"), "Digite um preço maior que zero antes de salvar a ordem."));
        }
        if gerente {
            continue;
        }
        let linha = LinhaCombinada {
            produto: i.produto_id.clone(),
            avulso: if i.produto_id.is_empty() { i.descricao.clone() } else { String::new() },
            quantidade: i.v_quantidade,
            preco: i.v_preco,
            desconto: i.v_desconto,
        };
        // Uma linha não autoriza duas cópias nem uma parcela maior do desconto geral.
        if let Some(cotas) = gravadas.get_mut(&linha) {
            if let Some(posicao) = cotas.iter().rposition(|&p| p >= partes[n]) {
                cotas.remove(posicao);
                continue;
            }
        }
        let limite = if i.produto_id.is_empty() {
            0
        } else {
            config::desconto_do_item(conn, &i.produto_id, i.tipo == "servico", i.v_limite)?
        };
        let cheio = multiplicar(i.v_quantidade, if i.v_tabela > 0 { i.v_tabela } else { i.v_preco });
        // Conferir exatamente os centavos que a venda atribui a esta linha.
        let dado = i128::from(cheio) - i128::from(i.v_total) + i128::from(partes[n]);
        if dado * 10_000 > i128::from(cheio) * i128::from(limite) {
            return Err(Erro::campo(
                "gerente",
                format!("Peça a senha do gerente para autorizar o desconto de {}.", i.descricao),
            ));
        }
    }
    Ok(())
}

fn troca_o_cliente(conn: &Connection, e: &Entrada) -> Resultado<bool> {
    let gravado: Option<(String, String)> = conn
        .query_row("SELECT COALESCE(cliente_id, ''), cliente_nome FROM ordem_servico WHERE id = ?1", [&e.id], |l| {
            Ok((l.get(0)?, l.get(1)?))
        })
        .optional()?;
    let Some((id, nome)) = gravado else { return Ok(false) };
    let novo: Option<String> =
        conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [&e.cliente_id], |l| l.get(0)).optional()?;
    Ok(!mesmo_cliente(&id, &nome, &e.cliente_id, novo.as_deref().unwrap_or(&e.cliente_nome)))
}

fn salvar_com_permissao(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    e: &Entrada,
    gerente: bool,
) -> Resultado<String> {
    if !e.id.is_empty() && versao_saldo(conn, &e.id)? != e.versao_saldo {
        return Err(Erro::campo(
            "saldo",
            "O saldo da ordem mudou. Abra a ordem de novo e confira o que falta entregar.",
        ));
    }
    let c = calcular(conn, e)?;
    if !c.erro.is_empty() {
        return Err(Erro::campo(&c.campo, c.erro));
    }
    conferir_precos(conn, e, &c, gerente)?;
    let cliente_id = if e.cliente_id.is_empty() { None } else { Some(e.cliente_id.clone()) };
    let mut cliente_nome = texto::limpar(&e.cliente_nome);
    if let Some(id) = &cliente_id {
        let nome: Option<String> =
            conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [id], |l| l.get(0)).optional()?;
        cliente_nome = nome.ok_or_else(|| Erro::NaoEncontrado("Cliente".into()))?;
    }
    if cliente_nome.is_empty() {
        return Err(Erro::campo("cliente", "Diga de quem é o carro (o cliente)."));
    }
    let placa = documento::ler_placa(&e.placa).map_err(|m| Erro::campo("placa", m))?;
    let veiculo: String = texto::limpar(&e.veiculo).chars().take(60).collect();
    if placa.is_empty() && veiculo.is_empty() {
        return Err(Erro::campo("placa", "Digite a placa ou o carro."));
    }
    let previsao = fiscal::ler_data(&e.previsao).map_err(|m| Erro::campo("previsao", m))?;
    let corta = |t: &str, n: usize| -> String { t.trim().chars().take(n).collect() };
    let mecanico = if e.mecanico_id.is_empty() { None } else { Some(e.mecanico_id.clone()) };
    let agora = tempo::agora();
    let novo = e.id.is_empty();
    let id = if novo { tempo::novo_id() } else { e.id.clone() };
    let mut primeira = 0i64;
    if novo {
        let numero: i64 = conn.query_row(
            "SELECT COALESCE(MAX(numero), 0) + 1 FROM ordem_servico WHERE dispositivo = ?1",
            [dispositivo],
            |l| l.get(0),
        )?;
        conn.execute(
            "INSERT INTO ordem_servico (id, numero, dispositivo, caixa_nome, situacao, cliente_id, cliente_nome, telefone, placa,
                                        veiculo, km, defeito, diagnostico, observacoes, mecanico_id, previsao, desconto,
                                        criado_em, criado_por, atualizado_em)
             VALUES (?1, ?2, ?3, ?4, 'orcamento', ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?17)",
            params![
                id,
                numero,
                dispositivo,
                config::nome_caixa(conn)?,
                cliente_id,
                cliente_nome,
                corta(&e.telefone, 40),
                placa,
                veiculo,
                corta(&e.km, 12),
                corta(&e.defeito, 1000),
                corta(&e.diagnostico, 1000),
                corta(&e.observacoes, 1000),
                mecanico,
                previsao,
                c.v_desconto,
                agora,
                usuario_id
            ],
        )?;
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "os.criar",
            "ordem_servico",
            &id,
            &[format!("OS {numero} aberta")],
        )?;
    } else {
        let (situacao, _) = situacao_de(conn, &id)?;
        if situacao == "entregue" || situacao == "cancelada" {
            return Err(Erro::validacao("Esta OS já foi entregue ou cancelada; não dá para mudar."));
        }
        // Tanto a entrega quanto o encerramento após a devolução usam a venda original.
        let troca_cliente = conn
            .query_row(
                "SELECT cliente_id, cliente_nome FROM ordem_servico
                 WHERE id=?1 AND EXISTS(SELECT 1 FROM venda v JOIN encomenda e ON e.venda_id=v.id
                    WHERE v.ordem_id=?1 AND v.situacao='concluida' AND e.da_ordem>0)",
                [&id],
                |l| Ok((l.get::<_, Option<String>>(0)?, l.get::<_, String>(1)?)),
            )
            .optional()?
            .is_some_and(|(anterior, nome)| {
                anterior != cliente_id
                    || (anterior.is_none() && texto::limpar(&nome).to_lowercase() != cliente_nome.to_lowercase())
            });
        if troca_cliente {
            return Err(Erro::campo(
                "cliente",
                "Mantenha o cliente da venda para conferir e encerrar a encomenda já paga.",
            ));
        }
        // O rascunho salvo de verdade vira orçamento, com número (o mesmo
        // registro: nada é duplicado).
        if situacao == "rascunho" {
            let numero: i64 = conn.query_row(
                "SELECT COALESCE(MAX(numero), 0) + 1 FROM ordem_servico WHERE dispositivo = ?1",
                [dispositivo],
                |l| l.get(0),
            )?;
            conn.execute(
                "UPDATE ordem_servico SET situacao = 'orcamento', numero = ?2, dispositivo = ?3, caixa_nome = ?4,
                        criado_por = COALESCE(criado_por, ?5)
                  WHERE id = ?1 AND situacao = 'rascunho'",
                params![id, numero, dispositivo, config::nome_caixa(conn)?, usuario_id],
            )?;
            auditoria::registrar(
                conn,
                dispositivo,
                Some(usuario_id),
                "os.criar",
                "ordem_servico",
                &id,
                &[format!("OS {numero} aberta (era rascunho)")],
            )?;
        }
        let distribuido: i64 =
            conn.query_row("SELECT desconto-desconto_restante FROM ordem_saldo WHERE id=?1", [&id], |l| l.get(0))?;
        conn.execute(
            "UPDATE ordem_servico SET cliente_id = ?2, cliente_nome = ?3, telefone = ?4, placa = ?5, veiculo = ?6, km = ?7,
                    defeito = ?8, diagnostico = ?9, observacoes = ?10, mecanico_id = ?11, previsao = ?12, desconto = ?13,
                    atualizado_em = ?14,
                    vendas_antes_da_troca = CASE WHEN cliente_id IS NOT ?2 OR (cliente_id IS NULL AND
                        rustinho_nome_avulso(cliente_nome)<>rustinho_nome_avulso(?3)) THEN
                        (SELECT json_group_array(id) FROM (SELECT id FROM venda
                         WHERE ordem_id=?1 AND situacao='concluida' ORDER BY id))
                        ELSE vendas_antes_da_troca END
              WHERE id = ?1",
            params![
                id,
                cliente_id,
                cliente_nome,
                corta(&e.telefone, 40),
                placa,
                veiculo,
                corta(&e.km, 12),
                corta(&e.defeito, 1000),
                corta(&e.diagnostico, 1000),
                corta(&e.observacoes, 1000),
                mecanico,
                previsao,
                numeros::soma([distribuido,c.v_desconto])?,
                agora
            ],
        )?;
        // E10 (6.5): a alteração de uma OS já salva entra na auditoria (antes,
        // só a criação). O rascunho que vira orçamento já registra "os.criar".
        if situacao != "rascunho" {
            let (_, numero) = situacao_de(conn, &id)?;
            auditoria::registrar(
                conn,
                dispositivo,
                Some(usuario_id),
                "os.alterar",
                "ordem_servico",
                &id,
                &[format!("OS {numero} alterada")],
            )?;
        }
        // As linhas já faturadas conservam o id, quantidade, preço e desconto
        // entregues. Cancelar uma venda recupera a parte exata daquela linha.
        let anteriores = conn
            .prepare(
                "SELECT id,quantidade-falta,desconto-desconto_restante FROM ordem_item_saldo
                    WHERE ordem_id=?1 ORDER BY ordem",
            )?
            .query_map([&id], |l| Ok((l.get::<_, String>(0)?, l.get::<_, i64>(1)?, l.get::<_, i64>(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;
        for (linha, entregue, abatido) in anteriores {
            if entregue == 0 {
                conn.execute("DELETE FROM ordem_servico_item WHERE id=?1", [linha])?;
            } else {
                conn.execute(
                    "UPDATE ordem_servico_item SET quantidade=?2,desconto=?3,ordem=?4 WHERE id=?1",
                    params![linha, entregue, abatido, primeira],
                )?;
                primeira += 1;
            }
        }
    }
    for (ordem, it) in c.itens.iter().enumerate() {
        // R13: a peça juntada entra na OS como a peça que ficou.
        let produto_id =
            if it.produto_id.is_empty() { None } else { Some(crate::estoque::raiz(conn, &it.produto_id)?) };
        conn.execute(
            "INSERT INTO ordem_servico_item (id, ordem_id, ordem, tipo, produto_id, codigo, descricao, unidade, quantidade, preco, desconto)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                tempo::novo_id(),
                id,
                primeira+ordem as i64,
                it.tipo,
                produto_id,
                it.codigo,
                it.descricao,
                it.unidade,
                it.v_quantidade,
                it.v_preco,
                it.v_desconto
            ],
        )?;
    }
    // Carro novo de cliente cadastrado: fica no cadastro dele.
    if let Some(cid) = &cliente_id {
        if !placa.is_empty() {
            let tem: bool = conn
                .query_row(
                    "SELECT 1 FROM pessoa_veiculo WHERE pessoa_id = ?1 AND placa = ?2",
                    params![cid, placa],
                    |_| Ok(()),
                )
                .optional()?
                .is_some();
            if !tem {
                let ordem: i64 = conn.query_row(
                    "SELECT COALESCE(MAX(ordem), -1) + 1 FROM pessoa_veiculo WHERE pessoa_id = ?1",
                    [cid],
                    |l| l.get(0),
                )?;
                conn.execute(
                    "INSERT INTO pessoa_veiculo (id, pessoa_id, ordem, placa, descricao) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![tempo::novo_id(), cid, ordem, placa, veiculo],
                )?;
            }
        }
    }
    Ok(id)
}

/// Placa do rascunho: a lida, se já estiver completa; senão o que foi
/// digitado (letras e números, até 8), para continuar depois.
fn placa_do_rascunho(texto: &str) -> String {
    match documento::ler_placa(texto) {
        Ok(p) => p,
        Err(_) => texto.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).take(8).collect(),
    }
}

/// Guarda o que foi preenchido como rascunho (novo ou o mesmo rascunho de
/// antes). Não pede cliente nem carro. Devolve o id.
pub fn salvar_rascunho(conn: &Connection, dispositivo: &str, usuario_id: &str, e: &Entrada) -> Resultado<String> {
    let c = conferir(conn, e, false)?;
    if !c.erro.is_empty() {
        return Err(Erro::campo(&c.campo, c.erro));
    }
    let novo = e.id.is_empty();
    if novo {
        let bloqueios = crate::sync::bloqueios_de_rascunho(conn)?;
        if !bloqueios.is_empty() {
            let nomes = bloqueios.iter().map(|b| b.nome.clone()).collect::<Vec<_>>().join(", ");
            // Caso 6 (C8, 0.9.18): o campo diz o requisito, para a tela
            // oferecer o lugar de resolver (sem desviar sozinha).
            return Err(Erro::campo(
                crate::requisitos::CAMPO_RASCUNHO_DE_OS,
                format!(
                    "Rascunho novo está bloqueado: {nomes} ainda não confirmou uma versão do Rustinho que entende \
                     rascunho. Atualize o Rustinho nesse caixa e deixe trocar dados, ou retire-o da loja em \
                     Configurações › Simultaneidade › Caixas. Você pode salvar a OS normalmente."
                ),
            ));
        }
    } else {
        let (situacao, _) = situacao_de(conn, &e.id)?;
        if situacao != "rascunho" {
            return Err(Erro::validacao("Esta OS já foi salva; use Salvar."));
        }
    }
    let mut cliente_id = if e.cliente_id.is_empty() { None } else { Some(e.cliente_id.clone()) };
    let mut cliente_nome = texto::limpar(&e.cliente_nome);
    if let Some(id) = &cliente_id {
        match conn.query_row("SELECT nome FROM pessoa WHERE id = ?1", [id], |l| l.get::<_, String>(0)).optional()? {
            Some(n) => cliente_nome = n,
            None => cliente_id = None,
        }
    }
    let placa = placa_do_rascunho(&e.placa);
    let veiculo: String = texto::limpar(&e.veiculo).chars().take(60).collect();
    let previsao = fiscal::ler_data(&e.previsao)
        .map_err(|m| Erro::campo("previsao", format!("{m} Corrija ou apague a previsão para salvar o rascunho.")))?;
    let corta = |t: &str, n: usize| -> String { t.trim().chars().take(n).collect() };
    let mecanico = if e.mecanico_id.is_empty() { None } else { Some(e.mecanico_id.clone()) };
    let agora = tempo::agora();
    let id = if novo { tempo::novo_id() } else { e.id.clone() };
    if novo {
        conn.execute(
            "INSERT INTO ordem_servico (id, numero, dispositivo, caixa_nome, situacao, cliente_id, cliente_nome, telefone, placa,
                                        veiculo, km, defeito, diagnostico, observacoes, mecanico_id, previsao, desconto,
                                        criado_em, criado_por, atualizado_em)
             VALUES (?1, 0, ?2, ?3, 'rascunho', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?16)",
            params![
                id,
                dispositivo,
                config::nome_caixa(conn)?,
                cliente_id,
                cliente_nome,
                corta(&e.telefone, 40),
                placa,
                veiculo,
                corta(&e.km, 12),
                corta(&e.defeito, 1000),
                corta(&e.diagnostico, 1000),
                corta(&e.observacoes, 1000),
                mecanico,
                previsao,
                c.v_desconto,
                agora,
                usuario_id
            ],
        )?;
    } else {
        conn.execute(
            "UPDATE ordem_servico SET cliente_id = ?2, cliente_nome = ?3, telefone = ?4, placa = ?5, veiculo = ?6, km = ?7,
                    defeito = ?8, diagnostico = ?9, observacoes = ?10, mecanico_id = ?11, previsao = ?12, desconto = ?13,
                    atualizado_em = ?14
              WHERE id = ?1 AND situacao = 'rascunho'",
            params![
                id,
                cliente_id,
                cliente_nome,
                corta(&e.telefone, 40),
                placa,
                veiculo,
                corta(&e.km, 12),
                corta(&e.defeito, 1000),
                corta(&e.diagnostico, 1000),
                corta(&e.observacoes, 1000),
                mecanico,
                previsao,
                c.v_desconto,
                agora
            ],
        )?;
        conn.execute("DELETE FROM ordem_servico_item WHERE ordem_id = ?1", [&id])?;
    }
    for (ordem, it) in c.itens.iter().enumerate() {
        // R13: a peça juntada entra na OS como a peça que ficou.
        let produto_id =
            if it.produto_id.is_empty() { None } else { Some(crate::estoque::raiz(conn, &it.produto_id)?) };
        conn.execute(
            "INSERT INTO ordem_servico_item (id, ordem_id, ordem, tipo, produto_id, codigo, descricao, unidade, quantidade, preco, desconto)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                tempo::novo_id(),
                id,
                ordem as i64,
                it.tipo,
                produto_id,
                it.codigo,
                it.descricao,
                it.unidade,
                it.v_quantidade,
                it.v_preco,
                it.v_desconto
            ],
        )?;
    }
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "os.rascunho",
        "ordem_servico",
        &id,
        &[format!("Rascunho de OS guardado ({} itens)", c.itens.len())],
    )?;
    Ok(id)
}

/// Apaga um rascunho (só rascunho; OS de verdade se cancela com motivo).
pub fn excluir_rascunho(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str) -> Resultado<()> {
    let (situacao, _) = situacao_de(conn, id)?;
    if situacao != "rascunho" {
        return Err(Erro::validacao("Só um rascunho pode ser excluído. Uma OS salva se cancela, com o motivo."));
    }
    conn.execute("DELETE FROM ordem_servico_item WHERE ordem_id = ?1", [id])?;
    conn.execute("DELETE FROM ordem_servico WHERE id = ?1 AND situacao = 'rascunho'", [id])?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "os.rascunho_excluir",
        "ordem_servico",
        id,
        &["Rascunho de OS excluído".into()],
    )?;
    Ok(())
}

/// Para encerrar sem cobrar de novo, precisa ter havido entrega e não pode faltar nada.
fn venda_para_encerrar(conn: &Connection, id: &str) -> Resultado<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT v.id FROM venda v
        WHERE v.ordem_id=?1 AND v.situacao='concluida' AND json_array_length(v.ordem_entrega)>0
          AND NOT EXISTS(SELECT 1 FROM ordem_encomenda WHERE ordem_id=?1)
          AND NOT EXISTS(SELECT 1 FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0)
          ORDER BY v.criado_em DESC,v.id LIMIT 1",
            [id],
            |l| l.get(0),
        )
        .optional()?)
}

pub fn mudar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, nova: &str) -> Resultado<()> {
    let (atual, numero) = situacao_de(conn, id)?;
    if atual == "rascunho" {
        return Err(Erro::validacao("É um rascunho: salve a OS antes de mudar a situação."));
    }
    if nova == "encerrar" {
        let venda = venda_para_encerrar(conn, id)?
            .ok_or_else(|| Erro::campo("saldo", "Confira os itens que ainda faltam entregar."))?;
        // Nada mais sai daqui: o cliente pode ter mudado depois da entrega que se confere.
        fechar_na_venda(conn, dispositivo, usuario_id, id, &venda, true)?;
        return auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "os.situacao",
            "ordem_servico",
            id,
            &[format!("OS {numero} conferida e encerrada sem nova cobrança.")],
        );
    }
    let pode = matches!(
        (atual.as_str(), nova),
        ("orcamento", "aprovada") | ("aprovada", "pronta") | ("aprovada", "orcamento") | ("pronta", "aprovada")
    );
    if !pode {
        return Err(Erro::validacao(format!(
            "Não dá para passar de “{}” para “{}”.",
            nome_situacao(&atual),
            nome_situacao(nova)
        )));
    }
    let agora = tempo::agora();
    let coluna = match nova {
        "aprovada" => "aprovada_em",
        "pronta" => "pronta_em",
        _ => "atualizado_em",
    };
    conn.execute(
        &format!("UPDATE ordem_servico SET situacao = ?2, {coluna} = ?3, atualizado_em = ?3 WHERE id = ?1"),
        params![id, nova, agora],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "os.situacao",
        "ordem_servico",
        id,
        &[format!("OS {numero}: {} → {}", nome_situacao(&atual), nome_situacao(nova))],
    )?;
    Ok(())
}

pub fn cancelar(conn: &Connection, dispositivo: &str, usuario_id: &str, id: &str, motivo: &str) -> Resultado<()> {
    let (atual, numero) = situacao_de(conn, id)?;
    if atual == "entregue" {
        return Err(Erro::validacao("OS entregue não se cancela: cancele a venda dela (no Caixa)."));
    }
    if atual == "cancelada" {
        return Err(Erro::validacao("Esta OS já foi cancelada."));
    }
    if atual == "rascunho" {
        return Err(Erro::validacao("Rascunho não se cancela: use Excluir rascunho."));
    }
    // Cancelada a OS, a peça já paga não teria mais como ser entregue.
    // Dois caixas podem ter vendas com o mesmo número: a recusa diz o caixa ("12 · Caixa 1").
    let paga: Option<(i64, String)> = conn
        .query_row(
            "SELECT e.numero, v.numero || ' · ' || v.caixa_nome
               FROM ordem_encomenda e JOIN venda v ON v.id = e.venda_id
              WHERE e.ordem_id = ?1 ORDER BY e.numero LIMIT 1",
            [id],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    if let Some((encomenda, venda)) = paga {
        return Err(Erro::validacao(format!(
            "A encomenda {encomenda} desta OS já foi paga na venda {venda}. Entregue a encomenda ou, se o cliente desistiu, \
             cancele essa venda antes de cancelar a OS."
        )));
    }
    let motivo = texto::limpar(motivo);
    if motivo.is_empty() {
        return Err(Erro::campo("motivo", "Diga o motivo."));
    }
    conn.execute(
        "UPDATE ordem_servico SET situacao = 'cancelada', cancelada_em = ?2, motivo_cancelamento = ?3, atualizado_em = ?2 WHERE id = ?1",
        params![id, tempo::agora(), motivo],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "os.cancelar",
        "ordem_servico",
        id,
        &[format!("OS {numero} cancelada · {motivo}")],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Ler
// ---------------------------------------------------------------------------

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ficha {
    pub id: String,
    pub acertos: Vec<serde_json::Value>,
    pub conferencia_acertos: Option<ConferenciaAcertos>,
    pub pode_encerrar: bool,
    pub encomendas_pagas: Vec<serde_json::Value>,
    pub versao_saldo: String,
    pub numero: i64,
    pub caixa: String,
    pub situacao: String,
    pub nome_situacao: String,
    pub cliente_id: String,
    pub cliente: String,
    pub telefone: String,
    pub placa: String,
    pub veiculo: String,
    pub km: String,
    pub defeito: String,
    pub diagnostico: String,
    pub observacoes: String,
    pub mecanico_id: String,
    pub mecanico: String,
    pub previsao: String,
    pub atrasada: bool,
    pub desconto_texto: String,
    pub calculo: Calculo,
    pub venda_id: String,
    pub venda_numero: i64,
    pub criado_em: String,
    pub atualizado_em: String,
    pub criado_por: String,
    pub aprovada_em: String,
    pub pronta_em: String,
    pub entregue_em: String,
    pub motivo_cancelamento: String,
    /// Outras OS do mesmo carro (histórico).
    pub historico: Vec<Resumo>,
}

fn conferir_repeticao(
    c: &Connection,
    disp: &str,
    gerente: &str,
    ordem: &str,
    acao: &str,
    previa: ConferenciaAcertos,
) -> Resultado<()> {
    let (situacao, alvo) = if acao == "perda" && previa.quantidade == 2 {
        ("perda", &previa.entradas[1])
    } else {
        let (situacao, id) = match acao.split_once(':') {
            Some(("estornar", id)) => ("estornado", id),
            Some(("perda", id)) if previa.quantidade > 2 => ("perda", id),
            _ => return Err(Erro::validacao("Escolha qual devolução conferir.")),
        };
        (
            situacao,
            previa
                .entradas
                .iter()
                .find(|e| e.0 == id)
                .ok_or_else(|| Erro::validacao("Escolha qual devolução foi registrada a mais."))?,
        )
    };
    let agora = tempo::agora();
    let escolha = tempo::novo_id();
    crate::sync::exigir_editavel(c, "ordem_acerto", &alvo.0)?;
    if let ("estornado", Some(vid)) = (situacao, &alvo.2) {
        crate::sync::exigir_editavel(c, "vale", vid)?;
        if !c.query_row(
            "SELECT EXISTS(SELECT 1 FROM vale_saldo WHERE id=?1 AND cancelado_em IS NULL AND valor=saldo)",
            [vid],
            |l| l.get::<_, bool>(0),
        )? {
            return Err(Erro::validacao("O vale já foi usado ou cancelado. Confira o vale antes de estornar."));
        }
    }
    c.execute(
        "INSERT INTO escolha_acerto(id,ordem_id,rodada,acerto_id,decisao,usuario_id,dispositivo,quando,
                                    usos_conhecidos,anteriores,devolucoes)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,
                 (SELECT json_group_array(id) FROM venda_pagamento WHERE vale_id=?9),
                 (SELECT json_group_array(id) FROM escolha_acerto WHERE ordem_id=?2),
                 (SELECT json_group_array(id) FROM ordem_acerto WHERE ordem_id=?2))",
        params![escolha, ordem, previa.rodada, alvo.0, situacao, gerente, disp, agora, alvo.2],
    )?;
    // A escolha e a auditoria são registradas. Só o resultado calculado é local.
    crate::troca::protocolo4::guardado::sem_registrar_mantendo(c, rever_escolhas_acerto)?;
    if !c.query_row(
        "SELECT EXISTS(SELECT 1 FROM ordem_acerto WHERE id=?1 AND escolha_id=?2)",
        params![alvo.0, escolha],
        |l| l.get::<_, bool>(0),
    )? {
        return Err(Erro::validacao("A ordem mudou. Confira as devoluções de novo."));
    }
    let motivo = if situacao == "perda" { "Perda por devolução repetida" } else { "Estorno de devolução repetida" };
    auditoria::registrar(
        c,
        disp,
        Some(gerente),
        "os.conferir_devolucao",
        "ordem_servico",
        ordem,
        &[format!("{motivo} de R$ {} · {} · {}", previa.valor, nome_devolucao(&alvo.1), alvo.5)],
    )?;
    Ok(())
}

/// A diferença é da ordem inteira. Nenhuma das vendas isoladas errou o desconto.
pub(crate) fn devolver_diferenca(
    conn: &Connection,
    disp: &str,
    gerente: &str,
    aviso: i64,
    forma: &str,
    versao: &str,
    confirmado: bool,
) -> Resultado<bool> {
    let Some(ordem) = conn
        .query_row(
            "SELECT chave FROM sync_conflito WHERE id=?1 AND tipo='ordem_a_mais' AND resolvido_em IS NULL",
            [aviso],
            |l| l.get::<_, String>(0),
        )
        .optional()?
    else {
        return Ok(false);
    };
    if confirmado && (forma == "perda" || forma.starts_with("perda:") || forma.starts_with("estornar:")) {
        let previa = conferencia_acertos(conn, &ordem)?
            .filter(|p| p.aviso == aviso && p.versao == versao)
            .ok_or_else(|| Erro::campo("versao", "As devoluções mudaram. Confira de novo."))?;
        conferir_repeticao(conn, disp, gerente, &ordem, forma, previa)?;
        return Ok(true);
    }
    if !confirmado || !matches!(forma, "pix" | "dinheiro" | "vale") {
        return Err(Erro::validacao("Escolha como devolver a diferença e confirme."));
    }
    let a = previa_acerto(conn, aviso, &ordem)?
        .filter(|a| a.versao == versao)
        .ok_or_else(|| Erro::campo("versao", "A ordem mudou. Confira de novo antes de devolver."))?;
    let id = tempo::novo_id();
    let agora = tempo::agora();
    if forma == "dinheiro" {
        crate::caixa::movimentar_de(
            conn,
            disp,
            gerente,
            "sangria",
            &a.valor,
            &format!("Diferença devolvida na ordem nº {}", a.numero),
            None,
            Some(("ordem_acerto", &id)),
        )?;
    }
    let caixa = match crate::caixa::sessao_aberta(conn, disp)? {
        Some(sessao) => sessao.caixa_nome,
        None => config::nome_caixa(conn)?,
    };
    vales::registrar_acerto(
        conn,
        vales::Acerto {
            id: &id,
            ordem: &ordem,
            centavos: a.centavos,
            forma,
            gerente,
            disp,
            agora: &agora,
            caixa: &caixa,
        },
    )?;
    auditoria::registrar(
        conn,
        disp,
        Some(gerente),
        "os.devolver_diferenca",
        "ordem_servico",
        &ordem,
        &[format!("Diferença devolvida de R$ {} por {}", a.valor, nome_devolucao(forma))],
    )?;
    Ok(true)
}

fn nome_devolucao(forma: &str) -> &'static str {
    match forma {
        "pix" => "Pix ou cartão",
        "vale" => "Vale-troca",
        _ => "Dinheiro",
    }
}

pub fn ficha(conn: &Connection, id: &str) -> Resultado<Ficha> {
    #[allow(clippy::type_complexity)]
    let o: (
        (i64, String, String, Option<String>, String, String, String, String),
        (String, String, String, String, Option<String>, String, Option<String>, i64),
        (Option<String>, i64, String, String, Option<String>, Option<String>, Option<String>, String, String),
    ) = conn
        .query_row(
            "SELECT o.numero, o.caixa_nome, o.situacao, o.cliente_id, o.cliente_nome, o.telefone, o.placa, o.veiculo,
                    o.km, o.defeito, o.diagnostico, o.observacoes, o.mecanico_id, COALESCE(m.nome, ''), o.previsao,
                    CASE WHEN o.situacao='entregue' THEN o.desconto ELSE o.desconto_restante END,
                    o.venda_id, COALESCE(v.numero, 0), o.criado_em, COALESCE(u.nome, ''), o.aprovada_em, o.pronta_em, o.entregue_em,
                    o.motivo_cancelamento, o.atualizado_em
               FROM ordem_saldo o
               LEFT JOIN usuario m ON m.id = o.mecanico_id
               LEFT JOIN usuario u ON u.id = o.criado_por
               LEFT JOIN venda v ON v.id = o.venda_id
              WHERE o.id = ?1",
            [id],
            |l| {
                Ok((
                    (l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?, l.get(5)?, l.get(6)?, l.get(7)?),
                    (l.get(8)?, l.get(9)?, l.get(10)?, l.get(11)?, l.get(12)?, l.get(13)?, l.get(14)?, l.get(15)?),
                    (l.get(16)?, l.get(17)?, l.get(18)?, l.get(19)?, l.get(20)?, l.get(21)?, l.get(22)?, l.get(23)?, l.get(24)?),
                ))
            },
        )
        .optional()?
        .ok_or_else(|| Erro::NaoEncontrado("Ordem de serviço".into()))?;
    let (a, b, c) = o;
    let entrada = Entrada {
        id: id.to_string(),
        itens: itens_gravados(conn, id)?,
        desconto: if b.7 > 0 { numeros::escrever_dinheiro(b.7) } else { String::new() },
        ..Default::default()
    };
    // A ordem ainda aberta diz o que falta corrigir; a entregue e a cancelada não têm mais o que corrigir.
    let mut calculo = conferir(conn, &entrada, !matches!(a.2.as_str(), "entregue" | "cancelada"))?;
    // E14 (6.5): a OS salva mostra (e reimprime) cada peça como foi GRAVADA
    // nela (código, nome e unidade), não como está no cadastro hoje; o preço
    // já era o gravado. As colunas existem desde a 0008: sem migração.
    let gravados: Vec<(String, String, String)> = conn
        .prepare(
            "SELECT codigo, descricao, unidade FROM ordem_item_saldo WHERE ordem_id = ?1
            AND (falta>0 OR EXISTS(SELECT 1 FROM ordem_servico WHERE id=?1 AND situacao='entregue')) ORDER BY ordem",
        )?
        .query_map([id], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)))?
        .collect::<Result<_, _>>()?;
    for (item, (codigo, descricao, unidade)) in calculo.itens.iter_mut().zip(gravados) {
        if item.tipo == "peca" {
            item.codigo = codigo;
            item.descricao = descricao;
            item.unidade = unidade;
        }
    }
    let hoje = fiscal::hoje(conn)?;
    let previsao = b.6.clone().unwrap_or_default();
    let quando = |iso: &Option<String>| -> Resultado<String> {
        Ok(match iso {
            Some(i) => conn
                .query_row("SELECT strftime('%d/%m/%Y %H:%M', ?1, 'localtime')", [i], |l| {
                    l.get::<_, Option<String>>(0)
                })?
                .unwrap_or_default(),
            None => String::new(),
        })
    };
    let encomendas_pagas = conn
        .prepare("SELECT id,numero,descricao,quantidade FROM ordem_encomenda WHERE ordem_id=?1 ORDER BY numero,id")?
        .query_map([id], |l| {
            Ok(serde_json::json!({"id":l.get::<_,String>(0)?,"numero":l.get::<_,i64>(1)?,
             "descricao":l.get::<_,String>(2)?,"quantidade":numeros::escrever_quantidade(l.get(3)?)}))
        })?
        .collect::<Result<_, _>>()?;
    let acertos=conn.prepare(
        "SELECT a.forma,a.valor,a.quando,u.nome,v.numero,a.id,a.caixa_nome,a.situacao,a.conferido_em,COALESCE(g.nome,''),
                COALESCE(v.saldo<>v.valor,0),
                EXISTS (SELECT 1 FROM venda_pagamento p JOIN venda s ON s.id=p.venda_id
                         WHERE p.vale_id=a.vale_id AND s.situacao='cancelada')
         FROM ordem_acerto a JOIN usuario u ON u.id=a.usuario_id LEFT JOIN vale_saldo v ON v.id=a.vale_id
         LEFT JOIN usuario g ON g.id=a.conferido_por
         WHERE a.ordem_id=?1 ORDER BY a.quando,a.id"
    )?.query_map([id],|l|Ok((l.get::<_,String>(0)?,l.get::<_,i64>(1)?,l.get::<_,String>(2)?,
                           l.get::<_,String>(3)?,l.get::<_,Option<i64>>(4)?,l.get::<_,String>(5)?,
                           l.get::<_,String>(6)?,l.get::<_,String>(7)?,l.get::<_,Option<String>>(8)?,l.get::<_,String>(9)?,l.get::<_,bool>(10)?,l.get::<_,bool>(11)?)))?
      .map(|linha| {
          let (forma,valor,hora,quem,numero,chave,caixa,situacao,em,por,vale_usado,uso_cancelado)=linha?;
          let nome=numero.map(|n|format!("Vale-troca nº {n}")).unwrap_or_else(||nome_devolucao(&forma).into());
          Ok(serde_json::json!({"forma":forma,"valor":numeros::escrever_dinheiro(valor),"nomeForma":nome,
                                 "quando":quando(&Some(hora))?,"quem":quem,"id":chave,"caixa":caixa,
                                 "situacao":situacao,"conferidoEm":quando(&em)?,"conferidoPor":por,
                                 "valeUsado":vale_usado,"usoCancelado":uso_cancelado}))
      }).collect::<Resultado<Vec<_>>>()?;
    Ok(Ficha {
        acertos,
        conferencia_acertos: conferencia_acertos(conn, id)?,
        pode_encerrar: matches!(a.2.as_str(), "orcamento" | "aprovada" | "pronta")
            && venda_para_encerrar(conn, id)?.is_some(),
        encomendas_pagas,
        id: id.to_string(),
        versao_saldo: versao_saldo(conn, id)?,
        numero: a.0,
        caixa: a.1,
        nome_situacao: nome_situacao(&a.2).to_string(),
        atrasada: !previsao.is_empty() && previsao < hoje && matches!(a.2.as_str(), "orcamento" | "aprovada"),
        situacao: a.2,
        cliente_id: a.3.unwrap_or_default(),
        cliente: a.4,
        telefone: a.5,
        historico: if a.6.is_empty() {
            vec![]
        } else {
            listar_onde(conn, "o.placa = ?1 AND o.id <> ?2 AND o.situacao <> 'rascunho'", &a.6, id, "historico")?
        },
        placa: a.6,
        veiculo: a.7,
        km: b.0,
        defeito: b.1,
        diagnostico: b.2,
        observacoes: b.3,
        mecanico_id: b.4.unwrap_or_default(),
        mecanico: b.5,
        previsao: fiscal::data_br(&previsao),
        desconto_texto: if b.7 > 0 { numeros::escrever_dinheiro(b.7) } else { String::new() },
        calculo,
        venda_id: c.0.unwrap_or_default(),
        venda_numero: c.1,
        criado_em: quando(&Some(c.2))?,
        criado_por: c.3,
        aprovada_em: quando(&c.4)?,
        pronta_em: quando(&c.5)?,
        entregue_em: quando(&c.6)?,
        motivo_cancelamento: c.7,
        atualizado_em: c.8,
    })
}

fn itens_gravados(conn: &Connection, id: &str) -> Resultado<Vec<ItemEntradaOs>> {
    let mut c = conn.prepare(
        "SELECT tipo, COALESCE(produto_id, ''), descricao,
                CASE WHEN inteira THEN quantidade ELSE falta END, preco, CASE WHEN inteira THEN desconto ELSE desconto_restante END
           FROM ordem_item_saldo, (SELECT situacao='entregue' AS inteira FROM ordem_servico WHERE id=?1)
           WHERE ordem_id = ?1 AND (inteira OR falta>0) ORDER BY ordem",
    )?;
    let linhas = c.query_map([id], |l| {
        let desconto: i64 = l.get(5)?;
        Ok(ItemEntradaOs {
            tipo: l.get(0)?,
            produto_id: l.get(1)?,
            descricao: l.get(2)?,
            quantidade: numeros::escrever_quantidade(l.get(3)?),
            preco: numeros::escrever_dinheiro(l.get(4)?),
            desconto: if desconto > 0 { numeros::escrever_dinheiro(desconto) } else { String::new() },
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Resumo {
    pub id: String,
    pub numero: i64,
    pub caixa: String,
    pub situacao: String,
    pub nome_situacao: String,
    pub cliente: String,
    pub placa: String,
    pub veiculo: String,
    pub defeito: String,
    pub mecanico: String,
    pub total: String,
    pub previsao: String,
    pub atrasada: bool,
    pub quando: String,
}

fn listar_onde(conn: &Connection, filtro: &str, a: &str, b: &str, quais: &str) -> Resultado<Vec<Resumo>> {
    let ordem = match quais {
        "historico" => "o.criado_em DESC, o.id LIMIT 20",
        "previsao" => "o.previsao DESC, o.criado_em DESC, o.id",
        "abertas" => {
            "CASE o.situacao WHEN 'aprovada' THEN 0 WHEN 'orcamento' THEN 1 ELSE 2 END,
                     NULLIF(o.previsao, '') ASC NULLS LAST, o.criado_em DESC, o.id"
        }
        _ => {
            "CASE o.situacao WHEN 'aprovada' THEN 0 WHEN 'orcamento' THEN 1 WHEN 'rascunho' THEN 2
             WHEN 'pronta' THEN 3 WHEN 'entregue' THEN 4 ELSE 5 END, o.criado_em DESC, o.id"
        }
    };
    let hoje = fiscal::hoje(conn)?;
    let sql = format!(
        "SELECT o.id, o.numero, o.caixa_nome, o.situacao, o.cliente_nome, o.placa, o.veiculo, o.defeito, COALESCE(m.nome, ''),
                CASE WHEN o.situacao='entregue' THEN
                    COALESCE((SELECT SUM((i.quantidade * i.preco + 500) / 1000 - i.desconto) FROM ordem_servico_item i WHERE i.ordem_id = o.id), 0) - o.desconto
                ELSE COALESCE((SELECT SUM((i.falta*i.preco+500)/1000-i.desconto_restante) FROM ordem_item_saldo i WHERE i.ordem_id=o.id),0)-o.desconto_restante END,
                COALESCE(o.previsao, ''), strftime('%d/%m/%Y', o.criado_em, 'localtime')
           FROM ordem_saldo o LEFT JOIN usuario m ON m.id = o.mecanico_id
           LEFT JOIN pessoa cliente ON cliente.id = o.cliente_id
          WHERE {filtro}
          ORDER BY {ordem}"
    );
    let mut c = conn.prepare(&sql)?;
    let linhas = c.query_map(params![a, b], |l| {
        let situacao: String = l.get(3)?;
        let previsao: String = l.get(10)?;
        let placa: String = l.get(5)?;
        Ok(Resumo {
            id: l.get(0)?,
            numero: l.get(1)?,
            caixa: l.get(2)?,
            nome_situacao: nome_situacao(&situacao).to_string(),
            atrasada: !previsao.is_empty() && previsao < hoje && matches!(situacao.as_str(), "orcamento" | "aprovada"),
            situacao,
            cliente: l.get(4)?,
            placa: documento::escrever_placa(&placa),
            veiculo: l.get(6)?,
            defeito: l.get(7)?,
            mecanico: l.get(8)?,
            total: numeros::escrever_dinheiro(l.get(9)?),
            previsao: fiscal::data_br(&previsao),
            quando: l.get::<_, Option<String>>(11)?.unwrap_or_default(),
        })
    })?;
    Ok(linhas.collect::<Result<_, _>>()?)
}

/// Lista as OS. `quais`: abertas (orçamento e em serviço), prontas,
/// entregues ou todas. O número explícito é exato. A busca combina os demais campos da OS.
pub fn listar(conn: &Connection, quais: &str, busca: &str) -> Resultado<Vec<Resumo>> {
    let situacao = match quais {
        // O rascunho aparece em Abertas (e em Todas), com a situação "Rascunho".
        "abertas" => "o.situacao IN ('rascunho', 'orcamento', 'aprovada')",
        "prontas" => "o.situacao = 'pronta'",
        "entregues" => "o.situacao = 'entregue'",
        _ => "1 = 1",
    };
    let termos = texto::busca_por_campos(busca, "os");
    if termos.numero.is_none() && termos.datas.is_empty() && termos.palavras.is_empty() {
        return listar_onde(conn, &format!("{situacao} AND ?1 = ?2"), "", "", quais);
    }
    // Uma única linha por OS, mesmo quando o telefone anotado e o celular atual coincidem.
    // A data sem ano precede a ordem habitual das situações.
    let ordem = if termos.datas.iter().any(|t| t.len() == 5) { "previsao" } else { quais };
    let filtros = serde_json::json!({"datas":termos.datas,"palavras":termos.palavras}).to_string();
    listar_onde(
        conn,
        &format!(
            "{situacao} AND (?2='' OR o.numero=?2)
             AND NOT EXISTS (
                 SELECT 1 FROM json_each(?1,'$.datas') d
                  WHERE strftime('%Y',o.previsao) IS NULL OR d.value NOT IN
                    (strftime('%d/%m',o.previsao),strftime('%d/%m/%Y',o.previsao),strftime('%m/%Y',o.previsao)))
             AND NOT EXISTS (
                 SELECT 1 FROM json_each(?1,'$.palavras') t
                  WHERE instr(normalizar(o.cliente_nome || ' ' || o.veiculo || ' ' || COALESCE(m.nome,'')),t.value)=0
                    AND CAST(o.numero AS TEXT)<>t.value
                    AND instr(rustinho_compactar(o.placa),rustinho_compactar(t.value))=0
                    AND instr(rustinho_compactar(o.telefone),rustinho_compactar(t.value))=0
                    AND instr(rustinho_compactar(COALESCE(cliente.celular,'')),rustinho_compactar(t.value))=0)"
        ),
        &filtros,
        termos.numero.as_deref().unwrap_or_default(),
        ordem,
    )
}

/// Quantas OS em cada situação (para as pílulas e o Início).
pub fn contagem(conn: &Connection) -> Resultado<serde_json::Value> {
    let (abertas, prontas, atrasadas): (i64, i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(situacao IN ('rascunho', 'orcamento', 'aprovada')), 0), COALESCE(SUM(situacao = 'pronta'), 0),
                COALESCE(SUM(situacao IN ('orcamento', 'aprovada') AND previsao IS NOT NULL AND previsao < date('now', 'localtime')), 0)
           FROM ordem_servico",
        [],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
    )?;
    Ok(serde_json::json!({ "abertas": abertas, "prontas": prontas, "atrasadas": atrasadas }))
}

// ---------------------------------------------------------------------------
// Entrega (vira venda)
// ---------------------------------------------------------------------------

// Só uma ordem sem cadastro pode receber a ficha escolhida na venda.
pub(super) fn mesmo_cliente(id: &str, nome: &str, cadastro: &str, cliente: &str) -> bool {
    if !id.is_empty() {
        return id == cadastro;
    }
    if cadastro.is_empty() {
        return texto::limpar(nome).to_lowercase() == texto::limpar(cliente).to_lowercase();
    }
    fn sem_acento(t: &str) -> String {
        use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};
        t.nfd().filter(|c| !c.is_whitespace() && !is_combining_mark(*c)).flat_map(char::to_lowercase).collect()
    }
    let nome = sem_acento(nome);
    !nome.is_empty() && nome == sem_acento(cliente)
}

/// A venda da OS foi concluída: OS entregue.
pub fn entregue_na_venda(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    os_id: &str,
    venda_id: &str,
) -> Resultado<()> {
    fechar_na_venda(conn, dispositivo, usuario_id, os_id, venda_id, false)
}

/// (`encerrando`: a venda é a de uma entrega de antes, e não falta nada.)
fn fechar_na_venda(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    os_id: &str,
    venda_id: &str,
    encerrando: bool,
) -> Resultado<()> {
    let (atual, numero) = situacao_de(conn, os_id)?;
    if atual == "entregue" || atual == "cancelada" || atual == "rascunho" {
        return Err(Erro::validacao("Esta OS já foi entregue ou cancelada."));
    }
    let (anterior, nome, cadastro, cliente, desta_ordem): (String, String, String, String, bool) = conn.query_row(
        "SELECT COALESCE(o.cliente_id,''), o.cliente_nome, COALESCE(v.cliente_id,''), v.cliente_nome, v.ordem_id IS o.id
           FROM ordem_servico o JOIN venda v ON v.id=?2 WHERE o.id=?1",
        params![os_id, venda_id],
        |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
    )?;
    let mesmo = mesmo_cliente(&anterior, &nome, &cadastro, &cliente);
    if !mesmo && !encerrando {
        return Err(Erro::campo(
            "cliente",
            format!("Esta ordem está em nome de {nome}. Para entregar a outra pessoa, mude o cliente na ordem."),
        ));
    }
    if mesmo && desta_ordem && anterior.is_empty() && !cadastro.is_empty() {
        // As entregas anteriores continuam com o nome digitado, como na troca de cliente da OS.
        conn.execute(
            "UPDATE ordem_servico SET cliente_id=?2, cliente_nome=?3, atualizado_em=?4,
                vendas_antes_da_troca=(SELECT json_group_array(id) FROM (SELECT id FROM venda
                    WHERE ordem_id=?1 AND situacao='concluida' AND id<>?5 ORDER BY id))
              WHERE id=?1 AND cliente_id IS NULL",
            params![os_id, cadastro, cliente, tempo::agora(), venda_id],
        )?;
    }
    let pendente: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM ordem_item_saldo WHERE ordem_id=?1 AND falta>0)
                      OR EXISTS(SELECT 1 FROM ordem_encomenda WHERE ordem_id=?1)",
        [os_id],
        |l| l.get(0),
    )?;
    if pendente {
        if desta_ordem {
            auditoria::registrar(
                conn,
                dispositivo,
                Some(usuario_id),
                "os.entregar",
                "ordem_servico",
                os_id,
                &[format!("OS {numero} entregue em parte")],
            )?;
        }
        return Ok(());
    }
    let agora = tempo::agora();
    conn.execute(
        "UPDATE ordem_servico SET situacao = 'entregue', venda_id = ?2, entregue_em = ?3, atualizado_em = ?3 WHERE id = ?1",
        params![os_id, venda_id, agora],
    )?;
    auditoria::registrar(
        conn,
        dispositivo,
        Some(usuario_id),
        "os.entregar",
        "ordem_servico",
        os_id,
        &[format!("OS {numero} entregue")],
    )?;
    Ok(())
}

/// A venda da OS foi cancelada: a OS volta para "pronta".
pub(crate) fn reabrir_encomenda_paga(
    conn: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    venda: &str,
) -> Resultado<()> {
    let alvo: Option<(String, i64)> = conn
        .query_row(
            "SELECT o.id,o.numero FROM ordem_servico o JOIN ordem_encomenda e ON e.ordem_id=o.id
         WHERE e.venda_id=?1 AND o.situacao='entregue' LIMIT 1",
            [venda],
            |l| Ok((l.get(0)?, l.get(1)?)),
        )
        .optional()?;
    if let Some((id, numero)) = alvo {
        conn.execute(
            "UPDATE ordem_servico SET situacao='pronta',venda_id=NULL,entregue_em=NULL,atualizado_em=?2 WHERE id=?1",
            params![id, tempo::agora()],
        )?;
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "os.alterar",
            "ordem_servico",
            &id,
            &[format!("OS {numero} reaberta para entregar a peça já paga após desfazer a devolução.")],
        )?;
    }
    Ok(())
}

pub fn cancelar_da_venda(conn: &Connection, dispositivo: &str, usuario_id: &str, venda_id: &str) -> Resultado<()> {
    // E10 (revisão da fase 6): a volta a "pronta" fica no histórico da OS.
    let voltam: Vec<(String, i64)> = conn
        .prepare("SELECT id, numero FROM ordem_servico WHERE (venda_id=?1 OR id=(SELECT ordem_id FROM venda WHERE id=?1)) AND situacao='entregue'")?
        .query_map([venda_id], |l| Ok((l.get(0)?, l.get(1)?)))?
        .collect::<Result<_, _>>()?;
    for (id, numero) in voltam {
        // Após uma duplicidade entre caixas, outra venda ainda pode cobrir
        // a ordem inteira. Preservar o vínculo que continua valendo.
        let restante: Option<String> = conn
            .query_row(
                "SELECT v.id FROM venda v JOIN ordem_servico o ON v.ordem_id=o.id
              WHERE o.id=?1 AND v.situacao='concluida' AND v.id<>?2
                AND NOT EXISTS (SELECT 1 FROM ordem_item_saldo WHERE ordem_id=o.id AND falta>0)
                AND NOT EXISTS (SELECT 1 FROM ordem_encomenda WHERE ordem_id=o.id)
              ORDER BY v.id IS o.venda_id DESC,v.criado_em DESC,v.id LIMIT 1",
                params![id, venda_id],
                |l| l.get(0),
            )
            .optional()?;
        if let Some(venda) = restante {
            conn.execute(
                "UPDATE ordem_servico SET venda_id=?2,atualizado_em=?3 WHERE id=?1 AND venda_id IS NOT ?2",
                params![id, venda, tempo::agora()],
            )?;
            auditoria::registrar(
                conn,
                dispositivo,
                Some(usuario_id),
                "os.situacao",
                "ordem_servico",
                &id,
                &[format!(
                    "OS {numero} continua entregue após o cancelamento. As vendas restantes cobrem todos os itens."
                )],
            )?;
            continue;
        }
        conn.execute(
            "UPDATE ordem_servico SET situacao='pronta',venda_id=NULL,entregue_em=NULL,atualizado_em=?2 WHERE id=?1",
            params![id, tempo::agora()],
        )?;
        auditoria::registrar(
            conn,
            dispositivo,
            Some(usuario_id),
            "os.situacao",
            "ordem_servico",
            &id,
            &[format!(
                "OS {numero}: {} → {} (a venda da entrega foi cancelada)",
                nome_situacao("entregue"),
                nome_situacao("pronta")
            )],
        )?;
    }
    Ok(())
}

/// Carros conhecidos pela placa (para preencher a OS): o cliente e o carro.
pub fn por_placa(conn: &Connection, placa: &str) -> Resultado<Option<serde_json::Value>> {
    let p = documento::limpar(placa);
    if p.len() < 7 {
        return Ok(None);
    }
    let r: Option<(String, String, String, String, String)> = conn
        .query_row(
            "SELECT p.id, p.nome, COALESCE(NULLIF(p.celular, ''), p.telefone), v.descricao, v.placa
               FROM pessoa_veiculo v JOIN pessoa p ON p.id = v.pessoa_id WHERE v.placa = ?1 LIMIT 1",
            [&p],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?, l.get(4)?)),
        )
        .optional()?;
    if let Some(r) = r {
        return Ok(Some(serde_json::json!({
            "clienteId": r.0, "cliente": r.1, "telefone": r.2, "veiculo": r.3, "placa": documento::escrever_placa(&r.4),
        })));
    }
    // Sem cadastro: a última OS desse carro.
    let o: Option<(String, String, String)> = conn
        .query_row(
            "SELECT cliente_nome, telefone, veiculo FROM ordem_servico WHERE placa = ?1 AND situacao <> 'rascunho'
              ORDER BY criado_em DESC LIMIT 1",
            [&p],
            |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?)),
        )
        .optional()?;
    Ok(o.map(|o| {
        serde_json::json!({ "clienteId": "", "cliente": o.0, "telefone": o.1, "veiculo": o.2, "placa": documento::escrever_placa(&p) })
    }))
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos da oficina: ordens de serviço (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, marcar_feita, Classe, Comando, Estorno, Filtro, Id, Pedido};
    use crate::erro::Resultado;
    use crate::operacoes::{self, Operacao};
    use crate::{oficina, sync};

    pub const COMANDOS: &[Comando] = &[
        Comando { nome: "os_listar", classe: Classe::Leitura, funcao: os_listar },
        Comando { nome: "os_abrir", classe: Classe::Leitura, funcao: os_abrir },
        Comando { nome: "os_calcular", classe: Classe::Leitura, funcao: os_calcular },
        Comando { nome: "os_salvar", classe: Classe::Caixa, funcao: os_salvar },
        Comando { nome: "os_rascunho_salvar", classe: Classe::Caixa, funcao: os_rascunho_salvar },
        Comando { nome: "os_rascunho_excluir", classe: Classe::Caixa, funcao: os_rascunho_excluir },
        Comando { nome: "os_rascunho_pode", classe: Classe::Leitura, funcao: os_rascunho_pode },
        Comando { nome: "os_situacao", classe: Classe::Caixa, funcao: os_situacao },
        Comando { nome: "os_cancelar", classe: Classe::Caixa, funcao: os_cancelar },
        Comando { nome: "os_placa", classe: Classe::Leitura, funcao: os_placa },
    ];

    fn os_listar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        Ok(json!({
            "itens": oficina::listar(p.conn, &d.quais, &d.texto)?,
            "contagem": oficina::contagem(p.conn)?,
        }))
    }

    fn os_abrir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        Ok(json!(oficina::ficha(p.conn, &d.id)?))
    }

    fn os_calcular(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: oficina::Entrada = ler(dados)?;
        let c = oficina::calcular(p.conn, &d)?;
        let exige = !p.gerente
            && c.erro.is_empty()
            && matches!(
                oficina::conferir_precos(p.conn, &d, &c, false),
                Err(crate::erro::Erro::Validacao { campo: Some(campo), .. }) if campo=="gerente"
            );
        let mut resposta = json!(c);
        resposta["exigeGerente"] = json!(exige);
        Ok(resposta)
    }

    /// Reserva a conclusão antes de gravar. A OS que já existe, salva sem rascunho, pode não ter mudado: ela não reserva,
    /// e volta como estava, para o [`sem_mudanca`] dizer no fim se há o que concluir.
    fn reservar(tx: &rusqlite::Connection, op: Option<&mut Operacao>, id: &str) -> Resultado<Option<Value>> {
        if !id.is_empty() && op.as_ref().is_some_and(|op| op.trabalho_id.is_empty()) {
            return Ok(Some(json!(oficina::ficha(tx, id)?)));
        }
        operacoes::reservar_antes_de_gravar(tx, op)?;
        Ok(None)
    }

    fn sem_mudanca(op: Option<&mut Operacao>, antes: Option<Value>, depois: &Value) {
        if let Some(op) = op {
            op.sem_mudanca = antes.as_ref() == Some(depois);
        }
    }

    fn os_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: oficina::Entrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let gerente = p.acesso.gerente_autorizou(&tx, p.gerente)?;
        let antes = reservar(&tx, p.operacao.as_mut(), &d.id)?;
        let id = oficina::salvar_com_permissao(&tx, p.disp, p.usuario_id, &d, gerente)?;
        let resposta = json!(oficina::ficha(&tx, &id)?);
        sem_mudanca(p.operacao.as_mut(), antes, &resposta);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn os_rascunho_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: oficina::Entrada = ler(dados)?;
        let tx = p.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let antes = reservar(&tx, p.operacao.as_mut(), &d.id)?;
        let id = oficina::salvar_rascunho(&tx, p.disp, p.usuario_id, &d)?;
        let resposta = json!(oficina::ficha(&tx, &id)?);
        sem_mudanca(p.operacao.as_mut(), antes, &resposta);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn os_rascunho_excluir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Id = ler(dados)?;
        let tx = p.conn.transaction()?;
        oficina::excluir_rascunho(&tx, p.disp, p.usuario_id, &d.id)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn os_rascunho_pode(p: &mut Pedido, _dados: Value) -> Resultado<Value> {
        let caixas = sync::bloqueios_de_rascunho(p.conn)?;
        Ok(json!({ "pode": caixas.is_empty(), "caixas": caixas }))
    }

    fn os_situacao(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Situacao = ler(dados)?;
        let tx = p.conn.transaction()?;
        oficina::mudar(&tx, p.disp, p.usuario_id, &d.id, &d.situacao)?;
        let resposta = json!(oficina::ficha(&tx, &d.id)?);
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn os_cancelar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let tx = p.conn.transaction()?;
        crate::recuperacao::confirmar_janelinha(&tx, p.disp, p.usuario_id, "os_cancelar", &dados)?;
        let d: Estorno = ler(dados)?;
        oficina::cancelar(&tx, p.disp, p.usuario_id, &d.id, &d.motivo)?;
        let resposta = Value::Null;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    fn os_placa(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Filtro = ler(dados)?;
        Ok(json!(oficina::por_placa(p.conn, &d.texto)?))
    }

    #[derive(Deserialize, Default)]
    #[serde(default)]
    struct Situacao {
        id: String,
        situacao: String,
    }
}

/// R13 (B5 da R7): os itens das OS ainda abertas (nem entregues nem canceladas) com a peça juntada D passam para K.
pub fn passar_para_juncao(conn: &Connection, d: &str, k: &str) -> Resultado<usize> {
    Ok(conn.execute(
        "UPDATE ordem_servico_item SET produto_id = ?2 WHERE produto_id = ?1
           AND ordem_id IN (SELECT id FROM ordem_servico WHERE situacao NOT IN ('entregue', 'cancelada'))",
        rusqlite::params![d, k],
    )?)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::banco::Banco;
    use crate::vendas::{self, PagamentoEntrada, VendaEntrada};
    use crate::{caixa, pessoas, produtos, usuarios};

    #[test]
    fn tel03_numero_para_avisar_o_cliente_sem_repetir_pais() {
        let b = Banco::em_memoria().unwrap();
        for (telefone, destino) in [
            ("+55 00 00000-0001", "5500000000001"),
            ("010 00000-0001", "5510000000001"),
            ("10 00000-0001", "5510000000001"),
            ("123", ""),
        ] {
            let e = Entrada { telefone: telefone.into(), ..Default::default() };
            let dados = serde_json::to_value(calcular(&b.conn, &e).unwrap()).unwrap();
            assert_eq!(dados["numeroWhatsapp"], destino);
        }
    }

    #[test]
    fn os_do_orcamento_a_entrega() {
        let b = Banco::em_memoria().unwrap();
        crate::config::gravar(&b.conn, "desconto_peca", "500").unwrap();
        crate::config::gravar(&b.conn, "desconto_servico", "500").unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Pastilha".into();
        f.custo = "40".into();
        f.estoque_inicial = "4".into();
        let pastilha = produtos::salvar(c, d, &u, &f).unwrap(); // preço 80
        let mut p = pessoas::ficha_nova(c, "cliente").unwrap();
        p.nome = "Carlos".into();
        let cliente = pessoas::salvar(c, d, &u, &p).unwrap();

        let mut e = Entrada {
            cliente_id: cliente.clone(),
            placa: "abc1d23".into(),
            veiculo: "Gol G5 1.6".into(),
            km: "85000".into(),
            defeito: "Barulho ao frear".into(),
            itens: vec![
                ItemEntradaOs {
                    tipo: "peca".into(),
                    produto_id: pastilha.clone(),
                    quantidade: "1".into(),
                    ..Default::default()
                },
                ItemEntradaOs {
                    tipo: "servico".into(),
                    descricao: "Troca de pastilhas".into(),
                    preco: "60".into(),
                    ..Default::default()
                },
            ],
            desconto: "10".into(),
            ..Default::default()
        };
        // Serviço sem descrição não passa.
        let mut sem = e.clone();
        sem.itens[1].descricao = String::new();
        assert!(salvar(c, d, &u, &sem).is_err());

        // O desconto geral também alcança a mão de obra sem cadastro.
        assert!(salvar(c, d, &u, &e).is_err());
        usuarios::definir_gerente(c, &u, true).unwrap();
        let id = salvar(c, d, &u, &e).unwrap();
        let o = ficha(c, &id).unwrap();
        assert_eq!(
            (o.situacao.as_str(), o.calculo.pecas.as_str(), o.calculo.servicos.as_str()),
            ("orcamento", "80,00", "60,00")
        );
        assert_eq!(o.calculo.total, "130,00");
        assert_eq!(o.placa, "ABC1D23");
        // O carro foi para o cadastro do cliente e a placa acha o cliente.
        let achou = por_placa(c, "ABC-1D23").unwrap().unwrap();
        assert_eq!(achou["cliente"], "Carlos");

        // Muda e passa pelas situações; o estoque ainda não mexeu.
        e.id = id.clone();
        e.itens[0].quantidade = "2".into();
        salvar(c, d, &u, &e).unwrap();
        assert!(mudar(c, d, &u, &id, "pronta").is_err());
        mudar(c, d, &u, &id, "aprovada").unwrap();
        mudar(c, d, &u, &id, "pronta").unwrap();
        assert_eq!(crate::estoque::saldo(c, &pastilha).unwrap(), 4_000);
        assert_eq!(listar(c, "prontas", "").unwrap().len(), 1);
        let avisos = crate::avisos::do_dia(c).unwrap();
        assert!(avisos.iter().any(|a| a.id == "oficina_prontas" && a.texto == "1 carro pronto para entregar"));
        assert_eq!(listar(c, "todas", "abc1").unwrap().len(), 1);
        assert_eq!(listar(c, "todas", "carlos").unwrap().len(), 1);

        // Entrega: vira venda (peças saem do estoque, o serviço não).
        let pv = crate::vendas::os_para_venda(c, &id).unwrap();
        assert_eq!(pv.itens.len(), 2);
        let venda = VendaEntrada {
            itens: pv.itens,
            tabela: 1,
            cliente_id: pv.cliente_id,
            desconto: pv.desconto,
            pagamentos: vec![PagamentoEntrada { forma: "pix".into(), valor: "210".into(), ..Default::default() }],
            os_id: id.clone(),
            ..Default::default()
        };
        let calc = vendas::calcular(c, &venda).unwrap();
        assert_eq!(calc.total, "210,00"); // 160 + 60 − 10
        assert!(calc.itens[1].servico);
        let venda_id = vendas::concluir(c, d, &u, &venda).unwrap();
        assert_eq!(crate::estoque::saldo(c, &pastilha).unwrap(), 2_000);
        let o = ficha(c, &id).unwrap();
        assert_eq!((o.situacao.as_str(), o.venda_id.as_str()), ("entregue", venda_id.as_str()));
        assert!(salvar(c, d, &u, &e).is_err());
        assert!(crate::impressao::ordem_servico(c, &id).unwrap().contains("Troca de pastilhas"));

        // Cancelou a venda: a OS volta para pronta e as peças voltam.
        vendas::cancelar(c, d, &u, &venda_id, "teste").unwrap();
        assert_eq!(ficha(c, &id).unwrap().situacao, "pronta");
        assert_eq!(crate::estoque::saldo(c, &pastilha).unwrap(), 4_000);
        cancelar(c, d, &u, &id, "cliente desistiu").unwrap();
        assert!(crate::vendas::os_para_venda(c, &id).is_err());
    }

    /// E14 (passo 6.5), caracterização: a OS guarda o código e o nome da peça
    /// no item (`ordem_servico_item.codigo` e `.descricao`, desde a 0008), mas a
    /// ficha e a reimpressão recalculam pelo cadastro de HOJE. Uma OS antiga sai
    /// com o nome novo da peça. O certo: mostrar o que foi gravado na OS.
    #[test]
    fn e14_os_antiga_mostra_o_nome_e_o_codigo_gravados() {
        let b = Banco::em_memoria().unwrap();
        let (c, d) = (&b.conn, b.dispositivo.as_str());
        let u = usuarios::criar(c, d, "Maria", "1234", true).unwrap().id;
        caixa::abrir(c, d, &u, "Caixa 1", "0").unwrap();
        let mut f = produtos::ficha_nova(c).unwrap();
        f.nome = "Pastilha Antiga".into();
        f.custo = "40".into();
        let pastilha = produtos::salvar(c, d, &u, &f).unwrap();
        let mut p = pessoas::ficha_nova(c, "cliente").unwrap();
        p.nome = "Carlos".into();
        let cliente = pessoas::salvar(c, d, &u, &p).unwrap();
        let e = Entrada {
            cliente_id: cliente,
            placa: "abc1d23".into(),
            veiculo: "Gol G5 1.6".into(),
            defeito: "Barulho ao frear".into(),
            itens: vec![ItemEntradaOs {
                tipo: "peca".into(),
                produto_id: pastilha.clone(),
                quantidade: "1".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let id = salvar(c, d, &u, &e).unwrap();
        let (codigo_gravado, nome_gravado): (String, String) = c
            .query_row("SELECT codigo, descricao FROM ordem_servico_item WHERE ordem_id = ?1", [&id], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap();
        assert_eq!(nome_gravado, "Pastilha Antiga");
        // Depois, a peça muda de nome e de código no cadastro.
        let mut f = produtos::ficha(c, &pastilha).unwrap();
        f.nome = "Pastilha Nova".into();
        f.codigo = "PAST-NOVA".into();
        produtos::salvar(c, d, &u, &f).unwrap();
        let o = ficha(c, &id).unwrap();
        let item = &o.calculo.itens[0];
        let impresso = crate::impressao::ordem_servico(c, &id).unwrap();
        let mut erros = Vec::new();
        if item.descricao != nome_gravado {
            erros.push(format!("ficha: nome {:?}, gravado {:?}", item.descricao, nome_gravado));
        }
        if item.codigo != codigo_gravado {
            erros.push(format!("ficha: código {:?}, gravado {:?}", item.codigo, codigo_gravado));
        }
        if !impresso.contains("Pastilha Antiga") || impresso.contains("Pastilha Nova") {
            erros.push("a reimpressão mostra o nome de hoje, não o gravado".into());
        }
        assert!(erros.is_empty(), "{}", erros.join("\n"));
    }
}

#[cfg(test)]
#[test]
fn oficina_lista_inteira_e_historico_da_placa() {
    let b = crate::banco::Banco::em_memoria().unwrap();
    let c = &b.conn;
    c.execute_batch(
        "WITH RECURSIVE numeros(n) AS (VALUES(1) UNION ALL SELECT n+1 FROM numeros WHERE n<301)
         INSERT INTO ordem_servico(id, numero, dispositivo, caixa_nome, situacao, cliente_nome, placa,
                                    criado_em, atualizado_em, previsao)
         SELECT 'os-'||n, n, 'disp', 'Oficina', CASE WHEN n<3 THEN 'aprovada' ELSE 'orcamento' END,
                'João','ABC1D23','2026-01-01','2026-02-01', CASE WHEN n=2 THEN '2026-01-10' END FROM numeros;
         INSERT INTO ordem_servico(id, numero, dispositivo, caixa_nome, situacao, placa, criado_em, atualizado_em)
         VALUES ('r',0,'disp','Oficina','rascunho','ABC1D23','2026-01-01','2026-01-01');",
    )
    .unwrap();
    let abertas = listar(c, "abertas", "").unwrap();
    assert_eq!(abertas.len(), 302);
    assert_eq!(abertas[0].numero, 2);
    assert_eq!(abertas.last().unwrap().situacao, "rascunho");
    assert_eq!(listar(c, "todas", "BC1D").unwrap().len(), 302);
    for busca in ["OS 154", "os 154", "154"] {
        let achadas = listar(c, "abertas", busca).unwrap();
        assert_eq!(achadas.len(), 1);
        assert_eq!(achadas[0].numero, 154);
    }
    let f = ficha(c, "os-154").unwrap();
    assert_eq!(serde_json::to_value(&f).unwrap()["atualizadoEm"], "2026-02-01");
    assert!(!f.historico.is_empty());
    assert!(f.historico.iter().all(|o| o.numero > 0 && o.numero != 154));
}
