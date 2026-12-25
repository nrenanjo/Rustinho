#!/usr/bin/env python3
"""016 T088 (10/12/2026): o "Receber" do crediário também leva ao Caixa, como o da venda (T086).

Regra "conduz, não reclama" (06/12) e o pedido do proprietário na T086: "o botão de "Receber" deve conduzir até a tela
do caixa através da navegação contextual guiada". Antes, na tela Receber (crediário), "Receber tudo" abria a janelinha
de pagamento mesmo com o caixa fechado, e só no fim o Rustinho recusava ("Abra o caixa antes de receber.").

Abre o Rustinho de verdade numa tela virtual, como Ana (gerente), na tela Receber do Zé da Oficina, com uma dívida:

  G1  com o caixa deste computador FECHADO, "Receber tudo" leva ao Caixa, com a orientação da guia ("Abra o caixa para
      receber") e o troco aceso; a janelinha de pagamento não abre por cima de nada;
  G2  digitar o troco e Enter abre o caixa (gravado, com o troco) e volta ao Receber: o pagamento abre sozinho
      ("Receber de Zé da Oficina");
  G3  noutra loja, no Caixa a seta desiste: volta ao Receber, sem caixa aberto e sem a janelinha de pagamento, e a
      faixa diz que ainda falta abrir o caixa;
  G4  fora da gaveta (o caixa da loja é de outro computador e não abriu): só o aviso calmo, sem guia e sem Caixa;
  G5  com o caixa aberto, "Receber tudo" abre o pagamento direto, sem guia;
  G6  nenhum TypeError/ReferenceError no registro;
  G7  com uma parcela marcada ("Receber escolhidas"), a guia volta com o pagamento só dela.
  Não há caso "tocar no Receber com outra janelinha aberta": o escudo do Main barra o clique na tela de trás, e a
  janelinha é modal e prende o foco, então o Enter não chega ao botão. O caminho raro da janelinha aberta quando a guia
  volta do Caixa (o pagamento abre assim que ela fechar) está em qml_t019_alteracoes (test_receber_volta_do_caixa).

    python3 app/testes/telas_receber_guia_t088.py [pasta para as fotos]
"""

import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
os.environ.setdefault("RUSTINHO_TELA", ":96")
import telas_d09 as base  # noqa: E402
import telas_unidades as u  # noqa: E402  (fixa a TELA pela RUSTINHO_TELA)
import telas_tema_0918 as tema  # noqa: E402
import telas_caixa_loja_t076 as t076  # noqa: E402
import telas_receber_guia_t086 as t086  # noqa: E402
import tela_virtual  # noqa: E402

TELA = base.TELA
esperar, tem, tem_parte, abertos = t086.esperar, t086.tem, t086.tem_parte, t086.abertos
DIVIDA = """
    INSERT INTO conta_receber (id, cliente_id, descricao, valor, vencimento, criado_em, dispositivo)
      SELECT 'cr-t088-1', id, 'Caderno', 5000, date('now'), strftime('%Y-%m-%dT%H:%M:%SZ', 'now'),
             (SELECT valor FROM config WHERE chave = 'dispositivo_id')
        FROM pessoa WHERE nome = 'Zé da Oficina';
"""


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t088-")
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
    res.conferir("G6 nenhum TypeError/ReferenceError no registro", not erros, ", ".join(erros))
    # Uma parada no meio (return) deixa as conferências seguintes sem rodar: elas contam como falha, nunca como acerto.
    if not completo:
        res.falhas.append("o roteiro parou no meio: as conferências seguintes não rodaram")
    print(f"\n{res.ok} conferências certas, {len(res.falhas)} com falha. Fotos em {fotos}")
    for f in res.falhas:
        print("  ✘ " + f)
    print("RESULTADO:", "APROVADO" if not res.falhas else "REPROVADO")
    sys.exit(0 if not res.falhas else 1)


def receber_do_ze(pasta, fotos, nome, sql):
    base.montar_loja(pasta)
    tema.por_fora(pasta, sql + DIVIDA)
    ze = base.sqlite3.connect(os.path.join(pasta, "rustinho.db")).execute(
        "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'").fetchone()[0]
    rr = u.Rustinho(pasta, "TelaReceber", {"clienteInicial": ze}, fotos, nome)
    rr.entrar("Ana")
    return rr


def seta_parada(rr, segundos=8.0):
    """A seta só depois de parar: a faixa da guia chega por cima e empurra a tela para baixo (a seta sai de y=30
    para y=142). Clicar na posição de antes do empurrão erra a seta (tel88a, G3 reprovou 2× sem carga)."""
    fim = time.monotonic() + segundos
    antes = None
    while True:
        t = rr.textos()
        seta = u.geos(t).get("setaDeRetorno")
        if seta is not None and seta == antes and "cartaoNotificacao" in u.geos(t):
            return t, seta
        if time.monotonic() > fim:
            return t, seta
        antes = seta
        time.sleep(0.6)


