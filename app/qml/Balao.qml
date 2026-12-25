import QtQuick
import rustinho

// Selo ao lado do nome: diz por qual código a peça foi achada ("Cód. barras", "Similar · SKF") ou o que o código dela tem
// de diferente ("Cód.não-GTIN"). Neutro, da cor do tema (024, 01 §7.1). Some quando não tem texto.
Rectangle {
    id: balao
    property string texto: ""
    property bool escuro: false   // a linha é a escolhida, que hoje tem a cor cheia (até a LinhaBase)
    property int larguraMaxima: 220
    // T087: este não muda na linha escolhida. O nome é de quando ele era verde.
    property bool verde: false
    readonly property bool naEscolhida: escuro && !verde

    visible: texto !== ""
    radius: height / 2
    // Na linha escolhida, um véu escuro deixa o texto legível.
    color: naEscolhida ? Tema.chipAtual : Tema.selo.neutro.fundo
    implicitWidth: Math.min(rotulo.implicitWidth + 20, larguraMaxima)
    implicitHeight: Tema.medida.selo

    Text {
        id: rotulo
        anchors.centerIn: parent
        width: Math.min(implicitWidth, Math.max(0, balao.width - 20))
        text: balao.texto
        textFormat: Text.PlainText
        color: balao.naEscolhida ? Tema.tintaAtual : Tema.selo.neutro.texto
        font: Tema.letra.selo
        elide: Text.ElideRight
    }
}
