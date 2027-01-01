#!/usr/bin/env python3
"""Roteiro da impressão direta que falha (dev.3.3, J06).

Abre o Rustinho de verdade numa tela virtual (Xvfb), no ambiente neutro dos
outros roteiros, com a loja de teste estável (montada pelo núcleo). A loja tem
a impressão direta ligada ("Imprimir direto na impressora padrão") e nenhuma
impressora: o programa roda sem `lp` ou com o CUPS apontando para um lugar
que não existe (`CUPS_SERVER`), então nada sai em impressora nenhuma.

Confere, na tela de Estoque (botão "Imprimir lista"):

  I1 com a impressão direta ligada e a impressora ausente, a tela avisa que
     não imprimiu e que abriu o PDF ("Não imprimiu na impressora; abri o PDF."), numa pílula do vão que parte a tela
     (0.9.20; dono, 29 e 30/12/2026), inteira, e o toque nela a dispensa;
  I2 o PDF foi criado (o caminho que a ponte devolve existe);
  I3 com a impressão direta desligada, o PDF é o esperado: nenhum aviso de
     que não imprimiu;
  I4 nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_impressao_falha.py [pasta para as fotos]

Precisa de: Xvfb, xdotool, ImageMagick (import), cargo. Sai com 0 se aprovado.
"""

import glob
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":75")
# Nenhuma impressora de verdade, em nenhum computador: o CUPS (se houver)
# aponta para um lugar que não existe.
os.environ["CUPS_SERVER"] = "/nao-existe/rustinho-teste/cups.sock"
os.environ.pop("PRINTER", None)
os.environ.pop("LPDEST", None)
# Hermético (CI de ensaio de 14/11 e de 15/11): o "abrir o PDF" do programa chama o xdg-open, que abria um navegador
# dentro da tela virtual; ele roubava o foco e o roteiro deixava de ler os textos ("o Rustinho não escreveu os textos
# da tela"). Um xdg-open falso, só deste roteiro e só para o Rustinho aberto por ele, anota o pedido e não abre nada.
XDG_FALSO = tempfile.mkdtemp(prefix="rustinho-xdg-open-")
PEDIDOS_ABRIR = os.path.join(XDG_FALSO, "pedidos.txt")
with open(os.path.join(XDG_FALSO, "xdg-open"), "w", encoding="utf-8") as _f:
    _f.write('#!/bin/sh\nprintf "%s\\n" "$*" >> "' + PEDIDOS_ABRIR + '"\nexit 0\n')
os.chmod(os.path.join(XDG_FALSO, "xdg-open"), 0o755)
# SER-05. O roteiro solta o pedido depois da resposta da janela.
# Se travar, a impressora simulada sai sozinha e a conferência reprova.
with open(os.path.join(XDG_FALSO, "lp"), "w", encoding="utf-8") as _f:
    _f.write("""#!/bin/sh
cd "$(dirname "$0")" || exit 1
cat > recebeu.pdf
head -c 5 recebeu.pdf | grep -q '^%PDF-' || exit 1
if [ -e sucesso ]; then
    : > entregue
    exit 0
fi
if [ -e reentrada ]; then
    : > esperando
    i=0
    while [ ! -e voltou ] && [ "$i" -lt 260 ]; do
        sleep 0.05
        i=$((i+1))
    done
    : > acabou
    exit 1
fi
: > iniciou
i=0
while [ ! -e liberou ] && [ "$i" -lt 85 ]; do
    sleep 0.05
    i=$((i+1))
done
: > terminou
exit 1
""")
os.chmod(os.path.join(XDG_FALSO, "lp"), 0o755)
os.environ["PATH"] = XDG_FALSO + os.pathsep + os.environ.get("PATH", "")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_unidades as u  # noqa: E402

base, tema = u.base, u.tema
TELA = u.TELA
AVISO = "Não imprimiu na impressora; abri o PDF."


