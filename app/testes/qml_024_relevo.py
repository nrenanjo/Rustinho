#!/usr/bin/env python3
"""024 R5 e R9. Mede as opções reais, a sombra e o foco nos quatro modos a 100% e 150%."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

Item {
    id: palco
    width: 960; height: 760
    Botao { id: comum; tipo: "secundario"; text: "Voltar" }
    EscolherOpcao { id: opcoes }
    SignalSpy { id: escolha; target: opcoes; signalName: "escolhida" }
    SignalSpy { id: sigla; target: unidades; signalName: "escolhida" }
    EscolherUnidade { id: unidades }
    Item { id: lente; width: palco.width * Screen.devicePixelRatio; height: palco.height * Screen.devicePixelRatio }

    TestCase {
        name: "Relevo024"
        when: windowShown
        readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]

        function init() {
            Tema.largura = palco.width
            Tema.altura = palco.height
            unidades.lista = ["UN", "KG", "CX"].map(s => ({sigla: s, descricao: s, linha: 1, fracionada: s === "KG"}))
            unidades.atual = "UN"
            mouseMove(palco, 2, 2)
        }
        function cleanup() {
            for (const j of [findChild(unidades, "apagarUnidade"), unidades, opcoes]) {
                j.close()
                tryCompare(j, "visible", false)
            }
        }
        function sombra(c) {
            const lista = Array.from(c.children).filter(i => i.jeito !== undefined && i.visible)
            compare(lista.length, 1)
            tryCompare(lista[0], "status", Image.Ready)
            return lista[0]
        }
        function contrasteDaTinta(cor, fundo) {
            return Tema.paletas.contraste(Tema.superficie(cor, fundo), fundo)
        }
        function noMiolo(pixel, tinta, fundo) {
            return Tema.paletas.contraste(pixel, tinta) <= 1.5 && Tema.paletas.contraste(pixel, fundo) >= 4.5
        }
        function test_miolo() {
            verify(noMiolo("#767676", "#767676", "#ffffff"))
            verify(!noMiolo("#898989", "#767676", "#ffffff"))
        }
        function test_alfa_da_tinta() {
            const branco = Qt.rgba(1, 1, 1, 1)
            compare(contrasteDaTinta(Qt.rgba(0, 0, 0, 0), branco), 1)
            compare(contrasteDaTinta(Qt.rgba(0, 0, 0, 0.4), branco),
                    Tema.paletas.contraste(Qt.rgba(0.6, 0.6, 0.6, 1), branco))
        }
        function conferir(b, painel, estado) {
            const c = b.background, s = sombra(c), ref = sombra(comum.background)
            compare(String(s.source), String(ref.source), estado)
            compare(s.x + s.width / 2, c.width / 2, estado)
            const descida = i => i.y + (i.height - i.parent.height) / 2
            compare(descida(s), descida(ref), estado)
            verify(descida(s) > 0 && s.opacity > 0 && s.opacity < ref.opacity / 2, estado)
            compare(c.border.width, 0)
            verify(b.opacity === 1 && c.opacity === 1 && b.contentItem.opacity === 1, estado)
            const foto = medir(c, painel.cor, estado)
            verify(Tema.paletas.contraste(foto.fundo, painel.cor) >= 1.2, estado)
            const miolo = b.contentItem
            const textos = miolo.text !== undefined ? [miolo] : Array.from(miolo.children)
            compare(textos.length, b.objectName === "unidade_KG" ? 3 : 1)
            for (const t of textos) {
                verify(t.visible && t.text.length > 0 && t.opacity === 1, estado)
                verify(contrasteDaTinta(t.color, foto.fundo) >= 4.5, estado + " " + t.text)
                // Só a área das letras, sem o anel nem a lixeira.
                const x = t.horizontalAlignment === Text.AlignHCenter ? (t.width - t.contentWidth) / 2 : 0
                const y = (t.height - t.contentHeight) / 2
                const a = t.mapToItem(palco, x, y), fim = t.mapToItem(palco, x + t.contentWidth, y + t.contentHeight)
                const e = Screen.devicePixelRatio, tinta = Tema.superficie(t.color, foto.fundo)
                // A proximidade da tinta filtra as bordas suavizadas. O contraste é com o fundo da foto.
                let pontos = 0
                for (let u = Math.ceil(a.x * e); u < fim.x * e && pontos < 6; ++u)
                    for (let v = Math.ceil(a.y * e); v < fim.y * e; ++v)
                        if (noMiolo(foto.imagem.pixel(u, v), tinta, foto.fundo)) ++pontos
                verify(pontos >= 6, "menos de seis pixels legíveis em " + estado + " " + t.text)
            }
            return foto
        }
        function medir(c, base, estado) {
            quadros(palco, 1)
            const f = grabImage(lente), e = Screen.devicePixelRatio, o = c.mapToItem(palco, 0, 0)
            const x = Math.floor((o.x + c.width / 2) * e), y = Math.floor((o.y + c.height / 2) * e)
            // A faixa antes do anel de foco (margem de 3) fica livre de texto e da lixeira.
            const fundo = f.pixel(Math.floor((o.x + 1.5) * e), y)
            verify(Qt.colorEqual(fundo, c.color) && !c.gradient, "preenchimento " + estado)
            for (const dy of [1.5, c.height - 1.5])
                verify(Qt.colorEqual(f.pixel(x, Math.floor((o.y + dy) * e)), fundo), "preenchimento " + estado)
            const alto = f.pixel(x, Math.floor(o.y * e) - 1)
            const baixo = f.pixel(x, Math.ceil((o.y + c.height) * e))
            const esq = f.pixel(Math.floor(o.x * e) - 1, y), dir = f.pixel(Math.ceil((o.x + c.width) * e), y)
            const luz = a => Tema.paletas.luminancia(a)
            verify(luz(baixo) < luz(alto) && luz(baixo) < luz(base), "a luz deve vir de cima")
            const lados = [alto, baixo, esq, dir]
            for (const lado of lados) {
                verify(luz(lado) < luz(base), "sem sombra " + estado + " " + lado)
                verify(Tema.paletas.contraste(lado, base) <= 1.2, "sombra forte " + lado)
                verify(Tema.paletas.contraste(lado, fundo) >= 1.2, "opção se confunde com a sombra " + lado)
            }
            // Com margem de 3 e traço de 2, o centro do anel fica a 4 pixels lógicos da borda.
            const anel = {
                alto: f.pixel(x, Math.floor((o.y + 4) * e)),
                baixo: f.pixel(x, Math.floor((o.y + c.height - 4) * e)),
                esquerda: f.pixel(Math.floor((o.x + 4) * e), y),
                direita: f.pixel(Math.floor((o.x + c.width - 4) * e), y)
            }
            return {imagem: f, fundo: fundo, sombra: lados.map(String), anel: anel}
        }
        function test_unidades_com_rolagem_data() { return modos.map(m => ({tag: m})) }
        function test_unidades_com_rolagem(d) {
            Tema.tema = d.tag
            unidades.lista = unidades.lista.concat(Array.from({length: 80}, (_, i) =>
                ({sigla: "U" + i, descricao: "Unidade", linha: 0, fracionada: false})))
            unidades.open()
            tryCompare(unidades, "opened", true)
            assentar(palco, 0)
            const lista = findChild(unidades.contentItem, "unidadesGrupos")
            verify(lista.clip && lista.contentHeight > lista.height)
            lista.contentY = 0
            const kg = findChild(lista, "unidade_KG"), fim = findChild(lista, "unidade_U79")
            compare(sombra(kg.background).mapToItem(lista, 0, 0).y, 0)
            conferir(kg, unidades, "primeira fileira com rolagem")
            compare(lista.contentHeight, fim.mapToItem(lista.contentItem, 0, fim.height).y + Tema.alturaSombraCartao)

            // Um pixel cortado em qualquer borda já desliga a lixeira.
            const l = findChild(lista, "apagarUnidade_U40"), icone = findChild(l, "iconeLixeira_U40")
            const topo = l.mapToItem(lista.contentItem, 0, 0).y, base = topo + l.height - lista.height
            verify(base > 0 && topo + 1 <= lista.contentHeight - lista.height)
            for (const [y, inteira] of [[base - 1, false], [base, true], [topo, true], [topo + 1, false]]) {
                lista.contentY = y
                compare(l.enabled, inteira)
                compare(icone.visible, inteira)
            }
            lista.contentY = 0
        }
        function test_ufs_com_rolagem_data() { return modos.map(m => ({tag: m})) }
        function test_teclado_unidade_escondida() {
            unidades.lista = unidades.lista.concat(Array.from({length: 80}, (_, i) =>
                ({sigla: "U" + i, descricao: "Unidade", linha: 0, fracionada: false})))
            unidades.open()
            tryCompare(unidades, "opened", true)
            const lista = findChild(unidades.contentItem, "unidadesGrupos")
            const kg = findChild(lista, "unidade_KG"), lixeira = findChild(lista, "apagarUnidade_KG")
            kg.forceActiveFocus(Qt.TabFocusReason)
            assentar(palco, 0)
            lista.contentY = lista.contentHeight - lista.height
            verify(kg.activeFocus && !lixeira.enabled)
            Api.chamados = []
            Api.respostas = {unidade_uso:{ok:true, dados:{pecas:0}}}
            keyClick(Qt.Key_Delete)
            compare(Api.chamados.filter(c => c.cmd === "unidade_uso").length, 0, "Delete com a lixeira fora da tela")
            verify(!findChild(unidades, "apagarUnidade").visible)
            keyClick(Qt.Key_Return)
            verify(unidades.opened, "Não escolher uma unidade fora da tela")
        }
        function test_teclado_ufs_data() {
            return [{tag:"Tab", tab:true}, {tag:"Enter sem a opção à vista", tab:false}]
        }
        function test_teclado_ufs(d) {
            const janela = palco.Window.window, l = janela.width, h = janela.height
            try {
                janela.width = Tema.largura = 640
                janela.height = Tema.altura = 420
                const ufs = "AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RJ RN RO RR RS SC SE SP TO".split(" ")
                opcoes.abrir(ufs, 0)
                tryCompare(opcoes, "opened", true)
                assentar(palco, 0)
                const lista = opcoes.contentItem, cartao = i => findChild(lista, "opcao_" + i)
                verify(lista.clip && lista.contentHeight > lista.height)
                tryCompare(cartao(0), "activeFocus", true)
                if (d.tab) {
                    for (let i = 1; i < ufs.length; ++i) {
                        keyClick(Qt.Key_Tab)
                        const b = cartao(i)
                        tryCompare(b, "activeFocus", true)
                        const y = b.mapToItem(lista, 0, 0).y
                        verify(y >= 0 && y + b.height <= lista.height, ufs[i] + " ficou fora da tela")
                    }
                } else {
                    lista.contentY = lista.contentHeight - lista.height
                    verify(cartao(0).mapToItem(lista, 0, 0).y < 0)
                    escolha.clear()
                    keyClick(Qt.Key_Return)
                    compare(escolha.count, 0, "não escolher sem ver")
                    verify(opcoes.opened)
                }
            } finally {
                janela.width = Tema.largura = l
                janela.height = Tema.altura = h
            }
        }
        function test_ufs_com_rolagem(d) {
            const janela = palco.Window.window, l = janela.width, h = janela.height
            Tema.tema = d.tag
            try {
                janela.width = Tema.largura = 640
                janela.height = Tema.altura = 420
                const ufs = "AC AL AM AP BA CE DF ES GO MA MG MS MT PA PB PE PI PR RJ RN RO RR RS SC SE SP TO".split(" ")
                opcoes.abrir(ufs, 0)
                tryCompare(opcoes, "opened", true)
                assentar(palco, 0)
                compare(janela.width, 640)
                compare(opcoes.alturaLivre, 420)
                const lista = opcoes.contentItem, cartao = i => findChild(lista, "opcao_" + i)
                verify(lista.clip && lista.contentHeight > lista.height, "a lista precisa rolar")
                tryCompare(cartao(0), "activeFocus", true)
                for (let i = 0; i < opcoes.colunas; ++i)
                    conferir(cartao(i), opcoes, ufs[i])
                keyClick(Qt.Key_End)
                tryCompare(lista, "atYEnd", true)
                tryCompare(cartao(26), "activeFocus", true)
                conferir(cartao(26), opcoes, "TO")
                keyClick(Qt.Key_Home)
                tryCompare(lista, "atYBeginning", true)
                tryCompare(cartao(0), "activeFocus", true)
                conferir(cartao(0), opcoes, "AC após Início")
            } finally {
                janela.width = Tema.largura = l
                janela.height = Tema.altura = h
            }
        }
        function test_escolhas_data() {
            const dados = []
            for (const modo of modos)
                for (const tipo of ["uf", "origem", "unidade", "substituta"])
                    for (const ativa of [false, true])
                        dados.push({tag: modo + " " + tipo + (ativa ? " selecionada" : ""), modo: modo, tipo: tipo, ativa: ativa})
            return dados
        }
        function test_toque_data() { return test_escolhas_data().filter(d => !d.ativa) }
        function test_toque(d) {
            Tema.tema = d.modo
            let j = opcoes, nome = "opcao_1"
            if (d.tipo === "uf") j.abrir(["AC", "AL", "AP"], 0)
            else if (d.tipo === "origem") j.abrir(["0 · Nacional", "1 · Estrangeira"], 0)
            else {
                unidades.open()
                tryCompare(unidades, "opened", true)
                j = unidades
                nome = "unidade_KG"
                if (d.tipo === "substituta") {
                    j = findChild(unidades, "apagarUnidade")
                    j.abrirCom("CX", 1)
                    nome = "substituta_KG"
                }
            }
            tryCompare(j, "opened", true)
            assentar(palco, 0)
            const b = findChild(j.contentItem, nome)
            const dedo = touchEvent(b), x = b.width/2, y = b.height/2
            sigla.clear()
            escolha.clear()
            dedo.press(0, b, x, y).commit()
            try {
                tryCompare(b, "down", true)
                verify(!b.ativa && sigla.count === 0 && escolha.count === 0)
                verify(Qt.colorEqual(conferir(b, j, "toque").fundo, Tema.cartaoEscolhaSobre))
            } finally {
                dedo.release(0, b, x, y).commit()
            }
            if (d.tipo === "substituta") {
                tryCompare(j, "substituta", "KG")
                verify(j.opened && b.ativa && sigla.count === 0)
            } else {
                const s = j === opcoes ? escolha : sigla
                tryCompare(s, "count", 1)
                compare(s.signalArguments[0][0], j === opcoes ? 1 : "KG")
                tryCompare(j, "visible", false)
            }
        }
        function test_vizinha_data() { return modos.map(m => ({tag: m})) }
        function test_vizinha(d) {
            Tema.tema = d.tag
            opcoes.abrir(["AC", "AL", "AP", "AM", "BA"], 0)
            tryCompare(opcoes, "opened", true)
            assentar(palco, 0)
            const a = findChild(opcoes.contentItem, "opcao_0").background
            const b = findChild(opcoes.contentItem, "opcao_1").background
            const o = a.mapToItem(palco, 0, 0), p = b.mapToItem(palco, 0, 0)
            verify(o.y === p.y && p.x > o.x + a.width)
            for (const [origem, outra] of [[a, b], [b, a]]) {
                const s = sombra(origem), opacidade = s.opacity
                const e = Screen.devicePixelRatio
                const x = Math.floor((origem === a ? p.x : o.x + a.width) * e)
                const passo = origem === a ? 1 : -1
                quadros(palco, 1)
                const com = grabImage(lente)
                s.opacity = 0
                quadros(palco, 2)
                const sem = grabImage(lente)
                s.opacity = opacidade
                let mudou = false
                for (const t of [0.25, 0.5, 0.75]) {
                    const y = Math.floor((o.y + a.height*t) * e)
                    for (let i = 0; i < 4*e; ++i) {
                        const u = x + passo*i - (passo < 0 ? 1 : 0)
                        compare(com.pixel(u, y), sem.pixel(u, y), "sombra invadiu a outra opção")
                    }
                    const limite = origem === a ? o.x + a.width : p.x
                    const u = Math.floor(limite*e) - (passo < 0 ? 1 : 0)
                    mudou = mudou || !Qt.colorEqual(com.pixel(u, y), sem.pixel(u, y))
                }
                verify(mudou, "controle sem a sombra não mudou a borda de origem")
            }
        }
        function test_escolhas(d) {
            Tema.tema = d.modo
            let j = opcoes, nome = "opcao_1"
            if (d.tipo === "uf")
                j.abrir(["", "AC", "AL", "AM", "AP", "BA", "CE", "DF", "ES", "GO"], 0)
            else if (d.tipo === "origem")
                j.abrir(["0 · Nacional", "1 · Estrangeira, importação direta, exceto a indicada no código 6"], 0)
            else {
                unidades.open()
                tryCompare(unidades, "opened", true)
                j = unidades
                nome = "unidade_KG"
                if (d.tipo === "substituta") {
                    j = findChild(unidades, "apagarUnidade")
                    j.abrirCom("CX", 1)
                    nome = "substituta_KG"
                }
            }
            tryCompare(j, "opened", true)
            assentar(palco, 0)
            const b = findChild(j.contentItem, nome)
            verify(b && !b.ativa && !b.hovered)
            const repouso = conferir(b, j, "repouso")
            verify(Qt.colorEqual(b.background.color, Tema.cartaoEscolha))
            const conferirEstado = (estado, semFoco) => {
                const foto = conferir(b, j, estado)
                compare(foto.sombra, repouso.sombra, "sombra " + estado)
                if (semFoco) {
                    verify(b.activeFocus && b.visualFocus && !b.hovered, estado)
                    for (const lado of Object.keys(foto.anel)) {
                        const antes = semFoco.anel[lado]
                        verify(Qt.colorEqual(antes, foto.fundo), "fundo sem foco " + estado + " " + lado)
                        const r = Tema.paletas.contraste(antes, foto.anel[lado])
                        verify(r >= 3, "anel " + estado + " " + lado + " com contraste de " + r.toFixed(3))
                    }
                }
                return foto.fundo
            }
            b.enabled = false
            conferirEstado("desabilitada")
            b.enabled = true
            // Ao reabrir, KG pode já ter o foco. Partimos da primeira opção para que Tab mude o foco de fato.
            const primeiro = findChild(j.contentItem, j === opcoes ? "opcao_0"
                                      : j === unidades ? "unidade_UN" : "substituta_UN")
            verify(primeiro && primeiro !== b)
            primeiro.forceActiveFocus()
            tryCompare(primeiro, "activeFocus", true)
            const anel = findChild(b.background, "anelDoCartao")
            tryCompare(anel, "visible", false)
            const selecionar = ativa => {
                if (j === opcoes) j.atual = ativa ? 1 : 0
                else if (j === unidades) j.atual = ativa ? "KG" : "UN"
                else j.substituta = ativa ? "KG" : ""
                compare(b.ativa, ativa)
            }
            const fotografarSemFoco = ativa => {
                selecionar(ativa)
                verify(primeiro.activeFocus && !b.activeFocus && !anel.visible && !b.hovered)
                return conferir(b, j, ativa ? "selecionada sem foco" : "repouso sem foco")
            }
            const selecionadaSemFoco = fotografarSemFoco(true)
            if (d.tipo === "substituta" && d.modo === "cerejeira_noite") {
                const apagar = findChild(j.contentItem, "confirmarApagarUnidade")
                verify(apagar.visible && apagar.enabled && !apagar.hovered && !apagar.down)
                const c = apagar.background, p = c.mapToItem(palco, 0, c.height / 2), e = Screen.devicePixelRatio
                const cor = x => selecionadaSemFoco.imagem.pixel(Math.floor((p.x + x) * e), Math.floor(p.y * e))
                // À esquerda da lixeira, dentro do botão, e no painel, além da sombra.
                const fundo = cor(9), painel = cor(-12)
                verify(Qt.colorEqual(fundo, c.color) && Qt.colorEqual(painel, j.cor))
                const r = Tema.paletas.contraste(fundo, painel)
                verify(r >= 1.2, "Apagar em repouso contra o painel " + r.toFixed(3))
                verify(contrasteDaTinta(apagar.corTexto, fundo) >= 4.5, "texto de Apagar")
            }
            const repousoSemFoco = fotografarSemFoco(false)
            keyClick(Qt.Key_Tab)
            tryCompare(b, "activeFocus", true)
            compare(b.focusReason, Qt.TabFocusReason)
            verify(b.visualFocus)
            tryCompare(anel, "visible", true)
            const foco = conferirEstado("foco", repousoSemFoco)
            verify(Tema.paletas.contraste(anel.border.color, foco) >= 3)
            selecionar(true)
            const selecionada = conferirEstado("selecionada", selecionadaSemFoco)
            verify(Qt.colorEqual(b.background.color, Tema.atual))
            verify(anel.visible && Tema.paletas.contraste(anel.border.color, selecionada) >= 3)
            selecionar(d.ativa)
            const inicial = d.ativa ? selecionada : repouso.fundo
            mouseMove(b, b.width / 2, b.height / 2)
            tryCompare(b, "hovered", true)
            const sobre = conferirEstado("mouse")
            const mudanca = Tema.paletas.contraste(inicial, sobre)
            verify(mudanca >= 1.2, "repouso e mouse com contraste de " + mudanca.toFixed(3))
            verify(b.ativa === d.ativa && Qt.colorEqual(sobre, d.ativa ? Tema.atualSobre : Tema.cartaoEscolhaSobre))
            const corApertada = d.ativa ? Tema.atualBaixo : Tema.cartaoEscolhaSobre
            mousePress(b, b.width / 2, b.height / 2)
            try {
                tryCompare(b, "down", true)
                const apertada = conferirEstado("apertada")
                verify(b.ativa === d.ativa && Qt.colorEqual(apertada, corApertada))
                if (d.ativa)
                    verify(Tema.paletas.contraste(sobre, apertada) >= 1.2, "selecionada sob o mouse e apertada")
            } finally {
                mouseMove(palco, 2, 2)
                mouseRelease(palco, 2, 2)
            }
            tryCompare(b, "down", false)
            tryCompare(b, "hovered", false)
            b.forceActiveFocus()
            verify(b.activeFocus && b.ativa === d.ativa && Qt.colorEqual(conferirEstado("após soltar fora"), inicial))
            keyPress(Qt.Key_Space)
            try {
                tryCompare(b, "down", true)
                const apertada = conferirEstado("espaço")
                verify(b.pressed && b.down && !b.hovered && b.ativa === d.ativa, "Espaço sem o ponteiro")
                verify(Qt.colorEqual(apertada, corApertada), "cor da opção com Espaço")
                verify(Tema.paletas.contraste(inicial, apertada) >= 1.2, "repouso e Espaço")
            } finally {
                keyRelease(Qt.Key_Space)
            }
        }

        function test_lixeira_data() {
            const dados = []
            for (const modo of modos)
                for (const ativa of [true, false])
                    dados.push({tag: modo + (ativa ? "" : " sem seleção"), modo: modo, ativa: ativa})
            return dados
        }
        function test_lixeira(d) {
            Tema.tema = d.modo
            unidades.atual = d.ativa ? "KG" : "UN"
            unidades.open()
            tryCompare(unidades, "opened", true)
            assentar(palco, 0)
            const b = findChild(unidades.contentItem, "unidade_KG")
            const l = findChild(b, "apagarUnidade_KG"), i = findChild(l, "iconeLixeira_KG")
            const contraste = () => {
                quadros(palco, 1)
                verify(b.ativa === d.ativa && i.visible && l.enabled)
                const f = grabImage(lente), e = Screen.devicePixelRatio, o = l.mapToItem(palco, 0, 14)
                // A 3 px de cada lado da borda esquerda, fora do ícone e da sigla.
                const cor = x => f.pixel(Math.floor((o.x + x) * e), Math.floor(o.y * e))
                const cartao = cor(-3), fundo = cor(3)
                verify(Qt.colorEqual(cartao, b.background.color))
                if (l.hovered || l.down) {
                    const r = Tema.paletas.contraste(fundo, cartao)
                    verify(r >= 1.2, "fundo da lixeira " + (l.down ? "apertada" : "sob o mouse") + " " + r.toFixed(3))
                } else {
                    verify(Qt.colorEqual(fundo, cartao), "lixeira acesa em repouso")
                }
                const previsto = Tema.superficie(l.background.color, cartao)
                // Na grade de 24 × 24 do Icone, meça a tampa e as duas laterais.
                // O miolo do traço pode cair no pixel vizinho por causa da suavização.
                const traco = (x, y, vertical) => {
                    const p = i.mapToItem(palco, x * i.tamanho / 24, y * i.tamanho / 24)
                    const u = Math.floor(p.x * e), v = Math.floor(p.y * e)
                    const ler = n => Tema.paletas.contraste(vertical ? f.pixel(u + n, v) : f.pixel(u, v + n), fundo)
                    return Math.max(ler(-1), ler(0), ler(1))
                }
                return Math.min(contrasteDaTinta(i.cor, previsto), contrasteDaTinta(i.cor, fundo),
                                traco(12, 7, false), traco(7, 13, true), traco(17, 13, true))
            }
            verify(!l.hovered && !l.down)
            verify(contraste() >= 3, "repouso")
            mouseMove(l, 14, 14)
            tryCompare(l, "hovered", true)
            verify(contraste() >= 3, "mouse")
            mousePress(l, 14, 14)
            try {
                tryCompare(l, "down", true)
                verify(contraste() >= 3, "apertada")
            } finally {
                mouseMove(palco, 2, 2)
                mouseRelease(palco, 2, 2)
            }

            // Com o ponteiro longe, só o dedo deve acender o fundo da lixeira.
            tryCompare(l, "down", false)
            tryCompare(l, "hovered", false)
            verify(contraste() >= 3, "após soltar o mouse fora")
            const dedo = touchEvent(l)
            dedo.press(0, l, 14, 14).commit()
            try {
                tryCompare(l, "down", true)
                // O Qt pode usar a posição do toque para atualizar o hover.
                // Afastamos só o mouse e conferimos o próximo quadro com o dedo no mesmo lugar.
                mouseMove(palco, 3, 3)
                const r = contraste()
                verify(l.pressed && l.down, "a lixeira perdeu o toque ao afastar o mouse")
                compare(l.hovered, false)
                if (d.ativa)
                    verify(Qt.colorEqual(l.background.color, Tema.botaoBaixo))
                verify(r >= 3, "lixeira sob o dedo sem mouse com contraste de " + r.toFixed(3))
            } finally {
                // Soltar fora evita abrir a confirmação de exclusão.
                dedo.move(0, palco, 2, 2).commit()
                dedo.release(0, palco, 2, 2).commit()
            }
            tryCompare(l, "down", false)
            tryCompare(l, "hovered", false)
            verify(contraste() >= 3, "após soltar o toque fora")
        }
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Relevo024::" + nome for nome in sys.argv[2:]]
    raise SystemExit(max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.5")))
