import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Financeiro: o que a loja deve (A pagar), onde está o dinheiro (Contas da
// loja), cheques, fluxo de caixa e comissões. Uma parte de cada vez,
// escolhida nas pílulas do topo.
FocusScope {
    id: tela
    property var anotacao: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Financeiro"
    // Se um gerente liberou esta tela para um caixa, acaba ao sair dela.
    Component.onDestruction: Api.chamar("gerente_encerrar", { acoes: ["financeiro","financeiro_comissoes"] })
    property string secao: "pagar"
    readonly property bool comValores: {
        const pagina = conteudo.item
        if (!pagina || !pagina.visible)
            return false
        if (secao === "contas")
            return !!pagina.contas?.length || !!pagina.extrato || !!pagina.paineisProtegidos?.some(p => p?.visible)
        if (secao === "fluxo")
            return !!pagina.fluxo
        if (secao === "comissoes")
            return !!pagina.dados
        return !!pagina.painel
    }
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    property bool comDestino: false
    property string buscaInicial: ""
    property string contaInicial: ""
    property string chequeInicial: ""
    property bool todosOsCheques: false
    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaFinanceiro"
        onBuscaReposta: reporSecao(conteudo.item, true)
    }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciar()
        if (!comDestino && secao === "pagar")
            secao = buscas.ultima("financeiro", ["pagar", "cheques"], secao, s => {
                if (tela.secao === "pagar")
                    tela.secao = s
            })
        conteudo.active = true
    }
    property var resumo: null

    function carregarResumo() {
        const r = Api.chamar("financeiro_resumo", { semRenovar: true })
        resumo = r.ok ? r.dados : null
    }

    // As outras duas seções conferem também as fichas e os fechamentos abertos.
    // Conferir sem renovar a senha e sem repetir a consulta de movimentos a cada segundo.
    ConferirConsulta {
        proteger: [cabecalho, rolagemDoFinanceiro].concat(conteudo.item?.paineisProtegidos || [])
        running: !!conteudo.item && typeof conteudo.item.protegerConsulta === "function"
        onConferir: {
            const geral = ServicosDaTela.podeGerente("financeiro", true, true)
            if (!geral)
                tela.resumo = null
            conteudo.item.protegerConsulta(geral)
        }
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // os dois voltam direto). limparBuscaAntes só deixaria a seção limpar a
    // busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (ServicosDaTela.limparBuscaAntes(daSeta) && conteudo.item && typeof conteudo.item.aoEsc === "function" && conteudo.item.aoEsc())
            return
        ServicosDaTela.voltar()
    }

    // BUG-20261120-FN34: em janela baixa (340 x 480 ou celular deitado), a tela
    // inteira rola verticalmente para que os filtros, Categorias, busca e lista
    // nunca fiquem inacessíveis abaixo da borda. Em janelas normais, o layout
    // fixo permanece idêntico.
    // Também rola quando o que há na tela não cabe na janela estreita, por exemplo 340 × 580: os cartões de total ficavam
    // espremidos, um por cima do outro.
    readonly property bool faltaAltura: !Tema.baixo && cabecalho.fim + partes.implicitHeight
        + corpoFinanceiro.spacing + (conteudo.item ? conteudo.item.implicitHeight : 0) > rolagemDoFinanceiro.height
    readonly property bool telaRolavel: Tema.baixo || faltaAltura
    readonly property bool telaMinima: Tema.baixo && Tema.largura < 420

    // Com a busca em foco, mantenha a seta à vista quando ainda couber
    // uma seção. Em janelas mais baixas, role tudo para poder usar a lista.
    readonly property real alturaMinimaDaSecao: 360
    Binding {
        target: cabecalho
        property: "parent"
        when: !cabecalho.separado
        value: rolagemDoFinanceiro.contentItem
    }
    Cabecalho {
        id: cabecalho
        readonly property real fim: y + height + corpoFinanceiro.spacing
        readonly property bool separado: fim + tela.alturaMinimaDaSecao <= tela.height
        x: Tema.medida.margem
        y: Tema.medida.topo
        width: corpoFinanceiro.width
        height: implicitHeight
        sensivel: true
        titulo: "Financeiro"
        subtitulo: tela.telaMinima ? "" : "Contas, pagamentos e movimentações da loja"
        Botao {
            visible: tela.secao === "pagar"
            text: "Lançar conta"
            icone: "mais"
            onClicked: conteudo.item.lancar()
        }
        Botao {
            visible: tela.secao === "contas"
            text: "Nova conta"
            icone: "mais"
            onClicked: conteudo.item.novaConta()
        }
    }

    Flickable {
        ArrastoLista {}
        id: rolagemDoFinanceiro
        objectName: "rolagemDoFinanceiro"
        anchors.fill: parent
        clip: true
        interactive: tela.telaRolavel
        contentWidth: width
        // 016 T011. As seções já terminam com a folga da lista ou a margem
        // do cartão. A página compartilha essa faixa quando também precisa rolar.
        contentHeight: cabecalho.fim + corpoFinanceiro.height
        boundsBehavior: Flickable.StopAtBounds
        ScrollBar.vertical: ScrollBar { visible: tela.telaRolavel }
        // O campo pode receber o foco antes da primeira medida. O cheque
        // escolhido pelo teclado cresce quando mostra as ações da linha.
        SeguirFoco {
            id: focoDaPagina
            rolagem: rolagemDoFinanceiro
            ignorar: conteudo.item
            topoFixo: cabecalho.separado ? cabecalho.fim : 0
            onTopoFixoChanged: Qt.callLater(conferir)
        }
        onContentHeightChanged: Qt.callLater(focoDaPagina.conferir)
        onHeightChanged: Qt.callLater(focoDaPagina.conferir)
        Connections {
            target: focoDaPagina.noCursor
            function onHeightChanged() { Qt.callLater(focoDaPagina.conferir) }
        }

        FolgaDoFim { objectName: "fimDeRolagemDoFinanceiro"; y: rolagemDoFinanceiro.contentHeight - height }

        // A rolagem continua cobrindo a página inteira, inclusive as
        // laterais. Só os campos e as pílulas são recortados abaixo do topo.
        Item {
            id: areaDasSecoes
            clip: cabecalho.separado
            y: cabecalho.fim + (clip ? rolagemDoFinanceiro.contentY : 0)
            width: rolagemDoFinanceiro.width
            height: Math.max(0, rolagemDoFinanceiro.height - cabecalho.fim)
        }

        ColumnLayout {
            id: corpoFinanceiro
            parent: areaDasSecoes
            x: Tema.medida.margem
            y: cabecalho.fim - areaDasSecoes.y
            width: rolagemDoFinanceiro.width - 2 * Tema.medida.margem
            height: tela.telaRolavel ? Math.max(areaDasSecoes.height, implicitHeight) : areaDasSecoes.height
            spacing: tela.telaMinima ? Tema.e2 : Tema.medio || Tema.baixo ? Tema.e3 : Tema.e4

            Pilulas {
                id: partes
                nome: "Parte do Financeiro"
                modelo: [
                    { id: "pagar", nome: "A pagar" },
                    { id: "contas", nome: "Contas da loja" },
                    { id: "cheques", nome: "Cheques" },
                    { id: "fluxo", nome: "Fluxo de caixa" },
                    { id: "comissoes", nome: "Comissões" }
                ]
                atual: tela.secao
                onEscolhido: id => tela.secao = id
            }

            Loader {
                id: conteudo
                active: false
                Layout.fillWidth: true
                // 016 T011: preenche também quando a tela rola. Sem isso, a sobra da janela baixa (800×520) era
                // repartida entre as linhas do layout: o topo descia 9 px e a lista parava 10 px antes da borda.
                Layout.fillHeight: true
                Layout.preferredHeight: tela.telaRolavel ? Math.max(tela.alturaMinimaDaSecao, item ? item.implicitHeight : 0) : -1
                source: ({
                    pagar: "SecaoPagar.qml",
                    contas: "SecaoContas.qml",
                    cheques: "SecaoCheques.qml",
                    fluxo: "SecaoFluxo.qml",
                    comissoes: "SecaoComissoes.qml"
                })[tela.secao]
                onLoaded: {
                    if (tela.todosOsCheques && tela.secao === "cheques") {
                        item.quais = "todos"
                        // A primeira consulta do Loader é da carteira. Mesmo com a busca vazia a lista mudou.
                        item.carregar(true)
                        tela.todosOsCheques = false
                    }
                    if (typeof item.retomarBuscas === "function") {
                        buscas.vistaPendente = { financeiro: tela.secao }
                        item.retomarBuscas(buscas, tela.comDestino, tela.buscaInicial)
                        tela.buscaInicial = ""
                    }
                    tela.comDestino = false
                    item.forceActiveFocus()
                    if (tela.anotacao) {
                        item.retomarAnotacao(tela.anotacao)
                        tela.anotacao = null
                    }
                    if (tela.rascunhoRecuperado && tela.secao === "pagar") {
                        item.retomarCategorias(tela.rascunhoRecuperado, tela.trabalhoDesativadoId)
                        tela.rascunhoRecuperado = null
                    }
                }
            }
        }
    }

    // 10b (C8, dev3.3): de Comissões, "Ver no A pagar" abre a ficha da conta
    // da comissão; ao fechar a ficha, volta a Comissões com o fechamento
    // destacado. Só navega: nada muda de valor por aqui.
    function abrirContaPagar(contaId, fechamentoId) {
        const origem = secao
        // M-4 da revisão: o período de Comissões volta igual.
        const antes = conteudo.item && typeof conteudo.item.estado === "function" ? conteudo.item.estado() : null
        comDestino = true
        secao = "pagar"
        Qt.callLater(() => {
            if (!conteudo.item || typeof conteudo.item.abrirConta !== "function")
                return
            conteudo.item.abrirConta(contaId, () => {
                tela.secao = origem
                Qt.callLater(() => {
                    if (tela.secao !== origem) return
                    if (conteudo.item && typeof conteudo.item.restaurar === "function")
                        conteudo.item.restaurar(antes)
                    if (origem === "contas" && tela.secao === origem && conteudo.item)
                        conteudo.item.voltarAoMovimento(fechamentoId, antes.y)
                    if (conteudo.item && typeof conteudo.item.mostrarFechamento === "function")
                        conteudo.item.mostrarFechamento(fechamentoId)
                })
            })
        })
    }
    Connections {
        target: conteudo.item
        ignoreUnknownSignals: true
        function onVerAPagar() {
            tela.comDestino = true
            tela.secao = "pagar"
        }
        function onVerCheques() {
            tela.todosOsCheques = true
            tela.comDestino = true
            tela.secao = "cheques"
        }
        function onVerConta(contaId, fechamentoId) { tela.abrirContaPagar(contaId, fechamentoId) }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        carregarResumo()
        if (conteudo.item && typeof conteudo.item.carregar === "function")
            conteudo.item.carregar(true)
        // Abrir uma vez, somente se a consulta continuar liberada.
        const conta = contaInicial, cheque = chequeInicial
        contaInicial = chequeInicial = ""
        if ((!conta && !cheque) || !conteudo.item || !ServicosDaTela.podeGerente("financeiro", true, true))
            return
        if (secao === "pagar" && conta)
            conteudo.item.abrirConta(conta)
        else if (secao === "cheques" && cheque)
            conteudo.item.mostrarCheque(cheque)
    }
}
