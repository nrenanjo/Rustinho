//! R12/D4. Dicionários reais, dados inventados e banco em memória.
#[cfg(not(debug_assertions))]
use std::time::{Duration, Instant};

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::corretor::vocabulario::{aprender, aprendidas, dicionarios, esquecer, sugerir};
use rustinho_nucleo::corretor::Idioma;
use serde_json::json;

const PT: &[Idioma] = &[Idioma::PtBr];
const AMBOS: &[Idioma] = &[Idioma::PtBr, Idioma::EnUs];

#[test]
fn r12_pecas_de_carro_caminhao_e_acessorios() {
    let dic = dicionarios().unwrap();
    for (prefixo, esperado) in [
        ("Rolam", "Rolamento"),
        ("ROLA", "ROLAMENTO"),
        ("pas", "pastilha"),
        ("amo", "amortecedor"),
        ("taco", "tacógrafo"),
        ("card", "cardã"),
        ("tap", "tapete"),
        ("LAMP", "LÂMPADA"),
    ] {
        let lista = dic.sugerir(prefixo, AMBOS);
        assert_eq!(lista.first().map(String::as_str), Some(esperado), "{prefixo} → {lista:?}");
        assert!(dic.palavra_correta(esperado, PT), "{esperado}");
    }
    assert!(!dic.sugerir("Rolam", &[Idioma::EnUs]).iter().any(|t| t == "Rolamento"));
    assert_eq!(dic.sugerir("aut", PT), ["automóvel", "automático", "automação", "autor"]);
}

#[test]
fn r12_troca_de_letras_prioriza_a_peca() {
    let dic = dicionarios().unwrap();
    assert_eq!(dic.sugerir("motro", PT), ["motor", "morto"]);
    assert_eq!(dic.sugerir("MOTRO", AMBOS), ["MOTOR", "MORTO"]);
}

#[test]
fn r12_regra_do_dicionario_e_letra_duplicada_disputam_as_mesmas_vagas() {
    let dic = dicionarios().unwrap();
    assert_eq!(dic.sugerir("friio", PT), ["freio", "frio"]);
    assert_eq!(dic.sugerir("FRIIO", AMBOS), ["FREIO", "FRIO"]);
}

#[test]
fn r12_duplicada_preserva_as_substituicoes_do_ingles() {
    let dic = dicionarios().unwrap();
    let en = &[Idioma::EnUs];
    assert_eq!(dic.sugerir("geet", en), ["get", "git", "jet"]);
    assert_eq!(dic.sugerir("GEET", en), ["GET", "GIT", "JET"]);
}

#[test]
fn r12_duplicada_nao_esconde_a_peca_com_letra_omitida() {
    let dic = dicionarios().unwrap();
    for (entrada, idiomas, peca, outra) in [("carrta", PT, "carreta", "carta"), ("CARRTA", AMBOS, "CARRETA", "CARTA")] {
        let lista = dic.sugerir(entrada, idiomas);
        assert_eq!(lista.first().map(String::as_str), Some(peca), "{lista:?}");
        assert!(lista.iter().any(|t| t == outra), "{lista:?}");
    }
}

#[test]
fn r12_duas_omissoes_priorizam_a_peca() {
    let dic = dicionarios().unwrap();
    assert_eq!(dic.sugerir("bagaeio", PT), ["bagageiro", "bagaceiro", "baganeiro", "bagateiro"]);
}

#[test]
fn r12_um_ou_dois_complementos_nao_precisam_de_correcoes() {
    let dic = dicionarios().unwrap();
    assert_eq!(dic.sugerir("Rolam", AMBOS), ["Rolamento"]);
    assert_eq!(dic.sugerir("motoris", AMBOS), ["motorista", "motorist"]);
    assert_eq!(dic.sugerir("cardã", PT), ["cardão", "cardão-rodado"]);

    // Sem complemento, a troca das duas últimas letras ainda recebe correção.
    let lista = dic.sugerir("motorits", &[Idioma::EnUs]);
    assert!(lista.iter().any(|t| t == "motorist"), "{lista:?}");
}

