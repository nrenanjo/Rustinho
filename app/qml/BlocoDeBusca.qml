import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: bloco
    required property BuscaUniversal motor
    required property string modelData
    readonly property string lista: modelData
    readonly property var dados: lista === "irpara" ? motor.atalhos : motor.recebidos[lista]
    visible: !!dados && dados.itens.length > 0
    // Entre respostas, conservar só a quantidade de linhas montadas. O conteúdo
    // e o nome acessível vêm sempre da leitura atual, inclusive quando vazia.
    property int quantidade: 0
    onDadosChanged: if (dados) quantidade = dados.itens.length
    readonly property bool coberto: motor.financeiro(lista) ? motor.cobrirFinanceiro : motor.cobrirComuns
    spacing: 0
    function entrar() {
        const linha = linhas.itemAt(0)
        if (linha) linha.forceActiveFocus(Qt.TabFocusReason)
    }
    RowLayout {
        Layout.fillWidth: true
        Layout.bottomMargin: Tema.e2
        Text {
            Layout.fillWidth: true
            text: bloco.motor.titulo(bloco.lista) + " · " + (bloco.dados?.total || 0)
                  + (bloco.dados?.data ? " · " + bloco.dados?.data : "")
            textFormat: Text.PlainText
            font.family: Tema.texto
            font.pixelSize: 18
            font.weight: Font.DemiBold
            color: Tema.tinta
            wrapMode: Text.Wrap
        }
        Botao {
            objectName: "verTodos_" + bloco.lista
            visible: bloco.lista !== "irpara"
            text: "Ver todos"
            Accessible.name: text + ", " + bloco.motor.titulo(bloco.lista)
            pequeno: true
            tipo: "secundario"
            onClicked: bloco.motor.abrir(bloco.lista, null)
        }
    }
    Repeater {
        id: linhas
        model: bloco.quantidade
        delegate: LinhaBase {
            id: linha
            required property int index
            readonly property var resultado: bloco.dados?.itens[index] || null
            objectName: "resultado_" + bloco.lista + "_" + index
            Layout.fillWidth: true
            ordemDaLinha: index
            entraNoTab: true
            duasLinhas: detalhe.visible
            nomeDaLinha: [titulo.text, detalhe.text, estado.text, valor.text].filter(Boolean).join(", ")
            onAbriuLinha: if (resultado && bloco.visible) bloco.motor.abrir(bloco.lista, resultado)
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 1
                Text {
                    id: titulo
                    Layout.fillWidth: true
                    text: linha.resultado?.titulo || ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: linha.corDoNome
                    font: linha.letraDoNome
                }
                Text {
                    id: detalhe
                    Layout.fillWidth: true
                    visible: text.length > 0
                    text: linha.resultado?.detalhe || ""
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    color: linha.corDoApoio
                    font.family: Tema.texto
                    font.pixelSize: 14
                }
            }
            Text {
                id: estado
                visible: text.length > 0
                text: linha.resultado?.cancelada ? "Cancelada" : ""
                color: linha.corDoNome
                font.family: Tema.texto
                font.bold: true
            }
            Text {
                id: valor
                visible: text.length > 0
                text: bloco.coberto ? "" : linha.resultado?.valor || ""
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: linha.letraDoNome
            }
            MarcaLaya { linhaDaMarca: linha; visible: linha.resultado?.sugeridaPeloLaya === true }
        }
    }
}
