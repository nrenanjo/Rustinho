import QtQuick
import QtQuick.Layouts
import rustinho

// Um item das notas que espera identificação, na aba da importação (024 T119, 02b §7.5): o item com o código do fornecedor
// embaixo, de quem é e em que nota veio. A linha inteira abre a pendência.
LinhaBase {
    id: linhaPendencia
    // { item, codigo, fornecedor, nota }, tirado da página do núcleo.
    property var pendencia: ({})
    readonly property string _nota: pendencia.nota ? "NF " + pendencia.nota : ""

    duasLinhas: true
    nomeDaLinha: [pendencia.item || "Item sem nome", pendencia.codigo ? "código " + pendencia.codigo : "sem código",
                  pendencia.fornecedor, pendencia.nota ? "nota " + pendencia.nota : ""].filter(x => !!x).join(", ")

    ColumnLayout {
        spacing: 2
        Layout.fillWidth: true
        Text {
            objectName: "itemDaPendencia"
            text: linhaPendencia.pendencia.item || "Item sem nome"
            textFormat: Text.PlainText
            color: linhaPendencia.corDoNome
            font: linhaPendencia.letraDoNome
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
        Text {
            objectName: "codigoDaPendencia"
            text: [linhaPendencia.pendencia.codigo || "sem código",
                   Tema.estreito ? linhaPendencia._nota : ""].filter(x => x !== "").join("  ·  ")
            textFormat: Text.PlainText
            color: linhaPendencia.corDoApoio
            font: Tema.letra.apoio
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
        Text {
            visible: Tema.estreito && text !== ""
            text: linhaPendencia.pendencia.fornecedor || ""
            textFormat: Text.PlainText
            color: linhaPendencia.corDoApoio
            font: Tema.letra.apoio
            elide: Text.ElideRight
            Layout.fillWidth: true
        }
    }
    Text {
        objectName: "fornecedorDaPendencia"
        visible: !Tema.estreito
        text: linhaPendencia.pendencia.fornecedor || ""
        textFormat: Text.PlainText
        color: linhaPendencia.corDoTexto
        font: Tema.letra.corpo
        wrapMode: Text.Wrap
        maximumLineCount: 2
        elide: Text.ElideRight
        Layout.preferredWidth: 230
    }
    Text {
        objectName: "notaDaPendencia"
        visible: !Tema.estreito
        text: linhaPendencia._nota
        textFormat: Text.PlainText
        color: linhaPendencia.corDoTexto
        font: Tema.letra.corpo
        elide: Text.ElideRight
        Layout.preferredWidth: 110
    }
}
