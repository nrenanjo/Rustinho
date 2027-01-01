import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Encomendas de clientes: falta pedir → pedida → chegou (avisar no
// WhatsApp) → entregue. Cada linha mostra o próximo passo.
ListaDoEstoque {
    id: secao
    readonly property Item donoDaFicha: secao
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").

    // @prova lista
    // O arrasto cancela as reposições desta recarga, inclusive após soltar.
    readonly property bool desktop: Qt.platform.os !== "android" && Qt.platform.os !== "ios"
        && (!Tema.simularCelular || (Tema.largura === 360 && Tema.altura === 780))
    property int geracao: 0
    property int cancelada: -1
    property string linhaEscolhida: ""
    property var painel: null
    property string quais: "abertas"
    property bool buscou: false
    campoDaBusca: busca
    property var buscasDaTela: null
    function retomarBuscas(memoria, comAlvo, buscaInicial) {
        const antes = quais
        if (buscaInicial)
            quais = "todas"
        else if (!comAlvo)
            quais = memoria.ultima("encomendas", ["abertas", "todas"], quais)
        buscasDaTela = memoria
        if (memoria.mostrar(busca, "encomendas", quais, comAlvo, "", buscaInicial) || antes !== quais)
            carregar()
    }
    onQuaisChanged: {
        if (buscasDaTela) {
            espera.stop()
            buscasDaTela.mostrar(busca, "encomendas", quais)
        }
    }
    listaDeItens: lista
    topoDaBusca: topo
    lugarFixo: lugarDoTopo
    controleDePosicao: lugar
    readonly property bool vazia: buscou && lista.count === 0
    readonly property string tituloDoVazio: busca.texto !== "" ? "Nada encontrado" : quais === "todas" ? "Nenhuma encomenda registrada ainda" : "Nenhuma encomenda em andamento"
    readonly property string textoDoVazio: busca.texto !== "" ? "" :
        "Cliente pagou (tudo ou um sinal)? Em Vender, marque “Encomendar” na peça sem estoque. "
        + "Vai pagar quando chegar? Use “Nova encomenda”, aqui em cima."
    // 10a (C8, dev3.3): a encomenda que a notificação pediu ("encomenda:<id>"):
    // a linha fica escolhida (com as ações à vista) e destacada. Só mostra.
    property string alvo: ""
    onAlvoChanged: if (alvo && painel) Qt.callLater(mostrarAlvo)
    property string detalheId: ""
    readonly property var detalhe: painel?.encomendas.find(e => e.id === detalheId) || null
    readonly property bool compacto: width < Tema.medida.janelinhaMaxima
    readonly property real cliente: Math.round(width * 0.21)
    readonly property real situacao: Tema.medida.linhaDupla * 2 + Tema.e4
    readonly property real acoes: Tema.medida.linhaDupla * 3 + Tema.medida.aba

    function corSituacao(e) {
        return ({aberta: "atencao", chegou: "certo", cancelada: "erro"})[e.situacao] || "neutro"
    }
    function abrirDetalhe(id) {
        const i = painel ? painel.encomendas.findIndex(e => e.id === id) : -1
        if (i < 0) {
            ServicosDaTela.avisar("A encomenda não está mais nesta lista.", "erro")
            return
        }
        linhaEscolhida = id
        lista.irParaLinha(i, true)
        detalheId = id
        Qt.callLater(ficha.focar)
    }
    function voltarDaFicha() {
        detalheId = ""
        Qt.callLater(() => {
            if (lista && lista.currentItem) lista.currentItem.forceActiveFocus(Qt.TabFocusReason)
            else if (busca) busca.focar()
        })
    }
    DetalheEncomenda {
        id: ficha
        anchors.fill: parent
        visible: !!donoDaFicha.detalhe
        e: donoDaFicha.detalhe || ({})
        secao: donoDaFicha
    }

    // @prova busca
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
        // @prova agendar
        const versao = geracao
        // Preservação silenciosa de posição após recarga do modelo (não é navegação para novo alvo;
        // evita esmaecimento/animação indesejada e mantém K1-K5 em telas_lista_que_muda).
        if (i >= 0)
            Qt.callLater(function reporlinha() {
                if (!lista) return
                // @prova repor_linha
                if (secao.desktop && (versao !== secao.geracao || versao === secao.cancelada)) return
                // @prova antes_linha
                lista.positionViewAtIndex(Math.min(i, lista.count - 1), ListView.Beginning)
                // @prova depois_linha
            })
        else if (deslocamento > 0)
            Qt.callLater(function reporpixel() {
                if (!lista) return
                // @prova repor_pixel
                if (secao.desktop && (versao !== secao.geracao || versao === secao.cancelada)) return
                // @prova antes_pixel
                lista.contentY = lista.originY + Math.min(deslocamento, Math.max(0, lista.contentHeight - lista.height))
                // @prova depois_pixel
            })
        // @prova preparar
    }
    onConsultar: {
        if (desktop) {
            ++geracao
            if (lista.dragging) cancelada = geracao
        }
        const r = Api.chamar("encomendas_painel", { texto: busca.texto, quais: quais })
        if (r.ok) {
            // @prova consulta
            painel = r.dados
            if (detalheId && !detalhe) {
                voltarDaFicha()
                ServicosDaTela.avisar("A encomenda saiu desta lista.", "ok")
            }
        }
        else
            ServicosDaTela.avisar(r.erro, "erro")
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
        lista.irParaLinha(i, true)
        const destacarLinha = () => {
            const it = lista.itemAtIndex(i)
            if (it)
                ServicosDaTela.destacarAlvo(it, lista)
        }
        if (ServicosDaTela.temRolagemPorIndice) {
            ServicosDaTela.rolarAteIndice(lista, i, ListView.Contain, destacarLinha)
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
            ServicosDaTela.avisar(r.erro, "erro")
            return false
        }
        // @prova pedido
        if (mensagem)
            ServicosDaTela.avisar(mensagem, "ok")
        recarregarNoLugar()
        return true
    }
    // As perguntas sobre uma encomenda nascem aqui, e não na linha: a linha pode sair da tela (a lista se pôs em dia, a janela
    // mudou de tamanho) antes da resposta, e a resposta tem de valer do mesmo jeito.
    function numeroDe(e) {
        return "nº " + e.numero + (e.caixa ? " (" + e.caixa + ")" : "")
    }
    function chegou(e) {
        ServicosDaTela.confirmar("A peça chegou?",
                         "Quando a nota da compra é lançada pelo XML, o Rustinho marca sozinho. Marque aqui se chegou sem nota.",
                         "Chegou", () => secao.acao("encomenda_chegou", { id: e.id }, ""))
    }
    function entregar(e) {
        const concluir = () => secao.acao("encomenda_entregar", { id: e.id }, "Encomenda entregue.")
        if (e.pagamento === "falta" && e.clienteId) {
            ServicosDaTela.confirmarComOutro("Entregar ao cliente?", e.nomePagamento + " no Receber.",
                "Receber antes", () => ServicosDaTela.abrir("TelaReceber", { clienteInicial: e.clienteId }),
                "Entregar mesmo assim", concluir)
            return
        }
        ServicosDaTela.confirmar("Entregar ao cliente?",
            e.pagamento === "falta" ? e.nomePagamento + " no Receber. Receba antes ou depois, pelo Receber."
                                    : "A encomenda " + numeroDe(e) + " sai da lista.", "Entregar", concluir)
    }
    function cancelar(e, rec) {
        if (e.vendaId && e.pagamento === "pago") {
            ServicosDaTela.confirmar("Encomenda paga", "Confira a venda " + e.vendaNumero + " antes de cancelar.",
                "Abrir a venda", () => ServicosDaTela.abrir("TelaVenda", { vendaId: e.vendaId }))
            return
        }
        motivo.perguntar("Cancelar a encomenda " + numeroDe(e) + "?", e.descricao + " · " + e.cliente, "Cancelar encomenda",
                         (m, pronto, dados) => Api.gravar("encomenda_cancelar", dados), "", "",
                         {comando: "encomenda_cancelar", nome: "Cancelar encomenda", campos: {id: e.id}}, rec)
    }
    function retomarAnotacao(rec) {
        if (rec.resumo.alvoId === "encomenda_criar") {
            nova_.abrir(rec)
            return
        }
        const r = Api.chamar("encomendas_painel", {texto: "", quais: "todas"})
        const e = r.ok && r.dados.encomendas.find(x => x.id === rec.estado.id)
        if (e && !["entregue", "cancelada"].includes(e.situacao))
            cancelar(e, rec)
        else
            ServicosDaTela.avisar(r.ok ? "Esta encomenda já não está em aberto. Confira a lista." : r.erro, "info")
    }
    function avisar(e) {
        const r = Api.chamar("encomenda_whatsapp", { id: e.id })
        if (!r.ok) {
            ServicosDaTela.avisar(r.erro, "erro")
            return
        }
        Qt.openUrlExternally(r.dados.url)
        recarregarNoLugar()
    }

    Timer { id: espera; interval: 200; onTriggered: secao.carregar() }
    TextMetrics { id: medidaDaDica; font: busca.entrada.font; text: busca.dica }

    ColumnLayout {
        visible: !ficha.visible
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
                    rotulo: "Falta pedir"
                    prefixo: ""
                    valor: secao.painel ? String(secao.painel.aPedir) : ""
                    emDestaque: true
                    corValor: Tema.acao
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

            GridLayout {
                columns: Tema.fino ? 1 : 2
                columnSpacing: Tema.medida.entreNumeros
                rowSpacing: Tema.e3
                Layout.fillWidth: true
                Pilulas {
                    Layout.fillWidth: false
                    nome: "Quais encomendas mostrar"
                    pequenas: true
                    modelo: [{ id: "abertas", nome: "Em andamento" }, { id: "todas", nome: "Todas" }]
                    atual: secao.quais
                    onEscolhido: id => {
                        secao.quais = id
                        secao.carregar()
                    }
                }
                Campo {
                    id: busca
                    icone: "busca"
                    dica: "Procurar: cliente, peça, código ou número"
                    Layout.fillWidth: true
                    // A dica cabe inteira: quando falta largura, quem cede são as pílulas, que passam para a linha de baixo.
                    Layout.minimumWidth: Tema.fino ? 0 : Math.ceil(medidaDaDica.advanceWidth) + entrada.leftPadding + entrada.rightPadding + 2
                    onEditado: espera.restart()
                }
            }

            EstadoVazio {
                visible: secao.vazia && secao.topoRola
                titulo: secao.tituloDoVazio
                texto: secao.textoDoVazio
                Layout.fillWidth: true
                Layout.topMargin: Tema.e5
            }
        }

        QuadroDaLoja {
            compacto: secao.compacto
            halo: lista.folgaDoHalo
            colunas: [{titulo: "Cliente", largura: secao.cliente}, {titulo: "Peça"},
                      {titulo: "Qtd.", largura: Tema.medida.linha, direita: true},
                      {titulo: "Situação", largura: secao.situacao}, {titulo: "", largura: secao.acoes}]
            ListaBase {
                anchors.fill: parent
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
                leftMargin: folgaDoHalo
                rightMargin: folgaDoHalo
                // R11: se a folga muda com a seção aberta (girar o tablet, mudar o tamanho da janela), o conteúdo volta ao lugar.
                onFolgaDoHaloChanged: contentX = -folgaDoHalo
                header: secao.topoRola ? espacoDoTopo : null
                model: secao.painel ? secao.painel.encomendas : []
                Keys.onReturnPressed: evento => {
                    if (currentItem && !evento.isAutoRepeat && !linhaTrocouSozinha())
                        secao.abrirDetalhe(currentItem.e.id)
                }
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
                    readonly property bool atualNaLista: ListView.isCurrentItem
                    readonly property bool linhaInteira: true
                    readonly property string descricaoDaLinha: [e.cliente, e.descricao, e.quantidade, e.nomeSituacao, e.nomePagamento].join(", ")
                    readonly property color color: atualNaLista ? Tema.selecao : index % 2 ? Tema.zebra : Tema.cartao
                    palette.window: color
                    implicitHeight: Math.max(Tema.medida.linhaDupla, colunas.implicitHeight + Tema.e4
                        + (secao.compacto ? acoesEnc.height : 0))
                    Accessible.name: descricaoDaLinha
                    Accessible.role: Accessible.ListItem
                    Accessible.onPressAction: secao.abrirDetalhe(e.id)
                    Keys.onPressed: evento => {
                        if (evento.key === Qt.Key_Return || evento.key === Qt.Key_Enter || evento.key === Qt.Key_Space) {
                            evento.accepted = true
                            if (!evento.isAutoRepeat && !lista.linhaTrocouSozinha()) secao.abrirDetalhe(e.id)
                        }
                    }
                    // R11 (D-AUD-9, decisão do proprietário de 25/11/2026): a linha é alcançável pelo teclado. Com o Tab,
                    // ela fica escolhida e os botões dela aparecem (e seguem no Tab); a marca lateral mostra onde está o foco.

                    property int ciclo: -1
                    readonly property int motivoDaEncomenda: focusReason
                    // @prova identificacao
                    Component.onCompleted: {
                        ciclo = secao.geracao
                        // @prova referencia
                    }
                    activeFocusOnTab: true
                    onActiveFocusChanged: {
                        // @prova foco
                        if (activeFocus) {
                            lista.irParaLinha(index, true)
                            secao.linhaEscolhida = linha.e.id
                            const teclado = motivoDaEncomenda === Qt.TabFocusReason
                                         || motivoDaEncomenda === Qt.BacktabFocusReason
                            if (!secao.desktop || teclado || (ciclo === secao.geracao && ciclo !== secao.cancelada)) {
                                // @prova antes_foco
                                ListView.view.positionViewAtIndex(linha.index, ListView.Contain)
                                // @prova depois_foco
                            }
                        }
                    }
                    background: Rectangle { color: linha.color }
                    contentItem: Item {
                        RowLayout {
                            id: colunas
                            x: Tema.estreito ? Tema.e3 : Tema.medida.folgaLinha
                            width: parent.width - 2 * x
                            y: (parent.height - height - (secao.compacto ? acoesEnc.height : 0)) / 2
                            spacing: Tema.medida.vaoLinha
                            HoverHandler { cursorShape: Qt.PointingHandCursor }
                            PressaoLinha { id: pressaoLinha1 }
                            TapHandler {
                                onTapped: p => {
                                    if (pressaoLinha1.clique(p) && !ServicosDaTela.descartandoCliqueNaLista
                                        && ServicosDaTela.conferirToqueAgora() !== true)
                                        secao.abrirDetalhe(linha.e.id)
                                }
                            }
                            ColunaDaLoja {
                                largura: secao.compacto ? 0 : secao.cliente
                                quebrar: secao.compacto
                                titulo: linha.e.cliente || ""
                                apoio: ["Encomenda " + linha.e.numero + (linha.e.caixa ? " (" + linha.e.caixa + ")" : ""),
                                        linha.e.desde, linha.e.avisado ? "avisado " + linha.e.avisadoEm : "",
                                        secao.compacto ? linha.e.quantidade + " × " + linha.e.descricao : "",
                                        secao.compacto ? linha.e.nomeSituacao : "", secao.compacto ? linha.e.nomePagamento : ""].filter(Boolean).join(" · ")
                            }
                            ColunaDaLoja {
                                visible: !secao.compacto
                                titulo: linha.e.descricao || ""
                                apoio: [linha.e.codigo, linha.e.situacao === "cancelada" ? linha.e.motivo : linha.e.observacoes].filter(Boolean).join(" · ")
                            }
                            ColunaDaLoja {
                                visible: !secao.compacto
                                largura: Tema.medida.linha
                                direita: true
                                titulo: linha.e.quantidade || ""
                            }
                            ColumnLayout {
                                visible: !secao.compacto
                                Layout.preferredWidth: secao.situacao
                                spacing: 0
                                Chip { texto: linha.e.nomeSituacao || ""; funcao: secao.corSituacao(linha.e) }
                                Text {
                                    visible: linha.aberta
                                    text: linha.e.nomePagamento || ""
                                    textFormat: Text.PlainText
                                    color: Tema.tintaSuave
                                    font: Tema.letra.apoio
                                }
                            }
                            Item { visible: !secao.compacto; Layout.preferredWidth: secao.acoes }
                        }
                        Row {
                            id: acoesEnc
                            spacing: Tema.e1
                            anchors.right: parent.right
                            anchors.rightMargin: colunas.x
                            y: secao.compacto ? parent.height - height - Tema.e1 : (parent.height - height) / 2
                            Botao {
                                visible: linha.aberta && secao.linhaEscolhida === linha.e.id
                                    && linha.e.situacao !== "chegou"
                                text: "Cancelar encomenda"
                                tipo: "discreto"
                                pequeno: true
                                onClicked: secao.cancelar(linha.e)
                            }
                            // Próximo passo (sempre à vista)
                            Botao {
                                visible: linha.e.situacao === "aberta"
                                text: "Já pedi"
                                tipo: "secundario"
                                pequeno: true
                                onClicked: secao.acao("encomenda_pedir", { id: linha.e.id }, "")
                            }
                            Botao {
                                visible: linha.e.situacao === "pedida"
                                text: "Chegou"
                                tipo: "secundario"
                                pequeno: true
                                onClicked: secao.chegou(linha.e)
                            }
                            Botao {
                                visible: linha.e.situacao === "chegou" && linha.e.temWhatsapp && !linha.e.avisado
                                text: linha.e.avisado ? "Avisar de novo" : "Avisar"
                                icone: "mensagem"
                                tipo: linha.e.avisado ? "discreto" : "principal"
                                pequeno: true
                                onClicked: secao.avisar(linha.e)
                            }
                            Botao {
                                visible: linha.e.situacao === "chegou" && linha.e.podeVender
                                text: "Vender"
                                tipo: "secundario"
                                pequeno: true
                                onClicked: ServicosDaTela.abrir("TelaVender", { encomendaId: linha.e.id })
                            }
                            Botao {
                                visible: linha.e.situacao === "chegou" && linha.e.podeEntregar
                                text: "Entregar"
                                tipo: "secundario"
                                pequeno: true
                                onClicked: secao.entregar(linha.e)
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
    }

    // ---------- Nova encomenda (paga quando chegar) ----------
    Painel {
        id: nova_
        // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
        titulo: "Nova encomenda"
        tamanhoTitulo: Tema.letra.tituloJanelinha.pixelSize
        width: Math.min(Tema.medida.janelinhaLista, Tema.largura - Tema.raioCartao)
        property string clienteId: ""
        property string telefoneEscolhido: ""
        property var achados: []
        property string produtoId: ""
        property string erro: ""
        property string campoErro: ""
        readonly property var guardaDoPainel: guardaNova
        RascunhoDaTela {
            id: guardaNova
            janelinhaVinculada: nova_
            comando: "encomenda_criar"
            ondeDescarta: "Nova encomenda"
            camposDoPainel: () => Object.assign(nova_.dados(), {cliente: nCliente.texto, peca: nPeca.texto,
                                                               telefoneEscolhido: nova_.telefoneEscolhido})
            temOQueGuardar: () => !!nCliente.texto.trim() || !!nTelefone.texto.trim() || !!nPeca.texto.trim()
                                  || (!!nQtd.texto.trim() && nQtd.texto !== "1") || !!nObs.texto.trim()
        }
        voltarUmPasso: () => guardaNova.sairDoPainel()
        onAboutToHide: guardaNova.pararCampos()
        function abrir(rec) {
            if (!guardaNova.prepararOperacao(rec))
                return
            const d = rec?.estado
            esperaCli.stop()
            clienteId = d?.clienteId || ""
            telefoneEscolhido = d?.telefoneEscolhido || ""
            achados = []
            produtoId = d?.produtoId || ""
            erro = ""
            campoErro = ""
            nCliente.texto = d?.cliente || ""
            nTelefone.texto = d?.telefone || ""
            nPeca.texto = d?.peca || ""
            nQtd.texto = d ? d.quantidade : "1"
            nObs.texto = d?.observacoes || ""
            guardaNova.iniciarCampos()
            open()
            nCliente.focar()
        }
        function editarCliente() {
            if (clienteId && nTelefone.texto === telefoneEscolhido)
                nTelefone.texto = ""
            clienteId = ""
            telefoneEscolhido = ""
            achados = []
            esperaCli.restart()
        }
        function buscarCliente() {
            const t = nCliente.texto.trim()
            if (t.length < 2) {
                achados = []
                return
            }
            const r = Api.chamar("pessoas_buscar", { texto: t, papel: "cliente", inativos: false, limite: 5 })
            achados = r.ok ? r.dados.itens : []
        }
        function escolherCliente(c) {
            esperaCli.stop()
            clienteId = c.id
            nCliente.texto = c.nome
            if (!nTelefone.texto || nTelefone.texto === telefoneEscolhido) {
                telefoneEscolhido = c.telefone || ""
                nTelefone.texto = telefoneEscolhido
            }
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
        function dados() {
            return {
                clienteId: clienteId,
                clienteNome: clienteId ? "" : nCliente.texto,
                telefone: nTelefone.texto,
                produtoId: produtoId,
                descricao: produtoId ? "" : nPeca.texto,
                quantidade: nQtd.texto,
                observacoes: nObs.texto
            }
        }
        function salvar() {
            const pedidoComChave = guardaNova.pedido(dados())
            if (!pedidoComChave) return
            const r = Api.gravar("encomenda_criar", pedidoComChave)
            if (!r.ok) {
                erro = r.erro
                campoErro = r.campo || ""
                return
            }
            guardaNova.operacaoFeita()
            close()
            ServicosDaTela.avisar("Encomenda anotada. Falta pedir ao fornecedor.", "ok")
            secao.carregar()
        }

        Timer { id: esperaCli; interval: 200; onTriggered: nova_.buscarCliente() }

        contentItem: ColumnLayout {
            enabled: !guardaNova.desativadoId
            spacing: Tema.e3
            Linha {
                Layout.fillWidth: true
                Campo {
                    id: nCliente
                    pesquisa: true
                    rotulo: "Cliente"
                    icone: "pessoa"
                    dica: "Nome, CPF, telefone ou placa"
                    erro: nova_.campoErro === "cliente" ? nova_.erro : ""
                    Layout.fillWidth: true
                    onEditado: nova_.editarCliente()
                }
                Campo {
                    id: nTelefone
                    onEditado: nova_.telefoneEscolhido = ""
                    rotulo: "Celular (para o WhatsApp)"
                    dica: "(15) 91234-0000"
                    maximo: 20
                    erro: nova_.campoErro === "telefone" ? nova_.erro : ""
                    Layout.fillWidth: true
                }
            }
            Repeater {
                model: nova_.achados
                delegate: Rectangle {
                    required property var modelData
                    Layout.fillWidth: true
                    implicitHeight: Tema.medida.aba
                    radius: Tema.raioCampo
                    activeFocusOnTab: true
                    Accessible.name: nomeCli.text
                    Accessible.role: Accessible.Button
                    Accessible.onPressAction: nova_.escolherCliente(modelData)
                    Keys.onReturnPressed: nova_.escolherCliente(modelData)
                    Keys.onEnterPressed: nova_.escolherCliente(modelData)
                    color: activeFocus || sobreCli.hovered ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha
                    Text {
                        anchors.verticalCenter: parent.verticalCenter
                        id: nomeCli
                        x: Tema.e3
                        width: parent.width - 2 * x
                        text: modelData.nome + (modelData.telefone ? "  ·  " + modelData.telefone : "")
                        textFormat: Text.PlainText
                        color: Tema.tinta
                        font: Tema.letra.apoio
                        elide: Text.ElideRight
                    }
                    HoverHandler { id: sobreCli; cursorShape: Qt.PointingHandCursor }
                    PressaoLinha { id: pressaoLinha2 }
                    TapHandler { onTapped: p => { if (pressaoLinha2.clique(p)) nova_.escolherCliente(modelData) } }
                }
            }
            Linha {
                spacing: Tema.e2
                Layout.fillWidth: true
                Campo {
                    id: nPeca
                    corretor: "encomenda_criar"
                    valorEnviado: d => d.descricao
                    rotulo: nova_.produtoId ? "Peça (cadastrada)" : "Peça"
                    dica: "Procure ou descreva"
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
                Campo {
                    id: nQtd
                    rotulo: "Quantidade"
                    numerico: true
                    maximo: 8
                    erro: nova_.campoErro === "quantidade" ? nova_.erro : ""
                    Layout.fillWidth: true
                }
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
            Nota {
                text: "Para o cliente que paga quando a peça chegar. Se ele vai pagar agora (tudo ou um sinal), "
                      + "faça a venda e marque “Encomendar” na peça."
                font.pixelSize: Tema.letra.apoio.pixelSize
                Layout.fillWidth: true
            }
            TextoErro { text: nova_.campoErro === "" ? nova_.erro : "" }
            RowLayout {
                Layout.alignment: Qt.AlignRight
                spacing: Tema.e2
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
        Item { width: lista.larguraUtil; height: topo.implicitHeight + Tema.e3 }
    }
}
