#!/usr/bin/env python3
"""0.9.19 Beta, T024c (010; `plano_T024c.md` com as emendas E-C1 a E-C3): ESCP e RCOP na tela.

ESCP, "Escolher peça existente" nas pendências de identificação XML (loja `montar_pendencias_com_caixa`):
- E1: escolher a peça liga a pendência (`situacao = 'resolvida'` com a peça clicada) e fecha "Qual é a peça?". Desde a
  016 (D22) o caminho é o assistente das pendências (TelaPendenciasXml): nas novas, "Já existe: escolher a peça", a
  linha diz "Será ligada a…" e o Ctrl+Enter cadastra; nas escolhas, "Escolher a peça" e o Enter confirma.
- E2: a busca abre com a primeira palavra da descrição ("pastilha"), a nota diz "Na nota: <descrição> · cód. <código>"
  e a lista só tem "PASTILHA…".
- E3: zero TypeError/ReferenceError, "Binding loop", "polish loop" e "Rustinho: escolher peça sem id" no registro.

RCOP, o código de recuperação na janelinha (loja criada pela própria tela, como o T8 do `telas_beta_t009.py`):
- L1: o limpador tira um código de teste sorteado na hora de linhas `RET:` e `TOQUE:` (sem isso, nada roda: código 2).
- R1: nenhuma linha do despejo (texto, `RET:`, `TOQUE:`) tem token com a forma do código; o item
  `codigoDeRecuperacaoMostrado` despeja a máscara `••••-••••-••••-••••-••••`.
- R2: nenhum controle (botão de copiar) dentro do retângulo do código, e nenhum "Copiado" depois dos gestos.
- R3: as seleções CLIPBOARD e PRIMARY, lidas por um cliente X próprio em python-xlib (E-C1), não recebem nada do
  código: auto-teste do leitor, controle com um campo de verdade, o sentinela retomado antes de cada gesto
  (clique, duplo, triplo, arrasto, arrasto + Ctrl+C, Ctrl+A + Ctrl+C, botão direito + Esc) e a leitura depois.
- R4: o código não é cortado: `TESTE_CODIGO_CORTADO:<truncated>|<pixelSize>|<lineCount>` com 0, letra ≥ 28 em
  1920 × 1080 e ≥ 16 em 340 × 480, uma linha, o `RET:` cabe, o "Anotei" cabe em 340 × 480; sem "Binding loop" nem
  "polish loop".
- R5: o registro da rodada e o `registro/` da loja não têm token com a forma do código.
- T-20 (T022; D16, T5-1): o QR com o mesmo código: em 1920 × 1080 o QR (`qrDoCodigoDeRecuperacao`, ~176 px) é lido
  pelo `zbarimg --raw -q` numa foto crua guardada numa pasta temporária, apagada logo depois da leitura (sem o
  zbarimg: INCONCLUSIVO); o lido tem a forma do código (5 grupos de 4 do ALFABETO); nenhuma linha do despejo tem
  "data:" (nenhuma Image com endereço de dados), nenhuma linha de módulo do QR (`moduloDoQr`) e nenhuma sequência de
  21 ou mais '0'/'1'; em 340 × 480 o QR fica em cima do código, com ~140 px. O lido (nunca impresso) endurece o R1 e
  o R5: o código exato não aparece em nenhum despejo nem registro. Revisão 30 (achados 2 a 4):
  - cada foto coberta é aberta de novo: o zbarimg não lê nada nela, e os pixels da região do QR são todos pretos;
  - o S-8 também pela imagem: nenhuma linha `ICONE:` do QR (uma Image com `source`) e, no QML, nenhum `Image`,
    "data:", "image://" nem "file://" no `MatrizQr.qml` nem no bloco da janelinha no `Main.qml`;
  - a posição: em 1920 × 1080 o QR fica à esquerda do código, na mesma faixa vertical, e os dois dentro da área à
    vista (a do `RET:` do código, recortada pela rolagem da janelinha); em 340 × 480 os dois inteiros dentro dessa área
    e da janela, e o QR de 140 px também é lido, igual ao de 1920 × 1080.
- R1e (T022): o código exato lido no QR não aparece em nenhum despejo (1920 × 1080, 340 × 480 e depois do
  "Anotei"); sem a leitura do QR, INCONCLUSIVO.
- T-26 (T022; M-67): depois do "Anotei", o despejo não tem o código, nem a máscara, nem o QR, e a janela não guarda
  mais nada (`TESTE_CODIGO_GUARDADO:0|0`).
- T-27 (T039 parecer 2, M5): em 340 × 480, 640 × 480, 800 × 520, 1280 × 540, 1100 × 559 e 759 × 760 (as bordas do
  "estreito" e do "baixo"), o código inteiro à vista, o "Anotei" ativo e sem encostar nele, e a nota de rolar
  escondida; nunca o "Anotei" ativo com o código fora da vista. A folga até o "Anotei" vai à MEDIDA T-27.

Nada imprime o código nem a matriz: só tamanhos e formas. Os registros passam pelo limpador no fim (também no
`finally`), e as fotos da janelinha saem com o retângulo do código e o do QR cobertos de preto.

Saída: 0 aprovado; 1 alguma conferência reprovou; 2 inconclusivo (nada reprovou, mas algo não pôde ser provado:
python-xlib ausente, controle do leitor que falhou, gesto que não chegou). O inconclusivo nunca conta como aprovado.

Uso (sempre isolado da rede, pelo executor ou pelo rodar_isolado.sh; precisa de Xvfb, xdotool, ImageMagick, cargo e
python-xlib; o T-20 precisa do zbarimg, do pacote zbar-tools):
    RUSTINHO_PROGRAMA=/caminho/rustinho python3 app/testes/telas_t024c_escp_rcop.py [pasta das fotos]
    RUSTINHO_T024C_CASOS=escp|rcop|escp,rcop (padrão: os dois); RUSTINHO_T024C_DUAS_LINHAS=1 aceita 2 linhas (AK-16 e).
Modos internos (AL-5), despachados antes dos imports pesados:
    python3 -I telas_t024c_escp_rcop.py --dono <texto>    dono das duas seleções; "retomar"/"sair" pela entrada
    python3 -I telas_t024c_escp_rcop.py --ler clipboard|primary    uma linha JSON (dono, estado, hex)
"""

import os
import sys

ALFABETO = "0123456789ABCDEFGHJKMNPQRSTVWXYZ"


def _x():
    """O python-xlib (E-C1). Sem ele, código 3: o roteiro conta INCONCLUSIVO."""
    try:
        from Xlib import X, Xatom, display
        from Xlib.protocol import event
    except ImportError:
        print('{"estado": "sem_xlib"}', flush=True)
        sys.exit(3)
    return X, Xatom, display, event


def _id(janela):
    """O número de uma janela do X (0 = nenhuma)."""
    return int(getattr(janela, "id", janela) or 0)


def _modo_dono(texto):
    """Toma CLIPBOARD e PRIMARY com `texto` e serve os pedidos até "sair" (ou o fim da entrada)."""
    import select

    X, Xatom, display, event = _x()
    d = display.Display(os.environ["DISPLAY"])
    janela = d.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
    utf8 = d.intern_atom("UTF8_STRING")
    alvos = d.intern_atom("TARGETS")
    selecoes = (d.intern_atom("CLIPBOARD"), Xatom.PRIMARY)
    dados = texto.encode("utf-8")

    def tomar():
        for s in selecoes:
            janela.set_selection_owner(s, X.CurrentTime)
        d.flush()
        return all(_id(d.get_selection_owner(s)) == janela.id for s in selecoes)

    print(f"JANELA {janela.id} {'ok' if tomar() else 'falhou'}", flush=True)
    while True:
        prontos, _, _ = select.select([d.fileno(), sys.stdin], [], [], 0.3)
        if sys.stdin in prontos:
            linha = sys.stdin.readline()
            if not linha or linha.strip() == "sair":
                return
            if linha.strip() == "retomar":
                print(f"RETOMOU {'ok' if tomar() else 'falhou'}", flush=True)
        while d.pending_events():
            e = d.next_event()
            if e.type != X.SelectionRequest:
                continue
            prop = e.property if e.property != X.NONE else e.target
            if e.target == alvos:
                e.requestor.change_property(prop, Xatom.ATOM, 32, [alvos, utf8, Xatom.STRING])
            elif e.target in (utf8, Xatom.STRING):
                e.requestor.change_property(prop, e.target, 8, dados)
            else:
                prop = X.NONE
            resposta = event.SelectionNotify(time=e.time, requestor=e.requestor, selection=e.selection,
                                             target=e.target, property=prop)
            e.requestor.send_event(resposta, event_mask=0)
            d.flush()


