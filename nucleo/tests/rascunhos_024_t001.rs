//! 024 T001 (`02a` §10, item 3; `02d` §11; `02f` N1 e N2): os tipos de rascunho das telas que ainda não guardavam nada,
//! e o filtro que não deixa senha, convite nem código de recuperação chegarem ao disco. Dados de mentira.

use std::path::{Path, PathBuf};

use rustinho_nucleo::banco::Banco;
use rustinho_nucleo::recuperacao::{self, GuardarEntrada};
use rustinho_nucleo::troca::protocolo4::{cofre, loja};
use rustinho_nucleo::usuarios;
use serde_json::{json, Value};

const NOVOS: [(&str, &str); 6] = [
    ("importacao", "Importação de arquivos"),
    ("janelinha", "Anotação"),
    ("encomenda", "Encomenda"),
    ("financeiro", "Financeiro"),
    ("usuario", "Cadastro de usuário"),
    ("configuracoes", "Configurações"),
];

struct Pasta(PathBuf);
impl Pasta {
    fn nova(nome: &str) -> Pasta {
        let p = std::env::temp_dir().join(format!("rustinho-024-t001-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Pasta(p)
    }
}
impl Drop for Pasta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn rascunho(tipo: &str, titulo: &str, estado: Value) -> GuardarEntrada {
    GuardarEntrada { tipo: tipo.into(), titulo: titulo.into(), estado, ..Default::default() }
}

/// O texto aparece em algum arquivo da pasta (o banco, o -wal, o que houver)?
fn nos_arquivos(pasta: &Path, texto: &str) -> bool {
    let procura = texto.as_bytes();
    std::fs::read_dir(pasta).unwrap().any(|a| {
        let bytes = std::fs::read(a.unwrap().path()).unwrap();
        bytes.windows(procura.len()).any(|j| j == procura)
    })
}

#[test]
fn t001_cada_tipo_novo_guarda_lista_abre_e_tem_nome() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    for (tipo, nome) in NOVOS {
        let g = recuperacao::guardar(
            &b.conn,
            &b.dispositivo,
            &ana.id,
            GuardarEntrada {
                alvo_id: format!("alvo-{tipo}"),
                chave_operacao: format!("chave-{tipo}"),
                ..rascunho(tipo, "", json!({ "motivo": "Cliente desistiu", "valor": "123,45" }))
            },
        )
        .unwrap_or_else(|e| panic!("{tipo}: {e}"));
        assert_eq!(g.titulo, nome, "sem título, vale o nome do tipo");
        let painel = recuperacao::listar(&b.conn, &b.dispositivo, &ana.id, true).unwrap();
        let linha = painel.meus.iter().find(|r| r.id == g.id).unwrap_or_else(|| panic!("{tipo} fora dos Rascunhos"));
        assert_eq!((linha.tipo.as_str(), linha.tipo_nome.as_str()), (tipo, nome));
        let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana.id, &g.id, "", "").unwrap().unwrap();
        assert_eq!(aberto.estado, json!({ "motivo": "Cliente desistiu", "valor": "123,45" }), "{tipo}");
        assert!(aberto.rascunho && !aberto.resumo.ja_concluida && !aberto.resumo.conflito_base, "{tipo}");
    }
    let recusa = recuperacao::guardar(&b.conn, &b.dispositivo, &ana.id, rascunho("inventado", "", json!({})));
    assert!(recusa.is_err(), "a lista de tipos continua fechada");
}

/// Guarda: o que a versão de antes gravou (os tipos de antes, sem nada novo na linha) abre igual.
#[test]
fn t001_rascunho_de_antes_abre() {
    let b = Banco::em_memoria().unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    let estado = r#"{"nome":"Correia dentada","custo":"25,00","codigos":["0142"]}"#;
    b.conn
        .execute(
            "INSERT INTO trabalho (id, usuario_id, dispositivo_origem, tipo, alvo_id, titulo, formato_versao,
                 estado_json, resumo_sha256, percurso_json, base_atualizado_em, chave_operacao, situacao,
                 conflito_origem, criado_em, atualizado_em, atualizado_ms, guardado_aqui_ms, anotado, exige_conferencia)
             VALUES ('antigo', ?1, ?2, 'peca', '', 'Correia dentada', 1, ?3, ?4, '[]', '', '', 'aberto', 0,
                 '2026-12-20T10:00:00Z', ?5, 1, 1, 0, 0)",
            [&ana.id, &b.dispositivo, estado, &recuperacao::sha256_hex(estado), &rustinho_nucleo::tempo::agora()],
        )
        .unwrap();
    let aberto = recuperacao::abrir_meu(&b.conn, &b.dispositivo, &ana.id, "antigo", "", "").unwrap().unwrap();
    assert_eq!(aberto.estado, serde_json::from_str::<Value>(estado).unwrap());
    assert_eq!(aberto.resumo.situacao, "aberto");
    assert!(!aberto.resumo.usou_versao_anterior);
}

