"""016 T121. Olho, senha e retorno ao estado parcial em janela isolada."""
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import time
from contextlib import closing

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tela_virtual
from telas_d09 import TELA, SENHA, Rustinho, exigir_isolamento, janelinha_no_vao, montar_loja, xdo
from telas_unidades import geos


def trecho(geom):
    """A captura passiva no Xvfb não injeta teclas nem guarda a imagem em disco."""
    x, y, largura, altura = (int(v) for v in geom)
    assert x >= 0 and y >= 0 and largura > 0 and altura > 0
    pixels = subprocess.check_output(
        ["import", "-window", "root", "-crop", f"{largura}x{altura}+{x}+{y}", "-depth", "8", "rgb:-"],
        env=dict(os.environ, DISPLAY=TELA), timeout=4)
    assert len(pixels) == largura * altura * 3
    return pixels


def tem(textos, nome):
    return any(t == nome for _, _, t in textos)


def esperar(r, condicao, motivo, tempo=12):
    fim = time.monotonic() + tempo
    while time.monotonic() < fim:
        textos = r.textos()
        if condicao(textos):
            return
        time.sleep(.15)
    raise AssertionError(motivo)


def prova(pasta, fotos, livre):
    filtro, _, _ = montar_loja(pasta, campos=livre)
    r = Rustinho(pasta, "TelaPeca", {"produtoId": filtro}, fotos, "livre" if livre else "restrita")
    try:
        r.entrar("Bia" if livre else "Ana")
        esperar(r, lambda t: tem(t, "Mostrar valores") and not tem(t, "Custo"), "início fechado")
        xdo("key", "F12")
        if livre:
            esperar(r, lambda t: tem(t, "Custo") and not tem(t, "Senha do gerente"), "livre para o caixa")
            xdo("key", "F12")
            esperar(r, lambda t: not tem(t, "Custo") and tem(t, "Mostrar valores"), "fechar sem senha")
            return
        def pede(t):
            assert not tem(t, "Custo"), "T121_GERENTE_REVELOU_SEM_SENHA"
            return tem(t, "Senha do gerente") and not janelinha_no_vao(t)

        esperar(r, pede, "F12 não abriu a senha no abismo")
        xdo("key", "Escape")
        esperar(r, lambda t: tem(t, "Esconder valores") and not tem(t, "Custo")
                and not tem(t, "Senha do gerente"), "cancelar deixa comuns à vista")
        xdo("key", "F12")
        esperar(r, lambda t: tem(t, "Mostrar valores"), "fechar estado parcial")
        assert r.clicar("Mostrar valores")
        esperar(r, pede, "clique não abriu a senha no abismo")
        xdo("type", "--delay", "25", SENHA["Ana"])
        xdo("key", "Return")
        esperar(r, lambda t: tem(t, "Custo") and not tem(t, "Senha do gerente"), "revelar")
        aberto = r.textos()
        assert tem(aberto, "60,00"), "falta o custo da peça de teste"
        olho = geos(aberto)["olho"]
        centro = next((x,y) for x,y,v in aberto if v == "Custo")
        rotulo = (centro[0] - 16, centro[1] - 6, 32, 12)
        # Não consultar os textos entre esses eventos. A própria leitura usa teclado.
        time.sleep(9)
        xdo("mousemove", "111", "131")
        time.sleep(9)
        xdo("click", "4")
        time.sleep(8)
        assert tem(r.textos(), "60,00"), "movimento e rolagem precisam renovar"
        inicio = time.monotonic()
        antes = trecho(olho)
        visivel = trecho(rotulo)
        time.sleep(max(0, inicio + 10.7 - time.monotonic()))
        aviso = trecho(olho)
        assert aviso != antes and trecho(rotulo) == visivel, "aviso antes de cobrir"
        time.sleep(max(0, inicio + 15.4 - time.monotonic()))
        coberto = trecho(olho)
        assert coberto not in (antes, aviso) and trecho(rotulo) != visivel, "cobrir sem esperar evento"
        print("T121_PASSIVO aviso após 10 s, recoberto após 15 s", flush=True)
        xdo("mousemove", "127", "151")
        t = r.textos()
        assert tem(t, "Esconder valores") and not tem(t, "Custo") and not tem(t, "60,00"), "atividade após vencer não reabre"
        xdo("key", "F12")
        esperar(r, lambda t: tem(t, "Mostrar valores"), "fechar após vencer")
        xdo("key", "F12")
        esperar(r, pede, "reabrir exige nova senha")
    finally:
        r.fechar()
    with closing(sqlite3.connect(Path(pasta) / "rustinho.db")) as banco:
        linhas = banco.execute("SELECT detalhes FROM auditoria WHERE acao='olho.revelar'").fetchall()
        assert len(linhas) == 1 and "custos_ficha" in linhas[0][0] and SENHA["Ana"] not in linhas[0][0]


def main():
    exigir_isolamento(TELA)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"))
    try:
        time.sleep(1)
        assert xvfb.poll() is None
        for livre in (False, True):
            with tempfile.TemporaryDirectory() as pasta, tempfile.TemporaryDirectory() as fotos:
                prova(pasta, fotos, livre)
                print("T121_TELA_OK", "livre" if livre else "restrita", flush=True)
    finally:
        xvfb.terminate()
        xvfb.wait(timeout=10)


if __name__ == "__main__":
    main()
