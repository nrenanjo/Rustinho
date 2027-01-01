//! 017 (T008): a conta de gerente que entra no lugar da que se perdeu, como as telas chamam, e o que os outros computadores
//! recebem. A troca pela rede está em `troca/sync/testes_p4_beta.rs`, e a regra das contas, em `troca/protocolo4/contas.rs`.

use super::testes_saida::{
    chamar, chega_a_saida, com_a_bia, conta_de, contar, e, entrar, erro, estado, gravados, ok, operador, promover, ANA,
    BIA, CAIXA,
};
use super::*;
use crate::troca::protocolo4::acao::{self, Quem};
use crate::troca::protocolo4::formato::Resumo;
use crate::troca::protocolo4::{guardado, hex, substituta};
use crate::usuarios::NomesDasContas;

pub(super) const NOVA: &str = "porteira-azul-31";

/// O pedido como a tela manda: a conta da lista, o nome, a senha nova duas vezes e a senha de quem cria.
fn pedido(conta: &Resumo, nome: &str, senha: &str) -> Value {
    json!({ "contaAntiga": hex(conta), "nome": nome, "senhaNova": NOVA, "senhaNova2": NOVA, "senha": senha })
}

/// A Ana recupera o acesso de outra pessoa. Devolve o identificador preservado.
#[track_caller]
pub(super) fn substituir(s: &mut Servico, antiga: &str, nome: &str) -> String {
    let d = pedido(&conta_de(s, antiga), nome, ANA);
    ok(s, "gerente_criar_substituta", d)["id"].as_str().unwrap().to_string()
}

fn nome_de(b: &Banco, id: &str) -> String {
    usuarios::buscar(&b.conn, id).unwrap().nome
}

/// O cadastro na lista de Usuários de quem está dentro.
#[track_caller]
pub(super) fn na_lista(s: &mut Servico, id: &str) -> Value {
    let lista = ok(s, "usuarios_listar", json!({}));
    lista.as_array().unwrap().iter().find(|u| u["id"] == *id).unwrap().clone()
}

/// Um computador da loja, com os dados de `s` e a identidade dele.
pub(super) fn outro_computador(s: &Servico) -> Banco {
    let mut b = Banco::em_memoria().unwrap();
    let copia = rusqlite::backup::Backup::new(&s.banco.conn, &mut b.conn).unwrap();
    copia.run_to_completion(1000, std::time::Duration::ZERO, None).unwrap();
    drop(copia);
    config::gravar(&b.conn, "dispositivo_id", &b.dispositivo).unwrap();
    b
}

/// O registro das contas de `de` chega a `para`.
pub(super) fn chegam_as_contas(de: &Banco, para: &Banco) {
    let raiz = guardado::raiz(&para.conn).unwrap().unwrap();
    let (criacoes, eventos, _) = guardado::criacoes_e_eventos(&de.conn).unwrap();
    guardado::aplicar(&para.conn, &raiz, &criacoes, &eventos, &[], &[]).unwrap();
}

/// As mudanças dos cadastros de `de` chegam a `para`. Quantas mudaram algo lá.
fn chegam_as_linhas(de: &Banco, para: &mut Banco) -> usize {
    let (mut desde, mut total) = (0, 0);
    loop {
        let (lista, mais) = crate::sync::alteracoes_desde(&de.conn, desde, 40).unwrap();
        desde = lista.last().map_or(desde, |u| u.seq);
        total += crate::sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            return total;
        }
    }
}

/// O fim de cada troca (o que o `cliente.rs` faz com os nomes).
pub(super) fn acertar_os_nomes(b: &Banco) -> usize {
    usuarios::resolver_nomes_repetidos(&b.conn, &substituta::nomes_das_contas(&b.conn).unwrap()).unwrap()
}

/// `para` recebe tudo de `de`. `linhas_primeiro`: os cadastros antes do registro das contas, ou depois.
pub(super) fn recebe(de: &Banco, para: &mut Banco, linhas_primeiro: bool) -> usize {
    if !linhas_primeiro {
        chegam_as_contas(de, para);
    }
    let n = chegam_as_linhas(de, para);
    chegam_as_contas(de, para);
    n + acertar_os_nomes(para)
}

/// Os dois trocam até não haver mais o que levar.
pub(super) fn trocar(a: &mut Banco, b: &mut Banco, linhas_primeiro: bool) {
    for _ in 0..8 {
        if recebe(a, b, linhas_primeiro) + recebe(b, a, linhas_primeiro) == 0 {
            return;
        }
    }
    panic!("os computadores não pararam de trocar");
}

/// (id, nome) de todos os cadastros.
fn nomes(b: &Banco) -> Vec<(String, String)> {
    let mut v: Vec<_> = usuarios::listar(&b.conn, false).unwrap().into_iter().map(|u| (u.id, u.nome)).collect();
    v.sort();
    v
}

/// O que ficou para a pessoa resolver: (o cadastro, o que perdeu, o que ficou).
pub(super) fn conflitos(b: &Banco) -> Vec<(String, String, String)> {
    let sql = "SELECT chave, COALESCE(dados_perdeu, ''), COALESCE((SELECT dados FROM alteracao WHERE id = ficou), '')
                 FROM sync_conflito";
    let mut c = b.conn.prepare(sql).unwrap();
    let r = c.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?))).unwrap();
    r.collect::<Result<_, _>>().unwrap()
}

/// A senha entra nesta conta, neste computador?
fn abre(b: &Banco, id: &str, senha: &str) -> bool {
    acao::abrir(&b.conn, senha, Quem::SoDoUsuario(id)).is_ok()
}

#[test]
fn t012_recusa_recuperar_se_o_nome_mudou_depois_da_previa() {
    let (mut s, _, bia) = com_a_bia();
    let d = pedido(&conta_de(&s, &bia), "Bia", ANA);
    let mut outro = outro_computador(&s);
    usuarios::alterar(&outro.conn, &bia, "Beatriz", true, None).unwrap();
    trocar(&mut s.banco, &mut outro, false);
    assert_eq!(nome_de(&s.banco, &bia), "Beatriz");
    let antes = gravados(&s);
    assert_eq!(erro(&mut s, "gerente_criar_substituta", d).0, "contaAntiga");
    assert_eq!(nome_de(&s.banco, &bia), "Beatriz");
    assert_eq!(gravados(&s), antes);
    assert!(abre(&s.banco, &bia, BIA));
    assert_eq!(substituir(&mut s, &bia, "Beatriz"), bia);
    assert!(abre(&s.banco, &bia, NOVA));
}

#[test]
fn t012_recusa_recuperar_se_o_acesso_mudou_depois_da_previa() {
    let (mut s, ana, bia) = com_a_bia();
    let antiga = conta_de(&s, &bia);
    let a = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let nova = acao::segunda_conta(&s.banco.conn, &a, &bia, "vitrine-341");
    assert!(estado(&s).senha_vigente(&nova));
    let antes = gravados(&s);
    assert_eq!(erro(&mut s, "gerente_criar_substituta", pedido(&antiga, "Bia", ANA)).0, "contaAntiga");
    assert_eq!(gravados(&s), antes);
    assert!(abre(&s.banco, &bia, "vitrine-341"));
}

#[test]
fn senha_unica_cargo_pendente_nao_conta_como_gerente() {
    let (mut s, ana) = super::testes_saida::loja();
    let id = operador(&mut s, "Dora");
    let mut outro = outro_computador(&s);
    promover(&mut s, &id, "Dora", NOVA);
    usuarios::alterar(&outro.conn, &id, "Dora", true, Some("alterada-5454")).unwrap();
    trocar(&mut s.banco, &mut outro, true);
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!(previa["ultimoGerente"], true);
    assert_eq!(chamar(&mut s, "conta_sair_da_loja", json!({"senha":ANA}))["ok"], false);
    assert!(abre(&s.banco, &ana, ANA));
}

fn conferir_espera_do_caixa(s: &mut Servico, id: &str, cmd: &str, d: Value) {
    use super::testes_saida::falhas;
    let mut errado = d.clone();
    errado["senhaCaixa"] = json!("");
    assert_eq!(erro(s, cmd, errado.clone()).0, "senhaCaixa");
    assert_eq!(falhas(s, id), 0);
    let gerente = s.sessao.as_ref().unwrap().usuario_id.clone();
    for _ in 1..TENTATIVAS_MAXIMAS {
        assert_eq!(erro(s, "entrar", json!({"id":id,"senha":"erro-de-entrada"})).0, "senha");
    }
    assert_eq!(falhas(s, &gerente), 0);
    assert_eq!(falhas(s, id), i64::from(TENTATIVAS_MAXIMAS - 1));
    errado["senhaCaixa"] = json!("senha-de-teste-errada");
    assert_eq!(erro(s, cmd, errado).0, "senhaCaixa");
    assert_eq!(falhas(s, id), i64::from(TENTATIVAS_MAXIMAS));
    assert_eq!(falhas(s, "gerente"), 0);
    let (campo, aviso) = erro(s, cmd, d.clone());
    assert_eq!(campo, "senhaCaixa");
    assert!(aviso.contains("Espere"));
    let (_, aviso_entrada) = erro(s, "entrar", json!({"id":id,"senha":d["senhaCaixa"]}));
    assert!(aviso_entrada.contains("Espere"));
    assert_eq!(falhas(s, &gerente), 0);
    let registros: i64 = s
        .banco
        .conn
        .query_row(
            "SELECT count(*) FROM auditoria WHERE acao='usuario.senha_errada' AND entidade_id=?1
         AND usuario_id=?2 AND instr(detalhes,'senha-de-teste-errada')=0",
            rusqlite::params![id, s.sessao.as_ref().unwrap().usuario_id],
            |l| l.get(0),
        )
        .unwrap();
    assert_eq!(registros, 1);
    assert_eq!(falhas(s, id), i64::from(TENTATIVAS_MAXIMAS));
    assert!(!usuarios::buscar(&s.banco.conn, id).unwrap().gerente);
    s.banco.conn.execute("UPDATE entrada_falha SET ultima=ultima-31 WHERE usuario_id=?1", [id]).unwrap();
    ok(s, cmd, d);
    assert_eq!(falhas(s, id), 0);
    assert!(usuarios::buscar(&s.banco.conn, id).unwrap().gerente);
}

#[test]
fn ser03_contar_senha_do_caixa_na_promocao_pendente() {
    let (mut s, _, _) = com_a_bia();
    let id = operador(&mut s, "Dora");
    let mut outro = outro_computador(&s);
    promover(&mut s, &id, "Dora", NOVA);
    let atual = "mudada-no-caixa-5454";
    usuarios::alterar(&outro.conn, &id, "Dora", true, Some(atual)).unwrap();
    trocar(&mut s.banco, &mut outro, false);
    let d = json!({"id":id,"senhaCaixa":atual,"senha":ANA});
    conferir_espera_do_caixa(&mut s, &id, "usuario_confirmar_gerencia", d);
}

#[test]
fn ser03_contar_senha_do_caixa_na_juncao() {
    let (mut s, _) = loja_de_arquivo();
    let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
    let caixa = operador(&mut s, "Outro");
    s.banco.conn.execute("UPDATE usuario SET nome='Ana' WHERE id=?1", [&caixa]).unwrap();
    acertar_os_nomes(&s.banco);
    let mut d = json!({"id":ana,"outro":caixa,"senha":ANA,"senhaCaixa":CAIXA,"cargo":"gerente"});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    assert_eq!(d["conferencia"]["principal"], caixa);
    conferir_espera_do_caixa(&mut s, &caixa, "usuario_juntar", d);
}

