import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Os lançamentos que compõem um total da DRE (rastreabilidade): de onde veio
// cada valor. Uso: detalhe.abrir("dre_detalhe", { ...filtro, linha: "cmv" })
Painel {
    id: janelinha
    soInforma: true
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: janelinha.d ? (janelinha.d.nome || "Lançamentos").replace(/^\(.\) |^= /, "") : "Lançamentos"
    property var d: null
    property string erro: ""
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 24)
    // Do tamanho da lista, até 640: com poucos lançamentos, a janelinha é pequena.
    height: Math.min(640, implicitHeight, alturaMaxima)

    function abrir(comando, dados) {
        const r = Api.chamar(comando, dados)
        d = r.ok ? r.dados : null
        erro = r.ok ? "" : r.erro
        open()
    }

    contentItem: ColumnLayout {
        spacing: 12
        Nota {
            visible: !!janelinha.d
            text: janelinha.d ? janelinha.d.quantidade + (janelinha.d.quantidade === 1 ? " lançamento" : " lançamentos")
                                + "  ·  total R$ " + Tema.valor(janelinha.d.total) : ""
            font.pixelSize: 15
            Layout.fillWidth: true
        }
        TextoErro { text: janelinha.erro }
        ListView {
            ArrastoLista {}
            id: lista
            clip: true
            spacing: 2
            model: janelinha.d ? (janelinha.d.itens || janelinha.d.lancamentos || []) : []
            Layout.fillWidth: true
            Layout.fillHeight: true
            Layout.preferredHeight: contentHeight
            ScrollBar.vertical: ScrollBar {}
            delegate: Rectangle {
                id: registro
                required property var modelData
                required property int index
                width: lista.width - 12
                implicitHeight: linha.implicitHeight + 14
                radius: Tema.raioCampo
                // Faixas alternadas (V-6): no roxo, clara e escura com o texto invertido.
                readonly property bool par: (index + 1) % 2 === 0
                color: Tema.faixa(registro.par, Tema.papel, "transparent")
                palette.window: Tema.superficie(color)
                RowLayout {
                    id: linha
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 12
                    Text {
                        text: registro.modelData.data
                        textFormat: Text.PlainText
                        color: Tema.apagadoDaFaixa(registro.par)
                        font.family: Tema.texto
                        font.pixelSize: 13
                        Layout.preferredWidth: Tema.estreito ? 76 : 130
                    }
                    ColumnLayout {
                        spacing: 0
                        Layout.fillWidth: true
                        Text {
                            text: registro.modelData.descricao
                            textFormat: Text.PlainText
                            color: Tema.tintaDaFaixa(registro.par)
                            font.family: Tema.texto
                            font.pixelSize: 14
                            wrapMode: Text.WordWrap
                            Layout.fillWidth: true
                        }
                        Text {
                            readonly property var m: registro.modelData
                            visible: text !== ""
                            readonly property bool ehAviso: true
                            ProtecaoAviso { visible: !!registro.modelData.semCompetencia }
                            text: [m.categoria, m.fornecedor, m.semCompetencia ? "sem mês de referência (usado o vencimento)" : ""]
                                  .filter(x => !!x).join("  ·  ")
                            textFormat: Text.PlainText
                            color: m.semCompetencia ? Tema.vermelhoDaFaixa(registro.par) : Tema.apagadoDaFaixa(registro.par)
                            font.family: Tema.serifa
                            font.italic: true
                            wrapMode: Text.Wrap
                            font.pixelSize: 12
                            Layout.fillWidth: true
                        }
                    }
                    Text {
                        text: "R$ " + Tema.valor(registro.modelData.valor)
                        textFormat: Text.PlainText
                        color: Tema.tintaDaFaixa(registro.par)
                        font.family: Tema.texto
                        font.weight: Font.Bold
                        font.pixelSize: 14
                        horizontalAlignment: Text.AlignRight
                        Layout.minimumWidth: Tema.estreito ? 68 : 100
                    }
                }
            }
        }
        Nota {
            visible: !!janelinha.d && !!janelinha.d.cortado
            text: "A lista mostra os 500 primeiros. O total vale para todos."
            font.pixelSize: 13
            Layout.fillWidth: true
        }
    }
}
