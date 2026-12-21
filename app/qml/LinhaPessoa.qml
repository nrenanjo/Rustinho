import QtQuick
import QtQuick.Layouts
import rustinho

// Um cliente ou fornecedor na lista (faixas alternadas).
Rectangle {
    id: linha
    property var item: ({})
    property int indice: 0
    property bool atual: false

    signal abrir()

    readonly property bool par: (indice + 1) % 2 === 0
    // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
    readonly property color corBase: Tema.faixa(par)
    readonly property color corTexto: atual ? Tema.tintaAtual : Tema.tintaDaFaixa(par)
    readonly property color corSuave: atual ? Tema.claroSuave(0.78) : Tema.tintaSuaveDaFaixa(par)

    radius: Tema.raio
    color: atual ? Tema.atual : sobre.hovered ? Qt.darker(corBase, 1.04) : corBase
    palette.window: Tema.superficie(color)
    implicitHeight: Math.max(64, conteudo.implicitHeight + 22)

    RowLayout {
        id: conteudo
        anchors.fill: parent
        anchors.leftMargin: Tema.estreito ? 14 : 18
        anchors.rightMargin: Tema.estreito ? 14 : 20
        spacing: Tema.estreito ? 10 : 18

        Text {
            text: (linha.item.codigo || "") + (linha.item.codigoPendente ? " (?)" : "")
            textFormat: Text.PlainText
            color: linha.item.codigoPendente ? (linha.atual ? Tema.tintaAtual : Tema.vermelhoDaFaixa(linha.par)) : linha.corSuave
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 15
            elide: Text.ElideRight
            visible: !Tema.estreito
            Layout.preferredWidth: 64
        }

        ColumnLayout {
            spacing: 1
            Layout.fillWidth: true
            RowLayout {
                spacing: 8
                Layout.fillWidth: true

                Text {
                    text: linha.item.nome || ""
                    textFormat: Text.PlainText
                    color: linha.corTexto
                    font.family: Tema.fonteLinha
                    font.weight: Font.Bold
                    font.pixelSize: Tema.estreito ? 20 : 22
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                    Layout.minimumWidth: 0
                }
                Text {
                    text: "(inativo)"
                    textFormat: Text.PlainText
                    visible: linha.item.ativo === false
                    color: Tema.tintaSuaveNo(linha.color)
                    font.family: Tema.texto
                    font.weight: Font.DemiBold
                    font.pixelSize: 14
                }
            }
            Text {
                text: {
                    const partes = [linha.item.fantasia, linha.item.cidade, linha.item.veiculos]
                    if (Tema.estreito)
                        partes.unshift(linha.item.telefone)
                    if (linha.item.cliente && linha.item.fornecedor)
                        partes.push("cliente e fornecedor")
                    return partes.filter(x => !!x).join("  ·  ")
                }
                textFormat: Text.PlainText
                visible: text !== ""
                color: linha.corSuave
                font.family: Tema.serifa
                font.italic: true
                font.pixelSize: 14
                elide: Text.ElideRight
                Layout.fillWidth: true
            }
        }

        Text {
            text: Tema.sigilo(linha.item.documento)
            textFormat: Text.PlainText
            color: linha.corSuave
            font.family: Tema.texto
            font.pixelSize: 15
            elide: Text.ElideRight
            visible: !Tema.estreito
            Layout.preferredWidth: 190
        }

        Text {
            text: linha.item.telefone || ""
            textFormat: Text.PlainText
            color: linha.corTexto
            font.family: Tema.texto
            font.weight: Font.DemiBold
            font.pixelSize: 15
            horizontalAlignment: Text.AlignRight
            elide: Text.ElideRight
            visible: !Tema.estreito
            Layout.preferredWidth: 150
        }
    }

    HoverHandler {
        id: sobre
        cursorShape: Qt.PointingHandCursor
    }
    PressaoLinha { id: pressaoLinha1 }
    TapHandler { onTapped: p => { if (pressaoLinha1.clique(p)) linha.abrir() } }
}