#[test]
fn senha_unica_gerente_confirma_promocao_com_senha_atual() {
    for primeiro in [true, false] {
        let (mut s, _, _) = com_a_bia();
        let id = operador(&mut s, "Dora");
        let mut outro = outro_computador(&s);
        promover(&mut s, &id, "Dora", NOVA);
        let atual = "mudada-no-caixa-5454";
        usuarios::alterar(&outro.conn, &id, "Dora", true, Some(atual)).unwrap();
        trocar(&mut s.banco, &mut outro, primeiro);
        let cmd = "usuario_confirmar_gerencia";
        let d = json!({"id":id,"senhaCaixa":atual,"senha":ANA});
        for (campo, valor) in
            [("senha", ""), ("senha", "incorreta"), ("senhaCaixa", NOVA), ("senhaCaixa", CAIXA), ("senhaCaixa", "")]
        {
            let mut errado = d.clone();
            errado[campo] = json!(valor);
            assert_eq!(chamar(&mut s, cmd, errado)["ok"], false);
            assert!(!abre(&s.banco, &id, NOVA));
        }
        assert_eq!(ok(&mut s, cmd, d.clone())["gerente"], true);
        assert_eq!(chamar(&mut s, cmd, d)["ok"], false);
        trocar(&mut s.banco, &mut outro, !primeiro);
        for b in [&s.banco, &outro] {
            assert!(usuarios::buscar(&b.conn, &id).unwrap().gerente);
            assert!(abre(b, &id, atual));
            assert!(!abre(b, &id, NOVA));
            assert!(!abre(b, &id, CAIXA));
        }
    }
}

#[test]
fn senha_unica_gerente_confirma_caixa_depois_do_conflito() {
    let (mut s, _, _) = com_a_bia();
    let id = operador(&mut s, "Dora");
    let mut outro = outro_computador(&s);
    promover(&mut s, &id, "Dora", NOVA);
    usuarios::alterar(&outro.conn, &id, "Dora", true, Some("alterada-5454")).unwrap();
    trocar(&mut s.banco, &mut outro, true);
    assert_eq!(chamar(&mut s, "usuario_retirar_gerencia", json!({"id":id,"destino":"manter_caixa"}))["ok"], false);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":id,"destino":"manter_caixa","senha":ANA}));
    trocar(&mut s.banco, &mut outro, true);
    for b in [&s.banco, &outro] {
        assert!(!abre(b, &id, NOVA));
        assert!(usuarios::conferir_senha(&b.conn, &id, "alterada-5454").is_ok());
        assert!(usuarios::conferir_senha(&b.conn, &id, CAIXA).is_err());
    }
    assert_eq!(estado(&s).contas_que_entram(&id).count(), 0);
}

#[test]
fn senha_unica_promocao_e_troca_do_caixa_pedem_decisao() {
    for primeiro in [false, true] {
        let (mut s, ana, _) = com_a_bia();
        let id = operador(&mut s, "Dora");
        let mut outro = outro_computador(&s);
        if primeiro {
            promover(&mut s, &id, "Dora", NOVA);
        }
        usuarios::alterar(&outro.conn, &id, "Dora", true, Some("mudada-1200")).unwrap();
        if !primeiro {
            promover(&mut s, &id, "Dora", NOVA);
        }
        assert!(abre(&s.banco, &id, NOVA));
        entrar(&mut s, &id, NOVA);
        trocar(&mut s.banco, &mut outro, primeiro);
        for b in [&s.banco, &outro] {
            assert!(!usuarios::buscar(&b.conn, &id).unwrap().gerente);
            assert!(!abre(b, &id, NOVA));
            assert!(usuarios::conferir_senha(&b.conn, &id, "mudada-1200").is_ok());
            assert!(usuarios::conferir_senha(&b.conn, &id, CAIXA).is_err());
        }
        assert_eq!(ok(&mut s, "estado", json!({}))["usuario"]["gerente"], false);
        assert_eq!(entrar(&mut s, &id, "mudada-1200")["usuario"]["gerente"], false);
        entrar(&mut s, &ana, ANA);
        let l = ok(&mut s, "usuarios_listar", json!({"revisarCadastros":true}));
        let u = l.as_array().unwrap().iter().find(|u| u["id"] == id).unwrap();
        assert_eq!(u["cargoPendente"], true);
        assert_eq!(u["contasDeGerente"], 0);
    }
}

#[test]
fn senha_unica_promocao_pendente_nao_se_resolve_com_substituta() {
    let (mut s, _, _) = com_a_bia();
    let id = operador(&mut s, "Dora");
    let mut outro = outro_computador(&s);
    promover(&mut s, &id, "Dora", BIA);
    let conta = conta_de(&s, &id);
    usuarios::alterar(&outro.conn, &id, "Dora", true, Some("alterada-5454")).unwrap();
    trocar(&mut s.banco, &mut outro, false);
    assert_eq!(chamar(&mut s, "gerente_criar_substituta", pedido(&conta, "Dora", ANA))["ok"], false);
    assert!(!abre(&s.banco, &id, NOVA));
}

fn loja_de_arquivo() -> (Servico, std::path::PathBuf) {
    let pasta = std::env::temp_dir().join(crate::tempo::novo_id());
    std::fs::create_dir_all(&pasta).unwrap();
    let caminho = pasta.join("rustinho.db");
    let (s, _) = super::testes_saida::montar(Servico::abrir_para_teste(&caminho, false).unwrap());
    (s, pasta.join("backups"))
}

#[test]
fn senha_unica_juntar_caixas_exige_gerente_copia_e_escolha_da_taxa() {
    let (mut s, pasta) = loja_de_arquivo();
    let mut outro = outro_computador(&s);
    let a = operador(&mut s, "Maria");
    usuarios::definir_comissao(&s.banco.conn, &a, "3").unwrap();
    let b = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", NOVA, true).unwrap().id;
    usuarios::definir_comissao(&outro.conn, &b, "7").unwrap();
    trocar(&mut s.banco, &mut outro, false);
    let mut atrasado = outro_computador(&s);
    let pedido = json!({"id":a,"outro":b,"senha":ANA});
    let mut sem = pedido.clone();
    sem["senha"] = json!("");
    for comando in ["usuario_conferir_juncao", "usuario_juntar"] {
        assert_eq!(chamar(&mut s, comando, sem.clone())["ok"], false);
    }
    let previa = ok(&mut s, "usuario_conferir_juncao", pedido.clone());
    assert_eq!(previa["principal"], b);
    assert_eq!(previa["escolherTaxa"], true);
    assert_eq!(previa["escolherCargo"], false);
    let mut d = pedido.clone();
    d["conferencia"] = previa.clone();
    assert_eq!(erro(&mut s, "usuario_juntar", d.clone()).0, "taxaDe");
    d["taxaDe"] = json!(a);
    d["conferencia"]["principal"] = json!(a);
    assert_eq!(erro(&mut s, "usuario_juntar", d.clone()).0, "conferencia");
    d["conferencia"] = previa;
    assert!(crate::backup::listar(&pasta).is_empty());
    let r = ok(&mut s, "usuario_juntar", d.clone());
    assert_eq!(r["id"], b);
    assert!(!crate::backup::listar(&pasta).is_empty());
    assert_eq!(chamar(&mut s, "usuario_juntar", d)["ok"], false);
    trocar(&mut s.banco, &mut outro, true);
    usuarios::alterar(&atrasado.conn, &a, "Maria1", true, Some("senha-atrasada-3030")).unwrap();
    trocar(&mut outro, &mut atrasado, false);
    trocar(&mut s.banco, &mut atrasado, true);
    for banco in [&s.banco, &outro, &atrasado] {
        let u = usuarios::buscar(&banco.conn, &b).unwrap();
        assert!(u.ativo && !u.gerente);
        assert_eq!(u.comissao, usuarios::buscar(&banco.conn, &a).unwrap().comissao);
        // A que ela criou por último, ainda que no cadastro que já não aparece.
        assert!(usuarios::conferir_senha(&banco.conn, &b, "senha-atrasada-3030").is_ok());
        assert!(usuarios::conferir_senha(&banco.conn, &b, NOVA).is_err());
        for senha in [CAIXA, "senha-atrasada-3030"] {
            assert!(usuarios::conferir_senha(&banco.conn, &a, senha).is_err());
        }
        assert!(!usuarios::buscar(&banco.conn, &a).unwrap().ativo);
        assert!(!nomes(banco).iter().any(|(id, _)| *id == a));
    }
    assert_eq!(chamar(&mut s, "usuario_salvar", json!({"id":a,"nome":"Maria1","ativo":true}))["ok"], false);
}

