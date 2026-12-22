#!/usr/bin/env python3
"""Teste das telas do modo seguro (A3, complemento da 0.9.15).

Com o banco de dados com defeito de integridade, o Rustinho abre em modo
seguro: a faixa vermelha aparece em todas as telas, entrar funciona, e o
arquivo do banco não muda nada durante o
uso do programa (nem o backup automático, nem os avisos, nem o menu gravam).

Usa a mesma loja de teste e o mesmo jeito de ler a tela de `telas_d09.py`.

    python3 app/testes/telas_modo_seguro.py [pasta para as fotos]
"""

import hashlib
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_d09 import PROGRAMA, RAIZ, TELA, Rustinho, conferir, montar_loja, xdo  # noqa: E402
import _aux_nucleo  # noqa: E402
import tela_virtual  # noqa: E402


def estragar_lista_livre(db):
    """Estraga a lista de páginas livres: o quick_check acusa, as tabelas
    continuam legíveis (o mesmo defeito do teste do núcleo)."""
    c = sqlite3.connect(db)
    c.execute("PRAGMA wal_checkpoint(TRUNCATE)")
    c.execute("PRAGMA journal_mode = DELETE")
    c.execute("CREATE TABLE lixo_do_teste (x TEXT)")
    c.executemany("INSERT INTO lixo_do_teste VALUES (?)", (("x" * 3000,) for _ in range(200)))
    c.commit()
    c.execute("DROP TABLE lixo_do_teste")
    c.commit()
    c.close()
    dados = bytearray(open(db, "rb").read())
    pagina = int.from_bytes(dados[16:18], "big")
    pagina = 65536 if pagina == 1 else pagina
    tronco = int.from_bytes(dados[32:36], "big")
    inicio = (tronco - 1) * pagina
    dados[inicio + 4:inicio + 8] = (5000).to_bytes(4, "big")
    open(db, "wb").write(dados)
    c = sqlite3.connect(db)
    r = c.execute("PRAGMA quick_check").fetchone()[0]
    c.close()
    assert r != "ok", "o banco devia estar com defeito"


def sha(caminho):
    return hashlib.sha256(open(caminho, "rb").read()).hexdigest()



def montar_loja_v22_com_defeito(pasta):
    """RVI-03: loja de versão anterior (estrutura 22), com defeito, e um backup
    bom dela (montada pelo teste do núcleo `montar_loja_v22_com_defeito`)."""
    _aux_nucleo.executar("lib", "testes_rvi03::montar_loja_v22_com_defeito", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=RAIZ)


def versao_do_banco(db):
    c = sqlite3.connect(db)
    v = c.execute("PRAGMA user_version").fetchone()[0]
    c.close()
    return v


def banco_antigo(fotos):
    """RVI-03 com o M-30 (010): uma loja de versão anterior (estrutura 22), com
    dados, é recusada antes de qualquer migração. A tela diz que a Beta é só
    para lojas novas, ninguém entra, e o arquivo não muda (nem a estrutura, nem
    cópias de migração). A restauração pela tela de Backup saiu: numa loja
    recusada não se entra."""
    tudo_certo = True
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-seguro-v22-")
    try:
        montar_loja_v22_com_defeito(pasta)
        db = os.path.join(pasta, "rustinho.db")
        antes = sha(db)
        arquivos_antes = sorted(os.listdir(pasta))
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "seguro-v22")
        try:
            time.sleep(3)
            textos = r.textos()
            tudo_certo &= conferir(
                "banco antigo: a Beta recusa a loja e diz o que fazer (M-30)",
                r.foto("-1"), textos,
                tem=["Esta loja é de uma versão anterior do Rustinho", "Use a versão em que esta loja foi criada"],
                # Parecer 81, B-1 (U1, U3): sem o caminho do arquivo nem o "Tentar de novo", que nunca adiantaria.
                nao_tem=["Vamos preparar este", "Modo seguro", "Não consegui abrir o banco de dados", "rustinho.db",
                         "Tentar de novo"],
            )
        finally:
            r.fechar()
        time.sleep(2)
        ok = sha(db) == antes
        print(("✔ " if ok else "✘ ") + "banco antigo com defeito: o arquivo do banco não mudou")
        tudo_certo &= ok
        ok = versao_do_banco(db) == 22
        print(("✔ " if ok else "✘ ") + "banco antigo com defeito: a estrutura não foi atualizada (continua 22)")
        tudo_certo &= ok
        novos = [a for a in sorted(os.listdir(pasta)) if a not in arquivos_antes
                 and not a.endswith(("-wal", "-shm", ".trava", ".log"))]
        ok = not any(".antes-v" in a or "falha-migracao" in a or a.endswith(".migracao") for a in novos)
        print(("✔ " if ok else "✘ ") + "banco antigo com defeito: nenhuma cópia nem atualização começada"
              + ("" if ok else f": {novos}"))
        tudo_certo &= ok
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
    return tudo_certo


