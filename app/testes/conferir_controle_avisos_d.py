#!/usr/bin/env python3
"""Prova determinística do critério do controle do D em `telas_avisos_topo.py` (estabilização de 25/11/2026).

- O caso da CI 45574350469 (1,49 s na tela, o programa dizendo "tempo"): o critério de antes reprovava; o novo aprova.
- O novo critério continua reprovando quando o programa diz outra coisa ("toque", "" = ainda aberto) ou quando o aviso
  não sumiu (None); e, num programa de antes (sem a linha), continua pelo tempo (>= 1,5 s).
- O roteiro usa mesmo a função no controle do D (checagem pela árvore do código, B3 da revisão E1).

    python3 app/testes/conferir_controle_avisos_d.py
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_avisos_topo import cartao, controle_valido, pe  # noqa: E402


def criterio_de_antes(natural, _como):
    return natural is not None and natural >= 1.5


CASOS = [
    # (natural, o programa diz, de antes, novo)
    (1.49, "tempo", False, True),   # a CI 45574350469
    (3.2, "tempo", True, True),
    (1.49, "toque", False, False),
    (3.2, "toque", True, False),    # sem toque no controle, "toque" é defeito (antes reprovava pelo 2º ok do D)
    (3.2, "", True, False),
    (None, "tempo", False, False),
    (None, None, False, False),
    (1.49, None, False, False),     # programa de antes: pelo tempo
    (2.0, None, True, True),
]


def ligacao_no_cenario():
    """B3 da revisão E1: todo controle do D no roteiro (com o vão e sem ele) usa mesmo `controle_valido(natural,
    como_controle)` (sem isso, a prova da função passaria com o roteiro voltando ao critério antigo)."""
    import ast
    caminho = os.path.join(os.path.dirname(os.path.abspath(__file__)), "telas_avisos_topo.py")
    arvore = ast.parse(open(caminho, encoding="utf-8").read())
    controles = []
    for no in ast.walk(arvore):
        if (isinstance(no, ast.Call) and isinstance(no.func, ast.Name) and no.func.id == "ok" and no.args
                and isinstance(no.args[0], ast.Constant)
                and str(no.args[0].value).startswith("D (controle): sem toque, o aviso some sozinho")):
            usa = [c for c in ast.walk(no.args[1]) if isinstance(c, ast.Call)
                   and isinstance(c.func, ast.Name) and c.func.id == "controle_valido"
                   and [a.id for a in c.args if isinstance(a, ast.Name)] == ["natural", "como_controle"]]
            controles.append(bool(usa))
    return len(controles) == 2 and all(controles)


def main():
    erros = []
    if not ligacao_no_cenario():
        erros.append("o controle do D no roteiro não usa controle_valido(natural, como_controle)")
    # O cartão que conta é o que está em volta do texto, com o tamanho que o programa diz.
    textos = [(0, 0, "GEO:cartaoDoAviso:100,20,300,70"), (0, 0, "GEO:cartaoNotificacao:40,300,500,80"), (0, 0, "GEO:cartaoNotificacao:40,20,500,60")]
    for nome, ponto, certo in [("cartaoDoAviso", (250, 66), (100, 20, 300, 70)), ("cartaoNotificacao", (200, 50), (40, 20, 500, 60)),
                               ("cartaoNotificacao", (200, 200), None), ("cartaoDoAviso", (90, 60), None)]:
        if cartao(textos, nome, ponto) != certo:
            erros.append(f"o cartão {nome} em volta de {ponto}: esperado {certo}")
    if pe((100, 20, 300, 70)) != 90:
        erros.append("onde o cartão acaba")
    for natural, como, antes, novo in CASOS:
        if criterio_de_antes(natural, como) != antes:
            erros.append(f"critério de antes com {natural}/{como!r}: esperado {antes}")
        if controle_valido(natural, como) != novo:
            erros.append(f"critério novo com {natural}/{como!r}: esperado {novo}")
    for e in erros:
        print("✘", e)
    print("RESULTADO:", "tudo certo" if not erros else "HÁ FALHA", f"({len(CASOS)} casos)")
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(main())
