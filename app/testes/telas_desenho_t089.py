#!/usr/bin/env python3
"""016 T089 (revisão Sonnet, D): o desenho da janela vai para o registro técnico (`registro/rustinho.log`).

Abre o Rustinho de verdade numa tela virtual, com uma loja de teste e o desenho por processador (o `telas_navegacao_casos`
abre com `QT_QUICK_BACKEND=software`), e confere:
  D1. o registro tem a linha "DESENHO: processador, placa de vídeo: não", UMA vez (a janela avisa antes de o banco
      abrir, e a linha fica guardada até o registro começar; sem repetir);
  D2. nenhuma linha "desconhecido" (o desenho antes de a janela aparecer não entra);
  D3. a saída do programa tem o DESENHO da tela com a api "processador" e placa falsa (o nome e a placa batem).

Saída: 0 aprovado; 1 alguma conferência reprovou; 2 inconclusivo (falta programa, a tela virtual não abriu ou a loja
não montou). O inconclusivo nunca conta como aprovado.

    python3 app/testes/telas_desenho_t089.py [pasta das fotos]
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_navegacao_casos import PROGRAMA, TELA, Placar, ler, montar_loja  # noqa: E402
import tela_virtual  # noqa: E402

LINHA = "DESENHO: processador, placa de vídeo: não"


def linhas_do_desenho(pasta):
    p = os.path.join(pasta, "registro", "rustinho.log")
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", errors="replace") as fh:
        return [ln.rstrip("\n") for ln in fh if "DESENHO:" in ln]


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            sys.exit(2)
    if not os.path.exists(PROGRAMA):
        print(f"INCONCLUSIVO: compile antes: cargo build -p rustinho ({PROGRAMA})")
        sys.exit(2)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-desenho-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        print(f"INCONCLUSIVO: a tela virtual {TELA} já está em uso")
        sys.exit(2)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-desenho-")
    try:
        try:
            montar_loja(pasta)
            compra = ler(pasta, "SELECT id FROM compra ORDER BY rowid LIMIT 1")[0][0]
        except Exception as e:  # noqa: BLE001
            print(f"INCONCLUSIVO: a loja de teste não montou: {e}")
            sys.exit(2)
        r = placar.abrir(pasta, "TelaEtiquetas", {"compraId": compra}, fotos, "desenho")
        try:
            r.entrar("Ana")
            # O banco abre depois da janela: a linha guardada vai para o registro quando ele começa.
            fim = time.time() + 20
            while time.time() < fim and not linhas_do_desenho(pasta):
                time.sleep(0.5)
            time.sleep(2)  # uma repetição chegaria logo depois
            linhas = linhas_do_desenho(pasta)
            print("registro:", linhas, flush=True)
            placar.ok(f"D1: o registro tem '{LINHA}' uma vez", len(linhas) == 1 and linhas[0].endswith(LINHA),
                      "; ".join(linhas) or "nenhuma linha DESENHO")
            placar.ok("D2: nenhum desenho 'desconhecido' no registro", not any("desconhecido" in ln for ln in linhas),
                      "; ".join(linhas))
            r.foto("-tela")
        finally:
            r.fechar()
        with open(r.saida, errors="replace") as fh:
            saida = fh.read()
        da_tela = []
        for ln in saida.splitlines():
            if "DESENHO:{" in ln:
                try:
                    da_tela.append(json.loads(ln.split("DESENHO:", 1)[1].strip()))
                except ValueError:
                    da_tela.append({"invalido": ln})
        print("saída:", da_tela, flush=True)
        placar.ok("D3: a saída tem o DESENHO 'processador' com placa falsa",
                  bool(da_tela) and all(d.get("api") == "processador" and d.get("placa") is False for d in da_tela),
                  str(da_tela))
        erros = [ln.strip() for ln in saida.splitlines() if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError na saída", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"{placar.certos} certas, {placar.errados} erradas", flush=True)
    sys.exit(1 if placar.errados else 0)


if __name__ == "__main__":
    main()
