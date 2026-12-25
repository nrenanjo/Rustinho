#!/usr/bin/env python3
"""T019, volta 11o: nas Etiquetas, o que não saiu continua guardado e a quantidade nunca é cortada.

Abre a TelaEtiquetas de verdade (com o Campo, o RascunhoDaTela e o Dialogo reais, e o Esc, a seta, o F11 e o F12
tirados do Main.qml), com o núcleo e a impressora em memória, e confere:

- depois do F2, as peças de "Não saem agora" continuam nos Rascunhos e a saída ainda pergunta por elas;
- a quantidade volta inteira ao retomar, "2.500" vale 2.500 e a leitura soma 1 ao que está lá;
- o topo, o botão, a folha em miniatura e o pedido mostram o mesmo número, a cada tecla;
- acima do limite ou pela metade, nada é impresso e nada do que foi digitado se perde (Esc, seta, F11, F12 e queda);
- rolar a lista comprida ou trocar de parte no celular refaz as linhas, e o campo volta com o que a pessoa digitou;
- o que a pessoa digita vai sozinho para os Rascunhos, e a guarda recusada depois do F2 tenta de novo;
- na janela mais estreita (340x480, o mínimo do Main.qml), o nome da peça continua à vista e "2.500" cabe no campo.

Uso: RUSTINHO_QMLTESTRUNNER=<qt>/bin/qmltestrunner python3 -I app/testes/qml_t019_11o.py [raiz] [opções do Qt Test]
"""
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

