import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// O miolo da janelinha (024 T071, 01 §7.1): tem o tamanho do que está nele e, se faltar altura, só ele rola. O título, a seta
// e os botões ficam à vista. Vai dentro do ColumnLayout da janelinha, com os botões embaixo dele.
Flickable {
    ArrastoLista { id: arrasto }
    id: miolo
    default property alias conteudoDoMiolo: corpoDoMiolo.data
    property alias espacoDoMiolo: corpoDoMiolo.spacing
    readonly property bool faltaAltura: contentHeight > height + 0.5
    // Quanto ele entra na folga da janelinha, dos dois lados: rolando, a sombra dos cartões não é cortada, e a barra fica
    // fora do conteúdo.
    readonly property real beirada: Tema.estreito ? 14 : 24

    // Cartão dentro do miolo: o arrasto que começa nele também rola (ArrastoLista).
    function observar(t, p) {
        arrasto.observar(t, p)
    }
    // As setas do teclado, para quem lê uma pergunta comprida sem o mouse.
    function andar(passo) {
        contentY = Math.max(0, Math.min(contentHeight - height, contentY + passo))
    }

    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.leftMargin: -beirada
    Layout.rightMargin: -beirada
    Layout.preferredHeight: corpoDoMiolo.implicitHeight
    implicitHeight: corpoDoMiolo.implicitHeight
    contentHeight: corpoDoMiolo.implicitHeight
    // Só corta quando rola: cabendo tudo, a sombra dos cartões e o anel de foco aparecem inteiros.
    clip: contentHeight > height + 0.5
    boundsBehavior: Flickable.StopAtBounds
    // Cabendo tudo, ela nem pisca ao abrir.
    ScrollBar.vertical: ScrollBar {
        policy: ScrollBar.AlwaysOn
        visible: miolo.faltaAltura
    }
    // `campoAVista`: o campo do cursor, com o título e o erro dele, fica inteiro à vista também quando a janelinha se arruma
    // (ao abrir, com um erro novo): ele ganha o cursor antes de ela saber a altura que tem.
    property bool campoAVista: false
    // A pergunta sem volta se lê do começo (017, R5): o cursor vai ao campo só se ele cabe à vista com o começo do texto.
    // Senão, `semLugar` põe o foco em outro lugar, e a vista não desce sozinha até o botão que confirma.
    property Item doComeco: null
    property var semLugar: null
    function comecarEm(campo, foraDeVista) {
        doComeco = campo
        semLugar = foraDeVista
        contentY = 0
        campo.focar()
        arrumada.restart()
    }
    // Depois de a janelinha saber a altura que tem.
    Timer {
        id: arrumada
        interval: 50
        onTriggered: {
            const campo = miolo.doComeco
            if (campo && campo.entrada.activeFocus && campo.y + campo.height > miolo.height)
                miolo.semLugar()
            miolo.doComeco = null
        }
    }
    readonly property Item campoDoCursor: campoAVista && !doComeco
                                          ? Array.from(corpoDoMiolo.children).find(c => c.entrada && c.entrada.activeFocus) || null : null
    readonly property real fimDoCampo: campoDoCursor ? campoDoCursor.y + campoDoCursor.height : 0
    function mostrarCampo() {
        if (fimDoCampo > contentY + height)
            contentY = Math.min(contentHeight - height, fimDoCampo + 8 - height)
        else if (campoDoCursor && campoDoCursor.y < contentY)
            contentY = Math.max(0, campoDoCursor.y - 8)
    }
    onFimDoCampoChanged: mostrarCampo()
    onHeightChanged: mostrarCampo()
    onContentHeightChanged: mostrarCampo()
    Connections {
        target: miolo.doComeco ? miolo.doComeco.entrada : null
        // Quem já começou a escrever vê o que digita.
        function onTextChanged() {
            miolo.doComeco = null
        }
    }
    SeguirFoco { rolagem: miolo; exceto: miolo.doComeco }

    ColumnLayout {
        id: corpoDoMiolo
        x: miolo.beirada
        width: miolo.width - 2 * miolo.beirada
        spacing: 14
    }
}
