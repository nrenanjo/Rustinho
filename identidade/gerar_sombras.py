#!/usr/bin/env python3
"""Gera as sombras do Rustinho (024, 01 §2.4) em app/icone/sombra-<tipo>-<cor>.png, e o dobro em @2x.

Cada sombra é uma imagem de 9 partes que Sombra.qml estica em volta do cartão: nada é calculado a cada quadro. A imagem
guarda só a forma, com a força toda; quem diz quanto ela aparece é o Tema (sombraLeve, sombraCartao, sombraDestaque, sombraJanelinha).

  desce, desfoque   os mesmos do Tema: a imagem passa do cartão `desfoque` dos lados, `desfoque - desce` no alto e
                    `desfoque + desce` embaixo
  raio, dentro      o canto do cartão e quanto da imagem fica embaixo dele, em cada lado (Sombra.qml usa o mesmo)

Uso: python3 identidade/gerar_sombras.py
"""
import math
from pathlib import Path

from PIL import Image

PASTA = Path(__file__).resolve().parents[1] / "app/icone"
TIPOS = {
    "leve": dict(desce=2, desfoque=8, raio=17, dentro=20),
    "cartao": dict(desce=6, desfoque=22, raio=24, dentro=30),
    "destaque": dict(desce=1, desfoque=12, raio=24, dentro=30),
    "janelinha": dict(desce=18, desfoque=48, raio=28, dentro=42),
}
CORES = {"dely": (0x3A, 0x14, 0x46), "cerejeira": (0x7A, 0x1E, 0x46), "noite": (0, 0, 0)}


def forca(distancia, desfoque):
    """1 bem para dentro da borda da sombra, 0 a `desfoque` para fora, metade em cima da borda (a curva de um borrão)."""
    curva = lambda d: 0.5 * math.erfc(d / (desfoque / 2) / math.sqrt(2))  # noqa: E731
    resto = curva(desfoque)
    return min(1.0, max(0.0, (curva(distancia) - resto) / (1 - 2 * resto)))


def sombra(tipo, cor, escala):
    t = TIPOS[tipo]
    lado = 2 * (t["desfoque"] + t["dentro"]) + 2
    n = lado * escala
    meio = (lado - 2 * t["desfoque"]) / 2 - t["raio"]
    pontos = []
    for j in range(n):
        for i in range(n):
            # Distância do ponto até a borda do cartão (negativa dentro), com o canto redondo.
            x = abs((i + 0.5) / escala - lado / 2) - meio
            y = abs((j + 0.5) / escala - lado / 2) - meio
            d = math.hypot(max(x, 0), max(y, 0)) + min(max(x, y), 0) - t["raio"]
            pontos.append((*CORES[cor], round(255 * forca(d, t["desfoque"]))))
    imagem = Image.new("RGBA", (n, n))
    imagem.putdata(pontos)
    return imagem


if __name__ == "__main__":
    for tipo in TIPOS:
        for cor in CORES:
            for escala, fim in ((1, ""), (2, "@2x")):
                sombra(tipo, cor, escala).save(PASTA / f"sombra-{tipo}-{cor}{fim}.png", optimize=True)
