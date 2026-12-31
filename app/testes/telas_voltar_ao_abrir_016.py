#!/usr/bin/env python3
"""016, revisão 24 (A3): a tela que não consegue abrir o que pediram volta sozinha, com o aviso de erro.

A TelaDevolucao, a TelaPessoa e a TelaOrdem chamam carregar() no Component.onCompleted. Quando o núcleo recusa (a
venda, a pessoa ou a OS não existe mais: um rascunho velho, outro computador que apagou), a tela avisa o erro e chama
janela.voltar(). Dentro do onCompleted de uma tela que acabou de ser empurrada, o StackView recusa o pop ("cannot pop
while already in the process of completing a push"): a pessoa ficava numa tela vazia, sem nada para fazer nela.

Para cada uma, abre a tela com um número que não existe, por cima do Início, e confere:
  - a pilha volta a 1 (TESTE_PILHA:1), o Início à vista;
  - o aviso de erro está à vista, numa pílula do vão com o anel do erro;
  - o registro não tem o "cannot pop".

    RUSTINHO_TELA=:87 python3 app/testes/telas_voltar_ao_abrir_016.py [pasta das fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
from telas_navegacao_casos import PROGRAMA, TELA, Placar, montar_loja  # noqa: E402
from telas_d09 import pilula_no_vao, pilulas_do_vao  # noqa: E402
from telas_tema_0918 import cores_do_tema  # noqa: E402
import tela_virtual  # noqa: E402

# O anel da pílula de erro no tema de início (Dely).
ERRO = cores_do_tema("dely")["roxoVermelhoClaro"].lower()
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]

CASOS = (
    ("TelaDevolucao", {"vendaId": "venda-que-nao-existe"}),
    ("TelaPessoa", {"pessoaId": "pessoa-que-nao-existe"}),
    ("TelaOrdem", {"osId": "os-que-nao-existe"}),
    # Revisão 25 (achado 3): as outras três que avisam e voltam ao não abrir. A TelaVenda carrega no onActivated.
    ("TelaCompra", {"compraId": "compra-que-nao-existe"}),
    ("TelaPeca", {"produtoId": "peca-que-nao-existe"}),
    ("TelaVenda", {"vendaId": "venda-que-nao-existe"}),
)


def esperar(condicao, segundos=10):
    fim = time.time() + segundos
    while time.time() < fim:
        v = condicao()
        if v:
            return v
        time.sleep(0.3)
    return condicao()


def caso(placar, fotos, pasta, tela, props):
    r = placar.abrir(pasta, tela, props, fotos, f"voltar-{tela}")
    try:
        r.entrar("Ana")
        t = esperar(lambda: (lambda tt: tt if any(x == "TESTE_PILHA:1" for _, _, x in tt) else None)(r.textos()), 8)
        t = t or r.textos()
        foto = r.foto("-depois")
        pilha = [x for _, _, x in t if x.startswith("TESTE_PILHA:")]
        placar.ok(f"{tela}: voltou sozinha ao Início ({pilha[-1] if pilha else 'sem TESTE_PILHA'})",
                  pilha and pilha[-1] == "TESTE_PILHA:1", foto)
        erros = lambda tt: [p for p in pilulas_do_vao(tt) if p["cor"] == ERRO]
        t = r.esperar_vao(lambda tt: any(pilula_no_vao(tt, p["frase"]) == "" for p in erros(tt)))
        foto = r.foto("-aviso")
        ditos = [(p["frase"], pilula_no_vao(t, p["frase"])) for p in erros(t)]
        # Uma frase sobre o que se pediu, e não um código do programa.
        placar.ok(f"{tela}: o aviso de erro está no vão, inteiro ({ditos})",
                  len(ditos) == 1 and ditos[0][1] == "" and "nao-existe" not in ditos[0][0], foto)
    finally:
        r.fechar()
    with open(r.saida, errors="replace") as fh:
        recusas = [ln.strip() for ln in fh if "cannot pop" in ln]
    placar.ok(f"{tela}: o registro sem \"cannot pop\"", not recusas, "; ".join(recusas[:2]))


def main():
    placar = Placar()
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-voltar-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-voltar-")
    try:
        montar_loja(pasta)
        for tela, props in CASOS:
            try:
                caso(placar, fotos, pasta, tela, props)
            except Exception as e:
                placar.ok(f"{tela} chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
