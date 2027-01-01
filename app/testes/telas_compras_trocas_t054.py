#!/usr/bin/env python3
"""T054 a T058 (pedidos do proprietário de 20/11/2026), na tela de verdade.

Compras (T054):
  (0.9.20, decisões do dono de 29 e 30/12/2026: a tela só diz quantas são, e
  "Ver as notas" abre a lista no abismo; a nota tocada toma o lugar da lista no
  mesmo vão, e fechá-la traz a lista de volta.)
  C1  com 350 notas de outro CNPJ, a busca continua dentro da janela (elas são
      uma linha só, e não empurram o resto da tela para fora);
  C2  "Ver as notas" abre a lista no vão; rolando-a com a roda do mouse, a
      última nota aparece na área da lista, com o Descartar na mesma linha;
  C3  Descartar na última: a tela conta uma a menos na hora e a lista não
      volta para o começo (a nota de cima continua à vista);
  C4  o clique numa nota abre a janelinha daquela nota, e só dela;
  C5  com a janelinha aberta, o "Mostrar valores" do canto da tela continua no
      mesmo lugar, um só (não duplicado), e responde ao clique: os números aparecem na janelinha e o
      controle vira "Esconder valores" (016 T080: o nome do ícone); outro clique esconde de novo;
  C6  "Descartar nota" na janelinha tira a nota da lista na hora, e a lista
      volta no mesmo vão;
  C7  fechada a lista pela seta, o controle volta ao lugar de sempre e funciona;
  C8  o mesmo em janelas menores (1024 x 600, 800 x 520, 640 x 480 e
      340 x 480, a menor que o programa aceita): a busca à vista, a última
      nota alcançável e o controle clicável com a janelinha aberta; o Esc volta
      da nota à lista, e da lista à tela.

Trocas e devoluções (T055), com Orçamentos como referência:
  T1  os três botões ficam acima da barra de busca, e a barra ocupa a largura
      da tela (começa na margem da esquerda e vai até a da direita);
  T2  cada botão mantém a busca dele: Vales-troca não tem busca, Já devolvidas
      tem a dica própria, e os botões não mudam de lugar ao trocar;
  T3  a busca continua funcionando (o texto digitado entra na barra);
  T4  em janelas menores, os botões e a barra ficam dentro da janela, a barra
      embaixo dos botões.

Financeiro › A pagar e Cheques (T056):
  F1  A pagar: Em aberto, Pagas e Todas numa linha (com Categorias à direita),
      acima da busca; a busca na largura toda; os cartões, as abas e o Lançar
      conta no lugar (FC1, o mesmo em Cheques, com Em carteira e Todos);
  F2  filtros e busca ficam no lugar. Em Cheques, sobem juntos ao sair o resumo (FC2);
  F3  a busca recebe o texto (FC3);
  F4  em janelas menores, filtros, Categorias e busca dentro da janela, a busca
      embaixo e larga (mais da metade da área), nada escondido (FC4).

Ordens de serviço (T057):
  O1  Abertas, Prontas, Entregues e Todas numa linha acima da busca; a busca na
      largura toda; o Nova OS no canto de cima;
  O2  trocar o filtro não mexe nos filtros nem na busca;
  O3  a busca recebe o texto;
  O4  em janelas menores, filtros e busca dentro da janela, a busca embaixo e
      larga, o Nova OS à vista.

Pendências de identificação XML, a partir de Peças (T058; migrado na T038 da
016 para o assistente TelaPendenciasXml, a porta única da D22: a janela com as
pílulas "Trazer cadastros" / "Pendências de identificação (N)" e a pendência
aberta uma a uma deixaram de existir):
  P1  a faixa de Peças abre o assistente na triagem, sem
      abrir peça nenhuma;
  P2  as pílulas "Trazer cadastros" e "Pendências de identificação (N)" não
      existem mais; alternar 4 vezes entre a triagem e "Peças novas" muda só a
      página do assistente: a pilha fica igual e Peças não abre peça nenhuma;
  P3  "Peças novas" lista os itens de uma vez, sem "Abrir pendência",
      "Escolher peça existente" nem "Todas as pendências";
  P4  a seta volta de "Peças novas" para a triagem, sem fechar o assistente;
  P5  o Esc faz o mesmo e, na triagem, fecha o assistente e volta a Peças
      (a pilha diminui um), intacta;
  P6  com outra janelinha por cima ("Qual é a peça?"), o Esc fecha só ela;
  P7  como caixa, o assistente abre sem senha; o descarte pede a senha do
      gerente por cima, e o Esc fecha só a senha (nada gravado).

    python3 app/testes/telas_compras_trocas_t054.py [pasta para as fotos]
    RUSTINHO_CASOS=F python3 app/testes/telas_compras_trocas_t054.py   (só alguns grupos: C, T, O, F, P)

Precisa de: Xvfb, xdotool, ImageMagick (import), cargo. Sempre pelo
rodar_isolado.sh (rede isolada).
"""

import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":69")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import telas_unidades as u  # noqa: E402
import tela_virtual  # noqa: E402

base = u.base
TELA = u.TELA
xdo = base.xdo
simples = base.simples
N = 350
TAMANHOS_MENORES = ((1024, 600), (800, 520), (640, 480), (340, 480))

resultados = []

# Falhas conhecidas que NÃO vêm destas mudanças: vazia após correção do BUG-20261120-FN34 (0.9.19-dev.1).
ESPERADAS = {}


def conferir(codigo, nome, certo, detalhe=""):
    resultados.append((codigo, bool(certo), nome, detalhe))
    if not certo and codigo in ESPERADAS:
        # O mesmo formato dos outros roteiros: o manifesto da CI conta "falha ESPERADA" (T054-R5 da revisão).
        print(f"  ✘ {codigo} {nome} — falha ESPERADA: {ESPERADAS[codigo]} · {detalhe}", flush=True)
        return
    print(("✔ " if certo else "✘ ") + f"{codigo} {nome}" + ("" if certo else f" — {detalhe}"), flush=True)


def montar_loja(pasta, notas=0):
    dados = {"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_NOTAS_T054": str(notas)}
    base._aux_nucleo.executar("lojas_de_teste", "montar_geometria", dados, raiz=base.RAIZ)


def loja_nova(modelo):
    """Uma cópia só para esta janela: o que se procura fica guardado por pessoa, e a janela seguinte abriria com ele."""
    pasta = os.path.join(tempfile.mkdtemp(prefix="rustinho-copia-t054-"), "loja")
    shutil.copytree(modelo, pasta)
    return pasta


