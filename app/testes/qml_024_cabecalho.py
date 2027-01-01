#!/usr/bin/env python3
"""024 T069. O olho, a seta de voltar e o topo das telas (01 §2.5 e §7.1, 05 §13), nos quatro modos.

- o olho tem 88 × 44, recebe o Tab, responde a Espaço e Enter e tem anel de foco; no Dely, as cores da imagem do dono; no
  Cerejeira, as do tema; a dica diz só o que o clique faz, sem contar o que está coberto;
- a seta tem 48 (40 nas janelinhas), sem texto e sem contorno, com sombra; Esc faz o mesmo que ela, e o F12 o mesmo que o olho;
- "Guardado às" e "Não salvo" ficam no alto, à direita, em qualquer largura: quando tudo não cabe, são as ações que
  descem; o título comprido quebra a linha, sem "…", e nada encosta em nada.

A tecla presa está em qml_024_teclas.py. Roda a 100% e a 150%.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_cabecalho.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

API = bancada.API.replace("    function esquecer(canal) {}", "    signal conferirConsultas()\n    function esquecer(canal) {}")
SISTEMA = bancada.SISTEMA.replace("signal aberto", "signal salvou(int pedido, string resposta)\n    signal aberto")

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    width: 1366; height: 520
    Rectangle {
        id: fundo
        width: 1280; height: 520
        color: Tema.fundo
        palette.window: color
        Item { id: antes; width: 10; height: 10; activeFocusOnTab: true }
        ColumnLayout {
            x: 20; y: 20
            width: fundo.width - 40
            Cabecalho {
                id: topo
                sensivel: true
                titulo: "Peça"
                subtitulo: "Código 0142"
                Layout.fillWidth: true
                Rotulo { id: guardado; readonly property bool estadoDoTopo: true; text: "Guardado às 14:32"; color: Tema.tintaSuaveNo(palette.window); Layout.rightMargin: 6 }
                Rotulo { id: naoSalvo; readonly property bool estadoDoTopo: true; text: "Não salvo"; color: Tema.vermelhoNo(palette.window); Layout.rightMargin: 6 }
                Botao { id: etiqueta; text: "Etiqueta"; tipo: "secundario"; icone: "impressora"; atalho: "F4" }
                Botao { id: salvar; text: "Salvar"; icone: "check"; atalho: "F2" }
            }
            Rectangle { id: abaixo; Layout.fillWidth: true; Layout.preferredHeight: 40; color: Tema.cartao }
        }
        Seta { id: pequena; x: 20; y: 440; tamanho: Tema.medida.setaJanelinha }
        // Como nas telas: o estado só aparece depois, quando a primeira guarda termina.
        TopoComSeta {
            id: tardio
            x: 20; y: 300; width: fundo.width - 40
            titulo: "Etiquetas"
            subtitulo: "Preço e código de barras em folha A4 de etiquetas adesivas"
            Rotulo { id: tardioGuardado; readonly property bool estadoDoTopo: true; property string s: ""; visible: text !== ""; text: s }
            Botao { id: imprimir; text: "Imprimir (4)" }
        }
        TopoComSeta {
            id: comTexto
            x: 20; y: 520; width: fundo.width - 40
            titulo: "Contagem"
            Rotulo { objectName: "textoComum"; text: "12 peças" }
            Text { objectName: "estadoDeclarado"; readonly property bool estadoDoTopo: true; text: "Não salvo" }
            Botao { id: botaoDoTexto; text: "Contar" }
        }
    }
    SignalSpy { id: cliques; signalName: "clicked"; target: pequena }
    // O grabImage corta a foto nas medidas do item sem contar a escala: por aqui ela sai inteira a 150%.
    Item { id: lente; width: fundo.width * Screen.devicePixelRatio; height: fundo.height * Screen.devicePixelRatio }

  TestCase {
    name: "Cabecalho024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    readonly property var olho: findChild(topo, "olho")
    readonly property var seta: findChild(topo, "setaDeRetorno")
    readonly property var estado: findChild(topo, "estadoDoTrabalho")
    readonly property var acoes: findChild(topo, "acoesDoTopo")
    readonly property var titulo: findChild(topo, "tituloDoTopo")
    property var w: null

    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    function lugar(i) { const p = i.mapToItem(fundo, 0, 0); return {n: i.objectName || i.text, x: p.x, y: p.y, d: p.x + i.width, b: p.y + i.height} }
    function init() {
        Tema.tema = "dely"; Tema.oculto = true
        guardado.visible = true; naoSalvo.visible = true
        topo.titulo = "Peça"; topo.sensivel = true
        largura(1280)
        antes.forceActiveFocus()
        mouseMove(fundo, 600, 500)
    }
    function cleanupTestCase() { Tema.tema = "dely"; Tema.oculto = true; Tema.largura = 1280; Tema.altura = 760 }
    function largura(l, a) { Tema.largura = l; Tema.altura = a || 760; fundo.width = l; assentar(fundo, 40) }

    // ---- o olho ----
    function test_olho_teclado() {
        compare(olho.width, 88); compare(olho.height, 44)
        seta.forceActiveFocus()
        keyClick(Qt.Key_Tab)
        verify(olho.activeFocus, "OLHO_TAB")
        const anel = findChild(olho, "anelDoOlho"), p = findChild(olho, "pilulaDoOlho")
        verify(aVista(anel) && anel.mapToItem(p, 0, 0).x < 0, "OLHO_ANEL por fora")
        for (const t of [Qt.Key_Space, Qt.Key_Return, Qt.Key_Enter]) {
            const antes = Tema.oculto
            keyClick(t)
            compare(Tema.oculto, !antes, "OLHO_TECLA")
        }
        mouseClick(olho)
        compare(Tema.oculto, true, "OLHO_CLIQUE")
        compare(olho.Accessible.role, Accessible.Button)
        compare(olho.Accessible.name, "Mostrar valores")
        keyClick(Qt.Key_Tab)
        verify(etiqueta.activeFocus && !aVista(anel), "o Tab não segue para os botões")
    }
    // Quem está do outro lado do balcão não pode saber, pela dica, que há custo e lucro ali embaixo.
    function test_olho_dica_nao_conta() {
        mouseMove(olho, 44, 22)
        const dica = olho.ToolTip.toolTip
        tryVerify(() => dica.visible, 2000, "a dica do olho não aparece")
        compare(dica.text, "Mostrar valores (F12)", "DICA_REVELA")
        Tema.oculto = false
        compare(dica.text, "Esconder valores (F12)", "DICA_REVELA")
        mouseMove(fundo, 600, 500)
    }
    readonly property var coresDoOlho: ({
        dely: [["#7C339E", "#52217A", "#4A1974", "#C860EB", "#DAB0FC"], ["#BF80EC", "#B97BE8", "#AE6DE1", "#F4D2FF", "#4D1582"]],
        cerejeira: [["#C1175D", "#8C1343", "#4F1128", "#DD1364", "#FDCED9"], ["#FDCADB", "#FBBFD3", "#F894B5", "#FFE4EE", "#5D0F29"]]})
    function test_olho_cores_data() {
        const l = []
        for (const m of modos)
            for (const o of [true, false])
                l.push({tag: m + (o ? " fechado" : " aberto"), modo: m, oculto: o})
        return l
    }
    function test_olho_cores(d) {
        Tema.tema = d.modo; Tema.oculto = d.oculto
        assentar(fundo, 30)
        const c = coresDoOlho[d.modo.split("_")[0]][d.oculto ? 0 : 1], p = findChild(olho, "pilulaDoOlho"), des = findChild(olho, "desenhoDoOlho")
        for (let i = 0; i < 3; ++i)
            verify(Qt.colorEqual(p.degrade[i], c[i]), "COR_DO_OLHO " + d.tag + ": " + p.degrade[i] + ", e não " + c[i])
        verify(Qt.colorEqual(p.color, c[3]), "FIO_DO_OLHO " + d.tag)
        verify(Qt.colorEqual(des.cor, c[4]), "DESENHO_DO_OLHO " + d.tag)
        compare(aVista(findChild(olho, "riscoDoOlho")), d.oculto, "RISCO")
        for (let i = 0; i < 3; ++i)
            verify(Tema.paletas.contraste(des.cor, p.degrade[i]) >= 3, "CONTRASTE_DO_OLHO")
        for (const s of [Tema.fundo, Tema.cartao])
            verify(Tema.paletas.contraste(p.degrade[1], s) >= 3 || Tema.paletas.contraste(des.cor, s) >= 3, "o olho some no fundo")
    }

    // ---- a seta ----
    function test_seta_data() { return modos.map(m => ({tag: m})) }
    function test_seta(d) {
        Tema.tema = d.tag
        for (const [s, lado] of [[seta, 48], [pequena, 40]]) {
            compare(s.width, lado, "TAMANHO_DA_SETA"); compare(s.height, lado)
            compare(s.background.radius, lado / 2)
            compare(s.background.border.width, 0, "CONTORNO na seta")
            compare(todos(s.background, i => i.jeito !== undefined && aVista(i)).length, 1, "SOMBRA da seta")
            compare(todos(s, i => i.text !== undefined && i.text !== "").filter(i => i !== s).length, 0, "TEXTO na seta")
            compare(s.Accessible.name, "Voltar")
            verify(Qt.colorEqual(s.cor, Tema.acao), "COR_DA_SETA")
            verify(Tema.paletas.contraste(s.cor, s.background.color) >= 4.5, "CONTRASTE_DA_SETA " + Tema.paletas.contraste(s.cor, s.background.color).toFixed(2))
        }
        // No meio da primeira linha do título.
        const t = lugar(titulo), a = lugar(seta)
        fuzzyCompare(t.y + titulo.contentHeight / titulo.lineCount / 2, (a.y + a.b) / 2, 1, "a seta não está na linha do título")
        cliques.clear()
        pequena.forceActiveFocus(Qt.TabFocusReason)
        verify(aVista(findChild(pequena, "anelDaSeta")), "ANEL da seta")
        for (const k of [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space])
            keyClick(k)
        mouseClick(pequena)
        compare(cliques.count, 4)
    }

    // ---- o topo ----
    // Quantos pontos de letra do título caem no lugar do estado (com ele apagado), com 4 px de folga.
    function tintaDoTituloEm(rotulos) {
        for (const r of rotulos)
            r.opacity = 0
        const f = grabImage(lente), e = Screen.devicePixelRatio
        let n = 0
        for (const r of rotulos) {
            if (!r.visible)
                continue
            const p = lugar(r)
            for (let x = p.x - 4; x < p.d; x += 0.5)
                for (let y = p.y; y < p.b; y += 0.5)
                    if (Tema.paletas.contraste(f.pixel(Math.floor(x * e), Math.floor(y * e)), Tema.fundo) > 1.5) ++n
        }
        for (const r of rotulos)
            r.opacity = 1
        return n
    }
    readonly property string comprido: "Junta homocinética do lado da roda Volkswagen Gol Geração 5 1.0 e 1.6 com ABS, 22 estrias"
    function test_topo_data() {
        const l = []
        for (const [x, y] of [[1920, 1080], [1366, 768], [1280, 760], [1000, 760], [760, 760], [480, 340], [400, 800]])
            for (const t of ["Peça", comprido])
                l.push({tag: x + "x" + y + (t === comprido ? " título longo" : ""), l: x, a: y, t: t, fina: x < 760})
        return l
    }
    function test_topo(d) {
        topo.titulo = d.t
        largura(d.l, d.a)
        verify(aVista(guardado) && aVista(naoSalvo), "GUARDADO_E_NAO_SALVO à vista")
        verify(!d.fina || tintaDoTituloEm([guardado, naoSalvo]) === 0, "ENCOSTA: o título passa por cima do estado")
        const caixas = [seta, titulo, guardado, naoSalvo, olho, etiqueta, salvar].map(lugar)
        const [s, t, g, n, o, e, v] = caixas
        for (const c of caixas) {
            verify(c.x >= 19.5 && c.d <= d.l - 19.5, "SAI_DA_TELA: " + c.n + " de " + c.x + " a " + c.d)
            verify(c.b <= lugar(abaixo).y + 0.5, "o topo passa por cima do que vem embaixo: " + c.n)
        }
        for (let i = 0; i < caixas.length; ++i)
            for (let j = i + 1; j < caixas.length; ++j) {
                const p = caixas[i], q = caixas[j]
                // Na janela fina, as linhas de baixo do título passam por baixo do estado: a conta é pela tinta, em cima.
                if (d.fina && p === t && (q === g || q === n))
                    continue
                verify(p.d <= q.x + 0.5 || q.d <= p.x + 0.5 || p.b <= q.y + 0.5 || q.b <= p.y + 0.5, "ENCOSTA: " + p.n + " e " + q.n)
            }
        verify(!titulo.truncated && titulo.width >= 110, "o título ficou espremido em " + titulo.width)
        for (const r of [guardado, naoSalvo])
            verify(!r.truncated && r.contentWidth <= r.width + 0.5 && r.contentHeight <= r.height + 0.5, "CORTADO: " + r.text)
        // O estado fica na faixa da seta, à direita do título; são as ações que descem.
        verify(g.y < s.b && n.y < s.b && (d.fina || g.x >= t.d - 0.5), "ESTADO_NO_ALTO: " + g.y + " e " + n.y + ", com a seta até " + s.b)
        verify(topo.acoesEmbaixo ? o.y >= s.b && e.y >= s.b && v.y >= s.b && Math.abs(n.d - (d.l - 20)) < 1 : o.x > n.d && Math.abs(v.d - (d.l - 20)) < 1,
               "ACOES_DESCEM: " + topo.acoesEmbaixo)
        compare(topo.acoesEmbaixo, d.l < 1000 || d.t === comprido, "AS_ACOES_DESCEM")
        verify(o.x < e.x && e.x < v.x || topo.acoesEmbaixo, "a ordem das ações")
    }
    // Sem o que dizer, o lugar do estado some; e quem não tem olho não deixa o vazio dele.
    function test_topo_sem_estado() {
        guardado.visible = false; naoSalvo.visible = false
        assentar(fundo, 30)
        compare(estado.implicitWidth, 0)
        fuzzyCompare(lugar(salvar).d, 1260, 0.5)
        topo.sensivel = false
        assentar(fundo, 30)
        verify(!aVista(olho))
        fuzzyCompare(lugar(etiqueta).x, lugar(salvar).x - 10 - etiqueta.width, 0.5)
        // Volta sozinho, no mesmo lugar.
        naoSalvo.visible = true
        assentar(fundo, 30)
        verify(aVista(naoSalvo) && lugar(naoSalvo).d <= lugar(etiqueta).x - 10, "ESTADO voltou por cima dos botões")
    }

    // Escondido quando a tela abre, desenhado quando aparece: a conta do lugar dele pode estar certa e o texto não sair
    // (acontecia no Qt 6.12, com o rótulo que passava pela linha dos botões).
    function test_estado_que_aparece_depois() {
        tardioGuardado.s = ""
        assentar(fundo, 60)
        const escuros = () => {
            const f = grabImage(lente), e = Screen.devicePixelRatio, p = lugar(tardioGuardado)
            let n = 0
            for (let x = p.x; x < p.d; ++x)
                for (let y = p.y; y < p.b; ++y)
                    if (Tema.paletas.contraste(f.pixel(Math.floor(x * e), Math.floor(y * e)), Tema.fundo) > 3) ++n
            return n
        }
        tardioGuardado.s = "Guardado às 14:32"
        assentar(fundo, 100)
        verify(aVista(tardioGuardado) && tardioGuardado.width > 60)
        verify(escuros() > 100, "ESTADO_NAO_DESENHADO: " + escuros() + " pontos de letra")
        tardioGuardado.s = ""
    }
    // Na janela mínima, o topo não toma a tela: o que vem embaixo do título passa por baixo do estado, e o título não é
    // partido no meio da palavra.
    function test_topo_na_janela_minima() {
        largura(340, 480)
        tardioGuardado.s = "Guardado às 14:32"
        assentar(fundo, 60)
        const t = findChild(tardio, "tituloDoTopo"), a = lugar(t), g = lugar(tardioGuardado)
        compare(t.lineCount, 1, "TITULO_PARTIDO")
        verify(a.x + t.contentWidth <= g.x, "ENCOSTA")
        const sub = todos(tardio, i => i.text === tardio.subtitulo)[0], s = lugar(sub)
        verify(s.y >= g.b - 0.5 && s.d >= 319.5, "SUBTITULO_ESPREMIDO: até " + s.d)
        verify(tardio.implicitHeight <= 180, "TOPO_ALTO: " + tardio.implicitHeight)
        verify(lugar(imprimir).y >= s.b && lugar(imprimir).d <= 320.5)
        // Uma palavra comprida ao lado do estado: o título diminui, e não parte.
        tardio.titulo = "Configurações"
        tardioGuardado.s = "Não salvo"
        assentar(fundo, 60)
        const cheio = t.font.pixelSize
        verify(t.lineCount === 1 && cheio >= 24 && lugar(t).x + t.contentWidth <= lugar(tardioGuardado).x, "TITULO_PARTIDO em " + t.lineCount + " linhas de " + cheio)
        tardioGuardado.s = ""
        assentar(fundo, 60)
        compare(t.font.pixelSize, tardio.tamanhoTitulo, "sem o estado, o título volta ao tamanho dele")
        // Quase coube numa linha: diminui um pouco em vez de tomar outra.
        largura(400)
        tardio.titulo = "Estoque / Fornecedores"
        assentar(fundo, 60)
        verify(t.lineCount === 1 && t.font.pixelSize >= tardio.tamanhoTitulo * 0.88, "TITULO_NUMA_LINHA: " + t.lineCount + " de " + t.font.pixelSize)
        // Um estado comprido quebra a linha no canto dele, e não espreme o título.
        tardio.titulo = "Etiquetas"
        tardioGuardado.s = "Rascunho retomado (guardado às 14:32 de 22/12)"
        assentar(fundo, 60)
        verify(tardioGuardado.lineCount > 1 && lugar(tardioGuardado).d <= 380.5, "ESTADO_COMPRIDO: até " + lugar(tardioGuardado).d)
        verify(t.lineCount === 1 && lugar(t).x + t.contentWidth <= lugar(tardioGuardado).x, "ESTADO_COMPRIDO espreme o título: " + t.lineCount)
        tardioGuardado.s = ""
    }
    // De 340 a 400, o estado não aperta o título: só as linhas ao lado dele são mais curtas.
    function test_estado_nao_aperta_o_titulo_data() {
        const l = []
        for (const x of [340, 360, 380, 400])
            for (const t of ["Ordem de serviço nº 12345", "OS 1234 · ABC1D23", "Recebimento de Marina de Albuquerque", "Pastilha de freio dianteira Gol G5", "Etiquetas"])
                for (const e of ["Guardado às 14:32", "Não salvo", "Rascunho retomado (guardado às 14:32 de 22/12)"])
                    l.push({tag: x + " " + t + " · " + e, l: x, t: t, e: e})
        return l
    }
    function test_estado_nao_aperta_o_titulo(d) {
        largura(d.l, 800)
        const t = findChild(tardio, "tituloDoTopo")
        tardio.titulo = d.t
        tardioGuardado.s = ""
        assentar(fundo, 60)
        const sem = {linhas: t.lineCount, letra: t.font.pixelSize}
        tardioGuardado.s = d.e
        assentar(fundo, 60)
        compare(tintaDoTituloEm([tardioGuardado]), 0, "ENCOSTA")
        verify(!t.truncated, "título cortado")
        // Com o estado, no máximo uma linha a mais (duas, no aviso comprido); e, no título da ordem de serviço, nenhuma.
        const sobra = d.e.length > 20 ? 2 : d.t.indexOf("Ordem") === 0 ? 0 : 1
        verify(t.lineCount <= sem.linhas + sobra, "APERTADO: " + sem.linhas + " linhas sem o estado e " + t.lineCount + " com ele")
        verify(t.font.pixelSize >= 26, "LETRA: " + sem.letra + " sem o estado e " + t.font.pixelSize + " com ele")
        tardioGuardado.s = ""
        tardio.titulo = "Etiquetas"
    }
    // O estado é quem declara que é: um texto qualquer que a tela ponha entre os botões fica entre eles.
    function test_so_quem_declara_e_estado() {
        largura(1280, 800)
        compare(findChild(topo, "estadoDoTrabalho"), guardado.parent, "o estado fora do lugar dele")
        const comum = findChild(comTexto, "textoComum"), dono = findChild(comTexto, "estadoDeclarado")
        compare(comum.parent, botaoDoTexto.parent, "ENTRE_OS_BOTOES")
        compare(dono.parent, findChild(comTexto, "estadoDoTrabalho"), "o Text que declara é o estado")
        verify(lugar(dono).d <= lugar(comum).x + 0.5 && lugar(comum).d <= lugar(botaoDoTexto).x + 0.5, "fora de ordem")
    }
    // Na janela fina, os botões ficam ao lado da seta quando cabem ali; se não, começam na borda, por baixo dela.
    function test_acoes_desde_a_borda() {
        largura(400, 800)
        compare(lugar(olho).x, 20, "DESDE_A_BORDA")
        verify(lugar(salvar).y < lugar(etiqueta).b, "olho, Etiqueta e Salvar não cabem na mesma linha")
        verify(lugar(olho).y >= lugar(seta).b, "o olho por cima da seta")
        const outros = [etiqueta, salvar, guardado, naoSalvo]
        try {
            for (const i of outros)
                i.visible = false
            topo.subtitulo = ""
            for (const [a, folga] of [[800, 10], [480, 4]]) {
                largura(400, a)
                verify(Math.abs(lugar(olho).x - lugar(titulo).x) < 1, "AO_LADO_DA_SETA: x " + lugar(olho).x)
                // Na janela baixa, um degrau menor (01 §4), e nada por cima do título.
                fuzzyCompare(lugar(olho).y - lugar(titulo).b, folga, 1, "FOLGA_DO_TOPO com " + a)
            }
        } finally {
            for (const i of outros)
                i.visible = true
            topo.subtitulo = "Código 0142"
        }
        largura(1280)
        topo.titulo = comprido
        assentar(fundo, 40)
        verify(topo.acoesEmbaixo && Math.abs(lugar(olho).x - lugar(titulo).x) < 1, "na janela larga, as ações ficam embaixo do título")
    }

    // ---- no programa inteiro ----
    function abrirPrograma() {
        Api.respostas = {
            lembranca_ler: () => ({ok:true, dados:{de:w.estado.usuario.id, estado:null}}),
            lembranca_guardar: d => d.de === w.estado.usuario.id
                ? {ok:true, dados:{guardado:d.estado!==null, apagado:d.estado===null}} : {ok:false},
            menu: {ok: true, dados: {todos: [{id: "pecas", titulo: "Peças", icone: "chave", disponivel: true, fixo: false, podeFixar: true}]}},
            avisos_do_dia: {ok: true, dados: []}, trabalho_listar: {ok: true, dados: []},
            produtos_buscar: {ok: true, dados: {itens: [], total: 0, temMais: false}},
            caixa_estado: {ok: true, dados: {aberto: false, resumo: null, caixa: "Caixa 1", historico: [], lojaToda: false, gaveta: null,
                                          souGaveta: false, caixaDaLoja: null, computadores: []}}
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.width = 1280; w.height = 760
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana Souza"}, loja: "Loja", caixa: "Caixa 1"}
        verify(w.trocarPara("TelaInicio"))
        passar(300)
    }
    function cleanup() { if (w) { w.visible = false; w.destroy(); wait(20); w = null } }
    function telaAtual() { return String(todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0].currentItem).split("_")[0] }
    function test_r13_f12_com_a_confirmacao_de_compra_aberta() {
        abrirPrograma()
        let confirmou = false
        for (const oculto of [true, false]) {
            Tema.oculto = oculto
            const aviso = "Compra de R$ 725,50. As parcelas somam R$ 370,00 a mais. Confira com o gerente."
            w.confirmar("Lançar no estoque?", aviso, "Lançar", () => confirmou = true)
            const texto = () => todos(w.Overlay.overlay, i => i.visible && typeof i.text === "string" &&
                                     i.text.startsWith("Compra de R$ "))[0]?.text || ""
            tryCompare(w, "active", true)
            tryVerify(() => texto() === Tema.sigiloTexto(aviso), 2000, "T121_TEXTO_DA_CONFIRMACAO")
            passar(300)
            keyClick(Qt.Key_F12)
            passar(100)
            compare(Tema.oculto, !oculto, "T121_F12_NA_CONFIRMACAO")
            compare(texto(), Tema.sigiloTexto(aviso))
            compare(texto().includes("725,50"), oculto)
            compare(texto().includes("370,00"), oculto)
            verify(!confirmou && w.janelinhasAbertas.length > 0)
            keyClick(Qt.Key_F12)
            passar(100)
            compare(Tema.oculto, oculto)
            compare(texto(), Tema.sigiloTexto(aviso))
            keyClick(Qt.Key_Escape)
            tryVerify(() => w.janelinhasAbertas.length === 0, 2000, "Esc não fechou")
            verify(!confirmou)
        }
    }
    function test_esc_igual_a_seta_e_f12() {
        abrirPrograma()
        for (const jeito of ["esc", "seta", "teclado"]) {
            w.abrirFuncao({id: "pecas", titulo: "Peças", disponivel: true})
            tryVerify(() => telaAtual() === "TelaPecas", 2000)
            passar(300)
            const s = todos(w.contentItem, i => i.objectName === "setaDeRetorno" && aVista(i))[0]
            verify(s, "Peças sem a seta")
            compare(s.width, 48)
            if (jeito === "esc") keyClick(Qt.Key_Escape)
            else if (jeito === "seta") mouseClick(s)
            else { s.forceActiveFocus(Qt.TabFocusReason); keyClick(Qt.Key_Return) }
            tryVerify(() => telaAtual() === "TelaInicio", 2000, "ESC_IGUAL_A_SETA: " + jeito)
        }
        w.abrirFuncao({id: "pecas", titulo: "Peças", disponivel: true})
        tryVerify(() => telaAtual() === "TelaPecas", 2000)
        const antes = Tema.oculto
        keyClick(Qt.Key_F12)
        compare(Tema.oculto, !antes, "F12")
        keyClick(Qt.Key_F12)
        compare(Tema.oculto, antes, "F12")
    }
  }
}
"""

