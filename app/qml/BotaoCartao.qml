import QtQuick
import QtQuick.Controls.Basic
import rustinho

Button {
    id: botao
    property bool principal: true
    implicitWidth: Math.max(implicitContentWidth + 32, Tema.toqueMinimo)
    implicitHeight: Math.max(40, Tema.toqueMinimo)
    topInset: (implicitHeight - 40) / 2
    bottomInset: topInset
    font.family: Tema.texto
    font.pixelSize: 15
    font.weight: Font.DemiBold
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.Button
    Accessible.name: text
    contentItem: Text {
        text: botao.text
        textFormat: Text.PlainText
        font: botao.font
        color: Tema.tintaNo(botao.background.color, botao.principal ? Tema.sobrePrincipal : Tema.tinta)
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    background: Rectangle {
        objectName: botao.objectName !== "" ? botao.objectName + "Fundo" : ""
        radius: 8
        color: botao.principal
               ? (botao.down ? Tema.principalBaixo : botao.hovered ? Tema.principalSobre : Tema.principal)
               : (botao.down ? Tema.botaoBaixo : botao.hovered ? Tema.botaoSobre : Tema.pergaminho)
        border.width: botao.visualFocus ? 2 : 0
        border.color: Tema.tintaNo(color)
    }
    Keys.onReturnPressed: botao.clicked()
    Keys.onEnterPressed: botao.clicked()
    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
