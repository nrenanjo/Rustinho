//! 024 T005 (`02a` §3.2 e `02f` §7.3, N7, N10 e N14), pelos comandos que as telas usam: o motivo do descarte ainda não
//! confirmado, o aviso do trabalho de um usuário desativado, o caixa que entrou na loja e a anotação do gerente ligada ao
//! rascunho do usuário desativado. Dados de mentira.

use std::path::{Path, PathBuf};

use rustinho_nucleo::Servico;
use serde_json::{json, Value};

const SENHA: &str = "balcao-azul-2026";

struct Loja {
    s: Option<Servico>,
    pasta: PathBuf,
    n: i64,
}

impl Drop for Loja {
    fn drop(&mut self) {
        self.s.take();
        let _ = std::fs::remove_dir_all(&self.pasta);
    }
}

impl Loja {
    /// Ana e Caio (gerentes), Bruno e Dora. Quem fica conectada é a Ana.
    fn nova() -> Loja {
        let pasta = std::env::temp_dir().join(format!("rustinho-024-t005-{}", rustinho_nucleo::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let s = Servico::abrir(&pasta.join("rustinho.db")).unwrap();
        let mut l = Loja { s: Some(s), pasta, n: 0 };
        let inicio = json!({ "loja": "Loja", "caixa": "Caixa 1", "nome": "Ana", "senha": SENHA, "senha2": SENHA });
        l.ok("configurar_inicio", inicio);
        for (nome, gerente) in [("Caio", true), ("Bruno", false), ("Dora", false)] {
            let usuario = json!({ "nome": nome, "senha": SENHA, "senha2": SENHA, "gerente": gerente, "ativo": true,
                                  "senha_gerente": SENHA });
            l.ok("usuario_salvar", usuario);
        }
        l
    }

    fn reabrir(&mut self, nome: &str) {
        self.s.take();
        self.s = Some(Servico::abrir(&self.pasta.join("rustinho.db")).unwrap());
        self.entrar(nome);
    }

    fn entrar(&mut self, nome: &str) {
        let lista = self.ok("usuarios_entrada", json!({}));
        let quem = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["id"].clone();
        self.ok("sair", json!({}));
        self.ok("entrar", json!({ "id": quem, "senha": SENHA }));
    }

    fn chamar(&mut self, comando: &str, mut dados: Value) -> Value {
        // A tela manda uma chave para cada operação que não se repete, e confirma que mostrou o resultado.
        self.n += 1;
        if rustinho_nucleo::api::NAO_REPETIR.contains(&comando) && dados["chaveOperacao"].is_null() {
            dados["chaveOperacao"] = json!(format!("chave-{}", self.n));
        }
        let s = self.s.as_mut().unwrap();
        let r = serde_json::from_str(&s.chamar(comando, &dados.to_string())).unwrap();
        s.chamar("entrega_confirmar", "{}");
        r
    }

    fn ok(&mut self, comando: &str, dados: Value) -> Value {
        let r = self.chamar(comando, dados.clone());
        assert_eq!(r["ok"], true, "{comando} {dados}: {r}");
        r["dados"].clone()
    }

    /// A recusa: o texto e o campo.
    fn erro(&mut self, comando: &str, dados: Value) -> (String, Value) {
        let r = self.chamar(comando, dados.clone());
        assert_eq!(r["ok"], false, "{comando} {dados} devia ser recusado: {r}");
        (r["erro"].as_str().unwrap().to_string(), r["campo"].clone())
    }

    fn banco(&self) -> rusqlite::Connection {
        let c = rusqlite::Connection::open(self.pasta.join("rustinho.db")).unwrap();
        c.busy_timeout(std::time::Duration::from_secs(10)).unwrap();
        rustinho_nucleo::banco::registrar_funcoes(&c).unwrap();
        c
    }

    fn sql(&self, sql: &str) {
        self.banco().execute_batch(sql).unwrap();
    }

    fn numero(&self, sql: &str) -> i64 {
        self.banco().query_row(sql, [], |l| l.get(0)).unwrap()
    }

    fn historico(&self, acao: &str) -> Vec<String> {
        let c = self.banco();
        let mut st = c.prepare("SELECT detalhes FROM auditoria WHERE acao = ?1 ORDER BY quando, id").unwrap();
        let linhas = st.query_map([acao], |l| l.get::<_, String>(0)).unwrap();
        linhas.map(Result::unwrap).collect()
    }

    fn ativo(&mut self, nome: &str, ativo: bool) {
        let lista = self.ok("usuarios_listar", json!({}));
        let u = lista.as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap().clone();
        let salvar = json!({ "id": u["id"], "nome": nome, "gerente": u["gerente"], "ativo": ativo });
        self.ok("usuario_salvar", salvar);
    }

    /// O Bruno guarda este rascunho e é desativado. Quem fica conectada é a Ana.
    fn do_bruno(&mut self, tipo: &str, titulo: &str, estado: Value) -> String {
        self.entrar("Bruno");
        let id = self.guardar(json!({ "tipo": tipo, "titulo": titulo, "estado": estado }));
        self.entrar("Ana");
        self.ativo("Bruno", false);
        id
    }

    fn guardar(&mut self, dados: Value) -> String {
        self.ok("trabalho_guardar", dados)["id"].as_str().unwrap().to_string()
    }

    /// Uma lista do painel dos Rascunhos ("meus" ou "deUsuariosDesativados").
    fn painel(&mut self, lista: &str) -> Vec<Value> {
        self.ok("trabalho_listar", json!({}))[lista].as_array().unwrap().clone()
    }

    fn linha(&mut self, lista: &str, id: &str) -> Option<Value> {
        self.painel(lista).into_iter().find(|r| r["id"] == id)
    }

    fn aviso(&mut self, id: &str) -> Option<Value> {
        self.ok("avisos_do_dia", json!({})).as_array().unwrap().iter().find(|a| a["id"] == id).cloned()
    }
}

// ------------------------------------------------------------- o motivo ainda não confirmado

#[test]
fn t005_o_motivo_fica_preso_ao_rascunho() {
    let mut l = Loja::nova();
    let id = l.guardar(json!({ "tipo": "venda", "titulo": "Carrinho", "estado": { "itens": [1] }, "anotar": true }));
    let outro = l.guardar(json!({ "tipo": "peca", "titulo": "Vela", "estado": { "nome": "Vela" }, "anotar": true }));
    let antes = l.linha("meus", &id).unwrap();
    assert_eq!(antes["motivoDescarte"], "");

    l.ok("trabalho_motivo_guardar", json!({ "id": id, "motivo": "O cliente desistiu " }));
    l.reabrir("Ana");
    let depois = l.linha("meus", &id).unwrap();
    assert_eq!(depois["motivoDescarte"], "O cliente desistiu ", "volta preenchido, também depois de fechar e abrir");
    assert_eq!(l.linha("meus", &outro).unwrap()["motivoDescarte"], "", "é daquele rascunho");
    // Não é outro rascunho, e o rascunho continua como estava.
    assert_eq!(l.painel("meus").len(), 2);
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 2);
    for campo in ["resumoSha256", "atualizadoEm", "titulo", "situacao"] {
        assert_eq!(depois[campo], antes[campo], "{campo}");
    }
    assert!(l.historico("trabalho.descartar").is_empty(), "escrever o motivo não descarta");

    // Escrito de novo, vale o último; apagado, sai.
    l.ok("trabalho_motivo_guardar", json!({ "id": id, "motivo": "Venda feita por telefone" }));
    assert_eq!(l.linha("meus", &id).unwrap()["motivoDescarte"], "Venda feita por telefone");
    l.ok("trabalho_motivo_guardar", json!({ "id": id, "motivo": "  " }));
    assert_eq!(l.linha("meus", &id).unwrap()["motivoDescarte"], "");

    // Continuar o rascunho não perde o motivo; descartar com ele grava no histórico e não deixa sobra.
    l.ok("trabalho_motivo_guardar", json!({ "id": id, "motivo": "O cliente desistiu" }));
    l.ok("trabalho_guardar", json!({ "id": id, "tipo": "venda", "titulo": "Carrinho", "estado": { "itens": [1, 2] } }));
    assert_eq!(l.linha("meus", &id).unwrap()["motivoDescarte"], "O cliente desistiu");
    l.ok("trabalho_descartar", json!({ "id": id, "motivo": "O cliente desistiu" }));
    assert!(l.historico("trabalho.descartar")[0].contains("Motivo: O cliente desistiu"));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho_motivo"), 0);
}

#[test]
fn t005_o_motivo_e_de_quem_escreve() {
    let mut l = Loja::nova();
    let id = l.guardar(json!({ "tipo": "venda", "titulo": "Carrinho", "estado": { "itens": [1] } }));
    l.entrar("Bruno");
    l.erro("trabalho_motivo_guardar", json!({ "id": id, "motivo": "Não é meu" }));
    l.erro("trabalho_motivo_guardar", json!({ "id": "sumiu", "motivo": "Não existe" }));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho_motivo"), 0);

    // No de um usuário desativado, cada gerente com o seu.
    let do_bruno = l.do_bruno("venda", "Carrinho", json!({ "itens": [1] }));
    l.ok("trabalho_motivo_guardar", json!({ "id": do_bruno, "motivo": "Motivo da Ana" }));
    l.entrar("Dora");
    l.erro("trabalho_motivo_guardar", json!({ "id": do_bruno, "motivo": "Não é gerente" }));
    l.entrar("Caio");
    assert_eq!(l.linha("deUsuariosDesativados", &do_bruno).unwrap()["motivoDescarte"], "", "o Caio não vê o da Ana");
    l.entrar("Ana");
    assert_eq!(l.linha("deUsuariosDesativados", &do_bruno).unwrap()["motivoDescarte"], "Motivo da Ana");

    // Até 200 letras: o que passa é recusado, e o que já estava guardado continua.
    let (_, campo) = l.erro("trabalho_motivo_guardar", json!({ "id": do_bruno, "motivo": "é".repeat(201) }));
    assert_eq!(campo, "motivo");
    assert_eq!(l.linha("deUsuariosDesativados", &do_bruno).unwrap()["motivoDescarte"], "Motivo da Ana");
    l.ok("trabalho_motivo_guardar", json!({ "id": do_bruno, "motivo": "é".repeat(200) }));
    // Um convite colado por engano não vai ao disco, e a resposta diz.
    let r = l.ok("trabalho_motivo_guardar", json!({ "id": do_bruno, "motivo": "li ABCDE-FGHJK-LMNPQ-RSTUV-WXYZ2-3" }));
    assert_eq!(r, json!({ "guardado": true, "retirados": ["motivo"] }));
    assert_eq!(l.linha("deUsuariosDesativados", &do_bruno).unwrap()["motivoDescarte"], "li ");
}

// ------------------------------------------------------------- o aviso do usuário desativado

const DESATIVADO: &str = "rascunhos_desativados";

#[test]
fn t005_o_trabalho_de_um_usuario_desativado_avisa_so_o_gerente() {
    let mut l = Loja::nova();
    l.entrar("Bruno");
    let carrinho =
        json!({ "tipo": "venda", "titulo": "Marina Costa, 1.234,56", "estado": { "cliente": "Marina Costa" } });
    let id = l.guardar(carrinho);
    l.entrar("Ana");
    assert_eq!(l.aviso(DESATIVADO), None, "com o Bruno ativo, é assunto dele");
    l.ativo("Bruno", false);
    let a = l.aviso(DESATIVADO).expect("o Bruno foi desativado");
    assert_eq!(a["frase"], "Há um carrinho guardado por um usuário desativado.");
    assert_eq!((&a["classe"], &a["grave"], &a["parado"]), (&json!("acao"), &json!(false), &json!(false)));
    let b = &a["botoes"][0];
    assert_eq!(
        (&b["nome"], &b["funcao"], &b["alvo"]),
        (&json!("Abrir como gerente"), &json!("rascunhos"), &json!(format!("trabalho:{id}")))
    );
    assert_eq!(a["botoes"].as_array().unwrap().len(), 1);
    for segredo in ["Marina", "1.234,56", "Bruno"] {
        assert!(!a.to_string().contains(segredo), "só o tipo e a quantidade: {segredo} em {a}");
    }
    l.entrar("Dora");
    assert_eq!(l.aviso(DESATIVADO), None, "quem não é gerente não recebe");
    l.entrar("Caio");
    assert!(l.aviso(DESATIVADO).is_some(), "todo gerente recebe");

    // Mais de um, de tipos diferentes: só a quantidade.
    let c = l.banco();
    for (n, tipo) in [("t2", "os"), ("t3", "peca")] {
        c.execute(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, titulo, estado_json, resumo_sha256,
                 criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms)
             SELECT ?1, usuario_id, dispositivo_origem, ?2, 'x', estado_json, resumo_sha256, criado_em, atualizado_em, 1, 1
               FROM trabalho WHERE id = ?3",
            [n, tipo, &id],
        )
        .unwrap();
    }
    drop(c);
    let a = l.aviso(DESATIVADO).unwrap();
    assert_eq!(a["frase"], "Há 3 trabalhos guardados por usuários desativados.");
    assert_eq!((&a["botoes"][0]["nome"], &a["botoes"][0]["alvo"]), (&json!("Ver os rascunhos"), &json!("")));

