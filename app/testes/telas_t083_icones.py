#!/usr/bin/env python3
"""T083 (0.9.20, achado técnico de 09/12): os ícones dos campos não podem aparecer por cima do cabeçalho.

No binário real (Qt/QML em Xvfb, desenho por processador, "software"), na ficha da peça "Pastilha de freio":
  1. Fotografa a faixa do cabeçalho com a ficha no topo.
  2. Rola a ficha (roda do mouse) em cinco passos: os campos de cima passam por baixo do cabeçalho.
  3. Fotografa a cada passo. A faixa do cabeçalho não pode mudar: o cabeçalho não rola. Nas fotos da t081_f5b,
     ícones dos campos (colar e copiar) apareciam desenhados ali, fora do lugar.
  4. Os ícones dos campos continuam à vista no lugar certo (a correção não pode sumir com eles).

    RUSTINHO_TELA=:97 python3 app/testes/telas_t083_icones.py [pasta para as fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_navegacao_casos as nav  # noqa: E402
import tela_virtual  # noqa: E402

TELA = nav.TELA
FAIXA = 100  # altura da faixa do cabeçalho medida (o cabeçalho da ficha vai até ~113 px)


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def faixa(caminho, largura):
    im = Image.open(caminho).convert("RGB")
    return im.crop((0, 0, min(largura, im.size[0]), FAIXA))


def mudados(a, b):
    """Pixels da faixa que mudaram de verdade (soma das diferenças dos canais acima de 60)."""
    pa, pb = a.load(), b.load()
    n = 0
    for y in range(a.size[1]):
        for x in range(a.size[0]):
            p, q = pa[x, y], pb[x, y]
            if abs(p[0] - q[0]) + abs(p[1] - q[1]) + abs(p[2] - q[2]) > 60:
                n += 1
    return n


def escuros_perto(caminho, x, y, raio=14):
    """Pixels escuros (traço de ícone) num quadrado em volta de (x, y)."""
    im = Image.open(caminho).convert("RGB")
    n = 0
    for yy in range(max(0, y - raio), min(im.size[1], y + raio)):
        for xx in range(max(0, x - raio), min(im.size[0], x + raio)):
            r, g, b = im.getpixel((xx, yy))
            if r + g + b < 330:
                n += 1
    return n


def roteiro(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t083-")
    try:
        nav.montar_loja(pasta)
        peca = nav.ler(pasta, "SELECT id FROM produto WHERE nome = 'Pastilha de freio'")[0][0]
        nav.por_fora(pasta, f"UPDATE produto SET marca = 'MARCA-T083', local = 'PRAT-T083' WHERE id = '{peca}';")
        r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "t083-1-ficha")
        try:
            r.entrar("Ana")
            ok("1. abriu a peça", r.esperar(lambda: r.tem("Pastilha de freio") and r.tem("MARCA-T083"), 15))
            # Em uma coluna há rolagem e cabe Copiar no campo Local (Campo.qml, 220 px).
            largura, altura = 900, 900
            xdo("search", "--onlyvisible", "--class", "rustinho", "windowsize", "%1", str(largura), str(altura))
            time.sleep(1.5)
            antes = r.foto("-topo")
            marca = [p for p in r.onde("MARCA-T083") if p[1] > FAIXA]
            ok("1. o campo da marca está à vista, abaixo do cabeçalho", bool(marca), antes)
            xdo("mousemove", "400", "500")
            pior = 0
            depois = antes
            for passo in range(1, 6):
                xdo("click", "5")
                time.sleep(1.2)
                depois = r.foto(f"-rolada{passo}")
                n = mudados(faixa(antes, largura), faixa(depois, largura))
                print(f"MEDIDA: passo {passo}, pixels mudados na faixa do cabeçalho = {n}", flush=True)
                pior = max(pior, n)
            ok("2. a ficha rolou (a marca subiu)",
               bool(marca) and all(p[1] < marca[0][1] - 40 for p in r.onde("MARCA-T083")), depois)
            ok(f"3. a faixa do cabeçalho não muda ao rolar (pior passo: {pior} pixels mudados)", pior == 0, depois)
            vistos = [p for p in r.onde("PRAT-T083") if FAIXA + 20 < p[1] < altura - 30]
            if vistos:
                x, y = vistos[0]
                # Medir no botão, sem contar a área preta fora da janela.
                linha = [escuros_perto(depois, xx, yy, 10) for xx, yy in r.onde("Copiar")
                         if x < xx < largura - 10 and abs(yy - y) <= 2]
                print(f"MEDIDA: traço escuro à direita do local = {max(linha) if linha else 0}", flush=True)
                ok("4. o ícone do campo do local continua desenhado", bool(linha) and max(linha) > 8, depois)
            else:
                ok("4. o campo do local ficou à vista depois de rolar", False, depois)
        finally:
            r.fechar()
        cenario_b(placar, fotos, pasta, peca)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def sobra_no_topo(caminho):
    """Pixels das 12 linhas de cima que destoam do fundo (linha 14, mesma coluna). Ali não há nada da ficha:
    o que destoar é ícone desenhado fora do lugar."""
    im = Image.open(caminho).convert("RGB")
    n = 0
    for x in range(0, min(1280, im.size[0])):
        r0, g0, b0 = im.getpixel((x, 14))
        for y in range(0, 12):
            r, g, b = im.getpixel((x, y))
            if abs(r - r0) + abs(g - g0) + abs(b - b0) > 60:
                n += 1
    return n


def escuros_na_area(caminho, x0, y0, x1, y1):
    im = Image.open(caminho).convert("RGB")
    n = 0
    for y in range(y0, y1):
        for x in range(x0, x1):
            r, g, b = im.getpixel((x, y))
            if r + g + b < 330:
                n += 1
    return n


def cenario_b(placar, fotos, pasta, peca):
    """B. O gatilho das fotos da t081_f5b: rascunho retomado com a janelinha "O cadastro mudou"; ao fechar, a ficha
    rola sozinha e os ícones das linhas que subiram (nome e código original) apareciam por cima do cabeçalho."""
    import telas_t081_escolha as esc
    ok = placar.ok
    nav.por_fora(pasta, f"UPDATE produto SET codigo_original = 'ORIG-1', local = 'PRAT-A', marca = 'MARCA-A' "
                        f"WHERE id = '{peca}';")
    r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "t083-2-anotar")
    try:
        r.entrar("Ana")
        ok("B. abriu a peça", r.esperar(lambda: r.tem("Pastilha de freio"), 15))
        time.sleep(1)
        ok("B. mudou o código original", esc.editar(r, "ORIG-1", "ORIG-RASC"))
        esc.guardado(placar, r, "B")
        ok("B. mudou o local", esc.editar(r, "PRAT-A", "PRAT-RASC"))
        esc.anotar(placar, r, "B")
    finally:
        r.fechar()
    esc.mudar_por_fora(pasta, peca, "ORIG-CAD", "PRAT-CAD", "MARCA-CAD")
    r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t083-2-retomar")
    try:
        r.entrar("Ana")
        ok("B. os Rascunhos mostram a peça", r.esperar(lambda: r.tem_igual("Continuar"), 10))
        r.clicar("Continuar")
        ok("B. abriu a janelinha 'O cadastro mudou'", r.esperar(lambda: r.tem_igual(esc.TITULO), 10), r.foto("-janelinha"))
        ok("B. escolheu o anotado no código original", esc.escolher(r, "Código original", "Usar o anotado"))
        ok("B. escolheu o de agora no local", esc.escolher(r, "Local", "Ficar com o de agora"))
        r.clicar("Continuar")
        ok("B. a janelinha fechou", r.esperar(lambda: not r.tem_igual(esc.TITULO), 6))
        time.sleep(1.5)

        def limpo(foto, quando):
            # O vão fica abaixo do olho (que vai até x≈711, y≈72) e à direita do subtítulo: só fundo.
            topo = sobra_no_topo(foto)
            vao = escuros_na_area(foto, 720, 72, 800, 110)
            print(f"MEDIDA: B {quando}, pixels fora do fundo no topo = {topo}; traço escuro no vão = {vao}", flush=True)
            ok(f"B. {quando}: nada desenhado nas 12 linhas de cima ({topo} pixels)", topo == 0, foto)
            ok(f"B. {quando}: nada desenhado no vão do cabeçalho ({vao} pixels)", vao == 0, foto)

        foto = r.foto("-fechou")
        limpo(foto, "ao fechar")
        # Na t081_f5b o fantasma apareceu com a ficha retomada e rolada: rola como o rolar_ate faz (roda do mouse).
        xdo("mousemove", "400", "500")
        for passo in range(1, 4):
            xdo("click", "5")
            time.sleep(1.2)
            foto = r.foto(f"-rolada{passo}")
            limpo(foto, f"rolada {passo}")
        vistos = [p for p in r.onde("PRAT-CAD") if FAIXA + 20 < p[1] < r.altura() - 30]
        if vistos:
            x, y = vistos[0]
            im = Image.open(foto).convert("RGB")
            linha = [escuros_perto(foto, xx, y, 10) for xx in range(x + 120, min(im.size[0] - 10, x + 330), 8)]
            ok("B. o ícone do campo do local continua desenhado", bool(linha) and max(linha) > 8, foto)
        else:
            ok("B. o campo do local está à vista depois de fechar", False, foto)
    finally:
        r.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(nav.PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({nav.PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t083-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    print("BINÁRIO:", nav.PROGRAMA, flush=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = nav.Placar()
    try:
        try:
            roteiro(placar, fotos)
        except Exception as e:
            placar.ok(f"o roteiro chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    print("fotos em", fotos)
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
