# Migrações do banco de dados

Regras para mudar a estrutura do banco do Rustinho. Escrito na dev.3.3 (passo 1.6, AUD33-ARQ-15 e
AUD33-N01; decisões DP-47 revista e DP-50). Atualize este documento a cada migração nova.

## 1. Como funciona

- Cada arquivo `nucleo/src/migracoes/NNNN_assunto.sql` é uma versão da estrutura. A lista
  `MIGRACOES` (`nucleo/src/dados/estrutura.rs`) inclui os arquivos na ordem dos números.
- O banco guarda **só a contagem** de migrações aplicadas (`PRAGMA user_version`). Não guarda qual
  linha de versões as aplicou.
- Ao abrir (`Banco::abrir`):
  1. um banco de estrutura anterior é conferido, copiado e atualizado; se algo der errado, volta da
     cópia (`migracao::atualizar_com_copia`);
  2. `estrutura::migrar` aplica as migrações que faltam;
  3. um número **maior** que o conhecido é recusado ("versão mais nova").
- A migração que recria tabelas começa com a linha `-- rustinho: sem_chaves_estrangeiras` (hoje a
  0023 e a 0038). Ela roda com as chaves estrangeiras desligadas e `legacy_alter_table`, e confere
  contagens e referências antes do COMMIT.
- `estrutura::conferir_estrutura` confere o que as migrações recentes deixam, depois de atualizar um
  banco antigo.
- **Nenhuma migração cria gatilho, com uma única exceção.** Os gatilhos `sync_*` são criados pelo programa ao abrir
  (`sync::criar_gatilhos`). A exceção são os dois da 0055 (`orcamento_apos_chegada` e `orcamento_apos_mudanca`), que o
  programa lê da própria migração e também confere e repõe ao abrir (`dados::gatilhos::dos_orcamentos`). A abertura
  compara os que estão no banco com os que o programa geraria e grava só o que falta ou mudou, numa transação só
  (`dados::gatilhos`); quando nada mudou, não grava nada.

## 2. Migrações publicadas desta linha

