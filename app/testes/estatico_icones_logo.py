#!/usr/bin/env python3
"""T091 (parecer 2 da T039, M7): os ícones do projeto são os da logo oficial da 0.9.20 (D57).

Roda `identidade/gerar_icones_logo.py --conferir`, que gera tudo na memória a partir de
`identidade/rustinho-logo-perola-lua.png` (conferida pelo SHA-256) e compara pixel a pixel com os
arquivos do projeto. Reprova se algum ícone for de outra fonte (o planeta antigo, por exemplo) ou se
a fonte tiver mudado. A CI roda este arquivo entre os "testes soltos" (app/testes/estatico_*.py).

Uso: python3 app/testes/estatico_icones_logo.py [raiz do projeto]
"""
import os
import subprocess
import sys


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    gerador = os.path.join(raiz, "identidade", "gerar_icones_logo.py")
    if not os.path.isfile(gerador):
        print(f"✘ o gerador da logo não existe: {gerador}")
        return 1
    r = subprocess.run([sys.executable, "-I", gerador, "--conferir"], cwd=raiz)
    if r.returncode == 0:
        print("✔ os ícones do projeto são os da logo oficial (pérola e lua)")
        print("RESULTADO: 1 certo, 0 errados")
        return 0
    print(f"✘ os ícones do projeto não batem com a logo oficial (saída {r.returncode})")
    print("RESULTADO: 0 certos, 1 errado")
    return 1


if __name__ == "__main__":
    sys.exit(main())