# A primeira parcela da venda do Zé (o G2 prova que ela aparece quando nada foi escolhido; o G7, que some).
VENDA = "Venda 3 · Caixa 1 · 1/2 (vence"


def parado(t):
    """O movimento e a chegada do destaque acabaram (é no fim da chegada que o cursor entra no troco)."""
    return any(s == "TESTE_MOVIMENTO_ATIVO:0" for *_, s in t)


def abrir_o_caixa(rr):
    """No Caixa guiado: espera o destaque chegar (no lugar de um tempo fixo, revisão Sonnet da T088, item a), digita o
    troco de 50 e confirma com Enter."""
    esperar(rr, parado, 8)
    time.sleep(0.3)
    base.xdo("type", "--delay", "80", "50")
    time.sleep(0.5)
    base.xdo("key", "Return")


def marcar_parcela(rr, t, texto):
    """Toca na caixinha de marcar da linha de parcela cujo título é `texto` (ela fica à esquerda do título, 12 de
    espaço + 30 de largura). Devolve se achou a linha. O título é um TextoComFim ("Caderno  ·  1/1", com o número da
    parcela sempre inteiro), que só a linha da parcela usa (qml_receber_muitas, test_titulo_para_quem_le)."""
    for *_, s in t:
        if s.startswith("RET:") and s.endswith("|TextoComFim|" + texto):
            x, y, w, h = (float(v) for v in s[4:].split("|")[0].split(",")[:4])
            rr.clicar_em((x - 12 - 30, y + h / 2 - 15, 30, 30))
            return True
    return False


def pedir_receber(rr, res, rotulo):
    """Espera a dívida do Zé na tela e toca em "Receber tudo"; devolve se tocou (a falha já fica conferida)."""
    t = esperar(rr, lambda t: tem(t, "Receber tudo"), 20)
    if not tem(t, "Receber tudo"):
        res.conferir(rotulo + " a tela Receber abriu com a dívida do Zé", False, f"foto {rr.foto('-sem-divida')}")
        return False
    time.sleep(0.8)
    if not rr.clicar("Receber tudo"):
        res.conferir(rotulo + " o botão \"Receber tudo\" na tela", False, f"foto {rr.foto('-sem-botao')}")
        return False
    return True


