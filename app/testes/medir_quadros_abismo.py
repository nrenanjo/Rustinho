#!/usr/bin/env python3
"""0.9.20, abismo (etapa 1): bancada de medida. Quanto demora cada quadro com a tela partida, em Vender com a lista cheia.

Não é teste da CI: o tempo é o da máquina e da placa de vídeo em que roda. A etapa só está provada com esta medida feita
no computador de verdade, com placa, com o programa montado para a loja (--release) e sem outro programa pesado aberto.
Limites do plano (feature 023, etapa 1): 95% dos quadros em até 16,6 ms com placa de vídeo e em até 33 ms por processador.
O plano os pede ao abrir; aqui valem também ao fechar e ao rolar, e o rolar com ele fechado serve de comparação.
Na placa, separar sincronização e desenho da espera pela apresentação. A cada rodada permitir até 1% de quadros
perdidos e nunca duas perdas consecutivas. Repetir cinco vezes em cada escala. Decisão do dono de 29/12.

    python3 app/testes/medir_quadros_abismo.py                    por processador, na memória
    RUSTINHO_ABISMO_DESENHO=placa RUSTINHO_ABISMO_PLATAFORMA=wayland (ou xcb)
                                                                  com a placa, na tela de verdade; não mexa no mouse
    RUSTINHO_ABISMO_ESCALAS=1,1.25,1.5                            as escalas (padrão: só 100%)

Para cada situação imprime os quadros medidos, a mediana, os 95% e o pior intervalo entre eles; ao abrir e fechar, também
quanto demorou o primeiro quadro. Sai com 1 se alguma situação passou do limite.
"""
import json
import math
import os
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _abismo_piloto as piloto  # noqa: E402

ESCALAS = [float(v) for v in os.environ.get("RUSTINHO_ABISMO_ESCALAS", "1").split(",")]
RODADAS = 5
VEZES = 10
LISTA = piloto.achar("listaDoCarrinho")


def intervalos(horas):
    return [b - a for a, b in zip(horas, horas[1:])]


def separar(medida, duracao, etapas, movimentos):
    horas = medida["v"]
    if len(horas) < 2 or len(horas) != len(medida["etapas"]):
        raise piloto.Inconclusivo("nenhuma troca durante o movimento")
    hz = medida.get("hz", 0)
    if piloto.DESENHO == "placa" and (not math.isfinite(hz) or hz <= 0):
        raise piloto.Inconclusivo("não foi possível medir a frequência da tela")
    tempos = []
    for anterior, intervalo, (inicio, desenho, fim, troca) in zip(horas, intervalos(horas), medida["etapas"][1:]):
        # Reter a pausa que atravessa o fim se ainda faltava um ciclo de animação.
        if troca - horas[0] > duracao and (hz <= 0 or anterior - horas[0] + 1000 / hz > duracao):
            break
        tempos.append(intervalo)
        if anterior <= inicio <= desenho <= fim <= troca:
            etapas.append((troca - anterior, inicio - anterior, desenho - inicio, fim - desenho, troca - fim))
    if not tempos or any(t <= 0 or not math.isfinite(t) for t in tempos):
        raise piloto.Inconclusivo("faltam intervalos válidos durante a animação")
    movimentos.append((hz, tempos))
    return tempos


def p95(valores):
    return sorted(valores)[math.ceil(len(valores) * 0.95) - 1]


def perdas(movimentos):
    # A troca que levou dois ciclos perdeu uma apresentação. Contar todos
    # os ciclos além do primeiro, inclusive numa única pausa longa.
    perdidos = previstos = 0
    seguidas = False
    for hz, tempos in movimentos:
        anterior = 0
        for ms in tempos:
            faltaram = max(0, math.floor(ms * hz / 1000 + 0.5) - 1)
            previstos += 1 + faltaram
            perdidos += faltaram
            seguidas |= faltaram > 1 or (faltaram > 0 and anterior > 0)
            anterior = faltaram
    return perdidos, previstos, seguidas


def detalhar(nome, etapas, n):
    # Os sinais delimitam etapas no Qt. O último trecho pode incluir
    # tanto fila e espera quanto trabalho do driver. Não é um cronômetro da GPU.
    if not etapas:
        raise piloto.Inconclusivo("não foi possível separar as etapas do quadro")
    cena = [e[2] + e[3] for e in etapas]
    depois = [e[4] for e in etapas]
    total, ate, sincronizar, desenho, troca = max(etapas)
    print(f"ETAPAS {nome} {len(etapas)}/{n} | 95% cena até {p95(cena):.2f} ms, após desenho até {p95(depois):.2f} ms"
          f" | pior intervalo {total:.2f} ms = antes {ate:.2f} + sincronização {sincronizar:.2f}"
          f" + desenho {desenho:.2f} + até troca {troca:.2f}", flush=True)
    return p95(cena)


def rolar(p, etapas, movimentos):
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
        achados += separar(p.pedir("medido"), 1000, etapas, movimentos)
    return achados


def mover(p, abrir, etapas, movimentos):
    """Abre ou fecha o abismo. Devolve os intervalos enquanto ele anda e quanto demorou o primeiro quadro."""
    inicio = p.pedir("medir", js=f"janela.abismoDeTesteAberto = {json.dumps(abrir)}")
    if "erro" in inicio:
        raise piloto.Inconclusivo(inicio["erro"])
    # A captura já está ativa no Qt. Deixar os 240 ms inteiros para a
    # animação, sem enfileirar avaliações de JavaScript na interface.
    time.sleep(0.24)
    p.abismo(abrir)
    medida = p.pedir("medido")
    return separar(medida, 240, etapas, movimentos), medida["v"][0]


