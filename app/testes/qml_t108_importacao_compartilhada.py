#!/usr/bin/env python3
"""T108 (texto R do proprietário, 21/11/2026): a lógica das telas da importação compartilhada, sem o núcleo.

Teste de QML (qmltestrunner, sem janela). As funções e as expressões saem do próprio QML:
- de `app/qml/TelaCompras.qml`, o `importar`;
- de `app/qml/ImportarCadastros.qml`, o `chegouAPrevia`, o `texto`, o `depoisDeImportar` e o trecho inteiro do que entra
  e do que fica de fora (as linhas, a troca e as opções mandadas ao núcleo).
O núcleo (`Api`), a janela e o tema são simulados. O programa dos roteiros de tela não chega a uma prévia com nota de
verdade (PEND-09: ele só confia nas autoridades de verdade); por isso esta prova lê o QML.

Confere:
  N1  (2ª conferência): UMA mensagem só no fim da importação de Compras; com erro, ela é de erro.
      Revisão 35, achado 1: com erro, o aviso só diz quantos arquivos não entraram (cabe nas 4 linhas). Cada motivo,
      as notas importadas e as que já estavam em Compras ficam no cartão da tela (`errosImportacao` e
      `resumoImportacao`), inteiros. A importação seguinte começa sem eles.
      Revisão 35, achado 1b: sem erro, uma parte só fica no aviso "ok"; duas ou mais (o pior caso, com as 4, cortava
      a 340 px e sumia em 4 s) vão ao cartão "Importação concluída" (`resumoImportacao`, uma parte por linha), e o
      aviso só diz onde está o resumo. A visibilidade do cartão e o "Fechar" saem da própria TelaCompras.
  A3 (FI-1 da opção nova): "Compras" prende "Fornecedores", na 1ª leitura e ao trazer de volta, com o porquê.
  A8  a linha das notas de compra aparece também só com as que não servem para Compras, e diz quantas.
  N5  o singular: "1 já existe" (as que já estavam em Compras).
  D22 (T038, porta única): a Compra com pendência mostra "Conferir pendências (N)" e o clique chama
      `abrirPendencias(chave da nota)`, que abre a TelaPendenciasXml com essa chave; sem compra, a chave vai vazia.
      A correção item a item (abrirPendencia/resolverComoNova e o comando xml_pendencia_resolver) não existe mais:
      o teste confere que ela saiu. O que ela cobria passou para o assistente (telas_pendencias_xml_016.py):
      o nome mudado é o T-03, o "já existe" é o T-04 e o erro do nome repetido é o T-18 (e o M8 de telas_layout_72).

Se um trecho do QML não for achado, o roteiro para ANTES de montar o QML e diz qual trecho falta (nunca monta um
teste quebrado, que o qmltestrunner rejeitaria como "Incomplete binding" sem dizer o porquê).

    python3 app/testes/qml_t108_importacao_compartilhada.py [raiz do projeto]
"""

import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))

API = """pragma Singleton
import QtQuick
QtObject {
    property var respostas: []
    property var gravacoes: []
    property var gravacoesDemoradas: []
    property bool repetidaAgora: false
    function caminho(a) { return a }
    function novaChave() { return "chave" }
    function gravar(comando, dados, chave) { gravacoes.push({ comando: comando, dados: dados, chave: chave }); return respostas.shift() }
    function gravarDemorado(comando, dados, texto, depois, chave) { gravacoesDemoradas.push({ comando: comando, dados: dados, texto: texto, chave: chave }); depois(respostas.shift()) }
    function chamarDemorado(comando, dados, texto, depois) { depois(respostas.shift()) }
    function chamar(comando, dados) { return respostas.shift() }
}
"""

TEMA = """pragma Singleton
import QtQuick
QtObject {
    property string verde: "verde"
    property string azul: "azul"
    property string papel: "papel"
}
"""

