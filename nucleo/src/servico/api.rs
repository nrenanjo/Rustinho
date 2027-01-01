//! Porta de entrada do núcleo: a interface manda um comando com dados em
//! JSON e recebe a resposta em JSON.
//!
//! Resposta de sucesso: `{"ok": true, "dados": ...}`
//! Resposta de erro:    `{"ok": false, "erro": "mensagem", "campo": "nome"}`

mod busca_inicio;
mod fila_busca;
mod olho;
use crate::troca::protocolo4::acao::VerificacaoDoAperto;
pub use olho::AtividadeNaJanela;
#[path = "juncao_usuarios.rs"]
mod juncao_usuarios;
use crate::troca::protocolo4::codigo::{self as codigo_da_conta, CodigoNovo};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};

use crate::banco::Banco;
use crate::cadastros::sem_uso;
use crate::despacho::{campo_da_senha, erro_confirme_com_a_senha, ler, Acesso, Classe, Comando, Estorno, Id, Pedido};
use crate::erro::{Erro, Resultado};
use crate::{
    arquivos, atribuicao, auditoria, avisos, backup, busca, caixa, cheques, codigo, comissoes, compras, config,
    consulta, devolucoes, documento, dre, encomendas, etiquetas, faixas, financeiro, fiscal, fiscal_descoberta,
    fiscal_porta, importar, impressao, menu, nota_fiscal, numeros, oficina, pagar, painel, pessoas, precos, produtos,
    receber, reposicao, requisitos, sync, texto, unidades, usuarios, vendas,
};

/// Versão do Rustinho. Mora na base (`rustinho_base::VERSAO`) para quem grava
/// a versão (registro, backup) não depender do serviço; continua aqui também.
pub use rustinho_base::VERSAO;

const TENTATIVAS_MAXIMAS: u32 = 5;
/// Segundos de espera depois de muitas senhas erradas seguidas.
const ESPERA_APOS_ERROS: i64 = 30;
/// 010 (T017, B-25; desenho A §7.2): a promoção com a senha de gerente igual à de caixa da pessoa.
pub const TEXTO_SENHA_IGUAL_A_DE_CAIXA: &str =
    "A senha de gerente precisa ser diferente da senha de caixa desta pessoa.";
/// 010 (T018; desenho A §8.2, B-8): as recusas de mexer na linha de um gerente da Beta pelo cadastro ou pelo mapa.
/// 017 (T011; desenho v2 §1.3.7): os "a si" conduzem a "Minha conta", onde ficam as duas saídas.
pub const TEXTO_REBAIXAR_A_SI: &str =
    "Você é gerente, e o cargo não muda por este cadastro. Para deixar de ser gerente, use \"Minha conta\", em \
     Configurações, na aba Loja.";
pub const TEXTO_DESATIVAR_A_SI: &str =
    "Você é gerente, e por este cadastro não sai da loja. Para sair, use \"Minha conta\", em Configurações, na aba \
     Loja.";
pub const TEXTO_REBAIXAR_OUTRO: &str = "Um gerente não tira outro gerente do cargo.";
pub const TEXTO_DESATIVAR_OUTRO: &str = "Um gerente não desativa outro gerente.";
/// 010 (T018, parecer 77, B-8): criar ou promover um gerente com "Ativo" desmarcado.
pub const TEXTO_GERENTE_SEMPRE_ATIVO: &str =
    "Um gerente fica sempre ativo. Marque \"Ativo\", ou deixe a pessoa como caixa.";
/// D-07: a sessão (ou a entrada) de uma pessoa desativada em Usuários.
pub const TEXTO_SESSAO_DE_DESATIVADO: &str = "Seu usuário foi desativado. Fale com o gerente.";
/// 017 (T007): a troca do código de recuperação no histórico (o código nunca vai para lá).
const CODIGO_NOVO: &str = "Código de recuperação novo";
/// 017 (T009): um comando só de gerente (sair, deixar ou receber permissões) numa sessão que não é de um.
pub const TEXTO_SO_PARA_GERENTES: &str = "Isto é só para os gerentes da loja, cada um com a senha dele.";
/// 017 (T009; desenho v2.2, A3, com a ressalva da revisão 04): o que a janela de sair diz antes de a pessoa confirmar.
pub const TEXTO_O_QUE_FICA_DE_QUEM_SAI: &str =
    "O que você deixou preenchendo fica guardado. Na maior parte dos casos, \
     um gerente da loja pode recuperar.";
/// Quanto tempo vale a senha do gerente digitada no "aperto": a consulta de
/// uma tela do gerente renova a cada leitura; a de uma gravação acaba depois
/// de poucos minutos (ou antes, quando a gravação dá certo).
const LIBERACAO: Duration = Duration::from_secs(15 * 60);
const LIBERACAO_CURTA: Duration = Duration::from_secs(3 * 60);

/// O que pode ficar só para o gerente. Na pílula Gerente das Configurações,
/// cada uma tem uma marca de sim/não (de fábrica, todas ligadas). 010 (T020): a tabela mora no
/// `protocolo4::registro_plano` (o item `livres` confere os nomes dela), sem o protocolo 4 depender do serviço.
pub use crate::troca::protocolo4::registro_plano::ACOES_DO_GERENTE;

/// Nunca ficam livres para todos (a pílula Gerente não tem marca para elas).
/// "precos": mudar as regras de formação de preço (D-09).
/// "simultaneidade" (FALHA-05): consultar Configurações › Simultaneidade
/// (Histórico e Caixas da loja), separada da pílula Gerente.
/// "limite_credito", "unidade_fracionada" e "csosn" (R24 / DP-23, decisão do
/// proprietário de 25/11/2026): mudar o limite de crédito do cliente, criar
/// uma unidade fracionada, mudar o CSOSN da peça. Cada mudança fica no
/// registro (auditoria) do cadastro.
/// "desconto_e_comissao" (R4 / D-AUD-4, decisão de 25/11/2026): mudar o
/// desconto máximo ou a comissão da peça.
/// "pendencia_xml" (R6 / D-AUD-5, com a DP-13 na alternativa recomendada):
/// descartar uma pendência de identificação do XML, com motivo.
/// "cheque_devolucao" (R19 / DP-18, decisão de 25/11/2026): desfazer a
/// devolução de um cheque, com registro.
/// "apagar_unidade" (016 T074, decisão D-T074b do proprietário, 09/12/2026):
/// apagar uma unidade de medida, com registro.
/// "apagar_peca" (016 T075, pedido do proprietário de 09/12/2026: "pede a
/// senha do gerente"): apagar uma peça, com registro.
/// "caixa_loja" (016 T076, pedido do proprietário de 09/12/2026: "o computador
/// da gaveta é escolhido com a senha do gerente"): ligar, trocar ou desligar o
/// caixa da loja toda, com registro.
const SEMPRE_DO_GERENTE: &[&str] = &[
    "gerente",
    "comissao_outros",
    "comissao_alterar",
    "financeiro_comissoes",
    "caixa_comissoes",
    "resultados_comissoes",
    "historico_comissoes",
    "precos",
    "simultaneidade",
    "limite_credito",
    "unidade_fracionada",
    "csosn",
    "desconto_e_comissao",
    "pendencia_xml",
    "cheque_devolucao",
    "cheque_conferencia",
    "apagar_unidade",
    "apagar_peca",
    "caixa_loja",
];

/// Nome da ação para as mensagens.
fn nome_da_acao(acao: &str) -> String {
    match acao {
        "gerente" => "a pílula Gerente".into(),
        "comissao_outros" => "consultar a comissão de outra pessoa".into(),
        "comissao_alterar" => "alterar o percentual de comissão".into(),
        "financeiro_comissoes" => "ver outras comissões no Financeiro".into(),
        "caixa_comissoes" => "ver outras comissões no Caixa".into(),
        "resultados_comissoes" => "ver outras comissões nos resultados".into(),
        "historico_comissoes" => "ver outras comissões no histórico".into(),
        "simultaneidade" => "a Simultaneidade (histórico e caixas da loja)".into(),
        "precos" => "mudar o preço de venda ou a regra de preço (% de lucro)".into(),
        "limite_credito" => "mudar o limite de crédito do cliente".into(),
        "unidade_fracionada" => "criar uma unidade fracionada".into(),
        "csosn" => "mudar o CSOSN da peça".into(),
        "desconto_e_comissao" => "mudar o desconto máximo ou a comissão da peça".into(),
        "pendencia_xml" => "descartar uma pendência de identificação do XML".into(),
        "cheque_devolucao" => "desfazer a devolução de um cheque".into(),
        "cheque_conferencia" => "confirmar o uso correto do cheque e estornar os demais".into(),
        "apagar_unidade" => "apagar uma unidade de medida".into(),
        "apagar_peca" => "apagar uma peça".into(),
        "caixa_loja" => "ligar ou mudar o caixa da loja toda".into(),
        _ => ACOES_DO_GERENTE
            .iter()
            .find(|(id, _)| *id == acao)
            .map(|(_, n)| n.to_lowercase())
            .unwrap_or_else(|| "isso".into()),
    }
}

/// A ação pedida para consultar existe? (A senha do gerente só vale para
/// uma ação certa; "precos" não tem consulta.)
/// O nome da tela do gerente na auditoria da liberação.
/// C04-a: a senha do gerente digitada errada fica no histórico: quem pediu,
/// em que caixa e para quê. A senha digitada nunca é gravada; a espera depois
/// de muitos erros (D-09) continua a mesma.
fn senha_errada_na_auditoria(
    conn: &rusqlite::Connection,
    disp: &str,
    usuario_id: &str,
    nome: &str,
    para: &str,
) -> Resultado<()> {
    let caixa = config::nome_caixa(conn)?;
    auditoria::registrar(
        conn,
        disp,
        Some(usuario_id),
        "gerente.senha_errada",
        "usuario",
        usuario_id,
        &[format!("{nome} digitou a senha do gerente errada"), format!("Para: {para}"), format!("Caixa: {caixa}")],
    )
}

fn nome_da_tela(tela: &str) -> &'static str {
    match tela {
        "importar_cadastros" => "Trazer cadastros",
        _ => "tela do gerente",
    }
}

fn acao_de_consulta(acao: &str) -> Resultado<&'static str> {
    ACOES_DO_GERENTE
        .iter()
        .map(|(id, _)| *id)
        .chain([
            "gerente",
            "simultaneidade",
            "comissao_outros",
            "financeiro_comissoes",
            "caixa_comissoes",
            "resultados_comissoes",
            "historico_comissoes",
        ])
        .find(|a| *a == acao.trim())
        .ok_or_else(|| Erro::validacao("Diga para que é a senha do gerente."))
}

/// Comandos que não são do gerente, mas pedem a senha dele quando mexem em
/// algo que é: produto_salvar e compra_lancar, quando mudam o preço de venda
/// de uma peça cadastrada (D-09; 0915-N na compra); produto_salvar também no
/// desconto máximo, na comissão (R4) e no CSOSN (R24); pessoa_salvar, no
/// limite de crédito; unidade_salvar, na unidade fracionada;
/// fiscal_automatico, que troca o CSOSN das peças pelo automático (R24); e
/// xml_pendencia_resolver, ao descartar a pendência (R6); xml_lote_aplicar,
/// quando o lote descarta (016 D23: o gerente uma vez por lote); e
/// xml_lote_desfazer, quando o lote desfeito tinha descarte (016 D5).
/// receber_baixar exige gerente para quitar sem entrada ou ultrapassar o desconto permitido.
pub(crate) const AS_VEZES_DO_GERENTE: &[&str] = &[
    "conflito_resolver",
    "conflitos_manter_todos",
    "produto_juntar",
    "produto_juncao_escolher",
    "produto_juncao_reativar",
    "produto_variacao_criar",
    "venda_concluir",
    "orcamento_salvar",
    "os_salvar",
    "devolucao_gravar",
    "receber_baixar",
    "produto_salvar",
    "compra_lancar",
    "pessoa_salvar",
    "unidade_salvar",
    "fiscal_automatico",
    "xml_pendencia_resolver",
    "xml_lote_aplicar",
    "xml_lote_desfazer",
];

/// O comando pode pedir a senha do gerente? (os do gerente e os que só às
/// vezes pedem, veja `AS_VEZES_DO_GERENTE`.)
fn comando_do_gerente(comando: &str) -> bool {
    acao_do_comando(comando).is_some() || AS_VEZES_DO_GERENTE.contains(&comando)
}

/// O que a senha do gerente digitada para uma gravação liberou, para o
/// registro da liberação.
fn nome_da_liberacao(comando: &str) -> String {
    match comando {
        "conflito_resolver" | "conflitos_manter_todos" => "confirmar a escolha em Duplicatas".into(),
        "produto_juntar" => "juntar peças repetidas".into(),
        "produto_juncao_escolher" | "produto_juncao_reativar" => "escolher a peça que fica na junção".into(),
        "receber_baixar" => "autorizar o desconto no recebimento".into(),
        "compra_lancar" => "confirmar os preços ou a diferença no total das parcelas da compra".into(),
        "devolucao_gravar" => "devolver o próprio cheque ao cliente".into(),
        "venda_concluir" => "autorizar venda com desconto ou acima do limite de crédito".into(),
        "orcamento_salvar" => "autorizar o desconto no orçamento".into(),
        "os_salvar" => "autorizar o desconto na ordem de serviço".into(),
        "produto_salvar" => {
            "gravar a peça com o que é do gerente (preço, regra de preço, desconto máximo, comissão ou CSOSN)".into()
        }
        "produto_variacao_criar" => "confirmar a comissão do novo tamanho ou cor".into(),
        "pessoa_salvar" => nome_da_acao("limite_credito"),
        "unidade_salvar" => nome_da_acao("unidade_fracionada"),
        "fiscal_automatico" => "passar o CSOSN das peças para automático".into(),
        "xml_pendencia_resolver" => nome_da_acao("pendencia_xml"),
        "xml_lote_aplicar" => "descartar pendências de identificação do XML num lote".into(),
        "xml_lote_desfazer" => "desfazer um lote de pendências do XML que descartou itens".into(),
        "cheque_desfazer" => "desfazer o depósito, o repasse ou a devolução de um cheque".into(),
        _ => nome_da_acao(acao_do_comando(comando).unwrap_or("precos")),
    }
}

/// Resumo (SHA-256) de um comando com os seus dados, com as chaves em ordem:
/// a senha do gerente para uma gravação fica presa a ele. Só o resumo fica
/// na memória (os dados podem ter senhas, como a de um usuário novo).
fn resumo_da_chamada(comando: &str, dados: &Value) -> [u8; 32] {
    fn escrever(v: &Value, saida: &mut String) {
        match v {
            Value::Object(m) => {
                let mut chaves: Vec<&String> = m.keys().collect();
                chaves.sort();
                saida.push('{');
                for (i, k) in chaves.into_iter().enumerate() {
                    if i > 0 {
                        saida.push(',');
                    }
                    saida.push_str(&Value::String(k.clone()).to_string());
                    saida.push(':');
                    escrever(&m[k], saida);
                }
                saida.push('}');
            }
            Value::Array(a) => {
                saida.push('[');
                for (i, x) in a.iter().enumerate() {
                    if i > 0 {
                        saida.push(',');
                    }
                    escrever(x, saida);
                }
                saida.push(']');
            }
            outro => saida.push_str(&outro.to_string()),
        }
    }
    use sha2::Digest;
    let mut texto = String::new();
    escrever(dados, &mut texto);
    let mut h = sha2::Sha256::new();
    h.update(comando.as_bytes());
    h.update([0u8]);
    h.update(texto.as_bytes());
    h.finalize().into()
}

/// Qual ação do gerente cada comando precisa (a classe dele diz).
fn acao_do_comando(comando: &str) -> Option<&'static str> {
    classe(comando).and_then(Classe::acao)
}

/// Comandos que criam ou mudam registros e aceitam a chave da operação
/// (`chaveOperacao`): a tela gera uma chave para cada operação (uma venda,
/// um recebimento) e manda junto. A mesma chave chegando de novo (duplo
/// clique, Enter apertado duas vezes, a tela mandando de novo) é recusada em
/// vez de gravar duas vezes.
/// A3: comandos que gravam fora de `NAO_REPETIR` (configurações, códigos,
/// conflitos, avisos, menu, troca de dados...). No modo seguro, recusados.
const GRAVAM_TAMBEM: &[&str] = &[
    "olho_privacidade",
    "usuario_conferir_juncao",
    "aparencia_salvar",
    "aviso_esconder",
    "aviso_minimizar",
    "aviso_relogio_observado",
    "aviso_resolver",
    "backup_conectar_drive",
    "backup_desligar_drive",
    "backup_salvar",
    // 017 (T007): o "Anotei" do código de recuperação (repetir não muda nada).
    "codigo_de_recuperacao_anotado",
    "codigos_assumir",
    "codigos_confirmar_computador",
    "codigos_dar_novo",
    "codigos_definir_pendentes",
    "codigos_pessoa_dar_novo",
    "codigos_registrar_caixa_novo",
    "compra_atualizar",
    "compra_conferir_autorizacao",
    "compra_descartar",
    "compras_espera_guardar",
    "compras_espera_tirar",
    "computador_salvar",
    "impressao_salvar",
    "config_salvar",
    "configurar_inicio",
    "conflito_resolver",
    "conflito_compensar",
    "produto_juntar",
    "produto_juntar_completar",
    "produto_juncao_escolher",
    "produto_juncao_reativar",
    "conflitos_manter_todos",
    "conta_loja_conferir",
    "dre_classificacao_salvar",
    "dre_meta_salvar",
    "encomenda_whatsapp",
    // 017 (T007): entrar com o código troca a senha e o código (repetido, o código já é outro e não confere).
    "entrar_com_codigo",
    "estoque_dias",
    "etiquetas_guardar_opcoes",
    "fiscal_ambiente_trocar",
    "fiscal_descoberta_usar",
    "fiscal_serie_transferir",
    "fiscal_automatico",
    "fiscal_desligar",
    "fiscal_ligar",
    "fiscal_regra_encerrar",
    "fiscal_regra_excluir",
    "fiscal_regra_salvar",
    "gerente_salvar",
    "nota_descartar",
    "menu_fixar",
    "menu_usar",
    "pagar_alterar",
    "p4_aprovar_este_caixa",
    "p4_aprovar_este_computador",
    "p4_cancelar_convite",
    "p4_gerar_convite",
    "p4_gerar_identidade_nova",
    "p4_juntar_com_convite",
    "p4_retirar_aprovados_por",
    "pendencias_reaplicar",
    "referencia_aceitar",
    "senha_trocar",
    "sync_desistir_juntar",
    "sync_salvar",
    "sync_tentar_novamente",
    "trabalho_concluir",
    "trabalho_descartar",
    "trabalho_gerente_abrir",
    "trabalho_gerente_concluir",
    "trabalho_gerente_descartar",
    "trabalho_guardar",
    "trabalho_motivo_guardar",
    // 016 T081: o aviso da queda já foi mostrado (não volta).
    "trabalho_queda_vista",
    // 016 T074: apagar uma unidade de medida (as peças passam para a que fica no lugar).
    "unidade_apagar",
    // 016 T075: apagar uma peça (repetir só diz que ela já foi apagada).
    "produto_apagar",
    // 016 T076: ligar, trocar ou desligar o caixa da loja toda (repetir só diz que nada mudou).
    "caixa_loja_salvar",
    // 016 T079: o corretor aprende, esquece e guarda as escolhas da pessoa (repetir não conta duas vezes: o
    // documento conta uma vez, o esquecer só cancela o que ainda vale e a escolha igual não grava).
    "corretor_aprender",
    "corretor_esquecer",
    "corretor_salvar",
    // 025: o que o Laya aprende e os disjuntores dele (repetir conta a escolha outra vez, sem outro efeito).
    "laya_aprender",
    "laya_salvar",
    // Mudar os preços conferidos na prévia (repetir é recusado: a prévia mudou).
    "precos_aplicar",
];

/// A3: no modo seguro só passam consultas, entrar/sair, a senha do gerente,
/// restaurar um backup e a cópia para o suporte.
fn bloqueado_no_modo_seguro(comando: &str) -> bool {
    match comando {
        "backup_restaurar" | "backup_agora" => false,
        c => NAO_REPETIR.contains(&c) || GRAVAM_TAMBEM.contains(&c),
    }
}

/// F-14 (revisão): a chave de operação já foi usada (outro pedido, ou um pedido com senha). A primeira operação
/// com essa chave FOI gravada: o texto manda conferir, não refazer.
/// A tela já desenhou o resultado das gravações anteriores (N-01 da re-revisão, parte 2): fora do contrato dos
/// comandos, tratado no começo de `chamar`.
pub const ENTREGA_CONFIRMAR: &str = "entrega_confirmar";

pub const TEXTO_CHAVE_REUSADA: &str =
    "Uma operação desta tela já foi gravada antes com esta identificação. Nada foi gravado agora. Confira o que foi \
     gravado antes de refazer (feche e abra a tela para uma operação nova).";

/// A3: o motivo, igual em toda gravação recusada.
pub const TEXTO_MODO_SEGURO: &str = "O Rustinho encontrou um problema nos dados deste caixa e entrou em modo seguro. \
     Só é possível consultar. As gravações e a troca de dados estão paradas. Pare de usar este caixa. \
     Restaure um backup de antes do problema em Configurações › Simultaneidade › Backup ou chame o suporte.";

fn erro_modo_seguro() -> Erro {
    Erro::campo("modoSeguro", TEXTO_MODO_SEGURO)
}

pub const NAO_REPETIR: &[&str] = &[
    "venda_concluir",
    "venda_cancelar",
    "orcamento_salvar",
    "os_salvar",
    "os_rascunho_salvar",
    "os_rascunho_excluir",
    "os_situacao",
    "os_cancelar",
    "devolucao_gravar",
    "devolucao_desfazer",
    "caixa_abrir",
    "caixa_fechar",
    "caixa_movimentar",
    "receber_lancar",
    "receber_baixar",
    "recebimento_estornar",
    "encomenda_criar",
    "encomenda_pedir",
    "encomenda_chegou",
    "encomenda_entregar",
    "encomenda_cancelar",
    "compra_importar",
    "compra_lancar",
    "compra_estornar",
    "pessoa_salvar",
    "produto_salvar",
    "produto_variacao_criar",
    "unidade_salvar",
    "estoque_ajustar",
    "pagar_lancar",
    "pagar_pagar",
    "pagar_cancelar",
    "pagamento_estornar",
    // R15: a compensação pronta estorna um recebimento ou um pagamento (dinheiro: a mesma chave não repete).
    "conflito_compensar",
    // R13: juntar passa o estoque (a mesma chave não repete).
    "produto_juntar",
    "produto_juntar_completar",
    "movimento_lancar",
    "movimento_estornar",
    "transferir",
    "conta_loja_salvar",
    "conta_cancelar",
    "categoria_salvar",
    "cheque_depositar",
    "cheque_repassar",
    "cheque_devolver",
    "cheque_desfazer",
    "config_comissao_salvar",
    "comissao_fechar",
    "comissao_reabrir",
    "usuario_salvar",
    "usuario_retirar_gerencia",
    "usuario_confirmar_gerencia",
    "usuario_juntar",
    // 017 (T009): sair e deixar permissões são itens assinados do registro da loja (a mesma chave não repete).
    "conta_deixar_de_ser_gerente",
    "conta_sair_da_loja",
    // 017 (T007): cada código novo gasta uma mudança da conta e tira o anterior.
    "codigo_de_recuperacao_gerar",
    "vagas_passar",
    "vagas_aceitar",
    // 017 (T008): cada conta de gerente nova é um item assinado do registro da loja.
    "gerente_criar_substituta",
    "backup_restaurar",
    "importar_cadastros",
    // Dono, 29/12/2026: o estado ou o CNPJ da loja, pedido no vão dos avisos, sem sair da tela.
    "loja_documentos_salvar",
    "caixa_retirar",
    "pendencia_arquivar",
    "xml_pendencia_resolver",
    "xml_lote_aplicar",
    "xml_lote_desfazer",
];

/// R0 (QT-1): comandos de `NAO_REPETIR` cuja operação NÃO é marcada no banco. `backup_restaurar` troca o
/// banco inteiro (um backup de antes do R0 nem tem a `operacao_feita`): a repetição dele continua recusada
/// pela lista na memória, como antes. Comando novo aqui só com justificativa (o teste gerado confere).
pub const EXCECOES_R0: &[&str] = &["backup_restaurar"];

/// Quantas chaves de operação já feitas ficam guardadas (as mais antigas saem).
const CHAVES_GUARDADAS: usize = 2000;

/// Os comandos que o próprio serviço atende (no `match` de `executar_livre` e
/// no de `executar_comando`), com a classe de permissão de cada um (veja
/// `despacho::Classe`). Um comando sem classe não roda: o serviço o trata
/// como desconhecido. Um comando novo também entra na lista congelada de
/// `tests/contratos_comandos.rs`.
const DO_SERVICO: &[(&str, Classe)] = &[
    // Sem ninguém conectado (o `match` de `executar_livre`).
    ("estado", Classe::LeituraSemSessao),
    ("configurar_inicio", Classe::SemSessao),
    // E7-7 (PEND-30 (a), decisão do proprietário de 26/11/2026): com o banco sem usuários e cópias na pasta de backup
    // deste computador, a primeira tela oferece restaurar (só essas cópias, só sem usuários, com a senha de um gerente
    // da cópia).
    ("inicio_copias", Classe::LeituraSemSessao),
    ("inicio_restaurar", Classe::SemSessao),
    ("usuarios_entrada", Classe::LeituraSemSessao),
    ("entrar", Classe::SemSessao),
    // 017 (T007): quem esqueceu a senha entra com o nome e o código de recuperação, e cria outra.
    ("entrar_com_codigo", Classe::SemSessao),
    ("sync_desistir_juntar", Classe::SemSessao),
    ("sync_ler", Classe::LeituraSemSessao),
    // T012 (protocolo 4, DT-P4-31/33): o código deste caixa e a entrada do caixa
    // novo pelo convite (abrem a identidade: as telas chamam pelo caminho demorado).
    ("p4_identidade", Classe::LeituraSemSessao),
    ("p4_juntar_com_convite", Classe::SemSessao),
    ("aparencia_salvar", Classe::SemSessao),
    // 024 T002: a lembrança da tela. As telas de antes de entrar também têm a delas, por isso valem sem sessão; de quem é
    // a linha, quem diz é a sessão. No modo seguro, guardar não grava e não dá erro (fora de `GRAVAM_TAMBEM`).
    ("lembranca_guardar", Classe::SemSessao),
    ("lembranca_ler", Classe::LeituraSemSessao),
    ("codigo_ler_foto", Classe::LeituraSemSessao),
    // F03 (dev.3.3, 2.3): o lugar do quadro da câmera é do núcleo.
    ("codigo_caminho_foto", Classe::LeituraSemSessao),
    ("backup_automatico", Classe::SemSessao),
    // E7-2 (A4 e M5 da R1 da 008): o cofre contínuo, no temporizador próprio (a cada minuto).
    ("backup_cofre", Classe::SemSessao),
    ("backup_ao_fechar", Classe::SemSessao),
    ("sair", Classe::SemSessao),
    ("trabalho_fechamento_avaliar", Classe::LeituraSemSessao),
    ("numero_formatar", Classe::LeituraSemSessao),
    // ARQ-09/H13 (dev.3.3, 2.2): somas e o exemplo de atraso pelo núcleo,
    // para a tela não ler número do jeito dela.
    ("numero_somar", Classe::LeituraSemSessao),
    ("crediario_exemplo", Classe::LeituraSemSessao),
    ("preco_calcular", Classe::LeituraSemSessao),
    // Permissões, senha do gerente e usuários (pílula Gerente).
    ("permissao", Classe::Leitura),
    ("gerente_liberar", Classe::Caixa),
    ("olho_privacidade", Classe::Caixa),
    ("gerente_encerrar", Classe::Caixa),
    ("gerente_ler", Classe::ConsultaDoGerente("gerente")),
    ("gerente_salvar", Classe::Gerente("gerente")),
    ("usuario_salvar", Classe::Gerente("usuarios")),
    ("usuario_retirada_estado", Classe::ConsultaDoGerente("usuarios")),
    ("usuario_retirar_gerencia", Classe::Gerente("usuarios")),
    ("usuario_confirmar_gerencia", Classe::Gerente("usuarios")),
    ("usuario_conferir_juncao", Classe::Gerente("usuarios")),
    ("usuario_juntar", Classe::Gerente("usuarios")),
    ("senha_trocar", Classe::Caixa),
    // D7: a senha do gerente é pedida e conferida no próprio comando.
    ("compra_conferir_autorizacao", Classe::Caixa),
    // Configurações e impressão (juntam vários domínios).
    ("ufs_listar", Classe::Leitura),
    ("computador_salvar", Classe::Gerente("configuracoes")),
    // Impressão, Aparência, Corretor, Laya e Sobre não pedem o gerente (dono, 29/12/2026).
    ("ajustes_livres_ler", Classe::Leitura),
    ("impressao_salvar", Classe::Caixa),
    ("config_ler", Classe::ConsultaDoGerente("configuracoes")),
    ("config_salvar", Classe::Gerente("configuracoes")),
    ("impressao", Classe::Leitura),
    // Troca de dados (vão para o domínio na etapa 5). FALHA-05: o que a Simultaneidade só lê tem consulta própria (a
    // senha dela não abre a pílula Gerente); gravar continua sendo "gerente". Pendências da troca de dados e
    // retirada de caixa: 0.9.15.
    ("sync_salvar", Classe::Gerente("configuracoes")),
    ("sync_tentar_novamente", Classe::Caixa),
    ("conflitos_listar", Classe::Leitura),
    ("conflito_resolver", Classe::Caixa),
    ("conflito_compensar", Classe::Gerente("gerente")),
    // Duplicatas no assistente de XML. A senha depende do registro e da ação.
    ("produto_juntar_previa", Classe::Leitura),
    // Juntar soma o estoque das duas e não se desfaz: pede o gerente. Completar só leva o que ele já autorizou.
    ("produto_juntar", Classe::Gerente("gerente")),
    ("produto_juntar_completar", Classe::Caixa),
    ("produto_juncao_escolher", Classe::Gerente("gerente")),
    ("produto_juncao_reativar", Classe::Gerente("gerente")),
    ("referencia_aceitar", Classe::Gerente("gerente")),
    ("conflitos_manter_todos", Classe::Caixa),
    ("caixas_conhecidos", Classe::Leitura),
    ("codigo_de_recuperacao_ver", Classe::Leitura),
    // 017 (T007): a senha é a do próprio gerente, conferida no comando (por isso `Caixa`).
    ("codigo_de_recuperacao_gerar", Classe::Caixa),
    ("codigo_de_recuperacao_anotado", Classe::Caixa),
    ("codigo_de_recuperacao_previa", Classe::Leitura),
    ("p4_mudancas_restantes", Classe::Leitura),
    // 017 (T009): a saída de um gerente e as permissões de criar gerentes. A senha é a do próprio gerente, conferida no
    // comando (por isso `Caixa`, como a troca da própria senha).
    ("conta_saida_previa", Classe::Leitura),
    ("conta_deixar_de_ser_gerente", Classe::Caixa),
    ("conta_sair_da_loja", Classe::Caixa),
    ("vagas_ofertas", Classe::Leitura),
    ("vagas_passar", Classe::Caixa),
    ("vagas_aceitar", Classe::Caixa),
    // 017 (T008): a conta nova no lugar da que se perdeu, com a senha do próprio gerente que a cria.
    ("gerente_criar_substituta", Classe::Caixa),
    ("caixa_retirar", Classe::Gerente("gerente")),
    // T012 (protocolo 4): aprovar caixa novo por convite (DT-P4-32), o caixa que já
    // é da loja recebe a aprovação (DT-P4-33) e a convivência com os caixas antigos
    // (DT-P4-34). Sempre com a senha do gerente (a classe confere).
    ("p4_gerar_convite", Classe::Gerente("gerente")),
    ("p4_cancelar_convite", Classe::Gerente("gerente")),
    ("p4_convites", Classe::ConsultaDoGerente("gerente")),
    ("p4_gerentes_que_aprovaram", Classe::ConsultaDoGerente("gerente")),
    ("p4_aprovar_este_caixa", Classe::Gerente("configuracoes")),
    ("p4_aprovar_este_computador", Classe::Gerente("configuracoes")),
    ("p4_retirar_aprovados_por", Classe::Gerente("gerente")),
    ("p4_gerar_identidade_nova", Classe::Gerente("configuracoes")),
    ("pendencias_listar", Classe::ConsultaDoGerente("simultaneidade")),
    ("troca_historico", Classe::ConsultaDoGerente("simultaneidade")),
    ("auditoria_listar", Classe::ConsultaDoGerente("simultaneidade")),
    ("pendencia_arquivar", Classe::Gerente("gerente")),
    ("pendencias_reaplicar", Classe::Gerente("gerente")),
    // Códigos das peças, Assistente de XML › Duplicatas (faixas: etapa 5).
    ("codigos_situacao", Classe::Leitura),
    ("codigos_assumir", Classe::Gerente("gerente")),
    ("codigos_definir_pendentes", Classe::Caixa),
    ("codigos_confirmar_computador", Classe::Gerente("gerente")),
    ("codigos_registrar_caixa_novo", Classe::Gerente("gerente")),
    ("codigos_pessoa_dar_novo", Classe::Caixa),
    ("codigos_dar_novo", Classe::Caixa),
    // Backup (etapa 6).
    ("backup_ler", Classe::ConsultaDoGerente("backup")),
    ("backup_salvar", Classe::Gerente("backup")),
    ("backup_agora", Classe::Gerente("backup")),
    ("backup_conectar_drive", Classe::Gerente("backup")),
    ("backup_desligar_drive", Classe::Gerente("backup")),
    ("backup_nuvem_lista", Classe::ConsultaDoGerente("backup")),
    ("backup_conferir", Classe::ConsultaComTentativas("backup")),
    ("backup_restaurar", Classe::Gerente("backup")),
];

/// As tabelas de comandos dos domínios (cada domínio declara a sua no
/// próprio módulo; veja `despacho`).
const TABELAS: &[&[Comando]] = &[
    avisos::COMANDOS,
    busca::COMANDOS,
    crate::servico::busca_universal::COMANDOS,
    caixa::COMANDOS,
    cheques::COMANDOS,
    comissoes::COMANDOS,
    compras::COMANDOS,
    crate::corretor::COMANDOS,
    devolucoes::COMANDOS,
    dre::COMANDOS,
    encomendas::COMANDOS,
    etiquetas::COMANDOS,
    financeiro::COMANDOS,
    fiscal::COMANDOS,
    fiscal_descoberta::COMANDOS,
    fiscal_porta::COMANDOS,
    nota_fiscal::COMANDOS,
    importar::COMANDOS,
    crate::laya::COMANDOS,
    crate::compras::lote::COMANDOS,
    menu::COMANDOS,
    oficina::COMANDOS,
    pagar::COMANDOS,
    painel::COMANDOS,
    pessoas::COMANDOS,
    precos::COMANDOS,
    produtos::COMANDOS,
    receber::COMANDOS,
    crate::recuperacao::COMANDOS,
    reposicao::COMANDOS,
    requisitos::COMANDOS,
    unidades::COMANDOS,
    crate::servico::usuarios_telas::COMANDOS,
    vendas::COMANDOS,
];

/// O comando de um domínio, se é de algum.
fn do_dominio(comando: &str) -> Option<&'static Comando> {
    TABELAS.iter().flat_map(|t| t.iter()).find(|c| c.nome == comando)
}

/// Parecer 116, M-2 (T023): os comandos do gerente que conferem a senha do próprio pedido (`dados.senha`) pela conta
/// de um gerente, no tratador. Numa loja da Beta, com a sessão de um operador, essa senha é a autenticação. Lista curta
/// e explícita: um comando novo só entra aqui se o tratador abre a ação de gerente antes de gravar qualquer coisa.
const SENHA_NO_PEDIDO: &[&str] = &[
    "p4_gerar_convite",
    "p4_aprovar_este_computador",
    "caixa_retirar",
    "p4_retirar_aprovados_por",
    "gerente_salvar",
    "usuario_retirar_gerencia",
    "usuario_confirmar_gerencia",
    "usuario_conferir_juncao",
    "usuario_juntar",
];

/// Parecer 116, M-2 (T023): um desses comandos, com a sessão de um operador, chegou sem a senha.
pub const TEXTO_DIGITE_A_SENHA_DO_GERENTE: &str = "Digite a senha de um gerente para continuar.";

/// Parecer 116, M-2 (T023; pedido PN-1 das telas): o gerente escolhido pelo nome na lista (acima de 8 gerentes
/// ativos), ou, sem escolha, o da tela (ele mesmo, se é gerente; senão, um dos gerentes).
fn quem_do_pedido<'a>(escolhido: Option<&'a str>, sessao: &'a Sessao) -> crate::troca::protocolo4::acao::Quem<'a> {
    use crate::troca::protocolo4::acao::Quem;
    match escolhido.filter(|g| !g.is_empty()) {
        Some(g) => Quem::Gerente(g),
        None => Quem::DaTela(&sessao.usuario_id),
    }
}

/// O id do gerente escolhido no pedido (`dados.gerente`), se veio.
fn gerente_escolhido(dados: &Value) -> Option<String> {
    dados.get("gerente").and_then(Value::as_str).filter(|g| !g.is_empty()).map(str::to_string)
}

/// A classe de permissão de um comando.
pub fn classe(comando: &str) -> Option<Classe> {
    DO_SERVICO
        .iter()
        .find(|(nome, _)| *nome == comando)
        .map(|(_, c)| *c)
        .or_else(|| do_dominio(comando).map(|c| c.classe))
}

/// Todos os comandos que o núcleo atende (os do serviço e os dos domínios).
pub fn comandos() -> Vec<&'static str> {
    DO_SERVICO.iter().map(|(nome, _)| *nome).chain(TABELAS.iter().flat_map(|t| t.iter().map(|c| c.nome))).collect()
}

/// Comandos que só leem (não gravam nada no banco). Depois de um erro
/// interno grave, só estes continuam (veja `Servico::chamar`).
pub fn so_leitura(comando: &str) -> bool {
    classe(comando).is_some_and(Classe::leitura)
}

/// 7.6 (H09, ARQ-08): as consultas que a tela pode pedir fora da linha da
/// janela (`Servico::consultar`). Lista fechada: só comando de classe
/// `Leitura` (qualquer usuário conectado; só lê) de um domínio. Nunca um do
/// gerente (`ConsultaDoGerente`, `Gerente`), nunca um que funcione sem sessão,
/// nunca uma gravação: o teste `t2_lista_fechada_so_de_leituras` confere, e
/// o `consultar` recusa na hora o que não estiver aqui. Comando novo aqui
/// precisa entrar também no teste de equivalência
/// (`testes_consulta.rs`, `t1_mesma_resposta_que_o_chamar`).
pub const CONSULTAS_FORA_DA_JANELA: &[&str] = &[
    "produtos_buscar",
    "busca_universal",
    "avisos_do_dia",
    // 016 T079: as sugestões do corretor a cada tecla (só lê; a carga dos dicionários fica no módulo dele).
    "corretor_sugerir",
    // 025: as contas do Laya, na tarefa dele (`DO_LAYA`).
    "laya_buscar",
    "laya_sugerir",
];

/// 025: as consultas com contas demoradas. Rodam numa tarefa só delas, para a busca comum não esperar.
const DO_LAYA: &[&str] = &["laya_buscar", "laya_sugerir"];

/// 7.6: comandos que trocam o banco por baixo (restaurar um backup) ou o mudam
/// de dono (entrar numa loja ou desistir dela). Antes deles, a tarefa de
/// leitura para e fecha a conexão; depois, abre uma nova
/// (`consulta::Leitor::pausar`).
pub const TROCAM_O_BANCO: &[&str] =
    &["backup_restaurar", "inicio_restaurar", "sync_desistir_juntar", "p4_juntar_com_convite"];

/// Comandos que funcionam sem ninguém conectado.
pub fn sem_sessao(comando: &str) -> bool {
    classe(comando).is_some_and(Classe::sem_sessao)
}

/// Resposta a uma gravação depois de um erro interno grave (pânico). 010 (T024b, V4): da família da frase segura, sem
/// "erro interno"; manda reabrir (tentar de novo não adianta até lá).
const TEXTO_COMPROMETIDO: &str = "Não deu certo agora. Reabra o Rustinho para continuar; o que você fizer até lá não \
     é gravado. Se o problema voltar, avise o suporte.";

/// RVI-01: nos testes, toda consulta (classe que só lê) roda com o banco só
/// para leitura, para a suíte acusar um comando de leitura que grave. No
/// programa, isso vale depois de um pânico (veja `Servico::chamar`).
const LEITURA_ESTRITA: bool = cfg!(any(test, feature = "ancoras-de-teste"));

/// O que podemos fazer depois de um erro interno grave: ler, sair e fazer o
/// backup ao fechar.
fn pode_depois_de_erro(comando: &str) -> bool {
    so_leitura(comando) || matches!(comando, "sair" | "backup_ao_fechar" | "gerente_encerrar")
}

/// Classificação de um comando (para os testes de permissão): a ação do
/// gerente, "leitura" ou "caixa".
pub fn classe_do_comando(comando: &str) -> Option<&'static str> {
    classe(comando).map(Classe::nome)
}

/// Quem está usando o Rustinho agora.
#[derive(Debug, Clone)]
struct Sessao {
    usuario_id: String,
    nome: String,
    gerente: bool,
    /// 010 (T017; desenho A §7.2): a conta de gerente que entrou (o login pelo cadeado). `None` para o operador e numa
    /// loja sem a linha-raiz.
    conta: Option<crate::troca::protocolo4::formato::Resumo>,
}

fn versao_da_juncao(conn: &rusqlite::Connection, de: &str, para: &str) -> Resultado<String> {
    sync::versao_da_previa(&(crate::produtos::ficha(conn, de)?, crate::produtos::ficha(conn, para)?))
}

fn conferir_taxas_da_juncao(
    tx: &rusqlite::Connection,
    de: &str,
    para: &str,
    autor: Option<&AutorDaLiberacao>,
) -> Resultado<()> {
    let diverge: bool = tx.query_row(
        "SELECT (SELECT comissao FROM produto WHERE id=?1) IS NOT (SELECT comissao FROM produto WHERE id=?2)",
        rusqlite::params![de, para],
        |l| l.get(0),
    )?;
    if diverge && !autor.is_some_and(|a| a.vigente(tx).unwrap_or(false)) {
        return Err(Erro::campo(
            "gerente",
            "As peças têm comissões diferentes. Peça a senha do gerente para manter a taxa da peça escolhida.",
        ));
    }
    Ok(())
}

// A prévia e as duas formas de gravar conferem os dados completos, antes de ocultar
// os campos restritos. Uma senha já validada para o pedido dispensa esta consulta.
fn conferir_permissao_do_aviso(
    tx: &rusqlite::Connection,
    id: i64,
    tabela: &str,
    tipo: &str,
    gerente: bool,
    desfazer: &str,
) -> Resultado<()> {
    use sync::RegraDoAviso;
    let exigir = |acao: &str| {
        if gerente || (!SEMPRE_DO_GERENTE.contains(&acao) && acoes_livres(tx)?.iter().any(|a| a == acao)) {
            Ok(())
        } else {
            Err(erro_so_do_gerente(acao))
        }
    };
    match sync::regra_do_aviso(tabela, tipo) {
        RegraDoAviso::Resumo => return Ok(()),
        RegraDoAviso::Acao(acao) => return exigir(acao),
        RegraDoAviso::Pagamento | RegraDoAviso::Desconhecido => {
            return if gerente {
                Ok(())
            } else {
                Err(Erro::campo("gerente", "Peça a senha de um gerente para encerrar este aviso."))
            }
        }
        RegraDoAviso::Cadastro => {}
    }
    match tabela {
        "produto" | "pessoa" | "unidade" | "tabela_preco" => {
            let campos: &[(&str, &str)] = match tabela {
                "produto" => &[
                    ("comissao", "comissao_alterar"),
                    ("custo", "resultados"),
                    ("desconto_maximo", "desconto_e_comissao"),
                    ("csosn", "csosn"),
                    ("preco_aberto", "precos"),
                    ("oferta_preco", "precos"),
                    ("oferta_ate", "precos"),
                ],
                "pessoa" => &[("limite_credito", "limite_credito")],
                "tabela_preco" => {
                    exigir("configuracoes")?;
                    &[("lucro_padrao", "precos"), ("lucro_servico", "precos")]
                }
                _ => &[("fracionada", "unidade_fracionada")],
            };
            let pk = match tabela {
                "unidade" => "sigla",
                "tabela_preco" => "numero",
                _ => "id",
            };
            for (campo, acao) in campos {
                if gerente && *acao != "comissao_alterar" {
                    continue;
                }
                // Ao prever "Desfazer", a proposta é o valor de antes da decisão.
                // Ao gravar, conferir_escolha já criou o registro inverso.
                let muda: bool = tx.prepare_cached(&format!(
                    "SELECT json_extract(CASE WHEN ?2='' THEN dados_perdeu ELSE
                         (SELECT json_extract(decisoes,'$.antes') FROM sync_resolucao WHERE id=?2) END,'$.{campo}') IS NOT
                         (SELECT {campo} FROM {tabela} WHERE {pk}=json_extract(chave,'$[0]'))
                     FROM sync_conflito WHERE id=?1"
                ))?.query_row(rusqlite::params![id,desfazer], |l| l.get(0))?;
                if muda {
                    if *acao == "comissao_alterar" {
                        return Err(erro_confirme_com_a_senha(acao));
                    }
                    exigir(acao)?;
                }
            }
            Ok(())
        }
        "produto_preco" => exigir("precos"),
        "categoria" | "conta_loja" => exigir("financeiro"),
        "regra_st" => exigir("configuracoes"),
        "config" => {
            let chave: String =
                tx.query_row("SELECT json_extract(chave,'$[0]') FROM sync_conflito WHERE id=?1", [id], |l| l.get(0))?;
            match chave.as_str() {
                "loja_nome"
                | "loja_uf"
                | "loja_cnpj"
                | "loja_endereco"
                | "loja_telefone"
                | "crediario_multa"
                | "crediario_juros"
                | "crediario_carencia"
                | "orcamento_validade"
                | "rodape_venda"
                | "rodape_orcamento"
                | "rodape_os"
                | "imprimir_local"
                | "estoque_dias_compra"
                | "estoque_dias_parado" => exigir("configuracoes"),
                "desconto_peca" | "desconto_servico" => {
                    exigir("configuracoes")?;
                    exigir("desconto_e_comissao")
                }
                _ if gerente => Ok(()),
                _ => Err(erro_confirme_com_a_senha("gerente")),
            }
        }
        _ => Ok(()),
    }
}

impl Sessao {
    fn gerente_vigente(&self, conn: &rusqlite::Connection) -> Resultado<bool> {
        if !self.gerente {
            return Ok(false);
        }
        AutorDaLiberacao { id: self.usuario_id.clone(), conta: self.conta, prova: None }.vigente(conn)
    }
}

/// Quem autorizou. Uma promoção posterior da mesma pessoa não reativa a conta antiga.
#[derive(Clone)]
struct AutorDaLiberacao {
    id: String,
    conta: Option<crate::troca::protocolo4::formato::Resumo>,
    prova: Option<Arc<VerificacaoDoAperto>>,
}

impl AutorDaLiberacao {
    fn vigente(&self, conn: &rusqlite::Connection) -> Resultado<bool> {
        // A autorização digitada vale apenas para a credencial que a concedeu.
        if let Some(prova) = &self.prova {
            return Ok(matches!(prova.atual(conn), Ok(Some(ap)) if ap.usuario.id == self.id && ap.conta == self.conta));
        }
        let ativo: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM usuario WHERE id=?1 AND ativo=1 AND gerente=1)",
            [&self.id],
            |l| l.get(0),
        )?;
        if !ativo {
            return Ok(false);
        }
        use crate::troca::protocolo4::guardado;
        let estado = guardado::raiz(conn)?.map(|r| guardado::contas(conn, &r)).transpose()?;
        Ok(match (&self.conta, estado) {
            (Some(c), Some(e)) => e.conta_da_senha(&self.id) == Some(*c),
            (None, None) => true,
            _ => false,
        })
    }
}

/// Senha do gerente digitada na hora, para um caixa fazer algo do gerente.
/// Sempre presa a quem estava usando. A senha mesma não fica em lugar nenhum.
#[derive(Clone)]
enum Liberacao {
    /// Consulta de uma tela do gerente (Financeiro, Usuários, Resultados...):
    /// só as leituras daquela ação, até sair da tela. Não grava nada.
    Consulta { autor: AutorDaLiberacao, usuario_id: String, acao: &'static str, ate: Instant, vigencia: Arc<()> },
    /// Uma gravação: este comando com estes dados exatos. Acaba quando dá
    /// certo; se der erro, só repete a mesma coisa.
    Uma { autor: AutorDaLiberacao, usuario_id: String, comando: String, resumo: [u8; 32], ate: Instant },
    /// DP-52 (b): a senha dada ao ABRIR uma tela que só o gerente pode usar
    /// ("Trazer cadastros"). Vale só para os comandos dessa tela
    /// (`TELAS_DO_GERENTE`), só para quem estava usando e só com a chave que a
    /// tela sorteou; acaba quando a tela encerra, depois de `LIBERACAO` sem
    /// uso, ou ao sair. O `gerente_encerrar` sem dados não a apaga.
    Tela { autor: AutorDaLiberacao, usuario_id: String, tela: &'static str, chave: String, ate: Instant },
}

/// DP-52 (b): as telas que pedem a senha do gerente ao abrir e os comandos
/// que essa senha libera (T-2 (a): a prévia também).
const TELAS_DO_GERENTE: &[(&str, &[&str])] = &[("importar_cadastros", &["importar_cadastros", "importar_previa"])];

fn tela_do_gerente(tela: &str) -> Option<(&'static str, &'static [&'static str])> {
    TELAS_DO_GERENTE.iter().find(|(t, _)| *t == tela.trim()).map(|(t, c)| (*t, *c))
}

impl Liberacao {
    fn autor(&self) -> &AutorDaLiberacao {
        match self {
            Self::Consulta { autor, .. } | Self::Uma { autor, .. } | Self::Tela { autor, .. } => autor,
        }
    }

    fn ate(&self) -> Instant {
        match self {
            Liberacao::Consulta { ate, .. } | Liberacao::Uma { ate, .. } | Liberacao::Tela { ate, .. } => *ate,
        }
    }
}

/// Vínculo interno do impresso. Não viaja no JSON e não renova uma autorização.
pub struct SessaoDaImpressao {
    identidade: Arc<()>,
    olho: Option<Arc<()>>,
    ver_comissoes: bool,
    versao_cartao: Option<crate::troca::protocolo4::formato::Resumo>,
    tipo: String,
    gerente: bool,
    acesso: bool,
}

/// Uma comparação de senha com o banco só para leitura, vinculada a uma chamada e a uma sessão.
struct ChamadaDeAperto {
    sessao: Arc<()>,
    comando: String,
    // A senha digitada foi retirada. Conserva os dados da operação que a tela solicitou.
    dados: String,
}

pub struct TrabalhoDeAperto {
    chamada: ChamadaDeAperto,
    senha: String,
    caminho: std::path::PathBuf,
    precisa: bool,
    /// 010 (T017; desenho A §7.2): o `entrar` de quem (o login pelo cadeado também deriva fora da linha da tela).
    entrar: Option<String>,
    /// 010 (T021, P5; parecer 73, N-10): o gerente escolhido pelo nome na tela (acima de 8 gerentes ativos, o
    /// núcleo pede o nome em vez de tentar todos).
    gerente: Option<String>,
    /// 017 (T007): no `entrar`, a tela sabe mostrar um código de recuperação.
    mostra_codigo: bool,
}

pub struct ConclusaoDeAperto {
    pedido: ChamadaDeAperto,
    verificacao: VerificacaoDoAperto,
    login: Option<LoginConferido>,
}

/// 010 (T017): o login conferido fora da linha da tela (sem a chave aberta: o pacote já foi largado), com a senha
/// digitada (a avaliação da F-17 olha a senha no login).
struct LoginConferido {
    id: String,
    senha: String,
    login: crate::troca::protocolo4::acao::Login,
    /// 017 (T007): o código de recuperação que esta entrada vai mostrar (já fechado no cadeado dele).
    novo: Option<CodigoNovo>,
}

/// 010 (T017): o login de `id` pelo cadeado, com a recusa do usuário desativado antes de derivar. Serve ao caminho
/// direto (`entrar`) e ao demorado (numa conexão só de leitura, fora da linha da tela). 017 (T007): com `mostra_codigo`,
/// quem precisa de um código de recuperação já sai daqui com ele pronto para gravar.
fn conferir_login_em(
    conn: &rusqlite::Connection,
    id: &str,
    senha: &str,
    mostra_codigo: bool,
) -> Resultado<(crate::troca::protocolo4::acao::Login, Option<CodigoNovo>)> {
    recusar_quem_nao_entra(conn, id)?;
    if mostra_codigo {
        return codigo_da_conta::conferir_login(conn, id, senha);
    }
    Ok((crate::troca::protocolo4::acao::conferir_login(conn, id, senha)?, None))
}

/// Quem está inativo não entra. 017 (T005; revisão 04, A13): quem saiu da loja recebe a explicação dele, e não a de quem
/// foi desativado. Não conta como senha errada.
fn recusar_quem_nao_entra(conn: &rusqlite::Connection, id: &str) -> Resultado<()> {
    use crate::troca::protocolo4::acao;
    if usuarios::buscar(conn, id)?.ativo {
        return Ok(());
    }
    // A frase é um acréscimo: se o estado das contas não se lê, fica a de sempre.
    let texto = if acao::saiu_da_loja(conn, id).unwrap_or(false) {
        acao::TEXTO_CONTA_SAIU_DA_LOJA
    } else if acao::saiu_sem_uso(conn, id).unwrap_or(false) {
        acao::TEXTO_CONTA_SAIU_SEM_USO
    } else {
        "Este usuário está desativado."
    };
    Err(Erro::campo("senha", texto))
}

/// 017 (T005; desenho v2.2, A7): por que a sessão de quem está inativo acabou. Um lugar só para os três do D-07.
/// `esperava`: a saída desta pessoa estava esperando, e passou a valer com ela aqui dentro.
fn sessao_que_acabou(conn: &rusqlite::Connection, id: &str, esperava: bool) -> Erro {
    use crate::troca::protocolo4::acao;
    use crate::troca::protocolo4::contas::SituacaoDaLinha;
    let estado = acao::estado_em_memoria(conn).ok().flatten();
    let texto = match estado.as_deref() {
        Some(e) if e.vinculos.contains_key(id) => {
            "Seus cadastros foram juntados. Entre de novo com a senha mais recente."
        }
        Some(e) if e.situacao_da_linha(id) == SituacaoDaLinha::SaiuDaLoja => {
            if esperava {
                acao::TEXTO_SAIDA_DA_LOJA_VALEU
            } else {
                acao::TEXTO_SESSAO_DE_QUEM_SAIU
            }
        }
        _ => TEXTO_SESSAO_DE_DESATIVADO,
    };
    Erro::campo("sessao", texto)
}

/// 017 (T004; desenho v2.1, N-1): a linha é de um gerente com conta? Pelo estado das contas; fora da Beta, pelo marcador.
/// 0.9.20: quem um gerente traz de volta volta em todos os cadastros reunidos a este: um que continuasse desligado, em
/// outro computador, desligaria a pessoa de novo.
fn trazer_de_volta(conn: &rusqlite::Connection, id: &str) -> Resultado<usuarios::Usuario> {
    use crate::troca::protocolo4::guardado;
    if let Some(raiz) = guardado::raiz(conn)? {
        let estado = guardado::contas(conn, &raiz)?;
        guardado::religar(conn, &estado, id)?;
        guardado::refazer_usuarios(conn, &estado)?;
    }
    usuarios::buscar(conn, id)
}

fn linha_de_gerente(conn: &rusqlite::Connection, id: &str) -> Resultado<bool> {
    use crate::troca::protocolo4::{contas::SituacaoDaLinha, guardado};
    match guardado::raiz(conn)? {
        None => usuarios::tem_conta_de_gerente(conn, id),
        Some(raiz) => Ok(guardado::contas(conn, &raiz)?.situacao_da_linha(id) == SituacaoDaLinha::Gerente),
    }
}

/// 017 (T008; v2.1, N-7): o que as contas dos gerentes mudam na regra dos nomes (o de quem saiu da loja está livre). Sem o
/// estado das contas, nada muda.
fn nomes_das_contas(conn: &rusqlite::Connection) -> usuarios::NomesDasContas {
    crate::troca::protocolo4::substituta::nomes_das_contas(conn).unwrap_or_else(|e| {
        crate::registro::anotar(&format!("os nomes livres dos usuários: {e}"));
        usuarios::NomesDasContas::default()
    })
}

/// 017 (T004): a saída de um gerente no histórico, e a de quem passou a cuidar da loja.
fn anotar_permissoes_deixadas(conn: &rusqlite::Connection, disp: &str, sessao: &Sessao, quantas: u32) -> Resultado<()> {
    let detalhes = [format!("Permissões de criar gerentes deixadas com outro gerente: {quantas}")];
    let eu = sessao.usuario_id.as_str();
    auditoria::registrar(conn, disp, Some(eu), "usuario.alterar", "usuario", eu, &detalhes)?;
    Ok(())
}

fn anotar_saida(
    conn: &rusqlite::Connection,
    disp: &str,
    sessao: &Sessao,
    o_que: &str,
    feita: &crate::troca::protocolo4::acao::SaidaFeita,
) -> Resultado<()> {
    let quem = Some(sessao.usuario_id.as_str());
    if let Some(cuida) = &feita.quem_cuida {
        let detalhes = ["Senha de gerente criada".to_string(), "Agora é gerente".to_string()];
        auditoria::registrar(conn, disp, quem, "usuario.alterar", "usuario", cuida, &detalhes)?;
    }
    auditoria::registrar(conn, disp, quem, "usuario.alterar", "usuario", &sessao.usuario_id, &[o_que.to_string()])
}

impl TrabalhoDeAperto {
    pub fn trata(comando: &str) -> bool {
        matches!(
            comando,
            "gerente_liberar" | "compra_conferir_autorizacao" | "fiscal_ligar" | "fiscal_ambiente_trocar" | "entrar"
        )
    }

    /// O executor chama sem deter o serviço. A conexão só de leitura termina antes da resposta.
    pub fn conferir(self) -> Result<ConclusaoDeAperto, String> {
        if let Some(id) = &self.entrar {
            let (login, novo) = crate::banco::conexao_de_leitura(&self.caminho)
                .and_then(|conn| conferir_login_em(&conn, id, &self.senha, self.mostra_codigo))
                .map_err(|e| envelope(&self.chamada.comando, Err(e)).to_string())?;
            let login = Some(LoginConferido { id: id.clone(), senha: self.senha, login, novo });
            return Ok(ConclusaoDeAperto { pedido: self.chamada, verificacao: VerificacaoDoAperto::Dispensada, login });
        }
        let conferir = || -> Resultado<VerificacaoDoAperto> {
            if !self.precisa {
                return Ok(VerificacaoDoAperto::Dispensada);
            }
            if self.chamada.comando.starts_with("fiscal_") && self.senha.is_empty() {
                return Ok(VerificacaoDoAperto::NaoDigitada);
            }
            let conn = crate::banco::conexao_de_leitura(&self.caminho)?;
            VerificacaoDoAperto::conferir(&conn, &self.senha, self.gerente.as_deref())
        };
        let verificacao = conferir().map_err(|e| envelope(&self.chamada.comando, Err(e)).to_string())?;
        Ok(ConclusaoDeAperto { pedido: self.chamada, verificacao, login: None })
    }
}

/// O serviço que a interface usa. Guarda o banco e a sessão.
pub struct Servico {
    /// 7.6: a tarefa de leitura das consultas fora da linha da janela, criada
    /// na primeira (só com banco em arquivo). Fica em primeiro lugar: ao
    /// fechar, ela termina e fecha a conexão dela antes do banco e da trava.
    leitor: Option<consulta::Leitor>,
    /// 025: a tarefa de leitura das contas do Laya.
    leitor_laya: Option<consulta::Leitor>,
    /// O dicionário pode estar carregando. Uma sugestão não deve enfileirar as buscas de peças.
    leitor_corretor: Option<consulta::Leitor>,
    leitores_inicio: [Option<consulta::Leitor>; 3],
    sessao_inicio: Arc<()>,
    gravador_buscas: Option<fila_busca::Gravador>,
    avisos_conferidos: crate::avisos::Conferencia,
    geracao_busca: String,
    banco: Banco,
    sessao: Option<Sessao>,
    /// 017 (T005, "nada se perde"): de quem era a sessão que acabou sozinha (a pessoa saiu da loja ou foi desativada). A
    /// tela dela ainda pode guardar o que estava preenchido (só isso: `trabalho_guardar`), até alguém entrar.
    despedida: Option<Sessao>,
    /// 017 (T005; desenho v2.1, N-5): quem está usando deixou de ser gerente com a sessão aberta e ainda não soube.
    deixou_de_ser_gerente: bool,
    /// 017 (T006): na última conferência, a saída de quem está usando esperava a loja ter outro gerente. Se ela passar a
    /// valer com a sessão aberta, é isso que a pessoa lê, e não a frase de quem saiu por outro computador.
    saida_esperava: bool,
    identidade_sessao: Arc<()>,
    olho: olho::Olho,
    recuo_observado: Option<crate::cadastros::sem_uso::relogio::Observacao>,
    aperto_verificado: Option<VerificacaoDoAperto>,
    /// 010 (T017): o login conferido fora da linha da tela, entregue ao `entrar` pelo `concluir_aperto`.
    login_conferido: Option<LoginConferido>,
    /// Senhas do gerente digitadas no aperto (D-09: cada uma vale só para
    /// o que foi pedido; veja `Liberacao`).
    liberacoes: Vec<Liberacao>,
    /// 010 (revisão 31, A1): o código de recuperação da loja recém-criada, só na memória, até a tela mostrá-lo uma vez
    /// (`codigo_de_recuperacao_ver` o entrega e apaga). Nunca vai para o disco.
    codigo_a_mostrar: Option<String>,
    /// 017 (T007): por que o código de `codigo_a_mostrar` apareceu (a janela diz antes dele).
    texto_do_codigo: &'static str,
    /// 017 (T007, N-17): de que conta é o último código entregue à tela, até o "Anotei".
    conta_do_codigo: Option<crate::troca::protocolo4::formato::Resumo>,
    versao_cartao: Option<crate::troca::protocolo4::formato::Resumo>,
    conteudo_cartao: Option<[u8; 32]>,
    /// O comando que está rodando e o resumo dos dados dele.
    chamada: Option<(String, [u8; 32], String)>,
    /// Sincronização com os outros caixas (só com banco em arquivo).
    _motor: Option<sync::Motor>,
    /// Houve um erro interno grave (pânico): não dá para provar que o que
    /// está na memória ficou certo, então nada mais é gravado até reabrir.
    comprometido: bool,
    /// Trava do arquivo do banco (solta quando o serviço acaba).
    _trava: Option<std::fs::File>,
    /// Quanto esperar as tarefas da sincronização ao fechar.
    prazo_encerrar: Duration,
    /// Só para as exceções do R0 (`EXCECOES_R0`): as chaves já feitas, na memória, como antes. As outras
    /// operações de `NAO_REPETIR` ficam no banco (`operacao_feita`), na transação da própria operação.
    feitas: std::collections::VecDeque<[u8; 32]>,
    /// R0 (QT-1): a operação da chamada em andamento (a chave que a tela mandou), para o atendente marcar.
    operacao_atual: Option<crate::operacoes::Operacao>,
    /// R0 / DR-7 (b): a resposta desta chamada é a da primeira vez (a mesma operação repetida).
    repetida: bool,
    /// QT-1b: o número desta abertura do programa (0 = nenhuma: banco em memória, modo seguro).
    abertura: i64,
    /// QT-1b (F-02 da revisão): as operações gravadas cuja resposta ainda não se sabe se chegou à tela. Na chamada
    /// seguinte (as chamadas são uma de cada vez), elas ficam "entregues".
    por_entregar: Vec<[u8; 32]>,
    /// Tentativas na primeira tela e no modo seguro, quando não se pode gravar no banco.
    erros_ao_restaurar: (u32, Option<Instant>),
}

/// Trava `<banco>.trava` só para este programa. O sistema solta sozinho se
/// o Rustinho fechar de qualquer jeito (até travando).
/// BUG-20261119-1J8B: breve tolerância (~90 ms) para fechamento/reabertura imediata
/// ou janela transitória `fork→exec` de subprocessos sem atrasar a recusa real.
pub(crate) fn travar(caminho: &Path) -> Resultado<std::fs::File> {
    let mut nome = caminho.as_os_str().to_owned();
    nome.push(".trava");
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(std::path::PathBuf::from(&nome))
        .map_err(|e| {
            // 010 (T024b, V2): o texto do sistema e o caminho vão ao registro; a tela recebe a causa e o conselho.
            crate::registro::anotar(&format!(
                "abertura: a pasta dos dados não serviu ({}): {e}",
                nome.to_string_lossy()
            ));
            erro_da_pasta_dos_dados(&e)
        })?;
    let mut ultimo = tentar_travar(&f);
    for _ in 0..6 {
        if !matches!(ultimo, Err(std::fs::TryLockError::WouldBlock)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(15));
        ultimo = tentar_travar(&f);
    }
    resultado_da_trava(ultimo)?;
    Ok(f)
}

/// A trava em si, sem esperar. Em todo Unix é o `flock` do sistema, o mesmo
/// que a biblioteca do Rust usa no Linux: a da montagem do Android (Rust 1.97)
/// não tem `try_lock` no Android e respondia "não suportado", e por isso o
/// app do celular nunca abria o banco (0.9.18). No Windows, a da biblioteca.
#[cfg(unix)]
fn tentar_travar(f: &std::fs::File) -> Result<(), std::fs::TryLockError> {
    use std::os::fd::AsRawFd;
    // SAFETY: o descritor é de `f`, que fica aberto durante toda a chamada;
    // `flock` só recebe o número e não mexe em memória do Rust.
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(());
    }
    let e = std::io::Error::last_os_error();
    if e.kind() == std::io::ErrorKind::WouldBlock {
        Err(std::fs::TryLockError::WouldBlock)
    } else {
        Err(std::fs::TryLockError::Error(e))
    }
}

#[cfg(not(unix))]
fn tentar_travar(f: &std::fs::File) -> Result<(), std::fs::TryLockError> {
    f.try_lock()
}

/// R-07: sem a trava, não abre. Seguir sem ela deixaria dois Rustinhos
/// gravando no mesmo banco (pasta de rede sem trava, falta de permissão...).
fn resultado_da_trava(r: Result<(), std::fs::TryLockError>) -> Resultado<()> {
    match r {
        Ok(()) => Ok(()),
        Err(std::fs::TryLockError::WouldBlock) => Err(Erro::validacao(
            "O Rustinho já está aberto neste computador (talvez em outra janela). Use o que já está aberto.",
        )),
        Err(std::fs::TryLockError::Error(e)) => {
            crate::registro::anotar(&format!("trava do banco: {e}"));
            Err(Erro::validacao(
                "Não deu para garantir que só um Rustinho use estes dados: a pasta não aceita trava \
                 (pasta de rede ou sem permissão). Guarde os dados numa pasta deste computador.",
            ))
        }
    }
}

/// 010 (T024b, V2): o marcador do erro da pasta dos dados (a ponte e a tela decidem pelo marcador, nunca pelo texto).
pub const CAMPO_PASTA_DOS_DADOS: &str = "pasta_dos_dados";
/// O começo da frase da pasta dos dados.
pub const TEXTO_PASTA_DOS_DADOS: &str = "Não deu para usar a pasta dos dados";
/// O conselho do disco cheio na pasta dos dados (é deste computador).
pub const TEXTO_LIBERE_ESPACO_NESTE_COMPUTADOR: &str = "Libere espaço neste computador e tente de novo.";

/// 010 (T024b, V2): a frase da pasta dos dados que não deu para usar, pelo tipo do erro (nunca pelo texto do sistema):
/// "Não deu para usar a pasta dos dados: <causa>. <conselho>". Sem causa conhecida, a frase segura do disco.
pub fn erro_da_pasta_dos_dados(e: &std::io::Error) -> Erro {
    let frase = match crate::arquivos::frase_do_disco(e.kind(), true) {
        Some(causa) if causa == crate::arquivos::TEXTO_DISCO_CHEIO => {
            format!("{TEXTO_PASTA_DOS_DADOS}: {causa}. {TEXTO_LIBERE_ESPACO_NESTE_COMPUTADOR}")
        }
        // O disco não aceita um arquivo desse tamanho: liberar espaço não resolve.
        Some(causa) if causa == crate::arquivos::TEXTO_DISCO_ARQUIVO_GRANDE => {
            format!("{TEXTO_PASTA_DOS_DADOS}: {causa}. {}", crate::arquivos::TEXTO_DISCO_GRANDE_NESTE_COMPUTADOR)
        }
        Some(causa) => format!("{TEXTO_PASTA_DOS_DADOS}: {causa}. {}", crate::arquivos::TEXTO_DISCO_TENTE_DE_NOVO),
        None => format!("{TEXTO_PASTA_DOS_DADOS}. {}", crate::arquivos::TEXTO_DISCO_TENTE_DE_NOVO),
    };
    Erro::campo(CAMPO_PASTA_DOS_DADOS, frase)
}

/// 010 (T024b, V2 e V3): a frase da tela de erro da abertura. O detalhe (o caminho e o `Display`, com o texto do
/// sistema) vai ao registro, uma linha enquanto ele não muda. Os quatro marcadores da abertura e as recusas escritas de
/// propósito (`Validacao`, como o "já está aberto") ficam como estão; o erro do banco, o interno e os outros viram a
/// frase segura.
pub fn frase_da_abertura(e: &Erro, caminho: &Path) -> String {
    let tipo = match e {
        Erro::Validacao { campo: Some(c), .. } => c.as_str(),
        Erro::Validacao { .. } => "validacao",
        Erro::SemSessao => "sem_sessao",
        Erro::NaoEncontrado(_) => "nao_encontrado",
        Erro::Banco(_) => "banco",
        Erro::Interno(_) => "interno",
    };
    crate::registro::anotar_limitado(&format!("abertura:{tipo}"), &format!("abertura: {}: {e}", caminho.display()));
    match e {
        Erro::Validacao { mensagem, .. } => mensagem.clone(),
        _ => crate::erro::TEXTO_FRASE_SEGURA.to_string(),
    }
}

/// Quanto esperar as tarefas da sincronização terminarem ao fechar (as
/// conexões têm prazo de no máximo uns 45 s).
const PRAZO_PARA_ENCERRAR: Duration = Duration::from_secs(45);

impl Drop for Servico {
    /// R-06: primeiro para a sincronização e espera as tarefas que usam o
    /// banco; só depois a trava é solta. Se alguma não terminar no prazo, a
    /// trava fica presa até o programa fechar: outro Rustinho neste banco é
    /// recusado em vez de gravar junto.
    fn drop(&mut self) {
        self.gravador_buscas.take();
        // QT-1b: encerramento limpo (o programa fechou pelo caminho normal).
        if !self.banco.em_modo_seguro() && self.abertura > 0 {
            if let Err(e) = self.guardar_recuo_observado() {
                crate::registro::anotar(&format!("Relógio das contas ao fechar: {e}"));
            }
            self.entregar();
            let _ = crate::operacoes::fechar_sessao(&self.banco.conn, self.abertura);
        }
        if let Some(mut m) = self._motor.take() {
            if !m.encerrar(self.prazo_encerrar) {
                crate::registro::anotar("sync: tarefas não terminaram no prazo; a trava fica até fechar");
                if let Some(t) = self._trava.take() {
                    std::mem::forget(t);
                }
            }
        }
    }
}

/// 7.6: o que uma consulta fora da linha da janela leva da sessão (uma cópia,
/// tirada na hora do pedido, na linha da janela).
struct Consulta {
    inicio: Option<busca_inicio::Autorizacao>,
    sessao: Sessao,
    avisos_conferidos: crate::avisos::Conferencia,
    disp: String,
    modo_seguro: bool,
    defeito: Option<String>,
}

impl Consulta {
    /// Na tarefa de leitura, com a conexão só de leitura: a mesma função do
    /// domínio que o `chamar` rodaria, com as mesmas regras de permissão,
    /// menos as senhas do gerente digitadas (veja `SoSemSenha`). Um erro
    /// inesperado (pânico) fica com a tarefa de leitura, que responde com erro
    /// e fecha a conexão.
    fn rodar(self, conn: &mut rusqlite::Connection, comando: &str, dados: &str) -> String {
        let resultado = (|| -> Resultado<Value> {
            let dados: Value = if dados.trim().is_empty() { json!({}) } else { serde_json::from_str(dados)? };
            let c = do_dominio(comando).ok_or_else(|| Erro::Interno(format!("comando desconhecido: {comando}")))?;
            let mut acesso = SoSemSenha { sessao: &self.sessao };
            let mut pedido = Pedido::novo(
                conn,
                &self.disp,
                &self.sessao.usuario_id,
                self.sessao.gerente,
                self.modo_seguro,
                self.defeito.as_deref(),
                &mut acesso,
            );
            if let Some(a) = &self.inicio {
                return a.executar(&self.sessao, c, &mut pedido, dados);
            }
            if comando == "avisos_do_dia" {
                let resposta = if dados["conferirDispensa"] == true {
                    self.avisos_conferidos.preparar(&mut pedido)?
                } else {
                    (c.funcao)(&mut pedido, dados)?
                };
                let atual = usuarios::buscar(conn, &self.sessao.usuario_id)?;
                if !atual.ativo || (self.sessao.gerente && !self.sessao.gerente_vigente(conn)?) {
                    return Err(Erro::validacao("A lista de avisos mudou."));
                }
                return Ok(resposta);
            }
            (c.funcao)(&mut pedido, dados)
        })();
        let resultado = resultado.map_err(|e| {
            if !crate::banco::erro_de_somente_leitura(&e) {
                e
            } else if self.modo_seguro {
                erro_modo_seguro()
            } else {
                crate::registro::anotar(&format!("{comando}: comando de leitura tentou gravar (recusado)"));
                Erro::Interno(format!("\"{comando}\" está em CONSULTAS_FORA_DA_JANELA mas tentou gravar no banco"))
            }
        });
        envelope(comando, resultado).to_string()
    }
}

/// 7.6: as perguntas de permissão de uma consulta fora da linha da janela. Só
/// vale o que vale sem senha (é gerente, ou a loja liberou a ação para todos):
/// as senhas do gerente digitadas ficam na linha da janela e não valem aqui.
/// Assim a consulta nunca pode mais do que o `chamar`.
struct SoSemSenha<'a> {
    sessao: &'a Sessao,
}

impl Acesso for SoSemSenha<'_> {
    fn pode_sem_senha(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
        pode_sem_senha(conn, acao, self.sessao)
    }

    fn pode_ler(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
        pode_sem_senha(conn, acao, self.sessao)
    }

    fn exigir(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<()> {
        if pode_sem_senha(conn, acao, self.sessao)? {
            Ok(())
        } else {
            Err(erro_so_do_gerente(acao))
        }
    }
}

/// A resposta de um comando para a tela: `{ok: true, dados}` ou `{ok: false,
/// erro, campo}`.
fn envelope(comando: &str, resultado: Resultado<Value>) -> Value {
    match resultado {
        Ok(valor) => json!({ "ok": true, "dados": valor }),
        Err(erro) => {
            // Só o comando e o erro técnico; os dados digitados não.
            if matches!(erro, Erro::Interno(_) | Erro::Banco(_)) {
                crate::registro::anotar(&format!("{comando}: {erro}"));
            }
            // G02 (dev.3.3): o erro do banco vai curto para a tela; o
            // detalhe ficou no registro (acima).
            json!({ "ok": false, "erro": erro.para_a_tela(), "campo": erro.nome_do_campo() })
        }
    }
}

impl Servico {
    /// Abre o banco no arquivo indicado. Um Rustinho só por banco (C-12):
    /// um segundo, aberto sem querer, é recusado (restaurar um backup com
    /// outro aberto estragaria o que ele estivesse gravando).
    pub fn abrir(caminho: &Path) -> Resultado<Servico> {
        Self::abrir_com(caminho, true, None)
    }

    /// O desktop fornece o adaptador. A abertura não espera pelo rádio.
    pub fn abrir_com_bluetooth(caminho: &Path, adaptador: Arc<dyn sync::AdaptadorBluetooth>) -> Resultado<Servico> {
        Self::abrir_com(caminho, true, Some(adaptador))
    }

    /// Só nos testes: abre como o programa, com ou sem a troca de dados.
    #[cfg(test)]
    pub(crate) fn abrir_para_teste(caminho: &Path, com_motor: bool) -> Resultado<Servico> {
        Self::abrir_com(caminho, com_motor, None)
    }

    /// Só nos testes (QT-1b): o programa morre como no reinício do Qt ou numa queda: nada do encerramento limpo
    /// roda (nem o `Drop`, nem o `backup_ao_fechar`). Só a trava sai, para o teste poder abrir de novo.
    #[cfg(test)]
    pub(crate) fn cair_para_teste(mut self) {
        assert!(self._motor.is_none(), "abra com abrir_para_teste(_, false)");
        drop(self._trava.take());
        std::mem::forget(self);
    }

    /// Só nos testes: a troca de dados está rodando?
    #[cfg(test)]
    pub(crate) fn tem_motor(&self) -> bool {
        self._motor.is_some()
    }

    fn abrir_com(
        caminho: &Path,
        com_motor: bool,
        radio: Option<Arc<dyn sync::AdaptadorBluetooth>>,
    ) -> Resultado<Servico> {
        if let Some(pasta) = caminho.parent() {
            std::fs::create_dir_all(pasta).ok();
            crate::arquivos::so_do_usuario(pasta, "pasta dos dados");
            crate::registro::iniciar(pasta);
        }
        let trava = travar(caminho)?;
        let mut s = Self::com_banco(Banco::abrir(caminho)?);
        if !cfg!(target_os = "android") && !s.banco.em_modo_seguro() {
            crate::troca::protocolo4::cofre::purgar_convites_expirados(&s.banco.conn)?;
            if let Err(e) = sync::concluir_troca_de_identidade(&s.banco.conn, caminho) {
                // Conservar a intenção para a próxima abertura sem impedir a operação local.
                crate::registro::anotar(&format!("Troca de identidade pendente neste caixa: {e}"));
            }
            if let Err(e) = migrar_tema_da_tela(&s.banco.conn) {
                crate::registro::anotar(&format!("Aparência: {e}"));
            }
        }
        // QT-1b: esta abertura do programa (e, se a anterior não fechou direito, o aviso de fechamento inesperado).
        if !s.banco.em_modo_seguro() {
            let abrir = || -> Resultado<i64> {
                let tx = s.banco.conn.unchecked_transaction()?;
                if usuarios::quantidade(&tx)? > 0 {
                    crate::cadastros::sem_uso::relogio::anotar(&tx)?;
                }
                let n = crate::operacoes::abrir_sessao(&tx)?;
                tx.commit()?;
                Ok(n)
            };
            match abrir() {
                Ok(n) => s.abertura = n,
                Err(e) => crate::registro::anotar(&format!("QT-1b: abertura do programa: {e}")),
            }
        }
        // O banco e os arquivos que o SQLite cria ao lado: só do usuário.
        for (fim, o_que) in [("", "banco"), ("-wal", "banco (-wal)"), ("-shm", "banco (-shm)"), (".trava", "trava")] {
            let mut nome = caminho.as_os_str().to_owned();
            nome.push(fim);
            // -wal e -shm só existem com o banco aberto e em uso.
            if Path::new(&nome).exists() {
                crate::arquivos::so_do_usuario(Path::new(&nome), o_que);
            }
        }
        s._trava = Some(trava);
        // A3: banco com defeito (modo seguro): a troca de dados não liga.
        if com_motor && !s.banco.em_modo_seguro() {
            // O portátil usa outras portas (não conversa com um caixa instalado).
            let (tcp, udp) = crate::portatil::portas();
            s._motor = Some(sync::Motor::iniciar_com_bluetooth(caminho.to_path_buf(), tcp, udp, radio));
        }
        Ok(s)
    }

    /// Banco em memória (testes).
    pub fn em_memoria() -> Resultado<Servico> {
        Ok(Self::com_banco(Banco::em_memoria()?))
    }

    /// T024 (016, D31): as pastas das cópias de segurança (a padrão e a configurada), para o Print do código de
    /// recuperação não gravar a imagem junto delas. Só os caminhos; sem sessão, porque a janelinha do código abre
    /// logo depois da criação da loja. T099 (Astra #10, rev36 m6): se o ajuste não puder ser lido, devolve o erro (antes
    /// ficava só a padrão, e o Print podia gravar na pasta configurada sem saber); quem chama não grava.
    pub fn pastas_das_copias(&self) -> Resultado<Vec<std::path::PathBuf>> {
        let caminho = self.banco.caminho.as_deref();
        let padrao = backup::pasta_padrao(caminho);
        let mut pastas = vec![padrao.clone()];
        let a = backup::ajustes(&self.banco.conn, caminho)?;
        if a.pasta != padrao {
            pastas.push(a.pasta);
        }
        Ok(pastas)
    }

    /// Só nos testes: o banco por baixo do serviço.
    #[cfg(test)]
    pub(crate) fn banco_para_teste(&mut self) -> &mut Banco {
        &mut self.banco
    }

    /// Só nos testes: o serviço em cima de um banco já montado (os de dois caixas).
    #[cfg(test)]
    pub(crate) fn com_banco_para_teste(banco: Banco) -> Servico {
        Self::com_banco(banco)
    }

    fn com_banco(banco: Banco) -> Servico {
        Servico {
            leitor: None,
            leitor_laya: None,
            leitor_corretor: None,
            leitores_inicio: Default::default(),
            sessao_inicio: Arc::new(()),
            gravador_buscas: None,
            avisos_conferidos: Default::default(),
            geracao_busca: crate::tempo::novo_id(),
            banco,
            sessao: None,
            despedida: None,
            deixou_de_ser_gerente: false,
            saida_esperava: false,
            liberacoes: Vec::new(),
            codigo_a_mostrar: None,
            texto_do_codigo: "",
            conta_do_codigo: None,
            versao_cartao: None,
            conteudo_cartao: None,
            chamada: None,
            _motor: None,
            comprometido: false,
            _trava: None,
            prazo_encerrar: PRAZO_PARA_ENCERRAR,
            feitas: std::collections::VecDeque::new(),
            operacao_atual: None,
            repetida: false,
            abertura: 0,
            por_entregar: Vec::new(),
            erros_ao_restaurar: (0, None),
            identidade_sessao: Arc::new(()),
            olho: olho::Olho::default(),
            recuo_observado: None,
            aperto_verificado: None,
            login_conferido: None,
        }
    }

    pub fn preparar_aperto(&mut self, comando: &str, dados: &str) -> Result<TrabalhoDeAperto, String> {
        let mut preparar = || -> Resultado<TrabalhoDeAperto> {
            // T023 (parecer 113, B-4): o comando fora da tabela é erro do programa (frase segura na tela, o nome no
            // registro), e não o "reabra o Rustinho" do serviço comprometido.
            if !TrabalhoDeAperto::trata(comando) {
                return Err(Erro::Interno(format!("preparar_aperto: \"{comando}\" não passa pelo aperto")));
            }
            if self.comprometido {
                return Err(Erro::validacao(TEXTO_COMPROMETIDO));
            }
            // 010 (T017; §7.2): o login não pede sessão. A espera depois de muitas erradas vem antes de derivar.
            if comando == "entrar" {
                let mut d: Value = serde_json::from_str(dados)?;
                let senha = match d.get_mut("senha") {
                    Some(Value::String(senha)) => std::mem::take(senha),
                    _ => return Err(Erro::campo("senha", "A senha precisa ser um texto.")),
                };
                let id = d["id"].as_str().ok_or_else(|| Erro::campo("id", "Escolha quem vai entrar."))?.to_string();
                let mostra_codigo = d["mostraCodigo"].as_bool().unwrap_or(false) && !self.banco.em_modo_seguro();
                self.esperar_se_errou(&id)?;
                return Ok(TrabalhoDeAperto {
                    chamada: ChamadaDeAperto {
                        sessao: self.identidade_sessao.clone(),
                        comando: comando.into(),
                        dados: d.to_string(),
                    },
                    senha,
                    caminho: self.caminho_banco()?,
                    precisa: true,
                    entrar: Some(id),
                    gerente: None,
                    mostra_codigo,
                });
            }
            self.atualizar_sessao()?;
            let sessao = self.sessao()?;
            let mut d: Value = serde_json::from_str(dados)?;
            let senha = match d.get_mut("senha") {
                Some(Value::String(senha)) => std::mem::take(senha),
                None => String::new(),
                Some(_) => return Err(Erro::campo("senha", "A senha precisa ser um texto.")),
            };
            let precisa = match comando {
                "fiscal_ambiente_trocar" => {
                    let para = d["para"].as_i64().unwrap_or_default();
                    nota_fiscal::conferir_antes_da_senha(
                        &self.banco.conn,
                        sessao.gerente,
                        para,
                        d["confirmacao"].as_str().unwrap_or(""),
                    )?;
                    para == 1 && nota_fiscal::ambiente(&self.banco.conn)? != 1
                }
                "fiscal_ligar" if !sessao.gerente => {
                    return Err(Erro::validacao("Só um gerente liga o uso do certificado A3 e a integração fiscal."))
                }
                _ => true,
            };
            if precisa {
                self.esperar_se_errou("gerente")?;
            }
            Ok(TrabalhoDeAperto {
                chamada: ChamadaDeAperto {
                    sessao: self.identidade_sessao.clone(),
                    comando: comando.into(),
                    dados: d.to_string(),
                },
                senha,
                caminho: self.caminho_banco()?,
                precisa,
                entrar: None,
                gerente: d.get("gerente").and_then(Value::as_str).filter(|g| !g.is_empty()).map(str::to_string),
                mostra_codigo: false,
            })
        };
        preparar().map_err(|e| envelope(comando, Err(e)).to_string())
    }

    /// Parecer 71, B-1: o aperto desistido (Esc, Voltar, outra tela) com a senha errada conta como uma tentativa
    /// errada, como se tivesse chegado ao fim; a tela não é avisada. Sem isso, desistir antes da resposta contornava o
    /// contador de tentativas.
    pub fn descartar_aperto(&mut self, conclusao: ConclusaoDeAperto) {
        // 010 (T017): o login desistido com a senha errada conta para a pessoa, como o `entrar` que chega ao fim.
        if let Some(c) = &conclusao.login {
            self.contar_login_errado(c);
            return;
        }
        if !matches!(conclusao.verificacao, VerificacaoDoAperto::Errada) {
            return;
        }
        let _ = self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, "gerente", ESPERA_APOS_ERROS));
        // Parecer 73, N-3: se a sessão mudou durante a conferência (sair, entrar), a tentativa conta, mas a auditoria
        // não é gravada em nome de quem entrou depois.
        if !Arc::ptr_eq(&self.identidade_sessao, &conclusao.pedido.sessao) {
            return;
        }
        if let Some(s) = self.sessao.as_ref() {
            let (id, nome) = (s.usuario_id.clone(), s.nome.clone());
            let para = format!("comando {} (desistiu antes da resposta)", conclusao.pedido.comando);
            let _ = self.gravar_se_der(senha_errada_na_auditoria(
                &self.banco.conn,
                &self.banco.dispositivo,
                &id,
                &nome,
                &para,
            ));
        }
    }

    pub fn concluir_aperto(&mut self, conclusao: ConclusaoDeAperto) -> String {
        let pedido = conclusao.pedido;
        if !Arc::ptr_eq(&self.identidade_sessao, &pedido.sessao) {
            if let Some(c) = &conclusao.login {
                // 010 (T017): alguém entrou ou saiu no meio; a senha errada conta mesmo assim (como no descarte).
                self.contar_login_errado(c);
                return envelope(
                    "entrar",
                    Err(Erro::campo("senha", "Alguém entrou ou saiu enquanto a senha era conferida. Digite de novo.")),
                )
                .to_string();
            }
            return resposta_de_erro("A sessão mudou. Digite a senha do gerente de novo.");
        }
        self.aperto_verificado = Some(conclusao.verificacao);
        self.login_conferido = conclusao.login;
        let resposta = self.chamar(&pedido.comando, &pedido.dados);
        self.aperto_verificado = None;
        self.login_conferido = None;
        resposta
    }

    /// 010 (T017): um login conferido fora da linha da tela que não chegou ao `entrar` conta como senha errada, se era.
    fn contar_login_errado(&mut self, c: &LoginConferido) {
        if matches!(c.login, crate::troca::protocolo4::acao::Login::Errada { .. }) {
            let _ = self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, &c.id, ESPERA_APOS_ERROS));
        }
    }

    /// Executa um comando. Um problema vira uma resposta de erro em JSON.
    ///
    /// Defeito no programa (pânico): a transação que estava aberta é
    /// desfeita pelo SQLite, a resposta é um erro genérico e o serviço fica
    /// "comprometido": daí em diante só consultas, até fechar e abrir o
    /// Rustinho. Assim uma venda que talvez tenha sido gravada não é
    /// repetida, e nada é gravado a partir de um estado que pode estar
    /// errado. (Isto vale porque o perfil de compilação usa `panic = unwind`,
    /// o padrão; com `abort` o programa fecharia na hora.)
    pub fn chamar(&mut self, comando: &str, dados: &str) -> String {
        // A fila não adquire a trava deste serviço. Fechar antes de trocar
        // o arquivo ou confirmar a saída. Uma leitura nunca fecha o gravador.
        if comando == "sair" {
            // Uma falha ao guardar a busca não pode manter a sessão aberta.
            // O gravador esgota a fila ou avisa da falha antes da limpeza em sair.
            self.gravador_buscas.take();
        } else if TROCAM_O_BANCO.contains(&comando)
            || matches!(comando, "entrar" | "entrar_com_codigo" | "backup_ao_fechar" | "backup_agora")
        {
            if self.gravador_buscas.as_ref().is_some_and(|g| !g.aguardar(std::time::Duration::from_secs(5))) {
                return json!({"ok":false, "erro":"Ainda estou guardando as buscas. Tente de novo em instantes.", "campo":null}).to_string();
            }
            self.gravador_buscas.take();
        }
        // Enquanto este pedido não acaba, o que chega dos outros caixas dá passagem a ele (veja `dados::vez`).
        let _no_balcao = crate::dados::vez::no_balcao(&self.banco.conn);
        // QT-1b, N-01 da re-revisão (parte 2): a operação gravada só fica "entregue" quando a TELA confirma que já
        // desenhou o resultado (`entrega_confirmar`, mandado pelo Api.qml depois de um quadro desenhado). Antes,
        // qualquer chamada seguinte valia como prova, e as telas chamam de novo antes de mostrar (recarregar o caixa,
        // imprimir). Nenhuma outra chamada entrega: uma leitura volta a não gravar nada.
        if comando == ENTREGA_CONFIRMAR {
            self.entregar();
            return json!({ "ok": true, "dados": null }).to_string();
        }
        if self.comprometido && !pode_depois_de_erro(comando) {
            return json!({ "ok": false, "erro": TEXTO_COMPROMETIDO, "campo": null }).to_string();
        }
        // 7.6: o banco vai ser trocado (restaurar um backup, entrar numa loja ou
        // desistir dela): a tarefa de leitura para e fecha a conexão até o
        // comando acabar; depois, a próxima consulta abre uma nova.
        let leitores = [&self.leitor, &self.leitor_laya, &self.leitor_corretor]
            .into_iter()
            .chain(self.leitores_inicio.iter())
            .flatten();
        let _pausas: Vec<_> = leitores.filter(|_| TROCAM_O_BANCO.contains(&comando)).map(|l| l.pausar()).collect();
        let quem_antes = self.quem();
        if TROCAM_O_BANCO.contains(&comando) || matches!(comando, "entrar" | "entrar_com_codigo" | "sair") {
            self.fechar_olho();
            self.identidade_sessao = Arc::new(());
            self.sessao_inicio = Arc::new(());
        }
        if TROCAM_O_BANCO.contains(&comando) || comando == "sair" {
            self.despedida = None;
        }
        // RVI-01: depois de um pânico, uma consulta roda com o banco só para
        // leitura (`query_only`): se algum comando da lista de leituras
        // gravasse, o próprio SQLite recusaria. Nos testes vale sempre, para
        // que a suíte inteira acuse um comando de leitura que grava.
        let travar_leitura =
            so_leitura(comando) && (self.comprometido || LEITURA_ESTRITA) && !self.banco.em_modo_seguro();
        if travar_leitura {
            if let Err(e) = self.banco.conn.pragma_update(None, "query_only", true) {
                crate::registro::anotar(&format!("{comando}: não foi possível travar a leitura: {e}"));
                if self.comprometido {
                    return json!({ "ok": false, "erro": TEXTO_COMPROMETIDO, "campo": null }).to_string();
                }
            }
        }
        self.repetida = false;
        let resultado = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let dados: Value = if dados.trim().is_empty() { json!({}) } else { serde_json::from_str(dados)? };
            self.executar(comando, dados)
        }));
        if travar_leitura {
            if let Err(e) = self.banco.conn.pragma_update(None, "query_only", false) {
                crate::registro::anotar(&format!("{comando}: não foi possível destravar a leitura: {e}"));
            }
        }
        let resultado = match resultado {
            Ok(Err(e)) if travar_leitura && crate::banco::erro_de_somente_leitura(&e) => {
                crate::registro::anotar(&format!("{comando}: comando de leitura tentou gravar (recusado)"));
                Ok(Err(if self.comprometido {
                    Erro::validacao(TEXTO_COMPROMETIDO)
                } else {
                    Erro::Interno(format!("\"{comando}\" está em SO_LEITURA mas tentou gravar no banco"))
                }))
            }
            outro => outro,
        };
        let resposta = match resultado {
            // R0 / DR-7 (b): a mesma operação repetida volta com o resultado da primeira vez e a marca.
            Ok(Ok(valor)) if self.repetida => json!({ "ok": true, "dados": valor, "repetida": true }),
            Ok(r) => envelope(comando, r),
            Err(_) => {
                self.comprometido = true;
                self.liberacoes.clear();
                // Se algo ficou no meio de uma transação, desfaz.
                if !self.banco.conn.is_autocommit() {
                    let _ = self.banco.conn.execute_batch("ROLLBACK");
                }
                self.mudar_geracao_busca();
                // QT-1b (F-04 da revisão): a operação fica "em curso" (não concluída) e a abertura fica com erro:
                // a abertura seguinte avisa, mesmo que esta feche pela janela.
                self.por_entregar.clear();
                if self.abertura > 0 && !self.banco.em_modo_seguro() {
                    if let Err(e) = crate::operacoes::marcar_erro(&self.banco.conn, self.abertura) {
                        crate::registro::anotar(&format!("QT-1b: marca do erro interno: {e}"));
                    }
                }
                crate::registro::anotar(&format!(
                    "{comando}: pânico (veja a linha anterior); só consultas até reabrir"
                ));
                // 010 (T024b, V4): a frase da família da frase segura (o detalhe ficou no registro, acima).
                json!({ "ok": false, "erro": crate::erro::TEXTO_PELA_METADE, "campo": null })
            }
        };
        self.se_a_sessao_mudou(quem_antes);
        resposta.to_string()
    }

    /// 7.6 (H09, ARQ-08): uma consulta fora da linha da janela. Aqui, na linha
    /// da janela, só o que o `chamar` confere antes de rodar: o comando é da
    /// lista `CONSULTAS_FORA_DA_JANELA`, há alguém conectado e ele continua
    /// ativo (D-07). A leitura roda na tarefa de leitura (`consulta::Leitor`),
    /// com a conexão só de leitura e uma cópia da sessão tirada agora.
    /// `responder` recebe o mesmo JSON do `chamar`, uma vez (um pedido que
    /// perdeu a vez é largado sem resposta). No mesmo `canal`, a última vence.
    /// Gravação nunca passa por aqui: continua no `chamar`.
    pub fn consultar(&mut self, canal: &str, comando: &str, dados: &str, responder: consulta::Responder) {
        let quem_antes = self.quem();
        let preparo = self.preparar_consulta(comando);
        self.se_a_sessao_mudou(quem_antes);
        let consulta = match preparo {
            Ok(c) => c,
            Err(e) => return responder(envelope(comando, Err(e)).to_string()),
        };
        let Some(caminho) = self.banco.caminho.clone() else {
            // Banco em memória (só nos testes): não há arquivo para outra
            // conexão; roda aqui mesmo, como o `chamar`.
            return responder(self.chamar(comando, dados));
        };
        let leitor = if comando == "busca_universal" {
            // Nem o catálogo nem uma ficha longa de rascunho podem segurar os outros blocos.
            let d: Value = serde_json::from_str(dados).unwrap_or_default();
            let fila = match d["lista"].as_str() {
                Some("pecas") => 0,
                Some("rascunhos") => 1,
                _ => 2,
            };
            self.leitores_inicio[fila].get_or_insert_with(|| consulta::Leitor::novo(caminho))
        } else if comando == "corretor_sugerir" {
            self.leitor_corretor.get_or_insert_with(|| consulta::Leitor::novo(caminho))
        } else if DO_LAYA.contains(&comando) {
            self.leitor_laya.get_or_insert_with(|| consulta::Leitor::que_larga(caminho, crate::laya::interromper))
        } else {
            self.leitor.get_or_insert_with(|| consulta::Leitor::novo(caminho))
        };
        let (comando, dados) = (comando.to_string(), dados.to_string());
        leitor.pedir(canal, Box::new(move |conn| consulta.rodar(conn, &comando, &dados)), responder);
    }

    /// O que a consulta leva: confere como o `chamar` e tira a cópia da sessão.
    fn preparar_consulta(&mut self, comando: &str) -> Resultado<Consulta> {
        let da_lista = CONSULTAS_FORA_DA_JANELA.contains(&comando)
            && classe(comando) == Some(Classe::Leitura)
            && do_dominio(comando).is_some();
        if !da_lista {
            return Err(Erro::Interno(format!("\"{comando}\" não é uma consulta que roda fora da linha da janela")));
        }
        if self.banco.em_modo_seguro() && bloqueado_no_modo_seguro(comando) {
            return Err(erro_modo_seguro());
        }
        self.sessao()?;
        // O papel pode ter mudado em outro caixa (e o usuário, sido desativado).
        self.atualizar_sessao()?;
        let sessao = self.sessao()?.clone();
        Ok(Consulta {
            inicio: (comando == "busca_universal").then(|| self.acesso_do_inicio(&sessao)),
            sessao,
            avisos_conferidos: self.avisos_conferidos.clone(),
            disp: self.banco.dispositivo.clone(),
            modo_seguro: self.banco.em_modo_seguro(),
            defeito: self.banco.defeito.clone(),
        })
    }

    /// Quem está conectado (o id), para saber se a sessão mudou.
    fn quem(&self) -> Option<String> {
        self.sessao.as_ref().map(|s| s.usuario_id.clone())
    }

    /// 7.6: a sessão mudou (entrar, sair, usuário desativado, restauração):
    /// nenhuma consulta pedida antes chega depois.
    fn se_a_sessao_mudou(&mut self, antes: Option<String>) {
        if self.quem() != antes {
            // A entrada já gerou a chave que acompanha a resposta à janela.
            if self.sessao.is_none() {
                self.mudar_geracao_busca();
            }
            self.fechar_olho();
            self.identidade_sessao = Arc::new(());
            self.sessao_inicio = Arc::new(());
            for l in [&self.leitor, &self.leitor_laya, &self.leitor_corretor]
                .into_iter()
                .chain(self.leitores_inicio.iter())
                .flatten()
            {
                l.esquecer_tudo();
            }
        }
    }

    /// Só nos testes: a tarefa de leitura (se já existe).
    #[cfg(test)]
    pub(crate) fn leitor_para_teste(&self) -> Option<&consulta::Leitor> {
        self.leitor.as_ref()
    }

    /// Só nos testes: as senhas do gerente digitadas no aperto ficam `d` mais velhas, como se o tempo tivesse passado.
    #[cfg(test)]
    pub(crate) fn envelhecer_liberacoes_para_teste(&mut self, d: Duration) {
        for l in self.liberacoes.iter_mut() {
            match l {
                Liberacao::Consulta { ate, .. } | Liberacao::Uma { ate, .. } | Liberacao::Tela { ate, .. } => *ate -= d,
            }
        }
    }
}

/// Só nos testes: as regras de permissão da consulta de fora para quem está
/// conectado agora (`SoSemSenha`).
#[cfg(test)]
pub(crate) fn acesso_da_consulta_para_teste(s: &Servico) -> impl Acesso {
    struct Com(Sessao);
    impl Acesso for Com {
        fn pode_sem_senha(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
            SoSemSenha { sessao: &self.0 }.pode_sem_senha(conn, acao)
        }
        fn pode_ler(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
            SoSemSenha { sessao: &self.0 }.pode_ler(conn, acao)
        }
        fn exigir(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<()> {
            SoSemSenha { sessao: &self.0 }.exigir(conn, acao)
        }
    }
    Com(s.sessao.clone().expect("alguém conectado"))
}

impl Servico {
    fn sessao(&self) -> Resultado<&Sessao> {
        self.sessao.as_ref().ok_or(Erro::SemSessao)
    }

    /// QT-1b: marca como entregues as gravações cuja resposta a tela já recebeu. Um erro aqui só é registrado: o
    /// pior caso é a operação aparecer no aviso de uma queda (o lado seguro). É uma gravação de controle do serviço,
    /// no começo da chamada seguinte e fora do comando (uma vez por gravação): não muda dado da loja, não acontece
    /// depois de um pânico (serviço comprometido) nem no modo seguro, e não vale como gravação de um comando de
    /// leitura (R-04).
    fn entregar(&mut self) {
        if self.por_entregar.is_empty() || self.comprometido || self.banco.em_modo_seguro() {
            return;
        }
        if let Err(e) = crate::operacoes::entregar(&self.banco.conn, &self.por_entregar) {
            crate::registro::anotar(&format!("QT-1b: entrega das operações: {e}"));
        }
        self.por_entregar.clear();
    }

    /// A3: em modo seguro (banco com defeito) as gravações são recusadas
    /// com o motivo antes de começar; e qualquer gravação que escape (o banco
    /// está só para leitura) volta com o mesmo motivo.
    fn guardar_recuo_observado(&mut self) -> Resultado<()> {
        if let Some(observado) = &self.recuo_observado {
            let tx = self.banco.conn.transaction()?;
            crate::cadastros::sem_uso::relogio::guardar_observacao(&tx, observado)?;
            tx.commit()?;
            self.recuo_observado = None;
        }
        Ok(())
    }

    fn executar(&mut self, comando: &str, dados: Value) -> Resultado<Value> {
        if !self.banco.em_modo_seguro() {
            if self.recuo_observado.is_some() && !so_leitura(comando) {
                self.guardar_recuo_observado()?;
            }
            return self.executar_livre(comando, dados);
        }
        if bloqueado_no_modo_seguro(comando) {
            return Err(erro_modo_seguro());
        }
        self.executar_livre(comando, dados).map_err(|e| {
            if crate::banco::erro_de_somente_leitura(&e) {
                erro_modo_seguro()
            } else {
                e
            }
        })
    }

    /// No modo seguro, entrar, sair e a senha do gerente funcionam, mas nada
    /// do que eles gravariam (acesso, tentativas, histórico) é gravado.
    fn gravar_se_der(&self, r: Resultado<()>) -> Resultado<()> {
        match r {
            Err(e) if self.banco.em_modo_seguro() && crate::banco::erro_de_somente_leitura(&e) => Ok(()),
            outro => outro,
        }
    }

    /// Uma edição da busca da pessoa conectada. Não oferece um caminho
    /// alternativo para comandos da loja ou para apagar lembranças.
    pub fn guardar_edicao_busca(&mut self, dados: &str, fim: Box<dyn FnOnce(bool) + Send>) -> bool {
        use crate::recuperacao::lembranca::Pedido;
        if self.comprometido || self.banco.em_modo_seguro() {
            return false;
        }
        let Some(caminho) = self.banco.caminho.clone() else { return false };
        let Ok(mut p) = serde_json::from_str::<Pedido>(dados) else { return false };
        p.estado = crate::recuperacao::sanitizar_estado(&p.estado);
        if !p.tela.starts_with("busca/")
            || p.acesso
            || p.limpar_buscas
            || p.estado_esperado.is_some()
            || p.estado.as_object().is_none_or(|o| o.is_empty())
            || p.geracao_busca.as_deref() != Some(&self.geracao_busca)
        {
            return false;
        }
        let antes = self.quem();
        let ativa = self.atualizar_sessao().is_ok();
        self.se_a_sessao_mudou(antes);
        let Some(pessoa) = self.quem() else { return false };
        if !ativa || p.de.as_deref() != Some(&pessoa) || p.geracao_busca.as_deref() != Some(&self.geracao_busca) {
            return false;
        }
        if self.gravador_buscas.is_none() {
            self.gravador_buscas = fila_busca::Gravador::abrir(caminho, self.banco.dispositivo.clone(), pessoa);
        }
        self.gravador_buscas.as_mut().is_some_and(|g| g.enviar(p, fim))
    }

    fn mudar_geracao_busca(&mut self) {
        self.avisos_conferidos = Default::default();
        self.gravador_buscas.take();
        self.geracao_busca = crate::tempo::novo_id();
    }

    /// 024 T002: quem guarda e lê a lembrança da tela.
    fn da_lembranca(&self) -> crate::recuperacao::lembranca::Atendente<'_> {
        crate::recuperacao::lembranca::Atendente {
            conn: &self.banco.conn,
            dispositivo: &self.banco.dispositivo,
            usuario: self.sessao.as_ref().map(|s| s.usuario_id.as_str()),
            modo_seguro: self.banco.em_modo_seguro(),
        }
    }

    fn esquecer_buscas_na_saida(&self) {
        let Some(s) = &self.sessao else { return };
        let pedido = crate::recuperacao::lembranca::Pedido {
            de: Some(s.usuario_id.clone()),
            limpar_buscas: true,
            ..Default::default()
        };
        if let Err(e) = self.da_lembranca().guardar(&pedido) {
            // Uma falha local não pode impedir o bloqueio da sessão nem a cópia de saída.
            crate::registro::anotar(&format!("recuperação: falha ao limpar as buscas da sessão: {e}"));
        }
    }

    fn executar_livre(&mut self, comando: &str, dados: Value) -> Resultado<Value> {
        // Só com alguém conectado: o que a classe do comando não diz que
        // funciona sem sessão (inclusive um comando desconhecido).
        if !sem_sessao(comando) {
            // 017 (T005): o rascunho de quem perdeu a sessão ainda é guardado, em nome dele.
            if comando == "trabalho_guardar" {
                if let Some(quem) = self.quem_so_guarda()? {
                    return self.executar_conectado(comando, dados, &quem);
                }
            }
            self.sessao()?;
            // O papel pode ter mudado em outro caixa.
            self.atualizar_sessao()?;
            let sessao = self.sessao()?.clone();
            return self.executar_conectado(comando, dados, &sessao);
        }
        match comando {
            // Sem precisar estar conectado.
            "estado" => {
                self.acertar_sessao_depois_de_gravar();
                self.estado()
            }
            "configurar_inicio" => self.configurar_inicio(ler(dados)?),
            "entrar_com_codigo" => self.entrar_com_codigo(&ler(dados)?),
            "inicio_copias" => {
                if usuarios::quantidade(&self.banco.conn)? > 0 {
                    return Ok(json!([]));
                }
                // B5 da R2 da 008: sem o Google Drive na Beta, o pen drive é a recuperação de um computador perdido. A
                // pasta pode vir do seletor do sistema; a lista é só das cópias do Rustinho nela.
                let d: PastaDasCopias = ler(dados).unwrap_or_default();
                let pasta = if d.pasta.trim().is_empty() {
                    backup::pasta_padrao(self.banco.caminho.as_deref())
                } else {
                    crate::arquivos::caminho_local(d.pasta.trim())
                };
                // 010 (T005 P6, F3): só as cópias da Beta (as de antes dela não abrem aqui).
                Ok(json!(backup::listar(&pasta)
                    .into_iter()
                    .filter(|c| !c.antes && backup::da_beta(std::path::Path::new(&c.caminho)))
                    .collect::<Vec<_>>()))
            }
            "inicio_restaurar" => {
                let reparo = self.reparar_registro_na_entrada();
                if !reparo && usuarios::quantidade(&self.banco.conn)? > 0 {
                    return Err(Erro::validacao(
                        "Este computador já tem uma loja configurada. Para restaurar, use Configurações › \
                         Simultaneidade › Backup.",
                    ));
                }
                // B5 da R1 da 008: no meio de entrar numa loja que já existe, primeiro desiste dela (como ao criar
                // uma loja nova).
                if crate::loja::juntando(&self.banco.conn)? {
                    return Err(Erro::validacao(
                        "Este computador começou a entrar numa loja que já existe. Para restaurar a loja, volte e toque \
                         em \"Voltar\" na tela de entrar na loja (isso desfaz a tentativa).",
                    ));
                }
                // B5: depois de muitas senhas erradas seguidas, espera (como na entrada).
                self.esperar_senha_da_copia(true)?;
                let escolhido = gerente_escolhido(&dados);
                let d: Restaurar = ler(dados)?;
                if reparo && (d.senha.is_empty() || escolhido.is_none()) {
                    return Err(Erro::campo("senha", "Escolha um gerente e digite a senha atual dele."));
                }
                let arquivo = std::path::Path::new(&d.arquivo);
                // No reparo, o seletor já entregou o caminho local. Derivar o pai
                // preserva a raiz da unidade e nomes com um '%' literal.
                let pasta = if reparo {
                    arquivo
                        .parent()
                        .filter(|_| arquivo.is_absolute())
                        .ok_or_else(|| Erro::validacao("Escolha uma cópia da loja neste computador."))?
                        .to_path_buf()
                } else if d.pasta.trim().is_empty() {
                    backup::pasta_padrao(self.banco.caminho.as_deref())
                } else {
                    crate::arquivos::caminho_local(d.pasta.trim())
                };
                // Só uma cópia local reconhecida na pasta, sem cópias de segurança da restauração.
                if d.nuvem
                    || !backup::listar(&pasta)
                        .into_iter()
                        .any(|c| !c.antes && std::path::Path::new(&c.caminho) == arquivo)
                {
                    return Err(Erro::validacao("Essa cópia não está na pasta escolhida."));
                }
                let caminho = self.banco.caminho.clone();
                // Nenhuma sessão é concedida. O reparo exige a credencial
                // vigente do gerente local e a raiz conferida da cópia.
                let sem_sessao = |_: &rusqlite::Connection| Err(erro_confirme_com_a_senha("gerente"));
                let conferencia = reparo.then_some(backup::ConferenciaFiscal {
                    escolhas: &d.conferencias,
                    gerente: &sem_sessao,
                    reparo,
                    escolhido: escolhido.as_deref(),
                });
                let r = backup::restaurar_conferindo(
                    &mut self.banco.conn,
                    caminho.as_deref(),
                    &d.arquivo,
                    false,
                    &d.senha,
                    None,
                    conferencia,
                );
                self.contar_senha_da_copia(&r, &d.senha, None, "restaurar uma cópia")?;
                // Como no backup_restaurar: o banco trocado e a restauração pela metade: nada é gravado até reabrir.
                if r.is_err() && caminho.as_deref().is_some_and(crate::banco::restauracao_pela_metade) {
                    self.comprometido = true;
                    self.sessao = None;
                    self.liberacoes.clear();
                }
                let info = r?;
                self.por_entregar.clear();
                match crate::operacoes::abrir_sessao(&self.banco.conn) {
                    Ok(n) => self.abertura = n,
                    Err(e) => crate::registro::anotar(&format!("PEND-30: abertura depois de restaurar: {e}")),
                }
                self.sessao = None;
                Ok(json!(info))
            }
            "usuarios_entrada" => {
                let lista = usuarios::listar(&self.banco.conn, true)?;
                Ok(json!(lista.into_iter().map(|u| json!({ "id": u.id, "nome": u.nome })).collect::<Vec<_>>()))
            }
            "entrar" => self.entrar(ler(dados)?),
            // FALHA-01 (V01a): desistir de entrar numa loja. Sai tudo o que a
            // tentativa deixou; a rede de uma loja configurada não é tocada.
            "sync_desistir_juntar" => {
                let n = crate::juncao::desistir_da_juncao(&mut self.banco.conn)?;
                self.aguardar_fechamento_portas_sync();
                Ok(json!({ "saiu": n }))
            }
            "sync_ler" => self.sync_ler(),
            // T012 (DT-P4-31): o código deste caixa, que o gerente confere ao gerar o
            // convite. Abre a identidade (Argon2 e o cofre do sistema): as telas chamam
            // só pelo caminho demorado (DT-P4-30). Cria a identidade do caixa novo.
            "p4_identidade" => {
                let caminho = self.caminho_p4()?;
                let id = sync::identidade_para_a_tela(&self.banco.conn, &caminho)
                    .map_err(|e| sync::erro_da_identidade(&caminho, e))?;
                Ok(json!(id))
            }
            // T012 (DT-P4-33, D1, A6): o caixa novo (sem usuários) entra na loja pelo
            // convite, sem a senha da rede. Rede e identidade: caminho demorado. Como a
            // junção de antes, a loja passa a ser a do convite (troca o banco).
            "p4_juntar_com_convite" => {
                let d: EntrarComConvite = ler(dados)?;
                let enderecos = enderecos_digitados(&d.enderecos)?;
                let caminho = self.caminho_p4()?;
                sync::juntar_com_convite(&caminho, &d.convite, &enderecos)?;
                self.reiniciar_motor_sync();
                self.sync_ler()
            }
            // Tema local da tela e preferência de movimento reduzido
            // (P6 / MG-D1: "sistema" | "ligado" | "desligado"): valem só para este aparelho
            // (não vão para os outros caixas nem vêm do backup).
            "aparencia_salvar" => {
                let d: Aparencia = ler(dados)?;
                let tem_tema = d.tema.is_some() || d.escuro.is_some();
                let tem_mov = d.movimento_reduzido.is_some();
                if !tem_tema && !tem_mov {
                    return Err(Erro::validacao("Escolha um tema ou a preferência de movimento."));
                }
                let tema = if tem_tema { d.tema()? } else { tema_da_tela(&self.banco.conn)? };
                let movimento = if tem_mov { d.movimento()? } else { movimento_reduzido_da_tela(&self.banco.conn)? };
                let tx = self.banco.conn.unchecked_transaction()?;
                if tem_tema {
                    gravar_tema_da_tela(&tx, tema)?;
                }
                if tem_mov {
                    config::gravar(&tx, "movimento_reduzido", movimento)?;
                }
                tx.commit()?;
                Ok(json!({ "tema": tema, "escuro": tema_escuro(tema), "movimentoReduzido": movimento }))
            }
            "lembranca_guardar" => {
                let p: crate::recuperacao::lembranca::Pedido = ler(dados)?;
                let busca = p.tela.trim().starts_with("busca/");
                let apaga = p.limpar_buscas
                    || (busca
                        && crate::recuperacao::sanitizar_estado(&p.estado).as_object().is_none_or(|o| o.is_empty()));
                if (apaga && p.geracao_busca.is_none())
                    || p.geracao_busca.as_ref().is_some_and(|g| g != &self.geracao_busca)
                {
                    return Ok(json!({"guardado":false,"superada":true}));
                }
                if (busca || p.limpar_buscas)
                    && self.gravador_buscas.as_ref().is_some_and(|g| !g.aguardar(std::time::Duration::from_millis(10)))
                {
                    // A visita repete a limpeza com a mesma geração. Nenhuma escrita
                    // antiga pode chegar depois da limpeza.
                    return Err(Erro::validacao("Ainda estou guardando a busca."));
                }
                self.da_lembranca().guardar(&p)
            }
            "lembranca_ler" => {
                let p: crate::recuperacao::lembranca::Pedido = ler(dados)?;
                let pendente = self.gravador_buscas.as_ref().and_then(|g| g.pendente(&p.tela));
                let mut r = self.da_lembranca().ler(&p)?;
                if !p.acesso && p.tela.trim().starts_with("busca/") && r["de"].is_string() {
                    r["geracaoBusca"] = json!(self.geracao_busca);
                    if let Some(edicao) = pendente.filter(|e| {
                        e.de.as_deref() == r["de"].as_str() && e.geracao_busca.as_ref() == Some(&self.geracao_busca)
                    }) {
                        r["estado"] = edicao.estado.clone();
                        r["pendente"] = json!(true);
                    }
                }
                Ok(r)
            }
            // Câmera do celular como leitor de código de barras.
            // F03 (dev.3.3, 2.3): o quadro fica num lugar só, o do núcleo;
            // outro caminho mandado pela tela é recusado e nada é apagado.
            "codigo_caminho_foto" => Ok(json!({ "caminho": self.foto_da_camera().display().to_string() })),
            "codigo_ler_foto" => {
                let d: FotoDaCamera = ler(dados)?;
                let foto = self.foto_da_camera();
                if !d.caminho.is_empty() && Path::new(&arquivos::caminho_local(&d.caminho)) != foto {
                    return Err(Erro::validacao("A foto da câmera fica num lugar só, e não é esse."));
                }
                Ok(json!({ "codigo": codigo::ler_foto(&foto)?.unwrap_or_default() }))
            }
            // Backup automático e ao fechar: rodam mesmo sem ninguém conectado.
            "backup_automatico" => {
                // 0.9.20: a tela chama de cinco em cinco minutos, com ou sem alguém conectado.
                self.conferir_contas_paradas();
                if let Some(c) = &self.banco.caminho {
                    if usuarios::quantidade(&self.banco.conn)? > 0 {
                        backup::automatico(c.clone());
                    }
                }
                Ok(Value::Null)
            }
            "backup_cofre" => {
                // B5 da R3 (DRV-BETA): sem o Drive nesta versão, o temporizador da tela não faz nada.
                if !backup::drive_disponivel() {
                    return Ok(Value::Null);
                }
                if let Some(c) = &self.banco.caminho {
                    if usuarios::quantidade(&self.banco.conn)? > 0 {
                        backup::cofre_automatico(c.clone());
                    }
                }
                Ok(Value::Null)
            }
            "backup_ao_fechar" => {
                // Se a cópia falhar, a pessoa pode desistir de fechar. Até a resposta
                // manter as duas sessões abertas e a última busca recuperável.
                let feito = match &self.banco.caminho {
                    Some(c) if usuarios::quantidade(&self.banco.conn)? > 0 => {
                        backup::ao_fechar_sessao(c, self.sessao.as_ref().map(|s| s.usuario_id.as_str()))?
                    }
                    _ => false,
                };
                self.esquecer_buscas_na_saida();
                // QT-1b: só marcar o encerramento limpo depois da resposta da cópia.
                if !self.banco.em_modo_seguro() {
                    if self.abertura > 0 {
                        if let Err(e) = crate::operacoes::fechar_sessao(&self.banco.conn, self.abertura) {
                            crate::registro::anotar(&format!("QT-1b: encerramento limpo: {e}"));
                        }
                    }
                    if let Err(e) = crate::recuperacao::encerrar_sessao(&self.banco.conn, &self.banco.dispositivo) {
                        crate::registro::anotar(&format!("recuperação: encerramento limpo da sessão: {e}"));
                    }
                }
                Ok(json!({ "feito": feito }))
            }
            "sair" => {
                self.esquecer_buscas_na_saida();
                self.liberacoes.clear();
                // Parecer 113, M-3 (T023): o código de recuperação não fica para quem entrar depois.
                self.codigo_a_mostrar = None;
                if let Some(s) = self.sessao.take() {
                    let _ = self
                        .gravar_se_der(crate::recuperacao::encerrar_sessao(&self.banco.conn, &self.banco.dispositivo));
                    self.gravar_se_der(auditoria::registrar(
                        &self.banco.conn,
                        &self.banco.dispositivo,
                        Some(&s.usuario_id),
                        "sair",
                        "usuario",
                        &s.usuario_id,
                        &[],
                    ))?;
                }
                Ok(Value::Null)
            }
            "trabalho_fechamento_avaliar" => {
                let d: crate::recuperacao::AvaliarFechamentoEntrada = ler(dados)?;
                Ok(json!(crate::recuperacao::avaliar_fechamento(&self.banco.conn, &d)?))
            }
            "numero_formatar" => {
                let d: Formatar = ler(dados)?;
                Ok(json!({ "texto": formatar(&d.tipo, &d.texto) }))
            }
            "numero_somar" => {
                let d: Somar = ler(dados)?;
                Ok(json!({ "texto": somar_textos(&d.tipo, &d.somar, &d.subtrair)? }))
            }
            "crediario_exemplo" => {
                let d: ExemploAtraso = ler(dados)?;
                let valor = numeros::ler_dinheiro(&d.valor).map_err(|m| Erro::campo("valor", m))?.unwrap_or(0);
                let (extra, total, dentro) = receber::exemplo_atraso(&d.multa, &d.juros, &d.carencia, valor, d.dias)?;
                Ok(json!({
                    "valor": numeros::escrever_dinheiro(valor),
                    "extra": numeros::escrever_dinheiro(extra),
                    "total": numeros::escrever_dinheiro(total),
                    "dentroDaTolerancia": dentro,
                }))
            }
            "preco_calcular" => {
                let d: PrecoCalculo = ler(dados)?;
                let (lucro, preco) = produtos::calcular_preco(&d.custo, &d.lucro, &d.preco, &d.de);
                Ok(json!({ "lucro": lucro, "preco": preco }))
            }
            _ => Err(Erro::Interno(format!("comando desconhecido: {comando}"))),
        }
    }

    /// F03: o arquivo do quadro da câmera, na pasta privada (a do banco).
    fn foto_da_camera(&self) -> std::path::PathBuf {
        let privada = self.banco.caminho.as_deref().and_then(Path::parent).map(Path::to_path_buf);
        codigo::caminho_da_foto(&privada.unwrap_or_else(std::env::temp_dir))
    }

    /// Pode fazer esta ação do gerente sem senha? (é gerente, ou a loja
    /// liberou a ação para todos na pílula Gerente.)
    fn pode_sem_senha(&self, acao: &str, sessao: &Sessao) -> Resultado<bool> {
        pode_sem_senha(&self.banco.conn, acao, sessao)
    }

    /// As permissões desta chamada (as senhas do gerente digitadas e o
    /// comando em curso) e o banco, para as perguntas de permissão.
    fn permissoes<'a>(&'a mut self, sessao: &'a Sessao) -> (Permissoes<'a>, &'a rusqlite::Connection) {
        let p = Permissoes {
            liberacoes: &mut self.liberacoes,
            deixou_de_ser_gerente: &mut self.deixou_de_ser_gerente,
            chamada: self.chamada.as_ref(),
            sessao,
        };
        (p, &self.banco.conn)
    }

    fn acesso_do_impresso(&mut self, tipo: &str, sessao: &Sessao, renovar: bool) -> Resultado<bool> {
        if tipo == "cartao_recuperacao" {
            let Some(conta) = self.conta_do_codigo else { return Ok(false) };
            return Ok(self.codigo_a_mostrar.is_none()
                && self.conta_do_codigo == sessao.conta
                && self.versao_cartao.is_some()
                && self.versao_cartao == codigo_da_conta::versao_do_cartao(&self.banco.conn, &conta)?
                && sessao.gerente_vigente(&self.banco.conn)?);
        }
        let (mut p, conn) = self.permissoes(sessao);
        match tipo {
            "dre" => Ok(p.pode_consultar(conn, "resultados", renovar)? && self.impressao_revelada("resultados")?),
            "caixa" => Ok(p.pode_consultar(conn, "caixa_comissoes", renovar)? && self.impressao_revelada("comissao")?),
            "lista_compra" => Ok(self.ve_custos(sessao)? && self.impressao_revelada("resultados")?),
            _ => Ok(true),
        }
    }

    fn sessao_da_impressao(&mut self, tipo: &str) -> Resultado<SessaoDaImpressao> {
        if self.comprometido && !pode_depois_de_erro("impressao") {
            return Err(Erro::validacao(TEXTO_COMPROMETIDO));
        }
        if self.banco.em_modo_seguro() && bloqueado_no_modo_seguro("impressao") {
            return Err(erro_modo_seguro());
        }
        self.atualizar_sessao()?;
        let sessao = self.sessao()?.clone();
        let acesso = self.acesso_do_impresso(tipo, &sessao, true)?;
        if tipo == "cartao_recuperacao" && !acesso {
            return Err(Erro::validacao("Este cartão não está mais aberto para este gerente."));
        }
        Ok(SessaoDaImpressao {
            identidade: self.identidade_sessao.clone(),
            olho: self.vinculo_do_olho(tipo),
            ver_comissoes: tipo == "caixa" && self.impressao_revelada("comissao")?,
            versao_cartao: self.versao_cartao,
            tipo: tipo.to_owned(),
            gerente: sessao.gerente,
            acesso,
        })
    }

    /// Valida o cartão já entregue, sem reler o código ou gerar um PDF.
    pub fn sessao_do_cartao(&mut self) -> Resultado<SessaoDaImpressao> {
        self.sessao_da_impressao("cartao_recuperacao")
    }

    /// A tela precisa devolver o mesmo cartão, inclusive QR, loja, caixa e instante.
    pub fn sessao_do_cartao_para(&mut self, dados: &str) -> Resultado<SessaoDaImpressao> {
        let recusa = || Erro::validacao("O cartão mudou. Confira o código que está na tela.");
        let cartao: DadosDoCartao = serde_json::from_str(dados).map_err(|_| recusa())?;
        if self.conteudo_cartao != Some(cartao.resumo()) {
            return Err(recusa());
        }
        self.sessao_do_cartao()
    }

    /// SER-05. A consulta leva a mesma permissão que será conferida na entrega.
    /// Cada pedido tem seu canal. A saída e a troca de banco invalidam os canais.
    pub fn consultar_impressao(
        &mut self,
        tipo: &str,
        id: &str,
        responder: consulta::Responder,
    ) -> Resultado<SessaoDaImpressao> {
        let vinculo = self.sessao_da_impressao(tipo)?;
        let usuario = self.sessao()?.usuario_id.clone();
        let d = Impressao { tipo: tipo.to_owned(), id: id.to_owned() };
        let acesso = vinculo.acesso;
        let ver_comissoes = vinculo.ver_comissoes;
        let Some(caminho) = self.banco.caminho.clone() else {
            responder(
                envelope("impressao", montar_impresso(&self.banco.conn, None, &usuario, d, acesso, ver_comissoes))
                    .to_string(),
            );
            return Ok(vinculo);
        };
        let leitor = self.leitor.get_or_insert_with(|| consulta::Leitor::novo(caminho.clone()));
        let trabalho = Box::new(move |conn: &mut rusqlite::Connection| {
            let r = montar_impresso(conn, Some(&caminho), &usuario, d, acesso, ver_comissoes);
            envelope("impressao", r).to_string()
        });
        leitor.pedir(&format!("impressao:{}", crate::tempo::novo_id()), trabalho, responder);
        Ok(vinculo)
    }

    pub fn impressao_vigente(&mut self, pedido: &SessaoDaImpressao) -> bool {
        if !Arc::ptr_eq(&self.identidade_sessao, &pedido.identidade) || self.atualizar_sessao().is_err() {
            return false;
        }
        let Some(sessao) = self.sessao.clone() else { return false };
        sessao.gerente == pedido.gerente
            && (!pedido.ver_comissoes || self.impressao_revelada("comissao").unwrap_or(false))
            && pedido.olho.as_ref().is_none_or(|origem| {
                self.vinculo_do_olho(&pedido.tipo).is_some_and(|atual| Arc::ptr_eq(origem, &atual))
            })
            && (pedido.tipo != "cartao_recuperacao" || self.versao_cartao == pedido.versao_cartao)
            && self.acesso_do_impresso(&pedido.tipo, &sessao, false).is_ok_and(|atual| atual == pedido.acesso)
    }

    /// Veja `Permissoes::pode_ler`.
    fn pode_ler(&mut self, acao: &str, sessao: &Sessao) -> Resultado<bool> {
        let (mut p, conn) = self.permissoes(sessao);
        p.pode_ler(conn, acao)
    }

    /// Veja `Permissoes::liberada_esta_chamada`.
    fn liberada_esta_chamada(&mut self, sessao: &Sessao) -> bool {
        self.permissoes(sessao).0.liberada_esta_chamada()
    }

    /// A atualização automática de uma consulta não é atividade da pessoa.
    fn exigir(&mut self, acao: &str, sessao: &Sessao, renovar: bool) -> Resultado<()> {
        let (mut p, conn) = self.permissoes(sessao);
        p.exigir_para_chamada(conn, acao, renovar)
    }

    /// Veja `Permissoes::exigir_senha`.
    fn exigir_senha(&mut self, acao: &str, sessao: &Sessao) -> Resultado<()> {
        let (mut p, conn) = self.permissoes(sessao);
        p.exigir_senha(conn, acao)
    }

    /// Roda o comando. Se deu certo, a senha do gerente digitada para ele
    /// (mesmos dados) acaba: não fica aberta para outra coisa (D-09).
    fn executar_conectado(&mut self, comando: &str, dados: Value, sessao: &Sessao) -> Resultado<Value> {
        let resumo = resumo_da_chamada(comando, &dados);
        // A operação: a chave que a tela mandou (duplo clique, repetição depois de um erro, de um reinício).
        let operacao = match dados["chaveOperacao"].as_str().map(str::trim) {
            Some(k) if !k.is_empty() && NAO_REPETIR.contains(&comando) => {
                let mut op = crate::operacoes::identificar(comando, k, &sessao.usuario_id, &dados);
                op.abertura = self.abertura;
                Some(op)
            }
            _ => None,
        };
        // FALHA-04: todas as telas mandam a chave nestes comandos; sem ela
        // não dá para saber se é a mesma operação de novo, então nada é gravado.
        if operacao.is_none() && NAO_REPETIR.contains(&comando) {
            return Err(Erro::campo(
                "chave",
                "Operação sem identificação (chave da operação): nada foi gravado. Feche e abra a tela e tente de novo.",
            ));
        }
        if let Some(op) = &operacao {
            if EXCECOES_R0.contains(&comando) {
                if self.feitas.contains(&op.chave) {
                    return Err(Erro::campo(
                        "repetida",
                        "Esta operação já foi feita (clique repetido): nada foi gravado de novo.",
                    ));
                }
            } else {
                // R0 (QT-1): quem decide é o banco, que sobrevive a um reinício.
                match crate::operacoes::consultar(&self.banco.conn, op)? {
                    // F-09 (revisão): com senha no pedido, a senha não entra no resumo; "a mesma operação" poderia ser
                    // outra senha. Recusa em vez de responder "ok" sem trocar.
                    crate::operacoes::Anterior::Mesma(_) if op.tem_senha => {
                        return Err(Erro::campo("chave", TEXTO_CHAVE_REUSADA))
                    }
                    crate::operacoes::Anterior::Mesma(mut resultado) => {
                        if matches!(comando, "produto_salvar" | "produto_variacao_criar" | "estoque_ajustar")
                            && !self.pode_sem_senha("custos_ficha", sessao)?
                        {
                            produtos::restringir_ficha_guardada(&mut resultado);
                        }
                        if comando == "caixa_fechar" && !self.pode_ler("caixa_comissoes", sessao)? {
                            let id = resultado["sessao"]["id"]
                                .as_str()
                                .ok_or_else(|| Erro::validacao("Consulte o fechamento no Caixa."))?;
                            resultado["movimentos"] =
                                json!(caixa::resumo_de(&self.banco.conn, id, Some(&sessao.usuario_id))?.movimentos);
                        }
                        // O recibo inclui a ficha inteira. Uma chave anterior não dá acesso a ela.
                        if comando == "pagar_pagar" {
                            if !self.pode_ler("financeiro", sessao)? {
                                return Err(erro_so_do_gerente("financeiro"));
                            }
                            let apenas =
                                (!self.pode_ler("financeiro_comissoes", sessao)?).then_some(sessao.usuario_id.as_str());
                            let conta =
                                dados["contaId"].as_str().ok_or_else(|| Erro::campo("contaId", "Escolha a conta."))?;
                            crate::pagar::conferir_comissao(&self.banco.conn, conta, apenas)?;
                        }
                        self.repetida = true;
                        self.por_entregar.push(op.chave);
                        // Operações de antes da pílula guardavam a lista da equipe.
                        if comando == "comissao_fechar" {
                            return Ok(json!({"fechado":true}));
                        }
                        if comando == "usuario_salvar" && resultado.is_object() {
                            resultado["comissao"] = Value::Null;
                        }
                        return Ok(resultado);
                    }
                    crate::operacoes::Anterior::Outra => return Err(Erro::campo("chave", TEXTO_CHAVE_REUSADA)),
                    crate::operacoes::Anterior::Nenhuma => {}
                }
            }
        }
        let chave_tela = dados["chaveTela"].as_str().unwrap_or("").trim().to_string();
        self.chamada = Some((comando.to_string(), resumo, chave_tela));
        self.operacao_atual = operacao.clone();
        // QT-1b: a operação fica "em curso" antes de começar (sai na transação que a grava).
        let em_curso = operacao.as_ref().filter(|_| !EXCECOES_R0.contains(&comando));
        if let Some(op) = em_curso {
            crate::operacoes::iniciar(&self.banco.conn, op)?;
        }
        let r = self.executar_comando(comando, dados, sessao);
        self.chamada = None;
        self.operacao_atual = None;
        if let (Some(op), Err(_)) = (em_curso, &r) {
            // Falhou de forma limpa (nada gravado): não é "não concluída".
            if let Err(e) = crate::operacoes::desistir(&self.banco.conn, op) {
                crate::registro::anotar(&format!("QT-1b: {comando}: não tirei a operação em curso: {e}"));
            }
        }
        if let (Some(op), Ok(resposta)) = (&operacao, &r) {
            // T059-R9: quando `compra_importar` só devolveu conflitos de outro CNPJ ou erros
            // (nenhuma compra, peça ou pendência gravada), nada foi gravado no banco; remove a
            // marca "em curso" e não persiste o payload de conflitos em `operacao_feita`.
            let compra_sem_gravacao = comando == "compra_importar"
                && resposta["compras"].as_array().is_some_and(Vec::is_empty)
                && resposta["pecasCadastradas"].as_i64().unwrap_or(0) == 0
                && resposta["pendenciasIdentificacao"].as_i64().unwrap_or(0) == 0;
            let apenas_aviso = comando == "codigo_de_recuperacao_gerar" && resposta.get("previa").is_some();
            // Nada faltava (o dado chegou de outro caixa): a mesma chave confere de novo, e o aviso da queda não diz que
            // esta pessoa gravou os dados da loja.
            let nada_faltava =
                comando == "loja_documentos_salvar" && resposta["gravados"].as_array().is_some_and(Vec::is_empty);
            if compra_sem_gravacao || apenas_aviso || nada_faltava {
                if let Err(e) = crate::operacoes::desistir(&self.banco.conn, op) {
                    crate::registro::anotar(&format!("T059-R9: {comando}: não tirei a operação em curso: {e}"));
                }
            } else if EXCECOES_R0.contains(&comando) {
                self.feitas.push_back(op.chave);
                while self.feitas.len() > CHAVES_GUARDADAS {
                    self.feitas.pop_front();
                }
            } else if let Ok(false) = crate::operacoes::marcada(&self.banco.conn, op).inspect(|_| {
                // QT-1b (F-02): a resposta desta gravação vai para a tela agora; na próxima chamada, entregue.
                self.por_entregar.push(op.chave);
            }) {
                // Rede de segurança: o atendente não marcou na própria transação (o teste gerado da lista
                // não deixa isso chegar a uma versão). Marca agora, fora da transação, e registra.
                crate::registro::anotar(&format!(
                    "R0: {comando} não marcou a operação na própria transação; marcada depois"
                ));
                let mut marcar = || -> Resultado<()> {
                    let tx = self.banco.conn.transaction()?;
                    crate::operacoes::marcar(&tx, op, resposta)?;
                    tx.commit()?;
                    Ok(())
                };
                if let Err(e) = marcar() {
                    crate::registro::anotar(&format!("R0: {comando}: não foi possível marcar depois: {e}"));
                }
            }
        }
        // A prévia perdeu a validade. Mesmo se os valores voltarem aos anteriores,
        // a confirmação do gerente já não corresponde à conferência na tela.
        if r.is_ok()
            || matches!(&r, Err(Erro::Validacao { campo, .. })
            if matches!(campo.as_deref(), Some("totalConferido" | "estoqueConferido")))
        {
            self.liberacoes.retain(|l| {
                !matches!(l, Liberacao::Uma { usuario_id, comando: c, resumo: d, .. }
                    if usuario_id == &sessao.usuario_id && c == comando && *d == resumo)
            });
        }
        r
    }

    // A consulta da equipe e a senha para um acerto podem ser de gerentes
    // diferentes. As duas precisam continuar válidas depois da espera pela escrita.
    fn reservar_conflito(
        &mut self,
        sessao: &Sessao,
    ) -> Resultado<(rusqlite::Transaction<'_>, Option<AutorDaLiberacao>, bool)> {
        #[cfg(test)]
        antes_de_reservar_conflito(&self.banco.conn);
        let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let mut acesso = Permissoes {
            liberacoes: &mut self.liberacoes,
            deixou_de_ser_gerente: &mut self.deixou_de_ser_gerente,
            chamada: self.chamada.as_ref(),
            sessao,
        };
        let so_minha = acesso.limitar_historico(&tx)?;
        let autor = acesso.autor_da_chamada().cloned();
        Ok((tx, autor, so_minha))
    }

    // A gravação já foi confirmada. Se a sessão acabou enquanto a lista
    // era atualizada, não exponha os avisos nem sugira repetir a operação.
    fn conflitos_apos_gravar(&mut self, sessao: &Sessao, protegida: Option<Value>) -> Resultado<Value> {
        #[cfg(test)]
        if let Some(f) = ANTES_DE_RELER_CONFLITOS.with(|f| f.take()) {
            f(&self.banco.conn);
        }
        let resposta = if let Some(lista) = protegida {
            let (acesso, conn) = self.permissoes(sessao);
            acesso.conferir_sessao_ativa(conn).map(|_| lista)
        } else {
            self.conflitos_da_tela(sessao)
        };
        match resposta {
            Err(Erro::Validacao { campo: Some(campo), .. }) if campo == "sessao" => Ok(json!([])),
            outra => outra,
        }
    }

    fn conflitos_da_tela(&mut self, sessao: &Sessao) -> Resultado<Value> {
        // A resposta pode ser lida depois de outra sincronização. Conferir
        // a liberação e montar a lista na mesma leitura do banco.
        let (mut acesso, conn) = self.permissoes(sessao);
        let tx = rusqlite::Transaction::new_unchecked(conn, rusqlite::TransactionBehavior::Deferred)?;
        let apenas = acesso.limitar_historico(&tx)?.then_some(sessao.usuario_id.as_str());
        let mut lista = sync::conflitos_para(&tx, apenas)?;
        let gerente = sessao.gerente_vigente(&tx)?;
        for c in &mut lista {
            if c.resolvido.is_empty() || !c.desfazer.is_empty() {
                c.pede_senha = match conferir_permissao_do_aviso(&tx, c.id, &c.tabela, &c.tipo, gerente, &c.desfazer) {
                    Ok(()) => false,
                    Err(e) if matches!(e.nome_do_campo(), Some("gerente" | "precos")) => true,
                    Err(e) => return Err(e),
                };
            }
        }
        if !acesso.pode_sem_senha(&tx, "resultados")? || (sessao.gerente && !gerente) {
            for c in &mut lista {
                c.campos.retain(|campo| {
                    !campo["campo"].as_str().is_some_and(|chave| chave.contains("custo") || chave.contains("lucro"))
                });
            }
        }
        tx.commit()?;
        Ok(json!(lista))
    }

    fn executar_comando(&mut self, comando: &str, dados: Value, sessao: &Sessao) -> Resultado<Value> {
        let disp = self.banco.dispositivo.clone();
        // Se o registro local falhou, a conferência da senha atual só é
        // possível com a raiz validada da cópia. Não liberar nenhuma tela.
        let reparo = comando == "backup_restaurar"
            && crate::troca::protocolo4::guardado::raiz(&self.banco.conn)
                .is_err_and(|e| crate::troca::protocolo4::guardado::e_registro_ilegivel(&e));
        // A permissão vem da classe do comando; sem classe, não roda.
        match classe(comando) {
            Some(c) => {
                if let Some(acao) = c.acao() {
                    // Parecer 116, M-2 (T023): estes comandos abrem a ação de gerente com a senha do próprio pedido
                    // (`abrir_acao_de_gerente`, a senha conferida pela conta). Com a sessão de um operador numa loja
                    // da Beta, a senha do pedido é a autenticação: o `exigir` não barra antes ("Peça para o gerente
                    // digitar a senha" depois de a pessoa já ter digitado). Sem senha, o pedido é recusado aqui.
                    if reparo
                        || !sessao.gerente
                            && SENHA_NO_PEDIDO.contains(&comando)
                            && crate::troca::protocolo4::guardado::raiz(&self.banco.conn)?.is_some()
                    {
                        if dados.get("senha").and_then(Value::as_str).is_none_or(str::is_empty) {
                            return Err(Erro::campo("senha", TEXTO_DIGITE_A_SENHA_DO_GERENTE));
                        }
                    } else {
                        let automatica = (matches!(c, Classe::ConsultaDoGerente("financeiro"))
                            || comando == "backup_ler")
                            && dados.get("semRenovar").and_then(Value::as_bool) == Some(true);
                        if let Err(e) = self.exigir(acao, sessao, !automatica) {
                            if comando == "backup_restaurar" {
                                if let Ok(d) = serde_json::from_value::<Restaurar>(dados) {
                                    return Err(crate::nota_fiscal::conferencia::pedir_confirmacao(&d.conferencias, e));
                                }
                            }
                            return Err(e);
                        }
                    }
                }
            }
            // Só nos testes: o defeito de propósito (C-15) não tem classe.
            None if cfg!(test) && comando == "__teste_panico" => {}
            None => return Err(Erro::Interno(format!("comando desconhecido: {comando}"))),
        }
        // Os comandos dos domínios: a função da tabela do domínio.
        if let Some(c) = do_dominio(comando) {
            let inicio = (comando == "busca_universal").then(|| self.acesso_do_inicio(sessao));
            let financeiro_visivel = (comando == "pagar_painel"
                || comando == "cheques_painel"
                || (comando == "pessoas_buscar" && dados["origem"] == "financeiro"))
                && self.financeiro_visivel()?;
            let modo_seguro = self.banco.em_modo_seguro();
            let mut acesso = Permissoes {
                liberacoes: &mut self.liberacoes,
                deixou_de_ser_gerente: &mut self.deixou_de_ser_gerente,
                chamada: self.chamada.as_ref(),
                sessao,
            };
            let mut pedido = Pedido::novo(
                &mut self.banco.conn,
                &disp,
                &sessao.usuario_id,
                sessao.gerente,
                modo_seguro,
                self.banco.defeito.as_deref(),
                &mut acesso,
            )
            .com_operacao(self.operacao_atual.clone());
            pedido.financeiro_visivel = financeiro_visivel;
            if let Some(a) = inicio {
                return a.executar(sessao, c, &mut pedido, dados);
            }
            if comando == "aviso_dispensar" && dados.get("conferencia").is_some() {
                return self.avisos_conferidos.dispensar(&mut pedido, dados);
            }
            let tentar_troca =
                comando == "aviso_resolver" && matches!(dados["id"].as_str(), Some("troca_parada" | "troca_tentando"));
            let r = match (comando, self.aperto_verificado.take()) {
                ("fiscal_ligar", Some(v)) => fiscal_porta::comandos::fiscal_ligar_com(&mut pedido, dados, Some(v)),
                ("fiscal_ambiente_trocar", Some(v)) => {
                    nota_fiscal::comandos::fiscal_ambiente_trocar_com(&mut pedido, dados, Some(v))
                }
                _ => (c.funcao)(&mut pedido, dados),
            };
            if self.recuo_observado.is_none() {
                self.recuo_observado = pedido.recuo_observado;
            }
            if tentar_troca && r.is_ok() {
                self.reiniciar_motor_sync();
            }
            return r;
        }
        match comando {
            // ---- Gerente ----
            // Pode sem senha? Com "consulta", vale também a senha digitada
            // para consultar a tela desta ação.
            "permissao" => {
                let d: Acao = ler(dados)?;
                let pode = if d.consulta {
                    let (mut permissoes, conn) = self.permissoes(sessao);
                    permissoes.pode_consultar(conn, &d.acao, !d.sem_renovar)?
                } else {
                    self.pode_sem_senha(&d.acao, sessao)?
                };
                Ok(json!({ "pode": pode, "gerente": sessao.gerente }))
            }
            "olho_privacidade" => self.estado_do_olho(sessao, ler(dados)?),
            "gerente_liberar" => {
                let d: SenhaGerente = ler(dados)?;
                let so_olho = d.acao == "olho";
                if so_olho
                    && (!d.tela.is_empty()
                        || !d.comando.is_empty()
                        || !d.acoes.is_empty()
                        || d.dados.is_some()
                        || !self.mesma_abertura(d.olho, sessao))
                {
                    return Err(Erro::validacao("Abra o olho para mostrar os dados protegidos."));
                }
                // Para uma gravação (o comando e os dados exatos) ou para
                // consultar a tela de uma ação.
                // DP-52 (b): a tela do gerente, com a chave que ela sorteou.
                let tela = if d.tela.trim().is_empty() {
                    None
                } else {
                    let Some((tela, _)) = tela_do_gerente(&d.tela) else {
                        return Err(Erro::validacao("Diga para que é a senha do gerente."));
                    };
                    if d.chave.trim().chars().count() < 16 {
                        return Err(Erro::validacao("A tela não mandou a chave dela. Feche e abra a tela de novo."));
                    }
                    Some((tela, d.chave.trim().to_string()))
                };
                let pedido = if tela.is_some() || so_olho {
                    Ok(Vec::new())
                } else if !d.comando.trim().is_empty() {
                    if !comando_do_gerente(&d.comando) {
                        return Err(Erro::validacao("Diga para que é a senha do gerente."));
                    }
                    let dados = d.dados.clone().unwrap_or_else(|| json!({}));
                    Err((d.comando.clone(), resumo_da_chamada(&d.comando, &dados)))
                } else if !d.acoes.is_empty() {
                    // Simultaneidade (0.9.15): uma senha abre a consulta das
                    // partes que ficam juntas ali (só leitura; cada gravação
                    // continua pedindo a senha para ela).
                    let mut lista: Vec<&'static str> = Vec::new();
                    for a in &d.acoes {
                        let a = acao_de_consulta(a)?;
                        if !lista.contains(&a) {
                            lista.push(a);
                        }
                    }
                    Ok(lista)
                } else {
                    Ok(vec![acao_de_consulta(&d.acao)?])
                };
                self.esperar_se_errou("gerente")?;
                // 010 (T019; §10.2): o aperto pelo cadeado (fora de transação), com o lembrado.
                let prova = VerificacaoDoAperto::da_chamada(self.aperto_verificado.take(), &self.banco.conn, &d.senha)?;
                match prova.atual(&self.banco.conn)? {
                    Some(ap) => {
                        let reserva = if !self.banco.em_modo_seguro() {
                            Some(rusqlite::Transaction::new_unchecked(
                                &self.banco.conn,
                                rusqlite::TransactionBehavior::Immediate,
                            )?)
                        } else {
                            None
                        };
                        prova.aplicar(&self.banco.conn)?;
                        if !usuarios::buscar(&self.banco.conn, &sessao.usuario_id)?.ativo {
                            return Err(sessao_que_acabou(&self.banco.conn, &sessao.usuario_id, self.saida_esperava));
                        }
                        let g = ap.usuario;
                        let autor =
                            AutorDaLiberacao { id: g.id.clone(), conta: ap.conta, prova: Some(Arc::new(prova)) };
                        let visual = (d.olho > 0 && tela.is_none() && pedido.is_ok()).then(|| autor.clone());
                        let mut liberacoes = self.liberacoes.clone();
                        let pela_conta = ap
                            .conta
                            .map(|c| format!(" (conta {})", crate::troca::protocolo4::hex_curto(&c)))
                            .unwrap_or_default();
                        self.gravar_se_der(usuarios::limpar_falhas(&self.banco.conn, "gerente"))?;
                        let usuario_id = sessao.usuario_id.clone();
                        let o_que = match &pedido {
                            Ok(_) if so_olho => "mostrar os dados protegidos enquanto houver uso".to_owned(),
                            Ok(_) if tela.is_some() => {
                                let (tela, chave) = tela.clone().unwrap_or_default();
                                liberacoes.retain(|l| {
                                    !matches!(l, Liberacao::Tela { tela: t, usuario_id: u, .. }
                                        if *t == tela && *u == usuario_id)
                                });
                                liberacoes.push(Liberacao::Tela {
                                    autor,
                                    usuario_id: usuario_id.clone(),
                                    tela,
                                    chave,
                                    ate: Instant::now() + LIBERACAO,
                                });
                                format!("{} (nesta tela, até fechar)", nome_da_tela(tela))
                            }
                            Ok(acoes) => {
                                for &acao in acoes.iter() {
                                    liberacoes.retain(|l| {
                                        !matches!(l, Liberacao::Consulta { acao: a, usuario_id: u, .. }
                                            if *a == acao && *u == usuario_id)
                                    });
                                    liberacoes.push(Liberacao::Consulta {
                                        vigencia: Arc::new(()),
                                        autor: autor.clone(),
                                        usuario_id: usuario_id.clone(),
                                        acao,
                                        ate: Instant::now() + LIBERACAO,
                                    });
                                }
                                let nomes: Vec<String> = acoes.iter().map(|a| nome_da_acao(a)).collect();
                                format!("consultar {} (só leitura, nesta tela)", nomes.join("; "))
                            }
                            Err((comando, resumo)) => {
                                liberacoes.retain(|l| {
                                    !matches!(l, Liberacao::Uma { comando: c, usuario_id: u, .. }
                                        if c == comando && *u == usuario_id)
                                });
                                liberacoes.push(Liberacao::Uma {
                                    autor,
                                    usuario_id,
                                    comando: comando.clone(),
                                    resumo: *resumo,
                                    ate: Instant::now() + LIBERACAO_CURTA,
                                });
                                format!("{} (uma vez, com estes dados)", nome_da_liberacao(comando))
                            }
                        };
                        self.gravar_se_der(auditoria::registrar(
                            &self.banco.conn,
                            &disp,
                            Some(&sessao.usuario_id),
                            "gerente.liberar",
                            "usuario",
                            &g.id,
                            &[format!("{}{pela_conta} liberou para {}: {o_que}", g.nome, sessao.nome)],
                        ))?;
                        reserva.map(|tx| tx.commit()).transpose()?;
                        self.liberacoes = liberacoes;
                        if let Some(a) = visual {
                            self.autorizar_olho(d.olho, sessao, a);
                        }
                        Ok(json!({ "nome": g.nome }))
                    }
                    None => {
                        self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, "gerente", ESPERA_APOS_ERROS))?;
                        let para = match (&tela, &pedido) {
                            _ if so_olho => "mostrar dados protegidos".to_owned(),
                            (Some((t, _)), _) => format!("{} (tela {t})", nome_da_tela(t)),
                            // B2 da revisão: o mesmo nome da liberação (antes, pessoa_salvar, unidade_salvar e
                            // fiscal_automatico apareciam como "mudar o preço de venda").
                            (None, Err((comando, _))) => format!("{} (comando {comando})", nome_da_liberacao(comando)),
                            (None, Ok(acoes)) => format!(
                                "consultar {} ({})",
                                acoes.iter().map(|a| nome_da_acao(a)).collect::<Vec<_>>().join("; "),
                                acoes.join(", ")
                            ),
                        };
                        self.gravar_se_der(senha_errada_na_auditoria(
                            &self.banco.conn,
                            &disp,
                            &sessao.usuario_id,
                            &sessao.nome,
                            &para,
                        ))?;
                        Err(Erro::campo("senha", "Senha do gerente errada."))
                    }
                }
            }
            "gerente_encerrar" => {
                // DP-52 (b): com a tela e a chave, encerra só a liberação dessa
                // tela; sem dados, as consultas e as gravações (como antes), e a
                // da tela continua até ela fechar (a navegação guiada fecha e
                // reabre painéis sem fechar a tela).
                let tela = dados["tela"].as_str().unwrap_or("").trim().to_string();
                let chave = dados["chave"].as_str().unwrap_or("").trim().to_string();
                let usuario_id = sessao.usuario_id.clone();
                // A-2 da revisão (C8): com `acoes`, encerra só as consultas dessas ações (e as gravações liberadas):
                // a tela que sai (Configurações aberta por cima do Financeiro, por uma guia) não derruba a consulta
                // da tela de baixo.
                let acoes: Vec<String> = dados["acoes"]
                    .as_array()
                    .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
                    .unwrap_or_default();
                if !acoes.is_empty() {
                    self.liberacoes.retain(|l| match l {
                        Liberacao::Consulta { acao, .. } => !acoes.iter().any(|a| a == acao),
                        // Trocar de pílula encerra só a consulta. Ao fechar a
                        // tela inteira continua valendo o descarte preventivo.
                        Liberacao::Uma { .. } => dados["soConsultas"] == true,
                        Liberacao::Tela { .. } => true,
                    });
                } else if tela.is_empty() {
                    self.liberacoes.retain(|l| matches!(l, Liberacao::Tela { .. }));
                } else {
                    self.liberacoes.retain(|l| {
                        !matches!(l, Liberacao::Tela { tela: t, chave: c, usuario_id: u, .. }
                            if *t == tela && *c == chave && *u == usuario_id)
                    });
                }
                Ok(Value::Null)
            }
            "gerente_ler" => self.gerente_ler(),
            // Conflitos entre caixas (pílula Gerente).
            "conflitos_listar" => self.conflitos_da_tela(sessao),
            "conflito_resolver" => {
                let mut d: Resolver = ler(dados)?;
                let (tx, autor, so_minha) = self.reservar_conflito(sessao)?;
                // R13: a junção em disputa se resolve escolhendo a peça (o estoque segue a escolha).
                use rusqlite::OptionalExtension;
                let (tabela, tipo): (Option<String>, String) = tx
                    .query_row("SELECT tabela,tipo FROM sync_conflito WHERE id = ?1", [d.id], |l| {
                        Ok((l.get(0)?, l.get(1)?))
                    })
                    .optional()?
                    .ok_or_else(|| Erro::NaoEncontrado("Diferença".into()))?;
                let tabela_atual = tabela.as_deref().unwrap_or_default();
                let senha = autor.as_ref().is_some_and(|a| a.vigente(&tx).unwrap_or(false));
                if !d.desfazer.is_empty() {
                    if !d.usar {
                        return Err(Erro::validacao("Confira a mudança antes de desfazer."));
                    }
                    d.id = sync::conferir_escolha(&tx, d.id, &d.versao, &d.desfazer, d.confirmado)?;
                }
                if !senha {
                    conferir_permissao_do_aviso(&tx, d.id, tabela_atual, &tipo, sessao.gerente_vigente(&tx)?, "")?;
                }
                if so_minha
                    && matches!(
                        tabela.as_deref(),
                        Some(
                            "comissao_fechamento"
                                | "conta_pagar"
                                | "usuario"
                                | "pagamento"
                                | "caixa_movimento"
                                | "movimento_conta"
                                | "venda_item"
                                | "venda"
                                | "devolucao_item"
                        )
                    )
                    && !sync::conflitos_para(&tx, Some(&sessao.usuario_id))?.iter().any(|c| c.id == d.id)
                {
                    return Err(erro_confirme_com_a_senha("historico_comissoes"));
                }
                if tabela.as_deref() == Some("produto_juncao") {
                    return Err(Erro::validacao(
                        "Nesta diferença, escolha em qual peça a juntada fica (os botões \"Fica em\" dela).",
                    ));
                }
                if d.usar && d.desfazer.is_empty() {
                    sync::conferir_escolha(&tx, d.id, &d.versao, "", d.confirmado)?;
                }
                if !d.usar {
                    let apenas = so_minha.then_some(sessao.usuario_id.as_str());
                    let aberto = sync::conflitos_para(&tx, apenas)?
                        .into_iter()
                        .find(|k| {
                            k.id == d.id && k.resolvido.is_empty() && !k.versao.is_empty() && k.versao == d.versao
                        })
                        .ok_or_else(|| Erro::campo("versao", "O aviso mudou. Confira a lista atualizada."))?;
                    if !aberto.pode_manter_em_lote && !aberto.disputa_fornecedor && !d.confirmado {
                        return Err(Erro::campo("confirmado", "Confira este aviso antes de encerrá-lo."));
                    }
                }
                let aprovou = autor.as_ref().filter(|_| senha).map(|a| a.id.as_str());
                sync::resolver_com_historico(&tx, d.id, d.usar, &sessao.usuario_id, aprovou, &d.desfazer)?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "conflito.resolver",
                    "sync_conflito",
                    &d.id.to_string(),
                    &[if !d.desfazer.is_empty() {
                        "Desfez a alteração do cadastro".into()
                    } else if d.usar {
                        "Voltou a versão que tinha perdido".into()
                    } else {
                        "Ficou como está".into()
                    }],
                )?;
                tx.commit()?;
                self.conflitos_apos_gravar(sessao, None)
            }
            // R15 (R-03, decisão do proprietário de 25/11/2026): a compensação pronta de uma conta paga a mais, sempre
            // pelo gerente; o estorno fica no histórico como qualquer outro, e o conflito sai da lista.
            "conflito_compensar" => {
                // B2 da revisão R5: sem a operação mostrada, a mensagem em português simples.
                if dados.get("operacao").and_then(|o| o.as_str()).is_none() {
                    return Err(Erro::validacao(
                        "A tela não mandou qual operação a compensação estorna. Feche e abra a lista de novo.",
                    ));
                }
                let d: Compensar = ler(dados)?;
                use rusqlite::OptionalExtension;
                let operacao = self.operacao_atual.clone();
                let (tx, autor, so_minha) = self.reservar_conflito(sessao)?;
                let apenas = so_minha.then_some(sessao.usuario_id.as_str());
                let gerente = if sessao.gerente_vigente(&tx)? {
                    &sessao.usuario_id
                } else if let Some(a) = autor.as_ref().filter(|a| a.vigente(&tx).unwrap_or(false)) {
                    &a.id
                } else {
                    return Err(erro_confirme_com_a_senha("gerente"));
                };
                let conferida =
                    sync::conferir_entrada_estorno(&tx, d.id, &d.operacao, &d.versao, d.confirmado, gerente, apenas)?
                        || crate::oficina::devolver_diferenca(
                            &tx,
                            &disp,
                            gerente,
                            d.id,
                            &d.operacao,
                            &d.versao,
                            d.confirmado,
                        )?;
                if !conferida {
                    if let Some(eu) = apenas {
                        let conta: Option<String> = tx
                            .query_row(
                                "SELECT chave FROM sync_conflito WHERE id=?1 AND tabela='conta_pagar'",
                                [d.id],
                                |l| l.get(0),
                            )
                            .optional()?;
                        if let Some(id) = conta {
                            crate::pagar::conferir_comissao(&tx, &id, Some(eu))?;
                        }
                    }
                    // M2 da revisão R6: a mensagem certa para o vale (lá não há estorno).
                    let do_vale: bool = tx.query_row(
                        "SELECT EXISTS (SELECT 1 FROM sync_conflito WHERE id = ?1 AND tipo = 'vale_a_mais')",
                        [d.id],
                        |l| l.get(0),
                    )?;
                    let c = sync::compensacao_do_conflito(&tx, d.id)?.ok_or_else(|| {
                    Erro::validacao(if do_vale {
                        "Este vale-troca já foi acertado (ou não passa mais do valor). Nada foi feito."
                    } else {
                        "Este conflito não tem compensação pronta (ou já foi corrigido). Confira com o cliente ou o \
                         fornecedor e estorne pela tela do Receber ou do A pagar."
                    })
                })?;
                    // B2 da revisão R3: a proposta mudou desde que o gerente a viu (chegou outra operação pela troca).
                    if d.operacao != c.id {
                        return Err(Erro::validacao(
                            "A compensação mudou desde que a lista foi aberta (chegou outra operação pela troca de \
                         dados). Nada foi feito. Confira a nova proposta e confirme de novo.",
                        ));
                    }
                    if d.versao != c.versao(&tx, d.id)? {
                        return Err(Erro::campo(
                            "versao",
                            "A compensação mudou. Confira a nova proposta antes de confirmar.",
                        ));
                    }
                    let motivo = "Pago mais de uma vez em caixas sem rede (compensação do conflito entre caixas)";
                    match c.tabela {
                        "recebimento" => crate::receber::estornar(&tx, &disp, &sessao.usuario_id, &c.id, motivo)?,
                        "pagamento" => crate::pagar::estornar(&tx, &disp, &sessao.usuario_id, &c.id, motivo)?,
                        // Decisão 6: o vale usado além do valor.
                        "vale_divida" | "vale_loja" => crate::devolucoes::acertar_vale(
                            &tx,
                            &disp,
                            &sessao.usuario_id,
                            &c.id,
                            c.tabela == "vale_divida",
                        )
                        .map(|_| ())?,
                        outra => return Err(Erro::Interno(format!("compensação desconhecida: {outra}"))),
                    }
                    // O número do aviso é local. O histórico dos caixas precisa
                    // do vínculo estável com a conta para respeitar o sigilo da comissão.
                    let (entidade, registro) = if c.tabela == "pagamento" {
                        let conta: String =
                            tx.query_row("SELECT conta_pagar_id FROM pagamento WHERE id=?1", [&c.id], |r| r.get(0))?;
                        ("conta_pagar", conta)
                    } else {
                        ("sync_conflito", d.id.to_string())
                    };
                    auditoria::registrar(
                        &tx,
                        &disp,
                        Some(&sessao.usuario_id),
                        "conflito.compensar",
                        entidade,
                        &registro,
                        &[c.texto],
                    )?;
                }
                // A resposta guardada para uma repetição nunca leva a consulta temporária da equipe.
                let mut protegida = sync::conflitos_para(&tx, Some(&sessao.usuario_id))?;
                for c in &mut protegida {
                    c.campos.retain(|campo| {
                        !campo["campo"].as_str().is_some_and(|chave| chave.contains("custo") || chave.contains("lucro"))
                    });
                }
                let resposta = json!(protegida);
                crate::despacho::marcar_feita(&tx, operacao.as_ref(), &resposta)?;
                tx.commit()?;
                self.conflitos_apos_gravar(sessao, apenas.map(|_| resposta))
            }
            // R13 (DP-42, decisão do proprietário: a peça cadastrada em dobro). A prévia diz onde D vai ficar (a raiz
            // de K) e o que diverge. O juntar passa tudo de D para K numa transação. O completar
            // reaplica o que faltou (idempotente).
            "produto_juntar_previa" => {
                let d: JuntarPecas = ler(dados)?;
                let comissoes = self.pode_ler("historico_comissoes", sessao)?;
                let custos = self.pode_sem_senha("resultados", sessao)?;
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
                let (k, mut dv) = crate::produtos::conferir_juncao(&tx, &d.produto_id, &d.para_id)?;
                let versao = versao_da_juncao(&tx, &d.produto_id, &k)?;
                tx.commit()?;
                if !comissoes {
                    for item in &mut dv.itens {
                        if item.starts_with("Comissão:") {
                            *item = "Comissões diferentes. Para juntar, peça a senha do gerente.".into();
                        }
                    }
                }
                if !custos {
                    for item in &mut dv.itens {
                        if item.starts_with("Custo:") {
                            *item = "Custos diferentes".into();
                        }
                    }
                }
                Ok(json!({ "paraId": k, "divergencias": dv, "versao":versao }))
            }
            "produto_juntar" => {
                let d: JuntarPecas = ler(dados)?;
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let (k, dv) = crate::produtos::conferir_juncao(&tx, &d.produto_id, &d.para_id)?;
                conferir_taxas_da_juncao(&tx, &d.produto_id, &k, autor.as_ref())?;
                if dv.fiscal && !d.confirma_fiscal {
                    return Err(Erro::campo(
                        "fiscal",
                        "As peças diferem no cadastro fiscal. Confira os dados da peça que fica antes de juntar.",
                    ));
                }
                if d.versao != versao_da_juncao(&tx, &d.produto_id, &k)? {
                    return Err(Erro::campo(
                        "versao",
                        "Uma das fichas mudou. Confira as duas novamente antes de juntar.",
                    ));
                }
                let feito = juntar_pecas(&tx, &disp, &sessao.usuario_id, &d.produto_id, &k, false)?;
                let resposta = json!({ "paraId": k, "feito": feito });
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            "produto_juntar_completar" => {
                let d: JuntarPecas = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                let k = juncao_para_completar(&tx, &d.produto_id)?;
                let feito = juntar_pecas(&tx, &disp, &sessao.usuario_id, &d.produto_id, &k, true)?;
                let resposta = json!({ "paraId": k, "feito": feito });
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            "produto_juncao_escolher" => {
                let d: JuntarPecas = ler(dados)?;
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let sync::DisputaJuncao { abertos, opcoes, anteriores, versao } =
                    sync::disputa_juncao(&tx, &d.produto_id)?;
                if abertos.is_empty() {
                    return Err(Erro::validacao("Esta junção não está em disputa (talvez já tenha sido escolhida)."));
                }
                if !opcoes.contains(&d.para_id) {
                    return Err(Erro::validacao("Escolha uma das duas peças da disputa."));
                }
                if d.versao != versao {
                    return Err(Erro::campo(
                        "versao",
                        "A lista de fichas mudou. Confira todas as opções antes de escolher.",
                    ));
                }
                for origem in &opcoes {
                    conferir_taxas_da_juncao(&tx, origem, &d.para_id, autor.as_ref())?;
                }
                let mudou = crate::produtos::escolher_juncao(&tx, &d.produto_id, &d.para_id)?;
                // O estoque que cada caixa passou para a peça que perdeu volta para D (o Completar leva à escolhida).
                for perdeu in anteriores.iter().filter(|o| **o != d.para_id) {
                    crate::estoque::desfazer_passagem(&tx, &disp, &d.produto_id, perdeu)?;
                }
                for id in &abertos {
                    sync::resolver_conflito(&tx, *id, false, &sessao.usuario_id)?;
                }
                // E completa já: o que voltou para D vai para a escolhida (um clique só para o gerente).
                let raiz = crate::estoque::raiz(&tx, &d.produto_id)?;
                juntar_pecas(&tx, &disp, &sessao.usuario_id, &d.produto_id, &raiz, true)?;
                let nome = |id: &str| -> Resultado<String> {
                    Ok(tx.query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [id], |l| l.get(0))?)
                };
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "produto.juncao_escolher",
                    "produto",
                    &d.produto_id,
                    &[format!(
                        "{} fica juntada em {}{}",
                        nome(&d.produto_id)?,
                        nome(&d.para_id)?,
                        if mudou { "" } else { " (como já estava)" }
                    )],
                )?;
                tx.commit()?;
                self.conflitos_apos_gravar(sessao, None)
            }
            "produto_juncao_reativar" => {
                let d: JuntarPecas = ler(dados)?;
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let raiz = crate::estoque::raiz(&tx, &d.produto_id)?;
                conferir_taxas_da_juncao(&tx, &raiz, &d.produto_id, autor.as_ref())?;
                crate::produtos::tirar_do_circulo(&tx, &disp, &sessao.usuario_id, &d.produto_id)?;
                let nome: String =
                    tx.query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [&d.produto_id], |l| {
                        l.get(0)
                    })?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "produto.juncao_reativar",
                    "produto",
                    &d.produto_id,
                    &[format!("{nome} saiu do círculo de junções e voltou a ficar ativa")],
                )?;
                tx.commit()?;
                Ok(json!({ "ok": true }))
            }
            // R-05: o gerente aceita como está um registro comprovadamente inconsistente.
            "referencia_aceitar" => {
                let d: AceitarReferencia = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                sync::aceitar_inconsistencia(&tx, &sessao.usuario_id, &d.tabela, &d.chave, &d.motivo)?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "referencia.aceitar",
                    &d.tabela,
                    &d.chave,
                    &[format!("Aceito como está. Motivo: {}", crate::texto::limpar(&d.motivo))],
                )?;
                tx.commit()?;
                Ok(json!(sync::referencias(&self.banco.conn)?))
            }
            // Códigos das peças: repetidos, esperando confirmação e a definir.
            "codigos_situacao" => faixas::situacao(&self.banco.conn),
            "codigos_assumir" => {
                Err(Erro::validacao("Cada caixa já cria os próprios códigos. Não é preciso escolher um distribuidor."))
            }
            "codigos_definir_pendentes" => {
                let tx = self.banco.conn.transaction()?;
                let n = atribuicao::definir_todos_pendentes(&tx)?;
                let p = atribuicao::definir_todas_pessoas_pendentes(&tx)?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "codigos.definir",
                    "produto",
                    "",
                    &[format!(
                        "{n} peças e {p} clientes ou fornecedores com código a definir receberam código deste caixa"
                    )],
                )?;
                tx.commit()?;
                faixas::situacao(&self.banco.conn)
            }
            "codigos_confirmar_computador" => {
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if !sessao.gerente_vigente(&tx)? && !autor.is_some_and(|a| a.vigente(&tx).unwrap_or(false)) {
                    return Err(erro_confirme_com_a_senha("gerente"));
                }
                faixas::confirmar_computador(&tx, crate::computador::atual().as_deref())?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "codigos.computador",
                    "config",
                    "computador_id",
                    &["O gerente confirmou que este é o computador de sempre deste caixa".into()],
                )?;
                tx.commit()?;
                atribuicao::manter(&mut self.banco.conn)?;
                faixas::situacao(&self.banco.conn)
            }
            "codigos_registrar_caixa_novo" => {
                #[derive(Deserialize, Default)]
                #[serde(default)]
                struct Nome {
                    nome: String,
                }
                let d: Nome = ler(dados)?;
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                if !sessao.gerente_vigente(&tx)? && !autor.is_some_and(|a| a.vigente(&tx).unwrap_or(false)) {
                    return Err(erro_confirme_com_a_senha("gerente"));
                }
                let novo = sync::registrar_caixa_novo(&tx, crate::computador::atual().as_deref(), Some(&d.nome))
                    .map_err(renomear_campo("caixa", "nome"))?;
                auditoria::registrar(
                    &tx,
                    &novo,
                    Some(&sessao.usuario_id),
                    "codigos.caixa_novo",
                    "config",
                    "dispositivo_id",
                    &["Computador registrado como caixa novo. Os próximos códigos terão outro prefixo.".into()],
                )?;
                tx.commit()?;
                self.banco.dispositivo = novo;
                atribuicao::manter(&mut self.banco.conn)?;
                faixas::situacao(&self.banco.conn)
            }
            "codigos_pessoa_dar_novo" => {
                let d: Id = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                pessoas::trocar_codigo(&tx, &disp, &sessao.usuario_id, &d.id)?;
                tx.commit()?;
                faixas::situacao(&self.banco.conn)
            }
            "codigos_dar_novo" => {
                let d: Id = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                produtos::trocar_codigo(&tx, &disp, &sessao.usuario_id, &d.id)?;
                tx.commit()?;
                faixas::situacao(&self.banco.conn)
            }
            "conflitos_manter_todos" => {
                let (tx, autor, so_minha) = self.reservar_conflito(sessao)?;
                let apenas = so_minha.then_some(sessao.usuario_id.as_str());
                let gerente = sessao.gerente_vigente(&tx)?;
                let senha = autor.is_some_and(|a| a.vigente(&tx).unwrap_or(false));
                let ids: Vec<i64> = dados.get("ids").cloned().map(ler).transpose()?.unwrap_or_default();
                let n = sync::manter_visiveis(&tx, &sessao.usuario_id, apenas, Some(&ids), |c| {
                    if senha {
                        return Ok(());
                    }
                    conferir_permissao_do_aviso(&tx, c.id, &c.tabela, &c.tipo, gerente, "")
                })?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "conflito.manter_todos",
                    "sync_conflito",
                    "",
                    &[format!("{n} diferenças ficaram como estão")],
                )?;
                tx.commit()?;
                self.conflitos_apos_gravar(sessao, None)
            }
            // Só nos testes: defeito de propósito em pontos diferentes (C-15).
            #[cfg(test)]
            "__teste_panico" => {
                let d: Value = dados;
                let tx = self.banco.conn.transaction()?;
                tx.execute(
                    "INSERT INTO categoria (id, nome, tipo, atualizado_em) VALUES ('t', 'Teste', 'despesa', 'x')",
                    [],
                )?;
                if d["onde"] == "antes_do_commit" {
                    panic!("defeito de teste com senha=segredo123 e cpf 529.982.247-25");
                }
                tx.commit()?;
                if d["onde"] == "depois_do_commit" {
                    panic!("defeito de teste depois de gravar");
                }
                Ok(Value::Null)
            }
            "gerente_salvar" => {
                let escolhido = gerente_escolhido(&dados);
                let d: GerenteEntrada = ler(dados)?;
                // 010 (T020, P5; desenho A §10.3, B-12, B-19): numa loja da Beta, as ações livres são um item assinado
                // do registro. Mudar a lista pede a senha de um gerente (a ação abre fora da transação: a senha leva
                // segundos); sem mudança, nada é assinado e a geração não sobe.
                let raiz_beta = crate::troca::protocolo4::guardado::raiz(&self.banco.conn)?;
                let mut pedidas: Vec<String> = ACOES_DO_GERENTE
                    .iter()
                    .filter(|(id, _)| !d.acoes.get(*id).and_then(|v| v.as_bool()).unwrap_or(true))
                    .map(|(id, _)| id.to_string())
                    .collect();
                pedidas.sort();
                // Parecer 116, M-2 (T023): com a sessão de um operador (o `exigir` não barrou: `SENHA_NO_PEDIDO`), a
                // senha do pedido abre a ação de gerente antes de qualquer gravação, mesmo sem mudança nas ações
                // livres (o mapa dos gerentes também é só do gerente).
                let mut acao_livres = if !sessao.gerente && raiz_beta.is_some() {
                    Some(self.abrir_acao_de_gerente(&d.senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?)
                } else {
                    None
                };
                let mut mudancas = 0;
                let (tx, atuais) = loop {
                    let observado = if raiz_beta.is_some() {
                        let leitura =
                            self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Deferred)?;
                        let resumo = crate::troca::protocolo4::guardado::resumo_do_registro(&leitura)?;
                        let acoes = acoes_livres(&leitura)?;
                        leitura.commit()?;
                        Some((resumo, acoes))
                    } else {
                        None
                    };
                    #[cfg(test)]
                    ANTES_DA_RESERVA_LIVRES.with(|f| {
                        if let Some(f) = f.take() {
                            f();
                        }
                    });
                    #[cfg(test)]
                    let antes = crate::troca::protocolo4::formato::conferencias();
                    let tx = self.banco.conn.transaction()?;
                    if crate::troca::protocolo4::guardado::raiz(&tx)? != raiz_beta {
                        return Err(Erro::validacao("A loja mudou durante o ajuste. Abra a configuração de novo."));
                    }
                    let mut atuais = match observado {
                        Some((resumo, acoes)) => {
                            if resumo != crate::troca::protocolo4::guardado::resumo_do_registro(&tx)? {
                                mudancas += 1;
                                if mudancas >= 4 {
                                    return Err(Erro::validacao(
                                        "As permissões da loja mudaram durante o ajuste. Tente salvar de novo.",
                                    ));
                                }
                                continue;
                            }
                            acoes
                        }
                        None => acoes_livres(&tx)?,
                    };
                    atuais.sort();
                    #[cfg(test)]
                    ASSINATURAS_NA_LEITURA_RESERVADA
                        .with(|n| n.set(crate::troca::protocolo4::formato::conferencias() - antes));
                    if raiz_beta.is_none() || pedidas == atuais || acao_livres.is_some() {
                        break (tx, atuais);
                    }
                    drop(tx);
                    if d.senha.is_empty() {
                        return Err(Erro::campo("senha", "Digite a senha do gerente para salvar."));
                    }
                    acao_livres = Some(self.abrir_acao_de_gerente(
                        &d.senha,
                        quem_do_pedido(escolhido.as_deref(), sessao),
                        "senha",
                    )?);
                };
                if let (Some(raiz), Some(ac)) = (&raiz_beta, acao_livres.as_ref().filter(|_| pedidas != atuais)) {
                    use crate::troca::protocolo4::{guardado, registro_plano};
                    let estado = guardado::contas(&tx, raiz)?;
                    let geracao = guardado::livres(&tx, raiz, &estado)?.map_or(0, |l| l.geracao);
                    if geracao >= registro_plano::GERACAO_MAXIMA {
                        return Err(Erro::validacao(TEXTO_LIVRES_NO_TETO));
                    }
                    let item = registro_plano::Livres::assinar(
                        &ac.par_loja()?,
                        &ac.par_conta()?,
                        ac.conta,
                        &raiz.loja_id,
                        geracao + 1,
                        pedidas.clone(),
                        &crate::tempo::agora(),
                    );
                    guardado::aplicar_livres(&tx, raiz, &estado, std::slice::from_ref(&item))?;
                    if guardado::livres(&tx, raiz, &estado)?.as_ref() != Some(&item) {
                        return Err(Erro::Interno("o ajuste das ações livres não confere".into()));
                    }
                }
                let mut detalhes = Vec::new();
                let mut livres = Vec::new();
                for (id, nome) in ACOES_DO_GERENTE {
                    let so_gerente = d.acoes.get(*id).and_then(|v| v.as_bool()).unwrap_or(true);
                    if !so_gerente {
                        livres.push(*id);
                    }
                    let antes = !atuais.iter().any(|a| a == id);
                    if antes != so_gerente {
                        detalhes.push(format!("{nome}: {}", if so_gerente { "só o gerente" } else { "todos" }));
                    }
                }
                // 010 (T005 P5, G8; M1 da revisão intermediária): numa loja da Beta, virar gerente cria a conta da
                // pessoa (com as duas senhas), e isso é pelo cadastro dela; pelo mapa, toda promoção é recusada.
                let beta = crate::troca::protocolo4::guardado::raiz(&tx)?.is_some();
                for (id, gerente) in d.gerentes.iter().filter_map(|(k, v)| v.as_bool().map(|b| (k, b))) {
                    // 010 (T018; desenho A §8.2, B-8): pelo mapa, ninguém tira um gerente da Beta do cargo.
                    if !gerente && usuarios::tem_conta_de_gerente(&tx, id)? {
                        return Err(Erro::campo(
                            "gerentes",
                            if *id == sessao.usuario_id { TEXTO_REBAIXAR_A_SI } else { TEXTO_REBAIXAR_OUTRO },
                        ));
                    }
                    let virando = gerente && !usuarios::buscar(&tx, id)?.gerente;
                    if virando && beta {
                        return Err(Erro::campo(
                            "gerentes",
                            "Para tornar alguém gerente, abra o cadastro da pessoa em Usuários: lá ela cria a senha de \
                             gerente dela, e você confirma com a sua.",
                        ));
                    }
                    if usuarios::definir_gerente(&tx, id, gerente)? {
                        let u = usuarios::buscar(&tx, id)?;
                        detalhes.push(format!("{}: {}", u.nome, if gerente { "gerente" } else { "caixa" }));
                    }
                }
                // Fora da Beta (só os testes de antes), a configuração de antes; na Beta, o item já foi gravado acima.
                if raiz_beta.is_none() {
                    config::gravar(&tx, "gerente_livres", &livres.join(","))?;
                }
                if !detalhes.is_empty() {
                    // Parecer 119, N-8 (H8): quem age é o gerente cuja senha abriu a ação, não quem estava no caixa; o
                    // nome de quem pediu vai junto no histórico.
                    let quem = acao_livres.as_ref().map_or(&sessao.usuario_id, |a| &a.usuario_id);
                    if *quem != sessao.usuario_id {
                        detalhes.push(format!("Pedido por: {}", sessao.nome));
                    }
                    auditoria::registrar(&tx, &disp, Some(quem), "gerente.salvar", "config", "gerente", &detalhes)?;
                }
                tx.commit()?;
                self.acertar_sessao_depois_de_gravar();
                self.gerente_ler()
            }
            // Configurações deste computador, para qualquer um.
            "computador_salvar" => {
                let d: Computador = ler(dados)?;
                let caixa = texto::limpar(&d.caixa);
                config::validar_nome_caixa(&caixa)?;
                // M-04: tudo ou nada.
                let tx = self.banco.conn.transaction()?;
                config::gravar(&tx, "caixa_nome", &caixa)?;
                config::gravar(&tx, "imprimir_direto", if d.imprimir_direto { "1" } else { "0" })?;
                tx.commit()?;
                let ve = self.ve_custos(sessao)?;
                self.config_ler(ve)
            }

            "ajustes_livres_ler" => self.ajustes_livres(),
            "impressao_salvar" => {
                let d: config::ImpressaoEntrada = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                config::salvar_impressao(&tx, &d)?;
                tx.commit()?;
                self.ajustes_livres()
            }

            "usuario_salvar" => self.usuario_salvar(ler(dados)?, sessao),
            "usuario_confirmar_gerencia" => self.decidir_cadastro(comando, &dados, sessao),
            "usuario_conferir_juncao" => self.decidir_cadastro(comando, &dados, sessao),
            "usuario_juntar" => self.decidir_cadastro(comando, &dados, sessao),
            "usuario_retirada_estado" => sync::estado_da_retirada(&self.banco.conn, &dados["eventos"]),
            "usuario_retirar_gerencia" => {
                let id = dados["id"].as_str().unwrap_or_default();
                let manter_caixa = dados["destino"] == "manter_caixa";
                let excluir = match dados["destino"].as_str() {
                    Some("caixa" | "manter_caixa") => false,
                    Some("excluir") => true,
                    _ => {
                        return Err(Erro::campo(
                            "destino",
                            "Escolha se a pessoa continua como caixa ou perde o acesso.",
                        ))
                    }
                };
                let senha = dados["senha"].as_str().unwrap_or_default();
                if senha.is_empty() {
                    return Err(Erro::campo("senha", TEXTO_DIGITE_A_SENHA_DO_GERENTE));
                }
                let escolhido = gerente_escolhido(&dados);
                let autor = self.abrir_acao_de_gerente(senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let evento = crate::troca::protocolo4::acao::retirar_gerencia(&tx, &autor, id, excluir, manter_caixa)?;
                let texto = if manter_caixa {
                    "Promoção pendente recusada. Mantido o acesso de caixa."
                } else if excluir {
                    "Gerente excluído. Histórico e rascunhos mantidos."
                } else {
                    "De gerente para caixa."
                };
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&autor.usuario_id),
                    "usuario.alterar",
                    "usuario",
                    id,
                    &[texto.to_string()],
                )?;
                let ids = json!([crate::troca::protocolo4::hex(&evento)]);
                let mut resposta = sync::estado_da_retirada(&tx, &ids)?;
                resposta["id"] = json!(id);
                resposta["ativo"] = json!(!excluir);
                resposta["gerente"] = json!(false);
                resposta["eventos"] = ids;
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                if let Some(m) = &self._motor {
                    m.enviar_retirada();
                }
                self.acertar_sessao_depois_de_gravar();
                Ok(resposta)
            }
            "senha_trocar" => {
                let u = usuarios::buscar(&self.banco.conn, &sessao.usuario_id)?;
                if !u.gerente || !u.ativo {
                    return Err(Erro::campo("gerente", "Para trocar a senha, peça ao gerente para abrir Usuários."));
                }
                let d: TrocaSenha = ler(dados)?;
                // 010 (T017; desenho A §7.2): numa loja da Beta, a senha de um gerente é só o cadeado da conta. A senha
                // de agora é conferida abrindo o cadeado (abaixo), e a troca é só o conjunto de cadeados novo: a linha
                // fica com o marcador, sem o resumo (sai a dívida da B, E8).
                let do_cadeado = u.gerente && crate::troca::protocolo4::guardado::raiz(&self.banco.conn)?.is_some();
                if !do_cadeado {
                    usuarios::conferir_senha(&self.banco.conn, &sessao.usuario_id, &d.atual)
                        .map_err(|_| Erro::campo("atual", "A senha atual não confere."))?;
                }
                if d.nova != d.nova2 {
                    return Err(Erro::campo("nova2", "As duas senhas novas não são iguais."));
                }
                usuarios::exigir_politica(&self.banco.conn, &d.nova, &u.nome, u.gerente, "nova")?;
                let acao = if do_cadeado {
                    let quem = crate::troca::protocolo4::acao::Quem::SoDoUsuario(&u.id);
                    Some(self.abrir_acao_de_gerente(&d.atual, quem, "atual").map_err(|e| {
                        if e.nome_do_campo() == Some("atual") {
                            Erro::campo("atual", "A senha atual não confere.")
                        } else {
                            e
                        }
                    })?)
                } else {
                    None
                };
                let tx = self.banco.conn.transaction()?;
                if acao.is_none() {
                    // 017 (T008): quem voltou à loja pode ter o mesmo nome do cadastro que saiu.
                    let de_gerente = usuarios::tem_conta_de_gerente(&tx, &u.id)?;
                    let nomes = nomes_das_contas(&tx);
                    usuarios::alterar_com(&tx, &u.id, &u.nome, u.ativo, Some(&d.nova), de_gerente, &nomes)
                        .map_err(renomear_campo("senha", "nova"))?;
                }
                if let Some(a) = &acao {
                    crate::troca::protocolo4::acao::trocar_senha(&tx, a, &d.nova)?;
                }
                // M-04: o histórico vai na mesma transação (sem ele, nada muda).
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "usuario.alterar",
                    "usuario",
                    &u.id,
                    &["Senha trocada".into()],
                )?;
                tx.commit()?;
                Ok(Value::Null)
            }

            "compra_conferir_autorizacao" => {
                let d: ConferenciaDoGerente = ler(dados)?;
                self.esperar_se_errou("gerente")?;
                // 010 (T019; §10.2): o aperto pelo cadeado (fora de transação), com o lembrado.
                let prova = VerificacaoDoAperto::da_chamada(self.aperto_verificado.take(), &self.banco.conn, &d.senha)?;
                let g = match prova.aplicar(&self.banco.conn)? {
                    Some(ap) => {
                        usuarios::limpar_falhas(&self.banco.conn, "gerente")?;
                        // 010 (T019; §10.2): a auditoria grava o gerente e a conta que abriu o aperto (logo ao abrir,
                        // como no fiscal; a conferência da nota, se gravada, tem o registro dela).
                        if let Some(conta) = ap.conta {
                            auditoria::registrar(
                                &self.banco.conn,
                                &disp,
                                Some(&sessao.usuario_id),
                                "gerente.aperto",
                                "usuario",
                                &ap.usuario.id,
                                &[format!(
                                    "{} (conta {}) confirmou a senha de gerente para conferir a autorização de uma nota \
                                     de compra",
                                    ap.usuario.nome,
                                    crate::troca::protocolo4::hex_curto(&conta)
                                )],
                            )?;
                        }
                        ap.usuario
                    }
                    None => {
                        usuarios::anotar_falha(&self.banco.conn, "gerente", ESPERA_APOS_ERROS)?;
                        senha_errada_na_auditoria(
                            &self.banco.conn,
                            &disp,
                            &sessao.usuario_id,
                            &sessao.nome,
                            "conferir a autorização da nota de compra (comando compra_conferir_autorizacao)",
                        )?;
                        return Err(Erro::campo("senha", "Senha do gerente errada."));
                    }
                };
                let tx = self.banco.conn.transaction()?;
                prova.atual(&tx)?;
                if !usuarios::buscar(&tx, &sessao.usuario_id)?.ativo {
                    return Err(sessao_que_acabou(&tx, &sessao.usuario_id, self.saida_esperava));
                }
                compras::registrar_conferencia(&tx, &disp, &g.id, &d.conferencia)?;
                tx.commit()?;
                Ok(json!(compras::ficha(&self.banco.conn, &d.conferencia.id)?))
            }

            // 010 (revisão 31, M4; T007): quantas mudanças comuns a conta de gerente de quem está na tela ainda pode
            // fazer (a tela da troca de senha mostra; em 0, a conta continua entrando, sem trocar a senha nem criar
            // gerentes). Sem a Beta, ou sem conta, nada.
            "p4_mudancas_restantes" => {
                let conn = &self.banco.conn;
                let restantes = match crate::troca::protocolo4::guardado::raiz(conn)? {
                    None => None,
                    Some(raiz) => {
                        let estado = crate::troca::protocolo4::guardado::contas(conn, &raiz)?;
                        // 017 (S14): a conta que saiu não muda mais nada.
                        estado
                            .contas_que_entram(&sessao.usuario_id)
                            .filter_map(|c| estado.mudancas_restantes(&c.id))
                            .max()
                    }
                };
                Ok(json!({ "restantes": restantes }))
            }
            // 017 (T009; desenho v2 §1.3.6): o que a tela mostra antes de o gerente sair. Nada para quem não é gerente.
            "conta_saida_previa" => {
                use crate::troca::protocolo4::{acao, hex};
                let Some(conta) = sessao.conta.filter(|_| sessao.gerente) else { return Ok(Value::Null) };
                let Some(p) = acao::previa_da_saida(&self.banco.conn, &conta)? else { return Ok(Value::Null) };
                let gerentes: Vec<Value> =
                    p.gerentes.iter().map(|(conta, nome)| json!({ "conta": hex(conta), "nome": nome })).collect();
                let candidatos: Vec<Value> = p
                    .candidatos
                    .iter()
                    .map(|c| json!({ "id": c.usuario_id, "nome": c.nome, "temSenha": c.tem_senha }))
                    .collect();
                Ok(json!({
                    "ultimoGerente": p.ultimo_gerente,
                    "permissoesParaDeixar": p.permissoes_para_deixar,
                    "gerentes": gerentes,
                    "candidatos": candidatos,
                    "escolhasRestantes": p.escolhas_restantes,
                    "outraConta": p.outra_conta,
                    // 017: qual das duas saídas a pessoa pediu e está esperando (o tipo dela), ou nada.
                    "esperando": p.esperando,
                    "texto": p.texto,
                    // 017: com a outra conta deste cadastro, a pessoa já saiu da loja: com esta, só "Sair da loja".
                    "textoSoSairDaLoja": if p.so_sair_da_loja { acao::TEXTO_JA_SAIU_COM_A_OUTRA } else { "" },
                    "textoOutraConta": if p.outra_conta { acao::TEXTO_OUTRA_CONTA_NA_LINHA } else { "" },
                    "textoRascunhos": TEXTO_O_QUE_FICA_DE_QUEM_SAI,
                    // 017 (T011): por que não dá para escolher ninguém agora, e o que dizer de quem não tem senha.
                    "textoSemEscolha": p.sem_escolha,
                    "lojaCheia": p.loja_cheia,
                    "textoSemSenha": acao::TEXTO_QUEM_CUIDA_SEM_SENHA,
                }))
            }
            // A senha atual continua servindo só para entrar como caixa.
            "conta_deixar_de_ser_gerente" => {
                use crate::troca::protocolo4::acao;
                let d: SaidaEntrada = ler(dados)?;
                if d.senha_operador != d.senha_operador2 {
                    return Err(Erro::campo("senhaOperador2", "As duas senhas não são iguais."));
                }
                if !d.senha_operador.is_empty() {
                    return Err(Erro::campo("senhaOperador", "A senha atual continua valendo para entrar como caixa."));
                }
                let pedido = acao::PedidoDeSaida::DeixarDeSerGerente;
                for _ in 0..2 {
                    let (aberta, conferida) = self.preparar_saida(&d, pedido)?;
                    #[cfg(test)]
                    antes_de_gravar_a_saida();
                    let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                    // N-14: algo do que foi conferido mudou no meio: confere de novo, uma vez.
                    let Some(feita) = acao::concluir_saida(&tx, &aberta, &conferida)? else { continue };
                    anotar_saida(&tx, &disp, sessao, "Deixou de ser gerente", &feita)?;
                    let texto = if feita.outra_conta {
                        acao::TEXTO_OUTRA_CONTA_NA_LINHA
                    } else {
                        acao::TEXTO_DEIXOU_DE_SER_GERENTE
                    };
                    let resposta = json!({ "outraConta": feita.outra_conta, "texto": texto });
                    crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                    tx.commit()?;
                    // A saída já está gravada: a sessão se acerta agora ou, se não der, no próximo comando.
                    let _ = self.atualizar_sessao();
                    return Ok(resposta);
                }
                Err(Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))
            }
            // 017 (T004): o gerente não entra mais; a sessão acaba aqui.
            "conta_sair_da_loja" => {
                use crate::troca::protocolo4::{acao, de_hex};
                let d: SaidaEntrada = ler(dados)?;
                let deixar = match &d.deixar {
                    Some(p) => {
                        let para =
                            de_hex::<32>(&p.para).ok_or_else(|| Erro::campo("para", acao::TEXTO_PASSAR_PARA_QUEM))?;
                        Some((para, p.quantas))
                    }
                    None => None,
                };
                for _ in 0..2 {
                    let (aberta, mut conferida) = self.preparar_saida(&d, acao::PedidoDeSaida::SairDaLoja)?;
                    if let Some((para, quantas)) = deixar {
                        conferida = conferida.deixando(para, quantas);
                    }
                    #[cfg(test)]
                    antes_de_gravar_a_saida();
                    let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                    let feita =
                        acao::concluir_saida(&tx, &aberta, &conferida).map_err(renomear_campo("vagas", "quantas"))?;
                    let Some(feita) = feita else { continue };
                    if let Some((_, quantas)) = deixar {
                        anotar_permissoes_deixadas(&tx, &disp, sessao, quantas)?;
                    }
                    anotar_saida(&tx, &disp, sessao, "Saiu da loja", &feita)?;
                    let texto = if feita.outra_conta { acao::TEXTO_OUTRA_CONTA_NA_LINHA } else { "" };
                    let resposta = json!({ "outraConta": feita.outra_conta, "texto": texto });
                    crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                    #[cfg(test)]
                    acao::ponto_da_saida();
                    tx.commit()?;
                    #[cfg(test)]
                    acao::ponto_da_saida();
                    // Como no "sair" (a saída não é uma queda), e o que estava preenchido ainda pode ser guardado.
                    let _ = crate::recuperacao::encerrar_sessao(&self.banco.conn, &disp);
                    self.despedir();
                    return Ok(resposta);
                }
                Err(Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))
            }
            // 017 (T009; desenho v2.1, N-6): as permissões de criar gerentes que outros deixaram para esta conta.
            "vagas_ofertas" => {
                use crate::troca::protocolo4::{acao, hex};
                let ofertas = match sessao.conta.filter(|_| sessao.gerente) {
                    Some(conta) => acao::ofertas_de(&self.banco.conn, &conta)?,
                    None => Vec::new(),
                };
                Ok(json!(ofertas
                    .iter()
                    .map(|(de, nome, quantas)| json!({ "de": hex(de), "nome": nome, "quantas": quantas }))
                    .collect::<Vec<_>>()))
            }
            "vagas_passar" => {
                use crate::troca::protocolo4::{acao, de_hex};
                let d: VagasPassar = ler(dados)?;
                self.conta_da_sessao()?;
                let para = de_hex::<32>(&d.para).ok_or_else(|| Erro::campo("para", acao::TEXTO_PASSAR_PARA_QUEM))?;
                let quem = acao::Quem::SoDoUsuario(&sessao.usuario_id);
                let aberta = self.abrir_acao_de_gerente(&d.senha, quem, "senha")?;
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                acao::passar_vagas(&tx, &aberta, para, d.quantas).map_err(renomear_campo("vagas", "quantas"))?;
                anotar_permissoes_deixadas(&tx, &disp, sessao, d.quantas)?;
                let resposta = json!({ "quantas": d.quantas });
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            "vagas_aceitar" => {
                use crate::troca::protocolo4::{acao, de_hex};
                let d: VagasAceitar = ler(dados)?;
                self.conta_da_sessao()?;
                let de = de_hex::<32>(&d.de).ok_or_else(|| Erro::campo("de", acao::TEXTO_SEM_OFERTAS))?;
                let quem = acao::Quem::SoDoUsuario(&sessao.usuario_id);
                let aberta = self.abrir_acao_de_gerente(&d.senha, quem, "senha")?;
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let quantas = acao::aceitar_vagas(&tx, &aberta, Some(de))?;
                let detalhes = [format!("Permissões de criar gerentes recebidas de outro gerente: {quantas}")];
                let eu = sessao.usuario_id.as_str();
                auditoria::registrar(&tx, &disp, Some(eu), "usuario.alterar", "usuario", eu, &detalhes)?;
                let resposta = json!({ "quantas": quantas });
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            // 017 (T008; desenho v2 §3.2): a conta de gerente que entra no lugar da que se perdeu. A senha é a do próprio gerente
            // que cria (`senha`); a `senhaNova` é a que a pessoa da conta digita.
            "gerente_criar_substituta" => {
                use crate::troca::protocolo4::{acao, de_hex, substituta};
                let d: SubstitutaEntrada = ler(dados)?;
                self.conta_da_sessao()?;
                let antiga = de_hex::<32>(&d.conta_antiga)
                    .ok_or_else(|| Erro::campo("contaAntiga", substituta::TEXTO_SUBSTITUIR_QUEM))?;
                if d.senha_nova != d.senha_nova2 {
                    return Err(Erro::campo("senhaNova2", "As duas senhas não são iguais."));
                }
                usuarios::exigir_politica(&self.banco.conn, &d.senha_nova, &d.nome, true, "senhaNova")?;
                let eu = sessao.usuario_id.as_str();
                // Fora da transação: a senha é uma derivação, que leva um tempo.
                let aberta = self.abrir_acao_de_gerente(&d.senha, acao::Quem::SoDoUsuario(eu), "senha")?;
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let feita = substituta::criar_substituta(&tx, &aberta, &antiga, &d.nome, &d.senha_nova)?;
                let (nova, antes) = (&feita.nova, &feita.antes);
                let mut detalhes = vec!["Acesso de gerente recuperado no mesmo cadastro".to_string()];
                if antes.nome != nova.nome {
                    detalhes.push(format!("Nome: {} → {}", antes.nome, nova.nome));
                }
                auditoria::registrar(&tx, &disp, Some(eu), "usuario.alterar", "usuario", &nova.id, &detalhes)?;
                let resposta = json!({
                    "id": nova.id,
                    "nome": nova.nome,
                    "antiga": { "id": antes.id, "nome": antes.nome },
                });
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            // 010 (revisão 31, A1): o código de recuperação da loja recém-criada, uma vez só, ao gerente na tela.
            // T022 (016, D16, T5-1): no mesmo `take()`, o código, os módulos do QR (nível Q), a loja, o computador (o
            // nome do topo do Início) e o instante do `ver` em hora local. Depois do `take()` nada fica guardado (S-9);
            // a 2ª chamada, ou uma sessão que não é de gerente, recebe tudo nulo.
            "codigo_de_recuperacao_ver" => {
                if !sessao.gerente || self.codigo_a_mostrar.is_none() {
                    Ok(json!({
                        "codigo": null, "matriz": null, "loja": null, "computador": null, "geradoEm": null, "texto": null,
                    }))
                } else {
                    // O código sai SEMPRE (revisão 30, achados 5 e 7): a tela não chama o `ver` de novo, e o `sair`
                    // apaga o que ficou na memória. Por isso nada aqui devolve erro: a loja, o computador e o
                    // instante são extras do cartão e saem nulos se o banco falhar; o QR é calculado antes do
                    // `take()`, a partir de uma referência, e sai nulo se o gerador falhar (a janelinha mostra só o
                    // texto). A falha do QR fica no registro, sem o conteúdo.
                    let matriz = self.codigo_a_mostrar.as_deref().and_then(|c| match matriz_do_qr(c) {
                        Ok(m) => Some(m),
                        Err(_) => {
                            crate::registro::anotar("código de recuperação: o QR não foi desenhado");
                            None
                        }
                    });
                    let conn = &self.banco.conn;
                    let loja = config::nome_loja(conn).ok();
                    let computador = config::nome_caixa(conn).ok();
                    let gerado_em = agora_local(conn).ok();
                    let codigo = self.codigo_a_mostrar.take();
                    self.conteudo_cartao = Some(
                        DadosDoCartao {
                            codigo: codigo.as_deref().unwrap_or_default().into(),
                            matriz: matriz.as_deref().unwrap_or_default().iter().map(|s| s.as_str().into()).collect(),
                            loja: loja.as_deref().unwrap_or_default().into(),
                            computador: computador.as_deref().unwrap_or_default().into(),
                            gerado_em: gerado_em.as_deref().unwrap_or_default().into(),
                        }
                        .resumo(),
                    );
                    Ok(json!({
                        "codigo": codigo,
                        "matriz": matriz,
                        "loja": loja,
                        "computador": computador,
                        "geradoEm": gerado_em,
                        // 017 (T007): por que ele aparece agora (o primeiro, o que entra no lugar do que não valeu...).
                        "texto": self.texto_do_codigo,
                    }))
                }
            }
            // 017 (T007, K2; decisão do proprietário de 22/12/2026): "Ver o código" gera sempre um código novo, com a
            // senha do gerente, e o anterior deixa de valer. A resposta não leva o código (ela fica guardada com a
            // operação): ele sai uma vez só, pelo `codigo_de_recuperacao_ver`.
            "codigo_de_recuperacao_gerar" => {
                use crate::troca::protocolo4::{acao, hex};
                let revisao = dados["revisao"].as_str().unwrap_or_default().to_owned();
                let d: SenhaDoGerente = ler(dados)?;
                let eu = sessao.usuario_id.as_str();
                for _ in 0..2 {
                    // Na segunda volta, a própria sessão pode ter mudado.
                    self.atualizar_sessao()?;
                    self.conta_da_sessao()?;
                    let aberta = self.abrir_acao_de_gerente(&d.senha, acao::Quem::SoDoUsuario(eu), "senha")?;
                    let previa = codigo_da_conta::antes_da_acao(&aberta)?;
                    if !previa.ultima.is_empty() && previa.revisao != revisao {
                        return Ok(json!({ "previa": previa }));
                    }
                    let novo = codigo_da_conta::preparar(&self.banco.conn, &aberta, None)?;
                    drop(aberta);
                    #[cfg(test)]
                    antes_de_gravar_a_saida();
                    let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                    // N-14: a conta mudou no meio: confere de novo, uma vez.
                    if !codigo_da_conta::gravar(&tx, &novo)? {
                        continue;
                    }
                    auditoria::registrar(
                        &tx,
                        &disp,
                        Some(eu),
                        "usuario.alterar",
                        "usuario",
                        eu,
                        &[CODIGO_NOVO.into()],
                    )?;
                    let resposta = json!({ "codigoPendente": true });
                    crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                    tx.commit()?;
                    self.vai_mostrar(&novo);
                    // A senha é a mesma, num conjunto de cadeados novo: a avaliação dela (F-17) acompanha.
                    if let Ok(u) = usuarios::buscar(&self.banco.conn, eu) {
                        let _ =
                            usuarios::avaliar_no_login(&self.banco.conn, &u, &d.senha, Some(&hex(&novo.cadeados())));
                    }
                    return Ok(resposta);
                }
                Err(Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))
            }
            // 017 (T007, R3): o que a tela diz antes de pedir a senha para gerar um código novo.
            "codigo_de_recuperacao_previa" => {
                let conta = self.conta_da_sessao()?;
                let estado = crate::troca::protocolo4::acao::estado_em_memoria(&self.banco.conn)?
                    .ok_or_else(|| Erro::validacao("Entre novamente para conferir sua conta."))?;
                Ok(json!(codigo_da_conta::antes_de_gerar(&estado, &conta)?))
            }
            // 017 (T007, N-17): o "Anotei" do código que a tela recebeu. Até ele, o código não conta como guardado.
            "codigo_de_recuperacao_anotado" => {
                let vigente = self.sessao.as_ref().filter(|s| s.gerente).and_then(|s| s.conta);
                if let Some(conta) =
                    self.conta_do_codigo.filter(|c| Some(*c) == vigente && self.codigo_a_mostrar.is_none())
                {
                    codigo_da_conta::anotado(&self.banco.conn, &conta)?;
                    self.conta_do_codigo = None;
                    self.conteudo_cartao = None;
                }
                Ok(Value::Null)
            }
            "caixas_conhecidos" => Ok(json!({
                "caixas": sync::caixas_conhecidos(&self.banco.conn)?,
                "prazoDias": sync::PRAZO_COMPATIBILIDADE_DIAS,
            })),
            "caixa_retirar" => {
                let escolhido = gerente_escolhido(&dados);
                let d: CaixaDaLoja = ler(dados)?;
                let caminho = self.banco.caminho.clone().unwrap_or_default();
                // 010 (T006a, P5; §6): a retirada pede a senha de um gerente; a loja e a conta dele a assinam. Não barra
                // por pendência (a tela avisa antes). (T006b, P4: a retirada de antes, pela identidade deste caixa e o
                // bloqueio por identificador, saiu.)
                let acao =
                    self.abrir_acao_de_gerente(&d.senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
                // C2R3-1 (R3 da 2C): uma transação só (a marca da operação é atômica com um commit).
                let tx = self.banco.conn.transaction()?;
                sync::retirar_caixa_beta(&tx, &caminho, &acao, &d.dispositivo, &d.chave, &d.motivo)?;
                // B-8 da revisão 18: quem age é o gerente cuja senha abriu a ação (H8).
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&acao.usuario_id),
                    "caixa.retirar",
                    "sync_par",
                    &d.dispositivo,
                    &[format!("Caixa retirado da loja · {}", texto::limpar(&d.motivo))],
                )?;
                let resposta = json!(sync::caixas_conhecidos(&tx)?);
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            // T012 (DT-P4-32): o convite de uso único para o caixa novo (10 minutos). O
            // gerente vai pelo identificador (assinado na aprovação e na auditoria). Sem
            // a chave da operação de propósito: a resposta guardada levaria o segredo.
            "p4_gerar_convite" => {
                let escolhido = gerente_escolhido(&dados);
                let d: ConviteNovo = ler(dados)?;
                let caminho = self.caminho_p4()?;
                let ip = endereco_local();
                let endereco =
                    if ip.is_empty() { String::new() } else { format!("{ip}:{}", crate::portatil::portas().0) };
                let conn = &self.banco.conn;
                // 010 (T006a, §6): o convite pede a senha do gerente.
                let acao =
                    self.abrir_acao_de_gerente(&d.senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
                let c =
                    sync::gerar_convite(conn, &caminho, &acao, &d.codigo_pedido, &d.nome, &acao.usuario_id, &endereco)?;
                let qr = crate::troca::protocolo4::canal::qr_svg_data_uri(&c.payload_qr)?;
                Ok(json!({
                    "id": c.id,
                    "convite": c.segredo,
                    "codigoPedido": c.codigo_pedido,
                    "nome": c.nome_caixa,
                    "expiraEm": c.expira_em,
                    "expiraEmTexto": hora_local(conn, &c.expira_em)?,
                    "qr": qr,
                    "endereco": endereco,
                }))
            }
            "p4_cancelar_convite" => {
                let d: ConviteEscolhido = ler(dados)?;
                crate::troca::protocolo4::cofre::cancelar_convite(&self.banco.conn, &d.id, &sessao.usuario_id)?;
                self.convites_na_tela()
            }
            "p4_convites" => self.convites_na_tela(),
            // 010 (T009, P3): os gerentes que aprovaram computadores (para "retirar tudo o que a conta aprovou").
            "p4_gerentes_que_aprovaram" => Ok(json!(sync::gerentes_que_aprovaram(&self.banco.conn)?)),
            // T013 (DT-P4-42, N-04): identidade nova, só quando a deste computador não
            // abre (o núcleo recusa a que abre). Abre o cofre: caminho demorado.
            "p4_gerar_identidade_nova" => {
                let d: IdentidadeNova = ler(dados)?;
                let caminho = self.caminho_p4()?;
                Ok(json!(sync::gerar_identidade_nova(
                    &self.banco.conn,
                    &caminho,
                    &sessao.usuario_id,
                    d.confirmar_retirado,
                )?))
            }
            // T012 (DT-P4-33): o caixa que já é da loja (atualizou para a 0.9.19 e não é a
            // raiz) recebe a aprovação pelo convite. Rede e identidade: caminho demorado.
            "p4_aprovar_este_caixa" => {
                let d: EntrarComConvite = ler(dados)?;
                let enderecos = enderecos_digitados(&d.enderecos)?;
                let caminho = self.caminho_p4()?;
                sync::aprovar_este_caixa_com_convite(&caminho, &d.convite, &enderecos)?;
                self.reiniciar_motor_sync();
                self.sync_ler()
            }
            // 010 (T006a, P6; G1, H1, I3): "aprovar este mesmo computador" numa loja da Beta, com a senha do gerente:
            // só quando não sobra outro computador autorizado (os fantasmas já retirados). Abre a identidade: caminho
            // demorado.
            "p4_aprovar_este_computador" => {
                let escolhido = gerente_escolhido(&dados);
                let d: SenhaDoGerente = ler(dados)?;
                let caminho = self.caminho_p4()?;
                let acao =
                    self.abrir_acao_de_gerente(&d.senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
                let tx = self.banco.conn.transaction()?;
                sync::aprovar_este_computador(&tx, &caminho, &acao)?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&acao.usuario_id),
                    "p4_aprovar_este_computador",
                    "caixa",
                    &disp,
                    &[],
                )?;
                tx.commit()?;
                self.reiniciar_motor_sync();
                self.sync_ler()
            }
            // 010 (T006a, P5; H6, I12): "retirar tudo o que a conta aprovou", com a senha de um gerente. A chave
            // deste computador fica de fora (e a resposta avisa); com a lista vazia, nada é gravado.
            "p4_retirar_aprovados_por" => {
                let escolhido = gerente_escolhido(&dados);
                let d: RetirarDaConta = ler(dados)?;
                let caminho = self.caminho_p4()?;
                let acao =
                    self.abrir_acao_de_gerente(&d.senha, quem_do_pedido(escolhido.as_deref(), sessao), "senha")?;
                let tx = self.banco.conn.transaction()?;
                let r = sync::retirar_aprovados_por_beta(&tx, &caminho, &acao, &d.conta, &d.motivo)?;
                if r.chaves > 0 {
                    auditoria::registrar(
                        &tx,
                        &disp,
                        Some(&acao.usuario_id),
                        "caixa.retirar",
                        "caixa",
                        &d.conta,
                        &[format!(
                            "{} computador(es) aprovado(s) por este gerente · {}",
                            r.chaves,
                            texto::limpar(&d.motivo)
                        )],
                    )?;
                }
                tx.commit()?;
                // Revisão 34, B-30: o aviso completo (quantos saíram e, se for o caso, por que este ficou).
                let aviso = crate::troca::protocolo4::retirada::texto_da_retirada_da_conta(r.chaves, r.ficou_a_propria);
                Ok(
                    json!({ "retirados": r.chaves, "aviso": aviso, "caixas": sync::caixas_conhecidos(&self.banco.conn)? }),
                )
            }
            "pendencias_listar" => Ok(json!(sync::pendencias_da_troca(&self.banco.conn)?)),
            // Simultaneidade › Histórico (0.9.15): só leitura.
            "troca_historico" => Ok(json!(sync::historico_da_troca(&self.banco.conn, 200)?)),
            "auditoria_listar" => {
                let eu = config::ler(&self.banco.conn, "dispositivo_id")?.unwrap_or_default();
                let mut nomes: std::collections::HashMap<String, String> =
                    sync::caixas_conhecidos(&self.banco.conn)?.into_iter().map(|c| (c.dispositivo, c.nome)).collect();
                nomes.insert(eu, config::nome_caixa(&self.banco.conn)?);
                let apenas = (!self.pode_ler("historico_comissoes", sessao)?).then_some(sessao.usuario_id.as_str());
                let lista: Vec<Value> = auditoria::recentes_para(&self.banco.conn, 300, apenas)?
                    .into_iter()
                    .map(|r| {
                        let caixa = nomes.get(&r.dispositivo).cloned().unwrap_or_default();
                        let mut v = json!(r);
                        v["caixa"] = json!(caixa);
                        v
                    })
                    .collect();
                Ok(json!(lista))
            }
            "pendencia_arquivar" => {
                let d: Estorno = ler(dados)?;
                let tx = self.banco.conn.transaction()?;
                sync::arquivar_pendencia(&tx, &d.id, &d.motivo, &sessao.usuario_id)?;
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "pendencia.arquivar",
                    "sync_pendencia",
                    &d.id,
                    &[format!("Pendência da troca de dados arquivada · {}", texto::limpar(&d.motivo))],
                )?;
                let resposta = json!(sync::pendencias_da_troca(&tx)?);
                crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
                tx.commit()?;
                Ok(resposta)
            }
            "pendencias_reaplicar" => {
                let n = sync::reaplicar_pendencias(&mut self.banco.conn)?;
                Ok(json!({ "aplicadas": n, "pendencias": sync::pendencias_da_troca(&self.banco.conn)? }))
            }

            "impressao" => {
                let d: Impressao = ler(dados)?;
                let acesso = self.acesso_do_impresso(&d.tipo, sessao, true)?;
                let ver_comissoes = d.tipo == "caixa" && self.impressao_revelada("comissao")?;
                montar_impresso(
                    &self.banco.conn,
                    self.banco.caminho.as_deref(),
                    &sessao.usuario_id,
                    d,
                    acesso,
                    ver_comissoes,
                )
            }

            // Sincronização
            "sync_salvar" => {
                let d: AjustesSync = ler(dados)?;
                // FALHA-01: ligar a troca de dados é do gerente (o primeiro caixa liga sozinho, com o gerente dele);
                // R9 / D-AUD-9 (decisão do proprietário, 25/11/2026): desligar também, mesmo com as Configurações
                // liberadas para todos. Os endereços continuam em Configurações. T006b (D15): a senha da rede saiu.
                let atual = sync::ajustes(&self.banco.conn)?;
                let muda_rede = d.ligado != atual.ligado;
                if muda_rede && !sessao.gerente && !self.liberada_esta_chamada(sessao) {
                    return Err(Erro::campo(
                        "gerente",
                        "Só o gerente pode ligar ou desligar a troca de dados. Peça para o gerente digitar a senha.",
                    ));
                }
                // 0915-K: tudo numa transação (endereço inválido não deixa as
                // interfaces gravadas pela metade).
                let tx = self.banco.conn.transaction()?;
                if let Some(nomes) = &d.interfaces {
                    sync::salvar_interfaces(&tx, nomes)?;
                }
                sync::salvar_ajustes(&tx, d.ligado, &d.enderecos)?;
                // B-N4 da revisão R2 (R9): ligar e desligar ficam no histórico, também quando é o próprio gerente.
                let mut mudancas: Vec<&str> = Vec::new();
                if d.ligado != atual.ligado {
                    mudancas.push(if d.ligado { "troca.ligar" } else { "troca.desligar" });
                }
                for acao in mudancas {
                    auditoria::registrar(
                        &tx,
                        &self.banco.dispositivo,
                        Some(&sessao.usuario_id),
                        acao,
                        "config",
                        "sync",
                        &[format!("Por {}", sessao.nome)],
                    )?;
                }
                tx.commit()?;
                if d.ligado {
                    self.reiniciar_motor_sync();
                } else {
                    self.aguardar_fechamento_portas_sync();
                }
                self.sync_ler()
            }
            "sync_tentar_novamente" => self.sync_tentar_novamente(),

            // Backup
            "backup_ler" => backup::resumo(&self.banco.conn, self.banco.caminho.as_deref(), true),
            "backup_salvar" => {
                if let Some(pausa) = dados.get("retomarLimpeza").and_then(Value::as_str) {
                    if !sessao.gerente && !self.liberada_esta_chamada(sessao) {
                        return Err(Erro::campo(
                            "gerente",
                            "Peça a senha de um gerente para retomar a limpeza dos backups.",
                        ));
                    }
                    backup::retomar_limpeza(&self.banco.conn, pausa)?;
                    return backup::resumo(&self.banco.conn, self.banco.caminho.as_deref(), false);
                }
                let d: backup::AjustesEntrada = ler(dados)?;
                backup::salvar_ajustes(&self.banco.conn, self.banco.caminho.as_deref(), &d)?;
                backup::resumo(&self.banco.conn, self.banco.caminho.as_deref(), true)
            }
            "backup_agora" => {
                backup::agora(self.caminho_banco()?)?;
                backup::resumo(&self.banco.conn, self.banco.caminho.as_deref(), false)
            }
            "backup_conectar_drive" => {
                backup::conectar_drive(self.caminho_banco()?)?;
                Ok(Value::Null)
            }
            "backup_desligar_drive" => {
                backup::desligar_drive(&self.banco.conn)?;
                backup::resumo(&self.banco.conn, self.banco.caminho.as_deref(), true)
            }
            "backup_nuvem_lista" => Ok(json!(backup::listar_nuvem(&self.banco.conn)?)),
            "backup_conferir" => {
                let d: Restaurar = ler(dados)?;
                self.esperar_senha_da_copia(self.banco.em_modo_seguro())?;
                let r = backup::conferir(&self.banco.conn, std::path::Path::new(&d.arquivo), &d.senha);
                self.contar_senha_da_copia(&r, &d.senha, Some(sessao), "conferir uma cópia")?;
                Ok(json!(r?))
            }
            "backup_restaurar" => {
                let escolhido = gerente_escolhido(&dados);
                let d: Restaurar = ler(dados)?;
                let autor = self.permissoes(sessao).0.autor_da_chamada().cloned();
                let gerente = |conn: &rusqlite::Connection| {
                    if sessao.gerente_vigente(conn)? {
                        return Ok(sessao.usuario_id.clone());
                    }
                    if let Some(a) = autor.as_ref().filter(|a| a.vigente(conn).unwrap_or(false)) {
                        return Ok(a.id.clone());
                    }
                    Err(erro_confirme_com_a_senha("gerente"))
                };
                if !reparo && !d.conferencias.is_empty() {
                    gerente(&self.banco.conn)
                        .map_err(|e| crate::nota_fiscal::conferencia::pedir_confirmacao(&d.conferencias, e))?;
                }
                let caminho = self.banco.caminho.clone();
                // A3: no modo seguro, restaurar é a saída. Só para isso o banco
                // deixa de ser só leitura (a cópia de antes sai como cópia para
                // o suporte); depois volta a ser, até fechar e abrir de novo,
                // quando o banco restaurado é conferido.
                let seguro = self.banco.em_modo_seguro();
                self.esperar_senha_da_copia(seguro)?;
                if seguro {
                    self.banco.conn.pragma_update(None, "query_only", false)?;
                }
                // M-04: o registro na auditoria vai na transação que termina
                // a restauração (também se ela terminar ao abrir).
                let r = backup::restaurar_conferindo(
                    &mut self.banco.conn,
                    caminho.as_deref(),
                    &d.arquivo,
                    d.nuvem,
                    &d.senha,
                    Some(&sessao.usuario_id),
                    Some(backup::ConferenciaFiscal {
                        escolhas: &d.conferencias,
                        gerente: &gerente,
                        reparo,
                        escolhido: escolhido.as_deref(),
                    }),
                );
                let conferido = seguro && r.is_ok() && crate::banco::conferir_integridade(&self.banco.conn).is_ok();
                if seguro {
                    self.banco.conn.pragma_update(None, "query_only", true)?;
                }
                // O banco foi trocado mas a restauração não terminou: até
                // fechar e abrir (quando ela termina), nada é gravado.
                if r.is_err() && caminho.as_deref().is_some_and(crate::banco::restauracao_pela_metade) {
                    self.comprometido = true;
                    self.sessao = None;
                    self.liberacoes.clear();
                } else if r.is_err() || seguro {
                    // Depois do sucesso o banco é outro. Não gravar nele dados da sessão anterior.
                    self.contar_senha_da_copia(&r, &d.senha, Some(sessao), "restaurar uma cópia")?;
                }
                let info = r?;
                // QT-1b: as aberturas que vieram no backup ficaram encerradas (`depois_de_restaurar`); daqui em
                // diante é uma abertura nova do banco restaurado.
                self.por_entregar.clear();
                if !seguro {
                    match crate::operacoes::abrir_sessao(&self.banco.conn) {
                        Ok(n) => self.abertura = n,
                        Err(e) => crate::registro::anotar(&format!("QT-1b: abertura depois de restaurar: {e}")),
                    }
                }
                // Os usuários podem ser outros agora: entra de novo.
                self.sessao = None;
                let mut v = json!(info);
                if seguro {
                    v["reabrir"] = json!(true);
                    v["conferido"] = json!(conferido);
                }
                Ok(v)
            }

            "ufs_listar" => Ok(json!({ "ufs": documento::UFS })),
            "config_ler" => {
                let ve = self.ve_custos(sessao)?;
                self.config_ler(ve)
            }
            "config_salvar" => {
                let mut d: config::ConfigEntrada = ler(dados)?;
                // D-09: o lucro sugerido das tabelas é regra de preço.
                let ve = self.ve_custos(sessao)?;
                if !ve {
                    config::manter_lucro(&self.banco.conn, &mut d)?;
                }
                // 0.9.20 (dono, 20/12/2026): o lucro sugerido vale também para as peças já cadastradas, menos as de
                // preço mudado à mão. Mesmo o gerente conectado confere a prévia.
                // O plano é refeito na transação e tem de ser o mesmo.
                let comecou = Instant::now();
                let regras = config::mudancas_nos_lucros(&self.banco.conn, &d.tabelas)?;
                let plano = precos::Plano::mudar(&self.banco.conn, regras)?;
                if plano.precisa_confirmar() {
                    plano.conferir_previa(&d.previa_precos)?;
                    if !sessao.gerente {
                        self.exigir_senha("precos", sessao)?;
                    }
                }
                #[cfg(test)]
                precos::antes_de_aplicar(&self.banco.conn);
                let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
                let mut acesso = Permissoes {
                    liberacoes: &mut self.liberacoes,
                    deixou_de_ser_gerente: &mut self.deixou_de_ser_gerente,
                    chamada: self.chamada.as_ref(),
                    sessao,
                };
                acesso.conferir_sessao_ativa(&tx)?;
                acesso.exigir(&tx, "configuracoes")?;
                if ve != acesso.pode_sem_senha(&tx, "resultados")? {
                    return Err(Erro::validacao("As permissões mudaram. Abra as configurações de novo."));
                }
                if plano.precisa_confirmar() && !sessao.gerente {
                    acesso.exigir_senha(&tx, "precos")?;
                }
                let autorizado = sessao.gerente || acesso.liberada_esta_chamada();
                if !autorizado {
                    for (valor, servico) in [(&d.desconto_peca, false), (&d.desconto_servico, true)] {
                        if let Some(valor) = valor {
                            if crate::numeros::ler_percentual(valor).ok()
                                != Some(config::limite_desconto(&tx, servico)?)
                            {
                                return Err(Erro::campo(
                                    "precos",
                                    "Peça a senha de um gerente para mudar o limite de desconto.",
                                ));
                            }
                        }
                    }
                }
                let regras = config::mudancas_nos_lucros(&tx, &d.tabelas)?;
                let mudou_a_regra = !regras.is_empty();
                let agora = precos::Plano::mudar(&tx, regras)?;
                if agora.carimbo() != plano.carimbo() {
                    return Err(Erro::campo(precos::CAMPO_PREVIA, precos::TEXTO_PREVIA_MUDOU));
                }
                config::salvar(&tx, &d)?;
                receber::salvar_taxas(&tx, &d.crediario_multa, &d.crediario_juros, &d.crediario_carencia)?;
                if mudou_a_regra {
                    agora.gravar(&tx, &disp, &sessao.usuario_id, comecou, precos::PRAZO)?;
                }
                crate::dados::operacao_inteira::numerar(&tx)?;
                tx.commit()?;
                self.config_ler(ve)
            }

            _ => Err(Erro::Interno(format!("comando desconhecido: {comando}"))),
        }
    }

    fn caminho_banco(&self) -> Resultado<std::path::PathBuf> {
        self.banco.caminho.clone().ok_or_else(|| Erro::validacao("Backup só funciona com o banco num arquivo."))
    }

    /// T012: o protocolo 4 guarda a identidade ao lado do banco: precisa dele num arquivo.
    fn caminho_p4(&self) -> Resultado<std::path::PathBuf> {
        self.banco
            .caminho
            .clone()
            .ok_or_else(|| Erro::validacao("A segurança da troca entre caixas só funciona com o banco num arquivo."))
    }

    /// T012 (DT-P4-32): os convites ativos para a tela do gerente, sem o segredo, com
    /// o nome de quem gerou e a hora em que vence.
    fn convites_na_tela(&self) -> Resultado<Value> {
        let conn = &self.banco.conn;
        let mut lista = Vec::new();
        for c in sync::convites_ativos(conn)? {
            let gerente = usuarios::buscar(conn, &c.gerente).map(|u| u.nome).unwrap_or_else(|_| c.gerente.clone());
            lista.push(json!({
                "id": c.id,
                "codigoPedido": c.codigo_pedido,
                "nome": c.nome_caixa,
                "gerente": gerente,
                "expiraEm": c.expira_em,
                "expiraEmTexto": hora_local(conn, &c.expira_em)?,
            }));
        }
        Ok(json!(lista))
    }

    fn reiniciar_motor_sync(&mut self) {
        let Some(caminho) = self.banco.caminho.clone() else { return };
        if let Some(m) = &mut self._motor {
            let (tcp, udp) = crate::portatil::portas();
            m.tentar_novamente(&caminho, tcp, udp);
        } else {
            crate::supervisao::reiniciar(&caminho);
        }
        if self._motor.is_some() {
            let fim = std::time::Instant::now() + Duration::from_millis(260);
            while std::time::Instant::now() < fim {
                let s = crate::supervisao::situacao(&caminho);
                let abriu = self._motor.as_ref().and_then(|m| m.portas(Duration::from_millis(20))).is_some();
                if abriu || s.com_falha() {
                    break;
                }
            }
        }
    }

    fn aguardar_fechamento_portas_sync(&self) {
        let Some(caminho) = &self.banco.caminho else { return };
        crate::supervisao::reiniciar(caminho);
        if let Some(m) = &self._motor {
            let fim = std::time::Instant::now() + Duration::from_millis(450);
            while std::time::Instant::now() < fim {
                if !m.alguma_porta_aberta() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    fn sync_tentar_novamente(&mut self) -> Resultado<Value> {
        self.reiniciar_motor_sync();
        self.sync_ler()
    }

    fn sync_ler(&self) -> Resultado<Value> {
        let conn = &self.banco.conn;
        let a = sync::ajustes(conn)?;
        let usuarios = usuarios::quantidade(conn)?;
        // O-3 / RVI-02 / DP-31 / RD-B: tarefas da troca de dados que não estão rodando.
        // Servidor e anúncio só valem com a troca ligada e falando o protocolo 4; puxada vale sempre.
        let ativa = sync::troca_ativa(conn, &a);
        let mut pares = sync::pares(conn)?;
        if let Some(motor) = self._motor.as_ref().filter(|_| ativa) {
            motor.informar_bluetooth(conn, &mut pares)?;
        }
        let vale = |(n, _): &&(&'static str, String)| ativa || *n == "puxada";
        let situacao = self.banco.caminho.as_deref().map(crate::supervisao::situacao).unwrap_or_default();
        let paradas: Vec<_> = situacao.paradas.iter().filter(vale).collect();
        let tentando: Vec<_> = situacao.tentando.iter().filter(vale).collect();
        let (pt, pu) = crate::portatil::portas();
        let ocupante = self.banco.caminho.as_deref().and_then(|c| sync::ocupante_em_conflito(c, pt, pu));
        let falhas: Vec<Value> = paradas
            .iter()
            .map(|t| (*t, "parada"))
            .chain(tentando.iter().map(|t| (*t, "tentando")))
            .map(|((n, motivo), qual)| {
                json!({
                    "tarefa": crate::supervisao::nome_para_tela(n),
                    "situacao": qual,
                    "motivo": motivo,
                })
            })
            .collect();
        Ok(json!({
            "ligado": a.ligado,
            "funcionando": ativa && falhas.is_empty(),
            "ocupantePorta": ocupante,
            "enderecos": a.enderecos.join(", "),
            // E6-1 (T002 da 009): o IP de cada nome digitado, resolvido no último ciclo (ou o erro).
            "nomesResolvidos": nomes_para_a_tela(&a.enderecos, sync::nomes_resolvidos(), ativa),
            "interfaces": a.interfaces.join(", "),
            "interfacesIgnoradas": sync::interfaces_ignoradas(&a.interfaces),
            // E6-1 (T003 da 009): as VPNs de camada 3 deste computador, só para informar.
            "vpns": crate::rede_local::vpns(&crate::rede_local::listar_para_vpns().unwrap_or_default())
                .into_iter()
                .map(|(nome, ip)| json!({ "nome": nome, "ip": ip.to_string() }))
                .collect::<Vec<_>>(),
            "caixa": a.nome,
            "pares": pares,
            "meuEndereco": endereco_local(),
            "porta": pt,
            "usuarios": usuarios,
            // H24 (DP-28): no meio de uma entrada numa loja (sem usuários),
            // já chegou algum dado de outro caixa. Desistir apagaria o que
            // chegou: a seta e o Esc do Juntar perguntam antes. Só lê (a
            // mesma conta da desistência, `loja::recebeu_de_outro`); num caixa
            // com usuários é sempre false, sem ler o registro das alterações.
            "chegouDado": usuarios == 0 && crate::loja::recebeu_de_outro(conn)?,
            "pendencias": config::ler(conn, "sync_pendencias")?.and_then(|t| t.parse::<i64>().ok()).unwrap_or(0),
            "quebradas": config::ler(conn, "sync_quebradas")?.and_then(|t| t.parse::<i64>().ok()).unwrap_or(0),
            "atrasadas": config::ler(conn, "sync_atrasadas")?.and_then(|t| t.parse::<i64>().ok()).unwrap_or(0),
            "referencias": sync::referencias(conn)?,
            // O-3: tarefas da troca de dados que caíram (a tela não diz que
            // está tudo bem com o motor parado).
            "tarefasParadas": paradas.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            // RVI-02: o que não está rodando agora, com o motivo.
            "tarefasComFalha": falhas,
            // T012 (DT-P4-36): o protocolo 4 neste caixa (só pelo banco).
            "p4": sync::situacao_p4(conn)?,
        }))
    }

    fn reparar_registro_na_entrada(&self) -> bool {
        use crate::troca::protocolo4::guardado;
        self.sessao.is_none() && guardado::raiz(&self.banco.conn).is_err_and(|e| guardado::e_registro_ilegivel(&e))
    }

    fn estado(&self) -> Resultado<Value> {
        let conn = &self.banco.conn;
        let tema = tema_da_tela(conn)?;
        let movimento_reduzido = movimento_reduzido_da_tela(conn)?;
        // 010 (T017, B-5): ao titular da conta que entrou, o aviso de que a troca de senha feita aqui não valeu.
        let senha_nova_nao_valeu = match self.sessao.as_ref().and_then(|s| s.conta.as_ref()) {
            Some(conta) if crate::troca::protocolo4::acao::senha_nova_nao_valeu(conn, conta)? => {
                Some(crate::troca::protocolo4::acao::TEXTO_SENHA_NOVA_NAO_VALEU)
            }
            _ => None,
        };
        // 017 (T007, M-6): o mesmo aviso para o código de recuperação trocado aqui.
        let codigo_nao_valeu = match self.sessao.as_ref().and_then(|s| s.conta.as_ref()) {
            Some(conta) => codigo_da_conta::aviso(conn, conta)?,
            None => None,
        };
        let saida_esperando = match self.sessao.as_ref().and_then(|s| s.conta.as_ref()) {
            Some(conta) => crate::troca::protocolo4::acao::aviso_de_espera(conn, conta)?,
            None => None,
        };
        Ok(json!({
            "primeiraVez": usuarios::quantidade(conn)? == 0,
            "repararRegistro": self.reparar_registro_na_entrada(),
            // FALHA-01: no meio de uma entrada numa loja (a tela volta para ela).
            "juntando": crate::loja::juntando(conn)?,
            "loja": config::nome_loja(conn)?,
            "caixa": config::nome_caixa(conn)?,
            "geracaoBusca": self.sessao.as_ref().map(|_| &self.geracao_busca),
            "usuario": self.sessao.as_ref().map(|s| json!({ "id": s.usuario_id, "nome": s.nome, "gerente": s.gerente })),
            "versao": VERSAO,
            "etapa": menu::ETAPA_ATUAL,
            "validadeOrcamento": config::validade_orcamento(conn)?,
            "tema": tema,
            "escuro": tema_escuro(tema),
            "movimentoReduzido": movimento_reduzido,
            // A3: banco com defeito de integridade: modo seguro (o defeito; null = normal).
            "modoSeguro": self.banco.defeito,
            "senhaNovaNaoValeu": senha_nova_nao_valeu,
            "codigoNaoValeu": codigo_nao_valeu,
            // 017 (T007): há um código de recuperação para mostrar agora (ele mesmo só sai pelo `ver`).
            "codigoPendente": self.codigo_a_mostrar.is_some(),
            // 017 (T006; desenho v2 §2.1): a saída que a pessoa pediu espera a loja ter outro gerente.
            "saidaEsperando": saida_esperando,
        }))
    }

    fn configurar_inicio(&mut self, d: Inicio) -> Resultado<Value> {
        if usuarios::quantidade(&self.banco.conn)? > 0 {
            return Err(Erro::validacao("O Rustinho já foi configurado neste computador."));
        }
        // FALHA-01 (V01a): uma loja nova não nasce em cima de uma entrada pela
        // metade numa loja que já existe (troca ligada, senha da rede, dados
        // de outro caixa). Primeiro desiste dela.
        if crate::loja::juntando(&self.banco.conn)? {
            return Err(Erro::campo(
                "juntar",
                "Este computador começou a entrar numa loja que já existe. Para criar uma loja nova, volte e toque \
                 em \"Voltar\" na tela de entrar na loja (isso desfaz a tentativa).",
            ));
        }
        let loja = texto::limpar(&d.loja);
        let caixa = texto::limpar(&d.caixa);
        if texto::tamanho(&loja) > 80 {
            return Err(Erro::campo("loja", "O nome da loja pode ter no máximo 80 letras."));
        }
        config::validar_nome_caixa(&caixa)?;
        if d.senha != d.senha2 {
            return Err(Erro::campo("senha2", "As duas senhas não são iguais."));
        }
        let disp = self.banco.dispositivo.clone();
        // 010 (T005 P2, E2): a identidade deste computador, aberta antes da transação (pode levar segundos: o cofre do
        // sistema e o Argon2). Se ela não abrir, a loja não é criada e nada é gravado. Sem pasta de dados (banco em
        // memória, só nos testes; G6), a loja nasce sem a aprovação deste computador.
        let identidade = match self.banco.caminho.as_deref() {
            Some(c) => Some(
                crate::sync::identidade_deste_caixa(c)
                    .map_err(|_| Erro::validacao(crate::loja::TEXTO_IDENTIDADE_NAO_ABRIU))?,
            ),
            None => None,
        };
        let tx = self.banco.conn.transaction()?;
        config::gravar(&tx, "loja_nome", &loja)?;
        config::gravar(&tx, "caixa_nome", &caixa)?;
        // Quem configura a loja é gerente; a regra é a mesma para todos (pelo menos 4 caracteres).
        usuarios::exigir_politica(&tx, &d.senha, &d.nome, true, "senha")?;
        // 010 (T017, DA7): a linha nasce com o marcador; a senha só tranca o cadeado da conta (abaixo).
        let nomes = usuarios::NomesDasContas::default();
        let u = usuarios::criar_gerente_da_beta(&tx, &disp, &d.nome, &d.senha, true, &nomes)?;
        // Quem configura a loja é o gerente.
        usuarios::definir_gerente(&tx, &u.id, true)?;
        // Loja nova: este caixa distribui as faixas de códigos das peças e
        // fica com a primeira (1 a 99.999).
        faixas::comecar_loja(&tx)?;
        // 010 (T005 P2): a loja da Beta (a chave da loja, a linha-raiz, a conta do primeiro gerente com os cadeados da
        // senha e do código, e a aprovação deste computador), na mesma transação.
        let criada = crate::loja::criar_da_beta(
            &tx,
            &u.id,
            &d.senha,
            identidade.as_deref().map(|i| (i, disp.as_str(), caixa.as_str())),
        )?;
        // 017 (T007, N-17): com uma tela que confirma o "Anotei", o código da criação segue a regra dos outros.
        let versao_cartao = codigo_da_conta::versao_do_cartao(&tx, &criada.conta)?;
        if d.mostra_codigo {
            codigo_da_conta::vai_mostrar_o_da_criacao(&tx, &criada.conta)?;
        }
        auditoria::registrar(&tx, &disp, Some(&u.id), "usuario.criar", "usuario", &u.id, &[])?;
        usuarios::registrar_acesso(&tx, &u.id)?;
        crate::cadastros::sem_uso::relogio::anotar(&tx)?;
        tx.commit()?;
        self.liberacoes.clear();
        self.mudar_geracao_busca();
        self.sessao = Some(Sessao { usuario_id: u.id, nome: u.nome, gerente: true, conta: Some(criada.conta) });
        self.despedida = None;
        self.deixou_de_ser_gerente = false;
        self.saida_esperava = false;
        // O código de recuperação aparece uma vez, só para o primeiro gerente (doc 23 §4.5). T024c (RCOP): ele não vai
        // na resposta da criação; só sai pelo `codigo_de_recuperacao_ver`, que a janela principal chama logo depois da
        // entrada (revisão 31, A1) e que o entrega uma vez.
        // Parecer 113, M-3 (T023): o código fica guardado antes do `estado()`: se ele falhar, o código não se perde.
        self.codigo_a_mostrar = Some(crate::troca::protocolo4::loja::formatar_codigo(&criada.codigo));
        self.texto_do_codigo = codigo_da_conta::TEXTO_PRIMEIRO_CODIGO;
        self.conta_do_codigo = Some(criada.conta);
        self.versao_cartao = versao_cartao;
        self.conteudo_cartao = None;
        #[cfg(test)]
        if FALHAR_O_ESTADO_DA_CRIACAO.with(|f| f.replace(false)) {
            return Err(Erro::Interno("estado: falha de teste".into()));
        }
        self.estado()
    }

    /// A senha que abre uma cópia pode ser diferente da senha de gerente
    /// da loja. Conferir e restaurar consultam a mesma contagem de cópias.
    fn esperar_senha_da_copia(&mut self, em_memoria: bool) -> Resultado<()> {
        if !em_memoria {
            return self.esperar_se_errou("backup");
        }
        if let (n, Some(quando)) = self.erros_ao_restaurar {
            let passou = quando.elapsed().as_secs() as i64;
            if passou >= ESPERA_APOS_ERROS {
                self.erros_ao_restaurar = (0, None);
            } else if n >= TENTATIVAS_MAXIMAS {
                let faltam = ESPERA_APOS_ERROS - passou;
                return Err(Erro::campo(
                    "senha",
                    format!("Muitas senhas erradas. Espere {faltam} segundos e tente de novo."),
                ));
            }
        }
        Ok(())
    }

    fn contar_senha_da_copia(
        &mut self,
        resultado: &Resultado<backup::Info>,
        senha: &str,
        sessao: Option<&Sessao>,
        acao: &str,
    ) -> Resultado<()> {
        if let Err(e) = resultado {
            if e.nome_do_campo() != Some("senha") || senha.is_empty() {
                return Ok(());
            }
        }
        let Some(s) = sessao.filter(|_| !self.banco.em_modo_seguro()) else {
            self.erros_ao_restaurar = if resultado.is_ok() {
                (0, None)
            } else {
                (self.erros_ao_restaurar.0.saturating_add(1), Some(Instant::now()))
            };
            return Ok(());
        };
        if resultado.is_ok() {
            return usuarios::limpar_falhas(&self.banco.conn, "backup");
        }
        usuarios::anotar_falha(&self.banco.conn, "backup", ESPERA_APOS_ERROS)?;
        senha_errada_na_auditoria(&self.banco.conn, &self.banco.dispositivo, &s.usuario_id, &s.nome, acao)
    }

    /// Depois de muitas senhas erradas seguidas, espera um pouco (fica
    /// guardado no banco: fechar e abrir o programa não zera).
    fn esperar_se_errou(&self, id: &str) -> Resultado<()> {
        if let Some((quantidade, passou)) = usuarios::falhas(&self.banco.conn, id)? {
            if quantidade >= TENTATIVAS_MAXIMAS && passou < ESPERA_APOS_ERROS {
                let faltam = ESPERA_APOS_ERROS - passou;
                return Err(Erro::campo(
                    "senha",
                    format!("Muitas senhas erradas. Espere {faltam} segundos e tente de novo."),
                ));
            }
        }
        Ok(())
    }

    fn entrar(&mut self, mut d: Entrada) -> Resultado<Value> {
        self.esperar_se_errou(&d.id)?;
        // 010 (T017; §7.2): pelo caminho demorado, a derivação já rodou fora da linha da tela (`concluir_aperto`); aqui
        // só se grava (o `concluir_login` confere de novo, sem derivar, que nada mudou). Pelo direto, deriva aqui.
        let (login, novo) = match self.login_conferido.take() {
            Some(c) if c.id == d.id => {
                d.senha = c.senha;
                (c.login, c.novo)
            }
            Some(_) => return Err(Erro::campo("senha", "Digite a senha de novo.")),
            None => {
                let mostra_codigo = d.mostra_codigo && !self.banco.em_modo_seguro();
                conferir_login_em(&self.banco.conn, &d.id, &d.senha, mostra_codigo)?
            }
        };
        self.entrar_com(d, login, novo)
    }

    /// 010 (T017; §7.2): a parte do login que grava. Uma linha com conta nunca usa o `senha_hash`; a conta que ainda não
    /// chegou não sobe o contador.
    fn entrar_com(
        &mut self,
        d: Entrada,
        login: crate::troca::protocolo4::acao::Login,
        novo: Option<CodigoNovo>,
    ) -> Resultado<Value> {
        use crate::troca::protocolo4::acao::{self as acao, Login};
        // 017 (T005): a senha foi conferida fora da linha da tela; a pessoa pode ter saído ou sido desativada no meio.
        recusar_quem_nao_entra(&self.banco.conn, &d.id)?;
        let conferido = match login {
            Login::CaixaPorRetirada { conta, evento } => {
                acao::confirmar_caixa_por_retirada(&self.banco.conn, &d.id, &conta, &evento)
                    .map(|u| (u, None, None, None))
            }
            Login::PeloResumo => match usuarios::conferir_senha(&self.banco.conn, &d.id, &d.senha) {
                Ok(u) => Ok((u, None, None, None)),
                // A frase é um acréscimo: sem ela, a senha errada conta do mesmo jeito.
                Err(e) => Err(match acao::aviso_do_pedido_antigo(&self.banco.conn, &d.id).unwrap_or(None) {
                    Some(aviso) if e.nome_do_campo() == Some("senha") => {
                        Erro::campo("senha", format!("Senha errada. {aviso}"))
                    }
                    _ => e,
                }),
            },
            Login::AindaNaoChegou => return Err(Erro::campo("senha", acao::TEXTO_AINDA_NAO_CHEGOU)),
            Login::ContaTrocada => return Err(Erro::campo("senha", acao::TEXTO_CONTA_TROCADA)),
            // 017 (T005; revisão 04, A4): nenhuma das duas conta como senha errada.
            Login::SenhaAindaNaoVale => return Err(Erro::campo("senha", acao::TEXTO_SENHA_AINDA_NAO_VALE)),
            Login::SaiuDaLoja => return Err(Erro::campo("senha", acao::TEXTO_CONTA_SAIU_DA_LOJA)),
            Login::Errada { contas_demais } => {
                let mut texto = String::from("Senha errada.");
                // B-5: quem digitou a senha da troca que perdeu fica sabendo por quê.
                if acao::senha_nova_nao_valeu_de(&self.banco.conn, &d.id)? {
                    texto = format!("{texto} {}", acao::TEXTO_SENHA_NOVA_NAO_VALEU);
                }
                if contas_demais {
                    texto = format!("{texto} {}", acao::TEXTO_CONTAS_DEMAIS);
                }
                Err(Erro::campo("senha", texto))
            }
            Login::Abriu { conta, raiz, evento, .. } => {
                // No modo seguro a conferência vale e a lembrada e o B-5 não se gravam (como o acesso, abaixo).
                self.gravar_se_der(acao::concluir_login(&self.banco.conn, &d.id, &conta, &raiz, &evento))?;
                let novo = novo.filter(|n| self.gravou_o_codigo_da_entrada(n));
                // 017 (T007, R1): o aviso de que vale o código de outro computador fica nesta entrada, e não na próxima. Numa
                // tela que não o mostra, ele não conta como lido.
                if d.mostra_codigo {
                    if let Err(e) = codigo_da_conta::entrou(&self.banco.conn, &conta) {
                        crate::registro::anotar(&format!("código de recuperação na entrada: {e}"));
                    }
                }
                let cadeados = novo.as_ref().map_or(evento, CodigoNovo::cadeados);
                usuarios::buscar(&self.banco.conn, &d.id).map(|u| (u, Some(conta), Some(cadeados), novo))
            }
        };
        match conferido {
            Ok((u, conta, cadeados, novo)) => self.abrir_sessao(u, conta, &d.senha, cadeados, novo.as_ref()),
            Err(e) => {
                if e.nome_do_campo() == Some("senha") {
                    self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, &d.id, ESPERA_APOS_ERROS))?;
                }
                Err(e)
            }
        }
    }

    /// 017 (T007): o código `novo`, já gravado, fica na memória até a tela pedir (uma vez) e até o "Anotei".
    fn vai_mostrar(&mut self, novo: &CodigoNovo) {
        self.codigo_a_mostrar = Some(novo.para_mostrar());
        self.texto_do_codigo = novo.texto();
        self.conta_do_codigo = Some(novo.conta);
        self.versao_cartao = Some(novo.cadeados());
        self.conteudo_cartao = None;
    }

    /// 017 (T007): grava o código que a entrada vai mostrar. Nunca impede a entrada: se não der, a pessoa o recebe na
    /// próxima vez.
    fn gravou_o_codigo_da_entrada(&mut self, novo: &CodigoNovo) -> bool {
        let disp = self.banco.dispositivo.clone();
        let mut gravar = || -> Resultado<bool> {
            let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if !codigo_da_conta::gravar(&tx, novo)? {
                return Ok(false);
            }
            let eu = novo.usuario_id.as_str();
            auditoria::registrar(&tx, &disp, Some(eu), "usuario.alterar", "usuario", eu, &[CODIGO_NOVO.into()])?;
            tx.commit()?;
            Ok(true)
        };
        gravar().unwrap_or_else(|e| {
            crate::registro::anotar(&format!("código de recuperação na entrada: {e}"));
            false
        })
    }

    /// 017 (T007, K3 e K9; decisão M-13): quem esqueceu a senha entra com o nome e o código de recuperação, e cria uma
    /// senha. O código usado deixa de valer, e o novo aparece em seguida. O nome que não existe, o código errado, quem
    /// saiu, quem está inativo e o operador recebem a mesma resposta; os erros seguidos com o mesmo nome fazem esperar.
    fn entrar_com_codigo(&mut self, d: &EntradaComCodigo) -> Resultado<Value> {
        use crate::troca::protocolo4::{acao, contas};
        if d.senha_nova != d.senha_nova2 {
            return Err(Erro::campo("senhaNova2", "As duas senhas não são iguais."));
        }
        usuarios::exigir_politica(&self.banco.conn, &d.senha_nova, &d.nome, true, "senhaNova")?;
        let falta = codigo_da_conta::falta_esperar(&self.banco.conn, &d.nome)?;
        if falta > 0 {
            return Err(Erro::campo("codigo", codigo_da_conta::texto_da_espera(falta)));
        }
        let disp = self.banco.dispositivo.clone();
        for _ in 0..2 {
            // N-14: tudo o que deriva vem antes da transação.
            let Some(aberta) = codigo_da_conta::abrir(&self.banco.conn, &d.nome, &d.codigo)?
                .filter(|a| d.id.as_deref().is_none_or(|id| id == a.usuario_id))
            else {
                codigo_da_conta::anotar_erro(&self.banco.conn, &d.nome)?;
                return Err(Erro::campo("codigo", codigo_da_conta::TEXTO_NOME_E_CODIGO));
            };
            if !d.ciente && !codigo_da_conta::antes_da_acao(&aberta)?.ultima.is_empty() {
                return Ok(json!({ "entrou": false, "ultimaMudanca": codigo_da_conta::TEXTO_ULTIMA_MUDANCA }));
            }
            let novo = match codigo_da_conta::preparar(&self.banco.conn, &aberta, Some(&d.senha_nova)) {
                Err(e) if e.to_string() == contas::TEXTO_SEM_MUDANCAS => {
                    return Err(Erro::campo("codigo", codigo_da_conta::TEXTO_CODIGO_SEM_MUDANCAS));
                }
                outro => outro?,
            };
            drop(aberta);
            #[cfg(test)]
            antes_de_gravar_a_saida();
            let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            if !codigo_da_conta::gravar(&tx, &novo)? {
                continue;
            }
            codigo_da_conta::limpar_erros(&tx, &d.nome)?;
            let eu = novo.usuario_id.as_str();
            let detalhes = ["Senha trocada com o código de recuperação".to_string(), CODIGO_NOVO.to_string()];
            auditoria::registrar(&tx, &disp, Some(eu), "usuario.alterar", "usuario", eu, &detalhes)?;
            tx.commit()?;
            // A senha nova já vale. Daqui em diante nada vira erro: se a entrada não terminar, a pessoa entra com ela.
            return Ok(match self.entrar_depois_do_codigo(&novo, &d.senha_nova) {
                Ok(mut estado) => {
                    estado["entrou"] = json!(true);
                    estado
                }
                Err(e) => {
                    crate::registro::anotar(&format!("entrada com o código de recuperação: {e}"));
                    self.sessao = None;
                    self.codigo_a_mostrar = None;
                    self.conta_do_codigo = None;
                    json!({ "entrou": false, "usuarioId": eu, "texto": codigo_da_conta::TEXTO_ENTRE_COM_A_SENHA_NOVA })
                }
            });
        }
        Err(Erro::validacao(acao::TEXTO_OUTRA_MUDANCA))
    }

    fn entrar_depois_do_codigo(&mut self, novo: &CodigoNovo, senha: &str) -> Resultado<Value> {
        use crate::troca::protocolo4::{acao, guardado};
        #[cfg(test)]
        if FALHAR_O_ESTADO_DA_CRIACAO.with(|f| f.replace(false)) {
            return Err(Erro::Interno("entrada: falha de teste".into()));
        }
        if let Some(raiz) = guardado::raiz(&self.banco.conn)? {
            acao::concluir_login(&self.banco.conn, &novo.usuario_id, &novo.conta, &raiz, &novo.cadeados())?;
        }
        let u = usuarios::buscar(&self.banco.conn, &novo.usuario_id)?;
        self.abrir_sessao(u, Some(novo.conta), senha, Some(novo.cadeados()), Some(novo))
    }

    /// A sessão de quem acabou de provar quem é: a entrada registrada e o estado para a tela. `cadeados` é o conjunto que
    /// vale na conta, e `novo` é o código de recuperação já gravado, que a tela vai mostrar.
    fn abrir_sessao(
        &mut self,
        u: usuarios::Usuario,
        conta: Option<crate::troca::protocolo4::formato::Resumo>,
        senha: &str,
        cadeados: Option<crate::troca::protocolo4::formato::Resumo>,
        novo: Option<&CodigoNovo>,
    ) -> Resultado<Value> {
        use crate::troca::protocolo4::acao;
        self.gravar_se_der(usuarios::limpar_falhas(&self.banco.conn, &u.id))?;
        self.gravar_se_der(usuarios::registrar_acesso(&self.banco.conn, &u.id))?;
        // F-17: senha antiga fora da política só gera aviso e marcador;
        // nunca impede a entrada nem muda nada na senha ou nos backups.
        let cadeados = cadeados.map(|c| crate::troca::protocolo4::hex(&c));
        if let Ok(a) = usuarios::avaliar_no_login(&self.banco.conn, &u, senha, cadeados.as_deref()) {
            if let (true, Some(p)) = (a.nova, a.problema) {
                let _ = auditoria::registrar(
                    &self.banco.conn,
                    &self.banco.dispositivo,
                    Some(&u.id),
                    "usuario.senha_fora_da_politica",
                    "usuario",
                    &u.id,
                    &[format!("Senha fora da política: {}", p.resumo())],
                );
            }
        }
        self.gravar_se_der(auditoria::registrar(
            &self.banco.conn,
            &self.banco.dispositivo,
            Some(&u.id),
            "entrar",
            "usuario",
            &u.id,
            &[],
        ))?;
        let _ = self.gravar_se_der(
            crate::recuperacao::registrar_entrada(&self.banco.conn, &self.banco.dispositivo, &u.id).map(|_| ()),
        );
        self.liberacoes.clear();
        // Parecer 113, M-3 (T023): o código de recuperação de quem criou a loja não passa para outra entrada.
        self.codigo_a_mostrar = None;
        self.conta_do_codigo = None;
        let gerente = self.gerente_na_sessao(u.gerente, conta.is_some())?;
        self.despedida = None;
        self.deixou_de_ser_gerente = false;
        let saida = conta.as_ref().map(|c| acao::saida_da_conta(&self.banco.conn, c));
        self.saida_esperava = matches!(saida, Some(Ok(acao::SaidaDaConta::Esperando)));
        if let Some(novo) = novo {
            self.vai_mostrar(novo);
        }
        // 017 (T006; desenho v2 §2.1): a saída que esperava passou a valer. O aviso não impede a entrada.
        let saida_valeu = acao::aviso_na_entrada(&self.banco.conn, &u.id, conta.as_ref()).unwrap_or(None);
        // 017 (T008; desenho v2 §3.4): outro gerente criou uma conta no lugar desta. Também não impede a entrada.
        let substituida = conta.as_ref().and_then(|c| {
            crate::troca::protocolo4::substituta::aviso_na_entrada(&self.banco.conn, c).unwrap_or_else(|e| {
                crate::registro::anotar(&format!("a conta que substitui, na entrada: {e}"));
                None
            })
        });
        self.mudar_geracao_busca();
        self.sessao = Some(Sessao { usuario_id: u.id, nome: u.nome, gerente, conta });
        self.conferir_contas_paradas();
        let mut estado = self.estado()?;
        estado["saidaValeu"] = json!(saida_valeu);
        estado["contaSubstituida"] = json!(substituida);
        Ok(estado)
    }

    /// 0.9.20: a conferência dos operadores sem uso ([`contas_paradas`](crate::servico::contas_paradas)), na entrada e de tempos
    /// em tempos. Um erro só vai ao registro: a próxima vez tenta de novo.
    fn conferir_contas_paradas(&mut self) {
        if self.comprometido || self.banco.em_modo_seguro() {
            return;
        }
        let sessao = self.sessao.as_ref().map(|s| (s.usuario_id.as_str(), s.gerente));
        let mut conferir = || -> Resultado<()> {
            let tx = self.banco.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
            crate::servico::contas_paradas::conferir(&tx, &self.banco.dispositivo, sessao)?;
            Ok(tx.commit()?)
        };
        if let Err(e) = conferir() {
            crate::registro::anotar(&format!("contas sem uso: {e}"));
        }
    }

    /// Nome e papel podem ter mudado (por este ou por outro caixa).
    fn atualizar_sessao(&mut self) -> Resultado<()> {
        use crate::troca::protocolo4::acao::{saida_da_conta, SaidaDaConta};
        // Uma retirada que chegou de outro caixa também invalida senhas já digitadas.
        let agora = Instant::now();
        self.liberacoes.retain(|l| agora < l.ate() && l.autor().vigente(&self.banco.conn).unwrap_or(false));
        let Some((id, conta)) = self.sessao.as_ref().map(|s| (s.usuario_id.clone(), s.conta)) else {
            return Ok(());
        };
        let u = usuarios::buscar(&self.banco.conn, &id)?;
        // 0.9.20: quem está aqui dentro está usando a conta. Se outro computador, sem saber disso, a deu por parada, ela volta;
        // se não der para gravar agora, a pessoa continua do mesmo jeito.
        let em_uso = !u.ativo && crate::troca::protocolo4::acao::saiu_sem_uso(&self.banco.conn, &id).unwrap_or(false);
        if em_uso {
            self.conferir_contas_paradas();
        }
        // D-07: desativado (aqui ou em outro caixa): a sessão acaba na hora.
        if !u.ativo && !em_uso {
            let erro = sessao_que_acabou(&self.banco.conn, &id, self.saida_esperava);
            self.despedir();
            return Err(erro);
        }
        // 017 (T005; S14): a conta de gerente que entrou saiu (aqui ou em outro computador). A pessoa segue como operador;
        // para agir com outra conta de gerente (promovida de novo, por exemplo), ela entra de novo.
        let saida = match &conta {
            Some(c) => saida_da_conta(&self.banco.conn, c).unwrap_or_else(|e| {
                crate::registro::anotar(&format!("Não foi possível validar a gerência da sessão ({e})"));
                // Sem prova da conta, só restam as permissões comuns. A lista de
                // usuários ainda pode exibir os nomes para diagnosticar a falha.
                SaidaDaConta::Valeu
            }),
            None => SaidaDaConta::Nenhuma,
        };
        self.saida_esperava = saida == SaidaDaConta::Esperando;
        let conta_saiu = saida == SaidaDaConta::Valeu;
        let conta = conta.filter(|_| !conta_saiu);
        let gerente = self.gerente_na_sessao(u.gerente, conta.is_some())?;
        if let Some(s) = self.sessao.as_mut() {
            s.nome = u.nome;
            s.gerente = gerente;
            s.conta = conta;
        }
        if conta_saiu {
            self.deixou_de_ser_gerente = true;
            self.codigo_a_mostrar = None;
            self.conta_do_codigo = None;
        }
        Ok(())
    }

    /// 017: a sessão depois de uma gravação que já terminou. Nada aqui vira erro: o que a pessoa pediu está gravado, e a
    /// resposta diz isso. Se ela mesma não entra mais (a saída que esperava passou a valer com o gerente novo, ou ela se
    /// desativou), o próximo comando encerra a sessão e explica.
    fn acertar_sessao_depois_de_gravar(&mut self) {
        let Some(eu) = self.quem() else { return };
        let r = match usuarios::buscar(&self.banco.conn, &eu) {
            Ok(u) if !u.ativo => Ok(()),
            Ok(_) => self.atualizar_sessao(),
            Err(e) => Err(e),
        };
        if let Err(e) = r {
            crate::registro::anotar(&format!("a sessão depois de gravar: {e}"));
        }
    }

    /// 017 (T005): a sessão acaba sem a pessoa pedir "sair" (saiu da loja ou foi desativada). A tela dela ainda guarda o
    /// que estava preenchido ([`Self::quem_so_guarda`]).
    fn despedir(&mut self) {
        self.mudar_geracao_busca();
        self.fechar_olho();
        self.identidade_sessao = Arc::new(());
        self.sessao_inicio = Arc::new(());
        self.liberacoes.clear();
        self.codigo_a_mostrar = None;
        self.deixou_de_ser_gerente = false;
        self.saida_esperava = false;
        self.despedida = self.sessao.take().map(|s| Sessao { gerente: false, conta: None, ..s });
    }

    /// 017 (T005, "nada se perde"; desenho v2.2, A3 b): quem só pode guardar o rascunho do que estava preenchendo: a
    /// pessoa da sessão que acabou de acabar, ou a da sessão aberta que já está inativa. A tela guarda sozinha 600 ms
    /// depois da última tecla: esse guardar chega antes ou depois do comando que encerra a sessão, e nos dois casos o
    /// rascunho fica no nome da pessoa (um gerente o abre em Rascunhos).
    fn quem_so_guarda(&self) -> Resultado<Option<Sessao>> {
        match &self.sessao {
            None => Ok(self.despedida.clone()),
            Some(s) if !usuarios::buscar(&self.banco.conn, &s.usuario_id)?.ativo => {
                Ok(Some(Sessao { gerente: false, conta: None, ..s.clone() }))
            }
            Some(_) => Ok(None),
        }
    }

    /// 017 (T009): a conta de gerente da sessão de agora, para as ações do próprio gerente.
    fn conta_da_sessao(&mut self) -> Resultado<crate::troca::protocolo4::formato::Resumo> {
        if let Some(conta) = self.sessao.as_ref().filter(|s| s.gerente).and_then(|s| s.conta) {
            return Ok(conta);
        }
        Err(Erro::validacao(if std::mem::take(&mut self.deixou_de_ser_gerente) {
            crate::troca::protocolo4::acao::TEXTO_DEIXOU_DE_SER_GERENTE
        } else {
            TEXTO_SO_PARA_GERENTES
        }))
    }

    /// 017 (T004; desenho v2.1, N-14): abre a ação com a senha do próprio gerente e confere as outras senhas da saída. Fora
    /// de qualquer transação: cada senha é uma derivação.
    fn preparar_saida(
        &mut self,
        d: &SaidaEntrada,
        pedido: crate::troca::protocolo4::acao::PedidoDeSaida,
    ) -> Resultado<(crate::troca::protocolo4::acao::AcaoDeGerente, crate::troca::protocolo4::acao::SaidaConferida)>
    {
        use crate::troca::protocolo4::acao;
        // Na segunda volta, a própria sessão pode ter mudado.
        self.atualizar_sessao()?;
        self.conta_da_sessao()?;
        let eu = self.sessao()?.usuario_id.clone();
        let quem_cuida = match &d.quem_cuida {
            Some(q) if q.senha_nova != q.senha_nova2 => {
                return Err(Erro::campo("quemCuidaSenhaNova2", "As duas senhas não são iguais."));
            }
            Some(q) => {
                self.esperar_se_errou(&q.usuario).map_err(renomear_campo("senha", "quemCuidaSenha"))?;
                Some(acao::QuemCuida {
                    usuario_id: &q.usuario,
                    senha_de_operador: &q.senha,
                    senha_de_gerente: &q.senha_nova,
                })
            }
            None => None,
        };
        let aberta = self.abrir_acao_de_gerente(&d.senha, acao::Quem::SoDoUsuario(&eu), "senha")?;
        match acao::conferir_saida(&self.banco.conn, &aberta, pedido, quem_cuida) {
            Ok(conferida) => Ok((aberta, conferida)),
            Err(e) => {
                if let (Some("quemCuidaSenha"), Some(q)) = (e.nome_do_campo(), &d.quem_cuida) {
                    self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, &q.usuario, ESPERA_APOS_ERROS))?;
                }
                Err(e)
            }
        }
    }

    /// Parecer 113, M-2 (T023): numa loja da Beta (com a linha-raiz), só quem entrou pela conta de gerente (o cadeado)
    /// tem sessão de gerente. Uma linha `usuario` com `gerente = 1` que entrou pelo resumo da senha (sem conta) entra
    /// como operador. Fora da Beta (só as lojas de teste de antes), a linha decide, como antes.
    fn gerente_na_sessao(&self, linha_gerente: bool, tem_conta: bool) -> Resultado<bool> {
        if !linha_gerente || tem_conta {
            return Ok(linha_gerente);
        }
        Ok(crate::troca::protocolo4::guardado::raiz(&self.banco.conn)?.is_none())
    }

    fn gerente_ler(&self) -> Resultado<Value> {
        let conn = &self.banco.conn;
        let livres = acoes_livres(conn)?;
        Ok(json!({
            "acoes": ACOES_DO_GERENTE
                .iter()
                .map(|(id, nome)| json!({ "id": id, "nome": nome, "soGerente": !livres.iter().any(|a| a == id) }))
                .collect::<Vec<_>>(),
            // 010 (T018; B-8): `travado` = gerente da Beta (com conta): ninguém o tira do cargo pelo mapa.
            "usuarios": usuarios::listar(conn, true)?
                .into_iter()
                .map(|u| {
                    let travado = usuarios::tem_conta_de_gerente(conn, &u.id)?;
                    Ok(json!({ "id": u.id, "nome": u.nome, "gerente": u.gerente, "travado": travado }))
                })
                .collect::<Resultado<Vec<_>>>()?,
        }))
    }

    /// 010 (T005 P4; G10, H8, I9): abre a ação de gerente com a senha digitada. As tentativas erradas contam no
    /// mesmo contador do aperto de gerente ("gerente"), com a mesma espera.
    fn abrir_acao_de_gerente(
        &self,
        senha: &str,
        quem: crate::troca::protocolo4::acao::Quem,
        campo: &str,
    ) -> Resultado<crate::troca::protocolo4::acao::AcaoDeGerente> {
        self.esperar_se_errou("gerente")?;
        match crate::troca::protocolo4::acao::abrir(&self.banco.conn, senha, quem) {
            Ok(a) => {
                self.gravar_se_der(usuarios::limpar_falhas(&self.banco.conn, "gerente"))?;
                Ok(a)
            }
            Err(e) if e.nome_do_campo() == Some("senha") => {
                self.gravar_se_der(usuarios::anotar_falha(&self.banco.conn, "gerente", ESPERA_APOS_ERROS))?;
                Err(Erro::campo(campo, e.to_string()))
            }
            Err(e) => Err(e),
        }
    }

    /// 010 (T005 P5; §5, G8, V7-B7): as regras da Beta para o `usuario_salvar`. Numa loja sem a chave da Beta (uma
    /// loja de teste pelo caminho de antes, até a T006b), nada muda.
    fn acao_para_usuario_salvar(
        &self,
        d: &UsuarioEntrada,
        sessao: &Sessao,
        tem_senha: bool,
    ) -> Resultado<Option<crate::troca::protocolo4::acao::AcaoDeGerente>> {
        use crate::troca::protocolo4::{acao, contas::SituacaoDaLinha, guardado};
        let conn = &self.banco.conn;
        let Some(raiz) = guardado::raiz(conn)? else { return Ok(None) };
        let antes = if d.id.is_empty() { None } else { Some(usuarios::buscar(conn, &d.id)?) };
        if let Some(antes) = &antes {
            let situacao = guardado::contas(conn, &raiz)?.situacao_da_linha(&d.id);
            // 017 (T004; desenho v2.1, N-1): quem saiu da loja volta com um cadastro novo. Aceitar aqui seria desfeito em
            // silêncio pela próxima troca de dados. O nome ainda se corrige.
            if situacao == SituacaoDaLinha::SaiuDaLoja {
                for (campo, muda) in [("gerente", d.gerente == Some(true)), ("ativo", d.ativo), ("senha", tem_senha)] {
                    if muda {
                        return Err(Erro::campo(campo, acao::TEXTO_PESSOA_SAIU_DA_LOJA));
                    }
                }
            }
            // 0.9.20: o mesmo para quem saiu por falta de uso, com a ficha inteira: gravada agora, ela iria para os outros
            // computadores como desativada, e um uso que ainda não chegou não traria a pessoa de volta.
            if !antes.ativo && acao::saiu_sem_uso(conn, &d.id)? {
                let campo = if d.ativo { "ativo" } else { "nome" };
                return Err(Erro::campo(campo, acao::TEXTO_PESSOA_SAIU_DA_LOJA));
            }
            // N-1: quem decide é a conta, e não o marcador da linha.
            let de_gerente = situacao == SituacaoDaLinha::Gerente;
            if de_gerente && tem_senha {
                return Err(Erro::campo(
                    "senha",
                    if d.id == sessao.usuario_id {
                        "Para trocar a sua senha de gerente, use \"Trocar minha senha\" (ela pede a senha de agora)."
                    } else {
                        usuarios::TEXTO_NAO_REDEFINE_GERENTE
                    },
                ));
            }
            // 010 (T018; desenho A §8.2, B-8): a linha de um gerente da Beta não é rebaixada nem desativada pelo
            // cadastro. Recusado antes de abrir a transação (nada é gravado).
            if de_gerente {
                let a_si = d.id == sessao.usuario_id;
                if d.gerente == Some(false) {
                    return Err(Erro::campo("gerente", if a_si { TEXTO_REBAIXAR_A_SI } else { TEXTO_REBAIXAR_OUTRO }));
                }
                if antes.ativo && !d.ativo {
                    return Err(Erro::campo("ativo", if a_si { TEXTO_DESATIVAR_A_SI } else { TEXTO_DESATIVAR_OUTRO }));
                }
            }
        }
        let vira_gerente = d.gerente == Some(true) && antes.as_ref().is_none_or(|a| !a.gerente);
        if !vira_gerente {
            return Ok(None);
        }
        // M1 da revisão intermediária: a re-promoção (de quem deixou de ser gerente e já tem conta) também cria uma
        // conta nova, com a senha da pessoa e a do gerente que promove (doc 23 §4.3); a conta antiga convive.
        if !tem_senha {
            return Err(Erro::campo("senha", "Para virar gerente, a pessoa cria a senha de gerente dela aqui."));
        }
        if d.senha_gerente.is_empty() {
            return Err(Erro::campo("senha_gerente", "Digite também a sua senha de gerente."));
        }
        // T023 (parecer 113, B-5): a senha do gerente que promove vem **antes**; sem ela, a recusa abaixo diria se uma
        // senha qualquer é a de caixa da pessoa (um oráculo).
        let ac =
            self.abrir_acao_de_gerente(&d.senha_gerente, acao::Quem::DaTela(&sessao.usuario_id), "senha_gerente")?;
        // 010 (T017, B-25): o resumo de operador viaja e é mais barato de quebrar; a senha de gerente não pode ser ele.
        // Conferido fora da transação (nada é gravado na recusa).
        if antes.is_some() && acao::senha_de_caixa_confere(conn, &d.id, &d.senha)? {
            return Err(Erro::campo("senha", TEXTO_SENHA_IGUAL_A_DE_CAIXA));
        }
        Ok(Some(ac))
    }

    fn usuario_salvar(&mut self, d: UsuarioEntrada, sessao: &Sessao) -> Resultado<Value> {
        let disp = self.banco.dispositivo.clone();
        if d.comissao.is_some() {
            return Err(Erro::campo("comissao", "Altere o percentual em Configurações, na aba Comissão."));
        }
        let tem_senha = !d.senha.is_empty() || !d.senha2.is_empty();
        let autor = if sessao.gerente {
            Some(AutorDaLiberacao { id: sessao.usuario_id.clone(), conta: sessao.conta, prova: None })
        } else {
            self.permissoes(sessao).0.autor_da_chamada().cloned()
        };
        let autorizado = autor.is_some();
        if !autorizado && (d.id.is_empty() || tem_senha || d.gerente == Some(true)) {
            return Err(Erro::campo(
                "gerente",
                "Peça a senha do gerente para criar, desativar, reativar ou trocar a senha de um usuário.",
            ));
        }
        if tem_senha && d.senha != d.senha2 {
            return Err(Erro::campo("senha2", "As duas senhas não são iguais."));
        }
        // 010 (T005 P5; §5, G8, V7-B7): numa loja da Beta, criar ou promover um gerente cria a conta dele (com a senha
        // de quem cria e a da pessoa); a senha de um gerente só ele mesmo troca. A ação de gerente abre antes da
        // transação (a derivação leva um tempo).
        let acao = self.acao_para_usuario_salvar(&d, sessao, tem_senha)?;
        #[cfg(test)]
        ANTES_DE_GRAVAR_USUARIO.with(|f| {
            if let Some(mudar) = f.take() {
                mudar(&self.banco.conn);
            }
        });
        let tx = self.banco.conn.transaction()?;
        if let Some(autor) = autor {
            if !autor.vigente(&tx)? {
                return Err(Erro::campo(
                    "gerente",
                    "A autorização perdeu a validade. Peça a senha de um gerente ativo.",
                ));
            }
        }
        let nomes = nomes_das_contas(&tx);
        let u = if d.id.is_empty() {
            if !tem_senha {
                return Err(Erro::campo("senha", "Crie uma senha para o novo usuário."));
            }
            usuarios::exigir_politica(&tx, &d.senha, &d.nome, d.gerente == Some(true), "senha")?;
            // 010 (T018, parecer 77, B-8): na Beta, a linha com conta é sempre ativa (o passo único a refaz): criar um
            // gerente inativo é recusado aqui, em vez de ele aparecer ativo sem aviso.
            if d.gerente == Some(true) && acao.is_some() && !d.ativo {
                return Err(Erro::campo("ativo", TEXTO_GERENTE_SEMPRE_ATIVO));
            }
            // 010 (T017, DA7): o gerente da Beta nasce com o marcador (a conta abaixo guarda a senha no cadeado).
            let u = if d.gerente == Some(true) && acao.is_some() {
                usuarios::criar_gerente_da_beta(&tx, &disp, &d.nome, &d.senha, d.ativo, &nomes)?
            } else {
                usuarios::criar_com(&tx, &disp, &d.nome, &d.senha, d.ativo, &nomes)?
            };
            // 0.9.20: a contagem dos dias sem uso começa no cadastro.
            sem_uso::marcar(&tx, &u.id, sem_uso::Marca::Inicio)?;
            if d.gerente == Some(true) {
                // 010 (T015, P6; B-8): a conta antes da marca de gerente, como na edição.
                if let Some(a) = &acao {
                    crate::troca::protocolo4::acao::criar_conta(&tx, a, &u.id, &d.senha)?;
                }
                usuarios::definir_gerente(&tx, &u.id, true)?;
            }
            // Parecer 79, N-5 (lacuna da mesma família do M-1 do 77): a criação de um gerente diz o papel na auditoria.
            let detalhes: Vec<String> = if d.gerente == Some(true) { vec!["Gerente".into()] } else { Vec::new() };
            auditoria::registrar(&tx, &disp, Some(&sessao.usuario_id), "usuario.criar", "usuario", &u.id, &detalhes)?;
            usuarios::buscar(&tx, &u.id)?
        } else {
            let antes = usuarios::buscar(&tx, &d.id)?;
            if tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM usuario_vinculo WHERE anterior=?1 AND principal IS NOT NULL)",
                [&d.id],
                |r| r.get::<_, bool>(0),
            )? {
                return Err(Erro::campo(
                    "id",
                    "Este cadastro foi reunido a outro. Abra a lista de usuários novamente.",
                ));
            }
            // O estado pode ter mudado em outro caixa até reservar a gravação.
            if !autorizado && (d.ativo != antes.ativo || antes.gerente) {
                return Err(Erro::campo("gerente", "Peça a senha do gerente para alterar este usuário."));
            }
            // 010 (T017, DA7): numa promoção da Beta (a ação só abre nela), a senha digitada é a de gerente: vai só para
            // o cadeado da conta nova, e a linha recebe o marcador (abaixo); o resumo de operador sai.
            let promove_na_beta = acao.is_some();
            // Parecer 77, B-8: a promoção na Beta também deixa a linha ativa (o passo único a refaz).
            if d.gerente == Some(true) && !antes.gerente && promove_na_beta && !d.ativo {
                return Err(Erro::campo("ativo", TEXTO_GERENTE_SEMPRE_ATIVO));
            }
            let senha = if tem_senha && !promove_na_beta { Some(d.senha.as_str()) } else { None };
            if tem_senha {
                // A regra é a do papel que o usuário terá depois de salvar.
                let sera_gerente = d.gerente.unwrap_or(antes.gerente);
                usuarios::exigir_politica(&tx, &d.senha, &d.nome, sera_gerente, "senha")?;
            }
            let de_gerente = linha_de_gerente(&tx, &d.id)?;
            let mut u = usuarios::alterar_com(&tx, &d.id, &d.nome, d.ativo, senha, de_gerente, &nomes)?;
            if u.ativo && !antes.ativo {
                u = trazer_de_volta(&tx, &d.id)?;
            }
            let mut detalhes = Vec::new();
            if antes.nome != u.nome {
                detalhes.push(format!("Nome: {} → {}", antes.nome, u.nome));
            }
            if antes.ativo != u.ativo {
                // 0.9.20: quem um gerente traz de volta recomeça a contagem dos dias sem uso.
                if u.ativo {
                    sem_uso::marcar(&tx, &u.id, sem_uso::Marca::Manter)?;
                }
                detalhes.push(if u.ativo { "Reativado".into() } else { "Desativado".into() });
            }
            // 010 (T018, parecer 77, M-1): numa promoção da Beta, a senha digitada é a de gerente nova (vai ao cadeado da
            // conta), não uma troca da senha de caixa.
            let cria_conta = d.gerente == Some(true) && !antes.gerente && acao.is_some();
            if tem_senha {
                detalhes.push(if cria_conta { "Senha de gerente criada".into() } else { "Senha trocada".into() });
            }
            if let Some(g) = d.gerente {
                // 010 (T015, P6; B-8): a conta é criada antes de a linha ser marcada como gerente, para a origem saber
                // se a linha já era de um gerente ativo (aí, recusa; quem foi rebaixado ganha uma conta nova, V7-B7).
                if let (true, false, Some(a)) = (g, antes.gerente, &acao) {
                    crate::troca::protocolo4::acao::criar_conta(&tx, a, &u.id, &d.senha)?;
                    usuarios::marcar_gerente(&tx, &u.id)?;
                }
                usuarios::definir_gerente(&tx, &u.id, g)?;
            }
            let u = usuarios::buscar(&tx, &u.id)?;
            // 010 (T018, parecer 77, M-1): o papel na auditoria sai da linha antes e depois. O passo único da criação da
            // conta já marca a linha como gerente, e o `definir_gerente` acima então não muda nada (devolve `false`).
            if antes.gerente != u.gerente {
                detalhes.push(if u.gerente { "Agora é gerente".into() } else { "Agora é caixa".into() });
            }
            // (T006b, P6: o cadeado de antes da chave do backup saiu. Na Beta, a senha nova de gerente refaz o cadeado
            // da conta dele, e quem deixa de ser gerente sai do cabeçalho das cópias novas.)
            if !detalhes.is_empty() {
                auditoria::registrar(
                    &tx,
                    &disp,
                    Some(&sessao.usuario_id),
                    "usuario.alterar",
                    "usuario",
                    &u.id,
                    &detalhes,
                )?;
            }
            u
        };
        let mut resposta = json!(usuarios::buscar(&tx, &u.id)?);
        resposta["comissao"] = Value::Null;
        crate::despacho::marcar_feita(&tx, self.operacao_atual.as_ref(), &resposta)?;
        tx.commit()?;
        self.acertar_sessao_depois_de_gravar();
        Ok(resposta)
    }

    /// Custos dos relatórios e das tabelas. A ficha usa custos_ficha.
    fn ve_custos(&mut self, sessao: &Sessao) -> Resultado<bool> {
        self.pode_sem_senha("resultados", sessao)
    }

    /// O que as pílulas sem gerente mostram: Impressão e Sobre. Nada de custos, taxas, limites ou dados da loja.
    fn ajustes_livres(&self) -> Resultado<Value> {
        let conn = &self.banco.conn;
        Ok(json!({
            "imprimirDireto": config::ler(conn, "imprimir_direto")?.as_deref() == Some("1"),
            "imprimirLocal": config::ligado(conn, "imprimir_local")?,
            "rodapeVenda": config::ler(conn, "rodape_venda")?.unwrap_or_default(),
            "rodapeOrcamento": config::ler(conn, "rodape_orcamento")?.unwrap_or_default(),
            "rodapeOs": config::ler(conn, "rodape_os")?.unwrap_or_default(),
            "dispositivo": self.banco.dispositivo,
            "dados": self.banco.caminho.as_ref().map(|c| c.display().to_string()).unwrap_or_default(),
            "versao": VERSAO,
            "pecas": busca::total(conn, true)?,
        }))
    }

    fn config_ler(&self, ve_custos: bool) -> Resultado<Value> {
        let mut livres = self.ajustes_livres()?;
        let conn = &self.banco.conn;
        let taxas = receber::taxas_texto(conn)?;
        let mut tabelas = config::tabelas_preco(conn)?;
        if !ve_custos {
            tabelas = tabelas.into_iter().map(config::TabelaPreco::sem_lucros).collect();
        }
        let resto = json!({
            "loja": config::nome_loja(conn)?,
            "caixa": config::nome_caixa(conn)?,
            "tabelas": tabelas,
            "verLucro": ve_custos,
            "descontoPeca": config::limite_desconto(conn, false)?.map(crate::numeros::escrever_percentual).unwrap_or_default(),
            "descontoServico": config::limite_desconto(conn, true)?.map(crate::numeros::escrever_percentual).unwrap_or_default(),
            "uf": config::ler(conn, "loja_uf")?.unwrap_or_default(),
            "cnpj": documento::escrever(&config::ler(conn, "loja_cnpj")?.unwrap_or_default()),
            "ufs": documento::UFS,
            "endereco": config::ler(conn, "loja_endereco")?.unwrap_or_default(),
            "telefone": config::ler(conn, "loja_telefone")?.unwrap_or_default(),
            "crediarioMulta": taxas.0,
            "crediarioJuros": taxas.1,
            "crediarioCarencia": taxas.2,
            "orcamentoValidade": config::validade_orcamento(conn)?.to_string(),
        });
        if let (Some(tudo), Value::Object(resto)) = (livres.as_object_mut(), resto) {
            tudo.extend(resto);
        }
        Ok(livres)
    }
}

#[derive(Deserialize)]
struct Acao {
    acao: String,
    #[serde(default)]
    consulta: bool,
    #[serde(default, rename = "semRenovar")]
    sem_renovar: bool,
}

#[derive(Deserialize)]
struct AceitarReferencia {
    tabela: String,
    chave: String,
    motivo: String,
}

#[derive(Deserialize)]
struct Resolver {
    id: i64,
    #[serde(default)]
    usar: bool,
    #[serde(default)]
    confirmado: bool,
    #[serde(default)]
    versao: String,
    #[serde(default)]
    desfazer: String,
}

/// R13: a peça a juntar (D), onde (K) e se o gerente confirmou a divergência fiscal.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct JuntarPecas {
    versao: String,
    produto_id: String,
    para_id: String,
    confirma_fiscal: bool,
}

/// R13: para completar, D tem de estar juntada, e a junção dela não pode estar em disputa (dois caixas juntaram D em
/// peças diferentes sem rede: o gerente escolhe antes, nas Diferenças). Devolve a raiz.
pub(crate) fn juncao_para_completar(conn: &rusqlite::Connection, d: &str) -> Resultado<String> {
    let para: Option<String> = conn
        .query_row("SELECT para_id FROM produto_juncao WHERE produto_id = ?1", [d], |l| l.get(0))
        .map(Some)
        .or_else(|e| if e == rusqlite::Error::QueryReturnedNoRows { Ok(None) } else { Err(e) })?;
    if para.is_none() {
        return Err(Erro::validacao("Esta peça não foi juntada com outra."));
    }
    let em_disputa: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sync_conflito WHERE tabela = 'produto_juncao' AND resolvido_em IS NULL
           AND chave = json_array(?1))",
        [d],
        |l| l.get(0),
    )?;
    if em_disputa {
        return Err(Erro::validacao(
            "Junção em disputa: dois caixas juntaram esta peça em peças diferentes sem rede. Escolha qual vale nas \
             Diferenças: o estoque vai sozinho para a peça escolhida.",
        ));
    }
    // B1 da R7: na raiz de um círculo (duas peças juntadas uma na outra), completar juntaria a peça nela mesma.
    let raiz = crate::estoque::raiz(conn, d)?;
    if raiz == d {
        return Err(Erro::validacao(
            "Esta peça está num círculo de junções (duas peças juntadas uma na outra em caixas sem rede). Reative a que \
             deve ficar e complete a junção na outra.",
        ));
    }
    Ok(raiz)
}

/// R13: junta D em K (K já é a raiz). Cada parte pelo módulo dono da tabela; tudo idempotente para o mesmo par.
/// Devolve o resumo para o registro e a tela.
pub(crate) fn juntar_pecas(
    conn: &rusqlite::Connection,
    disp: &str,
    usuario_id: &str,
    d: &str,
    k: &str,
    completar: bool,
) -> Resultado<Vec<String>> {
    crate::produtos::juntar_cadastro(conn, d, k)?;
    crate::catalogo::codigos::passar_para_juncao(conn, d, k)?;
    let encomendas = crate::encomendas::passar_para_juncao(conn, d, k)?;
    let compras = crate::compras::passar_para_juncao(conn, d, k)?;
    let orcamentos = crate::vendas::passar_para_juncao(conn, d, k)?;
    let pendencias = crate::compras::pendencias::passar_para_juncao(conn, d, k)?;
    let ordens = crate::oficina::passar_para_juncao(conn, d, k)?;
    let estoque = crate::estoque::passar_por_juncao(conn, disp, d, k)?;
    let nome = |id: &str| -> Resultado<String> {
        Ok(conn.query_row("SELECT codigo || ' · ' || nome FROM produto WHERE id = ?1", [id], |l| l.get(0))?)
    };
    let mut feito = vec![format!("{} juntada em {}", nome(d)?, nome(k)?)];
    if estoque != 0 {
        feito.push(format!("Estoque passado: {}", crate::numeros::escrever_quantidade(estoque)));
    }
    for (n, o_que) in [
        (encomendas, "encomenda(s)"),
        (compras, "item(ns) de compra em rascunho"),
        (orcamentos, "item(ns) de orçamento aberto"),
        (pendencias, "pendência(s) do XML"),
        (ordens, "item(ns) de OS aberta"),
    ] {
        if n > 0 {
            feito.push(format!("{n} {o_que} passaram para a peça que fica"));
        }
    }
    crate::auditoria::registrar(
        conn,
        disp,
        Some(usuario_id),
        if completar { "produto.juntar_completar" } else { "produto.juntar" },
        "produto",
        d,
        &feito,
    )?;
    Ok(feito)
}

/// R15: o conflito e a operação que a proposta mostrada estorna (B2 da revisão R3).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Compensar {
    #[serde(default)]
    confirmado: bool,
    #[serde(default)]
    versao: String,
    id: i64,
    /// B1 da revisão R4: obrigatória (sem ela, a conferência da proposta seria pulada).
    operacao: String,
}

#[derive(Deserialize)]
struct ConferenciaDoGerente {
    #[serde(flatten)]
    conferencia: compras::Conferencia,
    senha: String,
}

#[derive(Deserialize)]
struct SenhaGerente {
    senha: String,
    #[serde(default)]
    olho: u64,
    /// Consultar a tela desta ação (só leitura).
    #[serde(default)]
    acao: String,
    /// Ou de várias ações de uma vez (Simultaneidade), também só leitura.
    #[serde(default)]
    acoes: Vec<String>,
    /// Ou: fazer esta gravação, com estes dados exatos (uma vez).
    #[serde(default)]
    comando: String,
    #[serde(default)]
    dados: Option<Value>,
    /// Ou (DP-52 (b)): usar esta tela do gerente, com a chave que ela sorteou.
    #[serde(default)]
    tela: String,
    #[serde(default)]
    chave: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct GerenteEntrada {
    /// {"cancelar_venda": true, ...}: true = só o gerente.
    acoes: serde_json::Map<String, Value>,
    /// {"<id do usuário>": true}: true = gerente.
    gerentes: serde_json::Map<String, Value>,
    /// 010 (T020, P5): a senha de um gerente, quando a lista de ações livres muda numa loja da Beta.
    #[serde(default)]
    senha: String,
}

/// 010 (T020, P5; desenho A §10.3, B-19): a geração do item `livres` chegou a 1.000.000 (só com abuso).
pub const TEXTO_LIVRES_NO_TETO: &str = "As permissões desta loja não podem mais ser mudadas nesta versão do Rustinho.";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Computador {
    caixa: String,
    imprimir_direto: bool,
}

/// Pode fazer esta ação do gerente sem senha? (é gerente, ou a loja
/// liberou a ação para todos na pílula Gerente.)
fn pode_sem_senha(conn: &rusqlite::Connection, acao: &str, sessao: &Sessao) -> Resultado<bool> {
    // A senha para consultar outra pessoa ou gravar a taxa é distinta da usada para entrar.
    if matches!(
        acao,
        "comissao_outros"
            | "financeiro_comissoes"
            | "caixa_comissoes"
            | "resultados_comissoes"
            | "comissao_alterar"
            | "historico_comissoes"
    ) {
        return Ok(false);
    }
    if sessao.gerente || SEMPRE_DO_GERENTE.contains(&acao) {
        return Ok(sessao.gerente);
    }
    let livres = acoes_livres(conn)?;
    Ok(livres.iter().any(|a| a == acao) && (acao != "comissao" || livres.iter().any(|a| a == "configuracoes")))
}

/// As perguntas de permissão de uma chamada: as senhas do gerente digitadas
/// no aperto (`Liberacao`), o comando em curso e quem está conectado. É a
/// regra de sempre; os comandos dos domínios a usam pelo `despacho::Acesso`.
struct Permissoes<'a> {
    liberacoes: &'a mut Vec<Liberacao>,
    /// Veja `Servico::deixou_de_ser_gerente`.
    deixou_de_ser_gerente: &'a mut bool,
    chamada: Option<&'a (String, [u8; 32], String)>,
    sessao: &'a Sessao,
}

impl Permissoes<'_> {
    fn limitar_historico(&mut self, conn: &rusqlite::Connection) -> Resultado<bool> {
        self.conferir_sessao_ativa(conn)?;
        self.liberacoes.retain(|l| l.autor().vigente(conn).unwrap_or(false));
        Ok(!self.pode_ler(conn, "historico_comissoes")?)
    }

    fn pode_consultar(&mut self, conn: &rusqlite::Connection, acao: &str, renovar: bool) -> Resultado<bool> {
        if acao == "comissao" {
            if !self.pode_consultar(conn, "configuracoes", renovar)? {
                return Ok(false);
            }
            return Ok(self.sessao.gerente
                || acoes_livres(conn)?.iter().any(|a| a == acao)
                || self.consulta_aberta(acao, renovar));
        }
        Ok(pode_sem_senha(conn, acao, self.sessao)? || self.consulta_aberta(acao, renovar))
    }

    fn consulta_aberta(&mut self, acao: &str, renovar: bool) -> bool {
        let agora = Instant::now();
        self.liberacoes.retain(|l| agora < l.ate());
        for l in self.liberacoes.iter_mut() {
            if let Liberacao::Consulta { usuario_id, acao: a, ate, .. } = l {
                if *a == acao && *usuario_id == self.sessao.usuario_id {
                    if renovar
                        && !matches!(
                            acao,
                            "comissao_outros"
                                | "financeiro_comissoes"
                                | "caixa_comissoes"
                                | "historico_comissoes"
                                | "resultados_comissoes"
                        )
                    {
                        *ate = agora + LIBERACAO;
                    }
                    return true;
                }
            }
        }
        false
    }

    /// DP-52 (b): a senha foi dada ao abrir a tela deste comando, por quem
    /// está usando, com a mesma chave? Renova o prazo a cada uso.
    fn liberada_pela_tela(&mut self) -> bool {
        let agora = Instant::now();
        self.liberacoes.retain(|l| agora < l.ate());
        let Some((comando, _, chave)) = self.chamada else { return false };
        if chave.is_empty() {
            return false;
        }
        for l in self.liberacoes.iter_mut() {
            if let Liberacao::Tela { usuario_id, tela, chave: c, ate, .. } = l {
                let cobre = tela_do_gerente(tela).is_some_and(|(_, comandos)| comandos.contains(&comando.as_str()));
                if cobre && *usuario_id == self.sessao.usuario_id && c == chave {
                    *ate = agora + LIBERACAO;
                    return true;
                }
            }
        }
        false
    }

    /// A senha do gerente foi digitada para esta chamada (o mesmo comando,
    /// com os mesmos dados, pelo mesmo usuário)?
    fn liberada_esta_chamada(&mut self) -> bool {
        self.autor_da_chamada().is_some()
    }

    fn autor_da_chamada(&mut self) -> Option<&AutorDaLiberacao> {
        let agora = Instant::now();
        self.liberacoes.retain(|l| agora < l.ate());
        let (comando, resumo, _) = self.chamada?;
        self.liberacoes
            .iter()
            .find(|l| {
                matches!(l, Liberacao::Uma { usuario_id, comando: c, resumo: r, .. }
                if usuario_id == &self.sessao.usuario_id && c == comando && r == resumo)
            })
            .map(Liberacao::autor)
    }

    /// Esta chamada pode fazer esta ação do gerente? Uma leitura vale com a
    /// consulta da tela; qualquer outra coisa precisa da senha para ela.
    fn exigir_para_chamada(&mut self, conn: &rusqlite::Connection, acao: &str, renovar: bool) -> Resultado<()> {
        // A reserva de gravação pode ter esperado uma alteração vinda de outro caixa.
        if !conn.is_autocommit() {
            self.liberacoes.retain(|l| l.autor().vigente(conn).unwrap_or(false));
            if self.sessao.gerente && !self.gerente_atual(conn)? {
                return Err(erro_so_do_gerente(acao));
            }
        }
        if pode_sem_senha(conn, acao, self.sessao)? || self.liberada_esta_chamada() {
            return Ok(());
        }
        if self.liberada_pela_tela() {
            return Ok(());
        }
        let consulta = self.chamada.is_some_and(|(c, _, _)| {
            matches!(classe(c), Some(Classe::ConsultaDoGerente(a) | Classe::ConsultaComTentativas(a)) if a == acao)
        });
        if consulta && self.pode_consultar(conn, acao, renovar)? {
            return Ok(());
        }
        // 017 (T005; desenho v2.1, N-5): na primeira ação de gerente depois de deixar de ser, a explicação.
        if std::mem::take(self.deixou_de_ser_gerente) {
            let texto = crate::troca::protocolo4::acao::TEXTO_DEIXOU_DE_SER_GERENTE;
            return Err(Erro::campo(campo_da_senha(acao), texto));
        }
        Err(erro_so_do_gerente(acao))
    }
}

impl Acesso for Permissoes<'_> {
    fn conferir_sessao_ativa(&self, conn: &rusqlite::Connection) -> Resultado<()> {
        let id = &self.sessao.usuario_id;
        // A mesma exceção de atualizar_sessao vale para quem continua usando
        // uma conta que outro caixa, sem comunicação, deu por parada.
        if usuarios::buscar(conn, id)?.ativo || crate::troca::protocolo4::acao::saiu_sem_uso(conn, id).unwrap_or(false)
        {
            return Ok(());
        }
        Err(sessao_que_acabou(conn, id, false))
    }

    fn gerente_atual(&mut self, conn: &rusqlite::Connection) -> Resultado<bool> {
        self.sessao.gerente_vigente(conn)
    }

    fn pode_sem_senha(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
        pode_sem_senha(conn, acao, self.sessao)
    }

    /// Pode ler o que é desta ação? Sem senha, ou com a senha do gerente
    /// digitada para consultar a tela dela (renova a cada leitura).
    fn pode_ler(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<bool> {
        self.pode_consultar(conn, acao, true)
    }

    fn exigir(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<()> {
        self.exigir_para_chamada(conn, acao, true)
    }

    /// A senha digitada para esta chamada e estes dados; a do gerente conectado (ao entrar) não basta.
    fn exigir_senha(&mut self, conn: &rusqlite::Connection, acao: &str) -> Resultado<()> {
        if let Some(autor) = self.autor_da_chamada() {
            if autor.vigente(conn)? {
                return Ok(());
            }
        }
        Err(erro_confirme_com_a_senha(acao))
    }
}

#[cfg(test)]
fn antes_de_gravar_a_saida() {
    ANTES_DA_SAIDA.with(|f| {
        if let Some(f) = f.borrow_mut().as_mut() {
            f();
        }
    });
}

/// O erro de uma ação do gerente sem a senha.
fn erro_so_do_gerente(acao: &str) -> Erro {
    Erro::campo(
        campo_da_senha(acao),
        format!("Só o gerente pode: {}. Peça para o gerente digitar a senha.", nome_da_acao(acao)),
    )
}

#[cfg(test)]
fn antes_de_reservar_conflito(conn: &rusqlite::Connection) {
    if let Some(f) = ANTES_DE_RESERVAR_CONFLITO.with(|f| f.take()) {
        f(conn);
    }
}

#[cfg(test)]
thread_local! {
    /// Parecer 113, M-3 (T023): só nos testes, o `estado()` do fim da criação da loja falha uma vez.
    static FALHAR_O_ESTADO_DA_CRIACAO: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// 017 (T004, N-14): só nos testes, o que acontece entre a conferência das senhas da saída e a gravação dela.
    static ANTES_DA_SAIDA: std::cell::RefCell<Option<Box<dyn FnMut()>>> = const { std::cell::RefCell::new(None) };
    static ANTES_DA_RESERVA_LIVRES: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
    static ANTES_DE_RESERVAR_CONFLITO: std::cell::Cell<Option<fn(&rusqlite::Connection)>> = const { std::cell::Cell::new(None) };
    pub(crate) static ANTES_DE_RELER_CONFLITOS: std::cell::Cell<Option<fn(&rusqlite::Connection)>> = const { std::cell::Cell::new(None) };
    static ANTES_DE_GRAVAR_USUARIO: std::cell::Cell<Option<fn(&rusqlite::Connection)>> = const { std::cell::Cell::new(None) };
    static ASSINATURAS_NA_LEITURA_RESERVADA: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// 010 (T020, P4; desenho A §10.3, B-4): a memória das ações livres de uma loja da Beta, presa ao resumo do registro
/// (que muda com qualquer item novo, inclusive o `livres`): sem mudança no registro, nenhuma conferência nova.
/// A chave é (o resumo do registro, o texto da linha-raiz guardada): uma linha-raiz mexida por fora também a muda.
type ChaveLivres = (crate::troca::protocolo4::formato::Resumo, String);
#[cfg(not(test))]
static LIVRES_EM_MEMORIA: std::sync::Mutex<Option<(ChaveLivres, Vec<String>)>> = std::sync::Mutex::new(None);

/// O que está na memória para `chave`, se estiver.
fn livres_da_memoria(chave: &ChaveLivres) -> Option<Vec<String>> {
    let achar = |m: &Option<(ChaveLivres, Vec<String>)>| m.as_ref().filter(|(k, _)| k == chave).map(|(_, a)| a.clone());
    #[cfg(not(test))]
    return achar(&LIVRES_EM_MEMORIA.lock().unwrap_or_else(|e| e.into_inner()));
    // Parecer 58, B-1: nos testes, uma memória por thread (os testes em paralelo não trocam a de outro).
    #[cfg(test)]
    LIVRES_EM_MEMORIA_TESTE.with(|m| achar(&m.borrow()))
}

fn livres_para_a_memoria(chave: ChaveLivres, acoes: Vec<String>) {
    #[cfg(not(test))]
    {
        *LIVRES_EM_MEMORIA.lock().unwrap_or_else(|e| e.into_inner()) = Some((chave, acoes));
    }
    #[cfg(test)]
    LIVRES_EM_MEMORIA_TESTE.with(|m| *m.borrow_mut() = Some((chave, acoes)));
}

#[cfg(test)]
thread_local! {
    static LIVRES_EM_MEMORIA_TESTE: std::cell::RefCell<Option<(ChaveLivres, Vec<String>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Ações que a loja liberou para todos (as outras são só do gerente). 010 (T020, P4; M-1, DA6): numa loja da Beta, pelo
/// item `livres` escolhido do registro (assinado pela loja e pela conta de um gerente); sem item, nenhuma ação livre (o
/// padrão seguro). A `config.gerente_livres` deixa de ser lida na Beta. Fora da Beta (um banco sem a linha-raiz, só nos
/// testes de antes), continua a leitura antiga.
fn acoes_livres(conn: &rusqlite::Connection) -> Resultado<Vec<String>> {
    use crate::troca::protocolo4::guardado;
    if guardado::tem_linha_raiz(conn)? {
        // A memória (B-4): presa ao resumo do registro e ao texto da linha-raiz; com ela, nada é conferido de novo.
        use rusqlite::OptionalExtension;
        let Some(texto_raiz) =
            conn.query_row("SELECT json FROM loja_raiz WHERE id = 1", [], |l| l.get::<_, String>(0)).optional()?
        else {
            return Ok(Vec::new());
        };
        let chave = (guardado::resumo_do_registro(conn)?, texto_raiz);
        if let Some(acoes) = livres_da_memoria(&chave) {
            return Ok(acoes);
        }
        // A linha-raiz ilegível (mexida por fora): nenhuma ação livre, o padrão seguro (a restauração é o remédio).
        // Parecer 58, B-2: só ela é silenciosa; o erro do banco sobe.
        let raiz = match guardado::raiz(conn) {
            Ok(Some(r)) => r,
            Ok(None) => return Ok(Vec::new()),
            Err(e) if guardado::e_registro_ilegivel(&e) => return Ok(Vec::new()),
            Err(e) => return Err(e),
        };
        let estado = guardado::contas(conn, &raiz)?;
        let acoes = guardado::livres(conn, &raiz, &estado)?.map(|l| l.acoes).unwrap_or_default();
        livres_para_a_memoria(chave, acoes.clone());
        return Ok(acoes);
    }
    Ok(config::ler(conn, "gerente_livres")?
        .unwrap_or_default()
        .split(',')
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect())
}

const MODOS_MOVIMENTO: [&str; 3] = ["sistema", "ligado", "desligado"];

fn tema_canonico(t: &str, android: bool) -> Option<&'static str> {
    // A interface Android ainda abre e grava os três identificadores anteriores.
    match (t, android) {
        ("cinza" | "dely", true) => Some("cinza"),
        ("roxo" | "cerejeira" | "cerejeira_noite", true) => Some("roxo"),
        ("amoled" | "dely_noite", true) => Some("amoled"),
        ("cinza" | "dely", false) => Some("dely"),
        ("amoled" | "roxo" | "dely_noite", false) => Some("dely_noite"),
        ("cerejeira", false) => Some("cerejeira"),
        ("cerejeira_noite", false) => Some("cerejeira_noite"),
        _ => None,
    }
}

fn tema_da_flag(escuro: bool) -> &'static str {
    match (cfg!(target_os = "android"), escuro) {
        (true, true) => "amoled",
        (true, false) => "cinza",
        (false, true) => "dely_noite",
        (false, false) => "dely",
    }
}

fn tema_escuro(tema: &str) -> bool {
    tema == "amoled" || tema.ends_with("_noite")
}

fn tema_da_tela(conn: &rusqlite::Connection) -> Resultado<&'static str> {
    let android = cfg!(target_os = "android");
    if let Some(t) = config::ler(conn, "tela_tema")? {
        if let Some(tema) = tema_canonico(&t, android) {
            return Ok(tema);
        }
        if !android {
            return Ok("dely");
        }
    }
    Ok(tema_da_flag(config::ler(conn, "tela_escura")?.as_deref() == Some("1")))
}

fn gravar_tema_da_tela(conn: &rusqlite::Connection, tema: &str) -> Resultado<()> {
    config::gravar(conn, "tela_tema", tema)?;
    config::gravar(conn, "tela_escura", if tema_escuro(tema) { "1" } else { "0" })
}

fn migrar_tema_da_tela(conn: &rusqlite::Connection) -> Resultado<()> {
    let antigo = config::ler(conn, "tela_tema")?;
    if antigo.is_none() && config::ler(conn, "tela_escura")?.is_none() {
        return Ok(());
    }
    let tema = tema_da_tela(conn)?;
    if antigo.as_deref() != Some(tema) {
        let tx = conn.unchecked_transaction()?;
        gravar_tema_da_tela(&tx, tema)?;
        tx.commit()?;
    }
    Ok(())
}

/// Preferência local de movimento reduzido deste computador/aparelho (`MG-D1`).
fn movimento_reduzido_da_tela(conn: &rusqlite::Connection) -> Resultado<&'static str> {
    if let Some(m) = config::ler(conn, "movimento_reduzido")? {
        if let Some(modo) = MODOS_MOVIMENTO.iter().find(|x| **x == m) {
            return Ok(modo);
        }
    }
    Ok("sistema")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Aparencia {
    #[serde(default)]
    tema: Option<String>,
    /// Das telas de antes da 0.9.18: lua (true) ou sol (false).
    #[serde(default)]
    escuro: Option<bool>,
    /// Preferência de movimento reduzido (P6 / MG-D1): "sistema", "ligado" ou "desligado".
    #[serde(default)]
    movimento_reduzido: Option<String>,
}

impl Aparencia {
    fn tema(&self) -> Resultado<&'static str> {
        match (&self.tema, self.escuro) {
            (Some(t), _) => {
                tema_canonico(t, cfg!(target_os = "android")).ok_or_else(|| Erro::validacao("Tema desconhecido."))
            }
            (None, Some(escuro)) => Ok(tema_da_flag(escuro)),
            (None, None) => Err(Erro::validacao("Escolha um tema.")),
        }
    }

    fn movimento(&self) -> Resultado<&'static str> {
        match &self.movimento_reduzido {
            Some(m) => MODOS_MOVIMENTO.iter().find(|x| **x == m.as_str()).copied().ok_or_else(|| {
                Erro::validacao("Modo de movimento desconhecido: escolha sistema, ligado ou desligado.")
            }),
            None => Ok("sistema"),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Restaurar {
    arquivo: String,
    #[serde(default)]
    conferencias: Vec<crate::nota_fiscal::conferencia::Escolha>,
    #[serde(default)]
    nuvem: bool,
    #[serde(default)]
    senha: String,
    /// B5 da R2 da 008 (só na primeira tela): a pasta escolhida pelo seletor do sistema (um pen drive). Vazia: a pasta
    /// de backup padrão deste computador.
    #[serde(default)]
    pasta: String,
}

/// B5 da R2 da 008: a pasta onde a primeira tela procura as cópias.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PastaDasCopias {
    pasta: String,
}

/// Data e hora para nome de arquivo, só os dígitos até os segundos.
fn tempo_curto() -> String {
    crate::tempo::agora().chars().filter(|c| c.is_ascii_digit()).take(14).collect::<String>()
}

/// Reescreve um número digitado no formato padrão ("85" → "85,00").
/// Se não for um número válido, devolve o texto como veio.
fn formatar(tipo: &str, texto: &str) -> String {
    let resultado = match tipo {
        "dinheiro" => numeros::ler_dinheiro(texto).map(|v| v.map(numeros::escrever_dinheiro)),
        "percentual" => numeros::ler_percentual(texto).map(|v| v.map(numeros::escrever_percentual)),
        "quantidade" => numeros::ler_quantidade(texto).map(|v| v.map(numeros::escrever_quantidade)),
        "ano" => numeros::ler_ano(texto, crate::tempo::ano_atual()).map(|v| v.map(|ano| ano.to_string())),
        _ => Ok(None),
    };
    match resultado {
        Ok(Some(t)) => t,
        _ => texto.to_string(),
    }
}

/// Soma pela regra do núcleo (H13, ARQ-09): cada texto lido como dinheiro,
/// percentual ou quantidade; vazio vale 0; texto inválido é recusado com a
/// mensagem da leitura (nunca vira 0 em silêncio).
fn somar_textos(tipo: &str, somar: &[String], subtrair: &[String]) -> Resultado<String> {
    let ler = |texto: &str| match tipo {
        "dinheiro" => numeros::ler_dinheiro(texto),
        "percentual" => numeros::ler_percentual(texto),
        _ => numeros::ler_quantidade(texto),
    };
    if !matches!(tipo, "dinheiro" | "percentual" | "quantidade") {
        return Err(Erro::Interno(format!("numero_somar: tipo desconhecido: {tipo}")));
    }
    let mut valores = Vec::with_capacity(somar.len() + subtrair.len());
    for (lista, sinal) in [(somar, 1), (subtrair, -1)] {
        for texto in lista {
            let v = ler(texto).map_err(Erro::validacao)?.unwrap_or(0);
            valores.push(v.checked_mul(sinal).ok_or_else(numeros::grande_demais)?);
        }
    }
    let total = numeros::soma(valores)?;
    Ok(match tipo {
        "dinheiro" => numeros::escrever_dinheiro(total),
        "percentual" => numeros::escrever_percentual(total),
        _ => numeros::escrever_quantidade(total),
    })
}

/// Troca o nome do campo de um erro (ex.: "senha" → "nova").
fn renomear_campo(de: &'static str, para: &'static str) -> impl Fn(Erro) -> Erro {
    move |e| match e {
        Erro::Validacao { campo: Some(c), mensagem } if c == de => {
            Erro::Validacao { campo: Some(para.to_string()), mensagem }
        }
        outro => outro,
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Inicio {
    loja: String,
    caixa: String,
    nome: String,
    senha: String,
    senha2: String,
    #[serde(rename = "mostraCodigo")]
    mostra_codigo: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Entrada {
    id: String,
    senha: String,
    /// 017 (T007): a tela sabe mostrar um código de recuperação e confirmar o "Anotei". Sem isso, a entrada não cria
    /// nenhum: ele se perderia, e cada entrada gastaria mais uma mudança da conta.
    #[serde(rename = "mostraCodigo")]
    mostra_codigo: bool,
}

// O núcleo guarda só a soma, não uma segunda cópia do cartão. A ordem das chaves JSON é livre.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DadosDoCartao<'a> {
    #[serde(borrow)]
    codigo: std::borrow::Cow<'a, str>,
    #[serde(borrow)]
    matriz: Vec<std::borrow::Cow<'a, str>>,
    #[serde(borrow)]
    loja: std::borrow::Cow<'a, str>,
    #[serde(borrow)]
    computador: std::borrow::Cow<'a, str>,
    #[serde(borrow)]
    gerado_em: std::borrow::Cow<'a, str>,
}

impl DadosDoCartao<'_> {
    fn resumo(&self) -> [u8; 32] {
        use sha2::Digest;
        let mut h = sha2::Sha256::new();
        let campos = [&self.codigo, &self.loja, &self.computador, &self.gerado_em];
        for campo in campos.into_iter().chain(self.matriz.iter()) {
            h.update((campo.len() as u64).to_le_bytes());
            h.update(campo.as_bytes());
        }
        h.finalize().into()
    }
}

/// 017 (T007): `entrar_com_codigo`.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct EntradaComCodigo {
    id: Option<String>,
    ciente: bool,
    nome: String,
    codigo: String,
    senha_nova: String,
    senha_nova2: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Formatar {
    tipo: String,
    texto: String,
}

/// `codigo_ler_foto`: o caminho é opcional (só vale o do próprio leitor).
#[derive(Deserialize, Default)]
#[serde(default)]
struct FotoDaCamera {
    caminho: String,
}

/// `numero_somar`: soma `somar` e tira `subtrair`, lendo cada texto pela
/// regra do núcleo (vazio = 0).
#[derive(Deserialize, Default)]
#[serde(default)]
struct Somar {
    tipo: String,
    somar: Vec<String>,
    subtrair: Vec<String>,
}

/// `crediario_exemplo`: as taxas como estão digitadas (ainda não gravadas).
#[derive(Deserialize)]
struct ExemploAtraso {
    multa: String,
    juros: String,
    carencia: String,
    valor: String,
    dias: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct PrecoCalculo {
    custo: String,
    lucro: String,
    preco: String,
    de: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TrocaSenha {
    atual: String,
    nova: String,
    nova2: String,
}

/// 017 (T009): a saída de um gerente. `quemCuida` vem quando ele escolhe quem passa a cuidar da loja.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SaidaEntrada {
    /// A senha de gerente de quem sai.
    senha: String,
    /// Recusar pedidos antigos que tentavam definir uma nova senha junto com a saída.
    senha_operador: String,
    senha_operador2: String,
    quem_cuida: Option<QuemCuidaEntrada>,
    deixar: Option<PermissoesDeixadas>,
}

#[derive(Deserialize)]
struct PermissoesDeixadas {
    para: String,
    quantas: u32,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct QuemCuidaEntrada {
    usuario: String,
    /// A senha de operador que a pessoa usa hoje.
    senha: String,
    /// A senha de gerente que ela cria.
    senha_nova: String,
    senha_nova2: String,
}

/// 017 (T009): deixar permissões de criar gerentes com a conta `para` (uma das `gerentes` da prévia).
#[derive(Deserialize, Default)]
#[serde(default)]
struct VagasPassar {
    para: String,
    quantas: u32,
    senha: String,
}

/// 017 (T009): receber as permissões que a conta `de` deixou (uma das `vagas_ofertas`).
#[derive(Deserialize, Default)]
#[serde(default)]
struct VagasAceitar {
    de: String,
    senha: String,
}

/// 017 (T008): a conta nova no lugar da `contaAntiga` (o `contaParaSubstituir` da lista de usuários).
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct SubstitutaEntrada {
    conta_antiga: String,
    nome: String,
    /// A senha de gerente que a pessoa da conta cria.
    senha_nova: String,
    senha_nova2: String,
    /// A senha de gerente de quem cria a conta.
    senha: String,
}

#[derive(Deserialize)]
#[serde(default)]
struct UsuarioEntrada {
    id: String,
    nome: String,
    ativo: bool,
    senha: String,
    senha2: String,
    comissao: Option<String>,
    /// None = não mexe no papel.
    gerente: Option<bool>,
    /// 010 (T005 P5): a senha do gerente que cria ou promove um gerente (a pessoa nova digita a dela em `senha`).
    senha_gerente: String,
}

impl Default for UsuarioEntrada {
    fn default() -> Self {
        UsuarioEntrada {
            id: String::new(),
            nome: String::new(),
            ativo: true,
            senha: String::new(),
            senha2: String::new(),
            comissao: None,
            gerente: None,
            senha_gerente: String::new(),
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AjustesSync {
    ligado: bool,
    enderecos: String,
    /// Interfaces extras (VPN, virtuais, dados móveis). `None` = a tela não
    /// mostrou o campo (modo simples): o que está gravado fica como está.
    interfaces: Option<String>,
}

fn montar_impresso(
    conn: &rusqlite::Connection,
    caminho: Option<&Path>,
    usuario: &str,
    d: Impressao,
    acesso: bool,
    ver_comissoes: bool,
) -> Resultado<Value> {
    let pode_resultados = d.tipo == "dre" && acesso;
    let apenas = (d.tipo == "caixa" && !acesso).then_some(usuario);
    // R20 / DP-19 (decisão do proprietário, 25/11/2026): a lista de compra impressa
    // só leva o custo para quem vê os custos (D-09).
    let ve_custos_na_lista = d.tipo == "lista_compra" && acesso;
    let pasta = match caminho {
        Some(c) => c.parent().map(|p| p.join("impressoes")).unwrap_or_default(),
        None => std::env::temp_dir().join("rustinho-impressoes"),
    };
    if d.tipo == "etiquetas" {
        let pedido: etiquetas::Pedido = serde_json::from_str(&d.id)?;
        let folhas = etiquetas::montar(conn, &pedido)?;
        return Ok(json!({
            "etiquetas": folhas,
            "caminho": pasta.join(format!("etiquetas-{}.pdf", tempo_curto())).display().to_string(),
            "direto": config::ler(conn, "imprimir_direto")?.as_deref() == Some("1"),
        }));
    }
    let (html, nome) = match d.tipo.as_str() {
        "venda" => {
            let v = vendas::ficha(conn, &d.id)?;
            (impressao::venda(conn, &d.id)?, format!("venda-{}-{}", v.numero, texto::compactar(&v.caixa)))
        }
        "orcamento" => {
            let v = vendas::ficha(conn, &d.id)?;
            (impressao::orcamento(conn, &d.id)?, format!("orcamento-{}-{}", v.numero, texto::compactar(&v.caixa)))
        }
        "caixa" => {
            (impressao::caixa_de(conn, &d.id, apenas, ver_comissoes)?, format!("caixa-{}", &d.id[..8.min(d.id.len())]))
        }
        "recibo" => {
            let r = receber::recibo(conn, &d.id)?;
            (impressao::recibo(conn, &d.id)?, format!("recibo-{}-{}", r.numero, texto::compactar(&r.caixa)))
        }
        // O nome do arquivo também aparece no título do PDF e na lista de documentos recentes.
        "extrato" => (impressao::extrato(conn, &d.id)?, format!("extrato-{}", tempo_curto())),
        "dre" => {
            if !pode_resultados {
                return Err(Erro::campo(
                    "gerente",
                    "Só o gerente pode: resultados. Peça para o gerente digitar a senha.",
                ));
            }
            let f: dre::Filtro =
                if d.id.trim().is_empty() { dre::Filtro::default() } else { serde_json::from_str(&d.id)? };
            (impressao::dre(conn, &dre::html(conn, &f)?)?, format!("dre-gerencial-{}", fiscal::hoje(conn)?))
        }
        "lista_compra" => (
            impressao::lista_compra(conn, &reposicao::lista_compra_html_com(conn, ve_custos_na_lista)?)?,
            format!("lista-de-compra-{}", fiscal::hoje(conn)?),
        ),
        "os" => {
            let n: (i64, String) =
                conn.query_row("SELECT numero, caixa_nome FROM ordem_servico WHERE id = ?1", [&d.id], |l| {
                    Ok((l.get(0)?, l.get(1)?))
                })?;
            (impressao::ordem_servico(conn, &d.id)?, format!("os-{}-{}", n.0, texto::compactar(&n.1)))
        }
        "devolucao" => {
            let n: (i64, String) =
                conn.query_row("SELECT numero, caixa_nome FROM devolucao WHERE id = ?1", [&d.id], |l| {
                    Ok((l.get(0)?, l.get(1)?))
                })?;
            (impressao::devolucao(conn, &d.id)?, format!("devolucao-{}-{}", n.0, texto::compactar(&n.1)))
        }
        "vale" => {
            let n: (i64, String) =
                conn.query_row("SELECT numero, caixa_nome FROM vale WHERE id = ?1", [&d.id], |l| {
                    Ok((l.get(0)?, l.get(1)?))
                })?;
            (impressao::vale(conn, &d.id)?, format!("vale-troca-{}-{}", n.0, texto::compactar(&n.1)))
        }
        _ => return Err(Erro::Interno("impresso desconhecido".into())),
    };
    Ok(json!({
        "html": html,
        "caminho": pasta.join(format!("{nome}.pdf")).display().to_string(),
        "direto": config::ler(conn, "imprimir_direto")?.as_deref() == Some("1"),
    }))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Impressao {
    tipo: String,
    id: String,
}

/// E6-1 (T002 da 009), R1 B4 e M5: os nomes digitados e o que cada um deu no último ciclo, para a tela. Só os nomes que
/// ainda estão digitados; com a troca parada, nada (nada é resolvido, e a tela não mostra resultado velho).
fn nomes_para_a_tela(enderecos: &[String], resolvidos: Vec<(String, String)>, ativa: bool) -> Vec<Value> {
    if !ativa {
        return Vec::new();
    }
    resolvidos
        .into_iter()
        .filter(|(n, _)| enderecos.iter().any(|e| e.split(':').next() == Some(n.as_str())))
        .map(|(n, r)| json!({ "nome": n, "resultado": r }))
        .collect()
}

#[cfg(test)]
mod testes_nomes_para_a_tela {
    use super::*;

    #[test]
    fn t002_r1_a_tela_so_mostra_os_digitados_e_so_com_a_troca_ligada() {
        let enderecos = vec!["caixa2.loja.local".to_string(), "caixa3:47820".to_string()];
        let resolvidos = vec![
            ("caixa2.loja.local".to_string(), "10.0.0.2".to_string()),
            ("caixa3".to_string(), "não respondeu a tempo".to_string()),
            ("velho.loja.local".to_string(), "10.0.0.9".to_string()),
        ];
        let tela = nomes_para_a_tela(&enderecos, resolvidos.clone(), true);
        assert_eq!(
            tela,
            vec![
                json!({ "nome": "caixa2.loja.local", "resultado": "10.0.0.2" }),
                json!({ "nome": "caixa3", "resultado": "não respondeu a tempo" }),
            ],
            "o nome que saiu da lista não aparece; o com porta, sim"
        );
        assert!(nomes_para_a_tela(&enderecos, resolvidos, false).is_empty(), "troca parada: nada de resultado velho");
    }
}

/// Endereço deste computador na rede local (para digitar nos outros caixas).
fn endereco_local() -> String {
    // Não envia nada: só pergunta ao sistema por qual endereço sairia.
    std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|s| s.connect("192.168.0.1:9").map(|_| s))
        .and_then(|s| s.local_addr())
        .map(|a| a.ip().to_string())
        .unwrap_or_default()
}

/// T012: o convite digitado (26 caracteres) ou lido do QR, e os endereços extras.
#[derive(Deserialize, Default)]
#[serde(default)]
struct EntrarComConvite {
    convite: String,
    enderecos: String,
}

/// T012: o pedido do caixa novo que o gerente aprova.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct ConviteNovo {
    codigo_pedido: String,
    nome: String,
    /// 010 (T006a): numa loja da Beta, a senha do gerente (a loja e a conta dele assinam a autorização).
    senha: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct ConviteEscolhido {
    id: String,
}

/// T012: os endereços digitados (IP, ou IP:porta), conferidos como no `sync_salvar`.
fn enderecos_digitados(texto: &str) -> Resultado<Vec<String>> {
    let mut lista = Vec::new();
    for e in texto.split([',', ' ', ';', '\n']).map(str::trim).filter(|e| !e.is_empty()) {
        // E6-1 (T002 da 009): IP, IP:porta, nome ou nome:porta.
        if !crate::sync::endereco_valido(e) {
            return Err(Erro::campo("enderecos", crate::troca::sync::texto_de_endereco_invalido(e)));
        }
        lista.push(e.to_string());
    }
    Ok(lista)
}

/// Uma data e hora ISO (UTC) no horário daqui ("24/11/2026 15:42").
fn hora_local(conn: &rusqlite::Connection, iso: &str) -> Resultado<String> {
    Ok(conn
        .query_row("SELECT strftime('%d/%m/%Y %H:%M', ?1, 'localtime')", [iso], |l| l.get::<_, Option<String>>(0))?
        .unwrap_or_else(|| iso.to_string()))
}

/// T022 (016, T5-1): o instante de agora no horário daqui, "AAAA-MM-DD HH:MM", dado pelo núcleo (o cartão do Print
/// não lê o relógio por conta própria).
fn agora_local(conn: &rusqlite::Connection) -> Resultado<String> {
    Ok(conn.query_row("SELECT strftime('%Y-%m-%d %H:%M', 'now', 'localtime')", [], |l| l.get(0))?)
}

/// T022 (016, D16): o nível de correção do QR do código de recuperação (Q: aguenta ~25% do QR sujo ou riscado).
const NIVEL_DO_QR: &str = "Q";

/// T022 (016, D16): os módulos do QR de `texto`, gerados pelo rxing no nível Q, com a zona silenciosa de 4 módulos:
/// uma linha de '0' e '1' por linha do QR ('1' = módulo escuro). Sem SVG, imagem, data URI nem URL (S-8). O erro é
/// neutro: não leva o texto nem a mensagem do gerador (que poderia repetir o conteúdo).
fn matriz_do_qr(texto: &str) -> Resultado<Vec<String>> {
    use rxing::{BarcodeFormat, EncodeHints, Writer};
    let dicas = EncodeHints { ErrorCorrection: Some(NIVEL_DO_QR.to_string()), ..Default::default() };
    let m = rxing::MultiFormatWriter
        .encode_with_hints(texto, &BarcodeFormat::QR_CODE, 0, 0, &dicas)
        .map_err(|_| Erro::Interno("não foi possível desenhar o QR".to_string()))?;
    Ok((0..m.getHeight()).map(|y| (0..m.getWidth()).map(|x| if m.get(x, y) { '1' } else { '0' }).collect()).collect())
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CaixaDaLoja {
    dispositivo: String,
    motivo: String,
    /// 010 (T006a, P5): numa loja da Beta, a senha do gerente (a loja e a conta dele assinam a retirada).
    senha: String,
    /// C2R2-5: retirar só esta identidade (chave em hexadecimal) do caixa que tem mais
    /// de uma aprovada; vazia = o caixa inteiro.
    chave: String,
}

/// 010 (T006a): só a senha do gerente.
#[derive(Deserialize, Default)]
#[serde(default)]
struct SenhaDoGerente {
    senha: String,
}

/// 010 (T006a, P5): "retirar tudo o que a conta aprovou" (a conta em hexadecimal).
#[derive(Deserialize, Default)]
#[serde(default)]
struct RetirarDaConta {
    conta: String,
    motivo: String,
    senha: String,
}

/// C2R2-2: a identidade nova na raiz precisa da confirmação reforçada.
#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
struct IdentidadeNova {
    /// C2R2-1: o gerente diz que este caixa foi retirado da loja (a identidade abre,
    /// mas não serve mais).
    confirmar_retirado: bool,
}

/// Resposta de erro no mesmo formato do `Servico::chamar`.
pub fn resposta_de_erro(mensagem: &str) -> String {
    json!({ "ok": false, "erro": mensagem, "campo": null }).to_string()
}

#[cfg(test)]
#[path = "testes_codigo.rs"]
mod testes_codigo;

#[cfg(test)]
#[path = "testes_saida.rs"]
mod testes_saida;

#[cfg(test)]
#[path = "testes_substituta.rs"]
mod testes_substituta;

#[cfg(test)]
#[path = "testes_cadastros.rs"]
mod testes_cadastros;

#[cfg(test)]
#[path = "testes_contas_paradas.rs"]
mod testes_contas_paradas;

#[cfg(test)]
mod testes_consultas_inicio {
    use super::testes_saida::{entrar, loja, ok, operador, ANA, CAIXA};
    use super::*;

    const COMANDO: &str = "busca_universal";

    fn ler(s: &mut Servico, pedido: Consulta) -> Value {
        let texto = pedido.rodar(
            &mut s.banco.conn,
            COMANDO,
            r#"{"lista":"pagar","busca":"ficticia","oculto":false,"olho":71}"#,
        );
        serde_json::from_str(&texto).unwrap()
    }

    fn recusar(s: &mut Servico, pedido: Consulta) {
        let r = ler(s, pedido);
        assert_eq!(r["ok"], false, "{r}");
        assert!(r.get("dados").is_none() && r.get("total").is_none());
        assert_ne!(r["campo"], "sessao", "a recusa não pode encerrar a sessão");
    }

    fn caixa() -> (Servico, String) {
        let (mut s, gerente) = loja();
        let id = operador(&mut s, "Operador teste");
        ok(&mut s, "gerente_salvar", json!({"acoes":{"financeiro":true},"senha":ANA}));
        ok(
            &mut s,
            "pagar_lancar",
            json!({
                "categoriaId":"cat-aluguel","descricao":"Conta fictícia","valor":"35,27","parcelas":1
            }),
        );
        entrar(&mut s, &id, CAIXA);
        ok(
            &mut s,
            "olho_privacidade",
            json!({"operacao":"abrir","geracao":71,"tela":"inicio","grupos":["financeiro"]}),
        );
        ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","senha":ANA,"olho":71}));
        (s, gerente)
    }

    #[test]
    fn t120_pendente_exige_auditoria_no_inicio_e_cobre_ao_fechar_o_olho() {
        let (mut s, _) = caixa();
        let olho = |op, tela| json!({"operacao":op,"geracao":71,"tela":tela,"grupos":["financeiro"]});
        ok(&mut s, "olho_privacidade", olho("mostrar", "financeiro/pagar"));
        let outra_tela = s.preparar_consulta(COMANDO).unwrap();
        let r = ler(&mut s, outra_tela);
        assert_eq!(r["dados"]["total"], 1, "{r}");
        assert!(r["dados"]["itens"][0].get("valor").is_none());
        ok(&mut s, "olho_privacidade", olho("mostrar", "inicio"));
        let revelado = s.preparar_consulta(COMANDO).unwrap();
        let r = ler(&mut s, revelado);
        assert_eq!(r["dados"]["itens"][0]["valor"], "35,27", "{r}");
        let pendente = s.preparar_consulta(COMANDO).unwrap();
        ok(&mut s, "olho_privacidade", olho("fechar", "inicio"));
        let r = ler(&mut s, pendente);
        assert_eq!(r["dados"]["total"], 1, "{r}");
        assert!(r["dados"]["itens"][0].get("valor").is_none());
    }

    #[test]
    fn t120_pendente_termino_expiracao_e_renovacao_nao_revalidam_consulta_antiga() {
        let (mut s, _) = caixa();
        let pendente = s.preparar_consulta(COMANDO).unwrap();
        ok(&mut s, "gerente_encerrar", json!({"acoes":["financeiro"]}));
        ok(&mut s, "gerente_liberar", json!({"acao":"financeiro","senha":ANA}));
        recusar(&mut s, pendente);
        let expirada = s.preparar_consulta(COMANDO).unwrap();
        // O prazo acaba antes de o leitor começar, sem esperar quinze minutos reais.
        s.envelhecer_liberacoes_para_teste(LIBERACAO + Duration::from_secs(1));
        let acesso = ok(&mut s, "permissao", json!({"acao":"financeiro","consulta":true,"semRenovar":true}));
        assert_eq!(acesso["pode"], false);
        recusar(&mut s, expirada);
    }

    #[test]
    fn t120_pendente_revogacao_de_quem_autorizou_e_troca_de_sessao() {
        let (mut s, gerente) = caixa();
        let pendente = s.preparar_consulta(COMANDO).unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&gerente]).unwrap();
        recusar(&mut s, pendente);
        let (mut s, gerente) = loja();
        let pendente = s.preparar_consulta(COMANDO).unwrap();
        ok(&mut s, "sair", json!({}));
        entrar(&mut s, &gerente, ANA);
        recusar(&mut s, pendente);
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::senhas::Problema;
    use crate::troca::protocolo4::acao::situacao_senha;

    fn conectado() -> Servico {
        let mut s = Servico::em_memoria().unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        s
    }

    #[test]
    fn t120_revogacao_durante_leitura_descarta_avisos_sem_encerrar_sessao() {
        let mut s = conectado();
        let pedido = s.preparar_consulta("avisos_do_dia").unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&pedido.sessao.usuario_id]).unwrap();
        let texto = pedido.rodar(&mut s.banco.conn, "avisos_do_dia", r#"{"comDispensados":true,"paraInicio":true}"#);
        let resposta: Value = serde_json::from_str(&texto).unwrap();
        assert_eq!(resposta["ok"], false, "{texto}");
        assert!(resposta.get("dados").is_none());
        assert_ne!(resposta["campo"], "sessao", "a janela desconectaria o caixa");
    }

    /// 010 (revisão 31, M4): a tela da troca de senha mostra quantas mudanças a conta ainda pode fazer; a troca gasta
    /// uma.
    #[test]
    fn r31_as_mudancas_que_restam() {
        let pasta = std::env::temp_dir().join(format!("rustinho-r31-mudancas-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let mut s = Servico::abrir(&caminho).unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        let restantes = |s: &mut Servico| {
            let v: Value = serde_json::from_str(&s.chamar("p4_mudancas_restantes", "")).unwrap();
            v["dados"]["restantes"].as_u64().unwrap_or_else(|| panic!("{v}"))
        };
        let antes = restantes(&mut s);
        assert!(antes > 0 && antes < 20, "{antes}");
        let r: Value = serde_json::from_str(&s.chamar(
            "senha_trocar",
            r#"{"atual":"balcao-azul-2026","nova":"balcao-verde-2026","nova2":"balcao-verde-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(restantes(&mut s), antes - 1, "a troca de senha gasta uma mudança");
        drop(s);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T005 P2; desenho da fase B v6 §5, E2, G6): a criação da loja da Beta pelo assistente, com a pasta de
    /// dados. Numa transação nascem a linha-raiz, a conta do primeiro gerente (com os cadeados da senha e do código) e
    /// a aprovação deste computador. O código não vem na resposta: sai uma vez só, pelo `codigo_de_recuperacao_ver`
    /// (T024c, RCOP). Ao abrir de novo, tudo confere outra vez
    /// (E12). Em memória (G6), a loja nasce sem a aprovação deste computador.
    #[test]
    fn beta_a_criacao_da_loja() {
        use crate::troca::protocolo4::loja::{self as p4, Finalidade};
        use crate::troca::protocolo4::{de_hex, guardado, registro_plano::RegistroPlano};
        let pasta = std::env::temp_dir().join(format!("rustinho-beta-criacao-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let senha = "balcao-azul-2026";
        let codigo = {
            let mut s = Servico::abrir(&caminho).unwrap();
            let r: Value = serde_json::from_str(&s.chamar(
                "configurar_inicio",
                r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
            ))
            .unwrap();
            assert_eq!(r["ok"], true, "{r}");
            // T024c (RCOP): a resposta da criação não leva o código, e o estado de depois também não.
            assert!(r["dados"]["codigoDeRecuperacao"].is_null(), "a resposta da criação leva o código");
            let e: Value = serde_json::from_str(&s.chamar("estado", "")).unwrap();
            assert!(e["dados"]["codigoDeRecuperacao"].is_null());
            // Revisão 31, A1: a janela principal pede o código uma vez; na segunda vez, não vem mais. (T024c, AK-7: as
            // mensagens não mostram o código.)
            let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
            let codigo = v["dados"]["codigo"].as_str().expect("o código vem uma vez pelo ver").to_string();
            assert!(p4::parece_codigo(&codigo), "o código não tem a forma certa ({} caracteres)", codigo.len());
            let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
            assert!(v["dados"]["codigo"].is_null(), "o código veio uma segunda vez");
            codigo
        };
        let b = crate::banco::Banco::abrir(&caminho).unwrap();
        let raiz = guardado::raiz(&b.conn).unwrap().expect("a linha-raiz");
        assert_eq!(crate::loja::id(&b.conn).unwrap(), raiz.loja_id);
        // T006b (P5, F5): a identidade da loja é só a da linha-raiz; a `config.loja_id` não é mais gravada.
        assert_eq!(config::ler(&b.conn, "loja_id").unwrap(), None);
        let contas = guardado::contas(&b.conn, &raiz).unwrap();
        assert_eq!((contas.contas.len(), contas.descartados), (1, 0));
        let conta = contas.conta(&raiz.conta_primeira).expect("a conta do primeiro gerente");
        let ana: String = b.conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
        assert_eq!(conta.usuario_id, ana);
        let (_, _, cadeados) = conta.cadeados.clone().expect("o primeiro conjunto de cadeados");
        assert!(
            p4::abrir(cadeados.de(Finalidade::Senha).unwrap(), senha, Finalidade::Senha, &raiz, &conta.chave).is_ok()
        );
        assert!(p4::abrir(cadeados.de(Finalidade::Codigo).unwrap(), &codigo, Finalidade::Codigo, &raiz, &conta.chave)
            .is_ok());
        assert!(p4::abrir(cadeados.de(Finalidade::Senha).unwrap(), "outra", Finalidade::Senha, &raiz, &conta.chave)
            .is_err());
        // A aprovação (a) deste computador.
        let minha = de_hex::<32>(&config::ler(&b.conn, "p4_chave_publica").unwrap().unwrap()).unwrap();
        let reg = RegistroPlano::calcular(&raiz, &contas, &guardado::aprovacoes(&b.conn).unwrap(), &[]);
        assert!(reg.autorizada(&minha), "este computador nasce aprovado");
        assert_eq!(reg.aprovacoes.len(), 1);
        assert!(config::ler(&b.conn, "p4_raiz").unwrap().is_none(), "uma loja da Beta não ganha a raiz-caixa (H7)");
        drop(b);
        let _ = std::fs::remove_dir_all(&pasta);
        // Em memória (G6): a loja, sem a aprovação deste computador.
        let s = conectado();
        assert!(guardado::raiz(&s.banco.conn).unwrap().is_some());
        assert!(guardado::aprovacoes(&s.banco.conn).unwrap().is_empty());
    }

    /// Uma loja da Beta em memória com a gerente Ana; devolve o serviço e o código de recuperação dela.
    fn beta_com_codigo() -> (Servico, String) {
        let mut s = Servico::em_memoria().unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        // T024c (RCOP): o código só sai pelo `codigo_de_recuperacao_ver`.
        let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        let codigo = v["dados"]["codigo"].as_str().expect("o código vem uma vez pelo ver").to_string();
        (s, codigo)
    }

    fn beta_chamar(s: &mut Servico, comando: &str, dados: Value) -> Value {
        serde_json::from_str(&crate::apoio_chave::chamar(NAO_REPETIR, comando, &dados.to_string(), |x| {
            s.chamar(comando, x)
        }))
        .unwrap()
    }

    /// Parecer 113, M-2 (T023): numa loja da Beta, uma linha `usuario` com `gerente = 1` e um resumo de senha comum
    /// (gravada por SQL, sem conta de gerente) entra como operador, e o `atualizar_sessao` não lhe devolve o cargo.
    #[test]
    fn t023_linha_de_gerente_sem_conta_entra_como_operador() {
        let (mut s, _) = beta_com_codigo();
        let disp = s.banco.dispositivo.clone();
        let forjado = usuarios::criar(&s.banco.conn, &disp, "Forjado", "forjado-1234", true).unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente = 1 WHERE id = ?1", [&forjado.id]).unwrap();
        assert!(usuarios::buscar(&s.banco.conn, &forjado.id).unwrap().gerente, "a linha diz gerente");
        let r = beta_chamar(&mut s, "sair", json!({}));
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": forjado.id, "senha": "forjado-1234" }));
        assert_eq!(r["ok"], true, "entra pelo resumo, como operador: {r}");
        let sessao = s.sessao.as_ref().expect("entrou");
        assert!(!sessao.gerente && sessao.conta.is_none(), "sem conta, sem sessão de gerente");
        s.atualizar_sessao().unwrap();
        assert!(!s.sessao.as_ref().unwrap().gerente, "o atualizar_sessao não devolve o cargo");
        let r = beta_chamar(&mut s, "p4_gerar_convite", json!({ "codigoPedido": "x", "nome": "y" }));
        assert_eq!(r["ok"], false, "nada de gerente: {r}");
    }

    /// Parecer 116, M-2 (T023): com a sessão de um operador, os comandos de `SENHA_NO_PEDIDO` aceitam a senha de um
    /// gerente no próprio pedido (o `exigir` não barra antes); a senha errada ou ausente volta com `campo: "senha"`; um
    /// comando de gerente fora da lista continua barrado pelo `exigir` mesmo com a senha no pedido.
    #[test]
    fn t023_operador_com_a_senha_do_gerente_no_pedido() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-caixa-11", "senha2": "caio-caixa-11", "ativo": true }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(&mut s, "sair", json!({}));
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": caio, "senha": "caio-caixa-11" }));
        assert_eq!(r["ok"], true, "{r}");
        assert!(!s.sessao.as_ref().unwrap().gerente, "o Caio é operador");
        let livres = |s: &Servico| acoes_livres(&s.banco.conn).unwrap();
        let antes = livres(&s);
        // Sem senha e com a senha errada: `campo: "senha"`, nada gravado.
        for senha in [None, Some(""), Some("errada-0000")] {
            let mut d = json!({ "acoes": { "backup": false }, "gerentes": {} });
            if let Some(x) = senha {
                d["senha"] = json!(x);
            }
            let r = beta_chamar(&mut s, "gerente_salvar", d);
            assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{senha:?}: {r}");
            assert_eq!(livres(&s), antes, "nada gravado: {senha:?}");
        }
        // Com a senha certa da Ana: o operador salva, sem o "Peça para o gerente digitar a senha".
        let r = beta_chamar(
            &mut s,
            "gerente_salvar",
            json!({ "acoes": { "backup": false }, "gerentes": {}, "senha": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert!(livres(&s).iter().any(|a| a == "backup"), "a ação ficou livre: {:?}", livres(&s));
        // Escolhida pelo nome (a lista acima de 8): a senha é conferida só na conta dessa pessoa.
        let ana: String =
            s.banco.conn.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
        // Parecer 119, N-8 (H8): o histórico diz que foi a Ana (a senha é dela), a pedido do Caio.
        let historico = |s: &Servico| -> Vec<(String, String)> {
            let mut p = s
                .banco
                .conn
                .prepare(
                    "SELECT COALESCE(usuario_id, ''), detalhes FROM auditoria WHERE acao = 'gerente.salvar'
                      ORDER BY quando, rowid",
                )
                .unwrap();
            let r = p.query_map([], |l| Ok((l.get(0)?, l.get(1)?))).unwrap();
            r.map(|x| x.unwrap()).collect()
        };
        let linhas = historico(&s);
        assert_eq!(linhas.len(), 1, "{linhas:?}");
        assert_eq!(linhas[0].0, ana, "quem mudou foi a dona da senha, não o Caio ({caio}): {linhas:?}");
        assert!(linhas[0].1.contains("Pedido por: Caio"), "o histórico diz quem pediu: {linhas:?}");
        let r = beta_chamar(
            &mut s,
            "gerente_salvar",
            json!({ "acoes": {}, "gerentes": {}, "senha": "balcao-azul-2026", "gerente": ana }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(
            &mut s,
            "gerente_salvar",
            json!({ "acoes": {}, "gerentes": {}, "senha": "balcao-azul-2026", "gerente": caio }),
        );
        assert_eq!(r["ok"], false, "o Caio não é gerente: {r}");
        // A própria Ana no caixa dela: a linha é dela, sem "Pedido por".
        beta_chamar(&mut s, "sair", json!({}));
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(
            &mut s,
            "gerente_salvar",
            json!({ "acoes": { "backup": true, "usuarios": false }, "gerentes": {}, "senha": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let linhas = historico(&s);
        assert!(linhas.iter().all(|(q, _)| *q == ana), "{linhas:?}");
        let (_, da_ana) = linhas.last().unwrap();
        assert!(da_ana.contains("todos") && !da_ana.contains("Pedido por"), "{linhas:?}");
        beta_chamar(&mut s, "sair", json!({}));
        let r = beta_chamar(&mut s, "entrar", json!({ "id": caio, "senha": "caio-caixa-11" }));
        assert_eq!(r["ok"], true, "{r}");
        // Fora da lista: o `exigir` continua barrando, mesmo com a senha no pedido.
        let r = beta_chamar(&mut s, "p4_cancelar_convite", json!({ "id": "x", "senha": "balcao-azul-2026" }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("gerente")), "{r}");
    }

    /// Uma loja da Beta em memória com a gerente Ana, sem ler o código de recuperação.
    fn beta_sem_ler_o_codigo() -> Servico {
        let mut s = Servico::em_memoria().unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], true, "{r}");
        s
    }

    fn ver_codigo(s: &mut Servico) -> Value {
        let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        v["dados"]["codigo"].clone()
    }

    /// Parecer 113, M-3 (a) (T023): uma sessão que não é de gerente recebe nulo, e o código não é consumido.
    #[test]
    fn t023_codigo_de_recuperacao_operador_recebe_nulo_sem_consumir() {
        let mut s = beta_sem_ler_o_codigo();
        let ana = s.sessao.clone().expect("a Ana entrou");
        s.sessao = Some(Sessao { gerente: false, conta: None, ..ana.clone() });
        assert!(ver_codigo(&mut s).is_null(), "o operador não vê o código");
        s.sessao = Some(ana);
        assert!(ver_codigo(&mut s).is_string(), "o código continua lá para a gerente");
        assert!(ver_codigo(&mut s).is_null(), "e sai uma vez só");
    }

    /// Parecer 113, M-3 (b) (T023): sair e entrar de novo: o código não reaparece (nem para outra pessoa).
    #[test]
    fn t023_codigo_de_recuperacao_nao_sobrevive_a_sair_e_entrar() {
        let mut s = beta_sem_ler_o_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(&mut s, "sair", json!({}));
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        assert!(ver_codigo(&mut s).is_null(), "o código não passa de uma entrada para a outra");
    }

    /// Parecer 113, M-3 (c) (T023): se o `estado()` do fim da criação falha, o código ainda é entregue pelo `ver`.
    #[test]
    fn t023_codigo_de_recuperacao_sobrevive_a_falha_do_estado() {
        let mut s = Servico::em_memoria().unwrap();
        FALHAR_O_ESTADO_DA_CRIACAO.with(|f| f.set(true));
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], false, "o estado falhou: {r}");
        assert!(s.sessao.as_ref().is_some_and(|x| x.gerente), "a loja foi criada e a Ana entrou");
        assert!(ver_codigo(&mut s).is_string(), "o código não se perdeu");
    }

    /// T022: o nível de correção gravado nos bits de formato de um QR (a cópia de cima à esquerda, lida na ordem do
    /// leitor do rxing, `BitMatrixParser::readFormatInformation`), numa matriz com a zona silenciosa de 4 módulos.
    fn nivel_do_qr(m: &[Vec<bool>]) -> char {
        let px = |x: usize, y: usize| m[y + 4][x + 4];
        let mut bits = 0u32;
        let mut pega = |b: bool| bits = (bits << 1) | u32::from(b);
        for x in 0..6 {
            pega(px(x, 8));
        }
        pega(px(7, 8));
        pega(px(8, 8));
        pega(px(8, 7));
        for y in (0..6).rev() {
            pega(px(8, y));
        }
        // Tira a máscara dos bits de formato; os 2 de cima dizem o nível (00 M, 01 L, 10 H, 11 Q).
        match ((bits ^ 0x5412) >> 13) & 0b11 {
            0 => 'M',
            1 => 'L',
            2 => 'H',
            _ => 'Q',
        }
    }

    /// T022: os módulos que o rxing gera para `texto` no nível pedido (sem passar pelo `ver`).
    fn modulos_do_rxing(texto: &str, nivel: &str) -> Vec<Vec<bool>> {
        use rxing::Writer as _;
        let dicas = rxing::EncodeHints { ErrorCorrection: Some(nivel.to_string()), ..Default::default() };
        let m =
            rxing::MultiFormatWriter.encode_with_hints(texto, &rxing::BarcodeFormat::QR_CODE, 0, 0, &dicas).unwrap();
        (0..m.getHeight()).map(|y| (0..m.getWidth()).map(|x| m.get(x, y)).collect()).collect()
    }

    /// T022 · N-50 (016, D16, T5-1): o `ver` devolve `{codigo, matriz, loja, computador, geradoEm}` no mesmo `take()`.
    /// A matriz, desenhada numa imagem cinza e lida pelo leitor do Rustinho (rxing), é igual ao código, e o nível do QR
    /// é Q (lido dos bits de formato da própria matriz; a leitura é conferida antes em QRs L, M e H, e a matriz é a
    /// mesma que o rxing gera em Q). O `computador` é o nome do caixa; o `geradoEm` vem do núcleo, em hora local. A 2ª
    /// chamada e uma sessão que não é de gerente recebem tudo nulo (M-57). 017 (T007): e o `texto`, a frase que vem antes
    /// do código na janela.
    #[test]
    fn t022_n50_codigo_de_recuperacao_ver_traz_o_qr_em_nivel_q() {
        let mut s = beta_sem_ler_o_codigo();
        // O operador recebe tudo nulo e não consome nada.
        let ana = s.sessao.clone().expect("a Ana entrou");
        s.sessao = Some(Sessao { gerente: false, conta: None, ..ana.clone() });
        let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        let chaves = ["codigo", "computador", "geradoEm", "loja", "matriz", "texto"];
        for k in chaves {
            assert!(v["dados"][k].is_null(), "o operador recebeu {k}");
        }
        s.sessao = Some(ana);
        let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        let d = v["dados"].as_object().expect("os dados do ver");
        let mut tem: Vec<&str> = d.keys().map(String::as_str).collect();
        tem.sort_unstable();
        assert_eq!(tem, chaves, "as chaves do ver");
        let codigo = d["codigo"].as_str().expect("o código vem uma vez pelo ver").to_string();
        assert!(crate::troca::protocolo4::loja::parece_codigo(&codigo), "o código não tem a forma certa");
        assert_eq!(d["loja"], "Loja Teste");
        let caixa = config::nome_caixa(&s.banco.conn).unwrap();
        assert_eq!((d["computador"].as_str(), caixa.as_str()), (Some("Caixa 1"), "Caixa 1"), "o computador é o caixa");
        // "AAAA-MM-DD HH:MM", em hora local (a mesma que o SQLite dá a 'now', 'localtime').
        let gerado = d["geradoEm"].as_str().expect("o geradoEm");
        let forma: String = gerado.chars().map(|c| if c.is_ascii_digit() { '9' } else { c }).collect();
        assert_eq!(forma, "9999-99-99 99:99", "o geradoEm fora da forma combinada");
        let hoje: String = s.banco.conn.query_row("SELECT date('now', 'localtime')", [], |l| l.get(0)).unwrap();
        let ontem: String =
            s.banco.conn.query_row("SELECT date('now', 'localtime', '-1 day')", [], |l| l.get(0)).unwrap();
        assert!(gerado.starts_with(&hoje) || gerado.starts_with(&ontem), "o geradoEm não é de agora (hora local)");

        // A matriz: linhas de '0' e '1', quadrada, com a zona silenciosa de 4 módulos clara.
        let linhas: Vec<&str> =
            d["matriz"].as_array().expect("a matriz").iter().map(|l| l.as_str().expect("uma linha")).collect();
        let n = linhas.len();
        assert!(n >= 21 + 8, "a matriz é pequena demais para um QR");
        assert!(linhas.iter().all(|l| l.len() == n && l.bytes().all(|b| b == b'0' || b == b'1')), "a matriz");
        let m: Vec<Vec<bool>> = linhas.iter().map(|l| l.bytes().map(|b| b == b'1').collect()).collect();
        for i in 0..n {
            for k in (0..4).chain(n - 4..n) {
                assert!(!m[i][k] && !m[k][i], "a zona silenciosa tem módulo escuro");
            }
        }
        // Desenhada numa imagem cinza (4 px por módulo), o leitor do Rustinho a lê igual ao código.
        let escala = 4usize;
        let w = n * escala;
        let mut px = vec![255u8; w * w];
        for (y, linha) in m.iter().enumerate() {
            for (x, &escuro) in linha.iter().enumerate() {
                if escuro {
                    for dy in 0..escala {
                        for dx in 0..escala {
                            px[(y * escala + dy) * w + x * escala + dx] = 0;
                        }
                    }
                }
            }
        }
        let lido = crate::codigo::ler_imagem(w as u32, w as u32, px).expect("o QR da matriz não foi lido");
        assert!(lido == codigo, "o QR lido não é o código");
        // O nível Q (M-69g): a leitura dos bits de formato é conferida antes nos outros níveis.
        for nivel in ["L", "M", "H", "Q"] {
            let outro = modulos_do_rxing(&codigo, nivel);
            assert_eq!(nivel_do_qr(&outro).to_string(), nivel, "a leitura do nível está errada");
            assert_eq!(outro == m, nivel == "Q", "a matriz do ver comparada à do rxing em {nivel}");
        }
        assert_eq!(nivel_do_qr(&m), 'Q', "o QR não está no nível Q");

        // A 2ª chamada: tudo nulo (M-57), e nada mais fica guardado (S-9).
        let v: Value = serde_json::from_str(&s.chamar("codigo_de_recuperacao_ver", "")).unwrap();
        assert_eq!(v["ok"], true, "{v}");
        for k in chaves {
            assert!(v["dados"][k].is_null(), "a 2ª chamada devolveu {k}");
        }
        assert!(s.codigo_a_mostrar.is_none(), "o código ficou na memória depois do ver");
    }

    /// T022 (revisão 30, achado 5): com o banco quebrado no meio do `ver` (sem a tabela `config` e com o `strftime`
    /// recusando), o código sai mesmo assim, uma vez, com a loja, o computador e o geradoEm nulos e o QR inteiro. O
    /// `ver` é chamado direto no `executar_comando`, porque a entrada do `chamar` (a sessão) também lê o banco.
    #[test]
    fn t022_n51_codigo_de_recuperacao_sai_com_o_banco_quebrado() {
        use rusqlite::functions::FunctionFlags;
        let mut s = beta_sem_ler_o_codigo();
        let sessao = s.sessao.clone().expect("a Ana entrou");
        assert!(sessao.gerente, "a Ana é gerente");
        let esperado = s.codigo_a_mostrar.clone().expect("o código está na memória");
        s.banco.conn.execute_batch("DROP TABLE config").unwrap();
        s.banco
            .conn
            .create_scalar_function("strftime", 3, FunctionFlags::SQLITE_UTF8, |_| {
                Err::<String, _>(rusqlite::Error::UserFunctionError("banco quebrado de propósito".into()))
            })
            .unwrap();
        assert!(config::nome_loja(&s.banco.conn).is_err(), "a loja ainda é lida");
        assert!(config::nome_caixa(&s.banco.conn).is_err(), "o computador ainda é lido");
        let instante: rusqlite::Result<String> =
            s.banco.conn.query_row("SELECT strftime('%Y-%m-%d %H:%M', 'now', 'localtime')", [], |l| l.get(0));
        assert!(instante.is_err(), "o instante ainda é lido");
        let d = s.executar_comando("codigo_de_recuperacao_ver", json!({}), &sessao).expect("o ver falhou");
        assert_eq!(d["codigo"].as_str(), Some(esperado.as_str()), "o código não saiu com o banco quebrado");
        for k in ["loja", "computador", "geradoEm"] {
            assert!(d[k].is_null(), "{k} devia sair nulo com o banco quebrado: {d}");
        }
        assert!(d["matriz"].as_array().is_some_and(|m| m.len() >= 29), "o QR não depende do banco: {d}");
        assert!(s.codigo_a_mostrar.is_none(), "o código ficou na memória depois do ver");
        let d = s.executar_comando("codigo_de_recuperacao_ver", json!({}), &sessao).expect("a 2ª chamada falhou");
        assert!(d["codigo"].is_null(), "o código saiu duas vezes");
    }

    #[test]
    fn t019_m2_grava_durante_a_derivacao_e_relê_a_autorizacao() {
        use crate::troca::protocolo4::acao::derivacoes;
        use std::sync::{Arc, Mutex};
        let pasta = std::env::temp_dir().join(format!("t019-m2-{}", crate::tempo::novo_id()));
        let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
        let senha = "balcao-azul-2026";
        let r = beta_chamar(
            &mut s,
            "configurar_inicio",
            json!({
                "loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":senha,"senha2":senha
            }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let s = Arc::new(Mutex::new(s));
        let pendente = {
            let s = s.clone();
            let pedido =
                s.lock().unwrap().preparar_aperto("fiscal_ligar", &json!({"senha":senha}).to_string()).unwrap();
            std::thread::spawn(move || {
                let s = s.clone();
                derivacoes::observar(move || {
                    let mut caixa = s.try_lock().expect("a derivação não toma a trava do serviço");
                    let r = beta_chamar(&mut caixa, "caixa_abrir", json!({"valor":"50"}));
                    assert_eq!(r["ok"], true, "{r}");
                });
                let fim = pedido.conferir().unwrap();
                assert_eq!(derivacoes::tirar(), vec![false], "fora da transação");
                fim
            })
            .join()
            .unwrap()
        };
        let mut caixa = s.lock().unwrap();
        let r = beta_chamar(
            &mut caixa,
            "senha_trocar",
            json!({"atual":senha,"nova":"balcao-verde-2026","nova2":"balcao-verde-2026"}),
        );
        assert_eq!(r["ok"], true, "{r}");
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(pendente)).unwrap();
        assert_eq!(r["campo"], "senha", "{r}");
        assert!(!fiscal_porta::ligado(&caixa.banco.conn).unwrap());
        let dados = json!({"senha":"balcao-verde-2026"}).to_string();
        let p = caixa.preparar_aperto("fiscal_ligar", &dados).unwrap().conferir().unwrap();
        let dados_da_conclusao: Value = serde_json::from_str(&p.pedido.dados).unwrap();
        assert_eq!(dados_da_conclusao["senha"], "", "a comparação larga a senha antes de devolver o pedido");
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(p)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert!(fiscal_porta::ligado(&caixa.banco.conn).unwrap());
        // A troca já feita dispensa a comparação. Se voltou à homologação nesse intervalo,
        // o pedido ficou desatualizado: nenhuma senha foi testada nem deve contar como erro.
        for (chave, valor) in [
            ("fiscal_ambiente", "1"),
            ("fiscal_certificado_testado", "1"),
            ("fiscal_serie_nfce", "1"),
            ("fiscal_serie_nfe", "1"),
            ("fiscal_credenciado", "1"),
        ] {
            config::gravar(&caixa.banco.conn, chave, valor).unwrap();
        }
        let p = caixa
            .preparar_aperto("fiscal_ambiente_trocar", r#"{"para":1,"confirmacao":"PRODUÇÃO","senha":"qualquer"}"#)
            .unwrap()
            .conferir()
            .unwrap();
        config::gravar(&caixa.banco.conn, "fiscal_ambiente", "2").unwrap();
        let antes = usuarios::falhas(&caixa.banco.conn, "gerente").unwrap();
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(p)).unwrap();
        assert_eq!(r["ok"], false, "{r}");
        assert!(r["erro"].as_str().unwrap().contains("ambiente fiscal mudou"), "{r}");
        assert_eq!(usuarios::falhas(&caixa.banco.conn, "gerente").unwrap(), antes);
        assert_eq!(nota_fiscal::ambiente(&caixa.banco.conn).unwrap(), 2);
        // O pior caso percorre todos os cadeados permitidos. A cada derivação há uma gravação
        // real no mesmo caixa, e a senha errada continua contando como uma única tentativa.
        use crate::troca::protocolo4::acao::{abrir, criar_conta, Quem, GERENTES_SEM_ESCOLHER};
        let ana = caixa.quem().unwrap();
        let criadora = abrir(&caixa.banco.conn, "balcao-verde-2026", Quem::SoDoUsuario(&ana)).unwrap();
        for n in 1..GERENTES_SEM_ESCOLHER {
            let c = &caixa.banco.conn;
            let nova =
                usuarios::criar(c, &caixa.banco.dispositivo, &format!("Gerente {n}"), "senha-nova-2026", true).unwrap();
            usuarios::definir_gerente(c, &nova.id, true).unwrap();
            criar_conta(c, &criadora, &nova.id, "senha-nova-2026").unwrap();
        }
        let ruim = caixa.preparar_aperto("fiscal_ligar", r#"{"senha":"errada"}"#).unwrap();
        drop(caixa);
        let servico = s.clone();
        let falhou = std::thread::spawn(move || {
            derivacoes::observar(move || {
                let mut s = servico.try_lock().expect("a gravação do caixa fica disponível");
                let r =
                    beta_chamar(&mut s, "caixa_movimentar", json!({"tipo":"suprimento","valor":"1","motivo":"troco"}));
                assert_eq!(r["ok"], true, "{r}");
            });
            let fim = ruim.conferir().unwrap();
            assert_eq!(derivacoes::tirar(), vec![false; GERENTES_SEM_ESCOLHER]);
            fim
        })
        .join()
        .unwrap();
        let mut caixa = s.lock().unwrap();
        let negada: Value = serde_json::from_str(&caixa.concluir_aperto(falhou)).unwrap();
        assert_eq!(negada["campo"], "senha", "{negada}");
        assert_eq!(usuarios::falhas(&caixa.banco.conn, "gerente").unwrap().unwrap().0, 1);
        let p = caixa
            .preparar_aperto("gerente_liberar", &json!({"senha":"balcao-verde-2026","acao":"financeiro"}).to_string())
            .unwrap()
            .conferir()
            .unwrap();
        let usuario = caixa.quem().unwrap();
        assert_eq!(beta_chamar(&mut caixa, "sair", json!({}))["ok"], true);
        assert_eq!(beta_chamar(&mut caixa, "entrar", json!({"id":usuario,"senha":"balcao-verde-2026"}))["ok"], true);
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(p)).unwrap();
        assert_eq!(r["ok"], false, "{r}");
        assert!(caixa.liberacoes.is_empty());
        drop(caixa);
        drop(s);
        std::fs::remove_dir_all(pasta).unwrap();
    }

    /// T023 (parecer 113, B-4): um comando fora da tabela do aperto é erro do programa: a tela recebe a frase segura,
    /// e não o "reabra o Rustinho" do serviço comprometido.
    #[test]
    fn t023_o_aperto_de_comando_fora_da_tabela_e_erro_do_programa() {
        let pasta = std::env::temp_dir().join(format!("t023-aperto-{}", crate::tempo::novo_id()));
        let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
        let erro = match s.preparar_aperto("produto_salvar", "{}") {
            Ok(_) => panic!("o comando fora da tabela não passa pelo aperto"),
            Err(e) => e,
        };
        let r: Value = serde_json::from_str(&erro).unwrap();
        assert_eq!(r["erro"], crate::erro::TEXTO_FRASE_SEGURA, "{r}");
        assert_ne!(r["erro"], TEXTO_COMPROMETIDO, "{r}");
        drop(s);
        let _ = std::fs::remove_dir_all(pasta);
    }

    /// Parecer 71, B-1: desistir do aperto com a senha errada conta como tentativa errada (e a certa desistida não conta
    /// nem grava nada).
    #[test]
    fn t019_b1_aperto_desistido_com_senha_errada_conta() {
        let pasta = std::env::temp_dir().join(format!("t019-b1-{}", crate::tempo::novo_id()));
        let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
        let senha = "balcao-azul-2026";
        let r = beta_chamar(
            &mut s,
            "configurar_inicio",
            json!({"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":senha,"senha2":senha}),
        );
        assert_eq!(r["ok"], true, "{r}");
        let certa = s.preparar_aperto("fiscal_ligar", &json!({"senha":senha}).to_string()).unwrap().conferir().unwrap();
        s.descartar_aperto(certa);
        assert_eq!(usuarios::falhas(&s.banco.conn, "gerente").unwrap(), None, "a certa desistida não conta");
        assert!(!fiscal_porta::ligado(&s.banco.conn).unwrap());
        let errada = s.preparar_aperto("fiscal_ligar", r#"{"senha":"errada"}"#).unwrap().conferir().unwrap();
        s.descartar_aperto(errada);
        assert_eq!(usuarios::falhas(&s.banco.conn, "gerente").unwrap().unwrap().0, 1, "a errada desistida conta");
        let desistencias = |s: &Servico| -> i64 {
            s.banco
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM auditoria WHERE acao = 'gerente.senha_errada' AND detalhes LIKE \
                     '%desistiu antes da resposta%'",
                    [],
                    |l| l.get(0),
                )
                .unwrap()
        };
        assert_eq!(desistencias(&s), 1);
        // Parecer 73, N-3: a sessão mudou durante a conferência: a tentativa conta, mas não vai à auditoria em nome
        // de quem está na sessão agora.
        let errada = s.preparar_aperto("fiscal_ligar", r#"{"senha":"errada"}"#).unwrap().conferir().unwrap();
        let ana = usuarios::listar(&s.banco.conn, true).unwrap().into_iter().find(|u| u.nome == "Ana").unwrap().id;
        let r = beta_chamar(&mut s, "entrar", json!({"id": ana, "senha": senha}));
        assert_eq!(r["ok"], true, "{r}");
        s.descartar_aperto(errada);
        assert_eq!(usuarios::falhas(&s.banco.conn, "gerente").unwrap().unwrap().0, 2, "conta mesmo com a sessão nova");
        assert_eq!(desistencias(&s), 1, "nada na auditoria em nome de outra sessão");
        drop(s);
        std::fs::remove_dir_all(pasta).unwrap();
    }

    /// 010 (T017; desenho A §7.2, "a derivação roda fora da linha da tela"): o `entrar` pelo caminho demorado deriva
    /// numa conexão só de leitura, sem segurar o serviço e fora de transação; o `concluir_aperto` só grava. A errada
    /// conta (também desistida, e também quando alguém entra no meio), e a certa desistida não grava nada.
    #[test]
    fn t017_o_login_deriva_fora_da_linha_da_tela() {
        use crate::troca::protocolo4::acao::derivacoes;
        use std::sync::{Arc, Mutex};
        let pasta = std::env::temp_dir().join(format!("t017-login-{}", crate::tempo::novo_id()));
        let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
        let senha = "balcao-azul-2026";
        let r = beta_chamar(
            &mut s,
            "configurar_inicio",
            json!({"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":senha,"senha2":senha}),
        );
        assert_eq!(r["ok"], true, "{r}");
        let ana = s.quem().unwrap();
        assert_eq!(beta_chamar(&mut s, "sair", json!({}))["ok"], true);
        assert!(TrabalhoDeAperto::trata("entrar"));
        let s = Arc::new(Mutex::new(s));
        let pedido =
            s.lock().unwrap().preparar_aperto("entrar", &json!({"id": ana, "senha": senha}).to_string()).unwrap();
        let fim = {
            let s = s.clone();
            std::thread::spawn(move || {
                derivacoes::tirar();
                derivacoes::observar(move || {
                    assert!(s.try_lock().is_ok(), "a derivação não segura o serviço");
                });
                let fim = pedido.conferir().unwrap();
                assert_eq!(derivacoes::tirar(), vec![false], "uma derivação, fora de transação");
                fim
            })
            .join()
            .unwrap()
        };
        let dados: Value = serde_json::from_str(&fim.pedido.dados).unwrap();
        assert_eq!(dados["senha"], "", "a senha sai dos dados do pedido");
        let mut caixa = s.lock().unwrap();
        derivacoes::tirar();
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(fim)).unwrap();
        assert_eq!(r["ok"], true, "{r}");
        assert!(derivacoes::tirar().is_empty(), "o concluir não deriva");
        assert_eq!(caixa.quem().as_deref(), Some(ana.as_str()));
        assert!(caixa.sessao.as_ref().unwrap().conta.is_some(), "a sessão guarda a conta");
        // A errada desistida conta; a certa desistida não grava nada.
        assert_eq!(beta_chamar(&mut caixa, "sair", json!({}))["ok"], true);
        let errada = caixa
            .preparar_aperto("entrar", &json!({"id": ana, "senha": "errada-1234"}).to_string())
            .unwrap()
            .conferir()
            .unwrap();
        caixa.descartar_aperto(errada);
        assert_eq!(usuarios::falhas(&caixa.banco.conn, &ana).unwrap().map(|f| f.0), Some(1));
        let certa = caixa
            .preparar_aperto("entrar", &json!({"id": ana, "senha": senha}).to_string())
            .unwrap()
            .conferir()
            .unwrap();
        caixa.descartar_aperto(certa);
        assert!(caixa.sessao.is_none(), "a certa desistida não entra");
        assert_eq!(usuarios::falhas(&caixa.banco.conn, &ana).unwrap().map(|f| f.0), Some(1));
        // Alguém entra no meio: a resposta pede a senha de novo, e a errada conta.
        let errada = caixa
            .preparar_aperto("entrar", &json!({"id": ana, "senha": "errada-5678"}).to_string())
            .unwrap()
            .conferir()
            .unwrap();
        assert_eq!(beta_chamar(&mut caixa, "entrar", json!({"id": ana, "senha": senha}))["ok"], true);
        assert_eq!(beta_chamar(&mut caixa, "sair", json!({}))["ok"], true);
        let r: Value = serde_json::from_str(&caixa.concluir_aperto(errada)).unwrap();
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{r}");
        assert!(caixa.sessao.is_none());
        assert_eq!(
            usuarios::falhas(&caixa.banco.conn, &ana).unwrap().map(|f| f.0),
            Some(1),
            "a certa do meio zerou; a errada conta 1"
        );
        drop(caixa);
        drop(s);
        std::fs::remove_dir_all(pasta).unwrap();
    }

    /// O cadeado da senha da conta de `usuario` abre com `senha`?
    fn beta_abre(s: &Servico, usuario: &str, senha: &str) -> bool {
        use crate::troca::protocolo4::{guardado, loja as p4};
        let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
        let contas = guardado::contas(&s.banco.conn, &raiz).unwrap();
        let abre = contas.contas_do_usuario(usuario).any(|c| {
            let (_, _, cad) = c.cadeados.clone().unwrap();
            p4::abrir(cad.de(p4::Finalidade::Senha).unwrap(), senha, p4::Finalidade::Senha, &raiz, &c.chave).is_ok()
        });
        abre
    }

    /// 010 (T017): a senha entra (pelo cadeado numa linha com conta; senão pelo resumo, o caminho de operador), sem
    /// mexer na sessão nem no contador de tentativas.
    fn entra_com(s: &Servico, id: &str, senha: &str) -> bool {
        use crate::troca::protocolo4::acao::{conferir_login, Login};
        match conferir_login(&s.banco.conn, id, senha).unwrap() {
            Login::Abriu { .. } => true,
            Login::PeloResumo => usuarios::conferir_senha(&s.banco.conn, id, senha).is_ok(),
            _ => false,
        }
    }

    /// 010 (T020): o item `livres` escolhido da loja.
    fn beta_livres(s: &Servico) -> Option<crate::troca::protocolo4::registro_plano::Livres> {
        use crate::troca::protocolo4::guardado;
        let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
        guardado::livres(&s.banco.conn, &raiz, &beta_contas(s)).unwrap()
    }

    /// T020 · N-51 (016): o código de recuperação só existe na memória até o `ver`. Ele não é uma operação de
    /// `NAO_REPETIR` (que fica gravada), não fica em nenhuma tabela nem coluna (texto ou bytes, com ou sem hífens,
    /// maiúsculo ou minúsculo), nem nos arquivos da pasta de dados; e uma segunda sessão, aberta sobre o mesmo banco,
    /// não o recebe.
    #[test]
    fn t020_n51_o_codigo_so_existe_na_memoria() {
        use crate::troca::protocolo4::loja as p4;
        assert!(!NAO_REPETIR.contains(&"codigo_de_recuperacao_ver"), "o ver ficaria gravado como operação feita");
        let pasta = std::env::temp_dir().join(format!("t020-n51-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let mut s = Servico::abrir(&caminho).unwrap();
        let r = beta_chamar(
            &mut s,
            "configurar_inicio",
            json!({"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert!(!r.to_string().contains("codigo\":\""), "a resposta da criação leva um código: {r}");
        let ana = s.sessao.as_ref().expect("a Ana entrou").usuario_id.clone();
        let codigo = ver_codigo(&mut s).as_str().expect("o código vem uma vez pelo ver").to_string();
        let puro = p4::normalizar_codigo(&codigo);
        assert!(p4::parece_codigo(&puro));
        let grupos5: Vec<String> = puro.as_bytes().chunks(5).map(|c| String::from_utf8(c.to_vec()).unwrap()).collect();
        let formas: Vec<String> = [codigo.clone(), puro.clone(), p4::formatar_codigo(&puro), grupos5.join("-")]
            .into_iter()
            .flat_map(|f| [f.to_ascii_uppercase(), f.to_ascii_lowercase()])
            .collect();
        let tem = |bytes: &[u8]| formas.iter().any(|f| bytes.windows(f.len()).any(|j| j == f.as_bytes()));
        // Revisão 26 (achado 6): a resposta da criação não leva o código em forma nenhuma, com qualquer chave.
        assert!(!tem(r.to_string().as_bytes()), "a resposta da criação leva o código: {r}");
        // Todas as tabelas, todas as colunas (as de `operacao_feita`, `trabalho`, `auditoria`, `config` e `alteracao`
        // entre elas), em texto e em bytes.
        {
            let c = &s.banco.conn;
            let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").unwrap();
            let tabelas: Vec<String> = st.query_map([], |l| l.get(0)).unwrap().map(|t| t.unwrap()).collect();
            for nome in ["operacao_feita", "auditoria", "config", "alteracao"] {
                assert!(tabelas.iter().any(|t| t == nome), "a tabela {nome} sumiu: a varredura perderia o alvo");
            }
            for t in tabelas {
                let mut st = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
                let n = st.column_count();
                let mut linhas = st.query([]).unwrap();
                while let Some(l) = linhas.next().unwrap() {
                    for i in 0..n {
                        let bytes: Vec<u8> = match l.get_ref(i).unwrap() {
                            rusqlite::types::ValueRef::Text(b) | rusqlite::types::ValueRef::Blob(b) => b.to_vec(),
                            _ => continue,
                        };
                        assert!(!tem(&bytes), "o código ficou gravado na tabela {t}, coluna {i}");
                    }
                }
            }
        }
        drop(s);
        // Uma segunda sessão sobre o mesmo banco (o Rustinho abre um só por vez: a primeira já fechou): a Ana entra e
        // não recebe nada.
        let mut s2 = Servico::abrir(&caminho).unwrap();
        let r = beta_chamar(&mut s2, "entrar", json!({ "id": ana, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        assert!(!tem(r.to_string().as_bytes()), "a entrada da segunda sessão leva o código: {r}");
        // Guarda simples: o primeiro `ver` já levou o código (revisão 26: nenhum mutante a mata sozinha).
        assert!(ver_codigo(&mut s2).is_null(), "a segunda sessão recebeu o código");
        drop(s2);
        // Os arquivos da pasta (o banco, o diário WAL e o que mais houver), byte a byte.
        let mut pastas = vec![pasta.clone()];
        while let Some(p) = pastas.pop() {
            for e in std::fs::read_dir(&p).unwrap() {
                let e = e.unwrap().path();
                if e.is_dir() {
                    pastas.push(e);
                } else {
                    assert!(!tem(&std::fs::read(&e).unwrap()), "o código ficou no arquivo {}", e.display());
                }
            }
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }

    #[test]
    fn t020_troca_entre_a_leitura_e_a_reserva_de_gerente_salvar() {
        use crate::troca::protocolo4::{acao, guardado, registro_plano};
        for (pedido_backup, senha, apos_senha) in
            [(true, true, false), (true, true, true), (false, false, false), (false, true, false)]
        {
            let pasta = std::env::temp_dir().join(format!("corrida-livres-{}", crate::tempo::novo_id()));
            let db = pasta.join("rustinho.db");
            let mut s = Servico::abrir_para_teste(&db, false).unwrap();
            let r = beta_chamar(
                &mut s,
                "configurar_inicio",
                json!({
                    "loja": "Loja", "caixa":"Caixa 1", "nome":"Ana", "senha":"balcao-azul-2026", "senha2":"balcao-azul-2026"
                }),
            );
            assert_eq!(r["ok"], true, "{r}");
            let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
            let b = crate::banco::Banco::abrir(&db).unwrap();
            let ac = acao::abrir(&b.conn, "balcao-azul-2026", acao::Quem::SoDoUsuario(&ana)).unwrap();
            let geracao = if pedido_backup { registro_plano::GERACAO_MAXIMA } else { 4 };
            let item = registro_plano::Livres::assinar(
                &ac.par_loja().unwrap(),
                &ac.par_conta().unwrap(),
                ac.conta,
                &ac.raiz.loja_id,
                geracao,
                vec!["backup".into()],
                "2026-12-03T12:00:00Z",
            );
            let instalar = Box::new(move || {
                let tx = b.conn.unchecked_transaction().unwrap();
                let estado = guardado::contas(&tx, &ac.raiz).unwrap();
                guardado::aplicar_livres(&tx, &ac.raiz, &estado, &[item]).unwrap();
                tx.commit().unwrap();
            });
            ANTES_DA_RESERVA_LIVRES.with(|f| {
                if apos_senha {
                    f.replace(Some(Box::new(move || {
                        ANTES_DA_RESERVA_LIVRES.with(|f| f.replace(Some(instalar)));
                    })));
                } else {
                    f.replace(Some(instalar));
                }
            });
            let acoes = if pedido_backup { json!({"backup":false}) } else { json!({}) };
            let resposta = beta_chamar(
                &mut s,
                "gerente_salvar",
                json!({"acoes":acoes, "senha":if senha {"balcao-azul-2026"} else {""}}),
            );
            let vencedor = beta_livres(&s).unwrap();
            if pedido_backup {
                assert_eq!(resposta["ok"], true, "{resposta}");
                assert_eq!(vencedor.geracao, geracao);
            } else if senha {
                assert_eq!(resposta["ok"], true, "{resposta}");
                assert!(vencedor.acoes.is_empty());
                assert_eq!(vencedor.geracao, geracao + 1);
            } else {
                assert_eq!(resposta["campo"], "senha", "{resposta}");
                assert_eq!(vencedor.acoes, ["backup"]);
                assert_eq!(vencedor.geracao, geracao);
            }
            drop(s);
            std::fs::remove_dir_all(pasta).unwrap();
        }
    }

    #[test]
    fn t020_cache_frio_nao_reconfere_o_registro_durante_a_reserva() {
        let (mut s, _) = beta_com_codigo();
        for pedido in [json!({"acoes":{}}), json!({"acoes":{"backup":false}})] {
            LIVRES_EM_MEMORIA_TESTE.with(|v| v.replace(None));
            let r = beta_chamar(&mut s, "gerente_salvar", pedido);
            assert!(r["ok"] == true || r["campo"] == "senha", "{r}");
            let n = ASSINATURAS_NA_LEITURA_RESERVADA.with(|n| n.get());
            assert!(n <= 1, "{n} assinaturas dentro da reserva antes de decidir se há escrita");
        }
    }

    #[test]
    fn t020_a_raiz_deslocada_fecha_acoes_com_cache_quente_e_frio() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(&mut s, "gerente_salvar", json!({ "acoes":{"backup":false}, "senha":"balcao-azul-2026" }));
        assert_eq!(r["ok"], true);
        let c = &s.banco.conn;
        assert_eq!(acoes_livres(c).unwrap(), ["backup"]);
        c.pragma_update(None, "ignore_check_constraints", true).unwrap();
        crate::dados::excecao::com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET id=2", [])?)).unwrap();
        assert!(acoes_livres(c).unwrap().is_empty());
        LIVRES_EM_MEMORIA_TESTE.with(|v| v.replace(None));
        assert!(acoes_livres(c).unwrap().is_empty());
    }

    /// 010 (T020, §10.6 itens 13 e 14d; §10.4, B-19): a loja nasce com o item de geração 1, sem ações livres. Mudar a
    /// lista pede a senha (a errada é recusada no campo `senha`), assina a geração seguinte e libera a ação; salvar
    /// de novo sem mudar nada não sobe a geração.
    #[test]
    fn t020_o_livres_so_grava_quando_muda() {
        let (mut s, _) = beta_com_codigo();
        let l = beta_livres(&s).expect("a loja nasce com o item");
        assert_eq!((l.geracao, l.acoes.len()), (1, 0), "geração 1, nada livre");
        assert!(acoes_livres(&s.banco.conn).unwrap().is_empty(), "tudo é do gerente");
        let liberar = json!({ "acoes": { "estornar": false } });
        let r = beta_chamar(&mut s, "gerente_salvar", liberar.clone());
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{r}");
        let mut errada = liberar.clone();
        errada["senha"] = json!("errada-2026");
        let r = beta_chamar(&mut s, "gerente_salvar", errada);
        assert_eq!(r["campo"], "senha", "{r}");
        let mut certa = liberar.clone();
        certa["senha"] = json!("balcao-azul-2026");
        let r = beta_chamar(&mut s, "gerente_salvar", certa.clone());
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(beta_livres(&s).unwrap().geracao, 2);
        assert_eq!(acoes_livres(&s.banco.conn).unwrap(), vec!["estornar".to_string()]);
        // Sem mudança: nada é assinado, nem com a senha.
        let r = beta_chamar(&mut s, "gerente_salvar", certa);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(beta_livres(&s).unwrap().geracao, 2, "a geração não sobe à toa");
    }

    /// 010 (T020, §10.6 item 14d; B-19): com a geração em 1.000.000, mudar a lista é recusado com o texto.
    #[test]
    fn t020_o_livres_no_teto_tem_texto() {
        use crate::troca::protocolo4::{acao, guardado, registro_plano};
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let c = &s.banco.conn;
        let raiz = guardado::raiz(c).unwrap().unwrap();
        let ac = acao::abrir(c, "balcao-azul-2026", acao::Quem::SoDoUsuario(&ana)).unwrap();
        let teto = registro_plano::Livres::assinar(
            &ac.par_loja().unwrap(),
            &ac.par_conta().unwrap(),
            ac.conta,
            &raiz.loja_id,
            registro_plano::GERACAO_MAXIMA,
            vec![],
            "2026-12-03T12:00:00Z",
        );
        guardado::aplicar_livres(c, &raiz, &beta_contas(&s), std::slice::from_ref(&teto)).unwrap();
        let r = beta_chamar(
            &mut s,
            "gerente_salvar",
            json!({ "acoes": { "estornar": false }, "senha": "balcao-azul-2026" }),
        );
        assert_eq!(r["erro"], TEXTO_LIVRES_NO_TETO, "{r}");
        assert!(acoes_livres(&s.banco.conn).unwrap().is_empty());
    }

    /// 010 (T019; §10.6, item 5): a liberação do gerente, a compra e o fiscal, numa loja da Beta, vão pelo cadeado. Um
    /// gerente só da tabela `usuario` (sem a conta; o caminho antigo o aceitaria) é "senha errada" nos três; a senha da
    /// Ana passa da conferência nos três.
    #[test]
    fn t019_o_fiscal_e_a_compra_pelo_cadeado() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let disp = s.banco.dispositivo.clone();
        let forjado = usuarios::criar(&s.banco.conn, &disp, "Forjado", "9999-forjada", true).unwrap().id;
        usuarios::definir_gerente(&s.banco.conn, &forjado, true).unwrap();
        // T017: o `usuarios::conferir_gerente` saiu; a mesma conferência pelo `senha_hash` (a do caminho antigo).
        assert!(
            usuarios::conferir_gerente_com_hash(&s.banco.conn, "9999-forjada").unwrap().is_some(),
            "o antigo aceitaria"
        );
        let errada = "Senha do gerente errada.";
        // A liberação.
        let r = beta_chamar(&mut s, "gerente_liberar", json!({ "senha": "9999-forjada", "acao": "financeiro" }));
        assert_eq!(r["erro"], errada, "{r}");
        let r = beta_chamar(&mut s, "gerente_liberar", json!({ "senha": "balcao-azul-2026", "acao": "financeiro" }));
        assert_eq!(r["ok"], true, "{r}");
        let auditada = |s: &Servico, acao: &str| -> String {
            s.banco
                .conn
                .query_row(
                    "SELECT detalhes FROM auditoria WHERE acao = ?1 ORDER BY quando DESC, rowid DESC LIMIT 1",
                    [acao],
                    |l| l.get(0),
                )
                .unwrap_or_default()
        };
        assert!(auditada(&s, "gerente.liberar").contains("(conta "), "a liberação grava a conta");
        // A compra: a senha é conferida antes de procurar a nota (que aqui não existe).
        let conf = |senha: &str| {
            json!({ "id": "nao-existe", "situacao": "autorizada", "protocolo": "1", "conferidoEm": "03/12/2026 12:00",
                    "senha": senha })
        };
        let r = beta_chamar(&mut s, "compra_conferir_autorizacao", conf("9999-forjada"));
        assert_eq!(r["erro"], errada, "{r}");
        let r = beta_chamar(&mut s, "compra_conferir_autorizacao", conf("balcao-azul-2026"));
        assert_ne!(r["erro"], errada, "a senha da Ana passa da conferência: {r}");
        let compra = auditada(&s, "gerente.aperto");
        assert!(compra.contains("(conta ") && compra.contains("nota de compra"), "a compra grava a conta: {compra}");
        // O fiscal.
        let e = crate::fiscal_porta::conferir_senha_do_gerente(&s.banco.conn, &disp, &ana, "9999-forjada", "o teste")
            .unwrap_err();
        assert_eq!(e.to_string(), errada);
        let nome =
            crate::fiscal_porta::conferir_senha_do_gerente(&s.banco.conn, &disp, &ana, "balcao-azul-2026", "o teste")
                .unwrap();
        assert_eq!(nome, "Ana");
        let fiscal = auditada(&s, "gerente.aperto");
        assert!(fiscal.contains("(conta "), "o fiscal grava a conta: {fiscal}");
        // Parecer 71, B-8: gravada antes da ação, diz só que a senha foi aberta (nunca "liberou").
        // Parecer 73, N-11: "confirmou a senha de gerente" (a senha não se abre).
        assert!(
            fiscal.contains("confirmou a senha de gerente para o teste") && !fiscal.contains("liberou"),
            "{fiscal}"
        );
        assert!(compra.contains("confirmou a senha de gerente para conferir"), "{compra}");
        // Parecer 114, M-3 (T023): nos três, a conta vai abreviada (8 caracteres), nunca o resumo de 64.
        let liberar = auditada(&s, "gerente.liberar");
        for detalhes in [&liberar, &compra, &fiscal] {
            let longo = detalhes.split(|c: char| !c.is_ascii_hexdigit()).any(|p| p.len() >= 64);
            assert!(!longo, "um resumo de 64 caracteres no Histórico: {detalhes}");
            let depois = detalhes.split("(conta ").nth(1).expect("a conta está lá");
            assert_eq!(depois.find(')'), Some(8), "a conta com 8 caracteres: {detalhes}");
        }
    }

    /// 010 (T020, §10.6 item 15; B-4): a leitura das ações livres fica na memória do processo, presa ao resumo do
    /// registro. Sem mudança, nenhuma conferência de assinatura nova; com um item novo, lê de novo.
    #[test]
    fn t020_as_acoes_livres_em_memoria() {
        use crate::troca::protocolo4::formato::conferencias;
        let (mut s, _) = beta_com_codigo();
        acoes_livres(&s.banco.conn).unwrap();
        let antes = conferencias();
        for _ in 0..5 {
            acoes_livres(&s.banco.conn).unwrap();
        }
        assert_eq!(conferencias(), antes, "sem mudança, nada é conferido de novo");
        let r =
            beta_chamar(&mut s, "gerente_salvar", json!({ "acoes": { "backup": false }, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(acoes_livres(&s.banco.conn).unwrap(), vec!["backup".to_string()], "o item novo vale na hora");
    }

    /// 010 (T020, §10.6 itens 12 e 13; M-1): sem item (uma loja de teste da B), tudo é do gerente; e a
    /// `config.gerente_livres` (que viria pela troca comum de um caixa) não é lida na Beta, e a que chega é descartada.
    #[test]
    fn t020_sem_item_tudo_e_do_gerente_e_a_config_nao_vale() {
        let (s, _) = beta_com_codigo();
        let c = &s.banco.conn;
        config::gravar(c, "gerente_livres", "estornar,financeiro").unwrap();
        assert!(acoes_livres(c).unwrap().is_empty(), "a configuração não é lida");
        crate::dados::excecao::com_excecao(c, || Ok(c.execute("DELETE FROM loja_livres", [])?)).unwrap();
        assert!(acoes_livres(c).unwrap().is_empty(), "sem item: nada livre");
    }

    /// 010 (T020, parecer 58, B-2): com um item que libera o "backup" e a linha-raiz ilegível (mexida por fora), nenhuma
    /// ação livre (o padrão seguro), mesmo com a memória de antes; e o erro do banco sobe (aqui, a `loja_raiz` sem a
    /// coluna `json`), em vez de virar "nada livre" em silêncio.
    #[test]
    fn t020_a_linha_raiz_ilegivel_nao_libera_nada() {
        let (mut s, _) = beta_com_codigo();
        let r =
            beta_chamar(&mut s, "gerente_salvar", json!({ "acoes": { "backup": false }, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        let c = &s.banco.conn;
        assert_eq!(acoes_livres(c).unwrap(), vec!["backup".to_string()], "a memória tem o backup livre");
        crate::dados::excecao::com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET json = 'x'", [])?)).unwrap();
        assert!(acoes_livres(c).unwrap().is_empty(), "a linha-raiz ilegível: nada livre");
        let b = crate::banco::Banco::em_memoria().unwrap();
        b.conn
            .execute_batch(
                "DROP TABLE loja_raiz; CREATE TABLE loja_raiz (id INTEGER PRIMARY KEY, outro TEXT); \
                 INSERT INTO loja_raiz VALUES (1, 'x');",
            )
            .unwrap();
        assert!(acoes_livres(&b.conn).is_err(), "o erro do banco sobe");
        // A linha 1 com um número: o erro do banco sobe. Desde a candidata do parecer 60, o texto e a `raiz` são lidos
        // pela mesma consulta (`WHERE id = 1`), e o erro vem já na leitura do texto; o ramo `Err(e)` do `match` só seria
        // alcançado por uma falha passageira do disco entre as duas leituras (mutante P58-B2a equivalente na prática;
        // registro 72, consertos do 73).
        let b = crate::banco::Banco::em_memoria().unwrap();
        b.conn
            .execute_batch(
                "DROP TABLE loja_raiz; CREATE TABLE loja_raiz (id, json); \
                 INSERT INTO loja_raiz VALUES ('a', 'texto'), (1, 5);",
            )
            .unwrap();
        assert!(matches!(acoes_livres(&b.conn), Err(Erro::Banco(_))), "o erro do banco da raiz sobe");
    }

    /// Parecer 92 (M-1): com o T021, um `Erro::Interno` chega à tela como "erro do programa". A linha-raiz ilegível
    /// (banco mexido por fora) não é erro do programa: a tela recebe o texto que manda restaurar uma cópia, com o campo
    /// próprio; e os caminhos que já tratavam a raiz ilegível em silêncio continuam silenciosos.
    #[test]
    fn p92_a_linha_raiz_ilegivel_chega_a_tela_com_texto_proprio() {
        use crate::troca::protocolo4::guardado;
        let (mut s, _) = beta_com_codigo();
        {
            let c = &s.banco.conn;
            crate::dados::excecao::com_excecao(c, || Ok(c.execute("UPDATE loja_raiz SET json = 'x'", [])?)).unwrap();
            let e = guardado::raiz(c).unwrap_err();
            assert!(guardado::e_registro_ilegivel(&e), "a raiz ilegível tem o campo próprio: {e:?}");
            assert!(acoes_livres(c).unwrap().is_empty(), "o caminho silencioso continua silencioso");
        }
        let r =
            beta_chamar(&mut s, "gerente_salvar", json!({ "acoes": { "backup": false }, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["campo"], guardado::CAMPO_REGISTRO_DA_LOJA_ILEGIVEL, "{r}");
        assert_eq!(r["erro"], guardado::TEXTO_REGISTRO_DA_LOJA_ILEGIVEL, "{r}");
        assert_ne!(r["erro"], crate::erro::TEXTO_ERRO_INTERNO, "não é erro do programa: {r}");
    }

    #[test]
    fn com14_gerente_ve_numero_serie_e_origem_antes_de_digitar_a_senha() {
        use crate::nota_fiscal;
        for livre in [false, true] {
            let (mut s, _) = beta_com_codigo();
            if livre {
                let r =
                    beta_chamar(&mut s, "gerente_salvar", json!({"acoes":{"backup":false},"senha":"balcao-azul-2026"}));
                assert_eq!(r["ok"], true, "{r}");
            }
            let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
            let conn = &s.banco.conn;
            let id =
                nota_fiscal::criar_rascunho(conn, &s.banco.dispositivo, &ana, 2, 65, 19, None, 100, "", "").unwrap();
            nota_fiscal::marcar_enviada(conn, &ana, &id).unwrap();
            let mut copia = rusqlite::Connection::open_in_memory().unwrap();
            rusqlite::backup::Backup::new(conn, &mut copia)
                .unwrap()
                .run_to_completion(100, std::time::Duration::from_millis(1), None)
                .unwrap();
            copia
                .execute(
                    "UPDATE nota_fiscal_evento SET id=?1 WHERE nota_id=?2 AND para='enviada'",
                    rusqlite::params![crate::tempo::novo_id(), id],
                )
                .unwrap();
            let e = nota_fiscal::conferencia::conferir(conn, &copia, &[], None, &mut |_| None).unwrap_err();
            let revisao = e.nome_do_campo().unwrap().strip_prefix("notaFiscal.manual.").unwrap();
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({"nome":"Caio","senha":"caio-caixa-11","senha2":"caio-caixa-11","ativo":true}),
            );
            assert_eq!(r["ok"], true, "{r}");
            assert_eq!(beta_chamar(&mut s, "sair", json!({}))["ok"], true);
            assert_eq!(
                beta_chamar(&mut s, "entrar", json!({"id":r["dados"]["id"],"senha":"caio-caixa-11"}))["ok"],
                true
            );
            for (origem, esperado) in [("computador", "do computador"), ("copia", "da cópia")] {
                let r = beta_chamar(
                    &mut s,
                    "backup_restaurar",
                    json!({"arquivo":"teste-inexistente.rbk",
                    "conferencias":[{"revisao":revisao,"origem":origem,"conferiSefaz":true}]}),
                );
                assert_eq!(r["campo"], "gerente", "{r}");
                for palavra in ["nº 1", "série 19", esperado, "SEFAZ", "homologação"] {
                    assert!(r["erro"].as_str().unwrap().contains(palavra), "pedido incompleto, livre={livre}, {r}");
                }
            }
        }
    }

    #[test]
    fn com14_backup_livre_nao_libera_escolha_fiscal() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(&mut s, "gerente_salvar", json!({"acoes":{"backup":false},"senha":"balcao-azul-2026"}));
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({"nome":"Caio","senha":"caio-caixa-11","senha2":"caio-caixa-11","ativo":true}),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(beta_chamar(&mut s, "sair", json!({}))["ok"], true);
        assert_eq!(beta_chamar(&mut s, "entrar", json!({"id":r["dados"]["id"],"senha":"caio-caixa-11"}))["ok"], true);
        assert_eq!(acoes_livres(&s.banco.conn).unwrap(), ["backup"]);
        let r = beta_chamar(
            &mut s,
            "backup_restaurar",
            json!({"arquivo":"teste-inexistente.rbk",
            "conferencias":[{"revisao":"nao-conferida","origem":"copia","conferiSefaz":true}]}),
        );
        assert_eq!(r["campo"], "gerente", "deve pedir o gerente antes de procurar a cópia. {r}");
    }

    #[test]
    fn t012_recuperacao_respeita_o_cadastro_selecionado() {
        let (mut s, codigo) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        assert_eq!(beta_chamar(&mut s, "sair", json!({}))["ok"], true);
        let mut pedido = json!({"nome":"Ana","id":"cadastro-que-mudou","codigo":codigo,
            "senhaNova":"azul-novo-2026","senhaNova2":"azul-novo-2026","ciente":true});
        let negado = beta_chamar(&mut s, "entrar_com_codigo", pedido.clone());
        assert_eq!(negado["campo"], "codigo", "não mudar a senha de uma ficha diferente");
        assert!(s.sessao.is_none());
        pedido["id"] = json!(ana);
        let aceito = beta_chamar(&mut s, "entrar_com_codigo", pedido);
        assert_eq!(aceito["dados"]["entrou"], true, "a recusa não consome o código da pessoa");
        assert_eq!(s.sessao.as_ref().unwrap().usuario_id, ana);
    }

    #[test]
    fn t012_cartao_vinculado_a_quem_recebeu_o_codigo() {
        let (mut s, _) = beta_com_codigo();
        let pedido = s.sessao_da_impressao("cartao_recuperacao").unwrap();
        assert!(s.impressao_vigente(&pedido));
        assert_eq!(beta_chamar(&mut s, "codigo_de_recuperacao_anotado", json!({}))["ok"], true);
        assert!(!s.impressao_vigente(&pedido), "Anotei encerra a entrega do código");
        assert!(s.sessao_da_impressao("cartao_recuperacao").is_err());
    }

    #[test]
    fn t012_cartao_recusa_caixa_e_reentrada() {
        let (mut s, _) = beta_com_codigo();
        let pedido = s.sessao_da_impressao("cartao_recuperacao").unwrap();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({"nome":"Caio","senha":"caio-caixa-11","senha2":"caio-caixa-11","ativo":true}),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(beta_chamar(&mut s, "sair", json!({}))["ok"], true);
        assert_eq!(beta_chamar(&mut s, "entrar", json!({"id":r["dados"]["id"],"senha":"caio-caixa-11"}))["ok"], true);
        assert!(!s.impressao_vigente(&pedido));
        assert!(s.sessao_da_impressao("cartao_recuperacao").is_err(), "o caixa não recebe cartão");
    }

    fn beta_contas(s: &Servico) -> crate::troca::protocolo4::contas::EstadoDasContas {
        use crate::troca::protocolo4::guardado;
        let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
        guardado::contas(&s.banco.conn, &raiz).unwrap()
    }

    /// 010 (T005 P5; §5, G8): criar um gerente pede a senha de quem cria e a da pessoa; nasce a conta dela, criada pela
    /// conta de quem cria, e o cadeado abre com a senha dela.
    #[test]
    fn beta_criar_gerente_com_as_duas_senhas() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let mut novo = json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                               "ativo": true });
        let r = beta_chamar(&mut s, "usuario_salvar", novo.clone());
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha_gerente")), "{r}");
        assert_eq!(r["erro"], "Digite também a sua senha de gerente.", "pede a senha, e não diz que ela está errada");
        novo["senha_gerente"] = json!("errada");
        let r = beta_chamar(&mut s, "usuario_salvar", novo.clone());
        assert_eq!(r["campo"], "senha_gerente", "{r}");
        assert_eq!(beta_contas(&s).contas.len(), 1, "nada foi criado");
        novo["senha_gerente"] = json!("balcao-azul-2026");
        let r = beta_chamar(&mut s, "usuario_salvar", novo);
        assert_eq!(r["ok"], true, "{r}");
        let bia = r["dados"]["id"].as_str().unwrap().to_string();
        let contas = beta_contas(&s);
        assert_eq!(contas.contas.len(), 2);
        let conta_ana = contas.contas_do_usuario(&ana).next().unwrap().id;
        assert_eq!(contas.contas_do_usuario(&bia).next().unwrap().criador, Some(conta_ana));
        assert!(beta_abre(&s, &bia, "bia-senha-2026"));
        assert!(!beta_abre(&s, &bia, "balcao-azul-2026"));
    }

    /// 010 (T017; desenho A §7.5, itens 1 e 5): o gerente entra pelo cadeado. Um `senha_hash` forjado na linha dele (como
    /// chegaria pela troca) não entra; a senha do cadeado entra; a errada sobe o contador. Só usa o comando `entrar` e
    /// textos literais, para valer também contra o código de antes (a prova "reprova antes").
    #[test]
    fn t017_o_gerente_entra_pelo_cadeado() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        // Desde a T018 o cadastro recusa trocar a senha de um gerente: a forjada vai direto na linha.
        let forjada = usuarios::argon2_hash_para_teste("forjada-pela-troca-26");
        s.banco.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", [&ana, &forjada]).unwrap();
        s.sessao = None;
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "forjada-pela-troca-26" }));
        assert_eq!(
            (r["ok"].clone(), r["campo"].clone()),
            (json!(false), json!("senha")),
            "o resumo forjado não entra: {r}"
        );
        assert_eq!(usuarios::falhas(&s.banco.conn, &ana).unwrap().map(|f| f.0), Some(1), "a errada conta");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "a senha do cadeado entra: {r}");
        assert_eq!(usuarios::falhas(&s.banco.conn, &ana).unwrap().map(|f| f.0), None, "e zera o contador");
    }

    /// 010 (T017; §7.5, item 6; M-5): a linha com o marcador chega pela troca comum antes do registro. O login responde
    /// o texto do M-5 (nunca "Erro interno") e o contador não sobe.
    #[test]
    fn t017_o_gerente_que_ainda_nao_chegou() {
        let (mut s, _) = beta_com_codigo();
        let disp = s.banco.dispositivo.clone();
        let dora = usuarios::criar(&s.banco.conn, &disp, "Dora", "qualquer-1234", true).unwrap();
        s.banco
            .conn
            .execute("UPDATE usuario SET senha_hash = '!conta-de-gerente', gerente = 1 WHERE id = ?1", [&dora.id])
            .unwrap();
        s.sessao = None;
        let r = beta_chamar(&mut s, "entrar", json!({ "id": dora.id, "senha": "qualquer-1234" }));
        assert_eq!(r["campo"], "senha", "{r}");
        assert_eq!(
            r["erro"],
            "Este gerente ainda não chegou a este computador. Espere a troca de dados ou entre pelo computador onde ele \
             foi criado.",
            "{r}"
        );
        assert_eq!(usuarios::falhas(&s.banco.conn, &dora.id).unwrap(), None, "não conta como senha errada");
    }

    /// Todos os textos guardados no banco (de todas as tabelas, também dentro do JSON do log `alteracao`) que são um
    /// resumo Argon2 (PHC) e conferem com `senha`. Uma cópia nova leva estas mesmas tabelas.
    fn resumos_que_conferem(s: &Servico, senha: &str) -> Vec<String> {
        use argon2::{PasswordHash, PasswordVerifier};
        let c = &s.banco.conn;
        let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type = 'table'").unwrap();
        let tabelas: Vec<String> = st.query_map([], |l| l.get(0)).unwrap().map(|t| t.unwrap()).collect();
        let mut achados = Vec::new();
        for t in tabelas {
            let mut st = c.prepare(&format!("SELECT * FROM \"{t}\"")).unwrap();
            let n = st.column_count();
            let mut linhas = st.query([]).unwrap();
            while let Some(l) = linhas.next().unwrap() {
                for i in 0..n {
                    let Ok(texto) = l.get::<_, String>(i) else { continue };
                    // Sem a vírgula na separação: o resumo PHC tem vírgulas nos parâmetros (m=…,t=…,p=…).
                    for pedaco in texto.split(['"', '\'', ' ']).filter(|p| p.starts_with("$argon2")) {
                        let pedaco = pedaco.replace("\\/", "/");
                        if PasswordHash::new(&pedaco)
                            .is_ok_and(|h| usuarios::argon2().verify_password(senha.as_bytes(), &h).is_ok())
                        {
                            achados.push(format!("{t}: {pedaco}"));
                        }
                    }
                }
            }
        }
        achados
    }

    /// 010 (T017; desenho A §7.5, item 2; B-27; DA7): depois de criar a loja, criar um gerente, promover um operador e
    /// trocar a senha, nenhum resumo guardado no banco (a `usuario`, o log `alteracao` e o resto que vai numa cópia)
    /// confere com uma senha de gerente. O resumo de operador pode ficar (M-3). As linhas dos gerentes têm o marcador.
    #[test]
    fn t017_o_resumo_do_gerente_nunca_aparece() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-gerente-2026", "senha2": "bia-gerente-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let bia = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-caixa-11", "senha2": "caio-caixa-11", "ativo": true }),
        );
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": "caio-gerente-22",
                    "senha2": "caio-gerente-22", "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let r = beta_chamar(
            &mut s,
            "senha_trocar",
            json!({ "atual": "balcao-azul-2026", "nova": "ana-nova-2027", "nova2": "ana-nova-2027" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        for senha in ["balcao-azul-2026", "bia-gerente-2026", "caio-gerente-22", "ana-nova-2027"] {
            assert_eq!(resumos_que_conferem(&s, senha), Vec::<String>::new(), "{senha}");
        }
        assert!(!resumos_que_conferem(&s, "caio-caixa-11").is_empty(), "a conferência acha um resumo que existe");
        for id in [&ana, &bia, &caio] {
            let h: String =
                s.banco.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [id], |l| l.get(0)).unwrap();
            assert_eq!(h, usuarios::MARCADOR_DE_GERENTE, "{id}");
        }
        assert!(entra_com(&s, &ana, "ana-nova-2027") && entra_com(&s, &bia, "bia-gerente-2026"));
        assert!(entra_com(&s, &caio, "caio-gerente-22") && !entra_com(&s, &caio, "caio-caixa-11"));
    }

    /// 010 (T017; §7.5, item 7b; B-25): promover um operador com a senha de gerente igual à de caixa dele é recusado com
    /// o texto, e a linha continua com o resumo de operador (nada foi gravado); com outra senha, a promoção vale.
    #[test]
    fn t017_a_promocao_com_a_senha_de_caixa_e_recusada() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-caixa-11", "senha2": "caio-caixa-11", "ativo": true }),
        );
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let promover = |s: &mut Servico, senha: &str| {
            beta_chamar(
                s,
                "usuario_salvar",
                json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": senha, "senha2": senha,
                        "senha_gerente": "balcao-azul-2026" }),
            )
        };
        let eventos = |s: &Servico| -> i64 {
            s.banco.conn.query_row("SELECT COUNT(*) FROM conta_evento", [], |l| l.get(0)).unwrap()
        };
        let antes = eventos(&s);
        // T023 (parecer 113, B-5): com a senha do gerente errada, a recusa é dela, e não diz se a senha digitada para
        // o Caio é a de caixa dele (sem oráculo).
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": "caio-caixa-11",
                    "senha2": "caio-caixa-11", "senha_gerente": "nao-e-a-senha-1" }),
        );
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha_gerente")), "{r}");
        assert_ne!(r["erro"], TEXTO_SENHA_IGUAL_A_DE_CAIXA, "{r}");
        let r = promover(&mut s, "caio-caixa-11");
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{r}");
        assert_eq!(r["erro"], "A senha de gerente precisa ser diferente da senha de caixa desta pessoa.", "{r}");
        assert!(!usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente);
        assert!(usuarios::conferir_senha(&s.banco.conn, &caio, "caio-caixa-11").is_ok(), "o resumo de operador fica");
        assert_eq!(eventos(&s), antes, "nenhuma conta nasceu");
        let r = promover(&mut s, "caio-gerente-22");
        assert_eq!(r["ok"], true, "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente);
        assert!(entra_com(&s, &caio, "caio-gerente-22"));
    }

    /// 010 (T018; desenho A §8.5, teste 8; B-8): as recusas na origem. Pelo cadastro, rebaixar, desativar ou trocar a
    /// senha de outro gerente; rebaixar e desativar a si mesmo; pelo mapa, rebaixar. Cada uma com o seu texto e sem
    /// gravar nada (a linha, o log e a auditoria ficam iguais). O núcleo recusa também quem o chama direto.
    #[test]
    fn t018_as_recusas_na_origem() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-caixa-11", "senha2": "caio-caixa-11", "ativo": true }),
        );
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": "caio-gerente-22",
                    "senha2": "caio-gerente-22", "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let retrato = |s: &Servico| -> (Vec<(String, bool, bool, String)>, i64, i64) {
            let c = &s.banco.conn;
            let mut q = c.prepare("SELECT id, gerente, ativo, senha_hash FROM usuario ORDER BY id").unwrap();
            let linhas = q.query_map([], |l| Ok((l.get(0)?, l.get(1)?, l.get(2)?, l.get(3)?))).unwrap();
            let linhas = linhas.map(|l| l.unwrap()).collect();
            let n = |t: &str| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |l| l.get(0)).unwrap();
            (linhas, n("alteracao"), n("auditoria"))
        };
        let antes = retrato(&s);
        let salvar = |s: &mut Servico, id: &str, nome: &str, extra: Value| {
            let mut d = json!({ "id": id, "nome": nome, "ativo": true });
            for (k, v) in extra.as_object().unwrap() {
                d[k] = v.clone();
            }
            beta_chamar(s, "usuario_salvar", d)
        };
        let casos = [
            (caio.as_str(), "Caio", json!({ "gerente": false }), "gerente", TEXTO_REBAIXAR_OUTRO),
            (caio.as_str(), "Caio", json!({ "ativo": false }), "ativo", TEXTO_DESATIVAR_OUTRO),
            (
                caio.as_str(),
                "Caio",
                json!({ "senha": "outra-senha-33", "senha2": "outra-senha-33" }),
                "senha",
                usuarios::TEXTO_NAO_REDEFINE_GERENTE,
            ),
            (ana.as_str(), "Ana", json!({ "gerente": false }), "gerente", TEXTO_REBAIXAR_A_SI),
            (ana.as_str(), "Ana", json!({ "ativo": false }), "ativo", TEXTO_DESATIVAR_A_SI),
        ];
        for (id, nome, extra, campo, texto) in casos {
            let r = salvar(&mut s, id, nome, extra.clone());
            assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!(campo)), "{extra} {r}");
            assert_eq!(r["erro"], texto, "{extra}");
            assert_eq!(retrato(&s), antes, "nada gravado: {extra}");
        }
        for (id, texto) in [(&caio, TEXTO_REBAIXAR_OUTRO), (&ana, TEXTO_REBAIXAR_A_SI)] {
            let r = beta_chamar(
                &mut s,
                "gerente_salvar",
                json!({ "acoes": {}, "gerentes": { id.as_str(): false }, "senha": "balcao-azul-2026" }),
            );
            assert_eq!((r["campo"].clone(), r["erro"].clone()), (json!("gerentes"), json!(texto)), "{r}");
            assert_eq!(retrato(&s), antes, "nada gravado pelo mapa");
        }
        let c = &s.banco.conn;
        let e = usuarios::definir_gerente(c, &caio, false).unwrap_err().to_string();
        assert!(e.contains(usuarios::TEXTO_NAO_REBAIXA_GERENTE), "{e}");
        let e = usuarios::alterar(c, &caio, "Caio", false, None).unwrap_err().to_string();
        assert!(e.contains(usuarios::TEXTO_NAO_DESATIVA_GERENTE), "{e}");
        let e = usuarios::alterar(c, &caio, "Caio", true, Some("outra-senha-33")).unwrap_err().to_string();
        assert!(e.contains(usuarios::TEXTO_NAO_REDEFINE_GERENTE), "{e}");
        assert_eq!(retrato(&s), antes, "nada gravado pelo núcleo");
        // O que continua livre: o nome do gerente, pelo cadastro.
        let r = salvar(&mut s, &caio, "Caio Souza", json!({}));
        assert_eq!(r["ok"], true, "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente);
    }

    /// 010 (T017; §7.5, item 8): o aviso de senha curta do gerente olha a senha digitada no login pelo cadeado: a senha
    /// curta entra e fica marcada; a troca (um conjunto de cadeados novo) apaga a marca. Pela M-28, 4 caracteres já
    /// estão dentro da regra do gerente (o "4" do item 8 é de antes dela): a curta aqui tem 3, posta direto no cadeado
    /// (como uma senha de antes; a tela não deixa criá-la).
    #[test]
    fn t017_o_aviso_de_senha_curta_do_gerente() {
        use crate::troca::protocolo4::acao;
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let ac = acao::abrir(&s.banco.conn, "balcao-azul-2026", acao::Quem::SoDoUsuario(&ana)).unwrap();
        acao::trocar_senha(&s.banco.conn, &ac, "caf").unwrap();
        drop(ac);
        s.sessao = None;
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "caf" }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(situacao_senha(&s.banco.conn, &ana).unwrap(), Some(Some(Problema::Curta)), "marcada");
        let trocar = |s: &mut Servico, atual: &str, nova: &str| {
            beta_chamar(s, "senha_trocar", json!({ "atual": atual, "nova": nova, "nova2": nova }))
        };
        assert_eq!(trocar(&mut s, "caf", "bem-mais-comprida-2027")["ok"], true);
        assert_eq!(situacao_senha(&s.banco.conn, &ana).unwrap(), None, "a troca zera a avaliação");
        s.sessao = None;
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "bem-mais-comprida-2027" }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(situacao_senha(&s.banco.conn, &ana).unwrap(), Some(None), "dentro da política");
    }

    /// 010 (T017; §7.5, item 4; B-5), pela API: a troca de senha feita aqui perdeu no empate. O Início do titular mostra
    /// o aviso; o login com a senha que perdeu diz "Senha errada." e o porquê; entrar com a que vale apaga o aviso.
    #[test]
    fn t017_o_aviso_da_senha_nova_que_nao_valeu() {
        use crate::troca::protocolo4::acao;
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let ac = acao::abrir(&s.banco.conn, "balcao-azul-2026", acao::Quem::SoDoUsuario(&ana)).unwrap();
        let conta = ac.conta;
        let (vale, perdeu, da_que_perdeu) = acao::trocas_empatadas(&s.banco.conn, &ac, ["troca-aqui-1", "troca-la-2"]);
        drop(ac);
        acao::anotar_minha_troca(&s.banco.conn, &conta, &da_que_perdeu);
        assert_eq!(s.estado().unwrap()["senhaNovaNaoValeu"], acao::TEXTO_SENHA_NOVA_NAO_VALEU, "o Início do titular");
        s.sessao = None;
        assert_eq!(s.estado().unwrap()["senhaNovaNaoValeu"], Value::Null, "sem ninguém na sessão, nada");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": perdeu }));
        assert_eq!(r["campo"], "senha", "{r}");
        assert_eq!(r["erro"], format!("Senha errada. {}", acao::TEXTO_SENHA_NOVA_NAO_VALEU), "{r}");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": vale }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"]["senhaNovaNaoValeu"], Value::Null, "entrou com a que vale: o aviso some");
    }

    /// 010 (T017; §7.5, item 9; B-4): o estado das contas das leituras de aviso fica na memória: duas leituras sem
    /// mudança no registro recalculam uma vez só; uma mudança (a troca de senha) recalcula.
    #[test]
    fn t017_o_estado_das_contas_em_memoria() {
        use crate::troca::protocolo4::acao::{estado_em_memoria, recalculos_do_estado};
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let comeco = recalculos_do_estado();
        let _ = situacao_senha(&s.banco.conn, &ana).unwrap();
        let _ = estado_em_memoria(&s.banco.conn).unwrap().unwrap();
        let _ = situacao_senha(&s.banco.conn, &ana).unwrap();
        assert!(recalculos_do_estado() - comeco <= 1, "sem mudança, no máximo um cálculo");
        let depois_de_ler = recalculos_do_estado();
        let r = beta_chamar(
            &mut s,
            "senha_trocar",
            json!({ "atual": "balcao-azul-2026", "nova": "ana-nova-2027", "nova2": "ana-nova-2027" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let antes = recalculos_do_estado();
        let e = estado_em_memoria(&s.banco.conn).unwrap().unwrap();
        let _ = estado_em_memoria(&s.banco.conn).unwrap().unwrap();
        assert!(recalculos_do_estado() - antes <= 1, "depois da mudança, também no máximo um cálculo");
        assert!(recalculos_do_estado() > depois_de_ler, "a mudança recalculou");
        assert_eq!(*e, beta_contas(&s), "a memória é o estado de verdade (o conjunto novo)");
    }

    /// 010 (T017; §7.5, item 11): o login não deixa a chave aberta: depois de entrar (e de errar), nenhum pacote fica
    /// vivo.
    #[test]
    fn t017_o_login_nao_deixa_a_chave_aberta() {
        use crate::troca::protocolo4::loja::pacotes_vivos;
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        s.sessao = None;
        let vivos = pacotes_vivos();
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "errada-1234" }));
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(pacotes_vivos(), vivos, "a errada");
        let r = beta_chamar(&mut s, "entrar", json!({ "id": ana, "senha": "balcao-azul-2026" }));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(pacotes_vivos(), vivos, "a certa");
    }

    /// G8: promover um operador pelo cadastro dele cria a conta (com as duas senhas); pelo mapa de gerentes, é
    /// recusado (o mapa não tem a senha da pessoa).
    #[test]
    fn beta_promover_operador() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-1234", "senha2": "caio-1234", "ativo": true }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(&mut s, "gerente_salvar", json!({ "acoes": {}, "gerentes": { caio.clone(): true } }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("gerentes")), "{r}");
        assert!(!usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente, "nada mudou");
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": "caio-gerente-26",
                    "senha2": "caio-gerente-26", "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente);
        assert!(beta_abre(&s, &caio, "caio-gerente-26"));
        // 010 (T018, M-16): o mapa não tira o papel de quem tem conta de gerente (só a própria pessoa, pela saída).
        let r = beta_chamar(&mut s, "gerente_salvar", json!({ "acoes": {}, "gerentes": { caio.clone(): false } }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("gerentes")), "{r}");
        assert_eq!(r["erro"], TEXTO_REBAIXAR_OUTRO, "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &caio).unwrap().gerente, "continua gerente");
        assert_eq!(beta_contas(&s).contas_do_usuario(&caio).count(), 1);
    }

    /// 010 (T018, parecer 77, M-1): a promoção pela ficha fica na auditoria como "Agora é gerente". O passo único da
    /// criação da conta já marca a linha, então o detalhe vem da comparação entre a linha antes e depois, e não do
    /// retorno do `definir_gerente`. A senha digitada é a de gerente nova, não uma troca da senha de caixa.
    #[test]
    fn t018_a_promocao_fica_na_auditoria() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-1234", "senha2": "caio-1234", "ativo": true }),
        );
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": true, "gerente": true, "senha": "caio-gerente-26",
                    "senha2": "caio-gerente-26", "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        use rusqlite::OptionalExtension;
        let detalhes: Option<String> = s
            .banco
            .conn
            .query_row(
                "SELECT detalhes FROM auditoria WHERE acao = 'usuario.alterar' AND entidade_id = ?1
                  ORDER BY quando DESC, rowid DESC LIMIT 1",
                [&caio],
                |l| l.get(0),
            )
            .optional()
            .unwrap();
        let detalhes: Vec<String> = serde_json::from_str(&detalhes.expect("a promoção não foi auditada")).unwrap();
        assert_eq!(detalhes, vec!["Senha de gerente criada".to_string(), "Agora é gerente".to_string()]);
    }

    /// Parecer 79, N-5: a criação de um gerente pela ficha registra o papel na auditoria; a de um caixa, nada a mais.
    #[test]
    fn t021_a_criacao_do_gerente_diz_o_papel() {
        let (mut s, _) = beta_com_codigo();
        let mut ids = Vec::new();
        for (nome, gerente) in [("Bia", true), ("Caio", false)] {
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({ "nome": nome, "senha": "senha-de-26", "senha2": "senha-de-26", "ativo": true,
                        "gerente": gerente, "senha_gerente": "balcao-azul-2026" }),
            );
            assert_eq!(r["ok"], true, "{nome}: {r}");
            ids.push(r["dados"]["id"].as_str().unwrap().to_string());
        }
        let detalhes = |id: &str| -> Vec<String> {
            let t: String = s
                .banco
                .conn
                .query_row(
                    "SELECT detalhes FROM auditoria WHERE acao = 'usuario.criar' AND entidade_id = ?1",
                    [id],
                    |l| l.get(0),
                )
                .unwrap();
            serde_json::from_str(&t).unwrap()
        };
        assert_eq!(detalhes(&ids[0]), vec!["Gerente".to_string()], "a Bia");
        assert!(detalhes(&ids[1]).is_empty(), "o Caio");
    }

    /// 010 (T018, parecer 77, B-8): na Beta, criar ou promover um gerente com "Ativo" desmarcado é recusado no campo
    /// "ativo" (antes, a linha aparecia ativa sem aviso, porque o passo único refaz o "ativo" de quem tem conta).
    #[test]
    fn t018_gerente_inativo_e_recusado() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": false, "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("ativo")), "criar: {r}");
        assert_eq!(r["erro"], TEXTO_GERENTE_SEMPRE_ATIVO, "{r}");
        assert_eq!(beta_contas(&s).contas.len(), 1, "nenhuma conta nova");
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-1234", "senha2": "caio-1234", "ativo": false }),
        );
        assert_eq!(r["ok"], true, "um caixa inativo continua permitido: {r}");
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": caio, "nome": "Caio", "ativo": false, "gerente": true, "senha": "caio-gerente-26",
                    "senha2": "caio-gerente-26", "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("ativo")), "promover: {r}");
        let u = usuarios::buscar(&s.banco.conn, &caio).unwrap();
        assert!(!u.gerente && !u.ativo, "nada mudou");
        assert_eq!(beta_contas(&s).contas.len(), 1, "nenhuma conta nova");
    }

    /// 010 (T021, P2; desenho A §5.5, PD1): a ficha diz quantos gerentes a pessoa ainda pode criar, e o número anda
    /// com o gasto de verdade da criação.
    #[test]
    fn t021_a_tela_diz_quantos_gerentes() {
        use crate::troca::protocolo4::acao;
        // A fórmula pela simulação: uma criação depois da outra, cada uma com o custo do `criar_comum`.
        for saldo in 0..200u32 {
            let (mut resta, mut n) = (saldo, 0);
            while resta > 0 {
                resta -= acao::custo_da_criacao(resta);
                n += 1;
            }
            assert_eq!(acao::gerentes_que_pode_criar(saldo), n, "saldo {saldo}");
        }
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let conta = beta_contas(&s).contas_do_usuario(&ana).next().unwrap().id;
        let saldo = beta_contas(&s).saldo_da_ponta(&conta).unwrap();
        let mudancas = beta_contas(&s).mudancas_restantes(&conta).unwrap() as u32;
        assert_eq!(acao::gerentes_que_pode_criar(saldo), 21, "a primeira nasce com 63, e cada criação gasta 3");
        // Cada criação gasta também uma mudança da conta: vale o menor dos dois limites.
        let r = beta_chamar(&mut s, "gerentes_que_posso_criar", json!({}));
        assert_eq!(r["dados"]["quantos"], json!(21.min(mudancas)), "saldo {saldo}, mudanças {mudancas}: {r}");
        assert!(mudancas < 21, "a conta nova tem menos mudanças que permissões: o teste confere o menor ({mudancas})");
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let depois = beta_contas(&s).saldo_da_ponta(&conta).unwrap();
        assert_eq!(saldo - depois, acao::custo_da_criacao(saldo), "o gasto de verdade é o da conta da tela");
        let r = beta_chamar(&mut s, "gerentes_que_posso_criar", json!({}));
        assert_eq!(r["dados"]["quantos"], json!(20.min(mudancas - 1)), "uma permissão e uma mudança a menos: {r}");
        assert_eq!(r["dados"]["motivo"], json!(null), "com N > 0, sem motivo: {r}");
    }

    /// Parecer 81, B-3a e B-3b: a contagem respeita também o teto de 80 contas da loja, e com 0 o texto diz o porquê
    /// certo (sem mudanças, passar permissões não resolve), na ordem em que a criação recusaria.
    #[test]
    fn t021_a_contagem_pelos_tres_limites() {
        use crate::troca::protocolo4::{acao, contas};
        let pc = |saldo, mudancas, contas_na_loja| acao::pode_criar(saldo, mudancas, contas_na_loja);
        assert_eq!(pc(63, 20, 1), acao::PodeCriar { quantos: 20, motivo: None }, "as mudanças limitam");
        assert_eq!(pc(9, 20, 1), acao::PodeCriar { quantos: 3, motivo: None }, "o saldo limita");
        // 79 contas: cabe uma só (a 2ª seria recusada com o limite de contas).
        assert_eq!(pc(63, 20, contas::CONTAS_MAXIMAS - 1), acao::PodeCriar { quantos: 1, motivo: None });
        assert_eq!(
            pc(63, 20, contas::CONTAS_MAXIMAS),
            acao::PodeCriar { quantos: 0, motivo: Some(contas::TEXTO_LIMITE_DE_CONTAS) }
        );
        assert_eq!(pc(0, 20, 1), acao::PodeCriar { quantos: 0, motivo: Some(acao::TEXTO_SEM_VAGAS) });
        // Sem mudanças, o motivo é esse, mesmo sem saldo nem lugar (o `conferir_tetos_em` recusa por ele primeiro).
        assert_eq!(
            pc(0, 0, contas::CONTAS_MAXIMAS),
            acao::PodeCriar { quantos: 0, motivo: Some(contas::TEXTO_SEM_MUDANCAS) }
        );
        assert_eq!(
            pc(0, 5, contas::CONTAS_MAXIMAS),
            acao::PodeCriar { quantos: 0, motivo: Some(contas::TEXTO_LIMITE_DE_CONTAS) }
        );
    }

    /// M1 da revisão intermediária (V7-B7, doc 23 §4.3): a senha de entrada de um gerente não muda sem ele. Antes da
    /// T018 o caminho era rebaixar, redefinir a senha como operadora e promover de novo (que pedia as duas senhas);
    /// desde a T018 (M-16, M-24) o primeiro passo já é recusado: o gerente não é rebaixado por outro, nem a senha dele
    /// trocada pelo cadastro, e nada muda na linha nem nas contas. A re-promoção depois da saída é da fase C.
    #[test]
    fn beta_repromover_pede_as_duas_senhas() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "balcao-azul-2026" }),
        );
        let bia = r["dados"]["id"].as_str().unwrap().to_string();
        assert!(beta_abre(&s, &bia, "bia-senha-2026"));
        let r =
            beta_chamar(&mut s, "usuario_salvar", json!({ "id": bia, "nome": "Bia", "ativo": true, "gerente": false }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("gerente")), "rebaixar: {r}");
        assert_eq!(r["erro"], TEXTO_REBAIXAR_OUTRO, "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &bia).unwrap().gerente, "continua gerente");
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": bia, "nome": "Bia", "ativo": true, "senha": "da-ana-1234", "senha2": "da-ana-1234" }),
        );
        assert_eq!(r["ok"], false, "a senha dada pela Ana: {r}");
        let hash: String =
            s.banco.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&bia], |l| l.get(0)).unwrap();
        assert_eq!(hash, usuarios::MARCADOR_DE_GERENTE, "a linha guarda o marcador");
        assert_eq!(beta_contas(&s).contas_do_usuario(&bia).count(), 1, "nenhuma conta nova");
        assert!(beta_abre(&s, &bia, "bia-senha-2026"), "a senha dela continua a que abre");
        assert!(!beta_abre(&s, &bia, "da-ana-1234"), "a senha que a Ana deu não abre conta nenhuma");
    }

    /// 010 (T015, parecer 48, B-4; B-8): pela API, salvar de novo quem já é gerente (com as duas senhas, como numa
    /// promoção) não cria uma segunda conta para a linha: o caminho normal nunca põe duas contas num gerente ativo.
    #[test]
    fn t015_salvar_quem_ja_e_gerente_nao_cria_outra_conta() {
        let (mut s, _) = beta_com_codigo();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "balcao-azul-2026" }),
        );
        let bia = r["dados"]["id"].as_str().unwrap().to_string();
        assert_eq!(beta_contas(&s).contas_do_usuario(&bia).count(), 1);
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "id": bia, "nome": "Bia", "ativo": true, "gerente": true, "senha_gerente": "balcao-azul-2026" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(beta_contas(&s).contas_do_usuario(&bia).count(), 1, "continua uma conta só");
    }

    /// V7-B7: a senha de um gerente só ele mesmo troca: pelo cadastro, nem outro gerente nem ele mesmo a redefinem.
    #[test]
    fn beta_redefinir_a_senha_de_um_gerente_e_recusado() {
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "balcao-azul-2026" }),
        );
        let bia = r["dados"]["id"].as_str().unwrap().to_string();
        for (id, nome) in [(&bia, "Bia"), (&ana, "Ana")] {
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({ "id": id, "nome": nome, "ativo": true, "senha": "outra-senha-26", "senha2": "outra-senha-26" }),
            );
            assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{nome}: {r}");
        }
        assert!(beta_abre(&s, &bia, "bia-senha-2026") && beta_abre(&s, &ana, "balcao-azul-2026"), "nada mudou");
    }

    /// E8: a troca de senha do gerente deixa o cadeado e a senha de entrada iguais (a nova abre, a antiga não), e o
    /// código de recuperação continua abrindo.
    #[test]
    fn beta_troca_de_senha_do_gerente() {
        use crate::troca::protocolo4::{guardado, loja as p4};
        let (mut s, codigo) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(
            &mut s,
            "senha_trocar",
            json!({ "atual": "errada", "nova": "nova-1234", "nova2": "nova-1234" }),
        );
        assert_eq!(r["campo"], "atual", "{r}");
        let r = beta_chamar(
            &mut s,
            "senha_trocar",
            json!({ "atual": "balcao-azul-2026", "nova": "verde-claro-2027", "nova2": "verde-claro-2027" }),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert!(beta_abre(&s, &ana, "verde-claro-2027"));
        assert!(!beta_abre(&s, &ana, "balcao-azul-2026"));
        assert!(entra_com(&s, &ana, "verde-claro-2027"), "a entrada é a mesma (T017: pelo cadeado)");
        assert!(!entra_com(&s, &ana, "balcao-azul-2026"), "a antiga não entra mais");
        let raiz = guardado::raiz(&s.banco.conn).unwrap().unwrap();
        let contas = guardado::contas(&s.banco.conn, &raiz).unwrap();
        let c = contas.contas_do_usuario(&ana).next().unwrap();
        let (posicao, _, cad) = c.cadeados.clone().unwrap();
        assert_eq!(posicao, 2, "o conjunto novo é o seguinte da corrente");
        assert!(p4::abrir(cad.de(p4::Finalidade::Codigo).unwrap(), &codigo, p4::Finalidade::Codigo, &raiz, &c.chave)
            .is_ok());
    }

    /// G10: um gerente que chegou pela troca sem a chave da loja (`gerente = 1` sem conta) não assina nada: criar um
    /// gerente falha com o texto, e nada é gravado.
    #[test]
    fn beta_gerente_sem_conta_nao_assina() {
        let (mut s, _) = beta_com_codigo();
        let disp = s.banco.dispositivo.clone();
        let forjado = usuarios::criar(&s.banco.conn, &disp, "Zé", "ze-senha-1234", true).unwrap();
        usuarios::definir_gerente(&s.banco.conn, &forjado.id, true).unwrap();
        s.sessao = Some(Sessao { usuario_id: forjado.id.clone(), nome: "Zé".into(), gerente: true, conta: None });
        let antes = beta_contas(&s).contas.len();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Bia", "senha": "bia-senha-2026", "senha2": "bia-senha-2026", "gerente": true,
                    "ativo": true, "senha_gerente": "ze-senha-1234" }),
        );
        assert_eq!(r["ok"], false, "{r}");
        // T023 (parecer 113, M-2): numa loja da Beta, a linha de gerente sem conta vale como operador; a sessão forjada
        // perde o gerente já ao refazer a sessão, e o pedido para antes (só o gerente pode).
        assert_eq!(r["campo"], "gerente", "{r}");
        assert!(!s.sessao.as_ref().unwrap().gerente, "a sessão sem conta não é de gerente");
        assert_eq!(beta_contas(&s).contas.len(), antes);
        assert!(usuarios::listar(&s.banco.conn, false).unwrap().iter().all(|u| u.nome != "Bia"), "nada foi gravado");
    }

    /// H8: com um operador na tela, a senha de um gerente abre a conta dele (a conta que abre é a que age); acima de 8
    /// gerentes ativos, a tela pede o nome. I9: as senhas erradas contam no contador do aperto, com a espera.
    #[test]
    fn beta_operador_na_tela_e_o_contador() {
        use crate::troca::protocolo4::acao::{self, Quem};
        let (mut s, _) = beta_com_codigo();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let r = beta_chamar(
            &mut s,
            "usuario_salvar",
            json!({ "nome": "Caio", "senha": "caio-1234", "senha2": "caio-1234",
                                                               "ativo": true }),
        );
        let caio = r["dados"]["id"].as_str().unwrap().to_string();
        let a = acao::abrir(&s.banco.conn, "balcao-azul-2026", Quem::DaTela(&caio)).unwrap();
        assert_eq!(a.usuario_id, ana, "a conta que abre é a da Ana");
        assert!(acao::abrir(&s.banco.conn, "balcao-azul-2026", Quem::SoDoUsuario(&caio)).is_err());
        // O contador: 5 erradas, e a 6ª espera (mesmo com a senha certa).
        for _ in 0..TENTATIVAS_MAXIMAS {
            let e = s.abrir_acao_de_gerente("errada", Quem::DaTela(&ana), "senha").unwrap_err();
            assert_eq!(e.nome_do_campo(), Some("senha"));
        }
        let e = s.abrir_acao_de_gerente("balcao-azul-2026", Quem::DaTela(&ana), "senha").unwrap_err();
        assert!(e.to_string().contains("Espere"), "{e}");
        usuarios::limpar_falhas(&s.banco.conn, "gerente").unwrap();
        // Mais de 8 gerentes ativos: a tela pede o nome.
        for i in 0..8 {
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({ "nome": format!("Gerente {i}"), "senha": format!("senha-g-{i}-26"),
                        "senha2": format!("senha-g-{i}-26"), "gerente": true, "ativo": true,
                        "senha_gerente": "balcao-azul-2026" }),
            );
            assert_eq!(r["ok"], true, "{r}");
        }
        let e = acao::abrir(&s.banco.conn, "balcao-azul-2026", Quem::DaTela(&caio)).unwrap_err();
        assert_eq!(e.nome_do_campo(), Some("gerente"));
        assert!(acao::abrir(&s.banco.conn, "balcao-azul-2026", Quem::Gerente(&ana)).is_ok(), "escolhido pelo nome");
    }

    /// 010 (T021, P5; parecer 73, N-10): acima de 8 gerentes ativos, o aperto pelo caminho demorado pede o nome; com o
    /// gerente escolhido (o campo `gerente` dos dados), só as contas dele são tentadas.
    #[test]
    fn t021_mais_de_8_gerentes_pelo_aperto() {
        let pasta = std::env::temp_dir().join(format!("t021-p5-{}", crate::tempo::novo_id()));
        let mut s = Servico::abrir_para_teste(&pasta.join("rustinho.db"), false).unwrap();
        let senha = "balcao-azul-2026";
        let r = beta_chamar(
            &mut s,
            "configurar_inicio",
            json!({ "loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":senha,"senha2":senha }),
        );
        assert_eq!(r["ok"], true, "{r}");
        let ana = s.quem().unwrap();
        let mut outro = String::new();
        for i in 0..8 {
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({ "nome": format!("Gerente {i}"), "senha": format!("senha-g-{i}-26"),
                        "senha2": format!("senha-g-{i}-26"), "gerente": true, "ativo": true, "senha_gerente": senha }),
            );
            assert_eq!(r["ok"], true, "{r}");
            outro = r["dados"]["id"].as_str().unwrap().to_string();
        }
        let lista = beta_chamar(&mut s, "gerentes_para_escolher", json!({}));
        let nomes: Vec<&str> = lista["dados"].as_array().unwrap().iter().map(|g| g["nome"].as_str().unwrap()).collect();
        assert_eq!(nomes.len(), 9, "{lista}");
        assert!(nomes.contains(&"Ana"), "{lista}");
        let liberar = |s: &mut Servico, dados: Value| -> Value {
            match s.preparar_aperto("gerente_liberar", &dados.to_string()).unwrap().conferir() {
                Ok(c) => serde_json::from_str(&s.concluir_aperto(c)).unwrap(),
                Err(e) => serde_json::from_str(&e).unwrap(),
            }
        };
        let r = liberar(&mut s, json!({ "senha": senha, "acao": "financeiro" }));
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("gerente")), "sem o nome: {r}");
        assert_eq!(r["erro"], crate::troca::protocolo4::acao::TEXTO_ESCOLHA_O_GERENTE, "{r}");
        // Parecer 81, B-5: um caixa (ativo ou não) não entra na lista; o nome dele, um id que não existe e o de um
        // caixa inativo dão o texto de sem conta, sem derivar nem contar tentativa (a senha errada logo abaixo ainda
        // é "senha", não a espera de quem errou).
        let mut caixas = Vec::new();
        for (nome, ativo) in [("Caio", true), ("Dora", false)] {
            let r = beta_chamar(
                &mut s,
                "usuario_salvar",
                json!({ "nome": nome, "senha": "caixa-1234", "senha2": "caixa-1234", "ativo": ativo }),
            );
            assert_eq!(r["ok"], true, "{r}");
            caixas.push(r["dados"]["id"].as_str().unwrap().to_string());
        }
        let lista = beta_chamar(&mut s, "gerentes_para_escolher", json!({}));
        let nomes: Vec<&str> = lista["dados"].as_array().unwrap().iter().map(|g| g["nome"].as_str().unwrap()).collect();
        assert_eq!(nomes.len(), 9, "só os gerentes ativos: {lista}");
        assert!(!nomes.contains(&"Caio") && !nomes.contains(&"Dora"), "{lista}");
        let liberados_antes =
            s.banco.conn.query_row("SELECT COUNT(*) FROM auditoria", [], |l| l.get::<_, i64>(0)).unwrap();
        for quem in [caixas[0].as_str(), caixas[1].as_str(), "nao-existe"] {
            let r = liberar(&mut s, json!({ "senha": senha, "acao": "financeiro", "gerente": quem }));
            assert_eq!(r["ok"], false, "{quem}: {r}");
            assert_eq!(r["erro"], crate::troca::protocolo4::acao::TEXTO_SEM_CONTA, "{quem}: {r}");
        }
        let liberados = s.banco.conn.query_row("SELECT COUNT(*) FROM auditoria", [], |l| l.get::<_, i64>(0)).unwrap();
        assert_eq!(liberados, liberados_antes, "nada gravado na auditoria");
        let r = liberar(&mut s, json!({ "senha": senha, "acao": "financeiro", "gerente": outro }));
        assert_eq!(
            (r["ok"].clone(), r["campo"].clone()),
            (json!(false), json!("senha")),
            "a senha da Ana em outro: {r}"
        );
        usuarios::limpar_falhas(&s.banco.conn, "gerente").unwrap();
        let r = liberar(&mut s, json!({ "senha": senha, "acao": "financeiro", "gerente": ana }));
        assert_eq!(r["ok"], true, "com o nome escolhido: {r}");
        drop(s);
        std::fs::remove_dir_all(pasta).unwrap();
    }

    /// B3 da revisão intermediária (E2): se a identidade deste computador não abre, a criação da loja falha inteira, com
    /// o texto, e nada é gravado (nem a loja, nem o usuário, nem a linha-raiz). Aqui o arquivo da identidade é uma
    /// pasta, e o cofre não consegue lê-lo.
    #[test]
    fn beta_criacao_da_loja_tudo_ou_nada() {
        let pasta = std::env::temp_dir().join(format!("rustinho-beta-tudo-ou-nada-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let mut s = Servico::abrir(&caminho).unwrap();
        let identidade = crate::troca::protocolo4::cofre::caminho_identidade(
            &pasta,
            &crate::troca::protocolo4::cofre::Modo::Instalado,
        )
        .unwrap();
        std::fs::create_dir_all(&identidade).unwrap();
        std::fs::write(identidade.join("estorvo"), b"x").unwrap();
        let r: Value = serde_json::from_str(&s.chamar(
            "configurar_inicio",
            r#"{"loja":"Loja Teste","caixa":"Caixa 1","nome":"Ana","senha":"balcao-azul-2026","senha2":"balcao-azul-2026"}"#,
        ))
        .unwrap();
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["erro"], crate::loja::TEXTO_IDENTIDADE_NAO_ABRIU);
        let c = &s.banco.conn;
        assert_eq!(usuarios::quantidade(c).unwrap(), 0, "nenhum usuário");
        assert!(crate::troca::protocolo4::guardado::raiz(c).unwrap().is_none(), "nenhuma linha-raiz");
        assert!(config::ler(c, "loja_nome").unwrap().is_none(), "nem o nome da loja");
        drop(s);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// 010 (T005 P6, F3): as boas-vindas de um computador vazio listam só as cópias da Beta (tipo 4); a de antes da
    /// Beta (aqui, a tipo 0 de uma loja sem a linha-raiz; T006b, P6: a tipo 3 não é mais gerada), na mesma pasta, não
    /// aparece.
    #[test]
    fn beta_boas_vindas_so_com_as_copias_da_beta() {
        let raiz = std::env::temp_dir().join(format!("rustinho-beta-boas-vindas-{}", crate::tempo::novo_id()));
        let pasta = raiz.join("pendrive");
        std::fs::create_dir_all(&pasta).unwrap();
        let fazer_em = |nome: &str, beta: bool| -> String {
            let c = raiz.join(nome).join("rustinho.db");
            std::fs::create_dir_all(c.parent().unwrap()).unwrap();
            let b = crate::banco::Banco::abrir(&c).unwrap();
            if beta {
                crate::faixas::para_testes::configurar_da_beta(&b, "Caixa 1", "1111");
            } else {
                crate::faixas::para_testes::configurar(&b, "Caixa 9", 0);
            }
            drop(b);
            let feito = backup::fazer(&c, false).unwrap();
            let origem = std::path::PathBuf::from(&feito.arquivo);
            let destino = pasta.join(origem.file_name().unwrap());
            std::fs::copy(&origem, &destino).unwrap();
            destino.display().to_string()
        };
        let da_beta = fazer_em("beta", true);
        let de_antes = fazer_em("antes", false);
        let (cv, mut s) = {
            let c = raiz.join("vazio").join("rustinho.db");
            (c.clone(), Servico::abrir(&c).unwrap())
        };
        let _ = cv;
        let r: Value =
            serde_json::from_str(&s.chamar("inicio_copias", &json!({ "pasta": pasta }).to_string())).unwrap();
        let caminhos: Vec<String> =
            r["dados"].as_array().unwrap().iter().map(|c| c["caminho"].as_str().unwrap().to_string()).collect();
        assert_eq!(caminhos, vec![da_beta], "{r}");
        assert!(!caminhos.contains(&de_antes));
        drop(s);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// f) Pela api, do jeito que a tela usa: com duas peças com o mesmo
    /// código, o leitor não escolhe nenhuma (mostra as duas), a etiqueta é
    /// recusada e o gerente vê a repetição.
    #[test]
    fn leitor_e_etiqueta_com_codigo_repetido() {
        use crate::faixas::para_testes::*;
        let mut s = conectado();
        let u = s.sessao.as_ref().unwrap().usuario_id.clone();
        let p = peca_com(&s.banco, &u, "Filtro de óleo", "1").unwrap();
        let chamar = |s: &mut Servico, c: &str, d: Value| -> Value {
            serde_json::from_str(&crate::apoio_chave::chamar(NAO_REPETIR, c, &d.to_string(), |x| s.chamar(c, x)))
                .unwrap()
        };
        let r = chamar(&mut s, "produto_por_codigo", json!({ "texto": "1" }));
        assert_eq!(r["dados"]["id"], json!(p), "código de uma peça só: entra direto");
        let (b, ub) = loja("Outra loja");
        peca_com(&b, &ub, "Pastilha de freio", "1").unwrap();
        receber(&mut s.banco, &b);
        let r = chamar(&mut s, "produto_por_codigo", json!({ "texto": "1" }));
        assert_eq!(r["ok"], true);
        assert!(r["dados"]["id"].is_null(), "{r}");
        assert_eq!(r["dados"]["repetidos"], 2);
        assert_eq!(r["dados"]["opcoes"].as_array().unwrap().len(), 2);
        let e = chamar(&mut s, "etiqueta_previa", json!({ "id": p }));
        assert!(e["dados"]["bloqueio"].as_str().unwrap().contains("também é da peça"), "{e}");
        // Caso 4 (C8): diz a parte certa de resolver.
        assert!(e["dados"]["bloqueio"].as_str().unwrap().contains("Assistente de XML › Duplicatas"), "{e}");
        let pedido = json!({ "itens": [{ "produtoId": p, "quantidade": 1 }], "modelo": "", "inicio": 1,
                             "barras": true, "loja": false, "ajusteX": 0, "ajusteY": 0 });
        let i = chamar(&mut s, "impressao", json!({ "tipo": "etiquetas", "id": pedido.to_string() }));
        assert_eq!(i["ok"], false, "{i}");
        let sit = chamar(&mut s, "codigos_situacao", json!({}));
        assert_eq!(sit["ok"], true, "{sit}");
        assert_eq!(sit["dados"]["repetidos"].as_array().unwrap().len(), 1);
    }

    /// g) Pela api, do jeito que a tela usa: o banco é uma cópia (a
    /// identidade do computador não bate), o caixa não dá código e só o
    /// gerente o registra como caixa novo, que ganha identificador novo.
    #[test]
    fn copia_do_banco_so_o_gerente_registra_como_caixa_novo() {
        let mut s = conectado();
        let antigo = s.banco.dispositivo.clone();
        // Os dois comandos são só do gerente.
        for c in ["codigos_confirmar_computador", "codigos_registrar_caixa_novo"] {
            assert_eq!(acao_do_comando(c), Some("gerente"), "{c}");
        }
        // A peça criada antes da cópia tem código.
        let ficha = chamar(&mut s, "produto_novo", "{}");
        assert!(ficha["dados"]["codigoPrevisto"].as_str().unwrap().ends_with("-0001"));
        // O banco vira cópia.
        config::gravar(&s.banco.conn, "computador_id", &crate::computador::impressao("outro-pc")).unwrap();
        faixas::conferir_computador(&s.banco.conn, crate::computador::atual().as_deref()).unwrap();
        let sit = chamar(&mut s, "codigos_situacao", "{}");
        assert_eq!(sit["dados"]["bloqueio"]["motivo"], "copia");
        assert_eq!(sit["dados"]["bloqueio"]["podeRegistrar"], true);
        let ficha = chamar(&mut s, "produto_novo", "{}");
        assert_eq!(ficha["dados"]["codigoPrevisto"], "");
        assert!(ficha["dados"]["codigoAviso"].as_str().unwrap().contains("outro computador"), "{ficha}");
        // Confirmar "o computador de sempre" não vale para uma cópia.
        let r = chamar(&mut s, "codigos_confirmar_computador", "{}");
        assert_eq!(r["ok"], false, "{r}");
        // O aviso do Início.
        let avisos = crate::avisos::do_dia(&s.banco.conn).unwrap();
        assert!(avisos.iter().any(|a| a.id == "codigos_bloqueio"));
        // TEL-11. Uma tentativa inválida não troca a identidade nem consome o bloqueio.
        for nome in ["", "   ", "Caixa 1", "  cAIXA   1 ", &"A".repeat(31), &"Á".repeat(61)] {
            let r = chamar(&mut s, "codigos_registrar_caixa_novo", &json!({"nome":nome}).to_string());
            assert_eq!(r["ok"], false, "nome inválido aceito");
            assert_eq!(r["campo"], "nome");
            assert_eq!(config::nome_caixa(&s.banco.conn).unwrap(), "Caixa 1");
            assert_eq!(s.banco.dispositivo, antigo);
            assert!(faixas::bloqueio(&s.banco.conn).unwrap().is_some());
        }
        // Registrar como caixa novo.
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", r#"{"nome":"Caixa 7"}"#);
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["dados"]["bloqueio"].is_null());
        assert_ne!(s.banco.dispositivo, antigo);
        assert_eq!(config::ler(&s.banco.conn, "dispositivo_id").unwrap().unwrap(), s.banco.dispositivo);
        assert_eq!(config::nome_caixa(&s.banco.conn).unwrap(), "Caixa 7");
        // Sem bloqueio, não há o que registrar.
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", "{}");
        assert_eq!(r["ok"], false, "{r}");
        // O que o caixa novo faz já sai com o identificador novo.
        let r = chamar(&mut s, "estado", "{}");
        assert_eq!(r["ok"], true);
    }

    /// g) Registrar como caixa novo recomeça a troca do zero com cada caixa conhecido: o que veio de cada um é pedido de
    /// novo, os outros também recomeçam com este, e a numeração das alterações não volta para trás. Os caixas
    /// conhecidos ficam na lista. Um registro recusado não mexe na troca.
    #[test]
    fn registrar_como_caixa_novo_recomeca_a_troca_com_cada_caixa() {
        fn pares(s: &Servico) -> Value {
            let sql =
                "SELECT json_group_array(json_array(dispositivo, nome, endereco, cursor, marca, geracao, completo_em))
                         FROM (SELECT * FROM sync_par ORDER BY dispositivo)";
            serde_json::from_str(&s.banco.conn.query_row(sql, [], |l| l.get::<_, String>(0)).unwrap()).unwrap()
        }
        fn um(s: &Servico, sql: &str) -> i64 {
            s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap()
        }
        let mut s = conectado();
        let antigo = s.banco.dispositivo.clone();
        s.banco
            .conn
            .execute_batch(
                "INSERT INTO sync_par (dispositivo, nome, endereco, cursor, marca, geracao, completo_em) VALUES
                    ('caixa-2', 'Caixa 2', '10.0.0.2:47810', 41, 'marca-2', 'geracao-2', '2026-12-01T10:00:00.000Z'),
                    ('caixa-3', 'Caixa 3', '', 7, 'marca-3', 'geracao-3', NULL)",
            )
            .unwrap();
        let como_estava = pares(&s);
        let geracao_da_troca = crate::sync::geracao(&s.banco.conn).unwrap();
        let geracao_dos_codigos = faixas::geracao(&s.banco.conn).unwrap();
        let ultima = um(&s, "SELECT MAX(seq) FROM alteracao");
        assert!(ultima > 0);

        // Sem bloqueio, o registro é recusado e a troca continua de onde estava.
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", r#"{"nome":"Caixa 7"}"#);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(pares(&s), como_estava);
        assert_eq!(crate::sync::geracao(&s.banco.conn).unwrap(), geracao_da_troca);

        // Uma cópia, registrada como caixa novo.
        config::gravar(&s.banco.conn, "computador_id", &crate::computador::impressao("outro-pc")).unwrap();
        faixas::conferir_computador(&s.banco.conn, crate::computador::atual().as_deref()).unwrap();
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", r#"{"nome":"Caixa 7"}"#);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(
            pares(&s),
            json!([
                ["caixa-2", "Caixa 2", "10.0.0.2:47810", 0, null, null, null],
                ["caixa-3", "Caixa 3", "", 0, null, null, null]
            ])
        );
        assert_ne!(crate::sync::geracao(&s.banco.conn).unwrap(), geracao_da_troca);
        assert!(um(&s, "SELECT seq FROM sqlite_sequence WHERE name = 'alteracao'") >= ultima);
        // As faixas também recomeçam, e o distribuidor continua sendo quem era (não vira um banco de antes das faixas).
        assert_ne!(faixas::geracao(&s.banco.conn).unwrap(), geracao_dos_codigos);
        assert_ne!(antigo, s.banco.dispositivo);
        assert!(faixas::distribuidor(&s.banco.conn).unwrap().is_none());
        assert_ne!(config::ler(&s.banco.conn, "codigos_legado").unwrap().as_deref(), Some("1"));
        assert_eq!(config::ler(&s.banco.conn, "computador_id").unwrap(), crate::computador::atual());
        assert!(!faixas::copia_detectada(&s.banco.conn).unwrap());
    }

    /// g) Banco de antes da conferência do computador: o gerente confirma que
    /// este é o computador de sempre e o caixa volta a dar códigos.
    #[test]
    fn banco_sem_registro_do_computador_o_gerente_confirma() {
        let mut s = conectado();
        s.banco.conn.execute("DELETE FROM config WHERE chave = 'computador_id'", []).unwrap();
        faixas::conferir_computador(&s.banco.conn, crate::computador::atual().as_deref()).unwrap();
        let sit = chamar(&mut s, "codigos_situacao", "{}");
        assert_eq!(sit["dados"]["bloqueio"]["motivo"], "sem_registro");
        assert_eq!(sit["dados"]["bloqueio"]["podeConfirmar"], true);
        let r = chamar(&mut s, "codigos_confirmar_computador", "{}");
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["dados"]["bloqueio"].is_null());
        let ficha = chamar(&mut s, "produto_novo", "{}");
        assert_ne!(ficha["dados"]["codigoPrevisto"], "");
    }

    /// Peça e cliente que ficaram com código a definir recebem o código assim que o gerente resolve o motivo, em cada um
    /// dos comandos dos códigos, sem esperar a próxima manutenção (T100, passo 10: quem dá os códigos mudou de módulo).
    #[test]
    fn comandos_dos_codigos_dao_na_hora_os_codigos_que_faltavam() {
        /// Uma peça e um cliente novos; devolve os códigos que os dois têm depois.
        fn cadastrar(s: &Servico, nome: &str) -> [String; 2] {
            let c = &s.banco.conn;
            let ana: String = c.query_row("SELECT id FROM usuario WHERE nome = 'Ana'", [], |l| l.get(0)).unwrap();
            faixas::para_testes::peca(&s.banco, &ana, nome);
            let mut f = pessoas::ficha_nova(c, "cliente").unwrap();
            f.nome = nome.into();
            pessoas::salvar(c, &s.banco.dispositivo, &ana, &f).unwrap();
            codigos(s, nome)
        }
        fn codigos(s: &Servico, nome: &str) -> [String; 2] {
            ["produto", "pessoa"].map(|t| {
                let sql = format!("SELECT codigo FROM {t} WHERE nome = ?1");
                s.banco.conn.query_row(&sql, [nome], |l| l.get(0)).unwrap()
            })
        }
        fn conferir_computador(s: &Servico) {
            faixas::conferir_computador(&s.banco.conn, crate::computador::atual().as_deref()).unwrap();
        }
        let sem_codigo = [String::new(), String::new()];
        let mut s = conectado();
        let um = cadastrar(&s, "Um");
        assert!(um[0].ends_with("-0001") && um[1].ends_with("-0002"));

        // O gerente confirma que este é o computador de sempre. O banco é de antes das faixas: na mesma hora o caixa
        // passa a distribuir, ganha uma faixa e dá os códigos.
        let sql = "DELETE FROM config WHERE chave IN ('computador_id', 'codigos_distribuidor')";
        s.banco.conn.execute(sql, []).unwrap();
        config::gravar(&s.banco.conn, "codigos_legado", "1").unwrap();
        faixas::nova_geracao(&s.banco.conn, "teste").unwrap();
        conferir_computador(&s);
        assert_eq!(cadastrar(&s, "Dois"), sem_codigo);
        let r = chamar(&mut s, "codigos_confirmar_computador", "{}");
        assert_eq!(r["ok"], true, "{r}");
        assert!(codigos(&s, "Dois").iter().all(|c| !c.is_empty() && c != "1"), "{:?}", codigos(&s, "Dois"));

        // Outro caixa distribuía as faixas e este ficou sem nenhuma: ele passa a distribuir.
        config::gravar(&s.banco.conn, "codigos_distribuidor", "outro-caixa").unwrap();
        faixas::nova_geracao(&s.banco.conn, "teste").unwrap();
        assert!(cadastrar(&s, "Três").iter().all(|c| !c.is_empty()));
        let r = chamar(&mut s, "codigos_assumir", "{}");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(faixas::distribuidor(&s.banco.conn).unwrap().as_deref(), Some("outro-caixa"));
        let tres = codigos(&s, "Três");
        assert!(tres.iter().all(|c| !c.is_empty()) && tres != codigos(&s, "Dois"), "{tres:?}");

        // O que outro caixa deixou a definir só recebe código quando o gerente pede.
        assert!(cadastrar(&s, "Quatro").iter().all(|c| !c.is_empty()));
        for t in ["produto", "pessoa"] {
            let sql = format!("UPDATE {t} SET codigo = '', dispositivo = 'outro-caixa' WHERE nome = 'Quatro'");
            assert_eq!(s.banco.conn.execute(&sql, []).unwrap(), 1);
        }
        let r = chamar(&mut s, "codigos_assumir", "{}");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(codigos(&s, "Quatro"), sem_codigo);
        let r = chamar(&mut s, "codigos_definir_pendentes", "{}");
        assert_eq!(r["ok"], true, "{r}");
        assert!(codigos(&s, "Quatro").iter().all(|c| !c.is_empty()), "{:?}", codigos(&s, "Quatro"));
        let sql = "SELECT detalhes FROM auditoria WHERE acao = 'codigos.definir'";
        let anotado: String = s.banco.conn.query_row(sql, [], |l| l.get(0)).unwrap();
        assert!(anotado.contains("1 peças e 1 clientes ou fornecedores"), "{anotado}");

        // Um caixa novo tem nome distinto e emite seus códigos sem um distribuidor.
        s.banco.conn.execute("DELETE FROM config WHERE chave = 'codigos_distribuidor'", []).unwrap();
        config::gravar(&s.banco.conn, "codigos_legado", "1").unwrap();
        config::gravar(&s.banco.conn, "computador_id", &crate::computador::impressao("outro-pc")).unwrap();
        conferir_computador(&s);
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", "{}");
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(r["campo"], "nome", "{r}");
        let r = chamar(&mut s, "codigos_registrar_caixa_novo", r#"{"nome":"Caixa 7"}"#);
        assert_eq!(r["ok"], true, "{r}");
        assert!(faixas::distribuidor(&s.banco.conn).unwrap().is_none());
        let cinco = cadastrar(&s, "Cinco");
        assert!(cinco[0].ends_with("-0001") && cinco[1].ends_with("-0002"));
        assert_ne!(um[0], cinco[0]);
        assert_eq!(codigos(&s, "Um"), um);
    }

    /// PEND-01 pela API: a ficha nova de cliente mostra o código previsto; o
    /// código sai da faixa ao salvar; o gerente resolve um código repetido.
    #[test]
    fn codigo_de_cliente_sai_da_faixa_e_o_gerente_resolve_repetido() {
        let mut s = conectado();
        assert_eq!(acao_do_comando("codigos_pessoa_dar_novo"), None);
        let ficha = chamar(&mut s, "pessoa_nova", r#"{"papel":"cliente"}"#);
        assert_eq!(ficha["dados"]["codigo"], "");
        let c = ficha["dados"]["codigoPrevisto"].as_str().unwrap();
        assert!(c.ends_with("-0001"));
        let mut f = ficha["dados"].clone();
        f["nome"] = json!("Cliente Um");
        let r = chamar(&mut s, "pessoa_salvar", &f.to_string());
        assert_eq!(r["ok"], true, "{r}");
        let id1 = r["dados"]["id"].as_str().unwrap_or_default().to_string();
        let aberta = chamar(&mut s, "pessoa_abrir", &json!({ "id": id1 }).to_string());
        assert_eq!(aberta["dados"]["codigo"], c);
        // Outro cadastro com o mesmo código (chegou de outra loja): o assistente mostra as duas opções.
        let mut g = chamar(&mut s, "pessoa_nova", r#"{"papel":"fornecedor"}"#)["dados"].clone();
        g["nome"] = json!("Fornecedor Dois");
        let r = chamar(&mut s, "pessoa_salvar", &g.to_string());
        let id2 = r["dados"]["id"].as_str().unwrap_or_default().to_string();
        s.banco.conn.execute("UPDATE pessoa SET codigo = ?2 WHERE id = ?1", rusqlite::params![id2, c]).unwrap();
        let sit = chamar(&mut s, "codigos_situacao", "{}");
        assert_eq!(sit["dados"]["pessoasRepetidas"][0]["codigo"], c);
        assert_eq!(sit["dados"]["pessoasRepetidas"][0]["pessoas"].as_array().unwrap().len(), 2);
        let r = chamar(&mut s, "codigos_pessoa_dar_novo", &json!({ "id": id2 }).to_string());
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["dados"]["pessoasRepetidas"].as_array().unwrap().is_empty());
        let aberta = chamar(&mut s, "pessoa_abrir", &json!({ "id": id2 }).to_string());
        assert_eq!(aberta["dados"]["codigo"], c.replace("-0001", "-0003"));
    }

    fn chamar(s: &mut Servico, c: &str, d: &str) -> Value {
        serde_json::from_str(&crate::apoio_chave::chamar(NAO_REPETIR, c, d, |x| s.chamar(c, x))).unwrap()
    }

    fn categorias_teste(s: &Servico) -> i64 {
        s.banco.conn.query_row("SELECT COUNT(*) FROM categoria WHERE id = 't'", [], |l| l.get(0)).unwrap()
    }

    /// C-15: pânico antes do commit desfaz a gravação e bloqueia novas
    /// gravações; consultas continuam.
    #[test]
    fn panico_antes_do_commit_desfaz_e_bloqueia() {
        let mut s = conectado();
        let r = chamar(&mut s, "__teste_panico", r#"{"onde":"antes_do_commit"}"#);
        assert_eq!(r["ok"], false);
        // 010 (T024b, A12): a frase da família da frase segura (o `TEXTO_PELA_METADE`, aqui como literal), sem "Erro
        // interno".
        assert_eq!(
            r["erro"].as_str().unwrap(),
            "Não deu certo agora. Confira se a operação foi gravada antes de repetir e reabra o Rustinho; se o problema \
             voltar, avise o suporte."
        );
        assert!(!r["erro"].as_str().unwrap().contains("Erro interno"));
        // Nada de dado técnico na resposta.
        assert!(!r.to_string().contains("segredo123"));
        assert_eq!(categorias_teste(&s), 0, "a transação foi desfeita");
        assert!(s.banco.conn.is_autocommit());
        // Consulta continua; gravação não.
        assert_eq!(chamar(&mut s, "estado", "")["ok"], true);
        assert_eq!(chamar(&mut s, "produtos_buscar", r#"{"texto":""}"#)["ok"], true);
        let r = chamar(&mut s, "produto_salvar", r#"{"nome":"X"}"#);
        assert_eq!(r["ok"], false);
        // 010 (T024b, A12): o `TEXTO_COMPROMETIDO` novo manda reabrir.
        assert!(r["erro"].as_str().unwrap().contains("Reabra o Rustinho"), "{r}");
        let r = chamar(&mut s, "__teste_panico", r#"{"onde":"nenhum"}"#);
        assert_eq!(r["ok"], false);
        assert_eq!(categorias_teste(&s), 0);
    }

    /// C-15: pânico depois do commit: o que foi gravado fica (uma vez só) e
    /// a repetição é bloqueada (não duplica).
    #[test]
    fn panico_depois_do_commit_nao_repete() {
        let mut s = conectado();
        let r = chamar(&mut s, "__teste_panico", r#"{"onde":"depois_do_commit"}"#);
        assert_eq!(r["ok"], false);
        assert!(r["erro"].as_str().unwrap().contains("Confira se a operação foi gravada"));
        assert_eq!(categorias_teste(&s), 1);
        assert_eq!(chamar(&mut s, "__teste_panico", r#"{"onde":"depois_do_commit"}"#)["ok"], false);
        assert_eq!(categorias_teste(&s), 1, "não gravou de novo");
        // Reabrir (um serviço novo) volta ao normal.
        let mut novo = conectado();
        assert_eq!(chamar(&mut novo, "__teste_panico", r#"{"onde":"nenhum"}"#)["ok"], true);
    }

    /// R-04: nenhum comando "só leitura" grava no banco, com entradas de
    /// todo tipo (vazias, ids de verdade, ids que não existem). Depois de um
    /// pânico, quem grava (como `estoque_dias`) é recusado.
    #[test]
    fn so_leitura_nao_grava() {
        let mut s = conectado();
        let ok = |s: &mut Servico, c: &str, d: Value| -> Value {
            let r = chamar(s, c, &d.to_string());
            assert_eq!(r["ok"], true, "{c}: {r}");
            r["dados"].clone()
        };
        // Uma loja com um pouco de tudo.
        let mut f = ok(&mut s, "produto_novo", json!({}));
        f["nome"] = json!("Pastilha");
        f["custo"] = json!("40");
        f["estoqueInicial"] = json!("5");
        let pid = ok(&mut s, "produto_salvar", f)["id"].as_str().unwrap().to_string();
        let mut p = ok(&mut s, "pessoa_nova", json!({}));
        p["nome"] = json!("Cliente Teste");
        let cid = ok(&mut s, "pessoa_salvar", p)["id"].as_str().unwrap_or_default().to_string();
        ok(&mut s, "caixa_abrir", json!({ "valor": "50" }));
        let itens = json!([{ "produtoId": pid, "quantidade": "1" }]);
        ok(
            &mut s,
            "venda_concluir",
            json!({ "itens": itens, "tabela": 1, "pagamentos": [{ "forma": "dinheiro", "valor": "100" }] }),
        );
        // RVI-01: uma encomenda que chegou (o aviso dela grava).
        let eid = encomenda_que_chegou(&mut s);
        // QT-1b: a entrega das gravações acima (marca de controle do serviço, não dado da loja) acontece no
        // começo da chamada seguinte; a medição abaixo é só dos comandos de leitura.
        ok(&mut s, "estado", json!({}));
        let entradas = [
            json!({}),
            json!({ "id": eid }),
            json!({ "id": pid, "produtoId": pid, "pessoaId": cid, "clienteId": cid, "texto": "", "codigo": "1",
                    "dias": "30", "qual": "compra", "ordem": "valor", "itens": itens, "tabela": 1,
                    "quantidade": "1", "valor": "1", "acao": "backup", "placa": "ABC1D23" }),
            json!({ "id": cid, "texto": "Pas", "dias": "90", "qual": "parado", "pagina": 1 }),
            json!({ "id": "nao-existe", "dias": "x", "qual": "?", "itens": "não é lista" }),
        ];
        for c in comandos().into_iter().filter(|c| so_leitura(c)) {
            for d in &entradas {
                let antes = s.banco.conn.total_changes();
                let r = s.chamar(c, &d.to_string());
                let depois = s.banco.conn.total_changes();
                assert_eq!(antes, depois, "\"{c}\" é só leitura mas gravou no banco (entrada {d})");
                // RVI-01: nos testes a leitura roda travada; uma tentativa de
                // gravar volta como erro (e não muda o banco), então o erro
                // também acusa.
                assert!(!r.contains("tentou gravar"), "\"{c}\" é só leitura mas tentou gravar (entrada {d}): {r}");
            }
        }
        // Depois de um pânico: estoque_dias e as outras gravações recusadas,
        // e o banco fica igual.
        assert_eq!(chamar(&mut s, "__teste_panico", r#"{"onde":"antes_do_commit"}"#)["ok"], false);
        assert!(s.comprometido);
        let antes = s.banco.conn.total_changes();
        for c in comandos().into_iter().filter(|c| classe(c) == Some(Classe::Caixa) && *c != "gerente_encerrar") {
            let r = chamar(&mut s, c, r#"{"qual":"compra","dias":"45"}"#);
            assert_eq!(r["ok"], false, "{c} gravou depois do pânico");
        }
        assert_eq!(antes, s.banco.conn.total_changes());
    }

    /// Encomenda de um cliente sem cadastro, já na situação "chegou".
    fn encomenda_que_chegou(s: &mut Servico) -> String {
        let r = chamar(
            s,
            "encomenda_criar",
            r#"{"clienteNome":"Maria Souza","telefone":"(15) 99808-0000","descricao":"Pastilha dianteira","quantidade":"1"}"#,
        );
        assert_eq!(r["ok"], true, "{r}");
        let id = r["dados"].as_str().unwrap().to_string();
        let r = chamar(s, "encomenda_chegou", &json!({ "id": id }).to_string());
        assert_eq!(r["ok"], true, "{r}");
        id
    }

    fn aviso_da_encomenda(s: &Servico, id: &str) -> (Option<String>, String) {
        s.banco
            .conn
            .query_row("SELECT avisado_em, atualizado_em FROM encomenda WHERE id = ?1", [id], |l| {
                Ok((l.get(0)?, l.get(1)?))
            })
            .unwrap()
    }

    /// RVI-01: o aviso pelo WhatsApp de uma encomenda que chegou marca o
    /// cliente como avisado (grava). Depois de um pânico (serviço
    /// comprometido, só consultas), ele é recusado e nada muda no banco; as
    /// consultas de verdade continuam.
    #[test]
    fn rvi01_whatsapp_depois_do_panico_nao_grava() {
        let mut s = conectado();
        let id = encomenda_que_chegou(&mut s);
        let antes = aviso_da_encomenda(&s, &id);
        assert_eq!(antes.0, None, "ainda não foi avisado");
        assert_eq!(chamar(&mut s, "__teste_panico", r#"{"onde":"antes_do_commit"}"#)["ok"], false);
        assert!(s.comprometido);
        let mudancas = s.banco.conn.total_changes();
        let r = chamar(&mut s, "encomenda_whatsapp", &json!({ "id": id }).to_string());
        assert_eq!(r["ok"], false, "gravou depois do pânico: {r}");
        // 010 (T024b, A12): o `TEXTO_COMPROMETIDO` novo manda reabrir.
        assert!(r["erro"].as_str().unwrap().contains("Reabra o Rustinho"), "{r}");
        assert_eq!(aviso_da_encomenda(&s, &id), antes, "avisado_em/atualizado_em mudaram");
        assert_eq!(s.banco.conn.total_changes(), mudancas);
        // Consultas que só leem continuam (a política do C-15).
        for (c, d) in [
            ("estado", json!({})),
            ("encomendas_painel", json!({})),
            ("encomenda_para_venda", json!({ "id": id })),
            ("produtos_buscar", json!({ "texto": "" })),
        ] {
            let r = chamar(&mut s, c, &d.to_string());
            assert_eq!(r["ok"], true, "{c}: {r}");
        }
        assert_eq!(s.banco.conn.total_changes(), mudancas);
    }

    /// RVI-01: sem pânico, o aviso continua funcionando e marca o cliente
    /// como avisado (a regra da tela de encomendas não mudou).
    #[test]
    fn rvi01_whatsapp_marca_avisado_sem_panico() {
        let mut s = conectado();
        let id = encomenda_que_chegou(&mut s);
        let r = chamar(&mut s, "encomenda_whatsapp", &json!({ "id": id }).to_string());
        assert_eq!(r["ok"], true, "{r}");
        assert!(r["dados"]["url"].as_str().unwrap().starts_with("https://wa.me/5515998080000?text="), "{r}");
        assert!(aviso_da_encomenda(&s, &id).0.is_some(), "marcou como avisado");
    }

    /// RVI-01: as listas de comandos não se contradizem. Quem grava (está na
    /// lista do modo seguro, `NAO_REPETIR` + `GRAVAM_TAMBEM`) não pode ter
    /// classe que só lê, que é o que continua depois de um pânico.
    /// (Ler e gravar sem ser do gerente —
    /// `Classe::Leitura` e `Classe::Caixa` — são classes diferentes: um
    /// comando não tem as duas.)
    #[test]
    fn rvi01_quem_grava_nao_e_so_leitura() {
        let mut contradicoes = Vec::new();
        for c in comandos().into_iter().filter(|c| so_leitura(c)) {
            if NAO_REPETIR.contains(&c) || GRAVAM_TAMBEM.contains(&c) {
                contradicoes.push(c);
            }
            if bloqueado_no_modo_seguro(c) {
                contradicoes.push(c);
            }
        }
        contradicoes.sort();
        contradicoes.dedup();
        assert!(contradicoes.is_empty(), "comandos que gravam e estão em SO_LEITURA: {contradicoes:?}");
    }

    /// A3: todo comando que grava é recusado no modo seguro, com o motivo, ou está aqui com a razão de passar. (O
    /// `precos_aplicar` ficou fora das duas listas: no modo seguro, o banco só de leitura é que recusava, sem dizer o
    /// motivo.) Comando novo que grava entra em `NAO_REPETIR` ou em `GRAVAM_TAMBEM`.
    #[test]
    fn a3_todo_comando_que_grava_e_recusado_no_modo_seguro() {
        const PASSAM: &[(&str, &str)] = &[
            ("entrar", "entrar para consultar"),
            ("sair", "sair"),
            ("gerente_liberar", "a senha do gerente para ver uma tela dele"),
            ("gerente_encerrar", "guardar a senha do gerente"),
            ("aviso_dispensar", "no modo seguro não grava e diz que não dispensou"),
            ("lembranca_guardar", "guarda num arquivo ao lado do banco, nunca no banco"),
            ("backup_agora", "a cópia para o suporte"),
            ("backup_conferir", "conta as tentativas só em memória no modo seguro"),
            ("backup_restaurar", "restaurar é a saída do modo seguro"),
            ("backup_automatico", "o backup decide o que fazer com o banco com defeito"),
            ("backup_cofre", "o backup decide o que fazer com o banco com defeito"),
            ("backup_ao_fechar", "o backup decide o que fazer com o banco com defeito"),
            ("inicio_restaurar", "restaurar a loja num computador ainda sem loja"),
        ];
        let grava = |c: &str| classe(c).is_some_and(|classe| !classe.leitura());
        let mut soltos: Vec<&str> = comandos()
            .into_iter()
            .filter(|c| grava(c) && !bloqueado_no_modo_seguro(c) && !PASSAM.iter().any(|(p, _)| p == c))
            .collect();
        soltos.sort_unstable();
        assert!(soltos.is_empty(), "gravam e não são recusados no modo seguro: {soltos:?}");
        for (c, porque) in PASSAM {
            assert!(grava(c) && !bloqueado_no_modo_seguro(c), "{c} não precisa mais da exceção ({porque})");
        }
    }

    /// Uma falha de gravação de propósito (gatilho temporário, só nesta
    /// conexão) quando `quando` for verdade para a linha nova da `tabela`.
    fn falhar_ao_gravar(s: &Servico, tabela: &str, quando: &str) {
        s.banco
            .conn
            .execute_batch(&format!(
                "CREATE TEMP TRIGGER falha_de_teste BEFORE INSERT ON main.{tabela} WHEN {quando}
                 BEGIN SELECT RAISE(ABORT, 'falha de teste'); END;"
            ))
            .unwrap();
    }

    /// M-04 (auditoria da 0.9.14, O-8): trocar a senha e o histórico disso
    /// são uma coisa só — se o histórico não grava, a senha não muda.
    #[test]
    fn m04_senha_trocar_e_o_historico_juntos() {
        let mut s = conectado();
        falhar_ao_gravar(&s, "auditoria", "NEW.acao = 'usuario.alterar'");
        let r = chamar(
            &mut s,
            "senha_trocar",
            r#"{"atual":"balcao-azul-2026","nova":"outra-senha-2026","nova2":"outra-senha-2026"}"#,
        );
        assert_eq!(r["ok"], false, "{r}");
        let ana: String = s.banco.conn.query_row("SELECT id FROM usuario", [], |l| l.get(0)).unwrap();
        assert!(entra_com(&s, &ana, "balcao-azul-2026"), "a senha antiga continua");
        assert!(!entra_com(&s, &ana, "outra-senha-2026"), "a nova não entrou");
    }

    /// M-04: o nome do caixa e "imprimir direto" são salvos juntos (tudo ou nada).
    #[test]
    fn m04_computador_salvar_tudo_ou_nada() {
        let mut s = conectado();
        falhar_ao_gravar(&s, "config", "NEW.chave = 'imprimir_direto'");
        let r = chamar(&mut s, "computador_salvar", r#"{"caixa":"Caixa Novo","imprimirDireto":true}"#);
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(config::nome_caixa(&s.banco.conn).unwrap(), "Caixa 1", "o nome do caixa não mudou pela metade");
    }

    /// C8: os dias da reposição e o histórico disso são uma coisa só.
    #[test]
    fn c8_estoque_dias_e_o_historico_juntos() {
        let mut s = conectado();
        let antes = crate::reposicao::dias_compra(&s.banco.conn).unwrap();
        let novo = if antes == 45 { 60 } else { 45 };
        falhar_ao_gravar(&s, "auditoria", "1");
        let r = chamar(&mut s, "estoque_dias", &json!({ "qual": "compra", "dias": novo.to_string() }).to_string());
        assert_eq!(r["ok"], false, "{r}");
        assert_eq!(crate::reposicao::dias_compra(&s.banco.conn).unwrap(), antes, "os dias não mudaram sem o histórico");
    }

    /// C-12: um segundo Rustinho no mesmo banco é recusado; ao fechar o
    /// primeiro, abre.
    #[test]
    fn um_rustinho_por_banco() {
        let pasta = std::env::temp_dir().join(format!("rustinho-trava-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let t1 = travar_para_teste(&caminho);
        let e = travar(&caminho).unwrap_err().to_string();
        assert!(e.contains("já está aberto"), "{e}");
        drop(t1);
        assert!(travar(&caminho).is_ok());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// A trava do sistema (a mesma do Android): pega, recusa um segundo
    /// arquivo aberto no mesmo lugar sem esperar e solta ao fechar. No Android
    /// a da biblioteca do Rust respondia "não suportado" e o app nunca abria.
    #[test]
    fn trava_do_sistema_pega_recusa_e_solta() {
        let pasta = std::env::temp_dir().join(format!("rustinho-flock-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let caminho = pasta.join("rustinho.db.trava");
        let abrir = || std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&caminho).unwrap();
        let primeiro = abrir();
        assert!(tentar_travar(&primeiro).is_ok(), "a trava do sistema funciona aqui");
        let segundo = abrir();
        assert!(
            matches!(tentar_travar(&segundo), Err(std::fs::TryLockError::WouldBlock)),
            "o segundo é recusado na hora (sem esperar)"
        );
        drop(primeiro);
        assert!(tentar_travar(&segundo).is_ok(), "ao fechar o primeiro, a trava solta");
        drop(segundo);
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-07: qualquer falha da trava recusa abrir (não segue sem ela).
    #[test]
    fn trava_que_falha_recusa() {
        assert!(resultado_da_trava(Ok(())).is_ok());
        let e = resultado_da_trava(Err(std::fs::TryLockError::WouldBlock)).unwrap_err().to_string();
        assert!(e.contains("já está aberto"));
        for tipo in [std::io::ErrorKind::Unsupported, std::io::ErrorKind::PermissionDenied, std::io::ErrorKind::Other] {
            let e = resultado_da_trava(Err(std::fs::TryLockError::Error(std::io::Error::from(tipo))))
                .unwrap_err()
                .to_string();
            assert!(e.contains("não aceita trava"), "{e}");
        }
    }

    /// Sunda: a pasta dos dados, o banco e o registro ficam só para o
    /// usuário do computador.
    #[cfg(unix)]
    #[test]
    fn dados_so_do_usuario() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = std::env::temp_dir().join(format!("rustinho-perm-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        let modo = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        {
            let mut s = Servico::abrir(&caminho).unwrap();
            let _ = s.chamar("estado", "");
            crate::registro::anotar("teste de permissão");
            assert_eq!(modo(&pasta), 0o700);
            assert_eq!(modo(&caminho), 0o600);
            assert_eq!(modo(&pasta.join("registro")), 0o700);
        }
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-06/R-07: fechar com uma tarefa da sincronização travada não solta a
    /// trava (outro Rustinho no mesmo banco é recusado, em vez de gravar
    /// junto); fechar normal solta na hora e abre de novo.
    #[test]
    fn fechar_com_tarefa_travada_segura_a_trava() {
        let pasta = std::env::temp_dir().join(format!("rustinho-fechar-{}", crate::tempo::novo_id()));
        let caminho = pasta.join("rustinho.db");
        // Normal: fecha e abre de novo.
        drop(Servico::abrir(&caminho).unwrap());
        let s = Servico::abrir(&caminho).unwrap();
        drop(s);
        assert!(travar(&caminho).is_ok(), "fechou direito, a trava saiu");
        // Com uma tarefa que não termina no prazo.
        let mut s = Servico::abrir(&caminho).unwrap();
        s.prazo_encerrar = Duration::from_millis(200);
        let (solta, espera) = std::sync::mpsc::channel::<()>();
        let presa = std::thread::spawn(move || {
            let _ = espera.recv();
        });
        s._motor.as_mut().unwrap().esperar_tambem(presa);
        let t = Instant::now();
        drop(s);
        assert!(t.elapsed() < Duration::from_secs(5), "não fica preso para sempre: {:?}", t.elapsed());
        let e = travar(&caminho).unwrap_err().to_string();
        assert!(e.contains("já está aberto"), "a trava continua: {e}");
        assert!(Servico::abrir(&caminho).is_err(), "outro Rustinho não abre o mesmo banco");
        solta.send(()).unwrap();
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// R-07: pasta que não dá para usar (no lugar dela há um arquivo): erro
    /// claro, sem pânico; numa pasta boa abre normalmente.
    #[test]
    fn pasta_ruim_da_erro_e_a_boa_abre() {
        let pasta = std::env::temp_dir().join(format!("rustinho-pasta-ruim-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        std::fs::write(pasta.join("sou-um-arquivo"), b"x").unwrap();
        let ruim = pasta.join("sou-um-arquivo").join("rustinho.db");
        let r = std::panic::catch_unwind(|| Servico::abrir(&ruim).err().map(|e| e.to_string()));
        let e = r.expect("sem pânico").expect("dá erro");
        assert!(e.contains("Não deu para usar a pasta dos dados"), "{e}");
        assert!(std::fs::metadata(pasta.join("sou-um-arquivo")).unwrap().is_file(), "nada foi mexido");
        let boa = pasta.join("boa").join("rustinho.db");
        drop(Servico::abrir(&boa).unwrap());
        let _ = std::fs::remove_dir_all(&pasta);
    }

    /// Permissões: confere o resultado e diz quando não deu.
    #[cfg(unix)]
    #[test]
    fn permissoes_conferidas() {
        use std::os::unix::fs::PermissionsExt;
        let pasta = std::env::temp_dir().join(format!("rustinho-perm2-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let arquivo = pasta.join("a.db");
        std::fs::write(&arquivo, b"x").unwrap();
        std::fs::set_permissions(&arquivo, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(crate::arquivos::so_do_usuario(&arquivo, "banco"));
        assert_eq!(std::fs::metadata(&arquivo).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!crate::arquivos::so_do_usuario(&pasta.join("nao-existe"), "backup"));
        assert!(arquivo.exists(), "nada foi apagado");
        let _ = std::fs::remove_dir_all(&pasta);
    }

    fn travar_para_teste(caminho: &Path) -> std::fs::File {
        std::fs::create_dir_all(caminho.parent().unwrap()).unwrap();
        travar(caminho).unwrap()
    }

    fn comandos_literais_da_tela(texto: &str) -> Vec<&str> {
        texto
            .match_indices('(')
            .filter_map(|(i, _)| {
                let antes = texto[..i].trim_end();
                let funcao = antes.rsplit(|c: char| !c.is_alphanumeric() && c != '_').next()?;
                let args = &texto[i + 1..];
                let comando = match funcao {
                    "chamarGerente" | "chamarGerenteDemorado" => args,
                    _ if !antes.strip_suffix(funcao)?.ends_with("Api.") => return None,
                    "chamar" | "chamarDemorado" | "chamarEmSeguida" | "executarDireto" | "gravar"
                    | "gravarDemorado" => args,
                    "chamarAperto" | "consultar" => args.split_once(',')?.1,
                    _ => return None,
                };
                let comando = comando.trim_start();
                let aspas = comando.chars().next().filter(|c| matches!(c, '"' | '\''))?;
                Some(comando.strip_prefix(aspas)?.split_once(aspas)?.0)
            })
            .collect()
    }

    #[test]
    fn a_prova_le_consultas_e_gravacoes_com_comando_literal() {
        let tela = r#"Api.consultar(canal, "produtos_buscar", {}, fim)
            Api.gravar("receber_lancar", dados, chave)
            Api.gravarDemorado("usuario_juntar", pedido, "Juntando…", fim)
            Api.executarDireto('estado', {})
            Api.gravar(comando, dados)"#;
        assert_eq!(comandos_literais_da_tela(tela), ["produtos_buscar", "receber_lancar", "usuario_juntar", "estado"]);
    }

    #[test]
    fn a_prova_le_os_comandos_intermediados_pelo_gerente() {
        let tela = r#"janela.chamarGerente("backup_agora", {}, fim)
            janela.chamarGerenteDemorado("backup_restaurar", pedido, "Restaurando…", fim)
            ServicosDaTela.chamarGerente("backup_salvar", dados, fim)
            chamarGerente("trabalho_gerente_abrir", dados, fim)
            janela.chamarGerente(nome, dados, fim)"#;
        assert_eq!(
            comandos_literais_da_tela(tela),
            ["backup_agora", "backup_restaurar", "backup_salvar", "trabalho_gerente_abrir"]
        );
    }

    #[test]
    fn a_prova_le_os_comandos_dos_quatro_caminhos_da_tela() {
        let tela = r#"Api.chamar("estado", {})
            Api.chamarDemorado("inicio_restaurar", {}, "Restaurando…", depois)
            Api.chamarEmSeguida("permissao", dados)
            Api.chamarAperto(pedido, "gerente_liberar", dados, depois)
            Api.chamarDemorado(comando, {}, "Aguarde", depois)"#;
        assert_eq!(comandos_literais_da_tela(tela), ["estado", "inicio_restaurar", "permissao", "gerente_liberar"]);
    }

    /// C-07: todo comando que a API atende tem uma classe de permissão (a
    /// tabela do serviço e as dos domínios), cada nome numa tabela só; o
    /// serviço atende cada comando da tabela dele; e todo comando que as telas
    /// chamam existe na API.
    #[test]
    fn todo_comando_tem_permissao() {
        let comandos = comandos();
        assert!(comandos.len() > 130, "{}", comandos.len());
        let mut vistos = std::collections::BTreeSet::new();
        for c in &comandos {
            assert!(vistos.insert(*c), "{c} está em duas tabelas");
            assert!(classe_do_comando(c).is_some(), "{c} sem classe");
        }
        // Os braços dos dois `match` do serviço (`executar_livre` e
        // `executar_comando`) são os comandos da tabela dele: sem classe um
        // braço não rodaria; sem braço, o comando seria desconhecido.
        let fonte = include_str!("api.rs");
        let fim = fonte.find("#[cfg(test)]\nmod testes").unwrap();
        let mut bracos = std::collections::BTreeSet::new();
        // Há outros match no serviço, inclusive os destinos de impressão.
        let despachos: Vec<_> = fonte[..fim].split("\n        match comando {\n").skip(1).collect();
        assert_eq!(despachos.len(), 2, "conferir os dois despachos do serviço");
        for despacho in despachos {
            let (corpo, _) = despacho.split_once("\n        }").expect("fim do despacho");
            for linha in corpo.lines() {
                let Some(resto) = linha.strip_prefix("            \"") else { continue };
                let (nome, depois) = resto.split_once('"').unwrap_or_default();
                if depois.trim_start().starts_with("=>") && !nome.starts_with("__") {
                    bracos.insert(nome);
                }
            }
        }
        let da_tabela: std::collections::BTreeSet<&str> = DO_SERVICO.iter().map(|(n, _)| *n).collect();
        let sem_classe: Vec<_> = bracos.difference(&da_tabela).collect();
        let sem_braco: Vec<_> = da_tabela.difference(&bracos).collect();
        assert!(
            sem_classe.is_empty() && sem_braco.is_empty(),
            "braços do serviço sem classe em DO_SERVICO: {sem_classe:?}; comandos de DO_SERVICO sem braço: {sem_braco:?}"
        );
        // As telas só chamam comandos que existem.
        let pasta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../app");
        let mut faltam = Vec::new();
        for sub in ["qml", "qml_android", "base"] {
            let Ok(lista) = std::fs::read_dir(pasta.join(sub)) else { continue };
            for arq in lista.flatten() {
                let texto = std::fs::read_to_string(arq.path()).unwrap_or_default();
                for nome in comandos_literais_da_tela(&texto) {
                    if !comandos.contains(&nome) {
                        faltam.push(format!("{}: {nome}", arq.file_name().to_string_lossy()));
                    }
                }
            }
        }
        assert!(faltam.is_empty(), "as telas chamam comandos que não existem: {faltam:?}");
    }

    // ------------------------------------------------------------------
    // R-05 (revisado): o bloqueio só vale para o dinheiro de um registro
    // comprovadamente inconsistente.
    // ------------------------------------------------------------------
    use rusqlite::{params, Connection};

    fn plantar(conn: &Connection, tabela: &str, id: &str, estado: &str) {
        conn.execute("DELETE FROM sync_referencia", []).unwrap();
        conn.execute(
            "INSERT INTO sync_referencia (tabela, chave, pai, falta, estado, desde, motivo)
             VALUES (?1, json_array(?2), 'pessoa', '[\"sumiu\"]', ?3, '2026-01-01T00:00:00Z', 'log')",
            params![tabela, id, estado],
        )
        .unwrap();
    }

    type Operacao = Box<dyn Fn(&Connection) -> Resultado<()>>;

    /// R5-T6 · R5-7, R5-8: cada operação de dinheiro das famílias do documento recusa
    /// o registro inconsistente e deixa passar o esperando, o apagado, o aceito e
    /// qualquer outro registro.
    #[test]
    fn r5_t6_operacoes_de_dinheiro_recusam_so_o_inconsistente() {
        use crate::{cheques, compras, devolucoes, financeiro, pagar, receber};
        let b = Banco::em_memoria().unwrap();
        let c = &b.conn;
        let operacoes: Vec<(&str, &str, &str, Operacao)> = vec![
            (
                "conta_receber",
                "id1",
                "receber::cancelar_conta",
                Box::new(|c| receber::cancelar_conta(c, "d", "u", "id1", "motivo")),
            ),
            ("recebimento", "id1", "receber::estornar", Box::new(|c| receber::estornar(c, "d", "u", "id1", "motivo"))),
            ("cheque", "id1", "cheques::depositar", Box::new(|c| cheques::depositar(c, "d", "u", "id1", "conta"))),
            ("cheque", "id1", "cheques::repassar", Box::new(|c| cheques::repassar(c, "d", "u", "id1", "fornecedor"))),
            (
                "cheque",
                "id1",
                "cheques::devolver",
                Box::new(|c| cheques::devolver(c, "d", "u", "id1", "motivo", false)),
            ),
            ("cheque", "id1", "cheques::desfazer", Box::new(|c| cheques::desfazer(c, "d", "u", "id1"))),
            ("conta_pagar", "id1", "pagar::cancelar", Box::new(|c| pagar::cancelar(c, "d", "u", "id1", "motivo"))),
            (
                "conta_pagar",
                "id1",
                "pagar::alterar",
                Box::new(|c| {
                    pagar::alterar(c, "d", "u", &pagar::AlteracaoEntrada { id: "id1".into(), ..Default::default() })
                }),
            ),
            (
                "conta_pagar",
                "id1",
                "pagar::pagar",
                Box::new(|c| {
                    pagar::pagar(c, "d", "u", &pagar::PagamentoEntrada { conta_id: "id1".into(), ..Default::default() })
                        .map(|_| ())
                }),
            ),
            ("pagamento", "id1", "pagar::estornar", Box::new(|c| pagar::estornar(c, "d", "u", "id1", "motivo"))),
            ("compra", "id1", "compras::lancar", Box::new(|c| compras::lancar(c, "d", "u", "id1").map(|_| ()))),
            ("compra", "id1", "compras::estornar", Box::new(|c| compras::estornar(c, "d", "u", "id1", "motivo"))),
            (
                "compra",
                "id1",
                "compras::atualizar",
                Box::new(|c| compras::atualizar(c, &compras::CompraEntrada { id: "id1".into(), ..Default::default() })),
            ),
            (
                "devolucao",
                "id1",
                "devolucoes::desfazer",
                Box::new(|c| devolucoes::desfazer(c, "d", "u", "id1", "motivo")),
            ),
            (
                "movimento_conta",
                "id1",
                "financeiro::estornar_movimento",
                Box::new(|c| financeiro::estornar_movimento(c, "d", "u", "id1", "motivo")),
            ),
        ];
        for (tabela, id, nome, op) in &operacoes {
            plantar(c, tabela, id, "inconsistente");
            let e = op(c).expect_err(nome).to_string();
            assert!(e.contains("inconsistente"), "{nome}: devia recusar por inconsistência: {e}");
            for livre in ["esperando", "apagado", "aceito"] {
                plantar(c, tabela, id, livre);
                let r = op(c);
                assert!(
                    !r.err().is_some_and(|e| e.to_string().contains("inconsistente")),
                    "{nome} ({livre}) não podia recusar"
                );
            }
            // Inconsistente em OUTRO registro da mesma tabela: esta operação passa.
            plantar(c, tabela, "outro-id", "inconsistente");
            assert!(
                !op(c).err().is_some_and(|e| e.to_string().contains("inconsistente")),
                "{nome}: outro registro não podia bloquear"
            );
        }
        // Os filhos (itens) também seguram a operação do pai.
        c.execute("DELETE FROM sync_referencia", []).unwrap();
    }

    /// R5-T7 · R5-8: pelo fluxo real da tela, uma parcela inconsistente não segura as outras,
    /// nem a venda, nem o fechamento do caixa; ver e imprimir continuam.
    #[test]
    fn r5_t7_o_resto_da_loja_continua() {
        let mut s = conectado();
        let cliente = {
            let mut f = chamar(&mut s, "pessoa_nova", r#"{"papel":"cliente"}"#)["dados"].clone();
            f["nome"] = json!("Oficina do Zé");
            chamar(&mut s, "pessoa_salvar", &f.to_string())["dados"]["id"].as_str().unwrap().to_string()
        };
        let r = chamar(
            &mut s,
            "receber_lancar",
            &json!({ "clienteId": cliente, "descricao": "caderno", "valor": "200", "parcelas": 2, "primeiroVencimento": "" }).to_string(),
        );
        assert_eq!(r["ok"], true, "{r}");
        let conta = chamar(&mut s, "receber_cliente", &json!({ "id": cliente, "todas": false }).to_string());
        let ids: Vec<String> = conta["dados"]["parcelas"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids.len(), 2);
        assert_eq!(chamar(&mut s, "caixa_abrir", r#"{"valor":"50"}"#)["ok"], true);
        plantar(&s.banco.conn, "conta_receber", &ids[0], "inconsistente");
        let baixar = |s: &mut Servico, id: &str| {
            chamar(
                s,
                "receber_baixar",
                &json!({ "clienteId": cliente, "contas": [id], "valor": "100", "forma": "dinheiro" }).to_string(),
            )
        };
        let r = baixar(&mut s, &ids[0]);
        assert_eq!(r["ok"], false, "{r}");
        assert!(r["erro"].as_str().unwrap().contains("inconsistente"), "{r}");
        // A outra parcela do mesmo cliente é recebida normalmente.
        let r = baixar(&mut s, &ids[1]);
        assert_eq!(r["ok"], true, "{r}");
        // Ver continua; fechar o caixa não é bloqueado por isso.
        assert_eq!(chamar(&mut s, "receber_cliente", &json!({ "id": cliente, "todas": true }).to_string())["ok"], true);
        // O campo do valor contado é "valor" (o da tela, `TelaCaixa.qml`): com
        // outro nome, o fechamento era recusado por falta do valor e o teste
        // não provava nada sobre o bloqueio (achado da revisão da fase 6).
        let r = chamar(&mut s, "caixa_fechar", r#"{"valor":"150","motivo":""}"#);
        assert_eq!(r["ok"], true, "o fechamento do caixa não pode ser bloqueado pela parcela inconsistente: {r}");
        assert_eq!(r["dados"]["diferenca"], "0,00", "{r}");
    }

    /// R5-9 pela API: aceitar é comando de gerente, exige motivo e grava a auditoria.
    #[test]
    fn r5_api_aceitar_exige_gerente_motivo_e_audita() {
        let mut s = conectado();
        assert_eq!(acao_do_comando("referencia_aceitar"), Some("gerente"));
        plantar(&s.banco.conn, "conta_receber", "c1", "inconsistente");
        let dados = |m: &str| json!({ "tabela": "conta_receber", "chave": "[\"c1\"]", "motivo": m }).to_string();
        let r = chamar(&mut s, "referencia_aceitar", &dados(""));
        assert_eq!(r["ok"], false, "{r}");
        let r = chamar(&mut s, "referencia_aceitar", &dados("Caixa de origem foi perdido"));
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"][0]["estado"], "aceito");
        let n: i64 = s
            .banco
            .conn
            .query_row("SELECT COUNT(*) FROM auditoria WHERE acao = 'referencia.aceitar' AND detalhes LIKE '%Caixa de origem%'", [], |l| l.get(0))
            .unwrap();
        assert_eq!(n, 1);
        crate::sync::exigir_editavel(&s.banco.conn, "conta_receber", "c1").unwrap();
    }

    /// R5-T9 · R5-10 (gerado da marca `dinheiro`, dev.3.3 passo 3.5; E04):
    /// cada comando de `despacho::COMANDOS_DE_DINHEIRO` existe, o atendente
    /// dele chama a função de domínio marcada, e a função chama o bloqueio de registro
    /// inconsistente, menos as de `SEM_O_BLOQUEIO`, cada uma com o porquê e o teste que
    /// o prova (quando uma passar a chamar, tem de sair da lista). As 16 operações que
    /// a varredura conferia à mão até a 3.5 continuam marcadas: tirar a marca
    /// de uma delas faz o teste falhar.
    #[test]
    fn r5_t9_varredura_toda_operacao_de_dinheiro_chama_o_bloqueio() {
        use crate::despacho::COMANDOS_DE_DINHEIRO;
        // R14 (0915-L, 25/11/2026): `vendas::cancelar` e `devolucoes::devolver` conferem os filhos da cascata
        // (`exigir_filhos_prontos`); a `comissoes::fechar`, que as vendas chegaram inteiras.
        // As que não chamam o bloqueio, de propósito: a função, o porquê e o teste que o prova.
        const SEM_O_BLOQUEIO: &[(&str, &str, &str)] = &[
            (
                "caixa::movimentar_com_conta",
                "grava só o valor digitado, no caixa deste computador: nada do que veio da troca entra na conta",
                "a_sangria_e_o_suprimento_gravam_so_o_valor_digitado",
            ),
            (
                "caixa::fechar",
                "o caixa tem de fechar todo dia; a venda que está pela metade não conta, e depois aparece como a que \
                 chegou depois",
                "a_venda_pela_metade_nao_entra_no_fechamento",
            ),
        ];
        const CONFERIDAS_ATE_A_3_5: &[&str] = &[
            // N7 também exige vendas inteiras antes de reabrir a comissão.
            "comissoes::reabrir",
            "receber::receber",
            "receber::estornar",
            "crediario::cancelar_conta",
            "cheques::depositar",
            "cheques::repassar",
            "cheques::devolver",
            "cheques::desfazer",
            "pagar::pagar",
            "pagar::estornar",
            "pagar::alterar",
            "pagar::cancelar",
            "compras::lancar_com_parcelas",
            "compras::atualizar",
            "compras::estornar",
            "devolucoes::desfazer",
            "financeiro::estornar_movimento",
        ];
        let fonte = |modulo: &str| -> &'static str {
            match modulo {
                "receber" => include_str!("../operacao/receber.rs"),
                "crediario" => include_str!("../operacao/crediario.rs"),
                "cheques" => include_str!("../operacao/cheques.rs"),
                "pagar" => include_str!("../operacao/pagar.rs"),
                "compras" => include_str!("../compras/mod.rs"),
                "devolucoes" => include_str!("../operacao/devolucoes.rs"),
                "financeiro" => include_str!("../operacao/financeiro.rs"),
                "vendas" => include_str!("../operacao/vendas.rs"),
                "caixa" => include_str!("../operacao/caixa.rs"),
                "comissoes" => include_str!("../operacao/comissoes.rs"),
                _ => panic!("módulo marcado sem fonte no teste R-05: {modulo} (acrescente aqui)"),
            }
        };
        // O corpo de uma função: da assinatura até a próxima função (ou o fim do bloco de testes).
        let corpo = |codigo: &str, assinatura: &str| -> String {
            let ini = codigo.find(assinatura).unwrap_or_else(|| panic!("não achei {assinatura}"));
            let resto = &codigo[ini + assinatura.len()..];
            let mut fim = resto.len();
            let mut pos = 0;
            for linha in resto.split_inclusive('\n') {
                let l = linha.trim_start();
                if pos > 0 && (l.starts_with("fn ") || l.starts_with("pub fn ") || l.starts_with("#[cfg(test)]")) {
                    fim = pos;
                    break;
                }
                pos += linha.len();
            }
            resto[..fim].to_string()
        };
        let provas = include_str!("../../tests/caixa_da_loja.rs");
        for (comando, funcao) in COMANDOS_DE_DINHEIRO {
            assert!(
                super::do_dominio(comando).is_some(),
                "{comando} tem a marca dinheiro e não é comando de nenhum domínio"
            );
            let (modulo, nome) = funcao.split_once("::").unwrap();
            let codigo = fonte(modulo);
            let atendente = fonte(if modulo == "crediario" { "receber" } else { modulo });
            assert!(
                corpo(atendente, &format!("fn {comando}(")).contains(&format!("{funcao}(")),
                "o atendente de {comando} não chama {funcao}"
            );
            // O lançamento com parcelas é interno ao módulo de compras.
            // Conferir diretamente quem escreve e aplica a trava.
            let c = corpo(codigo, &format!("fn {nome}("));
            let chama = c.contains("exigir_editavel")
                || c.contains("exigir_filhos_editaveis")
                || c.contains("exigir_filhos_prontos")
                || c.contains("exigir_vendas_inteiras");
            if let Some((_, porque, teste)) = SEM_O_BLOQUEIO.iter().find(|(f, _, _)| f == funcao) {
                assert!(!chama, "{funcao} já chama o bloqueio: tire-a de SEM_O_BLOQUEIO ({porque})");
                assert!(
                    provas.contains(&format!("fn {teste}()")),
                    "{funcao}: falta o teste {teste}, que prova o porquê"
                );
            } else {
                assert!(
                    chama,
                    "{comando} ({funcao}) mexe em dinheiro e não chama o bloqueio de registro inconsistente (R-05)"
                );
            }
        }
        for f in CONFERIDAS_ATE_A_3_5.iter().chain(SEM_O_BLOQUEIO.iter().map(|(f, _, _)| f)) {
            assert!(
                COMANDOS_DE_DINHEIRO.iter().any(|(_, x)| x == f),
                "{f} perdeu a marca dinheiro em despacho::COMANDOS_DE_DINHEIRO"
            );
        }
        // Controle: uma função de leitura não precisa (e a varredura sabe diferenciar).
        assert!(!corpo(fonte("crediario"), "pub fn previa(").contains("exigir_editavel"));
    }

    // ------------------------------------------------------------------
    // F-17: política das senhas na borda (tela) e aviso para senhas antigas.
    // ------------------------------------------------------------------

    fn f17_novo_servico() -> Servico {
        Servico::em_memoria().unwrap()
    }

    fn f17_inicio(s: &mut Servico, senha: &str) -> Value {
        chamar(
            s,
            "configurar_inicio",
            &json!({ "loja": "Fanti Auto Peças", "caixa": "Caixa 1", "nome": "Ana", "senha": senha, "senha2": senha })
                .to_string(),
        )
    }

    /// Senha antiga curta (3 caracteres; o "#" não aparece em hash Argon2).
    const F17_ANTIGA: &str = "a#1";

    /// Usuário "de antes da política": criado pelo núcleo com senha curta.
    fn f17_legado(s: &Servico, nome: &str, gerente: bool) -> String {
        let u = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, nome, "1234", true).unwrap();
        // Hash gravado direto, como num banco de antes do piso de 4 caracteres.
        let hash = usuarios::argon2_hash_para_teste(F17_ANTIGA);
        s.banco.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", params![u.id, hash]).unwrap();
        if gerente {
            usuarios::definir_gerente(&s.banco.conn, &u.id, true).unwrap();
        }
        u.id
    }

    fn f17_entrar(s: &mut Servico, id: &str, senha: &str) -> Value {
        chamar(s, "entrar", &json!({ "id": id, "senha": senha }).to_string())
    }

    fn f17_auditorias(s: &Servico, usuario: &str) -> i64 {
        s.banco
            .conn
            .query_row(
                "SELECT COUNT(*) FROM auditoria WHERE acao = 'usuario.senha_fora_da_politica' AND usuario_id = ?1",
                [usuario],
                |l| l.get(0),
            )
            .unwrap()
    }

    /// F17-A1 / M-28 (010, T013): a primeira configuração aplica a regra do gerente (4 caracteres, com a recomendação de
    /// uma senha maior), sem criar nada quando recusa.
    #[test]
    fn f17_a1_primeira_configuracao() {
        let mut s = f17_novo_servico();
        for senha in ["", "1", "123"] {
            let r = f17_inicio(&mut s, senha);
            assert_eq!(r["ok"], false, "{senha}: {r}");
            assert_eq!(r["campo"], "senha", "{senha}: {r}");
            let erro = r["erro"].as_str().unwrap();
            assert!(erro.contains("pelo menos 4") && erro.contains("Recomendamos uma senha maior"), "{senha}: {r}");
            assert_eq!(usuarios::quantidade(&s.banco.conn).unwrap(), 0, "recusada: nada foi criado");
            assert!(config::ler(&s.banco.conn, "loja_nome").unwrap().is_none(), "nem a loja");
        }
        let r = f17_inicio(&mut s, "1234");
        assert_eq!(r["ok"], true, "4 caracteres bastam para o gerente (M-28): {r}");
    }

    /// F17-A2 / M-28: usuários — mínimo de 4 caracteres para operador e para gerente, Unicode e espaços valem.
    #[test]
    fn f17_a2_usuario_salvar() {
        let mut s = conectado();
        let novo = |s: &mut Servico, nome: &str, senha: &str, gerente: Option<bool>| {
            chamar(
                s,
                "usuario_salvar",
                // 010 (T005 P5): criar um gerente pede a senha de quem cria (para operador, ela é ignorada).
                &json!({ "nome": nome, "senha": senha, "senha2": senha, "ativo": true, "gerente": gerente,
                         "senha_gerente": "balcao-azul-2026" })
                .to_string(),
            )
        };
        for (senha, ok) in [("cur", false), ("café", true)] {
            let r = novo(&mut s, "Bia", senha, None);
            assert_eq!(r["ok"], ok, "{senha}: {r}");
            if !ok {
                assert_eq!(r["campo"], "senha");
                // Parecer 40, B-2: a recusa do operador não traz o texto do gerente.
                let erro = r["erro"].as_str().unwrap();
                assert!(!erro.contains("gerente") && !erro.contains("Recomendamos"), "{r}");
            }
        }
        // Já criada com a boa; as seguintes testam o gerente (M-28: mínimo 4, com a recomendação de uma senha maior).
        for curta_ger in ["a", "ab", "abc"] {
            let r = novo(&mut s, "Cida", curta_ger, Some(true));
            assert_eq!(r["ok"], false, "gerente precisa de 4 ({curta_ger}): {r}");
            assert!(r["erro"].as_str().unwrap().contains("cópias de segurança"), "{r}");
            assert!(r["erro"].as_str().unwrap().contains('4'), "{r}");
        }
        let r = novo(&mut s, "Cida", "mesa", Some(true));
        assert_eq!(r["ok"], true, "4 caracteres bastam para o gerente (M-28): {r}");
        assert_eq!(r["dados"]["gerente"], true);
        // Promover junto com uma senha curta demais (< 4) não vale; promover sem trocar a senha não é bloqueado.
        let bia = usuarios::listar(&s.banco.conn, false).unwrap().into_iter().find(|u| u.nome == "Bia").unwrap();
        let r = chamar(
            &mut s,
            "usuario_salvar",
            &json!({ "id": bia.id, "nome": "Bia", "ativo": true, "senha": "abc", "senha2": "abc", "gerente": true,
                     "senha_gerente": "balcao-azul-2026" })
            .to_string(),
        );
        assert_eq!(r["ok"], false, "{r}");
        // Parecer 40, B-2: recusada pela regra do gerente (e não por outro motivo).
        assert_eq!(r["campo"], "senha", "{r}");
        assert!(r["erro"].as_str().unwrap().contains("Recomendamos uma senha maior"), "{r}");
        // 010 (T005 P5, G8): numa loja da Beta, promover sem a senha da pessoa é recusado: é a senha dela que tranca
        // a conta de gerente nova (antes, a promoção sem trocar a senha passava).
        let r = chamar(
            &mut s,
            "usuario_salvar",
            &json!({ "id": bia.id, "nome": "Bia", "ativo": true, "senha": "", "senha2": "", "gerente": true,
                     "senha_gerente": "balcao-azul-2026" })
            .to_string(),
        );
        assert_eq!((r["ok"].clone(), r["campo"].clone()), (json!(false), json!("senha")), "{r}");
        // Operador comum: 4 basta na troca.
        let r = chamar(
            &mut s,
            "usuario_salvar",
            &json!({ "id": bia.id, "nome": "Bia", "ativo": true, "senha": "mesa", "senha2": "mesa", "gerente": false })
                .to_string(),
        );
        assert_eq!(r["ok"], true, "{r}");
    }

    /// F17-A3 / M-28: troca da própria senha: a regra é a do papel (4 para gerente, com a recomendação de uma senha
    /// maior; 4 para operador); se recusar, a senha antiga continua valendo.
    #[test]
    fn comcfg_consulta_automatica_nao_renova_senha_da_equipe() {
        let mut s = conectado();
        for acao in [
            "comissao_outros",
            "financeiro_comissoes",
            "caixa_comissoes",
            "historico_comissoes",
            "resultados_comissoes",
        ] {
            let r = chamar(&mut s, "gerente_liberar", &json!({"acao":acao,"senha":"balcao-azul-2026"}).to_string());
            assert_eq!(r["ok"], true, "{acao}: {r}");
            let sessao = s.sessao().unwrap().clone();
            let ate = Instant::now() + Duration::from_secs(3);
            let Some(Liberacao::Consulta { ate: limite, .. }) = s.liberacoes.last_mut() else { panic!("sem consulta") };
            *limite = ate;
            assert!(s.pode_ler(acao, &sessao).unwrap());
            assert_eq!(s.liberacoes.last().unwrap().ate(), ate, "{acao}");
        }
    }

    #[test]
    fn ser05_reentrada_ou_fim_da_autorizacao_impede_entregar_o_impresso() {
        use super::testes_saida::{entrar, loja, ok, operador, ANA, CAIXA};
        let (mut s, ana) = loja();
        let id = operador(&mut s, "Caixa da prova");
        let anterior = s.sessao_da_impressao("lista_compra").unwrap();
        assert!(s.impressao_vigente(&anterior));
        ok(&mut s, "sair", json!({}));
        assert!(!s.impressao_vigente(&anterior));
        entrar(&mut s, &ana, ANA);
        assert!(!s.impressao_vigente(&anterior));
        let atual = s.sessao_da_impressao("lista_compra").unwrap();
        entrar(&mut s, &id, CAIXA);
        assert!(!s.impressao_vigente(&atual));
        for (tipo, acao) in [("caixa", "caixa_comissoes"), ("dre", "resultados")] {
            let (tela, grupo) = if tipo == "caixa" { ("caixa", "comissao") } else { ("painel/dre", "resultados") };
            ok(&mut s, "olho_privacidade", json!({"operacao":"abrir", "geracao":1}));
            ok(&mut s, "gerente_liberar", json!({"acao":acao, "senha":ANA, "olho":1}));
            ok(&mut s, "olho_privacidade", json!({"operacao":"mostrar","geracao":1,"tela":tela,"grupos":[grupo]}));
            let pedido = s.sessao_da_impressao(tipo).unwrap();
            assert!(pedido.acesso);
            let fim = s.liberacoes.last().unwrap().ate();
            assert!(s.impressao_vigente(&pedido));
            assert_eq!(s.liberacoes.last().unwrap().ate(), fim);
            s.liberacoes.clear();
            assert!(!s.impressao_vigente(&pedido), "{tipo}");
        }
    }

    #[test]
    fn pec05_administra_caixa_somente_com_gerente_vigente() {
        let mut s = conectado();
        let antes = s.sessao.clone().unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&antes.usuario_id]).unwrap();
        for cmd in ["codigos_registrar_caixa_novo", "codigos_confirmar_computador"] {
            let r = s.executar_comando(cmd, json!({"nome":"Outro"}), &antes);
            assert!(matches!(r,Err(Erro::Validacao{campo:Some(c),..}) if c=="gerente"), "{cmd}");
        }
    }

    #[test]
    fn pec05_compensar_revalida_gerente_depois_da_reserva() {
        let mut s = conectado();
        let antes = s.sessao.clone().unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&antes.usuario_id]).unwrap();
        let r = s.executar_comando("conflito_compensar", json!({"id":1,"operacao":"teste"}), &antes);
        assert!(matches!(r,Err(Erro::Validacao { campo: Some(c),..}) if c=="gerente"));
    }

    #[test]
    fn din09_revalidar_antes_de_repassar_pagar_e_estornar() {
        let mut s = conectado();
        let antes = s.sessao.clone().unwrap();
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&antes.usuario_id]).unwrap();
        let mut sem_conferencia = Vec::new();
        for cmd in ["cheque_repassar", "pagar_pagar", "pagamento_estornar", "cheque_desfazer"] {
            let r =
                s.executar_comando(cmd, json!({"id":"teste","contaId":"teste","motivo":"teste","forma":"pix"}), &antes);
            if !matches!(&r, Err(Erro::Validacao { campo:Some(c), ..}) if c=="gerente") {
                sem_conferencia.push((cmd, format!("{r:?}")));
            }
        }
        assert!(sem_conferencia.is_empty(), "{sem_conferencia:?}");
    }

    #[test]
    fn din06_compra_recusa_preco_com_gerente_que_perdeu_cargo() {
        let mut s = conectado();
        let gerente = s.sessao.clone().unwrap();
        let operador = Sessao { usuario_id: "caixa".into(), nome: "Caixa".into(), gerente: false, conta: None };
        s.chamada = Some(("compra_lancar".into(), [1; 32], String::new()));
        s.liberacoes.push(Liberacao::Uma {
            autor: AutorDaLiberacao { id: gerente.usuario_id.clone(), conta: gerente.conta, prova: None },
            usuario_id: operador.usuario_id.clone(),
            comando: "compra_lancar".into(),
            resumo: [1; 32],
            ate: Instant::now() + LIBERACAO,
        });
        let verificar = |s: &mut Servico, sessao: &Sessao| {
            let (mut p, conn) = s.permissoes(sessao);
            let tx = conn.unchecked_transaction().unwrap();
            p.exigir(&tx, "precos").is_ok()
        };
        assert!(verificar(&mut s, &gerente) && verificar(&mut s, &operador));
        s.banco.conn.execute("UPDATE usuario SET gerente=0 WHERE id=?1", [&gerente.usuario_id]).unwrap();
        assert_eq!((verificar(&mut s, &gerente), verificar(&mut s, &operador)), (false, false));
    }

    #[test]
    fn comcfg_reativacao_antes_de_gravar_pede_gerente() {
        let mut s = conectado();
        let ok = |s: &mut Servico, c: &str, d: Value| {
            let r = chamar(s, c, &d.to_string());
            assert_eq!(r["ok"], true, "{c}: {r}");
        };
        ok(&mut s, "gerente_salvar", json!({"acoes":{"usuarios":false},"senha":"balcao-azul-2026"}));
        let bia = usuarios::criar(&s.banco.conn, "x", "Bia", "senha-bia", true).unwrap();
        let caio = usuarios::criar(&s.banco.conn, "x", "Caio", "senha-caio", false).unwrap();
        ok(&mut s, "entrar", json!({"id":bia.id,"senha":"senha-bia"}));
        ANTES_DE_GRAVAR_USUARIO.with(|f| {
            f.set(Some(|conn| {
                conn.execute("UPDATE usuario SET ativo=1 WHERE nome='Caio'", []).unwrap();
            }))
        });
        let d = json!({"id":caio.id,"nome":"Caio","ativo":false});
        let r = chamar(&mut s, "usuario_salvar", &d.to_string());
        assert_eq!(r["campo"], "gerente", "{r}");
        assert!(usuarios::buscar(&s.banco.conn, &caio.id).unwrap().ativo);
    }

    #[test]
    fn f17_a3_senha_trocar() {
        let mut s = conectado(); // Ana, gerente, senha "balcao-azul-2026"
        let trocar = |s: &mut Servico, nova: &str| {
            chamar(s, "senha_trocar", &json!({ "atual": "balcao-azul-2026", "nova": nova, "nova2": nova }).to_string())
        };
        for curta in ["c", "ca", "caf"] {
            let r = trocar(&mut s, curta);
            assert_eq!(r["ok"], false, "{curta}: {r}");
            assert_eq!(r["campo"], "nova");
            assert!(r["erro"].as_str().unwrap().contains("Recomendamos uma senha maior"), "{r}");
        }
        let id = s.sessao.as_ref().unwrap().usuario_id.clone();
        assert!(entra_com(&s, &id, "balcao-azul-2026"), "a antiga continua valendo");
        assert_eq!(trocar(&mut s, "x".repeat(129).as_str())["ok"], false, "129 caracteres");
        // Parecer 40, M-1: a senha de gerente de exatamente 4 caracteres vale na troca da própria senha (M-28).
        assert_eq!(trocar(&mut s, "mesa")["ok"], true, "4 caracteres bastam para o gerente");
        let r = chamar(
            &mut s,
            "senha_trocar",
            &json!({ "atual": "mesa", "nova": "chuva de manhã na oficina", "nova2": "chuva de manhã na oficina" })
                .to_string(),
        );
        assert_eq!(r["ok"], true, "a de 4 caracteres foi mesmo trocada: {r}");
        // Operador comum: 4 caracteres continuam válidos na troca.
        let bia = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, "Bia", "balcao-bia-1", true).unwrap();
        assert_eq!(f17_entrar(&mut s, &bia.id, "balcao-bia-1")["ok"], true);
        trocar_senha_da_bia_em_usuarios(&mut s, &bia.id, "café", "chuva de manhã na oficina");
        assert!(entra_com(&s, &bia.id, "café"));
    }

    fn trocar_senha_da_bia_em_usuarios(s: &mut Servico, bia: &str, nova: &str, senha: &str) {
        let dados = json!({"id":bia,"nome":"Bia","senha":nova,"senha2":nova,"ativo":true});
        let r =
            chamar(s, "gerente_liberar", &json!({"comando":"usuario_salvar","dados":dados,"senha":senha}).to_string());
        assert_eq!(r["ok"], true, "{r}");
        let r = chamar(s, "usuario_salvar", &dados.to_string());
        assert_eq!(r["ok"], true, "{r}");
    }

    /// F-15 (revisão de entrada da dev.2), refeito pela M-28 (010, T013): o gerente com senha de 3 caracteres entra
    /// normalmente e fica marcado "senha curta", com o aviso firme (backups); com 4 a 8, não é mais marcado.
    #[test]
    fn f15_gerente_antigo_com_senha_curta_entra_e_fica_marcado() {
        let mut s = conectado();
        for (nome, senha, curta) in
            [("Dora", F17_ANTIGA, true), ("Edu", "1234", false), ("Fabi", "1234567", false), ("Gil", "12345678", false)]
        {
            // A de 3 caracteres só existe num banco de antes do piso de 4: o hash vai direto (`f17_legado`).
            let id = if curta {
                f17_legado(&s, nome, true)
            } else {
                let u = usuarios::criar(&s.banco.conn, &s.banco.dispositivo, nome, senha, true).unwrap();
                usuarios::definir_gerente(&s.banco.conn, &u.id, true).unwrap();
                u.id
            };
            let u = usuarios::buscar(&s.banco.conn, &id).unwrap();
            assert_eq!(f17_entrar(&mut s, &u.id, senha)["ok"], true, "{nome}: a senha antiga entra");
            let situacao = situacao_senha(&s.banco.conn, &u.id).unwrap();
            let avisos = chamar(&mut s, "avisos_do_dia", "{}");
            let aviso =
                avisos["dados"].as_array().unwrap().iter().find(|a| a["id"] == format!("senha.{}", u.id)).cloned();
            if curta {
                assert_eq!(situacao, Some(Some(Problema::Curta)), "{nome}");
                let a = aviso.expect("aviso da senha curta do gerente");
                assert!(a["atraso"].as_str().unwrap().contains("cópias de segurança"), "{nome}: {a}");
            } else {
                assert_eq!(situacao, Some(None), "{nome}: 4 ou mais caracteres está dentro da política (M-28)");
                assert!(aviso.is_none(), "{nome}: sem aviso");
            }
        }
    }

    #[test]
    fn comcfg_aviso_do_caixa_sempre_leva_a_usuarios() {
        let mut s = conectado();
        let bia = f17_legado(&s, "Bia", false);
        let r = chamar(
            &mut s,
            "gerente_salvar",
            &json!({"acoes":{"configuracoes":false},"senha":"balcao-azul-2026"}).to_string(),
        );
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(f17_entrar(&mut s, &bia, F17_ANTIGA)["ok"], true);
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        let a = avisos["dados"].as_array().unwrap().iter().find(|a| a["id"] == format!("senha.{bia}")).unwrap();
        assert_eq!(a["funcao"], "usuarios");
    }

    /// F17-A4: quem tem senha antiga entra normalmente; vira aviso e marcador, não bloqueio.
    #[test]
    fn f17_a4_senha_antiga_entra_com_aviso() {
        let mut s = conectado();
        let bia = f17_legado(&s, "Bia", false);
        let cida = f17_legado(&s, "Cida", true);
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), None, "ninguém foi avaliado ainda");
        let hash_antes: String =
            s.banco.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&bia], |l| l.get(0)).unwrap();

        let r = f17_entrar(&mut s, &bia, F17_ANTIGA);
        assert_eq!(r["ok"], true, "senha antiga entra: {r}");
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), Some(Some(Problema::Curta)));
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        let a = avisos["dados"].as_array().unwrap().iter().find(|a| a["id"] == format!("senha.{bia}")).cloned();
        let a = a.expect("aviso da senha");
        assert!(a["texto"].as_str().unwrap().contains("é curta"), "{a}");
        assert_eq!(a["atraso"], "", "operador: sem alarme em vermelho");
        assert_eq!(a["funcao"], "usuarios");

        // Segunda entrada: o aviso continua, a auditoria não repete.
        f17_entrar(&mut s, &bia, F17_ANTIGA);
        assert_eq!(f17_auditorias(&s, &bia), 1);

        // Gerente: aviso mais firme (as cópias de segurança) e entra do mesmo jeito.
        assert_eq!(f17_entrar(&mut s, &cida, F17_ANTIGA)["ok"], true);
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        let a =
            avisos["dados"].as_array().unwrap().iter().find(|a| a["id"] == format!("senha.{cida}")).cloned().unwrap();
        assert!(a["atraso"].as_str().unwrap().contains("cópias de segurança"), "{a}");
        assert!(
            avisos["dados"].as_array().unwrap().iter().all(|a| a["id"] != format!("senha.{bia}")),
            "aviso é de quem entrou"
        );
        assert_eq!(f17_auditorias(&s, &cida), 1);

        // Nada foi forçado nem tocado: o hash é o mesmo e o marcador não é sincronizado nem guarda a senha.
        let hash_depois: String =
            s.banco.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&bia], |l| l.get(0)).unwrap();
        assert_eq!(hash_antes, hash_depois);
        let n: i64 = s
            .banco
            .conn
            .query_row("SELECT COUNT(*) FROM alteracao WHERE tabela = 'senha_situacao'", [], |l| l.get(0))
            .unwrap();
        assert_eq!(n, 0, "marcador só deste computador");
        let guardou: i64 = s
            .banco
            .conn
            .query_row(
                "SELECT COUNT(*) FROM auditoria WHERE detalhes LIKE '%a#1%'
                 OR (SELECT COUNT(*) FROM senha_situacao WHERE hash LIKE '%a#1%' OR problema LIKE '%a#1%') > 0",
                [],
                |l| l.get(0),
            )
            .unwrap();
        assert_eq!(guardou, 0, "a senha em claro não vai para lugar nenhum");
    }

    /// F17-A5: esconder o aviso vale para quem escondeu; o painel do gerente mostra quem está com
    /// senha antiga, e o operador não vê isso; trocar a senha apaga o aviso e a marca.
    #[test]
    fn f17_a5_esconder_painel_e_troca() {
        let mut s = conectado();
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        let bia = f17_legado(&s, "Bia", false);
        let cida = f17_legado(&s, "Cida", false);
        f17_entrar(&mut s, &bia, F17_ANTIGA);
        f17_entrar(&mut s, &cida, F17_ANTIGA);
        // Cida esconde o aviso dela; o de Bia continua para a Bia.
        let r = chamar(&mut s, "aviso_esconder", &json!({ "id": format!("senha.{cida}") }).to_string());
        assert_eq!(r["ok"], true);
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        assert!(avisos["dados"].as_array().unwrap().iter().all(|a| a["id"] != format!("senha.{cida}")));
        f17_entrar(&mut s, &bia, F17_ANTIGA);
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        assert!(avisos["dados"].as_array().unwrap().iter().any(|a| a["id"] == format!("senha.{bia}")));

        // Operador (Bia) não vê a marca de ninguém.
        let lista = chamar(&mut s, "usuarios_listar", "{}");
        assert!(lista["dados"].as_array().unwrap().iter().all(|u| u["senhaFraca"] == false), "{lista}");
        // O gerente vê quem está fora da política (Ana está dentro).
        usuarios::definir_gerente(&s.banco.conn, &cida, true).unwrap(); // papel mudou: marcador deixa de valer
        let hash_ana: String =
            s.banco.conn.query_row("SELECT senha_hash FROM usuario WHERE id = ?1", [&ana], |l| l.get(0)).unwrap();
        assert!(!hash_ana.is_empty());
        assert_eq!(f17_entrar(&mut s, &ana, "balcao-azul-2026")["ok"], true);
        let lista = chamar(&mut s, "usuarios_listar", "{}");
        let fraca = |nome: &str| {
            lista["dados"].as_array().unwrap().iter().find(|u| u["nome"] == nome).unwrap()["senhaFraca"].clone()
        };
        assert_eq!(fraca("Bia"), true, "{lista}");
        assert_eq!(fraca("Ana"), false);
        assert_eq!(fraca("Cida"), false, "o papel mudou: a avaliação antiga não vale mais (volta a não avaliada)");

        // Bia troca a senha: aviso e marca somem.
        f17_entrar(&mut s, &bia, F17_ANTIGA);
        trocar_senha_da_bia_em_usuarios(&mut s, &bia, "mesa-verde-9", "balcao-azul-2026");
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        assert!(avisos["dados"].as_array().unwrap().iter().all(|a| a["id"] != format!("senha.{bia}")));
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), None);
        f17_entrar(&mut s, &ana, "balcao-azul-2026");
        let lista = chamar(&mut s, "usuarios_listar", "{}");
        assert_eq!(
            lista["dados"].as_array().unwrap().iter().find(|u| u["nome"] == "Bia").unwrap()["senhaFraca"],
            false
        );
    }

    /// F17-A6: se outro caixa trocar a senha (o hash muda), a avaliação antiga deixa de valer.
    #[test]
    fn f17_a6_hash_trocado_por_outro_caixa() {
        let mut s = conectado();
        let bia = f17_legado(&s, "Bia", false);
        f17_entrar(&mut s, &bia, F17_ANTIGA);
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), Some(Some(Problema::Curta)));
        let novo = usuarios::argon2_hash_para_teste("mesa-verde-9");
        s.banco.conn.execute("UPDATE usuario SET senha_hash = ?2 WHERE id = ?1", params![bia, novo]).unwrap();
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), None);
        let avisos = chamar(&mut s, "avisos_do_dia", "{}");
        assert!(avisos["dados"].as_array().unwrap().iter().all(|a| a["id"] != format!("senha.{bia}")));
        // Entrando com a nova (boa): dentro da política, sem aviso e sem auditoria.
        f17_entrar(&mut s, &bia, "mesa-verde-9");
        assert_eq!(situacao_senha(&s.banco.conn, &bia).unwrap(), Some(None));
        assert_eq!(f17_auditorias(&s, &bia), 1, "só a da entrada antiga");
    }

    /// F17-A7: tamanhos grandes e Unicode funcionam de ponta a ponta (criar, sair e entrar).
    #[test]
    fn f17_a7_senha_longa_e_unicode() {
        let mut s = f17_novo_servico();
        let longa: String =
            (0..).map(|i| format!("palavra{i}-")).flat_map(|w| w.chars().collect::<Vec<_>>()).take(128).collect();
        assert_eq!(longa.chars().count(), 128);
        let r = f17_inicio(&mut s, &format!("{longa}z"));
        assert_eq!(r["ok"], false, "129 caracteres");
        let r = f17_inicio(&mut s, &longa);
        assert_eq!(r["ok"], true, "128 caracteres: {r}");
        let ana = s.sessao.as_ref().unwrap().usuario_id.clone();
        assert_eq!(f17_entrar(&mut s, &ana, &longa)["ok"], true, "entra com a senha de 128");
        let enorme = "a".repeat(100_000);
        let r = f17_entrar(&mut s, &ana, &enorme);
        assert_eq!(r["ok"], false, "texto enorme é recusado sem gastar o Argon2");
        // Unicode: acento composto, frase com espaços, outro alfabeto.
        let b = chamar(
            &mut s,
            "usuario_salvar",
            &json!({ "nome": "Bia", "senha": "pão de queijo quente", "senha2": "pão de queijo quente", "ativo": true })
                .to_string(),
        );
        assert_eq!(b["ok"], true, "{b}");
        let bia = b["dados"]["id"].as_str().unwrap().to_string();
        assert_eq!(f17_entrar(&mut s, &bia, "pão de queijo quente")["ok"], true);
        assert_eq!(f17_entrar(&mut s, &ana, &longa)["ok"], true);
        let c = chamar(
            &mut s,
            "usuario_salvar",
            &json!({ "nome": "Dai", "senha": "日本語のパスワードです", "senha2": "日本語のパスワードです", "ativo": true })
                .to_string(),
        );
        assert_eq!(c["ok"], true, "{c}");
    }

    /// R3 M1 (T002 da 009): a tela recebe, pela leitura de verdade (`sync_ler`), o IP que cada nome digitado deu; com a
    /// troca desligada, nada.
    #[test]
    fn t002_r3_a_tela_recebe_os_nomes_resolvidos() {
        let _t = crate::troca::sync::resolvedor_de_teste::UM_POR_VEZ.lock().unwrap_or_else(|e| e.into_inner());
        let _r = crate::troca::sync::resolvedor_de_teste::Resolvedor::usar(|_| {
            Some(std::net::IpAddr::V4(std::net::Ipv4Addr::new(10, 4, 0, 4)))
        });
        let mut s = conectado();
        let ligar = |s: &mut Servico, ligado: bool| {
            chamar(s, "sync_salvar", &json!({ "ligado": ligado, "enderecos": "caixa9.loja.local" }).to_string())
        };
        assert_eq!(ligar(&mut s, true)["ok"], true);
        crate::troca::sync::resolver_digitados_para_teste(&s.banco.conn);
        let ler = |s: &mut Servico| chamar(s, "sync_ler", "{}")["dados"]["nomesResolvidos"].clone();
        assert_eq!(ler(&mut s), json!([{ "nome": "caixa9.loja.local", "resultado": "10.4.0.4" }]));
        assert_eq!(ligar(&mut s, false)["ok"], true);
        assert_eq!(ler(&mut s), json!([]), "troca desligada: nada de resultado velho");
    }

    /// BUG-1J8B: trava transitória liberada durante o retry curto permite reabertura;
    /// trava realmente presa por outra instância continua sendo recusada.
    #[test]
    fn t113_trava_resiste_a_liberacao_transitoria_e_recusa_presa() {
        let pasta = std::env::temp_dir().join(format!("rustinho-trava-1j8b-{}", crate::tempo::novo_id()));
        std::fs::create_dir_all(&pasta).unwrap();
        let banco = pasta.join("dados.db");

        // 1) Trava realmente presa -> recusa.
        let t1 = travar(&banco).expect("primeira trava");
        let err = travar(&banco).unwrap_err();
        assert!(err.to_string().contains("já está aberto"), "{err}");

        // 2) Trava liberada em 35 ms (simula encerramento/exec imediato) -> retry curto consegue.
        let h = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(35));
            drop(t1);
        });
        let t2 = travar(&banco).expect("retry curto deve adquirir trava recém-liberada");
        h.join().unwrap();
        drop(t2);
        std::fs::remove_dir_all(&pasta).ok();
    }

    /// T021 / P6 / MG-D1: preferência local de movimento reduzido (sistema/ligado/desligado)
    /// persiste no banco local sem alterar o tema escolhido e recusa modos inválidos.
    #[test]
    fn t021_aparencia_movimento_reduzido() {
        let mut s = conectado();
        // Padrão inicial: "sistema" (seguir o computador/aparelho).
        let est = chamar(&mut s, "estado", "{}");
        assert_eq!(est["ok"], true, "{est}");
        assert_eq!(est["dados"]["movimentoReduzido"], "sistema");
        let tema_inicial = est["dados"]["tema"].as_str().unwrap().to_string();

        // Salvar somente movimentoReduzido preserva o tema.
        let r = chamar(&mut s, "aparencia_salvar", r#"{"movimentoReduzido":"ligado"}"#);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"]["movimentoReduzido"], "ligado");
        assert_eq!(r["dados"]["tema"], tema_inicial);
        assert_eq!(chamar(&mut s, "estado", "{}")["dados"]["movimentoReduzido"], "ligado");

        // Salvar somente tema preserva movimentoReduzido.
        let r = chamar(&mut s, "aparencia_salvar", r#"{"tema":"cerejeira_noite"}"#);
        assert_eq!(r["ok"], true, "{r}");
        assert_eq!(r["dados"]["tema"], "cerejeira_noite");
        assert_eq!(r["dados"]["movimentoReduzido"], "ligado");

        // Voltar para desligado e sistema.
        for modo in ["desligado", "sistema"] {
            let r = chamar(&mut s, "aparencia_salvar", &json!({ "movimentoReduzido": modo }).to_string());
            assert_eq!(r["ok"], true, "{modo}: {r}");
            assert_eq!(r["dados"]["movimentoReduzido"], modo);
        }

        // Modo inválido e payload vazio são recusados.
        let inv = chamar(&mut s, "aparencia_salvar", r#"{"movimentoReduzido":"rapido"}"#);
        assert_eq!(inv["ok"], false, "{inv}");
        let vazio = chamar(&mut s, "aparencia_salvar", "{}");
        assert_eq!(vazio["ok"], false, "{vazio}");
    }
}

#[cfg(test)]
mod testes_comparacao019 {
    #[test]
    fn normalizacao019_do_nucleo() {
        for texto in ["14,09", "14.09", "14,090"] {
            assert_eq!(super::formatar("dinheiro", texto), "14,09");
        }
        assert_eq!(super::formatar("dinheiro", "14.090"), "14.090,00");
        assert_eq!(super::formatar("dinheiro", "14,x"), "14,x");
        assert_eq!(super::formatar("ano", "2015"), "2015");
        assert_eq!(super::formatar("ano", "15"), "2015");
        assert_eq!(super::formatar("ano", "201"), "201");
    }
}
