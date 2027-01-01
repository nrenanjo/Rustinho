import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Consulta aberta por “Ver todos”. Trocas continua com a própria lista de vendas concluídas.
FocusScope {
    id: tela
    readonly property string nomeNaNavegacao: "Vendas"
    property string buscaInicial: ""
    BuscasDaTela { id: buscas; nomeDaTela: "busca/TelaVendas" }
    Component.onCompleted: {
        buscas.iniciar()
        buscas.mostrar(buscaVendas, "vendas", "", !!buscaInicial, "", buscaInicial)
    }
    StackView.onRemoved: buscas.sair()
    StackView.onActivated: buscaVendas.focarCursor()
    DestinosBusca { id: destino }
    ConsultaDoDestino {
        id: consulta
        lista: "vendas"
        busca: buscaVendas.texto
        ativa: tela.visible
        onRecebeuChanged: if (recebeu) listaVendas.currentIndex = itens.length && !buscas.textoReposto ? 0 : -1
    }
    function focarBusca() { buscaVendas.focar() }
    function aoEsc(daSeta) { ServicosDaTela.voltar() }
    function abrir(indice) {
        const venda = consulta.itens[indice]
        if (venda)
            destino.abrir("vendas", buscaVendas.texto, venda)
    }
    Keys.onDownPressed: listaVendas.andarNaLista(1)
    Keys.onUpPressed: listaVendas.andarNaLista(-1)

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: Tema.medida.margem
        anchors.bottomMargin: 0
        anchors.topMargin: Tema.medida.topo
        spacing: Tema.baixo ? Tema.e2 : Tema.medida.entreCartoes
        Cabecalho {
            titulo: "Vendas"
            subtitulo: "Concluídas e canceladas"
            sensivel: true
            Layout.fillWidth: true
        }
        BuscaDaLista {
            id: buscaVendas
            icone: "busca"
            altura: Tema.medida.busca
            tamanhoFonte: Tema.letra.lista.pixelSize
            dica: "Buscar por número, cliente ou peça"
            Layout.fillWidth: true
            onAbrirResultado: tela.abrir(listaVendas.currentIndex)
        }
        SuperficieCartao {
            visible: listaVendas.count > 0
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.maximumHeight: listaVendas.contentHeight + 2 * Tema.raioCartao
            ListaBase {
                id: listaVendas
                objectName: "listaDeVendas"
                anchors.fill: parent
                anchors.topMargin: Tema.raioCartao
                anchors.bottomMargin: Tema.raioCartao
                model: consulta.itens
                delegate: LinhaBase {
                    id: linha
                    required property var modelData
                    required property int index
                    ordemDaLinha: index
                    duasLinhas: true
                    nomeDaLinha: [modelData.titulo, modelData.detalhe, estado.texto, total.text].filter(Boolean).join(", ")
                    onAbriuLinha: tela.abrir(index)
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: Tema.e1
                        Text {
                            text: linha.modelData.titulo
                            textFormat: Text.PlainText
                            font: linha.letraDoNome
                            color: linha.corDoNome
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                        Text {
                            text: linha.modelData.detalhe || ""
                            textFormat: Text.PlainText
                            font: Tema.letra.apoio
                            color: linha.corDoApoio
                            wrapMode: Text.Wrap
                            Layout.fillWidth: true
                        }
                    }
                    ColumnLayout {
                        spacing: Tema.e1
                        Chip {
                            id: estado
                            texto: linha.modelData.cancelada ? "Cancelada" : "Concluída"
                            funcao: linha.modelData.cancelada ? "neutro" : "certo"
                            Layout.alignment: Qt.AlignRight
                        }
                        Text {
                            id: total
                            text: linha.modelData.valor ? Tema.valor(linha.modelData.valor, "") : ""
                            textFormat: Text.PlainText
                            visible: !!text
                            font: Tema.letra.lista
                            color: linha.corDoTexto
                            Layout.alignment: Qt.AlignRight
                        }
                    }
                }
            }
        }
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: 0
            EstadoVazio {
                anchors.fill: parent
                visible: consulta.recebeu && !listaVendas.count
                titulo: buscaVendas.texto ? "Nada encontrado" : "Nenhuma venda registrada"
            }
        }
    }
}
