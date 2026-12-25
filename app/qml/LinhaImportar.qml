import QtQuick
import QtQuick.Layouts
import rustinho

// Uma linha da prévia da importação (024 T118, 02b §7.4): o que é, quantos entram e quantos já existem. Ela é um
// interruptor: o clique e o Espaço a deixam de fora ou a trazem de volta.
LinhaBase {
    id: linhaImportar
    // O que a prévia diz dela (ImportarCadastros.daLinha).
    property var cadastroDaLinha: ({})
    readonly property color _suave: cadastroDaLinha.entra ? corDoTexto : corDoApoio
    readonly property bool _deFora: recebeTrave && !linhaLigada
    readonly property var _detalhes: cadastroDaLinha.detalhes || []
    // Quantos entram e quantos já existem: na janela estreita, embaixo do nome.
    readonly property string _contagem: cadastroDaLinha.contagem || ""

    interruptorDaLinha: true
    linhaLigada: cadastroDaLinha.entra === true
    recebeTrave: cadastroDaLinha.temAlgo === true
    nomeDaLinha: cadastroDaLinha.nome || ""
    implicitHeight: Math.max(_detalhes.length > 0 || Tema.estreito ? 68 : 48, corpo.implicitHeight + 18)

    ColumnLayout {
        id: corpo
        spacing: 2
        Layout.fillWidth: true
        Text {
            objectName: "tituloDoCadastro"
            text: linhaImportar.cadastroDaLinha.titulo || ""
            textFormat: Text.PlainText
            color: linhaImportar._suave
            font: linhaImportar.letraDoNome
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        Text {
            visible: Tema.estreito && text !== ""
            text: linhaImportar._contagem
            textFormat: Text.PlainText
            color: linhaImportar._suave
            font: Tema.letra.apoio
            wrapMode: Text.WordWrap
            Layout.fillWidth: true
        }
        Repeater {
            model: linhaImportar._detalhes
            RowLayout {
                id: detalhe
                required property var modelData
                spacing: 6
                Layout.fillWidth: true
                Icone {
                    visible: detalhe.modelData.icone !== ""
                    nome: detalhe.modelData.icone
                    tamanho: 14
                    cor: linhaImportar.corDoApoio
                    Layout.alignment: Qt.AlignTop
                    Layout.topMargin: 2
                    Accessible.ignored: true
                }
                Text {
                    objectName: "detalheDoCadastro"
                    text: detalhe.modelData.texto
                    textFormat: Text.PlainText
                    color: linhaImportar.corDoApoio
                    font: Tema.letra.apoio
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
        }
    }
    // O número dos novos ou, no lugar dele, o selo.
    Item {
        visible: !Tema.estreito || linhaImportar._deFora
        implicitWidth: Tema.estreito ? selo.implicitWidth : 110
        implicitHeight: Math.max(novos.implicitHeight, selo.implicitHeight)
        Text {
            id: novos
            objectName: "novosDoCadastro"
            visible: !Tema.estreito && !linhaImportar._deFora
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            text: linhaImportar.cadastroDaLinha.novos || "0"
            textFormat: Text.PlainText
            color: linhaImportar.cadastroDaLinha.novos ? linhaImportar._suave : linhaImportar.corDoApoio
            font: Tema.letra.lista
        }
        Chip {
            id: selo
            objectName: "seloDoCadastro"
            anchors.right: parent.right
            anchors.verticalCenter: parent.verticalCenter
            texto: linhaImportar._deFora ? "fica de fora" : ""
        }
    }
    Text {
        objectName: "jaExistemDoCadastro"
        visible: !Tema.estreito
        text: linhaImportar.cadastroDaLinha.ja < 0 ? "—" : linhaImportar.cadastroDaLinha.ja || "0"
        textFormat: Text.PlainText
        color: linhaImportar.cadastroDaLinha.ja > 0 ? linhaImportar._suave : linhaImportar.corDoApoio
        font: Tema.letra.lista
        horizontalAlignment: Text.AlignRight
        Layout.preferredWidth: 90
    }
}
