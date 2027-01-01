import QtQuick
import QtQuick.Layouts
import rustinho

// A proporção já vem do núcleo, inclusive depois de descontar devoluções.
LinhaBase {
    id: linha
    property var item: ({})
    property bool dinheiro: true
    property color cor: Tema.acao
    property int posicao: 0
    property int indice: 0
    // Valor que não é dinheiro mas também some com o olho fechado (margem).
    property bool sensivel: false
    signal abrir()
    readonly property string valor: dinheiro ? "R$ " + Tema.valor(item.valor)
                                             : sensivel ? Tema.pct(item.valor) : item.valor || ""
    readonly property string detalhe: Tema.sigiloTexto(item.detalhe || "")
    readonly property string parte: Tema.pct(item.percentual)
    readonly property bool estreita: width < Tema.medida.janelinhaLista / 2
    ordemDaLinha: indice
    nomeDaLinha: [posicao || "", item.nome, detalhe, parte, valor].filter(Boolean).join(" · ")
    onAbriuLinha: abrir()
    Layout.fillWidth: true
    implicitHeight: Math.max(Tema.medida.rotuloValor, grade.implicitHeight + Tema.e3)

    Item {
        id: grade
        Layout.fillWidth: true
        readonly property real coluna: (width - 2 * Tema.e3) / 3
        implicitHeight: linha.estreita ? nomes.height + grafico.height + valores.height + 2 * Tema.e1
                                     : Math.max(nomes.height, valores.height)
        Column {
            id: nomes
            width: linha.estreita ? parent.width : grade.coluna
            y: linha.estreita ? 0 : (parent.height - height) / 2
            Text {
                text: (linha.posicao > 0 ? linha.posicao + "   " : "") + (linha.item.nome || "")
                textFormat: Text.PlainText
                font: Tema.letra.corpo
                color: linha.corDoTexto
                wrapMode: Text.Wrap
                width: parent.width
            }
            Nota {
                text: linha.detalhe
                visible: !!text
                font: Tema.letra.apoio
                color: linha.corDoApoio
                wrapMode: Text.Wrap
                width: parent.width
            }
        }
        Rectangle {
            id: grafico
            x: linha.estreita ? 0 : grade.coluna + Tema.e3
            y: linha.estreita ? nomes.height + Tema.e1 : (parent.height - height) / 2
            width: nomes.width
            height: Tema.e3
            color: Tema.destaqueFim
            radius: height / 2
            Rectangle {
                width: parent.width * Math.max(0, Math.min(1, linha.item.parte || 0))
                height: parent.height
                radius: parent.radius
                color: linha.cor
                Behavior on width { NumberAnimation { duration: Tema.duracaoPosicao(260); easing.type: Easing.OutCubic } }
            }
        }
        RowLayout {
            id: valores
            x: parent.width - width
            y: linha.estreita ? grafico.y + grafico.height + Tema.e1 : (parent.height - height) / 2
            width: nomes.width
            spacing: Tema.e2
            Nota {
                text: linha.parte
                visible: !!text
                color: linha.corDoApoio
                font: Tema.letra.apoio
            }
            Text {
                text: linha.valor
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: Tema.letra.rotulo
                horizontalAlignment: Text.AlignRight
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
    }
}
