#!/usr/bin/env python3
"""T081 F1, item 2 (0.9.20, dono 09/12, "nada se perde"): o guardado sozinho na devolução, nas etiquetas e na contagem
do fechamento do caixa.

No binário real (Qt/QML em Xvfb), na loja de teste (caixa aberto, venda da pastilha no Pix):
  A. Devolução: "Devolver tudo" e o motivo "Peça errada" ficam guardados sozinhos; o Rustinho morre (SIGKILL); nos
     Rascunhos, Continuar reabre a devolução com o motivo e a peça marcada; "Devolver" grava e o rascunho sai.
  B. Etiquetas: aberta pela peça, a pessoa soma outra peça pelo código; fica guardado; morte; Continuar reabre a
     lista com as duas; Esc → Descartar descarta (o rascunho sai).
  C. Caixa: "Fechar caixa", a pessoa digita o dinheiro contado; fica guardado; morte; Continuar reabre a janelinha de
     fechar com o valor; "Fechar e imprimir" → "Fechar o caixa" fecha e o rascunho sai.
Antes (o núcleo sem os tipos novos): nada fica guardado e o "Guardado às" não aparece.

    RUSTINHO_TELA=:95 python3 app/testes/telas_t081_guardar_mais.py [pasta para as fotos]
"""
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_navegacao_casos as nav  # noqa: E402
import tela_virtual  # noqa: E402

TELA = nav.TELA
CABECALHO = "Fichas guardadas para terminar depois"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def matar(r):
    os.kill(r.p.pid, signal.SIGKILL)
    r.p.wait(5)


