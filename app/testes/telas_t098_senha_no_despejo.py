#!/usr/bin/env python3
"""0.9.20, T098 (Astra #6): a senha digitada nunca sai no despejo dos testes com --medir-toque.

Antes, a linha TOQUE:campo de um campo de senha usava o `text` do campo (a senha em claro); o despejo do --medir-toque
vai para o registro do programa. Agora usa o que a tela mostra (o displayText, mascarado).

Na tela de entrada, clica na Ana e digita uma senha falsa sorteada (sem Enter: ninguém entra). Confere:
- S1: o despejo tem linhas TOQUE:campo (a medição rodou; sem elas, INCONCLUSIVO).
- S2: a senha falsa não aparece em nenhum lugar do registro do programa.
- S3: o campo da senha aparece no TOQUE: com a máscara, um caractere por letra digitada (prova que a digitação chegou;
  sem isso, INCONCLUSIVO).

Saída: 0 aprovado; 1 reprovou; 2 inconclusivo (o inconclusivo nunca conta como aprovado).
    RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_t098_senha_no_despejo.py [pasta das fotos]
Sempre isolado da rede (executor ou rodar_isolado.sh), em tela virtual.
"""

import os
import random
import shutil
import string
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA


def main():
    for p in ("Xvfb", "xdotool", "cargo"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(u.PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({u.PROGRAMA})")
    if TELA in (":0", ":1"):
        sys.exit(f"tela {TELA} recusada: use uma tela virtual")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t098-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t098-")
    # Letras e números sorteados, com letra nos dois tipos: não se confunde com nada da tela.
    sorteio = random.SystemRandom()
    falsa = "Zq" + "".join(sorteio.choice(string.ascii_letters + string.digits) for _ in range(10)) + "7w"
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    res = {}
    rr = None
    try:
        if xvfb.poll() is not None:
            sys.exit(f"o Xvfb não abriu na tela {TELA} (ocupada?)")
        base.montar_loja(pasta)
        rr = u.Rustinho(pasta, "TelaPecas", {}, fotos, "t098")
        # Como o entrar(), mas sem Enter: clica no nome quando a posição para de mudar.
        anterior = None
        fim = time.monotonic() + 40.0
        while time.monotonic() < fim:
            time.sleep(0.2)
            try:
                pos = rr.posicao_do_texto("Ana")
            except RuntimeError:
                pos = None
            if pos is not None and pos == anterior:
                base.xdo("mousemove", str(pos[0]), str(pos[1]), "click", "1")
                break
            anterior = pos
        else:
            raise RuntimeError("a tela de entrada não apareceu")
        fim = time.monotonic() + 10.0
        while time.monotonic() < fim:
            time.sleep(0.15)
            if any(base.simples(t) == "senha de ana" for _, _, t in rr.textos()):
                break
        time.sleep(0.3)
        base.xdo("type", "--delay", "40", falsa)
        time.sleep(0.8)
        tx = rr.textos()
        campos = [t for _, _, t in tx if t.startswith("TOQUE:campo|")]
        mascarado = False
        for t in campos:
            partes = t.split("|")
            n = partes[3] if len(partes) > 3 else ""
            if len(n) == len(falsa) and len(set(n)) == 1 and not n.isalnum():
                mascarado = True
        res["S1"] = (True if campos else None, f"{len(campos)} linha(s) TOQUE:campo")
        with open(rr.saida, errors="replace") as fh:
            registro = fh.read()
        res["S2"] = (falsa.lower() not in registro.lower(),
                     "a senha falsa " + ("NÃO aparece" if falsa not in registro else "APARECE") + " no registro")
        res["S3"] = (True if mascarado else None,
                     "o campo da senha com a máscara de " + str(len(falsa)) + " caracteres" if mascarado
                     else "nenhum TOQUE:campo com a máscara do tamanho digitado")
    finally:
        if rr is not None:
            rr.fechar()
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    reprovou = inconclusivo = False
    for k in ("S1", "S2", "S3"):
        certo, det = res.get(k, (None, "não medido"))
        marca = "✔" if certo is True else ("✘" if certo is False else "?")
        print(f"  {marca} {k}: {det}")
        reprovou |= certo is False
        inconclusivo |= certo is None
    if reprovou:
        print("RESULTADO: reprovado")
        return 1
    if inconclusivo:
        print("RESULTADO: INCONCLUSIVO")
        return 2
    print("RESULTADO: aprovado")
    return 0


if __name__ == "__main__":
    sys.exit(main())
