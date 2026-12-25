import QtQuick

// Quem anda pelo teclado (Tab, Shift+Tab) pode chegar a um botão fora da parte visível da rolagem: ela rola até o item
// inteiro à vista, com uma folga de 8 px. O foco fora desta rolagem não mexe nela.
// Uso: dentro do Flickable, `SeguirFoco { rolagem: <id do Flickable> }`.
// A raiz é um Item vazio e invisível: com o Connections na raiz, as funções dele rodavam no contexto de quem usa o
// componente, e o id deste arquivo não existia lá (ReferenceError).
Item {
    id: seguir
    property Flickable rolagem: null
    // Quem está aqui dentro já cuida da própria rolagem (a grade do Início).
    property Item exceto: null
    // Só o que está dentro deste item (a lista, numa página que tem mais coisas); sem ele, tudo o que rola.
    property Item area: rolagem ? rolagem.contentItem : null
    // Numa ListaBase, quem mostra a linha atual é ela; aqui, só o botão ou campo de dentro da linha.
    property bool soNosFilhos: false
    // Só para ler: o item daqui que está com o cursor, ou null.
    property Item noCursor: null
    width: 0
    height: 0
    visible: false

    Connections {
        target: seguir.rolagem && seguir.rolagem.Window.window ? seguir.rolagem.Window.window : null
        function onActiveFocusItemChanged() {
            const f = seguir.rolagem
            const janela = f ? f.Window.window : null
            const item = janela ? janela.activeFocusItem : null
            let p = item
            while (p && p !== seguir.area)
                p = p.parent
            seguir.noCursor = p ? item : null
            // `soDePassagem`: quem recebe o cursor só para o entregar a outro (LinhasDaPagina) não rola nada.
            if (!p || !f.visible || f.height <= 0 || item.soDePassagem === true || (seguir.soNosFilhos && item.linhaInteira === true))
                return
            // O clique num botão não rola: ele fugiria do ponteiro entre o apertar e o soltar, e o clique se perderia.
            // O campo de escrever rola, sim: ele já pegou o cursor ao apertar, e quem escreve precisa ver o que digita.
            if (item.focusReason === Qt.MouseFocusReason && !(item instanceof TextInput || item instanceof TextEdit))
                return
            if (seguir.exceto && seguir.exceto.contains(item.mapToItem(seguir.exceto, item.width / 2, item.height / 2)))
                return
            const y = item.mapToItem(f.contentItem, 0, 0).y
            // Numa lista que cresceu por cima, o começo não é mais o zero.
            const minimo = f.originY, maximo = minimo + Math.max(0, f.contentHeight - f.height)
            if (y + item.height > f.contentY + f.height)
                f.contentY = Math.min(maximo, y + item.height + 8 - f.height)
            else if (y < f.contentY)
                f.contentY = Math.max(minimo, y - 8)
        }
    }
}
