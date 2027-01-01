//! Contrato dos comandos das telas (etapa 3 da modularização): a lista dos
//! comandos que o núcleo atende, com a permissão de cada um, CONGELADA como
//! estava no `api.rs` do commit `5b580c9` (antes do despacho por domínio).
//!
//! Para cada comando ficam congelados:
//! - a classe (`api::classe_do_comando`): a ação do gerente que ele exige
//!   (`"financeiro"`, `"resultados"`, `"gerente"`...), `"leitura"` ou `"caixa"`;
//! - as marcas: `leitura` (só lê: `SO_LEITURA`, banco só para leitura nos
//!   testes e depois de um pânico), `sem_sessao` (funciona sem ninguém
//!   conectado: `SEM_SESSAO`), `do_caixa` (grava e qualquer conectado usa:
//!   `DO_CAIXA`) e `nao_repetir` (exige a chave da operação: `NAO_REPETIR`).
//!   Desde o passo 2 da etapa 3, `SO_LEITURA`, `SEM_SESSAO` e `DO_CAIXA` não
//!   são mais listas: são as classes `despacho::Classe` das tabelas
//!   (leitura, sem sessão e `Classe::Caixa`).
//!
//! Mudar qualquer um destes é mudar a regra de permissão: o teste falha. Um
//! comando novo (ou um que sumiu) também faz o teste falhar até a lista ser
//! acertada — de propósito, como `SETAS_EM_CICLO` em `dependencias.rs`.
//!
//! Como a lista foi gerada (reprodutível): no commit `5b580c9` com este
//! arquivo como no commit `1f99993` (passo 1) e `CONGELADA` vazia,
//! `RUSTINHO_COMANDOS_MOSTRAR=1 cargo test -p rustinho-nucleo --test contratos_comandos -- --nocapture`
//! imprime a lista no formato de `CONGELADA` (comandos em ordem alfabética).

use std::collections::{BTreeMap, BTreeSet};

use rustinho_nucleo::api;
use rustinho_nucleo::despacho::Classe;

