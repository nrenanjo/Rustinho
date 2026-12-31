import QtQuick
import QtQuick.Layouts
import rustinho

// Uma peça parecida do cadastro, no passo Associar das pendências (024 T119, 02b §7.6). A linha inteira associa.
LinhaBase {
    id: linhaCandidata
    // { id, codigo, nome, marca }, como o núcleo dá.
    property var peca: ({})

    nomeDaLinha: "Associar a " + [peca.nome, "código " + peca.codigo, peca.marca].filter(x => !!x).join(", ")

    Text {
        objectName: "codigoDaCandidata"
        visible: !Tema.estreito
        text: linhaCandidata.peca.codigo || ""
        textFormat: Text.PlainText
        color: linhaCandidata.corDoTexto
        font: Tema.letra.corpo
        // O código automático só muda no fim: cortar no meio deixa o número à vista.
        elide: Text.ElideMiddle
        Layout.preferredWidth: 110
    }
    ColumnLayout {
        spacing: 2
        Layout.fillWidth: true
        Text {
            objectName: "nomeDaCandidata"
            text: linhaCandidata.peca.nome || ""
            textFormat: Text.PlainText
            color: linhaCandidata.corDoNome
            font: linhaCandidata.letraDoNome
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Text {
            visible: Tema.estreito
            text: [linhaCandidata.peca.codigo, linhaCandidata.peca.marca].filter(x => !!x).join("  ·  ")
            textFormat: Text.PlainText
            color: linhaCandidata.corDoApoio
            font: Tema.letra.apoio
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
    }
    Text {
        objectName: "marcaDaCandidata"
        visible: !Tema.estreito
        text: linhaCandidata.peca.marca || ""
        textFormat: Text.PlainText
        color: linhaCandidata.corDoTexto
        font: Tema.letra.corpo
        elide: Text.ElideRight
        Layout.preferredWidth: 130
    }
    Text {
        objectName: "palavraAssociar"
        text: "Associar"
        color: Tema.azulEscuroNo(linhaCandidata.corDoFundo)
        font.family: Tema.texto
        font.pixelSize: 14
        font.weight: Font.DemiBold
        Accessible.ignored: true
    }
}
