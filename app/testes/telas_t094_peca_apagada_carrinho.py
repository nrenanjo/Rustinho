#!/usr/bin/env python3
"""016 T094 (análise 37, achado 3; D-T094 do dono, 13/12: "Pedir outra peça"): o carrinho guardado com uma peça que
foi apagada depois. Ao continuar a venda, o Rustinho avisa que a peça foi apagada e a tira do carrinho; nada é vendido.

No binário real (Qt/QML em Xvfb):
  1. Ana põe uma peça no carrinho e o carrinho fica guardado ("Guardado às"); o Rustinho fecha.
  2. A peça é apagada por fora (desativada e com a marca `produto_apagado`, como o `apagar` faz com a peça que tem
     história: o carrinho guardado conta como história).
  3. Ana volta, abre os Rascunhos e continua o carrinho: o aviso diz o nome da peça e que ela saiu do carrinho; o
     rascunho sai dos abertos (o carrinho ficou vazio) e nenhuma venda foi gravada com a peça.

Saída: 0 aprovado, 1 reprovado, 2 INCONCLUSIVO (o preparo não chegou ao ponto de conferir).

    RUSTINHO_TELA=:88 python3 app/testes/telas_t094_peca_apagada_carrinho.py [pasta para as fotos]
"""
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":88")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA


def banco(pasta, sql, *args):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=20)
    try:
        return c.execute(sql, args).fetchall()
    finally:
        c.close()


def limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def esperar(rr, cond, segundos=10.0):
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if cond(limpos(t)) or time.monotonic() > fim:
            return limpos(t)
        time.sleep(0.4)


def tem(tx, pedaco):
    s = base.simples(pedaco)
    return any(s in base.simples(x) for x in tx)


def abrir_rascunhos(rr, voltas=8):
    """Abre a tela dos Rascunhos pela pílula do Início. A pílula é a última da grade: com o aviso da queda e o
    alerta do encerramento, ela fica abaixo da parte visível da janela de teste (1280×760), e um clique na posição
    dela cairia fora da janela (a37b, 14/12). Rola o Início com a roda do mouse até a pílula ficar visível e parada, e
    só então clica (como o abrir_rascunhos do telas_dev1c_recuperacao.py)."""
    antes = None
    for _ in range(voltas):
        _, _, _, altura = tema.janela_do_rustinho()
        pos = [(x, y) for x, y, t in rr.textos() if t == "Rascunhos"]
        if pos and 0 < pos[0][1] < altura - 20:
            if pos[0] == antes:
                px, py = rr.ponto(*pos[0])
                base.xdo("mousemove", str(px), str(py), "click", "1")
                return True
            antes = pos[0]
            time.sleep(0.4)
            continue
        antes = None
        px, py = rr.ponto(640, 400)
        base.xdo("mousemove", str(px), str(py))
        base.xdo("click", "--repeat", "8", "--delay", "40", "5")
        time.sleep(0.6)
    return False


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t094-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t094-")
    resultado = 2
    try:
        if xvfb.poll() is not None:
            print(f"? o Xvfb não abriu na tela {TELA}: INCONCLUSIVO")
        else:
            resultado = rodar(pasta, fotos)
    except Exception as e:  # noqa: BLE001  (um tropeço do preparo nunca vira aprovação)
        print(f"? o roteiro parou: {e!r}: INCONCLUSIVO")
        resultado = 2
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
        shutil.rmtree(pasta, ignore_errors=True)
    print("RESULTADO:", {0: "APROVADO", 1: "REPROVADO"}.get(resultado, "INCONCLUSIVO"))
    sys.exit(resultado)


