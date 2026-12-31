import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Até 24 parcelas e os cheques precisam caber sem empurrar o acesso ao Receber para fora da tela.
Flickable {
    id: resumo
    objectName: "resumoRolagem"
    property var venda: null
    property bool cobrirValores: false
    readonly property bool proposta: venda?.tipo === "orcamento"
    readonly property bool estreita: width < Tema.medida.janelinhaLista
    readonly property real margem: Math.min(Tema.medida.margem, Tema.sombraCartao.desfoque)
    function valor(v) { return "R$ " + (cobrirValores ? Tema.valor(v) : v) }
    contentWidth: width
    contentHeight: totais.implicitHeight + margem + Tema.medida.margem
    clip: true
    boundsBehavior: Flickable.StopAtBounds
    ArrastoLista {}
    ScrollBar.vertical: ScrollBar {}
    SeguirFoco { rolagem: resumo }

    component Dado: RowLayout {
        property string rotulo
        property string valor
        property bool destaque: false
        Layout.fillWidth: true
        Layout.minimumHeight: resumo.estreita ? Tema.medida.alvo : Tema.medida.rotuloValor
        spacing: Tema.e2
        Text {
            text: parent.rotulo
            textFormat: Text.PlainText
            font: Tema.letra.corpo
            color: parent.destaque ? Tema.tintaNo(palette.window) : Tema.tintaSuaveNo(palette.window)
            wrapMode: Text.Wrap
            Layout.fillWidth: true
            Layout.preferredWidth: 2 * Tema.medida.campo
        }
        Text {
            text: parent.valor
            textFormat: Text.PlainText
            font: parent.destaque ? Tema.letra.numero : Tema.letra.lista
            color: parent.destaque ? Tema.tintaNo(palette.window, Tema.acao) : Tema.tintaNo(palette.window)
            horizontalAlignment: Text.AlignRight
            wrapMode: Text.Wrap
            Layout.fillWidth: true
            Layout.preferredWidth: 3 * Tema.medida.linha
        }
    }

    ColumnLayout {
        id: totais
        x: resumo.margem
        y: resumo.margem
        width: resumo.width - 2 * x
        spacing: Tema.medida.entreCartoes

        GridLayout {
            Layout.fillWidth: true
            columns: resumo.estreita ? 1 : 2
            columnSpacing: Tema.medida.entreCartoes
            rowSpacing: columnSpacing
            uniformCellWidths: true
            Faixa {
                objectName: "totalDoPedido"
                titulo: "Total"
                emDestaque: true
                Layout.row: resumo.proposta && resumo.estreita ? 1 : 0
                Layout.column: resumo.proposta && !resumo.estreita ? 1 : 0
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                espacamento: 0
                Dado {
                    rotulo: resumo.proposta ? "Peças" : "Subtotal"
                    valor: resumo.valor(resumo.venda?.subtotal || "")
                }
                Dado {
                    rotulo: "Desconto"
                    valor: resumo.valor(resumo.venda?.desconto || "0,00")
                }
                Dado {
                    rotulo: resumo.proposta ? "Valor orçado" : "Total"
                    valor: resumo.valor(resumo.venda?.total || "")
                    destaque: true
                    Layout.topMargin: Tema.e3
                }
            }
            Faixa {
                objectName: "resumoDaFicha"
                titulo: resumo.proposta ? "Cliente" : "Pagamento"
                Layout.row: !resumo.proposta && resumo.estreita ? 1 : 0
                Layout.column: !resumo.proposta && !resumo.estreita ? 1 : 0
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                espacamento: 0
                Repeater {
                    model: !resumo.venda ? [] : resumo.proposta
                           ? [["Nome", resumo.venda.cliente || "Balcão"],
                              ["Tabela", resumo.venda.nomeTabela || (resumo.venda.tabela ? "Tabela " + resumo.venda.tabela : "—")],
                              ["Vendedor", resumo.venda.vendedor || "—"], ["Caixa", resumo.venda.caixa || "—"],
                              ["Criado em", Qt.formatDateTime(new Date(resumo.venda.criadoEm), "dd/MM/yyyy 'às' HH:mm")]]
                           : resumo.venda.pagamentos.map(p => [p.nome, resumo.valor(p.valor)])
                                   .concat([["Troco", resumo.valor(resumo.venda.troco)]])
                    delegate: Dado {
                        required property var modelData
                        rotulo: modelData[0]
                        valor: modelData[1]
                    }
                }
            }
        }
        Faixa {
            visible: !!resumo.venda?.parcelas.length
            Layout.fillWidth: true
            titulo: "Crediário"
            espacamento: Tema.e2
            Repeater {
                model: resumo.venda ? resumo.venda.parcelas : []
                delegate: LinhaBase {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    ordemDaLinha: index
                    recebeTrave: false
                    nomeDaLinha: [numeroParcela.text, valorParcela.text, situacaoParcela.texto].join(", ")
                    GridLayout {
                        Layout.fillWidth: true
                        columns: resumo.estreita ? 1 : 3
                        columnSpacing: Tema.medida.vaoLinha
                        rowSpacing: Tema.e1
                        Text {
                            id: numeroParcela
                            text: modelData.parcela + " · vence " + modelData.vencimento
                            textFormat: Text.PlainText
                            color: Tema.tintaNo(palette.window)
                            font: Tema.letra.corpo
                            Layout.fillWidth: true
                            wrapMode: Text.Wrap
                        }
                        Text {
                            id: valorParcela
                            textFormat: Text.PlainText
                            text: [modelData.valor ? resumo.valor(modelData.valor) : "",
                                   modelData.situacao !== "paga" && modelData.situacao !== "cancelada" && modelData.saldo !== modelData.valor
                                   ? "Saldo " + resumo.valor(modelData.saldo) : ""].filter(x => !!x).join(" · ")
                            font: Tema.letra.corpo
                            color: Tema.tintaNo(palette.window)
                            horizontalAlignment: resumo.estreita ? Text.AlignLeft : Text.AlignRight
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Chip {
                            id: situacaoParcela
                            texto: ({paga:"Paga",cancelada:"Cancelada",vencida:"Vencida",hoje:"Vence hoje"})[modelData.situacao] || "Em aberto"
                            funcao: modelData.situacao === "vencida" ? "erro" : modelData.situacao === "paga" ? "certo"
                                    : modelData.situacao === "hoje" ? "atencao" : "neutro"
                        }
                    }
                }
            }
            LinkAcao {
                visible: !!resumo.venda?.clienteId
                text: "Ver no Receber"
                onClicked: ServicosDaTela.abrir("TelaReceber", { clienteInicial: resumo.venda.clienteId })
            }
        }
        Faixa {
            visible: !!resumo.venda?.cheques.length
            Layout.fillWidth: true
            titulo: "Cheques"
            espacamento: Tema.e2
            Repeater {
                model: resumo.venda ? resumo.venda.cheques : []
                delegate: LinhaBase {
                    required property var modelData
                    required property int index
                    Layout.fillWidth: true
                    ordemDaLinha: index
                    recebeTrave: false
                    nomeDaLinha: cheque.text
                    Text {
                        id: cheque
                        Layout.fillWidth: true
                        text: resumo.cobrirValores ? Tema.sigiloTexto(modelData) : modelData
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font: Tema.letra.corpo
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
        Faixa {
            visible: !!resumo.venda?.observacoes
            titulo: "Observações"
            Layout.fillWidth: true
            Nota {
                text: resumo.cobrirValores ? Tema.sigiloTexto(resumo.venda?.observacoes) : resumo.venda?.observacoes || ""
                textFormat: Text.PlainText
                font: Tema.letra.corpo
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
        }
    }
}
