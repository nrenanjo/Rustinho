#!/usr/bin/env python3
"""T107. Na P84, o topo abre os seletores diretamente. Uma pasta inteira, com as subpastas,
vai à mesma importação de arquivos. O F2 abre a seleção múltipla. Arrastar vale na tela toda.
Ao aceitar Downloads, os dois XMLs de notas/2026 aparecem pelo nome nos motivos de recusa.
Cancelar cada seletor devolve os dois botões.

    python3 app/testes/telas_compras_pasta_t107.py [pasta para as fotos]
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_importar_cadastros as imp  # noqa: E402
import telas_navegacao_guiada as nav  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ  # noqa: E402
import tela_virtual  # noqa: E402

base.TELA = os.environ.get("RUSTINHO_TELA", ":96")
nav.TELA = base.TELA
imp.TELA = base.TELA
TELA = base.TELA
QML = os.path.join(RAIZ, "app", "qml", "TelaCompras.qml")
TITULO_PASTA = "Escolha a pasta com os XMLs das notas de compra"
TITULO_ARQUIVOS = "Escolha os XMLs das notas de compra"
NOTA = "nota-da-subpasta.xml"
OUTRA = "segunda-nota.xml"
TITULO_JANELINHA = "Trazer notas de compra pelo XML"
TITULO_MOTIVOS = "Arquivos que não entraram"


def estatica(caminho=QML):
    """[(o que falta)] no código."""
    t = open(caminho, encoding="utf-8").read()
    faltas = []
    m = re.search(r"Cabecalho\s*\{\s*id: cabecalhoDeCompras(.*?)\n        \}", t, re.S)
    if not m:
        faltas.append("não achei o topo (cabecalhoDeCompras)")
    else:
        topo = m.group(1)
        if not re.search(r'text: "Escolher uma pasta"[^}]*onClicked: seletorPasta\.open\(\)', topo):
            faltas.append("a pasta não abre diretamente no topo")
        if not re.search(r'text: "Importar XML"[^}]*atalho: "F2"[^}]*onClicked: seletor\.open\(\)', topo):
            faltas.append("Importar XML não abre o seletor de arquivos")
    if not re.search(r'sequence: "F2"[^}]*onActivated: seletor\.open\(\)', t):
        faltas.append("F2 não abre o seletor de arquivos")
    if TITULO_JANELINHA in t or "escolherImportacao" in t:
        faltas.append("sobrou a escolha intermediária")
    if not re.search(r"DropArea \{\s*anchors.fill: parent.*?evento\.hasUrls.*?tela\.importar\(evento\.urls\)", t, re.S):
        faltas.append("a tela não aceita o lote arrastado")
    if not re.search(r"FolderDialog\s*\{[^}]*onAccepted:\s*tela\.importar\(\[selectedFolder\]\)", t, re.S):
        faltas.append("a pasta não vai à mesma importação")
    if "fileMode: FileDialog.OpenFiles" not in t:
        faltas.append("a janela de arquivos não escolhe mais vários arquivos")
    for tipo, alvo in (("FileDialog", "selectedFiles"), ("FolderDialog", "[selectedFolder]")):
        seletor = re.search(r"\n    " + tipo + r" \{(.*?)\n    \}", t, re.S)
        corpo = seletor.group(1) if seletor else ""
        if f"onAccepted: tela.importar({alvo})" not in corpo:
            faltas.append(f"{tipo} deixou de importar a escolha confirmada")
        if not re.search(r"onRejected:\s*if \(tela\.visible\) tela\.focarBusca\(\)\s*$", corpo):
            faltas.append(f"cancelar {tipo} não devolve a escolha para Compras")
    return faltas


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def botao(tx, nome):
    return any(x.startswith("TOQUE:") and x.split("|")[3] == nome and x.split("|")[-1] == "1" for x in tx)


def medidas(tx, prefixo):
    return next((tuple(map(int, t[len(prefixo):].split(","))) for t in tx if t.startswith(prefixo)), ())


def recusa_visivel(tx, nome):
    """O arquivo `nome` aparece inteiro na lista, dentro do cartão dos motivos."""
    cartao = medidas(tx, "GEO:cartaoArquivosNaoEntraram:")
    lista = medidas(tx, "GEO:listaArquivosNaoEntraram:")
    if not cartao or not lista:
        return False
    a, b, largura, altura = cartao
    x, y, w, h = lista
    if not (a <= x < x + w <= a + largura and b <= y < y + h <= b + altura):
        return False
    # RET contém o texto original. O segundo campo de TEXTO é o truncated do próprio Text.
    inteiras = [medidas(tx, f"GEO:{m[1]}:") for t in tx
                if (m := re.match(r"TEXTO:(nomeRecusaCompra\d+):[1-9]\d*\|0\|", t))]
    for t in tx:
        if not t.startswith("RET:"):
            continue
        numeros, _, dono, texto = t[4:].split("|", 3)
        if dono != "LinhaBase" or texto != nome:
            continue
        # GEO arredonda para pixels inteiros. RET traz décimos e o recorte dos pais.
        px, py, pw, ph, largura_texto, altura_texto, _, cx, cy, cw, ch = map(float, numeros.split(","))
        if (any(len(g) == 4 and all(abs(i - j) <= 0.5 for i, j in zip(g, (px, py, pw, ph))) for g in inteiras)
                and all(abs(i - j) <= 0.5 for i, j in zip(lista, (cx, cy, cw, ch)))
                and 0 < largura_texto <= pw and 0 < altura_texto <= ph
                and cx <= px and px + pw <= cx + cw and cy <= py and py + ph <= cy + ch):
            return True
    return False


def abrir_motivos(r, ok, quando, quantos):
    """O aviso da importação no vão: a conta certa e o "Ver os motivos", que abre a lista na janelinha, no mesmo vão."""
    # Nenhuma nota entrou, e a pessoa continua em Compras, onde estão os motivos: a frase não manda ir lá.
    frase = "1 arquivo não entrou." if quantos == 1 else f"{quantos} arquivos não entraram."
    t = r.esperar_vao(lambda x: base.pilula_no_vao(x, frase) == "", 20)
    ok(f"TELA: {quando}, o aviso no vão diz \"{frase}\"", base.pilula_no_vao(t, frase) == "",
       f"{base.pilula_no_vao(t, frase)}; foto {r.foto('-aviso')}")
    clicou = r.clicar_no_preto()
    time.sleep(0.6)
    t = r.esperar_vao()
    ok(f"TELA: {quando}, o clique no preto preserva o aviso com botão",
       clicou and base.pilula_no_vao(t, frase) == "", r.foto("-aviso-depois-do-clique"))
    if r.clicar_na_pilula(frase, "botao") != "Ver os motivos":
        ok(f"TELA: {quando}, o aviso tem o \"Ver os motivos\"", False, r.foto("-sem-botao"))
        return False
    t = r.esperar_vao(lambda x: base.janelinha_no_vao(x) == "" and any(y[2] == TITULO_MOTIVOS for y in x))
    abriu = base.janelinha_no_vao(t) == "" and any(y[2] == TITULO_MOTIVOS for y in t)
    ok(f"TELA: {quando}, o \"Ver os motivos\" abre a lista numa janelinha, no vão", abriu,
       f"{base.janelinha_no_vao(t)}; foto {r.foto('-motivos')}")
    return abriu


def fechar_motivos(r, ok, quando):
    """Fechar a lista não apaga nada: Compras continua ativa e com a linha dos que não entraram."""
    xdo("key", "Escape")
    t = r.esperar_vao(lambda x: not base.geos_de(x, "fundoDaJanelinha"))
    tx = [y[2] for y in t]
    ok(f"TELA: {quando}, o Esc fecha a lista e fica em Compras, que continua a dizer quantos não entraram",
       not base.geos_de(t, "fundoDaJanelinha") and botao(tx, "Importar XML") and bool(base.geos_de(t, "faixaNaoEntraram")),
       r.foto("-motivos-fechados"))


def cancelar_e_conferir(r, seletor, titulo):
    xdo("windowfocus", "--sync", seletor[4])
    xdo("key", "Escape")
    fim = time.monotonic() + 10
    while nav.janela_de_arquivos(titulo, segundos=0):
        if time.monotonic() >= fim:
            return False
        time.sleep(0.1)
    nav.devolver_teclado()
    if not r.esperar("Escolher uma pasta", 5):
        return False
    tx = [t for _, _, t in r.textos_para_clicar()]
    return (not any(TITULO_JANELINHA in t for t in tx)
            and botao(tx, "Importar XML") and botao(tx, "Escolher uma pasta"))


def ver_motivos(r):
    if not r.esperar("Ver os motivos", 10):
        raise RuntimeError("a lista de recusas não foi oferecida")
    r.clicar("Ver os motivos")
    if not r.esperar("Arquivos que não entraram", 5):
        raise RuntimeError("não abriu a lista de recusas")


def testar_recusas(visivel):
    cartao = "GEO:cartaoArquivosNaoEntraram:10,10,400,170"
    lista = "GEO:listaArquivosNaoEntraram:20,60,360,60"

    def linha(nome, y, cortada=0):
        return [f"GEO:nomeRecusaCompra{y}:20,{y},360,20", f"TEXTO:nomeRecusaCompra{y}:1|{cortada}|0|1",
                f"RET:20,{y},360,20,180,20,180,20,60,360,60|1|LinhaBase|{nome}"]

    topo = [cartao, lista, *linha(NOTA, 60), *linha(OUTRA, 110), OUTRA]
    fim = [cartao, lista, *linha(NOTA, 30), *linha(OUTRA, 100)]
    fora = [cartao, lista, *linha(NOTA, 60)]
    fora[-1] = fora[-1].replace("LinhaBase", "Aviso")
    corte = [cartao, lista, *linha(NOTA, 60, 1), *linha(OUTRA, 90)]
    sem_medida = [cartao, lista, linha(NOTA, 60)[-1]]
    if visivel(corte, NOTA) or not visivel(corte, OUTRA) or visivel(sem_medida, NOTA):
        raise AssertionError("Cada recusa precisa da própria confirmação de que o texto saiu inteiro")
    if visivel(topo, OUTRA) or visivel(fim, NOTA) or visivel(topo[1:], NOTA) or visivel(fora, NOTA):
        raise AssertionError("Um nome solto, recortado ou sem o cartão contou como recusa visível")
    if not visivel(topo, NOTA) or not visivel(fim, OUTRA):
        raise AssertionError("Faltou reconhecer uma linha inteira no começo ou no fim da lista")


def main():
    certo = True

    def ok(nome, condicao, detalhe=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" ({detalhe})"))
        certo &= bool(condicao)

    faltas = estatica()
    ok("ESTÁTICA: o topo abre os seletores de arquivos (F2) e de pasta, sem passo intermediário",
       not faltas,
       str(faltas))

    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else ""
    if not fotos or os.path.realpath(fotos) == os.path.realpath(RAIZ):
        fotos = tempfile.mkdtemp(prefix="rustinho-fotos-t107-")
    os.makedirs(fotos, exist_ok=True)
    raiz = tempfile.mkdtemp(prefix="rustinho-t107-")
    pasta = os.path.join(raiz, "loja")
    casa = tempfile.mkdtemp(prefix="casa-", dir=raiz)
    sub = os.path.join(casa, "Downloads", "notas", "2026")
    os.makedirs(sub)
    shutil.copy(nav.EXEMPLO, os.path.join(sub, NOTA))
    shutil.copy(nav.EXEMPLO,
                os.path.join(sub, OUTRA))
    # A pasta é lida em ordem de nome. Entre nota e segunda, force a rolagem do cartão.
    for i in range(20):
        shutil.copy(nav.EXEMPLO, os.path.join(sub, f"recusa-{i:02}.xml"))
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    antes = os.environ.get("RUSTINHO_ARGS_TESTE")
    os.environ["RUSTINHO_ARGS_TESTE"] = ((antes or "") + " --medir-toque").strip()
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        base.montar_loja(pasta)
        imp.por_fora(pasta, "UPDATE config SET valor = '11444777000161' WHERE chave = 'loja_cnpj';")
        r = nav.Rustinho(pasta, "TelaCompras", {}, fotos, "compras", casa)
        try:
            r.entrar("Ana")
            time.sleep(1)
            tx = [t for _, _, t in r.textos()]
            if not botao(tx, "Importar XML"):
                raise RuntimeError(f"INSTRUMENTAÇÃO: Compras não abriu (foto {r.foto('-instr')})")
            pilha = next(t for t in tx if t.startswith("TESTE_PILHA:"))
            f = r.foto("-1-tela")
            ok("TELA: os dois seletores ficam no topo",
               botao(tx, "Escolher uma pasta") and botao(tx, "Importar XML"), f"foto {f}")
            if botao(tx, "Escolher uma pasta"):
                r.clicar("Escolher uma pasta")
                time.sleep(2)
                janela = nav.janela_de_arquivos(TITULO_PASTA)
                ok("TELA: abre a janela de pasta", janela is not None, f"foto {r.foto('-2-janela')}")
                if janela:
                    # Na janela à parte (Qt 6.8 e 6.12), subir marca a pasta de onde se veio (Downloads); Abrir.
                    x, y, largura, altura, _ = janela
                    xdo("mousemove", str(x + 41), str(y + 41), "click", "1")
                    time.sleep(1.5)
                    xdo("mousemove", str(x + largura - 180), str(y + altura - 30), "click", "1")
                    time.sleep(4)
                    nav.devolver_teclado()
                    # Na pasta há 22 arquivos, e nenhum é desta loja.
                    abriu = abrir_motivos(r, ok, "aceita a pasta", 22)
                    fim = time.time() + 20
                    primeira = chegou = False
                    while abriu and time.time() < fim and not chegou:
                        tx = [t for _, _, t in r.textos_para_clicar()]
                        lista = medidas(tx, "GEO:listaArquivosNaoEntraram:")
                        rolagem = medidas(tx, "ROLAGEM:listaArquivosNaoEntraram:")
                        if lista and rolagem:
                            pos, total, altura, origem, no_fim, _ = rolagem
                            if pos == origem and total > altura and recusa_visivel(tx, NOTA):
                                primeira = True
                            if primeira and not no_fim:
                                x, y, w, h = lista
                                xdo("mousemove", str(x + w // 2), str(y + h // 2),
                                    "click", "--repeat", "5", "--delay", "100", "5")
                            chegou = primeira and pos > origem and no_fim and recusa_visivel(tx, OUTRA)
                        if not chegou:
                            time.sleep(1)
                    ok("TELA: a importação chega aos dois XMLs de notas/2026", chegou, f"foto {r.foto('-3-depois')}")
                    fechar_motivos(r, ok, "vistos os 22")
                    tx = [t for _, _, t in r.textos_para_clicar()]
                    ok("TELA: aceitar a pasta fecha a escolha de XML e mantém Compras ativa",
                       nav.janela_de_arquivos(TITULO_PASTA, segundos=0) is None
                       and pilha in tx and "Compras" in tx and botao(tx, "Importar XML")
                       and botao(tx, "Escolher uma pasta") and not any(TITULO_JANELINHA in t for t in tx))
            nav.devolver_teclado()
            xdo("key", "F2")
            arquivos = nav.janela_de_arquivos(TITULO_ARQUIVOS)
            ok("TELA: o F2 abre a janela de arquivos", arquivos is not None,
               f"foto {r.foto('-4-arquivos')}")
            if arquivos:
                voltou = cancelar_e_conferir(r, arquivos, TITULO_ARQUIVOS)
                ok("TELA: cancelar arquivos devolve as duas escolhas", voltou, r.foto("-5-cancelou-arquivos"))
            r.clicar("Escolher uma pasta")
            pasta_xml = nav.janela_de_arquivos(TITULO_PASTA)
            ok("TELA: a segunda escolha abre a pasta", pasta_xml is not None)
            if pasta_xml:
                voltou = cancelar_e_conferir(r, pasta_xml, TITULO_PASTA)
                ok("TELA: cancelar pasta devolve as duas escolhas", voltou, r.foto("-6-cancelou-pasta"))
                tx = [t for _, _, t in r.textos_para_clicar()]
                ok("TELA: um Esc fecha só o seletor e fica em Compras",
                   pilha in tx and botao(tx, "Importar XML") and not any(TITULO_JANELINHA in t for t in tx))

            alvo = os.path.join(casa, "Downloads", "um-arquivo.xml")
            shutil.copy(nav.EXEMPLO, alvo)
            r.clicar("Importar XML")
            arquivos = nav.janela_de_arquivos(TITULO_ARQUIVOS)
            ok("TELA: o botão abre a seleção de arquivos", arquivos is not None)
            if arquivos:
                xdo("windowfocus", "--sync", arquivos[4])
                xdo("key", "ctrl+l")
                time.sleep(0.5)
                xdo("type", "--delay", "20", alvo)
                xdo("key", "Return")
                time.sleep(3)
                r.fechou(TITULO_ARQUIVOS)
                tx = [t for _, _, t in r.textos_para_clicar()]
                ok("TELA: aceitar um arquivo fecha o seletor e mantém Compras",
                   nav.janela_de_arquivos(TITULO_ARQUIVOS, segundos=0) is None and pilha in tx
                   and botao(tx, "Importar XML") and not any(TITULO_JANELINHA in t for t in tx), r.foto("-7-aceitou-arquivo"))
                if abrir_motivos(r, ok, "aceito um arquivo", 1):
                    ok("TELA: o arquivo escolhido aparece com o motivo",
                       recusa_visivel([t for _, _, t in r.textos()], "um-arquivo.xml"), r.foto("-8-motivo"))
                    fechar_motivos(r, ok, "visto o motivo")
                    ver_motivos(r)
                    ok("TELA: a linha de Compras reabre a mesma recusa",
                       recusa_visivel([t for _, _, t in r.textos()], "um-arquivo.xml"), r.foto("-9-reaberta"))
            with open(r.saida, encoding="utf-8", errors="replace") as reg:
                erros = [linha.strip() for linha in reg if "TypeError" in linha or "ReferenceError" in linha]
            ok("nenhum TypeError/ReferenceError no registro", not erros, str(erros[:3]))
        finally:
            r.fechar()

        # O seletor de reserva do Qt no Xvfb só marcou uma linha. Exercite a
        # seleção múltipla no seletor do Linux com uma pasta só com os dois XMLs.
        casa_nativa = tempfile.mkdtemp(prefix="seletor-", dir=raiz)
        os.makedirs(os.path.join(casa_nativa, "Downloads"))
        novos = ("teste-a.xml", "teste-b.xml")
        for nome in novos:
            shutil.copy(nav.EXEMPLO, os.path.join(casa_nativa, "Downloads", nome))
        from unittest.mock import patch
        with patch.dict(os.environ, QT_QPA_PLATFORMTHEME="gtk3", GSETTINGS_BACKEND="memory",
                        GDK_BACKEND="x11", DBUS_SESSION_BUS_ADDRESS="unix:path=" + os.path.join(casa_nativa, "sem-bus")):
            r = nav.Rustinho(pasta, "TelaCompras", {}, fotos, "varios", casa_nativa)
        try:
            r.entrar("Ana")
            tx = [t for _, _, t in r.textos_para_clicar()]
            pilha = next(t for t in tx if t.startswith("TESTE_PILHA:"))
            for escolha, titulo in (("Importar XML", TITULO_ARQUIVOS), ("Escolher uma pasta", TITULO_PASTA)):
                r.clicar(escolha)
                janela = nav.janela_de_arquivos(titulo)
                voltou = janela and cancelar_e_conferir(r, janela, titulo)
                ok("TELA: cancelar no Linux devolve as duas escolhas em " + escolha, voltou)
                if not voltou:
                    r.foto("-cancelamento")
                    raise RuntimeError("O seletor do Linux não devolveu a escolha")
            r.clicar("Importar XML")
            arquivos = nav.janela_de_arquivos(TITULO_ARQUIVOS)
            ok("TELA: abre a seleção múltipla", arquivos is not None)
            if arquivos:
                xdo("windowfocus", "--sync", arquivos[4])
                time.sleep(1)
                xdo("key", "ctrl+a")
                time.sleep(0.5)
                r.foto("-1-multiplos")
                xdo("key", "Return")
                time.sleep(3)
                nav.devolver_teclado()
                tx = [t for _, _, t in r.textos_para_clicar()]
                ok("TELA: aceitar fecha o seletor e a escolha sem sair de Compras",
                   nav.janela_de_arquivos(TITULO_ARQUIVOS, segundos=0) is None and pilha in tx
                   and botao(tx, "Importar XML") and not any(TITULO_JANELINHA in t for t in tx))
                abriu = abrir_motivos(r, ok, "aceitos dois arquivos", 2)
                tx = [t for _, _, t in r.textos()]
                ok("TELA: os dois arquivos escolhidos chegam juntos à lista",
                   abriu and all(recusa_visivel(tx, nome) for nome in novos), r.foto("-2-resultado"))
                if abriu:
                    fechar_motivos(r, ok, "vistos os dois")
                    ver_motivos(r)
                    tx = [t for _, _, t in r.textos_para_clicar()]
                    ok("TELA: a linha de Compras reabre as duas recusas",
                       all(recusa_visivel(tx, nome) for nome in novos), r.foto("-3-reabertas"))
        finally:
            r.fechar()
    finally:
        if antes is None:
            os.environ.pop("RUSTINHO_ARGS_TESTE", None)
        else:
            os.environ["RUSTINHO_ARGS_TESTE"] = antes
        shutil.rmtree(raiz, ignore_errors=True)
        xvfb.terminate()
        xvfb.wait()
    print(f"\nfotos em {fotos}")
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    testar_recusas(recusa_visivel)
    main()
