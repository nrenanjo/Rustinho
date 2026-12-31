//! 024 T006 (`02c` §7.2, `04` A7), pelos comandos que as telas usam: os arquivos que esperam o CNPJ da loja e as notas de
//! outro CNPJ continuam lá depois de fechar o Rustinho, contados no aviso, e nada é importado sozinho. As notas são as de
//! exemplo do acervo dos testes.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// O destinatário das notas do acervo.
const DA_LOJA: &str = "11444777000161";
const OUTRO: &str = "12345678000195";

fn nota(arquivo: &str) -> String {
    let acervo = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pki/xml/acervo/exportacao/compras");
    std::fs::read_to_string(acervo.join(arquivo)).unwrap()
}

/// Uma pasta com estas notas do acervo: (o nome do arquivo, a nota).
fn pasta(l: &Loja, nome: &str, arquivos: &[(&str, &str)]) -> PathBuf {
    let p = l.pasta.join(nome);
    std::fs::create_dir_all(&p).unwrap();
    for (arquivo, de) in arquivos {
        std::fs::write(p.join(arquivo), nota(de)).unwrap();
    }
    p
}

fn caminho(p: &Path) -> String {
    p.display().to_string()
}

fn cnpj(l: &Loja, valor: &str) {
    l.executar(&format!("INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_cnpj', '{valor}')"));
}

fn importar(l: &mut Loja, caminhos: &[String]) -> Value {
    l.chamar("compra_importar", json!({ "caminhos": caminhos, "guardarEspera": true }))
}

fn espera(l: &mut Loja) -> Value {
    l.ok("compras_espera", json!({}))
}

fn textos(v: &Value) -> Vec<String> {
    v.as_array().unwrap().iter().map(|t| t.as_str().unwrap().to_string()).collect()
}

/// O nome de cada arquivo esperando e se ele sumiu da pasta.
fn arquivos(e: &Value) -> Vec<(String, bool)> {
    let lista = e["arquivos"].as_array().unwrap();
    lista.iter().map(|a| (a["nome"].as_str().unwrap().to_string(), a["sumiu"].as_bool().unwrap())).collect()
}

fn os_caminhos(e: &Value) -> Vec<String> {
    e["arquivos"].as_array().unwrap().iter().map(|a| a["caminho"].as_str().unwrap().to_string()).collect()
}

fn aviso(l: &mut Loja, id: &str) -> Option<Value> {
    l.ok("avisos_do_dia", json!({})).as_array().unwrap().iter().find(|a| a["id"] == id).cloned()
}

fn frase(l: &mut Loja, id: &str) -> String {
    aviso(l, id).map(|a| a["frase"].as_str().unwrap().to_string()).unwrap_or_default()
}

fn compras(l: &Loja) -> i64 {
    l.numero("SELECT COUNT(*) FROM compra")
}

fn rascunhos(l: &Loja) -> i64 {
    l.numero("SELECT COUNT(*) FROM trabalho WHERE tipo = 'importacao'")
}

const SEM_CNPJ: &str = "arquivos_sem_cnpj";
const OUTRO_CNPJ: &str = "notas_outro_cnpj";

#[test]
fn mor02_recusa_definitiva_nao_trava_a_nota_valida() {
    let mut l = Loja::nova("mor02-misto");
    cnpj(&l, DA_LOJA);
    let p = pasta(&l, "lote", &[("boa.xml", "nf501.xml")]);
    std::fs::write(p.join("aviso.txt"), "teste").unwrap();
    let lote = vec![caminho(&p.join("aviso.txt")), caminho(&p.join("boa.xml"))];
    l.ok("compras_espera_guardar", json!({"caminhos":lote}));
    let r = importar(&mut l, &lote);
    assert_eq!(compras(&l), 1, "{r}");
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    assert!(arquivos(&e).is_empty());
    assert!(textos(&e["recusados"])[0].contains("aviso.txt"));
}

#[test]
#[cfg(unix)]
fn mor02_pasta_inacessivel_pode_ser_tentada_depois() {
    acesso_provisorio(true);
}

