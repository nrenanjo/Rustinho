import QtQuick
import QtQuick.Layouts
import rustinho

// Faixa persistente, com os botões e as listas depois da mensagem.
SuperficieCartao {
    id: cartao
    property string titulo: ""
    signal toqueNoCorpo()
    property string texto: ""
    // alerta | check | info, ou "" (sem desenho: as faixas de hoje, pela decisão do dono de 29/12/2026)
    property string icone: ""
    property alias espacamento: coluna.spacing
    default property alias conteudo: dentro.data

    color: Tema.cartaoDestaque
    readonly property color fixaTitulo: Tema.tintaNo(color)
    readonly property color fixaTexto: Tema.tintaNo(color)
    readonly property color fixaRotulo: Tema.tintaSuaveNo(color)
    readonly property color fixaErro: Tema.vermelhoNo(color)
    readonly property color fixaQuadroFundo: Tema.pergaminho
    readonly property real folgaX: Tema.estreito ? 16 : 22
    readonly property real ladoDoIcone: 18
    readonly property real lugarDoIcone: icone === "" ? 0 : ladoDoIcone + 8

    radius: 12
    implicitHeight: coluna.implicitHeight + 28
    implicitWidth: coluna.implicitWidth + 2 * folgaX + lugarDoIcone

    // O leitor de tela anuncia "<título>: <texto>" (R4.6, como o aviso curto).
    Accessible.role: Accessible.AlertMessage
    Accessible.name: titulo !== "" && texto !== "" ? titulo + ": " + texto : titulo + texto

    MouseArea {
        anchors.fill: parent
        onClicked: cartao.toqueNoCorpo()
    }
    ProtecaoAviso {}
    ColumnLayout {
        id: coluna
        x: cartao.folgaX
        y: 14
        width: cartao.width - 2 * cartao.folgaX - cartao.lugarDoIcone
        spacing: 8
        ColumnLayout {
            spacing: 3
            Layout.fillWidth: true
            Text {
                objectName: "tituloDoCartao"
                visible: text !== ""
                text: cartao.titulo
                textFormat: Text.PlainText
                color: cartao.fixaTitulo
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: Tema.estreito ? 16 : 18
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            Text {
                objectName: "textoDoCartao"
                visible: text !== ""
                text: cartao.texto
                textFormat: Text.PlainText
                color: cartao.fixaTexto
                font.family: Tema.texto
                font.pixelSize: Tema.estreito ? 14 : 15
                lineHeight: 1.1
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
        }
        ColumnLayout {
            id: dentro
            visible: children.length > 0
            spacing: 8
            Layout.fillWidth: true
        }
    }

    Icone {
        visible: cartao.icone === "check" || cartao.icone === "info"
        nome: cartao.icone === "check" ? "check" : "info"
        cor: cartao.fixaTitulo
        tamanho: cartao.ladoDoIcone
        width: cartao.ladoDoIcone
        height: cartao.ladoDoIcone
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 14
        anchors.rightMargin: 14
    }
    Image {
        visible: cartao.icone === "alerta"
        source: "qrc:/qt/qml/rustinho/icone/" + (Tema.escuro ? "alerta-branco.png" : "alerta-preto.png")
        width: cartao.ladoDoIcone
        height: Math.round(cartao.ladoDoIcone * 1222 / 1287)
        sourceSize.width: 36
        fillMode: Image.PreserveAspectFit
        smooth: true
        mipmap: true
        anchors.top: parent.top
        anchors.right: parent.right
        anchors.topMargin: 14
        anchors.rightMargin: 14
    }
}
