#!/usr/bin/env python3
"""Teste automático das telas da D-09 (o caixa e os custos).

Abre o Rustinho de verdade numa tela virtual (Xvfb), entra como caixa e como
gerente e confere o que cada um vê: o Rustinho, aberto com
`--textos-da-tela`, escreve cada texto da tela e onde ele está quando recebe
Ctrl+Shift+F12. No fim, o caixa muda o preço de uma peça com custo: a tela
tem de pedir a senha do gerente e, com ela, salvar uma vez só.

Precisa de: Xvfb, xdotool, ImageMagick (import, para as fotos) e o Rustinho
compilado (cargo build -p rustinho). Usa uma loja de teste numa pasta
temporária (a mesma dos testes de estabilidade); a loja de verdade não é
tocada.

    python3 app/testes/telas_d09.py [pasta para as fotos]

Sai com 0 se tudo conferiu; senão diz o que faltou e onde está a foto.
"""

import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import unicodedata

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _aux_nucleo  # noqa: E402
import tela_virtual  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PROGRAMA = os.environ.get("RUSTINHO_PROGRAMA", os.path.join(RAIZ, "target", "debug", "rustinho"))
# A tela virtual pode ser trocada (RUSTINHO_TELA=:88) quando a de sempre
# estiver ocupada por um Xvfb que ficou aberto.
TELA = os.environ.get("RUSTINHO_TELA", ":79")


def ambiente_neutro():
    """O mesmo ambiente em qualquer computador (T-12), para todos os testes
    das telas, que importam este arquivo.

    - Só X11: numa sessão Wayland o Qt abriria a janela na área de trabalho
      de verdade, e o teste ficaria esperando a tela de entrada.
    - As mensagens do Qt na saída de erro: com journald, o Qt do sistema as
      manda para o journal quando a saída não é um terminal, e os textos da
      tela se perderiam.
    - Sem o tema do desktop (KDE, GNOME...): a janela de arquivos é a do
      próprio Qt, que os testes sabem usar, e nenhuma janela do sistema abre
      na área de trabalho."""
    os.environ.pop("WAYLAND_DISPLAY", None)
    os.environ["QT_QPA_PLATFORM"] = "xcb"
    os.environ["QT_FORCE_STDERR_LOGGING"] = "1"
    for v in ("XDG_CURRENT_DESKTOP", "XDG_SESSION_DESKTOP", "DESKTOP_SESSION", "KDE_FULL_SESSION",
              "KDE_SESSION_VERSION", "KDE_SESSION_UID", "GNOME_DESKTOP_SESSION_ID",
              "QT_QPA_PLATFORMTHEME", "QT_STYLE_OVERRIDE", "APPIMAGE"):
        os.environ.pop(v, None)


ambiente_neutro()
SENHA = {"Ana": "12345678", "Bia": "1111"}


def interfaces_fora_do_isolamento(linhas=None):
    """As interfaces de rede além da `lo` e das de tipo `dummy` (a `d0` do executor confinado e a `dummy0` da suíte do
    núcleo: não saem do computador). Pergunta ao `ip`, que mostra a rede do próprio processo (o /sys/class/net mostra a
    rede de quem montou o /sys, e dentro do `unshare -rn` ainda listaria as interfaces do computador). `linhas`
    (a saída do `ip -o -d link show`) serve à prova do próprio teste."""
    if linhas is None:
        try:
            linhas = subprocess.run(["ip", "-o", "-d", "link", "show"], capture_output=True, text=True,
                                    timeout=10, check=True).stdout.splitlines()
        except (OSError, subprocess.SubprocessError):
            return ["(a lista de interfaces não abriu)"]
    fora = []
    for ln in linhas:
        partes = ln.split()
        if len(partes) < 2:
            continue
        nome = partes[1].rstrip(":").split("@")[0]
        if nome != "lo" and " dummy " not in f" {ln} ":
            fora.append(nome)
    return sorted(fora)


def exigir_isolamento(tela):
    """T023 (parecer 115, B-1): os roteiros da Beta abrem a loja na porta fixa (47810). Fora da rede isolada (o executor
    confinado, o rodar_isolado.sh ou o `unshare -rn` da bateria), eles ocupariam a porta do Rustinho de verdade e
    conversariam com a rede. Sem isolamento, ou com a tela virtual já ocupada, o roteiro não roda: sai com 2
    (INCONCLUSIVO), nunca com aprovação. Na CI (CI=true, a máquina descartável do GitHub, sem Rustinho de verdade), a
    rede não é exigida."""
    problemas = []
    if os.environ.get("CI") != "true":
        fora = interfaces_fora_do_isolamento()
        if fora:
            problemas.append(f"a rede não está isolada (interfaces além da lo: {', '.join(fora)})")
    numero = tela.lstrip(":")
    ocupada = [c for c in (f"/tmp/.X11-unix/X{numero}", f"/tmp/.X{numero}-lock") if os.path.exists(c)]
    if ocupada:
        problemas.append(f"a tela virtual {tela} já está ocupada ({', '.join(ocupada)})")
    if problemas:
        print("INCONCLUSIVO: " + "; ".join(problemas) + ". Rode pelo executor confinado ou pelo rodar_isolado.sh.",
              flush=True)
        sys.exit(2)


def ambiente_do_programa(pid, programa=None, prazo=5.0):
    """O ambiente do Rustinho do teste (`/proc/<pid>/environ`), lido só depois de o
    processo já ser o programa (`/proc/<pid>/cmdline` começa por `programa`).

    BUG-20261124-JNAP (variante local, 24/11): logo depois do `Popen`, antes do
    `exec`, o `/proc/<pid>/environ` ainda é o do Python que criou o processo; com o
    `DISPLAY=:0` da sessão de quem roda a bateria, a conferência concluía na hora
    "não está na tela virtual" (mais vezes com a máquina carregada, quando essa
    janela entre o `fork` e o `exec` cresce). Logo depois do `exec` o arquivo também
    pode vir vazio (N05): lê de novo. Devolve o dicionário, ou None se o processo
    terminou ou não virou o programa no prazo."""
    programa = (programa or PROGRAMA).encode()
    fim = time.monotonic() + prazo
    while time.monotonic() < fim:
        try:
            with open(f"/proc/{pid}/cmdline", "rb") as f:
                eh_o_programa = f.read().split(b"\0")[0] == programa
            if eh_o_programa:
                with open(f"/proc/{pid}/environ", "rb") as f:
                    amb = dict(x.split(b"=", 1) for x in f.read().split(b"\0") if b"=" in x)
                if amb:
                    return amb
        except (FileNotFoundError, ProcessLookupError):
            return None
        except OSError:
            pass
        time.sleep(0.05)
    return None


