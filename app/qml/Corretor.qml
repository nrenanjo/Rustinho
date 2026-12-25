import QtQuick
import QtQuick.Controls.Basic
import rustinho

Item {
    id: c
    required property Item alvo
    readonly property var editor: alvo.entrada
    readonly property bool presente: typeof PreferenciasCorretor !== "undefined"
    readonly property int sessao: presente ? PreferenciasCorretor.sessao : 0
    readonly property bool ativo: ligado && alvo.enabled && alvo.visible
    property string editado: ""
    property int edicao: 0
    readonly property string fonte: Api.novaChave()
    function capturar(comando, d) {
        if (!ligado || !alvo.participa || !alvo.enabled || !editado || editado !== editor.text)
            return null
        const cmds = alvo.corretor.trim().split(/\s+/)
        if (!cmds.includes(comando) && !cmds.includes("*"))
            return null
        if (!alvo.valorEnviado || alvo.valorEnviado(d) !== editado)
            return null
        return {texto: editado, edicao: edicao, sessao: sessao}
    }
    property string canal: ""
    property bool pendente: false
    property int versao: 0
    property var erros: []
    property var palavra: null
    readonly property var sublinhadas: {
        const intervalos = erros.slice()
        if (aberto && palavra && !intervalos.some(e => e.inicio === palavra.inicio && e.fim === palavra.fim))
            intervalos.push(palavra)
        return intervalos
    }
    property var lista: []
    property int atual: 0
    property alias opcoes: alternativas
    property bool sugerir: false
    readonly property bool aberto: ativo && editor.activeFocus && lista.length > 0
    readonly property bool compondo: editor.inputMethodComposing
    readonly property bool selecionando: editor.selectionStart !== editor.selectionEnd

    property bool pronta: false
    function limpar() {
        ++versao
        espera.stop()
        lista = []
        erros = []
        palavra = null
        if (pendente) {
            pendente = false
            Api.esquecer(canal)
        }
    }
    function agendar(oferecer) {
        if (!pronta)
            return
        limpar()
        if (ativo && editor.text && !compondo) {
            sugerir = oferecer && editor.activeFocus && !selecionando
            espera.restart()
        }
    }
    function conferir() {
        if (!ativo || compondo)
            return
        const v = versao
        const d = {texto: editor.text, cursor: sugerir ? editor.cursorPosition : null}
        if (!canal)
            canal = "grafia-" + Api.novaChave()
        pendente = true
        Api.consultar(canal, "corretor_sugerir", d, r => {
            if (v !== versao)
                return
            pendente = false
            if (!ativo || !r.ok || !r.dados || !r.dados.ligado)
                return
            erros = r.dados.erradas
            palavra = r.dados.palavra || null
            atual = 0
            if (sugerir && editor.activeFocus && d.cursor === editor.cursorPosition && d.texto === editor.text)
                lista = r.dados.sugestoes.filter(s => editor.maximumLength === undefined
                    || d.texto.length - s.fim + s.inicio + s.texto.length <= editor.maximumLength).slice(0, 3)
        })
    }
    Timer { id: espera; interval: 140; onTriggered: c.conferir() }
    function iniciar() {
        if (presente && visible)
            PreferenciasCorretor.iniciar()
    }
    onVisibleChanged: if (pronta) iniciar()
    Component.onCompleted: { pronta = true; iniciar(); agendar(false) }
    Component.onDestruction: {
        if (Api && Api._fontes)
            Api._fontes = Api.semChave(Api._fontes, fonte)
        limpar()
    }
    onAtivoChanged: agendar(false)
    readonly property bool ligado: presente && PreferenciasCorretor.ligado
    onLigadoChanged: if (!ligado) editado = ""
    onSessaoChanged: { editado = ""; agendar(false) }
    onCompondoChanged: agendar(true)
    onSelecionandoChanged: agendar(true)
    Connections {
        target: c.editor
        function onTextChanged() {
            if (c.editado !== c.editor.text)
                c.editado = ""
            c.agendar(true)
        }
        function onCursorPositionChanged() { c.agendar(true) }
        function onActiveFocusChanged() { if (c.editor.activeFocus) c.iniciar(); c.agendar(false) }
        function onCursorRectangleChanged() { onda.requestPaint() }
    }
    Connections {
        target: c.alvo
        enabled: c.visible
        function onEditado() {
            c.iniciar()
            if (!c.ativo)
                return
            ++c.edicao
            c.editado = c.editor.text
            Api._fontes[c.fonte] = c.capturar
        }
    }
    Connections {
        target: Api
        enabled: c.ligado
        ignoreUnknownSignals: true
        function onAssuntoMudou(assunto) {
            if (assunto === "vocabulario" || assunto === "idiomas")
                c.agendar(false)
        }
        function onGravouRegistro(comando, documento) {
            const item = Api.confirmados[c.fonte]
            if (!item || item.sessao !== c.sessao)
                return
            const texto = item.texto
            if (item.edicao === c.edicao) {
                c.editado = ""
                Api._fontes = Api.semChave(Api._fontes, c.fonte)
            }
            try {
                const r = Api.chamarEmSeguida("corretor_aprender", {documento: documento, textos: [texto]})
                if (r.ok && r.dados.aprendidas.length)
                    Api.assuntoMudou("vocabulario")
            } catch (e) {}
        }
    }

    function aceitar(i) {
        if (!aberto || !lista[i])
            return
        const s = lista[i]
        const valor = alvo.maiusculas ? s.texto.toUpperCase() : s.texto
        // Troca só a palavra (apagar e escrever), sem atribuir o texto inteiro: atribuir apagaria o desfazer do campo, e
        // Ctrl+Z não devolveria a palavra nem o que foi escrito antes. O cursor vai antes ao início da palavra para que,
        // no campo de uma linha, a troca fique num passo próprio do desfazer; escrever o leva ao fim da sugestão.
        // Entre apagar e escrever o campo fica calado: a tela é avisada uma vez só, no fim, com o texto pronto.
        alvo.trocandoPalavra = true
        try {
            editor.cursorPosition = s.inicio
            editor.remove(s.inicio, s.fim)
            editor.insert(s.inicio, valor)
        } finally {
            alvo.trocandoPalavra = false
        }
        alvo.concluirSugestao()
        agendar(false)
    }
    function tecla(k, modificadores, sondar) {
        if (!aberto || modificadores !== Qt.NoModifier)
            return false
        if (sondar)
            return k === Qt.Key_Escape
        const s = lista[atual]
        if (k === Qt.Key_Left || k === Qt.Key_Right)
            atual = (atual + lista.length + (k === Qt.Key_Right ? 1 : -1)) % lista.length
        else if (k === Qt.Key_Tab || k === Qt.Key_Up)
            aceitar(atual)
        else if (k === Qt.Key_Down || k === Qt.Key_Escape) {
            agendar(false)
            if (k === Qt.Key_Escape && s.aprendida && s.chave) {
                const r = Api.chamarEmSeguida("corretor_esquecer", {chave: s.chave})
                if (r.ok)
                    Api.assuntoMudou("vocabulario")
            }
        } else
            return false
        return true
    }

    onSublinhadasChanged: onda.requestPaint()
    Canvas {
        id: onda
        objectName: "ondaCorretor"
        anchors.fill: parent
        visible: c.ativo && c.sublinhadas.length > 0
        readonly property color tinta: Tema.vermelhoNo(Tema.papel)
        onTintaChanged: requestPaint()
        onVisibleChanged: if (visible) requestPaint()
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            const p = getContext("2d")
            p.clearRect(0, 0, width, height)
            p.strokeStyle = tinta
            p.lineWidth = 1.5
            const e = c.editor
            const pos = e.positionToRectangle(e.cursorPosition)
            const dx = e.cursorRectangle.x - pos.x
            const dy = e.cursorRectangle.y - pos.y
            function ponto(i) {
                const r = e.positionToRectangle(i)
                return {x:r.x+dx, y:r.y+dy, height:r.height}
            }
            p.beginPath()
            for (const erro of c.sublinhadas) {
                let a = ponto(erro.inicio)
                for (let i = erro.inicio + 1; i <= erro.fim; ++i) {
                    const b = ponto(i)
                    if (b.y === a.y && i < erro.fim)
                        continue
                    const fim = b.y === a.y ? b.x : width - e.rightPadding
                    const y = a.y + a.height + 1
                    const x = Math.max(e.leftPadding, Math.min(fim, a.x))
                    const ate = Math.min(width - e.rightPadding, Math.max(fim, a.x))
                    p.moveTo(x, y)
                    for (let j = x + 1; j <= ate; ++j)
                        p.lineTo(j, y + 1.3 * Math.sin((j - x) * Math.PI / 3))
                    a = b
                }
            }
            p.stroke()
        }
    }

    Popup {
        id: balao
        visible: c.aberto
        focus: false
        closePolicy: Popup.NoAutoClose
        margins: 4
        padding: 4
        width: Math.min(480, Math.max(300, c.width), Math.max(1, Tema.largura - 8))
        // Em campos largos o balao (ate 480 px) acompanha a palavra; a ponta ajusta o resto.
        // Quando o balao e maior que o campo, ele comeca junto com o campo.
        x: {
            const livre = c.width - width
            return Math.max(0, Math.min(livre, palavraX - width / 2))
        }
        height: opcoesLayout.implicitHeight + 18
        bottomPadding: 14
        readonly property bool cereja: Tema.modo.startsWith("cerejeira")
        readonly property color fundoTema: cereja ? "#FBE8EF" : "#F1E8F9"
        readonly property color selecaoTema: cereja ? "#F1CDDC" : "#E2CFEE"
        readonly property color textoTema: cereja ? "#8E2252" : "#632582"
        readonly property color divisoriaTema: cereja ? "#E8BED0" : "#D8C8E7"
        readonly property real palavraX: {
            const e = c.editor
            const r = e.positionToRectangle(c.palavra ? c.palavra.inicio : c.lista.length ? c.lista[c.atual].inicio : e.cursorPosition)
            const cursor = e.positionToRectangle(e.cursorPosition)
            return r.x + e.cursorRectangle.x - cursor.x
        }
        readonly property bool empilhar: width < 460 || c.lista.some(s => medidas.advanceWidth(s.texto) > (availableWidth + 2) / c.lista.length - 10)
        FontMetrics { id: medidas; font.family: Tema.texto; font.pixelSize: 15 }
        y: -height + 2
        background: Item {
            objectName: "balaoCorretor"
            Rectangle {
                anchors.fill: parent
                anchors.bottomMargin: 10
                color: balao.fundoTema
                border.color: balao.divisoriaTema
                radius: Tema.raioCampo
            }
            Canvas {
                objectName: "pontaCorretor"
                visible: c.aberto
                width: 20
                height: 10
                y: parent.height - height
                x: Math.max(6, Math.min(parent.width - width - 6, balao.palavraX - balao.x - width / 2))
                onPaint: {
                    const p = getContext("2d")
                    p.clearRect(0, 0, width, height)
                    p.fillStyle = balao.fundoTema
                    p.beginPath()
                    p.moveTo(0, 0)
                    p.lineTo(width, 0)
                    p.lineTo(width / 2, height)
                    p.closePath()
                    p.fill()
                }
            }
        }
        contentItem: Grid {
            id: opcoesLayout
            columns: balao.empilhar ? 1 : 3
            spacing: 2
            Repeater {
                id: alternativas
                model: c.lista
                delegate: Rectangle {
                    id: opcao
                    required property int index
                    required property var modelData
                    objectName: "sugestao" + index
                    radius: Tema.raioCampo
                    width: balao.empilhar ? balao.availableWidth : (balao.availableWidth + 2) / Math.max(1, c.lista.length) - 2
                    height: Math.max(36, Tema.toqueMinimo, legenda.implicitHeight + 8)
                    color: index === c.atual ? balao.selecaoTema : balao.fundoTema
                    border.width: index === c.atual ? 2 : index > 0 ? 1 : 0
                    border.color: index === c.atual ? balao.textoTema : balao.divisoriaTema
                    Accessible.role: Accessible.Button
                    Accessible.name: modelData.texto
                    Accessible.onPressAction: c.aceitar(index)
                    Text {
                        anchors.fill: parent
                        anchors.margins: 3
                        text: opcao.modelData.texto
                        textFormat: Text.PlainText
                        id: legenda
                        objectName: "legenda" + opcao.index
                        wrapMode: Text.Wrap
                        color: balao.textoTema
                        font.family: Tema.texto
                        font.pixelSize: 15
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    MouseArea {
                        anchors.fill: parent
                        cursorShape: Qt.PointingHandCursor
                        onClicked: c.aceitar(opcao.index)
                    }
                }
            }
        }
    }
}
