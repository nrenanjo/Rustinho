import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Orçamentos: lista, busca e atalho para fazer um novo (na tela Vender).
FocusScope {
    id: tela
    // Como esta tela aparece na orientação da navegação guiada ("Depois o
    // Rustinho volta para …").
    readonly property string nomeNaNavegacao: "Orçamentos"
    property var itens: []
    property bool buscou: false
    property string textoConsultado: ""
    property string buscaInicial: ""
    // “Ver todos” mantém a proteção do Início mesmo se a pessoa limpar o filtro.
    readonly property bool cobrirValores: buscaInicial !== ""
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaOrcamentos"; onBuscaReposta: tela.buscar() }
    StackView.onRemoved: buscas.sair()
    Component.onCompleted: {
        buscas.iniciar()
        buscas.mostrar(busca, "orcamentos", "", !!buscaInicial, "", buscaInicial)
    }

    function buscar() {
        const r = Api.chamar("vendas_listar", { tipo: "orcamento", texto: busca.texto, todas: true })
        const mesma = textoConsultado === busca.texto
        if (r.ok) {
            if (mesma && itens.length)
                lista.refazerNoLugar(() => itens = r.dados)
            else {
                itens = r.dados
                lista.currentIndex = itens.length > 0 && !buscas.textoReposto ? 0 : -1
                lista.positionViewAtBeginning()
            }
            textoConsultado = busca.texto
        } else {
            // Uma falha na atualização não apaga a lista. Outra busca nunca abre o resultado antigo.
            if (!mesma) {
                itens = []
                lista.currentIndex = -1
            }
            ServicosDaTela.avisar(r.erro, "erro", {botao: "Tentar de novo", autor: tela, acao: () => tela.buscar()})
        }
        buscou = r.ok
    }

    function abrir(i, cobrir) {
        if (i >= 0 && i < itens.length) {
            const ficha = {vendaId: itens[i].id}
            if (cobrir)
                ficha.cobrirValores = true
            ServicosDaTela.abrir("TelaVenda", ficha)
        }
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && ServicosDaTela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            buscar()
        } else {
            ServicosDaTela.voltar()
        }
    }


    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active && !ServicosDaTela.temJanelinhaAberta
        onActivated: ServicosDaTela.abrir("TelaVender")
    }

    Keys.onDownPressed: lista.andarNaLista(1)
    Keys.onUpPressed: lista.andarNaLista(-1)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.medida.topo
        spacing: Tema.baixo ? Tema.e2 : Tema.medida.entreCartoes

        Cabecalho {
            titulo: "Orçamentos"
            subtitulo: "Balcão · Propostas salvas"
            Layout.fillWidth: true
            Botao {
                text: "Novo orçamento"
                icone: "mais"
                atalho: "F2"
                onClicked: ServicosDaTela.abrir("TelaVender")
            }
        }
        BuscaDaLista {
            id: busca
            icone: "busca"
            altura: Tema.medida.busca
            tamanhoFonte: Tema.letra.lista.pixelSize
            dica: "Buscar por número, cliente ou peça"
            Layout.fillWidth: true
            onPesquisar: tela.buscar()
            onAbrirResultado: tela.abrir(lista.currentIndex, tela.cobrirValores)
        }
        SuperficieCartao {
            visible: lista.count > 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: Layout.maximumHeight
            Layout.maximumHeight: lista.contentHeight + lista.anchors.topMargin + lista.anchors.bottomMargin
            CabecalhoLista {
                id: colunas
                objectName: "colunasOrcamentos"
                width: parent.width
                visible: !lista.compacta
                colunasDaLista: [
                    {titulo: "Nº", largura: 2 * Tema.medida.alvo}, {titulo: "Cliente"},
                    {titulo: "Criado em", largura: 2 * Tema.medida.linhaDupla},
                    {titulo: "Válido até", largura: 2 * Tema.medida.linhaDupla},
                    {titulo: "Situação", largura: 2 * Tema.medida.linhaDupla},
                    {titulo: "Total", largura: 2 * Tema.medida.linhaDupla, direita: true}
                ]
            }
            ListaBase {
                id: lista
                objectName: "listaDeOrcamentos"
                readonly property bool compacta: Tema.estreito || width < Tema.medida.janelinhaMaxima
                anchors.fill: parent
                anchors.topMargin: compacta ? Tema.raioCartao : colunas.height
                anchors.bottomMargin: Tema.raioCartao
                footer: FolgaDoFim { objectName: "fimDeListaDeOrcamentos" }
                model: tela.itens
                delegate: LinhaVenda {
                    required property var modelData
                    required property int index
                    item: modelData
                    indice: index
                    atual: lista.currentIndex === index
                    discreto: tela.cobrirValores
                    onAbrir: tela.abrir(index, discreto)
                }
            }
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: 0
            EstadoVazio {
                anchors.fill: parent
                visible: tela.buscou && !lista.count
                titulo: busca.texto === "" ? "Nenhum orçamento ainda" : "Nada encontrado"
                texto: busca.texto === "" ? "No Vender, ponha as peças no carrinho e escolha “Salvar como orçamento”. Ele sai impresso e depois vira venda com um clique." : ""
                acao: busca.texto === "" ? "Novo orçamento" : "Limpar busca"
                comoLink: true
                onAcionado: {
                    if (!busca.texto)
                        ServicosDaTela.abrir("TelaVender")
                    else {
                        busca.texto = ""
                        tela.buscar()
                        busca.focarCursor()
                    }
                }
            }
        }
    }

    StackView.onActivated: {
        if (ServicosDaTela.retornandoDeF11)
            return
        buscar()
        busca.focarCursor()
    }
}
