import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Campo de várias linhas (observações).
ColumnLayout {
    id: area
    property string rotulo: ""
    property alias texto: entrada.text
    property alias dica: entrada.placeholderText
    property string erro: ""

    property string corretor: ""
    property alias moduloCorretor: modulo
    function _teclaDoCorretor(evento, sondar) {
        return !!modulo.item && typeof PreferenciasCorretor !== "undefined"
            && PreferenciasCorretor.tratarTecla(modulo.item, evento, sondar)
    }
    property var valorEnviado: null
    property bool participa: visible
    property alias entrada: entrada
    // O corretor troca a palavra em dois passos, como no Campo: a tela só é avisada no fim, com o texto pronto.
    property bool trocandoPalavra: false
    function concluirSugestao() {
        erro = ""
        editado()
    }

    signal editado()

    spacing: 5
    Layout.alignment: Qt.AlignTop
    // Por padrão não estica; quem usar decide (Layout.fillWidth: true).
    Layout.fillWidth: false
    // A superfície embaixo (0.9.18; veja Tema.superficie), como no Campo.
    readonly property color superficie: palette.window
    // Os estados do Campo, menos o validado: aqui não há o que conferir.
    readonly property string estado: !enabled ? "desabilitado"
        : erro !== "" ? "invalido"
        : entrada.activeFocus ? "focado"
        : entrada.text !== "" ? "preenchido" : "normal"

    function focar() {
        if (!Tema.celular || Qt.inputMethod.visible)
            entrada.forceActiveFocus()
    }

    Rotulo {
        text: area.rotulo
        visible: text !== ""
        // H05 (7.2): pela superfície, como o Campo (no roxo escuro, claro).
        color: area.erro !== "" ? Tema.vermelhoNo(area.superficie) : Tema.apagadoNo(area.superficie)
        Layout.fillWidth: true
        Layout.preferredWidth: 1
    }
    TextArea {
        id: entrada
        Layout.fillWidth: true
        Layout.preferredHeight: Math.max(84, implicitHeight)
        wrapMode: TextEdit.Wrap
        font.family: Tema.texto
        font.pixelSize: 16
        color: area.enabled ? Tema.tintaNo(moldura.cor) : Tema.apagadoNo(moldura.cor)
        placeholderTextColor: Tema.dica
        selectionColor: Tema.azulEscuro
        selectedTextColor: Tema.claro
        padding: 12
        selectByMouse: true
        background: MolduraCampo {
            id: moldura
            nome: area.objectName
            estado: area.estado
            fixo: entrada.readOnly
            superficie: area.superficie
        }
        Loader {
            id: modulo
            anchors.fill: parent
            readonly property bool usar: area.corretor.trim() !== "" && !entrada.readOnly
            property bool pronto: false
            function ajustar() {
                if (!pronto)
                    return
                if (!usar)
                    source = ""
                else
                    setSource("Corretor.qml", {alvo: area})
            }
            onUsarChanged: ajustar()
            Component.onCompleted: { pronto = true; ajustar() }
        }
        Keys.onShortcutOverride: evento => {
            if (evento.key === Qt.Key_Escape && area._teclaDoCorretor(evento, true))
                evento.accepted = true
        }
        textFormat: TextEdit.PlainText
        Keys.onPressed: evento => {
            evento.accepted = area._teclaDoCorretor(evento, false)
            if (!evento.accepted && evento.key === Qt.Key_Tab && evento.modifiers === Qt.NoModifier) {
                const proximo = entrada.nextItemInFocusChain(true)
                if (proximo && proximo !== entrada) {
                    proximo.forceActiveFocus(Qt.TabFocusReason)
                    evento.accepted = true
                }
            }
        }
        // O menu do botão direito tira o foco daqui antes de colar, recortar, apagar ou desfazer. O que a pessoa muda
        // deixa rastro no desfazer; o que a tela preenche limpa esse rastro.
        onTextChanged: if (!area.trocandoPalavra && (activeFocus || canUndo || canRedo)) {
            area.erro = ""
            area.editado()
        }
    }
    Text {
        readonly property bool ehAviso: true
        ProtecaoAviso {}
        text: area.erro
        textFormat: Text.PlainText
        visible: text !== ""
        color: Tema.vermelhoNo(area.superficie)
        font.family: Tema.texto
        font.pixelSize: 14
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
        Layout.preferredWidth: 1
    }
}
