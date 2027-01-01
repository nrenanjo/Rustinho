#!/usr/bin/env python3
"""Onde o aviso rápido (`janela.avisar`) aparece, o espaço que ele toma e a convivência dele com a guia e com os outros.

No computador, desde a 0.9.20 (decisões do dono de 29 e 30/12/2026), ele é uma pílula no abismo: o vão que parte a tela.
Acima do vão nada se mexe, o que está embaixo desce a altura dele, nada fica coberto, e, quando o aviso sai, tudo volta. O
roteiro faz os cenários duas vezes: com o vão e, com o programa em --sem-abismo, na RESERVA (o cartão do alto, `Aviso.qml`,
que ainda vale onde o vão não cabe). O celular só tem o cartão.

A reserva (auditoria de 31/10, bloco 3; diretriz de 15/11/2026): o aviso aparece NO ALTO, reserva o próprio espaço (a
tela desce, nada é coberto) e convive com a orientação da guia e com as notificações persistentes do Início.

Com o Rustinho de verdade numa tela virtual, mede as posições pela leitura da tela (centro dos textos e as
geometrias com nome: a busca do Início e a seta de retorno). No vão, os mesmos cenários cobram o lugar novo; na reserva:
  A. Início: "Copiar a busca" com a busca vazia → o aviso no alto, acima da busca; a tela desce pelo espaço dele;
     as notificações persistentes continuam abaixo da busca; quando o aviso some, tudo volta ao lugar.
  B. Configurações › Backup: "Fazer backup agora" → o aviso acima da seta de retorno, sem cobri-la.
  C. O aviso do Início atravessa a troca de tela (o aviso e, logo em seguida, a guia) e aparece junto da orientação
     da guia. As posições passaram para o D (O-1 da revisão do VIS2/AV-1).
  D. Fechar o aviso (toque) não fecha a orientação da guia: com a guia aberta em Configurações › Loja, o aviso da
     "Minha senha" ("Senha trocada."); o toque fecha só ele, bem antes do tempo dele (medido num controle sem toque, na
     mesma rodada), e a orientação continua. Com o aviso na tela e a guia parada: a orientação em cima, o aviso
     abaixo dela, a tela abaixo dos dois.
  E. AV-1 (decisão de 15/11/2026): quando o aviso some, a tela volta à posição de antes, sem mudar a rolagem
     interna: em Configurações › Backup, com a página ROLADA (pelo menos 40 px), o que está embaixo desce com o aviso
     e volta ao mesmo lugar, quando o aviso some sozinho e quando é fechado com um toque. No computador, o aviso vem do
     "Copiar" da pasta dos backups (desde a Dev4 a faixa das abas é mais alta, e com a página rolada o botão "Fazer
     backup agora" fica escondido atrás dela); no celular, do próprio botão.
  F. AV-1: o foco do teclado e o que foi digitado continuam: na busca do Início, digitar, copiar (o aviso aparece),
     esperar o aviso sumir e continuar digitando: o texto junta as duas partes. O mesmo fechando o aviso com um toque
     e digitando logo em seguida (durante a volta de 140 ms).

    RUSTINHO_TELA=:88 python3 app/testes/telas_avisos_topo.py [pasta das fotos]
    RUSTINHO_AVISOS_JANELA=estreita   (a janela de 700 × 1000; o padrão é a larga, 1280 × 760)
    RUSTINHO_CASOS_CELULAR=1          (o desenho do celular, 360 × 780)
    RUSTINHO_AVISOS_CENARIOS=E,F      (só esses cenários; o padrão é todos)
    RUSTINHO_AVISOS_PASSADA=vao       (só com o vão; ou "reserva", só com o cartão do alto; o padrão é as duas)
    RUSTINHO_AVISOS_SEM_TOQUE=1       (prova do critério do D: o roteiro não toca no aviso, e o D tem de reprovar)
"""

import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_d09 as base  # noqa: E402
import telas_navegacao_casos as nav  # noqa: E402
from telas_navegacao_casos import PROGRAMA, TELA, Placar, ler, montar_loja, por_fora, xdo  # noqa: E402
import tela_virtual  # noqa: E402

JANELA = os.environ.get("RUSTINHO_AVISOS_JANELA", "larga")
VAZIA = "nada para copiar"
BACKUP = "Backup feito e conferido."
GUIA = "Escolha o estado da loja."
# 024 (24/12/2026): nada de medida fixa do botão, do aviso ou das abas. O lugar e o tamanho deles vêm do programa (GEO:).
AVISO = "cartaoDoAviso"
CARTAO_DA_GUIA = "cartaoNotificacao"
BOTAO_DO_BACKUP = "fazerBackupAgora"
CONTEUDO = "rolagemDasConfiguracoes"


# Esta passada é com o vão (o computador) ou com o cartão do alto (a reserva e o celular)?
NO_VAO = [False]
# No vão, o aviso que só informa passa em 5 s no Início e em 10 s nas outras telas (dono, 21 e 25/12/2026); no cartão, em 3 s.
# Até quando se espera ele sair sozinho, contado do momento em que foi visto:


def some_ate():
    return 14 if NO_VAO[0] else 8


def geo(r, nome):
    return geo_em(r.textos(), nome)


def tirar_o_ponteiro():
    """O ponteiro num canto vazio: em cima de um botão ou de um cartão, a dica dele entraria na comparação das leituras."""
    xdo("mousemove", "3", "3")
    time.sleep(0.6)


def ver_pilula(r, placar, rotulo, pedaco, antes, foto):
    """No vão: o aviso está à vista como o dono decidiu, e a tela se partiu sem cobrir nada. Devolve a leitura."""
    tirar_o_ponteiro()
    t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, pedaco) == "")
    erro = base.pilula_no_vao(t, pedaco)
    f = r.foto(foto)
    placar.ok(f"{rotulo}: o aviso é uma pílula inteira dentro do vão, sem seta", erro == "", f"{f} {erro}")
    acima, embaixo, erros = base.andou_com_o_vao(antes, t)
    placar.ok(f"{rotulo}: acima do vão nada se mexe, e o que está embaixo desce a altura dele ({acima} textos acima, "
              f"{embaixo} embaixo)", acima >= 3 and embaixo >= 1 and not erros, f"{f} {'; '.join(erros[:4])}")
    return t


def voltou_igual(antes, depois):
    """Os textos que uma pessoa lê, e o lugar deles, são os mesmos nas duas leituras? Devolve as diferenças."""
    def lidos(t):
        return {(x, y, tx) for x, y, tx in t if not re.match(r"^[A-Z_]+:", tx)}
    return sorted(lidos(antes) ^ lidos(depois))


def cartao(textos, nome, ponto):
    """(x, y, largura, altura) do cartão `nome` que contém o texto no ponto (x, y); None se nenhum contém."""
    for _, _, t in textos:
        if t.startswith(f"GEO:{nome}:"):
            x, y, l, a = (int(v) for v in t.rsplit(":", 1)[1].split(","))
            if x <= ponto[0] <= x + l and y <= ponto[1] <= y + a:
                return x, y, l, a
    return None


def pe(lugar):
    """Onde o cartão acaba."""
    return lugar[1] + lugar[3]


def onde(r, pedaco, textos=None):
    textos = r.textos() if textos is None else textos
    # A descrição acessível pode aparecer em (0, 0) antes de o aviso se tornar visível.
    return [(x, y) for x, y, t in textos if pedaco in t
            and not t.startswith(("GEO:", "TOQUE:", "RET:", "ACESSIVEL:", "TESTE_"))]


