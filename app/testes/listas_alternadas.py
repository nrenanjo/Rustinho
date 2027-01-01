#!/usr/bin/env python3
"""Verificação estática das linhas alternadas (0.9.18, V-6 / critério A9).

Percorre todas as telas e componentes (`app/qml`) e acha cada delegado de
ListView e Repeater, inclusive os implícitos. Cada uma está classificada abaixo:

  - LISTA: uma linha por registro. O delegado ou seu componente alterna
    o fundo por índice com LinhaBase, Tema.zebra ou Tema.faixa.
  - CARTOES: cartões de registros que alternam com Tema.cartaoAlternado.
  - LISTA_CARTAO: lista de registros dentro do cartão rosa de cores fixas
    (iguais nos três temas): alterna com o `fixaQuadroFundo` do cartão.
  - FORA: não é lista de registros (menu suspenso, sugestões de busca,
    botões e pílulas de escolha, resumo chave-valor, prévia de cálculo antes
    de gravar, avisos, gráfico, prévia de impressão) ou é linha editável de
    formulário, que espera a decisão D-V5 do dono.

Falha se uma lista nova não estiver classificada, se uma classificada sumir
ou se uma LISTA perder a alternância. Não abre janela nenhuma.

    python3 app/testes/listas_alternadas.py
"""

import os
import re
import sys

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
QML = os.path.join(RAIZ, "app", "qml")

# Linhas editáveis de formulário: esperam a decisão D-V5 (alternam ou não).
D_V5 = "linha editável de formulário: espera a decisão D-V5"
MENU = "menu suspenso / sugestões da busca (fora pela especificação V-6)"
ESCOLHA = "botões ou pílulas de escolha, não registros"
RESUMO = "resumo chave-valor ou totais, não lista de registros"
PREVIA = "prévia de cálculo antes de gravar, não registros"
AVISOS = "avisos e mensagens"

