import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Resumo do Painel: hoje, o mês e o ano, vendas por dia, os últimos 12
// meses, o movimento por hora e, ao lado, como pagaram e o que mais vendeu.
FocusScope {
    id: secao
    readonly property var janela: ApplicationWindow.window
    property var r: null
    // O essencial da DRE gerencial do mês (só para quem pode ver resultados).
    property var dre: null

    function carregar() {
        const x = Api.chamar("painel_resumo")
        if (x.ok)
            r = x.dados
        else
            janela.avisar(x.erro, "erro")
        if (r && r.resultados) {
            const d = Api.chamar("dre_resumo")
            dre = d.ok ? d.dados : null
        } else {
            dre = null
        }
    }

    function abrir(funcao, propriedades, tela) {
        Api.chamar("menu_usar", { id: funcao })
        janela.abrir(tela, propriedades || {})
    }

    Flickable {
        ArrastoLista {}
        id: rolagem
        objectName: "rolagemDoResumo"
        anchors.fill: parent
        clip: true
        // 016 T011 (revisão 16, caso D): a folga do fim é a de todas as telas (Tema.margem), não 24 fixo.
        contentHeight: corpo.implicitHeight + Tema.margem
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        FolgaDoFim { objectName: "fimDeRolagemDoResumo"; y: corpo.implicitHeight }

        ColumnLayout {
            id: corpo
            width: rolagem.width - 14
            spacing: 14

            Linha {
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Hoje"
                    sensivel: true
                    valor: secao.r ? secao.r.hoje.total : ""
                    nota: secao.r ? secao.r.hoje.vendas + (secao.r.hoje.vendas === 1 ? " venda" : " vendas") : ""
                    cor: Tema.verde
                    corValor: Tema.verdeEscuro
                    alturaDada: 96
                    notaEmbaixo: true
                }
                CartaoNumero {
                    rotulo: secao.r ? "Em " + secao.r.mesNome : "No mês"
                    sensivel: true
                    valor: secao.r ? secao.r.mes.total : ""
                    nota: secao.r ? (secao.r.comparacao || secao.r.mes.vendas + " vendas") : ""
                    corNota: secao.r && secao.r.comparacao ? (secao.r.comparacaoSubiu ? Tema.verdeEscuro : Tema.vermelho) : Tema.apagado
                    alturaDada: 96
                    notaEmbaixo: true
                }
                CartaoNumero {
                    rotulo: secao.r ? "Em " + secao.r.anoNumero : "No ano"
                    sensivel: true
                    valor: secao.r ? secao.r.ano.total : ""
                    nota: secao.r ? secao.r.ano.vendas + " vendas" : ""
                    cor: Tema.azul
                    alturaDada: 96
                    notaEmbaixo: true
                }
                // D-10: um cartão só, que troca o conteúdo (lucro para quem pode
                // ver os resultados, ticket médio para os outros). Dois cartões
                // trocando de "visible" ficavam um em cima do outro no Qt 6.4.
                CartaoNumero {
                    id: lucroMes
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: lucroMes.notaInferior; visible: lucroMes.lucro && secao.r.semCusto > 0 }
                    readonly property bool lucro: !!secao.r && secao.r.resultados
                    rotulo: lucro ? "Lucro bruto do mês" : "Ticket médio do mês"
                    sensivel: true
                    valor: !secao.r ? "" : lucro ? secao.r.lucroMes : secao.r.mes.ticket
                    nota: !secao.r ? "" : !lucro ? "lucro e custos: só o gerente"
                                         : (secao.r.margemMes && !Tema.oculto ? "margem " + secao.r.margemMes : "")
                                           + (secao.r.semCusto > 0 ? (secao.r.margemMes && !Tema.oculto ? " · " : "") + "incompleto" : "")
                    corNota: lucro && secao.r.semCusto > 0 ? Tema.vermelho : Tema.apagado
                    cor: Tema.rosa
                    alturaDada: 96
                    notaEmbaixo: true
                }
            }

            // DRE gerencial do mês: o essencial (a DRE inteira fica em "Resultado").
            Linha {
                visible: !!secao.dre
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Despesas registradas"
                    sensivel: true
                    valor: secao.dre ? secao.dre.despesas : ""
                    nota: "no mês, por competência"
                    alturaDada: 86
                    notaEmbaixo: true
                }
                CartaoNumero {
                    id: estimativaMes
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: estimativaMes.notaInferior; visible: !!secao.dre && secao.dre.estado === "incompleto" }
                    rotulo: "Resultado gerencial estimado"
                    sensivel: true
                    valor: secao.dre ? secao.dre.resultado : ""
                    corValor: secao.dre && secao.dre.resultadoNegativo && !Tema.oculto ? Tema.vermelho : Tema.tinta
                    nota: secao.dre ? (secao.dre.estado === "completo" ? "completo com os dados registrados"
                                       : secao.dre.estado === "incompleto" ? "incompleto: veja as pendências" : "sem dados") : ""
                    corNota: secao.dre && secao.dre.estado === "incompleto" ? Tema.vermelho : Tema.apagado
                    cor: secao.dre && secao.dre.estado === "completo" ? Tema.verde : Tema.amarelo
                    alturaDada: 86
                    notaEmbaixo: true
                }
                CartaoNumero {
                    rotulo: "Ticket médio"
                    sensivel: true
                    valor: secao.dre ? secao.dre.ticket : ""
                    nota: secao.dre && secao.dre.devolucoes !== "0,00" ? "devoluções R$ " + Tema.valor(secao.dre.devolucoes) : "vendas do mês"
                    alturaDada: 86
                    notaEmbaixo: true
                }
            }
            Faixa {
                id: atencaoResumo
                readonly property bool ehAviso: true
                ProtecaoAviso { parent: atencaoResumo }
                visible: !!secao.dre && secao.dre.avisos.length > 0
                titulo: "Atenção"
                color: Tema.amarelo
                corTitulo: Tema.tinta
                espacamento: 6
                Layout.fillWidth: true
                Repeater {
                    model: secao.dre ? secao.dre.avisos : []
                    delegate: Text {
                        required property var modelData
                        text: "• " + (Tema.oculto ? String(modelData).replace(/R\$ ?-?[\d.]+,\d\d/g, "R$ •••") : modelData)
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.pixelSize: 14
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }

            Linha {
                spacing: 14
                Layout.fillWidth: true

                ColumnLayout {
                    spacing: 14
                    Layout.fillWidth: true
                    Layout.alignment: Qt.AlignTop

                    Faixa {
                        titulo: secao.r ? "Vendas por dia · " + secao.r.mesNome : "Vendas por dia"
                        subtitulo: secao.r && secao.r.mes.ticket ? "ticket médio R$ " + Tema.valor(secao.r.mes.ticket) : ""
                        color: Tema.pergaminho
                        Layout.fillWidth: true
                        GraficoBarras {
                            barras: secao.r ? secao.r.porDia : []
                            alturaBarras: 150
                        }
                    }

                    Linha {
                        spacing: 14
                        Layout.fillWidth: true
                        Faixa {
                            titulo: "Últimos 12 meses"
                            color: Tema.azul
                            Layout.fillWidth: true
                            Layout.preferredWidth: 3
                            GraficoBarras {
                                barras: secao.r ? secao.r.porMes : []
                                alturaBarras: 110
                            }
                        }
                        Faixa {
                            titulo: "Movimento por hora"
                            subtitulo: "30 dias"
                            color: Tema.verde
                            corTitulo: Tema.verdeEscuro
                            Layout.fillWidth: true
                            Layout.preferredWidth: 2
                            GraficoBarras {
                                barras: secao.r ? secao.r.porHora : []
                                dinheiro: false
                                unidade: " vendas"
                                cor: Tema.verdeEscuro
                                corDestaque: Tema.verdeEscuro
                                alturaBarras: 110
                                rotuloCada: 2
                            }
                        }
                    }

                    Nota {
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        visible: !!secao.r && secao.r.semCusto > 0 && !Tema.oculto && !secao.dre
                        text: secao.r ? secao.r.semCusto + (secao.r.semCusto === 1 ? " peça vendida no mês está" : " peças vendidas no mês estão")
                                        + " sem custo no cadastro: o lucro do mês está incompleto (a venda "
                                        + (secao.r.semCusto === 1 ? "dela" : "delas") + " entra no lucro sem o custo; o lucro de verdade é menor)." : ""
                        font.pixelSize: 13
                        Layout.fillWidth: true
                    }
                }

                ColumnLayout {
                    spacing: 14
                    Layout.preferredWidth: 400
                    Layout.maximumWidth: 400
                    Layout.alignment: Qt.AlignTop

                    // A receber e a pagar (clica para abrir).
                    Repeater {
                        // D-04: "A pagar" só para quem pode ver o financeiro.
                        model: secao.r ? [
                            { titulo: "A receber no crediário", valor: secao.r.aReceber, vencido: secao.r.receberVencido,
                              cor: Tema.verde, funcao: "receber", tela: "TelaReceber", props: {} }
                        ].concat(secao.r.financeiro ? [
                            { titulo: "A pagar em 7 dias", valor: secao.r.pagar7Dias, vencido: secao.r.pagarVencido,
                              cor: Tema.rosa, funcao: "financeiro", tela: "TelaFinanceiro", props: { secao: "pagar" } }
                        ] : []) : []
                        delegate: Rectangle {
                            id: conta
                            required property var modelData
                            Layout.fillWidth: true
                            implicitHeight: 64
                            radius: Tema.raio
                            // 016 (contraste do Painel): o contorno fino dos cartões, nos temas claros sem o roxo.
                            border.width: !Tema.roxo && !Tema.escuro ? 1 : 0
                            border.color: Tema.bordaCartao
                            color: sobreConta.hovered ? Qt.lighter(modelData.cor, 1.04) : modelData.cor
                            palette.window: Tema.superficie(color)
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 18
                                anchors.rightMargin: 14
                                spacing: 10
                                ColumnLayout {
                                    spacing: 1
                                    Layout.fillWidth: true
                                    Rotulo { text: conta.modelData.titulo }
                                    Text {
                                        visible: conta.modelData.vencido !== "0,00"
                                        text: "vencido R$ " + Tema.valor(conta.modelData.vencido)
                                        textFormat: Text.PlainText
                                        color: Tema.vermelho
                                        font.family: Tema.serifa
                                        font.italic: true
                                        font.pixelSize: 13
                                    }
                                }
                                Text {
                                    text: "R$ " + Tema.valor(conta.modelData.valor)
                                    textFormat: Text.PlainText
                                    color: Tema.tinta
                                    font.family: Tema.titulo
                                    font.weight: Font.Bold
                                    font.pixelSize: 24
                                }
                                Icone { nome: "direita"; tamanho: 18; cor: Tema.apagado }
                            }
                            HoverHandler { id: sobreConta; cursorShape: Qt.PointingHandCursor }
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.abrir(conta.modelData.funcao, conta.modelData.props, conta.modelData.tela) } }
                        }
                    }

                    Faixa {
                        titulo: secao.r ? "Como pagaram · " + secao.r.mesNome : "Como pagaram"
                        color: Tema.pergaminho
                        espacamento: 12
                        Layout.fillWidth: true
                        Repeater {
                            model: secao.r ? secao.r.formas : []
                            delegate: LinhaRanking {
                                required property var modelData
                                required property int index
                                item: modelData
                                indice: index
                            }
                        }
                        Nota {
                            visible: !!secao.r && secao.r.formas.length === 0
                            text: "Nenhuma venda no mês ainda."
                            font.pixelSize: 14
                        }
                    }

                    Faixa {
                        titulo: "Mais vendidos no mês"
                        color: Tema.azul
                        espacamento: 12
                        Layout.fillWidth: true
                        Repeater {
                            model: secao.r ? secao.r.maisVendidos : []
                            delegate: LinhaRanking {
                                required property var modelData
                                required property int index
                                item: modelData
                                posicao: index + 1
                                indice: index
                            }
                        }
                        Botao {
                            visible: !!secao.r && secao.r.maisVendidos.length > 0
                            text: "Ver todos no Estoque"
                            tipo: "discreto"
                            icone: "direita"
                            altura: 32
                            font.pixelSize: 14
                            Layout.leftMargin: -10
                            onClicked: secao.abrir("estoque", { secao: "vendidos" }, "TelaEstoque")
                        }
                        Nota {
                            visible: !!secao.r && secao.r.maisVendidos.length === 0
                            text: "Nenhuma peça vendida no mês ainda."
                            font.pixelSize: 14
                        }
                    }

                    Faixa {
                        visible: !!secao.r && secao.r.vendedores.length > 0
                        titulo: "Vendedores no mês"
                        color: Tema.verde
                        corTitulo: Tema.verdeEscuro
                        espacamento: 12
                        Layout.fillWidth: true
                        Repeater {
                            model: secao.r ? secao.r.vendedores : []
                            delegate: LinhaRanking {
                                required property var modelData
                                required property int index
                                item: modelData
                                indice: index
                                cor: Tema.verdeEscuro
                            }
                        }
                    }
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
