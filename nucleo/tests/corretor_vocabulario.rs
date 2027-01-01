//! T079, fatia 2 (pedido do proprietário: o corretor aprende com cada pessoa e esquece quando ela pede): o
//! vocabulário próprio, as escolhas do corretor e as sugestões que a tela desenha. Palavra aprendida = usada em 2
//! documentos salvos; cada pessoa tem a sua lista, que viaja com ela para os outros computadores da loja. Dois
//! computadores trocando dados sem rede de verdade (como em `rascunhos_na_troca.rs`), com dados de mentira.

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::corretor::vocabulario::{
    self, aprender, aprendidas, escolhas, esquecer, salvar_escolhas, sugerir, Aprendida, EscolhasEntrada,
};
use rustinho_nucleo::corretor::Idioma;
use rustinho_nucleo::{sync, usuarios, Servico};
use serde_json::{json, Value};

#[path = "apoio/chave.rs"]
mod apoio_chave;

const AMBOS: &[Idioma] = &[Idioma::PtBr, Idioma::EnUs];

fn levar(de: &Banco, para: &mut Banco) -> usize {
    let mut desde = 0;
    let mut total = 0;
    loop {
        let (lista, mais) = sync::alteracoes_desde(&de.conn, desde, 50).unwrap();
        if let Some(u) = lista.last() {
            desde = u.seq;
        }
        total += sync::aplicar(&mut para.conn, &lista).unwrap();
        if !mais {
            break;
        }
    }
    sync::verificar_depois(&para.conn).unwrap();
    total
}

fn trocar(a: &mut Banco, b: &mut Banco) {
    for _ in 0..5 {
        if levar(a, b) + levar(b, a) == 0 {
            return;
        }
    }
    panic!("os computadores não pararam de trocar");
}

fn contar(b: &Banco, sql: &str) -> i64 {
    b.conn.query_row(sql, [], |l| l.get(0)).unwrap()
}

/// A loja com dois computadores (A e B) e duas pessoas, Ana e Bia, criadas em A e já conhecidas em B.
fn loja() -> (Banco, Banco, String, String) {
    let mut a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap();
    let mut b = Banco::em_memoria().unwrap();
    trocar(&mut a, &mut b);
    (a, b, ana.id, bia.id)
}

fn um_caixa() -> (Banco, String, String) {
    let a = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&a.conn, &a.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    let bia = usuarios::criar(&a.conn, &a.dispositivo, "Bia", "balcao-verde-2026", true).unwrap();
    (a, ana.id, bia.id)
}

fn textos(lista: &[&str]) -> Vec<String> {
    lista.iter().map(|t| t.to_string()).collect()
}

/// A palavra é desconhecida dos dois dicionários (a premissa de cada teste: sem ela, o teste não prova nada).
fn fora_do_dicionario(palavra: &str) {
    let dic = vocabulario::dicionarios().unwrap();
    assert!(!dic.palavra_correta(palavra, AMBOS), "premissa: '{palavra}' não pode estar nos dicionários");
}

fn do_dicionario(palavra: &str, idiomas: &[Idioma]) {
    let dic = vocabulario::dicionarios().unwrap();
    assert!(dic.palavra_correta(palavra, idiomas), "premissa: '{palavra}' tem de estar no dicionário");
}

fn sugestoes(r: &Value) -> Vec<(String, bool)> {
    r["sugestoes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["texto"].as_str().unwrap().to_string(), s["aprendida"].as_bool().unwrap()))
        .collect()
}

fn erradas(r: &Value) -> Vec<(u64, u64)> {
    r["erradas"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["inicio"].as_u64().unwrap(), e["fim"].as_u64().unwrap()))
        .collect()
}

fn chaves(lista: Vec<Aprendida>) -> Vec<String> {
    lista.into_iter().map(|a| a.chave).collect()
}

#[test]
fn t079_ate_quatro_sugestoes_no_campo_sem_repetir() {
    let (a, ana, _) = um_caixa();
    let lista = sugestoes(&sugerir(&a.conn, &ana, "aut", Some(3)).unwrap());
    assert_eq!(lista.len(), 4);
    let distintas: std::collections::HashSet<_> = lista.iter().map(|s| &s.0).collect();
    assert_eq!(distintas.len(), 4);
}

