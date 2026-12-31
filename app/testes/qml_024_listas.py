#!/usr/bin/env python3
"""024 T070. A linha de lista com o comportamento junto (01 §7.2, §7.3 e §7.5), com 1.800 linhas, nos quatro modos.

- uma trave só por lista, que segue as setas e o mouse; a roda, o arrasto e a lista que se refaz, com o ponteiro parado,
  não trocam a linha, e nenhum deles abre nada;
- a linha inteira abre, com um clique ou com o Enter; o botão, o campo e o botão apagado de dentro dela não abrem;
- a lixeira só apaga com o cursor nela, e uma vez só: nem a tecla presa nem o Enter repetido apagam ou abrem a que subiu;
- a linha aberta ao lado tem marca própria, com a palavra; o mouse não a troca;
- o Tab entra pela linha atual, passa pelos botões dela e sai; o que se digita num campo da lista (de uma linha, do
  cabeçalho ou do rodapé) não perde o cursor, nem com o mouse que esbarra, nem com a lista que se refaz;
- a tela que troca o `model` sem avisar, ou tira uma linha dele, também arma o instante de 0,4 s do Enter;
- cada linha tem nome para o leitor de tela; só as linhas à vista existem;
- com o programa de verdade (o Main): o clique dado quando a lista acabou de mudar debaixo do ponteiro não abre a que
  subiu, e o botão direito não abre o menu dela.

Roda a 100% e a 150%.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_listas.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

COMUNS = """
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    function todos(item, achar, l) {
        l = l || []
        if (achar(item)) l.push(item)
        for (const f of item.children) todos(f, achar, l)
        return l
    }
    // Quem está com o cursor: a linha, ou o botão ou campo dela.
    function comCursor(janela) { const f = janela.activeFocusItem; return f && f.objectName === "alvoDaLinha" ? f.parent : f }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
