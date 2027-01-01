//! Lojas de teste montadas PELO NÚCLEO (pelos mesmos comandos das telas), para
//! os roteiros de tela. Nada de SQL direto nem funções falsas: a loja fica como
//! o Rustinho a deixaria. Só à mão (os roteiros chamam):
//!
//! `RUSTINHO_LOJA_TESTE=/pasta cargo test -p rustinho-nucleo --test lojas_de_teste -- --ignored --exact montar_lista_de_pecas`
//!
//! Dados de mentira.

#[path = "apoio/chave.rs"]
mod apoio_chave;
#[path = "estavel/comum.rs"]
mod comum;

use comum::*;
use serde_json::json;

const LOJA_CNPJ: &str = "11444777000161";
const EXEMPLO: &str = include_str!("pki/xml/r13_venda.xml");

/// K06 (dev.3.3, passo 1.3) — a loja do roteiro `app/testes/telas_lista_pecas.py`:
/// - Ana (gerente, senha 1234);
/// - 120 peças: 1 sem marca; 2 a correia que fica com o código de fornecedor
///   `FAG-32206`; 3 com marca e código original; 4 a 60 "FILTRO…"; 61 a 120
///   "PASTILHA…" (as de 4 a 120 com marca e código original);
/// - a nota de exemplo trazida só com o fornecedor (3 itens viram pendências) e a
///   pendência `FAG-32206` resolvida ligando à peça 2 (ficam 2 pendências).
#[test]
#[ignore = "só à mão: monta a loja do roteiro da lista de peças (K06)"]
fn montar_lista_de_pecas() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    let mut l = lista_de_pecas(&pasta);
    l.para_o_programa();
    l.fechar();
}

/// A loja do [`montar_lista_de_pecas`], ainda aberta e com a Ana na sessão (o `para_o_programa` fica para quem chama,
/// no fim: depois dele, a Ana já não entra por aqui).
fn lista_de_pecas(pasta: &std::path::Path) -> Loja {
    std::fs::create_dir_all(pasta).unwrap();
    let mut l = Loja::abrir_em(pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja Teste Auto Peças", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    l.executar(&format!("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '{LOJA_CNPJ}')"));

    let xml = pasta.join("xml-da-loja-de-teste");
    std::fs::create_dir_all(&xml).unwrap();
    std::fs::write(xml.join("compra.xml"), EXEMPLO).unwrap();
    l.ok(
        "importar_cadastros",
        json!({ "arquivos": [xml.display().to_string()], "clientes": false, "fornecedores": true,
                "pecasLoja": false, "pecasFornecedor": false }),
    );

    let mut correia = String::new();
    for i in 1..=120 {
        let (nome, marca, original) = match i {
            1 => ("PECA SEM MARCA NEM APLICACOES SINTETICA".to_string(), String::new(), String::new()),
            2 => ("CORREIA DENTADA MOTOR DAYCO SINTETICA".to_string(), "DAYCO".to_string(), "04E109119C".to_string()),
            3 => {
                ("AMORTECEDOR DIANTEIRO PRESSURIZADO TURBOGAS".to_string(), "COFAP".to_string(), "GP32488".to_string())
            }
            _ => (
                if i <= 60 {
                    format!("FILTRO DE AR MOTOR SINTETICO MOD {i:02}")
                } else {
                    format!("PASTILHA DE FREIO CERAMICA SINTETICA MOD {i:02}")
                },
                if i % 2 == 0 { "GENERICA".to_string() } else { "BOSCH".to_string() },
                format!("ORIG-{i:04}"),
            ),
        };
        let mut f = l.ok("produto_novo", json!({}));
        f["nome"] = json!(nome);
        f["marca"] = json!(marca);
        f["codigoOriginal"] = json!(original);
        f["local"] = json!("A-01");
        f["custo"] = json!("");
        f["estoqueInicial"] = json!("10");
        f["precos"][0]["preco"] = json!("150,00");
        f["precos"][0]["lucro"] = json!("");
        let id = l.ok("produto_salvar", f)["id"].as_str().unwrap().to_string();
        if i == 2 {
            correia = id;
        }
    }

    let lista = l.ok("xml_pendencias_listar", json!({}));
    let pend = lista.as_array().unwrap().iter().find(|p| p["codigoFornecedor"] == "FAG-32206").unwrap()["id"].clone();
    l.ok("xml_pendencia_resolver", json!({ "id": pend, "acao": "ligar", "produtoId": correia }));
    l
}

