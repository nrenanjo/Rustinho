import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Uma célula do Estoque e do Financeiro. O leitor e a dica recebem o mesmo texto já coberto da tela.
ColumnLayout {
    id: coluna
    property string titulo: ""
    property string apoio: ""
    property string dica: [titulo, apoio].filter(Boolean).join("\n")
    property bool direita: false
    property bool quebrar: Tema.estreito
    property real largura: 0
    property color tinta: Tema.tintaNo(palette.window)
    property color secundaria: Tema.tintaSuaveNo(palette.window)
    property font letra: Tema.letra.lista
    spacing: 0
    Layout.fillWidth: largura === 0
    Layout.preferredWidth: largura
    Layout.minimumWidth: largura

    Text {
        id: principal
        visible: text !== ""
        text: coluna.titulo
        textFormat: Text.PlainText
        color: coluna.tinta
        font: coluna.letra
        horizontalAlignment: coluna.direita ? Text.AlignRight : Text.AlignLeft
        wrapMode: coluna.quebrar ? Text.Wrap : Text.NoWrap
        elide: Text.ElideRight
        Layout.fillWidth: true
        Layout.preferredWidth: 0
    }
    Text {
        id: nota
        visible: text !== ""
        text: coluna.apoio
        textFormat: Text.PlainText
        color: coluna.secundaria
        font: Tema.letra.apoio
        horizontalAlignment: coluna.direita ? Text.AlignRight : Text.AlignLeft
        wrapMode: coluna.quebrar ? Text.Wrap : Text.NoWrap
        elide: Text.ElideRight
        Layout.fillWidth: true
        Layout.preferredWidth: 0
    }
    HoverHandler { id: sobre }
    ToolTip.visible: sobre.hovered && (principal.truncated || nota.truncated || dica !== [titulo, apoio].filter(Boolean).join("\n"))
    ToolTip.text: Tema.dicaSegura(dica)
}