#[test]
fn r12_acento_da_palavra_inteira_antes_da_derivada() {
    let dic = dicionarios().unwrap();
    assert!(!dic.palavra_correta("eletrica", AMBOS));
    assert!(dic.palavra_correta("elétrica", PT));
    for (digitado, forma, derivada) in
        [("eletrica", "elétrica", "eletricamente"), ("Eletrica", "Elétrica", "Eletricamente")]
    {
        let lista = dic.sugerir(digitado, AMBOS);
        assert!(lista.starts_with(&[forma.to_owned(), derivada.to_owned()]), "{lista:?}");
    }
    assert_eq!(dic.sugerir("acao", PT)[0], "ação");
    assert!(dic.palavra_correta("cafe", PT));
    assert!(!dic.sugerir("cafe", PT).iter().any(|t| t == "café"));

    let b = Banco::em_memoria().unwrap();
    let r = sugerir(&b.conn, "ana", "🚗 Eletrica nova", Some(11)).unwrap();
    let primeira = json!({"texto": "Elétrica", "inicio": 3, "fim": 11, "aprendida": false, "chave": null});
    assert_eq!(r["sugestoes"][0], primeira);
    assert_eq!(r["sugestoes"][1]["texto"], "Eletricamente");
}

#[test]
fn r12_prefixo_respeita_os_acentos_digitados() {
    let dic = dicionarios().unwrap();
    for (digitado, primeira) in [("pás", "páscoa"), ("PÁS", "PÁSCOA"), ("pa\u{301}s", "páscoa")] {
        let lista = dic.sugerir(digitado, AMBOS);
        assert_eq!(lista.first().map(String::as_str), Some(primeira), "{digitado} → {lista:?}");
        assert!(lista.iter().all(|t| t.to_lowercase().starts_with("pás")), "{lista:?}");
    }
    let lista = dic.sugerir("automá", PT);
    assert_eq!(lista[0], "automático");
    assert!(!lista.iter().any(|t| t == "automação"), "{lista:?}");
    assert_eq!(dic.sugerir("automac", PT)[0], "automação");
}

