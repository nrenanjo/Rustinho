#!/usr/bin/env python3
"""023. Os avisos rápidos das telas: o tipo de cada um existe, e a frase não traz o que a loja não entende.

O tipo decide quanto o aviso fica: "ok" e "info" passam sozinhos; "erro" e "acao" (o que pede algo) ficam até o clique. Um
tipo que não existe vira "info" na fila do abismo (FilaDoAbismo.mostrar), e o pedido some em 10 s sem ninguém ler. Foi o que
houve com o tipo "aviso", em seis chamadas.

Lê todas as chamadas de `avisar(...)` de app/qml e app/base, também as quebradas em linhas:
- o tipo é "ok", "info", "erro" ou "acao", em todos os caminhos de um `a ? b : c`, também quando ele está num `const` logo
  acima; sem o tipo, vale "info"; o que vem de outro lugar só passa se estiver em CALCULADOS, com o porquê;
- a frase usa “ ”, e não \\", como as outras; não diz "(s)" no lugar do plural; e não chama uma cor pelo nome de um tema só
  ("em rosa": no Dely, a linha destacada é lilás).

Só lê os arquivos (a CI roda como os outros `estatico_*.py`).

    python3 app/testes/estatico_tipos_de_aviso.py [raiz do projeto]
    python3 app/testes/estatico_tipos_de_aviso.py --confere-a-si-mesmo
"""
import re
import sys
from pathlib import Path

TIPOS = {"ok", "info", "erro", "acao"}
# As funções que recebem (frase, tipo) e os passam ao avisar: as chamadas delas são conferidas do mesmo jeito.
REPASSAM = {"app/qml/PendenciasDaImportacao.qml": ["_dizer"]}
# (arquivo, expressão do tipo): por que ela só dá um tipo que existe.
CALCULADOS = {
    ("app/qml/PendenciasDaImportacao.qml", "tipo"): "o de _dizer, conferido em REPASSAM",
    ("app/qml/Main.qml", "tipo"): "só nos testes (--textos-da-tela): o tipo vem do roteiro",
}
NA_FRASE = ((r'\"', "aspas retas (use “ ”)"), ("(s)", "“(s)” no lugar do plural"), ("em rosa", "a cor de um tema só"))
FECHA = {"(": ")", "[": "]", "{": "}"}


def pedacos(t):
    """[(de, até, é texto)] do código, sem os comentários. O `${...}` de um texto entre crases fica dentro dele."""
    i, de = 0, 0
    while i < len(t):
        if t.startswith("//", i) or t.startswith("/*", i):
            yield de, i, False
            fim = t.find("\n", i) if t[i + 1] == "/" else t.find("*/", i) + 2
            i = de = len(t) if fim < i else fim
        elif t[i] in "\"'`":
            yield de, i, False
            j = i + 1
            while t[j] != t[i]:
                j += 2 if t[j] == "\\" else 1
            yield i, j + 1, True
            i = de = j + 1
        elif t[i] == "/" and re.search(r"[=(,:!&|?\[]\s*$", t[max(0, i - 40):i]):
            # Uma expressão regular: as aspas dela não abrem texto.
            j, classe = i + 1, False
            while t[j] != "/" or classe:
                classe = t[j] == "[" or classe and t[j] != "]"
                j += 2 if t[j] == "\\" else 1
            i = j + 1
        else:
            i += 1
    yield de, len(t), False


def limpo(t):
    """O código com os comentários em branco, e o mesmo tamanho; e onde há texto."""
    codigo, texto = [" "] * len(t), bytearray(len(t))
    for de, ate, aspas in pedacos(t):
        codigo[de:ate] = t[de:ate]
        if aspas:
            texto[de:ate] = b"\1" * (ate - de)
    return "".join(codigo), texto


def partir(codigo, texto, de, separador):
    """Parte a partir de `de`, nos `separador` deste nível, até o fecho que sobra; devolve as partes (de, até) e o fim."""
    partes, inicio, fundo, i = [], de, [], de
    while i < len(codigo):
        c = codigo[i]
        if not texto[i]:
            if c in FECHA:
                fundo.append(FECHA[c])
            elif c in ")]}":
                if not fundo:
                    break
                fundo.pop()
            elif c == separador and not fundo:
                partes.append((inicio, i))
                inicio = i + 1
        i += 1
    if codigo[inicio:i].strip() or partes:
        partes.append((inicio, i))
    return partes, i