    // O Bruno voltou: o assunto é dele de novo.
    l.ativo("Bruno", true);
    assert_eq!(l.aviso(DESATIVADO), None);
}

/// O que já foi concluído não espera ninguém, e o que não abre mais não oferece "Abrir como gerente".
#[test]
fn t005_o_concluido_e_o_ilegivel_do_usuario_desativado() {
    let mut l = Loja::nova();
    let id = l.do_bruno("pessoa", "Marina", json!({ "nome": "Marina" }));
    assert_eq!(
        l.aviso(DESATIVADO).unwrap()["frase"],
        "Há um cadastro de cliente ou fornecedor guardado por um usuário desativado."
    );
    l.sql(&format!("UPDATE trabalho SET estado_json = '{{\"nome\":' WHERE id = '{id}';"));
    let a = l.aviso(DESATIVADO).unwrap();
    assert_eq!(a["botoes"][0]["nome"], "Ver os rascunhos", "não dá para abrir: a tela diz o motivo");
    l.sql(&format!(
        "UPDATE trabalho SET concluida_resumo = 'Cadastro salvo', concluida_resultado = '{{}}' WHERE id = '{id}';"
    ));
    assert_eq!(l.aviso(DESATIVADO), None, "já concluído");
}

// ------------------------------------------------------------- o caixa que entrou na loja