/// T058 (20/11/2026) — a loja do grupo P do roteiro `app/testes/telas_compras_trocas_t054.py`:
/// a de `montar_lista_de_pecas` (com as 2 pendências de identificação XML) mais a
/// Bia (caixa, senha 1111), para a senha do gerente abrir por cima da janela de
/// pendências ao trocar para "Trazer cadastros".
#[test]
#[ignore = "só à mão: monta a loja do grupo P do roteiro da T054 a T058"]
fn montar_pendencias_com_caixa() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    let mut l = lista_de_pecas(&pasta);
    l.usuario_caixa("Bia", SENHA_BIA);
    l.para_o_programa();
    l.fechar();
}

/// N04 (dev.3.3, passo 7.5) — a loja do roteiro `app/testes/telas_lista_continua.py`:
/// - Ana (gerente, senha 1234);
/// - `RUSTINHO_LOJA_PECAS` peças (20.000 se não disser), cada uma com um nome
///   único "… LISTA 00001"…, algumas com acento e minúsculas (o desempate da
///   lista é o nome sem acento), metade com marca, todas com estoque e preço,
///   pelo comando da tela (`produto_salvar`), uma a uma: muitas ficam com a mesma
///   hora de alteração, como numa importação.
#[test]
#[ignore = "só à mão: monta a loja do roteiro da lista contínua de peças (N04)"]
fn montar_lista_continua() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    let quantas: usize = std::env::var("RUSTINHO_LOJA_PECAS").ok().and_then(|n| n.parse().ok()).unwrap_or(20_000);
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja Teste Auto Peças", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    for i in 1..=quantas {
        let nome = match i % 5 {
            0 => format!("Óleo lista {i:05}"),
            1 => format!("PASTILHA LISTA {i:05}"),
            2 => format!("Água lista {i:05}"),
            3 => format!("FILTRO LISTA {i:05}"),
            _ => format!("correia lista {i:05}"),
        };
        let mut f = l.ok("produto_novo", json!({}));
        f["nome"] = json!(nome);
        f["marca"] = json!(if i % 2 == 0 { "GENERICA" } else { "" });
        f["local"] = json!("A-01");
        f["custo"] = json!("");
        f["estoqueInicial"] = json!("3");
        f["precos"][0]["preco"] = json!("10,00");
        f["precos"][0]["lucro"] = json!("");
        l.ok("produto_salvar", f);
    }
    // T1 usa o núcleo de teste. Guardar a mesma massa antes de preparar
    // a entrada de Ana para o executável de desktop (estavel/comum.rs).
    if let Some(destino) = std::env::var_os("RUSTINHO_COPIA_PARA_T1") {
        let pasta_t1 = std::path::PathBuf::from(destino);
        std::fs::create_dir(&pasta_t1).unwrap();
        l.conexao().backup(rusqlite::MAIN_DB, pasta_t1.join("rustinho.db"), None).unwrap();
    }
    l.para_o_programa();
    l.fechar();
}

