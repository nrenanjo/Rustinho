#!/usr/bin/env python3
"""016 (achado da tel87h, 10/12/2026): o Esc deixava de fechar uma janelinha que abria enquanto a tela voltava.

A tela que volta ao topo da pilha (StackView.onActivated) põe o foco no campo dela (a busca do Início). Quando uma
janelinha abria nesse instante (o aviso "Uma gravação importante está terminando", ao fechar a janela com uma venda
gravando), o foco saía da janelinha para a busca, que ficava atrás dela. A janelinha continuava aberta e o Esc não a
fechava mais. Só a seta fechava. Na bateria isso aparecia 1 vez em cada 7 (ES-1 da dev1c).

Aqui a corrida é provocada de propósito, três vezes: em Peças, o Esc (volta ao Início) e, 12 ms depois, o pedido de
fechar a janela, com uma operação crítica em curso no banco. O aviso abre na hora, e a volta ao Início termina depois.

  E1  o aviso aparece por cima do Início, e o foco NÃO está na busca do Início atrás dele (TESTE_FOCO);
  E2  o Esc fecha o aviso e o Rustinho continua aberto no Início;
  E3  fechado o aviso, a busca do Início recebe o foco que tinha ficado para depois (TESTE_FOCO e o que se digita
      entra nela).

Revisão Sonnet (B4): uma volta em que a corrida não aconteceu (o aviso abriu depois da volta ao Início) passaria
também sem a correção. Por isso o programa conta os focos adiados (TESTE_FOCO_ADIADO): uma volta sem adiamento é
inconclusiva, e sem adiamento em nenhuma volta o resultado é INCONCLUSIVO (código 2), nunca aprovado.

    python3 app/testes/telas_esc_janelinha_na_volta.py [pasta para as fotos]
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA  # noqa: E402
import telas_dev1c_recuperacao as dev1c  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":89")
dev1c.TELA = base.TELA
TELA = base.TELA
AVISO = "Uma gravação importante está terminando"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def linha_teste(r, chave):
    """O valor de uma linha TESTE_<chave>: do retrato da tela (None se ela não veio)."""
    for *_, t in r.textos():
        if t.startswith(chave + ":"):
            return t.split(":", 1)[1]
    return None


def adiados(r):
    v = linha_teste(r, "TESTE_FOCO_ADIADO")
    return int(v) if v and v.isdigit() else 0


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-esc-volta-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-esc-volta-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True
    erros_js = []
    voltas_com_corrida = 0

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    r = None
    try:
        dev1c.montar_loja(pasta)
        c = dev1c.conexao_db(pasta)
        ana_id = c.execute("SELECT id FROM usuario WHERE nome = 'Ana'").fetchone()[0]
        c.close()

        r = dev1c.Rustinho(pasta, "TelaPecas", {}, fotos, "esc-volta")
        r.entrar("Ana")
        for volta in (1, 2, 3):
            if volta > 1:
                # De volta a Peças pelo Início: o que se digita na busca do Início abre Peças com a busca.
                xdo("key", "Return")
            na_pecas = r.esperar(lambda: r.tem("Peças") and not r.tem("Vender / Receber"), 15)
            ok(f"volta {volta}: em Peças, por cima do Início", na_pecas, r.foto(f"-{volta}-0-pecas"))
            if not na_pecas:
                break
            time.sleep(0.8)

            c = dev1c.conexao_db(pasta)
            c.execute("BEGIN IMMEDIATE")
            c.execute(
                """INSERT INTO operacao_em_curso (chave, comando, usuario_id, iniciada_em, iniciada_ms, abertura, resumo)
                   VALUES (?, 'venda_concluir', ?, '2026-11-23T04:00:00Z', 1763870400000,
                           (SELECT COALESCE(MAX(numero), 0) FROM programa_abertura), 'Venda · R$ 150,00')""",
                (bytes([0xAA, volta]), ana_id),
            )
            c.execute("COMMIT")
            c.close()

            # A corrida: o Esc começa a volta ao Início e o pedido de fechar chega antes de ela terminar.
            antes = adiados(r)
            xdo("key", "--delay", "12", "Escape", "ctrl+shift+F11")
            abriu = r.esperar(lambda: r.tem(AVISO) and r.tem("Vender / Receber"), 10)
            time.sleep(1.5)  # a volta ao Início termina por baixo do aviso
            abriu = abriu and r.tem(AVISO)
            foco = linha_teste(r, "TESTE_FOCO")
            depois = adiados(r)
            quem = linha_teste(r, "TESTE_FOCO_ADIADO_QUEM")
            # Só conta a volta em que o adiado foi a busca do Início (o contador é de qualquer campo da tela).
            if depois > antes and quem == "buscaDaInicio":
                voltas_com_corrida += 1
            else:
                print(f"– volta {volta}: a corrida da busca não aconteceu (adiados {antes} → {depois}, último {quem!r}):"
                      " esta volta não prova nada", flush=True)
            ok(f"volta {volta}: E1 o aviso abre por cima do Início e o foco não está na busca atrás dele "
               f"(foco: {foco!r}; focos adiados {antes} → {depois}, o último: {quem!r})",
               abriu and foco is not None and foco != "buscaDaInicio", r.foto(f"-{volta}-1-aviso"))
            if not abriu:
                break

            xdo("key", "Escape")
            fechou = r.esperar(lambda: not r.tem(AVISO) and r.tem("Vender / Receber"), 6)
            ok(f"volta {volta}: E2 o Esc fecha o aviso e o Rustinho continua no Início", fechou,
               r.foto(f"-{volta}-2-depois-do-esc"))

            c = dev1c.conexao_db(pasta)
            c.execute("DELETE FROM operacao_em_curso")
            c.close()
            if not fechou:
                break

            time.sleep(0.5)
            palavra = f"filtro{volta}"
            xdo("type", "--delay", "40", palavra)
            na_busca = r.esperar(lambda: r.tem(palavra), 5)
            foco = linha_teste(r, "TESTE_FOCO")
            ok(f"volta {volta}: E3 a busca do Início recebe o foco depois do aviso (foco: {foco!r})",
               na_busca and foco == "buscaDaInicio", r.foto(f"-{volta}-3-busca"))
            if not na_busca:
                break
    finally:
        if r is not None:
            try:
                c = dev1c.conexao_db(pasta)
                c.execute("DELETE FROM operacao_em_curso")
                c.close()
            except Exception:  # noqa: BLE001 — a limpeza não esconde o resultado
                pass
            r.fechar()
            if os.path.exists(r.saida):
                with open(r.saida, encoding="utf-8", errors="replace") as fl:
                    erros_js = [ln.strip() for ln in fl if "TypeError" in ln or "ReferenceError" in ln]
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
        shutil.rmtree(pasta, ignore_errors=True)

    ok("nenhum TypeError/ReferenceError no registro do Qt", not erros_js)
    for linha in erros_js[:10]:
        print("   ", linha)
    print(f"voltas em que a corrida aconteceu (foco adiado): {voltas_com_corrida}", flush=True)
    if not certo:
        print("FALHOU")
        sys.exit(1)
    if voltas_com_corrida == 0:
        print("INCONCLUSIVO: a corrida não aconteceu em nenhuma volta; o teste não mediu a guarda")
        sys.exit(2)
    print("TUDO CERTO")
    sys.exit(0)


if __name__ == "__main__":
    main()