#[test]
fn senha_unica_juntar_mostra_vendas_e_fechamento_sem_mudar_historico() {
    let (mut s, _) = loja_de_arquivo();
    let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
    let a = operador(&mut s, "Maria");
    usuarios::definir_comissao(&s.banco.conn, &a, "3").unwrap();
    let b = operador(&mut s, "Outra");
    usuarios::definir_comissao(&s.banco.conn, &b, "7").unwrap();
    s.banco.conn.execute("UPDATE usuario SET nome='Maria' WHERE id=?1", [&b]).unwrap();
    acertar_os_nomes(&s.banco);
    ok(
        &mut s,
        "gerente_salvar",
        json!({"acoes":{"configuracoes":false,"comissao":false,"financeiro":false},"gerentes":{},"senha":ANA}),
    );
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("5");
    let id = ok(&mut s, "produto_salvar", f)["id"].clone();
    ok(&mut s, "caixa_abrir", json!({"valor":"50"}));
    let mut total = 0;
    for pessoa in [&a, &b] {
        entrar(&mut s, pessoa, CAIXA);
        ok(
            &mut s,
            "venda_concluir",
            json!({"itens":[{"produtoId":id,"quantidade":"1"}],"tabela":1,
            "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
        );
        let v = ok(&mut s, "config_comissao_ler", json!({}));
        assert_eq!(v["totalItens"], 1);
        total += crate::numeros::ler_dinheiro(v["comissao"].as_str().unwrap()).unwrap().unwrap();
    }
    s.banco.conn.execute("INSERT INTO comissao_fechamento (id,usuario_id,de,ate,vendas,total_vendido,valor,criado_em,criado_por,dispositivo)
        VALUES ('f',?1,'2026-01-01','2026-01-31',1,100,1,'2026-02-01T00:00:00Z',?1,'x')",[&a]).unwrap();
    entrar(&mut s, &ana, ANA);
    let mut d = json!({"id":a,"outro":b,"senha":ANA,"taxaDe":a});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    ok(&mut s, "usuario_juntar", d);
    entrar(&mut s, &b, CAIXA);
    let v = ok(&mut s, "config_comissao_ler", json!({}));
    assert_eq!(v["totalItens"], 2);
    assert_eq!(v["comissao"], crate::numeros::escrever_dinheiro(total));
    assert_eq!(v["percentual"], "3");
    assert_eq!(v["fechamentos"].as_array().unwrap().len(), 1);
    let fin = ok(&mut s, "comissoes", json!({}));
    assert_eq!(fin["fechamentos"].as_array().unwrap().len(), 1);
    // Outro caixa só trouxe o segundo fechamento depois da junção.
    s.banco.conn.execute("INSERT INTO comissao_fechamento (id,usuario_id,de,ate,vendas,total_vendido,valor,criado_em,criado_por,dispositivo)
        VALUES ('f2',?1,'2026-01-01','2026-01-31',1,100,1,'2026-02-01T05:00:00Z',?1,'y')",[&a]).unwrap();
    crate::sync::verificar_depois(&s.banco.conn).unwrap();
    let avisos = |s: &mut Servico| {
        ok(s, "conflitos_listar", json!({}))
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v["tipo"] == "comissao_sobreposta")
            .count()
    };
    assert_eq!(avisos(&mut s), 1);
    entrar(&mut s, &ana, ANA);
    let outra = operador(&mut s, "Outra pessoa");
    entrar(&mut s, &outra, CAIXA);
    assert_eq!(avisos(&mut s), 0);
    entrar(&mut s, &b, CAIXA);
    assert_eq!(avisos(&mut s), 1);
    assert_eq!(
        s.banco
            .conn
            .query_row("SELECT COUNT(*) FROM venda WHERE vendedor_id=?1", [&a], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn senha_unica_fechamento_de_outro_caixa_chega_depois_da_juncao() {
    let (mut s, _) = loja_de_arquivo();
    let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
    let a = operador(&mut s, "Maria");
    let b = operador(&mut s, "Outra");
    let terceira = operador(&mut s, "Terceira");
    usuarios::definir_comissao(&s.banco.conn, &a, "5").unwrap();
    s.banco.conn.execute("UPDATE usuario SET nome='Maria' WHERE id=?1", [&b]).unwrap();
    acertar_os_nomes(&s.banco);
    ok(
        &mut s,
        "gerente_salvar",
        json!({"acoes":{"configuracoes":false,"comissao":false,"financeiro":false},"gerentes":{},"senha":ANA}),
    );
    let mut ficha = ok(&mut s, "produto_novo", json!({}));
    ficha["nome"] = json!("Filtro");
    ficha["custo"] = json!("40");
    ficha["estoqueInicial"] = json!("5");
    let id = ok(&mut s, "produto_salvar", ficha)["id"].clone();
    ok(&mut s, "caixa_abrir", json!({"valor":"50"}));
    entrar(&mut s, &a, CAIXA);
    ok(
        &mut s,
        "venda_concluir",
        json!({"itens":[{"produtoId":id,"quantidade":"1"}],"tabela":1,
            "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
    );
    // O período precisa ter acabado. Só recuamos a data da venda fictícia.
    s.banco.conn.execute("UPDATE venda SET criado_em=?1", [crate::tempo::dias_atras(1)]).unwrap();
    let ontem: String = s
        .banco
        .conn
        .query_row("SELECT strftime('%d/%m/%Y',criado_em,'localtime') FROM venda", [], |r| r.get(0))
        .unwrap();
    let periodo = json!({"usuarioId":a,"de":ontem,"ate":ontem,"vencimento":""});
    let consulta = json!({"de":ontem,"ate":ontem});
    let mut outro = Servico::com_banco_para_teste(outro_computador(&s));
    // Em ambos os caixas a pessoa fecha a própria comissão pelo Financeiro liberado.
    entrar(&mut outro, &a, CAIXA);
    for caixa in [&mut s, &mut outro] {
        ok(caixa, "comissao_fechar", periodo.clone());
    }
    entrar(&mut s, &ana, ANA);
    let mut d = json!({"id":a,"outro":b,"senha":ANA,"taxaDe":a});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    ok(&mut s, "usuario_juntar", d);
    entrar(&mut s, &b, CAIXA);
    let inicial = ok(&mut s, "config_comissao_ler", consulta.clone());
    assert_eq!(inicial["fechamentos"].as_array().unwrap().len(), 1);
    trocar(&mut s.banco, &mut outro.banco, false);
    trocar(&mut outro.banco, &mut s.banco, true);
    for caixa in [&mut s, &mut outro] {
        crate::sync::verificar_depois(&caixa.banco.conn).unwrap();
        for (pessoa, n) in [(&b, 2), (&terceira, 0)] {
            entrar(caixa, pessoa, CAIXA);
            let v = ok(caixa, "config_comissao_ler", consulta.clone());
            assert_eq!(v["fechamentos"].as_array().unwrap().len(), n);
            let f = ok(caixa, "comissoes", consulta.clone());
            assert_eq!(f["fechamentos"].as_array().unwrap().len(), n);
            let avisos = ok(caixa, "conflitos_listar", json!({}));
            let sobrepostas = avisos.as_array().unwrap().iter().filter(|v| v["tipo"] == "comissao_sobreposta");
            assert_eq!(sobrepostas.count(), usize::from(n > 0));
        }
    }
}

#[test]
fn mor02_filas_nova_selecao_nao_segue_vinculo_concorrente() {
    selecao_concorrente("depois.xml", 2);
}

#[test]
fn mor02_filas_escolha_explicita_do_mesmo_caminho() {
    selecao_concorrente("antes.xml", 1);
}

fn selecao_concorrente(caminho: &str, quantidade: usize) {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let c = operador(&mut s, "Joana");
    entrar(&mut s, &a, CAIXA);
    ok(&mut s, "compras_espera_guardar", json!({"caminhos":["antes.xml"]}));
    entrar(&mut s, &b, CAIXA);
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
    ok(&mut s, "compras_espera_guardar", json!({"caminhos":[caminho]}));
    assert_eq!(ok(&mut s, "compras_espera", json!({}))["arquivos"].as_array().unwrap().len(), quantidade);
    // Reproduzir só a nova projeção do vínculo após receber outra decisão.
    assert_eq!(s.banco.conn.execute("UPDATE usuario_vinculo SET principal=?1 WHERE anterior=?2", [&c, &a]).unwrap(), 1);
    let lista = ok(&mut s, "compras_espera", json!({}));
    assert_eq!(lista["arquivos"][0]["caminho"], caminho);
    assert_eq!(lista["arquivos"].as_array().unwrap().len(), 1);
    entrar(&mut s, &c, CAIXA);
    let lista = ok(&mut s, "compras_espera", json!({}));
    assert_eq!(lista["arquivos"][0]["caminho"], "antes.xml");
    assert_eq!(lista["arquivos"].as_array().unwrap().len(), 1);
}

#[test]
fn mor02_filas_da_mesma_pessoa_preservadas_na_juncao() {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let outro = operador(&mut s, "Joana");
    for (id, arquivo) in [(&a, "um.xml"), (&b, "dois.xml")] {
        entrar(&mut s, id, CAIXA);
        let r = chamar(&mut s, "compra_importar", json!({"caminhos":[arquivo],"guardarEspera":true}));
        assert_eq!(r["campo"], "requisito:loja.cnpj");
        assert_eq!(ok(&mut s, "compras_espera", json!({}))["arquivos"].as_array().unwrap().len(), 1);
    }
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
    let fila = ok(&mut s, "compras_espera", json!({}));
    assert_eq!(fila["arquivos"].as_array().unwrap().len(), 2, "as duas filas precisam estar acessíveis");
    let fila = ok(&mut s, "compras_espera_tirar", json!({"arquivos":["um.xml"]}));
    assert_eq!(fila["arquivos"].as_array().unwrap().len(), 1);
    assert_eq!(fila["arquivos"][0]["caminho"], "dois.xml");
    entrar(&mut s, &outro, CAIXA);
    assert_eq!(ok(&mut s, "compras_espera", json!({}))["arquivos"], json!([]));
}

#[test]
fn mor05_motivo_escrito_antes_da_juncao_volta_com_o_rascunho() {
    motivo_herdado(true);
}

#[test]
fn mor05_motivo_do_rascunho_herdado_pode_ser_guardado() {
    motivo_herdado(false);
}

fn motivo_herdado(antes: bool) {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let outra = operador(&mut s, "Joana");
    entrar(&mut s, &a, CAIXA);
    let ficha = json!({"tipo":"peca","titulo":"Farol","estado":{"nome":"Farol"},"anotar":true});
    let id = ok(&mut s, "trabalho_guardar", ficha)["id"].clone();
    let motivo = |s: &mut Servico| {
        let lista = ok(s, "trabalho_listar", json!({}));
        let linha = lista["meus"].as_array().unwrap().iter().find(|r| r["id"] == id).unwrap();
        linha["motivoDescarte"].clone()
    };
    if antes {
        ok(&mut s, "trabalho_motivo_guardar", json!({"id":id,"motivo":"Falta conferir"}));
    }
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
    entrar(&mut s, &b, CAIXA);
    assert_eq!(motivo(&mut s), if antes { "Falta conferir" } else { "" });
    let novo = json!({"id":id,"motivo":"Conferido hoje"});
    ok(&mut s, "trabalho_motivo_guardar", novo.clone());
    entrar(&mut s, &outra, CAIXA);
    assert_eq!(chamar(&mut s, "trabalho_motivo_guardar", novo.clone())["ok"], false);
    assert!(!ok(&mut s, "trabalho_listar", json!({})).to_string().contains("Conferido hoje"));
    entrar(&mut s, &b, CAIXA);
    assert_eq!(motivo(&mut s), "Conferido hoje");
    ok(&mut s, "trabalho_motivo_guardar", json!({"id":id,"motivo":"  "}));
    assert_eq!(motivo(&mut s), "", "o motivo anterior não reaparece ao limpar o campo");
    ok(&mut s, "trabalho_motivo_guardar", novo);
    assert_eq!(
        s.banco.conn.execute("UPDATE usuario_vinculo SET principal=?1 WHERE anterior=?2", [&outra, &a]).unwrap(),
        1
    );
    entrar(&mut s, &outra, CAIXA);
    assert_eq!(motivo(&mut s), if antes { "Falta conferir" } else { "" }, "a edição de B continua particular");
}

#[test]
fn senha_unica_juncao_rascunhos_continuam_com_mesma_pessoa() {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let outro = operador(&mut s, "Joana");
    let guardar = |id: &str, nome: &str| json!({"tipo":"peca","titulo":nome,"id":id,"alvoId":"","estado":{"nome":nome},"percurso":[]});
    entrar(&mut s, &a, CAIXA);
    let r = ok(&mut s, "trabalho_guardar", guardar("", "Lanterna"));
    let id = r["id"].as_str().unwrap();
    entrar(&mut s, &b, CAIXA);
    let propria = ok(&mut s, "trabalho_guardar", guardar("", "Farol"));
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
    let lista = ok(&mut s, "trabalho_listar", json!({})).to_string();
    assert!(lista.contains(id) && lista.contains(propria["id"].as_str().unwrap()));
    assert_eq!(ok(&mut s, "trabalho_abrir", json!({"id":id}))["estado"]["nome"], "Lanterna");
    assert_eq!(ok(&mut s, "trabalho_guardar", guardar(id, "Lanterna azul"))["id"], id);
    entrar(&mut s, &outro, CAIXA);
    assert_eq!(chamar(&mut s, "trabalho_abrir", json!({"id":id}))["ok"], false);
    entrar(&mut s, &ana, ANA);
    assert!(!ok(&mut s, "trabalho_listar", json!({})).to_string().contains(id));
}

#[test]
fn senha_unica_juncao_conclui_variacao_herdada() {
    concluir_herdado("peca");
}

#[test]
fn senha_unica_juncao_conclui_venda_herdada() {
    concluir_herdado("venda");
}

fn concluir_herdado(tipo: &str) {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let outro = operador(&mut s, "Joana");
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Luva");
    f["custo"] = json!("10");
    f["estoqueInicial"] = json!("5");
    let id = ok(&mut s, "produto_salvar", f)["id"].clone();
    ok(&mut s, "caixa_abrir", json!({"valor":"50"}));
    entrar(&mut s, &a, CAIXA);
    let (comando, mut pedido) = if tipo == "peca" {
        ("produto_variacao_criar", json!({"id":id,"atual":"P","nova":"M","comissao":"","comissaoOrigem":""}))
    } else {
        (
            "venda_concluir",
            json!({"itens":[{"produtoId":id,"quantidade":"1"}],"tabela":1,
            "pagamentos":[{"forma":"dinheiro","valor":"100"}]}),
        )
    };
    let r = ok(
        &mut s,
        "trabalho_guardar",
        json!({"tipo":tipo,"titulo":"Luva","chaveOperacao":"teste-016",
        "estado":pedido,"alvoId":if tipo=="peca" {id.as_str().unwrap()} else {""}}),
    );
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
    pedido["chaveOperacao"] = json!("teste-016");
    pedido["trabalhoId"] = r["id"].clone();
    entrar(&mut s, &outro, CAIXA);
    assert_eq!(chamar(&mut s, comando, pedido.clone())["ok"], false);
    entrar(&mut s, &b, CAIXA);
    ok(&mut s, "trabalho_abrir", json!({"id":r["id"]}));
    let v = ok(&mut s, comando, pedido);
    assert!(s
        .banco
        .conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM trabalho_conclusao WHERE trabalho_id=?1
        AND operador_id=?2 AND documento_id=?3 AND comando=?4)",
            rusqlite::params![r["id"].as_str(), b, v["id"].as_str(), comando],
            |l| l.get::<_, bool>(0)
        )
        .unwrap());
}

#[test]
fn senha_unica_juncao_saida_prevalece_sobre_retirada_antiga() {
    let (mut s, ana, a) = com_a_bia();
    let b = operador(&mut s, "Bia2");
    promover(&mut s, &b, "Bia2", NOVA);
    let mut outro = outro_computador(&s);
    let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let tx = s.banco.conn.transaction().unwrap();
    acao::retirar_gerencia(&tx, &autor, &a, true, false).unwrap();
    acao::retirar_gerencia(&tx, &autor, &b, false, false).unwrap();
    acao::vincular_usuarios(&tx, &autor, &a, &b, Default::default()).unwrap();
    tx.commit().unwrap();
    let mut bia = acao::abrir(&outro.conn, BIA, Quem::SoDoUsuario(&a)).unwrap();
    // A cadeia do outro caixa já é maior do que a do autor da retirada antiga.
    for i in 0..7 {
        let senha = format!("outra-4567-{i}");
        acao::trocar_senha(&outro.conn, &bia, &senha).unwrap();
        bia = acao::abrir(&outro.conn, &senha, Quem::SoDoUsuario(&a)).unwrap();
    }
    let pedido = acao::conferir_saida(&outro.conn, &bia, acao::PedidoDeSaida::SairDaLoja, None).unwrap();
    let tx = outro.conn.transaction().unwrap();
    acao::concluir_saida(&tx, &bia, &pedido).unwrap().unwrap();
    tx.commit().unwrap();
    trocar(&mut s.banco, &mut outro, true);
    for banco in [&s.banco, &outro] {
        assert!(abre(banco, &ana, ANA));
        for id in [&a, &b] {
            assert!(!usuarios::buscar(&banco.conn, id).unwrap().ativo);
        }
    }
}

#[test]
fn senha_unica_juncao_saida_voluntaria_antes_de_receber_vinculo() {
    for sair in [true, false] {
        let (mut s, ana, a) = com_a_bia();
        let b = operador(&mut s, "Bia2");
        promover(&mut s, &b, "Bia2", NOVA);
        let mut outro = outro_computador(&s);
        let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        let tx = s.banco.conn.transaction().unwrap();
        acao::retirar_gerencia(&tx, &autor, &a, true, false).unwrap();
        acao::vincular_usuarios(&tx, &autor, &a, &b, Default::default()).unwrap();
        tx.commit().unwrap();
        let bia = acao::abrir(&outro.conn, BIA, Quem::SoDoUsuario(&a)).unwrap();
        let acao = if sair { acao::PedidoDeSaida::SairDaLoja } else { acao::PedidoDeSaida::DeixarDeSerGerente };
        let pedido = acao::conferir_saida(&outro.conn, &bia, acao, None).unwrap();
        let tx = outro.conn.transaction().unwrap();
        acao::concluir_saida(&tx, &bia, &pedido).unwrap().unwrap();
        tx.commit().unwrap();
        trocar(&mut s.banco, &mut outro, sair);
        for banco in [&s.banco, &outro] {
            assert!(!abre(banco, &a, BIA));
            assert!(!abre(banco, &b, NOVA));
            let u = usuarios::buscar(&banco.conn, &b).unwrap();
            assert!(!u.gerente);
            assert_eq!(u.ativo, !sair);
            if !sair {
                assert!(acao::senha_de_caixa_confere(&banco.conn, &b, NOVA).unwrap());
                assert!(!acao::senha_de_caixa_confere(&banco.conn, &b, BIA).unwrap());
            }
            assert!(abre(banco, &ana, ANA));
        }
    }
}

#[test]
fn senha_unica_juncoes_inversas_convergem_mesmo_com_senhas_desconectadas() {
    let (mut s, ana) = super::testes_saida::loja();
    let a = operador(&mut s, "Maria1");
    let b = operador(&mut s, "Maria2");
    let mut outro = outro_computador(&s);
    for (banco, anterior, principal) in [(&s.banco, &a, &b), (&outro, &b, &a)] {
        let u = usuarios::buscar(&banco.conn, principal).unwrap();
        usuarios::alterar(&banco.conn, principal, &u.nome, true, Some(NOVA)).unwrap();
        let autor = acao::abrir(&banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::vincular_usuarios(&banco.conn, &autor, anterior, principal, Default::default()).unwrap();
    }
    trocar(&mut s.banco, &mut outro, true);
    assert_eq!(nomes(&s.banco), nomes(&outro));
    for banco in [&s.banco, &outro] {
        let visiveis = usuarios::listar(&banco.conn, true).unwrap();
        assert_eq!(visiveis.len(), 2);
        assert!(visiveis.iter().any(|u| u.id == ana && u.gerente));
    }
}

/// Num caixa, a Ana junta os dois cadastros de caixa da Maria. No outro, sem rede, promove um deles. A junção não escolheu
/// cargo nenhum: a promoção vale. Só fica por confirmar se, no primeiro, a Maria também ganhou uma senha de caixa nova.
#[test]
fn senha_unica_juncao_e_promocao_sem_rede() {
    const OUTRA: &str = "senha-outra-4040";
    for com_senha_nova in [false, true] {
        let (mut s, ana) = super::testes_saida::loja();
        let a = operador(&mut s, "Maria1");
        let b = operador(&mut s, "Maria2");
        let mut outro = outro_computador(&s);
        if com_senha_nova {
            usuarios::alterar(&s.banco.conn, &b, "Maria2", true, Some(OUTRA)).unwrap();
        }
        let autor = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::vincular_usuarios(&s.banco.conn, &autor, &a, &b, Default::default()).unwrap();
        let de_fora = acao::abrir(&outro.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
        acao::criar_conta(&outro.conn, &de_fora, &b, NOVA).unwrap();
        trocar(&mut s.banco, &mut outro, false);
        let lista = ok(&mut s, "usuarios_listar", json!({"revisarCadastros":true}));
        let pendente = lista.as_array().unwrap().iter().any(|u| u["id"] == b && u["cargoPendente"] == true);
        assert_eq!(pendente, com_senha_nova);
        for banco in [&s.banco, &outro] {
            assert_eq!(abre(banco, &b, NOVA), !com_senha_nova);
            assert_eq!(usuarios::conferir_senha(&banco.conn, &b, OUTRA).is_ok(), com_senha_nova);
            assert!(!usuarios::buscar(&banco.conn, &a).unwrap().ativo);
        }
        if !com_senha_nova {
            continue;
        }
        ok(&mut s, "usuario_confirmar_gerencia", json!({"id":b,"senha":ANA,"senhaCaixa":OUTRA}));
        trocar(&mut s.banco, &mut outro, true);
        for banco in [&s.banco, &outro] {
            assert!(abre(banco, &b, OUTRA));
            assert!(!abre(banco, &b, NOVA));
        }
    }
}

#[test]
fn senha_unica_juntar_unico_gerente_confirma_seu_cadastro_mais_novo() {
    let (mut s, _) = loja_de_arquivo();
    let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
    let mut outro = outro_computador(&s);
    let caixa = operador(&mut s, "Outro");
    s.banco.conn.execute("UPDATE usuario SET nome='Ana' WHERE id=?1", [&caixa]).unwrap();
    acertar_os_nomes(&s.banco);
    let mut d = json!({"id":ana,"outro":caixa,"senha":ANA,"senhaCaixa":CAIXA});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    assert_eq!(d["conferencia"]["principal"], caixa);
    d["cargo"] = json!("caixa");
    assert_eq!(chamar(&mut s, "usuario_juntar", d.clone())["ok"], false);
    assert!(abre(&s.banco, &ana, ANA));
    d["cargo"] = json!("gerente");
    ok(&mut s, "usuario_juntar", d);
    trocar(&mut s.banco, &mut outro, false);
    for banco in [&s.banco, &outro] {
        assert!(!abre(banco, &ana, ANA));
        assert!(abre(banco, &caixa, CAIXA));
        assert_eq!(usuarios::listar(&banco.conn, true).unwrap().len(), 1);
    }
    assert_eq!(entrar(&mut s, &caixa, CAIXA)["usuario"]["gerente"], true);
}

#[test]
fn senha_unica_juntar_restaurar_taxa_na_reconexao() {
    conferir_taxa_na_reconexao(false);
}

#[test]
fn senha_unica_juntar_restaurar_taxa_igual_a_da_copia_na_reconexao() {
    conferir_taxa_na_reconexao(true);
}

fn conferir_taxa_na_reconexao(igual: bool) {
    let _vez = crate::backup::testes::um_por_vez();
    let (mut s, _) = loja_de_arquivo();
    let caminho = s.banco.caminho.clone().unwrap();
    let a = operador(&mut s, "Dora");
    usuarios::definir_comissao(&s.banco.conn, &a, "3").unwrap();
    let b = operador(&mut s, "Outra");
    s.banco.conn.execute("UPDATE usuario SET nome='Dora' WHERE id=?1", [&b]).unwrap();
    acertar_os_nomes(&s.banco);
    if igual {
        usuarios::definir_comissao(&s.banco.conn, &b, "3").unwrap();
    }
    let copia = crate::backup::fazer(&caminho, false).unwrap().arquivo;
    let mut lento = outro_computador(&s);
    for taxa in ["4", "5", "6"] {
        usuarios::definir_comissao(&lento.conn, &b, taxa).unwrap();
        usuarios::definir_comissao(&s.banco.conn, &b, taxa).unwrap();
    }
    let mut d = json!({"id":a,"outro":b,"senha":ANA,"taxaDe":a});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    ok(&mut s, "usuario_juntar", d);
    let mut controle = outro_computador(&s);
    let mut referencia = outro_computador(&s);
    // Sem restauração, a sequência menor de edições perderia.
    rusqlite::backup::Backup::new(&lento.conn, &mut referencia.conn)
        .unwrap()
        .run_to_completion(1000, std::time::Duration::ZERO, None)
        .unwrap();
    trocar(&mut controle, &mut referencia, true);
    assert_eq!(usuarios::buscar(&controle.conn, &b).unwrap().comissao, "3");
    crate::backup::restaurar(&mut s.banco.conn, Some(&caminho), &copia, false, ANA).unwrap();
    drop(s);
    let mut reaberto = Banco::abrir(&caminho).unwrap();
    assert_eq!(usuarios::buscar(&reaberto.conn, &b).unwrap().comissao, "3");
    trocar(&mut reaberto, &mut lento, true);
    for banco in [&reaberto, &lento] {
        assert_eq!(usuarios::buscar(&banco.conn, &b).unwrap().comissao, "3");
    }
}

#[test]
fn senha_unica_juntar_restaurar_sem_nenhum_dos_dois() {
    restaurar_antes_do_gerente(true);
}

#[test]
fn senha_unica_juntar_restaurar_sem_o_gerente_atual() {
    restaurar_antes_do_gerente(false);
}

fn restaurar_antes_do_gerente(juntar: bool) {
    let _vez = crate::backup::testes::um_por_vez();
    let (mut s, _) = loja_de_arquivo();
    let caminho = s.banco.caminho.clone().unwrap();
    let copia = crate::backup::fazer(&caminho, false).unwrap().arquivo;
    let a = operador(&mut s, "Bia");
    promover(&mut s, &a, "Bia", BIA);
    let b = operador(&mut s, "Outra");
    ok(&mut s, "conta_sair_da_loja", json!({"senha":ANA}));
    entrar(&mut s, &a, BIA);
    let (principal, senha) = if juntar {
        s.banco.conn.execute("UPDATE usuario SET nome='Bia' WHERE id=?1", [&b]).unwrap();
        acertar_os_nomes(&s.banco);
        let mut d = json!({"id":a,"outro":b,"senha":BIA,"senhaCaixa":CAIXA,"cargo":"gerente"});
        d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
        ok(&mut s, "usuario_juntar", d);
        (b, CAIXA)
    } else {
        (a, BIA)
    };
    crate::backup::restaurar(&mut s.banco.conn, Some(&caminho), &copia, false, senha).unwrap();
    drop(s);
    let reaberto = Banco::abrir(&caminho).unwrap();
    assert!(abre(&reaberto, &principal, senha));
    let lista = usuarios::listar(&reaberto.conn, true).unwrap();
    assert!(lista.iter().any(|u| u.id == principal && u.ativo && u.gerente));
    assert!(!lista.iter().any(|u| u.id != principal && u.ativo));
}

#[test]
fn senha_unica_juntar_restaurar_quando_o_cadastro_mais_novo_nao_existia() {
    let _vez = crate::backup::testes::um_por_vez();
    let (mut s, _) = loja_de_arquivo();
    let caminho = s.banco.caminho.clone().unwrap();
    let a = operador(&mut s, "Dora");
    let copia = crate::backup::fazer(&caminho, false).unwrap().arquivo;
    let b = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, "Outra", NOVA, true).unwrap().id;
    s.banco.conn.execute("UPDATE usuario SET nome='Dora' WHERE id=?1", [&b]).unwrap();
    acertar_os_nomes(&s.banco);
    let mut d = json!({"id":a,"outro":b,"senha":ANA});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    ok(&mut s, "usuario_juntar", d);
    crate::backup::restaurar(&mut s.banco.conn, Some(&caminho), &copia, false, ANA).unwrap();
    drop(s);
    let reaberto = Banco::abrir(&caminho).unwrap();
    assert!(!usuarios::buscar(&reaberto.conn, &a).unwrap().ativo);
    assert!(usuarios::conferir_senha(&reaberto.conn, &b, NOVA).is_ok());
    assert_eq!(nomes(&reaberto).len(), 2);
}

#[test]
fn senha_unica_juntar_restaurar_a_copia_de_antes_nao_reabre_conta_nem_perde_taxa() {
    let _vez = crate::backup::testes::um_por_vez();
    let (mut s, pasta) = loja_de_arquivo();
    let caminho = s.banco.caminho.clone().unwrap();
    let a = operador(&mut s, "Dora");
    usuarios::definir_comissao(&s.banco.conn, &a, "3").unwrap();
    let b = operador(&mut s, "Outra");
    s.banco.conn.execute("UPDATE usuario SET nome='Dora' WHERE id=?1", [&b]).unwrap();
    usuarios::definir_comissao(&s.banco.conn, &b, "7").unwrap();
    acertar_os_nomes(&s.banco);
    let mut d = json!({"id":a,"outro":b,"senha":ANA,"taxaDe":a});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    ok(&mut s, "usuario_juntar", d);
    let copias = crate::backup::listar(&pasta);
    let copia = copias.iter().find(|x| x.antes && x.tem_senha).unwrap();
    crate::backup::restaurar(&mut s.banco.conn, Some(&caminho), &copia.caminho, false, ANA).unwrap();
    drop(s);
    let reaberto = Banco::abrir(&caminho).unwrap();
    assert!(!usuarios::buscar(&reaberto.conn, &a).unwrap().ativo);
    let unica = usuarios::buscar(&reaberto.conn, &b).unwrap();
    assert!(unica.ativo && !unica.gerente);
    assert_eq!(unica.comissao, "3");
    assert_eq!(nomes(&reaberto).len(), 2);
}

#[test]
fn senha_unica_juntar_sem_backup_preserva_os_dois() {
    let (mut s, _) = super::testes_saida::loja();
    let mut outro = outro_computador(&s);
    let a = operador(&mut s, "Maria");
    let b = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", NOVA, true).unwrap().id;
    trocar(&mut s.banco, &mut outro, false);
    let mut d = json!({"id":a,"outro":b,"senha":ANA});
    d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
    let e = erro(&mut s, "usuario_juntar", d);
    assert!(e.1.contains("Backup") || e.1.contains("cópia"));
    assert!(usuarios::conferir_senha(&s.banco.conn, &a, CAIXA).is_ok());
    assert!(usuarios::conferir_senha(&s.banco.conn, &b, NOVA).is_ok());
}

#[test]
fn senha_unica_juntar_gerente_e_caixa_confirma_cargo_e_senha_recente() {
    for gerente in [true, false] {
        let (mut s, _) = loja_de_arquivo();
        let mut outro = outro_computador(&s);
        let a = operador(&mut s, "Maria");
        promover(&mut s, &a, "Maria", BIA);
        let b = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", NOVA, true).unwrap().id;
        trocar(&mut s.banco, &mut outro, gerente);
        let mut d = json!({"id":a,"outro":b,"senha":ANA});
        d["conferencia"] = ok(&mut s, "usuario_conferir_juncao", d.clone());
        assert_eq!(d["conferencia"]["principal"], b);
        assert_eq!(d["conferencia"]["escolherCargo"], true);
        assert_eq!(erro(&mut s, "usuario_juntar", d.clone()).0, "cargo");
        d["cargo"] = json!(if gerente { "gerente" } else { "caixa" });
        if gerente {
            for senha in ["", BIA] {
                d["senhaCaixa"] = json!(senha);
                assert_eq!(erro(&mut s, "usuario_juntar", d.clone()).0, "senhaCaixa");
                assert!(abre(&s.banco, &a, BIA));
            }
            d["senhaCaixa"] = json!(NOVA);
        }
        ok(&mut s, "usuario_juntar", d.clone());
        trocar(&mut s.banco, &mut outro, !gerente);
        for banco in [&s.banco, &outro] {
            assert!(!abre(banco, &a, BIA));
            assert!(!abre(banco, &b, BIA));
            assert_eq!(abre(banco, &b, NOVA), gerente);
            if !gerente {
                assert!(usuarios::conferir_senha(&banco.conn, &b, NOVA).is_ok());
            }
            assert!(!usuarios::buscar(&banco.conn, &a).unwrap().ativo);
        }
    }
}

#[test]
fn senha_unica_dois_caixas_recuperam_e_depois_rebaixam_o_mesmo_gerente() {
    let (mut s, _, bia) = com_a_bia();
    let mut outro = outro_computador(&s);
    let primeira = acao::abrir(&outro.conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
    acao::trocar_senha(&outro.conn, &primeira, "vitrine-341").unwrap();
    trocar(&mut s.banco, &mut outro, false);
    for b in [&s.banco, &outro] {
        assert!(!abre(b, &bia, BIA));
        assert!(abre(b, &bia, "vitrine-341"));
    }
    assert_eq!(substituir(&mut s, &bia, "Bia"), bia);
    trocar(&mut s.banco, &mut outro, true);
    for b in [&s.banco, &outro] {
        assert!(!abre(b, &bia, "vitrine-341"));
        assert!(abre(b, &bia, NOVA));
    }
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia, "destino":"caixa", "senha":ANA}));
    trocar(&mut s.banco, &mut outro, false);
    // CaixaPorRetirada confere a senha da conta preservada no login.
    // Não há um segundo resumo de senha de operador no cadastro.
    let mut segundo = Servico::com_banco_para_teste(outro);
    for caixa in [&mut s, &mut segundo] {
        assert!(!abre(&caixa.banco, &bia, NOVA));
        assert_eq!(chamar(caixa, "entrar", json!({"id":bia,"senha":"vitrine-341"}))["ok"], false);
        assert_eq!(entrar(caixa, &bia, NOVA)["usuario"]["gerente"], false);
        assert!(!usuarios::buscar(&caixa.banco.conn, &bia).unwrap().gerente);
    }
}

#[test]
fn senha_unica_mesmo_nome_dois_caixas_sem_rede() {
    let (mut s, _, _) = com_a_bia();
    let mut outro = outro_computador(&s);
    let a = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, "Maria", "primeira-443", true).unwrap().id;
    let b = usuarios::criar(&outro.conn, &outro.dispositivo, "Maria", "segunda-272", true).unwrap().id;
    trocar(&mut s.banco, &mut outro, false);
    for banco in [&s.banco, &outro] {
        assert_eq!([nome_de(banco, &a), nome_de(banco, &b)], ["Maria1", "Maria2"]);
        for (id, propria, outra) in [(&a, "primeira-443", "segunda-272"), (&b, "segunda-272", "primeira-443")] {
            assert!(usuarios::conferir_senha(&banco.conn, id, propria).is_ok());
            assert!(usuarios::conferir_senha(&banco.conn, id, outra).is_err());
        }
    }
}

#[test]
fn senha_unica_nomes_repetidos_na_reconexao_pedem_gerente() {
    let (mut s, _, bia) = com_a_bia();
    let outro = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, "Outra", "caixa-1122", true).unwrap().id;
    s.banco.conn.execute("UPDATE usuario SET nome='BÍA' WHERE id=?1", [&outro]).unwrap();
    assert_eq!(acertar_os_nomes(&s.banco), 2);
    let comum = ok(&mut s, "usuarios_listar", json!({}));
    assert!(comum.as_array().unwrap().iter().all(|u| u.get("possiveisDuplicatas").is_none()));
    let listar = json!({"revisarCadastros":true});
    let lista = ok(&mut s, "usuarios_listar", listar.clone());
    let da_bia = lista.as_array().unwrap().iter().find(|u| u["id"] == bia).unwrap();
    assert_eq!(da_bia["possiveisDuplicatas"][0]["id"], outro);
    assert_eq!(da_bia["possiveisDuplicatas"][0]["gerente"], false);
    assert_eq!(da_bia["gerente"], true);
    assert!(da_bia["possiveisDuplicatas"][0].get("comissao").is_none());
    entrar(&mut s, &outro, "caixa-1122");
    let sem = ok(&mut s, "usuarios_listar", listar.clone());
    assert!(sem.as_array().unwrap().iter().all(|u| u.get("possiveisDuplicatas").is_none()));
    ok(&mut s, "gerente_liberar", json!({"acao":"usuarios","senha":ANA}));
    assert_eq!(
        ok(&mut s, "usuarios_listar", listar).as_array().unwrap().iter().find(|u| u["id"] == bia).unwrap()
            ["possiveisDuplicatas"][0]["id"],
        outro
    );
}

#[test]
fn senha_unica_recuperada_nao_retorna_ao_virar_caixa() {
    let (mut s, _, bia) = com_a_bia();
    let mut outro = outro_computador(&s);
    substituir(&mut s, &bia, "Bia");
    // Sem a notícia da recuperação, o outro caixa mudou a senha da conta extinta.
    let antiga = acao::abrir(&outro.conn, BIA, Quem::SoDoUsuario(&bia)).unwrap();
    acao::trocar_senha(&outro.conn, &antiga, "anterior-4455").unwrap();
    trocar(&mut s.banco, &mut outro, true);
    assert!(!abre(&s.banco, &bia, "anterior-4455"));
    assert!(abre(&s.banco, &bia, NOVA));
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia, "destino":"caixa", "senha":ANA}));
    assert_eq!(chamar(&mut s, "entrar", json!({"id":bia,"senha":"anterior-4455"}))["ok"], false);
    assert_eq!(entrar(&mut s, &bia, NOVA)["usuario"]["gerente"], false);
}