/// (comando, classe, marcas) — tirado do `api.rs` em `5b580c9`.
/// 010 (T006a): entram `p4_aprovar_este_computador` e `p4_retirar_aprovados_por` (a Beta).
#[rustfmt::skip]
const CONGELADA: &[(&str, &str, &[&str])] = &[
    ("ajustes_livres_ler", "leitura", &["leitura"]),
    ("aparencia_salvar", "caixa", &["sem_sessao"]),
    ("arquivos_conferir", "leitura", &["leitura"]),
    ("auditoria_listar", "simultaneidade", &["leitura"]),
    // 024 T004: só some para quem dispensou, neste computador; não resolve nem libera nada.
    ("aviso_dispensar", "caixa", &["do_caixa"]),
    ("aviso_esconder", "caixa", &["do_caixa"]),
    ("aviso_minimizar", "caixa", &["do_caixa"]),
    ("aviso_relogio_observado", "caixa", &["do_caixa"]),
    ("aviso_resolver", "caixa", &["do_caixa"]),
    ("avisos_do_dia", "leitura", &["leitura"]),
    ("backup_agora", "backup", &[]),
    ("backup_ao_fechar", "caixa", &["sem_sessao"]),
    ("backup_automatico", "caixa", &["sem_sessao"]),
    // E7-2 (A4 e M5 da R1 da 008): o cofre contínuo, no temporizador próprio.
    ("backup_cofre", "caixa", &["sem_sessao"]),
    ("backup_conectar_drive", "backup", &[]),
    // SER-02 mantém a autorização de consulta, mas grava as tentativas de senha.
    ("backup_conferir", "backup", &[]),
    ("backup_desligar_drive", "backup", &[]),
    ("backup_ler", "backup", &["leitura"]),
    ("backup_nuvem_lista", "backup", &["leitura"]),
    ("backup_restaurar", "backup", &["nao_repetir"]),
    ("backup_salvar", "backup", &[]),
    ("busca_universal", "leitura", &["leitura"]),
    ("caixa_abrir", "caixa", &["do_caixa", "nao_repetir"]),
    ("caixa_estado", "leitura", &["leitura"]),
    ("caixa_fechar", "caixa", &["do_caixa", "nao_repetir"]),
    // R8 (D-AUD-8, 25/11/2026): a prévia do fechamento para a pergunta de confirmação (só lê).
    ("caixa_fechar_previa", "leitura", &["leitura"]),
    // 016 T076 (09/12/2026): ligar, trocar ou desligar o caixa da loja toda, com a senha do gerente.
    ("caixa_loja_salvar", "caixa_loja", &[]),
    ("caixa_movimentar", "caixa", &["do_caixa", "nao_repetir"]),
    ("caixa_resumo", "leitura", &["leitura"]),
    ("caixa_retirar", "gerente", &["nao_repetir"]),
    ("caixas_conhecidos", "leitura", &["leitura"]),
    ("categoria_salvar", "financeiro", &["nao_repetir"]),
    ("categorias", "financeiro", &["leitura"]),
    ("cheque_depositar", "financeiro", &["nao_repetir"]),
    ("cheque_desfazer", "estornar", &["nao_repetir"]),
    ("cheque_devolver", "financeiro", &["nao_repetir"]),
    ("cheque_repassar", "financeiro", &["nao_repetir"]),
    ("cheques_painel", "financeiro", &["leitura"]),
    ("cheques_previa", "leitura", &["leitura"]),
    // dev.3.3, passo 2.3 (F03): o lugar do quadro da câmera é do núcleo; sem sessão, como o codigo_ler_foto.
    ("codigo_caminho_foto", "leitura", &["leitura", "sem_sessao"]),
    // 017 (T007): o código de recuperação trocado, com a senha do próprio gerente, e o "Anotei".
    ("codigo_de_recuperacao_anotado", "caixa", &["do_caixa"]),
    ("codigo_de_recuperacao_gerar", "caixa", &["do_caixa", "nao_repetir"]),
    ("codigo_de_recuperacao_previa", "leitura", &["leitura"]),
    ("codigo_de_recuperacao_ver", "leitura", &["leitura"]),
    ("codigo_ler_foto", "leitura", &["leitura", "sem_sessao"]),
    ("codigos_assumir", "gerente", &[]),
    ("codigos_confirmar_computador", "gerente", &[]),
    ("codigos_dar_novo", "caixa", &["do_caixa"]),
    ("codigos_definir_pendentes", "caixa", &["do_caixa"]),
    ("codigos_pessoa_dar_novo", "caixa", &["do_caixa"]),
    ("codigos_registrar_caixa_novo", "gerente", &[]),
    ("codigos_situacao", "leitura", &["leitura"]),
    ("comissao_fechar", "financeiro", &["nao_repetir"]),
    ("comissao_reabrir", "financeiro", &["nao_repetir"]),
    ("comissoes", "financeiro", &["leitura"]),
    ("compra_abrir", "leitura", &["leitura"]),
    ("compra_atualizar", "caixa", &["do_caixa"]),
    ("compra_conferir_autorizacao", "caixa", &["do_caixa"]),
    ("compra_descartar", "caixa", &["do_caixa"]),
    ("compra_estornar", "estornar", &["nao_repetir"]),
    ("compra_importar", "caixa", &["do_caixa", "nao_repetir"]),
    ("compra_lancar", "caixa", &["do_caixa", "nao_repetir"]),
    ("compras_contagem", "leitura", &["leitura"]),
    // 024 T006: o que está esperando em Compras.
    ("compras_espera", "leitura", &["leitura"]),
    ("compras_espera_guardar", "caixa", &["do_caixa"]),
    ("compras_espera_nota", "leitura", &["leitura"]),
    ("compras_espera_tirar", "caixa", &["do_caixa"]),
    ("compras_listar", "leitura", &["leitura"]),
    ("computador_salvar", "configuracoes", &[]),
    ("config_comissao_ler", "comissao", &["leitura"]),
    ("config_comissao_salvar", "comissao_alterar", &["nao_repetir"]),
    ("config_ler", "configuracoes", &["leitura"]),
    ("config_salvar", "configuracoes", &[]),
    ("configurar_inicio", "caixa", &["sem_sessao"]),
    ("conflito_compensar", "gerente", &["nao_repetir"]),
    ("conflito_resolver", "caixa", &["do_caixa"]),
    ("conflitos_listar", "leitura", &["leitura"]),
    ("conflitos_manter_todos", "caixa", &["do_caixa"]),
    ("conta_cancelar", "estornar", &["nao_repetir"]),
    // 017 (T009): a saída de um gerente e as permissões de criar gerentes, com a senha do próprio gerente.
    ("conta_deixar_de_ser_gerente", "caixa", &["do_caixa", "nao_repetir"]),
    ("conta_loja_conferir", "financeiro", &[]),
    ("conta_loja_extrato", "financeiro", &["leitura"]),
    ("conta_loja_salvar", "financeiro", &["nao_repetir"]),
    ("conta_saida_previa", "leitura", &["leitura"]),
    ("conta_sair_da_loja", "caixa", &["do_caixa", "nao_repetir"]),
    ("contas_loja", "leitura", &["leitura"]),
    // 016 T079: o corretor (aprende, esquece e guarda as escolhas de cada pessoa; sugere e lê sem gravar).
    ("corretor_aprender", "caixa", &["do_caixa"]),
    ("corretor_esquecer", "caixa", &["do_caixa"]),
    ("corretor_ler", "leitura", &["leitura"]),
    ("corretor_salvar", "caixa", &["do_caixa"]),
    ("corretor_sugerir", "leitura", &["leitura"]),
    // dev.3.3, passo 2.2 (ARQ-09): o exemplo de atraso das Configurações pela conta da cobrança.
    ("crediario_exemplo", "leitura", &["leitura", "sem_sessao"]),
    ("devolucao_calcular", "leitura", &["leitura"]),
    ("devolucao_desfazer", "estornar", &["nao_repetir"]),
    ("devolucao_gravar", "caixa", &["do_caixa", "nao_repetir"]),
    ("devolucao_venda", "leitura", &["leitura"]),
    ("devolucoes_listar", "leitura", &["leitura"]),
    ("dre_apurar", "resultados", &["leitura"]),
    ("dre_classificacao", "resultados", &["leitura"]),
    ("dre_classificacao_salvar", "resultados", &[]),
    ("dre_despesas", "resultados", &["leitura"]),
    ("dre_detalhe", "resultados", &["leitura"]),
    ("dre_indicadores", "resultados", &["leitura"]),
    ("dre_meta_salvar", "resultados", &[]),
    ("dre_metas", "resultados", &["leitura"]),
    ("dre_resumo", "resultados", &["leitura"]),
    ("dre_serie", "resultados", &["leitura"]),
    ("encomenda_cancelar", "caixa", &["do_caixa", "nao_repetir"]),
    ("encomenda_chegou", "caixa", &["do_caixa", "nao_repetir"]),
    ("encomenda_criar", "caixa", &["do_caixa", "nao_repetir"]),
    ("encomenda_entregar", "caixa", &["do_caixa", "nao_repetir"]),
    ("encomenda_para_venda", "leitura", &["leitura"]),
    ("encomenda_pedir", "caixa", &["do_caixa", "nao_repetir"]),
    ("encomenda_whatsapp", "caixa", &["do_caixa"]),
    ("encomendas_painel", "leitura", &["leitura"]),
    ("entrar", "caixa", &["sem_sessao"]),
    // 017 (T007): quem esqueceu a senha entra com o nome e o código de recuperação, e cria outra.
    ("entrar_com_codigo", "caixa", &["sem_sessao"]),
    ("estado", "leitura", &["leitura", "sem_sessao"]),
    ("estoque_ajustar", "ajustar_estoque", &["nao_repetir"]),
    ("estoque_dias", "caixa", &["do_caixa"]),
    ("estoque_mais_vendidos", "leitura", &["leitura"]),
    ("estoque_parados", "leitura", &["leitura"]),
    ("estoque_sugestao", "leitura", &["leitura"]),
    ("etiqueta_previa", "leitura", &["leitura"]),
    ("etiquetas_da_compra", "leitura", &["leitura"]),
    ("etiquetas_guardar_opcoes", "caixa", &["do_caixa"]),
    ("etiquetas_opcoes", "leitura", &["leitura"]),
    ("financeiro_resumo", "financeiro", &["leitura"]),
    // FIS-P3 (etapa 3, 26/11/2026): a troca confere o gerente, os impedimentos, PRODUÇÃO e a senha.
    ("fiscal_ambiente_impedimentos", "leitura", &["leitura"]),
    ("fiscal_ambiente_trocar", "caixa", &["do_caixa"]),
    ("fiscal_automatico", "caixa", &["do_caixa"]),
    ("fiscal_conferir", "leitura", &["leitura"]),
    // T010b (etapa 3, 26/11/2026): a descoberta nas notas da loja (consulta do gerente) e o "Usar este".
    ("fiscal_descoberta_usar", "configuracoes", &[]),
    ("fiscal_descobrir", "configuracoes", &["leitura"]),
    // FIS-LIGA (etapa 3, 26/11/2026): a função confere o gerente; ligar pede a senha de um gerente na hora.
    ("fiscal_desligar", "caixa", &["do_caixa"]),
    ("fiscal_liga_estado", "leitura", &["leitura"]),
    ("fiscal_ligar", "caixa", &["do_caixa"]),
    // FIS-P5 (etapa 3, 26/11/2026): uma regra de cada vez (o fiscal_regras_salvar, que trocava todas, saiu).
    ("fiscal_regra_encerrar", "configuracoes", &[]),
    ("fiscal_regra_excluir", "configuracoes", &[]),
    ("fiscal_regra_salvar", "configuracoes", &[]),
    // Autorizado pelo dono em 29/12/2026: as séries das notas deste computador e a passagem para outro, com o gerente.
    ("fiscal_serie_transferir", "gerente", &[]),
    ("fiscal_series_locais", "gerente", &["leitura"]),
    ("fiscal_tributacao", "leitura", &["leitura"]),
    ("fluxo_caixa", "financeiro", &["leitura"]),
    ("formas_pagamento", "leitura", &["leitura"]),
    ("gerente_criar_substituta", "caixa", &["do_caixa", "nao_repetir"]),
    ("gerente_encerrar", "caixa", &["do_caixa"]),
    ("gerente_ler", "gerente", &["leitura"]),
    ("gerente_liberar", "caixa", &["do_caixa"]),
    ("gerente_salvar", "gerente", &[]),
    // 010 (T021, P2): "Você ainda pode criar N gerentes" na ficha (só lê; fora de um gerente da Beta, null).
    // 010 (T021, P5): os gerentes ativos pelo nome, para o pedido da senha acima de 8 gerentes (só lê).
    ("gerentes_para_escolher", "leitura", &["leitura"]),
    ("gerentes_que_posso_criar", "leitura", &["leitura"]),
    ("importar_cadastros", "configuracoes", &["nao_repetir"]),
    // T-2 (a), lote 2: a prévia lê os arquivos da importação, que é do gerente;
    // passa a exigir a senha (a da tela, DP-52 (b)). Continua só lendo.
    ("importar_previa", "configuracoes", &["leitura"]),
    ("impressao", "leitura", &["leitura"]),
    // Dono, 29/12/2026: Impressão, Aparência, Corretor, Laya e Sobre não pedem o gerente.
    ("impressao_salvar", "caixa", &["do_caixa"]),
    // E7-7 (PEND-30 (a), 26/11/2026): a primeira tela oferece restaurar uma cópia da pasta deste computador.
    ("inicio_copias", "leitura", &["leitura", "sem_sessao"]),
    ("inicio_restaurar", "caixa", &["sem_sessao"]),
    // 025 (pedido do dono, 29/12/2026): o Laya, com os disjuntores sem senha do gerente.
    ("laya_aprender", "caixa", &["do_caixa"]),
    ("laya_buscar", "leitura", &["leitura"]),
    ("laya_ler", "leitura", &["leitura"]),
    ("laya_salvar", "caixa", &["do_caixa"]),
    ("laya_sugerir", "leitura", &["leitura"]),
    // 024 T002: a lembrança da tela (vale também nas telas de antes de entrar).
    ("lembranca_guardar", "caixa", &["sem_sessao"]),
    ("lembranca_ler", "leitura", &["leitura", "sem_sessao"]),
    // Dono, 29/12/2026: grava só o estado ou o CNPJ da loja, com a autorização do `config_salvar`.
    ("loja_documentos_salvar", "configuracoes", &["nao_repetir"]),
    ("mecanicos", "leitura", &["leitura"]),
    ("menu", "leitura", &["leitura"]),
    ("menu_fixar", "caixa", &["do_caixa"]),
    ("menu_usar", "caixa", &["do_caixa"]),
    ("movimento_estornar", "estornar", &["nao_repetir"]),
    ("movimento_lancar", "financeiro", &["nao_repetir"]),
    // Pacote E da etapa 3 (26/11/2026): o painel e o detalhe das notas emitidas pelo Rustinho (só leem).
    ("nota_descartar", "configuracoes", &[]),
    ("nota_detalhe", "leitura", &["leitura"]),
    ("nota_painel", "leitura", &["leitura"]),
    ("numero_formatar", "leitura", &["leitura", "sem_sessao"]),
    // dev.3.3, passo 2.2 (H13, ARQ-09): somas pelo núcleo; sem sessão, como o numero_formatar.
    ("numero_somar", "leitura", &["leitura", "sem_sessao"]),
    ("olho_privacidade", "caixa", &["do_caixa"]),
    ("orcamento_carregar", "leitura", &["leitura"]),
    ("orcamento_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("os_abrir", "leitura", &["leitura"]),
    ("os_calcular", "leitura", &["leitura"]),
    ("os_cancelar", "caixa", &["do_caixa", "nao_repetir"]),
    ("os_listar", "leitura", &["leitura"]),
    ("os_para_venda", "leitura", &["leitura"]),
    ("os_placa", "leitura", &["leitura"]),
    ("os_rascunho_excluir", "caixa", &["do_caixa", "nao_repetir"]),
    ("os_rascunho_pode", "leitura", &["leitura"]),
    ("os_rascunho_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("os_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("os_situacao", "caixa", &["do_caixa", "nao_repetir"]),
    ("p4_aprovar_este_caixa", "configuracoes", &[]),
    ("p4_aprovar_este_computador", "configuracoes", &[]),
    ("p4_cancelar_convite", "gerente", &[]),
    ("p4_convites", "gerente", &["leitura"]),
    ("p4_gerar_convite", "gerente", &[]),
    ("p4_gerar_identidade_nova", "configuracoes", &[]),
    ("p4_gerentes_que_aprovaram", "gerente", &["leitura"]),
    ("p4_identidade", "leitura", &["leitura", "sem_sessao"]),
    ("p4_juntar_com_convite", "caixa", &["sem_sessao"]),
    ("p4_mudancas_restantes", "leitura", &["leitura"]),
    ("p4_retirar_aprovados_por", "gerente", &[]),
    ("pagamento_estornar", "estornar", &["nao_repetir"]),
    ("pagar_alterar", "financeiro", &[]),
    ("pagar_calcular", "financeiro", &["leitura"]),
    ("pagar_cancelar", "financeiro", &["nao_repetir"]),
    ("pagar_ficha", "financeiro", &["leitura"]),
    ("pagar_formas", "financeiro", &["leitura"]),
    ("pagar_lancar", "financeiro", &["nao_repetir"]),
    ("pagar_pagar", "financeiro", &["nao_repetir"]),
    ("pagar_painel", "financeiro", &["leitura"]),
    ("pagar_previa", "financeiro", &["leitura"]),
    ("painel_clientes", "leitura", &["leitura"]),
    ("painel_fornecedores", "leitura", &["leitura"]),
    ("painel_pagamentos", "leitura", &["leitura"]),
    ("painel_resumo", "leitura", &["leitura"]),
    ("pendencia_arquivar", "gerente", &["nao_repetir"]),
    ("pendencias_listar", "simultaneidade", &["leitura"]),
    ("pendencias_reaplicar", "gerente", &[]),
    ("permissao", "leitura", &["leitura"]),
    ("pessoa_abrir", "leitura", &["leitura"]),
    ("pessoa_nova", "leitura", &["leitura"]),
    ("pessoa_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("pessoas_buscar", "leitura", &["leitura"]),
    ("preco_calcular", "leitura", &["leitura", "sem_sessao"]),
    // 0.9.20 (peças e preços): a prévia só lê; aplicar é sempre do gerente ("precos").
    ("precos_aplicar", "precos", &[]),
    ("precos_previa", "leitura", &["leitura"]),
    ("produto_abrir", "leitura", &["leitura"]),
    // 016 T075 (09/12/2026): apagar uma peça, com a senha do gerente.
    ("produto_apagar", "apagar_peca", &[]),
    // Dev.4 (30/12): juntar peças soma o estoque e não se desfaz. Volta a pedir a senha do gerente, como na dev.3.
    ("produto_juncao_escolher", "gerente", &[]),
    ("produto_juncao_reativar", "gerente", &[]),
    ("produto_juntar", "gerente", &["nao_repetir"]),
    ("produto_juntar_completar", "caixa", &["do_caixa", "nao_repetir"]),
    ("produto_juntar_previa", "leitura", &["leitura"]),
    ("produto_novo", "leitura", &["leitura"]),
    ("produto_por_codigo", "leitura", &["leitura"]),
    ("produto_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("produto_sugestoes", "leitura", &["leitura"]),
    ("produto_variacao_criar", "caixa", &["do_caixa", "nao_repetir"]),
    ("produtos_buscar", "leitura", &["leitura"]),
    ("receber_baixar", "caixa", &["do_caixa", "nao_repetir"]),
    ("receber_calcular", "leitura", &["leitura"]),
    ("receber_cliente", "leitura", &["leitura"]),
    ("receber_lancar", "caixa", &["do_caixa", "nao_repetir"]),
    ("receber_painel", "leitura", &["leitura"]),
    ("receber_previa", "leitura", &["leitura"]),
    ("recebimento_estornar", "estornar", &["nao_repetir"]),
    ("referencia_aceitar", "gerente", &[]),
    ("requisito_conferir", "leitura", &["leitura"]),
    ("sair", "caixa", &["sem_sessao"]),
    ("senha_trocar", "caixa", &["do_caixa"]),
    ("situacao_cliente", "leitura", &["leitura"]),
    ("sync_desistir_juntar", "caixa", &["sem_sessao"]),
    ("sync_ler", "leitura", &["leitura", "sem_sessao"]),
    ("sync_salvar", "configuracoes", &[]),
    ("sync_tentar_novamente", "caixa", &["do_caixa"]),
    ("trabalho_abrir", "leitura", &["leitura"]),
    ("trabalho_concluir", "caixa", &["do_caixa"]),
    ("trabalho_descartar", "caixa", &["do_caixa"]),
    ("trabalho_fechamento_avaliar", "leitura", &["leitura", "sem_sessao"]),
    ("trabalho_gerente_abrir", "usuarios", &[]),
    ("trabalho_gerente_concluir", "usuarios", &[]),
    ("trabalho_gerente_descartar", "usuarios", &[]),
    ("trabalho_guardar", "caixa", &["do_caixa"]),
    ("trabalho_listar", "leitura", &["leitura"]),
    // 016 T081 (09/12/2026): o aviso da queda ("Você tinha N rascunho(s) em andamento") já foi mostrado.
    // 024 T005: o motivo do descarte ainda não confirmado, preso ao rascunho.
    ("trabalho_motivo_guardar", "caixa", &["do_caixa"]),
    ("trabalho_queda_vista", "caixa", &["do_caixa"]),
    ("transferir", "financeiro", &["nao_repetir"]),
    ("troca_historico", "simultaneidade", &["leitura"]),
    ("ufs_listar", "leitura", &["leitura"]),
    // 016 T074 (09/12/2026): apagar uma unidade de medida (com a senha do gerente) e quantas peças a usam.
    ("unidade_apagar", "apagar_unidade", &[]),
    ("unidade_salvar", "caixa", &["do_caixa", "nao_repetir"]),
    ("unidade_uso", "leitura", &["leitura"]),
    ("unidades_listar", "leitura", &["leitura"]),
    ("usuario_conferir_juncao", "usuarios", &[]),
    ("usuario_confirmar_gerencia", "usuarios", &["nao_repetir"]),
    ("usuario_juntar", "usuarios", &["nao_repetir"]),
    ("usuario_retirada_estado", "usuarios", &["leitura"]),
    ("usuario_retirar_gerencia", "usuarios", &["nao_repetir"]),
    ("usuario_salvar", "usuarios", &["nao_repetir"]),
    ("usuarios_entrada", "leitura", &["leitura", "sem_sessao"]),
    ("usuarios_listar", "leitura", &["leitura"]),
    ("vagas_aceitar", "caixa", &["do_caixa", "nao_repetir"]),
    ("vagas_ofertas", "leitura", &["leitura"]),
    ("vagas_passar", "caixa", &["do_caixa", "nao_repetir"]),
    ("vales_abertos", "leitura", &["leitura"]),
    ("venda_abrir", "leitura", &["leitura"]),
    ("venda_calcular", "leitura", &["leitura"]),
    ("venda_cancelar", "cancelar_venda", &["nao_repetir"]),
    ("venda_concluir", "caixa", &["do_caixa", "nao_repetir"]),
    ("vendas_listar", "leitura", &["leitura"]),
    ("xml_lote_aplicar", "caixa", &["do_caixa", "nao_repetir"]),
    ("xml_lote_desfazer", "caixa", &["do_caixa", "nao_repetir"]),
    ("xml_lote_itens", "leitura", &["leitura"]),
    ("xml_lote_listar", "leitura", &["leitura"]),
    ("xml_pendencia_abrir", "leitura", &["leitura"]),
    ("xml_pendencia_resolver", "caixa", &["do_caixa", "nao_repetir"]),
    ("xml_pendencias_listar", "leitura", &["leitura"]),
    ("xml_pendencias_pagina", "leitura", &["leitura"]),
    ("xml_triagem", "leitura", &["leitura"]),
];

/// Os comandos que a API atende hoje: as tabelas de comandos (a do serviço e
/// as dos domínios). No passo 1 da etapa 3 (commit que criou este teste, sobre
/// `5b580c9`) eles eram lidos do texto do `api.rs`, pela regra de
/// `todo_comando_tem_permissao`, e a comparação passou do mesmo jeito.
fn comandos_atuais() -> BTreeSet<String> {
    api::comandos().into_iter().map(String::from).collect()
}

/// A permissão de um comando como o núcleo a aplica hoje (a classe da tabela).
fn permissao_atual(c: &str) -> (String, Vec<&'static str>) {
    let classe = api::classe_do_comando(c).unwrap_or("SEM CLASSE").to_string();
    let mut marcas = Vec::new();
    if api::so_leitura(c) {
        marcas.push("leitura");
    }
    if api::sem_sessao(c) {
        marcas.push("sem_sessao");
    }
    if api::classe(c) == Some(Classe::Caixa) {
        marcas.push("do_caixa");
    }
    if api::NAO_REPETIR.contains(&c) {
        marcas.push("nao_repetir");
    }
    (classe, marcas)
}

#[test]
fn comandos_e_permissoes_iguais_aos_congelados() {
    let atuais: BTreeMap<String, (String, Vec<&str>)> =
        comandos_atuais().into_iter().map(|c| (c.clone(), permissao_atual(&c))).collect();
    if std::env::var_os("RUSTINHO_COMANDOS_MOSTRAR").is_some() {
        println!("== {} comandos", atuais.len());
        for (c, (classe, marcas)) in &atuais {
            let m: Vec<String> = marcas.iter().map(|x| format!("\"{x}\"")).collect();
            println!("    (\"{c}\", \"{classe}\", &[{}]),", m.join(", "));
        }
    }
    let mut vistos = BTreeSet::new();
    let mut anterior = "";
    for (c, ..) in CONGELADA {
        assert!(vistos.insert(*c), "comando repetido na lista congelada: {c}");
        assert!(anterior < *c, "a lista congelada fica em ordem alfabética: {anterior} antes de {c}");
        anterior = c;
    }
    let mut erros = Vec::new();
    for (c, classe, marcas) in CONGELADA {
        match atuais.get(*c) {
            None => erros.push(format!("{c}: o núcleo não atende mais este comando")),
            Some((k, m)) if k != classe || m.as_slice() != *marcas => {
                erros.push(format!("{c}: era {classe} {marcas:?}, agora é {k} {m:?}"))
            }
            Some(_) => {}
        }
    }
    for c in atuais.keys().filter(|c| !vistos.contains(c.as_str())) {
        erros.push(format!("{c}: comando novo, fora da lista congelada"));
    }
    assert!(erros.is_empty(), "{} diferença(s):\n{}", erros.len(), erros.join("\n"));
    assert!(CONGELADA.len() > 180, "a lista congelada tem só {}", CONGELADA.len());
}