/// Geometria (dev.3.3, passo 1.3) — a loja do roteiro `app/testes/geometria_telas.py`:
/// Ana (gerente) e mais quatro usuários (5 na tela de entrada, como na revisão
/// visual da auditoria, VIS33-06) e algumas peças.
#[test]
#[ignore = "só à mão: monta a loja do roteiro de geometria"]
fn montar_geometria() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja Teste Auto Peças", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    for nome in ["Bia", "Carlos", "Dani", "Eduarda"] {
        l.usuario_caixa(nome, "1111");
    }
    for i in 1..=12 {
        l.peca(&format!("PECA DE GEOMETRIA {i:02}"), "", "10,00", "5");
    }
    let n: usize = std::env::var("RUSTINHO_NOTAS_T054").map_or(0, |s| s.parse().unwrap());
    if n > 0 {
        // C2 usa a lista toda. C3 a C6 abrem ou descartam as duas últimas
        // notas, com os XMLs assinados e intactos do acervo de testes.
        assert!(n >= 2);
        l.executar("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '11222333000181')");
        let notas = pasta.join("notas-t054");
        std::fs::create_dir(&notas).unwrap();
        let c = l.conexao();
        let disp: String =
            c.query_row("SELECT valor FROM config WHERE chave='dispositivo_id'", [], |r| r.get(0)).unwrap();
        let ana: String = c.query_row("SELECT id FROM usuario WHERE nome='Ana'", [], |r| r.get(0)).unwrap();
        let resumos = (1..=n - 2)
            .map(|i| {
                let nome = format!("nota-{i:03}.xml");
                serde_json::from_value(json!({
                    "numero": (1000+i).to_string(), "serie":"1", "emitenteNome":format!("FORNECEDOR {i:03}"),
                    "destinatarioDocumento": LOJA_CNPJ, "emissao":"08/10/2026", "total":"1,00",
                    "arquivos":[{"nome":nome, "caminho":notas.join(&nome)}]
                }))
                .unwrap()
            })
            .collect();
        rustinho_nucleo::compras::espera::depois_de_importar(&c, &disp, &ana, &[], resumos, &[]).unwrap();
        for (i, xml) in [
            (n - 1, include_str!("pki/xml/acervo/exportacao/compras/nf501.xml")),
            (n, include_str!("pki/xml/acervo/exportacao/compras/nf502.xml")),
        ] {
            std::fs::write(notas.join(format!("nota-{i:03}.xml")), xml).unwrap();
        }
        let lote = l.ok("compra_importar", json!({"caminhos":[notas], "guardarEspera":true}));
        assert_eq!(lote["compras"], json!([]));
        assert_eq!(lote["erros"], json!([]));
        let fila = l.ok("compras_espera", json!({}));
        assert_eq!(fila["notas"].as_array().unwrap().len(), n);
        for i in [n - 1, n] {
            let nota = &fila["notas"][i - 1];
            assert_eq!(nota["arquivo"], format!("nota-{i:03}.xml"));
            let ficha = l.ok("compras_espera_nota", json!({"id": nota["id"]}));
            assert_eq!(ficha["aviso"], "");
            assert!(!ficha["itens"].as_array().unwrap().is_empty());
        }
    }
    l.para_o_programa();
    l.fechar();
}

/// Chamadas com a senha do gerente (dev.3.3, passo 2.1: H11 e H12) — a loja do
/// roteiro `app/testes/telas_chamadas_gerente.py`:
/// - Ana (gerente, senha 1234) e o caixa aberto;
/// - a cliente "Oficina do Zé" com R$ 300,00 no crediário (3 parcelas) e um
///   recebimento de R$ 100,00 (o que o roteiro estorna);
/// - o backup apontado para `<pasta>/backups` (o roteiro troca a pasta por um
///   arquivo para provocar o erro).
///
/// Grava `<pasta>/ids.json` com o id da cliente, para o roteiro abrir a conta dela.
#[test]
#[ignore = "só à mão: monta a loja do roteiro das chamadas com a senha do gerente (H11, H12)"]
fn montar_chamadas_gerente() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja Teste Auto Peças", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    let cliente = l.pessoa("cliente", "Oficina do Zé");
    l.ok(
        "receber_lancar",
        json!({ "clienteId": cliente, "descricao": "caderno de setembro", "valor": "300", "parcelas": 3,
                "primeiroVencimento": "" }),
    );
    l.ok("caixa_abrir", json!({ "valor": "50" }));
    let conta = l.ok("receber_cliente", json!({ "id": cliente, "todas": false }));
    let parcela = conta["parcelas"][0]["id"].as_str().unwrap().to_string();
    l.ok("receber_baixar", json!({ "clienteId": cliente, "contas": [parcela], "valor": "100", "forma": "dinheiro" }));
    let backups = pasta.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let b = l.ok("backup_ler", json!({}));
    l.ok("backup_salvar", json!({ "pasta": backups.display().to_string(), "hora": b["hora"], "dias": b["dias"] }));
    std::fs::write(pasta.join("ids.json"), json!({ "cliente": cliente }).to_string()).unwrap();
    l.para_o_programa();
    l.fechar();
}

