#!/usr/bin/env python3
"""T023 (pareceres 122 M-1 e M-4): fechar a janela nunca perde nada sem perguntar.

Abre o Rustinho de verdade numa tela virtual (Xvfb):

  F1  (122 M-1) com uma leitura de XMLs demorada DE VERDADE rodando (milhares de notas em Downloads, Importar XML ›
      Escolher uma pasta), tentar fechar a janela pergunta o que está em andamento, e o programa continua aberto.
      Antes do conserto o núcleo ocupado recusava a pergunta e a janela fechava no meio da leitura.
  F2  (122 M-4) nas Configurações, com uma mudança ainda não salva, fechar pergunta "Há mudanças sem salvar" e não
      promete um rascunho guardado (as Configurações não guardam rascunho).

Saída: 0 tudo certo; 1 algum ✘; 2 inconclusivo (a leitura terminou antes da tentativa de fechar, ou faltou ambiente).

    python3 app/testes/telas_t023_fechamento.py [pasta para as fotos]
    RUSTINHO_TELA=:87 RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_t023_fechamento.py
"""

import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_navegacao_guiada as nav  # noqa: E402
import telas_importar_cadastros as imp  # noqa: E402
from telas_d09 import PROGRAMA  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":87")
nav.TELA = base.TELA
imp.TELA = base.TELA
TELA = base.TELA
NOTAS = int(os.environ.get("RUSTINHO_T023_NOTAS", "9000"))


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def casa_com_muitas_notas(raiz):
    casa = os.path.join(raiz, "casa")
    downloads = os.path.join(casa, "Downloads")
    os.makedirs(downloads)
    with open(nav.EXEMPLO, "rb") as f:
        nota = f.read()
    for i in range(NOTAS):
        with open(os.path.join(downloads, f"nota{i:05d}.xml"), "wb") as f:
            f.write(nota)
    return casa


def na_leitura(r):
    """A janelinha está no passo da leitura (024 T118: sem número até haver um de verdade)."""
    return r.tem("Abrindo os arquivos") or r.tem("Lendo as notas")


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            return 2
    if not os.path.exists(PROGRAMA):
        print(f"INCONCLUSIVO: compile antes: cargo build -p rustinho ({PROGRAMA})")
        return 2
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t023-fechamento-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-t023-fechamento-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo, inconclusivo = True, []

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"), flush=True)
        certo &= bool(condicao)

    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: Xvfb não abriu na tela {TELA}")
            return 2

        # ---- F1: leitura demorada de verdade ----
        pasta = os.path.join(raiz, "loja1")
        base.montar_loja(pasta)
        imp.por_fora(pasta, "UPDATE config SET valor = '11444777000161' WHERE chave = 'loja_cnpj';")
        casa = casa_com_muitas_notas(raiz)
        r = nav.Rustinho(pasta, "TelaPecas", {}, fotos, "f1-leitura", casa)
        try:
            r.entrar("Ana")
            erro_escolha = []

            def escolher():
                try:
                    r.escolher_pasta()
                except Exception as e:  # noqa: BLE001 (a falha vira INCONCLUSIVO abaixo)
                    erro_escolha.append(repr(e))

            fio = threading.Thread(target=escolher, daemon=True)
            fio.start()
            lendo = False
            fim = time.monotonic() + 60
            while time.monotonic() < fim and not lendo:
                try:
                    lendo = na_leitura(r)
                except RuntimeError:
                    pass
                time.sleep(0.2)
            if not lendo:
                inconclusivo.append(f"F1: a leitura não apareceu na tela ({erro_escolha or 'sem erro na escolha'})")
            else:
                xdo("key", "ctrl+shift+F11")
                try:
                    perguntou = r.esperar("O Rustinho está lendo os arquivos", 8)
                except RuntimeError:  # o programa fechou de vez: não há mais tela para ler
                    perguntou = False
                time.sleep(0.5)
                vivo = r.p.poll() is None
                if not vivo:
                    # Fechou no meio da leitura, sem perguntar: é o defeito que o 122 M-1 conserta.
                    ok("F1 (122 M-1): fechar durante a leitura demorada pergunta e o programa continua aberto",
                       False, "o programa fechou sem perguntar")
                    ainda_lendo, foto = False, ""
                else:
                    ainda_lendo = na_leitura(r)
                    foto = r.foto("-1-fechar-no-meio")
                if vivo and not perguntou and not ainda_lendo:
                    inconclusivo.append("F1: a leitura terminou antes da tentativa de fechar (aumente RUSTINHO_T023_NOTAS)")
                elif vivo:
                    ok("F1 (122 M-1): fechar durante a leitura demorada pergunta e o programa continua aberto",
                       perguntou and vivo, f"perguntou {perguntou}, aberto {vivo}, foto {foto}")
                    ok("F1: a pergunta oferece sair com segurança", r.tem("Parar a leitura e sair"), foto)
                    ok("F1: nada de nome interno na pergunta",
                       not r.tem("importar_previa") and not r.tem("operacao_em_andamento"), foto)
                    xdo("key", "Escape")
                    ok("F1: Esc fecha a pergunta e o programa segue aberto",
                       r.esperar("Importar", 10) and not r.tem("O Rustinho está lendo os arquivos") and r.p.poll() is None,
                       r.foto("-2-depois-do-esc"))
            fio.join(30)
        finally:
            r.fechar()

        # ---- F2: Configurações com mudança sem salvar ----
        pasta2 = os.path.join(raiz, "loja2")
        base.montar_loja(pasta2)
        r = nav.Rustinho(pasta2, "TelaConfiguracoes", {}, fotos, "f2-configuracoes", casa)
        try:
            r.entrar("Ana")
            time.sleep(1.5)
            rotulo = r.posicao("Telefone / WhatsApp")
            if rotulo is None:
                inconclusivo.append("F2: o campo Telefone não apareceu nas Configurações")
            else:
                xdo("mousemove", str(rotulo[0] + 20), str(rotulo[1] + 40), "click", "1")
                time.sleep(0.4)
                xdo("type", "--delay", "30", "11 5555-0000")
                time.sleep(0.6)
                xdo("key", "ctrl+shift+F11")
                perguntou = r.esperar("Há mudanças sem salvar", 8)
                foto = r.foto("-1-fechar-sem-salvar")
                ok("F2 (122 M-4): fechar com mudança não salva nas Configurações pergunta, sem prometer rascunho",
                   perguntou and not r.tem("já está guardado") and r.p.poll() is None, foto)
                ok("F2: a pergunta oferece sair sem salvar", r.tem("Sair sem salvar"), foto)
                xdo("key", "Escape")
                ok("F2: Esc volta às Configurações com a mudança na tela",
                   r.esperar("11 5555-0000", 8) and r.p.poll() is None, r.foto("-2-depois-do-esc"))
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(raiz, ignore_errors=True)

    for m in inconclusivo:
        print("INCONCLUSIVO: " + m)
    if not certo:
        return 1
    return 2 if inconclusivo else 0


if __name__ == "__main__":
    sys.exit(main())