#[test]
#[cfg(unix)]
fn mor02_arquivo_inacessivel_pode_ser_tentado_depois() {
    acesso_provisorio(false);
}

#[cfg(unix)]
fn acesso_provisorio(pasta_bloqueada: bool) {
    use std::os::unix::fs::PermissionsExt;
    let mut l = Loja::nova("mor02-permissao");
    cnpj(&l, DA_LOJA);
    let p = pasta(&l, "pasta/notas", &[("boa.xml", "nf501.xml")]);
    let lote = vec![caminho(p.parent().unwrap())];
    l.ok("compras_espera_guardar", json!({"caminhos":lote}));
    let alvo = if pasta_bloqueada { p.clone() } else { p.join("boa.xml") };
    let original = std::fs::metadata(&alvo).unwrap().permissions();
    std::fs::set_permissions(&alvo, std::fs::Permissions::from_mode(0o000)).unwrap();
    let bloqueada =
        if pasta_bloqueada { std::fs::read_dir(&alvo).is_err() } else { std::fs::File::open(&alvo).is_err() };
    let r = importar(&mut l, &lote);
    std::fs::set_permissions(&alvo, original).unwrap();
    assert!(bloqueada, "este ensaio requer um usuário sem privilégios");
    assert_eq!(os_caminhos(&espera(&mut l)), lote, "{r}");
    assert_eq!(r["ok"], false);
    assert_eq!(compras(&l), 0);
    let r = importar(&mut l, &lote);
    assert_eq!(compras(&l), 1, "{r}");
    assert!(arquivos(&espera(&mut l)).is_empty());
}

#[test]
fn mor02_pasta_sem_nota_mostra_motivo_sem_repetir() {
    let mut l = Loja::nova("mor02-sem-nota");
    cnpj(&l, DA_LOJA);
    let p = pasta(&l, "eventos", &[]);
    std::fs::write(p.join("evento.xml"), "<evento/>").unwrap();
    let lote = vec![caminho(&p)];
    l.ok("compras_espera_guardar", json!({"caminhos":lote}));
    importar(&mut l, &lote);
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    assert!(arquivos(&e).is_empty(), "{e}");
    assert_eq!(textos(&e["recusados"]).len(), 1);
    assert_eq!(compras(&l), 0);
}

#[test]
fn t006_os_arquivos_sem_cnpj_esperam_e_nada_entra_sozinho() {
    let mut l = Loja::nova("t006-sem-cnpj");
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml"), ("b.xml", "nf502.xml"), ("c.xml", "nf503.xml")]);
    let (a, b, c) = (caminho(&p.join("a.xml")), caminho(&p.join("b.xml")), caminho(&p.join("c.xml")));
    let r = importar(&mut l, &[a.clone(), b]);
    assert_eq!((&r["ok"], &r["campo"]), (&json!(false), &json!("requisito:loja.cnpj")), "a guia continua: {r}");
    assert_eq!(frase(&mut l, SEM_CNPJ), "2 arquivos esperam o CNPJ da loja.");
    // Outra escolha soma com a que já esperava: nada sai da fila calado, e o repetido não conta duas vezes.
    importar(&mut l, &[c, a]);

    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    let esperam: Vec<_> = ["a.xml", "b.xml", "c.xml"].map(|n| (n.to_string(), false)).into();
    assert_eq!(arquivos(&e), esperam);
    let av = aviso(&mut l, SEM_CNPJ).expect("o aviso volta com o Rustinho");
    assert_eq!(av["frase"], "3 arquivos esperam o CNPJ da loja.", "a mesma conta da tela");
    assert_eq!((&av["classe"], &av["parado"], &av["funcao"]), (&json!("acao"), &json!(true), &json!("compras")));
    assert_eq!((&av["botoes"][0]["nome"], &av["botoes"][0]["funcao"]), (&json!("Ver os arquivos"), &json!("compras")));

    // Com o CNPJ salvo, eles não esperam mais por ele, mas quem manda importar é a pessoa.
    cnpj(&l, DA_LOJA);
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    assert_eq!(frase(&mut l, SEM_CNPJ), "");
    let e = espera(&mut l);
    assert_eq!(arquivos(&e), esperam);
    assert_eq!(compras(&l), 0, "nada foi importado sozinho");

    let r = importar(&mut l, &os_caminhos(&e)[..2]);
    assert_eq!(r["dados"]["compras"].as_array().unwrap().len(), 2, "{r}");
    assert_eq!(arquivos(&espera(&mut l)), esperam[2..], "só o que foi importado sai da fila");
    let resto = os_caminhos(&espera(&mut l));
    importar(&mut l, &resto);
    assert_eq!((compras(&l), rascunhos(&l)), (3, 0), "sem nada esperando, o rascunho sai");
    assert_eq!(espera(&mut l), json!({ "arquivos": [], "notas": [], "recusados": [] }));
}