/// A aprovação que o convite deixa neste computador (a de verdade, pela rede, está em `testes_p4_beta.rs`).
fn entrou(l: &Loja, n: u32, nome: &str, quem: &str) {
    entrou_de_novo(l, n, n, nome, quem);
}

/// O mesmo computador `disp` com outra chave, a `n`.
fn entrou_de_novo(l: &Loja, n: u32, disp: u32, nome: &str, quem: &str) {
    l.sql(&format!(
        "INSERT INTO caixa_aprovacao (resumo, chave, conta, tipo, json) VALUES ('r{n}', 'c{n}', 'conta', 'atendente',
             json_object('atendente', json_object('dispositivo', 'disp{disp}', 'nome', '{nome}')));
         INSERT INTO auditoria (id, quando, usuario_id, dispositivo, acao, entidade, entidade_id, detalhes)
              SELECT 'a{n}', '2026-12-23T10:0{n}:00Z', (SELECT id FROM usuario WHERE nome = '{quem}'), valor,
                     'aprovar_caixa', 'caixa', 'c{n}', '[]' FROM config WHERE chave = 'dispositivo_id';"
    ));
}

#[test]
fn t005_o_caixa_que_entrou_avisa_quem_gerou_o_convite() {
    let mut l = Loja::nova();
    assert_eq!(l.aviso("caixa_entrou.disp3"), None);
    entrou(&l, 3, "Caixa 3", "Ana");
    let a = l.aviso("caixa_entrou.disp3").expect("o Caixa 3 entrou");
    assert_eq!((&a["frase"], &a["classe"]), (&json!("Caixa 3 entrou na loja."), &json!("noticia")));
    let b = &a["botoes"][0];
    assert_eq!((&b["nome"], &b["acao"], &b["funcao"]), (&json!("Ver"), &json!("abrir"), &json!("configuracoes")));
    assert_eq!((&b["secao"], &b["vista"], &b["alvo"]), (&json!("caixas"), &json!("versao"), &json!("caixa:disp3")));
    l.entrar("Caio");
    assert_eq!(l.aviso("caixa_entrou.disp3"), None, "não foi o Caio que gerou o convite");

    // Fica até o clique, mesmo fechando e abrindo, e não volta.
    l.reabrir("Ana");
    let marca = l.aviso("caixa_entrou.disp3").expect("ainda não clicou")["marca"].clone();
    assert_eq!(l.ok("aviso_dispensar", json!({ "id": "caixa_entrou.disp3", "marca": marca }))["dispensado"], true);
    l.reabrir("Ana");
    assert_eq!(l.aviso("caixa_entrou.disp3"), None);

    // Dois de uma vez: uma pílula só. O que foi retirado da loja não é mais notícia.
    entrou(&l, 4, "Oficina", "Ana");
    entrou(&l, 5, "Balcão", "Ana");
    let a = l.aviso("caixa_entrou.disp4").unwrap();
    assert_eq!(a["juntos"]["frase"], "2 caixas entraram na loja.");
    l.sql("INSERT INTO caixa_retirada_chave (resumo, chave) VALUES ('x', 'c5');");
    assert_eq!(l.aviso("caixa_entrou.disp5"), None);
    assert_eq!(l.aviso("caixa_entrou.disp4").unwrap()["juntos"], Value::Null);
}