/// Números das telas (dev.3.3, passo 2.2: H13, ARQ-09) — a loja do roteiro
/// `app/testes/telas_numeros.py`: Ana (gerente, senha 1234), o caixa aberto e
/// uma peça vendida a quilo com o código de barras 7891000000014 (entra direto no carrinho).
#[test]
#[ignore = "só à mão: monta a loja do roteiro dos números das telas (H13, ARQ-09)"]
fn montar_numeros_das_telas() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja Teste Auto Peças", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    let mut f = l.ok("produto_novo", json!({}));
    f["nome"] = json!("PARAFUSO SINTETICO A GRANEL");
    f["codigoBarras"] = json!("7891000000014");
    f["unidade"] = json!("KG");
    f["estoqueInicial"] = json!("100");
    f["precos"][0]["preco"] = json!("2,00");
    f["precos"][0]["lucro"] = json!("");
    l.ok("produto_salvar", f);
    l.ok("caixa_abrir", json!({ "valor": "50" }));
    l.para_o_programa();
    l.fechar();
}

/// Campanha L5 (preparação da fase 9, ensaio) — a loja com os dados de
/// demonstração que `app/testes/captura/percorrer.sh` procura (veja o LEIA-ME
/// de `app/testes/captura/`): "Auto Pecas Modelo", Caixa 1, Ana (gerente,
/// 1234) e mais 4 usuários; "Amortecedor dianteiro Onix", "Pastilha de freio
/// dianteira Gol" e mais duas peças; a cliente "Oficina do Joao" e um
/// fornecedor; o caixa aberto com R$ 100,00; uma venda em dinheiro e uma no
/// crediário da "Oficina do Joao"; um recebimento estornado; dois backups.
///
/// Diferença declarada do LEIA-ME: os dados são criados pelos comandos das
/// telas (o mesmo caminho do núcleo), não clicando na interface.
#[test]
#[ignore = "só à mão: monta a loja da campanha L5 (ensaio da fase 9)"]
fn montar_campanha_l5() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Auto Pecas Modelo", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    l.executar(&format!("INSERT INTO config (chave, valor) VALUES ('loja_cnpj', '{LOJA_CNPJ}')"));
    for nome in ["Bia", "Carlos", "Dani", "Eduarda"] {
        l.usuario_caixa(nome, "1111");
    }
    let amortecedor = l.peca("Amortecedor dianteiro Onix", "120,00", "250,00", "6");
    let pastilha = l.peca("Pastilha de freio dianteira Gol", "40,00", "90,00", "10");
    l.peca("Filtro de oleo do motor", "15,00", "35,00", "20");
    l.peca("Correia dentada", "50,00", "110,00", "4");
    let joao = l.pessoa("cliente", "Oficina do Joao");
    l.pessoa("fornecedor", "Distribuidora Vale");
    l.ok("caixa_abrir", json!({ "valor": "100" }));
    l.vender(&[(&pastilha, "1")], &[("dinheiro", "90")]);
    l.vender_com(&[(&amortecedor, "1")], &[("crediario", "250")], json!({ "clienteId": joao, "parcelas": 2 }));
    let rec = l.ok("receber_baixar", json!({ "clienteId": joao, "contas": [], "valor": "50", "forma": "dinheiro" }));
    let rid = rec["id"].as_str().unwrap().to_string();
    l.ok("recebimento_estornar", json!({ "id": rid, "motivo": "lançado errado (teste)" }));
    let backups = pasta.join("backups");
    std::fs::create_dir_all(&backups).unwrap();
    let b = l.ok("backup_ler", json!({}));
    l.ok("backup_salvar", json!({ "pasta": backups.display().to_string(), "hora": b["hora"], "dias": b["dias"] }));
    for _ in 0..2 {
        rustinho_nucleo::backup::fazer(&l.db, false).unwrap();
        // Nomes dos arquivos pela hora: um segundo entre os dois.
        std::thread::sleep(std::time::Duration::from_millis(1100));
    }
    l.para_o_programa();
    l.fechar();
}