# (arquivo, começo da expressão do model): (classe, o quê)
CLASSES = {
    ("Aparencia.qml", "6"): ("FORA", "amostra das cores"),
    ("CabecalhoLista.qml", "cabecalho.colunasDaLista"): ("FORA", "títulos de colunas"),
    ("Guia.qml", "Math.max(5, (2 * guia.luzes.length"): ("FORA", "fundo do destaque"),
    ("Guia.qml", "guia.pedacosLuz.length"): ("FORA", "partes do destaque"),
    ("Guia.qml", "pedaco.visible ? guia.aneisLuz"): ("FORA", "anéis do destaque"),
    ("Guia.qml", "guia.luzes.length"): ("FORA", "luzes do destaque"),
    ("LuzDosAvisos.qml", "[{ lado: 26"): ("FORA", "luz"),
    ("PilulaDoAviso.qml", "3"): ("FORA", "sombra"),
    ("LinhaImportar.qml", "linhaImportar._detalhes"): ("FORA", RESUMO),
    ("PagamentosRecebidos.qml", "[linha.venda, linha.item.forma"): ("FORA", "células do pagamento"),
    ("SecaoCheques.qml", "modelData.afetadas"): ("FORA", "detalhes do uso do cheque"),
    ("TelaOrdem.qml", '[ ["Veículo"'): ("FORA", RESUMO),
    ("TelaOrdens.qml", "tela.bloqueios"): ("FORA", AVISOS),
    ("TelaReceber.qml", '[ ["Total a receber"'): ("FORA", RESUMO),
    ("DetalheEncomenda.qml", '[["Cliente"'): ("FORA", RESUMO),
    ("GiroDoEstoque.qml", "secao.dados ? secao.dados.itens"): ("LISTA", "giro no computador"),
    ("LinhaAplicacao.qml", "Tema.estreito ? [leitura.nomeDaLinha]"): ("FORA", "colunas da aplicação"),
    ("LinhaFluxo.qml", "[linha.dia.barraEntrada"): ("FORA", "barras do gráfico do dia"),
    ("LinhaFornecedorPeca.qml", "linha.opcoes"): ("LISTA", "opções de fornecedor"),
    ("TelaEtiquetas.qml", '[{texto:"Usadas"'): ("FORA", "legenda da prévia de impressão"),
    ("TelaOrdem.qml", "tela.historico"): ("FORA", ESCOLHA + " (atalhos das outras ordens do carro)"),
    ("SecaoDre.qml", "secao.calculo ? [] : secao.pendencias.slice"): ("FORA", AVISOS),

    ("LinhasDaPagina.qml", "Math.ceil(lista.modelo.length"): ("FORA", "os blocos de linhas; quem alterna é o delegate de quem usa"),
    ("LinhasDaPagina.qml", "lista.modelo.slice("): ("FORA", "as linhas de um bloco; quem alterna é o delegate de quem usa"),
    ("Corretor.qml", "c.lista"): ("FORA", MENU + " (sugestões)"),
    ("SecaoCorretor.qml", "secao.dados ? secao.dados.aprendidas"): ("FORA", ESCOLHA + " (esquecer palavras)"),
    ("AvisosInicio019.qml", "lista.avisos"): ("FORA", AVISOS + " (avisos do Início)"),
    ("MatrizQr.qml", "qr.escuros"): ("FORA", "módulos escuros do QR"),
    # 023: o que era faixa em Compras virou o conteúdo de um aviso (ListaDoConteudo, com a LinhaBase).
    ("ArquivosNaoEntraram.qml", "naoEntraram.motivos"): ("LISTA", "arquivos que não entraram, com o motivo"),
    ("ArquivosQueEsperam.qml", "espera.nomes"): ("LISTA", "arquivos que esperam a importação"),
    ("NotasDeOutroCnpj.qml", "deOutroCnpj.notas"): ("LISTA", "notas de outro CNPJ"),
    ("AjusteEstoque.qml", '["Contagem"'): ("FORA", ESCOLHA),
    ("Aparencia.qml", '[{ tema: "dely"'): ("FORA", ESCOLHA + " (os quatro temas)"),
    ("Campo.qml", "campo.filtradas"): ("FORA", MENU),
    ("MenuDaLinha.qml", "menu.acoesEmOrdem"): ("FORA", MENU + " (ações da linha, 024 T070)"),
    ("ClassificarCategorias.qml", "(janelinha.c?.categorias || []).slice().sort("): ("LISTA", "categorias da DRE"),
    ("ConferirConsulta.qml", "acesso.proteger"): ("FORA", "o que some enquanto o núcleo está ocupado (não desenha linha nenhuma)"),
    ("ConferirPrecos.qml", "conferir.previa ? conferir.previa.mudancas"): ("LISTA", "preços que mudam"),
    ("ConflitoCnpj.qml", "{ const c"): ("FORA", RESUMO + " (dados da nota)"),
    ("ConflitoCnpj.qml", "comparacao.conflito ? comparacao.conflito.itens"): ("LISTA", "itens da nota em conflito"),
    ("DetalheDre.qml", "janelinha.d ? (janelinha.d.itens"): ("LISTA", "lançamentos de uma linha da DRE"),
    ("EmissaoFiscal.qml", '["NFC-e'): ("FORA", ESCOLHA),
    ("EmissaoFiscal.qml", "emissao.passos"): ("FORA", "passos da configuração fiscal (FIS-P4)"),
    # Falta alternar: a tela Fiscal não muda na 0.9.20; fica para a 0.9.22, com a interface fiscal.
    ("EmissaoFiscal.qml", "emissao.transferencias?.series"): ("FORA", "PENDENTE da 0.9.22: séries deste computador, para transferir"),
    ("EmissaoFiscal.qml", "emissao.transferencias?.destinos"): ("FORA", ESCOLHA + " (para qual caixa a série vai)"),
    ("EmissaoFiscal.qml", "!painelDescoberta.d ? [] : ["): ("FORA", RESUMO + " (dados achados nas notas, T010b)"),
    ("EmissaoFiscal.qml", "painelDescoberta.d ? painelDescoberta.d.series"): ("FORA", RESUMO + " (séries achadas, T010b)"),
    ("EmissaoFiscal.qml", "painelDescoberta.d ? painelDescoberta.d.candidatos"): ("FORA", ESCOLHA + " (qual CNPJ é o da loja, R1 C-M8)"),
    ("SecaoNotasFiscais.qml", "secao.indicadores"): ("FORA", ESCOLHA + " (indicadores que filtram, FIS-P1)"),
    ("SecaoNotasFiscais.qml", "secao.painel ? secao.painel.notas"): ("LISTA", "notas fiscais emitidas (FIS-P1)"),
    ("SecaoNotasFiscais.qml", "secao.detalhe ? secao.detalhe.eventos"): ("LISTA", "histórico da nota (FIS-P2)"),
    ("SecaoNotasFiscais.qml", "secao.troca ? secao.troca.impedimentos"): ("FORA", AVISOS + " (impedimentos da troca, FIS-P3)"),
    ("EscolherPeca.qml", "janela.itens"): ("LISTA", "peças (LinhaPeca)"),
    # 0.9.18: as unidades em três grupos (1ª linha, 2ª linha, as demais),
    # cada grupo uma grade de botões de escolha.
    ("EscolherUnidade.qml", "[escolher.linha1"): ("FORA", ESCOLHA + " (os grupos de unidades)"),
    ("EscolherUnidade.qml", "grade.modelData"): ("FORA", ESCOLHA),
    # 016 (T075): a unidade que fica no lugar da que vai ser apagada, e o componente de escolha em cartões.
    ("EscolherUnidade.qml", "apagarUnidade.outras"): ("FORA", ESCOLHA + " (a unidade substituta)"),
    ("EscolherOpcao.qml", "escolha.opcoes"): ("FORA", ESCOLHA),
    ("Etapas.qml", "etapas.modelo"): ("FORA", ESCOLHA + " (etapas da ordem)"),
    ("GraficoBarras.qml", "grafico.barras"): ("FORA", "gráfico"),
    ("ImportarCadastros.qml", "painel.linhas"): ("LISTA", "o que a importação traz (LinhaImportar)"),
    ("ImportarCadastros.qml", "painel.previa ? painel.previa.avisos"): ("FORA", AVISOS),
    ("MetasDre.qml", "janelinha.metas"): ("CARTOES", "metas"),
    ("Notificacao.qml", "(raiz.aviso.detalhes"): ("FORA", RESUMO + " (detalhes da notificação)"),
    ("PainelCheques.qml", "painel.calc ? painel.calc.cheques"): ("FORA", PREVIA + " (cheques da conta, em linha)"),
    ("PendenciasDaImportacao.qml", "aba.linhas"): ("LISTA", "itens que precisam de identificação (LinhaPendencia)"),
    ("PendenciasDaImportacao.qml", "aba.aberta ? aba.aberta.candidatos"): ("LISTA", "peças candidatas (LinhaCandidata)"),
    ("Pilulas.qml", "pilulas.modelo"): ("FORA", ESCOLHA),
    ("LinhaItemCompra.qml", "linha.botoesDecisao"): ("FORA", ESCOLHA + " (botões da decisão do item da compra, PEND-17)"),
    ("SecaoBackup.qml", "!secao.b ? [] : ["): ("FORA", RESUMO + " (situação do backup)"),
    ("SecaoBackup.qml", "!secao.todas ? []"): ("LISTA", "backups guardados"),
    ("SecaoCheques.qml", "secao.painel ? secao.painel.cheques"): ("LISTA", "cheques"),
    ("SecaoCheques.qml", "conferencia.usos"): ("LISTA", "usos do mesmo cheque, para escolher o que fica"),
    ("SecaoCheques.qml", "repasse.parcelas"): ("LISTA", "contas para quitar com cheque de cliente"),
    ("PainelDePessoas.qml", "painel.dados ? painel.dados.itens"): ("LISTA", "clientes e fornecedores (indicadores)"),
    ("SecaoComissoes.qml", "secao.dados ? secao.dados.vendedores"): ("LISTA", "comissões por vendedor"),
    ("SecaoComissoes.qml", "secao.dados ? secao.dados.fechamentos"): ("LISTA", "fechamentos de comissão"),
    ("SecaoComprar.qml", "secao.linhas"): ("LISTA", "peças a comprar e encomendas"),
    ("SecaoContas.qml", "secao.contas"): ("LISTA", "contas (dinheiro e banco)"),
    ("SecaoContas.qml", "secao.extrato ? secao.extrato.linhas"): ("LISTA", "extrato da conta"),
    ("SecaoDre.qml", "secao.calculo ? secao.d?.linhas"): ("LISTA", "linhas da DRE"),
    ("SecaoDre.qml", "secao.pendencias"): ("FORA", AVISOS + " (pendências da DRE)"),
    ("SecaoDre.qml", "secao.d?.variacoes"): ("LISTA", "variação dos indicadores"),
    ("SecaoDre.qml", "!c ? [] : ["): ("FORA", RESUMO),
    ("SecaoDre.qml", "secao.d?.avisos"): ("FORA", AVISOS),
    ("SecaoDre.qml", "secao.serie.slice().reverse()"): ("LISTA", "meses (série)"),
    ("SecaoDre.qml", "secao.desp?.categorias"): ("LISTA", "despesas por categoria (LinhaRanking)"),
    ("SecaoEncomendas.qml", "secao.painel ? secao.painel.encomendas"): ("LISTA", "encomendas"),
    ("SecaoEncomendas.qml", "nova_.achados"): ("FORA", MENU),
    ("SecaoFluxo.qml", "secao.fluxo ? secao.fluxo.realizado"): ("LISTA", "fluxo realizado (LinhaFluxo)"),
    ("SecaoFluxo.qml", "secao.fluxo ? secao.fluxo.previsto"): ("LISTA", "fluxo previsto (LinhaFluxo)"),
    ("DevolucoesRanking.qml", "bloco.devolucoes"): ("LISTA", "devoluções no Painel e na DRE"),
    ("SecaoIndicadores.qml", '[ {'): ("FORA", "cartões dos rankings (cada um é um painel)"),
    ("RankingPainel.qml", ""): ("LISTA", "rankings de peças, formas e pagamentos (LinhaRanking)"),
    ("SecaoIndicadores.qml", "secao.r?.vendedores"): ("LISTA", "vendedores"),
    ("SecaoIndicadores.qml", "v.valores"): ("FORA", "células de uma linha (a linha alterna)"),
    ("SecaoPagar.qml", "secao.painel ? secao.painel.parcelas"): ("LISTA", "contas a pagar (LinhaContaPagar)"),
    ("SecaoPagar.qml", "secao.creditos"): ("LISTA", "créditos com fornecedores"),
    ("SecaoPagar.qml", "lancamento.fornecedor ? [] : lancamento.achados"): ("FORA", MENU),
    ("SecaoPagar.qml", "lancamento.previa"): ("FORA", PREVIA),
    ("SecaoPagar.qml", "secao.opcoes.formas"): ("FORA", ESCOLHA),
    # B7 da R1 da 008: as cópias para escolher na primeira tela (até 5 botões), não registros.
    ("SecaoPagar.qml", "ficha.dados ? ficha.dados.pagamentos"): ("LISTA", "pagamentos de uma conta"),
    ("SecaoPagar.qml", "categorias.itens"): ("FORA", D_V5 + " (categorias)"),
    ("SecaoParados.qml", "secao.dados ? secao.dados.itens"): ("LISTA", "peças paradas"),
    ("SecaoResumo.qml", "secao.vista === \"evolucao\" ? secao.dre?.avisos"): ("FORA", AVISOS),
    ("SecaoResumo.qml", "secao.r ? ["): ("LISTA", "resumo das contas"),
    ("SecaoResumo.qml", "secao.r?.vendedores"): ("CARTOES", "vendedores do resumo"),
    ("SecaoVendidos.qml", "secao.dados ? secao.dados.itens"): ("LISTA", "peças vendidas"),
    ("Selecao.qml", ""): ("FORA", MENU),
    ("CaixaResumo.qml", "coluna.esquerda ? coluna.usuarios"): ("FORA", RESUMO + " (por pessoa)"),
    ("CaixaResumo.qml", "coluna.esquerda ? [] : coluna.formas"): ("FORA", RESUMO),
    ("CaixaResumo.qml", "coluna.esquerda ? [] : coluna.recebidos"): ("FORA", RESUMO),
    ("CaixaResumo.qml", "coluna.esquerda ? [] : coluna.movimentos"): ("LISTA", "sangrias e suprimentos"),
    ("CaixasAnteriores.qml", "quadro.breve ? quadro.sessoes"): ("LISTA", "caixas anteriores"),
    ("VendasDoCaixa.qml", "quadro.registros"): ("LISTA", "vendas do caixa"),
    ("ComissaoConfiguracoes.qml", "aba.itens"): ("LISTA", "comissão por venda e item"),
    ("ComissaoConfiguracoes.qml", "abrirHistorico.mostrar"): ("LISTA", "fechamentos da pessoa selecionada"),
    ("TelaCompra.qml", "tela.rascunho ? (tela.compra.semVencimento"): ("FORA", D_V5 + " (campos de vencimento)"),
    ("TelaCompra.qml", "tela.compra ? tela.compra.itens"): ("LISTA", "itens da compra"),
    ("TelaCompra.qml", "tela.compra?.fornecedoresPossiveis"): ("FORA", "opções da pergunta no abismo"),
    ("TelaCompra.qml", "tela.compra?.historico"): ("LISTA", "histórico da compra"),
    ("TelaCompra.qml", "tela.compra ? tela.compra.duplicatas"): ("LISTA", "duplicatas da nota"),
    ("TelaCompra.qml", "tela.compra ? ["): ("FORA", RESUMO),
    ("TelaCompras.qml", "tela.naoImportadas"): ("LISTA", "notas de outro CNPJ na fila"),
    ("TelaCompras.qml", "tela.itens"): ("LISTA", "compras (LinhaCompra)"),
    ("TelaConfiguracoes.qml", '["Parcela"'): ("FORA", PREVIA),
    ("TelaConfiguracoes.qml", '[ "Computadores aprovados"'): ("FORA", ESCOLHA),
    ("TelaConfiguracoes.qml", ""): ("FORA", D_V5 + " (tabelas de preço)"),
    ("TelaConfiguracoes.qml", "tela.sync ? tela.sync.pares"): ("LISTA", "caixas da rede"),
    ("TelaConfiguracoes.qml", "{ const todas = tela.sync && tela.sync.referencias"): ("LISTA", "registros incompletos"),
    # T014 (26/11/2026): listas da dev.3.3 e da 0.9.19 que ficaram sem classificação (o verificador estava fora da bateria).
    ("TelaConfiguracoes.qml", "tela.vista && tela.convitesVistos ? tela.convitesAtivos"): ("LISTA", "convites ativos do protocolo 4"),
    ("TelaConfiguracoes.qml", "linhaCaixa.modelData.identidades"): ("FORA", ESCOLHA + " (identidades de um caixa)"),
    ("TelaDuplicatas.qml", "faixaDaLista5.modelData.juncao ? faixaDaLista5.modelData.juncao.opcoes"): ("FORA", ESCOLHA + " (qual peça fica na junção, R13)"),
    ("TelaDuplicatas.qml", "faixaDaLista5.modelData.acertoOrdem"): ("FORA", ESCOLHA + " (como devolver a diferença; o registro alterna)"),
    ("TelaDuplicatas.qml", "faixaDaLista5.modelData.entradasEstorno"): ("FORA", ESCOLHA + " (qual entrada fica; o registro alterna)"),
    ("TelaDuplicatas.qml", "tela.vista ? tela.vista.juntadas"): ("LISTA", "peças juntadas (R13)"),
    ("TelaConfiguracoes.qml", "tela.caixasConhecidos"): ("LISTA", "caixas conhecidos"),
    ("TelaConfiguracoes.qml", "tela.verSimultaneidade ? tela.pendencias"): ("LISTA", "pendências da troca de dados"),
    ("TelaConfiguracoes.qml", "tela.gerente ? tela.gerente.usuarios"): ("FORA", ESCOLHA + " (caixas de marcar)"),
    ("TelaConfiguracoes.qml", "tela.gerente ? tela.gerente.acoes"): ("FORA", ESCOLHA + " (caixas de marcar)"),
    ("TelaDuplicatas.qml", "tela.passo ? (tela.passo.grupo"): ("LISTA", "duplicatas entre caixas"),
    ("TelaDuplicatas.qml", "faixaDaLista5.modelData.campos"): ("LISTA", "campos de um conflito"),
    ("TelaDuplicatas.qml", "[diferenca.modelData.nome"): ("FORA", "as três colunas de cada campo"),
    ("TelaDuplicatas.qml", "tela.vista ? tela.vista.esperando"): ("LISTA", "códigos de peça esperando"),
    ("TelaDuplicatas.qml", "tela.vista ? tela.vista.repetidos"): ("LISTA", "códigos de peça repetidos"),
    ("TelaDuplicatas.qml", "grupo.modelData.pecas"): ("LISTA", "peças de um grupo"),
    ("TelaDuplicatas.qml", "tela.vista ? tela.vista.pessoasEsperando"): ("LISTA", "códigos de pessoa esperando"),
    ("TelaDuplicatas.qml", "tela.vista ? tela.vista.pessoasRepetidas"): ("LISTA", "códigos de pessoa repetidos"),
    ("TelaDuplicatas.qml", "grupoPessoas.modelData.pessoas"): ("LISTA", "pessoas de um grupo"),
    ("TelaConfiguracoes.qml", "tela.gerentesQueAprovaram"): ("LISTA", "computadores aprovados por gerente"),
    ("TelaConfiguracoes.qml", "tela.historicoTroca ? tela.historicoTroca.caixas"): ("LISTA", "histórico da troca por caixa"),
    ("TelaConfiguracoes.qml", "tela.historicoTroca ? tela.historicoTroca.encerradas"): ("LISTA", "pendências encerradas"),
    ("TelaConfiguracoes.qml", "{ const g = tela.filtroRegistro"): ("LISTA", "auditoria: quem fez o quê"),
    ("TelaDevolucao.qml", "tela.venda ? tela.venda.itens"): ("LISTA", "itens da venda"),
    ("TelaDevolucao.qml", "tela.achados"): ("FORA", ESCOLHA + " (seleção do cliente)"),
    ("TelaDevolucao.qml", "tela.calc && tela.calc.carteira"): ("FORA", ESCOLHA + " (marcar os cheques)"),
    ("TelaDevolucao.qml", "tela.calc ? tela.calc.partes"): ("FORA", PREVIA),
    ("TelaDevolucao.qml", "tela.feita && tela.calc"): ("FORA", PREVIA),
    ("TelaEntrar.qml", "tela.usuarios"): ("PESSOAS", "usuários na entrada"),
    ("TelaEtiquetas.qml", "tela.itens"): ("LISTA", "peças das etiquetas"),
    ("TelaEtiquetas.qml", "tela.bloqueadas"): ("LISTA", "peças que não saem agora (caso 4 da navegação)"),
    ("TelaEtiquetas.qml", "tela.m ? tela.porFolha"): ("FORA", "prévia de impressão (papel branco)"),
    ("TelaEtiquetas.qml", "previa.e?.barras && tela.comBarras"): ("FORA", "prévia de impressão (papel branco)"),
    ("TelaFiscal.qml", "listaPecas.tudo ? listaPecas.pecas"): ("LISTA", "peças da conferência fiscal"),
    ("TelaFiscal.qml", "tela.ordemDasSituacoes"): ("FORA", "grupos das regras (vigentes, futuras e encerradas)"),
    ("TelaFiscal.qml", "grupoSituacao.lista"): ("REGRAS", "regras de ST do estado (FIS-P5)"),
    ("TelaInicio.qml", "avisos.reserva.itens"): ("FORA", "notificações"),
    ("Abismo.qml", "abismo.fila.itens"): ("FORA", "notificações"),
    ("DetalhesDoAviso.qml", "detalhes.aviso.detalhes || []"): ("FORA", "resumo chave-valor ou totais, não lista de registros"),
    ("JanelinhaDoConteudo.qml", "janelinha._botoes.length"): ("FORA", "botões ou pílulas de escolha, não registros"),
    # T081 F3: a lista dos rascunhos mudou do Início para a tela Rascunhos.
    ("TelaRascunhos.qml", "tela.trabalhos && tela.trabalhos.meus"): ("LISTA", "trabalhos guardados deste usuário"),
    ("TelaRascunhos.qml", "tela.trabalhos && tela.trabalhos.deOutroCaixa"): ("LISTA", "trabalhos do computador anterior"),
    ("TelaRascunhos.qml", "tela.trabalhos && tela.trabalhos.deUsuariosDesativados"): ("LISTA", "trabalhos de usuários desativados"),
    # T081: na volta de um rascunho em conflito, cada campo diferente é uma faixa com a escolha do lado (esta versão
    # ou a guardada); é formulário de escolha, não lista de registros.
    ("EscolhaDoRascunho.qml", "escolha.conflitos"): ("FORA", ESCOLHA + " (os campos em conflito de um rascunho, T081)"),
    ("TelaJuntar.qml", "tela.sync ? tela.sync.pares"): ("LISTA", "caixas achados na rede"),
    ("TelaOrcamentos.qml", "tela.itens"): ("LISTA", "orçamentos (LinhaVenda)"),
    ("TelaOrdem.qml", "tela.achados"): ("FORA", MENU),
    ("TelaOrdem.qml", "tela.ficha?.encomendasPagas"): ("FORA", ESCOLHA + " (botões para abrir cada entrega já paga)"),
    ("TelaOrdem.qml", "tela.ficha?.acertos"): ("LISTA", "diferenças devolvidas na ordem"),
    ("TelaOrdem.qml", '[["Hoje"'): ("FORA", ESCOLHA),
    ("TelaOrdem.qml", "tela.itens.length"): ("LISTA", "peças e serviços da ordem"),
    ("TelaOrdem.qml", "tela.servicosComuns"): ("FORA", ESCOLHA),
    ("TelaOrdens.qml", "tela.itens"): ("LISTA", "ordens de serviço"),
    ("TelaPeca.qml", "tela.temGrade"): ("FORA", ESCOLHA + " (grade)"),
    ("TelaPeca.qml", "aplicacoes"): ("LISTA", "aplicações em leitura"),
    ("TelaPeca.qml", "equivalentes"): ("FORA", D_V5 + " (LinhaEquivalente)"),
    ("TelaPeca.qml", "tela.precos"): ("LISTA", "preços por tabela"),
    ("TelaPeca.qml", "fornecedores"): ("LISTA", "códigos nos fornecedores"),
    ("TelaPeca.qml", "(tela.ficha?.historico || []).concat(tela.movimentos)"): ("LISTA", "histórico da peça"),
    ("TelaPecas.qml", "pecas"): ("LISTA", "peças (LinhaPeca)"),
    ("TelaPessoa.qml", "veiculos"): ("LISTA", "veículos em leitura"),
    ("TelaPessoa.qml", "tela.historicoCompleto || tela.ficha?.historico"): ("LISTA", "histórico da pessoa"),
    ("TelaPessoas.qml", "tela.itens"): ("LISTA", "pessoas (LinhaPessoa)"),
    ("TelaReceber.qml", "tela.painel ? tela.painel.clientes"): ("LISTA", "quem deve (LinhaDevedor)"),
    ("TelaReceber.qml", "tela.conta?.parcelas"): ("LISTA", "a conta: as parcelas (LinhaParcela)"),
    ("PagamentosRecebidos.qml", "quadro.conta?.recebimentos"): ("LISTA", "pagamentos do cliente"),
    ("TelaReceber.qml", "tela.formas.filter("): ("FORA", ESCOLHA),
    ("TelaReceber.qml", "pagar.calc ? pagar.calc.abates"): ("FORA", PREVIA),
    ("TelaReceber.qml", "lancar.achados"): ("FORA", MENU),
    ("TelaReceber.qml", "lancar.previa"): ("FORA", PREVIA),
    ("TelaTrocas.qml", "tela.vales"): ("LISTA", "vales-troca"),
    ("TelaTrocas.qml", "tela.feitas"): ("LISTA", "trocas feitas"),
    ("TelaUsuarios.qml", "tela.usuarios"): ("LISTA", "usuários"),
    ("PecasDaVenda.qml", "pecas.venda ? pecas.venda.itens"): ("LISTA", "itens da venda"),
    ("PecasDaVenda.qml", "pecas.compacta ? []"): ("FORA", RESUMO),
    ("ResumoDaVenda.qml", "!resumo.venda ? []"): ("FORA", RESUMO),
    ("ResumoDaVenda.qml", "resumo.venda ? resumo.venda.parcelas"): ("LISTA", "parcelas da venda"),
    ("ResumoDaVenda.qml", "resumo.venda ? resumo.venda.cheques"): ("LISTA", "cheques da venda"),
    ("TelaVender.qml", "tela.calculo ? tela.calculo.itens"): ("LISTA", "carrinho (LinhaCarrinho)"),
    ("ResultadosBalcao.qml", "painel.itens"): ("LISTA", "peças achadas na busca"),
    ("GradeInicio019.qml", ""): ("FORA", ESCOLHA + " (grade de atalhos da E1)"),
    # 016 T038: o assistente das pendências de XML.
    ("TelaPendenciasXml.qml", "() => tela.fornecedores()"): ("LISTA", "totais por fornecedor"),
    ("TelaPendenciasXml.qml", "() => tela.motivos()"): ("LISTA", "motivos das escolhas"),
    ("TelaPendenciasXml.qml", "modeloNovas"): ("LISTA", "peças novas a cadastrar"),
    ("TelaPendenciasXml.qml", "pagEsc.it ? tela.candidatas("): ("FORA", ESCOLHA + " (as peças candidatas da escolha)"),
    ("TelaPendenciasXml.qml", '[ { r: "Código de barras"'): ("FORA", RESUMO + " (o XML comparado com a peça)"),
    ("TelaPendenciasXml.qml", "pagEsc.ops"): ("FORA", ESCOLHA + " (as opções da escolha)"),
    ("TelaPendenciasXml.qml", "painelGrupo.outros.slice("): ("FORA", PREVIA + " (os iguais que vão receber a mesma escolha)"),
    ("TelaPendenciasXml.qml", "[ { n: tela.associadas"): ("FORA", RESUMO + " (os números do fim)"),
    ("TelaPendenciasXml.qml", "tela.verPrecoAberto ? tela.listaPrecoAberto"): ("FORA", ESCOLHA + " (atalhos para abrir cada peça sem preço)"),
    ("TelaPendenciasXml.qml", 'tela.loteAberto === "" ? tela.lotes'): ("LISTA", "lotes feitos e os itens de um lote"),
    ("TelaVender.qml", "tela.clientesAchados"): ("FORA", MENU),
    ("TelaVender.qml", "tela.calculo ? ["): ("FORA", RESUMO),
    ("TelaVender.qml", "tela.formas"): ("FORA", D_V5 + " (formas de pagamento)"),
    ("TelaVender.qml", "painelCred.cred ? painelCred.cred.parcelas"): ("FORA", PREVIA + " (crediário em linha)"),
    ("TelaVender.qml", "painelCred.cred ? painelCred.cred.avisos"): ("FORA", AVISOS),
}

