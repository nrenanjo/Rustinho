//! 025: o Laya nas buscas de peças e no assistente de XML, o que ele aprende e os três disjuntores.
//!
//! O arquivo de verdade (138 MB) não fica no código. Aqui ele é um arquivo que existe e não abre: vale então a comparação de
//! palavras, que é também o que o Rustinho faz se o arquivo estragar. As contas do Laya são conferidas contra o original em
//! `Rustinho-Laya/diagnostico/laya_leve`.
use std::path::PathBuf;
use std::sync::{mpsc, Mutex, MutexGuard};
use std::time::Duration;

use rustinho_nucleo::Servico;
#[path = "apoio/chave.rs"]
mod apoio_chave;
use serde_json::{json, Value};

/// O caminho do arquivo é do programa inteiro: um teste de cada vez.
static VEZ: Mutex<()> = Mutex::new(());

struct Loja {
    pasta: PathBuf,
    s: Servico,
    _vez: MutexGuard<'static, ()>,
}

impl Loja {
    fn nova(nome: &str, com_laya: bool) -> Loja {
        let vez = VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let pasta = std::env::temp_dir().join(format!("rustinho-laya-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&pasta);
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("laya.bin");
        if com_laya {
            std::fs::write(&arquivo, "não abre").unwrap();
        }
        std::env::set_var("RUSTINHO_LAYA", &arquivo);
        let s = Servico::abrir(&pasta.join("rustinho.db")).unwrap();
        let mut l = Loja { pasta, s, _vez: vez };
        l.ok(
            "configurar_inicio",
            json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": "balcao-azul-2026", "senha2": "balcao-azul-2026" }),
        );
        l
    }

    fn chamar(&mut self, cmd: &str, d: Value) -> Value {
        let s = &mut self.s;
        let r = apoio_chave::chamar(rustinho_nucleo::api::NAO_REPETIR, cmd, &d.to_string(), |x| s.chamar(cmd, x));
        serde_json::from_str(&r).unwrap()
    }

    fn ok(&mut self, cmd: &str, d: Value) -> Value {
        let r = self.chamar(cmd, d);
        assert_eq!(r["ok"], true, "{cmd}: {r}");
        r["dados"].clone()
    }

    /// Como a tela pede: fora da linha da janela.
    fn fora(&mut self, cmd: &str, d: Value) -> Value {
        let (tx, rx) = mpsc::channel::<String>();
        self.s.consultar("teste", cmd, &d.to_string(), Box::new(move |r| drop(tx.send(r))));
        let r: Value = serde_json::from_str(&rx.recv_timeout(Duration::from_secs(60)).unwrap()).unwrap();
        assert_eq!(r["ok"], true, "{cmd}: {r}");
        r["dados"].clone()
    }

    fn peca(&mut self, nome: &str, marca: &str) -> String {
        let mut f = self.ok("produto_novo", json!({}));
        f["nome"] = json!(nome);
        f["marca"] = json!(marca);
        f["precos"][0]["preco"] = json!("25,00");
        f["precos"][0]["lucro"] = json!("");
        self.ok("produto_salvar", f)["id"].as_str().unwrap().to_string()
    }

    fn pendencia(&self, id: &str, descricao: &str) {
        self.banco()
            .execute(
                "INSERT INTO xml_pendencia_identificacao (id, fornecedor_documento, codigo_fornecedor, codigo_compacto,
                        gtin_comercial, gtins_json, descricao, descricao_compacta, motivo, candidatos_json, situacao,
                        chave_nfe, valor_unitario, unidade, ncm, criado_em)
                 VALUES (?1, '11222333000181', 'AB-1', 'AB1', '', '[]', ?2, ?2, 'sem_vinculo', '[]', 'pendente',
                        '35260000000000000000550010000000011000000011', 0, 'UN', '', '2026-12-01T10:00:00Z')",
                [id, descricao],
            )
            .unwrap();
    }

    fn banco(&self) -> rusqlite::Connection {
        let c = rusqlite::Connection::open(self.pasta.join("rustinho.db")).unwrap();
        c.busy_timeout(Duration::from_secs(10)).unwrap();
        c
    }

    fn buscar(&mut self, texto: &str) -> (Vec<String>, Vec<String>) {
        let r = self.fora("laya_buscar", json!({ "texto": texto }));
        let ids = |v: &Value, onde: &str| {
            v.as_array().unwrap().iter().map(|x| x.pointer(onde).unwrap().as_str().unwrap().to_string()).collect()
        };
        (ids(&r["ordem"], ""), ids(&r["parecidas"], "/id"))
    }

    fn sugeridas(&mut self, pendencia: &str) -> Vec<String> {
        let r = self.fora("laya_sugerir", json!({ "id": pendencia }));
        r["sugestoes"].as_array().unwrap().iter().map(|x| x["id"].as_str().unwrap().to_string()).collect()
    }
}

impl Drop for Loja {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

fn vazio<T>() -> Vec<T> {
    Vec::new()
}

/// A busca comum acha pelas letras; ele acha também a peça escrita de outro jeito.
#[test]
fn acha_a_parecida_que_a_busca_comum_nao_acha() {
    let mut l = Loja::nova("parecida", true);
    let lona = l.peca("LONA DE FREIO TRASEIRA SCANIA 124", "FRASLE");
    l.peca("FILTRO DE AR VOLVO FH", "MANN");
    let comum = l.ok("produtos_buscar", json!({ "texto": "lona freio tras scania 124 frasle", "limite": 100 }));
    assert_eq!(comum["itens"].as_array().unwrap().len(), 1, "esta a busca comum já acha");
    let comum = l.ok("produtos_buscar", json!({ "texto": "lona fr tz scania 124", "limite": 100 }));
    assert_eq!(comum["itens"], json!([]), "esta não");
    let r = l.fora("laya_buscar", json!({ "texto": "lona fr tz scania 124" }));
    assert_eq!(r["parecidas"][0]["id"], json!(lona), "{r}");
    assert_eq!(r["parecidas"][0]["achou"], "Parecida", "a pessoa vê que não foi a busca comum que achou");
    assert_eq!(r["parecidas"][0]["preco"], "25,00", "a linha vem pronta para a lista");
    assert_eq!(l.buscar("bomba de agua").1, vazio::<String>(), "sem peça parecida, não inventa");
}

/// A primeira resposta não espera a leitura do Laya, e diz se ainda vale a pena esperar por ela.
#[test]
fn responde_em_dois_tempos() {
    let mut l = Loja::nova("tempos", true);
    let ids: Vec<String> =
        ["VOLVO", "SCANIA"].iter().map(|c| l.peca(&format!("CORREIA DO ALTERNADOR {c}"), "GATES")).collect();
    let mut pedir = |texto: &str, rapido: bool| l.fora("laya_buscar", json!({ "texto": texto, "rapido": rapido }));
    let r = pedir("correia alternador", true);
    assert_eq!((r["ordem"].as_array().unwrap().len(), &r["falta"]), (2, &json!(true)), "as duas empatam: {r}");
    assert_eq!(pedir("correia alternador", false)["falta"], false, "a segunda resposta é a última");
    assert_eq!(pedir("correia alternador volvo", true)["ordem"][0], json!(ids[0]));
    assert_eq!(pedir("640", true)["falta"], false, "um código não espera nada");
    l.ok("laya_aprender", json!({ "texto": "correia alternador", "produtoId": ids[1] }));
    let r = l.fora("laya_buscar", json!({ "texto": "correia alternador", "rapido": true }));
    assert_eq!((&r["ordem"][0], &r["falta"]), (&json!(ids[1]), &json!(false)), "a pessoa já ensinou: {r}");
}

/// Procurar por código, ou por nada, fica como sempre foi.
#[test]
fn nao_mexe_em_busca_por_codigo() {
    let mut l = Loja::nova("codigo", true);
    let a = l.peca("FILTRO DE OLEO PSL 640", "TECFIL");
    l.peca("FILTRO DE OLEO PSL 562", "TECFIL");
    let codigo = l.ok("produto_abrir", json!({ "id": a }))["codigo"].as_str().unwrap().to_string();
    for texto in ["", " ", "640", "562 640", codigo.as_str()] {
        assert_eq!(l.buscar(texto), (vazio(), vazio()), "{texto:?}");
    }
    assert_eq!(l.buscar("filtro oleo").0.len(), 2, "com palavras, ele arruma");
}

/// A escolha de uma pessoa põe a peça na frente na próxima vez, com as palavras em qualquer ordem.
#[test]
fn aprende_com_a_escolha() {
    let mut l = Loja::nova("aprende", true);
    let ids: Vec<String> =
        (1..=12).map(|n| l.peca(&format!("CORREIA DO ALTERNADOR {n:02} MERCEDES"), "GATES")).collect();
    let antes = l.buscar("correia alternador").0;
    assert_ne!(antes[0], ids[10]);
    l.ok("laya_aprender", json!({ "texto": "Correia do Alternador", "produtoId": ids[10] }));
    assert_eq!(l.buscar("alternador correia").0[0], ids[10], "a 11ª da lista passa para a frente");
    assert_eq!(l.buscar("correia gates").0[0], antes[0], "outro texto não muda");
    assert_eq!(l.ok("laya_ler", json!({}))["aprendidas"], 1);
    // Só o que a pessoa procurou por palavras: um código não ensina nada.
    l.ok("laya_aprender", json!({ "texto": "12345", "produtoId": ids[0] }));
    l.ok("laya_aprender", json!({ "texto": "correia", "produtoId": "" }));
    assert_eq!(l.ok("laya_ler", json!({}))["aprendidas"], 1);
}

/// Aprender e desligar só gravam na tabela dele e na configuração deste computador: nada de peça, estoque ou preço, e nada que
/// vá para os outros caixas.
#[test]
fn o_que_aprende_fica_neste_computador() {
    let mut l = Loja::nova("local", true);
    let id = l.peca("AMORTECEDOR DIANTEIRO CONSTELLATION", "COFAP");
    let linhas = |l: &Loja| -> Vec<(String, i64)> {
        let b = l.banco();
        let mut c = b.prepare("SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name").unwrap();
        let nomes: Vec<String> = c.query_map([], |x| x.get(0)).unwrap().map(Result::unwrap).collect();
        let conta = |n: &str| b.query_row(&format!("SELECT COUNT(*) FROM \"{n}\""), [], |x| x.get(0)).unwrap();
        nomes.iter().map(|n| (n.clone(), conta(n))).collect()
    };
    let (peca, antes) = (l.ok("produto_abrir", json!({ "id": id })), linhas(&l));
    l.ok("laya_aprender", json!({ "texto": "amortecedor diant", "produtoId": id }));
    l.ok("laya_salvar", json!({ "buscas": false }));
    let mudou: Vec<String> = antes.into_iter().zip(linhas(&l)).filter(|(a, d)| a != d).map(|(a, _)| a.0).collect();
    assert_eq!(mudou, ["config", "laya_escolha"]);
    assert_eq!(l.ok("produto_abrir", json!({ "id": id })), peca);
}

/// Cada disjuntor desliga só a parte dele, e nenhum pede a senha do gerente.
#[test]
fn os_disjuntores() {
    let mut l = Loja::nova("disjuntor", true);
    let id = l.peca("CUICA DE FREIO 30/30 MERCEDES", "KNORR");
    l.pendencia("p1", "CUICA FREIO 30/30 MERCEDES KNORR");
    l.ok(
        "usuario_salvar",
        json!({ "id": "", "nome": "Bia", "senha": "1111", "senha2": "1111", "gerente": false, "ativo": true }),
    );
    let bia = l.ok("usuarios_entrada", json!({})).as_array().unwrap().iter().find(|u| u["nome"] == "Bia").unwrap()
        ["id"]
        .clone();
    l.ok("sair", json!({}));
    l.ok("entrar", json!({ "id": bia, "senha": "1111" }));

    let r = l.ok("laya_ler", json!({}));
    assert_eq!((&r["disponivel"], &r["buscas"], &r["assistente"]), (&json!(true), &json!(true), &json!(true)));
    assert_eq!(
        (&r["seguir"], &r["velocidade"]),
        (&json!(true), &json!("")),
        "segue o computador; nada foi medido ainda"
    );
    assert_eq!(l.buscar("cuica").0, [id.clone()]);
    assert_eq!(l.sugeridas("p1"), [id.clone()]);

    let r = l.ok("laya_salvar", json!({ "buscas": false }));
    assert_eq!((&r["buscas"], &r["assistente"]), (&json!(false), &json!(true)));
    assert_eq!(l.buscar("cuica"), (vazio(), vazio()));
    l.ok("laya_aprender", json!({ "texto": "cuica", "produtoId": id }));
    assert_eq!(l.ok("laya_ler", json!({}))["aprendidas"], 0, "desligado, não aprende");
    assert_eq!(l.sugeridas("p1"), [id.clone()], "o assistente continua");

    let r = l.ok("laya_salvar", json!({ "seguir": false }));
    assert_eq!((&r["buscas"], &r["assistente"], &r["seguir"]), (&json!(false), &json!(true), &json!(false)));

    l.ok("laya_salvar", json!({ "buscas": true, "assistente": false }));
    assert_eq!(l.sugeridas("p1"), vazio::<String>());
    assert_eq!(l.buscar("cuica").0, [id]);
}

/// No assistente, ele sugere a peça igual e cala quando não há; o que a pessoa já ligou antes ensina o nome do fornecedor.
#[test]
fn sugere_no_assistente() {
    let mut l = Loja::nova("assistente", true);
    let tambor = l.peca("TAMBOR DE FREIO DIANTEIRO VOLVO FH", "DURAMETAL");
    let mola = l.peca("GRAMPO DA MOLA TRASEIRA", "RASSINI");
    l.pendencia("igual", "TAMBOR FREIO DIANT VOLVO FH DURAMETAL");
    l.pendencia("outra", "TAMBOR FREIO TRAS VOLVO FH DURAMETAL");
    l.pendencia("nada", "SENSOR DE PRESSAO DO COMMON RAIL");
    let r = l.fora("laya_sugerir", json!({ "id": "igual" }));
    assert_eq!(r["sugestoes"][0]["id"], json!(tambor), "{r}");
    assert_eq!(r["sugestoes"][0]["achou"], "Sugestão do Laya");
    assert_eq!(l.sugeridas("outra"), vazio::<String>(), "traseiro não é dianteiro");
    assert_eq!(l.sugeridas("nada"), vazio::<String>());
    // Um serviço de mesmo nome não recebe a mercadoria da nota.
    l.pendencia("servico", "TROCA DE LONA DE FREIO");
    let mut f = l.ok("produto_novo", json!({}));
    f["nome"] = json!("TROCA DE LONA DE FREIO");
    f["tipo"] = json!("servico");
    f["precos"][0]["preco"] = json!("90,00");
    f["precos"][0]["lucro"] = json!("");
    l.ok("produto_salvar", f);
    assert_eq!(l.sugeridas("servico"), vazio::<String>());
    assert_eq!(l.sugeridas("não existe mais"), vazio::<String>());

    l.pendencia("antiga", "PARAF U ESPIGAO 22X400");
    l.pendencia("nova", "PARAF. U ESPIGAO 22 X 400");
    assert_eq!(l.sugeridas("nova"), vazio::<String>(), "o nome do fornecedor não lembra o da loja");
    l.banco()
        .execute(
            "UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?1,
                    resolvido_em = '2026-12-02T10:00:00Z' WHERE id = 'antiga'",
            [&mola],
        )
        .unwrap();
    assert_eq!(l.sugeridas("nova"), [mola], "alguém já ligou essa descrição a uma peça");
}

/// Sem o arquivo do Laya, o Rustinho é o de sempre: nada novo aparece, nada falha.
#[test]
fn sem_o_arquivo_nada_muda() {
    let mut l = Loja::nova("sem", false);
    let id = l.peca("LONA DE FREIO TRASEIRA SCANIA 124", "FRASLE");
    l.pendencia("p1", "LONA FREIO TRASEIRA SCANIA 124 FRASLE");
    assert_eq!(l.ok("laya_ler", json!({}))["disponivel"], false);
    assert_eq!(l.buscar("lona freio"), (vazio(), vazio()));
    assert_eq!(l.sugeridas("p1"), vazio::<String>());
    l.ok("laya_aprender", json!({ "texto": "lona freio", "produtoId": id }));
}

#[test]
fn revisao_apagada_nao_volta_com_as_inativas() {
    let mut l = Loja::nova("apagada", true);
    let id = l.peca("LONA FREIO", "");
    l.pendencia("antiga", "LONA FREIO");
    l.banco().execute("UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?1", [&id]).unwrap();
    l.ok("laya_aprender", json!({ "texto": "lona", "produtoId": id }));
    l.ok("produto_apagar", json!({ "id": id }));
    let r = l.fora("laya_buscar", json!({ "texto": "lona", "inativas": true }));
    assert_eq!(r["ordem"], json!([]));
    assert_eq!(r["parecidas"], json!([]));
}

#[test]
fn revisao_so_a_pendencia_aberta_recebe_sugestao() {
    let mut l = Loja::nova("resolvida", true);
    let id = l.peca("LONA FREIO", "");
    l.pendencia("p", "LONA FREIO");
    assert_eq!(l.sugeridas("p"), [id.clone()]);
    l.banco().execute("UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', produto_id = ?1", [&id]).unwrap();
    assert!(l.sugeridas("p").is_empty());
}

#[test]
fn revisao_codigo_interno_de_outro_fornecedor_nao_liga_pecas() {
    let mut l = Loja::nova("fornecedor", true);
    let id = l.peca("CORREIA ALTERNADOR", "");
    l.pendencia("antiga", "CORREIA ALTERNADOR");
    l.pendencia("atual", "FILTRO OLEO");
    let b = l.banco();
    b.execute("UPDATE xml_pendencia_identificacao SET codigo_fornecedor = 'ZZ12345', codigo_compacto = 'ZZ12345'", [])
        .unwrap();
    b.execute(
        "UPDATE xml_pendencia_identificacao SET situacao = 'resolvida', fornecedor_documento = 'OUTRO', produto_id = ?1
          WHERE id = 'antiga'",
        [&id],
    )
    .unwrap();
    assert!(l.sugeridas("atual").is_empty());
}

#[test]
fn revisao_cadastro_muda_sem_mudar_a_maior_data() {
    let mut l = Loja::nova("cadastro", true);
    let id = l.peca("LONA FREIO", "");
    l.pendencia("p", "LONA FREIO");
    let b = l.banco();
    // Um outro registro tem data posterior à da alteração que acaba de chegar.
    rustinho_nucleo::banco::registrar_funcoes(&b).unwrap();
    l.peca("CORREIA ALTERNADOR", "");
    b.execute("UPDATE produto SET atualizado_em = '2099-01-01' WHERE id <> ?1", [&id]).unwrap();
    assert_eq!(l.sugeridas("p"), [id.clone()]);
    let mut ficha = l.ok("produto_abrir", json!({ "id": id }));
    ficha["nome"] = json!("FILTRO OLEO");
    l.ok("produto_salvar", ficha);
    assert!(l.sugeridas("p").is_empty(), "o nome antigo ficou na memória");
}

#[test]
fn revisao_sem_arquivo_nao_guarda_o_texto() {
    let mut l = Loja::nova("sem_aprender", false);
    let id = l.peca("LONA FREIO", "");
    l.ok("laya_aprender", json!({ "texto": "lona", "produtoId": id }));
    assert_eq!(l.ok("laya_ler", json!({}))["aprendidas"], 0);
}

#[test]
fn revisao_arquivo_estragado_nao_promete_leitura() {
    let mut l = Loja::nova("falha", true);
    l.peca("LONA FREIO", "");
    l.pendencia("p", "LONA FREIO");
    assert_eq!(l.sugeridas("p").len(), 1, "continua a comparação de palavras");
    assert_eq!(l.ok("laya_ler", json!({}))["soPalavras"], true);
}

#[test]
fn revisao_dimensoes_diferentes_com_a_mesma_aplicacao() {
    let mut l = Loja::nova("medidas", true);
    let id = l.peca("RETENTOR CUBO RODA TRASEIRO EIXO 1620 110X140X12", "");
    l.pendencia("igual", "RETENTOR CUBO RODA TRASEIRO EIXO 1620 110 X 140 X 12");
    l.pendencia("outra", "RETENTOR CUBO RODA TRASEIRO EIXO 1620 110 X 140 X 15");
    assert_eq!(l.sugeridas("igual"), [id]);
    assert!(l.sugeridas("outra").is_empty(), "altura diferente");
}

#[test]
fn revisao_codigo_em_conferencia_nao_cede_a_vez_ao_nome() {
    let mut l = Loja::nova("confirmar", true);
    let id = l.peca("SAPATA", "");
    l.peca("LONA 12", "");
    let b = l.banco();
    rustinho_nucleo::banco::registrar_funcoes(&b).unwrap();
    b.execute("UPDATE produto SET codigo = 'LONA-12', codigo_validado = 0 WHERE id = ?1", [&id]).unwrap();
    rustinho_nucleo::produtos::atualizar_indice_busca(&b, &id).unwrap();
    let comum = l.ok("produtos_buscar", json!({ "texto": "lona 12" }));
    assert_eq!(comum["itens"][0]["id"], id);
    assert_eq!(comum["itens"][0]["codigoExato"], false, "o leitor não pode escolher sozinho");
    assert_eq!(l.buscar("lona 12"), (vazio(), vazio()));
}
