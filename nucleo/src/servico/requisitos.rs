//! Requisitos de uma operação que dependem de um cadastro ou de uma
//! configuração (navegação contextual guiada). A operação que não pode seguir
//! recusa com `Erro::campo("requisito:<id>", mensagem)`; a tela leva ao lugar
//! de resolver e só volta quando `conferir` diz, pelo banco, que o requisito
//! foi satisfeito. Só `salvar_documentos` grava: o estado ou o CNPJ da loja,
//! pedido no vão dos avisos, sem sair da tela (dono, 29/12/2026).

use rusqlite::Connection;
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::{auditoria, config, documento};

/// CNPJ da loja (importação de XML em Peças e em Compras).
pub const CNPJ_DA_LOJA: &str = "loja.cnpj";
pub const CAMPO_CNPJ_DA_LOJA: &str = "requisito:loja.cnpj";
/// Estado (UF) e CNPJ da loja (conferência fiscal).
pub const UF_E_CNPJ_DA_LOJA: &str = "loja.uf_cnpj";
/// Rascunho de OS novo (caso 6 da C8, 0.9.18): nenhum caixa da loja sem
/// confirmar uma versão que entende rascunho (veja
/// `sync::bloqueios_de_rascunho`). Resolve-se em Configurações ›
/// Simultaneidade › Caixas (atualizar o caixa ou retirá-lo da loja).
pub const RASCUNHO_DE_OS: &str = "caixas.rascunho";
pub const CAMPO_RASCUNHO_DE_OS: &str = "requisito:caixas.rascunho";
/// Caso 7 (C8, dev3.3): operação com dinheiro de um registro comprovadamente
/// inconsistente. O id leva o registro exato: `caixas.referencia|<tabela>|<chave JSON>`
/// (o `campo` da recusa é `sync::CAMPO_REFERENCIA` com esse final). Resolve-se em
/// Configurações › Simultaneidade › Caixas, por decisão do gerente (aceitar como
/// está ou restaurar o backup do caixa de origem).
pub const REFERENCIA: &str = "caixas.referencia";
/// 016 T086 (dono, 10/12): receber uma venda com o caixa deste computador fechado. O "Receber" leva ao Caixa;
/// satisfeito quando este computador tem o caixa aberto (depende do computador: só o comando o confere).
pub const CAIXA_ABERTO: &str = "caixa.aberto";
/// 016 (R1.10, D7; N-33): as pendências de identificação com a ligação do fornecedor em disputa entre caixas. O
/// gerente escolhe em Assistente de XML › Duplicatas › Diferenças entre caixas; satisfeito quando não sobra nenhuma.
pub const PECAS_DISPUTA: &str = "pecas.disputa";

/// Por que a importação de cadastros (Peças) precisa do CNPJ da loja.
pub const PARA_CADASTROS: &str = "É por ele que o Rustinho separa as notas da loja das notas de fornecedores.";
/// Por que a importação de compras precisa do CNPJ da loja.
pub const PARA_COMPRAS: &str = "É por ele que o Rustinho confere se a nota de compra foi emitida para a loja.";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Situacao {
    pub id: String,
    pub satisfeito: bool,
    /// O que ainda falta (vazio quando satisfeito).
    pub falta: String,
    /// Os campos que a pessoa preenche aqui para resolver: "uf", "cnpj" ou "troco". Vazio quando satisfeito e quando não
    /// se resolve preenchendo um campo neste computador.
    pub faltam: Vec<&'static str>,
    /// Quem está conectado vai precisar da senha do gerente para gravar o que está em `faltam`? Só o comando sabe quem é
    /// a pessoa: a conferência pelo banco deixa `false`.
    pub pede_gerente: bool,
}

/// O que falta nos dados da loja para esta exigência: o campo e a frase de cada um. A importação precisa de um CNPJ; a
/// conferência fiscal aceita também o CPF e olha o estado.
fn faltas_da_loja(conn: &Connection, id: &str) -> Resultado<Vec<(&'static str, &'static str)>> {
    let mut faltas = Vec::new();
    if id == UF_E_CNPJ_DA_LOJA && !uf_salva(conn)? {
        faltas.push(("uf", "O estado (UF) da loja ainda não está salvo."));
    }
    let documento =
        if id == CNPJ_DA_LOJA { config::cnpj_para_importar(conn)? } else { config::documento_da_loja(conn)? };
    if let Err(falta) = documento {
        faltas.push(("cnpj", falta));
    }
    Ok(faltas)
}

/// O estado gravado existe? (o de um backup antigo pode não existir)
fn uf_salva(conn: &Connection) -> Resultado<bool> {
    let uf = config::ler(conn, "loja_uf")?.unwrap_or_default();
    Ok(documento::UFS.contains(&uf.trim().to_uppercase().as_str()))
}

