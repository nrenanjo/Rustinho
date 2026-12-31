import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: quadro
    property var conta
    property alias lista: pagamentos
    property alias lugar: pagamentos.lugar
    signal voltar()
    signal imprimir(string id)
    signal estornar(var pagamento)

    spacing: Tema.e3
    RowLayout {
        Layout.fillWidth: true
        IconeCirculo { nome: "pessoa"; tamanho: Tema.medida.botao }
        Titulo {
            text: Tema.sigiloTexto(quadro.conta?.nome)
            font: Tema.letra.tituloCartao
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        LinkAcao { text: "Ver parcelas"; onClicked: quadro.voltar() }
    }
    Nota {
        visible: pagamentos.count === 100
        text: "Mostrando os 100 mais recentes."
        font: Tema.letra.apoio
    }
    SuperficieCartao {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.minimumHeight: Tema.medida.linhaDupla * 3 + Tema.e5
        readonly property int coluna: Tema.medida.linhaDupla * 2
        readonly property int botoes: Tema.medida.linhaDupla * 3
        readonly property bool compacta: width < Tema.medida.janelinhaMaxima
        id: tabela
        CabecalhoLista {
            id: cab
            visible: !tabela.compacta
            width: parent.width
            colunasDaLista: [{titulo:"Recebido em"}, {titulo:"Venda", largura:tabela.coluna},
                {titulo:"Forma", largura:tabela.coluna}, {titulo:"Recebido", largura:tabela.coluna, direita:true},
                {titulo:"Ações", largura:tabela.botoes, direita:true}]
        }
        ListaDaConta {
            id: pagamentos
            objectName: "listaDePagamentos"
            anchors.fill: parent
            anchors.topMargin: cab.visible ? cab.height : Tema.e3
            anchors.bottomMargin: Tema.e3
            model: quadro.conta?.recebimentos || []
            delegate: LinhaBase {
                id: linha
                required property var modelData
                required property int index
                readonly property var item: modelData
                readonly property string recebimento: item.quando || ""
                readonly property string quem: [item.usuario ? "por " + item.usuario : "", item.caixa ? item.caixa + " nº " + item.numero : ""].filter(Boolean).join(" · ")
                readonly property string venda: Tema.sigiloTexto(item.origem || "Recibo nº " + item.numero)
                readonly property string detalhes: Tema.sigiloTexto([item.estornado ? "ESTORNADO: " + item.motivoEstorno : "",
                    item.juros && item.juros !== "0,00" ? "Juros R$ " + item.juros : "",
                    item.desconto && item.desconto !== "0,00" ? "Desconto R$ " + item.desconto : ""].filter(Boolean).join(" · "))
                ordemDaLinha: index
                duasLinhas: true
                nomeDaLinha: [recebimento, quem, venda, item.forma, valor.text, detalhes].join(", ")
                onAbriuLinha: recibo.forceActiveFocus()
                ColumnLayout {
                    spacing: Tema.e1
                    Layout.fillWidth: true
                    GridLayout {
                        columns: tabela.compacta ? 1 : 5
                        columnSpacing: Tema.medida.vaoLinha
                        rowSpacing: Tema.e1
                        Layout.fillWidth: true
                        ColumnLayout {
                            Layout.fillWidth: true
                            Layout.preferredWidth: 0
                            spacing: 0
                            Titulo {
                                text: linha.recebimento
                                font: Tema.letra.lista
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                            Nota {
                                text: Tema.sigiloTexto(linha.quem)
                                font: Tema.letra.apoio
                                wrapMode: Text.Wrap
                                Layout.fillWidth: true
                            }
                        }
                        Repeater {
                            model: [linha.venda, linha.item.forma || ""]
                            Titulo {
                                required property string modelData
                                text: modelData
                                font: Tema.letra.corpo
                                wrapMode: Text.Wrap
                                Layout.fillWidth: tabela.compacta
                                Layout.preferredWidth: tabela.coluna
                            }
                        }
                        Text {
                            id: valor
                            text: Tema.sigiloTexto("R$ " + linha.item.valor)
                            textFormat: Text.PlainText
                            color: linha.corDoTexto
                            font.family: Tema.letra.lista.family
                            font.pixelSize: Tema.letra.lista.pixelSize
                            font.strikeout: !!linha.item.estornado
                            horizontalAlignment: tabela.compacta ? Text.AlignLeft : Text.AlignRight
                            Layout.preferredWidth: tabela.coluna
                        }
                        RowLayout {
                            Layout.preferredWidth: tabela.botoes
                            spacing: Tema.e2
                            Botao {
                                id: recibo
                                tipo: "secundario"
                                text: "Recibo"
                                icone: "impressora"
                                pequeno: true
                                onClicked: quadro.imprimir(linha.item.id)
                            }
                            Botao {
                                // T070: o abatimento de uma devolução se desfaz em Trocas e devoluções
                                visible: !!linha.item.estornavel
                                text: "Estornar"
                                tipo: "perigoSuave"
                                pequeno: true
                                onClicked: quadro.estornar(linha.item)
                            }
                        }
                    }
                    Nota {
                        visible: text !== ""
                        text: linha.detalhes
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }
        }
        EstadoVazio {
            anchors.centerIn: parent
            width: parent.width - 2 * Tema.e5
            visible: pagamentos.count === 0
            texto: "Nenhum pagamento recebido de " + Tema.sigiloTexto(quadro.conta?.nome) + "."
        }
    }
}
