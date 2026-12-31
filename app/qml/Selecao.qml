import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Lista de escolha com rótulo. 016 T072 (pedido do dono, 09/12/2026, noite): "Quero que esses menus em lista comum
// fiquem como o seletor de unidades de medida". O campo continua o mesmo (o ComboBox guarda a lista, a escolha e o
// foco), mas abrir não mostra mais a lista suspensa: abre a janelinha de cartões (EscolherOpcao), como a das unidades.
// O mouse, o toque e o teclado (Espaço, Enter, F4, Alt+seta para baixo) abrem a janelinha; nela, clicar num cartão
// (ou Enter) escolhe e fecha, e o Esc ou a seta fecham sem mudar nada.
ColumnLayout {
    id: selecao
    property string rotulo: ""
    // T072 (revisão A4): o título da janelinha de cartões quando a Selecao não tem rótulo à vista (numa linha de
    // tabela, por exemplo); sem ele, o título é o rótulo, ou "Escolha".
    property string tituloDaEscolha: ""
    property alias modelo: combo.model
    property alias indice: combo.currentIndex
    property alias combo: combo
    readonly property alias janelaDeEscolha: escolha
    property string erro: ""
    // T077: a caixa desenhada, para a luz da guia abraçar só ela (sem o rótulo).
    readonly property Item caixaDaLuz: combo.background

    signal escolhido()

    spacing: 5
    Layout.alignment: Qt.AlignTop
    // Por padrão não estica; quem usar decide (Layout.fillWidth: true).
    Layout.fillWidth: false
    // A superfície embaixo (0.9.18; veja Tema.superficie), como no Campo.
    readonly property color superficie: palette.window
    // Os estados do Campo, menos o validado: aqui não há o que conferir.
    readonly property string estado: !enabled || !combo.enabled ? "desabilitado"
        : erro !== "" ? "invalido"
        : combo.activeFocus ? "focado"
        : combo.displayText !== "" ? "preenchido" : "normal"

    function abrirEscolha() {
        // Revisão 35, achado 8: sem opções, não abre uma janelinha vazia.
        if (!combo.enabled || escolha.opened || combo.count === 0)
            return
        const lista = []
        for (let i = 0; i < combo.count; i++)
            lista.push(combo.textAt(i))
        escolha.abrir(lista, combo.currentIndex)
    }

    function limparEscolha() {
        escolha.opcoes = []
        escolha.atual = -1
        escolha.close()
    }

    Rotulo {
        text: selecao.rotulo
        visible: text !== ""
        // H05 (7.2): pela superfície, como o Campo (no roxo escuro, claro).
        color: selecao.erro !== "" ? Tema.vermelhoNo(selecao.superficie) : Tema.apagadoNo(selecao.superficie)
        Layout.fillWidth: true
        Layout.preferredWidth: 1
    }

    ComboBox {
        id: combo
        // Para os testes do Tab (TESTE_FOCO): o campo que recebe o foco leva o nome da Selecao com "Combo" no fim.
        objectName: selecao.objectName !== "" ? selecao.objectName + "Combo" : ""
        Layout.fillWidth: true
        implicitWidth: 120
        // A15 (0.9.18): no celular, a área de toque tem pelo menos 48 dp de
        // altura; o desenho fica com a altura do Campo, no meio. No computador, igual.
        implicitHeight: Math.max(Tema.medida.campo, Tema.toqueMinimo)
        topInset: (implicitHeight - Tema.medida.campo) / 2
        bottomInset: topInset
        font.family: Tema.texto
        font.pixelSize: 16
        // T072: a roda do mouse não troca a escolha escondida (sem a lista à vista, mudaria sem a pessoa ver).
        wheelEnabled: false
        // T072 (revisão A1): a escolha pelo teclado do próprio ComboBox (uma letra, Home, End) também avisa a tela e
        // apaga o erro; durante o passo a passo da janelinha, quem avisa é ela, uma vez só.
        property bool _movendo: false
        onActivated: {
            if (_movendo)
                return
            selecao.erro = ""
            selecao.escolhido()
        }

        background: MolduraCampo {
            id: moldura
            nome: selecao.objectName
            estado: selecao.estado
            superficie: selecao.superficie
        }
        contentItem: Text {
            leftPadding: 12
            rightPadding: 34
            text: combo.displayText
            textFormat: Text.PlainText
            font: combo.font
            color: selecao.estado === "desabilitado" ? Tema.apagadoNo(moldura.cor) : Tema.tintaNo(moldura.cor)
            verticalAlignment: Text.AlignVCenter
            elide: Text.ElideRight
        }
        indicator: Icone {
            nome: "baixo"
            tamanho: 16
            cor: Tema.apagadoNo(moldura.cor)
            x: combo.width - width - 12
            y: (combo.height - height) / 2
        }
        // T072: a lista suspensa do ComboBox não abre mais (nem pelo teclado nem pelo mouse); fica uma vazia, que
        // fecha logo se algo a abrir.
        popup: Popup {
            width: 0
            height: 0
            onOpened: close()
        }
        // H10 (RC3-2): mesmo sem a lista à vista, o delegate é o nosso, em texto puro (o do Qt é AutoText: com um
        // <img> numa opção o programa fecharia se a lista chegasse a abrir).
        delegate: ItemDelegate {
            required property var modelData
            width: combo.width
            text: modelData
            contentItem: Text {
                text: parent.text
                textFormat: Text.PlainText
                font: combo.font
                color: Tema.tinta
                elide: Text.ElideRight
            }
        }
        // As teclas que abririam a lista suspensa (e as setas, que trocariam a escolha sem a pessoa ver) abrem a
        // janelinha de cartões.
        Keys.onPressed: (e) => {
            const abre = e.key === Qt.Key_Space || e.key === Qt.Key_Return || e.key === Qt.Key_Enter
                         || e.key === Qt.Key_F4 || e.key === Qt.Key_Up || e.key === Qt.Key_Down
            if (abre && !(e.modifiers & (Qt.ControlModifier | Qt.ShiftModifier))) {
                e.accepted = true
                // Tecla presa abre uma vez só: depois de escolher, a janelinha não reabre sozinha.
                if (!e.isAutoRepeat)
                    selecao.abrirEscolha()
            }
        }
        Keys.onReleased: (e) => {
            if (e.key === Qt.Key_Space)
                e.accepted = true
        }
        // O mouse e o toque: a janelinha (o ComboBox não recebe o clique, então não abre a lista suspensa).
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            enabled: combo.enabled
            // BUG-20261118-54N7: descarta o clique enquanto as telas se movem (N6), como a lista suspensa fazia.
            onClicked: {
                if (ServicosDaTela.descartandoCliqueNoMovimento === true)
                    return
                combo.forceActiveFocus(Qt.MouseFocusReason)
                selecao.abrirEscolha()
            }
        }
    }

    EscolherOpcao {
        id: escolha
        titulo: selecao.tituloDaEscolha !== "" ? selecao.tituloDaEscolha
                                               : (selecao.rotulo !== "" ? selecao.rotulo : "Escolha")
        // T072 (revisão A2): anda passo a passo (pelo próprio ComboBox), em vez de escrever o currentIndex: a escrita
        // por JS quebrava a ligação de quem usa `indice: alguma.coisa`, e a tela parava de acompanhar.
        onEscolhida: (i) => {
            selecao.erro = ""
            combo._movendo = true
            // Revisão 35, achado 8: no máximo `count` passos em cada sentido (um passo que não anda não trava a tela).
            for (let passos = 0; passos < combo.count && combo.currentIndex < i
                                 && combo.currentIndex < combo.count - 1; passos++)
                combo.incrementCurrentIndex()
            for (let passos = 0; passos < combo.count && combo.currentIndex > i && combo.currentIndex > 0; passos++)
                combo.decrementCurrentIndex()
            combo._movendo = false
            selecao.escolhido()
        }
        onClosed: combo.forceActiveFocus()
    }

    Text {
        readonly property bool ehAviso: true
        ProtecaoAviso {}
        text: selecao.erro
        textFormat: Text.PlainText
        visible: text !== ""
        color: Tema.vermelhoNo(selecao.superficie)
        font.family: Tema.texto
        font.pixelSize: 14
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
        Layout.preferredWidth: 1
    }
}
