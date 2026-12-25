import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// O que comprar: as encomendas dos clientes (à parte) e a reposição do
// estoque, por prioridade, com a quantidade sugerida pelo ritmo de venda.
FocusScope {
    id: secao
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    readonly property var janela: ApplicationWindow.window
    property var dados: null
    property bool buscou: false
    // O topo (cartões, busca e filtros) rola junto com a lista onde ele tomaria quase toda a altura: no celular e na janela
    // estreita.
    readonly property bool topoRola: Tema.celular || Tema.fino
    property Item casaDoTopo: lugarDoTopo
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
            dados.encomendas.forEach(e => l.push({ tipo: "encomenda", e: e }))
        }
        if (dados.itens.length > 0) {
            l.push({ tipo: "titulo", texto: "Para o estoque", acao: false })
            dados.itens.forEach((p, i) => l.push({ tipo: "peca", p: p, i: i }))
        }
        return l
    }

    // A-1 da revisão do VIS2 (16/11/2026): no celular a busca fica dentro da lista (topoNaLista), e a lista, quando
    // troca o modelo, dá o foco à 1ª linha: a busca perdia o foco a cada recarga (200 ms depois da tecla), e só 1 ou 2
    // letras entravam. Se a busca tinha o foco, ele e o cursor voltam depois da troca (sem selecionar o texto).
    function carregar() {
        const comFoco = busca.entrada.activeFocus
        const cursor = busca.entrada.cursorPosition
        carregarDados()
        if (comFoco)
            Qt.callLater(() => {
                // A tela pode ter fechado antes de a vez acabar: aí nada dela existe mais.
                if (!busca || busca.entrada.activeFocus)
                    return
                busca.entrada.forceActiveFocus()
                busca.entrada.cursorPosition = Math.min(cursor, busca.entrada.text.length)
            })
    }
    // B-4 da revisão do VIS2: no celular, depois de uma ação numa linha a lista voltava ao começo (o topo ocupa a área
    // toda) e as linhas sumiam da vista. Nas recargas por ação, a lista volta à mesma LINHA (e não ao mesmo pixel: as
    // linhas têm alturas diferentes e são criadas sob demanda, e o mesmo contentY caía sete linhas adiante).
    function recarregarNoLugar() {
        // BUG-20261118-K2RV: distingue o cabeçalho (topo da seção) do vão de `spacing` entre duas linhas.
        let i = -1
        let deslocamento = -1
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
    function carregarDados() {
        const r = Api.chamar("estoque_sugestao", { texto: busca.texto })
        if (r.ok) {
            dados = r.dados
            if (!dias.entrada.activeFocus)
                dias.texto = String(r.dados.diasCompra)
        } else {
            janela.avisar(r.erro, "erro")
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
            janela.avisar(r.erro, "erro")
            return
        }
        janela.avisar(ids.length === 1 ? "Encomenda marcada como pedida." : ids.length + " encomendas marcadas como pedidas.", "ok")
        recarregarNoLugar()
    }
    function aoEsc() {
        if (busca.texto !== "") {
            busca.texto = ""
            carregar()
            return true
        }
        return false
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }

    ColumnLayout {
        anchors.fill: parent
        spacing: 12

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
            spacing: 12

            Linha {
                // T042: por cima da linha da barra de pesquisa logo abaixo: o halo da barra passa atrás, não por cima.
                z: 1
                colunasEstreito: 2
                spacing: 12
                Layout.fillWidth: true
                CartaoNumero {
                    rotulo: "Acabou"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.acabou) : ""
                    nota: "peças que vendem"
                    cor: Tema.cartaoDestaque
                    corValor: secao.dados && secao.dados.acabou > 0 ? Tema.vermelho : Tema.tinta
                }
                CartaoNumero {
                    rotulo: "Acabando"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.acabando) : ""
                    nota: secao.dados ? "antes de " + secao.dados.diasCompra + " dias" : ""
                }
                CartaoNumero {
                    rotulo: "Encomendas a pedir"
                    prefixo: ""
                    valor: secao.dados ? String(secao.dados.encomendas.length) : ""
                    corValor: Tema.verdeEscuro
                }
                CartaoNumero {
                    // OLHO-1: o custo some com o título com o olho fechado. R20 (DP-19) e M3 da revisão: para quem não
                    // vê os resultados, "—" e "só o gerente" (o padrão D-09).
                    readonly property bool pode: !!secao.dados && secao.dados.resultados === true
                    visible: !Tema.oculto
                    rotulo: "Custo estimado"
                    sensivel: pode
                    prefixo: pode ? "R$ " : ""
                    valor: secao.dados ? (pode ? secao.dados.custoTotal : "—") : ""
                    nota: secao.dados && !pode ? "só o gerente" : "sem as encomendas"
                }
            }

            Linha {
                spacing: 14
                Layout.fillWidth: true
                Campo {
                    id: busca
                    icone: "busca"
                    altura: 46
                    tamanhoFonte: 16
                    dica: "Filtrar por peça, código ou fornecedor"
                    Layout.fillWidth: true
                    onEditado: espera.restart()
                }
                Text {
                    text: "Comprar para"
                    color: Tema.tintaSuaveNo(palette.window)
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 15
                }
                Campo {
                    id: dias
                    numerico: true
                    maximo: 3
                    sufixo: "dias"
                    altura: 46
                    tamanhoFonte: 16
                    erro: secao.erroDias
                    Layout.preferredWidth: 120
                    onConfirmado: secao.salvarDias()
                    // Sair, e não o topo mudando de lugar com a pessoa ainda digitando.
                    onSaiu: if (!mudanca.mudando) secao.salvarDias()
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

        ListView {
            ArrastoLista {}
            id: lista
            // A geometria da lista para os roteiros (GEO:listaDoEstoque; R-5 da re-revisão 3).
            objectName: "listaDoEstoque"
            // T042: no celular, o topo (cartões e barra de pesquisa) rola dentro desta lista, que recorta o que passa da
            // borda (o halo da barra era cortado). A lista começa Tema.buscaAlcance antes e acaba depois, com essa margem
            // por dentro: o conteúdo fica no mesmo lugar e com a mesma largura (larguraUtil). No computador, nada muda.
            readonly property real folgaDoHalo: secao.topoRola ? Tema.buscaAlcance : 0
            readonly property real larguraUtil: width - 2 * folgaDoHalo
            Layout.leftMargin: -folgaDoHalo
            Layout.rightMargin: -folgaDoHalo
            leftMargin: folgaDoHalo
            rightMargin: folgaDoHalo
            // R11: se a folga muda com a seção aberta (girar o tablet, mudar o tamanho da janela), o conteúdo volta ao lugar.
            onFolgaDoHaloChanged: contentX = -folgaDoHalo
            header: secao.topoRola ? espacoDoTopo : null
            // 016 T011 (D20, caso C): no celular, o espaço do rodapé de sempre; no computador, a folga do fim.
            footer: Tema.celular ? espacoDoRodape : folgaDoFim
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.linhas
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: Loader {
                required property var modelData
                width: lista.larguraUtil
                sourceComponent: modelData.tipo === "titulo" ? cTitulo : modelData.tipo === "encomenda" ? cEncomenda : cPeca
                property var dado: modelData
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
        Nota {
            id: rodape
            // Fala das peças da lista: sem nenhuma, ficaria por cima do estado vazio.
            visible: !secao.vazia
            text: secao.dados ? "A quantidade sugerida é o ritmo de venda dos últimos " + secao.dados.janela + " dias para "
                                + secao.dados.diasCompra + " dias, menos o que já tem. Venda de encomenda não entra na conta." : ""
            font.pixelSize: 12
            Layout.fillWidth: true
        }
    }

    // ---------- Linhas ----------

    Component {
        id: cTitulo
        Item {
            readonly property var d: parent ? parent.dado : null
            readonly property bool mostraBotao: !!d && d.acao && secao.dados && secao.dados.encomendas.length > 1
            // BUG-20261118-3M90: em janela estreita (360 px), título e botão quebram em duas linhas sem cortar pela direita.
            readonly property bool empilhar: mostraBotao && width < 440
            implicitHeight: empilhar ? conteudoEmpilhado.implicitHeight + 8 : 38
            RowLayout {
                visible: !empilhar
                anchors.fill: parent
                anchors.leftMargin: 4
                anchors.rightMargin: 4
                Rotulo { text: d ? d.texto : ""; Layout.alignment: Qt.AlignBottom; Layout.bottomMargin: 4 }
                Item { Layout.fillWidth: true }
                Botao {
                    visible: mostraBotao
                    text: "Marcar todas como pedidas"
                    tipo: "discreto"
                    altura: 32
                    font.pixelSize: 14
                    // Decisão 2c do proprietário (18/11/2026, bug YVZ4): pede
                    // confirmação antes de marcar todas.
                    onClicked: {
                        const ids = secao.dados.encomendas.map(e => e.id)
                        secao.janela.confirmar("Marcar as " + ids.length + " encomendas como pedidas?",
                            "Todas as encomendas desta lista ficam como pedidas ao fornecedor.",
                            "Marcar todas", () => secao.pedidas(ids))
                    }
                }
            }
            ColumnLayout {
                id: conteudoEmpilhado
                visible: empilhar
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.verticalCenter: parent.verticalCenter
                anchors.leftMargin: 4
                anchors.rightMargin: 4
                spacing: 4
                Rotulo { text: d ? d.texto : ""; Layout.fillWidth: true }
                Botao {
                    visible: mostraBotao
                    text: "Marcar todas como pedidas"
                    tipo: "discreto"
                    altura: 32
                    font.pixelSize: 14
                    Layout.alignment: Qt.AlignLeft
                    onClicked: {
                        const ids = secao.dados.encomendas.map(e => e.id)
                        secao.janela.confirmar("Marcar as " + ids.length + " encomendas como pedidas?",
                            "Todas as encomendas desta lista ficam como pedidas ao fornecedor.",
                            "Marcar todas", () => secao.pedidas(ids))
                    }
                }
            }
        }
    }

    Component {
        id: cEncomenda
        SuperficieCartao {
            id: le
            readonly property var e: parent ? parent.dado.e : ({})
            implicitHeight: secao.topoRola ? 98 : 62
            radius: Tema.raio
            HoverHandler { id: sobreE }
            PressaoLinha { id: pressaoLinha1 }
            TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.linhaEscolhida = le.e.id } }
            // M-1 da revisão do VIS2: no celular, a linha em três andares, como Encomendas e Parados já fazem. As colunas
            // de largura fixa do computador tomavam a largura toda do celular, e o nome ficava com largura zero.
            ColumnLayout {
                visible: secao.topoRola
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                anchors.topMargin: 6
                anchors.bottomMargin: 6
                spacing: 0
                Text {
                    text: le.e.descricao
                    textFormat: Text.PlainText
                    color: Tema.tinta
                    font.family: Tema.titulo
                    font.weight: Font.Bold
                    font.pixelSize: 18
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                Text {
                    text: ["Nº " + le.e.numero + (le.e.caixa ? " (" + le.e.caixa + ")" : "") + " · " + le.e.cliente, le.e.desde, le.e.codigo ? "cód. " + le.e.codigo : "",
                           le.e.fornecedor ? le.e.fornecedor + (le.e.codigoFornecedor ? " (" + le.e.codigoFornecedor + ")" : "") : ""]
                          .filter(x => !!x).join("  ·  ")
                    textFormat: Text.PlainText
                    color: Tema.tintaSuave
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 13
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                RowLayout {
                    spacing: 10
                    Layout.fillWidth: true
                    Text {
                        text: "Comprar " + le.e.quantidade + " " + le.e.unidade
                        textFormat: Text.PlainText
                        color: Tema.verdeEscuro
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 16
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    Botao {
                        text: "Já pedi"
                        icone: "check"
                        tipo: "discreto"
                        altura: 36
                        onClicked: secao.pedidas([le.e.id])
                    }
                }
            }
            RowLayout {
                visible: !secao.topoRola
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 12
                spacing: 14
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Text {
                        text: le.e.descricao
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.titulo
                        font.weight: Font.Bold
                        font.pixelSize: 20
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                    Text {
                        text: ["Nº " + le.e.numero + (le.e.caixa ? " (" + le.e.caixa + ")" : "") + " · " + le.e.cliente, le.e.desde, le.e.codigo ? "cód. " + le.e.codigo : "",
                               le.e.fornecedor ? le.e.fornecedor + (le.e.codigoFornecedor ? " (" + le.e.codigoFornecedor + ")" : "") : ""]
                              .filter(x => !!x).join("  ·  ")
                        textFormat: Text.PlainText
                        color: Tema.tintaSuave
                        font.family: Tema.serifa
                        font.italic: true
                        font.pixelSize: 13
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
                Botao {
                    visible: (sobreE.hovered || secao.topoRola || secao.linhaEscolhida === le.e.id)
                    text: "Já pedi"
                    icone: "check"
                    tipo: "discreto"
                    altura: 36
                    onClicked: secao.pedidas([le.e.id])
                }
                Text {
                    text: "Comprar " + le.e.quantidade + " " + le.e.unidade
                    textFormat: Text.PlainText
                    color: Tema.verdeEscuro
                    font.family: Tema.texto
                    font.weight: Font.Bold
                    font.pixelSize: 17
                    horizontalAlignment: Text.AlignRight
                    Layout.preferredWidth: 170
                }
            }
        }
    }

    Component {
        id: cPeca
        Rectangle {
            id: lp
            readonly property var p: parent ? parent.dado.p : ({})
            readonly property int i: parent ? parent.dado.i : 0
            implicitHeight: secao.topoRola ? Math.max(100, andares.implicitHeight + 12) : 64
            radius: Tema.raio
            // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
            readonly property bool par: (i + 1) % 2 === 0
            color: Tema.faixa(lp.par)
            palette.window: Tema.superficie(color)
            // M-1 da revisão do VIS2: no celular, a linha em três andares, como Encomendas e Parados já fazem. As colunas
            // de largura fixa do computador tomavam a largura toda do celular, e o nome ficava com largura zero.
            ColumnLayout {
                id: andares
                visible: secao.topoRola
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 12
                anchors.topMargin: 6
                anchors.bottomMargin: 6
                spacing: 0
                Text {
                    text: lp.p.nome + (lp.p.marca ? " · " + lp.p.marca : "")
                    textFormat: Text.PlainText
                    color: Tema.tintaDaFaixa(lp.par)
                    font.family: Tema.titulo
                    font.weight: Font.Bold
                    font.pixelSize: 18
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                    PressaoLinha { id: pressaoLinha2 }
                    TapHandler { onTapped: p => { if (pressaoLinha2.clique(p)) secao.janela.abrir("TelaPeca", { produtoId: lp.p.produtoId }) } }
                }
                Text {
                    text: ["cód. " + lp.p.codigo, lp.p.fornecedor ? lp.p.fornecedor + (lp.p.codigoFornecedor ? " (" + lp.p.codigoFornecedor + ")" : "") : "",
                           lp.p.observacao].filter(x => !!x).join("  ·  ")
                    textFormat: Text.PlainText
                    color: Tema.tintaSuaveDaFaixa(lp.par)
                    font.family: Tema.serifa
                    font.italic: true
                    font.pixelSize: 13
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                RowLayout {
                    spacing: 8
                    Layout.fillWidth: true
                    Chip {
                        texto: lp.p.nomePrioridade
                        color: lp.p.prioridade === "acabou" ? Tema.rosa : Tema.papel
                        corTexto: lp.p.prioridade === "minimo" ? Tema.tintaSuave : Tema.vermelho
                    }
                    TextoEmPedacos {
                        // OLHO-1: com o olho fechado, o custo some da linha. Quando falta largura, quebra em vez de cortar o
                        // valor.
                        pedacos: [lp.p.tem, lp.p.ritmo, !!lp.p.custoTotal && lp.p.custoTotal !== "0,00" && !Tema.oculto ? "≈ R$ " + Tema.valor(lp.p.custoTotal) : ""]
                        separador: "\u00a0· "
                        color: Tema.tintaSuaveDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.pixelSize: 12
                        maximumLineCount: 3
                        Layout.fillWidth: true
                    }
                    Text {
                        text: "Comprar " + lp.p.sugerido + " " + lp.p.unidade
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 15
                    }
                }
            }
            RowLayout {
                visible: !secao.topoRola
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 16
                spacing: 14
                Item {
                    Layout.preferredWidth: 132
                    implicitHeight: 26
                    Chip {
                        anchors.verticalCenter: parent.verticalCenter
                        texto: lp.p.nomePrioridade
                        color: lp.p.prioridade === "acabou" ? Tema.rosa : Tema.papel
                        corTexto: lp.p.prioridade === "minimo" ? Tema.tintaSuave : Tema.vermelho
                    }
                }
                ColumnLayout {
                    spacing: 0
                    Layout.fillWidth: true
                    Text {
                        text: lp.p.nome + (lp.p.marca ? " · " + lp.p.marca : "")
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(lp.par)
                        font.family: Tema.titulo
                        font.weight: Font.Bold
                        font.pixelSize: 20
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                        PressaoLinha { id: pressaoLinha3 }
                        TapHandler { onTapped: p => { if (pressaoLinha3.clique(p)) secao.janela.abrir("TelaPeca", { produtoId: lp.p.produtoId }) } }
                        HoverHandler { cursorShape: Qt.PointingHandCursor }
                    }
                    Text {
                        text: ["cód. " + lp.p.codigo, lp.p.fornecedor ? lp.p.fornecedor + (lp.p.codigoFornecedor ? " (" + lp.p.codigoFornecedor + ")" : "") : "",
                               lp.p.observacao].filter(x => !!x).join("  ·  ")
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveDaFaixa(lp.par)
                        font.family: Tema.serifa
                        font.italic: true
                        font.pixelSize: 13
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }
                }
                ColumnLayout {
                    spacing: 0
                    Layout.preferredWidth: 150
                    Text {
                        text: lp.p.tem
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.weight: Font.DemiBold
                        font.pixelSize: 14
                        Layout.alignment: Qt.AlignRight
                    }
                    Text {
                        text: lp.p.ritmo
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.pixelSize: 12
                        Layout.alignment: Qt.AlignRight
                    }
                }
                ColumnLayout {
                    spacing: 0
                    Layout.preferredWidth: 150
                    Text {
                        text: "Comprar " + lp.p.sugerido + " " + lp.p.unidade
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 17
                        Layout.alignment: Qt.AlignRight
                    }
                    Text {
                        // OLHO-1: com o olho fechado, o custo some com o rótulo. R20: sem o custo (quem não vê os
                        // resultados), nada de "R$" solto.
                        visible: !Tema.oculto && !!lp.p.custoTotal
                        text: lp.p.custoTotal !== "0,00" ? "≈ R$ " + Tema.valor(lp.p.custoTotal) : "sem custo"
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveDaFaixa(lp.par)
                        font.family: Tema.texto
                        font.pixelSize: 12
                        Layout.alignment: Qt.AlignRight
                    }
                }
            }
        }
    }

    // I8 (VIS-C8-02, 15/11/2026): no celular, o cabeçalho fixo da tela tomava quase toda a altura e a lista ficava
    // com poucos dp (as linhas e o estado vazio escondidos). Lá, o topo desta seção (cartões, busca e filtros) rola
    // junto com a lista: fica dentro dela, no lugar do cabeçalho (`espacoDoTopo`). Também na janela estreita. As
    // linhas continuam sob demanda (o ListView só cria as que aparecem), mesmo com milhares de peças.
    Component {
        id: espacoDoTopo
        Item { width: lista.larguraUtil; height: topo.implicitHeight + 12 }
    }
    // A nota de rodapé também vai para dentro da lista (no fim), no celular: fora dela, tomava altura e ficava
    // por cima das linhas cortadas na borda.
    // 016 T011 (D20, caso C): no computador, a nota de rodapé também fica dentro da lista, no fim, e a folga vem
    // depois dela. Fora da lista, a nota tomava a faixa de baixo e a lista não chegava à borda.
    Component {
        id: folgaDoFim
        Column {
            width: lista.larguraUtil
            Item { width: parent.width; height: rodape.implicitHeight + 12 }
            FolgaDoFim { objectName: "fimDeListaDoEstoque"; width: parent.width }
        }
    }
    Component {
        id: espacoDoRodape
        Item { width: lista.larguraUtil; height: rodape.implicitHeight + 12 }
    }
    function rodapeNaLista() {
        rodape.parent = lista.contentItem
        rodape.x = 0
        rodape.width = Qt.binding(() => lista.larguraUtil)
        rodape.y = Qt.binding(() => lista.footerItem ? lista.footerItem.y + 12 : 0)
    }
    // Mudar de lugar tiraria o foco de quem está no topo (busca, dias, pílula): ele fica onde estava, com o cursor.
    MudarDeLugar { id: mudanca }
    function topoNaLista() {
        mudanca.levar(topo, () => casaDoTopo = topoRola ? lista.contentItem : lugarDoTopo)
    }
    onTopoRolaChanged: {
        topoNaLista()
        Qt.callLater(lista.positionViewAtBeginning)
    }

    Component.onCompleted: {
        rodapeNaLista()
        topoNaLista()
        carregar()
        busca.focar()
    }
}
