#!/usr/bin/env python3
"""016 T074 (pedido do proprietário, 09/12/2026, noite; D-T074 e D-T074b): "A janela de unidades de medida não tem
botão de apagar as unidades".

Abre o Rustinho de verdade numa tela virtual, pelo caminho de verdade (Peças → a peça → Unidade), como gerente (Ana; a
senha do gerente para quem não é gerente é conferida no teste do núcleo, t074_...). Confere:

  A1  cada cartão de unidade tem a lixeira, menos a UN (que o núcleo não apaga);
  A2  a lixeira da ZZ (nenhuma peça usa) abre a confirmação "Nenhuma peça usa a unidade ZZ"; "Apagar" apaga, e a ZZ
      sai da janelinha e do banco;
  A3  a lixeira da MQQ (1 peça usa) abre a confirmação "1 peça usa a unidade MQQ" com os cartões da unidade que fica
      no lugar;
      sem escolher, "Apagar" não faz nada; escolhendo a PC, "Apagar" passa a peça para a PC e apaga a MQQ;
  A4  nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_apagar_unidade_t074.py [pasta para as fotos]
"""

import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":96")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA

DADOS = """
INSERT INTO unidade (sigla, descricao, fracionada) VALUES ('ZZ', 'Unidade sem uso', 0);
INSERT INTO unidade (sigla, descricao, fracionada) VALUES ('MQQ', 'Metro quadrado quebrado', 1);
INSERT INTO produto (id, codigo, nome, unidade, ativo, tipo, criado_em, atualizado_em, dispositivo)
  VALUES ('t074-mqq', 'T074MQQ', 'Lona de teste', 'MQQ', 1, 'produto', '2026-01-01T00:00:00Z',
          '2026-01-01T00:00:00Z', 'teste');
"""


def banco(pasta, sql, *args):
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"))
    try:
        return c.execute(sql, args).fetchall()
    finally:
        c.close()


def esperar(rr, cond, segundos=8.0):
    fim = time.monotonic() + segundos
    while True:
        # A troca de janelinha já expõe o botão enquanto o abismo ainda
        # descarta cliques. Só interagir quando a tela puder recebê-los.
        t = rr.textos_para_clicar()
        if cond(t) and (0, 0, "TESTE_CLIQUE_DESCARTADO:0") in t:
            return t
        if time.monotonic() > fim:
            raise AssertionError("A tela de unidades não chegou ao estado esperado com os cliques liberados.")
        time.sleep(0.4)


def textos_limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def a_vista(g, nome):
    """A lixeira inteira dentro da parte visível da lista (a rolagem `unidadesGrupos`)."""
    if nome not in g or "unidadesGrupos" not in g:
        return False
    _, y, _, h = g[nome]
    _, ly, _, lh = g["unidadesGrupos"]
    return y >= ly and y + h <= ly + lh