def _modo_ler(qual):
    """Lê uma seleção (ConvertSelection para UTF8_STRING e, se falhar, STRING) e escreve uma linha JSON."""
    import json
    import select
    import time

    X, Xatom, display, event = _x()
    import Xlib

    d = display.Display(os.environ["DISPLAY"])
    janela = d.screen().root.create_window(0, 0, 1, 1, 0, X.CopyFromParent)
    sel = d.intern_atom("CLIPBOARD") if qual == "clipboard" else Xatom.PRIMARY
    prop = d.intern_atom("RUSTINHO_T024C_LEITURA")
    incr = d.intern_atom("INCR")
    saida = {"dono": _id(d.get_selection_owner(sel)), "estado": "vazio", "hex": "",
             "xlib": ".".join(str(n) for n in getattr(Xlib, "__version__", ())),
             "python": f"{sys.version_info[0]}.{sys.version_info[1]}"}
    if saida["dono"]:
        saida["estado"] = "sem_formato"
        for alvo in (d.intern_atom("UTF8_STRING"), Xatom.STRING):
            janela.convert_selection(sel, alvo, prop, X.CurrentTime)
            d.flush()
            aviso = None
            fim = time.monotonic() + 3.0
            while aviso is None and time.monotonic() < fim:
                while d.pending_events():
                    e = d.next_event()
                    if e.type == X.SelectionNotify and e.selection == sel:
                        aviso = e
                        break
                if aviso is None:
                    select.select([d.fileno()], [], [], 0.1)
            if aviso is None:
                saida["estado"] = "tempo"
                break
            if aviso.property == X.NONE:
                continue
            r = janela.get_full_property(prop, X.AnyPropertyType)
            if r is not None and r.property_type == incr:
                saida["estado"] = "incr"
                break
            valor = b"" if r is None else (r.value if isinstance(r.value, bytes) else bytes(r.value))
            saida.update(estado="ok", hex=valor.hex())
            break
    print(json.dumps(saida), flush=True)


if __name__ == "__main__" and len(sys.argv) >= 3 and sys.argv[1] in ("--dono", "--ler"):
    (_modo_dono if sys.argv[1] == "--dono" else _modo_ler)(sys.argv[2])
    sys.exit(0)

import json  # noqa: E402
import re  # noqa: E402
import secrets  # noqa: E402
import select  # noqa: E402
import shutil  # noqa: E402
import sqlite3  # noqa: E402
import subprocess  # noqa: E402
import tempfile  # noqa: E402
import time  # noqa: E402

os.environ.setdefault("RUSTINHO_TELA", ":69")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import telas_dev2_protocolo4 as d  # noqa: E402  (os auxiliares da Beta; a senha da Ana é 12345678)
import tela_virtual  # noqa: E402

u, base, tema = d.u, d.base, d.tema
TELA = u.TELA
ESTE = os.path.abspath(__file__)
NOME_DO_CODIGO = "codigoDeRecuperacaoMostrado"
NOME_DO_QR = "qrDoCodigoDeRecuperacao"
LEGENDA_DO_QR = "Leia o QR com um gerenciador de senhas, ou imprima a imagem. Não fotografe a tela."
LOJA_DO_CONTROLE = "Loja do Código"

OK, REPROVA, INCONCLUSIVO = "ok", "reprova", "inconclusivo"
resultados = {}


def conferir(codigo, nome, estado, detalhe=""):
    resultados[codigo] = (estado, nome, limpar_texto(detalhe)[0])


# ---- A forma do código e o limpador (AL-1) ----

SEPARA = re.compile(r"[^0-9A-Za-z-]+")
TOKEN = re.compile(r"[0-9A-Za-z-]+")
MASCARA = re.compile(r"^•{4}(-•{4}){4}$")
# AN-3 (parecer 104): o código em grupos separados por espaço, tabulação ou hífen ("XXXX XXXX XXXX XXXX XXXX"), que o
# corte do AL-1 partiria em 5 tokens curtos. Só maiúsculas e algarismos, para não pegar palavras soltas do texto.
ESPACADO = re.compile(r"(?<![0-9A-Za-z])(?:(?:[0-9A-Z]{4}[ \t-]+){4}[0-9A-Z]{4}|(?:[0-9A-Z]{5}[ \t-]+){3}[0-9A-Z]{5})"
                      r"(?![0-9A-Za-z])")


def normalizar(texto):
    """Como o `normalizar_codigo` do núcleo: sem hífens e espaços, maiúsculas, O→0, I e L→1."""
    s = "".join(c for c in texto if not c.isspace() and c != "-").upper()
    return s.translate(str.maketrans("OIL", "011"))


def parece_codigo(token):
    n = normalizar(token)
    return len(n) == 20 and all(c in ALFABETO for c in n)


def trechos_de_codigo(linha):
    """Quantos trechos da linha têm a forma de um código: os tokens cortados por `re.split` e normalizados, e os
    grupos separados por espaço (AN-3)."""
    espacados = [m for m in ESPACADO.finditer(linha) if parece_codigo(m.group(0))]
    resto = ESPACADO.sub(lambda m: " " if parece_codigo(m.group(0)) else m.group(0), linha)
    return len(espacados) + sum(1 for tok in SEPARA.split(resto) if tok and parece_codigo(tok))


def limpar_texto(texto):
    """(texto sem nenhum token com a forma do código, quantos trocou)."""
    trocas = 0

    def troca(m):
        nonlocal trocas
        if parece_codigo(m.group(0)):
            trocas += 1
            return "••••"
        return m.group(0)

    # AN-3: primeiro os grupos separados por espaço, depois os tokens.
    return TOKEN.sub(troca, ESPACADO.sub(troca, texto)), trocas


def limpar_pasta(pasta):
    """Passa o limpador em todo registro de texto da pasta das fotos (AK-7, AL-3). Devolve (arquivos, trechos)."""
    arquivos = trechos = 0
    for raiz, _, nomes in os.walk(pasta):
        for nome in nomes:
            if not nome.endswith((".log", ".ambiente", ".txt")):
                continue
            caminho = os.path.join(raiz, nome)
            try:
                with open(caminho, encoding="utf-8", errors="replace") as f:
                    texto = f.read()
            except OSError:
                continue
            limpo, n = limpar_texto(texto)
            if n:
                with open(caminho, "w", encoding="utf-8") as f:
                    f.write(limpo)
                arquivos += 1
                trechos += n
    return arquivos, trechos


def forma(texto):
    """A forma de um texto (letras e algarismos viram x), nunca o conteúdo."""
    return re.sub(r"[0-9A-Za-z]", "x", texto)[:40]


def caso_l1():
    """L1: o limpador tira um código de teste sorteado agora de linhas `RET:` e `TOQUE:` do formato do despejo."""
    codigo = "".join(secrets.choice(ALFABETO) for _ in range(20))
    em4 = "-".join(codigo[i:i + 4] for i in range(0, 20, 4))
    em5 = "-".join(codigo[i:i + 5] for i in range(0, 20, 5))
    espacado = " ".join(codigo[i:i + 4] for i in range(0, 20, 4))
    linhas = [
        f"120\t340\tRET:10,20,300,40,280,38,280|4|Text|{espacado}",
        f"120\t340\t{espacado}",
        f"120\t340\tRET:10,20,300,40,280,38,280|4|Text|{em4}",
        f"120\t340\tTOQUE:tap|Painel|QQuickMouseArea|{em4}|10,20,300,40|1",
        f"120\t340\tTOQUE:botao|Painel|Botao|Código {em5.lower()}|10,20,300,40|1",
        f"120\t340\t{em4}",
        f"0\t0\tvalor:{codigo},fim",
    ]
    sujas = 0
    for linha in linhas:
        limpo, _ = limpar_texto(linha)
        if trechos_de_codigo(limpo) or codigo in normalizar(limpo):
            sujas += 1
    inocente = f"120\t340\t{LOJA_DO_CONTROLE} · 2026-12-06T12:00:00-03:00 · 0193a1b2-c3d4-7e5f-8a9b-0c1d2e3f4a5b"
    intacta = limpar_texto(inocente)[0] == inocente
    certo = sujas == 0 and intacta
    conferir("L1", "o limpador tira um código de teste das linhas RET: e TOQUE:", OK if certo else INCONCLUSIVO,
             f"{len(linhas) - sujas} de {len(linhas)} linhas limpas; linha sem código intacta {intacta}")
    return certo


# ---- Os textos da tela ----

