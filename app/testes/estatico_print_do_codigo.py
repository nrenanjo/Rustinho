#!/usr/bin/env python3
"""016, R2.8 da T025: a prova das conferências do "Print", sem abrir o Rustinho nem tela (ressalvas R4, R5 e R6 do código).

- R4: a varredura do P8 (`telas_t024_print.py`) acha o código e a matriz depois de 64 MiB e na emenda de dois blocos, não
  acusa um arquivo limpo, vê o PNG que apareceu na pasta da loja antes do primeiro Print e anota (o P8 fica
  inconclusivo) a pasta e o arquivo que não abrem.
- R5: as fotos da janelinha do código (`telas_beta_t009.py` e `telas_t024c_escp_rcop.py`): sem o QR (ou o código) no
  despejo, ou com ele sem tamanho, nenhuma foto fica na pasta; com uma região à mostra, a foto é apagada; com as duas
  cobertas, ela fica.
- R6: a guarda do pacote do Linux, tirada do próprio `verificar-pacotes.yml`: aprova o programa da loja; reprova o
  programa com o modo de teste, o executável que não abre, o arquivo vazio, e quando a ferramenta de leitura falta ou
  para no meio.

    python3 app/testes/estatico_print_do_codigo.py [raiz do projeto]

Sai com 0 (tudo certo) ou 1.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
from unittest import mock

RAIZ = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(__file__), "..", ".."))
sys.path.insert(0, os.path.join(RAIZ, "app", "testes"))
import telas_beta_t009 as t009  # noqa: E402
import telas_t024_print as t024  # noqa: E402
import telas_t024c_escp_rcop as t024c  # noqa: E402
from PIL import Image  # noqa: E402

CODIGO = "ABCD-EFGH-JKMN-PQRS-TVWX"
PNG = b"\x89PNG\r\n\x1a\n"
errados = 0


def conferir(nome, certo, detalhe=""):
    global errados
    errados += not certo
    print(("✔ " if certo else "✘ ") + nome + ("" if certo else f" ({detalhe})"), flush=True)


# ---- R4: a varredura ----

def com_texto(caminho, onde, texto):
    """Um arquivo esparso (não ocupa disco) com `texto` na posição `onde`."""
    with open(caminho, "wb") as f:
        f.seek(onde)
        f.write(texto)
        f.write(b"\0" * 32)
    return caminho


def r4(tmp):
    cima = b"1111111" + b"0101010101" + b"1111111"
    arq = os.path.join(tmp, "arquivo.bin")
    for nome, onde, texto in (
            ("o código depois de 64 MiB", 64 * 1024 * 1024 + 10, CODIGO.encode()),
            ("o código em UTF-16 depois de 64 MiB", 64 * 1024 * 1024 + 10, CODIGO.encode("utf-16-le")),
            ("o código na emenda de dois blocos", t024.BLOCO - 9, CODIGO.encode()),
            ("a matriz na emenda de dois blocos", t024.BLOCO - 11, cima),
            ("a matriz depois de 64 MiB", 64 * 1024 * 1024 + 10, cima)):
        achou = t024.tem_o_codigo(com_texto(arq, onde, texto), CODIGO)
        conferir(f"R4: acha {nome}", achou is True, f"respondeu {achou}")
    limpo = t024.tem_o_codigo(com_texto(arq, 70 * 1024 * 1024, b"01" * 40), CODIGO)
    conferir("R4: não acusa um arquivo limpo", limpo is False, f"respondeu {limpo}")
    os.remove(arq)

    # A situação de antes de abrir, um PNG que nasce antes do primeiro Print, e a varredura do fim.
    casa, loja = os.path.join(tmp, "casa"), os.path.join(tmp, "loja")
    os.makedirs(casa)
    os.makedirs(loja)
    inicio, da_loja = t024.arquivos([casa]), t024.arquivos([loja])

    def varrer():
        return t024.varrer(inicio, da_loja, [casa], loja, tmp, CODIGO)[:2]

    conferir("R4: sem nada novo, a varredura aprova", varrer() == ([], []), str(varrer()))
    with open(os.path.join(loja, "cartao.dat"), "wb") as f:
        f.write(PNG)
    conferir("R4: vê o PNG na pasta da loja antes do primeiro Print", len(varrer()[0]) == 1, str(varrer()))
    os.remove(os.path.join(loja, "cartao.dat"))
    # Um laço de links não abre nem para o administrador (a pasta sem permissão abriria para ele).
    laco = os.path.join(casa, "laco")
    os.symlink("laco", laco)
    p, i = varrer()
    conferir("R4: o arquivo que não abre deixa inconclusivo", p == [] and len(i) == 1, f"{p} {i}")
    os.remove(laco)
    t024.nao_lidos.clear()
    t024.arquivos([os.path.abspath(__file__)])  # não é uma pasta: percorrer falha
    conferir("R4: a pasta que não dá para percorrer é anotada", len(t024.nao_lidos) == 1, str(t024.nao_lidos))
    if os.geteuid() != 0:
        fechada = os.path.join(loja, "fechada")
        os.makedirs(fechada)
        os.chmod(fechada, 0)
        p, i = varrer()
        os.chmod(fechada, 0o700)
        conferir("R4: a pasta sem permissão deixa inconclusivo", p == [] and len(i) == 1, f"{p} {i}")
    with open(os.path.join(RAIZ, "app", "testes", "telas_t024_print.py"), encoding="utf-8") as f:
        caso = f.read().split("def caso_teste(", 1)[1].split("\ndef ", 1)[0]
    ordem = [caso.find(x) for x in ("loja_inicio = ", "abrir_com_destinos(", "criar_loja(", "varrer(", "rr.fechar()")]
    conferir("R4: o P8 fotografa a pasta da loja antes de abrir e varre de novo depois de fechar",
             -1 not in ordem and ordem == sorted(ordem) and caso.rfind("varrer(") > ordem[-1], str(ordem))


# ---- R5: as fotos ----

class Tela:
    """O que as fotos usam do Rustinho dos testes; a tela é branca, e cada ponto da janela é um pixel."""

    def __init__(self, fotos):
        self.fotos, self.nome = fotos, "r5"

    @staticmethod
    def ponto(x, y):
        return x, y


COD, QR = (300.0, 200.0, 200.0, 40.0), (60.0, 140.0, 176.0, 176.0)


def despejo(cod, qr):
    linhas = []
    for nome, r in (("codigoDeRecuperacaoMostrado", cod), ("qrDoCodigoDeRecuperacao", qr)):
        if r:
            linhas.append((0, 0, f"GEO:{nome}:" + ",".join(f"{v:g}" for v in r)))
    return linhas


def r5(tmp):
    def importar(comando, **_):
        if comando[0] == "import":
            Image.new("RGB", (640, 480), "white").save(comando[-1])
        return subprocess.CompletedProcess(comando, 4, "", "")  # 4: o zbarimg não leu nada

    for modulo in (t009, t024c):
        modulo.subprocess = type("Falso", (), {"run": staticmethod(importar)})
        modulo.shutil = type("Falso", (), {"which": staticmethod(lambda p: p), "rmtree": staticmethod(shutil.rmtree)})
    casos = (("com as duas regiões", COD, QR, True), ("sem o QR no despejo", COD, None, False),
             ("com o QR sem tamanho", COD, (60.0, 140.0, 0.0, 0.0), False), ("sem o código no despejo", None, QR, False))

    def pelo_t009(rr, cod, qr):
        return bool(t009.foto_do_codigo(rr, "-foto", despejo(cod, qr))[1])

    def pelo_t024c(rr, cod, qr):
        achados = t024c.foto_do_codigo(rr, "-foto", [("do código", cod), ("do QR", qr)], "foto")
        return any(estado == "reprova" for estado, _ in achados)

    for nome, fotografar in (("t009", pelo_t009), ("t024c", pelo_t024c)):
        for rotulo, cod, qr, fica in casos:
            with tempfile.TemporaryDirectory(dir=tmp) as fotos:
                reprovou = fotografar(Tela(fotos), cod, qr)
                fotos_que_ficaram = os.listdir(fotos)
            conferir(f"R5 ({nome}): {rotulo}, " + ("a foto fica" if fica else "reprova e nenhuma foto fica"),
                     len(fotos_que_ficaram) == fica and reprovou != fica,
                     f"{len(fotos_que_ficaram)} foto(s), reprovou {reprovou}")
        # A cobertura que falha: a foto sai sem o bloco preto do QR.
        modulo = {"t009": t009, "t024c": t024c}[nome]
        original = modulo.foto_coberta
        modulo.foto_coberta = lambda rr, sufixo, _: original(rr, sufixo, COD if nome == "t009" else [COD])
        with tempfile.TemporaryDirectory(dir=tmp) as fotos:
            reprovou = fotografar(Tela(fotos), COD, QR)
            conferir(f"R5 ({nome}): com o QR à mostra na foto, reprova e ela é apagada",
                     reprovou and os.listdir(fotos) == [], f"{len(os.listdir(fotos))} foto(s), reprovou {reprovou}")
        modulo.foto_coberta = original


# ---- R6: a guarda do pacote do Linux ----

def guarda_do_pacote():
    """As linhas do `verificar-pacotes.yml` entre achar o executável (`$B`) no AppImage e apagar a pasta extraída."""
    with open(os.path.join(RAIZ, ".github", "workflows", "verificar-pacotes.yml"), encoding="utf-8") as f:
        texto = f.read()
    achado = re.search(r'\n *test -n "\$B" \|\|[^\n]*\n(.*?)\n *rm -rf squashfs-root', texto, re.S)
    if not achado:
        sys.exit("não achei a guarda do modo de teste no verificar-pacotes.yml")
    return "\n".join(ln.strip() for ln in achado.group(1).splitlines())


def r6(tmp):
    passos = guarda_do_pacote()
    loja = b"\x7fELF\0" + "Não deu para salvar agora. Toque em Print de novo.".encode() + b"\0" * 99
    arquivos = {"loja": loja, "teste": loja + b"--teste-destino-salvar=\0", "vazio": b"", "outro": b"\x7fELF" + b"\0" * 99}
    for nome, dados in arquivos.items():
        with open(os.path.join(tmp, nome), "wb") as f:
            f.write(dados)
    os.symlink(os.path.join(RAIZ, ".github"), os.path.join(tmp, ".github"))
    os.makedirs(os.path.join(tmp, "verificacao"))

    def rodar(programa, falsas=()):
        """Como a CI: `bash -e`. `falsas`: {ferramenta: roteiro} na frente do PATH."""
        with tempfile.TemporaryDirectory(dir=tmp) as bin_:
            for ferramenta, roteiro in dict(falsas).items():
                with open(os.path.join(bin_, ferramenta), "w", encoding="utf-8") as f:
                    f.write("#!/bin/sh\n" + roteiro + "\n")
                os.chmod(os.path.join(bin_, ferramenta), 0o755)
            r = subprocess.run(["bash", "-e", "-c", "set -u\n" + passos], cwd=tmp, capture_output=True, text=True,
                               env={**os.environ, "B": os.path.join(tmp, programa), "PATH": bin_ + ":" + os.environ["PATH"]},
                               timeout=60)
        return r.returncode == 0

    conferir("R6: aprova o programa da loja", rodar("loja"))
    for programa, rotulo in (("teste", "o programa com o modo de teste"), ("nao-existe", "o executável que não abre"),
                             ("vazio", "o arquivo vazio"), ("outro", "um arquivo que não é o Rustinho")):
        conferir(f"R6: reprova {rotulo}", not rodar(programa))
    # A ferramenta que falta (127) e a que para no meio (2), com o programa que TEM o modo de teste: nunca aprova.
    for rotulo, roteiro in (("falta", "exit 127"), ("para no meio da leitura", "exit 2")):
        for ferramenta in ("strings", "grep"):
            conferir(f"R6: não aprova quando o {ferramenta} {rotulo}", not rodar("teste", {ferramenta: roteiro}))
    # Só a segunda leitura falha (a frase foi achada): também não aprova.
    meia = 'case "$*" in *teste-cartao*) exit 2 ;; esac\nPATH=${PATH#*:} exec grep "$@"'
    conferir("R6: não aprova quando só a busca do modo de teste falha", not rodar("teste", {"grep": meia}))


def disco_lento(tmp):
    """Exercita os critérios de P12 e P13, inclusive a ordem entre confirmar e terminar de gravar."""
    from io import BytesIO
    from pathlib import Path

    dados = BytesIO()
    Image.new("RGB", (2400, 1500), "white").save(dados, "PNG")
    inteiro = dados.getvalue()
    for nome, conteudo, antecipado, esperado in (
            ("imagem completa", inteiro, None, (t024.OK, t024.OK)),
            ("pixels pela metade", inteiro[:len(inteiro) // 2], None, (t024.REPROVA, t024.REPROVA)),
            ("sem fechamento do PNG", inteiro[:-12], None, (t024.REPROVA, t024.REPROVA)),
            ("gravação encerrada antes de confirmar", inteiro, "antes", (t024.OK, t024.REPROVA)),
            ("gravação encerrada durante o clique", inteiro, "clique", (t024.OK, t024.REPROVA)),
            ("clique sem botão", inteiro, None, (t024.OK, t024.REPROVA)),
            ("sem leitor", inteiro, None, (t024.INCONCLUSIVO, t024.INCONCLUSIVO))):
        pasta = Path(tmp) / nome
        pasta.mkdir()

        def gravar(n):
            arquivo = pasta / "Lento" / f"Rustinho-{n}.png"
            arquivo.write_bytes(conteudo)
            arquivo.chmod(0o600)

        def esperar(_, frase, prazo):
            if frase == t024.FRASE_SALVO:
                gravar(1)
            if antecipado == "antes" and frase == "Fechar mesmo assim":
                gravar(2)
            return True

        def clicar(frase):
            if frase == "Fechar mesmo assim":
                if antecipado == "clique":
                    gravar(2)
                return nome != "clique sem botão"
            return True

        tela = mock.Mock()
        tela.clicar.side_effect = clicar
        tela.textos.return_value = []
        tela.p.wait.side_effect = lambda prazo: gravar(2) if not antecipado else None
        with mock.patch.multiple(t024, abrir_com_destinos=lambda *a: tela, criar_loja=lambda rr: True,
                                 esperar_texto=esperar, resultados={}), \
                mock.patch.object(t024.d.base, "xdo"), mock.patch.object(t024.time, "sleep"), \
                mock.patch.dict(sys.modules, {"PIL": None} if nome == "sem leitor" else {}):
            t024.caso_disco_lento(pasta, pasta)
            obtido = tuple(t024.resultados[p][0] for p in ("P12", "P13"))
            conferir("P12 e P13 — " + nome, obtido == esperado, str(obtido))


def main():
    with tempfile.TemporaryDirectory(prefix="rustinho-estatico-print-") as tmp:
        for parte in (disco_lento, r4, r5, r6):
            pasta = os.path.join(tmp, parte.__name__)
            os.makedirs(pasta)
            parte(pasta)
    print(f"RESULTADO: {errados} errado(s)")
    return 1 if errados else 0


if __name__ == "__main__":
    sys.exit(main())
