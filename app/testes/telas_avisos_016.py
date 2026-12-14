#!/usr/bin/env python3
"""016, item 4 (DONO-3; T050): o aviso curto com o cartão das notificações do Início. Primeiro os testes: rodados no
código de antes, reprovam (o aviso de hoje é a pílula de cor do tipo, sem título nem ícone).

Os avisos com o texto escolhido vêm do gancho de teste do Main.qml (--avisos-de-teste, só com --textos-da-tela): cada
Ctrl+Shift+F10 solta o grupo seguinte. As medidas vêm das linhas do despejo (T2-16): AVISO:, ACESSIVEL:aviso:, COR:,
TEXTO: e ICONE: dos itens com nome do cartão (cartaoDoAviso, tituloDoAviso, textoDoAviso e iconeDoAviso).

  T-40  ok, erro e info, em 1366×768 e 340×480: o cartão com o degradê rosa (#F6C2DC, #F8CDD7, #FCDAC5) e a borda
        #B43C8A; o título ("Pronto", "Atenção", "Para saber") em #1F1423 e o texto em #2C1E31; o ícone de 18 px no canto
        de cima à direita ("check", o triângulo alerta-preto.png e o "info" novo); a largura (a do texto, até a janela
        menos 80 px; na janela estreita, a largura toda menos 24 px); no alto, sem cobrir o cabeçalho (a seta de
        retorno desce para baixo do cartão).
  T-43  Accessible.role = AlertMessage e o nome "<título>: <texto>" (linha ACESSIVEL:).
  T-45  Os R$ do aviso com o olho fechado saem "R$ •••", e com o olho aberto, o valor (num lugar só, o avisar());
        o "Copiado: <texto>" não existe mais no Campo.qml (estático: a cópia pela tela fica para a T051).
  T-46  Um erro com "<b>x</b> & <i>" aparece literal, e o texto é PlainText.
  T-48  Nos três temas: título e texto ≥ 4,5:1 sobre cada parada do degradê; o maior entre (borda × fundo do tema) e
        (preenchimento × fundo do tema) ≥ 3:1; as cores do cartão não mudam com o tema; a entrada sem deslizar (o y do
        cartão não muda durante a entrada).
  T-50  A chamada na forma errada: "Não deu para fazer isto agora. Nada foi feito." na tela, e o nome do comando só no
        registro.
  T-51  Um erro de 6 linhas em 340×480: o texto em até 4 linhas, cortado ("…"), o nome acessível com o texto inteiro,
        e o cartão com no máximo 1/3 da altura da janela.

    RUSTINHO_TELA=:88 python3 app/testes/telas_avisos_016.py [pasta das fotos]
"""
import base64
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
from telas_navegacao_casos import PROGRAMA, TELA, Placar, montar_loja, xdo  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
TEMA = os.path.join(RAIZ, "app", "base", "Tema.qml")
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]

DEGRADE = ["#f6c2dc", "#f8cdd7", "#fcdac5"]
BORDA = "#b43c8a"
COR_TITULO = "#1f1423"
COR_TEXTO = "#2c1e31"
TIPOS = [
    # tipo, texto, título, ícone (pedaço do nome ou da fonte)
    ("ok", "Configurações salvas.", "Pronto", "check"),
    ("erro", "Não deu para salvar a peça.", "Atenção", "alerta-preto.png"),
    ("info", "Notas fiscais chega na etapa 5.", "Para saber", "info"),
]
LITERAL = "<b>x</b> & <i>"
FORMA_ERRADA = "comando_de_teste_forma"
TEXTO_FORMA_ERRADA = "Não deu para fazer isto agora. Nada foi feito."
SEIS_LINHAS = ("Não deu para gravar a nota agora porque a pasta escolhida não aceita arquivos novos neste momento. "
               "Confira se o disco tem espaço livre, se a pasta ainda existe e se o computador deixa o Rustinho "
               "escrever nela. Depois tente de novo pelo mesmo botão, e se continuar, avise o suporte da loja para "
               "olhar com calma o que está acontecendo com essa pasta e com o disco do computador da loja.")
TEMAS = ("cinza", "amoled", "roxo")
# T-44 na tela (revisão 24, nota A5): o erro à vista e o Esc.
ERRO_ESC = "Não deu para salvar a peça agora."