# Classificações que valem para mais de um delegado do mesmo arquivo, de propósito.
REPETIDAS = {
    ("TelaVender.qml", "tela.formas"),  # pílulas e campos da mesma forma
    # PEND-17 (0.9.18): os mesmos botões da decisão em dois lugares (ao lado
    # do texto no computador, embaixo dele no celular); só um aparece.
    ("LinhaItemCompra.qml", "linha.botoesDecisao"),
}

# Os componentes de linha (Linha*.qml): os de lista alternam; os de formulário esperam a D-V5.
LINHAS = {
    "LinhaBase.qml": "LISTA",
    "LinhaPessoaPainel.qml": "LISTA", "LinhaImportar.qml": "LISTA",
    "LinhaCandidata.qml": "LISTA", "LinhaPendencia.qml": "LISTA",
    "LinhaCarrinho.qml": "LISTA", "LinhaCompra.qml": "LISTA", "LinhaContaPagar.qml": "LISTA",
    "LinhaDevedor.qml": "LISTA", "LinhaFluxo.qml": "LISTA", "LinhaParcela.qml": "LISTA",
    "LinhaPeca.qml": "LISTA", "LinhaPessoa.qml": "LISTA", "LinhaRanking.qml": "LISTA", "LinhaVenda.qml": "LISTA",
    "LinhaAplicacao.qml": "LISTA", "LinhaFornecedorPeca.qml": "LISTA", "LinhaEquivalente.qml": "FORA", "LinhaItemCompra.qml": "LISTA",
    "LinhaPreco.qml": "FORA", "LinhaRegraSt.qml": "FORA", "LinhaVeiculo.qml": "LISTA",
}