# O topo da tela: a seta de retorno (o primeiro item da tela, no canto de cima). No celular, desde o pedido do
# proprietário de 18/11/2026 (T047), as telas não têm a seta (o "voltar" do Android faz o mesmo): a referência é o
# cabeçalho da tela (Cabecalho.qml, onde a seta ficava), que se move com a tela do mesmo jeito.
# (Um programa de antes da T047 ainda tem a seta no celular e não dá o nome do cabeçalho: vale a seta.)
TOPO = "cabecalhoDaTela" if nav.CELULAR else "setaDeRetorno"


def controle_valido(natural, como_controle):
    """O controle do D (sem toque) vale? `natural`: segundos com o aviso na tela, pela leitura (None: não sumiu);
    `como_controle`: o que o programa diz (None: programa de antes da linha TESTE_AVISO_FECHADO).
    - Programa que diz: vale só "tempo" (fechou sozinho pelo prazo dele). "toque", "" ou outra coisa reprovam.
    - Programa de antes: o critério antigo, pelo tempo medido (pelo menos 1,5 s na tela)."""
    if natural is None:
        return False
    if como_controle is None:
        return natural >= 1.5
    return como_controle == "tempo"


def fechado_por(textos):
    """Como o último aviso fechou, pelo programa ("toque" ou "tempo"; "" se ainda não fechou); None se o programa não diz
    (um programa de antes da linha TESTE_AVISO_FECHADO)."""
    for _, _, t in textos or []:
        if t.startswith("TESTE_AVISO_FECHADO:"):
            return t.split(":", 1)[1]
    return None


def geo_em(textos, nome):
    for _, _, t in textos:
        if t.startswith(f"GEO:{nome}:"):
            return tuple(int(v) for v in t.rsplit(":", 1)[1].split(","))
    if nome == "cabecalhoDaTela":
        return geo_em(textos, "setaDeRetorno")
    return None


def ajustar(r):
    if JANELA == "estreita" and not nav.CELULAR:
        s = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        for j in s.stdout.split():
            xdo("windowsize", j, "700", "1000")
        r._altura = 1000
        time.sleep(1.5)


def arrastar_para_cima(fracao):
    """No celular: um arrasto curto para cima (x = 20, dentro da rolagem), sem impulso. Próprio deste roteiro, para não
    depender da versão do telas_navegacao_casos.py da frente."""
    largura, altura = nav.CELULAR_DP
    y0 = int(altura * 0.75)
    y1 = int(y0 - altura * fracao)
    xdo("mousemove", "20", str(y0))
    xdo("mousedown", "1")
    for i in range(1, 9):
        xdo("mousemove", "20", str(y0 - (y0 - y1) * i // 8))
        time.sleep(0.03)
    time.sleep(0.15)
    xdo("mouseup", "1")
    time.sleep(0.8)


def parado(r, texto, vezes=12):
    """A posição do texto quando ela para (duas leituras seguidas iguais): a tela pode estar descendo ou voltando com
    o aviso (a animação fica lenta com a guia aberta, no desenho por software). None se não parar ou não houver."""
    anterior = None
    for _ in range(vezes):
        p = onde(r, texto)
        if p and p[0] == anterior:
            return p[0]
        anterior = p[0] if p else None
        time.sleep(0.25)
    return None


def loja(pasta):
    montar_loja(pasta)
    if not ler(pasta, "SELECT COUNT(*) FROM compra WHERE xml <> ''")[0][0]:
        por_fora(pasta, "UPDATE compra SET xml = '<nfe/>' WHERE id = (SELECT id FROM compra LIMIT 1)")


def cenario_a(placar, fotos, pasta):
    ok = placar.ok
    r = placar.abrir(pasta, "TelaInicio", {}, fotos, f"A-inicio-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem("Vender / Receber"), 15)
        time.sleep(1)
        if NO_VAO[0]:
            a_no_vao(r, placar)
            return
        busca0 = geo(r, "buscaDaInicio")
        r.foto("-antes")
        r.clicar("Copiar a busca")
        apareceu = r.esperar(lambda: onde(r, VAZIA), 4)
        time.sleep(0.4)  # a animação de 140 ms das telas
        f = r.foto("-com-aviso")
        if not ok("A: o aviso rápido aparece", apareceu, f):
            return
        lido = r.textos()
        t = onde(r, VAZIA, lido)[0]
        av = cartao(lido, AVISO, t)
        busca1 = geo_em(lido, "buscaDaInicio")
        ok("A: o aviso fica no alto (acima da busca, no terço de cima da janela)",
           t[1] < busca1[1] and t[1] < r.altura() * 0.35, f"{f} aviso y={t[1]} busca y={busca1[1]} altura={r.altura()}")
        ok("A: reserva o próprio espaço: a tela desce e nada fica coberto",
           busca1[1] >= busca0[1] + 20 and av is not None and pe(av) <= busca1[1], f"{f} busca {busca0[1]} → {busca1[1]}; aviso {av}")
        # Sem o vão, os avisos do Início são as mesmas pílulas, embaixo da busca.
        pers = [(x, y) for x, y, t in r.textos() if t == "Faltam dados da loja para a conferência fiscal."]
        ok("A: as notificações persistentes continuam abaixo da busca", bool(pers) and pers[0][1] > busca1[1],
           f"{f} persistente={pers[:1]} busca y={busca1[1]}")
        sumiu = r.esperar(lambda: not onde(r, VAZIA), 8)
        time.sleep(0.5)
        busca2 = geo(r, "buscaDaInicio")
        ok("A: quando o aviso some, a tela volta ao lugar", sumiu and abs(busca2[1] - busca0[1]) <= 2,
           f"{r.foto('-depois')} busca {busca0[1]} → {busca2[1]}")
    finally:
        r.fechar()


def a_no_vao(r, placar):
    """O A com o vão: junto dos avisos que já esperavam no Início e, depois, sozinho."""
    ok = placar.ok
    espera = [p["frase"] for p in base.pilulas_do_vao(r.esperar_vao(lambda t: base.pilula_com(t, "conferência fiscal")))]
    ok("A: o aviso do Início que espera uma resposta está no vão (Fiscal)", bool(espera), f"{r.foto('-antes')} {espera}")
    r.clicar("Copiar a busca")
    t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, VAZIA) == "")
    frases = [p["frase"] for p in base.pilulas_do_vao(t)]
    ok("A: o aviso novo entra embaixo dos que já esperavam, no mesmo vão, e nenhum sai",
       base.pilula_no_vao(t, VAZIA) == "" and frases[:-1] == espera and VAZIA in frases[-1], f"{r.foto('-juntos')} {frases}")
    t = r.esperar_vao(lambda tx: not onde(r, VAZIA, tx), some_ate())
    ok("A: o que só informa passa sozinho, e os outros continuam",
       [p["frase"] for p in base.pilulas_do_vao(t)] == espera, f"{r.foto('-ficaram')} {base.pilulas_do_vao(t)}")
    if not ok("A: dispensados os que esperavam, o vão fecha", r.dispensar_avisos(), r.foto("-sem-avisos")):
        return
    tirar_o_ponteiro()
    antes = r.esperar_vao()
    r.clicar("Copiar a busca")
    apareceu = r.esperar(lambda: onde(r, VAZIA), 4)
    if not ok("A: o aviso rápido aparece", apareceu, r.foto("-com-aviso")):
        return
    ver_pilula(r, placar, "A", VAZIA, antes, "-com-aviso")
    depois = r.esperar_vao(lambda tx: not onde(r, VAZIA, tx) and base.vao_da_tela(tx)["altura"] == 0, some_ate())
    ok("A: quando o aviso some, a tela volta ao lugar", voltou_igual(antes, depois) == [],
       f"{r.foto('-depois')} {voltou_igual(antes, depois)[:4]}")


def cenario_b(placar, fotos, pasta):
    ok = placar.ok
    r = placar.abrir(pasta, "TelaConfiguracoes", {"secao": "backup"}, fotos, f"B-backup-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem("Fazer backup agora"), 15)
        r.rolar_ate("Fazer backup agora")
        if NO_VAO[0]:
            r.dispensar_avisos()
            antes = r.esperar_vao()
            r.clicar("Fazer backup agora")
            if ok("B: o aviso do backup aparece", r.esperar(lambda: onde(r, BACKUP), 20), r.foto("-com-aviso")):
                t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, BACKUP) == "")
                f = r.foto("-com-aviso")
                ok("B: o aviso é uma pílula inteira dentro do vão, sem seta", base.pilula_no_vao(t, BACKUP) == "",
                   f"{f} {base.pilula_no_vao(t, BACKUP)}")
                # (Do que está embaixo, o texto do último backup muda com o próprio backup: o lugar é medido no A e no E.)
                ok("B: a seta de retorno da tela não se mexe, e o vão não passa por cima dela",
                   base.setas_da_tela(t)[0] is not None and base.setas_da_tela(t)[0] == base.setas_da_tela(antes)[0]
                   and pe(base.setas_da_tela(t)[0]) <= base.vao_da_tela(t)["corte"],
                   f"{f} seta {base.setas_da_tela(antes)[0]} → {base.setas_da_tela(t)[0]}")
            return
        seta0 = geo(r, TOPO)
        r.clicar("Fazer backup agora")
        apareceu = r.esperar(lambda: onde(r, BACKUP), 20)
        time.sleep(0.4)
        f = r.foto("-com-aviso")
        if not ok("B: o aviso do backup aparece", apareceu, f):
            return
        lido = r.textos()
        av = cartao(lido, AVISO, onde(r, BACKUP, lido)[0])
        seta1 = geo_em(lido, TOPO)
        ok("B: o aviso fica acima da seta de retorno, sem cobri-la", av is not None and pe(av) <= seta1[1],
           f"{f} aviso {av} seta y={seta1[1]}")
        ok("B: a tela desceu pelo espaço do aviso", seta1[1] >= seta0[1] + 20, f"{f} seta {seta0[1]} → {seta1[1]}")
    finally:
        r.fechar()


