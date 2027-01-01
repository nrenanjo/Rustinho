import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Estoque que orienta: o que comprar (e quanto), as encomendas de clientes,
// o que mais vende e o que está parado. Uma parte de cada vez, nas pílulas.
// Faz parte da pílula unida "Estoque / Fornecedores" (0.9.15).
FocusScope {
    id: tela
    property var anotacao: null
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Estoque"
    property string secao: "comprar"
    readonly property bool comResultados: !!conteudo.item?.visible && !!conteudo.item?.dados?.resultados
    // 10a (C8): a encomenda que a notificação pediu ("encomenda:<id>").
    property string alvo: ""
    property string buscaInicial: ""
    property bool comDestino: false
    property var buscasAnteriores: null
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaEstoque"; onBuscaReposta: reporSecao(conteudo.item) }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciar(buscasAnteriores)
        if (!comDestino && secao === "comprar" && alvo === "")
            secao = buscas.ultima("estoque", ["comprar", "encomendas", "vendidos", "parados"], secao, s => tela.secao = s)
        conteudo.active = true
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // os dois voltam direto). limparBuscaAntes só deixaria a seção limpar a
    // busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (conteudo.item?.detalheId) {
            if (voltaCompra?.id === conteudo.item.detalheId) secao = "comprar"
            else conteudo.item.voltarDaFicha()
            return
        }
        if (ServicosDaTela.limparBuscaAntes(daSeta) && conteudo.item && typeof conteudo.item.aoEsc === "function" && conteudo.item.aoEsc())
            return
        ServicosDaTela.voltar()
    }

    property bool imprimindo: false
    property string detalhePedido: ""
    property var voltaCompra: null

    function encomendas(id) {
        if (id) {
            const lista = conteudo.item.listaDeItens
            voltaCompra = { id: id, indice: lista.currentIndex, y: lista.contentY - lista.originY }
            detalhePedido = id
            comDestino = true
        }
        secao = "encomendas"
    }

    function imprimirLista() {
        imprimindo = true
        Api.imprimir("lista_compra", "", r => {
            if (tela) tela.imprimindo = false
            if (!r)
                return
            if (!r.ok)
                ServicosDaTela.avisar(r.erro, "erro")
            else if (r.dados.impresso)
                ServicosDaTela.avisar("Enviado para a impressora.", "ok")
        })
    }

    Flickable {
        id: pagina
        objectName: "rolagemDoEstoque"
        anchors.fill: parent
        contentWidth: width
        contentHeight: corpo.height + corpo.y
        interactive: contentHeight > height
        boundsBehavior: Flickable.StopAtBounds
        ArrastoLista {}
        SeguirFoco { rolagem: pagina; ignorar: conteudo.item }
        ScrollBar.vertical: ScrollBar { visible: pagina.interactive }

        ColumnLayout {
            id: corpo
            x: Tema.medida.margem
            y: Tema.medida.topo
            width: pagina.width - 2 * x
            // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
            height: Math.max(pagina.height - y, implicitHeight)
            spacing: Tema.medio || Tema.baixo ? Tema.e3 : Tema.e4

            Cabecalho {
                sensivel: true
                titulo: "Estoque / Fornecedores"
                subtitulo: "Reposição, encomendas e giro das peças"
                Layout.fillWidth: true
                Botao {
                    visible: tela.secao === "comprar"
                    enabled: !tela.imprimindo
                    text: "Imprimir lista"
                    icone: "impressora"
                    tipo: "secundario"
                    onClicked: tela.imprimirLista()
                }
                Botao {
                    visible: tela.secao === "encomendas"
                    text: "Nova encomenda"
                    icone: "mais"
                    onClicked: conteudo.item.nova()
                }
            }

            GridLayout {
                id: grupos
                readonly property bool emUma: principal.implicitWidth + partes.implicitWidth + Tema.raioCartao <= corpo.width
                Layout.fillWidth: true
                columns: emUma ? 2 : 1
                rowSpacing: Tema.e1
                columnSpacing: Tema.raioCartao
                Pilulas {
                    id: principal
                    Layout.fillWidth: true
                    nome: "Estoque ou Fornecedores"
                    modelo: [{ id: "estoque", nome: "Estoque" }, { id: "fornecedores", nome: "Fornecedores" }]
                    atual: "estoque"
                    onEscolhido: id => {
                        if (id === "fornecedores")
                            ServicosDaTela.substituir("TelaPessoas", buscas.passar({ papel: "fornecedor" }))
                    }
                }

                Pilulas {
                    id: partes
                    Layout.alignment: Qt.AlignRight
                    Layout.maximumWidth: grupos.emUma ? implicitWidth : corpo.width
                    nome: "Parte do Estoque"
                    pequenas: true
                    modelo: [
                        { id: "comprar", nome: "O que comprar" },
                        { id: "encomendas", nome: "Encomendas" },
                        { id: "vendidos", nome: "Mais vendidos" },
                        { id: "parados", nome: "Parados" }
                    ]
                    atual: tela.secao
                    onEscolhido: id => tela.secao = id
                }
            }

            Loader {
                id: conteudo
                active: false
                Layout.minimumHeight: Tema.estreito ? Tema.medida.linhaDupla * 3 : Tema.medida.linhaDupla * 4
                Layout.fillWidth: true
                Layout.fillHeight: true
                source: ({
                    comprar: "SecaoComprar.qml",
                    encomendas: "SecaoEncomendas.qml",
                    vendidos: Qt.platform.os === "android" ? "SecaoVendidos.qml" : "GiroDoEstoque.qml",
                    parados: "SecaoParados.qml"
                })[tela.secao]
                onLoaded: {
                    buscas.vistaPendente = { estoque: tela.secao }
                    if (tela.secao === "encomendas" && tela.buscaInicial) {
                        item.retomarBuscas(buscas, true, tela.buscaInicial)
                        tela.buscaInicial = ""
                        // A consulta direta já abre a ficha. O alvo dos avisos só destaca a linha.
                        if (tela.detalhePedido)
                            tela.alvo = ""
                    } else {
                        item.retomarBuscas(buscas, tela.comDestino || tela.alvo !== "")
                    }
                    tela.comDestino = false
                    if (tela.alvo !== "" && item.alvo !== undefined) {
                        item.alvo = tela.alvo
                        tela.alvo = ""
                    }
                    if (tela.secao === "comprar")
                        item.verEncomendas.connect(tela.encomendas)
                    item.forceActiveFocus()
                    if (tela.secao === "encomendas" && tela.detalhePedido) {
                        item.abrirDetalhe(tela.detalhePedido)
                        tela.detalhePedido = ""
                    } else if (tela.secao === "comprar" && tela.voltaCompra) {
                        const antes = tela.voltaCompra
                        const lista = item.listaDeItens
                        Qt.callLater(() => {
                            if (!lista) return
                            lista.irParaLinha(antes.indice, true)
                            lista.contentY = lista.originY + antes.y
                            lista.forceActiveFocus()
                        })
                        tela.voltaCompra = null
                    } else tela.voltaCompra = null
                    if (tela.anotacao) {
                        item.retomarAnotacao(tela.anotacao)
                        tela.anotacao = null
                    }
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
