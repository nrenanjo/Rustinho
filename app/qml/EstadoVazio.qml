import QtQuick
import QtQuick.Layouts
import rustinho

// O que aparece no lugar de uma lista vazia (024, 01 §7.2): uma frase do que é e, só quando há o que fazer, um botão (ou
// um link) que faz. Fica no meio do quadro.
Item {
    id: vazio
    property string icone: ""
    property string titulo: ""
    // A frase de apoio, embaixo do título.
    property string texto: ""
    // O que o botão diz ("Cadastrar peça"). Sem isso, não há botão.
    property string acao: ""
    property string iconeDaAcao: ""
    // Leva a outro lugar em vez de fazer: "Buscar peça ›".
    property bool comoLink: false
    signal acionado()

    implicitWidth: 420
    implicitHeight: coluna.implicitHeight

    ColumnLayout {
        id: coluna
        objectName: vazio.objectName === "vazioDePessoas" ? "conteudoVazioDePessoas" : ""
        anchors.centerIn: parent
        width: Math.min(parent.width, 420)
        spacing: Tema.e2

        IconeCirculo {
            visible: vazio.icone !== ""
            nome: vazio.icone
            tamanho: 84
            Layout.alignment: Qt.AlignHCenter
            Layout.bottomMargin: Tema.e2
        }
        Titulo {
            objectName: "tituloDoVazio"
            visible: text !== ""
            text: vazio.titulo
            font.pixelSize: Tema.letra.tituloJanelinha.pixelSize
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            elide: Text.ElideNone
            Layout.fillWidth: true
        }
        Text {
            visible: text !== ""
            text: vazio.texto
            textFormat: Text.PlainText
            color: Tema.tintaSuaveNo(palette.window)
            font: Tema.letra.corpo
            horizontalAlignment: Text.AlignHCenter
            wrapMode: Text.Wrap
            Layout.fillWidth: true
        }
        Botao {
            objectName: "acaoDoVazio"
            visible: vazio.acao !== "" && !vazio.comoLink
            text: vazio.acao
            icone: vazio.iconeDaAcao
            Layout.alignment: Qt.AlignHCenter
            Layout.maximumWidth: coluna.width
            Layout.topMargin: Tema.e2
            onClicked: vazio.acionado()
        }
        LinkAcao {
            objectName: "linkDoVazio"
            visible: vazio.acao !== "" && vazio.comoLink
            text: vazio.acao
            Layout.alignment: Qt.AlignHCenter
            Layout.maximumWidth: coluna.width
            onClicked: vazio.acionado()
        }
    }
}
