#!/usr/bin/env python3
"""0.9.19 Beta (010, T023, plano_T023 §4 item 8): quem testou a 0.9.19-dev.2 continua com os dados dela.

A loja é feita pela v0.9.19-dev.2 de verdade (a etiqueta, compilada sem o recurso de teste na identidade: ela fica em
`$XDG_CONFIG_HOME/rustinho`, como num computador de loja, e o cadeado da Ana com os números do programa). A pasta vem
de RUSTINHO_AMOSTRA_DEV2 e é usada no lugar (a identidade do caixa está presa ao caminho da pasta): o roteiro roda na
mesma execução que montou a loja, com o mesmo XDG_CONFIG_HOME.

- D0: a amostra é da dev.2 (estrutura 36, a Ana e a Bia, 5 vendas) e a identidade está na pasta de configuração.
- D1: a candidata abre a loja na entrada, com a Ana e a Bia; sem a tela "versão anterior" e sem a boas-vindas.
- D2: a Ana entra com a senha dela e chega ao Início (sem a entrada, sem pedido de senha, sem erro).
- D3: depois de fechar, o banco está na estrutura da candidata (o número de migrações em `nucleo/src/migracoes`;
  hoje 36, a mesma da dev.2: abrir não migra nada), íntegro, com as 5 vendas e os 2 usuários (plano §4 item 8: "sem
  recusa e sem migração destrutiva").
- D4: nenhum TypeError nem ReferenceError no registro do programa.

Sem a amostra, ou sem a identidade, sai com 2 (INCONCLUSIVO), nunca com aprovação.

Uso: RUSTINHO_AMOSTRA_DEV2=/pasta python3 telas_beta_t023_dados_dev2.py [pasta das fotos]. Precisa de Xvfb, xdotool
e ImageMagick; o programa vem de RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado). Sai com 0 se
aprovado.
"""

import glob
import os
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":93")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_d09 import TELA, Rustinho, conferir, simples  # noqa: E402

VERSAO_ANTERIOR = "Esta loja é de uma versão anterior do Rustinho"
BOAS_VINDAS = "Bem-vindo. Vamos preparar este"
ENTRADA = "Quem está usando?"
SENHA_ANA = "12345678"


def inconclusivo(motivo):
    print(f"INCONCLUSIVO: {motivo}")
    sys.exit(2)


def contar(caminho):
    c = sqlite3.connect(f"file:{caminho}?mode=ro", uri=True)
    try:
        return {
            "estrutura": c.execute("PRAGMA user_version").fetchone()[0],
            "integridade": c.execute("PRAGMA integrity_check").fetchone()[0],
            "vendas": c.execute("SELECT COUNT(*) FROM venda").fetchone()[0],
            "usuarios": sorted(n for (n,) in c.execute("SELECT nome FROM usuario")),
        }
    finally:
        c.close()


def tem_texto(textos, trecho):
    return any(simples(trecho) in simples(t) for _, _, t in textos)


def esperar(r, trecho, prazo=30.0):
    fim = time.monotonic() + prazo
    while time.monotonic() < fim:
        try:
            tx = r.textos()
        except RuntimeError:
            tx = []
        if tem_texto(tx, trecho):
            return tx
        time.sleep(0.3)
    return r.textos()


def main():
    pasta = os.environ.get("RUSTINHO_AMOSTRA_DEV2", "")
    db = os.path.join(pasta, "rustinho.db")
    if not pasta or not os.path.isfile(db):
        inconclusivo("sem a amostra da dev.2 (RUSTINHO_AMOSTRA_DEV2)")
    cfg = os.environ.get("XDG_CONFIG_HOME", "")
    identidades = glob.glob(os.path.join(cfg, "rustinho", "identidade-*.p4")) if cfg else []
    if len(identidades) != 1 or os.path.exists(os.path.join(pasta, ".identidade-teste")):
        inconclusivo(f"a identidade do caixa não está como num computador de loja ({identidades})")
    antes = contar(db)
    ok_d0 = antes["estrutura"] == 36 and antes["vendas"] == 5 and antes["usuarios"] == ["Ana", "Bia"]
    print(("✔ " if ok_d0 else "✘ ") + f"D0: a amostra é da dev.2 ({antes})")
    if not ok_d0:
        inconclusivo("a amostra não é a esperada")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-dev2-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        inconclusivo(f"a tela virtual {TELA} já está em uso")
    import telas_d09
    telas_d09.exigir_isolamento(TELA)
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1440x1000x24"], stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        return roteiro(pasta, db, fotos)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()


def roteiro(pasta, db, fotos):
    tudo_certo = True
    r = Rustinho(pasta, "TelaInicio", {}, fotos, "dev2")
    try:
        tx = esperar(r, ENTRADA)
        ok = conferir("D1: a loja da dev.2 abre na entrada, com a Ana e a Bia", r.foto("-D1"), tx,
                      tem=[ENTRADA], igual=["Ana", "Bia"], nao_tem=[VERSAO_ANTERIOR, BOAS_VINDAS])
        tudo_certo &= ok
        if not ok:
            return 1
        r.entrar("Ana", SENHA_ANA)
        time.sleep(1.5)
        tx = r.textos()
        tudo_certo &= conferir("D2: a Ana entra e chega ao Início", r.foto("-D2"), tx,
                               tem=["Loja Teste Auto Peças"],
                               nao_tem=[ENTRADA, "Senha de Ana", "Senha incorreta", VERSAO_ANTERIOR, BOAS_VINDAS])
    finally:
        r.fechar()
    depois = contar(db)
    raiz = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    estrutura = len(glob.glob(os.path.join(raiz, "nucleo", "src", "migracoes", "[0-9][0-9][0-9][0-9]_*.sql")))
    ok_d3 = (estrutura >= 36 and depois["estrutura"] == estrutura and depois["integridade"] == "ok"
             and depois["vendas"] == 5 and depois["usuarios"] == ["Ana", "Bia"])
    print(("✔ " if ok_d3 else "✘ ") + f"D3: os dados continuam, na estrutura da candidata, {estrutura} ({depois})")
    tudo_certo &= ok_d3
    registro = open(r.saida, encoding="utf-8", errors="replace").read()
    limpo = "TypeError" not in registro and "ReferenceError" not in registro
    print(("✔ " if limpo else "✘ ") + "D4: nenhum TypeError nem ReferenceError")
    tudo_certo &= limpo
    print("APROVADO" if tudo_certo else "REPROVADO")
    return 0 if tudo_certo else 1


if __name__ == "__main__":
    sys.exit(main())
