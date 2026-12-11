//! Requisitos de uma operação que dependem de um cadastro ou de uma
//! configuração (navegação contextual guiada). A operação que não pode seguir
//! recusa com `Erro::campo("requisito:<id>", mensagem)`; a tela leva ao lugar
//! de resolver e só volta quando `conferir` diz, pelo banco, que o requisito
//! foi satisfeito. Nada aqui grava.

use rusqlite::Connection;
use serde::Serialize;

use crate::erro::{Erro, Resultado};
use crate::{config, documento};

/// Prefixo do `campo` do erro que diz qual requisito falta.
pub const PREFIXO: &str = "requisito:";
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
/// gerente escolhe em Configurações › Simultaneidade › Diferenças entre caixas; satisfeito quando não sobra nenhuma.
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
        return Ok(Situacao { id: id.to_string(), satisfeito: !bloqueia, falta });
    }
    let (satisfeito, falta) = match id {
        CNPJ_DA_LOJA => match documento_da_loja(conn)? {
            Ok(_) => (true, String::new()),
            Err(falta) => (false, falta.to_string()),
        },
        UF_E_CNPJ_DA_LOJA => {
            let uf = config::ler(conn, "loja_uf")?.unwrap_or_default();
            let uf_ok = documento::UFS.contains(&uf.trim().to_uppercase().as_str());
            match (uf_ok, documento_da_loja(conn)?) {
                (true, Ok(_)) => (true, String::new()),
                (false, Ok(_)) => (false, "O estado (UF) da loja ainda não está salvo.".to_string()),
                (true, Err(falta)) => (false, falta.to_string()),
                (false, Err(falta)) => (false, format!("O estado (UF) da loja ainda não está salvo. {falta}")),
            }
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
            1 => (false, "1 item de XML espera o gerente escolher a peça em Diferenças entre caixas.".to_string()),
            n => (false, format!("{n} itens de XML esperam o gerente escolher a peça em Diferenças entre caixas.")),
        },
        _ => return Err(Erro::validacao(format!("Requisito desconhecido: {id}."))),
    };
    Ok(Situacao { id: id.to_string(), satisfeito, falta })
}

/// Para a operação que precisa do CNPJ da loja: o documento gravado (limpo),
/// ou a recusa com o requisito (a tela leva a Configurações › Loja). `para`
/// diz por que esta operação precisa dele.
pub fn exigir_cnpj_da_loja(conn: &Connection, para: &str) -> Resultado<String> {
    documento_da_loja(conn)?.map_err(|falta| {
        Erro::campo(CAMPO_CNPJ_DA_LOJA, format!("{falta} Informe o CNPJ da loja em Configurações → Loja. {para}"))
    })
}

/// O documento da loja gravado (limpo), ou o que falta nele. A mesma regra
/// para conferir o requisito e para a operação que o exige: um valor gravado
/// mas inválido (de outra versão, de um backup restaurado) conta como
/// faltando, senão as notas da loja passariam por notas de fornecedores.
fn documento_da_loja(conn: &Connection) -> Resultado<Result<String, &'static str>> {
    let cnpj = documento::limpar(&config::ler(conn, "loja_cnpj")?.unwrap_or_default());
    Ok(if cnpj.is_empty() {
        Err("O CNPJ da loja ainda não está salvo.")
    } else if !config::documento_da_loja_valido(&cnpj) {
        Err("O CNPJ salvo não é válido.")
    } else {
        Ok(cnpj)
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
    use serde::Deserialize;
    use serde_json::{json, Value};

    use crate::despacho::{ler, Classe, Comando, Pedido};
    use crate::erro::Resultado;
    use crate::requisitos;

    pub const COMANDOS: &[Comando] = &[
        // Navegação guiada: o requisito está satisfeito? os arquivos continuam lá?
        Comando { nome: "requisito_conferir", classe: Classe::Leitura, funcao: requisito_conferir },
    ];

    // Navegação guiada (piloto 0.9.16): só leitura.
    fn requisito_conferir(p: &mut Pedido, dados: Value) -> Resultado<Value> {
        let d: Requisito = ler(dados)?;
        if d.id == requisitos::CAIXA_ABERTO {
            let aberto = crate::caixa::sessao_aberta(p.conn, p.disp)?.is_some();
            let falta = if aberto { "" } else { "O caixa deste computador ainda está fechado." };
            return Ok(json!(requisitos::Situacao { id: d.id, satisfeito: aberto, falta: falta.to_string() }));
        }
        Ok(json!(requisitos::conferir(p.conn, &d.id)?))
    }

    #[derive(Deserialize)]
    struct Requisito {
        #[serde(default)]
        id: String,
    }
}
