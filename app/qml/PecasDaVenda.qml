import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: pecas
    property var venda: null
    property bool cobrirValores: false
    readonly property bool compacta: Tema.estreito || width < Tema.medida.janelinhaMaxima
    function valor(t) { return cobrirValores ? Tema.valor(t) : t }
    spacing: Tema.medida.entreCartoes

    SuperficieCartao {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredHeight: Layout.maximumHeight
        Layout.maximumHeight: lista.contentHeight + lista.anchors.topMargin
        CabecalhoLista {
            id: colunas
            visible: !pecas.compacta
            width: parent.width
            colunasDaLista: [
                {titulo: "Peça"},
                {titulo: "Quantidade", largura: 2 * Tema.medida.linhaDupla, direita: true},
                {titulo: "Unitário R$", largura: 2 * Tema.medida.linhaDupla, direita: true},
                {titulo: "Desconto R$", largura: 2 * Tema.medida.linhaDupla, direita: true},
                {titulo: "Total R$", largura: 2 * Tema.medida.linhaDupla, direita: true}
            ]
        }
        ListaBase {
            id: lista
            objectName: "listaDaVenda"
            anchors.fill: parent
            anchors.topMargin: pecas.compacta ? Tema.raioCartao : colunas.height
            model: pecas.venda ? pecas.venda.itens : []
            delegate: LinhaBase {
                id: faixaDaLista
                required property var modelData
                required property int index
                readonly property var p: modelData
                readonly property string quantidade: p.quantidade + " " + p.unidade
                readonly property string desconto: !p.desconto || p.desconto === "0,00" ? "—" : pecas.valor(p.desconto)
                ordemDaLinha: index
                duasLinhas: true
                recebeTrave: !!p.produtoId && p.pecaDisponivel !== false
                nomeDaLinha: [p.descricao, p.codigo, p.marca, quantidade, pecas.valor(p.preco), desconto, pecas.valor(p.total)].filter(x => !!x).join(", ")
                onAbriuLinha: if (recebeTrave) ServicosDaTela.abrir("TelaPeca", {produtoId:p.produtoId})
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Text {
                        text: faixaDaLista.p.descricao
                        textFormat: Text.PlainText
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: Tema.letra.lista.pixelSize
                        color: faixaDaLista.corDoNome
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Text {
                        text: [faixaDaLista.p.codigo, faixaDaLista.p.marca].filter(x => !!x).join(" · ")
                        textFormat: Text.PlainText
                        color: faixaDaLista.corDoApoio
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Text {
                        visible: pecas.compacta
                        text: faixaDaLista.quantidade + " × R$ " + pecas.valor(faixaDaLista.p.preco)
                              + (faixaDaLista.desconto === "—" ? "" : " − R$ " + faixaDaLista.desconto)
                        textFormat: Text.PlainText
                        color: faixaDaLista.corDoApoio
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
                Repeater {
                    model: pecas.compacta ? [] : [faixaDaLista.quantidade, pecas.valor(faixaDaLista.p.preco), faixaDaLista.desconto]
                    delegate: Text {
                        required property string modelData
                        text: modelData
                        textFormat: Text.PlainText
                        color: faixaDaLista.corDoTexto
                        font: Tema.letra.corpo
                        horizontalAlignment: Text.AlignRight
                        wrapMode: Text.Wrap
                        Layout.preferredWidth: 2 * Tema.medida.linhaDupla
                    }
                }
                Text {
                    text: (pecas.compacta ? "R$ " : "") + pecas.valor(faixaDaLista.p.total)
                    textFormat: Text.PlainText
                    color: faixaDaLista.corDoTexto
                    font: Tema.letra.lista
                    horizontalAlignment: Text.AlignRight
                    fontSizeMode: Text.HorizontalFit
                    minimumPixelSize: Tema.letra.apoio.pixelSize
                    Layout.preferredWidth: pecas.compacta ? 3 * Tema.medida.alvo : 2 * Tema.medida.linhaDupla
                }
            }
        }
    }
    RowLayout {
        objectName: "totalDaFicha"
        Layout.fillWidth: true
        Layout.bottomMargin: Tema.medida.margem
        spacing: Tema.e2
        Text {
            text: pecas.venda?.tipo === "orcamento" ? "Total do orçamento" : "Total da venda"
            font: Tema.letra.tituloCartao
            color: Tema.tinta
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Text {
            textFormat: Text.PlainText
            text: "R$ " + pecas.valor(pecas.venda?.total || "")
            font: Tema.letra.numero
            color: Tema.acao
            fontSizeMode: Text.HorizontalFit
            minimumPixelSize: Tema.letra.corpo.pixelSize
            Layout.maximumWidth: pecas.width / 2
        }
    }
    Item { Layout.fillHeight: true; Layout.preferredHeight: 0 }
}