API = r'''pragma Singleton
import QtQuick
QtObject {
    property var guardas: []
    property var concluidos: []
    property var descartados: []
    property var compra: []
    property var pedidos: []
    property bool liberada: false
    property bool recusarGuarda: false
    property bool imprime: true
    property string preco: "28,00"
    readonly property var pecas: {
        const p = { filtro: "Filtro de óleo", vela: "Vela de ignição", disco: "Disco de freio" }
        for (let i = 0; i < 40; i++)
            p["p" + String(i).padStart(2, "0")] = "Peça número " + (i + 1)
        return p
    }
    function previa(id) {
        return { produtoId: id, nome: pecas[id], preco: preco, codigo: id, textoBarras: id, barras: "11010000100110001",
                 semPreco: false, bloqueio: id === "disco" && !liberada ? "Este código também é de outra peça." : "" }
    }
    function imprimir(tipo, json) {
        pedidos.push(JSON.parse(json))
        return JSON.stringify({ ok: true, dados: { impresso: imprime } })
    }
    function chamar(cmd, d) {
        const ok = dados => ({ ok: true, dados: dados })
        if (cmd === "etiquetas_opcoes")
            return ok({ modelo: "33", barras: true, loja: false, ajusteX: 0, ajusteY: 0,
                        modelos: [{ id: "65", nome: "65 por folha", colunas: 5, linhas: 13, largura: 38.1, altura: 21.2,
                                    topo: 10.7, esquerda: 4.7, espacoH: 2.5, espacoV: 0, detalhe: "38 × 21 mm" },
                                  { id: "33", nome: "33 por folha", colunas: 3, linhas: 11, largura: 63.5, altura: 25.4,
                                    topo: 8.8, esquerda: 7.2, espacoH: 2.5, espacoV: 0, detalhe: "64 × 25 mm" }] })
        if (cmd === "etiqueta_previa")
            return pecas[d.id] ? ok(previa(d.id)) : { ok: false, erro: "Peça não encontrada" }
        if (cmd === "produto_por_codigo")
            return ok({ id: pecas[d.texto] ? d.texto : "" })
        if (cmd === "etiquetas_da_compra")
            return ok(compra.map(i => ({ etiqueta: previa(i[0]), quantidade: i[1] })))
        if (cmd === "trabalho_guardar") {
            if (recusarGuarda)
                return { ok: false, erro: "Guarda recusada" }
            guardas.push(JSON.parse(JSON.stringify(d)))
            return ok({ id: "r1", guardadoHora: "11:20" })
        }
        if (cmd === "trabalho_concluir") { concluidos.push(d.id); return ok({}) }
        if (cmd === "trabalho_descartar") { descartados.push(d.id); return ok({}) }
        return { ok: false, erro: "Sem resposta de teste" }
    }
}
'''
SISTEMA = '''pragma Singleton
import QtQuick
import rustinho
QtObject { function imprimir(tipo, json) { return Api.imprimir(tipo, json) } }
'''
CENA = r'''import QtQuick
import QtTest
import QtQuick.Controls.Basic
import rustinho

Item {
    ApplicationWindow {
        id: janela
        visible: true
        color: Tema.fundo
        palette.window: color
        property var estado: ({ loja: "Central", usuario: { id: "u", nome: "Ana" } })
        property var avisos: []
        property string aberta: ""
        property var gerenteConcluiu: []
        property var saidaDesativado: null
        property var janelinhasAbertas: []
        readonly property bool temJanelinhaAberta: janelinhasAbertas.length > 0
        property bool retornandoDeF11: false
        property var pilhaSuspensaoF11: []
        property var guiaAtiva: null
        property var validacaoAtiva: null
        property var origemDaFaixa: null
        readonly property var guia: ({ temAviso: false, semDestaque: () => {}, esconder: () => {} })
        readonly property var movimento: ({ cancelar: () => {} })
        QtObject { id: espera; readonly property bool visible: false }
        QtObject { id: pedirGerente; readonly property bool opened: false }
        QtObject { id: perguntaDescartarDesativado; readonly property bool opened: false }
        function registrarJanelinha(p, on) { janelinhasAbertas = janelinhasAbertas.filter(x => x !== p).concat(on ? [p] : []) }
        function avisar(m) { avisos = avisos.concat([m]) }
        function abrir(nome) { aberta = nome; pilha.push(outraTela, {}, StackView.Immediate) }
        function voltar() { if (pilha.depth > 1) pilha.pop() }
        function confirmar(titulo) { avisar(titulo) }
        function chamarGerente(cmd, d) { gerenteConcluiu = gerenteConcluiu.concat([d.id]) }
        function confirmarSaidaTrabalhoDesativado(descricao, aoVoltar, alterado) { saidaDesativado = { alterado: alterado } }
        // Do Main.qml, sem mudar nada.
        DO_MAIN
        Dialogo { id: dialogo }
        StackView {
            id: pilha
            anchors.fill: parent
            initialItem: outraTela
            ESC_DO_MAIN
            onCurrentItemChanged: if (janela.pilhaSuspensaoF11.length > 0) janela.restaurarBuscaLivreF11()
        }
        Component { id: outraTela; Item { focus: true; StackView.onActivated: forceActiveFocus() } }
        Component { id: etiquetas; TelaEtiquetas {} }
    }

    TestCase {
        name: "Etiquetas019"
        when: windowShown
        property var t: null
        // A guarda sozinha conta no relógio da janela, que atrasa quando o computador está ocupado: esta espera conta nos dois.
        Timer { id: relogio }
        function passar(ms) {
            const de = Date.now()
            relogio.interval = ms
            relogio.restart()
            tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
            if (Date.now() - de < ms)
                wait(ms - (Date.now() - de))
        }
        function initTestCase() { verify(ServicosDaTela.registrar(janela)) }
        function cleanupTestCase() { ServicosDaTela.desregistrar(janela) }
        function init() {
            tamanho(1366, 768)
            Tema.oculto = false
            Api.guardas = []; Api.concluidos = []; Api.descartados = []; Api.pedidos = []; Api.compra = []
            Api.liberada = false; Api.recusarGuarda = false; Api.imprime = true; Api.preco = "28,00"
            janela.avisos = []; janela.gerenteConcluiu = []; janela.saidaDesativado = null; janela.aberta = ""
        }
        function cleanup() {
            dialogo.close()
            tryVerify(() => !janela.temJanelinhaAberta)
            tryVerify(() => !pilha.busy)
            pilha.pop(null, StackView.Immediate)
            t = null
            wait(20)
        }
        function tamanho(x, y) {
            janela.width = Tema.largura = x
            janela.height = Tema.altura = y
        }
        function abrir(props) {
            t = pilha.push(etiquetas, props, StackView.Immediate)
            verify(!!t)
            janela.requestActivate()
            tryVerify(() => janela.active)
            wait(60)
            verify(waitForPolish(janela, 20000), "a tela não terminou de se arrumar")
        }
        function deCompra(itens) { Api.compra = itens; abrir({ compraId: "c" }) }
        // Como depois de uma queda: a tela é outra e só o que foi guardado volta.
        function retomar(desativado) {
            const estado = JSON.parse(JSON.stringify(Api.guardas[Api.guardas.length - 1].estado))
            tryVerify(() => !pilha.busy)
            pilha.pop(null, StackView.Immediate)
            wait(20)
            abrir({ rascunhoRecuperado: { estado: estado, resumo: { id: "r1" } }, trabalhoDesativadoId: desativado || "" })
        }
        function guardado() {
            t.guardarRascunhoAgora()
            return Api.guardas[Api.guardas.length - 1].estado.itens
        }
        function procurar(i, predicado) {
            if (predicado(i))
                return i
            for (const f of i.children) {
                const c = procurar(f, predicado)
                if (c)
                    return c
            }
            return null
        }
        function contar(i, predicado) {
            let n = predicado(i) ? 1 : 0
            for (const f of i.children)
                n += contar(f, predicado)
            return n
        }
        function visivel(texto) { return procurar(t, i => i.visible && typeof i.text === "string" && i.text.includes(texto)) }
        function botao(texto) {
            return procurar(janela.contentItem, i => i.visible && typeof i.clicked === "function" && i.text === texto)
                || procurar(t.Overlay.overlay, i => i.visible && typeof i.clicked === "function" && i.text === texto)
        }
        function clicar(texto) {
            wait(50)
            verify(waitForPolish(janela, 20000), "a janelinha não terminou de arrumar os botões")
            mouseClick(botao(texto))
        }
        function imprimirBotao() {
            const b = procurar(t, i => i.visible && typeof i.clicked === "function" && String(i.text).startsWith("Imprimir"))
            verify(!!b, "o botão Imprimir")
            return b
        }
        function campo(n) {
            const lista = findChild(t, "listaDeEtiquetas")
            tryVerify(() => lista.itemAtIndex(n) !== null)
            return findChild(lista.itemAtIndex(n), "campoQuantidadeEtiqueta")
        }
        function entrar(n) {
            const c = campo(n)
            mouseClick(c.entrada)
            verify(c.entrada.activeFocus)
            keyClick(Qt.Key_A, Qt.ControlModifier)
            return c
        }
        function digitar(n, texto) {
            const c = entrar(n)
            keyClick(Qt.Key_Backspace)
            for (const letra of texto)
                keyClick(letra)
            compare(c.texto, texto, "o que foi digitado fica no campo")
            return c
        }
        function ler(codigo) {
            const b = procurar(t, i => i.icone === "busca" && i.texto !== undefined)
            b.focar()
            for (const letra of codigo)
                keyClick(letra)
            keyClick(Qt.Key_Return)
        }
        // Os quatro lugares do número: o topo, o botão, a folha em miniatura e o pedido que o F2 manda.
        function numero(n, quando) {
            const topo = procurar(t, i => i.visible && /^[\d.]+ etiquetas? · /.test(i.text || ""))
            const escritoNoTopo = topo ? topo.text : ""
            const b = imprimirBotao()
            const escritoNoBotao = b.text
            const porFolha = contar(t, i => i.vai === true)
            const antes = Api.pedidos.length
            keyClick(Qt.Key_F2)
            if (n === 0) {
                compare(escritoNoTopo, "", quando + ": o topo não conta")
                compare(escritoNoBotao, "Imprimir", quando)
                verify(!b.enabled, quando + ": o botão espera")
                compare(porFolha, 0, quando + ": a folha em miniatura")
                compare(Api.pedidos.length, antes, quando + ": o F2 não imprime")
                return
            }
            const escrito = String(n).replace(/\B(?=(\d{3})+$)/g, ".")
            verify(escritoNoTopo.startsWith(escrito + (n === 1 ? " etiqueta ·" : " etiquetas ·")), quando + ": " + escritoNoTopo)
            compare(escritoNoBotao, "Imprimir (" + escrito + ")", quando)
            compare(porFolha, Math.min(n, 33), quando + ": a folha em miniatura")
            compare(Api.pedidos.length, antes + 1, quando + ": o F2 imprime uma vez")
            compare(Api.pedidos[antes].itens.reduce((s, i) => s + i.quantidade, 0), n, quando + ": o pedido")
        }

        // ---- (1) as que não saem agora ----
        function test_presas_continuam_guardadas_depois_do_f2() {
            deCompra([["filtro", 3], ["disco", 1500]])
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length, 1)
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 3 }])
            compare(Api.concluidos, [], "o rascunho não termina com peça por imprimir")
            compare(Api.guardas.length, 1, "guardado na hora")
            compare(Api.guardas[0].estado.itens, [{ produtoId: "disco", quantidade: 1500 }])
            compare(janela.avisos, ["Enviado para a impressora. As peças enviadas saíram da lista. As que não saem agora continuam guardadas."])
            verify(t.alterado)
            passar(700)
            compare(Api.concluidos, [], "a guarda sozinha também não termina")
            keyClick(Qt.Key_Escape)
            tryVerify(() => dialogo.opened, 1000, "o Esc pergunta")
            compare(pilha.depth, 2)
            verify(!!procurar(t.Overlay.overlay, i => String(i.text).startsWith("As peças que não saem agora ainda não foram impressas.")))
            clicar("Anotar")
            tryCompare(pilha, "depth", 1)
            verify(Api.guardas[Api.guardas.length - 1].anotar)
            retomar()
            compare(t.itens.length, 0)
            compare(t.bloqueadas.map(i => [i.etiqueta.produtoId, i.quantidade]), [["disco", 1500]])
            verify(!!visivel("Disco de freio · 1.500 etiquetas"))
            verify(t.alterado, "retomada, a saída ainda pergunta")
        }
        // Resolvida, só ela sai, e aí o rascunho termina.
        function test_presa_resolvida_sai_sozinha() {
            deCompra([["filtro", 3], ["disco", 40]])
            keyClick(Qt.Key_F2)
            clicar("Ver duplicatas")
            compare(janela.aberta, "TelaConfiguracoes")
            Api.liberada = true
            janela.voltar()
            tryCompare(t, "total", 40)
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[1].itens, [{ produtoId: "disco", quantidade: 40 }])
            compare(Api.concluidos, ["r1"])
            verify(!t.alterado)
            keyClick(Qt.Key_Escape)
            compare(pilha.depth, 1, "nada pendente: volta sem perguntar")
        }
        function test_tirar_as_presas_termina_o_rascunho() {
            deCompra([["filtro", 3], ["disco", 40]])
            keyClick(Qt.Key_F2)
            clicar("Tirar")
            t.guardarRascunhoAgora()
            compare(Api.concluidos, ["r1"])
            keyClick(Qt.Key_Escape)
            compare(pilha.depth, 1)
        }
        function test_sem_presas_termina_como_antes() {
            deCompra([["filtro", 3]])
            ler("vela")
            t.guardarRascunhoAgora()
            keyClick(Qt.Key_F2)
            compare(Api.concluidos, ["r1"])
            compare(t.itens.length, 2, "a lista fica na tela, para imprimir de novo se o papel enroscar")
            compare(janela.avisos, ["Enviado para a impressora."])
            keyClick(Qt.Key_Escape)
            compare(pilha.depth, 1)
        }
        // Aberto o PDF (sem impressão direta), nada foi confirmado: o rascunho fica como estava.
        function test_sem_impressao_confirmada_nada_muda() {
            Api.imprime = false
            deCompra([["filtro", 3], ["disco", 40]])
            digitar(0, "4")
            t.guardarRascunhoAgora()
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length, 1)
            compare(Api.concluidos, [])
            compare(guardado(), [{ produtoId: "filtro", quantidade: 4 }, { produtoId: "disco", quantidade: 40 }])
        }
        function test_presas_sem_conseguir_guardar() {
            deCompra([["filtro", 3], ["disco", 40]])
            Api.recusarGuarda = true
            keyClick(Qt.Key_F2)
            compare(Api.concluidos, [])
            compare(janela.avisos, ["Enviado para a impressora. As peças enviadas saíram da lista. As que não saem agora continuam nesta tela, ainda fora dos Rascunhos."])
            compare(t.bloqueadas.length, 1)
            // Logo depois, a guarda tenta de novo sozinha: o rascunho fica só com a que não saiu, sem as já impressas.
            Api.recusarGuarda = false
            tryVerify(() => Api.guardas.length === 1, 2000, "a guarda tenta de novo")
            compare(Api.guardas[0].estado.itens, [{ produtoId: "disco", quantidade: 40 }])
            keyClick(Qt.Key_Escape)
            tryVerify(() => dialogo.opened, 1000, "não sai calado")
            clicar("Anotar")
            tryCompare(pilha, "depth", 1)
            retomar()
            compare(t.itens.length, 0, "as já impressas não voltam")
            compare(t.bloqueadas.map(i => [i.etiqueta.produtoId, i.quantidade]), [["disco", 40]])
        }
        // O gerente imprimindo o trabalho de quem foi desativado: com peça presa, o trabalho não é dado como feito.
        function test_desativado_data() { return [{ tag: "com presas", presas: true }, { tag: "sem presas", presas: false }] }
        function test_desativado(d) {
            deCompra(d.presas ? [["filtro", 3], ["disco", 40]] : [["filtro", 3]])
            digitar(0, "5")
            t.guardarRascunhoAgora()
            retomar("d1")
            const guardas = Api.guardas.length
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 5 }])
            compare(janela.gerenteConcluiu, d.presas ? [] : ["d1"])
            compare(Api.guardas.length, guardas)
            if (d.presas) {
                compare(janela.avisos, ["Enviado para a impressora. A lista continua nos Rascunhos, por causa das peças que não saem agora."])
                keyClick(Qt.Key_Escape)
                compare(janela.saidaDesativado, { alterado: false }, "nada se perdeu: a saída não fala em perda")
            }
        }

        // ---- (2) a quantidade inteira ----
        function test_compra_de_1500_volta_1500() {
            deCompra([["filtro", 1500], ["vela", 2]])
            ler("vela")
            compare(guardado()[0].quantidade, 1500)
            retomar()
            compare(t.itens[0].quantidade, 1500)
            compare(campo(0).texto, "1500")
            compare(campo(1).texto, "3")
            numero(1503, "retomada")
        }
        function test_mil_mais_uma_leitura() {
            abrir({ produtoId: "filtro" })
            digitar(0, "1.000")
            ler("filtro")
            compare(t.itens.length, 1)
            compare(campo(0).texto, "1001")
            numero(1001, "1.000 mais 1")
        }
        function test_quatro_algarismos() {
            abrir({ produtoId: "filtro" })
            digitar(0, "4321")
            numero(4321, "4321")
        }

        // ---- (3) e o mesmo número em toda parte, a cada tecla ----
        function test_numero_a_cada_tecla_data() {
            return [{ tag: "2.500", passos: [2, 0, 0, 0, 2500] }, { tag: "5000", passos: [5, 50, 500, 5000] },
                    { tag: "5.001", passos: [5, 0, 0, 0, 0] }, { tag: "12", passos: [1, 12] }, { tag: "0", passos: [0] },
                    { tag: "2,5", passos: [2, 0, 0] }, { tag: "0.500", passos: [0, 0, 0, 0, 0] }]
        }
        function test_numero_a_cada_tecla(d) {
            Api.imprime = false
            abrir({ produtoId: "filtro" })
            const c = entrar(0)
            for (let i = 0; i < d.tag.length; i++) {
                keyClick(d.tag[i])
                numero(d.passos[i], d.tag.slice(0, i + 1))
                compare(c.texto, d.tag.slice(0, i + 1), "nada é cortado nem trocado")
                verify(c.entrada.activeFocus, "o cursor fica no campo")
            }
            // Com o tempo da guarda sozinha, nada muda no campo nem na conta.
            passar(700)
            numero(d.passos[d.passos.length - 1], "depois da guarda")
            compare(c.texto, d.tag)
        }
        function test_colar() {
            Api.imprime = false
            abrir({ produtoId: "filtro" })
            const c = entrar(0)
            c.entrada.text = "2.500"
            c.entrada.selectAll()
            c.entrada.copy()
            keyClick(Qt.Key_1)
            numero(1, "antes")
            keyClick(Qt.Key_A, Qt.ControlModifier)
            keyClick(Qt.Key_V, Qt.ControlModifier)
            compare(c.texto, "2.500")
            numero(2500, "colado")
        }
        // A compra grande passa do limite somando as peças: avisa, e nada é cortado até a pessoa decidir.
        function test_soma_acima_do_limite() {
            Api.imprime = false
            deCompra([["filtro", 3000], ["vela", 3000]])
            verify(!!visivel("Até 5.000 por vez"))
            verify(!!visivel("Cada impressão leva até 5.000 etiquetas."))
            numero(0, "6.000")
            compare([campo(0).texto, campo(1).texto], ["3000", "3000"])
            digitar(1, "2.000")
            verify(!visivel("Cada impressão leva até"))
            numero(5000, "no limite")
        }

        // ---- pela metade ou acima do limite: não imprime nem se perde ----
        function test_por_acertar_data() {
            return ["", "2.50", "2,5", "abc", "-3", "5.001", "6000", "7891234567895"].map(x => ({
                tag: x === "" ? "vazio" : x, texto: x, limite: ["5.001", "6000", "7891234567895"].includes(x) }))
        }
        function test_por_acertar(d) {
            abrir({ produtoId: "filtro" })
            ler("vela")
            digitar(0, d.texto)
            numero(0, d.tag)
            mouseClick(imprimirBotao())
            t.imprimir()
            compare(Api.pedidos.length, 0, "o botão também não imprime")
            compare(findChild(t, "totalDeEtiquetas").text, d.limite ? "Até 5.000 por vez" : "Complete a quantidade")
            verify(!!visivel(d.limite ? "Cada impressão leva até 5.000 etiquetas. Diminua a quantidade agora e imprima o restante depois."
                                      : "Complete a quantidade de Filtro de óleo, como 12 ou 2.500. Se não for imprimir, digite 0."))
            compare(guardado()[0].edicao, d.texto)
            retomar()
            compare(campo(0).texto, d.texto, "volta como a pessoa deixou")
            compare(campo(1).texto, "1")
            numero(0, "retomada")
            digitar(0, "7")
            numero(8, "completada")
            verify(!visivel("Complete a quantidade"))
        }
        // A leitura da mesma peça não apaga o que está pela metade nem se perde: vai para outra linha.
        function test_leitura_com_quantidade_pela_metade() {
            abrir({ produtoId: "filtro" })
            digitar(0, "2.50")
            ler("filtro")
            ler("filtro")
            compare([campo(0).texto, campo(1).texto], ["2.50", "2"])
            compare(guardado().map(i => i.edicao), ["2.50", undefined])
            digitar(0, "2.500")
            numero(2502, "completada")
        }
        function test_presa_com_quantidade_pela_metade() {
            Api.liberada = true
            abrir({ produtoId: "disco" })
            digitar(0, "2.50")
            guardado()
            Api.liberada = false
            retomar()
            compare(t.itens.length, 0)
            verify(!!visivel("Disco de freio · quantidade por completar"))
            compare(guardado()[0].edicao, "2.50")
            Api.liberada = true
            t.reconferirBloqueadas()
            compare(campo(0).texto, "2.50")
        }
        // Acima do limite não é "por completar": a presa mostra a quantidade que a pessoa pediu.
        function test_presa_acima_do_limite() {
            Api.liberada = true
            abrir({ produtoId: "disco" })
            digitar(0, "6.000")
            guardado()
            Api.liberada = false
            retomar()
            verify(!!visivel("Disco de freio · 6.000 etiquetas"))
            verify(!visivel("por completar"))
        }
        // Presa e pela metade, a peça lida de novo vai para outra linha, e as duas voltam inteiras quando ela é resolvida.
        function test_presa_pela_metade_nao_se_junta() {
            Api.liberada = true
            abrir({ produtoId: "disco" })
            digitar(0, "2.50")
            ler("disco")
            digitar(0, "3")
            digitar(1, "2.50")
            guardado()
            Api.liberada = false
            retomar()
            ler("disco")
            const presas = () => t.bloqueadas.map(i => i.edicao ?? i.quantidade)
            compare(presas(), [4, "2.50"], "a leitura soma na que está certa")
            t.tirarBloqueada(0)
            ler("disco")
            compare(presas(), ["2.50", 1], "a leitura não apaga a que está pela metade")
            const antes = t.bloqueadas
            Api.liberada = true
            for (const ordem of [antes, antes.slice().reverse()]) {
                t.itens = []
                t.bloqueadas = ordem
                t.reconferirBloqueadas()
                compare(t.bloqueadas.length, 0)
                compare([campo(0).texto, campo(1).texto], ordem.map(i => i.edicao ?? "1"), "resolvida, nenhuma apaga a outra")
            }
        }

        // ---- a lista comprida: a linha que sai da vista é feita de novo ----
        function rolar(lista, passo, parou) {
            for (let i = 0; i < 120 && !parou(); i++) {
                mouseWheel(lista, lista.width / 2, lista.height / 2, 0, passo)
                wait(20)
            }
            verify(parou(), "a roda chega até a ponta da lista")
            wait(300)
        }
        function test_rolar_data() {
            const casos = []
            for (const x of [[1366, 768], [900, 520], [340, 480]])
                for (const texto of x[0] === 1366 ? ["77", "2.500", "2.50", "6.000", ""] : ["77", "2.50"])
                    casos.push({ tag: x.join("x") + " com " + (texto || "vazio"), x: x[0], y: x[1], texto: texto,
                                 vale: { "77": 77, "2.500": 2500 }[texto] ?? 0 })
            return casos
        }
        function test_rolar(d) {
            Api.imprime = false
            tamanho(d.x, d.y)
            const compra = []
            for (let i = 0; i < 30; i++)
                compra.push(["p" + String(i).padStart(2, "0"), 2])
            deCompra(compra)
            const lista = findChild(t, "listaDeEtiquetas")
            // A segunda linha: a primeira é a atual da lista, que o Qt não desfaz.
            campo(1)
            lista.positionViewAtIndex(1, ListView.Contain)
            wait(50)
            digitar(1, d.texto)
            const total = d.vale === 0 ? 0 : d.vale + 58
            const escrito = d.vale === 0 ? d.texto : String(d.vale)
            rolar(lista, -720, () => lista.atYEnd)
            compare(lista.itemAtIndex(1), null, "a linha saiu da vista e foi desfeita")
            // Longe do campo, o Esc ainda pergunta (a linha que tinha o cursor não existe mais).
            keyClick(Qt.Key_Escape)
            tryVerify(() => dialogo.opened, 1000, "o Esc pergunta")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialogo.opened)
            rolar(lista, 720, () => lista.atYBeginning)
            lista.positionViewAtIndex(1, ListView.Contain)
            compare(campo(1).texto, escrito, "o campo mostra o que vale")
            compare(campo(0).texto, "2", "a vizinha fica como estava")
            if (d.x >= 900)
                numero(total, "depois de rolar")
            else
                compare(t.total, total)
            // Continuar dali é continuar o que estava escrito.
            const c = campo(1)
            mouseClick(c.entrada)
            keyClick(Qt.Key_End)
            keyClick(Qt.Key_0)
            compare(c.texto, escrito + "0")
            const g = guardado()[1]
            compare(g.edicao ?? g.quantidade, { "77": 770, "2.50": 2500, "": 0 }[d.texto] ?? escrito + "0")
        }
        // No celular, a lista some enquanto a pessoa olha a folha.
        function test_trocar_de_parte() {
            tamanho(340, 480)
            deCompra([["filtro", 3], ["vela", 2]])
            campo(1)
            findChild(t, "listaDeEtiquetas").positionViewAtIndex(1, ListView.Contain)
            wait(50)
            digitar(1, "2.50")
            t.parte = "folha"
            wait(100)
            t.parte = "pecas"
            wait(100)
            compare([campo(0).texto, campo(1).texto], ["3", "2.50"])
        }
        function test_zero_continua_na_lista() {
            deCompra([["filtro", 3], ["vela", 2], ["disco", 4]])
            digitar(1, "0")
            compare(guardado().map(i => i.quantidade), [3, 0, 4])
            retomar()
            compare(campo(1).texto, "0")
            numero(3, "sem a vela")
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 3 }])
            compare(t.itens.map(i => i.etiqueta.produtoId), ["vela"], "a que não foi impressa continua na lista")
        }
        // Um rascunho estragado não vira 1 calado: o campo volta vazio, para completar.
        function test_rascunho_sem_quantidade() {
            abrir({ rascunhoRecuperado: { estado: { itens: [{ produtoId: "filtro" }] }, resumo: { id: "r1" } } })
            compare(campo(0).texto, "")
            compare(guardado(), [{ produtoId: "filtro", quantidade: 0, edicao: "" }])
            numero(0, "sem quantidade")
        }

        // ---- a queda: o que foi digitado vai sozinho para os Rascunhos ----
        function test_guarda_sozinha_data() {
            return ["77", "2.500", "2.50", "6.000", ""].map(x => ({ tag: x || "vazio", texto: x }))
        }
        function test_guarda_sozinha(d) {
            deCompra([["filtro", 3], ["vela", 2]])
            digitar(1, d.texto)
            const volta = d.texto === "2.500" ? "2500" : d.texto
            const ultimo = () => {
                const g = Api.guardas.length > 0 ? Api.guardas[Api.guardas.length - 1].estado.itens[1] : null
                return g ? (g.edicao ?? String(g.quantidade)) : null
            }
            tryVerify(() => ultimo() === volta, 2000, "guardado sem ninguém pedir: " + ultimo())
            compare(Api.guardas[Api.guardas.length - 1].anotar, false)
            retomar()
            compare([campo(0).texto, campo(1).texto], ["3", volta], "depois da queda, como a pessoa deixou")
        }

        // ---- Esc, seta, F11 e F12 ----
        function test_saidas_data() {
            const casos = []
            for (const saida of ["Esc", "seta", "F11", "F12"])
                for (const texto of ["1.234", "2.50", "", "5.001"])
                    casos.push({ tag: saida + " com " + (texto || "vazio"), saida: saida, texto: texto })
            return casos
        }
        function test_saidas(d) {
            deCompra([["filtro", 3], ["disco", 1500]])
            const c = digitar(0, d.texto)
            const como = () => [t.itens[0].edicao, t.bloqueadas[0].quantidade, c.texto]
            const antes = como()
            if (d.saida === "F12") {
                keyClick(Qt.Key_F12)
                verify(Tema.oculto)
                keyClick(Qt.Key_F12)
            } else if (d.saida === "F11") {
                keyClick(Qt.Key_F11)
                compare(janela.aberta, "TelaPecas")
                compare(Api.guardas.length, 1, "guardado antes de sair")
                janela.voltar()
                tryVerify(() => c.entrada.activeFocus, 1000, "o cursor volta para o campo")
            } else {
                if (d.saida === "Esc")
                    keyClick(Qt.Key_Escape)
                else
                    mouseClick(findChild(t, "setaDeRetorno"))
                tryVerify(() => dialogo.opened, 1000, "pergunta antes de sair")
                keyClick(Qt.Key_Escape)
                tryVerify(() => !dialogo.opened)
                compare(pilha.depth, 2)
                compare(como(), antes, "desistir de sair não muda nada")
                keyClick(Qt.Key_Escape)
                tryVerify(() => dialogo.opened)
                clicar("Anotar")
                tryCompare(pilha, "depth", 1)
                verify(Api.guardas[Api.guardas.length - 1].anotar)
                retomar()
                compare(campo(0).texto, d.texto === "1.234" ? "1234" : d.texto)
                compare(t.bloqueadas[0].quantidade, 1500)
                return
            }
            compare(como(), antes)
            compare(guardado()[1], { produtoId: "disco", quantidade: 1500 })
        }

        // ---- cabe na janela ----
        // O nome é por onde a pessoa sabe de qual peça é cada quantidade e qual ela tira na lixeira.
        TextMetrics { id: medida; elide: Text.ElideRight }
        function test_nome_a_vista_data() {
            const casos = []
            for (const x of [[340, 480], [360, 780], [900, 520], [1366, 768]])
                for (const preco of ["28,00", "1.250,00"])
                    casos.push({ tag: x.join("x") + " com R$ " + preco, x: x[0], y: x[1], preco: preco })
            return casos
        }
        function test_nome_a_vista(d) {
            tamanho(d.x, d.y)
            Api.preco = d.preco
            deCompra([["filtro", 2], ["vela", 2]])
            digitar(1, "2.500")
            const lista = findChild(t, "listaDeEtiquetas")
            for (const n of [0, 1]) {
                const linha = lista.itemAtIndex(n)
                const nome = procurar(linha, i => i.visible && i.text === linha.e.nome)
                medida.font = nome.font
                medida.text = nome.text
                medida.elideWidth = nome.width
                // Na janela larga, o nome inteiro. Na estreita, pelo menos como era antes da volta 11o ("Fi…" com
                // R$ 1.250,00 em 340 px); dar mais espaço ao nome ali é do plano visual.
                const aparece = medida.elidedText.replace("…", "")
                verify(d.x >= 900 ? medida.elidedText === nome.text : aparece.length >= 2,
                       "o nome aparece: \"" + medida.elidedText + "\" em " + nome.width + " px")
                const p = nome.mapToItem(linha, 0, 0)
                verify(p.x >= 0 && p.x + nome.width <= linha.width)
            }
        }
        function test_cabe_data() {
            return [[1366, 768], [900, 520], [360, 780], [340, 480]].map(x => ({ tag: x.join("x"), x: x[0], y: x[1] }))
        }
        function test_cabe(d) {
            tamanho(d.x, d.y)
            abrir({ produtoId: "filtro" })
            const c = entrar(0), e = c.entrada, lista = findChild(t, "listaDeEtiquetas")
            const lugar = () => { const p = c.mapToItem(t, 0, 0); return [p.x, p.y] }
            // O campo, quanto dele aparece na lista e o que está escrito nele.
            const altura = () => Math.min(lista.height, c.mapToItem(lista, 0, 0).y + c.height) - Math.max(0, c.mapToItem(lista, 0, 0).y)
            keyClick(Qt.Key_2)
            const antes = lugar(), via = altura()
            for (const letra of ".500") {
                keyClick(letra)
                wait(30)
                // Na janela mais fina, os botões do topo passam para outra linha quando o número cresce.
                if (d.x >= 900)
                    compare(lugar(), antes, "a linha não sai do lugar enquanto a pessoa digita: " + c.texto)
                compare(altura(), via, "o campo continua à vista: " + c.texto)
            }
            verify(via > 20, "o campo aparece")
            verify(e.contentWidth <= e.width - e.leftPadding - e.rightPadding + 0.5,
                   "2.500 cabe no campo: " + e.contentWidth + " em " + (e.width - e.leftPadding - e.rightPadding))
            keyClick(Qt.Key_A, Qt.ControlModifier)
            for (const letra of "5.001")
                keyClick(letra)
            compare(c.texto, "5.001")
            verify(e.contentWidth <= e.width - e.leftPadding - e.rightPadding + 0.5,
                   "5.001 cabe no campo: " + e.contentWidth + " em " + (e.width - e.leftPadding - e.rightPadding))
            keyClick(Qt.Key_A, Qt.ControlModifier)
            for (const letra of "2.500")
                keyClick(letra)
            const linha = lista.itemAtIndex(0), q = c.mapToItem(linha, 0, 0)
            verify(q.x >= 0 && q.x + c.width <= linha.width)
            keyClick(Qt.Key_Backspace)
            // O resumo fica no topo, sempre à vista; a frase inteira, logo depois da última peça.
            for (const nome of ["totalDeEtiquetas", "acertoDaQuantidade"]) {
                const aviso = findChild(t, nome)
                if (nome === "acertoDaQuantidade")
                    lista.positionViewAtEnd()
                wait(30)
                const p = aviso.mapToItem(t, 0, 0)
                verify(aviso.visible && !aviso.truncated && aviso.contentWidth <= aviso.width + 0.5 && aviso.contentHeight <= aviso.height + 0.5, nome)
                verify(p.x >= 0 && p.x + aviso.width <= t.width && p.y >= 0 && p.y + aviso.height <= t.height, nome + " cabe na tela " + p)
            }
        }
    }
}
'''


