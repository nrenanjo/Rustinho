import QtQuick
import QtQuick.Controls.Basic
import rustinho

Item {
    id: c
    required property Item alvo
    readonly property var editor: alvo.entrada
    readonly property bool pesquisa: "pesquisaDeTexto" in alvo && alvo.pesquisaDeTexto
    readonly property bool presente: typeof PreferenciasCorretor !== "undefined"
    readonly property int sessao: presente ? PreferenciasCorretor.sessao : 0
    readonly property bool ativo: ligado && alvo.enabled && alvo.visible
    property string editado: ""
    property int edicao: 0
    readonly property string fonte: Api.novaChave()
    function capturar(comando, d) {
        if (pesquisa || !ligado || !alvo.participa || !alvo.enabled || !editado || editado !== editor.text)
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
        if (aberto && balao.enabled && palavra
                && !intervalos.some(e => e.inicio === palavra.inicio && e.fim === palavra.fim))
            intervalos.push(palavra)
        return intervalos
    }
    property var lista: []
    property int atual: -1
    property alias opcoes: alternativas
    property bool sugerir: false
    readonly property bool aberto: ativo && editor.activeFocus && lista.length > 0
                                   && ServicosDaTela.cursorNaTela(editor)
    readonly property bool compondo: editor.inputMethodComposing
    readonly property bool selecionando: editor.selectionStart !== editor.selectionEnd

    property bool pronta: false
    property int escolhaNaBusca: -1
    readonly property bool escolhida: atual >= 0 && (!pesquisa || escolhaNaBusca === atual)
    function limpar() {
        ++versao
        escolhaNaBusca = -1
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
            if (pesquisa && !sugerir)
                return
            espera.restart()
        }
    }
    function conferir() {
        if (!ativo || compondo)
            return
        // A lista já recebeu a edição. Nunca enviar uma leitura de barras, número
        // ou chave para o dicionário. Códigos só de letras são conferidos no núcleo.
        if (pesquisa) {
            if (!sugerir || !editor.activeFocus || selecionando)
                return
            const i = editor.cursorPosition
            const token = editor.text.slice(0,i).split(/\s+/).pop() + editor.text.slice(i).split(/\s+/)[0]
            if (token.length < 3 || /[0-9@]/.test(token))
                return
        }
        const v = versao
        const d = {texto: editor.text, cursor: sugerir ? editor.cursorPosition : null,
                   maximo: editor.maximumLength, maiusculas: !!alvo.maiusculas}
        if (pesquisa) d.pesquisa = true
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
            atual = -1
            if (sugerir && editor.activeFocus && d.cursor === editor.cursorPosition && d.texto === editor.text)
                lista = r.dados.sugestoes.filter(s => cabe(s)).slice(0, 4)
        })
    }
    // A busca tem prioridade. O pedido assíncrono só sai depois da pausa na digitação.
    Timer { id: espera; interval: c.pesquisa ? 260 : 140; onTriggered: c.conferir() }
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
            // Se a leitura falhou, tentar de novo ao receber foco, fora da digitação.
            if (!c.ativo || c.pesquisa)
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

    function valorDaSugestao(s) {
        return alvo.maiusculas ? s.texto.toUpperCase() : s.texto
    }
    function cabe(s) {
        return editor.maximumLength === undefined
            || editor.text.length - s.fim + s.inicio + valorDaSugestao(s).length <= editor.maximumLength
    }
    function opcaoInteira(i) {
        opcoesLayout.forceLayout()
        const item = alternativas.itemAt(i)
        return item && item.inteira
    }
    // Passo zero confere a seleção depois que as legendas ganham tamanho.
    function selecionar(passo) {
        if (!aberto || vista.moving)
            return false
        opcoesLayout.forceLayout()
        const n = lista.length
        let i = atual < 0 ? (passo < 0 ? n - 1 : 0) : atual + passo
        for (let j = 0; j < n; ++j) {
            i = (i + n) % n
            const item = alternativas.itemAt(i)
            if (item?.legivel) {
                vista.mostrar(item)
                if (item.inteira) {
                    atual = i
                    return true
                }
            }
            i += passo || 1
        }
        atual = -1
        return false
    }
    function aceitar(i) {
        if (!aberto || !lista[i] || !cabe(lista[i]) || !opcaoInteira(i))
            return false
        const s = lista[i]
        const valor = valorDaSugestao(s)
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
        return true
    }
    function tecla(k, modificadores, sondar) {
        if (!aberto || modificadores !== Qt.NoModifier)
            return false
        if (k === Qt.Key_Escape && !balao.enabled) {
            if (!sondar)
                agendar(false)
            return false
        }
        if (sondar)
            return k === Qt.Key_Escape
        const s = lista[atual]
        if (k === Qt.Key_Left || k === Qt.Key_Right) {
            // A primeira seta para a direita no fim do texto entra nas sugestões.
            // Até lá as duas setas continuam movendo o cursor da pesquisa.
            if (pesquisa && !escolhida) {
                if (k !== Qt.Key_Right || editor.cursorPosition !== editor.text.length)
                    return false
                if (!selecionar(0))
                    return false
                escolhaNaBusca = atual
                return true
            }
            const mudou = selecionar(k === Qt.Key_Right ? 1 : -1)
            if (pesquisa)
                escolhaNaBusca = mudou ? atual : -1
            return mudou
        }
        // Na pesquisa as setas verticais percorrem os resultados. O destaque inicial
        // do balão não autoriza substituir a palavra quando se muda de campo.
        if (pesquisa && (k === Qt.Key_Down || k === Qt.Key_Return || k === Qt.Key_Enter
                         || ((k === Qt.Key_Tab || k === Qt.Key_Up) && !escolhida))) {
            agendar(false)
            return false
        }
        if (k === Qt.Key_Tab || k === Qt.Key_Up) {
            // Se o balão foi redimensionado, só a escolha original pode ser aceita.
            if (pesquisa)
                return aceitar(escolhaNaBusca)
            opcoesLayout.forceLayout()
            vista.marcarVisivel()
            return aceitar(atual)
        }
        if ((k === Qt.Key_Down && balao.enabled) || k === Qt.Key_Escape) {
            const esquecer = !pesquisa && k === Qt.Key_Escape && s && s.aprendida && s.chave && opcaoInteira(atual)
            agendar(false)
            if (esquecer) {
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
        enabled: opcoesLayout.implicitHeight > 0
        focus: false
        closePolicy: Popup.NoAutoClose
        margins: 0
        readonly property color fundoTema: Tema.selecao
        readonly property color selecaoTema: Tema.comporSobre(
            Qt.rgba(Tema.cartao.r, Tema.cartao.g, Tema.cartao.b, 0.38), fundoTema)
        readonly property Item camada: c.aberto ? c.Overlay.overlay : null
        readonly property real larguraJanela: camada ? camada.width : Tema.largura
        readonly property rect lugar: camada ? ServicosDaTela.lugarParaAbrir(camada) : Qt.rect(0, 0, Tema.largura, Tema.altura)
        readonly property int margem: Tema.sombraLeve.desfoque
        readonly property int queda: 2 * Tema.sombraLeve.desce
        readonly property int bico: 12

        // A posição também muda quando um ancestral rola sem mover o cursor.
        readonly property point origem: {
            let x = 0, y = 0
            if (c.aberto) {
                let p = c
                while (p) {
                    x += p.x
                    y += p.y
                    p = p.parent
                }
            }
            return Qt.point(x, y)
        }
        readonly property rect trecho: {
            if (!c.aberto || !c.lista.length)
                return Qt.rect(0, 0, 0, 0)
            const e = c.editor
            const alvo = c.palavra || c.lista[0]
            const a = e.positionToRectangle(alvo.inicio)
            const b = e.positionToRectangle(alvo.fim)
            const pos = e.positionToRectangle(e.cursorPosition)
            const cursor = e.cursorRectangle
            return Qt.rect(a.x + cursor.x - pos.x, a.y + cursor.y - pos.y, 0, b.y + b.height - a.y)
        }

        // A medida usa a mesma letra da legenda. Cada opção traz metade do vão de cada lado.
        FontMetrics {
            id: medidas
            font.family: Tema.texto
            font.pixelSize: 18
            font.weight: Font.Bold
        }
        readonly property var larguras: c.lista.map(s => Math.max(48, Math.ceil(medidas.advanceWidth(s.texto)) + 32))
        readonly property int soma: larguras.reduce((a, b) => a + b, 0)
        readonly property int maior: Math.max(48, ...larguras)
        readonly property int limite: Math.max(1, larguraJanela - 2 * margem - 16)
        readonly property int colunas: soma <= limite ? Math.max(1, larguras.length) : 2 * maior <= limite ? 2 : 1
        readonly property bool emLinha: colunas === larguras.length
        leftPadding: 8
        rightPadding: 8
        width: Math.min(limite, emLinha ? soma : colunas * maior) + leftPadding + rightPadding
        x: {
            const borda = larguraJanela - margem - width
            const palavra = origem.x + trecho.x
            const direita = palavra > larguraJanela / 2
            let inicio = palavra - (direita ? width - 12 : 12)
            // Respeita o campo enquanto couber. Num campo estreito à direita a janela tem precedência.
            if (origem.x <= borda) {
                if (c.palavra && c.palavra.inicio === 0)
                    inicio = origem.x
                inicio = Math.max(origem.x, Math.min(inicio, origem.x + Math.max(0, c.width - width)))
            }
            return Math.round(Math.max(margem, Math.min(inicio, borda))) - origem.x
        }

        // Preserva todas as linhas da palavra e reserva o alcance da sombra na borda da janela, ou na do vão.
        readonly property real topo: Math.floor(origem.y + trecho.y) - 4
        readonly property real base: Math.ceil(origem.y + trecho.y + trecho.height) + 4
        readonly property real acima: topo - lugar.y - margem + queda
        readonly property real abaixo: lugar.y + lugar.height - base - margem - queda
        readonly property int respiro: emLinha ? 5 : 2
        readonly property int teto: Math.max(1, Math.floor(Math.max(acima, abaixo)) - bico - 2 * respiro)
        // Se a coluna inteira não cabe, a rolagem para em opções inteiras.
        readonly property int passo: {
            if (colunas !== 1)
                return 0
            let total = 0, maiorAltura = 0
            for (let i = 0; i < alternativas.count; ++i) {
                const item = alternativas.itemAt(i)
                if (item?.cabeNoBalao) {
                    total += item.implicitHeight
                    maiorAltura = Math.max(maiorAltura, item.implicitHeight)
                }
            }
            return total > teto && maiorAltura <= teto ? maiorAltura : 0
        }
        readonly property int alturaUtil: passo ? Math.floor(teto / passo) * passo : teto
        height: Math.min(opcoesLayout.implicitHeight, alturaUtil) + bico + 2 * respiro
        readonly property bool embaixo: height > acima && abaixo > acima
        topPadding: respiro + (embaixo ? bico : 0)
        bottomPadding: respiro + (embaixo ? 0 : bico)
        y: (embaixo ? base : topo - height) - origem.y

        background: Item {
            objectName: "balaoCorretor"
            visible: balao.enabled
            Rectangle {
                objectName: "corpoDoBalao"
                width: parent.width
                height: parent.height - balao.bico
                y: balao.embaixo ? balao.bico : 0
                radius: Math.min(height / 2, 26)
                color: balao.fundoTema
                Sombra {
                    objectName: "sombraDoBalao"
                    jeito: Tema.sombraLeve
                    transform: Translate { y: Tema.sombraLeve.desce }
                }
            }
            Item {
                id: ponta
                objectName: "pontaCorretor"
                width: 20
                height: balao.bico
                x: Math.max(4, Math.min(parent.width - 4, balao.trecho.x - balao.x)) - width / 2
                y: balao.embaixo ? 0 : parent.height - height
                readonly property bool direita: x + width / 2 > parent.width / 2
                transform: Scale {
                    origin.x: ponta.width / 2
                    xScale: ponta.direita ? -1 : 1
                }
                Canvas {
                    id: curva
                    antialiasing: true
                    width: 28
                    height: 28
                    x: ponta.width / 2 - 2
                    y: balao.embaixo ? 0 : ponta.height - height
                    transform: Scale {
                        origin.x: curva.width / 2
                        origin.y: curva.height / 2
                        yScale: balao.embaixo ? -1 : 1
                    }
                    readonly property color tinta: balao.fundoTema
                    onTintaChanged: requestPaint()
                    onVisibleChanged: if (visible) requestPaint()
                    onPaint: {
                        const p = getContext("2d")
                        p.clearRect(0, 0, width, height)
                        p.fillStyle = tinta
                        p.beginPath()
                        p.moveTo(5, 0)
                        p.bezierCurveTo(7, 17, 0, 26, 2, 27)
                        p.bezierCurveTo(4, 29, 15, 16, 26, 15)
                        p.lineTo(26, 0)
                        p.closePath()
                        p.fill()
                    }
                }
            }
        }
        contentItem: Flickable {
            ArrastoLista { id: arrasto }
            id: vista
            clip: true
            contentWidth: width
            contentHeight: opcoesLayout.implicitHeight
            boundsBehavior: Flickable.StopAtBounds
            interactive: contentHeight > height
            onMovementEnded: alinhar()
            // ArrastoLista pode mudar contentY na soltura sem emitir movementEnded.
            onContentYChanged: if (!moving) alinhar()
            function alinhar() {
                const h = balao.passo
                if (h && c.aberto) {
                    const primeira = Math.max(0, Math.min(c.lista.length - 1, Math.round(contentY / h)))
                    if (contentY !== primeira * h)
                        contentY = primeira * h
                }
                marcarVisivel()
            }
            function marcarVisivel() {
                if (c.aberto && !alternativas.itemAt(c.atual)?.inteira)
                    c.atual = c.lista.findIndex((_, i) => alternativas.itemAt(i)?.inteira)
            }
            function mostrar(item) {
                if (item.y < contentY)
                    contentY = item.y
                else if (item.y + item.height > contentY + height)
                    contentY = item.y + item.height - height
            }
            onHeightChanged: Qt.callLater(c.selecionar, 0)
            onContentHeightChanged: Qt.callLater(c.selecionar, 0)
            Grid {
                id: opcoesLayout
                columns: balao.colunas
                Repeater {
                    id: alternativas
                    model: c.lista
                    delegate: Rectangle {
                        id: opcao
                        required property int index
                        required property var modelData
                        objectName: "sugestao" + index
                        width: balao.emLinha ? Math.min(balao.larguras[index] || 0, vista.width)
                                             : vista.width / balao.colunas
                        implicitHeight: Math.max(40, Tema.toqueMinimo,
                            Math.ceil(Math.max(legenda.height, legenda.contentHeight)) + 8)
                        // O Grid ignora opções ocultas. Meça pelo teto, independente da altura calculada pelo Grid.
                        readonly property bool cabeNoBalao: implicitHeight <= balao.teto && !legenda.truncated
                            && legenda.contentHeight > 0 && legenda.contentHeight <= legenda.height
                            && legenda.contentWidth <= legenda.width && c.cabe(modelData)
                        visible: cabeNoBalao
                        readonly property bool legivel: visible && height <= vista.height
                        onLegivelChanged: Qt.callLater(c.selecionar, 0)
                        readonly property bool inteira: legivel && !vista.moving && y >= vista.contentY
                            && y + height <= vista.contentY + vista.height
                        height: balao.passo || implicitHeight
                        radius: Math.min(height / 2, 22)
                        color: c.escolhida && index === c.atual ? balao.selecaoTema : balao.fundoTema
                        // A borda na cor do fundo recua o realce sem desenhar um traço.
                        border.width: c.escolhida && index === c.atual ? 2 : 0
                        border.color: balao.fundoTema
                        Accessible.role: Accessible.Button
                        Accessible.name: modelData.texto
                        Accessible.onPressAction: c.aceitar(index)
                        Text {
                            id: legenda
                            objectName: "legenda" + opcao.index
                            anchors.centerIn: parent
                            // Reserve espaço para a fração de pixel que a última letra pode ultrapassar após a quebra.
                            leftPadding: 1
                            rightPadding: 1
                            width: Math.max(leftPadding + rightPadding + 1, parent.width - 16)
                            height: Math.max(1, Math.min(natural.implicitHeight, balao.teto - 8))
                            verticalAlignment: Text.AlignVCenter
                            fontSizeMode: Text.Fit
                            minimumPixelSize: 11
                            text: opcao.modelData.texto
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            color: Tema.tintaNo(opcao.color, Tema.acao)
                            font: medidas.font
                            horizontalAlignment: Text.AlignHCenter
                        }
                        // Meça sem depender da altura da linha, que por sua vez depende da letra ajustada.
                        Text {
                            id: natural
                            visible: false
                            width: legenda.width - legenda.leftPadding - legenda.rightPadding
                            text: legenda.text
                            textFormat: Text.PlainText
                            wrapMode: Text.Wrap
                            font: medidas.font
                        }
                        MouseArea {
                            PointHandler { onGrabChanged: (t, p) => arrasto.observar(t, p) }
                            objectName: opcao.inteira && c.escolhida && c.atual === opcao.index ? "aceitarSugestao" + opcao.index : ""
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: c.aceitar(opcao.index)
                        }
                    }
                }
            }
        }
    }
}
