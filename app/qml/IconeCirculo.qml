import QtQuick
import QtQuick.Controls.Basic
import rustinho

// Um ícone na cor da ação dentro de um círculo (024, 01 §6). Sem `clicavel`, enfeita o texto do lado: o leitor de tela o
// ignora e o clique passa para o cartão. Com `clicavel`, é um botão: recebe Tab, Enter e Espaço, e diz o que faz no nome
// acessível e na dica (`rotulo`: uma frase fixa, sem dado da loja, porque a dica do Qt lê marcas como "<b>").
AbstractButton {
    id: circulo
    property string nome: ""
    property string rotulo: ""
    property bool clicavel: false
    property real tamanho: 40
    property real tamanhoIcone: Math.round(tamanho * 0.52)
    property real espessura: 1.9
    property color cor: Tema.acao
    property color corDoCirculo: Tema.circulo

    // Clicável, o lugar de clicar nunca é menor que 40 (48 no celular), mesmo que o desenho seja.
    readonly property real _alvo: clicavel ? Math.max(tamanho, Tema.medida.alvo, Tema.toqueMinimo) : tamanho
    implicitWidth: _alvo
    implicitHeight: _alvo
    padding: 0
    enabled: clicavel
    hoverEnabled: clicavel
    focusPolicy: clicavel ? Qt.StrongFocus : Qt.NoFocus
    Accessible.ignored: !clicavel
    Accessible.role: Accessible.Button
    Accessible.name: rotulo
    // Enter também aperta (no Qt, só a barra de espaço apertava).
    Keys.onReturnPressed: event => { event.accepted = clicavel; if (clicavel) click() }
    Keys.onEnterPressed: event => { event.accepted = clicavel; if (clicavel) click() }

    contentItem: Item {
        Icone {
            anchors.centerIn: parent
            nome: circulo.nome
            tamanho: circulo.tamanhoIcone
            espessura: circulo.espessura
            cor: circulo.cor
        }
    }
    background: Item {
        Rectangle {
            anchors.centerIn: parent
            width: circulo.tamanho
            height: width
            radius: width / 2
            color: circulo.clicavel && (circulo.down || circulo.hovered) ? Tema.selecao : circulo.corDoCirculo
            Rectangle {
                anchors.fill: parent
                anchors.margins: -3
                radius: width / 2
                color: "transparent"
                visible: circulo.visualFocus
                border.width: 2
                border.color: Tema.foco
            }
        }
    }
    Component.onCompleted: if (clicavel && rotulo === "") console.warn("IconeCirculo clicável sem rotulo:", nome)
    ToolTip.visible: clicavel && hovered && rotulo !== "" && !Tema.celular
    ToolTip.text: rotulo
    ToolTip.delay: 600
}