/// Grava só o estado ou o CNPJ da loja, para resolver esta exigência sem sair da tela. O que já está bom nunca é trocado
/// (pode ter chegado de outro caixa). Se ainda faltar, recusa no campo que falta, e quem chama desfaz a transação.
/// Devolve os campos gravados (nenhum = não faltava nada).
pub fn salvar_documentos(
    tx: &Connection,
    dispositivo: &str,
    usuario_id: &str,
    id: &str,
    uf: Option<&str>,
    cnpj: Option<&str>,
) -> Resultado<Vec<&'static str>> {
    let faltas = faltas_da_loja(tx, id)?;
    if faltas.is_empty() {
        return Ok(Vec::new());
    }
    let mut gravados = Vec::new();
    let mut detalhes = Vec::new();
    let mut gravar = |campo, chave, valor: String, detalhe: String| {
        gravados.push(campo);
        detalhes.push(detalhe);
        config::gravar(tx, chave, &valor)
    };
    let veio = |digitado: &&str| !digitado.trim().is_empty();
    if let Some(uf) = uf.filter(veio) {
        if !uf_salva(tx)? {
            let uf = config::conferir_uf(uf)?;
            let detalhe = format!("Estado da loja: {uf}");
            gravar("uf", "loja_uf", uf, detalhe)?;
        }
    }
    if let Some(cnpj) = cnpj.filter(veio) {
        if faltas.iter().any(|(campo, _)| *campo == "cnpj") {
            let cnpj = config::conferir_cnpj(cnpj)?;
            let detalhe = format!("CNPJ da loja: {}", documento::escrever(&cnpj));
            gravar("cnpj", "loja_cnpj", cnpj, detalhe)?;
        }
    }
    if let Some((campo, falta)) = faltas_da_loja(tx, id)?.first() {
        return Err(Erro::campo(campo, *falta));
    }
    auditoria::registrar(tx, dispositivo, Some(usuario_id), "loja.documentos", "config", "loja", &detalhes)?;
    Ok(gravados)
}

/// O requisito está satisfeito pelo que está gravado no banco?
pub fn conferir(conn: &Connection, id: &str) -> Resultado<Situacao> {
    // Caso 7: o requisito com o registro exato.
    if let Some(resto) = id.strip_prefix(REFERENCIA).and_then(|r| r.strip_prefix('|')) {
        let Some((tabela, chave)) = resto.split_once('|').filter(|(t, c)| !t.is_empty() && !c.is_empty()) else {
            return Err(Erro::validacao(format!("Requisito desconhecido: {id}.")));
        };
        let bloqueia = crate::sync::referencia_inconsistente(conn, tabela, chave)?;
        let falta = if bloqueia {
            "O registro continua inconsistente: o gerente precisa aceitar como está ou restaurar o backup do caixa de origem."
                .to_string()
        } else {
            String::new()
        };
        return Ok(Situacao {
            id: id.to_string(),
            satisfeito: !bloqueia,
            falta,
            faltam: Vec::new(),
            pede_gerente: false,
        });
    }
    let mut faltam = Vec::new();
    let (satisfeito, falta) = match id {
        CNPJ_DA_LOJA | UF_E_CNPJ_DA_LOJA => {
            let (campos, frases): (Vec<_>, Vec<_>) = faltas_da_loja(conn, id)?.into_iter().unzip();
            faltam = campos;
            (faltam.is_empty(), frases.join(" "))
        }
        RASCUNHO_DE_OS => {
            let caixas = crate::sync::bloqueios_de_rascunho(conn)?;
            if caixas.is_empty() {
                (true, String::new())
            } else {
                let nomes = caixas.iter().map(|c| c.nome.clone()).collect::<Vec<_>>().join(", ");
                (false, format!("{nomes} ainda não confirmou uma versão do Rustinho que entende rascunho."))
            }
        }
        PECAS_DISPUTA => match crate::compras::pendencias::contar_em_disputa(conn)? {
            0 => (true, String::new()),
            1 => (false, "Escolha a peça de 1 item de XML em Duplicatas.".to_string()),
            n => (false, format!("Escolha as peças de {n} itens de XML em Duplicatas.")),
        },
        _ => return Err(Erro::validacao(format!("Requisito desconhecido: {id}."))),
    };
    Ok(Situacao { id: id.to_string(), satisfeito, falta, faltam, pede_gerente: false })
}

/// Para a operação que precisa do CNPJ da loja: o documento gravado (limpo),
/// ou a recusa com o requisito (a tela leva a Configurações › Loja). `para`
/// diz por que esta operação precisa dele.
pub fn exigir_cnpj_da_loja(conn: &Connection, para: &str) -> Resultado<String> {
    config::cnpj_para_importar(conn)?.map_err(|falta| {
        Erro::campo(CAMPO_CNPJ_DA_LOJA, format!("{falta} Informe o CNPJ da loja em Configurações → Loja. {para}"))
    })
}