def rodar(res, fotos):
    rr = None
    pastas = []

    def nova():
        p = tempfile.mkdtemp(prefix="rustinho-loja-t088-")
        pastas.append(p)
        return p

    try:
        # ---------- G1 e G2: conduzido ao Caixa, abre e volta para receber ----------
        pasta = nova()
        rr = receber_do_ze(pasta, fotos, "t088a", t086.FECHAR_ESTE)
        if not pedir_receber(rr, res, "G1"):
            return False
        t = esperar(rr, lambda t: tem(t, "Abrir o caixa") and "luzGuia" in u.geos(t))
        foto = rr.foto("-caixa-guiado")
        res.conferir("G1 o \"Receber tudo\" leva ao Caixa com a orientação da guia e o troco aceso, sem a janelinha "
                     "de pagamento", tem(t, "Abrir o caixa") and tem(t, "Abra o caixa para receber")
                     and "luzGuia" in u.geos(t) and not tem(t, "Receber de"), f"foto {foto}")
        if not tem(t, "Abrir o caixa"):
            return False
        abrir_o_caixa(rr)
        t = esperar(rr, lambda t: tem(t, "Receber de"))
        foto = rr.foto("-recebendo")
        caixa = abertos(pasta)
        res.conferir("G2 abrir o caixa volta ao Receber e o pagamento abre sozinho, com a dívida do Zé",
                     caixa == [(5000,)] and tem(t, "Receber de Zé da Oficina") and not tem(t, "Abrir o caixa")
                     # Controle do G7: sem parcela escolhida, a parcela da venda entra no pagamento.
                     and tem_parte(t, VENDA) and tem_parte(t, "Quita tudo"),
                     f"caixa no banco {caixa}, foto {foto}")
        rr.fechar()
        rr = None

        # ---------- G3: a seta desiste ----------
        pasta = nova()
        rr = receber_do_ze(pasta, fotos, "t088b", t086.FECHAR_ESTE)
        if not pedir_receber(rr, res, "G3"):
            return False
        t = esperar(rr, lambda t: tem(t, "Abrir o caixa") and "luzGuia" in u.geos(t))
        rr.foto("-caixa-guiado")
        if not tem(t, "Abrir o caixa"):
            res.conferir("G3 o \"Receber tudo\" leva ao Caixa", False, f"foto {rr.foto('-sem-caixa')}")
            return False
        t, seta = seta_parada(rr)
        if seta is not None:
            rr.clicar_em(seta)
        else:
            base.xdo("key", "Escape")
        t = esperar(rr, lambda t: tem(t, "A operação ainda não foi concluída"))
        time.sleep(1.0)
        t = rr.textos()
        foto = rr.foto("-desistiu")
        caixa = abertos(pasta)
        res.conferir("G3 a seta desiste: volta ao Receber, sem caixa aberto e sem o pagamento, e a faixa diz o que falta",
                     caixa == [] and tem(t, "A operação ainda não foi concluída") and tem_parte(t, "Falta abrir o caixa")
                     and tem(t, "Receber tudo") and not tem(t, "Receber de") and not tem(t, "Abrir o caixa"),
                     f"caixa no banco {caixa}, {'pela seta' if seta else 'pelo Esc (seta sem nome)'}, foto {foto}")
        rr.fechar()
        rr = None

        # ---------- G4: fora da gaveta, só o aviso ----------
        pasta = nova()
        rr = receber_do_ze(pasta, fotos, "t088c", t076.LOJA_FORA_FECHADA)
        if not pedir_receber(rr, res, "G4"):
            return False
        time.sleep(2.5)
        t = rr.textos()
        foto = rr.foto("-fora-da-gaveta")
        res.conferir("G4 fora da gaveta: o Receber avisa que o caixa da loja não abriu, sem guia, sem Caixa e sem o "
                     "pagamento", tem(t, "O caixa da loja ainda não foi aberto no Caixa 2")
                     and not tem(t, "Abra o caixa para receber") and "luzGuia" not in u.geos(t)
                     and not tem(t, "Abrir o caixa") and not tem(t, "Receber de") and abertos(pasta) == [],
                     f"foto {foto}")
        rr.fechar()
        rr = None

        # ---------- G5: caixa aberto, o pagamento abre direto ----------
        pasta = nova()
        rr = receber_do_ze(pasta, fotos, "t088d", "")
        if not pedir_receber(rr, res, "G5"):
            return False
        t = esperar(rr, lambda t: tem(t, "Receber de"))
        foto = rr.foto("-aberto")
        res.conferir("G5 com o caixa aberto, \"Receber tudo\" abre o pagamento direto, sem guia",
                     tem(t, "Receber de Zé da Oficina") and not tem(t, "Abra o caixa para receber")
                     and "luzGuia" not in u.geos(t), f"foto {foto}")
        rr.fechar()
        rr = None

        # ---------- G7: só a parcela escolhida, pela guia ----------
        pasta = nova()
        rr = receber_do_ze(pasta, fotos, "t088e", t086.FECHAR_ESTE)
        t = esperar(rr, lambda t: tem(t, "Receber tudo") and tem(t, "Caderno · 1/1"), 20)
        esperar(rr, parado, 8)
        t = rr.textos_para_clicar()
        achou = marcar_parcela(rr, t, "Caderno · 1/1")
        t = esperar(rr, lambda t: tem(t, "Receber escolhidas"), 6)
        if not (achou and tem(t, "Receber escolhidas")):
            res.conferir("G7 marcar a parcela \"Caderno\" troca o botão para \"Receber escolhidas\"", False,
                         f"linha achada: {achou}, foto {rr.foto('-sem-marcar')}")
            return False
        esperar(rr, parado, 8)
        rr.clicar("Receber escolhidas")
        t = esperar(rr, lambda t: tem(t, "Abrir o caixa") and "luzGuia" in u.geos(t))
        if not tem(t, "Abrir o caixa"):
            res.conferir("G7 o \"Receber escolhidas\" leva ao Caixa", False, f"foto {rr.foto('-sem-caixa')}")
            return False
        abrir_o_caixa(rr)
        t = esperar(rr, lambda t: tem(t, "Receber de"))
        foto = rr.foto("-escolhida")
        res.conferir("G7 com uma parcela escolhida, a guia volta com o pagamento só dela (\"Quita as parcelas "
                     "escolhidas\", sem as parcelas da venda)",
                     abertos(pasta) == [(5000,)] and tem(t, "Receber de Zé da Oficina")
                     and tem_parte(t, "Quita as parcelas escolhidas") and tem_parte(t, "Caderno · 1/1 (vence")
                     and not tem_parte(t, VENDA), f"foto {foto}")
        return True
    finally:
        if rr is not None:
            rr.fechar()
        for p in pastas:
            shutil.rmtree(p, ignore_errors=True)


if __name__ == "__main__":
    main()