#[test]
fn senha_unica_retirada_vale_para_promocao_desconectada() {
    let (mut s, ana, bia) = com_a_bia();
    let mut outro = outro_computador(&s);
    ok(&mut s, "usuario_retirar_gerencia", json!({"id":bia,"destino":"excluir","senha":ANA}));
    let autora = acao::abrir(&outro.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&outro.conn, &autora, &bia, NOVA);
    trocar(&mut s.banco, &mut outro, true);
    for b in [&s.banco, &outro] {
        assert!(!abre(b, &bia, NOVA));
        assert!(!usuarios::buscar(&b.conn, &bia).unwrap().ativo);
    }
}

#[test]
fn senha_unica_promocao_desconectada_da_saida() {
    let (mut s, ana, bia) = com_a_bia();
    let mut outro = outro_computador(&s);
    entrar(&mut s, &bia, BIA);
    ok(&mut s, "conta_sair_da_loja", json!({"senha":BIA}));
    let autora = acao::abrir(&outro.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    acao::segunda_conta(&outro.conn, &autora, &bia, NOVA);
    trocar(&mut s.banco, &mut outro, false);
    for b in [&s.banco, &outro] {
        assert!(!abre(b, &bia, NOVA), "uma criação sem conhecer a saída não é uma nova promoção");
        assert!(!usuarios::buscar(&b.conn, &bia).unwrap().ativo);
    }
}

#[test]
fn senha_unica_substituir_preserva_identificador_e_historico() {
    let (mut s, _, bia) = com_a_bia();
    let antes = usuarios::quantidade(&s.banco.conn).unwrap();
    let conta = conta_de(&s, &bia);
    s.banco.conn.execute("UPDATE usuario SET comissao=35 WHERE id=?1", [&bia]).unwrap();
    let nova = substituir(&mut s, &bia, "Bia");
    assert_eq!(nova, bia);
    assert_eq!(usuarios::quantidade(&s.banco.conn).unwrap(), antes);
    assert!(!abre(&s.banco, &bia, BIA));
    assert!(abre(&s.banco, &bia, NOVA));
    let e = estado(&s);
    assert!(!e.conta_ativa(&conta));
    assert!(e.conta(&conta).is_some());
    assert_eq!(usuarios::buscar(&s.banco.conn, &bia).unwrap().comissao, "0,35");
}

/// Recuperar o acesso não muda a ficha. Um clique repetido não cria outra credencial.
#[test]
fn o_acesso_novo_mantem_ficha_e_historico() {
    let (mut s, ana, bia) = com_a_bia();
    s.banco.conn.execute("UPDATE usuario SET comissao = 35 WHERE id = ?1", [&bia]).unwrap();
    let linha = |s: &Servico| -> (bool, bool, String, i64) {
        let sql = "SELECT gerente, ativo, senha_hash, comissao FROM usuario WHERE id = ?1";
        s.banco.conn.query_row(sql, [&bia], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))).unwrap()
    };
    let (antes, da_bia, numeros) = (linha(&s), conta_de(&s, &bia), gravados(&s));
    let u = na_lista(&mut s, &bia);
    assert_eq!((&u["contaParaSubstituir"], &u["antiga"]), (&json!(hex(&da_bia)), &json!(false)), "{u}");
    assert_eq!(na_lista(&mut s, &ana)["contaParaSubstituir"], Value::Null, "nunca a de quem está usando");
    let mut d = pedido(&da_bia, " Bia ", ANA);
    d["chaveOperacao"] = json!("a-bia-esqueceu");
    let r = ok(&mut s, "gerente_criar_substituta", d.clone());
    let nova = r["id"].as_str().unwrap().to_string();
    assert_eq!(r, json!({ "id": bia, "nome": "Bia", "antiga": { "id": bia, "nome": "Bia" } }));
    // O clique repetido é reconhecido pela operação já feita, e não por a conta já ter outra no lugar.
    assert_eq!(erro(&mut s, "gerente_criar_substituta", d), e("chave", TEXTO_CHAVE_REUSADA));
    let marcou_depois = "gerente_criar_substituta não marcou a operação na própria transação";
    let anotados = crate::registro::textos_anotados_de_teste();
    assert!(!anotados.iter().any(|t| t.contains(marcou_depois)), "a marca vai na mesma gravação");
    let agora = gravados(&s);
    assert_eq!((agora[0], agora[3]), (numeros[0] + 1, numeros[3] + 1), "um acesso e um registro na mesma ficha");
    assert_eq!((nome_de(&s.banco, &nova), nome_de(&s.banco, &bia)), ("Bia".into(), "Bia".into()));
    assert_eq!(linha(&s), antes, "a ficha e a taxa foram preservadas");
    let e = estado(&s);
    let da_nova = conta_de(&s, &nova);
    assert_eq!(e.conta(&da_nova).unwrap().substitui, da_bia);
    assert_eq!([&da_nova, &da_bia].map(|c| e.conta_ativa(c)), [true, false]);
    assert!(!e.senha_vigente(&da_bia));
    let u = na_lista(&mut s, &nova);
    assert_eq!((&u["gerente"], &u["ativo"], &u["comissao"]), (&json!(true), &json!(true), &Value::Null), "{u}");
    assert_eq!(crate::usuarios::buscar(&s.banco.conn, &nova).unwrap().comissao, "0,35");
    assert_eq!((&u["antiga"], &u["contaParaSubstituir"]), (&json!(false), &json!(hex(&da_nova))));
    let u = na_lista(&mut s, &bia);
    assert_eq!(
        (&u["antiga"], &u["contaParaSubstituir"], &u["contasDeGerente"]),
        (&json!(false), &json!(hex(&da_nova)), &json!(1))
    );
    let detalhes = |id: &str| -> String {
        let sql =
            "SELECT detalhes FROM auditoria WHERE entidade_id = ?1 AND usuario_id = ?2 ORDER BY rowid DESC LIMIT 1";
        s.banco.conn.query_row(sql, [id, &ana], |l| l.get(0)).unwrap()
    };
    assert!(detalhes(&nova).contains("Acesso de gerente recuperado no mesmo cadastro"));
    assert_eq!(nova, bia);
    entrar(&mut s, &nova, NOVA);
    assert!(!abre(&s.banco, &bia, BIA));
}

