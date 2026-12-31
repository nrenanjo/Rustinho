//! 017 (T007): o código de recuperação que se troca e que deixa entrar, como as telas chamam. A saída de um gerente está em
//! `testes_saida.rs`, e a cópia de segurança que o código da época abre, em `integracoes/backup.rs`.

use std::collections::BTreeSet;

use super::testes_saida::{
    chega_a_saida, com_a_bia, conta_de, contar, e, entrar, erro, estado, falhas, gravados, loja, montar, ok, operador,
    promover, ANA, BIA, CAIXA,
};
use super::*;
use crate::troca::protocolo4::acao::{self, Quem};
use crate::troca::protocolo4::formato::Resumo;
use crate::troca::protocolo4::guardado;

const NOVA: &str = "porteira-azul-31";

const PRIMEIRO: &str =
    "Este é o seu código de recuperação. Se um dia você esquecer a senha, ele deixa você entrar e criar \
     outra. Anote e guarde num lugar seguro:";
const NAO_ANOTADO: &str = "O último código não foi anotado, e todos os anteriores deixaram de valer. Anote este:";
const NO_LUGAR: &str =
    "Todos os seus códigos anteriores deixaram de valer, porque outra mudança desta conta chegou junto. Anote este:";
const NAO_VALEU: &str =
    "Seu código não valeu, porque outra mudança desta conta chegou junto. Entre de novo para receber outro.";
const VALE_O_OUTRO: &str =
    "O seu código criado neste computador e todos os de antes dele deixaram de valer. Vale o que \
     você recebeu em outro computador. Se você não o guardou, gere um código novo em Minha senha.";
const PEDIDO_TIRA_TODOS: &str = "Todos os seus códigos anteriores deixaram de valer. Anote este:";
const SENHA_NOVA_VALE: &str =
    "Pronto. Sua senha nova já vale, e todos os seus códigos anteriores deixaram de valer. Anote o seu código novo:";
const NAO_CONFEREM: &str = "Esse nome e esse código não conferem. Confira as letras e tente de novo.";

/// Entra por uma tela que sabe mostrar o código e confirmar o "Anotei".
#[track_caller]
fn entrar_vendo(s: &mut Servico, id: &str, senha: &str) -> Value {
    ok(s, "entrar", json!({ "id": id, "senha": senha, "mostraCodigo": true }))
}

/// (o código, a frase) que o `ver` entrega agora.
#[track_caller]
fn ver(s: &mut Servico) -> Option<(String, String)> {
    let r = ok(s, "codigo_de_recuperacao_ver", json!({}));
    r["codigo"].as_str().map(|c| (c.to_string(), r["texto"].as_str().unwrap().to_string()))
}

#[track_caller]
fn so_o_codigo(s: &mut Servico) -> String {
    ver(s).expect("há um código para mostrar").0
}

#[test]
fn ser04_perda_da_gerencia_invalida_a_confirmacao_do_painel_aberto() {
    let (mut s, _, bia) = com_a_bia();
    let conta = conta_de(&s, &bia);
    entrar_vendo(&mut s, &bia, BIA);
    assert!(ver(&mut s).is_some());
    let chave = format!("{}{}", codigo_da_conta::CHAVE_CODIGO_MOSTRADO, crate::troca::protocolo4::hex(&conta));
    let pendente = config::ler(&s.banco.conn, &chave).unwrap().unwrap();
    chega_a_saida(&s, &bia, BIA, Some(BIA));
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["gerente"], false);
    anotei(&mut s);
    assert_eq!(config::ler(&s.banco.conn, &chave).unwrap(), Some(pendente));
    assert!(s.conta_do_codigo.is_none());
}

fn anotei(s: &mut Servico) {
    assert_eq!(ok(s, "codigo_de_recuperacao_anotado", json!({})), Value::Null);
}

#[track_caller]
fn gerar(s: &mut Servico, senha: &str) -> String {
    assert_eq!(ok(s, "codigo_de_recuperacao_gerar", json!({ "senha": senha })), json!({ "codigoPendente": true }));
    so_o_codigo(s)
}

fn com_o_codigo(nome: &str, codigo: &str) -> Value {
    json!({ "nome": nome, "codigo": codigo, "senhaNova": NOVA, "senhaNova2": NOVA })
}

/// O nome e o código abrem uma conta neste banco?
fn abre(b: &Banco, nome: &str, codigo: &str) -> bool {
    codigo_da_conta::abrir(&b.conn, nome, codigo).unwrap().is_some()
}

fn restam(s: &Servico, conta: &Resumo) -> usize {
    estado(s).mudancas_restantes(conta).unwrap()
}

/// O banco num arquivo de uma pasta só do teste.
struct Pasta(std::path::PathBuf);

impl Pasta {
    fn nova() -> Pasta {
        Pasta(std::env::temp_dir().join(format!("rustinho-codigo-{}", crate::tempo::novo_id())))
    }

    fn banco(&self, nome: &str) -> std::path::PathBuf {
        let pasta = self.0.join(nome);
        std::fs::create_dir_all(&pasta).unwrap();
        pasta.join("rustinho.db")
    }

    /// Outro computador da mesma loja: tudo o que `s` tem agora.
    fn outro_computador(&self, s: &Servico, nome: &str) -> Servico {
        let caminho = self.banco(nome);
        s.banco.conn.execute("VACUUM INTO ?1", [caminho.to_str().unwrap()]).unwrap();
        Servico::abrir_para_teste(&caminho, false).unwrap()
    }
}

impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// As mudanças das contas de `de` chegam a `a` (o que a troca de dados faz com o registro delas).
fn chegam(de: &Banco, a: &Banco) {
    let raiz = guardado::raiz(&a.conn).unwrap().unwrap();
    let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&de.conn).unwrap();
    guardado::aplicar(&a.conn, &raiz, &criacoes, &eventos, &[], &[]).unwrap();
}

/// Uma mudança qualquer da conta que `senha` abre (gasta uma das mudanças dela).
fn trocar_a_senha(b: &Banco, id: &str, senha: &str, nova: &str) {
    let aberta = acao::abrir(&b.conn, senha, Quem::SoDoUsuario(id)).unwrap();
    acao::trocar_senha(&b.conn, &aberta, nova).unwrap();
}

/// K1 (M-25): só a própria pessoa recebe o código dela, no primeiro login numa tela que sabe mostrá-lo; uma vez só. A tela
/// que não sabe não gasta nada.
#[test]
fn gerente_novo_recebe_codigo_no_primeiro_login_proprio() {
    let (mut s, _, bia) = com_a_bia();
    assert_eq!(ver(&mut s).unwrap().1, PRIMEIRO, "o da Ana, que nasceu com a loja");
    assert_eq!(ver(&mut s), None, "a Ana não vê o código da Bia");
    let conta = conta_de(&s, &bia);
    assert!(codigo_da_conta::precisa_de_codigo(&estado(&s), &conta));
    let antes = restam(&s, &conta);
    assert_eq!(entrar(&mut s, &bia, BIA)["codigoPendente"], false);
    assert_eq!((ver(&mut s), restam(&s, &conta)), (None, antes), "a tela de antes não cria nenhum");
    let r = entrar_vendo(&mut s, &bia, BIA);
    assert_eq!(r["codigoPendente"], true, "{r}");
    let (codigo, texto) = ver(&mut s).unwrap();
    assert_eq!(texto, PRIMEIRO);
    assert!(!r.to_string().contains(&codigo), "o código só sai pelo ver");
    assert_eq!(ver(&mut s), None, "uma vez só");
    assert_eq!(ok(&mut s, "estado", json!({}))["codigoPendente"], false);
    assert!(abre(&s.banco, "Bia", &codigo));
    assert!(!codigo_da_conta::precisa_de_codigo(&estado(&s), &conta));
    assert_eq!(restam(&s, &conta), antes - 1, "gasta uma mudança");
    anotei(&mut s);
    assert_eq!(entrar_vendo(&mut s, &bia, BIA)["codigoPendente"], false);
    assert_eq!((ver(&mut s), restam(&s, &conta)), (None, antes - 1), "anotado: a entrada não troca mais nada");
    assert!(abre(&s.banco, "Bia", &codigo));
}

