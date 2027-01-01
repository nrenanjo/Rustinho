#!/usr/bin/env python3
"""016 T080 (pedido do proprietário, 09/12/2026): o olho vai para junto dos botões da tela, só com o ícone.

"O "Ocultar/Mostrar valores" pode ficar ao lado do botão de etiquetas. Você vai tirar o texto do botão e deixar esses
ícones, pode deixar nesse formato de pílula mesmo. Quando o custo está ocultado não deve aparecer "Preço de revenda".
Apenas muda de lugar e de aparência, o botão continua com o mesmo efeito." Respostas do dono: em todas as telas; com o
olho fechado some só o título (o valor fica e pode ser mudado); o ícone mostra o estado de agora (pílula escura com o
olho riscado = valores ocultos; pílula clara com o olho aberto = valores à mostra).

Abre o Rustinho de verdade numa tela virtual, na ficha da peça (a Ana, gerente), uma vez em cada tema (o de sempre, o
AMOLED e o Planeta Roxo), na janela larga e na estreita, e confere:

  O1  o olho fica na linha dos botões da tela (dentro de acoesDoTopo), logo à esquerda da Etiqueta, na mesma altura;
  O2  é só o ícone: estreito (≤ 60 px) e sem texto à vista ("Mostrar valores"/"Ocultar valores" só como nome acessível);
  O3  olho fechado: pílula escura; sem o título "Preço de revenda"; o valor (100,00) continua;
  O4  um clique abre: o nome passa a "Esconder valores", a pílula fica clara e o título "Revenda" volta (o nome dele na ficha pelo PDF, 30/12);
  O5  na tela de vender o olho também fica na linha dos botões (acoesDoTopo);
  O6  nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_olho_t080.py [pasta para as fotos]
"""

import os
import subprocess
import sys
import tempfile
import time

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":96")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA
TEMAS = (("de sempre", None), ("AMOLED", "dely_noite"), ("Cerejeira", "cerejeira"), ("Cerejeira noite", "cerejeira_noite"))
JANELAS = ((1366, 768), (480, 340))


def esperar(rr, cond, segundos=10.0):
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if cond(t) or time.monotonic() > fim:
            return t
        time.sleep(0.4)