| Nº | Arquivo | Conteúdo | Observação |
|---|---|---|---|
| 0001 | `0001_inicial.sql` | estrutura inicial (Etapa 1) | |
| 0002 | `0002_pessoas_compras_fiscal.sql` | clientes, fornecedores, compras pelo XML, regras fiscais | |
| 0003 | `0003_vendas_caixa_sync.sql` | vendas, orçamentos, caixa, troca de dados entre caixas | redefiniu 4 índices com o mesmo nome (`produto_codigo`, `pessoa_codigo`, `pessoa_documento`, `compra_chave`): história, não se repete (§6) |
| 0004 | `0004_crediario.sql` | crediário, convênio, contas a receber | |
| 0005 | `0005_financeiro.sql` | contas a pagar, contas da loja, cheques | |
| 0006 | `0006_encomendas.sql` | encomendas | |
| 0007 | `0007_devolucoes.sql` | trocas, devoluções, vale-troca | |
| 0008 | `0008_oficina.sql` | ordem de serviço da oficina | |
| 0009 | `0009_cadastro.sql` | unidades, serviço, oferta, tamanhos/cores, fiscal completo (0.9.1) | |
| 0010 | `0010_gerente.sql` | gerente e caixa (0.9.11) | |
| 0011 | `0011_backup_conflitos.sql` | backup e conflitos (0.9.11) | |
| 0012 | `0012_historia_das_alteracoes.sql` | troca de dados sem depender do relógio (R-08) | |
| 0013 | `0013_faixas_de_codigo.sql` | código interno das peças sem repetir entre caixas | |
| 0014 | `0014_codigo_confirmado.sql` | código com letras só vale depois de confirmado | |
| 0015 | `0015_codigo_das_pessoas.sql` | código de clientes e fornecedores sem repetir | |
| 0016 | `0016_codigo_das_pessoas_confirmado.sql` | código com letras de pessoa confirmado (PEND-07) | |
| 0017 | `0017_referencias_com_prova.sql` | atraso de sincronização não é inconsistência (R-05) | |
| 0018 | `0018_situacao_da_senha.sql` | situação da senha diante da política (F-17) | |
| 0019 | `0019_caminhos_da_rede.sql` | caminhos até cada outro caixa (PEND-10) | |
| 0020 | `0020_verificacao_da_nfe.sql` | verificação da assinatura do XML da NF-e (PEND-09) | |
| 0021 | `0021_dre_gerencial.sql` | DRE gerencial e indicadores | |
| 0022 | `0022_caixa_fechado.sql` | caixa fechado não muda mais (D-14, 0.9.14) | |
| 0023 | `0023_rascunho_e_pendencias.sql` | rascunho da OS e pendências da troca de dados (0.9.15) | recria tabelas (`sem_chaves_estrangeiras`) |
| 0024 | `0024_gtins_e_pendencias_xml.sql` | vários GTINs por peça e pendências de identificação do XML (0.9.18-dev.3.1) | **publicada**; a dev.3 paralela tem outra 0024 (§3) |
| 0025 | `0025_indices_e_busca_normalizada.sql` | passo 7.5: o índice composto do estoque com nome novo (B01); a coluna `produto.nome_normalizado` (o nome sem acento, derivada da peça e que não viaja, em `dados::esquema::COLUNAS`: quem recebe a peça a refaz; preenchida na transação da migração sem entrar no log da troca) e o índice da lista de Peças (B04, PEND-39); o índice de cobertura do filtro da busca com texto (PEND-39) | **publicada** (`v0.9.18-dev.3.3`). **Não é a 0025 da dev.3** (`venda_cancelamento`, §3): a linhagem (§4) recusa o banco dev.3/25 |
| 0026 | `0026_caixas_aprovados.sql` | registro assinado de caixas aprovados e retirados (protocolo 4, etapa 2; era a 0024 da `frente-p4`) | **publicada** (`v0.9.18-dev.3.3`). Era a 0025 da preparação `prod-p4` e da integração, renumerada porque a 7.5 entrou antes (MIG-1 (a)) |
| 0027 | `0027_operacao_feita.sql` | R0 da recuperação do trabalho (QT-1): a operação já feita, gravada na mesma transação da própria operação, e as tabelas locais de operação em curso, abertura do programa e fechamento visto | **publicada** (`v0.9.18-dev.3.3`). Tabelas locais (não viajam) |
| 0028 | `0028_recuperacao_trabalho.sql` | R1/R2 da recuperação do trabalho (0.9.19-dev.1, REC-1 a REC-6): `trabalho` (retrato com duas versões e SHA-256) e `sessao_local` | **publicada** na `v0.9.19-dev.1` (a dev.1 termina na estrutura 28). Tabelas locais |
| 0029 | `0029_protocolo4_identidade.sql` | protocolo 4 (0.9.19-dev.2): a coluna `caixa_aprovado.dispositivo` (I3, dentro da aprovação assinada) e a tabela local `p4_convite` (A6, convites de uso único) | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só aditiva; a assinatura das aprovações da 28 continua valendo (teste `b7_migracao_28_para_29_preserva_assinatura_legada`) |
| 0030 | `0030_regras_etapa4.sql` | etapa 4 da 0.9.19 Beta: a coluna `vale.acertado` (decisão 6, a compensação do vale usado além do valor) | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só aditiva |
| 0031 | `0031_produto_juncao.sql` | etapa 4 da 0.9.19 Beta (R13): a tabela `produto_juncao` (a peça juntada em outra; viaja) | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só aditiva |
| 0032 | `0032_regras_st_com_fonte.sql` | etapa 3 da 0.9.19 Beta (FIS-P5/P6): colunas `fonte`, `dispositivo`, `consultada_em`, `origem` e `inicio_informado` em `regra_st`; a fonte carimbada só nas 4 regras de SP iguais às da 0002 (fora do log da troca) | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só aditiva |
| 0033 | `0033_nota_fiscal.sql` | etapa 3 da 0.9.19 Beta (FIS-P1/P2): as tabelas `nota_fiscal` e `nota_fiscal_evento` (só deste computador), com o número único por ambiente, modelo e série | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só aditiva |
| 0034 | `0034_raiz_no_circulo.sql` | etapa 4 da 0.9.19 Beta (R8-N8): a visão `produto_raiz` sai e entra a `peca_raiz`, que segue `estoque::raiz` passo a passo (círculo e mais de 64 passos). Nome novo porque uma visão nunca é recriada com o mesmo nome (§6, itens 2 e 3). Um banco de teste na estrutura 34 feito por uma build entre `56f9613` e `7e6bbd0` (com a visão antiga) é recusado como "outra linha": recria-se; não há banco assim publicado | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Só troca uma visão: nenhuma tabela, nenhum registro |
| 0035 | `0035_beta_chave_da_loja.sql` | **a primeira estrutura da 0.9.19 Beta** (010, doc 23 v15, segurança descentralizada): `loja_raiz`, `conta_evento`, `caixa_aprovacao`, `caixa_retirada`, `caixa_retirada_chave` e a coluna `p4_convite.autorizacao`. Só aditiva: `caixa_aprovado` e `caixa_retirado` (0026) ficam, vazias e sem uso numa loja da Beta. Completada no lugar durante a fase B, antes de qualquer publicação; desde a dev.2 nada muda nela: um complemento vira a 0037 | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Tabelas locais (viajam pelo canal do protocolo 4) |
| 0036 | `0036_beta_livres.sql` | **a fase A da Beta** (010, T020; desenho A §10.3 e §10.4): a `loja_livres` (`resumo`, `conta`, `geracao`, `json`), com o item `livres` escolhido do registro plano (as ações que o operador faz sem a senha do gerente, assinadas pela loja e pela conta do gerente que salvou). Só aditiva. A `config.gerente_livres` deixa de ser lida na Beta e é descartada na chegada. Os gatilhos de só-acréscimo são criados pelo programa, como na 0035 | **publicada** na `v0.9.19-dev.2` (a dev.2 termina na estrutura 36); conteúdo fixo. Tabela local (viaja pelo canal do protocolo 4) |
| 0037 | `0037_estrutura_0920.sql` | **a estrutura da 0.9.20 Beta** (016, pedidos do proprietário de 09/12; uma subida só, 36 → 37): a `produto_apagado` (`produto_id`, `em`, `por`) da T075, a marca da peça apagada que já tem história (ela fica no banco e some das listas, buscas e escolhas). E a `caixa_fechamento_venda` (`sessao_id`, `venda_id`) da T076 (o caixa da loja toda): as vendas que já estavam no computador quando o caixa fechou nele, para a que chegar depois aparecer como "chegou depois"; local, não viaja. Só aditiva | **em desenvolvimento** (não publicada): o conteúdo ainda pode mudar até a primeira publicação da 0.9.20. Viaja (como a `produto_juncao`) |
| 0038 | `0038_pendencias_e_recuperacao.sql` | 0.9.20 Beta (016, item 1, T030, decisão D3): as pendências da importação de XML resolvidas em lote, com Desfazer. **Recria** a `xml_pendencia_identificacao` (primeira linha `sem_chaves_estrangeiras`), porque o CHECK da `situacao` passa a aceitar `'descartada'`: as 39 colunas de antes, na mesma ordem e com os mesmos valores, e no fim as novas `resolvido_por`, `dispositivo`, `lote_id`, `acao_resolucao` e `motivo_descarte` (vazias); os dois índices da 0024 com o mesmo nome e a mesma definição. Cria a `xml_lote` (o lote: tipo, quem, onde, quando, feito ou desfeito, visto e o "antes") e a `xml_lote_item` (um item por pendência). Teste: `banco::testes::n37_migracao_das_pendencias_xml_refaz_a_tabela_sem_perder_nada` (N-37, 1.000 pendências) | **em desenvolvimento** (não publicada). Tudo local (não viaja, I-8) |
| 0039 | `0039_indice_pendencias_resolvidas.sql` | 0.9.20 Beta (016, T035, D11): só o índice `xml_pendencia_resolvida` (fornecedor, situação, código e descrição compactos) das pendências resolvidas. Não muda nenhum dado | **em desenvolvimento** (não publicada). Local |
| 0040 | `0040_rascunho_concluido.sql` | 0.9.20 Beta (016, T092; análise 37, achado 1): `concluida_resumo` (texto, vazio) e `concluida_resultado` (texto, NULL) na `trabalho`. Na mesma transação da operação, o rascunho com a mesma chave recebe o resumo e a resposta da primeira vez, e o outro computador da loja reconhece a operação já concluída. Teste: `rascunhos_na_troca::t092_venda_concluida_em_a_nao_se_repete_em_b` | **em desenvolvimento** (não publicada). As duas colunas viajam com o rascunho |
| 0041 | 0041_corretor.sql | Vocabulário e preferências | Em desenvolvimento |
| 0042 | 0042_linhagem.sql | Vínculos entre versões, hashes e marca de conferência viajam. editado_fora é local. | Aditiva |
| 0043 | 0043_sem_efeito.sql | A coluna local `operacao_feita.sem_efeito` identifica a ficha de peça ou de pessoa, ou a OS, salva sem mudança e sem rascunho. | Aditiva |
| 0044 | `0044_precos_e_tabelas.sql` | 0.9.20 Beta (peças e preços; decisão do proprietário de 20/12/2026): o lucro sugerido das tabelas vale para as peças e os serviços já cadastrados e para os novos, menos os de preço mudado à mão. **Recria** a `produto_preco` (primeira linha `sem_chaves_estrangeiras`), porque o `preco` passa a aceitar ficar vazio (sem preço nesta tabela), e acrescenta `protegido` (preço ou lucro mudado à mão) e `geracao` (sobe quando o gerente religa o acompanhamento). Os valores de antes ficam iguais; acompanha as tabelas só a peça em que todo lucro gravado é o sugerido (na dúvida, fica protegida). A `tabela_preco` ganha `lucro_servico`, vazio. Teste: `banco::testes::migracao_0044_conserva_os_precos_e_protege_na_duvida` | **em desenvolvimento** (não publicada). As colunas novas viajam |
| 0045 | 0045_lembranca_da_tela.sql | 024 T002: a tabela `lembranca_tela` (a busca, a vista e os filtros de cada tela, por computador e pessoa). | Aditiva; local, não viaja |
| 0046 | `0046_precos_na_troca.sql` | 0.9.20 Beta (peças e preços, etapa B): a `alteracao` ganha `precedencia` (qual versão do preço de uma peça vale mais: `geracao * 2 + protegido`, nunca menor do que a da versão anterior; 0 nas outras tabelas), `grupo_posicao` e `grupo_total` (a mudança de preços que os outros caixas só aplicam inteira). **Recria** a `sync_pendencia` (primeira linha `sem_chaves_estrangeiras`), porque o `estado` passa a aceitar `esperando`, e acrescenta as três colunas e o `esquema` em que a alteração chegou. O que já estava guardado fica igual, com `esquema` 0: ao abrir, o Rustinho pede de novo aos outros caixas, porque a cópia de antes não tem as colunas novas. A partir dela, a troca de dados só acontece entre computadores com a mesma estrutura do banco. Teste: `troca::sync::testes_precos_na_troca`. | Recria uma tabela, sem perder linhas |
| 0047 | 0047_avisos_e_rascunhos.sql | 024 T004 e T005: `aviso_dispensado` (o aviso que cada pessoa dispensou, por computador, com a ocorrência, o grau e a hora) e `trabalho_motivo` (o motivo do descarte escrito e ainda não confirmado, preso ao rascunho e a quem escreveu; sai junto com o rascunho por um gatilho do `sync::criar_gatilhos`, sem chave estrangeira, porque a troca grava com elas desligadas). Os caixas que já tinham entrado na loja contam como vistos. Teste: `nucleo/tests/avisos_024_t004.rs` e `rascunhos_024_t005.rs` | **em desenvolvimento** (não publicada). Aditiva; locais, não viajam |
| 0048 | `0048_uso_das_contas.sql` | 0.9.20: o operador que fica 180 dias sem usar o Rustinho em nenhum caixa sai da loja, com 15 dias de aviso ao gerente. Cria a `conta_uso` (`usuario_id`, `tipo`, `dia`, `conhecido`), só de acréscimo, com no máximo um registro de uso por conta e por dia: `inicio`, `uso`, `manter`, `aviso`, `saida` e `desfeito` (o aviso ou a saída com a data além de amanhã, de um relógio adiantado, que nunca mais vale, nem quando a data chegar). O `usuario.ultimo_acesso` continua só deste computador. Cada cadastro que já existe ganha um `inicio` com a data da atualização, e nunca de antes. O `visto_em` da `conta_uso` (carimbo do futuro) e o `relogio_ms` da `sync_par` (diferença do relógio do outro caixa) são locais. Testes: `servico/testes_contas_paradas.rs` e `banco::testes::a_0048_comeca_a_contar_no_dia_da_atualizacao` | **em desenvolvimento** (não publicada). Aditiva; a `conta_uso` viaja, menos o `visto_em` |
| 0049 | `0049_devolucao_cheques.sql` | 0.9.20 · DIN-01 e DAD-10 · liga o cheque entregue ao cliente à devolução e guarda o total e a parcela da diferença. Cria o índice `auditoria_recentes` por data e identificador para o histórico geral. Preserva os registros antigos. | **aguardando revisão** · numeração provisória |
| 0050 | `0050_senha_usuario.sql` | 0.9.20 · Guarda quando a senha do caixa foi definida. Na atualização, usa a primeira ocorrência disponível do mesmo resumo no histórico. Na falta dela usa a data de criação da ficha. A recuperação de acesso mantém o identificador da pessoa. | **aguardando revisão** · numeração provisória |
| 0051 | `0051_nomes_usuario.sql` | 0.9.20 · Guarda o nome original de homônimos numerados após a sincronização. Um terceiro cadastro pode chegar mais tarde e ter sido criado antes. | **aguardando revisão** · numeração provisória |
| 0052 | `0052_vinculo_usuario.sql` | 0.9.20 · Liga os cadastros reunidos ao cadastro que ficou, conforme o registro de contas. | **aguardando revisão** · numeração provisória |
| 0053 | `0053_entregas.sql` | 0.9.20 · Registra a parte da ordem ou da encomenda que cada venda atendeu. | **aguardando revisão** · numeração provisória |
| 0054 | `0054_repasse.sql` | 0.9.20 · Liga o repasse do cheque aos pagamentos e ao crédito usado com o fornecedor. | **aguardando revisão** · numeração provisória |
| 0055 | `0055_conferencias.sql` | 0.9.20 · Guarda a pendência inicial da compra e as informações para conferir contagens, cheques e entregas após a troca entre caixas. | **aguardando revisão** · numeração provisória |
| 0056 | `0056_laya.sql` | 0.9.20-dev.4 · 025 · Guarda, só neste computador, as palavras procuradas e a peça escolhida, para o Laya pôr essa peça na frente da próxima vez. | **aguardando revisão** |
| 0057 | `0057_taxa_usuario.sql` | 0.9.20-dev.4 · Guarda o instante em que a taxa de comissão da pessoa foi escolhida pela última vez. Com cadastros reunidos, vale a taxa escolhida por último. | **aguardando revisão** |

