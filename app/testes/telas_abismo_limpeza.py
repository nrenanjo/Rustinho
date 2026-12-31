#!/usr/bin/env python3
"""0.9.20: o abismo não trava ao abrir nem ao fechar por causa da limpeza de memória das telas.

No Qt 6.8 essa limpeza é feita de uma vez, com tudo parado por cerca de 0,1 s. Na medida de 29/12, na placa, ela caía no
nono fechamento. Aqui, no programa de verdade, o próprio Qt diz quando limpou, e a ordem das linhas diz se o abismo andava:
não depende da velocidade da máquina.

    python3 app/testes/telas_abismo_limpeza.py            (na memória, sem tela)
"""
import os
import sys
import time

os.environ["RUSTINHO_ABISMO_LIMPEZA"] = "1"
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _abismo_piloto as piloto  # noqa: E402
import medir_quadros_abismo as medir  # noqa: E402

VEZES = 24


def contar(linhas):
    """Quantas limpezas houve e em quais movimentos (contados desde 1) elas caíram."""
    andando, movimento, limpezas, no_meio = False, 0, 0, []
    for linha in linhas:
        if "ABISMO_ANDA true" in linha:
            andando, movimento = True, movimento + 1
        elif "ABISMO_ANDA false" in linha:
            andando = False
        elif "= GC =" in linha:
            limpezas += 1
            if andando:
                no_meio.append(movimento)
    return movimento, limpezas, no_meio


def main():
    with piloto.Bancada() as b:
        p = b.abrir("limpeza")
        p.entrar()
        p.abrir_tela("TelaVender")
        p.encher_venda()
        p.pedir("mouse", t="move", x=2, y=2)
        medir.rolar(p, [], [])
        p.abismo(True)
        medir.rolar(p, [], [])
        p.js("partida.item.movendoChanged.connect(() => console.info('ABISMO_ANDA ' + partida.item.movendo))")
        # Sem dar pausa: é o pior caso. Quem abre, lê e fecha dá tempo de sobra.
        for _ in range(VEZES):
            for abrir in (False, True):
                p.js(f"janela.abismoDeTesteAberto = {str(abrir).lower()}")
                p.abismo(abrir)
                time.sleep(0.15)
        p.fechar()
        with open(p.registro.name, encoding="utf-8", errors="replace") as f:
            linhas = f.read().splitlines()
    comeco = next((i for i, l in enumerate(linhas) if "ABISMO_ANDA" in l), len(linhas))
    movimentos, limpezas, no_meio = contar(linhas[comeco:])
    if movimentos < 2 * VEZES or not limpezas:
        print(f"INCONCLUSIVO: {movimentos} movimentos e {limpezas} limpezas")
        return 2
    print(f"{'✘' if no_meio else '✔'} {movimentos} movimentos do abismo, {limpezas} limpezas, no meio de um movimento: "
          f"{no_meio or 'nenhuma'}")
    return 1 if no_meio else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except piloto.Inconclusivo as motivo:
        print("INCONCLUSIVO:", motivo)
        sys.exit(2)
