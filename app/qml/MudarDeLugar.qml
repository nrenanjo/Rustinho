import QtQuick

// Leva um pedaço da tela para outro lugar sem tirar nada de quem está nele. É o topo do Estoque, que rola junto com a
// lista na janela estreita e fica parado na larga: a janela cruza os 760 de largura com a pessoa no meio do que fazia.
//
// Ao mudar de pai, o Qt tira o foco de quem está dentro: a próxima tecla não iria a lugar nenhum e, num campo, o "saiu"
// gravaria o que estava pela metade (os dias da compra, por exemplo). Aqui, quem tinha o foco volta a tê-lo, com o cursor e
// a seleção de antes, e `mudando` diz a quem grava ao sair que não foi a pessoa que saiu.
QtObject {
    property bool mudando: false

    // Quem tem o foco dentro do pedaço (o mais de dentro), ou null.
    function _comFoco(item) {
        let achado = item.activeFocus ? item : null
        for (let i = 0; i < item.children.length; ++i)
            achado = _comFoco(item.children[i]) || achado
        return achado
    }

    // `mudar` troca o lugar do pedaço (o pai dele).
    function levar(pedaco, mudar) {
        const foco = _comFoco(pedaco)
        const texto = !!foco && foco.selectionStart !== undefined && typeof foco.select === "function"
        const cursor = texto ? foco.cursorPosition : 0, inicio = texto ? foco.selectionStart : 0, fim = texto ? foco.selectionEnd : 0
        mudando = true
        try {
            mudar()
            if (foco && !foco.activeFocus)
                foco.forceActiveFocus()
            // Ao perder o foco, o campo desfaz a seleção (o cursor fica onde estava).
            if (texto && inicio !== fim)
                foco.select(cursor === inicio ? fim : inicio, cursor)
        } finally {
            mudando = false
        }
    }
}