#[test]
fn t079_aprende_no_segundo_documento_e_passa_a_sugerir() {
    fora_do_dicionario("Juvinho");
    let (a, ana, _) = um_caixa();
    assert!(aprender(&a.conn, &ana, "venda-1", &textos(&["Cliente Juvinho"])).unwrap().is_empty());
    let r = sugerir(&a.conn, &ana, "Juvinho ", None).unwrap();
    assert_eq!(erradas(&r), vec![(0, 7)], "usada em um documento só, ainda é sublinhada: {r}");
    assert!(!sugestoes(&sugerir(&a.conn, &ana, "Juv", Some(3)).unwrap()).iter().any(|s| s.1));

    let novas = aprender(&a.conn, &ana, "venda-2", &textos(&["Juvinho", "Peça para o Juvinho"])).unwrap();
    assert_eq!(novas, vec!["Juvinho".to_string()], "no segundo documento, vira aprendida (uma vez só)");
    assert_eq!(chaves(aprendidas(&a.conn, &ana).unwrap()), vec!["juvinho"]);
    let r = sugerir(&a.conn, &ana, "Juvinho ", None).unwrap();
    assert!(erradas(&r).is_empty(), "a aprendida não é mais sublinhada: {r}");
    let r = sugerir(&a.conn, &ana, "juv", Some(3)).unwrap();
    assert_eq!(sugestoes(&r)[0], ("Juvinho".to_string(), true), "a aprendida vem primeiro: {r}");
    assert_eq!((r["sugestoes"][0]["inicio"].as_u64(), r["sugestoes"][0]["fim"].as_u64()), (Some(0), Some(3)));
    assert_eq!(r["sugestoes"][0]["chave"], "juvinho");
    assert_eq!(r["palavra"], json!({ "inicio": 0, "fim": 3 }));
    let r = sugerir(&a.conn, &ana, "JUV", Some(3)).unwrap();
    assert_eq!(sugestoes(&r)[0].0, "JUVINHO", "escrevendo em maiúsculas, a sugestão vem em maiúsculas: {r}");
}