TESTE = """import QtQuick
import QtTest
import falsos

TestCase {
    name: "T108"

    // Revisão 35, achado 1b: o aviso "ok" de uma importação sem erro com duas partes ou mais.
    readonly property string avisoDoResumo: "Importação concluída. O resumo está na tela de Compras."
    readonly property string quebra: String.fromCharCode(10)

    QtObject {
        id: janelaFalsa
        property var avisos: []
        property var abertas: []
        property var abertasProps: []
        property var confirmacoes: []
        property bool guiarRetorno: false
        function avisar(texto, tipo) { avisos.push({ texto: texto, tipo: tipo }) }
        function abrir(nome, propriedades) { abertas.push(nome); abertasProps.push({ nome: nome, props: propriedades || {} }) }
        function abrirFuncao(f) { abertas.push("funcao:" + f.id) }
        function guiar(campo, erro, depois) { return guiarRetorno }
        function confirmar(titulo, detalhe, acao, depois, tipo) {
            confirmacoes.push({ titulo: titulo, detalhe: detalhe, acao: acao, tipo: tipo })
        }
    }

    QtObject {
        id: telaInicioFalsa
        property var janela: janelaFalsa
        function funcao(id) { return { id: id, disponivel: true } }
%ABRIR_AVISO%
    }

    QtObject {
        id: linhaCompraFalsa
        property var item: ({})
        readonly property bool rascunho: item.situacao === "rascunho"
        readonly property bool bloqueada: rascunho && item.autorizacao === "negada"
        readonly property bool aguardandoConferencia: rascunho && item.podeLancar === false && !bloqueada
        function textoSituacao() { return %TEXTO_SITUACAO_COMPRA% }
    }

    QtObject {
        id: telaCompraFalsa
        property var janela: janelaFalsa
        property var compra: null
%DESCARTAR%
    }

    QtObject {
        id: linhaItem
        property var item: ({})
        property bool editavel: true
        property var peca: item.peca || null
        readonly property bool pendente: item.acao === ""
        readonly property bool ignorado: item.acao === "ignorar"
        function notaItem() { return %NOTA_ITEM% }
        function mostraCustoBaixou() { return %VIS_BAIXOU% }
    }

    QtObject {
        id: conflitoCnpj
        property var mostrados: []
        function mostrar(c) { mostrados.push(c) }
    }

    QtObject {
        id: listaNaoImportadas
        property real contentY: 0
        property real contentHeight: 300
        property real height: 150
        function forceLayout() {}
    }

    QtObject {
        id: travaDescartar
        property bool running: false
        function restart() { running = true }
    }

    QtObject {
        id: tela
        property var janela: janelaFalsa
        property var itens: []
        property var pendentes: []
        property string avisoPendentes: ""
        property var naoImportadas: []
        property var errosImportacao: []
        property string resumoImportacao: ""
        function buscar() {}
        function nomeArquivo(a) { return a }
%CONFERIR_COMPRA%
%IMPORTAR%
%CHAVE_NOTA%
%ARQUIVOS_NOTA%
%TEXTO_ARQUIVOS_NOTA%
%GUARDAR_NAO_IMPORTADAS%
%DESCARTAR_NAO_IMPORTADA%
    }

    QtObject {
        id: painel
        property var janela: janelaFalsa
        property var arquivos: ["pasta"]
        property string chaveTela: ""
        property var previa: null
        property string erro: ""
        property var leitura: null
        property var linhas: []
        property var fora: ({})
        property int passo: 2
        property string trabalho: ""
        property var andamento: null
        property string feito: ""
        property int paraIdentificar: 0
        property bool feitoNela: false
        property var mudancas: ({})
        property var identificar: ({})
        property var seguras: ({})
        property string _opcoesDaPrevia: ""
        property var _troca: ({ chave: "", quando: 0, altura: 0 })
        property int refeitas: 0
        property int guardadas: 0
        property bool fechou: false
        signal importou()
        function close() { fechou = true }
        function irPara(n) { passo = n }
        function focarNoPasso() {}
        function largarAPrevia() {}
        function esquecerArquivos() { arquivos = [] }
        function irParaAba(qual) { aba = qual }
        property string aba: "cadastros"
        property string _guardado: ""
        function guardarAgora() { guardadas += 1; return true }
        function concluirRascunho() { rascunho.concluidos += 1 }
        function pedirPrevia(oQue, completa) { refeitas += 1 }
        function previaRecusada(r, oQue, opcoes) { erro = r.erro }
%TEXTO%
%CHEGOU%
%ENTRA_E_FORA%
%DEPOIS_IMPORTAR%
%ABRIR_PENDENCIAS%
    }
    QtObject {
        id: lista
        property real contentHeight: 100
        function refazerNoLugar(f) { f() }
    }
    QtObject {
        id: rascunho
        property int concluidos: 0
        property string desativadoId: ""
    }
    QtObject {
        id: pendencias
        property bool temTexto: false
        property string recebido: ""
        function receber(oQueFoiFeito) { recebido = oQueFoiFeito }
    }

    // D22: o botão "Conferir pendências" da Compra, com a expressão e o clique copiados da TelaCompra.qml.
    // `pendenciasXml` é o ImportarCadastros que a Compra tem dentro dela; aqui, o painel com o abrirPendencias real.
    function botaoPendenciasVisivel(rascunho, compra) {
        const tela = { rascunho: rascunho, compra: compra }
        return %VIS_CONFERIR_PENDENCIAS%
    }
    function clicarConferirPendencias(compra) {
        const tela = { compra: compra }
        const pendenciasXml = painel
        %CLIQUE_CONFERIR_PENDENCIAS%
    }

    // Revisão 35, achado 1b: a visibilidade e o "Fechar" do cartão "Importação concluída", copiados da TelaCompras.qml.
    function cartaoResumoVisivel() { return %VIS_CARTAO_RESUMO% }
    function fecharResumo() { %FECHAR_CARTAO_RESUMO% }

    function previa(campos) {
        const p = { clientesNovos: 0, clientesJa: 0, fornecedoresNovos: 0, fornecedoresJa: 0, pecasLojaNovas: 0,
                    clientesViram: 0, fornecedoresViram: 0,
                    pecasFornecedorNovas: 0, comprasNovas: 0, comprasJa: 0, comprasNaoServe: 0, categorias: [],
                    exemplosClientes: [], exemplosFornecedores: [], notas: 3, ignorados: 0, avisos: [],
                    vaoParaPendencias: 0, pendenciasPorMotivo: [], pecasQueMudam: 0, exemplosPecasQueMudam: [],
                    mudamPelaLoja: { quantas: 0, exemplos: [] }, mudamPeloFornecedor: { quantas: 0, exemplos: [] } }
        for (const k in campos)
            p[k] = campos[k]
        return p
    }
    // A primeira leitura, com tudo dentro.
    function ler(campos) { painel.chegouAPrevia({ ok: true, dados: previa(campos) }, "lendo", null) }
    function naTela(chave) { return painel.linhas.some(l => l.chave === chave) }
    function dizeres(chave) { return painel.daLinha(chave).detalhes.map(d => d.texto).join(" | ") }

    function init() {
        janelaFalsa.avisos = []
        janelaFalsa.abertas = []
        janelaFalsa.abertasProps = []
        janelaFalsa.confirmacoes = []
        janelaFalsa.guiarRetorno = false
        Api.respostas = []
        Api.gravacoes = []
        Api.gravacoesDemoradas = []
        tela.itens = []
        tela.naoImportadas = []
        conflitoCnpj.mostrados = []
        travaDescartar.running = false
        linhaCompraFalsa.item = ({})
        painel.fechou = false
        painel.erro = ""
        painel.passo = 2
        painel.leitura = null
        painel.previa = null
        painel.linhas = []
        painel.mudancas = {}
        painel.identificar = {}
        painel.seguras = {}
        painel.aba = "cadastros"
        pendencias.temTexto = false
        pendencias.recebido = ""
        painel.fora = {}
        painel.refeitas = 0
        painel._troca = { chave: "", quando: 0, altura: 0 }
        telaCompraFalsa.compra = null
        linhaItem.item = ({})
        linhaItem.editavel = true
    }

    function test_n1_com_erro_uma_mensagem_so_e_de_erro() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["x.xml: XML alterado"],
                                              conflitos: [], jaEmCompras: 1 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        const a = janelaFalsa.avisos[0]
        compare(a.tipo, "erro")
        // Revisão 35, achado 1: o aviso só diz quantos não entraram (cabe nas 4 linhas); o motivo e o resumo ficam
        // no cartão da tela, inteiros.
        compare(a.texto, "1 arquivo não entrou. O motivo está na tela.")
        compare(tela.errosImportacao, ["x.xml: XML alterado"])
        verify(tela.resumoImportacao.indexOf("2 notas importadas") >= 0, tela.resumoImportacao)
        verify(tela.resumoImportacao.indexOf("1 nota já estava em Compras") >= 0, tela.resumoImportacao)
    }

    function test_r35_a1_muitos_erros_todos_no_cartao_e_o_aviso_curto() {
        const erros = []
        for (let i = 0; i < 9; ++i)
            erros.push("nota-" + i + ".xml: este arquivo não é uma nota fiscal eletrônica")
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: erros, conflitos: [] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, "9 arquivos não entraram. Os motivos estão na tela.")
        compare(tela.errosImportacao.length, 9, "os 9, sem o '… e mais'")
        compare(tela.errosImportacao[8], erros[8])
        // A importação seguinte, sem erro, tira o cartão.
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "c" }, { id: "d" }], erros: [], conflitos: [] } }]
        tela.importar(["pasta"])
        compare(tela.errosImportacao.length, 0)
        compare(tela.resumoImportacao, "")
    }

    // Revisão 35, achado 1b: sem erro, as 4 partes no aviso davam 8 linhas a 340 px (o aviso mostra 4) e sumiam em
    // 4 s. O aviso só diz onde está o resumo; o cartão "Importação concluída" fica com uma parte por linha, inteiras,
    // até o "Fechar".
    function test_r35_a1b_varias_partes_aviso_curto_e_resumo_no_cartao() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: [], conflitos: [],
                                              pecasCadastradas: 340, pendenciasIdentificacao: 25, jaEmCompras: 12 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        compare(janelaFalsa.avisos[0].texto, avisoDoResumo)
        compare(tela.errosImportacao.length, 0)
        compare(tela.resumoImportacao.split(quebra),
                ["2 notas importadas. Abra cada uma para conferir e lançar.",
                 "340 peças novas cadastradas automaticamente.",
                 "25 itens com identificação duvidosa enviados para conferência em Peças.",
                 "12 notas já estavam em Compras e não entraram de novo."])
        verify(cartaoResumoVisivel(), "o cartão do resumo aparece")
        fecharResumo()
        compare(tela.resumoImportacao, "")
        verify(!cartaoResumoVisivel(), "o Fechar tira o cartão")
    }

    // Com uma nota, a Compra abre por cima; a tela de Compras fica viva embaixo (a pilha empilha), com o cartão.
    function test_r35_a1b_uma_nota_abre_a_compra_e_o_resumo_espera_em_compras() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [], jaEmCompras: 1,
                                              pecasCadastradas: 1 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, avisoDoResumo)
        compare(tela.resumoImportacao.split(quebra),
                ["1 peça nova cadastrada automaticamente.", "1 nota já estava em Compras e não entrou de novo."])
        verify(cartaoResumoVisivel())
    }

    // Uma parte só cabe no aviso (a medida a 340 px está no qml_aviso_estados_016): fica como era, sem cartão.
    function test_r35_a1b_uma_parte_so_fica_no_aviso() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: [], conflitos: [] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        compare(janelaFalsa.avisos[0].texto, "2 notas importadas. Abra cada uma para conferir e lançar.")
        compare(tela.resumoImportacao, "")
        verify(!cartaoResumoVisivel())
    }

    // Com erro, o resumo fica no cartão "não entraram" (achado 1); o "Importação concluída" não aparece junto.
    // E a importação seguinte, de uma parte só, tira o resumo da anterior.
    function test_r35_a1b_com_erro_so_o_cartao_dos_que_nao_entraram() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["x.xml: falha"],
                                              conflitos: [], pecasCadastradas: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos[0].tipo, "erro")
        verify(tela.resumoImportacao !== "", "o resumo vai ao cartão dos que não entraram")
        verify(!cartaoResumoVisivel(), "com erro, o cartão do resumo não aparece")
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "c" }, { id: "d" }], erros: [], conflitos: [],
                                              pecasCadastradas: 2 } }]
        tela.importar(["pasta"])
        verify(cartaoResumoVisivel(), "sem erro e com duas partes, o cartão do resumo")
        Api.respostas = [{ ok: true, dados: { compras: [], erros: [], conflitos: [], jaEmCompras: 1 } }]
        tela.importar(["pasta"])
        compare(tela.resumoImportacao, "")
        verify(!cartaoResumoVisivel(), "a importação seguinte, de uma parte, tira o resumo da anterior")
    }

    function test_n1_uma_nota_e_as_que_ja_estavam() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [], jaEmCompras: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        verify(janelaFalsa.avisos[0].texto.indexOf("2 notas já estavam em Compras") >= 0, janelaFalsa.avisos[0].texto)
    }

    function test_n1_so_as_que_ja_estavam() {
        Api.respostas = [{ ok: true, dados: { compras: [], erros: [], conflitos: [], jaEmCompras: 3 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        verify(janelaFalsa.avisos[0].texto.indexOf("3 notas já estavam em Compras") >= 0, janelaFalsa.avisos[0].texto)
    }

    function test_t111_aviso_pecas_cadastradas_e_pendencias_uma_mensagem_so() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [],
                                              pecasCadastradas: 3, pendenciasIdentificacao: 1 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        // Revisão 35, achado 1b: duas partes vão ao cartão do resumo, inteiras; o aviso diz onde ele está.
        compare(janelaFalsa.avisos[0].texto, avisoDoResumo)
        verify(tela.resumoImportacao.indexOf("3 peças novas cadastradas automaticamente") >= 0, tela.resumoImportacao)
        verify(tela.resumoImportacao.indexOf("1 item com identificação duvidosa enviado para conferência") >= 0,
               tela.resumoImportacao)
    }

    function test_t111_singular_e_plural_com_erro() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["z.xml: falha"],
                                              conflitos: [], pecasCadastradas: 1, pendenciasIdentificacao: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "erro")
        // Revisão 35, achado 1: o resumo e o motivo no cartão da tela.
        verify(tela.resumoImportacao.indexOf("1 peça nova cadastrada automaticamente") >= 0, tela.resumoImportacao)
        verify(tela.resumoImportacao.indexOf("2 itens com identificação duvidosa enviados para conferência") >= 0,
               tela.resumoImportacao)
        compare(tela.errosImportacao, ["z.xml: falha"])
    }

    function test_a3_primeira_leitura_prende_fornecedores() {
        ler({ comprasNovas: 2, fornecedoresNovos: 1 })
        compare(painel.passo, 3, "sem nada a dizer, a prévia abre")
        verify(painel.entra("qCompras"), "as notas de compra entram")
        verify(painel.entra("qFornecedores"), "Fornecedores entra junto (FI-1)")
        verify(dizeres("qFornecedores").indexOf('Entra junto com "Compras"') >= 0, dizeres("qFornecedores"))
        painel.trocar("qFornecedores")
        verify(painel.entra("qFornecedores") && painel.fora.qFornecedores !== true, "Fornecedores travada")
        compare(painel.refeitas, 0)
        // Sem fornecedor novo não há linha dele, e mesmo assim ele vai junto ao núcleo.
        ler({ comprasNovas: 2 })
        verify(!naTela("qFornecedores"))
        compare([painel.opcoesDaPrevia().compras, painel.opcoesDaPrevia().fornecedores], [true, true])
    }

    function test_a3_marcar_as_notas_marca_fornecedores() {
        painel.fora = { qCompras: true, qFornecedores: true }
        ler({ comprasNovas: 1, fornecedoresNovos: 1 })
        compare([painel.entra("qCompras"), painel.entra("qFornecedores")], [false, false])
        painel.refeitas = 0
        painel.trocar("qCompras")
        verify(painel.entra("qCompras"))
        verify(painel.entra("qFornecedores"), "Fornecedores entra junto (FI-1)")
        compare(painel.opcoesDaPrevia().fornecedores, true)
        verify(painel.fora.qFornecedores === true, "a escolha dela continua guardada, para quando as compras saírem")
        compare([painel.refeitas, painel.guardadas > 0], [1, true])
    }

    function test_a8_linha_so_com_as_que_nao_servem() {
        ler({ comprasNaoServe: 2 })
        verify(naTela("qCompras"), "a linha aparece")
        verify(dizeres("qCompras").indexOf("2 notas não servem para Compras") >= 0, dizeres("qCompras"))
        verify(!painel.entra("qCompras"), "não há nota nenhuma para entrar")
    }

    // R17 (FI-3) e M1 da revisão: só um fornecedor que aparece como cliente. A primeira leitura traz "Clientes" e diz que
    // ele passa a ser cliente; deixada de fora, a linha continua no quadro e sem o texto; trazida de volta, o texto volta.
    function test_r17_m1_clientes_que_viram_nao_somem_ao_desmarcar() {
        ler({ clientesViram: 1 })
        verify(painel.entra("qClientes"), "Clientes entra na primeira leitura")
        verify(dizeres("qClientes").indexOf("1 cadastro já existente passa a ser cliente") >= 0, dizeres("qClientes"))
        painel.trocar("qClientes")
        painel.chegouAPrevia({ ok: true, dados: previa({ clientesViram: 1 }) }, "conferindo", painel.opcoesDaPrevia())
        verify(naTela("qClientes") && painel.temOQueTrazer("qClientes"), "a linha sumiu ao ficar de fora")
        compare(dizeres("qClientes"), "", "de fora, sem o texto")
        wait(410)
        painel.trocar("qClientes")
        verify(dizeres("qClientes").indexOf("passa a ser cliente") >= 0, dizeres("qClientes"))
    }

    function test_n5_singular_do_ja() {
        ler({ comprasNovas: 1, comprasJa: 1 })
        compare(painel.daLinha("qCompras").contagem, "1 nova, 1 já existe")
        compare(painel.daLinha("qCompras").ja, 1)
    }

    // D22 (T038): a correção item a item saiu de Importar cadastros. Os três testes antigos (corrigir nome, código,
    // barras e unidade no resolver; erro no campo do GTIN; erro do nome no campo certo) perderam o sentido de
    // propósito: o assistente cadastra o lote, com o nome editável na linha (T-03 de telas_pendencias_xml_016.py),
    // e o problema aparece na linha (T-18; M8 de telas_layout_72). Aqui fica a prova de que o caminho antigo saiu.
    function test_d22_correcao_item_a_item_saiu() {
        verify(%SEM_RESOLVER_POR_ITEM%,
               "D22: fora da aba da importação (T119), nenhum QML pode chamar xml_pendencia_resolver nem guardar a pendência aberta: %ONDE_RESOLVER%")
    }

    function test_d22_compra_abre_o_assistente_com_a_chave_da_nota() {
        clicarConferirPendencias({ chave: "35261112345678000199550010000012341000012345", pendentes: 2 })
        compare(janelaFalsa.abertasProps.length, 1, JSON.stringify(janelaFalsa.abertasProps))
        compare(janelaFalsa.abertasProps[0].nome, "TelaPendenciasXml")
        compare(janelaFalsa.abertasProps[0].props.chaveNfe, "35261112345678000199550010000012341000012345")
        compare(janelaFalsa.avisos.length, 0, "abrir o assistente não avisa nada")
        compare(Api.gravacoes.length, 0, "abrir o assistente não grava nada")
    }

    function test_d22_sem_compra_o_assistente_abre_sem_filtro() {
        clicarConferirPendencias(null)
        compare(janelaFalsa.abertasProps.length, 1)
        compare(janelaFalsa.abertasProps[0].nome, "TelaPendenciasXml")
        compare(janelaFalsa.abertasProps[0].props.chaveNfe, "")
        painel.abrirPendencias(undefined)
        compare(janelaFalsa.abertasProps[1].props.chaveNfe, "", "chave ausente vira texto vazio, nunca undefined")
    }

    function test_d22_botao_so_com_pendencia_no_rascunho() {
        verify(botaoPendenciasVisivel(true, { pendentes: 2 }), "rascunho com pendência mostra o botão")
        verify(!botaoPendenciasVisivel(true, { pendentes: 0 }), "sem pendência, sem botão")
        verify(!botaoPendenciasVisivel(false, { pendentes: 2 }), "compra lançada, sem botão")
        verify(!botaoPendenciasVisivel(true, null), "sem compra carregada, sem botão")
    }

    function test_t111_h2_selecao_multipla_envia_caminhos_em_uma_chamada() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "1" }, { id: "2" }], erros: [], conflitos: [],
                                              pecasCadastradas: 2, pendenciasIdentificacao: 1 } }]
        tela.importar(["file:///tmp/a.xml", "file:///tmp/b.xml"])
        compare(Api.gravacoesDemoradas.length, 1, "H2: deve mandar todos os arquivos em uma única chamada")
        compare(Api.gravacoesDemoradas[0].comando, "compra_importar")
        compare(Api.gravacoesDemoradas[0].dados.caminhos.length, 2, JSON.stringify(Api.gravacoesDemoradas[0].dados))
        compare(janelaFalsa.avisos.length, 1)
        // Revisão 35, achado 1b: três partes; o "2 notas importadas" fica no cartão do resumo.
        compare(janelaFalsa.avisos[0].texto, avisoDoResumo)
        verify(tela.resumoImportacao.indexOf("2 notas importadas") >= 0, tela.resumoImportacao)
    }

    function test_t111_h9_linha_item_editavel_motivo_e_baixou() {
        linhaItem.item = { acao: "nova", achadoPor: "importacao", unidade: "CX", peca: { custoBaixou: true } }
        linhaItem.editavel = false
        verify(linhaItem.notaItem().indexOf("confira antes de lançar") < 0,
               "H9b: nota já lançada não pode dizer confira antes de lançar: " + linhaItem.notaItem())
        linhaItem.editavel = true
        verify(linhaItem.mostraCustoBaixou(), "H9b: faixa custoBaixou deve valer também para acao nova")

        linhaItem.item = { acao: "", achadoPor: "", motivoPendencia: "Código do fornecedor muito curto e sem GTIN válido" }
        verify(linhaItem.notaItem().indexOf("muito curto") >= 0,
               "H9b: item pendente deve exibir motivoPendencia real: " + linhaItem.notaItem())
    }

    function test_t111_h9_descartar_avisa_provisorias_pelo_sinal_do_nucleo() {
        telaCompraFalsa.compra = {
            id: "c-2",
            temProvisoriasDescartaveis: true,
            itens: [{ achadoPor: "fornecedor" }]
        }
        telaCompraFalsa.descartar()
        compare(janelaFalsa.confirmacoes.length, 1)
        verify(janelaFalsa.confirmacoes[0].detalhe.indexOf("Peças provisórias") >= 0,
               "H9c: deve avisar sobre peças provisórias na 2ª nota: " + janelaFalsa.confirmacoes[0].detalhe)
    }

    function test_t111_h9_tela_compra_tem_atalho_conferir_pendencias() {
        verify(%TEM_ATALHO_PENDENCIAS%, "H9a: TelaCompra.qml deve oferecer atalho para conferir pendências")
    }

    function test_t111_fiscal_notas_navega_para_compras_filtrada_ou_nota_unica() {
        Api.respostas = [{ ok: true }, { ok: true }]
        telaInicioFalsa.abrirAviso({ id: "fiscal_notas", funcao: "compras", alvo: "" })
        compare(janelaFalsa.abertasProps.length, 1)
        compare(janelaFalsa.abertasProps[0].nome, "TelaCompras")
        compare(janelaFalsa.abertasProps[0].props.filtro, "aguardando_autorizacao")

        telaInicioFalsa.abrirAviso({ id: "fiscal_notas", funcao: "compras", alvo: "cp-unica" })
        compare(janelaFalsa.abertasProps.length, 2)
        compare(janelaFalsa.abertasProps[1].nome, "TelaCompra")
        compare(janelaFalsa.abertasProps[1].props.compraId, "cp-unica")
        compare(janelaFalsa.abertasProps[1].props.abrirConferenciaAoAbrir, true)
    }

    function test_t111_linha_compra_chip_honesto_e_acao_conferir() {
        linhaCompraFalsa.item = { situacao: "rascunho", pendentes: 0, autorizacao: "aguardando", podeLancar: false }
        compare(linhaCompraFalsa.textoSituacao(), "Aguardando conferência")
        verify(linhaCompraFalsa.aguardandoConferencia, "deve oferecer botão Conferir")

        linhaCompraFalsa.item = { situacao: "rascunho", pendentes: 0, autorizacao: "negada", podeLancar: false }
        compare(linhaCompraFalsa.textoSituacao(), "Nota bloqueada")
        verify(!linhaCompraFalsa.aguardandoConferencia, "nota bloqueada não oferece Conferir")

        linhaCompraFalsa.item = { situacao: "rascunho", pendentes: 0, autorizacao: "confirmada_gerente", podeLancar: true }
        compare(linhaCompraFalsa.textoSituacao(), "Pronta para lançar")

        linhaCompraFalsa.item = { situacao: "rascunho", pendentes: 3, autorizacao: "confirmada_gerente", podeLancar: true }
        compare(linhaCompraFalsa.textoSituacao(), "3 itens a decidir")

        tela.itens = [{ id: "cp-42" }]
        tela.conferirCompra(0)
        compare(janelaFalsa.abertasProps.length, 1)
        compare(janelaFalsa.abertasProps[0].nome, "TelaCompra")
        compare(janelaFalsa.abertasProps[0].props.compraId, "cp-42")
        compare(janelaFalsa.abertasProps[0].props.abrirConferenciaAoAbrir, true)
    }

    function test_t111_tela_compra_tem_conferencia_no_cartao_e_copiar_chave() {
        verify(%TEM_ATALHO_CONFERENCIA%, "TelaCompra.qml deve oferecer conferência no cartão Para lançar")
        verify(%TEM_COPIAR_CHAVE%, "TelaCompra.qml deve oferecer botão Copiar chave no painel de conferência")
    }

    function test_d_img_1_deduplica_nota_repetida_em_dois_arquivos() {
        tela.guardarNaoImportadas([
            { arquivo: "498752-nfe.xml", numero: "803058", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "UNIVERSAL" },
            { arquivo: "498752-nfe (1).xml", numero: "803058", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "UNIVERSAL" }
        ])
        compare(tela.naoImportadas.length, 1, "D-IMG-1: mesma nota em dois arquivos conta uma única vez")
        compare(tela.naoImportadas[0].arquivos.length, 2, "D-IMG-1: preserva os dois arquivos agrupados")
        verify(tela.textoArquivosDaNota(tela.naoImportadas[0]).indexOf("+1 arquivo") >= 0)
        compare(conflitoCnpj.mostrados.length, 1)
    }

    function test_t054_c2_r7_duplo_clique_descartar_nao_remove_segunda_nota() {
        tela.guardarNaoImportadas([
            { arquivo: "a.xml", numero: "101", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "A" },
            { arquivo: "b.xml", numero: "102", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "B" },
            { arquivo: "c.xml", numero: "103", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "C" }
        ])
        compare(tela.naoImportadas.length, 3)
        tela.descartarNaoImportada(tela.naoImportadas[0], false)
        compare(tela.naoImportadas.length, 2)
        verify(travaDescartar.running)
        // Segundo clique imediato durante a janela de 400 ms é bloqueado (na lista e na janelinha).
        tela.descartarNaoImportada(tela.naoImportadas[0], false)
        tela.descartarNaoImportada(tela.naoImportadas[0], true)
        compare(tela.naoImportadas.length, 2, "T054-C2-R7: clique duplo rápido não pode descartar a nota seguinte")
        // Após a janela de 400 ms, descartar pela janelinha remove a nota e também rearma a trava.
        travaDescartar.running = false
        tela.descartarNaoImportada(tela.naoImportadas[0], true)
        compare(tela.naoImportadas.length, 1)
        verify(travaDescartar.running, "T054-C2-R7: descarte pela janelinha também rearma trava pós-fechamento")
        tela.descartarNaoImportada(tela.naoImportadas[0], false)
        compare(tela.naoImportadas.length, 1, "T054-C2-R7: clique imediato na lista após fechar janelinha fica bloqueado")
    }

    function test_t110_p2_p3_depois_de_importar_sem_espaco_e_sem_nada_novo() {
        painel.depoisDeImportar({ ok: true, dados: { clientes: 0, fornecedores: 0, pecas: 0, codigosLigados: 2, compras: 1 } })
        wait(20)
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        const txt = janelaFalsa.avisos[0].texto
        verify(txt.indexOf("Nada novo") < 0, "N5.1: não pode dizer Nada novo quando há compras: " + txt)
        verify(!txt.startsWith(" "), "T110-P3: não pode começar com espaço: '" + txt + "'")
        verify(txt.indexOf("abra em Compras") >= 0, "T110-P3: singular correto para 1 nota: " + txt)
        compare([rascunho.concluidos, painel.fechou], [1, true], "cadastrado: o rascunho acaba e a janelinha fecha")
    }
    // 024 T119: com algo escrito nas pendências, o rascunho continua, e a janelinha passa para elas com a mesma frase.
    function test_t119_depois_de_importar_com_algo_escrito() {
        const antes = rascunho.concluidos
        pendencias.temTexto = true
        painel.depoisDeImportar({ ok: true, dados: { clientes: 1, fornecedores: 0, pecas: 0, codigosLigados: 0, compras: 0 } })
        wait(20)
        compare([rascunho.concluidos - antes, painel.fechou, painel.aba, pendencias.recebido], [0, false, "pendencias", "Cadastrados: 1 cliente."])
    }

    function test_t110_p4_aviso_erro_curto_sem_abra_cada_uma() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["e.xml: ruim"], conflitos: [] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1)
        compare(janelaFalsa.avisos[0].tipo, "erro")
        verify(janelaFalsa.avisos[0].texto.indexOf("Abra cada uma") < 0, "T110-P4: aviso de erro mais curto: " + janelaFalsa.avisos[0].texto)
    }
}
"""


