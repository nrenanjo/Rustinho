#!/usr/bin/env python3
"""0.9.20, abismo (etapa 1): bancada de medida. Quanto demora cada quadro com a tela partida, em Vender com a lista cheia.

Não é teste da CI: o tempo é o da máquina e da placa de vídeo em que roda. A etapa só está provada com esta medida feita
no computador de verdade, com placa, com o programa montado para a loja (--release) e sem outro programa pesado aberto.
Limites do plano (feature 023, etapa 1): 95% dos quadros em até 16,6 ms com placa de vídeo e em até 33 ms por processador.
O plano os pede ao abrir; aqui valem também ao fechar e ao rolar, e o rolar com ele fechado serve de comparação.

    python3 app/testes/medir_quadros_abismo.py                    por processador, na memória
    RUSTINHO_ABISMO_DESENHO=placa RUSTINHO_ABISMO_PLATAFORMA=wayland (ou xcb)
                                                                  com a placa, na tela de verdade; não mexa no mouse
    RUSTINHO_ABISMO_ESCALAS=1,1.25,1.5                            as escalas (padrão: só 100%)

Para cada situação imprime os quadros medidos, a mediana, os 95% e o pior intervalo entre eles; ao abrir e fechar, também
quanto demorou o primeiro quadro. Sai com 1 se alguma situação passou do limite.
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _abismo_piloto as piloto  # noqa: E402

ESCALAS = [float(v) for v in os.environ.get("RUSTINHO_ABISMO_ESCALAS", "1").split(",")]
LIMITE = 16.6 if piloto.DESENHO == "placa" else 33
VEZES = 10
LISTA = piloto.achar("listaDoCarrinho")


def intervalos(horas):
    return [b - a for a, b in zip(horas, horas[1:])]


def rolar(p):
    """A lista corre de ponta a ponta em 1 segundo, para baixo e para cima. Devolve os intervalos enquanto ela corre."""
    achados = []
    for ate in ("o.contentHeight - o.height", "0"):
        p.pedir("medir")
        p.js(f"""(() => {{
            const o = {LISTA}
            const a = Qt.createQmlObject("import QtQuick; NumberAnimation {{ property: 'contentY'; duration: 1000 }}", janela)
            a.target = o
            a.to = {ate}
            a.start()
        }})()""")
        time.sleep(1.3)
        horas = p.pedir("medido")["v"]
        # Depois do movimento a tela pode ficar parada, e o intervalo não seria de quadro nenhum.
        achados += intervalos([h for h in horas if h - horas[0] <= 1000])
    return achados


def mover(p, abrir):
    """Abre ou fecha o abismo. Devolve os intervalos enquanto ele anda e quanto demorou o primeiro quadro."""
    p.pedir("medir")
    p.js(f"janela.abismoDeTesteAberto = {json.dumps(abrir)}")
    p.abismo(abrir)
    horas = p.pedir("medido")["v"]
    # O movimento dura 240 ms.
    return intervalos([h for h in horas if h - horas[0] <= 240]), horas[0]


def linha(nome, v, primeiros=None):
    v = sorted(v)
    noventa_e_cinco = v[min(len(v) - 1, int(len(v) * 0.95))]
    certo = noventa_e_cinco <= LIMITE
    print(f"MEDIDA {nome}: {len(v)} quadros; mediana {v[len(v) // 2]:.1f} ms; 95% em até {noventa_e_cinco:.1f} ms; "
          f"pior {v[-1]:.1f} ms" + (f"; primeiro quadro em até {max(primeiros):.1f} ms" if primeiros else "")
          + ("" if certo else f"  << passa de {LIMITE} ms"), flush=True)
    return certo


def main():
    certos = []
    with piloto.Bancada() as b:
        for escala in ESCALAS:
            p = b.abrir(f"quadros-{escala}", escala=escala)
            p.entrar()
            p.abrir_tela("TelaVender")
            p.encher_venda()
            p.pedir("mouse", t="move", x=2, y=2)
            nome = f"{escala:.0%} {piloto.DESENHO}"
            certos.append(linha(f"{nome}, fechado, rolando", rolar(p)))
            p.abismo(True)
            certos.append(linha(f"{nome}, aberto, rolando", rolar(p)))
            for abrir in (False, True):
                todos, primeiros = [], []
                for _ in range(VEZES):
                    p.abismo(not abrir)
                    time.sleep(0.2)
                    achados, primeiro = mover(p, abrir)
                    todos += achados
                    primeiros.append(primeiro)
                certos.append(linha(f"{nome}, {'abrindo' if abrir else 'fechando'}", todos, primeiros))
            p.fechar()
    print(f"RESULTADO: {'dentro' if all(certos) else 'FORA'} do limite de {LIMITE} ms em 95% dos quadros", flush=True)
    return 0 if all(certos) else 1


if __name__ == "__main__":
    try:
        sys.exit(main())
    except piloto.Inconclusivo as motivo:
        print("INCONCLUSIVO:", motivo)
        sys.exit(2)