/// O que não vale como pedido: cada recusa diz o campo, e nada é gravado.
#[test]
fn quem_pode_substituir_e_o_que() {
    let (mut s, ana, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    let davi = operador(&mut s, "Davi");
    promover(&mut s, &davi, "Davi", "martelo-9090");
    let (da_ana, da_bia, do_davi) = (conta_de(&s, &ana), conta_de(&s, &bia), conta_de(&s, &davi));
    chega_a_saida(&s, &davi, "martelo-9090", None);
    let antes = gravados(&s);
    let com = |campo: &str, valor: Value| {
        let mut d = pedido(&da_bia, "Bia", ANA);
        d[campo] = valor;
        d
    };
    let casos = [
        (com("contaAntiga", json!("xx")), e("contaAntiga", substituta::TEXTO_SUBSTITUIR_QUEM)),
        (com("contaAntiga", json!(hex(&[7; 32]))), e("contaAntiga", substituta::TEXTO_SUBSTITUIR_QUEM)),
        (com("contaAntiga", json!(hex(&do_davi))), e("contaAntiga", substituta::TEXTO_SUBSTITUIR_QUEM)),
        (com("contaAntiga", json!(hex(&da_ana))), e("contaAntiga", substituta::TEXTO_SUBSTITUIR_A_SI)),
        (com("senhaNova2", json!("outra-coisa-1")), e("senhaNova2", "As duas senhas não são iguais.")),
        (com("nome", json!("Caio")), e("nome", "Já existe um usuário com esse nome.")),
        (com("nome", json!("  ")), e("nome", "Digite o nome (pelo menos 2 letras).")),
    ];
    for (d, esperado) in casos {
        let r = erro(&mut s, "gerente_criar_substituta", d.clone());
        assert_eq!(r, esperado, "{d}");
    }
    let curta =
        json!({ "contaAntiga": hex(&da_bia), "nome": "Bia", "senhaNova": "12", "senhaNova2": "12", "senha": ANA });
    assert_eq!(erro(&mut s, "gerente_criar_substituta", curta).0, "senhaNova");
    // A senha é a do próprio gerente que está dentro, e não a de outro.
    assert_eq!(erro(&mut s, "gerente_criar_substituta", pedido(&da_bia, "Bia", BIA)).0, "senha");
    assert_eq!(gravados(&s), antes, "nada foi gravado");
    assert_eq!(nome_de(&s.banco, &bia), "Bia");
    entrar(&mut s, &caio, CAIXA);
    let r = erro(&mut s, "gerente_criar_substituta", pedido(&da_bia, "Bia", ANA));
    assert_eq!(r.1, TEXTO_SO_PARA_GERENTES);
    assert_eq!(na_lista(&mut s, &bia)["contaParaSubstituir"], Value::Null, "o operador não vê a conta");
    entrar(&mut s, &ana, ANA);
    let nova = substituir(&mut s, &bia, "Bia");
    let r = erro(&mut s, "gerente_criar_substituta", pedido(&da_bia, "Bia", ANA));
    assert_eq!(r, e("contaAntiga", substituta::TEXTO_JA_SUBSTITUIDA));
    // A senha da nova também se perdeu: a nova é substituída, e o cadastro continua o mesmo.
    let terceira = substituir(&mut s, &nova, "Bia");
    let todos = [&terceira, &nova, &bia].map(|id| nome_de(&s.banco, id));
    assert_eq!(todos, ["Bia", "Bia", "Bia"]);
    assert_eq!((&terceira, &nova), (&bia, &bia));
}

/// A outra conta da própria pessoa também é dela: ninguém cria uma substituta para si.
#[test]
fn ninguem_substitui_a_outra_conta_do_proprio_cadastro() {
    let (mut s, ana, _) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let outra = acao::segunda_conta(&s.banco.conn, &da_ana, &ana, "martelo-9090");
    entrar(&mut s, &ana, "martelo-9090");
    let antes = gravados(&s);
    let r = erro(&mut s, "gerente_criar_substituta", pedido(&outra, "Ana", "martelo-9090"));
    assert_eq!((r, gravados(&s)), (e("contaAntiga", substituta::TEXTO_SUBSTITUIR_A_SI), antes));
}

/// A edição do nome depois da recuperação segue as regras da ficha original.
#[test]
fn o_nome_digitado_apos_recuperar_nao_muda_depois() {
    let (mut s, _, bia) = com_a_bia();
    assert_eq!(substituir(&mut s, &bia, "Bia"), bia);
    let ficha = |nome: &str| json!({ "id": bia, "nome": nome, "ativo": true });
    let trinta_e_uma = "Beatriz Conceição de Alb. Limaa";
    assert_eq!(trinta_e_uma.chars().count(), 31);
    for (digitado, fica) in [
        ("Beatriz", "Beatriz".to_string()),
        ("  Beatriz  Lima (antiga) ", "Beatriz Lima (antiga)".into()),
        ("Bia (Antiga)", "Bia (Antiga)".into()),
        ("Bia (antiga) (2)", "Bia (antiga) (2)".into()),
        (trinta_e_uma, trinta_e_uma.to_string()),
    ] {
        let r = ok(&mut s, "usuario_salvar", ficha(digitado));
        assert_eq!(r["nome"], json!(fica), "a resposta já diz o nome que ficou");
        assert_eq!((acertar_os_nomes(&s.banco), nome_de(&s.banco, &bia)), (0, fica), "{digitado}");
    }
    let sql = "SELECT detalhes FROM auditoria WHERE acao = 'usuario.alterar' ORDER BY rowid DESC LIMIT 1";
    let detalhes: String = s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap();
    assert!(detalhes.contains(trinta_e_uma), "{detalhes}");
    let antes = (gravados(&s), nome_de(&s.banco, &bia));
    for (digitado, texto) in [
        ("Beatriz Conceição de Albuquerque Lima e Silva", "Use no máximo 40 letras no nome."),
        ("Beatriz Conceição de Albuquerque (antiga)", "Use no máximo 40 letras no nome."),
        ("B", "Digite o nome (pelo menos 2 letras)."),
    ] {
        assert_eq!(erro(&mut s, "usuario_salvar", ficha(digitado)), e("nome", texto), "{digitado}");
    }
    assert_eq!((gravados(&s), nome_de(&s.banco, &bia)), antes, "nada mudou");
    // O nome com o "(antiga)" também não se repete.
    operador(&mut s, "Rita (antiga)");
    assert_eq!(
        erro(&mut s, "usuario_salvar", ficha("Rita (antiga)")),
        e("nome", "Já existe um usuário com esse nome.")
    );
    // Quem não foi substituído escreve o que quiser.
    let caio = operador(&mut s, "Caio");
    let r = ok(&mut s, "usuario_salvar", json!({ "id": caio, "nome": "Caio (antiga)", "ativo": true }));
    assert_eq!(r["nome"], "Caio (antiga)");
}

/// O nome já no tamanho máximo, com acento e com o "(antiga)" de antes: sempre cabe, e nunca se repete.
#[test]
fn nome_no_tamanho_maximo_nao_quebra() {
    let (mut s, _, bia) = com_a_bia();
    let grande = "Conceição Aparecida do Nascimento Araújo";
    assert_eq!(grande.chars().count(), 40);
    s.banco.conn.execute("UPDATE usuario SET nome = ?2 WHERE id = ?1", [&bia, grande]).unwrap();
    let mut velhas = vec![bia];
    for _ in 0..3 {
        let atual = velhas.last().unwrap().clone();
        velhas.push(substituir(&mut s, &atual, grande));
    }
    let ficaram: Vec<String> = velhas.iter().map(|id| nome_de(&s.banco, id)).collect();
    assert_eq!(ficaram, [grande; 4]);
    assert!(velhas.iter().all(|v| v == &velhas[0]));
    assert!(ficaram.iter().all(|n| n.chars().count() <= 40));
    assert_eq!(acertar_os_nomes(&s.banco), 0, "e a troca não tem mais o que mudar");
}

/// As duas ordens de chegada preservam a pessoa e o acesso vigente.
#[test]
fn o_nome_e_o_mesmo_em_todos_os_computadores() {
    for linhas_primeiro in [false, true] {
        let (mut s, _, bia) = com_a_bia();
        let mut outros = [outro_computador(&s), outro_computador(&s)];
        let nova = substituir(&mut s, &bia, "Bia");
        let [b, c] = &mut outros;
        trocar(&mut s.banco, b, linhas_primeiro);
        // O terceiro recebe do segundo.
        trocar(b, c, linhas_primeiro);
        for o in [&s.banco, &*b, &*c] {
            assert_eq!((nome_de(o, &nova), nome_de(o, &bia)), ("Bia".into(), "Bia".into()));
            assert_eq!(nomes(o), nomes(&s.banco));
            assert_eq!(conflitos(o), []);
            assert!(abre(o, &nova, NOVA) && !abre(o, &bia, BIA));
        }
    }
}

/// Recuperar o acesso não cria outra ficha nem impede a alteração de comissão.
#[test]
fn a_comissao_e_o_nome_continuam_na_mesma_ficha() {
    let (mut s, _, bia) = com_a_bia();
    let mut b = outro_computador(&s);
    let nova = substituir(&mut s, &bia, "Bia");
    let depois = "2099-01-01T00:00:00.000000Z";
    b.conn.execute("UPDATE usuario SET comissao = 50, atualizado_em = ?2 WHERE id = ?1", [&bia, depois]).unwrap();
    // Os cadastros chegam sem a regra dos nomes: é este o caso.
    chegam_as_linhas(&s.banco, &mut b);
    chegam_as_linhas(&b, &mut s.banco);
    chegam_as_contas(&s.banco, &b);
    let perdeu = [&s.banco, &b].iter().any(|x| nome_de(x, &bia) == "Bia");
    for x in [&s.banco, &b] {
        acertar_os_nomes(x);
    }
    trocar(&mut s.banco, &mut b, false);
    assert!(perdeu, "a pré-condição: o nome de antes venceu");
    for x in [&s.banco, &b] {
        assert_eq!((nome_de(x, &nova), nome_de(x, &bia)), ("Bia".into(), "Bia".into()));
    }
    assert_eq!(nomes(&s.banco), nomes(&b));
}

/// Duas substituições desconectadas convergem para um único cadastro com a senha mais recente.
#[test]
fn duas_substitutas_ao_mesmo_tempo_chegam_ao_mesmo_resultado() {
    for linhas_primeiro in [false, true] {
        for ordem in [[0, 1], [1, 0]] {
            let (mut s, _, bia) = com_a_bia();
            let davi = operador(&mut s, "Davi");
            promover(&mut s, &davi, "Davi", "martelo-9090");
            let da_bia = conta_de(&s, &bia);
            let mut b = outro_computador(&s);
            let mut c = outro_computador(&s);
            let nova_a = substituir(&mut s, &bia, "Bia");
            let nova_b = {
                let ac = acao::abrir(&b.conn, "martelo-9090", Quem::SoDoUsuario(&davi)).unwrap();
                substituta::criar_substituta(&b.conn, &ac, &da_bia, "Bia", "outra-porta-52").unwrap().nova.id
            };
            for i in ordem {
                recebe([&s.banco, &b][i], &mut c, linhas_primeiro);
            }
            trocar(&mut s.banco, &mut b, linhas_primeiro);
            trocar(&mut b, &mut c, linhas_primeiro);
            trocar(&mut s.banco, &mut c, linhas_primeiro);
            assert_eq!((&nova_a, &nova_b), (&bia, &bia));
            assert_eq!(nome_de(&s.banco, &bia), "Bia");
            for x in [&s.banco, &b, &c] {
                assert_eq!(nomes(x), nomes(&s.banco), "o mesmo em todos");
                // Na troca de verdade, o registro das contas vem antes dos cadastros (`cliente.rs`).
                if !linhas_primeiro {
                    assert_eq!(conflitos(x), [], "e nada para a pessoa resolver");
                }
                assert!(!abre(x, &nova_a, NOVA) && abre(x, &nova_b, "outra-porta-52") && !abre(x, &bia, BIA));
            }
        }
    }
}

/// Vendas de antes e de depois apontam para o mesmo autor.
#[test]
fn as_vendas_antigas_mantem_o_autor() {
    let (mut s, _, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("5");
    let peca = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    let vender = |s: &mut Servico| -> String {
        let d = json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1,
                        "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] });
        ok(s, "venda_concluir", d);
        s.banco.conn.query_row("SELECT id FROM venda ORDER BY rowid DESC LIMIT 1", [], |l| l.get(0)).unwrap()
    };
    let velha = vender(&mut s);
    let ana: String = s.banco.conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
    entrar(&mut s, &ana, ANA);
    let autor = |s: &Servico, venda: &str| -> (String, String) {
        let sql = "SELECT v.vendedor_id, u.nome FROM venda v JOIN usuario u ON u.id = v.vendedor_id WHERE v.id = ?1";
        s.banco.conn.query_row(sql, [venda], |l| Ok((l.get(0)?, l.get(1)?))).unwrap()
    };
    let feito = |s: &Servico| contar(s, &format!("SELECT COUNT(*) FROM auditoria WHERE usuario_id = '{bia}'"));
    let antes = feito(&s);
    assert_eq!(autor(&s, &velha), (bia.clone(), "Bia".into()));
    let nova = substituir(&mut s, &bia, "Bia");
    assert_eq!(autor(&s, &velha), (bia.clone(), "Bia".into()));
    assert_eq!(feito(&s), antes, "o histórico é de quem fez");
    entrar(&mut s, &nova, NOVA);
    let outra = vender(&mut s);
    assert_eq!(autor(&s, &outra), (nova, "Bia".into()));
}

/// A credencial substituída não entra. Nem a primeira substituta vale após a segunda.
#[test]
fn senha_antiga_nao_entra_apos_substituicoes_sucessivas() {
    let (mut s, ana, bia) = com_a_bia();
    let davi = operador(&mut s, "Davi");
    promover(&mut s, &davi, "Davi", "martelo-9090");
    let da_bia = conta_de(&s, &bia);
    let b = outro_computador(&s);
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], Value::Null);
    entrar(&mut s, &ana, ANA);
    let nova = substituir(&mut s, &bia, "Bia");
    assert_eq!(entrar(&mut s, &nova, NOVA)["contaSubstituida"], Value::Null);
    assert!(!abre(&s.banco, &bia, BIA));
    // Outra, criada em outro computador antes de saber da primeira.
    let ac = acao::abrir(&b.conn, "martelo-9090", Quem::SoDoUsuario(&davi)).unwrap();
    substituta::criar_substituta(&b.conn, &ac, &da_bia, "Bia", "outra-porta-52").unwrap();
    chegam_as_contas(&b, &s.banco);
    assert!(!abre(&s.banco, &bia, BIA));
    assert!(!abre(&s.banco, &bia, NOVA));
    assert_eq!(entrar(&mut s, &bia, "outra-porta-52")["contaSubstituida"], Value::Null);
    let marca = |tabela: &str, coluna: &str| {
        contar(&s, &format!("SELECT COUNT(*) FROM {tabela} WHERE {coluna} LIKE '%aviso_antiga:%'"))
    };
    assert_eq!((marca("config", "chave"), marca("alteracao", "chave")), (0, 0));
}