def simples(t):
    """Sem acento, minúsculo e com um espaço só."""
    t = unicodedata.normalize("NFKD", t)
    t = "".join(c for c in t if not unicodedata.combining(c))
    return re.sub(r"\s+", " ", t).strip().lower()


def inicio_cumprimenta(textos, pessoa):
    """O nome pode aparecer também em cartões da loja. Conferir o da saudação."""
    def no_campo(campo, opcoes):
        centros = {(x, y) for x, y, t in textos if t.startswith("GEO:" + campo + ":")}
        return any(t in opcoes and (x, y) in centros for x, y, t in textos)

    return (no_campo("saudacaoDoInicio", ("Bom dia,", "Boa tarde,", "Boa noite,"))
            and no_campo("nomeNoInicio", (pessoa,)))


# ---- O abismo (0.9.20; decisões do dono de 29 e 30/12/2026, em decisoes_do_dono_20261229_dev4.md) ----
# Avisos, perguntas e todas as janelinhas abrem no vão que parte a tela. O programa diz, no despejo dos textos, onde a
# pessoa vê cada coisa. As funções abaixo leem esse despejo, e servem a todos os roteiros.

def geos_de(textos, nome):
    """[(x, y, largura, altura)] de cada peça à vista com esse nome, na ordem do despejo (a de cima vem por último)."""
    prefixo = "GEO:" + nome + ":"
    return [tuple(int(v) for v in t[len(prefixo):].split(",")) for _, _, t in textos if t.startswith(prefixo)]


def vao_da_tela(textos):
    """O vão agora: dict(altura, corte, janela, parado), ou None no programa sem abismo (celular ou --sem-abismo)."""
    for _, _, t in textos:
        if t.startswith("TESTE_ABISMO:"):
            altura, corte, janela, _, parado = (float(v) for v in t[len("TESTE_ABISMO:"):].split("|"))
            return {"altura": altura, "corte": corte, "janela": janela, "parado": parado == 1}
    return None


def dentro_do_vao(ret, vao, folga=1.5):
    """O retângulo (x, y, largura, altura) está inteiro dentro do vão aberto?"""
    # (Uma altura negativa é a de quem o corte atravessa por dentro: o despejo não sabe dizer onde a pessoa o vê.)
    return (vao is not None and vao["altura"] > 0 and ret[3] > 0 and ret[1] >= vao["corte"] - folga
            and ret[1] + ret[3] <= vao["corte"] + vao["altura"] + folga)


def pilulas_do_vao(textos):
    """Os avisos do vão, de cima para baixo: [dict(ret, frase, frase_ret, linhas, cortada, cor, botao, outro, textos)]. A
    frase é a que a pessoa lê, e `cortada` diz se falta um pedaço dela; `botao` e `outro` são (x, y, texto) dos botões, ou
    None; `textos`, tudo o que está escrito na pílula."""
    achadas = []
    ultimo = None
    dentro = False
    for x, y, t in textos:
        if t.startswith("GEO:"):
            dentro = t.split(":")[1] in ("pilulaDoAviso", "mioloDaPilula", "fraseDoAviso", "botaoDoAviso", "segundoBotaoDoAviso")
        if t.startswith("GEO:pilulaDoAviso:"):
            achadas.append({"ret": geos_de([(x, y, t)], "pilulaDoAviso")[0], "frase": "", "frase_ret": None, "linhas": 0,
                            "cortada": False, "cor": "", "botao": None, "outro": None, "textos": []})
        elif achadas and t.startswith("COR:pilulaDoAviso:"):
            achadas[-1]["cor"] = t.split(":", 2)[2].split("|")[0]
        elif achadas and t.startswith("GEO:fraseDoAviso:"):
            achadas[-1]["frase"], achadas[-1]["frase_ret"] = ultimo, geos_de([(x, y, t)], "fraseDoAviso")[0]
        elif achadas and t.startswith("TEXTO:fraseDoAviso:"):
            linhas, cortada = t.split(":", 2)[2].split("|")[:2]
            achadas[-1]["linhas"], achadas[-1]["cortada"] = int(linhas), cortada == "1"
        elif achadas and t.startswith("GEO:botaoDoAviso:"):
            achadas[-1]["botao"] = (x, y, ultimo)
        elif achadas and t.startswith("GEO:segundoBotaoDoAviso:"):
            achadas[-1]["outro"] = (x, y, ultimo)
        if not t.startswith(("GEO:", "RET:", "TOQUE:", "COR:", "TEXTO:", "TITULO:", "ICONE:", "RECORTE:", "TESTE_",
                             "ACESSIVEL:", "ROLAGEM:")):
            ultimo = t
            if dentro and t not in achadas[-1]["textos"]:
                px, py, pw, ph = achadas[-1]["ret"]
                if px <= x <= px + pw and py <= y <= py + ph:
                    achadas[-1]["textos"].append(t)
    return achadas


def pilula_com(textos, pedaco):
    """A pílula do vão cuja frase tem este pedaço, ou None."""
    return next((p for p in pilulas_do_vao(textos) if simples(pedaco) in simples(p["frase"] or "")), None)


def avisos_do_vao(textos):
    """As pílulas do vão que são avisos: a frase da guia fica presa embaixo delas, e nem o clique nem o tempo a tiram."""
    guia = next((t[len("TESTE_GUIA:"):] for _, _, t in textos if t.startswith("TESTE_GUIA:")), "")
    pilulas = pilulas_do_vao(textos)
    if not guia and (0, 0, "TESTE_GUIA_PERSISTENTE:1") in textos:
        return pilulas[:-1]
    return [p for p in pilulas if not guia or p["frase"] != guia]


def pilula_no_vao(textos, pedaco, fixo=False):
    """O aviso com este pedaço de frase apareceu como o dono decidiu (29 e 30/12/2026)? Devolve o que está errado, ou "":
    o vão aberto e parado; a pílula inteira dentro dele, no meio, com a frase inteira. Só com avisos, o vão não tem seta: ele se
    fecha com o clique (30/12, 9h05). `fixo`: há também a guia ou o modo seguro, e a seta fica no canto, fora da pílula."""
    vao = vao_da_tela(textos)
    if vao is None:
        return "o programa está sem o abismo"
    if vao["altura"] <= 0:
        return "o vão está fechado"
    if not vao["parado"]:
        return "o vão ainda se mexe"
    p = pilula_com(textos, pedaco)
    if p is None:
        return f"nenhuma pílula com \"{pedaco}\" ({[q['frase'] for q in pilulas_do_vao(textos)]})"
    x, y, w, h = p["ret"]
    if not dentro_do_vao(p["ret"], vao):
        return f"a pílula {p['ret']} sai do vão ({vao['corte']:.0f} a {vao['corte'] + vao['altura']:.0f})"
    if p["cortada"]:
        return "a frase está cortada"
    fx, fy, fw, fh = p["frase_ret"]
    if fx < x or fy < y or fx + fw > x + w or fy + fh > y + h:
        return f"a frase {p['frase_ret']} sai da pílula {p['ret']}"
    abismo = geos_de(textos, "abismoDosAvisos")
    if abismo and abs(2 * x + w - 2 * abismo[-1][0] - abismo[-1][2]) > 3:
        return f"a pílula {p['ret']} não está no meio do vão {abismo[-1]}"
    seta = setas_da_tela(textos)[1]
    if fixo or geos_de(textos, "fundoDaJanelinha"):
        erro = erro_da_seta_do_vao(textos)
        if erro:
            return erro
    elif seta is not None:
        return f"o vão só com avisos tem uma seta {seta}"
    if seta is not None and se_cruzam(seta, p["ret"]):
        return f"a seta {seta} está por cima da pílula {p['ret']}"
    return ""


