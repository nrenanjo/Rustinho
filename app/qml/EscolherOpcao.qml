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
    property var indisponiveis: []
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
    function focarCartao(i, sentido) {
        let indice = Math.max(0, Math.min(opcoes.length - 1, i))
        const passo = sentido || 1
        while (indice >= 0 && indice < opcoes.length && indisponiveis[indice])
            indice += passo
        if (indice < 0 || indice >= opcoes.length)
            return
        const c = cartoes.itemAt(indice)
        if (c) {
            c.forceActiveFocus(Qt.TabFocusReason)
            // Ao subir, alinhar a lista com y deixa a sombra acima do cartão.
            const y = c.mapToItem(grade, 0, 0).y
            const fim = grade.y + y + c.height + Tema.alturaSombraCartao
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
        SeguirFoco { rolagem: rolagem }
        objectName: "opcoesDaEscolha"
        readonly property real alturaSemTopo: grade.implicitHeight + Tema.alturaSombraCartao
        implicitHeight: Math.min(alturaSemTopo, Math.max(120, escolha.alturaMaxima - escolha.topPadding
                                                                     - escolha.bottomPadding))
        contentHeight: grade.y + alturaSemTopo
        // Só corta quando rola: cabendo tudo, a sombra dos cartões e o anel de foco aparecem inteiros.
        clip: alturaSemTopo > height + 0.5
        boundsBehavior: Flickable.StopAtBounds
        GridLayout {
            id: grade
            x: escolha.beiradaDaLista
            y: rolagem.clip ? Tema.sombraEscolha.desfoque - Tema.sombraEscolha.desce : 0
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
                    enabled: !escolha.indisponiveis[index]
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
                        deEscolha: true
                        color: cartao.ativa
                             ? (cartao.down ? Tema.atualBaixo : cartao.hovered ? Tema.atualSobre : Tema.atual)
                             : cartao.down || cartao.hovered ? Tema.cartaoEscolhaSobre : Tema.cartaoEscolha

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
                        if (!enabled)
                            return
                        const topo = cartao.mapToItem(rolagem, 0, 0).y
                        if (topo < 0 || topo + height > rolagem.height) {
                            escolha.focarCartao(index)
                            return
                        }
                        escolha.escolhida(index)
                        escolha.close()
                    }
                    // Tecla presa não escolhe: o Enter (ou o Espaço) que abriu a janelinha precisa ser solto antes.
                    Keys.onPressed: e => {
                        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
                        if (e.key === Qt.Key_Home || e.key === Qt.Key_End) {
                            e.accepted = true
                            if (e.key === Qt.Key_Home)
                                escolha.focarCartao(0)
                            else
                                escolha.focarCartao(escolha.opcoes.length - 1, -1)
                        } else if (enter || e.key === Qt.Key_Space) {
                            e.accepted = enter || e.isAutoRepeat
                            if (enter && !e.isAutoRepeat)
                                clicked()
                        }
                    }
                    Keys.onReleased: e => { e.accepted = e.key === Qt.Key_Space && e.isAutoRepeat }
                    Keys.onLeftPressed: escolha.focarCartao(index - 1, -1)
                    Keys.onRightPressed: escolha.focarCartao(index + 1)
                    Keys.onUpPressed: escolha.focarCartao(index - escolha.colunas, -1)
                    Keys.onDownPressed: escolha.focarCartao(index + escolha.colunas)
                }
            }
        }
    }
}
