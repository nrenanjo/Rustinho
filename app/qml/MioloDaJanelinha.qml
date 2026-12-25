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
    SeguirFoco { rolagem: miolo }

    ColumnLayout {
        id: corpoDoMiolo
        x: miolo.beirada
        width: miolo.width - 2 * miolo.beirada
        spacing: 14
    }
}
