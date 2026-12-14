#!/usr/bin/env python3
"""T091 (parecer 2 da T039, M7): os ícones do projeto são os da logo oficial da 0.9.20 (D57).

1. Roda `identidade/gerar_icones_logo.py --conferir`, que gera tudo na memória a partir de
   `identidade/rustinho-logo-perola-lua.png` (conferida pelo SHA-256) e compara pixel a pixel com os
   arquivos do projeto. Reprova se algum ícone for de outra fonte (o planeta antigo, por exemplo) ou se
   a fonte tiver mudado.
2. Revisão 34, R1: olha os ícones do projeto por conta própria, sem regerar (o --conferir não vê um
   defeito do próprio gerador). Em cada ícone grande:
   - nenhum pixel com alfa > 0 a mais de 4 px do desenho (alfa >= 128): o ruído do fundo foi limpo;
   - a logo centrada: margem esquerda e direita (e de cima e de baixo) diferem no máximo 1 px.
   Com a limpeza do ruído sem efeito, o ruído sobra no fundo e o recorte sai torto (margens 7 e 10 no
   ícone de 256 px), e este teste reprova.

A CI roda este arquivo entre os "testes soltos" (app/testes/estatico_*.py).

Uso: python3 app/testes/estatico_icones_logo.py [raiz do projeto]
"""
import os
import subprocess
import sys

from PIL import Image, ImageChops, ImageFilter

DISTANCIA = 4
ICONES_GRANDES = [
    "instalador/icones/hicolor/256x256/apps/rustinho.png",
    "instalador/icones/hicolor/512x512/apps/rustinho.png",
    "instalador/rustinho.png",
    "instalador/rustinho-256.png",
    "app/icone/rustinho.png",
    "app/icone/rustinho-grande.png",
]


def medir(caminho):
    """(pixels de ruído a mais de 4 px do desenho, margens esquerda, direita, cima, baixo)."""
    im = Image.open(caminho).convert("RGBA")
    a = im.getchannel("A")
    w, h = im.size
    desenho = a.point(lambda v: 255 if v >= 128 else 0)
    perto = desenho.filter(ImageFilter.MaxFilter(2 * DISTANCIA + 1))
    fora = ImageChops.multiply(a.point(lambda v: 255 if v else 0), ImageChops.invert(perto))
    ruido = sum(fora.histogram()[1:])
    caixa = a.getbbox()
    if caixa is None:
        return ruido, None
    return ruido, (caixa[0], w - caixa[2], caixa[1], h - caixa[3])


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    certos = errados = 0

    gerador = os.path.join(raiz, "identidade", "gerar_icones_logo.py")
    if not os.path.isfile(gerador):
        print(f"✘ o gerador da logo não existe: {gerador}")
        errados += 1
    else:
        r = subprocess.run([sys.executable, "-I", gerador, "--conferir"], cwd=raiz)
        if r.returncode == 0:
            print("✔ os ícones do projeto são os da logo oficial (pérola e lua)")
            certos += 1
        else:
            print(f"✘ os ícones do projeto não batem com a logo oficial (saída {r.returncode})")
            errados += 1

    for rel in ICONES_GRANDES:
        caminho = os.path.join(raiz, rel)
        if not os.path.isfile(caminho):
            print(f"✘ falta o ícone {rel}")
            errados += 1
            continue
        ruido, m = medir(caminho)
        if m is None:
            print(f"✘ {rel}: ícone todo transparente")
            errados += 1
            continue
        esq, dir_, cima, baixo = m
        problemas = []
        if ruido:
            problemas.append(f"{ruido} pixels de ruído a mais de {DISTANCIA} px do desenho")
        if abs(esq - dir_) > 1 or abs(cima - baixo) > 1:
            problemas.append(f"logo fora do centro (margens esq {esq}, dir {dir_}, cima {cima}, baixo {baixo})")
        if problemas:
            print(f"✘ {rel}: " + "; ".join(problemas))
            errados += 1
        else:
            print(f"✔ {rel}: fundo limpo e logo centrada (margens {esq}, {dir_}, {cima}, {baixo})")
            certos += 1

    print(f"RESULTADO: {certos} certos, {errados} errados")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