#[test]
fn r12_acento_tambem_distingue_palavras_e_expressoes_aprendidas() {
    let b = Banco::em_memoria().unwrap();
    let textos = ["kit paszqx", "kit pászqy"].map(String::from);
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &textos).unwrap();
    }
    let termos = aprendidas(&b.conn, "ana").unwrap();
    for chave in ["paszqx", "pászqy", "kit paszqx", "kit pászqy"] {
        assert!(termos.iter().any(|a| a.chave == chave), "{chave} ausente em {termos:?}");
    }
    let r = sugerir(&b.conn, "ana", "kit pás", Some(7)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    assert_eq!(lista[0]["chave"], "pászqy", "{r}");
    assert_eq!(lista[1]["texto"], "páscoa", "{r}");
    assert_eq!(lista[2]["texto"], "páspalo", "{r}");
    assert_eq!(lista[3]["texto"], "pássalo", "{r}");
    assert!(!lista.iter().any(|s| s["texto"].as_str().unwrap().contains("paszqx")), "{r}");
    let r = sugerir(&b.conn, "ana", "kit pas", Some(7)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    assert_eq!(lista[0]["chave"], "paszqx", "{r}");
    assert_eq!(lista[1]["chave"], "pászqy", "{r}");
    assert_eq!(lista[2]["texto"], "pastilha", "{r}");
    assert!(lista.iter().all(|s| s["inicio"] == 4 && s["fim"] == 7), "{r}");

    // Com o prefixo aprendido, sobram vagas para as expressões.
    for doc in ["c", "d"] {
        aprender(&b.conn, "ana", doc, &["paszq".into()]).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "kit paszq", Some(9)).unwrap();
    assert_eq!(r["sugestoes"][2]["chave"], "kit paszqx", "{r}");
    assert_eq!(r["sugestoes"][3]["chave"], "kit pászqy", "{r}");
    for doc in ["e", "f"] {
        aprender(&b.conn, "ana", doc, &["pászq".into()]).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "kit pászq", Some(9)).unwrap();
    assert_eq!(r["sugestoes"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(r["sugestoes"][0]["chave"], "pászqy", "{r}");
    assert_eq!(r["sugestoes"][1]["chave"], "kit pászqy", "{r}");
}

#[test]
fn r12_base_seguida_da_derivada_sem_repetir_o_que_ja_foi_digitado() {
    let dic = dicionarios().unwrap();
    let lista = dic.sugerir("cert", AMBOS);
    assert!(lista.starts_with(&["certa".to_owned(), "certamente".to_owned()]), "{lista:?}");
    let lista = dic.sugerir("Certa", AMBOS);
    assert_eq!(lista.first().map(String::as_str), Some("Certamente"), "{lista:?}");
    assert!(!lista.iter().any(|t| t == "Certa"));
}

#[test]
fn r12_as_simples_vem_antes_do_corte_e_a_composta_continua_disponivel() {
    let dic = dicionarios().unwrap();
    for (prefixo, primeira) in [("para", "parafuso"), ("guarda", "guardar")] {
        let lista = dic.sugerir(prefixo, PT);
        assert_eq!(lista.len(), 4, "{lista:?}");
        assert_eq!(lista[0], primeira, "{lista:?}");
        assert!(lista.iter().all(|t| t.starts_with(prefixo) && !t.contains('-')), "{lista:?}");
    }
    let lista = dic.sugerir("junta", PT);
    assert_eq!(lista.len(), 4, "{lista:?}");
    assert_eq!(lista[0], "juntar", "{lista:?}");
    assert_eq!(lista[1], "juntadeira", "{lista:?}");
    assert!(lista[2..].iter().all(|t| t.contains('-')), "{lista:?}");
    let lista = dic.sugerir("para-ch", PT);
    assert_eq!(lista.first().map(String::as_str), Some("para-choque"), "{lista:?}");
}

#[test]
fn r12_aprendida_e_peca_nao_perdem_as_vagas_para_expressoes() {
    let b = Banco::em_memoria().unwrap();
    let textos = ["Rolazq azul", "Rolazq verde", "Rolazq preto", "Rola-zqx"].map(String::from);
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &textos).unwrap();
    }
    let termos = aprendidas(&b.conn, "ana").unwrap();
    for chave in ["rolazq", "rolazq azul", "rolazq verde", "rolazq preto", "rola-zqx"] {
        assert!(termos.iter().any(|a| a.chave == chave), "{chave} ausente em {termos:?}");
    }

    let r = sugerir(&b.conn, "ana", "🚗 Rola pronta", Some(7)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    assert_eq!(lista[0], json!({"texto": "Rolazq", "inicio": 3, "fim": 7, "aprendida": true, "chave": "rolazq"}));
    assert_eq!(lista[1], json!({"texto": "Rolamento", "inicio": 3, "fim": 7, "aprendida": false, "chave": null}));
    assert!(lista.iter().all(|s| !s["texto"].as_str().unwrap().contains([' ', '-'])), "{r}");

    let r = sugerir(&b.conn, "ana", "🚗 Rolazq azu", Some(13)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    assert_eq!(lista[0]["texto"], "azul", "{r}");
    assert!(lista.iter().all(|s| s["inicio"] == 10 && s["fim"] == 13), "{r}");
    for doc in ["c", "d"] {
        aprender(&b.conn, "ana", doc, &["azu".into()]).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "🚗 Rolazq azu", Some(13)).unwrap();
    assert_eq!(
        r["sugestoes"][0],
        json!({"texto": "Rolazq azul", "inicio": 3, "fim": 13, "aprendida": true, "chave": "rolazq azul"})
    );
    assert_eq!(esquecer(&b.conn, "ana", "rolazq").unwrap(), 2);
    let r = sugerir(&b.conn, "ana", "Rola", Some(4)).unwrap();
    assert_eq!(r["sugestoes"][0]["texto"], "Rolamento", "{r}");
}

#[test]
fn r12_rolamento_aprendido_ocupa_uma_so_vaga() {
    use rustinho_nucleo::corretor::vocabulario::{salvar_escolhas, EscolhasEntrada};

    let b = Banco::em_memoria().unwrap();
    let portugues = |ligado| {
        let pedido = EscolhasEntrada { pt_br: Some(ligado), ..Default::default() };
        salvar_escolhas(&b.conn, "ana", &pedido).unwrap();
    };
    portugues(false);
    let textos = ["Rolamzq", "Rolamzqx", "Rolamento", "Rolamzqxxx"].map(String::from);
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &textos).unwrap();
    }
    portugues(true);
    let r = sugerir(&b.conn, "ana", "Rolam", Some(5)).unwrap();
    let esperado =
        textos.map(|t| json!({"texto": t, "inicio": 0, "fim": 5, "aprendida": true, "chave": t.to_lowercase()}));
    assert_eq!(r["sugestoes"], json!(esperado));
}

#[test]
fn r12_quatro_expressoes_nao_escondem_a_peca() {
    let b = Banco::em_memoria().unwrap();
    let textos = ["kit tapazqx", "kit tapazqv", "kit tapazqw", "kit tapazqr", "jogo kit rolamzqx"].map(String::from);
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &textos).unwrap();
    }
    let termos = aprendidas(&b.conn, "ana").unwrap();
    assert_eq!(termos.iter().filter(|a| a.chave.starts_with("kit tap")).count(), 4);
    let r = sugerir(&b.conn, "ana", "🚗 kit tap novo", Some(10)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4);
    assert!(lista.iter().all(|s| s["inicio"] == 7 && s["fim"] == 10), "{r}");
    assert!(lista.iter().any(|s| s["aprendida"] == true), "{r}");
    assert!(lista.contains(&json!({"texto": "tapete", "inicio": 7, "fim": 10, "aprendida": false, "chave": null})));

    let r = sugerir(&b.conn, "ana", "jogo kit rolam", Some(14)).unwrap();
    assert_eq!(r["sugestoes"][0]["chave"], "rolamzqx", "{r}");
    assert_eq!(r["sugestoes"][1]["texto"], "rolamento", "{r}");
    assert_eq!(r["sugestoes"][2]["chave"], "jogo kit rolamzqx", "{r}");
    assert_eq!(r["sugestoes"][3]["chave"], "kit rolamzqx", "{r}");

    // Mesmo com quatro aprendidas simples, a peça e a expressão distinta têm vaga.
    for doc in ["c", "d"] {
        aprender(&b.conn, "ana", doc, &["Juvinho tapume".into()]).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "🚗 Juvinho tap novo", Some(14)).unwrap();
    assert_eq!(r["sugestoes"].as_array().unwrap().len(), 4, "{r}");
    assert_eq!(r["sugestoes"][0]["chave"], "tapazqr", "{r}");
    assert_eq!(r["sugestoes"][2]["texto"], "tapete", "{r}");
    assert_eq!(
        r["sugestoes"][3],
        json!({"texto": "Juvinho tapume", "inicio": 3, "fim": 14, "aprendida": true, "chave": "juvinho tapume"})
    );
}