/// O mesmo pelo caminho em que a senha é conferida fora da linha da tela. Uma mudança da conta que chega no meio não impede
/// a entrada: o código fica para a próxima.
#[test]
fn o_primeiro_codigo_pelo_login_demorado() {
    let pasta = Pasta::nova();
    let (mut s, _) = montar(Servico::abrir_para_teste(&pasta.banco("a"), false).unwrap());
    let bia = operador(&mut s, "Bia");
    promover(&mut s, &bia, "Bia", BIA);
    let conta = conta_de(&s, &bia);
    let caio = operador(&mut s, "Caio");
    let demorado = |s: &mut Servico, no_meio: &dyn Fn(&Servico)| -> Value {
        let d = json!({ "id": bia, "senha": BIA, "mostraCodigo": true }).to_string();
        let conferido = s.preparar_aperto("entrar", &d).unwrap().conferir().unwrap();
        no_meio(s);
        let r: Value = serde_json::from_str(&s.concluir_aperto(conferido)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        r["dados"].clone()
    };
    // A Bia torna o Caio gerente por outro computador, enquanto a senha dela é conferida aqui.
    let r = demorado(&mut s, &|s| {
        let da_bia = acao::abrir(&s.banco.conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
        acao::criar_conta(&s.banco.conn, &da_bia, &caio, "martelo-9090").unwrap();
    });
    assert_eq!((&r["usuario"]["nome"], &r["codigoPendente"]), (&json!("Bia"), &json!(false)));
    assert!(codigo_da_conta::precisa_de_codigo(&estado(&s), &conta), "nada foi gravado");
    let r = demorado(&mut s, &|_| ());
    assert_eq!(r["codigoPendente"], true);
    let codigo = so_o_codigo(&mut s);
    assert!(abre(&s.banco, "Bia", &codigo));
}

/// K2 (decisão de 22/12/2026): "Ver o código" cria sempre um novo, e o anterior deixa de valer: aqui na hora e em cada
/// computador quando a mudança chega. Nunca valem dois. A senha continua a mesma.
#[test]
fn codigo_novo_tira_o_antigo_em_todos_os_computadores() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    let velho = so_o_codigo(&mut s);
    let outros = [pasta.outro_computador(&s, "b"), pasta.outro_computador(&s, "c")];
    let conta = conta_de(&s, &ana);
    let antes = (restam(&s, &conta), gravados(&s)[3]);
    let d = json!({ "senha": ANA, "chaveOperacao": "codigo-novo-1" });
    ok(&mut s, "codigo_de_recuperacao_gerar", d.clone());
    let (novo, texto) = ver(&mut s).unwrap();
    assert_eq!((ver(&mut s), texto.as_str()), (None, ""), "uma vez só");
    assert_eq!((abre(&s.banco, "Ana", &velho), abre(&s.banco, "Ana", &novo)), (false, true));
    assert_eq!((restam(&s, &conta), gravados(&s)[3]), (antes.0 - 1, antes.1 + 1), "uma mudança e um registro");
    for o in &outros {
        assert_eq!((abre(&o.banco, "Ana", &velho), abre(&o.banco, "Ana", &novo)), (true, false), "ainda não chegou");
        chegam(&s.banco, &o.banco);
        assert_eq!((abre(&o.banco, "Ana", &velho), abre(&o.banco, "Ana", &novo)), (false, true), "chegou");
        assert!(acao::abrir(&o.banco.conn, ANA, Quem::SoDoUsuario(&ana)).is_ok(), "a senha não mudou");
    }
    // O mesmo pedido de novo (o clique repetido) não gera outro.
    erro(&mut s, "codigo_de_recuperacao_gerar", d);
    assert_eq!((ver(&mut s), restam(&s, &conta)), (None, antes.0 - 1));
    assert!(abre(&s.banco, "Ana", &novo));
}

/// K4: o código é de cada um. A senha de outro gerente não gera, e quem não é gerente recebe a explicação.
#[test]
fn so_o_titular_gera_o_codigo() {
    let (mut s, ana, bia) = com_a_bia();
    let da_ana = so_o_codigo(&mut s);
    entrar(&mut s, &bia, BIA);
    let antes = gravados(&s);
    let r = erro(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
    assert_eq!((r.0.as_str(), falhas(&s, "gerente")), ("senha", 1));
    let caio = operador(&mut s, "Caio");
    entrar(&mut s, &caio, CAIXA);
    let gravou = gravados(&s);
    let r = erro(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
    assert_eq!(r.1, TEXTO_SO_PARA_GERENTES);
    assert_eq!((gravados(&s), gravou[1]), (gravou, antes[1]), "nada foi gravado");
    // Por dentro também: a ação aberta para agir por outro (o aperto) não gera.
    let de_outro = acao::abrir(&s.banco.conn, ANA, Quem::DaTela(&ana)).unwrap();
    let r = codigo_da_conta::preparar(&s.banco.conn, &de_outro, None).err().map(|e| e.to_string());
    assert_eq!(r.as_deref(), Some(acao::TEXTO_SO_O_TITULAR_TEM_CODIGO));
    assert!(abre(&s.banco, "Ana", &da_ana));
}

/// N-17: o código que não chegou a ser anotado (o programa caiu com ele na tela) dá lugar a outro na próxima entrada, com
/// o aviso. Vale para o primeiro da loja, o do primeiro login, o que a pessoa pediu e o de quem entrou com o código.
#[test]
fn queda_antes_do_anotei_gera_outro_codigo_e_avisa() {
    let mut s = Servico::em_memoria().unwrap();
    let d = json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": ANA, "senha2": ANA,
                    "mostraCodigo": true });
    let ana = ok(&mut s, "configurar_inicio", d)["usuario"]["id"].as_str().unwrap().to_string();
    let mut atual = so_o_codigo(&mut s);
    for pedido in [false, true, false] {
        if pedido {
            atual = gerar(&mut s, ANA);
        }
        assert_eq!(entrar_vendo(&mut s, &ana, ANA)["codigoPendente"], true);
        // O "Anotei" de uma tela que ainda não recebeu o código não vale.
        anotei(&mut s);
        assert_eq!(entrar_vendo(&mut s, &ana, ANA)["codigoPendente"], true);
        let (outro, texto) = ver(&mut s).unwrap();
        assert_eq!(texto, NAO_ANOTADO);
        assert_eq!((abre(&s.banco, "Ana", &atual), abre(&s.banco, "Ana", &outro)), (false, true));
        atual = outro;
    }
    let r = ok(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &atual));
    assert_eq!(r["codigoPendente"], true);
    let usado = so_o_codigo(&mut s);
    assert_eq!(entrar_vendo(&mut s, &ana, NOVA)["codigoPendente"], true);
    let (codigo, texto) = ver(&mut s).unwrap();
    assert_eq!((texto.as_str(), abre(&s.banco, "Ana", &usado)), (NAO_ANOTADO, false));
    anotei(&mut s);
    assert_eq!(entrar_vendo(&mut s, &ana, NOVA)["codigoPendente"], false);
    assert!(abre(&s.banco, "Ana", &codigo));
}

/// Sem o aviso de que a tela confirma o "Anotei", o código da criação fica como sempre foi: a entrada seguinte não troca.
#[test]
fn o_codigo_da_criacao_sem_a_tela_nova_nao_e_trocado() {
    let (mut s, ana) = loja();
    let codigo = so_o_codigo(&mut s);
    assert_eq!(entrar_vendo(&mut s, &ana, ANA)["codigoPendente"], false);
    assert!(abre(&s.banco, "Ana", &codigo));
}

/// K3 (M-13): com o nome e o código, a pessoa entra, cria uma senha e recebe outro código. O usado e a senha esquecida
/// deixam de valer; o registro diz o que houve, sem o código.
#[test]
fn entrar_com_codigo_cria_senha_nova_e_mostra_codigo_novo() {
    let (mut s, ana) = loja();
    let velho = so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    for _ in 0..3 {
        erro(&mut s, "entrar", json!({ "id": ana, "senha": "nao-lembro-1" }));
    }
    let mut d = com_o_codigo("Ana", &velho);
    d["senhaNova2"] = json!("outra-coisa-1");
    assert_eq!(erro(&mut s, "entrar_com_codigo", d), e("senhaNova2", "As duas senhas não são iguais."));
    let curta = json!({ "nome": "Ana", "codigo": velho, "senhaNova": "123", "senhaNova2": "123" });
    assert_eq!(erro(&mut s, "entrar_com_codigo", curta).0, "senhaNova");
    acao::derivacoes::tirar();
    // Como a pessoa digita: minúsculas, espaços, o "o" no lugar do zero.
    let digitado = format!(" {} ", velho.to_lowercase().replace('-', " ").replace('0', "o"));
    let r = ok(&mut s, "entrar_com_codigo", com_o_codigo("  ana ", &digitado));
    assert!(acao::derivacoes::tirar().iter().all(|em_transacao| !em_transacao), "N-14");
    assert_eq!(
        (&r["entrou"], &r["usuario"]["id"], &r["usuario"]["gerente"]),
        (&json!(true), &json!(ana), &json!(true))
    );
    let (novo, texto) = ver(&mut s).unwrap();
    assert_eq!((texto.as_str(), ver(&mut s)), (SENHA_NOVA_VALE, None));
    assert!(![&velho, &novo].iter().any(|c| r.to_string().contains(c.as_str())), "a resposta não leva código");
    assert_eq!((abre(&s.banco, "Ana", &velho), abre(&s.banco, "Ana", &novo)), (false, true));
    assert_eq!(falhas(&s, &ana), 0, "as senhas erradas de antes não prendem mais");
    let detalhes: String = s
        .banco
        .conn
        .query_row("SELECT detalhes FROM auditoria WHERE acao = 'usuario.alterar' ORDER BY rowid DESC", [], |l| {
            l.get(0)
        })
        .unwrap();
    assert!(
        detalhes.contains("Senha trocada com o código de recuperação") && detalhes.contains(CODIGO_NOVO),
        "{detalhes}"
    );
    anotei(&mut s);
    ok(&mut s, "sair", json!({}));
    assert_eq!(erro(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &velho)), e("codigo", NAO_CONFEREM));
    assert_eq!(erro(&mut s, "entrar", json!({ "id": ana, "senha": ANA })).0, "senha", "a senha esquecida saiu");
    entrar(&mut s, &ana, NOVA);
}

/// A senha nova já está gravada: se a entrada não terminar, a resposta diz isso e manda entrar com ela. Nunca um erro.
#[test]
fn a_senha_nova_gravada_nunca_vira_erro() {
    let (mut s, ana) = loja();
    let codigo = so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    FALHAR_O_ESTADO_DA_CRIACAO.with(|f| f.set(true));
    let r = ok(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &codigo));
    assert_eq!(
        r,
        json!({ "entrou": false, "usuarioId": ana, "texto": "Pronto. Sua senha nova já vale. Entre com ela para continuar." })
    );
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null);
    assert_eq!(entrar_vendo(&mut s, &ana, NOVA)["codigoPendente"], true, "e o código que ela não viu dá lugar a outro");
}