def cenario_c(placar, fotos, pasta):
    """C. O aviso do Início (3 s) e, logo em seguida, a guia: o aviso é da janela e atravessa a troca de tela; as
    posições saem de UMA leitura. Se a sequência passar dos 3 s (máquina lenta), a tentativa não vale e é repetida."""
    ok = placar.ok
    for tentativa in (1, 2, 3):
        r = placar.abrir(pasta, "TelaInicio", {}, fotos, f"C-guia-{JANELA}-{tentativa}")
        try:
            r.entrar("Ana")
            ajustar(r)
            r.esperar(lambda: r.tem_igual("Informar UF e CNPJ"))
            time.sleep(1)
            pre = r.textos_para_clicar()
            copiar = [(x, y) for x, y, t in pre if t == "Copiar a busca"]
            r.clicar_em(*copiar[0])
            t0 = time.time()
            # O aviso precisa estar à vista e o clique liberado após o movimento da tela.
            informar = []
            while time.time() - t0 < 2.95:
                tx = r.textos_para_clicar()
                if onde(r, VAZIA, tx):
                    informar = [(x, y) for x, y, t in tx if nav.simples(t) == nav.simples("Informar UF e CNPJ")]
                    if informar:
                        break
            if not informar:
                continue
            r.clicar_em(*informar[0])
            # O-1 da revisão do VIS2/AV-1: as POSIÇÕES (a orientação em cima, o aviso abaixo, a tela abaixo dos dois)
            # passaram para o D, onde a guia já está parada quando o aviso aparece (sem corrida contra os 3 s). Aqui fica
            # só o que é do C: o aviso do Início atravessa a troca de tela e aparece junto da orientação da guia, numa
            # leitura. Se não couber nos 3 s do aviso, a tentativa não vale (e, nas três, o C fica INCONCLUSIVO).
            juntos = None
            while time.time() - t0 < 2.95:
                tx = r.textos()
                if onde(r, GUIA, tx) and onde(r, VAZIA, tx):
                    juntos = tx
                    break
            f = r.foto("-guia-e-aviso")
            if juntos is None:
                print(f"INSTRUMENTAÇÃO C: a sequência passou dos 3 s do aviso (tentativa {tentativa}, "
                      f"{time.time() - t0:.1f} s); repetindo", flush=True)
                continue
            ok("C: o aviso do Início atravessa a troca de tela e aparece junto da orientação da guia", True, f)
            return
        finally:
            r.fechar()
    ok("C: a sequência coube nos 3 s do aviso em alguma das 3 tentativas", False, "INSTRUMENTAÇÃO: máquina lenta")


SENHA_TROCADA = "Senha trocada."
RAIZ = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
# Curvas que passam do alvo e voltam (ou feitas à mão): com elas, uma leitura no meio da animação não vale pelo fim.
CURVAS_QUE_PASSAM = ("Back", "Elastic", "Bounce", "Bezier")



def posicoes_de(tx):
    """(guia, aviso, seta) de uma leitura com a orientação da guia, o aviso e a seta; senão None."""
    g, av, st = onde(None, GUIA, tx), onde(None, SENHA_TROCADA, tx), geo_em(tx, TOPO)
    return (g[0], av[0], st) if g and av and st else None


def decidir_posicoes(lidas):
    """As posições do D (O-1, CI de 18/11 e INT9-R1), sem tela: `lidas` são as leituras em ordem, todas com o aviso à
    vista (a 1ª é a do ver_aviso). Devolve (retrato, modo, nao_pararam):
    - duas leituras SEGUIDAS com o aviso e a seta no mesmo lugar: o "parado" (O-1); o retrato é a 2ª;
    - sem par igual e UMA leitura válida: vale ela (enquanto o aviso entra, o aviso não se move e a tela só desce,
      sem passar do alvo: a premissa, conferida no código pelo premissa_do_d);
    - sem par igual e DUAS OU MAIS válidas: só valem se a orientação e o aviso ficaram no mesmo lugar e a seta só
      desceu (a animação em curso), e julga-se a última; senão, `nao_pararam` descreve as posições (reprova);
    - nenhuma válida: (None, "", "").
    O roteiro e a prova (t042_evid/ci_44262875318/replay_posicoes_v3.py) usam esta mesma função."""
    anterior = None
    for k, tx in enumerate(lidas):
        agora = posicoes_de(tx)
        par = agora[1:] if agora else None
        if k > 0 and par is not None and par == anterior:
            return tx, "duas leituras iguais", ""
        anterior = par
    validas = [tx for tx in lidas if posicoes_de(tx)]
    if len(validas) == 1:
        return validas[0], "uma leitura só (a tela só desce enquanto o aviso entra)", ""
    if len(validas) >= 2:
        serie = [posicoes_de(tx) for tx in validas]
        g0, a0 = serie[0][0], serie[0][1]
        ys = [s[2][1] for s in serie]
        if all(g == g0 and a == a0 for g, a, _ in serie) and all(y1 <= y2 for y1, y2 in zip(ys, ys[1:])):
            return validas[-1], f"{len(validas)} leituras diferentes, a seta só desceu", ""
        return None, "", "; ".join(f"guia y={g[1]} aviso y={a[1]} seta y={s[1]}" for g, a, s in serie)
    return None, "", ""


