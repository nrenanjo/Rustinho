#!/usr/bin/env python3
"""016, item 5 (DONO-4; T060): o título da tela à direita da seta de voltar, na mesma faixa. Só no computador; no
celular não há seta e o título fica como sempre.

  T-60  Em 1366×768, 1024×600 e 800×520, em cada tela com seta (as do Cabecalho, TelaVender e TelaJuntar) e
        na janelinha de pergunta da RESERVA (Dialogo, aberta pelo "Descartar alterações?" da ficha da peça): título.x >
        seta.x + seta.largura, e o centro da 1ª linha do título (linha TITULO: do despejo) a ±4 px do centro da seta.
  T-61  Nos 3 tamanhos: o título começa à direita da seta (nenhuma linha por baixo dela), título.y ≥ 0 e o título
        nunca cortado com "…" (truncated falso).
  T-62  A seta fica a ±1 px do lugar gravado (app/testes/dados/seta_referencia_016.json; 48 px nas telas e
        40 px no acesso), tela por
        tela e tamanho por tamanho. Com --gravar-referencia, o roteiro grava esse arquivo (só no código de antes).
        Na janelinha da reserva (centrada, fica mais baixa com o título ao lado da seta): o mesmo x, nunca mais alta que antes e
        a seta no canto de cima dela (D-T062-centro).
  T-63  Na janela larga (≥ 760), o olho ("Mostrar valores") fica na faixa da seta, à direita do título (no Caixa a 800, na linha das ações embaixo); o toque no olho
        alterna para "Esconder valores" (016 T080: o olho é só ícone; o despejo dá o nome). Os botões do topo (GEO:acoesDoTopo): em 1366 × 768, na faixa da seta, à direita do
        título; em todo tamanho, o título só quebra linha com os botões já embaixo, e embaixo eles não cobrem o
        título. O halo da busca atrás do título é o z do Cabecalho (estático, T-65).
        Nome longo (RUSTINHO_TITULO_TELAS=T63L; t062g, 14/12): a ficha de uma peça de nome comprido, de 1366 a 800
        px (janela larga, não fina): o título só quebra com os botões embaixo, e em 800 o nome não cabe ao
        lado deles, que descem pela conta da largura do título (a sabotagem M-99h, a conta 4 vezes mais curta,
        passava em todas as telas acima: nelas o título curto e os botões cabem lado a lado de 800 px para cima).
  T-65  Estático: TelaVender, TelaJuntar e a espera do aperto (Main.qml) usam o TopoComSeta; nenhum Painel com seta
        repete o título no conteúdo. Saldos, quantidade de parcelas e confirmação do recebimento são dados da operação.

  T-67  Na mesma pergunta, no vão que parte a tela (0.9.20, dono em 29 e 30/12), nos 3 tamanhos: a janelinha inteira no vão,
        a seta no canto de cima dele, à esquerda, e o título inteiro, branco sobre o preto, na altura da seta.
        A janelinha no meio da janela, com a seta ao lado do título (T-60 a T-62), só existe na RESERVA: esses casos dela
        rodam com o programa em --sem-abismo.

    RUSTINHO_TELA=:88 python3 app/testes/telas_titulo_seta.py [pasta das fotos] [--gravar-referencia]
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
import telas_d09 as d09  # noqa: E402
import telas_navegacao_casos as nav  # noqa: E402
from telas_navegacao_casos import PROGRAMA, TELA, Placar, montar_loja, xdo  # noqa: E402
import tela_virtual  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
REFERENCIA = os.path.join(AQUI, "dados", "seta_referencia_016.json")
# celular fora do escopo: dono, 30/12/2026
TAMANHOS = [(1366, 768), (1024, 600), (800, 520)]
# As telas com o Cabecalho que abrem sozinhas (a TelaVenda e a TelaCompra precisam de uma escolhida; usam o mesmo
# Cabecalho), mais as duas de topo próprio.
TELAS = ["TelaPecas", "TelaEstoque", "TelaPessoas", "TelaCompras", "TelaOrcamentos", "TelaOrdens", "TelaTrocas",
         "TelaFinanceiro", "TelaEtiquetas", "TelaConfiguracoes", "TelaFiscal", "TelaUsuarios", "TelaPainel",
         "TelaReceber", "TelaCaixa", "TelaPeca", "TelaPessoa", "TelaOrdem", "TelaDevolucao", "TelaVender",
         "TelaJuntar"]
OLHO = ("Mostrar valores", "Esconder valores")  # os nomes do Olho.qml (016 T080: só o ícone; o despejo dá o nome)


def _com_olho():
    """T061, condição 4 da reconferência: as telas que mostram o olho (o Cabecalho com `sensivel: true`, e a TelaVender,
    que tem o dela), lidas do código; nelas, o olho que some é falha, e não um retorno calado."""
    pasta = os.path.join(AQUI, "..", "qml")
    com = {"TelaVender"}
    for n in TELAS:
        caminho = os.path.join(pasta, n + ".qml")
        if os.path.exists(caminho) and re.search(r"^\s*sensivel:\s*true\b", open(caminho, encoding="utf-8").read(),
                                                 re.M):
            com.add(n)
    return com


COM_OLHO = _com_olho()
GRAVAR = "--gravar-referencia" in sys.argv
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]


def esperar(condicao, segundos=15):
    fim = time.time() + segundos
    while time.time() < fim:
        v = condicao()
        if v:
            return v
        time.sleep(0.3)
    return None


def geos(t, nome):
    return [tuple(int(v) for v in tx.rsplit(":", 1)[1].split(",")) for _, _, tx in t if tx.startswith(f"GEO:{nome}:")]


def titulos(t):
    """[(x, y, w, h, meio da 1ª linha, linhas, cortado, texto)] das linhas TITULO:."""
    saida = []
    for _, _, tx in t:
        if tx.startswith("TITULO:"):
            caixa, meio, linhas, cortado, texto = tx[len("TITULO:"):].split("|", 4)
            x, y, w, h = (int(v) for v in caixa.split(","))
            saida.append((x, y, w, h, int(meio), int(linhas), cortado == "1", texto))
    return saida


def dentro(caixa, x, y):
    cx, cy, cw, ch = caixa
    return cx <= x <= cx + cw and cy <= y <= cy + ch


def redimensionar(r, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    xdo("mousemove", str(largura // 2), str(altura // 2))
    time.sleep(1.5)


def par_seta_titulo(t, janelinha=False):
    """A seta e o título do topo (o da janelinha aberta, se janelinha)."""
    setas = geos(t, "setaDeRetorno")
    tits = titulos(t)
    if janelinha:
        fundo = geos(t, "fundoDaJanelinha")
        if not fundo:
            return None, None
        f = fundo[-1]
        setas = [s for s in setas if dentro(f, s[0] + s[2] / 2, s[1] + s[3] / 2)]
        tits = [x for x in tits if dentro(f, x[0] + x[2] / 2, x[1] + x[3] / 2)]
    return (min(setas, key=lambda s: s[1]) if setas else None), (tits[0] if tits else None)


def medir(placar, rotulo, t, foto, referencia, chave, janelinha=False):
    ok = placar.ok
    seta, tit = par_seta_titulo(t, janelinha)
    # T-62: a posição da seta antes da mudança é gravada mesmo sem o título no despejo (no código de antes, o
    # título não tem o nome "tituloDoTopo").
    if GRAVAR and seta:
        referencia[chave] = list(seta)
        print(f"REF {chave} {','.join(map(str, seta))}", flush=True)
    if not ok(f"{rotulo}: a seta e o título do topo estão no despejo", seta and tit, f"{foto} seta={seta} título={tit}"):
        return
    sx, sy, sw, sh = seta
    x, y, w, h, meio, linhas, cortado, texto = tit
    centro_seta = sy + sh / 2
    # Revisão do Sonnet de 09/12 (achado 5): também AO LADO, e não longe (no máximo 30 px depois da seta).
    ok(f"T-60 {rotulo}: o título começa logo à direita da seta (título.x={x}; a seta termina em {sx + sw}; "
       f"até 30 px)", sx + sw < x <= sx + sw + 30, foto)
    ok(f"T-60 {rotulo}: a 1ª linha do título alinha com a seta (centro {meio} × seta {centro_seta:.0f}, ±4 px)",
       abs(meio - centro_seta) <= 4, foto)
    ok(f"T-61 {rotulo}: o título no alto da janela (y={y} ≥ 0) e sem \"…\" ({linhas} linha(s), \"{texto}\")",
       y >= 0 and not cortado and not texto.endswith("…"), foto)
    if GRAVAR:
        pass
    elif chave in referencia and janelinha:
        # T-62 nas janelinhas (decisoes.md, D-T062-centro, 09/12/2026): a janelinha fica no centro da janela; com o
        # título subindo para o lado da seta, ela fica mais baixa, e o centro a desce por inteiro. Por isso o
        # vertical não pode ser igual ao de antes. Vale: o mesmo x (±1), o mesmo tamanho, nunca mais alta que antes,
        # e a seta no canto de cima da janelinha. 024 T071: a largura foi de 480 a 590, e o x gravado foi refeito por ela.
        rx, ry, rw, rh = referencia[chave]
        f = geos(t, "fundoDaJanelinha")[-1]
        # Revisão do Sonnet de 09/12 (achado 5): a distância exata da borda de cima da janelinha, e não uma faixa de
        # 0 a 20. O Painel.qml põe o topo a 20 px (8 na janela estreita), e o TopoComSeta desce a seta pelo _ajuste
        # quando a meia linha do título passa do meio da seta.
        # A regra é a do Tema.estreito (largura < 760, ou altura < 560 com largura < 1100): a 800×520 é estreita.
        largura_janela, altura_janela = (int(v) for v in chave.rsplit("@", 1)[1].split("x")[:2])
        estreita = largura_janela < 760 or (altura_janela < 560 and largura_janela < 1100)
        base_seta = 8 if estreita else 20
        esperado = base_seta + max(0, (meio - y) - sh / 2)
        # 016 (bateria tel78a, 10/12): o "nunca mais alta que antes" supunha o mesmo texto; a frase M2 da T084
        # ("Anotar guarda nos Rascunhos...") alongou o "Descartar alterações?" e a janelinha cresceu, subindo pelo
        # centro. O que a D-T062-centro pede é a janelinha no centro da janela (±1): é isso que se confere.
        centrada = abs(f[1] - (altura_janela - f[3]) / 2) <= 1
        # D-T062-centro2 (decisoes.md, 10/12; revisão Sonnet do T084, item 9): o crescimento tem limite. A janelinha
        # cabe inteira na janela, e a seta sobe no máximo 60 px do lugar de antes (a janelinha cresce até ~120 px,
        # umas 4 linhas de texto); mais que isso é texto demais, não a frase M2.
        cabe = f[1] >= 0 and f[1] + f[3] <= altura_janela
        subida = ry - sy
        ok(f"T-62 {rotulo}: a seta no mesmo x de antes, a {esperado:.0f} px (±1) da borda de cima da janelinha, a "
           f"janelinha no centro e inteira na janela, e a seta no máximo 60 px acima de antes (subiu {subida} px; "
           f"agora {seta}, antes {referencia[chave]}, janelinha {f})",
           abs(sx - rx) <= 1 and centrada and cabe and subida <= 60 and abs(sy - f[1] - esperado) <= 1
           and (sw, sh) == (rw, rh), foto)
    elif chave in referencia:
        rx, ry, rw, rh = referencia[chave]
        ok(f"T-62 {rotulo}: a seta no mesmo lugar de antes (±1 px: agora {seta}, antes {referencia[chave]})",
           abs(sx - rx) <= 1 and abs(sy - ry) <= 1 and (sw, sh) == (rw, rh), foto)
    else:
        placar.nao_se_aplica(f"T-62 {rotulo}", "sem a posição gravada antes da mudança")
    return seta, tit


def olho(placar, nome, rotulo, r, t, seta, tit, foto):
    """T-63 na janela larga: o olho na faixa da seta, à direita do título; o toque alterna."""
    ok = placar.ok
    achado = [(x, y, tx) for x, y, tx in t if tx in OLHO]
    if not achado:
        if nome in COM_OLHO:
            ok(f"T-63 {rotulo}: o olho está à vista (a tela mostra valores sensíveis)", False, foto)
        else:
            placar.nao_se_aplica(f"T-63 {rotulo} (olho)", "a tela não tem o olho")
        return
    ox, oy, texto = achado[0]
    centro_seta = seta[1] + seta[3] / 2
    if rotulo == "TelaCaixa 800×520":
        acoes = geos(t, "acoesDoTopo")
        ok(f"T-63 {rotulo}: o olho abre a linha de ações abaixo do título, antes de Sangria",
           len(acoes) == 1 and dentro(acoes[0], ox, oy) and acoes[0][1] >= tit[1] + tit[3] - 1
           and ox > seta[0] + seta[2] and abs(oy - acoes[0][1] - acoes[0][3] / 2) <= 1
           and any(tx == "Sangria" and x > ox and abs(y - oy) <= 1 for x, y, tx in t), foto)
    else:
        ok(f"T-63 {rotulo}: o olho na faixa da seta (centro {oy} × {centro_seta:.0f}, ±12 px) e à direita do título",
           abs(oy - centro_seta) <= 12 and ox > tit[0], foto)
    r.clicar_em(ox, oy)
    trocou = esperar(lambda: any(tx in OLHO and tx != texto for _, _, tx in r.textos()), 5)
    ok(f"T-63 {rotulo}: o toque no olho alterna (\"{texto}\" → o outro)", trocou, foto)
    if trocou:
        novo = [(x, y) for x, y, tx in r.textos() if tx in OLHO and tx != texto]
        if novo:
            r.clicar_em(*novo[0])
            time.sleep(0.5)


def botoes(placar, rotulo, t, seta, tit, largura, foto):
    """T-63, os botões do topo (GEO:acoesDoTopo): na janela larga, na faixa da seta e à direita do título; quando
    não cabem, primeiro os botões descem, e só então o título quebra linha."""
    acoes = geos(t, "acoesDoTopo")
    if not acoes:
        # T061, condição 4: o que não foi medido aparece na conta (antes, um retorno calado).
        placar.nao_se_aplica(f"T-63 {rotulo} (botões)", "a tela não tem a linha dos botões do topo (acoesDoTopo)")
        return
    ax, ay, aw, ah = acoes[0]
    centro_seta = seta[1] + seta[3] / 2
    na_faixa = abs(ay + ah / 2 - centro_seta) <= 12 and ax > tit[0]
    linhas = tit[5]
    if largura >= 1366:
        placar.ok(f"T-63 {rotulo}: os botões na faixa da seta, à direita do título (centro {ay + ah / 2:.0f} × "
                  f"{centro_seta:.0f}, ±12 px)", na_faixa, foto)
    placar.ok(f"T-63 {rotulo}: o título só quebra depois de os botões descerem ({linhas} linha(s); botões "
              f"{'na faixa' if na_faixa else 'embaixo'})", linhas == 1 or not na_faixa, foto)
    if not na_faixa:
        placar.ok(f"T-63 {rotulo}: os botões embaixo do título, sem cobri-lo (botões y={ay} ≥ título termina em "
                  f"{tit[1] + tit[3]})", ay >= tit[1] + tit[3] - 1, foto)


def cenario_tela(placar, fotos, pasta, nome, referencia):
    # 13/12 (t062f): desde a revisão 24 (A3), a tela que não acha o que pediram avisa e volta mesmo ao abrir. A
    # TelaDevolucao sem venda ("Venda não encontrada.") voltava antes da medida; ela abre com uma venda concluída da
    # loja de teste, como no telas_rodape_listas.
    props = {}
    if nome == "TelaDevolucao":
        props = {"vendaId": nav.ler(pasta, "SELECT id FROM venda WHERE situacao = 'concluida' ORDER BY rowid "
                                           "LIMIT 1")[0][0]}
    r = placar.abrir(pasta, nome, props, fotos, f"titulo-{nome}")
    try:
        r.entrar("Ana")
        if not placar.ok(f"{nome}: abriu por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        for largura, altura in TAMANHOS:
            redimensionar(r, largura, altura)
            if nome == "TelaJuntar" and largura >= 800:
                # O acesso rola até o campo de convite quando ele recebe o foco.
                xdo("click", "--repeat", "8", "4")
                time.sleep(0.6)
            t = r.textos()
            foto = r.foto(f"-{largura}x{altura}")
            rotulo = f"{nome} {largura}×{altura}"
            par = medir(placar, rotulo, t, foto, referencia, f"{nome}@{largura}x{altura}")
            if par and nome == "TelaJuntar" and largura >= 800:
                caixas = geos(t, "cartaoDoAcesso")
                placar.ok(f"T-62 {rotulo}: seta e título inteiros dentro do cartão de acesso",
                          len(caixas) == 1 and all(dentro(caixas[0], x, y) and dentro(caixas[0], x + w - 1, y + h - 1)
                                                  for x, y, w, h in (par[0], par[1][:4])), foto)
            if par:
                botoes(placar, rotulo, t, *par, largura, foto)
            if par and largura >= 760:
                olho(placar, nome, rotulo, r, t, *par, foto)
    finally:
        r.fechar()


def abrir_pergunta(placar, r, nome):
    """A ficha da peça nova com algo digitado: a seta da tela pergunta "Descartar…?" (Dialogo)."""
    r.entrar("Ana")
    if not placar.ok(f"{nome}: a ficha abriu", esperar(lambda: (r.pilha() or 0) >= 2, 20), r.foto("-0")):
        return False
    time.sleep(1.0)
    xdo("key", "Tab")
    time.sleep(0.4)
    xdo("type", "--delay", "60", "Teste")
    time.sleep(0.6)
    r.clicar_seta_de_cima()
    return placar.ok(f"{nome}: a pergunta abriu", esperar(lambda: r.tem("Descartar"), 8), r.foto("-1"))


def cenario_dialogo(placar, fotos, pasta):
    """T-67: a pergunta direto no preto, com a primeira linha do título na altura da seta."""
    r = placar.abrir(pasta, "TelaPeca", {}, fotos, "titulo-Dialogo")
    try:
        if not abrir_pergunta(placar, r, "Dialogo"):
            return
        for largura, altura in TAMANHOS:
            redimensionar(r, largura, altura)
            t = r.esperar_vao()
            foto = r.foto(f"-{largura}x{altura}")
            rotulo = f"Dialogo {largura}×{altura}"
            errado = d09.janelinha_no_vao(t)
            if not placar.ok(f"T-67 {rotulo}: inteira no vão e sem cartão em volta ({errado or 'certo'})",
                             errado == "", foto):
                continue
            vao, seta = d09.vao_da_tela(t), d09.setas_da_tela(t)[1]
            margem = next(int(float(tx.split(":")[1])) for _, _, tx in t if tx.startswith("TESTE_MARGEM:"))
            folga = 8 if largura < 760 or (altura < 560 and largura < 1100) else 16
            placar.ok(f"T-67 {rotulo}: a seta no canto de cima do vão, à esquerda (x={seta[0]}, margem {margem}; "
                      f"{seta[1] - vao['corte']:.0f} px abaixo do corte, folga {folga})",
                      abs(seta[0] - margem) <= 1 and abs(seta[1] - vao["corte"] - folga) <= 1, foto)
            f = geos(t, "fundoDaJanelinha")[-1]
            todos = titulos(t)
            tit = next((x for x in todos if dentro(f, x[0] + x[2] / 2, x[1] + x[3] / 2)), None)
            if not placar.ok(f"T-67 {rotulo}: o título está na janelinha", tit, foto):
                continue
            x, y, w, h, meio, linhas, cortado, texto = tit
            cores = [tx.split(":", 2)[2].split("|")[0] for _, _, tx in t if tx.startswith("COR:tituloDoTopo:")]
            placar.ok(f"T-67 {rotulo}: título branco sobre o preto",
                      len(cores) == len(todos) and cores[todos.index(tit)].lower() == "#ffffff", f"{foto} {cores}")
            placar.ok(f"T-67 {rotulo}: o título inteiro dentro da janelinha e sem \"…\" ({linhas} linha(s), \"{texto}\")",
                      f[0] <= x and x + w <= f[0] + f[2] and f[1] <= y and y + h <= f[1] + f[3]
                      and not cortado and not texto.endswith("…"), foto)
            placar.ok(f"T-67 {rotulo}: o título começa à direita da seta e na altura dela (seta {seta}, título em {x}, {meio})",
                      x > seta[0] + seta[2] and abs(meio - (seta[1] + seta[3] / 2)) <= 4, foto)
    finally:
        r.fechar()


def cenario_dialogo_reserva(placar, fotos, pasta, referencia):
    """T-60 a T-62 na RESERVA (--sem-abismo): a mesma pergunta no meio da janela, com a seta ao lado do título."""
    anterior = os.environ.get("RUSTINHO_ARGS_TESTE")
    os.environ["RUSTINHO_ARGS_TESTE"] = ((anterior or "") + " --sem-abismo").strip()
    try:
        r = placar.abrir(pasta, "TelaPeca", {}, fotos, "titulo-Dialogo-reserva")
    finally:
        if anterior is None:
            os.environ.pop("RUSTINHO_ARGS_TESTE", None)
        else:
            os.environ["RUSTINHO_ARGS_TESTE"] = anterior
    try:
        if not abrir_pergunta(placar, r, "Dialogo na reserva"):
            return
        for largura, altura in TAMANHOS:
            redimensionar(r, largura, altura)
            t = r.textos()
            foto = r.foto(f"-{largura}x{altura}")
            medir(placar, f"Dialogo na reserva {largura}×{altura}", t, foto, referencia, f"Dialogo@{largura}x{altura}",
                  janelinha=True)
    finally:
        r.fechar()


def no_topo(t, texto):
    """O texto está à vista dentro dos botões do topo (GEO:acoesDoTopo)."""
    caixas = geos(t, "acoesDoTopo")
    return any(tx == texto and any(dentro(c, x, y) for c in caixas) for x, y, tx in t)


def presentes(placar, rotulo, r, botoes_do_topo, com_olho, foto):
    t = esperar(lambda: (lambda tt: tt if all(no_topo(tt, b) for b in botoes_do_topo) else None)(r.textos()), 6) \
        or r.textos()
    for b in botoes_do_topo:
        placar.ok(f"T-66 {rotulo}: o botão \"{b}\" está à vista no topo", no_topo(t, b), foto)
    if com_olho:
        placar.ok(f"T-66 {rotulo}: o olho (Mostrar valores) está à vista", any(tx in OLHO for _, _, tx in t), foto)


def cenario_cobrir(placar, fotos, pasta):
    """T-66 (revisão do Sonnet de 09/12, achado 1): os botões e o olho do topo continuam à vista depois de outra tela
    cobrir esta e a seta ou o Esc voltar, e depois de trocar de seção (o que esconde um botão e mostra outro).
    Antes, o topo escondia a fila de botões quando a tela ficava coberta e não a mostrava mais."""
    r = placar.abrir(pasta, "TelaPecas", {}, fotos, "titulo-T66-pecas")
    try:
        r.entrar("Ana")
        if not placar.ok("T-66 Peças: abriu por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        redimensionar(r, 1366, 768)
        # Peças não tem o olho (o Cabecalho dela não é `sensivel`); o olho fica no Financeiro, abaixo.
        presentes(placar, "Peças, ao abrir", r, ["Etiquetas", "Importar XML", "Nova peça"], False, r.foto("-1"))
        r.clicar("Nova peça")
        placar.ok("T-66 Peças: o Nova peça cobriu a tela", esperar(lambda: (r.pilha() or 0) >= 3, 10), r.foto("-2"))
        xdo("key", "Escape")
        placar.ok("T-66 Peças: o Esc voltou", esperar(lambda: (r.pilha() or 0) == 2, 10), r.foto("-3"))
        time.sleep(1)
        presentes(placar, "Peças, depois de voltar", r, ["Etiquetas", "Importar XML", "Nova peça"], False,
                  r.foto("-4"))
    finally:
        r.fechar()
    r = placar.abrir(pasta, "TelaFinanceiro", {}, fotos, "titulo-T66-financeiro")
    try:
        r.entrar("Ana")
        if not placar.ok("T-66 Financeiro: abriu por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        redimensionar(r, 1366, 768)
        presentes(placar, "Financeiro › A pagar", r, ["Lançar conta"], True, r.foto("-1"))
        r.clicar("Contas da loja")
        presentes(placar, "Financeiro › Contas da loja", r, ["Nova conta"], True, r.foto("-2"))
        r.clicar("A pagar")
        presentes(placar, "Financeiro › A pagar de novo", r, ["Lançar conta"], True, r.foto("-3"))
    finally:
        r.fechar()


NOME_LONGO = "Pastilha de freio dianteira cerâmica Cobreq N-1234"
TAMANHOS_LONGO = [(1366, 768), (1024, 600), (900, 600), (800, 520)]


def cenario_nome_longo(placar, fotos, pasta):
    """T-63 com o título comprido (t062g, 14/12): em janela larga mas não fina (≥ 760), só a conta da largura do
    título (TopoComSeta.acoesEmbaixo) faz os botões descerem antes de o título quebrar linha. Muda a loja (o nome de
    uma peça): roda por último."""
    peca = nav.ler(pasta, "SELECT id FROM produto WHERE tipo <> 'servico' ORDER BY rowid LIMIT 1")[0][0]
    nav.por_fora(pasta, f"UPDATE produto SET nome = '{NOME_LONGO}' WHERE id = '{peca}';")
    r = placar.abrir(pasta, "TelaPeca", {"produtoId": peca}, fotos, "titulo-T63-nome-longo")
    try:
        r.entrar("Ana")
        if not placar.ok("T-63 nome longo: a ficha da peça abriu", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        for largura, altura in TAMANHOS_LONGO:
            redimensionar(r, largura, altura)
            t = r.textos()
            foto = r.foto(f"-{largura}x{altura}")
            rotulo = f"ficha de nome longo {largura}×{altura}"
            seta, tit = par_seta_titulo(t)
            acoes = geos(t, "acoesDoTopo")
            if not placar.ok(f"T-63 {rotulo}: a seta, o título e os botões do topo estão no despejo",
                             bool(seta and tit and acoes), f"{foto} seta={seta} título={tit} botões={acoes}"):
                continue
            placar.ok(f"T-63 {rotulo}: o título é o nome da peça (\"{tit[7]}\")", tit[7] == NOME_LONGO, foto)
            ax, ay, aw, ah = acoes[0]
            na_faixa = abs(ay + ah / 2 - (seta[1] + seta[3] / 2)) <= 12 and ax > tit[0]
            linhas = tit[5]
            placar.ok(f"T-63 {rotulo}: o título só quebra depois de os botões descerem ({linhas} linha(s); botões "
                      f"{'na faixa' if na_faixa else 'embaixo'})", linhas == 1 or not na_faixa, foto)
            if largura <= 800:
                placar.ok(f"T-63 {rotulo}: o nome não cabe ao lado dos botões e eles descem (botões "
                          f"{'na faixa' if na_faixa else 'embaixo'}; o caso exercita a conta da largura do título)",
                          not na_faixa, foto)
            if not na_faixa:
                placar.ok(f"T-63 {rotulo}: os botões embaixo do título, sem cobri-lo (botões y={ay} ≥ título termina "
                          f"em {tit[1] + tit[3]})", ay >= tit[1] + tit[3] - 1, foto)
            placar.ok(f"T-61 {rotulo}: o título sem \"…\" e começando à direita da seta (título.x={tit[0]}; a seta "
                      f"termina em {seta[0] + seta[2]})",
                      not tit[6] and not tit[7].endswith("…") and tit[0] > seta[0] + seta[2], foto)
    finally:
        r.fechar()


def blocos(texto, abertura):
    """Os blocos `abertura {` … `}` do texto (pelas chaves)."""
    for m in re.finditer(r"(?m)^\s*" + re.escape(abertura) + r"\s*\{", texto):
        nivel, i = 0, m.end() - 1
        for j in range(i, len(texto)):
            if texto[j] == "{":
                nivel += 1
            elif texto[j] == "}":
                nivel -= 1
                if nivel == 0:
                    yield texto[i:j + 1]
                    break


def estatico():
    """T-65: (problemas)."""
    problemas = []
    for nome in ("TelaVender.qml", "TelaJuntar.qml", "Main.qml"):
        if not re.search(r"(?m)^\s*TopoComSeta\s*\{", open(os.path.join(QML, nome), encoding="utf-8").read()):
            problemas.append(f"{nome} sem o TopoComSeta")
    # T-63: o halo da busca passa atrás do título e dos botões (T042): o Cabecalho fica por cima (z: 1).
    if not re.search(r"(?m)^    z: 1$", open(os.path.join(QML, "Cabecalho.qml"), encoding="utf-8").read()):
        problemas.append("Cabecalho.qml sem o z: 1 (o halo da busca cobriria o título)")
    # Estes quatro destaques mostram dados, com o título do Painel já na faixa da seta.
    destaques = {
        ("TelaDevolucao.qml", "pronto"): ('"R$ " + Tema.valor(tela.devolvida?.saldoVale)', "numero"),
        ("TelaTrocas.qml", "detalhe"): ('"R$ " + Tema.valor(detalhe.item.saldo)', "numero"),
        ("TelaReceber.qml", "pagar"): ('!visible ? "" : pagar.calc.abates.length + (pagar.calc.abates.length === 1 ? " parcela" : " parcelas")', "tituloCartao"),
        ("TelaReceber.qml", "feito"): ('!feito.recibo ? "" : partes.length && partes.every(p => p.resta === "0,00") '
                                       '? (partes.length === 1 ? "A parcela foi paga." : "As " + partes.length + " parcelas foram pagas.") '
                                       ': "Pagamento registrado."', "tituloCartao"),
    }
    for nome in sorted(os.listdir(QML)):
        if not nome.endswith(".qml"):
            continue
        texto = open(os.path.join(QML, nome), encoding="utf-8").read()
        for bloco in list(blocos(texto, "Painel")) + (list(blocos(texto, "contentItem: ColumnLayout"))
                                                      if nome == "Dialogo.qml" else []):
            if "comSeta: false" in bloco:
                continue
            titulos = list(blocos(bloco, "Titulo"))
            if not titulos:
                continue
            painel = re.match(r"\{\s*id: (\w+)", bloco)
            dado = destaques.get((nome, painel[1])) if painel else None
            if dado and len(titulos) == 1 and re.search(r"(?m)^        titulo: .+", bloco):
                valor, fonte = dado
                destaque = " ".join(titulos[0].replace(";", " ").split())
                if f" text: {valor} font: Tema.letra.{fonte} " in destaque:
                    continue
            problemas.append(f"{nome}: um Painel com seta põe um Titulo no conteúdo")
            break
    return problemas


def main():
    placar = Placar()
    problemas = estatico()
    placar.ok("T-65: TelaVender, TelaJuntar e Main usam o TopoComSeta; nenhum Painel com seta repete o título no "
              "conteúdo", not problemas, "; ".join(problemas[:8]) + (f" (+{len(problemas) - 8})" if len(problemas) > 8
                                                                       else ""))
    if os.environ.get("RUSTINHO_TITULO_SO_ESTATICO"):
        print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
        sys.exit(0 if placar.errados == 0 else 1)
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-titulo-")
    os.makedirs(fotos, exist_ok=True)
    referencia = {}
    if not GRAVAR and os.path.exists(REFERENCIA):
        referencia = json.load(open(REFERENCIA, encoding="utf-8"))
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-titulo-")
    try:
        montar_loja(pasta)
        # Só algumas telas (os mutantes): RUSTINHO_TITULO_TELAS=TelaPecas,Dialogo
        so = [n for n in os.environ.get("RUSTINHO_TITULO_TELAS", "").split(",") if n]
        for nome in TELAS:
            if so and nome not in so:
                continue
            try:
                cenario_tela(placar, fotos, pasta, nome, referencia)
            except Exception as e:
                placar.ok(f"{nome} chegou ao fim ({e})", False)
        if not so or "T66" in so:
            try:
                cenario_cobrir(placar, fotos, pasta)
            except Exception as e:
                placar.ok(f"T-66 chegou ao fim ({e})", False)
        if not so or "Dialogo" in so:
            try:
                cenario_dialogo(placar, fotos, pasta)
            except Exception as e:
                placar.ok(f"Dialogo chegou ao fim ({e})", False)
            try:
                cenario_dialogo_reserva(placar, fotos, pasta, referencia)
            except Exception as e:
                placar.ok(f"Dialogo na reserva chegou ao fim ({e})", False)
        # Por último: muda o nome de uma peça da loja.
        if not so or "T63L" in so:
            try:
                cenario_nome_longo(placar, fotos, pasta)
            except Exception as e:
                placar.ok(f"T-63 nome longo chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    if GRAVAR:
        with open(os.path.join(fotos, "seta_referencia_016.json"), "w", encoding="utf-8") as f:
            json.dump(referencia, f, indent=1, sort_keys=True)
        print(f"REFERÊNCIA gravada em {os.path.join(fotos, 'seta_referencia_016.json')} ({len(referencia)} medidas)")
    if placar.nao_se_aplicam:
        print(f"NÃO SE APLICA: {len(placar.nao_se_aplicam)}")
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