#[test]
fn t006_o_arquivo_que_sumiu_e_dito_pelo_nome() {
    let mut l = Loja::nova("t006-sumiu");
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml"), ("b.xml", "nf502.xml")]);
    importar(&mut l, &[caminho(&p.join("a.xml")), caminho(&p.join("b.xml"))]);
    std::fs::rename(p.join("a.xml"), p.join("fora.xml")).unwrap();
    let e = espera(&mut l);
    assert_eq!(arquivos(&e), [("a.xml".to_string(), true), ("b.xml".to_string(), false)]);
    assert_eq!(frase(&mut l, SEM_CNPJ), "2 arquivos esperam o CNPJ da loja.", "a mesma conta da tela");
    // O pen drive volta: o arquivo também.
    std::fs::rename(p.join("fora.xml"), p.join("a.xml")).unwrap();
    assert!(!arquivos(&espera(&mut l))[0].1);

    // Desistir de um; o outro continua.
    let e = l.ok("compras_espera_tirar", json!({ "arquivos": [caminho(&p.join("a.xml"))] }));
    assert_eq!(arquivos(&e), [("b.xml".to_string(), false)], "a resposta já é a lista nova");
    assert_eq!(frase(&mut l, SEM_CNPJ), "1 arquivo espera o CNPJ da loja.");
    l.ok("compras_espera_tirar", json!({ "arquivos": [caminho(&p.join("b.xml"))] }));
    assert_eq!((frase(&mut l, SEM_CNPJ).as_str(), rascunhos(&l)), ("", 0));
    assert_eq!(compras(&l), 0);
}

