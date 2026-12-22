#!/usr/bin/env python3
"""0.9.19 Beta, T024b (010; `plano_T024b.md` v2 §6.3): a tela de erro da abertura diz o que fazer, sem texto técnico.

- T1: o banco preso por outro programa (o Python segura com `BEGIN EXCLUSIVE`, em WAL). Em até 25 s aparece a tela de
  erro com a frase segura, sem "/", "rustinho.db", "database" nem "Erro"; o "Tentar de novo" está lá e o "Fechar o
  Rustinho" não. Solto o banco, o toque em "Tentar de novo" abre a entrada em até 15 s (AQ-1).
- T2: a atualização que falhou (o arquivo de estado `"falhou"`, com motivo e arquivo guardado únicos): a frase sem o
  caminho, o motivo nem o arquivo; o "Tentar a atualização de novo" e não o "Tentar de novo"; o toque na atualização
  abre a entrada.
- T3: dados de uma versão mais nova (estrutura N+1): a frase; sem "Tentar de novo"; o botão "Fechar o Rustinho".
  Antes do toque, a lista e o SHA-256 de todos os arquivos da pasta de dados; depois do toque, o programa sai com 0
  em até 10 s, e a lista e os SHA-256 são os mesmos (nada é gravado).
- T4: o registro de cada loja (`registro/rustinho.log`) tem a linha do detalhe de cada caso: o caminho do banco no
  T1, o motivo no T2 e a estrutura no T3.

Saída: 0 aprovado; 1 alguma conferência reprovou; 2 inconclusivo (a preparação falhou: falta programa, o Xvfb não
abriu, a loja não montou). O inconclusivo nunca conta como aprovado.

Uso (sempre isolado da rede, pelo executor ou pelo rodar_isolado.sh; precisa de Xvfb, xdotool, ImageMagick e cargo):
    RUSTINHO_PROGRAMA=/caminho/rustinho python3 -I app/testes/telas_t024b_abertura.py [pasta das fotos]
"""

import hashlib
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import traceback

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_d09 import TELA, Rustinho, montar_loja, simples, xdo  # noqa: E402
import tela_virtual  # noqa: E402

FRASE_SEGURA = "Não deu certo agora. Tente de novo; se continuar, avise o suporte."
FRASE_VERSAO_MAIS_NOVA = "Estes dados são de uma versão mais nova do Rustinho. Instale a versão mais nova."
FRASE_ATUALIZACAO_FALHOU = (
    "A atualização dos dados para esta versão do Rustinho não deu certo, e tudo foi posto de volta como estava, sem "
    "perder nada. Toque em “Tentar a atualização de novo”; se falhar outra vez, avise o suporte."
)
ENTRADA = "Quem está usando"
TITULO_DO_ERRO = "Não foi possível abrir o Rustinho"

OK, REPROVA, INCONCLUSIVO = "ok", "reprova", "inconclusivo"
resultados = {}
lojas = {}


def conferir(codigo, nome, estado, detalhe=""):
    resultados[codigo] = (estado, nome, detalhe)


def esperar(r, prazo, condicao):
    """Lê os textos até a condição valer (ou o prazo acabar): (segundos ou None, textos)."""
    ini = time.monotonic()
    tx = []
    while time.monotonic() - ini < prazo:
        if r.p.poll() is not None:
            return None, tx
        try:
            tx = r.textos()
        except RuntimeError:
            tx = []
        if condicao(tx):
            return time.monotonic() - ini, tx
        time.sleep(0.4)
    return None, tx


