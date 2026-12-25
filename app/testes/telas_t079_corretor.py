#!/usr/bin/env python3
import os
from pathlib import Path
import sqlite3
import subprocess as sp
import sys
import tempfile
import time
from contextlib import contextmanager, closing

sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("RUSTINHO_TELA", ":93")
import tela_virtual
import telas_unidades as u
from telas_unidades import tema, base

fotos = Path(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp())
fotos.mkdir(parents=True, exist_ok=True)
xdo = base.xdo


def exigir(ok, marca):
    if not ok:
        raise AssertionError(marca)


def esperar(r, cond, marca):
    fim = time.monotonic() + 14
    while time.monotonic() < fim:
        t = r.textos()
        if cond(t):
            return t
        time.sleep(.15)
    r.foto("-erro")
    raise AssertionError(marca)


def tem(t, nome):
    return any(s == nome for _, _, s in t)


def geo(t, nome):
    return any(s.startswith("GEO:" + nome + ":") for _, _, s in t)


@contextmanager
def abrir(tag, usuario="Ana", produto=None, config=False):
    tela = "TelaConfiguracoes" if config else "TelaPeca"
    props = {"produtoId": produto} if produto else {}
    r = u.Rustinho(loja, tela, props, str(fotos), tag)
    try:
        r.entrar(usuario)
        esperar(r, lambda t: tem(t, "Aparência" if config else "Salvar"), "abrir " + tag)
        time.sleep(.7)
        if config:
            exigir(r.clicar("Corretor"), "T079_SEM_SECAO")
            esperar(r, lambda t: tem(t, "Corrigir e sugerir palavras"), "opções")
        yield r
    finally:
        r.fechar()
    log = Path(r.saida).read_text(errors="replace")
    exigir(not any(e in log for e in ("TypeError", "ReferenceError", "Binding loop", "is not a type")), tag)


def texto(s):
    xdo("key", "ctrl+a")
    xdo("type", "--delay", "35", s)


def consultar(sql):
    with closing(sqlite3.connect(Path(loja) / "rustinho.db")) as db:
        return db.execute(sql).fetchone()[0]


def preferencia(chave):
    return consultar("SELECT valor FROM usuario_preferencia WHERE chave='corretor_" + chave +
                     "' ORDER BY ordem DESC, id DESC LIMIT 1")


def prova():
    filtro, _, oleo = base.montar_loja(loja)
    with abrir("acesso", "Bia", config=True) as r:
        exigir(tem(r.textos(), "Inglês (EUA)"), "caixa")
    for modo in tema.MODOS:
        tema.gravar_tema(loja, "tela_tema", modo)
        with abrir(modo) as r:
            texto("Juvinho, aut")
            t = esperar(r, lambda t: geo(t,"balaoCorretor") and geo(t,"ondaCorretor"), modo)
            exigir(any(s.startswith("TESTE_FUNDO:") and s.endswith("|" + modo) for _,_,s in t), modo)
            exigir(1 <= sum(s.startswith("GEO:sugestao") for _,_,s in t) <= 3, "limite")
            from PIL import Image
            foto = Image.open(r.foto_janela("-balao")).convert("RGB")
            x,y,w,h = map(round,u.geos(t)["ondaCorretor"])
            tinta = tema.rgb(tema.cores_da_paleta(modo)["erro"])
            xs = {i for i in range(x+5,x+w-5) for j in range(y+h//2,y+h-4)
                  if sum(abs(a-b) for a,b in zip(tinta,foto.getpixel((i,j)))) < 66}
            exigir(len(xs) >= 15,"T079_FOTO_ONDA " + modo)
            xdo("key","Down")
            esperar(r, lambda t: not geo(t,"balaoCorretor") and tem(t,"Juvinho, aut"), "fechar")
        with abrir(modo + "-config", config=True) as r:
            exigir(any("2 vezes" in s for _,_,s in r.textos()), "vazio")
            r.foto("-idiomas")

    for n, (id_, atual) in enumerate([(filtro,"Filtro de óleo"),(oleo,"Óleo 5W30")],1):
        with abrir("uso" + str(n), produto=id_) as r:
            t = esperar(r, lambda t: tem(t,atual), atual)
            y, x = max((y,x) for x,y,s in t if s == atual)
            xdo("mousemove", *map(str,r.ponto(x,y)), "click","1")
            texto("Juvinho, " + str(n))
            esperar(r, lambda t: geo(t,"ondaCorretor"), "ainda desconhecida")
            xdo("key","F2")
            esperar(r, lambda t: tem(t,"Nova peça"), "gravação")
            exigir(consultar("SELECT count(DISTINCT documento) FROM vocabulario_uso "
                             "WHERE chave='juvinho' AND documento LIKE 'produto_salvar:%'") == n, "usos")
    with abrir("aprendeu") as r:
        texto("Juvinho, juv")
        t = esperar(r, lambda t: geo(t,"balaoCorretor") and tem(t,"Juvinho"), "aprendida")
        exigir(not geo(t,"ondaCorretor"), "sublinhado persistiu")
        r.foto("-aprendida")
        xdo("key","Tab")
        esperar(r, lambda t: tem(t,"Juvinho, Juvinho"), "Tab")
    with abrir("lista-bia", "Bia", config=True) as r:
        exigir(not tem(r.textos(),"Juvinho"), "vocabulário misturado")
    with abrir("lista", config=True) as r:
        t = esperar(r, lambda t: tem(t,"Juvinho"), "lista")
        r.foto("-lixeira")
        r.clicar_em(u.geos(t)["esquecer0"])
        esperar(r, lambda t: not tem(t,"Juvinho"), "lixeira")
        exigir(r.clicar("Inglês (EUA)"), "inglês")
        esperar(r, lambda t: preferencia("en_us") == "0", "gravar idioma")
    with abrir("idioma") as r:
        texto("received,")
        esperar(r, lambda t: geo(t,"ondaCorretor"), "inglês desativado")
        texto("Juvinho,")
        time.sleep(.8)
        exigir(geo(r.textos(),"ondaCorretor"), "esquecida")
    with abrir("ultimo", config=True) as r:
        exigir(r.clicar("Português (Brasil)"), "português")
        esperar(r, lambda t: tem(t,"Sem nenhum idioma, o corretor ficou desligado."), "aviso")
        exigir(preferencia("ligado") == "0", "último idioma")
        exigir(r.clicar("Corrigir e sugerir palavras"), "ligar")
        esperar(r, lambda t: tem(t,"O corretor voltou com o português ligado."), "religar")
        exigir(r.clicar("Corrigir e sugerir palavras"), "desligar")
        esperar(r, lambda t: preferencia("ligado") == "0", "desligar")
    for usuario in ("Ana","Bia"):
        with abrir("pessoa-" + usuario, usuario) as r:
            texto("Juvinho, aut")
            t = esperar(r, lambda t: tem(t,"Juvinho, aut"), "digitou")
            if usuario == "Ana":
                time.sleep(1)
                t = r.textos()
                exigir(not geo(t,"ondaCorretor") and not geo(t,"balaoCorretor"), "desligado")
            else:
                esperar(r, lambda t: geo(t,"ondaCorretor") and geo(t,"balaoCorretor"), "outro usuário")
    print("T079_TELA_OK")


base.exigir_isolamento(base.TELA)
xvfb = sp.Popen(tela_virtual.xvfb(base.TELA,"1440x1000x24"))
try:
    time.sleep(1)
    exigir(xvfb.poll() is None, "Xvfb")
    with tempfile.TemporaryDirectory() as loja:
        prova()
finally:
    xvfb.terminate()
    xvfb.wait(10)
