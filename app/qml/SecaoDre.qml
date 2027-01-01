import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Resultado do Painel: a DRE gerencial (docs/DRE-gerencial.md). Linhas com
// subtotais, comparação, pendências, os últimos 12 meses e as despesas por
// categoria. Cada total abre os lançamentos que o compõem.
VistasPainel {
    id: secao
    areaDeLeitura: rolagem
    readonly property var vistas: ["comparacao", "despesas", "calculo"]
    readonly property bool calculo: vista === "calculo"
    readonly property bool comCabecalho: !vista && !!d
    readonly property bool vendedor: !!filtro.vendedorId
    readonly property bool empilhar: width < Tema.medida.janelinhaSenha * 2
    readonly property var pendencias: d?.pendencias || []
    property bool falha: false
    readonly property bool mesIncompleto: filtro.periodo === "mes" && !vendedor && d?.estado === "incompleto"
    Accessible.role: Accessible.Pane
    Accessible.name: calculo ? "Como foi calculado" : vista === "comparacao" ? "Comparação"
                     : vista === "despesas" ? "Despesas e tributos por categoria" : "DRE gerencial"
    property var filtro: ({ periodo: "mes", de: "", ate: "", vendedorId: "" })
    property var d: null
    property var serie: []
    property var desp: null

    onFiltroChanged: carregar()

    function carregar() {
        const x = Api.chamar("dre_apurar", filtro)
        falha = !x.ok
        if (!x.ok) {
            d = null
            desp = null
            serie = []
            ServicosDaTela.avisar(x.erro, "erro")
            return
        }
        d = x.dados
        const s = Api.chamar("dre_serie")
        serie = s.ok ? s.dados : []
        if (!s.ok)
            ServicosDaTela.avisar(s.erro, "erro")
        const e = Api.chamar("dre_despesas", Object.assign({ categoria: "" }, filtro))
        desp = e.ok ? e.dados : null
        if (!e.ok)
            ServicosDaTela.avisar(e.erro, "erro")
    }
    function abrirLinha(id) {
        detalhe.abrir("dre_detalhe", Object.assign({ linha: id }, filtro))
    }
    function abrirCategoria(nome, grupo) {
        const r = Api.chamar("dre_despesas", Object.assign({ categoria: nome, grupo: grupo }, filtro))
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        detalhe.d = { nome: nome, total: r.dados.totalFiltrado, quantidade: r.dados.quantidade,
                      itens: r.dados.lancamentos }
        detalhe.erro = ""
        detalhe.open()
    }
    // Com o olho fechado, os valores dentro dos textos também somem.
    function sigilo(t) {
        return Tema.sigiloTexto(t, "resultados")
    }
    function imprimir() {
        const pedido = JSON.stringify(filtro)
        Tema.comRevelacao("resultados", () => {
            if (secao.visible && pedido === JSON.stringify(secao.filtro))
                secao.imprimirRevelado(pedido)
        })
    }
    function imprimirRevelado(pedido) {
        Api.imprimir("dre", pedido, x => {
            if (!x)
                return
            if (!x.ok)
                ServicosDaTela.avisar(x.erro, "erro")
            else if (x.dados.impresso)
                ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }
    readonly property var barrasSerie: {
        return serie.map((m, i) => ({
            rotulo: m.rotulo,
            valor: m.vendas || "0,00",
            parte: m.parte || 0,
            destaque: i === serie.length - 1,
            futuro: m.estado === "antes",
            dica: m.estado === "antes" ? "antes do primeiro registro"
                  : m.estado === "sem_dados" ? "sem dados (não é zero comprovado)"
                  : "lucro bruto R$ " + m.lucroBruto + " · despesas R$ " + m.despesas
                    + " · resultado R$ " + m.resultado + (m.estado === "incompleto" ? " (incompleto)" : "")
                    + (m.parcial ? " · mês em andamento" : "")
        }))
    }

    DetalheDre { id: detalhe; periodo: secao.d?.periodo?.rotulo || "" }
    ClassificarCategorias { id: classificar; onSalvo: secao.carregar() }
    MetasDre { id: metas }
    function retomarMeta(aberto, outroId) { metas.abrir(aberto, outroId) }

    function verLinha(l) {
        if (l.detalhavel)
            abrirLinha(l.id)
        else if (!calculo)
            mostrar(l.id === "despesas" ? "despesas" : "calculo")
    }
    function conferir(codigo) {
        if (["classificacao", "sem_classificacao", "entrada_sem_classificacao"].includes(codigo))
            classificar.abrir()
        else if (codigo === "mensais_fora")
            mudarFiltro({ periodo: "mes" })
        else if (codigo === "vendedor")
            mudarFiltro({ vendedorId: "" })
        else
            abrirLinha(codigo)
    }
    component Apoio: Nota {
        font: Tema.letra.apoio
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }
    component Acao: Botao {
        pequeno: true
        tipo: "secundario"
    }
    component Pares: GridLayout {
        columns: secao.empilhar ? 1 : 2
        columnSpacing: Tema.medida.entreCartoes
        rowSpacing: Tema.medida.entreCartoes
        Layout.fillWidth: true
    }
    component Pendencia: ColumnLayout {
        id: pend
        required property var problema
        Layout.fillWidth: true
        spacing: Tema.e1
        Apoio {
            readonly property bool ehAviso: true
            ProtecaoAviso {}
            text: secao.sigilo(pend.problema.texto)
        }
        Linha {
            Layout.fillWidth: true
            Acao {
                text: ({sem_custo: "Conferir a peça", classificacao: "Classificar categorias",
                        sem_classificacao: "Classificar categorias", entrada_sem_classificacao: "Classificar categorias",
                        sem_competencia: "Ver os lançamentos",
                        mensais_fora: "Ver o mês inteiro", vendedor: "Ver todos os vendedores"})[pend.problema.codigo] || ""
                visible: !!text
                onClicked: secao.conferir(pend.problema.codigo)
            }
            // É possível conferir os lançamentos mesmo sem alterar a classificação.
            LinkAcao {
                visible: pend.problema.codigo === "sem_classificacao"
                text: "Ver os lançamentos"
                onClicked: secao.abrirLinha("sem_classificacao")
            }
        }
    }
    component Lista: ListaBase {
        Layout.fillWidth: true
        footer: null
        interactive: contentHeight > height
        implicitHeight: Math.min(contentHeight, Tema.medida.linhaDupla * 8)
    }
    component Celula: Text {
        textFormat: Text.PlainText
        font: Tema.letra.corpo
        color: Tema.tintaNo(palette.window)
        horizontalAlignment: Text.AlignRight
        wrapMode: Text.Wrap
    }
    component TituloDoQuadro: Text {
        textFormat: Text.PlainText
        font: Tema.letra.tituloCartao
        color: Tema.tintaNo(palette.window)
        wrapMode: Text.Wrap
        Layout.fillWidth: true
    }

    Flickable {
        ArrastoLista {}
        SeguirFoco { rolagem: secao.areaDeLeitura }
        id: rolagem
        objectName: "rolagemDaDre"
        anchors.fill: parent
        anchors.leftMargin: -Tema.e3
        anchors.topMargin: -Tema.e3
        anchors.rightMargin: -Tema.e3
        clip: true
        // 016 T011 (D20, caso D): a folga do fim depois do conteúdo.
        contentHeight: corpo.y + corpo.implicitHeight + Tema.margem
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar {}
        FolgaDoFim { objectName: "fimDeRolagemDaDre"; y: corpo.y + corpo.implicitHeight }

        ColumnLayout {
            id: corpo
            x: Tema.e3
            y: Tema.e3
            width: rolagem.width - 2 * x
            spacing: Tema.e3

            // Nas vistas de dentro (o cálculo e as despesas) fica só a consulta das comissões, que não pode acabar ao trocar de vista.
            Linha {
                Layout.fillWidth: true
                TituloDoQuadro {
                    visible: secao.comCabecalho
                    text: "DRE gerencial · " + (secao.d?.periodo?.rotulo || "") + (secao.d?.vendedor ? " · " + secao.d.vendedor : "")
                }
                RowLayout {
                    visible: secao.comCabecalho
                    spacing: Tema.e2
                    Chip {
                        texto: secao.d?.estado === "completo" ? "Completo" : secao.d?.estado === "incompleto" ? "Falta informação" : "Sem dados"
                        funcao: secao.d?.estado === "completo" ? "certo" : secao.d?.estado === "incompleto" ? "atencao" : "neutro"
                    }
                    Chip { texto: secao.d?.periodo?.parcial ? "Em andamento" : "" }
                }
                Acao { visible: secao.comCabecalho; text: "Classificar categorias"; icone: "ajuste"; onClicked: classificar.abrir() }
                RowLayout {
                    visible: secao.comCabecalho
                    Acao { text: "Metas"; onClicked: metas.abrir() }
                    Acao { text: "Imprimir"; icone: "impressora"; onClicked: secao.imprimir() }
                }
                ConsultaComissoes {
                    acao: "resultados_comissoes"
                    proteger: [secao, detalhe]
                    Layout.alignment: Qt.AlignRight
                    onAtualizar: {
                        detalhe.close()
                        detalhe.d = null
                        secao.desp = null
                        secao.carregar()
                    }
                }
            }
            Apoio {
                visible: secao.d?.estado === "sem_dados"
                readonly property bool ehAviso: true
                ProtecaoAviso {}
                text: secao.d?.estadoTexto || ""
            }
            Pares {
                visible: !!secao.d && (!secao.vista || secao.calculo)
                ColumnLayout {
                    spacing: Tema.e3
                    Layout.fillWidth: true
                    Layout.preferredWidth: secao.calculo ? 5 : 7
                    Layout.alignment: Qt.AlignTop
                    TituloDoQuadro { visible: secao.calculo; text: "Como foi calculado" }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        CabecalhoLista {
                            id: cabecalho
                            visible: !linhas.estreita
                            colunasDaLista: [{titulo: "Linha"}, {titulo: "Sobre vendas", largura: Tema.medida.campo * 3, direita: true},
                                             {titulo: "Valor R$", largura: Tema.medida.linhaDupla * 2, direita: true}]
                            Layout.fillWidth: true
                        }
                        Lista {
                            id: linhas
                            objectName: "linhasDaDre"
                            readonly property bool estreita: Tema.estreito || width < Tema.medida.janelinha
                            model: secao.calculo ? secao.d?.linhas || [] : secao.d?.curta || secao.d?.linhas || []
                            delegate: LinhaBase {
                                id: linhaDre
                                required property var modelData
                                required property int index
                                readonly property string percentual: Tema.pct(modelData.percentual)
                                readonly property string valor: "R$ " + Tema.valor(modelData.valor)
                                // Com o olho fechado, nem a cor conta que a loja está no prejuízo.
                                readonly property bool prejuizo: !Tema.ocultarGrupo("resultados") && modelData.id === "resultado" && String(modelData.valor).startsWith("-")
                                ordemDaLinha: index
                                recebeTrave: !secao.calculo || modelData.detalhavel
                                nomeDaLinha: [modelData.nome, percentual, valor].filter(Boolean).join(", ")
                                onAbriuLinha: secao.verLinha(modelData)
                                fundoDaLinha: modelData.subtotal ? Tema.destaqueInicio : Tema.sombra(0)
                                ColumnLayout {
                                    spacing: Tema.e1
                                    Layout.fillWidth: true
                                    Celula {
                                        text: linhaDre.modelData.nome
                                        font: linhaDre.modelData.subtotal ? Tema.letra.tituloCartao : linhaDre.letraDoNome
                                        horizontalAlignment: Text.AlignLeft
                                        color: linhaDre.corDoNome
                                        Layout.fillWidth: true
                                    }
                                    Celula {
                                        visible: linhas.estreita
                                        text: [linhaDre.percentual, linhaDre.valor].filter(Boolean).join(" · ")
                                        color: linhaDre.prejuizo ? Tema.tintaNo(linhaDre.corDoFundo, Tema.erro) : linhaDre.corDoTexto
                                        Layout.fillWidth: true
                                    }
                                }
                                Celula {
                                    visible: !linhas.estreita
                                    text: linhaDre.percentual
                                    color: linhaDre.corDoApoio
                                    Layout.preferredWidth: cabecalho.colunasDaLista[1].largura
                                }
                                Celula {
                                    visible: !linhas.estreita
                                    text: linhaDre.valor
                                    font: linhaDre.modelData.subtotal ? Tema.letra.tituloCartao : Tema.letra.corpo
                                    color: linhaDre.prejuizo ? Tema.tintaNo(linhaDre.corDoFundo, Tema.erro) : linhaDre.corDoTexto
                                    Layout.preferredWidth: cabecalho.colunasDaLista[2].largura
                                }
                            }
                        }
                    }
                    Apoio {
                        visible: !secao.calculo
                        text: "Estimativa gerencial. Não substitui a contabilidade."
                    }
                    Apoio {
                        visible: secao.vendedor
                        text: "Despesas são da loja toda. Escolha Todos os vendedores para ver o resultado."
                    }
                    Repeater {
                        model: secao.calculo ? [] : secao.pendencias.slice(0, 1)
                        delegate: Pendencia { required property var modelData; problema: modelData }
                    }
                    LinkAcao {
                        visible: !secao.calculo && secao.pendencias.length > 1
                        text: "Ver o que falta"
                        onClicked: secao.mostrar("calculo")
                    }
                    Apoio {
                        visible: secao.calculo && !!secao.d?.margemBruta
                        text: secao.d ? "Margem bruta " + Tema.pct(secao.d.margemBruta)
                            + (secao.d.margemContribuicao ? "  ·  margem de contribuição " + Tema.pct(secao.d.margemContribuicao) : "") : ""
                    }
                    Faixa {
                        visible: secao.calculo
                        titulo: "Como os números foram feitos"
                        Layout.fillWidth: true
                        Apoio { text: secao.d?.base || "" }
                        Apoio {
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: secao.d?.estado !== "completo" }
                            text: secao.d?.estadoTexto || ""
                        }
                        Repeater {
                            model: secao.d?.avisos || []
                            delegate: Apoio {
                                required property var modelData
                                readonly property bool ehAviso: true
                                ProtecaoAviso {}
                                text: secao.sigilo(modelData)
                            }
                        }
                    }
                }
                Faixa {
                    visible: secao.calculo
                    titulo: "Pendências"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 4
                    Layout.alignment: Qt.AlignTop
                    Repeater {
                        model: secao.pendencias
                        delegate: Pendencia { required property var modelData; problema: modelData }
                    }
                    Apoio {
                        readonly property bool ehAviso: true
                        ProtecaoAviso { visible: secao.d?.estado === "sem_dados" }
                        visible: !secao.pendencias.length
                        text: secao.d?.estado === "sem_dados" ? secao.d.estadoTexto : "Nada falta. O resultado está completo com o que foi registrado."
                    }
                }
                Faixa {
                    visible: !secao.calculo
                    titulo: "Vendas no período"
                    espacamento: 0
                    preenchimento: Tema.e4
                    Layout.fillWidth: true
                    Layout.preferredWidth: 4
                    Layout.alignment: Qt.AlignTop
                    Repeater {
                        id: venda
                        readonly property var c: secao.d?.comercial || null
                        model: !c ? [] : [
                            ["Vendas", String(c.quantidade)],
                            ["Média por venda", c.ticket ? "R$ " + c.ticket : "—"],
                            ["Margem bruta", secao.d.margemBruta || "—"],
                            ["Peças por venda", c.itensPorVenda || "—"],
                            ["Descontos concedidos", "R$ " + c.descontos],
                            ["Devoluções", c.devolucoes + " · R$ " + c.devolucoesValor],
                            ["Vendas canceladas", c.canceladas + " · R$ " + c.canceladasValor],
                            ["Vendas líquidas", "R$ " + c.vendasLiquidas]
                        ]
                        delegate: LinhaRotuloValor {
                            required property var modelData
                            required property int index
                            rotulo: modelData[0]
                            valor: index === 2 ? Tema.pct(modelData[1]) : Tema.sigiloTexto(modelData[1])
                            Layout.fillWidth: true
                            Layout.preferredHeight: Tema.medio && !Tema.fino && implicitHeight === Tema.medida.rotuloValor ? Tema.medida.alvo : implicitHeight
                        }
                    }
                    Linha {
                        Layout.fillWidth: true
                        LinkAcao { text: "Comparar períodos"; onClicked: secao.mostrar("comparacao") }
                        Item { Layout.fillWidth: true }
                        LinkAcao { text: "Como foi calculado"; onClicked: secao.mostrar("calculo") }
                    }
                }
            }
            Pares {
                visible: secao.vista === "comparacao"
                Faixa {
                    titulo: "Comparação"
                    espacamento: Tema.e2
                    preenchimento: Tema.e4
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    Apoio { text: [secao.d?.periodo?.rotulo, secao.d?.comparacao?.rotulo].filter(Boolean).join(" · ") }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        CabecalhoLista {
                            id: cabVariacoes
                            visible: !variacoes.estreita
                            colunasDaLista: [{titulo: "Indicador"}, {titulo: "Atual", largura: Tema.medida.linha * 2, direita: true},
                                {titulo: "Anterior", largura: Tema.medida.linha * 2, direita: true},
                                {titulo: "Variação", largura: Tema.medida.campo * 2, direita: true}]
                            Layout.fillWidth: true
                        }
                        Lista {
                            id: variacoes
                            readonly property bool estreita: Tema.estreito || width < Tema.medida.janelinhaSenha + Tema.medida.linhaDupla
                            model: secao.d?.variacoes || []
                            soParaLer: true
                            delegate: LinhaBase {
                                id: varia
                                required property int index
                                required property var modelData
                                readonly property bool dinheiro: modelData.nome !== "Quantidade de vendas" && modelData.nome !== "Margem bruta"
                                function valor(s) {
                                    return !s ? "—" : dinheiro ? "R$ " + Tema.valor(s)
                                            : modelData.nome === "Margem bruta" ? Tema.pct(s) : s
                                }
                                readonly property string atual: valor(modelData.atual)
                                readonly property string anterior: valor(modelData.anterior)
                                readonly property string mudanca: Tema.pct(modelData.variacao) || "—"
                                readonly property string sentido: !modelData.variacao || modelData.variacao === "igual" || Tema.ocultarGrupo("resultados") ? ""
                                    : modelData.melhorou ? "melhor" : "pior"
                                ordemDaLinha: index
                                nomeDaLinha: [modelData.nome, atual, "antes " + anterior, mudanca, sentido].join(", ")
                                ColumnLayout {
                                    spacing: Tema.e1
                                    Layout.fillWidth: true
                                    Celula {
                                        text: varia.modelData.nome
                                        horizontalAlignment: Text.AlignLeft
                                        color: varia.corDoNome
                                        Layout.fillWidth: true
                                    }
                                    Apoio {
                                        visible: variacoes.estreita
                                        text: varia.atual + " · antes " + varia.anterior
                                        color: varia.corDoTexto
                                    }
                                }
                                Celula {
                                    visible: !variacoes.estreita
                                    text: varia.atual
                                    color: varia.corDoTexto
                                    Layout.preferredWidth: cabVariacoes.colunasDaLista[1].largura
                                }
                                Celula {
                                    visible: !variacoes.estreita
                                    text: varia.anterior
                                    color: varia.corDoTexto
                                    Layout.preferredWidth: cabVariacoes.colunasDaLista[2].largura
                                }
                                Celula {
                                    text: varia.mudanca
                                    // H17 (7.3): verde quando a mudança é boa (despesa que sobe é piora).
                                    color: !varia.sentido ? varia.corDoTexto : Tema.tintaNo(varia.corDoFundo, varia.modelData.melhorou ? Tema.verdeEscuro : Tema.erro)
                                    Layout.preferredWidth: cabVariacoes.colunasDaLista[3].largura
                                }
                            }
                        }
                    }
                    Apoio { visible: !!secao.d?.periodo?.parcial; text: "O período está em andamento." }
                    Apoio {
                        visible: !!secao.d && !secao.d.resultadoComparavel
                        text: "Despesas e resultado não se comparam aqui: os períodos não têm as mesmas contas mensais."
                    }
                }
                Faixa {
                    titulo: "Últimos 12 meses"
                    Layout.fillWidth: true
                    Layout.preferredWidth: 1
                    Layout.alignment: Qt.AlignTop
                    Apoio { text: "Vendas líquidas. Escolha uma barra para ver o resultado." }
                    GraficoBarras {
                        barras: secao.barrasSerie
                        mostrarValores: false
                        Layout.fillWidth: true
                    }
                }
            }
            LinkAcao {
                visible: secao.vista === "comparacao"
                text: "Ver despesas e tributos"
                onClicked: secao.mostrar("despesas")
            }
            Faixa {
                visible: secao.vista === "comparacao"
                Layout.fillWidth: true
                espacamento: Tema.e2
                Lista {
                    model: secao.serie.slice().reverse().filter(m => m.estado !== "antes")
                    soParaLer: true
                    delegate: LinhaBase {
                        id: mes
                        required property var modelData
                        required property int index
                        readonly property string vendas: modelData.estado === "sem_dados" ? "sem dados" : "vendas R$ " + Tema.valor(modelData.vendas)
                        readonly property string resultado: modelData.estado === "sem_dados" ? "" : "resultado R$ " + Tema.valor(modelData.resultado)
                        readonly property string estado: [modelData.estado === "incompleto" && "Falta informação", modelData.parcial && "Em andamento"].filter(Boolean).join(" · ")
                        ordemDaLinha: index
                        nomeDaLinha: [modelData.rotulo, vendas, resultado, estado].filter(Boolean).join(", ")
                        // BUG-20261120-OV4C: em janelas estreitas, quebra em duas linhas limpas sem sobreposição nem chip cortado.
                        GridLayout {
                            columns: Tema.estreito ? 1 : 4
                            columnSpacing: Tema.medida.vaoLinha
                            rowSpacing: Tema.e1
                            Layout.fillWidth: true
                            Celula { text: mes.modelData.rotulo; color: mes.corDoNome; font: Tema.letra.rotulo }
                            Celula { text: mes.vendas; color: mes.corDoTexto; Layout.fillWidth: true }
                            Celula { text: mes.resultado; color: mes.corDoTexto; Layout.fillWidth: true }
                            Flow {
                                Layout.preferredWidth: Tema.estreito ? 1 : Tema.medida.linha * 5
                                Layout.fillWidth: Tema.estreito
                                spacing: Tema.e1
                                Chip { texto: mes.modelData.estado === "incompleto" ? "Falta informação" : ""; funcao: "atencao" }
                                Chip { texto: mes.modelData.parcial ? "Em andamento" : "" }
                            }
                        }
                    }
                }
            }
            Faixa {
                visible: secao.vista === "despesas"
                Layout.fillWidth: true
                Linha {
                    Layout.fillWidth: true
                    TituloDoQuadro { text: "Despesas e tributos por categoria" }
                    Acao { text: "Classificar categorias"; onClicked: classificar.abrir() }
                }
                Apoio {
                    visible: secao.vendedor
                    text: "As despesas são da loja toda."
                }
                Lista {
                    objectName: "despesasDoPainel"
                    model: secao.desp?.categorias || []
                    delegate: LinhaRanking {
                        required property var modelData
                        required property int index
                        indice: index
                        item: ({ nome: modelData.categoria, detalhe: [modelData.grupo, modelData.quantidade &&
                                modelData.quantidade + (modelData.quantidade === 1 ? " lançamento" : " lançamentos")].filter(Boolean).join(" · "),
                                valor: modelData.valor, parte: modelData.parte, percentual: modelData.percentual || "" })
                        onAbrir: secao.abrirCategoria(modelData.categoria, modelData.grupo)
                    }
                }
                Apoio {
                    visible: !!secao.desp && !secao.desp.categorias.length
                    text: "Nenhuma despesa neste período."
                }
                Linha {
                    visible: !!secao.desp
                    Layout.fillWidth: true
                    TituloDoQuadro { text: "Total" }
                    Celula {
                        text: "R$ " + Tema.valor(secao.desp?.total)
                        font: Tema.letra.numero
                        color: Tema.tintaNo(palette.window, Tema.acao)
                    }
                }
            }
        }
    }

    Component.onCompleted: carregar()
}