def bloco(fonte, inicio, recuo="    "):
    i = fonte.index(recuo + inicio)
    fim = "\n" + recuo + "}"
    return fonte[i:fonte.index(fim, i) + len(fim)]


def suite(raiz):
    fontes = {p.name: p.read_text(encoding="utf-8") for p in (raiz / "app/qml").glob("*.qml")}
    for nome in ("Tema", "Paleta019", "ServicosDaTela"):
        fontes[nome + ".qml"] = (raiz / "app/base" / (nome + ".qml")).read_text(encoding="utf-8")
    fontes["Api.qml"] = API
    fontes["Sistema.qml"] = SISTEMA
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        tipo = arq[:-4]
        unico = "singleton " if tipo in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{tipo} 1.0 {arq}")
    main = fontes["Main.qml"]
    do_main = [bloco(main, f"function {n}(") for n in (
        "retornar", "guardarAntesDeSair", "guardarRascunhosDaPilha", "confirmarDescarteOuAnotar", "abrirBuscaLivreF11",
        "restaurarBuscaLivreF11", "depoisDaTroca")]
    do_main += [bloco(main, 'Shortcut {\n        sequence: "' + k + '"') for k in ("F11", "F12")]
    cena = CENA.replace("DO_MAIN", "\n".join(do_main), 1)
    cena = cena.replace("ESC_DO_MAIN", bloco(main, "Keys.onEscapePressed: (evento) => {\n            janela.retornar(false)", "        "), 1)
    fontes["qmldir"] = "\n".join(modulo) + "\n"
    return {"tst_prova.qml": cena, **{"rustinho/" + k: v for k, v in fontes.items()}}


