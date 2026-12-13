import QtQuick

// Quem anda pelo teclado (Tab, Shift+Tab) pode chegar a um botão fora da parte visível da rolagem: ela rola até o item
// inteiro à vista, com uma folga de 8 px. O foco fora desta rolagem não mexe nela.
// Uso: dentro do Flickable, `SeguirFoco { rolagem: <id do Flickable> }`.
// A raiz é um Item vazio e invisível: com o Connections na raiz, as funções dele rodavam no contexto de quem usa o
// componente, e o id deste arquivo não existia lá (ReferenceError).
Item {
    id: seguir
    property Flickable rolagem: null
    width: 0
    height: 0
    visible: false

    Connections {
        target: seguir.rolagem && seguir.rolagem.Window.window ? seguir.rolagem.Window.window : null
        function onActiveFocusItemChanged() {
            const f = seguir.rolagem
            const janela = f ? f.Window.window : null
            const item = janela ? janela.activeFocusItem : null
            if (!item || !f.visible || f.height <= 0)
                return
            let p = item
            while (p && p !== f.contentItem)
                p = p.parent
            if (!p)
                return
            const y = item.mapToItem(f.contentItem, 0, 0).y
            const maximo = Math.max(0, f.contentHeight - f.height)
            if (y + item.height > f.contentY + f.height)
                f.contentY = Math.min(maximo, y + item.height + 8 - f.height)
            else if (y < f.contentY)
                f.contentY = Math.max(0, y - 8)
        }
    }
}
