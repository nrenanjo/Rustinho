import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Painel: como a loja está indo. Resumo do dia, do mês e do ano, e quem
// compra, de quem a loja compra e como os clientes pagam.
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Painel"
    property string secao: "resumo"
    readonly property bool comFinanceiro: secao === "resumo" && !!conteudo.item?.visible
        && !conteudo.item.vista && conteudo.item.r?.financeiro === true
    readonly property bool comValores: {
        const pagina = conteudo.item
        if (!pagina || !pagina.visible)
            return false
        // Uma falha na DRE não descarta os cartões já obtidos no resumo.
        if (secao === "resumo")
            return !!pagina.r
        if (pagina.falha)
            return false
        if (secao === "pecas")
            return !!pagina.r
        if (secao === "dre")
            return !!pagina.d
        if (secao === "fornecedores")
            return pagina.dados?.resultados === true
        return !!pagina.dados
    }
    property var rascunhoRecuperado: null
    property string trabalhoDesativadoId: ""
    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaPainel"
        onBuscaReposta: reporSecao(conteudo.item)
    }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciar()
        lembranca.trouxe = secao !== "resumo" || !!rascunhoRecuperado
        lembranca.ler()
        if (comPeriodo)
            lerVendedores()
        conteudo.active = true
    }
    property string vistaInicial: ""
    property int dias: 30
    LembrancaDaTela {
        id: lembranca
        nomeDaTela: "TelaPainel"
        retrato: () => ({ secao: tela.secao, vista: conteudo.item?.vista || "", dias: tela.dias,
                          filtro: tela.filtro, de: de.texto, ate: ate.texto, abertas: escolhaDatas.abertas })
        aplicar: e => {
            if ([30, 90, 365].includes(e.dias))
                tela.dias = e.dias
            de.texto = e.de || ""
            ate.texto = e.ate || ""
            const f = e.filtro
            if (f && periodos.modelo.some(p => p.id === f.periodo))
                tela.filtro = { periodo: f.periodo, de: f.de || "", ate: f.ate || "", vendedorId: f.vendedorId || "" }
            if (!secoes.modelo.some(p => p.id === e.secao))
                return
            // Uma lembrança não autoriza a leitura de lucro ou custo.
            if ((e.secao === "dre" || e.secao === "pecas") && !ServicosDaTela.podeGerente("resultados", true))
                return
            tela.vistaInicial = e.vista || ""
            tela.secao = e.secao
            escolhaDatas.abertas = tela.comPeriodo && !!e.abertas
        }
    }
    onDiasChanged: lembranca?.mudou()
    onSecaoChanged: lembranca?.mudou()
    onFiltroChanged: lembranca?.mudou()
    Connections {
        target: conteudo.item
        ignoreUnknownSignals: true
        function onVistaChanged() { lembranca.mudou() }
    }
    function guardarRascunhoAgora() { return lembranca.agora() && buscas.agora() }

    function lerVendedores() {
        const u = Api.chamar("usuarios_listar")
        vendedores = u.ok ? u.dados : []
        if (!u.ok)
            ServicosDaTela.avisar(u.erro, "erro")
        if (filtro.vendedorId && !vendedores.some(v => v.id === filtro.vendedorId))
            vendedores = vendedores.concat([{ id: filtro.vendedorId, nome: "Vendedor indisponível" }])
    }
    function entrar(id, vista) {
        vistaInicial = vista || ""
        if (id !== secao)
            secao = id
        else if (conteudo.item?.mostrar)
            conteudo.item.mostrar(vistaInicial)
    }

    readonly property bool incompleto: !!conteudo.item?.mesIncompleto
    readonly property string assunto: "resultado_incompleto"
    function avisarResultado() {
        if (incompleto && visible && !lembrete.running)
            ServicosDaTela.avisar("O resultado do mês está incompleto.", "acao", {
                assunto: assunto, botao: "Ver o que falta", autor: tela,
                acao: () => tela.escolherSecao("dre", "calculo", true)
            })
        else
            ServicosDaTela.retirarAviso(assunto)
    }
    Timer {
        id: lembrete
        objectName: "lembreteDoResultado"
        interval: 45 * 60 * 1000
        onTriggered: tela.avisarResultado()
    }
    Connections {
        target: ServicosDaTela.avisosDoAbismo
        function onSaiu(assunto, por) {
            if (assunto === tela.assunto && (por === "toque" || por === "botao"))
                lembrete.restart()
        }
    }
    onIncompletoChanged: Qt.callLater(avisarResultado)
    onVisibleChanged: Qt.callLater(avisarResultado)
    // Período da DRE e dos indicadores (o mês atual é o padrão).
    property var filtro: ({ periodo: "mes", de: "", ate: "", vendedorId: "" })
    property var vendedores: []
    readonly property bool comPeriodo: secao === "dre" || secao === "pecas"
    // A DRE e os indicadores usam a mesma autorização.
    function encerrarResultados() {
        Api.chamar("gerente_encerrar", { acoes: ["resultados"] })
    }
    onComPeriodoChanged: if (!comPeriodo) encerrarResultados()
    Component.onDestruction: {
        if (comPeriodo) encerrarResultados()
        if (incompleto) ServicosDaTela.retirarAviso(assunto)
    }

    function escolherSecao(id, vista, doMes) {
        if (id === "dre" || id === "pecas") {
            // Lucro, custos e despesas: só o gerente (ou ação liberada).
            ServicosDaTela.comGerente("resultados", () => {
                // O link do cartão é do mês da loja. A pílula mantém o período em consulta.
                if (doMes && (filtro.periodo !== "mes" || filtro.vendedorId)) {
                    escolhaDatas.abertas = false
                    mudarFiltro({ periodo: "mes", vendedorId: "" })
                }
                if (vendedores.length === 0)
                    lerVendedores()
                tela.entrar(id, vista)
            })
            return
        }
        entrar(id, vista)
    }
    function mudarFiltro(mudancas) {
        filtro = Object.assign({}, filtro, mudancas)
    }

    function aoEsc() {
        if (typeof escolhaDatas !== "undefined" && escolhaDatas.visible) {
            escolhaDatas.abertas = false
            return
        }
        if (typeof conteudo !== "undefined" && conteudo.item?.voltarVista?.())
            return
        ServicosDaTela.voltar()
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.medida.topo
        spacing: Tema.medio ? Tema.e3 : Tema.e4

        Cabecalho {
            sensivel: true
            titulo: "Painel"
            subtitulo: "Como a loja está indo"
            Layout.fillWidth: true
        }

        GridLayout {
            columns: width >= secoes.implicitWidth + diasPainel.implicitWidth + Tema.e4 ? 2 : 1
            columnSpacing: Tema.e4
            rowSpacing: Tema.e2
            Layout.fillWidth: true
            Pilulas {
                id: secoes
                nome: "Parte do Painel"
                modelo: [
                    { id: "resumo", nome: "Resumo" },
                    { id: "dre", nome: "Resultado (DRE)" },
                    { id: "pecas", nome: "Peças e vendedores" },
                    { id: "clientes", nome: "Clientes" },
                    { id: "fornecedores", nome: "Fornecedores" },
                    { id: "pagamentos", nome: "Pagamentos" }
                ]
                atual: tela.secao
                onEscolhido: id => tela.escolherSecao(id)
            }
            Pilulas {
                id: diasPainel
                Layout.fillWidth: false
                Layout.alignment: Qt.AlignRight
                nome: "Período"
                visible: tela.secao !== "resumo" && !tela.comPeriodo
                pequenas: true
                modelo: [{ id: "30", nome: "30 dias" }, { id: "90", nome: "90 dias" }, { id: "365", nome: "12 meses" }]
                atual: String(tela.dias)
                onEscolhido: id => tela.dias = parseInt(id)
            }
        }

        // Período e vendedor da DRE e dos indicadores.
        Linha {
            visible: tela.comPeriodo
            spacing: Tema.e3
            Layout.fillWidth: true
            Pilulas {
                id: periodos
                nome: "Período"
                pequenas: true
                modelo: [
                    { id: "hoje", nome: "Hoje" },
                    { id: "7dias", nome: "7 dias" },
                    { id: "mes", nome: "Mês atual" },
                    { id: "mes_anterior", nome: "Mês anterior" },
                    { id: "ano", nome: "Ano" },
                    { id: "personalizado", nome: "Escolher datas" }
                ]
                // A acesa é a dos números que estão na tela: com as datas abertas e ainda não vistas, continua a do período de
                // antes. "Escolher datas" abre as datas e, tocada de novo, fecha sem apagar o que foi escrito; outro período
                // fecha as datas e mostra os números dele.
                atual: tela.filtro.periodo
                onEscolhido: id => {
                    if (id === "personalizado") {
                        escolhaDatas.abertas = !escolhaDatas.abertas
                        if (!escolhaDatas.abertas)
                            return
                        Qt.callLater(de.focar)
                        if (de.texto && ate.texto)
                            escolhaDatas.aplicar(false)
                        return
                    }
                    escolhaDatas.abertas = false
                    tela.mudarFiltro({ periodo: id })
                }
            }
            Item { Layout.fillWidth: true }
            Selecao {
                id: vendedor
                visible: !escolhaDatas.visible && tela.filtro.periodo !== "personalizado"
                rotulo: ""
                modelo: ["Todos os vendedores"].concat(tela.vendedores.map(v => v.nome))
                Layout.preferredWidth: Tema.medida.janelinhaSenha / 2
                indice: tela.vendedores.findIndex(v => v.id === tela.filtro.vendedorId) + 1
                onEscolhido: tela.mudarFiltro({ vendedorId: indice > 0 ? tela.vendedores[indice - 1].id : "" })
            }
        }
        Linha {
            visible: tela.comPeriodo && !escolhaDatas.abertas && tela.filtro.periodo === "personalizado"
            Layout.fillWidth: true
            Nota {
                text: "De " + tela.filtro.de + " a " + tela.filtro.ate + " · " + vendedor.combo.currentText
                Layout.fillWidth: true
            }
            Botao {
                text: "Mudar"
                pequeno: true
                tipo: "secundario"
                onClicked: {
                    escolhaDatas.abertas = true
                    Qt.callLater(de.focar)
                }
            }
        }
        Flickable {
            id: escolhaDatas
            property bool abertas: false
            property var previa: null
            readonly property var comercial: previa?.comercial || null
            visible: tela.comPeriodo && abertas
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            contentHeight: campos.implicitHeight + Tema.margem
            boundsBehavior: Flickable.StopAtBounds
            ArrastoLista {}
            SeguirFoco { rolagem: escolhaDatas }
            ScrollBar.vertical: ScrollBar {}
            onAbertasChanged: lembranca?.mudou()
            onVisibleChanged: if (visible) mudouData()

            function mudouData() {
                previa = null
                if (de && ate) {
                    de.erro = ""
                    ate.erro = ""
                    if (visible && de.texto.length === 10 && ate.texto.length === 10)
                        prever.restart()
                }
                lembranca?.mudou()
            }
            function conferir() {
                prever.stop()
                const f = { periodo: "personalizado", de: de.texto, ate: ate.texto, vendedorId: tela.filtro.vendedorId }
                const r = Api.chamar("dre_apurar", Object.assign({ preverDatas: true }, f))
                previa = r.ok ? r.dados : null
                if (!r.ok) {
                    if (r.campo === "de")
                        de.erro = r.erro
                    else
                        ate.erro = r.erro === "A data final é antes da inicial." ? "A data final vem antes da inicial." : r.erro
                }
                return r.ok ? f : null
            }
            function aplicar(recolher) {
                const f = conferir()
                if (f) {
                    tela.mudarFiltro(f)
                    if (recolher) {
                        abertas = false
                        conteudo.item.forceActiveFocus(Qt.TabFocusReason)
                    }
                } else {
                    (de.erro ? de : ate).focar()
                }
            }
            Timer { id: prever; interval: 250; onTriggered: if (escolhaDatas.visible) escolhaDatas.conferir() }

            ColumnLayout {
                id: campos
                width: parent.width
                spacing: Tema.medida.entreCartoes
                Faixa {
                    titulo: "Escolher datas"
                    Layout.fillWidth: true
                    Linha {
                        Layout.fillWidth: true
                        Campo {
                            id: de
                            rotulo: "De"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.fillWidth: true
                            onTextoChanged: escolhaDatas.mudouData()
                            onConfirmado: ate.focar()
                        }
                        Campo {
                            id: ate
                            rotulo: "Até"
                            dica: "dd/mm/aaaa"
                            maximo: 10
                            Layout.fillWidth: true
                            onTextoChanged: escolhaDatas.mudouData()
                            onConfirmado: verDatas.clicked()
                        }
                        Selecao {
                            rotulo: "Vendedor"
                            modelo: vendedor.modelo
                            Layout.fillWidth: true
                            indice: vendedor.indice
                            onEscolhido: {
                                tela.mudarFiltro({ vendedorId: indice > 0 ? tela.vendedores[indice - 1].id : "" })
                                escolhaDatas.mudouData()
                            }
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Nota {
                            readonly property int dias: escolhaDatas.previa?.periodo?.dias || 0
                            text: dias ? "Período de " + dias + (dias === 1 ? " dia" : " dias") : ""
                            Layout.fillWidth: true
                        }
                        Botao {
                            id: verDatas
                            text: "Ver"
                            icone: "check"
                            onClicked: escolhaDatas.aplicar(true)
                        }
                    }
                }
                Linha {
                    visible: tela.secao === "pecas" && !!escolhaDatas.comercial
                    Layout.fillWidth: true
                    spacing: Tema.medida.entreNumeros
                    CartaoNumero {
                        rotulo: "Vendas líquidas"
                        sensivel: true
                        valor: escolhaDatas.comercial?.vendasLiquidas || ""
                        cor: Tema.cartaoDestaque
                        corValor: Tema.acao
                        Layout.preferredWidth: 1
                    }
                    CartaoNumero {
                        rotulo: "Vendas"
                        prefixo: ""
                        valor: String(escolhaDatas.comercial?.quantidade ?? "")
                        Layout.preferredWidth: 1
                    }
                    CartaoNumero {
                        rotulo: "Média por venda"
                        sensivel: true
                        valor: escolhaDatas.comercial?.ticket || ""
                        Layout.preferredWidth: 1
                    }
                }
            }
        }

        Loader {
            id: conteudo
            visible: !escolhaDatas.visible
            active: false
            Layout.fillWidth: true
            Layout.fillHeight: true
            source: ({
                resumo: "SecaoResumo.qml",
                dre: "SecaoDre.qml",
                pecas: "SecaoIndicadores.qml",
                clientes: "SecaoClientes.qml",
                fornecedores: "SecaoFornecedores.qml",
                pagamentos: "SecaoPagamentos.qml"
            })[tela.secao]
            onLoaded: {
                if (item.hasOwnProperty("vistas")) {
                    item.vendedores = Qt.binding(() => tela.vendedores)
                    item.mudarFiltro.connect(filtro => tela.mudarFiltro(filtro))
                    item.mudarSecao.connect((secao, vista) => tela.escolherSecao(secao, vista, tela.secao === "resumo"))
                    if (tela.vistaInicial && item.vistas.includes(tela.vistaInicial))
                        item.mostrar(tela.vistaInicial)
                }
                tela.vistaInicial = ""
                if (item.hasOwnProperty("dias"))
                    item.dias = Qt.binding(() => tela.dias)
                if (item.hasOwnProperty("filtro"))
                    item.filtro = Qt.binding(() => tela.filtro)
                if (typeof item.retomarBuscas === "function")
                    item.retomarBuscas(buscas)
                item.forceActiveFocus()
                if (tela.rascunhoRecuperado && tela.secao === "dre") {
                    item.retomarMeta(tela.rascunhoRecuperado, tela.trabalhoDesativadoId)
                    tela.rascunhoRecuperado = null
                }
            }
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        if (conteudo.item && typeof conteudo.item.carregar === "function")
            conteudo.item.carregar()
    }
}
