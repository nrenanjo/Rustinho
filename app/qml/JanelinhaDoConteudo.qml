import QtQuick
import QtQuick.Layouts
import rustinho

// O embrulho provisório de um ConteudoDoAviso, até a folha do abismo ficar pronta: ela recebe o mesmo conteúdo, e este arquivo
// sai. Fechar aqui não muda nada: o que espera continua esperando.
//     JanelinhaDoConteudo {
//         id: janelaDosMotivos
//         ArquivosNaoEntraram { motivos: tela.errosImportacao }
//     }
Painel {
    id: janelinha
    default property alias conteudos: lugar.data
    readonly property ConteudoDoAviso conteudo: lugar.children.length > 0 ? lugar.children[0] : null
    readonly property var _botoes: conteudo ? conteudo.botoes : []
    soInforma: true
    darLugar: () => true
    width: Math.min(Tema.medida.janelinhaLista, Tema.largura - 24)
    titulo: conteudo ? conteudo.titulo : ""

    contentItem: ColumnLayout {
        id: coluna
        spacing: 14
        MioloDaJanelinha {
            Item {
                id: lugar
                readonly property real cabe: janelinha.alturaMaxima - janelinha.topPadding - janelinha.bottomPadding
                                             - (acoes.visible ? acoes.height + coluna.spacing : 0)
                implicitHeight: janelinha.conteudo ? Math.max(janelinha.conteudo.alturaMinima, Math.min(janelinha.conteudo.implicitHeight, cabe)) : 0
                Layout.fillWidth: true
            }
        }
        Flow {
            id: acoes
            spacing: 12
            visible: janelinha._botoes.length > 0
            Layout.fillWidth: true
            layoutDirection: Qt.RightToLeft
            Repeater {
                // Pela quantidade: o botão que troca de nome ao ser clicado continua o mesmo, com o foco nele.
                model: janelinha._botoes.length
                delegate: Botao {
                    required property int index
                    readonly property var dele: janelinha._botoes[index] || ({ nome: "", tipo: "secundario" })
                    text: dele.nome
                    tipo: dele.tipo
                    onClicked: janelinha.conteudo.escolher(index)
                }
            }
        }
    }
    Binding { target: janelinha.conteudo; property: "width"; value: lugar.width }
    Binding { target: janelinha.conteudo; property: "height"; value: lugar.height }
    Connections {
        target: janelinha.conteudo
        function onTerminou() { janelinha.close() }
    }
}
