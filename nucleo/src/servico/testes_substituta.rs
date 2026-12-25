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

/// A Ana, que está dentro, cria a conta que substitui a única do cadastro `antiga`. Devolve o cadastro novo.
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
fn chegam_as_contas(de: &Banco, para: &Banco) {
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
fn acertar_os_nomes(b: &Banco) -> usize {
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

/// O caso do dia a dia: a Bia perdeu a senha, e a Ana cria com ela a conta nova. A nova fica com o nome, a comissão e a
/// senha que a Bia digitou; a velha passa a "Bia (antiga)" e nada mais muda nela. Repetir o clique não cria outra.
#[test]
fn a_conta_nova_fica_com_o_nome_e_a_velha_vira_antiga() {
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
    assert_eq!(r, json!({ "id": nova, "nome": "Bia", "antiga": { "id": bia, "nome": "Bia (antiga)" } }));
    // O clique repetido é reconhecido pela operação já feita, e não por a conta já ter outra no lugar.
    assert_eq!(erro(&mut s, "gerente_criar_substituta", d), e("chave", TEXTO_CHAVE_REUSADA));
    let marcou_depois = "gerente_criar_substituta não marcou a operação na própria transação";
    let anotados = crate::registro::textos_anotados_de_teste();
    assert!(!anotados.iter().any(|t| t.contains(marcou_depois)), "a marca vai na mesma gravação");
    let agora = gravados(&s);
    assert_eq!((agora[0], agora[3]), (numeros[0] + 1, numeros[3] + 2), "uma conta, e um registro em cada cadastro");
    assert_eq!((nome_de(&s.banco, &nova), nome_de(&s.banco, &bia)), ("Bia".into(), "Bia (antiga)".into()));
    assert_eq!(linha(&s), antes, "na velha, só o nome mudou");
    let e = estado(&s);
    let da_nova = conta_de(&s, &nova);
    assert_eq!(e.conta(&da_nova).unwrap().substitui, da_bia);
    assert_eq!([&da_nova, &da_bia].map(|c| e.conta_ativa(c)), [true, false]);
    assert!(e.conta_pode_entrar(&da_bia), "só a própria pessoa tira a conta dela");
    let u = na_lista(&mut s, &nova);
    assert_eq!((&u["gerente"], &u["ativo"], &u["comissao"]), (&json!(true), &json!(true), &json!("0,35")), "{u}");
    assert_eq!((&u["antiga"], &u["contaParaSubstituir"]), (&json!(false), &json!(hex(&da_nova))));
    let u = na_lista(&mut s, &bia);
    assert_eq!(
        (&u["antiga"], &u["contaParaSubstituir"], &u["contasDeGerente"]),
        (&json!(true), &Value::Null, &json!(1))
    );
    let detalhes = |id: &str| -> String {
        let sql =
            "SELECT detalhes FROM auditoria WHERE entidade_id = ?1 AND usuario_id = ?2 ORDER BY rowid DESC LIMIT 1";
        s.banco.conn.query_row(sql, [id, &ana], |l| l.get(0)).unwrap()
    };
    assert!(detalhes(&nova).contains("No lugar de: Bia (antiga)"), "{}", detalhes(&nova));
    assert!(detalhes(&bia).contains("Bia → Bia (antiga)"), "{}", detalhes(&bia));
    // As duas entram, cada uma com a sua senha.
    entrar(&mut s, &nova, NOVA);
    entrar(&mut s, &bia, BIA);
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
    // A senha da nova também se perdeu: a nova é substituída, e o terceiro cadastro fica com o nome.
    let terceira = substituir(&mut s, &nova, "Bia");
    let todos = [&terceira, &nova, &bia].map(|id| nome_de(&s.banco, id));
    assert_eq!(todos, ["Bia", "Bia (antiga) (2)", "Bia (antiga)"]);
}

/// A outra conta da própria pessoa também é dela: ninguém cria uma substituta para si.
#[test]
fn ninguem_substitui_a_outra_conta_do_proprio_cadastro() {
    let (mut s, ana, _) = com_a_bia();
    let da_ana = acao::abrir(&s.banco.conn, ANA, Quem::SoDoUsuario(&ana)).unwrap();
    let outra = acao::segunda_conta(&s.banco.conn, &da_ana, &ana, "martelo-9090");
    let antes = gravados(&s);
    let r = erro(&mut s, "gerente_criar_substituta", pedido(&outra, "Ana", ANA));
    assert_eq!((r, gravados(&s)), (e("contaAntiga", substituta::TEXTO_SUBSTITUIR_A_SI), antes));
}

/// O nome que uma pessoa digita na ficha da conta antiga não muda depois: o "(antiga)" entra já na gravação, à vista dela, e a
/// troca de dados não tem o que acertar. O que não cabe é recusado com o motivo, nunca cortado.
#[test]
fn o_nome_digitado_na_antiga_nao_muda_depois() {
    let (mut s, _, bia) = com_a_bia();
    substituir(&mut s, &bia, "Bia");
    let ficha = |nome: &str| json!({ "id": bia, "nome": nome, "ativo": true, "comissao": "" });
    let trinta_e_uma = "Beatriz Conceição de Alb. Limaa";
    assert_eq!(trinta_e_uma.chars().count(), 31);
    for (digitado, fica) in [
        ("Beatriz", "Beatriz (antiga)".to_string()),
        ("  Beatriz  Lima (antiga) ", "Beatriz Lima (antiga)".into()),
        ("Bia (Antiga)", "Bia (Antiga)".into()),
        ("Bia (antiga) (2)", "Bia (antiga) (2)".into()),
        (trinta_e_uma, format!("{trinta_e_uma} (antiga)")),
    ] {
        let r = ok(&mut s, "usuario_salvar", ficha(digitado));
        assert_eq!(r["nome"], json!(fica), "a resposta já diz o nome que ficou");
        assert_eq!((acertar_os_nomes(&s.banco), nome_de(&s.banco, &bia)), (0, fica), "{digitado}");
    }
    let sql = "SELECT detalhes FROM auditoria WHERE acao = 'usuario.alterar' ORDER BY rowid DESC LIMIT 1";
    let detalhes: String = s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap();
    assert!(detalhes.contains(&format!("{trinta_e_uma} (antiga)")), "{detalhes}");
    let antes = (gravados(&s), nome_de(&s.banco, &bia));
    let nao_cabe =
        "Esta conta tem outra no lugar dela, e o nome termina com '(antiga)'. Use no máximo 31 letras antes disso.";
    for (digitado, texto) in [
        ("Beatriz Conceição de Albuquerque", nao_cabe),
        ("Beatriz Conceição de Albuquerque Lima e Silva", nao_cabe),
        ("Beatriz Conceição de Albuquerque (antiga)", "Use no máximo 40 letras no nome."),
        ("(antiga)", "Digite o nome (pelo menos 2 letras)."),
        ("B (antiga)", "Digite o nome (pelo menos 2 letras)."),
    ] {
        assert_eq!(erro(&mut s, "usuario_salvar", ficha(digitado)), e("nome", texto), "{digitado}");
    }
    assert_eq!((gravados(&s), nome_de(&s.banco, &bia)), antes, "nada mudou");
    // O nome com o "(antiga)" também não se repete.
    operador(&mut s, "Rita (antiga)");
    assert_eq!(erro(&mut s, "usuario_salvar", ficha("Rita")), e("nome", "Já existe um usuário com esse nome."));
    // Quem não foi substituído escreve o que quiser.
    let caio = operador(&mut s, "Caio");
    let r = ok(&mut s, "usuario_salvar", json!({ "id": caio, "nome": "Caio (antiga)", "ativo": true, "comissao": "" }));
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
    assert_eq!(
        ficaram,
        [
            "Conceição Aparecida do Nascimen (antiga)",
            "Conceição Aparecida do Nasc (antiga) (2)",
            "Conceição Aparecida do Nasc (antiga) (3)",
            grande,
        ]
    );
    assert!(ficaram.iter().all(|n| n.chars().count() <= 40));
    assert_eq!(acertar_os_nomes(&s.banco), 0, "e a troca não tem mais o que mudar");
}

/// O que a troca leva: em todos os computadores, a nova fica com o nome e a velha com o "(antiga)", chegue antes o registro das
/// contas ou os cadastros, sem nada para a pessoa resolver.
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
            assert_eq!((nome_de(o, &nova), nome_de(o, &bia)), ("Bia".into(), "Bia (antiga)".into()));
            assert_eq!(nomes(o), nomes(&s.banco));
            assert_eq!(conflitos(o), []);
            assert!(abre(o, &nova, NOVA) && abre(o, &bia, BIA));
        }
    }
}