def estados_sem_dizer(raiz):
    """Os Rotulo postos direto num topo que não dizem se são o estado do trabalho (`estadoDoTopo`): iriam para os botões."""
    achados = []
    for p in sorted((raiz / "app/qml").glob("*.qml")):
        texto = re.sub(r'"(?:[^"\\\n]|\\.)*"|//[^\n]*', lambda m: "" if m[0][0] == "/" else '""', p.read_text(encoding="utf-8"))
        pilha = []
        for m in re.finditer(r"(\w*)\s*\{|\}|\bproperty bool estadoDoTopo\b", texto):
            if m[0] == "}":
                if pilha and pilha[-1][2] is False:
                    achados.append(f"{p.name}:{pilha[-1][1]}")
                pilha = pilha[:-1]
            elif m[0].endswith("{"):
                no_topo = m[1] == "Rotulo" and pilha and pilha[-1][0] in ("Cabecalho", "TopoComSeta")
                pilha.append([m[1], texto.count("\n", 0, m.start()) + 1, False if no_topo else None])
            elif pilha and pilha[-1][2] is False:
                pilha[-1][2] = True
    return achados


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    mudos = estados_sem_dizer(raiz)
    if mudos:
        print("REPROVADO: ESTADO_SEM_DIZER (falta `readonly property bool estadoDoTopo`): " + ", ".join(mudos))
    casos = ["Cabecalho024::" + c for c in sys.argv[2:]]
    raise SystemExit(max(bancada.rodar(raiz, CENA, api=API, extras={"Sistema": SISTEMA}, casos=casos, escala=e) for e in ("1", "1.5")) or bool(mudos))