/// Arrastado para o lado no Início (`aviso_esconder`), o recado sai na hora e não volta: nem na leitura seguinte, nem no dia
/// seguinte, nem fechando e abrindo. O que não foi escondido continua, sem contar o que saiu.
#[test]
fn t005_o_recado_do_caixa_que_entrou_se_esconde() {
    let mut l = Loja::nova();
    entrou(&l, 3, "Caixa 3", "Ana");
    entrou(&l, 4, "Oficina", "Ana");
    assert_eq!(l.aviso("caixa_entrou.disp3").unwrap()["juntos"]["frase"], "2 caixas entraram na loja.");
    l.ok("aviso_esconder", json!({ "id": "caixa_entrou.disp3" }));
    assert_eq!(l.aviso("caixa_entrou.disp3"), None, "foi escondido e continua na lista");
    let outro = l.aviso("caixa_entrou.disp4").expect("este ninguém escondeu");
    assert_eq!((&outro["frase"], &outro["juntos"]), (&json!("Oficina entrou na loja."), &Value::Null));
    l.sql(
        "UPDATE config SET valor = date(valor, '-1 day') WHERE chave LIKE 'aviso_escondido.%';
         UPDATE aviso_dispensado SET dispensado_em = strftime('%Y-%m-%dT%H:%M:%SZ', dispensado_em, '-1 day');",
    );
    assert_eq!(l.aviso("caixa_entrou.disp3"), None, "no dia seguinte também não volta");
    l.reabrir("Ana");
    assert_eq!(l.aviso("caixa_entrou.disp3"), None, "nem fechando e abrindo");
    assert!(l.aviso("caixa_entrou.disp4").is_some());
}

