#!/usr/bin/env python3
"""Listas dentro de uma página que rola, quando podem ser muitas (LinhasDaPagina.qml, 24/12).

Antes, um Repeater criava todas as linhas, à vista ou não. Agora só as de perto do que está à vista existem:
- a página tem a mesma altura, e rolar até o fim ou voltar mostra as mesmas linhas, sem pulo, com alturas diferentes;
- o Tab e o Shift+Tab passam por todas, uma a uma, também pelas que ainda não existem, e a página acompanha o cursor;
- a pergunta aberta sobre uma linha continua valendo se a linha sai da tela;
- a numeração, as faixas alternadas e o lugar de cada linha são os de antes; até 20 linhas, estão todas criadas;
- nas telas de verdade: Rascunhos, "palavras que o Rustinho aprendeu", backups guardados, peças juntadas (na tela das
  duplicatas) e "Quem fez o quê".

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_linhas_da_pagina.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parent / "bancada024")]
import bancada  # noqa: E402
import qml_024_configuracoes as configuracoes  # noqa: E402
import qml_024_cortes as cortes  # noqa: E402

PROVA = """
import QtQuick
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 420; height: 600
    property var dados: []
    property int nascidas: 0
    function linhas(n, letra) {
        const r = []
        for (let i = 0; i < n; ++i)
            r.push({id: letra + i, texto: letra + i + " " + "palavra ".repeat(i * 7 % 23)})
        return r
    }
    component Linha: Rectangle {
        id: linha
        required property var modelData
        required property int index
        Layout.fillWidth: true
        implicitHeight: texto.implicitHeight + 10
        color: index % 2 ? "#eee" : "#ddd"
        Component.onCompleted: ++nascidas
        Text { id: texto; width: parent.width; text: linha.modelData.texto; wrapMode: Text.WordWrap; font.pixelSize: 14 }
        // Dois botões por linha, nas que têm.
        Repeater {
            model: linha.modelData.botoes || 0
            delegate: Rectangle {
                required property int index
                readonly property string nome: linha.modelData.id + "/" + index
                activeFocusOnTab: true
                x: index * 40; width: 30; height: 14
                color: activeFocus ? "red" : "gray"
            }
        }
    }
    // A mesma página, com o Repeater de antes e com as LinhasDaPagina.
    component Pagina: Flickable {
        width: 400; height: 600
        contentHeight: coluna.implicitHeight
        property alias coluna: coluna
        default property alias conteudo: coluna.data
        ColumnLayout { id: coluna; width: parent.width; spacing: 9 }
    }
    Pagina {
        id: antes
        visible: false
        Rectangle { implicitHeight: 200; Layout.fillWidth: true }
        Repeater { model: dados; delegate: Linha {} }
        Rectangle { implicitHeight: 90; Layout.fillWidth: true }
    }
    Pagina {
        id: p
        Rectangle { id: cabeca; readonly property string nome: "antes"; activeFocusOnTab: true; implicitHeight: 200; Layout.fillWidth: true }
        LinhasDaPagina { id: lista; modelo: dados; spacing: parent.spacing; Layout.fillWidth: true; delegate: Linha {} }
        Rectangle { id: pe; readonly property string nome: "depois"; activeFocusOnTab: true; implicitHeight: 90; Layout.fillWidth: true }
    }
    TestCase {
        name: "LinhasDaPagina"
        when: windowShown
        function todas(item, r) {
            r = r || []
            for (const f of item.children) {
                if (f.modelData !== undefined && f.modelData.texto !== undefined && f.index !== undefined) r.push(f)
                else todas(f, r)
            }
            return r
        }
        function lugares(pagina, naVista) {
            const r = {}
            for (const i of todas(pagina.contentItem)) {
                const y = i.mapToItem(pagina.contentItem, 0, 0).y
                if (!naVista || (y + i.height > pagina.contentY && y < pagina.contentY + pagina.height))
                    r[i.modelData.id] = Math.round(y - (naVista ? pagina.contentY : 0)) + ":" + Math.round(i.height)
            }
            return r
        }
        function mostrar(n) { p.contentY = 0; dados = []; wait(20); nascidas = 0; dados = linhas(n, "a"); waitForRendering(p); wait(50) }
        function fim() { return p.contentHeight - p.height }

        function test_poucas() {
            mostrar(20)
            compare(todas(p.contentItem).length, 20)
            compare(JSON.stringify(lugares(p)), JSON.stringify(lugares(antes)), "LUGAR: diferente do Repeater")
            compare(p.contentHeight, antes.contentHeight)
            // Vazia, não deixa nem o vão.
            dados = []
            wait(50)
            compare(p.contentHeight, 200 + 9 + 90)
        }
        function test_muitas() {
            mostrar(1000)
            verify(todas(antes.contentItem).length === 1000)
            verify(todas(p.contentItem).length <= 100, "LINHAS: " + todas(p.contentItem).length + " criadas de 1000")
            // Nem por um instante: as de antes são 1000, e as outras são estas.
            verify(nascidas - 1000 <= 100, "LINHAS que nasceram e saíram: " + (nascidas - 1000))
            // Descendo e subindo, cada linha à vista anda o que a página andou, e nada mais.
            const conferir = (passo, vezes) => {
                for (let k = 0; k < vezes; ++k) {
                    const a = lugares(p, true)
                    p.contentY = Math.max(0, Math.min(p.contentY + passo, fim()))
                    // O que está à vista já está desenhado neste quadro.
                    waitForRendering(p)
                    const d = lugares(p, true)
                    let juntas = 0
                    for (const id in a)
                        if (d[id]) {
                            const [y0, h0] = a[id].split(":").map(Number), [y1, h1] = d[id].split(":").map(Number)
                            verify(Math.abs(y0 - passo - y1) <= 1 && h0 === h1, "PULO: " + id + " foi de " + a[id] + " para " + d[id] + " com passo " + passo)
                            ++juntas
                        }
                    verify(juntas > 0, "nenhuma linha continuou à vista")
                    verify(Object.keys(d).length > 3, "BURACO: " + JSON.stringify(d))
                    verify(todas(p.contentItem).length <= 100, "LINHAS: " + todas(p.contentItem).length)
                }
            }
            conferir(170, 60)
            // Um salto direto ao fim (a barra, a tecla Fim) e a volta, linha a linha.
            for (let k = 0; k < 4; ++k) {
                p.contentY = fim()
                wait(50)
            }
            const u = lugares(p, true)
            verify(u.a999, "FIM: a última linha não chegou")
            verify(Math.abs(pe.mapToItem(p, 0, 0).y + pe.height - p.height) <= 1, "FIM: sobra ou falta página")
            conferir(-170, 60)
            p.contentY = 0
            wait(50)
            const c = lugares(p, true), r = lugares(antes)
            for (const id in c)
                compare(c[id], r[id], "de volta ao começo, " + id)
        }
        // A página inteira percorrida tem a altura da de antes; e o número da linha é o da lista toda.
        function test_altura_e_numero() {
            mostrar(130)
            for (let k = 0; k < 90; ++k) {
                p.contentY = Math.min(p.contentY + 200, fim())
                wait(5)
                for (const i of todas(p.contentItem)) {
                    compare(dados[i.parent.primeira + i.index].id, i.modelData.id, "NUMERO")
                    compare(i.index % 2, (i.parent.primeira + i.index) % 2, "FAIXA")
                }
            }
            fuzzyCompare(p.contentHeight, antes.contentHeight, 1, "ALTURA da página")
        }
        // O teclado: do que vem antes da lista ao que vem depois, e de volta. `quais`: as linhas que têm botões.
        function test_tab_data() {
            return [{tag: "todas", quais: i => true}, {tag: "poucas, espalhadas", quais: i => i % 47 === 45}, {tag: "nenhuma", quais: i => false}, {tag: "só a última", quais: i => i === 209}]
        }
        function test_tab(d) {
            const janela = p.Window.window, nome = () => janela.activeFocusItem ? janela.activeFocusItem.nome : "ninguém"
            p.contentY = 0
            dados = linhas(210, "a").map((x, i) => Object.assign(x, {botoes: d.quais(i) ? 2 : 0}))
            waitForRendering(p)
            wait(50)
            const caminho = ["antes"]
            dados.forEach(x => { if (x.botoes) caminho.push(x.id + "/0", x.id + "/1") })
            caminho.push("depois")
            const andar = (tecla, por) => {
                for (const esperado of por) {
                    const onde = p.contentY
                    keyClick(tecla)
                    compare(nome(), esperado, "TAB")
                    // Fora da lista, a página é a de sempre: não é ela que manda.
                    if (esperado === "antes" || esperado === "depois")
                        compare(p.contentY, onde, "TAB: a lista rolou a página por causa de " + esperado)
                    // A página rolou até ele, já neste instante.
                    const i = janela.activeFocusItem, y = i.mapToItem(p, 0, 0).y, daLista = i !== cabeca && i !== pe
                    verify(!daLista || y >= -0.5 && y + i.height <= p.height + 0.5, "TAB: o cursor está fora da vista, em " + esperado + ": " + y)
                    waitForRendering(p, 30)
                    const z = i.mapToItem(p, 0, 0).y
                    verify(!daLista || z >= -0.5 && z + i.height <= p.height + 0.5, "TAB: o cursor saiu da vista, em " + esperado + ": " + y + " e depois " + z)
                    verify(todas(p.contentItem).length <= 120, "LINHAS com o Tab: " + todas(p.contentItem).length)
                }
            }
            cabeca.forceActiveFocus(Qt.TabFocusReason)
            andar(Qt.Key_Tab, caminho.slice(1))
            andar(Qt.Key_Backtab, caminho.slice(0, -1).reverse())
        }
        // Rolando para longe com o mouse, o cursor continua na linha dele, e o Tab segue dali.
        function test_cursor_longe() {
            p.contentY = 0
            dados = linhas(300, "a").map(x => Object.assign(x, {botoes: 1}))
            waitForRendering(p)
            const janela = p.Window.window, nome = () => janela.activeFocusItem ? janela.activeFocusItem.nome : "ninguém"
            cabeca.forceActiveFocus(Qt.TabFocusReason)
            for (let k = 0; k < 45; ++k) keyClick(Qt.Key_Tab)
            compare(nome(), "a44/0")
            for (let k = 0; k < 5; ++k) { p.contentY = fim(); wait(50) }
            compare(nome(), "a44/0", "CURSOR: perdido ao rolar")
            verify(todas(p.contentItem).length <= 120, "LINHAS: " + todas(p.contentItem).length)
            keyClick(Qt.Key_Tab)
            compare(nome(), "a45/0", "CURSOR: o Tab não segue dali")
        }
        // Uma linha a menos (a palavra esquecida, o rascunho descartado): a página fica onde estava.
        function test_uma_a_menos() {
            mostrar(200)
            for (let k = 0; k < 20; ++k) { p.contentY += 200; wait(5) }
            const y = p.contentY
            dados = dados.filter(d => d.id !== "a199")
            waitForRendering(p)
            wait(50)
            compare(p.contentY, y, "a página saiu do lugar")
            verify(Object.keys(lugares(p, true)).length > 3)
        }
    }
}
"""

RASCUNHOS = """
    function criadas(achar) { return todos(t, achar).length }
    function test_rascunhos() {
        const r = i => ({id: "t" + i, tipo: "venda", tipoNome: "Venda", titulo: "Venda " + i, resumo: "3 itens", atualizadoTexto: "hoje às 10:12", guardadoHora: "10:12", usuarioNome: "Ana", resumoSha256: "h", estado: "ativo", abandonado: false})
        const muitos = Array.from({length: 300}, (_, i) => r(i))
        Api.respostas.trabalho_listar = {ok: true, dados: {meus: muitos, deOutroCaixa: muitos, deUsuariosDesativados: muitos, deixadosNaQueda: [], outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}, relogioRecuado: false}}
        abrir("TelaRascunhos", {}, "1280x760")
        wait(100)
        const n = criadas(i => i.modelData !== undefined && i.modelData !== null && String(i.modelData.id).startsWith("t"))
        verify(n > 20, "nenhum rascunho à vista: " + n)
        verify(n <= 160, "LINHAS: " + n + " criadas de 900")
    }
    function rascunho(i, mais) {
        return Object.assign({id: "t" + i, tipo: "venda", tipoNome: "Venda", titulo: "Venda " + i, resumo: "3 itens", atualizadoTexto: "hoje às 10:12", guardadoHora: "10:12", usuarioNome: "Ana", usuarioId: "outra",
                              resumoSha256: "h", estado: "ativo", abandonado: false}, mais)
    }
    function responder(meus, deOutroCaixa, desativados) {
        Api.respostas.trabalho_listar = () => ({ok: true, dados: {meus: meus, deOutroCaixa: deOutroCaixa, deUsuariosDesativados: desativados, deixadosNaQueda: [], outrosAtivos: {usuariosComTrabalho: 0, totalTrabalhos: 0}, relogioRecuado: false}})
    }
    // O Tab passa pelos três grupos, por todos os rascunhos de cada um.
    function test_tab_nos_rascunhos() {
        const grupo = (letra, mais) => Array.from({length: 50}, (_, i) => rascunho(letra + i, mais))
        responder(grupo("m"), [], grupo("d"))
        abrir("TelaRascunhos", {}, "1280x760")
        wait(200)
        const dono = () => { let p = w.activeFocusItem; while (p && p.modelData === undefined) p = p.parent; return p && p.modelData ? p.modelData.id : "" }
        todos(t, i => i.text === "Continuar" && typeof i.clicked === "function" && aVista(i))[0].forceActiveFocus(Qt.TabFocusReason)
        const vistos = [], esperados = []
        for (const l of ["m", "d"]) for (let i = 0; i < 50; ++i) esperados.push("t" + l + i)
        for (let k = 0; k < 230 && vistos.length < 101; ++k) {
            const d = dono()
            if (d && vistos[vistos.length - 1] !== d) vistos.push(d)
            keyClick(Qt.Key_Tab)
        }
        compare(vistos.slice(0, 100).join(), esperados.join(), "TAB")
    }
    // A pergunta sobre um rascunho lá de baixo, com a linha dele já fora da tela, vale para ele.
    function test_pergunta_nos_rascunhos() {
        const feitos = []
        responder(Array.from({length: 100}, (_, i) => rascunho(i)), [], [])
        Api.respostas.trabalho_descartar = d => { feitos.push(d.id); return {ok: true, dados: {}} }
        abrir("TelaRascunhos", {}, "1280x760")
        wait(200)
        const pagina = findChild(t, "rolagemDosRascunhos") || todos(t, i => i.contentY !== undefined && i.flickableDirection !== undefined && i.contentHeight > i.height)[0]
        for (let k = 0; k < 4; ++k) { pagina.contentY = pagina.contentHeight - pagina.height; wait(60) }
        const existe = () => todos(t, i => i.modelData !== undefined && i.modelData !== null && i.modelData.id === "t90")[0]
        todos(existe(), i => i.text === "Descartar" && typeof i.clicked === "function")[0].clicked()
        tryVerify(() => ServicosDaTela.janelinhasAbertas.length === 1 && ServicosDaTela.janelinhasAbertas[0].opened, 2000)
        pagina.contentY = 0
        tryVerify(() => !existe(), 1000, "a linha continua criada: a prova não prova nada")
        const pergunta = ServicosDaTela.janelinhasAbertas[0]
        todos(pergunta.contentItem, i => i.text !== undefined && String(i.text).startsWith("Descartar") && typeof i.clicked === "function")[0].clicked()
        tryVerify(() => feitos.length > 0, 1500, "PERGUNTA: o botão não fez nada")
        compare(feitos.join(), "t90")
    }
