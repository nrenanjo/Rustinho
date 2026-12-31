#!/usr/bin/env python3
"""016 T073 (pedido do proprietário, 09/12/2026, noite): "tire o delineado dos cartões das unidades de medida, quero
apenas as cores padrão fazendo diferença entre a área interna e a externa."

Confere no código (sem abrir o programa), nos quatro modos, nos três cartões de escolha
(o da unidade, o da troca de unidade e o da EscolherOpcao; revisão 12, B2):
  U1  o cartão de unidade não tem contorno em repouso (o teclado destaca a base por dentro);
  U2  a cor do cartão em repouso é uma cor do Tema e fica pelo menos 1,2:1 do fundo da janelinha (Painel: pergaminho);
  U3  o texto do cartão (tinta) fica pelo menos 4,5:1 do cartão, e o do cartão atual (tintaAtual) do "atual".
  U4  com o mouse em cima ou apertado, a cor ainda separa a opção da janelinha e mantém o texto legível.

    python3 app/testes/contraste_unidades_016.py
"""

import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_tema_0918 import cores_do_tema

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
QML = os.path.join(RAIZ, "app", "qml")
TEMA = os.path.join(RAIZ, "app", "base", "Tema.qml")
TEMAS = ('dely', 'dely_noite', 'cerejeira', 'cerejeira_noite')
CARTOES = (("EscolherUnidade.qml", "botaoUnidade"), ("EscolherUnidade.qml", "cartaoTroca"),
           ("EscolherOpcao.qml", "cartao"))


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


def cor_do_tema(tema, nome):
    return hexa(cores_do_tema(tema)[nome])


def conferir():
    certos, faltas = [], []

    def ok(nome, cond, detalhe=""):
        (certos if cond else faltas).append(nome + (f" ({detalhe})" if detalhe else ""))

    painel = open(os.path.join(QML, "Painel.qml"), encoding="utf-8").read()
    mp = re.search(r"property color cor: Tema\.(\w+)", painel)
    if not mp:
        raise RuntimeError("INSTRUMENTAÇÃO: não achei a cor do Painel")
    # Revisão 12 (B2): os três cartões de escolha, não só o da unidade: o da troca de unidade e o da EscolherOpcao.
    for arquivo, ident in CARTOES:
        q = open(os.path.join(QML, arquivo), encoding="utf-8").read()
        m = re.search(r"id: " + ident + r"\b.*?background: SuperficieCartao \{(.*?)\n\s*\}", q, re.S)
        if not m:
            raise RuntimeError(f"INSTRUMENTAÇÃO: não achei o fundo do cartão {ident} em {arquivo}")
        fundo = m.group(1)
        quem = f"{arquivo} {ident}"
        ok(f"U1 {quem} sem contorno com indicação de foco",
           "border." not in fundo and f"focoDoCartao: {ident}.visualFocus" in fundo)
        cor = re.search(rf"color:\s*{ident}\.ativa\s*\? \({ident}\.down \? Tema\.atualBaixo "
                        rf": {ident}\.hovered \? Tema\.atualSobre : Tema\.atual\)\s*:\s*"
                        rf"{ident}\.down \|\| {ident}\.hovered \? Tema\.(cartaoEscolhaSobre) : Tema\.(cartaoEscolha)\b", fundo)
        if not cor:
            raise RuntimeError(f"INSTRUMENTAÇÃO: não achei as cores do cartão {ident}")
        sobre, repouso = cor.groups()
        for tema in TEMAS:
            c, p = cor_do_tema(tema, repouso), cor_do_tema(tema, mp.group(1))
            r = contraste(c, p)
            ok(f"U2 {quem} {tema}: o cartão ({repouso}) fica pelo menos 1,2:1 do fundo da janelinha "
               f"({mp.group(1)})", r >= 1.2, f"{r:.2f}")
            rt = contraste(cor_do_tema(tema, "tinta"), c)
            ok(f"U3 {quem} {tema}: o texto (tinta) fica pelo menos 4,5:1 do cartão", rt >= 4.5, f"{rt:.2f}")
            tocado = cor_do_tema(tema, sobre)
            rs = contraste(tocado, p)
            ok(f"U4 {quem} {tema}: opção sob o mouse ou apertada", rs >= 1.2, f"{rs:.2f}")
            for tinta in ("tinta", "tintaSuave"):
                rtexto = contraste(cor_do_tema(tema, tinta), tocado)
                ok(f"U4 {quem} {tema}: {tinta} em {sobre}", rtexto >= 4.5, f"{rtexto:.2f}")
    for tema in TEMAS:
        ra = contraste(cor_do_tema(tema, "tintaAtual"), cor_do_tema(tema, "atual"))
        ok(f"U3 {tema}: o texto do cartão atual fica pelo menos 4,5:1 do atual", ra >= 4.5, f"{ra:.2f}")
    return certos, faltas


def main():
    certos, faltas = conferir()
    for c in certos:
        print("✔", c)
    for f in faltas:
        print("✘", f)
    print(f"RESULTADO: {len(certos)} certos, {len(faltas)} errados")
    return 1 if faltas else 0


if __name__ == "__main__":
    sys.exit(main())