# Os grupos soltos, em ordem, por Ctrl+Shift+F10 (o mesmo roteiro em cada tamanho; o índice é o do grupo).
GRUPOS = (
    [[[texto, tipo]] for tipo, texto, _, _ in TIPOS]
    + [[[LITERAL, "erro"]]]
    + [[["1", "olho"], ["Pago R$ 12,34.", "ok"]]]
    + [[["0", "olho"], ["Pago R$ 56,78.", "ok"]]]
    + [[["1", "olho"]]]
    + [[[FORMA_ERRADA, "forma_errada"]]]
    + [[[SEIS_LINHAS, "erro"]]]
    + [[[t, "tema"], ["Configurações salvas.", "ok"]] for t in TEMAS]
    + [[["cinza", "tema"]]]
    + [[[ERRO_ESC, "erro"]]]
)


def esperar(condicao, segundos=8):
    fim = time.time() + segundos
    while time.time() < fim:
        v = condicao()
        if v:
            return v
        time.sleep(0.2)
    return None


def linha(t, prefixo):
    return [tx[len(prefixo):] for _, _, tx in t if tx.startswith(prefixo)]


def aviso(t):
    """(x, y, w, h, ativo, tipo, opacidade) da linha AVISO:, ou None."""
    v = linha(t, "AVISO:")
    if not v:
        return None
    caixa, ativo, tipo, op = v[-1].split("|")
    x, y, w, h = (int(n) for n in caixa.split(","))
    return x, y, w, h, ativo == "1", tipo, float(op)


def geo(t, nome):
    v = linha(t, f"GEO:{nome}:")
    return tuple(int(n) for n in v[-1].split(",")) if v else None


def cor(t, nome):
    """{'cor', 'borda', 'largura', 'degrade'} da linha COR:nome:, ou None."""
    v = linha(t, f"COR:{nome}:")
    if not v:
        return None
    c, b, lb, g = v[-1].split("|", 3)
    return {"cor": norm(c), "borda": norm(b), "largura": float(lb or 0), "degrade": [norm(x) for x in g.split(",") if x]}


def texto_info(t, nome):
    v = linha(t, f"TEXTO:{nome}:")
    if not v:
        return None
    n, cortado, formato, maximo = v[-1].split("|")
    return int(n), cortado == "1", int(formato), int(maximo)


def icone(t, nome):
    v = linha(t, f"ICONE:{nome}:")
    if not v:
        return None
    qual, c, w, h = v[-1].rsplit("|", 3)
    return qual, norm(c), int(w), int(h)


def acessivel(t):
    v = linha(t, "ACESSIVEL:aviso:")
    papel = linha(t, "TESTE_PAPEL_ALERTA:")
    if not v:
        return None, None, papel[-1] if papel else None
    r, nome = v[-1].split("|", 1)
    return r, nome, papel[-1] if papel else None


def texto_no(t, caixa):
    """Os textos (não instrumentação) cujo centro cai dentro da caixa."""
    if not caixa:
        return []
    x, y, w, h = caixa
    return [tx for cx, cy, tx in t if x <= cx <= x + w and y <= cy <= y + h and not re.match(r"^[A-Z_]+:", tx)]


def norm(c):
    c = (c or "").strip().lower()
    if re.fullmatch(r"#[0-9a-f]{8}", c):  # #aarrggbb do Qt
        return "#" + c[3:] if c[1:3] == "ff" else c
    return c


def lum(c):
    c = norm(c)
    r, g, b = (int(c[i:i + 2], 16) / 255 for i in (1, 3, 5))

    def f(v):
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)


def contraste(a, b):
    la, lb = lum(a), lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def fundo_do_tema(nome):
    """O Tema.fundo de cada tema, lido do Tema.qml (roxo ? a : escuro ? b : c)."""
    m = re.search(r'readonly property color fundo:\s*roxo \? "(#\w+)" : escuro \? "(#\w+)" : "(#\w+)"',
                  open(TEMA, encoding="utf-8").read())
    if not m:
        raise RuntimeError("INSTRUMENTAÇÃO: não achei o Tema.fundo")
    return norm({"roxo": m.group(1), "amoled": m.group(2), "cinza": m.group(3)}[nome])


