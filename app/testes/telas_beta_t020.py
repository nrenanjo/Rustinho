#!/usr/bin/env python3
"""0.9.19 Beta, fase A (010, T020; desenho A §10.5): o "Salvar" da pílula Gerente pede a senha.

- G1: a loja nasce com o item `livres` de geração 1, sem ações livres.
- G2: desmarcar "Backup e restaurar" e salvar abre a janelinha da senha do gerente; a senha errada mostra
  "A senha não confere." e deixa tentar de novo; com a certa, "Salvo." e o item de geração 2 com o "backup" livre.
- G3: zero TypeError/ReferenceError nos registros.

Uso: python3 telas_beta_t020.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem de
RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se aprovado.
"""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":68")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_beta_t009 as t9  # noqa: E402  (a espera da linha-raiz)
import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares do roteiro da Beta e a loja criada pela tela)
import tela_virtual  # noqa: E402

u, tema = d.u, d.tema
TELA = u.TELA
NOTA = "Confirme com a senha do gerente para concluir esta ação"


def livres(loja):
    """(geração, ações) do item `livres` guardado, ou None."""
    j = d.banco(loja, "SELECT json FROM loja_livres ORDER BY geracao DESC LIMIT 1")
    if not j:
        return None
    item = json.loads(j)
    return item["geracao"], item["acoes"]


def salvar_pede_a_senha(fotos, logs, conferir):
    loja = tempfile.mkdtemp(prefix="rustinho-t020-loja-")
    rr = None
    try:
        d.preparar_loja_pela_tela(loja, fotos, logs)
        if not t9.esperar_raiz(loja, fotos, logs):
            conferir("G1", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            return
        inicio = livres(loja)
        conferir("G1", "a loja nasce com o item de geração 1, sem ações livres", inicio == (1, []), f"item {inicio}")
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "gerente"}, fotos, "t020_gerente")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Backup e restaurar"), 30)
        rr.foto("-1-gerente")
        marcou = d.tem_texto(t, "Backup e restaurar") and rr.clicar("Backup e restaurar")
        salvou = marcou and rr.clicar("Salvar")
        t = d.esperar(rr, lambda x: d.tem_texto(x, NOTA), 15)
        rr.foto("-2-pede-a-senha")
        pediu = d.tem_texto(t, NOTA)
        errada = certo = False
        # O campo da senha já abre em foco (e volta ao foco depois da senha errada).
        if pediu:
            d.digitar("senha-errada-t020")
            rr.clicar("Confirmar")
            t = d.esperar(rr, lambda x: d.tem_texto(x, "A senha não confere"), 20)
            rr.foto("-3-errada")
            errada = d.tem_texto(t, "A senha não confere")
            if errada:
                d.digitar(d.base.SENHA["Ana"])
                rr.clicar("Confirmar")
                t = d.esperar(rr, lambda x: d.tem_texto(x, "Salvo."), 30)
                rr.foto("-4-salvo")
                certo = d.tem_texto(t, "Salvo.")
        depois = livres(loja)
        conferir("G2", "salvar pede a senha; a errada deixa tentar; a certa grava o item de geração 2",
                 salvou and pediu and errada and certo and depois == (2, ["backup"]),
                 f"marcou {marcou}; salvou {salvou}; pediu {pediu}; a errada mostrada {errada}; salvo {certo}; "
                 f"item {inicio} → {depois}")
    finally:
        if rr:
            rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t020-")
    os.makedirs(fotos, exist_ok=True)
    d.base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            salvar_pede_a_senha(fotos, logs, conferir)
        except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue para o fim)
            conferir("G0", "o roteiro chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("G3", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
    finally:
        xvfb.terminate()
        xvfb.wait()

    reprovado = False
    for codigo in sorted(resultados):
        certo, nome, detalhe = resultados[codigo]
        print(f"  {'✔' if certo else '✘'} {codigo} {nome}" + ("" if certo else f" — {detalhe}"))
        if certo:
            print(f"      {detalhe}")
        reprovado |= not certo
    certas = sum(1 for c in resultados.values() if c[0])
    print(f"\nRESULTADO: {certas} de {len(resultados)} conferências certas; fotos em {fotos}")
    sys.exit(1 if reprovado or len(resultados) != 3 else 0)


if __name__ == "__main__":
    main()
