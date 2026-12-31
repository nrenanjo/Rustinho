#!/usr/bin/env python3
"""016: o carrinho guardado antes da atualização pede a conferência em Vendas antes de virar orçamento ou venda.

No binário real: guarda um carrinho, marca como antigo (o que a migração 0040 faz), retoma pelos Rascunhos e salva
como orçamento. "Voltar" não grava nada; "Já conferi, continuar" grava um orçamento só.

    RUSTINHO_TELA=:88 python3 app/testes/telas_016_conferir_antigo.py [pasta para as fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_t081_rascunhos as t81  # noqa: E402
import tela_virtual  # noqa: E402

base, RAIZ, TELA, xdo = t81.base, t81.RAIZ, t81.TELA, t81.xdo
FRASE = "Confira em Trocas"


def consultar(pasta, sql):
    c = t81.conexao_db(pasta)
    try:
        r = c.execute(sql).fetchone()
        return r[0] if r else None
    finally:
        c.close()


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-016c-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-016c-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    orcamentos = "SELECT COUNT(*) FROM venda WHERE tipo = 'orcamento'"
    try:
        base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)
        codigo = str(consultar(pasta, "SELECT codigo FROM produto WHERE ativo = 1 LIMIT 1"))
        r = t81.Rustinho(pasta, "TelaVender", {}, fotos, "1-guardar")
        try:
            r.entrar("Ana")
            ok("abriu Vender", r.esperar(lambda: r.tem("Total a pagar")))
            time.sleep(0.4)
            xdo("type", "--delay", "30", codigo)
            xdo("key", "Return")
            ok("o carrinho ficou guardado", r.esperar(lambda: r.tem("Guardado às"), 8), r.foto("-guardado"))
        finally:
            r.fechar()

        c = t81.conexao_db(pasta)
        c.create_function("rustinho_id", 0, lambda: str(uuid.uuid4()))
        c.execute("UPDATE trabalho SET exige_conferencia = 1 WHERE tipo = 'venda'")
        c.close()
        antes = consultar(pasta, orcamentos)

        r = t81.Rustinho(pasta, "TelaInicio", {}, fotos, "2-retomar")
        try:
            r.entrar("Ana")
            ok("Início", r.esperar(lambda: r.tem_exato("Vender / Receber")))
            ok("abriu os Rascunhos", r.abrir_rascunhos())
            ok("o carrinho aparece", r.esperar(lambda: r.tem_exato("Continuar"), 8), r.foto("-lista"))
            r.clicar("Continuar")
            ok("o carrinho reabriu", r.esperar(lambda: r.tem("Total a pagar"), 8), r.foto("-reaberto"))
            time.sleep(0.8)
            # Esvaziar e montar de novo não pode tirar a exigência (rev016-codigo-8 2.1).
            t = r.textos_para_clicar()
            # A lixeira fica na altura do desconto do item, separado do desconto na venda.
            alvo = [(x + w - 42, dy) for x, y, w, h in base.geos_de(t, "listaDoCarrinho")
                    for dx, dy, s in t if s == "R$ ou %" and x < dx < x + w and y < dy < y + h]
            ok("achou a linha do item", len(alvo) == 1, r.foto("-linha"))
            if len(alvo) == 1:
                xdo("mousemove", str(alvo[0][0]), str(alvo[0][1]), "click", "1")
            ok("o carrinho ficou vazio", r.esperar(lambda: r.tem("Carrinho vazio") and not r.tem("Guardado às")
               and not r.tem("Rascunho retomado") and consultar(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' "
               "AND situacao = 'aberto'") == 0, 8), r.foto("-vazio"))
            time.sleep(1.0)
            xdo("type", "--delay", "30", codigo)
            xdo("key", "Return")
            ok("a peça voltou ao carrinho e foi guardada", r.esperar(lambda: r.tem("Guardado às"), 8),
               r.foto("-de-novo"))
            time.sleep(0.8)
            xdo("key", "F6")
            ok("janelinha do orçamento", r.esperar(lambda: r.tem("Salvar e imprimir"), 6), r.foto("-orcamento"))
            # Uma edição que chegou de outro caixa com a tela aberta: "Voltar" não pode passar por cima dela.
            c = t81.conexao_db(pasta)
            c.create_function("rustinho_id", 0, lambda: str(uuid.uuid4()))
            c.execute("UPDATE trabalho SET titulo = 'Editado no outro caixa' WHERE tipo = 'venda'")
            c.close()
            r.clicar("Salvar e imprimir")
            ok("o aviso de conferência aparece",
               r.esperar(lambda: r.tem(FRASE) and r.tem_exato("Já conferi, continuar") and r.tem_exato("Voltar"), 6),
               r.foto("-aviso"))
            # Há outros "Voltar" na tela (as setas): o do aviso está na linha do "Já conferi".
            vistos = r.textos_para_clicar()
            linha = next((y for _, y, t in vistos if t == "Já conferi, continuar"), -100)
            x, y = next(((x, y) for x, y, t in vistos if t == "Voltar" and abs(y - linha) < 12), (0, 0))
            xdo("mousemove", str(int(x)), str(int(y)), "click", "1")
            ok("Voltar fecha o aviso", r.esperar(lambda: not r.tem(FRASE), 6), r.foto("-voltou"))
            ok("e nada foi gravado", consultar(pasta, orcamentos) == antes)
            titulo = consultar(pasta, "SELECT titulo FROM trabalho WHERE tipo = 'venda' AND situacao = 'aberto'")
            ok(f"nem a edição recebida foi sobrescrita ({titulo})", titulo == "Editado no outro caixa")
            r.clicar("Salvar e imprimir")
            ok("o aviso volta na nova tentativa", r.esperar(lambda: r.tem(FRASE), 6), r.foto("-aviso-2"))
            r.clicar("Já conferi, continuar")
            ok("depois de conferir, o orçamento é salvo, um só",
               r.esperar(lambda: consultar(pasta, orcamentos) == antes + 1, 10), r.foto("-salvo"))
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        xvfb.wait(timeout=20)
        shutil.rmtree(pasta, ignore_errors=True)
    print("fotos:", fotos)
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
