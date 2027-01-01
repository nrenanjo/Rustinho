"""Auxiliar dos roteiros do abismo (0.9.20, etapa 1): abre o Rustinho de verdade com o abismo_piloto.cpp junto dele.

O piloto aperta, arrasta, rola e fotografa por dentro do programa, pelo caminho dos eventos do sistema. Não precisa de
Xvfb: sem nada escolhido, o Rustinho desenha na memória (`offscreen`), pelo processador.

    RUSTINHO_PROGRAMA=/caminho/rustinho      o programa (padrão: target/debug/rustinho)
    QMAKE=/caminho/qmake                     o Qt com que ele foi montado (padrão: qmake6)
    RUSTINHO_ABISMO_PLATAFORMA=xcb|wayland   abre numa tela de verdade (a de DISPLAY ou WAYLAND_DISPLAY)
    RUSTINHO_ABISMO_DESENHO=placa            desenha com a placa de vídeo, e não pelo processador
    RUSTINHO_ABISMO_DESENHO=simulada         o caminho da placa (OpenGL), feito pelo processador e sem tela: serve para
                                             conferir a imagem, e não a velocidade
"""
import json
import os
import queue
import shutil
import subprocess
import tempfile
import threading
import time

import _aux_nucleo

AQUI = os.path.dirname(os.path.abspath(__file__))
RAIZ = os.path.dirname(os.path.dirname(AQUI))
PROGRAMA = os.environ.get("RUSTINHO_PROGRAMA", os.path.join(RAIZ, "target", "debug", "rustinho"))
PLATAFORMA = os.environ.get("RUSTINHO_ABISMO_PLATAFORMA", "offscreen")
DESENHO = os.environ.get("RUSTINHO_ABISMO_DESENHO", "processador")
SENHA = {"Ana": "12345678", "Bia": "1111"}


class Inconclusivo(RuntimeError):
    """Falta algo da máquina (compilador, cabeçalho): não é aprovação nem reprovação."""


def qt(chave):
    qmake = os.environ.get("QMAKE") or shutil.which("qmake6") or shutil.which("qmake")
    if not qmake:
        raise Inconclusivo("falta o qmake do Qt 6 (QMAKE)")
    return subprocess.run([qmake, "-query", chave], capture_output=True, text=True, check=True).stdout.strip()


def compilar(pasta):
    """Compila o piloto no mesmo Qt do programa e devolve o caminho dele."""
    versao, cabecalhos, bibliotecas = qt("QT_VERSION"), qt("QT_INSTALL_HEADERS"), qt("QT_INSTALL_LIBS")
    modulos = ("Core", "Gui", "Qml", "Quick", "Test")
    cmd = [os.environ.get("CXX", "g++"), "-std=c++17", "-shared", "-fPIC", "-O1", "-DQT_GUI_LIB", "-w", "-I" + cabecalhos]
    for m in modulos:
        base = os.path.join(cabecalhos, "Qt" + m)
        cmd += ["-I" + base, f"-I{base}/{versao}", f"-I{base}/{versao}/Qt{m}"]
    destino = os.path.join(pasta, "abismo_piloto.so")
    cmd += [os.path.join(AQUI, "abismo_piloto.cpp"), "-o", destino, "-L" + bibliotecas]
    cmd += ["-lQt6" + m for m in reversed(modulos)]
    r = subprocess.run(cmd, capture_output=True, text=True)
    if r.returncode != 0:
        raise Inconclusivo("o piloto não compilou:\n" + r.stderr[-3000:])
    return destino