#[derive(Debug, Serialize)]
pub struct Arquivos {
    pub existem: Vec<String>,
    pub faltam: Vec<String>,
}

/// Quais dos arquivos (ou pastas) escolhidos continuam no lugar.
pub fn arquivos(lista: &[String]) -> Arquivos {
    let (existem, faltam) = lista.iter().cloned().partition(|c| std::path::Path::new(c).exists());
    Arquivos { existem, faltam }
}

// ------------------------------------------------------------- comandos das telas

pub use comandos::COMANDOS;

/// Os comandos da navegação guiada (etapa 3 da modularização: vieram do `match` do
/// `api.rs` sem mudar nome, entrada, resposta nem permissão).
mod comandos {
    use rusqlite::TransactionBehavior;
    use serde::de::IgnoredAny;
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::dados::operacao_inteira;
    use crate::despacho::{ler, marcar_feita, Classe, Comando, Pedido};
    use crate::erro::{Erro, Resultado};
    use crate::requisitos;

    /// Quem pode mudar os dados da loja: a mesma ação do gerente do `config_salvar`.
    const ACAO: &str = "configuracoes";

    pub const COMANDOS: &[Comando] = &[
        // Navegação guiada: o requisito está satisfeito? os arquivos continuam lá?
        Comando { nome: "requisito_conferir", classe: Classe::Leitura, funcao: requisito_conferir },
        Comando { nome: "loja_documentos_salvar", classe: Classe::Gerente(ACAO), funcao: loja_documentos_salvar },
    ];

    // Navegação guiada (piloto 0.9.16): só leitura.
    fn requisito_conferir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Requisito = ler(dados)?;
        if d.id == requisitos::CAIXA_ABERTO {
            let aberto = crate::caixa::sessao_aberta(p.conn, p.disp)?.is_some();
            let falta = if aberto { "" } else { "O caixa deste computador ainda está fechado." };
            // Com a gaveta em outro computador, o caixa se abre por lá: aqui não há troco a digitar.
            let aqui = !aberto && crate::config::outra_gaveta_obrigatoria(p.conn, p.disp)?.is_none();
            return Ok(json!(requisitos::Situacao {
                id: d.id,
                satisfeito: aberto,
                falta: falta.to_string(),
                faltam: if aqui { vec!["troco"] } else { Vec::new() },
                // Abrir o caixa não é do gerente (`caixa_abrir`).
                pede_gerente: false,
            }));
        }
        let mut situacao = requisitos::conferir(p.conn, &d.id)?;
        situacao.pede_gerente = !situacao.faltam.is_empty() && !p.pode_sem_senha(ACAO)?;
        Ok(json!(situacao))
    }

    // Dono, 29/12/2026: o dado da loja que falta é pedido ali mesmo. O `config_salvar` grava a configuração inteira:
    // mandado só com o CNPJ, apagaria o resto.
    fn loja_documentos_salvar(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Documentos = ler(dados)?;
        if ![requisitos::CNPJ_DA_LOJA, requisitos::UF_E_CNPJ_DA_LOJA].contains(&d.requisito.as_str()) {
            return Err(Erro::Interno(format!("\"{}\" não se resolve com os dados da loja", d.requisito)));
        }
        let tx = p.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // A espera pela gravação pode ter trazido de outro caixa a saída da pessoa ou do gerente.
        p.acesso.conferir_sessao_ativa(&tx)?;
        p.acesso.exigir(&tx, ACAO)?;
        let (uf, cnpj) = (d.uf.as_deref(), d.cnpj.as_deref());
        let gravados = requisitos::salvar_documentos(&tx, p.disp, p.usuario_id, &d.requisito, uf, cnpj)?;
        let mut resposta = json!(requisitos::conferir(&tx, &d.requisito)?);
        resposta["gravados"] = json!(gravados);
        if gravados.is_empty() {
            return Ok(resposta);
        }
        operacao_inteira::numerar(&tx)?;
        marcar_feita(&tx, p.operacao.as_ref(), &resposta)?;
        tx.commit()?;
        Ok(resposta)
    }

    /// Um campo que não é daqui é recusado: a tela não pode achar que gravou o que o núcleo não gravou.
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct Documentos {
        requisito: String,
        uf: Option<String>,
        cnpj: Option<String>,
        #[serde(rename = "chaveOperacao")]
        _chave_operacao: Option<IgnoredAny>,
        #[serde(rename = "chaveTela")]
        _chave_tela: Option<IgnoredAny>,
    }

    #[derive(Deserialize)]
    struct Requisito {
        #[serde(default)]
        id: String,
    }
}