def limite_igual_ao_do_nucleo(raiz):
    """O limite da tela é o do núcleo: menor, prenderia a pessoa à toa; maior, a impressão seria recusada."""
    nucleo = re.search(r"if total > ([\d_]+) \{", (raiz / "nucleo/src/catalogo/etiquetas.rs").read_text(encoding="utf-8"))
    tela = re.search(r"maximoPorImpressao: (\d+)", (raiz / "app/qml/TelaEtiquetas.qml").read_text(encoding="utf-8"))
    certo = bool(nucleo and tela and int(nucleo[1].replace("_", "")) == int(tela[1]))
    print("PASS   : limite igual ao do núcleo" if certo else "FAIL!  : o limite da tela não é o do núcleo")
    return certo


if __name__ == "__main__":
    args = sys.argv[1:]
    raiz = Path(args.pop(0)) if args and not args[0].startswith("-") else Path(__file__).resolve().parents[2]
    certo = limite_igual_ao_do_nucleo(raiz)
    with TemporaryDirectory(prefix="t019-11o-") as tmp:
        pasta = Path(tmp)
        (pasta / "rustinho").mkdir()
        for nome, dados in suite(raiz).items():
            (pasta / nome).write_text(dados, encoding="utf-8")
        cmd = [os.environ["RUSTINHO_QMLTESTRUNNER"], "-import", tmp, "-input", str(pasta / "tst_prova.qml"), *args]
        saida = subprocess.call(cmd, env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
    sys.exit(saida or (0 if certo else 1))
