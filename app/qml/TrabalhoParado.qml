import QtQuick
import QtQuick.Layouts
import rustinho

// O trabalho que espera alguém, dito dentro da própria tela (023): uma frase curta e, logo depois dela, o que fazer. É texto
// da tela: não se dispensa com um toque nem some com o tempo, só quando o trabalho termina. O que acabou de acontecer vai
// para o abismo (ServicosDaTela.avisar).
//     TrabalhoParado {
//         visible: tela.notas > 0
//         frase: tela.notas + " notas são de outro CNPJ."
//         Botao { text: "Ver as notas"; tipo: "secundario"; pequeno: true; onClicked: … }
//     }
Item {
    id: parado
    property string frase: ""
    default property alias botoesDoTrabalho: botoes.data
    // Várias frases, uma embaixo da outra: a tela dá a todas a largura da mais comprida, e os botões ficam na mesma coluna.
    property real colunaDosBotoes: 0
    readonly property real larguraDaFrase: Math.ceil(letra.implicitWidth)

    readonly property real _vao: Tema.estreito ? 10 : 16
    readonly property bool _comBotoes: botoes.implicitWidth > 0
    // Na janela estreita a frase quebra ao lado do botão; sem lugar nem para isso, o botão desce.
    readonly property bool embaixo: _comBotoes && botoes.implicitWidth + _vao + Math.min(larguraDaFrase, 150) > width

    Layout.fillWidth: true
    implicitWidth: larguraDaFrase + (_comBotoes ? _vao + botoes.implicitWidth : 0)
    implicitHeight: embaixo ? letra.height + 4 + botoes.height : Math.max(28, letra.height, botoes.height)

    Text {
        id: letra
        objectName: "fraseDoTrabalho"
        y: parado.embaixo ? 0 : Math.round((parado.height - height) / 2)
        width: parado.embaixo || !parado._comBotoes ? parado.width
               : Math.min(Math.max(parado.larguraDaFrase, parado.colunaDosBotoes), parado.width - parado._vao - botoes.width)
        text: parado.frase
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: Tema.tintaNo(palette.window)
        font.family: Tema.texto
        font.weight: Font.Medium
        font.pixelSize: Tema.estreito ? 15 : 16
    }
    // Row, e não RowLayout: ele arredonda a largura e corta a última letra do botão.
    Row {
        id: botoes
        x: parado.embaixo ? 0 : letra.width + parado._vao
        y: parado.embaixo ? letra.height + 4 : Math.round((parado.height - height) / 2)
        spacing: Tema.e2
    }
}