def andou_com_o_vao(antes, depois, folga=1):
    """A tela se partiu sem cobrir nada? `antes`, com o vão fechado; `depois`, com ele aberto e parado: o que estava acima do
    corte ficou onde estava, e o que estava embaixo desceu a altura do vão. Devolve (quantos acima, quantos embaixo, erros).
    Só conta o texto que aparece uma vez nas duas leituras e que continua dentro da janela."""
    vao = vao_da_tela(depois)
    if vao is None or vao["altura"] <= 0:
        return 0, 0, ["o vão está fechado"]

    def lugares(textos):
        achados = {}
        for x, y, t in textos:
            if not re.match(r"^[A-Z_]+:", t):
                achados.setdefault((x, t), []).append(y)
        return {k: v[0] for k, v in achados.items() if len(set(v)) == 1}

    acima, embaixo, erros = 0, 0, []
    agora = lugares(depois)
    for (x, t), y in lugares(antes).items():
        certo = y if y < vao["corte"] else y + vao["altura"]
        if abs(y - vao["corte"]) < 14 or not 0 <= certo < vao["janela"]:
            continue
        if (x, t) not in agora:
            erros.append(f"{t[:40]!r} sumiu")
        elif abs(agora[x, t] - certo) > folga:
            erros.append(f"{t[:40]!r}: y {y} → {agora[x, t]}, e não {certo:.0f}")
        elif y < vao["corte"]:
            acima += 1
        else:
            embaixo += 1
    return acima, embaixo, erros


def se_cruzam(a, b):
    """Dois retângulos (x, y, largura, altura) têm um pedaço em comum?"""
    return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


def guia_na_tela(textos):
    """A frase da guia à vista: dict(ret, frase), ou None. Ela pode estar no cartão do alto (o celular, a reserva) ou numa pílula
    presa no pé do vão (o programa diz a frase dela em TESTE_GUIA)."""
    frase = next((t[len("TESTE_GUIA:"):] for _, _, t in textos if t.startswith("TESTE_GUIA:")), "")
    if frase:
        p = next((p for p in pilulas_do_vao(textos) if p["frase"] == frase), None)
        return {"ret": p["ret"], "frase": frase} if p else None
    for ret in geos_de(textos, "cartaoNotificacao"):
        titulos = [t for x, y, t in textos if ret[0] <= x <= ret[0] + ret[2] and ret[1] <= y <= ret[1] + ret[3]
                   and not re.match(r"^[A-Z_]+:", t)]
        if titulos:
            return {"ret": ret, "frase": " ".join(titulos)}
    return None


def rolagem_de(textos, nome):
    """Quanto a lista ou a página com esse nome está rolada (contentY), ou None."""
    for _, _, t in textos:
        if t.startswith(f"ROLAGEM:{nome}:"):
            return int(t.rsplit(":", 1)[1].split(",")[0])
    return None


def atras_dos_avisos(textos, x, y):
    """O ponto cai no vão que só tem avisos, e não é de nenhum deles: o que o despejo põe ali está escondido atrás do vão.
    Também conta o que a página recorta (a linha RECORTE) embaixo do vão: já estava fora da janela, e com o vão aberto o
    despejo o põe por cima do que se vê."""
    vao = vao_da_tela(textos)
    if vao is None or vao["altura"] <= 0 or geos_de(textos, "fundoDaJanelinha") or y < vao["corte"]:
        return False
    if y > vao["corte"] + vao["altura"]:
        return (0, 0, f"RECORTE:{x},{y}") in textos
    partes = [p["ret"] for p in pilulas_do_vao(textos)] + [s for s in setas_da_tela(textos) if s]
    return not any(r[0] <= x <= r[0] + r[2] and r[1] <= y <= r[1] + r[3] for r in partes)


def setas_da_tela(textos):
    """(a seta da tela, a seta do vão): cada uma (x, y, largura, altura), ou None. A do vão fica no canto de cima dele, à
    esquerda, e só com uma janelinha ou com o que é fixo (a guia, o modo seguro). No celular e com --sem-abismo, a segunda é a da janelinha no meio da tela."""
    setas = geos_de(textos, "setaDeRetorno")
    vao = vao_da_tela(textos)
    janelinha = bool(geos_de(textos, "fundoDaJanelinha"))
    if vao is not None and vao["altura"] > 0:
        do_vao = [s for s in setas if dentro_do_vao(s, vao)]
        da_tela = [s for s in setas if s not in do_vao]
        return (da_tela[0] if da_tela else None), (do_vao[-1] if do_vao else None)
    if janelinha and setas:
        return (setas[0] if len(setas) > 1 else None), setas[-1]
    return (setas[0] if setas else None), None


def no_cartao_do_vao(textos, texto):
    """Este texto está na área da janelinha que ocupa o vão (e não só na tela em volta)?"""
    if janelinha_no_vao(textos):
        return False
    cx, cy, cw, ch = geos_de(textos, "fundoDaJanelinha")[-1]
    return any(simples(texto) in simples(t) and cx < x < cx + cw and cy < y < cy + ch for x, y, t in textos
               if not re.match(r"^[A-Z_]+:", t))


def erro_da_seta_do_vao(textos):
    """Uma única seta no canto superior esquerdo do vão fixo, separada da seta da tela."""
    vao = vao_da_tela(textos)
    setas = [s for s in geos_de(textos, "setaDeRetorno") if dentro_do_vao(s, vao)]
    if len(setas) != 1:
        return f"esperava uma seta no vão, encontrei {setas}"
    x, y, w, h = setas[0]
    if not 0 <= x <= 40 or y - vao["corte"] > 40 or w != h or w < 40:
        return f"a seta {setas[0]} não está no canto de cima do vão ({vao['corte']:.0f})"
    return ""


