#!/usr/bin/env python3
"""0.9.20, abismo (etapa 1): a tela partida mostra a tela inteira, sem cobrir, repetir nem perder pedaço.

Abre o Rustinho de verdade (veja _abismo_piloto.py; não precisa de Xvfb) nas escalas de 100%, 125% e 150% e, em cada
tela, tira fotos: fechado, com o abismo aberto e, ainda aberto, sem o que fica na frente (a tela como ela está por dentro,
com o abismo no fim). Confere, ponto a ponto:
  T1  as três partes do que se vê são os três pedaços do que está por dentro, cada um uma vez e no lugar certo;
  T2  acima do corte, abrir o abismo não muda nada no Início (nas outras telas, o que se mede pela altura se ajeita);
  T3  o abismo é preto de ponta a ponta;
  T4  fechar devolve exatamente a tela de antes;
  T5  com o movimento reduzido, o abismo abre de uma vez e a imagem é a mesma;
  T6  sem a opção de teste (o Rustinho da loja), o abismo não existe: nada é criado, nenhum evento passa por ele, o atalho
      não faz nada e cada tela é, ponto a ponto e texto a texto, a mesma de antes de abrir.
O T1 é repetido depois de rolar a lista da tela com o abismo aberto, quando só um pedaço dela é redesenhado.
Por processador, nenhum ponto pode mudar, nem nas letras. Com placa de vídeo, fora dos textos nenhuma diferença acima de 2
níveis (o arredondamento da transparência); nos textos, a suavização das letras pode mudar: o roteiro mede quanto (se
passar de 16 níveis, reprova), e a nitidez se confere a olho.

E prova que pega o erro: com a parte de baixo tirada 7 pontos fora do lugar, o T1 tem de reprovar.

    python3 app/testes/telas_abismo_tiras.py [pasta das fotos]
    RUSTINHO_ABISMO_ESCALAS=1,1.25   só estas escalas
"""
import json
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _abismo_piloto as piloto  # noqa: E402

try:
    from PIL import Image, ImageChops, ImageDraw
except ImportError:
    print("INCONCLUSIVO: falta o Pillow (python3-pil)")
    sys.exit(2)

ESCALAS = [float(v) for v in os.environ.get("RUSTINHO_ABISMO_ESCALAS", "1,1.25,1.5").split(",")]
TOLERANCIA = 0 if piloto.DESENHO == "processador" else 2
TELAS = [
    ("Início", None, None),
    ("Vender", "TelaVender", "listaDoCarrinho"),
    ("Peças", "TelaPecas", "listaDePecas"),
    ("Compras", "TelaCompras", "listaDeCompras"),
    ("Configurações", "TelaConfiguracoes", None),
]
# Onde há letra, por dentro: [x, y, largura, altura] de cada texto e campo à vista.
TEXTOS = """(() => {
    const achados = []
    const andar = i => {
        if (!i || !i.visible || i.opacity === 0) return
        if (i.font !== undefined && i.contentWidth !== undefined) {
            const q = i.mapToItem(null, 0, 0)
            achados.push([q.x, q.y, Math.max(i.width, i.contentWidth), Math.max(i.height, i.contentHeight)])
        }
        for (const f of i.children) andar(f)
    }
    andar(partida.item.raiz)
    return achados
})()"""


def recorte(imagem, y0, y1):
    return imagem.crop((0, y0, imagem.width, y1))


def compara(a, b, textos, d, desce):
    """(pontos diferentes fora dos textos, dentro deles, maior diferença dentro). `desce`: o topo do pedaço, por dentro."""
    difs = [f.point(lambda v: 255 if v > TOLERANCIA else 0) for f in ImageChops.difference(a, b).split()]
    fora = ImageChops.lighter(ImageChops.lighter(difs[0], difs[1]), difs[2])
    total = fora.histogram()[255]
    mascara = ImageDraw.Draw(fora)
    for x, y, w, h in textos:
        mascara.rectangle((x * d - 3, y * d - desce - 3, (x + w) * d + 3, (y + h) * d - desce + 3), fill=0)
    fica = fora.histogram()[255]
    # Nos textos, a letra pode cair no ponto vizinho, em cima ou embaixo: o que sobra depois disso é letra trocada.
    sobra = None
    for anda in (0, -1, 1):
        dif = ImageChops.difference(a, ImageChops.offset(b, 0, anda))
        maior = dif.split()
        maior = ImageChops.lighter(ImageChops.lighter(maior[0], maior[1]), maior[2])
        sobra = maior if sobra is None else ImageChops.darker(sobra, maior)
    return fica, total - fica, sobra.crop((0, 1, sobra.width, max(2, sobra.height - 1))).getextrema()[1], fora.getbbox()


