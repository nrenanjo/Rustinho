import QtQuick
import QtQuick.Layouts
import rustinho

// 016, item 4 (D40, D44; Decisão 4b; T052): o cartão das notificações do Início para as faixas das telas (pendências
// XML em Peças, as faixas de Compras, o alerta do ConflitoCnpj e o modo seguro). As cores são fixas e iguais nos três
// temas, como no `Aviso.qml` e na `Notificacao.qml`: fundo rosa em degradê, borda #B43C8A, título em negrito, texto e o
// ícone escuro no canto de cima à direita.
//
// O cartão não minimiza, não some com o toque e não se arrasta: a faixa fica enquanto a condição existir (R4.6). O que
// vai dentro (os botões e as listas) entra embaixo do texto, pelo `conteudo`. Os textos e os botões de dentro usam as
// cores fixas (`BotaoCartao`, `cartao.fixaTexto`): os componentes do tema (Nota, Botao) ficariam claros sobre o rosa no
// tema escuro.
Rectangle {
    id: cartao
    property string titulo: ""
    property string texto: ""
    // alerta | check | info
    property string icone: "alerta"
    property alias espacamento: coluna.spacing
    default property alias conteudo: dentro.data

    readonly property color fixaFundoInicio: "#F6C2DC"
    readonly property color fixaFundoMeio: "#F8CDD7"
    readonly property color fixaFundoFim: "#FCDAC5"
    readonly property color fixaBorda: "#B43C8A"
    readonly property color fixaTitulo: "#1F1423"
    readonly property color fixaTexto: "#2C1E31"
    readonly property color fixaRotulo: "#5B3858"
    readonly property color fixaErro: "#8E1B1B"
    readonly property color fixaQuadroFundo: Qt.rgba(1, 1, 1, 0.45)
    readonly property color fixaQuadroBorda: Qt.rgba(0.70, 0.24, 0.54, 0.24)
    readonly property real folgaX: Tema.estreito ? 16 : 22
    readonly property real ladoDoIcone: 18

    radius: 12
    gradient: Gradient {
        orientation: Gradient.Horizontal
        GradientStop { position: 0.0; color: cartao.fixaFundoInicio }
        GradientStop { position: 0.52; color: cartao.fixaFundoMeio }
        GradientStop { position: 1.0; color: cartao.fixaFundoFim }
    }
    border.width: 1.5
    border.color: fixaBorda
    // Quem está dentro sabe a cor embaixo (o rosa claro), nos três temas.
    palette.window: fixaFundoMeio
    implicitHeight: coluna.implicitHeight + 28
    implicitWidth: coluna.implicitWidth + 2 * folgaX + ladoDoIcone + 8

    // O leitor de tela anuncia "<título>: <texto>" (R4.6, como o aviso curto).
    Accessible.role: Accessible.AlertMessage
    Accessible.name: titulo !== "" && texto !== "" ? titulo + ": " + texto : titulo + texto

    MouseArea { anchors.fill: parent }
    ProtecaoAviso {}
    ColumnLayout {
        id: coluna
        x: cartao.folgaX
        y: 14
        width: cartao.width - 2 * cartao.folgaX - cartao.ladoDoIcone - 8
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
        visible: cartao.icone !== "alerta"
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
        source: "qrc:/qt/qml/rustinho/icone/alerta-preto.png"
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
