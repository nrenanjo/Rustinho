//! 024 T003: os avisos que só se montam por dentro do núcleo: os dois do Google Drive (desligado no programa, ligado nos
//! testes), o da loja sem gerente, o computador de outra loja numa loja da Beta e o da queda junto do "Continuar". O do
//! convite do gerente está em `src/troca/sync/testes_p4_beta.rs`; os outros, em `nucleo/tests/avisos_024_t003.rs`.

use serde_json::json;

use super::*;
use crate::banco::Banco;

fn um(b: &Banco, id: &str) -> Aviso {
    let lista = do_dia(&b.conn).unwrap();
    let ids: Vec<_> = lista.iter().map(|a| a.id.clone()).collect();
    lista.into_iter().find(|a| a.id == id).unwrap_or_else(|| panic!("falta o aviso {id}: {ids:?}"))
}

fn ha(b: &Banco, tempo: &str) -> String {
    let sql = "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?1, '-1 minutes')";
    b.conn.query_row(sql, [tempo], |l| l.get(0)).unwrap()
}

#[test]
fn t003_nada_chega_ao_drive() {
    let b = Banco::em_memoria().unwrap();
    let ver = Botao::configuracoes("Ver", "backup", "backup").alvo("drive");
    config::gravar(&b.conn, "backup_nuvem", "1").unwrap();
    config::gravar(&b.conn, "backup_nuvem_ultimo", &ha(&b, "-3 days")).unwrap();
    let a = um(&b, "backup_nuvem");
    assert_eq!(a.frase, "Há 3 dias nada chega ao Google Drive.");
    assert_eq!((a.classe.as_str(), a.grave, a.parado), (ACAO, false, true));
    assert_eq!(a.botoes, std::slice::from_ref(&ver));

    let mudanca = "INSERT INTO alteracao (id, tabela, chave, operacao, dispositivo, quando) VALUES ('a1', 'pessoa', 'x', 'gravar', ?1, ?2)";
    b.conn.execute(mudanca, params![config::ler(&b.conn, "dispositivo_id").unwrap(), ha(&b, "-5 hours")]).unwrap();
    let p = um(&b, "backup_protecao");
    assert_eq!(p.frase, "Há 5 horas nada chega ao Google Drive.");
    assert_eq!((p.classe.as_str(), p.grave, p.parado), (ACAO, false, false));
    assert_eq!(p.botoes, [ver]);
    assert_eq!(p.assunto, a.assunto, "o mesmo assunto: uma pílula só");
}

#[test]
fn t003_a_loja_sem_gerente() {
    // A loja existe (a linha-raiz de outro caixa dela) e neste há usuários, mas nenhuma conta de gerente.
    let (outro, b) = (Banco::em_memoria().unwrap(), Banco::em_memoria().unwrap());
    crate::faixas::para_testes::configurar_da_beta(&outro, "Caixa 1", "1234");
    let raiz = crate::troca::protocolo4::guardado::raiz(&outro.conn).unwrap().unwrap();
    crate::faixas::para_testes::configurar(&b, "Caixa 9", 0);
    crate::troca::protocolo4::guardado::fixar_raiz(&b.conn, &raiz).unwrap();
    let a = um(&b, "p4.loja_sem_gerente");
    assert_eq!(a.frase, "A loja está sem gerente. As vendas continuam.");
    assert_eq!((a.classe.as_str(), a.grave, a.parado), (ACAO, true, false));
    assert_eq!(a.botoes, [Botao::configuracoes("Ver", "caixas", "caixas")]);
}

/// O que diz "Há … nada chega ao Google Drive": dias a partir de dois, horas a partir de duas, e o singular.
#[test]
fn t003_o_tempo_sem_o_drive() {
    let casos = [(5, "5 minutos"), (1, "1 minuto"), (120, "2 horas"), (1500, "25 horas"), (2880, "2 dias")];
    for (minutos, tempo) in casos {
        assert_eq!(frases::sem_drive(minutos), format!("Há {tempo} nada chega ao Google Drive."));
    }
}