def estavel(p, arquivo):
    """A foto da tela parada: duas seguidas iguais.

    Por processador, quando a janela termina no meio de um ponto da tela (861 a 125% são 1076,25), o Qt não pinta a última
    linha nem a última coluna da imagem, com ou sem abismo. Elas ficam fora da conta.
    """
    w, h, d = p.js("[janela.width, janela.height, pilha.Screen.devicePixelRatio]")
    falta = [int(piloto.DESENHO == "processador" and v * d - round(v * d) > 0.001) for v in (w, h)]

    def tirar():
        foto = Image.open(p.foto(arquivo)).convert("RGB")
        return foto.crop((0, 0, foto.width - falta[0], foto.height - falta[1]))
    antes = tirar()
    for _ in range(40):
        agora = tirar()
        if ImageChops.difference(antes, agora).getbbox() is None:
            return agora
        antes = agora
    raise RuntimeError("a tela não parou de mudar: " + arquivo)


def partes(p, foto_vista, foto_dentro, medidas, d):
    vao, corte, altura = medidas
    c, h, a = round(corte * d), round(vao * d), foto_vista.height
    textos = p.js(TEXTOS) if TOLERANCIA else []
    # O topo do abismo por dentro; numa escala fracionada, a janela pode não ter um número inteiro de pontos.
    topo = round((altura - vao) * d)
    fim = min(a, topo + h) - topo
    return [("a parte de cima", compara(recorte(foto_vista, 0, c), recorte(foto_dentro, 0, c), textos, d, 0)),
            ("o abismo", compara(recorte(foto_vista, c, c + fim), recorte(foto_dentro, topo, topo + fim), [], d, topo)),
            ("a parte de baixo", compara(recorte(foto_vista, c + h, a), recorte(foto_dentro, c, a - h), textos, d, c))]


def conferir(placar, p, nome, base, medidas, d):
    """T1 e T3 na tela como está agora. Devolve a foto dela."""
    aberta = estavel(p, base + "-visto.png")
    p.js(f"{piloto.FRENTE}.visible = false")
    dentro = estavel(p, base + "-por-dentro.png")
    p.js(f"{piloto.FRENTE}.visible = true")
    for parte, (fora, nos_textos, maior, onde) in partes(p, aberta, dentro, medidas, d):
        placar.ok(f"{nome}: T1 {parte} é a tela de dentro", fora == 0, f"{fora} pontos fora dos textos em {onde}")
        if nos_textos:
            placar.ok(f"{nome}: T1 as letras de {parte.removeprefix('a ')} são as mesmas", maior <= 16, f"{maior} níveis")
            print(f"MEDIDA {nome}, {parte}: {nos_textos} pontos de letra com suavização diferente; até {maior} níveis, "
                  "descontado o ponto vizinho", flush=True)
    vao, corte, _ = medidas
    preto = recorte(aberta, round(corte * d), round(corte * d) + round(vao * d)).getextrema()
    placar.ok(f"{nome}: T3 o abismo é preto de ponta a ponta", all(v == (0, 0) for v in preto), str(preto))
    placar.ok(f"{nome}: T1 a imagem volta igual quando a frente volta",
              iguais(aberta, estavel(p, base + "-visto-de-novo.png")))
    return aberta


def iguais(a, b):
    """Por processador, ponto a ponto. Com placa, a beirada de uma letra ou de um cartão pode sair até 16 níveis (de 255)
    mais clara ou mais escura depois de a lista andar, o que não se vê: medido até 10."""
    return max(m for _, m in ImageChops.difference(a, b).getextrema()) <= (0 if piloto.DESENHO == "processador" else 16)


