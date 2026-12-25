import QtQuick
import QtQuick.Layouts
import rustinho

// Mensagem de erro, com a lua fina ao lado (some quando vazia).
Text {
    id: escrita
    readonly property bool ehAviso: true
    ProtecaoAviso {}
    visible: text !== ""
    color: Tema.vermelhoNo(palette.window)
    // H10 (extensão): texto puro. Um dado com "<b>", "<img …>" ou "&amp;"
    // aparece como foi escrito, e não como formatação (o formato automático do
    // Qt lia como HTML). Quem precisa de formatação declara o seu e escapa os
    // dados (Tema.escapar).
    textFormat: Text.PlainText
    font.family: Tema.texto
    font.weight: Font.DemiBold
    font.pixelSize: 15
    wrapMode: Text.WordWrap
    Layout.fillWidth: true
    leftPadding: 24
    Icone {
        nome: "luaFina"
        tamanho: 16
        cor: escrita.color
        // No meio da primeira linha, também quando o recado quebra em várias.
        y: escrita.topPadding + (escrita.contentHeight / Math.max(1, escrita.lineCount) - height) / 2
        Accessible.ignored: true
    }
}