#[test]
fn t006_as_notas_de_outro_cnpj_guardam_o_caminho_e_o_resumo() {
    let mut l = Loja::nova("t006-outro-cnpj");
    cnpj(&l, OUTRO);
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml"), ("copia%41.xml", "nf501.xml")]);
    let r = importar(&mut l, &[caminho(&p)]);
    assert_eq!(r["dados"]["conflitos"].as_array().unwrap().len(), 2, "{r}");
    let item = r["dados"]["conflitos"][0]["itens"][0]["descricao"].as_str().unwrap().to_string();
    // Uma nota dentro de um pacote.
    let zip = l.pasta.join("pacote.zip");
    let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
    z.start_file("dentro.xml", zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, nota("nf502.xml").as_bytes()).unwrap();
    z.finish().unwrap();
    importar(&mut l, &[caminho(&zip)]);

    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    let notas = e["notas"].as_array().unwrap();
    assert_eq!(notas.len(), 2, "a mesma nota em dois arquivos é uma só: {e}");
    assert_eq!((&notas[0]["numero"], &notas[1]["numero"]), (&json!("501"), &json!("502")));
    assert_eq!(textos(&notas[0]["arquivos"]), ["a.xml", "copia%41.xml"]);
    assert_eq!(notas[0]["arquivo"], "a.xml, copia%41.xml", "como a tela já mostra");
    assert_eq!(textos(&notas[1]["arquivos"]), ["pacote.zip › dentro.xml"]);
    for campo in ["emitenteNome", "emitenteDocumento", "destinatarioDocumento", "serie", "emissao", "total", "chave"] {
        assert_eq!(notas[0][campo], r["dados"]["conflitos"][0][campo], "{campo}");
    }
    let av = aviso(&mut l, OUTRO_CNPJ).expect("o aviso das notas");
    assert_eq!(av["frase"], "2 notas são de outro CNPJ.");
    assert_eq!((&av["classe"], &av["parado"], &av["funcao"]), (&json!("acao"), &json!(true), &json!("compras")));
    assert_eq!((&av["botoes"][0]["nome"], &av["botoes"][0]["funcao"]), (&json!("Ver as notas"), &json!("compras")));

    // Os itens não ficam guardados: são relidos do arquivo.
    let estado = "SELECT COUNT(*) FROM trabalho WHERE instr(estado_json, 'itens') OR instr(estado_json, ?1)";
    let com_itens: i64 = l.conexao().query_row(estado, [&item], |x| x.get(0)).unwrap();
    assert_eq!(com_itens, 0, "nem os itens nem a descrição de um deles");
    let abrir = |l: &mut Loja, n: &Value| l.ok("compras_espera_nota", json!({ "id": n["id"] }));
    let n = abrir(&mut l, &notas[0]);
    assert_eq!((&n["itens"][0]["descricao"], &n["aviso"]), (&json!(item), &json!("")));
    assert_eq!(n["lojaDocumento"], r["dados"]["conflitos"][0]["lojaDocumento"], "o documento da loja é o de agora");
    assert!(!abrir(&mut l, &notas[1])["itens"].as_array().unwrap().is_empty(), "e o do pacote também");

    // Um dos arquivos some: os itens vêm do outro. Os dois somem, ou viram outra coisa: a tela diz os nomes.
    std::fs::remove_file(p.join("a.xml")).unwrap();
    let e = espera(&mut l);
    assert_eq!(textos(&e["notas"][0]["sumiram"]), ["a.xml"]);
    let n = abrir(&mut l, &notas[0]);
    assert_eq!((&n["itens"][0]["descricao"], &n["aviso"]), (&json!(item), &json!("")));
    std::fs::write(p.join("copia%41.xml"), nota("nf503.xml")).unwrap();
    let n = abrir(&mut l, &notas[0]);
    assert_eq!((&n["itens"], &n["numero"]), (&json!([]), &json!("501")), "o resumo continua à vista");
    assert_eq!(n["aviso"], "Não achei mais esta nota em a.xml e copia%41.xml.");
    assert_eq!(frase(&mut l, OUTRO_CNPJ), "2 notas são de outro CNPJ.");

    // Descartar uma; a outra continua.
    let e = l.ok("compras_espera_tirar", json!({ "notas": [notas[0]["id"]] }));
    assert_eq!((e["notas"].as_array().unwrap().len(), &e["notas"][0]["numero"]), (1, &json!("502")));
    assert_eq!(frase(&mut l, OUTRO_CNPJ), "1 nota é de outro CNPJ.");
    assert_eq!(compras(&l), 0);
}

