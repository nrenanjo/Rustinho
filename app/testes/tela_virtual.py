"""Tela virtual dos testes: como abrir o Xvfb e como conferir o ponteiro.

O Xvfb 26.1 abre por padrão um monitor de 1280x1024, menor que a tela pedida em `-screen`, e o ponteiro para na borda
do monitor. `-crtcs 1` faz o monitor do tamanho da tela. O Xvfb antigo (o das CIs) não conhece a opção: ela só vai
quando aparece na saída de `Xvfb -help`.

Uso em roteiros de shell:
    python3 tela_virtual.py                  # imprime "-crtcs 1", ou nada
    python3 tela_virtual.py conferir X Y     # sai com erro se o ponteiro do $DISPLAY não está em X,Y
"""
import functools
import subprocess
import sys
import time


TEMPO_DA_AJUDA = 10  # segundos; `Xvfb -help` travado não pode prender o roteiro


@functools.lru_cache(maxsize=None)
def opcoes():
    """As opções a mais do Xvfb que está no PATH."""
    ajuda = subprocess.run(["Xvfb", "-help"], capture_output=True, text=True, errors="replace",
                           timeout=TEMPO_DA_AJUDA)
    return ["-crtcs", "1"] if "-crtcs" in ajuda.stdout + ajuda.stderr else []


def xvfb(tela, geometria):
    """O comando do Xvfb para a tela `tela` com a geometria `LARGURAxALTURAxCORES`."""
    return ["Xvfb", tela, "-screen", "0", geometria, *opcoes()]


class PonteiroNaoChegou(RuntimeError):
    pass


def conferir_ponteiro(x, y, env=None, segundos=1.0):
    """Falha se o `xdotool getmouselocation` não diz que o ponteiro está em x,y."""
    fim = time.monotonic() + segundos
    while True:
        saida = subprocess.run(["xdotool", "getmouselocation", "--shell"], env=env, capture_output=True, text=True,
                               check=True).stdout
        onde = dict(linha.split("=", 1) for linha in saida.split() if "=" in linha)
        achado = (int(onde["X"]), int(onde["Y"]))
        if achado == (x, y):
            return
        if time.monotonic() >= fim:
            raise PonteiroNaoChegou(
                f"o ponteiro não chegou: pedido x={x} y={y}, está em x={achado[0]} y={achado[1]} "
                "(tela virtual ou monitor menor que o ponto pedido?)")
        time.sleep(0.02)


def xdotool(args, **opcoes_do_run):
    """`subprocess.run(["xdotool", *args])` e, se houve `mousemove`, confere que o ponteiro chegou ao último ponto
    pedido. A conferência vem depois da cadeia inteira (clicar não move o ponteiro) para não mudar o ritmo dela.
    O clique que fecha o último programa da tela reinicia o Xvfb e leva o ponteiro ao centro: nesse caso, chame o
    `mousemove` e o `click` em separado."""
    args = list(args)
    r = subprocess.run(["xdotool", *args], **opcoes_do_run)
    if r.returncode == 0 and "mousemove" in args:
        i = len(args) - args[::-1].index("mousemove")
        while args[i] in ("--sync", "--clearmodifiers"):
            i += 1
        conferir_ponteiro(int(args[i]), int(args[i + 1]), env=opcoes_do_run.get("env"))
    return r


if __name__ == "__main__":
    if sys.argv[1:2] == ["conferir"]:
        try:
            conferir_ponteiro(int(sys.argv[2]), int(sys.argv[3]))
        except PonteiroNaoChegou as erro:
            sys.exit(str(erro))
    else:
        print(" ".join(opcoes()))
