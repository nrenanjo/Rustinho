#!/usr/bin/env python3
"""016 T082 (pedido do proprietário, 09/12/2026, com a foto de Configurações > Caixas): o convite com a troca desligada.

Gerar o convite de um caixa novo com a troca de dados desligada dá o aviso "Ligue a troca de dados deste caixa antes de
aprovar um caixa novo". Antes, só o aviso: a pessoa tinha de achar sozinha onde ligar. Agora a luz da navegação guiada
acende no lugar certo:

  C1  com a caixinha "Trocar dados com os outros caixas" desmarcada: o aviso aparece e a luz acende na caixinha;
  C2  com a caixinha marcada mas ainda não salva: a luz acende no botão "Salvar sincronização";
  C3  nenhum TypeError/ReferenceError no registro.

A loja é criada pela tela (como no roteiro da Beta), porque o convite só existe num caixa aprovado na loja.

    python3 app/testes/telas_t082_convite_luz.py [pasta para as fotos]
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":96")
import telas_dev2_protocolo4 as d  # noqa: E402  (a loja criada pela tela e os auxiliares)
import telas_beta_t009 as t009  # noqa: E402  (esperar a loja virar a raiz)
import tela_virtual  # noqa: E402

u, base, tema = d.u, d.base, d.tema
TELA = d.TELA
AVISO = "Ligue a troca de dados deste caixa antes de aprovar um caixa novo"


def luzes(t):
    g = u.geos(t)
    return [v for n, v in g.items() if n == "luzGuia" or n.startswith("luzGuia_")]


def dentro(luz, alvo, folga=40):
    """A luz abraça o alvo: o centro do alvo fica dentro da luz, e a luz não passa muito dele."""
    lx, ly, lw, lh = luz
    ax, ay, aw, ah = alvo
    cx, cy = ax + aw / 2, ay + ah / 2
    return (lx <= cx <= lx + lw and ly <= cy <= ly + lh
            and lx >= ax - folga and ly >= ay - folga and lx + lw <= ax + aw + folga and ly + lh <= ay + ah + folga)


def gerar_convite(rr):
    """Clica em "Gerar convite" e confirma com a senha do gerente. True se a senha foi enviada."""
    if not d.abrir_assunto_caixas(rr, "Aprovar caixa novo"):
        return False
    d.esperar(rr, lambda t: d.tem_texto(t, "Gerar convite"))
    d.trazer_a_vista(rr, "Gerar convite")
    if not rr.clicar("Gerar convite"):
        return False
    t = d.esperar(rr, lambda x: d.tem_texto(x, "Senha do gerente"), 15)
    if not (d.tem_texto(t, "Senha do gerente") and d.clicar_abaixo(rr, "Senha do gerente")):
        return False
    d.digitar("12345678")
    return rr.clicar("Confirmar")


def roteiro(fotos, logs, conferir):
    loja = tempfile.mkdtemp(prefix="rustinho-t082-loja-")
    rr = None
    try:
        d.preparar_loja_pela_tela(loja, fotos, logs)
        if not t009.esperar_raiz(loja, fotos, logs):
            conferir("C1", "a loja virou a raiz", False, "a linha-raiz não apareceu em 90 s")
            return
        rr = u.Rustinho(loja, "TelaConfiguracoes", {"secao": "caixas"}, fotos, "t082")
        logs.append(rr.saida)
        rr.entrar("Ana")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Este caixa é aprovado na loja"), 30)
        # Desliga a troca pela tela (a loja foi criada com ela ligada).
        d.trazer_a_vista(rr, "Trocar dados com os outros caixas")
        rr.clicar("Trocar dados com os outros caixas")
        d.trazer_a_vista(rr, "Salvar sincronização")
        rr.clicar("Salvar sincronização")
        t = d.esperar(rr, lambda x: d.tem_texto(x, "Sincronização desligada"), 30)
        if not d.tem_texto(t, "Sincronização desligada"):
            conferir("C1", "a troca foi desligada pela tela", False, f"foto {rr.foto('-0-sem-desligar')}")
            return
        rr.dispensar_avisos()

        # C1: a caixinha desmarcada.
        if not gerar_convite(rr):
            conferir("C1", "o convite pede a senha do gerente", False, f"foto {rr.foto('-1-sem-senha')}")
            return
        t = d.esperar(rr, lambda x: d.tem_texto(x, AVISO) and luzes(x), 20)
        foto = rr.foto("-1-caixinha")
        g = u.geos(t)
        caixinha = g.get("syncLigado")
        ls = luzes(t)
        conferir("C1", "troca desligada: o aviso aparece e a luz acende na caixinha \"Trocar dados com os outros caixas\"",
                 d.tem_texto(t, AVISO) and caixinha is not None and any(dentro(luz, caixinha) for luz in ls),
                 f"aviso {d.tem_texto(t, AVISO)}; caixinha {caixinha}; luzes {ls}; foto {foto}")
        # O erro só sai ao clicar na própria pílula. C2 tem de produzir um novo aviso.
        conferir("C1", "o aviso sai ao clicar na pílula", rr.dispensar_avisos()
                 and not d.tem_texto(rr.textos(), AVISO), "")

        # C2: marcada, ainda não salva.
        d.trazer_a_vista(rr, "Trocar dados com os outros caixas")
        rr.clicar("Trocar dados com os outros caixas")
        time.sleep(0.5)
        if not gerar_convite(rr):
            conferir("C2", "o convite pede a senha do gerente", False, f"foto {rr.foto('-2-sem-senha')}")
            return
        t = d.esperar(rr, lambda x: d.tem_texto(x, AVISO) and luzes(x), 20)
        foto = rr.foto("-2-salvar")
        g = u.geos(t)
        salvar = g.get("salvarSync")
        ls = luzes(t)
        conferir("C2", "marcada sem salvar: a luz acende no botão \"Salvar sincronização\"",
                 d.tem_texto(t, AVISO) and salvar is not None and any(dentro(luz, salvar) for luz in ls),
                 f"aviso {d.tem_texto(t, AVISO)}; botão {salvar}; luzes {ls}; foto {foto}")
    finally:
        if rr is not None:
            rr.fechar()
        shutil.rmtree(loja, ignore_errors=True)


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t082-")
    os.makedirs(fotos, exist_ok=True)
    base.exigir_isolamento(TELA)
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    resultados, logs = {}, []

    def conferir(codigo, nome, certo, detalhe=""):
        resultados[codigo] = (bool(certo), nome, detalhe)

    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        try:
            roteiro(fotos, logs, conferir)
        except Exception as e:  # noqa: BLE001  (a falha conta como reprovação)
            conferir("C0", "o roteiro chegou ao fim", False, repr(e))
        erros = [e for caminho in logs for e in tema.erros_de_script(caminho)]
        conferir("C3", f"zero TypeError/ReferenceError em {len(logs)} registros", not erros, "; ".join(erros[:5]))
    finally:
        xvfb.terminate()
        xvfb.wait()
    reprovado = False
    for codigo in sorted(resultados):
        certo, nome, detalhe = resultados[codigo]
        print(f"  {'✔' if certo else '✘'} {codigo} {nome} — {detalhe}")
        reprovado |= not certo
    # Uma parada no meio deixa conferências sem rodar: elas contam como falha, nunca como acerto.
    completo = len(resultados) == 3 and "C0" not in resultados
    print("RESULTADO:", "REPROVADO" if reprovado or not completo else "APROVADO", f"; fotos em {fotos}")
    sys.exit(1 if reprovado or not completo else 0)


if __name__ == "__main__":
    main()
