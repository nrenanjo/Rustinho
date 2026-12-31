import QtQuick
import rustinho

// O que aparece dentro do abismo: até três pílulas à vista, da mais antiga (em cima) para a mais nova. Havendo mais,
// a beirada da vizinha aparece em cima ou embaixo, e a lista rola com a roda ou arrastando. Embaixo delas, fora da parte que
// rola, ficam as presas: o que dura e não é aviso (o modo seguro e a frase da guia). Quem parte a tela é a TelaPartida, e quem
// decide a vez de cada aviso é a FilaDoAbismo.
Item {
    id: abismo
    objectName: "abismoDosAvisos"

    required property FilaDoAbismo fila
    // Até quanto a lista pode crescer nesta janela.
    property real alturaMaxima: 236
    // As presas: cada uma é sempre a mesma pílula, à vista enquanto tem texto. Nem o clique nem o tempo a tiram.
    property string situacao: ""
    property string botaoDaSituacao: ""
    signal acionouSituacao()
    property string fraseDaGuia: ""
    property string tipoDaGuia: "acao"
    property real opacidadeDaGuia: 1
    // Aberto e sem se mexer: só assim o tempo conta.
    property bool parado: false
    // Uma tela de espera por cima, a janela minimizada: o tempo também para.
    property bool pausado: false
    // O programa está esperando ou fechando: nenhum clique vale aqui, como na tela.
    property bool travado: false

    readonly property real folga: 18
    readonly property real entre: 10
    readonly property real beirada: 8
    // A seta do vão fica no canto de cima, à esquerda, e só com o que é fixo (dono, 30/12/2026): o aviso se fecha com o clique.
    // Sem lugar ao lado das pílulas, ela ganha uma faixa em cima delas. Com uma janelinha no vão, a seta é a dela.
    property bool comSeta: false
    // Não há para onde voltar: ela fica no lugar, apagada.
    property bool setaVale: true
    readonly property real ladoDaSeta: Tema.margem + Tema.medida.setaJanelinha + Tema.e4
    readonly property bool setaEmCima: width - 2 * ladoDaSeta < 420
    readonly property real faixaDaSeta: comSeta && setaEmCima ? Tema.medida.setaJanelinha + Tema.e2 : 0
    readonly property real larguraMaxima: Math.min(setaEmCima ? width - 28 : width - 2 * ladoDaSeta, 880)
    signal voltar()
    // Um clique em qualquer parte do vão fecha os temporários que estão à vista (dono, 30/12/2026). Os outros se fecham um a um,
    // cada um no clique dele: assim ninguém dispensa junto o que ainda precisa ver.
    signal tocado()
    signal devolverFoco()
    property bool comJanelinha: false
    readonly property bool temTemporario: fila.passageiros > 0
    function tocar() {
        for (const chave of aVista())
            if (fila.passaSozinho(chave))
                fila.sair(chave, "toque")
        tocado()
    }
    // O Esc da tela equivale à seta ou ao clique no preto. Se só restam avisos que exigem um clique próprio,
    // escolhe um sem dispensar: Tab muda a escolha e Enter ou espaço clica só nela.
    function escapar() {
        if (travado || comJanelinha || !parado || assentando)
            return
        if (comSeta && setaVale) {
            voltar()
            return
        }
        const visiveis = aVista()
        if (fraseDaGuia !== "" || visiveis.some(c => fila.passaSozinho(c)))
            tocar()
        else if (visiveis.length)
            pilulasVivas().find(p => p.chave === visiveis[0]).forceActiveFocus(Qt.TabFocusReason)
    }
    component Preto: MouseArea {
        cursorShape: abismo.temTemporario ? Qt.PointingHandCursor : Qt.ArrowCursor
        onClicked: abismo.tocar()
    }
    Preto { anchors.fill: parent }

    // Uma largura só para todas: a da maior frase, para a pilha não sair torta.
    property real larguraDasPilulas: 0
    // As alturas de quem vale, na ordem, e quantas cabem à vista (de uma a três).
    property var alturas: []
    readonly property int cabem: {
        for (let n = Math.min(3, alturas.length); n > 1; --n)
            if (maiorJanela(n) + 2 * folga + faixaDaSeta <= alturaMaxima)
                return n
        return Math.min(1, alturas.length)
    }
    function maiorJanela(n) {
        let maior = 0
        for (let i = 0; i + n <= alturas.length; ++i) {
            let soma = (n - 1) * entre
            for (let j = i; j < i + n; ++j)
                soma += alturas[j]
            maior = Math.max(maior, soma)
        }
        return maior
    }
    // A altura que a lista pede, com as folgas dela e a faixa da seta. Vazia, zero.
    readonly property real alturaDosAvisos: cabem === 0 ? 0 : Math.min(alturaMaxima, maiorJanela(cabem) + 2 * folga + faixaDaSeta)
    // A altura do vão inteiro. Sem lista e sem presas, zero: o abismo fecha.
    readonly property bool comPresas: colunaDasPresas.height > 0
    readonly property real lugarDasPresas: alturaDosAvisos > 0 ? alturaDosAvisos : faixaDaSeta + folga
    readonly property real alturaDasPresas: comPresas ? colunaDasPresas.height + folga : 0
    readonly property real alturaPedida: comPresas ? lugarDasPresas + alturaDasPresas : alturaDosAvisos
    // Fechando, a lista continua do tamanho em que estava: a última pílula não encolhe junto com o vão.
    property real alturaDaLista: 0
    onAlturaDosAvisosChanged: if (alturaDosAvisos > 0) alturaDaLista = alturaDosAvisos - faixaDaSeta
    function presas() {
        return [daSituacao.pilula, daGuia.pilula].filter(p => p !== null)
    }
    readonly property real naturalDasPresas: Math.max(daSituacao.larguraNatural, daGuia.larguraNatural)
    onNaturalDasPresasChanged: Qt.callLater(medir)
    // O Qt 6.12 ainda pode entregar uma medição adiada depois de desmontar os filhos.
    property bool desmontando: false
    Component.onDestruction: desmontando = true

    function pilulasVivas() {
        const lista = []
        for (let i = 0; i < repetidor.count; ++i) {
            const p = repetidor.itemAt(i)
            if (p && !p.saindo)
                lista.push(p)
        }
        return lista
    }
    function medir() {
        if (desmontando)
            return
        const vivas = pilulasVivas()
        // Uma está se apagando e ainda ocupa o lugar dela. Até ela sair, nada muda de tamanho nem de lugar: o vão encolheria
        // antes e cortaria as que ficam.
        if (vivas.length > 0 && vivas.length < repetidor.count)
            return
        let largura = Math.max(Math.min(420, larguraMaxima), Math.min(larguraMaxima, naturalDasPresas))
        for (const p of vivas)
            largura = Math.max(largura, Math.min(larguraMaxima, p.larguraNatural))
        if (vivas.length > 0)
            larguraDasPilulas = largura
        const novas = vivas.map(p => p.height)
        if (novas.join() !== alturas.join())
            alturas = novas
        if (_chegou !== 0) {
            const chave = _chegou
            _chegou = 0
            mostrar(chave)
        }
        acertar()
    }
    onLarguraMaximaChanged: medir()
    // O último que chegou e ainda não foi posto à vista.
    property int _chegou: 0

    // ---- Qual está à vista ----
    // A primeira das que estão à vista, contada entre as que valem.
    property int primeira: 0
    // A que é mais alta que o vão: até onde a pessoa já a leu. Vale enquanto ela existir, também se outra passar na frente.
    property var _lida: ({ chave: 0, ate: 0 })
    function lugarDe(i) {
        let y = 0
        for (let j = 0; j < i; ++j)
            y += alturas[j] + entre
        return y
    }
    // O preto em cima da que está na posição `i`: as que cabem ficam no meio da lista, e da vizinha aparece só a beirada, também
    // quando elas têm alturas diferentes.
    function folgaEmCima(i) {
        return i < 0 || i >= alturas.length ? folga
             : Math.max(folga, (alturaDaLista - lugarDe(Math.min(alturas.length, i + cabem)) + entre + lugarDe(i)) / 2)
    }
    // Quanto da pílula fica de fora do vão.
    function sobraDe(i) {
        return i < alturas.length ? Math.max(0, alturas[i] + 2 * folga - alturaDaLista) : 0
    }
    function acertar() {
        primeira = Math.max(0, Math.min(primeira, alturas.length - cabem))
        const p = pilulasVivas()[primeira]
        const dentro = p && p.chave === _lida.chave ? Math.min(_lida.ate, sobraDe(primeira)) : 0
        const y = alturas.length === 0 ? rolagem.contentY : lugarDe(primeira) - folgaEmCima(primeira) + dentro
        if (rolagem.moving || Math.abs(y - (deslizar.running ? deslizar.to : rolagem.contentY)) < 0.5)
            return
        deslizar.stop()
        if (!parado) {
            rolagem.contentY = y
        } else {
            deslizar.to = y
            deslizar.start()
        }
    }
    // Chegou um: a lista vai até ele. Só não esconde um erro que está à vista, a não ser por outro erro ou quando nenhum dos
    // que estão com ele vai dar lugar: o que passa sozinho só conta o tempo à vista, e não sairia nunca.
    function mostrar(chave) {
        const chaves = fila.vivas()
        const i = chaves.indexOf(chave)
        if (i < 0 || rolagem.moving)
            return
        const n = Math.max(1, Math.min(3, cabem, chaves.length))
        if (i < primeira) {
            primeira = i
        } else if (i > primeira + n - 1) {
            let nova = i - n + 1
            if (fila.dizer(chave).tipo !== "erro") {
                for (let j = primeira; j < nova; ++j)
                    if (fila.dizer(chaves[j]).tipo === "erro" && chaves.slice(j, j + n).some(c => fila.passaSozinho(c)))
                        nova = j
            }
            primeira = nova
        }
    }
    Connections {
        target: abismo.fila
        function onChegou(chave) {
            abismo._chegou = chave
            Qt.callLater(abismo.medir)
        }
        function onTotalChanged() {
            assentar.restart()
            Qt.callLater(abismo.medir)
        }
    }
    Component.onCompleted: medir()

    function rolarAte(i) {
        primeira = Math.max(0, Math.min(i, alturas.length - cabem))
        acertar()
    }
    // A roda do mouse vem direto da TelaPartida: com uma janelinha aberta, o Qt a engoliria antes.
    property real _roda: 0
    function rolar(angulo, pontos) {
        _roda += angulo !== 0 ? angulo : pontos * 2
        const passos = _roda > 0 ? Math.floor(_roda / 120) : Math.ceil(_roda / 120)
        if (passos === 0)
            return
        _roda -= passos * 120
        // A que é mais alta que o vão anda por dentro, de três em três linhas, antes de dar a vez à vizinha.
        const p = pilulasVivas()[primeira], sobra = sobraDe(primeira)
        if (p && cabem === 1 && sobra > 0) {
            const de = p.chave === _lida.chave ? Math.min(_lida.ate, sobra) : 0
            const ate = Math.max(0, Math.min(sobra, de - passos * 72))
            if (ate !== de) {
                _lida = { chave: p.chave, ate: ate }
                acertar()
                return
            }
        }
        rolarAte(primeira - passos)
    }

    // As que aparecem inteiras (ou, a que é mais alta que o vão, a que o ocupa).
    function aparece(p) {
        const de = rolagem.contentY, ate = de + rolagem.height
        return Math.min(ate, p.y + p.height) - Math.max(de, p.y) >= Math.min(p.height, rolagem.height - 2 * folga) - 1
    }
    function aVista() {
        return pilulasVivas().filter(aparece).map(p => p.chave)
    }
    Timer {
        id: relogio
        objectName: "relogioDoAbismo"
        property double ultimo: 0
        interval: 100
        repeat: true
        running: abismo.parado && !abismo.pausado && abismo.fila.passageiros > 0
        onRunningChanged: ultimo = Date.now()
        onTriggered: {
            // Com o programa ocupado, o relógio atrasa e a pessoa não vê nada andar: esse tempo não conta inteiro.
            const agora = Date.now(), ms = Math.max(0, Math.min(500, agora - ultimo))
            ultimo = agora
            if (!abismo.pilulasVivas().some(p => p.lendo) && !rolagem.moving)
                abismo.fila.andar(ms, abismo.aVista())
        }
    }

    // Uma pílula entrou, saiu ou a lista andou: o clique deste instante mirava a que estava ali antes. Ele não vai para
    // lugar nenhum (é a mesma regra dos cliques de quando a tela se parte, N6). Assim um clique duplo dispensa uma só.
    readonly property bool assentando: assentar.running
    Timer {
        id: assentar
        interval: 300
        onTriggered: abismo.medir()
    }
    onPrimeiraChanged: assentar.restart()
    Connections {
        target: abismo.fila.itens
        function onCountChanged() { assentar.restart() }
    }

    Item {
        y: abismo.faixaDaSeta
        width: parent.width
        height: (abismo.comPresas ? colunaDasPresas.y : parent.height) - y
        // As vizinhas que esperam embaixo não aparecem atrás das presas.
        clip: abismo.comPresas
        Flickable {
            id: rolagem
            objectName: "listaDosAvisos"
            width: parent.width
            height: abismo.alturaDaLista
            contentWidth: width
            contentHeight: coluna.height
            topMargin: abismo.folgaEmCima(0)
            bottomMargin: abismo.folgaEmCima(abismo.alturas.length - abismo.cabem)
            contentY: -abismo.folga
            boundsBehavior: Flickable.StopAtBounds
            flickableDirection: Flickable.VerticalFlick
            interactive: abismo.alturas.length > abismo.cabem || abismo.maiorJanela(1) + 2 * abismo.folga > height + 1
            onMovementEnded: {
                // Para na pílula mais perto, e não no meio dela.
                let melhor = 0
                for (let i = 0; i < abismo.alturas.length; ++i)
                    if (Math.abs(abismo.lugarDe(i) - abismo.folga - contentY) < Math.abs(abismo.lugarDe(melhor) - abismo.folga - contentY))
                        melhor = i
                // A que é mais alta que o vão fica onde a pessoa a deixou: ela está lendo o resto.
                if (abismo.sobraDe(melhor) > 1)
                    abismo._lida = { chave: abismo.pilulasVivas()[melhor].chave,
                                     ate: Math.max(0, contentY - abismo.lugarDe(melhor) + abismo.folga) }
                abismo.rolarAte(melhor)
            }
            NumberAnimation {
                id: deslizar
                target: rolagem
                property: "contentY"
                duration: Tema.duracaoPosicao(200)
                easing.type: Easing.OutCubic
            }

            // A lista que rola toma o clique para ela: o preto em volta das pílulas precisa do seu aqui dentro.
            Preto {
                y: -rolagem.topMargin
                width: rolagem.width
                height: Math.max(rolagem.height, coluna.height + rolagem.topMargin + rolagem.bottomMargin)
            }
            Column {
                id: coluna
                // No meio, e as pílulas sem âncora nenhuma: com ela, o Qt as muda de lugar aos saltos, sem o `move`.
                x: Math.round((rolagem.width - width) / 2)
                width: abismo.larguraDasPilulas
                // As que ficam já começaram a andar: só então o vão muda de altura, e nunca passa à frente delas.
                onPositioningComplete: Qt.callLater(abismo.medir)
                spacing: abismo.entre
                move: Transition {
                    enabled: !Tema.movimentoReduzido
                    NumberAnimation { properties: "y"; duration: 180; easing.type: Easing.OutCubic }
                }
                Repeater {
                    id: repetidor
                    model: abismo.fila.itens
                    delegate: PilulaDoAviso {
                        id: aviso
                        width: abismo.larguraDasPilulas
                        lugarDeAgora: abismo.fila.lugar
                        parada: abismo.parado
                        activeFocusOnTab: !passa && !saindo && !abismo.travado && !abismo.comJanelinha && abismo.aparece(aviso)
                        Keys.onPressed: e => {
                            if (e.key === Qt.Key_Escape) {
                                abismo.devolverFoco()
                            } else if (e.key === Qt.Key_Return || e.key === Qt.Key_Enter || e.key === Qt.Key_Space) {
                                if (!e.isAutoRepeat && activeFocusOnTab && parada && !abismo.assentando)
                                    dispensada()
                            } else {
                                return
                            }
                            e.accepted = true
                        }
                        Rectangle {
                            anchors.fill: parent
                            anchors.margins: -5
                            radius: aviso.radius + 5
                            visible: aviso.activeFocus
                            color: "transparent"
                            border.color: "white"
                            border.width: 2
                        }
                        onHeightChanged: Qt.callLater(abismo.medir)
                        onLarguraNaturalChanged: Qt.callLater(abismo.medir)
                        onDispensada: {
                            if (activeFocus)
                                abismo.devolverFoco()
                            // A beirada de uma vizinha: o clique a traz à vista. Ninguém dispensa o que não leu.
                            const chaves = abismo.fila.vivas()
                            if (abismo.aVista().includes(chave) && passa)
                                abismo.tocar()
                            else if (abismo.aVista().includes(chave))
                                abismo.fila.sair(chave, "toque")
                            else
                                abismo.rolarAte(chaves.indexOf(chave) < abismo.primeira ? chaves.indexOf(chave)
                                                                                        : chaves.indexOf(chave) - abismo.cabem + 1)
                        }
                        onAcionada: segundo => abismo.fila.agir(chave, segundo)
                        onApagou: abismo.fila.tirar(chave)
                    }
                }
            }
        }
    }
    // Sem Column: ela só diz a altura no quadro seguinte, e a guia precisa saber já que o vão vai andar.
    Item {
        id: colunaDasPresas
        x: Math.round((parent.width - width) / 2)
        y: abismo.lugarDasPresas
        width: Math.max(Math.min(420, abismo.larguraMaxima), Math.min(abismo.larguraMaxima, abismo.naturalDasPresas),
                        abismo.alturas.length > 0 ? Math.min(abismo.larguraMaxima, abismo.larguraDasPilulas) : 0)
        height: daGuia.height > 0 ? daGuia.y + daGuia.height : daSituacao.height
        // Chegou ou saiu um aviso: elas andam no passo do vão.
        Behavior on y {
            enabled: abismo.comPresas
            NumberAnimation { duration: Tema.duracaoPosicao(240); easing.type: Easing.OutCubic }
        }
        Presa {
            id: daSituacao
            texto: abismo.situacao
            tipo: "erro"
            botao: abismo.botaoDaSituacao
            onAcionada: abismo.acionouSituacao()
        }
        Presa {
            id: daGuia
            y: daSituacao.height > 0 ? daSituacao.height + abismo.entre : 0
            texto: abismo.fraseDaGuia
            tipo: abismo.tipoDaGuia
            opacity: abismo.opacidadeDaGuia
        }
    }
    component Presa: Item {
        id: daPresa
        property string texto: ""
        property string tipo: "acao"
        property string botao: ""
        readonly property Item pilula: conteudoDaPresa.item
        readonly property real larguraNatural: pilula ? pilula.larguraNatural : 0
        signal acionada()
        width: parent.width
        // (O Loader vazio guarda a altura que tinha.)
        height: pilula ? pilula.height : 0
        Loader {
            id: conteudoDaPresa
            active: daPresa.texto !== ""
            width: parent.width
            sourceComponent: PilulaDoAviso {
                presa: true
                chave: 0
                texto: daPresa.texto
                tipo: daPresa.tipo
                botao: daPresa.botao
                outro: ""
                lugar: ""
                vezes: 0
                saindo: false
                onAcionada: daPresa.acionada()
                onDispensada: abismo.tocar()
            }
        }
    }
    Seta {
        visible: abismo.comSeta
        enabled: abismo.setaVale && !abismo.travado
        opacity: enabled ? 1 : 0.4
        x: Tema.margem
        // O mesmo lugar da seta da janelinha (Painel).
        y: Tema.estreito ? Tema.e2 : Tema.e4
        tamanho: Tema.medida.setaJanelinha
        focusPolicy: Qt.TabFocus
        Keys.onEscapePressed: clicked()
        onClicked: {
            if (activeFocus)
                abismo.devolverFoco()
            abismo.voltar()
        }
    }
    MouseArea {
        objectName: "cliqueDeAntes"
        anchors.fill: parent
        visible: abismo.assentando || abismo.travado
        acceptedButtons: Qt.AllButtons
    }
}