def desfechos(e):
    """Os valores que a expressão pode dar: os ramos do `a ? b : c`, ou ela mesma."""
    e = e.strip()
    codigo, texto = limpo(e)
    if codigo.startswith("(") and partir(codigo, texto, 1, "\0")[1] == len(codigo) - 1:
        return desfechos(e[1:-1])
    fundo, pergunta, abertas = 0, -1, 0
    for i, c in enumerate(codigo):
        if texto[i]:
            continue
        fundo += (c in FECHA) - (c in ")]}")
        if fundo:
            continue
        if c == "?" and codigo[i + 1:i + 2] not in ("?", ".") and codigo[i - 1:i] != "?":
            pergunta = i if pergunta < 0 else pergunta
            abertas += 1
        elif c == ":" and pergunta >= 0:
            abertas -= 1
            if abertas == 0:
                return desfechos(e[pergunta + 1:i]) + desfechos(e[i + 1:])
    return [e]


def conferir(nome, t):
    erros, chamadas = [], 0
    codigo, texto = limpo(t)
    for m in re.finditer(r"\b(?:" + "|".join(["avisar", *REPASSAM.get(nome, [])]) + r")\(", codigo):
        if texto[m.start()] or re.search(r"\bfunction\s*$", codigo[max(0, m.start() - 10):m.start()]):
            continue
        chamadas += 1
        onde = f"{nome}:{t.count(chr(10), 0, m.start()) + 1}"
        partes, _ = partir(codigo, texto, m.end(), ",")
        if not partes:
            continue
        tipo = codigo[slice(*partes[1])].strip() if len(partes) > 1 else '"info"'
        const = re.findall(r"\bconst " + re.escape(tipo) + r" = (.+)", codigo[:m.start()]) if (nome, tipo) not in CALCULADOS else []
        for d in desfechos(const[-1] if const else tipo):
            literal = re.fullmatch(r"""(["'])(\w*)\1""", d)
            if literal and literal[2] in TIPOS or (nome, d) in CALCULADOS:
                continue
            erros.append(f"{onde}: o tipo {d} " + ("não existe (ok, info, erro ou acao)" if literal else "é calculado, e não está em CALCULADOS"))
        frase = "".join(c if texto[partes[0][0] + i] else "\n" for i, c in enumerate(codigo[slice(*partes[0])]))
        erros += [f"{onde}: a frase tem {porque}" for ruim, porque in NA_FRASE if ruim in frase]
    return erros, chamadas


def confere_a_si_mesmo():
    """Cada jeito de escrever a chamada, com o erro que tem de aparecer (ou nenhum)."""
    casos = [
        ('S.avisar("Salvo.", "ok")', None),
        ('S.avisar("Confira.", "aviso")', '"aviso" não existe'),
        ('S.avisar("Confira, por favor.",\n        // o tipo\n        "aviso")', '"aviso" não existe'),
        ('S.avisar(d === 0 ? "Bateu, enfim." : f("a", [1, 2]),\n   r.campo === "gerente" ? "info" : "erro", {a: 1})', None),
        ('S.avisar(t, a ? "ok" : b ? "aviso" : "erro")', '"aviso" não existe'),
        ('S.avisar(t, (a?.b ?? "x") === "ok" ? "ok" : "info")', None),
        ('S.avisar(t, tipo)', "é calculado"),
        ('const tipo = a ? "acao" : "ok"\nS.avisar(t, tipo)', None),
        ('const tipo = a ? "aviso" : "ok"\nS.avisar(t, tipo)', '"aviso" não existe'),
        ('S.avisar("Só a frase.")', None),
        ('// S.avisar("Num comentário.", "aviso")', None),
        ('const s = "S.avisar(1, 2)"', None),
        ('const r = t.replace(/["(]/g, "")\nS.avisar(r, "aviso")', '"aviso" não existe'),
        ('S.avisar("A peça \\"" + n + "\\" saiu.", "info")', "aspas retas"),
        ('S.avisar(n + " pendência(s).", "ok")', "plural"),
        ('S.avisar("Corrija o item em rosa.", "erro")', "cor de um tema"),
    ]
    falhas = 0
    for qml, esperado in casos:
        erros, _ = conferir("prova.qml", qml)
        if (esperado is None) != (not erros) or esperado and esperado not in erros[0]:
            falhas += 1
            print(f"A PRÓPRIA CONFERÊNCIA ERROU em {qml!r}: {erros}")
    return falhas


def main():
    if "--confere-a-si-mesmo" in sys.argv:
        return 1 if confere_a_si_mesmo() else 0
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    erros, total = [], confere_a_si_mesmo()
    if total:
        return 1
    for arquivo in sorted([*(raiz / "app/qml").glob("*.qml"), *(raiz / "app/base").glob("*.qml")]):
        e, n = conferir(arquivo.relative_to(raiz).as_posix(), arquivo.read_text(encoding="utf-8"))
        erros += e
        total += n
    # Menos que isso é a conferência que parou de achar as chamadas, e não telas sem avisos.
    if total < 200:
        erros.append(f"só achei {total} chamadas de avisar: a conferência precisa ser revista")
    for e in erros:
        print("REPROVADO", e)
    print(f"{total} chamadas de avisar; {len(erros)} com problema")
    return 1 if erros else 0


if __name__ == "__main__":
    sys.exit(main())