# A LinhaBase (024) alterna por si, com a cor alternada do tema novo; quem a usa não repete a regra.
ALTERNA = re.compile(r"Tema\.faixa\(|(?:ordemDaLinha % 2 === 1|\bindex % 2) \? Tema\.zebra : Tema\.cartao")


def alterna(texto):
    # Mesmo com ordemDaLinha, um fundo opaco constante desliga a zebra da LinhaBase.
    if re.search(r"\bfundoDaLinha:\s*Tema\.cartao\s*$", texto, re.M):
        return False
    if "travada.par ? Tema.zebra : Tema.cartao" in texto and "bool par: (index + 1) % 2 === 0" in texto:
        return True
    return bool(ALTERNA.search(texto))


def delegados():
    """[(arquivo, tipo, model, linha, bloco)] de cada `delegate:` (na ListaDoConteudo, `linhaDoQuadro:`)."""
    achados = []
    for arq in sorted(os.listdir(QML)):
        if not arq.endswith(".qml"):
            continue
        linhas = open(os.path.join(QML, arq), encoding="utf-8").read().split("\n")
        for i, l in enumerate(linhas):
            m = re.match(r"^\s*(?:delegate|linhaDoQuadro):\s*(\w+)", l)
            # O filho direto de Repeater também pode ser o delegado sem "delegate:".
            implicito = re.match(r"^\s*([A-Z]\w*) \{", l) if not m else None
            if not (m or implicito):
                continue
            modelo = ""
            # As LinhasDaPagina dizem `modelo:`; o bloco em que o delegate está é o primeiro `{` com menos recuo acima dele.
            recuo = len(l) - len(l.lstrip())
            pai = next((j for j in range(i - 1, -1, -1) if linhas[j].rstrip().endswith("{")
                        and len(linhas[j]) - len(linhas[j].lstrip()) < recuo), -1)
            quem = linhas[pai] if pai >= 0 else ""
            if implicito:
                if quem.strip() != "Repeater {":
                    continue
                m = implicito
            palavra = r"\bmodelo:\s*(.*)" if quem.strip() == "LinhasDaPagina {" or (arq == "TelaRascunhos.qml" and quem.strip() == "Grupo {") else r"\b(?:model|ler|modeloDoQuadro):\s*(.*)"
            # O rodapé da OS tem outro Repeater. Só interessa o model do mesmo nível.
            for j in range(i - 1, pai, -1):
                if len(linhas[j]) - len(linhas[j].lstrip()) != recuo:
                    continue
                # A ListaInteira do assistente de XML põe o model pela função que lê as linhas (`ler`).
                mm = re.search(palavra, linhas[j])
                if mm:
                    modelo = mm.group(1).strip()
                    # model em várias linhas ("{" ou "["): junta a linha seguinte,
                    # para duas listas assim no mesmo arquivo não se confundirem.
                    if modelo in ("{", "["):
                        modelo += " " + linhas[j + 1].strip()
                    break
            prof, bloco = 0, []
            for k in range(i, len(linhas)):
                s = linhas[k].split("//")[0]
                bloco.append(linhas[k])
                prof += s.count("{") - s.count("}")
                if prof <= 0:
                    break
            achados.append((arq, m.group(1), modelo, i + 1, "\n".join(bloco)))
    return achados