def so_textos(tx):
    return [t for _, _, t in tx if not t.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_"))]


def tem(tx, pedaco):
    return any(simples(pedaco) in simples(t) for t in so_textos(tx))


def igual(tx, texto):
    return any(simples(t) == simples(texto) for t in so_textos(tx))


def tela_de_erro(tx):
    return tem(tx, TITULO_DO_ERRO) or tem(tx, ENTRADA)


def tocar_no_que_fecha(r, texto):
    """Toca no botão que fecha o programa. Sem nenhum programa aberto, o Xvfb recomeça e leva o ponteiro ao centro: o
    ponteiro é conferido na chamada do `mousemove`, antes do clique, e não depois dele."""
    for x, y, t in r.textos_para_clicar():
        if simples(t) == simples(texto):
            xdo("mousemove", str(x), str(y))
            xdo("click", "1")
            return True
    return False


def loja(fotos, nome):
    pasta = tempfile.mkdtemp(prefix=f"t024b-{nome}-", dir=os.environ.get("TMPDIR"))
    montar_loja(pasta)
    lojas[nome] = pasta
    return pasta, os.path.join(pasta, "rustinho.db")


def registro(pasta):
    p = os.path.join(pasta, "registro", "rustinho.log")
    if not os.path.exists(p):
        return []
    with open(p, encoding="utf-8", errors="replace") as f:
        return f.read().splitlines()


def fotografia(pasta):
    """{caminho relativo: SHA-256} de todos os arquivos da pasta de dados."""
    saida = {}
    for raiz, _, arquivos in os.walk(pasta):
        for a in arquivos:
            caminho = os.path.join(raiz, a)
            with open(caminho, "rb") as f:
                saida[os.path.relpath(caminho, pasta)] = hashlib.sha256(f.read()).hexdigest()
    return saida


def caso_t1(fotos):
    pasta, db = loja(fotos, "t1")
    c = sqlite3.connect(db, isolation_level=None)
    modo = c.execute("PRAGMA journal_mode = WAL").fetchone()[0]
    c.close()
    if str(modo).lower() != "wal":
        conferir("T1", "o banco preso dá a frase segura e o toque abre", INCONCLUSIVO, f"journal_mode={modo}")
        return
    trava = sqlite3.connect(db, isolation_level=None, timeout=0)
    trava.execute("BEGIN EXCLUSIVE")
    solto = False
    r = Rustinho(pasta, "TelaInicio", {}, fotos, "t1")
    try:
        t, tx = esperar(r, 25, tela_de_erro)
        st = so_textos(tx)
        if t is None or not tem(tx, TITULO_DO_ERRO):
            r.foto("-sem-erro")
            conferir("T1", "o banco preso dá a tela de erro", REPROVA, f"sem a tela de erro em 25 s: {st!r}")
            return
        r.foto("-erro")
        falhas = []
        if not tem(tx, FRASE_SEGURA):
            falhas.append("sem a frase segura")
        for proibido in ("/", "rustinho.db", "database"):
            if any(proibido in x for x in st):
                falhas.append(f"texto com {proibido!r}")
        if any("Erro" in x for x in st):
            falhas.append("texto com 'Erro'")
        if not igual(tx, "Tentar de novo"):
            falhas.append("sem o 'Tentar de novo'")
        if igual(tx, "Fechar o Rustinho"):
            falhas.append("com o 'Fechar o Rustinho'")
        trava.execute("COMMIT")
        trava.close()
        solto = True
        abriu = None
        if r.clicar("Tentar de novo"):
            abriu, tx2 = esperar(r, 15, lambda tx: tem(tx, ENTRADA))
            if abriu is None:
                r.foto("-depois-do-toque")
                falhas.append(f"o toque em 'Tentar de novo' não abriu em 15 s: {so_textos(tx2)!r}")
        else:
            falhas.append("não deu para tocar em 'Tentar de novo'")
        conferir("T1", "o banco preso dá a frase segura e o toque abre", REPROVA if falhas else OK,
                 "; ".join(falhas) or f"erro em {t:.1f} s; abriu em {abriu:.1f} s")
    finally:
        if not solto:
            try:
                trava.execute("COMMIT")
            except sqlite3.Error:
                pass
            trava.close()
        r.fechar()


def caso_t2(fotos):
    pasta, db = loja(fotos, "t2")
    c = sqlite3.connect(db)
    v = c.execute("PRAGMA user_version").fetchone()[0]
    c.close()
    marca = f"{os.getpid()}-{int(time.time())}"
    lojas["t2_motivo"] = f"MOTIVO_T024B_{marca}"
    estado = ('{"fase": "falhou", "versao_antes": %d, "versao_alvo": %d, "copia": "rustinho.db.antes-t024b.db", '
              '"motivo": "MOTIVO_T024B_%s near x", "guardado_em": "rustinho.db.falha-t024b-%s.db", '
              '"quando": "2026-12-07 00:00:00"}') % (v, v, marca, marca)
    with open(db + ".migracao", "w") as f:
        f.write(estado)
    r = Rustinho(pasta, "TelaInicio", {}, fotos, "t2")
    try:
        t, tx = esperar(r, 20, tela_de_erro)
        st = so_textos(tx)
        if t is None or not tem(tx, TITULO_DO_ERRO):
            r.foto("-sem-erro")
            conferir("T2", "a atualização que falhou diz o que fazer", REPROVA, f"sem a tela de erro: {st!r}")
            return
        r.foto("-erro")
        falhas = []
        if not tem(tx, FRASE_ATUALIZACAO_FALHOU):
            falhas.append("sem a frase da atualização")
        if any("/" in x or "MOTIVO_T024B" in x or "falha-t024b" in x for x in st):
            falhas.append("caminho, motivo ou arquivo guardado na tela")
        if not igual(tx, "Tentar a atualização de novo"):
            falhas.append("sem o 'Tentar a atualização de novo'")
        if igual(tx, "Tentar de novo"):
            falhas.append("com o 'Tentar de novo'")
        if igual(tx, "Fechar o Rustinho"):
            falhas.append("com o 'Fechar o Rustinho'")
        abriu = None
        if r.clicar("Tentar a atualização de novo"):
            abriu, tx2 = esperar(r, 20, lambda tx: tem(tx, ENTRADA))
            if abriu is None:
                r.foto("-depois-do-toque")
                falhas.append(f"o toque na atualização não abriu em 20 s: {so_textos(tx2)!r}")
        else:
            falhas.append("não deu para tocar em 'Tentar a atualização de novo'")
        conferir("T2", "a atualização que falhou diz o que fazer", REPROVA if falhas else OK,
                 "; ".join(falhas) or f"erro em {t:.1f} s; abriu em {abriu:.1f} s")
    finally:
        r.fechar()


def caso_t3(fotos):
    pasta, db = loja(fotos, "t3")
    c = sqlite3.connect(db, isolation_level=None)
    v = c.execute("PRAGMA user_version").fetchone()[0]
    c.execute("CREATE TABLE tabela_de_uma_versao_futura_t024b (id TEXT PRIMARY KEY)")
    c.execute("PRAGMA user_version = %d" % (v + 1))
    c.close()
    lojas["t3_estrutura"] = str(v + 1)
    r = Rustinho(pasta, "TelaInicio", {}, fotos, "t3")
    saiu = None
    try:
        t, tx = esperar(r, 20, tela_de_erro)
        st = so_textos(tx)
        if t is None or not tem(tx, TITULO_DO_ERRO):
            r.foto("-sem-erro")
            conferir("T3", "a versão mais nova fecha sem gravar nada", REPROVA, f"sem a tela de erro: {st!r}")
            return
        r.foto("-erro")
        falhas = []
        if not tem(tx, FRASE_VERSAO_MAIS_NOVA):
            falhas.append("sem a frase da versão mais nova")
        if any("estrutura" in x.lower() or "erro interno" in x.lower() for x in st):
            falhas.append("'estrutura' ou 'erro interno' na tela")
        if igual(tx, "Tentar de novo"):
            falhas.append("com o 'Tentar de novo'")
        if not igual(tx, "Fechar o Rustinho"):
            falhas.append("sem o 'Fechar o Rustinho'")
            conferir("T3", "a versão mais nova fecha sem gravar nada", REPROVA, "; ".join(falhas))
            return
        antes = fotografia(pasta)
        if not tocar_no_que_fecha(r, "Fechar o Rustinho"):
            falhas.append("não deu para tocar em 'Fechar o Rustinho'")
        else:
            try:
                saiu = r.p.wait(10)
            except subprocess.TimeoutExpired:
                r.foto("-nao-fechou")
                falhas.append("o programa não saiu em 10 s")
        if saiu is not None and saiu != 0:
            falhas.append(f"o programa saiu com {saiu}")
        depois = fotografia(pasta)
        if depois != antes:
            mudou = sorted(k for k in set(antes) | set(depois) if antes.get(k) != depois.get(k))
            falhas.append(f"a pasta de dados mudou: {mudou!r}")
        conferir("T3", "a versão mais nova fecha sem gravar nada", REPROVA if falhas else OK,
                 "; ".join(falhas) or f"saiu com 0; {len(antes)} arquivo(s) iguais")
    finally:
        if r.p.poll() is None:
            r.fechar()
        else:
            r.log.close()


def caso_t4():
    falhas = []
    procura = {
        "t1": ("o caminho do banco", lambda l, p: os.path.join(p, "rustinho.db") in l),
        "t2": ("o motivo", lambda l, p: lojas.get("t2_motivo", "?") in l),
        "t3": ("a estrutura", lambda l, p: "estrutura" in l and lojas.get("t3_estrutura", "?") in l),
    }
    for nome, (o_que, achou) in procura.items():
        pasta = lojas.get(nome)
        if pasta is None:
            falhas.append(f"{nome}: a loja não chegou a ser montada")
            continue
        if not any(achou(linha, pasta) for linha in registro(pasta)):
            falhas.append(f"{nome}: o registro não tem {o_que} ({len(registro(pasta))} linha(s))")
    conferir("T4", "o registro tem o detalhe de cada caso", REPROVA if falhas else OK, "; ".join(falhas) or "os três")


def main():
    for p in ("Xvfb", "xdotool", "import", "cargo"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            sys.exit(2)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t024b-")
    os.makedirs(fotos, exist_ok=True)
    import telas_d09
    telas_d09.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: o Xvfb não abriu na tela {TELA}")
            sys.exit(2)
        for codigo, caso in (("T1", caso_t1), ("T2", caso_t2), ("T3", caso_t3)):
            try:
                caso(fotos)
            except Exception:  # noqa: BLE001  (a preparação que falhou é inconclusiva; o roteiro segue)
                detalhe = traceback.format_exc().strip().splitlines()[-1]
                if codigo not in resultados:
                    conferir(codigo, "o caso chegou ao fim", INCONCLUSIVO, detalhe)
        caso_t4()
    finally:
        xvfb.terminate()
        xvfb.wait()
        xvfb_log.close()
        for pasta in [p for k, p in lojas.items() if k in ("t1", "t2", "t3")]:
            destino = os.path.join(fotos, "registro-" + os.path.basename(pasta) + ".log")
            origem = os.path.join(pasta, "registro", "rustinho.log")
            if os.path.exists(origem):
                shutil.copyfile(origem, destino)
            shutil.rmtree(pasta, ignore_errors=True)

    marca = {OK: "✔", REPROVA: "✘", INCONCLUSIVO: "?"}
    for codigo in sorted(resultados):
        estado, nome, detalhe = resultados[codigo]
        print(f"  {marca[estado]} {codigo} [{estado}] {nome} — {detalhe}")
    estados = [e for e, _, _ in resultados.values()]
    print(f"\nRESULTADO: {estados.count(OK)} ok, {estados.count(REPROVA)} reprovadas, "
          f"{estados.count(INCONCLUSIVO)} inconclusivas; fotos em {fotos}")
    sys.exit(1 if REPROVA in estados else 2 if INCONCLUSIVO in estados else 0)


if __name__ == "__main__":
    main()
