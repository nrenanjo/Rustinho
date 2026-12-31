import QtQuick
import QtQuick.Layouts
import rustinho

Faixa {
    id: quadro
    property bool breve: false
    property var sessoes: []
    property alias lista: lista
    signal consultar(var sessao)
    signal imprimir(string id)
    signal verTodos()
    readonly property bool compacta: breve || width < Tema.medida.janelinhaMaxima + Tema.medida.linha * 2
    readonly property int larguraData: Tema.medida.linhaDupla * 2
    readonly property int valor: Tema.medida.linhaDupla * 2
    readonly property int acao: Tema.medida.linha * 2
    function dia(iso) {
        const d = new Date(iso)
        return Qt.formatDateTime(d, breve ? "dd/MM/yyyy" : d.getFullYear() === new Date().getFullYear() ? "dd/MM HH:mm" : "dd/MM/yy HH:mm")
    }
    recortarConteudo: !breve
    implicitHeight: breve ? cabecalho.implicitHeight + lista.Layout.preferredHeight + espacamento + 2 * preenchimento : Tema.medida.linhaDupla * 3
    Layout.fillWidth: true
    GridLayout {
        id: cabecalho
        Layout.fillWidth: true
        columns: width < Tema.medida.linhaDupla * 4 ? 1 : 2
        Titulo {
            text: "Caixas anteriores"
            font: Tema.letra.tituloCartao
            Layout.fillWidth: true
        }
        LinkAcao {
            visible: quadro.breve
            text: "Ver todos"
            onClicked: quadro.verTodos()
        }
    }
    CabecalhoLista {
        visible: !quadro.compacta
        Layout.fillWidth: true
        Layout.bottomMargin: -quadro.espacamento
        colunasDaLista: [{titulo:"Abertura", largura:quadro.larguraData}, {titulo:"Responsável"}, {titulo:"Fechamento", largura:quadro.larguraData},
            {titulo:"Contado", largura:quadro.valor, direita:true}, {titulo:"Diferença", largura:quadro.valor, direita:true},
            {titulo:"", largura:quadro.acao}]
    }
    ListaBase {
        id: lista
        objectName: quadro.breve ? "ultimosCaixas" : "listaDeCaixas"
        Layout.fillWidth: true
        Layout.fillHeight: !quadro.breve
        Layout.preferredHeight: quadro.breve ? Math.max(contentHeight, Tema.medida.linhaDupla) : quadro.height
        model: quadro.breve ? quadro.sessoes.slice(0, 3) : quadro.sessoes
        delegate: LinhaBase {
            id: linha
            required property int index
            required property var modelData
            readonly property var s: modelData
            readonly property string abertura: quadro.dia(s.abertoEm)
            readonly property string fechamento: quadro.dia(s.fechadoEm)
            readonly property string contado: s.contado ? "R$ " + Tema.valor(s.contado) : "Sem contagem"
            readonly property string diferenca: !s.diferenca ? "Indisponível" : Tema.oculto ? Tema.valor(s.diferenca)
                : s.diferencaCentavos === 0 ? s.diferenca : s.diferencaCentavos > 0 ? "+" + s.diferenca + " sobrou" : s.diferenca + " faltou"
            ordemDaLinha: index
            nomeDaLinha: [abertura, s.abertoPor, fechamento, s.fechadoPor, contado, diferenca].join(", ")
            onAbriuLinha: quadro.consultar(s)
            GridLayout {
                Layout.fillWidth: true
                columns: quadro.breve && width > quadro.valor * 2 ? 2 : quadro.compacta ? 1 : 6
                rowSpacing: Tema.e1
                columnSpacing: Tema.medida.vaoLinha
                Titulo {
                    visible: !quadro.compacta
                    text: linha.abertura
                    font: Tema.letra.lista
                    Layout.preferredWidth: quadro.larguraData
                }
                ColumnLayout {
                    spacing: Tema.e1
                    Layout.fillWidth: true
                    Layout.preferredWidth: 0
                    Titulo {
                        text: (quadro.compacta ? linha.abertura + " · " : "") + linha.s.abertoPor
                        font: Tema.letra.lista
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                    }
                    Nota {
                        visible: !quadro.breve && !!linha.s.fechadoPor && linha.s.fechadoPor !== linha.s.abertoPor
                        text: "Fechado por " + linha.s.fechadoPor
                        Layout.fillWidth: true
                    }
                }
                Titulo {
                    visible: !quadro.breve
                    text: (quadro.compacta ? "Fechamento " : "") + linha.fechamento
                    font: Tema.letra.lista
                    Layout.preferredWidth: quadro.larguraData
                    Layout.fillWidth: quadro.compacta
                }
                Titulo {
                    text: linha.contado
                    font: Tema.letra.lista
                    Layout.preferredWidth: quadro.valor
                    horizontalAlignment: quadro.compacta ? Text.AlignLeft : Text.AlignRight
                    wrapMode: Text.Wrap
                }
                Titulo {
                    visible: !quadro.breve
                    text: linha.diferenca
                    font: Tema.letra.lista
                    wrapMode: Text.Wrap
                    Layout.preferredWidth: quadro.valor
                    horizontalAlignment: quadro.compacta ? Text.AlignLeft : Text.AlignRight
                }
                Botao {
                    visible: !quadro.breve
                    pequeno: true
                    tipo: "secundario"
                    text: "Imprimir"
                    activeFocusOnTab: linha.linhaAtual
                    Layout.preferredWidth: quadro.acao
                    onClicked: quadro.imprimir(linha.s.id)
                }
            }
        }
        EstadoVazio {
            visible: !lista.count
            anchors.centerIn: parent
            width: parent.width
            texto: quadro.breve ? "O primeiro fechamento vai aparecer aqui." : "Nenhum caixa fechado ainda."
        }
    }
}
