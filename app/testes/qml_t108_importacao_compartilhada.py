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
      023: ela vai ao abismo, com as frases curtas de 024/04 §3.4. Com erro, diz só quantos arquivos não entraram e traz
      o "Ver os motivos"; cada motivo (`errosImportacao`) e o que entrou (`resumoImportacao`) ficam na janelinha, inteiros
      (revisão 35, achado 1). Sem erro, o aviso é o resumo inteiro; com item a decidir, traz o "Conferir itens".
      A importação seguinte começa sem os motivos e troca o aviso no lugar (o mesmo assunto).
  A3 (FI-1 da opção nova): "Compras" prende "Fornecedores", na 1ª leitura e ao trazer de volta, com o porquê.
  A8  a linha das notas de compra aparece também só com as que não servem para Compras, e diz quantas.
  N5  o singular: "1 já existe" (as que já estavam em Compras).
  D22 (T038, porta única): a Compra com pendência mostra "Conferir pendências (N)" e o clique chama
      o assistente com a chave da nota pelo mediador da tela. Sem compra, a chave vai vazia.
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
    function chamar(comando, dados) {
        if (comando === "compras_espera_guardar") return {ok:true}
        return respostas.shift()
    }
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
import rustinho

TestCase {
    name: "T108"

    function initTestCase() { verify(ServicosDaTela.registrar(janelaFalsa)) }
    function cleanupTestCase() { ServicosDaTela.desregistrar(janelaFalsa) }

    QtObject {
        id: janelaFalsa
        property var retirados: []
        function retirarAviso(assunto) { retirados = retirados.concat(assunto) }
        property var avisos: []
        property var abertas: []
        property var abertasProps: []
        property var confirmacoes: []
        property bool guiarRetorno: false
        function avisar(texto, tipo, opcoes) { avisos.push(Object.assign({ texto: texto, tipo: tipo }, opcoes || {})) }
        function abrir(nome, propriedades) { abertas.push(nome); abertasProps.push({ nome: nome, props: propriedades || {} }) }
        function abrirFuncao(f) { abertas.push("funcao:" + f.id) }
        function guiar(campo, erro, depois) { return guiarRetorno }
        function confirmar(titulo, detalhe, acao, depois, tipo) {
            confirmacoes.push({ titulo: titulo, detalhe: detalhe, acao: acao, tipo: tipo })
        }
    }

    QtObject {
        id: telaInicioFalsa
%LEVAR_AVISO%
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

    // A pergunta de qual ficha do fornecedor vale (EscolherFornecedorNota.qml): guarda o que perguntou e a resposta espera.
    QtObject {
        id: escolhaFornecedor
        property var perguntas: []
        function conferir(lista, anteriores, fim) { perguntas.push({ lista: lista, anteriores: anteriores, fim: fim }) }
    }

    // A lista das notas de outro CNPJ mora em NotasDeOutroCnpj (qml_023_faixas a confere de verdade).
    QtObject {
        id: outras
        function refazerNoLugar(mudar) { mudar() }
    }
    QtObject {
        id: listaDasNotas
        function noMesmoLugar(mudar) { mudar() }
    }
    QtObject {
        id: janelaDosMotivos
        property int aberturas: 0
        function open() { ++aberturas }
    }

    QtObject {
        id: travaDescartar
        property bool running: false
        function restart() { running = true }
    }

    QtObject {
        id: tela
        property var janela: janelaFalsa
        property bool visible: true
        property bool importando: false
        property var arquivosDaEspera: []
        function lerEspera() { return false }
        property var itens: []
        property var pendentes: []
        property var arquivosSumidos: []
        property bool faltaCnpj: false
        property var naoImportadas: []
        property var errosImportacao: []
        property string resumoImportacao: ""
        function buscar() {}
        function nomeArquivo(a) { return a }
%CONFERIR_COMPRA%
%IMPORTAR%
%CHAVE_NOTA%
%ARQUIVOS_NOTA%
%CONTAR%
%FRASE_NAO_ENTRARAM%
%VER_MOTIVOS%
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
        property bool incluirOutroDestinatario: false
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
    function botaoPendenciasVisivel(rascunho, compra) {
        const tela = { rascunho: rascunho, compra: compra }
        return %VIS_CONFERIR_PENDENCIAS%
    }
    function clicarConferirPendencias(compra) {
        const tela = { compra: compra }
        %CLIQUE_CONFERIR_PENDENCIAS%
    }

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
        janelaFalsa.retirados = []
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
        escolhaFornecedor.perguntas = []
        tela.visible = true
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
        // O aviso só diz quantos não entraram; o motivo e o que entrou ficam na janelinha, inteiros.
        compare(a.texto, "1 arquivo não entrou.")
        compare(tela.errosImportacao, ["x.xml: XML alterado"])
        compare(tela.resumoImportacao, "2 notas importadas. 1 nota já estava aqui.")
        compare(a.botao, "Ver os motivos")
        a.acao()
        compare(janelaDosMotivos.aberturas, 1, "o botão abre os motivos")
        compare(janelaFalsa.retirados, ["importacao_de_notas"], "o aviso ficou repetido embaixo dos motivos")
        // Já tirados da lista, o botão de um aviso velho diz isso, em vez de abrir uma lista vazia.
        tela.errosImportacao = []
        a.acao()
        compare(janelaDosMotivos.aberturas, 1)
        compare(janelaFalsa.avisos[1].texto, "Estes arquivos já saíram da lista.")
    }

    function test_r35_a1_muitos_erros_todos_nos_motivos_e_o_aviso_curto() {
        const erros = []
        for (let i = 0; i < 9; ++i)
            erros.push("nota-" + i + ".xml: este arquivo não é uma nota fiscal eletrônica")
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: erros, conflitos: [] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, "9 arquivos não entraram.")
        compare(tela.errosImportacao.length, 9, "os 9, sem o '… e mais'")
        compare(tela.errosImportacao[8], erros[8])
        // A importação seguinte, sem erro, começa sem eles.
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "c" }, { id: "d" }], erros: [], conflitos: [] } }]
        tela.importar(["pasta"])
        compare(tela.errosImportacao.length, 0)
        compare(tela.resumoImportacao, "")
    }

    // Revisão 35, achado 1b: o resumo inteiro, com as 4 partes, num aviso só. As frases curtas cabem também no cartão de
    // reserva, na menor janela (qml_aviso_estados_016); nada fica para trás na tela.
    function test_r35_a1b_o_resumo_inteiro_num_aviso_so() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: [], conflitos: [],
                                              pecasCadastradas: 340, pendenciasIdentificacao: 25, jaEmCompras: 12 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        const a = janelaFalsa.avisos[0]
        compare(a.tipo, "ok")
        compare(a.texto, "2 notas importadas. 340 peças novas. 25 itens a decidir. 12 notas já estavam aqui.")
        // Há o que fazer: o botão o segura até o clique, e leva ao assistente mesmo com a tela fechada.
        compare([a.botao, a.destino.funcao], ["Conferir itens", "TelaPendenciasXml"])
        compare(tela.errosImportacao.length, 0)
        compare(tela.resumoImportacao, "")
    }

    // Com uma nota, a Compra abre por cima; o resumo diz o que ela não mostra.
    function test_r35_a1b_uma_nota_abre_a_compra_e_o_aviso_diz_o_resto() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [], jaEmCompras: 1,
                                              pecasCadastradas: 1 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, "1 nota importada. 1 peça nova. 1 nota já estava aqui.")
        verify(!janelaFalsa.avisos[0].botao)
        // Só ela: a Compra aberta já diz que entrou.
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "b" }], erros: [], conflitos: [] } }]
        tela.importar(["pasta"])
        compare([janelaFalsa.abertas.length, janelaFalsa.avisos.length], [2, 1])
    }

    // A nota de outro CNPJ entra na conta, uma vez, mesmo repetida em dois arquivos.
    function test_023_nota_de_outro_cnpj_no_resumo() {
        const c = n => ({ arquivo: n + ".xml", numero: "7", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "A" })
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: [], conflitos: [c("a"), c("b")] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, "2 notas importadas. 1 nota é de outro CNPJ e não entrou.")
        compare(conflitoCnpj.mostrados.length, 1)
    }

    function test_r35_a1b_uma_parte_so() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: [], conflitos: [] } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        compare(janelaFalsa.avisos[0].texto, "2 notas importadas.")
        compare(tela.resumoImportacao, "")
    }

    // Com erro, o que entrou espera com os motivos; a importação seguinte, sem erro, começa limpa e troca o aviso no lugar.
    function test_r35_a1b_com_erro_o_resumo_vai_com_os_motivos() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["x.xml: falha"],
                                              conflitos: [], pecasCadastradas: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos[0].tipo, "erro")
        compare(tela.resumoImportacao, "2 notas importadas. 2 peças novas.")
        Api.respostas = [{ ok: true, dados: { compras: [], erros: [], conflitos: [], jaEmCompras: 1 } }]
        tela.importar(["pasta"])
        compare(tela.resumoImportacao, "")
        compare(janelaFalsa.avisos[1].texto, "1 nota já estava aqui.")
        verify(janelaFalsa.avisos[0].assunto !== "" && janelaFalsa.avisos[0].assunto === janelaFalsa.avisos[1].assunto)
    }

    // O emitente tem mais de uma ficha de fornecedor: nada entra nem é avisado antes da escolha, e a mesma lista volta ao
    // núcleo com a ficha escolhida. Fechar a pergunta, ou já ter saído da tela, não importa.
    function test_fornecedor_com_duas_fichas_pergunta_antes_data() {
        return [{ tag: "escolheu", fichas: { "11222333000181": "f2" }, entra: true },
                { tag: "fechou a pergunta", fichas: null, entra: false },
                { tag: "saiu da tela", fichas: { "11222333000181": "f2" }, saiu: true, entra: false }]
    }
    function test_fornecedor_com_duas_fichas_pergunta_antes(d) {
        const grupos = [{ documento: "11222333000181", nome: "Fornecedor A", fichas: [{ id: "f1" }, { id: "f2" }] }]
        Api.respostas = [{ ok: true, dados: { fornecedoresConferir: grupos } },
                         { ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [], jaEmCompras: 1 } }]
        tela.importar(["a.xml", "b.xml"])
        compare(escolhaFornecedor.perguntas.map(p => p.lista), [grupos])
        compare([janelaFalsa.avisos.length, janelaFalsa.abertas.length, tela.importando], [0, 0, false], "antes da escolha")
        compare(Api.gravacoesDemoradas.map(g => g.dados.fornecedoresEscolhidos), [undefined])
        tela.visible = !d.saiu
        escolhaFornecedor.perguntas[0].fim(d.fichas)
        compare(Api.gravacoesDemoradas.length, d.entra ? 2 : 1)
        compare(janelaFalsa.abertas, d.entra ? ["TelaCompra"] : [])
        compare(janelaFalsa.avisos.length, d.entra ? 1 : 0)
        verify(!tela.importando)
        if (d.entra)
            compare([Api.gravacoesDemoradas[1].comando, Api.gravacoesDemoradas[1].dados.caminhos,
                     Api.gravacoesDemoradas[1].dados.fornecedoresEscolhidos],
                    ["compra_importar", ["a.xml", "b.xml"], d.fichas])
    }

    function test_n1_uma_nota_e_as_que_ja_estavam() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [], jaEmCompras: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        compare(janelaFalsa.avisos[0].texto, "1 nota importada. 2 notas já estavam aqui.")
    }

    function test_n1_so_as_que_ja_estavam() {
        Api.respostas = [{ ok: true, dados: { compras: [], erros: [], conflitos: [], jaEmCompras: 3 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].texto, "3 notas já estavam aqui.")
    }

    function test_t111_aviso_pecas_cadastradas_e_pendencias_uma_mensagem_so() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }], erros: [], conflitos: [],
                                              pecasCadastradas: 3, pendenciasIdentificacao: 1 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.abertas, ["TelaCompra"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "ok")
        compare(janelaFalsa.avisos[0].texto, "1 nota importada. 3 peças novas. 1 item a decidir.")
    }

    function test_t111_singular_e_plural_com_erro() {
        Api.respostas = [{ ok: true, dados: { compras: [{ id: "a" }, { id: "b" }], erros: ["z.xml: falha"],
                                              conflitos: [], pecasCadastradas: 1, pendenciasIdentificacao: 2 } }]
        tela.importar(["pasta"])
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        compare(janelaFalsa.avisos[0].tipo, "erro")
        compare(tela.resumoImportacao, "2 notas importadas. 1 peça nova. 2 itens a decidir.")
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
        clicarConferirPendencias({})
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
        compare(janelaFalsa.avisos[0].texto, "2 notas importadas. 2 peças novas. 1 item a decidir.")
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
        telaInicioFalsa.levar({ funcao: "compras", vista: "aguardando_autorizacao", alvo: "" }, { id: "fiscal_notas" })
        compare(janelaFalsa.abertasProps.length, 1)
        compare(janelaFalsa.abertasProps[0].nome, "TelaCompras")
        compare(janelaFalsa.abertasProps[0].props.filtro, "aguardando_autorizacao")

        telaInicioFalsa.levar({ funcao: "compras", vista: "aguardando_autorizacao", alvo: "cp-unica" }, { id: "fiscal_notas" })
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
        compare(linhaCompraFalsa.textoSituacao(), "Bloqueada")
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
        verify(%TEM_ATALHO_CONFERENCIA%, "TelaCompra.qml deve oferecer conferência entre as abas e o quadro")
        verify(%TEM_COPIAR_CHAVE%, "TelaCompra.qml deve oferecer botão Copiar chave no painel de conferência")
    }

    function test_d_img_1_deduplica_nota_repetida_em_dois_arquivos() {
        tela.guardarNaoImportadas([
            { arquivo: "498752-nfe.xml", numero: "803058", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "UNIVERSAL" },
            { arquivo: "498752-nfe (1).xml", numero: "803058", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "UNIVERSAL" }
        ])
        compare(tela.naoImportadas.length, 1, "D-IMG-1: mesma nota em dois arquivos conta uma única vez")
        compare(tela.naoImportadas[0].arquivos.length, 2, "D-IMG-1: preserva os dois arquivos agrupados")
        compare(tela.naoImportadas[0].arquivo, "498752-nfe.xml, 498752-nfe (1).xml", "D-IMG-1: nenhum dos dois nomes some")
        compare(conflitoCnpj.mostrados.length, 1)
    }

    function test_t054_c2_r7_duplo_clique_descartar_nao_remove_segunda_nota() {
        tela.guardarNaoImportadas([
            { arquivo: "a.xml", numero: "101", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "A" },
            { arquivo: "b.xml", numero: "102", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "B" },
            { arquivo: "c.xml", numero: "103", serie: "1", emitenteDocumento: "11", destinatarioDocumento: "22", emitenteNome: "C" }
        ])
        compare(tela.naoImportadas.length, 3)
        tela.descartarNaoImportada(tela.naoImportadas[0])
        compare(tela.naoImportadas.length, 2)
        compare(janelaFalsa.avisos.pop().texto, "A nota 101 foi descartada.")
        verify(travaDescartar.running)
        // Segundo clique imediato durante a janela de 400 ms é bloqueado (na lista e na janelinha).
        tela.descartarNaoImportada(tela.naoImportadas[0])
        tela.descartarNaoImportada(tela.naoImportadas[0])
        compare(tela.naoImportadas.length, 2, "T054-C2-R7: clique duplo rápido não pode descartar a nota seguinte")
        compare(janelaFalsa.avisos.length, 0, "disse que descartou, e não descartou")
        // Após a janela de 400 ms, descartar pela janelinha remove a nota e também rearma a trava.
        travaDescartar.running = false
        tela.descartarNaoImportada(tela.naoImportadas[0])
        compare(tela.naoImportadas.length, 1)
        verify(travaDescartar.running, "T054-C2-R7: descarte pela janelinha também rearma trava pós-fechamento")
        tela.descartarNaoImportada(tela.naoImportadas[0])
        compare(tela.naoImportadas.length, 1, "T054-C2-R7: clique imediato na lista após fechar janelinha fica bloqueado")
    }

    function test_t110_p2_p3_depois_de_importar_sem_espaco_e_sem_nada_novo() {
        painel.depoisDeImportar({ ok: true, dados: { clientes: 0, fornecedores: 0, pecas: 0, codigosLigados: 2, compras: 1 } })
        wait(20)
        compare(janelaFalsa.avisos.length, 1, JSON.stringify(janelaFalsa.avisos))
        const txt = janelaFalsa.avisos[0].texto
        verify(txt.indexOf("Nada novo") < 0, "N5.1: não pode dizer Nada novo quando há compras: " + txt)
        verify(!txt.startsWith(" "), "T110-P3: não pode começar com espaço: '" + txt + "'")
        compare(txt, "2 códigos de fornecedor ligados às peças. 1 nota de compra foi para Compras, em rascunho.", "T110-P3: singular correto para 1 nota")
        // 023: falta conferir e lançar, então o aviso fica até o clique e leva lá.
        compare([janelaFalsa.avisos[0].tipo, janelaFalsa.avisos[0].botao, janelaFalsa.avisos[0].destino.funcao], ["acao", "Abrir Compras", "TelaCompras"])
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
            r"^Totals: 37 passed, 0 failed, 0 skipped, 0 blacklisted,", r.stdout, re.M):
        sys.exit("T108: resultado incompleto")
    return qt