/// K9 e v2.2, A2: quem não pode entrar pelo código recebe sempre a mesma resposta, com o mesmo trabalho (uma derivação,
/// fora de transação): o nome que não existe, o código errado, o que não parece um código, o de outra pessoa, o operador,
/// o gerente sem código, quem saiu da loja e quem está inativo.
#[test]
fn entrar_com_codigo_recusa_com_a_mesma_resposta() {
    let (mut s, _, bia) = com_a_bia();
    let da_ana = so_o_codigo(&mut s);
    let caio = operador(&mut s, "Caio");
    operador(&mut s, "Edu");
    let davi = operador(&mut s, "Davi");
    promover(&mut s, &davi, "Davi", "martelo-9090");
    let fabi = operador(&mut s, "Fabi");
    promover(&mut s, &fabi, "Fabi", "martelo-8080");
    entrar_vendo(&mut s, &fabi, "martelo-8080");
    let da_fabi = so_o_codigo(&mut s);
    assert!(abre(&s.banco, "Fabi", &da_fabi));
    entrar_vendo(&mut s, &bia, BIA);
    let da_bia = so_o_codigo(&mut s);
    assert!(abre(&s.banco, "Bia", &da_bia));
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    s.banco.conn.execute("UPDATE usuario SET ativo = 0 WHERE id IN (?1, ?2)", [&caio, &fabi]).unwrap();
    let errado = "ABCDE-FGHJK-MNPQR-STVWX";
    let casos = [
        ("ninguém com este nome", "Zeca", da_ana.as_str()),
        ("o código errado", "Ana", errado),
        ("não parece um código", "Ana", "12"),
        ("vazio", "Ana", ""),
        ("o código de outra pessoa", "Ana", da_bia.as_str()),
        ("operador", "Edu", da_ana.as_str()),
        ("operador inativo", "Caio", da_ana.as_str()),
        ("gerente inativa", "Fabi", da_fabi.as_str()),
        ("gerente sem código", "Davi", da_ana.as_str()),
        ("saiu da loja", "Bia", da_bia.as_str()),
        ("o código no lugar do nome", da_ana.as_str(), da_ana.as_str()),
    ];
    let antes = gravados(&s);
    for (caso, nome, codigo) in casos {
        acao::derivacoes::tirar();
        assert_eq!(erro(&mut s, "entrar_com_codigo", com_o_codigo(nome, codigo)), e("codigo", NAO_CONFEREM), "{caso}");
        assert_eq!(acao::derivacoes::tirar(), [false], "{caso}: uma derivação, fora de transação");
    }
    assert_eq!(gravados(&s), antes, "nada mudou");
    assert_eq!(ok(&mut s, "estado", json!({}))["usuario"], Value::Null);
    assert!(abre(&s.banco, "Ana", &da_ana), "o código certo continua valendo");
}

/// K1: quem saiu, quem espera a saída valer e a conta que outra substituiu não recebem código sozinhas.
#[test]
fn precisa_de_codigo_exclui_quem_saiu() {
    let (mut s, _, bia) = com_a_bia();
    let conta = conta_de(&s, &bia);
    let antes = estado(&s);
    assert!(codigo_da_conta::precisa_de_codigo(&antes, &conta));
    let mut substituida = antes;
    substituida.substituidas.insert(conta);
    assert!(!codigo_da_conta::precisa_de_codigo(&substituida, &conta), "a substituída não precisa");
    entrar(&mut s, &bia, BIA);
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    assert!(!codigo_da_conta::precisa_de_codigo(&estado(&s), &conta), "quem saiu não precisa");
}

/// Os erros seguidos com o mesmo nome fazem esperar, cada vez mais. A conta fica no banco (fechar e abrir não zera), não se
/// mistura com a das senhas nem com a dos outros nomes, e o acerto recomeça.
#[test]
fn erros_seguidos_esperam_por_nome_e_o_acerto_zera() {
    let esperas: Vec<i64> = (0..16).map(codigo_da_conta::espera_depois_de).collect();
    assert_eq!(esperas, [0, 0, 0, 0, 0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
    let pasta = Pasta::nova();
    let caminho = pasta.banco("a");
    let (mut s, ana) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let codigo = so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    for _ in 0..4 {
        assert_eq!(erro(&mut s, "entrar_com_codigo", com_o_codigo("Ana", "errado")), e("codigo", NAO_CONFEREM));
        assert_eq!(codigo_da_conta::falta_esperar(&s.banco.conn, "Ana").unwrap(), 0);
    }
    // Do quinto erro em diante, espera. Aqui, quatorze: 5 minutos.
    for _ in 4..14 {
        codigo_da_conta::anotar_erro(&s.banco.conn, " ANA ").unwrap();
    }
    drop(s);
    let mut s = Servico::abrir_para_teste(&caminho, false).unwrap();
    let falta = codigo_da_conta::falta_esperar(&s.banco.conn, "Ana").unwrap();
    assert!((241..=300).contains(&falta), "fechar e abrir não zera: {falta}");
    acao::derivacoes::tirar();
    let r = erro(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &codigo));
    assert_eq!(
        r,
        e("codigo", "Espere 5 minutos, confira o nome e o código, e tente de novo."),
        "nem o código certo passa"
    );
    assert!(acao::derivacoes::tirar().is_empty(), "a espera vem antes do trabalho");
    assert_eq!(
        erro(&mut s, "entrar_com_codigo", com_o_codigo("Bia", &codigo)).1,
        NAO_CONFEREM,
        "cada nome tem a sua conta"
    );
    entrar(&mut s, &ana, ANA);
    ok(&mut s, "sair", json!({}));
    // Passou o tempo da espera: o código certo entra, e a conta recomeça.
    let marcas = |s: &Servico| contar(s, "SELECT COUNT(*) FROM config WHERE chave LIKE 'codigo_erros:%'");
    assert_eq!(marcas(&s), 2);
    let atrasar = |s: &Servico, segundos: i64| {
        let quando = usuarios::segundos_agora() - segundos;
        let sql = "UPDATE config SET valor = '12|' || ?1 WHERE chave LIKE 'codigo_erros:%'";
        s.banco.conn.execute(sql, [quando]).unwrap();
    };
    atrasar(&s, 200);
    ok(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &codigo));
    assert_eq!(marcas(&s), 1, "só a do outro nome");
    // Um dia sem errar também recomeça, e as marcas velhas saem do banco com o próximo erro.
    codigo_da_conta::anotar_erro(&s.banco.conn, "Caio").unwrap();
    assert_eq!(marcas(&s), 2);
    atrasar(&s, 25 * 60 * 60);
    codigo_da_conta::anotar_erro(&s.banco.conn, "Bia").unwrap();
    assert_eq!(marcas(&s), 1);
    assert_eq!(codigo_da_conta::falta_esperar(&s.banco.conn, "Bia").unwrap(), 0, "é o primeiro erro de novo");
}

/// O que a pessoa lê quando precisa esperar.
#[test]
fn o_texto_da_espera_diz_quanto_falta() {
    let texto = |s: i64| codigo_da_conta::texto_da_espera(s);
    for (segundos, tempo) in
        [(1, "1 segundo"), (59, "59 segundos"), (60, "1 minuto"), (61, "2 minutos"), (300, "5 minutos")]
    {
        assert_eq!(texto(segundos), format!("Espere {tempo}, confira o nome e o código, e tente de novo."));
    }
}

/// M-6 e R1: a pessoa troca o código em dois computadores antes de eles se falarem, e guarda os dois. Vale um só, o mesmo nos
/// dois, chegue o que chegar primeiro. O computador do que perdeu diz isso (até a pessoa entrar de novo e ler) e não
/// cancela o que ela guardou no outro: não gera um terceiro.
#[test]
fn empate_de_duas_trocas_nas_duas_ordens_avisa_quem_perdeu() {
    for (primeiro, segundo) in [(0, 1), (1, 0)] {
        let pasta = Pasta::nova();
        let (mut s, ana) = loja();
        let velho = so_o_codigo(&mut s);
        ok(&mut s, "sair", json!({}));
        let mut dois = [pasta.outro_computador(&s, "a"), pasta.outro_computador(&s, "b")];
        let mut codigos = Vec::new();
        for c in &mut dois {
            entrar(c, &ana, ANA);
            codigos.push(gerar(c, ANA));
            anotei(c);
            assert_eq!(ok(c, "estado", json!({}))["codigoNaoValeu"], Value::Null);
        }
        chegam(&dois[primeiro].banco, &dois[segundo].banco);
        chegam(&dois[segundo].banco, &dois[primeiro].banco);
        let valem = [&codigos[0], &codigos[1]].map(|c| abre(&dois[0].banco, "Ana", c));
        assert_ne!(valem[0], valem[1], "vale um só");
        assert_eq!(valem, [&codigos[0], &codigos[1]].map(|c| abre(&dois[1].banco, "Ana", c)), "o mesmo nos dois");
        assert!(!abre(&dois[0].banco, "Ana", &velho));
        let (ganhou, perdeu) = if valem[0] { (0, 1) } else { (1, 0) };
        assert_eq!(ok(&mut dois[ganhou], "estado", json!({}))["codigoNaoValeu"], Value::Null);
        assert_eq!(ok(&mut dois[perdeu], "estado", json!({}))["codigoNaoValeu"], VALE_O_OUTRO);
        assert_eq!(entrar_vendo(&mut dois[ganhou], &ana, ANA)["codigoPendente"], false);
        for aviso in [json!(VALE_O_OUTRO), Value::Null] {
            let r = entrar_vendo(&mut dois[perdeu], &ana, ANA);
            assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &aviso), "uma entrada inteira");
            assert_eq!(ok(&mut dois[perdeu], "estado", json!({}))["codigoNaoValeu"], aviso);
            assert_eq!(ver(&mut dois[perdeu]), None);
            assert!(abre(&dois[perdeu].banco, "Ana", &codigos[ganhou]), "o que ela guardou no outro continua");
        }
        // Quem não o guardou faz o que a frase diz.
        let outro = gerar(&mut dois[perdeu], ANA);
        anotei(&mut dois[perdeu]);
        chegam(&dois[perdeu].banco, &dois[ganhou].banco);
        for c in &mut dois {
            assert!(abre(&c.banco, "Ana", &outro) && !codigos.iter().any(|x| abre(&c.banco, "Ana", x)));
            // Trocado depois não é "não valeu": quem ganhou antes não recebe aviso nenhum.
            assert_eq!(ok(c, "estado", json!({}))["codigoNaoValeu"], Value::Null);
            assert_eq!(entrar_vendo(c, &ana, ANA)["codigoPendente"], false);
        }
    }
}

