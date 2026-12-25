import QtQuick
import rustinho

// Um pagamento já recebido, embaixo das parcelas da conta do cliente.
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0

    signal recibo()
    signal estornar()

    // Faltando largura, o que foi pago fica em cima, inteiro, e o valor e os botões embaixo.
    readonly property bool estreita: Tema.estreito || width < 480

    radius: Tema.raioCampo
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property bool par: (indice + 1) % 2 === 0
    color: Tema.faixa(par)
    palette.window: Tema.superficie(color)
    // As larguras e a altura são contas daqui, e não de um Layout: a linha já nasce com a altura certa (como a LinhaParcela).
    implicitHeight: estreita ? Math.ceil(dados.implicitHeight) + 8 + acoes.height + 14 : Math.max(46, Math.ceil(dados.implicitHeight) + 14)

    // A data, a forma e o caixa aparecem inteiros, e o motivo do estorno também: quando falta largura, a linha quebra.
    TextoEmPedacos {
        id: dados
        x: 14
        y: linha.estreita ? 8 : Math.round((linha.height - height) / 2)
        width: Math.max(0, (linha.estreita ? linha.width - 14 : acoes.x - 12) - x)
        pedacos: [linha.item.quando || "", linha.item.forma || "", linha.item.caixa ? linha.item.caixa + " nº " + linha.item.numero : "",
                  linha.item.estornado ? "ESTORNADO: " + linha.item.motivoEstorno : ""]
        color: Tema.tintaSuaveDaFaixa(linha.par)
        font.family: Tema.texto
        font.pixelSize: 13
    }
    Row {
        id: acoes
        x: linha.estreita ? 14 : linha.width - 10 - width
        y: linha.estreita ? linha.height - 6 - height : Math.round((linha.height - height) / 2)
        height: 32
        spacing: 12
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: Tema.sigiloTexto("R$ " + linha.item.valor)
            textFormat: Text.PlainText
            color: Tema.tintaDaFaixa(linha.par)
            font.family: Tema.texto
            font.weight: Font.Bold
            font.pixelSize: 15
            font.strikeout: !!linha.item.estornado
        }
        Botao {
            anchors.verticalCenter: parent.verticalCenter
            text: "Recibo"
            tipo: "discreto"
            altura: 32
            onClicked: linha.recibo()
        }
        Botao {
            // T070: o abatimento de uma devolução se desfaz em Trocas e devoluções
            visible: !!linha.item.estornavel
            anchors.verticalCenter: parent.verticalCenter
            text: "Estornar"
            tipo: "discreto"
            altura: 32
            onClicked: linha.estornar()
        }
    }
}
