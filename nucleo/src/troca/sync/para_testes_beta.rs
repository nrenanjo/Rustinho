//! 010 (T006b, P3): a montagem da Beta **sem rede** para os testes que trocam dados pela rede e não testam a entrada
//! (os de integração em `tests/`, que só enxergam o que a biblioteca exporta, e os de dentro, pelo `apoio_beta`). Só
//! existe nos testes e com a âncora de teste (`ancoras-de-teste`); nunca no programa.
//!
//! Faz o que a criação da loja e a entrada pelo convite gravam, sem o convite e sem a rede: a linha-raiz e a conta do
//! gerente numa loja; a aprovação (a) da identidade do outro computador, assinada pela loja e pela conta do gerente; e,
//! no outro computador, o registro da entrada (a linha-raiz, as contas e as aprovações) e a troca ligada.

use std::path::Path;

use crate::banco::Banco;
use crate::config;
use crate::erro::{Erro, Resultado};
use crate::troca::protocolo4::acao::{self, Quem};
use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
use crate::troca::protocolo4::{guardado, hex, ingresso};

/// A loja do banco `a` (no arquivo `caminho_a`) vira uma loja da Beta, se ainda não é: a linha-raiz, a conta do gerente
/// `gerente` (com a `senha` dele) e a aprovação deste computador, com a identidade dele.
pub fn virar_loja_da_beta(a: &Banco, caminho_a: &Path, gerente: &str, senha: &str) -> Resultado<()> {
    if guardado::raiz(&a.conn)?.is_some() {
        return Ok(());
    }
    let id = super::identidade_deste_caixa(caminho_a)?;
    let nome = config::nome_caixa(&a.conn)?;
    crate::loja::criar_da_beta(&a.conn, gerente, senha, Some((&id, &a.dispositivo, &nome)))?;
    // 010 (T018): a linha do gerente fica como a criação pela tela a deixa (o marcador; T017, DA7), pelo passo único;
    // sem isso, este computador guardaria o resumo e os outros o marcador (a comparação entre caixas acusaria).
    let raiz = guardado::raiz(&a.conn)?.ok_or_else(|| Erro::Interno("a loja da Beta não foi criada".into()))?;
    let estado = guardado::contas(&a.conn, &raiz)?;
    guardado::refazer_usuarios(&a.conn, &estado)?;
    Ok(())
}

/// 010 (T019): a loja que os testes montam para os roteiros de tela (o programa a abre): o cadeado da senha da conta
/// do `usuario` que a `senha` abre é fechado de novo, com a mesma `senha`, pelos parâmetros do programa (um evento `cadeados` novo).
/// Sem isso, a derivação leve dos testes deixa o cadeado sem abrir no programa, e o aperto e o login recusam a senha
/// certa. **Depois disto, os testes já não abrem esse cadeado:** chamar no fim da montagem.
pub fn cadeado_para_o_programa(conn: &rusqlite::Connection, usuario: &str, senha: &str) -> Resultado<()> {
    let ac = acao::abrir(conn, senha, Quem::SoDoUsuario(usuario))?;
    let tx = conn.unchecked_transaction()?;
    acao::trocar_senha_para_o_programa(&tx, &ac, senha)?;
    tx.commit()?;
    Ok(())
}

/// O computador do banco em `caminho_b` passa a ser da loja da Beta do banco `a`, sem rede: o gerente `gerente` (com a
/// `senha` dele) aprova a identidade dele, e ele recebe o registro da entrada, o `nome` e a troca ligada. Os dados
/// chegam depois pela troca, como sempre.
pub fn aprovar_na_beta(a: &Banco, gerente: &str, senha: &str, caminho_b: &Path, nome: &str) -> Resultado<()> {
    let lr = guardado::raiz(&a.conn)?.ok_or_else(|| Erro::validacao("A loja ainda não é da Beta."))?;
    let mut b = Banco::abrir(caminho_b)?;
    let id = super::identidade_deste_caixa(caminho_b)?;
    let chave = id.identidade.publica();
    let ac = acao::abrir(&a.conn, senha, Quem::SoDoUsuario(gerente))?;
    let computador =
        Computador { chave, chave_troca: id.identidade.publica_troca(), dispositivo: &b.dispositivo, nome };
    let ap = Aprovacao::Loja(AprovacaoLoja::assinar(
        &ac.par_loja()?,
        &ac.par_conta()?,
        ac.conta,
        &lr.loja_id,
        &computador,
        &crate::tempo::agora(),
    ));
    guardado::guardar_aprovacao(&a.conn, &ap)?;
    let r = ingresso::registro_da_entrada(&a.conn, &lr)?;
    let tx = b.conn.transaction()?;
    ingresso::aplicar_entrada(&tx, &r)?;
    config::gravar(&tx, "p4_chave_publica", &hex(&chave))?;
    config::gravar(&tx, "caixa_nome", nome)?;
    super::salvar_ajustes(&tx, true, "")?;
    tx.commit()?;
    Ok(())
}
