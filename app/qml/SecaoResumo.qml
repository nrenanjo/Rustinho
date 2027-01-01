import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

VistasPainel {
    id: secao
    areaDeLeitura: rolagem
    readonly property var vistas: ["evolucao", "vendas"]
    property var r: null
    // O essencial da DRE gerencial do mês (só para quem pode ver resultados).
    property var dre: null
    property bool falha: false
    readonly property bool mesIncompleto: dre?.estado === "incompleto"
    readonly property bool empilhar: width < Tema.medida.janelinhaMaxima
    Accessible.name: vista === "evolucao" ? "Últimos 12 meses" : vista === "vendas" ? "Vendas do mês" : "Resumo"
    Accessible.role: Accessible.Pane

    function carregar() {
        const x = Api.chamar("painel_resumo")
        r = x.ok ? x.dados : null
        falha = !x.ok
        if (!x.ok)
            ServicosDaTela.avisar(x.erro, "erro")
        if (r && r.resultados) {
            const d = Api.chamar("dre_resumo")
            dre = d.ok ? d.dados : null
            if (!d.ok) {
                falha = true
                ServicosDaTela.avisar(d.erro, "erro")
            }
        } else {
            dre = null
        }
    }

    function abrir(funcao, propriedades, tela) {
        Api.chamar("menu_usar", { id: funcao })
        ServicosDaTela.abrir(tela, propriedades || {})
    }
    function vendas(n) { return n + (n === 1 ? " venda" : " vendas") }
    function financeiro(destino) {
        abrir("financeiro", { secao: destino, comDestino: true }, "TelaFinanceiro")
    }
    function notaMes() {
        if (!r)
            return ""
        const metas = (dre?.metas || []).filter(m => m.periodo === "mes" && m.percentual)
            .map(m => m.percentual + " da meta" + (m.indicador === "vendas" ? "" : " de " + m.indicadorNome.toLowerCase()))
        return [vendas(r.mes.vendas), !Tema.ocultarGrupo("resultados") && r.comparacao, !Tema.ocultarGrupo("resultados") && metas.join(" · ")].filter(Boolean).join(" · ")
    }

    component Numero: CartaoNumero {
        expandir: true
        notaEmbaixo: true
        sensivel: true
        alturaMinima: Tema.medida.numero + Tema.e4
        Layout.preferredWidth: 1
    }
    component Pares: GridLayout {
        columns: secao.empilhar ? 1 : 2
        columnSpacing: Tema.medida.entreCartoes
        rowSpacing: Tema.medida.entreCartoes
        Layout.fillWidth: true
    }
    component Apoio: Nota {
        font: Tema.letra.apoio
        Layout.fillWidth: true
    }

    Flickable {
        ArrastoLista {}
        SeguirFoco { rolagem: secao.areaDeLeitura }
        id: rolagem
        objectName: "rolagemDoResumo"
        anchors.fill: parent
        // 024: a folga deixa aparecer a sombra dos cartões da beirada.
        anchors.topMargin: -Tema.e3
        anchors.leftMargin: -Tema.e3
        anchors.rightMargin: -Tema.e3
        clip: true
        contentHeight: corpo.y + corpo.implicitHeight + Tema.margem
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        FolgaDoFim { objectName: "fimDeRolagemDoResumo"; y: corpo.y + corpo.implicitHeight }

        ColumnLayout {
            id: corpo
            x: Tema.e3
            y: Tema.e3
            width: rolagem.width - Tema.e3 * 2
            spacing: Tema.medida.entreCartoes

            EstadoVazio {
                visible: secao.falha
                titulo: "Não consegui montar o painel agora."
                acao: "Tentar de novo"
                onAcionado: secao.carregar()
                Layout.fillWidth: true
            }

            GridLayout {
                visible: !secao.vista
                columns: Tema.fino ? 2 : 4
                columnSpacing: Tema.medida.entreNumeros
                rowSpacing: Tema.medida.entreNumeros
                Layout.fillWidth: true
                Numero {
                    rotulo: "Hoje"
                    valor: secao.r?.hoje.total || ""
                    nota: secao.r ? secao.vendas(secao.r.hoje.vendas) : ""
                    cor: Tema.cartaoDestaque
                    corValor: Tema.acao
                }
                Numero {
                    rotulo: secao.r ? "Em " + secao.r.mesNome : "No mês"
                    valor: secao.r?.mes.total || ""
                    nota: secao.notaMes()
                    corNota: secao.r?.comparacao && !Tema.ocultarGrupo("resultados") ? (secao.r.comparacaoSubiu ? Tema.verdeEscuro : Tema.erro) : Tema.apagado
                }
                Numero {
                    rotulo: secao.r ? "Em " + secao.r.anoNumero : "No ano"
                    valor: secao.r?.ano.total || ""
                    nota: secao.r ? secao.vendas(secao.r.ano.vendas) : ""
                }
                // D-10: um cartão só, que troca o conteúdo (lucro para quem pode
                // ver os resultados, ticket médio para os outros). Dois cartões
                // trocando de "visible" ficavam um em cima do outro no Qt 6.4.
                Numero {
                    id: lucroMes
                    readonly property bool ehAviso: true
                    readonly property bool faltaCusto: lucro && secao.r.semCusto > 0 && !Tema.ocultarGrupo("resultados")
                    ProtecaoAviso { parent: lucroMes.notaInferior; visible: lucroMes.faltaCusto }
                    readonly property bool lucro: !!secao.r && secao.r.resultados
                    rotulo: lucro ? "Lucro bruto do mês" : "Média por venda no mês"
                    valor: !secao.r ? "" : lucro ? secao.r.lucroMes : secao.r.mes.ticket
                    nota: !secao.r ? "" : !lucro ? "lucro e custos: só o gerente"
                         : [secao.r.margemMes && !Tema.ocultarGrupo("resultados") && "margem " + secao.r.margemMes,
                            faltaCusto && "incompleto · falta custo"].filter(Boolean).join(" · ")
                    corNota: faltaCusto ? Tema.erro : Tema.apagado
                }
            }
            Pares {
                visible: !secao.vista
                Faixa {
                    Layout.fillWidth: true
                    Layout.preferredWidth: 15
                    Layout.alignment: Qt.AlignTop
                    espacamento: Tema.e2
                    Linha {
                        Layout.fillWidth: true
                        Rotulo {
                            text: secao.r ? "Vendas por dia · " + secao.r.mesNome : "Vendas por dia"
                            font: Tema.letra.tituloCartao
                            color: Tema.tinta
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Chip { texto: secao.r?.mes.ticket ? "Média por venda R$ " + Tema.valor(secao.r.mes.ticket) : "" }
                    }
                    GraficoBarras {
                        barras: secao.r?.porDia || []
                        visible: !!secao.r?.mes.vendas
                        alturaBarras: Tema.medida.linha * 3
                    }
                    EstadoVazio {
                        visible: !!secao.r && !secao.r.mes.vendas
                        titulo: "Nenhuma venda neste período."
                        Layout.fillWidth: true
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Apoio { text: "Valores em reais" }
                        LinkAcao { text: "Últimos 12 meses"; onClicked: secao.mostrar("evolucao") }
                    }
                }
                Faixa {
                    id: atencaoResumo
                    titulo: "Atenção"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 8
                    Layout.alignment: Qt.AlignTop
                    espacamento: Tema.e1
                    ListaBase {
                        objectName: "contasDoResumo"
                        Layout.fillWidth: true
                        implicitHeight: contentHeight
                        interactive: false
                        footer: null
                        // D-04: "A pagar" só para quem pode ver o financeiro.
                        model: secao.r ? [
                            { titulo: "A receber no crediário", valor: secao.r.aReceber },
                            { titulo: "Vencido a receber", valor: secao.r.receberVencido, vencido: true }
                        ].concat(secao.r.financeiro ? [
                            { titulo: "A pagar em 7 dias", valor: secao.r.pagar7Dias, pagar: true },
                            { titulo: "Vencido a pagar", valor: secao.r.pagarVencido, pagar: true, vencido: true }
                        ] : []) : []
                        delegate: LinhaBase {
                            id: conta
                            required property int index
                            required property var modelData
                            ordemDaLinha: index
                            nomeDaLinha: dado.rotulo + " " + dado.valor
                            implicitHeight: dado.implicitHeight
                            onAbriuLinha: modelData.pagar ? secao.financeiro("pagar")
                                : secao.abrir("receber", { comDestino: true }, "TelaReceber")
                            LinhaRotuloValor {
                                id: dado
                                rotulo: conta.modelData.titulo
                                readonly property string grupo: conta.modelData.pagar ? "financeiro" : "resultados"
                                valor: "R$ " + Tema.valor(conta.modelData.valor, grupo)
                                corDoValor: conta.modelData.vencido && !Tema.ocultarGrupo(grupo) ? Tema.erro : conta.corDoTexto
                                Layout.fillWidth: true
                            }
                        }
                    }
                    LinkAcao {
                        visible: !!secao.r?.financeiro
                        text: "Ver fluxo de caixa"
                        onClicked: secao.financeiro("fluxo")
                    }
                    LinkAcao { text: "Mais vendidos"; onClicked: secao.mostrar("vendas") }
                }
            }
            Linha {
                visible: !secao.vista
                Layout.fillWidth: true
                LinkAcao { text: "Movimento por hora"; onClicked: secao.mostrar("evolucao") }
                Item { Layout.fillWidth: true }
                LinkAcao { text: "Resultado gerencial estimado"; onClicked: secao.irPara("dre") }
            }
            Apoio {
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                visible: !secao.vista && !!secao.r && secao.r.semCusto > 0 && !Tema.ocultarGrupo("resultados") && !secao.dre
                text: secao.r ? secao.r.semCusto + (secao.r.semCusto === 1 ? " peça vendida no mês está" : " peças vendidas no mês estão")
                      + " sem custo no cadastro: o lucro do mês está incompleto (a venda "
                      + (secao.r.semCusto === 1 ? "dela" : "delas") + " entra no lucro sem o custo; o lucro de verdade é menor)." : ""
            }
            Pares {
                visible: secao.vista === "evolucao"
                Faixa {
                    titulo: "Últimos 12 meses"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 13
                    GraficoBarras { barras: secao.r?.porMes || [] }
                    Apoio { text: "Vendas líquidas em milhares de reais." }
                }
                Faixa {
                    titulo: "Movimento por hora"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 10
                    GraficoBarras {
                        barras: secao.r?.porHora || []
                        dinheiro: false
                        unidade: " vendas"
                    }
                    Apoio { text: "Vendas nos últimos 30 dias." }
                }
            }
            Linha {
                visible: secao.vista === "evolucao"
                spacing: Tema.medida.entreNumeros
                Layout.fillWidth: true
                Numero {
                    rotulo: "Média por venda"
                    valor: secao.dre?.ticket || secao.r?.mes.ticket || ""
                    nota: secao.dre && secao.dre.devolucoes !== "0,00" ? "devoluções R$ " + Tema.valor(secao.dre.devolucoes) : "vendas do mês"
                    cor: Tema.cartaoDestaque
                    corValor: Tema.acao
                }
                Numero {
                    visible: !!secao.dre
                    rotulo: "Despesas registradas"
                    valor: secao.dre?.despesas || ""
                    nota: "no mês, por competência"
                }
                Numero {
                    id: estimativaMes
                    visible: !!secao.dre
                    readonly property bool ehAviso: true
                    ProtecaoAviso { parent: estimativaMes.notaInferior; visible: secao.mesIncompleto }
                    rotulo: "Resultado gerencial estimado"
                    valor: secao.dre?.resultado || ""
                    corValor: secao.dre?.resultadoNegativo && !Tema.ocultarGrupo("resultados") ? Tema.erro : Tema.tinta
                    nota: secao.dre ? (secao.dre.estado === "completo" ? "completo com os dados registrados"
                                       : secao.dre.estado === "incompleto" ? "incompleto: veja as pendências" : "sem dados") : ""
                    corNota: secao.mesIncompleto ? Tema.erro : Tema.apagado
                    activeFocusOnTab: true
                    focoDoCartao: activeFocus
                    Accessible.role: Accessible.Button
                    Accessible.name: rotulo + " " + Tema.valor(valor)
                    Accessible.onPressAction: secao.irPara("dre")
                    Keys.onReturnPressed: secao.irPara("dre")
                    Keys.onEnterPressed: secao.irPara("dre")
                    Keys.onSpacePressed: secao.irPara("dre")
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    PressaoLinha { id: pressao }
                    TapHandler { onTapped: p => { if (pressao.clique(p)) secao.irPara("dre") } }
                }
            }
            Repeater {
                model: secao.vista === "evolucao" ? secao.dre?.avisos || [] : []
                delegate: Apoio {
                    required property var modelData
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    text: Tema.ocultarGrupo("resultados") ? Tema.sigiloTexto(modelData).replace(/-?[\d.,]+%/g, "••") : modelData
                }
            }
            LinkAcao {
                visible: secao.vista === "evolucao"
                text: "Mais vendidos e meios de pagamento"
                onClicked: secao.mostrar("vendas")
            }

            Pares {
                visible: secao.vista === "vendas"
                Faixa {
                    titulo: "Mais vendidos no mês"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    RankingPainel {
                        objectName: "maisVendidosDoMes"
                        model: secao.r?.maisVendidos || []
                        numerar: true
                        pecas: true
                        onAbrir: p => { if (p.produtoId) ServicosDaTela.abrir("TelaPeca", { produtoId: p.produtoId }) }
                    }
                    LinkAcao {
                        visible: !!secao.r?.maisVendidos.length
                        text: "Ver todos no Estoque"
                        onClicked: secao.abrir("estoque", { secao: "vendidos", comDestino: true }, "TelaEstoque")
                    }
                    Apoio {
                        visible: !!secao.r && !secao.r.maisVendidos.length && !secao.r.devolucoesPecas?.length
                        text: "Nenhuma peça vendida no mês ainda."
                    }
                    DevolucoesRanking { devolucoes: secao.r?.devolucoesPecas || [] }
                }
                Faixa {
                    titulo: secao.r ? "Como pagaram em " + secao.r.mesNome : "Como pagaram"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    RankingPainel { model: secao.r?.formas || []; pagamentos: true; soParaLer: true }
                    Apoio { visible: !secao.r?.formas.length; text: "Nenhuma venda no mês ainda." }
                    LinkAcao { text: "Detalhar pagamentos"; onClicked: secao.irPara("pagamentos") }
                }
            }
            Faixa {
                visible: secao.vista === "vendas"
                Layout.fillWidth: true
                Linha {
                    Layout.fillWidth: true
                    Rotulo { text: "Vendedores no mês"; font: Tema.letra.tituloCartao; color: Tema.tinta; Layout.fillWidth: true }
                    Botao { pequeno: true; tipo: "secundario"; text: "Ver indicadores"; onClicked: secao.irPara("pecas", "vendedores") }
                }
                GridLayout {
                    columns: Tema.fino ? 1 : 3
                    columnSpacing: Tema.medida.entreNumeros
                    rowSpacing: Tema.medida.entreNumeros
                    Layout.fillWidth: true
                    Repeater {
                        model: secao.r?.vendedores || []
                        delegate: Numero {
                            required property var modelData
                            required property int index
                            rotulo: modelData.nome
                            valor: modelData.valor
                            nota: [modelData.detalhe, Tema.pct(modelData.percentual)].filter(Boolean).join(" · ")
                            cor: Tema.cartaoAlternado((index + 1) % 2 === 0)
                            corValor: index === 0 ? Tema.acao : Tema.tinta
                        }
                    }
                }
            }
        }
    }
    Component.onCompleted: carregar()
}