/// O "(antiga)" perde para outra mudança do mesmo cadastro, feita em outro computador (aqui, a comissão da Bia, mexida depois
/// numa ficha com o nome de antes). A regra dos nomes o põe de volta, em todos: quem muda é sempre o cadastro antigo, e nunca
/// o novo, embora o antigo seja o mais velho.
#[test]
fn o_antiga_volta_quando_perde_para_outra_mudanca() {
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
        assert_eq!((nome_de(x, &nova), nome_de(x, &bia)), ("Bia".into(), "Bia (antiga)".into()));
    }
    assert_eq!(nomes(&s.banco), nomes(&b));
}

/// Dois gerentes, cada um num computador, criam ao mesmo tempo a substituta da mesma conta. As duas ficam (nada é apagado),
/// com nomes diferentes; a velha é uma só "(antiga)"; e todos os computadores chegam ao mesmo resultado, em qualquer ordem.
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
                substituta::criar_substituta(&b.conn, &ac, &b.dispositivo, &da_bia, "Bia", "outra-porta-52")
                    .unwrap()
                    .nova
                    .id
            };
            for i in ordem {
                recebe([&s.banco, &b][i], &mut c, linhas_primeiro);
            }
            trocar(&mut s.banco, &mut b, linhas_primeiro);
            trocar(&mut b, &mut c, linhas_primeiro);
            trocar(&mut s.banco, &mut c, linhas_primeiro);
            let mut novas = [&nova_a, &nova_b].map(|id| nome_de(&s.banco, id));
            novas.sort();
            assert_eq!(novas, ["Bia", "Bia (2)"]);
            assert_eq!(nome_de(&s.banco, &bia), "Bia (antiga)");
            for x in [&s.banco, &b, &c] {
                assert_eq!(nomes(x), nomes(&s.banco), "o mesmo em todos");
                // Na troca de verdade, o registro das contas vem antes dos cadastros (`cliente.rs`).
                if !linhas_primeiro {
                    assert_eq!(conflitos(x), [], "e nada para a pessoa resolver");
                }
                assert!(abre(x, &nova_a, NOVA) && abre(x, &nova_b, "outra-porta-52") && abre(x, &bia, BIA));
            }
        }
    }
}