/// O computador de outra loja, no caminho de toda loja de hoje (a da Beta, que tem a linha-raiz): a frase e o botão, pelo
/// anúncio na rede e por uma tentativa de troca, com e sem o nome dele.
#[test]
fn t003_a_outra_loja_numa_loja_da_beta() {
    let b = Banco::em_memoria().unwrap();
    crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1234");
    assert!(crate::troca::protocolo4::guardado::tem_linha_raiz(&b.conn).unwrap(), "é o ponto da Beta");
    let casos = [
        ("troca", "Balcão 3", "10.0.0.3", "Balcão 3", "endereco:10.0.0.3", CRITICA),
        ("anuncio", "", "10.0.0.4", "O computador 10.0.0.4", "endereco:10.0.0.4", ATENCAO),
        ("troca", "Balcão 3", "", "Balcão 3", "", CRITICA),
    ];
    for (origem, nome, endereco, quem, alvo, categoria) in casos {
        let recusa = json!({ "nome": nome, "endereco": endereco, "quando": ha(&b, "-1 hours"), "origem": origem });
        config::gravar(&b.conn, crate::loja::OUTRA_LOJA, &recusa.to_string()).unwrap();
        let a = um(&b, "outra_loja");
        assert_eq!(a.frase, format!("{quem} é de outra loja. Os dados dele não entram aqui."));
        assert_eq!((a.classe.as_str(), a.grave, a.parado), (ACAO, false, false), "este ponto não é grave");
        assert_eq!(a.botoes, [Botao::configuracoes("Ver", "caixas", "caixas").alvo(alvo)]);
        assert_eq!(a.categoria, categoria, "{origem}");
    }
}

/// A queda que deixou um rascunho em andamento já é dita pela entrada, com o "Continuar". O aviso da queda não repete:
/// nem antes de ela o mostrar, nem depois, nem saindo e entrando de novo. Quem não tinha rascunho vê o aviso, e uma
/// queda nova sem rascunho também.
#[test]
fn t003_com_continuar_o_aviso_da_queda_nao_aparece() {
    fn ok(s: &mut crate::Servico, comando: &str, dados: Value) -> Value {
        let r: Value = serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap();
        assert_eq!(r["ok"], true, "{comando}: {r}");
        r["dados"].clone()
    }
    fn entrar(s: &mut crate::Servico, nome: &str) {
        let lista = ok(s, "usuarios_entrada", json!({}));
        let quem = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].clone();
        ok(s, "entrar", json!({ "id": quem, "senha": "balcao-azul-2026" }));
    }
    fn a_continuar(s: &mut crate::Servico) -> usize {
        ok(s, "trabalho_listar", json!({}))["deixadosNaQueda"].as_array().unwrap().len()
    }
    fn da_queda(s: &mut crate::Servico) -> Option<String> {
        let avisos = ok(s, "avisos_do_dia", json!({}));
        let ids = avisos.as_array().unwrap().iter().map(|a| a["id"].as_str().unwrap().to_string());
        ids.into_iter().find(|id| id.starts_with(QUEDA_SEM_PENDENCIA))
    }
    let pasta = std::env::temp_dir().join(format!("rustinho-024-continuar-{}", crate::tempo::novo_id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let banco = pasta.join("rustinho.db");
    let abrir = || crate::Servico::abrir_para_teste(&banco, false).unwrap();
    let senha = "balcao-azul-2026";

    let mut s = abrir();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": senha, "senha2": senha }),
    );
    let bia = json!({ "nome": "Bia", "senha": senha, "senha2": senha, "ativo": true, "gerente": false,
                      "chaveOperacao": "bia" });
    ok(&mut s, "usuario_salvar", bia);
    ok(&mut s, "entrega_confirmar", json!({}));
    entrar(&mut s, "Ana");
    ok(&mut s, "trabalho_guardar", json!({ "tipo": "pessoa", "titulo": "Marina", "estado": { "nome": "Marina" } }));
    s.cair_para_teste();

    let mut s = abrir();
    entrar(&mut s, "Ana");
    assert_eq!(a_continuar(&mut s), 1, "a entrada oferece Continuar");
    assert_eq!(da_queda(&mut s), None, "com o Continuar, o aviso da queda não aparece");
    ok(&mut s, "trabalho_queda_vista", json!({}));
    assert_eq!(a_continuar(&mut s), 0, "a oferta é uma vez só");
    assert_eq!(da_queda(&mut s), None, "já foi dito: não aparece depois");
    ok(&mut s, "sair", json!({}));
    entrar(&mut s, "Bia");
    let primeira = da_queda(&mut s).expect("a Bia não tinha rascunho: para ela, o aviso informa");
    ok(&mut s, "sair", json!({}));
    entrar(&mut s, "Ana");
    assert_eq!(da_queda(&mut s), None, "nem saindo e entrando de novo");
    s.cair_para_teste();

    // Outra queda, sem nada em andamento: o rascunho de antes não esconde o aviso desta.
    let mut s = abrir();
    entrar(&mut s, "Ana");
    assert_eq!(a_continuar(&mut s), 0);
    let segunda = da_queda(&mut s).expect("nada para continuar: o aviso informa");
    assert_ne!(primeira, segunda, "é o da queda nova");
    drop(s);
    let _ = std::fs::remove_dir_all(&pasta);
}
