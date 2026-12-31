import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Peças e vendedores: rankings separados por quantidade, receita, lucro e
// margem (maior venda não é maior lucro) e o desempenho de cada vendedor.
VistasPainel {
    id: secao
    areaDeLeitura: rolagem
    readonly property var vistas: ["lucro", "vendedores", "semCusto"]
    readonly property bool porVendedor: vista === "vendedores"
    readonly property bool lucro: vista === "lucro"
    readonly property int semCusto: r?.semCusto?.length || 0
    readonly property var colunas: [
        {titulo: "Vendedor"}, {titulo: "Vendas", largura: Tema.medida.alvo * 2, direita: true},
        {titulo: "Receita líquida", largura: Tema.medida.linhaDupla * 2, direita: true},
        {titulo: "Lucro bruto", largura: Tema.medida.linhaDupla * 2, direita: true},
        {titulo: "Margem", largura: Tema.medida.campo * 2, direita: true}
    ]
    Accessible.name: porVendedor ? "Vendedores" : lucro ? "Lucro e margem por peça" : "Peças"
    Accessible.role: Accessible.Pane
    property bool falha: false
    property var filtro: ({ periodo: "mes", de: "", ate: "", vendedorId: "" })
    property var r: null

    property var buscasDaTela: null
    function retomarBuscas(memoria) {
        buscasDaTela = memoria
        if (memoria.mostrar(busca, "indicadores", filtro.periodo))
            carregar()
    }
    onFiltroChanged: {
        if (buscasDaTela) {
            espera.stop()
            buscasDaTela.mostrar(busca, "indicadores", filtro.periodo)
        }
        carregar()
    }

    function carregar() {
        const x = Api.chamar("dre_indicadores", Object.assign({ busca: busca.texto }, filtro))
        r = x.ok ? x.dados : null
        falha = !x.ok
        if (!x.ok)
            ServicosDaTela.avisar(x.erro, "erro")
    }
    function linhas(lista, campo) {
        return (lista || []).map(p => ({
            nome: p.nome,
            produtoId: p.produtoId,
            detalhe: campo === "quantidade" ? "R$ " + p.receita : campo === "margem" ? "lucro R$ " + p.lucro : p.quantidade + " " + (p.unidade || "un."),
            valor: campo === "quantidade" ? p.quantidade + " " + (p.unidade || "un.") : p[campo],
            parte: p.parte,
            percentual: ""
        }))
    }

    function abrirPeca(p) {
        ServicosDaTela.abrir("TelaPeca", { produtoId: p.produtoId })
    }
    function verComissoes() {
        ServicosDaTela.comGerente("financeiro", () =>
            ServicosDaTela.abrir("TelaFinanceiro", { secao: "comissoes", comDestino: true }))
    }
    component Apoio: Nota {
        Layout.fillWidth: true
        font: Tema.letra.apoio
        wrapMode: Text.Wrap
    }

    Timer { id: espera; interval: 250; onTriggered: secao.carregar() }

    Flickable {
        ArrastoLista {}
        id: rolagem
        SeguirFoco { rolagem: secao.areaDeLeitura }
        objectName: "rolagemDosIndicadores"
        anchors.fill: parent
        // T042: a barra de pesquisa fica no alto, à esquerda, da rolagem, e a
        // rolagem recorta o que passa da borda: o halo da barra era cortado. A
        // rolagem começa antes, na margem vazia da tela (à esquerda) e no vão
        // até as pílulas (em cima); o corpo fica no mesmo lugar de antes.
        anchors.leftMargin: -Tema.buscaAlcance
        anchors.topMargin: -Tema.e3
        clip: true
        // 016 T011 (revisão 16, caso D): a folga do fim é a de todas as telas (Tema.margem), não 24 fixo.
        contentHeight: corpo.y + corpo.implicitHeight + Tema.margem
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}

        FolgaDoFim { objectName: "fimDeRolagemDosIndicadores"; y: corpo.y + corpo.implicitHeight }

        ColumnLayout {
            id: corpo
            x: Tema.buscaAlcance
            y: Tema.e3
            width: rolagem.width - Tema.buscaAlcance - Tema.medida.entreNumeros
            spacing: Tema.e3

            Linha {
                visible: !secao.porVendedor
                Layout.fillWidth: true
                Campo {
                    id: busca
                    rotulo: "Procurar peça"
                    dica: "nome ou marca"
                    icone: "busca"
                    Layout.fillWidth: true
                    onEditado: espera.restart()
                }
                Nota {
                    text: secao.r?.periodo?.rotulo || ""
                    font: Tema.letra.apoio
                    Layout.alignment: Qt.AlignBottom
                }
            }
            DevolucoesRanking {
                visible: !secao.porVendedor && devolucoes.length > 0
                devolucoes: secao.r?.devolucoesPecas || []
            }
            GridLayout {
                visible: !secao.porVendedor && secao.vista !== "semCusto"
                columns: Tema.fino ? 1 : 2
                columnSpacing: Tema.medida.entreCartoes
                rowSpacing: Tema.medida.entreCartoes
                Layout.fillWidth: true
                Repeater {
                    model: [
                        { titulo: "Mais vendidas por quantidade", lista: "porQuantidade", campo: "quantidade", dinheiro: false },
                        { titulo: "Maior receita líquida", lista: "porReceita", campo: "receita", dinheiro: true },
                        { titulo: "Maior lucro bruto", lista: "porLucro", campo: "lucro", dinheiro: true },
                        { titulo: "Maior margem", lista: "porMargem", campo: "margem", dinheiro: false }
                    ]
                    delegate: Faixa {
                        id: ranking
                        required property var modelData
                        required property int index
                        visible: secao.lucro === (index >= 2)
                        titulo: modelData.titulo
                        espacamento: Tema.e2
                        Layout.fillWidth: true
                        Layout.preferredWidth: 1
                        Layout.alignment: Qt.AlignTop
                        RankingPainel {
                            id: colocacao
                            objectName: ranking.modelData.lista
                            model: secao.linhas(secao.r?.[ranking.modelData.lista], ranking.modelData.campo)
                            pecas: true
                            numerar: true
                            dinheiro: ranking.modelData.dinheiro
                            sensivel: ranking.modelData.campo === "margem"
                            onAbrir: p => secao.abrirPeca(p)
                        }
                        Apoio {
                            visible: !!secao.r && !colocacao.count
                            text: "Nada no período."
                        }
                    }
                }
            }
            Faixa {
                visible: secao.vista === "semCusto"
                titulo: "Peças vendidas sem custo"
                Layout.fillWidth: true
                RankingPainel {
                    model: secao.linhas(secao.r?.semCusto, "quantidade")
                    pecas: true
                    dinheiro: false
                    onAbrir: p => secao.abrirPeca(p)
                }
                Apoio { visible: !secao.semCusto; text: "Nada no período." }
            }
            Linha {
                visible: secao.lucro && secao.semCusto > 0
                Layout.fillWidth: true
                Apoio {
                    text: secao.semCusto === 1 ? "1 peça vendida sem custo ficou de fora."
                        : secao.semCusto + " peças vendidas sem custo ficaram de fora."
                }
                Botao {
                    pequeno: true
                    text: "Conferir"
                    onClicked: secao.semCusto === 1 ? secao.abrirPeca(secao.r.semCusto[0]) : secao.mostrar("semCusto")
                }
            }
            Linha {
                visible: !secao.porVendedor
                Layout.fillWidth: true
                LinkAcao {
                    visible: !secao.vista
                    text: "Lucro e margem por peça"
                    onClicked: secao.mostrar("lucro")
                }
                Item { Layout.fillWidth: true }
                LinkAcao { text: "Vendedores"; onClicked: secao.mostrar("vendedores") }
            }
            Faixa {
                visible: secao.porVendedor
                titulo: "Vendedores"
                espacamento: Tema.e2
                Layout.fillWidth: true
                Apoio { text: secao.r?.criterioVendedor || "" }
                CabecalhoLista {
                    visible: !vendedores.estreita
                    colunasDaLista: secao.colunas
                    Layout.fillWidth: true
                }
                ListaBase {
                    id: vendedores
                    objectName: "vendedoresDoPainel"
                    readonly property bool estreita: Tema.estreito || width < Tema.medida.janelinhaMaxima
                    model: secao.r?.vendedores || []
                    footer: null
                    implicitHeight: Math.min(contentHeight, Tema.medida.linhaDupla * 8)
                    interactive: contentHeight > height
                    Layout.fillWidth: true
                    delegate: LinhaBase {
                        id: v
                        required property var modelData
                        required property int index
                        ordemDaLinha: index
                        duasLinhas: true
                        recebeTrave: !!modelData.id && secao.vendedores.some(u => u.id === modelData.id)
                        onAbriuLinha: {
                            secao.mudarFiltro({ vendedorId: modelData.id })
                            secao.inicio()
                        }
                        // Sem depender do olho: o modelo não muda ao mostrar/esconder (o Qt 6.4
                        // cai se um Repeater dentro de um layout é refeito no meio da arrumação).
                        readonly property var valores: [
                            String(modelData.vendas), "R$ " + modelData.receita,
                            modelData.lucro ? "R$ " + modelData.lucro : "—", modelData.margem || "—"
                        ]
                        readonly property string detalhes: Tema.sigiloTexto([
                            modelData.ticket && "média R$ " + modelData.ticket,
                            modelData.descontos && "descontos R$ " + modelData.descontos,
                            modelData.devolucoes > 0 && modelData.devolucoes + (modelData.devolucoes === 1 ? " devolução" : " devoluções") + " R$ " + modelData.devolucoesValor,
                            modelData.canceladas > 0 && modelData.canceladas + (modelData.canceladas === 1 ? " cancelada" : " canceladas") + " R$ " + modelData.canceladasValor
                        ].filter(Boolean).join(" · "))
                        readonly property string resumo: [valores[0] + " vendas", "receita " + Tema.sigiloTexto(valores[1]),
                            "lucro " + Tema.sigiloTexto(valores[2]), modelData.semCusto && "falta custo", "margem " + Tema.pct(valores[3])].filter(Boolean).join(" · ")
                        nomeDaLinha: [modelData.nome, resumo, detalhes].join(", ")
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: Tema.e1
                            RowLayout {
                                Layout.fillWidth: true
                                spacing: Tema.medida.vaoLinha
                                Text {
                                    text: v.modelData.nome
                                    textFormat: Text.PlainText
                                    color: v.corDoNome
                                    font: v.letraDoNome
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Repeater {
                                    model: v.valores
                                    delegate: Text {
                                        required property int index
                                        required property string modelData
                                        visible: !vendedores.estreita
                                        text: (index === 3 ? Tema.pct(modelData) : Tema.sigiloTexto(modelData))
                                              + (index === 2 && v.modelData.semCusto ? "\nfalta custo" : "")
                                        textFormat: Text.PlainText
                                        color: v.corDoTexto
                                        font: Tema.letra.corpo
                                        horizontalAlignment: Text.AlignRight
                                        wrapMode: Text.Wrap
                                        Layout.preferredWidth: secao.colunas[index + 1].largura
                                    }
                                }
                            }
                            Apoio { visible: vendedores.estreita; text: v.resumo; color: v.corDoTexto }
                            Apoio { visible: !!text; text: v.detalhes; color: v.corDoApoio }
                        }
                    }
                }
                Apoio { visible: !!secao.r && !vendedores.count; text: "Nenhuma venda no período." }
                Apoio {
                    readonly property bool ehAviso: true
                    ProtecaoAviso {}
                    visible: !!secao.r?.vendedores?.some(v => v.semCusto)
                    text: "Lucro incompleto. A venda entra no lucro sem o custo da peça. O lucro de verdade é menor."
                }
                LinkAcao { text: "Ver comissões"; onClicked: secao.verComissoes(); Layout.alignment: Qt.AlignRight }
            }
            Apoio { visible: !secao.porVendedor; text: secao.r?.nota || "" }
        }
    }

    Component.onCompleted: carregar()
}
