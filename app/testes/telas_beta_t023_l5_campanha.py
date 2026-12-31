#!/usr/bin/env python3
"""0.9.19 Beta, T023 (L5, a campanha visual; `plano_T023.md` §4, item 3; parecer 108, M-1): três temas, três tamanhos,
todas as telas.

O nome do roteiro segue os da Beta (`telas_beta_*`); o plano o chamou de `telas_l5_campanha.py`.

Abre o Rustinho de verdade numa tela virtual (Xvfb), no ambiente neutro dos outros roteiros (`telas_d09`: só X11, sem o
tema do desktop) e com a rede isolada (`exigir_isolamento`). Para cada tema (cinza, preto AMOLED e Planeta Roxo, como o
`telas_tema_0918.py` grava na loja) e cada tela, entra como a Ana e mede a tela em três tamanhos de janela:

  - a janela mínima do programa (340 × 480, `Main.qml`), 1366 × 768 e 1920 × 1080 (decisão técnica registrada aqui:
    o 9.1 herdado não fixa os números).

As telas são as da volta do `telas_tema_0918.py` (as da navegação) mais as seções que faltavam e as da Beta: entrada,
Usuários, Configurações › Loja, as boas-vindas, o "Juntar este computador" (juntar), a abertura com defeito (dados de uma
versão mais nova, como o T3 da T024b) e a loja de antes da Beta (a amostra da T009b). As quatro últimas aparecem antes de
uma loja aberta: o tema vem da loja, e elas ficam no tema padrão; nos outros dois temas, "não se aplica" (dito e contado).

Em cada tela, tema e tamanho, pelo que o próprio programa informa (`--textos-da-tela --medir-toque`: as linhas RET: dos
textos e TOQUE: dos controles) e pela foto da janela:

  C1. Nada cortado na largura: nenhum texto, botão, lista ou campo à vista passa da borda esquerda ou direita da janela
      (a regra do `telas_janelinhas_altura.py`: o controle inteiro dentro do fundo). Na altura a tela rola: o que fica
      abaixo não conta.
  C2. Nenhum campo de texto à vista espremido (menos de 40 de largura).
  C3. Nenhum texto desenhado por cima de outro (o desenho de cada um, como no `telas_toque_celular.py`).
  C4. Contraste mínimo dos textos à vista, medido nos pixels da foto (a cor mais frequente é o fundo; a de maior
      contraste com ela é a letra): 4,5:1, ou 3:1 para letra grande (uma linha só com 30 px ou mais de altura). Fica de
      fora o texto de um botão desligado (a regra do WCAG) e o texto já contado como sobreposto.
  C5. Nenhum TypeError nem ReferenceError nos registros.

Cada achado sai numa linha "✘" e no arquivo `achados.json` da pasta das fotos. As folhas de fotos (uma por tema e tamanho,
`folha-<tema>-<tamanho>.png`) ficam na mesma pasta. O roteiro só mede: um defeito achado vira registro em `_reversa_bugs/`.

Saída: 0 sem achados; 1 algum achado; 2 inconclusivo (falta programa, a tela virtual não abriu, a loja não montou ou a
rede não está isolada). O inconclusivo nunca conta como aprovado.

    RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_beta_t023_l5_campanha.py [pasta das fotos]
    RUSTINHO_L5_TEMAS=roxo RUSTINHO_L5_TELAS=inicio,usuarios RUSTINHO_L5_TAMANHOS=340x480   (só uma parte)

Precisa de: Xvfb, xdotool, ImageMagick (import e montage), Pillow e cargo (a loja de teste). Sempre isolado da rede.
"""

import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import traceback

os.environ.setdefault("RUSTINHO_TELA", ":93")
os.environ["QT_SCALE_FACTOR"] = "1"
# As medidas (RET: e TOQUE:) só saem com --medir-toque.
os.environ["RUSTINHO_ARGS_TESTE"] = " ".join(
    [a for a in os.environ.get("RUSTINHO_ARGS_TESTE", "").split() if a != "--medir-toque"] + ["--medir-toque"])
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

TELA = tema.TELA
xdo = tema.xdo
RAIZ = base.RAIZ
AMOSTRAS = os.path.join(RAIZ, "nucleo", "tests", "amostras_beta")
TELA_VIRTUAL = (1940, 1110)
LONGE = (TELA_VIRTUAL[0] - 3, TELA_VIRTUAL[1] - 3)   # o mouse fora da janela: nada "com o mouse em cima"

