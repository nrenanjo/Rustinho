#!/usr/bin/env python3
"""O aviso curto (`janela.avisar`): como ele se desenha, o que o leitor de tela diz e o que acontece com ele.

Desde a 0.9.20 (decisões do dono de 29 e 30/12/2026), no computador ele é uma pílula no abismo, o vão que parte a tela: só a
frase, sem título nem ícone, com o anel na cor do tipo; nada é cortado, e o erro fica até o clique, em qualquer tela. O cartão
do alto (016, item 4: DONO-3, T050) ficou de RESERVA, para onde o vão não cabe. O roteiro mede os dois, cada um em 1366×768 e
340×480: a pílula e, com o programa em --sem-abismo, o cartão. As mesmas letras valem para os dois; onde a pílula é diferente:
  T-40  Pílula inteira no vão, sem ícone nem título, com a frase e o anel na cor do tipo; a tela de cima não se mexe. O vão
        não tem seta: um clique no preto fecha o que passa sozinho, e o erro só sai com o clique na pílula dele (dono, 30/12, 9h05).
  T-48  Quatro temas: a frase ≥ 4,5 nas duas pontas do degradê, e o anel ≥ 3 sobre o preto.
  T-51  O erro de 6 linhas em 340×480 aparece inteiro, sem corte: mais alto que o vão, rola com a roda até o fim.
  T-44  O Esc volta a tela, como a seta dela, e o erro continua no vão, com o nome da tela dele na frente, até o clique.

O cartão (a reserva):

Os avisos com o texto escolhido vêm do gancho de teste do Main.qml (--avisos-de-teste, só com --textos-da-tela): cada
Ctrl+Shift+F10 solta o grupo seguinte. As medidas vêm das linhas do despejo (T2-16): AVISO:, ACESSIVEL:aviso:, COR:,
TEXTO: e ICONE: dos itens com nome do cartão (cartaoDoAviso, tituloDoAviso, textoDoAviso e iconeDoAviso).

  T-40  Fundo de ação, ícone, título e texto sem contorno nos dois tamanhos.
  T-43  Accessible.role = AlertMessage e o nome "<título>: <texto>" (linha ACESSIVEL:).
  T-45  Os R$ do aviso com o olho fechado saem "R$ •••", e com o olho aberto, o valor (num lugar só, o avisar());
        o "Copiado: <texto>" não existe mais no Campo.qml (estático: a cópia pela tela fica para a T051).
  T-46  Um erro com "<b>x</b> & <i>" aparece literal, e o texto é PlainText.
  T-48  Quatro temas, título e texto ≥ 4,5 e cartão sobre fundo ≥ 3. Entrada sem deslizar.
  T-50  A chamada na forma errada: "Não deu para fazer isto agora. Nada foi feito." na tela, e o nome do comando só no
        registro.
  T-51  Um erro de 6 linhas em 340×480: o texto em até 4 linhas, cortado ("…"), o nome acessível com o texto inteiro,
        e o cartão com no máximo 1/3 da altura da janela.

    RUSTINHO_TELA=:88 python3 app/testes/telas_avisos_016.py [pasta das fotos]
    RUSTINHO_AVISOS_PASSADA=vao       (só a pílula; ou "reserva", só o cartão do alto; o padrão é as duas)
"""
import base64
import json
import os
import re
import shutil
import subprocess
import sys

from telas_tema_0918 import cores_do_tema
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
from telas_navegacao_casos import PROGRAMA, TELA, Placar, montar_loja, xdo  # noqa: E402
import tela_virtual  # noqa: E402
import telas_d09 as base  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
TEMA = os.path.join(RAIZ, "app", "base", "Tema.qml")
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]

TIPOS = [
    # tipo, texto, título, ícone (pedaço do nome ou da fonte)
    ("ok", "Configurações salvas.", "Pronto", "check"),
    ("erro", "Não deu para salvar a peça.", "Atenção", "alerta-branco.png"),
    ("info", "A função Notas fiscais ainda não está pronta. Chega numa próxima versão.", "Para saber", "info"),
]
LITERAL = "<b>x</b> & <i>"
FORMA_ERRADA = "comando_de_teste_forma"
TEXTO_FORMA_ERRADA = "Não deu para fazer isto agora. Nada foi feito."
SEIS_LINHAS = ("Não deu para gravar a nota agora porque a pasta escolhida não aceita arquivos novos neste momento. "
               "Confira se o disco tem espaço livre, se a pasta ainda existe e se o computador deixa o Rustinho "
               "escrever nela. Depois tente de novo pelo mesmo botão, e se continuar, avise o suporte da loja para "
               "olhar com calma o que está acontecendo com essa pasta e com o disco do computador da loja.")
TEMAS = ('dely', 'dely_noite', 'cerejeira', 'cerejeira_noite')
# T-44 na tela (revisão 24, nota A5): o erro à vista e o Esc.
ERRO_ESC = "Não deu para salvar a peça agora."
JUNTOS = [("Lista atualizada.", "ok"), ("Não deu para salvar.", "erro"), ("Busca concluída.", "info")]