#[test]
fn t079_o_mesmo_documento_conta_uma_vez() {
    fora_do_dicionario("Juvinho");
    let (a, ana, _) = um_caixa();
    for _ in 0..3 {
        assert!(aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho Juvinho", "juvinho"])).unwrap().is_empty());
    }
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_uso WHERE chave = 'juvinho'"), 1);
    assert!(aprendidas(&a.conn, &ana).unwrap().is_empty());
    assert!(aprender(&a.conn, &ana, " ", &textos(&["Juvinho"])).is_err(), "documento sem identificação não conta");
}

/// Cada campo editado ensina no seu pedido, todos com o documento da gravação: o limite de usos vale para o documento,
/// somados os pedidos (e salvar de novo o mesmo cadastro não abre outro limite).
#[test]
fn t079_o_limite_de_usos_vale_por_documento_somando_os_campos() {
    // 120 palavras inventadas, separadas por vírgula (nenhuma expressão): 60 em cada campo do mesmo documento.
    let inventadas: Vec<String> =
        (0..120u8).map(|i| format!("zqv{}{}", (b'a' + i / 26) as char, (b'a' + i % 26) as char)).collect();
    for w in &inventadas {
        fora_do_dicionario(w);
    }
    let (a, ana, bia) = um_caixa();
    aprender(&a.conn, &ana, "produto_salvar:p1", &[inventadas[..60].join(", ")]).unwrap();
    aprender(&a.conn, &ana, "produto_salvar:p1", &[inventadas[60..].join(", ")]).unwrap();
    let doc = |d: &str, u: &str| {
        contar(&a, &format!("SELECT COUNT(*) FROM vocabulario_uso WHERE documento = '{d}' AND usuario_id = '{u}'"))
    };
    assert_eq!(doc("produto_salvar:p1", &ana), vocabulario::USOS_POR_DOCUMENTO, "o limite é do documento");
    aprender(&a.conn, &ana, "produto_salvar:p1", &[inventadas[110..].join(", ")]).unwrap();
    assert_eq!(doc("produto_salvar:p1", &ana), vocabulario::USOS_POR_DOCUMENTO, "salvar de novo não abre outro");
    aprender(&a.conn, &ana, "produto_salvar:p2", &[inventadas[100..].join(", ")]).unwrap();
    assert_eq!(doc("produto_salvar:p2", &ana), 20, "outro documento conta de novo");
    aprender(&a.conn, &bia, "produto_salvar:p1", &[inventadas[..30].join(", ")]).unwrap();
    assert_eq!(doc("produto_salvar:p1", &bia), 30, "cada pessoa tem o seu limite");
}

#[test]
fn t079_cada_pessoa_tem_o_seu_vocabulario() {
    fora_do_dicionario("Juvinho");
    let (a, ana, bia) = um_caixa();
    aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap();
    aprender(&a.conn, &ana, "venda-2", &textos(&["Juvinho"])).unwrap();
    assert_eq!(chaves(aprendidas(&a.conn, &ana).unwrap()), vec!["juvinho"]);
    assert!(aprendidas(&a.conn, &bia).unwrap().is_empty());
    let r = sugerir(&a.conn, &bia, "Juvinho ", None).unwrap();
    assert_eq!(erradas(&r), vec![(0, 7)], "para a Bia, continua desconhecida: {r}");
    // O documento de uma pessoa não conta para a outra.
    assert!(aprender(&a.conn, &bia, "venda-1", &textos(&["Juvinho"])).unwrap().is_empty());
}

#[test]
fn t079_esquecer_tira_da_lista_e_volta_a_contar_do_zero() {
    fora_do_dicionario("Juvinho");
    do_dicionario("gato", &[Idioma::PtBr]);
    let (a, ana, _) = um_caixa();
    aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap();
    aprender(&a.conn, &ana, "venda-2", &textos(&["Juvinho"])).unwrap();
    assert_eq!(esquecer(&a.conn, &ana, "JUVINHO").unwrap(), 2, "cancela os dois usos");
    assert!(aprendidas(&a.conn, &ana).unwrap().is_empty());
    let r = sugerir(&a.conn, &ana, "Juvinho ", None).unwrap();
    assert_eq!(erradas(&r), vec![(0, 7)], "esquecida, volta a ser sublinhada: {r}");
    assert!(!sugestoes(&sugerir(&a.conn, &ana, "Juv", Some(3)).unwrap()).iter().any(|s| s.1));
    // Do zero: os documentos de antes não contam mais.
    assert!(aprender(&a.conn, &ana, "venda-3", &textos(&["Juvinho"])).unwrap().is_empty());
    assert_eq!(aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap(), vec!["Juvinho".to_string()]);
    // Nada para esquecer: nenhuma linha nova.
    assert_eq!(esquecer(&a.conn, &ana, "Zuzuzu").unwrap(), 0);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_esquecido"), 1);
    // A palavra do dicionário não se esquece; sem palavra, nada.
    let e = esquecer(&a.conn, &ana, "gato").unwrap_err();
    assert!(e.para_a_tela().contains("dicionário"), "{}", e.para_a_tela());
    assert!(esquecer(&a.conn, &ana, "   ").is_err());
}

#[test]
fn t079_corretor_desligado_nao_sublinha_nem_aprende() {
    fora_do_dicionario("Juvinho");
    let (a, ana, _) = um_caixa();
    let r = salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { ligado: Some(false), ..Default::default() }).unwrap();
    assert_eq!(r["ligado"], false);
    assert_eq!(r["aviso"], Value::Null);
    let r = sugerir(&a.conn, &ana, "Juvinho gatoo juv", None).unwrap();
    assert_eq!(r, json!({ "ligado": false, "erradas": [], "palavra": null, "sugestoes": [] }));
    aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap();
    aprender(&a.conn, &ana, "venda-2", &textos(&["Juvinho"])).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_uso"), 0, "desligado, não guarda nada");
}

#[test]
fn t079_desligar_o_ultimo_idioma_desliga_o_corretor() {
    let (a, ana, _) = um_caixa();
    let so = |l: Option<bool>, p: Option<bool>, e: Option<bool>| EscolhasEntrada { ligado: l, pt_br: p, en_us: e };
    let r = salvar_escolhas(&a.conn, &ana, &so(None, None, Some(false))).unwrap();
    assert_eq!(r, json!({ "ligado": true, "ptBr": true, "enUs": false, "aviso": null }));
    let r = salvar_escolhas(&a.conn, &ana, &so(None, Some(false), None)).unwrap();
    assert_eq!(r, json!({ "ligado": false, "ptBr": false, "enUs": false, "aviso": vocabulario::TEXTO_SEM_IDIOMA }));
    let r = salvar_escolhas(&a.conn, &ana, &so(Some(true), None, None)).unwrap();
    assert_eq!(r, json!({ "ligado": true, "ptBr": true, "enUs": false, "aviso": vocabulario::TEXTO_VOLTOU_PORTUGUES }));
    let e = escolhas(&a.conn, &ana).unwrap();
    assert!(e.ligado && e.pt_br && !e.en_us);
    // Só gravou o que mudou: inglês uma vez, português duas, ligado duas.
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM usuario_preferencia"), 5);
    salvar_escolhas(&a.conn, &ana, &so(Some(true), Some(true), Some(false))).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM usuario_preferencia"), 5, "nada mudou, nada gravado");
}

