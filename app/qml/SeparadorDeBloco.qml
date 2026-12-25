import QtQuick
import rustinho

// O único fio permitido em listas (024, 01 §7.2): separa um bloco do outro, com o título dele quando houver ("Hoje").
// Numa ListaBase: `section.delegate: SeparadorDeBloco { required property string section; tituloDoBloco: section }`.
Item {
    id: separador
    property string tituloDoBloco: ""

    width: parent ? parent.width : 0
    implicitHeight: tituloDoBloco !== "" ? Tema.medida.cabecalhoLista : 17
    Accessible.role: tituloDoBloco !== "" ? Accessible.Heading : Accessible.Separator
    Accessible.name: tituloDoBloco

    // O primeiro bloco não tem o que separar.
    readonly property bool _primeiro: ListView.view !== null && y <= ListView.view.originY
    Rectangle {
        objectName: "fioDoBloco"
        visible: !separador._primeiro
        x: Tema.estreito ? 14 : Tema.medida.folgaLinha
        y: separador.tituloDoBloco !== "" ? 6 : 8
        width: separador.width - 2 * x
        height: 1
        color: Tema.contornoLeve
    }
    Text {
        objectName: "tituloDoBloco"
        visible: text !== ""
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: Tema.estreito ? 14 : Tema.medida.folgaLinha
        anchors.rightMargin: anchors.leftMargin
        anchors.bottomMargin: Tema.e2
        text: separador.tituloDoBloco
        textFormat: Text.PlainText
        color: Tema.tintaSuaveNo(palette.window)
        font: Tema.letra.rotulo
        elide: Text.ElideRight
        Accessible.ignored: true
    }
}