def janelinha_no_vao(textos):
    """A janelinha de cima abriu como o dono decidiu (29 e 30/12/2026)? Devolve o que está errado, ou "" se está certo:
      - inteira dentro do vão, no meio dele, e só ela à vista (a de baixo espera, sem aparecer);
      - direto no preto, com a seta do vão no canto de cima, à esquerda;
      - com o vão parado e sem passar da janela."""
    vao = vao_da_tela(textos)
    if vao is None:
        return "o programa está sem o abismo"
    if vao["altura"] <= 0:
        return "o vão está fechado"
    if not vao["parado"]:
        return "o vão ainda se mexe"
    areas = geos_de(textos, "fundoDaJanelinha")
    if len(areas) != 1:
        return f"janelinhas à vista: {len(areas)}, e não 1"
    if not dentro_do_vao(areas[0], vao):
        return f"a janelinha {areas[0]} sai do vão ({vao['corte']:.0f} a {vao['corte'] + vao['altura']:.0f})"
    # O fundo ainda dá os limites da janelinha, mas não pode pintar um cartão em volta dela.
    cores = [t.split(":", 2)[2].split("|")[0] for _, _, t in textos if t.startswith("COR:fundoDaJanelinha:")]
    if len(cores) != 1 or not re.fullmatch(r"#00[0-9a-fA-F]{6}|transparent", cores[0]):
        return f"fundo da janelinha sem transparência comprovada: {cores}"
    if vao["corte"] < 0 or vao["corte"] + vao["altura"] > vao["janela"] + 1.5:
        return f"o vão ({vao['corte']:.0f} a {vao['corte'] + vao['altura']:.0f}) passa da janela ({vao['janela']:.0f})"
    return erro_da_seta_do_vao(textos)