/// Depois do empate, a pessoa troca o código de novo no computador que ganhou, e anota. O que perdeu não tem mais o que
/// avisar, nem tira dela o código que ela acabou de guardar.
#[test]
fn o_codigo_trocado_depois_do_empate_continua_valendo() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let mut dois = [pasta.outro_computador(&s, "a"), pasta.outro_computador(&s, "b")];
    let mut codigos = Vec::new();
    for c in &mut dois {
        entrar(c, &ana, ANA);
        codigos.push(gerar(c, ANA));
        anotei(c);
    }
    chegam(&dois[0].banco, &dois[1].banco);
    chegam(&dois[1].banco, &dois[0].banco);
    let (ganhou, perdeu) = if abre(&dois[0].banco, "Ana", &codigos[0]) { (0, 1) } else { (1, 0) };
    // Só trocar a senha não é receber outro código: o aviso continua.
    trocar_a_senha(&dois[ganhou].banco, &ana, ANA, NOVA);
    assert_eq!(ok(&mut dois[ganhou], "estado", json!({}))["codigoNaoValeu"], Value::Null, "o dele continua");
    chegam(&dois[ganhou].banco, &dois[perdeu].banco);
    assert_eq!(ok(&mut dois[perdeu], "estado", json!({}))["codigoNaoValeu"], VALE_O_OUTRO);
    let guardado = gerar(&mut dois[ganhou], NOVA);
    anotei(&mut dois[ganhou]);
    chegam(&dois[ganhou].banco, &dois[perdeu].banco);
    assert_eq!(ok(&mut dois[perdeu], "estado", json!({}))["codigoNaoValeu"], Value::Null);
    assert_eq!(entrar_vendo(&mut dois[perdeu], &ana, NOVA)["codigoPendente"], false);
    assert!(abre(&dois[perdeu].banco, "Ana", &guardado));
}

/// A loja da Ana com o código da criação ainda na tela: a próxima entrada dela, em qualquer computador, gera outro sozinha.
fn loja_com_o_codigo_na_tela() -> (Servico, String, String) {
    let mut s = Servico::em_memoria().unwrap();
    let d = json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": ANA, "senha2": ANA,
                    "mostraCodigo": true });
    let ana = ok(&mut s, "configurar_inicio", d)["usuario"]["id"].as_str().unwrap().to_string();
    let codigo = so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    (s, ana, codigo)
}

/// As seis ordens em que as mudanças de três computadores chegam a um quarto.
const ORDENS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];

/// O que a pessoa fez no computador `a` da [`tres_computadores`].
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mudou {
    /// Trocou a senha.
    ASenha,
    /// Pediu um código novo.
    OCodigo,
    /// Entrou com o código e criou uma senha.
    ComOCodigo,
}

/// Três computadores sem se falarem: no `a`, a pessoa faz a mudança dela; no `b` e no `c`, ela só entra (tantas vezes
/// quanto `entradas`), e o programa troca o código sozinho a cada vez. Depois todos recebem tudo, cada um numa ordem.
/// Devolve os três, o código que a pessoa recebeu no `a` (se recebeu) e os que o programa gerou.
fn tres_computadores(
    pasta: &Pasta,
    mudou: Mudou,
    entradas: [usize; 2],
) -> (Vec<Servico>, String, Option<String>, Vec<String>) {
    let (s, ana, codigo) = loja_com_o_codigo_na_tela();
    let mut tres: Vec<Servico> = ["a", "b", "c"].iter().map(|n| pasta.outro_computador(&s, n)).collect();
    let da_pessoa = match mudou {
        Mudou::ASenha => {
            trocar_a_senha(&tres[0].banco, &ana, ANA, NOVA);
            None
        }
        Mudou::OCodigo => {
            entrar(&mut tres[0], &ana, ANA);
            Some(gerar(&mut tres[0], ANA))
        }
        Mudou::ComOCodigo => {
            assert_eq!(ok(&mut tres[0], "entrar_com_codigo", com_o_codigo("Ana", &codigo))["entrou"], true);
            Some(so_o_codigo(&mut tres[0]))
        }
    };
    if da_pessoa.is_some() {
        anotei(&mut tres[0]);
    }
    let mut do_programa = vec![codigo];
    for (c, vezes) in tres[1..].iter_mut().zip(entradas) {
        for _ in 0..vezes {
            assert_eq!(entrar_vendo(c, &ana, ANA)["codigoPendente"], true);
            do_programa.push(so_o_codigo(c));
        }
        anotei(c);
    }
    // O que um quarto computador guarda e escolhe, em cada ordem de chegada.
    let vale = |s: &Servico| estado(s).conta(&conta_de(s, &ana)).unwrap().cadeados.clone();
    let mut escolhas = Vec::new();
    for (i, ordem) in ORDENS.iter().enumerate() {
        let d = pasta.outro_computador(&s, &format!("ordem-{i}"));
        for de in ordem {
            chegam(&tres[*de].banco, &d.banco);
        }
        escolhas.push(vale(&d));
    }
    for (para, de) in [(0, 1), (0, 2), (1, 2), (1, 0), (2, 0), (2, 1)] {
        chegam(&tres[de].banco, &tres[para].banco);
    }
    escolhas.extend(tres.iter().map(vale));
    assert!(escolhas.iter().all(|e| *e == escolhas[0]), "o mesmo em todos, em qualquer ordem");
    (tres, ana, da_pessoa, do_programa)
}

/// R2: o que o programa gera sozinho nunca vence uma mudança que a pessoa fez, em nenhuma ordem de chegada, por mais que o
/// programa tenha trocado o código do lado de lá. Quem trocou a senha entra com ela em todos os computadores; o código
/// automático perde, e a pessoa recebe outro na próxima entrada, uma vez só, com o aviso.
#[test]
fn o_codigo_que_o_programa_gera_nunca_desfaz_a_senha_nova() {
    // Uma entrada em cada computador empata com a troca da senha (a posição é a mesma): várias vezes, para os dois lados do
    // empate. Com mais entradas, o programa fica na frente.
    for entradas in [[1, 1], [1, 1], [1, 1], [1, 1], [3, 1], [2, 3]] {
        let pasta = Pasta::nova();
        let (mut tres, ana, _, do_programa) = tres_computadores(&pasta, Mudou::ASenha, entradas);
        for c in &tres {
            assert!(
                acao::abrir(&c.banco.conn, NOVA, Quem::SoDoUsuario(&ana)).is_ok(),
                "{entradas:?}: a senha nova vale"
            );
            assert!(acao::abrir(&c.banco.conn, ANA, Quem::SoDoUsuario(&ana)).is_err(), "e a de antes, não");
        }
        // No computador em que ela entrou por último com a senha velha: o código que ela guardou ali não vale.
        assert_eq!(ok(&mut tres[2], "estado", json!({}))["codigoNaoValeu"], NAO_VALEU);
        let r = entrar_vendo(&mut tres[2], &ana, NOVA);
        assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(true), &Value::Null));
        let (outro, texto) = ver(&mut tres[2]).unwrap();
        assert_eq!(texto, NO_LUGAR);
        anotei(&mut tres[2]);
        let [a, b, c] = &tres[..] else { panic!("são três") };
        chegam(&c.banco, &a.banco);
        chegam(&c.banco, &b.banco);
        for c in &mut tres {
            assert!(abre(&c.banco, "Ana", &outro) && !do_programa.iter().any(|x| abre(&c.banco, "Ana", x)));
            let r = entrar_vendo(c, &ana, NOVA);
            assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &Value::Null), "uma vez só");
            assert!(abre(&c.banco, "Ana", &outro));
        }
    }
}

/// R2 com o código: o que a pessoa pediu, e o que ela recebeu ao entrar com o anterior (com a senha que criou), também vencem
/// o do programa. Ela já guardou o dela, e ninguém o troca: o programa só avisa onde ela viu o outro.
#[test]
fn o_codigo_que_o_programa_gera_nunca_vence_o_que_a_pessoa_pediu() {
    for (mudou, senha) in [(Mudou::OCodigo, ANA), (Mudou::ComOCodigo, NOVA)] {
        for entradas in [[1, 1], [1, 1], [1, 1], [2, 3]] {
            let pasta = Pasta::nova();
            let (mut tres, ana, da_pessoa, do_programa) = tres_computadores(&pasta, mudou, entradas);
            let dela = da_pessoa.unwrap();
            for (i, c) in tres.iter_mut().enumerate() {
                let r = entrar_vendo(c, &ana, senha);
                let aviso = if i == 0 { Value::Null } else { json!(VALE_O_OUTRO) };
                assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &aviso), "{mudou:?} {i}");
                assert!(abre(&c.banco, "Ana", &dela), "{mudou:?}, {entradas:?}: vale o que ela pediu");
                assert!(!do_programa.iter().any(|x| abre(&c.banco, "Ana", x)));
            }
        }
    }
}

