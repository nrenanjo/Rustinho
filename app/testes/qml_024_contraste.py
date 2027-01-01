#!/usr/bin/env python3
"""024 T061. Conferidor de contraste da paleta nova (01 §2.2 e §2.3), nos quatro modos.

A conta é refeita aqui, sem usar a do Tema. Cada par vale no pior caso entre todas as superfícies em que ele aparece:

- texto (tinta, tinta suave, ação, erro, atenção, certo e o texto que o Tema escolhe para cada superfície): 4,5;
- contorno do campo, foco, trave, estrelinha, brilho do abismo e da busca, nome da saudação: 3;
- cabeçalho, zebra e cartão se separam do que está embaixo sem fio nenhum;
- os selos e o botão principal, no começo e no fim do degradê.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_contraste.py [raiz] [caso...]
"""
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

Rectangle {
    id: suporte
    // À esquerda do campo, o cartão cabe inteiro na captura do suporte até a 150%.
    width: 512; height: 128
    color: Tema.cartao
    palette.window: color

    SuperficieCartao { id: destaque; width: 96; height: 80; emDestaque: true }
    SuperficieCartao { id: comum; x: 134; z: 1; width: 96; height: 80; visible: false }

    Campo {
        id: amostra
        anchors.centerIn: parent
        width: 260
        semAcoesTexto: true
        texto: "Filtro"
        enabled: false
    }

  TestCase {
    name: "Contraste024"
    when: windowShown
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

    function conferirPontas() {
        quadros(suporte, 1)
        const f = grabImage(suporte), e = Screen.devicePixelRatio
        const x = Math.floor(destaque.width * e / 2)
        const coluna = Array.from({length: Math.floor(destaque.height * e)}, (_, y) => f.pixel(x, y))
        compare(coluna[0], Tema.destaqueInicio, "alto do destaque")
        compare(coluna[coluna.length - 1], Tema.destaqueFim, "base do destaque")
        return coluna
    }

    function test_cores_dos_cartoes_data() { return modos() }
    function test_cores_dos_cartoes(d) {
        Tema.tema = d.tag
        // A captura dos dois cartões não deve cobrir o campo da outra prova.
        amostra.visible = false
        suporte.color = Tema.fundo
        comum.visible = true
        const pontas = conferirPontas()
        const foto = grabImage(suporte), e = Screen.devicePixelRatio
        comum.visible = false
        amostra.visible = true
        suporte.color = Qt.binding(() => Tema.cartao)
        const cartao = foto.pixel(Math.floor((comum.x + 48) * e), Math.floor((comum.y + comum.height / 2) * e))
        const cores = {
            dely: ["#FDFDFD", "#EAD9F1", "#E2D0ED"],
            dely_noite: ["#3E2851", "#5A3F6E", "#4B3566"],
            cerejeira: ["#FFFEFE", "#F8D8E3", "#EFD5EA"],
            cerejeira_noite: ["#4C2230", "#743441", "#642C39"]
        }
        const valores = [cartao, pontas[0], pontas[pontas.length - 1]]
        for (let i = 0; i < valores.length; i++)
            compare(String(valores[i]).toUpperCase(), cores[d.tag][i], d.tag + " cor " + i)
        const pasta = @PASTA@
        if (pasta) foto.save(pasta + "/" + d.tag + "_" + e + ".png")
        console.log("R9", d.tag, e, valores.map(String).join(" "))
    }
    function test_vinho() {
        Tema.tema = "cerejeira_noite"
        // Vinho escuro. O azul fica perto do verde e bem abaixo do vermelho em todo o degradê.
        const conferir = (c, nome) => {
            verify(c && c.a === 1 && luz(c) < 0.1 && c.r - c.g >= 0.09
                   && c.b > c.g && c.b - c.g <= 0.4 * (c.r - c.g), nome + " fora do vinho: " + c)
        }
        conferirPontas().forEach((c, y) => conferir(cor(c), "destaque na linha " + y))
        const nomes = ["cartao", "janelinhaFim", "destaqueInicio", "destaqueFim", "destaqueNaLinha",
                       "zebra", "selecao", "circulo", "cabecalhoInicio", "cabecalhoFim", "campo",
                       "secundario", "secundarioSobre", "cartaoEscolha", "cartaoEscolhaSobre"]
        for (const nome of nomes)
            conferir(Tema[nome], nome)
        conferir(cor(Tema.selo.neutro.fundo), "neutro")
    }

    function conferirCampo(fixo, esperado, texto) {
        amostra.somenteLeitura = fixo
        amostra.texto = texto
        amostra.dica = texto === "" ? "Buscar peça" : ""
        assentar(suporte, 0)
        const entrada = amostra.entrada, caixa = entrada.background
        const onde = (fixo ? "fixo" : "comum") + " sobre " + suporte.color
        compare(amostra.estado, "desabilitado", onde)
        compare(entrada.enabled, false, onde)
        compare(entrada.readOnly, fixo, onde)
        compare(entrada.displayText, texto, onde)
        verify(entrada.visible && caixa.visible && caixa.width > 0 && caixa.height > 0, onde)
        verify(amostra.opacity === 1 && entrada.opacity === 1 && caixa.opacity === 1, onde)
        verify(!caixa.gradient && caixa.color.a === 1, onde)
        for (const canal of ["r", "g", "b"])
            verify(Math.abs(caixa.color[canal] - esperado[canal]) <= 1 / 255, "fundo do campo " + onde)
        if (texto === "") {
            compare(entrada.placeholderText, "Buscar peça", onde)
            exigir("dica do Campo desabilitado " + onde, entrada.placeholderTextColor, caixa.color, 4.5)
        } else {
            exigir("texto do Campo desabilitado " + onde, entrada.color, caixa.color, 4.5)
        }
        quadros(suporte, 1)
        const f = grabImage(suporte), e = Screen.devicePixelRatio
        // As duas amostras cabem na metade esquerda. O centro fica livre para medir o fundo.
        const a = entrada.mapToItem(suporte, entrada.leftPadding, entrada.topPadding)
        const fim = entrada.mapToItem(suporte, entrada.width / 2, entrada.height - entrada.bottomPadding)
        const fundo = f.pixel(Math.floor(fim.x * e), Math.floor((a.y + fim.y) * e / 2))
        const tinta = texto === "" ? entrada.placeholderTextColor : entrada.color
        const nome = (texto || entrada.placeholderText) + " " + onde
        exigir(nome + " na captura", tinta, fundo, 4.5)
        // Só o miolo do traço precisa atingir 4,5 contra o fundo da foto.
        let pontos = 0
        for (let u = Math.ceil(a.x * e); u < fim.x * e && pontos < 6; ++u)
            for (let v = Math.ceil(a.y * e); v < fim.y * e; ++v)
                if (noMiolo(f.pixel(u, v), tinta, fundo)) ++pontos
        verify(pontos >= 6, "menos de seis pixels legíveis em " + nome)
    }

    function noMiolo(pixel, tinta, fundo) {
        return razao(pixel, tinta) <= 1.5 && razao(pixel, fundo) >= 4.5
    }
    function test_miolo() {
        verify(noMiolo("#767676", "#767676", "#ffffff"))
        verify(!noMiolo("#898989", "#767676", "#ffffff"))
    }

    function test_cartoes_data() { return modos() }
    function test_cartoes(d) {
        Tema.tema = d.tag
        // O texto herda a cor do início do degradê e fica com ela até o fim, inclusive o rótulo apagado.
        const inicio = Tema.destaqueInicio
        const tintas = {titulo: Tema.tintaNo(inicio), nota: Tema.tintaSuaveNo(inicio), rotulo: Tema.apagadoNo(inicio),
                        texto: Tema.tinta, apoio: Tema.tintaSuave, acao: Tema.acao, erro: Tema.erro,
                        atencao: Tema.atencao, certo: Tema.certo, info: Tema.paleta.info}
        const conferir = (base, onde) => {
            for (const [nome, tinta] of Object.entries(tintas))
                exigir(nome + " no destaque " + onde, tinta, base, 4.5)
            exigir("foco no destaque " + onde, Tema.foco, base, 3)
        }
        for (let i = 0; i <= 100; ++i)
            conferir(sobre(Qt.alpha(Tema.destaqueFim, i / 100), inicio), i + "%")
        conferirPontas().forEach((base, y) => conferir(base, "na linha " + y + " da imagem"))
        for (const par of [false, true]) {
            const normal = Tema.cartaoAlternado(par), tocado = Tema.cartaoSobre(normal)
            verify(!Qt.colorEqual(normal, tocado))
            for (const base of [normal, tocado]) {
                exigir("informação no cartão", Tema.paleta.info, base, 4.5)
                exigir("rótulo no cartão", Tema.apagadoNo(base), base, 4.5)
                suporte.color = base
                for (const fixo of [false, true]) {
                    const campo = fixo ? Tema.campoFixo : Tema.campo
                    const apagado = sobre(Qt.alpha(campo, Tema.opacidadeDesabilitado), base)
                    exigir("campo desabilitado", Tema.apagadoNo(apagado), apagado, 4.5)
                    conferirCampo(fixo, apagado, "Filtro")
                    conferirCampo(fixo, apagado, "")
                }
            }
        }
        exigir("opção atual", Tema.tintaAtual, Tema.atual, 4.5)
        exigir("opção entre repouso e mouse", Tema.cartaoEscolhaSobre, Tema.cartaoEscolha, 1.2)
        for (const base of [Tema.cartaoEscolha, Tema.cartaoEscolhaSobre]) {
            exigir("opção", Tema.tinta, base, 4.5)
            exigir("unidade fracionada", Tema.tintaSuave, base, 4.5)
            exigir("opção na janelinha", base, Tema.cartao, 1.2)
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
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    casos = ["Contraste024::" + c for c in sys.argv[2:]]
    cena = CENA.replace("@PASTA@", json.dumps(os.environ.get("RUSTINHO_CAPTURAS", "")))
    raise SystemExit(max(bancada.rodar(raiz, cena, casos=casos, escala=e) for e in ("1", "1.5")))
