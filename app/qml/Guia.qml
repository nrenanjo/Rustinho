import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Templates as T
import rustinho

// Navegação guiada (0.9.16; movimento, recorte S-3 e persistência NCG-2 na 0.9.19-dev.1):
// - Destaque: véu suave e luz difusa recortados à área rolável (S-3 / MG-11),
//   sem vazar sobre cabeçalho, pílulas ou barra superior. Só entra por esmaecimento
//   após a rolagem concluir (MG-3 / MG-14); o foco é aplicado só depois (MG-15).
// - Zero Timer de 60 ms (H25): acompanha por sinais (Connections) e FrameAnimation
//   ligado apenas enquanto há movimento ou transição ativa (0% CPU em repouso).
// - Destaque preso ao registro (MG-5): durante recarga de lista, congela o retângulo
//   e desliza suavemente até o novo item (ou esmaece para fora se o item sumiu).
// - A frase (dono, 29/12/2026) é uma pílula presa no abismo, que o Main mostra com o texto daqui. O cartão do alto
//   (Notificacao) ficou de reserva, para quando não há vão. Persistente (NCG-2), ela não some sozinha.
// - Uma ordem só: a frase, o vão parado, a rolagem, o vão fora da frente do campo, a luz e, com ela toda acesa, o cursor.
//   No fim, a frase e a luz se apagam juntas (`encerrar`).
Item {
    id: guia
    anchors.fill: parent
    z: 1400

    // A frase sai no abismo, e não no cartão do alto.
    property bool noVao: false
    // Roda `f` com o vão parado: já, e devolve true, ou quando ele parar. Sem vão, é sempre já.
    property var quandoOVaoParar: f => { f(); return true }
    // O campo já está no lugar dele, ainda sem a luz: é a vez de o vão sair da frente.
    signal chegouAoCampo()
    // Espaço que a orientação ocupa no alto (o Main desce as telas por ele).
    readonly property real alturaNoAlto: temAviso && !noVao && notificacao.item ? notificacao.item.height + 2 * espaco : 0
    // Onde começa (abaixo da faixa do modo seguro, se houver).
    property real topo: 0
    readonly property real espaco: 12

    property Item alvo: null
    property Item areaRolagem: null
    // Retângulo do alvo nesta camada (sempre em sincronia com o quadro).
    property rect area: Qt.rect(0, 0, 0, 0)
    // Retângulo de recorte S-3 (área rolável ou área abaixo da orientação).
    property rect recorte: Qt.rect(0, 0, width, height)
    property real opacidadeDestaque: 0
    property real opacidadeAlvo: 0
    property real opacidadeInicio: 0
    property real opacidadeInicioMs: 0
    property bool animandoOpacidade: false
    property bool aguardandoChegada: false
    // O campo já está no lugar, e o cursor ainda não entrou nele.
    property bool chegadaDiretaPendente: false
    property var _aoAcender: null
    // A pessoa rolou com a mão depois de a luz chegar: ninguém a puxa de volta.
    property bool _rolouAMao: false
    // Uma chegada pertence ao atendimento que iniciou a orientação.
    // O campo pode continuar vivo quando a janela já mudou.
    Connections {
        target: ServicosDaTela
        function onGeracaoChanged() {
            if (guia.aguardandoChegada || guia.chegadaDiretaPendente)
                guia.semDestaque(true)
        }
    }
    property bool recarregandoLista: false
    property bool deslizandoRegistro: false
    property rect areaDe: Qt.rect(0, 0, 0, 0)
    property rect areaPara: Qt.rect(0, 0, 0, 0)
    property real deslizeInicioMs: 0
    property int _tokenDestaque: 0

    readonly property bool destacando: opacidadeDestaque > 0.005 && area.width > 0
    readonly property real folga: 8

    // 016 T077 (pedido do dono, 09/12/2026, com a imagem de referência): todos os campos que faltam acesos ao mesmo
    // tempo, cada um com o contorno magenta e a luz difusa do padrão do Rustinho (a mesma da barra de pesquisa:
    // Tema.buscaLuz, que cai aos poucos até Tema.buscaAlcance px). `alvo` continua sendo o que guia a rolagem e o
    // movimento; `pecas` são os itens acesos (vazio = só o alvo). Um campo (Campo, Selecao) informa a caixa desenhada
    // (`caixaDaLuz`), e a luz abraça a caixa, sem o rótulo; os outros itens (linhas, cartões) ganham a folga em volta.
    property var pecas: []
    // Os retângulos acesos nesta camada (um por peça à vista).
    property var luzes: []
    readonly property real passoLuz: 2
    readonly property int aneisLuz: Math.ceil(Tema.buscaAlcance / passoLuz)
    readonly property real forcaLuz: 0.85
    // O véu em pedaços: a janela toda menos os furos das luzes (recortados à área rolável, S-3).
    readonly property var pedacosVeu: _pedacosDoVeu(luzes, recorte, width, height)

    function _retDaPeca(it) {
        if (!it || !it.visible || it.width <= 0 || it.height <= 0)
            return null
        const caixa = it.caixaDaLuz !== undefined && it.caixaDaLuz && it.caixaDaLuz.width > 0 ? it.caixaDaLuz : null
        const base = caixa || it
        const f = caixa ? 0 : folga
        const p = base.mapToItem(guia, 0, 0)
        return Qt.rect(p.x - f, p.y - f, base.width + 2 * f, base.height + 2 * f)
    }
    function _atualizarLuzes() {
        if (recarregandoLista || deslizandoRegistro || aguardandoChegada) {
            luzes = area.width > 0 ? [area] : []
            return
        }
        const lista = pecas.length > 0 ? pecas : (alvo ? [alvo] : [])
        const l = []
        for (let i = 0; i < lista.length; i++) {
            const r = _retDaPeca(lista[i])
            if (r)
                l.push(r)
        }
        luzes = l.length > 0 ? l : (area.width > 0 ? [area] : [])
    }
    function definirPecas(lista) {
        pecas = Array.isArray(lista) ? lista.filter(x => !!x) : []
        _atualizarLuzes()
    }
    // A região [x0, y0, x1, y1] menos os furos ([x1, y1, x2, y2], já dentro da região), em faixas horizontais que não
    // se cobrem: com k furos, no máximo (2k + 1)(k + 1) pedaços.
    function _semFuros(x0, y0, x1, y1, furos) {
        if (furos.length === 0)
            return [Qt.rect(x0, y0, x1 - x0, y1 - y0)]
        const ys = [y0, y1]
        furos.forEach(f => { ys.push(f[1]); ys.push(f[3]) })
        const ord = Array.from(new Set(ys)).sort((a, b) => a - b)
        const out = []
        for (let i = 0; i + 1 < ord.length; i++) {
            const ya = ord[i], yb = ord[i + 1]
            if (yb <= ya)
                continue
            const xs = furos.filter(f => f[1] <= ya && f[3] >= yb).map(f => [f[0], f[2]]).sort((a, b) => a[0] - b[0])
            let x = x0
            for (let k = 0; k < xs.length; k++) {
                if (xs[k][0] > x)
                    out.push(Qt.rect(x, ya, xs[k][0] - x, yb - ya))
                x = Math.max(x, xs[k][1])
            }
            if (x < x1)
                out.push(Qt.rect(x, ya, x1 - x, yb - ya))
        }
        return out
    }
    function _pedacosDoVeu(ls, rc, W, H) {
        const furos = []
        for (let i = 0; i < ls.length; i++) {
            const r = ls[i]
            const x1 = Math.max(0, Math.round(Math.max(r.x, rc.x))), y1 = Math.max(0, Math.round(Math.max(r.y, rc.y)))
            const x2 = Math.min(W, Math.round(Math.min(r.x + r.width, rc.x + rc.width)))
            const y2 = Math.min(H, Math.round(Math.min(r.y + r.height, rc.y + rc.height)))
            if (x2 > x1 && y2 > y1)
                furos.push([x1, y1, x2, y2])
        }
        return _semFuros(0, 0, W, H, furos)
    }
    // T077 (a foto do roxo, 09/12): com dois campos acesos lado a lado (CNPJ e Estado), a luz de um pintava por dentro
    // do outro. A luz de cada campo vai em pedaços: a volta dele (até Tema.buscaAlcance px) menos as caixas dos outros
    // campos acesos, em coordenadas da própria caixa.
    // T089 (a medida na APU, 10/12): com 8 campos acesos, refazer os pedaços a cada quadro da rolagem (e as 960 vagas
    // fixas de antes) perdia quadros. A rolagem move as luzes juntas e não muda a forma delas (os tamanhos e a posição
    // de uma em relação às outras), e os pedaços estão nas coordenadas de cada caixa: só se refazem quando a forma muda.
    readonly property string formaLuzes: _formaDasLuzes(luzes, Tema.buscaAlcance)
    function _formaDasLuzes(ls, a) {
        if (ls.length === 0)
            return ""
        // Em 1/64 px (exato em binário): as posições de tela em múltiplos de 1/8 não caem em empate de arredondamento
        // pelo erro de ponto flutuante da rolagem, que viraria a forma sem ela mudar (revisão T089, B-1).
        const o = ls[0], c = v => Math.round(v * 64)
        return a + "|" + ls.map(r => [c(r.x - o.x), c(r.y - o.y), c(r.width), c(r.height)].join(",")).join(";")
    }
    property var pedacosLuz: []
    onFormaLuzesChanged: pedacosLuz = _pedacosDasLuzes(luzes, Tema.buscaAlcance)
    function _pedacosDasLuzes(ls, a) {
        const n = ls.length, out = []
        for (let i = 0; i < n; i++) {
            const r = ls[i]
            const x0 = -a, y0 = -a, x1 = r.width + a, y1 = r.height + a
            const furos = []
            for (let j = 0; j < n; j++) {
                if (j === i)
                    continue
                const o = ls[j]
                const fx1 = Math.max(x0, o.x - r.x), fy1 = Math.max(y0, o.y - r.y)
                const fx2 = Math.min(x1, o.x + o.width - r.x), fy2 = Math.min(y1, o.y + o.height - r.y)
                if (fx2 > fx1 && fy2 > fy1)
                    furos.push([fx1, fy1, fx2, fy2])
            }
            const ps = _semFuros(x0, y0, x1, y1, furos)
            for (let k = 0; k < ps.length; k++)
                out.push({ luz: i, r: ps[k] })
        }
        return out
    }
    onAreaChanged: _atualizarLuzes()

    property string estado: ""      // "" | "pendente" | "erro" | "satisfeito"
    property string titulo: ""
    property string texto: ""
    property bool persistente: false
    // Saindo, ela já não conta, mas o texto fica até o fim: o vão não encolhe com a frase à vista.
    property bool saindo: false
    readonly property bool temAviso: estado !== "" && !saindo
    readonly property string frase: noVao && estado !== ""
                                    ? [titulo, texto].filter(t => t !== "").map(t => /[.!?…]$/.test(t) ? t : t + ".").join(" ") : ""
    property real opacidadeDaFrase: 1

    readonly property bool precisaAcompanhar:
        deslizandoRegistro
        || (alvo !== null && !recarregandoLista && (
            ServicosDaTela.movimentoAtivo || ServicosDaTela.descidaAnimando || ServicosDaTela.vaoAndando
            || (areaRolagem && (areaRolagem.moving || areaRolagem.dragging || areaRolagem.flicking))
        ))

    function _animarOpacidadePara(destino, imediato) {
        opacidadeAlvo = destino
        if (imediato === true || Tema.duracaoEsmaecer(180) <= 0) {
            animandoOpacidade = false
            opacidadeDestaque = destino
            if (destino <= 0.005 && alvo === null && !recarregandoLista)
                area = Qt.rect(0, 0, 0, 0)
            return
        }
        opacidadeInicio = opacidadeDestaque
        opacidadeInicioMs = Date.now()
        animandoOpacidade = true
    }

    Timer {
        id: pulsoTransicaoGuia
        interval: 16
        repeat: true
        running: guia.animandoOpacidade || guia.deslizandoRegistro || guia.saindo
        onTriggered: {
            const agora = Date.now(), dur = Math.max(1, Tema.duracaoEsmaecer(180))
            if (guia.saindo) {
                const t = Math.min(1, (agora - guia._saidaInicioMs) / dur)
                guia.opacidadeDaFrase = Math.pow(1 - t, 3)
                if (t >= 1)
                    guia._calar()
            }
            if (guia.animandoOpacidade) {
                const t = Math.min(1, (agora - guia.opacidadeInicioMs) / dur)
                const e = 1 - Math.pow(1 - t, 3)
                guia.opacidadeDestaque = guia.opacidadeInicio + (guia.opacidadeAlvo - guia.opacidadeInicio) * e
                if (t >= 1) {
                    guia.opacidadeDestaque = guia.opacidadeAlvo
                    guia.animandoOpacidade = false
                    if (guia.opacidadeDestaque <= 0.005 && guia.alvo === null && !guia.recarregandoLista)
                        guia.area = Qt.rect(0, 0, 0, 0)
                    if (guia.opacidadeAlvo === 1)
                        guia._porOCursor()
                }
            }
            if (guia.deslizandoRegistro)
                guia.passoAcompanhamento()
        }
    }

    function _logMov(evento) {
        if (!ServicosDaTela.medirMovimento)
            return
        let alvoY = -1
        let alvoH = 0
        if (alvo && alvo.visible) {
            const p = alvo.mapToItem(guia, 0, 0)
            alvoY = Math.round(p.y * 10) / 10
            alvoH = Math.round(alvo.height * 10) / 10
        }
        console.info("MOV:" + JSON.stringify({
            guia: evento,
            destaqueY: Math.round(area.y * 10) / 10,
            destaqueH: Math.round(area.height * 10) / 10,
            alvoY: alvoY,
            alvoH: alvoH,
            opacidade: Math.round(opacidadeDestaque * 100) / 100,
            clipY: Math.round(recorte.y * 10) / 10,
            clipH: Math.round(recorte.height * 10) / 10
        }))
    }

    // Com o vão andando, a luz espera apagada.
    function _depoisDoVao(f) {
        if (quandoOVaoParar(f) !== true)
            _animarOpacidadePara(0, true)
    }
    function _porOCursor() {
        const f = _aoAcender
        _aoAcender = null
        if (!f)
            return
        chegadaDiretaPendente = false
        f()
    }
    function destacar(item, rolagem, leve, aoChegar, acesos) {
        const token = ++_tokenDestaque
        chegadaDiretaPendente = false
        _aoAcender = null
        _rolouAMao = false
        deslizandoRegistro = false
        recarregandoLista = false
        veuLeve = leve === true
        pecas = Array.isArray(acesos) ? acesos.filter(x => !!x) : []
        alvo = item || null
        areaRolagem = rolagem || null
        if (!item) {
            semDestaque()
            return
        }
        const vale = () => _tokenDestaque === token && alvo === item
        const acender = (interrompido) => {
            if (!vale())
                return
            aguardandoChegada = false
            medir()
            chegadaDiretaPendente = typeof aoChegar === "function" && !interrompido
            chegouAoCampo()
            _depoisDoVao(() => {
                if (!vale())
                    return
                medir()
                _logMov(interrompido ? "chegada_interrompida" : "destaque_ativo")
                if (chegadaDiretaPendente)
                    _aoAcender = aoChegar
                if (opacidadeDestaque < 1)
                    _animarOpacidadePara(1, false)
                else
                    Qt.callLater(_porOCursor)
            })
        }
        aguardandoChegada = true
        _depoisDoVao(() => {
            if (!vale())
                return
            if (_aVista()) {
                acender(false)
                return
            }
            // MG-3 / A6: destaque só entra depois de a rolagem concluir.
            _animarOpacidadePara(0, true)
            medirRecorte()
            _logMov("aguardando_rolagem")
            _rolarAteALuz(acender)
        })
    }
    // Em volta do campo, a luz dele inteira. Sem lugar para ela, o que houver, igual em cima e embaixo.
    function _folgaDaLuz() {
        return Math.max(0, Math.min(Tema.buscaAlcance, Math.floor((areaRolagem.height - alvo.height) / 2)))
    }
    function _aVista() {
        if (!areaRolagem || !areaRolagem.contentItem || areaRolagem.height <= 0 || !ServicosDaTela.temRolagemSuave)
            return true
        const y = alvo.mapToItem(areaRolagem, 0, 0).y
        return y >= _folgaDaLuz() && y + alvo.height <= areaRolagem.height - _folgaDaLuz()
    }
    function _rolarAteALuz(f) {
        ServicosDaTela.rolarSuave(areaRolagem, alvo.mapToItem(areaRolagem.contentItem, 0, 0).y - _folgaDaLuz(), { aoTerminar: f })
    }
    // O vão parou, e a tela pode ter mudado de altura: o campo que saiu da vista volta a ela.
    function _voltarAVista() {
        if (!alvo || !areaRolagem || aguardandoChegada || recarregandoLista || _rolouAMao)
            return
        medir()
        if (_aVista())
            return
        _rolarAteALuz(interrompido => {
            _rolouAMao = interrompido === true
            medir()
        })
    }
    Connections {
        target: ServicosDaTela
        function onVaoAndandoChanged() {
            if (!ServicosDaTela.vaoAndando)
                Qt.callLater(guia._voltarAVista)
        }
    }

    function semDestaque(imediato) {
        _tokenDestaque++
        _aoAcender = null
        chegadaDiretaPendente = false
        deslizandoRegistro = false
        recarregandoLista = false
        aguardandoChegada = false
        veuLeve = false
        pecas = []
        alvo = null
        areaRolagem = null
        _animarOpacidadePara(0, imediato === true || Tema.movimentoReduzido)
    }

    // MG-5 / A7: recarga da lista mantém o destaque atual congelado sem sumir.
    function iniciarRecargaLista() {
        if (!alvo && area.width <= 0)
            return
        recarregandoLista = true
        deslizandoRegistro = false
    }

    // MG-5 / A7: após recarga, desliza suavemente até o novo item do mesmo registro (ou esmaece se sumiu).
    function atualizarItemDoRegistro(novoItem) {
        recarregandoLista = false
        if (!novoItem || !novoItem.visible || novoItem.width <= 0) {
            semDestaque()
            return
        }
        const antes = area
        pecas = []
        alvo = novoItem
        const p = novoItem.mapToItem(guia, 0, 0)
        const novoRect = Qt.rect(p.x - folga, p.y - folga, novoItem.width + 2 * folga, novoItem.height + 2 * folga)
        medirRecorte()
        if (antes.width > 0 && !Tema.movimentoReduzido
                && (Math.abs(novoRect.y - antes.y) > 1 || Math.abs(novoRect.height - antes.height) > 1)) {
            areaDe = antes
            areaPara = novoRect
            deslizeInicioMs = Date.now()
            deslizandoRegistro = true
            _animarOpacidadePara(1, false)
            _logMov("registro_deslizar")
        } else {
            area = novoRect
            _animarOpacidadePara(1, false)
            _logMov("registro_atualizado")
        }
    }

    function medirRecorte() {
        if (areaRolagem && areaRolagem.visible && areaRolagem.width > 0 && areaRolagem.height > 0) {
            const rc = areaRolagem.mapToItem(guia, 0, 0)
            const rx = Math.max(0, rc.x)
            const ry = Math.max(0, rc.y)
            const rw = Math.max(0, Math.min(guia.width - rx, areaRolagem.width - Math.max(0, -rc.x)))
            const rh = Math.max(0, Math.min(guia.height - ry, areaRolagem.height - Math.max(0, -rc.y)))
            recorte = Qt.rect(rx, ry, rw, rh)
        } else {
            const topY = Math.max(0, guia.topo + guia.alturaNoAlto)
            recorte = Qt.rect(0, topY, guia.width, Math.max(0, guia.height - topY))
        }
    }

    function medir() {
        medirRecorte()
        if (recarregandoLista || deslizandoRegistro)
            return
        if (!alvo || !alvo.visible || alvo.width <= 0) {
            if (!aguardandoChegada)
                area = Qt.rect(0, 0, 0, 0)
            return
        }
        const p = alvo.mapToItem(guia, 0, 0)
        area = Qt.rect(p.x - folga, p.y - folga, alvo.width + 2 * folga, alvo.height + 2 * folga)
        _atualizarLuzes()
    }

    function passoAcompanhamento() {
        if (deslizandoRegistro) {
            const dur = Math.max(1, Tema.duracaoPosicao(180))
            const t = Math.min(1, (Date.now() - deslizeInicioMs) / dur)
            const e = 1 - Math.pow(1 - t, 3)
            area = Qt.rect(
                areaDe.x + (areaPara.x - areaDe.x) * e,
                areaDe.y + (areaPara.y - areaDe.y) * e,
                areaDe.width + (areaPara.width - areaDe.width) * e,
                areaDe.height + (areaPara.height - areaDe.height) * e
            )
            medirRecorte()
            if (t >= 1) {
                deslizandoRegistro = false
                medir()
            }
            return
        }
        medir()
        if (opacidadeDestaque > 0.01)
            _logMov("acompanhar")
    }

    onWidthChanged: if (alvo) medir()
    onHeightChanged: if (alvo) medir()
    onTopoChanged: if (alvo) medir()
    onAlturaNoAltoChanged: if (alvo) Qt.callLater(medir)

    // H25: zero polling fixo; apenas conexões de eventos + FrameAnimation sob demanda.
    Connections {
        target: guia.alvo
        function onXChanged() { guia.medir() }
        function onYChanged() { guia.medir() }
        function onWidthChanged() { guia.medir() }
        function onHeightChanged() { guia.medir() }
        function onVisibleChanged() { guia.medir() }
    }
    Connections {
        target: guia.areaRolagem
        function onContentYChanged() {
            if (guia.aguardandoChegada)
                return
            if (!ServicosDaTela.movimentoAtivo && !ServicosDaTela.vaoAndando)
                guia._rolouAMao = true
            guia.medir()
        }
        function onContentXChanged() { if (!guia.aguardandoChegada) guia.medir() }
        function onWidthChanged() { guia.medir() }
        function onHeightChanged() { guia.medir() }
        function onYChanged() { guia.medir() }
        function onXChanged() { guia.medir() }
    }
    FrameAnimation {
        running: guia.precisaAcompanhar
        onTriggered: guia.passoAcompanhamento()
    }

    // transitoria: some sozinha depois de dar tempo de ler ("satisfeito" sem
    // persistente sempre some; "pendente" transitoria some após voltar).
    // manterFixa (NCG-2): notificação persistente — NÃO some sozinha por tempo.
    function mostrar(novoEstado, novoTitulo, novoTexto, transitoria, manterFixa) {
        saindo = false
        opacidadeDaFrase = 1
        estado = novoEstado
        titulo = novoTitulo
        texto = novoTexto
        persistente = manterFixa === true
        tempo.stop()
        if (!persistente && (novoEstado === "satisfeito" || transitoria === true))
            tempo.restart()
    }
    // A única saída: a frase e a luz se apagam no mesmo passo e no mesmo tempo.
    function encerrar(imediato) {
        tempo.stop()
        persistente = false
        semDestaque(imediato)
        if (estado === "" || saindo && imediato !== true)
            return
        _saidaInicioMs = animandoOpacidade ? opacidadeInicioMs : Date.now()
        saindo = noVao && imediato !== true && !Tema.movimentoReduzido
        if (!saindo)
            _calar()
    }
    property real _saidaInicioMs: 0
    function _calar() {
        estado = ""
        saindo = false
        opacidadeDaFrase = 1
    }
    Timer {
        id: tempo
        interval: 9000
        onTriggered: guia.encerrar()
    }

    // ---- Destaque: véu na janela toda fora da janela visível do alvo + luz recortada à área rolável (S-3) ----
    // O recorte S-3 (MG-11 / A10 / s8) garante que nem a abertura do véu nem a luz difusa
    // invadam cabeçalho ou pílulas fixas quando a página rola, enquanto o véu continua
    // escurecendo de forma uniforme toda a área externa (incluindo margens laterais e topo).
    property bool veuLeve: false
    readonly property real forcaVeu: veuLeve ? 0.5 : 1
    readonly property color corVeu: Tema.roxo ? Qt.rgba(0.09, 0, 0.09, 0.5 * forcaVeu)
                                    : Tema.escuro ? Qt.rgba(0, 0, 0, 0.55 * forcaVeu)
                                    : Qt.rgba(0.16, 0.15, 0.13, 0.30 * forcaVeu)

    Item {
        id: camadaVeu
        anchors.fill: parent
        opacity: guia.opacidadeDestaque
        visible: guia.destacando

        // T077: o véu em pedaços que não se cobrem (a janela menos os furos das luzes); quando nenhuma luz está à vista
        // na área rolável, um pedaço só, sem furo. O número de pedaços só muda quando muda o número de luzes (a rolagem
        // move os pedaços, sem criar outros).
        Repeater {
            model: Math.max(5, (2 * guia.luzes.length + 1) * (guia.luzes.length + 1))
            Rectangle {
                required property int index
                readonly property rect r: index < guia.pedacosVeu.length ? guia.pedacosVeu[index] : Qt.rect(0, 0, 0, 0)
                x: r.x; y: r.y; width: r.width; height: r.height
                visible: r.width > 0 && r.height > 0
                color: guia.corVeu
            }
        }
    }

    Item {
        id: camadaDestaque
        objectName: "camadaDestaqueGuia"
        x: guia.recorte.x
        y: guia.recorte.y
        width: guia.recorte.width
        height: guia.recorte.height
        clip: true
        opacity: guia.opacidadeDestaque
        visible: guia.destacando

        // T077: uma luz por peça acesa. Cada luz é o contorno magenta (Tema.buscaBorda) na borda da caixa e a luz
        // difusa em anéis (T040: anéis de Rectangle, sem Canvas, para a rolagem guiada não parar), cada anel com a
        // força de Tema.buscaLuzEm naquela distância: forte junto ao contorno e sumindo aos poucos até
        // Tema.buscaAlcance px, como o halo da barra de pesquisa. O número de luzes só muda quando muda o número de
        // peças; a rolagem só move as luzes. Os anéis vão nos pedaços de `pedacosLuz` (recortados, para a luz de um
        // campo não entrar noutro campo aceso); cada pedaço desenha os anéis inteiros da sua luz e mostra só a parte dele.
        Repeater {
            model: guia.pedacosLuz.length
            Item {
                id: pedaco
                required property int index
                readonly property var p: index < guia.pedacosLuz.length ? guia.pedacosLuz[index] : null
                readonly property rect base: p && p.luz >= 0 && p.luz < guia.luzes.length ? guia.luzes[p.luz]
                                                                                          : Qt.rect(0, 0, 0, 0)
                readonly property rect pr: p && p.luz >= 0 ? p.r : Qt.rect(0, 0, 0, 0)
                x: base.x + pr.x - camadaDestaque.x
                y: base.y + pr.y - camadaDestaque.y
                width: pr.width
                height: pr.height
                visible: width > 0 && height > 0 && base.width > 0 && base.height > 0
                clip: true
                Item {
                    id: caixaDoPedaco
                    x: -pedaco.pr.x
                    y: -pedaco.pr.y
                    width: pedaco.base.width
                    height: pedaco.base.height
                    readonly property real raio: Math.min(Tema.medida.raioCampo, Math.min(width, height) / 2)
                    Repeater {
                        model: pedaco.visible ? guia.aneisLuz : 0
                        Rectangle {
                            required property int index
                            readonly property real dentro: index * guia.passoLuz
                            readonly property real fora: dentro + guia.passoLuz
                            x: -fora
                            y: -fora
                            width: caixaDoPedaco.width + 2 * fora
                            height: caixaDoPedaco.height + 2 * fora
                            radius: caixaDoPedaco.raio + fora
                            color: "transparent"
                            border.width: guia.passoLuz
                            border.color: Qt.rgba(Tema.buscaLuz.r, Tema.buscaLuz.g, Tema.buscaLuz.b,
                                                  guia.forcaLuz * Tema.buscaLuzEm(dentro + guia.passoLuz / 2))
                            antialiasing: false
                        }
                    }
                }
            }
        }
        Repeater {
            model: guia.luzes.length
            Item {
                id: luz
                required property int index
                readonly property rect r: index < guia.luzes.length ? guia.luzes[index] : Qt.rect(0, 0, 0, 0)
                objectName: index === 0 ? "luzGuia" : "luzGuia_" + index
                x: r.x - camadaDestaque.x
                y: r.y - camadaDestaque.y
                width: r.width
                height: r.height
                visible: width > 0 && height > 0
                readonly property real raio: Math.min(Tema.medida.raioCampo, Math.min(width, height) / 2)

                Rectangle {   // o contorno do campo aceso
                    anchors.fill: parent
                    radius: luz.raio
                    color: "transparent"
                    border.width: 2
                    border.color: Tema.buscaBorda
                }
            }
        }
    }

    // ---- A reserva da frase, sem vão: a notificação do Início (padrão fixo P-NOTIF), no alto ----
    Item {
        parent: T.Overlay.overlay
        anchors.fill: parent
        z: 1000
        visible: guia.temAviso && !guia.noVao
        Loader {
            id: notificacao
            active: guia.temAviso && !guia.noVao
            x: Tema.margem
            y: guia.topo + guia.espaco
            width: parent.width - 2 * Tema.margem
            sourceComponent: Notificacao {
                aviso: ({
                    id: "guia",
                    categoria: guia.estado === "erro" ? "critica" : guia.estado === "pendente" ? "atencao" : "informativa",
                    titulo: guia.titulo,
                    tituloLongo: guia.titulo,
                    descricao: guia.texto,
                    resumo: guia.texto !== "" ? guia.titulo + " · " + guia.texto : guia.titulo,
                    texto: guia.texto,
                    minimizado: false,
                    persistente: guia.persistente
                })
                onEsconder: if (!guia.persistente) guia.encerrar()
            }
        }
    }
}
