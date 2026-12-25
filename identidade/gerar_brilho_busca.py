#!/usr/bin/env python3
"""Gera o brilho da barra de busca (024, 01 §7.1) em app/icone/brilho-busca-<modo>.png, e o dobro em @2x.

Uma imagem por modo, na cor `acaoViva` da paleta (app/base/Paleta019.qml), e uma para o erro. É a luz em volta de uma
cápsula de 52 de altura, que MolduraCampo.qml põe atrás da barra e estica só no meio: nada é calculado a cada quadro. A
imagem guarda a luz com a força toda; quem diz quanto ela aparece, parada e com o foco, é a MolduraCampo.

  BARRA     a altura da cápsula para a qual a imagem é desenhada
  ALCANCE   até onde a luz chega. Fica abaixo da folga entre a barra e o que vem embaixo (14): o cartão vizinho não a pega

Uso: python3 identidade/gerar_brilho_busca.py
"""
import math
import re
from pathlib import Path

from PIL import Image

RAIZ = Path(__file__).resolve().parents[1]
BARRA, ALCANCE = 52, 12  # os mesmos de MolduraCampo.qml
MODOS = ("dely", "dely-noite", "cerejeira", "cerejeira-noite")


def cores():
    paleta = (RAIZ / "app/base/Paleta019.qml").read_text(encoding="utf-8")
    vivas = re.findall(r'acaoViva: "#([0-9A-F]{6})"', paleta)
    assert len(vivas) == len(MODOS), vivas
    # O erro, na barra escura, é o vermelho claro das noites, quase o mesmo nos dois temas.
    return dict(zip(MODOS, vivas), erro=re.search(r'"dely-noite": \{.*?\berro: "#([0-9A-F]{6})"', paleta, re.S)[1])


def luz(distancia):
    """1 na borda da cápsula (e embaixo dela), 0 no fim do alcance, sem degrau."""
    d = max(0.0, distancia)
    return 0.0 if d >= ALCANCE else math.exp(-((d / 5) ** 1.5)) * (1 - (d / ALCANCE) ** 4)


def brilho(cor, escala):
    largura, altura = 2 * (ALCANCE + BARRA // 2) + 2, 2 * ALCANCE + BARRA
    rgb = tuple(int(cor[i:i + 2], 16) for i in (0, 2, 4))
    pontos = []
    for j in range(altura * escala):
        for i in range(largura * escala):
            # Do ponto até a borda da cápsula, com as duas pontas redondas.
            x = max(0.0, abs((i + 0.5) / escala - largura / 2) - 1)
            y = (j + 0.5) / escala - altura / 2
            pontos.append((*rgb, round(255 * luz(math.hypot(x, y) - BARRA / 2))))
    imagem = Image.new("RGBA", (largura * escala, altura * escala))
    imagem.putdata(pontos)
    return imagem


if __name__ == "__main__":
    for modo, cor in cores().items():
        for escala, fim in ((1, ""), (2, "@2x")):
            brilho(cor, escala).save(RAIZ / f"app/icone/brilho-busca-{modo}{fim}.png", optimize=True)
