import QtQuick
import QtQuick.Layouts
import rustinho

// Uma peça na lista de resultados (faixas alternadas, como no livro).
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false

    signal abrir()

    readonly property bool par: (indice + 1) % 2 === 0
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property color corBase: Tema.faixa(par)
    readonly property color corTexto: atual ? Tema.tintaAtual : Tema.tintaDaFaixa(par)
    readonly property color corSuave: atual ? Tema.claroSuave(0.78) : Tema.tintaSuaveDaFaixa(par)

    // Código do fornecedor como identificação principal da primeira coluna (dev.3.2):
    // quando não houver código de fornecedor associado, exibe um traço ("—"), nunca o código interno.
    readonly property string codigoFornecedorExibido: (linha.item && linha.item.codigoFornecedor) ? linha.item.codigoFornecedor : "—"

    // Texto do balão de identificação (Seção 5.2):
    // Quando a busca encontra a peça por código de fornecedor, formata:
    // "Fornecedor · CÓDIGO · NOME DO FORNECEDOR"
    // Mantém os demais rótulos inalterados ("Cód. barras", "Cód. original", "Cód. antigo", "Similar").
    readonly property string textoAchou: {
        if (!linha.item || !linha.item.achou)
            return ""
        if (linha.item.achou.indexOf("Fornecedor") === 0) {
            const cod = linha.item.codigoAchado || linha.item.codigoFornecedor || ""
            const forn = linha.item.fornecedorNome || ""
            if (cod !== "" && forn !== "")
                return "Fornecedor · " + cod + " · " + forn
            if (cod !== "")
                return "Fornecedor · " + cod
        }
        return linha.item.achou
    }

    // 024 T071: o nome da peça nunca é cortado. Ele tem o lugar primeiro, e os balões só ficam ao lado quando cabem. Com
    // pouca largura (a janelinha "Qual é a peça?"), a coluna dele não chega: ele fica por cima das outras, na linha toda.
    readonly property bool nomeEmCima: width < 900

    radius: Tema.raio
    color: atual ? Tema.atual : sobre.hovered ? Qt.darker(corBase, 1.04) : corBase
    palette.window: Tema.superficie(color)
    implicitHeight: Tema.estreito ? compacto.implicitHeight + 20 : Math.max(64, conteudo.implicitHeight + 22)

    // Celular: nome e preço em cima; código do fornecedor, local e estoque embaixo.
    ColumnLayout {
        id: compacto
        visible: Tema.estreito
        x: 14
        width: parent.width - 28
        anchors.verticalCenter: parent.verticalCenter
        spacing: 2
        RowLayout {
            spacing: 10
            Layout.fillWidth: true
            Text {
                text: (linha.item.nome || "") + (linha.item.ativo ? "" : "  (inativa)")
                textFormat: Text.PlainText
                color: linha.corTexto
                font.family: Tema.fonteLinha
                font.weight: Font.Bold
                font.pixelSize: 20
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            Text {
                text: (linha.item.oferta ? "oferta  " : "") + (linha.item.preco ? "R$ " + linha.item.preco : "—")
                textFormat: Text.PlainText
                color: linha.corTexto
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: 17
                Layout.alignment: Qt.AlignTop
            }
        }
        Text {
            text: [linha.item.marca, linha.item.codigoOriginal, linha.item.aplicacoes].filter(x => !!x).join("  ·  ")
            textFormat: Text.PlainText
            visible: text !== ""
            color: linha.corSuave
            font.family: Tema.serifa
            font.italic: true
            font.pixelSize: 13
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
        // Os balões ficam numa linha só deles: ao lado do código do fornecedor, tomavam o lugar dele.
        GridLayout {
            visible: achouC.texto !== "" || naoGtinC.texto !== ""
            Layout.topMargin: 2
            columns: achouC.implicitWidth + naoGtinC.implicitWidth + columnSpacing <= compacto.width ? 2 : 1
            columnSpacing: 8
            rowSpacing: 4
            Balao {
                id: achouC
                larguraMaxima: compacto.width
                texto: linha.textoAchou
                escuro: linha.atual
            }
            Balao {
                id: naoGtinC
                objectName: "naoGtinLinha"
                texto: linha.item.naoGtin ? "Cód.não-GTIN" : ""
                verde: true
            }
        }
        RowLayout {
            spacing: 8
            Layout.fillWidth: true
            Text {
                text: ["Cód. forn.: " + linha.codigoFornecedorExibido, linha.item.local].filter(x => !!x).join("  ·  ")
                textFormat: Text.PlainText
                color: linha.corSuave
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 13
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
            Rectangle {
                implicitWidth: estoqueC.implicitWidth + 16
                implicitHeight: estoqueC.implicitHeight + 6
                radius: height / 2
                color: linha.item.estoqueBaixo && !linha.atual ? Tema.rosa : "transparent"
                Text {
                    id: estoqueC
                    anchors.centerIn: parent
                    text: linha.item.servico ? "serviço" : (linha.item.estoque || "0") + " " + (linha.item.unidade || "")
                    textFormat: Text.PlainText
                    color: linha.item.estoqueBaixo ? (linha.atual ? Tema.vermelhoSobre : Tema.vermelho) : linha.corTexto
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: 14
                }
            }
        }
    }

    GridLayout {
        id: conteudo
        visible: !Tema.estreito
        x: 18
        width: parent.width - 38
        anchors.verticalCenter: parent.verticalCenter
        columns: 5
        columnSpacing: 18
        rowSpacing: 0
        // Com o nome em cima, as colunas ficam só na linha de baixo; senão, ao lado das duas.
        readonly property int comeco: linha.nomeEmCima ? 1 : 0
        readonly property int linhas: linha.nomeEmCima ? 1 : 2

        // Coluna 1: CÓD. FORNECEDOR em uma única linha, largura 84 px (idêntico à dev.2)
        Text {
            Layout.row: conteudo.comeco
            Layout.rowSpan: conteudo.linhas
            Layout.column: 0
            text: linha.codigoFornecedorExibido
            textFormat: Text.PlainText
            color: linha.corSuave
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 15
            elide: Text.ElideRight
            Layout.preferredWidth: 84
        }

        // Coluna 2: Descrição da Peça e Balão de Identificação
        Item {
            id: nomeEBaloes
            readonly property real baloes: (achou.visible ? achou.implicitWidth + 10 : 0)
                                           + (naoGtin.visible ? naoGtin.implicitWidth + 10 : 0)
            readonly property bool embaixo: baloes > 0 && nomePeca.implicitWidth + baloes > width
            readonly property bool umSobOutro: achou.visible && naoGtin.visible && baloes - 10 > width
            readonly property real baloesX: embaixo ? 0 : nomePeca.width + 10
            readonly property real baloesY: embaixo ? nomePeca.height + 2 : Math.round((nomePeca.height - achou.height) / 2)
            Layout.row: 0
            Layout.column: linha.nomeEmCima ? 0 : 1
            Layout.columnSpan: linha.nomeEmCima ? 5 : 1
            Layout.fillWidth: true
            implicitHeight: embaixo ? (umSobOutro ? naoGtin.y : baloesY) + achou.height : Math.max(nomePeca.implicitHeight, achou.implicitHeight)
            Text {
                id: nomePeca
                objectName: "nomePeca"
                width: Math.min(implicitWidth, parent.width)
                text: (linha.item.nome || "") + (linha.item.ativo ? "" : "  (inativa)")
                textFormat: Text.PlainText
                color: linha.corTexto
                font.family: Tema.fonteLinha
                font.weight: Font.Bold
                font.pixelSize: 22
                wrapMode: Text.Wrap
            }
            Balao {
                id: achou
                x: parent.baloesX
                y: parent.baloesY
                larguraMaxima: parent.width
                texto: linha.textoAchou
                escuro: linha.atual
            }
            // T087: o código de barras guardado não é GTIN.
            Balao {
                id: naoGtin
                objectName: "naoGtinLinha"
                x: parent.baloesX + (achou.visible && !parent.umSobOutro ? achou.width + 10 : 0)
                y: parent.baloesY + (parent.umSobOutro ? achou.height + 4 : 0)
                texto: linha.item.naoGtin ? "Cód.não-GTIN" : ""
                verde: true
            }
        }
        Text {
            text: [linha.item.marca, linha.item.codigoOriginal, linha.item.aplicacoes].filter(x => !!x).join("  ·  ")
            textFormat: Text.PlainText
            visible: text !== ""
            // Com o nome em cima, a coluna é estreita: até duas linhas.
            wrapMode: linha.nomeEmCima ? Text.Wrap : Text.NoWrap
            maximumLineCount: linha.nomeEmCima ? 2 : 1
            color: linha.corSuave
            font.family: Tema.serifa
            font.italic: true
            font.pixelSize: 14
            elide: Text.ElideRight
            Layout.row: 1
            Layout.column: 1
            Layout.topMargin: 1
            Layout.fillWidth: true
        }

        Text {
            Layout.row: conteudo.comeco
            Layout.rowSpan: conteudo.linhas
            Layout.column: 2
            text: linha.item.local || ""
            textFormat: Text.PlainText
            color: linha.corSuave
            font.family: Tema.texto
            font.pixelSize: 15
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignLeft
            Layout.preferredWidth: 90
        }

        Item {
            Layout.row: conteudo.comeco
            Layout.rowSpan: conteudo.linhas
            Layout.column: 3
            Layout.preferredWidth: 104
            implicitHeight: estoque.implicitHeight + 8
            Rectangle {
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                width: estoque.implicitWidth + 16
                height: estoque.implicitHeight + 6
                radius: height / 2
                color: linha.item.estoqueBaixo && !linha.atual ? Tema.rosa : "transparent"
                Text {
                    id: estoque
                    anchors.centerIn: parent
                    text: linha.item.servico ? "serviço" : (linha.item.estoque || "0") + " " + (linha.item.unidade || "")
                    textFormat: Text.PlainText
                    color: linha.item.estoqueBaixo ? (linha.atual ? Tema.vermelhoSobre : Tema.vermelho) : linha.corTexto
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: 15
                }
            }
        }

        Text {
            Layout.row: conteudo.comeco
            Layout.rowSpan: conteudo.linhas
            Layout.column: 4
            text: (linha.item.oferta ? "oferta  " : "") + (linha.item.preco ? "R$ " + linha.item.preco : "—")
            textFormat: Text.PlainText
            color: linha.corTexto
            font.family: Tema.texto
            font.weight: Font.Bold
            font.pixelSize: 19
            horizontalAlignment: Text.AlignRight
            // O preço alto em oferta alarga a coluna; não passa por cima do estoque.
            Layout.preferredWidth: Math.max(128, implicitWidth)
        }
    }

    HoverHandler {
        id: sobre
        cursorShape: Qt.PointingHandCursor
    }
    PressaoLinha { id: pressaoLinha1 }
    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrir() } }
}