def so_textos(t):
    return [(x, y, tx) for x, y, tx in t if not tx.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_"))]


def igual(t, texto):
    return [(x, y, tx) for x, y, tx in so_textos(t) if base.simples(tx) == base.simples(texto)]


def achar(t, trecho):
    return [(x, y, tx) for x, y, tx in so_textos(t) if base.simples(trecho) in base.simples(tx)]


def toques(t):
    """[{tipo, nome, rect}] das linhas TOQUE:tipo|componente|classe|nome|x,y,l,a|ativo."""
    lista = []
    for _, _, tx in t:
        if not tx.startswith("TOQUE:"):
            continue
        partes = tx[len("TOQUE:"):].split("|")
        if len(partes) < 6:
            continue
        try:
            rect = tuple(float(v) for v in partes[-2].split(","))
        except ValueError:
            continue
        lista.append({"tipo": partes[0], "nome": "|".join(partes[3:-2]), "rect": rect, "ativo": partes[-1] == "1"})
    return lista


def dentro(px, py, r, folga=0.0):
    x, y, w, h = r
    return x - folga <= px <= x + w + folga and y - folga <= py <= y + h + folga


def contido(a, r, folga=2.0):
    x, y, w, h = a
    return dentro(x, y, r, folga) and dentro(x + w, y + h, r, folga)


def clicar_ponto(rr, x, y):
    px, py = rr.ponto(x, y)
    base.xdo("mousemove", str(px), str(py), "click", "1")


def lacos_e_erros(caminho, extras=()):
    """Linhas de erro de script, "Binding loop", "polish loop" e os textos de `extras` (só a contagem por tipo)."""
    achados = {}
    with open(caminho, encoding="utf-8", errors="replace") as f:
        for linha in f:
            for marca in ("TypeError", "ReferenceError", "Binding loop", "polish loop", *extras):
                if marca in linha:
                    achados[marca] = achados.get(marca, 0) + 1
    return achados


def foto_coberta(rr, sufixo, retangulos):
    """Foto da tela com cada retângulo (pixels lógicos da janela) coberto de preto; sem o Pillow, nenhuma foto. A foto
    crua fica numa pasta temporária fora das evidências e é apagada."""
    try:
        from PIL import Image, ImageDraw
    except ImportError:
        return None
    tmp = tempfile.mkdtemp(prefix="rustinho-t024c-foto-")
    try:
        crua = os.path.join(tmp, "crua.png")
        subprocess.run(["import", "-window", "root", crua], env=dict(os.environ, DISPLAY=TELA), check=True)
        img = Image.open(crua).convert("RGB")
        desenho = ImageDraw.Draw(img)
        for x, y, w, h in retangulos:
            ax, ay = rr.ponto(x, y)
            bx, by = rr.ponto(x + w, y + h)
            desenho.rectangle([ax - 8, ay - 8, bx + 8, by + 8], fill=(0, 0, 0))
        caminho = os.path.join(rr.fotos, rr.nome + sufixo + ".png")
        img.save(caminho)
        return caminho
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


# ---- O QR do código (T022) ----

FORMA_DO_LIDO = re.compile(r"^[" + ALFABETO + r"]{4}(-[" + ALFABETO + r"]{4}){4}$")
# A matriz em texto: uma linha da matriz tem 29 ou mais '0'/'1' seguidos (21 já é suspeito).
MATRIZ_EM_TEXTO = re.compile(r"[01]{21,}")


def ler_qr(rr, ret):
    """(estado, lido): a foto crua da tela, só numa pasta temporária apagada logo depois, recortada no QR (com folga
    clara) e lida pelo `zbarimg --raw -q`. Estados: "ok", "sem_zbarimg", "sem_pillow", "nada_lido". O lido nunca é
    impresso nem gravado."""
    if not shutil.which("zbarimg"):
        return "sem_zbarimg", ""
    try:
        from PIL import Image
    except ImportError:
        return "sem_pillow", ""
    tmp = tempfile.mkdtemp(prefix="rustinho-t022-qr-")
    try:
        crua = os.path.join(tmp, "crua.png")
        subprocess.run(["import", "-window", "root", crua], env=dict(os.environ, DISPLAY=TELA), check=True)
        x, y, w, h = ret
        ax, ay = rr.ponto(x, y)
        bx, by = rr.ponto(x + w, y + h)
        recorte = os.path.join(tmp, "qr.png")
        Image.open(crua).convert("L").crop((ax - 24, ay - 24, bx + 24, by + 24)).save(recorte)
        r = subprocess.run(["zbarimg", "--raw", "-q", recorte], capture_output=True, text=True, timeout=30)
        linhas = [l.strip() for l in r.stdout.splitlines() if l.strip()]
        return ("ok", linhas[0]) if r.returncode == 0 and linhas else ("nada_lido", "")
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def conferir_foto(rr, caminho, regioes, rotulo):
    """T-20 (revisão 30, achado 2): a foto já salva, aberta de novo. O zbarimg não pode ler nada nela, e cada região de
    `regioes` (nome, retângulo em pixels lógicos da janela) tem de estar toda preta: o texto do código E o QR (revisão
    34, R3: antes só o QR era conferido, e uma foto com o texto do código à mostra passava). Devolve a lista de
    (estado, mensagem), sem o que foi lido."""
    if caminho is None:
        return [("inconclusivo", f"{rotulo}: sem a foto coberta (sem o Pillow)")]
    achados = []
    if not shutil.which("zbarimg"):
        achados.append(("inconclusivo", f"{rotulo}: sem o zbarimg para ler a foto"))
    else:
        r = subprocess.run(["zbarimg", "--raw", "-q", caminho], capture_output=True, text=True, timeout=30)
        if any(linha.strip() for linha in r.stdout.splitlines()):
            achados.append(("reprova", f"{rotulo}: o zbarimg leu um código na foto coberta"))
        elif r.returncode not in (0, 4):
            # Revisão 31, N1: 1 a 3 são erros do zbarimg (a foto não abriu); "nada lido" só com a saída 4 (ou 0 vazia).
            achados.append(("inconclusivo", f"{rotulo}: o zbarimg não abriu a foto (saída {r.returncode})"))
    from PIL import Image
    with Image.open(caminho) as img:
        rgb = img.convert("RGB")
        for nome, (x, y, w, h) in regioes:
            ax, ay = rr.ponto(x, y)
            bx, by = rr.ponto(x + w, y + h)
            extremos = rgb.crop((round(ax), round(ay), round(bx), round(by))).getextrema()
            if any(maior > 0 for _, maior in extremos):
                achados.append(("reprova", f"{rotulo}: a região {nome} não está toda preta na foto"))
    return achados


def foto_do_codigo(rr, sufixo, regioes, rotulo):
    """R2.8 (R5): a foto da janelinha do código só fica na pasta com o texto do código E o QR no despejo (`regioes`:
    nome e retângulo, ou None) e cobertos. Faltando um, nenhuma foto; coberta pela metade, a foto é apagada. Devolve os
    achados do `conferir_foto`."""
    faltam = [nome for nome, r in regioes if r is None or min(r[2:4]) <= 0]
    if faltam:
        return [("reprova", f"{rotulo}: sem a região {' e a '.join(faltam)} no despejo; nenhuma foto guardada")]
    foto = foto_coberta(rr, sufixo, [r for _, r in regioes])
    achados = conferir_foto(rr, foto, regioes, rotulo)
    if foto and any(estado == "reprova" for estado, _ in achados):
        os.remove(foto)
    return achados


# O S-8 no QML (revisão 30, achado 3): nada de imagem nem de endereço no QR e na janelinha do código.
PROIBIDOS_NO_QR = re.compile(r"\b\w*Image\b|data:|image://|file://")
QML = os.path.join(os.path.dirname(ESTE), "..", "qml")


def sem_comentarios(texto):
    """O QML sem os comentários de linha (um "//" depois de espaço ou no começo; o de "file://" fica)."""
    return "\n".join(re.sub(r"(^|\s)//.*$", "", linha) for linha in texto.splitlines())


def bloco_da_janelinha(main):
    """O bloco `Painel { id: codigoDeRecuperacao ... }` do Main.qml, pelas chaves; None se não achar."""
    m = re.search(r"\n(\s*)Painel \{\n\s*id: codigoDeRecuperacao\n", main)
    if not m:
        return None
    nivel, i = 0, m.start() + 1
    for k in range(i, len(main)):
        if main[k] == "{":
            nivel += 1
        elif main[k] == "}":
            nivel -= 1
            if nivel == 0:
                return main[i:k + 1]
    return None


def s8_no_qml():
    """Lista de (estado, mensagem) da conferência estática: só as contagens, por arquivo."""
    achados = []
    try:
        with open(os.path.join(QML, "MatrizQr.qml"), encoding="utf-8") as f:
            matriz = sem_comentarios(f.read())
        with open(os.path.join(QML, "Main.qml"), encoding="utf-8") as f:
            bloco = bloco_da_janelinha(f.read())
    except OSError as e:
        return [("inconclusivo", f"QML não lido para o S-8: {type(e).__name__}")]
    if bloco is None:
        return [("reprova", "S-8: o bloco da janelinha do código não foi achado no Main.qml")]
    # Revisão 31, N3: o onClosed que limpa o código não pode limpar quando a guia fecha a janelinha para reabri-la.
    # Conferência só do texto (a cadeia da guia com esta janelinha não se alcança num roteiro).
    # T024: antes do retorno podem vir a volta da captura e a limpeza do Print (nada que apague o código); o que apaga
    # o código, a matriz e os dados da loja tem de vir depois dele.
    guarda = re.search(r"onClosed: \{(?P<antes>[^{}]*?)\bif \(fechandoParaGuia\)\s*return\b", sem_comentarios(bloco))
    if not guarda or re.search(r"\b(codigo|matriz|loja|computador|geradoEm)\s*=[^=]", guarda.group("antes")):
        achados.append(("reprova", "a janelinha do código limpa o código também quando a guia a fecha "
                                   "(falta o fechandoParaGuia no onClosed, ou há limpeza antes dele)"))
    for nome, texto in (("MatrizQr.qml", matriz), ("a janelinha no Main.qml", sem_comentarios(bloco))):
        n = len(PROIBIDOS_NO_QR.findall(texto))
        if n:
            achados.append(("reprova", f"S-8: {n} Image/“data:”/“image://”/“file://” em {nome}"))
    return achados


def icones_do_qr(t):
    """Linhas `ICONE:` do QR (uma Image ou um ícone com `source` no lugar do MatrizQr): a contagem."""
    return sum(1 for _, _, tx in t if tx.startswith(f"ICONE:{NOME_DO_QR}:"))


def area_a_vista(t):
    """A parte à vista do código (x, y, largura, altura), do `RET:` com a máscara: o recorte dos pais com clip (a
    rolagem da janelinha). None sem o `RET:`."""
    for _, _, tx in t:
        if not tx.startswith("RET:"):
            continue
        partes = tx[4:].split("|")
        if len(partes) < 4 or not MASCARA.match(partes[-1]):
            continue
        try:
            v = [float(n) for n in partes[0].split(",")]
        except ValueError:
            continue
        if len(v) >= 11:
            return v[7], v[8], v[9], v[10]
    return None


def tem_exato(texto, exato):
    """O código exato (normalizado, sem hífens nem espaços) aparece no texto?"""
    return bool(exato) and exato in normalizar(texto)


def vazamentos_do_qr(t):
    """O que o despejo não pode ter (T-20): linhas com "data:", linhas de módulo do QR e a matriz em texto. Devolve
    as contagens por tipo (nunca o conteúdo)."""
    achados = {"data:": 0, "moduloDoQr": 0, "matriz": 0}
    for _, _, tx in t:
        if "data:" in tx:
            achados["data:"] += 1
        if "moduloDoQr" in tx:
            achados["moduloDoQr"] += 1
        if MATRIZ_EM_TEXTO.search(tx):
            achados["matriz"] += 1
    return {k: v for k, v in achados.items() if v}


def guardado(t):
    """(caracteres do código, linhas da matriz) que a janela ainda guarda (TESTE_CODIGO_GUARDADO:), ou None."""
    for _, _, tx in t:
        if tx.startswith("TESTE_CODIGO_GUARDADO:"):
            try:
                a, b = tx.split(":", 1)[1].split("|")
                return int(a), int(b)
            except ValueError:
                return None
    return None


# ---- ESCP ----

def pendencia_da_nota(pasta, t):
    """(id, descrição, código do fornecedor) da pendente que a janelinha cita: "Na nota: <descrição>  ·  cód. <código>"
    (espaços normalizados). None se nenhuma casa (a nota errada, como o id interno, ou nenhuma nota)."""
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        linhas = c.execute("SELECT id, descricao, codigo_fornecedor FROM xml_pendencia_identificacao "
                           "WHERE situacao = 'pendente'").fetchall()
    finally:
        c.close()
    na_tela = {re.sub(r"\s+", " ", tx).strip() for _, _, tx in so_textos(t)}
    for linha in linhas:
        cod = linha[2] or ""
        referencia = re.sub(r"\s+", " ", f"Na nota: {linha[1]}" + (f"  ·  cód. {cod}" if cod else "")).strip()
        if referencia in na_tela:
            return linha
    return None


def geo_de(t, nome):
    """[(x, y, texto)] da linha GEO do item com esse objectName (x, y = o centro), ou []."""
    return [(x, y, tx) for x, y, tx in t if tx.startswith(f"GEO:{nome}:")]


def clicar_geo(rr, t, nome):
    achados = geo_de(t, nome)
    if achados:
        clicar_ponto(rr, achados[0][0], achados[0][1])
        time.sleep(0.6)
    return bool(achados)


def caso_escp(fotos, logs):
    modelo = tempfile.mkdtemp(prefix="rustinho-t024c-pendencias-")
    rr = None
    try:
        base._aux_nucleo.executar("lojas_de_teste", "montar_pendencias_com_caixa", {"RUSTINHO_LOJA_TESTE": modelo},
                                  raiz=base.RAIZ)
        rr = u.Rustinho(modelo, "TelaPecas", {}, fotos, "t024c_escp")
        logs.append(rr.saida)
        time.sleep(0.5)
        rr.redimensionar(1920, 1080)
        rr.entrar("Ana")
        rr.abrir_assistente_de_pecas()
        time.sleep(4)
        # 016 (D22): a faixa de Peças abre o assistente das pendências; a aba "Pendências de identificação" da
        # janelinha acabou. A busca da peça abre pela linha das novas ("Já existe: escolher a peça") ou, na página
        # das escolhas, pela opção "Escolher a peça".
        t = d.esperar(rr, lambda x: bool(geo_de(x, "botaoRevisarNovas") or geo_de(x, "botaoComecarEscolhas")), 15)
        caminho = "novas" if geo_de(t, "botaoRevisarNovas") else "escolhas" if geo_de(t, "botaoComecarEscolhas") else ""
        if caminho == "novas":
            clicar_geo(rr, t, "botaoRevisarNovas")
            t = d.esperar(rr, lambda x: bool(geo_de(x, "nomeLinha0")), 8)
            clicar_geo(rr, t, "nomeLinha0")
            # T157: com o cursor no nome, a linha abre e mostra o botão (o Enter ficou para passar ao próximo nome). Nos
            # primeiros instantes ele não vale, para o segundo clique de um duplo clique não cair nele.
            time.sleep(1)
            t = d.esperar(rr, lambda x: bool(geo_de(x, "jaExisteLinha0")), 6)
            porta = geo_de(t, "jaExisteLinha0")
        elif caminho == "escolhas":
            clicar_geo(rr, t, "botaoComecarEscolhas")
            # A opção da busca se chama "Escolher a peça" ou "Escolher outra peça", conforme o motivo.
            t = d.esperar(rr, lambda x: bool(igual(x, "Escolher a peça") or igual(x, "Escolher outra peça")), 8)
            porta = igual(t, "Escolher a peça") or igual(t, "Escolher outra peça")
        else:
            porta = None
        if not porta:
            rr.foto("-0-sem-assistente")
            detalhe = f"o assistente não chegou à porta da busca (caminho “{caminho or 'nenhum'}”)"
            conferir("E1", "escolher a peça liga a pendência", REPROVA, detalhe)
            conferir("E2", "a busca abre com a primeira palavra e a referência com o código", REPROVA, detalhe)
            return
        time.sleep(0.5)
        t = rr.textos()
        # Rodada t024c_a2: no Qt 6.8.3, peças com os mesmos nomes ficam visíveis atrás da janelinha. Por isso as
        # peças da janelinha são as que estão em lugar novo (posição e texto), abaixo da busca dela e na largura dela.
        antes = {(x, y, tx) for x, y, tx in so_textos(t)}
        campos_antes = {c["rect"] for c in toques(t) if c["tipo"] == "campo"}
        c = sqlite3.connect(os.path.join(modelo, "rustinho.db"))
        try:
            nomes = {r[0] for r in c.execute("SELECT nome FROM produto WHERE ativo = 1")}
        finally:
            c.close()

        def campo_da_janelinha(tx):
            novos_campos = sorted((c["rect"][1], c["rect"]) for c in toques(tx)
                                  if c["tipo"] == "campo" and c["rect"] not in campos_antes)
            return novos_campos[0][1] if novos_campos else None

        def pecas_da_janelinha(tx):
            campo = campo_da_janelinha(tx)
            if campo is None:
                return []
            bx, by, bw, bh = campo
            return sorted((y, x, n) for x, y, n in so_textos(tx)
                          if n in nomes and (x, y, n) not in antes and bx <= x <= bx + bw and y > by + bh)

        clicar_ponto(rr, porta[0][0], porta[0][1])
        # Espera a janelinha com a busca dela; a lista pode vir vazia (o defeito de hoje), então não espera peças aqui.
        t2 = d.esperar(rr, lambda x: bool(achar(x, "Qual é a peça?")) and campo_da_janelinha(x) is not None, 10)
        time.sleep(0.5)
        t2 = rr.textos()
        rr.foto("-2-qual-e-a-peca")
        novos = pecas_da_janelinha(t2)
        busca = bool(igual(t2, "pastilha"))
        # A pendência da busca é a que a janelinha cita em "Na nota: <descrição>  ·  cód. <código>" (a nota certa).
        pend = pendencia_da_nota(modelo, t2)
        nota = pend is not None
        if not nota:
            notas = [tx for _, _, tx in so_textos(t2) if tx.startswith("Na nota:")]
            rr.foto("-2-sem-nota")
            conferir("E2", "a busca abre com a primeira palavra e a referência com o código", REPROVA,
                     f"busca com “pastilha” {busca}; nenhuma pendência aberta casa com a nota da janelinha "
                     f"(na janelinha: {notas})")
            conferir("E1", "escolher a peça liga a pendência", REPROVA, "sem a pendência da busca")
            return
        pid, descricao, cod = pend
        so_pastilha = bool(novos) and all(tx.startswith("PASTILHA") for _, _, tx in novos)
        conferir("E2", "a busca abre com a primeira palavra e a referência com o código",
                 OK if busca and nota and so_pastilha else REPROVA,
                 f"busca com “pastilha” {busca}; nota com “· cód.” {nota}; {len(novos)} peças na lista, "
                 f"todas PASTILHA {so_pastilha}")
        # O E1 prova o tratador da escolha (o `p.id`), e não a busca vazia, que o E2 já cobre: sem "pastilha" na
        # busca, o roteiro a digita, como a pessoa faria, para chegar ao clique numa peça.
        digitou = False
        campo = campo_da_janelinha(t2)
        if not busca and campo is not None:
            cx, cy, cw, ch = campo
            clicar_ponto(rr, cx + cw / 2, cy + ch / 2)
            time.sleep(0.3)
            base.xdo("key", "ctrl+a")
            d.digitar("pastilha")
            digitou = True
            # Espera a lista da janelinha ter peças (a busca roda 160 ms depois da última tecla), até 15 s.
            t2 = d.esperar(rr, lambda x: bool(pecas_da_janelinha(x)), 15)
            novos = pecas_da_janelinha(t2)
        if not novos:
            conferir("E1", "escolher a peça liga a pendência", REPROVA,
                     f"nenhuma peça para escolher na lista (busca da janelinha achada {campo is not None}; "
                     f"o roteiro digitou a busca {digitou}; “pastilha” no campo {bool(igual(t2, 'pastilha'))})")
            return
        y, x, escolhida = novos[0]
        clicar_ponto(rr, x, y)
        time.sleep(1.5)
        t3 = rr.textos()
        rr.foto("-3-depois")
        fechou = not achar(t3, "Qual é a peça?")
        # 016: a escolha fica na tela até a pessoa confirmar. Nas novas, a linha diz "Ligada à peça <código> · <nome>"
        # e o Ctrl+Enter cadastra; nas escolhas, a peça buscada aparece na opção e o Enter confirma.
        if caminho == "novas":
            aviso = bool(achar(t3, "Ligada à peça")) and bool(achar(t3, escolhida))
            base.xdo("key", "ctrl+Return")
        else:
            aviso = bool(achar(t3, escolhida))
            base.xdo("key", "Return")

        def situacao_agora():
            c = sqlite3.connect(os.path.join(modelo, "rustinho.db"))
            try:
                return c.execute("SELECT situacao FROM xml_pendencia_identificacao WHERE id = ?", (pid,)).fetchone()[0]
            finally:
                c.close()
        fim = time.time() + 15
        while situacao_agora() == "pendente" and time.time() < fim:
            time.sleep(0.5)
        rr.foto("-4-confirmou")
        c = sqlite3.connect(os.path.join(modelo, "rustinho.db"))
        try:
            situacao, produto = c.execute("SELECT situacao, produto_id FROM xml_pendencia_identificacao WHERE id = ?",
                                          (pid,)).fetchone()
            # AN-9 (parecer 104): a tela mostra o nome; o id da peça clicada vem do banco, e o nome tem de ser único.
            ids = [r[0] for r in c.execute("SELECT id FROM produto WHERE nome = ? AND ativo = 1", (escolhida,))]
        finally:
            c.close()
        if len(ids) != 1:
            conferir("E1", "escolher a peça liga a pendência", INCONCLUSIVO,
                     f"o nome da peça clicada aparece em {len(ids)} peças ativas; não dá para saber qual foi clicada")
            return
        ligou = situacao == "resolvida" and bool(produto) and produto == ids[0]
        conferir("E1", "escolher a peça liga a pendência", OK if fechou and aviso and ligou else REPROVA,
                 f"o roteiro digitou a busca {digitou}; “Qual é a peça?” fechou {fechou}; aviso {aviso}; "
                 f"situação {situacao}; produto_id vazio {not produto}; peça ligada é a clicada {ligou}")
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(modelo, ignore_errors=True)


# ---- RCOP: as seleções do X (E-C1, AK-2, AK-3) ----

def ler_selecao(qual):
    """{dono, estado, texto, xlib, python}. O texto fica só na memória: nunca é impresso."""
    try:
        r = subprocess.run([sys.executable, "-I", ESTE, "--ler", qual], env=dict(os.environ, DISPLAY=TELA),
                           capture_output=True, text=True, timeout=12)
    except subprocess.TimeoutExpired:
        return {"estado": "tempo", "dono": 0, "texto": ""}
    if r.returncode == 3:
        return {"estado": "sem_xlib", "dono": 0, "texto": ""}
    try:
        s = json.loads(r.stdout.strip().splitlines()[-1])
    except (ValueError, IndexError):
        return {"estado": "erro", "dono": 0, "texto": "", "saida": r.returncode}
    s["texto"] = bytes.fromhex(s.pop("hex", "")).decode("utf-8", "replace")
    return s


class Dono:
    """O processo `--dono`, vivo durante o caso, com o sentinela nas duas seleções."""

    def __init__(self, texto):
        self.janela = None
        self.p = subprocess.Popen([sys.executable, "-I", ESTE, "--dono", texto], env=dict(os.environ, DISPLAY=TELA),
                                  stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                  text=True, bufsize=1)
        linha = self.linha(10)
        if linha.startswith("JANELA ") and linha.endswith(" ok"):
            self.janela = int(linha.split()[1])

    def linha(self, segundos):
        prontos, _, _ = select.select([self.p.stdout], [], [], segundos)
        return self.p.stdout.readline().strip() if prontos else ""

    def retomar(self):
        if self.janela is None or self.p.poll() is not None:
            return False
        self.p.stdin.write("retomar\n")
        self.p.stdin.flush()
        return self.linha(5) == "RETOMOU ok"

    def fechar(self):
        try:
            if self.p.poll() is None:
                self.p.stdin.write("sair\n")
                self.p.stdin.flush()
                self.p.wait(3)
        except (OSError, subprocess.TimeoutExpired):
            self.p.kill()


def classe_do_dono(s, dono):
    if not s.get("dono"):
        return "nenhum"
    return "dono-sentinela" if s["dono"] == dono.janela else "outro"


def com_sentinela(dono, sentinela):
    """As duas seleções com o sentinela e o dono certo (o auto-teste e a retomada)."""
    leituras = {q: ler_selecao(q) for q in ("clipboard", "primary")}
    certo = all(s["estado"] == "ok" and s["texto"] == sentinela and s["dono"] == dono.janela
                for s in leituras.values())
    return certo, leituras


def ponteiro_dentro(rr, r):
    s = subprocess.run(["xdotool", "getmouselocation", "--shell"], env=dict(os.environ, DISPLAY=TELA),
                       capture_output=True, text=True)
    v = dict(x.split("=", 1) for x in s.stdout.split() if "=" in x)
    try:
        px, py = int(v["X"]), int(v["Y"])
    except (KeyError, ValueError):
        return False
    x, y, w, h = r
    ax, ay = rr.ponto(x, y)
    bx, by = rr.ponto(x + w, y + h)
    return ax <= px <= bx and ay <= py <= by


GESTOS = ("clique", "duplo", "triplo", "arrasto", "arrasto+ctrl_c", "ctrl_a+ctrl_c", "direito+esc")


def fazer_gesto(rr, nome, r):
    """Faz o gesto sobre o retângulo do código; devolve se o ponteiro esteve dentro dele em cada passo (AK-3)."""
    x, y, w, h = r
    cx, cy = x + w / 2, y + h / 2

    def mover(lx, ly):
        px, py = rr.ponto(lx, ly)
        base.xdo("mousemove", str(px), str(py))
        time.sleep(0.15)
        return ponteiro_dentro(rr, r)

    if nome.startswith("arrasto"):
        certo = mover(x + 3, cy)
        base.xdo("mousedown", "1")
        for i in range(1, 7):
            certo = mover(x + 3 + (w - 6) * i / 6, cy) and certo
        base.xdo("mouseup", "1")
        if nome.endswith("ctrl_c"):
            time.sleep(0.2)
            base.xdo("key", "ctrl+c")
    else:
        certo = mover(cx, cy)
        if nome == "clique":
            base.xdo("click", "1")
        elif nome == "duplo":
            base.xdo("click", "--repeat", "2", "--delay", "80", "1")
        elif nome == "triplo":
            base.xdo("click", "--repeat", "3", "--delay", "80", "1")
        elif nome == "ctrl_a+ctrl_c":
            base.xdo("key", "ctrl+a")
            time.sleep(0.2)
            base.xdo("key", "ctrl+c")
        elif nome == "direito+esc":
            base.xdo("click", "3")
            time.sleep(0.4)
            base.xdo("key", "Escape")
    time.sleep(0.6)
    return certo


def condicoes(rr):
    """(Rustinho vivo com a janelinha do código e o "Anotei", retângulo do código, textos)."""
    if rr.p.poll() is not None:
        return False, None, []
    t = rr.textos()
    r = u.geos(t).get(NOME_DO_CODIGO)
    return r is not None and bool(igual(t, "Anotei")), r, t


def controle_do_campo(rr):
    """Controle (b), AL-2: duplo clique a 16 px do início do texto do campo "Nome da loja" (o início: a borda do
    TOQUE:campo + 12, ou depois do botão de colar + 6, como o `leftPadding` do `Campo.qml`); a PRIMARY tem de ter um
    pedaço não vazio de "Loja do Código". Depois Ctrl+A e Ctrl+C: a CLIPBOARD tem de ser "Loja do Código"."""
    t = rr.textos()
    alvo = base.simples(LOJA_DO_CONTROLE)
    campos = [c for c in toques(t) if c["tipo"] == "campo" and base.simples(c["nome"]) == alvo]
    if not campos:
        return False, "o campo com o nome da loja não apareceu no TOQUE:"
    x, y, w, h = campos[0]["rect"]
    colar = [c for c in toques(t) if c["tipo"] != "campo" and dentro(c["rect"][0] + c["rect"][2] / 2,
                                                                       c["rect"][1] + c["rect"][3] / 2, (x, y, w, h))
             and c["rect"][0] + c["rect"][2] / 2 < x + w / 2]
    inicio = max([x + 12] + [c["rect"][0] + c["rect"][2] + 6 for c in colar])
    px, py = rr.ponto(inicio + 16, y + h / 2)
    base.xdo("mousemove", str(px), str(py), "click", "--repeat", "2", "--delay", "80", "1")
    time.sleep(0.6)
    p = ler_selecao("primary")
    base.xdo("key", "ctrl+a")
    time.sleep(0.3)
    base.xdo("key", "ctrl+c")
    time.sleep(0.6)
    c = ler_selecao("clipboard")
    pedaco = p["estado"] == "ok" and p["texto"] != "" and p["texto"] in LOJA_DO_CONTROLE
    inteiro = c["estado"] == "ok" and c["texto"] == LOJA_DO_CONTROLE
    print(f"MEDIDA I-1: PRIMARY depois do duplo clique no campo: estado {p['estado']}, {len(p['texto'])} "
          f"caracteres, pedaço de “{LOJA_DO_CONTROLE}” {pedaco}; com o botão de colar {bool(colar)}", flush=True)
    print(f"MEDIDA I-1: CLIPBOARD depois de Ctrl+A e Ctrl+C no campo: estado {c['estado']}, {len(c['texto'])} "
          f"caracteres, igual ao campo {inteiro}", flush=True)
    return pedaco and inteiro, f"PRIMARY com um pedaço {pedaco}; CLIPBOARD com o campo inteiro {inteiro}"


def medir_codigo(t, r, rotulo, minimo):
    """R4 num tamanho: (certo, detalhe)."""
    corte = [tx[len("TESTE_CODIGO_CORTADO:"):] for _, _, tx in t if tx.startswith("TESTE_CODIGO_CORTADO:")]
    rets = [v for v in u.rets(t) if MASCARA.match(v[6]) and dentro(v[0] + v[2] / 2, v[1] + v[3] / 2, r)]
    print(f"MEDIDA I-3/I-4 ({rotulo}): TESTE_CODIGO_CORTADO {corte[0] if corte else 'ausente'}; RET do código "
          + (f"largura {rets[0][2]:.1f}, do texto {rets[0][4]:.1f}, altura {rets[0][3]:.1f}, do texto {rets[0][5]:.1f}"
             if rets else "ausente"), flush=True)
    if not corte:
        return False, f"{rotulo}: sem a linha TESTE_CODIGO_CORTADO"
    try:
        cortado, tamanho, linhas = corte[0].split("|")
        tamanho, linhas = float(tamanho), int(linhas)
    except ValueError:
        return False, f"{rotulo}: TESTE_CODIGO_CORTADO fora do formato ({forma(corte[0])})"
    max_linhas = 2 if os.environ.get("RUSTINHO_T024C_DUAS_LINHAS") == "1" else 1
    problemas = []
    if cortado != "0":
        problemas.append("cortado")
    if tamanho < minimo:
        problemas.append(f"letra {tamanho:g} < {minimo}")
    if not 1 <= linhas <= max_linhas:
        problemas.append(f"{linhas} linhas")
    if not rets:
        problemas.append("sem o RET: da máscara")
    else:
        _, _, w, h, cw, ch, _ = rets[0]
        if cw > w + 0.5 or ch > h + 0.5:
            problemas.append(f"o texto ({cw:.1f} × {ch:.1f}) passa do item ({w:.1f} × {h:.1f})")
    return not problemas, f"{rotulo}: " + (", ".join(problemas) if problemas else "inteiro")


def caso_rcop(fotos, logs):
    sentinela = "SENTINELA-T024C-" + secrets.token_hex(6)
    dono = Dono(sentinela)
    loja = tempfile.mkdtemp(prefix="rustinho-t024c-codigo-")
    rr = None
    inconclusivos, vazamentos, copiado = [], [], False
    try:
        # (a) auto-teste do leitor.
        if dono.janela is None:
            inconclusivos.append("python-xlib ausente ou o dono não tomou as seleções")
            autoteste = False
        else:
            autoteste, leituras = com_sentinela(dono, sentinela)
            s = leituras["clipboard"]
            print(f"MEDIDA I-6: python-xlib {s.get('xlib', '?')} no Python {s.get('python', '?')}; auto-teste do "
                  f"leitor {autoteste}", flush=True)
            if not autoteste:
                inconclusivos.append("o auto-teste do leitor falhou (" + ", ".join(
                    f"{q}: {v['estado']}, igual ao sentinela {v['texto'] == sentinela}" for q, v in leituras.items())
                                     + ")")

        rr = u.Rustinho(loja, "TelaInicio", {}, fotos, "t024c_codigo")
        logs.append(rr.saida)
        d.esperar(rr, lambda x: d.tem_texto(x, "Nome da loja"), 30)
        for rotulo, valor in (("Nome da loja", LOJA_DO_CONTROLE), ("Seu nome", "Ana"), ("Senha", "12345678"),
                              ("Repita a senha", "12345678")):
            if not d.clicar_abaixo(rr, rotulo):
                raise RuntimeError(f"Não foi possível alcançar o campo {rotulo} ao criar a loja")
            d.digitar(valor)

        # (b) controle com o campo de verdade.
        controle, detalhe_controle = controle_do_campo(rr)
        if not controle:
            inconclusivos.append("o controle com o campo falhou (" + detalhe_controle + ")")

        d.trazer_a_vista(rr, "Começar")
        rr.clicar("Começar")
        d.esperar(rr, lambda x: d.tem_texto(x, "Código de recuperação") and NOME_DO_CODIGO in u.geos(x), 40)
        rr.redimensionar(1920, 1080)
        time.sleep(1.0)
        certo, r, t = condicoes(rr)
        if not certo:
            for codigo, nome in (("R1", "o despejo não mostra o código"), ("R2", "sem botão de copiar"),
                                 ("R3", "as seleções não recebem o código"), ("R4", "o código não é cortado")):
                conferir(codigo, nome, REPROVA, "a janelinha do código não apareceu (ou sem o “Anotei”)")
            return

        despejos = [t]  # T022: todos os despejos, para o código exato lido no QR (R1 endurecido).
        qr = u.geos(t).get(NOME_DO_QR)

        # T-20 (parte 1), em 1920 × 1080: o QR existe, com ~176 px, e o zbarimg o lê (foto crua só no temporário).
        lido, estado_qr = "", "sem o QR na tela"
        if qr is not None:
            estado_qr, lido = ler_qr(rr, qr)
        t20 = []
        # Revisão 32, achado 3 (S-16, D18, contrato §9 "Embaixo"): a legenda do QR, exata e abaixo do código.
        legenda = igual(t, LEGENDA_DO_QR)
        codigo_geo = u.geos(t).get(NOME_DO_CODIGO)
        if not legenda:
            t20.append(("reprova", "sem a legenda do QR (S-16) na janelinha em 1920 × 1080"))
        elif codigo_geo is not None and not all(y >= codigo_geo[1] + codigo_geo[3] - 1 for _, y, _ in legenda):
            t20.append(("reprova", "a legenda do QR (S-16) não está abaixo do código"))
        if qr is None:
            t20.append(("reprova", "sem o QR (qrDoCodigoDeRecuperacao) na janelinha em 1920 × 1080"))
        else:
            if abs(qr[2] - 176) > 2 or abs(qr[3] - 176) > 2:
                t20.append(("reprova", f"QR com {qr[2]:g} × {qr[3]:g} px em 1920 × 1080 (esperado ~176)"))
            if estado_qr == "ok" and not FORMA_DO_LIDO.match(lido):
                t20.append(("reprova", f"o lido no QR não tem a forma do código (forma {forma(lido)})"))
            elif estado_qr in ("sem_zbarimg", "sem_pillow"):
                t20.append(("inconclusivo", f"QR não lido: {estado_qr}"))
            elif estado_qr != "ok":
                t20.append(("reprova", f"QR não lido: {estado_qr}"))
        exato = normalizar(lido) if estado_qr == "ok" and FORMA_DO_LIDO.match(lido) else ""
        # T-20 (revisão 30, achado 3): o S-8 também pela imagem e no QML.
        t20 += s8_no_qml()
        # T-20 (revisão 30, achado 4): em 1920 × 1080 o QR à esquerda do código, na mesma faixa vertical, e os dois
        # dentro da área à vista da janelinha.
        vista = area_a_vista(t)
        if qr is not None:
            qx, qy, qw, qh = qr
            cx, cy, cw, ch = r
            if qx + qw > cx + 0.5:
                t20.append(("reprova", "1920 × 1080: o QR não fica à esquerda do código"))
            if not (qy - 0.5 <= cy + ch / 2 <= qy + qh + 0.5):
                t20.append(("reprova", "1920 × 1080: o QR e o código não ficam na mesma faixa vertical"))
            if vista is None:
                t20.append(("reprova", "1920 × 1080: sem o RET: do código (a área à vista)"))
            elif not (contido(qr, vista, 0.5) and contido(r, vista, 0.5)):
                t20.append(("reprova", "1920 × 1080: o QR ou o código passa da área à vista da janelinha"))
        print(f"MEDIDA T-20: QR {'presente' if qr else 'ausente'}"
              + (f" ({qr[2]:g} × {qr[3]:g} px)" if qr else "") + f"; leitura {estado_qr}; forma do lido "
              f"{forma(lido) if lido else '-'}", flush=True)

        # R1: o despejo.
        achados = sum(trechos_de_codigo(tx) for _, _, tx in t)
        no_codigo = [tx for x, y, tx in so_textos(t) if dentro(x, y, r)]
        mascara = any(MASCARA.match(tx) for tx in no_codigo)
        conferir("R1", "o despejo não mostra o código (só a máscara de 5 grupos de 4)",
                 OK if achados == 0 and mascara else REPROVA,
                 f"{achados} token(s) com a forma do código no despejo; máscara {mascara}; formas no retângulo do "
                 f"código: {[forma(tx) for tx in no_codigo][:3]}")

        # R2 (parte 1): nenhum controle dentro do retângulo do código.
        dentro_do_codigo = [c for c in toques(t) if contido(c["rect"], r)]
        # T025 (M-59): um botão "Copiar" em qualquer lugar da janelinha também reprova, não só colado ao código.
        # Os únicos "Copiar" da base são os botões internos dos campos (tipo "mousearea", BotaoInterno), atrás dela.
        com_copiar = [c for c in toques(t) if "copi" in base.simples(c["nome"])
                      and (contido(c["rect"], r, 40) or c["tipo"] == "botao")]

        # R4 em 1920 × 1080.
        r4_grande, detalhe_grande = medir_codigo(t, r, "1920 × 1080", 28)
        if r4_grande:  # AN-6: com o R4 reprovado o texto pode passar do bloco preto; aí, nenhuma foto.
            # T022: o QR também coberto.
            t20 += foto_do_codigo(rr, "-1-codigo-1920", [("do código", r), ("do QR", qr)], "foto de 1920 × 1080")
        else:
            t20.append(("inconclusivo", "1920 × 1080: sem a foto coberta (o R4 reprovou)"))

        # R3: (c) o sentinela retomado, (d) o gesto, (e) a leitura, um gesto por vez.
        if dono.janela is not None:
            for gesto in GESTOS:
                certo, r, _ = condicoes(rr)
                if not certo:
                    inconclusivos.append(f"{gesto}: a janelinha não estava na tela antes")
                    break
                retomou = dono.retomar()
                limpo, _ = com_sentinela(dono, sentinela) if retomou else (False, None)
                if not limpo:
                    inconclusivos.append(f"{gesto}: o sentinela não voltou às seleções")
                    continue
                ponteiro = fazer_gesto(rr, gesto, r)
                leituras = {q: ler_selecao(q) for q in ("clipboard", "primary")}
                depois, _, t2 = condicoes(rr)
                copiado = copiado or bool(achar(t2, "Copiado"))
                for q, s in leituras.items():
                    igual_sentinela = s["texto"] == sentinela
                    print(f"MEDIDA I-2: {gesto}, {q}: estado {s['estado']}, dono {classe_do_dono(s, dono)}, "
                          f"{len(s['texto'])} caracteres, igual ao sentinela {igual_sentinela}, forma do código "
                          f"{trechos_de_codigo(s['texto']) > 0}", flush=True)
                    if s["estado"] not in ("ok", "vazio"):
                        inconclusivos.append(f"{gesto}, {q}: leitura {s['estado']}")
                    elif s["texto"] not in ("", sentinela):
                        vazamentos.append(f"{gesto} → {q} ({len(s['texto'])} caracteres, dono "
                                          f"{classe_do_dono(s, dono)})")
                if not ponteiro or not depois:
                    inconclusivos.append(f"{gesto}: ponteiro dentro do código {ponteiro}; janelinha depois {depois}")
        if vazamentos:
            conferir("R3", "as seleções CLIPBOARD e PRIMARY não recebem o código", REPROVA,
                     "; ".join(vazamentos))
        elif inconclusivos:
            conferir("R3", "as seleções CLIPBOARD e PRIMARY não recebem o código", INCONCLUSIVO,
                     "; ".join(inconclusivos[:6]))
        else:
            conferir("R3", "as seleções CLIPBOARD e PRIMARY não recebem o código", OK,
                     f"{len(GESTOS)} gestos; as duas seleções ficaram com o sentinela ou vazias")

        conferir("R2", "sem botão de copiar no código, e nenhum “Copiado”",
                 OK if not dentro_do_codigo and not com_copiar and not copiado else REPROVA,
                 f"{len(dentro_do_codigo)} controle(s) dentro do código "
                 f"({sorted({c['tipo'] for c in dentro_do_codigo})}); “Copiar” {len(com_copiar)}; “Copiado” {copiado}")

        # R4 em 340 × 480 (o mínimo da janela), com o "Anotei" inteiro e fora do código.
        rr.redimensionar(340, 480)
        time.sleep(1.2)
        certo, r_pequeno, t = condicoes(rr)
        despejos.append(t)
        qr_pequeno = u.geos(t).get(NOME_DO_QR)
        # T-20 (parte 2), em 340 × 480: o QR em cima do código, com ~140 px.
        if not certo or r_pequeno is None:
            t20.append(("reprova", "340 × 480: a janelinha do código saiu da tela"))
        elif qr_pequeno is None:
            t20.append(("reprova", "340 × 480: sem o QR"))
        else:
            qx, qy, qw, qh = qr_pequeno
            cx, cy, cw, ch = r_pequeno
            if abs(qw - 140) > 2 or abs(qh - 140) > 2:
                t20.append(("reprova", f"340 × 480: QR com {qw:g} × {qh:g} px (esperado ~140)"))
            if qy + qh > cy + 0.5:
                t20.append(("reprova", f"340 × 480: o QR (até y={qy + qh:g}) não fica em cima do código (y={cy:g})"))
            if qx + qw <= cx or cx + cw <= qx:
                t20.append(("reprova", "340 × 480: o QR não fica em cima do código (sem sobreposição na horizontal)"))
            # Revisão 30, achado 4: os dois inteiros dentro da área à vista (a rolagem) e da janela.
            vista = area_a_vista(t)
            _, _, jw, jh = tema.janela_do_rustinho()
            if vista is None:
                t20.append(("reprova", "340 × 480: sem o RET: do código (a área à vista)"))
            elif not (contido(qr_pequeno, vista, 0.5) and contido(r_pequeno, vista, 0.5)):
                t20.append(("reprova", "340 × 480: o QR ou o código não fica inteiro na área à vista (precisa rolar)"))
            if not (contido(qr_pequeno, (0, 0, jw, jh), 0.5) and contido(r_pequeno, (0, 0, jw, jh), 0.5)):
                t20.append(("reprova", "340 × 480: o QR ou o código passa da janela"))
            # O QR de 140 px também é lido, e é o mesmo de 1920 × 1080.
            estado_p, lido_p = ler_qr(rr, qr_pequeno)
            if estado_p == "ok":
                if not FORMA_DO_LIDO.match(lido_p):
                    t20.append(("reprova", f"340 × 480: o lido no QR não tem a forma do código ({forma(lido_p)})"))
                elif exato and normalizar(lido_p) != exato:
                    t20.append(("reprova", "340 × 480: o lido no QR não é o mesmo de 1920 × 1080"))
            elif estado_p in ("sem_zbarimg", "sem_pillow"):
                t20.append(("inconclusivo", f"340 × 480: QR não lido: {estado_p}"))
            else:
                t20.append(("reprova", f"340 × 480: QR não lido: {estado_p}"))
            lido_p = ""
            print(f"MEDIDA T-20: 340 × 480: QR {qw:g} × {qh:g} px em y={qy:g}; código em y={cy:g}; leitura {estado_p}",
                  flush=True)
        if certo:
            r4_pequeno, detalhe_pequeno = medir_codigo(t, r_pequeno, "340 × 480", 16)
            _, _, jw, jh = tema.janela_do_rustinho()
            anotei = [c for c in toques(t) if base.simples(c["nome"]) == "anotei"]
            cabe = bool(anotei) and contido(anotei[0]["rect"], (0, 0, jw, jh), 0.5)
            rets = [v for v in u.rets(t) if MASCARA.match(v[6])]
            if anotei and rets:
                ax, ay, aw, ah = anotei[0]["rect"]
                bx, by, bw, bh = rets[0][:4]
                cabe = cabe and (ax + aw <= bx or bx + bw <= ax or ay + ah <= by or by + bh <= ay)
            detalhe_pequeno += f"; “Anotei” inteiro e fora do código {cabe}"
            r4_pequeno = r4_pequeno and cabe
            if r4_pequeno:  # AN-6
                t20 += foto_do_codigo(rr, "-2-codigo-340", [("do código", r_pequeno), ("do QR", qr_pequeno)],
                                      "foto de 340 × 480")
            else:
                t20.append(("inconclusivo", "340 × 480: sem a foto coberta (o R4 reprovou)"))
        else:
            r4_pequeno, detalhe_pequeno = False, "340 × 480: a janelinha do código saiu da tela"
        # T-27 (T039 parecer 2, M5): nos tamanhos de borda do "estreito" e do "baixo", o código inteiro à vista, o
        # "Anotei" ativo e fora dele; e nunca o "Anotei" ativo com o código fora da vista. A folga entre o fim do
        # código e o "Anotei" vai à medida (no 340 × 480 era de ~4 px antes da nota curta).
        t27 = []
        for lw, lh in ((340, 480), (640, 480), (800, 520), (1280, 540), (1100, 559), (759, 760)):
            rr.redimensionar(lw, lh)
            time.sleep(1.2)
            certo_t, r_t, t = condicoes(rr)
            despejos.append(t)
            rotulo = f"{lw} × {lh}"
            anotei = [c for c in toques(t) if base.simples(c["nome"]) == "anotei"]
            vista = area_a_vista(t)
            if not certo_t or r_t is None or not anotei:
                t27.append(f"{rotulo}: a janelinha, o código ou o “Anotei” não estão na tela")
                continue
            _, _, jw, jh = tema.janela_do_rustinho()
            inteiro = vista is not None and contido(r_t, vista, 0.5) and contido(r_t, (0, 0, jw, jh), 0.5)
            ax, ay, aw, ah = anotei[0]["rect"]
            folga = ay - (r_t[1] + r_t[3])
            nota = d.tem_texto(t, "Role para ver o código inteiro")
            print(f"MEDIDA T-27: {rotulo}: código inteiro à vista {inteiro}; “Anotei” ativo {anotei[0]['ativo']}; "
                  f"folga até o “Anotei” {folga:.1f} px; nota de rolar {nota}", flush=True)
            if anotei[0]["ativo"] and not inteiro:
                t27.append(f"{rotulo}: o “Anotei” ativo com o código fora da vista")
            if not inteiro:
                t27.append(f"{rotulo}: o código não fica inteiro à vista")
            if not anotei[0]["ativo"]:
                t27.append(f"{rotulo}: o “Anotei” inativo")
            if nota == inteiro:
                t27.append(f"{rotulo}: a nota de rolar {'aparece' if nota else 'falta'}")
            if folga < 0.5 and not (ax >= r_t[0] + r_t[2] or r_t[0] >= ax + aw):
                t27.append(f"{rotulo}: o “Anotei” encosta no código (folga {folga:.1f} px)")
        conferir("T-27", "em 6 tamanhos de borda, o código inteiro à vista e o “Anotei” ativo só assim",
                 REPROVA if t27 else OK, "; ".join(t27) if t27 else "os 6 tamanhos certos (folgas na MEDIDA T-27)")
        rr.redimensionar(1920, 1080)
        time.sleep(0.8)
        d.clicar_ultimo(rr, "Anotei")
        time.sleep(0.8)
        # T-26 (M-67): depois do "Anotei", nada do código nem do QR no despejo, e a janela não guarda mais nada.
        t = rr.textos() if rr.p.poll() is None else []
        despejos.append(t)
        sobras = []
        if not t:
            sobras.append("sem despejo depois do “Anotei”")
        g = u.geos(t)
        for nome in (NOME_DO_CODIGO, NOME_DO_QR):
            if nome in g:
                sobras.append(f"{nome} ainda na tela")
        if any(MASCARA.match(tx) for _, _, tx in so_textos(t)):
            sobras.append("a máscara do código ainda na tela")
        if sum(trechos_de_codigo(tx) for _, _, tx in t) or any(tem_exato(tx, exato) for _, _, tx in t):
            sobras.append("o código no despejo")
        if vazamentos_do_qr(t):
            sobras.append(f"o QR no despejo {vazamentos_do_qr(t)}")
        if icones_do_qr(t):
            sobras.append("o QR como ícone/imagem no despejo")
        resto = guardado(t)
        if resto != (0, 0):
            sobras.append("a janela ainda guarda " + (f"{resto[0]} caractere(s) do código e {resto[1]} linha(s) da "
                                                     f"matriz" if resto else "algo (sem TESTE_CODIGO_GUARDADO:)"))
        conferir("T-26", "depois do “Anotei”, o despejo não tem o código nem a matriz",
                 REPROVA if sobras else OK, "; ".join(sobras) if sobras else "nada do código nem do QR")
        rr.fechar()
        lacos = lacos_e_erros(rr.saida)
        sem_lacos = not lacos.get("Binding loop") and not lacos.get("polish loop")
        conferir("R4", "o código não é cortado, com letra grande, nos dois tamanhos",
                 OK if r4_grande and r4_pequeno and sem_lacos else REPROVA,
                 f"{detalhe_grande}; {detalhe_pequeno}; laços no registro {lacos}")
        rr = None

        # T-20 (parte 3): nenhum despejo tem "data:", módulo do QR ou a matriz em texto; e o R1 endurecido com o lido.
        fugas = {}
        for tt in despejos:
            for k, v in vazamentos_do_qr(tt).items():
                fugas[k] = fugas.get(k, 0) + v
        if fugas:
            t20.append(("reprova", f"o despejo mostra o QR: {fugas}"))
        icones = sum(icones_do_qr(tt) for tt in despejos)
        if icones:
            t20.append(("reprova", f"S-8: {icones} linha(s) ICONE: do QR (uma imagem com source)"))
        exatos = sum(1 for tt in despejos for _, _, tx in tt if tem_exato(tx, exato))
        if exato:
            conferir("R1e", "o código exato lido no QR não aparece em nenhum despejo",
                     OK if exatos == 0 else REPROVA,
                     f"{exatos} linha(s) com o código exato em {len(despejos)} despejo(s)")
        else:
            conferir("R1e", "o código exato lido no QR não aparece em nenhum despejo", INCONCLUSIVO,
                     "sem o código lido no QR (veja o T-20)")
        reprovas = [m for e, m in t20 if e == "reprova"]
        inconcl = [m for e, m in t20 if e == "inconclusivo"]
        conferir("T-20", "o QR tem o mesmo código, sem Image nem “data:”, coberto nas fotos, no lugar certo",
                 REPROVA if reprovas else INCONCLUSIVO if inconcl else OK,
                 "; ".join(reprovas + inconcl) if t20 else "lido pelo zbarimg com a forma do código; 176 px à "
                 "esquerda do código; 140 px em cima dele em 340 × 480, lido igual; os dois à vista; fotos sem QR "
                 "legível e com o QR preto; despejo e QML sem imagem")

        # R5: o registro da rodada e o da loja.
        caminhos = [logs[-1]]
        for raiz, _, nomes in os.walk(os.path.join(loja, "registro")):
            caminhos += [os.path.join(raiz, n) for n in nomes]
        contagem, exatos_reg, matriz_reg = {}, {}, {}
        for caminho in caminhos:
            n = e = m = 0
            with open(caminho, encoding="utf-8", errors="replace") as f:
                for linha in f:
                    n += trechos_de_codigo(linha)
                    e += tem_exato(linha, exato)  # T022: o código exato lido no QR (vazio sem a leitura)
                    m += bool(MATRIZ_EM_TEXTO.search(linha))
            contagem[os.path.basename(caminho)] = n
            if e:
                exatos_reg[os.path.basename(caminho)] = e
            if m:
                matriz_reg[os.path.basename(caminho)] = m
        conferir("R5", "o registro da rodada e o da loja não têm o código (nem o exato lido no QR, nem a matriz)",
                 OK if not any(contagem.values()) and not exatos_reg and not matriz_reg else REPROVA,
                 f"tokens com a forma do código por arquivo: {contagem}; o código exato: {exatos_reg or 0}"
                 f"{'' if exato else ' (sem a leitura do QR)'}; linhas com a matriz: {matriz_reg or 0}")
        exato = lido = ""  # o lido não sai daqui
    finally:
        dono.fechar()
        if rr is not None:
            rr.fechar()
        shutil.rmtree(loja, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import", "cargo"):
        if not shutil.which(p):
            print(f"INCONCLUSIVO: falta o programa {p}")
            sys.exit(2)
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t024c-")
    os.makedirs(fotos, exist_ok=True)
    casos = [c.strip() for c in os.environ.get("RUSTINHO_T024C_CASOS", "escp,rcop").split(",") if c.strip()]
    if not caso_l1():
        print("INCONCLUSIVO: o limpador não passou no L1; nada foi rodado")
        sys.exit(2)
    d.base.exigir_isolamento(TELA)  # T023 (parecer 115, B-1)
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    esperados = {"L1"}
    try:
        if xvfb.poll() is not None:
            print(f"INCONCLUSIVO: o Xvfb não abriu na tela {TELA}")
            sys.exit(2)
        if "escp" in casos:
            esperados |= {"E1", "E2", "E3"}
            logs = []
            try:
                caso_escp(fotos, logs)
            except Exception as e:  # noqa: BLE001  (a falha conta e o roteiro segue)
                conferir("X0", "o caso ESCP chegou ao fim", REPROVA, f"{type(e).__name__}: {e}")
            erros = {}
            for caminho in logs:
                for k, v in lacos_e_erros(caminho, ("Rustinho: escolher peça sem id",)).items():
                    erros[k] = erros.get(k, 0) + v
            conferir("E3", f"zero erros de script, laços e “escolher peça sem id” em {len(logs)} registro(s)",
                     OK if logs and not erros else REPROVA, f"{erros}")
        if "rcop" in casos:
            esperados |= {"R1", "R2", "R3", "R4", "R5", "R1e", "T-20", "T-26", "T-27"}
            try:
                caso_rcop(fotos, [])
            except Exception as e:  # noqa: BLE001
                conferir("X1", "o caso RCOP chegou ao fim", REPROVA, f"{type(e).__name__}: {e}")
    finally:
        xvfb.terminate()
        xvfb.wait()
        xvfb_log.close()
        arquivos, trechos = limpar_pasta(fotos)
        print(f"MEDIDA limpador: {trechos} trecho(s) com a forma do código trocados em {arquivos} arquivo(s)")

    for codigo in sorted(esperados - set(resultados)):
        conferir(codigo, "a conferência rodou", REPROVA, "não chegou a ser feita")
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
