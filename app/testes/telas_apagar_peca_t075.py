#!/usr/bin/env python3
"""016 T075 (pedido do proprietário, 09/12/2026, decisão "Some de tudo"): apagar uma peça, com a lixeira ao lado da
"Etiqueta", a confirmação e a senha do gerente.

Abre o Rustinho de verdade numa tela virtual, na ficha da peça, como gerente (Ana; a senha do
gerente para quem não é gerente é conferida no teste do núcleo, t075_...). Confere:

  B1  a ficha da peça salva tem o botão "Apagar" na mesma linha da "Etiqueta", logo depois dela;
  B2  "Apagar" abre a confirmação com o nome da peça; "Apagar" na confirmação apaga: a peça nunca usada sai do banco,
      o aviso "Peça … apagada." aparece e a ficha fecha;
  B3  a ficha de uma peça apagada (aberta pelo link da história) mostra o aviso de peça apagada e não tem "Apagar",
      "Etiqueta" nem "Salvar"; digitar no nome não muda nada ("Não salvo" e "Guardado às" não aparecem);
  B4  nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_apagar_peca_t075.py [pasta para as fotos]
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
NOME = "Correia dentada T075"
APAGADA = "Junta antiga T075"

DADOS = f"""
INSERT INTO produto (id, codigo, nome, unidade, ativo, tipo, criado_em, atualizado_em, dispositivo)
  VALUES ('t075-nova', 'T075NOVA', '{NOME}', 'UN', 1, 'produto', '2026-01-01T00:00:00Z',
          '2026-01-01T00:00:00Z', 'teste');
INSERT INTO produto (id, codigo, nome, unidade, ativo, tipo, criado_em, atualizado_em, dispositivo)
  VALUES ('t075-apagada', 'T075AP', '{APAGADA}', 'UN', 0, 'produto', '2026-01-01T00:00:00Z',
          '2026-01-01T00:00:00Z', 'teste');
INSERT INTO produto_apagado (produto_id, em, por) VALUES ('t075-apagada', '2026-12-09T00:00:00Z', NULL);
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
        t = rr.textos_para_clicar()
        if cond(t) or time.monotonic() > fim:
            return t
        time.sleep(0.4)


def textos_limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def posicoes(t, texto):
    return [(x, y) for x, y, s in t if s == texto]


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t075-")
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
    res.conferir("B4 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio (return) deixa as conferências seguintes sem rodar: elas contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def rodar(res, fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t075-")
    rr = None
    try:
        base.montar_loja(pasta)
        tema.por_fora(pasta, DADOS)
        # B1 e B2: a peça nunca usada, aberta pela ficha (a peça gravada por fora não tem o índice da busca, que só o
        # núcleo monta ao salvar; a ficha abre pelo id, como o link da história).
        rr = u.Rustinho(pasta, "TelaPeca", {"produtoId": "t075-nova"}, fotos, "t075")
        rr.entrar("Ana")
        time.sleep(2.5)
        t = esperar(rr, lambda t: "Etiqueta" in textos_limpos(t))
        g = u.geos(t)
        foto = rr.foto("-ficha")
        etiqueta = posicoes(t, "Etiqueta")
        botao = g.get("botaoApagarPeca")
        res.conferir("B1 a ficha tem o botão \"Apagar\" na linha da \"Etiqueta\", logo depois dela",
                     # O Botao escreve o texto duas vezes (a medida e o desenho): todas na linha do "Apagar", antes dele.
                     botao is not None and len(etiqueta) >= 1
                     and all(abs((botao[1] + botao[3] / 2) - y) <= 4 and botao[0] > x for x, y in etiqueta),
                     f"apagar {botao}, etiqueta {etiqueta}, foto {foto}")
        # 016 T084 (dono, 09/12): "só a lixeira é suficiente, assim o botão pode ser menor".
        res.conferir("T084 a lixeira não tem texto e é pequena (quadrada, até 48 px)",
                     botao is not None and botao[2] <= 48 and abs(botao[2] - botao[3]) <= 4
                     and not any(abs(y - (botao[1] + botao[3] / 2)) <= 4 for _, y in posicoes(t, "Apagar")),
                     f"apagar {botao}, textos Apagar {posicoes(t, 'Apagar')}, foto {foto}")
        if botao is None:
            return
        rr.clicar_em(botao)
        t = esperar(rr, lambda t: any(s.startswith("Apagar " + NOME) for s in textos_limpos(t)))
        foto = rr.foto("-confirma")
        res.conferir("B2 a confirmação pergunta \"Apagar " + NOME + "?\"",
                     any(s == "Apagar " + NOME + "?" for s in textos_limpos(t)), f"foto {foto}")
        # O "Apagar" da confirmação: o que não está na linha do cabeçalho.
        outros = [p for p in posicoes(t, "Apagar") if abs(p[1] - (botao[1] + botao[3] / 2)) > 20]
        if not outros:
            res.conferir("B2 a confirmação tem o botão \"Apagar\"", False, f"foto {foto}")
            return
        px, py = rr.ponto(*outros[0])
        base.xdo("mousemove", str(px), str(py), "click", "1")
        t = esperar(rr, lambda t: "botaoApagarPeca" not in u.geos(t)
                    and any(s.startswith("Peça " + NOME + " apagada") for s in textos_limpos(t)))
        foto = rr.foto("-apagada")
        res.conferir("B2 a peça nunca usada saiu do banco, com o aviso, e a ficha fechou",
                     banco(pasta, "SELECT COUNT(*) FROM produto WHERE id = 't075-nova'")[0][0] == 0
                     and "botaoApagarPeca" not in u.geos(t)
                     and any(s.startswith("Peça " + NOME + " apagada") for s in textos_limpos(t)),
                     f"foto {foto}")
        rr.fechar()
        rr = None
        # B3: a ficha de uma peça apagada (o link da história abre a ficha pelo id).
        rr = u.Rustinho(pasta, "TelaPeca", {"produtoId": "t075-apagada"}, fotos, "t075b")
        rr.entrar("Ana")
        time.sleep(2.5)
        t = esperar(rr, lambda t: "notaApagada" in u.geos(t))
        g = u.geos(t)
        tx = textos_limpos(t)
        foto = rr.foto("-ficha-apagada")
        res.conferir("B3 a ficha da peça apagada avisa e não tem \"Apagar\", \"Etiqueta\" nem \"Salvar\"",
                     "notaApagada" in g and "botaoApagarPeca" not in g
                     and "Etiqueta" not in tx and "Salvar" not in tx and APAGADA in tx,
                     f"foto {foto}")
        nome = posicoes(t, APAGADA)
        if nome:
            px, py = rr.ponto(*nome[0])
            base.xdo("mousemove", str(px), str(py), "click", "1")
            time.sleep(0.4)
            base.xdo("type", "xyz")
            time.sleep(1.0)
        t = rr.textos()
        res.conferir("B3 digitar no nome da peça apagada não muda nada",
                     bool(nome) and "Não salvo" not in textos_limpos(t)
                     and not any(x.startswith("Guardado às") for x in textos_limpos(t))
                     and banco(pasta, "SELECT nome FROM produto WHERE id = 't075-apagada'")[0][0] == APAGADA,
                     f"foto {rr.foto('-digitou')}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