def montar_loja(pasta, *, resultados=False, campos=False, configuracoes=False):
    opcoes = {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_CONFIGURACOES": "1" if configuracoes else "0"}
    if resultados:
        opcoes["RUSTINHO_LOJA_RESULTADOS"] = "1"
    if campos:
        opcoes["RUSTINHO_LOJA_CUSTOS_FICHA"] = "1"
    _aux_nucleo.executar("estavel", "montar_loja_de_teste", opcoes, raiz=RAIZ)
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    filtro = c.execute("SELECT id FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0]
    compra = c.execute("SELECT id FROM compra ORDER BY rowid LIMIT 1").fetchone()[0]
    oleo = c.execute("SELECT id FROM produto WHERE nome = 'Óleo 5W30'").fetchone()[0]
    c.close()
    return filtro, compra, oleo


def preco_gravado(pasta, peca):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    v = c.execute("SELECT preco FROM produto_preco WHERE produto_id = ? AND tabela = 1", (peca,)).fetchone()[0]
    c.close()
    return v


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


class Rustinho:
    def __init__(self, pasta, tela, props, fotos, nome):
        self.fotos = fotos
        self.nome = nome
        self.saida = os.path.join(fotos, nome + ".log")
        env = dict(os.environ, DISPLAY=TELA, QT_QUICK_BACKEND="software", RUSTINHO_DADOS=pasta,
                   QT_LOGGING_RULES="qml.info=true;js.info=true;default.info=true")
        self.log = open(self.saida, "w")
        # RUSTINHO_ARGS_TESTE: opções a mais, só de teste (ex.: --atraso-conferencia-lista=1000 no
        # telas_lista_que_muda.py). Sem a variável, nada muda.
        extras = os.environ.get("RUSTINHO_ARGS_TESTE", "").split()
        self.p = subprocess.Popen(
            [PROGRAMA, "--textos-da-tela", *extras, "--abrir", tela, "--props", json.dumps(props)],
            env=env, stdout=self.log, stderr=self.log,
        )

    def textos(self):
        """[(x, y, texto)] do que está na tela agora."""
        # A leitura pode pegar o programa no meio de um acento. Só decodificar o último quadro completo.
        marca_fim = b"TEXTOS-DA-TELA-FIM"
        with open(self.saida, "rb") as f:
            antes = f.read().count(marca_fim)
        xdo("key", "ctrl+shift+F12")
        # Quem grava uma senha deixa a tela em "Salvando…" enquanto a conta dela é feita. No programa de teste (sem otimização),
        # com a máquina ocupada, isso passou dos 10 s que valiam aqui (30/12/2026): a tela tem 40 s para responder, e toda
        # demora de mais de 5 s fica escrita no registro.
        comeco = time.monotonic()
        fim = comeco + 40.0
        de_novo = comeco + 10.0
        passo = 0.06
        while time.monotonic() < fim:
            time.sleep(passo)
            # Antes da primeira resposta, a janela pode nem existir ainda, e o atalho se perde: vai outra vez.
            if antes == 0 and time.monotonic() > de_novo:
                xdo("key", "ctrl+shift+F12")
                de_novo += 10.0
            with open(self.saida, "rb") as f:
                tudo = f.read()
            if tudo.count(marca_fim) > antes:
                if time.monotonic() - comeco > 5:
                    print(f"MEDIDA: a tela levou {time.monotonic() - comeco:.1f} s para responder ({os.path.basename(self.saida)})",
                          flush=True)
                ate = tudo.rindex(marca_fim)
                inicio = tudo.rindex(b"TEXTOS-DA-TELA-INICIO", 0, ate)
                bloco = tudo[inicio:ate].decode("utf-8")
                lista = []
                for linha in bloco.splitlines():
                    p = linha.split("\t")
                    if len(p) == 3 and p[0].lstrip("-").isdigit() and p[1].lstrip("-").isdigit():
                        lista.append((int(p[0]), int(p[1]), p[2]))
                return lista
            if self.p.poll() is not None:
                raise RuntimeError(f"o Rustinho fechou antes de escrever os textos da tela (veja {self.saida})")
            if passo < 0.15:
                passo = min(0.15, passo * 1.4)
        raise RuntimeError(f"o Rustinho não escreveu os textos da tela (veja {self.saida})")

    def textos_para_clicar(self, limite=4.0):
        """Os textos da tela, lidos quando o clique vale. N6 e YVZ4 (decisões do proprietário de 18/11/2026): enquanto
        as telas descem ou voltam com o aviso ou a guia, e logo depois de uma operação gravada, o programa descarta o
        clique nas telas (o programa diz TESTE_CLIQUE_DESCARTADO:1 na leitura, só nos testes). O roteiro espera esse
        instante passar e só então lê onde clicar (as posições de durante o movimento também não valem). Um programa
        de antes da N6 não diz nada: lê uma vez só, como sempre."""
        fim = time.time() + limite
        while True:
            tx = self.textos()
            if not any(t == "TESTE_CLIQUE_DESCARTADO:1" for _, _, t in tx) or time.time() > fim:
                return tx
            time.sleep(0.15)

    def clicar(self, texto, comeca=False):
        tx = self.textos_para_clicar()
        for x, y, t in tx:
            if simples(t) == simples(texto) or (comeca and simples(t).startswith(simples(texto))):
                # O botão de um aviso que espera a vez, fora do vão (0.9.20): a pessoa rola os avisos até ele. No lugar que o
                # despejo diz está outra coisa da tela.
                for p in pilulas_do_vao(tx) if vao_da_tela(tx) else ():
                    alvo = next((q for q in ("botao", "outro") if p[q] and p[q][:2] == (x, y)), None)
                    if alvo and not dentro_do_vao(p["ret"], vao_da_tela(tx)):
                        return self.clicar_na_pilula(p["frase"], alvo) is not None
                # O fim da tela fica escondido atrás do vão dos avisos, e o despejo o põe no lugar do vão. A pessoa fecha os
                # avisos e então clica.
                if atras_dos_avisos(tx, x, y) and self.fechar_avisos():
                    return self.clicar(texto, comeca)
                px, py = self.ponto(x, y)
                xdo("mousemove", str(px), str(py), "click", "1")
                return True
        return False

    def ponto(self, x, y):
        """Do ponto do despejo para o da tela virtual: o mesmo, com a janela no canto (telas_unidades troca este)."""
        return x, y

    def clicar_seta_de_cima(self):
        """Clica na seta de retorno de cima de tudo: a da janelinha aberta ou,
        sem janelinha, a da tela. Desde a correção definitiva do botão de
        retorno (0.9.18, 07/11/2026) todas as setas são só o desenho, com o
        mesmo nome acessível ("Voltar").

        Com o abismo (0.9.20), a da janelinha é a do canto do vão. O vão só de
        avisos não tem seta, e o que tem a guia ou o modo seguro tem a dele:
        sem janelinha, a que vale aqui é a da tela."""
        tx = self.textos_para_clicar()
        da_tela, do_vao = setas_da_tela(tx)
        seta = do_vao if do_vao and geos_de(tx, "fundoDaJanelinha") else da_tela
        if not seta:
            return False
        x, y = self.ponto(seta[0] + seta[2] // 2, seta[1] + seta[3] // 2)
        xdo("mousemove", str(x), str(y), "click", "1")
        return True

    def trazer_pilula(self, pedaco, segundos=10.0):
        """A pílula do vão com este pedaço de frase, inteira à vista. Com mais de três avisos, o vão rola com a roda do mouse,
        como a pessoa faria. Devolve a pílula (pilulas_do_vao), ou None se ela não existe ou não chega a aparecer."""
        fim = time.monotonic() + segundos
        while time.monotonic() < fim:
            tx = self.textos_para_clicar()
            vao, todas = vao_da_tela(tx), pilulas_do_vao(tx)
            p = pilula_com(tx, pedaco)
            a_vista = [i for i, q in enumerate(todas) if dentro_do_vao(q["ret"], vao)]
            if p is None or not a_vista:
                time.sleep(0.2)
                continue
            if todas.index(p) in a_vista:
                return p
            # Fora do vão, o lugar que o despejo diz não serve: vale a ordem delas.
            acima = todas.index(p) < a_vista[0]
            x, y = self.ponto(p["ret"][0] + p["ret"][2] // 2, round(vao["corte"] + vao["altura"] / 2))
            xdo("mousemove", str(x), str(y), "click", "4" if acima else "5")
            time.sleep(0.5)
        return None

    def clicar_na_pilula(self, pedaco, alvo="botao"):
        """Clica na pílula com este pedaço de frase: no botão dela (`botao`), no segundo (`outro`) ou na frase (`frase`), que
        a dispensa. Devolve o nome do botão (ou a frase), ou None."""
        p = self.trazer_pilula(pedaco)
        if p is None or (alvo != "frase" and p[alvo] is None):
            return None
        if alvo == "frase":
            x, y, nome = p["frase_ret"][0] + 20, p["frase_ret"][1] + p["frase_ret"][3] // 2, p["frase"]
        else:
            x, y, nome = p[alvo]
        x, y = self.ponto(x, y)
        xdo("mousemove", str(x), str(y), "click", "1")
        return nome

    def clicar_no_preto(self, canto="direita"):
        """Um clique no preto do vão, ao lado das pílulas (na beirada da direita, ou da esquerda). Falso, se o vão está fechado ou
        se é de uma janelinha."""
        tx = self.textos_para_clicar()
        vao, abismo = vao_da_tela(tx), geos_de(tx, "abismoDosAvisos")
        if vao is None or vao["altura"] <= 0 or not abismo or geos_de(tx, "fundoDaJanelinha"):
            return False
        ax, _, aw, _ = abismo[-1]
        x, y = ax + 6 if canto == "esquerda" else ax + aw - 7, round(vao["corte"] + vao["altura"] / 2)
        if any(se_cruzam((x, y, 1, 1), ret) for ret in geos_de(tx, "pilulaDoAviso") + geos_de(tx, "setaDeRetorno")):
            return False
        x, y = self.ponto(x, y)
        xdo("mousemove", str(x), str(y), "click", "1")
        return True

    def fechar_temporario(self, frase):
        """Um único clique fora da pílula. O fim pelo relógio não conta como toque."""
        if pilula_no_vao(self.esperar_vao(), frase) or not self.clicar_no_preto():
            return False
        t = self.esperar_vao(lambda tx: vao_da_tela(tx)["altura"] == 0)
        return vao_da_tela(t)["altura"] == 0 and any(s == "TESTE_AVISO_FECHADO:toque" for _, _, s in t)

    def fechar_avisos(self):
        """Tira os avisos do caminho, como a pessoa (dono, 30/12/2026, 9h05): um clique no preto fecha os que passam sozinhos; o que
        volta em 45 minutos, o de erro e o que tem botão saem um a um, no clique de cada pílula. O que é fixo (a guia, o modo
        seguro) fica. Falso, se não havia aviso nenhum ou se um deles não saiu."""
        if not avisos_do_vao(self.esperar_vao()) or not self.clicar_no_preto():
            return False
        time.sleep(0.4)
        return self.dispensar_avisos()

    def dispensar_avisos(self):
        """Clica em cada aviso do vão, como a pessoa que já leu todos, até não sobrar nenhum (os que passam sozinhos saem juntos).
        Falso, se um deles não sai (o do modo seguro, que só sai resolvido)."""
        for _ in range(30):
            tx = self.esperar_vao()
            vao = vao_da_tela(tx)
            if vao is None or vao["altura"] <= 0 or not avisos_do_vao(tx):
                return True
            quem = next((p for p in avisos_do_vao(tx) if dentro_do_vao(p["ret"], vao)), None)
            if quem is None or self.clicar_na_pilula(quem["frase"], "frase") is None:
                return False
            n = len(pilulas_do_vao(tx))
            if len(pilulas_do_vao(self.esperar_vao(lambda t: len(pilulas_do_vao(t)) < n))) >= n:
                return False
        return False

    def rolar_a_janelinha_ate(self, texto):
        """No vão, o que não cabe na janelinha rola por dentro dela (decisão do dono). Gira a roda por cima do cartão, para baixo e
        depois para cima, até o texto aparecer. Devolve (x, y) dele à vista, ou None."""
        for botao in ("5",) * 12 + ("4",) * 24:
            tx = self.textos_para_clicar()
            cartao, vao = geos_de(tx, "fundoDaJanelinha"), vao_da_tela(tx)
            pos = [(x, y) for x, y, t in tx if simples(t) == simples(texto)]
            if not cartao or not pos:
                return None
            cx, cy, cw, ch = cartao[-1]
            for x, y in pos:
                if cx < x < cx + cw and cy < y < cy + ch and (0, 0, f"RECORTE:{x},{y}") not in tx \
                        and (vao is None or dentro_do_vao((x, y, 1, 1), vao)):
                    return x, y
            x, y = self.ponto(cx + cw // 2, cy + ch // 2)
            xdo("mousemove", str(x), str(y), "click", botao)
            time.sleep(0.5)
        return None

    def abrir_rascunhos(self):
        """Abre os Rascunhos pela pílula do Início, que é a última da grade: com avisos, ela fica atrás do vão ou abaixo da
        janela de teste. Como a pessoa: fecha os avisos, rola o Início e clica. Verdadeiro, com a tela aberta."""
        def abriu(tx):
            return any("fichas guardadas para terminar depois" in simples(t) for _, _, t in tx)
        for _ in range(8):
            tx = self.textos_para_clicar()
            vao = vao_da_tela(tx)
            fim = (vao["janela"] if vao else 760) - 20
            pos = next(((x, y) for x, y, t in tx if t == "Rascunhos"), None)
            escondida = pos is None or not 0 < pos[1] < fim or atras_dos_avisos(tx, *pos)
            if escondida and vao and vao["altura"] > 0 and self.fechar_avisos():
                continue
            if escondida:
                x, y = self.ponto(640, 400)
                xdo("mousemove", str(x), str(y), "click", "--repeat", "8", "--delay", "40", "5")
                time.sleep(0.6)
                continue
            x, y = self.ponto(*pos)
            xdo("mousemove", str(x), str(y), "click", "1")
            tx = self.esperar_vao(abriu)
            # O Início acabou de voltar, e o vão dos avisos se abriu no mesmo instante do clique: o programa o descarta (N6), e a
            # pessoa clica de novo. Com o vão fechado, o clique tinha de valer.
            if abriu(tx) or not vao or vao_da_tela(tx)["altura"] == 0:
                return abriu(tx)
        return False

    def esperar_vao(self, condicao=None, segundos=6.0):
        """Lê a tela até o vão parar (e `condicao(textos)` valer, se vier uma). Devolve os últimos textos lidos: quem
        chama confere, e a espera sozinha não aprova nada."""
        fim = time.monotonic() + segundos
        while True:
            tx = self.textos()
            vao = vao_da_tela(tx)
            if (vao is None or vao["parado"]) and (condicao is None or condicao(tx)):
                return tx
            if time.monotonic() > fim:
                return tx
            time.sleep(0.1)

    def autorizar_olho(self, ainda_coberto):
        """Confere o pedido no abismo e a proteção antes de autorizar."""
        def pedido(textos):
            return any(t == "Senha do gerente" for _, _, t in textos)

        textos = self.esperar_vao(lambda t: pedido(t) and not janelinha_no_vao(t))
        if not pedido(textos):
            raise AssertionError(f"faltou o pedido de senha em {self.saida}")
        erro = janelinha_no_vao(textos)
        if erro:
            raise AssertionError(f"senha fora do abismo em {self.saida}: {erro}")
        if not ainda_coberto(textos):
            raise AssertionError(f"valor visível antes da senha em {self.saida}")
        xdo("type", "--delay", "25", SENHA["Ana"])
        xdo("key", "Return")
        textos = self.esperar_vao(lambda t: not pedido(t))
        if pedido(textos):
            raise AssertionError(f"a senha do olho não foi aceita em {self.saida}")

    def posicao_do_texto(self, texto):
        """(x, y) do texto quando a tela aceita o clique, ou None."""
        for x, y, t in self.textos_para_clicar():
            if simples(t) == simples(texto):
                return x, y
        return None

    def entrar(self, usuario, senha=None):
        """Clica no nome na tela de entrada e digita a senha (`senha`, ou a de
        sempre deste usuário em `SENHA`: a de uma loja nova, que segue a DP-33).

        H20 × roteiros (integração 2, 13/11): desde a H20 (a entrada rola, com
        os cartões de dois em dois), a primeira leitura da tela de entrada pode
        pegar o layout ainda provisório (os cartões um sobre o outro, o nome
        64 px abaixo de onde fica); o clique ali cai fora do cartão e a tela
        continua na entrada. Antes de clicar, a posição do nome tem de ser a
        mesma em duas leituras seguidas."""
        anterior = None
        fim = time.monotonic() + 40.0
        while time.monotonic() < fim:
            time.sleep(0.20 if anterior is not None else 0.15)
            try:
                posicao = self.posicao_do_texto(usuario)
            except RuntimeError:
                posicao = None
            if posicao is not None and posicao == anterior:
                xdo("mousemove", str(posicao[0]), str(posicao[1]), "click", "1")
                break
            anterior = posicao
        else:
            raise RuntimeError(f"a tela de entrada não apareceu (veja {self.saida})")
        # Espera reativa até o campo de senha aparecer (mantém tolerância em máquinas lentas).
        alvo_senha = simples(f"Senha de {usuario}")
        fim_senha = time.monotonic() + 3.0
        while time.monotonic() < fim_senha:
            time.sleep(0.08)
            try:
                tx = self.textos()
            except RuntimeError:
                continue
            if any(simples(t) == alvo_senha or simples(t) == "entrar" for _, _, t in tx):
                break
        time.sleep(0.10)
        xdo("type", "--delay", "25", senha if senha is not None else SENHA[usuario])
        xdo("key", "Return")
        # Espera reativa até sair da tela de entrada + folga de assentamento da tela destino.
        fim_saida = time.monotonic() + 12.0
        while time.monotonic() < fim_saida:
            time.sleep(0.12)
            try:
                tx = self.textos()
            except RuntimeError:
                continue
            if not any(simples(t) == "quem esta usando?" for _, _, t in tx):
                time.sleep(0.6)
                return
        time.sleep(0.6)

    def foto(self, sufixo=""):
        caminho = os.path.join(self.fotos, self.nome + sufixo + ".png")
        subprocess.run(["import", "-window", "root", caminho], env=dict(os.environ, DISPLAY=TELA), check=True)
        return caminho

    def fechar(self):
        self.p.terminate()
        try:
            self.p.wait(10)
        except subprocess.TimeoutExpired:
            self.p.kill()
        self.log.close()


def conferir(nome, foto, textos, tem=(), nao_tem=(), igual=(), sem_igual=(), sem_percentual=False):
    """tem/nao_tem: pedaço de algum texto; igual/sem_igual: o texto inteiro;
    sem_percentual: nenhum número com % (um % de lucro ou margem)."""
    todos = [simples(t) for _, _, t in textos]
    # 016 T084: as linhas TESTE_… do despejo (ex.: TESTE_MARGEM:32, da T080) não são texto na tela; contadas, o
    # nao_tem "margem" da caixa-compra reprovava sem nada na tela dizer margem. Saem só das conferências do que NÃO
    # pode aparecer: o tem/igual continua vendo todas (o caso E da navegação guiada exige "TESTE_PILHA:3").
    visiveis = [simples(t) for _, _, t in textos if not t.startswith("TESTE_")]
    erros = []
    if sem_percentual:
        achados = [x for x in visiveis if re.search(r"\d\s*%", x)]
        if achados:
            erros.append(f"apareceu um percentual em {achados[:3]}")
    for t in tem:
        if not any(simples(t) in x for x in todos):
            erros.append(f"faltou \"{t}\"")
    for t in nao_tem:
        achados = [x for x in visiveis if simples(t) in x]
        if achados:
            erros.append(f"apareceu \"{t}\" em {achados[:3]}")
    for t in igual:
        if simples(t) not in todos:
            erros.append(f"faltou o texto \"{t}\"")
    for t in sem_igual:
        if simples(t) in visiveis:
            erros.append(f"apareceu o texto \"{t}\"")
    print(("✔ " if not erros else "✘ ") + nome + ("" if not erros else ": " + "; ".join(erros) + f" (foto: {foto})"))
    return not erros


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-d09-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-d09-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    tudo_certo = True
    try:
        filtro, compra, oleo = montar_loja(pasta)
        liberada = os.path.join(pasta, "resultados-livres")
        os.makedirs(liberada)
        outra_peca, _, _ = montar_loja(liberada, resultados=True)
        cadastro = os.path.join(pasta, "campos-livres")
        os.makedirs(cadastro)
        cadastrada, _, _ = montar_loja(cadastro, campos=True)
        casos = [
            # (nome, usuário, tela, propriedades, conferências)
            ("gerente-peca-nova", "Ana", "TelaPeca", {},
             dict(igual=["Custo", "Lucro", "Revenda"],
                  nao_tem=["Mudar o preço de venda de uma peça já cadastrada"])),
            ("caixa-peca-nova", "Bia", "TelaPeca", {},
             dict(igual=["Revenda"], sem_igual=["Custo", "Lucro", "% sobre o custo", "Lucro sobre o custo"])),
            ("resultados-peca-nova", "Bia", "TelaPeca", {},
             dict(igual=["Revenda"], sem_igual=["Custo", "Lucro", "% sobre o custo", "Lucro sobre o custo"])),
            ("resultados-peca-aberta", "Bia", "TelaPeca", {"produtoId": outra_peca},
             dict(igual=["Revenda"], sem_igual=["Custo", "Lucro", "% sobre o custo", "Lucro sobre o custo"])),
            ("campos-peca-nova", "Bia", "TelaPeca", {},
             dict(igual=["Custo", "Lucro", "Revenda"])),
            ("campos-servico", "Bia", "TelaPeca", {"novoServico": True},
             dict(igual=["Revenda", "Outros preços"])),
            ("campos-peca-aberta", "Bia", "TelaPeca", {"produtoId": cadastrada},
             dict(igual=["Custo", "Lucro", "Revenda"])),
            ("caixa-peca", "Bia", "TelaPeca", {"produtoId": filtro},
             # 016 T084 M2 (dono, 09/12): a nota do caixa só avisa a senha, sem falar de custo nem de lucro.
             dict(tem=["Mudar o preço de venda de uma peça já cadastrada pede a senha do gerente",
                       "100,00"],
                  nao_tem=["sobre o custo", "ficam com o gerente", "% de lucro"], igual=["Revenda"], sem_igual=["Custo", "Lucro"])),
            ("gerente-peca", "Ana", "TelaPeca", {"produtoId": filtro},
             dict(igual=["Custo", "Lucro", "Revenda"],
                  nao_tem=["Mudar o preço de venda de uma peça já cadastrada"])),
            ("caixa-compra", "Bia", "TelaCompra", {"compraId": compra},
             # O nome da opção "pelo % de lucro de cada peça" pode aparecer;
             # nenhum valor de % nem margem.
             dict(igual=["Custo por peça R$"], nao_tem=["margem", "sobre o custo"], sem_percentual=True)),
            ("caixa-parados", "Bia", "TelaEstoque", {"secao": "parados"},
             dict(tem=["Dinheiro parado", "só o gerente"], nao_tem=["pelo custo"])),
            ("gerente-parados", "Ana", "TelaEstoque", {"secao": "parados"},
             dict(tem=["Dinheiro parado", "pelo custo"], nao_tem=["só o gerente"])),
        ]
        for nome, usuario, tela, props, c in casos:
            loja = {"resultados": liberada, "campos": cadastro}.get(nome.split("-")[0], pasta)
            r = Rustinho(loja, tela, props, fotos, nome)
            try:
                r.entrar(usuario)
                # OLHO-1 (25/11/2026): com o olho fechado (o padrão ao entrar), custo e margem
                # somem para todos. A D-09 é sobre quem pode ver: confere com o olho aberto.
                if nome.endswith("-peca-nova"):
                    tudo_certo &= conferir(nome + "-fechado", r.foto("-fechado"), r.textos(),
                                           tem=["Mostrar valores"], sem_igual=["Custo", "Lucro", "% sobre o custo", "Lucro sobre o custo"])
                if r.clicar("Mostrar valores"):
                    if usuario == "Ana":
                        if tela == "TelaPeca":
                            r.autorizar_olho(lambda ts: not any(t in ("Custo", "Lucro") for _, _, t in ts))
                        elif tela == "TelaEstoque":
                            r.autorizar_olho(lambda ts: not any("R$ " in t and "," in t and "•" not in t
                                                              for _, _, t in ts))
                    time.sleep(1)
                tudo_certo &= conferir(nome, r.foto(), r.textos(), **c)
                # No serviço o custo e o lucro ficam em Outros preços. A permissão também vale ali.
                if tela == "TelaPeca":
                    if not r.clicar("Outros preços"):
                        raise RuntimeError(f"não achei Outros preços (veja {r.saida})")
                    r.esperar_vao(lambda t: any(tx == "Tabelas de preço" for _, _, tx in t))
                    campos = ["Custo", "Lucro sobre o custo"]
                    liberado = usuario == "Ana" or loja == cadastro
                    tudo_certo &= conferir(nome + "-tabelas", r.foto("-tabelas"), r.textos(),
                                           igual=["Tabelas de preço", "Revenda", "Preço"] + (campos if liberado else []),
                                           sem_igual=[] if liberado else campos + ["Lucro", "% sobre o custo"])
                if nome == "caixa-compra":
                    if not r.clicar("Nota e custos"):
                        raise RuntimeError(f"não achei Nota e custos (veja {r.saida})")
                    r.esperar_vao(lambda t: any(tx.startswith("Atualizar o preço de revenda") for _, _, tx in t))
                    tudo_certo &= conferir(nome + "-nota", r.foto("-nota"), r.textos(),
                                           tem=["Atualizar o preço de revenda"], nao_tem=["margem", "sobre o custo"],
                                           sem_percentual=True)
            finally:
                r.fechar()

        # O caixa muda o preço de uma peça com custo: a tela pede a senha do
        # gerente para a regra de preço; com ela, salva (uma vez só).
        antes = preco_gravado(pasta, filtro)
        r = Rustinho(pasta, "TelaPeca", {"produtoId": filtro}, fotos, "caixa-muda-preco")
        try:
            r.entrar("Bia")
            if not r.clicar("100,00"):
                raise RuntimeError(f"não achei o preço de revenda (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "120")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-muda-preco: pede o gerente", r.foto("-1"), r.textos(),
                                   tem=["Liberar", "Autorize: mudar o preço de venda", "Vale só para isto, uma vez"])
            if preco_gravado(pasta, filtro) != antes:
                print("✘ caixa-muda-preco: gravou sem a senha do gerente")
                tudo_certo = False
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(3)
            foto = r.foto("-2")
            ok = preco_gravado(pasta, filtro) == 12000
            print(("✔ " if ok else "✘ ") + "caixa-muda-preco: com a senha, salvou R$ 120,00"
                  + ("" if ok else f" (foto: {foto})"))
            tudo_certo &= ok
            # A senha foi usada: mudar de novo pede outra vez.
            # AV-1 (notificações no alto, decisão de 15/11/2026; não é o D-09r): o aviso "Alterações salvas." reserva o
            # espaço dele no alto e, quando some (3 s), a tela volta com a animação de 140 ms. A posição do preço é
            # lida depois disso (antes, o clique chegava junto da volta e caía fora do campo). Só espera: nenhuma
            # conferência muda.
            for _ in range(40):
                if not any("Alterações salvas" in t for _, _, t in r.textos()):
                    break
                time.sleep(0.25)
            time.sleep(0.4)
            if not r.clicar("120,00"):
                raise RuntimeError(f"não achei o preço novo (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "130")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-muda-preco: a senha não ficou aberta", r.foto("-3"), r.textos(),
                                   tem=["Liberar", "mudar o preço de venda"])
            if preco_gravado(pasta, filtro) != 12000:
                print("✘ caixa-muda-preco: gravou a segunda mudança sem a senha")
                tudo_certo = False
        finally:
            r.fechar()

        # Peça sem custo: mudar o preço também pede o gerente; desistir não grava.
        antes = preco_gravado(pasta, oleo)
        r = Rustinho(pasta, "TelaPeca", {"produtoId": oleo}, fotos, "caixa-preco-sem-custo")
        try:
            r.entrar("Bia")
            if not r.clicar("30,00"):
                raise RuntimeError(f"não achei o preço do óleo (veja {r.saida})")
            xdo("key", "ctrl+a")
            xdo("type", "--delay", "60", "33")
            time.sleep(0.5)
            xdo("key", "F2")
            time.sleep(2)
            tudo_certo &= conferir("caixa-preco-sem-custo: pede o gerente", r.foto("-1"), r.textos(),
                                   tem=["Liberar", "mudar o preço de venda"])
            r.clicar_seta_de_cima()
            time.sleep(1.5)
            ok = preco_gravado(pasta, oleo) == antes
            print(("✔ " if ok else "✘ ") + "caixa-preco-sem-custo: desistiu, nada gravado")
            tudo_certo &= ok
        finally:
            r.fechar()

        # Configurações: a senha abre só para consultar. 0.9.15: Backup fica em
        # Simultaneidade pede uma senha ao entrar (Histórico, Caixas e
        # Backup). Duplicatas passou para o assistente. Gerente pede a dela.
        r = Rustinho(pasta, "TelaConfiguracoes", {}, fotos, "caixa-configuracoes")
        try:
            r.entrar("Bia")
            if not r.clicar("Senha do gerente"):
                raise RuntimeError(f"não achei o botão Senha do gerente (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: a senha é só para consultar", r.foto("-1"), r.textos(),
                                   tem=["Configurações da loja: autorize a consulta", "Para gravar, a senha é pedida de novo"])
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(2)
            if not r.clicar("Gerente"):
                raise RuntimeError(f"a pílula Gerente não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: a pílula Gerente pede a senha dela", r.foto("-3"), r.textos(),
                                   tem=["Gerente: autorize a consulta", "Liberar"])
            r.clicar_seta_de_cima()
            time.sleep(1)
            if not r.clicar("Simultaneidade"):
                raise RuntimeError(f"a pílula Simultaneidade não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: Simultaneidade pede a senha", r.foto("-2"), r.textos(),
                                   tem=["Simultaneidade: autorize a consulta", "Liberar"])
            xdo("type", "--delay", "80", SENHA["Ana"])
            xdo("key", "Return")
            time.sleep(2)
            if not r.clicar("Backup"):
                raise RuntimeError(f"a subpílula Backup não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: o Backup abre sem pedir de novo", r.foto("-2b"), r.textos(),
                                   tem=["Histórico", "Caixas", "Fiscal", "Fazer backup agora"],
                                   nao_tem=["Duplicatas", "Backup: autorize", "Liberar"])
            # FALHA-05: com a mesma senha, Caixas e Histórico abrem sem
            # pedir de novo; a pílula Gerente continua pedindo a dela.
            for parte, texto in [("Caixas", "Segurança dos caixas"), ("Histórico", "Histórico")]:
                if not r.clicar(parte):
                    raise RuntimeError(f"a subpílula {parte} não apareceu (veja {r.saida})")
                time.sleep(1.5)
                tudo_certo &= conferir(f"caixa-configuracoes: {parte} abre sem pedir de novo", r.foto("-2" + parte[0]), r.textos(),
                                       tem=[texto], nao_tem=["autorize a consulta", "Liberar"])
            if not r.clicar("Gerente"):
                raise RuntimeError(f"a pílula Gerente não apareceu (veja {r.saida})")
            time.sleep(1.5)
            tudo_certo &= conferir("caixa-configuracoes: depois da Simultaneidade, a pílula Gerente ainda pede a senha dela",
                                   r.foto("-4"), r.textos(), tem=["Gerente: autorize a consulta", "Liberar"])
        finally:
            r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if tudo_certo else 1)


if __name__ == "__main__":
    main()
