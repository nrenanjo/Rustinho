import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T072 (pedido do dono, 09/12/2026, noite): "Quero que esses menus em lista comum fiquem como o seletor de
// unidades de medida". A janelinha de cartões que a Selecao abre no lugar da lista suspensa: o título é o rótulo da
// lista; cada opção é um cartão (sem contorno, T073: só a cor separa o cartão do fundo); o cartão da opção atual fica
// em destaque. Clicar (ou Enter/Espaço no cartão) escolhe e fecha; o Esc e a seta fecham sem mudar nada. As setas do
// teclado andam entre os cartões. As colunas dependem do tamanho dos textos (siglas curtas, como as UFs, em 5).
Painel {
    id: escolha
    objectName: "escolherOpcao"
    property var opcoes: []
    property int atual: -1
    signal escolhida(int indice)

    readonly property int maiorTexto: {
        let m = 0
        for (let i = 0; i < opcoes.length; i++)
            m = Math.max(m, String(opcoes[i]).length)
        return m
    }
    readonly property int colunas: maiorTexto <= 6 ? (Tema.celular ? 3 : 5)
                                 : maiorTexto <= 22 ? (Tema.celular ? 2 : 3)
                                 : (Tema.celular || maiorTexto > 48 ? 1 : 2)
    width: Math.min(colunas >= 3 ? 620 : 680, Tema.largura - 24)
    readonly property real larguraCartao: Math.floor((rolagem.width - 6 * (colunas - 1)) / colunas)

    function abrir(lista, indice) {
        opcoes = lista || []
        atual = indice
        open()
    }
    function focarCartao(i) {
        const c = cartoes.itemAt(Math.max(0, Math.min(opcoes.length - 1, i)))
        if (c) {
            c.forceActiveFocus()
            // O cartão com o foco fica à vista (a lista longa rola).
            const y = c.mapToItem(grade, 0, 0).y
            if (y < rolagem.contentY)
                rolagem.contentY = y
            else if (y + c.height > rolagem.contentY + rolagem.height)
                rolagem.contentY = y + c.height - rolagem.height
        }
    }
    onOpened: Qt.callLater(() => escolha.focarCartao(escolha.atual >= 0 ? escolha.atual : 0))

    contentItem: Flickable {
        ArrastoLista { id: arrastoLista1 }
        id: rolagem
        objectName: "opcoesDaEscolha"
        implicitHeight: Math.min(grade.implicitHeight, Math.max(120, escolha.alturaMaxima - escolha.topPadding
                                                                     - escolha.bottomPadding))
        contentHeight: grade.implicitHeight
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        GridLayout {
            id: grade
            width: rolagem.width
            columns: escolha.colunas
            columnSpacing: 6
            rowSpacing: 6
            Repeater {
                id: cartoes
                model: escolha.opcoes
                delegate: AbstractButton {
                    PointHandler { onGrabChanged: (t, p) => arrastoLista1.observar(t, p) }
                    id: cartao
                    required property var modelData
                    required property int index
                    readonly property bool ativa: index === escolha.atual
                    objectName: "opcao_" + index
                    // A opção vazia (como o estado em branco) aparece como "Em branco", em itálico, e não num cartão vazio.
                    readonly property bool vazia: String(modelData) === ""
                    text: vazia ? "Em branco" : String(modelData)
                    Layout.preferredWidth: escolha.larguraCartao
                    Layout.fillHeight: true
                    padding: 8
                    implicitHeight: Math.max(Tema.toqueMinimo, 48, implicitContentHeight + topPadding + bottomPadding)
                    focusPolicy: Qt.StrongFocus
                    hoverEnabled: true
                    Accessible.role: Accessible.Button
                    Accessible.name: text
                    background: Rectangle {
                        radius: Tema.raioCampo
                        color: cartao.ativa ? Tema.atual
                             : cartao.down ? Tema.botaoBaixo
                             : cartao.hovered ? Tema.botaoSobre : Tema.cartaoEscolha
                        // T073: sem contorno; só o foco do teclado desenha a borda.
                        border.width: cartao.visualFocus ? 2 : 0
                        border.color: Tema.azulEscuro
                    }
                    // O texto inteiro, sem cortar: quebra em quantas linhas precisar.
                    contentItem: Text {
                        text: cartao.text
                        textFormat: Text.PlainText
                        horizontalAlignment: escolha.colunas >= 3 ? Text.AlignHCenter : Text.AlignLeft
                        verticalAlignment: Text.AlignVCenter
                        wrapMode: Text.Wrap
                        color: cartao.ativa ? Tema.tintaAtual : Tema.tinta
                        font.family: Tema.texto
                        font.pixelSize: escolha.maiorTexto <= 6 ? 16 : 15
                        font.bold: escolha.maiorTexto <= 6 && !cartao.vazia
                        font.italic: cartao.vazia
                    }
                    onClicked: {
                        escolha.escolhida(index)
                        escolha.close()
                    }
                    Keys.onReturnPressed: clicked()
                    Keys.onEnterPressed: clicked()
                    Keys.onLeftPressed: escolha.focarCartao(index - 1)
                    Keys.onRightPressed: escolha.focarCartao(index + 1)
                    Keys.onUpPressed: escolha.focarCartao(index - escolha.colunas)
                    Keys.onDownPressed: escolha.focarCartao(index + escolha.colunas)
                }
            }
        }
    }
}