def rodar(pasta, fotos):
    base.montar_loja(pasta)
    linha = banco(pasta, "SELECT id, codigo, nome FROM produto WHERE ativo = 1 AND codigo <> '' ORDER BY codigo LIMIT 1")
    if not linha:
        print("? a loja de teste não tem peça ativa com código: INCONCLUSIVO")
        return 2
    pid, codigo, nome = linha[0]
    estoque_antes = banco(pasta, "SELECT COUNT(*) FROM estoque_movimento WHERE produto_id = ?", pid)[0][0]
    # A loja de teste já vende a peça (o povoar vende o Filtro de óleo duas vezes): conta-se a diferença, não o
    # total (a37g, 14/12: dava 2 vendas e reprovava sem defeito do programa).
    vendidos_antes = banco(pasta, "SELECT COUNT(*) FROM venda_item WHERE produto_id = ?", pid)[0][0]

    # 1. O carrinho guardado com a peça.
    rr = u.Rustinho(pasta, "TelaVender", {}, fotos, "t094a")
    try:
        rr.entrar("Ana")
        if not tem(esperar(rr, lambda tx: tem(tx, "Total a pagar")), "Total a pagar"):
            print(f"? a tela Vender não abriu (foto {rr.foto('-vender')}): INCONCLUSIVO")
            return 2
        time.sleep(0.4)
        base.xdo("type", "--delay", "30", str(codigo))
        base.xdo("key", "Return")
        tx = esperar(rr, lambda tx: tem(tx, "Guardado às") and tem(tx, nome))
        if not (tem(tx, "Guardado às") and tem(tx, nome)):
            print(f"? a peça {nome!r} não entrou no carrinho guardado (foto {rr.foto('-carrinho')}): INCONCLUSIVO")
            return 2
        rr.foto("-carrinho")
    finally:
        rr.fechar()
        erros_a = open(rr.saida, errors="replace").read()
    abertos = banco(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND situacao = 'aberto'")[0][0]
    if abertos != 1:
        print(f"? o carrinho não ficou guardado no banco ({abertos} rascunhos de venda abertos): INCONCLUSIVO")
        return 2

    # 2. A peça é apagada por fora.
    tema.por_fora(pasta, f"UPDATE produto SET ativo = 0, codigo_barras = '' WHERE id = '{pid}';"
                         f"INSERT INTO produto_apagado (produto_id, em, por) VALUES ('{pid}', '2026-12-13T00:00:00Z', NULL);")
    if banco(pasta, "SELECT COUNT(*) FROM produto_apagado WHERE produto_id = ?", pid)[0][0] != 1:
        print("? a marca de peça apagada não foi gravada: INCONCLUSIVO")
        return 2

    # 3. Continuar o carrinho pelos Rascunhos.
    certo = True

    def ok(nome_c, cond, foto=""):
        nonlocal certo
        print(("✔ " if cond else "✘ ") + nome_c + ("" if cond else f" (foto {foto})"), flush=True)
        certo &= bool(cond)

    rr = u.Rustinho(pasta, "TelaInicio", {}, fotos, "t094b")
    try:
        rr.entrar("Ana")
        esperar(rr, lambda tx: "Rascunhos" in tx)
        if not abrir_rascunhos(rr):
            print(f"? a pílula Rascunhos não ficou visível para o clique (foto {rr.foto('-inicio')}): INCONCLUSIVO")
            return 2
        tx = esperar(rr, lambda tx: "Continuar" in tx and tem(tx, "Carrinho (1 item"))
        if not ("Continuar" in tx and tem(tx, "Carrinho (1 item")):
            print(f"? o carrinho guardado não está nos Rascunhos (foto {rr.foto('-rascunhos')}): INCONCLUSIVO")
            return 2
        rr.clicar("Continuar")
        aviso = f"A peça \"{nome}\" foi apagada e saiu do carrinho."
        tx = esperar(rr, lambda tx: aviso in tx, 12)
        foto = rr.foto("-continuado")
        ok("ao continuar, o aviso diz o nome da peça apagada e que ela saiu do carrinho", aviso in tx, foto)
        ok("a tela de vender abriu com o carrinho vazio (sem 'Carrinho (1 item')",
           tem(tx, "Total a pagar") and not tem(tx, "Carrinho (1 item"), foto)
        # O carrinho vazio tira o rascunho dos abertos (guardarRascunhoAgora, 600 ms depois).
        fim = time.monotonic() + 8
        while time.monotonic() < fim and banco(
                pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND situacao = 'aberto'")[0][0]:
            time.sleep(0.4)
        abertos = banco(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'venda' AND situacao = 'aberto'")[0][0]
        ok(f"o carrinho vazio saiu dos Rascunhos abertos ({abertos})", abertos == 0)
    finally:
        rr.fechar()
        erros_b = open(rr.saida, errors="replace").read()
    vendidos = banco(pasta, "SELECT COUNT(*) FROM venda_item WHERE produto_id = ?", pid)[0][0]
    estoque = banco(pasta, "SELECT COUNT(*) FROM estoque_movimento WHERE produto_id = ?", pid)[0][0]
    ok(f"nenhuma venda nem movimento de estoque com a peça apagada ({vendidos} = {vendidos_antes}, "
       f"{estoque} = {estoque_antes})",
       vendidos == vendidos_antes and estoque == estoque_antes)
    ok("nenhum TypeError/ReferenceError no registro do Qt",
       not any(e in erros_a + erros_b for e in ("TypeError", "ReferenceError")))
    return 0 if certo else 1


if __name__ == "__main__":
    main()