def redimensionar(r, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    xdo("mousemove", str(largura - 5), str(altura - 5))
    time.sleep(1.5)


def soltar(r):
    xdo("key", "ctrl+shift+F10")
    time.sleep(0.25)


def fechar_aviso(r):
    """Fecha o aviso à vista com um toque (vale nas duas opções da Decisão 4a) e espera ele sair."""
    t = r.textos()
    a = aviso(t)
    if a and a[4]:
        r.clicar_em(a[0] + a[2] // 2, a[1] + a[3] // 2)
        esperar(lambda: not (aviso(r.textos()) or (0, 0, 0, 0, False))[4], 4)
        time.sleep(0.4)


def mostrar(r, placar, rotulo):
    """Solta o grupo seguinte e devolve o despejo com o aviso à vista (ou o último despejo)."""
    soltar(r)
    t = esperar(lambda: (lambda tt: tt if (aviso(tt) or (0,) * 7)[4] and aviso(tt)[6] >= 0.99 else None)(r.textos()),
                3)
    return t or r.textos()


def linha_so(placar, rotulo, t, texto, foto):
    """T-49: na janela larga, o texto curto cabe numa linha só (o cartão não fica estreito demais e quebra
    "Configurações / salvas."; t051a, 11/12/2026)."""
    ti = texto_info(t, "textoDoAviso")
    placar.ok(f"T-49 {rotulo}: \"{texto}\" numa linha só (TEXTO:textoDoAviso linhas={ti and ti[0]})",
              ti is not None and ti[0] == 1, foto)


def medir_cartao(placar, rotulo, t, largura, altura, tipo, texto, titulo, nome_icone, foto):
    ok = placar.ok
    a = aviso(t)
    if not ok(f"{rotulo}: o aviso está à vista (AVISO: ativo)", a and a[4], foto):
        return
    x, y, w, h = a[:4]
    cartao = cor(t, "cartaoDoAviso")
    ok(f"T-40 {rotulo}: o cartão com o degradê rosa {DEGRADE} (COR:cartaoDoAviso={cartao and cartao['degrade']})",
       cartao and cartao["degrade"] == DEGRADE, foto)
    ok(f"T-40 {rotulo}: a borda {BORDA} com pelo menos 1 px ({cartao and (cartao['borda'], cartao['largura'])})",
       cartao and cartao["borda"] == BORDA and cartao["largura"] >= 1, foto)
    ct, cx = cor(t, "tituloDoAviso"), cor(t, "textoDoAviso")
    ok(f"T-40 {rotulo}: o título em {COR_TITULO} e o texto em {COR_TEXTO} ({ct and ct['cor']}, {cx and cx['cor']})",
       ct and cx and ct["cor"] == COR_TITULO and cx["cor"] == COR_TEXTO, foto)
    gt = geo(t, "tituloDoAviso")
    ok(f"T-40 {rotulo}: o título \"{titulo}\" no cartão ({texto_no(t, gt)})", gt and titulo in texto_no(t, gt), foto)
    gx = geo(t, "textoDoAviso")
    ok(f"T-40 {rotulo}: o texto no cartão", gx and any(texto[:30] in s for s in texto_no(t, gx)), foto)
    ic, gi = icone(t, "iconeDoAviso"), geo(t, "iconeDoAviso")
    ok(f"T-40 {rotulo}: o ícone \"{nome_icone}\" ({ic and ic[0]})", ic and nome_icone in ic[0], foto)
    ok(f"T-40 {rotulo}: o ícone com 18 px ({ic and ic[2:]})", ic and ic[2] == 18 and 16 <= ic[3] <= 18, foto)
    if gi:
        ix, iy, iw, ih = gi
        ok(f"T-40 {rotulo}: o ícone no canto de cima à direita (ícone {gi}, cartão {(x, y, w, h)})",
           ix + iw <= x + w and ix + iw >= x + w - 40 and iy >= y and iy + ih <= y + h / 2 + 9, foto)
    else:
        ok(f"T-40 {rotulo}: o ícone no canto de cima à direita (GEO:iconeDoAviso)", False, foto)
    if largura < 760:
        ok(f"T-40 {rotulo}: na janela estreita, a largura toda menos 24 px (w={w}, janela {largura})",
           abs(w - (largura - 24)) <= 1, foto)
    else:
        ok(f"T-40 {rotulo}: a largura até a janela menos 80 px (w={w} ≤ {largura - 80})", w <= largura - 80, foto)
        linha_so(placar, rotulo, t, texto, foto)
    seta = geo(t, "setaDeRetorno")
    ok(f"T-40 {rotulo}: no alto (y={y} < 40) e sem cobrir a seta (seta {seta}, o cartão termina em {y + h})",
       y < 40 and seta and seta[1] >= y + h, foto)
    r_, nome, papel = acessivel(t)
    ok(f"T-43 {rotulo}: o papel AlertMessage ({r_} × {papel})", r_ is not None and r_ == papel, foto)
    ok(f"T-43 {rotulo}: o nome acessível \"{titulo}: {texto[:24]}…\" ({nome!r:.80})",
       nome is not None and nome == f"{titulo}: {texto}", foto)


def cenario(placar, fotos, pasta, largura, altura):
    rotulo0 = f"{largura}×{altura}"
    os.environ["RUSTINHO_ARGS_TESTE"] = "--avisos-de-teste=" + base64.b64encode(
        json.dumps(GRUPOS, ensure_ascii=True).encode()).decode()
    r = placar.abrir(pasta, "TelaPecas", {}, fotos, f"avisos-{largura}")
    try:
        r.entrar("Ana")
        if not placar.ok(f"{rotulo0}: abriu Peças por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        redimensionar(r, largura, altura)
        # T-40 e T-43: os três tipos.
        for tipo, texto, titulo, nome_icone in TIPOS:
            rotulo = f"{rotulo0} {tipo}"
            t = mostrar(r, placar, rotulo)
            medir_cartao(placar, rotulo, t, largura, altura, tipo, texto, titulo, nome_icone, r.foto(f"-{tipo}"))
            fechar_aviso(r)
        # T-46: o texto literal.
        t = mostrar(r, placar, "T-46")
        foto = r.foto("-literal")
        placar.ok(f"T-46 {rotulo0}: \"{LITERAL}\" aparece literal", any(LITERAL in tx for _, _, tx in t), foto)
        ti = texto_info(t, "textoDoAviso")
        placar.ok(f"T-46 {rotulo0}: o texto do aviso é PlainText (TEXTO:textoDoAviso formato={ti and ti[2]})",
                  ti is not None and ti[2] == 0, foto)
        fechar_aviso(r)
        # T-45: o olho.
        t = mostrar(r, placar, "T-45 fechado")
        foto = r.foto("-olho-fechado")
        placar.ok(f"T-45 {rotulo0}: com o olho fechado, \"Pago R$ •••.\"",
                  # Revisão 35, achado 6: o valor sem o "R$ " também vaza ("12,34"); as linhas de medida (GEO:, TOQUE:,
                  # RET:) ficam de fora, porque a GEO:nomePeca:152,712,343,32 também tem "12,34" (t051a).
                  any("Pago R$ •••." in tx for _, _, tx in t)
                  and not any("12,34" in tx for _, _, tx in t if not tx.startswith(("GEO:", "TOQUE:", "RET:"))),
                  foto)
        linha_so(placar, f"{rotulo0} olho fechado", t, "Pago R$ •••.", foto)
        fechar_aviso(r)
        t = mostrar(r, placar, "T-45 aberto")
        foto = r.foto("-olho-aberto")
        placar.ok(f"T-45 {rotulo0}: com o olho aberto, \"Pago R$ 56,78.\"",
                  any("Pago R$ 56,78." in tx for _, _, tx in t), foto)
        linha_so(placar, f"{rotulo0} olho aberto", t, "Pago R$ 56,78.", foto)
        fechar_aviso(r)
        soltar(r)  # o olho fechado de novo
        # T-50: a forma errada.
        t = mostrar(r, placar, "T-50")
        foto = r.foto("-forma-errada")
        placar.ok(f"T-50 {rotulo0}: \"{TEXTO_FORMA_ERRADA}\" na tela",
                  any(tx == TEXTO_FORMA_ERRADA for _, _, tx in t), foto)
        placar.ok(f"T-50 {rotulo0}: o nome do comando não aparece na tela",
                  not any(FORMA_ERRADA in tx for _, _, tx in t), foto)
        with open(r.saida, errors="replace") as fh:
            registro = [ln for ln in fh if FORMA_ERRADA in ln and not ln.startswith(("TEXTOS", "0\t", "-"))
                        and "\t" not in ln]
        placar.ok(f"T-50 {rotulo0}: o nome do comando vai ao registro técnico", bool(registro), r.saida)
        fechar_aviso(r)
        # T-51: seis linhas (só na janela estreita, onde o texto passa de 4 linhas).
        t = mostrar(r, placar, "T-51")
        foto = r.foto("-seis-linhas")
        if largura < 760:
            a = aviso(t)
            ti = texto_info(t, "textoDoAviso")
            placar.ok(f"T-51 {rotulo0}: o texto em até 4 linhas, cortado com \"…\" (TEXTO:textoDoAviso {ti})",
                      ti is not None and ti[0] <= 4 and ti[1] and ti[3] == 4, foto)
            r_, nome, _ = acessivel(t)
            placar.ok(f"T-51 {rotulo0}: o nome acessível traz o texto inteiro",
                      nome is not None and SEIS_LINHAS in nome, foto)
            placar.ok(f"T-51 {rotulo0}: o cartão com no máximo 1/3 da altura (h={a and a[3]} ≤ {altura / 3:.0f})",
                      a and a[3] <= altura / 3, foto)
        else:
            placar.nao_se_aplica(f"T-51 {rotulo0}", "o texto de 6 linhas é medido na janela estreita (340×480)")
        fechar_aviso(r)
        # T-48: as cores fixas nos três temas, o contraste e a entrada sem deslizar.
        vistos = {}
        for tema in TEMAS:
            soltar(r)
            ys = []
            for _ in range(4):
                tt = r.textos()
                a = aviso(tt)
                if a and a[4]:
                    ys.append(a[1])
            t = esperar(lambda: (lambda tt: tt if (aviso(tt) or (0,) * 7)[4] else None)(r.textos()), 3) or r.textos()
            foto = r.foto(f"-tema-{tema}")
            fundo = linha(t, "TESTE_FUNDO:")
            placar.ok(f"T-48 {rotulo0} {tema}: o tema trocou (TESTE_FUNDO {fundo[-1] if fundo else None})",
                      fundo and fundo[-1].endswith("|" + tema), foto)
            placar.ok(f"T-48 {rotulo0} {tema}: a entrada sem deslizar (y durante a entrada: {ys})",
                      len(ys) >= 2 and len(set(ys)) <= 1, foto)
            vistos[tema] = (cor(t, "cartaoDoAviso"), cor(t, "tituloDoAviso"), cor(t, "textoDoAviso"))
            cartao, ct, cx = vistos[tema]
            if not placar.ok(f"T-48 {rotulo0} {tema}: as cores do cartão no despejo", cartao and ct and cx, foto):
                fechar_aviso(r)
                continue
            fb = fundo_do_tema(tema)
            for nome_c, c in (("título", ct["cor"]), ("texto", cx["cor"])):
                pior = min(contraste(c, p) for p in cartao["degrade"] or [cartao["cor"]])
                placar.ok(f"T-48 {rotulo0} {tema}: o {nome_c} {pior:.2f}:1 sobre o cartão (≥ 4,5)", pior >= 4.5, foto)
            cb = contraste(cartao["borda"], fb)
            cp = min(contraste(p, fb) for p in cartao["degrade"] or [cartao["cor"]])
            placar.ok(f"T-48 {rotulo0} {tema}: o maior entre borda {cb:.2f}:1 e preenchimento {cp:.2f}:1 sobre o "
                      f"fundo {fb} (≥ 3)", max(cb, cp) >= 3, foto)
            fechar_aviso(r)
        soltar(r)  # de volta ao cinza
        valores = {json.dumps(v, sort_keys=True) for v in vistos.values() if all(v)}
        placar.ok(f"T-48 {rotulo0}: as cores do cartão iguais nos três temas ({len(valores)} combinação(ões))",
                  len(valores) == 1 and len(vistos) == 3, r.saida)
        # T-44 na tela (revisão 24, nota A5): com o erro à vista, o Esc volta a tela, como a seta, e o erro vai junto
        # (ele é da tela que saiu). O Esc não fecha só o aviso.
        pilha0 = r.pilha() or 0
        t = mostrar(r, placar, "T-44")
        foto = r.foto("-esc-antes")
        a = aviso(t)
        placar.ok(f"T-44 {rotulo0}: o erro à vista em Peças antes do Esc (pilha {pilha0}, AVISO {a})",
                  a and a[4] and a[5] == "erro" and pilha0 >= 2, foto)
        time.sleep(0.4)
        xdo("key", "Escape")
        voltou = esperar(lambda: (r.pilha() or 99) < pilha0, 6)
        time.sleep(0.4)
        t = r.textos()
        foto = r.foto("-esc-depois")
        placar.ok(f"T-44 {rotulo0}: o Esc voltou a tela (pilha {r.pilha()}, antes {pilha0})", bool(voltou), foto)
        a = aviso(t)
        fechado = linha(t, "TESTE_AVISO_FECHADO:")
        placar.ok(f"T-44 {rotulo0}: o erro saiu junto com a tela (AVISO {a}, fechado por {fechado[-1:]})",
                  not (a and a[4]) and fechado[-1:] == ["tela"], foto)
    finally:
        r.fechar()


def estatico():
    """T-45 (a parte do código): o Campo.qml não diz mais o que foi copiado."""
    texto = open(os.path.join(QML, "Campo.qml"), encoding="utf-8").read()
    return '"Copiado: "' not in texto


def main():
    placar = Placar()
    placar.ok("T-45: o Campo.qml diz só \"Copiado.\" (sem o texto copiado)", estatico())
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-avisos-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1440x1000x24"], stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-avisos-")
    try:
        montar_loja(pasta)
        for largura, altura in ((1366, 768), (340, 480)):
            try:
                cenario(placar, fotos, pasta, largura, altura)
            except Exception as e:
                placar.ok(f"{largura}×{altura} chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
