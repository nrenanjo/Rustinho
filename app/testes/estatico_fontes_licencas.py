#!/usr/bin/env python3
"""016 T023, revisão A-1: as fontes do cartão do código de recuperação e as licenças delas são as registradas.

O app/fontes/preparar_fontes.py registra, numa linha "sha256 <64 hex>  <arquivo>" cada, o sha256 das duas fontes do
cartão (Edu NSW ACT Cursive, D58, e JetBrains Mono) e do texto da SIL Open Font License de cada uma (LICENCAS/). Este teste lê
essas linhas e confere cada arquivo. Reprova (✘) se faltar um dos 4 registros, se um arquivo faltar ou se o sha256
de um arquivo não bater com o registrado.

Uso: python3 app/testes/estatico_fontes_licencas.py [raiz do projeto]
Saída: 0 todos certos; 1 algum errado.
"""
import hashlib
import pathlib
import re
import sys

ESPERADOS = (
    "EduNSWACTCursive-Regular.ttf",
    "JetBrainsMono.ttf",
    "LICENCAS/OFL-EduNSWACTCursive.txt",
    "LICENCAS/OFL-JetBrainsMono.txt",
)


def main():
    raiz = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).resolve().parents[2])
    pasta = raiz / "app" / "fontes"
    texto = (pasta / "preparar_fontes.py").read_text(encoding="utf-8")
    registros = dict((nome, sha) for sha, nome in re.findall(r"^\s*sha256 ([0-9a-f]{64})  (\S+)\s*$", texto, re.M))
    certos = errados = 0
    for nome in ESPERADOS:
        sha = registros.get(nome)
        arquivo = pasta / nome
        if sha is None:
            print(f"✘ {nome}: sem a linha do sha256 no preparar_fontes.py")
            errados += 1
        elif not arquivo.is_file():
            print(f"✘ {nome}: o arquivo não existe")
            errados += 1
        else:
            real = hashlib.sha256(arquivo.read_bytes()).hexdigest()
            if real == sha:
                print(f"✔ {nome}: sha256 igual ao registrado")
                certos += 1
            else:
                print(f"✘ {nome}: sha256 {real}, registrado {sha}")
                errados += 1
    print(f"RESULTADO: {certos} certos, {errados} errados")
    return 0 if errados == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
