#!/usr/bin/env python3
"""Temas no Rustinho real. A1 troca e reabre, A3 amostra cores,
A10 mede as pílulas do Início nas quatro larguras, VOLTA visita as telas e A12 verifica erros QML.
RUSTINHO_TEMA_MODO=capturas mantém a captura comparativa A4.
"""

import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _aux_nucleo  # noqa: E402
import telas_d09 as base  # noqa: E402  (importar já deixa o ambiente neutro)
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":91")
TELA = base.TELA
base.PROGRAMA = os.environ.get("RUSTINHO_PROGRAMA", base.PROGRAMA)
PROGRAMA = base.PROGRAMA
TEMA_QML = os.path.join(base.RAIZ, "app", "base", "Tema.qml")
TOLERANCIA = 12


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def por_fora(pasta, sql):
    """Muda o banco por fora (como um banco antigo), pelo núcleo."""
    _aux_nucleo.executar("estavel", "executar_por_fora", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, raiz=base.RAIZ)


def config(pasta, chave):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        r = c.execute("SELECT valor FROM config WHERE chave = ?", (chave,)).fetchone()
        return r[0] if r else None
    finally:
        c.close()


def gravar_tema(pasta, chave, valor):
    """Deixa a loja num tema antes de abrir: `tela_tema` (0.9.18) ou o
    `tela_escura` antigo; valor None apaga as duas chaves."""
    sql = "DELETE FROM config WHERE chave IN ('tela_tema', 'tela_escura');"
    if valor is not None:
        sql += f"INSERT INTO config (chave, valor) VALUES ('{chave}', '{valor}');"
    por_fora(pasta, sql)


MODOS = ("dely", "dely_noite", "cerejeira", "cerejeira_noite")
OPCOES = dict(zip(MODOS, ("Dely", "Dely noite", "Cerejeira", "Cerejeira noite")))


def cores_da_paleta(tema):
    caminho = os.path.join(os.path.dirname(TEMA_QML), "Paleta019.qml")
    with open(caminho, encoding="utf-8") as f:
        texto = f.read()
    nome = re.escape(tema.replace("_", "-"))
    bloco = re.search(r'^\s*"?' + nome + r'"?: \{([^}]+)\}', texto, re.M)
    return dict(re.findall(r'(\w+): "(#[0-9a-fA-F]{6})"', bloco[1]))


def cores_do_olho(tema):
    """As cores do olho (024, 01 §2.5), do Paleta019: {"fechado": {alto, meio, baixo, desenho...}, "aberto": {...}}."""
    with open(os.path.join(os.path.dirname(TEMA_QML), "Paleta019.qml"), encoding="utf-8") as f:
        texto = f.read()
    texto = texto[texto.index("readonly property var olhos:"):]
    texto = texto[texto.index(tema.split("_")[0] + ": {"):]
    return {estado: dict(re.findall(r'(\w+): "(#[0-9a-fA-F]{6})"', re.search(estado + r": \{([^}]+)\}", texto)[1]))
            for estado in ("fechado", "aberto")}


def cores_do_tema(tema):
    with open(TEMA_QML, encoding="utf-8") as f:
        exprs = dict(re.findall(r"readonly property color (\w+): ([^\n/]+)", f.read()))
    noite = tema.endswith("_noite")
    familia = tema.split("_")[0]
    bases = {"paleta": cores_da_paleta(tema), "paletaDiurna": cores_da_paleta(familia),
             "paletaNoturna": cores_da_paleta(familia + "_noite")}

    def cor(expr):
        expr = expr.strip()
        if expr.startswith('"#'):
            return expr.strip('"').upper()
        if expr.startswith("escuro ? "):
            a, b = expr[len("escuro ? "):].split(" : ", 1)
            return cor(a if noite else b)
        if expr in exprs:
            return cor(exprs[expr])
        m = re.fullmatch(r"(paleta\w*)\.(\w+)", expr)
        if m:
            return bases[m[1]][m[2]]
        raise ValueError(expr)

    resultado = {}
    for nome in exprs:
        try:
            resultado[nome] = cor(nome)
        except ValueError:
            pass
    return resultado


def tokens_do_roxo():
    return cores_do_tema("cerejeira")


def rgb(h):
    h = h.lstrip("#")
    return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))


def media(foto, x, y, r=2):
    from PIL import Image
    img = Image.open(foto).convert("RGB")
    px = [img.getpixel((i, j)) for i in range(x - r, x + r + 1) for j in range(y - r, y + r + 1)]
    return tuple(round(sum(p[k] for p in px) / len(px)) for k in range(3))


def hx(c):
    return "#%02X%02X%02X" % tuple(c)


def perto(medida, alvo, tol=TOLERANCIA):
    return all(abs(a - b) <= tol for a, b in zip(medida, rgb(alvo)))


