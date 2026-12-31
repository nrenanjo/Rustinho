#!/usr/bin/env python3
"""T101 C1. Prova o singleton real com atendentes de teste e trechos reais do Main."""

import os
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

CASOS = [['atualizarEstado', '', 'false'], ['limparBuscaAntes', 'daSeta', 'false'], ['podeGerente', 'acao, consulta', 'false'], ['mesclarRascunho', 'base, anotado, atual', 'null'], ['guiar', 'campo, motivo, aoVoltar, textoSatisfeito, fim', 'false'], ['guiaDestacar', 'item, rolagem, aoChegar, acesos', 'false'], ['concluirGuia', 'satisfeito', 'false'], ['iniciarValidacaoProgressiva', 'telaOrigem, obterPendencias', 'false'], ['ehReferenciaInconsistente', 'r', 'false'], ['oferecerReferencia', 'r, janelinha, aoVoltar, comMotivo', 'false'], ['janelinhaViva', 'p', 'false'], ['janelinhaFechando', 'p', 'false'], ['conferirToqueAgora', '', 'false'], ['abrir', 'tela, propriedades', 'undefined'], ['voltar', '', 'undefined'], ['retornar', 'daSeta', 'undefined'], ['substituir', 'tela, propriedades', 'undefined'], ['trocarPara', 'tela, propriedades', 'undefined'], ['abrirFuncao', 'item', 'undefined'], ['entrou', '', 'undefined'], ['trocarUsuario', 'aceitouPerda', 'undefined'], ['pedirSaida', 'tipo', 'undefined'], ['avisar', 'texto, tipo', 'undefined'], ['avisarVersoesConcorrentes', 'meus', 'undefined'], ['comGerente', 'acao, depois, desistiu', 'undefined'], ['comGerenteVarias', 'acoes, oQue, depois, desistiu', 'undefined'], ['chamarGerente', 'comando, dados, depois, chave', 'undefined'], ['chamarGerenteDemorado', 'comando, dados, texto, depois, chave', 'undefined'], ['confirmarSaidaTrabalhoDesativado', 'descricao, aoVoltar, alterado', 'undefined'], ['descartarTrabalhoDesativado', 'trabalhoId, descricao, depois, baixaConcluida', 'undefined'], ['retomarTrabalho', 'item', 'undefined'], ['retomarTrabalhoDesativado', 'item, motivo, depois', 'undefined'], ['escolherDoRascunho', 'conflitos, aoEscolher, aoDesistir', 'undefined'], ['confirmar', 'titulo, mensagem, textoBotao, funcao, tipo, enterConfirma', 'undefined'], ['confirmarComManter', 'titulo, mensagem, textoBotao, funcao, tipo, textoManter', 'undefined'], ['confirmarComOutro', 'titulo, mensagem, textoBotao, funcao, textoOutro, aoOutro, aoDesistir', 'undefined'], ['confirmarDescarteOuAnotar', 'titulo, mensagem, aoDescartar, anotar', 'undefined'], ['confirmarDescarteOuAnotarNaJanelinha', 'titulo, mensagem, janelinha, aoDescartar, anotar, noRascunhoDaTela', 'undefined'], ['rolarSuave', 'area, destinoY, opcoes', 'undefined'], ['rolarAteItem', 'area, item, folga, aoTerminar, aoAtualizar', 'undefined'], ['rolarAteIndice', 'lista, indice, modo, aoTerminar', 'undefined'], ['guiaAcender', 'acesos', 'undefined'], ['guiaIniciarRecargaLista', '', 'undefined'], ['guiaAtualizarRegistro', 'novoItem', 'undefined'], ['destacarAlvo', 'item, rolagem, aoChegar', 'undefined'], ['guiaOrientar', 'texto, titulo', 'undefined'], ['guiaFalhou', 'mensagem', 'undefined'], ['abandonarGuia', 'g', 'undefined'], ['reavaliarValidacaoProgressiva', 'telaOrigem, imediato', 'undefined'], ['encerrarValidacaoProgressiva', 'telaOrigem', 'undefined'], ['registrarJanelinha', 'p, aberta', 'undefined'], ['marcarFechando', 'p, fechando', 'undefined'], ['anotarToqueNoBotao', '', 'undefined'], ['registrarToqueNoBotao', 'botao', 'undefined'], ['lerCodigo', 'depois', 'undefined'], ['registrarQueda', 'ids', 'false'], ['limparAvisoQueda', '', 'undefined'], ['anotarFocoAdiado', 'nome', 'undefined']]
PROPRIEDADES = [['estado', 'var', '({})'], ['rascunhosDaQueda', 'var', '[]'], ['quedaConferida', 'bool', 'false'], ['guiaAtiva', 'var', 'null'], ['validacaoAtiva', 'var', 'null'], ['retornandoDeF11', 'bool', 'false'], ['movimentoAtivo', 'bool', 'false'], ['janelinhasAbertas', 'var', '[]'], ['fechandoParaGuia', 'bool', 'false'], ['janelinhasFechando', 'var', '[]'], ['descidaAnimando', 'bool', 'false'], ['descartandoCliqueNaLista', 'bool', 'false'], ['conferindoLinhaDoToque', 'bool', 'false'], ['descartandoCliqueNoMovimento', 'bool', 'false'], ['temJanelinhaAberta', 'bool', 'false'], ['textosDaTela', 'bool', 'false'], ['medirMovimento', 'bool', 'false'], ['activeFocusItem', 'Item', 'null']]
ROLAGENS = ['temRolagemPorItem', 'temRolagemSuave', 'temRolagemPorIndice']
CASOS.append(['orientarVariacao', 'ativa', 'undefined'])
CASOS.append(['preservarCopiaDeTrabalho', 'dados', 'false'])
CASOS.append(['retirarAviso', 'assunto', 'undefined'])
CASOS.append(['janelinhasDaoLugar', '', 'true'])
CASOS.append(['pedirReabertura', '', 'undefined'])
CASOS.append(['abrirBuscaLivreF11', '', 'undefined'])
PROPRIEDADES.append(['abismoServe', 'bool', 'false'])
PROPRIEDADES.append(['vaoAndando', 'bool', 'false'])
PROPRIEDADES.append(['corteDosAvisos', 'real', '0'])