Os vínculos e a conclusão principal de cada trabalho ficam por tempo indeterminado.
As chaves alternativas e as operações sem trabalho conservam só a identificação do
documento no resultado. Sem documento histórico, conservam null. A limpeza local
de operacao_feita continua aos 30 dias. O prazo de retorno de um caixa é desconhecido.
A atualização não reconstrói retratos que já desapareceram antes da 0042.

Um número publicado **nunca muda de conteúdo**. As 0029 a 0036, publicadas na `v0.9.19-dev.2`, estão presas pelas
somas SHA-256 da etiqueta no teste `banco::testes::t023_as_migracoes_publicadas_na_dev2_nao_mudam`.

**As estruturas da Beta são a 35 (a fase B) e a 36 (a fase A).** Uma loja da 35 com dados sobe para a 36 sem mudar o que
existia, e uma cópia feita na 35 restaura num computador da 36 (a `loja_livres` nasce vazia: nenhuma ação livre até um
gerente salvar; `backup::testes::t020_a_0036_e_a_copia_da_estrutura_35`). A recusa "antes da Beta" olhava
então só as estruturas de 1 a 34 (hoje, de 1 a 43: veja abaixo).

**A Beta não converte lojas antigas (M-30).** `banco::PRIMEIRA_ESTRUTURA_DA_BETA` = 44 (era 35 até a 0.9.20-dev.2;
decisão do proprietário de 19/12/2026: enquanto o Rustinho é experimental, os bancos antigos não são convertidos, e num
banco anterior à 0044 não dá para saber quais preços foram mudados à mão): ao abrir, **antes de qualquer
migração**, um banco de estrutura 1 a 43 **com dados** (alguma linha em `usuario`; se a `usuario` não puder ser lida,
conta como "com dados") é recusado com o erro de validação de campo `antes_da_beta` e o texto
`banco::TEXTO_ANTES_DA_BETA`, sem gravar nada. Sem dados (um banco novo da Beta interrompido na primeira abertura), ele
continua migrando. Uma cópia de segurança com um banco assim dentro tem o texto próprio
(`backup::TEXTO_COPIA_ANTES_DA_BETA`). Essa recusa vem antes da de "outra linha" (§4). Os testes da maquinaria de
estruturas antigas (migração, modo seguro, restauração) continuam, sob a guarda só de teste
`banco::estruturas_antigas_neste_teste()`; os testes da recusa usam o caminho de produção.