def main():
    destinos = open(os.path.join(RAIZ, "app", "qml", "DestinosDosAvisos.qml"), encoding="utf-8").read()
    compras = open(os.path.join(RAIZ, "app", "qml", "TelaCompras.qml"), encoding="utf-8").read()
    linha_compra = open(os.path.join(RAIZ, "app", "qml", "LinhaCompra.qml"), encoding="utf-8").read()
    compra = open(os.path.join(RAIZ, "app", "qml", "TelaCompra.qml"), encoding="utf-8").read()
    linha_item = open(os.path.join(RAIZ, "app", "qml", "LinhaItemCompra.qml"), encoding="utf-8").read()
    cad = open(os.path.join(RAIZ, "app", "qml", "ImportarCadastros.qml"), encoding="utf-8").read()
    resolver_antigo = resolver_por_item(os.path.join(RAIZ, "app", "qml"))
    nota_bloco = achar(r"Nota \{\n\s*visible: text !== \"\"\n\s*text: \{\n(.*?)\n\s*\}\n\s*font\.pixelSize: Tema\.letra\.apoio\.pixelSize", linha_item, "nota do item", 1)
    situacao_bloco = achar(r"readonly property string textoSituacao: \{\n(.*?)\n    \}\n", linha_compra, "textoSituacao", 1)
    trocas = {
        "%LEVAR_AVISO%": achar(r"^    function levar\(botao, aviso\) \{\n.*?^    \}\n", destinos, "levar"),
        "%TEXTO_SITUACAO_COMPRA%": f"(function() {{\n{situacao_bloco}\n}})()",
        "%CONFERIR_COMPRA%": achar(r"^    function conferirCompra\(indice\) \{\n.*?^    \}\n", compras, "conferirCompra"),
        "%IMPORTAR%": achar(r"^    function importar\(arquivos, fornecedores\) \{\n.*?^    \}\n", compras, "importar"),
        "%CHAVE_NOTA%": achar(r"^    function chaveDaNota\(c\) \{\n.*?^    \}\n", compras, "chaveDaNota"),
        "%ARQUIVOS_NOTA%": achar(r"^    function arquivosDaNota\(c\) \{\n.*?^    \}\n", compras, "arquivosDaNota"),
        "%CONTAR%": achar(r"^    function contar\(quantos, um, varios\) \{[^\n]*\}\n", compras, "contar"),
        "%FRASE_NAO_ENTRARAM%": achar(r"^    function fraseDosQueNaoEntraram\(\) \{\n.*?^    \}\n", compras, "fraseDosQueNaoEntraram"),
        "%VER_MOTIVOS%": achar(r"^    function verMotivos\(\) \{\n.*?^    \}\n", compras, "verMotivos"),
        "%GUARDAR_NAO_IMPORTADAS%": achar(r"^    function guardarNaoImportadas\(conflitos, jaVistas\) \{\n.*?^    \}\n", compras, "guardarNaoImportadas"),
        "%DESCARTAR_NAO_IMPORTADA%": achar(r"^    function descartarNaoImportada\(c\) \{\n.*?^    \}\n", compras, "descartarNaoImportada"),
        "%DESCARTAR%": achar(r"^    function descartar\(\) \{\n.*?^    \}\n", compra, "descartar"),
        "%NOTA_ITEM%": f"(function() {{\n{nota_bloco.replace('linha.', 'linhaItem.')}\n}})()",
        "%VIS_BAIXOU%": achar(r"// O custo baixou: o preço baixa junto\?\n\s*SuperficieCartao \{\n\s*visible: ([^\n]+)", linha_item, "visivel custoBaixou", 1).replace("linha.", "linhaItem."),
        # D22 e TEL-23. A compra chama o mesmo mediador, sem montar a janela da importação.
        "%TEM_ATALHO_PENDENCIAS%": "true" if ('ServicosDaTela.abrir("TelaPendenciasXml"' in compra
                                            and "Conferir pendências" in compra and "ImportarCadastros {" not in compra) else "false",
        "%VIS_CONFERIR_PENDENCIAS%": achar(r"visible: (tela\.rascunho && !!tela\.compra && tela\.compra\.pendentes > 0)\n\s*text: \"Conferir pendências",
                                           compra, "visible do botão Conferir pendências", 1),
        "%CLIQUE_CONFERIR_PENDENCIAS%": achar(r"text: \"Conferir pendências.*?onClicked: (ServicosDaTela\.abrir\([^\n]*\))\n",
                                              compra, "onClicked do botão Conferir pendências", 1)
                                              .replace("ServicosDaTela.", "janelaFalsa."),
        "%SEM_RESOLVER_POR_ITEM%": "false" if resolver_antigo else "true",
        "%ONDE_RESOLVER%": ", ".join(resolver_antigo).replace('"', "'"),
        "%TEM_ATALHO_CONFERENCIA%": "true" if ("Registrar conferência" in compra and "onClicked: tela.abrirConferencia()" in compra and "abrirConferenciaAoAbrir" in compra) else "false",
        "%TEM_COPIAR_CHAVE%": "true" if ("Copiar chave" in compra and "chaveSemEspacos.copy()" in compra) else "false",
        "%TEXTO%": achar(r"^    function texto\(n, um, varios\) \{\n.*?^    \}\n", cad, "texto"),
        "%CHEGOU%": achar(r"^    function chegouAPrevia\(r, oQue, opcoes\) \{\n.*?^    \}\n", cad, "chegouAPrevia"),
        "%ENTRA_E_FORA%": achar(r"^    // ---- O que entra e o que fica de fora ----\n.*?(?=^    // ---- Cadastrar ----\n)", cad,
                                "o que entra e o que fica de fora"),
        "%DEPOIS_IMPORTAR%": achar(r"^    function depoisDeImportar\(r\) \{\n.*?^    \}\n", cad, "depoisDeImportar")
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
        # O nome do módulo é o do programa: o ServicosDaTela de verdade o importa.
        mod = os.path.join(pasta, "rustinho")
        os.makedirs(mod)
        with open(os.path.join(mod, "Api.qml"), "w", encoding="utf-8") as f:
            f.write(API)
        with open(os.path.join(mod, "Tema.qml"), "w", encoding="utf-8") as f:
            f.write(TEMA)
        shutil.copyfile(os.path.join(RAIZ, "app", "base", "ServicosDaTela.qml"), os.path.join(mod, "ServicosDaTela.qml"))
        with open(os.path.join(mod, "qmldir"), "w", encoding="utf-8") as f:
            f.write("module rustinho\nsingleton Api 1.0 Api.qml\nsingleton Tema 1.0 Tema.qml\n")
            f.write("singleton ServicosDaTela 1.0 ServicosDaTela.qml\n")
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
