import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Nota de compra emitida para outro CNPJ (0.9.17). Ela não entra como compra
// (regra de sempre) e nada foi gravado: aqui aparecem os dois documentos
// para comparar. "Conferir nota" mostra a nota, só para ler; "Descartar nota"
// tira a nota desta importação. Fechar não muda nada: a nota fica nas "Notas
// de outro CNPJ", em Compras. Nada aqui muda o cadastro da loja.
ConteudoDoAviso {
    id: comparacao
    property var conflito: null
    property bool conferindo: false
    property bool descartando: false
    // Um cartão embaixo do outro, conforme a largura que ele tem, e não a da janela.
    readonly property bool estreita: width < 560
    readonly property int folga: estreita ? Tema.e4 : Tema.e3
    signal descartar(var conflito)

    function mostrar(c) {
        conflito = c
        conferindo = false
        descartando = false
    }

    titulo: "CNPJ da nota é diferente"
    botoes: [{ nome: conferindo ? "Esconder os itens" : "Conferir nota", tipo: "principal", fica: true,
               fazer: () => comparacao.conferindo = !comparacao.conferindo },
             { nome: "Descartar nota", tipo: "perigoSuave", fazer: () => {
                 if (comparacao.descartando || !comparacao.conflito)
                     return
                 comparacao.descartando = true
                 comparacao.descartar(comparacao.conflito)
             } }]
    spacing: 12

    // 023: numa frase só, sem cartão de aviso (024/04 §3.7): é o assunto da janelinha.
    Text {
        objectName: "faixaConflitoCnpj"
        text: "O destinatário " + (comparacao.conflito && comparacao.conflito.numero
                                   ? "da nota " + comparacao.conflito.numero : "desta nota")
              + " não é a loja. A nota não foi importada e o CNPJ da loja não muda."
        textFormat: Text.PlainText
        wrapMode: Text.Wrap
        color: Tema.tintaNo(palette.window)
        font: Tema.letra.corpo
        Layout.fillWidth: true
    }

    Nota {
        text: comparacao.conflito
              ? (comparacao.conflito.arquivos && comparacao.conflito.arquivos.length > 1
                 ? comparacao.conflito.arquivos.join(" · ")
                 : comparacao.conflito.arquivo)
              : ""
        font.pixelSize: 14
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }

    // Ponto 9 do doc 12: os dois cartões de CNPJ com mesmo topo e mesma altura.
    GridLayout {
        columns: comparacao.estreita ? 1 : 2
        columnSpacing: 14
        rowSpacing: 14
        Layout.fillWidth: true
        Faixa {
            titulo: "CNPJ da loja"
            preenchimento: comparacao.folga
            espacamento: Tema.e2
            corTitulo: Tema.verdeEscuro
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            Text {
                text: Tema.sigilo(comparacao.conflito ? comparacao.conflito.lojaDocumento : "")
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 20
            }
            Nota {
                text: comparacao.conflito ? comparacao.conflito.lojaNome : ""
                visible: text !== ""
                Layout.fillWidth: true
            }
            Item { Layout.fillHeight: true }
        }
        Faixa {
            id: destinatarioXml
            readonly property bool ehAviso: true
            ProtecaoAviso { parent: destinatarioXml }
            titulo: "CNPJ no XML (destinatário)"
            preenchimento: comparacao.folga
            espacamento: Tema.e2
            corTitulo: Tema.vermelho
            color: Tema.cartaoDestaque
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.alignment: Qt.AlignTop
            Layout.preferredWidth: 1
            Text {
                text: Tema.sigilo(comparacao.conflito ? comparacao.conflito.destinatarioDocumento : "")
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font.family: Tema.texto
                font.weight: Font.DemiBold
                font.pixelSize: 20
            }
            Nota {
                text: comparacao.conflito ? comparacao.conflito.destinatarioNome : ""
                visible: text !== ""
                Layout.fillWidth: true
            }
            Item { Layout.fillHeight: true }
        }
    }
    // D-IMG-3: avisa como revelar os CNPJs sem mudar a regra de sigilo ("Mostrar valores").
    Nota {
        readonly property bool ehAviso: true
        ProtecaoAviso {}
        visible: Tema.oculto
        // 016 T080: o olho é só um ícone, junto dos botões do topo.
        text: "Os CNPJs estão escondidos. Toque no olho, no topo da tela, para comparar."
        font.pixelSize: 13
        Layout.fillWidth: true
    }

    Faixa {
        titulo: "A nota"
        preenchimento: comparacao.folga
        espacamento: Tema.e2
        Layout.fillWidth: true
        GridLayout {
            columns: 2
            columnSpacing: 18
            rowSpacing: 3
            Layout.fillWidth: true
            Repeater {
                model: {
                    const c = comparacao.conflito
                    if (!c)
                        return []
                    return [
                        ["Emitente (fornecedor)", c.emitenteNome],
                        ["CNPJ do emitente", Tema.sigilo(c.emitenteDocumento)],
                        ["Número / série", c.numero + (c.serie ? " / " + c.serie : "")],
                        ["Emissão", c.emissao],
                        ["Valor total", "R$ " + Tema.valor(c.total)]
                    ]
                }
                delegate: RowLayout {
                    required property var modelData
                    Layout.columnSpan: 2
                    Layout.fillWidth: true
                    spacing: 18
                    Nota {
                        text: modelData[0]
                        Layout.preferredWidth: comparacao.estreita ? 130 : 190
                    }
                    Text {
                        text: modelData[1]
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font.family: Tema.texto
                        font.pixelSize: 15
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                }
            }
        }
    }

    // Conferir: os itens da nota, só para ler.
    Faixa {
        visible: comparacao.conferindo
        titulo: comparacao.conflito ? "Itens da nota (" + comparacao.conflito.itens.length + ")" : ""
        Layout.fillWidth: true
        ListView {
            ArrastoLista {}
            id: itens
            Layout.fillWidth: true
            Layout.preferredHeight: Math.min(contentHeight, 240)
            clip: true
            spacing: 4
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            model: comparacao.conflito ? comparacao.conflito.itens : []
            delegate: Rectangle {
                id: faixaDaLista
                required property var modelData
                width: itens.width
                required property int index
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(faixaDaLista.par)
                palette.window: Tema.superficie(color)
                radius: Tema.raioCampo
                implicitHeight: conteudoDaFaixa.implicitHeight + 8
                implicitWidth: conteudoDaFaixa.implicitWidth + 16
                // 024 T071: o nome do item sai inteiro. Na janela estreita, numa linha só dele, em cima do resto. O código
                // também ganha uma só dele quando não cabe ao lado da quantidade e do valor: ali ele ficava em pedaços.
                GridLayout {
                    id: conteudoDaFaixa
                    x: 8
                    y: 4
                    width: faixaDaLista.width - 16
                    columnSpacing: 12
                    rowSpacing: 0
                    readonly property bool codigoEmCima: comparacao.estreita && codigoDoItem.implicitWidth + quantidadeDoItem.implicitWidth
                                                         + totalDoItem.Layout.preferredWidth + 2 * columnSpacing > width
                    readonly property int fim: codigoEmCima ? 2 : comparacao.estreita ? 1 : 0
                    Text {
                        id: codigoDoItem
                        Layout.row: comparacao.estreita ? 1 : 0
                        Layout.column: 0
                        Layout.columnSpan: conteudoDaFaixa.codigoEmCima ? 3 : 1
                        Layout.fillWidth: comparacao.estreita
                        objectName: "codigoDoItemDaNota"
                        text: modelData.codigo
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.pixelSize: 14
                        Layout.preferredWidth: 110
                        wrapMode: Text.Wrap
                    }
                    Text {
                        objectName: "nomeDoItemDaNota"
                        Layout.row: 0
                        Layout.column: comparacao.estreita ? 0 : 1
                        Layout.columnSpan: comparacao.estreita ? 3 : 1
                        text: modelData.descricao
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.pixelSize: 14
                        Layout.fillWidth: true
                        wrapMode: Text.Wrap
                    }
                    Text {
                        id: quantidadeDoItem
                        Layout.row: conteudoDaFaixa.fim
                        Layout.column: conteudoDaFaixa.codigoEmCima ? 0 : comparacao.estreita ? 1 : 2
                        Layout.columnSpan: conteudoDaFaixa.codigoEmCima ? 2 : 1
                        text: modelData.quantidade + " " + modelData.unidade
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.pixelSize: 14
                        horizontalAlignment: Text.AlignRight
                        Layout.fillWidth: conteudoDaFaixa.codigoEmCima
                        Layout.preferredWidth: comparacao.estreita ? implicitWidth : Math.max(90, implicitWidth)
                    }
                    Text {
                        id: totalDoItem
                        Layout.row: conteudoDaFaixa.fim
                        Layout.column: comparacao.estreita ? 2 : 3
                        text: "R$ " + Tema.valor(modelData.total)
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(faixaDaLista.par)
                        font.family: Tema.texto
                        font.pixelSize: 14
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: Math.max(100, implicitWidth)
                    }
                }
            }
        }
    }
}
