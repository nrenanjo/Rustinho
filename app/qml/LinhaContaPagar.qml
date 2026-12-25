import QtQuick
import QtQuick.Layouts
import rustinho

// Uma conta a pagar (parcela) na lista do Financeiro.
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0

    signal abrir()
    signal pagar()

    readonly property bool fechada: item.situacao === "paga" || item.situacao === "cancelada"
    readonly property var cores: ({ vencida: Tema.rosa, hoje: Tema.amarelo, aberta: Tema.papel,
                                    paga: Tema.verde, cancelada: Tema.roxo ? Tema.papel : Tema.sombra(0.08) })
    readonly property var nomes: ({ vencida: "Vencida", hoje: "Vence hoje", aberta: "Em aberto", paga: "Paga", cancelada: "Tirada" })

    radius: Tema.raio
    color: sobre.hovered ? Qt.darker(corBase, 1.04) : corBase
    palette.window: Tema.superficie(color)
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property bool par: (indice + 1) % 2 === 0
    readonly property color corBase: Tema.faixa(par)
    implicitHeight: Math.max(64, conteudoConta.implicitHeight + 14)

    RowLayout {
        id: conteudoConta
        anchors.fill: parent
        anchors.leftMargin: Tema.estreito ? 12 : 18
        anchors.rightMargin: 14
        spacing: 14

        ColumnLayout {
            visible: !Tema.estreito
            spacing: 0
            Layout.preferredWidth: 96
            Text {
                text: linha.item.vencimento || ""
                textFormat: Text.PlainText
                color: linha.item.situacao === "vencida" ? Tema.vermelhoDaFaixa(linha.par) : Tema.tintaDaFaixa(linha.par)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 15
            }
            Text {
                text: linha.item.diasAtraso > 0 ? linha.item.diasAtraso + (linha.item.diasAtraso === 1 ? " dia" : " dias") + " atrasada" : (linha.item.parcela !== "1/1" ? "parcela " + linha.item.parcela : "")
                textFormat: Text.PlainText
                visible: text !== ""
                color: linha.item.diasAtraso > 0 ? Tema.vermelhoDaFaixa(linha.par) : Tema.tintaSuaveDaFaixa(linha.par)
                font.family: Tema.texto
                font.pixelSize: 12
            }
        }

        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Text {
                text: linha.item.descricao || ""
                textFormat: Text.PlainText
                color: Tema.tintaDaFaixa(linha.par)
                font.family: Tema.fonteLinha
                font.weight: Font.Bold
                font.pixelSize: 20
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            // Quando falta largura, a linha quebra em vez de cortar a data.
            TextoEmPedacos {
                pedacos: [Tema.estreito ? "vence " + (linha.item.vencimento || "") + (linha.item.diasAtraso > 0 ? " (" + linha.item.diasAtraso + (linha.item.diasAtraso === 1 ? " dia" : " dias") + " atrasada)" : "") : "",
                          linha.item.fornecedor && linha.item.descricao.indexOf(linha.item.fornecedor) < 0 ? linha.item.fornecedor : "",
                          linha.item.categoria, linha.item.documento]
                visible: text !== ""
                // Sem nada para mostrar, o Layout não lhe dá largura, e ela seguia o texto, que depende dela: quando a janela
                // estreitava e o vencimento vinha para cá, um esperava pelo outro.
                width: 300
                color: Tema.estreito && linha.item.situacao === "vencida" ? Tema.vermelhoDaFaixa(linha.par) : Tema.tintaSuaveDaFaixa(linha.par)
                font.family: Tema.serifa
                font.italic: true
                font.pixelSize: 13
                maximumLineCount: 3
                Layout.fillWidth: true
            }
        }

        Chip {
            visible: !Tema.estreito && texto !== ""
            texto: linha.nomes[linha.item.situacao] || ""
            color: linha.cores[linha.item.situacao] || Tema.papel
            corTexto: linha.item.situacao === "vencida" ? Tema.vermelho : Tema.tinta
        }

        ColumnLayout {
            spacing: 0
            Layout.preferredWidth: Tema.estreito ? -1 : 120
            Text {
                text: "R$ " + (linha.fechada ? linha.item.valor : linha.item.saldo)
                textFormat: Text.PlainText
                color: Tema.tintaDaFaixa(linha.par)
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 17
                Layout.alignment: Qt.AlignRight
            }
            Text {
                visible: !linha.fechada && linha.item.pago !== "0,00"
                text: "de R$ " + linha.item.valor
                textFormat: Text.PlainText
                color: Tema.tintaSuaveDaFaixa(linha.par)
                font.family: Tema.texto
                font.pixelSize: 12
                Layout.alignment: Qt.AlignRight
            }
        }

        Item {
            Layout.preferredWidth: Math.max(pagar.implicitWidth, Tema.estreito ? 64 : 84)
            implicitHeight: 36
            Botao {
                id: pagar
                anchors.fill: parent
                visible: !linha.fechada
                text: "Pagar"
                tipo: "secundario"
                onClicked: linha.pagar()
            }
        }
    }

    HoverHandler { id: sobre; cursorShape: Qt.PointingHandCursor }
    PressaoLinha { id: pressaoLinha1 }
    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrir() } }
}