def backup_bom_no_modo_seguro(fotos):
    """T023 (parecer 115, B-7): o caminho de recuperação, que saiu com o caso da loja antiga (numa loja recusada não se
    entra), volta numa loja da versão atual. A loja abre normal e fecha pela janela (o backup ao fechar); depois o
    banco é estragado, e no modo seguro Configurações › Backup lista o backup bom com o botão "Restaurar"."""
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-seguro-backup-")
    try:
        montar_loja(pasta)
        backups = os.path.join(pasta, "backups")
        r = Rustinho(pasta, "TelaInicio", {}, fotos, "seguro-backup-bom")
        try:
            r.entrar("Ana")
            time.sleep(2)
            xdo("key", "ctrl+shift+F11")   # fecha pela janela: o mesmo caminho do "fechar" da pessoa
            try:
                r.p.wait(90)
            except subprocess.TimeoutExpired:
                pass
        finally:
            r.fechar()
        bons = [b for b in (sorted(os.listdir(backups)) if os.path.isdir(backups) else [])
                if not b.startswith(".") and "defeito" not in b]
        ok = bool(bons)
        print(("✔ " if ok else "✘ ") + "backup bom: fechar a loja sadia guarda um backup"
              + (f" ({len(bons)})" if ok else " (nenhum na pasta backups)"))
        if not ok:
            return False
        estragar_lista_livre(os.path.join(pasta, "rustinho.db"))
        r = Rustinho(pasta, "TelaConfiguracoes", {"secao": "backup"}, fotos, "seguro-backup-bom-lista")
        try:
            r.entrar("Ana")
            time.sleep(3)
            textos = r.textos()
            r.foto("-1")
            seguro = any("modo seguro" in t.lower() for _, _, t in textos)
            botoes = sum(1 for _, _, t in textos if t.strip() == "Restaurar")
            ok = seguro and botoes >= 2
            print(("✔ " if ok else "✘ ") + "modo seguro: Configurações › Backup lista o backup bom para restaurar "
                  f"(modo seguro {seguro}; {botoes} textos \"Restaurar\": o título e o botão de cada backup)")
            return ok
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-seguro-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-seguro-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    tudo_certo = True
    try:
        montar_loja(pasta)
        db = os.path.join(pasta, "rustinho.db")
        estragar_lista_livre(db)
        antes = sha(db)
        backups = os.path.join(pasta, "backups")
        backups_antes = sorted(os.listdir(backups)) if os.path.isdir(backups) else []
        r = Rustinho(pasta, "TelaVender", {}, fotos, "seguro")
        try:
            r.entrar("Ana")
            time.sleep(2)
            tudo_certo &= conferir(
                "modo seguro: a faixa aparece e a tela abre", r.foto("-1"), r.textos(),
                tem=["Modo seguro", "nada é gravado"],
            )
            # Outra tela: a faixa continua.
            xdo("key", "Escape")
            time.sleep(1)
            tudo_certo &= conferir("modo seguro: a faixa continua", r.foto("-3"), r.textos(), tem=["Modo seguro"])
        finally:
            r.fechar()
        time.sleep(2)
        depois = sha(db)
        ok = antes == depois
        print(("✔ " if ok else "✘ ") + "modo seguro: o arquivo do banco não mudou durante o uso")
        tudo_certo &= ok
        backups_depois = sorted(os.listdir(backups)) if os.path.isdir(backups) else []
        novos = [b for b in backups_depois if b not in backups_antes and not b.startswith(".")]
        ok = all("defeito" in b for b in novos)
        print(("✔ " if ok else "✘ ") + "modo seguro: nenhum backup comum novo" + ("" if ok else f": {novos}"))
        tudo_certo &= ok
        tudo_certo &= banco_antigo(fotos)
        tudo_certo &= backup_bom_no_modo_seguro(fotos)
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if tudo_certo else 1)


if __name__ == "__main__":
    main()