## 3. A linha paralela dev.3: não é esta estrutura

A tag `v0.9.18-dev.3` (`8cb29af`) e a linha dev.3.1/dev.3.2 saem do mesmo commit (`67d006f`) e
seguem separadas. A dev.3 tem migrações próprias com números que esta linha também usa:

| Nº | Arquivo da dev.3 | O que deixa diferente da estrutura desta linha |
|---|---|---|
| 0024 | `0024_identificadores_produto.sql` | `produto_gtin` com outra definição (chave `produto_id, gtin`, sem `tipo`/`origem`); índice `produto_gtin_codigo` com outra definição; tabela `produto_fornecedor_alternativo` e índice `produto_fornecedor_alternativo_produto`; colunas `compra_item.gtin_tributavel`, `codigo_barra`, `codigo_barra_tributavel`; colunas `produto.fornecedor_principal_id` e `fornecedor_principal_codigo`; **não** tem `xml_pendencia_identificacao` |
| 0025 | `0025_cancelamento_idempotente.sql` | tabela `venda_cancelamento` |

O que os testes mediram em `4b253c6`, com as amostras de `nucleo/tests/amostras_dev3/`:

- um banco dev.3 na estrutura 24 é **aceito** como a 24 desta linha, e o arquivo é alterado;
- um banco dev.3 na estrutura 25 é recusado só pelo número, como "versão mais nova";
- com **qualquer** 0025 desta linha, o mesmo banco dev.3/25 passa a ser **aceito** e alterado
  (verificado numa cópia descartável com uma 0025 de teste).

