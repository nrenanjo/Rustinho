#!/usr/bin/env python3
"""016 (pedido do proprietário, 09/12/2026, com a foto do Painel no tema cinza): "Falta contraste nessa tela, resolva."

Medido na foto e nas cores do Tema (contraste pela fórmula da WCAG 2.x):
  - o trilho vazio das barras (branco a 45% por cima do cartão) ficava 1,04:1 do cartão: as barras vazias sumiam;
  - a barra cheia (a 50% de opacidade) ficava abaixo de 3:1 do cartão nos cartões azul e verde;
  - os cartões azul e verde ficavam 1,02:1 do fundo da tela (o cartão inteiro sumia), sem contorno.

Este roteiro confere, no código (sem abrir o programa), nos temas claros (cinza e roxo; o escuro continua com o trilho
claro, que lá já aparece):
  C1  o trilho vazio fica pelo menos 1,2:1 de cada cartão do Painel (pergaminho, azul e verde);
  C2  a barra cheia (sem o mouse em cima) fica pelo menos 3:1 de cada cartão (gráfico: WCAG 1.4.11);
  C3  a superfície comum é opaca, sem contorno e tem sombra. Provado em qml_t019_min.py.

    python3 app/testes/contraste_painel_016.py
"""

import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_tema_0918 import cores_do_tema

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
QML = os.path.join(RAIZ, "app", "qml")
TEMA = os.path.join(RAIZ, "app", "base", "Tema.qml")


def ler(nome):
    return open(os.path.join(QML, nome), encoding="utf-8").read()


def hexa(c):
    c = c.lstrip("#")
    return [int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)]


def luminancia(rgb):
    f = lambda v: v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4  # noqa: E731
    r, g, b = map(f, rgb)
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def contraste(a, b):
    la, lb = luminancia(a), luminancia(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def misturar(cima, alfa, baixo):
    return [c * alfa + b * (1 - alfa) for c, b in zip(cima, baixo)]


def cor_do_tema(tema, nome):
    return hexa(cores_do_tema(tema)[nome])


def sombra(tema, a):
    return ([0.14, 0.1, 0.15] if tema == "cerejeira" else [0.16, 0.15, 0.13]), a


def main():
    certo = True

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"))
        certo &= bool(condicao)

    grafico = ler("GraficoBarras.qml")
    trilho = re.search(r"id: trilho.*?\n\s*color: (.*?)\n\s*Behavior on color", grafico, re.S)
    barra = re.search(r"color: col\.modelData\.destaque \? grafico\.corDestaque : grafico\.cor\n(?:\s*//[^\n]*\n)*"
                      r"\s*opacity: ([^\n]+)", grafico)
    if not trilho or not barra:
        sys.exit("INSTRUMENTAÇÃO: não achei a cor do trilho ou a opacidade da barra no GraficoBarras")
    expr_trilho = " ".join(trilho.group(1).split())
    # O trilho sem o mouse em cima, nos temas claros: o último termo do ternário do hover.
    m_claro = re.search(r":\s*Tema\.(vela|sombra)\(([\d.]+)\)\s*\)?\s*$", expr_trilho)
    m_op = re.search(r":\s*([\d.]+)\s*$", barra.group(1))
    if not m_claro or not m_op:
        sys.exit(f"INSTRUMENTAÇÃO: não entendi o trilho ({expr_trilho}) ou a opacidade ({barra.group(1)})")
    funcao, alfa = m_claro.group(1), float(m_claro.group(2))
    opacidade = float(m_op.group(1))

    for tema in ("dely", "cerejeira"):
        fundo = cor_do_tema(tema, "fundo")
        destaque = cor_do_tema(tema, "azulEscuro")
        tinta = cor_do_tema(tema, "tinta")
        for nome_cartao in ("pergaminho", "azul", "verde", "cartao", "cartaoDestaque"):
            cartao = cor_do_tema(tema, nome_cartao)
            if funcao == "vela":
                cor_trilho = misturar([1, 1, 1], alfa, cartao)
            else:
                cima, a = sombra(tema, alfa)
                cor_trilho = misturar(cima, a, cartao)
            c1 = contraste(cor_trilho, cartao)
            ok(f"C1 {tema}/{nome_cartao}: trilho vazio {c1:.2f}:1 do cartão (≥ 1,2)", c1 >= 1.2, f"{funcao}({alfa})")
            for cor_barra in (destaque, tinta):
                c2 = contraste(misturar(cor_barra, opacidade, cor_trilho), cartao)
                ok(f"C2 {tema}/{nome_cartao} {cor_barra}: barra cheia {c2:.2f}:1 do cartão (≥ 3)", c2 >= 3)

    for nome in ("Faixa", "CartaoNumero", "CartaoNotificacao"):
        q = ler(nome + ".qml")
        ok("C3 " + nome, "SuperficieCartao {" in q and "border.width:" not in q)
    # 024 T103: as funções do Início viraram pílulas, sem contorno e com a sombra leve.
    pilula = ler("PilulaInicio019.qml")
    ok("C3 PilulaInicio019", "Sombra { jeito: Tema.sombraLeve }" in pilula
       and re.findall(r"border\.width: *(\w+)", pilula) == ["0"])
    resumo = ler("SecaoResumo.qml")
    # P149 reúne os quatro valores no mesmo cartão, cada um em uma linha.
    ok("C3 contas", re.search(r'Faixa \{\s*id: atencaoResumo\s*titulo: "Atenção"', resumo)
       and re.search(r"delegate: LinhaBase \{\s*id: conta\b", resumo)
       and "border.width:" not in resumo)
    base = ler("SuperficieCartao.qml")
    ok("C3 base", "border.width: 0" in base and "Tema.sombraCartao" in base)
    ok("C4 sem exceção no Painel", "cartoesComContorno" not in ler("TelaPainel.qml"))

    print("\nRESULTADO: " + ("APROVADO" if certo else "REPROVADO"))
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