/// RF-67: a busca nos arquivos do banco não acha senha, convite nem código, venham com o nome que vierem ou colados no
/// campo errado. O que não é segredo continua guardado.
#[test]
fn t001_segredos_colados_no_campo_errado() {
    segredos_nao_chegam_ao_disco("segredos", &NOVOS.map(|(tipo, _)| tipo));
}

/// O mesmo nos rascunhos que já existiam (a Venda): o convite dentro do retrato chegava ao disco.
#[test]
fn t001_segredos_no_rascunho_de_hoje() {
    segredos_nao_chegam_ao_disco("segredos-venda", &["venda"]);
}

fn segredos_nao_chegam_ao_disco(pasta: &str, tipos: &[&str]) {
    let p = Pasta::nova(pasta);
    let b = Banco::abrir(&p.0.join("rustinho.db")).unwrap();
    let ana = usuarios::criar(&b.conn, &b.dispositivo, "Ana", "balcao-azul-2026", true).unwrap();
    // As formas de verdade: a de quem gera o convite e a de quem gera o código.
    let convite = cofre::formatar_segredo_convite(&[0x5a; 16]);
    let outro_convite = cofre::formatar_segredo_convite(&[0x91; 16]);
    let codigo = loja::formatar_codigo("K7M2P9QRST0123456789");
    let outro_codigo = loja::formatar_codigo("ABCDEFGHJKMNPQRSTVWX");
    assert_eq!((convite.len(), codigo.len()), (31, 24), "a forma mostrada mudou: o filtro precisa mudar junto");
    let qr = format!("RUST4|{outro_convite}|0193a1b2-c3d4|aa11|bb22|192.168.0.12:47811");
    for tipo in tipos {
        recuperacao::guardar(
            &b.conn,
            &b.dispositivo,
            &ana.id,
            GuardarEntrada {
                percurso: json!([{ "tela": "TelaJuntar", "convite": "passo-convite-1" }]),
                ..rascunho(
                    tipo,
                    &format!("Caixa novo {codigo}"),
                    json!({
                        "senha": "balcao-azul-7", "senhaNova2": "balcao-azul-8",
                        "convite": "texto-convite-2", "conviteGerado": { "texto": "texto-convite-3" },
                        "conviteRecebido": ["texto-convite-4"],
                        "codigoDeRecuperacao": "texto-codigo-1", "codigo_recuperacao": "texto-codigo-2",
                        "Código de recuperação": "texto-codigo-3", "recuperacaoCodigo": "texto-codigo-4",
                        "motivo": format!("Anotei aqui: {convite}, para não esquecer"),
                        "busca": outro_codigo.to_lowercase(),
                        "lidos": [qr, "7891234567895"],
                        "codigoPedido": "AB12-CD34", "endereco": "192.168.0.12", "codigo": "0142",
                    }),
                )
            },
        )
        .unwrap_or_else(|e| panic!("{tipo}: {e}"));
    }
    drop(b);
    let segredos = [
        "balcao-azul-7",
        "balcao-azul-8",
        "passo-convite-1",
        "texto-convite-2",
        "texto-convite-3",
        "texto-convite-4",
        "texto-codigo-1",
        "texto-codigo-2",
        "texto-codigo-3",
        "texto-codigo-4",
        &convite,
        &outro_convite,
        &codigo,
        &outro_codigo.to_lowercase(),
        "RUST4|",
    ];
    let achados: Vec<&&str> = segredos.iter().filter(|s| nos_arquivos(&p.0, s)).collect();
    assert!(achados.is_empty(), "no disco: {achados:?}");
    for fica in ["Anotei aqui: , para não esquecer", "7891234567895", "AB12-CD34", "192.168.0.12", "0142", "Caixa novo"]
    {
        assert!(nos_arquivos(&p.0, fica), "não é segredo e sumiu: {fica}");
    }
}