def rascunhos(pasta, tipo, situacao="aberto"):
    return nav.ler(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = ? AND situacao = ?", tipo, situacao)[0][0]


def estado(pasta, tipo):
    linhas = nav.ler(pasta, "SELECT estado_json FROM trabalho WHERE tipo = ? AND situacao = 'aberto'", tipo)
    return linhas[0][0] if linhas else ""


def continuar(placar, r, nome):
    ok = placar.ok
    r.entrar("Ana")
    ok(f"{nome}: os Rascunhos mostram o rascunho", r.esperar(lambda: r.tem(CABECALHO) and r.tem_igual("Continuar"), 10),
       r.foto("-rascunhos"))
    r.clicar("Continuar")
    time.sleep(1.2)


def clicar_devolver(r):
    """O botão fica fixo no cabeçalho da aba Como devolver."""
    anterior = None
    for _ in range(25):
        textos = r.textos_para_clicar()
        topo = r._geo(textos, "acoesDoTopo")
        janela = r._geo(textos, "Main")
        if not topo or not janela:
            return False
        botoes = [m["retangulo"] for m in r._medidas_toque(textos)
                  if m["tipo"] == "botao" and m["nome"] == "Devolver" and m["ativo"]]
        if len(botoes) == 1:
            x, y, w, h = botoes[0]
            # GEO mede o topo em pixels inteiros, TOQUE informa até décimos de pixel.
            if w > 0 and h > 0 and all(round(x) >= ax and round(y) >= ay and round(x + w) <= ax + aw
                                       and round(y + h) <= ay + ah for ax, ay, aw, ah in (topo, janela)):
                if anterior == botoes[0]:
                    r.clicar_em(round(x + w / 2), round(y + h / 2))
                    return True
                anterior = botoes[0]
                time.sleep(0.2)
                continue
        anterior = None
        time.sleep(0.25)
    return False


def roteiro(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081g-")
    try:
        nav.montar_loja(pasta)
        venda = nav.ler(pasta, """SELECT v.id FROM venda v JOIN venda_item i ON i.venda_id = v.id
                                  JOIN produto p ON p.id = i.produto_id
                                  WHERE p.nome = 'Pastilha de freio' AND v.situacao = 'concluida'""")[0][0]
        pastilha = nav.ler(pasta, "SELECT id FROM produto WHERE nome = 'Pastilha de freio'")[0][0]
        filtro, codigo_filtro = nav.ler(pasta, "SELECT id, codigo FROM produto WHERE nome = 'Filtro de óleo'")[0]
        devolvidas_antes = nav.ler(pasta, "SELECT COUNT(*) FROM devolucao")[0][0]

        # A. Devolução.
        r = placar.abrir(pasta, "TelaDevolucao", {"vendaId": venda}, fotos, "t081g-A1-devolucao")
        try:
            r.entrar("Ana")
            ok("A. abriu a devolução", r.esperar(lambda: r.tem("Devolução da venda"), 15), r.foto("-abriu"))
            time.sleep(0.8)
            r.clicar("Devolver tudo")
            ok("A. ficou guardado sozinho ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 10), r.foto("-guardado"))
            # O motivo muda de lugar quando o aviso sai e vai na gravação seguinte (0,6 s depois).
            ok("A. um clique no preto fecha o aviso de guardado", r.fechar_temporario("Guardado às"), r.foto("-fechou"))
            ok("A. escolhe o motivo na aba Como devolver",
               r.clicar("Como devolver") and r.esperar(lambda: r.tem_igual("Peça errada")) and r.clicar("Peça errada"),
               r.foto("-motivo"))
            ok("A. no banco, o rascunho da devolução com o motivo",
               r.esperar(lambda: "Peça errada" in estado(pasta, "devolucao"), 10))
            matar(r)
        finally:
            r.fechar()
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081g-A2-continuar", medir_toque=True)
        try:
            continuar(placar, r, "A")
            ok("A. Continuar reabre a devolução", r.esperar(lambda: r.tem("Devolução da venda"), 10), r.foto("-reabriu"))
            ok("A. com a peça marcada (Com defeito à vista)", r.tem("Com defeito"))
            ok("A. com o motivo anotado", r.clicar("Como devolver")
               and r.esperar(lambda: len(r.onde("Peça errada")) >= 2) and r.tem_igual("Peça errada"), r.foto("-motivo"))
            ok("A. o botão Devolver ficou inteiro e recebeu o clique", clicar_devolver(r))
            ok("A. devolveu", r.esperar(lambda: r.tem("Devolução feita"), 10), r.foto("-devolveu"))
            ok("A. a devolução foi gravada", nav.ler(pasta, "SELECT COUNT(*) FROM devolucao")[0][0] == devolvidas_antes + 1)
            ok("A. o rascunho saiu", rascunhos(pasta, "devolucao") == 0)
        finally:
            r.fechar()

        # B. Etiquetas.
        r = placar.abrir(pasta, "TelaEtiquetas", {"produtoId": pastilha}, fotos, "t081g-B1-etiquetas")
        try:
            r.entrar("Ana")
            ok("B. abriu as etiquetas com a pastilha", r.esperar(lambda: r.tem("Pastilha de freio"), 15), r.foto("-abriu"))
            time.sleep(1.5)
            ok("B. só abrir não guarda nada", rascunhos(pasta, "etiquetas") == 0)
            xdo("type", "--delay", "60", codigo_filtro)
            xdo("key", "Return")
            ok("B. somou o filtro", r.esperar(lambda: r.tem("Filtro de óleo"), 8), r.foto("-somou"))
            ok("B. ficou guardado sozinho ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 10), r.foto("-guardado"))
            # Só a lista que vai para a impressão: o rascunho leva também a lista de partida (`baseEtiquetas`).
            itens = json.loads(estado(pasta, "etiquetas") or "{}").get("itens", [])
            ok("B. no banco, as duas peças, uma etiqueta de cada",
               sorted((i["produtoId"], str(i["quantidade"])) for i in itens) == sorted([(pastilha, "1"), (filtro, "1")]),
               repr(itens))
            matar(r)
        finally:
            r.fechar()
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081g-B2-continuar")
        try:
            continuar(placar, r, "B")
            ok("B. Continuar reabre a lista com as duas peças",
               r.esperar(lambda: r.tem("Pastilha de freio") and r.tem("Filtro de óleo"), 10), r.foto("-reabriu"))
            xdo("key", "Escape")
            ok("B. Esc pergunta (Anotar e Descartar)", r.esperar(lambda: r.tem_igual("Anotar") and r.tem_igual("Descartar"), 6),
               r.foto("-pergunta"))
            r.clicar("Descartar")
            time.sleep(1)
            ok("B. descartou: nenhum rascunho aberto", rascunhos(pasta, "etiquetas") == 0)
            ok("B. nada das etiquetas ficou na tabela", nav.ler(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'etiquetas'")[0][0] == 0)
        finally:
            r.fechar()

        # C. A contagem do fechamento do caixa.
        r = placar.abrir(pasta, "TelaCaixa", {}, fotos, "t081g-C1-caixa")
        try:
            r.entrar("Ana")
            ok("C. abriu o caixa", r.esperar(lambda: r.tem_igual("Fechar caixa"), 15), r.foto("-abriu"))
            r.clicar("Fechar caixa")
            ok("C. abriu a janelinha de fechar", r.esperar(lambda: r.tem("Dinheiro contado"), 6))
            time.sleep(0.5)
            xdo("type", "--delay", "60", "123,45")
            ok("C. ficou guardado sozinho ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 10), r.foto("-guardado"))
            ok("C. no banco, o contado", "123,45" in estado(pasta, "caixa"))
            matar(r)
        finally:
            r.fechar()
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081g-C2-continuar")
        try:
            continuar(placar, r, "C")
            ok("C. Continuar reabre a janelinha de fechar com o contado",
               r.esperar(lambda: r.tem("Dinheiro contado") and r.tem("123,45"), 10), r.foto("-reabriu"))
            r.clicar("Fechar e imprimir")
            ok("C. pergunta antes de fechar", r.esperar(lambda: r.tem_igual("Fechar o caixa?"), 6), r.foto("-pergunta"))
            pontos = sorted(((x, y) for x, y, texto in r.textos_para_clicar() if texto == "Fechar o caixa"),
                            key=lambda p: (p[1], p[0]))
            r.clicar_em(*pontos[-1])
            ok("C. fechou", r.esperar(lambda: r.tem("Caixa fechado"), 10), r.foto("-fechou"))
            ok("C. o rascunho saiu", rascunhos(pasta, "caixa") == 0)
        finally:
            r.fechar()

        erros = []
        for caminho in placar.logs:
            if os.path.exists(caminho):
                with open(caminho, encoding="utf-8", errors="replace") as fl:
                    erros += [ln.strip() for ln in fl if "TypeError" in ln or "ReferenceError" in ln]
        ok("nenhum TypeError/ReferenceError no registro do Qt", not erros)
        for linha in erros[:10]:
            print("   ", linha)
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(nav.PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({nav.PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081g-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    print("BINÁRIO:", nav.PROGRAMA, flush=True)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = nav.Placar()
    try:
        try:
            roteiro(placar, fotos)
        except Exception as e:
            placar.ok(f"o roteiro chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    print("fotos em", fotos)
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
