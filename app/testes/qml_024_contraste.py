#!/usr/bin/env python3
"""024 T061. Conferidor de contraste da paleta nova (01 §2.2 e §2.3), nos quatro modos.

A conta é refeita aqui, sem usar a do Tema. Cada par vale no pior caso entre todas as superfícies em que ele aparece:

- texto (tinta, tinta suave, ação, erro, atenção, certo e o texto que o Tema escolhe para cada superfície): 4,5;
- contorno do campo, foco, trave, estrelinha, brilho do abismo e da busca, nome da saudação: 3;
- cabeçalho, zebra e cartão se separam do que está embaixo sem fio nenhum;
- os selos e o botão principal, no começo e no fim do degradê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_contraste.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    name: "Contraste024"
    readonly property var superficies: ["fundo", "fundoAlto", "fundoBaixo", "cartao", "janelinhaFim", "destaqueInicio",
        "destaqueFim", "zebra", "cabecalhoInicio", "cabecalhoFim", "selecao", "circulo", "campo", "secundario",
        "secundarioSobre"]
    property var ruins: []

    function luz(c) {
        const canal = v => v <= 0.04045 ? v / 12.92 : Math.pow((v + 0.055) / 1.055, 2.4)
        return 0.2126 * canal(c.r) + 0.7152 * canal(c.g) + 0.0722 * canal(c.b)
    }
    function cor(c) { return typeof c === "string" ? Qt.lighter(c, 1) : c }
    function sobre(c, base) {
        return Qt.rgba(base.r + (c.r - base.r) * c.a, base.g + (c.g - base.g) * c.a, base.b + (c.b - base.b) * c.a, 1)
    }
    function razao(a, b) {
        const f = cor(b), x = luz(sobre(cor(a), f)) + 0.05, y = luz(f) + 0.05
        return Math.max(x, y) / Math.min(x, y)
    }
    function exigir(nome, a, b, minimo) {
        if (a === undefined || b === undefined || a === "" || b === "") {
            ruins.push(nome + " não existe")
            return
        }
        const r = razao(a, b)
        if (!(r >= minimo))
            ruins.push(nome + " " + r.toFixed(2) + " < " + minimo)
    }
    function modos() { return ["dely", "dely_noite", "cerejeira", "cerejeira_noite"].map(m => ({tag: m})) }
    function fechar(d) { compare(ruins.join("; "), "", d.tag) }
    function init() { ruins = [] }
    function cleanupTestCase() { Tema.tema = "dely" }

    // O que já existe na tela hoje, com os nomes que as telas usam.
    function test_campo_e_cabecalho_data() { return modos() }
    function test_campo_e_cabecalho(d) {
        Tema.tema = d.tag
        for (const s of ["papel", "cartao", "azul", "fundo", "cartaoDestaque"]) {
            exigir("contorno do campo em " + s, Tema.bordaCampo, Tema[s], 3)
            exigir("contorno do campo preenchido em " + s, Tema.bordaPreenchido, Tema[s], 3)
        }
        if (razao(Tema.bordaPreenchido, Tema.papel) < razao(Tema.bordaCampo, Tema.papel))
            ruins.push("o contorno do campo preenchido é mais fraco que o do vazio")
        exigir("cabeçalho no cartão", Tema.amarelo, Tema.cartao, 1.25)
        exigir("zebra no cartão", Tema.azul, Tema.cartao, 1.10)
        // O brilho do campo com erro é da cor do erro (era preto: a conta lia um texto como se fosse cor).
        const b = Tema.erroBrilhoNo(Tema.papel), e = cor(Tema.vermelhoNo(Tema.papel))
        if (!(Math.abs(b.r - e.r) + Math.abs(b.g - e.g) + Math.abs(b.b - e.b) < 0.02))
            ruins.push("o brilho do erro é " + b)
        fechar(d)
    }

    function test_textos_data() { return modos() }
    function test_textos(d) {
        Tema.tema = d.tag
        for (const s of superficies) {
            for (const t of ["tinta", "tintaSuave", "acao", "erro", "atencao", "certo", "foco", "contornoCampo"])
                exigir(t + " em " + s, Tema[t], Tema[s], t === "foco" || t === "contornoCampo" ? 3 : 4.5)
            if (Tema[s] === undefined)
                continue
            for (const f of ["tintaNo", "tintaSuaveNo", "apagadoNo", "vermelhoNo", "verdeEscuroNo", "azulEscuroNo", "douradoNo"])
                exigir(f + " em " + s, Tema[f](Tema[s]), Tema[s], 4.5)
        }
        fechar(d)
    }

    function test_pares_data() { return modos() }
    function test_pares(d) {
        Tema.tema = d.tag
        exigir("botão, começo", Tema.sobreAcao, Tema.acaoInicio, 4.5)
        exigir("botão, fim", Tema.sobreAcao, Tema.acaoFim, 4.5)
        exigir("botão chapado", Tema.sobrePrincipal, Tema.principal, 4.5)
        exigir("botão com o mouse", Tema.sobrePrincipal, Tema.principalSobre, 4.5)
        exigir("botão apertado", Tema.sobrePrincipal, Tema.principalBaixo, 4.5)
        exigir("linha escolhida", Tema.tintaAtual, Tema.atual, 4.5)
        exigir("selo na linha escolhida", Tema.tintaAtual, Tema.chipAtual, 4.5)
        exigir("trave na linha atual", Tema.acao, Tema.selecao, 3)
        for (const s of ["fundo", "cartao"]) {
            // O vidro da seta: da cor da ação daquela superfície, e a seta legível em cima.
            const v = Tema.vidroNo(Tema[s]), a = cor(Tema.azulEscuroNo(Tema[s]))
            if (!(v.a > 0.05 && Math.abs(v.r - a.r) + Math.abs(v.g - a.g) + Math.abs(v.b - a.b) < 0.02))
                ruins.push("o vidro da seta em " + s + " não é da cor da ação: " + v)
            // Na tela, o vidro fica por cima do cartão (Seta.qml).
            exigir("seta em " + s, Tema.setaNo(Tema[s]), sobre(v, Tema.cartao), 4.5)
        }
        exigir("abismo", Tema.acaoViva, "#000000", 3)
        for (const b of ["buscaFundo", "buscaFundoFim"]) {
            exigir("contorno da busca em " + b, Tema.buscaContorno, Tema[b], 3)
            exigir("texto da busca em " + b, Tema.buscaTexto, Tema[b], 4.5)
            exigir("dica da busca em " + b, Tema.buscaDica, Tema[b], 4.5)
        }
        exigir("estrelinha", Tema.estrela, Tema.cartao, 3)
        exigir("nome da saudação", Tema.nomeSaudacao, Tema.fundo, 3)
        exigir("nome da saudação no alto", Tema.nomeSaudacao, Tema.fundoAlto, 3)
        exigir("cartão no papel de parede", Tema.cartao, Tema.fundo, 1.15)
        // O quadro em destaque dentro de uma linha de lista (a decisão da compra): os textos dele, e a cor já o separa da
        // linha branca, da alternada e da apagada.
        for (const t of ["tinta", "tintaSuave", "erro", "certo", "foco", "contornoCampo"])
            exigir(t + " no destaque da linha", Tema[t], Tema.destaqueNaLinha, t === "foco" || t === "contornoCampo" ? 3 : 4.5)
        for (const [n, l] of [["branca", Tema.cartao], ["alternada", Tema.zebra], ["apagada", Tema.vela(0.25)]])
            exigir("destaque na linha " + n, Tema.destaqueNaLinha, l, 1.2)
        exigir("destaque no branco, sem sombra", Tema.destaqueInicio, Tema.cartao, 1.2)
        exigir("cabeçalho, começo", Tema.cabecalhoInicio, Tema.cartao, 1.25)
        exigir("cabeçalho, fim", Tema.cabecalhoFim, Tema.cartao, 1.2)
        for (const n of ["certo", "atencao", "erro", "neutro", "perigo"])
            exigir("selo " + n, Tema.selo ? Tema.selo[n].texto : undefined, Tema.selo ? Tema.selo[n].fundo : undefined, 4.5)
        for (const [n, partes] of [["fechado", ["alto", "meio", "baixo"]], ["aberto", ["alto", "meio", "baixo"]]])
            for (const p of partes)
                exigir("olho " + n + " " + p, Tema.olho ? Tema.olho[n].desenho : undefined, Tema.olho ? Tema.olho[n][p] : undefined, 3)
        fechar(d)
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, casos=["Contraste024::" + c for c in sys.argv[2:]]))