TEMAS = ['dely', 'dely_noite', 'cerejeira', 'cerejeira_noite']
TAMANHOS = [(340, 480), (1366, 768), (1920, 1080)]
CAMPO_MINIMO = 40
CONTRASTE = 4.5
CONTRASTE_GRANDE = 3.0
LINHA_GRANDE = 30

# (nome, tela, propriedades). Os valores em maiúsculas são trocados pelos ids da loja de teste.
TELAS = [
    ("inicio", "Nenhuma", {}),
    ("pecas", "TelaPecas", {}),
    ("peca-ficha", "TelaPeca", {"produtoId": "FILTRO"}),
    ("clientes", "TelaPessoas", {"papel": "cliente"}),
    ("fornecedores", "TelaPessoas", {"papel": "fornecedor"}),
    ("pessoa-ficha", "TelaPessoa", {"pessoaId": "ZE"}),
    ("vender", "TelaVender", {}),
    ("venda", "TelaVenda", {"vendaId": "VENDA"}),
    ("devolucao", "TelaDevolucao", {"vendaId": "VENDA"}),
    ("receber", "TelaReceber", {}),
    ("caixa", "TelaCaixa", {}),
    ("orcamentos", "TelaOrcamentos", {}),
    ("trocas", "TelaTrocas", {}),
    ("ordens", "TelaOrdens", {}),
    ("ordem", "TelaOrdem", {"osId": "ORDEM"}),
    ("compras", "TelaCompras", {}),
    ("compra", "TelaCompra", {"compraId": "COMPRA"}),
    ("estoque-comprar", "TelaEstoque", {"secao": "comprar"}),
    ("estoque-encomendas", "TelaEstoque", {"secao": "encomendas"}),
    ("estoque-vendidos", "TelaEstoque", {"secao": "vendidos"}),
    ("estoque-parados", "TelaEstoque", {"secao": "parados"}),
    ("financeiro-pagar", "TelaFinanceiro", {"secao": "pagar"}),
    ("financeiro-contas", "TelaFinanceiro", {"secao": "contas"}),
    ("financeiro-cheques", "TelaFinanceiro", {"secao": "cheques"}),
    ("financeiro-fluxo", "TelaFinanceiro", {"secao": "fluxo"}),
    ("financeiro-comissoes", "TelaFinanceiro", {"secao": "comissoes"}),
    ("painel-resumo", "TelaPainel", {"secao": "resumo"}),
    ("painel-dre", "TelaPainel", {"secao": "dre"}),
    ("painel-pecas", "TelaPainel", {"secao": "pecas"}),
    ("painel-clientes", "TelaPainel", {"secao": "clientes"}),
    ("painel-fornecedores", "TelaPainel", {"secao": "fornecedores"}),
    ("painel-pagamentos", "TelaPainel", {"secao": "pagamentos"}),
    ("usuarios", "TelaUsuarios", {}),
    ("etiquetas", "TelaEtiquetas", {}),
    ("fiscal", "TelaFiscal", {}),
    ("configuracoes-loja", "TelaConfiguracoes", {"secao": "loja"}),
    ("configuracoes-vendas", "TelaConfiguracoes", {"secao": "vendas"}),
    ("configuracoes-crediario", "TelaConfiguracoes", {"secao": "receber"}),
    ("configuracoes-impressao", "TelaConfiguracoes", {"secao": "impressao"}),
    ("configuracoes-duplicatas", "TelaConfiguracoes", {"secao": "duplicatas"}),
    ("configuracoes-historico", "TelaConfiguracoes", {"secao": "historico"}),
    ("configuracoes-caixas", "TelaConfiguracoes", {"secao": "caixas"}),
    ("configuracoes-backup", "TelaConfiguracoes", {"secao": "backup"}),
    ("configuracoes-fiscal", "TelaConfiguracoes", {"secao": "fiscal"}),
    ("configuracoes-gerente", "TelaConfiguracoes", {"secao": "gerente"}),
    ("configuracoes-aparencia", "TelaConfiguracoes", {"secao": "aparencia"}),
    ("configuracoes-sobre", "TelaConfiguracoes", {"secao": "sobre"}),
]
# As telas de antes da loja aberta (o tema padrão); a entrada usa a loja de cada tema.
ANTES_DA_LOJA = ["boas-vindas", "juntar", "abertura-com-defeito", "loja-antiga"]
ENTRADA = "entrada"


def filtro_env(nome, todos):
    so = [v for v in os.environ.get(nome, "").split(",") if v]
    return [t for t in todos if not so or t in so]