/// H24 (dev.3.3, passo 7.2) — o caixa do roteiro `app/testes/telas_juntar_h24.py`,
/// no meio de uma entrada numa loja, com dado chegado:
/// - o caixa novo começou a entrar pelo comando da tela (`sync_juntar`:
///   "Caixa 2", a senha da rede, sem endereço);
/// - recebeu parte de outra loja (a configuração dela, 3 peças e um cliente;
///   nenhum usuário) pela mesma função que aplica o que chega pela rede
///   (`sync::aplicar`). É o estado de uma entrada interrompida (o programa
///   fechou, ou a rede caiu, antes de chegar o usuário): ao abrir, o Rustinho
///   volta para a tela de juntar.
///
/// A outra loja fica numa pasta à parte, apagada no fim.
#[test]
#[ignore = "só à mão: monta o caixa do roteiro do Juntar com dado chegado (H24)"]
fn montar_juncao_com_dado_chegado() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut origem = Loja::nova("juntar-h24-origem");
    for nome in ["CORREIA DENTADA SINTETICA JUNTAR", "FILTRO DE OLEO SINTETICO JUNTAR", "PASTILHA SINTETICA JUNTAR"] {
        origem.peca(nome, "10,00", "25,00", "5");
    }
    origem.pessoa("cliente", "Cliente Sintetico da Juncao");
    let (lista, _) = rustinho_nucleo::sync::alteracoes_desde(&origem.conexao(), 0, 10_000_000).unwrap();
    let sem_usuario: Vec<_> = lista.into_iter().filter(|a| a.tabela != "usuario").collect();
    // 010 (T006b; dívida achada na bateria da T017): a entrada é a da Beta (o convite aprovado pela Ana, a linha-raiz
    // fixada e a troca ligada), no lugar do `sync_juntar` com a senha da rede, que saiu com o protocolo 3.
    origem.fechar();
    let a = rustinho_nucleo::banco::Banco::abrir(&origem.db).unwrap();
    let ana: String = a.conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |r| r.get(0)).unwrap();
    rustinho_nucleo::sync::para_testes_beta::aprovar_na_beta(
        &a,
        &ana,
        SENHA_ANA,
        &pasta.join("rustinho.db"),
        "Caixa 2",
    )
    .unwrap();
    drop(a);
    drop(origem);

    let mut b = rustinho_nucleo::banco::Banco::abrir(&pasta.join("rustinho.db")).unwrap();
    assert!(rustinho_nucleo::sync::aplicar(&mut b.conn, &sem_usuario).unwrap() > 0, "chegou parte da loja");
    drop(b);

    let mut l = Loja::abrir_em(&pasta, false);
    let e = l.ok("estado", json!({}));
    assert_eq!(e["primeiraVez"], true, "sem usuário ainda: {e}");
    assert_eq!(e["juntando"], true, "no meio da entrada: {e}");
    assert_eq!(l.numero("SELECT COUNT(*) FROM produto"), 3, "as 3 peças chegaram");
    l.fechar();
}