"""

CONFIGURACOES = """
    function contar(item, achar) {
        let n = achar(item) ? 1 : 0
        for (const f of item.children) n += contar(f, achar)
        return n
    }
    function rolagem() { return procurar(t, i => i.contentY !== undefined && i.flickableDirection !== undefined && i.contentHeight > i.height && i.visible) }
    function linhasDe(marca) { return contar(t, i => i.modelData !== undefined && i.modelData !== null && i.index !== undefined && i.modelData[marca] === true) }
    // As peças juntadas saíram de Configurações: moram na tela das duplicatas, no assistente de XML (decisão de 27/12).
    function abrirDuplicatas() {
        w.abrir("TelaDuplicatas", {})
        tryVerify(() => pilha().currentItem.objectName === "duplicatasXml" && !pilha().busy)
        t = pilha().currentItem
        passar(350)  // a entrada da tela
    }
    function poucas(marca, total) {
        wait(150)
        const n = linhasDe(marca)
        verify(n > 0, "nenhuma linha")
        verify(n <= 100, "LINHAS: " + n + " criadas de " + total)
        // Rolando até o fim, a última chega.
        const f = rolagem()
        for (let k = 0; k < 6; ++k) { f.contentY = f.contentHeight - f.height; wait(40) }
        verify(linhasDe(marca) <= 100, "LINHAS no fim: " + linhasDe(marca))
        return f
    }
    // Anda com o Tab a partir do botão `primeiro`, e diz os registros por onde passou, na ordem.
    function andarComTab(primeiro, chave, total) {
        const vistos = [], janela = primeiro.Window.window
        primeiro.forceActiveFocus(Qt.TabFocusReason)
        for (let k = 0; k < 3 * total && vistos.length <= total; ++k) {
            let p = janela.activeFocusItem
            while (p && (p.modelData === undefined || p.modelData === null || p.modelData[chave] === undefined)) p = p.parent
            if (!p) break
            if (vistos[vistos.length - 1] !== p.modelData[chave]) vistos.push(p.modelData[chave])
            keyClick(Qt.Key_Tab)
        }
        return vistos
    }
    function botaoDe(marca, texto) { return procurar(t, i => i.text === texto && typeof i.clicked === "function" && i.visible && (() => { let p = i; while (p && !(p.modelData && p.modelData[marca])) p = p.parent; return !!p })()) }
    function test_tab_nas_configuracoes() {
        const p = Array.from({length: 70}, (_, i) => ({chave: "c" + i, termo: "palavra" + i, aprendida: true}))
        Api.respostas.corretor_ler = {ok: true, dados: {ligado: true, aprendidas: p, idiomas: []}}
        abrir("corretor")
        wait(150)
        compare(andarComTab(procurar(t, i => i.objectName === "esquecer0"), "chave", 70).join(), p.map(x => x.chave).join(), "TAB nas palavras")
    }
    function test_tab_nos_backups() {
        n.backup.lista = Array.from({length: 70}, (_, i) => ({nome: "b" + i, caminho: "/copias/b" + i, quando: "01/12/2026 18:00", caixa: "caixa1", tamanho: 4096, temSenha: false, antes: false, guardado: true}))
        abrir("backup")
        procurar(t, i => i.buscarNuvem !== undefined).todas = true
        wait(150)
        compare(andarComTab(botaoDe("guardado", "Restaurar"), "nome", 70).join(), n.backup.lista.map(x => x.nome).join(), "TAB nos backups")
    }
    function test_tab_nas_juntadas() {
        const j = Array.from({length: 50}, (_, i) => ({id: "j" + i, nome: "Peça " + i, paraNome: "Outra", disputa: false, circulo: false, sobras: ["1 venda"], juntada: true}))
        Api.respostas.codigos_situacao = {ok: true, dados: {minhas: [], pendentes: 0, pendentesDeste: 0, pessoasPendentes: 0, bloqueio: null, distribuidor: null, repetidos: [], cruzadas: [], esperando: [], pessoasEsperando: [], pessoasRepetidas: [], podeAssumir: false, juntadas: j}}
        abrirDuplicatas()
        wait(150)
        compare(andarComTab(naTela(i => i.objectName === "cadastroDuplicado_j0"), "id", 50).join(), j.map(x => x.id).join(), "TAB nas juntadas")
    }
    function test_palavras_aprendidas() {
        const p = Array.from({length: 600}, (_, i) => ({chave: "c" + i, termo: "palavra" + i, aprendida: true}))
        Api.respostas.corretor_ler = {ok: true, dados: {ligado: true, aprendidas: p, idiomas: []}}
        abrir("corretor")
        poucas("aprendida", 600)
        const u = procurar(t, i => i.objectName === "esquecer599")
        verify(u, "ESQUECER: o botão da última palavra tem outro número")
        const pedidos = []
        Api.respostas.corretor_esquecer = d => { pedidos.push(d.chave); return {ok: false, erro: "Prova"} }
        u.clicked()
        compare(pedidos.join(), "c599", "ESQUECER: outra palavra")
    }
    function test_backups() {
        n.backup.lista = Array.from({length: 400}, (_, i) => ({nome: "b" + i, caminho: "/copias/b" + i, quando: "01/12/2026 18:00", caixa: "caixa1", tamanho: 4096, temSenha: false, antes: false, guardado: true}))
        abrir("backup")
        const b = procurar(t, i => i.buscarNuvem !== undefined)
        compare(linhasDe("guardado"), 0)
        naTela(i => i.objectName === "abrirRestauracao").clicked()
        compare(b.todas,true)
        wait(0)
        verify(linhasDe("guardado") <= 100, "LINHAS ao mostrar todos: " + linhasDe("guardado"))
        poucas("guardado", 400)
    }
    function test_juntadas() {
        Api.respostas.codigos_situacao = {ok: true, dados: {minhas: [], pendentes: 0, pendentesDeste: 0, pessoasPendentes: 0, bloqueio: null, distribuidor: null, repetidos: [], cruzadas: [], esperando: [], pessoasEsperando: [], pessoasRepetidas: [], podeAssumir: false,
            juntadas: Array.from({length: 300}, (_, i) => ({id: "j" + i, nome: "Peça " + i, paraNome: "Outra", disputa: false, circulo: false, sobras: ["1 venda"], juntada: true}))}}
        abrirDuplicatas()
        poucas("juntada", 300)
        verify(naTela(i => i.text !== undefined && String(i.text).indexOf("“Peça 299” juntada") >= 0), "a última não chegou")
    }
    function test_auditoria() {
        Api.respostas.troca_historico = {ok: true, dados: {caixas: [], encerradas: []}}
        Api.respostas.auditoria_listar = {ok: true, dados: Array.from({length: 300}, (_, i) => ({quando: "24/12/2026", usuario: "Ana", caixa: "Caixa 1", descricao: "vendeu " + i, detalhes: ["R$ 10,00"], entidade: "venda", entidadeId: "v" + i, feito: true}))}
        abrir("historico")
        poucas("feito", 300)
        verify(naTela(i => i.text !== undefined && String(i.text).indexOf("vendeu 299") >= 0), "a última não chegou")
    }
"""


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos, codigo = sys.argv[2:], 0
    cena = configuracoes.CENA
    cena = cena[:cena.index("    // ------", cena.index("function disse("))] + CONFIGURACOES + "\n}\n"
    for nome, qml, resto in (("LinhasDaPagina", PROVA, {}), ("Cortes024", cortes.cena(RASCUNHOS), {}),
                             ("Configuracoes024", cena, {"api": configuracoes.API, "extras": {"Sistema": configuracoes.SISTEMA}})):
        meus = [f"{nome}::{c}" for c in casos if f"function {c}(" in qml]
        if meus or not casos:
            codigo |= bancada.rodar(raiz, qml, casos=meus, **resto)
    raise SystemExit(codigo)