def rolar_ate(rr, nome, vezes=12):
    """Como quem usa: a roda do mouse sobre a lista até a lixeira ficar à vista. Devolve os textos."""
    t = rr.textos()
    for _ in range(vezes):
        g = u.geos(t)
        if a_vista(g, nome) or "unidadesGrupos" not in g:
            return t
        x, y, w, h = g["unidadesGrupos"]
        px, py = rr.ponto(x + w / 2, y + h / 2)
        # Para baixo (5) se a lixeira está abaixo da parte visível; para cima (4) se está acima.
        roda = "4" if nome in g and g[nome][1] < y else "5"
        base.xdo("mousemove", str(px), str(py), "click", roda)
        time.sleep(0.4)
        t = rr.textos()
    return t


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t074-")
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
    res.conferir("A4 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio (return) deixa as conferências seguintes sem rodar: elas contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def rodar(res, fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t074-")
    rr = None
    try:
        base.montar_loja(pasta)
        tema.por_fora(pasta, DADOS)
        rr = u.Rustinho(pasta, "TelaPecas", {"buscaInicial": "Filtro de óleo"}, fotos, "t074")
        rr.entrar("Ana")
        time.sleep(1.5)
        base.xdo("key", "Return")
        time.sleep(2.5)
        t = u.abrir_seletor(rr, res, "t074")
        if t is None:
            rr.foto("-falha")
            return
        g = u.geos(t)
        foto = rr.foto("-seletor")
        res.conferir("A1 a ZZ e a MQQ têm a lixeira; a UN não tem",
                     "apagarUnidade_ZZ" in g and "apagarUnidade_MQQ" in g and "apagarUnidade_UN" not in g
                     and "unidade_UN" in g, f"foto {foto}")
        if "apagarUnidade_ZZ" not in g:
            return
        # A1b: nenhum ícone de lixeira desenhado fora da lista (o vazamento do desenho por software).
        res.conferir("A1b só as lixeiras dentro da parte visível da lista são desenhadas",
                     not any(n.startswith("iconeLixeira_") and not a_vista(g, n) for n in g),
                     ", ".join(n for n in g if n.startswith("iconeLixeira_") and not a_vista(g, n)))
        # A2: ZZ, sem uso (fica embaixo: rolar até ela).
        g = u.geos(rolar_ate(rr, "apagarUnidade_ZZ"))
        res.conferir("A2 rolando a lista, a lixeira da ZZ fica à vista", a_vista(g, "apagarUnidade_ZZ"),
                     f"foto {rr.foto('-zz-a-vista')}")
        rr.clicar_em(g["apagarUnidade_ZZ"])
        t = esperar(rr, lambda t: "confirmarApagarUnidade" in u.geos(t))
        foto = rr.foto("-confirma-zz")
        tx = textos_limpos(t)
        res.conferir("A2 a confirmação diz que nenhuma peça usa a ZZ",
                     any("Nenhuma peça usa a unidade ZZ" in s for s in tx), f"foto {foto}")
        g = u.geos(t)
        if "confirmarApagarUnidade" in g:
            rr.clicar_em(g["confirmarApagarUnidade"])
        t = esperar(rr, lambda t: "unidade_ZZ" not in u.geos(t) and "confirmarApagarUnidade" not in u.geos(t))
        g = u.geos(t)
        res.conferir("A2 a ZZ saiu da janelinha e do banco, e a confirmação fechou",
                     "unidade_ZZ" not in g and "confirmarApagarUnidade" not in g and "unidade_PC" in g
                     and banco(pasta, "SELECT COUNT(*) FROM unidade WHERE sigla = 'ZZ'")[0][0] == 0,
                     f"foto {rr.foto('-zz-apagada')}")
        # A3: MQQ, usada por 1 peça.
        g = u.geos(rolar_ate(rr, "apagarUnidade_MQQ"))
        if not a_vista(g, "apagarUnidade_MQQ"):
            res.conferir("A3 a lixeira da MQQ fica à vista", False, f"foto {rr.foto('-mqq-fora')}")
            return
        rr.clicar_em(g["apagarUnidade_MQQ"])
        t = esperar(rr, lambda t: "substituta_PC" in u.geos(t))
        foto = rr.foto("-confirma-mqq")
        g = u.geos(t)
        tx = textos_limpos(t)
        res.conferir("A3 a confirmação diz que 1 peça usa a MQQ e mostra os cartões da que fica no lugar",
                     any("1 peça usa a unidade MQQ" in s for s in tx) and "substituta_PC" in g and "substituta_MQQ" not in g,
                     f"foto {foto}")
        if "confirmarApagarUnidade" in g:
            rr.clicar_em(g["confirmarApagarUnidade"])
            time.sleep(1.2)
        res.conferir("A3 sem escolher a unidade, \"Apagar\" não apaga",
                     banco(pasta, "SELECT COUNT(*) FROM unidade WHERE sigla = 'MQQ'")[0][0] == 1
                     and banco(pasta, "SELECT unidade FROM produto WHERE id = 't074-mqq'")[0][0] == "MQQ")
        if "substituta_PC" in g:
            rr.clicar_em(g["substituta_PC"])
            time.sleep(0.6)
            g = u.geos(rr.textos())
            if "confirmarApagarUnidade" in g:
                rr.clicar_em(g["confirmarApagarUnidade"])
        t = esperar(rr, lambda t: "unidade_MQQ" not in u.geos(t))
        res.conferir("A3 escolhendo a PC, a peça passa para a PC e a MQQ sai da janelinha e do banco",
                     "unidade_MQQ" not in u.geos(t)
                     and banco(pasta, "SELECT COUNT(*) FROM unidade WHERE sigla = 'MQQ'")[0][0] == 0
                     and banco(pasta, "SELECT unidade FROM produto WHERE id = 't074-mqq'")[0][0] == "PC",
                     f"foto {rr.foto('-mqq-apagada')}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