def premissa_do_d(raiz=RAIZ):
    """INT9-R2 (revisão da integ9, 18/11/2026): as posições do D podem ser julgadas por uma leitura tirada no meio da
    animação porque, enquanto o aviso ENTRA, nada passa do alvo: a tela só desce (Main.qml, a margem de cima da pilha),
    o aviso não anima o y (Aviso.qml) e a orientação da guia só muda de altura com curva que não volta
    (Notificacao.qml). Confere isso no código do computador. Devolve a lista de problemas (vazia: a premissa vale).
    (Quando o aviso SAI, a tela sobe com o aviso ainda à vista: isso só pode reprovar à toa, nunca aprovar.)"""
    problemas = []
    for pasta in ("app/qml", "android/rust/qml"):
        if pasta != "app/qml":  # Android suspenso na 0.9.20.
            continue
        def ler_qml(nome):
            with open(os.path.join(raiz, pasta, nome), encoding="utf-8") as f:
                return f.read()
        main, aviso, notif = ler_qml("Main.qml"), ler_qml("Aviso.qml"), ler_qml("Notificacao.qml")
        descida = re.findall(r"Behavior on anchors\.topMargin\s*\{([^{}]*\{[^{}]*\}[^{}]*)\}", main)
        if len(descida) != 1:
            problemas.append(f"{pasta}/Main.qml: {len(descida)} animações da margem de cima (esperada 1)")
        for corpo in descida:
            if "NumberAnimation" not in corpo:
                problemas.append(f"{pasta}/Main.qml: a descida da tela não é um NumberAnimation")
            for curva in re.findall(r"Easing\.(\w+)", corpo):
                if any(c in curva for c in CURVAS_QUE_PASSAM):
                    problemas.append(f"{pasta}/Main.qml: a descida da tela usa a curva {curva}, que passa do alvo")
        # INT9-R9: qualquer animação do y ou do topo (Behavior on, NumberAnimation/SmoothedAnimation on, YAnimator,
        # property/properties de uma animação), o y fora da conta `topo + espaco` e o aviso preso por âncora vertical.
        if re.search(r"\bon\s+(y|topo)\b|YAnimator|property:\s*\"(y|topo)\"|properties:\s*\"[^\"]*\b(y|topo)\b", aviso):
            problemas.append(f"{pasta}/Aviso.qml: o aviso anima o y ou o topo")
        if not re.search(r"(?m)^    y: topo \+ espaco$", aviso):
            problemas.append(f"{pasta}/Aviso.qml: o y do aviso não é mais `topo + espaco`")
        if re.search(r"(?m)^    anchors\.(top|bottom|verticalCenter|fill|centerIn|baseline)\b", aviso):
            problemas.append(f"{pasta}/Aviso.qml: o aviso está preso por âncora vertical")
        instancia = re.findall(r"(?m)^    Aviso \{([^{}]*)\}", main)
        if len(instancia) != 1:
            problemas.append(f"{pasta}/Main.qml: {len(instancia)} avisos rápidos (esperado 1, sem blocos dentro)")
        for corpo in instancia:
            if re.search(r"Behavior|Animation|Animator|anchors\.|\by\s*:", corpo):
                problemas.append(f"{pasta}/Main.qml: o aviso rápido ganhou animação, âncora ou y próprio")
        for alvo, corpo in re.findall(r"Behavior on (\w+)\s*\{([^{}]*\{[^{}]*\}[^{}]*)\}", notif):
            if alvo in ("height", "implicitHeight"):
                for curva in re.findall(r"Easing\.(\w+)", corpo):
                    if any(c in curva for c in CURVAS_QUE_PASSAM):
                        problemas.append(f"{pasta}/Notificacao.qml: a altura ({alvo}) usa a curva {curva}, que passa do alvo")
                if "SpringAnimation" in corpo:
                    problemas.append(f"{pasta}/Notificacao.qml: a altura ({alvo}) usa SpringAnimation")
    return problemas


