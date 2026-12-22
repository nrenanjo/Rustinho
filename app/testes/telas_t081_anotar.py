#!/usr/bin/env python3
"""T081 F2 (0.9.20, dono 09/12): o "Anotar" na janelinha de descartar.

No binário real (Qt/QML em Xvfb):
  1. Ana preenche uma peça nova e aperta Esc. A janelinha "Descartar alterações?" mostra Anotar ao lado de
     Descartar. Clicar em Anotar avisa "Anotado nos Rascunhos.", volta ao Início, e o rascunho fica guardado,
     marcado como anotado (sem "Em andamento").
  2. Ana preenche um cliente novo, aperta Esc e Enter: o Enter anota (o foco abre no Anotar, nunca no Descartar).
  3. Descartar continua descartando (o rascunho sai).

    RUSTINHO_TELA=:89 python3 app/testes/telas_t081_anotar.py [pasta para as fotos]
"""
import os
import shutil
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
PECA = "Pastilha Anotada T081"
CLIENTE = "Cliente Anotado T081"
DESCARTADA = "Correia Descartada T081"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def conexao_db(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=20, isolation_level=None)
    for nome_f, n in (("rustinho_id", 0), ("rustinho_agora", 0), ("rustinho_operacao", 0),
                      ("rustinho_historia", 3), ("normalizar", 1), ("rustinho_conexao", 0)):
        c.create_function(nome_f, n, lambda *x: "")
    return c


def trabalho(pasta, tipo, nome):
    """(situacao, anotado) do trabalho com esse título, ou None."""
    c = conexao_db(pasta)
    try:
        # O nome pode ir para outro campo (a loja de teste abre o cliente como Empresa, e o primeiro campo é o
        # CNPJ): procura no título e no retrato guardado.
        return c.execute("SELECT situacao, anotado FROM trabalho WHERE tipo = ?1 "
                         "AND (titulo LIKE ?2 OR estado_json LIKE ?2) ORDER BY atualizado_em DESC LIMIT 1",
                         (tipo, f"%{nome}%")).fetchone()
    finally:
        c.close()


class Rustinho(base.Rustinho):
    def tem_exato(self, texto):
        """Um texto inteiro na tela (o botão "Anotar", não a palavra dentro da frase da janelinha)."""
        s = simples(texto)
        return any(simples(tx) == s for _, _, tx in self.textos())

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

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081a-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081a-")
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

    try:
        base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)

        # 1. Peça: Esc → Anotar (clique).
        r = Rustinho(pasta, "TelaPeca", {}, fotos, "1-peca-anotar")
        try:
            r.entrar("Ana")
            ok("abriu Nova peça", r.esperar(lambda: r.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", PECA)
            ok("a peça ficou guardada ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 8), r.foto("-1-guardado"))
            xdo("key", "Escape")
            ok("Esc abre 'Descartar alterações?' com Anotar e Descartar",
               r.esperar(lambda: r.tem("Descartar alterações?") and r.tem_exato("Anotar") and r.tem_exato("Descartar"), 6),
               r.foto("-2-janelinha"))
            ok("a janelinha explica o Anotar", r.tem("Anotar guarda nos Rascunhos"))
            r.clicar("Anotar")
            ok("Anotar avisa 'Anotado nos Rascunhos.'", r.esperar(lambda: r.tem("Anotado nos Rascunhos"), 6),
               r.foto("-3-anotado"))
            # F3: a lista saiu do Início; a pílula "Rascunhos" conta o guardado.
            ok("e volta ao Início com '1 guardado' na pílula Rascunhos",
               r.esperar(lambda: not r.tem("Nova peça") and r.tem_exato("1 guardado"), 8),
               r.foto("-4-inicio"))
            t = trabalho(pasta, "peca", PECA)
            ok(f"no banco: aberto e anotado ({t})", t == ("aberto", 1))
        finally:
            r.fechar()
            checar_log(r.saida)

        # 2. Cliente novo: Esc → Enter anota.
        r2 = Rustinho(pasta, "TelaPessoa", {}, fotos, "2-pessoa-enter")
        try:
            r2.entrar("Ana")
            ok("abriu Novo cliente", r2.esperar(lambda: r2.tem("Novo cliente")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", CLIENTE)
            ok("o cadastro ficou guardado", r2.esperar(lambda: r2.tem("Guardado às"), 8), r2.foto("-1-guardado"))
            xdo("key", "Escape")
            ok("Esc abre a janelinha com Anotar",
               r2.esperar(lambda: r2.tem("Descartar alterações?") and r2.tem_exato("Anotar"), 6), r2.foto("-2-janelinha"))
            time.sleep(0.5)
            xdo("key", "Return")
            ok("Enter anota (não descarta)", r2.esperar(lambda: r2.tem("Anotado nos Rascunhos"), 6), r2.foto("-3-enter"))
            t = trabalho(pasta, "pessoa", CLIENTE)
            ok(f"no banco: aberto e anotado ({t})", t == ("aberto", 1))
        finally:
            r2.fechar()
            checar_log(r2.saida)

        # 3. Descartar continua descartando.
        r3 = Rustinho(pasta, "TelaPeca", {}, fotos, "3-peca-descartar")
        try:
            r3.entrar("Ana")
            ok("abriu Nova peça de novo", r3.esperar(lambda: r3.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", DESCARTADA)
            ok("guardada", r3.esperar(lambda: r3.tem("Guardado às"), 8))
            xdo("key", "Escape")
            ok("janelinha aberta", r3.esperar(lambda: r3.tem("Descartar alterações?"), 6))
            r3.clicar("Descartar")
            ok("Descartar volta sem 'Anotado'",
               r3.esperar(lambda: not r3.tem("Nova peça"), 6) and not r3.tem("Anotado nos Rascunhos"),
               r3.foto("-1-descartou"))
            t = trabalho(pasta, "peca", DESCARTADA)
            ok(f"no banco: o descartado não está mais aberto ({t})", t is None or t[0] != "aberto")
        finally:
            r3.fechar()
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