# ---- contraste (WCAG 2), pelos pixels ----

def _lin(c):
    c = c / 255
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def luminancia(rgb):
    r, g, b = rgb[:3]
    return 0.2126 * _lin(r) + 0.7152 * _lin(g) + 0.0722 * _lin(b)


def contraste(a, b):
    la, lb = sorted((luminancia(a), luminancia(b)), reverse=True)
    return (la + 0.05) / (lb + 0.05)


def medir_contraste(img, ret, folga=1, vao=None):
    """(razão, fundo, letra) no retângulo (x, y, w, h) da foto."""
    x, y, w, h = ret
    x0, y0 = max(0, int(x) - folga), max(0, int(y) - folga)
    x1, y1 = min(img.width, int(x + w + 0.999) + folga), min(img.height, int(y + h + 0.999) + folga)
    if x1 <= x0 or y1 <= y0:
        return 0.0, None, None
    if vao:
        # O texto cortado continua abaixo do vão. Contar as duas partes da letra sem o preto entre elas.
        from collections import Counter
        contagem = Counter()
        for _, y, _, h in faixas_do_texto((x0, y0, x1 - x0, y1 - y0), vao):
            faixa = img.crop((x0, round(y), x1, round(y + h)))
            contagem.update(dict((cor, n) for n, cor in faixa.getcolors(faixa.width * faixa.height)))
        cores = [(n, cor) for cor, n in contagem.items()]
    else:
        cores = img.crop((x0, y0, x1, y1)).getcolors((x1 - x0) * (y1 - y0))
    if not cores:
        return 0.0, None, None
    fundo = max(cores)[1]
    letra = max((c for _, c in cores), key=lambda c: contraste(c, fundo))
    return contraste(letra, fundo), fundo, letra


def hx(c):
    return "#%02X%02X%02X" % tuple(c[:3]) if c else "?"


# ---- as medidas do programa ----

def ler_medidas(linhas):
    """As linhas RET: (textos) e TOQUE: (controles) de uma leitura."""
    textos, toques = [], []
    vao = base.vao_da_tela(linhas)
    for _, _, t in linhas:
        if t.startswith("RET:"):
            partes = t[4:].split("|")
            try:
                numeros = [float(v) for v in partes[0].split(",")]
                x, y, w, h, cw, ch, iw = numeros[:7]
                alinh = int(partes[1])
            except (ValueError, IndexError):
                continue
            # A parte à vista depois do recorte dos pais (clip), quando o programa a mede.
            vis = tuple(numeros[7:11]) if len(numeros) >= 11 else None
            corte = None
            if vao and vao["altura"] > 0:
                # TelaPartida.visto mede a caixa pelo início e pelo fim. O vão entra na altura, não na letra.
                a, v = vao["corte"], vao["altura"]
                if y < a and y + h >= a + v:
                    corte = vao
                    h -= v
                elif a <= y < a + v and vis and vis[1] < a and vis[1] + vis[3] == vao["janela"]:
                    # O fim da lista recortado pelo pé da janela mapeia para a faixa do vão.
                    y += vao["janela"] - a
            textos.append(dict(x=x, y=y, w=w, h=h, cw=cw, ch=ch, iw=iw, alinhamento=alinh, vis=vis,
                               vao=corte, componente=partes[2] if len(partes) > 2 else "", texto="|".join(partes[3:])))
        elif t.startswith("TOQUE:"):
            p = t[6:].split("|")
            if len(p) != 6:
                continue
            try:
                ret = tuple(float(v) for v in p[4].split(","))
            except ValueError:
                continue
            toques.append(dict(tipo=p[0], componente=p[1], nome=p[3], ret=ret, ativo=p[5] == "1"))
    return textos, toques


def desenho(t):
    """O retângulo onde o texto é desenhado (a largura do desenho pelo alinhamento: 1 esquerda, 2 direita, 4 centro);
    a palavra comprida que passa da largura do item fica dentro dele."""
    dw = t["cw"]
    dh = min(t["ch"], t["h"]) if t["h"] > 0 else t["ch"]
    if t["alinhamento"] & 2:
        x = t["x"] + t["w"] - dw
    elif t["alinhamento"] & 4:
        x = t["x"] + (t["w"] - dw) / 2
    else:
        # Marcar.qml reserva o indicador de 22 e o espaço de 10 dentro do próprio Text.
        x = t["x"] + (32 if t["componente"] == "Marcar" else 0)
    y = t["y"] + (t["h"] - dh) / 2 if t["h"] > dh else t["y"]
    return (x, y, dw, dh)


