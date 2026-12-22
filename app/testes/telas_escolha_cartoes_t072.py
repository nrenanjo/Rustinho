#!/usr/bin/env python3
"""016 T072, pedido do proprietário de 09/12/2026 (noite): "Quero que esses menus em lista comum fiquem como o
seletor de unidades de medida". Toda lista de escolha (Selecao) abre uma janelinha de cartões, como a das unidades,
no lugar da lista suspensa.

  ESTÁTICA  a Selecao não tem mais a lista suspensa própria (popup com ListView) e abre a EscolherOpcao.
  E1  Configurações › Loja: clicar no campo Estado abre a janelinha de cartões (escolherOpcao), um cartão por opção.
  E2  Clicar no cartão "AC" escolhe e fecha: o campo mostra AC.
  E3  Pelo teclado: Espaço no campo abre a janelinha com o foco no cartão atual (AC); a seta para a direita leva ao
      AL; o Enter escolhe e fecha: o campo mostra AL.
  E4  O Esc fecha a janelinha sem mudar nada e sem sair da tela (o campo continua AL; a tela continua a mesma).
  E5  Nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_escolha_cartoes_t072.py [pasta para as fotos]
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_dev2_protocolo4 as d  # noqa: E402
import telas_navegacao_guiada as nav  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ  # noqa: E402

import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":97")
nav.TELA = base.TELA
tema.TELA = base.TELA
TELA = base.TELA


class Rustinho(nav.Rustinho):
    def ponto(self, x, y):
        """Da janela (pixels lógicos) para a tela virtual (os auxiliares de clique usam)."""
        wx, wy, _, _ = tema.janela_do_rustinho()
        return round(wx + x), round(wy + y)
SELECAO = os.path.join(RAIZ, "app", "qml", "Selecao.qml")
DY = 32  # do centro do rótulo "Estado" ao centro do campo


def estatica(caminho=SELECAO):
    t = open(caminho, encoding="utf-8").read()
    faltas = []
    if "ListView" in t or "delegateModel" in t:
        faltas.append("a Selecao ainda tem a lista suspensa própria")
    if not re.search(r"\bEscolherOpcao\s*\{", t):
        faltas.append("a Selecao não abre a EscolherOpcao")
    return faltas


def geos(textos, prefixo):
    return [s for _, _, s in textos if s.startswith("GEO:" + prefixo)]


def aberta(textos):
    # O Popup (escolherOpcao) não é um Item e não sai no dump; a grade de cartões dentro dele, sim (só quando aberta).
    return bool(geos(textos, "opcoesDaEscolha:"))


def foco(textos):
    for _, _, s in textos:
        if s.startswith("TESTE_FOCO:"):
            return s.split(":", 1)[1]
    return ""


def pilha(textos):
    for _, _, s in textos:
        if s.startswith("TESTE_PILHA:"):
            return s.split(":", 1)[1]
    return ""


def no_campo(textos, rotulo_xy, valor):
    """O valor aparece no campo logo abaixo do rótulo (e não numa janelinha)."""
    x0, y0 = rotulo_xy
    return any(t == valor and y0 + 10 <= y <= y0 + 60 and abs(x - x0) <= 80 for x, y, t in textos)


def main():
    certo = True

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"))
        certo &= bool(condicao)

    faltas = estatica()
    ok("ESTÁTICA: a Selecao abre a janelinha de cartões (sem a lista suspensa)", not faltas, str(faltas))

    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t072-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-t072-")
    pasta = os.path.join(raiz, "loja")
    casa = tempfile.mkdtemp(prefix="casa-", dir=raiz)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        base.montar_loja(pasta)
        r = Rustinho(pasta, "TelaConfiguracoes", {"secao": "loja"}, fotos, "escolha", casa)
        try:
            r.entrar("Ana")
            time.sleep(1)
            if not d.trazer_a_vista(r, "Estado"):
                raise RuntimeError(f"INSTRUMENTAÇÃO: não achei o campo Estado (foto {r.foto('-instr')})")
            tx = r.textos()
            rotulo = [(x, y) for x, y, t in tx if t == "Estado"][-1]
            pilha_antes = pilha(tx)
            px, py = r.ponto(rotulo[0], rotulo[1] + DY)
            nav.xdo("mousemove", str(px), str(py), "click", "1")
            tx = d.esperar(r, aberta, 5)
            f = r.foto("-1-janelinha")
            cartoes = geos(tx, "opcao_")
            ok("E1: clicar no Estado abre a janelinha de cartões, um cartão por estado (27 e o vazio)",
               aberta(tx) and len(cartoes) == 28, f"aberta={aberta(tx)} cartões={len(cartoes)} foto {f}")
            if aberta(tx):
                d.clicar_ultimo(r, "AC")
                tx = d.esperar(r, lambda t: not aberta(t), 5)
                time.sleep(0.5)
                tx = r.textos()
                ok("E2: clicar no cartão AC escolhe e fecha; o campo mostra AC",
                   not aberta(tx) and no_campo(tx, rotulo, "AC"), f"foto {r.foto('-2-ac')}")
            else:
                nav.xdo("key", "Escape")
                time.sleep(1)
                ok("E2: clicar no cartão AC escolhe e fecha; o campo mostra AC", False, "a janelinha não abriu")
            nav.xdo("key", "space")
            tx = d.esperar(r, aberta, 5)
            time.sleep(0.5)
            tx = r.textos()
            foco_inicial = foco(tx)
            nav.xdo("key", "Right")
            time.sleep(0.6)
            foco_depois = foco(r.textos())
            f = r.foto("-3-teclado")
            nav.xdo("key", "Return")
            tx = d.esperar(r, lambda t: not aberta(t), 5)
            time.sleep(0.5)
            tx = r.textos()
            ok("E3: Espaço abre com o foco no AC; a seta leva ao AL; o Enter escolhe e o campo mostra AL",
               foco_inicial == "opcao_1" and foco_depois == "opcao_2" and not aberta(tx) and no_campo(tx, rotulo, "AL"),
               f"foco {foco_inicial!r} → {foco_depois!r}, aberta={aberta(tx)} foto {f} / {r.foto('-3b-al')}")
            nav.xdo("key", "space")
            abriu = aberta(d.esperar(r, aberta, 5))
            time.sleep(0.5)
            nav.xdo("key", "Escape")
            time.sleep(1.2)
            tx = r.textos()
            ok("E4: o Esc fecha sem mudar nada e sem sair da tela",
               abriu and not aberta(tx) and no_campo(tx, rotulo, "AL") and pilha(tx) == pilha_antes
               and any(t == "Estado" for _, _, t in tx),
               f"abriu={abriu} aberta={aberta(tx)} pilha {pilha_antes}→{pilha(tx)} foto {r.foto('-4-esc')}")
            with open(r.saida, encoding="utf-8", errors="replace") as reg:
                erros = [linha.strip() for linha in reg if "TypeError" in linha or "ReferenceError" in linha]
            ok("E5: nenhum TypeError/ReferenceError no registro", not erros, str(erros[:3]))
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
    print("RESULTADO:", "APROVADO" if certo else "REPROVADO")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
