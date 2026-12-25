import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Nota de compra emitida para outro CNPJ (0.9.17). Ela não entra como compra
// (regra de sempre) e nada foi gravado: a janela mostra os dois documentos
// para comparar. "Conferir nota" mostra a nota, só para ler; "Descartar nota"
// tira a nota desta importação; "Cancelar" (ou Esc) só fecha: a nota fica em
// "Não importadas", em Compras. Nada aqui muda o cadastro da loja.
Painel {
    id: janelaConflito
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "CNPJ da nota é diferente"
    property var conflito: null
    property bool conferindo: false
    property bool descartando: false
    // Nunca mais alta que a altura livre (Painel): o conteúdo rola e os botões ficam à vista.
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 24)
    signal descartar(var conflito)

    function mostrar(c) {
        conflito = c
        conferindo = false
        descartando = false
        open()
    }
    onClosed: descartando = false

    contentItem: ColumnLayout {
        spacing: 12

        MioloDaJanelinha {
            espacoDoMiolo: 8

            // 016 T052 (R4.6): o alerta no cartão rosa das notificações.
            CartaoNotificacao {
                objectName: "faixaConflitoCnpj"
                texto: "O destinatário desta nota não é a loja. Ela não entra como compra; confira antes de decidir."
                Layout.fillWidth: true
            }

            Nota {
                text: janelaConflito.conflito
                      ? (janelaConflito.conflito.arquivos && janelaConflito.conflito.arquivos.length > 1
                         ? janelaConflito.conflito.arquivos.join(" · ")
                         : janelaConflito.conflito.arquivo)
                      : ""
                font.pixelSize: 14
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }

            // Ponto 9 do doc 12: os dois cartões de CNPJ com mesmo topo e mesma altura.
            GridLayout {
                columns: Tema.estreito ? 1 : 2
                columnSpacing: 14
                rowSpacing: 14
                Layout.fillWidth: true
                Faixa {
                    titulo: "CNPJ da loja"
                    corTitulo: Tema.verdeEscuro
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: 1
                    Text {
                        text: Tema.sigilo(janelaConflito.conflito ? janelaConflito.conflito.lojaDocumento : "")
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 20
                    }
                    Nota {
                        text: janelaConflito.conflito ? janelaConflito.conflito.lojaNome : ""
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
                    corTitulo: Tema.vermelho
                    color: Tema.cartaoDestaque
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.alignment: Qt.AlignTop
                    Layout.preferredWidth: 1
                    Text {
                        text: Tema.sigilo(janelaConflito.conflito ? janelaConflito.conflito.destinatarioDocumento : "")
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 20
                    }
                    Nota {
                        text: janelaConflito.conflito ? janelaConflito.conflito.destinatarioNome : ""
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
                Layout.fillWidth: true
                GridLayout {
                    columns: 2
                    columnSpacing: 18
                    rowSpacing: 3
                    Layout.fillWidth: true
                    Repeater {
                        model: {
                            const c = janelaConflito.conflito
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
                                Layout.preferredWidth: Tema.estreito ? 130 : 190
                            }
                            Text {
                                text: modelData[1]
                                textFormat: Text.PlainText
                                color: Tema.tinta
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
                visible: janelaConflito.conferindo
                titulo: janelaConflito.conflito ? "Itens da nota (" + janelaConflito.conflito.itens.length + ")" : ""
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
                    model: janelaConflito.conflito ? janelaConflito.conflito.itens : []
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
                            readonly property bool codigoEmCima: Tema.estreito && codigoDoItem.implicitWidth + quantidadeDoItem.implicitWidth
                                                                 + totalDoItem.Layout.preferredWidth + 2 * columnSpacing > width
                            readonly property int fim: codigoEmCima ? 2 : Tema.estreito ? 1 : 0
                            Text {
                                id: codigoDoItem
                                Layout.row: Tema.estreito ? 1 : 0
                                Layout.column: 0
                                Layout.columnSpan: conteudoDaFaixa.codigoEmCima ? 3 : 1
                                Layout.fillWidth: Tema.estreito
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
                                Layout.column: Tema.estreito ? 0 : 1
                                Layout.columnSpan: Tema.estreito ? 3 : 1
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
                                Layout.column: conteudoDaFaixa.codigoEmCima ? 0 : Tema.estreito ? 1 : 2
                                Layout.columnSpan: conteudoDaFaixa.codigoEmCima ? 2 : 1
                                text: modelData.quantidade + " " + modelData.unidade
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(faixaDaLista.par)
                                font.family: Tema.texto
                                font.pixelSize: 14
                                horizontalAlignment: Text.AlignRight
                                Layout.fillWidth: conteudoDaFaixa.codigoEmCima
                                Layout.preferredWidth: Tema.estreito ? implicitWidth : Math.max(90, implicitWidth)
                            }
                            Text {
                                id: totalDoItem
                                Layout.row: conteudoDaFaixa.fim
                                Layout.column: Tema.estreito ? 2 : 3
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

            // Aviso compacto (sem título de Faixa) para caber inteiro em 1280x760 sem cortar nem rolar.
            SuperficieCartao {
                readonly property bool ehAviso: true
                MouseArea { anchors.fill: parent }
                ProtecaoAviso {}
                color: Tema.cartaoDestaque
                radius: Tema.raio
                Layout.fillWidth: true
                implicitHeight: avisoNadaGravado.implicitHeight + 16
                Nota {
                    id: avisoNadaGravado
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.leftMargin: 14
                    anchors.rightMargin: 14
                    text: "A nota não foi importada e nada foi gravado. O CNPJ da loja não muda."
                }
            }
        }

        Flow {
            spacing: 12
            Layout.fillWidth: true
            layoutDirection: Qt.RightToLeft
            Botao {
                text: janelaConflito.conferindo ? "Esconder os itens" : "Conferir nota"
                icone: "documento"
                onClicked: janelaConflito.conferindo = !janelaConflito.conferindo
            }
            Botao {
                text: "Descartar nota"
                tipo: "perigoSuave"
                enabled: !janelaConflito.descartando
                onClicked: {
                    if (janelaConflito.descartando || !janelaConflito.conflito)
                        return
                    janelaConflito.descartando = true
                    const c = janelaConflito.conflito
                    janelaConflito.close()
                    janelaConflito.descartar(c)
                }
            }
        }
    }
}