# Os grupos soltos, em ordem, por Ctrl+Shift+F10 (o mesmo roteiro em cada tamanho; o índice é o do grupo).
GRUPOS = (
    [[[texto, tipo]] for tipo, texto, _, _ in TIPOS]
    + [[[LITERAL, "erro"]]]
    + [[["1", "olho"], ["Pago R$ 12,34.", "ok"]]]
    + [[["0", "olho"], ["Pago R$ 56,78.", "ok"]]]
    + [[["1", "olho"]]]
    + [[[FORMA_ERRADA, "forma_errada"]]]
    + [[[SEIS_LINHAS, "erro"]]]
    + [[[t, "tema"], ["Configurações salvas.", "ok"]] for t in TEMAS]
    + [[["dely", "tema"]]]
    + [[[ERRO_ESC, "erro"]]]
)


def esperar(condicao, segundos=8):
    fim = time.time() + segundos
    while time.time() < fim:
        v = condicao()
        if v:
            return v
        time.sleep(0.2)
    return None


def linha(t, prefixo):
    return [tx[len(prefixo):] for _, _, tx in t if tx.startswith(prefixo)]


def aviso(t):
    """(x, y, w, h, ativo, tipo, opacidade) da linha AVISO:, ou None."""
    v = linha(t, "AVISO:")
    if not v:
        return None
    caixa, ativo, tipo, op = v[-1].split("|")
    x, y, w, h = (int(n) for n in caixa.split(","))
    return x, y, w, h, ativo == "1", tipo, float(op)


def geo(t, nome):
    v = linha(t, f"GEO:{nome}:")
    return tuple(int(n) for n in v[-1].split(",")) if v else None


def cor(t, nome):
    """{'cor', 'borda', 'largura', 'degrade'} da linha COR:nome:, ou None."""
    v = linha(t, f"COR:{nome}:")
    if not v:
        return None
    c, b, lb, g = v[-1].split("|", 3)
    return {"cor": norm(c), "borda": norm(b), "largura": float(lb or 0), "degrade": [norm(x) for x in g.split(",") if x]}


def texto_info(t, nome):
    v = linha(t, f"TEXTO:{nome}:")
    if not v:
        return None
    n, cortado, formato, maximo = v[-1].split("|")
    return int(n), cortado == "1", int(formato), int(maximo)


def icone(t, nome):
    v = linha(t, f"ICONE:{nome}:")
    if not v:
        return None
    qual, c, w, h = v[-1].rsplit("|", 3)
    return qual, norm(c), int(w), int(h)


def acessivel(t):
    v = linha(t, "ACESSIVEL:aviso:")
    papel = linha(t, "TESTE_PAPEL_ALERTA:")
    if not v:
        return None, None, papel[-1] if papel else None
    r, nome = v[-1].split("|", 1)
    return r, nome, papel[-1] if papel else None


def texto_no(t, caixa):
    """Os textos (não instrumentação) cujo centro cai dentro da caixa."""
    if not caixa:
        return []
    x, y, w, h = caixa
    return [tx for cx, cy, tx in t if x <= cx <= x + w and y <= cy <= y + h and not re.match(r"^[A-Z_]+:", tx)]


def norm(c):
    c = (c or "").strip().lower()
    if re.fullmatch(r"#[0-9a-f]{8}", c):  # #aarrggbb do Qt
        return "#" + c[3:] if c[1:3] == "ff" else c
    return c


def lum(c):
    c = norm(c)
    r, g, b = (int(c[i:i + 2], 16) / 255 for i in (1, 3, 5))

    def f(v):
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)