def linha(nome, v, etapas, movimentos, primeiros=None, placa=piloto.DESENHO == "placa"):
    if placa and (len(etapas) != len(v) or sum(len(t) for _, t in movimentos) != len(v)):
        raise piloto.Inconclusivo("faltam medições de desenho ou de apresentação")
    cena = detalhar(nome, etapas, len(v))
    v = sorted(v)
    noventa_e_cinco = p95(v)
    certo = noventa_e_cinco <= 33
    if placa:
        perdidos, previstos, seguidas = perdas(movimentos)
        certo = cena <= 16.6 and 100 * perdidos <= previstos and not seguidas
        print(f"APRESENTAÇÃO {nome}, {movimentos[0][0]:.2f} Hz, perdidos {perdidos}/{previstos}"
              f" ({100 * perdidos / previstos:.3f}%), seguidos {'sim' if seguidas else 'não'}", flush=True)
    print(f"MEDIDA {nome}: {len(v)} quadros; mediana {v[len(v) // 2]:.1f} ms; 95% em até {noventa_e_cinco:.1f} ms; "
          f"pior {v[-1]:.1f} ms" + (f"; primeiro quadro em até {max(primeiros):.1f} ms" if primeiros else "")
          + ("" if certo else "  << fora dos limites"), flush=True)
    return certo


def main():
    certos = []
    with piloto.Bancada() as b:
        for rodada, escala in ((r, e) for r in range(1, RODADAS + 1) for e in ESCALAS):
            p = b.abrir(f"quadros-{rodada}-{escala}", escala=escala)
            p.entrar()
            p.abrir_tela("TelaVender")
            p.encher_venda()
            p.pedir("mouse", t="move", x=2, y=2)
            nome = f"rodada {rodada} {escala:.0%} {piloto.DESENHO}"
            etapas, movimentos = [], []
            certos.append(linha(f"{nome}, fechado, rolando", rolar(p, etapas, movimentos), etapas, movimentos))
            p.abismo(True)
            etapas, movimentos = [], []
            certos.append(linha(f"{nome}, aberto, rolando", rolar(p, etapas, movimentos), etapas, movimentos))
            for abrir in (False, True):
                todos, primeiros, etapas, movimentos = [], [], [], []
                for _ in range(VEZES):
                    p.abismo(not abrir)
                    time.sleep(0.2)
                    achados, primeiro = mover(p, abrir, etapas, movimentos)
                    todos += achados
                    primeiros.append(primeiro)
                certos.append(linha(f"{nome}, {'abrindo' if abrir else 'fechando'}", todos, etapas, movimentos, primeiros))
            p.fechar()
    print(f"RESULTADO: {sum(certos)}/{len(certos)} dentro dos limites em {RODADAS} rodadas", flush=True)
    return 0 if all(certos) else 1


class TesteDaMedida(unittest.TestCase):
    """Tempos sintéticos em milissegundos. Não abre a janela do programa."""

    def placa(self, trocas, cena=5):
        etapas = [(v, 0, 1, cena - 1, v - cena) for v in trocas]
        return linha("ensaio sintético", trocas, etapas, [(60, trocas)], placa=True)

    def test_monitor_nao_e_tempo_de_desenho(self):
        self.assertTrue(self.placa([17.1] * 100))
        self.assertFalse(self.placa([17.1] * 100, cena=16.7))

    def test_um_por_cento_sem_perdas_seguidas(self):
        self.assertTrue(self.placa([33.3] + [16.5] * 98))
        self.assertFalse(self.placa([33.3] + [16.5] * 97))
        self.assertFalse(self.placa([33.3, 33.3] + [16.5] * 210))
        self.assertFalse(self.placa([50.0] + [16.5] * 210))
        self.assertTrue(self.placa([33.3, 16.5, 33.3] + [16.5] * 195))

    def test_faltou_uma_etapa(self):
        with self.assertRaises(piloto.Inconclusivo):
            linha("incompleta", [16, 16], [(16, 1, 1, 1, 13)], [(60, [16, 16])], placa=True)

    def test_movimentos_distintos_e_outra_frequencia(self):
        self.assertEqual(perdas([(120, [8.3, 16.7]), (60, [33.3])]), (2, 5, False))
        self.assertEqual(perdas([(60, [126.1])]), (7, 8, True))

    def test_pausa_na_fronteira_conta(self):
        tempos = [10, 25, 60]
        dados = {"hz": 60, "v": tempos, "etapas": [[t-6, t-4, t-1, t] for t in tempos]}
        self.assertEqual(separar(dados, 40, [], []), [15, 35])

    def test_piloto_nao_consulta_o_qml_durante_os_240_ms(self):
        from unittest.mock import Mock, patch
        p = Mock()
        p.pedir.side_effect = [{}, {"hz":60, "v":[10, 27], "etapas":[[4, 6, 8, 10], [21, 23, 25, 27]]}]
        with patch.object(time, "sleep") as esperar:
            p.abismo.side_effect = lambda aberto: esperar.assert_called_once_with(0.24)
            self.assertEqual(mover(p, False, [], []), ([17], 10))


if __name__ == "__main__":
    try:
        sys.exit(main())
    except piloto.Inconclusivo as motivo:
        print("INCONCLUSIVO:", motivo)
        sys.exit(2)