def faixas_do_texto(ret, vao):
    """Retângulos da letra na foto, sem juntar o texto de cima com uma pílula no meio."""
    if not vao:
        return [ret]
    x, y, w, h = ret
    cima = min(h, max(0, vao["corte"] - y))
    return [r for r in [(x, y, w, cima), (x, y + cima + vao["altura"], w, h - cima)] if r[3] > 0]


def a_vista_na_altura(ret, altura):
    cy = ret[1] + ret[3] / 2
    return 0 <= cy <= altura


def inteiro_na_janela(ret, largura, altura):
    x, y, w, h = ret
    return x >= -0.5 and y >= -0.5 and x + w <= largura + 0.5 and y + h <= altura + 0.5


def cruzam(a, b, folga=1.0):
    return (min(a[0] + a[2], b[0] + b[2]) - max(a[0], b[0]) > folga
            and min(a[1] + a[3], b[1] + b[3]) - max(a[1], b[1]) > folga)


def dentro_de(a, b, folga=1.0):
    return (a[0] >= b[0] - folga and a[1] >= b[1] - folga and a[0] + a[2] <= b[0] + b[2] + folga
            and a[1] + a[3] <= b[1] + b[3] + folga)


def conferir_medidas(textos, toques, largura, altura, img):
    """Os achados (C1 a C4) de uma leitura: [(código, detalhe)]."""
    achados = []
    # C1: nada à vista passa da borda esquerda ou direita.
    for t in textos:
        d = desenho(t)
        if d[2] <= 0.5 or d[3] <= 0.5 or not a_vista_na_altura(d, altura):
            continue
        if d[0] < -1 or d[0] + d[2] > largura + 1:
            achados.append(("C1", f"texto cortado na largura: \"{t['texto'][:50]}\" ({t['componente']}) "
                                  f"de {d[0]:.0f} a {d[0] + d[2]:.0f} numa janela de {largura}"))
    for c in toques:
        if c["tipo"] not in ("botao", "campo", "lista") or not a_vista_na_altura(c["ret"], altura):
            continue
        x, _, w, _ = c["ret"]
        if x < -1 or x + w > largura + 1:
            achados.append(("C1", f"{c['tipo']} cortado na largura: \"{c['nome'][:50]}\" ({c['componente']}) "
                                  f"de {x:.0f} a {x + w:.0f} numa janela de {largura}"))
    # C2: campo espremido.
    for c in toques:
        if c["tipo"] == "campo" and a_vista_na_altura(c["ret"], altura) and c["ret"][2] < CAMPO_MINIMO:
            achados.append(("C2", f"campo espremido: \"{c['nome'][:50]}\" ({c['componente']}) com {c['ret'][2]:.0f} de "
                                  f"largura"))
    # C3: textos desenhados um sobre o outro (os que estão à vista).
    vistos, desenhos = set(), []
    for t in textos:
        d = desenho(t)
        chave = (round(d[0]), round(d[1]), t["texto"])
        faixas = faixas_do_texto(d, t.get("vao"))
        if d[2] <= 0.5 or d[3] <= 0.5 or chave in vistos or not all(inteiro_na_janela(f, largura, altura) for f in faixas):
            continue
        vistos.add(chave)
        desenhos.append((d, t, faixas))
    sobrepostos = set()
    for i, (a, ta, fa) in enumerate(desenhos):
        for j in range(i + 1, len(desenhos)):
            b, tb, fb = desenhos[j]
            if ta["texto"] != tb["texto"] and any(cruzam(p, q) for p in fa for q in fb):
                sobrepostos.update({i, j})
                achados.append(("C3", f"textos um sobre o outro: \"{ta['texto'][:40]}\" ({ta['componente']}) × "
                                      f"\"{tb['texto'][:40]}\" ({tb['componente']}) em {[round(v) for v in a]} e "
                                      f"{[round(v) for v in b]}"))
    # C4: contraste dos textos à vista (menos o de botão desligado e o já sobreposto).
    desligados = [c["ret"] for c in toques if c["tipo"] in ("botao", "lista", "campo") and not c["ativo"]]
    for i, (d, t, faixas) in enumerate(desenhos):
        if i in sobrepostos or d[2] < 3 or d[3] < 6 or not t["texto"].strip():
            continue
        if any(all(dentro_de(f, r) for f in faixas) for r in desligados):
            continue
        # Recortado pela rolagem (ou por outro pai com clip): a letra não está toda à vista; não dá para medir.
        if t.get("vis") is not None and not all(dentro_de(f, t["vis"]) for f in faixas):
            continue
        uma_linha = t["cw"] >= t["iw"] - 1
        limiar = CONTRASTE_GRANDE if uma_linha and d[3] >= LINHA_GRANDE else CONTRASTE
        razao, fundo, letra = medir_contraste(img, d, vao=t.get("vao"))
        if razao < limiar:
            achados.append(("C4", f"contraste {razao:.2f}:1 (mínimo {limiar}:1): \"{t['texto'][:50]}\" "
                                  f"({t['componente']}), letra {hx(letra)} sobre {hx(fundo)} em {[round(v) for v in d]}"))
    return achados


