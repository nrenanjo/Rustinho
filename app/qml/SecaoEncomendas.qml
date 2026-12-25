import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Encomendas de clientes: falta pedir → pedida → chegou (avisar no
// WhatsApp) → entregue. Cada linha mostra o próximo passo.
FocusScope {
    id: secao
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").

    property alias listaK2: lista
    property var k2: null
    function instalarK2(modo,log) {
        if (k2) return
        k2 = {modo,log, b:false, inicio:null, indice:0}
        painelChanged.connect(() => log("painel"))
        linhaEscolhidaChanged.connect(() => log("escolha"))
        lista.countChanged.connect(() => log("count"))
        lista.currentIndexChanged.connect(() => log("indice"))
        lista.contentYChanged.connect(() => log("y"))
        lista.movingChanged.connect(() => log("moving"))
        lista.draggingChanged.connect(() => log("dragging"))
        lista.flickingChanged.connect(() => log("flicking"))
        log("lista")
    }
    function reterK2(tipo,fn) {
        if (!k2.b || !k2.modo.startsWith(tipo+"-") || k2.liberado) return false
        k2.fn = fn
        k2.log("retido",tipo)
        return true
    }
    function prepararK2() {
        lista.forceLayout()
        const m = k2.modo
        if (m.startsWith("HF-")) lista.contentY = lista.itemAtIndex(0).y
        if (m.startsWith("linha-")) lista.contentY = lista.itemAtIndex(1).y
        if (m.startsWith("pixel-")) lista.contentY = lista.originY+24
        if (m === "HC2") {
            lista.positionViewAtEnd()
            lista.contentY -= 36
        }
        k2.log("pronto")
    }
    function entradaK2(t,a,b) {
        const k = k2
        if (!k || !k.b) return
        if (k.modo === "B4" && t === "tecla" && (a === Qt.Key_F6 || a === Qt.Key_F7)) {
            if (a === Qt.Key_F6) lista.contentY = lista.originY+24
            else lista.positionViewAtIndex(2,ListView.Beginning)
            k.log("guardar",a)
            recarregarNoLugar()
        }
        if (k.modo === "R11" && t === "tecla") {
            if (a === Qt.Key_F8 || a === Qt.Key_F9) {
                const i = Math.floor(k.indice++ / 2)
                lista.positionViewAtIndex(i,ListView.Beginning)
                lista.forceLayout()
                const alvo = lista.itemAtIndex(i)
                linhaEscolhida = ""
                k.vizinho = alvo.nextItemInFocusChain(a === Qt.Key_F9)
                k.vizinho.forceActiveFocus()
                alvo.nomearK2()
                lista.contentY = alvo.y+20
                k.alvo = alvo
                k.log("parcial",alvo.e.id,k.vizinho.activeFocus)
            } else if (k.alvo && (a === Qt.Key_Tab || a === Qt.Key_Backtab)) {
                k.log("concorrente")
                k.alvo.forceActiveFocus(Qt.OtherFocusReason)
                k.log("automatico")
                k.vizinho.forceActiveFocus()
                linhaEscolhida = ""
                k.alvo = null
                k.log("navegar")
            }
        }
        if (!k.fn) return
        if (t === "aperta" && a === 40) k.inicio = b
        if (k.inicio === null) return
        if ((k.modo.endsWith("-fim") && t === "move" && b === k.inicio-250)
                || (k.modo.endsWith("-solto") && t === "solta")) {
            Qt.callLater(() => {
                if (!k.fn) return
                const fn = k.fn
                k.fn = null
                k.liberado = true
                k.y = lista.contentY
                k.log("entrega")
                fn()
                k.log("entregue")
            })
        }
    }
    // O arrasto cancela as reposições desta recarga, inclusive após soltar.
    readonly property bool desktop: Qt.platform.os !== "android" && Qt.platform.os !== "ios"
        && (!Tema.simularCelular || (Tema.largura === 360 && Tema.altura === 780))
    property int geracao: 0
    property int cancelada: -1
    property string linhaEscolhida: ""
    readonly property var janela: ApplicationWindow.window
    property var painel: null
    property string quais: "abertas"
    property bool buscou: false
    // O topo (cartões, busca e filtros) rola junto com a lista onde ele tomaria quase toda a altura: no celular e na janela
    // estreita.
    readonly property bool topoRola: Tema.celular || Tema.fino
    property Item casaDoTopo: lugarDoTopo
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : "Nenhuma encomenda em andamento"
    readonly property string textoDoVazio: busca.texto !== "" ? "" :
        "Cliente pagou (tudo ou um sinal)? Em Vender, marque “Encomendar” na peça sem estoque. "
        + "Vai pagar quando chegar? Use “Nova encomenda”, aqui em cima."
    // 10a (C8, dev3.3): a encomenda que a notificação pediu ("encomenda:<id>"):
    // a linha fica escolhida (com as ações à vista) e destacada. Só mostra.
    property string alvo: ""

    // A-1 da revisão do VIS2 (16/11/2026): no celular a busca fica dentro da lista (topoNaLista), e a lista, quando
    // troca o modelo, dá o foco à 1ª linha: a busca perdia o foco a cada recarga (200 ms depois da tecla), e só 1 ou 2
    // letras entravam. Se a busca tinha o foco, ele e o cursor voltam depois da troca (sem selecionar o texto).
    function carregar() {
        if (desktop) {
            ++geracao
            if (lista.dragging) cancelada = geracao
        }
        const comFoco = busca.entrada.activeFocus
        const cursor = busca.entrada.cursorPosition
        carregarDados()
        if (comFoco && k2) k2.log("agendaBusca",cursor)
        if (comFoco)
            Qt.callLater(() => {
                // A tela pode ter fechado antes de a vez acabar: aí nada dela existe mais.
                if (!busca) return
                if (k2) k2.log("executaBusca",cursor,busca.entrada.activeFocus)
                if (busca.entrada.activeFocus)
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
        if (k2 && k2.b) {
            if (k2.modo.startsWith("linha-")) { i = 1; deslocamento = -1 }
            if (k2.modo.startsWith("pixel-")) { i = -1; deslocamento = 24 }
            if (i >= 0 || deslocamento > 0) k2.log("agenda",i,deslocamento)
        }
        const versao = geracao
        // Preservação silenciosa de posição após recarga do modelo (não é navegação para novo alvo;
        // evita esmaecimento/animação indesejada e mantém K1-K5 em telas_lista_que_muda).
        if (i >= 0)
            Qt.callLater(function reporlinha() {
                if (!lista) return
                if (k2) k2.log("executa","linha",i)
                if (k2 && reterK2("linha",reporlinha)) return
                if (secao.desktop && (versao !== secao.geracao || versao === secao.cancelada)) return
                if (k2) k2.log("abre","linha",i)
                lista.positionViewAtIndex(Math.min(i, lista.count - 1), ListView.Beginning)
                if (k2) k2.log("fecha","linha",i)
            })
        else if (deslocamento > 0)
            Qt.callLater(function reporpixel() {
                if (!lista) return
                if (k2) k2.log("executa","pixel",deslocamento)
                if (k2 && reterK2("pixel",reporpixel)) return
                if (secao.desktop && (versao !== secao.geracao || versao === secao.cancelada)) return
                if (k2) k2.log("abre","pixel",deslocamento)
                lista.contentY = lista.originY + Math.min(deslocamento, Math.max(0, lista.contentHeight - lista.height))
                if (k2) k2.log("fecha","pixel",deslocamento)
            })
        if (k2 && k2.b && k2.modo !== "natural") Qt.callLater(prepararK2)
    }
    function carregarDados() {
        const r = Api.chamar("encomendas_painel", { texto: busca.texto, quais: quais })
        if (r.ok) {
            if (!k2 || !reterK2("HF",() => {
                lista.highlightFollowsCurrentItem = false
                k2.trocando = true
                painel = r.dados
            })) painel = r.dados
        }
        else
            janela.avisar(r.erro, "erro")
        buscou = true
        if (alvo.indexOf("encomenda:") === 0)
            Qt.callLater(mostrarAlvo)
    }
    function mostrarAlvo() {
        const id = alvo.slice("encomenda:".length)
        alvo = ""
        const i = painel ? painel.encomendas.findIndex(e => e.id === id) : -1
        if (i < 0)
            return
        linhaEscolhida = id
        const destacarLinha = () => {
            const it = lista.itemAtIndex(i)
            if (it)
                janela.destacarAlvo(it, lista)
        }
        if (janela && typeof janela.rolarAteIndice === "function") {
            janela.rolarAteIndice(lista, i, ListView.Contain, destacarLinha)
        } else {
            lista.positionViewAtIndex(i, ListView.Contain)
            Qt.callLater(destacarLinha)
        }
    }
    function nova() {
        nova_.abrir()
    }
    // Ações sobre uma encomenda que já existe (FALHA-04: com chave).
    function acao(comando, dados, mensagem) {
        const r = Api.gravar(comando, dados)
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            return false
        }
        if (k2 && dados.id === "k-B") {
            k2.b = true
            k2.log("B")
        }
        if (mensagem)
            janela.avisar(mensagem, "ok")
        recarregarNoLugar()
        return true
    }
    // As perguntas sobre uma encomenda nascem aqui, e não na linha: a linha pode sair da tela (a lista se pôs em dia, a janela
    // mudou de tamanho) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function numeroDe(e) {
        return "nº " + e.numero + (e.caixa ? " (" + e.caixa + ")" : "")
    }
    function chegou(e) {
        janela.confirmar("A peça chegou?",
                         "Quando a nota da compra é lançada pelo XML, o Rustinho marca sozinho. Marque aqui se chegou sem nota.",
                         "Chegou", () => secao.acao("encomenda_chegou", { id: e.id }, ""))
    }
    function entregar(e) {
        janela.confirmar("Entregar ao cliente?",
                         e.pagamento === "falta" ? e.nomePagamento + " no Receber. Receba antes ou depois, pelo Receber."
                                                 : "A encomenda " + numeroDe(e) + " sai da lista.",
                         "Entregar", () => secao.acao("encomenda_entregar", { id: e.id }, "Encomenda entregue."))
    }
    function cancelar(e) {
        motivo.perguntar("Cancelar a encomenda " + numeroDe(e) + "?", e.descricao + " · " + e.cliente, "Cancelar encomenda",
                         m => Api.gravar("encomenda_cancelar", { id: e.id, motivo: m }))
    }
    function avisar(e) {
        const r = Api.chamar("encomenda_whatsapp", { id: e.id })
        if (!r.ok) {
            janela.avisar(r.erro, "erro")
            return
        }
        Qt.openUrlExternally(r.dados.url)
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
    TextMetrics { id: medidaDaDica; font: busca.entrada.font; text: busca.dica }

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
                    rotulo: "Falta pedir"
                    prefixo: ""
                    valor: secao.painel ? String(secao.painel.aPedir) : ""
                    cor: Tema.cartaoDestaque
                    corValor: secao.painel && secao.painel.aPedir > 0 ? Tema.vermelho : Tema.tinta
                }
                CartaoNumero {
                    rotulo: "Pedidas"
                    prefixo: ""
                    valor: secao.painel ? String(secao.painel.pedidas) : ""
                    nota: "esperando chegar"
                }
                CartaoNumero {
                    rotulo: "Chegaram"
                    prefixo: ""
                    valor: secao.painel ? String(secao.painel.chegaram) : ""
                    nota: secao.painel && secao.painel.semAviso > 0 ? secao.painel.semAviso + " sem avisar" : ""
                    corValor: Tema.verdeEscuro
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
                    dica: "Procurar: cliente, peça, código ou número"
                    Layout.fillWidth: true
                    // A dica cabe inteira: quando falta largura, quem cede são as pílulas, que passam para a linha de baixo.
                    readonly property bool manterLargura: true
                    Layout.minimumWidth: Tema.fino ? 0 : Math.ceil(medidaDaDica.advanceWidth) + entrada.leftPadding + entrada.rightPadding + 2
                    onEditado: espera.restart()
                }
                Pilulas {
                    nome: "Quais encomendas mostrar"
                    pequenas: true
                    modelo: [{ id: "abertas", nome: "Em andamento" }, { id: "todas", nome: "Todas" }]
                    atual: secao.quais
                    onEscolhido: id => {
                        secao.quais = id
                        secao.carregar()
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

        ListView {
            ArrastoLista {}
            onDragStarted: if (secao.desktop) secao.cancelada = secao.geracao
            id: lista
            // A geometria da lista para os roteiros (GEO:listaDoEstoque; R-5 da re-revisão 3).
            objectName: "listaDoEstoque"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDoEstoque" }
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
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: secao.painel ? secao.painel.encomendas : []
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            // Um Control, e não um Rectangle: só ele diz por que o foco chegou (`focusReason`, o motivoDaEncomenda). O mouse
            // e o toque ficam no conteúdo: um Control que os observa segura a pressão, e o arrasto rápido não rola a lista.
            LugarDaLista { id: lugar; lista: lista; comTab: false }
            EmDia {
                ativo: secao.visible
                comando: "encomendas_painel"
                dados: ({ texto: busca.texto, quais: secao.quais })
                mostrado: secao.painel
                lista: lista
                esperar: espera.running
                onMudou: lugar.refazer(() => secao.carregar())
            }
            delegate: Control {
                id: linha
                required property var modelData
                required property int index
                readonly property var e: modelData
                readonly property bool aberta: e.situacao !== "entregue" && e.situacao !== "cancelada"
                width: lista.larguraUtil
                implicitHeight: Tema.estreito ? 66 + (acoesEnc.width > 0 ? acoesEnc.height + 10 : 0) : 66
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0 && modelData.situacao !== "chegou"
                readonly property color color: e.situacao === "chegou" ? Tema.verde : Tema.faixa(linha.par)
                palette.window: Tema.superficie(color)
                // R11 (D-AUD-9, decisão do proprietário de 25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.

                property int ciclo: -1
                readonly property int motivoDaEncomenda: focusReason
                function nomearK2() {
                    objectName = "alvoK2"+index
                    for (const c of acoesEnc.children)
                        if (c.text === "Cancelar encomenda") c.objectName = "cancelarK2"+index
                }
                Component.onCompleted: {
                    ciclo = secao.geracao
                    const k = secao.k2
                    // O reset do modelo zera a rolagem por si. Isole o efeito do foco.
                    if (k && k.trocando && index === 0) {
                        k.trocando = false
                        lista.contentY = k.y
                        k.log("referencia",index,e.id)
                    }
                }
                activeFocusOnTab: true
                onActiveFocusChanged: {
                    if (secao.k2) secao.k2.log(activeFocus ? "foco" : "perde",linha.index,
                        [linha.e ? linha.e.id : "",motivoDaEncomenda])
                    if (activeFocus) {
                        secao.linhaEscolhida = linha.e.id
                        const teclado = motivoDaEncomenda === Qt.TabFocusReason
                                     || motivoDaEncomenda === Qt.BacktabFocusReason
                        if (!secao.desktop || teclado || (ciclo === secao.geracao && ciclo !== secao.cancelada)) {
                            if (secao.k2) secao.k2.log("abre","HF",linha.index)
                            ListView.view.positionViewAtIndex(linha.index, ListView.Contain)
                            if (secao.k2) secao.k2.log("fecha","HF",linha.index)
                        }
                    }
                }
                background: Rectangle {
                    radius: Tema.raio
                    color: linha.color
                }
                contentItem: Item {
                    HoverHandler { id: sobre }
                    PressaoLinha { id: pressaoLinha1 }
                    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) secao.linhaEscolhida = linha.e.id } }
                    Rectangle {
                        visible: linha.activeFocus
                        anchors.left: parent.left
                        anchors.leftMargin: 3
                        anchors.verticalCenter: parent.verticalCenter
                        radius: 2
                        width: 3
                        height: parent.height * 0.6
                        color: Tema.tintaNo(linha.color)
                    }
                    RowLayout {
                        id: conteudoEnc
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        height: 66
                        anchors.leftMargin: Tema.estreito ? 14 : 18
                        anchors.rightMargin: 12
                        spacing: Tema.estreito ? 10 : 14
                        Item {
                            visible: !Tema.estreito
                            Layout.preferredWidth: 100
                            implicitHeight: 26
                            Chip {
                                anchors.verticalCenter: parent.verticalCenter
                                texto: linha.e.nomeSituacao
                                color: linha.e.situacao === "aberta" ? Tema.rosa : linha.e.situacao === "chegou" ? Tema.papel : Tema.papel
                                corTexto: linha.e.situacao === "aberta" ? Tema.vermelho : linha.e.situacao === "chegou" ? Tema.verdeEscuro : Tema.tintaSuave
                            }
                        }
                        ColumnLayout {
                            spacing: 0
                            Layout.fillWidth: true
                            Text {
                                text: (linha.e.quantidade !== "1" ? linha.e.quantidade + " × " : "") + linha.e.descricao
                                textFormat: Text.PlainText
                                color: Tema.tintaDaFaixa(linha.par)
                                font.family: Tema.titulo
                                font.weight: Font.Bold
                                font.pixelSize: 20
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                            Text {
                                text: [Tema.estreito ? linha.e.nomeSituacao : "", Tema.estreito && linha.aberta ? linha.e.nomePagamento : "",
                                       "Nº " + linha.e.numero + (linha.e.caixa ? " (" + linha.e.caixa + ")" : "") + " · " + linha.e.cliente, linha.e.telefone, linha.e.desde,
                                       linha.e.avisado ? "avisado " + linha.e.avisadoEm : "",
                                       linha.e.situacao === "cancelada" ? linha.e.motivo : linha.e.observacoes]
                                      .filter(x => !!x).join("  ·  ")
                                textFormat: Text.PlainText
                                color: Tema.tintaSuaveDaFaixa(linha.par)
                                font.family: Tema.serifa
                                font.italic: true
                                font.pixelSize: 13
                                elide: Text.ElideRight
                                Layout.fillWidth: true
                            }
                        }
                        Chip {
                            visible: linha.aberta && !Tema.estreito
                            texto: linha.e.nomePagamento
                            color: linha.e.pagamento === "pago" ? Tema.verde : linha.e.pagamento === "falta" ? Tema.rosa : Tema.papel
                            corTexto: linha.e.pagamento === "pago" ? Tema.verdeEscuro : linha.e.pagamento === "falta" ? Tema.vermelho : Tema.tintaSuave
                        }
                        Item {
                            visible: !Tema.estreito
                            // S-4 da 2ª re-revisão: com a linha escolhida (o 10a e o I1 chegam assim), os botões passam
                            // de 330 px e cobriam a etiqueta do pagamento; o espaço é o da largura real deles.
                            Layout.preferredWidth: Math.max(330, acoesEnc.width)
                            implicitHeight: 36
                        }
                    }
                    // Botões: no computador, à direita; no celular, embaixo.
                    Row {
                        spacing: 4
                        id: acoesEnc
                        layoutDirection: Tema.estreito ? Qt.LeftToRight : Qt.RightToLeft
                        x: Tema.estreito ? 14 : linha.width - 12 - width
                        y: Tema.estreito ? 66 : (66 - height) / 2
                        // Próximo passo (sempre à vista)
                        Botao {
                            visible: linha.e.situacao === "aberta"
                            text: "Já pedi"
                            tipo: "secundario"
                            altura: 36
                            onClicked: secao.acao("encomenda_pedir", { id: linha.e.id }, "")
                        }
                        Botao {
                            visible: linha.e.situacao === "pedida"
                            text: "Chegou"
                            tipo: "secundario"
                            altura: 36
                            onClicked: secao.chegou(linha.e)
                        }
                        Botao {
                            visible: linha.e.situacao === "chegou" && linha.e.podeVender
                            text: "Vender"
                            tipo: "secundario"
                            altura: 36
                            onClicked: secao.janela.abrir("TelaVender", { encomendaId: linha.e.id })
                        }
                        Botao {
                            visible: linha.e.situacao === "chegou" && linha.e.podeEntregar
                            text: "Entregar"
                            tipo: "secundario"
                            altura: 36
                            onClicked: secao.entregar(linha.e)
                        }
                        Botao {
                            visible: linha.e.situacao === "chegou" && linha.e.temWhatsapp
                            text: linha.e.avisado ? "Avisar de novo" : "Avisar"
                            icone: "mensagem"
                            tipo: linha.e.avisado ? "discreto" : "principal"
                            altura: 36
                            onClicked: secao.avisar(linha.e)
                        }
                        // O resto, com o mouse em cima ou com a linha escolhida (H16)
                        Botao {
                            visible: linha.aberta && linha.e.pagamento === "falta" && (sobre.hovered || Tema.celular || secao.linhaEscolhida === linha.e.id)
                            text: "Receber"
                            tipo: "discreto"
                            altura: 36
                            onClicked: secao.janela.abrir("TelaReceber", { clienteInicial: linha.e.clienteId })
                        }
                        Botao {
                            visible: linha.e.situacao === "pedida" && (sobre.hovered || Tema.celular || secao.linhaEscolhida === linha.e.id)
                            text: "Não pedi"
                            tipo: "discreto"
                            altura: 36
                            onClicked: secao.acao("encomenda_pedir", { id: linha.e.id, desfazer: true }, "")
                        }
                        Botao {
                            visible: linha.aberta && linha.e.situacao !== "chegou" && linha.e.temWhatsapp && (sobre.hovered || Tema.celular || secao.linhaEscolhida === linha.e.id)
                            icone: "mensagem"
                            tipo: "discreto"
                            altura: 36
                            largura: 40
                            leftPadding: 0
                            rightPadding: 0
                            onClicked: secao.avisar(linha.e)
                        }
                        Botao {
                            visible: linha.aberta && (sobre.hovered || Tema.celular || secao.linhaEscolhida === linha.e.id)
                            text: "Cancelar encomenda"
                            tipo: "discreto"
                            altura: 36
                            onClicked: secao.cancelar(linha.e)
                        }
                    }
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

    // ---------- Nova encomenda (paga quando chegar) ----------
    Painel {
        id: nova_
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Nova encomenda"
        tamanhoTitulo: 32
        width: Math.min(600, Tema.largura - 24)
        property string clienteId: ""
        property var achados: []
        property string produtoId: ""
        // FALHA-04: chave desta encomenda (nova a cada vez que a janela abre).
        property string chave: ""
        property string erro: ""
        property string campoErro: ""

        function abrir() {
            chave = Api.novaChave()
            clienteId = ""
            achados = []
            produtoId = ""
            erro = ""
            campoErro = ""
            nCliente.texto = ""
            nTelefone.texto = ""
            nPeca.texto = ""
            nQtd.texto = "1"
            nObs.texto = ""
            open()
            nCliente.focar()
        }
        function buscarCliente() {
            clienteId = ""
            const t = nCliente.texto.trim()
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 5 })
            achados = r.ok ? r.dados.itens : []
        }
        function escolherCliente(c) {
            clienteId = c.id
            nCliente.texto = c.nome
            nTelefone.texto = c.telefone || ""
            achados = []
            nPeca.focar()
        }
        function escolherPeca(id) {
            const r = Api.chamar("produto_abrir", { id: id })
            if (!r.ok)
                return
            nPeca.texto = r.dados.nome + (r.dados.marca ? " · " + r.dados.marca : "")
            produtoId = id
            nQtd.focar()
        }
        function salvar() {
            const r = Api.gravar("encomenda_criar", {
                clienteId: clienteId,
                clienteNome: clienteId ? "" : nCliente.texto,
                telefone: nTelefone.texto,
                produtoId: produtoId,
                descricao: produtoId ? "" : nPeca.texto,
                quantidade: nQtd.texto,
                observacoes: nObs.texto
            }, chave)
            if (!r.ok) {
                erro = r.erro
                campoErro = r.campo || ""
                return
            }
            close()
            secao.janela.avisar("Encomenda anotada. Falta pedir ao fornecedor.", "ok")
            secao.carregar()
        }

        Timer { id: esperaCli; interval: 200; onTriggered: nova_.buscarCliente() }

        contentItem: ColumnLayout {
            spacing: 12
            Nota {
                text: "Para o cliente que paga quando a peça chegar. Se ele vai pagar agora (tudo ou um sinal), "
                      + "faça a venda e marque “Encomendar” na peça."
                font.pixelSize: 14
                Layout.fillWidth: true
            }
            Campo {
                id: nCliente
                rotulo: "Cliente"
                icone: "pessoa"
                dica: "Nome, CPF, telefone ou placa"
                erro: nova_.campoErro === "cliente" ? nova_.erro : ""
                Layout.fillWidth: true
                onEditado: esperaCli.restart()
            }
            Repeater {
                model: nova_.achados
                delegate: Rectangle {
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: 38
                    radius: Tema.raioCampo
                    color: sobreCli.hovered ? Tema.azul : Tema.vela(0.45)
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        x: 12
                        width: parent.width - 24
                        text: modelData.nome + (modelData.telefone ? "  ·  " + modelData.telefone : "")
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font.family: Tema.texto
                        font.pixelSize: 14
                        elide: Text.ElideRight
                    }
                    HoverHandler { id: sobreCli; cursorShape: Qt.PointingHandCursor }
                    PressaoLinha { id: pressaoLinha2 }
                    TapHandler { onTapped: p => { if (pressaoLinha2.clique(p)) nova_.escolherCliente(modelData) } }
                }
            }
            Campo {
                id: nTelefone
                rotulo: "Celular (para o WhatsApp)"
                dica: "(15) 91234-0000"
                maximo: 20
                erro: nova_.campoErro === "telefone" ? nova_.erro : ""
                Layout.fillWidth: true
            }
            Linha {
                spacing: 10
                Layout.fillWidth: true
                Campo {
                    id: nPeca
                    corretor: "encomenda_criar"
                    valorEnviado: d => d.descricao
                    rotulo: nova_.produtoId ? "Peça (cadastrada)" : "Peça"
                    dica: "Procure a cadastrada ou descreva (ex.: farol Gol G5)"
                    maximo: 160
                    erro: nova_.campoErro === "peca" ? nova_.erro : ""
                    Layout.fillWidth: true
                    onEditado: nova_.produtoId = ""
                }
                Botao {
                    text: "Procurar"
                    tipo: "secundario"
                    Layout.alignment: Qt.AlignBottom
                    onClicked: escolher.abrirCom("", nPeca.texto)
                }
            }
            Linha {
                spacing: 10
                Layout.fillWidth: true
                Campo {
                    id: nQtd
                    rotulo: "Quantidade"
                    numerico: true
                    maximo: 8
                    erro: nova_.campoErro === "quantidade" ? nova_.erro : ""
                    Layout.preferredWidth: 140
                }
                Campo {
                    id: nObs
                    corretor: "encomenda_criar"
                    valorEnviado: d => d.observacoes
                    rotulo: "Observação"
                    dica: "Ex.: cliente vem buscar sábado"
                    maximo: 300
                    Layout.fillWidth: true
                    onConfirmado: nova_.salvar()
                }
            }
            TextoErro { text: nova_.campoErro === "" ? nova_.erro : "" }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: 10
                Botao { text: "Anotar encomenda"; icone: "check"; onClicked: nova_.salvar() }
            }
        }
    }

    EscolherPeca {
        id: escolher
        onEscolhida: id => nova_.escolherPeca(id)
    }

    PerguntaMotivo { id: motivo; onFeito: secao.recarregarNoLugar() }

    // I8 (VIS-C8-02, 15/11/2026): no celular, o cabeçalho fixo da tela tomava quase toda a altura e a lista ficava
    // com poucos dp (as linhas e o estado vazio escondidos). Lá, o topo desta seção (cartões, busca e filtros) rola
    // junto com a lista: fica dentro dela, no lugar do cabeçalho (`espacoDoTopo`). Também na janela estreita. As
    // linhas continuam sob demanda (o ListView só cria as que aparecem), mesmo com milhares de peças.
    Component {
        id: espacoDoTopo
        Item { width: lista.larguraUtil; height: topo.implicitHeight + 12 }
    }
    // Mudar de lugar tiraria o foco de quem está no topo (busca, pílula): ele fica onde estava, com o cursor.
    MudarDeLugar { id: mudanca }
    function topoNaLista() {
        mudanca.levar(topo, () => casaDoTopo = topoRola ? lista.contentItem : lugarDoTopo)
    }
    onTopoRolaChanged: {
        topoNaLista()
        // Pelo LugarDaLista, que com a largura nova seguraria a lista onde ela estava.
        Qt.callLater(lugar.irAoComeco)
    }

    Component.onCompleted: {
        topoNaLista()
        carregar()
        busca.focar()
    }
}