#[test]
fn r12_reserva_pula_as_simples_que_ficaram_fora_do_balao() {
    let b = Banco::em_memoria().unwrap();
    let textos = ["kit tapazqr", "kit tapazqv", "kit tapazqw", "kit tapazqx", "kit tapazqz leve"].map(String::from);
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &textos).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "🚗 kit tap novo", Some(10)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    for (s, termo) in lista.iter().zip(["tapazqr", "tapazqv", "tapete"]) {
        assert_eq!(s["texto"], termo, "{r}");
        assert_eq!((s["inicio"].as_u64(), s["fim"].as_u64()), (Some(7), Some(10)), "{r}");
    }
    assert_eq!(
        lista[3],
        json!({"texto": "kit tapazqz leve", "inicio": 3, "fim": 10,
               "aprendida": true, "chave": "kit tapazqz leve"})
    );
}

#[test]
fn r12_reserva_a_primeira_expressao_com_edicao_distinta() {
    let b = Banco::em_memoria().unwrap();
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &["Juvinho automação leve".into()]).unwrap();
    }
    let r = sugerir(&b.conn, "ana", "🚗 Juvinho aut nova", Some(14)).unwrap();
    let lista = r["sugestoes"].as_array().unwrap();
    assert_eq!(lista.len(), 4, "{r}");
    for (s, termo) in lista.iter().zip(["automóvel", "automático", "automação"]) {
        assert_eq!(s, &json!({"texto": termo, "inicio": 11, "fim": 14, "aprendida": false, "chave": null}));
    }
    assert_eq!(
        lista[3],
        json!({"texto": "Juvinho automação leve", "inicio": 3, "fim": 14,
               "aprendida": true, "chave": "juvinho automação leve"})
    );
}

