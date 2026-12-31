import QtQuick
import QtQuick.Layouts
import rustinho

// Um cliente que deve, na lista da tela Receber.
LinhaBase {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false
    signal abrir()

    readonly property bool atrasado: item.vencido !== "0,00"
    ordemDaLinha: indice
    linhaAberta: atual
    duasLinhas: true
    nomeDaLinha: [nome.text, dados.text, saldo.text, atraso.text].filter(Boolean).join(", ")
    onAbriuLinha: abrir()

    GridLayout {
        Layout.fillWidth: true
        columns: width < Tema.medida.linhaDupla * 3 ? 1 : 2
        columnSpacing: Tema.e3
        rowSpacing: Tema.e1
        ColumnLayout {
            spacing: 0
            Layout.fillWidth: true
            Layout.preferredWidth: 0
            Text {
                id: nome
                text: Tema.sigiloTexto(linha.item.nome)
                textFormat: Text.PlainText
                color: linha.corDoNome
                font: linha.letraDoNome
                wrapMode: Text.Wrap
                Layout.fillWidth: true
            }
            // Quando falta largura, a linha quebra em vez de cortar a data ou o telefone.
            TextoEmPedacos {
                id: dados
                pedacos: [linha.item.parcelas + (linha.item.parcelas === 1 ? " parcela" : " parcelas"),
                          (linha.atrasado ? "venceu " : "vence ") + linha.item.proximoVencimento, linha.item.telefone]
                color: linha.corDoApoio
                font: Tema.letra.apoio
                Layout.fillWidth: true
            }
        }
        ColumnLayout {
            spacing: 0
            Text {
                id: saldo
                text: Tema.sigiloTexto("R$ " + linha.item.emAberto)
                textFormat: Text.PlainText
                color: linha.corDoTexto
                font: Tema.letra.lista
                Layout.alignment: Qt.AlignRight
            }
            Text {
                id: atraso
                visible: linha.atrasado
                text: visible ? linha.item.diasAtraso + (linha.item.diasAtraso === 1 ? " dia" : " dias") + " de atraso" : ""
                textFormat: Text.PlainText
                color: Tema.erro
                font: Tema.letra.rotulo
                Layout.alignment: Qt.AlignRight
            }
        }
    }
}
