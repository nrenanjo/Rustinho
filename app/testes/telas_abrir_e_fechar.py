#!/usr/bin/env python3
"""Abrir e fechar o Rustinho de verdade, numa tela virtual e com dados temporários.

  A1  o X da janela no instante em que ela surge ("Abrindo o Rustinho…"): um pedido só, e o programa sai com 0, na
      primeira vez e com a loja pronta;
  A2  sem nenhum OpenGL, a janela é desenhada pelo processador: a tela aparece (não fica preta) e a saída e o registro
      dizem "processador";
      E com o OpenGL funcionando (conferido pelo glxinfo; sem ele, a linha diz "não conferido"), continua com ele;
  A3  com QT_QUICK_BACKEND=software e QSG_RENDER_LOOP=threaded no ambiente, não existe a linha de desenho do Qt que trava
      ao fechar (QSGSoftwareRend).

Saída: 0 aprovado; 1 alguma conferência reprovou; 2 inconclusivo (falta programa ou a tela virtual não abriu).

    python3 app/testes/telas_abrir_e_fechar.py [pasta das fotos]
    RUSTINHO_TELA=:87 RUSTINHO_PROGRAMA=/caminho/rustinho RUSTINHO_VEZES=30 python3 app/testes/telas_abrir_e_fechar.py
"""
import ctypes
import ctypes.util
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tela_virtual  # noqa: E402

RAIZ = os.path.normpath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
PROGRAMA = os.environ.get("RUSTINHO_PROGRAMA") or os.path.join(
    os.environ.get("CARGO_TARGET_DIR") or os.path.join(RAIZ, "target"), "debug", "rustinho")
TELA = os.environ.get("RUSTINHO_TELA", ":88")
VEZES = int(os.environ.get("RUSTINHO_VEZES", "5"))
LIMITE = 20  # segundos para sair depois do pedido


class Pedido(ctypes.Structure):
    """XClientMessageEvent, com a folga do XEvent."""
    _fields_ = [("type", ctypes.c_int), ("serial", ctypes.c_ulong), ("send_event", ctypes.c_int),
                ("display", ctypes.c_void_p), ("window", ctypes.c_ulong), ("message_type", ctypes.c_ulong),
                ("format", ctypes.c_int), ("dados", ctypes.c_long * 5), ("folga", ctypes.c_long * 24)]


def pedir_para_fechar(janela):
    """O mesmo recado (WM_DELETE_WINDOW) que o gerenciador de janelas manda quando se clica no X."""
    x = ctypes.CDLL(ctypes.util.find_library("X11") or "libX11.so.6")
    x.XOpenDisplay.restype = ctypes.c_void_p
    x.XInternAtom.restype = ctypes.c_ulong
    x.XInternAtom.argtypes = [ctypes.c_void_p, ctypes.c_char_p, ctypes.c_int]
    x.XSendEvent.argtypes = [ctypes.c_void_p, ctypes.c_ulong, ctypes.c_int, ctypes.c_long, ctypes.c_void_p]
    x.XSync.argtypes = [ctypes.c_void_p, ctypes.c_int]
    x.XCloseDisplay.argtypes = [ctypes.c_void_p]
    d = x.XOpenDisplay(TELA.encode())
    if not d:
        raise RuntimeError(f"a tela {TELA} não respondeu")
    e = Pedido(type=33, window=int(janela), format=32, message_type=x.XInternAtom(d, b"WM_PROTOCOLS", 0))
    e.dados[0] = x.XInternAtom(d, b"WM_DELETE_WINDOW", 0)
    x.XSendEvent(d, e.window, 0, 0, ctypes.byref(e))
    x.XSync(d, 0)
    x.XCloseDisplay(d)


class Rustinho:
    def __init__(self, raiz, nome, dados, **ambiente):
        casa = os.path.join(raiz, nome)
        pastas = {"HOME": "casa", "XDG_DATA_HOME": "data", "XDG_CONFIG_HOME": "config", "XDG_CACHE_HOME": "cache",
                  "XDG_STATE_HOME": "state", "XDG_RUNTIME_DIR": "run"}
        env = {k: v for k, v in os.environ.items()
               if k not in ("QT_QUICK_BACKEND", "QSG_RENDER_LOOP", "QSG_RHI_BACKEND", "WAYLAND_DISPLAY",
                            "SESSION_MANAGER", "DBUS_SESSION_BUS_ADDRESS")}
        for var, p in pastas.items():
            env[var] = os.path.join(casa, p)
            os.makedirs(env[var], mode=0o700)
        env.update(DISPLAY=TELA, QT_QPA_PLATFORM="xcb", RUSTINHO_DADOS=dados, QT_FORCE_STDERR_LOGGING="1",
                   QT_LOGGING_RULES="qml.info=true;js.info=true;default.info=true", **ambiente)
        self.log = os.path.join(casa, "saida.log")
        with open(self.log, "w") as f:
            self.p = subprocess.Popen([PROGRAMA], env=env, stdout=f, stderr=f)
        self.janela = self.esperar_janela()

    def esperar_janela(self):
        fim = time.monotonic() + 60
        while time.monotonic() < fim and self.p.poll() is None:
            r = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(self.p.pid)],
                               env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True).stdout.split()
            if r:
                return r[-1]
            time.sleep(0.02)
        return None

    def sair(self):
        """O código de saída depois de UM pedido de fechar; None se não saiu."""
        pedir_para_fechar(self.janela)
        try:
            return self.p.wait(LIMITE)
        except subprocess.TimeoutExpired:
            return None

    def linhas(self):
        nomes = []
        for t in os.listdir(f"/proc/{self.p.pid}/task"):
            try:
                with open(f"/proc/{self.p.pid}/task/{t}/comm") as f:
                    nomes.append(f.read().strip())
            except OSError:
                pass
        return nomes

    def texto(self):
        with open(self.log, errors="replace") as f:
            return f.read()

    def encerrar(self):
        if self.p.poll() is None:
            self.p.kill()
        self.p.wait()