/// O mesmo banco, na estrutura `n` de verdade (a que as migrações 0001 a `n` deixam), com os dados que cabem nela. Tirar do
/// banco de hoje só o que uma migração criou deixaria o que as seguintes puseram, e o Rustinho recusa a mistura.
fn refazer_na_estrutura(caminho: &Path, n: usize) {
    let pasta = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/migracoes");
    let mut arquivos: Vec<PathBuf> = std::fs::read_dir(pasta).unwrap().map(|e| e.unwrap().path()).collect();
    arquivos.retain(|p| p.extension().is_some_and(|x| x == "sql"));
    arquivos.sort();
    let novo = caminho.with_extension("na-estrutura-antiga");
    let c = rusqlite::Connection::open(&novo).unwrap();
    rustinho_nucleo::banco::registrar_funcoes(&c).unwrap();
    for (i, arquivo) in arquivos.iter().take(n).enumerate() {
        let nome = arquivo.file_name().unwrap().to_str().unwrap();
        assert!(nome.starts_with(&format!("{:04}_", i + 1)), "faltou a migração {}: {nome}", i + 1);
        let sql = std::fs::read_to_string(arquivo).unwrap();
        // Como em `estrutura::aplicar_migracao`: a que recria tabelas roda sem as chaves estrangeiras.
        let sem_chaves = sql.starts_with("-- rustinho: sem_chaves_estrangeiras");
        c.pragma_update(None, "foreign_keys", !sem_chaves).unwrap();
        c.pragma_update(None, "legacy_alter_table", sem_chaves).unwrap();
        c.execute_batch(&sql).unwrap();
    }
    c.pragma_update(None, "legacy_alter_table", false).unwrap();
    c.pragma_update(None, "user_version", n as i64).unwrap();
    // Os dados, nas colunas que existem nas duas estruturas. Os gatilhos são do programa, que os cria ao abrir.
    c.pragma_update(None, "foreign_keys", false).unwrap();
    c.execute("ATTACH ?1 AS atual", [caminho.to_str().unwrap()]).unwrap();
    let gatilhos: i64 =
        c.query_row("SELECT COUNT(*) FROM main.sqlite_master WHERE type = 'trigger'", [], |l| l.get(0)).unwrap();
    assert_eq!(gatilhos, 0, "até a {n}, nenhuma migração cria gatilho: ele registraria a cópia como mudança");
    let tabelas: Vec<(String, String)> = c
        .prepare(
            "SELECT name, (SELECT group_concat('\"' || a.name || '\"') FROM pragma_table_info(m.name, 'main') a
                             JOIN pragma_table_info(m.name, 'atual') b ON b.name = a.name)
               FROM main.sqlite_master m WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
                AND name IN (SELECT name FROM atual.sqlite_master WHERE type = 'table')",
        )
        .unwrap()
        .query_map([], |l| Ok((l.get(0)?, l.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for (nome, colunas) in &tabelas {
        c.execute_batch(&format!(
            "DELETE FROM main.\"{nome}\";
             INSERT INTO main.\"{nome}\" ({colunas}) SELECT {colunas} FROM atual.\"{nome}\";"
        ))
        .unwrap();
    }
    c.execute_batch("DETACH atual").unwrap();
    c.close().unwrap();
    for sobra in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{sobra}", caminho.display()));
    }
    std::fs::rename(&novo, caminho).unwrap();
}

/// Quem já estava na loja quando esta versão chegou não é notícia, para nenhum gerente. Quem entra depois é.
#[test]
fn t005_os_caixas_que_ja_estavam_na_loja_nao_viram_noticia() {
    let mut l = Loja::nova();
    entrou(&l, 3, "Caixa 3", "Ana");
    entrou(&l, 4, "Oficina", "Caio");
    // O banco como era antes da 0047.
    l.s.take();
    refazer_na_estrutura(&l.pasta.join("rustinho.db"), 46);
    assert_eq!(l.numero("PRAGMA user_version"), 46);
    assert_eq!(l.numero("SELECT COUNT(*) FROM sqlite_master WHERE name = 'aviso_dispensado'"), 0);
    l.reabrir("Ana");
    assert_eq!(l.numero("PRAGMA user_version"), rustinho_nucleo::banco::versao_da_estrutura() as i64);
    assert_eq!(l.aviso("caixa_entrou.disp3"), None);
    l.entrar("Caio");
    assert_eq!(l.aviso("caixa_entrou.disp4"), None);
    entrou(&l, 5, "Balcão", "Caio");
    assert_eq!(l.aviso("caixa_entrou.disp5").expect("este entrou agora")["frase"], "Balcão entrou na loja.");
    // O Caixa 3 foi retirado e entrou de novo, com outra chave: é outra notícia.
    l.entrar("Ana");
    entrou_de_novo(&l, 6, 3, "Caixa 3", "Ana");
    assert!(l.aviso("caixa_entrou.disp3").is_some());
}

// ------------------------------------------------------------- a anotação do gerente (N14)

const CARRINHO: &str = "venda";

/// Uma peça com estoque e o caixa aberto.
fn peca(l: &mut Loja) -> String {
    let mut f = l.ok("produto_novo", json!({}));
    f["nome"] = json!("Pastilha");
    f["custo"] = json!("40");
    f["estoqueInicial"] = json!("9");
    let p = l.ok("produto_salvar", f);
    l.ok("caixa_abrir", json!({ "valor": "50" }));
    p["id"].as_str().unwrap().to_string()
}

fn vender(peca: &str, trabalho: &str) -> Value {
    json!({ "itens": [{ "produtoId": peca, "quantidade": "1" }], "tabela": 1, "trabalhoId": trabalho,
            "pagamentos": [{ "forma": "dinheiro", "valor": "500" }] })
}

fn anotar(l: &mut Loja, original: &str, tipo: &str, estado: Value) -> String {
    l.guardar(json!({ "tipo": tipo, "titulo": "Com a mudança da Ana", "anotar": true, "estado": estado,
                      "anotacaoDe": original }))
}

#[test]
fn t005_a_anotacao_do_gerente_fica_ligada_e_o_original_intacto() {
    let mut l = Loja::nova();
    let original = l.do_bruno(CARRINHO, "Carrinho do Bruno", json!({ "itens": ["vela"] }));
    let antes = l.linha("deUsuariosDesativados", &original).unwrap();
    let nota = anotar(&mut l, &original, CARRINHO, json!({ "itens": ["vela", "óleo"] }));
    let minha = l.linha("meus", &nota).expect("é um rascunho da Ana");
    assert_eq!((&minha["anotacaoDe"], &minha["anotado"]), (&json!(original), &json!(true)));
    let depois = l.linha("deUsuariosDesativados", &original).expect("o original continua");
    assert_eq!(depois["anotacaoId"], json!(nota), "a tela sabe que já há uma anotação dela");
    for campo in ["resumoSha256", "atualizadoEm", "titulo", "usuarioId", "situacao", "jaConcluida"] {
        assert_eq!(depois[campo], antes[campo], "o original fica intacto: {campo}");
    }
    let quem: String = l.historico("trabalho.gerente_anotar").concat();
    assert!(quem.contains("Bruno") && quem.contains("Ana"), "fica no histórico: {quem}");

    // Continuar a anotação grava nela mesma e não perde a ligação.
    let de_novo =
        json!({ "id": nota, "tipo": CARRINHO, "titulo": "x", "estado": { "itens": ["óleo"] }, "anotar": true });
    assert_eq!(l.guardar(de_novo), nota);
    assert_eq!(l.linha("meus", &nota).unwrap()["anotacaoDe"], json!(original));
    // O Caio não vê a anotação da Ana, nem que ela existe.
    l.entrar("Caio");
    assert_eq!(l.linha("deUsuariosDesativados", &original).unwrap()["anotacaoId"], "");
}

#[test]
fn t005_so_o_gerente_anota_e_so_o_do_usuario_desativado() {
    let mut l = Loja::nova();
    let original = l.do_bruno(CARRINHO, "Carrinho", json!({ "itens": [1] }));
    let pedido =
        |tipo: &str, de: &str| json!({ "tipo": tipo, "titulo": "x", "estado": { "itens": [2] }, "anotacaoDe": de });
    l.erro("trabalho_guardar", pedido("peca", &original));
    l.erro("trabalho_guardar", pedido(CARRINHO, "sumiu"));
    l.entrar("Dora");
    l.erro("trabalho_guardar", pedido(CARRINHO, &original));
    l.entrar("Ana");
    l.ativo("Bruno", true);
    l.erro("trabalho_guardar", pedido(CARRINHO, &original));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 1, "nada ficou pela metade");
}