def so_arredondou(a, b):
    """Por processador, o Qt soma os dois degradês do fundo de outro jeito quando desenha só uma faixa: uns pontos soltos
    saem um nível (de 255) diferentes, o que não se vê. Medido: até 814 pontos, 0,04% da tela. Um véu, mesmo de um nível só,
    muda a tela toda e passa longe disso."""
    d = ImageChops.difference(a, b).split()
    conta = ImageChops.lighter(ImageChops.lighter(d[0], d[1]), d[2]).histogram()
    return piloto.DESENHO == "processador" and sum(conta[2:]) == 0 and conta[1] <= a.width * a.height * 0.001


def base_das_fotos(fotos, nome):
    return os.path.join(fotos, nome.replace(" ", "_").replace("%", ""))


def posicoes(p):
    """Rolagem, foco e barras, sem modificar o estado da tela."""
    return p.js("""(() => {
        const v = []
        const andar = i => {
            if (!i.visible) return
            if (i.contentY !== undefined || (i.position !== undefined && i.active !== undefined) || i.activeFocus) {
                const q = i.mapToItem(null, 0, 0)
                v.push([i.objectName, q.x, q.y, i.width, i.height, i.contentY, i.position, i.opacity, i.activeFocus])
            }
            for (const f of i.children) andar(f)
        }
        andar(pilha.currentItem)
        return v
    })()""")


def fechada_agora(placar, p, base):
    # Num canto vazio: o realce de quem está embaixo do ponteiro mudaria de uma foto para a outra.
    p.pedir("mouse", t="move", x=2, y=2)
    if piloto.DESENHO != "processador":
        return estavel(p, base + "-fechado.png")
    # A barra ainda pode estar no intervalo entre aparecer e começar a sumir.
    time.sleep(0.9)
    nome = os.path.basename(base)
    antes = posicoes(p), textos_da_tela(p)
    crua = estavel(p, base + "-original.png")

    def redesenhar(sufixo):
        # TelaRemontada exige um quadro inteiro. O Qt arredonda a composição do fundo
        # de outro jeito ao desenhar só uma faixa. Pedir o mesmo quadro de referência
        # com o vão fechado. Depois de abrir e ao voltar, só observar o que foi entregue.
        p.pedir("medir")
        p.js("janela.background.children[0].update()")
        time.sleep(0.12)
        if not p.pedir("medido").get("v"):
            raise piloto.Inconclusivo("não chegou o quadro de referência de " + nome)
        return estavel(p, base + sufixo)

    inicial = redesenhar("-fechado.png")
    repetida = redesenhar("-controle.png")
    delta = ImageChops.difference(crua, inicial).getextrema()
    placar.ok(f"{nome}: só arredondamento no redesenho fechado", max(m for _, m in delta) <= 1, str(delta))
    placar.ok(f"{nome}: dois redesenhos completos idênticos", iguais(inicial, repetida))
    placar.ok(f"{nome}: foco, rolagem, barras e textos preservados", antes == (posicoes(p), textos_da_tela(p)))
    return inicial


def abrir(p, nome, tela):
    if tela:
        p.abrir_tela(tela)
    if nome == "Vender":
        p.encher_venda()
    elif nome == "Compras":
        p.encher_compras()


def textos_da_tela(p):
    """Os textos e os lugares deles, menos as linhas do próprio abismo, que só existem com a opção de teste. A folha do vão
    só sai da conta fechada: sem altura e embaixo da janela, onde não cobre nada nem recebe toque."""
    fechada = "GEO:folhaDoVao:0,{0},{1},0".format(*p.js("[Math.round(janela.height), Math.round(janela.width)]"))
    return [t for t in p.textos() if "abismo" not in t[2].lower() and t[2] != fechada]


