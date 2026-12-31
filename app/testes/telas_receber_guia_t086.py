#!/usr/bin/env python3
"""016 T086 (pedido do proprietário, 10/12/2026): sem o botão "Caixa" na venda; o "Receber" leva ao Caixa.

"Não quero esse botão "Caixa", o botão de "Receber" deve conduzir até a tela do caixa através da navegação contextual
guiada." Abre o Rustinho de verdade numa tela virtual, como Ana (gerente), com o caixa deste computador FECHADO e uma
peça no carrinho:

  R1  a tela de vender não tem o botão "Caixa";
  R2  tocar no botão principal ("Abrir caixa", com ele fechado; PDF de 19/12) leva ao Caixa, com a orientação da guia ("Abra o caixa para receber") e o troco aceso;
  R3  digitar o troco e Enter abre o caixa (gravado no banco, com o troco) e volta à venda: o recebimento abre sozinho
      ("Receber R$ …") com a peça no carrinho;
  R4  noutra loja, no Caixa a seta desiste: volta à venda com a peça no carrinho, sem caixa aberto, e a frase da guia sai com ela
      (25/12: a frase vale até resolver ou desistir);
  R5  nenhum TypeError/ReferenceError no registro;
  R6  com outra janelinha aberta ("Salvar como orçamento", F6), o F2 não leva ao Caixa por baixo dela;
  R7  fora da gaveta (o caixa da loja é de outro computador e não abriu): o Receber só avisa, sem guia e sem Caixa.

  O "Receber" tocado é o botão do pé da venda (o de maior y): a pílula "Receber" do topo vem antes no despejo.

    python3 app/testes/telas_receber_guia_t086.py [pasta para as fotos]
"""

import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":97")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import telas_layout_72 as l72  # noqa: E402
import telas_caixa_loja_t076 as t076  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA
AGORA = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')"
EU = "(SELECT valor FROM config WHERE chave = 'dispositivo_id')"
# A loja de exemplo (`montar_loja`) vem com o caixa deste computador aberto: aqui ele começa fechado.
FECHAR_ESTE = (f"UPDATE caixa_sessao SET fechado_em = {AGORA}, contado = 0, esperado = 0 "
               f"WHERE dispositivo = {EU} AND fechado_em IS NULL;\n")


def abertos(pasta):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(f"SELECT valor_inicial FROM caixa_sessao WHERE dispositivo = {EU} AND fechado_em IS NULL"
                         ).fetchall()
    finally:
        c.close()


def esperar(rr, cond, segundos=10.0):
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if cond(t) or time.monotonic() > fim:
            return t
        time.sleep(0.4)


def limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def tem(t, comeco):
    return any(s.startswith(comeco) for s in limpos(t))


