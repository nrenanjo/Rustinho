import QtQuick
import QtQuick.Layouts
import rustinho

// Uma linha de lista (024, 01 §7.2, §7.3 e §7.5), dentro de uma ListaBase: a linha inteira abre, com um clique ou com o Enter.
//     delegate: LinhaBase {
//         required property int index
//         required property var modelData
//         ordemDaLinha: index
//         nomeDaLinha: modelData.nome + ", " + modelData.preco    // o que o leitor de tela diz
//         onAbriuLinha: tela.abrir(modelData.id)
//         Text { font: linha.letraDoNome; color: linha.corDoNome; … }   // as colunas, lado a lado; "linha" é o id
//         botoesDaLinha: Botao { pequeno: true; text: "Pagar" }   // só o que não é abrir
//     }
// Os nomes daqui são só daqui (qml_024_botoes_telas): dentro de uma lista, um nome comum taparia o de alguma coisa da tela.
FocusScope {
    id: linha
    // A posição na lista (o `index`): dela saem a cor alternada e para onde a trave vai.
    property int ordemDaLinha: -1
    // O que o leitor de tela diz: tudo o que se lê na linha.
    property string nomeDaLinha: ""
    // Duas linhas de texto: 72 em vez de 56. Com mais que isso, ela cresce.
    property bool duasLinhas: false
    // O conteúdo dela está à vista ao lado. Só o clique e o Enter mudam isso; a trave é outra marca.
    property bool linhaAberta: false
    // Falso na linha que não abre nada (um total): sem trave, sem clique, e as setas a pulam.
    property bool recebeTrave: !(ListView.view && ListView.view.soParaLer === true)
    // A linha é um interruptor (a prévia da importação, 06 §3.7): o clique e o Espaço a ligam e desligam. O Enter não: ele só
    // age no botão em foco. Quem muda `linhaLigada` é a tela, no abriuLinha.
    property bool interruptorDaLinha: false
    property bool linhaLigada: true
    // Uma cor de fundo própria (a linha do total). A da trave passa por cima dela.
    property color fundoDaLinha: "transparent"
    // O menu do botão direito e da tecla Menu: [{nome: "Pagar", icone: "check", perigo: false, fazer: () => …}].
    property var acoesDoMenu: []
    default property alias conteudoDaLinha: miolo.data
    // À direita, só ação diferente de abrir. Eles entram no Tab quando a linha é a atual.
    property alias botoesDaLinha: botoes.data
    property alias espacoDasColunas: miolo.spacing
    // O lugar deles. Quando nem toda linha tem os mesmos, a tela diz a largura: as colunas não andam de uma para a outra.
    property real larguraDosBotoes: botoes.implicitWidth
    // Clique, toque, Enter ou Espaço (no interruptor, menos o Enter).
    signal abriuLinha()
    // O abriuLinha de agora veio de uma tecla. Só o clique chega em dobro.
    property bool abriuPelaTecla: false

    readonly property bool linhaAtual: recebeTrave && ListView.isCurrentItem
    readonly property color corDoFundo: linhaAtual ? Tema.selecao : fundoDaLinha.a > 0 ? fundoDaLinha
                                        : linhaAberta ? Tema.destaqueInicio : ordemDaLinha % 2 === 1 ? Tema.zebra : Tema.cartao
    // O nome (na aberta, SemiBold e na cor da ação), o resto do texto e o texto de apoio.
    readonly property font letraDoNome: linhaAberta ? Qt.font({family: Tema.texto, weight: Font.DemiBold, pixelSize: Tema.letra.lista.pixelSize}) : Tema.letra.lista
    readonly property color corDoNome: Tema.tintaNo(corDoFundo, linhaAberta ? Tema.acao : undefined)
    readonly property color corDoTexto: Tema.tintaNo(corDoFundo)
    readonly property color corDoApoio: Tema.tintaSuaveNo(corDoFundo)
    readonly property int folgaDaLinha: Tema.estreito ? 14 : Tema.medida.folgaLinha
    readonly property Item _lista: ListView.view
    readonly property real _lugar: larguraDosBotoes > 0 ? larguraDosBotoes + miolo.spacing : 0

    width: ListView.view ? ListView.view.width : parent ? parent.width : 0
    implicitHeight: Math.max(duasLinhas ? Tema.medida.linhaDupla : Tema.medida.linha, miolo.implicitHeight + 16, botoes.implicitHeight + 8)
    palette.window: corDoFundo
    // Quem põe a linha no Tab é a ListaBase: só a atual entra nele.
    property bool entraNoTab: false
    onEntraNoTabChanged: if (!entraNoTab) recolherCursor()
    // O cursor está na linha, e não num botão ou campo dela. Com recolherCursor, quem volta à linha não volta ao botão.
    readonly property bool cursorNaLinha: alvo.activeFocus
    function recolherCursor() { alvo.focus = true }
    onActiveFocusChanged: if (activeFocus && recebeTrave && _lista && _lista.irParaLinha) _lista.irParaLinha(ordemDaLinha, true)
    Component.onCompleted: if (nomeDaLinha === "" || ordemDaLinha < 0) console.warn("LinhaBase sem nome ou sem ordem")

    function _abrir() {
        if (_lista && _lista.irParaLinha)
            _lista.irParaLinha(ordemDaLinha, true)
        abriuPelaTecla = false
        abriuLinha()
    }
    // Decisão 2c (18/11/2026), a mesma trava do Botao: com a lista mudada há menos de 0,4 s debaixo do ponteiro, o clique não
    // abre a linha que subiu, nem o botão direito o menu dela. Só o clique: a roda e o arrasto continuam.
    function _naQueSubiu() {
        const subiu = ServicosDaTela.descartandoCliqueNaLista || ServicosDaTela.conferirToqueAgora() === true
        ServicosDaTela.anotarToqueNoBotao()
        if (!subiu)
            ServicosDaTela.registrarToqueNoBotao(linha)
        return subiu
    }
    // O clique num botão, campo ou caixa da linha é dele, também quando ele está apagado.
    function _emControle(p) {
        let i = alvo.childAt(p.x, p.y)
        for (let q = p, nosBotoes = false; i; ) {
            if (nosBotoes || i.activeFocusOnTab || i.focusPolicy > 0 || i instanceof TextInput || i instanceof TextEdit)
                return true
            nosBotoes = i === botoes
            q = i.mapFromItem(linha, p.x, p.y)
            i = i.childAt(q.x, q.y)
        }
        return false
    }

    // A linha para o teclado e para o leitor de tela; os botões e campos ficam dentro dela.
    Item {
        id: alvo
        objectName: "alvoDaLinha"
        // Quem a mostra é a ListaBase; o SeguirFoco cuida só dos botões e campos.
        readonly property bool linhaInteira: true
        anchors.fill: parent
        focus: true
        activeFocusOnTab: linha.entraNoTab && linha.recebeTrave
        Accessible.role: linha.interruptorDaLinha ? Accessible.CheckBox : Accessible.ListItem
        Accessible.checkable: linha.interruptorDaLinha
        Accessible.checked: linha.interruptorDaLinha && linha.linhaLigada
        Accessible.name: linha.nomeDaLinha + (linha.linhaAberta ? ", aberta" : "")
        Accessible.focusable: linha.recebeTrave
        Accessible.selectable: linha.recebeTrave
        Accessible.selected: linha.linhaAtual
        Accessible.onPressAction: if (linha.recebeTrave) linha._abrir()
        Accessible.onToggleAction: if (linha.recebeTrave && linha.interruptorDaLinha) linha._abrir()

        Rectangle {
            anchors.fill: parent
            color: linha.corDoFundo
        }
        RowLayout {
            id: miolo
            anchors.fill: parent
            anchors.leftMargin: linha.folgaDaLinha
            anchors.rightMargin: linha.folgaDaLinha + linha._lugar + (linha.linhaAberta ? palavra.width + spacing : 0)
            spacing: Tema.medida.vaoLinha
        }
        Text {
            id: palavra
            objectName: "palavraAberta"
            visible: linha.linhaAberta
            anchors.right: parent.right
            anchors.rightMargin: linha.folgaDaLinha + linha._lugar
            anchors.verticalCenter: parent.verticalCenter
            text: "aberta"
            color: linha.corDoNome
            font: Tema.letra.apoio
            Accessible.ignored: true
        }
        Row {
            id: botoes
            anchors.right: parent.right
            anchors.rightMargin: linha.folgaDaLinha
            anchors.verticalCenter: parent.verticalCenter
            spacing: Tema.e2
            // Sem isto, o Tab passaria pelos botões de todas as linhas antes de sair da lista (um campo posto na linha pela tela usa
            // `activeFocusOnTab: linha.entraNoTab`). A ListView faz as próximas linhas aos poucos: até o fim, os botões ficam de fora.
            enabled: false
            Component.onCompleted: {
                for (const b of children)
                    if (b.activeFocusOnTab)
                        b.activeFocusOnTab = Qt.binding(() => linha.entraNoTab)
                enabled = true
            }
        }

        HoverHandler {
            enabled: linha.recebeTrave
            cursorShape: Qt.PointingHandCursor
        }
        PressaoLinha { id: pressao }
        TapHandler {
            id: toque
            property bool descartado: false
            enabled: linha.recebeTrave
            onPressedChanged: if (pressed) descartado = linha._naQueSubiu()
            onTapped: p => {
                if (!descartado && pressao.clique(p) && !linha._emControle(p.position))
                    linha._abrir()
            }
        }
        TapHandler {
            property bool descartado: false
            acceptedButtons: Qt.RightButton
            // O dedo não tem botão: sem isto, tocar na linha abriria as duas coisas.
            acceptedDevices: PointerDevice.Mouse | PointerDevice.TouchPad | PointerDevice.Stylus
            enabled: linha.recebeTrave && linha.acoesDoMenu.length > 0
            // A lista ainda correndo leva a linha embora debaixo do ponteiro: aí o botão direito não abre o menu.
            onPressedChanged: if (pressed) descartado = linha._naQueSubiu() || linha._lista.moving
            onTapped: p => { if (!descartado) linha._lista.abrirMenuDaLinha(linha, p.position.x, p.position.y) }
        }
        // Só com o cursor na própria linha: o botão, a caixa e o campo dela cuidam das teclas deles. Tecla presa vale uma vez.
        Keys.onPressed: e => {
            const abre = e.key === Qt.Key_Space || (!linha.interruptorDaLinha && (e.key === Qt.Key_Return || e.key === Qt.Key_Enter))
            const menu = linha.acoesDoMenu.length > 0 && (e.key === Qt.Key_Menu || (e.key === Qt.Key_F10 && e.modifiers & Qt.ShiftModifier))
            if (!activeFocus || (!abre && !menu))
                return
            e.accepted = true
            if (e.isAutoRepeat || (linha._lista && linha._lista.linhaTrocouSozinha && linha._lista.linhaTrocouSozinha()))
                return
            if (abre) {
                linha.abriuPelaTecla = true
                linha.abriuLinha()
            } else
                linha._lista.abrirMenuDaLinha(linha, linha.folgaDaLinha, height)
        }
    }
}
