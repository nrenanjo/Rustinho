//! 010 (T006b, P2): o apoio único aos testes da Beta pela rede: a loja da Beta em arquivo (a gerente Ana, a linha-raiz,
//! a conta dela e a aprovação (a) deste computador, com a troca ligada **sem a senha da rede**), a loja servindo pelo
//! motor, o convite pela tela, o caixa 2 que entra pelo convite e puxa os dados, e as aprovações de mentira.
//!
//! Os testes que mudam de montagem na T006b (o inventário em `evidencias/T006b_inventario.md`) usam estes auxiliares.

pub(crate) use super::testes_p4_api::{caixa_novo, chamar, entrar, ok};
pub(crate) use super::testes_seguranca_caixas::{cliente, motor, tem_cliente, tem_usuarios, temp};
use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::guardado;
use crate::Servico;

/// 010 (T006a, P9): uma loja da Beta num arquivo: a gerente "Ana" (senha "1234"), a linha-raiz, a conta dela e a
/// aprovação (a) deste computador (com a identidade do processo), a troca ligada **sem a senha da rede** (pela
/// linha-raiz, como fica na Beta). Reabre o banco (como ao reabrir o programa).
pub(crate) fn loja_beta_em_arquivo(caminho: &Path, caixa: &str) -> (Banco, String) {
    let b = Banco::abrir(caminho).unwrap();
    let u = crate::faixas::para_testes::configurar(&b, caixa, 0);
    let id = p4::identidade_deste_caixa(caminho).unwrap();
    crate::loja::criar_da_beta(&b.conn, &u, "1234", Some((&id, &b.dispositivo, caixa))).unwrap();
    config::gravar(&b.conn, "loja_nome", "Auto Peças Teste").unwrap();
    salvar_ajustes(&b.conn, true, "", "").unwrap();
    drop(b);
    (Banco::abrir(caminho).unwrap(), u)
}

/// Uma loja da Beta servindo pelo motor: (o caminho, o banco, a Ana, o motor, a porta).
pub(crate) fn loja_beta_servindo(nome: &str) -> (PathBuf, Banco, String, Motor, u16) {
    let c = temp(nome);
    let (b, u) = loja_beta_em_arquivo(&c, "Caixa 1");
    let (m, pt) = motor(&c);
    (c, b, u, m, pt)
}

/// O gerente da loja `c` gera, com a senha, o convite para o código `codigo`; devolve o convite digitado.
pub(crate) fn convite_da_loja(c: &Path, gerente: &str, codigo: &str) -> String {
    let mut s = Servico::abrir_para_teste(c, false).unwrap();
    entrar(&mut s, gerente);
    let conv = ok(&mut s, "p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo", "senha": "1234" }));
    conv["convite"].as_str().unwrap().to_string()
}

/// A aprovação (a) de um computador, assinada pela Ana da loja `b` (sem guardar).
pub(crate) fn aprovacao_de_mentira(
    b: &Banco,
    ana: &str,
    chave: [u8; 32],
    dispositivo: &str,
    nome: &str,
) -> crate::troca::protocolo4::registro_plano::Aprovacao {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
    let ac = acao::abrir(&b.conn, "1234", Quem::SoDoUsuario(ana)).unwrap();
    Aprovacao::Loja(AprovacaoLoja::assinar(
        &ac.par_loja().unwrap(),
        &ac.par_conta().unwrap(),
        ac.conta,
        &ac.raiz.loja_id,
        &Computador { chave, chave_troca: chave, dispositivo, nome },
        &crate::tempo::agora(),
    ))
}

/// A Ana aprova (aprovação (a)) um computador de mentira, como se ele tivesse entrado.
pub(crate) fn aprovar_de_mentira(b: &Banco, ana: &str, chave: [u8; 32], dispositivo: &str, nome: &str) {
    let a = aprovacao_de_mentira(b, ana, chave, dispositivo, nome);
    assert!(guardado::guardar_aprovacao(&b.conn, &a).unwrap());
}

/// O caixa 2 entra na loja `ca` (servindo na porta `pt_a`) pelo convite da Beta, puxa os dados (fica com os usuários)
/// e passa a servir também. Devolve (o caminho, o serviço, o motor, a porta).
pub(crate) fn caixa_2_da_loja(ca: &Path, ua: &str, pt_a: u16, nome: &str) -> (PathBuf, Servico, Motor, u16) {
    let cb = temp(nome);
    let mut sb = caixa_novo(&cb);
    let codigo = ok(&mut sb, "p4_identidade", json!({}))["codigoPedido"].as_str().unwrap().to_string();
    let texto = convite_da_loja(ca, ua, &codigo);
    let r = ok(&mut sb, "p4_juntar_com_convite", json!({ "convite": texto, "enderecos": format!("127.0.0.1:{pt_a}") }));
    assert_eq!(r["p4"]["aprovado"], true, "{r}");
    puxar(&cb, &format!("127.0.0.1:{pt_a}"), 0).expect("a primeira troca do caixa 2");
    let (mb, pt_b) = motor(&cb);
    (cb, sb, mb, pt_b)
}
