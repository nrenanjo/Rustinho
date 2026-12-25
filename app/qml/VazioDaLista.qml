import QtQuick
import rustinho

// O estado vazio no meio do espaço de uma lista. Na janela baixa, em que ele não cabe, rola: a frase nunca sai cortada.
Item {
    id: vazio
    property string titulo: ""
    property string texto: ""

    Flickable {
        ArrastoLista {}
        id: area
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: Math.max(height, estado.implicitHeight + 24)
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds

        EstadoVazio {
            id: estado
            width: area.width
            height: area.contentHeight
            titulo: vazio.titulo
            texto: vazio.texto
        }
    }
}
