import QtQuick
import QtQuick.Controls.Basic
import rustinho

// 016 T052 (D44, R4.7): o botão dos cartões de notificação, com as cores fixas da `Notificacao.qml` (magenta e rosa
// claro), iguais nos três temas. Entra no Tab, com o foco visível (borda vinho de 2 px), e o Enter aciona.
Button {
    id: botao
    property bool principal: true
    readonly property color fixaPrincipal: "#D123AB"
    readonly property color fixaPrincipalSobre: "#C21E9E"
    readonly property color fixaPrincipalBaixo: "#A8198A"
    readonly property color fixaSecundario: "#FCE6F3"
    readonly property color fixaSecundarioSobre: "#F7D5EA"
    readonly property color fixaSecundarioBaixo: "#EFC2DF"
    readonly property color fixaSecundarioTexto: "#4A1142"
    readonly property color fixaBorda: "#B43C8A"
    readonly property color fixaFoco: "#6A0F5C"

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
        color: botao.principal ? "#FFFFFF" : botao.fixaSecundarioTexto
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
    }
    background: Rectangle {
        objectName: botao.objectName !== "" ? botao.objectName + "Fundo" : ""
        radius: 8
        color: botao.principal
               ? (botao.down ? botao.fixaPrincipalBaixo : botao.hovered ? botao.fixaPrincipalSobre : botao.fixaPrincipal)
               : (botao.down ? botao.fixaSecundarioBaixo : botao.hovered ? botao.fixaSecundarioSobre : botao.fixaSecundario)
        border.width: botao.visualFocus ? 2 : (botao.principal ? 0 : 1)
        border.color: botao.visualFocus ? botao.fixaFoco : botao.fixaBorda
    }
    Keys.onReturnPressed: botao.clicked()
    Keys.onEnterPressed: botao.clicked()
    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