/// A conta substituída não conta para "a loja nunca fica sem gerente", nem recebe permissões que se perderiam com ela. Não
/// depende de quem criou a loja: a substituída aqui é a Ana, a primeira.
#[test]
fn a_substituida_nao_segura_a_loja_nem_recebe_permissoes() {
    let (mut s, ana, bia) = com_a_bia();
    let (da_ana, da_bia) = (conta_de(&s, &ana), conta_de(&s, &bia));
    ok(&mut s, "vagas_passar", json!({ "para": hex(&da_bia), "quantas": 9, "senha": ANA }));
    entrar(&mut s, &bia, BIA);
    ok(&mut s, "vagas_aceitar", json!({ "de": hex(&da_ana), "senha": BIA }));
    let nova = ok(&mut s, "gerente_criar_substituta", pedido(&da_ana, "Ana", BIA))["id"].as_str().unwrap().to_string();
    assert_eq!((nome_de(&s.banco, &nova), nome_de(&s.banco, &ana)), ("Ana".into(), "Ana".into()));
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!(previa["gerentes"], json!([{ "conta": hex(&conta_de(&s, &nova)), "nome": "Ana" }]));
    let passar = |para: &Resumo| json!({ "para": hex(para), "quantas": 1, "senha": BIA });
    assert_eq!(erro(&mut s, "vagas_passar", passar(&da_ana)), e("para", acao::TEXTO_PASSAR_PARA_QUEM));
    let da_nova = conta_de(&s, &nova);
    ok(&mut s, "vagas_passar", passar(&da_nova));
    // A Ana de agora sai: sobra a Bia. Aí a Bia é a última, sem acesso pela conta antiga da Ana.
    entrar(&mut s, &nova, NOVA);
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": NOVA }));
    entrar(&mut s, &bia, BIA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["ultimoGerente"], true);
    assert!(!abre(&s.banco, &ana, ANA));
}

