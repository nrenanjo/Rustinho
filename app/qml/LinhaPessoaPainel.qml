import QtQuick
import QtQuick.Layouts
import rustinho

LinhaBase {
    id: linha
    required property var modelData
    required property int index
    required property bool fornecedor
    required property bool verTotal
    required property bool estreito
    required property var colunas
    readonly property string contagem: fornecedor
        ? modelData.notas + (modelData.notas === 1 ? " nota" : " notas") + " · "
          + modelData.pecas + (modelData.pecas === 1 ? " peça" : " peças")
        : modelData.compras + (modelData.compras === 1 ? " compra" : " compras")
    readonly property string total: verTotal ? "R$ " + Tema.valor(modelData.total) : "—"
    readonly property string media: fornecedor ? "" : "R$ " + Tema.valor(modelData.ticket)
    readonly property string deve: modelData.deve ? "R$ " + Tema.valor(modelData.deve) + (modelData.vencido ? " vencido" : "") : ""
    readonly property string parte: fornecedor && modelData.percentual ? Tema.pct(modelData.percentual) + " das compras" : ""
    readonly property string ultima: "última compra " + modelData.ultima
    readonly property string detalhes: [fornecedor && modelData.cidade, contagem, ultima,
        media && "média " + media, deve && "deve " + deve, total, parte].filter(Boolean).join(" · ")
    ordemDaLinha: index
    duasLinhas: true
    nomeDaLinha: modelData.posicao + " " + modelData.nome + ", " + detalhes
    onAbriuLinha: ServicosDaTela.abrir("TelaPessoa", fornecedor
        ? { pessoaId: modelData.fornecedorId, papel: "fornecedor" }
        : { pessoaId: modelData.clienteId, papel: "cliente" })

    component Celula: Text {
        required property int coluna
        visible: !linha.estreito
        textFormat: Text.PlainText
        font: Tema.letra.corpo
        color: linha.corDoTexto
        horizontalAlignment: Text.AlignRight
        wrapMode: Text.Wrap
        Layout.preferredWidth: linha.colunas[coluna]?.largura || 0
    }
    component Barra: Rectangle {
        Layout.fillWidth: true
        height: Tema.e1
        radius: height / 2
        color: Tema.destaqueFim
        Rectangle {
            width: parent.width * linha.modelData.parte
            height: parent.height
            radius: parent.radius
            color: Tema.acao
        }
    }
    ColumnLayout {
        Layout.fillWidth: true
        Layout.preferredWidth: 1
        spacing: Tema.e1
        RowLayout {
            spacing: Tema.e2
            Text {
                textFormat: Text.PlainText
                text: linha.modelData.posicao
                font: Tema.letra.rotulo
                color: linha.corDoApoio
            }
            Text {
                text: linha.modelData.nome
                textFormat: Text.PlainText
                font: linha.letraDoNome
                color: linha.corDoNome
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
        Nota {
            text: linha.estreito ? linha.detalhes : linha.fornecedor
                ? [linha.modelData.cidade, linha.modelData.pecas + (linha.modelData.pecas === 1 ? " peça" : " peças"), linha.ultima].filter(Boolean).join(" · ")
                : linha.ultima
            color: linha.estreito && linha.modelData.vencido ? Tema.tintaNo(linha.corDoFundo, Tema.erro) : linha.corDoApoio
            font: Tema.letra.apoio
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Barra { visible: !linha.fornecedor || linha.estreito }
    }
    Celula { coluna: 1; text: linha.fornecedor ? linha.modelData.notas : linha.modelData.compras }
    Celula { coluna: 2; text: linha.fornecedor ? linha.total : linha.media }
    Celula {
        coluna: 3
        visible: !linha.estreito && !linha.fornecedor
        text: linha.deve || "—"
        color: linha.modelData.vencido ? Tema.tintaNo(linha.corDoFundo, Tema.erro) : linha.corDoTexto
    }
    Celula { coluna: 4; visible: !linha.estreito && !linha.fornecedor; text: linha.total; font: Tema.letra.rotulo }
    ColumnLayout {
        visible: !linha.estreito && linha.fornecedor
        Layout.preferredWidth: linha.colunas[3].largura
        Layout.fillWidth: false
        Layout.maximumWidth: linha.colunas[3].largura
        spacing: Tema.e1
        Nota {
            text: linha.parte
            color: linha.corDoApoio
            font: Tema.letra.apoio
            Layout.alignment: Qt.AlignRight
        }
        Barra {}
    }
}
