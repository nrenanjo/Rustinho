import QtQuick
import QtQuick.Layouts
import rustinho

// Um item do carrinho: peça, quantidade, preço, desconto e total.
LinhaBase {
    id: linha
    // A frente e a tira de baixo podem mostrar a mesma linha. Na placa de
    // vídeo, reutilizar o desenho enquanto o conteúdo dela não mudar.
    layer.enabled: GraphicsInfo.api !== GraphicsInfo.Software
    layer.smooth: false
    // Uma borda vertical de um pixel físico evita repetir a última fileira
    // em escalas fracionárias. Manter a largura exata preserva as letras.
    readonly property real escalaDaLinha: Screen.devicePixelRatio
    layer.textureSize: Qt.size(Math.ceil(width * escalaDaLinha), Math.ceil(height * escalaDaLinha) + 2)
    layer.sourceRect: Qt.rect(0, -1 / escalaDaLinha, width, layer.textureSize.height / escalaDaLinha)
    property var item: ({})
    property var entrada: ({})
    property int indice: 0
    property bool atual: false
    // Em dois andares: na janela estreita e onde as colunas não deixariam lugar para o nome da peça.
    property bool estreita: Tema.estreito

    signal mudou(string campo, string valor)
    signal remover()
    signal abrirPeca()
    signal encomendar()

    // Concluir a edição no item de origem antes que a lista recicle a linha.
    ListView.onPooled: {
        lixeira.focus = false
        for (const campo of [quantidade, preco, desconto])
            if (campo.entrada.focus)
                campo.entrada.focus = false
        // A linha que aguarda outro item não faz parte da tela.
        linha.visible = false
    }
    ListView.onReused: linha.visible = true

    ordemDaLinha: indice
    duasLinhas: true
    nomeDaLinha: [indice + 1, item.descricao, item.codigo, item.marca, item.local, estoque.texto,
                  item.quantidade, item.unidade, item.preco, item.desconto, item.total, item.erro].filter(x => !!x).join(", ")
    onAbriuLinha: if (item.produtoId) abrirPeca()

    ColumnLayout {
        id: coluna
        Layout.fillWidth: true
        spacing: Tema.e1

        // Larga: tudo numa linha. Estreita: peça e total em cima; quantidade, preço, desconto e lixeira embaixo.
        GridLayout {
            readonly property bool e: linha.estreita
            // Muito estreita: em três andares, com a lixeira no alto e o total embaixo. Em dois, o desconto não cabia.
            readonly property bool tres: e && linha.width < Tema.medida.janelinhaMaxima / 2
            columns: tres ? 3 : e ? 5 : 7
            columnSpacing: e ? Tema.e2 : Tema.medida.vaoLinha
            rowSpacing: Tema.e1
            Layout.fillWidth: true

            Text {
                visible: !parent.e
                Layout.row: 0
                Layout.column: 0
                text: linha.indice + 1
                textFormat: Text.PlainText
                color: linha.corDoApoio
                font: Tema.letra.apoio
                Layout.preferredWidth: Tema.medida.folgaLinha
            }
            ColumnLayout {
                spacing: 0
                Layout.fillWidth: true
                Layout.preferredWidth: 0
                Layout.row: 0
                Layout.column: parent.e ? 0 : 1
                Layout.columnSpan: parent.tres ? 2 : parent.e ? 3 : 1
                Text {
                    text: linha.item.descricao || ""
                    textFormat: Text.PlainText
                    color: linha.corDoNome
                    font.family: Tema.letra.lista.family
                    font.weight: Font.DemiBold
                    font.pixelSize: Tema.letra.lista.pixelSize
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Flow {
                    spacing: Tema.e1
                    Layout.fillWidth: true
                    Text {
                        width: Math.min(implicitWidth, parent.width)
                        text: [linha.item.codigo, linha.item.marca, linha.item.local ? "local " + linha.item.local : ""].filter(x => !!x).join(" · ")
                        textFormat: Text.PlainText
                        color: linha.corDoApoio
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                    }
                    Chip {
                        id: estoque
                        readonly property bool semNada: (linha.item.estoque || "0") === "0" || (linha.item.estoque || "").startsWith("-")
                        texto: linha.item.servico ? (linha.item.produtoId ? "serviço" : "serviço (mão de obra)")
                              : linha.item.faltaEstoque && semNada ? "sem estoque"
                              : (linha.item.faltaEstoque ? "só " : "") + (linha.item.estoque || "0") + " " + (linha.item.unidade || "") + " no estoque"
                        funcao: linha.item.faltaEstoque ? "erro" : "neutro"
                        width: Math.min(implicitWidth, parent.width)
                    }
                    // Falta no estoque: o cliente pode encomendar.
                    Botao {
                        visible: !!linha.item.faltaEstoque
                        text: linha.item.encomendar ? "Encomendar " + linha.item.falta + " " + (linha.item.unidade || "") : "Encomendar?"
                        icone: linha.item.encomendar ? "check" : ""
                        pequeno: true
                        tipo: "secundario"
                        onClicked: linha.encomendar()
                    }
                }
            }
            Campo {
                id: quantidade
                entrada.Accessible.name: "Quantidade de " + (linha.item.descricao || "")
                texto: linha.entrada.quantidade || ""
                numerico: true
                maximo: 10
                altura: Tema.medida.alvo
                sufixo: linha.item.unidade || ""
                Layout.preferredWidth: parent.e ? Tema.medida.linhaDupla : 2 * Tema.medida.campo
                Layout.row: parent.e ? 1 : 0
                Layout.column: parent.e ? 0 : 2
                onConfirmado: linha.mudou("quantidade", texto)
                onSaiu: if (texto !== (linha.entrada.quantidade || "")) linha.mudou("quantidade", texto)
            }
            Campo {
                id: preco
                entrada.Accessible.name: "Preço de " + (linha.item.descricao || "")
                texto: linha.entrada.preco !== "" && linha.entrada.preco !== undefined ? linha.entrada.preco : (linha.item.preco || "")
                prefixo: "R$"
                numerico: true
                maximo: 14
                altura: Tema.medida.alvo
                Layout.preferredWidth: parent.e ? 2 * Tema.medida.rotuloValor : 2 * Tema.medida.linha
                Layout.row: parent.e ? 1 : 0
                Layout.column: parent.e ? 1 : 3
                onConfirmado: linha.mudou("preco", texto)
                onSaiu: if (texto !== (linha.item.preco || "")) linha.mudou("preco", texto)
            }
            Campo {
                id: desconto
                entrada.Accessible.name: "Desconto de " + (linha.item.descricao || "")
                readonly property string exibido: linha.item.descontoRateado ? linha.item.desconto || "0,00"
                                                                            : linha.entrada.desconto || ""
                texto: exibido
                dica: "R$ ou %"
                numerico: true
                maximo: 10
                altura: Tema.medida.alvo
                Layout.preferredWidth: parent.e ? -1 : 2 * Tema.medida.rotuloValor
                Layout.fillWidth: parent.e
                // Em dois andares, vai por baixo do total até a lixeira; em três, até a borda. O que se digita aparece inteiro.
                Layout.row: parent.e ? 1 : 0
                Layout.column: parent.e ? 2 : 4
                Layout.columnSpan: parent.e && !parent.tres ? 2 : 1
                onEditado: linha.mudou("desconto", texto)
            }
            Text {
                text: "R$ " + (linha.item.total || "0,00")
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font.family: Tema.texto
                font.weight: Font.Bold
                font.pixelSize: Tema.letra.lista.pixelSize
                horizontalAlignment: Text.AlignRight
                Layout.preferredWidth: parent.e ? -1 : 2 * Tema.medida.linha
                fontSizeMode: Text.HorizontalFit
                minimumPixelSize: Tema.letra.apoio.pixelSize
                Layout.alignment: parent.e ? Qt.AlignRight | Qt.AlignTop : Qt.AlignVCenter
                Layout.row: parent.tres ? 2 : 0
                Layout.column: parent.tres ? 0 : parent.e ? 3 : 5
                Layout.columnSpan: parent.tres ? 3 : parent.e ? 2 : 1
            }
            Botao {
                id: lixeira
                tipo: "discreto"
                icone: "lixeira"
                largura: Tema.medida.alvo
                Accessible.name: "Remover " + (linha.item.descricao || "")
                leftPadding: 0
                rightPadding: 0
                Layout.row: parent.e && !parent.tres ? 1 : 0
                Layout.column: parent.tres ? 2 : parent.e ? 4 : 6
                Layout.alignment: parent.tres ? Qt.AlignRight | Qt.AlignTop : Qt.AlignVCenter
                onClicked: linha.remover()
            }
        }
        Text {
            objectName: "reaisDoItem"
            visible: desconto.texto.trim().endsWith("%") && !linha.item.erro
            text: visible ? Tema.sigiloTexto("Desconto de R$ " + (linha.item.desconto || "0,00")) : ""
            textFormat: Text.PlainText
            font.family: Tema.texto
            font.pixelSize: Tema.letra.apoio.pixelSize
            color: linha.corDoTexto
            Layout.alignment: Qt.AlignRight
        }
        Text {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            visible: !!linha.item.erro
            text: linha.item.erro || ""
            textFormat: Text.PlainText
            color: Tema.vermelhoNo(linha.corDoFundo)
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: Tema.letra.apoio.pixelSize
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
            Layout.leftMargin: linha.estreita ? 0 : Tema.medida.alvo
        }
    }
}
