import QtQuick
import QtQuick.Layouts
import rustinho

// O orçamento e a venda dividem a linha. Só a venda já tem formas de pagamento.
LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false
    // RF-34: o olho cobre a venda na lista do Caixa e na de Trocas. A proposta segue à vista.
    property bool discreto: !orcamento
    signal abrir()

    readonly property bool orcamento: item.tipo === "orcamento"
    readonly property bool apagada: ["cancelada", "cancelado"].includes(item.situacao)
    // Também na janela média do Caixa, em que a lista divide a largura com o resumo.
    readonly property bool estreita: Tema.estreito || width < (orcamento ? Tema.medida.janelinhaMaxima : Tema.medida.janelinha)
    readonly property string data: item.criadoEm ? Qt.formatDateTime(new Date(item.criadoEm), orcamento ? "dd/MM/yyyy" : "dd/MM HH:mm") : ""
    readonly property string situacao: apagada ? (orcamento ? "Cancelado" : "Cancelada")
                                       : !orcamento ? "" : item.situacao === "vendido" ? "Vendido"
                                       : item.vencido ? "Vencido" : item.venceHoje ? "Vence hoje" : "Em aberto"
    readonly property color tinta: apagada ? corDoApoio : corDoTexto
    ordemDaLinha: indice
    duasLinhas: estreita || !orcamento
    nomeDaLinha: [item.numero, cliente.text, data, item.validade, situacao, informacoes.text, total.text].filter(x => !!x).join(", ")
    onAbriuLinha: abrir()

    GridLayout {
        Layout.fillWidth: true
        columns: linha.estreita ? 2 : 6
        columnSpacing: linha.estreita ? Tema.e2 : Tema.medida.vaoLinha
        rowSpacing: Tema.e1
        Text {
            visible: !linha.estreita
            text: linha.item.numero ?? ""
            textFormat: Text.PlainText
            color: linha.tinta
            font: Tema.letra.lista
            wrapMode: Text.Wrap
            Layout.row: 0
            Layout.column: 0
            Layout.preferredWidth: 2 * Tema.medida.alvo
        }
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            Layout.row: 0
            Layout.column: linha.estreita ? 0 : 1
            Text {
                id: cliente
                text: (linha.estreita ? linha.item.numero + " · " : "") + (linha.item.cliente || (linha.orcamento ? "Balcão" : "Consumidor"))
                textFormat: Text.PlainText
                color: linha.tinta
                font: linha.letraDoNome
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Text {
                id: informacoes
                visible: !linha.orcamento
                text: linha.orcamento ? "" : [linha.item.itens + (linha.item.itens === 1 ? " item" : " itens"),
                                               linha.item.caixa, linha.item.vendedor, linha.item.formas].filter(x => !!x).join(" · ")
                textFormat: Text.PlainText
                color: linha.corDoApoio
                font: Tema.letra.apoio
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
        Text {
            text: linha.data + (linha.estreita && linha.item.validade ? " · válido até " + linha.item.validade : "")
            textFormat: Text.PlainText
            color: linha.estreita ? linha.corDoApoio : linha.tinta
            font: linha.estreita ? Tema.letra.apoio : Tema.letra.corpo
            wrapMode: Text.Wrap
            Layout.row: linha.estreita ? 1 : 0
            Layout.column: linha.estreita ? 0 : 2
            Layout.fillWidth: linha.estreita
            Layout.preferredWidth: linha.estreita ? 0 : 2 * Tema.medida.linhaDupla
        }
        Text {
            visible: linha.orcamento && !linha.estreita
            text: linha.item.validade || "—"
            textFormat: Text.PlainText
            color: linha.tinta
            font: Tema.letra.corpo
            Layout.row: 0
            Layout.column: 3
            Layout.preferredWidth: 2 * Tema.medida.linhaDupla
        }
        // A cancelada fica suave. O selo diz o que aconteceu mesmo sem distinguir cores.
        Item {
            visible: linha.situacao !== ""
            implicitHeight: selo.implicitHeight
            Layout.row: linha.estreita ? 1 : 0
            Layout.column: linha.estreita ? 1 : 4
            Layout.preferredWidth: linha.estreita ? selo.implicitWidth : 2 * Tema.medida.linhaDupla
            Layout.alignment: linha.estreita ? Qt.AlignRight : Qt.AlignLeft
            Chip {
                id: selo
                texto: linha.situacao
                funcao: linha.apagada ? "neutro" : linha.item.situacao === "vendido" ? "certo"
                        : linha.item.vencido ? "erro" : linha.item.venceHoje ? "atencao" : "neutro"
            }
        }
        Text {
            id: total
            text: "R$ " + (linha.discreto ? Tema.valor(linha.item.total) : linha.item.total || "—")
            textFormat: Text.PlainText
            color: linha.tinta
            font: Tema.letra.lista
            horizontalAlignment: Text.AlignRight
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Tema.letra.apoio.pixelSize
            Layout.row: 0
            Layout.column: linha.estreita ? 1 : 5
            Layout.preferredWidth: linha.estreita ? 3 * Tema.medida.alvo : 2 * Tema.medida.linhaDupla
            Layout.alignment: Qt.AlignRight
        }
    }
}