def autoteste():
    """As conferências pegam um defeito plantado (e não acusam a tela limpa)? Sem isto, a campanha "sem achados" não
    prova nada. Devolve a lista do que falhou."""
    from PIL import Image, ImageDraw
    img = Image.new("RGB", (400, 300), (240, 240, 240))
    d = ImageDraw.Draw(img)
    d.rectangle((10, 10, 110, 30), fill=(240, 240, 240))
    d.text((12, 12), "Limpo", fill=(20, 20, 20))
    d.text((12, 52), "Apagado", fill=(225, 225, 225))

    def ret(x, y, w, h, texto, cw=None, iw=None, vis=None):
        return dict(x=x, y=y, w=w, h=h, cw=cw if cw is not None else w, ch=h, iw=iw if iw is not None else w,
                    alinhamento=1, componente="Rotulo", texto=texto, vis=vis)
    limpo = [ret(10, 10, 100, 20, "Limpo", cw=60, iw=60)]
    falhas = []
    if conferir_medidas(limpo, [], 400, 300, img):
        falhas.append("a tela limpa teve achado")
    casos = {
        "C1": ([ret(350, 100, 100, 20, "Passa da borda", cw=100)], []),
        "C2": (limpo, [dict(tipo="campo", componente="Campo", nome="Valor", ret=(10, 200, 30, 30), ativo=True)]),
        "C3": (limpo + [ret(40, 12, 80, 16, "Por cima", cw=80)], []),
        "C4": ([ret(10, 50, 100, 20, "Apagado", cw=60, iw=60)], []),
    }
    for codigo, (textos, toques) in casos.items():
        if codigo not in [c for c, _ in conferir_medidas(textos, toques, 400, 300, img)]:
            falhas.append(f"o {codigo} plantado não foi pego")
    # O mesmo texto apagado, mas embaixo da rolagem (a área à vista acaba antes dele): não é falta de contraste
    # (BUG-20261208-L5RC).
    if conferir_medidas([ret(10, 50, 100, 20, "Apagado", cw=60, iw=60, vis=(0, 0, 400, 40))], [], 400, 300, img):
        falhas.append("o texto recortado pela rolagem foi acusado")
    # E o apagado inteiro à vista continua acusado.
    if "C4" not in [c for c, _ in conferir_medidas([ret(10, 50, 100, 20, "Apagado", cw=60, iw=60,
                                                       vis=(0, 0, 400, 300))], [], 400, 300, img)]:
        falhas.append("o C4 plantado à vista não foi pego")
    return falhas


# ---- o programa na tela ----

def janela():
    return tema.janela_do_rustinho()


def foto_da_janela(r, nome):
    xdo("mousemove", str(LONGE[0]), str(LONGE[1]))
    time.sleep(0.25)
    inteira = r.foto("-" + nome + "-tela")
    x, y, w, h = janela()
    from PIL import Image
    caminho = os.path.join(r.fotos, nome + ".png")
    img = Image.open(inteira).convert("RGB").crop((x, y, x + w, y + h))
    img.save(caminho)
    os.remove(inteira)
    return caminho, img