Nenhum banco da linha dev.3 com dados de loja foi encontrado (investigação de 10/11:
`_reversa_sdd/auditoria_dev33/investigacao_dev3/`). O número sozinho não protege. Quem protege é a
regra do §4.

## 4. Regra de linhagem (DP-50)

1. **Estrutura esperada para cada número**, gerada das próprias migrações: aplicar os `.sql`
   0001..N em ordem num banco vazio, como `aplicar_migracao` (é o que
   `nucleo/tests/migracoes_linhagem.rs` faz em `estrutura_esperada`). Entram tabelas, índices e
   visões, com a definição de `sqlite_master`. Os gatilhos ficam de fora, porque o programa os cria
   ao abrir.
2. **Antes de qualquer migração e de qualquer gravação**, comparar a estrutura real do banco com a
   esperada para o `user_version` dele.
3. **Divergiu: recusar sem gravar.** O SHA-256 do arquivo tem de ficar igual. A mensagem diz que o
   banco é de outra linha de versões ou de estrutura desconhecida (não "versão mais nova"), e o
   diagnóstico registra a recusa.
4. Hoje, para abrir e migrar um banco existente, a estrutura precisa corresponder à versão reconhecida.
   Nas estruturas 1 a 34, a Beta exige também que a tabela `usuario` esteja legível e vazia (§2).
   Se houver usuários ou a leitura falhar, a Beta recusa a abertura antes de migrar e preserva o arquivo `.db` intacto.

