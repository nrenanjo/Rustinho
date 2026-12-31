import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Os lançamentos que compõem um total da DRE (rastreabilidade): de onde veio
// cada valor. Uso: detalhe.abrir("dre_detalhe", { ...filtro, linha: "cmv" })
Painel {
    id: janelinha
    soInforma: true
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: janelinha.d ? (janelinha.d.nome || "Lançamentos").replace(/^\(.\) |^= /, "") : "Lançamentos"
    property string periodo: ""
    property var d: null
    property string erro: ""
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 2 * Tema.e3)
    // Do tamanho da lista, até a altura máxima: com poucos lançamentos, a janelinha é pequena.
    height: Math.min(Tema.medida.janelinhaLista, implicitHeight, alturaMaxima)

    function abrir(comando, dados) {
        const r = Api.chamar(comando, dados)
        d = r.ok ? r.dados : null
        erro = r.ok ? "" : r.erro
        if (dados.linha === "sem_custo" && d?.itens?.length === 1 && d.itens[0].produtoId) {
            verOrigem(d.itens[0])
            return
        }
        open()
    }

    function destino(m) {
        if (m.produtoId)
            return "peca"
        if (!m.origemId)
            return ""
        return ["venda", "compra", "ordem_servico", "conta_pagar"].includes(m.origem) ? m.origem : ""
    }
    function verOrigem(m) {
        const tipo = destino(m)
        if (tipo === "conta_pagar") {
            ServicosDaTela.comGerente("financeiro", () => conta.abrir(m.origemId))
            return
        }
        const alvos = {
            venda: ["TelaVenda", { vendaId: m.origemId }],
            compra: ["TelaCompra", { compraId: m.origemId }],
            ordem_servico: ["TelaOrdem", { osId: m.origemId }],
            peca: ["TelaPeca", { produtoId: m.produtoId }]
        }
        const alvo = alvos[tipo]
        if (alvo) {
            close()
            ServicosDaTela.abrir(alvo[0], alvo[1])
        }
    }
    // A ficha de origem é só de leitura. Para pagar ou alterar, vale o acesso do Financeiro.
    Painel {
        id: conta
        soInforma: true
        property var parcela: null
        titulo: parcela?.descricao || "Conta a pagar"
        width: Math.min(Tema.medida.janelinha, Tema.largura - 2 * Tema.e3)
        function abrir(id) {
            const r = Api.chamar("pagar_ficha", { id: id })
            if (!r.ok) {
                ServicosDaTela.avisar(r.erro, "erro")
                Api.chamar("gerente_encerrar", {acoes:["financeiro"]})
                return
            }
            parcela = r.dados.parcela
            open()
        }
        onClosed: {
            parcela = null
            Api.chamar("gerente_encerrar", {acoes:["financeiro"]})
        }
        ConferirConsulta {
            proteger: [conta]
            running: conta.visible
            onConferir: if (!ServicosDaTela.podeGerente("financeiro", true, true)) conta.close()
        }
        contentItem: ColumnLayout {
            spacing: Tema.e2
            Nota {
                text: [conta.parcela?.fornecedor, conta.parcela?.categoria, conta.parcela?.documento, conta.parcela?.competencia].filter(Boolean).join(" · ")
                Layout.fillWidth: true
            }
            LinhaRotuloValor { rotulo: "Vencimento"; valor: conta.parcela?.vencimento || ""; Layout.fillWidth: true }
            LinhaRotuloValor { rotulo: "Valor"; valor: "R$ " + Tema.valor(conta.parcela?.valor); Layout.fillWidth: true }
            LinhaRotuloValor { rotulo: "Pago"; valor: "R$ " + Tema.valor(conta.parcela?.pago); Layout.fillWidth: true }
            LinhaRotuloValor { rotulo: "Saldo"; valor: "R$ " + Tema.valor(conta.parcela?.saldo); Layout.fillWidth: true }
            LinkAcao {
                visible: !!conta.parcela?.compraId
                text: "Ver compra"
                onClicked: {
                    const id = conta.parcela.compraId
                    conta.close()
                    janelinha.verOrigem({origem:"compra", origemId:id})
                }
            }
        }
    }

    contentItem: ColumnLayout {
        spacing: Tema.e2
        Chip { texto: janelinha.periodo; visible: !!texto && implicitWidth < parent.width }
        Nota {
            text: janelinha.periodo
            visible: !!text && implicitWidth + Tema.e5 >= parent.width
            Layout.fillWidth: true
        }
        TextoErro { text: janelinha.erro }
        CabecalhoLista {
            id: cabecalho
            visible: !lista.estreita
            colunasDaLista: [{titulo:"Data", largura:Tema.medida.linha * 2}, {titulo:"Lançamento"},
                             {titulo:"Valor", largura:Tema.medida.linhaDupla * 2, direita:true}]
            Layout.fillWidth: true
        }
        ListaBase {
            id: lista
            objectName: "lancamentosDaDre"
            readonly property bool estreita: Tema.estreito || width < Tema.medida.janelinha
            model: janelinha.d ? (janelinha.d.itens || janelinha.d.lancamentos || []) : []
            footer: null
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: contentHeight
            delegate: LinhaBase {
                id: registro
                required property var modelData
                required property int index
                readonly property string detalhe: [modelData.categoria, modelData.fornecedor].filter(Boolean).join(" · ")
                readonly property string valor: "R$ " + Tema.valor(modelData.valor)
                ordemDaLinha: index
                recebeTrave: !!janelinha.destino(modelData)
                nomeDaLinha: [modelData.data, modelData.descricao, detalhe, valor, modelData.semCompetencia && "Sem competência"].filter(Boolean).join(", ")
                onAbriuLinha: janelinha.verOrigem(modelData)
                Text {
                    visible: !lista.estreita
                    textFormat: Text.PlainText
                    text: registro.modelData.data
                    font: Tema.letra.apoio
                    color: registro.corDoApoio
                    wrapMode: Text.Wrap
                    Layout.preferredWidth: cabecalho.colunasDaLista[0].largura
                }
                ColumnLayout {
                    spacing: Tema.e1
                    Layout.fillWidth: true
                    Text {
                        text: registro.modelData.descricao
                        textFormat: Text.PlainText
                        color: registro.corDoNome
                        font: registro.letraDoNome
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Nota {
                        text: [lista.estreita && registro.modelData.data, registro.detalhe, lista.estreita && registro.valor].filter(Boolean).join(" · ")
                        visible: !!text
                        color: registro.corDoApoio
                        font: Tema.letra.apoio
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Chip { texto: registro.modelData.semCompetencia ? "Sem competência" : ""; funcao: "atencao" }
                    Nota {
                        visible: !!registro.modelData.semCompetencia
                        readonly property bool ehAviso: true
                        ProtecaoAviso {}
                        text: "Foi usado o mês do vencimento."
                        color: registro.corDoApoio
                        font: Tema.letra.apoio
                        Layout.fillWidth: true
                    }
                }
                Text {
                    visible: !lista.estreita
                    textFormat: Text.PlainText
                    text: registro.valor
                    font: Tema.letra.corpo
                    color: registro.corDoTexto
                    wrapMode: Text.Wrap
                    horizontalAlignment: Text.AlignRight
                    Layout.preferredWidth: cabecalho.colunasDaLista[2].largura
                }
            }
        }
        Nota {
            visible: !!janelinha.d
            text: janelinha.d ? janelinha.d.quantidade + (janelinha.d.quantidade === 1 ? " lançamento" : " lançamentos")
                                + "  ·  total R$ " + Tema.valor(janelinha.d.total) : ""
            font: Tema.letra.tituloCartao
            Layout.fillWidth: true
        }
    }
}
