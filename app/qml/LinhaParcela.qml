import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Uma parcela do crediário, com a caixa para escolher o que receber.
LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool marcada: false

    signal marcar(bool sim)
    signal cancelar()
    signal abrirVenda()

    readonly property bool fechada: item.situacao === "paga" || item.situacao === "cancelada"
    readonly property var nomes: ({ vencida: "Vencida", hoje: "Vence hoje", aberta: "Em aberto", paga: "Paga", cancelada: "Cancelada" })
    readonly property bool podeTirar: !!item.manual && !fechada && item.pago === "0,00"
    readonly property real colunaValor: Tema.medida.linhaDupla * 2
    readonly property real colunaData: Tema.medida.linha * 3
    readonly property bool estreita: width < colunaValor + colunaData + Tema.medida.linhaDupla * 4
    ordemDaLinha: indice
    nomeDaLinha: [Tema.sigiloTexto(item.descricao), item.parcela, detalhes.text, estreita ? "" : data.text,
                  estreita ? "" : situacao.texto, valor.text, juros.text, marcada ? "escolhida" : ""].filter(Boolean).join(", ")
    interruptorDaLinha: !fechada
    linhaLigada: marcada
    onAbriuLinha: {
        if (!fechada && (abriuPelaTecla || item.manual))
            marcar(!marcada)
        else if (!item.manual)
            abrirVenda()
    }
    // Espaço marca a parcela. Enter consulta a venda, sem mudar a escolha nem tirar uma dívida.
    Keys.onReturnPressed: e => consultar(e)
    Keys.onEnterPressed: e => consultar(e)
    function consultar(e) {
        if (cursorNaLinha && !e.isAutoRepeat && !item.manual && !_lista.linhaTrocouSozinha())
            abrirVenda()
    }

    // As larguras e a altura são contas daqui, e não de um Layout, que só as acerta no quadro seguinte: a linha já nasce com a
    // altura certa. Na lista só existem as linhas à vista, e a que mudasse de altura depois de nascer empurraria as outras.
    implicitHeight: Math.max(Tema.medida.linha, Math.ceil(Math.max(textos.height, valores.height, caixa.height,
                             estreita ? 0 : vencimento.height)) + Tema.e4)
    Item {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Marcar {
            id: caixa
            visible: !linha.fechada
            width: Tema.medida.alvo
            y: textos.y + (titulo.implicitHeight - height) / 2
            checked: linha.marcada
            Accessible.name: linha.nomeDaLinha
            onToggled: linha.marcar(checked)
        }
        Item {
            id: textos
            x: linha.fechada && linha.estreita ? 0 : caixa.width
            y: Math.ceil((linha.height - height) / 2)
            width: Math.max(0, Math.floor((linha.estreita ? valores.x : vencimento.x) - Tema.e2 - x))
            height: Math.ceil(titulo.implicitHeight) + Math.ceil(detalhes.implicitHeight)
            // O número da parcela aparece sempre: quem encurta é a descrição.
            TextoComFim {
                id: titulo
                width: parent.width
                comeco: Tema.sigiloTexto(linha.item.descricao)
                fim: linha.item.parcela || ""
                color: linha.corDoNome
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                maximumLineCount: 2
            }
            // Quando falta largura, a linha quebra em vez de cortar: a data, o que foi pago e o atraso aparecem inteiros.
            TextoEmPedacos {
                id: detalhes
                y: Math.ceil(titulo.implicitHeight)
                width: parent.width
                pedacos: [linha.estreita ? situacao.texto : "", linha.estreita ? "vence " + linha.item.vencimento : "",
                          linha.item.pago !== "0,00" ? Tema.sigiloTexto("pago R$ " + linha.item.pago + " de R$ " + linha.item.valor) : "",
                          linha.item.diasAtraso > 0 ? linha.item.diasAtraso + " dias de atraso" : ""]
                color: linha.item.situacao === "vencida" ? Tema.erro : linha.corDoApoio
                font: Tema.letra.apoio
            }
        }
        Item {
            id: vencimento
            visible: !linha.estreita
            x: valores.x - linha.colunaData - Tema.medida.vaoLinha
            width: linha.colunaData
            height: data.height + situacao.height
            anchors.verticalCenter: parent.verticalCenter
            Text {
                id: data
                text: linha.item.vencimento || ""
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: Tema.letra.corpo
            }
            Chip {
                id: situacao
                y: data.height
                texto: linha.nomes[linha.item.situacao] || ""
                funcao: ({vencida: "erro", hoje: "atencao", paga: "certo"})[linha.item.situacao] || "neutro"
            }
        }
        Item {
            id: valores
            x: linha.width - 2 * linha.folgaDaLinha - width
            y: Math.ceil((linha.height - height) / 2)
            width: Math.max(linha.estreita ? 0 : linha.colunaValor, Math.ceil(valor.implicitWidth),
                            juros.visible ? Math.ceil(juros.implicitWidth) : 0, linha.podeTirar ? tirar.implicitWidth : 0)
            height: Math.ceil(valor.implicitHeight) + (juros.visible ? Math.ceil(juros.implicitHeight) : 0)
                    + (linha.podeTirar ? tirar.implicitHeight : 0)
            Text {
                id: valor
                anchors.right: parent.right
                text: Tema.sigiloTexto("R$ " + (linha.fechada ? linha.item.valor : linha.item.saldo))
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: Tema.letra.lista
            }
            Text {
                id: juros
                anchors.right: parent.right
                y: Math.ceil(valor.implicitHeight)
                visible: !!linha.item.juros && linha.item.juros !== "0,00"
                text: visible ? Tema.sigiloTexto("+ R$ " + linha.item.juros + " juros") : ""
                textFormat: Text.PlainText
                color: Tema.erro
                font: Tema.letra.apoio
            }
            Botao {
                id: tirar
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                visible: linha.podeTirar
                text: "Tirar"
                pequeno: true
                tipo: "discreto"
                onClicked: linha.cancelar()
            }
        }
    }
}