def montar_loja(pasta, muitos=40):
    """A loja de teste com `muitos` de cada coisa, para as listas passarem da altura da janela."""
    _aux_nucleo.executar("estavel", ["montar_loja_de_teste"],
                         {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUITOS": str(muitos)}, raiz=RAIZ, offline=True)


# O que aparece na frente com o abismo aberto (veja TelaPartida.qml).
FRENTE = "Array.from(partida.item.raiz.children).find(i => i.objectName === 'frenteDoAbismo')"
ENTRADA = "Array.from(partida.item.resources).find(o => o.objectName === 'entradaPartida')"


def achar(nome):
    """O código que acha, na tela aberta, o item à vista com esse objectName."""
    return ("(() => { const busca = i => { if (!i || !i.visible) return null; if (i.objectName === %s) return i;"
            " for (const f of i.children) { const a = busca(f); if (a) return a } return null };"
            " let raiz = janela.contentItem; while (raiz.parent) raiz = raiz.parent; return busca(raiz) })()"
            % json.dumps(nome))


class Programa:
    """O Rustinho aberto com o piloto. `largura` e `altura` são o tamanho da tela, em pontos dela."""

    def __init__(self, piloto, loja, casa, *, abismo="96", escala=1.0, largura=1920, altura=1080, registro=None,
                 argumentos=()):
        self.registro = open(registro or os.path.join(casa, "programa.log"), "w", encoding="utf-8")
        env = {k: v for k, v in os.environ.items() if k != "DBUS_SESSION_BUS_ADDRESS"}
        env.update(HOME=casa, XDG_CONFIG_HOME=casa + "/.config", XDG_DATA_HOME=casa + "/.local/share",
                   XDG_CACHE_HOME=casa + "/.cache", RUSTINHO_DADOS=loja, LD_PRELOAD=piloto,
                   QT_FORCE_STDERR_LOGGING="1", QT_SCALE_FACTOR=str(escala), QT_SCALE_FACTOR_ROUNDING_POLICY="PassThrough",
                   QT_LOGGING_RULES="qml.info=true;js.info=true;default.info=true")
        if env.get("RUSTINHO_ABISMO_ETAPAS"):
            env["QT_LOGGING_RULES"] += ";qt.qml.gc.statistics.debug=true;qt.qml.gc.forcedRuns.debug=true"
            env["QT_MESSAGE_PATTERN"] = "[%{time process}] %{category} %{message}"
        if env.get("RUSTINHO_ABISMO_LIMPEZA"):
            env["QT_LOGGING_RULES"] += ";qt.qml.gc.allocatorStats.debug=true"
        bibliotecas = qt("QT_INSTALL_LIBS")
        if not bibliotecas.startswith("/usr/"):
            env.update(LD_LIBRARY_PATH=bibliotecas, QT_PLUGIN_PATH=qt("QT_INSTALL_PLUGINS"),
                       QML_IMPORT_PATH=qt("QT_INSTALL_QML"))
        if DESENHO == "simulada":
            env.update(QT_QPA_PLATFORM="eglfs", QT_QPA_EGLFS_INTEGRATION="none", QT_QPA_EGLFS_FB="/dev/null",
                       QT_QPA_EGLFS_WIDTH=str(largura), QT_QPA_EGLFS_HEIGHT=str(altura), QT_QPA_EGLFS_DEPTH="32",
                       QT_QPA_EGLFS_PHYSICAL_WIDTH=str(round(largura * 25.4 / 96)),
                       QT_QPA_EGLFS_PHYSICAL_HEIGHT=str(round(altura * 25.4 / 96)), QT_QPA_EGLFS_FORCE888="1",
                       QT_QPA_EGLFS_DISABLE_INPUT="1", QT_QPA_EGLFS_HIDECURSOR="1", EGL_PLATFORM="surfaceless",
                       LIBGL_ALWAYS_SOFTWARE="1", RUSTINHO_PILOTO_TELA=f"{largura}x{altura}")
            env.pop("DISPLAY", None)
            env.pop("WAYLAND_DISPLAY", None)
        elif PLATAFORMA == "offscreen":
            env.pop("DISPLAY", None)
            env.pop("WAYLAND_DISPLAY", None)
            tela = os.path.join(casa, "tela.json")
            with open(tela, "w", encoding="utf-8") as f:
                json.dump({"screens": [{"name": "teste", "x": 0, "y": 0, "width": largura, "height": altura,
                                        "logicalDpi": 96, "logicalBaseDpi": 96, "dpr": 1}]}, f)
            env["QT_QPA_PLATFORM"] = "offscreen:configfile=" + tela
        else:
            env["QT_QPA_PLATFORM"] = PLATAFORMA
        env.pop("QT_QUICK_BACKEND", None)
        if DESENHO == "processador":
            env["QT_QUICK_BACKEND"] = "software"
        cmd = [PROGRAMA, "--textos-da-tela", *argumentos]
        if abismo:
            cmd.append("--abismo-de-teste=" + abismo)
        self.p = subprocess.Popen(cmd, env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, text=True, errors="replace")
        self.numero = 0
        self.linhas = []
        self.respostas = queue.Queue()
        threading.Thread(target=self._ler, daemon=True).start()
        # Folga para uma máquina muito ocupada: demorar a abrir não é um erro do abismo.
        if not self.ate(lambda: self.js("!!pilha.currentItem"), 180):
            self.fechar()
            raise RuntimeError("o Rustinho não abriu: " + " | ".join(self.linhas[-8:]))
        # O caso só vale se o desenho for mesmo o pedido.
        achado = self.js("contentItem.GraphicsInfo.api === GraphicsInfo.Software")
        if achado != (DESENHO == "processador"):
            self.fechar()
            raise Inconclusivo("o Rustinho não desenhou como o pedido em RUSTINHO_ABISMO_DESENHO")

    def _ler(self):
        for linha in self.p.stdout:
            self.registro.write(linha)
            self.registro.flush()
            i = linha.find("PILOTO {")
            if i >= 0:
                self.respostas.put(json.loads(linha[i + 7:]))
            else:
                self.linhas.append(linha.rstrip("\n"))

    def pedir(self, c, prazo=60, **resto):
        self.numero += 1
        self.p.stdin.write(json.dumps({"n": self.numero, "c": c, **resto}) + "\n")
        self.p.stdin.flush()
        fim = time.monotonic() + prazo
        while True:
            try:
                r = self.respostas.get(timeout=max(0.1, min(1.0, fim - time.monotonic())))
            except queue.Empty:
                if self.p.poll() is not None:
                    raise RuntimeError(f"o Rustinho fechou sozinho (código {self.p.returncode})")
                if time.monotonic() > fim:
                    raise RuntimeError(f"sem resposta a {c} em {prazo} s")
                continue
            if r.get("n") == self.numero:
                return r

    def js(self, codigo):
        """Avalia no Main.qml (os nomes de lá valem: janela, pilha, partida, Tema…)."""
        r = self.pedir("js", js=codigo)
        if "erro" in r:
            if r["erro"].startswith("a janela ainda"):
                return None
            raise RuntimeError(f"js: {r['erro']} em {codigo[:200]}")
        return r.get("v")

    def ate(self, condicao, segundos=10, passo=0.05):
        fim = time.monotonic() + segundos
        while time.monotonic() < fim:
            v = condicao()
            if v:
                return v
            time.sleep(passo)
        return None

    def textos(self):
        """[(x, y, texto)] do que está na tela, no lugar em que a pessoa vê."""
        antes = len(self.linhas)
        self.js("janela.escreverTextos()")
        def bloco():
            novas = self.linhas[antes:]
            fim = [i for i, l in enumerate(novas) if "TEXTOS-DA-TELA-FIM" in l]
            return novas[:fim[-1]] if fim else None
        achados = []
        for linha in self.ate(bloco, 10) or []:
            p = linha.split("\t")
            if len(p) == 3 and p[0].lstrip("-").isdigit() and p[1].lstrip("-").isdigit():
                achados.append((int(p[0]), int(p[1]), p[2]))
        return achados

    def entrar(self, usuario="Ana"):
        def onde():
            return next(((x, y) for x, y, t in self.textos() if t == usuario), None)
        if not self.ate(lambda: onde(), 40):
            raise RuntimeError("a tela de entrada não apareceu")
        time.sleep(0.6)
        self.clicar(*onde())
        time.sleep(0.6)
        self.pedir("texto", v=SENHA[usuario])
        self.pedir("tecla", v=0x01000004)
        if not self.ate(lambda: self.js("String(pilha.currentItem).startsWith('TelaInicio')"), 20):
            raise RuntimeError("não entrou no Rustinho")
        time.sleep(0.8)

    def abrir_tela(self, tela, props=None):
        self.js(f"janela.abrir({json.dumps(tela)}, {json.dumps(props or {})})")
        if not self.ate(lambda: self.js(f"String(pilha.currentItem).startsWith({json.dumps(tela)}) && !pilha.busy"), 20):
            raise RuntimeError(f"a {tela} não abriu")
        time.sleep(0.8)

    def encher_venda(self, quantos=40):
        """Põe na venda as primeiras peças da loja, uma vez cada: a lista passa da altura da janela."""
        postos = self.js(f"""(() => {{
            const r = Api.chamar("produtos_buscar", {{ texto: "", inativas: false, limite: {quantos} }})
            r.dados.itens.forEach(p => pilha.currentItem.adicionar(p.id, "1"))
            return pilha.currentItem.carrinho.length
        }})()""")
        if postos != quantos or not self.ate(lambda: self.js(f"{achar('listaDoCarrinho')}?.count") == quantos):
            raise RuntimeError(f"a venda ficou com {postos} itens, e não {quantos}")
        time.sleep(0.8)

    def encher_compras(self, quantas=40):
        """A loja de teste tem poucas compras: repete as dela na lista, até passar da altura da janela."""
        postas = self.js(f"""(() => {{
            const t = pilha.currentItem, tem = t.itens
            if (tem.length) t.itens = Array.from({{ length: {quantas} }}, (_, i) => tem[i % tem.length])
            return t.itens.length
        }})()""")
        if postas != quantas:
            raise RuntimeError(f"a lista de compras ficou com {postas} linhas, e não {quantas}")
        time.sleep(0.5)

    def clicar(self, x, y, botao="esq"):
        self.pedir("mouse", t="move", x=x, y=y)
        self.pedir("mouse", t="clique", x=x, y=y, b=botao)

    def abismo(self, aberto):
        """Abre ou fecha o abismo pelo atalho e espera parar. Devolve (vão, corte, altura da janela)."""
        if self.js("janela.abismoDeTesteAberto") != aberto:
            # Ctrl+Shift+F9
            self.pedir("tecla", v=0x01000038, m=0x06000000)
        if not self.ate(lambda: self.js("partida.item.aberto === janela.abismoDeTesteAberto && !partida.item.descartando"
                                        f" && janela.abismoDeTesteAberto === {json.dumps(aberto)}"), 10):
            raise RuntimeError("o abismo não terminou de abrir ou fechar")
        return tuple(self.js("[partida.item.vao, partida.item.corteAgora, janela.height]"))

    def foto(self, arquivo):
        r = self.pedir("foto", arquivo=arquivo)
        if not r.get("v"):
            raise RuntimeError("a foto não foi gravada: " + arquivo)
        return arquivo

    def fechar(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()
        self.registro.close()


class Placar:
    def __init__(self):
        self.falhas = 0
        self.certos = 0

    def ok(self, nome, certo, detalhe=""):
        print(("✔ " if certo else "✘ ") + nome + (f": {detalhe}" if detalhe and not certo else ""), flush=True)
        self.falhas += not certo
        self.certos += bool(certo)
        return bool(certo)

    def fim(self):
        print(f"RESULTADO: {'APROVADO' if not self.falhas and self.certos else 'REPROVADO'} "
              f"({self.certos} certos, {self.falhas} falhas)", flush=True)
        return 1 if self.falhas or not self.certos else 0


class Bancada:
    """Pasta temporária, piloto compilado e loja montada, tudo apagado no fim."""

    def __enter__(self):
        self.pasta = tempfile.mkdtemp(prefix="rustinho-abismo-")
        try:
            self.piloto = compilar(self.pasta)
            self.loja = os.path.join(self.pasta, "loja")
            os.makedirs(self.loja)
            montar_loja(self.loja)
        except BaseException:
            shutil.rmtree(self.pasta, ignore_errors=True)
            raise
        self.abertos = []
        return self

    def abrir(self, nome, **opcoes):
        # Cada abertura com a própria cópia da loja: o que um caso grava não chega ao seguinte.
        casa = os.path.join(self.pasta, f"casa-{len(self.abertos)}-{nome}")
        os.makedirs(casa)
        loja = os.path.join(casa, "loja")
        shutil.copytree(self.loja, loja)
        p = Programa(self.piloto, loja, casa, **opcoes)
        self.abertos.append(p)
        return p

    def __exit__(self, *_):
        for p in self.abertos:
            p.fechar()
        if os.environ.get("RUSTINHO_ABISMO_GUARDAR"):
            print("pasta guardada:", self.pasta)
        else:
            shutil.rmtree(self.pasta, ignore_errors=True)