class Campanha:
    def __init__(self, fotos):
        self.fotos = fotos
        self.certos = 0
        self.errados = 0
        self.nao_se_aplicam = []
        self.inconclusivos = []
        self.logs = []
        self.achados = []
        self.folhas = {}

    def ok(self, nome, condicao, detalhe=""):
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao or not detalhe else f" ({detalhe})"), flush=True)
        if condicao:
            self.certos += 1
        else:
            self.errados += 1
        return condicao

    def nao_se_aplica(self, rotulo, motivo):
        print(f"– {rotulo}: não se aplica: {motivo}", flush=True)
        self.nao_se_aplicam.append(rotulo)

    def inconclusivo(self, rotulo, motivo):
        print(f"INCONCLUSIVO: {rotulo}: {motivo}", flush=True)
        self.inconclusivos.append(rotulo)

    def medir(self, r, nome_tema, nome_tela, tamanhos):
        """A tela aberta, nos tamanhos: as fotos e as conferências C1 a C4."""
        for largura, altura in tamanhos:
            rotulo = f"{nome_tema} · {nome_tela} · {largura}×{altura}"
            try:
                r.redimensionar(largura, altura)
            except RuntimeError as e:
                self.inconclusivo(rotulo, str(e))
                continue
            time.sleep(1.0)
            _, _, w, h = janela()
            if (w, h) != (largura, altura):
                self.ok(f"{rotulo}: a janela ficou no tamanho pedido", False, f"ficou {w}×{h}")
                continue
            nome = f"{nome_tema}-{nome_tela}-{largura}x{altura}"
            # Sem gerenciador de janelas, o teclado vai para a janela sob o mouse: o atalho dos textos (Ctrl+Shift+F12)
            # sai com o mouse no canto da janela; a foto, depois, com o mouse fora dela.
            x, y, _, _ = janela()
            xdo("mousemove", str(x + 2), str(y + 2))
            time.sleep(0.2)
            try:
                # Uma pílula temporária pode sair entre a leitura dos textos e a captura.
                for _ in range(3):
                    linhas = base.Rustinho.textos(r)
                    vao = base.vao_da_tela(linhas)
                    caminho, img = foto_da_janela(r, nome)
                    xdo("mousemove", str(x + 2), str(y + 2))
                    if not vao or (vao["parado"] and vao == base.vao_da_tela(base.Rustinho.textos(r))):
                        break
                    time.sleep(0.3)
                else:
                    raise RuntimeError("o vão mudou entre a leitura e a foto")
            except RuntimeError as e:
                self.inconclusivo(rotulo, str(e))
                continue
            textos, toques = ler_medidas(linhas)
            if not textos:
                self.inconclusivo(rotulo, "o programa não informou as medidas dos textos (--medir-toque)")
                continue
            if nome_tela == "configuracoes-fiscal" and vao and vao["altura"] > 0:
                # O corte atravessa o texto. Os retângulos do piloto não correspondem aos pixels da foto.
                self.nao_se_aplica(rotulo, "Fiscal com o vão aberto, fora do escopo da dev.4")
                continue
            achados = conferir_medidas(textos, toques, largura, altura, img)
            for codigo, detalhe in achados:
                self.achados.append(dict(tema=nome_tema, tela=nome_tela, tamanho=f"{largura}x{altura}", codigo=codigo,
                                         detalhe=detalhe, foto=caminho))
            resumo = "; ".join(f"{c} {d}" for c, d in achados[:6]) + (f"; e mais {len(achados) - 6}"
                                                                        if len(achados) > 6 else "")
            self.ok(f"{rotulo}: C1 a C4 ({len(textos)} textos, {len(toques)} controles)", not achados, resumo)
            self.folhas.setdefault((nome_tema, f"{largura}x{altura}"), []).append((nome_tela, caminho))

    def abrir(self, pasta, tela, props, nome):
        r = tema.Rustinho(pasta, tela, props, self.fotos, nome)
        self.logs.append(r.saida)
        return r


def esperar_texto(r, trecho, prazo):
    fim = time.monotonic() + prazo
    while time.monotonic() < fim:
        try:
            if any(base.simples(trecho) in base.simples(t) for _, _, t in r.textos()):
                return True
        except RuntimeError:
            pass
        time.sleep(0.4)
    return False


