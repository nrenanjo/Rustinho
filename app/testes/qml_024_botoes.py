#!/usr/bin/env python3
"""024 T064. Os botões (01 §2.5 e §7.1), com o Botao.qml de verdade, nos quatro modos.

- altura 44 (34 no pequeno) e raio de metade da altura; a área de clicar nunca tem menos de 40;
- os cinco tipos: principal (degradê), secundário claro, discreto, perigo e perigo suave; nenhum com contorno, todos com
  sombra (o discreto não); o texto de cada um dá para ler;
- apertar, tremer e soltar aciona uma vez; com a trava do segundo clique (Main) ligada, o clique não passa;
- o motivo do desabilitado está na dica do mouse (texto puro) e no leitor de tela, e some quando ele volta;
- Tab, anel de foco por fora, Enter e Espaço; o texto comprido corta com "…" e não passa por cima do vizinho.

A tecla presa está em qml_024_teclas.py. Roda a 100% e a 150%.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_botoes.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

Item {
    width: 900; height: 420

    // Quem atende os serviços da tela, no lugar da janela principal: a trava do segundo clique.
    QtObject {
        id: janela
        property bool descartandoCliqueNaLista: false
        property bool conferindoLinhaDoToque: false
        property bool mudou: false
        property int toques: 0
        property var registrados: []
        function conferirToqueAgora() { return mudou }
        function anotarToqueNoBotao() { ++toques }
        function registrarToqueNoBotao(b) { registrados.push(b) }
    }

    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        Item { id: antes; objectName: "antes"; width: 10; height: 10; activeFocusOnTab: true }
        Row {
            x: 40; y: 40; spacing: 24
            Botao { id: principal; text: "Salvar"; icone: "check"; atalho: "F2" }
            Botao { id: secundario; text: "Etiqueta"; tipo: "secundario"; atalho: "F4" }
            Botao { id: discreto; text: "Agora não"; tipo: "discreto" }
            Botao { id: perigo; text: "Apagar"; tipo: "perigo" }
            Botao { id: suave; text: "Cancelar OS"; tipo: "perigoSuave" }
        }
        Row {
            x: 40; y: 140; spacing: 24
            Botao { id: pequeno; text: "Conferir"; pequeno: true }
            Botao { id: soIcone; icone: "lixeira"; pequeno: true; tipo: "perigoSuave" }
            Botao { id: parado; text: "Receber"; enabled: false; motivoDesabilitado: "Escolha <b>um</b> cliente primeiro." }
            BotaoCartao { id: resolver; text: "Resolver" }
            BotaoCartao { id: depois; text: "Depois"; principal: false }
        }
        Botao { id: apertado; x: 40; y: 240; width: 130; text: "Um texto comprido demais para este lugar" }
        Botao { id: vizinho; x: 180; y: 240; text: "Vizinho"; tipo: "secundario" }
    }
    SignalSpy { id: cliques; signalName: "clicked" }
    // O grabImage corta a foto nas medidas do item sem contar a escala: por aqui ela sai inteira a 150%.
    Item { id: lente; width: fundo.width * Screen.devicePixelRatio; height: fundo.height * Screen.devicePixelRatio }

  TestCase {
    name: "Botoes024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
    readonly property var tipos: [principal, secundario, discreto, perigo, suave]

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
    function escrito(b, s) { return todos(b.contentItem, i => i.text === s && aVista(i))[0] || null }
    function init() {
        verify(ServicosDaTela.registrar(janela))
        Tema.tema = "dely"; Tema.largura = 1280; Tema.altura = 760
        janela.descartandoCliqueNaLista = false
        janela.conferindoLinhaDoToque = false
        janela.mudou = false
        antes.forceActiveFocus()
        mouseMove(fundo, 2, 400)
    }
    function cleanupTestCase() { ServicosDaTela.desregistrar(janela); Tema.tema = "dely"; Tema.largura = 1280 }

    function test_medidas() {
        for (const b of tipos.concat(resolver, depois)) {
            compare(b.background.height, 44, "ALTURA de " + b.text)
            compare(b.background.radius, b.background.height / 2, "RAIO de " + b.text)
        }
        compare(pequeno.background.height, 34, "ALTURA do pequeno")
        compare(pequeno.background.radius, 17, "RAIO do pequeno")
        for (const b of tipos.concat(resolver, depois, pequeno, soIcone))
            verify(b.width >= 40 && b.height >= 40, "ALVO menor que 40: " + (b.text || b.icone))
        // O lugar de clicar passa do desenho: um clique fora da pílula pequena, e dentro dos 40, vale.
        cliques.target = pequeno; cliques.clear()
        mouseClick(pequeno, pequeno.width / 2, 1)
        compare(cliques.count, 1, "ALVO: o clique na beira não valeu")
        // O texto não fica fora da pílula, e o desenho fica no meio do lugar de clicar.
        for (const b of tipos.concat(pequeno)) {
            const r = todos(b.contentItem, i => i.text === b.text)[0], p = r.mapToItem(b.background, 0, 0)
            verify(p.x >= 8 && p.x + r.width <= b.background.width - 8 && p.y >= 0 && p.y + r.height <= b.background.height, "texto fora: " + b.text)
        }
    }
    function test_cores_data() { return modos.map(m => ({tag: m})) }
    function test_cores(d) {
        Tema.tema = d.tag
        for (const s of ["fundo", "cartao"]) {
            fundo.color = Tema[s]
            wait(20)
            for (const b of tipos) {
                compare(b.background.border.width, 0, "CONTORNO em " + b.text)
                compare(todos(b.background, i => i.jeito !== undefined && aVista(i)).length, b === discreto ? 0 : 1, "SOMBRA de " + b.text)
                const onde = Tema.superficie(b.background.color, fundo.color)
                verify(Tema.paletas.contraste(b.corTexto, onde) >= 4.5, "CONTRASTE " + b.text + " em " + s + ": " + Tema.paletas.contraste(b.corTexto, onde).toFixed(2))
            }
            for (const c of [Tema.acaoInicio, Tema.acaoFim])
                verify(Tema.paletas.contraste(principal.corTexto, c) >= 4.5, "CONTRASTE nas pontas do degradê")
        }
        fundo.color = Qt.binding(() => Tema.fundo)
        // Cada tipo com o desenho dele.
        verify(Qt.colorEqual(secundario.background.color, Tema.secundario) && Qt.colorEqual(secundario.corTexto, Tema.acao), "SECUNDARIO")
        verify(Qt.colorEqual(suave.background.color, Tema.selo.perigo.fundo) && Qt.colorEqual(suave.corTexto, Tema.selo.perigo.texto), "PERIGO_SUAVE")
        verify(Qt.colorEqual(perigo.background.color, Tema.erro), "PERIGO")
        compare(discreto.background.color.a, 0, "DISCRETO com fundo")
        // O degradê é o do tema, de um lado ao outro, e a ponta é redonda.
        wait(30)
        const f = grabImage(lente), l = principal.background.width, e = Screen.devicePixelRatio, o = principal.background.mapToItem(fundo, 0, 0)
        const cor = (x, y) => f.pixel(Math.floor((o.x + x) * e), Math.floor((o.y + y) * e))
        const longe = (a, b) => Math.max(Math.abs(a.r - b.r), Math.abs(a.g - b.g), Math.abs(a.b - b.b))
        const entre = t => Qt.rgba(Tema.acaoInicio.r + (Tema.acaoFim.r - Tema.acaoInicio.r) * t, Tema.acaoInicio.g + (Tema.acaoFim.g - Tema.acaoInicio.g) * t,
                                   Tema.acaoInicio.b + (Tema.acaoFim.b - Tema.acaoInicio.b) * t, 1)
        for (const x of [10, l / 2, l - 10])
            verify(longe(cor(x, 32), entre(x / l)) < 0.03, "DEGRADE em " + x + ": " + cor(x, 32) + ", e não " + entre(x / l))
        verify(longe(cor(1, 1), Tema.acaoInicio) > 0.1, "o canto do botão não é redondo")
    }
    function test_um_clique_so_data() { return [{tag: "44", b: principal}, {tag: "34", b: pequeno}, {tag: "cartao", b: resolver}] }
    function test_um_clique_so(d) {
        cliques.target = d.b; cliques.clear()
        const x = d.b.width / 2, y = d.b.height / 2
        mousePress(d.b, x, y)
        for (const [i, j] of [[2, 1], [-3, 2], [4, -2], [-1, 3], [0, 0]])
            mouseMove(d.b, x + i, y + j)
        compare(cliques.count, 0, "acionou antes de soltar")
        mouseRelease(d.b, x + 3, y - 2)
        compare(cliques.count, 1, "UMA_VEZ")
        // Saiu do botão antes de soltar: desistiu.
        mousePress(d.b, x, y)
        mouseMove(d.b, x, y + 200)
        mouseRelease(d.b, x, y + 200)
        compare(cliques.count, 1, "DESISTIR")
    }
    // A lista mudou debaixo do ponteiro (Main): por um instante, o segundo clique no mesmo ponto não vale.
    function test_trava_do_segundo_clique() {
        cliques.target = principal; cliques.clear()
        janela.registrados = []
        mouseClick(principal)
        compare(cliques.count, 1)
        // É por aqui que a janela sabe em que linha foi o toque, para notar que a lista mudou debaixo dele.
        verify(janela.registrados.length === 1 && janela.registrados[0] === principal, "TOQUE_REGISTRADO")
        janela.descartandoCliqueNaLista = true
        mouseClick(principal)
        compare(cliques.count, 1, "TRAVA_DO_SEGUNDO_CLIQUE")
        janela.descartandoCliqueNaLista = false
        // A janela ainda confere se a lista mudou: na hora do toque, ela responde.
        janela.conferindoLinhaDoToque = true
        janela.mudou = true
        mouseClick(principal)
        compare(cliques.count, 1, "TRAVA_CONFERINDO")
        janela.mudou = false
        mouseClick(principal)
        compare(cliques.count, 2, "a conferência engoliu um clique bom")
        janela.conferindoLinhaDoToque = false
        mouseClick(principal)
        compare(cliques.count, 3, "a trava não soltou")
    }
    function dicaDe(b) {
        const l = Array.from(b.data).concat(Array.from(b.resources), Array.from(b.children)).find(x => x && x.item !== undefined && x.sourceComponent !== undefined)
        return l ? l.item : null
    }
    function test_motivo_do_desabilitado() {
        compare(parado.background.opacity, 0.5, "DESABILITADO")
        compare(parado.contentItem.opacity, 0.5, "DESABILITADO")
        cliques.target = parado; cliques.clear()
        mouseClick(parado)
        compare(cliques.count, 0)
        verify(parado.Accessible.description === parado.motivoDesabilitado, "MOTIVO no leitor de tela")
        mouseMove(parado, 20, 20)
        tryVerify(() => dicaDe(parado) && dicaDe(parado).visible, 2000, "MOTIVO na dica")
        compare(dicaDe(parado).text, "Escolha <b>um</b> cliente primeiro.")
        compare(dicaDe(parado).contentItem.textFormat, Text.PlainText, "a dica lê marcas")
        parado.enabled = true
        wait(30)
        verify(!dicaDe(parado), "a dica ficou depois de o botão voltar")
        compare(parado.Accessible.description, "")
        parado.enabled = false
        mouseMove(fundo, 2, 400)
        tryVerify(() => !dicaDe(parado), 1000, "a dica ficou sem o mouse")
        // Quem não diz o motivo não mostra uma dica vazia.
        secundario.enabled = false
        mouseMove(secundario, 20, 20)
        wait(700)
        verify(!dicaDe(secundario), "dica vazia")
        secundario.enabled = true
    }
    function test_teclado() {
        const anel = b => findChild(b, "anelDoBotao")
        const ordem = [principal, secundario, discreto, perigo, suave, pequeno, soIcone, resolver, depois]
        for (const b of ordem) {
            keyClick(Qt.Key_Tab)
            verify(b.activeFocus, "TAB em " + (b.text || b.icone))
            verify(aVista(anel(b)), "ANEL de " + (b.text || b.icone))
            const a = anel(b).mapToItem(b.background, 0, 0)
            verify(a.x < 0 && a.y < 0, "o anel não fica por fora")
        }
        depois.forceActiveFocus(Qt.TabFocusReason)
        for (const t of [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space]) {
            cliques.target = depois; cliques.clear()
            keyClick(t)
            compare(cliques.count, 1, "TECLA")
        }
        mouseClick(principal)
        verify(!aVista(anel(principal)), "o clique do mouse deixou o anel")
    }
    function test_atalho_escrito() {
        verify(escrito(principal, "F2") && escrito(secundario, "F4"), "ATALHO")
        verify(escrito(principal, "F2").font.pixelSize >= 13, "o atalho é pequeno demais")
        const larga = principal.width
        Tema.largura = 400
        wait(30)
        verify(!escrito(principal, "F2"), "ATALHO na janela estreita")
        verify(principal.width < larga, "o lugar do atalho ficou vazio")
    }
    function test_texto_comprido() {
        const r = todos(apertado.contentItem, i => i.text === apertado.text)[0]
        verify(r.truncated, "TEXTO_COMPRIDO")
        const p = r.mapToItem(apertado, 0, 0)
        verify(p.x >= 0 && p.x + r.width <= apertado.width, "o texto passa por cima do vizinho")
        verify(apertado.x + apertado.background.x + apertado.background.width <= vizinho.x, "a pílula passa por cima do vizinho")
    }
  }
}
"""


def nas_telas(raiz):
    """O tipo "contorno" acabou em todas as telas; o assistente de XML foi o último (T156)."""
    return [f"{p.name}:{n}" for p in sorted((raiz / "app/qml").glob("*.qml")) if p.name != "Botao.qml"
            for n, linha in enumerate(p.read_text(encoding="utf-8").splitlines(), 1) if re.search(r'\btipo:.*"contorno"', linha)]


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Botoes024::" + c for c in sys.argv[2:]]
    codigo = max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.5"))
    sobras = nas_telas(raiz)
    if sobras:
        print("REPROVADO: botão com contorno em " + ", ".join(sobras))
    raise SystemExit(codigo or bool(sobras))