/// R2: a senha nova também fica quando, no outro computador, a própria pessoa pediu códigos novos com a senha de antes. Os
/// códigos dali não valem, e ela recebe outro.
#[test]
fn a_senha_trocada_fica_mesmo_com_codigos_pedidos_depois() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let [a, mut b, c] = ["a", "b", "c"].map(|n| pasta.outro_computador(&s, n));
    trocar_a_senha(&a.banco, &ana, ANA, NOVA);
    entrar(&mut b, &ana, ANA);
    let dela: Vec<String> = (0..3).map(|_| gerar(&mut b, ANA)).collect();
    anotei(&mut b);
    for (de, para) in [(&b, &a), (&a, &c), (&a, &b), (&b, &c)] {
        chegam(&de.banco, &para.banco);
    }
    for s in [&a, &b, &c] {
        assert!(acao::abrir(&s.banco.conn, NOVA, Quem::SoDoUsuario(&ana)).is_ok(), "a senha nova vale");
        assert!(!dela.iter().any(|x| abre(&s.banco, "Ana", x)));
    }
    assert_eq!(ok(&mut b, "estado", json!({}))["codigoNaoValeu"], NAO_VALEU);
    assert_eq!(entrar_vendo(&mut b, &ana, NOVA)["codigoPendente"], true);
    let (outro, texto) = ver(&mut b).unwrap();
    assert_eq!((texto.as_str(), abre(&b.banco, "Ana", &outro)), (NO_LUGAR, true));
}

/// R1: o código guardado perde para outro que ficou mais adiante na conta (aqui, porque no outro computador ela pediu três).
/// Também não morre calado, e o que vale continua. A hora de cada um não importa.
#[test]
fn o_codigo_guardado_por_ultimo_que_perde_avisa() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let [mut a, mut b] = ["a", "b"].map(|n| pasta.outro_computador(&s, n));
    for x in [&mut a, &mut b] {
        entrar(x, &ana, ANA);
    }
    let vale = (0..3).map(|_| gerar(&mut a, ANA)).last().unwrap();
    anotei(&mut a);
    let guardado = gerar(&mut b, ANA);
    anotei(&mut b);
    chegam(&a.banco, &b.banco);
    chegam(&b.banco, &a.banco);
    assert_eq!((abre(&b.banco, "Ana", &guardado), abre(&b.banco, "Ana", &vale)), (false, true));
    assert_eq!(ok(&mut a, "estado", json!({}))["codigoNaoValeu"], Value::Null);
    let r = entrar_vendo(&mut b, &ana, ANA);
    assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &json!(VALE_O_OUTRO)));
    assert_eq!(entrar_vendo(&mut b, &ana, ANA)["codigoNaoValeu"], Value::Null, "uma entrada inteira");
    assert!(abre(&b.banco, "Ana", &vale));
}

/// O que a pessoa faz no computador `a`, sem saber do código que ela guardou no `b`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum NoOutro {
    /// Troca a senha, esquece-a e entra com o código do papel.
    ComOCodigoDoPapel,
    /// Troca a senha, e o programa lhe dá o primeiro código.
    PrimeiroCodigo,
    /// Troca a senha, e o programa troca duas vezes o código que ela não anota.
    CodigosDoPrograma,
}

/// R1: o código confirmado com "Anotei" nunca morre calado, mesmo quando o que vale foi criado depois e ficou mais adiante na
/// conta: quem o recebeu, no outro computador, não tinha como saber deste. O aviso é verdadeiro também quando foi o programa
/// que gerou o que vale.
#[test]
fn o_codigo_confirmado_nunca_morre_calado() {
    for no_outro in [NoOutro::ComOCodigoDoPapel, NoOutro::PrimeiroCodigo, NoOutro::CodigosDoPrograma] {
        let pasta = Pasta::nova();
        let (mut s, _, bia) = com_a_bia();
        let mut do_papel = None;
        if no_outro != NoOutro::PrimeiroCodigo {
            entrar_vendo(&mut s, &bia, BIA);
            do_papel = Some(so_o_codigo(&mut s));
            anotei(&mut s);
        }
        ok(&mut s, "sair", json!({}));
        let [mut a, mut b] = ["a", "b"].map(|n| pasta.outro_computador(&s, n));
        let pendente = entrar_vendo(&mut b, &bia, BIA)["codigoPendente"] == true;
        assert_eq!(pendente, do_papel.is_none());
        let guardado = if pendente { so_o_codigo(&mut b) } else { gerar(&mut b, BIA) };
        anotei(&mut b);
        // Um programa de antes não mostra código nenhum na entrada.
        entrar(&mut a, &bia, BIA);
        ok(&mut a, "senha_trocar", json!({ "atual": BIA, "nova": NOVA, "nova2": NOVA }));
        let mut senha = NOVA;
        let (vale, texto) = match no_outro {
            NoOutro::ComOCodigoDoPapel => {
                senha = "outra-porta-52";
                let mut d = com_o_codigo("Bia", do_papel.as_ref().unwrap());
                d["senhaNova"] = json!(senha);
                d["senhaNova2"] = json!(senha);
                assert_eq!(ok(&mut a, "entrar_com_codigo", d)["entrou"], true);
                ver(&mut a).unwrap()
            }
            NoOutro::PrimeiroCodigo => {
                assert_eq!(entrar_vendo(&mut a, &bia, NOVA)["codigoPendente"], true);
                ver(&mut a).unwrap()
            }
            NoOutro::CodigosDoPrograma => {
                gerar(&mut a, NOVA);
                assert_eq!(entrar_vendo(&mut a, &bia, NOVA)["codigoPendente"], true);
                ver(&mut a).unwrap()
            }
        };
        if no_outro != NoOutro::CodigosDoPrograma {
            anotei(&mut a);
        }
        chegam(&a.banco, &b.banco);
        chegam(&b.banco, &a.banco);
        for x in [&a, &b] {
            assert_eq!((abre(&x.banco, "Bia", &vale), abre(&x.banco, "Bia", &guardado)), (true, false), "{no_outro:?}");
        }
        assert_eq!(ok(&mut a, "estado", json!({}))["codigoNaoValeu"], Value::Null, "{no_outro:?}");
        assert_eq!(ok(&mut b, "estado", json!({}))["codigoNaoValeu"], VALE_O_OUTRO, "{no_outro:?}");
        // Uma tela que ainda não mostra o aviso não o dá como lido.
        for _ in 0..2 {
            assert_eq!(entrar(&mut b, &bia, senha)["codigoNaoValeu"], VALE_O_OUTRO, "{no_outro:?}");
        }
        for aviso in [json!(VALE_O_OUTRO), Value::Null] {
            let r = entrar_vendo(&mut b, &bia, senha);
            assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &aviso), "{no_outro:?}");
        }
        assert!(abre(&b.banco, "Bia", &vale), "{no_outro:?}: e o que vale continua");
        let esperado = match no_outro {
            NoOutro::ComOCodigoDoPapel => SENHA_NOVA_VALE,
            NoOutro::PrimeiroCodigo => PRIMEIRO,
            NoOutro::CodigosDoPrograma => NAO_ANOTADO,
        };
        assert_eq!(texto, esperado, "{no_outro:?}");
        // O que ela não anotou lá dá lugar a outro, lá, com a frase que vale para todos.
        let r = entrar_vendo(&mut a, &bia, senha);
        let anotou = no_outro != NoOutro::CodigosDoPrograma;
        assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(!anotou), &Value::Null), "{no_outro:?}");
        if !anotou {
            assert_eq!(ver(&mut a).unwrap().1, NAO_ANOTADO);
        }
    }
}