def esperar_janela():
    for _ in range(150):
        s = subprocess.run(["xdotool", "search", "--onlyvisible", "--class", "rustinho"],
                           env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
        if s.stdout.split():
            return
        time.sleep(0.2)


def so_textos(t):
    return [(x, y, tx) for x, y, tx in t if not tx.startswith(("GEO:", "RET:", "TOQUE:"))]


def achar(t, trecho, comeca=False):
    s = simples(trecho)
    return [(x, y, tx) for x, y, tx in so_textos(t)
            if (simples(tx).startswith(s) if comeca else s in simples(tx))]


def igual(t, texto):
    return [(x, y, tx) for x, y, tx in so_textos(t) if simples(tx) == simples(texto)]


def retangulo(t, texto):
    """(x, y, largura, altura) do texto, pelas linhas RET: (--medir-toque)."""
    for r in u.rets(t):
        if simples(r[6]) == simples(texto):
            return r[:4]
    return None


class Tela:
    def __init__(self, rr):
        self.rr = rr

    def janela(self):
        return u.tema.janela_do_rustinho()

    def clicar_ponto(self, x, y):
        px, py = self.rr.ponto(x, y)
        xdo("mousemove", str(px), str(py), "click", "1")

    def rolar(self, x, y, vezes, para_baixo=True):
        """Giros da roda com intervalo de pessoa (100 ms): giros muito rápidos
        o Qt junta num só deslize, e cada giro anda cerca de uma linha (medido
        na sonda de 20/11, `PR/i5_evid/sonda_roda.txt`)."""
        px, py = self.rr.ponto(x, y)
        xdo("mousemove", str(px), str(py))
        xdo("click", "--repeat", str(vezes), "--delay", "100", "5" if para_baixo else "4")
        time.sleep(1.2)


def faixa_visivel(t):
    """(alto, baixo) da área em que o nome do arquivo de uma nota fica com
    folga dentro da lista (objectName "listaNaoImportadas"). Uma linha cortada
    pela borda da lista além disso não conta como à vista (o clique nela pode
    cair fora da lista)."""
    lista = u.geos(t).get("listaNaoImportadas")
    if not lista:
        return None
    # A lista de verdade (T054-R6 + D-IMG-4): em linhas de 2 andares (fornecedor/nota + arquivo embaixo),
    # o nome do arquivo da última linha fica ~15 px acima da borda inferior, 100% visível.
    return lista[1] + 10, lista[1] + lista[3] - 8


def abrir_lista(rr):
    """"Ver as notas". Devolve o que está errado na lista dentro do vão, ou ""."""
    rr.clicar("Ver as notas")
    return no_vao(rr)


def no_vao(rr):
    return base.janelinha_no_vao(rr.esperar_vao(lambda t: base.janelinha_no_vao(t) == ""))


def na_tela(t):
    """A tela sem janelinha nenhuma, com o vão fechado."""
    vao = base.vao_da_tela(t)
    return not base.geos_de(t, "fundoDaJanelinha") and vao["altura"] == 0 and vao["parado"]


def quantas(n):
    return f"{n} notas são de outro CNPJ."


def notas_na_lista(t):
    # A P85 também mostra arquivos no cartão por trás da lista do abismo.
    lista = u.geos(t).get("listaNaoImportadas")
    return [(x, y, tx) for x, y, tx in achar(t, "nota-") if lista and u.dentro(x, y, lista)]


def linha_da_nota(t, numero):
    return [r for r in notas_na_lista(t) if f"nota-{numero:03d}.xml" in r[2]]


def botao_na_linha(t, texto, linha):
    # O fornecedor pode ocupar várias linhas. Confira o botão no retângulo da própria nota.
    return [(x, y, tx) for x, y, tx in igual(t, texto) if linha and u.dentro(x, y, linha)]


def botao_inteiro(t, botao, largura, altura):
    """Conferir a área de clique da ação na linha, inclusive a borda de baixo. Na janela de 340 × 480 a lista do vão tem 72 pontos e
    a linha, 88: ela rola por dentro, e no fim da lista o botão aparece com no mínimo 32 dos 40 pontos dele."""
    lista = u.geos(t).get("listaNaoImportadas")
    if not lista or not botao:
        return False
    x, y, w, h = lista
    bx, by, texto = botao[0]
    for cx, cy, linha in t:
        if not linha.startswith("TOQUE:botao|") or abs(cx - bx) > 1 or abs(cy - by) > 1:
            continue
        _, _, _, nome, area, ligado = linha.split("|")
        if nome == texto and ligado == "1":
            a, b, l, alt = map(float, area.split(","))
            a_vista = min(b + alt, y + h, altura) - max(b, y, 0)
            return (l > 0 and alt > 0 and a >= max(x, 0) - 1 and a + l <= min(x + w, largura) + 1
                    and a_vista >= (alt - 1 if h >= 88 else 32))
    return False


def ir_ao_fim(tela, rr, ultimo, limite=40):
    """Rola a lista com a roda até a nota `ultimo` ficar na área da lista. Devolve os textos."""
    t = rr.textos()
    parada = 0
    anterior = None
    for _ in range(limite):
        area = faixa_visivel(t)
        linha = linha_da_nota(t, ultimo)
        if area is None or linha and area[0] < linha[0][1] < area[1]:
            return t
        # A lista não rola (nem ela, nem o cartão em volta mudam de lugar): desiste. Na janela pequena o vão mostra uma linha por
        # vez, e às vezes nenhuma inteira: por isso conta o lugar da rolagem, e não a linha à vista.
        lugar = (base.rolagem_de(t, "listaNaoImportadas"), area)
        parada = parada + 1 if lugar == anterior else 0
        if parada >= 3:
            return t
        anterior = lugar
        x, _, larg, _ = u.geos(t)["listaNaoImportadas"]
        tela.rolar(int(x + larg / 3), int(area[0] + area[1]) // 2, 25)
        t = rr.textos()
    return t


def casos_compras(fotos, w, h, completo):
    # Cada janela recebe a própria fila. Ver relê o XML fictício, e o descarte
    # exercitado por C3 e C6 não afeta as próximas medidas.
    pasta = tempfile.mkdtemp(prefix="rustinho-compras-t054-")
    montar_loja(pasta, N)
    rr = u.Rustinho(pasta, "TelaCompras", {}, fotos, f"compras_{w}x{h}")
    tela = Tela(rr)
    sufixo = "" if completo else f" ({w} x {h})"
    pre = "C" if completo else f"C8-{w}x{h}-"
    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(w, h)
        rr.entrar("Ana")
        time.sleep(3)
        _, _, ww, wh = tela.janela()
        t = rr.textos()
        rr.foto("-0")
        busca = igual(t, "Buscar compra ou data de emissão") or igual(t, "Buscar por fornecedor, número da nota, chave, peça ou emissão")
        area_busca = retangulo(t, busca[0][2]) if busca else None
        conferir(pre + "1", "a busca continua dentro da janela com 350 notas" + sufixo,
                 area_busca and area_busca[1] >= 0 and area_busca[1] + area_busca[3] <= wh,
                 f"busca em {area_busca}, janela {ww} x {wh}")
        olho_antes = igual(t, "Mostrar valores")

        errado = abrir_lista(rr)
        t = ir_ao_fim(tela, rr, N)
        rr.foto("-1-fim")
        area = faixa_visivel(t)
        ultima = linha_da_nota(t, N)
        ok = bool(area and ultima and area[0] < ultima[0][1] < area[1] and ultima[0][1] < wh)
        linha = u.geos(t).get(f"notaDeOutroCnpj{N - 1}")
        descartar = botao_na_linha(t, "Descartar", linha)
        conferir(pre + "2", "Ver as notas abre a lista no vão, e a última nota aparece nela, com o Descartar" + sufixo,
                 errado == "" and ok and linha and u.dentro(*ultima[0][:2], linha) and botao_inteiro(t, descartar, ww, wh),
                 f"no vão: {errado or 'certa'}, área {area}, última {ultima[:1]}, linha {linha}, Descartar {descartar[:1]}")

        if completo and ok and descartar:
            tela.clicar_ponto(descartar[0][0], descartar[0][1])
            time.sleep(0.8)
            t = rr.esperar_vao(lambda x: base.pilula_no_vao(x, "A nota 502 foi descartada.") == "", 3)
            rr.foto("-2-descartou")
            conta = igual(t, quantas(N - 1)) and not linha_da_nota(t, N)
            aviso = base.pilula_no_vao(t, "A nota 502 foi descartada.")
            # O aviso do descarte divide o vão com a lista por uns segundos, e ela encolhe. Quando ele passa, a última de agora
            # está no fim dela: a lista não voltou ao começo.
            t = rr.esperar_vao(lambda x: not base.pilulas_do_vao(x), 14)
            rr.foto("-2-sem-o-aviso")
            area = faixa_visivel(t)
            vizinha = linha_da_nota(t, N - 1)
            conferir("C3", "Descartar: conta uma a menos na hora e a lista fica onde estava",
                     conta and aviso == "" and base.janelinha_no_vao(t) == "" and not base.pilulas_do_vao(t)
                     and vizinha and area and area[0] < vizinha[0][1] < area[1],
                     f"conta {achar(t, 'de outro CNPJ.')[:1]}, aviso: {aviso or 'certo'}, vizinha {vizinha[:1]}, área {area}")
        elif completo:
            conferir("C3", "Descartar: conta uma a menos na hora e a lista fica onde estava", False,
                     "sem a última nota à vista, não deu para descartar")

        # O clique numa nota à vista (a de cima da que sumiu, ou a última à vista).
        t = rr.textos()
        area = faixa_visivel(t)
        visiveis = [x for x in notas_na_lista(t) if area and area[0] < x[1] < min(area[1], wh)]
        alvo = visiveis[-1] if visiveis else None
        if alvo:
            tela.clicar_ponto(alvo[0], alvo[1])
            rr.esperar_vao(lambda x: achar(x, "CNPJ da nota é diferente") and base.janelinha_no_vao(x) == "")
        errado = no_vao(rr)
        t = rr.textos()
        rr.foto("-3-ver")
        abriu = achar(t, "CNPJ da nota é diferente")
        nome_alvo = alvo[2].split(" — ")[0] if alvo else "?"
        if completo:
            conferir("C4", "o clique na nota abre a janelinha dela, no lugar da lista",
                     abriu and errado == "" and [x[2] for x in achar(t, "nota-")] == [nome_alvo]
                     and achar(t, "O destinatário da nota 501 não é a loja"),
                     f"alvo {nome_alvo}, janelinha {abriu[:1]}, no vão: {errado or 'certa'}, {achar(t, 'nota-')[:3]}")

        # C5: o controle do canto com a janelinha aberta.
        olho = igual(t, "Mostrar valores")
        # T054-R4 da revisão: um controle só ("não duplicar o controle").
        um_so = len(olho) + len(igual(t, "Esconder valores")) == 1
        mesmo_lugar = olho and olho_antes and abs(olho[0][0] - olho_antes[0][0]) <= 2 \
            and abs(olho[0][1] - olho_antes[0][1]) <= 2
        dentro = olho and 0 < olho[0][0] < ww and 0 < olho[0][1] < wh
        clicou = False
        if abriu and olho:
            tela.clicar_ponto(olho[0][0], olho[0][1])
            time.sleep(0.8)
            t2 = rr.textos()
            rr.foto("-4-olho-aberto")
            clicou = bool(achar(t2, "11.444.777/0001-61") and igual(t2, "Esconder valores")
                          and achar(t2, "CNPJ da nota é diferente"))
            um_so = um_so and len(igual(t2, "Esconder valores")) + len(igual(t2, "Mostrar valores")) == 1
            esc = igual(t2, "Esconder valores")
            if esc:
                tela.clicar_ponto(esc[0][0], esc[0][1])
                time.sleep(0.8)
            t3 = rr.textos()
            fechou_de_novo = bool(igual(t3, "Mostrar valores") and not achar(t3, "11.444.777/0001-61")
                                  and achar(t3, "CNPJ da nota é diferente"))
        else:
            fechou_de_novo = False
        conferir(pre + ("5" if completo else "5"),
                 "com a janelinha aberta, o Mostrar valores fica no lugar e responde" + sufixo,
                 abriu and um_so and mesmo_lugar and dentro and clicou and fechou_de_novo,
                 f"janelinha {bool(abriu)}, um controle só {um_so}, olho {olho[:1]} (antes {olho_antes[:1]}), "
                 f"clique mostrou {clicou}, esconder de novo {fechou_de_novo}")

        if completo and abriu:
            rr.clicar("Descartar nota")
            t = rr.esperar_vao(lambda x: achar(x, "Notas de outro CNPJ") and base.janelinha_no_vao(x) == "")
            rr.foto("-5-descartar-nota")
            conferir("C6", "Descartar nota na janelinha tira a nota da lista na hora, e a lista volta no mesmo vão",
                     not achar(t, "CNPJ da nota é diferente") and igual(t, quantas(N - 2)) and not achar(t, nome_alvo)
                     and achar(t, "nota-") and base.janelinha_no_vao(t) == "",
                     f"conta {achar(t, 'de outro CNPJ.')[:1]}, a nota {achar(t, nome_alvo)[:1]}, "
                     f"no vão: {base.janelinha_no_vao(t) or 'certa'}")
            # O aviso do descarte ("A nota 501 foi descartada.") está no vão com a lista: passa sozinho antes de a pessoa sair.
            rr.esperar_vao(lambda x: not base.pilulas_do_vao(x), 14)
            rr.clicar_seta_de_cima()
            rr.esperar_vao(na_tela)
            t = rr.textos_para_clicar()  # logo que o vão fecha, o clique ainda é descartado (N6)
            olho = igual(t, "Mostrar valores")
            if olho:
                tela.clicar_ponto(olho[0][0], olho[0][1])
                time.sleep(0.8)
            t2 = rr.textos()
            conferir("C7", "fechada a lista pela seta, o controle volta ao lugar e funciona",
                     na_tela(t) and olho and olho_antes and abs(olho[0][0] - olho_antes[0][0]) <= 2
                     and abs(olho[0][1] - olho_antes[0][1]) <= 2 and igual(t2, "Esconder valores"),
                     f"olho {olho[:1]} (antes {olho_antes[:1]}), depois do clique {igual(t2, 'Esconder valores')[:1]}")
            esc = igual(t2, "Esconder valores")
            if esc:
                tela.clicar_ponto(esc[0][0], esc[0][1])
                time.sleep(0.6)
        elif abriu:
            xdo("key", "Escape")
            t = rr.esperar_vao(lambda x: achar(x, "Notas de outro CNPJ") and base.janelinha_no_vao(x) == "")
            voltou = bool(achar(t, "Notas de outro CNPJ") and not achar(t, "CNPJ da nota é diferente"))
            xdo("key", "Escape")
            t = rr.esperar_vao(na_tela)
            conferir(pre + "6", "o Esc volta da nota à lista, e da lista à tela, sem descartar nada" + sufixo,
                     voltou and na_tela(t) and igual(t, quantas(N)),
                     f"voltou à lista {voltou}, tela {na_tela(t)}, conta {achar(t, 'de outro CNPJ.')[:1]}")
    finally:
        rr.fechar()


def casos_trocas(modelo, fotos, w, h, completo):
    rr = u.Rustinho(loja_nova(modelo), "TelaTrocas", {}, fotos, f"trocas_{w}x{h}")
    tela = Tela(rr)
    sufixo = "" if completo else f" ({w} x {h})"
    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(w, h)
        rr.entrar("Ana")
        time.sleep(3)
        _, _, ww, wh = tela.janela()
        t = rr.textos()
        rr.foto("-0")
        botoes = [igual(t, n) for n in ("Devolver", "Vales-troca", "Já devolvidas")]
        dica = dica_de_devolver(t)
        rb = retangulo(t, "Devolver")
        rd = [r for r in u.rets(t) if simples(r[6]).startswith(tuple(map(simples, DICAS_DE_DEVOLVER)))]
        copiar = igual(t, "Copiar a busca")
        todos = all(botoes) and dica
        acima = todos and max(b[0][1] for b in botoes) + 20 < dica[0][1]
        if completo:
            largura_toda = bool(rd and rb and abs(rd[0][0] - rb[0]) < 120 and copiar
                                and copiar[0][0] > ww - 120)
            conferir("T1", "os três botões acima da busca, e a busca na largura da tela", acima and largura_toda,
                     f"botões {[b[:1] for b in botoes]}, dica {rd[:1]}, Devolver {rb}, copiar {copiar[:1]}, "
                     f"janela {ww}")
            lugar = [b[0][:2] for b in botoes]
            rr.clicar("Vales-troca")
            time.sleep(1)
            t = rr.textos()
            rr.foto("-1-vales")
            sem_busca = not dica_de_devolver(t) and not achar(t, "cliente ou peça")
            lugar_v = [igual(t, n)[0][:2] if igual(t, n) else None for n in ("Devolver", "Vales-troca", "Já devolvidas")]
            rr.clicar("Já devolvidas")
            time.sleep(1)
            t = rr.textos()
            rr.foto("-2-feitas")
            dica_f = achar(t, "Buscar por devolução, venda, cliente ou peça")
            lugar_f = [igual(t, n)[0][:2] if igual(t, n) else None for n in ("Devolver", "Vales-troca", "Já devolvidas")]
            conferir("T2", "cada botão com a busca dele, e os botões não mudam de lugar",
                     sem_busca and dica_f and dica_f[0][1] > max(p[1] for p in lugar) + 20
                     and lugar_v == lugar and lugar_f == lugar,
                     f"vales sem busca {sem_busca}, dica de Já devolvidas {dica_f[:1]}, "
                     f"lugares {lugar} / {lugar_v} / {lugar_f}")
            rr.clicar("Devolver")
            time.sleep(1)
            t = rr.textos()
            d = dica_de_devolver(t)
            if d:
                tela.clicar_ponto(d[0][0], d[0][1])
                time.sleep(0.4)
                xdo("type", "--delay", "60", "correia")
                time.sleep(1.2)
            t = rr.textos()
            rr.foto("-3-busca")
            conferir("T3", "a busca recebe o texto e continua no lugar", achar(t, "correia")
                     and (not d or abs(achar(t, "correia")[0][1] - d[0][1]) <= 4),
                     f"texto {achar(t, 'correia')[:1]}, dica antes {d[:1]}")
        else:
            dentro = todos and all(0 <= r[0] and r[0] + r[2] <= ww + 1 for n in ("Devolver", "Vales-troca", "Já devolvidas")
                                   for r in [retangulo(t, n)] if r) and rd and rd[0][0] + rd[0][2] <= ww + 1
            conferir(f"T4-{w}x{h}", "botões e busca dentro da janela, a busca embaixo dos botões" + sufixo,
                     acima and dentro, f"botões {[b[:1] for b in botoes]}, dica {rd[:1]}, janela {ww} x {wh}")
    finally:
        rr.fechar()


def casos_financeiro(modelo, fotos, secao, w, h, completo):
    """T056: A pagar e Cheques com os filtros numa linha própria e a busca embaixo."""
    if secao == "pagar":
        filtros, dica_txt, nome = ("Em aberto", "Pagas", "Todas"), "Buscar conta, fornecedor, categoria ou número da nota", "F"
    else:
        filtros, dica_txt, nome = ("Em carteira", "Todos"), "Procurar: número, quem assinou, cliente ou banco", "FC"
    pasta = loja_nova(modelo)
    rr = u.Rustinho(pasta, "TelaFinanceiro", {"secao": secao}, fotos, f"fin_{secao}_{w}x{h}")
    tela = Tela(rr)
    sufixo = "" if completo else f" ({w} x {h})"

    def medir_filtros(textos):
        # "Em carteira" também é o título de um cartão. Medir as pílulas.
        alvos = [linha for linha in textos if linha[2].startswith("RET:") and linha[2].split("|", 3)[2] == "Pilulas"]
        caixas = [retangulo(alvos, f) for f in filtros]
        centros = [(r[0] + r[2] / 2, r[1] + r[3] / 2) if r else None for r in caixas]
        return centros, caixas

    def filtro_escolhido():
        # Uma lista vazia pode parecer idêntica mesmo quando o clique falhou.
        banco = os.path.join(pasta, "rustinho.db")
        c = sqlite3.connect(f"file:{banco}?mode=ro", uri=True)
        try:
            consulta = c.execute("""SELECT l.estado_json FROM lembranca_tela l JOIN usuario u ON u.id = l.usuario_id
                                    WHERE u.nome='Ana' AND l.tela='busca/TelaFinanceiro'""").fetchone()
            estado = json.loads(consulta[0]) if consulta else {}
            filtro = estado.get("vistas", {}).get(secao)
            return filtro, estado.get("textos", {}).get(f"{secao}/{filtro}")
        finally:
            c.close()

    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(w, h)
        rr.entrar("Ana")
        time.sleep(3)
        _, _, ww, wh = tela.janela()
        t = rr.textos()
        rr.foto("-0")
        fs, caixas = medir_filtros(t)
        rd = [r for r in u.rets(t) if simples(r[6]).startswith(simples(dica_txt[:30]))]
        dica = achar(t, dica_txt[:30])
        copiar = igual(t, "Copiar a busca")
        abas = igual(t, "A pagar") if secao == "pagar" else igual(t, "Cheques")
        acima = all(fs) and dica and max(f[1] for f in fs) + 20 < dica[0][1]
        largura = bool(rd and copiar and rd[0][0] < 150 and copiar[-1][0] > ww - 120)
        extra = True
        detalhe_extra = ""
        if secao == "pagar":
            cat = igual(t, "Categorias")
            lancar = igual(t, "Lançar conta")
            extra = bool(cat and fs[0] and abs(cat[0][1] - fs[0][1]) <= 8 and dica and cat[0][1] < dica[0][1] - 20
                         and lancar)
            detalhe_extra = f", Categorias {cat[:1]}, Lançar conta {lancar[:1]}"
        if completo:
            def cartoes(textos):
                rotulos = [linha for linha in textos if linha[2].startswith("RET:") and linha[2].split("|", 3)[2] == "Rotulo"]
                nomes = ("Total a pagar",) if secao == "pagar" else ("Em carteira", "Pode depositar", "Próximos 30 dias", "Devolvidos")
                return [retangulo(rotulos, n) for n in nomes]

            conferir(f"{nome}1", f"{'A pagar' if secao == 'pagar' else 'Cheques'}: os filtros numa linha acima da busca, "
                                 "a busca na largura toda, os cartões e as abas no lugar",
                     acima and largura and extra and all(cartoes(t)) and abas,
                     f"filtros {fs}, dica {rd[:1]}, copiar {copiar[-1:]}, janela {ww}{detalhe_extra}")
            lugar = fs
            clicou = rr.clicar(filtros[-1])
            time.sleep(1.2)
            t = rr.textos()
            rr.foto("-1-filtro")
            lugar2, _ = medir_filtros(t)
            d2 = achar(t, dica_txt[:30])
            if d2:
                tela.clicar_ponto(d2[0][0], d2[0][1])
                time.sleep(0.4)
                xdo("type", "--delay", "60", "energia")
            # O filtro é guardado junto da busca, depois que há texto.
            esperado = "todas" if secao == "pagar" else "todos"
            limite = time.monotonic() + 5
            escolhido, texto = filtro_escolhido()
            while clicou and d2 and texto != "energia" and time.monotonic() < limite:
                time.sleep(0.1)
                escolhido, texto = filtro_escolhido()
            # P124: em Todos saem os quatro números (86 px mais 12 de intervalo em 1920×1080).
            subida = 98 if secao == "cheques" else 0
            resumo = not any(cartoes(t)) if subida else all(cartoes(t))
            conferir(f"{nome}2", "filtros e busca só sobem o espaço do resumo que saiu",
                     clicou and escolhido == esperado and resumo and all(lugar)
                     and lugar2 == [(x, y - subida) for x, y in lugar]
                     and d2 and dica and d2[0][:2] == (dica[0][0], dica[0][1] - subida),
                     f"escolhido {escolhido}, filtros {lugar} → {lugar2}, busca {dica[:1]} → {d2[:1]}")
            t = rr.textos()
            rr.foto("-2-busca")
            conferir(f"{nome}3", "a busca recebe e guarda o texto no filtro escolhido",
                     achar(t, "energia") and texto == "energia" and escolhido == esperado,
                     f"campo {achar(t, 'energia')[:1]}, guardado {texto!r} em {escolhido}")
        else:
            # BUG-20261120-FN34: na janela mínima (340 x 480), a tela Financeiro rola verticalmente
            # até os filtros, Categorias e a busca ficarem inteiros dentro da janela.
            if secao == "pagar" and h < 560:
                rc0 = retangulo(t, "Categorias")
                if not (rc0 and rc0[1] + rc0[3] <= wh and dica and dica[0][1] <= wh):
                    tela.rolar(ww // 2, wh // 2, 12, para_baixo=True)
                    t = rr.textos()
                    rr.foto("-1-rolado")
                    fs, caixas = medir_filtros(t)
                    rd = [r for r in u.rets(t) if simples(r[6]).startswith(simples(dica_txt[:30]))]
                    dica = achar(t, dica_txt[:30])
                    copiar = igual(t, "Copiar a busca")
                    acima = all(fs) and dica and max(f[1] for f in fs) + 20 < dica[0][1]
            dentro = all(caixas) and all(0 <= r[0] and r[0] + r[2] <= ww + 1 and 0 <= r[1] and r[1] + r[3] <= wh + 1
                                          for r in caixas + rd[:1]) and copiar and copiar[-1][0] < ww
            if secao == "pagar":
                rc = retangulo(t, "Categorias")
                dentro = dentro and rc and rc[0] + rc[2] <= ww + 1 and 0 <= rc[1] and rc[1] + rc[3] <= wh + 1
            conferir(f"{nome}4-{w}x{h}", "filtros e busca dentro da janela, a busca embaixo e larga" + sufixo,
                     acima and dentro and copiar and rd and copiar[-1][0] - rd[0][0] > 0.5 * (ww - 64),
                     f"filtros {fs}, dica {rd[:1]}, copiar {copiar[-1:]}, janela {ww} x {wh}"
                     f"{detalhe_extra}")
    finally:
        rr.fechar()


def casos_ordens(modelo, fotos, w, h, completo):
    """T057: Ordens de serviço com os filtros numa linha própria e a busca embaixo."""
    filtros, dica_txt = ("Abertas", "Prontas", "Entregues", "Todas"), "Placa, cliente, carro"
    rr = u.Rustinho(loja_nova(modelo), "TelaOrdens", {}, fotos, f"ordens_{w}x{h}")
    tela = Tela(rr)
    sufixo = "" if completo else f" ({w} x {h})"
    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(w, h)
        rr.entrar("Ana")
        time.sleep(3)
        _, _, ww, wh = tela.janela()
        t = rr.textos()
        rr.foto("-0")
        fs = [achar(t, f, comeca=True)[:1] for f in filtros]
        rd = [r for r in u.rets(t) if simples(r[6]).startswith(simples(dica_txt))]
        dica = achar(t, dica_txt)
        copiar = igual(t, "Copiar a busca")
        nova = igual(t, "Nova OS")
        acima = all(fs) and dica and max(f[0][1] for f in fs) + 20 < dica[0][1]
        if completo:
            largura = bool(rd and copiar and rd[0][0] < 150 and copiar[-1][0] > ww - 120)
            topo = bool(nova and fs[0] and nova[0][1] < fs[0][0][1] and nova[0][0] > ww - 300)
            conferir("O1", "OS: os filtros numa linha acima da busca, a busca na largura toda, o Nova OS no canto de cima",
                     acima and largura and topo,
                     f"filtros {fs}, dica {rd[:1]}, copiar {copiar[-1:]}, Nova OS {nova[:1]}, janela {ww}")
            lugar = [f[0][:2] for f in fs]
            rr.clicar("Todas")
            time.sleep(1.2)
            t = rr.textos()
            rr.foto("-1-filtro")
            lugar2 = [achar(t, f, comeca=True)[0][:2] if achar(t, f, comeca=True) else None for f in filtros]
            d2 = achar(t, dica_txt)
            conferir("O2", "trocar o filtro não mexe nos filtros nem na busca",
                     lugar2 == lugar and d2 and dica and d2[0][:2] == dica[0][:2],
                     f"filtros {lugar} → {lugar2}, busca {dica[:1]} → {d2[:1]}")
            if d2:
                tela.clicar_ponto(d2[0][0], d2[0][1])
                time.sleep(0.4)
                xdo("type", "--delay", "60", "ABC1D23")
                time.sleep(1.2)
            t = rr.textos()
            rr.foto("-2-busca")
            conferir("O3", "a busca recebe o texto", achar(t, "ABC1D23"), f"{achar(t, 'ABC1D23')[:1]}")
        else:
            dentro = all(fs) and all(0 <= r[0] and r[0] + r[2] <= ww + 1 for f in filtros
                                     for r in [retangulo(t, achar(t, f, comeca=True)[0][2])] if fs and r) \
                and copiar and copiar[-1][0] < ww and nova
            conferir(f"O4-{w}x{h}", "filtros e busca dentro da janela, a busca embaixo e larga" + sufixo,
                     acima and dentro and rd and copiar and copiar[-1][0] - rd[0][0] > 0.5 * (ww - 64),
                     f"filtros {fs}, dica {rd[:1]}, copiar {copiar[-1:]}, Nova OS {nova[:1]}, janela {ww} x {wh}")
    finally:
        rr.fechar()


def montar_loja_pecas(pasta):
    """A loja do roteiro da lista de peças (K06): 120 peças e 2 pendências de identificação XML, mais a Bia (caixa)."""
    base._aux_nucleo.executar("lojas_de_teste", "montar_pendencias_com_caixa", {"RUSTINHO_LOJA_TESTE": pasta}, raiz=base.RAIZ)


# T038 da 016 (P-24): o grupo P migrado para o assistente TelaPendenciasXml (D22, a porta única). As linhas do despejo
# que ele usa: MODELO: (pagina:linhas|total|marcadas|mudados|desmarcadas|versao), TESTE_PILHA: e GEO:<objectName>:.
PEDIDO_SENHA = "Senha do gerente"


def despejo(t, prefixo):
    return [tx[len(prefixo):] for _, _, tx in t if tx.startswith(prefixo)]


def modelo_do_assistente(t):
    """{'pagina', 'linhas', 'total'} da linha MODELO: do assistente, ou None (o assistente não está em cima)."""
    v = despejo(t, "MODELO:")
    if not v:
        return None
    pagina, _, resto = v[-1].partition(":")
    n = (resto.split("|") + ["0", "0"])[:2]
    try:
        return {"pagina": pagina, "linhas": int(n[0]), "total": int(n[1])}
    except ValueError:
        return None


def pagina(t):
    m = modelo_do_assistente(t)
    return m["pagina"] if m else None


def pilha(t):
    v = despejo(t, "TESTE_PILHA:")
    return int(v[-1]) if v and v[-1].isdigit() else -1


def tem_obj(t, nome):
    return bool(despejo(t, f"GEO:{nome}:"))


def clicar_obj(rr, nome):
    """Clica no centro do item com esse objectName (as linhas GEO: trazem o centro nas duas primeiras colunas)."""
    # O "Guardado às" move a barra e o programa descarta o clique até o vão parar (N6).
    for x, y, tx in rr.textos_para_clicar():
        if tx.startswith(f"GEO:{nome}:"):
            Tela(rr).clicar_ponto(int(x), int(y))
            time.sleep(1.0)
            return True
    return False


def esperar_pagina(rr, esperada, segundos=15):
    """Espera o assistente mostrar a página (e sair do "Separando os itens…"); devolve os textos da última leitura."""
    fim = time.monotonic() + segundos
    while True:
        t = rr.textos()
        if pagina(t) == esperada and not achar(t, "Separando os itens"):
            return t
        if time.monotonic() > fim:
            return t
        time.sleep(0.5)


# A dica da busca de "Devolver": a da janela larga e a da estreita (PDF de 19/12).
DICAS_DE_DEVOLVER = ("Buscar por número, cliente ou peça", "Venda, cliente ou peça")


def dica_de_devolver(t):
    return [a for a in achar(t, DICAS_DE_DEVOLVER[0]) or achar(t, DICAS_DE_DEVOLVER[1])
            if simples(a[2]).startswith(tuple(map(simples, DICAS_DE_DEVOLVER)))]


def peca_atras(t):
    """Peças abriu uma ficha de peça (o que nenhum caso deste grupo pode fazer). Só o "Código interno": o
    "Nome da peça" também é o título da coluna de Peças novas no assistente (T038, t038j: o P2, o P3, o P6 e o P7
    reprovavam com o assistente certo)."""
    return bool(igual(t, "Código interno"))


def pilulas_antigas(t):
    """As pílulas da janela antiga (Trazer cadastros / Pendências de identificação (N)), que a D22 tirou."""
    return [tx for _, _, tx in so_textos(t) if tx == "Trazer cadastros" or tx.startswith("Pendências de identificação (")]


def casos_pendencias(modelo, fotos):
    """T058, migrado na T038 da 016: o assistente de pendências aberto pela faixa de Peças (1920 x 1080)."""
    rr = u.Rustinho(modelo, "TelaPecas", {}, fotos, "pendencias")
    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(1920, 1080)
        rr.entrar("Ana")
        rr.abrir_assistente_de_pecas()
        t = esperar_pagina(rr, "triagem")
        rr.foto("-0")
        m = modelo_do_assistente(t)
        no_assistente = pilha(t)
        conferir("P1", "a faixa de Peças abre o assistente na triagem, com as 2 pendências, sem abrir peça",
                 m is not None and m["pagina"] == "triagem" and m["total"] == 2 and tem_obj(t, "cartaoNovas")
                 and not peca_atras(t) and not achar(t, PEDIDO_SENHA),
                 f"modelo {m}, cartaoNovas {tem_obj(t, 'cartaoNovas')}, peça atrás {peca_atras(t)}")
        # P2: a janela com as pílulas acabou (D22). O que o caso protegia (trocar de vista não mexe em Peças nem
        # empilha telas) passa a valer para as páginas do assistente: triagem ⇄ Peças novas, 4 vezes.
        sem_pilulas = not pilulas_antigas(t) and not igual(t, "Importar cadastros por XML")
        problemas = []
        for volta in range(4):
            if not clicar_obj(rr, "botaoRevisarNovas"):
                problemas.append(f"volta {volta}: sem o botaoRevisarNovas")
                break
            t = esperar_pagina(rr, "novas", 6)
            if pagina(t) != "novas" or pilha(t) != no_assistente or peca_atras(t) or pilulas_antigas(t):
                problemas.append(f"volta {volta}, novas: página {pagina(t)}, pilha {pilha(t)}, peça atrás {peca_atras(t)}")
            rr.clicar_seta_de_cima()
            t = esperar_pagina(rr, "triagem", 6)
            if pagina(t) != "triagem" or pilha(t) != no_assistente or peca_atras(t) or pilulas_antigas(t):
                problemas.append(f"volta {volta}, triagem: página {pagina(t)}, pilha {pilha(t)}, peça atrás {peca_atras(t)}")
        rr.foto("-1-alternou")
        conferir("P2", "sem as pílulas antigas; alternar 4 vezes triagem ⇄ Peças novas muda só a página; Peças intacta",
                 sem_pilulas and not problemas and no_assistente > 0,
                 f"pílulas {pilulas_antigas(t)}; " + "; ".join(problemas[:4]))
        clicar_obj(rr, "botaoRevisarNovas")
        t = esperar_pagina(rr, "novas", 6)
        rr.foto("-2-novas")
        m = modelo_do_assistente(t)
        conferir("P3", "Peças novas lista os 2 itens de uma vez, sem Abrir pendência, Escolher peça existente "
                       "nem Todas as pendências",
                 m is not None and m["pagina"] == "novas" and m["linhas"] == 2
                 and tem_obj(t, "nomeLinha0") and tem_obj(t, "nomeLinha1")
                 and not igual(t, "Abrir pendência") and not igual(t, "Escolher peça existente")
                 and not igual(t, "Todas as pendências") and not peca_atras(t),
                 f"modelo {m}, Abrir {igual(t, 'Abrir pendência')[:1]}, Escolher {igual(t, 'Escolher peça existente')[:1]}, "
                 f"Todas {igual(t, 'Todas as pendências')[:1]}")
        rr.clicar_seta_de_cima()
        t = esperar_pagina(rr, "triagem", 6)
        rr.foto("-3-seta")
        conferir("P4", "a seta volta de Peças novas para a triagem, com o assistente aberto e Peças intacta",
                 pagina(t) == "triagem" and pilha(t) == no_assistente and not peca_atras(t),
                 f"página {pagina(t)}, pilha {pilha(t)} (era {no_assistente}), peça atrás {peca_atras(t)}")
        # P6: o Esc na janelinha de cima (Qual é a peça?) fecha só ela. No assistente ela abre pelo "Já existe:
        # escolher a peça" de uma linha de Peças novas ("Não é peça nova?").
        clicar_obj(rr, "botaoRevisarNovas")
        esperar_pagina(rr, "novas", 6)
        clicar_obj(rr, "nomeLinha0")
        # T157: o botão fica na própria linha, que abre com o cursor no nome.
        time.sleep(1.0)
        clicar_obj(rr, "jaExisteLinha0")
        time.sleep(0.5)
        t = rr.textos()
        abriu_escolher = bool(achar(t, "Qual é a peça?"))
        xdo("key", "Escape")
        time.sleep(1.2)
        t = rr.textos()
        rr.foto("-3b-esc-de-cima")
        conferir("P6", "com outra janelinha por cima (Qual é a peça?), o Esc fecha só ela; o assistente fica em Peças novas",
                 abriu_escolher and not achar(t, "Qual é a peça?") and pagina(t) == "novas"
                 and pilha(t) == no_assistente and not peca_atras(t),
                 f"abriu a de cima {abriu_escolher}, de cima ainda aberta {bool(achar(t, 'Qual é a peça?'))}, "
                 f"página {pagina(t)}, pilha {pilha(t)}")
        xdo("key", "Escape")
        t = esperar_pagina(rr, "triagem", 6)
        volta_esc = pagina(t) == "triagem" and pilha(t) == no_assistente
        xdo("key", "Escape")
        time.sleep(1.5)
        t = rr.textos()
        rr.foto("-4-esc")
        conferir("P5", "o Esc faz o mesmo que a seta: volta à triagem e, na triagem, fecha o assistente; Peças intacta",
                 volta_esc and pagina(t) is None and pilha(t) == no_assistente - 1 and not peca_atras(t)
                 and achar(t, "Buscar peça por código, descrição"),
                 f"voltou à triagem {volta_esc}, página depois {pagina(t)}, pilha {pilha(t)} (era {no_assistente}), "
                 f"peça atrás {peca_atras(t)}")
    finally:
        rr.fechar()


def caso_senha_por_cima(modelo, fotos):
    """P7 (T054-R1 da revisão), migrado na T038 da 016: a troca para "Trazer cadastros" não existe mais (D22). Como
    caixa, o assistente abre sem senha (só o descarte é do gerente: p.exigir("pendencia_xml") no lote); o descarte
    pede a senha do gerente por cima do assistente, e o Esc fecha só a senha: o assistente continua em Peças novas,
    com as 2 linhas (nada gravado; a conferência no banco é a T-05 de telas_pendencias_xml_016.py)."""
    rr = u.Rustinho(modelo, "TelaPecas", {}, fotos, "pendencias_caixa")
    try:
        esperar_janela()
        time.sleep(0.5)
        rr.redimensionar(1920, 1080)
        rr.entrar("Bia")
        rr.abrir_assistente_de_pecas()
        t = esperar_pagina(rr, "triagem")
        abriu_sem_senha = pagina(t) == "triagem" and not achar(t, PEDIDO_SENHA) \
            and not achar(t, "Importar cadastros: autorize o acesso")
        clicar_obj(rr, "botaoRevisarNovas")
        t = esperar_pagina(rr, "novas", 6)
        no_assistente = pilha(t)
        clicar_obj(rr, "nomeLinha0")
        time.sleep(1.0)
        clicar_obj(rr, "descartarLinha0")
        t = rr.esperar_vao(lambda tx: base.pilula_com(tx, "Guardado às") is not None, 8)
        aviso = bool(achar(t, "Para descartar 1 item, um gerente precisa confirmar."))
        clicar_obj(rr, "botaoCadastrar")
        t = rr.esperar_vao(lambda tx: achar(tx, PEDIDO_SENHA) and not base.janelinha_no_vao(tx))
        senha = bool(achar(t, PEDIDO_SENHA)) and not base.janelinha_no_vao(t)
        rr.foto("-0-senha")
        xdo("key", "Escape")
        time.sleep(1.2)
        t = rr.textos()
        rr.foto("-1-esc")
        m = modelo_do_assistente(t)
        conferir("P7", "como caixa, o assistente abre sem senha; o descarte pede a senha do gerente por cima; o Esc "
                       "fecha só ela e o assistente fica em Peças novas, com as 2 linhas",
                 abriu_sem_senha and aviso and senha and not achar(t, PEDIDO_SENHA)
                 and m is not None and m["pagina"] == "novas" and m["linhas"] == 2 and pilha(t) == no_assistente
                 and not pilulas_antigas(t) and not peca_atras(t),
                 f"abriu sem senha {abriu_sem_senha}, aviso do descarte {aviso}, senha abriu {senha}, "
                 f"senha ainda aberta {bool(achar(t, PEDIDO_SENHA))}, modelo {m}, pilha {pilha(t)} (era {no_assistente})")
    finally:
        rr.fechar()


def main():
    for p in ("Xvfb", "xdotool", "import", "cargo"):
        if not shutil.which(p):
            sys.exit(f"Falta o programa {p}")
    fotos = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix="rustinho-fotos-t054-")
    os.makedirs(fotos, exist_ok=True)
    modelo = tempfile.mkdtemp(prefix="rustinho-dados-t054-")
    # T038 da 005 (B-4 da R16): a saída do Xvfb vai para um arquivo nas fotos (antes, descartada): nas CIs, o programa
    # não conectou à tela virtual no meio da unidade ("could not connect to display"), e sem isto não dá para saber se o
    # Xvfb morreu ou recusou.
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1920x1080x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    casos = os.environ.get("RUSTINHO_CASOS", "CTOFP")
    try:
        if xvfb.poll() is not None:
            sys.exit(f"Xvfb não abriu na tela {TELA}")
        montar_loja(modelo)
        if "C" in casos:
            casos_compras(fotos, 1280, 760, True)
            for w, h in TAMANHOS_MENORES:
                casos_compras(fotos, w, h, False)
        else:
            if "1" in casos:
                casos_compras(fotos, 1280, 760, True)
            meio = len(TAMANHOS_MENORES) // 2
            if "2" in casos:
                for w, h in TAMANHOS_MENORES[:meio]:
                    casos_compras(fotos, w, h, False)
            if "3" in casos:
                for w, h in TAMANHOS_MENORES[meio:]:
                    casos_compras(fotos, w, h, False)
        if "T" in casos:
            casos_trocas(modelo, fotos, 1920, 1080, True)
            for w, h in ((1280, 760),) + TAMANHOS_MENORES:
                casos_trocas(modelo, fotos, w, h, False)
        if "O" in casos:
            casos_ordens(modelo, fotos, 1920, 1080, True)
            for w, h in ((1280, 760),) + TAMANHOS_MENORES:
                casos_ordens(modelo, fotos, w, h, False)
        if "P" in casos:
            modelo_pecas = tempfile.mkdtemp(prefix="rustinho-dados-t058-")
            montar_loja_pecas(modelo_pecas)
            casos_pendencias(modelo_pecas, fotos)
            caso_senha_por_cima(modelo_pecas, fotos)
        if "F" in casos:
            for secao in ("pagar", "cheques"):
                casos_financeiro(modelo, fotos, secao, 1920, 1080, True)
                for w, h in ((1280, 760),) + TAMANHOS_MENORES:
                    casos_financeiro(modelo, fotos, secao, w, h, False)
    finally:
        xvfb.terminate()
    errados = [r for r in resultados if not r[1] and r[0] not in ESPERADAS]
    esperadas = [r for r in resultados if not r[1] and r[0] in ESPERADAS]
    passaram = [r for r in resultados if r[1] and r[0] in ESPERADAS]
    for r in passaram:
        print(f"✘ a falha esperada {r[0]} passou: tirar de ESPERADAS")
    print(f"\ncertos {len(resultados) - len(errados) - len(esperadas)}, errados {len(errados)}, "
          f"falhas esperadas {len(esperadas)} (de {len(resultados)})")
    sys.exit(1 if errados or passaram else 0)


if __name__ == "__main__":
    main()