/// As permissões só são aceitas de quem as deixou e foi escolhido: a conta nova não herda as que esperavam pela antiga, nem as
/// que a antiga tinha.
#[test]
fn as_permissoes_so_sao_aceitas_de_quem_as_deixou() {
    let (mut s, _, bia) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    promover(&mut s, &caio, "Caio", "martelo-9090");
    let (da_bia, do_caio) = (conta_de(&s, &bia), conta_de(&s, &caio));
    let passar =
        |para: &Resumo, quantas: u32, senha: &str| json!({ "para": hex(para), "quantas": quantas, "senha": senha });
    ok(&mut s, "vagas_passar", passar(&da_bia, 3, ANA));
    let nova = substituir(&mut s, &bia, "Bia");
    let da_nova = conta_de(&s, &nova);
    ok(&mut s, "vagas_passar", passar(&da_nova, 2, ANA));
    let da_ana = estado(&s).contas.values().find(|c| c.criador.is_none()).unwrap().id;
    entrar(&mut s, &nova, NOVA);
    let ofertas = ok(&mut s, "vagas_ofertas", json!({}));
    assert_eq!(
        ofertas,
        json!([{ "de": hex(&da_ana), "nome": "Ana", "quantas": 2 }]),
        "as da antiga ficaram com a antiga"
    );
    let antes = estado(&s).saldo_da_ponta(&da_nova).unwrap();
    for de in [&da_bia, &do_caio, &da_nova] {
        let r = erro(&mut s, "vagas_aceitar", json!({ "de": hex(de), "senha": NOVA }));
        assert_eq!(r.1, acao::TEXTO_SEM_OFERTAS);
    }
    assert_eq!(ok(&mut s, "vagas_aceitar", json!({ "de": hex(&da_ana), "senha": NOVA }))["quantas"], 2);
    assert_eq!(estado(&s).saldo_da_ponta(&da_nova).unwrap(), antes + 2);
}

