import QtQuick
import QtQuick.Controls.Basic
import rustinho

// Uma parcela do crediário, com a caixa para escolher o que receber.
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool marcada: false

    // Também na janela média do Receber, em que a conta divide a largura com os clientes.
    readonly property bool estreita: Tema.estreito || width < 480

    signal marcar(bool sim)
    signal cancelar()
    signal abrirVenda()

    readonly property bool fechada: item.situacao === "paga" || item.situacao === "cancelada"
    // No roxo, o selo neutro é claro nas duas faixas (texto escuro).
    readonly property var cores: ({ vencida: Tema.rosa, hoje: Tema.amarelo, aberta: Tema.roxo ? Tema.papel : Tema.vela(0.55),
                                    paga: Tema.verde, cancelada: Tema.roxo ? Tema.papel : Tema.sombra(0.08) })
    readonly property var nomes: ({ vencida: "Vencida", hoje: "Vence hoje", aberta: "Em aberto", paga: "Paga", cancelada: "Cancelada" })

    radius: Tema.raioCampo
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property bool par: (indice + 1) % 2 === 0
    color: Tema.faixa(par)
    palette.window: Tema.superficie(color)
    // As larguras e a altura são contas daqui, e não de um Layout, que só as acerta no quadro seguinte: a linha já nasce com a
    // altura certa. Na lista só existem as linhas à vista, e a que mudasse de altura depois de nascer empurraria as outras.
    implicitHeight: Math.max(58, Math.ceil(Math.max(textos.height, valores.height, 40)) + 16)
    readonly property bool podeTirar: !!item.manual && !fechada && item.pago === "0,00"
    readonly property real fimDosTextos: situacao.visible ? situacao.x : valores.x

    Marcar {
        id: caixa
        visible: !linha.fechada
        x: 12
        width: 30
        anchors.verticalCenter: parent.verticalCenter
        checked: linha.marcada
        onToggled: linha.marcar(checked)
    }

    Item {
        id: textos
        x: 54
        y: Math.ceil((linha.height - height) / 2)
        width: Math.max(0, Math.floor(linha.fimDosTextos - 12 - x))
        height: Math.ceil(titulo.implicitHeight) + Math.ceil(detalhes.implicitHeight)
        // O número da parcela aparece sempre: quem encurta é a descrição.
        TextoComFim {
            id: titulo
            width: parent.width
            comeco: linha.item.descricao || ""
            fim: linha.item.parcela || ""
            color: Tema.tintaDaFaixa(linha.par)
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 15
            wrapMode: linha.estreita ? Text.Wrap : Text.NoWrap
            maximumLineCount: 2
            PressaoLinha { id: pressaoLinha1 }
            TapHandler {
                enabled: !linha.item.manual
                onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrirVenda() }
            }
            HoverHandler { cursorShape: linha.item.manual ? Qt.ArrowCursor : Qt.PointingHandCursor }
        }
        // Quando falta largura, a linha quebra em vez de cortar: a data, o que foi pago e o atraso aparecem inteiros.
        TextoEmPedacos {
            id: detalhes
            y: Math.ceil(titulo.implicitHeight)
            width: parent.width
            pedacos: [linha.estreita ? (linha.nomes[linha.item.situacao] || "") : "", "vence " + linha.item.vencimento,
                      linha.item.pago !== "0,00" ? Tema.sigiloTexto("pago R$ " + linha.item.pago + " de R$ " + linha.item.valor) : "",
                      linha.item.diasAtraso > 0 ? linha.item.diasAtraso + " dias de atraso" : ""]
            color: linha.item.situacao === "vencida" ? Tema.vermelhoDaFaixa(linha.par) : Tema.tintaSuaveDaFaixa(linha.par)
            font.family: Tema.texto
            font.pixelSize: 13
        }
    }
    Rectangle {
        id: situacao
        visible: !linha.estreita
        x: valores.x - 12 - width
        anchors.verticalCenter: parent.verticalCenter
        width: Math.ceil(chip.implicitWidth + 18)
        height: Math.ceil(chip.implicitHeight + 6)
        radius: height / 2
        color: linha.cores[linha.item.situacao] || Tema.papel
        Text {
            id: chip
            anchors.centerIn: parent
            text: linha.nomes[linha.item.situacao] || ""
            textFormat: Text.PlainText
            color: linha.item.situacao === "vencida" ? Tema.vermelho : Tema.tinta
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 12
        }
    }
    Item {
        id: valores
        x: linha.width - 14 - (lugarDoTirar.visible ? lugarDoTirar.width + 12 : 0) - width
        y: Math.ceil((linha.height - height) / 2)
        width: Math.max(linha.estreita ? 0 : 110, Math.ceil(valor.implicitWidth), juros.visible ? Math.ceil(juros.implicitWidth) : 0)
        height: Math.ceil(valor.implicitHeight) + (juros.visible ? Math.ceil(juros.implicitHeight) : 0)
        Text {
            id: valor
            anchors.right: parent.right
            text: Tema.sigiloTexto("R$ " + (linha.fechada ? linha.item.valor : linha.item.saldo))
            textFormat: Text.PlainText
            color: Tema.tintaDaFaixa(linha.par)
            font.family: Tema.texto
            font.weight: Font.Bold
            font.pixelSize: 16
        }
        Text {
            id: juros
            anchors.right: parent.right
            y: Math.ceil(valor.implicitHeight)
            visible: linha.item.juros !== ""
            text: Tema.sigiloTexto("+ R$ " + linha.item.juros + " juros")
            textFormat: Text.PlainText
            color: Tema.vermelhoDaFaixa(linha.par)
            font.family: Tema.texto
            font.pixelSize: 12
        }
    }
    Item {
        id: lugarDoTirar
        visible: !linha.estreita || linha.podeTirar
        x: linha.width - 14 - width
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(Math.ceil(tirar.implicitWidth), linha.estreita ? 50 : 64)
        height: 32
        Botao {
            id: tirar
            anchors.fill: parent
            visible: linha.podeTirar
            text: "Tirar"
            tipo: "discreto"
            onClicked: linha.cancelar()
        }
    }
}
