import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Trocas e devoluções: achar a venda para devolver, os vales-troca em
// aberto e as devoluções já feitas (que dá para desfazer).
FocusScope {
    id: tela
    property var anotacao: null
    property string devolucaoInicial: ""
    property string buscaInicial: ""
    // H16 (7.2, técnica DP-26): a linha tocada fica escolhida e mostra as ações
    // que antes só apareciam com o mouse em cima (no toque não há "em cima").
    property string linhaEscolhida: ""
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Trocas e devoluções"
    property string secao: "devolver"
    property var vendas: []
    property var vales: []
    property var feitas: []
    property bool buscou: false

    readonly property var lista: secao === "devolver" ? quadroVendas.lista : secao === "vales" ? listaVales : listaFeitas
    readonly property bool compacta: corpo.width < Tema.medida.janelinhaMaxima + Tema.medida.linha
    readonly property int numero: Tema.medida.campo * 2
    readonly property int valor: Tema.medida.linhaDupla * 2
    readonly property int acoes: Tema.medida.linhaDupla * 4

    function alturaDoQuadro(lista, limite) {
        if (!lista.count || lista.contentHeight <= 0) return limite
        return Math.min(limite, lista.contentHeight
                        + lista.anchors.topMargin + lista.anchors.bottomMargin)
    }

    function semAcentos(s) {
        return String(s).normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase()
    }

    function carregar() {
        let r
        if (secao === "devolver") {
            r = Api.chamar("vendas_listar", { tipo: "venda", texto: busca.texto, todas: true })
            if (r.ok) lista.refazerNoLugar(() => vendas = r.dados.filter(v => v.situacao === "concluida"))
        } else if (secao === "vales") {
            r = Api.chamar("vales_abertos", { id: "" })
            const texto = semAcentos(busca.texto.trim())
            if (r.ok) lista.refazerNoLugar(() => vales = r.dados.filter(v => semAcentos(v.numero + " " + v.cliente).includes(texto)))
        } else {
            r = Api.chamar("devolucoes_listar", { texto: busca.texto })
            if (r.ok) lista.refazerNoLugar(() => feitas = r.dados)
        }
        buscou = r.ok
        if (r.ok && secao === "feitas" && devolucaoInicial) {
            const i = feitas.findIndex(d => d.id === devolucaoInicial)
            devolucaoInicial = ""
            if (i >= 0) {
                listaFeitas.irParaLinha(i, true)
                listaFeitas.positionViewAtIndex(i, ListView.Beginning)
                listaFeitas.currentItem.forceActiveFocus()
                detalhe.mostrar(feitas[i], false, true)
            }
        }
        if (!r.ok) {
            // A lista de antes não é a do texto de agora: na tela, a pessoa abriria a venda errada.
            if (secao === "devolver") vendas = []
            else if (secao === "vales") vales = []
            else feitas = []
            ServicosDaTela.avisar(Tema.sigiloTexto(r.erro), "erro", {botao: "Tentar de novo", acao: () => tela.carregar()})
        }
    }

    function usar(id) {
        ServicosDaTela.abrir("TelaVender", { valeId: id })
    }

    function desfazer(d, rec) {
        if (d.cancelada || d.valeUsado) return
        const forma = d.como.toLowerCase()
        const efeitos = [forma.includes("vale") ? "O vale-troca é cancelado e as peças saem de novo do estoque." : "As peças saem de novo do estoque."]
        if (d.emDinheiro) {
            const caixa = Api.chamar("caixa_estado", {})
            const onde = !caixa.ok ? "" : caixa.dados.aberto ? ", que entram nesta gaveta" : ", que entram no Caixa geral"
            efeitos.push("O cliente devolve R$ " + d.emDinheiro + onde + ".")
        } else if (forma.includes("dinheiro")) efeitos.push("O cliente devolve o dinheiro ao caixa.")
        if (forma.includes("pix"))
            efeitos.push("O cliente precisa devolver " + (d.emPix ? "R$ " + d.emPix : "o valor") + ". O Rustinho não cobra sozinho.")
        if (forma.includes("crediário")) efeitos.push("A dívida do cliente volta a contar.")
        pergunta.perguntar("Desfazer a devolução " + d.numero + "?", Tema.sigiloTexto(efeitos.join(" ")), "Desfazer",
            (m, pronto, dados) => ServicosDaTela.chamarGerente("devolucao_desfazer", dados,
                r => pronto(r.ok ? r : Object.assign({}, r, {erro:Tema.sigiloTexto(r.erro)}))), "", "",
            {comando: "devolucao_desfazer", nome: "Desfazer devolução", campos: {id: d.id}}, rec)
        pergunta.mensagem = Qt.binding(() => Tema.sigiloTexto(efeitos.join(" ")))
    }

    function imprimir(tipo, id) {
        Api.imprimir(tipo, id, r => ServicosDaTela.avisarImpressao(
            r && !r.ok ? Object.assign({}, r, {erro:Tema.sigiloTexto(r.erro)}) : r))
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            carregar()
        } else {
            ServicosDaTela.voltar()
        }
    }

    function focarBusca() {
        busca.focar()
    }

    BuscasDaTela {
        id: buscas
        nomeDaTela: "busca/TelaTrocas"
        onBuscaReposta: tela.carregar()
    }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciar()
        if (secao === "devolver")
            secao = buscas.ultima("trocas", ["devolver", "feitas", "vales"], secao, s => tela.secao = s)
        buscas.mostrar(busca, "trocas", secao, !!devolucaoInicial, "", buscaInicial)
    }
    onSecaoChanged: {
        if (!buscas?.lida) return
        buscas.mostrar(busca, "trocas", secao)
        buscou = false
        carregar()
    }


    ColumnLayout {
        id: corpo
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.topMargin: Tema.medida.topo
        anchors.bottomMargin: Tema.e4
        spacing: Tema.e4

        Cabecalho {
            readonly property var daLoja: ServicosDaTela.estado
            titulo: "Trocas e devoluções"
            subtitulo: Tema.sigiloTexto("Balcão" + (daLoja.caixa ? " · " + daLoja.caixa : ""))
            sensivel: true
            Layout.fillWidth: true
        }
        Pilulas {
            objectName: "abasDeTrocas"
            nome: "O que mostrar"
            modelo: [
                { id: "devolver", nome: "Devolver" },
                { id: "vales", nome: "Vales-troca" },
                { id: "feitas", nome: "Já devolvidas" }
            ]
            atual: tela.secao
            onEscolhido: id => tela.secao = id
        }
        BuscaDaLista {
            id: busca
            icone: "busca"
            tamanhoFonte: Tema.letra.lista.pixelSize
            dica: Tema.estreito ? (tela.secao === "vales" ? "Nº do vale ou cliente" : tela.secao === "feitas" ? "Devolução, venda ou peça" : "Venda, cliente ou peça")
                : tela.secao === "devolver" ? "Buscar por número, cliente ou peça"
                : tela.secao === "vales" ? "Buscar por número do vale ou cliente" : "Buscar por devolução, venda, cliente ou peça"
            Layout.fillWidth: true
            onPesquisar: tela.carregar()
            onAbrirResultado: {
                if (!tela.buscou || buscas.textoReposto) return
                if (tela.secao === "devolver" && tela.vendas.length === 1) {
                    ServicosDaTela.abrir("TelaDevolucao", { vendaId: tela.vendas[0].id })
                } else if (tela.lista.count) {
                    tela.lista.irParaLinha(0)
                    tela.lista.currentItem?.forceActiveFocus()
                }
            }
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            VendasDoCaixa {
                id: quadroVendas
                visible: tela.secao === "devolver"
                enabled: tela.buscou
                width: parent.width
                height: tela.alturaDoQuadro(quadroVendas.lista, parent.height)
                registros: tela.vendas
                paraTroca: true
                varios: true
                vazio: busca.texto ? "Nenhuma venda encontrada para “" + Tema.sigiloTexto(busca.texto) + "”." : "Nenhuma venda ainda."
                orientacao: "Procure pelo número que está no comprovante da venda, pelo nome do cliente ou pela peça."
                onEscolheu: v => ServicosDaTela.abrir("TelaDevolucao", { vendaId: v.id })
            }
            SuperficieCartao {
                visible: tela.secao === "vales"
                enabled: tela.buscou
                width: parent.width
                height: tela.alturaDoQuadro(listaVales, parent.height)
                CabecalhoLista {
                    id: cabVales
                    visible: !tela.compacta
                    width: parent.width
                    colunasDaLista: [{titulo:"Nº", largura:tela.numero}, {titulo:"Cliente"}, {titulo:"Emissão", largura:tela.valor},
                        {titulo:"Saldo", largura:tela.valor, direita:true}, {titulo:"Ações", largura:tela.acoes, direita:true}]
                }
                ListaBase {
                    id: listaVales
                    objectName: "listaDeVales"
                    anchors.fill: parent
                    anchors.topMargin: cabVales.visible ? cabVales.height : Tema.e3
                    anchors.bottomMargin: Tema.e3
                    footer: null // o quadro acompanha as linhas e já tem a folga dele: com outra dentro, a lista que cabe inteira rolava
                    model: tela.vales
                    delegate: LinhaBase {
                        id: lv
                        required property var modelData
                        required property int index
                        readonly property var v: modelData
                        ordemDaLinha: index
                        duasLinhas: true
                        nomeDaLinha: ["Vale " + v.numero, cliente.text, origem.text, v.quando, saldo.text].join(", ")
                        onLinhaAtualChanged: if (linhaAtual) tela.linhaEscolhida = "vale:" + v.id
                        onAbriuLinha: detalhe.mostrar(v, true)
                        GridLayout {
                            Layout.fillWidth: true
                            columns: tela.compacta ? 1 : 5
                            columnSpacing: Tema.medida.vaoLinha
                            rowSpacing: Tema.e1
                            Titulo {
                                text: (tela.compacta ? "Vale " : "") + lv.v.numero
                                font: Tema.letra.lista
                                Layout.preferredWidth: tela.numero
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                spacing: Tema.e1
                                Titulo {
                                    id: cliente
                                    text: Tema.sigiloTexto(lv.v.cliente || "Sem cliente")
                                    font: Tema.letra.lista
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Nota {
                                    id: origem
                                    text: lv.v.vendaNumero ? "da venda " + lv.v.vendaNumero : ""
                                    visible: text !== ""
                                    font: Tema.letra.apoio
                                }
                            }
                            Titulo {
                                text: lv.v.quando.split(" ")[0]
                                font: Tema.letra.lista
                                Layout.preferredWidth: tela.valor
                            }
                            Titulo {
                                id: saldo
                                text: "R$ " + Tema.valor(lv.v.saldo)
                                font: Tema.letra.lista
                                horizontalAlignment: tela.compacta ? Text.AlignLeft : Text.AlignRight
                                wrapMode: Text.Wrap
                                Layout.preferredWidth: tela.valor
                            }
                            RowLayout {
                                Layout.preferredWidth: tela.acoes
                                spacing: Tema.e2
                                Botao {
                                    text: "Imprimir"
                                    activeFocusOnTab: lv.entraNoTab
                                    icone: "impressora"
                                    tipo: "discreto"
                                    pequeno: true
                                    onClicked: tela.imprimir("vale", lv.v.id)
                                }
                                Botao {
                                    text: "Usar no Vender"
                                    activeFocusOnTab: lv.entraNoTab
                                    tipo: "secundario"
                                    pequeno: true
                                    onClicked: tela.usar(lv.v.id)
                                }
                            }
                        }
                    }
                }
                VazioDaLista {
                    visible: tela.buscou && listaVales.count === 0
                    anchors.fill: listaVales
                    anchors.leftMargin: Tema.e4
                    anchors.rightMargin: Tema.e4
                    titulo: busca.texto ? "Nenhum vale-troca encontrado para “" + Tema.sigiloTexto(busca.texto) + "”." : "Nenhum vale-troca em aberto."
                    texto: "O vale-troca nasce na devolução. No Vender, ele aparece no Receber para pagar a compra nova."
                }
            }
            SuperficieCartao {
                visible: tela.secao === "feitas"
                enabled: tela.buscou
                width: parent.width
                height: tela.alturaDoQuadro(listaFeitas, parent.height)
                CabecalhoLista {
                    id: cabFeitas
                    visible: !tela.compacta
                    width: parent.width
                    colunasDaLista: [{titulo:"Devolução", largura:tela.numero + Tema.e6}, {titulo:"Venda", largura:tela.numero},
                        {titulo:"Cliente"}, {titulo:"Forma", largura:tela.numero * 2}, {titulo:"Valor", largura:tela.valor, direita:true}]
                }
                ListaBase {
                    id: listaFeitas
                    objectName: "listaDeTrocasFeitas"
                    anchors.fill: parent
                    anchors.topMargin: cabFeitas.visible ? cabFeitas.height : Tema.e3
                    anchors.bottomMargin: Tema.e3
                    footer: null // o quadro acompanha as linhas e já tem a folga dele: com outra dentro, a lista que cabe inteira rolava
                    model: tela.feitas
                    delegate: LinhaBase {
                        id: lf
                        required property var modelData
                        required property int index
                        readonly property var d: modelData
                        readonly property color tinta: d.cancelada ? corDoApoio : corDoTexto
                        ordemDaLinha: index
                        duasLinhas: true
                        nomeDaLinha: Tema.sigiloTexto(["Devolução " + d.numero, "venda " + d.vendaNumero, d.cliente, d.itens, d.como,
                            quantia.text, d.cancelada ? "desfeita" : ""].join(", "))
                        onLinhaAtualChanged: if (linhaAtual) tela.linhaEscolhida = "troca:" + d.id
                        onAbriuLinha: detalhe.mostrar(d, false)
                        GridLayout {
                            Layout.fillWidth: true
                            columns: tela.compacta ? 1 : 5
                            columnSpacing: Tema.medida.vaoLinha
                            rowSpacing: Tema.e1
                            ColumnLayout {
                                Layout.preferredWidth: tela.numero + Tema.e6
                                spacing: Tema.e1
                                Titulo {
                                    text: (tela.compacta ? "Devolução " : "") + lf.d.numero
                                    font: Tema.letra.lista
                                    color: lf.tinta
                                }
                                Chip { visible: !!lf.d.cancelada; texto: "Desfeita" }
                            }
                            Titulo {
                                text: (tela.compacta ? "Venda " : "") + lf.d.vendaNumero
                                font: Tema.letra.lista
                                color: lf.tinta
                                Layout.preferredWidth: tela.numero
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                Layout.preferredWidth: 0
                                spacing: Tema.e1
                                Titulo {
                                    text: Tema.sigiloTexto(lf.d.cliente || "Sem cliente")
                                    font: Tema.letra.lista
                                    color: lf.tinta
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                                Nota {
                                    text: Tema.sigiloTexto(lf.d.itens)
                                    font: Tema.letra.apoio
                                    wrapMode: Text.Wrap
                                    Layout.fillWidth: true
                                }
                            }
                            Titulo {
                                text: Tema.sigiloTexto(lf.d.como)
                                font: Tema.letra.lista
                                color: lf.tinta
                                Layout.preferredWidth: tela.numero * 2
                                Layout.fillWidth: tela.compacta
                                wrapMode: Text.Wrap
                            }
                            Titulo {
                                id: quantia
                                text: "R$ " + Tema.valor(lf.d.valor)
                                color: lf.tinta
                                font.family: Tema.texto
                                font.pixelSize: Tema.letra.lista.pixelSize
                                font.strikeout: !!lf.d.cancelada
                                horizontalAlignment: tela.compacta ? Text.AlignLeft : Text.AlignRight
                                Layout.preferredWidth: tela.valor
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                }
                VazioDaLista {
                    visible: tela.buscou && listaFeitas.count === 0
                    anchors.fill: listaFeitas
                    anchors.leftMargin: Tema.e4
                    anchors.rightMargin: Tema.e4
                    titulo: busca.texto ? "Nada encontrado para “" + Tema.sigiloTexto(busca.texto) + "”." : "Nenhuma devolução ainda."
                }
            }
        }
    }

    Painel {
        id: detalhe
        soInforma: true
        property var item: ({})
        property bool vale: false
        function mostrar(d, ehVale, daVenda) {
            item = d
            vale = ehVale
            voltarUmPasso = daVenda ? () => {
                detalhe.close()
                ServicosDaTela.voltar()
                return true
            } : null
            open()
        }
        titulo: (vale ? "Vale-troca " : "Devolução ") + (item.numero ?? "")
        contentItem: ColumnLayout {
            spacing: Tema.e3
            MioloDaJanelinha {
                Nota {
                    text: Tema.sigiloTexto(detalhe.vale
                        ? [detalhe.item.cliente || "Sem cliente", detalhe.item.vendaNumero ? "da venda " + detalhe.item.vendaNumero : ""].filter(Boolean).join(" · ")
                        : ["Venda " + detalhe.item.vendaNumero, detalhe.item.cliente, detalhe.item.quando,
                           detalhe.item.usuario ? "por " + detalhe.item.usuario : ""].filter(Boolean).join(" · "))
                    Layout.fillWidth: true
                    wrapMode: Text.Wrap
                }
                Chip { visible: !detalhe.vale && !!detalhe.item.cancelada; texto: "Desfeita" }
                Faixa {
                    visible: detalhe.vale
                    titulo: "Saldo do vale"
                    emDestaque: true
                    Layout.fillWidth: true
                    Titulo { text: "R$ " + Tema.valor(detalhe.item.saldo); font: Tema.letra.numero }
                }
                Nota {
                    text: Tema.sigiloTexto(detalhe.vale
                        ? "Valor de quando foi feito  R$ " + Tema.valor(detalhe.item.valor) + "\nEmissão  " + detalhe.item.quando + "\nCaixa  " + detalhe.item.caixa
                        : "Peças  " + detalhe.item.itens + "\nMotivo  " + detalhe.item.motivo + "\nForma  " + detalhe.item.como
                          + "\nValor  R$ " + Tema.valor(detalhe.item.valor))
                    font: Tema.letra.corpo
                    wrapMode: Text.Wrap
                    Layout.fillWidth: true
                }
                Nota {
                    visible: !detalhe.vale && !!detalhe.item.valeUsado
                    text: "O vale-troca já foi usado numa compra. Cancele aquela venda antes."
                    Layout.fillWidth: true
                }
            }
            GridLayout {
                columns: Tema.estreito ? 1 : 2
                Layout.alignment: Qt.AlignRight
                columnSpacing: Tema.e2
                rowSpacing: Tema.e2
                Botao {
                    text: detalhe.vale ? "Imprimir" : "Imprimir comprovante"
                    icone: "impressora"
                    tipo: "secundario"
                    onClicked: tela.imprimir(detalhe.vale ? "vale" : "devolucao", detalhe.item.id)
                }
                Botao {
                    visible: detalhe.vale
                    text: "Usar no Vender"
                    onClicked: { detalhe.close(); tela.usar(detalhe.item.id) }
                }
                Botao {
                    visible: !detalhe.vale && !detalhe.item.cancelada && !detalhe.item.valeUsado
                    text: "Desfazer"
                    tipo: "perigoSuave"
                    onClicked: { detalhe.close(); tela.desfazer(detalhe.item) }
                }
                Botao {
                    visible: !detalhe.vale && !!detalhe.item.valeUsado && !!detalhe.item.valeVendaId
                    text: "Ver a venda"
                    onClicked: { detalhe.close(); ServicosDaTela.abrir("TelaVenda", {vendaId: detalhe.item.valeVendaId, cobrirValores: true}) }
                }
            }
        }
    }

    PerguntaMotivo {
        id: pergunta
        onFeito: {
            ServicosDaTela.avisar("Devolução desfeita.", "ok")
            tela.carregar()
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        carregar()
        if (!detalhe.visible) busca.focar()
        if (anotacao) {
            const d = feitas.find(x => x.id === anotacao.estado.id)
            if (d && !d.cancelada && !d.valeUsado)
                desfazer(d, anotacao)
            else
                ServicosDaTela.avisar("Não dá para desfazer esta devolução agora. Confira a lista de trocas.", "info")
            anotacao = null
        }
    }
}