def volta_opaca(placar, p, base, d):
    """O último quadro da rolagem precisa devolver a cor inteira, inclusive depois de 94 ms em 95."""
    lista = piloto.achar("listaDoCarrinho")
    ret = p.js(f"(() => {{ const a = {lista}, q = a.mapToItem(null, 0, 0); return [q.x,q.y,q.x+a.width,q.y+a.height] }})()")
    densidade = p.js("pilha.Screen.devicePixelRatio")
    trecho = tuple(round(x * densidade) for x in ret)

    def quadro(js):
        p.pedir("medir")
        p.js(f"(() => {{ const a = {lista}, m = movimento; {js}; janela.background.children[0].update() }})()")
        # medido encerra a leitura. Se faltou o quadro, pedir só o desenho
        # pendente, sem avançar de novo a animação nem repetir a comparação.
        for espera in (0.16, 0.32, 0.64, 1.28):
            time.sleep(espera)
            if p.pedir("medido").get("v"):
                return
            if espera < 1.28:
                p.pedir("medir", js="janela.background.children[0].update()")
        raise piloto.Inconclusivo("a rolagem não entregou o quadro de controle")

    def pegar(nome):
        return estavel(p, base + "-" + nome + ".png").crop(trecho)

    quadro("a.opacity = 0.15")
    quadro("a.opacity = 1")
    referencia = pegar("referencia")
    for fase in ("listaFadeIn", "fadeIn"):
        for ultimo in (20, 19, 18):
            quadro("""m.area=a; m.inicioY=a.contentY; m.destinoY=a.contentY; m.ultimoYEscrito=a.contentY;
                      m.primeiroQuadro=false; m.duracaoMs=95; m.decorridoMs=0; m.faseDecorridoMs=0; a.opacity=0.15""")
            for dt in (75, ultimo, 16):
                quadro(f"m.estado='{fase}'; m._passo({dt}); m.estado=''")
            afinal = pegar(fase + str(75+ultimo))
            delta = ImageChops.difference(referencia, afinal)
            placar.ok(f"{d:.0%} Vender: {fase} depois de {75+ultimo} ms volta à cor original",
                      p.js(f"{lista}.opacity") == 1 and iguais(referencia, afinal),
                      f"diferença em {delta.getbbox()}, até {delta.getextrema()}")


def desligado(placar, b, escala, fotos):
    """T6: o mesmo caminho em dois programas abertos juntos, um com a opção de teste (e o abismo fechado) e outro com a reserva
    (--sem-abismo). Nos dois, os avisos saem no cartão do alto, e nada abre o vão por conta própria."""
    com = b.abrir(f"fechado-{escala}", escala=escala)
    p = b.abrir(f"desligado-{escala}", escala=escala, abismo=None, argumentos=("--sem-abismo",))
    com.entrar()
    p.entrar()
    for nome, tela, _ in TELAS:
        abrir(com, nome, tela)
        abrir(p, nome, tela)
        if nome == "Vender":
            # Os dois guardam a venda, um depois do outro: se o minuto virou no meio, a hora escrita é outra. Vale a do
            # primeiro nos dois, porque o relógio não é o que se compara.
            horas = [q.ate(lambda: re.fullmatch(r"Guardado às \d\d:\d\d", q.js("pilha.currentItem.rascunhoStatus") or ""))
                     for q in (com, p)]
            placar.ok(f"{escala:.0%} {nome}: T6 a venda ficou guardada nos dois", all(horas))
            p.js(f"pilha.currentItem.rascunhoStatus = {json.dumps(horas[0].string)}")
        # Ctrl+Shift+F9, o atalho que abre o abismo de teste.
        p.pedir("tecla", v=0x01000038, m=0x06000000)
        nome = f"{escala:.0%} {nome}"
        foto, textos = fechada_agora(placar, com, base_das_fotos(fotos, nome + " com a opção")), textos_da_tela(com)
        agora = fechada_agora(placar, p, base_das_fotos(fotos, nome + " desligado"))
        placar.ok(f"{nome}: T6 foco, barras e rolagens coincidem", posicoes(com) == posicoes(p))
        placar.ok(f"{nome}: T6 desligado, a imagem é a mesma", iguais(foto, agora),
                  f"diferença em {ImageChops.difference(foto, agora).getbbox()}")
        novos = textos_da_tela(p)
        placar.ok(f"{nome}: T6 desligado, os textos e os lugares são os mesmos", len(novos) > 10 and novos == textos,
                  str([(a, b) for a, b in zip(textos, novos) if a != b][:3]))
        if tela == "TelaVender" and piloto.DESENHO == "processador":
            volta_opaca(placar, com, base_das_fotos(fotos, nome + " rolagem"), escala)
    achado = p.js("""(() => {
        const nomes = []
        const andar = i => { if (/abismo|folhaDoVao/i.test(i.objectName)) nomes.push(i.objectName); for (const f of i.children) andar(f) }
        let raiz = janela.contentItem
        while (raiz.parent) raiz = raiz.parent
        andar(raiz)
        return [partida.active, partida.item === null, janela.footer === null, janela.abismoDeTesteAberto, nomes.join()]
    })()""")
    # avisosSemAbismo é o lugar da reserva: a caixa onde o Início mostra os avisos quando o vão não existe.
    placar.ok(f"{escala:.0%}: T6 desligado, nada do abismo existe", achado == [False, True, True, False, "avisosSemAbismo"],
              str(achado))
    com.fechar()
    p.fechar()


