#!/usr/bin/env python3
"""016, T081 F5 (revisão 33, R1): a mescla do rascunho (`mesclarRascunho`, Main.qml) não vê conflito onde só a ordem
das chaves muda. A base e o anotado voltam do núcleo com as chaves em ordem alfabética (serde_json sem preserve_order);
o atual vem do `coletar()` da tela, na ordem em que ela monta. Antes, preços, aplicações e veículos iguais pareciam
"mudados lá", e a janelinha "O cadastro mudou" aparecia sem motivo.

A função é tirada do próprio Main.qml (o texto de verdade) e roda no node, que é JavaScript como o do QML:
  1. Preço editado no rascunho, cadastro igual (só a ordem das chaves muda): nenhum conflito, e a ficha fica com o
     preço anotado.
  2. Preço editado no rascunho e mudado de verdade no cadastro: 1 conflito ("precos").
  3. Campo não mexido no rascunho: a ficha fica com o do cadastro.
  4. Veículos da pessoa ({placa, descricao} contra {descricao, placa}), mexidos no rascunho: nenhum conflito.
  5. Objeto aninhado (o fiscal) com a ordem trocada em dois níveis: nenhum conflito.

Sai com 0 (provado), 1 (reprovou) ou 2 (inconclusivo: sem o node ou sem a função no Main.qml).
    python3 app/testes/qml_t081_r1_mescla_ordem.py [raiz do projeto]
"""
import json
import os
import shutil
import subprocess
import sys

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))


def funcao(texto, nome):
    """O texto da função `nome` (de "function nome(" até a chave que fecha), contando as chaves."""
    i = texto.find(f"function {nome}(")
    if i < 0:
        return None
    j = texto.find("{", i)
    nivel = 0
    for k in range(j, len(texto)):
        if texto[k] == "{":
            nivel += 1
        elif texto[k] == "}":
            nivel -= 1
            if nivel == 0:
                return texto[i:k + 1]
    return None


ROTEIRO = r"""
const casos = [];
const conf = (nome, ok, detalhe) => casos.push({ nome, ok, detalhe: detalhe || "" });

// A base e o anotado como o núcleo devolve (chaves em ordem alfabética); o atual como o coletar() monta.
const precoBase = [{ lucro: 30, nome: "Varejo", preco: "10,00", tabela: 1 }];
const precoAnot = [{ lucro: 30, nome: "Varejo", preco: "12,00", tabela: 1 }];
const precoAtual = [{ tabela: 1, nome: "Varejo", lucro: 30, preco: "10,00" }];

let r = mesclarRascunho({ id: 7, nome: "Pastilha", precos: precoBase },
                        { id: 7, nome: "Pastilha", precos: precoAnot },
                        { id: 7, nome: "Pastilha", precos: precoAtual });
conf("1 preço editado, cadastro igual com outra ordem: sem conflito", r.conflitos.length === 0,
     JSON.stringify(r.conflitos.map(c => c.chave)));
conf("1 a ficha fica com o preço anotado", r.ficha.precos[0].preco === "12,00", JSON.stringify(r.ficha.precos));

r = mesclarRascunho({ precos: precoBase }, { precos: precoAnot },
                    { precos: [{ tabela: 1, nome: "Varejo", lucro: 30, preco: "11,00" }] });
conf("2 mudança de verdade nos dois lados: 1 conflito", r.conflitos.length === 1 && r.conflitos[0].chave === "precos",
     JSON.stringify(r.conflitos.map(c => c.chave)));

r = mesclarRascunho({ nome: "A", local: "X" }, { nome: "A", local: "X" }, { nome: "A", local: "Y" });
conf("3 campo não mexido no rascunho fica com o do cadastro", r.ficha.local === "Y" && r.conflitos.length === 0,
     JSON.stringify(r.ficha));

r = mesclarRascunho({ veiculos: [{ descricao: "Gol", placa: "ABC1D23" }] },
                    { veiculos: [{ descricao: "Gol 1.0", placa: "ABC1D23" }] },
                    { veiculos: [{ placa: "ABC1D23", descricao: "Gol" }] });
conf("4 veículos com outra ordem: sem conflito", r.conflitos.length === 0, JSON.stringify(r.conflitos.map(c => c.chave)));

r = mesclarRascunho({ fiscal: { cst: "102", uf: { aliquota: 18, sigla: "SP" } } },
                    { fiscal: { cst: "500", uf: { aliquota: 18, sigla: "SP" } } },
                    { fiscal: { uf: { sigla: "SP", aliquota: 18 }, cst: "102" } });
conf("5 objeto aninhado com outra ordem: sem conflito", r.conflitos.length === 0,
     JSON.stringify(r.conflitos.map(c => c.chave)));

console.log(JSON.stringify(casos));
"""


def main():
    node = shutil.which("node")
    if not node:
        print("? INCONCLUSIVO: sem o node")
        return 2
    with open(os.path.join(RAIZ, "app", "qml", "Main.qml"), encoding="utf-8") as f:
        texto = funcao(f.read(), "mesclarRascunho")
    if not texto:
        print("? INCONCLUSIVO: a função mesclarRascunho não está no Main.qml")
        return 2
    p = subprocess.run([node, "-e", texto + "\n" + ROTEIRO], capture_output=True, text=True, timeout=60)
    if p.returncode != 0:
        print(f"✘ o roteiro não rodou: {p.stderr.strip()[-400:]}")
        return 1
    casos = json.loads(p.stdout.strip().splitlines()[-1])
    errados = 0
    for c in casos:
        print(("✔ " if c["ok"] else "✘ ") + c["nome"] + ("" if c["ok"] else f" ({c['detalhe']})"))
        errados += not c["ok"]
    print(f"RESULTADO: {len(casos) - errados} certos, {errados} errados")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
