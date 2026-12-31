//! Dados: banco, migrações, esquema das tabelas, auditoria, configuração, relógio e identidade do computador.

pub mod auditoria;
pub(crate) mod baixas;
pub mod banco;
pub mod computador;
pub mod config;
pub mod esquema;
pub mod estrutura;
pub mod excecao;
pub(crate) mod gatilhos;
pub mod migracao;
pub(crate) mod operacao_inteira;
pub mod operacoes;
pub mod portatil;
pub mod protecao;
pub mod registro;
pub mod resumo;
pub mod tempo;
pub(crate) mod vales;
pub(crate) mod vez;
