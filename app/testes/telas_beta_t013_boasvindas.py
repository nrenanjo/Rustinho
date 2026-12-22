#!/usr/bin/env python3
"""010 (T013, M-28; parecer 40, M-2) na primeira tela: quem começa a loja é gerente, e o mínimo da senha de gerente é 4.

- A dica do campo "Senha" diz "Pelo menos 4 caracteres" (antes dizia 8, contra a M-28).
- A recomendação de uma senha maior vem numa nota abaixo dos campos, igual à da troca de senha em Configurações.

    python3 app/testes/telas_beta_t013_boasvindas.py [pasta das fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_navegacao_casos import Placar, TELA  # noqa: E402
import tela_virtual  # noqa: E402

DICA = "Pelo menos 4 caracteres"
ANTIGA = "Pelo menos 8 caracteres"
NOTA = "Recomendamos uma senha maior, como uma frase curta"


def primeira_tela(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-t013-boasvindas-")
    try:
        r = placar.abrir(pasta, "TelaBoasVindas", {}, fotos, "t013_boasvindas")
        try:
            abriu = r.esperar(lambda: r.tem("Começar"), 15)
            f = r.foto("-1")
            if not ok("a primeira tela abriu", abriu, f):
                return
            ok("a dica da senha de quem começa a loja é a de gerente da M-28 (4)", r.tem(DICA) and not r.tem(ANTIGA), f)
            ok("a recomendação de uma senha maior aparece abaixo dos campos", r.tem(NOTA), f)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t013-boasvindas-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    import telas_d09
    telas_d09.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    try:
        try:
            primeira_tela(placar, fotos)
        except Exception as e:
            placar.ok(f"primeira_tela chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