def ids_da_loja(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        def um(sql):
            try:
                v = c.execute(sql).fetchone()
                return v[0] if v else None
            except sqlite3.Error:
                return None
        return {"FILTRO": um("SELECT id FROM produto WHERE nome = 'Filtro de óleo'"),
                "ZE": um("SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'"),
                "COMPRA": um("SELECT id FROM compra ORDER BY rowid LIMIT 1"),
                "VENDA": um("SELECT id FROM venda ORDER BY rowid LIMIT 1"),
                "ORDEM": um("SELECT id FROM ordem_servico ORDER BY rowid LIMIT 1")}
    finally:
        c.close()


def nova_loja(modelo, nome_tema):
    pasta = tempfile.mkdtemp(prefix=f"rustinho-l5-{nome_tema}-", dir=os.environ.get("TMPDIR"))
    shutil.rmtree(pasta)
    shutil.copytree(modelo, pasta)
    chave, valor = tema.TEMA_NO_BANCO[nome_tema]
    tema.gravar_tema(pasta, chave, valor)
    return pasta


def telas_da_loja(camp, modelo, nome_tema, telas, tamanhos, ids, com_entrada):
    pasta = nova_loja(modelo, nome_tema)
    try:
        if com_entrada:
            r = camp.abrir(pasta, "Nenhuma", {}, f"{nome_tema}-{ENTRADA}")
            try:
                if esperar_texto(r, "Quem está usando", 30):
                    camp.medir(r, nome_tema, ENTRADA, tamanhos)
                else:
                    camp.inconclusivo(f"{nome_tema} · {ENTRADA}", f"a entrada não apareceu (veja {r.saida})")
            finally:
                r.fechar()
        for nome, tela, props in telas:
            faltam = [v for v in props.values() if v in ids and not ids[v]]
            if faltam:
                camp.nao_se_aplica(f"{nome_tema} · {nome}", f"a loja de teste não tem {', '.join(faltam).lower()}")
                continue
            props = {k: ids.get(v, v) if isinstance(v, str) else v for k, v in props.items()}
            r = camp.abrir(pasta, tela, props, f"{nome_tema}-{nome}")
            try:
                try:
                    r.entrar("Ana")
                except RuntimeError as e:
                    camp.inconclusivo(f"{nome_tema} · {nome}", str(e))
                    continue
                time.sleep(1.2)
                camp.medir(r, nome_tema, nome, tamanhos)
            finally:
                r.fechar()
    finally:
        shutil.rmtree(pasta, ignore_errors=True)


def telas_antes_da_loja(camp, modelo, quais, tamanhos):
    """Boas-vindas, juntar, abertura com defeito e loja antiga, no tema padrão."""
    padrao = "padrao"
    for nome in quais:
        pasta = tempfile.mkdtemp(prefix=f"rustinho-l5-{nome}-", dir=os.environ.get("TMPDIR"))
        try:
            if nome == "abertura-com-defeito":
                shutil.rmtree(pasta)
                shutil.copytree(modelo, pasta)
                c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), isolation_level=None)
                v = c.execute("PRAGMA user_version").fetchone()[0]
                c.execute("CREATE TABLE tabela_de_uma_versao_futura_l5 (id TEXT PRIMARY KEY)")
                c.execute("PRAGMA user_version = %d" % (v + 1))
                c.close()
                sinal = "Estes dados são de uma versão mais nova"
            elif nome == "loja-antiga":
                for sufixo in ("", "-wal"):
                    shutil.copy2(os.path.join(AMOSTRAS, "dev1_wal_pendente.db" + sufixo),
                                 os.path.join(pasta, "rustinho.db" + sufixo))
                sinal = "Esta loja é de uma versão anterior do Rustinho"
            else:
                sinal = "Começar"
            r = camp.abrir(pasta, "TelaInicio", {}, f"{padrao}-{nome}")
            try:
                if not esperar_texto(r, sinal, 40):
                    camp.inconclusivo(f"{padrao} · {nome}", f"a tela não apareceu (veja {r.saida})")
                    continue
                if nome == "juntar":
                    if not r.clicar("Juntar este computador", comeca=True) or not esperar_texto(
                            r, "Mostre este código ao gerente", 40):
                        camp.inconclusivo(f"{padrao} · {nome}", f"a tela de juntar não abriu (veja {r.saida})")
                        continue
                time.sleep(1.0)
                camp.medir(r, padrao, nome, tamanhos)
            finally:
                r.fechar()
        finally:
            shutil.rmtree(pasta, ignore_errors=True)


def folhas_de_fotos(camp):
    for (nome_tema, tamanho), fotos in sorted(camp.folhas.items()):
        destino = os.path.join(camp.fotos, f"folha-{nome_tema}-{tamanho}.png")
        args = ["montage"]
        for nome_tela, caminho in fotos:
            args += ["-label", nome_tela, caminho]
        largura = 300 if tamanho != "340x480" else 170
        args += ["-tile", "6x", "-geometry", f"{largura}x+6+6", "-pointsize", "12", destino]
        s = subprocess.run(args, capture_output=True, text=True)
        print(("folha: " + destino) if s.returncode == 0 else f"a folha {destino} não saiu: {s.stderr.strip()[:200]}")


