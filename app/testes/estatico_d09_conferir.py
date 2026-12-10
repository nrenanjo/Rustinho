#!/usr/bin/env python3
"""016 T084/T085: o `conferir()` do telas_d09 (usado por vários testes de tela) ignora as linhas internas TESTE_… só
nas conferências do que NÃO pode aparecer, e continua vendo-as no que tem de aparecer.

  C1  nao_tem "margem" não reprova por causa da linha interna TESTE_MARGEM:32 (não é texto na tela);
  C2  nao_tem "margem" reprova quando a tela mostra "Margem" de verdade;
  C3  tem "TESTE_PILHA:3" continua achando a linha interna (caso E do telas_navegacao_guiada);
  C4  sem_percentual e sem_igual também ignoram as linhas TESTE_….

    python3 app/testes/estatico_d09_conferir.py
"""

import contextlib
import io
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as d09  # noqa: E402


def conferir(textos, **kw):
    with contextlib.redirect_stdout(io.StringIO()):
        return d09.conferir("caso", "-", [(0, 0, t) for t in textos], **kw)


def main():
    erros = []
    tela = ["Compra", "Custo R$", "TESTE_MARGEM:32", "TESTE_PILHA:3"]
    if not conferir(tela, nao_tem=["margem"]):
        erros.append("C1 a linha interna TESTE_MARGEM:32 reprovou o nao_tem \"margem\"")
    if conferir(tela + ["Margem"], nao_tem=["margem"]):
        erros.append("C2 a palavra \"Margem\" na tela passou no nao_tem \"margem\"")
    if not conferir(tela, tem=["Custo R$", "TESTE_PILHA:3"]):
        erros.append("C3 o tem \"TESTE_PILHA:3\" não achou a linha interna")
    if not conferir(tela + ["TESTE_X:5 %", "TESTE_Y"], sem_percentual=True, sem_igual=["TESTE_Y"]):
        erros.append("C4 sem_percentual ou sem_igual contaram uma linha TESTE_…")
    for e in erros:
        print("✘ " + e)
    if erros:
        print("RESULTADO: REPROVADO")
        sys.exit(1)
    print("✔ o conferir do d09 ignora as linhas TESTE_ só no que não pode aparecer")
    print("RESULTADO: APROVADO")


if __name__ == "__main__":
    main()