def cenario_d(placar, fotos, pasta):
    """D. Com a guia aberta (Configurações › Loja, "informe a UF e o CNPJ"), um aviso na mesma tela ("Senha trocada.",
    da "Minha senha"): o toque fecha só o aviso, bem antes do tempo dele (medido num controle sem toque, na mesma
    rodada: CI-1), e a orientação da guia continua. Começar na tela da guia tira a corrida contra os 3 s (a navegação
    ficava no meio)."""
    ok = placar.ok
    r = placar.abrir(pasta, "TelaInicio", {}, fotos, f"D-toque-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem_igual("Informar UF e CNPJ"))
        time.sleep(1)
        r.clicar("Informar UF e CNPJ")
        if not ok("D: a guia abre em Configurações", r.esperar(lambda: onde(r, GUIA), 8), r.foto("-guia")):
            return
        time.sleep(1)
        # Os três campos da "Minha senha": o rótulo fica em cima do campo; o toque vai no campo, logo abaixo (antes,
        # rola até o rótulo e o campo ficarem à vista).
        def ponto_na_loja(rotulo, deslocamento):
            # O despejo também dá posições atrás do vão e abaixo do recorte.
            for _ in range(12):
                tx = r.textos_para_clicar()
                area = geo_em(tx, "rolagemDasConfiguracoes")
                vao = base.vao_da_tela(tx)
                p = next(((x, y) for x, y, t in tx if t == rotulo), None)
                if not p or not area:
                    return None
                x, y = p
                alvo = y + deslocamento
                coberto = vao and vao["altura"] and vao["corte"] <= alvo < vao["corte"] + vao["altura"]
                if (area[1] <= y and alvo < r.altura() - 20 and not coberto
                        and (0, 0, f"RECORTE:{x},{y}") not in tx):
                    return x, alvo
                xdo("mousemove", str(x), str(area[1] + 40), "click", "4" if y < area[1] else "5")
                time.sleep(0.5)
            return None

        def campo(rotulo):
            if not nav.CELULAR:
                return ponto_na_loja(rotulo, 32)
            for _ in range(3):
                r.rolar_ate(rotulo)
                time.sleep(0.4)
                # A posição só vale parada: depois de um aviso, a tela volta ao lugar (e um toque numa posição velha
                # caía na pílula "Sobre", no celular).
                p = parado(r, rotulo) if any(nav.simples(t) == nav.simples(rotulo) for _, _, t in r.textos()) else None
                achados = [(x, y) for x, y, t in r.textos() if nav.simples(t) == nav.simples(rotulo)] if p else []
                for x, y in achados:
                    if y + 50 < r.altura():
                        return x, y + 28
                if not achados:
                    return None
                # O rótulo entrou na janela, mas o campo dele ficou cortado pela borda de baixo: o rolar_ate para
                # com o rótulo a até 30 px da borda, e o campo vem uns 50 px abaixo dele (integ6, janela estreita,
                # 15/11: "Nova senha" em y = 951 de 1000). Rola mais um pouco, como a pessoa faria, e confere de novo.
                if nav.CELULAR:
                    arrastar_para_cima(0.15)
                else:
                    xdo("mousemove", "300", str(r.altura() // 2))
                    for _ in range(2):
                        xdo("click", "5")
                    time.sleep(0.4)
            return None
        senha = nav.SENHA["Ana"]

        def trocar(atual, nova, quem):
            """Preenche a "Minha senha" e clica em "Trocar minha senha"; devolve a hora do clique."""
            for rotulo, texto in (("Senha atual", atual), ("Nova senha", nova), ("Repita a nova senha", nova)):
                pos = campo(rotulo)
                if not ok(f"D ({quem}): achei o campo {rotulo}", pos is not None, r.foto(f"-campos-{quem}")):
                    return None
                r.clicar_em(*pos)
                time.sleep(0.3)
                if not nav.CELULAR:
                    tx = r.textos_para_clicar()
                    if not any(t == rotulo and (x, y, "TESTE_ROTULO_COM_FOCO") in tx for x, y, t in tx):
                        raise AssertionError(f"o foco não chegou a {rotulo}")
                xdo("type", "--delay", "60", texto)
            if not nav.CELULAR:
                ponto = ponto_na_loja("Trocar minha senha", 0)
                if not ponto:
                    raise AssertionError("Trocar minha senha não ficou à vista")
                r.clicar_em(*ponto)
                return time.time()
            r.rolar_ate("Trocar minha senha")
            p_btn = parado(r, "Trocar minha senha")
            botao = [p_btn] if p_btn else [(x, y) for x, y, t in r.textos() if t == "Trocar minha senha"]
            r.clicar_em(*botao[0])
            return time.time()

        primeira = {}

        def ver_aviso(t0, limite=8.0):
            """O aviso e quando foi visto pela 1ª vez. A troca da senha leva tempo (a senha é guardada com uma conta
            lenta de propósito), e na máquina da CI o aviso apareceu depois de 2 s: o prazo é de 8 s. Guarda a leitura
            em que o viu (primeira["textos"]): ela também conta para as "posições paradas"."""
            while time.time() - t0 < limite:
                tx = r.textos()
                agora = onde(r, SENHA_TROCADA, tx)
                if agora:
                    primeira["textos"] = tx
                    return agora[0], time.time()
            return None, None

        def ler_e_tocar(t0, alvo, limite=8.0):
            """A leitura dos textos e o toque no ponto do aviso, num comando só do xdotool (o programa atende os dois em
            ordem). Devolve o aviso e a hora, quando a leitura feita junto com o toque o mostra; senão, (None, None)."""
            while time.time() - t0 < limite:
                with open(r.saida) as fh:
                    antes = fh.read().count("TEXTOS-DA-TELA-FIM")
                xdo("key", "ctrl+shift+F12", "mousemove", str(alvo[0]), str(alvo[1]), "mousedown", "1", "mouseup", "1")
                tx = None
                for _ in range(50):
                    time.sleep(0.2)
                    with open(r.saida) as fh:
                        tudo = fh.read()
                    if tudo.count("TEXTOS-DA-TELA-FIM") > antes:
                        bloco = tudo.split("TEXTOS-DA-TELA-INICIO")[-1].split("TEXTOS-DA-TELA-FIM")[0]
                        tx = []
                        for linha in bloco.splitlines():
                            p = linha.split("\t")
                            if len(p) == 3 and p[0].lstrip("-").isdigit() and p[1].lstrip("-").isdigit():
                                tx.append((int(p[0]), int(p[1]), p[2]))
                        break
                if tx is None:
                    return None, None
                agora = onde(r, SENHA_TROCADA, tx)
                if agora:
                    return agora[0], time.time()
                time.sleep(0.2)
            return None, None

        def ate_sumir(desde, limite=12.0):
            # R-3 da re-revisão 3: a hora do sumiço é o meio entre o fim da última leitura que ainda viu o aviso e o
            # fim da primeira que não o viu (antes, a hora de ANTES da leitura que não viu: com leituras lentas, o
            # tempo saía até uma leitura mais curto).
            sumiu, ultimo, visto_por_ultimo = None, [], desde
            while time.time() - desde < limite:
                ultimo = r.textos()
                fim = time.time()
                if not onde(r, SENHA_TROCADA, ultimo):
                    sumiu = (visto_por_ultimo + fim) / 2
                    break
                visto_por_ultimo = fim
                time.sleep(0.1)
            return sumiu, ultimo

        # CI-1 (16/11/2026, depois da CI de ensaio do G1b): o critério era "sumiu antes de 2,9 s desde o clique", e
        # numa máquina lenta o aviso nem tinha aparecido em 2 s. Agora há um CONTROLE na mesma rodada:
        # 1. sem toque, mede quanto tempo o aviso fica na tela NESTA máquina (os 3 s dele mais as animações, que com a
        #    guia aberta ficam lentas no desenho por software, o H25);
        # 2. a senha volta à de antes, e o toque vem logo que o aviso aparece: com o toque, ele fica na tela no máximo
        #    70% do tempo do controle. Assim foi o toque, e não o tempo, que o fechou. (Na janela larga desta máquina:
        #    2,1 s sem toque e 1,2 s com toque; sem o toque de verdade, 2,4 s.)
        # O programa não muda: só o roteiro espera mais e mede contra o controle.
        if NO_VAO[0]:
            d_no_vao(r, placar, trocar, ver_aviso, ate_sumir, senha)
            return
        t0 = trocar(senha, senha + "9", "controle")
        if t0 is None:
            return
        aviso, visto = ver_aviso(t0)
        if not ok("D: o aviso da senha trocada aparece (com a guia aberta)", aviso is not None, r.foto("-aviso")):
            return
        alvo_do_toque = aviso  # onde o aviso aparece; a rodada com o toque toca aqui (ler_e_tocar)
        # O-1: as posições do C, aqui, com a guia já parada: duas leituras seguidas iguais (o aviso e a seta no mesmo
        # lugar), enquanto o aviso está na tela.
        # CI de 18/11 (44232537886 e 44243237034): com cada leitura levando ~2,5 s, o aviso aparece em só DUAS leituras,
        # iguais; a primeira era gasta pelo ver_aviso e o laço só via uma. A leitura do ver_aviso conta como a 1ª.
        # CI de 18/11 (44262875318): numa máquina mais lenta, o aviso (~3,2 s) apareceu numa leitura SÓ. Duas iguais
        # seguidas continuam sendo o "parado". Sem par igual (INT9-R1, revisão da integ9):
        # - UMA leitura válida: vale ela. Enquanto o aviso ENTRA, o aviso não se move e a tela só desce, sem passar do
        #   alvo (a premissa, conferida no código pelo premissa_do_d): se nada se sobrepõe nela, nada se sobrepõe no fim.
        # - DUAS OU MAIS, diferentes: só valem se a orientação e o aviso ficaram no mesmo lugar e a seta só desceu
        #   (a animação em curso); julga-se a última. Posições que vão e voltam reprovam ("não pararam").
        # (Quando o aviso SAI, a tela sobe com ele ainda à vista: isso só pode reprovar à toa, nunca aprovar.)
        # Prova: t042_evid/ci_44262875318/replay_posicoes_v3.py.
        lidas = [primeira["textos"]] if primeira.get("textos") else []
        while not (lidas and decidir_posicoes(lidas)[1] == "duas leituras iguais") \
                and onde(r, SENHA_TROCADA, tx := r.textos()):
            lidas.append(tx)
        retrato, modo, nao_pararam = decidir_posicoes(lidas)
        validas = [tx for tx in lidas if posicoes_de(tx)]
        print(f"MEDIDA D: {len(validas)} leitura(s) válida(s) com o aviso na tela", flush=True)
        problemas = premissa_do_d()
        ok("D (premissa, no código QML da árvore): enquanto o aviso entra, a tela só desce e nada passa do alvo "
           "(Main, Aviso e Notificacao)",
           not problemas, "; ".join(problemas))
        f = r.foto("-posicoes")
        if nao_pararam:
            ok("D: as posições pararam (ou a seta só desceu) com o aviso na tela", False,
               f"{f} as posições NÃO pararam em {len(validas)} leituras: {nao_pararam}")
        elif retrato is None:
            ok("D: posições lidas com o aviso na tela", False, f"{f} INSTRUMENTAÇÃO: nenhuma leitura com a orientação, o aviso e a seta")
        else:
            g, a2, seta = onde(r, GUIA, retrato)[0], onde(r, SENHA_TROCADA, retrato)[0], geo_em(retrato, TOPO)
            print(f"MEDIDA D: posições por {modo}: guia y={g[1]} aviso y={a2[1]} seta y={seta[1]}", flush=True)
            cg, ca = cartao(retrato, CARTAO_DA_GUIA, g), cartao(retrato, AVISO, a2)
            ok("D: a orientação em cima, o aviso abaixo dela, a tela abaixo dos dois (nada sobreposto)",
               cg is not None and ca is not None and pe(cg) <= ca[1] and pe(ca) <= seta[1],
               f"{f} guia {cg} aviso {ca} seta y={seta[1]} ({modo})")
        sumiu, depois = ate_sumir(visto)
        natural = None if sumiu is None else sumiu - visto
        # INT9-R7 (19/11/2026): o programa diz como o aviso fechou (TESTE_AVISO_FECHADO). No controle, "tempo": prova que a
        # linha separa os dois casos. Um programa de antes não diz nada (None): vale o critério antigo, pelo tempo.
        como_controle = fechado_por(depois)
        # Estabilização de 25/11/2026 (JNAP, CI 45574350469): o controle mediu 1,49 s contra o mínimo de 1,5 s, com o
        # programa dizendo "fechou pelo tempo": a primeira leitura que viu o aviso chegou tarde (leituras lentas). Com a
        # linha do programa, vale o que ele diz (veja `controle_valido`); o tempo fica na mensagem, para informação.
        ok("D (controle): sem toque, o aviso some sozinho e a orientação da guia continua",
           controle_valido(natural, como_controle) and bool(onde(r, GUIA, depois)),
           f"{r.foto('-controle')} na tela por {natural if natural is None else round(natural, 2)} s; "
           f"o programa diz: {como_controle}")
        if natural is None:
            return
        if como_controle is not None:
            ok("D (controle): o programa diz que o aviso fechou pelo tempo", como_controle == "tempo",
               f"{r.foto('-controle-como')} TESTE_AVISO_FECHADO:{como_controle}")
        t0 = trocar(senha + "9", senha, "toque")
        if t0 is None:
            return
        # RUSTINHO_AVISOS_SEM_TOQUE=1: prova do próprio critério (o roteiro não toca; o D tem de reprovar).
        if os.environ.get("RUSTINHO_AVISOS_SEM_TOQUE"):
            aviso, visto = ver_aviso(t0)
        else:
            # INT9-R7 (CI 44560815402: o programa disse "fechou pelo tempo"): na máquina da CI, com a guia aberta, o
            # programa atende os acontecimentos com segundos de atraso; o roteiro via o aviso numa leitura e só então
            # tocava, e o toque era atendido depois de o aviso vencer (3 s). Agora a leitura e o toque vão juntos, num
            # comando só: o programa atende os dois em ordem, e a leitura (feita logo antes do toque) diz se o aviso
            # estava lá quando o toque chegou. Sem o aviso ainda, o toque cai no espaço vazio do cabeçalho (o aviso
            # aparece no meio, acima do título, que fica à esquerda) e a dupla se repete.
            aviso, visto = ler_e_tocar(t0, alvo_do_toque)
        tocou = visto
        if not ok("D: o aviso aparece de novo (a senha voltou à de antes)", aviso is not None, r.foto("-aviso-2")):
            return
        sumiu, depois = ate_sumir(visto)
        # Contado do toque (sem o toque, do momento em que foi visto, como no controle).
        com_toque = None if sumiu is None else sumiu - tocou
        f = r.foto("-depois-do-toque")
        como = fechado_por(depois)
        print(f"MEDIDA D: na tela sem toque {round(natural, 2)} s; com toque "
              f"{com_toque if com_toque is None else round(com_toque, 2)} s; o programa diz que fechou por: {como}",
              flush=True)
        if como is not None and como_controle is not None:
            # INT9-R7: pelo que o programa diz, e não pelo tempo. Na máquina da CI, com a guia aberta, o programa atende
            # o toque e a leitura com segundos de atraso, e o aviso vive 3 s: o tempo não separa os dois casos
            # (s2_evid/d/RESULTADO_R7v4.md). Os tempos ficam na linha MEDIDA, só para informação.
            ok("D: o toque fecha só o aviso (o programa diz que fechou pelo toque; no controle, pelo tempo); a "
               "orientação da guia continua", sumiu is not None and como == "toque" and bool(onde(r, GUIA, depois)),
               f"{f} TESTE_AVISO_FECHADO:{como}; com o toque: {com_toque if com_toque is None else round(com_toque, 2)} "
               f"s; sem o toque: {round(natural, 2)} s; guia={bool(onde(r, GUIA, depois))}")
        else:
            ok("D: o toque fecha só o aviso (no máximo 70% do tempo dele, medido no controle); a orientação da guia "
               "continua (programa sem a linha TESTE_AVISO_FECHADO: pelo tempo)",
               com_toque is not None and com_toque <= 0.7 * natural and bool(onde(r, GUIA, depois)),
               f"{f} com o toque: {com_toque if com_toque is None else round(com_toque, 2)} s; sem o toque: "
               f"{round(natural, 2)} s; guia={bool(onde(r, GUIA, depois))}")
    finally:
        r.fechar()


def d_no_vao(r, placar, trocar, ver_aviso, ate_sumir, senha):
    """O D com o vão: o lugar do aviso, com a guia na tela; ele passa sozinho e, na segunda vez, sai com um clique na frase."""
    ok = placar.ok
    r.dispensar_avisos()
    t0 = trocar(senha, senha + "9", "controle")
    if t0 is None:
        return
    aviso, visto = ver_aviso(t0)
    if not ok("D: o aviso da senha trocada aparece (com a guia aberta)", aviso is not None, r.foto("-aviso")):
        return
    # Com a frase da guia, que é fixa, o vão tem a seta.
    t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, SENHA_TROCADA, fixo=True) == "")
    f = r.foto("-posicoes")
    ok("D: com a guia aberta, o aviso é uma pílula inteira dentro do vão, com a seta no canto dele",
       base.pilula_no_vao(t, SENHA_TROCADA, fixo=True) == "", f"{f} {base.pilula_no_vao(t, SENHA_TROCADA, fixo=True)}")
    guia, pilula, seta = base.pilula_com(t, GUIA), base.pilula_com(t, SENHA_TROCADA), base.setas_da_tela(t)[0]
    partes = [p for p in (guia and guia["ret"], pilula and pilula["ret"], seta) if p]
    ok("D: a orientação da guia, o aviso e a seta da tela, os três à vista, sem um por cima do outro",
       base.pilula_no_vao(t, GUIA, fixo=True) == "" and len(partes) == 3
       and not any(base.se_cruzam(a, b) for i, a in enumerate(partes) for b in partes[i + 1:]),
       f"{f} guia {guia and guia['ret']} aviso {pilula and pilula['ret']} seta {seta}")
    sumiu, depois = ate_sumir(visto, some_ate())
    natural, como_controle = None if sumiu is None else sumiu - visto, fechado_por(depois)
    print(f"MEDIDA D: na tela sem toque {None if natural is None else round(natural, 2)} s", flush=True)
    ok("D (controle): sem toque, o aviso some sozinho, pelo tempo, e a orientação da guia continua",
       controle_valido(natural, como_controle) and como_controle == "tempo"
       and not base.pilula_no_vao(r.esperar_vao(), GUIA, fixo=True),
       f"{r.foto('-controle')} o programa diz: {como_controle}")
    t0 = trocar(senha + "9", senha, "toque")
    if t0 is None:
        return
    aviso, visto = ver_aviso(t0)
    if not ok("D: o aviso aparece de novo (a senha voltou à de antes)", aviso is not None, r.foto("-aviso-2")):
        return
    # Com o vão ainda se mexendo, o clique é descartado (N6): a pessoa clica no que já parou.
    r.esperar_vao(lambda tx: base.pilula_no_vao(tx, SENHA_TROCADA, fixo=True) == "")
    if not os.environ.get("RUSTINHO_AVISOS_SEM_TOQUE"):
        r.clicar_na_pilula(SENHA_TROCADA, "frase")
    sumiu, depois = ate_sumir(time.time(), some_ate())
    ok("D: o clique na frase dispensa só o aviso (o programa diz que fechou pelo toque; no controle, pelo tempo); a "
       "orientação da guia continua", sumiu is not None and fechado_por(depois) == "toque"
       and not base.pilula_no_vao(r.esperar_vao(), GUIA, fixo=True),
       f"{r.foto('-depois-do-toque')} TESTE_AVISO_FECHADO:{fechado_por(depois)}")


def valor_da_busca(r):
    """O texto digitado na busca do Início (o campo mostra o que foi digitado)."""
    for _, _, t in r.textos():
        if t.startswith("fil"):
            return t
    return ""


def cenario_e(placar, fotos, pasta):
    if not nav.CELULAR:
        e_no_computador(placar, fotos, pasta)
        return
    ok = placar.ok
    r = placar.abrir(pasta, "TelaConfiguracoes", {"secao": "backup"}, fotos, f"E-rolagem-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem("Fazer backup agora"), 15)
        r.rolar_ate("Fazer backup agora")
        # O primeiro backup muda o texto acima do botão ("Ainda não teve nenhum backup" → "Último backup hoje às …"):
        # um backup antes, para a posição de referência ser a do conteúdo que não muda mais.
        r.clicar("Fazer backup agora")
        r.esperar(lambda: onde(r, BACKUP), 20)
        r.esperar(lambda: not onde(r, BACKUP), 8)
        time.sleep(0.8)
        # B-7 da revisão do VIS2/AV-1: antes, o botão já estava à vista e nada rolava; o "não alterar a rolagem
        # interna" ficava sem prova. Agora a página rola de verdade (o botão sobe pelo menos 40 px e continua à vista)
        # antes de medir.
        b_topo = onde(r, "Fazer backup agora")[0][1]
        for _ in range(20):
            if b_topo - onde(r, "Fazer backup agora")[0][1] >= 40:
                break
            if nav.CELULAR:
                arrastar_para_cima(0.06)
            else:
                xdo("mousemove", str(min(600, 300 if JANELA == "estreita" else 600)), str(r.altura() // 2), "click", "5")
                time.sleep(0.4)
        time.sleep(0.8)
        p0 = parado(r, "Fazer backup agora")
        b0 = p0[1] if p0 else onde(r, "Fazer backup agora")[0][1]
        f = r.foto("-antes")
        # A lista de textos dá a posição mesmo do que está escondido sob o que fica fixo no alto (no computador, as abas;
        # no celular, o cabeçalho). Na janela larga, uma volta da roda (72 px) deixa a metade de cima do botão escondida,
        # e o clique no meio do texto caía nas abas (integ7, 16/11/2026). O clique vai na parte de baixo do botão, a um
        # terço da altura dele abaixo do meio, e é ela que tem de estar à vista: abaixo de onde o conteúdo começa.
        tx = r.textos()
        lugar_do_botao, conteudo = geo_em(tx, BOTAO_DO_BACKUP), geo_em(tx, CONTEUDO)
        corte = conteudo[1] if conteudo else None
        abaixo = lugar_do_botao[3] // 3 if lugar_do_botao else 0
        clique = b0 + abaixo
        if not ok("E: a página rolou antes de medir (o botão subiu pelo menos 40 px e o ponto do clique, na parte de "
                  "baixo dele, está à vista, abaixo da faixa fixa das abas)",
                  b_topo - b0 >= 40 and corte is not None and max(corte + 4, 60) <= clique < r.altura() - 30
                  and lugar_do_botao is not None and lugar_do_botao[1] < clique < pe(lugar_do_botao),
                  f"{f} botão {b_topo} → {b0}, no lugar {lugar_do_botao}; o conteúdo começa em {corte}; o clique em {clique}"):
            return
        for jeito in ("sozinho", "toque"):
            botao = parado(r, "Fazer backup agora")  # o clique na posição de agora, parada
            if botao:
                r.clicar_em(botao[0], botao[1] + abaixo)
            apareceu = r.esperar(lambda: onde(r, BACKUP), 20)
            time.sleep(0.4)
            f = r.foto(f"-{jeito}-com-aviso")
            b1 = onde(r, "Fazer backup agora")[0][1] if apareceu else None
            if not ok(f"E ({jeito}): com o aviso, o botão desce pelo espaço do aviso", apareceu and b1 >= b0 + 20,
                      f"{f} botão {b0} → {b1}"):
                return
            if jeito == "toque":
                r.clicar(BACKUP)
            sumiu = r.esperar(lambda: not onde(r, BACKUP), 8)
            time.sleep(0.5)  # a volta de 140 ms
            f = r.foto(f"-{jeito}-depois")
            b2 = onde(r, "Fazer backup agora")[0][1]
            ok(f"E ({jeito}): o aviso some e o botão volta ao mesmo lugar (a rolagem interna não mudou)",
               sumiu and abs(b2 - b0) <= 2, f"{f} botão {b0} → {b1} → {b2}")
    finally:
        r.fechar()


COPIADO = "Copiado."
PASTA_DOS_BACKUPS = "Pasta dos backups"


def e_no_computador(placar, fotos, pasta):
    """O E no computador, com o vão ou com o cartão do alto: a página rolada, o "Copiar" da pasta dos backups."""
    ok = placar.ok
    r = placar.abrir(pasta, "TelaConfiguracoes", {"secao": "backup"}, fotos, f"E-rolagem-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem("Fazer backup agora"), 15)
        if NO_VAO[0]:
            r.dispensar_avisos()

        def copiar(tx):
            """O "Copiar" na altura do campo da pasta, logo abaixo do rótulo."""
            rotulo = onde(r, PASTA_DOS_BACKUPS, tx)
            return next(((x, y) for x, y, t in tx if rotulo and t == "Copiar" and 15 <= y - rotulo[0][1] <= 60), None)
        for _ in range(12):
            tx = r.textos()
            alvo = copiar(tx)
            if (base.rolagem_de(tx, CONTEUDO) or 0) >= 40 and alvo and alvo[1] < r.altura() - 25:
                break
            xdo("mousemove", "600" if JANELA != "estreita" else "300", str(r.altura() // 2), "click", "5")
            time.sleep(0.6)
        parado(r, PASTA_DOS_BACKUPS)
        tirar_o_ponteiro()
        antes = r.textos()
        rolada, alvo = base.rolagem_de(antes, CONTEUDO), copiar(antes)
        y0 = onde(r, PASTA_DOS_BACKUPS, antes)[0][1]
        f = r.foto("-antes")
        if not ok("E: a página está rolada (pelo menos 40 px), com o \"Copiar\" da pasta dos backups à vista",
                  (rolada or 0) >= 40 and alvo is not None and alvo[1] < r.altura() - 25, f"{f} rolagem {rolada}, botão {alvo}"):
            return
        for jeito in ("sozinho", "toque"):
            r.clicar_em(*alvo)
            if not ok(f"E ({jeito}): o aviso aparece", r.esperar(lambda: onde(r, COPIADO), 6), r.foto(f"-{jeito}-sem-aviso")):
                return
            if NO_VAO[0]:
                t = ver_pilula(r, placar, f"E ({jeito})", COPIADO, antes, f"-{jeito}-com-aviso")
            else:
                time.sleep(0.4)
                t = r.textos()
                y1 = onde(r, PASTA_DOS_BACKUPS, t)[0][1]
                ok(f"E ({jeito}): com o aviso, a página desce pelo espaço dele", y1 >= y0 + 20,
                   f"{r.foto(f'-{jeito}-com-aviso')} {y0} → {y1}")
            ok(f"E ({jeito}): com o aviso, a rolagem interna é a mesma", base.rolagem_de(t, CONTEUDO) == rolada,
               f"{rolada} → {base.rolagem_de(t, CONTEUDO)}")
            if jeito == "toque" and NO_VAO[0]:
                # Em qualquer parte do preto (dono, 30/12/2026, 9h05). Na própria frase, o F e o D.
                r.clicar_no_preto()
            elif jeito == "toque":
                r.clicar(COPIADO)
            sumiu = r.esperar(lambda: not onde(r, COPIADO), some_ate())
            como = fechado_por(r.textos())
            tirar_o_ponteiro()  # e o tempo da volta
            depois = r.esperar_vao()
            f = r.foto(f"-{jeito}-depois")
            ok(f"E ({jeito}): o aviso some ({'pelo clique no preto' if jeito == 'toque' else 'pelo tempo'}) e a tela volta a ser a "
               "mesma, no mesmo lugar e com a mesma rolagem",
               sumiu and como == ("toque" if jeito == "toque" else "tempo") and voltou_igual(antes, depois) == []
               and base.rolagem_de(depois, CONTEUDO) == rolada,
               f"{f} fechado por {como}; rolagem {rolada} → {base.rolagem_de(depois, CONTEUDO)}; "
               f"{voltou_igual(antes, depois)[:4]}")
    finally:
        r.fechar()


def cenario_f(placar, fotos, pasta):
    ok = placar.ok
    r = placar.abrir(pasta, "TelaInicio", {}, fotos, f"F-foco-{JANELA}")
    try:
        r.entrar("Ana")
        ajustar(r)
        r.esperar(lambda: r.tem("Vender / Receber"), 15)
        time.sleep(1)
        if NO_VAO[0]:
            r.dispensar_avisos()
        busca = geo(r, "buscaDaInicio")
        r.clicar_em(busca[0] + busca[2] // 2, busca[1] + busca[3] // 2)
        time.sleep(0.4)
        xdo("type", "--delay", "70", "fil")
        time.sleep(0.4)
        # 1) O aviso some sozinho; depois, continuar digitando.
        r.clicar("Copiar a busca")
        apareceu = r.esperar(lambda: onde(r, "Copiado."), 4)
        f = r.foto("-sozinho-com-aviso")
        if not ok("F (sozinho): o aviso aparece com a busca digitada", apareceu, f):
            return
        if NO_VAO[0]:
            t = r.esperar_vao(lambda tx: base.pilula_no_vao(tx, "Copiado.") == "")
            ok("F (sozinho): com o aviso no vão, a busca, acima dele, não se mexe",
               base.pilula_no_vao(t, "Copiado.") == "" and geo_em(t, "buscaDaInicio") == busca,
               f"{f} {base.pilula_no_vao(t, 'Copiado.')} busca {busca} → {geo_em(t, 'buscaDaInicio')}")
        sumiu = r.esperar(lambda: not onde(r, "Copiado."), some_ate())
        time.sleep(0.5)
        xdo("type", "--delay", "70", "tro")
        time.sleep(0.6)
        f = r.foto("-sozinho-depois")
        ok("F (sozinho): o aviso some, o foco continua na busca e o texto digitado fica (fil + tro)",
           sumiu and valor_da_busca(r) == "filtro", f"{f} busca={valor_da_busca(r)!r}")
        busca1 = geo(r, "buscaDaInicio")
        ok("F (sozinho): a busca voltou ao lugar de antes", abs(busca1[1] - busca[1]) <= 2,
           f"{f} busca y {busca[1]} → {busca1[1]}")
        # 2) Fechar com um toque e digitar logo em seguida (durante a volta de 140 ms).
        r.clicar("Copiar a busca")
        apareceu = r.esperar(lambda: onde(r, "Copiado."), 4)
        if not ok("F (toque): o aviso aparece de novo", apareceu, r.foto("-toque-com-aviso")):
            return
        if NO_VAO[0]:
            r.esperar_vao(lambda tx: base.pilula_no_vao(tx, "Copiado.") == "")
            r.clicar_na_pilula("Copiado.", "frase")
        else:
            r.clicar("Copiado.")
        xdo("type", "--delay", "40", "s")
        time.sleep(0.8)
        f = r.foto("-toque-depois")
        ok("F (toque): fechado com o toque, o que se digita logo em seguida vai para a busca (filtros)",
           not onde(r, "Copiado.") and valor_da_busca(r) == "filtros", f"{f} busca={valor_da_busca(r)!r}")
        busca2 = geo(r, "buscaDaInicio")
        ok("F (toque): a busca voltou ao lugar de antes", abs(busca2[1] - busca[1]) <= 2,
           f"{f} busca y {busca[1]} → {busca2[1]}")
    finally:
        r.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-avisos-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stderr=subprocess.DEVNULL)
    time.sleep(1)
    placar = Placar()
    print(f"janela: {'celular 360 × 780' if nav.CELULAR else JANELA}", flush=True)
    try:
        escolhidos = [c for c in os.environ.get("RUSTINHO_AVISOS_CENARIOS", "").split(",") if c]
        todos = (("A", cenario_a), ("B", cenario_b), ("C", cenario_c), ("D", cenario_d), ("E", cenario_e),
                 ("F", cenario_f))
        so = os.environ.get("RUSTINHO_AVISOS_PASSADA", "")
        passadas = ["celular"] if nav.CELULAR else [p for p in ("vao", "reserva") if so in ("", p)]
        argumentos = os.environ.get("RUSTINHO_ARGS_TESTE", "")
        for passada in passadas:
            NO_VAO[0] = passada == "vao"
            os.environ["RUSTINHO_ARGS_TESTE"] = argumentos + (" --sem-abismo" if passada == "reserva" else "")
            da_passada = os.path.join(fotos, passada)
            os.makedirs(da_passada, exist_ok=True)
            for nome, cenario in [t for t in todos if not escolhidos or t[0] in escolhidos]:
                print(f"--- {nome} ({passada})", flush=True)
                pasta = tempfile.mkdtemp(prefix="rustinho-loja-avisos-")
                try:
                    loja(pasta)
                    cenario(placar, da_passada, pasta)
                except Exception as e:
                    placar.ok(f"{nome} ({passada}) chegou ao fim ({e})", False)
                finally:
                    shutil.rmtree(pasta, ignore_errors=True)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    print("TUDO CERTO" if placar.errados == 0 else "HOUVE FALHAS")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    nav.TELA = TELA
    main()
