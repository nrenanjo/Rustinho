#!/usr/bin/env python3
"""Teste dos avisos do Início no abismo (0.9.20; decisões do dono de 25, 29 e 30/12/2026).

Abre o Rustinho de verdade numa tela virtual (Xvfb) com a loja de teste (RUSTINHO_LOJA_AVISOS): parcelas e conta vencidas,
encomenda por pedir, uma diferença entre caixas, os dados que faltam na loja e dois avisos graves (o caixa sem poder dar
códigos, porque o banco veio de outro computador, e o caixa de outra loja recusado). Os quadrados, as faixas, o triângulo e
os gestos de antes acabaram: cada aviso é uma pílula no vão que parte a tela. O roteiro clica, rola e arrasta com o mouse
(xdotool) e confere pela tela e pelo banco (a tabela `aviso_dispensado`):

  1  Uma pílula por assunto, sem repetir, com a frase inteira e o botão certo; o mais grave embaixo, com o anel do erro.
  2  Três à vista por vez, dentro do vão e no meio dele; as outras chegam com a roda do mouse.
  3  O vão não cobre a tela: acima dele nada se mexe, e o que está embaixo desce a altura dele.
  4  Só com avisos, o vão não tem seta (dono, 30/12, 9h05). Um clique no preto, em qualquer beirada, não leva nenhum destes, que
     voltam em 45 minutos; ao voltar ao Início, todos estão lá.
  5  Arrastar uma pílula, para qualquer lado, não dispensa.
  6  O botão leva ao lugar certo e não dispensa. Fora do Início o vão não fica, e na volta todos estão lá.
  7  O clique na frase dispensa só aquele e deixa os outros, também quando é grave; a luzinha acende e mostra de novo o que foi dispensado.
  8  O dispensado volta em 45 minutos (nem antes, nem com o relógio que voltou no tempo), sozinho, sem a pessoa fazer nada.
  9  Fechar e abrir: o dispensado continua guardado, e os outros aparecem.
  10 Janela estreita: frase inteira em mais linhas, tudo dentro da janela, sem seta.
  11 Resolvida a causa, só aquele aviso sai.
  12 Os quatro temas: o anel do grave é o do erro, e os dois anéis se veem no preto.

    python3 app/testes/telas_notificacoes.py [pasta para as fotos]
"""

import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
from telas_d09 import PROGRAMA, RAIZ  # noqa: E402
from telas_tema_0918 import cores_do_tema, rgb  # noqa: E402
import tela_virtual  # noqa: E402

# A tela virtual pode ser trocada (RUSTINHO_TELA=:92) quando a :85 estiver ocupada.
base.TELA = os.environ.get("RUSTINHO_TELA", ":85")
TELA = base.TELA

RECEBER = "4 parcelas atrasadas para receber."
PAGAR = "1 conta vencida para pagar."
ENCOMENDAS = "1 encomenda para pedir."
DIFERENCA = "1 diferença entre caixas espera sua escolha."
DADOS_DA_LOJA = "Faltam dados da loja para a conferência fiscal."
CODIGOS = "Este caixa está sem poder dar códigos às peças."
OUTRA_LOJA = "Caixa da outra loja é de outra loja. Os dados dele não entram aqui."
# O roteiro encerra o programa pelo processo, e a abertura seguinte diz isto. Não é dos avisos da loja: fora da conta.
QUEDA = "O Rustinho fechou de repente"
# De cima para baixo: a frase, o botão e se é grave.
AVISOS = [
    (RECEBER, "Ver crediário", False),
    (PAGAR, "Ver contas a pagar", False),
    (ENCOMENDAS, "Ver encomendas", False),
    (DIFERENCA, "Ver", False),
    (DADOS_DA_LOJA, "Informar UF e CNPJ", False),
    (CODIGOS, "Resolver", True),
    (OUTRA_LOJA, "Ver", True),
]
TODAS = [frase for frase, _, _ in AVISOS]


def xdo(*args):
    tela_virtual.xdotool(args, env=dict(os.environ, DISPLAY=TELA), check=True)