**Situação: implementada no passo 2.4** (`estrutura::conferir_linhagem`, chamada no começo de
`Banco::abrir`):
- a conferência abre o arquivo **só para leitura**, antes da cópia, da migração e até do diário WAL;
- ela compara a **forma** da estrutura, pelo conteúdo, não o texto do `CREATE` de `sqlite_master`,
  que versões diferentes do SQLite reescrevem. A forma é: as colunas de cada tabela (nome, tipo, não
  nulo, posição na chave), as colunas e a unicidade de cada índice, e as visões. Assim um banco
  legítimo, atualizado ao longo do tempo por Rustinhos antigos, não é recusado por diferença de
  texto;
- **conferido no passo 2.4**:
  - as migrações de todas as versões desta linha que estão no repositório (v0.9.1, v0.9.14, a base
    0.9.17, `main`, dev, dev.2, dev.3.1, dev.3.2) deixam exatamente a forma esperada de hoje;
  - a linha dev.3 não deixa;
- número maior que o desta versão: se o banco tem tudo o que esta versão conhece, igual, é "versão
  mais nova" (desta linha); senão, é de outra linha;
- a mensagem da recusa é `banco::TEXTO_OUTRA_LINHA`, e o registro técnico anota as diferenças;
- **a primeira 0025 desta linha pode entrar** (a 2.4 está feita).

