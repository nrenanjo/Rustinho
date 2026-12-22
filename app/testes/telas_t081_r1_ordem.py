#!/usr/bin/env python3
"""016 revisão 33, R1 (b): o rascunho retomado sem mudança por fora não pergunta "O cadastro mudou".

A base e o anotado do rascunho voltam do núcleo com as chaves em ordem alfabética (serde_json sem preserve_order);
a ficha de agora vem do coletar() da tela, na ordem em que ela monta ({tabela, nome, lucro, preco} nos preços).
Antes da correção, um preço mudado só no rascunho parecia mudado também no cadastro, e a mescla abria a janelinha
"O cadastro mudou" com um conflito falso.

No binário real (Qt/QML em Xvfb), na peça "Pastilha de freio" da loja de teste (preço 90,00):
  1. Ana muda o preço de venda (90,00 → 95,00) e anota (Esc → Anotar). Nada muda por fora.
  2. Nos Rascunhos, Continuar abre a ficha direto, SEM a janelinha "O cadastro mudou", com o preço anotado (95,00).

Na pessoa o mesmo defeito não aparece: os veículos são {placa, descricao}, que já está na ordem alfabética
(descricao, placa); por isso o roteiro fica só na peça.

    RUSTINHO_TELA=:97 python3 app/testes/telas_t081_r1_ordem.py [pasta para as fotos]
"""
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_navegacao_casos as nav  # noqa: E402
import tela_virtual  # noqa: E402

TELA = nav.TELA
CABECALHO = "Fichas guardadas para terminar depois"
TITULO = "O cadastro mudou"
ANTES = "90,00"
DEPOIS = "95,00"


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), stderr=subprocess.DEVNULL, check=True)


def a_vista(r, texto):
    return [p for p in r.onde(texto) if 60 <= p[1] < r.altura() - 30]


def editar(r, de, para):
    """Clica no campo que mostra `de`, apaga tudo e digita `para`."""
    if not r.rolar_ate(de):
        return False
    pontos = a_vista(r, de)
    if not pontos:
        return False
    r.clicar_em(*pontos[0])
    time.sleep(0.5)
    xdo("key", "ctrl+a")
    xdo("key", "BackSpace")
    xdo("type", "--delay", "60", para)
    time.sleep(0.5)
    xdo("key", "Tab")
    time.sleep(0.5)
    return True


def rascunhos_abertos(pasta):
    return nav.ler(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'peca' AND situacao = 'aberto'")[0][0]


def roteiro(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t081r1-")
    try:
        nav.montar_loja(pasta)
        peca = nav.ler(pasta, "SELECT id FROM produto WHERE nome = 'Pastilha de freio'")[0][0]
        atualizado = nav.ler(pasta, "SELECT atualizado_em FROM produto WHERE id = ?", peca)[0][0]

        # 1. Anotar o rascunho com o preço mudado.
        r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "t081r1-1-anotar")
        try:
            r.entrar("Ana")
            ok("1. abriu a peça", r.esperar(lambda: r.tem("Pastilha de freio"), 15))
            time.sleep(1)
            ok(f"1. mudou o preço de venda ({ANTES} → {DEPOIS})", editar(r, ANTES, DEPOIS), r.foto("-preco"))
            ok("1. guardado ('Guardado às')", r.esperar(lambda: r.tem("Guardado às"), 10), r.foto("-guardado"))
            xdo("key", "Escape")
            ok("1. Esc abre a janelinha com Anotar", r.esperar(lambda: r.tem_igual("Anotar"), 6), r.foto("-janelinha"))
            r.clicar("Anotar")
            ok("1. anotado", r.esperar(lambda: r.tem("Anotado nos Rascunhos"), 6), r.foto("-anotado"))
        finally:
            r.fechar()
        ok("1. o cadastro não mudou por fora",
           nav.ler(pasta, "SELECT atualizado_em FROM produto WHERE id = ?", peca)[0][0] == atualizado)
        ok("1. o rascunho ficou aberto", rascunhos_abertos(pasta) == 1)

        # 2. Continuar: sem janelinha, com o preço anotado.
        r = placar.abrir(pasta, "TelaRascunhos", {}, fotos, "t081r1-2-continuar")
        try:
            r.entrar("Ana")
            ok("2. a tela dos Rascunhos mostra a peça", r.esperar(lambda: r.tem(CABECALHO) and r.tem_igual("Continuar"), 10),
               r.foto("-rascunhos"))
            r.clicar("Continuar")
            abriu_ficha = r.esperar(lambda: r.tem("Rascunho retomado") or r.tem_igual(TITULO), 10)
            time.sleep(1.5)
            ok("2. Continuar abre a ficha", abriu_ficha and r.tem("Pastilha de freio"), r.foto("-ficha"))
            ok(f"2. sem a janelinha '{TITULO}' (nada mudou por fora)", not r.tem_igual(TITULO), r.foto("-sem-janelinha"))
            ok(f"2. a ficha mostra o preço anotado ({DEPOIS})", r.rolar_ate(DEPOIS), r.foto("-preco"))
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
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t081r1-")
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