// ---------------------------------------------------------------------------
// T014 (0.9.19-dev.2, protocolo 4): os dois lados do roteiro
// `app/testes/telas_dev2_protocolo4.py`. O Rustinho de verdade (na tela) faz um
// papel; o outro é feito aqui, pelo núcleo e pelos mesmos comandos das telas.
// Conversam com o roteiro por arquivos na pasta `RUSTINHO_P4_TROCA` (cada um
// escrito inteiro de uma vez, pelo nome definitivo depois de pronto).
// ---------------------------------------------------------------------------

/// Escreve `nome` na pasta de troca (num temporário e depois pelo nome final).
fn p4_escrever(troca: &std::path::Path, nome: &str, texto: &str) {
    let tmp = troca.join(format!(".{nome}.novo"));
    std::fs::write(&tmp, texto).unwrap();
    std::fs::rename(&tmp, troca.join(nome)).unwrap();
}

/// Espera o roteiro escrever `nome` (até `segundos`); devolve o texto.
fn p4_esperar(troca: &std::path::Path, nome: &str, segundos: u64) -> Option<String> {
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(segundos);
    while std::time::Instant::now() < fim {
        if let Ok(t) = std::fs::read_to_string(troca.join(nome)) {
            return Some(t.trim().to_string());
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    None
}

/// T014 — o caixa da loja (a raiz) servindo pelo motor, numa porta sorteada. O
/// caixa novo é o Rustinho de verdade, na tela de Juntar:
/// 1. monta a loja (Ana gerente, um cliente, a troca ligada) e liga o motor;
/// 2. quando a loja já é a raiz, escreve `porta.txt`;
/// 3. espera `codigo.txt` (o código que o roteiro leu na tela do caixa novo), gera o
///    convite pela API, com a gerente, e escreve `convite.txt`;
/// 4. serve até `fim.txt` (ou 5 minutos).
#[test]
#[ignore = "só à mão: o caixa da loja do roteiro do protocolo 4 (T014)"]
fn servir_loja_p4() {
    let (Some(pasta), Some(troca)) = (std::env::var_os("RUSTINHO_LOJA_TESTE"), std::env::var_os("RUSTINHO_P4_TROCA"))
    else {
        return;
    };
    let (pasta, troca) = (std::path::PathBuf::from(pasta), std::path::PathBuf::from(troca));
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::create_dir_all(&troca).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja do Convite", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    l.pessoa("cliente", "Cliente Sintetico do Convite");
    l.ok("sync_salvar", json!({ "ligado": true, "senha": "rede-da-loja-p4", "enderecos": "" }));
    let motor = rustinho_nucleo::sync::Motor::iniciar(pasta.join("rustinho.db"), 0, 0);
    let (tcp, _) = motor.portas(std::time::Duration::from_secs(20)).expect("as portas do motor abriram");
    let fim = std::time::Instant::now() + std::time::Duration::from_secs(90);
    while l.numero("SELECT COUNT(*) FROM config WHERE chave = 'p4_raiz' AND valor <> ''") == 0 {
        assert!(std::time::Instant::now() < fim, "a loja não virou a raiz do protocolo 4");
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    p4_escrever(&troca, "porta.txt", &tcp.to_string());
    let codigo = p4_esperar(&troca, "codigo.txt", 300).expect("o roteiro não mandou o código");
    let r = l.chamar("p4_gerar_convite", json!({ "codigoPedido": codigo, "nome": "Caixa Novo" }));
    match r["ok"].as_bool() {
        Some(true) => p4_escrever(&troca, "convite.txt", r["dados"]["convite"].as_str().unwrap()),
        _ => p4_escrever(&troca, "erro.txt", &r.to_string()),
    }
    let _ = p4_esperar(&troca, "fim.txt", 300);
    let mut motor = motor;
    let _ = motor.encerrar(std::time::Duration::from_secs(10));
}

/// T014 — o caixa novo, pelo núcleo; a loja é o Rustinho de verdade (o gerente
/// aprova na tela de Configurações):
/// 1. escreve `codigo.txt` (o código deste caixa novo);
/// 2. espera `convite.txt` (o convite que o roteiro leu na tela do gerente) e entra
///    pelo convite no endereço `RUSTINHO_P4_ENDERECO`; escreve `entrou.txt` ("ok" ou
///    o erro);
/// 3. puxa os dados da loja uma vez (a loja passa a conhecer este caixa) e escreve
///    `puxou.txt` ("ok" ou o erro);
/// 4. espera `fim.txt` (ou 5 minutos).
#[test]
#[ignore = "só à mão: o caixa novo do roteiro do protocolo 4 (T014)"]
fn entrar_por_convite_p4() {
    let (Some(pasta), Some(troca)) = (std::env::var_os("RUSTINHO_LOJA_TESTE"), std::env::var_os("RUSTINHO_P4_TROCA"))
    else {
        return;
    };
    let (pasta, troca) = (std::path::PathBuf::from(pasta), std::path::PathBuf::from(troca));
    let endereco = std::env::var("RUSTINHO_P4_ENDERECO").unwrap_or_else(|_| "127.0.0.1:47810".into());
    std::fs::create_dir_all(&pasta).unwrap();
    std::fs::create_dir_all(&troca).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    let id = l.ok("p4_identidade", json!({}));
    p4_escrever(&troca, "codigo.txt", id["codigoPedido"].as_str().unwrap());
    let convite = p4_esperar(&troca, "convite.txt", 300).expect("o roteiro não mandou o convite");
    let r = l.chamar("p4_juntar_com_convite", json!({ "convite": convite, "enderecos": endereco }));
    if r["ok"] != true {
        p4_escrever(&troca, "entrou.txt", &r.to_string());
        return;
    }
    p4_escrever(&troca, "entrou.txt", "ok");
    l.fechar();
    let caminho = pasta.join("rustinho.db");
    let mut motor = rustinho_nucleo::sync::Motor::iniciar(caminho.clone(), 0, 0);
    let (tcp, _) = motor.portas(std::time::Duration::from_secs(20)).expect("as portas do motor abriram");
    let puxou = rustinho_nucleo::sync::puxar(&caminho, &endereco, tcp);
    p4_escrever(
        &troca,
        "puxou.txt",
        &match puxou {
            Ok(_) => "ok".to_string(),
            Err(e) => e.to_string(),
        },
    );
    let _ = p4_esperar(&troca, "fim.txt", 300);
    let _ = motor.encerrar(std::time::Duration::from_secs(10));
}

/// P8. O segundo caixa já foi convidado, sincronizou e ficou desligado. A
/// resposta na própria conexão precisa confirmar a retirada na tela da loja.
#[test]
#[ignore = "só à mão: reconectar o caixa de teste com a tela de Usuários aberta no outro"]
fn reconectar_caixa_p4() {
    let pasta = std::env::var_os("RUSTINHO_LOJA_TESTE").expect("pasta do caixa de teste");
    let caminho = std::path::PathBuf::from(pasta).join("rustinho.db");
    rustinho_nucleo::sync::puxar(&caminho, "127.0.0.1:47810", 0).expect("o caixa não retomou a troca");
}

/// T014 — a loja (Ana gerente, um cliente, a troca ligada) para o Rustinho de
/// verdade abrir; o motor dele a torna a raiz do protocolo 4 ao começar.
#[test]
#[ignore = "só à mão: a loja do roteiro do protocolo 4 em que o gerente aprova pela tela (T014)"]
fn montar_loja_p4() {
    let Some(pasta) = std::env::var_os("RUSTINHO_LOJA_TESTE").map(std::path::PathBuf::from) else { return };
    std::fs::create_dir_all(&pasta).unwrap();
    let mut l = Loja::abrir_em(&pasta, false);
    l.ok(
        "configurar_inicio",
        json!({ "loja": "Loja do Gerente", "caixa": "Caixa 1", "nome": "Ana",
                "senha": SENHA_ANA, "senha2": SENHA_ANA }),
    );
    l.pessoa("cliente", "Cliente Sintetico da Loja do Gerente");
    l.ok("sync_salvar", json!({ "ligado": true, "senha": "rede-da-loja-p4", "enderecos": "" }));
    l.para_o_programa();
    l.fechar();
}

// ---------------------------------------------------------------------------
// 017 (T011): o núcleo de verdade para as telas do `app/testes/qml_017_saida_nucleo.py`. A tela de verdade (Main.qml e
// Api.qml) manda cada comando por aqui, em vez da ponte do programa.
// ---------------------------------------------------------------------------

/// Um pedido: a rota (o nome do comando) e o corpo (os dados, em JSON).
fn pedido_da_tela(ligacao: &mut std::net::TcpStream) -> Option<(String, String)> {
    use std::io::{BufRead, BufReader, Read};
    let mut leitor = BufReader::new(ligacao);
    let mut linha = String::new();
    leitor.read_line(&mut linha).ok()?;
    let rota = linha.split_whitespace().nth(1)?.trim_start_matches('/').to_string();
    let mut tamanho = 0;
    loop {
        let mut cabecalho = String::new();
        if leitor.read_line(&mut cabecalho).ok()? == 0 || cabecalho.trim().is_empty() {
            break;
        }
        if let Some(n) = cabecalho.to_lowercase().strip_prefix("content-length:") {
            tamanho = n.trim().parse().ok()?;
        }
    }
    let mut corpo = vec![0; tamanho];
    leitor.read_exact(&mut corpo).ok()?;
    Some((rota, String::from_utf8(corpo).ok()?))
}

/// Responde aos comandos das telas em `127.0.0.1:RUSTINHO_PORTA`, com as lojas em `RUSTINHO_LOJA_TESTE`. Só para o teste:
/// - `_loja`: abre (ou cria) a loja da pasta com o nome dado;
/// - `_cair`: o próximo comando derruba o programa depois dos milissegundos dados, onde quer que esteja (a queda no meio);
/// - `_sql`: um número lido do banco (ou o que outro computador teria mudado nele), por uma conexão à parte.
#[test]
#[ignore = "só à mão: o núcleo de verdade para as telas da saída de um gerente (017)"]
fn servir_as_telas() {
    use std::io::Write;
    let (Some(pasta), Ok(porta)) = (std::env::var_os("RUSTINHO_LOJA_TESTE"), std::env::var("RUSTINHO_PORTA")) else {
        return;
    };
    let pasta = std::path::PathBuf::from(pasta);
    let ouvinte = std::net::TcpListener::bind(("127.0.0.1", porta.parse::<u16>().unwrap())).unwrap();
    let mut loja: Option<Loja> = None;
    let mut cair: Option<u64> = None;
    for ligacao in ouvinte.incoming() {
        let Ok(mut ligacao) = ligacao else { continue };
        let Some((rota, corpo)) = pedido_da_tela(&mut ligacao) else { continue };
        let resposta = match rota.as_str() {
            "_loja" => {
                drop(loja.take());
                let dela = pasta.join(corpo.trim());
                std::fs::create_dir_all(&dela).unwrap();
                loja = Some(Loja::abrir_em(&dela, false));
                "ok".to_string()
            }
            "_cair" => {
                cair = corpo.trim().parse().ok();
                "ok".to_string()
            }
            "_sql" if corpo.starts_with("SELECT") => loja.as_ref().expect("a loja aberta").numero(&corpo).to_string(),
            "_sql" => {
                loja.as_ref().expect("a loja aberta").executar(&corpo);
                "ok".to_string()
            }
            comando => {
                if let Some(ms) = cair.take() {
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(ms));
                        std::process::abort();
                    });
                }
                loja.as_mut().expect("a loja aberta").servico().chamar(comando, &corpo)
            }
        };
        let _ = write!(
            ligacao,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resposta}",
            resposta.len()
        );
    }
}