def caso(placar, p, nome, fotos, d, lista=None):
    base = base_das_fotos(fotos, nome)
    fechada = fechada_agora(placar, p, base)
    antes = p.js("[dialogo.x, dialogo.y, dialogo.width, dialogo.height]")
    medidas = p.abismo(True)
    vao, corte, altura = medidas
    placar.ok(f"{nome}: o corte e a altura do abismo caem num ponto inteiro da tela",
              abs(corte * d - round(corte * d)) < 1e-6 and abs(vao * d - round(vao * d)) < 1e-6, str(medidas))
    aberta = conferir(placar, p, nome, base, medidas, d)
    if lista == "listaDoCarrinho" and piloto.DESENHO != "processador":
        unica = p.js(f"""(() => {{
            const lista = {piloto.achar(lista)}
            const linhas = Array.from(lista.contentItem.children).filter(i => i.visible && i.indice !== undefined)
            return linhas.length > 0 && linhas.every(i => i.layer.enabled && !i.layer.smooth)
        }})()""")
        placar.ok(f"{nome}: T8 cada linha usa a mesma imagem nos dois lados do corte", unica)
    if nome.endswith("Início"):
        c = round(corte * d)
        fora, _, maior, onde = compara(recorte(aberta, 0, c), recorte(fechada, 0, c), p.js(TEXTOS), d, 0)
        placar.ok(f"{nome}: T2 acima do corte nada se mexe",
                  fora == 0 or so_arredondou(recorte(aberta, 0, c), recorte(fechada, 0, c)), f"{fora} pontos em {onde}, até {maior}")
    if lista:
        # Só um pedaço da tela muda, com o abismo aberto.
        p.js(f"{piloto.achar(lista)}.contentY += 37")
        rolada = conferir(placar, p, nome + " rolada", base + "-rolada", medidas, d)
        placar.ok(f"{nome}: a lista rolou mesmo", not iguais(aberta, rolada))
        p.js(f"{piloto.achar(lista)}.contentY -= 37")
    p.abismo(False)
    depois = estavel(p, base + "-fechado-de-novo.png")
    if nome.endswith("Janelinha"):
        # A janelinha da reserva é centrada pelo Qt, que a deixa até 10 pontos fora do meio depois de o vão fechar (medido nas
        # três escalas). Na loja isso não acontece: com o abismo, a janelinha mora nele; sem ele, não há vão que a mova. Aqui
        # se confere todo o resto da tela: o lugar dela, com a sombra e essa folga, sai das duas fotos.
        x, y, w, h = p.js("[dialogo.x, dialogo.y, dialogo.width, dialogo.height]")
        lugar = tuple(round(v * d) for v in (x - 80, y - 90, x + w + 80, y + h + 90))
        placar.ok(f"{nome}: T4 a janelinha continua do mesmo tamanho e perto do meio",
                  [w, h] == antes[2:] and abs(y - antes[1]) <= 12 and x == antes[0], f"{antes} e {[x, y, w, h]}")
        for foto in (fechada, depois):
            foto.paste((0, 0, 0), lugar)
    placar.ok(f"{nome}: T4 fechar devolve a tela de antes", iguais(fechada, depois) or so_arredondou(fechada, depois),
              f"diferença em {ImageChops.difference(fechada, depois).getbbox()}, "
              f"até {ImageChops.difference(fechada, depois).getextrema()}")
    return aberta


