import QtQuick
import QtQuick.Templates as T

// O Qt instala o PointHandler no contentItem, inclusive no ScrollView.
// O arrasto nativo tem prioridade. Um único salto para fora da janela
// pode deixar a lista parada até a soltura.
PointHandler {
    id: gesto
    // O delegado de uma ListView pode ser cancelado durante a incubação.
    // Instale os vínculos com a área só depois da construção completa.
    property bool pronta: false
    readonly property Item area: pronta && parent ? parent.parent : null
    // Se a lista inteira cabe, a pressão deve chegar diretamente à externa.
    readonly property TravaRolagem interna: TravaRolagem {
        origem: {
            if (!gesto.area || gesto.area.contentHeight > gesto.area.height)
                return null
            for (let i = gesto.area.parent; i; i = i.parent)
                if (i instanceof Flickable && i.contentHeight > i.height)
                    return gesto.area
            return null
        }
    }
    // O Flickable em inércia pode receber a pressão antes dos filhos.
    // Observe a parada fora dele, inclusive sobre a máscara de um aviso.
    property bool contato: false
    onActiveChanged: contato = active
    // Consulte apenas os estados do alvo e de seus ancestrais. Ler visible
    // em todos os filhos avalia bindings de delegados ainda em incubação.
    function alcanca(item, p) {
        if (!item.visible || !item.enabled || !dentro(item, p))
            return false
        for (let pai = item.parent; pai && pai !== area; pai = pai.parent)
            if (pai.clip && !dentro(pai, p))
                return false
        return true
    }
    function protegida(item, p) {
        if (item instanceof ProtecaoAviso)
            return p ? alcanca(item, p) : item.visible && item.enabled
        for (const filho of item.children)
            if (protegida(filho, p))
                return true
        return false
    }
    function rolavel(item, p) {
        for (const filho of item.children) {
            const interna = rolavel(filho, p)
            if (interna)
                return interna
        }
        return item instanceof Flickable && alcanca(item, p) && item.interactive
               && item.contentHeight > item.height ? item : null
    }
    // Só a externa tem a captura passiva. O Qt pode esperar um segundo
    // movimento para iniciar o arrasto nativo, mesmo depois de um salto.
    // Até lá use o deslocamento absoluto, sem somá-lo ao arrasto nativo.
    readonly property Connections transferencia: Connections {
        property PointHandler origem
        target: origem
        property real inicio
        property bool deslocou
        function onPointChanged() {
            if (!origem || !origem.active || !gesto.enabled)
                return
            const p = origem.point
            const dy = p.scenePressPosition.y - p.scenePosition.y
            if (!deslocou && Math.abs(dy) <= Math.max(gesto.dragThreshold,
                    Math.abs(p.scenePressPosition.x - p.scenePosition.x)))
                return
            deslocou = true
            parada.ultima = Date.now()
            const lista = gesto.area
            const fim = lista.originY + lista.contentHeight - lista.height
            lista.contentY = Math.max(lista.originY, Math.min(fim, inicio + dy))
        }
        function onActiveChanged() {
            if (!origem || origem.active)
                return
            origem = null
            if (deslocou)
                parada.absorver = false
        }
    }
    function absorverParada(observador) {
        transferencia.inicio = area.contentY
        transferencia.deslocou = false
        transferencia.origem = observador
        parada.ultima = 0
        parada.recebida = true
        parada.absorver = true
    }
    readonly property Item retomada: Item {
        id: quadro
        parent: {
            if (gesto.area && gesto.area.visible && (parada.pressionada || (gesto.enabled && gesto.area.flicking))) {
                for (let i = gesto.area.parent; i; i = i.parent) {
                    if (i instanceof Flickable)
                        return i.contentItem
                    if (i.parent && i.parent === gesto.area.T.Overlay.overlay)
                        return i
                }
                return gesto.area.Window.contentItem
            }
            return null
        }
        anchors.fill: parent
        z: 100
        containmentMask: QtObject {
            function contains(p: point): bool {
                const lista = gesto.area
                return !!lista && lista.contains(lista.mapFromItem(quadro, p))
            }
        }
        PointHandler {
            id: parada
            property bool pressionada: false
            property bool absorver: false
            property bool protegida: false
            property bool transferida: false
            property bool recebida: false
            property double ultima: 0
            onAbsorverChanged: {
                if (!absorver) {
                    gesto.transferencia.origem = null
                    if (!arrastando)
                        recebida = false
                }
            }
            readonly property bool visivel: !!gesto.area && gesto.area.visible
                                            && gesto.area.Window.visibility !== Window.Hidden
            onVisivelChanged: {
                if (!visivel)
                    gesto.contato = false
                else
                    interrompida = false
            }
            readonly property bool disponivel: visivel && gesto.area.Window.active
            // O item de conteúdo muda com a janela, mesmo quando as duas estão ocultas.
            readonly property Item conteudoAtual: gesto.area ? gesto.area.Window.contentItem : null
            onConteudoAtualChanged: {
                gesto.contato = false
                liberar()
            }
            property bool interrompida: false
            onDisponivelChanged: {
                if (!disponivel && (pressionada || recebida)) {
                    interrompida = true
                    liberar()
                } else if (disponivel) {
                    interrompida = false
                }
            }
            onGrabChanged: (t, p) => {
                if (t === PointerDevice.CancelGrabPassive)
                    liberar()
            }
            readonly property bool arrastando: !!gesto.area && gesto.area.dragging
            onArrastandoChanged: if (arrastando) absorver = false
            function liberar() {
                recebida = false
                pressionada = false
                absorver = false
                transferida = false
                protegida = false
            }
            acceptedButtons: Qt.LeftButton
            onActiveChanged: {
                if (active && gesto.dentro(gesto.area, point.scenePosition)) {
                    pressionada = true
                    const lista = gesto.area
                    if (gesto.dentro(lista.T.ScrollBar.vertical, point.scenePosition)
                            || gesto.dentro(lista.T.ScrollBar.horizontal, point.scenePosition))
                        return
                    protegida = gesto.protegida(gesto.area.contentItem, point.scenePosition)
                    // A interna usa a própria área de absorção. Não mova a
                    // MouseArea nem guarde referências a outra lista.
                    const interna = protegida ? null : gesto.rolavel(lista.contentItem, point.scenePosition)
                    // A barra da interna move a própria lista no sentido do
                    // puxão. Transferir o gesto inverteria o movimento.
                    if (interna && (gesto.dentro(interna.T.ScrollBar.vertical, point.scenePosition)
                            || gesto.dentro(interna.T.ScrollBar.horizontal, point.scenePosition))) {
                        gesto.area.cancelFlick()
                        return
                    }
                    if (interna) {
                        for (const item of interna.contentItem.data) {
                            if (item && item.absorverParada !== undefined) {
                                transferida = true
                                item.absorverParada(parada)
                                break
                            }
                        }
                    }
                    absorver = !protegida && !transferida && point.device.type !== PointerDevice.TouchScreen
                    if (absorver || protegida || transferida)
                        gesto.area.cancelFlick()
                } else {
                    pressionada = false
                    transferida = false
                    protegida = false
                }
            }
        }
        // Um arrasto que já parou antes de soltar não é um arremesso.
        // Alguns dispositivos ainda enviam velocidade na soltura.
        Connections {
            target: gesto.area
            function onFlickStarted() {
                if (parada.recebida && parada.ultima && Date.now() - parada.ultima >= 80)
                    gesto.area.cancelFlick()
            }
            function onMovementEnded() { parada.recebida = false }
        }
        TravaRolagem {
            ancestrais: true
            origem: parada.protegida || parada.transferida ? gesto.area : null
        }
    }
    // Sem soltura na janela, o Qt 6.8 ainda guarda a pressão adiada.
    // Cancele também a captura nativa e restaure o binding ao reaparecer.
    readonly property Binding cancelar: Binding {
        target: gesto.area
        property: "enabled"
        value: false
        when: parada.interrompida
    }
    readonly property Binding adiar: Binding {
        target: gesto.area
        property: "pressDelay"
        value: Math.max(1, Qt.styleHints.mousePressAndHoldInterval)
        when: (parada.pressionada || parada.recebida) && parada.absorver
    }
    readonly property MouseArea paradaDoMouse: MouseArea {
        parent: gesto.area
        anchors.fill: parent
        z: 100
        // Durante a inércia, arme a máscara só se houver um aviso visível.
        // O teste da posição fica para a pressão.
        visible: parada.absorver || parada.protegida
                 || (!!gesto.area && gesto.area.flicking && gesto.protegida(gesto.area.contentItem, null))
        containmentMask: QtObject {
            function contains(p: point): bool {
                if (parada.absorver || parada.protegida)
                    return true
                const lista = gesto.area
                return !!lista && lista.contains(p)
                    && gesto.protegida(lista.contentItem, lista.mapToItem(null, p))
            }
        }
        // O Qt pode reenviar o clique depois de parada.active ficar falso,
        // durante a própria soltura. Encerre a absorção no mesmo evento.
        onReleased: parada.absorver = false
        onCanceled: parada.absorver = false
        acceptedButtons: Qt.LeftButton
    }
    // A lista que recebeu a pressão conserva o gesto até a soltura,
    // mesmo no limite. As demais recuperam a expressão de interactive.
    readonly property TravaRolagem externas: TravaRolagem {
        ancestrais: true
        origem: (gesto.contato || parada.pressionada) && gesto.enabled && gesto.area && gesto.area.contentHeight > gesto.area.height
                ? gesto.area.parent : null
    }
    Component.onCompleted: {
        pronta = true
        area.synchronousDrag = true
    }
    readonly property bool movendo: !!area && area.moving
    readonly property real posicao: area ? area.contentY : 0
    onMovendoChanged: recuperar = false
    onPosicaoChanged: {
        recuperar = false
        if (parada.recebida)
            parada.ultima = Date.now()
    }
    enabled: !!area && area.interactive
    acceptedButtons: Qt.LeftButton
    property bool recuperar: false
    onEnabledChanged: recuperar = false

    function dentro(i, p) {
        return i && i.visible && i.contains(i.mapFromItem(null, p))
    }
    // Só o intervalo entre duas linhas pertence à lista, nunca cabeçalho ou rodapé.
    function conteudo(p) {
        const lista = gesto.parent.parent
        if (!lista.contains(lista.mapFromItem(null, p)) || lista.moving || lista.contentHeight <= lista.height)
            return false
        if (dentro(lista.T.ScrollBar.vertical, p) || dentro(lista.T.ScrollBar.horizontal, p))
            return false
        if (lista.indexAt !== undefined) {
            const q = lista.contentItem.mapFromItem(null, p)
            if (lista.indexAt(q.x, q.y) < 0 && !(lista.spacing > 0
                && lista.indexAt(q.x, q.y - lista.spacing) >= 0
                && lista.indexAt(q.x, q.y + lista.spacing) >= 0))
                return false
        }
        let i = lista.contentItem
        while (i) {
            const r = i.mapFromItem(null, p)
            i = i.childAt(r.x, r.y)
            if ((i && i.objectName === "cartaoNotificacao") || (i instanceof Flickable && i.contentHeight > i.height) || i instanceof T.ScrollBar
                    || i instanceof TextInput
                    || i instanceof TextEdit || i instanceof T.ComboBox || i instanceof T.Button
                    || i instanceof T.CheckBox || (i && i.caixaDaLuz !== undefined))
                return false
        }
        return true
    }
    onGrabChanged: (t, p) => observar(t, p)

    // Um delegado que aceita a pressão encaminha aqui sua observação passiva.
    function observar(transicao, ponto) {
        if (!enabled)
            return
        const p = ponto.scenePressPosition
        if (transicao === PointerDevice.GrabPassive) {
            recuperar = conteudo(p)
            return
        }
        if (!gesto.parent)
            return
        const lista = gesto.parent.parent
        const antes = recuperar
        recuperar = false
        if (!antes || transicao !== PointerDevice.UngrabPassive || ponto.state !== EventPoint.Released
                || !lista || !lista.interactive || lista.moving)
            return
        const dy = p.y - ponto.scenePosition.y
        if (Math.abs(dy) <= Math.max(dragThreshold, Math.abs(p.x - ponto.scenePosition.x)))
            return
        const fim = lista.originY + lista.contentHeight - lista.height
        lista.contentY = Math.max(lista.originY, Math.min(fim, lista.contentY + dy))
    }
}
