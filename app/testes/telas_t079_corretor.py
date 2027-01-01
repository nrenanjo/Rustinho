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


# O programa carrega os dicionários em segundo plano ao abrir, e até lá não há balão nem onda. No programa de teste (sem
# otimização) a carga leva uns 15 s com a máquina ocupada, e chegou a 48 s (medido em 30/12/2026): a primeira resposta do
# corretor espera por ela, contada da abertura. Tudo o mais continua com os 14 s de sempre.
CARGA_DOS_DICIONARIOS = 90


def esperar_corretor(r, cond, marca):
    """Espera o corretor responder: os 14 s de sempre, depois de os dicionários terem tido tempo de carregar."""
    if getattr(r, "corretor_pronto", False):
        return esperar(r, cond, marca)
    t = esperar(r, cond, marca, max(14, r.aberto_em + CARGA_DOS_DICIONARIOS - time.monotonic()))
    print(f"MEDIDA: o corretor respondeu {time.monotonic() - r.aberto_em:.1f} s depois de abrir ({marca})", flush=True)
    r.corretor_pronto = True
    return t


def esperar(r, cond, marca, segundos=14):
    fim = time.monotonic() + segundos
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
    aberto_em = time.monotonic()
    r = u.Rustinho(loja, tela, props, str(fotos), tag)
    r.aberto_em = aberto_em
    try:
        r.entrar(usuario)
        t = esperar(r, lambda t: tem(t, "Aparência" if config else "Salvar"), "abrir " + tag)
        if config and usuario == "Bia":
            # Dono, 29/12/2026: o Corretor é de cada pessoa e abre para o caixa sem a senha do gerente. O que é da loja, não.
            time.sleep(1)
            t = r.textos()
            exigir(tem(t, "Corretor") and not any("autorize a consulta" in s for _, _, s in t), "o Corretor pediu a senha")
            exigir(tem(t, "Senha do gerente") and not any(tem(t, s) for s in ("Loja", "Vendas", "Simultaneidade", "Fiscal")),
                   "sem a senha, apareceu uma parte da loja")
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


def conferir_ponta(t, modo, lado):
    g = u.geos(t)
    x, _, w, _ = g["balaoCorretor"]
    px, _, pw, _ = g["pontaCorretor"]
    # O GEO mede a origem transformada. Espelhada, a ponta começa na direita.
    centro = px - pw / 2 if lado == "direita" else px + pw / 2
    proporcao = (centro - x) / w
    print("T079", modo, lado, "ponta", round(proporcao, 3))
    exigir(0 < proporcao < .5 if lado == "esquerda" else .5 < proporcao < 1,
           "ponta fora do lado esperado " + modo + " " + lado)


def consultar(sql):
    with closing(sqlite3.connect(Path(loja) / "rustinho.db")) as db:
        return db.execute(sql).fetchone()[0]


def preferencia(chave):
    return consultar("SELECT valor FROM usuario_preferencia WHERE chave='corretor_" + chave +
                     "' ORDER BY ordem DESC, id DESC LIMIT 1")


def prateleira(filtro):
    # Duas fontes de sugestão reais no mesmo campo, uma do cadastro e outra do corretor.
    import telas_navegacao_casos as nav
    nav.por_fora(loja, "UPDATE produto SET local = 'Auto teste' WHERE id = '" + filtro.replace("'", "''") + "'")
    with abrir("prateleira") as r:
        janela = sp.check_output(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                                 env=dict(os.environ, DISPLAY=base.TELA), text=True).split()[0]
        xdo("windowsize", janela, "1280", "540")
        xdo("windowmove", janela, "0", "0")
        time.sleep(1)

        def rolar(sentido):
            xdo("mousemove", "45", "410", "click", "--repeat", "16", "--delay", "50", sentido)
            time.sleep(.8)

        def local(t):
            return next(((x, y) for x, y, s in t if s == "Ex.: A-03"
                         and 135 < y < 510), None)

        rolar("5")
        esperar(r, local, "local na prateleira visível")
        # Na ficha em duas colunas o local cabe mesmo no topo. Em uma coluna a roda o tira do recorte.
        xdo("windowsize", janela, "800", "540")
        time.sleep(.8)
        rolar("5")
        t = esperar(r, local, "local na prateleira visível em uma coluna")
        xdo("mousemove", *map(str, r.ponto(*local(t))), "click", "1")
        texto("aut")
        esperar_corretor(r, lambda t: geo(t, "balaoCorretor") and tem(t, "Auto teste"), "duas sugestões")
        r.foto("-duas")
        rolar("4")
        t = esperar(r, lambda t: not geo(t, "balaoCorretor"), "corretor fora da ficha")
        r.foto("-fora")
        exigir(any(s == "aut" and y > 540 for _, y, s in t), "o local ainda está no recorte")
        exigir(not tem(t, "Auto teste"), "sugestão da prateleira ficou solta")
        xdo("key", "Tab")
        time.sleep(.6)
        rolar("5")
        esperar(r, lambda t: tem(t, "aut"), "Tab fora do recorte alterou o local")
        r.foto("-tab")


