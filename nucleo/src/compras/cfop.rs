//! Os códigos de operação (CFOP) que o banco e a compra precisam ler igual. Não depende de nenhum outro módulo: o
//! `dados::estrutura` ensina a regra ao SQLite (`rustinho_conserto`).

/// Remessa e retorno de conserto: a peça passa pela loja, mas não é comprada nem entra no estoque.
pub(crate) fn conserto(cfop: &str) -> bool {
    matches!(cfop.trim(), "5915" | "6915" | "5916" | "6916")
}
