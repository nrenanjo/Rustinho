#!/usr/bin/env python3
"""As perguntas que a seta e o Esc abrem na venda estão nas listas dos roteiros de tela, e o manual cita perguntas que
existem e não promete do Enter mais do que as janelinhas fazem.

- `JANELINHAS` (telas_seta_esc.py e validacao_visual_0918.py) é como o roteiro reconhece que uma pergunta abriu. Com um
  título fora da lista, ele acha que a tela não perguntou nada. Vale para a venda do computador e para a cópia do
  Android, que ainda pergunta "Limpar esta venda?".
- As perguntas citadas em "Enter sem susto", no MANUAL.md, são títulos de perguntas das telas do computador, e todas
  têm o Anotar.
- O Enter aperta o botão em foco (Botao) e confirma nas perguntas com motivo (PerguntaMotivo): o manual avisa dos dois
  casos e não diz que o Enter "nunca" faz algo. O comportamento está em qml_t019_alteracoes (test_enter_nas_perguntas).

Só lê os arquivos (a CI roda como os outros `estatico_*.py`).

    python3 app/testes/estatico_perguntas_de_saida.py [raiz do projeto]
"""
import ast
import glob
import os
import re
import sys

LISTAS = ("telas_seta_esc.py", "validacao_visual_0918.py")
VENDAS = ("app/qml/TelaVender.qml", "android/rust/qml/TelaVender.qml")
PERGUNTA = re.compile(r'\bconfirmar\w*\(\s*"([^"\n]+)"')
COM_ANOTAR = re.compile(r'\bconfirmarDescarteOuAnotar\(\s*"([^"\n]+)"')


def ler(raiz, caminho):
    with open(os.path.join(raiz, caminho), encoding="utf-8") as f:
        return f.read()


def sem_comentarios(qml):
    return "\n".join(l for l in qml.splitlines() if not l.lstrip().startswith("//"))


def perguntas_do_esc(qml):
    """Os títulos das perguntas do aoEsc da tela (a função acaba na chave com o recuo dela)."""
    m = re.search(r"^( *)function aoEsc\(.*?^\1\}", sem_comentarios(qml), re.S | re.M)
    return PERGUNTA.findall(m.group(0)) if m else []


def janelinhas(py):
    for no in ast.parse(py).body:
        if isinstance(no, ast.Assign) and any(getattr(a, "id", "") == "JANELINHAS" for a in no.targets):
            return ast.literal_eval(no.value)
    return None


def promessas_do_enter(raiz, texto, citadas, com_anotar):
    """O que o trecho do manual diz do Enter, contra o que o botão e a pergunta com motivo fazem."""
    erros = [f"MANUAL.md: diz que \"{t}\" tem o Anotar, e nenhuma tela a abre com ele" for t in citadas if t not in com_anotar]
    if "Keys.onReturnPressed: botao.clicked()" in sem_comentarios(ler(raiz, "app/qml/Botao.qml")):
        if re.search(r"\bnunca\b", texto):
            erros.append("MANUAL.md: promete que o Enter \"nunca\" faz algo, e ele aperta o botão em foco")
        if "Se o Tab chegar ao **Descartar**, o Enter descarta" not in texto:
            erros.append("MANUAL.md: não avisa que, com o Tab no Descartar, o Enter descarta")
    if "onConfirmado: motivo.confirmar()" in sem_comentarios(ler(raiz, "app/qml/PerguntaMotivo.qml")):
        if not re.search(r"\*\*motivo\*\*[^.]*o Enter[^.]*confirma", texto):
            erros.append("MANUAL.md: não avisa que o Enter confirma nas perguntas que pedem o motivo")
    return erros


def main():
    raiz = sys.argv[1] if len(sys.argv) > 1 else os.path.normpath(os.path.join(os.path.dirname(__file__), "..", ".."))
    erros = []
    esperadas = []
    for venda in VENDAS:
        titulos = perguntas_do_esc(ler(raiz, venda))
        if not titulos:
            erros.append(f"{venda}: não achei a pergunta do aoEsc (a conferência precisa ser revista)")
        esperadas += [(venda, t) for t in titulos]
    for arquivo in LISTAS:
        lista = janelinhas(ler(raiz, "app/testes/" + arquivo))
        if not lista:
            erros.append(f"{arquivo}: não achei a lista JANELINHAS (a conferência precisa ser revista)")
            continue
        erros += [f"{arquivo}: falta \"{t}\" em JANELINHAS ({venda} pergunta isso)"
                  for venda, t in esperadas if t not in lista]
    trecho = re.search(r"^  - \*\*Enter sem susto:\*\*.*?(?=^  - )", ler(raiz, "MANUAL.md"), re.S | re.M)
    texto = re.sub(r"\s+", " ", trecho.group(0)) if trecho else ""
    citadas = re.findall(r'"([^"]+\?)"', texto)
    if not citadas:
        erros.append("MANUAL.md: não achei as perguntas de \"Enter sem susto\" (a conferência precisa ser revista)")
    das_telas, com_anotar = set(), set()
    for arquivo in glob.glob(os.path.join(raiz, "app", "qml", "*.qml")):
        qml = sem_comentarios(ler(raiz, arquivo))
        das_telas.update(PERGUNTA.findall(qml))
        com_anotar.update(COM_ANOTAR.findall(qml))
    erros += [f"MANUAL.md: cita \"{t}\", que nenhuma tela pergunta" for t in citadas if t not in das_telas]
    erros += promessas_do_enter(raiz, texto, citadas, com_anotar)
    for e in erros:
        print("✘", e)
    if not erros:
        print("✔ perguntas da venda nas duas listas:", ", ".join(t for _, t in esperadas))
        print("✔ perguntas do manual que existem:", ", ".join(citadas))
    print("RESULTADO:", "APROVADO" if not erros else "REPROVADO")
    sys.exit(1 if erros else 0)


if __name__ == "__main__":
    main()