def barras_de_busca():
    for tela, digitado, esperado in (("TelaInicio", "pneum", None),
                                     ("TelaPecas", "rolam", "rolamento"),
                                     ("TelaVender", "paraf", "parafuso")):
        nome = "busca-" + tela
        barra = "buscaDaInicio" if tela == "TelaInicio" else "campoDeBusca"
        inicio = time.monotonic()
        r = u.Rustinho(loja, tela, {}, str(fotos), nome)
        r.aberto_em = inicio
        try:
            r.entrar("Ana")
            t = esperar(r, lambda t: geo(t, barra), nome + " abriu")
            r.clicar_em(u.geos(t)[barra])
            texto(digitado)
            t = esperar_corretor(r, lambda t: geo(t, "balaoCorretor") and tem(t, digitado), nome)
            if esperado:
                exigir(tem(t, esperado), nome + " oferece " + esperado)
            r.foto_janela("-sugestao")
            texto("1234567890123")
            esperar(r, lambda t: tem(t, "1234567890123"), nome + " número")
            time.sleep(.6)
            t = r.textos()
            exigir(not geo(t, "balaoCorretor") and not geo(t, "ondaCorretor"), nome + " código intacto")
            print("T079_BUSCA_TELA_OK", tela, digitado, flush=True)
        finally:
            r.fechar()
        log = Path(r.saida).read_text(errors="replace")
        exigir(not any(e in log for e in ("TypeError", "ReferenceError", "Binding loop", "is not a type")), nome)


def prova():
    filtro, _, oleo = base.montar_loja(loja)
    barras_de_busca()
    prateleira(filtro)
    with abrir("acesso", "Bia", config=True) as r:
        exigir(tem(r.textos(), "Inglês (EUA)"), "caixa")
    for modo in tema.MODOS:
        tema.gravar_tema(loja, "tela_tema", modo)
        with abrir(modo) as r:
            texto("Juvinho, aut")
            t = esperar_corretor(r, lambda t: geo(t,"balaoCorretor") and geo(t,"ondaCorretor"), modo)
            exigir(any(s.startswith("TESTE_FUNDO:") and s.endswith("|" + modo) for _,_,s in t), modo)
            exigir(sum(s.startswith("GEO:sugestao") for _,_,s in t) == 4, "quatro opções para aut")
            opcoes = [s.casefold() for _, _, s in t]
            for palavra in ["automóvel", "automático", "automação", "autor"]:
                exigir(palavra in opcoes, f"R12 {modo} faltou {palavra} para aut")
            from PIL import Image
            foto = Image.open(r.foto_janela("-balao")).convert("RGB")
            conferir_ponta(t, modo, "esquerda")
            x,y,w,h = map(round,u.geos(t)["ondaCorretor"])
            tinta = tema.rgb(tema.cores_da_paleta(modo)["erro"])
            xs = {i for i in range(x+5,x+w-5) for j in range(y+h//2,y+h-4)
                  if sum(abs(a-b) for a,b in zip(tinta,foto.getpixel((i,j)))) < 66}
            exigir(len(xs) >= 15,"T079_FOTO_ONDA " + modo)
            xdo("key","Down")
            esperar(r, lambda t: not geo(t,"balaoCorretor") and tem(t,"Juvinho, aut"), "fechar")
            longo = ("Suporte do conjunto do motor dianteiro com anel de vedacao e parafusos "
                     "para montagem do modelo aut")
            texto(longo)
            t = esperar_corretor(r, lambda t: tem(t, longo) and geo(t, "pontaCorretor"), "sugestão na direita")
            r.foto_janela("-balao-direita")
            conferir_ponta(t, modo, "direita")
            xdo("key", "Down")
            esperar(r, lambda t: not geo(t, "balaoCorretor") and tem(t, longo), "fechar na direita")
            texto("Kit Rolam")
            t = esperar_corretor(r, lambda t: geo(t, "balaoCorretor") and tem(t, "Rolamento"), "R12 Rolamento " + modo)
            r.foto_janela("-rolamento")
            xdo("key", "Tab")
            esperar(r, lambda t: tem(t, "Kit Rolamento") and not geo(t, "balaoCorretor"), "R12 Tab " + modo)
        with abrir(modo + "-config", config=True) as r:
            exigir(any("2 vezes" in s for _,_,s in r.textos()), "vazio")
            r.foto("-idiomas")

    for n, (id_, atual) in enumerate([(filtro,"Filtro de óleo"),(oleo,"Óleo 5W30")],1):
        with abrir("uso" + str(n), produto=id_) as r:
            t = esperar(r, lambda t: tem(t,atual), atual)
            y, x = max((y,x) for x,y,s in t if s == atual)
            xdo("mousemove", *map(str,r.ponto(x,y)), "click","1")
            texto("Juvinho, " + str(n))
            esperar_corretor(r, lambda t: geo(t,"ondaCorretor"), "ainda desconhecida")
            xdo("key","F2")
            esperar(r, lambda t: tem(t,"Nova peça"), "gravação")
            exigir(consultar("SELECT count(DISTINCT documento) FROM vocabulario_uso "
                             "WHERE chave='juvinho' AND documento LIKE 'produto_salvar:%'") == n, "usos")
    with abrir("aprendeu") as r:
        texto("Juvinho, juv")
        t = esperar_corretor(r, lambda t: geo(t,"balaoCorretor") and tem(t,"Juvinho"), "aprendida")
        # Com o balão aberto, a onda indica também o trecho que será completado.
        exigir(geo(t,"ondaCorretor"), "faltou indicar o trecho a completar")
        r.foto("-aprendida")
        xdo("key","Tab")
        esperar(r, lambda t: tem(t,"Juvinho, Juvinho"), "Tab")
        time.sleep(.8)
        t = r.textos()
        exigir(not geo(t,"balaoCorretor") and not geo(t,"ondaCorretor"), "sublinhado persistiu")
        r.foto("-sem-onda")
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
        esperar_corretor(r, lambda t: geo(t,"ondaCorretor"), "inglês desativado")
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
                esperar_corretor(r, lambda t: geo(t,"ondaCorretor") and geo(t,"balaoCorretor"), "outro usuário")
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