def redimensionar(rr, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(rr.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        base.xdo("windowsize", j, str(largura), str(altura))
        base.xdo("windowmove", j, "0", "0")
    base.xdo("mousemove", str(largura // 2), str(altura // 2))
    time.sleep(1.5)


def texto_em(t, texto):
    """(x, y) do primeiro texto igual a `texto` (sem acento e sem caixa), ou None."""
    for x, y, s in t:
        if base.simples(s) == base.simples(texto):
            return x, y
    return None


def dentro(caixa, ret, folga=1):
    cx, cy, cw, ch = caixa
    x, y, w, h = ret
    return x >= cx - folga and y >= cy - folga and x + w <= cx + cw + folga and y + h <= cy + ch + folga


def cor_da_pilula(foto, rr, ret):
    """A cor média da pílula, numa faixa vertical perto da ponta esquerda (longe do ícone)."""
    im = Image.open(foto).convert("RGB")
    x, y, _w, h = ret
    v = []
    for dy in (-4, 0, 4):
        px, py = rr.ponto(x + 9, y + h / 2 + dy)
        v.append(im.getpixel((px, py)))
    return tuple(sum(c[i] for c in v) / len(v) for i in range(3))


# 016 T080 (dono, 09/12 noite): "exatamente com as cores que te enviei". Cores medidas no meio da pílula da imagem
# do dono: oculto = roxo escuro (#52217A a #5A2581); à mostra = lilás (#B77CE8 a #B97BE8). Tolerância de 40 na
# distância RGB, para cobrir o degradê, o realce do mouse e o anti-serrilhado; as cores antigas (#3F3B44 e #F1E6F2)
# ficam bem longe disso.
COR_OCULTO = (0x55, 0x23, 0x7D)
COR_VISTO = (0xB9, 0x7B, 0xE8)


def perto(cor, alvo, tolerancia=40):
    return sum((a - b) ** 2 for a, b in zip(cor, alvo)) ** 0.5 <= tolerancia


def hexa(cor):
    return "#%02X%02X%02X" % tuple(int(round(c)) for c in cor)


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t080-")
    os.makedirs(fotos, exist_ok=True)
    res = tema.Resultado()
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        if xvfb.poll() is not None:
            sys.exit(f"o Xvfb não abriu na tela {TELA} (ocupada?)")
        completo = True
        for nome, valor in TEMAS:
            print(f"== tema {nome}", flush=True)
            completo = rodar(res, fotos, nome, valor) and completo
    finally:
        xvfb.terminate()
        xvfb.wait(10)
    erros = [f for f in os.listdir(fotos) if f.endswith(".log")
             and any(e in open(os.path.join(fotos, f), errors="replace").read() for e in ("TypeError", "ReferenceError"))]
    res.conferir("O6 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio deixa as conferências seguintes sem rodar: contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def conferir_peca(res, rr, T, rotulo, modo):
    """O1–O4 na ficha da peça, na janela de agora. Deixa o olho fechado de novo no fim."""
    t = esperar(rr, lambda t: "olho" in u.geos(t) and texto_em(t, "Etiqueta") is not None, 10)
    g = u.geos(t)
    foto = rr.foto(f"-{rotulo}-fechado")
    olho = g.get("olho")
    acoes = g.get("acoesDoTopo")
    etiqueta = texto_em(t, "Etiqueta")
    if olho is None or acoes is None or etiqueta is None:
        res.conferir(T + f"O1 [{rotulo}] o olho está na linha dos botões, ao lado da Etiqueta", False,
                     f"olho {olho}, acoesDoTopo {acoes}, Etiqueta {etiqueta}, foto {foto}")
        return False
    ox, oy, ow, oh = olho
    meio_y = oy + oh / 2
    res.conferir(T + f"O1 [{rotulo}] o olho fica dentro da linha dos botões (acoesDoTopo)", dentro(acoes, olho),
                 f"olho {olho}, acoesDoTopo {acoes}, foto {foto}")
    # Logo à esquerda da Etiqueta e na mesma altura: entre o fim do olho e o texto da Etiqueta só cabe o ícone da
    # impressora e a margem do botão (menos de 90 px).
    res.conferir(T + f"O1 [{rotulo}] o olho fica logo à esquerda da Etiqueta, na mesma altura",
                 ox + ow <= etiqueta[0] and etiqueta[0] - (ox + ow) <= 90 and abs(meio_y - etiqueta[1]) <= 6,
                 f"olho {olho}, Etiqueta em {etiqueta}, foto {foto}")
    textos = [s for _, _, s in t]
    res.conferir(T + f"O2 [{rotulo}] só o ícone, 88 × 44 (024, 01 §2.5), sem texto à vista",
                 (ow, oh) == (88, 44) and not any(s in ("Ocultar valores", "Mostrar", "Esconder") for s in textos),
                 f"olho {olho}, foto {foto}")
    # 024 (T069): no Cerejeira, o olho tem as cores dele; no Dely, as da imagem do dono.
    cores = tema.cores_do_olho(modo) if modo and modo.startswith("cerejeira") else None
    cor_oculto = tema.rgb(cores["fechado"]["meio"]) if cores else COR_OCULTO
    cor_visto = tema.rgb(cores["aberto"]["meio"]) if cores else COR_VISTO
    escura = cor_da_pilula(foto, rr, olho)
    res.conferir(T + f"O3 [{rotulo}] olho fechado: pílula do tema, nome \"Mostrar valores\"",
                 perto(escura, cor_oculto) and "Mostrar valores" in textos,
                 f"cor {hexa(escura)} (esperada perto de {hexa(cor_oculto)}), foto {foto}")
    res.conferir(T + f"O3 [{rotulo}] olho fechado: sem o título \"Revenda\"; o valor 100,00 fica",
                 "Revenda" not in textos and "Preço de revenda" not in textos and any("100,00" in s for s in textos), f"foto {foto}")
    rr.clicar_em(olho)
    rr.autorizar_olho(lambda ts: not any(v in ("Revenda", "Custo", "Lucro") for _, _, v in ts))
    t = esperar(rr, lambda t: any(s == "Esconder valores" for _, _, s in t), 5)
    time.sleep(0.4)  # a cor da pílula anima em 120 ms
    t = rr.textos()
    g = u.geos(t)
    foto = rr.foto(f"-{rotulo}-aberto")
    textos = [s for _, _, s in t]
    aberto = g.get("olho", olho)
    clara = cor_da_pilula(foto, rr, aberto)
    res.conferir(T + f"O4 [{rotulo}] após a senha, nome \"Esconder valores\", pílula do tema, \"Revenda\" volta",
                 "Esconder valores" in textos and perto(clara, cor_visto) and "Revenda" in textos,
                 f"cor {hexa(clara)} (esperada perto de {hexa(cor_visto)}), foto {foto}")
    rr.clicar_em(aberto)
    esperar(rr, lambda t: any(s == "Mostrar valores" for _, _, s in t), 5)
    time.sleep(0.4)
    return True


def rodar(res, fotos, nome_tema, valor_tema):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t080-")
    rr = None
    T = f"[{nome_tema}] "
    sufixo = valor_tema or "sempre"
    try:
        filtro, _compra, _oleo = base.montar_loja(pasta)
        tema.gravar_tema(pasta, "tela_tema", valor_tema)
        rr = u.Rustinho(pasta, "TelaPeca", {"produtoId": filtro}, fotos, f"t080-peca-{sufixo}")
        rr.entrar("Ana")
        time.sleep(2)
        completo = True
        for largura, altura in JANELAS:
            redimensionar(rr, largura, altura)
            completo = conferir_peca(res, rr, T, f"{largura}x{altura}", valor_tema) and completo
        rr.fechar()
        rr = None
        # O5: a tela de vender (TopoComSeta) também leva o olho na linha dos botões.
        rr = u.Rustinho(pasta, "TelaVender", {}, fotos, f"t080-vender-{sufixo}")
        rr.entrar("Ana")
        t = esperar(rr, lambda t: "olho" in u.geos(t) and "acoesDoTopo" in u.geos(t), 10)
        g = u.geos(t)
        foto = rr.foto("-vender")
        olho, acoes = g.get("olho"), g.get("acoesDoTopo")
        res.conferir(T + "O5 na tela de vender o olho fica na linha dos botões",
                     olho is not None and acoes is not None and dentro(acoes, olho),
                     f"olho {olho}, acoesDoTopo {acoes}, foto {foto}")
        return completo
    finally:
        if rr is not None:
            rr.fechar()
        subprocess.run(["rm", "-rf", "--", pasta], check=False)


if __name__ == "__main__":
    main()
