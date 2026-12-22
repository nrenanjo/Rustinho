#!/usr/bin/env python3
"""016 T085 (pedido do proprietário, 09/12/2026): na ficha da peça, depois de salvar o que foi preenchido, o botão
"Salvar" vira "Nova peça", para cadastrar a próxima sem voltar à lista. O F2 continua só salvando (dono, 10/12:
"F2 só salvando").

Abre o Rustinho de verdade numa tela virtual, na ficha do "Filtro de óleo" (com preço), como gerente (Ana). Confere:

  N1  ao abrir, o botão é "Salvar" e não existe "Nova peça";
  N2  digitou no nome: continua "Salvar"; o F2 salva (o nome novo fica no banco) e o botão vira "Nova peça", sem a
      dica "F2";
  N7  com "Nova peça" no botão, o F2 não abre a ficha em branco: a ficha salva continua (dono, 10/12);
  N3  digitou de novo depois de salvar: volta a ser "Salvar"; o 1º clique nele salva, e um 2º clique ~0,7 s depois,
      no lugar onde o "Nova peça" acabou de aparecer (com o aviso no alto), não abre a ficha em branco (revisão
      Sonnet); o intervalo é medido, e fora de [0,5 s; 0,9 s] o N3 é inconclusivo, nunca aprovado;
  N4  o clique em "Nova peça" abre a ficha em branco (título "Nova peça", botão "Salvar", sem o nome da peça salva),
      no lugar da salva (TESTE_PILHA igual), e a peça salva continua no banco com o nome novo;
  N5  nenhum TypeError/ReferenceError no registro.

    python3 app/testes/telas_nova_peca_t085.py [pasta para as fotos]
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
NOME = "Filtro de óleo"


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


def limpos(t):
    return [s for _, _, s in t if not s.startswith(("GEO:", "RET:", "TOQUE:", "TESTE_", "TITULO:", "ROLAGEM:"))]


def pilha(t):
    for _, _, s in t:
        if s.startswith("TESTE_PILHA:"):
            return int(s.split(":", 1)[1])
    return None


def posicoes(t, texto):
    return [(x, y) for x, y, s in t if s == texto]


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t085-")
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
    res.conferir("N5 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio deixa as conferências seguintes sem rodar: contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def digitar_no_nome(rr, t, atual, acrescimo):
    # O nome aparece no título e no campo: o campo é o mais baixo.
    lugares = sorted(posicoes(t, atual), key=lambda p: p[1])
    if not lugares:
        return False
    px, py = rr.ponto(*lugares[-1])
    base.xdo("mousemove", str(px), str(py), "click", "1")
    time.sleep(0.4)
    base.xdo("key", "End")
    base.xdo("type", "--delay", "60", acrescimo)
    time.sleep(1.0)
    return True


def rodar(res, fotos):
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-t085-")
    rr = None
    try:
        filtro, _, _ = base.montar_loja(pasta)
        rr = u.Rustinho(pasta, "TelaPeca", {"produtoId": filtro}, fotos, "t085")
        rr.entrar("Ana")
        time.sleep(2.5)
        t = esperar(rr, lambda t: "Salvar" in limpos(t) and NOME in limpos(t))
        foto = rr.foto("-1-aberta")
        res.conferir("N1 ao abrir, o botão é \"Salvar\" e não há \"Nova peça\"",
                     "Salvar" in limpos(t) and "Nova peça" not in limpos(t), f"foto {foto}")
        # Revisão Sonnet (achado 1): prova de que a dica "F2" aparece no "Salvar"; sem ela, a falta de "F2" no N2 não
        # distinguiria "tirada" de "nunca desenhada".
        res.conferir("N1 o \"Salvar\" mostra a dica \"F2\"", "F2" in limpos(t), f"foto {foto}")

        nome1 = NOME + " A"
        if not digitar_no_nome(rr, t, NOME, " A"):
            res.conferir("N2 achar o campo do nome", False, f"foto {foto}")
            return
        t = rr.textos()
        foto = rr.foto("-2-digitou")
        res.conferir("N2 depois de digitar, ainda é \"Salvar\"",
                     "Salvar" in limpos(t) and "Nova peça" not in limpos(t), f"foto {foto}")
        p0 = pilha(t)
        base.xdo("key", "F2")
        t = esperar(rr, lambda t: "Nova peça" in limpos(t))
        foto = rr.foto("-3-salvou")
        gravado = banco(pasta, "SELECT nome FROM produto WHERE id = ?", filtro)[0][0]
        res.conferir("N2 o F2 salvou e o botão virou \"Nova peça\"",
                     gravado == nome1 and "Nova peça" in limpos(t) and "Salvar" not in limpos(t),
                     f"banco {gravado!r}, foto {foto}")
        res.conferir("N2 o \"Nova peça\" não mostra a dica \"F2\" (o F2 só salva)",
                     "F2" not in limpos(t), f"foto {foto}")

        # N7 (dono, 10/12: "F2 só salvando"): com "Nova peça" no botão, o F2 não troca a ficha.
        time.sleep(1.0)
        base.xdo("key", "F2")
        time.sleep(1.5)
        t = rr.textos()
        foto = rr.foto("-4-f2-com-nova-peca")
        res.conferir("N7 F2 com \"Nova peça\" no botão não abre a ficha em branco",
                     nome1 in limpos(t) and "Nova peça" in limpos(t) and pilha(t) == p0,
                     f"pilha {p0} -> {pilha(t)}, foto {foto}")

        # N3 (revisão Sonnet, achado 2 da 1ª revisão e achados 1, 2 e 4 da 2ª): o 1º clique no "Salvar" salva; um 2º
        # clique logo depois, no lugar onde o "Nova peça" acabou de aparecer, não abre a ficha em branco.
        # - O 1º clique salva, o aviso "Alterações salvas." aparece e as telas descem (~68 px); durante ~440 ms o
        #   clique é descartado (Main, cliqueDescartado). Com o 2º clique no mesmo ponto, a variante sem a guarda
        #   passava (t085c, t085d).
        # - Por isso o lugar do "Nova peça" é lido 0,25 s depois do 1º clique, com o aviso já à vista (a descida dura
        #   140 ms), e o 2º clique sai ~0,70 s depois do 1º: fora do bloqueio da descida e dentro da guarda de 1 s do
        #   novaPeca().
        # - O intervalo real entre os cliques é medido. Fora de [0,5 s; 0,9 s] (máquina lenta), a tentativa não decide
        #   e é repetida uma vez; se repetir, é INCONCLUSIVO por tempo, que conta como falha, nunca como acerto.
        atual = nome1
        for tentativa, letra in enumerate("BC", 1):
            novo = atual + letra
            if not digitar_no_nome(rr, t, atual, letra):
                res.conferir("N3 achar o campo do nome depois de salvar", False, f"foto {foto}")
                return
            # O "Salvar" é lido com a tela parada: sem o aviso (ele some sozinho em 3 s) e fora do bloqueio de clique.
            esperar(rr, lambda t: "Salvar" in limpos(t) and "Alterações salvas." not in limpos(t))
            t = rr.textos_para_clicar()
            foto = rr.foto(f"-5-mudou-de-novo-{tentativa}")
            res.conferir(f"N3 ({tentativa}) mudou depois de salvar: volta a ser \"Salvar\", sem o aviso no alto",
                         "Salvar" in limpos(t) and "Nova peça" not in limpos(t)
                         and "Alterações salvas." not in limpos(t), f"foto {foto}")
            salvar = posicoes(t, "Salvar")
            if not salvar:
                res.conferir("N3 achar o \"Salvar\"", False, f"foto {foto}")
                return
            px, py = rr.ponto(*salvar[0])
            base.xdo("mousemove", str(px), str(py), "click", "1")
            t0 = time.monotonic()
            time.sleep(0.25)
            t = rr.textos()
            nova = posicoes(t, "Nova peça")
            if not ("Alterações salvas." in limpos(t) and nova):
                foto = rr.foto(f"-6-sem-aviso-{tentativa}")
                res.conferir("N3 depois do 1º clique, o aviso e o \"Nova peça\" estão à vista (a posição medida é a "
                             "do aviso)", False, f"foto {foto}")
                return
            qx, qy = rr.ponto(*nova[0])
            time.sleep(max(0.0, t0 + 0.70 - time.monotonic()))
            base.xdo("mousemove", str(qx), str(qy), "click", "1")
            intervalo = time.monotonic() - t0
            atual = novo
            t = esperar(rr, lambda t: "Nova peça" in limpos(t))
            time.sleep(1.5)
            t = rr.textos()
            print(f"MEDIDA N3 ({tentativa}): 2º clique {intervalo:.3f} s depois do 1º", flush=True)
            if 0.5 <= intervalo <= 0.9:
                break
            # Fora da janela, um 2º clique tardio pode ter aberto a ficha em branco (é o certo depois de 1 s): então
            # não há como repetir, e o resultado também é inconclusivo, nunca acerto.
            if tentativa == 2 or novo not in limpos(t):
                res.conferir("N3 o 2º clique saiu entre 0,5 s e 0,9 s depois do 1º",
                             False, f"INCONCLUSIVO por tempo (máquina lenta): {intervalo:.3f} s na tentativa "
                                    f"{tentativa}, foto {rr.foto(f'-6-fora-do-tempo-{tentativa}')}")
                return
        nome2 = atual
        gravado = banco(pasta, "SELECT nome FROM produto WHERE id = ?", filtro)[0][0]
        foto = rr.foto("-6-dois-cliques")
        res.conferir("N3 o 1º clique salvou e o 2º, no \"Nova peça\" recém-aparecido, não trocou a ficha",
                     gravado == nome2 and nome2 in limpos(t) and "Nova peça" in limpos(t) and pilha(t) == p0,
                     f"banco {gravado!r}, pilha {p0} -> {pilha(t)}, intervalo {intervalo:.3f} s, foto {foto}")

        # N4: o pedido do dono é o botão; clicar nele troca a ficha (sem empilhar) por uma em branco.
        # O aviso "Alterações salvas." conta 4 s (T051); quando sai, as telas sobem e o clique é descartado por
        # ~440 ms (Main.cliqueDescartado). O clique espera o aviso sair e a tela parar, como faria quem usa.
        esperar(rr, lambda t: "Alterações salvas." not in limpos(t))
        time.sleep(0.8)
        rr.clicar("Nova peça")
        t = esperar(rr, lambda t: "Salvar" in limpos(t) and nome2 not in limpos(t))
        foto = rr.foto("-7-ficha-em-branco")
        gravado = banco(pasta, "SELECT nome FROM produto WHERE id = ?", filtro)[0][0]
        res.conferir("N4 o clique em \"Nova peça\" abriu a ficha em branco (título \"Nova peça\", botão \"Salvar\")",
                     "Salvar" in limpos(t) and "Nova peça" in limpos(t) and nome2 not in limpos(t)
                     and gravado == nome2,
                     f"banco {gravado!r}, foto {foto}")
        res.conferir("N4 a ficha em branco tomou o lugar da salva (a pilha de telas não cresceu)",
                     pilha(t) == p0 and p0 is not None, f"pilha {p0} -> {pilha(t)}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(pasta, ignore_errors=True)


if __name__ == "__main__":
    main()