QML = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "T101ServicosDaTela"
    readonly property var casos: @CASOS_QML@
    readonly property var propriedades: @PROPRIEDADES_QML@
    readonly property var rolagens: @ROLAGENS_QML@
    property int callbacks: 0
    property int chamadasParciais: 0

    Item { id: campo }
    QtObject {
        id: telasC6
        property var trabalhos: ({meus: [{id:"antigo"}, {id:"interrompido"}]})
        property var daQueda: ["interrompido"]
        property var lista: []
        @INICIO_CONTINUAR@
        @RASCUNHOS_VOLTAR@
    }
    QtObject {
        id: destinoC6
        property var chamadas: []
        function limparAvisoQueda() { chamadas.push("limpar") }
        function retomarTrabalho(item) { chamadas.push(item.id) }
        function voltar() { chamadas.push("voltar") }
        function abrir(tela, dados) { chamadas.push([tela, dados.pessoaId, dados.papel]) }
        function abandonarGuia(guia) { chamadas.push(guia.nome) }
    }
    Component {
        id: caixaC7
        QtObject {
            property var guia: null
            @C7_GERACAO@
        }
    }
    QtObject {
        id: pessoasC8
        property var itens: [{id:"fornecedor"}]
        property string papel: "fornecedor"
        @C8_ABRIR@
        @C8_NOVA@
    }
    QtObject {
        id: cadastroC8
        property string trabalhoDesativadoId: ""
        property bool alterado: false
        function conferirAlteracao() {}
        @C8_SAIR@
    }
    SignalSpy { id: foco; signalName: "activeFocusItemChanged" }
    QtObject {
        id: destinoC9
        property var chamadas: []
        property var janelinhasAbertas: []
        function janelinhaViva(j) { return j.viva }
        function abrir(tela, dados) { chamadas.push([tela, dados.produtoId || ""]) }
        function voltar() { chamadas.push("voltar") }
        function chamarGerente(comando, dados, depois, chave) {
            chamadas.push([comando, dados.produtoId, dados.quantidade, dados.motivo, chave])
            depois({ok:false})
        }
    }
    Item {
        id: ajuste
        property string produtoId: "item"
        property string chave: "ajuste1"
        property var motivo: ({texto:"contagem"})
        property var quantidade: ({texto:"3"})
        property var resposta: null
        function depoisDeAjustar(r) { resposta = r }
        @C9_AJUSTE@
    }
    QtObject {
        id: pecasC9
        property var pecas: ({count:1, get:(i) => ({id:"item"})})
        property string textoDaLista: "filtro"
        readonly property LayaNaBusca laya: LayaNaBusca {}
        @C9_ABRIR@
        @C9_NOVA@
        @C9_XML@
    }
    QtObject {
        id: fichaC9
        property string trabalhoDesativadoId: ""
        property bool alterado: false
        function conferirAlteracao() {}
        @C9_FICHA@
    }
    QtObject {
        id: estoqueC9
        property var conteudo: ({item: null})
        property var voltaCompra: null
        property string secao: "comprar"
        @C9_ESTOQUE@
    }
    QtObject {
        id: comprasC10
        property var itens: [{id:"pedido"}]
        property bool rascunho: true
        property var compra: ({podeLancar:false, motivoBloqueio:"Impedido"})
        property var lista: ({posicaoDoItem: i => ListView.Contain,
                              positionViewAtIndex: (i, modo) => destinoC10.chamadas.push(["local", i])})
        property int cartao: -1
        function abrirItem(i) { cartao = i }
        @C10_ABRIR@
        @C10_CONFERIR@
        @C10_LANCAR@
    }
    QtObject {
        id: destinoC10
        property var chamadas: []
        function abrir(tela, dados) { chamadas.push([tela, dados.compraId, !!dados.abrirConferenciaAoAbrir]) }
        function avisar(texto, tipo) { chamadas.push([texto, tipo]) }
        function rolarAteIndice(lista, i, modo) { chamadas.push(["rolagem", i]) }
    }
    SignalSpy { id: abertas; signalName: "janelinhasAbertasChanged" }

    QtObject {
        id: parcial
        function avisar(texto, tipo) {
            teste.chamadasParciais++
        }
        function chamarGerente(comando, dados, depois, chave) {
            teste.chamadasParciais++
            depois(dados)
        }
    }

    Item {
        id: falso
        @PROPRIEDADES_FALSO@
        // A tela recebe o corte que vale para ela (nenhum, com o vão no pé da janela).
        readonly property real corteParaATela: corteDosAvisos
        property var retorno
        property var ultima
        property int chamadas: 0
        function receber(nome, args, receptor) {
            chamadas++
            ultima = { nome: nome, args: Array.from(args), receptor: receptor }
            return retorno
        }
        @FUNCOES_FALSO@
    }

    Component {
        id: leitor
        QtObject {
            @BINDINGS@
        }
    }

    Component {
        id: raiz
        Item {
            id: janela
            property bool abriuComServico: false
            property bool tinhaServicoAoMaximizar: false
            property bool textosDaTela: false
            property var estado: ({ origem: "Main" })
            property var rascunhosDaQueda: []
            property bool quedaConferida: false
            property int focosAdiados: 0
            property string ultimoFocoAdiado: ""
            property var passos: []
            onQuedaConferidaChanged: passos.push(["conferida", rascunhosDaQueda.length])
            onRascunhosDaQuedaChanged: passos.push(["ids", quedaConferida])
            function showMaximized() { tinhaServicoAoMaximizar = ServicosDaTela.estado === estado }
            function abrirBanco() { abriuComServico = ServicosDaTela.estado === estado }
            function anotarDesenho() {}
            function marcarDiagnostico(texto) {}
            @MAIN@
        }
    }

    function initTestCase() {
        verify(typeof ServicosDaTela !== "undefined", "T101_SINGLETON_AUSENTE")
        for (const nome of ["registrar", "desregistrar"].concat(casos.map(c => c[0])))
            verify(typeof ServicosDaTela[nome] === "function", "T101_FUNCAO_AUSENTE:" + nome)
    }

    function init() {
        callbacks = 0
        chamadasParciais = 0
        falso.chamadas = 0
        verify(!ServicosDaTela.disponivel)
    }

    function cleanup() {
        ServicosDaTela.desregistrar(destinoC10)
        ServicosDaTela.desregistrar(destinoC9)
        ServicosDaTela.desregistrar(destinoC6)
        ServicosDaTela.desregistrar(falso)
        ServicosDaTela.desregistrar(parcial)
        foco.target = null
        abertas.target = null
        Api.tratarRespostaTrabalho = null
    }

    function callback() { callbacks++; return true }

    function argumentos(n) {
        return [campo, { aoTerminar: callback, aoAtualizar: callback }, callback,
                callback, "opcional", true, callback].slice(0, n)
    }

    function neutro(caso) {
        if (caso[2] === "false")
            return false
        if (caso[2] === "true")
            return true
        if (caso[2] === "null")
            return null
        return undefined
    }

    function verificarPropriedadesNeutras(s) {
        for (const [nome, , esperado] of propriedades) {
            const v = s[nome]
            if (esperado === "({})")
                verify(v !== null && typeof v === "object" && Object.keys(v).length === 0, nome)
            else if (esperado === "[]")
                verify(Array.isArray(v) && v.length === 0, nome)
            else
                verify(v === (esperado === "false" ? false : esperado === "0" ? 0 : null), nome)
        }
        for (const nome of rolagens)
            verify(s[nome] === false, nome)
    }

    function test_01_contrato() {
        const s = ServicosDaTela
        verificarPropriedadesNeutras(s)
        const geracao = s.geracao
        verify(s.registrar(null) === false)
        s.desregistrar(null)
        compare(s.geracao, geracao)
        for (const c of casos)
            verify(s[c[0]](...argumentos(c[1])) === neutro(c), c[0])
        compare(callbacks, 0)

        verify(s.registrar(parcial))
        verify(s.disponivel)
        verificarPropriedadesNeutras(s)
        for (const c of casos) {
            if (c[0] !== "avisar" && c[0] !== "chamarGerente")
                verify(s[c[0]](...argumentos(c[1])) === neutro(c), c[0])
        }
        wait(0)
        compare(chamadasParciais, 0, "nenhuma chamada anterior foi enfileirada")
        compare(callbacks, 0)
        verify(s.avisar("teste", "info") === undefined)
        const dados = { id: 7 }
        let recebido = null
        verify(s.chamarGerente("teste", dados, r => { recebido = r }) === undefined)
        verify(recebido === dados, "callback síncrono e resposta intacta")
        compare(chamadasParciais, 2)
        s.desregistrar(parcial)
        verificarPropriedadesNeutras(s)
    }

    function test_mor15_rolagem_da_ficha() {
        const s = ServicosDaTela
        const area = {contentY:0, height:240, contentHeight:860, contentItem:{}}
        const campo = {height:42, y:260, mapToItem:(item,x,y)=>({y:campo.y})}
        const retornos = []
        const fim = movido => retornos.push(movido)
        verify(s.registrar(parcial))
        s.rolarAteCampo(area,null,fim)
        compare(retornos,[])
        s.rolarAteCampo(area,campo,fim)
        compare(area.contentY,140)
        campo.y=170
        s.rolarAteCampo(area,campo,fim)
        compare(area.contentY,140)
        campo.y=820
        s.rolarAteCampo(area,campo,fim)
        compare(area.contentY,620)
        campo.y=12
        s.rolarAteCampo(area,campo,fim)
        compare(area.contentY,0)
        compare(retornos,[false,false,false,false])
        s.desregistrar(parcial)
        verify(s.registrar(falso))
        s.rolarAteCampo(area,campo,fim)
        compare(falso.ultima.nome,"rolarAteItem")
        compare(falso.ultima.args.slice(0,3),[area,campo,120])
        verify(falso.ultima.args[3]===fim)
        compare(retornos.length,4)
        s.desregistrar(falso)
    }

    function test_02_encaminhamento() {
        const s = ServicosDaTela
        verify(s.registrar(falso))
        const respostas = [true, false, null, undefined, { resultado: 12 }]
        let i = 0
        for (const [nome, n] of casos) {
            for (const quantidade of (n ? [n, n - 1] : [0])) {
                const args = argumentos(quantidade)
                falso.retorno = respostas[i % respostas.length]
                i++
                verify(s[nome](...args) === falso.retorno, nome + " retorno")
                compare(falso.chamadas, i, nome + " síncrono")
                compare(falso.ultima.nome, nome)
                verify(falso.ultima.receptor === falso, nome + " receptor")
                compare(falso.ultima.args.length, args.length, nome + " aridade")
                for (let j = 0; j < args.length; j++)
                    verify(falso.ultima.args[j] === args[j], nome + " argumento " + j)
            }
        }
        for (const nome of rolagens)
            verify(s[nome] === true, nome)
        compare(callbacks, 0)
        s.desregistrar(falso)
    }

    function test_03_reatividade() {
        const s = ServicosDaTela
        const tela = createTemporaryObject(leitor, teste)
        verify(tela !== null)
        verificarPropriedadesNeutras(tela)
        foco.target = s
        abertas.target = s
        verify(s.registrar(falso))
        foco.clear()
        abertas.clear()
        for (const [nome, tipo, neutro] of propriedades) {
            if (tipo === "bool")
                falso[nome] = true
            else if (tipo === "Item")
                falso[nome] = campo
            else if (tipo === "real")
                falso[nome] = 321
            else
                falso[nome] = neutro === "[]" ? [campo] : { tela: campo }

            verify(tela[nome] === falso[nome], nome + " identidade e notificação")
        }
        compare(foco.count, 1)
        compare(abertas.count, 1)
        for (const nome of rolagens)
            verify(tela[nome] === true, nome)

        const geracao = s.geracao
        verify(s.registrar(falso))
        verify(!s.registrar(parcial))
        s.desregistrar(parcial)
        compare(s.geracao, geracao)
        Qt.callLater(() => {
            if (s.disponivel && s.geracao === geracao)
                s.avisar("ação da geração antiga")
        })
        s.desregistrar(falso)
        verificarPropriedadesNeutras(tela)
        verify(s.registrar(parcial))
        verify(s.geracao > geracao)
        falso.estado = { tela: null }
        verificarPropriedadesNeutras(tela)
        wait(0)
        compare(chamadasParciais, 0)
        s.desregistrar(parcial)
    }

    function test_c7_caixa_destruido_so_encerra_a_guia_da_mesma_janela() {
        destinoC6.chamadas = []
        verify(ServicosDaTela.registrar(destinoC6))
        const primeiro = caixaC7.createObject(teste, {guia:{nome:"primeira"}})
        primeiro.destroy()
        tryVerify(() => destinoC6.chamadas.length === 1)
        const anterior = caixaC7.createObject(teste, {guia:{nome:"antiga"}})
        ServicosDaTela.desregistrar(destinoC6)
        verify(ServicosDaTela.registrar(destinoC6))
        anterior.destroy()
        const atual = caixaC7.createObject(teste, {guia:{nome:"atual"}})
        atual.destroy()
        tryVerify(() => destinoC6.chamadas.includes("atual"))
        compare(destinoC6.chamadas, ["primeira", "atual"])
    }
    function test_c10_abrir_e_conferir() {
        destinoC10.chamadas = []
        comprasC10.abrirCompra(0)
        verify(ServicosDaTela.registrar(destinoC10))
        comprasC10.abrirCompra(-1)
        comprasC10.abrirCompra(0)
        comprasC10.conferirCompra(0)
        compare(destinoC10.chamadas, [["TelaCompra","pedido",false],["TelaCompra","pedido",true]])
    }
    function test_c10_bloqueio_e_item_pendente() {
        destinoC10.chamadas = []
        comprasC10.lancar()
        verify(ServicosDaTela.registrar(destinoC10))
        comprasC10.lancar()
        compare(destinoC10.chamadas, [["Impedido","erro"]])
        comprasC10.compra = {podeLancar:true, pendentes:1, itens:[{acao:"nova"},{acao:""}]}
        comprasC10.lancar()
        compare(comprasC10.cartao, 1)
        compare(destinoC10.chamadas[1][1], "erro")
        compare(destinoC10.chamadas[2], ["rolagem",1])
        ServicosDaTela.desregistrar(destinoC10)
        comprasC10.lancar()
        compare(destinoC10.chamadas[3], ["local",1])
    }
    function test_c9_ajuste() {
        destinoC9.chamadas = []
        ajuste.confirmar()
        compare(ajuste.resposta, null)
        verify(ServicosDaTela.registrar(destinoC9))
        ajuste.confirmar()
        compare(ajuste.resposta, {ok:false})
        compare(destinoC9.chamadas, [["estoque_ajustar","item","3","contagem","ajuste1"]])
    }
    function test_c9_lista_e_assistente() {
        destinoC9.chamadas = []
        pecasC9.abrirPeca(0)
        verify(ServicosDaTela.registrar(destinoC9))
        destinoC9.janelinhasAbertas = [{viva:true}]
        pecasC9.abrirPeca(0)
        compare(destinoC9.chamadas, [])
        destinoC9.janelinhasAbertas = [{viva:false}]
        // 025: o toque logo depois de o Laya trocar a ordem era para a linha que estava ali antes.
        Api.chamados = []
        pecasC9.laya.trocouEm = Date.now()
        pecasC9.abrirPeca(0)
        compare(destinoC9.chamadas, [])
        compare(Api.chamados, [])
        pecasC9.laya.trocouEm = 0
        pecasC9.abrirPeca(0)
        compare(Api.chamados, [["laya_aprender", {texto:"filtro", produtoId:"item"}]])
        pecasC9.novaPeca()
        pecasC9.abrirAssistente()
        compare(destinoC9.chamadas, [["TelaPeca","item"],["TelaPeca",""],["TelaPendenciasXml",""]])
    }
    function test_c9_ficha() {
        destinoC9.chamadas = []
        fichaC9.aoEsc()
        verify(ServicosDaTela.registrar(destinoC9))
        fichaC9.aoEsc()
        compare(destinoC9.chamadas, ["voltar"])
    }
    function test_c9_estoque() {
        destinoC9.chamadas = []
        estoqueC9.aoEsc(true)
        verify(ServicosDaTela.registrar(destinoC9))
        estoqueC9.aoEsc(false)
        compare(destinoC9.chamadas, ["voltar"])
    }
    function test_c8_lista_de_pessoas() {
        destinoC6.chamadas = []
        pessoasC8.nova()
        verify(ServicosDaTela.registrar(destinoC6))
        pessoasC8.abrirPessoa(-1)
        pessoasC8.abrirPessoa(0)
        pessoasC8.nova()
        compare(destinoC6.chamadas, [["TelaPessoa","fornecedor","fornecedor"], ["TelaPessoa","","fornecedor"]])
    }
    function test_c8_cadastro_de_pessoa() {
        destinoC6.chamadas = []
        cadastroC8.aoEsc()
        verify(ServicosDaTela.registrar(destinoC6))
        cadastroC8.aoEsc()
        compare(destinoC6.chamadas, ["voltar"])
    }
    function test_c6_retomada_e_volta_sem_janela_implicita() {
        destinoC6.chamadas = []
        telasC6._responderQueda(true)
        telasC6.aoEsc(false)
        compare(destinoC6.chamadas, [])
        verify(ServicosDaTela.registrar(destinoC6))
        telasC6._responderQueda(true)
        telasC6.aoEsc(true)
        compare(destinoC6.chamadas, ["limpar", "interrompido", "voltar"])
    }

    function test_05_declaracoes_do_main() {
        const main = @DECLARACOES_MAIN@
        const replica = @DECLARACOES_REPLICA@
        for (let i = 0; i < main.length; i++) {
            const mensagem = "T101_DECLARACAO_DIVERGENTE:" + main[i][0]
            verify(main[i][1].length === 1 && replica[i][1].length === 1, mensagem)
            compare(main[i][1][0], replica[i][1][0], mensagem)
        }
    }

    function test_04_main_e_gravacoes() {
        const s = ServicosDaTela
        const antes = s.geracao
        const primeiro = createTemporaryObject(raiz, teste)
        verify(primeiro !== null)
        verify(primeiro.tinhaServicoAoMaximizar && primeiro.abriuComServico,
               "T101_MAIN_SEM_REGISTRO")
        compare(s.geracao, antes + 1)
        compare(primeiro.passos, [["ids", false]], "atribuição inicial de rascunhosDaQueda")
        primeiro.passos = []
        const ids = ["a", "b"]
        verify(s.registrarQueda(ids) === true)
        verify(primeiro.rascunhosDaQueda === ids && s.rascunhosDaQueda === ids)
        verify(s.quedaConferida)
        compare(primeiro.passos, [["conferida", 0], ["ids", true]])
        verify(s.limparAvisoQueda() === undefined)
        compare(s.rascunhosDaQueda.length, 0)
        verify(s.quedaConferida)
        verify(s.anotarFocoAdiado("busca") === undefined)
        s.anotarFocoAdiado("nome")
        compare(primeiro.focosAdiados, 2)
        compare(primeiro.ultimoFocoAdiado, "nome")

        s.desregistrar(primeiro)
        const segundo = createTemporaryObject(raiz, teste)
        verify(segundo !== null && segundo.abriuComServico)
        const geracao = s.geracao
        primeiro.destroy()
        wait(0)
        compare(s.geracao, geracao)
        verify(s.estado === segundo.estado)
        segundo.destroy()
        tryCompare(s, "disponivel", false)
        compare(s.geracao, geracao + 1, "o desregistro veio do handler do Main")
        verificarPropriedadesNeutras(s)
    }
}
"""


def runner():
    candidatos = [
        os.environ.get("RUSTINHO_QMLTESTRUNNER"),
        str(Path(os.environ["QT_ROOT_DIR"]) / "bin/qmltestrunner") if os.environ.get("QT_ROOT_DIR") else None,
        "/usr/lib/qt6/bin/qmltestrunner",
        shutil.which("qmltestrunner6"),
        shutil.which("qmltestrunner"),
    ]
    for c in candidatos:
        if c and os.access(c, os.X_OK):
            return c
    sys.exit("INCONCLUSIVO T101: falta qmltestrunner do Qt 6")


def bloco(main, prefixo, obrigatorio):
    padrao = r"^    " + prefixo + r" \{\n.*?^    \}\n"
    encontrados = re.findall(padrao, main, re.M | re.S)
    if len(encontrados) != 1 and (encontrados or obrigatorio):
        sys.exit("INCONCLUSIVO T101: bloco do Main ausente ou ambíguo: " + prefixo)
    return encontrados[0] if encontrados else ""


def declaracoes_do_main(texto):
    declaracoes = []
    for nome in ("rascunhosDaQueda", "quedaConferida", "focosAdiados", "ultimoFocoAdiado"):
        padrao = (r"^[ \t]*((?:(?:readonly|required|default)[ \t]+)*"
                  rf"property[ \t]+\w+[ \t]+{nome}\b[^\n]*)$")
        linhas = [linha.strip() for linha in re.findall(padrao, texto, re.M)]
        declaracoes.append((nome, linhas))
    return declaracoes


def conferir_lista_vazia(raiz):
    from contextlib import redirect_stdout
    from io import StringIO
    import runpy
    leitor = runpy.run_path(str(raiz / "app/testes/estatico_t101_telas_sem_janela.py"))
    tela = "app/qml/TelaTeste.qml"
    arquivos = [tela, leitor["SERVICO"]]
    texto = "import rustinho\nItem { function acionar() { janela.avisar('teste') } }"
    tabela = leitor["CABECALHO"] + "\n"

    def ler(arquivo):
        if arquivo == leitor["DADOS"]:
            return tabela
        if arquivo == tela:
            return texto
        return (raiz / arquivo).read_text(encoding="utf-8")

    def exigir(esperado):
        saida = StringIO()
        with redirect_stdout(saida):
            codigo = leitor["executar"](ler, arquivos)
        if codigo != esperado:
            sys.exit(f"T101, a lista deve permanecer vazia. Esperado {esperado}, obtido {codigo}: {saida.getvalue()}")

    exigir(1)
    # Tentar encobrir a dependência recolocando no inventário todas as linhas que o leitor encontrou.
    achados = leitor["inventariar"](ler, arquivos)
    for chave, posicoes in achados.items():
        tabela += "\t".join((*chave, str(len(posicoes)))) + "\n"
    exigir(1)
    texto = texto.replace("janela.avisar", "ServicosDaTela.avisar")
    tabela = leitor["CABECALHO"] + "\n"
    exigir(0)
    tabela += f"{tela}\tnao_suportado\treservada\tItem\t1\n"
    exigir(1)
    print("T101 C17: lista vazia obrigatória, inclusive para formas sem uso")


def conferir_geometria_local(raiz):
    import runpy
    leitor = runpy.run_path(str(raiz / "app/testes/estatico_t101_telas_sem_janela.py"))
    desvios = {
        "ArrastoLista": [
            ("gesto.area.Window.contentItem", "gesto.area.Window.window"),
            ("return gesto.area.Window.contentItem",
             "{ const gesto = {area: outraLista}; return gesto.area.Window.contentItem }"),
            ("gesto.area.Window.contentItem", "gesto.area.Window.contentItem.avisar()"),
            ("gesto.area.Window.active", "gesto.area.Window.active || gesto.area.Window.window.ativo"),
            ("gesto.area.Window.visibility", "gesto.area.Window.window.visibility"),
            ("gesto.area.Window.contentItem : null", "gesto.area.Window.window : null"),
            ("i instanceof Flickable &&", "i.avisar &&"),
            ("pai.clip &&", "pai.abrir() &&"),
            ("dentro(pai, p)", "outro(pai, p)"),
            ("return i.contentItem", "return i.abrir()"),
            ("return i\n", "return i.avisar()\n"),
            ("? gesto.area.parent : null", "? gesto.area.parent.avisar() : null"),
            ("? parent.parent : null", "? parent.parent.estado : null"),
        ],
        "Campo": [
            ("p === camada", "p.chamarGerente"),
            ("x === pp.contentItem", 'x["avisar"]'),
            ("x === pp.contentItem", "x === pp.contentItem && repassar(x)"),
        ],
        "TelaUsuarios": [
            ("item.parent !== coluna", "item.parent.avisar !== coluna"),
            ("tela.mostrarNaFicha(item)", "tela.avisar(item)"),
            ("tela.mostrarNaFicha(item)", "item.avisar()"),
            ("autor:tela", "autor:tela.parent"),
            ("autor:tela", "dona:tela"),
            ("ServicosDaTela.avisar(segundoGerente", "outro.avisar(segundoGerente"),
        ],
        "SeguirFoco": [
            ("p !== seguir.area", "!p.avisar"),
            ("p = p.parent", "p = p.parent.abrir"),
        ],
        "ProtecaoAviso": [
            ("limite.mapFromItem(parent, p)", "outro(parent, p)"),
            ("? parent : null", "? parent.estado : null"),
        ],
        "LinhasDaPagina": [
            ("_subir(item.parent, achar)", "extrair(item.parent, achar)"),
            ("_subir(item.parent, achar)", "_subir(item.parent.avisar(), achar)"),
        ],
        "TravaRolagem": [
            ("? i.parent : null", "? i.parent.avisar : null"),
            ("reter(i)", "i.avisar()"),
        ],
    }
    falhas = []
    for nome, casos in desvios.items():
        tela = "app/qml/" + nome + ".qml"
        original = (raiz / tela).read_text(encoding="utf-8")
        for antes, depois in [("", ""), *casos]:
            if antes and antes not in original:
                sys.exit(f"T101 precisa rever a prova em {tela}, faltou {antes}")
            trecho = original.replace(antes, depois, 1)

            def ler(arquivo):
                if arquivo == tela:
                    return trecho
                return (raiz / arquivo).read_text(encoding="utf-8")

            usados = leitor["inventariar"](ler, [tela, leitor["SERVICO"]])
            achados = [k for k in usados if k[0] == tela]
            if bool(achados) != bool(antes):
                falhas.append((nome, depois or "original", len(achados)))
    if falhas:
        sys.exit(f"T101, divergências na geometria local: {falhas}")
    print(f"T101 geometria local: {len(desvios)} arquivos e {sum(map(len, desvios.values()))} desvios conferidos")


def conferir_sinais_e_foco(raiz):
    import runpy
    leitor = runpy.run_path(str(raiz / "app/testes/estatico_t101_telas_sem_janela.py"))
    campo = """ColumnLayout { id: campo
        Connections {
            target: campo._focoAdiado !== "" ? ServicosDaTela : null
            function onJanelinhasAbertasChanged() {}
        }
    }"""
    usuarios = """FocusScope { id: tela
        Connections {
            target: ServicosDaTela
            function onActiveFocusItemChanged() {}
        }
    }"""
    foco = """Item { id: seguir
        property Flickable rolagem: null
        Connections {
            target: seguir.rolagem && seguir.rolagem.Window.window ? seguir.rolagem.Window.window : null
            function onActiveFocusItemChanged() {
                const f = seguir.rolagem
                const janela = f ? f.Window.window : null
                const item = janela ? janela.activeFocusItem : null
            }
        }
    }"""
    corretos = [("Campo", campo), ("TelaUsuarios", usuarios), ("SeguirFoco", foco)]
    desvios = [
        ("Campo", campo.replace("ServicosDaTela", "janela")),
        ("Campo", campo.replace("null", "campo")),
        ("Campo", campo.replace("ServicosDaTela", "ServicosDaTela._atendente")),
        ("Campo", campo.replace("ServicosDaTela", "objeto.ServicosDaTela")),
        ("TelaUsuarios", usuarios.replace("ServicosDaTela", "ApplicationWindow.window")),
        ("TelaUsuarios", usuarios.replace("ServicosDaTela", "outro")),
        ("TelaUsuarios", usuarios.replace("id: tela", "id: tela\n property var outro: janela")
                         .replace("ServicosDaTela", "outro")),
        ("TelaUsuarios", usuarios.replace("{}", "{ target.avisar() }")),
        ("TelaUsuarios", usuarios.replace("{}", "{ const x = ServicosDaTela._atendente }")),
        ("TelaUsuarios", usuarios.replace("target:", "property var ServicosDaTela: null\n target:")),
        ("TelaUsuarios", usuarios.replace("target:", "id: ServicosDaTela\n target:")),
        ("TelaUsuarios", usuarios.replace("target:", "target: ServicosDaTela\n }\n Connections { target:")
                         .replace("ServicosDaTela\n            function", "outro\n            function")),
        ("SeguirFoco", foco.replace("Flickable", "var")),
        ("SeguirFoco", foco.replace("id: seguir", "id: outra")),
        ("SeguirFoco", foco.replace("Connections {", "Connections {\n property var seguir: null")),
        ("SeguirFoco", foco.replace("const f =", "const seguir = outro\n const f =")),
        ("SeguirFoco", foco.replace("target:", "property var copia:")),
        ("SeguirFoco", foco.replace("janela.activeFocusItem", "janela.avisar")),
        ("SeguirFoco", foco.replace("function onActiveFocusItemChanged",
                                    "function onWidthChanged() {}\n function onActiveFocusItemChanged")),
        ("SeguirFoco", foco.replace("function onActiveFocusItemChanged",
                                    "onClosing: e => e.accepted = false\n function onActiveFocusItemChanged")),
        ("SeguirFoco", foco.replace("onActiveFocusItemChanged", "onClosing")),
        ("SeguirFoco", foco.replace("const item =", "function outra(janela) { return janela.activeFocusItem }\n const item =")),
        ("SeguirFoco", foco.replace("const item =", "function outra(target) { return target.activeFocusItem }\n const item =")),
        ("SeguirFoco", foco.replace("Connections {", "function outra() { return janela.activeFocusItem }\n Connections {")),
        ("SeguirFoco", foco.replace("Connections {", "Connections { target: outro\n function onWidthChanged() { const foco = target.activeFocusItem } }\n Connections {")),
        ("SeguirFoco", foco.replace("const janela = f ? f.Window.window : null", "const janela = outro")),
        ("SeguirFoco", foco.replace("const item =", "const copia = janela\n const item =")),
        ("SeguirFoco", foco.replace("seguir.rolagem.Window.window", "seguir.rolagem.Window.window._atendente")),
    ]
    falhas = []
    for n, (nome, trecho) in enumerate(corretos + desvios):
        tela = "app/qml/" + nome + ".qml"

        def ler(arquivo):
            if arquivo == tela:
                return "import QtQuick\nimport rustinho\n" + trecho
            return (raiz / arquivo).read_text(encoding="utf-8")

        usados = leitor["inventariar"](ler, [tela, leitor["SERVICO"]])
        achados = [k for k in usados if k[0] == tela]
        if bool(achados) != (n >= len(corretos)):
            falhas.append((n, nome, sorted({k[1] for k in achados})))
    if falhas:
        sys.exit(f"T101, divergências nos sinais e foco (índice desde zero): {falhas}")
    print(f"T101 sinais e foco: {len(corretos)} ligações e {len(desvios)} desvios conferidos")


def conferir_argumento_da_validacao(raiz):
    import runpy
    leitor = runpy.run_path(str(raiz / "app/testes/estatico_t101_telas_sem_janela.py"))
    tela = "app/qml/TelaTeste.qml"
    arquivos = [tela, leitor["SERVICO"]]
    corretos = (
        "ServicosDaTela.iniciarValidacaoProgressiva(tela, tela.pendenciasDeValidacao)",
        "ServicosDaTela.reavaliarValidacaoProgressiva(tela)",
        "ServicosDaTela.encerrarValidacaoProgressiva(tela)",
        'Api.chamarAperto(tela, "entrar", {}, r => ServicosDaTela.entrou(r.dados))',
        "if (tela.StackView.view && tela.StackView.view.currentItem === tela) ServicosDaTela.voltar()",
    )
    desvios = (
        "ServicosDaTela.abrir(tela)",
        "ServicosDaTela.encerrarValidacaoProgressiva(janela)",
        "ServicosDaTela.iniciarValidacaoProgressiva(tela, janela.avisar)",
        "ServicosDaTela.reavaliarValidacaoProgressiva(tela.janela)",
        "ServicosDaTela.reavaliarValidacaoProgressiva(false, tela)",
        "outro.encerrarValidacaoProgressiva(tela)",
        'Api.chamarAperto(janela, "entrar", {}, r => {})',
        'Api.chamarAperto(tela, "entrar", {}, r => janela.entrou())',
        'Api.chamarAperto(tela, "outra", {}, r => {})',
        'outro.Api.chamarAperto(tela, "entrar", {}, r => {})',
        'Api.outra(tela, "entrar", {}, r => {})',
        'Api.chamarAperto(tela.janela, "entrar", {}, r => {})',
        'Api.chamarAperto({}, tela, "entrar", r => {})',
        "outro.ServicosDaTela.encerrarValidacaoProgressiva(tela)",
        "janela.encerrarValidacaoProgressiva(tela)",
        "if (tela.StackView.view && tela.StackView.view.currentItem === janela) ServicosDaTela.voltar()",
        "if (tela.StackView.view && tela.StackView.view.outro === tela) ServicosDaTela.voltar()",
        "if (tela.StackView.view && tela.StackView.view.currentItem === tela.janela) ServicosDaTela.voltar()",
        "if (tela.StackView.view && tela.StackView.view.currentItem === tela) ServicosDaTela.voltar(janela)",
        "if (tela.StackView.view && outro.StackView.view.currentItem === tela) ServicosDaTela.voltar()",
    )
    for trecho in corretos + desvios:
        def ler(arquivo):
            if arquivo == tela:
                return "import rustinho\nItem { id: tela\n function conferir() { " + trecho + " }\n}"
            return (raiz / arquivo).read_text(encoding="utf-8")
        usados = leitor["inventariar"](ler, arquivos)
        if any(k[0] == tela for k in usados) != (trecho in desvios):
            sys.exit("T101 reconheceu incorretamente " + trecho)
    print(f"T101 validação da ficha: {len(corretos)} chamadas e {len(desvios)} desvios conferidos")
    for declaracao in (
        "FocusScope { id: tela; Component { Window { id: tela; %s } } }",
        "ApplicationWindow { id: tela; %s }",
    ):
        def ler_janela(arquivo):
            return ("import QtQuick\nimport QtQuick.Controls.Basic\nimport rustinho\n" + corpo
                    if arquivo == tela else (raiz / arquivo).read_text(encoding="utf-8"))
        for trecho in corretos:
            corpo = declaracao % ("function conferir() { " + trecho + " }")
            usos = leitor["inventariar"](ler_janela, arquivos)
            if not any(k[0] == tela and k[1] == "nao_suportado" for k in usos):
                sys.exit("T101 confundiu janela com ficha em " + declaracao + " " + trecho)
    print("T101 rejeitou janela interna com o mesmo id e janela na raiz")
    for bloco in (
        "function conferir(Api) { %s }",
        "function conferir() { const Api = outro; %s }",
        "function conferir() { [outro].forEach(Api => { %s }) }",
    ):
        corpo = bloco % 'Api.chamarAperto(tela, "entrar", {}, r => {})'

        def ler_local(arquivo):
            if arquivo == tela:
                return "import rustinho\nFocusScope { id: tela\n" + corpo + "\n}"
            return (raiz / arquivo).read_text(encoding="utf-8")

        usos = leitor["inventariar"](ler_local, arquivos)
        if not any(k[0] == tela and k[1] == "nao_suportado" for k in usos):
            sys.exit("T101 aceitou a ficha entregue a um Api local em " + bloco)
    print("T101 rejeitou o nome Api local nas três formas")
    for importacao in ('import "auxiliar.js" as Api', "import Modulo.Teste 1.0 as Api", 'import "auxiliar.js" as Apoio'):
        def ler_importacao(arquivo):
            if arquivo == tela:
                return ('import rustinho\n' + importacao + '\nFocusScope { id: tela\n'
                        'function conferir() { Api.chamarAperto(tela, "entrar", {}, r => {}) }\n}')
            return (raiz / arquivo).read_text(encoding="utf-8")

        usos = leitor["inventariar"](ler_importacao, arquivos)
        recusou = any(k[0] == tela and k[1] == "nao_suportado" for k in usos)
        if recusou != importacao.endswith(" as Api"):
            sys.exit("T101 errou a origem de Api em " + importacao)
    print("T101 distinguiu os três nomes de importação")


def main():
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    conferir_lista_vazia(raiz)
    conferir_argumento_da_validacao(raiz)
    conferir_sinais_e_foco(raiz)
    conferir_geometria_local(raiz)
    fonte = raiz / "app/base/ServicosDaTela.qml"
    build = (raiz / "app/build.rs").read_text(encoding="utf-8")
    linha = '    qml.push(QmlFile::from("base/ServicosDaTela.qml").singleton(true));'
    registrado = build.splitlines().count(linha) == 1
    main_qml = (raiz / "app/qml/Main.qml").read_text(encoding="utf-8")
    blocos = [bloco(main_qml, r"Component\.onCompleted:", True)]
    blocos.append(bloco(main_qml, r"Component\.onDestruction:", registrado))
    for nome in ("registrarQueda", "limparAvisoQueda", "anotarFocoAdiado"):
        blocos.append(bloco(main_qml, rf"function {nome}\([^)]*\)", registrado))

    falso = [
        f'function {nome}({args}) {{ return receber("{nome}", arguments, this) }}'
        for nome, args, _ in CASOS
    ]
    import json
    qml = QML
    for marca, texto in {
        "@CASOS_QML@": json.dumps([[n, len(a.split(", ")) if a else 0, v] for n, a, v in CASOS]),
        "@PROPRIEDADES_QML@": json.dumps(PROPRIEDADES),
        "@ROLAGENS_QML@": json.dumps(ROLAGENS),
        "@PROPRIEDADES_FALSO@": "\n        ".join(
            f"property {tipo} {nome}: {valor}" for nome, tipo, valor in PROPRIEDADES
        ),
        "@FUNCOES_FALSO@": "\n        ".join(falso),
        "@BINDINGS@": "\n            ".join(
            f"readonly property var {nome}: ServicosDaTela.{nome}"
            for nome in [p[0] for p in PROPRIEDADES] + ROLAGENS
        ),
        "@MAIN@": "\n".join(blocos),
        "@INICIO_CONTINUAR@": bloco((raiz / "app/qml/AvisosDoInicio.qml").read_text(encoding="utf-8"),
                                   r"function _responderQueda\(continuar\)", True),
        "@RASCUNHOS_VOLTAR@": bloco((raiz / "app/qml/TelaRascunhos.qml").read_text(encoding="utf-8"),
                                   r"function aoEsc\(daSeta\)", True),
        "@C7_GERACAO@": re.search(r"^    property int geracaoAoAbrir:.*?^    \}\n",
                                  (raiz / "app/qml/TelaCaixa.qml").read_text(encoding="utf-8"), re.M | re.S)[0],
        "@C8_ABRIR@": bloco((raiz / "app/qml/TelaPessoas.qml").read_text(encoding="utf-8"),
                            r"function abrirPessoa\(indice\)", True),
        "@C8_NOVA@": bloco((raiz / "app/qml/TelaPessoas.qml").read_text(encoding="utf-8"),
                           r"function nova\(\)", True),
        "@C8_SAIR@": bloco((raiz / "app/qml/TelaPessoa.qml").read_text(encoding="utf-8"),
                           r"function aoEsc\(\)", True),
        **{f"@C9_{chave}@": bloco((raiz / f"app/qml/{arquivo}.qml").read_text(encoding="utf-8"),
                                   rf"function {funcao}\([^)]*\)", True)
           for chave, arquivo, funcao in (
               ("AJUSTE", "AjusteEstoque", "confirmar"), ("ABRIR", "TelaPecas", "abrirPeca"),
               ("NOVA", "TelaPecas", "novaPeca"), ("XML", "TelaPecas", "abrirAssistente"),
               ("FICHA", "TelaPeca", "aoEsc"), ("ESTOQUE", "TelaEstoque", "aoEsc"))},
        **{f"@C10_{chave}@": bloco((raiz / f"app/qml/{arquivo}.qml").read_text(encoding="utf-8"),
                                    rf"function {funcao}\([^)]*\)", True)
           for chave, arquivo, funcao in (
               ("ABRIR", "TelaCompras", "abrirCompra"), ("CONFERIR", "TelaCompras", "conferirCompra"),
               ("LANCAR", "TelaCompra", "lancar"))},
        "@DECLARACOES_MAIN@": json.dumps(declaracoes_do_main(main_qml)),
        "@DECLARACOES_REPLICA@": json.dumps(declaracoes_do_main(QML)),
    }.items():
        qml = qml.replace(marca, texto)

    with tempfile.TemporaryDirectory(prefix="rustinho-t101-") as tmp:
        pasta = Path(tmp)
        mod = pasta / "rustinho"
        mod.mkdir()
        qmldir = ["module rustinho", "singleton Api 1.0 Api.qml", "singleton Tema 1.0 Tema.qml"]
        # Apenas as dependências de inicialização do Main são simuladas, e a ponte que o LayaNaBusca de verdade chama.
        ponte = """property var tratarRespostaTrabalho
    property var chamados: []
    function novaChave() { return "prova" }
    function esquecer(canal) {}
    function chamar(comando, dados) { chamados.push([comando, dados]); return {ok: true, dados: {}} }
"""
        for nome, corpo in (("Api", ponte), ("Tema", "property bool simularCelular")):
            (mod / (nome + ".qml")).write_text(
                f"pragma Singleton\nimport QtQuick\nQtObject {{ {corpo} }}\n",
                encoding="utf-8",
            )
        shutil.copyfile(raiz / "app/qml/LayaNaBusca.qml", pasta / "LayaNaBusca.qml")
        if registrado and fonte.is_file():
            shutil.copyfile(fonte, mod / fonte.name)
            qmldir.append("singleton ServicosDaTela 1.0 ServicosDaTela.qml")
        (mod / "qmldir").write_text("\n".join(qmldir) + "\n", encoding="utf-8")
        teste = pasta / "tst_t101.qml"
        teste.write_text(qml, encoding="utf-8")
        return subprocess.run(
            [runner(), "-import", str(pasta), "-input", str(teste)],
            env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QML_DISABLE_DISK_CACHE="1"),
        ).returncode


if __name__ == "__main__":
    raise SystemExit(main())