/// A mesma venda não sai duas vezes, por qualquer um dos dois lados, e concluir um encerra o outro.
#[test]
fn t005_concluir_um_encerra_o_outro() {
    for pela_anotacao in [true, false] {
        let mut l = Loja::nova();
        let peca = peca(&mut l);
        let original = l.do_bruno(CARRINHO, "Carrinho", json!({ "itens": [1] }));
        let nota = anotar(&mut l, &original, CARRINHO, json!({ "itens": [2] }));
        let (feito, outro) = if pela_anotacao { (&nota, &original) } else { (&original, &nota) };
        l.ok("venda_concluir", vender(&peca, feito));
        let (erro, _) = l.erro("venda_concluir", vender(&peca, outro));
        assert!(erro.contains("já foi concluído"), "{erro}");
        assert_eq!(l.numero("SELECT COUNT(*) FROM venda"), 1);

        if pela_anotacao {
            l.ok("trabalho_concluir", json!({ "id": nota, "tipo": CARRINHO }));
        } else {
            l.ok("trabalho_gerente_concluir", json!({ "id": original, "motivo": "Concluído pelo gerente" }));
        }
        assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 0, "os dois saíram (pela anotação: {pela_anotacao})");
        assert_eq!(l.historico("trabalho.gerente_concluir").len(), 1, "o fim do original fica no histórico");
        assert_eq!(l.aviso(DESATIVADO), None);
    }
}

/// A pessoa só desfez o que tinha digitado na anotação (a tela pede para tirar o rascunho vazio): nada foi concluído, e o
/// trabalho do Bruno fica.
#[test]
fn t005_desfazer_a_anotacao_nao_encerra_o_original() {
    let mut l = Loja::nova();
    for tipo in ["pessoa", "encomenda"] {
        let original = l.do_bruno(tipo, "Do Bruno", json!({ "nome": "Marina" }));
        let nota = anotar(&mut l, &original, tipo, json!({ "nome": "Mari" }));
        l.ok("trabalho_concluir", json!({ "id": nota, "tipo": tipo }));
        assert!(l.linha("meus", &nota).is_none());
        assert!(l.linha("deUsuariosDesativados", &original).is_some(), "{tipo}: o do Bruno continua");
        l.ativo("Bruno", true);
    }
    // Nos tipos em que o núcleo não sabe sozinho, a tela diz que concluiu.
    l.ativo("Bruno", false);
    let original = l.painel("deUsuariosDesativados").iter().find(|r| r["tipo"] == "encomenda").unwrap()["id"].clone();
    let nota = anotar(&mut l, original.as_str().unwrap(), "encomenda", json!({ "nome": "Mari" }));
    l.ok("trabalho_concluir", json!({ "id": nota, "tipo": "encomenda", "concluido": true }));
    assert!(l.linha("deUsuariosDesativados", original.as_str().unwrap()).is_none(), "concluído: encerra o original");
}

#[test]
fn t005_descartar_um_encerra_o_outro() {
    // Pela anotação: o motivo é obrigatório, porque o do Bruno sai junto.
    let mut l = Loja::nova();
    let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
    let nota = anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
    let (_, campo) = l.erro("trabalho_descartar", json!({ "id": nota, "motivo": "" }));
    assert_eq!(campo, "motivo");
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 2, "sem o motivo, os dois ficam");
    l.ok("trabalho_descartar", json!({ "id": nota, "motivo": "Cliente repetido" }));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 0);
    assert!(l.historico("trabalho.gerente_descartar")[0].contains("Cliente repetido"));

    // Pelo original: a anotação de quem descartou sai junto, com o registro.
    l.ativo("Bruno", true);
    let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
    anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
    l.ok("trabalho_gerente_descartar", json!({ "id": original, "motivo": "Cliente repetido" }));
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 0);
    assert_eq!(l.historico("trabalho.descartar").len(), 2, "cada anotação descartada fica no histórico");
}

/// O que outro gerente digitou nunca sai calado.
#[test]
fn t005_a_anotacao_de_outro_gerente_nao_some() {
    let mut l = Loja::nova();
    let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
    let da_ana = anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
    l.entrar("Caio");
    let do_caio = anotar(&mut l, &original, "pessoa", json!({ "nome": "Marina Costa" }));
    let (erro, _) = l.erro("trabalho_gerente_descartar", json!({ "id": original, "motivo": "Não precisa" }));
    assert!(erro.contains("outro gerente"), "{erro}");
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 3, "nada saiu");
    // O Caio descarta só a dele: a da Ana ainda está ligada ao original.
    l.ok("trabalho_descartar", json!({ "id": do_caio, "motivo": "" }));
    assert!(l.linha("deUsuariosDesativados", &original).is_some());
    // Concluir o original tira a anotação de quem concluiu; a do outro gerente continua com ele.
    let do_caio = anotar(&mut l, &original, "pessoa", json!({ "nome": "Marina Costa" }));
    l.entrar("Ana");
    assert!(l.linha("meus", &da_ana).is_some());
    l.ok("trabalho_gerente_concluir", json!({ "id": original, "motivo": "Concluído pelo gerente" }));
    assert!(l.linha("meus", &da_ana).is_none());
    l.entrar("Caio");
    assert!(l.linha("meus", &do_caio).is_some(), "o que o Caio digitou continua com ele");
}