/// O histórico continua no nome certo: o que a pessoa fez com o cadastro antigo aponta para ele, que agora diz "(antiga)"; o
/// que ela fizer com o novo é do novo.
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
    assert_eq!(autor(&s, &velha), (bia.clone(), "Bia (antiga)".into()));
    assert_eq!(feito(&s), antes, "o histórico é de quem fez");
    entrar(&mut s, &nova, NOVA);
    let outra = vender(&mut s);
    assert_eq!(autor(&s, &outra), (nova, "Bia".into()));
}

/// Quem entra na conta antiga fica sabendo, uma vez, quem criou a nova; e cada nova é dita uma vez. O aviso não impede a
/// entrada, e a marca dele não viaja.
#[test]
fn quem_entra_na_conta_antiga_fica_sabendo_uma_vez() {
    let (mut s, ana, bia) = com_a_bia();
    let davi = operador(&mut s, "Davi");
    promover(&mut s, &davi, "Davi", "martelo-9090");
    let da_bia = conta_de(&s, &bia);
    let b = outro_computador(&s);
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], Value::Null);
    entrar(&mut s, &ana, ANA);
    let nova = substituir(&mut s, &bia, "Bia");
    let texto = |quem: &str| {
        json!(format!(
            "{quem} criou uma conta nova dizendo que substitui esta. Se não foi a seu pedido, avise os outros gerentes da loja."
        ))
    };
    assert_eq!(entrar(&mut s, &nova, NOVA)["contaSubstituida"], Value::Null, "a nova não tem o que saber");
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], texto("Ana"));
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], Value::Null, "uma vez só");
    // Outra, criada em outro computador antes de saber da primeira.
    let ac = acao::abrir(&b.conn, "martelo-9090", Quem::SoDoUsuario(&davi)).unwrap();
    substituta::criar_substituta(&b.conn, &ac, &b.dispositivo, &da_bia, "Bia", "outra-porta-52").unwrap();
    chegam_as_contas(&b, &s.banco);
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], texto("Davi"));
    assert_eq!(entrar(&mut s, &bia, BIA)["contaSubstituida"], Value::Null);
    let marca = |tabela: &str, coluna: &str| {
        contar(&s, &format!("SELECT COUNT(*) FROM {tabela} WHERE {coluna} LIKE '%aviso_antiga:%'"))
    };
    assert_eq!((marca("config", "chave"), marca("alteracao", "chave")), (1, 0));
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
    assert_eq!((nome_de(&s.banco, &nova), nome_de(&s.banco, &ana)), ("Ana".into(), "Ana (antiga)".into()));
    let previa = ok(&mut s, "conta_saida_previa", json!({}));
    assert_eq!(previa["gerentes"], json!([{ "conta": hex(&conta_de(&s, &nova)), "nome": "Ana" }]));
    let passar = |para: &Resumo| json!({ "para": hex(para), "quantas": 1, "senha": BIA });
    assert_eq!(erro(&mut s, "vagas_passar", passar(&da_ana)), e("para", acao::TEXTO_PASSAR_PARA_QUEM));
    let da_nova = conta_de(&s, &nova);
    ok(&mut s, "vagas_passar", passar(&da_nova));
    // A Ana de agora sai: sobra a Bia. Aí a Bia é a última, embora a conta antiga da Ana ainda entre.
    entrar(&mut s, &nova, NOVA);
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": NOVA }));
    entrar(&mut s, &bia, BIA);
    assert_eq!(ok(&mut s, "conta_saida_previa", json!({}))["ultimoGerente"], true);
    assert!(abre(&s.banco, &ana, ANA), "a conta antiga entra");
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
    ok(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": false, "comissao": "1" }));
    trocar(&mut s.banco, &mut b, false);
    for x in [&s.banco, &b] {
        assert_eq!([&bia, &volta].map(|id| nome_de(x, id)), ["Bia", "Bia"], "ninguém é rebatizado");
        assert_eq!(conflitos(x), []);
    }
    let lista = [&bia, &volta, &ana].map(|id| na_lista(&mut s, id)["nomeNaLista"].clone());
    assert_eq!(lista, ["Bia (saiu)", "Bia", "Ana"].map(|n| json!(n)));
    // Quem voltou troca a própria senha, embora o cadastro que saiu tenha o mesmo nome.
    entrar(&mut s, &volta, CAIXA);
    ok(&mut s, "senha_trocar", json!({ "atual": CAIXA, "nova": "caixa-7777", "nova2": "caixa-7777" }));
    entrar(&mut s, &ana, ANA);
    // Quem saiu fica com o nome dele, ou com um que ninguém usa: nunca com o de outra pessoa.
    let da_que_saiu = |nome: &str| json!({ "id": bia, "nome": nome, "ativo": false, "comissao": "1" });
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
    assert_eq!(todos, ["Bia", "Bia (antiga)", "Bia"]);
    // A de "Bia (antiga)" também saiu: esse nome está livre para a próxima antiga.
    entrar(&mut s, &volta, "martelo-9090");
    ok(&mut s, "conta_sair_da_loja", json!({ "senha": "martelo-9090" }));
    entrar(&mut s, &ana, ANA);
    substituir(&mut s, &nova, "Bia");
    assert_eq!([&volta, &nova].map(|id| nome_de(&s.banco, id)), ["Bia (antiga)", "Bia (antiga)"]);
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

/// Sem contas que mudem a regra, os nomes repetidos ficam como sempre: o mais novo ganha o número.
#[test]
fn sem_substituta_os_nomes_repetidos_ficam_como_sempre() {
    let (mut s, ..) = com_a_bia();
    let caio = operador(&mut s, "Caio");
    let outro = operador(&mut s, "Outro");
    assert_eq!(substituta::nomes_das_contas(&s.banco.conn).unwrap(), NomesDasContas::default());
    assert_eq!(acertar_os_nomes(&s.banco), 0);
    s.banco.conn.execute("UPDATE usuario SET nome = 'CAÍO' WHERE id = ?1", [&outro]).unwrap();
    assert_eq!(acertar_os_nomes(&s.banco), 1);
    assert_eq!([&caio, &outro].map(|id| nome_de(&s.banco, id)), ["Caio", "CAÍO (2)"]);
}
