#!/usr/bin/env python3
"""016 T077 (pedido do proprietário, 09/12/2026, com a imagem de referência): a luz da navegação contextual guiada.

"Essa deve ser a iluminação ideal da navegação contextual guiada, mas as bordas seguem o padrão de cores do Rustinho;
a imagem é só um exemplo de como a iluminação tem bordas difusas." Respostas do dono: **uma cor só** (a do Rustinho) e
**todos os campos que faltam acesos ao mesmo tempo**.

Abre o Rustinho de verdade numa tela virtual, numa loja sem UF e sem CNPJ, em Configurações › Fiscal, e segue a guia
("Ir para Loja"), uma vez em cada tema (o de sempre, o AMOLED e o Planeta Roxo; nos dois últimos a luz é medida sobre
o fundo do próprio tema, e "claro por dentro" é a cor do papel do tema). Confere, em cada tema:

  L1  os dois campos que faltam (CNPJ e Estado) ficam acesos juntos: duas luzes, uma na caixa do CNPJ e outra na do
      Estado, ao lado (antes: uma luz só, em volta da linha inteira);
  L2  a luz abraça a caixa do campo, sem o rótulo (altura de uma caixa, ≤ 48 px);
  L3  a luz é magenta (a cor do Rustinho), forte junto ao contorno;
  L4  a borda é difusa: a luz cai aos poucos (2 px > 8 px > 16 px, ainda visível a 8 e a 16 px) e some antes de 40 px
      (de 31 a 35 px o fundo fica igual, e dentro do campo de cima, a 44 px, não há luz); no roxo a curva da referência
      fica cheia até uns 8 px (2 px >= 8 px > 16 px);
  L5  o campo aceso continua claro por dentro (sem o véu);
  L6  escolhendo o Estado, a luz dele apaga e a do CNPJ continua;
  L7  nenhum TypeError/ReferenceError no registro;
  L8  a luz de um campo não entra no outro campo aceso ao lado (por dentro, junto à borda vizinha, só o papel).

    python3 app/testes/telas_luz_difusa_t077.py [pasta para as fotos]
"""

import os
import re
import subprocess
import sys
import tempfile
import time

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":97")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA

DADOS = "DELETE FROM config WHERE chave IN ('loja_uf', 'loja_cnpj');"


def esperar(rr, cond, segundos=10.0):
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if cond(t) or time.monotonic() > fim:
            return t
        time.sleep(0.4)


def luzes(g):
    return sorted((v for n, v in g.items() if n == "luzGuia" or n.startswith("luzGuia_")), key=lambda r: r[0])


def perto(a, b, tol=2.5):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


def magenta(px):
    r, g, b = px[:3]
    return (r + b) / 2 - g


