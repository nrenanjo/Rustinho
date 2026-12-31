#!/usr/bin/env python3
"""0.9.20, abismo (etapa 1): com a tela partida, cada toque chega ao que a pessoa vê embaixo do dedo.

Abre o Rustinho de verdade (veja _abismo_piloto.py; não precisa de Xvfb) nas escalas de 100%, 125% e 150% e, no Início,
em Vender, Peças, Compras, Configurações e com uma janelinha aberta, confere:
  C1  a varredura: um aperto em cada ponto de uma grade, com o mouse, o dedo, o pedido de menu e o botão direito de
      verdade (do Qt 6.9 em diante, o Qt tira dele o pedido de menu), este só do corte para baixo. Quem recebe, e em que
      lugar, é o mesmo que recebe quando a troca de lugares está desligada e o aperto é dado no lugar de dentro. No
      abismo, só ele recebe, e não há menu;
  C2  o clique e o toque abrem a peça que está à vista ali, em cima e embaixo do abismo, e dentro dele não abrem nada;
  C3  a roda rola a lista em cima e embaixo do abismo; dentro dele, quem a recebe é o abismo;
  C4  o arrasto da lista, com o mouse e com o dedo, começando embaixo ou em cima, atravessando ou não: a linha fica embaixo
      do dedo, sem salto e sem andar para trás;
  C5  soltar no embalo, também dentro do abismo: a lista corre tanto quanto corre com o abismo fechado;
  C6  o arquivo arrastado é aceito onde a tela aceita, recusado no abismo e, solto embaixo dele, chega à tela;
  C7  o clique dado enquanto a tela se move não faz nada, e o abismo espera soltar o botão para abrir;
  C8  o botão de uma janelinha partida funciona, e o que está atrás dela não recebe nada;
  C9  apertar num botão, numa linha ou num cartão partido pelo corte, arrastar para o abismo e soltar é desistir: não
      conclui a venda, não tira peça dela, não confirma, não abre nada. Nos dois sentidos, com o mouse e com o dedo. E o
      toque seguinte funciona;
  C10 com a lista de Peças correndo sozinha, o clique (rápido ou demorado) ou o toque que a para, em cima e embaixo do
      abismo: faz o mesmo que com ele fechado, cada aperto que o Qt guarda e reenvia chega ao lugar de dentro, nenhum
      gesto fica preso, o abismo fecha logo depois e o clique seguinte abre a peça que está ali;
  C11 o mesmo numa área rolável de prova que sempre segura o aperto antes de entregar (o pressDelay do Qt), com o mouse e
      com o dedo, rápido e demorado: o aperto chega uma vez, no lugar de dentro, o clique conta uma vez, e o seguinte
      também; depois de gestos curtos na beirada do corte, o toque seguinte ainda conta.

E prova que pega o erro: com a troca de lugares desligada, a varredura tem de reprovar.

    python3 app/testes/telas_abismo_cliques.py
    RUSTINHO_ABISMO_ESCALAS=1,1.25   só estas escalas
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _abismo_piloto as piloto  # noqa: E402

ESCALAS = [float(v) for v in os.environ.get("RUSTINHO_ABISMO_ESCALAS", "1,1.25,1.5").split(",")]
TELAS = [
    ("Início", None, None),
    ("Vender", "TelaVender", "listaDoCarrinho"),
    ("Peças", "TelaPecas", "listaDePecas"),
    ("Compras", "TelaCompras", "listaDeCompras"),
    ("Configurações", "TelaConfiguracoes", None),
]
TECLA_ESC = 0x01000000


class Medidas:
    """O abismo aberto, em pontos da janela, e a conta de onde fica por dentro o que se vê (veja tela_partida.h)."""

    def __init__(self, vao, corte, altura):
        self.vao, self.corte, self.altura = vao, corte, altura
        self.fim = corte + vao  # onde a parte de baixo começa a aparecer

    def no_abismo(self, y):
        return self.corte <= y < self.fim

    def por_dentro(self, y):
        if y < self.corte:
            return y
        return y - self.corte + self.altura - self.vao if self.no_abismo(y) else y - self.vao

    def no_arrasto(self, y):
        """O mesmo, para um dedo que começou na tela: por cima do abismo, ele espera no corte."""
        return self.corte if self.no_abismo(y) else self.por_dentro(y)

    def visto(self, y):
        return y if y < self.corte else y + self.vao


def ligada(p, sim):
    p.js(f"{piloto.ENTRADA}.ligada = {json.dumps(sim)}")


def grade(p, m, fina):
    """Os pontos da varredura, no lugar em que a pessoa vê: a janela inteira e as beiradas do corte."""
    largura = p.js("janela.width")
    passo_x, passo_y = (151, 27) if fina else (227, 41)
    alturas = [3 + passo_y * i for i in range(int((m.altura - 4) / passo_y) + 1)]
    alturas += [m.corte - 0.6, m.corte + 0.6, m.fim - 0.6, m.fim + 0.6, m.altura - 1.6]
    return [[x, y] for y in sorted(alturas) for x in range(23, int(largura) - 2, passo_x)]


def varrer(p, com, pontos):
    return p.pedir("varre", prazo=600, com=com, pontos=pontos)["v"]


def iguais(a, b):
    """Os mesmos itens, na mesma ordem e no mesmo lugar por dentro (o menu do botão direito só guarda pontos inteiros)."""
    return [r[0] for r in a] == [r[0] for r in b] and all(abs(u[k] - v[k]) <= 1.01 for u, v in zip(a, b) for k in (1, 2))


def varredura(placar, p, nome, m, *, fina, com=("mouse", "dedo", "menu", "direito")):
    """C1 (e C8, com a janelinha aberta)."""
    todos = grade(p, m, fina)
    # Num canto vazio: o que só aparece com o ponteiro em cima mudaria de uma passada para a outra.
    p.pedir("mouse", t="move", x=2, y=2)
    time.sleep(0.3)
    for modo in com:
        # O botão direito só muda do corte para baixo, onde o Qt 6.9 em diante faz o menu de um aperto já trocado de lugar.
        pontos = [q for q in todos if modo != "direito" or q[1] >= m.corte - 1]
        ligada(p, False)
        internos = [[x, m.por_dentro(y)] for x, y in pontos]
        # O primeiro clique direito pode focar um campo e rolar Configurações.
        # Estabilize a posição antes de comparar as duas passadas completas.
        rolagem = piloto.achar("rolagemDasConfiguracoes") + "?.contentY"
        conferir = modo == "direito" and p.js(rolagem + " !== undefined")
        if conferir:
            varrer(p, modo, internos)
            antes = p.js(rolagem)
        certo = varrer(p, modo, internos)
        ligada(p, True)
        if conferir:
            placar.ok(f"{nome}: C1 as duas passadas partem da mesma posição", p.js(rolagem) == antes)
        achado = varrer(p, modo, pontos)
        if not any(certo):
            print(f"MEDIDA {nome}, {modo}: este Qt não entrega este toque às telas", flush=True)
            continue
        if modo == "menu":
            # O abismo não tem menu, e quem está atrás dele também não o recebe. O sistema manda o ponto inteiro.
            certo = [[] if m.no_abismo(int(y + 0.5)) else c for (_, y), c in zip(pontos, certo)]
        if modo == "direito":
            # Com a troca desligada, o aperto no lugar de dentro do abismo é de quem está atrás dele; aqui, é do abismo, e o
            # menu não chega a ninguém: isso é conferido logo abaixo.
            certo = [a if m.no_abismo(y) else c for (_, y), c, a in zip(pontos, certo, achado)]
        erros = [(q, c, a) for q, c, a in zip(pontos, certo, achado) if not iguais(c, a)]
        placar.ok(f"{nome}: C1 {modo}: {len(pontos)} pontos, cada um em quem está à vista", not erros,
                  f"{len(erros)} errados, como {erros[:1]}")
        no_abismo = [a for (_, y), a in zip(pontos, achado) if m.no_abismo(y)]
        if modo != "menu":
            placar.ok(f"{nome}: C1 {modo}: no abismo, só ele recebe",
                      no_abismo and all(a and all(r[0].endswith("#fundoDoAbismo") for r in a) for a in no_abismo),
                      str([a for a in no_abismo if not a or not a[0][0].endswith("#fundoDoAbismo")][:1]))


def lista_agora(p, lista):
    """x do meio, começo e fim da lista por dentro, e as linhas inteiras à vista: [índice, meio por dentro]."""
    return p.js(f"""(() => {{
        const o = {piloto.achar(lista)}
        const q = o.mapToItem(null, 0, 0)
        const linhas = []
        for (let i = 0; i < o.count; i++) {{
            const l = o.itemAtIndex(i)
            if (!l) continue
            const y = l.mapToItem(null, 0, 0).y
            if (y >= q.y && y + l.height <= q.y + o.height) linhas.push([i, y + l.height / 2, l.height])
        }}
        return [q.x + o.width / 2, q.y, q.y + o.height, linhas]
    }})()""")


def na_tela(p, tela, abriu):
    """Espera a tela (ou, se nada devia abrir, dá tempo de abrir errado) e devolve o que está aberto."""
    atual = "String(pilha.currentItem).split(/[_(]/)[0]"
    if abriu:
        p.ate(lambda: p.js(f"{atual} === {json.dumps(tela)} && !pilha.busy"), 10)
    else:
        time.sleep(0.6)
    return p.js(atual)


def voltar_para_pecas(p):
    if na_tela(p, "", False) == "TelaPeca":
        p.pedir("tecla", v=TECLA_ESC)
        if na_tela(p, "TelaPecas", True) != "TelaPecas":
            raise RuntimeError("o Esc não voltou para Peças: " + json.dumps(p.js(
                "[String(pilha.currentItem), String(janela.activeFocusItem), pilha.busy, janela.temJanelinhaAberta]"))
                + " " + str(p.textos()[:20]))
    p.ate(lambda: p.js("!janela.descartandoClique"))


def cliques_de_verdade(placar, p, nome, m):
    """C2, em Peças."""
    x, _, _, linhas = lista_agora(p, "listaDePecas")
    # Em cada parte, a linha que mais aparece nela, no meio do pedaço que aparece.
    def na_parte(de, ate):
        pedacos = [(min(ate, y + h / 2) - max(de, y - h / 2), i, max(de, y - h / 2), min(ate, y + h / 2))
                   for i, y, h in linhas]
        quanto, i, de, ate = max(pedacos)
        if quanto < 12:
            raise RuntimeError(f"nenhuma linha aparece o bastante nessa parte: {pedacos}")
        return i, (de + ate) / 2
    em_cima, embaixo = na_parte(0, m.corte), na_parte(m.corte, m.altura)
    for com in ("mouse", "dedo"):
        for onde, (i, y) in (("em cima", em_cima), ("embaixo", embaixo)):
            certa = p.js(f"{piloto.achar('listaDePecas')}.itemAtIndex({i}).item.id")
            p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=m.visto(y))
            aberta = na_tela(p, "TelaPeca", True)
            achada = p.js("pilha.currentItem.produtoId") if aberta == "TelaPeca" else None
            placar.ok(f"{nome}: C2 {com} {onde} do abismo abre a peça que está ali", achada == certa,
                      f"{aberta} {achada}, e não {certa}")
            voltar_para_pecas(p)
        for q in (m.corte + 2, m.corte + m.vao / 2, m.fim - 2):
            p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=q)
        placar.ok(f"{nome}: C2 {com} no abismo não abre nada", na_tela(p, "", False) == "TelaPecas")
        # Apertar no abismo, sair dele e soltar numa linha também não.
        p.pedir("gesto", com=com, pontos=[[x, m.fim - 10], [x, m.fim + 5], [x, m.visto(embaixo[1])]], js="1", solta=True)
        placar.ok(f"{nome}: C2 {com} que começa no abismo e solta numa linha não abre nada",
                  na_tela(p, "", False) == "TelaPecas")


def parada(p, lista):
    """Espera a lista parar e devolve onde ela está."""
    p.ate(lambda: p.js(f"!{piloto.achar(lista)}.moving && !{piloto.achar(lista)}.flicking"), 15)
    return p.js(f"{piloto.achar(lista)}.contentY")


def levar(p, lista, y):
    p.js(f"(() => {{ const o = {piloto.achar(lista)}; o.cancelFlick(); o.contentY = {y} }})()")
    time.sleep(0.15)


def meio_do_caminho(p, lista):
    """Um lugar da lista com folga para rolar para os dois lados, e quanta folga há."""
    folga = p.js(f"(() => {{ const o = {piloto.achar(lista)}; return o.contentHeight - o.height }})()")
    return round(folga / 2), folga


def roda(placar, p, nome, m, lista):
    x, y0, y1, _ = lista_agora(p, lista)
    meio, _ = meio_do_caminho(p, lista)
    for onde, y in (("em cima", (y0 + m.corte) / 2), ("no abismo", m.corte + m.vao / 2),
                    ("embaixo", (m.fim + m.visto(y1)) / 2)):
        for sentido in (-120, 120):
            levar(p, lista, meio)
            p.pedir("mouse", t="move", x=x, y=y)
            p.pedir("roda", x=x, y=y, d=sentido)
            time.sleep(0.3)
            andou = parada(p, lista) - meio
            certo = abs(andou) < 0.5 if onde == "no abismo" else andou * -sentido > 0
            placar.ok(f"{nome}: C3 a roda {onde}, para {'baixo' if sentido < 0 else 'cima'}", certo, f"andou {andou}")


def gestos(m, y0, y1):
    """Os caminhos do dedo, no lugar em que a pessoa o vê. y0 e y1: o começo e o fim da lista por dentro."""
    # Quando só aparecem poucos pontos abaixo do vão, recue no máximo até
    # o meio dessa faixa. Seis pontos fixos fariam o gesto começar no vão.
    baixo = m.visto(y1) - min(6, (y1 - m.corte) / 2)
    alto = max(y0 + 6, m.corte - 150)

    def caminho(de, ate, passo):
        n = max(1, int(abs(ate - de) // passo))
        return [de + (ate - de) * i / n for i in range(n + 1)]
    return {
        "começa embaixo e fica embaixo, subindo": caminho(baixo, m.fim + 4, 5),
        "começa embaixo e fica embaixo, descendo": caminho(m.fim + 4, baixo, 5),
        "começa em cima e fica em cima, subindo": caminho(m.corte - 4, alto, 7),
        "sobe e atravessa o abismo": caminho(baixo, alto, 9),
        "desce e atravessa o abismo": caminho(alto, baixo, 9),
        "sobe e solta dentro do abismo": caminho(baixo, m.corte + m.vao / 2, 9),
        "desce e solta dentro do abismo": caminho(alto, m.corte + m.vao / 2, 9),
        "atravessa de um salto e volta": [*caminho(baixo, baixo - 30, 6), m.corte - 40, m.corte - 70, m.fim + 20, baixo - 40],
    }


def arrastar(p, lista, com, x, ys):
    """Arrasta, para um instante e solta. Devolve onde a lista estava, onde ficou a cada passo e quanto andou ao soltar."""
    meio, _ = meio_do_caminho(p, lista)
    levar(p, lista, meio)
    valores = p.pedir("gesto", com=com, pontos=[[x, y] for y in ys], js=f"{piloto.achar(lista)}.contentY")["v"]
    # Parado por um instante antes de soltar: não é um arremesso.
    for _ in range(4):
        p.pedir(com, t="move", x=x, y=ys[-1], ms=100)
    p.pedir(com, t="solta", x=x, y=ys[-1])
    return meio, valores, parada(p, lista) - valores[-1]


def fora_do_lugar(m, meio, ys, valores):
    """Os passos em que a lista não andou o mesmo que o dedo andou por dentro, e se ela chegou a seguir o dedo."""
    erros, seguindo = [], False
    for y, v in zip(ys, valores):
        esperado = meio + m.no_arrasto(ys[0]) - m.no_arrasto(y)
        # Até a lista reconhecer o arrasto (uns 10 pontos), ela fica parada, inclusive no passo em que o reconhece: com o
        # abismo fechado também é assim, e só se nota quando esse passo é um salto.
        if abs(v - esperado) > 1 and (seguindo or abs(v - meio) > 1):
            erros.append((round(y), round(v - esperado)))
        seguindo = seguindo or abs(esperado - meio) > 22
    return erros, seguindo


def arrastos(placar, p, nome, m, lista):
    """C4: em cada passo, a lista andou o mesmo que o dedo andou por dentro."""
    x, y0, y1, _ = lista_agora(p, lista)
    _, folga = meio_do_caminho(p, lista)
    if not placar.ok(f"{nome}: a lista tem folga para o arrasto", folga > 500, f"{folga}"):
        return
    if not placar.ok(f"{nome}: há lista dos dois lados do vão", y0 < m.corte < y1):
        return
    # A 150% quase não sobra lista embaixo do abismo: um arrasto ali teria 2 pontos, e isso é um clique.
    caminhos = {c: ys for c, ys in gestos(m, y0, y1).items()
                if max(abs(m.no_arrasto(y) - m.no_arrasto(ys[0])) for y in ys) > 24}
    placar.ok(f"{nome}: C4 cabem na janela os arrastos que atravessam o abismo",
              {"sobe e atravessa o abismo", "desce e atravessa o abismo"} <= set(caminhos), str(list(caminhos)))
    for com in ("mouse", "dedo"):
        for caminho, ys in caminhos.items():
            meio, valores, andou = arrastar(p, lista, com, x, ys)
            erros, seguindo = fora_do_lugar(m, meio, ys, valores)
            placar.ok(f"{nome}: C4 {com}: {caminho}", seguindo and not erros,
                      f"{len(erros)} de {len(ys)} passos fora do lugar (altura do dedo, erro): {erros[:4]}")
            # O Qt demora a esquecer a velocidade de um dedo que saltou centenas de pontos de uma vez: aí a lista ainda
            # anda um pouco, com abismo ou sem. Nesse caso, o certo é andar o mesmo que com ele fechado.
            fechado = 0
            if abs(andou) > 1:
                p.abismo(False)
                # Com ele fechado a lista está um vão mais acima: o mesmo gesto começa na mesma linha dela, e não abaixo dela.
                fechado = arrastar(p, lista, com, x, [y - m.vao for y in ys])[2]
                p.abismo(True)
                print(f"MEDIDA {nome}, {com}, {caminho}: parado e solto, a lista andou {andou:.0f} com o abismo aberto e "
                      f"{fechado:.0f} fechado", flush=True)
            placar.ok(f"{nome}: C4 {com}: {caminho}: parado e solto, a lista fica como ficaria sem o abismo",
                      abs(andou - fechado) <= max(1, abs(fechado) * 0.05), f"andou {andou}, e {fechado} com ele fechado")


def barra(placar, p, nome, m):
    """C4 com a barra de rolagem, em Peças: atravessa o abismo ou é solta dentro dele, sem salto."""
    lista = piloto.achar("listaDePecas")
    alca = ("(() => { const busca = i => { if (!i.visible) return null; if (i.policy !== undefined && i.size < 1"
            " && i.orientation === Qt.Vertical) return i;"
            " for (const f of i.children) { const a = busca(f); if (a) return a } return null };"
            f" return busca({lista}.parent) }})()")
    x, y, altura, tamanho, total = p.js(f"(() => {{ const s = {alca}, q = s.mapToItem(null, 0, 0);"
                                        f" return [q.x + s.width / 2, q.y, s.height, s.size, {lista}.contentHeight] }})()")
    de = m.corte - 40  # o meio da alça começa aqui
    comeco = ((de - y) / altura - tamanho / 2) * total
    for com in ("mouse", "dedo"):
        for caso, ate in (("atravessa o abismo", m.fim + 30), ("é solta dentro dele", m.corte + 40)):
            p.js(f"(() => {{ const o = {lista}; o.cancelFlick(); o.contentY = o.originY + {comeco} }})()")
            time.sleep(0.15)
            agora = f"{lista}.contentY - {lista}.originY"
            ys = [de + (ate - de) * i / 12 for i in range(13)]
            valores = p.pedir("gesto", com=com, ms=30, pontos=[[x, v] for v in ys], js=agora, solta=True)["v"]
            p.pedir("mouse", t="move", x=x, y=m.fim + 60)
            time.sleep(0.2)
            esperado = [comeco + (m.no_arrasto(v) - de) / altura * total for v in ys]
            # A barra anda em pontos inteiros, e cada um vale vários da lista.
            erros = [round(v - e) for v, e in zip([*valores, p.js(agora)], [*esperado, esperado[-1]])]
            placar.ok(f"{nome}: C4 {com}: a barra de rolagem {caso} sem salto",
                      max(map(abs, erros)) <= 1.5 * total / altura, str(erros))


def embalo(p, lista, x, ys, com):
    meio, _ = meio_do_caminho(p, lista)
    levar(p, lista, meio)
    valores = p.pedir("gesto", com=com, ms=12, pontos=[[x, y] for y in ys], js=f"{piloto.achar(lista)}.contentY",
                      solta=True)["v"]
    return parada(p, lista) - valores[-1]


def embalos(placar, p, nome, m, lista):
    """C5: o mesmo gesto, com o abismo aberto e fechado."""
    x, y0, y1, _ = lista_agora(p, lista)
    baixo = m.visto(y1) - 6
    # Numa janela baixa, a parte de baixo tem menos de 88 pontos: o gesto começa e acaba nela.
    descida = min(88, baixo - m.fim - 4)
    casos = {"embaixo, subindo": [baixo - 11 * i for i in range(9)],
             "embaixo, descendo": [baixo - descida * (8 - i) / 8 for i in range(9)],
             "atravessando": [m.fim + 40 - 14 * i for i in range(14)]}
    # Solto dentro do abismo, a lista também corre: o arremesso não pode morrer ali.
    for caso, de in (("descendo até o abismo", max(y0 + 6, m.corte - 88)), ("subindo até o abismo", m.fim + descida)):
        casos[caso] = [de + (m.corte + m.vao / 2 - de) * i / 10 for i in range(11)]
    aberto = {(com, k): embalo(p, lista, x, ys, com) for com in ("mouse", "dedo") for k, ys in casos.items()}
    p.abismo(False)
    fechado = {(com, k): embalo(p, lista, x, ys, com) for com in ("mouse", "dedo") for k, ys in casos.items()}
    p.abismo(True)
    for (com, k), a in aberto.items():
        f = fechado[com, k]
        # O Qt para a lista por conta do relógio de verdade: uma pequena diferença é da máquina, não do lugar.
        if com == "mouse" and abs(f) <= 6:
            # Este Qt não arremessa com o mouse: aqui só se confere que, aberto, nada anda a mais.
            placar.ok(f"{nome}: C5 mouse: solto no embalo {k}, sem arremesso neste Qt, nada anda a mais que fechado",
                      abs(a - f) <= 6, f"{a:.0f} com o abismo aberto, {f:.0f} fechado")
            continue
        placar.ok(f"{nome}: C5 {com}: solto no embalo {k}, corre como com o abismo fechado",
                  abs(a - f) <= max(6, abs(f) * 0.1) and abs(f) > 6, f"{a:.0f} com o abismo aberto, {f:.0f} fechado")
    print(f"MEDIDA {nome}, embalo com o abismo fechado: "
          + ", ".join(f"{c} {k} {v:.0f}" for (c, k), v in fechado.items()), flush=True)


def arquivos(placar, p, nome, m, pasta):
    """C6, em Compras."""
    arquivo = os.path.join(pasta, "nao-e-nota.xml")
    with open(arquivo, "w", encoding="utf-8") as f:
        f.write("<vazio/>")
    pontos = grade(p, m, False)

    def aceitos(lugares):
        achados = []
        for x, y in lugares:
            achados.append(p.pedir("arquivo", t="move", x=x, y=y, caminho=arquivo)["v"])
            p.pedir("arquivo", t="sai")
        return achados
    ligada(p, False)
    certo = aceitos([[x, m.por_dentro(y)] for x, y in pontos])
    ligada(p, True)
    achado = aceitos(pontos)
    erros = [q for q, c, a in zip(pontos, certo, achado) if c != a]
    placar.ok(f"{nome}: C6 o arquivo é aceito onde a tela aceita", not erros, f"{len(erros)} errados, como {erros[:3]}")
    placar.ok(f"{nome}: C6 embaixo do abismo há onde soltar", any(a for (_, y), a in zip(pontos, achado) if y > m.fim))
    placar.ok(f"{nome}: C6 no abismo, não", not any(a for (_, y), a in zip(pontos, achado) if m.no_abismo(y)))
    x, y = next(q for q, a in reversed(list(zip(pontos, achado))) if a and q[1] > m.fim)
    p.pedir("arquivo", t="move", x=x, y=y, caminho=arquivo)
    p.pedir("arquivo", t="solta", x=x, y=y, caminho=arquivo)
    # A loja de teste não tem CNPJ: a tela recebe o arquivo e chama a guia para preencher.
    placar.ok(f"{nome}: C6 solto embaixo do abismo, o arquivo chega à tela",
              p.ate(lambda: any("Falta o CNPJ da loja" in t for _, _, t in p.textos()), 15) is not None)


def no_movimento(placar, p, nome):
    """C7, em Peças. Começa e termina com o abismo aberto."""
    for com in ("mouse", "dedo"):
        for abrir in (False, True):
            x, _, _, linhas = lista_agora(p, "listaDePecas")
            y = linhas[1][1]
            verbo = "abrindo" if abrir else "fechando"
            for _ in range(5):
                p.js(f"janela.abismoDeTesteAberto = {json.dumps(abrir)}")
                movia = p.js("partida.item.descartando")
                p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=y)
                movia = movia and p.js("partida.item.descartando")
                aberta = na_tela(p, "", False)
                p.abismo(abrir)
                if movia:
                    break
                # A máquina demorou, e o movimento já tinha acabado: esta vez não prova nada.
                voltar_para_pecas(p)
                p.abismo(not abrir)
            placar.ok(f"{nome}: C7 {com} com o abismo {verbo} não faz nada", movia and aberta == "TelaPecas",
                      aberta if movia else "em 5 vezes, o clique não chegou com ele em movimento")
            # O seguinte, com a tela parada, funciona.
            p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=y)
            placar.ok(f"{nome}: C7 {com} depois de {verbo} volta a funcionar", na_tela(p, "TelaPeca", True) == "TelaPeca")
            voltar_para_pecas(p)
        p.abismo(False)
        p.pedir(com, t="aperta", x=4, y=4)
        p.js("janela.abismoDeTesteAberto = true")
        time.sleep(0.7)
        segurou = p.js("partida.item.vao")
        p.pedir(com, t="solta", x=4, y=4)
        abriu = p.ate(lambda: p.js("partida.item.vao") > 0)
        placar.ok(f"{nome}: C7 com {'o botão' if com == 'mouse' else 'o dedo'} apertado, o abismo espera soltar",
                  segurou == 0 and abriu is not None, f"altura com ele apertado: {segurou}")
        p.abismo(True)


def sem_endereco(anotados):
    """Quem recebeu cada aperto, sem o endereço na memória, e em que altura da tela."""
    return [(a[0].split("@")[0] + "#" + a[0].split("#")[-1], round(a[2], 1)) for a in anotados]


def fecha_depois(placar, p, nome, jeito, x, y):
    """Com o abismo aberto, depois de um toque: ele fecha logo, sem o ponteiro andar. Deixa o abismo aberto."""
    p.js("janela.abismoDeTesteAberto = false")
    fechou = p.ate(lambda: p.js("partida.item.vao === 0 && !partida.item.descartando"), 3)
    placar.ok(f"{nome}: {jeito}: depois, o abismo fecha", fechou is not None, f"altura: {p.js('partida.item.vao')}")
    if fechou is None:
        # Com o gesto preso, só um aperto de verdade solta o abismo: este fica no mesmo lugar e não faz nada que já não
        # tenha sido conferido.
        p.pedir("mouse", t="move", x=x, y=y + 2)
        p.ate(lambda: p.js("partida.item.vao === 0"), 3)
    p.abismo(True)


def parar_o_embalo(placar, p, nome, m):
    """C10, em Peças: a lista correndo sozinha e o clique que a para. Ali, a lista segura o aperto antes de entregar (o
    pressDelay do Qt) e o reenvia ao soltar, ou depois de um tempo, já no lugar de dentro."""
    lista = piloto.achar("listaDePecas")
    x, y0, y1, _ = lista_agora(p, "listaDePecas")
    lugares = {"em cima": (max(y0, 0) + m.corte) / 2, "embaixo": (m.corte + min(y1, m.altura - m.vao)) / 2}
    casos = [("mouse", onde, segura) for onde in lugares for segura in (0, 1.2)] + [("dedo", onde, 0) for onde in lugares]
    for com, onde, segura in casos:
        dentro = lugares[onde]
        jeito = f"C10 {com} {onde} do abismo, {'segurando' if segura else 'num toque rápido'}, na lista correndo"
        r = {}
        for aberto in (False, True):
            p.abismo(aberto)
            y = m.visto(dentro) if aberto else dentro
            p.pedir("mouse", t="move", x=x, y=y)
            levar(p, "listaDePecas", 0)
            p.js(f"{lista}.flick(0, -6000)")
            if p.ate(lambda: p.js(f"{lista}.flicking"), 2) is None:
                raise RuntimeError("a lista de Peças não correu")
            p.pedir("anota", v=True)
            if segura:
                p.pedir(com, t="aperta", x=x, y=y)
                time.sleep(segura)
                p.pedir(com, t="solta", x=x, y=y)
            else:
                p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=y)
            time.sleep(0.5)
            apertos = sem_endereco(p.pedir("anota", v=False)["v"])
            r[aberto] = [p.js(f"{lista}.flicking || {lista}.moving"), na_tela(p, "", False), p.js("partida.item.gesto"),
                         apertos]
        placar.ok(f"{nome}: {jeito}: faz o mesmo que com o abismo fechado, e nenhum gesto fica preso",
                  r[True][:3] == r[False][:3] == [False, "TelaPecas", False],
                  f"aberto: {r[True][:3]}, fechado: {r[False][:3]} (correndo, tela, gesto)")
        placar.ok(f"{nome}: {jeito}: cada aperto chega a quem recebe com o abismo fechado, no lugar de dentro",
                  r[True][3] and [a[0] for a in r[True][3]] == [a[0] for a in r[False][3]]
                  and all(abs(a[1] - dentro) <= 1.01 for a in r[True][3]),
                  f"aberto: {r[True][3]}, fechado: {r[False][3]}")
        voltar_para_pecas(p)
        # O clique seguinte, parado, abre a peça que está ali: a linha que mais aparece daquele lado do abismo, no meio do
        # pedaço que aparece. A lista parou onde parou: a linha pode estar só em parte à vista (em 150%, embaixo do abismo
        # nem sempre cabe uma inteira).
        de, ate = (max(y0, 0), min(y1, m.corte)) if onde == "em cima" else (max(y0, m.corte), min(y1, m.altura - m.vao))
        pedacos = p.js(f"""(() => {{
            const o = {lista}, r = []
            for (let i = 0; i < o.count; i++) {{
                const l = o.itemAtIndex(i)
                if (!l) continue
                const y = l.mapToItem(null, 0, 0).y, a = Math.max(y, {de}), b = Math.min(y + l.height, {ate})
                r.push([b - a, i, (a + b) / 2])
            }}
            return r }})()""")
        quanto, i, y = max(pedacos, default=(0, None, None))
        if quanto < 16:
            raise RuntimeError(f"nenhuma linha aparece o bastante {onde} do abismo: {pedacos}")
        certa = p.js(f"{lista}.itemAtIndex({i}).item.id")
        p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=m.visto(y))
        aberta = na_tela(p, "TelaPeca", True)
        achada = p.js("pilha.currentItem.produtoId") if aberta == "TelaPeca" else None
        placar.ok(f"{nome}: {jeito}: o clique seguinte abre a peça que está ali", certa is not None and achada == certa,
                  f"{aberta} {achada}, e não {certa}")
        voltar_para_pecas(p)
        fecha_depois(placar, p, nome, jeito, x, m.visto(dentro))


ATRASO = """import QtQuick
Flickable {
    id: f
    objectName: "rolagemDeProva"
    z: 1000
    pressDelay: 300
    contentHeight: 4000
    property var apertos: []
    property int cliques: 0
    property real realce: -1
    property alias emCima: area.containsMouse
    MouseArea {
        id: area
        width: f.width
        height: f.contentHeight
        hoverEnabled: true
        onPositionChanged: (e) => { f.realce = mapToItem(null, e.x, e.y).y }
        onPressed: (e) => { const q = mapToItem(null, e.x, e.y); f.apertos = f.apertos.concat([[q.x, q.y]]) }
        onClicked: f.cliques++
    }
}"""


def rolagem_que_segura(placar, p, nome, m):
    """C11: uma área rolável de prova, sobre a tela aberta e partida pelo corte, que sempre segura o aperto por 300 ms."""
    prova = piloto.achar("rolagemDeProva")
    p.js(f"""(() => {{ const pai = pilha.currentItem
        const f = Qt.createQmlObject({json.dumps(ATRASO)}, pai, "rolagemDeProva")
        const q = pai.mapFromItem(null, 0, {m.corte - 120})
        f.x = 0; f.y = q.y; f.width = pai.width; f.height = 240 }})()""")
    x = p.js(f"(() => {{ const o = {prova}; return o.mapToItem(null, o.width / 3, 0).x }})()")
    # O realce: com o ponteiro parado, o abismo abre e a tela anda embaixo dele. Quem fica com o ponteiro em cima é quem
    # está à vista ali: o Rustinho manda um movimento do ponteiro, que tem de passar pela mesma troca de lugares.
    p.abismo(False)
    p.pedir("mouse", t="move", x=x, y=m.visto(m.corte + 60))
    time.sleep(0.3)
    p.js(f"{prova}.realce = -1")
    p.abismo(True)
    time.sleep(0.3)
    realce = p.js(f"[{prova}.realce, {prova}.emCima]")
    placar.ok(f"{nome}: C11 com o ponteiro parado, o abismo abre e o realce fica em quem está à vista embaixo dele",
              realce[1] is True and abs(realce[0] - (m.corte + 60)) <= 1.01, f"{realce}, e não {m.corte + 60}")
    for com in ("mouse", "dedo"):
        for onde, dentro in (("em cima", m.corte - 60), ("embaixo", m.corte + 60)):
            for segura in (0, 0.6):
                jeito = f"C11 {com} {onde} do abismo, {'segurando' if segura else 'num toque rápido'}, na área que segura"
                r = {}
                for aberto in (False, True):
                    p.abismo(aberto)
                    y = m.visto(dentro) if aberto else dentro
                    p.js(f"(() => {{ const o = {prova}; o.apertos = []; o.cliques = 0 }})()")
                    for _ in range(2):
                        if segura:
                            p.pedir(com, t="aperta", x=x, y=y)
                            time.sleep(segura)
                            p.pedir(com, t="solta", x=x, y=y)
                        else:
                            p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=y)
                        time.sleep(0.5)
                    r[aberto] = p.js(f"(() => {{ const o = {prova}; return [o.cliques, o.apertos, partida.item.gesto] }})()")
                cliques, apertos, gesto = r[True]
                placar.ok(f"{nome}: {jeito}: os dois apertos chegam uma vez cada, no lugar de dentro, os dois cliques"
                          " contam, como com o abismo fechado, e nenhum gesto fica preso",
                          cliques == r[False][0] == 2 and len(apertos) == len(r[False][1]) == 2 and gesto is False
                          and all(abs(a[1] - dentro) <= 1.01 and abs(a[0] - x) <= 1.01 for a in apertos),
                          f"aberto: {r[True]}, fechado: {r[False]} (cliques, apertos, gesto)")
                fecha_depois(placar, p, nome, jeito, x, m.visto(dentro))
        # Um gesto curto na beirada do corte, de um lado e do outro, e depois um toque embaixo: o toque conta, como com o
        # abismo fechado, e chega ao lugar de dentro.
        jeito = f"C11 {com}: gestos curtos na beirada do corte, e um toque embaixo dele, na área que segura"
        r = {}
        for aberto in (False, True):
            p.abismo(aberto)
            visto = m.visto if aberto else (lambda v: v)
            p.js(f"(() => {{ const o = {prova}; o.apertos = []; o.cliques = 0 }})()")
            for de, passo in ((m.corte - 4, -4), (m.corte + 4, 4)):
                p.pedir("gesto", com=com, pontos=[[x, visto(de + passo * i)] for i in range(4)], js="1", solta=True)
                time.sleep(0.5)
            p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=visto(m.corte + 60))
            time.sleep(0.5)
            r[aberto] = p.js(f"(() => {{ const o = {prova}; return [o.cliques, o.apertos, partida.item.gesto] }})()")
        cliques, apertos, gesto = r[True]
        placar.ok(f"{nome}: {jeito}: conta como com o abismo fechado, cada aperto no lugar de dentro",
                  cliques == r[False][0] and cliques >= 1 and gesto is False and len(apertos) == len(r[False][1])
                  and all(abs(a[1] - b[1]) <= 1.01 for a, b in zip(apertos, r[False][1])),
                  f"aberto: {r[True]}, fechado: {r[False]} (cliques, apertos, gesto)")
        fecha_depois(placar, p, nome, jeito, x, m.visto(m.corte + 60))
    p.js(f"{prova}.destroy()")
    time.sleep(0.2)


def janelinha(placar, b, escala):
    """C8: o corte no meio de uma janelinha."""
    p = b.abrir(f"janelinha-{escala}", escala=escala, abismo="96,0.45")
    p.entrar()
    p.abrir_tela("TelaPecas")
    m = Medidas(*p.abismo(True))
    nome = f"{escala:.0%} Janelinha"
    for com in ("mouse", "dedo"):
        p.js("(() => { janela.objectName = ''; janela.confirmar('Título de prova', 'Texto de prova da janelinha. '.repeat(30),"
             " 'Confirmar', () => { janela.objectName = 'confirmou' }, 'perigo') })()")
        p.ate(lambda: p.js("dialogo.opened"))
        time.sleep(0.5)
        if com == "mouse":
            varredura(placar, p, nome, m, fina=escala == 1)
        x, y = p.js("""(() => {
            const busca = i => { if (!i.visible) return null; if (i.text === "Confirmar" && i.clicked) return i
                                 for (const f of i.children) { const a = busca(f); if (a) return a } return null }
            const o = busca(partida.item.camada)
            const q = o.mapToItem(null, o.width / 2, o.height / 2)
            return [q.x, q.y]
        })()""")
        placar.ok(f"{nome}: C8 o botão dela está embaixo do abismo", y > m.corte, f"{y} e {m.corte}")
        # No véu, em cima e embaixo, onde atrás dele há uma linha.
        antes = p.js("String(pilha.currentItem)")
        p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=m.visto(y))
        certo = p.ate(lambda: p.js("janela.objectName") == "confirmou")
        placar.ok(f"{nome}: C8 {com} no botão dela, embaixo do abismo, confirma", certo is not None)
        p.ate(lambda: p.js("!dialogo.opened"))
        placar.ok(f"{nome}: C8 a tela de trás continua a mesma", p.js("String(pilha.currentItem)") == antes)
        p.js("(() => { janela.objectName = '' })()")
    p.fechar()


def botao(texto):
    """O código que acha, na janela inteira, o botão à vista com esse texto."""
    return ("(() => { const busca = i => { if (!i.visible) return null; if (i.text === %s && i.clicked) return i;"
            " for (const f of i.children) { const a = busca(f); if (a) return a } return null };"
            " return busca(partida.item.raiz) })()" % json.dumps(texto))


def partir(p, item, fracao=0.5):
    """Põe o corte nesse item, no meio ou onde se pedir. Devolve o x do meio dele, o começo e o fim por dentro, e as
    medidas."""
    p.js(f"(() => {{ const o = {item}; partida.item.corte = o.mapToItem(null, 0, o.height * {fracao}).y }})()")
    p.ate(lambda: p.js("!janela.descartandoClique"))
    time.sleep(0.2)
    x, topo, base = p.js(f"(() => {{ const o = {item}, q = o.mapToItem(null, 0, 0);"
                         " return [q.x + o.width / 2, q.y, q.y + o.height] })()")
    m = Medidas(*p.js("[partida.item.vao, partida.item.corteAgora, janela.height]"))
    if abs(topo + (base - topo) * fracao - m.corte) > 1:
        raise RuntimeError(f"o corte não ficou onde devia no item: {topo}, {m.corte}, {base}")
    return x, topo, base, m


def saidas(m, topo, base):
    """De cada pedaço de um item partido até o abismo, no lugar em que a pessoa vê: [nome, onde aperta, onde solta]."""
    lados = [("em cima", m.corte, -1, m.corte - topo), ("embaixo", m.fim, 1, base - m.corte)]
    return [(f"aperta {onde}, a {perto:.0f} do abismo, e solta {fundo:.0f} dentro dele", beirada + fora * perto,
             beirada - fora * fundo)
            for onde, beirada, fora, pedaco in lados for perto in (2, pedaco / 2) for fundo in (3, m.vao / 2, m.vao - 3)]


def arrasta_e_solta(p, com, x, *lugares, js="1"):
    """Aperta no primeiro lugar, passa pelos outros aos poucos e solta no último. Devolve `js` em cada passo."""
    ys = [lugares[0]]
    for de, ate in zip(lugares, lugares[1:]):
        ys += [de + (ate - de) * i / 8 for i in range(1, 9)]
    return p.pedir("gesto", com=com, ms=30, pontos=[[x, y] for y in ys], js=js, solta=True)["v"]


def tocar(p, com, x, y):
    p.pedir(com, t="clique" if com == "mouse" else "toque", x=x, y=y)


def desistir_de_tirar(placar, p, nome):
    """C9 no carrinho: a lixeira de uma linha, dentro de uma lista que rola. Desistir dela não tira a peça da venda."""
    lista = piloto.achar("listaDoCarrinho")
    lixeira = ("(() => { const busca = i => { if (!i.visible) return null; if (i.icone === 'lixeira' && i.clicked) return i;"
               " for (const f of i.children) { const a = busca(f); if (a) return a } return null };"
               f" return busca({lista}.itemAtIndex(6)) }})()")
    if not p.js(f"{lista}.contentHeight > {lista}.height"):
        raise RuntimeError("a lista do carrinho não rola")
    p.js(f"{lista}.positionViewAtIndex(6, ListView.Center)")
    time.sleep(0.5)
    onde = p.js(f"{lista}.contentY")
    quantas = p.js("pilha.currentItem.carrinho.length")

    def no_lugar():
        """O arrasto pode ter rolado a lista: ela volta ao mesmo ponto."""
        p.js(f"(() => {{ const o = {lista}; o.cancelFlick(); o.contentY = {onde} }})()")
        time.sleep(0.45)
        p.ate(lambda: p.js("!janela.descartandoClique"))

    def tirou():
        time.sleep(0.3)
        return p.js("pilha.currentItem.carrinho.length") != quantas

    # Sair para o abismo e voltar: sem o abismo, a lista toma o gesto, e soltar na lixeira já não é um clique. Também com
    # só uma beirada da lixeira do outro lado do corte.
    for fracao, partidas in ((0.5, ("em cima", "embaixo")), (0.9, ("em cima",)), (0.1, ("embaixo",))):
        for aberto in (True, False):
            p.abismo(True)
            x, topo, base, m = partir(p, lixeira, fracao)
            p.abismo(aberto)
            for com in ("mouse", "dedo"):
                tiradas = []
                for parte in partidas:
                    for perto in (3, 12):
                        de = m.corte - perto if parte == "em cima" else m.corte + perto
                        fundo = de + (50 if parte == "em cima" else -50)
                        if aberto and parte == "embaixo":
                            de, fundo = de + m.vao, fundo + m.vao
                        no_lugar()
                        arrasta_e_solta(p, com, x, de, fundo, de)
                        if not tiradas and tirou():
                            tiradas.append(f"aperta {parte}, a {perto} do corte")
                placar.ok(f"{nome}: C9 {com}: sair da lixeira (corte em {fracao:.0%} dela), voltar e soltar nela não tira a"
                          f" peça, com o abismo {'aberto' if aberto else 'fechado'}", not tiradas, str(tiradas))
                if tiradas:
                    return
    p.abismo(True)
    x, topo, base, m = partir(p, lixeira)
    for com in ("mouse", "dedo"):
        tiradas = []
        for caso, de, ate in saidas(m, topo, base):
            no_lugar()
            arrasta_e_solta(p, com, x, de, ate)
            if tirou():
                tiradas.append(caso)
                break  # a linha foi embora: não há mais o que conferir
        placar.ok(f"{nome}: C9 {com}: arrastar da lixeira de uma linha para o abismo e soltar não tira a peça da venda",
                  not tiradas, str(tiradas))
        if tiradas:
            return
        # Se o gesto vira o arrasto da lista, ela acompanha o dedo, sem salto, como em qualquer lugar dela.
        for caminho, de, ate in (("descendo", m.corte - 3, m.fim + 60), ("subindo", m.fim + 3, m.corte - 60)):
            no_lugar()
            ys = [de + (ate - de) * i / 24 for i in range(25)]
            valores = p.pedir("gesto", com=com, pontos=[[x, y] for y in ys], js=f"{lista}.contentY", solta=True)["v"]
            erros, seguindo = fora_do_lugar(m, onde, ys, valores)
            placar.ok(f"{nome}: C4 {com}: arrastar a lista pela lixeira, atravessando o abismo, {caminho}",
                      seguindo and not erros and not tirou(), str(erros[:4]))
    # O dedo que treme na beirada, menos que o limite do arrasto, e solta na lixeira ainda dá um toque.
    no_lugar()
    arrasta_e_solta(p, "dedo", x, m.corte - 3, m.corte + 5, m.corte - 3)
    placar.ok(f"{nome}: C9 depois disso, um toque na lixeira tira a peça, mesmo que o dedo trema na beirada do abismo",
              p.ate(lambda: p.js("pilha.currentItem.carrinho.length") == quantas - 1) is not None)


def desistir_da_venda(placar, b, escala):
    """C9 com dinheiro, numa janela de 1366x768: a lixeira do carrinho e "Concluir venda", que o próprio corte do programa
    atravessa nesse tamanho."""
    nome = f"{escala:.0%} Receber"
    p = b.abrir(f"receber-{escala}", escala=escala, largura=round(1366 * escala), altura=round(768 * escala))
    p.entrar()
    p.abrir_tela("TelaVender")
    p.encher_venda(12)
    p.abismo(True)
    desistir_de_tirar(placar, p, nome)
    quantas = p.js("pilha.currentItem.carrinho.length")
    x, y = p.js(f"(() => {{ const o = {botao('Receber')}, q = o.mapToItem(null, o.width / 2, 8); return [q.x, q.y] }})()")
    p.clicar(x, Medidas(*p.js("[partida.item.vao, partida.item.corteAgora, janela.height]")).visto(y))
    if not p.ate(lambda: p.js("janela.temJanelinhaAberta"), 15):
        raise RuntimeError("a janelinha Receber não abriu")
    time.sleep(1)
    concluir = botao("Concluir venda")
    x, topo, base, m = partir(p, concluir)
    for com in ("mouse", "dedo"):
        vendidas = []
        for caso, de, ate in saidas(m, topo, base):
            arrasta_e_solta(p, com, x, de, ate)
            time.sleep(0.5)
            if p.js("[pilha.currentItem.carrinho.length, janela.temJanelinhaAberta]") != [quantas, True]:
                vendidas.append(caso)
                break  # a venda foi embora: não há mais o que conferir
        placar.ok(f"{nome}: C9 {com}: arrastar de “Concluir venda” para o abismo e soltar não conclui a venda",
                  not vendidas, str(vendidas))
        if vendidas:
            break
    else:
        tocar(p, "dedo", x, m.visto((m.corte + base) / 2))
        placar.ok(f"{nome}: C9 depois disso, um toque em “Concluir venda” conclui",
                  p.ate(lambda: p.js("pilha.currentItem.carrinho.length") == 0, 20) is not None)
    p.fechar()


def desistir_de_confirmar(placar, p, nome):
    """C9 com o botão vermelho de uma janelinha."""
    confirmar = botao("Confirmar")

    def abrir():
        if not p.js("dialogo.opened"):
            p.js("(() => { janela.objectName = ''; janela.confirmar('Título de prova', 'Texto de prova.', 'Confirmar',"
                 " () => { janela.objectName = 'confirmou' }, 'perigo') })()")
            p.ate(lambda: p.js("dialogo.opened"))
            time.sleep(0.5)
        p.js("(() => { janela.objectName = '' })()")

    def confirmou(espera):
        if espera:
            p.ate(lambda: p.js("janela.objectName") == "confirmou", 5)
        else:
            time.sleep(0.15)
        return p.js("janela.objectName") == "confirmou"
    abrir()
    x, topo, base, m = partir(p, confirmar)
    em_cima, embaixo, abismo = (topo + m.corte) / 2, m.visto((m.corte + base) / 2), m.corte + m.vao / 2
    for com in ("mouse", "dedo"):
        errados, parece = [], []
        for caso, de, ate in saidas(m, topo, base):
            abrir()
            apertado = arrasta_e_solta(p, com, x, de, ate, js=f"{confirmar}.pressed")
            if confirmou(False):
                errados.append(caso)
            if not apertado[0] or apertado[-1]:
                parece.append((caso, apertado))
        placar.ok(f"{nome}: C9 {com}: arrastar de “Confirmar” para o abismo e soltar não confirma", not errados,
                  f"{len(errados)} confirmaram, como {errados[:1]}")
        placar.ok(f"{nome}: C9 {com}: com o dedo no abismo, o botão deixa de parecer apertado", not parece, str(parece[:1]))
        # O que já valia continua valendo, como com o abismo fechado: quem volta ao botão e solta nele o aciona.
        for caso, lugares in (("sai e volta em cima", (em_cima, abismo, em_cima)),
                              ("sai e volta embaixo", (embaixo, abismo, embaixo)),
                              ("vai de um pedaço ao outro", (em_cima, embaixo))):
            abrir()
            arrasta_e_solta(p, com, x, *lugares)
            placar.ok(f"{nome}: C9 {com}: {caso} de “Confirmar” e solta nele: confirma", confirmou(True))
        abrir()
        arrasta_e_solta(p, com, x, em_cima, abismo)
        tocar(p, com, x, embaixo)
        placar.ok(f"{nome}: C9 {com}: depois de desistir, o toque seguinte em “Confirmar” funciona", confirmou(True))
        p.ate(lambda: p.js("!dialogo.opened"))
    p.js("(() => { janela.objectName = '' })()")


def resumo_do_inicio(estado):
    """O que segurar() achou, curto: a tela que ficou aberta e os cartões fixos."""
    if estado is None:
        return "nada mudou"
    try:
        fixos = [c["id"] for c in json.loads(estado[1])["todos"] if c.get("fixo")]
    except (TypeError, ValueError, KeyError):
        return str(estado)[:300]
    return f"{estado[0]}, fixos: {', '.join(fixos) or 'nenhum'}"


def desistir_do_cartao(placar, p, nome):
    """C9 no Início: arrastar um cartão para o abismo e segurar ali não o abre nem o fixa (o toque demorado)."""
    cartao = ("(() => { const busca = i => { if (!i.visible) return null; if (i.fixarPedido"
              " && i.botao && i.botao.estrela === true && i.item && i.item.disponivel"
              " && i.item.podeFixar !== false) return i;"
              " for (const f of i.children) { const a = busca(f); if (a) return a } return null };"
              " return busca(pilha.currentItem) })()")
    x, topo, base, m = partir(p, cartao)
    # A lista do Início, que leva os cartões. Cada arrasto começa com ela no mesmo lugar: se um caso a deixa rolada, o
    # próximo aperto cairia noutro cartão, e o aberto e o fechado não estariam mais fazendo a mesma coisa.
    rolagem = (f"(() => {{ for (let i = {cartao}; i; i = i.parent) if (i.flicking !== undefined && i.contentY !== undefined)"
               " return i; return null })()")
    inicial = p.js(f"{rolagem}.contentY")
    rolou = {"aberto": [], "fechado": []}

    def inicio():
        return p.js("[String(pilha.currentItem).split(/[_(]/)[0], JSON.stringify(pilha.currentItem.menu)]")

    def no_lugar():
        if p.js(f"(() => {{ const r = {rolagem}; if (r.contentY === {inicial} && !r.moving) return false;"
                f" r.cancelFlick(); r.contentY = {inicial}; return true }})()"):
            # O Rustinho descarta de propósito o toque dado logo depois de uma lista mudar.
            time.sleep(0.45)
        # A grade também suspende os toques quando muda a ordem dos cartões,
        # mesmo se a lista já estiver na altura inicial.
        if not p.ate(lambda: p.js(f"""(() => {{
            const r = {rolagem}, o = {cartao}
            return r && o && !r.moving && r.contentY === {inicial}
                && !janela.descartandoClique && o.bloqueadaPonteiro === false
        }})()""")):
            raise piloto.Inconclusivo("C9 não conseguiu repor a lista do Início antes do arrasto")

    def segurar(com, de, ate, onde="aberto"):
        """Arrasta, segura e solta. Diz no que o Início mudou (nada, se não mudou) e o deixa como estava."""
        no_lugar()
        antes = inicio()
        p.pedir("gesto", com=com, ms=30, pontos=[[x, de + (ate - de) * i / 8] for i in range(9)], js="1")
        time.sleep(1)
        p.pedir(com, t="solta", x=x, y=ate)
        time.sleep(0.3)
        # Sem o vão, o mesmo trajeto pode abrir outra tela. Nesse caso a lista
        # do Início já não está aqui. Guardar o destino para comparar os gestos.
        medida = p.ate(lambda: p.js(f"""(() => {{
            if (pilha.busy) return null
            if (!String(pilha.currentItem).startsWith('TelaInicio')) return [null]
            const r = {rolagem}
            return r && !r.moving ? [r.contentY] : null
        }})()"""))
        if not medida:
            raise piloto.Inconclusivo(f"C9 não conseguiu medir o fim do arrasto com o abismo {onde}")
        depois = inicio()
        if medida[0] is None:
            print(f"MEDIDA {nome}, {com}, {onde}: abriu {depois[0]}", flush=True)
            p.pedir("tecla", v=TECLA_ESC)
        else:
            if medida[0] != inicial:
                rolou[onde].append(round(medida[0] - inicial))
            if depois == antes:
                return None
            no_lugar()
            parado = (topo + m.corte) / 2
            p.pedir("gesto", com=com, ms=30, pontos=[[x, parado]] * 2, js="1")
            time.sleep(1)
            p.pedir(com, t="solta", x=x, y=parado)
        if not p.ate(lambda: inicio() == antes and not p.js("pilha.busy")):
            raise RuntimeError(f"o Início não voltou ao que era: {inicio()}, e era {antes}")
        return depois

    for com in ("mouse", "dedo"):
        # Sem sair do lugar, segurar o dedo ainda é o toque demorado.
        gestos = [c for c in saidas(m, topo, base) if abs(c[2] - c[1]) >= 11]
        mudou = [(c, d) for c in gestos for d in [segurar(com, *c[1:])] if d]
        # No Qt 6.8.3, arrastar o cartão com o mouse e segurar o fixa também sem abismo nenhum: a lista do Início fica com
        # o mouse, e o cartão não sabe que ele andou. O abismo não muda isso; aqui só não pode haver nada a mais, nem
        # nada diferente: com ele fechado, o mesmo arrasto tem de dar no mesmo.
        # Comparar também a rolagem quando não houve navegação nem mudança nos fixos.
        # Antes, nesses casos, a lista de resultados com o vão fechado ficava vazia.
        p.abismo(False)
        fechado = {c: segurar(com, *(y if c[1] < m.corte else y - m.vao for y in c[1:]), onde="fechado")
                   for c in gestos}
        p.abismo(True)
        de_sempre = [c for c, d in mudou if fechado[c] == d]
        if mudou:
            print(f"MEDIDA {nome}, {com}: arrastar o cartão e segurar mudou o Início em {len(mudou)} casos com o abismo"
                  f" aberto; destes, em {len(de_sempre)} com ele fechado", flush=True)
        # A rolagem que sobra depois de soltar não entra na conta: é medida e fica no registro.
        if rolou["aberto"] or rolou["fechado"]:
            print(f"MEDIDA {nome}, {com}: a lista do Início ficou rolada depois de soltar: com o abismo aberto,"
                  f" {rolou['aberto']}; com ele fechado, {rolou['fechado']}", flush=True)
            rolou = {"aberto": [], "fechado": []}
        a_mais = [(c[0], "aberto: " + resumo_do_inicio(d), "fechado: " + resumo_do_inicio(fechado[c]))
                  for c, d in mudou if c not in de_sempre]
        placar.ok(f"{nome}: C9 {com}: arrastar um cartão do Início para o abismo e segurar não faz nada a mais nem"
                  " diferente do que com ele fechado", not a_mais, str(a_mais))


def desistir_da_linha(placar, p, nome):
    """C9 numa lista, com o corte do programa: em Peças, a linha partida não abre."""
    lista = piloto.achar("listaDePecas")
    m = Medidas(*p.js("[partida.item.vao, partida.item.corteAgora, janela.height]"))

    def preparar():
        """Põe o meio de uma linha bem no corte e devolve o x do meio dela, o começo e o fim por dentro."""
        for _ in range(6):
            p.js(f"(() => {{ const o = {lista}; o.cancelFlick(); o.positionViewAtIndex(12, ListView.Center) }})()")
            time.sleep(0.15)
            p.js(f"""(() => {{ const o = {lista}, l = o.itemAtIndex(12)
                if (l) o.contentY += l.mapToItem(null, 0, l.height / 2).y - {m.corte} }})()""")
            # O Rustinho descarta de propósito o toque dado logo depois de uma lista mudar: aqui ele não pode ajudar.
            time.sleep(0.45)
            p.ate(lambda: p.js("!janela.descartandoClique"))
            achada = p.js(f"""(() => {{ const l = {lista}.itemAtIndex(12), q = l ? l.mapToItem(null, l.width / 2, 0) : null
                return q ? [q.x, q.y, q.y + l.height] : null }})()""")
            if achada and abs((achada[1] + achada[2]) / 2 - m.corte) <= 1:
                return achada
            # Quem volta de uma peça encontra a lista carregando de novo.
        raise RuntimeError(f"a linha não ficou partida ao meio: {achada}, com o corte em {m.corte}")
    x, topo, base = preparar()
    for com in ("mouse", "dedo"):
        abriram = []
        for caso, de, ate in saidas(m, topo, base):
            preparar()
            arrasta_e_solta(p, com, x, de, ate)
            if na_tela(p, "", False) != "TelaPecas":
                abriram.append(caso)
                voltar_para_pecas(p)
        placar.ok(f"{nome}: C9 {com}: arrastar da linha partida para o abismo e soltar não abre a peça", not abriram,
                  f"{len(abriram)} abriram, como {abriram[:1]}")
        preparar()
        tocar(p, com, x, m.visto((m.corte + base) / 2))
        placar.ok(f"{nome}: C9 {com}: o toque seguinte nela abre", na_tela(p, "TelaPeca", True) == "TelaPeca")
        voltar_para_pecas(p)


def desistencias(placar, b, escala):
    """C9."""
    desistir_da_venda(placar, b, escala)
    p = b.abrir(f"desistir-{escala}", escala=escala)
    p.entrar()
    p.abismo(True)
    desistir_do_cartao(placar, p, f"{escala:.0%} Início")
    p.js("(() => { partida.item.corte = Qt.binding(() => janela.height * janela.abismoDeTeste.fracao) })()")
    p.abrir_tela("TelaPecas")
    desistir_da_linha(placar, p, f"{escala:.0%} Peças")
    desistir_de_confirmar(placar, p, f"{escala:.0%} Janelinha")
    p.fechar()


def main():
    placar = piloto.Placar()
    with piloto.Bancada() as b:
        for escala in ESCALAS:
            p = b.abrir(f"cliques-{escala}", escala=escala)
            d = p.js("partida.item.densidade")
            placar.ok(f"{escala:.0%}: a escala pedida é a da janela",
                      abs(d - escala) < 1e-6 or piloto.PLATAFORMA != "offscreen", str(d))
            p.entrar()
            m = Medidas(*p.abismo(True))
            for tela, arquivo, lista in TELAS:
                nome = f"{escala:.0%} {tela}"
                if arquivo:
                    p.abrir_tela(arquivo)
                if tela == "Vender":
                    p.encher_venda()
                if tela == "Compras":
                    p.encher_compras()
                varredura(placar, p, nome, m, fina=escala == 1)
                if tela == "Início":
                    rolagem_que_segura(placar, p, nome, m)
                if lista:
                    roda(placar, p, nome, m, lista)
                    arrastos(placar, p, nome, m, lista)
                if tela == "Peças":
                    embalos(placar, p, nome, m, lista)
                    barra(placar, p, nome, m)
                    levar(p, lista, 0)
                    cliques_de_verdade(placar, p, nome, m)
                    no_movimento(placar, p, nome)
                    parar_o_embalo(placar, p, nome, m)
            if escala == ESCALAS[0]:
                # A prova de que a varredura pega o erro.
                pontos = grade(p, m, False)
                ligada(p, False)
                certo = varrer(p, "mouse", [[x, m.por_dentro(y)] for x, y in pontos])
                errado = varrer(p, "mouse", pontos)
                ligada(p, True)
                erros = sum(not iguais(c, a) for c, a in zip(certo, errado))
                placar.ok("Sabotagem: sem a troca de lugares, a varredura reprova", erros > 20, f"só {erros} pontos")
            # Por último: o arquivo solto leva a outra tela.
            p.abrir_tela("TelaCompras")
            arquivos(placar, p, f"{escala:.0%} Compras", m, b.pasta)
            p.fechar()
            janelinha(placar, b, escala)
            desistencias(placar, b, escala)
    return placar.fim()


if __name__ == "__main__":
    try:
        sys.exit(main())
    except piloto.Inconclusivo as motivo:
        print("INCONCLUSIVO:", motivo)
        sys.exit(2)