def contraste(a, b):
    la, lb = lum(a), lum(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def fundo_do_tema(nome):
    return norm(cores_do_tema(nome)['fundo'])


def redimensionar(r, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    xdo("mousemove", str(largura - 5), str(altura - 5))
    time.sleep(1.5)


def soltar(r):
    xdo("key", "ctrl+shift+F10")
    time.sleep(0.25)


def fechar_aviso(r):
    """Fecha o aviso à vista com um toque (vale nas duas opções da Decisão 4a) e espera ele sair."""
    t = r.textos()
    a = aviso(t)
    if a and a[4]:
        r.clicar_em(a[0] + a[2] // 2, a[1] + a[3] // 2)
        esperar(lambda: not (aviso(r.textos()) or (0, 0, 0, 0, False))[4], 4)
        time.sleep(0.4)


def mostrar(r, placar, rotulo):
    """Solta o grupo seguinte e devolve o despejo com o aviso à vista (ou o último despejo)."""
    soltar(r)
    t = esperar(lambda: (lambda tt: tt if (aviso(tt) or (0,) * 7)[4] and aviso(tt)[6] >= 0.99 else None)(r.textos()),
                3)
    return t or r.textos()


def linha_so(placar, rotulo, t, texto, foto):
    """T-49: na janela larga, o texto curto cabe numa linha só (o cartão não fica estreito demais e quebra
    "Configurações / salvas."; t051a, 11/12/2026)."""
    ti = texto_info(t, "textoDoAviso")
    placar.ok(f"T-49 {rotulo}: \"{texto}\" numa linha só (TEXTO:textoDoAviso linhas={ti and ti[0]})",
              ti is not None and ti[0] == 1, foto)


def medir_cartao(placar, rotulo, t, largura, altura, tipo, texto, titulo, nome_icone, foto):
    ok = placar.ok
    a = aviso(t)
    if not ok(f"{rotulo}: o aviso está à vista (AVISO: ativo)", a and a[4], foto):
        return
    x, y, w, h = a[:4]
    cartao = cor(t, "cartaoDoAviso")
    modo = linha(t, "TESTE_FUNDO:")[-1].split("|")[-1]
    cores = cores_do_tema(modo)
    ok(f"T-40 {rotulo}: cartão de ação", cartao and cartao["cor"] == norm(cores["principal"])
       and not cartao["degrade"], foto)
    ok(f"T-40 {rotulo}: sem contorno", cartao and cartao["largura"] == 0, foto)
    ct, cx = cor(t, "tituloDoAviso"), cor(t, "textoDoAviso")
    ok(f"T-40 {rotulo}: tinta do tema", ct and cx and ct["cor"] == cx["cor"] == norm(cores["sobrePrincipal"]), foto)
    if modo.endswith("_noite"):
        nome_icone = nome_icone.replace("branco","preto")
    gt = geo(t, "tituloDoAviso")
    ok(f"T-40 {rotulo}: o título \"{titulo}\" no cartão ({texto_no(t, gt)})", gt and titulo in texto_no(t, gt), foto)
    gx = geo(t, "textoDoAviso")
    ok(f"T-40 {rotulo}: o texto no cartão", gx and any(texto[:30] in s for s in texto_no(t, gx)), foto)
    ic, gi = icone(t, "iconeDoAviso"), geo(t, "iconeDoAviso")
    ok(f"T-40 {rotulo}: o ícone \"{nome_icone}\" ({ic and ic[0]})", ic and nome_icone in ic[0], foto)
    ok(f"T-40 {rotulo}: o ícone com 18 px ({ic and ic[2:]})", ic and ic[2] == 18 and 16 <= ic[3] <= 18, foto)
    if gi:
        ix, iy, iw, ih = gi
        ok(f"T-40 {rotulo}: o ícone no canto de cima à direita (ícone {gi}, cartão {(x, y, w, h)})",
           ix + iw <= x + w and ix + iw >= x + w - 40 and iy >= y and iy + ih <= y + h / 2 + 9, foto)
    else:
        ok(f"T-40 {rotulo}: o ícone no canto de cima à direita (GEO:iconeDoAviso)", False, foto)
    if largura < 760:
        ok(f"T-40 {rotulo}: na janela estreita, a largura toda menos 24 px (w={w}, janela {largura})",
           abs(w - (largura - 24)) <= 1, foto)
    else:
        ok(f"T-40 {rotulo}: a largura até a janela menos 80 px (w={w} ≤ {largura - 80})", w <= largura - 80, foto)
        linha_so(placar, rotulo, t, texto, foto)
    seta = geo(t, "setaDeRetorno")
    ok(f"T-40 {rotulo}: no alto (y={y} < 40) e sem cobrir a seta (seta {seta}, o cartão termina em {y + h})",
       y < 40 and seta and seta[1] >= y + h, foto)
    r_, nome, papel = acessivel(t)
    ok(f"T-43 {rotulo}: o papel AlertMessage ({r_} × {papel})", r_ is not None and r_ == papel, foto)
    ok(f"T-43 {rotulo}: o nome acessível \"{titulo}: {texto[:24]}…\" ({nome!r:.80})",
       nome is not None and nome == f"{titulo}: {texto}", foto)


def anel_do_tipo(cores, tipo):
    """A cor do anel da pílula: a do erro ou a do tema, clareada como no PilulaDoAviso.qml (Qt.tint, branco a 45%)."""
    if tipo == "erro":
        return norm(cores["roxoVermelhoClaro"])
    c = norm(cores["acaoViva"])
    return "#" + "".join(f"{round(255 * 0.45 + int(c[i:i + 2], 16) * 0.55):02x}" for i in (1, 3, 5))


def quase(a, b, folga=1):
    return all(abs(int(a[i:i + 2], 16) - int(b[i:i + 2], 16)) <= folga for i in (1, 3, 5))


def cores_da_pilula(t):
    """(anel, degradê do miolo, frase) da pílula mais nova, ou None."""
    anel, miolo, frase = cor(t, "pilulaDoAviso"), cor(t, "mioloDaPilula"), cor(t, "fraseDoAviso")
    return (anel["cor"], miolo["degrade"], frase["cor"]) if anel and miolo and miolo["degrade"] and frase else None


def medir_pilula(placar, rotulo, t, antes, largura, tipo, texto, titulo, foto):
    ok = placar.ok
    erro = base.pilula_no_vao(t, texto)
    if not ok(f"T-40 {rotulo}: uma pílula inteira no meio do vão, sem seta (ela sai com o clique)", erro == "", f"{foto} {erro}"):
        return
    p = base.pilula_com(t, texto)
    ok(f"T-40 {rotulo}: a frase, e só ela, sem título nem ícone ({p['textos']})",
       p["frase"] == texto and p["textos"] == [texto] and not p["botao"]
       and not any(tx.startswith(("ICONE:iconeDoAviso", "GEO:tituloDoAviso")) for _, _, tx in t), foto)
    modo = linha(t, "TESTE_FUNDO:")[-1].split("|")[-1]
    cores, vistas = cores_do_tema(modo), cores_da_pilula(t)
    ok(f"T-40 {rotulo}: o anel na cor do tipo e a frase na tinta do tema ({vistas})",
       vistas and quase(vistas[0], anel_do_tipo(cores, tipo)) and vistas[2] == norm(cores["tinta"])
       and vistas[1] == [norm(cores["cartao"]), norm(cores["janelinhaFim"])], foto)
    x, y, w, h = p["ret"]
    if largura < 760:
        ok(f"T-40 {rotulo}: na janela estreita, a largura toda menos 28 px (w={w}, janela {largura})",
           abs(w - (largura - 28)) <= 1, foto)
    else:
        ok(f"T-49 {rotulo}: \"{texto}\" numa linha só (linhas={p['linhas']})", p["linhas"] == 1, foto)
    acima, _, erros = base.andou_com_o_vao(antes, t)
    seta0, seta = base.setas_da_tela(antes)[0], base.setas_da_tela(t)[0]
    ok(f"T-40 {rotulo}: a tela acima do vão não se mexe, e o vão não cobre a seta dela (seta {seta}, corte "
       f"{base.vao_da_tela(t)['corte']:.0f}, {acima} textos acima)",
       acima >= 2 and not [e for e in erros if "→" in e] and seta is not None and seta == seta0
       and seta[1] + seta[3] <= base.vao_da_tela(t)["corte"], f"{foto} {erros[:3]}")
    r_, nome, papel = acessivel(t)
    ok(f"T-43 {rotulo}: o papel AlertMessage ({r_} × {papel})", r_ is not None and r_ == papel, foto)
    ok(f"T-43 {rotulo}: o nome acessível \"{titulo}: {texto[:24]}…\" ({nome!r:.80})",
       nome is not None and nome == f"{titulo}: {texto}", foto)


def soltar_no_vao(r, pedaco):
    """Solta o grupo seguinte e lê a tela com a pílula inteira no vão parado (ou a última leitura)."""
    soltar(r)
    return r.esperar_vao(lambda t: base.pilula_no_vao(t, pedaco) == "", 5)


def cenario_no_vao(placar, fotos, pasta, largura, altura):
    """As mesmas letras, com a pílula no vão (os grupos são os mesmos, na mesma ordem)."""
    ok = placar.ok
    rotulo0 = f"{largura}×{altura} no vão"
    r = placar.abrir(pasta, "TelaPecas", {}, fotos, f"avisos-{largura}")
    try:
        r.entrar("Ana")
        if not ok(f"{rotulo0}: abriu Peças por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20), r.foto("-0")):
            return
        redimensionar(r, largura, altura)
        # Os avisos do Início que esperam uma resposta já estão no vão: a pessoa os dispensa, e a tela fica inteira.
        if not ok(f"{rotulo0}: dispensados os avisos que esperavam, o vão fecha", r.dispensar_avisos(), r.foto("-0")):
            return
        antes = r.esperar_vao()
        for tipo, texto, titulo, _ in TIPOS:
            t = soltar_no_vao(r, texto)
            medir_pilula(placar, f"{rotulo0} {tipo}", t, antes, largura, tipo, texto, titulo, r.foto(f"-{tipo}"))
            # Um clique em qualquer parte do preto, longe da pílula: numa beirada e depois na outra.
            canto = "esquerda" if tipo == "ok" else "direita"
            clicou = r.clicar_no_preto(canto)
            time.sleep(0.6)
            t = r.esperar_vao()
            foto = r.foto(f"-{tipo}-preto")
            if tipo == "erro":
                ok(f"T-40 {rotulo0} {tipo}: um clique no preto não leva o erro", clicou and base.pilula_no_vao(t, texto) == "",
                   f"{foto} {base.pilula_no_vao(t, texto)}")
                clicou = r.clicar_na_pilula(texto, "frase")
                t = r.esperar_vao(lambda tx: base.vao_da_tela(tx)["altura"] == 0)
                ok(f"T-40 {rotulo0} {tipo}: o clique na frase dispensa o aviso, e o vão fecha",
                   clicou == texto and base.vao_da_tela(t)["altura"] == 0
                   and linha(t, "TESTE_AVISO_FECHADO:")[-1:] == ["toque"], r.foto(f"-{tipo}-saiu"))
            else:
                como = linha(t, "TESTE_AVISO_FECHADO:")[-1:]
                ok(f"T-40 {rotulo0} {tipo}: um clique no preto ({canto}) fecha o que passa sozinho (fechado por {como})",
                   clicou and base.vao_da_tela(t)["altura"] == 0 and como == ["toque"], foto)
        # T-46: o texto literal.
        t = soltar_no_vao(r, LITERAL)
        foto = r.foto("-literal")
        p, ti = base.pilula_com(t, LITERAL), texto_info(t, "fraseDoAviso")
        ok(f"T-46 {rotulo0}: \"{LITERAL}\" aparece literal, em PlainText (formato {ti and ti[2]})",
           p is not None and p["frase"] == LITERAL and ti is not None and ti[2] == 0, foto)
        r.dispensar_avisos()
        # T-45: o olho.
        t = soltar_no_vao(r, "Pago R$")
        foto = r.foto("-olho-fechado")
        p = base.pilula_com(t, "Pago R$")
        ok(f"T-45 {rotulo0}: com o olho fechado, \"Pago R$ •••.\", numa linha só, também no leitor de tela",
           p is not None and p["frase"] == "Pago R$ •••." and p["linhas"] == 1 and (acessivel(t)[1] or "").endswith("Pago R$ •••.")
           and not any("12,34" in tx for _, _, tx in t if not tx.startswith(("GEO:", "TOQUE:", "RET:"))), foto)
        r.dispensar_avisos()
        t = soltar_no_vao(r, "Pago R$")
        foto = r.foto("-olho-aberto")
        p = base.pilula_com(t, "Pago R$")
        ok(f"T-45 {rotulo0}: com o olho aberto, \"Pago R$ 56,78.\", numa linha só",
           p is not None and p["frase"] == "Pago R$ 56,78." and p["linhas"] == 1, foto)
        r.dispensar_avisos()
        soltar(r)  # o olho fechado de novo
        # T-50: a forma errada.
        t = soltar_no_vao(r, TEXTO_FORMA_ERRADA)
        foto = r.foto("-forma-errada")
        ok(f"T-50 {rotulo0}: \"{TEXTO_FORMA_ERRADA}\" numa pílula do vão",
           base.pilula_no_vao(t, TEXTO_FORMA_ERRADA) == "" and base.pilula_com(t, TEXTO_FORMA_ERRADA)["frase"] == TEXTO_FORMA_ERRADA,
           f"{foto} {base.pilula_no_vao(t, TEXTO_FORMA_ERRADA)}")
        forma_errada_so_no_registro(placar, rotulo0, r, t, foto)
        r.dispensar_avisos()
        # T-51: seis linhas (só na janela estreita, onde a pílula passa da altura do vão).
        soltar(r)
        t = r.esperar_vao(lambda tx: base.pilula_com(tx, SEIS_LINHAS[:40]) and base.vao_da_tela(tx)["altura"] > 0)
        foto = r.foto("-seis-linhas")
        p, vao = base.pilula_com(t, SEIS_LINHAS[:40]), base.vao_da_tela(t)
        ok(f"T-51 {rotulo0}: a frase inteira, sem corte, na tela e no leitor de tela",
           p is not None and p["frase"] == SEIS_LINHAS and not p["cortada"] and SEIS_LINHAS in (acessivel(t)[1] or ""), foto)
        if largura < 760 and p is not None:
            pe_do_vao = vao["corte"] + vao["altura"]
            seta = base.setas_da_tela(t)[0]
            ok(f"T-51 {rotulo0}: o vão não passa da janela nem cobre a seta da tela, e a frase começa à vista (vão "
               f"{vao['corte']:.0f} a {pe_do_vao:.0f} de {altura}, seta {seta}, frase {p['frase_ret']})",
               pe_do_vao <= altura and seta is not None and seta[1] + seta[3] <= vao["corte"]
               and vao["corte"] <= p["frase_ret"][1] < pe_do_vao, foto)
            # Antes de rolar, o fim dela está escondido embaixo.
            maior = p["frase_ret"][1] + p["frase_ret"][3] > pe_do_vao
            for _ in range(20):
                p = base.pilula_com(t, SEIS_LINHAS[:40])
                if p["frase_ret"][1] + p["frase_ret"][3] <= pe_do_vao:
                    break
                xdo("mousemove", str(largura // 2), str(round(vao["corte"] + vao["altura"] / 2)), "click", "5")
                time.sleep(0.5)
                t = r.esperar_vao()
            ok(f"T-51 {rotulo0}: mais alta que o vão, a frase rola com a roda até a última linha (frase {p['frase_ret']}, vão até "
               f"{pe_do_vao:.0f})", maior and p["frase_ret"][1] + p["frase_ret"][3] <= pe_do_vao, r.foto("-seis-linhas-fim"))
            seta_do_vao = base.setas_da_tela(t)[1]
            ok(f"T-51 {rotulo0}: rolada, nada fica por cima da frase: o vão só com avisos não tem seta ({seta_do_vao})",
               seta_do_vao is None, foto)
            r.clicar_em(largura // 2, round(vao["corte"] + vao["altura"] / 2))
        else:
            r.clicar_na_pilula(SEIS_LINHAS[:40], "frase")
        t = r.esperar_vao(lambda tx: base.vao_da_tela(tx)["altura"] == 0)
        ok(f"T-51 {rotulo0}: o clique na frase a dispensa", base.vao_da_tela(t)["altura"] == 0, r.foto("-seis-linhas-saiu"))
        # T-48: as cores nos quatro temas, o contraste e a entrada sem deslizar.
        vistos = {}
        for tema in TEMAS:
            soltar(r)
            ys = []
            for _ in range(4):
                tt = r.textos()
                a = aviso(tt)
                # Antes de o vão se abrir, a pílula espera embaixo da janela: ninguém a vê.
                if a and a[4] and a[1] < base.vao_da_tela(tt)["janela"]:
                    ys.append(a[1])
            t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, "Configurações salvas.") == "", 3)
            foto = r.foto(f"-tema-{tema}")
            fundo = linha(t, "TESTE_FUNDO:")
            ok(f"T-48 {rotulo0} {tema}: o tema trocou (TESTE_FUNDO {fundo[-1] if fundo else None})",
               fundo and fundo[-1].endswith("|" + tema), foto)
            ok(f"T-48 {rotulo0} {tema}: a entrada sem deslizar (y durante a entrada: {ys})",
               len(ys) >= 2 and len(set(ys)) <= 1, foto)
            vistos[tema] = cores_da_pilula(t)
            if not ok(f"T-48 {rotulo0} {tema}: as cores da pílula no despejo", vistos[tema], foto):
                r.dispensar_avisos()
                continue
            anel, miolo, frase = vistos[tema]
            pior = min(contraste(frase, c) for c in miolo)
            ok(f"T-48 {rotulo0} {tema}: a frase {pior:.2f}:1 sobre o miolo (≥ 4,5)", pior >= 4.5, foto)
            borda = contraste(anel, "#000000")
            ok(f"T-48 {rotulo0} {tema}: o anel {borda:.2f}:1 sobre o preto (≥ 3), na cor do tema",
               borda >= 3 and quase(anel, anel_do_tipo(cores_do_tema(tema), "ok")), foto)
            r.dispensar_avisos()
        soltar(r)  # de volta ao primeiro tema
        valores = {json.dumps(v) for v in vistos.values() if v}
        ok(f"T-48 {rotulo0}: as cores da pílula distintas nos quatro temas ({len(valores)} combinação(ões))",
           len(valores) == 4 and len(vistos) == 4, r.saida)
        # Juntos, um só clique fecha os dois temporários e preserva o erro.
        soltar(r)
        t = r.esperar_vao(lambda tx: all(not base.pilula_no_vao(tx, frase) for frase, _ in JUNTOS))
        inteiros = all(not base.pilula_no_vao(t, frase) for frase, _ in JUNTOS)
        erro = JUNTOS[1][0]
        # Na janela baixa nem todos cabem: o que ninguém viu ainda fica, e o toque seguinte o fecha.
        clicou = r.clicar_no_preto()
        t = r.esperar_vao(lambda tx: len(base.pilulas_do_vao(tx)) == 1, 3)
        if not inteiros and clicou:
            ok(f"T-40 {rotulo0}: com aviso fora da vista, o toque não leva o erro nem todos de uma vez",
               erro in [p["frase"] for p in base.pilulas_do_vao(t)], r.foto("-juntos-1"))
            for _ in range(2):
                if len(base.pilulas_do_vao(t)) > 1:
                    r.clicar_no_preto()
                    t = r.esperar_vao(lambda tx: len(base.pilulas_do_vao(tx)) == 1, 3)
        ok(f"T-40 {rotulo0}: o toque no preto fecha os temporários à vista e deixa só o erro (todos cabem: {inteiros})",
           clicou and [p["frase"] for p in base.pilulas_do_vao(t)] == [erro] and not base.pilula_no_vao(t, erro)
           and linha(t, "TESTE_AVISO_FECHADO:")[-1:] == ["toque"], r.foto("-juntos"))
        clicou = r.clicar_na_pilula(erro, "frase")
        t = r.esperar_vao(lambda tx: base.vao_da_tela(tx)["altura"] == 0)
        ok(f"T-40 {rotulo0}: só o toque no erro fecha o vão", clicou == erro and base.vao_da_tela(t)["altura"] == 0
           and linha(t, "TESTE_AVISO_FECHADO:")[-1:] == ["toque"], r.foto("-juntos-saiu"))
        # T-44 (dono, 25 e 29/12/2026): o Esc volta a tela, como a seta dela, e o erro continua até o clique, com o nome da tela.
        pilha0 = r.pilha() or 0
        t = soltar_no_vao(r, ERRO_ESC)
        p = base.pilula_com(t, ERRO_ESC)
        ok(f"T-44 {rotulo0}: o erro à vista em Peças antes do Esc (pilha {pilha0})",
           p is not None and p["frase"] == ERRO_ESC and aviso(t)[5] == "erro" and pilha0 >= 2, r.foto("-esc-antes"))
        xdo("key", "Escape")
        voltou = esperar(lambda: (r.pilha() or 99) < pilha0, 6)
        # No Início há outros avisos: onde só cabe um de cada vez, a pessoa rola até ele.
        r.trazer_pilula(ERRO_ESC)
        t = r.esperar_vao()
        foto = r.foto("-esc-depois")
        ok(f"T-44 {rotulo0}: o Esc voltou a tela (pilha {r.pilha()}, antes {pilha0})", bool(voltou), foto)
        p = base.pilula_com(t, ERRO_ESC)
        ok(f"T-44 {rotulo0}: o erro continua no vão, com o nome da tela dele na frente ({p and p['frase']!r})",
           base.pilula_no_vao(t, ERRO_ESC) == "" and p["frase"] == "Peças · " + ERRO_ESC, foto)
        # Bem mais que o prazo do que passa sozinho no Início (5 s).
        time.sleep(7)
        ok(f"T-44 {rotulo0}: ele não passa sozinho", base.pilula_com(r.textos(), ERRO_ESC) is not None, r.foto("-esc-espera"))
        r.clicar_na_pilula(ERRO_ESC, "frase")
        t = r.esperar_vao(lambda tx: base.pilula_com(tx, ERRO_ESC) is None)
        ok(f"T-44 {rotulo0}: sai com o clique (fechado por {linha(t, 'TESTE_AVISO_FECHADO:')[-1:]})",
           base.pilula_com(t, ERRO_ESC) is None and linha(t, "TESTE_AVISO_FECHADO:")[-1:] == ["toque"], r.foto("-esc-clique"))
    finally:
        r.fechar()


def forma_errada_so_no_registro(placar, rotulo0, r, t, foto):
    placar.ok(f"T-50 {rotulo0}: o nome do comando não aparece na tela",
              not any(FORMA_ERRADA in tx for _, _, tx in t), foto)
    with open(r.saida, errors="replace") as fh:
        registro = [ln for ln in fh if FORMA_ERRADA in ln and not ln.startswith(("TEXTOS", "0\t", "-"))
                    and "\t" not in ln]
    placar.ok(f"T-50 {rotulo0}: o nome do comando vai ao registro técnico", bool(registro), r.saida)


def cenario(placar, fotos, pasta, largura, altura):
    rotulo0 = f"{largura}×{altura}"
    r = placar.abrir(pasta, "TelaPecas", {}, fotos, f"avisos-{largura}")
    try:
        r.entrar("Ana")
        if not placar.ok(f"{rotulo0}: abriu Peças por cima do Início", esperar(lambda: (r.pilha() or 0) >= 2, 20),
                         r.foto("-0")):
            return
        redimensionar(r, largura, altura)
        # T-40 e T-43: os três tipos.
        for tipo, texto, titulo, nome_icone in TIPOS:
            rotulo = f"{rotulo0} {tipo}"
            t = mostrar(r, placar, rotulo)
            medir_cartao(placar, rotulo, t, largura, altura, tipo, texto, titulo, nome_icone, r.foto(f"-{tipo}"))
            fechar_aviso(r)
        # T-46: o texto literal.
        t = mostrar(r, placar, "T-46")
        foto = r.foto("-literal")
        placar.ok(f"T-46 {rotulo0}: \"{LITERAL}\" aparece literal", any(LITERAL in tx for _, _, tx in t), foto)
        ti = texto_info(t, "textoDoAviso")
        placar.ok(f"T-46 {rotulo0}: o texto do aviso é PlainText (TEXTO:textoDoAviso formato={ti and ti[2]})",
                  ti is not None and ti[2] == 0, foto)
        fechar_aviso(r)
        # T-45: o olho.
        t = mostrar(r, placar, "T-45 fechado")
        foto = r.foto("-olho-fechado")
        placar.ok(f"T-45 {rotulo0}: com o olho fechado, \"Pago R$ •••.\"",
                  # Revisão 35, achado 6: o valor sem o "R$ " também vaza ("12,34"); as linhas de medida (GEO:, TOQUE:,
                  # RET:) ficam de fora, porque a GEO:nomePeca:152,712,343,32 também tem "12,34" (t051a).
                  any("Pago R$ •••." in tx for _, _, tx in t)
                  and not any("12,34" in tx for _, _, tx in t if not tx.startswith(("GEO:", "TOQUE:", "RET:"))),
                  foto)
        linha_so(placar, f"{rotulo0} olho fechado", t, "Pago R$ •••.", foto)
        fechar_aviso(r)
        t = mostrar(r, placar, "T-45 aberto")
        foto = r.foto("-olho-aberto")
        placar.ok(f"T-45 {rotulo0}: com o olho aberto, \"Pago R$ 56,78.\"",
                  any("Pago R$ 56,78." in tx for _, _, tx in t), foto)
        linha_so(placar, f"{rotulo0} olho aberto", t, "Pago R$ 56,78.", foto)
        fechar_aviso(r)
        soltar(r)  # o olho fechado de novo
        # T-50: a forma errada.
        t = mostrar(r, placar, "T-50")
        foto = r.foto("-forma-errada")
        placar.ok(f"T-50 {rotulo0}: \"{TEXTO_FORMA_ERRADA}\" na tela",
                  any(tx == TEXTO_FORMA_ERRADA for _, _, tx in t), foto)
        forma_errada_so_no_registro(placar, rotulo0, r, t, foto)
        fechar_aviso(r)
        # T-51: seis linhas (só na janela estreita, onde o texto passa de 4 linhas).
        t = mostrar(r, placar, "T-51")
        foto = r.foto("-seis-linhas")
        if largura < 760:
            a = aviso(t)
            ti = texto_info(t, "textoDoAviso")
            placar.ok(f"T-51 {rotulo0}: o texto em até 4 linhas, cortado com \"…\" (TEXTO:textoDoAviso {ti})",
                      ti is not None and ti[0] <= 4 and ti[1] and ti[3] == 4, foto)
            r_, nome, _ = acessivel(t)
            placar.ok(f"T-51 {rotulo0}: o nome acessível traz o texto inteiro",
                      nome is not None and SEIS_LINHAS in nome, foto)
            placar.ok(f"T-51 {rotulo0}: o cartão com no máximo 1/3 da altura (h={a and a[3]} ≤ {altura / 3:.0f})",
                      a and a[3] <= altura / 3, foto)
        else:
            placar.nao_se_aplica(f"T-51 {rotulo0}", "o texto de 6 linhas é medido na janela estreita (340×480)")
        fechar_aviso(r)
        # T-48: as cores nos quatro temas, o contraste e a entrada sem deslizar.
        vistos = {}
        for tema in TEMAS:
            soltar(r)
            ys = []
            for _ in range(4):
                tt = r.textos()
                a = aviso(tt)
                if a and a[4]:
                    ys.append(a[1])
            t = esperar(lambda: (lambda tt: tt if (aviso(tt) or (0,) * 7)[4] else None)(r.textos()), 3) or r.textos()
            foto = r.foto(f"-tema-{tema}")
            fundo = linha(t, "TESTE_FUNDO:")
            placar.ok(f"T-48 {rotulo0} {tema}: o tema trocou (TESTE_FUNDO {fundo[-1] if fundo else None})",
                      fundo and fundo[-1].endswith("|" + tema), foto)
            placar.ok(f"T-48 {rotulo0} {tema}: a entrada sem deslizar (y durante a entrada: {ys})",
                      len(ys) >= 2 and len(set(ys)) <= 1, foto)
            vistos[tema] = (cor(t, "cartaoDoAviso"), cor(t, "tituloDoAviso"), cor(t, "textoDoAviso"))
            cartao, ct, cx = vistos[tema]
            if not placar.ok(f"T-48 {rotulo0} {tema}: as cores do cartão no despejo", cartao and ct and cx, foto):
                fechar_aviso(r)
                continue
            fb = fundo_do_tema(tema)
            for nome_c, c in (("título", ct["cor"]), ("texto", cx["cor"])):
                pior = min(contraste(c, p) for p in cartao["degrade"] or [cartao["cor"]])
                placar.ok(f"T-48 {rotulo0} {tema}: o {nome_c} {pior:.2f}:1 sobre o cartão (≥ 4,5)", pior >= 4.5, foto)
            cp = contraste(cartao["cor"], fb)
            placar.ok(f"T-48 {rotulo0} {tema}: cartão do tema sem borda, {cp:.2f} sobre o fundo",
                      not cartao["degrade"] and cartao["largura"] == 0 and cp >= 3
                      and cartao["cor"] == norm(cores_do_tema(tema)["principal"]), foto)
            fechar_aviso(r)
        soltar(r)  # de volta ao cinza
        valores = {json.dumps(v, sort_keys=True) for v in vistos.values() if all(v)}
        placar.ok(f"T-48 {rotulo0}: as cores do cartão distintas nos quatro temas ({len(valores)} combinação(ões))",
                  len(valores) == 4 and len(vistos) == 4, r.saida)
        # T-44 na tela (revisão 24, nota A5): com o erro à vista, o Esc volta a tela, como a seta, e o erro vai junto
        # (ele é da tela que saiu). O Esc não fecha só o aviso.
        pilha0 = r.pilha() or 0
        t = mostrar(r, placar, "T-44")
        foto = r.foto("-esc-antes")
        a = aviso(t)
        placar.ok(f"T-44 {rotulo0}: o erro à vista em Peças antes do Esc (pilha {pilha0}, AVISO {a})",
                  a and a[4] and a[5] == "erro" and pilha0 >= 2, foto)
        time.sleep(0.4)
        xdo("key", "Escape")
        voltou = esperar(lambda: (r.pilha() or 99) < pilha0, 6)
        time.sleep(0.4)
        t = r.textos()
        foto = r.foto("-esc-depois")
        placar.ok(f"T-44 {rotulo0}: o Esc voltou a tela (pilha {r.pilha()}, antes {pilha0})", bool(voltou), foto)
        a = aviso(t)
        fechado = linha(t, "TESTE_AVISO_FECHADO:")
        placar.ok(f"T-44 {rotulo0}: o erro saiu junto com a tela (AVISO {a}, fechado por {fechado[-1:]})",
                  not (a and a[4]) and fechado[-1:] == ["tela"], foto)
    finally:
        r.fechar()


def estatico():
    """T-45 (a parte do código): o Campo.qml não diz mais o que foi copiado."""
    texto = open(os.path.join(QML, "Campo.qml"), encoding="utf-8").read()
    return '"Copiado: "' not in texto


def main():
    placar = Placar()
    placar.ok("T-45: o Campo.qml diz só \"Copiado.\" (sem o texto copiado)", estatico())
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-avisos-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-avisos-")
    try:
        montar_loja(pasta)
        so = os.environ.get("RUSTINHO_AVISOS_PASSADA", "")
        for passada, medir, opcao in (("vao", cenario_no_vao, ""), ("reserva", cenario, " --sem-abismo")):
            if so not in ("", passada):
                continue
            grupos = GRUPOS[:-1] + [JUNTOS] + GRUPOS[-1:] if passada == "vao" else GRUPOS
            dados = base64.b64encode(json.dumps(grupos, ensure_ascii=True).encode()).decode()
            os.environ["RUSTINHO_ARGS_TESTE"] = "--avisos-de-teste=" + dados + opcao
            da_passada = os.path.join(fotos, passada)
            os.makedirs(da_passada, exist_ok=True)
            for largura, altura in ((1366, 768), (340, 480)):
                try:
                    medir(placar, da_passada, pasta, largura, altura)
                except Exception as e:
                    placar.ok(f"{largura}×{altura} ({passada}) chegou ao fim ({e})", False)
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
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
