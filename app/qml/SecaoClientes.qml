import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Clientes no Painel: quem mais compra no período, quantas vezes, quando foi
// a última compra e se está devendo.
FocusScope {
    id: secao
    readonly property var janela: ApplicationWindow.window
    property int dias: 30
    property var dados: null

    function carregar() {
        const r = Api.chamar("painel_clientes", { dias: dias })
        if (r.ok)
            dados = r.dados
        else
            janela.avisar(r.erro, "erro")
    }
    onDiasChanged: carregar()

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

        Linha {
            colunasEstreito: 2
            spacing: 12
            Layout.fillWidth: true
            CartaoNumero {
                rotulo: "Vendido com cliente"
                sensivel: true
                valor: secao.dados ? secao.dados.totalComCliente : ""
                nota: secao.dados && secao.dados.parteComCliente ? secao.dados.parteComCliente + " das vendas" : ""
                cor: Tema.verde
                corValor: Tema.verdeEscuro
            }
            CartaoNumero { rotulo: "Clientes que compraram"; prefixo: ""; valor: secao.dados ? String(secao.dados.clientes) : "" }
            CartaoNumero { rotulo: "Clientes novos"; prefixo: ""; valor: secao.dados ? String(secao.dados.novos) : ""; nota: "cadastrados"; cor: Tema.azul }
            CartaoNumero { rotulo: "Ticket médio"; sensivel: true; valor: secao.dados ? secao.dados.ticket : ""; cor: Tema.pergaminho }
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDeClientesDoPainel"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            // A nota vai no fim da lista (como no Fluxo): fora dela, tomava a faixa de baixo.
            footer: Column {
                width: lista.width
                Item { width: parent.width; height: 8 }
                Nota {
                    text: "Só entram as vendas com cliente cadastrado. Clique no nome para abrir o cadastro."
                    font.pixelSize: 12
                    width: parent.width
                }
                FolgaDoFim { objectName: "fimDeListaDeClientesDoPainel"; width: parent.width }
            }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.dados ? secao.dados.itens : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: linha
                required property var modelData
                required property int index
                readonly property var c: modelData
                width: lista.width
                implicitHeight: 64
                radius: Tema.raio
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(linha.par)
                palette.window: Tema.superficie(color)
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: Tema.estreito ? 10 : 16
                    anchors.rightMargin: 16
                    spacing: Tema.estreito ? 8 : 14
                    Text {
                        text: linha.c.posicao
                        textFormat: Text.PlainText
                        color: Tema.douradoDaFaixa(linha.par)
                        font.family: Tema.titulo
                        font.weight: Font.Bold
                        font.pixelSize: 24
                        horizontalAlignment: Text.AlignRight
                        Layout.preferredWidth: Tema.estreito ? 24 : 38
                    }
                    ColumnLayout {
                        spacing: 3
                        Layout.fillWidth: true
                        Text {
                            text: linha.c.nome
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.titulo
                            font.weight: Font.Bold
                            font.pixelSize: 20
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.janela.abrir("TelaPessoa", { pessoaId: linha.c.clienteId, papel: "cliente" }) } }
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                        }
                        Item {
                            Layout.fillWidth: true
                            implicitHeight: 6
                            Rectangle {
                                height: 6
                                radius: 3
                                width: Math.max(6, parent.width * linha.c.parte)
                                color: Tema.verdeEscuro
                                opacity: 0.4
                            }
                        }
                    }
                    Chip {
                        visible: !Tema.estreito && texto !== ""
                        texto: linha.c.deve ? "deve R$ " + Tema.valor(linha.c.deve) : ""
                        color: linha.c.vencido ? Tema.rosa : Tema.vela(0.5)
                        corTexto: linha.c.vencido ? Tema.vermelho : Tema.tintaSuave
                    }
                    ColumnLayout {
                        visible: !Tema.estreito
                        spacing: 0
                        Layout.preferredWidth: 150
                        Text {
                            text: linha.c.compras + (linha.c.compras === 1 ? " compra" : " compras")
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.weight: Font.DemiBold
                            font.pixelSize: 15
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            text: "última " + linha.c.ultima
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.preferredWidth: Tema.estreito ? -1 : 140
                        Text {
                            text: "R$ " + Tema.valor(linha.c.total)
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.weight: Font.Bold
                            font.pixelSize: 17
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            text: "média R$ " + Tema.valor(linha.c.ticket)
                            textFormat: Text.PlainText
                            color: Tema.tintaSuaveDaFaixa(linha.par)
                            font.family: Tema.texto
                            font.pixelSize: 12
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 600)
                visible: !!secao.dados && lista.count === 0
                spacing: 8
                Titulo {
                    text: "Nenhuma venda com cliente no período"
                    font.pixelSize: 30
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    text: "Aparece aqui quem comprou com o nome escolhido na venda (cliente cadastrado)."
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