def runner():
    """O qmltestrunner do Qt 6 (o /usr/bin/qmltestrunner pode ser o do Qt 5)."""
    indicado = os.environ.get("RUSTINHO_QMLTESTRUNNER")
    if indicado:
        return os.path.abspath(indicado)
    candidatos = []
    if os.environ.get("QT_ROOT_DIR"):
        candidatos.append(os.path.join(os.environ["QT_ROOT_DIR"], "bin", "qmltestrunner"))
    candidatos += ["/usr/lib/qt6/bin/qmltestrunner", shutil.which("qmltestrunner6") or "", shutil.which("qmltestrunner") or ""]
    for c in candidatos:
        if c and os.path.exists(c):
            return os.path.abspath(c)
    sys.exit("falta o qmltestrunner do Qt 6")


FALTANDO = []


def achar(padrao, texto, nome, grupo=0):
    """O trecho do QML. Sem ele, anota o que falta: o main() para antes de montar o QML (nunca monta QML quebrado)."""
    m = re.search(padrao, texto, re.S | re.M)
    if not m:
        FALTANDO.append(nome)
        return ""
    return m.group(grupo)


def resolver_por_item(qml):
    """Os arquivos de app/qml que guardam a correção item a item. Só a aba da importação pode (024 T119, decisão do dono de
    19/12, que vence a D22), e só ela: a Compra continua abrindo o assistente."""
    achados = []
    da_aba = ("PendenciasDaImportacao.qml", "DescartarPendencia.qml")
    for nome in sorted(os.listdir(qml)):
        if not nome.endswith(".qml"):
            continue
        fonte = open(os.path.join(qml, nome), encoding="utf-8").read()
        for marca in ("xml_pendencia_resolver", "function abrirPendencia(", "function resolverComoNova(",
                      "pendenciaAberta", "pecaDesativadaId"):
            if marca in fonte and not (marca == "xml_pendencia_resolver" and nome in da_aba):
                achados.append(f"{nome}: {marca}")
    return achados