def main():
    for p in ("Xvfb", "xdotool", "import", "montage"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            sys.exit(2)
    if not os.path.exists(tema.PROGRAMA):
        print(f"INCONCLUSIVO: compile antes: cargo build -p rustinho ({tema.PROGRAMA})")
        sys.exit(2)
    try:
        from PIL import Image  # noqa: F401
    except ImportError:
        print("INCONCLUSIVO: falta o Pillow")
        sys.exit(2)
    falhas = autoteste()
    if falhas:
        print("INCONCLUSIVO: as conferências não pegam o defeito plantado: " + "; ".join(falhas))
        sys.exit(2)
    print("✔ autoteste: C1 a C4 pegam o defeito plantado, e a tela limpa passa", flush=True)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-l5-")
    os.makedirs(fotos, exist_ok=True)
    temas = filtro_env("RUSTINHO_L5_TEMAS", TEMAS)
    tamanhos = [t for t in TAMANHOS if not os.environ.get("RUSTINHO_L5_TAMANHOS")
                or f"{t[0]}x{t[1]}" in os.environ["RUSTINHO_L5_TAMANHOS"].split(",")]
    nomes = [n for n, _, _ in TELAS] + [ENTRADA] + ANTES_DA_LOJA
    escolhidas = filtro_env("RUSTINHO_L5_TELAS", nomes)
    base.exigir_isolamento(TELA)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        print(f"INCONCLUSIVO: a tela virtual {TELA} já está em uso")
        sys.exit(2)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, f"{TELA_VIRTUAL[0]}x{TELA_VIRTUAL[1]}x24"),
                            stderr=subprocess.DEVNULL)
    time.sleep(1)
    camp = Campanha(fotos)
    modelo = tempfile.mkdtemp(prefix="rustinho-l5-modelo-", dir=os.environ.get("TMPDIR"))
    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: o Xvfb não abriu na tela {TELA}")
            sys.exit(2)
        try:
            base.montar_loja(modelo)
            ids = ids_da_loja(modelo)
        except Exception as e:  # a loja não montou: inconclusivo, nunca aprovado
            print(f"INCONCLUSIVO: a loja de teste não montou ({e})")
            sys.exit(2)
        telas = [t for t in TELAS if t[0] in escolhidas]
        for nome_tema in temas:
            print(f"--- tema {nome_tema}", flush=True)
            try:
                telas_da_loja(camp, modelo, nome_tema, telas, tamanhos, ids, ENTRADA in escolhidas)
            except Exception:
                camp.inconclusivo(f"tema {nome_tema}", "parou no meio:\n" + traceback.format_exc())
        antes = [n for n in ANTES_DA_LOJA if n in escolhidas]
        if antes:
            print("--- antes da loja aberta (tema padrão)", flush=True)
            try:
                telas_antes_da_loja(camp, modelo, antes, tamanhos)
            except Exception:
                camp.inconclusivo("antes da loja", "parou no meio:\n" + traceback.format_exc())
            for nome_tema in temas:
                for n in antes:
                    camp.nao_se_aplica(f"{nome_tema} · {n}", "a tela aparece antes de a loja abrir; o tema vem da loja "
                                                             "(fica no padrão, medido uma vez)")
        # C5: nenhum erro de script nos registros.
        erros = [e for log in camp.logs for e in tema.erros_de_script(log)]
        camp.ok(f"C5 zero TypeError/ReferenceError em {len(camp.logs)} registros", not erros, "; ".join(erros[:5]))
        if erros:
            camp.achados.append(dict(tema="-", tela="-", tamanho="-", codigo="C5", detalhe="; ".join(erros[:20]),
                                     foto=""))
        folhas_de_fotos(camp)
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
        shutil.rmtree(modelo, ignore_errors=True)
    with open(os.path.join(fotos, "achados.json"), "w", encoding="utf-8") as f:
        json.dump(camp.achados, f, ensure_ascii=False, indent=1)
    por_codigo = {}
    for a in camp.achados:
        por_codigo[a["codigo"]] = por_codigo.get(a["codigo"], 0) + 1
    print(f"achados por conferência: {por_codigo or 'nenhum'}")
    pulados = f", não se aplicam: {len(camp.nao_se_aplicam)}" if camp.nao_se_aplicam else ""
    print(f"RESULTADO: {camp.certos} certos, {camp.errados} errados, {len(camp.inconclusivos)} inconclusivos{pulados}")
    print("fotos em", fotos)
    if camp.inconclusivos:
        print("INCONCLUSIVO: " + ", ".join(camp.inconclusivos))
        sys.exit(2 if not camp.errados else 1)
    sys.exit(0 if camp.errados == 0 else 1)


if __name__ == "__main__":
    main()