/// O segredo no meio de uma anotação sai sozinho: o que está em volta fica letra por letra.
#[test]
fn t001_so_o_segredo_sai_da_anotacao() {
    let convite = cofre::formatar_segredo_convite(&[0x5a; 16]);
    let codigo = loja::formatar_codigo("K7M2P9QRST0123456789");
    let qr = format!("RUST4|{convite}|0193a1b2-c3d4|aa11|bb22|192.168.0.12:47811");
    let casos = [
        (format!("Anotei: {convite}, do balcão"), "Anotei: , do balcão"),
        (format!("código -{codigo}- do Zé"), "código -- do Zé"),
        (format!("{codigo}/{convite}"), "/"),
        (format!("li \"{qr}\" ontem"), "li \"\" ontem"),
        (format!("li '{}' ontem", qr.to_lowercase()), "li '' ontem"),
        (format!("{qr} e saí"), " e saí"),
        ("Pastilha TRUST4|dianteira".to_string(), "Pastilha TRUST4|dianteira"),
    ];
    for (texto, fica) in casos {
        assert_eq!(recuperacao::sanitizar_estado(&json!({ "nota": texto })), json!({ "nota": fica }), "{texto}");
    }
}

/// O filtro é só da forma exata: nada do que a loja digita todo dia pode sair do rascunho.
#[test]
fn t001_o_que_a_pessoa_digita_nao_sai_do_rascunho() {
    let estado = json!({
        "placa": "ABC-1234", "telefone": "(15) 99808-0000", "serie": "AAAA-1111-BBBB", "peca": "ABCDE-FGHJK",
        "so_numeros": "12345-23456-34567-45678-56789-1 e 2222-3333-4444-5555-6666",
        "uuid": "0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b", "chave": "35260944666777000101550010000083731000083730",
        "frase": "RUST é uma marca | e não um convite - certo?", "acentos": "Ação, coração – água…",
        "codigo": "0142", "codigos": ["01802", "FR-0142"], "recuperacaoAutomatica": true, "numero": 12, "nada": null
    });
    assert_eq!(recuperacao::sanitizar_estado(&estado), estado);
}

/// O rascunho do financeiro é só de quem o começou: a colega não o vê, não o abre, não o conclui nem o descarta, e o
/// gerente sabe apenas que existe um (a regra de todos os rascunhos, `DR-3`).
#[test]
fn t001_ninguem_ve_o_rascunho_financeiro_de_outro() {
    let b = Banco::em_memoria().unwrap();
    let (c, disp) = (&b.conn, &b.dispositivo);
    let ana = usuarios::criar(c, disp, "Ana", "balcao-azul-2026", true).unwrap();
    usuarios::definir_gerente(c, &ana.id, true).unwrap();
    let bia = usuarios::criar(c, disp, "Bia", "oficina-verde-77", true).unwrap();
    let caio = usuarios::criar(c, disp, "Caio", "estoque-azul-55", true).unwrap();
    let g = recuperacao::guardar(
        c,
        disp,
        &caio.id,
        GuardarEntrada {
            alvo_id: "conta-1".into(),
            ..rascunho("financeiro", "Pagamento: Aluguel", json!({ "acao": "pagar", "valor": "1.234,56" }))
        },
    )
    .unwrap();
    for (pessoa, gerente) in [(&ana, true), (&bia, false)] {
        let painel = recuperacao::listar(c, disp, &pessoa.id, gerente).unwrap();
        let tudo = serde_json::to_string(&painel).unwrap();
        assert!(!tudo.contains("Aluguel") && !tudo.contains("1.234,56") && !tudo.contains(&g.id), "{tudo}");
        assert_eq!(painel.outros_ativos.total_trabalhos, i64::from(gerente), "só o gerente sabe que existe um");
        assert!(!matches!(recuperacao::abrir_meu(c, disp, &pessoa.id, &g.id, "", ""), Ok(Some(_))));
        assert!(!matches!(recuperacao::abrir_meu(c, disp, &pessoa.id, "", "financeiro", "conta-1"), Ok(Some(_))));
        let _ = recuperacao::concluir_meu(c, disp, &pessoa.id, &g.id, "financeiro", "conta-1");
        let _ = recuperacao::descartar_meu(c, disp, &pessoa.id, &g.id, "tentativa");
        assert!(recuperacao::gerente_abrir_desativado(c, disp, &pessoa.id, &g.id, "tentativa").is_err());
    }
    let aberto = recuperacao::abrir_meu(c, disp, &caio.id, &g.id, "", "").unwrap().expect("continua inteiro");
    assert_eq!(aberto.estado["valor"], "1.234,56");
}