def textura_do_vao(placar, p, escala):
    """No fechamento, medir mudanças de altura do vão e da textura que o mostra."""
    p.abismo(True)
    medidor = "Array.from(partida.item.raiz.children).find(i => i.objectName === 'medidorDoVao')"
    p.js(f"""(() => {{
        const localizar = i => {{
            if (i.sourceItem && i.sourceItem.objectName === 'abismo') return i
            for (const filho of i.children) {{
                const t = localizar(filho)
                if (t) return t
            }}
        }}
        const t = localizar({piloto.FRENTE}.item)
        if (!t) throw Error('Não encontrou a textura do abismo')
        const m = Qt.createQmlObject('import QtQuick; Item {{ visible: false; objectName: "medidorDoVao"; property int passos: 0; property var tamanhos: [] }}', partida.item.raiz)
        m.tamanhos = [t.textureSize.height]
        partida.item.vaoChanged.connect(function() {{ if (partida.item.vao > 0) m.passos++ }})
        t.textureSizeChanged.connect(function() {{
            if (partida.item.vao > 0 && !m.tamanhos.includes(t.textureSize.height))
                m.tamanhos = m.tamanhos.concat([t.textureSize.height])
        }})
        return true
    }})()""")
    p.abismo(False)
    passos, tamanhos = p.js(f"[{medidor}.passos, {medidor}.tamanhos]")
    placar.ok(f"{escala:.0%} T7 o vão fecha sem redimensionar a textura a cada quadro",
              passos >= 2 and len(tamanhos) == 1 and tamanhos[0] > 0, f"{passos} passos, alturas {tamanhos}")


def reabrir_tiras(placar, p, escala):
    """Ao fechar, soltar as imagens sem destruir as quatro tiras que serão usadas de novo."""
    p.abismo(True)
    p.js(f"{piloto.FRENTE}.item.objectName = 'tirasDaPrimeiraAbertura'")
    p.abismo(False)
    soltas = p.js(f"""(() => {{
        const raiz = {piloto.FRENTE}.item
        let n = 0
        function visitar(i) {{
            if (i.sourceItem !== undefined && (i.sourceItem !== null || ++n > 4)) return false
            return Array.from(i.children).every(visitar)
        }}
        return !!raiz && !raiz.visible && visitar(raiz) && n === 4
    }})()""")
    p.abismo(True)
    mesmas = p.js(f"{piloto.FRENTE}.item.objectName === 'tirasDaPrimeiraAbertura'")
    placar.ok(f"{escala:.0%} T9 ao fechar solta as imagens e ao abrir reaproveita as tiras",
              soltas and mesmas, f"soltas {soltas}, mesmas {mesmas}")
    p.abismo(False)


def assentada(p, segundos=10):
    """Espera a janelinha parar de crescer: altura e lugar iguais por meio segundo."""
    ultima, desde = None, time.monotonic()
    fim = desde + segundos
    while time.monotonic() < fim:
        agora = p.js("[dialogo.height, dialogo.y, dialogo.contentItem.implicitHeight]")
        if agora != ultima:
            ultima, desde = agora, time.monotonic()
        elif time.monotonic() - desde > 0.5:
            return True
        time.sleep(0.05)
    return False


