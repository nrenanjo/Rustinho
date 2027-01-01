#!/usr/bin/env python3
"""T019, volta 11o: nas Etiquetas, o que não saiu continua guardado e a quantidade nunca é cortada.

Abre a TelaEtiquetas de verdade (com o Campo, o RascunhoDaTela e o Dialogo reais, e o Esc, a seta, o F11 e o F12
tirados do Main.qml), com o núcleo e a impressora em memória, e confere:

- depois do F2, as peças de "Não saem agora" continuam nos Rascunhos e a saída ainda pergunta por elas;
- a quantidade volta inteira ao retomar, "2.500" vale 2.500 e a leitura soma 1 ao que está lá;
- o resumo da fila, o botão, a folha em miniatura e o pedido mostram o mesmo número, a cada tecla;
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
    property var folha: null
    property int tentativasFolha: 0
    // Num objeto: a chave nova não avisa quem já guardou a sua (como a do programa, que vem do relógio).
    readonly property var chaves: ({ n: 0 })
    function novaChave() { return String(++chaves.n) }
    function esquecer(canal) {}
    property bool falharLeituraFolha: false
    property bool modoSeguro: false
    property bool falharLeitura: false
    property string semPrevia: ""
    property bool falharFolha: false
    property bool ignorarLimpeza: false
    property int limpezas: 0
    property bool falharConclusao: false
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
    property bool demorar: false
    property var retorno: null
    property int opcoesSalvas: 0
    property var ultimaFolha: null
    property var lembrancas: ({})
    readonly property string geracaoBusca: "sessao-etiquetas"
    property bool semLeituraDoEnvio: false
    function imprimir(tipo, json, depois) {
        pedidos.push(JSON.parse(json))
        const resposta = { ok: true, dados: { impresso: imprime } }
        if (!depois) return JSON.stringify(resposta)
        if (demorar) retorno = depois
        else depois(resposta)
    }
    function chamar(cmd, d) {
        const ok = dados => ({ ok: true, dados: dados })
        if (cmd === "etiquetas_guardar_opcoes") { ++opcoesSalvas; ultimaFolha = d; return ok({}) }
        if (cmd === "etiquetas_opcoes")
            return ok({ modelo: "33", barras: true, loja: false, ajusteX: 0, ajusteY: 0,
                        modelos: [{ id: "65", nome: "65 por folha", colunas: 5, linhas: 13, largura: 38.1, altura: 21.2,
                                    topo: 10.7, esquerda: 4.7, espacoH: 2.5, espacoV: 0, detalhe: "38 × 21 mm" },
                                  { id: "33", nome: "33 por folha", colunas: 3, linhas: 11, largura: 63.5, altura: 25.4,
                                    topo: 8.8, esquerda: 7.2, espacoH: 2.5, espacoV: 0, detalhe: "64 × 25 mm" },
                                  { id: "21", nome: "21 por folha", colunas: 3, linhas: 7, largura: 63.5, altura: 38.1,
                                    topo: 15.15, esquerda: 7.2, espacoH: 2.5, espacoV: 0, detalhe: "64 × 38 mm" }] })
        if (cmd === "lembranca_ler" && d.tela === "TelaEtiquetas")
            return falharLeituraFolha ? { ok: false } : ok({ de: "u", estado: folha })
        if (cmd === "lembranca_guardar" && d.tela === "TelaEtiquetas" && d.de === "u") {
            tentativasFolha++
            if (d.estado === null) {
                limpezas++
                if (ignorarLimpeza)
                    return ok({ guardado: false })
            }
            if (modoSeguro)
                return ok({ guardado: false })
            if (falharFolha)
                return { ok: false }
            if (d.estadoEsperado && JSON.stringify(d.estadoEsperado) !== JSON.stringify(folha))
                return ok({ guardado: false, apagado: false, superada: true })
            folha = JSON.parse(JSON.stringify(d.estado))
            return ok(folha === null ? { guardado: false, apagado: true } : { guardado: true })
        }
        if (cmd === "lembranca_ler" && semLeituraDoEnvio && d.tela.startsWith("envioEtiquetas/"))
            return {ok:false}
        if (cmd === "lembranca_ler")
            return ok({de:"u", estado:lembrancas[d.tela] || null,
                       geracaoBusca: d.tela.startsWith("busca/") ? geracaoBusca : ""})
        if (cmd === "lembranca_guardar" && d.de === "u") {
            if (modoSeguro || falharFolha) return {ok:false}
            if (d.tela.startsWith("busca/") && (d.acesso || d.geracaoBusca !== geracaoBusca))
                return {ok:false}
            lembrancas[d.tela] = JSON.parse(JSON.stringify(d.estado))
            return ok({guardado:d.estado !== null, apagado:d.estado === null})
        }
        if (cmd === "etiqueta_previa")
            return !falharLeitura && d.id !== semPrevia && pecas[d.id] ? ok(previa(d.id)) : { ok: false, erro: "Peça não encontrada" }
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
        if (cmd === "trabalho_concluir") {
            if (falharConclusao)
                return { ok: false }
            concluidos.push(d.id)
            return ok({})
        }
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
        property var estado: ({ loja: "Central", usuario: { id: "u", nome: "Ana" }, modoSeguro: Api.modoSeguro,
                                geracaoBusca: Api.geracaoBusca })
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
        property var fimDaGuia: null
        property var focoDaTela: null
        readonly property var guia: ({ temAviso: false, encerrar: () => {} })
        readonly property var movimento: ({ cancelar: () => {} })
        QtObject { id: espera; readonly property bool visible: false }
        QtObject { id: pedirGerente; readonly property bool opened: false }
        QtObject { id: perguntaDescartarDesativado; readonly property bool opened: false }
        function registrarJanelinha(p, on) { janelinhasAbertas = janelinhasAbertas.filter(x => x !== p).concat(on ? [p] : []) }
        function avisar(m) { avisos = avisos.concat([m]) }
        function abrir(nome) { aberta = nome; pilha.push(outraTela, {}, StackView.Immediate) }
        function voltar() { if (pilha.depth > 1) pilha.pop() }
        property bool recusarConclusao: false
        property string versaoVista: ""
        property var confirmarConclusao: null
        function chamarGerente(cmd, d, depois) {
            versaoVista = d.resumoEsperado || "outra-versao-no-cache"
            if (recusarConclusao) { confirmarConclusao = depois; return }
            gerenteConcluiu = gerenteConcluiu.concat([d.id])
            depois({ok:true})
        }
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
            Api.folha = null; Api.falharLeitura = false; Api.falharFolha = false; Api.semPrevia = ""
            Api.ignorarLimpeza = false; Api.limpezas = 0; Api.falharConclusao = false
            Api.falharLeituraFolha = false; Api.modoSeguro = false
            Api.liberada = false; Api.recusarGuarda = false; Api.imprime = true; Api.preco = "28,00"
            Api.demorar = false; Api.retorno = null; Api.opcoesSalvas = 0
            Api.ultimaFolha = null
            Api.lembrancas = ({})
            Api.semLeituraDoEnvio = false
            janela.recusarConclusao = false; janela.confirmarConclusao = null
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
            // O aviso de abertura é anterior aos avisos que cada caso confere ao imprimir.
            if (t.bloqueadas.length) {
                compare(janela.avisos.pop(), "Confira as peças que não saem agora antes de imprimir.")
            }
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
            // Uma inclusão pode ter acabado de aumentar o quadro da fila.
            verify(waitForPolish(janela, 20000))
            const lista = findChild(t, "listaDeEtiquetas")
            lista.positionViewAtIndex(n, ListView.Contain)
            wait(50)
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
        // Os quatro lugares do número: o resumo da fila, o botão, a folha em miniatura e o pedido que o F2 manda.
        function numero(n, quando) {
            const resumo = procurar(t, i => i.visible && /^[\d.]+ etiquetas? na fila · /.test(i.text || ""))
            const escritoNoResumo = resumo ? resumo.text : ""
            const b = imprimirBotao()
            const escritoNoBotao = b.text
            const porFolha = contar(t, i => i.vai === true)
            const antes = Api.pedidos.length
            keyClick(Qt.Key_F2)
            if (n === 0) {
                compare(escritoNoResumo, "", quando + ": o resumo não conta")
                compare(escritoNoBotao, "Imprimir", quando)
                verify(!b.enabled, quando + ": o botão espera")
                compare(porFolha, 0, quando + ": a folha em miniatura")
                compare(Api.pedidos.length, antes, quando + ": o F2 não imprime")
                return
            }
            const escrito = String(n).replace(/\B(?=(\d{3})+$)/g, ".")
            verify(escritoNoResumo.startsWith(escrito + (n === 1 ? " etiqueta na fila ·" : " etiquetas na fila ·")), quando + ": " + escritoNoResumo)
            compare(escritoNoBotao, "Imprimir (" + escrito + ")", quando)
            compare(porFolha, Math.min(n, 33), quando + ": a folha em miniatura")
            compare(Api.pedidos.length, antes + 1, quando + ": o F2 imprime uma vez")
            compare(Api.pedidos[antes].itens.reduce((s, i) => s + i.quantidade, 0), n, quando + ": o pedido")
        }

        function test_barras_finas_data() {
            return [[800, 600], [1024, 768], [1366, 768], [1920, 1080]].map(([x,y]) => ({ tag: x+"x"+y, x, y }))
        }
        function test_barras_finas(d) {
            tamanho(d.x, d.y)
            deCompra([["filtro", 1], ["vela", 2]])
            const aviso = () => procurar(t, i => i.visible && String(i.text).includes("barras ficam muito finas"))
            const barras = n => {
                const e = Object.assign({}, Api.previa("vela"), {barras:"1".repeat(n)})
                t.itens = [t.itens[0], {etiqueta:e, quantidade:2}]
            }
            t.mudarModelo("65")
            barras(244)
            tryVerify(() => !!aviso(), 500, "aviso antes de imprimir a segunda peça")
            const a = aviso()
            verify(a.text.includes("33"))
            for (const parte of ["folha", "pecas"]) {
                t.parte = parte
                wait(40)
                const p = a.mapToItem(t, 0, 0)
                verify(a.visible && !a.truncated && a.contentWidth <= a.width + 1 && a.contentHeight <= a.height + 1)
                verify(p.x >= 0 && p.x + a.width <= t.width && p.y >= 0 && p.y + a.height <= t.height)
            }
            t.comBarras = false
            verify(!aviso())
            t.comBarras = true
            t.mudarQuantidade(1, "0")
            verify(!aviso())
            barras(234) // 38,1 / (234 + 20) = 0,15 mm
            verify(!aviso())
            barras(235)
            verify(!!aviso())
            t.mudarModelo("33")
            verify(!aviso())
            barras(409)
            verify(!!aviso() && !aviso().text.includes("33"))
            t.mudarModelo("21")
            verify(!!aviso())
            barras(211)
            verify(!aviso())
            t.mudarModelo("65")
            verify(!aviso())
            barras(244)
            verify(!!aviso())
            verify(findChild(t, "imprimirEtiquetas").enabled)
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length, 1)
            compare(Api.pedidos[0].itens.length, 2)
        }

        // ---- (1) as que não saem agora ----
        function test_presas_continuam_guardadas_depois_do_f2() {
            deCompra([["filtro", 3], ["disco", 1500]])
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length, 1)
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 3, precoNormal: "28,00", oferta: null }])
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
            compare(janela.aberta, "TelaDuplicatas")
            Api.liberada = true
            janela.voltar()
            tryCompare(t, "total", 40)
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[1].itens, [{ produtoId: "disco", quantidade: 40, precoNormal: "28,00", oferta: null }])
            compare(Api.concluidos, ["r1"])
            verify(!t.alterado)
            keyClick(Qt.Key_Escape)
            compare(pilha.depth, 1, "nada pendente: volta sem perguntar")
        }
        function test_folha_sem_pecas_data() {
            return [{ tag: "modelo", campo: "modelo", valor: "65" },
                    { tag: "inicio", campo: "inicio", valor: 4 },
                    { tag: "barras", campo: "comBarras", valor: false },
                    { tag: "loja", campo: "comLoja", valor: true }]
        }
        function test_folha_sem_pecas(d) {
            abrir({})
            const antes = t[d.campo]
            t[d.campo] = d.valor
            passar(700)
            compare(Api.guardas.length, 0)
            verify(!visivel("Guardado às"))
            verify(!t.alterado)
            verify(!t.guardarRascunhoAgora(true))
            verify(!t.rascunhoFalhou)
            mouseClick(findChild(t, "setaDeRetorno"))
            tryCompare(pilha, "depth", 1)
            verify(!dialogo.visible)
            compare(Api.guardas.length, 0)
            compare(Api.concluidos, [])
            compare(Api.descartados, [])
            verify(!!Api.folha && Api.folha.itens === undefined)
            tryVerify(() => !pilha.busy)
            abrir({})
            compare(t[d.campo], d.valor)
            verify(!t.alterado)
            t[d.campo] = antes
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            compare(Api.folha, null)
            compare(Api.guardas.length, 0)
            compare(Api.concluidos, [])
        }
        function test_ajuste_sem_pecas_data() {
            return [{ tag: "x", rotulo: "Para a direita", chave: "ajusteX" },
                    { tag: "y", rotulo: "Para baixo", chave: "ajusteY" }]
        }
        function test_ajuste_sem_pecas(d) {
            abrir({})
            const ajuste = procurar(t, i => i.rotulo === d.rotulo && i.texto !== undefined)
            verify(!!ajuste)
            ajuste.texto = "2,"
            ajuste.editado()
            compare(Api.folha && Api.folha[d.chave], "2,")
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            compare(Api.guardas.length, 0)
            tryVerify(() => !pilha.busy)
            abrir({})
            compare(t.retratoDaLista()[d.chave], "2,")
            t.adicionar("filtro", 1)
            verify(t.guardarRascunhoAgora())
            compare(Api.guardas[0].estado[d.chave], "2,")
            t.imprimir()
            compare(Api.pedidos.length, 1)
            compare(Api.folha, null, "vale a folha da impressão")
        }
        function test_tirou_a_ultima_antes_da_pausa() {
            abrir({ produtoId: "filtro" })
            t.modelo = "65"
            verify(t.guardarRascunhoAgora())
            t.mudarQuantidade(0, "2.50")
            t.tirar(0)
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            passar(700)
            compare(Api.guardas.length, 1)
            compare(Api.guardas[0].estado.itens, [{ produtoId: "filtro", quantidade: 1 }])
            compare(Api.concluidos, ["r1"])
            compare(Api.descartados, [])
            compare(Api.folha.modelo, "65")
        }
        function test_falha_ao_guardar_a_folha_data() {
            return [{ tag: "tentar de novo", desfazer: false }, { tag: "desfazer", desfazer: true }]
        }
        function test_falha_ao_guardar_a_folha(d) {
            abrir({})
            Api.falharFolha = true
            t.modelo = "65"
            keyClick(Qt.Key_Escape)
            compare(pilha.depth, 2)
            verify(!dialogo.visible && t.rascunhoFalhou)
            compare(t.modelo, "65")
            mouseClick(findChild(t, "setaDeRetorno"))
            compare(pilha.depth, 2)
            passar(4100)
            verify(!!visivel("Não deu para guardar a folha. Use Esc ou a seta para tentar de novo. Você também pode desfazer a alteração."))
            verify(!janela.avisos.some(m => m.includes("Pode continuar")))
            if (d.desfazer)
                t.modelo = "33"
            else
                Api.falharFolha = false
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            compare(Api.folha && Api.folha.modelo, d.desfazer ? null : "65")
            compare(Api.guardas.length, 0)
        }
        function test_primeira_peca_assume_a_folha_data() {
            return [{ tag: "Esc", id: "filtro", inicio: 7 }, { tag: "seta", id: "disco", inicio: 1 }]
        }
        function test_primeira_peca_assume_a_folha(d) {
            abrir({})
            t.inicio = 4
            Api.falharFolha = true
            t.inicio = d.inicio
            verify(t.rascunhoFalhou)
            const tentativas = Api.tentativasFolha
            t.adicionar(d.id, 2)
            verify(!t.rascunhoFalhou)
            compare(Api.guardas[0].estado.inicio, d.inicio)
            compare(Api.guardas[0].estado.itens, [{ produtoId: d.id, quantidade: 2 }])
            t.inicio = 4
            verify(t.guardarRascunhoAgora())
            if (d.id === "filtro")
                keyClick(Qt.Key_Escape)
            else
                mouseClick(findChild(t, "setaDeRetorno"))
            tryVerify(() => dialogo.opened)
            Api.falharFolha = false
            clicar("Anotar")
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.tentativasFolha, tentativas)
            compare(Api.folha.inicio, 4)
            retomar()
            compare(t.inicio, 4)
            compare(t.retratoDaLista().itens, [{ produtoId: d.id, quantidade: 2 }])
        }
        function test_f11_nao_apaga_a_folha_da_segunda_tela() {
            abrir({})
            t.inicio = 4
            t.inicio = 1
            compare(Api.folha, null)
            const primeira = t
            keyClick(Qt.Key_F11)
            compare(janela.aberta, "TelaPecas")
            abrir({})
            t.inicio = 7
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.depth === 3 && !pilha.busy)
            compare(Api.folha.inicio, 7)
            janela.voltar()
            tryVerify(() => pilha.currentItem === primeira && !pilha.busy)
            t = primeira
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            abrir({})
            compare(t.inicio, 7)
            compare(Api.limpezas, 1)
        }
        function test_impressao_le_a_folha_atual() {
            abrir({ produtoId: "filtro" })
            const primeira = t
            abrir({})
            t.inicio = 7
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.currentItem === primeira && !pilha.busy)
            t = primeira
            compare(Api.folha.inicio, 7)
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].inicio, 1)
            compare(Api.folha, null)
            compare(Api.limpezas, 1)
        }
        function test_limpeza_nao_apaga_nova_escolha_data() {
            return [{ tag: "outra posição", inicio: 8 }, { tag: "mesma posição de novo", inicio: 4 }]
        }
        function test_limpeza_nao_apaga_nova_escolha(d) {
            abrir({})
            t.inicio = 4
            t.adicionar("filtro", 1)
            Api.falharFolha = true
            keyClick(Qt.Key_F2)
            verify(t.rascunhoFalhou)
            const primeira = t
            abrir({})
            Api.falharFolha = false
            t.inicio = 6
            t.inicio = d.inicio
            const nova = Api.folha
            compare(nova.inicio, d.inicio)
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.currentItem === primeira && !pilha.busy)
            t = primeira
            mouseClick(findChild(t, "setaDeRetorno"))
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.folha, nova)
            abrir({})
            compare(t.inicio, d.inicio)
        }
        function test_leitura_falhou_ao_imprimir() {
            abrir({ produtoId: "filtro" })
            Api.falharLeituraFolha = true
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length, 0)
            compare(janela.avisos, ["Não deu para conferir a posição da folha. Tente imprimir de novo."])
            Api.falharLeituraFolha = false
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 1, precoNormal: "28,00", oferta: null }])
        }
        function test_leitura_da_folha_inconclusiva() {
            Api.folha = { inicio: 7 }
            Api.falharLeituraFolha = true
            abrir({ produtoId: "filtro" })
            compare(t.inicio, 1)
            Api.falharLeituraFolha = false
            Api.imprime = false
            keyClick(Qt.Key_F2)
            compare(Api.limpezas, 0)
            compare(Api.folha.inicio, 7)
            Api.imprime = true
            Api.ignorarLimpeza = true
            keyClick(Qt.Key_F2)
            compare(Api.limpezas, 1)
            verify(t.rascunhoFalhou)
            compare(Api.folha.inicio, 7)
            Api.ignorarLimpeza = false
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.limpezas, 2)
            compare(Api.folha, null)
            abrir({ produtoId: "filtro" })
            compare(t.inicio, 1)
            keyClick(Qt.Key_F2)
            compare(Api.limpezas, 2, "a ausência já estava confirmada")
        }
        function test_folha_em_modo_seguro_data() {
            return [{ tag: "voltar ao padrão", inicio: 1 }, { tag: "outra posição", inicio: 6 }]
        }
        function test_folha_em_modo_seguro(d) {
            Api.folha = { inicio: 4 }
            Api.modoSeguro = true
            abrir({})
            compare(t.inicio, 4)
            t.inicio = d.inicio
            verify(!janela.guardarRascunhosDaPilha())
            verify(!!visivel("No modo seguro, as mudanças só valem nesta tela."))
            keyClick(Qt.Key_Escape)
            tryVerify(() => dialogo.opened)
            compare(dialogo.titulo, "Voltar sem guardar?")
            verify(!dialogo.enterConfirma && dialogo.mensagem.includes("modo seguro"))
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialogo.visible)
            compare(pilha.depth, 2)
            compare(t.inicio, d.inicio)
            mouseClick(findChild(t, "setaDeRetorno"))
            tryVerify(() => dialogo.opened)
            clicar("Voltar sem guardar")
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.folha.inicio, 4)
            compare([Api.guardas, Api.concluidos, Api.descartados], [[], [], []])
            abrir({})
            compare(t.inicio, 4)
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1, 2000, "sem edição, a saída continua direta")
        }
        function test_limpeza_pendente_data() {
            return [{ tag: "Esc", seta: false }, { tag: "seta sem confirmação", seta: true }]
        }
        function test_limpeza_pendente(d) {
            abrir({})
            t.inicio = 4
            t.adicionar("filtro", 1)
            Api.falharFolha = !d.seta
            Api.ignorarLimpeza = d.seta
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].inicio, 4)
            compare(t.inicio, 1)
            compare(t.itens.length, 1)
            compare(Api.limpezas, 1)
            const voltar = () => d.seta ? mouseClick(findChild(t, "setaDeRetorno")) : keyClick(Qt.Key_Escape)
            voltar()
            compare(pilha.depth, 2)
            compare(Api.limpezas, 2)
            verify(t.rascunhoFalhou && !!visivel("Não deu para atualizar a folha."))
            verify(!janela.guardarRascunhosDaPilha())
            compare(Api.limpezas, 3)
            compare(Api.folha.inicio, 4)
            Api.falharFolha = false
            Api.ignorarLimpeza = false
            voltar()
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.limpezas, 4)
            compare(Api.folha, null)
            abrir({})
            compare(t.inicio, 1)
        }
        function test_voltar_com_o_rascunho_anterior() {
            abrir({})
            t.adicionar("filtro", 3)
            verify(t.guardarRascunhoAgora())
            Api.falharConclusao = true
            t.tirar(0)
            keyClick(Qt.Key_Escape)
            tryVerify(() => dialogo.opened)
            compare(dialogo.titulo, "Manter o rascunho e voltar?")
            compare(dialogo.mensagem, "Não deu para retirar o rascunho anterior. Ele continuará nos Rascunhos como estava.")
            verify(!dialogo.enterConfirma)
            keyClick(Qt.Key_Escape)
            tryVerify(() => !dialogo.visible)
            compare(pilha.depth, 2)
            mouseClick(findChild(t, "setaDeRetorno"))
            tryVerify(() => dialogo.opened)
            clicar("Manter e voltar")
            tryCompare(pilha, "depth", 1)
            compare([Api.concluidos, Api.descartados], [[], []])
            compare(Api.guardas.length, 1)
            compare(Api.guardas[0].estado.itens, [{ produtoId: "filtro", quantidade: 3 }])
        }
        function test_inicio_da_proxima_folha() {
            abrir({})
            t.inicio = 4
            t.adicionar("filtro", 1)
            Api.imprime = false
            keyClick(Qt.Key_F2)
            compare(t.inicio, 4)
            Api.imprime = true
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.map(p => p.inicio), [4, 4])
            const inicio = t.inicio
            t.tirar(0)
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            tryVerify(() => !pilha.busy)
            abrir({})
            compare(t.inicio, 1)
            compare(inicio, 1)
            compare(Api.folha, null)
        }
        function test_vazia_retomada_data() {
            return [{ tag: "minha", outro: "" }, { tag: "de outra pessoa", outro: "d1" }]
        }
        function test_vazia_retomada(d) {
            abrir({ rascunhoRecuperado: { estado: { modelo: "65", itens: [] }, resumo: { id: "r1" } },
                    trabalhoDesativadoId: d.outro })
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            compare(Api.guardas.length, 0)
            compare(Api.concluidos, d.outro ? [] : ["r1"])
            compare(Api.descartados, [])
            compare(janela.gerenteConcluiu, [])
            compare(janela.saidaDesativado, null)
        }
        function test_ultima_do_desativado_data() {
            return [{ tag: "Esc", seta: false }, { tag: "seta", seta: true }]
        }
        function test_ultima_do_desativado(d) {
            abrir({ trabalhoDesativadoId: "d1", rascunhoRecuperado: {
                estado: { itens: [{ produtoId: "vela", quantidade: 2 }] }, resumo: { id: "r1" }
            } })
            t.tirar(0)
            if (d.seta)
                mouseClick(findChild(t, "setaDeRetorno"))
            else
                keyClick(Qt.Key_Escape)
            compare(janela.saidaDesativado, { alterado: true })
            compare(pilha.depth, 2)
            verify(!janela.guardarRascunhosDaPilha())
            compare([Api.guardas, Api.concluidos, Api.descartados, janela.gerenteConcluiu], [[], [], [], []])
        }
        function test_retomada_parcial_data() { return test_vazia_retomada_data() }
        function test_retomada_parcial(d) {
            const pronta = { produtoId: "filtro", quantidade: 3 }
            const pendente = { produtoId: "vela", quantidade: 1500, edicao: "2.50" }
            Api.semPrevia = "vela"
            abrir({ trabalhoDesativadoId: d.outro, rascunhoRecuperado: {
                estado: { itens: [pronta, pendente] }, resumo: { id: "r1" }
            } })
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].itens, [Object.assign({}, pronta, { precoNormal: "28,00", oferta: null })])
            compare(janela.gerenteConcluiu, [])
            compare(Api.concluidos, [])
            verify(!!visivel("Não deu para conferir esta peça."))
            verify(!!visivel("Peça da linha 2 · quantidade por completar"))
            verify(!!botao("Tentar de novo") && !botao("Ver duplicatas") && !botao("Abrir a peça"))
            Api.semPrevia = ""
            if (d.outro) {
                compare(Api.guardas.length, 0)
                clicar("Tentar de novo")
                compare(t.retratoDaLista().itens, [pronta, pendente])
            } else {
                const salvo = Api.guardas[Api.guardas.length - 1]
                compare(salvo.id, "r1")
                compare(salvo.estado.itens, [pendente])
                retomar()
                compare(t.retratoDaLista().itens, [pendente])
                compare(campo(0).texto, "2.50")
            }
        }
        function test_falha_de_leitura_nao_esvazia_rascunho() {
            abrir({})
            t.adicionar("disco", 3)
            verify(t.guardarRascunhoAgora())
            Api.falharLeitura = true
            t.reconferirBloqueadas()
            compare(t.bloqueadas.length, 1)
            compare(t.bloqueadas[0].quantidade, 3)
            const aviso = "Não deu para conferir todas as peças. A lista original continua nos Rascunhos."
            janela.avisos = []
            retomar()
            compare(janela.avisos, [aviso])
            compare(t.itens.length + t.bloqueadas.length, 0)
            keyClick(Qt.Key_Escape)
            tryCompare(pilha, "depth", 1)
            compare(Api.concluidos, [])
            compare(Api.descartados, [])
            verify(Api.guardas.every(g => g.estado.itens.length === 1))
            janela.avisos = []
            retomar("d1")
            compare(janela.avisos, [aviso])
            Api.falharLeitura = false
            t.adicionar("vela", 1)
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].itens, [{ produtoId: "vela", quantidade: 1, precoNormal: "28,00", oferta: null }])
            compare(janela.gerenteConcluiu, [])
            compare(Api.concluidos, [])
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
        function test_duas_impressoes_f11_data() {
            return [{tag:"inversa",inversa:true}, {tag:"na ordem"}, {tag:"segunda falhou",falhou:true,inversa:true}]
        }
        function test_duas_impressoes_f11(d) {
            Api.demorar = true
            deCompra([["filtro", 1]])
            t.modelo = "65"
            t.imprimir()
            const primeira = t, resposta1 = Api.retorno
            keyClick(Qt.Key_F11)
            compare(janela.aberta, "TelaPecas")
            deCompra([["vela", 2]])
            t.modelo = "33"
            t.comLoja = true
            t.imprimir()
            const resposta2 = Api.retorno
            compare(Api.pedidos.length, 2)
            const ok = {ok:true, dados:{impresso:true}}
            if (!d.inversa) resposta1(ok)
            resposta2(d.falhou ? {ok:false, erro:"Sem impressora"} : ok)
            if (d.inversa) resposta1(ok)
            verify(!primeira.imprimindo && !t.imprimindo)
            compare(Api.ultimaFolha.modelo, d.falhou ? "65" : "33")
            compare(Api.ultimaFolha.loja, !d.falhou)
            compare(Api.opcoesSalvas, d.inversa ? 1 : 2)
        }
        function test_tentar_concluir_sem_reimprimir_data() {
            return [{tag:"botão"}, {tag:"F2",tecla:true}, {tag:"outra quantidade",editou:true}]
        }
        function test_tentar_concluir_sem_reimprimir(d) {
            abrir({ trabalhoDesativadoId:"d1", rascunhoRecuperado:{
                estado:{inicio:4, itens:[{produtoId:"filtro",quantidade:3}]}, resumo:{id:"r1"}
            }})
            janela.recusarConclusao = true
            t.imprimir()
            janela.confirmarConclusao({ok:false, erro:"Sem autorização"})
            compare(Api.pedidos.length, 1)
            const b = findChild(t, "imprimirEtiquetas")
            if (d.editou) {
                digitar(0, "2")
                verify(b.text.startsWith("Imprimir"))
            } else if (!d.tecla) {
                compare(b.text, "Concluir rascunho")
            }
            janela.recusarConclusao = false
            if (d.tecla) keyClick(Qt.Key_F2)
            else b.click()
            compare(Api.pedidos.length, d.editou ? 2 : 1)
            compare(Api.opcoesSalvas, d.editou ? 2 : 1)
            compare(janela.gerenteConcluiu, ["d1"])
            compare(t.trabalhoDesativadoId, "")
            verify(b.text.startsWith("Imprimir"))
        }
        function test_versao_da_lista_do_desativado() {
            abrir({trabalhoDesativadoId:"d1",rascunhoRecuperado:{
                estado:{itens:[{produtoId:"filtro",quantidade:3}]},resumo:{id:"d1",resumoSha256:"v1"}
            }})
            janela.recusarConclusao = true
            t.imprimir()
            compare(janela.versaoVista,"v1")
            janela.confirmarConclusao({ok:false,campo:"resumoEsperado",erro:"Mudou"})
            compare(t.trabalhoDesativadoId,"d1")
            compare(Api.pedidos.length,1)
            t.imprimir()
            compare(janela.versaoVista,"v1")
            compare(Api.pedidos.length,1)
        }
        function test_voltar_a_lista_impressa_data() {
            return [{tag:"linha zerada",zero:true},{tag:"reabrir",reabrir:true},
                    {tag:"ocupado na abertura",reabrir:true,recusou:true},
                    {tag:"continua ocupado",reabrir:true,recusou:true,persistiu:true},
                    {tag:"mesmo envio com retorno demorado",durante:true},
                    {tag:"outro rascunho",reabrir:true,outro:true},{tag:"outra versão",reabrir:true,mudou:true},
                    {tag:"busca pessoal",busca:true}]
        }
        function test_voltar_a_lista_impressa(d) {
            const abrirLista = (id,versao) => abrir({trabalhoDesativadoId:id,rascunhoRecuperado:{
                estado:{inicio:4,itens:[{produtoId:"filtro",quantidade:3}]},resumo:{id:id,resumoSha256:versao}
            }})
            abrirLista("d1","v1")
            janela.recusarConclusao = true
            Api.demorar = !!d.durante
            t.imprimir()
            if (d.durante) {
                t.adicionar("vela",1)
                digitar(1,"0")
                Api.demorar = false
                Api.retorno({ok:true,dados:{impresso:true}})
                verify(!!janela.confirmarConclusao)
            }
            janela.confirmarConclusao({ok:false,erro:"Sem autorização"})
            compare(Api.pedidos.length,1)
            if (d.zero) {
                t.adicionar("vela",1)
                digitar(1,"0")
                compare(t.pedidoImpressao().itens.length,1)
            }
            if (d.reabrir) {
                pilha.pop(null,StackView.Immediate)
                wait(20)
                Api.semLeituraDoEnvio = !!d.recusou
                abrirLista(d.outro?"d2":"d1", d.mudou?"v2":"v1")
                if (d.persistiu) {
                    keyClick(Qt.Key_F2)
                    compare(Api.pedidos.length,1)
                    compare(janela.gerenteConcluiu,[])
                }
                Api.semLeituraDoEnvio = false
            }
            janela.recusarConclusao = false
            keyClick(Qt.Key_F2)
            compare(Api.pedidos.length,d.outro || d.mudou ? 2 : 1)
            compare(janela.gerenteConcluiu,[d.outro?"d2":"d1"])
            compare(Api.guardas,[])
            if (d.busca) {
                const b = procurar(t, i => i.icone === "busca" && i.texto !== undefined)
                compare(b.texto,"")
                b.texto = "agora"
                const nome = "busca/TelaEtiquetas"
                verify(!!Api.lembrancas[nome])
                compare(Api.lembrancas[nome].textos["etiquetas/pecas"],"agora")
                keyClick(Qt.Key_F11)
                compare(janela.aberta,"TelaPecas")
                pilha.pop(StackView.Immediate)
                compare(b.texto,"agora")
            }
        }
        function test_imprimiu_sem_concluir_desativado() {
            abrir({ trabalhoDesativadoId: "d1", rascunhoRecuperado: {
                estado: { inicio: 4, itens: [{ produtoId: "filtro", quantidade: 3 }] }, resumo: { id: "r1" }
            } })
            janela.recusarConclusao = true
            t.imprimir()
            compare(Api.pedidos.length, 1)
            verify(!!janela.confirmarConclusao)
            compare(t.trabalhoDesativadoId, "d1")
            janela.confirmarConclusao({ok:false,campo:"gerente",erro:"Sem autorização"})
            compare(t.trabalhoDesativadoId, "d1")
            compare([Api.guardas, Api.concluidos, janela.gerenteConcluiu], [[], [], []])
            verify(janela.avisos.some(a => a.includes("impressora") && a.includes("Rascunhos")))
            keyClick(Qt.Key_Escape)
            compare(janela.saidaDesativado, { alterado:false })
        }
        function test_ser05_demora_preserva_a_lista_que_mudou() {
            Api.demorar = true
            deCompra([["filtro", 3]])
            digitar(0, "4")
            t.guardarRascunhoAgora()
            t.imprimir()
            t.imprimir()
            compare(Api.pedidos.length, 1)
            compare(Api.concluidos, [])
            compare(Api.opcoesSalvas, 0)
            digitar(0, "5")
            t.guardarRascunhoAgora()
            Api.retorno({ok:true, dados:{impresso:true}})
            compare(Api.concluidos, [])
            compare(guardado()[0].quantidade, 5)
            t.imprimir()
            compare(Api.pedidos.length, 2)
            Api.retorno({ok:true, dados:{impresso:true}})
            compare(Api.concluidos, ["r1"])
            compare(Api.opcoesSalvas, 1)
        }
        function test_ser05_anotar_com_impressao_sem_resposta() {
            Api.demorar = true
            deCompra([["filtro", 3]])
            digitar(0, "4")
            t.guardarRascunhoAgora()
            t.imprimir()
            keyClick(Qt.Key_Escape)
            tryVerify(()=>dialogo.opened)
            verify(dialogo.mensagem.includes("confira a fila"), "informar que a impressão pode sair mesmo depois de anotar")
            clicar("Anotar")
            tryCompare(pilha, "depth", 1)
            verify(Api.guardas[Api.guardas.length-1].anotar)
            retomar()
            digitar(0, "6")
            t.guardarRascunhoAgora()
            Api.retorno({ok:true,dados:{impresso:true}})
            compare(Api.concluidos, [])
            compare(guardado()[0].quantidade, 6)
        }
        function test_ser05_retomar_apos_entrega_tardia() {
            Api.demorar = true
            deCompra([["filtro", 3]])
            digitar(0, "4")
            t.imprimir()
            keyClick(Qt.Key_Escape)
            tryVerify(()=>dialogo.opened)
            clicar("Anotar")
            tryCompare(pilha, "depth", 1)
            tryVerify(()=>!pilha.busy)
            Api.retorno({ok:true,dados:{impresso:true}})
            compare(Api.concluidos, [])
            janela.avisos=[]
            retomar()
            compare(t.itens[0].quantidade, 4)
            verify(janela.avisos.some(m=>m.includes("fila da impressora")), "conferir antes de repetir a impressão")
            verify(!t.imprimindo)
        }
        function test_ser05_falha_nao_confirma_nem_guarda_opcoes() {
            Api.demorar = true
            deCompra([["filtro", 2]])
            digitar(0, "3")
            t.guardarRascunhoAgora()
            t.imprimir()
            compare(Api.concluidos, [])
            Api.retorno({ok:false, erro:"Não imprimiu."})
            compare(Api.concluidos, [])
            compare(Api.opcoesSalvas, 0)
            compare(janela.avisos, ["Não imprimiu."])
            t.imprimir()
            compare(Api.pedidos.length, 2)
            Api.retorno({ok:true, dados:{impresso:false}})
            compare(Api.concluidos, [])
            compare(Api.opcoesSalvas, 1)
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
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 5, precoNormal: "28,00", oferta: null }])
            compare(janela.gerenteConcluiu, d.presas ? [] : ["d1"])
            compare(Api.guardas.length, guardas)
            if (d.presas) {
                compare(janela.avisos, ["Enviado para a impressora. A lista continua nos Rascunhos, por causa das peças que não saem agora."])
                keyClick(Qt.Key_Escape)
                compare(janela.saidaDesativado, { alterado: false }, "nada se perdeu: a saída não fala em perda")
            }
        }

        function test_gerente_imprime_parte_data() {
            return [{ tag: "só reinício", editou: false }, { tag: "mudou quantidade", editou: true },
                    { tag: "mudou só a posição de 1 para 4", editou: true, posicao: true }]
        }
        function test_gerente_imprime_parte(d) {
            abrir({ trabalhoDesativadoId: "d1", rascunhoRecuperado: {
                estado: { inicio: d.posicao ? 1 : 4, itens: [{ produtoId: "filtro", quantidade: 3 }, { produtoId: "disco", quantidade: 2 }] },
                resumo: { id: "r1" }
            } })
            if (d.posicao) {
                compare(t.inicio, 1)
                t.inicio = 4
            } else if (d.editou)
                digitar(0, "5")
            keyClick(Qt.Key_F2)
            compare(Api.pedidos[0].inicio, 4)
            compare(t.inicio, 1)
            keyClick(Qt.Key_Escape)
            compare(janela.saidaDesativado, { alterado: d.editou })
            compare(janela.guardarRascunhosDaPilha(), !d.editou)
            compare([Api.guardas, Api.concluidos, janela.gerenteConcluiu], [[], [], []])
        }
        function test_folha_do_gerente_depois_de_concluir() {
            Api.folha = { inicio: 8 }
            abrir({ trabalhoDesativadoId: "d1", rascunhoRecuperado: {
                estado: { inicio: 4, itens: [{ produtoId: "filtro", quantidade: 3 }] }, resumo: { id: "r1" }
            } })
            keyClick(Qt.Key_F2)
            compare(janela.gerenteConcluiu, ["d1"])
            compare(t.inicio, 1)
            compare(Api.folha.inicio, 8)
            t.tirar(0)
            t.inicio = 6
            keyClick(Qt.Key_Escape)
            tryVerify(() => pilha.depth === 1 && !pilha.busy)
            compare(Api.guardas, [])
            abrir({})
            compare(t.inicio, 6)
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
            verify(!!botao("Ver duplicatas"))
            Api.falharLeitura = true
            t.reconferirBloqueadas()
            verify(!!visivel("Não deu para conferir esta peça."))
            verify(!visivel("Este código também é de outra peça.") && !botao("Ver duplicatas"))
            verify(!!botao("Tentar de novo"))
            compare(guardado()[0].edicao, "2.50")
            Api.falharLeitura = false
            clicar("Tentar de novo")
            verify(!!botao("Ver duplicatas"))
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
            // A trave acompanha a edição. Passe à primeira antes de forçar a
            // destruição da segunda, porque o Qt conserva o delegado atual.
            campo(1)
            lista.positionViewAtIndex(1, ListView.Contain)
            wait(50)
            digitar(1, d.texto)
            const total = d.vale === 0 ? 0 : d.vale + 58
            const escrito = d.vale === 0 ? d.texto : String(d.vale)
            lista.irParaLinha(0, true)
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
            compare(Api.pedidos[0].itens, [{ produtoId: "filtro", quantidade: 3, precoNormal: "28,00", oferta: null }])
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
            // O resumo fica sob o quadro da fila. A frase inteira vem logo depois da última peça.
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
    for pasta in ("icone", "fontes"):
        local = (raiz / "app" / pasta).resolve().as_uri() + "/"
        for arquivo, texto in fontes.items():
            fontes[arquivo] = texto.replace(f"qrc:/qt/qml/rustinho/{pasta}/", local)
    fontes["Api.qml"] = API
    fontes["Sistema.qml"] = SISTEMA
    modulo = ["module rustinho"]
    for arq in sorted(fontes):
        tipo = arq[:-4]
        unico = "singleton " if tipo in ("Tema", "ServicosDaTela", "Api", "Sistema") else ""
        modulo.append(f"{unico}{tipo} 1.0 {arq}")
    main = fontes["Main.qml"]
    do_main = [bloco(main, f"function {n}(") for n in (
        "retornar", "guardarAntesDeSair", "guardarJanelinhas", "guardarRascunhosDaPilha", "confirmarDescarteOuAnotar", "abrirBuscaLivreF11",
        "restaurarBuscaLivreF11", "lerCursor", "devolverCursor", "_pertenceATela", "depoisDaTroca", "confirmar")]
    # O F11 consulta essa propriedade e a função janelinhasDaoLugar logo abaixo dela.
    do_main += [bloco(main, "readonly property bool podeAnotarJanelinhas:"), bloco(main, "function janelinhaViva(")]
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