def no_degrade(medida, a, b, tol=TOLERANCIA):
    """A cor medida está entre as duas pontas do degradê (024: a pílula de destaque do Início)?"""
    a, b = rgb(a), rgb(b)
    v = [q - p for p, q in zip(a, b)]
    parte = sum((m - p) * d for m, p, d in zip(medida, a, v)) / max(1, sum(d * d for d in v))
    parte = min(1, max(0, parte))
    return all(abs(m - (p + d * parte)) <= tol for m, p, d in zip(medida, a, v))


# ---- O programa numa tela virtual ----

def janela_do_rustinho():
    """(x, y, largura, altura) da janela do Rustinho na tela virtual."""
    for busca in (["--class", "rustinho"], ["--name", "Rustinho"]):
        s = subprocess.run(["xdotool", "search", "--onlyvisible", *busca],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        for j in s.stdout.split():
            g = subprocess.run(["xdotool", "getwindowgeometry", "--shell", j],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            d = dict(x.split("=", 1) for x in g.stdout.split() if "=" in x)
            if int(d.get("WIDTH", 0)) > 200:
                return int(d["X"]), int(d["Y"]), int(d["WIDTH"]), int(d["HEIGHT"])
    return 0, 0, 1280, 760


class Rustinho(base.Rustinho):
    """O Rustinho aberto numa tela, conferindo o ambiente antes de tocar nele."""

    def __init__(self, pasta, tela, props, fotos, nome):
        super().__init__(pasta, tela, props, fotos, nome)
        self.conferir_ambiente()

    def conferir_ambiente(self):
        """Antes de qualquer clique ou tecla: o processo está na tela virtual
        (DISPLAY certo) e sem Wayland, senão a janela iria para a área de
        trabalho de verdade."""
        # Logo depois do fork o processo ainda é uma cópia do Python: espera o
        # programa de verdade (a linha de comando dele) antes de ler. N05
        # (dev.3.3): logo depois do exec (ou com o processo já terminando), o
        # /proc/<pid>/environ pode vir VAZIO; vazio não é "ambiente errado", é
        # "ainda não deu para ler": lê de novo. Um ambiente lido e errado
        # continua parando o roteiro antes de tocar no programa.
        for _ in range(100):
            if self.p.poll() is not None:
                raise RuntimeError(f"o Rustinho fechou antes de abrir a janela (código {self.p.returncode})")
            try:
                with open(f"/proc/{self.p.pid}/cmdline", "rb") as f:
                    carregado = f.read().split(b"\0")[0] == PROGRAMA.encode()
                if carregado:
                    with open(f"/proc/{self.p.pid}/environ", "rb") as f:
                        amb = dict(x.split(b"=", 1) for x in f.read().split(b"\0") if b"=" in x)
                    if amb:
                        break
            except (FileNotFoundError, ProcessLookupError):
                pass
            time.sleep(0.05)
        else:
            self.p.kill()
            raise RuntimeError("o Rustinho não abriu (o ambiente dele não pôde ser lido)")
        tela = amb.get(b"DISPLAY", b"").decode()
        if tela != TELA or b"WAYLAND_DISPLAY" in amb or amb.get(b"QT_QPA_PLATFORM") != b"xcb":
            self.p.kill()
            raise RuntimeError(f"ambiente errado no Rustinho (DISPLAY={tela!r}, "
                               f"WAYLAND_DISPLAY={'sim' if b'WAYLAND_DISPLAY' in amb else 'não'}): parei antes de tocar nele")
        with open(self.saida + ".ambiente", "w") as f:
            f.write(f"pid={self.p.pid} DISPLAY={tela} WAYLAND_DISPLAY={'presente' if b'WAYLAND_DISPLAY' in amb else 'ausente'} "
                    f"QT_QPA_PLATFORM={amb.get(b'QT_QPA_PLATFORM', b'').decode()}\n")

    def entrar(self, usuario):
        """Entra e confere que saiu da tela de entrada (com a máquina ocupada,
        o primeiro clique às vezes chega antes da tela estar pronta)."""
        super().entrar(usuario)
        for _ in range(3):
            if not any(base.simples(t) == "quem esta usando?" for _, _, t in self.textos()):
                return
            if self.clicar(usuario):
                time.sleep(1)
                xdo("type", "--delay", "80", base.SENHA[usuario])
                xdo("key", "Return")
                time.sleep(4)
        raise RuntimeError(f"não consegui entrar como {usuario} (veja {self.saida})")

    def foto_janela(self, sufixo=""):
        """Foto só da janela (sem o resto da tela virtual)."""
        xdo("mousemove", "5", "995")   # o mouse fora da janela: nada "com o mouse em cima"
        time.sleep(0.2)
        inteira = self.foto(sufixo + "-tela")
        x, y, w, h = janela_do_rustinho()
        from PIL import Image
        caminho = os.path.join(self.fotos, self.nome + sufixo + ".png")
        Image.open(inteira).crop((x, y, x + w, y + h)).save(caminho)
        os.remove(inteira)
        return caminho

    def posicao(self, texto):
        for x, y, t in self.textos():
            if base.simples(t) == base.simples(texto):
                return x, y
        return None

    def redimensionar(self, largura, altura):
        for busca in (["--class", "rustinho"], ["--name", "Rustinho"]):
            s = subprocess.run(["xdotool", "search", "--onlyvisible", *busca],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
            for j in s.stdout.split():
                g = subprocess.run(["xdotool", "getwindowgeometry", "--shell", j],
                                   env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
                if "WIDTH=" in g.stdout and int(re.search(r"WIDTH=(\d+)", g.stdout).group(1)) > 200:
                    xdo("windowsize", j, str(largura), str(altura))
                    fim = time.monotonic() + 3.0
                    while time.monotonic() < fim:
                        time.sleep(0.08)
                        g2 = subprocess.run(["xdotool", "getwindowgeometry", "--shell", j],
                                            env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
                        d2 = dict(x.split("=", 1) for x in g2.stdout.split() if "=" in x)
                        if int(d2.get("WIDTH", 0)) == largura and int(d2.get("HEIGHT", 0)) == altura:
                            break
                    time.sleep(0.35)
                    return
        raise RuntimeError("não achei a janela do Rustinho para mudar o tamanho")


def erros_de_script(caminho):
    with open(caminho, encoding="utf-8", errors="replace") as f:
        return [l.strip() for l in f if "TypeError" in l or "ReferenceError" in l]


# ---- Telas fotografadas (A4) ----

TELAS_A4 = [
    # (nome, tela, propriedades)
    ("inicio", "Nenhuma", {}),
    ("pecas", "TelaPecas", {}),
    ("configuracoes-caixas", "TelaConfiguracoes", {"secao": "caixas"}),
    ("financeiro-pagar", "TelaFinanceiro", {"secao": "pagar"}),
    ("receber", "TelaReceber", {}),
    ("clientes", "TelaPessoas", {"papel": "cliente"}),
    # Mudança prevista (V-6): os rankings passam a alternar também no cinza e no AMOLED.
    ("painel-resumo", "TelaPainel", {"secao": "resumo"}),
    ("painel-pecas", "TelaPainel", {"secao": "pecas"}),
]

TEMA_NO_BANCO = {modo: ("tela_tema", modo) for modo in MODOS}
# A4 também captura a versão anterior.
TEMA_NO_BANCO.update({"cinza": ("tela_escura", None), "amoled": ("tela_escura", "1"),
                      "roxo": ("tela_tema", "roxo")})


def modo_capturas(fotos, modelo):
    prefixo = os.environ.get("RUSTINHO_TEMA_PREFIXO", "captura")
    temas = os.environ.get("RUSTINHO_TEMAS", ",".join(MODOS)).split(",")
    # RUSTINHO_TEMA_TELAS=painel-pecas,inicio: só essas.
    so = [t for t in os.environ.get("RUSTINHO_TEMA_TELAS", "").split(",") if t]
    erros = []
    for tema in temas:
        for nome, tela, props in TELAS_A4:
            if so and nome not in so:
                continue
            pasta = tempfile.mkdtemp(prefix="rustinho-loja-tema-")
            shutil.rmtree(pasta)
            shutil.copytree(modelo, pasta)
            chave, valor = TEMA_NO_BANCO[tema]
            gravar_tema(pasta, chave, valor)
            r = Rustinho(pasta, tela, props, fotos, f"{prefixo}-{tema}-{nome}")
            try:
                r.entrar("Ana")
                time.sleep(1.5)
                print("foto:", r.foto_janela())
            finally:
                r.fechar()
                shutil.rmtree(pasta, ignore_errors=True)
            erros += erros_de_script(r.saida)
    print(f"{len(erros)} TypeError/ReferenceError nos registros")
    for e in erros:
        print("   ", e)
    return not erros


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-tema-")
    os.makedirs(fotos, exist_ok=True)
    modelo = tempfile.mkdtemp(prefix="rustinho-loja-tema-modelo-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        if xvfb.poll() is not None:
            sys.exit(f"o Xvfb não abriu na tela {TELA} (ocupada?)")
        base.montar_loja(modelo)
        if os.environ.get("RUSTINHO_TEMA_MODO") == "capturas":
            ok = modo_capturas(fotos, modelo)
        else:
            ok = testar(fotos, modelo)
    finally:
        xvfb.terminate()
        xvfb.wait(10)
        shutil.rmtree(modelo, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if ok else 1)


# ---- Os testes ----

class Resultado:
    def __init__(self):
        self.ok = 0
        self.falhas = []
        self.logs = []

    def conferir(self, nome, certo, detalhe=""):
        print(("✔ " if certo else "✘ ") + nome + (f" ({detalhe})" if detalhe else ""))
        if certo:
            self.ok += 1
        else:
            self.falhas.append(nome + (f" ({detalhe})" if detalhe else ""))
        return certo


def nova_loja(modelo, tema=None):
    """Cópia da loja de teste; tema: None (nada gravado), "escura1" (banco
    antigo com tela_escura = "1") ou o nome do tema em tela_tema."""
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-tema-")
    shutil.rmtree(pasta)
    shutil.copytree(modelo, pasta)
    if tema == "escura1":
        gravar_tema(pasta, "tela_escura", "1")
    elif tema:
        gravar_tema(pasta, "tela_tema", tema)
    else:
        gravar_tema(pasta, "tela_tema", None)
    return pasta


def abrir(res, pasta, tela, props, fotos, nome):
    r = Rustinho(pasta, tela, props, fotos, nome)
    res.logs.append(r.saida)
    r.entrar("Ana")
    time.sleep(0.4)
    return r


def amostra(res, nome, foto, x, y, alvo, r=2):
    m = media(foto, x, y, r)
    return res.conferir(f"{nome}: {hx(m)} perto de {alvo}", perto(m, alvo), f"em ({x}, {y}), ±{TOLERANCIA}")


def amostra_da_acao(res, nome, foto, x, y, cores):
    """024 (T064 e T066): o botão principal e a pílula escolhida têm o degradê deitado de `acaoInicio` a `acaoFim`."""
    a, b = cores["acaoInicio"], cores["acaoFim"]
    pontos = [media(foto, x + dx, y) for dx in (-24, 0, 24)]
    direcao = [q - p for p, q in zip(rgb(a), rgb(b))]
    posicoes = [sum(c * d for c, d in zip(m, direcao)) for m in pontos]
    return res.conferir(f"{nome}: {' → '.join(map(hx, pontos))} no degradê de {a} a {b}",
                        all(no_degrade(m, a, b) for m in pontos) and posicoes[0] < posicoes[1] < posicoes[2],
                        f"em ({x} ±24, {y}), ±{TOLERANCIA}")


def papel(cores, x, y, largura=1280, altura=760):
    """A cor do papel de parede (024) no ponto: um degradê deitado e, por cima, um em pé a 50% (PapelDeParede.qml)."""
    tres = [rgb(cores[n]) for n in ("fundoAlto", "fundo", "fundoBaixo")]

    def em(t):
        a, b, f = (tres[0], tres[1], t * 2) if t < 0.5 else (tres[1], tres[2], t * 2 - 1)
        return [p + (q - p) * f for p, q in zip(a, b)]
    return hx(tuple(round((p + q) / 2) for p, q in zip(em(x / largura), em(y / altura))))


def barra_de_busca(cores, textos, x):
    """A cor da barra de busca (024, T068) na coluna x: ela vai de `buscaFundo`, no começo, a `buscaFundoFim`, no fim
    (MolduraCampo.qml). Onde a barra está, o próprio programa diz (GEO:)."""
    for _, _, t in textos:
        if t.startswith(("GEO:buscaDaInicio:", "GEO:campoDeBusca:")):
            inicio, _, largura, _ = (float(v) for v in t.rsplit(":", 1)[1].split(","))
            if not inicio <= x <= inicio + largura:
                raise RuntimeError(f"o ponto {x} está fora da barra de busca ({t})")
            parte = (x - inicio) / largura
            return hx(tuple(round(a + (b - a) * parte)
                            for a, b in zip(rgb(cores["buscaFundo"]), rgb(cores["buscaFundoFim"]))))
    raise RuntimeError("não achei a barra de busca na tela")


def onde(r, texto):
    p = r.posicao(texto)
    if not p:
        raise RuntimeError(f"não achei \"{texto}\" na tela (veja {r.saida})")
    return p


ABAS_DA_LOJA = ("Loja", "Vendas", "Crediário", "Simultaneidade", "Fiscal", "Gerente")


def a1_trocar_e_persistir(res, fotos, modelo, cores):
    pasta = nova_loja(modelo)
    try:
        r = Rustinho(pasta, "Nenhuma", {}, fotos, "a1-inicio")
        res.logs.append(r.saida)
        try:
            r.entrar("Bia")
            amostra(res, "A1 começa em Dely", r.foto_janela(), 640, 740, papel(cores_do_tema("dely"), 640, 740))
            res.conferir("A1 seletor ausente no Início",
                         all(r.posicao(nome) is None for nome in OPCOES.values()))
            x, y = onde(r, "Configurações")
            xdo("mousemove", str(x), str(y), "click", "1")
            # Dono, 29/12/2026: o que é de cada pessoa abre sem senha (a Aparência também). O que é da loja nem aparece, e
            # o botão "Senha do gerente" o abre (conferido no fim, com a volta).
            limite = time.monotonic() + 8
            while not r.posicao("Aparência") and time.monotonic() < limite:
                time.sleep(.1)
            livre = (r.posicao("Aparência") and r.posicao("Senha do gerente") and not r.posicao("Liberar")
                     and not any(r.posicao(aba) for aba in ABAS_DA_LOJA))
            res.conferir("A1 Configurações abre sem senha, só com as abas de cada pessoa", bool(livre))
            if not livre:
                return
            x, y = onde(r, "Aparência")
            xdo("mousemove", str(x), str(y), "click", "1")
            time.sleep(0.8)
            res.conferir("T019_OPCOES", all(r.posicao(nome) for nome in OPCOES.values())
                         and all(r.posicao(nome) is None for nome in
                                 ("Tema claro", "Tema escuro", "Planeta Roxo")))
            for modo in (*MODOS[1:], MODOS[0], MODOS[-1]):
                nome = OPCOES[modo]
                x, y = onde(r, nome)
                xdo("mousemove", str(x), str(y), "click", "1")
                time.sleep(0.7)
                # 024: a figura é do Início; aqui, nas Configurações, ela já está pronta e fora da vista.
                fonte = "marca-dely" if modo.startswith("dely") else "lua-florida"
                res.conferir(f"A1 {nome}: arte pronta e fora desta tela",
                             any(t == f"TESTE_ARTE:0|1|tema019-{fonte}-2x.png" for _, _, t in r.textos()))
                fundo = papel(cores_do_tema(modo), 640, 740)
                amostra(res, f"A1 {nome}: fundo aplicado", r.foto_janela("-" + modo), 640, 740, fundo)
                res.conferir(f"A1 {nome}: gravado sem nova senha", config(pasta, "tela_tema") == modo)
                res.conferir(f"A1 {nome}: tela_escura coerente",
                             config(pasta, "tela_escura") == ("1" if modo.endswith("_noite") else "0"))
            r.redimensionar(340, 480)
            res.conferir("A1 arte oculta em janela estreita",
                         any(t.startswith("TESTE_ARTE:0|0|") for _, _, t in r.textos()))
            r.redimensionar(1280, 760)
            por_fora(pasta, "CREATE TRIGGER tema019_recusar BEFORE UPDATE ON config "
                      "WHEN NEW.chave = 'tela_tema' BEGIN SELECT RAISE(ABORT, 'T019 teste'); END;")
            x, y = onde(r, "Dely")
            xdo("mousemove", str(x), str(y), "click", "1")
            time.sleep(0.7)
            res.conferir("T019_SEM_GRAVAR", config(pasta, "tela_tema") == "cerejeira_noite"
                         and any(t.endswith("|cerejeira_noite") and t.startswith("TESTE_FUNDO:")
                                 for _, _, t in r.textos()))
            # A senha permite ver o que é da loja sem trocar a operadora.
            pediu = r.clicar("Senha do gerente") and base.no_cartao_do_vao(
                r.esperar_vao(lambda t: base.no_cartao_do_vao(t, "Liberar")), "Liberar")
            res.conferir("A1 o botão \"Senha do gerente\" pede a senha no vão", bool(pediu))
            if pediu:
                xdo("type", "--delay", "60", base.SENHA["Ana"])
                xdo("key", "Return")
            limite = time.monotonic() + 8
            while not r.posicao("Loja") and time.monotonic() < limite:
                time.sleep(.1)
            res.conferir("A1 com a senha, as abas da loja aparecem", all(r.posicao(aba) for aba in ABAS_DA_LOJA))
            voltou = r.clicar_seta_de_cima()
            limite = time.monotonic() + 8
            while voltou and not base.inicio_cumprimenta(r.textos(), "Bia") and time.monotonic() < limite:
                time.sleep(.1)
            res.conferir("A1 a senha da Ana manteve a Bia na sessão",
                         voltou and base.inicio_cumprimenta(r.textos(), "Bia"))
        finally:
            r.fechar()
        r = abrir(res, pasta, "Nenhuma", {}, fotos, "a1-reaberto")
        try:
            amostra(res, "A1 reabertura", r.foto_janela(), 640, 740, papel(cores_do_tema(MODOS[-1]), 640, 740))
            res.conferir("A1 modo exato ao reabrir", any(
                texto.startswith("TESTE_FUNDO:") and texto.endswith("|" + MODOS[-1])
                for _, _, texto in r.textos()))
        finally:
            r.fechar()
        antiga = nova_loja(modelo, "escura1")
        try:
            r = abrir(res, antiga, "Nenhuma", {}, fotos, "a2-banco-antigo")
            try:
                amostra(res, "A2 tela_escura = 1", r.foto_janela(), 640, 740,
                        papel(cores_do_tema("dely_noite"), 640, 740))
            finally:
                r.fechar()
        finally:
            shutil.rmtree(antiga, ignore_errors=True)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def a3_cores_do_roxo(res, fotos, modelo, cores):
    """A3: as cores na tela, nos mesmos elementos das imagens aprovadas."""
    pasta = nova_loja(modelo, "cerejeira")
    try:
        # Início
        r = abrir(res, pasta, "Nenhuma", {}, fotos, "a3-roxo-inicio")
        try:
            foto = r.foto_janela()
            amostra(res, "A3 Início: fundo", foto, 640, 740, papel(cores, 640, 740))
            # 024 T103 (`02a` §2.1): no lugar dos cartões em xadrez, pílulas da cor do cartão; só "Vender / Receber" é a
            # de destaque, no degradê de `acao`, igual nos quatro modos (as cores do dia).
            dia = cores_da_paleta("cerejeira")
            x, y = onde(r, "Vender / Receber")
            m = media(foto, x, y - 22)
            res.conferir(f"A3 Início: a pílula de destaque: {hx(m)} no degradê de {dia['acaoInicio']} a {dia['acaoFim']}",
                         no_degrade(m, dia["acaoInicio"], dia["acaoFim"]), f"em ({x}, {y - 22}), ±{TOLERANCIA}")
            x, y = onde(r, "Peças")
            amostra(res, "A3 Início: as outras pílulas (Peças)", foto, x, y - 22, cores["cartao"])
            # O ponto de referência é o botão de copiar, no fim da busca. O "F11", 38 a 61 px antes do centro dele,
            # fica fora da amostra.
            if r.posicao("Copiar a busca"):
                x, y = onde(r, "Copiar a busca")
                x += 10
            else:
                x, y = onde(r, "F11")
            amostra(res, "A3 Início: fundo da busca", foto, x - 100, y, barra_de_busca(cores, r.textos(), x - 100))
            # 024 (T068): a barra tem 56 de altura e um contorno só (buscaBorda), de 2 px, ou 3 com o foco.
            amostra(res, "A3 Início: borda da busca", foto, x - 100, y + 26, cores["buscaBorda"], r=0)
        finally:
            r.fechar()
        r = abrir(res, pasta, "TelaConfiguracoes", {"secao": "aparencia"}, fotos, "a3-aparencia")
        try:
            foto = r.foto_janela()
            x, y, w, h = base.geos_de(r.textos(), "tema_cerejeira")[0]
            amostra(res, "A3 Aparência: fundo da opção escolhida", foto, x + w // 2, y + 8, cores["selecao"])
            amostra(res, "A3 Aparência: ação da prévia", foto, x + w // 4, y + 28, cores["acao"])
            amostra(res, "A3 Aparência: cartão da prévia", foto, x + 3 * w // 4, y + 28, cores["cartao"])
        finally:
            r.fechar()
        # Peças
        r = abrir(res, pasta, "TelaPecas", {}, fotos, "a3-roxo-pecas")
        try:
            foto = r.foto_janela()
            amostra(res, "A3 Peças: fundo", foto, 640, 752, papel(cores, 640, 752))
            precos = sorted((y, x) for x, y, t in r.textos() if t.startswith("R$ ") and x > 1000)
            if len(precos) < 3:
                raise RuntimeError(f"Peças: menos de 3 linhas (veja {r.saida})")
            esquerda = base.geos_de(r.textos(), "listaDePecas")[0][0]
            amostra(res, "A3 Peças: marca da linha escolhida", foto, esquerda + 2, precos[0][0], cores["atual"], r=1)
            amostra(res, "A3 Peças: fundo da linha escolhida", foto, esquerda + 10, precos[0][0], cores["selecao"])
            amostra(res, "A3 Peças: faixa escura (2ª)", foto, esquerda + 10, precos[1][0], cores["roxoFaixaEscura"])
            amostra(res, "A3 Peças: faixa clara (3ª)", foto, esquerda + 10, precos[2][0], cores["roxoFaixaClara"])
            x, y = onde(r, "Nova peça")
            amostra_da_acao(res, "A3 Peças: botão principal (Nova peça)", foto, x, y + 14, cores)
            x, y = onde(r, "Importar XML")
            amostra(res, "A3 Peças: botão secundário (Importar XML)", foto, x, y + 14, cores["secundario"])
            x, y = onde(r, "F11")
            amostra(res, "A3 Peças: fundo da busca", foto, x - 70, y, barra_de_busca(cores, r.textos(), x - 70))
        finally:
            r.fechar()
        # Configurações › Caixas
        r = abrir(res, pasta, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "a3-roxo-configuracoes-caixas")
        try:
            foto = r.foto_janela()
            amostra(res, "A3 Config.: fundo", foto, 1150, 710, papel(cores, 1150, 710))
            x, y = onde(r, "Simultaneidade")
            amostra_da_acao(res, "A3 Config.: pílula ativa (Simultaneidade)", foto, x, y + 13, cores)
            x, y = onde(r, "Caixas")
            amostra(res, "A3 Config.: subpílula ativa (Caixas)", foto, x, y + 11, cores["circulo"])
            res.conferir("A3 Duplicatas saiu de Simultaneidade", r.posicao("Duplicatas") is None)
            x, y = onde(r, "Histórico")
            amostra(res, "A3 Config.: subpílula parada (Histórico)", foto, x, y + 13, cores["secundario"])
            x, y = onde(r, "Sincronização pela rede da loja")
            amostra(res, "A3 Config.: painel Caixas", foto, x, y - 16, cores["cartao"])
            x, y = onde(r, "Segurança dos caixas")
            amostra(res, "A3 Config.: painel Segurança", foto, x, y - 16, cores["cartao"])
            # A "Senha da rede da loja" saiu na Beta (010, T006b, fim do protocolo 3): o campo da amostra passa a ser o dos
            # endereços, o primeiro campo de texto da mesma seção.
            x, y = onde(r, "Endereço dos outros caixas")
            amostra(res, "A3 Config.: campo", foto, x + 200, y + 32, cores["papel"])
            x, y = onde(r, "Salvar sincronização")
            amostra_da_acao(res, "A3 Config.: botão Salvar (principal)", foto, x, y + 14, cores)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


CARTOES = ["Vender / Receber", "Peças", "Orçamentos", "Caixa", "Trocas e devoluções", "Notas fiscais", "Clientes",
           "Compras", "Estoque / Fornecedores", "Financeiro", "Oficina", "Painel", "Usuários", "Configurações"]


INDISPONIVEIS = {"Notas fiscais"}


def agrupar(valores, tolerancia):
    """Os centros dos grupos de valores próximos (em ordem)."""
    grupos = []
    for v in sorted(valores):
        if grupos and v - grupos[-1][-1] <= tolerancia:
            grupos[-1].append(v)
        else:
            grupos.append([v])
    return [sum(g) / len(g) for g in grupos]


def a10_pilulas(res, fotos, modelo, cores):
    """A10: as pílulas do Início com 4, 3, 2 e 1 colunas, todas da cor do cartão (024 T103: sem xadrez), e só
    "Vender / Receber" no degradê de destaque."""
    dia = cores_da_paleta("cerejeira")
    pasta = nova_loja(modelo, "cerejeira")
    try:
        r = abrir(res, pasta, "Nenhuma", {}, fotos, "a10-roxo-inicio")
        try:
            for colunas, (w, h) in [(4, (1280, 760)), (3, (900, 760)), (2, (900, 520)), (1, (600, 900))]:
                r.redimensionar(w, h)
                time.sleep(1)
                # Com avisos, o vão esconde uma parte dos cartões. Fechados os avisos, a tela volta inteira.
                r.fechar_avisos()
                textos = r.esperar_vao()
                fechado = base.vao_da_tela(textos)["altura"] == 0
                foto = r.foto_janela(f"-{colunas}-colunas")
                pos = [(x, y, t) for x, y, t in textos if t in CARTOES]
                # Colunas da grade: agrupa as posições próximas.
                xs = agrupar([x for x, _, _ in pos], 60)
                res.conferir(f"A10 {colunas} coluna(s) na largura {w}", len(xs) == colunas, f"achei {len(xs)}")
                certos, vistos, errados = 0, 0, []
                for x, y, t in pos:
                    if y - 20 < 0 or y > h - 10:
                        continue   # fora da parte visível (rolada)
                    vistos += 1
                    # 16 px acima do centro do título: dentro da pílula também na janela
                    # estreita (64 px) e no "Notas fiscais" (título mais alto, com o "em breve" embaixo).
                    medida = media(foto, x, y - 16)
                    if t == "Vender / Receber":
                        esperado = f"degradê de {dia['acaoInicio']} a {dia['acaoFim']}"
                        certo = no_degrade(medida, dia["acaoInicio"], dia["acaoFim"])
                    else:
                        esperado = cores["cartao"]
                        certo = perto(medida, esperado, 1 if t in INDISPONIVEIS else TOLERANCIA)
                    if certo:
                        certos += 1
                    else:
                        errados.append(f"{t}: {hx(medida)} × {esperado}")
                res.conferir(f"A10 {colunas} coluna(s): a cor das {vistos} pílulas visíveis",
                             fechado and vistos > 0 and certos == vistos,
                             f"{certos} de {vistos} certos" + (f"; {errados}" if errados else "") + ("" if fechado else "; vão aberto"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


# Volta pelas telas no roxo (fotos individuais para conferir o texto e as listas).
TELAS_ROXO = [
    ("inicio", "Nenhuma", {}),
    ("pecas", "TelaPecas", {}),
    ("peca-ficha", "TelaPeca", {"produtoId": "FILTRO"}),
    ("clientes", "TelaPessoas", {"papel": "cliente"}),
    ("fornecedores", "TelaPessoas", {"papel": "fornecedor"}),
    ("pessoa-ficha", "TelaPessoa", {"pessoaId": "ZE"}),
    ("vender", "TelaVender", {}),
    ("receber", "TelaReceber", {}),
    ("caixa", "TelaCaixa", {}),
    ("orcamentos", "TelaOrcamentos", {}),
    ("trocas", "TelaTrocas", {}),
    ("ordens", "TelaOrdens", {}),
    ("compras", "TelaCompras", {}),
    ("estoque-comprar", "TelaEstoque", {"secao": "comprar"}),
    ("estoque-encomendas", "TelaEstoque", {"secao": "encomendas"}),
    ("estoque-vendidos", "TelaEstoque", {"secao": "vendidos"}),
    ("financeiro-pagar", "TelaFinanceiro", {"secao": "pagar"}),
    ("financeiro-contas", "TelaFinanceiro", {"secao": "contas"}),
    ("financeiro-fluxo", "TelaFinanceiro", {"secao": "fluxo"}),
    ("financeiro-comissoes", "TelaFinanceiro", {"secao": "comissoes"}),
    ("painel-resumo", "TelaPainel", {"secao": "resumo"}),
    ("painel-dre", "TelaPainel", {"secao": "dre"}),
    ("painel-pecas", "TelaPainel", {"secao": "pecas"}),
    ("usuarios", "TelaUsuarios", {}),
    ("etiquetas", "TelaEtiquetas", {}),
    ("configuracoes-loja", "TelaConfiguracoes", {"secao": "loja"}),
    ("configuracoes-caixas", "TelaConfiguracoes", {"secao": "caixas"}),
    ("configuracoes-historico", "TelaConfiguracoes", {"secao": "historico"}),
    ("configuracoes-backup", "TelaConfiguracoes", {"secao": "backup"}),
]


def volta_no_roxo(res, fotos, modelo):
    pasta = nova_loja(modelo, "cerejeira")
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    ids = {"FILTRO": c.execute("SELECT id FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0],
           "ZE": c.execute("SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'").fetchone()[0]}
    c.close()
    try:
        for nome, tela, props in TELAS_ROXO:
            props = {k: ids.get(v, v) for k, v in props.items()}
            r = abrir(res, pasta, tela, props, fotos, f"roxo-{nome}")
            try:
                print("foto:", r.foto_janela())
            finally:
                r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def testar(fotos, modelo):
    cores = tokens_do_roxo()
    faltam = [n for n in ("fundo", "roxoFaixaClara", "roxoFaixaEscura", "atual", "acaoInicio", "acaoFim", "secundario", "buscaFundo",
                          "buscaBorda", "seletorAtivo",
                          "pergaminho", "papel", "selecao", "circulo", "cartao", "acao") if n not in cores]
    if faltam:
        sys.exit(f"não achei no Tema.qml as cores do roxo: {faltam}")
    print("cores do roxo (Tema.qml):", ", ".join(f"{k} {v}" for k, v in sorted(cores.items())))
    res = Resultado()
    casos = os.environ.get("RUSTINHO_CASOS", "A1,A3,A10,VOLTA").split(",")
    for caso, funcao in [("A1", a1_trocar_e_persistir), ("A3", a3_cores_do_roxo), ("A10", a10_pilulas)]:
        if caso in casos:
            try:
                funcao(res, fotos, modelo, cores)
            except RuntimeError as e:
                res.conferir(f"{caso} terminou", False, str(e))
    if "VOLTA" in casos:
        volta_no_roxo(res, fotos, modelo)
    # A12: nenhum erro de script nos registros de todas as aberturas.
    erros = [e for caminho in res.logs for e in erros_de_script(caminho)]
    res.conferir(f"A12 zero TypeError/ReferenceError em {len(res.logs)} registros", not erros,
                 "; ".join(erros[:5]))
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha")
    for f in res.falhas:
        print("  ✘", f)
    return not res.falhas


if __name__ == "__main__":
    main()
