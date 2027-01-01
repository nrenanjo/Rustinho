#!/usr/bin/env python3
"""0.9.19 Beta (010, T009b, M-30; `plano_T009b.md` com a emenda do parecer 89): a loja de antes da Beta tem saída.

A loja é a amostra de verdade `nucleo/tests/amostras_beta/dev1_wal_pendente` (gerada pela v0.9.19-dev.1 publicada; a Bia
só no `-wal`), copiada para uma pasta de dados de teste.

- L1: a tela "Não foi possível abrir o Rustinho" mostra o texto da Beta e o botão "Começar uma loja nova neste
  computador"; sem o "Tentar de novo".
- L2: o botão abre a pergunta "Começar uma loja nova?", que diz que a loja nova começa vazia e onde os dados ficam
  ("lojas-guardadas"), com o botão "Começar a loja nova".
- L3: a seta da pergunta desiste: a pergunta fecha, o botão continua, os dados (o `.db` e o `-wal`) não mudam e a
  pasta "lojas-guardadas" não existe.
- L4a (parecer 95, M-1): durante a guarda (demorada por um acompanhante grande), a espera "Guardando a loja antiga…"
  aparece e a tela de erro não fica por cima dela.
- L4: confirmar leva às boas-vindas da Beta, com o aviso de onde a loja antiga ficou.
- L5: a loja antiga está em "lojas-guardadas/<data e hora>/", com os nomes originais e os mesmos bytes da amostra (o
  `.db` e o `-wal`); o `.db` da pasta de dados (se já existir) é uma loja da Beta, sem usuários.
- L6: nenhum TypeError nem ReferenceError no registro do programa.

Com o programa de antes da T009b, L1 reprova (o botão não existe) e o resto não acontece.

Uso: python3 telas_beta_t009b_loja_antiga.py [pasta das fotos]. Precisa de Xvfb, xdotool e ImageMagick; o programa vem
de RUSTINHO_PROGRAMA. Rodar sempre isolado da rede (o executor confinado, ou o rodar_isolado.sh). Sai com 0 se aprovado.
"""

import hashlib
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":92")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_d09 import RAIZ, TELA, Rustinho, conferir, pilula_no_vao, simples  # noqa: E402
import tela_virtual  # noqa: E402

AMOSTRAS = os.path.join(RAIZ, "nucleo", "tests", "amostras_beta")
TEXTO_BETA = "Esta loja é de uma versão anterior do Rustinho"
BOTAO = "Começar uma loja nova neste computador"
PERGUNTA = "Começar uma loja nova?"
CONFIRMAR = "Começar a loja nova"
BOAS_VINDAS = "Vamos preparar este computador para a loja."
AVISO = "Os dados da loja antiga ficaram guardados em"
ESPERA = "Guardando a loja antiga"


def sha(caminho):
    return hashlib.sha256(open(caminho, "rb").read()).hexdigest()


def tem_texto(textos, trecho):
    return any(simples(trecho) in simples(t) for _, _, t in textos)


def esperar(r, trecho, prazo=20.0):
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


def dados_da_amostra_em(pasta):
    """O `.db` e o `-wal` da pasta são os bytes da amostra?"""
    return (sha(os.path.join(pasta, "rustinho.db")) == sha(os.path.join(AMOSTRAS, "dev1_wal_pendente.db"))
            and sha(os.path.join(pasta, "rustinho.db-wal")) == sha(os.path.join(AMOSTRAS, "dev1_wal_pendente.db-wal")))


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t009b-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    import telas_d09
    telas_d09.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        return roteiro(fotos)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()


def roteiro(fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t009b-")
    for sufixo in ("", "-wal", "-shm"):
        shutil.copy(os.path.join(AMOSTRAS, "dev1_wal_pendente.db" + sufixo), os.path.join(pasta, "rustinho.db" + sufixo))
    guardadas = os.path.join(pasta, "lojas-guardadas")
    tudo_certo = True
    r = Rustinho(pasta, "TelaInicio", {}, fotos, "t009b")
    try:
        tx = esperar(r, TEXTO_BETA)
        ok = conferir("L1: a loja de antes da Beta tem o botão da loja nova", r.foto("-L1"), tx,
                      tem=[TEXTO_BETA, BOTAO], nao_tem=["Tentar de novo", "rustinho.db"])
        tudo_certo &= ok
        if not ok:
            return 1
        r.clicar(BOTAO)
        tx = esperar(r, PERGUNTA, 8.0)
        tudo_certo &= conferir("L2: a pergunta diz o que acontece", r.foto("-L2"), tx,
                               tem=[PERGUNTA, "A loja nova começa vazia", "lojas-guardadas", CONFIRMAR])
        r.clicar_seta_de_cima()
        time.sleep(1.0)
        tx = r.textos()
        desistiu = (not tem_texto(tx, PERGUNTA) and tem_texto(tx, BOTAO) and dados_da_amostra_em(pasta)
                    and not os.path.exists(guardadas))
        print(("✔ " if desistiu else "✘ ") + "L3: a seta desiste sem mudar nada")
        tudo_certo &= desistiu
        r.clicar(BOTAO)
        esperar(r, PERGUNTA, 8.0)
        # Parecer 95, M-1: um acompanhante grande (esparso, sem ocupar disco) faz a guarda demorar o bastante para a
        # tela ser lida no meio dela: a espera aparece, e a tela de erro não fica por cima.
        with open(os.path.join(pasta, "rustinho.db.grande"), "wb") as f:
            f.truncate(256 * 1024 * 1024)
        r.clicar(CONFIRMAR)
        tx = esperar(r, ESPERA, 8.0)
        tudo_certo &= conferir("L4a: durante a guarda, a espera aparece sem a tela de erro", r.foto("-L4a"), tx,
                               tem=[ESPERA], nao_tem=[TEXTO_BETA, BOTAO])
        esperar(r, BOAS_VINDAS, 180.0)
        tx = r.esperar_vao(lambda t: pilula_no_vao(t, AVISO) == "")
        tudo_certo &= conferir("L4: a loja nova começa na boas-vindas, com o aviso", r.foto("-L4"), tx,
                               tem=[BOAS_VINDAS, AVISO, "lojas-guardadas/"], nao_tem=[TEXTO_BETA, BOTAO]) and not pilula_no_vao(tx, AVISO)
    finally:
        r.fechar()
    subpastas = sorted(os.listdir(guardadas)) if os.path.isdir(guardadas) else []
    guardou = len(subpastas) == 1 and dados_da_amostra_em(os.path.join(guardadas, subpastas[0]))
    db_novo = os.path.join(pasta, "rustinho.db")
    if guardou and os.path.exists(db_novo):
        c = sqlite3.connect(db_novo)
        guardou = c.execute("PRAGMA user_version").fetchone()[0] >= 35 and \
            c.execute("SELECT COUNT(*) FROM usuario").fetchone()[0] == 0
        c.close()
    print(("✔ " if guardou else "✘ ") + f"L5: a loja antiga guardada intacta em lojas-guardadas ({subpastas})")
    tudo_certo &= guardou
    registro = open(r.saida, encoding="utf-8", errors="replace").read()
    limpo = "TypeError" not in registro and "ReferenceError" not in registro
    print(("✔ " if limpo else "✘ ") + "L6: nenhum TypeError nem ReferenceError")
    tudo_certo &= limpo
    shutil.rmtree(pasta, ignore_errors=True)
    print("APROVADO" if tudo_certo else "REPROVADO")
    return 0 if tudo_certo else 1


if __name__ == "__main__":
    sys.exit(main())