def executar_qml(programa, pasta, arquivo, esperado=None):
    print(f"T108 {arquivo} runner={programa} Qt esperado={esperado or '6.x'}", flush=True)
    r = subprocess.run([programa, "-import", pasta, "-input", os.path.join(pasta, arquivo), "-o", "-,txt"],
                       env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_FORCE_STDERR_LOGGING="1"),
                       capture_output=True, text=True, errors="replace")
    rc = r.returncode
    sinal = signal.Signals(-rc).name if rc < 0 else "nenhum"
    m = re.search(r"^Config: Using QtTest library (6\.\d+\.\d+), Qt \1 ", r.stdout, re.M)
    qt = m.group(1) if m else None
    print(f"T108 {arquivo} retorno={rc} sinal={sinal} Qt={qt or 'desconhecido'}", flush=True)
    if arquivo == "tst_t108.qml" or rc or not qt or (esperado and esperado != qt):
        print(r.stdout, end="", flush=True)
    if r.stderr:
        print(r.stderr, file=sys.stderr, end="", flush=True)
    if rc:
        sys.exit(rc if rc > 0 else 128 - rc)
    if not qt or (esperado and esperado != qt):
        sys.exit("T108: versão ausente ou divergente")
    if arquivo == "tst_t108.qml" and not re.search(
            r"^Totals: 33 passed, 0 failed, 0 skipped, 0 blacklisted,", r.stdout, re.M):
        sys.exit("T108: resultado incompleto")
    return qt