def cores(foto):
    """Quantas cores há na tela inteira (1 = toda preta)."""
    subprocess.run(["import", "-window", "root", foto], env=dict(os.environ, DISPLAY=TELA), check=True)
    return int(subprocess.run(["identify", "-format", "%k", foto], capture_output=True, text=True, check=True).stdout)


def main():
    for p in ("Xvfb", "xdotool", "import", "identify"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            return 2
    if not os.path.exists(PROGRAMA):
        print(f"INCONCLUSIVO: compile antes: cargo build -p rustinho ({PROGRAMA})")
        return 2
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-abrir-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-abrir-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    fim = time.monotonic() + 15
    while xvfb.poll() is None and time.monotonic() < fim and subprocess.run(
            ["xdotool", "getdisplaygeometry"], env=dict(os.environ, DISPLAY=TELA), capture_output=True).returncode:
        time.sleep(0.2)
    certo = True

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"), flush=True)
        certo &= bool(condicao)

    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: a tela virtual {TELA} não abriu")
            return 2

        loja = os.environ.get("RUSTINHO_LOJA_PRONTA", "")
        if not loja:
            import telas_d09
            loja = os.path.join(raiz, "loja")
            telas_d09.montar_loja(loja)
        for nome, pronta in (("primeira-vez", ""), ("loja", loja)):
            codigos = []
            for i in range(VEZES):
                dados = os.path.join(raiz, f"dados-{nome}-{i}")
                shutil.copytree(pronta, dados) if pronta else os.makedirs(dados)
                r = Rustinho(raiz, f"a1-{nome}-{i}", dados)
                try:
                    codigos.append(r.sair() if r.janela else "sem janela")
                finally:
                    r.encerrar()
                shutil.rmtree(dados, ignore_errors=True)
            ok(f"A1 ({nome}): um pedido de fechar durante a abertura fecha, {VEZES} de {VEZES}",
               codigos == [0] * VEZES, f"saídas {codigos}")

        dados = os.path.join(raiz, "dados-a2")
        os.makedirs(dados)
        r = Rustinho(raiz, "a2", dados, QT_XCB_GL_INTEGRATION="none")
        try:
            foto, n, fim = os.path.join(fotos, "a2-sem-opengl.png"), 0, time.monotonic() + 20
            while r.janela and n < 50 and time.monotonic() < fim:
                time.sleep(0.5)
                n = cores(foto)
            ok("A2: sem OpenGL, a tela aparece", n >= 50, f"{n} cor(es) na tela inteira, foto {foto}")
            saida = r.texto()
            ok('A2: a saída diz "processador"', '"api":"processador","placa":false' in saida
               and '"placa":true' not in saida, saida[-300:])
            registro = os.path.join(dados, "registro", "rustinho.log")
            escrito = open(registro, encoding="utf-8").read() if os.path.exists(registro) else ""
            ok("A2: o registro também", "DESENHO: processador, placa de vídeo: não" in escrito, escrito[-300:])
            ok("A2: fecha com um pedido", r.sair() == 0, "não saiu com 0")
        finally:
            r.encerrar()

        glx = shutil.which("glxinfo") and subprocess.run(["glxinfo", "-B"], env=dict(os.environ, DISPLAY=TELA),
                                                         capture_output=True, text=True).stdout
        if not glx or "OpenGL version string" not in glx:
            print("– A2: com o OpenGL funcionando: não conferido (sem glxinfo ou sem OpenGL aqui)", flush=True)
        else:
            dados = os.path.join(raiz, "dados-a2b")
            os.makedirs(dados)
            r = Rustinho(raiz, "a2b", dados)
            try:
                time.sleep(3)
                saida = r.texto()
                ok("A2: com o OpenGL funcionando, continua com ele", '"api":"OpenGL"' in saida
                   and '"api":"processador"' not in saida, saida[-300:])
            finally:
                r.encerrar()

        dados = os.path.join(raiz, "dados-a3")
        os.makedirs(dados)
        r = Rustinho(raiz, "a3", dados, QT_QUICK_BACKEND="software", QSG_RENDER_LOOP="threaded")
        try:
            time.sleep(2)
            nomes = r.linhas()
            ok("A3: sem a linha de desenho que trava ao fechar", len(nomes) > 1
               and not any(n.startswith("QSGSoftware") for n in nomes), str(sorted(set(nomes))))
            ok("A3: fecha com um pedido", r.sair() == 0, "não saiu com 0")
        finally:
            r.encerrar()
    finally:
        xvfb.terminate()
        xvfb.wait()
        shutil.rmtree(raiz, ignore_errors=True)
    print(f"fotos: {fotos}")
    return 0 if certo else 1


if __name__ == "__main__":
    sys.exit(main())
