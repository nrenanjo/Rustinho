#!/usr/bin/env python3
"""T081 F3 (0.9.20, dono 09/12): a pílula "Rascunhos" no Início e a tela dos Rascunhos.

No binário real (Qt/QML em Xvfb):
  1. Sem nada guardado, o Início já tem a pílula "Rascunhos" (sem número). Ela abre a tela dos Rascunhos, que
     explica para que serve (Anotar). Esc volta ao Início.
  2. Ana anota uma peça: o Início não mostra mais a lista; a pílula diz "1 guardado". Na tela dos Rascunhos a
     peça aparece com Continuar e Descartar. Continuar reabre a peça; ao sair dela (Anotar), o Rustinho volta
     aos Rascunhos, não ao Início.
  3. Descartar (com confirmação) tira a peça; a tela volta a explicar para que serve e a pílula fica sem número.

    RUSTINHO_TELA=:89 python3 app/testes/telas_t081_rascunhos.py [pasta para as fotos]
"""
import os
import re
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
PECA = "Filtro Guardado T081"
PECA2 = "Correia Descartada T081"
VAZIA = "Nenhum rascunho guardado"
CABECALHO = "Fichas guardadas para terminar depois"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def conexao_db(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=20, isolation_level=None)
    for nome_f, n in (("rustinho_id", 0), ("rustinho_agora", 0), ("rustinho_operacao", 0),
                      ("rustinho_historia", 3), ("normalizar", 1), ("rustinho_conexao", 0)):
        c.create_function(nome_f, n, lambda *x: "")
    return c


def situacao(pasta, nome):
    c = conexao_db(pasta)
    try:
        r = c.execute("SELECT situacao FROM trabalho WHERE tipo = 'peca' AND (titulo LIKE ?1 OR estado_json LIKE ?1) "
                      "ORDER BY atualizado_em DESC LIMIT 1", (f"%{nome}%",)).fetchone()
        return r[0] if r else None
    finally:
        c.close()