def classe(arq, modelo):
    candidatos = [(k, v) for k, v in CLASSES.items() if k[0] == arq and (modelo.startswith(k[1]) if k[1] else not modelo)]
    # o começo mais comprido ganha (ex.: "{" × "tela.codigos ? ...")
    candidatos.sort(key=lambda kv: len(kv[0][1]), reverse=True)
    return candidatos[0] if candidatos else (None, None)


def main():
    erros = []
    usados = set()
    quantos = {}
    listas, fora = [], []
    for arq, tipo, modelo, linha, bloco in delegados():
        chave, c = classe(arq, modelo)
        if c is None:
            erros.append(f"{arq}:{linha} ({tipo}, model: {modelo[:60]}) não está classificada")
            continue
        usados.add(chave)
        quantos[chave] = quantos.get(chave, 0) + 1
        if quantos[chave] > 1 and chave not in REPETIDAS:
            erros.append(f"{arq}:{linha}: a classificação {chave} já valeu para outro delegado do arquivo (deixe-a mais exata)")
        if c[0] == "FORA":
            fora.append((arq, linha, c[1]))
            continue
        # A cor da LinhaBase só alterna se o delegado informar a ordem real.
        if tipo == "LinhaBase":
            if not re.search(r"\bordemDaLinha:\s*[^\n]*\bindex\b", bloco):
                erros.append(f"{arq}:{linha} ({c[1]}) LinhaBase sem ordem pelo índice")
            if not re.search(r"\bnomeDaLinha:\s*\S", bloco):
                erros.append(f"{arq}:{linha} ({c[1]}) LinhaBase sem nome para o leitor de tela")
        # A lista alterna: no delegado, no componente da linha ou (Loader) no arquivo.
        texto = bloco
        if os.path.exists(os.path.join(QML, tipo + ".qml")):
            texto += open(os.path.join(QML, tipo + ".qml"), encoding="utf-8").read()
            # A linha feita sobre a LinhaBase alterna por ela (024 T118: a LinhaImportar).
            if re.search(r"^LinhaBase \{|^    LinhaBase \{\s+id: leitura\s+visible: !linha.editando\s+ordemDaLinha: linha.index", texto, re.M):
                texto += open(os.path.join(QML, "LinhaBase.qml"), encoding="utf-8").read()
        if (tipo,arq) in (("Trabalho","TelaRascunhos.qml"), ("Cadastro","TelaDuplicatas.qml")):
            texto += open(os.path.join(QML, arq), encoding="utf-8").read().split("component " + tipo + ": LinhaBase {", 1)[1].split("\n    }", 1)[0]
        if tipo == "Loader":
            texto += open(os.path.join(QML, arq), encoding="utf-8").read()
            # O Loader que escolhe entre linhas de vários tipos: todos eles alternam.
            tipos = sorted(set(re.findall(r"\b(Linha\w+)\s*\{", bloco)))
            if tipos and all(ALTERNA.search(open(os.path.join(QML, x + ".qml"), encoding="utf-8").read()) for x in tipos):
                listas.append((arq, linha, c[1], True))
                continue
        if c[0] == "LISTA_CARTAO":
            # Dentro do cartão temático: alterna pelo índice, com o quadro do cartão numa das cores.
            ok = (re.search(r"index\s*\+\s*1\)\s*%\s*2|index\s*%\s*2", texto) is not None
                  and re.search(r"\?\s*[\w.]+\.fixaQuadroFundo\s*:", texto) is not None)
            listas.append((arq, linha, c[1], ok))
            if not ok:
                erros.append(f"{arq}:{linha} ({c[1]}) é lista no cartão temático e não alterna com o "
                             "fixaQuadroFundo do cartão")
            continue
        if c[0] == "REGRAS":
            ok = tipo == "SuperficieCartao" and "color: Tema.cartaoDestaque" in bloco and "Tema.faixa(" not in bloco
            listas.append((arq, linha, c[1], ok))
            if not ok:
                erros.append(f"{arq}:{linha} ({c[1]}) regra de ST sem cartão próprio")
            continue
        if c[0] == "PESSOAS":
            # P6: o tom diferente identifica só a pessoa escolhida.
            ok = tipo == "SuperficieCartao" and "color: marcado ? Tema.selecao : Tema.cartao" in bloco
            listas.append((arq, linha, c[1], ok))
            if not ok:
                erros.append(f"{arq}:{linha} a pessoa escolhida não se distingue das outras")
            continue
        if c[0] == "CARTOES":
            prop = {"SuperficieCartao": "color", "Numero": "cor"}.get(tipo)
            ok = prop and prop + ": Tema.cartaoAlternado((index + 1) % 2 === 0)" in bloco
            listas.append((arq, linha, c[1], ok))
            if not ok:
                erros.append(f"{arq}:{linha} ({c[1]}) cartões sem alternância por índice")
            continue
        ok = alterna(texto)
        listas.append((arq, linha, c[1], ok))
        if not ok:
            erros.append(f"{arq}:{linha} ({c[1]}) é lista de registros e não alterna por índice")
    for chave in CLASSES:
        if chave not in usados:
            erros.append(f"classificada mas não achada: {chave[0]} model: {chave[1]}")
    linhas_ok = []
    for arq, c in sorted(LINHAS.items()):
        texto = open(os.path.join(QML, arq), encoding="utf-8").read()
        # Componentes que herdam a alternância da LinhaBase, como na conferência do delegado.
        if re.search(r"^LinhaBase \{|^    LinhaBase \{\s+id: leitura\s+visible: !linha.editando\s+ordemDaLinha: linha.index", texto, re.M):
            texto += open(os.path.join(QML, "LinhaBase.qml"), encoding="utf-8").read()
        usa = alterna(texto)
        linhas_ok.append((arq, c, usa))
        if c == "LISTA" and not usa:
            erros.append(f"{arq}: componente de lista sem Tema.faixa(")
        if c == "FORA" and usa:
            erros.append(f"{arq}: linha de formulário (D-V5) mudou sem a decisão")

    print("LISTAS DE REGISTROS (alternam com Tema.faixa, ou com as cores do cartão):")
    for arq, linha, oque, ok in listas:
        print(f"  {'✔' if ok else '✘'} {arq}:{linha}  {oque}")
    print("COMPONENTES Linha*.qml:")
    for arq, c, usa in linhas_ok:
        print(f"  {'✔' if (c == 'LISTA') == usa else '✘'} {arq}  {'alterna' if usa else 'fora (D-V5)'}")
    print("FORA (não são listas de registros, ou esperam a D-V5):")
    for arq, linha, motivo in fora:
        print(f"  · {arq}:{linha}  {motivo}")
    n_ok = sum(1 for x in listas if x[3])
    print(f"\n{len(listas)} listas de registros, {n_ok} alternando (Tema.faixa ou cartão); "
          f"{sum(1 for x in linhas_ok if x[1] == 'LISTA' and x[2])} de {sum(1 for x in linhas_ok if x[1] == 'LISTA')} componentes Linha* de lista; "
          f"{len(fora)} delegados fora; {len(erros)} erro(s).")
    for e in erros:
        print("✘", e)
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    main()
