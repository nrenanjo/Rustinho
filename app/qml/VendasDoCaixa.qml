import QtQuick
import QtQuick.Layouts
import QtQuick.Controls.Basic
import rustinho

SuperficieCartao {
    id: quadro
    property alias lista: vendas
    property var registros: []
    property bool varios: false
    property bool paraTroca: false
    property string vazio: "Nenhuma venda neste caixa ainda."
    property string orientacao: ""
    signal escolheu(var venda)
    readonly property bool compacta: width < Tema.medida.janelinhaMaxima
    readonly property int numero: Tema.medida.linha * 2
    readonly property int hora: Tema.medida.linhaDupla * 2
    readonly property int forma: Tema.medida.linha * 4
    readonly property int total: Tema.medida.linhaDupla * 2
    function dataDaVenda(iso) {
        const d = new Date(iso)
        if (isNaN(d)) return iso || ""
        return Qt.formatDateTime(d, paraTroca ? "dd/MM/yyyy" : d.toDateString() === new Date().toDateString() ? "HH:mm" : "dd/MM HH:mm")
    }
    CabecalhoLista {
        id: cab
        visible: !quadro.compacta
        width: parent.width
        colunasDaLista: [{titulo:"Venda", largura:quadro.numero}, {titulo:quadro.paraTroca ? "Data" : "Hora", largura:quadro.hora},
            {titulo:"Cliente"}, {titulo:quadro.paraTroca ? "Caixa" : "Pagamento", largura:quadro.forma},
            {titulo:"Total", largura:quadro.total, direita:true}]
    }
    ListaBase {
        id: vendas
        objectName: quadro.paraTroca ? "listaDeVendasDaTroca" : "vendasDoCaixa"
        anchors.fill: parent
        anchors.topMargin: cab.visible ? cab.height : Tema.e3
        anchors.bottomMargin: Tema.e3
        footer: null // o quadro acompanha as linhas e já tem a folga dele: com outra dentro, a lista que cabe inteira rolava
        model: quadro.registros
        delegate: LinhaBase {
            id: linha
            required property int index
            required property var modelData
            readonly property var v: modelData
            readonly property bool cancelada: v.situacao === "cancelada"
            readonly property string responsavel: [v.vendedor ? "por " + v.vendedor : "", quadro.paraTroca ? "" : v.caixa].filter(Boolean).join(" · ")
            readonly property string pagamento: (v.formas || "").split(" + ").join(" e ")
            ordemDaLinha: index
            nomeDaLinha: Tema.sigiloTexto(["Venda " + v.numero, instante.text, cliente.text, responsavel, pagamento,
                          quadro.paraTroca ? v.caixa : "", valor.text, v.itens + " itens", cancelada ? "Cancelada" : ""].filter(Boolean).join(", "))
            signal abrir()
            onAbriuLinha: abrir()
            onAbrir: quadro.escolheu(v)
            HoverHandler { id: sobreVenda }
            ToolTip.visible: sobreVenda.hovered && !Tema.celular
            ToolTip.delay: 600
            ToolTip.text: Tema.dicaSegura(Tema.sigiloTexto([v.itens + (v.itens === 1 ? " item" : " itens"), responsavel,
                quadro.paraTroca ? Qt.formatDateTime(new Date(v.criadoEm), "HH:mm") : ""].filter(Boolean).join(" · ")))
            GridLayout {
                Layout.fillWidth: true
                columns: quadro.compacta ? 1 : 5
                columnSpacing: Tema.medida.vaoLinha
                rowSpacing: Tema.e1
                ColumnLayout {
                    Layout.preferredWidth: quadro.numero
                    spacing: Tema.e1
                    Titulo {
                        text: (quadro.compacta ? "Venda " : "") + linha.v.numero
                        font: Tema.letra.lista
                        color: linha.cancelada ? linha.corDoApoio : linha.corDoNome
                    }
                    Chip { visible: linha.cancelada; texto: "Cancelada" }
                }
                Titulo {
                    id: instante
                    text: quadro.dataDaVenda(linha.v.criadoEm)
                    font: Tema.letra.lista
                    Layout.preferredWidth: quadro.hora
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    spacing: Tema.e1
                    Titulo {
                        id: cliente
                        text: Tema.sigiloTexto(linha.v.cliente || "Consumidor")
                        font: Tema.letra.lista
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Nota {
                        text: Tema.sigiloTexto([quadro.varios ? linha.responsavel : "", quadro.paraTroca ? linha.pagamento : ""].filter(Boolean).join(" · "))
                        visible: text !== ""
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
                Titulo {
                    text: Tema.sigiloTexto(quadro.paraTroca ? linha.v.caixa || "" : linha.pagamento)
                    font: Tema.letra.lista
                    wrapMode: Text.Wrap
                    Layout.preferredWidth: quadro.forma
                    Layout.fillWidth: quadro.compacta
                }
                Titulo {
                    id: valor
                    text: "R$ " + Tema.valor(linha.v.total)
                    font.family: Tema.texto
                    font.pixelSize: Tema.letra.lista.pixelSize
                    font.strikeout: linha.cancelada
                    color: linha.cancelada ? linha.corDoApoio : linha.corDoTexto
                    horizontalAlignment: quadro.compacta ? Text.AlignLeft : Text.AlignRight
                    wrapMode: Text.Wrap
                    Layout.preferredWidth: quadro.total
                }
            }
        }
    }
    EstadoVazio {
        visible: vendas.count === 0
        anchors.centerIn: parent
        width: parent.width - 2 * Tema.e4
        titulo: quadro.vazio
        texto: quadro.orientacao
    }
}