"""

CENA = """
import QtQuick
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    id: cena
    width: 900; height: 560
    property int criadas: 0
    property var abertas: []
    property var apagadas: []
    property var pagas: []
    function pecas(n, de) { return Array.from({length: n}, (_, i) => ({id: "p" + ((de || 0) + i), nome: "Peça " + ((de || 0) + i), preco: "10," + String(i % 100).padStart(2, "0")})) }

    Rectangle {
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        TextInput { id: antes; width: 10; height: 10; activeFocusOnTab: true }
        CabecalhoLista {
            id: titulos
            x: 20; y: 16; width: 500
            colunasDaLista: [{titulo: "Peça"}, {titulo: "Quantidade", largura: 90}, {titulo: "Preço R$", largura: 80, direita: true}, {titulo: "", largura: 128}]
        }
        ListaBase {
            id: lista
            objectName: "listaDeProva"
            x: 20; y: 60; width: 500; height: 460
            delegate: LinhaBase {
                id: linha
                required property int index
                required property var modelData
                ordemDaLinha: index
                nomeDaLinha: modelData.nome + ", R$ " + modelData.preco
                recebeTrave: modelData.total !== true
                fundoDaLinha: modelData.total ? Tema.cabecalhoInicio : "transparent"
                acoesDoMenu: [{nome: "Apagar", icone: "lixeira", perigo: true, fazer: () => cena.apagar(modelData.id)},
                              {nome: "Pagar", fazer: () => cena.pagas.push(modelData.id)}]
                larguraDosBotoes: 128
                onAbriuLinha: cena.abertas.push(modelData.id)
                Component.onCompleted: cena.criadas++
                Text { objectName: "nome"; text: linha.modelData.nome; color: linha.corDoNome; font: linha.letraDoNome; Layout.fillWidth: true }
                TextInput { objectName: "quantidade"; text: "1"; color: linha.corDoTexto; Layout.preferredWidth: 90 }
                Text { objectName: "preco"; text: linha.modelData.preco; color: linha.corDoTexto; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 80 }
                botoesDaLinha: [
                    Botao { objectName: "pagar"; pequeno: true; text: "Pagar"; enabled: linha.modelData.paga !== true; onClicked: cena.pagas.push(linha.modelData.id) },
                    Botao { objectName: "lixeira"; pequeno: true; tipo: "discreto"; icone: "lixeira"; onClicked: cena.apagar(linha.modelData.id) }
                ]
            }
        }
        // A lista que abre um conteúdo ao lado.
        ListaBase {
            id: contas
            property int aberta: 0
            x: 540; y: 60; width: 340; height: 300
            model: ["Caixa geral", "Banco", "Pix", "Cofre"]
            delegate: LinhaBase {
                id: conta
                required property int index
                required property string modelData
                ordemDaLinha: index
                nomeDaLinha: modelData
                duasLinhas: true
                linhaAberta: contas.aberta === index
                onAbriuLinha: contas.aberta = index
                Text { objectName: "nome"; text: conta.modelData; color: conta.corDoNome; font: conta.letraDoNome; Layout.fillWidth: true }
                Text { objectName: "apoio"; text: "Banco"; color: conta.corDoApoio; font: Tema.letra.apoio }
            }
        }
        TextInput { id: depois; x: 880; width: 10; height: 10; activeFocusOnTab: true }
    }
    function apagar(id) { apagadas.push(id); lista.refazerNoLugar(() => { lista.model = lista.model.filter(p => p.id !== id) }) }

    Component {
        id: blocos
        ListaBase {
            width: 400; height: 300
            model: ListModel {
                ListElement { nome: "Vela"; dia: "Hoje" }
                ListElement { nome: "Filtro"; dia: "Hoje" }
                ListElement { nome: "Correia"; dia: "Ontem" }
            }
            section.property: "dia"
            section.delegate: SeparadorDeBloco { required property string section; tituloDoBloco: section }
            delegate: LinhaBase { required property int index; required property string nome; ordemDaLinha: index; nomeDaLinha: nome }
        }
    }
    Component {
        id: paraLer
        ListaBase {
            width: 400; height: 300; model: 40; soParaLer: true
            delegate: LinhaBase { required property int index; ordemDaLinha: index; nomeDaLinha: "Vendedor " + index; onAbriuLinha: cena.abertas.push(index) }
        }
    }
    // Uma lista com onde se escrever fora das linhas que abrem: no cabeçalho, no rodapé e no total. As linhas ficam as
    // mesmas quando ela se refaz.
    Component {
        id: comCampos
        ListaBase {
            id: escrita
            property alias dados: guardados
            property int saidas: 0
            width: 400; height: 480
            model: ListModel { id: guardados }
            header: Item {
                width: 400; height: 44
                Row { TextInput { objectName: "noCabecalho"; width: 200; height: 40 } }
            }
            footer: Item {
                width: 400; height: 60
                TextEdit { objectName: "noRodape"; width: 200; height: 40 }
            }
            delegate: LinhaBase {
                id: escrevivel
                required property int index
                required property string chave
                required property string nome
                required property bool total
                ordemDaLinha: index
                nomeDaLinha: nome
                recebeTrave: !total
                acoesDoMenu: [{nome: "Ver", fazer: () => {}}]
                onAbriuLinha: cena.abertas.push(chave)
                Text { text: escrevivel.nome; Layout.fillWidth: true }
                TextInput { objectName: "naLinha"; Layout.preferredWidth: 90; Layout.preferredHeight: 40; onEditingFinished: escrita.saidas++ }
                // Um botão que não é Botao: o Qt não sabe que ele é um (como o Olho e o Marcar).
                botoesDaLinha: Item { objectName: "simples"; property int vezes: 0; width: 60; height: 40; activeFocusOnTab: true; TapHandler { onTapped: parent.vezes++ } }
            }
            Component.onCompleted: { for (let i = 0; i < 6; ++i) guardados.append(umDado(i, i === 3)) }
            function umDado(i, total) { return {chave: "k" + i, nome: "Peça " + i, total: total === true} }
        }
    }
    // Uma rolagem comum, com um botão cortado embaixo; e uma lista que cresceu por cima.
    Component {
        id: rolagem
        Flickable {
            id: r
            property int cliques: 0
            property alias botao: cortado
            width: 300; height: 200; contentHeight: 600; clip: true
            SeguirFoco { rolagem: r }
            Botao { id: cortado; y: 170; text: "Cortado"; onClicked: r.cliques++ }
        }
    }
    Component {
        id: porCima
        ListView {
            id: v
            width: 300; height: 200; clip: true
            property alias dados: m
            model: ListModel { id: m }
            SeguirFoco { rolagem: v }
            delegate: Item { required property int index; required property int alto; width: 300; height: alto; activeFocusOnTab: true }
        }
    }
    // Uma rolagem com um campo cortado embaixo.
    Component {
        id: rolagemComCampo
        Flickable {
            id: rc
            property alias campo: cortadoDeEscrever
            width: 300; height: 200; contentHeight: 600; clip: true
            SeguirFoco { rolagem: rc }
            Campo { id: cortadoDeEscrever; y: 160; width: 260; rotulo: "Nome" }
        }
    }
    // A tela com a lista numa seção (um FocusScope, como as Secao* e Tela*) e a busca fora dela. Ao fechar a janelinha, ou
    // pelo menu, ela põe o cursor na busca: logo, ou um instante depois.
    Component {
        id: foraDaSecao
        FocusScope {
            id: tf
            width: 700; height: 520
            property var abertas: []
            property int janelas: 0
            property bool depois: false
            // Quem a tela chama quando a janelinha ou o menu fecha: a busca, um botão ou uma caixa de texto, todos fora da seção.
            property string paraQuem: "busca"
            property int cliquesFora: 0
            property alias busca: buscaDeFora
            property alias botao: botaoDeFora
            property alias caixa: caixaDeFora
            property alias lista: listaDaSecao
            property alias janelinha: janelinhaDaLinha
            function focarBusca() {
                const alvo = paraQuem === "botão" ? botaoDeFora : paraQuem === "caixa" ? caixaDeFora : buscaDeFora
                if (depois) Qt.callLater(() => alvo.forceActiveFocus()); else alvo.forceActiveFocus()
            }
            TextInput { id: buscaDeFora; width: 200; height: 30 }
            Botao { id: botaoDeFora; x: 220; pequeno: true; text: "Fora"; onClicked: tf.cliquesFora++ }
            TextEdit { id: caixaDeFora; x: 400; width: 200; height: 30 }
            FocusScope {
                y: 40; width: 600; height: 470
                ListaBase {
                    id: listaDaSecao
                    anchors.fill: parent
                    focus: true
                    model: 8
                    delegate: LinhaBase {
                        id: lf
                        required property int index
                        ordemDaLinha: index
                        nomeDaLinha: "Linha " + index
                        acoesDoMenu: [{nome: "Procurar outra", fazer: () => tf.focarBusca()}]
                        onAbriuLinha: tf.abertas.push(index)
                        Text { text: lf.nomeDaLinha; Layout.fillWidth: true }
                        botoesDaLinha: Botao { objectName: "editar"; pequeno: true; text: "Editar"; onClicked: { tf.janelas++; janelinhaDaLinha.open() } }
                    }
                }
            }
            Dialogo { id: janelinhaDaLinha; titulo: "Editar"; mensagem: "Editar a linha?"; onClosed: tf.focarBusca() }
        }
    }

  TestCase {
    name: "Listas024"
    when: windowShown
COMUNS
    function init() {
        Tema.tema = "dely"; Tema.modoMovimento = "ligado"; Tema.largura = 1280; Tema.altura = 760
        mouseMove(cena, 899, 559)
        antes.forceActiveFocus()
        if (lista._menu) lista._menu.close()
        lista.visible = contas.visible = true
        lista.model = pecas(1800)
        lista.currentIndex = -1
        lista.positionViewAtBeginning()
        contas.currentIndex = -1
        contas.aberta = 0
        abertas = []; apagadas = []; pagas = []
        wait(450)
    }
    // Como no programa, alguém conta à lista onde está o cursor: aqui, a própria janela da prova.
    function initTestCase() { verify(ServicosDaTela.registrar(cena.Window.window), "a janela da prova não pôde contar onde está o cursor") }
    function cleanupTestCase() { ServicosDaTela.desregistrar(cena.Window.window); Tema.tema = "dely"; Tema.modoMovimento = "desligado" }
    function parte(l, i, nome) { return findChild(l.itemAtIndex(i), nome) }
    // O deslize conta no relógio da janela, que atrasa quando o computador está ocupado: esta espera conta no mesmo relógio.
    Timer { id: relogio }
    function deixarAndar(ms) {
        relogio.interval = ms
        relogio.restart()
        tryVerify(() => !relogio.running, 60000, "o relógio da janela parou")
    }
    // O ponteiro entra e anda de verdade: o primeiro ponto depois de entrar só fica anotado.
    function passar(l, i) {
        const r = l.itemAtIndex(i)
        mouseMove(r, 60, r.height / 2 - 2)
        mouseMove(r, 62, r.height / 2)
    }

    // ---- a trave ----
    function test_uma_trave() {
        const t = todos(lista, i => i.objectName === "traveDaLista")
        compare(t.length, 1, "UMA_TRAVE")
        verify(!aVista(t[0]), "trave sem linha atual")
        lista.andarNaLista(1)
        lista.andarNaLista(1)
        verify(aVista(t[0]) && t[0].y === lista.currentItem.y && t[0].height === lista.currentItem.height && t[0].width === 4 && t[0].x === 0, "TRAVE_FORA_DA_LINHA")
        passar(lista, 4)
        compare(lista.currentIndex, 4, "O_MOUSE_NAO_MOVE")
        compare(t[0].y, lista.itemAtIndex(4).y)
        compare(todos(lista, i => i.objectName === "traveDaLista").length, 1, "UMA_TRAVE")
        // Uma linha marcada só: a do fundo da seleção é a da trave.
        const pintadas = todos(lista.contentItem, i => i.ordemDaLinha !== undefined && Qt.colorEqual(i.corDoFundo, Tema.selecao))
        compare(pintadas.length, 1)
        compare(pintadas[0].ordemDaLinha, 4)
    }
    function test_desliza_ou_nao() {
        Tema.modoMovimento = "desligado"
        const t = findChild(lista, "traveDaLista")
        lista.currentIndex = 0
        deixarAndar(200)
        compare(t.y, 0)
        lista.currentIndex = 3
        verify(t.y < lista.currentItem.y, "não desliza")
        deixarAndar(400)
        compare(t.y, lista.currentItem.y, "não chega à linha")
        Tema.modoMovimento = "ligado"
        lista.currentIndex = 0
        compare(t.y, 0, "MOVIMENTO_REDUZIDO")
    }
    function test_setas() {
        lista.forceActiveFocus()
        compare(lista.currentIndex, 0, "o cursor na lista escolhe a primeira")
        keyClick(Qt.Key_Down); compare(lista.currentIndex, 1)
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Up); compare(lista.currentIndex, 1)
        keyClick(Qt.Key_PageDown); compare(lista.currentIndex, 9)
        keyClick(Qt.Key_PageUp); compare(lista.currentIndex, 1)
        keyClick(Qt.Key_End)
        compare(lista.currentIndex, 1799)
        for (const tecla of [Qt.Key_Down, Qt.Key_PageDown, Qt.Key_End]) { keyClick(tecla); compare(lista.currentIndex, 1799, "VOLTOU_NA_PONTA") }
        const u = lista.currentItem
        verify(u.y + u.height + Tema.margem <= lista.contentY + lista.height + 0.5 || u.y + u.height <= lista.contentY + lista.height, "a última fica cortada")
        verify(u.activeFocus, "o cursor não acompanhou")
        keyClick(Qt.Key_Home)
        compare(lista.currentIndex, 0)
        for (const tecla of [Qt.Key_Up, Qt.Key_PageUp, Qt.Key_Home]) { keyClick(tecla); compare(lista.currentIndex, 0, "VOLTOU_NA_PONTA") }
        verify(lista.currentItem.y >= lista.contentY, "a primeira fica cortada")
        verify(aVista(findChild(lista, "anelDaLista")), "SEM_ANEL")
        antes.forceActiveFocus()
        verify(!aVista(findChild(lista, "anelDaLista")))
        compare(abertas.length, 0)
    }
    function test_pula_o_total() {
        const p = pecas(6)
        p[3].total = true
        p.push({id: "t", nome: "Total do período", preco: "60,00", total: true})
        lista.model = p
        lista.forceActiveFocus()
        for (const quer of [1, 2, 4, 5, 5]) { keyClick(Qt.Key_Down); compare(lista.currentIndex, quer, "PARA_NO_TOTAL") }
        keyClick(Qt.Key_Up); keyClick(Qt.Key_Up); compare(lista.currentIndex, 2, "PARA_NO_TOTAL")
        keyClick(Qt.Key_End); compare(lista.currentIndex, 5, "PARA_NO_TOTAL")
        passar(lista, 6)
        compare(lista.currentIndex, 5, "o mouse põe a trave no total")
        mouseClick(lista.itemAtIndex(6), 60, 20)
        compare(abertas.length, 0, "o total abriu")
        compare(lista.itemAtIndex(6).corDoFundo, Tema.cabecalhoInicio)
    }

    // ---- o mouse ----
    function test_ponteiro_parado() {
        passar(lista, 2)
        compare(lista.currentIndex, 2, "O_MOUSE_NAO_MOVE")
        const r = lista.itemAtIndex(2), p = r.mapToItem(cena, 62, r.height / 2)
        for (let i = 0; i < 4; ++i) { mouseWheel(cena, p.x, p.y, 0, -120); wait(60) }
        tryCompare(lista, "moving", false)
        verify(lista.contentY > 60, "a roda não rolou: a prova não vale")
        compare(lista.currentIndex, 2, "A_RODA_TROCOU")
        // Por programa, e com a lista que se refaz.
        lista.contentY = 700; wait(80)
        compare(lista.currentIndex, 2, "ROLAR_TROCOU")
        lista.contentY = 0
        lista.refazerNoLugar(() => { lista.model = pecas(1800, 5000) }); wait(80)
        compare(lista.currentIndex, 2, "A_LISTA_REFEITA_TROCOU")
        compare(abertas.length, 0)
        // Um passo do ponteiro, e a trave vem.
        lista.contentY = 168; wait(80)
        mouseMove(cena, p.x + 3, p.y)
        verify(lista.currentIndex > 2, "O_MOUSE_NAO_MOVE depois da roda")
        // O mouse que passa numa linha cortada não rola a lista.
        lista.contentY = 30; wait(60)
        mouseMove(cena, 100, 63); mouseMove(cena, 103, 64)
        compare(lista.currentIndex, 0)
        compare(lista.contentY, 30, "O_MOUSE_ROLOU")
        lista.itemAtIndex(3).forceActiveFocus(); wait(60)
        lista.contentY = 30
        mouseMove(cena, 100, 62); mouseMove(cena, 104, 64); wait(60)
        compare(lista.contentY, 30, "O_MOUSE_ROLOU com o cursor na lista")
    }
    function test_lista_que_aparece_debaixo_do_ponteiro() {
        lista.visible = false
        mouseMove(cena, 100, 300); mouseMove(cena, 104, 304)
        lista.currentIndex = 0
        lista.visible = true
        wait(120)
        compare(lista.currentIndex, 0, "APARECEU_E_TROCOU")
    }
    function test_arrastar_nao_abre_data() {
        return [{tag: "para cima", x: 0, y: -60}, {tag: "para baixo", x: 0, y: 60}, {tag: "de lado", x: 90, y: 0}]
    }
    function test_arrastar_nao_abre(d) {
        lista.contentY = 300
        lista.currentIndex = 7
        wait(30)
        const y = lista.contentY
        mousePress(lista, 100, 200)
        for (let i = 1; i <= 6; ++i) { mouseMove(lista, 100 + d.x * i / 6, 200 + d.y * i / 6, 15) }
        mouseRelease(lista, 100 + d.x, 200 + d.y)
        tryCompare(lista, "moving", false, 3000)
        wait(60)
        compare(abertas.length, 0, "ABRIU_AO_ARRASTAR")
        verify(d.y === 0 || lista.contentY !== y, "o arrasto não rolou: a prova não vale")
        if (d.y) compare(lista.currentIndex, 7, "O_ARRASTO_TROCOU")
    }
    // Levar a lista e voltar ao mesmo ponto antes de soltar também é arrastar, e não clicar.
    function test_arrastar_e_voltar_nao_abre_data() {
        const l = []
        for (const passo of [3, 5, 9, 15, 30, 60])
            for (const ate of [-168, 168, -24])
                if (passo < Math.abs(ate))  // de uma vez só, a lista nem anda
                    l.push({tag: ate + " de " + passo + " em " + passo, passo: passo, ate: ate})
        return l
    }
    function test_arrastar_e_voltar_nao_abre(d) {
        lista.contentY = 300
        lista.currentIndex = 7
        wait(30)
        const y = lista.contentY, n = Math.max(1, Math.round(Math.abs(d.ate) / d.passo))
        let longe = 0
        mousePress(lista, 100, 200)
        for (let i = 1; i <= n; ++i) { mouseMove(lista, 100, 200 + d.ate * i / n, 5); longe = Math.max(longe, Math.abs(lista.contentY - y)) }
        for (let i = n - 1; i >= 0; --i) mouseMove(lista, 100, 200 + d.ate * i / n, 5)
        wait(120)
        mouseRelease(lista, 100, 200)
        tryCompare(lista, "moving", false, 3000)
        wait(60)
        verify(longe > 0, "o arrasto não rolou: a prova não vale")
        compare(abertas.length, 0, "ABRIU_AO_ARRASTAR_E_VOLTAR")
        // O clique de verdade, logo depois, continua abrindo.
        wait(600)
        mouseClick(lista, 100, 200)
        tryVerify(() => abertas.length === 1, 1000, "O_CLIQUE_DEIXOU_DE_ABRIR")
    }
    // A lista muda com a mão ainda na linha (outro caixa salvou uma peça), e a linha apertada deixa de existir. Arrastar a
    // lista depois disso não pode chamar a que sumiu: o Rustinho fechava sozinho (30/12/2026).
    function test_a_linha_some_com_a_mao_nela_data() { return [{tag: "dedo", dedo: true}, {tag: "mouse", dedo: false}] }
    function test_a_linha_some_com_a_mao_nela(d) {
        failOnWarning(/./)
        const modelo = lista.model, t = d.dedo ? touchEvent(lista) : null
        const aperta = y => t ? t.press(1, lista, 100, y).commit() : mousePress(lista, 100, y)
        const anda = y => { t ? t.move(1, lista, 100, y).commit() : mouseMove(lista, 100, y); wait(15) }
        const solta = y => t ? t.release(1, lista, 100, y).commit() : mouseRelease(lista, 100, y)
        lista.contentY = 0
        wait(30)
        aperta(200)
        wait(30)
        lista.model = null
        lista.model = modelo
        wait(60)
        solta(200)
        wait(60)
        const y = lista.contentY
        aperta(300)
        for (let i = 1; i <= 8; ++i) anda(300 - 20 * i)
        solta(140)
        tryCompare(lista, "moving", false, 3000)
        verify(lista.contentY !== y, "o arrasto não rolou: a prova não vale")
        compare(abertas.length, 0)
        wait(600)
        mouseClick(lista, 100, 200)
        tryVerify(() => abertas.length === 1, 1000, "O_CLIQUE_DEIXOU_DE_ABRIR")
    }
    function test_dedo() {
        lista.currentIndex = 1
        const y = lista.contentY
        let t = touchEvent(lista)
        t.press(1, lista, 100, 300).commit()
        for (let i = 1; i <= 6; ++i) { t.move(1, lista, 100, 300 - 20 * i).commit(); wait(15) }
        t.release(1, lista, 100, 180).commit()
        tryCompare(lista, "moving", false, 3000)
        verify(lista.contentY > y, "o dedo não rolou: a prova não vale")
        compare(lista.currentIndex, 1, "O_DEDO_TROCOU")
        compare(abertas.length, 0, "O_DEDO_ABRIU")
        lista.contentY = 0; wait(30)
        t = touchEvent(lista)
        t.press(1, lista, 60, 56 * 4 + 20).commit()
        t.release(1, lista, 60, 56 * 4 + 20).commit()
        compare(abertas, ["p4"], "o toque não abre")
        wait(50); verify(!lista._menu || !lista._menu.visible, "O_DEDO_ABRIU_O_MENU")
        compare(lista.currentIndex, 4)
    }
    // Depois de um arrasto, o primeiro ponto do ponteiro só fica anotado: o dedo que arrasta também manda pontos de mouse,
    // e o lugar onde ele soltou não é alguém que anda com o mouse. Numa lista que cabe inteira nada rola, e só isso segura a trave.
    function test_pulo_depois_do_arrasto() {
        contas.currentIndex = 0
        // O ponteiro já estava na lista e andou: sem o arrasto, o próximo ponto levaria a trave.
        mouseMove(contas, 100, 30); mouseMove(contas, 101, 31)
        compare(contas.currentIndex, 0, "a trave saiu antes do arrasto: a prova não vale")
        mousePress(contas, 101, 31)
        for (let i = 1; i <= 8; ++i) mouseMove(contas, 101, 31 + 22 * i, 15)
        mouseRelease(contas, 101, 207)
        verify(!contas.moving && contas.contentY === contas.originY, "a lista rolou: a prova não vale")
        verify(contas.indexAt(101, 207) > 1, "o arrasto não passou de linha: a prova não vale")
        compare(contas.currentIndex, 0, "O_ARRASTO_TROCOU")
        mouseMove(contas, 103, 209)
        compare(contas.currentIndex, 0, "O_PULO_DEPOIS_DO_ARRASTO_TROCOU")
        mouseMove(contas, 106, 212)
        compare(contas.currentIndex, contas.indexAt(106, 212), "O_MOUSE_NAO_MOVE depois do arrasto")
        compare(contas.aberta, 0, "o arrasto abriu uma conta")
    }
    // O botão direito com a lista ainda correndo não abre o menu: a linha embaixo dele não para no lugar.
    function test_direito_no_embalo() {
        lista.flick(0, -4000)
        tryVerify(() => lista.moving && lista.contentY > 56, 2000, "a lista não correu: a prova não vale")
        mouseClick(lista, 120, 200, Qt.RightButton)
        // No Qt 6.8 o aperto já para a lista e o clique não chega à linha; no 6.12 ela continua correndo.
        const correndo = lista.moving
        wait(30)
        if (correndo)
            verify(!lista._menu || !lista._menu.visible, "O_MENU_NO_EMBALO")
        else
            console.log("o aperto parou a lista: aqui não se prova o menu no embalo")
        tryCompare(lista, "moving", false, 5000)
        mouseClick(lista, 120, 200, Qt.RightButton)
        tryVerify(() => lista._menu && lista._menu.opened, 1000, "SEM_MENU com a lista parada")
        lista._menu.close()
        tryVerify(() => !lista._menu.visible, 1000)
        compare(abertas.length, 0); compare(pagas.length, 0); compare(apagadas.length, 0)
    }

    // ---- abrir ----
    function test_clique_abre_uma_vez() {
        lista.currentIndex = 0
        const y = lista.contentY
        mouseClick(lista.itemAtIndex(5), 60, 20)
        compare(abertas, ["p5"], "o clique abre a linha clicada, uma vez")
        compare(lista.currentIndex, 5, "a trave não foi para a clicada")
        compare(lista.contentY, y, "o clique rolou")
        verify(antes.activeFocus, "o clique tirou o cursor de quem o tinha")
    }
    function test_controle_nao_abre() {
        mouseClick(parte(lista, 2, "pagar"))
        compare(pagas, ["p2"]); compare(abertas.length, 0, "O_BOTAO_ABRIU")
        mouseClick(parte(lista, 2, "quantidade"))
        verify(parte(lista, 2, "quantidade").activeFocus); compare(abertas.length, 0, "O_CAMPO_ABRIU")
        const p = pecas(20); p[3].paga = true
        lista.model = p
        const b = parte(lista, 3, "pagar"), c = b.mapToItem(cena, b.width / 2, b.height / 2)
        verify(!b.enabled)
        mouseClick(cena, c.x, c.y)
        compare(pagas.length, 1); compare(abertas.length, 0, "O_BOTAO_APAGADO_ABRIU")
        // Com o mouse e com o dedo, também o botão feito à mão, na linha atual ou noutra.
        const l = escreviveis()
        l.irParaLinha(1)
        for (const i of [1, 2]) {
            const s = findChild(l.itemAtIndex(i), "simples")
            mouseClick(s); compare(s.vezes, 1)
            const t = touchEvent(s)
            t.press(1, s, 20, 20).commit(); t.release(1, s, 20, 20).commit()
            compare(s.vezes, 2, "o dedo não chegou ao botão: a prova não vale")
        }
        compare(abertas.length, 0, "O_BOTAO_ABRIU a linha")
    }
    function test_enter() {
        lista.forceActiveFocus()
        keyClick(Qt.Key_Down)
        keyClick(Qt.Key_Return); compare(abertas, ["p1"], "ENTER_MUDO")
        keyClick(Qt.Key_Enter); compare(abertas.length, 2)
        keyClick(Qt.Key_Space); compare(abertas.length, 3)
        compare(apagadas.length, 0, "O_ENTER_APAGOU")
        // A busca move a linha sem perder o cursor. O Enter na lista abre a linha escolhida.
        antes.forceActiveFocus()
        lista.andarNaLista(1)
        verify(antes.activeFocus, "andar tirou o cursor da busca")
        compare(abertas.length, 3)
        lista.forceActiveFocus()
        keyClick(Qt.Key_Return)
        compare(abertas[3], "p2")
    }

    // ---- a lixeira ----
    // O instante de 0,4 s só se prova dentro dele: com a máquina cheia, os gestos podem demorar mais, e aí se faz de novo.
    // Por isso o que os gestos não podem fazer se confere depois, quando já se sabe que eles couberam no instante.
    function noInstante(preparar, gestos) {
        for (let vez = 0; vez < 10; ++vez) {
            if (vez) init()
            preparar()
            const t = Date.now()
            gestos()
            if (Date.now() - t < 400)
                return
        }
        fail("A MÁQUINA NÃO DEIXOU PROVAR: dez vezes, os gestos passaram de 0,4 s")
    }
    function test_lixeira_uma_vez_so_data() { return [{tag: "do meio", i: 3, quer: "p3"}, {tag: "a última", i: 9, quer: "p9"}, {tag: "a primeira", i: 0, quer: "p0"}] }
    function test_lixeira_uma_vez_so(d) {
        noInstante(() => {
            lista.model = pecas(10)
            lista.currentIndex = d.i
            parte(lista, d.i, "lixeira").forceActiveFocus(Qt.TabFocusReason)
        }, () => {
            keyClick(Qt.Key_Return)
            compare(apagadas, [d.quer], "a lixeira não apagou")
            keyClick(Qt.Key_Return); keyClick(Qt.Key_Enter); keyClick(Qt.Key_Space)
        })
        compare(apagadas, [d.quer], "APAGOU_DUAS")
        compare(abertas.length, 0, "ABRIU_A_QUE_SUBIU")
        verify(lista.activeFocus && comCursor(cena.Window.window) === lista.currentItem, "o cursor se perdeu")
        // Passado o instante, o Enter abre a linha em que a trave está. Nunca apaga.
        wait(450)
        keyClick(Qt.Key_Return)
        compare(abertas, [lista.model[lista.currentIndex].id])
        compare(apagadas.length, 1)
    }
    function test_lixeira_nao_guarda_o_cursor() {
        // Saiu da lixeira pelas setas e voltou à linha: o cursor está na linha, não na lixeira.
        lista.currentIndex = 3
        parte(lista, 3, "lixeira").forceActiveFocus(Qt.TabFocusReason)
        keyClick(Qt.Key_Down)
        compare(lista.currentIndex, 4)
        keyClick(Qt.Key_Up)
        compare(comCursor(cena.Window.window), lista.itemAtIndex(3), "ENTER_NA_LIXEIRA")
        keyClick(Qt.Key_Return)
        compare(apagadas.length, 0, "ENTER_NA_LIXEIRA"); compare(abertas, ["p3"])
        // Saiu da lista e voltou.
        for (const espera of [0, 30]) {
            parte(lista, 3, "lixeira").forceActiveFocus(Qt.TabFocusReason)
            antes.forceActiveFocus()
            if (espera) wait(espera)
            lista.forceActiveFocus()
            compare(comCursor(cena.Window.window), lista.itemAtIndex(3), "ENTER_NA_LIXEIRA depois de sair, " + espera)
        }
        // Com o cursor na lixeira, o mouse que anda leva a trave e o cursor para a linha dele.
        parte(lista, 3, "lixeira").forceActiveFocus(Qt.TabFocusReason)
        passar(lista, 6)
        compare(lista.currentIndex, 6)
        keyClick(Qt.Key_Return)
        compare(apagadas.length, 0, "ENTER_NA_LIXEIRA de outra linha"); compare(abertas[1], "p6")
    }
    function test_recarregar_no_lugar() {
        lista.contentY = 5600; wait(30)
        lista.currentIndex = 104; wait(30)
        const y = lista.contentY
        // Chegaram duas por cima e uma saiu lá embaixo: a trave fica na mesma peça.
        lista.refazerNoLugar(() => { lista.model = pecas(2, 9000).concat(pecas(1700)) })
        compare(lista.model[lista.currentIndex].id, "p104", "TROCOU_DE_PECA")
        compare(lista.contentY, y, "VOLTOU_AO_COMECO")
        lista.refazerNoLugar(() => { lista.model = pecas(3) })
        compare(lista.currentIndex, 2); compare(lista.contentY, 0)
        lista.refazerNoLugar(() => { lista.model = [] })
        compare(lista.currentIndex, -1)
        compare(abertas.length, 0)
    }

    // ---- o Tab ----
    function test_tab() {
        lista.currentIndex = 2
        antes.forceActiveFocus()
        const nomes = []
        const quem = () => { const f = comCursor(cena.Window.window); return f === antes ? "antes" : f === depois ? "depois" : f.ordemDaLinha !== undefined ? "linha " + f.ordemDaLinha : f === contas ? "contas" : f.objectName }
        for (let i = 0; i < 5; ++i) { keyClick(Qt.Key_Tab); nomes.push(quem()) }
        compare(nomes, ["linha 2", "pagar", "lixeira", "linha 0", "depois"], "TAB")
        compare(contas.currentIndex, 0)
        const volta = []
        for (let i = 0; i < 5; ++i) { keyClick(Qt.Key_Backtab); volta.push(quem()) }
        compare(volta, ["linha 0", "lixeira", "pagar", "linha 2", "antes"], "SHIFT_TAB")
        compare(lista.currentIndex, 2, "o Tab mudou a linha")
    }
    function test_tab_mostra_a_linha() {
        // A atual ficou longe: o Tab a traz, inteira, também quando é a última.
        for (const i of [2, 1799]) {
            lista.currentIndex = i
            antes.forceActiveFocus()
            lista.contentY = 20000; wait(30)
            keyClick(Qt.Key_Tab); wait(60)
            const r = lista.currentItem
            compare(lista.currentIndex, i)
            verify(r.y >= lista.contentY - 0.5 && r.y + r.height <= lista.contentY + lista.height + 0.5, "FORA_DA_VISTA: a linha " + i)
        }
        lista.positionViewAtEnd()
        const u = lista.currentItem
        fuzzyCompare(lista.contentY + lista.height - u.y - u.height, Tema.margem, 1, "a última está colada na borda")
        compare(findChild(lista, "fimDeListaDeProva").height, Tema.margem)
    }
    // O Qt faz aos poucos, nas folgas, as linhas logo abaixo das que se veem. O Tab nunca para no botão de uma linha pela metade.
    function test_tab_com_linha_pela_metade() {
        // Com muitas linhas por fazer, em toda volta alguma ainda está pela metade quando o Tab chega.
        const folga = lista.cacheBuffer
        lista.cacheBuffer = 6000
        try {
            for (let k = 0; k < 20; ++k) {
                antes.forceActiveFocus()
                lista.contentY = 900 * k
                wait(1 + k % 12)
                lista.currentIndex = 1700 + k
                keyClick(Qt.Key_Tab)
                compare(lista.currentIndex, 1700 + k, "LINHA_PELA_METADE, na volta " + k)
            }
        } finally {
            lista.cacheBuffer = folga
        }
    }
    // O campo de uma linha cortada embaixo: o clique põe o cursor nele, a lista rola até ele inteiro, e a linha não abre.
    function test_clique_no_campo_da_linha_cortada() {
        lista.currentIndex = 0
        const i = 5, q = parte(lista, i, "quantidade")
        // Só a metade de cima do campo à vista.
        lista.contentY = q.mapToItem(lista.contentItem, 0, 0).y + q.height / 2 - lista.height
        wait(450)
        const topo = q.mapToItem(lista, 0, 0).y
        verify(topo < lista.height - 4 && topo + q.height > lista.height, "o campo não está cortado: a prova não vale (" + topo + ")")
        const y = lista.contentY
        mouseClick(lista, q.mapToItem(lista, q.width / 2, 0).x, (topo + lista.height) / 2)
        verify(q.activeFocus, "o clique não pôs o cursor no campo")
        compare(lista.currentIndex, i, "a trave não veio ao campo")
        tryVerify(() => q.mapToItem(lista, 0, q.height).y <= lista.height, 500, "CAMPO_CORTADO: quem clica não vê o que digita")
        verify(lista.contentY > y)
        compare(abertas.length, 0, "O_CLIQUE_NO_CAMPO_ABRIU a linha")
        q.selectAll(); keyClick("4")
        compare(q.text, "4", "PERDEU_O_DIGITADO")
        wait(450); compare(abertas.length, 0, "O_CLIQUE_NO_CAMPO_ABRIU a linha")
    }
    function test_digitando() {
        const q = parte(lista, 1, "quantidade")
        mouseClick(q)
        verify(q.activeFocus)
        compare(lista.currentIndex, 1, "a trave não veio ao campo")
        q.selectAll()
        keyClick("2")
        passar(lista, 5)
        verify(q.activeFocus, "O_MOUSE_LEVOU_O_CURSOR")
        compare(lista.currentIndex, 1)
        keyClick("7")
        compare(q.text, "27", "PERDEU_O_DIGITADO")
        keyClick(Qt.Key_Home); keyClick("1")
        compare(q.text, "127")
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Return); keyClick(Qt.Key_Space)
        verify(q.activeFocus, "a seta tirou o cursor do campo"); compare(abertas.length, 0, "o Enter do campo abriu a linha")
        // O clique noutra linha, ou a tela que muda a linha atual, leva a trave e o cursor: o campo não os segura.
        mouseClick(lista.itemAtIndex(6), 60, 20)
        compare(abertas, ["p6"]); compare(lista.currentIndex, 6, "O_CAMPO_SEGUROU_A_TRAVE")
        mouseClick(q); verify(q.activeFocus)
        lista.currentIndex = 5
        compare(comCursor(cena.Window.window), lista.itemAtIndex(5), "O_CAMPO_SEGUROU_A_TRAVE")
        // O clique no campo de outra linha leva a trave para ela e deixa o cursor no campo.
        const r = parte(lista, 4, "quantidade")
        mouseClick(r)
        verify(r.activeFocus && lista.currentIndex === 4, "o campo clicado perdeu o cursor")
        // E o campo de antes não o puxa de volta quando a trave passa por ele.
        antes.forceActiveFocus(); lista.forceActiveFocus()
        for (let i = 0; i < 3; ++i) keyClick(Qt.Key_Up)
        compare(comCursor(cena.Window.window), lista.itemAtIndex(1), "O_CAMPO_PUXOU_O_CURSOR")
    }

    // Quem digita fora das linhas que abrem: o mouse que esbarra numa linha não leva o cursor.
    readonly property var lugares: [{tag: "no cabeçalho", campo: "noCabecalho"}, {tag: "no rodapé", campo: "noRodape"}, {tag: "no total", linha: 3}]
    function campoEm(l, d) { return d.campo ? findChild(l, d.campo) : findChild(l.itemAtIndex(d.linha), "naLinha") }
    // Sozinha na cena: o clique também chegaria às linhas da lista que ficasse por baixo.
    function escreviveis() {
        lista.visible = contas.visible = false
        const l = createTemporaryObject(comCampos, cena)
        waitForRendering(l)
        return l
    }
    function digitar(letras) { for (const x of letras) keyClick(x === " " ? Qt.Key_Space : x) }
    function test_digitando_fora_da_linha_data() {
        return lugares.map(d => Object.assign({atual: -1}, d)).concat(lugares.map(d => Object.assign({}, d, {tag: d.tag + ", com linha atual", atual: 1})))
    }
    function test_digitando_fora_da_linha(d) {
        const l = escreviveis()
        l.irParaLinha(d.atual)
        const c = campoEm(l, d)
        mouseClick(c, 5, 10)
        verify(c.activeFocus, "O_CAMPO_NAO_PEGA_O_CURSOR")
        digitar("ab")
        for (const i of [2, 4]) { passar(l, i); verify(c.activeFocus, "O_MOUSE_LEVOU_O_CURSOR, para a linha " + i) }
        digitar("cd ")
        for (const t of [Qt.Key_Down, Qt.Key_PageDown]) keyClick(t)
        digitar("e")
        compare(c.text, "abcd e", "PERDEU_O_DIGITADO"); compare(abertas.length, 0, "O_DIGITADO_ABRIU")
        // Terminou: o cursor vai para a linha quando a pessoa o leva, e o mouse volta a mover a trave.
        mouseClick(findChild(l.itemAtIndex(1), "naLinha"), 5, 10)
        verify(findChild(l.itemAtIndex(1), "naLinha").activeFocus && l.currentIndex === 1, "O_CAMPO_ANTIGO_PUXOU_O_CURSOR")
        l.itemAtIndex(5).forceActiveFocus()
        compare(comCursor(cena.Window.window), l.itemAtIndex(5), "O_CAMPO_ANTIGO_PUXOU_O_CURSOR"); compare(l.currentIndex, 5)
        passar(l, 4)
        compare(l.currentIndex, 4, "O_MOUSE_NAO_MOVE depois de digitar")
        // Do campo direto para outra linha, e do campo para a própria linha atual, com a lista que se refaz em seguida.
        mouseClick(c, 5, 10); verify(c.activeFocus)
        l.itemAtIndex(5).forceActiveFocus()
        compare(comCursor(cena.Window.window), l.itemAtIndex(5), "O_CAMPO_ANTIGO_PUXOU_O_CURSOR"); compare(l.currentIndex, 5)
        mouseClick(c, 5, 10); verify(c.activeFocus)
        l.currentItem.forceActiveFocus(Qt.TabFocusReason); wait(30)
        l.dados.remove(l.currentIndex); l.forceLayout(); wait(30)
        compare(comCursor(cena.Window.window), l.currentItem, "O_CAMPO_ANTIGO_PUXOU_O_CURSOR com a lista refeita")
    }
    // E a lista que se refaz, ou a tela que muda a linha atual, também não: o cursor continua no campo, no mesmo lugar do texto.
    function test_lista_refeita_com_alguem_digitando_data() {
        const jeitos = [
            {tag: "a atual saiu", mudar: l => { l.dados.remove(l.currentIndex); l.forceLayout() }},
            {tag: "refazerNoLugar", mudar: l => l.refazerNoLugar(() => l.dados.insert(0, l.umDado(9)))},
            {tag: "a tela mudou a linha", mudar: l => { l.currentIndex = 4 }},
            {tag: "a tela andou", mudar: l => { l.andarNaLista(1) }},
            {tag: "a trave foi para a clicada", mudar: l => { l.irParaLinha(4, true) }},
            {tag: "outro model", solto: true, mudar: l => { const o = l.model; l.model = null; l.model = o }}
        ]
        let casos = []
        for (const j of jeitos)
            for (const d of lugares.concat([{tag: "na linha atual", linha: 1, daAtual: true}]))
                // Se a linha do campo é a atual, quem muda a atual leva o cursor.
                if (!d.daAtual || j.tag === "refazerNoLugar")
                    casos.push(Object.assign({}, d, {tag: j.tag + ", " + d.tag, mudar: j.mudar, foiJunto: d.linha !== undefined && j.solto === true}))
        return casos
    }
    function test_lista_refeita_com_alguem_digitando(d) {
        const l = escreviveis()
        l.irParaLinha(1)
        const c = campoEm(l, d)
        mouseClick(c, 5, 10)
        digitar("abc")
        c.cursorPosition = 1
        d.mudar(l)
        // O campo de uma linha refeita vai junto com ela: o cursor fica na linha atual, e não se perde.
        if (d.foiJunto) { compare(comCursor(cena.Window.window), l.currentItem, "O_CURSOR_SUMIU"); wait(30); compare(comCursor(cena.Window.window), l.currentItem, "O_CURSOR_SUMIU"); return }
        verify(c.activeFocus, "A_LISTA_LEVOU_O_CURSOR")
        if (d.daAtual) compare(l.saidas, 0, "DEU_POR_TERMINADO o que ainda se digitava")
        digitar("x ")
        wait(30)
        digitar("y")
        compare(c.text, "ax ybc", "PERDEU_O_DIGITADO"); compare(abertas.length, 0, "O_DIGITADO_ABRIU")
        // Quem já saiu do campo não é puxado de volta.
        antes.forceActiveFocus()
        d.mudar(l); wait(30)
        verify(antes.activeFocus, "A_LISTA_TOMOU_O_CURSOR")
    }

    // ---- a tela que troca a lista sem avisar ----
    // A trava do Enter vale também quando o `model` é trocado direto ou perde uma linha: a decisão é uma só (2c).
    function test_troca_direta_data() {
        return [
            {tag: "uma a menos", i: 3, trocar: () => { lista.model = pecas(10).filter(p => p.id !== "p3") }},
            {tag: "do mesmo tamanho", i: 3, trocar: () => { lista.model = pecas(10, 500) }},
            {tag: "a primeira saiu", i: 0, trocar: () => { lista.model = pecas(9, 1) }},
            {tag: "a primeira trocada", i: 0, trocar: () => { lista.model = pecas(10, 500) }},
            {tag: "outra igual no nome", i: 0, trocar: () => { lista.model = pecas(10).map(p => Object.assign(p, {id: "z" + p.id})) }}
        ]
    }
    function test_troca_direta(d) {
        noInstante(() => {
            lista.model = pecas(10)
            lista.forceActiveFocus()
            lista.currentIndex = d.i
            wait(30)
        }, () => {
            d.trocar()
            keyClick(Qt.Key_Return); keyClick(Qt.Key_Space)
            wait(20)
            keyClick(Qt.Key_Enter)
        })
        compare(abertas.length, 0, "ABRIU_A_QUE_SUBIU")
        wait(450)
        keyClick(Qt.Key_Return)
        compare(abertas, [lista.model[lista.currentIndex].id], "o Enter depois do instante não vale")
    }
    // Mudou outra linha, e a atual é a mesma: nada segura.
    function test_troca_que_nao_mexe_na_atual() {
        lista.model = pecas(10)
        lista.forceActiveFocus()
        compare(lista.currentIndex, 0); wait(30)
        lista.model = pecas(10).filter(p => p.id !== "p5")
        keyClick(Qt.Key_Return)
        compare(abertas, ["p0"], "SEGUROU_SEM_MUDAR")
    }
    // Uma lista sem número de registro (só nomes): vale o nome da linha.
    function test_troca_so_com_nomes() {
        const nomes = contas.model
        noInstante(() => {
            contas.model = nomes
            contas.aberta = 2
            contas.forceActiveFocus(); contas.irParaLinha(0); wait(30)
        }, () => {
            contas.model = ["Banco", "Pix", "Cofre"]
            keyClick(Qt.Key_Return)
        })
        compare(contas.aberta, 2, "ABRIU_A_QUE_SUBIU")
        contas.model = nomes
    }
    function test_linha_tirada_data() { return [{tag: "a do meio", i: 1, quer: "k2"}, {tag: "a última", i: 5, quer: "k4"}, {tag: "a primeira", i: 0, quer: "k1"}] }
    function test_linha_tirada(d) {
        let l = null
        noInstante(() => {
            if (l && l._menu)
                l._menu.close()
            l = escreviveis()
            l.dados.setProperty(3, "total", false)
            l.forceActiveFocus()
            l.irParaLinha(d.i)
            wait(30)
        }, () => {
            l.dados.remove(d.i)
            keyClick(Qt.Key_Return); keyClick(Qt.Key_Space)
            wait(20)
            keyClick(Qt.Key_Enter)
            keyClick(Qt.Key_Menu)
        })
        compare(abertas.length, 0, "ABRIU_A_QUE_SUBIU")
        verify(!l._menu || !l._menu.visible, "O_MENU_DA_QUE_SUBIU")
        wait(450)
        keyClick(Qt.Key_Return)
        compare(abertas, [d.quer], "o Enter depois do instante não vale")
        // Tirada a única, não sobra linha: o Enter não abre a que já não existe.
        abertas = []
        while (l.dados.count > 1) l.dados.remove(0)
        l.forceLayout(); l.andarNaLista(1); wait(450)
        l.dados.remove(0)
        keyClick(Qt.Key_Return)
        compare(abertas.length, 0, "ABRIU_A_TIRADA")
    }
    // Sair uma de cima não troca a linha atual: nada segura.
    function test_tirada_a_de_cima() {
        const l = escreviveis()
        l.forceActiveFocus()
        l.irParaLinha(2); wait(30)
        const quem = l.dados.get(2).chave
        l.dados.remove(0)
        keyClick(Qt.Key_Return)
        compare(abertas, [quem], "SEGUROU_SEM_MUDAR"); compare(l.currentIndex, 1)
    }

    // ---- a linha aberta ----
    function test_aberta() {
        const palavras = () => todos(contas, i => i.objectName === "palavraAberta" && aVista(i))
        const quem = () => { const p = palavras(); compare(p.length, 1, "SEM_A_PALAVRA"); let l = p[0]; while (l.ordemDaLinha === undefined) l = l.parent; return l.ordemDaLinha }
        compare(quem(), 0)
        passar(contas, 2)
        compare(contas.currentIndex, 2, "O_MOUSE_NAO_MOVE")
        compare(contas.aberta, 0, "O_MOUSE_TROCOU_A_ABERTA"); compare(quem(), 0)
        contas.forceActiveFocus()
        keyClick(Qt.Key_Down)
        compare(contas.aberta, 0, "as setas trocaram a aberta")
        const a = contas.itemAtIndex(0), t = contas.itemAtIndex(3)
        compare(a.corDoFundo, Tema.destaqueInicio); compare(t.corDoFundo, Tema.selecao)
        compare(findChild(a, "nome").color, Tema.acao); compare(findChild(a, "nome").font.weight, Font.DemiBold, "o nome da aberta"); compare(findChild(t, "nome").font.weight, Font.Normal)
        compare(findChild(a, "alvoDaLinha").Accessible.name, "Caixa geral, aberta")
        compare(findChild(t, "alvoDaLinha").Accessible.name, "Cofre")
        const p = palavras()[0], n = findChild(a, "apoio")
        verify(p.mapToItem(a, 0, 0).x >= n.mapToItem(a, n.width, 0).x + 8 && p.mapToItem(a, p.width, 0).x <= a.width - 20, "a palavra por cima do texto")
        keyClick(Qt.Key_Return); compare(contas.aberta, 3); compare(quem(), 3)
        mouseClick(contas.itemAtIndex(1), 40, 30); compare(contas.aberta, 1); compare(quem(), 1)
    }

    // ---- o menu ----
    function test_menu() {
        mouseClick(lista.itemAtIndex(2), 60, 20, Qt.RightButton)
        compare(abertas.length, 0, "O_DIREITO_ABRIU")
        tryVerify(() => lista._menu && lista._menu.opened, 1000, "SEM_MENU")
        const m = lista._menu
        compare(m.count, 2)
        compare(m.itemAt(0).Accessible.name, "Pagar"); compare(m.itemAt(1).Accessible.name, "Apagar", "o que apaga não é o último")
        verify(m.width < 300 && m.itemAt(1).implicitWidth <= m.availableWidth + 0.5, "o menu corta o texto")
        compare(m.height, 92, "o menu corta uma ação")
        verify(!m.contentItem.interactive, "o menu rola")
        tryCompare(m.contentItem, "contentHeight", 80)  // no Qt 6.8, só no quadro seguinte
        // O ponteiro chega à ação andando, como na mão de quem usa: o Qt 6.8, depois de um toque, perde o clique que nasce parado.
        mouseMove(m.itemAt(0), 5, 5); mouseMove(m.itemAt(0), 9, 9); wait(50)
        mouseClick(m.itemAt(0)); compare(pagas, ["p2"])
        tryVerify(() => !m.visible, 1000)
    }
    // A lista que some (a tela trocou de parte) leva o menu dela junto: ele não fica no ar, agindo numa linha que não se vê.
    function test_menu_some_com_a_lista() {
        mouseClick(lista.itemAtIndex(2), 60, 20, Qt.RightButton)
        tryVerify(() => lista._menu && lista._menu.opened, 1000, "SEM_MENU")
        lista.visible = false
        tryVerify(() => !lista._menu.visible, 1000, "O_MENU_FICOU sem a lista")
        compare(pagas.length, 0); compare(apagadas.length, 0)
    }

    // ---- leitor de tela, cabeçalho e blocos ----
    function test_leitor_de_tela() {
        compare(lista.Accessible.role, Accessible.List)
        const l = todos(lista.contentItem, i => i.objectName === "alvoDaLinha")
        verify(l.length > 5)
        for (const i of l) {
            const n = i.parent.ordemDaLinha
            compare(i.Accessible.role, Accessible.ListItem)
            compare(i.Accessible.name, "Peça " + n + ", R$ " + lista.model[n].preco, "SEM_NOME")
        }
        ignoreWarning("LinhaBase sem nome ou sem ordem")
        createTemporaryQmlObject("import rustinho; LinhaBase { ordemDaLinha: 0 }", cena)
        // A ordem dos itens na lista do Qt é a de criação, e não a das linhas.
        l.find(i => i.parent.ordemDaLinha === 1).Accessible.pressAction()
        compare(abertas, ["p1"])
    }
    function test_cabecalho() {
        compare(titulos.height, 44)
        const c = todos(titulos, i => i.Accessible.role === Accessible.ColumnHeader)
        compare(c.map(i => i.text), ["Peça", "Quantidade", "Preço R$", ""])
        const y = c[0].mapToItem(cena, 0, 0).y
        lista.contentY = 5000; wait(30)
        compare(c[0].mapToItem(cena, 0, 0).y, y)
        lista.contentY = 0; wait(30)
        // As colunas caem em cima das da linha.
        fuzzyCompare(c[0].mapToItem(cena, 0, 0).x, parte(lista, 0, "nome").mapToItem(cena, 0, 0).x, 0.5)
        fuzzyCompare(c[2].mapToItem(cena, c[2].width, 0).x, parte(lista, 0, "preco").mapToItem(cena, 80, 0).x, 0.5, "COLUNA_TORTA")
        Tema.largura = 400; verify(!titulos.visible, "na estreita, os títulos saem"); Tema.largura = 1280
    }
    // Os dois cantos de cima deixam ver o fundo, e os de baixo não: nos quatro modos, com a placa de vídeo ou sem ela.
    function test_cantos_do_cabecalho_data() { return modos.map(m => ({tag: m})) }
    function test_cantos_do_cabecalho(d) {
        Tema.tema = d.tag; waitForRendering(cena)
        const foto = grabImage(cena), x = titulos.x, y = titulos.y, dir = x + titulos.width - 1, pe = y + titulos.height - 1
        if (cena.Screen.devicePixelRatio !== 1) return  // a foto do QtTest não acerta o lugar com a escala
        const em = (a, b) => String(foto.pixel(a, b)), cima = String(Tema.cabecalhoInicio), fim = String(Tema.cabecalhoFim)
        for (const [a, b] of [[x, y], [x + 3, y + 1], [dir, y], [dir - 3, y + 1]])
            compare(em(a, b), String(Tema.fundo), "CANTO_SUJO em " + (a - x) + ", " + (b - y))
        compare(em(x, pe), cima, "o canto de baixo não é reto"); compare(em(x, pe - 25), cima)
        // Uma cor só de cima a baixo: não se vê onde uma parte encontra a outra.
        for (const a of [x + 60, x + 250, dir - 60]) for (const b of [y + 3, y + 21, y + 23, pe]) compare(em(a, b), em(a, y + 1), "EMENDA em " + (a - x) + ", " + (b - y))
        const c = foto.pixel(dir, pe), f = Tema.cabecalhoFim
        verify(Math.abs(c.r - f.r) < 0.02 && Math.abs(c.g - f.g) < 0.02 && Math.abs(c.b - f.b) < 0.02, "o fim do degradê")
    }
    function test_blocos() {
        const l = createTemporaryObject(blocos, cena)
        waitForRendering(l)
        const f = todos(l, i => i.objectName === "fioDoBloco"), v = f.filter(aVista)
        compare(f.length, 2); compare(v.length, 1, "FIO no primeiro bloco"); compare(v[0].height, 1)
        compare(todos(l, i => i.objectName === "tituloDoBloco").map(i => i.text).sort(), ["Hoje", "Ontem"])
        compare(v[0].parent.Accessible.role, Accessible.Heading)
        const s = createTemporaryQmlObject("import rustinho; SeparadorDeBloco { width: 200 }", cena)
        compare(s.height, 17); verify(aVista(findChild(s, "fioDoBloco")))
    }
    function test_sem_fio() {
        // Nenhuma linha de lista tem fio nem contorno: na folga da esquerda, só as três cores do fundo.
        lista.currentIndex = 1; wait(50)
        const foto = grabImage(lista), e = foto.width / lista.width, vale = [Tema.cartao, Tema.zebra, Tema.selecao].map(String)
        if (cena.Screen.devicePixelRatio !== 1) return  // a foto do QtTest não acerta o lugar com a escala
        for (let y = 4; y < 276; ++y)
            verify(vale.includes(String(foto.pixel(12 * e, y * e))), "FIO na linha: " + foto.pixel(12 * e, y * e) + " em " + y)
    }
    function test_so_para_ler() {
        const l = createTemporaryObject(paraLer, cena)
        waitForRendering(l)
        l.forceActiveFocus()
        verify(aVista(findChild(l, "anelDaLista")), "SEM_ANEL")
        keyClick(Qt.Key_Down)
        compare(l.contentY, 56, "as setas não rolam"); compare(l.currentIndex, -1)
        keyClick(Qt.Key_End); compare(l.contentY, l.contentHeight - 300); keyClick(Qt.Key_Home); compare(l.contentY, 0)
        mouseClick(l, 50, 20); mouseMove(l, 54, 24); mouseMove(l, 58, 30)
        verify(l.currentIndex === -1 && abertas.length === 0 && !aVista(findChild(l, "traveDaLista")))
    }

    // ---- 1.800 linhas ----
    function test_1800_linhas() {
        lista.model = []
        criadas = 0
        lista.model = pecas(1800)
        waitForRendering(lista)
        const cabem = Math.ceil(lista.height / 56) + 1, folga = Math.ceil(320 / 56) * 2  // as de reserva do Qt, dos dois lados
        verify(criadas <= cabem + folga, "CRIA_DEMAIS: " + criadas)
        const nasceram = criadas, itens = todos(lista.itemAtIndex(0), () => true).length
        for (let y = 80; y < 500; y += 7) mouseMove(cena, 100, y)
        compare(criadas, nasceram, "O_MOUSE_REFAZ_LINHAS")
        lista.forceActiveFocus()
        for (let i = 0; i < 40; ++i) keyClick(Qt.Key_Down)
        const vivas = todos(lista.contentItem, i => i.ordemDaLinha !== undefined).length
        verify(vivas <= cabem + folga + 2, "GUARDA_DEMAIS: " + vivas)
        const passos = []
        for (let y = 0; y <= lista.contentHeight - lista.height; y += 400) { const t = Date.now(); lista.contentY = y; lista.forceLayout(); passos.push(Date.now() - t) }
        passos.sort((a, b) => a - b)
        verify(todos(lista.contentItem, i => i.ordemDaLinha !== undefined).length <= cabem + folga + 2, "GUARDA_DEMAIS")
        console.info("MEDIDA 1800 linhas: nascem " + nasceram + ", vivas " + vivas + ", itens por linha " + itens + ", " + passos.length + " passos de 400 px: meio " + passos[passos.length >> 1] + " ms, 95% até " + passos[Math.floor(passos.length * 0.95)] + " ms")
        // A linha em si, sem o conteúdo da tela: ela, o alvo, o fundo, as colunas, os botões e o lugar da palavra.
        const vazia = createTemporaryQmlObject('import rustinho; LinhaBase { ordemDaLinha: 0; nomeDaLinha: "x" }', cena)
        compare(todos(vazia, () => true).length, 6, "ITENS_POR_LINHA")
    }

    // ---- cores ----
    function test_cores_data() { return modos.map(m => ({tag: m})) }
    function test_cores(d) {
        Tema.tema = d.tag
        const razao = (a, b) => Tema.paletas.contraste(a, b)
        const l = createTemporaryQmlObject('import rustinho; LinhaBase { ordemDaLinha: 0; nomeDaLinha: "x" }', cena)
        for (const f of ["selecao", "destaqueInicio", "zebra", "cartao", "cabecalhoInicio"])
            for (const aberta of [false, true]) {
                l.fundoDaLinha = Tema[f]; l.linhaAberta = aberta
                for (const c of ["corDoNome", "corDoTexto", "corDoApoio"])
                    verify(razao(l[c], l.corDoFundo) >= 4.5, "NAO_SE_LE: " + c + " em " + f + ": " + razao(l[c], l.corDoFundo).toFixed(2))
            }
        for (const f of [Tema.cartao, Tema.selecao])
            verify(razao(Tema.tintaNo(f, Tema.erro), f) >= 4.5 && razao(Tema.tintaNo(f), f) >= 4.5, "NAO_SE_LE: a ação do menu")
        verify(razao(Tema.acao, Tema.selecao) >= 3, "TRAVE_APAGADA")
        verify(razao(Tema.foco, Tema.selecao) >= 3, "ANEL_APAGADO")
        lista.currentIndex = 1
        const cores = [0, 1, 3].map(i => String(lista.itemAtIndex(i).corDoFundo))
        compare(new Set(cores).size, 3, "a linha clara, a alternada e a atual não se distinguem")
        for (const t of todos(titulos, i => i.Accessible.role === Accessible.ColumnHeader))
            for (const f of [Tema.cabecalhoInicio, Tema.cabecalhoFim]) verify(razao(t.color, f) >= 4.5, "título da coluna")
    }

    // ---- quem rola até o cursor (SeguirFoco) ----
    function test_clique_no_botao_cortado() {
        const r = createTemporaryObject(rolagem, cena)
        waitForRendering(r)
        const c = r.botao.mapToItem(cena, 20, 27)
        // A mão treme 1 px entre apertar e soltar; o botão é que fugiria do ponteiro, se a rolagem andasse.
        mousePress(cena, c.x, c.y); mouseMove(cena, c.x + 1, c.y); mouseRelease(cena, c.x + 1, c.y)
        compare(r.cliques, 1, "CLIQUE_PERDIDO")
        antes.forceActiveFocus()
        r.contentY = 0
        r.botao.forceActiveFocus(Qt.TabFocusReason)
        verify(r.botao.y + r.botao.height <= r.contentY + r.height, "o Tab não mostra o botão")
    }
    function test_lista_que_cresceu_por_cima() {
        const v = createTemporaryObject(porCima, cena)
        for (let i = 0; i < 30; ++i) v.dados.append({alto: 50})
        waitForRendering(v)
        v.contentY = 900; wait(30)
        v.dados.insert(0, {alto: 90}); v.dados.insert(0, {alto: 90}); wait(30)
        v.contentY = 60; wait(30)
        verify(v.originY < 0, "o começo da lista não mudou: a prova não vale")
        for (let i = 0; i < 6; ++i) { v.contentY = v.originY + 20; wait(20) }
        const p = v.itemAtIndex(0)
        verify(p, "sem a primeira linha: começo " + v.originY + ", rolada " + v.contentY + ", altura " + v.contentHeight)
        p.forceActiveFocus(Qt.TabFocusReason)
        verify(p.y >= v.contentY && p.y + p.height <= v.contentY + v.height, "FORA_DA_VISTA: a primeira linha")
    }
    // O campo já pega o cursor ao apertar: ele vem inteiro à vista, para se ver o que se digita.
    function test_clique_no_campo_cortado() {
        const r = createTemporaryObject(rolagemComCampo, cena)
        waitForRendering(r)
        const e = r.campo.entrada, topo = e.mapToItem(r, 0, 0).y
        verify(topo < r.height - 8 && topo + e.height > r.height, "o campo não está cortado: a prova não vale (" + topo + ")")
        const c = e.mapToItem(cena, e.width / 2, (r.height - topo) / 2)
        mousePress(cena, c.x, c.y); mouseRelease(cena, c.x, c.y)
        verify(e.activeFocus, "o clique não pôs o cursor no campo")
        tryVerify(() => e.mapToItem(r, 0, e.height).y <= r.height, 500, "CAMPO_CORTADO: quem clica não vê o que digita")
        keyClick("a")
        compare(e.text, "a")
    }

    // ---- a tela que põe o cursor fora da lista ----
    function test_cursor_que_a_tela_pos_fora_data() {
        const l = []
        for (const como of ["janelinha pelo teclado", "janelinha pelo clique", "menu"])
            for (const depois of [false, true])
                l.push({tag: como + (depois ? ", um instante depois" : ", logo"), como: como, depois: depois})
        l.push({tag: "janelinha pelo teclado, para um botão", como: "janelinha pelo teclado", depois: false, para: "botão"})
        l.push({tag: "menu, para um botão, um instante depois", como: "menu", depois: true, para: "botão"})
        l.push({tag: "janelinha pelo teclado, para uma caixa de texto", como: "janelinha pelo teclado", depois: false, para: "caixa"})
        // Fora do programa, ninguém conta à lista onde está o cursor: ela não o toma da busca.
        l.push({tag: "menu, sem quem conte", como: "menu", depois: false, semQuemConte: true})
        l.push({tag: "janelinha pelo teclado, sem quem conte, um instante depois", como: "janelinha pelo teclado", depois: true, semQuemConte: true})
        return l
    }
    function test_cursor_que_a_tela_pos_fora(d) {
        if (!d.semQuemConte)
            return cursorQueATelaPosFora(d)
        ServicosDaTela.desregistrar(cena.Window.window)
        try {
            verify(!ServicosDaTela.disponivel, "a janela da prova ainda conta onde está o cursor: a prova não vale")
            cursorQueATelaPosFora(d)
        } finally {
            ServicosDaTela.registrar(cena.Window.window)
        }
    }
    function cursorQueATelaPosFora(d) {
        const t = createTemporaryObject(foraDaSecao, cena)
        t.depois = d.depois
        t.paraQuem = d.para || "busca"
        waitForRendering(t)
        const l = t.lista
        l.forceActiveFocus(); l.irParaLinha(2); wait(60)
        const b = parte(l, 2, "editar")
        if (d.como === "janelinha pelo teclado") {
            b.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return)
        } else if (d.como === "janelinha pelo clique") {
            mouseMove(b, 5, 5); mouseMove(b, 8, 8)
            mouseClick(b)
        } else {
            keyClick(Qt.Key_Menu)
            tryVerify(() => l._menu && l._menu.opened, 1000, "SEM_MENU")
            keyClick(Qt.Key_Down); keyClick(Qt.Key_Return)
            tryVerify(() => !l._menu.visible, 1000)
        }
        if (d.como !== "menu") {
            tryVerify(() => t.janelinha.opened, 2000, "SEM_JANELINHA")
            keyClick(Qt.Key_Escape)
            tryVerify(() => !t.janelinha.visible, 2000)
        }
        const alvo = t.paraQuem === "botão" ? t.botao : t.paraQuem === "caixa" ? t.caixa : t.busca
        tryVerify(() => alvo.activeFocus, 1000, "A_LISTA_TOMOU_O_CURSOR: " + t.paraQuem + " não ficou com ele")
        // Passado o instante de 0,4 s do menu, para o Enter valer em quem estiver com o cursor.
        wait(500)
        verify(alvo.activeFocus, "A_LISTA_TOMOU_O_CURSOR depois de um instante: " + t.paraQuem)
        if (t.paraQuem === "botão") {
            keyClick(Qt.Key_Return)
            wait(60)
            compare(t.cliquesFora, 1, "A_LISTA_TOMOU_O_CURSOR do botão: o Enter não chegou a ele")
        } else {
            for (const c of "789") keyClick(c)
            keyClick(Qt.Key_Return)
            wait(60)
            compare(alvo.text.trim(), "789", "A_LISTA_TOMOU_O_CURSOR: " + t.paraQuem)
        }
        compare(t.abertas.length, 0, "O_ENTER_ABRIU a linha")
        compare(t.janelas, d.como === "menu" ? 0 : 1, "O_ENTER_REABRIU a janelinha")
    }
  }
}
""".replace("COMUNS", COMUNS)

# Uma tela de prova dentro do programa de verdade: a trava da lista que muda e a do cursor são as do Main.
TELA = """
import QtQuick
import QtQuick.Layouts
import rustinho