## 5. Ordem prevista das migrações da dev.3.3 (DP-47 revista)

A reserva de 05/11 é substituída: ela previa uma 0024 para os caixas aprovados (`frente-p4`), mas a
0024 já foi publicada com os GTINs. A numeração continua da 0025, na ordem em que cada migração
**entra** na branch. O número só fica definitivo ao entrar, e então este documento é atualizado.

| Conteúdo | Passo | Observação |
|---|---|---|
| M-A: pendências: tipo de resolução, motivo, quem resolveu ou descartou, chaves de NF-e | 4.5 | só colunas novas; depois da 2.4 |
| M-B: decisão de identificação por chave natural | 5.3 | conforme DP-41/42 |
| M-C: caixas aprovados e retirados (era a 0024 da `frente-p4`) | 5.5 | **publicada** como `0026_caixas_aprovados.sql` (no ramo `prod-p4` e na integração era a 0025; renumerada porque a 0025 da 7.5 entrou antes); a parte da identidade (I3) e dos convites entrou na `0029` (0.9.19-dev.2) |
| M-D: demais registros do protocolo 4 e da recuperação, se precisarem de banco | 5.5 | conforme DP-44 |
| M-E: índices de desempenho (inclui o composto da 0006, com nome novo) e o nome sem acento gravado | 7.5 | **publicada** como `0025_indices_e_busca_normalizada.sql` |
| M-F: nome e código gravados no item da OS, se o item não os tiver | 6.5 | só se preciso |

O número sai **no commit**, como o próximo livre (MIG-1 (a), `PLANO_MIGRACOES.md`): a tabela é de
conteúdos, não de números. Dois ramos com o mesmo número novo: quem entra depois renumera (nome do
arquivo, linha em `MIGRACOES`, bloco em `conferir_estrutura`, sentinela e o teste da migração),
antes da publicação. A M-C e a M-E foram preparadas, cada uma, como 0025; na ordem de incorporação
(folha de decisões v3, C-4) a 7.5 entrou primeiro e ficou com a 0025, e a 5.5 foi renumerada para a
0026 (na integração de ensaio, `prod-integ`, 13/11, a ordem tinha sido a inversa).

Na 0.9.20, a 0043 vem após a 0042 e não altera a versão do protocolo de troca. A 0044 vem após a 0043, e a 0046 após a 0045. A 0046 também não altera a versão do protocolo, mas os
caixas da loja só trocam dados quando todos têm a mesma estrutura do banco (cada um diz em qual falta atualizar). A 0048 também não
altera a versão do protocolo: um caixa que ainda não atualizou não conhece a `conta_uso`, não a apaga e não troca até atualizar.

As migrações 0049 a 0055 desta frente vêm depois da 0048. Compatibilizar a numeração com as demais frentes antes da integração. A troca continua exigindo estruturas iguais.

## 6. Checklist de uma migração nova

1. Próximo número, sem buraco nem repetição: arquivo `NNNN_assunto.sql`, no fim de `MIGRACOES`.
2. **Só aditiva:** colunas, tabelas e índices novos. Recriar tabela só com a primeira linha
   `-- rustinho: sem_chaves_estrangeiras`. Exceção: uma **visão** (que não guarda dados) pode sair e dar lugar a
   outra com nome novo, como na 0034 (item 3).
3. **Nunca reaproveitar nome de índice nem de visão.** Não vale apagar e criar de novo com outra definição: dê
   outro nome (o teste `nenhuma_migracao_reaproveita_nome` vale para todo objeto que não é tabela). E nunca `CREATE INDEX IF NOT EXISTS` com um nome que já existe: o SQLite não faz
   nada e não avisa (foi assim que o índice composto do estoque da 0006 nunca existiu, B01/B02).
