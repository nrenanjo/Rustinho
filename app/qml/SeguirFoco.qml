import QtQuick
import rustinho

// Quem anda pelo teclado (Tab, Shift+Tab) pode chegar a um botão fora da parte visível da rolagem: ela rola até o item
// inteiro à vista, com uma folga de 8 px. O foco fora desta rolagem não mexe nela.
// E quando a rolagem encolhe (o vão dos avisos abriu, 023), o campo em que a pessoa escreve continua à vista, com o
// título e o erro dele.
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
    // O contêiner pode receber foco antes dos campos. Ele não é um alvo de rolagem.
    property Item ignorar: null
    // Se o cabeçalho permanecer à vista, o campo deve aparecer abaixo dele.
    property real topoFixo: 0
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
            seguir.conferir()
        }
    }
    // Só o que estava à vista antes de encolher: quem rolou para ler outra parte não é puxado de volta. Com a tela a
    // caminho de um campo (o do erro), quem rola é o Movimento: mexer aqui o faria parar no meio.
    property real _alturaDeAntes: 0
    Connections {
        target: seguir.rolagem
        function onHeightChanged() {
            const f = seguir.rolagem, item = seguir.noCursor, antes = seguir._alturaDeAntes
            seguir._alturaDeAntes = f.height
            if (!item || f.height >= antes || ServicosDaTela.movimentoAtivo)
                return
            const meio = item.mapToItem(f.contentItem, 0, item.height / 2).y - f.contentY
            if (meio >= 0 && meio <= antes)
                Qt.callLater(seguir.conferirInteiro)
        }
    }
    // Ao mudar a altura, só reposiciona o campo que já tinha o foco nesta área.
    function conferir() {
        const item = seguir._aMostrar()
        if (item)
            seguir._rolarAte(item.mapToItem(seguir.rolagem.contentItem, 0, 0).y, item.height)
    }
    // O Campo inteiro, quando cabe; o botão, a caixa e o campo mais alto que a rolagem vão como em `conferir`.
    function conferirInteiro() {
        const f = seguir.rolagem, item = seguir._aMostrar()
        if (!item)
            return
        let p = item
        while (p && p.entrada !== item)
            p = p.parent
        if (p && p.height <= f.height)
            seguir._rolarAte(p.mapToItem(f.contentItem, 0, 0).y, p.height)
        else
            seguir.conferir()
    }
    function _aMostrar() {
        const f = seguir.rolagem
        const item = seguir.noCursor
        // `soDePassagem`: quem recebe o cursor só para o entregar a outro (LinhasDaPagina) não rola nada.
        if (!item || !item.activeFocus || item === seguir.ignorar || !f || !f.visible || f.height <= 0
                || item.soDePassagem === true || (seguir.soNosFilhos && item.linhaInteira === true))
            return null
        // O clique num botão não rola: ele fugiria do ponteiro entre o apertar e o soltar, e o clique se perderia.
        // O campo de escrever rola, sim: ele já pegou o cursor ao apertar, e quem escreve precisa ver o que digita.
        if (item.focusReason === Qt.MouseFocusReason && !(item instanceof TextInput || item instanceof TextEdit))
            return null
        if (seguir.exceto && seguir.exceto.contains(item.mapToItem(seguir.exceto, item.width / 2, item.height / 2)))
            return null
        return item
    }
    function _rolarAte(y, altura) {
        const f = seguir.rolagem
        // Numa lista que cresceu por cima, o começo não é mais o zero.
        const minimo = f.originY, maximo = minimo + Math.max(0, f.contentHeight - f.height)
        if (y + altura > f.contentY + f.height)
            f.contentY = Math.min(maximo, y + altura + 8 - f.height)
        else if (y < f.contentY + seguir.topoFixo)
            f.contentY = Math.max(minimo, y - seguir.topoFixo - 8)
    }
}