#[test]
fn r12_prefixo_repetido_substitui_o_intervalo_completo() {
    let b = Banco::em_memoria().unwrap();
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &["Juvinho Juvinho pintura".into()]).unwrap();
    }
    for texto in ["Juvinho Juvinho", "Juvinho Juv"] {
        let fim = texto.encode_utf16().count();
        let r = sugerir(&b.conn, "ana", texto, Some(fim)).unwrap();
        let frases: Vec<_> =
            r["sugestoes"].as_array().unwrap().iter().filter(|s| s["chave"] == "juvinho juvinho pintura").collect();
        assert_eq!(frases.len(), 1, "{r}");
        assert_eq!(frases[0]["inicio"], 0, "não duplicar o primeiro nome ao aceitar. {r}");
        assert_eq!(frases[0]["fim"], fim);
        let a = frases[0]["inicio"].as_u64().unwrap() as usize;
        let b = frases[0]["fim"].as_u64().unwrap() as usize;
        let aplicado = format!("{}{}{}", &texto[..a], frases[0]["texto"].as_str().unwrap(), &texto[b..]);
        assert_eq!(aplicado, "Juvinho Juvinho pintura");
    }
}

#[test]
fn r12_quarta_opcao_no_balao_mantem_a_ordem_e_o_intervalo_utf16() {
    let b = Banco::em_memoria().unwrap();
    let r = sugerir(&b.conn, "ana", "🚗 aut nova", Some(6)).unwrap();
    let esperado = ["automóvel", "automático", "automação", "autor"]
        .map(|texto| json!({"texto": texto, "inicio": 3, "fim": 6, "aprendida": false, "chave": null}));
    assert_eq!(r["sugestoes"], json!(esperado));
    assert_eq!(r["palavra"], json!({"inicio": 3, "fim": 6}));
}

#[test]
fn r12_ngramas_recuperam_flexao_com_erro_na_terminacao() {
    let lista = dicionarios().unwrap().sugerir("produqx", PT);
    assert!(lista.iter().any(|t| t == "produz"), "{lista:?}");
}

#[test]
fn r12_aproxima_quando_nao_basta_repor_letras() {
    let dic = dicionarios().unwrap();
    let lista = dic.sugerir("transmissxxn", &[Idioma::EnUs]);
    assert!(lista.iter().any(|t| t == "transmission"), "{lista:?}");
}