/// R1 com três computadores: quem pede um código novo no `a` já conhecia o do `c`, que perdeu, e não o do `b`. A frase de lá diz
/// que todos deixaram de valer; só o `b` avisa. Depois, com tudo em dia, ninguém avisa mais nada.
#[test]
fn so_avisa_o_computador_que_o_codigo_novo_nao_conhecia() {
    for volta in 0..4 {
        let pasta = Pasta::nova();
        let (mut s, ana) = loja();
        so_o_codigo(&mut s);
        ok(&mut s, "sair", json!({}));
        let mut tres = ["a", "b", "c"].map(|n| pasta.outro_computador(&s, n));
        for x in &mut tres {
            entrar(x, &ana, ANA);
            gerar(x, ANA);
            anotei(x);
        }
        let [a, b, c] = &mut tres;
        chegam(&c.banco, &a.banco);
        // Nas voltas ímpares, ela pede dois: o segundo já vem depois do que disse que todos deixaram de valer.
        ok(a, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
        let (mut vale, texto) = ver(a).unwrap();
        assert_eq!(texto, PEDIDO_TIRA_TODOS);
        if volta % 2 == 1 {
            ok(a, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
            let (outro, texto) = ver(a).unwrap();
            assert_eq!(texto, "", "o de costume");
            vale = outro;
        }
        anotei(a);
        for (de, para) in [(&*a, &*b), (a, c), (b, a), (b, c), (c, b)] {
            chegam(&de.banco, &para.banco);
        }
        for (x, aviso) in [(&mut *a, Value::Null), (&mut *b, json!(VALE_O_OUTRO)), (&mut *c, Value::Null)] {
            assert_eq!(ok(x, "estado", json!({}))["codigoNaoValeu"], aviso);
            let r = entrar_vendo(x, &ana, ANA);
            assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &aviso));
            assert!(abre(&x.banco, "Ana", &vale));
        }
        // Outro código, pedido no `c` com tudo em dia: tira também o do `b`, e diz isso.
        ok(c, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
        assert_eq!(ver(c).unwrap().1, PEDIDO_TIRA_TODOS);
        anotei(c);
        chegam(&c.banco, &b.banco);
        assert_eq!(ok(b, "estado", json!({}))["codigoNaoValeu"], Value::Null, "e o `b` não tem mais o que dizer");
    }
}

/// Os dois outros computadores trocaram o código várias vezes. Quem gera um novo já viu todos, e cita o último de cada um: nenhum
/// dos dois avisa o que ela já leu.
#[test]
fn quem_viu_varios_codigos_de_um_computador_cita_o_ultimo() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let [mut a, mut b, mut c] = ["a", "b", "c"].map(|n| pasta.outro_computador(&s, n));
    trocar_a_senha(&a.banco, &ana, ANA, NOVA);
    for (x, vezes) in [(&mut b, 4), (&mut c, 3)] {
        entrar(x, &ana, ANA);
        for _ in 0..vezes {
            gerar(x, ANA);
        }
        anotei(x);
        chegam(&x.banco, &a.banco);
    }
    assert_eq!(entrar_vendo(&mut a, &ana, NOVA)["codigoPendente"], true);
    let (vale, texto) = ver(&mut a).unwrap();
    assert_eq!(texto, NO_LUGAR);
    anotei(&mut a);
    for x in [&mut b, &mut c] {
        chegam(&a.banco, &x.banco);
        assert_eq!(ok(x, "estado", json!({}))["codigoNaoValeu"], Value::Null);
        assert_eq!(entrar_vendo(x, &ana, NOVA)["codigoPendente"], false);
        assert!(abre(&x.banco, "Ana", &vale));
    }
}

/// Mais códigos perdidos do que a marca cita (cinco computadores que não se falavam): um ou dois avisam sem precisar, com a
/// verdade; nenhum troca o código que ela acabou de guardar.
#[test]
fn com_codigos_demais_para_citar_o_aviso_sobra_e_nada_se_perde() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let mut cinco: Vec<Servico> = (0..5).map(|n| pasta.outro_computador(&s, &n.to_string())).collect();
    for x in &mut cinco {
        entrar(x, &ana, ANA);
        gerar(x, ANA);
        anotei(x);
    }
    let (a, outros) = cinco.split_first_mut().unwrap();
    for x in &*outros {
        chegam(&x.banco, &a.banco);
    }
    let vale = gerar(a, ANA);
    anotei(a);
    let mut avisos = 0;
    for x in outros {
        chegam(&a.banco, &x.banco);
        let r = entrar_vendo(x, &ana, ANA);
        assert_eq!(r["codigoPendente"], false);
        assert!(r["codigoNaoValeu"] == Value::Null || r["codigoNaoValeu"] == VALE_O_OUTRO, "{r}");
        avisos += usize::from(r["codigoNaoValeu"] == VALE_O_OUTRO);
        assert!(abre(&x.banco, "Ana", &vale));
    }
    assert!((1..=2).contains(&avisos), "{avisos}");
}

/// O código pedido por quem já conhecia o anterior não é uma perda, mesmo com outras mudanças da conta no meio (uma senha
/// nova, um gerente novo) e em outro computador.
#[test]
fn quem_ja_conhecia_o_codigo_nao_e_avisado() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    let caio = operador(&mut s, "Caio");
    ok(&mut s, "sair", json!({}));
    let [mut a, mut b] = ["a", "b"].map(|n| pasta.outro_computador(&s, n));
    entrar(&mut b, &ana, ANA);
    gerar(&mut b, ANA);
    anotei(&mut b);
    chegam(&b.banco, &a.banco);
    trocar_a_senha(&a.banco, &ana, ANA, NOVA);
    let da_ana = acao::abrir(&a.banco.conn, NOVA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::criar_conta(&a.banco.conn, &da_ana, &caio, "martelo-9090").unwrap();
    entrar(&mut a, &ana, NOVA);
    ok(&mut a, "codigo_de_recuperacao_gerar", json!({ "senha": NOVA }));
    assert_eq!(ver(&mut a).unwrap().1, "", "só há o anterior");
    anotei(&mut a);
    chegam(&a.banco, &b.banco);
    for x in [&mut a, &mut b] {
        assert_eq!(ok(x, "estado", json!({}))["codigoNaoValeu"], Value::Null);
        let r = entrar_vendo(x, &ana, NOVA);
        assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &Value::Null));
    }
}

/// A conta substituída perde o código. A nova recebe um ao entrar.
#[test]
fn a_conta_substituida_le_onde_gerar_outro_codigo() {
    use crate::troca::protocolo4::substituta;
    let pasta = Pasta::nova();
    let (mut s, ana, bia) = com_a_bia();
    entrar_vendo(&mut s, &bia, BIA);
    so_o_codigo(&mut s);
    anotei(&mut s);
    ok(&mut s, "sair", json!({}));
    let da_bia = conta_de(&s, &bia);
    let [a, mut b] = ["a", "b"].map(|n| pasta.outro_computador(&s, n));
    trocar_a_senha(&a.banco, &bia, BIA, NOVA);
    let da_ana = acao::abrir(&a.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    substituta::criar_substituta(&a.banco.conn, &da_ana, &da_bia, "Bia", "martelo-9090").unwrap();
    entrar(&mut b, &bia, BIA);
    let perdido = gerar(&mut b, BIA);
    anotei(&mut b);
    chegam(&a.banco, &b.banco);
    assert!(!abre(&b.banco, "Bia", &perdido));
    assert!(acao::abrir(&b.banco.conn, NOVA, Quem::SoDoUsuario(&bia)).is_err());
    let r = entrar_vendo(&mut b, &bia, "martelo-9090");
    assert_eq!(r["codigoPendente"], true);
    let atual = so_o_codigo(&mut b);
    anotei(&mut b);
    assert!(abre(&b.banco, "Bia", &atual));
    assert!(!abre(&b.banco, "Bia", &perdido));
    assert_eq!(ok(&mut b, "estado", json!({}))["codigoNaoValeu"], Value::Null);
}

/// O contrário: o código de agora foi pedido por quem já conhecia o daqui, num computador com o relógio atrasado. Não é uma
/// perda, e ninguém é avisado de nada.
#[test]
fn o_relogio_atrasado_do_outro_computador_nao_inventa_um_aviso() {
    use crate::troca::protocolo4::contas::{CorpoEvento, Evento};
    use crate::troca::protocolo4::loja::{Cadeados, Finalidade};
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    gerar(&mut s, ANA);
    anotei(&mut s);
    let conta = conta_de(&s, &ana);
    let ac = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let e = estado(&s);
    let atuais = &e.conta(&conta).unwrap().cadeados.as_ref().unwrap().2;
    let mut outro = atuais.de(Finalidade::Codigo).unwrap().clone();
    *outro.0.last_mut().unwrap() ^= 1;
    let senha = atuais.de(Finalidade::Senha).unwrap().clone();
    let corpo = Cadeados::novo(vec![(Finalidade::Senha, senha), (Finalidade::Codigo, outro)]).unwrap();
    let ponta = e.ponta(&conta).unwrap();
    let par = ac.par_conta().unwrap();
    let evento = Evento::assinar(&par, conta, ponta, CorpoEvento::Cadeados(corpo), "2020-01-01T00:00:00Z");
    guardado::aplicar(&s.banco.conn, &ac.raiz, &[], &[evento], &[], &[]).unwrap();
    assert_eq!(estado(&s).ponta(&conta).unwrap().0, ponta.0 + 1, "a mudança entrou");
    assert_eq!(ok(&mut s, "estado", json!({}))["codigoNaoValeu"], Value::Null);
    let r = entrar_vendo(&mut s, &ana, ANA);
    assert_eq!((&r["codigoPendente"], &r["codigoNaoValeu"]), (&json!(false), &Value::Null));
}

/// R1 num terceiro computador, onde a pessoa não criou nada: entrar ali também não cancela o código que ela guardou.
#[test]
fn entrar_num_terceiro_computador_nao_cancela_o_codigo_guardado() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    let [mut a, mut b, mut c] = ["a", "b", "c"].map(|n| pasta.outro_computador(&s, n));
    let mut codigos = Vec::new();
    for x in [&mut a, &mut b] {
        entrar(x, &ana, ANA);
        codigos.push(gerar(x, ANA));
        anotei(x);
    }
    chegam(&a.banco, &c.banco);
    chegam(&b.banco, &c.banco);
    let valem = |s: &Servico| codigos.iter().map(|x| abre(&s.banco, "Ana", x)).collect::<Vec<_>>();
    let antes = valem(&c);
    assert_eq!(antes.iter().filter(|v| **v).count(), 1);
    let r = entrar_vendo(&mut c, &ana, ANA);
    assert_eq!((&r["codigoPendente"], valem(&c)), (&json!(false), antes));
}

