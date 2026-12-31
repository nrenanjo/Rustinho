#!/usr/bin/env python3
"""024 T072. O que aparece no lugar de uma lista vazia, a barra de espera e a linha de rótulo e valor (01 §7.2), nos quatro
modos.

- lista vazia: a frase e, só quando há o que fazer, um botão (ou um link) que faz; cabe na janela estreita;
- espera: a barra diz sempre o que está acontecendo; a parte cheia só anda quando a medida muda, e sem medida nenhuma
  parte fica cheia; no movimento reduzido ela fica parada, com o texto; fora da vista, nada anda;
- rótulo e valor: 48 de altura; o texto comprido quebra a linha sem encostar no valor; o olho fechado cobre o valor que
  não é para o balcão, na tela e no leitor de tela.

Roda a 100% e a 150%.
Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_vazio_espera.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

Item {
    width: 900; height: 560
    Rectangle {
        id: fundo
        anchors.fill: parent
        color: Tema.fundo
        palette.window: color
        Item { id: antes; width: 10; height: 10; activeFocusOnTab: true }
        EstadoVazio { id: soFrase; x: 20; y: 20; width: 400; height: 240; icone: "carrinho"; titulo: "Nenhuma conta em aberto" }
        EstadoVazio {
            id: comAcao
            x: 450; y: 0; width: 420; height: 300
            icone: "chave"; titulo: "Nenhuma peça cadastrada"; texto: "Cadastre a primeira peça da loja ou traga as notas dos fornecedores."
            acao: "Cadastrar peça"; iconeDaAcao: "mais"
        }
        Item {
            x: 20; y: 290; width: 400; height: 250
            Progresso { id: medida; width: 400; texto: "Lendo as notas…"; medida: "3 de 12 notas"; valor: 0.25 }
            Progresso { id: semMedida; y: 60; width: 400; texto: "Guardando o backup…" }
            Progresso { id: apertada; y: 120; width: 180; texto: "Conferindo as peças da nota do fornecedor…"; medida: "8 de 120" }
        }
        Column {
            id: linhas
            x: 450; y: 300; width: 400
            LinhaRotuloValor { id: total; width: parent.width; rotulo: "Total"; valor: "R$ 120,00"; forte: true }
            LinhaRotuloValor { id: lucro; width: parent.width; rotulo: "Lucro"; valor: "1.234,50"; sensivel: true }
            LinhaRotuloValor {
                id: comprida; width: parent.width
                rotulo: "Endereço de entrega combinado com o cliente"; valor: "Rua das Acácias, 1234, fundos, Jardim das Flores, Ribeirão Preto"
            }
        }
    }
    SignalSpy { id: pedidos; target: comAcao; signalName: "acionado" }

  TestCase {
    name: "VazioEspera024"
    when: windowShown
    readonly property var modos: ["dely", "dely_noite", "cerejeira", "cerejeira_noite"]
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
    function init() {
        Tema.tema = "dely"; Tema.oculto = true; Tema.modoMovimento = "desligado"; Tema.largura = 1280
        medida.valor = 0.25
        comAcao.comoLink = false; comAcao.width = 420
        semMedida.visible = true
        antes.forceActiveFocus()
    }
    function cleanupTestCase() { Tema.tema = "dely"; Tema.modoMovimento = "desligado"; Tema.oculto = true }

    // ---- lista vazia ----
    function test_vazio() {
        verify(findChild(soFrase, "tituloDoVazio").text === "Nenhuma conta em aberto" && aVista(findChild(soFrase, "tituloDoVazio")), "VAZIO sem a frase")
        verify(!aVista(findChild(soFrase, "acaoDoVazio")) && !aVista(findChild(soFrase, "linkDoVazio")), "VAZIO com um botão que não faz nada")
        const b = findChild(comAcao, "acaoDoVazio")
        verify(aVista(b) && !aVista(findChild(comAcao, "linkDoVazio")), "VAZIO sem o botão")
        pedidos.clear()
        mouseClick(b)
        compare(pedidos.count, 1, "VAZIO: o botão não faz")
        keyClick(Qt.Key_Tab)
        antes.forceActiveFocus()
        keyClick(Qt.Key_Tab)
        verify(b.activeFocus, "VAZIO: o Tab não chega ao botão")
        keyClick(Qt.Key_Return)
        compare(pedidos.count, 2)
        comAcao.comoLink = true
        wait(20)
        const l = findChild(comAcao, "linkDoVazio")
        verify(aVista(l) && !aVista(b), "VAZIO: o link")
        mouseClick(l)
        compare(pedidos.count, 3)
    }
    function test_vazio_cabe_data() { return [{tag: "largo", l: 420}, {tag: "estreito", l: 240}] }
    function test_vazio_cabe(d) {
        comAcao.width = d.l
        assentar(fundo, 30)
        verify(comAcao.implicitHeight <= comAcao.height, "a altura da prova é pouca: " + comAcao.implicitHeight)
        for (const i of todos(comAcao, i => i.text !== undefined && i.text !== "" && aVista(i))) {
            const p = i.mapToItem(comAcao, 0, 0)
            verify(p.x >= -0.5 && p.x + i.width <= d.l + 0.5 && p.y >= -0.5 && p.y + i.height <= comAcao.height + 0.5, "VAZIO corta: " + i.text)
            verify(i.truncated !== true, "VAZIO com reticências: " + i.text)
        }
    }

    // ---- espera ----
    function larguraCheia(p) { const c = findChild(p, "cheiaDoProgresso"); return aVista(c) ? c.width : 0 }
    function test_a_barra_diz_o_que_faz() {
        for (const [p, t, n] of [[medida, "Lendo as notas…", "Lendo as notas… 3 de 12 notas"], [semMedida, "Guardando o backup…", "Guardando o backup…"]]) {
            const f = findChild(p, "fraseDoProgresso")
            verify(aVista(f) && f.text === t && !f.truncated, "ESPERA_MUDA")
            compare(p.Accessible.role, Accessible.ProgressBar)
            compare(p.Accessible.name, n, "ESPERA_MUDA no leitor de tela")
            compare(findChild(p, "barraDoProgresso").height, 8)
        }
        verify(aVista(findChild(medida, "medidaDoProgresso")) && !aVista(findChild(semMedida, "medidaDoProgresso")))
        // Sem o texto, nunca fica só a barra: uma frase calma toma o lugar.
        ignoreWarning("Progresso sem o texto do que está acontecendo")
        const p = createTemporaryQmlObject('import rustinho; Progresso { width: 200 }', fundo)
        compare(findChild(p, "fraseDoProgresso").text, "Aguarde um instante…", "SO_A_BARRA")
    }
    function test_so_anda_com_medida() {
        tryVerify(() => Math.abs(larguraCheia(medida) - 100) < 1, 1000, "a medida de 3 em 12 não é um quarto da barra: " + larguraCheia(medida))
        const parada = larguraCheia(medida)
        wait(500)
        compare(larguraCheia(medida), parada, "ANDA_SEM_MEDIDA")
        const faixa = findChild(medida, "faixaDoProgresso")
        verify(!aVista(faixa), "ANDA_SEM_MEDIDA: faixa e medida juntas")
        const origem = faixa.x
        wait(150)
        compare(faixa.x, origem)
        medida.valor = 0.5
        tryVerify(() => Math.abs(larguraCheia(medida) - 200) < 1, 1000, "a barra não seguiu a medida")
        medida.valor = 7
        tryVerify(() => Math.abs(larguraCheia(medida) - 400) < 1, 1000, "passou da barra")
        // Sem medida, nenhuma parte fica cheia: ela não promete quanto falta.
        for (const v of [-1, NaN]) {
            medida.valor = v
            compare(larguraCheia(medida), 0, "PROMETE_SEM_MEDIDA com " + v)
        }
        compare(larguraCheia(semMedida), 0, "PROMETE_SEM_MEDIDA")
        wait(500)
        compare(larguraCheia(semMedida), 0, "PROMETE_SEM_MEDIDA depois de um tempo")
    }
    function test_movimento_reduzido() {
        const f = findChild(semMedida, "faixaDoProgresso")
        const x = f.x
        tryVerify(() => f.x !== x, 1000, "a faixa não anda")
        Tema.modoMovimento = "ligado"
        const y = f.x
        wait(200)
        compare(f.x, y, "MOVIMENTO_REDUZIDO")
        verify(aVista(f) && f.x >= 0 && f.x + f.width <= semMedida.width, "MOVIMENTO_REDUZIDO: a faixa parou fora da barra")
        verify(aVista(findChild(semMedida, "fraseDoProgresso")), "MOVIMENTO_REDUZIDO sem o texto")
        Tema.modoMovimento = "desligado"
        tryVerify(() => f.x !== y, 1000, "a faixa não voltou a andar")
        semMedida.visible = false
        const oculta = f.x
        wait(200)
        compare(f.x, oculta, "ESCONDIDA_E_ANDANDO")
    }
    function test_texto_e_medida_nao_encostam() {
        const f = findChild(apertada, "fraseDoProgresso"), m = findChild(apertada, "medidaDoProgresso"), b = findChild(apertada, "barraDoProgresso")
        verify(f.lineCount > 1 && !f.truncated, "coube numa linha: a prova não vale")
        verify(f.x + f.contentWidth <= m.x - 4, "ENCOSTA")
        verify(b.y >= f.y + f.height && b.y >= m.y + m.height, "a barra passa por cima do texto")
        compare(apertada.implicitHeight, b.y + 8)
    }

    // ---- rótulo e valor ----
    function test_rotulo_e_valor() {
        compare(total.height, 48, "ALTURA_DA_LINHA")
        const n = findChild(comprida, "rotuloDaLinha"), v = findChild(comprida, "valorDaLinha")
        verify(!n.truncated && !v.truncated && v.lineCount > 1, "a linha comprida não quebrou")
        verify(n.x + n.contentWidth <= v.x + v.width - v.contentWidth - 8, "ENCOSTA")
        verify(comprida.height >= Math.max(n.height, v.height) + 12, "a linha comprida passa por cima da vizinha")
        const t = findChild(total, "valorDaLinha")
        fuzzyCompare(t.x + t.width, total.width, 0.5)
        compare(total.Accessible.name, "Total: R$ 120,00")
        verify(!total.activeFocusOnTab)
    }
    function test_olho_cobre_o_valor() {
        const v = findChild(lucro, "valorDaLinha")
        verify(v.text.indexOf("1.234") < 0 && lucro.Accessible.name.indexOf("1.234") < 0, "OLHO: o lucro está à vista")
        compare(findChild(total, "valorDaLinha").text, "R$ 120,00")
        Tema.oculto = false
        verify(v.text.indexOf("1.234,50") >= 0 && lucro.Accessible.name.indexOf("1.234,50") >= 0, "OLHO aberto")
    }
    function test_da_para_ler_data() { return modos.map(m => ({tag: m})) }
    function test_da_para_ler(d) {
        Tema.tema = d.tag
        for (const s of ["fundo", "cartao"]) {
            fundo.color = Tema[s]
            wait(30)
            for (const g of [soFrase, comAcao, medida, semMedida, linhas])
                for (const i of todos(g, i => i.text !== undefined && i.text !== "" && i.color !== undefined && i.font !== undefined && aVista(i))) {
                    let sup = fundo.color
                    for (let p = i.parent; p && p !== fundo; p = p.parent)
                        if (p.background && p.background.color !== undefined && p.background.color.a > 0) { sup = Tema.superficie(p.background.color, fundo.color); break }
                    verify(Tema.paletas.contraste(i.color, sup) >= 4.5, "CONTRASTE em " + s + ": " + i.text)
                }
            for (const p of [medida, semMedida])
                verify(Tema.paletas.contraste(findChild(p, "cheiaDoProgresso").color, findChild(p, "barraDoProgresso").color) >= 3, "a barra cheia não se separa da vazia em " + s)
        }
        fundo.color = Qt.binding(() => Tema.fundo)
    }
  }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["VazioEspera024::" + c for c in sys.argv[2:]]
    raise SystemExit(max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.5")))