/// O Bruno voltou a usar o Rustinho: a anotação da Ana continua dela e o rascunho dele não é mais de ninguém além dele.
#[test]
fn t005_o_usuario_reativado_fica_com_o_dele() {
    let mut l = Loja::nova();
    for tipo in ["pessoa", "receber"] {
        let original = l.do_bruno(tipo, "Do Bruno", json!({ "nome": "Marina" }));
        let nota = anotar(&mut l, &original, tipo, json!({ "nome": "Mari" }));
        l.ativo("Bruno", true);
        let de_novo = json!({ "id": nota, "tipo": tipo, "titulo": "x", "estado": { "nome": "Maria" }, "anotar": true });
        assert_eq!(l.guardar(de_novo), nota, "{tipo}: o que a Ana digita continua sendo guardado");
        l.ok("trabalho_descartar", json!({ "id": nota, "motivo": "" }));
        assert_eq!(l.numero(&format!("SELECT COUNT(*) FROM trabalho WHERE id = '{original}'")), 1, "{tipo}");
        l.sql("DELETE FROM trabalho;");
    }
}

/// A tela pode pedir de novo (a resposta não chegou): o que já saiu continua fora, sem erro, também quando o do Bruno ficou.
#[test]
fn t005_concluir_a_anotacao_de_novo_nao_da_erro() {
    for caso in ["outro gerente", "mudou depois", "reativado", "saiu junto"] {
        let mut l = Loja::nova();
        let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
        if caso == "outro gerente" {
            l.entrar("Caio");
            anotar(&mut l, &original, "pessoa", json!({ "nome": "Marina Costa" }));
            l.entrar("Ana");
        }
        let nota = anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
        match caso {
            "mudou depois" => bruno_muda(&mut l, &original, "pessoa", json!({ "nome": "Marina Souza" })),
            "reativado" => l.ativo("Bruno", true),
            _ => {}
        }
        let pedido = json!({ "id": nota, "tipo": "pessoa", "concluido": true });
        assert_eq!(l.ok("trabalho_concluir", pedido.clone()), json!({ "removido": true }), "{caso}");
        let do_bruno = format!("SELECT COUNT(*) FROM trabalho WHERE id = '{original}'");
        let ficou = i64::from(caso != "saiu junto");
        assert_eq!(l.numero(&do_bruno), ficou, "{caso}");
        assert_eq!(l.ok("trabalho_concluir", pedido), json!({ "removido": false }), "{caso}: de novo");
        assert_eq!(l.numero(&do_bruno), ficou, "{caso}: de novo não muda nada");
    }
}

/// O Bruno volta, muda o rascunho dele e é desativado de novo, como a versão que ele escreveu em outro computador e que
/// chega pela troca depois da anotação.
fn bruno_muda(l: &mut Loja, original: &str, tipo: &str, estado: Value) {
    l.ativo("Bruno", true);
    l.entrar("Bruno");
    assert_eq!(l.guardar(json!({ "id": original, "tipo": tipo, "titulo": "Do Bruno", "estado": estado })), original);
    l.entrar("Ana");
    l.ativo("Bruno", false);
}

/// O que está guardado no original do Bruno, se ele ainda existe.
fn do_bruno_guardado(l: &Loja, original: &str) -> Option<String> {
    use rusqlite::OptionalExtension;
    l.banco().query_row("SELECT estado_json FROM trabalho WHERE id = ?1", [original], |r| r.get(0)).optional().unwrap()
}

/// O rascunho do Bruno mudou depois da anotação (chegou outra versão dele pela troca): a Ana não viu essa versão, e ela não
/// sai junto, nem ao concluir nem ao descartar. O que decide é o que estava escrito, não a hora.
#[test]
fn t005_o_original_que_mudou_depois_nao_sai_junto() {
    for acao in ["trabalho_concluir", "trabalho_descartar"] {
        let mut l = Loja::nova();
        let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
        let nota = anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
        bruno_muda(&mut l, &original, "pessoa", json!({ "nome": "Marina Souza" }));
        l.ok(acao, json!({ "id": nota, "tipo": "pessoa", "concluido": true, "motivo": "Cliente repetido" }));
        assert!(l.linha("meus", &nota).is_none(), "{acao}: a anotação saiu");
        let guardado = do_bruno_guardado(&l, &original).unwrap_or_default();
        assert!(guardado.contains("Marina Souza"), "{acao}: a versão que a Ana não viu fica: {guardado:?}");
        assert!(l.linha("deUsuariosDesativados", &original).is_some(), "{acao}");
    }
}

/// A versão que conta é a que a tela abriu: o `resumoSha256` do original volta como `anotacaoResumo`. Se o original mudou
/// entre abrir e anotar, ele fica; se não mudou, sai junto.
#[test]
fn t005_a_versao_vista_e_a_que_a_tela_abriu() {
    for mudou_antes_de_anotar in [true, false] {
        let mut l = Loja::nova();
        let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
        let aberto = l.ok("trabalho_gerente_abrir", json!({ "id": original, "motivo": "Conferir o cadastro" }));
        let visto = aberto["resumo"]["resumoSha256"].as_str().unwrap().to_string();
        assert_eq!(l.linha("deUsuariosDesativados", &original).unwrap()["resumoSha256"], json!(visto));
        if mudou_antes_de_anotar {
            bruno_muda(&mut l, &original, "pessoa", json!({ "nome": "Marina Souza" }));
        }
        let nota = l.guardar(json!({ "tipo": "pessoa", "titulo": "Com a mudança da Ana", "anotar": true,
                                     "estado": { "nome": "Mari" }, "anotacaoDe": original, "anotacaoResumo": visto }));
        l.ok("trabalho_concluir", json!({ "id": nota, "tipo": "pessoa", "concluido": true }));
        let ficou = do_bruno_guardado(&l, &original);
        if mudou_antes_de_anotar {
            assert!(ficou.unwrap_or_default().contains("Marina Souza"), "a versão que a tela não mostrou fica");
        } else {
            assert_eq!(ficou, None, "a versão que a Ana viu sai junto");
        }
    }
}

