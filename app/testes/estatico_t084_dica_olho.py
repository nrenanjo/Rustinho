#!/usr/bin/env python3
"""016 T084 (dono, 09/12): o olho deixa a tela discreta diante do cliente, que não pode perceber que há custo e lucro
escondidos. A dica do olho (o ToolTip ao parar o mouse) e o nome acessível ficam neutros, e a ficha da peça não tem a
pista "Há valores escondidos pelo olho".

O ToolTip não entra no retrato de textos das telas, por isso esta conferência lê o QML.

    python3 app/testes/estatico_t084_dica_olho.py
"""
import os
import re
import sys

QML = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "qml")
DENUNCIA = ("custo", "lucro", "cpf", "cnpj", "saldo", "escondid")


def sem_comentarios(arquivo):
    with open(os.path.join(QML, arquivo), encoding="utf-8") as f:
        texto = f.read()
    texto = re.sub(r"/\*.*?\*/", "", texto, flags=re.S)
    return "\n".join(l for l in texto.splitlines() if not l.strip().startswith("//"))


def main():
    erros = []
    olho = sem_comentarios("Olho.qml")
    if "ToolTip.text" not in olho:
        erros.append("o Olho.qml não tem mais ToolTip.text (a conferência precisa ser revista)")
    # Revisão do Sonnet (B1): todo texto do olho, entre aspas duplas ou simples, em qualquer linha (dica em várias
    # linhas, Accessible.name direto, Text dentro do olho).
    textos = re.findall(r'"([^"\n]*)"', olho) + re.findall(r"'([^'\n]*)'", olho)
    ruins = [t for t in textos if any(p in t.lower() for p in DENUNCIA)]
    if ruins:
        erros.append(f"o olho denuncia o que esconde: {ruins}")
    peca = sem_comentarios("TelaPeca.qml").lower()
    if "valores escondidos" in peca or "toque no olho" in peca:
        erros.append("a ficha da peça ainda tem a pista \"Há valores escondidos pelo olho\"")
    # M2 (dono, 09/12): a nota de quem não é gerente não fala de custo nem de lucro.
    if "o custo e o % de lucro ficam com o gerente" in peca:
        erros.append("a nota de quem não é gerente ainda diz \"O custo e o % de lucro ficam com o gerente\"")
    if "mudar o preço de venda de uma peça já cadastrada pede a senha do gerente." not in peca:
        erros.append("a nota de quem não é gerente perdeu o aviso da senha do gerente")
    for e in erros:
        print("✘", e)
    if not erros:
        print("✔ os textos do olho são neutros; a ficha da peça não tem a pista nem fala de custo ao operador")
    print("RESULTADO:", "APROVADO" if not erros else "REPROVADO")
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    main()
