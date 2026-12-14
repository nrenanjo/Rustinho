#!/usr/bin/env python3
"""Gera os ícones do Rustinho a partir da logo oficial da 0.9.20: identidade/rustinho-logo-perola-lua.png.

A logo (a pérola furta-cor diante da lua rosa de borda dourada) foi enviada pelo dono em 12/12/2026 (D57).
Fonte: nunca alterada. Conferida pelo SHA-256 abaixo antes de qualquer saída.

O que o script faz com a fonte, sempre igual (só Pillow, resultado determinístico):
1. Limpeza da transparência, sem tocar nas cores:
   - o ruído quase invisível espalhado pelo fundo (alfa até 30, a mais de 4 px do desenho) vira transparente;
   - o corpo do desenho, exportado com alfa 248 a 254, vira opaco (255).
   A borda suave junto ao desenho (o antisserrilhado) fica como veio.
2. Recorte no desenho e centralização num quadrado transparente, com 2% de folga de cada lado
   (na fonte o desenho está fora do centro).
3. Redimensionamento (Lanczos) para cada tamanho.

O Android está suspenso (D36): este script não escreve em android/. O planeta da pílula do tema
"Planeta Roxo" (app/icone/planeta.png) é a figura do tema, não a marca, e continua o mesmo.

Uso (na raiz do projeto): python3 identidade/gerar_icones_logo.py [--conferir]
--conferir: gera tudo na memória e compara PIXEL A PIXEL (não os bytes comprimidos) com os arquivos
do projeto; sai com código 1 e lista o que difere.
"""
import hashlib
import io
import os
import sys

from PIL import Image, ImageChops, ImageFilter

RAIZ = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
FONTE = os.path.join(RAIZ, "identidade", "rustinho-logo-perola-lua.png")
SHA_FONTE = "531b08fbae9911e486ebfe7628225401a292a1ceb77737394a4c90cba38241e7"

RUIDO_ALFA_MAX = 30   # ruído: alfa de 1 a 30...
RUIDO_DISTANCIA = 4   # ...a mais de 4 px do desenho
CORPO_ALFA_MIN = 248  # corpo exportado quase opaco
FOLGA = 0.02
TAMANHOS_ICO = [16, 20, 24, 32, 40, 48, 64, 128, 256]
ICO = "instalador/rustinho.ico"


def limpar(im):
    r, g, b, a = im.split()
    desenho = a.point(lambda v: 255 if v >= 128 else 0)
    perto = desenho.filter(ImageFilter.MaxFilter(2 * RUIDO_DISTANCIA + 1))
    ruido = ImageChops.multiply(a.point(lambda v: 255 if 0 < v <= RUIDO_ALFA_MAX else 0),
                                ImageChops.invert(perto))
    # A máscara precisa ser 255: o multiply do Pillow faz a*m/255, e com 1 o resultado era 0 e a
    # limpeza não tirava nada (revisão 34, R1).
    a = ImageChops.subtract(a, ImageChops.multiply(a, ruido.point(lambda v: 255 if v else 0)))
    a = a.point(lambda v: 255 if v >= CORPO_ALFA_MIN else v)
    return Image.merge("RGBA", (r, g, b, a))


def quadrado(im):
    caixa = im.getchannel("A").getbbox()
    corte = im.crop(caixa)
    lado = round(max(corte.size) * (1 + 2 * FOLGA))
    tela = Image.new("RGBA", (lado, lado), (0, 0, 0, 0))
    tela.paste(corte, ((lado - corte.size[0]) // 2, (lado - corte.size[1]) // 2))
    return tela


def redim(base, n):
    return base.resize((n, n), Image.LANCZOS)


def saidas(base):
    """Caminho relativo à raiz -> imagem."""
    out = {}
    for n in (16, 22, 24, 32, 48, 64, 128, 256, 512):
        out[f"instalador/icones/hicolor/{n}x{n}/apps/rustinho.png"] = redim(base, n)
    out["instalador/rustinho.png"] = redim(base, 512)
    out["instalador/rustinho-256.png"] = redim(base, 256)
    # Ícone da janela (app/cpp/janela.cpp).
    out["app/icone/rustinho.png"] = redim(base, 256)
    # A marca do cartão do código de recuperação (app/cpp/cartao.cpp): grande o bastante para a
    # marca grande apagada do fundo (640 px no cartão de 2400 x 1500) sem ampliar.
    out["app/icone/rustinho-grande.png"] = redim(base, 640)
    return out


def base_da_fonte():
    dados = open(FONTE, "rb").read()
    sha = hashlib.sha256(dados).hexdigest()
    if sha != SHA_FONTE:
        sys.exit(f"fonte alterada: {sha} (esperado {SHA_FONTE})")
    return quadrado(limpar(Image.open(io.BytesIO(dados)).convert("RGBA")))


def iguais(a, b):
    a, b = a.convert("RGBA"), b.convert("RGBA")
    return a.size == b.size and ImageChops.difference(a, b).getbbox() is None


def conferir(base, alvo):
    erros = []
    for rel, im in alvo.items():
        caminho = os.path.join(RAIZ, rel)
        if not os.path.exists(caminho):
            erros.append(f"FALTA: {rel}")
        elif not iguais(Image.open(caminho), im):
            erros.append(f"DIFERENTE: {rel}")
    caminho = os.path.join(RAIZ, ICO)
    if not os.path.exists(caminho):
        erros.append(f"FALTA: {ICO}")
    else:
        ico = Image.open(caminho)
        tem = sorted(s[0] for s in ico.info.get("sizes", set()))
        if tem != TAMANHOS_ICO:
            erros.append(f"DIFERENTE: {ICO} (tamanhos {tem}, esperado {TAMANHOS_ICO})")
        else:
            for n in TAMANHOS_ICO:
                ico.size = (n, n)
                ico.load()
                if not iguais(ico, redim(base, n)):
                    erros.append(f"DIFERENTE: {ICO} ({n} px)")
    return erros


def main():
    base = base_da_fonte()
    alvo = saidas(base)
    if "--conferir" in sys.argv:
        erros = conferir(base, alvo)
        for e in erros:
            print(e)
        if erros:
            sys.exit(1)
        print(f"ícones conferidos: {len(alvo)} PNG e o ICO com {len(TAMANHOS_ICO)} tamanhos batem com a logo")
        return
    for rel, im in alvo.items():
        caminho = os.path.join(RAIZ, rel)
        os.makedirs(os.path.dirname(caminho), exist_ok=True)
        im.save(caminho, format="PNG", optimize=True)
    base.save(os.path.join(RAIZ, ICO), format="ICO", sizes=[(n, n) for n in TAMANHOS_ICO])
    print(f"gerados {len(alvo)} PNG e {ICO}")


if __name__ == "__main__":
    main()