def montar_loja(pasta):
    base._aux_nucleo.executar("estavel", "montar_loja_de_teste", {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_AVISOS": "1"}, raiz=RAIZ)


def nao_chamar(*_):
    raise RuntimeError("o teste não deve disparar os gatilhos da troca de dados")


def banco(pasta, sql, *p):
    """Só para o que é deste computador: as dispensas, o tema e a recusa da outra loja (não vão para a troca: os gatilhos
    não rodam; se rodassem, as funções abaixo acusariam)."""
    c = sqlite3.connect(os.path.join(pasta, "rustinho.db"), timeout=10)
    for nome, n in (("rustinho_id", 0), ("rustinho_agora", 0), ("rustinho_operacao", 0),
                    ("rustinho_historia", 3), ("normalizar", 1)):
        c.create_function(nome, n, nao_chamar)
    try:
        r = c.execute(sql, p).fetchall()
        c.commit()
        return r
    finally:
        c.close()


def dispensados(pasta):
    """O que a Ana dispensou neste computador."""
    return sorted(a for a, in banco(pasta, "SELECT d.aviso FROM aviso_dispensado d JOIN usuario u ON u.id = d.usuario_id "
                                           "WHERE u.nome = 'Ana'"))


def dispensado_ha(pasta, aviso, minutos):
    """Como se a pessoa tivesse dispensado há tantos minutos."""
    banco(pasta, "UPDATE aviso_dispensado SET dispensado_em = strftime('%Y-%m-%dT%H:%M:%SZ', 'now', ?) WHERE aviso = ?",
          f"{-minutos} minutes", aviso)


def luz(cor):
    def f(v):
        v /= 255
        return v / 12.92 if v <= 0.03928 else ((v + 0.055) / 1.055) ** 2.4
    r, g, b = (f(v) for v in rgb(cor))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def no_preto(cor):
    """O contraste da cor sobre o preto do vão."""
    return (luz(cor) + 0.05) / 0.05


class Rustinho(base.Rustinho):
    def com_as_frases(self, quais, segundos=8.0, em_ordem=True, chegou=()):
        """Lê até o vão parar com estas pílulas, nesta ordem e nenhuma a mais (nenhuma: o vão fechado). Quem chama confere.
        Sem `em_ordem`: as mesmas, em qualquer ordem (a que chega com o vão já aberto entra embaixo, à vista). `chegou`: as que
        acabaram de entrar; a lista ainda desliza até elas depois de o vão parar."""
        def pronto(t):
            return (frases(t) == list(quais) if em_ordem else sorted(frases(t)) == sorted(quais)) \
                and set(chegou) <= {p["frase"] for p in a_vista(t)}
        return self.esperar_vao(pronto, segundos)

    def ponteiro_longe(self):
        """O ponteiro no canto: a dica e o realce de quem está embaixo dele não entram na leitura."""
        xdo("mousemove", "3", "3")
        time.sleep(0.3)

    def arrastar_pilula(self, frase, dx, dy):
        p = self.trazer_pilula(frase)
        if p is None:
            raise RuntimeError(f"a pílula \"{frase}\" não apareceu (veja {self.saida})")
        x, y = p["frase_ret"][0] + 40, p["frase_ret"][1] + p["frase_ret"][3] // 2
        xdo("mousemove", str(x), str(y))
        xdo("mousedown", "1")
        for i in range(1, 13):
            xdo("mousemove", str(max(1, int(x + dx * i / 12))), str(int(y + dy * i / 12)))
            time.sleep(0.03)
        xdo("mouseup", "1")
        time.sleep(1.2)

    def encolher(self, largura, altura):
        ids = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                             env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True).stdout.split()
        for i in ids:
            xdo("windowsize", i, str(largura), str(altura))
        time.sleep(2)


def frases(textos):
    """As frases das pílulas, de cima para baixo; nenhuma, com o vão fechado."""
    vao = base.vao_da_tela(textos)
    todas = [p["frase"] for p in base.pilulas_do_vao(textos)] if vao and vao["altura"] > 0 else []
    return [x for x in todas if not x.startswith(QUEDA)]


def a_vista(textos):
    vao = base.vao_da_tela(textos)
    return [p for p in base.pilulas_do_vao(textos) if base.dentro_do_vao(p["ret"], vao)]


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-notif-")
    os.makedirs(fotos, exist_ok=True)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-notif-")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    certo = True

    def ok(nome, condicao, foto=""):
        nonlocal certo
        print(("✔ " if condicao else "✘ ") + nome + ("" if condicao else f" (foto: {foto})"), flush=True)
        certo &= bool(condicao)

    def abrir(nome):
        r = Rustinho(pasta, "TelaInicio", {}, fotos, nome)
        r.entrar("Ana")
        return r

    try:
        montar_loja(pasta)
        r = abrir("1-inicio")
        try:
            r.ponteiro_longe()
            t = r.com_as_frases(TODAS)
            f = r.foto("-1")
            pilulas = base.pilulas_do_vao(t)
            ok("1: uma pílula por assunto, sem repetir, com o mais grave embaixo", frases(t) == TODAS, f"{f} {frases(t)}")
            ok("1: cada uma com o botão dela, e só ele",
               [(p["botao"] and p["botao"][2], p["outro"]) for p in pilulas] == [(b, None) for _, b, _ in AVISOS],
               f"{f} {[(p['botao'], p['outro']) for p in pilulas]}")
            ok("1: nenhuma frase cortada", not any(p["cortada"] for p in pilulas), f)
            ok("1: o jeito de antes acabou (nem quadrado, nem faixa, nem \"Crítico:\")",
               not [x for _, _, x in t if x.startswith(("Atenção:", "Crítico:", "GEO:cartaoNotificacao"))], f)
            vistas = a_vista(t)
            ok("2: três à vista, as mais graves", [p["frase"] for p in vistas] == TODAS[-3:], f"{f} {[p['frase'] for p in vistas]}")
            erros = [e for e in (base.pilula_no_vao(t, p["frase"]) for p in vistas) if e]
            ok("2: cada uma inteira, no meio do vão, e o vão sem seta", vistas and not erros, f"{f} {erros}")

            # 4. O clique no preto não leva os que voltam em 45 minutos: cada um sai no clique dele (o 7).
            for canto in ("esquerda", "direita"):
                clicou = r.clicar_no_preto(canto)
                time.sleep(0.8)
                t = r.esperar_vao()
                ok(f"4: um clique no preto ({canto}) não fecha nenhum", clicou and frases(t) == TODAS and dispensados(pasta) == [],
                   f"{r.foto('-4a-' + canto)} {frases(t)} {dispensados(pasta)}")
            r.ponteiro_longe()

            # 6. O botão. No caminho, a prova da 4: ao voltar ao Início, todos estão lá.
            r.clicar("Vender / Receber")
            time.sleep(1.5)
            xdo("key", "Escape")
            t = r.com_as_frases(TODAS)
            ok("4: ao voltar ao Início, todos estão lá", frases(t) == TODAS, f"{r.foto('-4b')} {frases(t)}")
            # 2. A roda traz as de cima, e o botão de quem chegou vale.
            p = r.trazer_pilula(RECEBER)
            t = r.esperar_vao()
            ok("2: a roda traz a primeira para dentro do vão", p is not None and [q["frase"] for q in a_vista(t)] == TODAS[:3],
               f"{r.foto('-2')} {[q['frase'] for q in a_vista(t)]}")
            r.clicar_na_pilula(RECEBER)
            time.sleep(1.5)
            t = r.esperar_vao()
            f = r.foto("-6")
            ok("6: o botão leva ao crediário", any(x.startswith("Crediário e convênio") for _, _, x in t), f)
            ok("6: e fora do Início o vão fecha", frases(t) == [], f"{f} {frases(t)}")
            ok("6: sem dispensar nenhum", dispensados(pasta) == [], str(dispensados(pasta)))
            xdo("key", "Escape")
            t = r.com_as_frases(TODAS)
            ok("6: de volta, todos estão lá", frases(t) == TODAS, f"{r.foto('-6b')} {frases(t)}")

            # 5. Arrastar.
            for rotulo, dx, dy in (("para a direita", 360, 0), ("para a esquerda", -300, 0), ("para baixo", 0, 90),
                                   ("um pouco", 40, 0)):
                r.arrastar_pilula(OUTRA_LOJA, dx, dy)
                t = r.esperar_vao()
                ok(f"5: arrastar {rotulo} não dispensa", frases(t) == TODAS and dispensados(pasta) == [],
                   f"{r.foto('-5')} {frases(t)} {dispensados(pasta)}")

            # 7. Dispensar um do dia, e depois um grave.
            resta = [x for x in TODAS if x != RECEBER]
            r.clicar_na_pilula(RECEBER, "frase")
            t = r.com_as_frases(resta)
            f = r.foto("-7a")
            ok("7: o clique na frase dispensa só aquele", frases(t) == resta and dispensados(pasta) == ["receber"],
               f"{f} {frases(t)} {dispensados(pasta)}")
            resta.remove(OUTRA_LOJA)
            r.clicar_na_pilula(OUTRA_LOJA, "frase")
            t = r.com_as_frases(resta)
            f = r.foto("-7b")
            ok("7: o grave também sai com o clique", frases(t) == resta and dispensados(pasta) == ["outra_loja", "receber"],
               f"{f} {frases(t)} {dispensados(pasta)}")
            ok("7: a luzinha acende", len(base.geos_de(t, "luzDosAvisos")) == 1, f)
            x, y, w, h = (base.geos_de(t, "luzDosAvisos") or [(0, 0, 0, 0)])[0]
            xdo("mousemove", str(x + w // 2), str(y + h // 2), "click", "1")
            t = r.com_as_frases(TODAS, em_ordem=False, chegou=[RECEBER, OUTRA_LOJA])
            f = r.foto("-7c")
            ok("7: e mostra de novo os dispensados, com os outros", sorted(frases(t)) == sorted(TODAS), f"{f} {frases(t)}")
            ok("7: os dispensados chegam à vista", {RECEBER, OUTRA_LOJA} <= {p["frase"] for p in a_vista(t)},
               f"{f} {[p['frase'] for p in a_vista(t)]}")
            r.textos_para_clicar()
            xdo("mousemove", str(x + w // 2), str(y + h // 2), "click", "1")
            r.ponteiro_longe()
            t = r.com_as_frases(resta)
            ok("7: outro clique nela os guarda de volta", frases(t) == resta, f"{r.foto('-7d')} {frases(t)}")

        finally:
            r.fechar()

        # 9. Fechar e abrir.
        r = abrir("2-reabrir")
        try:
            r.ponteiro_longe()
            t = r.com_as_frases(resta)
            ok("9: fechar e abrir: os dispensados continuam guardados, e os outros aparecem", frases(t) == resta,
               f"{r.foto('-9')} {frases(t)}")
            # 8. Os 45 minutos: o Início relê a cada 20 segundos.
            dispensado_ha(pasta, "receber", 43)
            dispensado_ha(pasta, "outra_loja", 46)
            volta = [x for x in TODAS if x != RECEBER]
            t = r.com_as_frases(volta, 30, chegou=[OUTRA_LOJA])
            f = r.foto("-8a")
            ok("8: passados os 45 minutos, volta sozinho", frases(t) == volta, f"{f} {frases(t)}")
            ok("8: e chega à vista", OUTRA_LOJA in {p["frase"] for p in a_vista(t)}, f"{f} {[p['frase'] for p in a_vista(t)]}")
            ok("8: antes disso, não", RECEBER not in frases(t) and "receber" in dispensados(pasta), f)
            dispensado_ha(pasta, "receber", -5)
            t = r.com_as_frases(TODAS, 30, em_ordem=False, chegou=[RECEBER])
            f = r.foto("-8b")
            ok("8: com o relógio que voltou no tempo, aparece, à vista", sorted(frases(t)) == sorted(TODAS)
               and RECEBER in {p["frase"] for p in a_vista(t)}, f"{f} {frases(t)}")

            # 10. Janela estreita. Continua à vista a primeira das que estavam (Abismo.qml, `primeira`): a pessoa não se perde.
            primeira = (a_vista(t) or [{"frase": "nenhuma"}])[0]["frase"]
            r.encolher(340, 900)
            r.ponteiro_longe()
            t = r.com_as_frases(TODAS, em_ordem=False)
            f = r.foto("-10a")
            pilulas = a_vista(t)
            erros = [e for e in (base.pilula_no_vao(t, p["frase"]) for p in pilulas) if e]
            ok("10: na janela estreita, as pílulas ficam dentro do vão e da janela, e a de cima é a que já estava em cima",
               sorted(frases(t)) == sorted(TODAS) and pilulas and not erros and pilulas[0]["frase"] == primeira
               and all(0 <= p["ret"][0] and p["ret"][0] + p["ret"][2] <= 340 for p in pilulas),
               f"{f} {erros} {[(p['frase'], p['ret'], p['linhas']) for p in pilulas]}, antes {primeira}")
            for i, frase in enumerate((OUTRA_LOJA, frases(t)[0])):
                p = r.trazer_pilula(frase)
                t = r.esperar_vao()
                f = r.foto(f"-10{'bc'[i]}")
                ok(f"10: a roda traz {'a comprida, inteira em mais linhas' if i == 0 else 'a primeira'}",
                   p is not None and base.pilula_no_vao(t, frase) == ""
                   and (i == 1 or base.pilula_com(t, frase)["linhas"] >= 2), f"{f} {base.pilula_no_vao(t, frase)}")
            r.encolher(1280, 760)

            # 11. Resolver.
            banco(pasta, "DELETE FROM config WHERE chave = 'sync_outra_loja'")
            resta = TODAS[:-1]
            t = r.com_as_frases(resta, 30, em_ordem=False)
            ok("11: resolvida a causa, só aquele aviso sai", sorted(frases(t)) == sorted(resta), f"{r.foto('-11')} {frases(t)}")
        finally:
            r.fechar()

        # 12. Os quatro temas.
        for modo in ("dely", "dely_noite", "cerejeira", "cerejeira_noite"):
            banco(pasta, "INSERT INTO config(chave, valor) VALUES ('tela_tema', ?) "
                  "ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor", modo)
            r = abrir("12-" + modo)
            try:
                r.ponteiro_longe()
                t = r.com_as_frases(TODAS[:-1])
                f = r.foto()
                aneis = {p["frase"]: p["cor"] for p in base.pilulas_do_vao(t)}
                grave, comum = aneis.get(CODIGOS, ""), {c for x, c in aneis.items() if x != CODIGOS}
                erro = cores_do_tema(modo)["roxoVermelhoClaro"].lower()
                ok(f"12: {modo}: o anel do grave é o do erro ({grave} × {erro})", grave == erro, f)
                ok(f"12: {modo}: os outros têm um anel só, diferente dele ({comum})", len(comum) == 1 and grave not in comum, f)
                ok(f"12: {modo}: os dois se veem no preto", len(comum) == 1 and grave
                   and min(no_preto(c) for c in (grave, *comum)) >= 3, f)
                # 3. Só no fim, para não alterar as dispensas que a reabertura e o relógio conferem.
                if modo == "cerejeira_noite":
                    dispensou = r.dispensar_avisos()
                    r.ponteiro_longe()
                    fechada = r.esperar_vao(lambda tx: base.vao_da_tela(tx)["altura"] == 0)
                    ok("3: dispensados todos, um a um, o vão fecha",
                       frases(t) == TODAS[:-1] and dispensou and base.vao_da_tela(fechada)["altura"] == 0,
                       f"{r.foto('-3')} {dispensados(pasta)}")
                    # A luz dos avisos guardados só existe depois de dispensá-los, e afasta o nome da loja, que fica ao lado dela.
                    sem_a_luz = [x for x in fechada if x[2] != "Ver os avisos guardados" and "Caixa 1" not in x[2]]
                    acima, embaixo, erros = base.andou_com_o_vao(sem_a_luz, t)
                    ok(f"3: o vão não cobre a tela: acima nada se mexe, e o que está embaixo desce a altura dele ({acima} textos "
                       f"acima, {embaixo} embaixo)", acima >= 5 and embaixo >= 2 and not erros, f"{f} {erros[:4]}")
            finally:
                r.fechar()
    finally:
        xvfb.terminate()
        shutil.rmtree(pasta, ignore_errors=True)
    print("fotos em", fotos)
    sys.exit(0 if certo else 1)


if __name__ == "__main__":
    main()
