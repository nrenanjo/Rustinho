import QtQuick
import QtQuick.Controls.Basic
import rustinho

// O menu de ações de uma linha (024, 01 §7.2): as mesmas dos botões dela, no botão direito e na tecla Menu. Quem o abre é a
// ListaBase, um só para a lista toda. O que apaga fica sempre por último, longe do Enter de quem acabou de abrir.
Menu {
    id: menu
    // [{nome, icone, perigo, fazer}]
    property var acoesDaLinha: []
    readonly property var acoesEmOrdem: acoesDaLinha.filter(a => !a.perigo).concat(acoesDaLinha.filter(a => a.perigo === true))

    // O segundo clique de um duplo, dado numa ação: o menu já fechou, e ele cairia na linha ou no botão que está embaixo. Por
    // 0,4 s, a lista não recebe clique; a roda e o arrasto passam.
    property Item listaDoMenu: null
    readonly property bool acabouDeAgir: depoisDaAcao.running
    readonly property Timer _tempo: Timer { id: depoisDaAcao; interval: 400 }
    readonly property MouseArea _escudo: MouseArea {
        parent: menu.listaDoMenu
        anchors.fill: parent
        z: 4
        enabled: menu.acabouDeAgir
    }

    // Enquanto ele está aberto, o mouse não mexe nas linhas de baixo, e o clique fora só o fecha. Sem escurecer a tela.
    modal: true
    dim: false
    padding: 6
    // Inteiro na janela ou, numa janelinha, no lugar dela.
    readonly property Item _camadaDoMenu: Overlay.overlay
    readonly property rect _lugarDoMenu: _camadaDoMenu ? ServicosDaTela.lugarParaAbrir(_camadaDoMenu) : Qt.rect(0, 0, 0, 0)
    margins: 8
    topMargin: 8 + _lugarDoMenu.y
    bottomMargin: 8 + (_lugarDoMenu.height > 0 ? _camadaDoMenu.height - _lugarDoMenu.y - _lugarDoMenu.height : 0)
    implicitWidth: {
        let maior = 180
        for (let i = 0; i < count; ++i)
            maior = Math.max(maior, itemAt(i).implicitWidth)
        return maior + 2 * padding
    }
    // Pela conta, e não pela lista de dentro: no Qt 6.8 ela só sabe a altura um quadro depois de aberta.
    implicitHeight: count * Tema.medida.alvo + 2 * padding
    background: SuperficieCartao { radius: Tema.medida.raioCampo }

    Instantiator {
        model: menu.acoesEmOrdem
        delegate: MenuItem {
            id: opcao
            required property int index
            readonly property var acao: menu && menu.acoesEmOrdem[index] || ({})
            implicitHeight: Tema.medida.alvo
            implicitWidth: leftPadding + desenho.width + 10 + nome.implicitWidth + rightPadding
            leftPadding: 12
            rightPadding: 16
            Accessible.name: acao.nome || ""
            onTriggered: {
                depoisDaAcao.restart()
                acao.fazer()
            }
            readonly property color cor: Tema.tintaNo(palette.window, acao.perigo ? Tema.erro : undefined)
            palette.window: highlighted ? Tema.selecao : Tema.cartao
            background: Rectangle {
                radius: 10
                color: opcao.palette.window
            }
            contentItem: Item {
                Icone {
                    id: desenho
                    visible: !!opcao.acao.icone
                    width: visible ? implicitWidth : 0
                    nome: opcao.acao.icone || ""
                    cor: opcao.cor
                    tamanho: 18
                    anchors.verticalCenter: parent.verticalCenter
                }
                Text {
                    id: nome
                    anchors.left: desenho.right
                    anchors.leftMargin: desenho.visible ? 10 : 0
                    anchors.verticalCenter: parent.verticalCenter
                    text: opcao.acao.nome || ""
                    textFormat: Text.PlainText
                    color: opcao.cor
                    font: Tema.letra.corpo
                }
            }
        }
        onObjectAdded: (i, o) => menu.insertItem(i, o)
        onObjectRemoved: (i, o) => menu.removeItem(o)
    }
}