#[test]
fn t079_idioma_desligado_deixa_de_conferir() {
    do_dicionario("received", &[Idioma::EnUs]);
    do_dicionario("gato", &[Idioma::PtBr]);
    let dic = vocabulario::dicionarios().unwrap();
    assert!(!dic.palavra_correta("received", &[Idioma::PtBr]) && !dic.palavra_correta("gato", &[Idioma::EnUs]));
    let (a, ana, _) = um_caixa();
    let texto = "received gato ";
    assert!(erradas(&sugerir(&a.conn, &ana, texto, None).unwrap()).is_empty(), "os dois idiomas ligados");
    salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { en_us: Some(false), ..Default::default() }).unwrap();
    assert_eq!(erradas(&sugerir(&a.conn, &ana, texto, None).unwrap()), vec![(0, 8)]);
    salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { en_us: Some(true), pt_br: Some(false), ..Default::default() })
        .unwrap();
    assert_eq!(erradas(&sugerir(&a.conn, &ana, texto, None).unwrap()), vec![(9, 13)]);
}

#[test]
fn t079_posicoes_contam_como_a_tela() {
    fora_do_dicionario("Juvinho");
    do_dicionario("Óleo", &[Idioma::PtBr]);
    let (a, ana, _) = um_caixa();
    // O emoji ocupa 2 posições na tela (UTF-16).
    let r = sugerir(&a.conn, &ana, "Óleo 🚗 Juvinho", Some(0)).unwrap();
    assert_eq!(r["palavra"], json!({ "inicio": 0, "fim": 4 }));
    assert_eq!(erradas(&r), vec![(8, 15)], "{r}");
    // A palavra do cursor não é sublinhada enquanto é escrita.
    let r = sugerir(&a.conn, &ana, "Óleo 🚗 Juvinho", Some(999)).unwrap();
    assert!(erradas(&r).is_empty(), "{r}");
    assert_eq!(r["palavra"], json!({ "inicio": 8, "fim": 15 }));
    // Sem cursor (o campo não está sendo editado), todas as palavras são conferidas, até a última.
    let r = sugerir(&a.conn, &ana, "Óleo 🚗 Juvinho", None).unwrap();
    assert_eq!(erradas(&r), vec![(8, 15)], "{r}");
    assert!(r["palavra"].is_null() && sugestoes(&r).is_empty(), "{r}");
    // Código com algarismo não é conferido.
    let r = sugerir(&a.conn, &ana, "CG160 KS15 ", None).unwrap();
    assert!(erradas(&r).is_empty() && r["palavra"].is_null(), "{r}");
}

#[test]
fn t079_expressao_aprendida_e_sugerida_com_o_contexto() {
    fora_do_dicionario("Juvinho");
    let (a, ana, _) = um_caixa();
    aprender(&a.conn, &ana, "os-1", &textos(&["Revisão Juvinho do Fusca"])).unwrap();
    let r = sugerir(&a.conn, &ana, "Peça do Juvinho do Fus", Some(22)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    assert_eq!(lista[0]["texto"], "Fusível", "{r}");
    assert!(lista.iter().all(|s| s["inicio"] == 19 && s["fim"] == 22), "{r}");

    let novas = aprender(&a.conn, &ana, "os-2", &textos(&["Juvinho do Fusca, pago"])).unwrap();
    assert!(novas.contains(&"Juvinho do Fusca".to_string()), "{novas:?}");
    let com_contexto = sugerir(&a.conn, &ana, "Peça do Juvinho do Fus", Some(22)).unwrap();
    let opcoes = com_contexto["sugestoes"].as_array().unwrap();
    assert_eq!(opcoes.len(), 4, "{com_contexto}");
    assert_eq!(opcoes[..3], lista[..3], "{com_contexto}");
    assert_eq!(
        opcoes[3],
        json!({"texto": "Juvinho do Fusca", "inicio": 8, "fim": 22, "aprendida": true, "chave": "juvinho do fusca"})
    );

    // Depois de aprender "Fus" também, a expressão passa para a primeira vaga.
    let portugues = |ligado| {
        salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { pt_br: Some(ligado), ..Default::default() }).unwrap();
    };
    portugues(false);
    for doc in ["os-3", "os-4"] {
        aprender(&a.conn, &ana, doc, &textos(&["Fus"])).unwrap();
    }
    portugues(true);
    let r = sugerir(&a.conn, &ana, "Peça do Juvinho do Fus", Some(22)).unwrap();
    let s = &r["sugestoes"][0];
    assert_eq!(s["texto"], "Juvinho do Fusca", "{r}");
    assert_eq!((s["inicio"].as_u64(), s["fim"].as_u64()), (Some(8), Some(22)), "troca da 1ª palavra até o cursor");
    // Pontuação separa: "Juvinho, do Fus" não é a expressão.
    let r = sugerir(&a.conn, &ana, "Juvinho, do Fus", Some(15)).unwrap();
    assert!(!sugestoes(&r).iter().any(|s| s.0 == "Juvinho do Fusca"), "{r}");
}