/// Um nome de arquivo pode ter a forma de um convite ou de um código de recuperação. Ele não foi digitado: fica inteiro,
/// senão o arquivo não seria mais achado.
#[test]
fn t006_o_nome_do_arquivo_fica_inteiro() {
    const CODIGO: &str = "DANF-2026-0012-3456-7890";
    const CONVITE: &str = "NOTA5-FGHJK-LMNPQ-RSTUV-WXYZ2-3";
    let mut l = Loja::nova("t006-nomes");
    let (codigo, convite) = (format!("{CODIGO}.xml"), format!("{CONVITE}.xml"));
    let p = pasta(&l, CONVITE, &[(&codigo, "nf501.xml"), (&convite, "nf502.xml")]);
    let escolhidos = [caminho(&p.join(&codigo)), caminho(&p.join(&convite))];
    importar(&mut l, &escolhidos);
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    assert_eq!(arquivos(&e), [(codigo.clone(), false), (convite.clone(), false)]);
    assert_eq!(os_caminhos(&e), escolhidos);

    // As notas de outro CNPJ, com um pacote de mesmo jeito, e o motivo do que não entrou.
    cnpj(&l, OUTRO);
    // O Windows não aceita "|" em nome de arquivo; lá, o nome tem a forma de um código.
    let nome_ruim = if cfg!(windows) { "ERRO-2026-0012-3456-7890.xml" } else { "RUST4|cortado.xml" };
    let ruim = p.join(nome_ruim);
    std::fs::write(&ruim, "<nfeProc><NFe>cortado").unwrap();
    let zip = p.join(format!("{CODIGO}.zip"));
    let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
    z.start_file(&convite, zip::write::SimpleFileOptions::default()).unwrap();
    std::io::Write::write_all(&mut z, nota("nf503.xml").as_bytes()).unwrap();
    z.finish().unwrap();
    let r = importar(&mut l, &[os_caminhos(&e), vec![caminho(&zip), caminho(&ruim)]].concat());
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    let nomes: Vec<_> = e["notas"].as_array().unwrap().iter().map(|n| textos(&n["arquivos"]).concat()).collect();
    assert_eq!(nomes, [codigo, convite.clone(), format!("{CODIGO}.zip › {convite}")]);
    assert_eq!((e["recusados"].clone(), textos(&e["recusados"]).len()), (r["dados"]["erros"].clone(), 1));
    assert!(textos(&e["recusados"])[0].starts_with(&format!("{nome_ruim}: ")), "{e}");
    for n in e["notas"].as_array().unwrap() {
        assert_eq!(n["sumiram"], json!([]), "{n}");
        let aberta = l.ok("compras_espera_nota", json!({ "id": n["id"] }));
        assert!(!aberta["itens"].as_array().unwrap().is_empty(), "os itens são relidos do arquivo: {aberta}");
    }
    cnpj(&l, DA_LOJA);
    let todos = os_caminhos(&espera(&mut l));
    importar(&mut l, &todos);
    assert_eq!((compras(&l), espera(&mut l)["arquivos"].clone()), (3, json!([])), "e entram quando a pessoa manda");
}

/// Só o núcleo escreve esta fila. O que uma tela mandasse no lugar dela passaria pelo filtro dos segredos, como sempre.
#[test]
fn t006_o_que_vem_da_tela_continua_filtrado() {
    let mut l = Loja::nova("t006-filtro");
    let pedido = json!({ "tipo": "importacao", "alvoId": "compras", "titulo": "x", "eAFilaDeCompras": true,
                         "e_a_fila_de_compras": true, "estado": { "obs": "li DANF-2026-0012-3456-7890" } });
    let g = l.ok("trabalho_guardar", pedido);
    assert_eq!(g["retirados"], json!(["obs"]), "{g}");
    assert_eq!(l.numero("SELECT COUNT(*) FROM trabalho WHERE instr(estado_json, 'DANF')"), 0);
}

/// O CNPJ da loja estava errado: corrigido, as notas são da loja e esperam a pessoa mandar importar.
#[test]
fn t006_com_o_cnpj_corrigido_as_notas_esperam_para_importar() {
    let mut l = Loja::nova("t006-corrigido");
    cnpj(&l, OUTRO);
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml"), ("b.xml", "nf502.xml"), ("c.xml", "nf503.xml")]);
    importar(&mut l, &[caminho(&p)]);
    assert_eq!(frase(&mut l, OUTRO_CNPJ), "3 notas são de outro CNPJ.");
    cnpj(&l, DA_LOJA);
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    let e = espera(&mut l);
    let nomes: Vec<String> = arquivos(&e).into_iter().map(|a| a.0).collect();
    assert_eq!((nomes, &e["notas"]), (vec!["a.xml".into(), "b.xml".into(), "c.xml".into()], &json!([])));
    assert_eq!((frase(&mut l, OUTRO_CNPJ).as_str(), compras(&l)), ("", 0), "nem de outro CNPJ, nem importada sozinha");

    // Uma entra por aqui, outra por outro caminho (Trazer cadastros), e a pessoa desiste da terceira.
    importar(&mut l, &os_caminhos(&e)[..1]);
    let cadastros = json!({ "arquivos": [os_caminhos(&e)[1]], "fornecedores": true, "pecasFornecedor": true,
                            "compras": true });
    l.ok("importar_cadastros", cadastros);
    assert_eq!(compras(&l), 2);
    let e = espera(&mut l);
    assert_eq!(arquivos(&e), [("c.xml".to_string(), false)], "a nota que já está em Compras não espera mais");
    let e = l.ok("compras_espera_tirar", json!({ "arquivos": os_caminhos(&e) }));
    assert_eq!((&e["arquivos"], &e["notas"], rascunhos(&l)), (&json!([]), &json!([]), 0));
}

