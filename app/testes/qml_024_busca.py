#!/usr/bin/env python3
"""024 T068. A barra de busca (01 §7.1, RF-20), nos quatro modos.

- o brilho é uma imagem só, a do modo em uso (eram 30 retângulos e 4 anéis), na cor viva do tema, que cai aos poucos, sem
  degrau, nas três alturas de barra e nas duas pontas, e acaba antes do cartão vizinho, que fica inteiro (1,20:1);
- 52 de altura, 44 na janela média; o contorno passa de 3:1 na barra, do começo ao fim dela; o foco e o erro se veem;
- sem lupa, com Colar à esquerda e Copiar à direita;
- o "F11" fica dentro da barra só onde a tela pede: em Peças aparece; na busca do balcão, não;
- o leitor de código, rápido, não perde letra, e o Enter dele confirma uma vez só, com o código inteiro;
- o rótulo em cima da barra continua legível sobre o brilho.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_busca.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Layouts
import QtTest
import rustinho

Item {
    id: raiz
    width: 900; height: 560

    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        Campo { id: busca; x: 60; y: 40; width: 420; icone: "busca"; atalho: "F11"; dica: "Buscar peça"
                onEditado: { edicoes++; if (texto !== "") ultimo = texto }
                onConfirmado: confirmados = confirmados.concat([texto]) }
        SuperficieCartao { id: vizinho; x: 60; y: busca.y + busca.height + 14; width: 420; height: 70 }
        Campo { id: semSelo; x: 540; y: 40; width: 300; icone: "busca" }
        Campo { id: doInicio; x: 60; y: 240; width: 420; colarCopiar: true; altura: 56; rotulo: "Peça" }
        Campo { id: comum; x: 540; y: 240; width: 300 }
        Item { id: longe; x: 880; y: 540; width: 10; height: 10 }
    }
    property int edicoes: 0
    property string ultimo: ""
    property var confirmados: []

    // O grabImage corta a foto nas medidas do item sem contar a escala: por aqui ela sai inteira.
    Item { id: lente; width: fundo.width * Screen.devicePixelRatio; height: fundo.height * Screen.devicePixelRatio }
    Loader { id: telaDeVerdade; width: 1366; height: 768; visible: false }

  TestCase {
    name: "Busca024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]

    function luz(c) {
        const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
    }
    function razao(a, b) { const x = luz(a) + 0.05, y = luz(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
    function longeDe(a, b) { return Math.abs(a.r - b.r) + Math.abs(a.g - b.g) + Math.abs(a.b - b.b) }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function nosModos() { return modos.map(m => ({tag: m})) }
    function ponto(foto, item, x, y) {
        const e = Screen.devicePixelRatio, p = item.mapToItem(fundo, x, y)
        return foto.pixel(Math.floor(p.x * e), Math.floor(p.y * e))
    }
    function init() {
        Tema.tema = "dely"; Tema.largura = 1280; Tema.altura = 900
        busca.altura = Qt.binding(() => 52)
        busca.erro = ""; busca.texto = ""; busca.enabled = true
        edicoes = 0; confirmados = []; ultimo = ""
        longe.forceActiveFocus()
    }
    function cleanupTestCase() { Tema.tema = "dely" }

    function test_uma_imagem_data() { return nosModos() }
    function test_uma_imagem(d) {
        Tema.tema = d.tag
        wait(30)
        const partes = todos(busca.entrada.background, i => i.visible)
        const imagens = partes.filter(i => i.source !== undefined)
        verify(partes.length <= 3, "a barra é desenhada com " + partes.length + " peças")
        compare(imagens.length, 1)
        compare(imagens[0].status, Image.Ready)
        verify(String(imagens[0].source).endsWith("/brilho-busca-" + d.tag.replace("_", "-") + ".png"), "brilho de outro tema: " + imagens[0].source)
        verify(partes.every(i => !i.layer || !i.layer.enabled), "camada fora da tela")
        // O campo comum não carrega brilho de busca nenhum.
        compare(todos(comum, i => i.source !== undefined && String(i.source) !== "").length, 0)
        // Com erro, o brilho é o do erro; desabilitada, a barra se apaga.
        busca.erro = "Não achei."
        verify(String(imagens[0].source).endsWith("/brilho-busca-erro.png"))
        tryCompare(imagens[0], "status", Image.Ready)
        busca.erro = ""
        busca.enabled = false
        compare(imagens[0].visible, false)
    }

    // O brilho, na foto: da cor viva junto da barra, cai sem degrau e acaba antes de 14, em cima, nas pontas e na diagonal.
    function test_brilho_data() {
        const casos = []
        for (const m of modos) for (const h of [44, 52, 56]) casos.push({tag: m + " " + h, modo: m, h: h})
        return casos
    }
    function test_brilho(d) {
        Tema.tema = d.modo
        busca.altura = d.h
        wait(40)
        const foto = grabImage(lente), c = busca.entrada.background, r = d.h / 2, viva = Tema.acaoViva, base = fundo.color
        compare(c.height, d.h)
        const lados = {alto: i => [c.width / 2, -i], esquerda: i => [-i, r], direita: i => [c.width + i - 0.01, r],
                       ponta: i => [r - (r + i) * Math.SQRT1_2, r - (r + i) * Math.SQRT1_2]}
        for (const n in lados) {
            const perfil = []
            for (let i = 1; i <= 16; ++i)
                perfil.push(longeDe(ponto(foto, c, ...lados[n](i)), base))
            const junto = ponto(foto, c, ...lados[n](1.5))
            // Do lado da cor viva, e não de outra: a mistura do fundo com ela.
            const parte = longeDe(junto, base) / longeDe(viva, base)
            verify(parte > 0.2 && parte < 0.9, n + ": o brilho junto da barra é " + parte.toFixed(2))
            for (const k of ["r", "g", "b"])
                verify(Math.abs(junto[k] - (base[k] + (viva[k] - base[k]) * parte)) < 0.06, n + ": o brilho não é da cor viva: " + junto)
            for (let i = 1; i < perfil.length; ++i) {
                verify(perfil[i] <= perfil[i - 1] + 0.012, n + ": o brilho cresce para fora: " + perfil.map(v => v.toFixed(2)))
                verify(perfil[i - 1] - perfil[i] < 0.35 * longeDe(viva, base), n + ": o brilho tem degrau: " + perfil.map(v => v.toFixed(2)))
            }
            verify(perfil[13] < 0.01, n + ": o brilho passa de 14: " + perfil.map(v => v.toFixed(2)))
        }
    }

    function test_vizinho_data() { return nosModos() }
    function test_vizinho(d) {
        Tema.tema = d.tag
        for (const estado of ["parada", "foco", "erro"]) {
            if (estado === "foco") busca.entrada.forceActiveFocus()
            if (estado === "erro") semRecado()
            vizinho.y = busca.y + 52 + 14
            wait(40)
            const foto = grabImage(lente)
            for (const t of [0.2, 0.5, 0.8]) {
                const x = vizinho.width * t
                const r = razao(ponto(foto, vizinho, x, -0.5), ponto(foto, vizinho, x, 4))
                verify(r >= 1.2, "com a barra (" + estado + "), o alto do cartão de baixo some: " + r.toFixed(2))
            }
        }
    }
    // O recado do erro empurraria o cartão: aqui interessa só o brilho.
    function semRecado() { busca.erro = "\\u200B" }

    function test_contorno_e_estados_data() { return nosModos() }
    function test_contorno_e_estados(d) {
        Tema.tema = d.tag
        const c = busca.entrada.background
        const fotoDe = () => { wait(40); return grabImage(lente) }
        const parada = fotoDe()
        for (const [x, fim] of [[60, "começo"], [c.width - 60, "fim"]]) {
            const contorno = ponto(parada, c, x, 0.5), dentro = ponto(parada, c, x, 8)
            verify(razao(contorno, dentro) >= 3, "contorno fraco no " + fim + ": " + razao(contorno, dentro).toFixed(2))
            verify(longeDe(contorno, Tema.buscaContorno) < 0.03, "contorno " + contorno)
            // A cor da barra vai do começo ao fim do degradê (no Cerejeira) e é a mesma onde não há degradê.
            const esperada = fim === "fim" ? Tema.buscaFundoFim : Tema.buscaFundo
            verify(longeDe(dentro, esperada) < 0.08, "a barra no " + fim + " é " + dentro + " em vez de " + esperada)
        }
        // O foco: o fio engrossa e o brilho quase dobra.
        busca.entrada.forceActiveFocus()
        const foco = fotoDe()
        verify(razao(ponto(parada, c, 200, 2.5), ponto(foco, c, 200, 2.5)) >= 3, "o fio não engrossa com o foco")
        verify(longeDe(ponto(foco, c, 200, -3), fundo.color) > 1.4 * longeDe(ponto(parada, c, 200, -3), fundo.color), "o brilho não cresce com o foco")
        // O erro não se confunde com o foco: o contorno muda de cor.
        busca.erro = "Não achei."
        const erro = fotoDe()
        verify(longeDe(ponto(erro, c, 200, 1), Tema.buscaContorno) > 0.2 && razao(ponto(erro, c, 200, 1), ponto(erro, c, 200, 8)) >= 3, "o erro não aparece")
    }

    function test_medidas() {
        for (const [h, esperada] of [[900, 52], [768, 44], [500, 52]]) {
            Tema.altura = h
            tryVerify(() => semSelo.entrada.background.height === esperada, 500, "janela de " + h + ": " + semSelo.entrada.background.height)
        }
        compare(doInicio.entrada.background.height, 56)
        compare(semSelo.entrada.background.radius, semSelo.entrada.background.height / 2, "a barra é uma cápsula")
    }

    function test_sem_lupa() {
        for (const c of [busca, semSelo, doInicio]) {
            const icones = todos(c, i => i.nome !== undefined && i.traco !== undefined && i.visible)
            compare(icones.map(i => i.nome).join(), "colar,copiar")
            const x = icones.map(i => i.mapToItem(c, 0, 0).x)
            verify(x[0] < 40 && x[1] > c.width - 60, "Colar à esquerda e Copiar à direita: " + x)
        }
    }

    function selo(c) { return todos(c, i => i.text === "F11" && i.visible) }
    function test_selo() {
        compare(selo(semSelo).length + selo(doInicio).length, 0, "selo que ninguém pediu")
        const s = selo(busca)[0]
        verify(!!s, "falta o selo")
        compare(s.font.pixelSize, 13)
        verify(razao(s.color, Tema.buscaFundo) >= 4.5)
        // Dentro da barra, entre o texto e o Copiar.
        const e = busca.entrada, copiar = todos(busca, i => i.nomeAcessivel === "Copiar a busca")[0]
        const x = s.mapToItem(e, 0, 0).x
        verify(x >= e.width - e.rightPadding && x + s.width <= copiar.x, "o selo cobre o texto ou o Copiar")
        Tema.largura = 700
        compare(selo(busca).length, 0, "na janela estreita o selo sai")
    }
    // As telas de verdade: em Peças o selo aparece; no balcão, o F11 abre Peças, e a busca não o oferece.
    function test_selo_nas_telas_data() { return [{tag: "Peças", tela: "TelaPecas", n: 1}, {tag: "balcão", tela: "TelaVender", n: 0}] }
    function test_selo_nas_telas(d) {
        telaDeVerdade.source = "rustinho/" + d.tela + ".qml"
        compare(telaDeVerdade.status, Loader.Ready)
        const b = todos(telaDeVerdade.item, i => i.icone === "busca" && i.colarCopiar === true)
        compare(b.length, 1, "a busca de " + d.tag)
        compare(b[0].atalho, d.n ? "F11" : "")
        telaDeVerdade.source = ""
    }

    // O leitor: 44 letras coladas umas nas outras, com o Enter no fim, três vezes seguidas.
    function test_leitor() {
        const codigos = ["35251212345678000195550010000012341000012345", "7891234567895", "8PK1515/ABC-9"]
        for (const codigo of codigos) {
            busca.entrada.forceActiveFocus()
            busca.entrada.selectAll()
            edicoes = 0
            for (const letra of codigo) keyClick(letra)
            keyClick(Qt.Key_Return)
            compare(ultimo, codigo)
            compare(edicoes, codigo.length, "uma edição por letra")
        }
        compare(confirmados.join(), codigos.join())
    }

    function test_rotulo_data() { return nosModos() }
    function test_rotulo(d) {
        Tema.tema = d.tag
        doInicio.entrada.forceActiveFocus()
        const r = todos(doInicio, i => i.text === "Peça")[0]
        verify(!!r && r.style === Text.Normal, "o rótulo ainda precisa de um contorno para ser lido")
        // A foto sem as letras: só o que está embaixo delas.
        r.opacity = 0
        wait(40)
        const foto = grabImage(lente), cor = r.color
        r.opacity = 1
        // O pior ponto embaixo das letras, até a perna do "ç".
        let menor = 99
        for (let y = 0; y < r.height; ++y)
            menor = Math.min(menor, razao(cor, ponto(foto, r, 18, y + 0.5)))
        verify(menor >= 4.5, "o rótulo some no brilho: " + menor.toFixed(2))
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    ok = 0
    for escala in ("1", "1.5"):
        print(f"--- escala {escala}")
        ok |= bancada.rodar(raiz, CENA, casos=["Busca024::" + c for c in sys.argv[2:]], escala=escala)
    raise SystemExit(ok)
