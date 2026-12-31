import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: painel
    property var itens: []
    property bool haMais: false
    property string termo: ""
    property alias lista: resultados
    signal escolher(int indice)
    signal limpar()
    spacing: Tema.e2

    SuperficieCartao {
        Layout.fillWidth: true
        Layout.fillHeight: true
        Layout.preferredHeight: Layout.maximumHeight
        Layout.maximumHeight: resultados.count ? cabecalho.height + resultados.contentHeight + margem : vazio.implicitHeight + 2 * Tema.e6
        readonly property real margem: cabecalho.visible ? 0 : Tema.raioCartao
        CabecalhoLista {
            id: cabecalho
            width: parent.width
            visible: resultados.count > 0 && !Tema.estreito
            height: visible ? implicitHeight : 0
            colunasDaLista: [
                {titulo: "Cód.", largura: 2 * Tema.medida.rotuloValor}, {titulo: "Peça"},
                {titulo: "Local", largura: 2 * Tema.medida.campo},
                {titulo: "Estoque", largura: 2 * Tema.medida.linha, direita: true},
                {titulo: "Revenda", largura: 3 * Tema.medida.alvo, direita: true}
            ]
        }
        ListaBase {
            id: resultados
            objectName: "listaDeResultados"
            footer: FolgaDoFim { objectName: "fimDeListaDeResultados" }
            anchors.fill: parent
            anchors.topMargin: cabecalho.height + parent.margem
            model: painel.itens
            delegate: LinhaBase {
                id: linha
                required property var modelData
                required property int index
                ordemDaLinha: index
                duasLinhas: true
                MarcaLaya {
                    linhaDaMarca: linha
                    visible: !!linha.modelData.sugeridaPeloLaya
                }
                nomeDaLinha: [modelData.codigo, modelData.nome, detalhes.text, modelData.achou, modelData.local,
                              modelData.sugeridaPeloLaya ? "Sugestão do Laya" : "",
                              estoque.text, preco.text, oferta.texto].filter(x => !!x).join(", ")
                onAbriuLinha: painel.escolher(index)
                Text {
                    text: modelData.codigo || ""
                    textFormat: Text.PlainText
                    color: linha.corDoTexto
                    font: Tema.letra.corpo
                    wrapMode: Text.Wrap
                    visible: !Tema.estreito
                    Layout.preferredWidth: cabecalho.colunasDaLista[0].largura
                }
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Layout.preferredWidth: Tema.medida.linha
                    Text {
                        text: modelData.nome || ""
                        textFormat: Text.PlainText
                        color: linha.corDoNome
                        font.family: Tema.letra.lista.family
                        font.pixelSize: Tema.letra.lista.pixelSize
                        font.weight: Font.DemiBold
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: Tema.e1
                        Text {
                            id: detalhes
                            width: Math.min(implicitWidth, parent.width)
                            text: [Tema.estreito ? modelData.codigo : "", Tema.estreito ? modelData.local : "",
                                   modelData.marca, modelData.codigoOriginal, modelData.aplicacoes].filter(x => !!x).join(" · ")
                            textFormat: Text.PlainText
                            font: Tema.letra.apoio
                            color: linha.corDoApoio
                            wrapMode: Text.Wrap
                        }
                        Chip { texto: modelData.achou || ""; width: Math.min(implicitWidth, parent.width) }
                    }
                }
                Text {
                    text: modelData.local || ""
                    textFormat: Text.PlainText
                    color: linha.corDoTexto
                    font: Tema.letra.corpo
                    visible: !Tema.estreito
                    wrapMode: Text.Wrap
                    Layout.preferredWidth: cabecalho.colunasDaLista[2].largura
                }
                GridLayout {
                    Layout.fillWidth: false
                    Layout.preferredWidth: Tema.estreito ? 3 * Tema.medida.alvo : 2 * Tema.medida.linha + Tema.medida.vaoLinha + 3 * Tema.medida.alvo
                    columns: Tema.estreito ? 1 : 2
                    rowSpacing: 0
                    columnSpacing: Tema.medida.vaoLinha
                    Text {
                        id: estoque
                        text: modelData.servico ? "serviço" : [modelData.estoque, modelData.unidade].join(" ")
                        textFormat: Text.PlainText
                        color: modelData.estoqueBaixo ? Tema.vermelhoNo(linha.corDoFundo) : linha.corDoTexto
                        font: Tema.letra.corpo
                        horizontalAlignment: Text.AlignRight
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Layout.preferredWidth: cabecalho.colunasDaLista[3].largura
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: cabecalho.colunasDaLista[4].largura
                        Text {
                            id: preco
                            text: modelData.preco ? "R$ " + modelData.preco : "—"
                            textFormat: Text.PlainText
                            color: linha.corDoTexto
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: Tema.letra.lista.pixelSize
                            fontSizeMode: Text.HorizontalFit
                            minimumPixelSize: Tema.letra.apoio.pixelSize
                            horizontalAlignment: Text.AlignRight
                            Layout.fillWidth: true
                        }
                        Chip { id: oferta; texto: modelData.oferta ? "oferta" : ""; funcao: "certo"; Layout.alignment: Qt.AlignRight }
                    }
                }
            }
        }
        EstadoVazio {
            id: vazio
            anchors.fill: parent
            visible: !resultados.count
            titulo: "Nenhuma peça com “" + painel.termo + "”."
            acao: "Limpar busca"
            comoLink: true
            onAcionado: painel.limpar()
        }
    }
    Linha {
        visible: resultados.count > 0
        Layout.fillWidth: true
        Text {
            visible: painel.haMais || !Tema.estreito
            wrapMode: Text.Wrap
            text: painel.haMais ? "Mostrando as 30 primeiras. Digite mais para afinar."
                                : "Use as setas para escolher. Enter adiciona a peça."
            font: Tema.letra.apoio
            color: Tema.tintaSuave
            Layout.fillWidth: true
        }
        Botao {
            text: "Adicionar ao carrinho"
            icone: "mais"
            enabled: resultados.currentIndex >= 0
            onClicked: painel.escolher(resultados.currentIndex)
        }
    }
    Item { Layout.fillHeight: true; Layout.preferredHeight: 0 }
}