#[test]
fn t079_expressao_so_de_palavras_do_dicionario_nao_entra() {
    for p in ["óleo", "de", "motor"] {
        do_dicionario(p, &[Idioma::PtBr]);
    }
    let (a, ana, _) = um_caixa();
    aprender(&a.conn, &ana, "venda-1", &textos(&["Óleo de motor", "CG160 Titan 150"])).unwrap();
    aprender(&a.conn, &ana, "venda-2", &textos(&["óleo de motor"])).unwrap();
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_uso WHERE chave LIKE '%motor%'"), 0);
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_uso WHERE chave LIKE '%cg160%'"), 0, "código não");
}

#[test]
fn t079_vocabulario_e_escolhas_viajam_com_a_pessoa_sem_diferenca() {
    fora_do_dicionario("Juvinho");
    let (mut a, mut b, ana, bia) = loja();
    aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap();
    aprender(&a.conn, &ana, "venda-2", &textos(&["Juvinho"])).unwrap();
    salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { en_us: Some(false), ..Default::default() }).unwrap();
    trocar(&mut a, &mut b);
    assert_eq!(chaves(aprendidas(&b.conn, &ana).unwrap()), vec!["juvinho"], "em B, a Ana já tem a palavra");
    assert!(!escolhas(&b.conn, &ana).unwrap().en_us);
    assert!(aprendidas(&b.conn, &bia).unwrap().is_empty() && escolhas(&b.conn, &bia).unwrap().en_us);

    // Sem rede, os dois computadores mudam a mesma escolha: vale a mais nova (a de maior ordem), nos dois.
    salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { en_us: Some(true), ..Default::default() }).unwrap();
    salvar_escolhas(&b.conn, &ana, &EscolhasEntrada { en_us: Some(true), ..Default::default() }).unwrap();
    salvar_escolhas(&b.conn, &ana, &EscolhasEntrada { pt_br: Some(false), ..Default::default() }).unwrap();
    // E esquece em B o que aprendeu em A. Em A, a palavra ainda é aprendida: a venda-3 não guarda uso (só conta o
    // que ainda não foi aprendido).
    esquecer(&b.conn, &ana, "juvinho").unwrap();
    assert!(aprender(&a.conn, &ana, "venda-3", &textos(&["Juvinho"])).unwrap().is_empty());
    trocar(&mut a, &mut b);
    let do_corretor = "SELECT COUNT(*) FROM sync_conflito
                        WHERE tabela IN ('vocabulario_uso', 'vocabulario_esquecido', 'usuario_preferencia')";
    for (nome, c) in [("A", &a), ("B", &b)] {
        let e = escolhas(&c.conn, &ana).unwrap();
        assert!(e.ligado && !e.pt_br && e.en_us, "{nome}: {e:?}");
        assert_eq!(contar(c, do_corretor), 0, "{nome}: nenhuma diferença para o gerente");
        assert!(aprendidas(&c.conn, &ana).unwrap().is_empty(), "{nome}: esquecida nos dois");
        assert_eq!(contar(c, "SELECT COUNT(*) FROM vocabulario_uso"), 2, "{nome}");
    }
    // Os documentos dos dois computadores contam juntos: um em A e outro em B.
    assert!(aprender(&a.conn, &ana, "venda-4", &textos(&["Juvinho"])).unwrap().is_empty());
    assert!(aprender(&b.conn, &ana, "venda-5", &textos(&["Juvinho"])).unwrap().is_empty());
    trocar(&mut a, &mut b);
    for (nome, c) in [("A", &a), ("B", &b)] {
        assert_eq!(chaves(aprendidas(&c.conn, &ana).unwrap()), vec!["juvinho"], "{nome}");
        assert_eq!(contar(c, do_corretor), 0, "{nome}");
    }
}