def tem_parte(t, pedaco):
    return any(pedaco in s for s in limpos(t))


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t086-")
    os.makedirs(fotos, exist_ok=True)
    res = tema.Resultado()
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    try:
        if xvfb.poll() is not None:
            sys.exit(f"o Xvfb não abriu na tela {TELA} (ocupada?)")
        completo = rodar(res, fotos)
    finally:
        xvfb.terminate()
        xvfb.wait(10)
    erros = [f for f in os.listdir(fotos) if f.endswith(".log")
             and any(e in open(os.path.join(fotos, f), errors="replace").read() for e in ("TypeError", "ReferenceError"))]
    res.conferir("R5 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio (return) deixa as conferências seguintes sem rodar: elas contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def vender_com_peca(pasta, fotos, nome, sql=FECHAR_ESTE):
    base.montar_loja(pasta)
    tema.por_fora(pasta, sql)
    rr = u.Rustinho(pasta, "TelaVender", {}, fotos, nome)
    rr.entrar("Ana")
    time.sleep(2.5)
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        codigo = c.execute("SELECT codigo FROM produto WHERE nome = 'Filtro de óleo'").fetchone()[0]
    finally:
        c.close()
    l72.por_carrinho_uma_peca(rr, codigo=codigo)
    return rr


def clicar_receber(rr):
    """Toca no botão principal do pé da venda. Com o caixa fechado ele diz "Abrir caixa" (PDF de 19/12); fora disso, "Receber",
    e aí vale o texto de maior y (a pílula do topo vem antes)."""
    t = rr.textos()
    c = sorted((y, x) for x, y, s in t if s == "Abrir caixa") or sorted((y, x) for x, y, s in t if s == "Receber")
    if not c:
        return False
    y, x = c[-1]
    px, py = rr.ponto(x, y)
    base.xdo("mousemove", str(px), str(py), "click", "1")
    return True


def com_peca(rr, res, rotulo):
    t = esperar(rr, lambda t: tem_parte(t, "Filtro de óleo"))
    if not tem_parte(t, "Filtro de óleo"):
        res.conferir(rotulo + " a peça entrou no carrinho", False, f"foto {rr.foto('-sem-peca')}")
        return None
    return t


def seta_da_guia(t):
    if base.pilula_no_vao(t, "Abra o caixa para receber", fixo=True):
        return None
    return base.setas_da_tela(t)[1]


def aguardar_caixa(rr):
    """Se a guia pedir o troco na origem, usar o atalho para provar também a tela inteira."""
    def chegou(t):
        return tem(t, "Abrir o caixa") and "luzGuia" in u.geos(t) and seta_da_guia(t) is not None

    def atalho(t):
        return next(((x, y, s) for x, y, s in t if base.simples(s).startswith("abrir a tela")
                     and "caixa" in base.simples(s)), None)

    t = esperar(rr, lambda t: chegou(t) or atalho(t) and base.vao_da_tela(t) and base.vao_da_tela(t)["parado"])
    if atalho(t):
        x, y, botao = atalho(t)
        vao = base.vao_da_tela(t)
        if (not vao or not vao["parado"] or base.erro_da_seta_do_vao(t)
                or not base.dentro_do_vao((x, y, 1, 1), vao)
                or not any("troco" in base.simples(s) and base.dentro_do_vao((xx, yy, 1, 1), vao)
                           for xx, yy, s in t if not s.startswith(("TESTE_", "RET:")))
                or not rr.clicar(botao)):
            return []
        t = esperar(rr, chegou)
    return t if chegou(t) else []


def ir_ao_caixa(rr, res, rotulo, pelo_f2=False):
    """Toca em "Receber" (ou F2) e espera o Caixa com a guia; devolve os textos, ou None (já conferido como falha)."""
    if com_peca(rr, res, rotulo) is None:
        return None
    if pelo_f2:
        rr.textos()   # o ponteiro na janela: o teclado vai para ela
        base.xdo("key", "F2")
    elif not clicar_receber(rr):
        res.conferir(rotulo + " o botão \"Receber\" na tela", False, f"foto {rr.foto('-sem-receber')}")
        return None
    return aguardar_caixa(rr)


def rodar(res, fotos):
    rr = None
    pastas = []

    def nova():
        p = tempfile.mkdtemp(prefix="rustinho-loja-t086-")
        pastas.append(p)
        return p

    try:
        # ---------- R1, R2 e R3: conduzido ao Caixa, abre e volta para receber ----------
        pasta = nova()
        rr = vender_com_peca(pasta, fotos, "t086a")
        t = com_peca(rr, res, "R1")
        if t is None:
            return False
        foto = rr.foto("-vender")
        res.conferir("R1 a tela de vender (já com a peça e o total) não tem o botão \"Caixa\"",
                     "Caixa" not in limpos(t) and tem_parte(t, "Total"), f"foto {foto}")
        t = ir_ao_caixa(rr, res, "R2")
        if t is None:
            return False
        foto = rr.foto("-caixa-guiado")
        res.conferir("R2 o \"Receber\" leva ao Caixa com a orientação da guia e o troco aceso",
                     tem(t, "Abrir o caixa") and tem(t, "Abra o caixa para receber") and "luzGuia" in u.geos(t),
                     f"foto {foto}")
        time.sleep(1.5)   # o cursor entra no troco depois do destaque
        base.xdo("type", "--delay", "80", "50")
        time.sleep(0.5)
        base.xdo("key", "Return")
        t = esperar(rr, lambda t: tem(t, "Receber R$"))
        foto = rr.foto("-recebendo")
        caixa = abertos(pasta)
        res.conferir("R3 abrir o caixa volta à venda e o recebimento abre com a peça no carrinho",
                     caixa == [(5000,)] and tem(t, "Receber R$") and tem_parte(t, "Filtro de óleo")
                     and not tem(t, "Abrir o caixa"),
                     f"caixa no banco {caixa}, foto {foto}")
        rr.fechar()
        rr = None

        # ---------- R4: a seta desiste (indo pelo F2) ----------
        pasta = nova()
        rr = vender_com_peca(pasta, fotos, "t086b")
        t = ir_ao_caixa(rr, res, "R4", pelo_f2=True)
        if t is None:
            return False
        rr.foto("-caixa-guiado")
        seta = seta_da_guia(t)
        if seta is not None:
            rr.clicar_em(seta)
        t = esperar(rr, lambda t: tem_parte(t, "Filtro de óleo") and not tem(t, "Abrir o caixa"))
        foto = rr.foto("-desistiu")
        caixa = abertos(pasta)
        res.conferir("R4 a seta desiste: volta à venda com a peça, sem caixa aberto, e a frase da guia sai com ela",
                     seta is not None and caixa == [] and not tem_parte(t, "Abra o caixa para")
                     and base.pilula_com(t, "caixa") is None
                     and tem_parte(t, "Filtro de óleo") and not tem(t, "Abrir o caixa"),
                     f"caixa no banco {caixa}, seta do vão {seta}, foto {foto}")
        rr.fechar()
        rr = None

        # ---------- R6: com a janelinha do orçamento aberta, o F2 não guia por baixo dela ----------
        pasta = nova()
        rr = vender_com_peca(pasta, fotos, "t086c")
        if com_peca(rr, res, "R6") is None:
            return False
        rr.textos()
        base.xdo("key", "F6")
        t = esperar(rr, lambda t: tem(t, "Salvar como orçamento"), 6)
        aberta = tem(t, "Salvar como orçamento")
        base.xdo("key", "F2")
        time.sleep(2.5)
        t = rr.textos()
        foto = rr.foto("-orcamento-f2")
        res.conferir("R6 com o \"Salvar como orçamento\" aberto, o F2 não leva ao Caixa",
                     aberta and tem(t, "Salvar como orçamento") and not tem(t, "Abrir o caixa")
                     and not tem(t, "Abra o caixa para receber") and "luzGuia" not in u.geos(t),
                     f"janelinha aberta antes do F2: {aberta}, foto {foto}")
        rr.fechar()
        rr = None

        # ---------- R7: fora da gaveta, o Receber só avisa ----------
        pasta = nova()
        rr = vender_com_peca(pasta, fotos, "t086d", t076.LOJA_FORA_FECHADA)
        if com_peca(rr, res, "R7") is None:
            return False
        clicou = clicar_receber(rr)
        time.sleep(2.5)
        t = rr.textos()
        foto = rr.foto("-fora-da-gaveta")
        res.conferir("R7 fora da gaveta: o Receber avisa que o caixa da loja não abriu, sem guia e sem ir ao Caixa",
                     clicou and tem(t, "O caixa da loja ainda não foi aberto no Caixa 2")
                     and not tem(t, "Abra o caixa para receber") and "luzGuia" not in u.geos(t)
                     and not tem_parte(t, "Este computador vende no caixa da loja")
                     and tem_parte(t, "Filtro de óleo") and abertos(pasta) == [],
                     f"clicou {clicou}, foto {foto}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        for p in pastas:
            shutil.rmtree(p, ignore_errors=True)


if __name__ == "__main__":
    main()