/// N-7: quem saiu da loja deixa o nome livre. Quem volta ganha um cadastro novo com o mesmo nome (gerente ou operador), que
/// a troca não rebatiza; na lista, o de quem saiu diz isso.
#[test]
fn quem_saiu_deixa_o_nome_livre() {
    let (mut s, ana, bia) = com_a_bia();
    let mut b = outro_computador(&s);
    let ja_existe = e("nome", "Já existe um usuário com esse nome.");
    let ficha = json!({ "nome": "Bia", "senha": CAIXA, "senha2": CAIXA, "ativo": true });
    assert_eq!(erro(&mut s, "usuario_salvar", ficha.clone()), ja_existe);
    entrar(&mut s, &bia, BIA);
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    entrar(&mut s, &ana, ANA);
    let volta = ok(&mut s, "usuario_salvar", ficha.clone())["id"].as_str().unwrap().to_string();
    assert_eq!(erro(&mut s, "usuario_salvar", ficha), ja_existe, "e agora é dela");
    // Corrigir a ficha de quem saiu também não esbarra no nome de quem voltou.
    ok(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": false }));
    trocar(&mut s.banco, &mut b, false);
    for x in [&s.banco, &b] {
        assert_eq!([&bia, &volta].map(|id| nome_de(x, id)), ["Bia", "Bia"], "ninguém é rebatizado");
        assert_eq!(conflitos(x), []);
    }
    let lista = [&bia, &volta, &ana].map(|id| na_lista(&mut s, id)["nomeNaLista"].clone());
    assert_eq!(lista, ["Bia (saiu)", "Bia", "Ana"].map(|n| json!(n)));
    // Com Configurações fechada, o gerente autoriza a troca por Usuários,
    // embora o cadastro que saiu tenha o mesmo nome.
    entrar(&mut s, &volta, CAIXA);
    let mudar = json!({"id":volta,"nome":"Bia","ativo":true,"senha":"caixa-7777","senha2":"caixa-7777"});
    assert_eq!(chamar(&mut s, "usuario_salvar", mudar.clone())["campo"], "gerente");
    ok(&mut s, "gerente_liberar", json!({"senha":ANA,"comando":"usuario_salvar","dados":mudar}));
    ok(&mut s, "usuario_salvar", mudar);
    entrar(&mut s, &volta, "caixa-7777");
    entrar(&mut s, &ana, ANA);
    // Quem saiu fica com o nome dele, ou com um que ninguém usa: nunca com o de outra pessoa.
    let da_que_saiu = |nome: &str| json!({ "id": bia, "nome": nome, "ativo": false });
    assert_eq!(erro(&mut s, "usuario_salvar", da_que_saiu("Ana")), ja_existe);
    for nome in ["Bia Souza", "Bia"] {
        let r = chamar(&mut s, "usuario_salvar", da_que_saiu(nome));
        assert_eq!(r["ok"], nome != "Bia", "{r}");
    }
    s.banco.conn.execute("UPDATE usuario SET nome = 'Bia' WHERE id = ?1", [&bia]).unwrap();
    // A mesma pessoa como gerente, e depois a substituta dela com o nome.
    promover(&mut s, &volta, "Bia", "martelo-9090");
    let nova = substituir(&mut s, &volta, "Bia");
    let todos = [&bia, &volta, &nova].map(|id| nome_de(&s.banco, id));
    assert_eq!(todos, ["Bia", "Bia", "Bia"]);
    assert_eq!(nova, volta);
    assert!(!abre(&s.banco, &volta, "martelo-9090"));
    entrar(&mut s, &volta, NOVA);
    ok(&mut s, "conta_sair_da_loja", json!({"senha":NOVA}));
    entrar(&mut s, &ana, ANA);
    let outra = operador(&mut s, "Bia");
    assert_ne!(outra, volta);
    assert_eq!(acertar_os_nomes(&s.banco), 0);
}

/// N-7 nas comissões: quem saiu e o cadastro novo com o mesmo nome aparecem um ao lado do outro, e a lista diz qual é qual, nas
/// comissões do período e nos fechamentos.
#[test]
fn as_comissoes_dizem_quem_saiu() {
    let (mut s, ana, bia) = com_a_bia();
    entrar(&mut s, &bia, BIA);
    let mut f = ok(&mut s, "produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("5");
    let peca = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
    ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
    let d = json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1,
                    "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] });
    ok(&mut s, "venda_concluir", d);
    let hoje = crate::fiscal::hoje(&s.banco.conn).unwrap();
    let fechamento = "INSERT INTO comissao_fechamento (id, usuario_id, de, ate, vendas, total_vendido, valor, criado_em, \
                      criado_por, dispositivo) VALUES (?1, ?2, '2026-01-01', '2026-01-31', 1, 100, 1, '2026-02-01T00:00:00Z', ?2, 'x')";
    s.banco.conn.execute(fechamento, ["f-da-bia", &bia]).unwrap();
    let nomes = |s: &Servico, parte: &str| -> Vec<String> {
        let r = json!(crate::comissoes::relatorio(&s.banco.conn, &hoje, &hoje).unwrap());
        r[parte].as_array().unwrap().iter().map(|v| v["nome"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(
        (nomes(&s, "vendedores"), nomes(&s, "fechamentos")),
        (vec!["Ana".into(), "Bia".into()], vec!["Bia".into()])
    );
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": BIA }));
    entrar(&mut s, &ana, ANA);
    operador(&mut s, "Bia");
    let mut vendedores = nomes(&s, "vendedores");
    vendedores.sort();
    assert_eq!(
        (vendedores, nomes(&s, "fechamentos")),
        (vec!["Ana".to_string(), "Bia".into(), "Bia (saiu)".into()], vec!["Bia (saiu)".to_string()],)
    );
}

/// Os dois nomes recebem número, mesmo quando um deles tem outro acento.
#[test]
fn sem_substituta_os_nomes_repetidos_ficam_como_sempre() {
    let (mut s, ..) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    let outro = operador(&mut s, "Outro");
    assert_eq!(substituta::nomes_das_contas(&s.banco.conn).unwrap(), NomesDasContas::default());
    assert_eq!(acertar_os_nomes(&s.banco), 0);
    s.banco.conn.execute("UPDATE usuario SET nome = 'CAÍO' WHERE id = ?1", [&outro]).unwrap();
    assert_eq!(acertar_os_nomes(&s.banco), 2);
    assert_eq!([&caio, &outro].map(|id| nome_de(&s.banco, id)), ["Caio1", "CAÍO2"]);
}
