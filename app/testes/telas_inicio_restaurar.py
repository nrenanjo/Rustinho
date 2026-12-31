#!/usr/bin/env python3
"""T008 da 008 (E7-7; PEND-30 (a), decisão do proprietário de 26/11/2026): o Rustinho reinstalado oferece restaurar a
loja na primeira tela.

- REINSTALADO: a loja de teste com uma cópia de backup na pasta dela; o banco é apagado (a pasta de backup fica).
  A primeira tela mostra "Restaurar a loja" com a cópia; com a senha de um gerente da cópia, a loja volta e a tela de
  entrada aparece, com a Ana.
- CONTROLE: uma pasta sem cópia nenhuma: a faixa "Restaurar a loja" NÃO aparece (o texto não é fixo).
- DUAS CÓPIAS (B7 da R1 da 008): a mais antiga tem outro nome da loja; escolhida em "Cópia da loja", é ela que volta
  (conferido no banco). Com uma cópia só (o REINSTALADO), a lista tem só um cartão.

    python3 app/testes/telas_inicio_restaurar.py [pasta das fotos]
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from telas_navegacao_casos import Placar, montar_loja, cargo_teste, por_fora, ler, xdo, SENHA, TELA  # noqa: E402
import tela_virtual  # noqa: E402

FAIXA = "Restaurar a loja a partir da cópia"
ROTULO = "Senha de um gerente ou código de recuperação"


def escolher_mais_antiga(r, quantidade, ok):
    # A senha recebe o foco na abertura. A lista vem da mais nova à mais antiga.
    time.sleep(0.6)
    xdo("key", "shift+Tab")
    if not ok("Shift+Tab chega à lista de cópias", r.esperar(lambda: r.tem_igual("TESTE_FOCO:copia_0Combo"))):
        return False
    xdo("key", "Return")

    def escolhas():
        # A hora tem precisão de minuto. Duas cópias podem ter o mesmo texto.
        return {int(m[1]) for _, _, t in r.textos() if (m := re.match(r"^GEO:opcao_([0-9]+):", t))}

    if not ok(f"a lista oferece {quantidade} cópia(s)", r.esperar(lambda: escolhas() == set(range(quantidade))), r.foto("-lista")):
        return False
    if not ok("a cópia mais nova começa com o foco", r.esperar(lambda: r.tem_igual("TESTE_FOCO:opcao_0"))):
        return False
    xdo("key", "End")
    if not ok("Fim chega à cópia mais antiga", r.esperar(lambda: r.tem_igual(f"TESTE_FOCO:opcao_{quantidade-1}"))):
        return False
    xdo("key", "Return")
    return True


def pelo_codigo(placar, fotos):
    """T009b P2 (parecer 89, M5): a cópia da Beta abre pela tela com o código de recuperação da Ana (guardado pela
    montagem da loja num arquivo fora da pasta), digitado como a pessoa digita (minúsculas, com hífens)."""
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-inicio-codigo-")
    arquivo = os.path.join(tempfile.mkdtemp(prefix="rustinho-codigo-"), "codigo.txt")
    try:
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_CODIGO": arquivo}, "montar_loja_de_teste")
        codigo = open(arquivo).read().strip()
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta}, "fazer_backup_por_fora")
        for sufixo in ("", "-wal", "-shm"):
            caminho = os.path.join(pasta, "rustinho.db" + sufixo)
            if os.path.exists(caminho):
                os.remove(caminho)
        r = placar.abrir(pasta, "TelaBoasVindas", {}, fotos, "pelo_codigo")
        try:
            if not ok("código: a primeira tela oferece restaurar", r.esperar(lambda: r.tem(FAIXA), 15), r.foto("-1")):
                return
            r.clicar(FAIXA)
            if not ok("código: o rótulo cita o código de recuperação", r.esperar(lambda: r.tem(ROTULO), 8),
                      r.foto("-2")):
                return
            time.sleep(0.6)
            digitado = "-".join(codigo[i:i + 4] for i in range(0, len(codigo), 4)).lower()
            xdo("type", "--delay", "40", digitado)
            time.sleep(0.3)
            xdo("key", "Return")
            ok("código: restaurada, a tela de entrada aparece com a Ana",
               r.esperar(lambda: r.tem("Quem está usando?") and r.tem("Ana"), 30), r.foto("-3"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        shutil.rmtree(os.path.dirname(arquivo), ignore_errors=True)


def reinstalado(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-inicio-restaurar-")
    try:
        montar_loja(pasta)
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta}, "fazer_backup_por_fora")
        for sufixo in ("", "-wal", "-shm"):
            caminho = os.path.join(pasta, "rustinho.db" + sufixo)
            if os.path.exists(caminho):
                os.remove(caminho)
        r = placar.abrir(pasta, "TelaBoasVindas", {}, fotos, "reinstalado")
        try:
            achou = r.esperar(lambda: r.tem("Encontrei cópias da loja"), 15)
            if not ok("a primeira tela oferece restaurar a loja", achou and r.tem(FAIXA), r.foto("-1")):
                return
            r.clicar(FAIXA)
            # T009b P2 (parecer 89, M5): o rótulo inteiro, que diz que o código de recuperação também abre.
            if not ok("a janelinha pede a senha de um gerente ou o código de recuperação",
                      r.esperar(lambda: r.tem(ROTULO), 8) and r.tem("ou o código de recuperação de um gerente"),
                      r.foto("-2")):
                return
            if not escolher_mais_antiga(r, 1, ok):
                return
            time.sleep(0.6)
            xdo("type", "--delay", "40", SENHA["Ana"])
            time.sleep(0.3)
            xdo("key", "Return")
            ok("restaurada, a tela de entrada aparece com a Ana",
               r.esperar(lambda: r.tem("Quem está usando?") and r.tem("Ana"), 30), r.foto("-3"))
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


NOME_ANTIGO = "Loja da Cópia Antiga"


def duas_copias(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-inicio-duas-copias-")
    try:
        montar_loja(pasta)
        por_fora(pasta, f"INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_nome', '{NOME_ANTIGO}');")
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta}, "fazer_backup_por_fora")
        time.sleep(1.2)  # o nome da cópia tem a hora em segundos: a segunda cópia precisa de outro nome
        por_fora(pasta, "INSERT OR REPLACE INTO config (chave, valor) VALUES ('loja_nome', 'Loja da Cópia Nova');")
        cargo_teste({"RUSTINHO_LOJA_TESTE": pasta}, "fazer_backup_por_fora")
        for sufixo in ("", "-wal", "-shm"):
            caminho = os.path.join(pasta, "rustinho.db" + sufixo)
            if os.path.exists(caminho):
                os.remove(caminho)
        r = placar.abrir(pasta, "TelaBoasVindas", {}, fotos, "duas_copias")
        try:
            if not ok("duas cópias: a primeira tela oferece restaurar",
                      r.esperar(lambda: r.tem(FAIXA), 15), r.foto("-1")):
                return
            r.clicar(FAIXA)
            if not ok("duas cópias: a janelinha oferece outras cópias",
                      r.esperar(lambda: r.tem("Cópia da loja"), 8), r.foto("-2")):
                return
            if not escolher_mais_antiga(r, 2, ok):
                return
            time.sleep(0.6)
            xdo("type", "--delay", "40", SENHA["Ana"])
            time.sleep(0.3)
            xdo("key", "Return")
            if not ok("duas cópias: restaurada, a tela de entrada aparece",
                      r.esperar(lambda: r.tem("Quem está usando?"), 30), r.foto("-4")):
                return
        finally:
            r.fechar()
        nome = ler(pasta, "SELECT valor FROM config WHERE chave = 'loja_nome'")
        ok(f"duas cópias: voltou a cópia escolhida (a mais antiga), e não a mais nova ({nome})",
           nome == [(NOME_ANTIGO,)])
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def sem_copia(placar, fotos):
    ok = placar.ok
    pasta = tempfile.mkdtemp(prefix="rustinho-inicio-sem-copia-")
    try:
        r = placar.abrir(pasta, "TelaBoasVindas", {}, fotos, "sem_copia")
        try:
            abriu = r.esperar(lambda: r.tem("Começar"), 15)
            f = r.foto("-1")
            if ok("CONTROLE: a primeira tela abriu", abriu, f):
                ok("CONTROLE: sem cópia na pasta, não oferece restaurar", not r.tem(FAIXA), f)
                # B5 da R2 da 008: sem cópia na pasta padrão, ainda dá para procurar num pen drive (o seletor do
                # sistema, que a tela virtual não dirige: o caminho da pasta escolhida é provado no núcleo).
                ok("sem cópia, oferece procurar num pen drive ou outra pasta",
                   r.tem("Restaurar de um pen drive ou outra pasta"), f)
        finally:
            r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-inicio-restaurar-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    try:
        for f in (sem_copia, reinstalado, duas_copias, pelo_codigo):
            try:
                f(placar, fotos)
            except Exception as e:
                placar.ok(f"{f.__name__} chegou ao fim ({e!r})", False)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