Item {
    id: tela
    property var itens: []
    property var abertas: []
    property var pedidas: []
    property bool sai: true          // a ação tira a linha da lista (ou só grava)
    property alias prova: lista
    property alias pergunta: pergunta
    property alias fora: fora
    function agir(id) {
        pedidas.push(id)
        if (sai)
            lista.refazerNoLugar(() => { itens = itens.filter(i => i.id !== id) })
        Api.gravou()
    }
    Painel { id: pergunta; titulo: "Prova" }
    Campo { id: fora; width: 200; rotulo: "Procurar" }
    ListaBase {
        id: lista
        anchors.fill: parent
        anchors.topMargin: 60
        model: tela.itens
        delegate: LinhaBase {
            id: linha
            required property int index
            required property var modelData
            ordemDaLinha: index
            nomeDaLinha: modelData.id
            acoesDoMenu: [{nome: "Já pedi", perigo: true, fazer: () => tela.agir(modelData.id)}, {nome: "Ver", fazer: () => {}}]
            onAbriuLinha: { tela.abertas.push(modelData.id); if (modelData.age) tela.agir(modelData.id) }
            Text { text: linha.modelData.id; color: linha.corDoNome; Layout.fillWidth: true }
            botoesDaLinha: Botao { objectName: "pedir"; pequeno: true; text: "Já pedi"; visible: linha.modelData.botao === true; onClicked: tela.agir(linha.modelData.id) }
        }
    }
}
"""

COM_O_MAIN = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "ListasNoPrograma024"
    when: windowShown
    width: 100; height: 100
    property var w: null
    property var t: null
COMUNS
    function initTestCase() {
        Api.respostas = {menu: {ok: true, dados: {todos: []}}, avisos_do_dia: {ok: true, dados: []}}
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        w.width = 1280; w.height = 760
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
        w.requestActivate()
        w.trocarPara("TelaProvaDaLista", {})
        wait(600)
        t = todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0].currentItem
        verify(t && t.prova, "a tela de prova não abriu")
    }
    function cleanupTestCase() { w.visible = false; w.destroy(); wait(30) }
    function init() {
        t.sai = true
        t.fora.forceActiveFocus()
        t.itens = Array.from({length: 40}, (_, i) => ({id: "e" + i, botao: i % 2 === 0, age: i === 5}))
        t.prova.currentIndex = -1
        t.prova.positionViewAtBeginning()
        t.abertas = []; t.pedidas = []
        // A conferência do caso anterior dá até 24 voltas de 25 ms. Com o computador ocupado, cada volta demora mais; 28 voltas
        // de um relógio igual, na mesma janela, passam dela e dos 0,4 s que vêm depois.
        voltas.quantas = 0
        voltas.start()
        tryVerify(() => voltas.quantas >= 28, 60000, "o relógio da janela parou")
        voltas.stop()
        verify(!w.descartandoCliqueNaLista && !w.conferindoLinhaDoToque, "a conferência do caso anterior não acabou")
    }
    Timer { id: voltas; interval: 25; repeat: true; property int quantas: 0; onTriggered: ++quantas }
    function botao(i) { return findChild(t.prova.itemAtIndex(i), "pedir") }

    // O instante de 0,4 s só se prova dentro dele: com a máquina cheia, os gestos podem demorar mais, e aí se faz de novo.
    function noInstante(preparar, gestos) {
        for (let vez = 0; vez < 10; ++vez) {
            if (vez) init()
            preparar()
            const t = Date.now()
            gestos()
            if (Date.now() - t < 400)
                return
        }
        fail("A MÁQUINA NÃO DEIXOU PROVAR: dez vezes, os gestos passaram de 0,4 s")
    }
    // O botão tirou a linha, e a que subiu não tem botão ali: o 2º clique do mesmo gesto cairia na linha e a abriria.
    function test_a_que_subiu_nao_abre() {
        const b = botao(2), p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
        noInstante(() => {}, () => {
            mouseClick(w.contentItem, p.x, p.y)
            compare(t.pedidas, ["e2"])
            wait(60)
            mouseClick(w.contentItem, p.x, p.y)
        })
        compare(t.abertas.length, 0, "ABRIU_A_QUE_SUBIU")
        // Passado o instante, o mesmo ponto vale.
        tryVerify(() => !w.descartandoCliqueNaLista && !w.conferindoLinhaDoToque, 2000)
        wait(30)
        mouseClick(w.contentItem, p.x, p.y)
        compare(t.abertas, ["e3"], "o clique depois do instante não vale")
    }
    // O mesmo, sem esperar nada: o 2º clique chega antes de o programa conferir a lista (a máquina lenta).
    function test_antes_da_conferencia() {
        const b = botao(4), p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
        mouseClick(w.contentItem, p.x, p.y)
        mouseClick(w.contentItem, p.x, p.y)
        compare(t.abertas.length, 0, "ABRIU_A_QUE_SUBIU"); compare(t.pedidas, ["e4"])
    }
    // O botão direito no mesmo instante: o menu seria o da linha que subiu, com o "Pagar" e o "Apagar" dela.
    function test_o_direito_na_que_subiu_data() { return [{tag: "logo", espera: 0}, {tag: "depois da conferência", espera: 60}] }
    function test_o_direito_na_que_subiu(d) {
        const b = botao(2), p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2), menu = () => t.prova._menu && t.prova._menu.visible
        let viu = false
        noInstante(() => {
            if (menu()) {
                t.prova._menu.close()
                tryVerify(() => !menu(), 2000)
            }
            viu = false
        }, () => {
            mouseClick(w.contentItem, p.x, p.y)
            compare(t.pedidas, ["e2"])
            if (d.espera) wait(d.espera)
            mouseClick(w.contentItem, p.x, p.y, Qt.RightButton)
            viu = !!menu()
            // Longe dali também, como no clique: a lista inteira andou.
            mouseClick(w.contentItem, 60, p.y + 56, Qt.RightButton)
            viu = viu || !!menu()
        })
        verify(!viu, "O_MENU_DA_QUE_SUBIU")
        wait(30); verify(!menu(), "O_MENU_DA_QUE_SUBIU")
        // Passado o instante, o menu abre, e é o da linha que está ali.
        tryVerify(() => !w.descartandoCliqueNaLista && !w.conferindoLinhaDoToque, 2000)
        wait(30)
        mouseClick(w.contentItem, p.x, p.y, Qt.RightButton)
        tryVerify(() => t.prova._menu && t.prova._menu.opened, 1000, "SEM_MENU depois do instante")
        const m = t.prova._menu
        mouseMove(m.itemAt(1), 5, 5); mouseMove(m.itemAt(1), 9, 9); assentar(w.contentItem, 50)
        mouseClick(m.itemAt(1))
        compare(t.pedidas, ["e2", "e3"], "a ação do menu não é a da linha clicada")
        tryVerify(() => !m.visible, 1000)
    }
    // O segundo clique de um duplo, dado numa ação do menu: ele já fechou, e embaixo há outra linha, ou o botão dela.
    function test_clique_duplo_no_menu_data() { return [{tag: "a que não muda a lista", item: 0, quer: []}, {tag: "a que tira a linha", item: 1, quer: ["e3"]}] }
    function test_clique_duplo_no_menu(d) {
        const b = botao(4), c = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
        let m = null
        noInstante(() => {
            mouseClick(w.contentItem, c.x - 60, c.y - 56, Qt.RightButton)
            tryVerify(() => t.prova._menu && t.prova._menu.opened, 1000, "SEM_MENU")
            m = t.prova._menu
            mouseMove(m.itemAt(d.item), 5, 5); mouseMove(m.itemAt(d.item), 9, 9); assentar(w.contentItem, 50)
        }, () => {
            const q = m.itemAt(d.item).mapFromItem(w.contentItem, c.x, c.y), y = m.itemAt(d.item).mapToItem(w.contentItem, 0, 20).y
            verify(q.x > 0 && q.x < m.itemAt(d.item).width, "a ação não está por cima do botão: a prova não vale")
            mouseClick(w.contentItem, c.x, y)
            compare(t.pedidas, d.quer)
            mouseClick(w.contentItem, c.x, y)
            wait(30)
            mouseClick(w.contentItem, c.x, y)
        })
        compare(t.abertas.length, 0, "O_SEGUNDO_CLIQUE_ABRIU"); compare(t.pedidas, d.quer, "O_SEGUNDO_CLIQUE_AGIU")
        tryVerify(() => !m.visible, 1000)
        // No teclado, o Enter repetido também não abre a linha a que o cursor voltou.
        passar(700); t.abertas = []
        noInstante(() => {
            t.prova.forceActiveFocus()
            keyClick(Qt.Key_Menu)
            tryVerify(() => t.prova._menu.opened, 1000, "SEM_MENU no teclado")
            keyClick(Qt.Key_Down)
        }, () => { keyClick(Qt.Key_Return); for (let i = 0; i < 4; ++i) { wait(10); keyClick(Qt.Key_Return) } })
        compare(t.abertas.length, 0, "O_SEGUNDO_ENTER_ABRIU")
        // Passado o instante, o clique vale.
        passar(700)
        mouseClick(t.prova.itemAtIndex(7), 60, 28)
        compare(t.abertas.length, 1, "o clique depois do menu não vale")
    }
    // Só o clique é segurado: a roda e o arrasto valem logo depois da ação do menu.
    function test_rolar_logo_depois_do_menu_data() { return [{tag: "a roda"}, {tag: "o arrasto"}] }
    function test_rolar_logo_depois_do_menu(d) {
        let m = null, y = 0
        noInstante(() => {
            mouseClick(t.prova.itemAtIndex(3), 60, 28, Qt.RightButton)
            tryVerify(() => t.prova._menu && t.prova._menu.opened, 1000, "SEM_MENU")
            m = t.prova._menu
            mouseMove(m.itemAt(0), 5, 5); mouseMove(m.itemAt(0), 9, 9); assentar(w.contentItem, 50)
            y = t.prova.contentY
        }, () => {
            mouseClick(m.itemAt(0))
            if (d.tag === "a roda") {
                mouseWheel(w.contentItem, 300, 500, 0, -240)
            } else {
                mousePress(w.contentItem, 300, 500)
                for (let i = 1; i <= 6; ++i) mouseMove(w.contentItem, 300, 500 - 20 * i, 5)
                mouseRelease(w.contentItem, 300, 380)
            }
        })
        tryVerify(() => t.prova.contentY > y, 1000, "SEGUROU_A_ROLAGEM")
        tryVerify(() => !t.prova.moving, 3000)
        compare(t.abertas.length, 0); compare(t.pedidas.length, 0)
    }
    // Com o menu aberto, o mouse que passa pelas linhas não mexe na trave, e o clique fora só o fecha.
    function test_fora_do_menu() {
        const l = t.prova.itemAtIndex(3), p = l.mapToItem(w.contentItem, 60, 28)
        mouseClick(w.contentItem, p.x, p.y, Qt.RightButton)
        tryVerify(() => t.prova._menu && t.prova._menu.opened, 1000, "SEM_MENU")
        compare(todos(w.Overlay.overlay, i => i !== w.Overlay.overlay && i.width >= w.width && aVista(i) && i.color !== undefined && i.color.a > 0).length, 0, "ESCURECEU a tela")
        for (const x of [600, 604, 608]) mouseMove(w.contentItem, x, p.y + 168)
        compare(t.prova.currentIndex, 3, "O_MOUSE_TROCOU com o menu aberto")
        mouseClick(w.contentItem, 608, p.y + 168)
        tryVerify(() => !t.prova._menu.visible, 1000, "o clique fora não fecha o menu")
        compare(t.abertas.length, 0, "O_CLIQUE_FORA_ABRIU"); compare(t.pedidas.length, 0)
        mouseClick(w.contentItem, 608, p.y + 168)
        compare(t.abertas, ["e6"], "o clique depois do menu não vale")
    }
    // Abrir a própria linha também muda a lista (uma escolha que a tira dali).
    function test_abrir_muda_a_lista() {
        const l = t.prova.itemAtIndex(5), p = l.mapToItem(w.contentItem, 60, 28)
        noInstante(() => {}, () => {
            mouseClick(w.contentItem, p.x, p.y)
            compare(t.abertas[0], "e5")
            wait(60)
            mouseClick(w.contentItem, p.x, p.y)
        })
        compare(t.abertas, ["e5"], "ABRIU_A_QUE_SUBIU")
    }
    // Gravar sem mudar a lista não segura nada.
    function test_lista_igual_nao_segura() {
        t.sai = false
        const b = botao(2), p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
        mouseClick(w.contentItem, p.x, p.y)
        wait(60)
        mouseClick(t.prova.itemAtIndex(2), 60, 28)
        compare(t.abertas, ["e2"], "SEGUROU_SEM_MUDAR")
    }
    // Com o clique segurado, a roda e o arrasto continuam.
    function test_segura_so_o_clique() {
        // Com a máquina cheia, o instante pode passar inteiro entre duas olhadas: vale a vez em que ele foi visto.
        for (let vez = 0; vez < 5 && !w.descartandoCliqueNaLista; ++vez) {
            if (vez) init()
            const b = botao(2), p = b.mapToItem(w.contentItem, b.width / 2, b.height / 2)
            mouseClick(w.contentItem, p.x, p.y)
            for (let i = 0; i < 40 && !w.descartandoCliqueNaLista; ++i) wait(5)
        }
        verify(w.descartandoCliqueNaLista, "a trava não armou: a prova não vale")
        const y = t.prova.contentY
        mousePress(w.contentItem, 300, 500)
        for (let i = 1; i <= 6; ++i) mouseMove(w.contentItem, 300, 500 - 20 * i, 5)
        mouseRelease(w.contentItem, 300, 380)
        verify(t.prova.contentY > y, "SEGUROU_O_ARRASTO")
        compare(t.abertas.length, 0)
    }
    // O menu pelo teclado: Enter logo ao abrir não apaga nada, o Esc fecha só ele, e o cursor volta à linha.
    function test_menu_no_teclado() {
        for (const [tecla, com] of [[Qt.Key_Menu, 0], [Qt.Key_F10, Qt.ShiftModifier]]) {
            t.prova.forceActiveFocus()
            keyClick(tecla, com)
            tryVerify(() => t.prova._menu && t.prova._menu.opened, 1000, "SEM_MENU no teclado")
            const m = t.prova._menu
            keyClick(Qt.Key_Return); compare(t.pedidas.length, 0, "O_ENTER_APAGOU no menu")
            keyClick(Qt.Key_Escape); tryVerify(() => !m.visible, 1000)
            tryVerify(() => comCursor(w) === t.prova.currentItem, 500, "o cursor não voltou à linha")
            verify(t.StackView.view && t.visible, "o Esc saiu da tela")
        }
        keyClick(Qt.Key_Menu)
        tryVerify(() => t.prova._menu.opened, 1000)
        keyClick(Qt.Key_Down); keyClick(Qt.Key_Down); keyClick(Qt.Key_Return)
        compare(t.pedidas, ["e0"], "a ação do menu não saiu")
        tryVerify(() => comCursor(w) === t.prova.currentItem, 500, "O_CURSOR_SUMIU com a linha apagada pelo menu")
        compare(t.prova.currentItem.nomeDaLinha, "e1")
    }
    // A janelinha aberta pelo botão da linha devolve o cursor a ele, e não à linha.
    function test_janelinha_devolve_o_cursor() {
        t.prova.currentIndex = 2
        const b = botao(2)
        b.forceActiveFocus(Qt.TabFocusReason)
        t.pergunta.open(); tryVerify(() => t.pergunta.opened, 2000)
        verify(!b.activeFocus); wait(50)
        t.pergunta.close(); tryVerify(() => !t.pergunta.visible, 2000)
        tryVerify(() => b.activeFocus, 1000, "O_CURSOR_NAO_VOLTOU")
    }
    // A janelinha que apaga a linha: o botão que a abriu foi junto, e o cursor fica na linha que tomou o lugar.
    function test_janelinha_apaga_a_linha() {
        t.prova.currentIndex = 2
        botao(2).forceActiveFocus(Qt.TabFocusReason)
        t.pergunta.open(); tryVerify(() => t.pergunta.opened, 2000)
        t.agir("e2")
        wait(50); verify(t.pergunta.opened && !t.prova.activeFocus, "a lista tomou o cursor da janelinha")
        t.pergunta.close(); tryVerify(() => !t.pergunta.visible, 2000)
        tryVerify(() => comCursor(w) === t.prova.currentItem, 1000, "O_CURSOR_SUMIU com a linha apagada pela janelinha")
        compare(t.prova.currentItem.nomeDaLinha, "e3")
        // Quem estava em outro lugar da tela continua lá.
        t.fora.forceActiveFocus()
        t.pergunta.open(); tryVerify(() => t.pergunta.opened, 2000)
        t.agir("e3")
        t.pergunta.close(); tryVerify(() => !t.pergunta.visible, 2000)
        wait(50); verify(t.fora.activeFocus, "a lista tomou o cursor de outro lugar")
        w.contentItem.forceActiveFocus()
        wait(50); verify(!t.prova.activeFocus, "a lista tomou o cursor sem o ter tido")
        // E a tela que o chama para si, com ele na lista, fica com ele.
        t.prova.forceActiveFocus(); t.forceActiveFocus()
        wait(50); verify(t.activeFocus && !t.prova.activeFocus, "a lista tomou o cursor da tela")
        // Mesmo com uma janelinha que abre e fecha nesse meio-tempo: a lista já tinha largado o cursor.
        t.pergunta.open(); tryVerify(() => t.pergunta.opened, 2000)
        t.pergunta.close(); tryVerify(() => !t.pergunta.visible, 2000)
        tryVerify(() => t.activeFocus, 1000, "a tela não recebeu o cursor de volta: a prova não vale")
        wait(50); verify(!t.prova.activeFocus, "a lista tomou o cursor da tela depois da janelinha")
    }
}
""".replace("COMUNS", COMUNS)

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    pedidos = sys.argv[2:]
    codigo = 0
    for escala in ("1", "1.5"):
        soltos = [c for c in pedidos if "function " + c.split(":")[0] + "(" in CENA]
        no_main = [c for c in pedidos if c not in soltos]
        if soltos or not pedidos:
            codigo = max(codigo, bancada.rodar(raiz, CENA, casos=["Listas024::" + c for c in soltos], escala=escala, tempo=480))
        if no_main or not pedidos:
            codigo = max(codigo, bancada.rodar(raiz, COM_O_MAIN, extras={"TelaProvaDaLista": TELA}, escala=escala,
                                               casos=["ListasNoPrograma024::" + c for c in no_main]))
    raise SystemExit(codigo)
