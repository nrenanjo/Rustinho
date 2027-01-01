#!/usr/bin/env python3
"""016 T076 (pedido do proprietário, 09/12/2026, D-T076): o caixa da loja toda na tela.

Abre o Rustinho de verdade numa tela virtual, como Ana (gerente), em quatro lojas montadas por fora. O que o núcleo
faz (ligar só com a senha, vender no caixa da gaveta, recusas fora da gaveta) é conferido nos testes do núcleo; aqui,
o que a tela mostra:

  K1  gaveta neste computador, caixa aberto com vendas de dois usuários em dois computadores: a parte "Vendas por
      usuário" mostra uma linha por quem vendeu, com o computador e a quantidade;
  K2  na mesma loja, a parte "Caixa da loja toda" diz que a gaveta fica neste computador;
  K3  gaveta em outro computador (Caixa 2), aberta lá: o Caixa daqui não tem "Abrir caixa" e diz que as vendas entram
      no caixa do Caixa 2;
  K4  na mesma loja, a tela de vender diz no subtítulo que vende no caixa da loja do Caixa 2;
  K5  gaveta no Caixa 2, ainda não aberta (D-T076-P2): o Caixa daqui não tem "Abrir caixa" e avisa com calma;
  K6  na mesma loja, a tela de vender diz que o caixa da loja ainda não foi aberto;
  K7  gaveta aqui, caixa fechado: "Mudar" abre a janelinha; escolher "Desligado" e salvar desliga (a chave da loja fica
      vazia) e avisa;
  K8  nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_caixa_loja_t076.py [pasta para as fotos]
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
import tela_virtual  # noqa: E402

TELA = base.TELA
AGORA = "strftime('%Y-%m-%dT%H:%M:%SZ', 'now')"
EU = "(SELECT valor FROM config WHERE chave = 'dispositivo_id')"
ANA = "(SELECT id FROM usuario WHERE nome = 'Ana')"
BIA = "(SELECT id FROM usuario WHERE nome = 'Bia')"


def gaveta(valor):
    return f"INSERT OR REPLACE INTO config (chave, valor) SELECT 'caixa_loja_gaveta', {valor};\n"


def sessao(sid, disp, nome):
    return (f"INSERT INTO caixa_sessao (id, dispositivo, caixa_nome, aberto_em, aberto_por, valor_inicial) "
            f"SELECT '{sid}', {disp}, '{nome}', {AGORA}, {ANA}, 5000;\n")


def venda(vid, numero, caixa, quem, total):
    return (f"INSERT INTO venda (id, tipo, numero, dispositivo, caixa_nome, situacao, vendedor_id, subtotal, total, "
            f"criado_em, sessao_id) SELECT '{vid}', 'venda', {numero}, {EU}, '{caixa}', 'concluida', {quem}, {total}, "
            f"{total}, {AGORA}, 'sessao-t076';\n")


# A loja de exemplo (`montar_loja`) já vem com o caixa deste computador aberto. Quem já tinha o caixa aberto quando a
# opção foi ligada termina nele (regra da T076), então cada caso começa fechando esse caixa de exemplo.
FECHAR_ESTE = (f"UPDATE caixa_sessao SET fechado_em = {AGORA}, contado = 0, esperado = 0 "
               f"WHERE dispositivo = {EU} AND fechado_em IS NULL;\n")
# K1/K2: a gaveta aqui, aberta, com 2 vendas da Ana no Caixa 1 e 1 da Bia no Caixa 2 (a venda que veio de lá).
LOJA_AQUI = (FECHAR_ESTE + gaveta(EU) + sessao("sessao-t076", EU, "Caixa 1")
             + venda("v-t076-1", 9761, "Caixa 1", ANA, 1000) + venda("v-t076-2", 9762, "Caixa 1", ANA, 2500)
             + venda("v-t076-3", 9763, "Caixa 2", BIA, 4000))
# K3/K4: a gaveta no Caixa 2 ('pc-t076-2'), aberta lá.
LOJA_FORA_ABERTA = FECHAR_ESTE + gaveta("'pc-t076-2'") + sessao("sessao-t076-2", "'pc-t076-2'", "Caixa 2")
# K5/K6: a gaveta no Caixa 2, sem a abertura recebida (o nome vem de um caixa antigo, já fechado, de lá).
LOJA_FORA_FECHADA = (FECHAR_ESTE + gaveta("'pc-t076-2'") + sessao("sessao-t076-velha", "'pc-t076-2'", "Caixa 2")
                     + f"UPDATE caixa_sessao SET fechado_em = {AGORA}, contado = 0, esperado = 0 "
                       "WHERE id = 'sessao-t076-velha';\n")
# K7: a gaveta aqui, sem caixa aberto.
LOJA_AQUI_FECHADA = FECHAR_ESTE + gaveta(EU)


def banco(pasta, sql, *args):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(sql, args).fetchall()
    finally:
        c.close()


def esperar(rr, cond, segundos=8.0):
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if cond(t) or time.monotonic() > fim:
            return t
        time.sleep(0.4)


def textos_limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def tem(t, comeco):
    return any(s.startswith(comeco) for s in textos_limpos(t))


def tem_parte(t, pedaco):
    return any(pedaco in s for s in textos_limpos(t))


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t076-")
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
    res.conferir("K8 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio (return) deixa as conferências seguintes sem rodar: elas contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def rolar_ate(rr, nome):
    """Rola com a roda do mouse sobre o item até ele ficar dentro da janela; devolve o lugar dele, ou None."""
    for _ in range(25):
        _, _, _, altura = tema.janela_do_rustinho()
        textos = rr.textos()
        g = u.geos(textos).get(nome)
        if g is None:
            return None
        # No fim da lista o botão inteiro já está visível junto à borda inferior.
        if 0 <= g[1] and g[1] + g[3] <= altura and tem(textos, "Mudar"):
            return g
        px, py = rr.ponto(g[0] + g[2] / 2, altura // 2)
        base.xdo("mousemove", str(px), str(py), "click", "--repeat", "3", "5" if g[1] >= altura / 2 else "4")
        time.sleep(0.5)
    return None


def abrir(pasta, sql, tela, fotos, nome):
    base.montar_loja(pasta)
    tema.por_fora(pasta, sql)
    rr = u.Rustinho(pasta, tela, {}, fotos, nome)
    rr.entrar("Ana")
    time.sleep(2.5)
    return rr


def rodar(res, fotos):
    rr = None
    pastas = []

    def nova():
        p = tempfile.mkdtemp(prefix="rustinho-loja-t076-")
        pastas.append(p)
        return p

    try:
        # ---------- K1 e K2: a gaveta aqui, com vendas de dois usuários ----------
        rr = abrir(nova(), LOJA_AQUI, "TelaCaixa", fotos, "t076a")
        t = esperar(rr, lambda t: "vendasPorUsuario" in u.geos(t))
        foto = rr.foto("-aqui")
        res.conferir("K1 \"Vendas por usuário\" com uma linha da Ana no Caixa 1 (2 vendas) e uma da Bia no Caixa 2",
                     "vendasPorUsuario" in u.geos(t)
                     and tem(t, "Ana · Caixa 1 (2 vendas)") and tem(t, "Bia · Caixa 2 (1 venda)"),
                     f"foto {foto}")
        res.conferir("K2 \"Caixa da loja toda\" diz que a gaveta fica neste computador",
                     "caixaDaLojaToda" in u.geos(t) and tem(t, "Ligado: a gaveta fica neste computador"),
                     f"foto {foto}")
        rr.fechar()
        rr = None

        # ---------- K3 e K4: a gaveta no Caixa 2, aberta lá ----------
        pasta = nova()
        rr = abrir(pasta, LOJA_FORA_ABERTA, "TelaCaixa", fotos, "t076b")
        t = esperar(rr, lambda t: "caixaDaLojaFora" in u.geos(t))
        foto = rr.foto("-fora-aberta")
        res.conferir("K3 fora da gaveta: sem \"Abrir caixa\"; as vendas daqui entram no caixa do Caixa 2",
                     "caixaDaLojaFora" in u.geos(t) and "Abrir caixa" not in textos_limpos(t)
                     and tem(t, "As vendas deste computador entram no caixa do Caixa 2"),
                     f"foto {foto}")
        rr.fechar()
        rr = u.Rustinho(pasta, "TelaVender", {}, fotos, "t076b2")
        rr.entrar("Ana")
        time.sleep(2.5)
        t = esperar(rr, lambda t: tem_parte(t, "caixa da loja no Caixa 2"))
        foto = rr.foto("-vender-aberta")
        res.conferir("K4 vender fora da gaveta: o subtítulo diz \"caixa da loja no Caixa 2, aberto por Ana\"",
                     tem_parte(t, "caixa da loja no Caixa 2, aberto por Ana"), f"foto {foto}")
        rr.fechar()
        rr = None

        # ---------- K5 e K6: a gaveta no Caixa 2, ainda não aberta ----------
        pasta = nova()
        rr = abrir(pasta, LOJA_FORA_FECHADA, "TelaCaixa", fotos, "t076c")
        t = esperar(rr, lambda t: "caixaDaLojaFora" in u.geos(t))
        foto = rr.foto("-fora-fechada")
        res.conferir("K5 sem a abertura da gaveta: sem \"Abrir caixa\"; avisa que o caixa da loja ainda não foi aberto",
                     "caixaDaLojaFora" in u.geos(t) and "Abrir caixa" not in textos_limpos(t)
                     and tem(t, "O caixa da loja ainda não foi aberto no Caixa 2"),
                     f"foto {foto}")
        rr.fechar()
        rr = u.Rustinho(pasta, "TelaVender", {}, fotos, "t076c2")
        rr.entrar("Ana")
        time.sleep(2.5)
        t = esperar(rr, lambda t: tem_parte(t, "o caixa da loja ainda não foi aberto no Caixa 2"))
        foto = rr.foto("-vender-fechada")
        res.conferir("K6 vender sem a abertura da gaveta: o subtítulo diz que o caixa da loja ainda não foi aberto",
                     tem_parte(t, "o caixa da loja ainda não foi aberto no Caixa 2"), f"foto {foto}")
        rr.fechar()
        rr = None

        # ---------- K7: desligar pela janelinha ----------
        pasta = nova()
        rr = abrir(pasta, LOJA_AQUI_FECHADA, "TelaCaixa", fotos, "t076d")
        esperar(rr, lambda t: "mudarCaixaDaLoja" in u.geos(t))
        mudar = rolar_ate(rr, "mudarCaixaDaLoja")   # o botão fica embaixo da coluna da esquerda: quem usa rola
        if mudar is None:
            res.conferir("K7 o botão \"Mudar\" do caixa da loja toda", False, f"foto {rr.foto('-sem-mudar')}")
            return False
        rr.clicar_em(mudar)
        t = esperar(rr, lambda t: "salvarCaixaDaLoja" in u.geos(t))
        foto = rr.foto("-janelinha")
        atual = "A gaveta no Caixa 1 (este computador)"
        if not rr.clicar(atual):
            res.conferir("K7 a janelinha mostra a escolha atual (" + atual + ")", False, f"foto {foto}")
            return False
        time.sleep(1.0)
        if not rr.clicar("Desligado: cada computador com o seu caixa"):
            res.conferir("K7 a lista tem \"Desligado\"", False, f"foto {rr.foto('-lista')}")
            return False
        time.sleep(1.0)
        t = rr.textos()
        g = u.geos(t)
        if "salvarCaixaDaLoja" not in g:
            res.conferir("K7 o botão \"Salvar\" da janelinha", False, f"foto {rr.foto('-sem-salvar')}")
            return False
        rr.clicar_em(g["salvarCaixaDaLoja"])
        t = esperar(rr, lambda t: tem(t, "Caixa da loja toda desligado"))
        foto = rr.foto("-desligado")
        valor = banco(pasta, "SELECT valor FROM config WHERE chave = 'caixa_loja_gaveta'")
        res.conferir("K7 \"Desligado\" + Salvar desliga (a chave da loja fica vazia) e avisa",
                     bool(valor) and valor[0][0] == "" and tem(t, "Caixa da loja toda desligado"),
                     f"chave {valor}, foto {foto}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        for p in pastas:
            shutil.rmtree(p, ignore_errors=True)


if __name__ == "__main__":
    main()