def faixa(im, rr, ret, d):
    """A mediana do "magenta" na linha d px acima da borda de cima da luz `ret` (na janela), ao longo da largura dela
    (a mediana deixa de fora o texto do rótulo, que é cinza)."""
    x, y, w, _ = ret
    valores = []
    for xx in range(int(x + 10), int(x + w - 10), 3):
        px, py = rr.ponto(xx, y - d)
        valores.append(magenta(im.getpixel((px, py))))
    valores.sort()
    return valores[len(valores) // 2]


def raio_do_campo():
    """O canto da caixa dos campos (Tema.medida.raioCampo no Tema.qml): 14 desde a 024 T067 (era 7)."""
    with open(tema.TEMA_QML, encoding="utf-8") as f:
        achado = re.search(r"readonly property int raioCampo:\s*(\d+)", f.read())
    if not achado:
        sys.exit("não achei no Tema.qml o canto dos campos (medida.raioCampo)")
    return int(achado.group(1))


def magenta_por_dentro(im, rr, ret, x0, x1):
    """O maior "magenta" dentro da caixa `ret`, nas colunas x0..x1 (relativas à caixa), longe dos cantos arredondados:
    as linhas começam e acabam a um canto (`raio_do_campo`) das bordas de cima e de baixo. Mais perto, a coluna junto à
    borda cai na curva do canto, onde fica o contorno magenta do próprio campo."""
    x, y, w, h = ret
    folga = max(8, raio_do_campo())
    v = []
    for xx in range(int(x + x0), int(x + x1) + 1):
        for yy in range(int(y + folga), int(y + h - folga) + 1, 3):
            v.append(magenta(im.getpixel(rr.ponto(xx, yy))))
    return max(v)


def claro_por_dentro(im, rr, ret):
    x, y, w, h = ret
    v = []
    for xx in range(int(x + w * 0.6), int(x + w - 30), 4):
        px, py = rr.ponto(xx, y + h / 2)
        v.append(sum(im.getpixel((px, py))[:3]) / 3)
    v.sort()
    return v[len(v) // 2]


# Os três temas: (nome, valor de `tela_tema`, o "papel" de dentro dos campos no Tema.qml). No de sempre a luz é medida
# como acréscimo absoluto (o fundo é cinza, magenta 0); no AMOLED e no roxo, como acréscimo sobre o fundo do mesmo tema,
# 56 px acima da caixa, onde a luz já acabou (Tema.buscaAlcance é 30).
TEMAS = (("de sempre", None), ("AMOLED", "dely_noite"), ("Cerejeira", "cerejeira"), ("Cerejeira noite", "cerejeira_noite"))
LONGE = 56
# Acima da caixa do CNPJ fica o campo "Nome da loja", com o contorno a 40 e 41 px da caixa (024 T067, campos de 44 px;
# antes o contorno ficava a 38). A luz acaba a Tema.buscaAlcance (30 px): de 31 a 35 px, entre ela e o campo de cima,
# o fundo fica igual (FIM_DA_LUZ); dentro do campo de cima, depois do contorno (DENTRO_DE_CIMA), não há luz, contra o
# mesmo campo mais acima (LONGE). As medidas partem da luz, que pode ficar até 2,5 px acima da caixa (L1): por isso a
# faixa para em 35 px, longe do contorno.
FIM_DA_LUZ = tuple(range(31, 36))
DENTRO_DE_CIMA = 44


def papel(valor):
    return tema.rgb(tema.cores_do_tema(valor or "dely")["papel"])


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t077-")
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
    res.conferir("L7 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio deixa as conferências seguintes sem rodar: contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def rodar(res, fotos, nome_tema, valor_tema):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t077-")
    rr = None
    T = f"[{nome_tema}] "
    try:
        base.montar_loja(pasta)
        tema.por_fora(pasta, DADOS)
        tema.gravar_tema(pasta, "tela_tema", valor_tema)
        rr = u.Rustinho(pasta, "TelaConfiguracoes", {"secao": "fiscal"}, fotos, f"t077-{valor_tema or 'sempre'}")
        rr.entrar("Ana")
        t = esperar(rr, lambda t: any("Ir para Loja" == s for _, _, s in t), 15)
        if not any("Ir para Loja" == s for _, _, s in t):
            res.conferir(T + "o Fiscal mostra \"Ir para Loja\"", False, f"foto {rr.foto('-sem-botao')}")
            return False
        # Deixar os 56 px de amostra livres da borda do vão fixo.
        rr.redimensionar(1280, 960)
        rr.clicar("Ir para Loja")
        # A guia rola até a linha e só então acende (MG-3); espera as luzes e o esmaecer terminar.
        t = esperar(rr, lambda t: "luzGuia" in u.geos(t) and "campoCnpjLojaCaixa" in u.geos(t), 15)
        # O vão dos avisos passa rente aos campos: aberto, a borda dele entra na medida da luz; ao sumir, os campos mudam de
        # lugar. Os avisos saem antes de medir. A frase da guia fica no vão, e ele tem de estar longe das luzes.
        rr.fechar_avisos()
        time.sleep(1.5)
        t = rr.textos()
        vao = base.vao_da_tela(t)
        g = u.geos(t)
        erro_guia = base.pilula_no_vao(t, "Passo 1 de 2. Escolha o estado da loja.", fixo=True)
        res.conferir(T + "a guia das duas faltas continua no vão com a seta", not erro_guia, erro_guia)
        perto_do_vao = [r for r in luzes(g) if vao is not None and vao["altura"] > 0
                        and r[1] - LONGE < vao["corte"] + vao["altura"] and r[1] + r[3] + LONGE > vao["corte"]]
        if base.avisos_do_vao(t) or perto_do_vao:
            res.conferir(T + "os avisos saem antes da medida, e o vão da guia fica longe das luzes", False,
                         f"{vao}, luzes {perto_do_vao}, foto {rr.foto('-vao-aberto')}")
            return False
        foto = rr.foto("-acesos")
        ls = luzes(g)
        caixa = g.get("campoCnpjLojaCaixa")
        if caixa is None or not ls:
            res.conferir(T + "L1 a guia acende os campos", False, f"luzes {ls}, caixa do CNPJ {caixa}, foto {foto}")
            return False
        luz_cnpj = next((r for r in ls if perto(r, caixa)), None)
        outras = [r for r in ls if r is not luz_cnpj]
        luz_uf = next((r for r in outras if abs(r[1] - caixa[1]) <= 3 and r[0] > caixa[0] + caixa[2]
                       and abs(r[3] - caixa[3]) <= 3), None)
        res.conferir(T + "L1 duas luzes, uma na caixa do CNPJ e outra na do Estado, ao lado",
                     len(ls) == 2 and luz_cnpj is not None and luz_uf is not None,
                     f"luzes {ls}, caixa do CNPJ {caixa}, foto {foto}")
        res.conferir(T + "L2 a luz abraça só a caixa (sem o rótulo)", all(r[3] <= 48 for r in ls), f"luzes {ls}")
        if luz_cnpj is None:
            return False
        im = Image.open(foto).convert("RGB")
        bruto = {d: faixa(im, rr, luz_cnpj, d) for d in (2, 8, 16, *FIM_DA_LUZ, DENTRO_DE_CIMA, LONGE)}
        fundo = 0 if valor_tema is None else bruto[LONGE]
        m = {d: bruto[d] - fundo for d in (2, 8, 16, DENTRO_DE_CIMA)}
        depois = [bruto[d] for d in FIM_DA_LUZ]
        print(f"{T}magenta acima do CNPJ (sobre o fundo {fundo}): {m}; de 31 a 35 px: {depois}", flush=True)
        res.conferir(T + "L3 a luz é magenta, forte junto ao contorno", m[2] >= 25, f"medidas {m}, foto {foto}")
        res.conferir(T + "L4 a borda é difusa: cai aos poucos e some antes de 40 px",
                     # No roxo a curva da referência (Tema.buscaLuzEm, a mesma do halo da barra de pesquisa) fica cheia
                     # até uns 8 px e só depois cai: ali 2 px e 8 px podem empatar; nunca sobe.
                     # No Cerejeira também: um ou dois pontos de cor são arredondamento da foto.
                     (m[2] + 2 >= m[8] if valor_tema == "cerejeira" else m[2] > m[8]) and m[8] > m[16]
                     and m[8] >= 0.2 * m[2] and m[16] >= 2 and abs(m[DENTRO_DE_CIMA]) <= 4
                     and max(depois) - min(depois) <= 2,
                     f"medidas {m}, de 31 a 35 px {depois}, foto {foto}")
        dentro = claro_por_dentro(im, rr, luz_cnpj)
        # Claro por dentro = a cor do papel do tema, sem o véu (o véu do AMOLED tira 55%: de 20 para 9).
        alvo = sum(papel(valor_tema)) / 3
        res.conferir(T + "L5 o campo aceso fica com a cor do papel do tema, sem o véu",
                     dentro >= 235 if valor_tema is None else abs(dentro - alvo) <= 5,
                     f"brilho {dentro:.0f}, papel {alvo:.0f}, foto {foto}")
        if luz_uf is None:
            return False
        # L8: a luz de um campo não entra no outro campo aceso ao lado: junto à borda que dá para o vizinho, por dentro,
        # fica a cor do papel (a foto do roxo mostrou a luz do Estado pintando o fim do CNPJ e a do CNPJ o começo do Estado).
        ref = magenta(papel(valor_tema))
        fim_cnpj = magenta_por_dentro(im, rr, luz_cnpj, luz_cnpj[2] - 12, luz_cnpj[2] - 4) - ref
        comeco_uf = magenta_por_dentro(im, rr, luz_uf, 4, 8) - ref
        res.conferir(T + "L8 a luz não entra no campo aceso ao lado",
                     fim_cnpj <= 6 and comeco_uf <= 6,
                     f"magenta por dentro: fim do CNPJ {fim_cnpj:.0f}, começo do Estado {comeco_uf:.0f}, foto {foto}")
        # L6: escolhe o Estado (a janelinha de cartões da T072) e a luz dele apaga.
        rr.clicar_em(luz_uf)
        t = esperar(rr, lambda t: "opcao_1" in u.geos(t))
        g = u.geos(t)
        if "opcao_1" not in g:
            res.conferir(T + "L6 a janelinha dos estados abre", False, f"foto {rr.foto('-sem-estados')}")
            return False
        # O vão ainda se abre: a opção só é clicada depois de parar no lugar.
        for _ in range(20):
            antes, g = g["opcao_1"], u.geos(rr.textos())
            if g.get("opcao_1") == antes:
                break
            time.sleep(0.15)
        rr.clicar_em(g["opcao_1"])
        t = esperar(rr, lambda t: "escolherOpcao" not in u.geos(t) and len(luzes(u.geos(t))) == 1)
        time.sleep(0.8)
        g = u.geos(rr.textos())
        ls = luzes(g)
        res.conferir(T + "L6 escolhido o Estado, só o CNPJ continua aceso",
                     len(ls) == 1 and perto(ls[0], g.get("campoCnpjLojaCaixa", (0, 0, 0, 0))),
                     f"luzes {ls}, foto {rr.foto('-estado-escolhido')}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        subprocess.run(["rm", "-rf", "--", pasta], check=False)


if __name__ == "__main__":
    main()
