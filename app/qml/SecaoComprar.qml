import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// O que comprar: as encomendas dos clientes (à parte) e a reposição do
// estoque, por prioridade, com a quantidade sugerida pelo ritmo de venda.
ListaDoEstoque {
    id: secao
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    signal verEncomendas(string id)
    // Com o olho fechado some o custo com o título dele (dono, 24/11).
    readonly property bool custo: dados?.resultados === true && !Tema.ocultarGrupo("resultados")
    readonly property bool compacto: width < Tema.medida.janelinhaMaxima
    readonly property real fornecedor: Math.round(width * 0.16)
    readonly property real estoque: Tema.medida.linhaDupla * 2
    readonly property real quantidade: Tema.medida.linhaDupla + Tema.e5
    readonly property real total: custo ? Tema.medida.linhaDupla * 2 : dados?.encomendas.length ? quantidade : 0
    property var dados: null
    property bool buscou: false
    campoDaBusca: busca
    function retomarBuscas(memoria) {
        if (memoria.mostrar(busca, "comprar", ""))
            carregar()
    }
    listaDeItens: lista
    topoDaBusca: topo
    lugarFixo: lugarDoTopo
    rodapeDaLista: rodape
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : "Nada para comprar agora"
    readonly property string textoDoVazio: busca.texto !== "" ? "" :
        "O Rustinho olha o que cada peça vendeu nos últimos 90 dias e avisa aqui o que vai faltar. "
        + "Peça com estoque mínimo no cadastro também aparece quando fica abaixo dele."
    property string erroDias: ""

    // Uma lista só: títulos, encomendas e peças.
    readonly property var linhas: {
        if (!dados)
            return []
        const l = []
        if (dados.encomendas.length > 0) {
            l.push({ tipo: "titulo", texto: "Encomendas de clientes", acao: true })
            dados.encomendas.forEach(e => l.push({ tipo: "encomenda", e: e, id: e.id }))
        }
        if (dados.itens.length > 0) {
            if (dados.encomendas.length > 0)
                l.push({ tipo: "titulo", texto: "Para o estoque", acao: false })
            dados.itens.forEach((p, i) => l.push({ tipo: "peca", p: p, i: i, id: p.produtoId }))
        }
        return l
    }

    // B-4 da revisão do VIS2: no celular, depois de uma ação numa linha a lista voltava ao começo (o topo ocupa a área
    // toda) e as linhas sumiam da vista. Nas recargas por ação, a lista volta à mesma LINHA (e não ao mesmo pixel: as
    // linhas têm alturas diferentes e são criadas sob demanda, e o mesmo contentY caía sete linhas adiante).
    function recarregarNoLugar() {
        // BUG-20261118-K2RV: distingue o cabeçalho (topo da seção) do vão de `spacing` entre duas linhas.
        let i = -1
        let deslocamento = -1
        if (!topoRola) {
            lista.refazerNoLugar(carregar)
            return
        }
        if (topoRola) {
            const fimTopo = lista.headerItem ? lista.headerItem.y + lista.headerItem.height : lista.originY
            if (lista.contentY < fimTopo - 1) {
                deslocamento = lista.contentY - lista.originY
            } else {
                i = lista.indexAt(lista.width / 2, lista.contentY + 1)
                if (i < 0)
                    i = lista.indexAt(lista.width / 2, lista.contentY + lista.spacing + 4)
            }
        }
        carregar()
        // Preservação silenciosa de posição após recarga do modelo (não é navegação para novo alvo).
        if (i >= 0)
            Qt.callLater(() => { if (lista) lista.positionViewAtIndex(Math.min(i, lista.count - 1), ListView.Beginning) })
        else if (deslocamento > 0)
            Qt.callLater(() => {
                if (lista)
                    lista.contentY = lista.originY + Math.min(deslocamento, Math.max(0, lista.contentHeight - lista.height))
            })
    }
    onConsultar: {
        const r = Api.chamar("estoque_sugestao", { texto: busca.texto })
        if (r.ok) {
            dados = r.dados
            if (!dias.entrada.activeFocus)
                dias.texto = String(r.dados.diasCompra)
        } else {
            ServicosDaTela.avisar(r.erro, "erro")
        }
        buscou = true
    }
    function salvarDias() {
        if (!dados || dias.texto === String(dados.diasCompra))
            return
        const r = Api.chamar("estoque_dias", { qual: "compra", dias: dias.texto })
        erroDias = r.ok ? "" : r.erro
        if (r.ok)
            carregar()
    }
    function pedidas(ids) {
        const r = Api.gravar("encomenda_pedir", { ids: ids })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        ServicosDaTela.avisar(ids.length === 1 ? "Encomenda marcada como pedida." : ids.length + " encomendas marcadas como pedidas.", "ok")
        recarregarNoLugar()
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    ColumnLayout {
        anchors.fill: parent
        spacing: Tema.e3

        // Onde o topo fica quando não rola com a lista (topoNaLista).
        Item {
            id: lugarDoTopo
            // Pelo lugar, e não por `topoRola`: assim o topo só some depois de mudar (MudarDeLugar), com o foco junto.
            visible: secao.casaDoTopo === lugarDoTopo
            implicitHeight: topo.implicitHeight
            Layout.fillWidth: true
        }
        ColumnLayout {
            id: topo
            // Fora do arranjo da seção, com a altura natural dele (B-1 da revisão do VIS2).
            parent: secao.casaDoTopo
            width: secao.topoRola ? lista.larguraUtil : lugarDoTopo.width
            height: implicitHeight
            y: secao.topoRola && lista.headerItem ? lista.headerItem.y : 0
            spacing: Tema.e3

            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                colunasEstreito: 2
                spacing: Tema.e3
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Acabou"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.acabou) : ""
                    nota: "peças que vendem"
                    emDestaque: true
                    corValor: secao.dados && secao.dados.acabou > 0 ? Tema.acao : Tema.tinta
                }
                CartaoNumero {
                    rotulo: "Acabando"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.acabando) : ""
                    nota: secao.dados ? "antes de " + secao.dados.diasCompra + " dias" : ""
                }
                CartaoNumero {
                    activeFocusOnTab: true
                    focoDoCartao: activeFocus
                    Accessible.role: Accessible.Button
                    Accessible.name: rotulo + ", " + valor
                    Accessible.onPressAction: secao.verEncomendas("")
                    Keys.onReturnPressed: secao.verEncomendas("")
                    Keys.onEnterPressed: secao.verEncomendas("")
                    Keys.onSpacePressed: secao.verEncomendas("")
                    HoverHandler { cursorShape: Qt.PointingHandCursor }
                    PressaoLinha { id: pressao }
                    TapHandler { onTapped: p => { if (pressao.clique(p)) secao.verEncomendas("") } }
                    rotulo: "Encomendas a pedir"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.encomendas.length) : ""
                    corValor: Tema.verdeEscuro
                }
                CartaoNumero {
                    // R20 (DP-19) e M3 da revisão: para quem não
                    // vê os resultados, "—" e "só o gerente" (o padrão D-09).
                    readonly property bool pode: !!secao.dados && secao.dados.resultados === true
                    visible: pode ? !Tema.ocultarGrupo("resultados") : !Tema.oculto
                    rotulo: "Custo estimado"
                    sensivel: pode
                    prefixo: pode ? "R$ " : ""
                    valor: secao.dados ? (pode ? secao.dados.custoTotal : "—") : ""
                    nota: secao.dados && !pode ? "só o gerente" : "sem as encomendas"
                }
            }

            GridLayout {
                Layout.fillWidth: true
                columns: Tema.fino ? 1 : width < Tema.medida.janelinhaMaxima || (todas.visible && width < Tema.medida.janelinha * 2) ? 2 : 3
                columnSpacing: Tema.e3
                rowSpacing: Tema.e2
                RowLayout {
                    z: 1
                    spacing: Tema.e2
                    Rotulo { text: "Comprar para" }
                    Pilulas {
                        nome: "Comprar para"
                        pequenas: true
                        modelo: [{ id: "7", nome: "7 dias" }, { id: "15", nome: "15 dias" }, { id: "30", nome: "30 dias" }]
                        atual: dias.texto
                        onEscolhido: id => { dias.texto = id; secao.salvarDias() }
                    }
                    Campo {
                        id: dias
                        numerico: true
                        maximo: 3
                        sufixo: "dias"
                        dica: "Outro"
                        erro: secao.erroDias
                        Layout.preferredWidth: Tema.medida.linhaDupla + Tema.e5
                        onConfirmado: secao.salvarDias()
                        // Sair, e não o topo mudando de lugar com a pessoa ainda digitando.
                        onSaiu: if (!secao.movendoTopo) secao.salvarDias()
                    }
                }
                Campo {
                    id: busca
                    icone: "busca"
                    dica: "Filtrar por peça, código ou fornecedor"
                    Layout.fillWidth: true
                    Layout.preferredWidth: Tema.medida.janelinhaLista / 2
                    onEditado: espera.restart()
                }
                Botao {
                    id: todas
                    visible: !!secao.dados && secao.dados.encomendas.length > 1
                    text: "Marcar todas as encomendas como pedidas"
                    tipo: "secundario"
                    pequeno: true
                    icone: "check"
                    Layout.alignment: Qt.AlignRight
                    // Decisão 2c do proprietário (18/11/2026, bug YVZ4): pede
                    // confirmação antes de marcar todas.
                    onClicked: {
                        const ids = secao.dados.encomendas.map(e => e.id)
                        ServicosDaTela.confirmar("Marcar as " + ids.length + " encomendas como pedidas?",
                            "Todas as encomendas desta lista ficam como pedidas ao fornecedor.",
                            "Marcar todas", () => secao.pedidas(ids))
                    }
                }
            }

            EstadoVazio {
                visible: secao.vazia && secao.topoRola
                titulo: secao.tituloDoVazio
                texto: secao.textoDoVazio
                Layout.fillWidth: true
                Layout.topMargin: 20
            }
        }

        QuadroDaLoja {
            compacto: secao.compacto
            halo: lista.folgaDoHalo
            colunas: [{ titulo: "Peça" }, { titulo: "Fornecedor", largura: secao.fornecedor },
                      { titulo: "Estoque", largura: secao.estoque, direita: true },
                      { titulo: "Mínimo", largura: Tema.medida.linhaDupla, direita: true },
                      { titulo: "Comprar", largura: secao.quantidade, direita: true }].concat(secao.total
                      ? [{ titulo: secao.custo ? "Custo estimado" : "", largura: secao.total, direita: true }] : [])
            ListaBase {
                anchors.fill: parent
                id: lista
                // A geometria da lista para os roteiros (GEO:listaDoEstoque; R-5 da re-revisão 3).
                objectName: "listaDoEstoque"
                // T042: no celular, o topo (cartões e barra de pesquisa) rola dentro desta lista, que recorta o que passa da
                // borda (o halo da barra era cortado). A lista começa Tema.buscaAlcance antes e acaba depois, com essa margem
                // por dentro: o conteúdo fica no mesmo lugar e com a mesma largura (larguraUtil). No computador, nada muda.
                readonly property real folgaDoHalo: secao.topoRola ? Tema.buscaAlcance : 0
                readonly property real larguraUtil: width - 2 * folgaDoHalo
                leftMargin: folgaDoHalo
                rightMargin: folgaDoHalo
                // R11: se a folga muda com a seção aberta (girar o tablet, mudar o tamanho da janela), o conteúdo volta ao lugar.
                onFolgaDoHaloChanged: contentX = -folgaDoHalo
                header: secao.topoRola ? espacoDoTopo : null
                // 016 T011 (D20, caso C): no celular, o espaço do rodapé de sempre; no computador, a folga do fim.
                footer: Tema.celular ? espacoDoRodape : folgaDoFim
                model: secao.linhas
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    ordemDaLinha: index
                    width: lista.larguraUtil
                    readonly property var p: modelData.p || modelData.e || ({})
                    readonly property bool pedido: modelData.tipo === "encomenda"
                    readonly property bool item: modelData.tipo === "peca"
                    readonly property string custo: !item || !secao.custo ? "" : p.custoTotal !== "0,00" ? "≈ R$ " + Tema.valor(p.custoTotal) : "sem custo"
                    readonly property string comprar: recebeTrave ? (pedido ? p.quantidade : p.sugerido) + " " + p.unidade : ""
                    readonly property string detalhe: pedido
                        ? ["Encomenda " + p.numero + (p.caixa ? " (" + p.caixa + ")" : ""), p.cliente, p.desde, p.codigo].filter(Boolean).join(" · ")
                        : [p.codigo, p.marca, p.ritmo, p.observacao].filter(Boolean).join(" · ")
                    readonly property string dados: [detalhe, p.fornecedor, p.codigoFornecedor, p.tem, p.nomePrioridade,
                        p.local, p.vendido, comprar ? "Comprar " + comprar : "", custo].filter(Boolean).join(" · ")
                    recebeTrave: item || pedido
                    duasLinhas: recebeTrave
                    implicitHeight: recebeTrave ? Math.max(Tema.medida.linhaDupla, nome.implicitHeight + Tema.e4) : Tema.medida.subaba
                    nomeDaLinha: recebeTrave ? nome.titulo + ", " + dados : modelData.texto
                    onAbriuLinha: {
                        if (pedido) secao.verEncomendas(p.id)
                        else if (item) ServicosDaTela.abrir("TelaPeca", { produtoId: p.produtoId })
                    }
                    ColunaDaLoja {
                        id: nome
                        letra: linha.recebeTrave ? Tema.letra.lista : Tema.letra.rotulo
                        titulo: linha.pedido ? linha.p.descricao : linha.item ? linha.p.nome : linha.modelData.texto
                        apoio: !linha.recebeTrave ? "" : secao.compacto ? linha.dados : linha.detalhe
                        quebrar: secao.compacto
                        dica: linha.nomeDaLinha
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && linha.recebeTrave
                        largura: secao.fornecedor
                        titulo: linha.p.fornecedor || ""
                        apoio: linha.p.codigoFornecedor || ""
                    }
                    ColumnLayout {
                        visible: !secao.compacto && linha.recebeTrave
                        Layout.preferredWidth: secao.estoque
                        spacing: 0
                        Text {
                            Layout.alignment: Qt.AlignRight
                            textFormat: Text.PlainText
                            text: linha.item ? linha.p.estoque + " " + linha.p.unidade : ""
                            font: Tema.letra.lista
                            color: linha.corDoTexto
                        }
                        Chip {
                            Layout.alignment: Qt.AlignRight
                            texto: linha.p.nomePrioridade || ""
                            funcao: linha.p.prioridade === "acabou" ? "erro" : linha.p.prioridade === "minimo" ? "neutro" : "atencao"
                        }
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && linha.recebeTrave
                        largura: Tema.medida.linhaDupla
                        direita: true
                        titulo: linha.p.minimo || ""
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && linha.recebeTrave
                        largura: secao.quantidade
                        direita: true
                        tinta: Tema.acao
                        titulo: linha.comprar
                    }
                    ColunaDaLoja {
                        visible: !secao.compacto && linha.item && secao.total > 0
                        largura: secao.total
                        direita: true
                        titulo: linha.custo
                    }
                    larguraDosBotoes: pedido ? (secao.compacto ? pedir.implicitWidth : secao.total) : 0
                    botoesDaLinha: Botao {
                        id: pedir
                        visible: linha.pedido
                        pequeno: true
                        tipo: "secundario"
                        text: "Já pedi"
                        onClicked: secao.pedidas([linha.p.id])
                    }
                }
                // Com o topo rolando junto, o estado vazio vem no fim dele.
                VazioDaLista {
                    parent: lista
                    anchors.fill: parent
                    visible: secao.vazia && !secao.topoRola
                    titulo: secao.tituloDoVazio
                    texto: secao.textoDoVazio
                }
            }
        }
        Nota {
            id: rodape
            parent: lista.contentItem
            // Fala das peças da lista: sem nenhuma, ficaria por cima do estado vazio.
            visible: !secao.vazia
            text: secao.dados ? "A quantidade sugerida é o ritmo de venda dos últimos " + secao.dados.diasDeVenda + " dias para "
                                + secao.dados.diasCompra + " dias, menos o que já tem. Venda de encomenda não entra na conta." : ""
            font.pixelSize: Tema.letra.apoio.pixelSize
            Layout.fillWidth: true
        }
    }

    // I8 (VIS-C8-02, 15/11/2026): no celular, o cabeçalho fixo da tela tomava quase toda a altura e a lista ficava
    // com poucos dp (as linhas e o estado vazio escondidos). Lá, o topo desta seção (cartões, busca e filtros) rola
    // junto com a lista: fica dentro dela, no lugar do cabeçalho (`espacoDoTopo`). Também na janela estreita. As
    // linhas continuam sob demanda (o ListView só cria as que aparecem), mesmo com milhares de peças.
    Component {
        id: espacoDoTopo
        Item { width: lista.larguraUtil; height: topo.implicitHeight + Tema.e3 }
    }
    // A nota de rodapé também vai para dentro da lista (no fim), no celular: fora dela, tomava altura e ficava
    // por cima das linhas cortadas na borda.
    // 016 T011 (D20, caso C): no computador, a nota de rodapé também fica dentro da lista, no fim, e a folga vem
    // depois dela. Fora da lista, a nota tomava a faixa de baixo e a lista não chegava à borda.
    Component {
        id: folgaDoFim
        Column {
            width: lista.larguraUtil
            Item { width: parent.width; height: rodape.implicitHeight + Tema.e3 }
            FolgaDoFim { objectName: "fimDeListaDoEstoque"; width: parent.width }
        }
    }
    Component {
        id: espacoDoRodape
        Item { width: lista.larguraUtil; height: rodape.implicitHeight + Tema.e3 }
    }
}
