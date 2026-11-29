//! 010 (T006b, P2): o apoio único aos testes da Beta pela rede: a loja da Beta em arquivo (a gerente Ana, a linha-raiz,
//! a conta dela e a aprovação (a) deste computador, com a troca ligada **sem a senha da rede**), a loja servindo pelo
//! motor, o convite pela tela, o caixa 2 que entra pelo convite e puxa os dados, e as aprovações de mentira.
//!
//! Os testes que mudam de montagem na T006b (o inventário em `evidencias/T006b_inventario.md`) usam estes auxiliares.

use super::*;
use crate::banco::Banco;
use crate::troca::protocolo4::guardado;
use crate::Servico;

pub(crate) fn temp(nome: &str) -> PathBuf {
    let p = pasta_desta_execucao().join(format!("{nome}-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&p).unwrap();
    p.join("rustinho.db")
}

/// C2R5-7 (R5 da 2C): as pastas destes testes ficam numa pasta desta execução
/// (`rustinho-seg-execucoes/<processo>`); a primeira chamada apaga as das execuções que já
/// terminaram, para o `/tmp` não encher de rodada em rodada. Fora do Linux não apaga nada.
fn pasta_desta_execucao() -> PathBuf {
    static PASTA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PASTA
        .get_or_init(|| {
            let base = std::env::temp_dir().join("rustinho-seg-execucoes");
            let eu = std::process::id();
            apagar_execucoes_terminadas(&base, eu);
            let p = base.join(eu.to_string());
            std::fs::create_dir_all(&p).unwrap();
            p
        })
        .clone()
}

/// C2R5-7: apaga em `base` as pastas de execuções (o nome é o número do processo) que já
/// terminaram; a desta (`eu`) e as de execuções vivas ficam. Fora do Linux não apaga nada.
fn apagar_execucoes_terminadas(base: &Path, eu: u32) {
    let Ok(lista) = std::fs::read_dir(base) else { return };
    for e in lista.flatten() {
        let Some(outro) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        let vivo = !cfg!(target_os = "linux") || Path::new(&format!("/proc/{outro}")).exists();
        if outro != eu && !vivo {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// C2R5-7: a pasta de uma execução que terminou sai; a desta e a de outra viva ficam.
#[test]
#[cfg(target_os = "linux")]
fn c2r5_7_pastas_de_execucoes_terminadas_saem() {
    let base = std::env::temp_dir().join(format!("rustinho-c2r5-7-{}", crate::tempo::novo_id()));
    let eu = std::process::id();
    let terminada = u32::MAX - 7; // número de processo que não existe
    for n in [eu, 1, terminada] {
        std::fs::create_dir_all(base.join(n.to_string()).join("dentro")).unwrap();
    }
    std::fs::create_dir_all(base.join("outra-coisa")).unwrap();
    apagar_execucoes_terminadas(&base, eu);
    assert!(base.join(eu.to_string()).exists(), "a desta execução fica");
    assert!(base.join("1").exists(), "a de um processo vivo fica");
    assert!(!base.join(terminada.to_string()).exists(), "a de uma execução terminada sai");
    assert!(base.join("outra-coisa").exists(), "o que não é de execução fica");
    std::fs::remove_dir_all(&base).unwrap();
}

/// Um motor com portas escolhidas pelo sistema (C8) e a porta TCP dele.
pub(crate) fn motor(caminho: &Path) -> (Motor, u16) {
    let m = Motor::iniciar(caminho.to_path_buf(), 0, 0);
    let (tcp, _) = m.portas(Duration::from_secs(10)).expect("as portas do motor abriram");
    (m, tcp)
}

/// Cadastra um cliente (dado pessoal, LGPD) na loja.
pub(crate) fn cliente(b: &Banco, usuario: &str, nome: &str) -> String {
    let mut f = crate::pessoas::ficha_nova(&b.conn, "cliente").unwrap();
    f.nome = nome.into();
    f.cliente = true;
    crate::pessoas::salvar(&b.conn, &b.dispositivo, usuario, &f).unwrap()
}

pub(crate) fn tem_usuarios(b: &Banco) -> i64 {
    b.conn.query_row("SELECT COUNT(*) FROM usuario", [], |l| l.get(0)).unwrap()
}

pub(crate) fn tem_cliente(b: &Banco, nome: &str) -> bool {
    b.conn.query_row("SELECT COUNT(*) FROM pessoa WHERE nome = ?1", [nome], |l| l.get::<_, i64>(0)).unwrap() > 0
}

/// Chama um comando como a tela chama (com a chave da operação quando o comando exige).
pub(crate) fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let mut dados = dados;
    if crate::api::NAO_REPETIR.contains(&comando) {
        dados["chaveOperacao"] = json!(crate::tempo::novo_id());
    }
    serde_json::from_str(&s.chamar(comando, &dados.to_string())).expect("a resposta é JSON")
}

pub(crate) fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let r = chamar(s, comando, dados.clone());
    assert_eq!(r["ok"], true, "{comando} {dados}: {r}");
    r["dados"].clone()
}

/// Entra com o usuário `id` (senha de teste dos apoios: "1234").
pub(crate) fn entrar(s: &mut Servico, id: &str) {
    ok(s, "entrar", json!({ "id": id, "senha": "1234" }));
}

/// O caixa novo, sem usuários e com a troca desligada (como sai da instalação).
pub(crate) fn caixa_novo(caminho: &Path) -> Servico {
    let b = Banco::abrir(caminho).unwrap();
    config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
    drop(b);
    Servico::abrir_para_teste(caminho, false).unwrap()
}

/// 010 (T006a, P9): uma loja da Beta num arquivo: a gerente "Ana" (senha "1234"), a linha-raiz, a conta dela e a
/// aprovação (a) deste computador (com a identidade do processo), a troca ligada **sem a senha da rede** (pela
/// linha-raiz, como fica na Beta). Reabre o banco (como ao reabrir o programa).
pub(crate) fn loja_beta_em_arquivo(caminho: &Path, caixa: &str) -> (Banco, String) {
    let b = Banco::abrir(caminho).unwrap();
    let u = crate::faixas::para_testes::configurar(&b, caixa, 0);
    let id = p4::identidade_deste_caixa(caminho).unwrap();
    crate::loja::criar_da_beta(&b.conn, &u, "1234", Some((&id, &b.dispositivo, caixa))).unwrap();
    config::gravar(&b.conn, "loja_nome", "Auto Peças Teste").unwrap();
    salvar_ajustes(&b.conn, true, "").unwrap();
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

/// A aprovação (a) de um computador, assinada pela Ana da loja `b` (senha "1234"; sem guardar).
pub(crate) fn aprovacao_de_mentira(
    b: &Banco,
    ana: &str,
    chave: [u8; 32],
    dispositivo: &str,
    nome: &str,
) -> crate::troca::protocolo4::registro_plano::Aprovacao {
    aprovacao_com_senha(b, ana, "1234", chave, dispositivo, nome)
}

/// A aprovação (a) de um computador, assinada pelo gerente `ana` (com a `senha` dele) da loja `b` (sem guardar).
pub(crate) fn aprovacao_com_senha(
    b: &Banco,
    ana: &str,
    senha: &str,
    chave: [u8; 32],
    dispositivo: &str,
    nome: &str,
) -> crate::troca::protocolo4::registro_plano::Aprovacao {
    use crate::troca::protocolo4::acao::{self, Quem};
    use crate::troca::protocolo4::registro_plano::{Aprovacao, AprovacaoLoja, Computador};
    let ac = acao::abrir(&b.conn, senha, Quem::SoDoUsuario(ana)).unwrap();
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

/// 010 (T006b, P3): a entrada pelo convite da Beta gravada **sem rede**, para os testes da junção em memória. Uma loja
/// da Beta de mentira (a gerente "Ana", senha "1234") aprova este computador (com uma chave de mentira) e o banco `b`
/// recebe o que o `gravar_entrada_da_beta` grava no caixa novo: o registro da entrada (a linha-raiz, as contas e as
/// aprovações), a loja escolhida, o nome do caixa e a troca ligada com os `enderecos`. Devolve a loja de onde veio e a
/// Ana (para fazer chegar dados dela, como a troca faria).
pub(crate) fn entrada_beta_sem_rede(b: &mut Banco, caixa: &str, enderecos: &str) -> (Banco, String) {
    use crate::troca::protocolo4::ingresso;
    let loja = Banco::em_memoria().unwrap();
    let (ana, _) = crate::faixas::para_testes::configurar_da_beta(&loja, "Caixa da loja", "1234");
    let disp = config::ler(&b.conn, "dispositivo_id").unwrap().unwrap_or_default();
    aprovar_de_mentira(&loja, &ana, [42; 32], &disp, caixa);
    let lr = guardado::raiz(&loja.conn).unwrap().unwrap();
    let r = ingresso::registro_da_entrada(&loja.conn, &lr).unwrap();
    let tx = b.conn.transaction().unwrap();
    ingresso::aplicar_entrada(&tx, &r).unwrap();
    crate::loja::fixar_entrada_aprovada(&tx, &lr.loja_id).unwrap();
    config::gravar(&tx, "caixa_nome", caixa).unwrap();
    salvar_ajustes(&tx, true, enderecos).unwrap();
    tx.commit().unwrap();
    (loja, ana)
}

/// 010 (T006b, P3): o computador do banco `cb` (novo, sem usuários) passa a ser da loja da Beta `a` **sem rede** (a Ana,
/// senha "1234"): a montagem de `para_testes_beta::aprovar_na_beta`, a mesma dos testes de integração. Para os testes de
/// rede que não testam a entrada (os caminhos, a supervisão, as faixas).
pub(crate) fn aprovar_sem_rede(a: &Banco, ana: &str, cb: &Path, nome: &str) -> Banco {
    super::para_testes_beta::aprovar_na_beta(a, ana, "1234", cb, nome).unwrap();
    let b = Banco::abrir(cb).unwrap();
    config::gravar(&b.conn, "codigos_espera_teste", "0").unwrap();
    b
}
