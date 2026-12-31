import QtQuick
import QtQuick.Layouts
import rustinho

// Uma compra na lista.
LinhaBase {
    id: linha
    objectName: "linhaCompra"
    property var item: ({})
    property int indice: 0
    property bool atual: linhaAtual
    property bool temAcaoConferir: false

    signal abrir()
    signal conferir()

    readonly property bool rascunho: item.situacao === "rascunho"
    readonly property bool bloqueada: rascunho && item.autorizacao === "negada"
    readonly property bool aguardandoConferencia: rascunho && item.podeLancar === false && !bloqueada
    readonly property string textoSituacao: {
        switch (item.situacao) {
        case "rascunho":
            if (bloqueada)
                return "Bloqueada"
            if (aguardandoConferencia)
                return "Aguardando conferência"
            return item.pendentes > 0
                   ? item.pendentes + (item.pendentes === 1 ? " item a decidir" : " itens a decidir")
                   : "Pronta para lançar"
        case "lancada": return "Lançada"
        default: return "Estornada"
        }
    }
    readonly property bool compacta: Tema.estreito || width < Tema.medida.janelinhaMaxima
    readonly property string fornecedor: item.fornecedor || "Fornecedor não identificado"
    readonly property string numero: item.numero || "—"
    readonly property string quantidade: item.itens + (item.itens === 1 ? " item" : " itens")
            + (item.pendentes > 0 ? " · " + item.pendentes + " a decidir" : "")
    readonly property string total: "R$ " + Tema.valor(item.total || "0,00")
    readonly property bool estornada: !rascunho && item.situacao !== "lancada"
    ordemDaLinha: indice
    duasLinhas: true
    nomeDaLinha: [item.emissao, "NF " + numero, fornecedor, quantidade, textoSituacao, total].join(", ")
    onAbriuLinha: abrir()

    component Dado: Text {
        textFormat: Text.PlainText
        color: linha.estornada ? linha.corDoApoio : linha.corDoTexto
        font: Tema.letra.lista
        wrapMode: Text.Wrap
    }
    GridLayout {
        columns: linha.compacta ? 1 : 5
        columnSpacing: Tema.medida.vaoLinha
        rowSpacing: Tema.e1
        Layout.fillWidth: true
        Dado {
            visible: !linha.compacta
            text: linha.item.emissao || ""
            Layout.preferredWidth: Tema.medida.folgaLinha * 5
        }
        Dado {
            visible: !linha.compacta
            text: linha.numero
            Layout.preferredWidth: Tema.e5 * 5
        }
        ColumnLayout {
            spacing: Tema.e1
            Layout.fillWidth: true
            Layout.minimumWidth: 0
            Dado {
                text: linha.fornecedor
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
            Dado {
                text: (linha.compacta ? (linha.item.emissao || "") + " · NF " + linha.numero + " · " : "") + linha.quantidade
                color: linha.corDoApoio
                font: Tema.letra.apoio
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
        }
        RowLayout {
            Layout.fillWidth: false
            Layout.preferredWidth: linha.compacta ? -1 : Tema.medida.alvo * 8
            Layout.alignment: Qt.AlignLeft
            spacing: Tema.e2
            Chip {
                texto: linha.textoSituacao
                funcao: linha.bloqueada ? "erro" : linha.estornada ? "neutro"
                      : linha.rascunho && (linha.aguardandoConferencia || linha.item.pendentes > 0) ? "atencao" : "certo"
            }
            Botao {
                visible: linha.aguardandoConferencia && (linha.atual || linha.activeFocus)
                text: "Conferir"
                tipo: "secundario"
                pequeno: true
                onClicked: linha.conferir()
            }
            Item { Layout.fillWidth: true }
        }
        Dado {
            text: linha.total
            horizontalAlignment: Text.AlignRight
            Layout.alignment: Qt.AlignRight
            Layout.preferredWidth: Tema.e5 * 7 + Tema.e3
        }
    }
    // Além do Enter da LinhaBase, o Espaço continua abrindo a compra.
    Keys.onSpacePressed: if (cursorNaLinha) abrir()
}