#[test]
#[cfg(not(debug_assertions))]
fn r12_tempo_por_tecla_com_dicionarios_quentes() {
    use rustinho_nucleo::corretor::BUSCAS_NGRAMAS;

    let b = Banco::em_memoria().unwrap();
    let termos: Vec<String> =
        (0..100u8).map(|i| format!("zqv{}{}", (b'a' + i / 26) as char, (b'a' + i % 26) as char)).collect();
    for doc in ["a", "b"] {
        aprender(&b.conn, "ana", doc, &termos).unwrap();
    }
    assert_eq!(aprendidas(&b.conn, "ana").unwrap().len(), termos.len());

    // Inclui a leitura das aprendidas e a resposta para o QML. Não inclui o temporizador da tela.
    let mut pior_p95 = Duration::ZERO;
    let mut registrar = |prefixo: &str, tipo: &str, mut tempos: Vec<Duration>| {
        assert_eq!(tempos.len(), 100);
        tempos.sort_unstable();
        pior_p95 = pior_p95.max(tempos[94]);
        let (p50, p95, max) = (tempos[49], tempos[94], tempos[99]);
        println!("{prefixo} {tipo}  n=100  p50={p50:?}  p95={p95:?}  máx={max:?}");
    };
    let mut primeiras = Vec::new();
    let prefixos = ["car", "para", "cert", "Rolam", "tac", "tap", "aut", "autom"];
    let erros = ["motorits", "freioo", "filtrp", "suspnsin", "friio", "produqx", "qzxwkjvf"];
    for prefixo in prefixos.into_iter().chain(["eletrica", "pás"]).chain(erros) {
        let cursor = Some(prefixo.encode_utf16().count());
        let consulta = || sugerir(&b.conn, "ana", prefixo, cursor).unwrap();
        let aquecimento = consulta();
        if erros.contains(&prefixo) {
            assert!(!dicionarios().unwrap().palavra_correta(prefixo, AMBOS), "{prefixo}");
            for s in aquecimento["sugestoes"].as_array().unwrap() {
                assert_eq!(s["aprendida"], false);
                assert!(!s["texto"].as_str().unwrap().starts_with(prefixo), "{prefixo} → {s}");
            }
        }
        assert_eq!(aquecimento["palavra"], json!({"inicio": 0, "fim": cursor.unwrap()}));
        let lista = &aquecimento["sugestoes"];
        match prefixo {
            "produqx" => assert!(lista.as_array().unwrap().iter().any(|s| s["texto"] == "produz"), "{lista}"),
            "qzxwkjvf" => assert_eq!(lista, &json!([])),
            _ => primeiras.push(lista[0]["texto"].clone()),
        }
        let mut repetidas = Vec::with_capacity(100);
        let mut tempos = Vec::with_capacity(100);
        for _ in 0..100 {
            dicionarios().unwrap().limpar_buscas_para_teste(prefixo);
            BUSCAS_NGRAMAS.set(0);
            let inicio = Instant::now();
            let r = consulta();
            tempos.push(inicio.elapsed());
            assert_eq!(r, aquecimento);
            if matches!(prefixo, "produqx" | "qzxwkjvf") {
                assert_eq!(BUSCAS_NGRAMAS.get(), AMBOS.len(), "busca por n-gramas de {prefixo}");
            }
            let inicio = Instant::now();
            let r = consulta();
            repetidas.push(inicio.elapsed());
            assert_eq!(r, aquecimento);
        }
        registrar(prefixo, "sem cache", tempos);
        registrar(prefixo, "repetida", repetidas);
    }
    assert_eq!(
        json!(primeiras),
        json!([
            "carro",
            "parafuso",
            "certa",
            "Rolamento",
            "tacógrafo",
            "tapete",
            "automóvel",
            "automóvel",
            "elétrica",
            "páscoa",
            "motorist",
            "freio",
            "filtro",
            "suspension",
            "freio"
        ])
    );
    // Cem grafias distintas que nenhum teste consultou, sem intervir no cache.
    let mut tempos = Vec::with_capacity(100);
    for termo in &termos {
        let palavra = format!("qzxwk{termo}");
        let cursor = Some(palavra.encode_utf16().count());
        BUSCAS_NGRAMAS.set(0);
        let inicio = Instant::now();
        let r = sugerir(&b.conn, "ana", &palavra, cursor).unwrap();
        tempos.push(inicio.elapsed());
        assert_eq!(BUSCAS_NGRAMAS.get(), AMBOS.len(), "{palavra} → {r}");
    }
    registrar("qzxwk", "inéditas", tempos);
    assert!(pior_p95 < Duration::from_millis(16), "pior p95 do núcleo em {pior_p95:?}");
}
