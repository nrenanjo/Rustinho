import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: linhaAtual
    readonly property color color: corDoFundo
    signal abrir()

    readonly property string codigo: (item.codigo || "") + (item.codigoPendente ? " (?)" : "")
    readonly property string documento: Tema.sigilo(item.documento)
    readonly property string telefone: Tema.sigilo(item.telefone)
    readonly property string detalhes: [item.fantasia, item.veiculos,
        item.cliente && item.fornecedor ? "cliente e fornecedor" : ""].filter(Boolean).join(" · ")
    readonly property string espera: item.codigoPendente ? "Este código ainda espera a confirmação deste computador em Duplicatas" : ""
    property real larguraDoCodigo: Tema.medida.folgaLinha * 5
    readonly property bool compacta: Tema.estreito || width < Tema.medida.janelinhaMaxima
    ordemDaLinha: indice
    duasLinhas: true
    nomeDaLinha: [codigo, espera, item.nome, item.ativo === false ? "inativo" : "", detalhes,
                  documento, telefone, item.cidade].filter(Boolean).join(", ")
    onAbriuLinha: abrir()

    component Coluna: Text {
        visible: !linha.compacta
        textFormat: Text.PlainText
        font: Tema.letra.lista
        color: linha.corDoTexto
        elide: Text.ElideRight
        ToolTip.visible: sobre.hovered && (truncated || aviso !== "")
        property string aviso: ""
        ToolTip.text: Tema.dicaSegura(aviso || text)
        HoverHandler { id: sobre }
    }

    Coluna {
        text: linha.codigo
        aviso: linha.espera
        color: linha.item.codigoPendente ? Tema.erro : linha.corDoTexto
        // O código automático só muda no fim: cortar no meio deixa o número à vista.
        elide: Text.ElideMiddle
        Layout.preferredWidth: larguraDoCodigo
    }
    ColumnLayout {
        spacing: Tema.e1
        Layout.fillWidth: true
        Layout.minimumWidth: 0
        Layout.preferredWidth: 0
        RowLayout {
            spacing: Tema.e2
            Layout.fillWidth: true
            Coluna {
                visible: true
                text: (linha.compacta && linha.codigo ? linha.codigo + " · " : "") + (linha.item.nome || "")
                font.family: Tema.texto
                font.pixelSize: Tema.letra.lista.pixelSize
                font.weight: Font.DemiBold
                aviso: linha.nomeDaLinha
                Layout.fillWidth: true
                Layout.minimumWidth: 0
            }
            Text {
                text: "(inativo)"
                textFormat: Text.PlainText
                visible: linha.item.ativo === false
                color: linha.corDoApoio
                font: Tema.letra.rotulo
            }
        }
        Text {
            text: linha.compacta ? [linha.telefone, linha.item.cidade, linha.documento, linha.detalhes].filter(Boolean).join(" · ")
                                 : linha.detalhes
            textFormat: Text.PlainText
            visible: text !== ""
            color: linha.corDoApoio
            font: Tema.letra.apoio
            wrapMode: linha.compacta ? Text.Wrap : Text.NoWrap
            elide: Text.ElideRight
            Layout.fillWidth: true
            Layout.minimumWidth: 0
        }
    }
    Coluna { text: linha.documento; Layout.preferredWidth: Tema.e5 * 10 }
    Coluna { text: linha.telefone; Layout.preferredWidth: Tema.medida.botaoPequeno * 5 }
    Coluna { text: linha.item.cidade || ""; Layout.preferredWidth: Tema.e5 * 9 }
}