#[test]
fn t006_o_motivo_do_que_nao_entrou_fica_ate_a_proxima_importacao() {
    let mut l = Loja::nova("t006-recusados");
    cnpj(&l, DA_LOJA);
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml")]);
    std::fs::write(p.join("b.xml"), "<nfeProc><NFe>cortado").unwrap();
    let r = importar(&mut l, &[caminho(&p)]);
    let erros = textos(&r["dados"]["erros"]);
    assert!(erros.len() == 1 && erros[0].starts_with("b.xml: "), "{r}");
    l.reabrir();
    l.entrar("Ana", SENHA_ANA);
    assert_eq!(textos(&espera(&mut l)["recusados"]), erros);
    let p2 = pasta(&l, "xml2", &[("c.xml", "nf502.xml")]);
    importar(&mut l, &[caminho(&p2)]);
    assert_eq!((&espera(&mut l)["recusados"], rascunhos(&l)), (&json!([]), 0));

    std::fs::write(p2.join("d.xml"), "<nfeProc><NFe>cortado").unwrap();
    importar(&mut l, &[caminho(&p2)]);
    assert_eq!(espera(&mut l)["recusados"].as_array().unwrap().len(), 1);
    let agora = espera(&mut l);
    let antigo = l.chamar("compras_espera_tirar", json!({"recusados":true,"motivosVistos":erros}));
    assert_eq!(antigo["campo"], "versao", "a tela anterior não pode retirar os motivos novos");
    assert_eq!(espera(&mut l), agora);
    let e = l.ok("compras_espera_tirar", json!({ "recusados": true, "motivosVistos":agora["recusados"] }));
    assert_eq!((&e["recusados"], rascunhos(&l)), (&json!([]), 0), "o Fechar do cartão");
}

/// A fila é de quem escolheu os arquivos, neste computador. A tela que ainda não a mostra não guarda nada.
#[test]
fn t006_a_fila_e_de_quem_escolheu() {
    let mut l = Loja::nova("t006-de-quem");
    l.usuario_caixa("Bia", SENHA_BIA);
    let p = pasta(&l, "xml", &[("a.xml", "nf501.xml")]);
    let sem_pedir = l.chamar("compra_importar", json!({ "caminhos": [caminho(&p.join("a.xml"))] }));
    assert_eq!((&sem_pedir["campo"], rascunhos(&l)), (&json!("requisito:loja.cnpj"), 0), "a tela de hoje");
    importar(&mut l, &[caminho(&p.join("a.xml"))]);
    assert_eq!(rascunhos(&l), 1);

    l.entrar("Bia", SENHA_BIA);
    assert_eq!((arquivos(&espera(&mut l)).len(), frase(&mut l, SEM_CNPJ).as_str()), (0, ""));
    // O que veio de outro computador fala de arquivos que não estão aqui.
    l.entrar("Ana", SENHA_ANA);
    l.executar("UPDATE trabalho SET dispositivo_origem = 'outro', pela_troca = 1 WHERE tipo = 'importacao'");
    assert_eq!((arquivos(&espera(&mut l)).len(), frase(&mut l, SEM_CNPJ).as_str()), (0, ""));
}
