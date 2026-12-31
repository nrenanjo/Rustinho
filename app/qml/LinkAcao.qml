import QtQuick
import QtQuick.Controls.Basic
import rustinho

// "Ver todas ›": leva a outro lugar (024, 01 §7.2). Recebe Tab, Enter e Espaço. Nunca dentro de uma linha de lista: lá,
// quem abre é a linha.
AbstractButton {
    id: link
    // O que o leitor de tela diz, quando só o texto não basta ("Ver todas" → "Ver todas as contas de hoje").
    property string descricao: ""
    readonly property color superficie: palette.window
    readonly property color cor: enabled ? Tema.azulEscuroNo(superficie) : Tema.desligadoNo(superficie)

    // O lugar de clicar tem 40 de altura (48 no celular), mesmo com o texto baixo.
    implicitHeight: Math.max(Tema.medida.alvo, Tema.toqueMinimo)
    implicitWidth: Math.max(implicitContentWidth + leftPadding + rightPadding, Tema.toqueMinimo)
    leftPadding: 6
    rightPadding: 6
    font: Tema.letra.rotulo
    focusPolicy: Qt.StrongFocus
    Accessible.role: Accessible.Link
    Accessible.name: descricao || text
    // Enter também aperta (no Qt, só a barra de espaço apertava).
    Keys.onReturnPressed: click()
    Keys.onEnterPressed: click()

    contentItem: Item {
        // A largura que o texto pede, e não a que ele tem agora: dentro de um arranjo, uma dependia da outra e o texto sumia.
        implicitWidth: rotulo.implicitWidth + linha.spacing + seta.width
        implicitHeight: linha.implicitHeight
        Row {
            id: linha
            anchors.verticalCenter: parent.verticalCenter
            spacing: Tema.e1
            Text {
                id: rotulo
                text: link.text
                textFormat: Text.PlainText
                font.family: link.font.family
                font.weight: link.font.weight
                font.pixelSize: link.font.pixelSize
                font.underline: link.hovered && link.enabled
                color: link.cor
                elide: Text.ElideRight
                // Cabe no espaço dado: corta com "…" e a seta continua à vista.
                width: Math.min(implicitWidth, Math.max(0, link.width - link.leftPadding - link.rightPadding - seta.width - linha.spacing))
            }
            Icone {
                id: seta
                anchors.verticalCenter: parent.verticalCenter
                nome: "direita"
                tamanho: 14
                espessura: 2
                cor: link.cor
            }
        }
    }
    background: Item {
        Rectangle {
            anchors.centerIn: parent
            width: parent.width
            height: Math.min(parent.height, 30)
            radius: Tema.e2
            color: "transparent"
            visible: link.visualFocus
            border.width: 2
            border.color: link.cor
        }
    }
}