#[test]
fn t079_computador_de_versao_antiga_nao_recebe_o_vocabulario() {
    fora_do_dicionario("Juvinho");
    let (a, ana, _) = um_caixa();
    aprender(&a.conn, &ana, "venda-1", &textos(&["Juvinho"])).unwrap();
    esquecer(&a.conn, &ana, "Juvinho").unwrap();
    salvar_escolhas(&a.conn, &ana, &EscolhasEntrada { en_us: Some(false), ..Default::default() }).unwrap();
    let (lista, _) = sync::alteracoes_desde(&a.conn, 0, 500).unwrap();
    for tabela in ["vocabulario_uso", "vocabulario_esquecido", "usuario_preferencia"] {
        let alt = lista.iter().find(|x| x.tabela == tabela).unwrap_or_else(|| panic!("{tabela} viaja"));
        assert!(sync::incompatibilidade(40, alt).is_some(), "{tabela}: a 0.9.19 não tem a tabela");
        assert!(sync::incompatibilidade(41, alt).is_none(), "{tabela}");
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Pelos comandos das telas
// ---------------------------------------------------------------------------------------------------------------

fn chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let texto =
        apoio_chave::chamar(rustinho_nucleo::api::NAO_REPETIR, comando, &dados.to_string(), |d| s.chamar(comando, d));
    serde_json::from_str(&texto).expect("a resposta é JSON")
}

fn ok(s: &mut Servico, comando: &str, dados: Value) -> Value {
    let v = chamar(s, comando, dados.clone());
    assert_eq!(v["ok"], true, "{comando} {dados}: {v}");
    v["dados"].clone()
}

#[test]
fn pesquisa_preserva_codigo_anterior_em_expressao_aprendida() {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({
            "loja":"Loja de teste", "caixa":"Balcão", "nome":"Teste",
            "senha":"balcao-azul-2026", "senha2":"balcao-azul-2026"
        }),
    );
    for doc in ["os-1", "os-2"] {
        ok(&mut s, "corretor_aprender", json!({"documento":doc,"textos":["Juvinho do Fusca"]}));
    }
    let mut peca = ok(&mut s, "produto_novo", json!({}));
    peca["nome"] = json!("Peça de teste");
    peca["custo"] = json!("5");
    peca["codigo"] = json!("JUVINHO");
    ok(&mut s, "produto_salvar", peca);
    let texto = "JUVINHO do Fus";
    let pedir = |s: &mut Servico, pesquisa| {
        ok(s, "corretor_sugerir", json!({"texto":texto,"cursor":texto.len(),"pesquisa":pesquisa}))
    };
    let ficha = pedir(&mut s, false);
    assert!(ficha["sugestoes"].as_array().unwrap().iter().any(|x| x["inicio"] == 0), "{ficha}");
    let busca = pedir(&mut s, true);
    let lista = busca["sugestoes"].as_array().unwrap();
    assert!(!lista.is_empty() && lista.iter().all(|x| x["inicio"] == 11), "{busca}");

    let mut fornecedor = ok(&mut s, "pessoa_nova", json!({"papel":"fornecedor"}));
    fornecedor["nome"] = json!("Fornecedor de teste");
    let id = ok(&mut s, "pessoa_salvar", fornecedor)["id"].clone();
    let mut peca = ok(&mut s, "produto_novo", json!({}));
    peca["nome"] = json!("Porca de teste");
    peca["custo"] = json!("5");
    peca["codigo"] = json!("PNEUM-CD");
    peca["codigosFornecedor"] =
        json!([{"fornecedorId":id,"fornecedor":"Fornecedor de teste","codigo":"AB-ROLAM","antes":""}]);
    ok(&mut s, "produto_salvar", peca);
    for (t, cursor) in [("porca AB rolam", 14), ("porca AB rolam teste", 12), ("porca pneum CD", 11)] {
        let r = ok(&mut s, "corretor_sugerir", json!({"texto":t,"cursor":cursor,"pesquisa":true}));
        assert!(r["palavra"].is_null() && r["sugestoes"] == json!([]), "{t}: {r}");
    }
    let r = ok(&mut s, "corretor_sugerir", json!({"texto":"porca rolam","cursor":11,"pesquisa":true}));
    assert!(!r["sugestoes"].as_array().unwrap().is_empty(), "uma palavra fora do código segue livre");
}