/// A versão vista que a tela manda e não é um resumo nunca é igual à do original: ele fica. O mesmo resumo em letras
/// maiúsculas é a mesma versão.
#[test]
fn t005_a_versao_vista_que_nao_e_resumo_deixa_o_original() {
    for jeito in ["curta", "sem_ser_resumo", "maiusculas"] {
        let mut l = Loja::nova();
        let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
        let aberto = l.ok("trabalho_gerente_abrir", json!({ "id": original, "motivo": "Conferir o cadastro" }));
        let visto = aberto["resumo"]["resumoSha256"].as_str().unwrap().to_string();
        let pedida = match jeito {
            "curta" => "abc".to_string(),
            "sem_ser_resumo" => "z".repeat(64),
            _ => visto.to_uppercase(),
        };
        let nota = l.guardar(json!({ "tipo": "pessoa", "titulo": "Com a mudança da Ana", "anotar": true,
                                     "estado": { "nome": "Mari" }, "anotacaoDe": original, "anotacaoResumo": pedida }));
        l.ok("trabalho_concluir", json!({ "id": nota, "tipo": "pessoa", "concluido": true }));
        let saiu = do_bruno_guardado(&l, &original).is_none();
        assert_eq!(saiu, jeito == "maiusculas", "{jeito}: só a versão que a Ana viu sai junto");
    }
}

/// A versão vista é do núcleo: regravar a anotação sem ela, ou com outra, não muda o que a Ana viu.
#[test]
fn t005_regravar_a_anotacao_guarda_a_versao_vista() {
    for estado in [json!({ "nome": "Maria" }), json!({ "nome": "Maria", "anotacaoVista": "outra" })] {
        let mut l = Loja::nova();
        let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
        let nota = anotar(&mut l, &original, "pessoa", json!({ "nome": "Mari" }));
        let de_novo = json!({ "id": nota, "tipo": "pessoa", "titulo": "x", "estado": estado, "anotar": true });
        assert_eq!(l.guardar(de_novo), nota);
        l.ok("trabalho_concluir", json!({ "id": nota, "tipo": "pessoa", "concluido": true }));
        assert_eq!(do_bruno_guardado(&l, &original), None, "{estado}: concluída a anotação, o original sai junto");
    }
}

/// Só a anotação (o "Anotar", com `anotacaoDe`) leva o original junto. Uma cópia que só diz de onde veio, mesmo trazendo
/// a versão vista no retrato, não encerra o trabalho do Bruno.
#[test]
fn t005_so_a_anotacao_leva_o_original_junto() {
    let mut l = Loja::nova();
    let original = l.do_bruno("pessoa", "Do Bruno", json!({ "nome": "Marina" }));
    let resumo = l.linha("deUsuariosDesativados", &original).unwrap()["resumoSha256"].clone();
    let copia = l.guardar(json!({ "tipo": "pessoa", "titulo": "Cópia", "estado": { "nome": "Mari",
                                  "origemTrabalhoId": original, "anotacaoVista": resumo } }));
    l.ok("trabalho_concluir", json!({ "id": copia, "tipo": "pessoa", "concluido": true }));
    assert!(do_bruno_guardado(&l, &original).is_some(), "o trabalho do Bruno fica");
}

/// O trabalho de outra pessoa só vira origem pela anotação do gerente, e só por ela: depois de anotar, a Ana não começa
/// outra cópia direto do original, nem com o Bruno ativo de novo; e ninguém chega ao trabalho do Bruno por um rascunho
/// próprio sem ter anotado.
#[test]
fn t005_o_trabalho_de_outra_pessoa_so_entra_pela_anotacao() {
    let mut l = Loja::nova();
    let original = l.do_bruno("receber", "Do Bruno", json!({ "nome": "Marina" }));
    anotar(&mut l, &original, "receber", json!({ "nome": "Mari" }));
    let copia =
        json!({ "tipo": "receber", "titulo": "Cópia", "estado": { "nome": "Mari", "origemTrabalhoId": original } });
    let (erro, campo) = l.erro("trabalho_guardar", copia.clone());
    assert_eq!(campo, "trabalhoId", "{erro}");
    l.ativo("Bruno", true);
    l.erro("trabalho_guardar", copia);
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho"), 2, "só o original e a anotação");

    // Um rascunho da Dora que aponta para o trabalho do Bruno (veio de fora, sem anotação nenhuma).
    l.ativo("Bruno", false);
    let usuarios = l.ok("usuarios_listar", json!({}));
    let dora = usuarios.as_array().unwrap().iter().find(|u| u["nome"] == "Dora").unwrap()["id"].as_str().unwrap();
    let forjado = format!("versao:{original}:da-dora");
    l.sql(&format!(
        "CREATE TEMP TABLE copia AS SELECT * FROM trabalho WHERE id = '{original}';
         UPDATE copia SET id = '{forjado}', usuario_id = '{dora}';
         INSERT INTO trabalho SELECT * FROM copia;"
    ));
    l.entrar("Dora");
    let regravar = json!({ "id": forjado, "tipo": "receber", "titulo": "x", "estado": { "nome": "Dora mexeu" } });
    let (erro, campo) = l.erro("trabalho_guardar", regravar);
    assert_eq!(campo, "trabalhoId", "{erro}");
}