def main():
    fotos = sys.argv[1] if len(sys.argv) > 1 and not sys.argv[1].startswith("-") else None
    placar = piloto.Placar()
    with piloto.Bancada() as b:
        fotos = fotos or os.path.join(b.pasta, "fotos")
        os.makedirs(fotos, exist_ok=True)
        for escala in ESCALAS:
            p = b.abrir(f"tiras-{escala}", escala=escala)
            d = p.js("partida.item.densidade")
            placar.ok(f"{escala:.0%}: a escala pedida é a da janela",
                      abs(d - escala) < 1e-6 or piloto.PLATAFORMA != "offscreen", str(d))
            p.entrar()
            for nome, tela, lista in TELAS:
                abrir(p, nome, tela)
                aberta = caso(placar, p, f"{escala:.0%} {nome}", fotos, d, lista)
            p.js('Tema.modoMovimento = "ligado"')
            reduzida = caso(placar, p, f"{escala:.0%} {nome} sem movimento", fotos, d)
            placar.ok(f"{escala:.0%} {nome}: T5 com o movimento reduzido a imagem é a mesma", iguais(aberta, reduzida))
            p.js('Tema.modoMovimento = "desligado"')
            p.js('janela.confirmar("Título de prova", "Texto de prova da janelinha.", "Confirmar", () => {}, "perigo")')
            p.ate(lambda: p.js("dialogo.opened"))
            # Aqui a janelinha está na reserva, no meio da janela, e o abismo é o de teste: as duas coisas juntas só existem
            # neste roteiro. Quando o meio cai entre dois pontos da tela, o Qt a repõe um ponto acima ou abaixo a cada abertura
            # do vão. Uns pontos a mais por dentro dela põem o meio num ponto inteiro nesta escala, e a comparação segue exata.
            # A altura só vale depois de o texto se arrumar: logo ao abrir ela ainda mede menos (108 em vez de 202).
            assentada(p)
            sobra = f"(x => Math.abs(x / 2 * {d} - Math.round(x / 2 * {d})))(janela.height - dialogo.height"
            p.js(f"dialogo.topPadding += Array.from(Array(16).keys()).find(k => {sobra} - k) < 0.01) || 0")
            assentada(p)
            placar.ok(f"{escala:.0%} Janelinha: ela começa num ponto inteiro da tela", p.js(f"{sobra}) < 0.01"),
                      str(p.js("[janela.height, dialogo.height, dialogo.topPadding]")))
            caso(placar, p, f"{escala:.0%} Janelinha", fotos, d)
            if piloto.DESENHO != "processador":
                textura_do_vao(placar, p, escala)
                reabrir_tiras(placar, p, escala)
            p.fechar()
            desligado(placar, b, escala, fotos)
        # A prova de que o T1 pega o erro: a parte de baixo mostrada 7 pontos fora do lugar.
        p = b.abrir("sabotagem", abismo="96,0.4")
        p.entrar()
        medidas = p.abismo(True)
        p.js(f"""(() => {{
            const frente = {piloto.FRENTE}.item
            for (const i of frente.children) {{
                if (i.vao !== undefined) i.vao -= 7
                else if (i.de !== undefined && i.sourceItem?.objectName !== "abismo") i.de += 7
            }}
            return true
        }})()""")
        aberta = estavel(p, os.path.join(fotos, "sabotagem-visto.png"))
        p.js(f"{piloto.FRENTE}.visible = false")
        dentro = estavel(p, os.path.join(fotos, "sabotagem-por-dentro.png"))
        fora = dict(partes(p, aberta, dentro, medidas, 1.0))["a parte de baixo"][0]
        placar.ok("Sabotagem: com a parte de baixo fora do lugar, o T1 reprova", fora > 1000, f"só {fora} pontos")
        p.fechar()
        p = b.abrir("sabotagem-alto")
        p.entrar()
        antes = fechada_agora(placar, p, os.path.join(fotos, "sabotagem-alto"))
        p.js("pilha.currentItem.y += 7")
        p.abismo(True)
        alterada = estavel(p, os.path.join(fotos, "alto-deslocado.png"))
        c = round(p.js("partida.item.corteAgora * partida.item.densidade"))
        fora = compara(recorte(antes, 0, c), recorte(alterada, 0, c), p.js(TEXTOS), 1.0, 0)[0]
        placar.ok("Sabotagem: o T2 reprova o deslocamento do alto", fora > 1000, str(fora))
        p.abismo(False)
        depois = estavel(p, os.path.join(fotos, "alto-fechado.png"))
        placar.ok("Sabotagem: o T4 reprova o deslocamento que ficou",
                  not iguais(antes, depois) and not so_arredondou(antes, depois))
        veu = antes.point(lambda v: v + 1 if v < 255 else v - 1)
        placar.ok("Sabotagem: o T4 reprova um véu de um nível só", not iguais(antes, veu) and not so_arredondou(antes, veu))
    return placar.fim()


if __name__ == "__main__":
    try:
        sys.exit(main())
    except piloto.Inconclusivo as motivo:
        print("INCONCLUSIVO:", motivo)
        sys.exit(2)