#[test]
fn corretor_da_busca_obedece_as_escolhas_e_nao_toca_em_codigos() {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({
            "loja":"Loja de teste", "caixa":"Balcão", "nome":"Teste",
            "senha":"balcao-azul-2026", "senha2":"balcao-azul-2026"
        }),
    );
    let pedir = |s: &mut Servico, t: &str| {
        ok(s, "corretor_sugerir", json!({"texto": t, "cursor": t.encode_utf16().count(), "pesquisa":true}))
    };
    for t in ["pneum", "rolam", "paraf"] {
        let r = pedir(&mut s, t);
        eprintln!("{t}: {}", r["sugestoes"]);
        assert!(r["sugestoes"].as_array().is_some_and(|l| !l.is_empty()), "{t}: {r}");
    }
    let mut fornecedor = ok(&mut s, "pessoa_nova", json!({"papel":"fornecedor"}));
    fornecedor["nome"] = json!("Fornecedor de teste");
    let id = ok(&mut s, "pessoa_salvar", fornecedor)["id"].clone();
    let mut peca = ok(&mut s, "produto_novo", json!({}));
    peca["nome"] = json!("Peça de teste");
    peca["custo"] = json!("5");
    peca["codigo"] = json!("RO-LAM");
    peca["codigosFornecedor"] =
        json!([{"fornecedorId":id,"fornecedor":"Fornecedor de teste","codigo":"PAR-AF","antes":""}]);
    let salva = ok(&mut s, "produto_salvar", peca);
    assert_eq!(salva["codigo"], "RO-LAM");
    for t in ["rolam", "paraF", "RO-LAM", "par-af", "texto paraf", "RO LAM", "porca,rolam", "🚙:paraf", "kit/rolam"] {
        let r = pedir(&mut s, t);
        assert!(r["palavra"].is_null() && r["sugestoes"] == json!([]), "{t}: {r}");
    }
    let comum = ok(&mut s, "corretor_sugerir", json!({"texto":"rolam","cursor":5}));
    assert!(!comum["sugestoes"].as_array().unwrap().is_empty(), "outros campos permanecem iguais");
    for t in ["1234567890123", "PARAF-123", "123-pneum", "ROLAM/042", "C01-0001"] {
        let r = pedir(&mut s, t);
        assert_eq!(r["sugestoes"], json!([]), "{t}: {r}");
        assert_eq!(r["erradas"], json!([]), "{t}: {r}");
        assert!(r["palavra"].is_null(), "{t}: {r}");
    }
    ok(&mut s, "corretor_salvar", json!({"ligado":false,"ptBr":true,"enUs":true}));
    assert_eq!(pedir(&mut s, "pneum")["ligado"], false);
}

#[test]
fn r12_campo_cheio_busca_correcao_que_preserva_o_fim() {
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": "balcao-azul-2026", "senha2": "balcao-azul-2026" }),
    );
    ok(&mut s, "corretor_salvar", json!({ "ptBr": false, "enUs": true }));
    for maximo in [12, 11, 12] {
        let dados = json!({ "texto": "🚗 flie end", "cursor": 7, "maximo": maximo });
        let r = ok(&mut s, "corretor_sugerir", dados);
        let esperado = if maximo == 11 { "file" } else { "flier" };
        assert_eq!(
            r["sugestoes"][0],
            json!({"texto": esperado, "inicio": 3, "fim": 7, "aprendida": false, "chave": null}),
            "{r}"
        );
        for t in r["sugestoes"].as_array().unwrap() {
            assert!(t["texto"].as_str().unwrap().encode_utf16().count() + 7 <= maximo, "{r}");
        }
    }
    for doc in ["a", "b"] {
        let r = ok(&mut s, "corretor_aprender", json!({"documento": doc, "textos": ["fließ", "fliezq"]}));
        if doc == "b" {
            assert_eq!(r["aprendidas"], json!(["fließ", "fliezq"]));
        }
    }
    let dados = json!({"texto":"flie", "cursor":4, "maximo":5, "maiusculas":true});
    let r = ok(&mut s, "corretor_sugerir", dados);
    assert_eq!(r["sugestoes"][0]["texto"], "flier", "{r}");
    assert!(r["sugestoes"].as_array().unwrap().iter().all(|s| s["aprendida"] == false), "{r}");
}

