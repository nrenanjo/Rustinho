#!/usr/bin/env python3
"""024 T065. Ícones, ícone no círculo e link de ação (01 §6 e §7.2).

- os ícones que faltavam existem e desenham dentro da grade; `Icone` sem nome não desenha nada;
- a lupa não aparece em nenhuma barra de busca nem campo, e nenhum ícone é um "i" num círculo;
- o traço é liso a 100, 125 e 150%;
- ícone sozinho que se clica tem nome acessível, dica, Tab, Enter e Espaço, e lugar de clicar de 40; o de enfeite deixa o
  clique passar e o leitor de tela o ignora;
- o ícone de função usa as cores do tema, sem cor à mão;
- "Ver todas ›" tem foco, nome, e corta o texto sem perder a seta.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_icones.py [raiz] [caso...]
"""
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtQuick.Controls
import QtTest
import rustinho

Item {
    id: raiz
    // Folga à direita e embaixo: com a tela ampliada, a foto do QtTest corta o que passa do tamanho sem a escala.
    width: 660; height: 420
    readonly property var novos: ["etiqueta", "importar", "filtro", "estrelinha", "estrelinhaCheia", "casa", "disquete",
        "pasta", "cadeado", "carro", "velocimetro", "sacola", "luaFina"]
    Rectangle {
        id: folha
        width: 96; height: 96
        color: "white"
        Icone { id: icone; anchors.centerIn: parent; tamanho: 48; cor: "black" }
    }
    Rectangle {
        id: cartao
        x: 110; width: 300; height: 96
        color: Tema.cartao
        palette.window: color
        property int cliques: 0
        TapHandler { onTapped: cartao.cliques++ }
        Loader { id: enfeite; x: 8; y: 20; source: "rustinho/IconeCirculo.qml"; onLoaded: item.nome = "casa" }
        Loader {
            id: acao; x: 70; y: 20
            source: "rustinho/IconeCirculo.qml"
            onLoaded: { item.clicavel = true; item.nome = "pasta"; item.rotulo = "Abrir a pasta"; item.tamanho = 30 }
        }
        IconeFuncao { id: funcao; x: 130; y: 20; funcao: "vender"; nome: "carrinho" }
    }
    Rectangle {
        id: painel
        y: 110; width: 400; height: 60
        color: Tema.cartao
        palette.window: color
        Loader { id: link; x: 10; y: 5; source: "rustinho/LinkAcao.qml"; onLoaded: item.text = "Ver todas" }
    }
    Campo { id: busca; y: 190; width: 300; icone: "busca"; dica: "Procurar" }

    TestCase {
        id: teste
        name: "Icones024"
        when: windowShown
        property int apertos: 0

        function init() { Tema.tema = "dely"; Tema.largura = 1280; Tema.altura = 760; icone.nome = ""; icone.tamanho = 48; cartao.cliques = 0; apertos = 0 }
        function foto() { wait(40); return grabImage(raiz) }
        // A cor num ponto do item, em medidas da tela sem a escala.
        function cor(f, item, x, y) {
            const p = item.mapToItem(raiz, x, y), e = Screen.devicePixelRatio
            return f.pixel(Math.floor(p.x * e), Math.floor(p.y * e))
        }
        function luz(c) {
            const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
            return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
        }
        function razao(a, b) { const x = luz(a) + 0.05, y = luz(b) + 0.05; return Math.max(x, y) / Math.min(x, y) }
        // Onde há tinta na folha, em píxeis da tela: a caixa do desenho e quantos tons aparecem.
        function tinta() {
            const e = Screen.devicePixelRatio, f = foto(), lado = Math.floor(96 * e)
            let x0 = 1e9, y0 = 1e9, x1 = -1, y1 = -1, n = 0
            const tons = new Set()
            for (let y = 0; y < lado; ++y)
                for (let x = 0; x < lado; ++x) {
                    const r = f.pixel(x, y).r
                    if (r > 0.97) continue
                    n++
                    tons.add(Math.round(r * 20))
                    x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y)
                }
            return {n, tons: tons.size, x0: x0 / e, y0: y0 / e, x1: (x1 + 1) / e, y1: (y1 + 1) / e}
        }

        function test_sem_nome() {
            compare(icone.nome, "")
            compare(tinta().n, 0, "ICONE_SEM_NOME: desenhou alguma coisa")
            const novo = Qt.createQmlObject("import rustinho; Icone { tamanho: 48; cor: 'black' }", folha)
            compare(tinta().n, 0, "ICONE_SEM_NOME: o nome padrão desenha a lupa")
            novo.destroy()
            icone.nome = "nome que não existe"
            compare(tinta().n, 0)
        }

        function test_desenhos_data() { return novos.map(n => ({tag: n})) }
        function test_desenhos(d) {
            verify(!!icone.desenhos[d.tag], "ICONE_FALTA: " + d.tag)
            icone.nome = d.tag
            const t = tinta()
            verify(t.n > 60, "quase nada desenhado: " + t.n)
            // Dentro da grade de 24 (48 aqui, a partir de 24), no meio dela, e do tamanho dos outros.
            verify(t.x0 >= 23 && t.y0 >= 23 && t.x1 <= 73 && t.y1 <= 73, JSON.stringify(t))
            verify(Math.max(t.x1 - t.x0, t.y1 - t.y0) >= 30, "pequeno demais: " + JSON.stringify(t))
            verify(Math.abs((t.x0 + t.x1) / 2 - 48) <= 5 && Math.abs((t.y0 + t.y1) / 2 - 48) <= 5, "fora do meio: " + JSON.stringify(t))
            // Traço liso: entre a tinta e o papel há meios-tons, e não só preto e branco.
            verify(t.tons >= 5, "traço serrilhado: " + t.tons + " tons")
        }

        function test_estrelinha_do_mesmo_tamanho() {
            const m = {}
            for (const n of ["estrelinha", "estrelinhaCheia"]) { icone.nome = n; m[n] = tinta() }
            verify(m.estrelinha.n > 60, "ICONE_FALTA")
            verify(Math.abs((m.estrelinha.x1 - m.estrelinha.x0) - (m.estrelinhaCheia.x1 - m.estrelinhaCheia.x0)) <= 2.5, JSON.stringify(m))
            verify(m.estrelinhaCheia.n > m.estrelinha.n * 1.2, "cheia e vazia iguais")
        }

        // O "i" num círculo: uma volta inteira fechada em redor de uma haste. Nenhum desenho é isso.
        function test_sem_i_em_circulo() {
            icone.nome = "info"
            const f = foto()
            let volta = 0
            for (let a = 0; a < 36; ++a) {
                let achou = false
                for (let r = 13; r <= 19 && !achou; r += 0.5)
                    achou = cor(f, folha, 48 + r * Math.cos(a * Math.PI / 18), 48 + r * Math.sin(a * Math.PI / 18)).r < 0.5
                volta += achou ? 1 : 0
            }
            const haste = cor(f, folha, 48, 51).r < 0.5
            verify(!(volta >= 34 && haste), "I_EM_CIRCULO")
        }

        function todos(item, achar, lista) {
            lista = lista || []
            if (achar(item)) lista.push(item)
            for (const f of item.children) todos(f, achar, lista)
            return lista
        }
        function test_busca_sem_lupa() {
            const lupas = todos(busca, i => i.desenhos !== undefined && i.nome === "busca" && i.visible)
            compare(lupas.length, 0, "a barra de busca mostra a lupa")
        }

        function test_icone_que_se_clica() {
            const i = acao.item
            verify(i, "IconeCirculo não existe")
            compare(i.Accessible.name, "Abrir a pasta", "ICONE_SEM_NOME_ACESSIVEL")
            compare(i.Accessible.role, Accessible.Button)
            verify(!i.Accessible.ignored)
            verify(i.width >= 40 && i.height >= 40, "lugar de clicar de " + i.width)
            const ouvir = () => teste.apertos++
            i.clicked.connect(ouvir)
            mouseMove(i, 20, 20)
            const dica = () => todos(i.Overlay.overlay, x => x.visible && x.text === "Abrir a pasta")
            tryVerify(() => dica().length > 0, 2000, "sem dica")
            mouseClick(i)
            compare(apertos, 1)
            busca.forceActiveFocus()
            i.forceActiveFocus(Qt.TabFocusReason)
            verify(i.visualFocus)
            keyClick(Qt.Key_Return); keyClick(Qt.Key_Enter); keyClick(Qt.Key_Space)
            compare(apertos, 4)
            compare(cartao.cliques, 0, "o clique no ícone também abriu o cartão")
            i.clicked.disconnect(ouvir)
        }
        function test_icone_de_enfeite() {
            const i = enfeite.item
            verify(i, "IconeCirculo não existe")
            verify(i.Accessible.ignored, "o leitor de tela lê o enfeite")
            i.forceActiveFocus(Qt.TabFocusReason)
            verify(!i.activeFocus)
            mouseClick(i)
            compare(cartao.cliques, 1, "o enfeite engoliu o clique do cartão")
        }

        function test_cores_do_tema_data() { return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(m => ({tag: m})) }
        function test_cores_do_tema(d) {
            Tema.tema = d.tag
            const f = foto()
            for (const [item, nome] of [[funcao, "IconeFuncao"], [enfeite.item, "IconeCirculo"]]) {
                verify(item, nome + " não existe")
                const c = cor(f, item, item.width / 2, 4)
                verify(Qt.colorEqual(c, Tema.circulo), "CIRCULO_FORA_DO_TEMA: " + nome + " " + c)
                verify(Qt.colorEqual(cor(f, item, 1.5, 1.5), Tema.cartao), nome + " não é redondo")
                const desenho = todos(item, i => i.desenhos !== undefined)[0]
                verify(Qt.colorEqual(desenho.cor, Tema.acao) && razao(desenho.cor, c) >= 4.5, nome + ": " + desenho.cor)
            }
        }

        function test_link_data() { return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(m => ({tag: m})) }
        function test_link(d) {
            Tema.tema = d.tag
            const l = link.item
            verify(l, "LinkAcao não existe")
            l.width = l.implicitWidth
            assentar(l, 30)
            compare(l.Accessible.role, Accessible.Link)
            compare(l.Accessible.name, "Ver todas")
            l.descricao = "Ver todas as contas de hoje"
            compare(l.Accessible.name, "Ver todas as contas de hoje")
            l.descricao = ""
            verify(l.height >= 40 && razao(l.cor, Tema.cartao) >= 4.5)
            const ouvir = () => teste.apertos++
            l.clicked.connect(ouvir)
            mouseClick(l)
            busca.forceActiveFocus()
            l.forceActiveFocus(Qt.TabFocusReason)
            keyClick(Qt.Key_Return); keyClick(Qt.Key_Space)
            compare(apertos, 3)
            l.clicked.disconnect(ouvir)
            const anel = todos(l, i => i.border !== undefined && i.border.width === 2)[0]
            verify(l.visualFocus)
            verify(anel && anel.visible && razao(anel.border.color, Tema.cartao) >= 3, "sem anel de foco")
            // Apertado: o texto corta com "…" e a seta continua dentro.
            l.width = 60
            assentar(l, 30)
            const seta = todos(l, i => i.desenhos !== undefined)[0], t = todos(l, i => i.truncated !== undefined)[0]
            verify(t.truncated && seta.visible && seta.mapToItem(l, 0, 0).x + seta.width <= 60, "a seta saiu do link")
        }
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Icones024::" + c for c in sys.argv[2:]]
    codigo = max(bancada.rodar(raiz, CENA, casos=casos, escala=e) for e in ("1", "1.25", "1.5"))
    # Cor à mão nos componentes de ícone: só o Tema sabe as cores.
    for nome in ("Icone", "IconeCirculo", "IconeFuncao", "LinkAcao"):
        q = raiz / "app/qml" / (nome + ".qml")
        mao = re.findall(r'"#[0-9A-Fa-f]{3,8}"', q.read_text(encoding="utf-8")) if q.is_file() else ["não existe"]
        if mao:
            print(f"REPROVADO: cor à mão em {nome}: {len(mao)} ({mao[0]}…)")
            codigo = codigo or 1
    raise SystemExit(codigo)