class Rustinho(base.Rustinho):
    def tem_exato(self, texto):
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

    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081r-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081r-")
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

        # 1. Sem nada guardado: a pílula está lá e a tela explica.
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "1-vazia")
        try:
            r.entrar("Ana")
            ok("o Início tem a pílula 'Rascunhos' mesmo sem nada guardado",
               r.esperar(lambda: r.tem_exato("Rascunhos") and r.tem_exato("Vender / Receber")), r.foto("-1-inicio"))
            ok("sem número na pílula vazia",
               not any(re.fullmatch(r"\d+ guardados?", simples(t)) for _, _, t in r.textos()))
            r.clicar("Rascunhos")
            ok("a tela dos Rascunhos vazia explica para que serve (Anotar)",
               r.esperar(lambda: r.tem(VAZIA) and r.tem("escolha “Anotar”"), 6), r.foto("-2-tela-vazia"))
            xdo("key", "Escape")
            ok("Esc volta ao Início", r.esperar(lambda: r.tem_exato("Vender / Receber") and not r.tem(VAZIA), 6))
        finally:
            r.fechar()
            checar_log(r.saida)

        # 2. Anota uma peça; a pílula conta; Continuar reabre; a saída volta aos Rascunhos.
        r2 = Rustinho(pasta, "TelaPeca", {}, fotos, "2-anotada")
        try:
            r2.entrar("Ana")
            ok("abriu Nova peça", r2.esperar(lambda: r2.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", PECA)
            ok("a peça ficou guardada", r2.esperar(lambda: r2.tem("Guardado às"), 8))
            xdo("key", "Escape")
            ok("janelinha com Anotar", r2.esperar(lambda: r2.tem_exato("Anotar"), 6))
            r2.clicar("Anotar")
            ok("volta ao Início: a pílula diz '1 guardado' e a lista não fica mais no Início",
               r2.esperar(lambda: r2.tem_exato("Vender / Receber") and r2.tem_exato("1 guardado"), 8) and not r2.tem(PECA),
               r2.foto("-1-inicio"))
            r2.abrir_rascunhos()
            ok("a tela dos Rascunhos mostra a peça com Continuar e Descartar",
               r2.esperar(lambda: r2.tem(CABECALHO) and r2.tem(PECA) and r2.tem_exato("Continuar")
                          and r2.tem_exato("Descartar"), 6) and not r2.tem(VAZIA),
               r2.foto("-2-lista"))
            r2.clicar("Continuar")
            ok("Continuar reabre a peça preenchida",
               r2.esperar(lambda: r2.tem("Nova peça") and r2.tem(PECA), 8), r2.foto("-3-retomada"))
            # T081 F3 (dono, 09/12): "a guia leva a completar o que falta". Ao continuar, a luz da navegação guiada
            # acende no primeiro campo que falta (aqui, o preço de venda) e o cursor vai para ele; o nome NÃO fica
            # todo selecionado (antes, digitar apagava o nome inteiro: trabalho perdido).
            ok("ao continuar, a guia acende no que falta (o preço de venda)",
               r2.esperar(lambda: r2.tem("Falta o preço de venda"), 8), r2.foto("-3b-guia-no-que-falta"))
            time.sleep(1.2)
            xdo("type", "--delay", "60", "25")
            ok("o que se digitou foi para o preço, e o nome continua inteiro",
               r2.esperar(lambda: r2.tem("Guardado às") and r2.tem(PECA) and not r2.tem("Falta o preço de venda")
                          and r2.tem_exato("25") and r2.tem("TESTE_GUIA:Pronto. Agora toque em Salvar (F2)."), 8),
               r2.foto("-3c-preco-digitado"))
            # A orientação continua até salvar ou sair da guia.
            xdo("key", "Escape")
            ok("sair da guia mantém a peça e o preço",
               r2.esperar(lambda: r2.tem_exato("TESTE_GUIA:") and r2.tem("TESTE_DESTAQUE_ATIVO:0")
                          and r2.tem(PECA) and r2.tem_exato("25") and not r2.tem_exato("Anotar"), 6),
               r2.foto("-3d-sem-guia"))
            xdo("key", "Escape")
            ok("janelinha com Anotar de novo", r2.esperar(lambda: r2.tem_exato("Anotar"), 6))
            r2.clicar("Anotar")
            ok("ao sair da peça, volta aos Rascunhos (não ao Início), com o nome inteiro",
               r2.esperar(lambda: r2.tem(CABECALHO) and r2.tem(PECA) and not r2.tem("Nova peça"), 8)
               and not r2.tem_exato("Vender / Receber"),
               r2.foto("-4-volta-rascunhos"))
            # "e volta aos Rascunhos": salvar a ficha retomada conclui o rascunho e leva de volta aos Rascunhos.
            s = situacao(pasta, PECA)
            ok(f"no banco: o rascunho está aberto antes de salvar ({s})", s == "aberto")
            r2.clicar("Continuar")
            ok("Continuar de novo reabre a peça com o preço", r2.esperar(lambda: r2.tem("Nova peça") and r2.tem(PECA)
               and (r2.tem_exato("25") or r2.tem_exato("25,00")), 8))
            time.sleep(1.2)
            xdo("key", "F2")
            ok("salvar (F2) leva de volta aos Rascunhos, agora vazios",
               r2.esperar(lambda: r2.tem(CABECALHO) and r2.tem(VAZIA) and not r2.tem(PECA), 10),
               r2.foto("-5-salva-volta-rascunhos"))
            c = conexao_db(pasta)
            try:
                n = c.execute("SELECT COUNT(*) FROM produto WHERE nome = ?", (PECA,)).fetchone()[0]
            finally:
                c.close()
            ok(f"no banco: a peça foi cadastrada com o nome inteiro ({n})", n == 1)
            # Concluir apaga a linha do rascunho (None) ou a tira dos abertos.
            s = situacao(pasta, PECA)
            ok(f"no banco: o rascunho saiu dos abertos ({s})", s != "aberto")
        finally:
            r2.fechar()
            checar_log(r2.saida)

        # 3. Descartar com confirmação (um rascunho novo, anotado agora).
        r3 = Rustinho(pasta, "TelaPeca", {}, fotos, "3-descartar")
        try:
            r3.entrar("Ana")
            ok("abriu outra Nova peça", r3.esperar(lambda: r3.tem("Nova peça")))
            time.sleep(0.4)
            xdo("type", "--delay", "35", PECA2)
            ok("a segunda peça ficou guardada", r3.esperar(lambda: r3.tem("Guardado às"), 8))
            xdo("key", "Escape")
            r3.esperar(lambda: r3.tem_exato("Anotar"), 6)
            r3.clicar("Anotar")
            r3.esperar(lambda: r3.tem_exato("1 guardado"), 8)
            r3.abrir_rascunhos()
            ok("a tela dos Rascunhos abre com a peça", r3.esperar(lambda: r3.tem(PECA2)), r3.foto("-1-lista"))
            s = situacao(pasta, PECA2)
            ok(f"no banco: o rascunho está aberto antes de descartar ({s})", s == "aberto")
            r3.clicar("Descartar")
            ok("pede confirmação", r3.esperar(lambda: r3.tem_exato("Descartar rascunho"), 6), r3.foto("-2-confirma"))
            r3.clicar("Descartar rascunho")
            ok("a peça sai e a tela volta a explicar",
               r3.esperar(lambda: r3.tem(VAZIA) and not r3.tem(PECA2), 6), r3.foto("-3-vazia"))
            # Descartar apaga a linha do rascunho (None) ou a tira dos abertos.
            s = situacao(pasta, PECA2)
            ok(f"no banco: não está mais aberta ({s})", s != "aberto")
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
