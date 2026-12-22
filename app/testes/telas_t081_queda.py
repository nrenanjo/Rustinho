#!/usr/bin/env python3
"""T081 (0.9.20, "nada se perde"): o aviso calmo depois de uma queda.

No binário real (Qt/QML em Xvfb):
  1. Ana preenche uma peça nova, aperta F11 (o atalho guarda a pilha) e o Rustinho morre com SIGKILL.
  2. Ao entrar de novo, o Início diz "Você tinha 1 rascunho em andamento" com Continuar e Agora não.
     "Agora não" esconde o aviso, e o rascunho continua na lista.
  3. Nova queda sem mexer no rascunho; ao entrar outra vez, o aviso NÃO volta (foi visto uma vez),
     o rascunho continua lá e Continuar reabre a peça com o nome preenchido.

    RUSTINHO_TELA=:89 python3 app/testes/telas_t081_queda.py [pasta para as fotos]
"""
import os
import shutil
import signal
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ, simples  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":89")
TELA = base.TELA
NOME = "Amortecedor Queda T081"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def conexao_db(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=20, isolation_level=None)
    for nome_f, n in (("rustinho_id", 0), ("rustinho_agora", 0), ("rustinho_operacao", 0),
                      ("rustinho_historia", 3), ("normalizar", 1), ("rustinho_conexao", 0)):
        c.create_function(nome_f, n, lambda *x: "")
    return c


class Rustinho(base.Rustinho):
    def tem(self, pedaco, textos=None):
        t = self.textos() if textos is None else textos
        s = simples(pedaco)
        return any(s in simples(tx) for _, _, tx in t)

    def esperar(self, condicao, segundos=12):
        fim = time.time() + segundos
        while time.time() < fim:
            if condicao():
                return True
            time.sleep(0.35)
        return condicao()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True
    erros_js = []

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    def checar_log(caminho_log):
        if not os.path.exists(caminho_log):
            return
        with open(caminho_log, encoding="utf-8", errors="replace") as fl:
            for linha in fl:
                if "TypeError" in linha or "ReferenceError" in linha:
                    erros_js.append(linha.strip())

    def matar(r):
        os.kill(r.p.pid, signal.SIGKILL)
        r.p.wait(5)

    try:
        base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)

        # 1. Preenche, F11, queda.
        r = Rustinho(pasta, "TelaPeca", {}, fotos, "1-preenche-f11")
        try:
            r.entrar("Ana")
            ok("abriu Nova peça", r.esperar(lambda: r.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", NOME)
            ok("a peça ficou guardada ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 8), r.foto("-1-guardado"))
            xdo("key", "F11")
            time.sleep(1.2)
            r.foto("-2-depois-do-f11")
            c = conexao_db(pasta)
            qtd = c.execute("SELECT COUNT(*) FROM trabalho WHERE tipo='peca' AND situacao='aberto' AND titulo LIKE ?",
                            (f"%{NOME}%",)).fetchone()[0]
            c.close()
            ok("depois do F11 o rascunho está guardado e aberto", qtd == 1)
            matar(r)
        finally:
            checar_log(r.saida)

        # 2. O aviso calmo depois da queda; "Agora não" o esconde.
        r2 = Rustinho(pasta, "TelaInicio", {}, fotos, "2-aviso")
        try:
            r2.entrar("Ana")
            ok("o Início avisa 'Você tinha 1 rascunho em andamento'",
               r2.esperar(lambda: r2.tem("Você tinha 1 rascunho em andamento")),
               r2.foto("-1-aviso"))
            ok("o aviso tem Continuar e Agora não", r2.tem("Agora não") and r2.tem("Continuar"))
            r2.clicar("Agora não")
            # F3: a lista fica na tela Rascunhos; no Início, a pílula conta o guardado.
            ok("'Agora não' esconde o aviso e a pílula Rascunhos diz '1 guardado'",
               r2.esperar(lambda: not r2.tem("Você tinha") and r2.tem("1 guardado"), 6),
               r2.foto("-2-agora-nao"))
            matar(r2)
        finally:
            checar_log(r2.saida)

        # 3. Outra queda: o aviso já visto não volta; Continuar reabre a peça.
        r3 = Rustinho(pasta, "TelaInicio", {}, fotos, "3-sem-aviso")
        try:
            r3.entrar("Ana")
            ok("o rascunho continua guardado ('1 guardado')", r3.esperar(lambda: r3.tem("1 guardado")), r3.foto("-1-inicio"))
            ok("o aviso da queda já visto não aparece de novo", not r3.tem("Você tinha"))
            r3.clicar("Rascunhos")
            ok("a tela dos Rascunhos mostra a peça", r3.esperar(lambda: r3.tem(NOME), 6))
            r3.clicar("Continuar")
            ok("Continuar reabre a peça com o nome preenchido",
               r3.esperar(lambda: r3.tem("Nova peça") and r3.tem(NOME) and r3.tem("Rascunho retomado")),
               r3.foto("-2-peca-retomada"))
            matar(r3)
        finally:
            checar_log(r3.saida)

        ok("nenhum TypeError/ReferenceError no registro do Qt", not erros_js)
        for linha in erros_js[:10]:
            print("   ", linha)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
        shutil.rmtree(pasta, ignore_errors=True)

    print("TUDO CERTO" if certo else "FALHOU")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
