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
    readonly property var janela: ApplicationWindow.window
    property var itens: []
    property bool buscou: false

    function buscar() {
        const r = Api.chamar("vendas_listar", { tipo: "orcamento", texto: busca.texto, limite: 300 })
        if (r.ok) {
            itens = r.dados
            lista.currentIndex = itens.length > 0 ? 0 : -1
        }
        buscou = true
    }

    function abrir(i) {
        if (i >= 0 && i < itens.length)
            janela.abrir("TelaVenda", { vendaId: itens[i].id })
    }

    // O Esc e a seta fazem o mesmo (D-V3, decidida pelo dono em 07/11/2026:
    // com a busca preenchida, os dois voltam direto). limparBuscaAntes só
    // limparia a busca antes se a regra mudasse em Main.
    function aoEsc(daSeta) {
        if (busca.texto !== "" && janela.limparBuscaAntes(daSeta)) {
            busca.texto = ""
            buscar()
        } else {
            janela.voltar()
        }
    }

    Timer { id: espera; interval: 200; onTriggered: tela.buscar() }

    Shortcut {
        sequence: "F2"
        enabled: tela.StackView.status === StackView.Active
        onActivated: tela.janela.abrir("TelaVender")
    }

    Keys.onDownPressed: lista.currentIndex = Math.min(lista.currentIndex + 1, lista.count - 1)
    Keys.onUpPressed: lista.currentIndex = Math.max(lista.currentIndex - 1, 0)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.margem
        // 016 T011 (D20): sem margem embaixo; a folga fica depois do último item da lista.
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.margem - 12
        spacing: 14

        Cabecalho {
            titulo: "Orçamentos"
            subtitulo: "Monte o orçamento na tela Vender e escolha “Orçamento”" + (Tema.celular ? "" : " (F6)")
            Layout.fillWidth: true
            Botao {
                text: "Novo orçamento"
                icone: "mais"
                atalho: "F2"
                onClicked: tela.janela.abrir("TelaVender")
            }
        }

        Campo {
            id: busca
            icone: "busca"
            altura: 54
            tamanhoFonte: 18
            dica: "Cliente, número ou peça"
            Layout.fillWidth: true
            onEditado: espera.restart()
            onConfirmado: {
                // T068 (AUD-L-2, o mesmo defeito do bug 22): o Enter dado dentro da espera (o leitor
                // de código de barras manda o código e o Enter em poucos ms) agia sobre a lista de
                // antes. Agora a busca do texto atual sai na hora, nada abre e a pessoa escolhe na
                // lista; o texto fica selecionado para a próxima leitura trocar, e não juntar.
                if (espera.running) {
                    espera.stop()
                    tela.buscar()
                    busca.focar()
                    return
                }
                tela.abrir(lista.currentIndex)
            }
        }

        ListView {
            ArrastoLista {}
            id: lista
            objectName: "listaDeOrcamentos"
            // 016 T011 (D20): a lista vai até a borda; a margem fica só depois do último item.
            footer: FolgaDoFim { objectName: "fimDeListaDeOrcamentos" }
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            model: tela.itens
            currentIndex: -1
            highlightMoveDuration: 0
            keyNavigationEnabled: false
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            delegate: LinhaVenda {
                required property var modelData
                required property int index
                width: lista.width
                item: modelData
                indice: index
                atual: lista.currentIndex === index
                onAbrir: tela.abrir(index)
            }
            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(560, parent.width - 40)
                visible: tela.buscou && tela.itens.length === 0
                spacing: 12
                Titulo {
                    text: busca.texto === "" ? "Nenhum orçamento ainda" : "Nada encontrado"
                    font.pixelSize: 32
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
                Nota {
                    text: "Na tela Vender, ponha as peças no carrinho e escolha “Orçamento”. Ele sai impresso em A4 e depois vira venda com um clique."
                    font.pixelSize: 16
                    horizontalAlignment: Text.AlignHCenter
                    Layout.fillWidth: true
                }
            }
        }
    }

    StackView.onActivated: {
        if (janela && janela.retornandoDeF11)
            return
        buscar()
        busca.focarCursor()
    }
}
