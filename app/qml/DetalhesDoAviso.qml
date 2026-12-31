import QtQuick
import QtQuick.Layouts
import rustinho

// O que não cabe na pílula de um aviso do Início: a explicação e o quadro de linhas. O contrato com o lugar que o mostra (título,
// botões, `terminou`) é o do ConteudoDoAviso; aqui só entra o `aviso`, como veio do núcleo.
ConteudoDoAviso {
    id: detalhes
    objectName: "detalhesDoAviso"
    property var aviso: ({})
    titulo: {
        const t = String(aviso.tituloLongo || aviso.titulo || "").replace(/^(Atenção|Crítico): */, "")
        return t.charAt(0).toUpperCase() + t.slice(1)
    }

    Text {
        visible: text !== ""
        text: Tema.sigiloTexto(detalhes.aviso.descricao || "")
        textFormat: Text.PlainText
        color: Tema.tintaNo(palette.window)
        font: Tema.letra.corpo
        wrapMode: Text.WordWrap
        Layout.fillWidth: true
    }
    Rectangle {
        id: quadro
        objectName: "quadroDoDetalhe"
        // O rótulo de um lado e o valor do outro; com pouca largura, um embaixo do outro. Nada é cortado.
        readonly property bool empilhado: width < 440
        visible: linhas.count > 0
        radius: Tema.raioCampo
        color: Tema.faixa(true, Tema.vela(0.45), Tema.vela(0.25))
        palette.window: Tema.superficie(color)
        implicitHeight: colunaDoQuadro.implicitHeight + 24
        Layout.fillWidth: true
        ColumnLayout {
            id: colunaDoQuadro
            x: 16
            y: 12
            width: quadro.width - 32
            spacing: 10
            Repeater {
                id: linhas
                model: detalhes.aviso.detalhes || []
                delegate: GridLayout {
                    required property var modelData
                    columns: quadro.empilhado ? 1 : 2
                    columnSpacing: 16
                    rowSpacing: 1
                    Layout.fillWidth: true
                    Text {
                        text: modelData.rotulo
                        textFormat: Text.PlainText
                        color: Tema.tintaSuaveNo(palette.window)
                        font: Tema.letra.apoio
                        wrapMode: Text.WordWrap
                        Layout.preferredWidth: quadro.empilhado ? -1 : 150
                        Layout.fillWidth: quadro.empilhado
                        Layout.alignment: Qt.AlignTop
                    }
                    Text {
                        text: Tema.sigiloTexto(modelData.valor)
                        textFormat: Text.PlainText
                        color: Tema.tintaNo(palette.window)
                        font.family: Tema.texto
                        font.pixelSize: 15
                        wrapMode: Text.Wrap
                        Layout.fillWidth: true
                        Layout.alignment: Qt.AlignTop
                    }
                }
            }
        }
    }
}
