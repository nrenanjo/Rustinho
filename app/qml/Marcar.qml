import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Caixa de marcar.
CheckBox {
    id: caixa
    font.family: Tema.texto
    font.pixelSize: 15
    spacing: 10
    // A15 (0.9.18): no celular, a área de toque tem pelo menos 48 × 48 dp
    // (Tema.toqueMinimo); o quadradinho e o texto ficam no meio da altura.
    // No computador, pelo menos 40 (Tema.medida.alvo).
    implicitWidth: Math.max(implicitBackgroundWidth + leftInset + rightInset,
                            implicitContentWidth + leftPadding + rightPadding, Tema.medida.alvo, Tema.toqueMinimo)
    implicitHeight: Math.max(implicitBackgroundHeight + topInset + bottomInset,
                             implicitContentHeight + topPadding + bottomPadding,
                             implicitIndicatorHeight + topPadding + bottomPadding, Tema.medida.alvo, Tema.toqueMinimo)
    // No celular, o texto comprido quebra a linha em vez de passar da tela.
    Layout.fillWidth: Tema.fino
    // A superfície embaixo (0.9.18; veja Tema.superficie).
    readonly property color superficie: palette.window

    indicator: Rectangle {
        implicitWidth: Tema.medida.marcar
        implicitHeight: Tema.medida.marcar
        x: caixa.leftPadding
        y: (caixa.height - height) / 2
        radius: Tema.medida.raioMarcar
        color: caixa.checked ? Tema.acao : Tema.campo
        opacity: caixa.enabled ? 1 : Tema.opacidadeDesabilitado
        // VIS33-13 (7.2): desmarcada, a caixa tem contorno com contraste de componente (3:1 ou mais).
        border.width: caixa.checked ? 0 : 1.5
        border.color: Tema.contornoCampo
        // O foco é um anel por fora: aparece igual na caixa marcada, que é da mesma cor dele.
        Rectangle {
            anchors.fill: parent
            anchors.margins: -4
            visible: caixa.visualFocus
            radius: parent.radius + 4
            color: "transparent"
            border.width: 2
            border.color: Tema.foco
        }
        Icone {
            anchors.centerIn: parent
            nome: "check"
            cor: Tema.sobreAcao
            tamanho: 16
            espessura: 2.2
            visible: caixa.checked
        }
    }

    contentItem: Text {
        leftPadding: caixa.indicator.width + caixa.spacing
        text: caixa.text
        textFormat: Text.PlainText
        font: caixa.font
        color: caixa.enabled ? Tema.tintaNo(caixa.superficie) : Tema.desligadoNo(caixa.superficie)
        verticalAlignment: Text.AlignVCenter
        wrapMode: Text.WordWrap
    }

    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