#[test]
fn senha_unica_so_codigo_do_acesso_vigente() {
    let (mut s, ana, bia) = com_a_bia();
    entrar_vendo(&mut s, &bia, BIA);
    let antigo = so_o_codigo(&mut s);
    anotei(&mut s);
    let gerente = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&s.banco.conn, &gerente, &bia, "martelo-9090");
    assert!(!abre(&s.banco, "Bia", &antigo));
    entrar_vendo(&mut s, &bia, "martelo-9090");
    let atual = so_o_codigo(&mut s);
    anotei(&mut s);
    assert!(abre(&s.banco, "Bia", &atual));
    assert!(!abre(&s.banco, "Bia", &antigo));
    assert_eq!(ok(&mut s, "entrar_com_codigo", com_o_codigo("Bia", &atual))["entrou"], true);
    assert!(!abre(&s.banco, "Bia", &atual));
    assert!(!abre(&s.banco, "Bia", &antigo));
}

/// A tela e o acesso pelo código usam a mesma credencial.
#[test]
fn quem_tem_duas_contas_recebe_so_um_codigo() {
    let (mut s, _, bia) = com_a_bia();
    entrar_vendo(&mut s, &bia, BIA);
    let antigo = so_o_codigo(&mut s);
    anotei(&mut s);
    let gerente = acao::abrir(&s.banco.conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
    acao::segunda_conta(&s.banco.conn, &gerente, &bia, "martelo-9090");
    entrar_vendo(&mut s, &bia, "martelo-9090");
    let segundo = so_o_codigo(&mut s);
    anotei(&mut s);
    let previa = ok(&mut s, "codigo_de_recuperacao_previa", json!({}));
    assert_eq!(previa["outroCodigo"], false);
    assert!(!previa["texto"].as_str().unwrap().contains("outra conta"));
    ok(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha":"martelo-9090" }));
    let (novo, texto) = ver(&mut s).unwrap();
    assert!(!texto.contains("outra conta"));
    for codigo in [antigo, segundo] {
        assert!(!abre(&s.banco, "Bia", &codigo));
    }
    assert!(abre(&s.banco, "Bia", &novo));
    assert_eq!(ok(&mut s, "entrar_com_codigo", com_o_codigo("Bia", &novo))["entrou"], true);
    assert!(!ver(&mut s).unwrap().1.contains("outra conta"));
    assert!(!abre(&s.banco, "Bia", &novo));
}

/// R4: a loja ganha outro gerente enquanto o código novo é preparado, e a saída de quem o pediu, que esperava por isso, passa
/// a valer. O código não é gravado: a conta não entra mais.
#[test]
fn a_saida_que_passa_a_valer_no_meio_nao_grava_codigo() {
    let pasta = Pasta::nova();
    let mut volta = 0;
    let (mut s, outra, bia, conta) = loop {
        volta += 1;
        let (mut s, ana, bia) = com_a_bia();
        let caio = operador(&mut s, "Caio");
        ok(&mut s, "sair", json!({}));
        let conta = conta_de(&s, &bia);
        // Num computador que ainda não sabe das saídas, a Ana torna o Caio gerente: na conta da Bia, nada muda.
        let outra = pasta.outro_computador(&s, &format!("outra-{volta}"));
        let da_ana = acao::abrir(&outra.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_conta(&outra.banco.conn, &da_ana, &caio, "martelo-9090").unwrap();
        // Aqui, as duas saem ao mesmo tempo, cada uma num computador. Uma saída espera; refaz até ser a da Bia.
        chega_a_saida(&s, &bia, BIA, None);
        chega_a_saida(&s, &ana, ANA, None);
        if estado(&s).conta_pode_entrar(&conta) {
            break (pasta.outro_computador(&s, &format!("a-{volta}")), outra, bia, conta);
        }
    };
    let caminho = pasta.banco(&format!("a-{volta}"));
    entrar(&mut s, &bia, BIA);
    let ponta = estado(&s).ponta(&conta);
    let aqui = Banco::abrir(&caminho).unwrap();
    let pontas = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let vistas = pontas.clone();
    ANTES_DA_SAIDA.with(|f| {
        *f.borrow_mut() = Some(Box::new(move || {
            chegam(&outra.banco, &aqui);
            let raiz = guardado::raiz(&aqui.conn).unwrap().unwrap();
            let e = guardado::contas(&aqui.conn, &raiz).unwrap();
            vistas.borrow_mut().push((e.ponta(&conta), e.conta_pode_entrar(&conta)));
        }));
    });
    let r = erro(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": BIA }));
    ANTES_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    assert_eq!(*pontas.borrow(), [(ponta, false)], "a saída valeu no meio, e nada mais mudou na conta");
    assert_eq!(r.0, "sessao", "{r:?}");
    assert_eq!(ver_sem_sessao(&s), None);
    assert_eq!(estado(&s).ponta(&conta), ponta, "nenhum código foi gravado");
}

/// O código que ficou na memória para mostrar (sem passar pela sessão).
fn ver_sem_sessao(s: &Servico) -> Option<String> {
    s.codigo_a_mostrar.clone()
}

/// R4: o "Anotei" vale só para quem recebeu o código. A Bia vê o dela e não o anota; a Ana entra, e o "Anotei" que vier dali não
/// conta como o da Bia, que recebe outro.
#[test]
fn o_anotei_de_outra_pessoa_nao_vale() {
    let (mut s, ana, bia) = com_a_bia();
    so_o_codigo(&mut s);
    entrar_vendo(&mut s, &bia, BIA);
    let nao_anotado = so_o_codigo(&mut s);
    entrar(&mut s, &ana, ANA);
    anotei(&mut s);
    assert_eq!(entrar_vendo(&mut s, &bia, BIA)["codigoPendente"], true);
    let (outro, texto) = ver(&mut s).unwrap();
    assert_eq!((texto.as_str(), abre(&s.banco, "Bia", &nao_anotado)), (NAO_ANOTADO, false));
    assert!(abre(&s.banco, "Bia", &outro));
}

/// R4: o relógio do computador voltou (a pilha acabou, alguém o acertou): os erros marcados "no futuro" não prendem ninguém.
#[test]
fn o_relogio_que_volta_nao_prende_ninguem() {
    let (mut s, _) = loja();
    let codigo = so_o_codigo(&mut s);
    ok(&mut s, "sair", json!({}));
    codigo_da_conta::anotar_erro(&s.banco.conn, "Ana").unwrap();
    let marcar = |s: &Servico, daqui_a: i64| {
        let quando = usuarios::segundos_agora() + daqui_a;
        let sql = "UPDATE config SET valor = '14|' || ?1 WHERE chave LIKE 'codigo_erros:%'";
        assert_eq!(s.banco.conn.execute(sql, [quando]).unwrap(), 1);
    };
    marcar(&s, 0);
    assert!(codigo_da_conta::falta_esperar(&s.banco.conn, "Ana").unwrap() > 200, "o controle: agora, espera");
    for daqui_a in [30, 3600, 400 * 24 * 60 * 60] {
        marcar(&s, daqui_a);
        assert_eq!(codigo_da_conta::falta_esperar(&s.banco.conn, "Ana").unwrap(), 0, "{daqui_a}");
    }
    assert_eq!(ok(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &codigo))["entrou"], true);
}

#[test]
fn t012_cartao_renovado_revoga_gravacao_antiga_na_mesma_sessao() {
    let (mut s, _) = loja();
    so_o_codigo(&mut s);
    let pedido = s.sessao_do_cartao().unwrap();
    gerar(&mut s, ANA);
    assert!(!s.impressao_vigente(&pedido), "o cartão vencido não pode ser entregue");
    let novo = s.sessao_do_cartao().unwrap();
    assert!(s.impressao_vigente(&novo));
}

#[test]
fn t012_cartao_deve_corresponder_ao_conteudo_entregue() {
    let (mut s, _) = loja();
    let ler_cartao = |s: &mut Servico| {
        let mut dados = ok(s, "codigo_de_recuperacao_ver", json!({}));
        dados.as_object_mut().unwrap().remove("texto");
        dados
    };
    let primeiro = ler_cartao(&mut s);
    assert!(s.sessao_do_cartao_para(&primeiro.to_string()).is_ok());
    for campo in ["codigo", "matriz", "loja", "computador", "geradoEm"] {
        let mut errado = primeiro.clone();
        errado[campo] = if campo == "matriz" { json!(["111"]) } else { json!("Outro") };
        assert!(s.sessao_do_cartao_para(&errado.to_string()).is_err(), "não conferiu {campo}");
    }
    ok(&mut s, "codigo_de_recuperacao_gerar", json!({"senha": ANA}));
    let segundo = ler_cartao(&mut s);
    assert!(s.sessao_do_cartao_para(&primeiro.to_string()).is_err());
    assert!(s.sessao_do_cartao_para(&segundo.to_string()).is_ok());
    anotei(&mut s);
    assert!(s.sessao_do_cartao_para(&segundo.to_string()).is_err());
}

#[test]
fn t012_cartao_nao_entrega_versao_superada_em_outro_caixa() {
    let pasta = Pasta::nova();
    let (mut s, ana) = loja();
    so_o_codigo(&mut s);
    let pedido = s.sessao_do_cartao().unwrap();
    let mut outro = pasta.outro_computador(&s, "outro");
    entrar(&mut outro, &ana, ANA);
    gerar(&mut outro, ANA);
    chegam(&outro.banco, &s.banco);
    assert!(!s.impressao_vigente(&pedido));
    assert!(s.sessao_do_cartao().is_err());
}

#[test]
fn t012_ultima_recuperacao_so_depois_de_confirmar() {
    let (mut s, ana) = loja();
    let conta = conta_de(&s, &ana);
    let mut codigo = so_o_codigo(&mut s);
    while restam(&s, &conta) > 1 {
        codigo = gerar(&mut s, ANA);
    }
    ok(&mut s, "sair", json!({}));
    let mut dados = com_o_codigo("Ana", &codigo);
    let resposta = ok(&mut s, "entrar_com_codigo", dados.clone());
    assert!(resposta["ultimaMudanca"].as_str().is_some_and(|t| t.contains("última")));
    assert!(abre(&s.banco, "Ana", &codigo));
    assert_eq!(restam(&s, &conta), 1);
    assert!(s.sessao.is_none());
    dados["ciente"] = json!(true);
    assert_eq!(ok(&mut s, "entrar_com_codigo", dados)["entrou"], true);
    assert_eq!(restam(&s, &conta), 0);
    assert!(!abre(&s.banco, "Ana", &codigo));
}

/// [morre com o doc 24] A entrada não gasta a última mudança da conta sozinha; pedido, o código a gasta; sem nenhuma, a
/// pessoa lê por quê, e o código que ela tem continua conferindo.
#[test]
fn sem_mudancas_recusa_com_texto() {
    let (mut s, _, bia) = com_a_bia();
    let conta = conta_de(&s, &bia);
    let mut senha = BIA.to_string();
    while restam(&s, &conta) > 1 {
        let nova = format!("vitrine-verde-{}", restam(&s, &conta));
        trocar_a_senha(&s.banco, &bia, &senha, &nova);
        senha = nova;
    }
    assert_eq!(entrar_vendo(&mut s, &bia, &senha)["codigoPendente"], false);
    assert!(codigo_da_conta::precisa_de_codigo(&estado(&s), &conta) && restam(&s, &conta) == 1);
    let previa = ok(&mut s, "codigo_de_recuperacao_previa", json!({}));
    assert!(previa["ultima"].as_str().is_some_and(|t| t.contains("última")));
    assert!(!previa["revisao"].as_str().unwrap().is_empty());
    let mut d = json!({"senha":senha, "chaveOperacao":crate::tempo::novo_id()});
    for revisao in ["", "desatualizada"] {
        d["revisao"] = json!(revisao);
        assert_eq!(ok(&mut s, "codigo_de_recuperacao_gerar", d.clone())["previa"], previa);
        assert_eq!(restam(&s, &conta), 1);
        assert_eq!(ver(&mut s), None);
    }
    d["revisao"] = previa["revisao"].clone();
    assert_eq!(ok(&mut s, "codigo_de_recuperacao_gerar", d)["codigoPendente"], true);
    let codigo = so_o_codigo(&mut s);
    assert_eq!(restam(&s, &conta), 0);
    assert!(ok(&mut s, "codigo_de_recuperacao_previa", json!({}))["semMudancas"].is_string());
    let r = erro(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": senha }));
    assert_eq!(r.1, crate::troca::protocolo4::contas::TEXTO_SEM_MUDANCAS);
    assert_eq!(ver(&mut s), None);
    let sem = "O código confere, mas esta conta já usou todas as mudanças e não aceita uma senha nova. Fale com outro \
               gerente da loja.";
    assert_eq!(erro(&mut s, "entrar_com_codigo", com_o_codigo("Bia", &codigo)), e("codigo", sem));
    assert_eq!(entrar_vendo(&mut s, &bia, &senha)["codigoPendente"], false, "e continua entrando com a senha");
    assert!(abre(&s.banco, "Bia", &codigo));
}

/// N-14: outra mudança da mesma conta chega entre a conferência e a gravação. O código é feito de novo, uma vez, em cima do
/// que vale agora; se mudar outra vez, nada é gravado. Quem perdeu o código no meio não troca a senha.
#[test]
fn outra_mudanca_no_meio_confere_de_novo() {
    let pasta = Pasta::nova();
    let caminho = pasta.banco("a");
    let (mut s, ana) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let velho = so_o_codigo(&mut s);
    let trocados = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let mudar = |vezes: usize| {
        let (outra, ana, trocados) = (Banco::abrir(&caminho).unwrap(), ana.clone(), trocados.clone());
        let mut volta = 0;
        ANTES_DA_SAIDA.with(|f| {
            *f.borrow_mut() = Some(Box::new(move || {
                volta += 1;
                if volta <= vezes {
                    let aberta = acao::abrir(&outra.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
                    let novo = codigo_da_conta::preparar(&outra.conn, &aberta, None).unwrap();
                    assert!(codigo_da_conta::gravar(&outra.conn, &novo).unwrap());
                    trocados.borrow_mut().push(novo.para_mostrar());
                }
            }));
        });
    };
    mudar(9);
    let historico = gravados(&s)[3];
    let r = erro(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": ANA }));
    assert_eq!((r.1.as_str(), ver(&mut s)), (acao::TEXTO_OUTRA_MUDANCA, None));
    assert_eq!(gravados(&s)[3], historico, "nada foi gravado aqui");
    mudar(1);
    let meu = gerar(&mut s, ANA);
    assert_eq!(trocados.borrow().len(), 3);
    let vale = |c: &String| abre(&s.banco, "Ana", c);
    assert!(vale(&meu) && !vale(&velho) && !trocados.borrow().iter().any(vale), "vale só o último");
    // Quem ia entrar com o código que outro computador acabou de trocar.
    mudar(1);
    assert_eq!(erro(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &meu)), e("codigo", NAO_CONFEREM));
    ANTES_DA_SAIDA.with(|f| *f.borrow_mut() = None);
    assert!(acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).is_ok(), "a senha não mudou");
}

/// K10 (v2.1, N-13): o que é só deste computador não entra no que a troca leva. O rodapé, que é da loja, entra.
#[test]
fn contadores_locais_nao_viajam() {
    let (s, _) = loja();
    let levadas = |chave: &str| {
        config::gravar(&s.banco.conn, chave, "7|1").unwrap();
        contar(&s, &format!("SELECT COUNT(*) FROM alteracao WHERE tabela = 'config' AND chave = json_array('{chave}')"))
    };
    let locais = ["codigo_erros:", "codigo_mostrado:", "meu_codigo:", "minha_troca:", "minha_saida:", "aviso_antiga:"];
    for prefixo in locais {
        assert_eq!(levadas(&format!("{prefixo}{}", "ab".repeat(32))), 0, "{prefixo}");
    }
    assert_eq!(levadas("rodape_venda"), 1, "o controle: esta viaja");
}

/// O código nunca vai para o disco: nem nas respostas guardadas, no histórico, no registro do programa ou no próprio banco
/// (que é o que a cópia de segurança leva). Nem quando a pessoa o digita no campo do nome. E as marcas deste computador não
/// viajam.
#[test]
fn codigo_nao_aparece_em_lugar_nenhum_e_as_marcas_nao_viajam() {
    let pasta = Pasta::nova();
    let caminho = pasta.banco("a");
    let (mut s, ana) = montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    let mut codigos = vec![so_o_codigo(&mut s)];
    let mut respostas = String::new();
    respostas += &ok(&mut s, "codigo_de_recuperacao_gerar", json!({ "senha": ANA })).to_string();
    codigos.push(so_o_codigo(&mut s));
    respostas += &entrar_vendo(&mut s, &ana, ANA).to_string();
    codigos.push(so_o_codigo(&mut s));
    let no_nome = com_o_codigo(&codigos[2], &codigos[2]);
    respostas += &format!("{:?}", erro(&mut s, "entrar_com_codigo", no_nome));
    respostas += &ok(&mut s, "entrar_com_codigo", com_o_codigo("Ana", &codigos[2])).to_string();
    codigos.push(so_o_codigo(&mut s));
    respostas += &ok(&mut s, "estado", json!({})).to_string();
    let todos: BTreeSet<&String> = codigos.iter().collect();
    assert_eq!(todos.len(), 4, "cada um é outro");
    // As marcas estão no banco, não são da loja e nenhuma foi para o que a troca leva.
    for prefixo in ["codigo_erros:", "codigo_mostrado:", "meu_codigo:", "minha_troca:"] {
        let tem = |sql: &str| contar(&s, &sql.replace("{}", prefixo));
        assert_eq!(tem("SELECT COUNT(*) FROM config WHERE chave LIKE '{}%'"), 1, "{prefixo}");
        assert_eq!(tem("SELECT COUNT(*) FROM alteracao WHERE tabela = 'config' AND chave LIKE '%{}%'"), 0, "{prefixo}");
    }
    let copia = pasta.banco("copia");
    s.banco.conn.execute("VACUUM INTO ?1", [copia.to_str().unwrap()]).unwrap();
    drop(s);
    let mut lugares = vec![("a resposta".to_string(), respostas.into_bytes())];
    lugares.push(("o registro".into(), crate::registro::textos_anotados_de_teste().join("\n").into_bytes()));
    for arquivo in ["a", "copia"].iter().flat_map(|p| std::fs::read_dir(pasta.0.join(p)).unwrap()) {
        let caminho = arquivo.unwrap().path();
        if caminho.is_file() {
            lugares.push((caminho.display().to_string(), std::fs::read(&caminho).unwrap()));
        }
    }
    assert!(lugares.len() >= 4, "o banco e a cópia foram lidos");
    for codigo in &codigos {
        let formas =
            [codigo.clone(), codigo.replace('-', ""), codigo.to_lowercase(), codigo.replace('-', "").to_lowercase()];
        for (lugar, bytes) in &lugares {
            for forma in &formas {
                assert!(!bytes.windows(forma.len()).any(|j| j == forma.as_bytes()), "um código apareceu em: {lugar}");
            }
        }
    }
}
