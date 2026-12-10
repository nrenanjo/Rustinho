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
  C3  no cinza, os cartões do Painel (Faixa e CartaoNumero dentro do TelaPainel, e as contas do Resumo) têm contorno,
      e o contorno fica pelo menos 1,3:1 do fundo da tela e do cartão;
  C4  o contorno só vale no Painel: fora dele (o padrão do Faixa e do CartaoNumero), nada muda.

    python3 app/testes/contraste_painel_016.py
"""

import os
import re
import sys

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
    """O valor de `nome` no Tema para 'roxo' ou 'cinza' (a 3ª opção do ternário roxo ? x : escuro ? y : z)."""
    t = open(TEMA, encoding="utf-8").read()
    m = re.search(r"readonly property color " + nome + r': roxo \? "(#\w+)" : escuro \? "#\w+" : "(#\w+)"', t)
    if not m:
        raise RuntimeError(f"INSTRUMENTAÇÃO: não achei a cor {nome} no Tema")
    return hexa(m.group(1) if tema == "roxo" else m.group(2))


def sombra(tema, a):
    return ([0.14, 0.1, 0.15] if tema == "roxo" else [0.16, 0.15, 0.13]), a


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

    for tema in ("cinza", "roxo"):
        fundo = cor_do_tema(tema, "fundo")
        destaque = cor_do_tema(tema, "azulEscuro")
        verde_escuro = cor_do_tema(tema, "verdeEscuro")
        for nome_cartao in ("pergaminho", "azul", "verde"):
            cartao = cor_do_tema(tema, nome_cartao)
            if funcao == "vela":
                cor_trilho = misturar([1, 1, 1], alfa, cartao)
            else:
                cima, a = sombra(tema, alfa)
                cor_trilho = misturar(cima, a, cartao)
            c1 = contraste(cor_trilho, cartao)
            ok(f"C1 {tema}/{nome_cartao}: trilho vazio {c1:.2f}:1 do cartão (≥ 1,2)", c1 >= 1.2, f"{funcao}({alfa})")
            cor_barra = verde_escuro if nome_cartao == "verde" else destaque
            c2 = contraste(misturar(cor_barra, opacidade, cor_trilho), cartao)
            ok(f"C2 {tema}/{nome_cartao}: barra cheia {c2:.2f}:1 do cartão (≥ 3)", c2 >= 3, f"opacidade {opacidade}")
        if tema == "cinza":
            borda = cor_do_tema(tema, "bordaCartao")
            for nome_cartao in ("pergaminho", "azul", "verde"):
                cartao = cor_do_tema(tema, nome_cartao)
                c3 = min(contraste(borda, fundo), contraste(borda, cartao))
                ok(f"C3 cinza/{nome_cartao}: contorno {c3:.2f}:1 do fundo e do cartão (≥ 1,3)", c3 >= 1.3)

    painel = ler("TelaPainel.qml")
    ok("C3: o TelaPainel marca os cartões de dentro para ter contorno",
       re.search(r"readonly property bool cartoesComContorno: true", painel) is not None)
    for nome in ("Faixa.qml", "CartaoNumero.qml"):
        t = ler(nome)
        ok(f"C3/C4: {nome} tem contorno só quando está no Painel (padrão: sem)",
           "property bool contorno: false" in t and "cartoesComContorno" in t
           and re.search(r"border\.width: contorno && !Tema\.roxo && !Tema\.escuro \? 1 : 0", t) is not None
           and "border.color: Tema.bordaCartao" in t)
    resumo = ler("SecaoResumo.qml")
    ok("C3: as contas do Resumo (A receber, A pagar) têm contorno no cinza",
       re.search(r"id: conta\n(?:.*\n){0,8}?\s*border\.width: !Tema\.roxo && !Tema\.escuro \? 1 : 0", resumo) is not None)

    print("\nRESULTADO: " + ("APROVADO" if certo else "REPROVADO"))
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
