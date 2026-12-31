//! Núcleo do Rustinho: regras da loja e banco de dados, sem interface.
//!
//! A interface (Qt/QML) conversa com o núcleo só pelo [`Servico`], mandando
//! comandos com dados em JSON. Assim tudo aqui pode ser testado sem abrir
//! nenhuma janela (`cargo test`).

#[cfg(test)]
#[path = "../tests/apoio/chave.rs"]
pub(crate) mod apoio_chave;
#[cfg(test)]
pub(crate) mod teste_rede;
#[cfg(test)]
mod testes_0915;
#[cfg(test)]
mod testes_abertura;
#[cfg(test)]
mod testes_avisos;
#[cfg(test)]
mod testes_chave;
#[cfg(test)]
mod testes_codigo_fornecedor;
#[cfg(test)]
mod testes_codigo_fornecedor_troca;
#[cfg(test)]
mod testes_conferencia_receber;
#[cfg(test)]
mod testes_consulta;
#[cfg(test)]
mod testes_devolucao_e_contas;
#[cfg(test)]
mod testes_disputa_fornecedor;
#[cfg(test)]
mod testes_estab;
#[cfg(test)]
mod testes_fase6;
#[cfg(test)]
mod testes_juncao;
#[cfg(test)]
mod testes_loja;
#[cfg(test)]
mod testes_loja_antiga;
#[cfg(test)]
mod testes_loja_documentos;
#[cfg(test)]
mod testes_lote_pendencias;
#[cfg(test)]
mod testes_modo_seguro;
#[cfg(test)]
mod testes_nav;
#[cfg(test)]
mod testes_precos;
#[cfg(test)]
mod testes_qt1b_rerevisao;
#[cfg(test)]
mod testes_qt1b_revisao;
#[cfg(test)]
mod testes_r0;
#[cfg(test)]
mod testes_r03;
#[cfg(test)]
mod testes_rvi03;
#[cfg(test)]
mod testes_supervisao;
#[cfg(test)]
mod testes_t024b;
#[cfg(test)]
mod testes_t024c;
#[cfg(test)]
mod testes_textos;
#[cfg(test)]
mod testes_triagem_pendencias;

pub mod cadastros;
pub mod catalogo;
pub mod compras;
pub mod corretor;
pub mod dados;
pub mod integracoes;
pub mod laya;
pub mod operacao;
pub mod recuperacao;
pub mod servico;
pub mod troca;

// Os módulos nos mesmos caminhos de antes das pastas de domínio (dev.3.3,
// passo 3.1): `crate::banco`, `rustinho_nucleo::backup`...
pub use cadastros::{pessoas, usuarios};
pub use catalogo::{atribuicao, busca, estoque, etiquetas, faixas, fiscal, precos, produtos, unidades};
pub use compras::{importar, nfe_xml, reposicao};
pub use dados::{auditoria, banco, computador, config, migracao, operacoes, portatil, protecao, registro, tempo};
pub use integracoes::{
    arquivos, backup, codigo, fiscal_descoberta, fiscal_porta, impressao, nfe_assinatura, nota_fiscal,
};
pub use operacao::{
    caixa, cheques, comissoes, crediario, devolucoes, dre, encomendas, financeiro, oficina, pagar, painel, receber,
    vendas,
};
pub use servico::{api, avisos, consulta, despacho, loja_antiga, menu, requisitos, senhas, supervisao};
pub use troca::{caminhos, juncao, loja, rede_local, sync};

// Da base (crate `rustinho-base`, etapa 1 da modularização), nos mesmos
// caminhos de antes: `crate::erro::Erro`, `rustinho_nucleo::texto`...
pub use rustinho_base::{documento, erro, gtin, numeros, texto};

pub use api::Servico;
pub use banco::caminho_padrao;
pub use erro::{Erro, Resultado};
pub use rustinho_base::VERSAO;