4. **Nunca usar nome da linha dev.3:** `produto_fornecedor_alternativo`,
   `produto_fornecedor_alternativo_produto`, `venda_cancelamento` (e qualquer objeto das amostras
   dev.3).
5. Bloco em `estrutura::conferir_estrutura` para o que a migração deixa.
6. Teste "não muda o que existia" (dados e contagens iguais) e teste de restaurar um backup antigo.
7. Sentinela: `assert_eq!(MIGRACOES.len(), N)` no teste do `banco.rs`.
8. Atualizar este documento: §2 (publicadas) e §5 (ordem prevista).
9. Rodar `cargo test -p rustinho-nucleo --test migracoes_linhagem`. A numeração e os itens 3 e 4
   são conferidos automaticamente (`numeracao_das_migracoes_continua_e_igual_a_lista_do_banco`,
   `nenhuma_migracao_reaproveita_nome`, `b02_nenhum_indice_if_not_exists_ignorado`).
10. Testar só com bancos sintéticos ou com as amostras. **Nunca migrar banco real para testar.**

## 7. Testes

`nucleo/tests/migracoes_linhagem.rs`:

| Teste | Tipo | O que garante |
|---|---|---|
| `estrutura_esperada_e_a_do_programa` | trava | a estrutura gerada dos `.sql` é a que o programa deixa num banco novo; nenhuma migração cria gatilho, além dos dois da 0055, iguais aos do programa |
| `amostra_dev32_e_a_estrutura_24_desta_linha` | trava | a amostra dev.3.2/24 bate com a 24 gerada |
| `amostras_dev3_nao_sao_a_estrutura_desta_linha` | trava | as amostras dev.3/24 e dev.3/25 diferem nos pontos do §3 |
| `banco_dev32_estrutura24_abre_normalmente` | trava | sob a guarda de teste, abre (e atualiza) sem perder dados (a maquinaria da migração) |
| `beta_recusa_o_banco_real_da_dev32_sem_mexer_nele` | trava (010) | pelo caminho de produção, a amostra real com dados é recusada "antes da Beta", e o arquivo fica igual |
| `banco_na_estrutura_23_atualiza_para_a_atual` | trava | 0.9.15 a 0.9.17 atualizam |
| `numeracao_das_migracoes_continua_e_igual_a_lista_do_banco` | trava | §6, item 1; a 0024 é a desta linha |
| `nenhuma_migracao_reaproveita_nome` | trava | §6, itens 3 e 4 |
| `b02_nenhum_indice_if_not_exists_ignorado` | trava (passo 7.5) | §6, item 3: nenhum `IF NOT EXISTS` ignorado; o único da história (0006) tem o índice que o corrige |
| `b02_a_trava_pega_um_if_not_exists_ignorado` | trava (passo 7.5) | a trava acima acusa um caso de exemplo |
| `b01_indice_composto_do_estoque_com_nome_novo` | trava (passo 7.5) | o índice `(produto_id, tipo, criado_em)` existe num banco novo e num atualizado |
| `b01_parados_usa_o_indice_composto` | trava (passo 7.5) | o plano da conta dos parados usa o índice |
| `banco::testes::m25_nao_muda_o_que_existia` | trava (passo 7.5) | §6, item 6: a 24 → 25 não muda as tabelas da loja nem grava no log da troca; o nome sem acento fica preenchido |
| `banco::testes::m25_backup_da_estrutura_24_restaura_e_atualiza` | trava (passo 7.5) | §6, item 6: backup da estrutura 24 restaura e atualiza |
| `banco_dev3_estrutura24_e_recusado_sem_gravar` | trava (era caracterização até a 2.4) | §4 |
| `banco_dev3_estrutura25_e_recusado_como_outra_linha` | trava (era caracterização até a 2.4) | §4 |
| `banco_de_estrutura_desconhecida_e_recusado_sem_gravar` | trava (era caracterização até a 2.4) | §4 |
| `banco::testes::n01_todas_as_estruturas_desta_linha_passam` | trava | §4, item 4: nenhuma estrutura desta linha (1 a N) é recusada |
| `banco::testes::n01_banco_de_um_rustinho_mais_novo_desta_linha` | trava | número maior, com tudo igual: "versão mais nova" |

As amostras ficam em `nucleo/tests/amostras_dev3/`. Veja o LEIA-ME de lá: origem, cópias limpas e
SHA-256.
