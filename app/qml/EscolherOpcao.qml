import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// 016 T072 (pedido do dono, 09/12/2026, noite): "Quero que esses menus em lista comum fiquem como o seletor de
// unidades de medida". A janelinha de cartões que a Selecao abre no lugar da lista suspensa: o título é o rótulo da
// lista; cada opção é um cartão (sem contorno, T073: só a cor separa o cartão do fundo); o cartão da opção atual fica
// em destaque. Clicar (ou Enter/Espaço no cartão) escolhe e fecha; o Esc e a seta fecham sem mudar nada. As setas do
// teclado andam entre os cartões; Início e Fim vão ao primeiro e ao último. As colunas dependem do tamanho dos textos
// (siglas curtas, como as UFs, em 5).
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
    readonly property real larguraCartao: Math.floor((grade.width - 6 * (colunas - 1)) / colunas)
    // A lista entra na folga da janelinha, dos dois lados: rolando, a sombra dos cartões não é cortada.
    readonly property real beiradaDaLista: Tema.estreito ? 14 : 24
    leftPadding: padding - beiradaDaLista
    rightPadding: padding - beiradaDaLista

    function abrir(lista, indice) {
        opcoes = lista || []
        atual = indice
        open()
    }
    function focarCartao(i) {
        const c = cartoes.itemAt(Math.max(0, Math.min(opcoes.length - 1, i)))
        if (c) {
            c.forceActiveFocus(Qt.TabFocusReason)
            // O cartão com o foco fica à vista (a lista longa rola).
            const y = c.mapToItem(grade, 0, 0).y
            const fim = y + c.height + Tema.alturaSombraCartao
            if (y < rolagem.contentY)
                rolagem.contentY = y
            else if (fim > rolagem.contentY + rolagem.height)
                rolagem.contentY = fim - rolagem.height
        }
    }
    onOpened: Qt.callLater(() => escolha.focarCartao(escolha.atual >= 0 ? escolha.atual : 0))

    contentItem: Flickable {
        ArrastoLista { id: arrastoLista1 }
        id: rolagem
        objectName: "opcoesDaEscolha"
        implicitHeight: Math.min(contentHeight, Math.max(120, escolha.alturaMaxima - escolha.topPadding
                                                                     - escolha.bottomPadding))
        contentHeight: grade.implicitHeight + Tema.alturaSombraCartao
        // Só corta quando rola: cabendo tudo, a sombra dos cartões e o anel de foco aparecem inteiros.
        clip: contentHeight > height + 0.5
        boundsBehavior: Flickable.StopAtBounds
        GridLayout {
            id: grade
            x: escolha.beiradaDaLista
            width: rolagem.width - 2 * escolha.beiradaDaLista
            columns: escolha.colunas
            columnSpacing: 6
            rowSpacing: Tema.alturaSombraCartao + 3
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
                    // O leitor de tela diz qual é a escolha de agora. A marca é a do próprio botão: com um leitor ligado, o Qt
                    // copia esta por cima do que se escrever em Accessible.checked.
                    checkable: true
                    checked: ativa
                    // Escolher não vira a marca: quem diz a escolha é a tela, que pode recusar.
                    onCheckedChanged: {
                        if (checked !== ativa)
                            checked = Qt.binding(() => cartao.ativa)
                    }
                    background: SuperficieCartao {
                        radius: Tema.raioCampo
                        color: cartao.ativa ? Tema.atual
                             : cartao.down || cartao.hovered ? Tema.cartao : Tema.cartaoEscolha

                        focoDoCartao: cartao.visualFocus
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
                    // Tecla presa não escolhe: o Enter (ou o Espaço) que abriu a janelinha precisa ser solto antes.
                    Keys.onPressed: e => {
                        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
                        if (e.key === Qt.Key_Home || e.key === Qt.Key_End) {
                            e.accepted = true
                            escolha.focarCartao(e.key === Qt.Key_Home ? 0 : escolha.opcoes.length - 1)
                        } else if (enter || e.key === Qt.Key_Space) {
                            e.accepted = enter || e.isAutoRepeat
                            if (enter && !e.isAutoRepeat)
                                clicked()
                        }
                    }
                    Keys.onReleased: e => { e.accepted = e.key === Qt.Key_Space && e.isAutoRepeat }
                    Keys.onLeftPressed: escolha.focarCartao(index - 1)
                    Keys.onRightPressed: escolha.focarCartao(index + 1)
                    Keys.onUpPressed: escolha.focarCartao(index - escolha.colunas)
                    Keys.onDownPressed: escolha.focarCartao(index + escolha.colunas)
                }
            }
        }
    }
}
