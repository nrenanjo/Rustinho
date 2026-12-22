#!/usr/bin/env python3
"""016 T095 (análise 37, achado 5): a contagem do fechamento anotada para um caixa que continua aberto em outro
computador NÃO sai dos Rascunhos; só sai quando aquele caixa foi fechado.

No binário real (Qt/QML em Xvfb):
  1. Ana abre o fechamento do caixa e digita a contagem; a contagem fica guardada nos Rascunhos; o Rustinho fecha.
  2. Por fora, aquele caixa passa a ser de outro computador, ainda aberto (como a contagem que chega pela troca).
  3. Ana continua a contagem pelos Rascunhos: o aviso diz que o caixa continua aberto em outro computador e a contagem
     FICA nos Rascunhos (antes da T095: "Este caixa já foi fechado" e a contagem era apagada).
  4. Por fora, aquele caixa é fechado. Ana continua de novo: "Este caixa já foi fechado" e a contagem sai.

Saída: 0 aprovado, 1 reprovado, 2 INCONCLUSIVO (o preparo não chegou ao ponto de conferir).

    RUSTINHO_TELA=:88 python3 app/testes/telas_t095_caixa_outro_computador.py [pasta para as fotos]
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
AVISO_ABERTO = ("Esta contagem é de um caixa que continua aberto em outro computador. "
                "Ela fica nos Rascunhos para fechar lá.")
AVISO_FECHADO = "Este caixa já foi fechado. A contagem anotada saiu dos Rascunhos."


class Inconclusivo(Exception):
    pass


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
        tx = limpos(rr.textos())
        if cond(tx) or time.monotonic() > fim:
            return tx
        time.sleep(0.4)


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


def abertos(pasta):
    return banco(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'caixa' AND situacao = 'aberto'")[0][0]


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t095-")
    os.makedirs(fotos, exist_ok=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t095-")
    resultado = 2
    try:
        if xvfb.poll() is not None:
            print(f"? o Xvfb não abriu na tela {TELA}: INCONCLUSIVO")
        else:
            resultado = rodar(pasta, fotos)
    except Inconclusivo as e:
        print(f"? {e}: INCONCLUSIVO")
        resultado = 2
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


def continuar_pelos_rascunhos(pasta, fotos, nome):
    """Abre o Início, os Rascunhos e o Continuar do fechamento; devolve (Rustinho aberto, textos)."""
    rr = u.Rustinho(pasta, "TelaInicio", {}, fotos, nome)
    rr.entrar("Ana")
    esperar(rr, lambda tx: "Rascunhos" in tx)
    if not abrir_rascunhos(rr):
        foto = rr.foto("-inicio")
        rr.fechar()
        raise Inconclusivo(f"a pílula Rascunhos não ficou visível para o clique ({nome}, foto {foto})")
    tx = esperar(rr, lambda tx: "Continuar" in tx and any("Fechamento do" in s for s in tx))
    if not ("Continuar" in tx and any("Fechamento do" in s for s in tx)):
        foto = rr.foto("-rascunhos")
        rr.fechar()
        raise Inconclusivo(f"a contagem não está nos Rascunhos ({nome}, foto {foto})")
    rr.clicar("Continuar")
    return rr


def rodar(pasta, fotos):
    base.montar_loja(pasta)
    erros = ""

    # 1. A contagem anotada.
    rr = u.Rustinho(pasta, "TelaCaixa", {}, fotos, "t095a")
    try:
        rr.entrar("Ana")
        tx = esperar(rr, lambda tx: "Fechar caixa" in tx or "Abrir caixa" in tx)
        if "Fechar caixa" not in tx and "Abrir caixa" in tx:
            rr.clicar("Abrir caixa")
            tx = esperar(rr, lambda tx: "Fechar caixa" in tx)
        if "Fechar caixa" not in tx:
            raise Inconclusivo(f"o caixa não ficou aberto (foto {rr.foto('-caixa')})")
        rr.clicar("Fechar caixa")
        tx = esperar(rr, lambda tx: "Dinheiro contado" in tx)
        if "Dinheiro contado" not in tx:
            raise Inconclusivo(f"a janelinha do fechamento não abriu (foto {rr.foto('-fechar')})")
        time.sleep(0.6)
        base.xdo("type", "--delay", "60", "12345")
        fim = time.monotonic() + 10
        while time.monotonic() < fim and abertos(pasta) != 1:
            time.sleep(0.4)
        rr.foto("-contagem")
        if abertos(pasta) != 1:
            raise Inconclusivo("a contagem não ficou guardada nos Rascunhos")
    finally:
        rr.fechar()
        erros += open(rr.saida, errors="replace").read()
    alvo = banco(pasta, "SELECT alvo_id FROM trabalho WHERE tipo = 'caixa' AND situacao = 'aberto'")[0][0]
    if not alvo or not banco(pasta, "SELECT COUNT(*) FROM caixa_sessao WHERE id = ? AND fechado_em IS NULL", alvo)[0][0]:
        raise Inconclusivo(f"a contagem guardada não aponta para um caixa aberto ({alvo!r})")
    estado_antes = banco(pasta, "SELECT estado_json FROM trabalho WHERE tipo = 'caixa' AND situacao = 'aberto'")[0][0]
    if "123" not in estado_antes:
        raise Inconclusivo(f"a contagem guardada não tem o valor digitado ({estado_antes[:200]!r})")

    # 2. Aquele caixa passa a ser de outro computador, ainda aberto.
    tema.por_fora(pasta, f"UPDATE caixa_sessao SET dispositivo = 'outro-computador-t095' WHERE id = '{alvo}';")

    certo = True

    def ok(nome_c, cond, foto=""):
        nonlocal certo
        print(("✔ " if cond else "✘ ") + nome_c + ("" if cond else f" (foto {foto})"), flush=True)
        certo &= bool(cond)

    # 3. Continuar: o caixa continua aberto lá; a contagem fica.
    rr = continuar_pelos_rascunhos(pasta, fotos, "t095b")
    try:
        tx = esperar(rr, lambda tx: AVISO_ABERTO in tx or AVISO_FECHADO in tx, 12)
        foto = rr.foto("-aberto-la")
        ok("o aviso diz que o caixa continua aberto em outro computador", AVISO_ABERTO in tx, foto)
        ok("e não diz que o caixa foi fechado", AVISO_FECHADO not in tx, foto)
        time.sleep(1.5)
        ok(f"a contagem continua nos Rascunhos ({abertos(pasta)})", abertos(pasta) == 1)
    finally:
        rr.fechar()
        erros += open(rr.saida, errors="replace").read()
    contado = banco(pasta, "SELECT estado_json FROM trabalho WHERE tipo = 'caixa' AND situacao = 'aberto'")
    ok("a contagem guardada continua igual (a tela não gravou por cima)", bool(contado) and contado[0][0] == estado_antes)

    # 4. Aquele caixa é fechado lá: agora a contagem sai.
    tema.por_fora(pasta, f"UPDATE caixa_sessao SET fechado_em = '2026-12-13T01:00:00Z' WHERE id = '{alvo}';")
    try:
        rr = continuar_pelos_rascunhos(pasta, fotos, "t095c")
    except Inconclusivo as e:
        if certo:
            raise
        # Já reprovou acima: se a contagem sumiu dos Rascunhos por causa do próprio defeito, a etapa 4 não tem o que
        # conferir, e o resultado continua REPROVADO, não vira INCONCLUSIVO (a37g, 14/12: a sabotagem dava 2).
        print(f"? a etapa 4 não pôde ser conferida: {e} (consequência do que já reprovou)", flush=True)
        return 1
    try:
        tx = esperar(rr, lambda tx: AVISO_ABERTO in tx or AVISO_FECHADO in tx, 12)
        foto = rr.foto("-fechado-la")
        ok("com o caixa fechado, o aviso diz que ele já foi fechado", AVISO_FECHADO in tx, foto)
        fim = time.monotonic() + 6
        while time.monotonic() < fim and abertos(pasta):
            time.sleep(0.4)
        ok(f"e a contagem sai dos Rascunhos ({abertos(pasta)})", abertos(pasta) == 0)
    finally:
        rr.fechar()
        erros += open(rr.saida, errors="replace").read()
    ok("nenhum TypeError/ReferenceError no registro do Qt",
       not any(e in erros for e in ("TypeError", "ReferenceError")))
    return 0 if certo else 1


if __name__ == "__main__":
    main()
