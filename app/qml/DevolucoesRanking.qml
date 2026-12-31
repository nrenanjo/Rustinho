import QtQuick
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: bloco
    required property var devolucoes
    visible: !!devolucoes && devolucoes.length > 0
    Layout.fillWidth: true
    spacing: Tema.e1

    Nota {
        text: "Devoluções descontadas no período"
        Layout.fillWidth: true
    }
    Repeater {
        model: bloco.devolucoes || []
        delegate: Rectangle {
            id: linha
            required property var modelData
            required property int index
            readonly property bool par: index % 2 === 1
            Layout.fillWidth: true
            implicitHeight: detalhe.implicitHeight + Tema.e3
            color: Tema.faixa(par)
            radius: Tema.raioCampo
            Nota {
                id: detalhe
                objectName: "devolucaoDoRanking"
                font: Tema.letra.apoio
                x: Tema.e3
                y: Tema.e3 / 2
                width: Math.max(0, linha.width - 2 * x)
                color: Tema.tintaDaFaixa(linha.par)
                text: linha.modelData.nome + " · " + linha.modelData.quantidade + " " + linha.modelData.unidade
                      + " · Devolvido R$ " + Tema.valor(linha.modelData.valor)
                      + " · Saldo R$ " + Tema.valor(linha.modelData.saldo)
            }
        }
    }
}