#[test]
fn t079_comandos_do_corretor() {
    fora_do_dicionario("Juvinho");
    let mut s = Servico::em_memoria().unwrap();
    ok(
        &mut s,
        "configurar_inicio",
        json!({ "loja": "Loja Teste", "caixa": "Caixa 1", "nome": "Ana", "senha": "balcao-azul-2026", "senha2": "balcao-azul-2026" }),
    );
    assert_eq!(
        ok(&mut s, "corretor_ler", json!({})),
        json!({ "ligado": true, "ptBr": true, "enUs": true, "aprendidas": [] })
    );
    assert_eq!(
        ok(&mut s, "corretor_aprender", json!({ "documento": "venda-1", "textos": ["Juvinho"] }))["aprendidas"],
        json!([])
    );
    assert_eq!(
        ok(&mut s, "corretor_aprender", json!({ "documento": "venda-2", "textos": ["Juvinho"] }))["aprendidas"],
        json!(["Juvinho"])
    );
    let r = ok(&mut s, "corretor_sugerir", json!({ "texto": "Juv", "cursor": 3 }));
    assert_eq!(
        r["sugestoes"][0],
        json!({ "texto": "Juvinho", "inicio": 0, "fim": 3, "aprendida": true, "chave": "juvinho" })
    );
    assert_eq!(
        ok(&mut s, "corretor_sugerir", json!({})),
        json!({ "ligado": true, "erradas": [], "palavra": null, "sugestoes": [] })
    );
    let l = ok(&mut s, "corretor_ler", json!({}));
    assert_eq!(l["aprendidas"], json!([{ "chave": "juvinho", "termo": "Juvinho" }]));
    assert_eq!(ok(&mut s, "corretor_esquecer", json!({ "chave": "juvinho" })), json!({ "esquecidos": 2 }));
    let r = chamar(&mut s, "corretor_esquecer", json!({ "chave": "gato" }));
    assert_eq!(r["ok"], false);
    assert!(r["erro"].as_str().unwrap().contains("dicionário"), "{r}");
    let r = ok(&mut s, "corretor_salvar", json!({ "ptBr": false, "enUs": false }));
    assert_eq!(r, json!({ "ligado": false, "ptBr": false, "enUs": false, "aviso": vocabulario::TEXTO_SEM_IDIOMA }));
}

#[test]
fn r13_esquecer() {
    let (a, u, _) = um_caixa();
    salvar_escolhas(&a.conn, &u, &EscolhasEntrada { en_us: Some(false), ..Default::default() }).unwrap();
    for d in ["a", "b"] {
        aprender(&a.conn, &u, d, &textos(&["received"])).unwrap();
    }
    assert_eq!(chaves(aprendidas(&a.conn, &u).unwrap()), vec!["received"]);
    assert_eq!(esquecer(&a.conn, &u, "received").unwrap(), 2);
    assert!(aprendidas(&a.conn, &u).unwrap().is_empty());
    assert!(esquecer(&a.conn, &u, "received").is_err());
}

#[test]
fn r13_veto() {
    let (a, u, _) = um_caixa();
    salvar_escolhas(&a.conn, &u, &EscolhasEntrada { en_us: Some(false), ..Default::default() }).unwrap();
    for d in ["a", "b"] {
        aprender(&a.conn, &u, d, &textos(&["bullshit Juvinho"])).unwrap();
    }
    assert_eq!(contar(&a, "SELECT COUNT(*) FROM vocabulario_uso WHERE chave LIKE '%bullshit%'"), 0);
}

#[test]
fn r13_veto_antigo() {
    let (a, u, _) = um_caixa();
    for d in ["a", "b"] {
        a.conn
            .execute(
                "INSERT INTO vocabulario_uso VALUES (?1,?2,'bullshit','bullshit',?1,'2026-12-15')",
                rusqlite::params![d, u],
            )
            .unwrap();
    }
    let s = sugerir(&a.conn, &u, "bullshi", Some(7)).unwrap();
    assert!(!sugestoes(&s).iter().any(|(t, _)| t == "bullshit"));
}
