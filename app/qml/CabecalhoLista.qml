import QtQuick
import QtQuick.Layouts
import rustinho

// Os títulos das colunas (024, 01 §7.2), em cima da ListaBase: fora dela, não rola junto. As larguras são as das colunas da
// LinhaBase, com a mesma folga e o mesmo vão. Na janela estreita, a linha vira bloco e os títulos saem.
Rectangle {
    id: cabecalho
    // [{titulo: "Cód.", largura: 84}, {titulo: "Peça"}, {titulo: "Preço R$", largura: 128, direita: true}]; sem largura, estica.
    property var colunasDaLista: []
    // Os cantos de cima, iguais aos do quadro em que ela mora (0 fora de um quadro).
    property real raioDoQuadro: Tema.raioCartao

    visible: !Tema.estreito
    implicitHeight: Tema.medida.cabecalhoLista
    radius: raioDoQuadro
    color: Tema.cabecalhoInicio
    palette.window: color
    gradient: Gradient {
        id: degrade
        orientation: Gradient.Horizontal
        GradientStop { position: 0; color: Tema.cabecalhoInicio }
        GradientStop { position: 1; color: Tema.cabecalhoFim }
    }

    // Os cantos de baixo são retos. Um raio para cada canto (topLeftRadius) deixaria os de cima sujos no Qt 6.8 sem placa de vídeo.
    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: cabecalho.raioDoQuadro
        gradient: degrade
    }
    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: Tema.medida.folgaLinha
        anchors.rightMargin: Tema.medida.folgaLinha
        spacing: Tema.medida.vaoLinha
        Repeater {
            model: cabecalho.colunasDaLista
            Text {
                required property var modelData
                text: modelData.titulo || ""
                textFormat: Text.PlainText
                color: Tema.tintaNo(cabecalho.color)
                font: Tema.letra.rotulo
                elide: Text.ElideRight
                horizontalAlignment: modelData.direita ? Text.AlignRight : Text.AlignLeft
                Layout.fillWidth: modelData.largura === undefined
                Layout.preferredWidth: modelData.largura === undefined ? 0 : modelData.largura
                Accessible.role: Accessible.ColumnHeader
                Accessible.name: text
                Accessible.ignored: text === ""
            }
        }
    }
}
