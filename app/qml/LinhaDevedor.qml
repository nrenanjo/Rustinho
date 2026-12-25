import QtQuick
import QtQuick.Layouts
import rustinho

// Um cliente que deve, na lista da tela Receber.
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false

    signal abrir()

    readonly property bool atrasado: item.vencido !== "0,00"
    readonly property bool par: (indice + 1) % 2 === 0
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property color corBase: Tema.faixa(par)
    readonly property color corTexto: atual ? Tema.tintaAtual : Tema.tintaDaFaixa(par)
    readonly property color corSuave: atual ? Tema.claroSuave(0.78) : Tema.tintaSuaveDaFaixa(par)

    radius: Tema.raio
    color: atual ? Tema.atual : sobre.hovered ? Qt.darker(corBase, 1.04) : corBase
    palette.window: Tema.superficie(color)
    implicitHeight: Math.max(64, conteudoDevedor.implicitHeight + 14)

    RowLayout {
        id: conteudoDevedor
        anchors.fill: parent
        anchors.leftMargin: Tema.estreito ? 12 : 18
        anchors.rightMargin: Tema.estreito ? 12 : 18
        spacing: 12

        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Text {
                text: linha.item.nome
                textFormat: Text.PlainText
                color: linha.corTexto
                font.family: Tema.fonteLinha
                font.weight: Font.Bold
                font.pixelSize: 20
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            // Quando falta largura, a linha quebra em vez de cortar a data ou o telefone.
            TextoEmPedacos {
                pedacos: [linha.item.parcelas + (linha.item.parcelas === 1 ? " parcela" : " parcelas"),
                          (linha.atrasado ? "venceu " : "vence ") + linha.item.proximoVencimento, linha.item.telefone]
                color: linha.corSuave
                font.family: Tema.serifa
                font.italic: true
                font.pixelSize: 13
                maximumLineCount: 3
                Layout.fillWidth: true
            }
        }
        ColumnLayout {
            spacing: 0
            Text {
                text: Tema.sigiloTexto("R$ " + linha.item.emAberto)
                textFormat: Text.PlainText
                color: linha.corTexto
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 17
                Layout.alignment: Qt.AlignRight
            }
            Text {
                visible: linha.atrasado
                text: linha.item.diasAtraso + (linha.item.diasAtraso === 1 ? " dia" : " dias") + " de atraso"
                textFormat: Text.PlainText
                color: linha.atual ? Tema.vermelhoSobre : Tema.vermelhoDaFaixa(linha.par)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 13
                Layout.alignment: Qt.AlignRight
            }
        }
    }

    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
    PressaoLinha { id: pressaoLinha1 }
    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrir() } }
}