def direto(pasta, ligado):
    """Liga ou desliga a impressão direta por fora, pelo núcleo (os gatilhos
    da troca de dados precisam das funções do Rustinho); com o programa aberto
    também (o banco está em WAL e a impressão lê a configuração na hora)."""
    sql = (f"INSERT INTO config (chave, valor) VALUES ('imprimir_direto', '{'1' if ligado else '0'}') "
           "ON CONFLICT (chave) DO UPDATE SET valor = excluded.valor;")
    base._aux_nucleo.executar("estavel", "executar_por_fora", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_SQL": sql}, raiz=base.RAIZ)
    c = sqlite3.connect(f"file:{os.path.join(pasta, 'rustinho.db')}?mode=ro", uri=True)
    valor = c.execute("SELECT valor FROM config WHERE chave = 'imprimir_direto'").fetchone()
    c.close()
    assert valor and valor[0] == ("1" if ligado else "0"), valor


def pdfs(pasta):
    return set(glob.glob(os.path.join(pasta, "**", "*.pdf"), recursive=True))


from pathlib import Path
import tela_virtual  # noqa: E402


def pedidos_pdf():
    return Path(PEDIDOS_ABRIR).read_text(encoding="utf-8").splitlines() if os.path.exists(PEDIDOS_ABRIR) else []


def main():
    for p in ("Xvfb", "xdotool", "import", "cargo"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-impressao-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-dados-impressao-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados = {}
    info = [f"lp no sistema: {shutil.which('lp') or 'não há'}; CUPS_SERVER={os.environ['CUPS_SERVER']}"]

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)
        if not certo:
            print(f"Falhou {codigo} {nome}", flush=True)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        base.montar_loja(pasta)
        direto(pasta, True)
        antes = pdfs(pasta)
        rr = u.Rustinho(pasta, "TelaEstoque", {}, fotos, "impressao_falha")
        try:
            for _ in range(150):
                s = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                                   env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
                if s.stdout.split():
                    break
                time.sleep(0.2)
            time.sleep(0.5)
            rr.redimensionar(1920, 1080)
            time.sleep(1)
            rr.entrar("Ana")
            time.sleep(2.0)
            if not rr.clicar("Imprimir lista"):
                raise RuntimeError("não achei o botão Imprimir lista")
            fila = Path(XDG_FALSO)
            fim = time.monotonic() + 6
            while not (fila / "iniciou").exists() and time.monotonic() < fim:
                time.sleep(0.05)
            durante = rr.textos()
            conferir("I5", "a janela respondeu enquanto a impressora esperava",
                     durante and (fila / "iniciou").exists() and not (fila / "terminou").exists()
                     and not pedidos_pdf())
            (fila / "liberou").touch()
            time.sleep(1.5)
            t = rr.esperar_vao(lambda tx: u.base.pilula_com(tx, AVISO) is not None)
            rr.foto("-1-direto-sem-impressora")
            avisos = [tx for _, _, tx in t if "imprimiu" in tx.lower() or "impressora" in tx.lower()]
            novos = pdfs(pasta) - antes
            info.append(f"textos com “imprimiu”/“impressora” na tela: {avisos}")
            info.append(f"PDFs novos: {sorted(os.path.basename(p) for p in novos)}")
            pedidos = pedidos_pdf()
            info.append(f"pedidos de abrir (xdg-open falso): {[os.path.basename(x) for x in pedidos]}")
            pilula = u.base.pilula_com(t, AVISO)
            conferir("I1", "impressão direta ligada e sem impressora: a tela avisa que não imprimiu e abriu o PDF",
                     pilula is not None and pilula["frase"] == AVISO and not pilula["cortada"]
                     and u.base.dentro_do_vao(pilula["ret"], u.base.vao_da_tela(t)), f"textos {avisos}; pílula {pilula}")
            conferir("I2", "o PDF foi criado", len(novos) == 1 and pedidos == [Path(x).as_uri() for x in novos], f"{novos} {pedidos}")

            # T051: o erro permanece até o toque. A segunda impressão
            # começa sem o aviso da primeira e com a tela já assentada.
            if not rr.clicar_na_pilula(AVISO, "frase"):
                raise RuntimeError("não achei a pílula do erro de impressão")

            fim = time.monotonic() + 8
            while time.monotonic() < fim:
                textos = {tx for _, _, tx in rr.textos()}
                if ("TESTE_AVISO_FECHADO:toque" in textos
                        and "TESTE_CLIQUE_DESCARTADO:0" in textos
                        and AVISO not in textos):
                    break
                time.sleep(0.15)
            else:
                raise RuntimeError("o toque não fechou o erro de impressão")

            direto(pasta, False)
            antes = {p: os.stat(p).st_mtime_ns for p in pdfs(pasta)}
            if not rr.clicar("Imprimir lista"):
                raise RuntimeError("não achei o botão Imprimir lista (2ª vez)")
            time.sleep(1.5)
            t2 = rr.textos()
            rr.foto("-2-pdf-escolhido")
            avisos2 = [tx for _, _, tx in t2 if "imprimiu" in tx.lower()]
            atualizados = [p for p in pdfs(pasta)
                           if os.stat(p).st_mtime_ns != antes.get(p)]
            conferir("I3", "impressão direta desligada: o PDF é o esperado, sem aviso de que não imprimiu",
                     not avisos2 and len(atualizados) == 1
                     and pedidos_pdf() == pedidos + [Path(x).as_uri() for x in atualizados],
                     f"textos {avisos2}; PDFs gravados {atualizados}")
            conferir("I6", "cada impressão tem seu próprio arquivo",
                     len(atualizados) == 1 and atualizados[0] not in antes)
            direto(pasta, True)
            (fila / "reentrada").touch()
            if not rr.clicar("Imprimir lista"):
                raise RuntimeError("não achei a impressão antes da troca de sessão")
            fim = time.monotonic() + 5
            while not (fila / "esperando").exists() and time.monotonic() < fim:
                time.sleep(0.05)
            base.xdo("key", "Escape")
            time.sleep(0.9)
            if not rr.clicar("Usuários"):
                raise RuntimeError("não achei Usuários no Início")
            time.sleep(0.9)
            if not rr.clicar("Sair"):
                raise RuntimeError("não achei Sair em Usuários")
            rr.entrar("Ana")
            voltou = any(tx == "Imprimir lista" for _, _, tx in rr.textos())
            livre = (fila / "esperando").exists() and not (fila / "acabou").exists()
            (fila / "voltou").touch()
            time.sleep(1)
            esperados = pedidos + [Path(x).as_uri() for x in atualizados]
            conferir("I7", "sair e entrar com a mesma pessoa invalida o retorno pendente",
                     voltou and livre and (fila / "acabou").exists() and pedidos_pdf() == esperados
                     and set(pdfs(pasta)) == set(antes).union(atualizados)
                     and all(tx != AVISO for _, _, tx in rr.textos()))
            (fila / "sucesso").touch()
            if not rr.clicar("Imprimir lista"):
                raise RuntimeError("não achei a impressão na nova sessão")
            time.sleep(1)
            conferir("I8", "a impressora aceitou o novo pedido sem abrir o PDF",
                     (fila / "entregue").exists() and pedidos_pdf() == esperados
                     and any(tx == "Enviado para a impressora." for _, _, tx in rr.textos()))
        finally:
            rr.fechar()
        if pedidos_pdf() != pedidos + [Path(x).as_uri() for x in atualizados]:
            raise RuntimeError("Pedido extra ou ausente ao abrir o PDF")
        with open(rr.saida, errors="replace") as f:
            erros = [ln.strip() for ln in f if re.search(r"TypeError|ReferenceError", ln)]
        conferir("I4", "nenhum TypeError/ReferenceError no registro", not erros, f"{erros[:3]}")
        rr = u.Rustinho(pasta, "TelaCaixa", {}, fotos, "fechar_imprimir")
        try:
            rr.entrar("Ana")
            time.sleep(1)
            if not rr.clicar("Fechar caixa"):
                raise RuntimeError("faltou Fechar caixa")
            time.sleep(0.8)
            base.xdo("type", "123")
            if not rr.clicar("Fechar e imprimir"):
                raise RuntimeError("faltou Fechar e imprimir")
            time.sleep(0.8)
            botoes = [(x, y) for x, y, tx in rr.textos() if tx == "Fechar o caixa"]
            if not botoes:
                raise RuntimeError("faltou confirmação do fechamento")
            x, y = rr.ponto(*max(botoes, key=lambda p: p[1]))
            base.xdo("mousemove", str(x), str(y), "click", "1")
            time.sleep(1.5)
            textos = [tx for _, _, tx in rr.textos()]
            with sqlite3.connect(Path(pasta, "rustinho.db").as_uri() + "?mode=ro", uri=True) as loja:
                abertas = loja.execute("SELECT count(*) FROM caixa_sessao WHERE fechado_em IS NULL").fetchone()[0]
            conferir("I9", "fechar e imprimir atualiza o caixa sem travar a leitura",
                     abertas == 0 and "Abrir caixa" in textos and "Fechar caixa" not in textos
                     and not any("terminando a operação anterior" in tx for tx in textos),
                     f"sessões abertas {abertas}, tela atualizada {'Abrir caixa' in textos}")
        finally:
            rr.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        xvfb.terminate()
        xvfb.wait()

    for linha in info:
        print(f"  · {linha}")
    reprovado = False
    for codigo in sorted(resultados, key=lambda c: int(c[1:])):
        certo, nome, detalhe = resultados[codigo]
        if certo:
            print(f"  ✔ {codigo} {nome}")
        else:
            print(f"  ✘ {codigo} {nome} — {detalhe}")
            reprovado = True
    certas = sum(1 for c in resultados.values() if c[0])
    print(f"\n{certas} de {len(resultados)} conferências certas; fotos em {fotos}")
    sys.exit(1 if reprovado or len(resultados) != 9 else 0)


if __name__ == "__main__":
    main()
