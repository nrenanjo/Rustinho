import QtQuick
import rustinho

// A altura das linhas de uma conta varia. O tamanho estimado da lista pode deixar a última
// parcela fora da vista, mesmo com a trave nela. LugarDaLista acerta o fim com as linhas já criadas.
ListaBase {
    id: lista
    property alias lugar: lugar
    LugarDaLista { id: lugar; lista: lista }

    // Ao entrar pelo teclado, a primeira linha inteira, sem puxar a cortada de cima.
    onFocusChanged: if (focus && !currentItem) irParaLinha(lugar._primeira(), true)
    function pagina(e) {
        e.accepted = false
        lugar.tecla(e)
        if (!e.accepted) return
        const i = e.key === Qt.Key_End ? count - 1 : lugar._primeira()
        const linha = itemAtIndex(i)
        // Se nenhuma cabe inteira, a trave não deve puxar a página que acabou de rolar.
        if (linha && linha.y + linha.height <= contentY + height)
            irParaLinha(i, true)
        else
            currentIndex = -1
    }
    Keys.forwardTo: [atalhos]
    Item {
        id: atalhos
        Keys.onPressed: e => {
            if ([Qt.Key_End, Qt.Key_Home, Qt.Key_PageDown, Qt.Key_PageUp].includes(e.key))
                lista.pagina(e)
        }
    }
}
