import QtQuick
import QtQuick.Layouts
import rustinho

// O título não rola junto com as linhas. Na estreita cada linha leva seus rótulos.
Item {
    id: quadro
    property alias colunas: titulos.colunasDaLista
    property bool compacto: Tema.estreito
    property real halo: 0
    property real folgaInferior: compacto ? 0 : Tema.raioCartao
    default property alias lista: corpo.data
    Layout.fillWidth: true
    Layout.fillHeight: true
    Layout.leftMargin: -halo
    Layout.rightMargin: -halo
    Layout.minimumHeight: Tema.medida.linhaDupla + corpo.y + corpo.anchors.bottomMargin

    SuperficieCartao {
        anchors.fill: parent
        anchors.margins: quadro.halo
        anchors.topMargin: 0
        anchors.bottomMargin: 0
        visible: !quadro.compacto
    }
    CabecalhoLista {
        id: titulos
        objectName: "colunasDaLoja"
        width: parent.width
        visible: !quadro.compacto
    }
    Item {
        id: corpo
        anchors.fill: parent
        anchors.topMargin: titulos.visible ? titulos.height : 0
        anchors.bottomMargin: quadro.folgaInferior
    }
}
