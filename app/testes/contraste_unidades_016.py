#!/usr/bin/env python3
"""016 T073 (pedido do proprietário, 09/12/2026, noite): "tire o delineado dos cartões das unidades de medida, quero
apenas as cores padrão fazendo diferença entre a área interna e a externa."

Confere no código (sem abrir o programa), nos três temas (cinza, roxo e AMOLED), nos três cartões de escolha
(o da unidade, o da troca de unidade e o da EscolherOpcao; revisão 12, B2):
  U1  o cartão de unidade não tem contorno em repouso (só o foco do teclado desenha a borda de 2 px);
  U2  a cor do cartão em repouso é uma cor do Tema e fica pelo menos 1,2:1 do fundo da janelinha (Painel: pergaminho);
  U3  o texto do cartão (tinta) fica pelo menos 4,5:1 do cartão, e o do cartão atual (tintaAtual) do "atual".

    python3 app/testes/contraste_unidades_016.py
"""

import os
import re
import sys

RAIZ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
QML = os.path.join(RAIZ, "app", "qml")
TEMA = os.path.join(RAIZ, "app", "base", "Tema.qml")
TEMAS = ("cinza", "roxo", "amoled")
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


def cor_do_tema(tema, nome, t=None):
    """O valor de `nome` no Tema. Aceita o ternário de três cores, o de duas (escuro ? y : z), a cor fixa e o
    apelido entre cores do próprio Tema (roxo ? papel : botao)."""
    t = t or open(TEMA, encoding="utf-8").read()
    m = re.search(r"readonly property color " + nome + r":\s*([^\n/]+)", t)
    if not m:
        raise RuntimeError(f"INSTRUMENTAÇÃO: não achei a cor {nome} no Tema")
    expr = m.group(1).strip()
    m3 = re.fullmatch(r'roxo(?: && roxoFiel)? \? "(#\w+)" : escuro \? "(#\w+)" : "(#\w+)"', expr)
    if m3:
        return hexa({"roxo": m3.group(1), "amoled": m3.group(2), "cinza": m3.group(3)}[tema])
    m2 = re.fullmatch(r'escuro \? "(#\w+)" : "(#\w+)"', expr)
    if m2:
        return hexa(m2.group(1) if tema == "amoled" else m2.group(2))
    # roxoFiel é falso (Tema.qml): "roxo && roxoFiel ? x : z" vale z em todos os temas.
    mf = re.fullmatch(r'roxo && roxoFiel \? "#\w+" : "(#\w+)"', expr)
    if mf:
        return hexa(mf.group(1))
    m1 = re.fullmatch(r'"(#\w+)"', expr)
    if m1:
        return hexa(m1.group(1))
    ma = re.fullmatch(r"roxo \? (\w+) : escuro \? (\w+) : (\w+)", expr)
    if ma:
        return cor_do_tema(tema, {"roxo": ma.group(1), "amoled": ma.group(2), "cinza": ma.group(3)}[tema], t)
    ma = re.fullmatch(r"roxo \? (\w+) : (\w+)", expr)
    if ma:
        return cor_do_tema(tema, ma.group(1) if tema == "roxo" else ma.group(2), t)
    raise RuntimeError(f"INSTRUMENTAÇÃO: não sei ler a cor {nome} = {expr}")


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
        m = re.search(r"id: " + ident + r"\b.*?background: Rectangle \{(.*?)\n\s*\}", q, re.S)
        if not m:
            raise RuntimeError(f"INSTRUMENTAÇÃO: não achei o fundo do cartão {ident} em {arquivo}")
        fundo = m.group(1)
        quem = f"{arquivo} {ident}"
        borda = re.search(r"border\.width:\s*([^\n]+)", fundo)
        ok(f"U1 {quem}: o cartão não tem contorno em repouso (só o foco desenha a borda)",
           borda is not None and re.fullmatch(ident + r"\.visualFocus \? 2 : 0", borda.group(1).strip()) is not None,
           borda.group(1).strip() if borda else "sem border.width")
        cor = re.search(r"color:\s*" + ident + r"\.ativa \? Tema\.atual\s*:.*?: " + ident
                        + r"\.hovered \? Tema\.botaoSobre : Tema\.(\w+)", fundo, re.S)
        if not cor:
            raise RuntimeError(f"INSTRUMENTAÇÃO: não achei a cor do cartão {ident} em repouso")
        repouso = cor.group(1)
        for tema in TEMAS:
            c, p = cor_do_tema(tema, repouso), cor_do_tema(tema, mp.group(1))
            r = contraste(c, p)
            ok(f"U2 {quem} {tema}: o cartão ({repouso}) fica pelo menos 1,2:1 do fundo da janelinha "
               f"({mp.group(1)})", r >= 1.2, f"{r:.2f}")
            rt = contraste(cor_do_tema(tema, "tinta"), c)
            ok(f"U3 {quem} {tema}: o texto (tinta) fica pelo menos 4,5:1 do cartão", rt >= 4.5, f"{rt:.2f}")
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