def main():
    inicio = open(os.path.join(RAIZ, "app", "qml", "TelaInicio.qml"), encoding="utf-8").read()
    compras = open(os.path.join(RAIZ, "app", "qml", "TelaCompras.qml"), encoding="utf-8").read()
    linha_compra = open(os.path.join(RAIZ, "app", "qml", "LinhaCompra.qml"), encoding="utf-8").read()
    compra = open(os.path.join(RAIZ, "app", "qml", "TelaCompra.qml"), encoding="utf-8").read()
    linha_item = open(os.path.join(RAIZ, "app", "qml", "LinhaItemCompra.qml"), encoding="utf-8").read()
    cad = open(os.path.join(RAIZ, "app", "qml", "ImportarCadastros.qml"), encoding="utf-8").read()
    resolver_antigo = resolver_por_item(os.path.join(RAIZ, "app", "qml"))
    nota_bloco = achar(r"Nota \{\n\s*visible: text !== \"\"\n\s*text: \{\n(.*?)\n\s*\}\n\s*font\.pixelSize: 13", linha_item, "nota do item", 1)
    situacao_bloco = achar(r"readonly property string textoSituacao: \{\n(.*?)\n    \}\n", linha_compra, "textoSituacao", 1)
    trocas = {
        "%ABRIR_AVISO%": achar(r"^    function abrirAviso\(aviso\) \{\n.*?^    \}\n", inicio, "abrirAviso"),
        "%TEXTO_SITUACAO_COMPRA%": f"(function() {{\n{situacao_bloco}\n}})()",
        "%CONFERIR_COMPRA%": achar(r"^    function conferirCompra\(indice\) \{\n.*?^    \}\n", compras, "conferirCompra"),
        "%IMPORTAR%": achar(r"^    function importar\(arquivos\) \{\n.*?^    \}\n", compras, "importar"),
        "%VIS_CARTAO_RESUMO%": achar(r"objectName: \"cartaoResumoImportacao\"[^}]*?\n\s*visible: ([^\n]+)\n", compras,
                                     "visible do cartão do resumo", 1),
        "%FECHAR_CARTAO_RESUMO%": achar(r"objectName: \"botaoFecharResumoImportacao\"[^}]*?\n\s*onClicked: ([^\n]+)\n",
                                        compras, "Fechar do cartão do resumo", 1),
        "%CHAVE_NOTA%": achar(r"^    function chaveDaNota\(c\) \{\n.*?^    \}\n", compras, "chaveDaNota"),
        "%ARQUIVOS_NOTA%": achar(r"^    function arquivosDaNota\(c\) \{\n.*?^    \}\n", compras, "arquivosDaNota"),
        "%TEXTO_ARQUIVOS_NOTA%": achar(r"^    function textoArquivosDaNota\(c\) \{\n.*?^    \}\n", compras, "textoArquivosDaNota"),
        "%GUARDAR_NAO_IMPORTADAS%": achar(r"^    function guardarNaoImportadas\(conflitos\) \{\n.*?^    \}\n", compras, "guardarNaoImportadas"),
        "%DESCARTAR_NAO_IMPORTADA%": achar(r"^    function descartarNaoImportada\(c, daJanelinha\) \{\n.*?^    \}\n", compras, "descartarNaoImportada"),
        "%DESCARTAR%": achar(r"^    function descartar\(\) \{\n.*?^    \}\n", compra, "descartar"),
        "%NOTA_ITEM%": f"(function() {{\n{nota_bloco.replace('linha.', 'linhaItem.')}\n}})()",
        "%VIS_BAIXOU%": achar(r"// O custo baixou: o preço baixa junto\?\n\s*SuperficieCartao \{\n\s*visible: ([^\n]+)", linha_item, "visivel custoBaixou", 1).replace("linha.", "linhaItem."),
        # D22: o atalho agora passa a chave da nota (abrirPendencias(tela.compra ? tela.compra.chave : "")).
        "%TEM_ATALHO_PENDENCIAS%": "true" if ("pendenciasXml.abrirPendencias(" in compra and "Conferir pendências" in compra) else "false",
        "%VIS_CONFERIR_PENDENCIAS%": achar(r"visible: (tela\.rascunho && !!tela\.compra && tela\.compra\.pendentes > 0)\n\s*text: \"Conferir pendências",
                                           compra, "visible do botão Conferir pendências", 1),
        "%CLIQUE_CONFERIR_PENDENCIAS%": achar(r"text: \"Conferir pendências.*?onClicked: (pendenciasXml\.abrirPendencias\([^\n]*\))\n",
                                              compra, "onClicked do botão Conferir pendências", 1),
        "%SEM_RESOLVER_POR_ITEM%": "false" if resolver_antigo else "true",
        "%ONDE_RESOLVER%": ", ".join(resolver_antigo).replace('"', "'"),
        "%TEM_ATALHO_CONFERENCIA%": "true" if ("Conferir autorização…" in compra and "abrirConferenciaAoAbrir" in compra) else "false",
        "%TEM_COPIAR_CHAVE%": "true" if ("Copiar chave" in compra and "chaveSemEspacos.copy()" in compra) else "false",
        "%TEXTO%": achar(r"^    function texto\(n, um, varios\) \{\n.*?^    \}\n", cad, "texto"),
        "%CHEGOU%": achar(r"^    function chegouAPrevia\(r, oQue, opcoes\) \{\n.*?^    \}\n", cad, "chegouAPrevia"),
        "%ENTRA_E_FORA%": achar(r"^    // ---- O que entra e o que fica de fora ----\n.*?(?=^    // ---- Cadastrar ----\n)", cad,
                                "o que entra e o que fica de fora"),
        "%DEPOIS_IMPORTAR%": achar(r"^    function depoisDeImportar\(r\) \{\n.*?^    \}\n", cad, "depoisDeImportar")
                             .replace("ServicosDaTela.", "janelaFalsa."),
        "%ABRIR_PENDENCIAS%": achar(r"^    function abrirPendencias\(chaveNfe\) \{\n.*?^    \}\n", cad, "abrirPendencias")
                              .replace("ServicosDaTela.", "janelaFalsa."),
    }
    if FALTANDO:
        sys.exit("T108: o QML mudou e estes trechos não foram achados (o teste não monta QML quebrado): "
                 + "; ".join(FALTANDO))
    teste = TESTE
    for k, v in trocas.items():
        teste = teste.replace(k, v)
    sobrou = sorted(set(re.findall(r"%[A-Z_]+%", teste)))
    if sobrou:
        sys.exit("T108: marcadores sem troca no QML do teste: " + ", ".join(sobrou))
    pasta = tempfile.mkdtemp(prefix="rustinho-qml-t108-")
    try:
        mod = os.path.join(pasta, "falsos")
        os.makedirs(mod)
        with open(os.path.join(mod, "Api.qml"), "w", encoding="utf-8") as f:
            f.write(API)
        with open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8") as f:
            f.write(TEMA)
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module falsos\nsingleton Api 1.0 Api.qml\nsingleton Tema 1.0 Tema.qml\n")
        with open(os.path.join(pasta, "tst_t108.qml"), "w", encoding="utf-8") as f:
            f.write(teste)
        programa = runner()
        with open(os.path.join(pasta, "tst_versao.qml"), "w", encoding="utf-8") as f:
            f.write('import QtQuick\nimport QtTest\nTestCase { name: "Versao"; function test_qt() { verify(true) } }\n')
        qt = executar_qml(programa, pasta, "tst_versao.qml", os.environ.get("RUSTINHO_QT_ESPERADO"))
        executar_qml(programa, pasta, "tst_t108.qml", qt)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
