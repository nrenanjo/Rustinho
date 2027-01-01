import QtQuick
import QtQuick.Controls.Basic
import rustinho

// O lugar em que a pessoa está, numa lista de linhas de alturas diferentes. A lista só cria as linhas à vista e mais um pouco,
// e das outras conhece a altura por estimativa: por isso o fim, a largura nova e os dados novos precisam de quem segure o
// lugar. Uso: dentro da ListView, `LugarDaLista { lista: <id da lista> }`.
// - a barra levada até o fim chega ao fim de verdade: a última linha inteira;
// - a janela que muda de largura deixa a primeira linha que começa à vista onde ela estava;
// - `refazer(trocar)`: os dados mudam, e a lista continua na mesma linha (ou a seguinte toma o lugar, se ela saiu), com o
//   cursor do teclado no mesmo botão do mesmo registro;
// - `tecla(evento)`: Fim, Início, Page Up, Page Down e as setas, com o cursor na lista;
// - o Tab passa de linha em linha, na ordem, também pelas que ainda não existem, e a linha dele fica à vista (menos com
//   `comTab: false`).
Item {
    id: lugar
    property ListView lista: null
    property bool comTab: true
    readonly property Item barra: lista ? lista.ScrollBar.vertical : null
    width: 0
    height: 0
    visible: false

    function _limitar(y) {
        return Math.max(lista.originY, Math.min(y, lista.originY + lista.contentHeight - lista.height))
    }

    // ---- O fim ----
    function irAoFim() {
        _linha = null
        lista.cancelFlick()
        lista.positionViewAtEnd()
        // As últimas linhas acabaram de nascer: agora a conta do fim é a delas.
        lista.forceLayout()
        lista.positionViewAtEnd()
    }
    function irAoComeco() {
        _linha = null
        lista.cancelFlick()
        lista.positionViewAtBeginning()
    }
    // A barra arrastada até uma ponta. Na lista comprida, um ponto da barra vale muitas linhas, e a conta do tamanho ainda muda
    // enquanto as linhas da ponta nascem: a menos de um ponto dela (ou de 24 de altura, na curta), é a ponta.
    // Vale também para o movimento de soltar: é nele que as últimas linhas acabam de nascer. Só apertar não leva a lugar nenhum.
    property real _aoApertar: 0
    property bool _barraAndou: false
    property bool _barraSolta: false
    function _seguirABarra() {
        const solta = _barraSolta, vale = barra && (barra.pressed || solta)
        _barraSolta = false
        if (!vale || barra.size >= 1)
            return
        const umPonto = Math.max(24, lista.contentHeight / barra.height), acima = lista.contentY - lista.originY
        // Ao soltar, a conta do fim pode ter crescido uma linha inteira de uma vez: a última à vista já é o fim.
        const ultima = solta ? lista.itemAtIndex(lista.count - 1) : null
        if (lista.contentHeight - lista.height - acima < Math.max(umPonto, ultima ? ultima.height : 0))
            irAoFim()
        else if (acima < umPonto)
            irAoComeco()
    }
    Connections {
        target: lugar.barra
        function onPositionChanged() {
            if (lugar.barra.pressed && Math.abs(lugar.barra.position - lugar._aoApertar) * lugar.barra.height >= 0.5)
                lugar._barraAndou = true
            Qt.callLater(lugar._seguirABarra)
        }
        function onPressedChanged() {
            lugar._linha = null
            lugar._aoApertar = lugar.barra.position
            if (!lugar.barra.pressed && lugar._barraAndou) {
                lugar._barraSolta = true
                Qt.callLater(lugar._seguirABarra)
            }
            lugar._barraAndou = false
        }
    }

    // ---- A largura ----
    // A primeira linha que começa à vista, e onde ela está. A tela acompanha a janela em mais de um passo: as linhas mudam de
    // altura, e até de lugar, antes de a lista mudar de largura. Por isso o lugar é o de quando a janela mudou, e vale até tudo
    // assentar, a não ser que a pessoa role.
    property Item _linha: null
    property real _altura: 0
    // Pelo lugar das linhas, e não pela altura: com a largura nova, elas já podem ter outra altura e ainda o lugar de antes
    // (a que encolheu deixa um vão, e a que cresceu passa por cima da seguinte). Na lista mais baixa que uma linha, vale a que
    // está à vista.
    function _primeira() {
        const fim = lista.contentY + lista.height
        let i = -1
        for (let y = lista.contentY; i < 0 && y < fim; y += 8)
            i = lista.indexAt(1, y)
        const y = n => lista.itemAtIndex(n) ? lista.itemAtIndex(n).y : NaN
        while (y(i) < lista.contentY - 0.5 && y(i + 1) < fim)
            ++i
        while (y(i - 1) >= lista.contentY - 0.5)
            --i
        return i
    }
    function _mudou() {
        if (lista && !_linha && lista.contentY > lista.originY + 0.5) {
            _linha = lista.itemAtIndex(_primeira())
            _altura = _linha ? _linha.y - lista.contentY : 0
        }
        assentou.restart()
        Qt.callLater(_segurar)
    }
    function _segurar() {
        if (!_linha)
            return
        lista.forceLayout()
        if (_linha)
            lista.contentY = _limitar(_linha.y - _altura)
    }
    Connections {
        target: Tema
        function onLarguraChanged() { lugar._mudou() }
    }
    Connections {
        target: lugar.lista
        function onWidthChanged() { lugar._mudou() }
        function onMovingChanged() { lugar._linha = null }
    }
    Connections {
        target: lugar._linha
        function onYChanged() { Qt.callLater(lugar._segurar) }
    }
    Timer {
        id: assentou
        interval: 250
        onTriggered: lugar._linha = null
    }

    // ---- Os dados novos ----
    function _chave(i) {
        const m = lista.model[i]
        return m ? m.id ?? m.produtoId : undefined
    }
    function refazer(trocar) {
        const cursor = _guardarOCursor()
        _refazer(trocar)
        if (cursor)
            _devolverOCursor(cursor)
    }
    function _refazer(trocar) {
        const y = lista.contentY
        const i = y > lista.originY + 0.5 ? _primeira() : -1
        if (i < 0) {
            // No começo da lista, ou no topo que rola com ela.
            trocar()
            lista.forceLayout()
            lista.contentY = _limitar(y)
            return
        }
        const altura = lista.itemAtIndex(i).y - y, seguintes = []
        for (let k = i; k < lista.count; ++k)
            seguintes.push(_chave(k))
        trocar()
        lista.forceLayout()
        const onde = new Map()
        for (let k = 0; k < lista.count; ++k)
            onde.set(_chave(k), k)
        const chave = seguintes.find(c => c !== undefined && onde.has(c))
        if (chave === undefined) {
            irAoFim()
            return
        }
        lista.positionViewAtIndex(onde.get(chave), ListView.Beginning)
        lista.forceLayout()
        // E ali ela fica, enquanto as linhas novas de cima acertam a altura delas.
        _linha = lista.itemAtIndex(onde.get(chave))
        _altura = altura
        assentou.restart()
        _segurar()
    }

    // O cursor do teclado, que está numa linha ou num botão dela. Com os dados novos, o Qt o deixaria na primeira linha, e o
    // Enter seguinte valeria para outro registro.
    function _nome(botao) { return botao ? [botao.text, botao.icone, botao.Accessible.name].join("|") : "" }
    function _guardarOCursor() {
        for (let n = 0; lista.activeFocus && n < lista.count; ++n) {
            const linha = lista.itemAtIndex(n)
            const botao = _paradas(linha, []).find(b => b.activeFocus) ?? null
            if (!botao && !(linha && linha.activeFocus))
                continue
            // Fora da lista durante a troca: nenhuma linha se dá por escolhida no caminho.
            lista.focus = false
            return { chave: _chave(n), botao: _nome(botao) }
        }
        return null
    }
    // Volta para o mesmo botão do mesmo registro. Se o registro saiu da lista, ou se não tem mais esse botão, não fica em
    // registro nenhum.
    function _devolverOCursor(cursor) {
        for (let n = 0; cursor.chave !== undefined && n < lista.count; ++n) {
            if (_chave(n) !== cursor.chave)
                continue
            const linha = lista.itemAtIndex(n), y = lista.contentY
            const alvo = cursor.botao === "" ? linha : _paradas(linha, []).find(b => _nome(b) === cursor.botao)
            if (alvo)
                alvo.forceActiveFocus(Qt.OtherFocusReason)
            lista.contentY = y
            return
        }
    }

    // ---- O teclado ----
    function tecla(e) {
        if (e.modifiers & ~Qt.KeypadModifier)
            return
        const passo = {[Qt.Key_Down]: 60, [Qt.Key_Up]: -60, [Qt.Key_PageDown]: lista.height * 0.9, [Qt.Key_PageUp]: -lista.height * 0.9}[e.key]
        if (e.key === Qt.Key_End)
            irAoFim()
        else if (e.key === Qt.Key_Home)
            irAoComeco()
        else if (passo !== undefined) {
            _linha = null
            lista.contentY = _limitar(lista.contentY + passo)
        } else
            return
        e.accepted = true
    }

    // O Tab do Qt anda pela ordem em que as linhas nasceram, que não é a da lista depois que se rola, e para na última que
    // existe. Aqui ele vai ao botão seguinte da linha ou à linha seguinte; no fim da lista, sai dela.
    SeguirFoco {
        rolagem: lugar.comTab ? lugar.lista : null
        onNoCursorChanged: {
            if (lugar._comTab) {
                lugar._comTab.Keys.tabPressed.disconnect(lugar._tab)
                lugar._comTab.Keys.backtabPressed.disconnect(lugar._backtab)
            }
            lugar._comTab = noCursor
            if (noCursor) {
                noCursor.Keys.tabPressed.connect(lugar._tab)
                noCursor.Keys.backtabPressed.connect(lugar._backtab)
            }
        }
    }
    property Item _comTab: null
    function _paradas(item, achadas) {
        for (const i of item ? item.children : []) {
            if (!i.visible || !i.enabled)
                continue
            if (i.activeFocusOnTab)
                achadas.push(i)
            _paradas(i, achadas)
        }
        return achadas
    }
    function _paradasNaLinha(n) {
        const linha = lista.itemAtIndex(n)
        // Em Cheques, o foco na própria linha revela as ações que vêm depois.
        if (!linha || !linha.visible || !linha.enabled)
            return []
        return _paradas(linha, linha.activeFocusOnTab ? [linha] : [])
    }
    function _tab(e) { _andarComTab(e, 1) }
    function _backtab(e) { _andarComTab(e, -1) }
    function _andarComTab(e, passo) {
        e.accepted = false
        const atual = _comTab
        let n = 0, daqui = []
        for (; n < lista.count; ++n) {
            daqui = _paradasNaLinha(n)
            if (daqui.includes(atual))
                break
        }
        if (n === lista.count)
            return
        e.accepted = true
        const seguinte = daqui[daqui.indexOf(atual) + passo]
        if (seguinte) {
            seguinte.forceActiveFocus(passo > 0 ? Qt.TabFocusReason : Qt.BacktabFocusReason)
            return
        }
        _linha = null
        for (let i = n + passo; i >= 0 && i < lista.count; i += passo) {
            lista.positionViewAtIndex(i, ListView.Contain)
            // Ao voltar, a linha pode revelar botões só depois de ser escolhida.
            const linha = lista.itemAtIndex(i)
            if (passo < 0 && linha?.activeFocusOnTab && linha.visible && linha.enabled)
                linha.forceActiveFocus(Qt.BacktabFocusReason)
            const achadas = _paradasNaLinha(i)
            if (achadas.length > 0) {
                achadas[passo > 0 ? 0 : achadas.length - 1].forceActiveFocus(passo > 0 ? Qt.TabFocusReason : Qt.BacktabFocusReason)
                return
            }
        }
        const dentro = _paradas(lista.contentItem, [])
        let fora = atual
        for (let k = 0; k <= dentro.length && dentro.includes(fora); ++k)
            fora = fora.nextItemInFocusChain(passo > 0)
        if (fora)
            fora.forceActiveFocus(passo > 0 ? Qt.TabFocusReason : Qt.BacktabFocusReason)
    }
}
