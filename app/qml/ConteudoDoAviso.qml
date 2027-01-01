import QtQuick
import QtQuick.Layouts
import rustinho

// O que não cabe na pílula de um aviso: uma lista, uma comparação. É só o conteúdo, sem nada em volta. O lugar que o mostra dá
// a largura e a superfície (em `palette.window`) e desenha o `titulo` e os `botoes`, que ficam sempre à vista. É o mesmo
// contrato do DetalhesDoAviso:
//
// - `botoes`: [{nome, tipo, fazer, fica}], o que resolve primeiro; `tipo` é o do Botao; o clique chama `escolher(indice)`;
// - `terminou()`: acabou aqui, e o lugar se recolhe. Sai antes de a ação do botão começar. Com `fica`, a ação acontece com o
//   conteúdo aberto, e é ele que diz quando terminou;
// - faltando altura, a `lista` rola por dentro, até a `alturaMinima`; abaixo dela, quem rola é o lugar.
ColumnLayout {
    id: conteudo
    property string titulo: ""
    property var botoes: []
    property ListaDoConteudo lista: null
    // Somada peça por peça: a lista refaz a conta da altura dela enquanto rola, e a daqui não pode ir junto.
    readonly property real alturaMinima: !lista ? implicitHeight
        : Array.from(children).filter(c => c.visible && c !== lista).reduce((soma, c) => soma + c.implicitHeight + spacing, lista.alturaMinima)
    signal terminou()
    function escolher(indice) {
        const b = botoes[indice]
        if (!b)
            return
        if (!b.fica)
            terminou()
        b.fazer()
    }

    spacing: 14
}
