#!/usr/bin/env python3
"""016 item 3 (T010): a lista vai até a borda de baixo, e a margem fica só depois do último item (R3.1 a R3.7).

Pedido do dono (09/12/2026, com a captura de Peças): "A barra inútil no rodapé continua e você disse que tinha tirado."

Medidas (matriz_testes.md, D21), nas 29 telas do R3.1:
  T-30  medir o quadro até o limite útil, descontar a curva e conferir o encaixe das listas curtas.
  T-31  chegar ao fim pela roda e medir a margem depois da última linha no recorte da própria lista.
  T-32  as laterais e o topo da lista iguais à referência gravada no código de antes do conserto (±1 px). No caso F, o
        botão mais baixo do pé termina pelo menos Tema.margem − 1 antes da borda;
  T-33  nos Clientes, a seta para baixo leva a seleção ao último cliente (pelo janela.rolarAteIndice): o último fica
        inteiro, ou seja, a FolgaDoFim começa na borda de baixo da lista ou acima dela. O registro MOV:
        (--medir-movimento) diz como rolou: sem o movimento reduzido, rolagem suave; com ele, só a direta;
  T-34  nos Clientes, uma busca sem resultado: o centro do bloco vazio (vazioDePessoas) = o centro da lista ±2 px;
  T-35  o T-30 e o T-31 com o movimento reduzido (cinza, 1366×768);
  T-36  no código: o footer do Contas e o do Comissões continuam com o conteúdo (a nota, o "Mostrar desativadas", os
        fechamentos e a referência footerItem.fechamentos), e a folga vem depois; Comprar, Vendidos e Parados usam
        no computador a folga como footer; a FolgaDoFim não tem cor própria (vale no amoled e no roxo).
Tamanhos: no cinza, 1920×1080, 1366×768, 1024×600 e 800×520. No amoled e no roxo, 1366×768.

Caso E. Estoque e Painel têm uma rolagem de página cada. Os registros ficam nas seções.
T-90 confere a linha da OS no resumo e na edição.

    RUSTINHO_TELA=:90 python3 app/testes/telas_rodape_listas.py [pasta das fotos] [--gravar-referencia]
    RUSTINHO_RODAPE_TELAS=Peças,Vender      (só algumas telas, pelo rótulo; os mutantes)
    RUSTINHO_RODAPE_GRUPO=1                 (1 a 12, três cenários por grupo, todas as rodadas)
    RUSTINHO_RODAPE_COMPUTADOR=1            (somente larguras a partir de 800, inclusive teclado e edição da OS)
    RUSTINHO_RODAPE_RAPIDO=1                (só o cinza em 1366×768)

Sem os filtros acima, a execução avulsa cobre as cinco rodadas e o teclado.
Na CI, as rodadas noturnas, Cerejeira e movimento reduzido têm entradas próprias.

Sempre pelo executor confinado (rede isolada), nunca junto de outra bateria de telas.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

os.environ.setdefault("RUSTINHO_TELA", ":90")
AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
import telas_navegacao_casos as nav  # noqa: E402
from telas_navegacao_casos import PROGRAMA, TELA, Placar, xdo  # noqa: E402
import telas_pendencias_xml_016 as pend  # noqa: E402
import tela_virtual  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
REFERENCIA = os.path.join(AQUI, "dados", "rodape_referencia_016.json")
GRAVAR = "--gravar-referencia" in sys.argv
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
MUITOS = 40
# D-T011-financeiro-topo. As referências já incluem o ajuste de 8 px de 800×520.
# Medidas anteriores à correção da margem dupla, provas 1237, 1242 e 1382 da 016.

TAMANHOS_CINZA = [(1920, 1080), (1366, 768), (1024, 600), (800, 520), (340, 480)]
TAMANHOS_OUTROS = [(1366, 768), (340, 480)]
# celular fora do escopo: dono, 30/12/2026
COMPUTADOR = os.environ.get("RUSTINHO_RODAPE_COMPUTADOR", "1") == "1"


def formatos(tamanhos):
    return [(w, h) for w, h in tamanhos if not COMPUTADOR or w >= 800]

# (rótulo, tela, propriedades, caso, listas com nome, pés com nome). As listas são as do R3.1 (contagem lida em
# prod13/beta_010); a medida do T-30 é na mais baixa delas que está à vista.
TELAS = [
    ("Peças", "TelaPecas", {}, "A", ["listaDePecas"], []),
    ("Clientes", "TelaPessoas", {}, "A", ["listaDePessoas"], []),
    ("Compras", "TelaCompras", {}, "A", ["listaDeCompras", "listaNaoImportadas"], []),
    ("Orçamentos", "TelaOrcamentos", {}, "A", ["listaDeOrcamentos"], []),
    ("Ordens", "TelaOrdens", {}, "A", ["listaDeOrdens"], []),
    ("Trocas", "TelaTrocas", {"secao": "devolver"}, "A", ["listaDeVendasDaTroca"], []),
    ("Trocas vales", "TelaTrocas", {"secao": "vales"}, "A", ["listaDeVales"], []),
    ("Trocas feitas", "TelaTrocas", {"secao": "feitas"}, "A", ["listaDeTrocasFeitas"], []),
    ("Usuários", "TelaUsuarios", {}, "A", ["listaDeUsuarios"], []),
    ("Etiquetas", "TelaEtiquetas", {}, "A+D", ["listaDeEtiquetas", "rolagemDaFolha"], []),
    ("Comprar", "TelaEstoque", {"secao": "comprar"}, "C", ["listaDoEstoque"], []),
    ("Encomendas", "TelaEstoque", {"secao": "encomendas"}, "A", ["listaDoEstoque"], []),
    ("Vendidos", "TelaEstoque", {"secao": "vendidos"}, "C", ["listaDoEstoque"], []),
    ("Parados", "TelaEstoque", {"secao": "parados"}, "C", ["listaDoEstoque"], []),
    ("Clientes do Painel", "TelaPainel", {"secao": "clientes"}, "A", ["listaDeClientesDoPainel"], []),
    ("Fornecedores do Painel", "TelaPainel", {"secao": "fornecedores"}, "A", ["listaDeFornecedoresDoPainel"], []),
    ("Financeiro", "TelaFinanceiro", {"secao": "pagar"}, "D", ["rolagemDoFinanceiro"], []),
    ("Pagar", "TelaFinanceiro", {"secao": "pagar"}, "A+D", ["listaAPagar"], []),
    ("Contas", "TelaFinanceiro", {"secao": "contas"}, "B", ["listaDeContas", "listaDoExtrato"], []),
    ("Cheques", "TelaFinanceiro", {"secao": "cheques"}, "A", ["listaDeCheques"], []),
    ("Fluxo", "TelaFinanceiro", {"secao": "fluxo"}, "A", ["listaDoRealizado", "listaDoPrevisto"], []),
    ("Comissões", "TelaFinanceiro", {"secao": "comissoes"}, "B", ["listaDeComissoes"], []),
    ("DRE", "TelaPainel", {"secao": "dre"}, "D", ["rolagemDaDre"], []),
    ("Receber", "TelaReceber", {}, "B", ["listaDeParcelas", "listaDeClientes", "rolagemDaTelaReceber"], []),
    ("Vender", "TelaVender", {}, "F", ["listaDoCarrinho", "listaDeResultados"],
     ["peDaVenda", "peDaVendaEstreita", "peDaVendaPreso"]),
    # Devolução tem um quadro curto e ações abaixo dele.
    # 11/12 (mut12a): sem venda, a tela avisava "Venda não encontrada." e voltava; a medida pegava o aviso por cima
    # (topo 200 contra 132 em 340×480). "VENDA" vira o id de uma venda concluída da loja de teste.
    ("Devolução", "TelaDevolucao", {"vendaId": "VENDA"}, "A+D", ["listaDaDevolucao", "rolagemDoComo"], []),
    ("OS", "TelaOrdem", {"parte": "pecas"}, "F", ["listaDeItensDaOs"], ["peDaOs"]),
    # Revisão 16 (T011): as rolagens de página que ficaram sem a folga do fim. A coluna do carro e do cliente da OS
    # (o container perdeu a margem de baixo) e o Resumo e os Indicadores do Painel (idem, com `+ 24` fixo).
    ("OS carro", "TelaOrdem", {}, "D", ["rolagemDoCarro"], []),
    ("Resumo do Painel", "TelaPainel", {"secao": "resumo"}, "D", ["rolagemDoResumo"], []),
    ("Peças e vendedores", "TelaPainel", {"secao": "pecas"}, "D", ["rolagemDosIndicadores"], []),
    ("Pagamentos do Painel", "TelaPainel", {"secao": "pagamentos"}, "D", ["rolagemDosPagamentos"], []),
    # 11/12 (mut12a: M-70.24 e M-70d1 sobreviveram): abertas vazias, a lista de parcelas e o pé do carrinho não
    # apareciam. Com o Zé (que tem conta) e com um orçamento carregado no carrinho.
    ("Receber com conta", "TelaReceber", {"clienteInicial": "ZE"}, "B",
     ["listaDeParcelas", "listaDeClientes", "rolagemDaTelaReceber"], []),
    ("Vender com carrinho", "TelaVender", {"orcamentoId": "ORCAMENTO"}, "F", ["listaDoCarrinho", "listaDeResultados"],
     ["peDaVenda", "peDaVendaEstreita", "peDaVendaPreso"]),
    # 11/12 (mut12a: M-70.27 sobreviveu): a OS nova abre sem itens. A loja de teste ganhou uma OS com MUITOS serviços.
    ("OS com itens", "TelaOrdem", {"osId": "OS", "parte": "pecas"}, "F", ["listaDeItensDaOs"], ["peDaOs"]),
    # Tela 29, o assistente (T038, D-T038-rodape): o R3.1 diz "caso A", mas a triagem é uma página que rola inteira
    # (caso D) e a tabela das peças novas tem a barra presa embaixo (caso F, pé barraNovas). A lista do "Ver o que foi
    # feito" (listaLotes, caso A) só aparece depois de cadastrar, e a loja de teste não tem lote: fica de fora da medida.
    ("Pendências", "TelaPendenciasXml", {}, "D", ["rolagemTriagem"], []),
    ("Pendências novas", "TelaPendenciasXml", {}, "F", ["listaNovas"], ["barraNovas"]),
]
# As telas que abrem na loja com as pendências de XML (uma loja à parte, para não mudar as outras telas).
TELAS_DA_LOJA_PENDENCIAS = {"TelaPendenciasXml"}
# O botão a clicar depois de entrar, antes de medir (a tela abre sempre na triagem).
CLIQUE_ANTES = {"Pendências novas": "botaoRevisarNovas"}
PENDENCIAS = 40
# Revisão 16 (T011): cartões fixos ao lado da lista que não são o pé do caso F: terminam pelo menos Tema.margem antes
# da borda, como nas laterais (o container perdeu a margem de baixo; o cartão tem de guardar a dele).
CARTOES_COM_MARGEM = {"Usuários": ["peDaFicha"]}
CASO_E = ["TelaEstoque", "TelaPainel"]
# 11/12 (mut12c: M-70.24 e M-70d1 sobreviveram de novo, com a tela já cheia).
#  - A lista de parcelas não é a mais baixa da tela: a dos clientes vence, e nada media a das parcelas. A caixa
#    inteira dela, com a altura, é comparada à referência (T-32): a margem de baixo de volta encolhe a lista.
# O total da Venda cabe em 1280×540. Forçar também a versão presa, em 1280×480.
LISTAS_TRAVADAS = {"Receber com conta": ["listaDeParcelas"]}
TAMANHOS_EXTRA = {"Vender com carrinho": [(1280, 540), (1280, 480)]}
ROLAGEM_DO_PE = {"Vender com carrinho": "rolagemDoTotal"}


def margem(largura, altura):
    """O Tema.margem (app/base/Tema.qml): estreito ? 14 : 32."""
    baixo = altura < 560
    estreito = largura < 760 or (baixo and largura < 1100)
    return 14 if estreito else 32


def esperar(condicao, segundos=15):
    fim = time.time() + segundos
    while time.time() < fim:
        v = condicao()
        if v:
            return v
        time.sleep(0.3)
    return None


def geos(t, nome):
    return [tuple(int(v) for v in tx.rsplit(":", 1)[1].split(",")) for _, _, tx in t if tx.startswith(f"GEO:{nome}:")]


def rolagem(t, nome):
    """(contentY, contentHeight, altura, originY, no fim, itens) da linha ROLAGEM:nome (Main.qml)."""
    for _, _, tx in t:
        if tx.startswith(f"ROLAGEM:{nome}:"):
            return tuple(int(v) for v in tx.rsplit(":", 1)[1].split(","))
    return None


def redimensionar(r, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    xdo("mousemove", str(largura // 2), str(altura // 2))
    time.sleep(1.5)


def a_vista(caixa, largura, altura):
    x, y, w, h = caixa
    return w > 0 and h > 0 and x < largura and y < altura and x + w > 0 and y + h > 0


def lista_mais_baixa(t, nomes, largura, altura):
    """(nome, caixa) da lista com nome que está à vista e termina mais embaixo."""
    melhor = None
    for n in nomes:
        for c in geos(t, n):
            if a_vista(c, largura, altura) and (melhor is None or c[1] + c[3] > melhor[1][1] + melhor[1][3]):
                melhor = (n, c)
    return melhor


def rolar_ao_fim(r, nome, caixa, altura):
    """Use a roda na parte visível. Uma lista parada antes do fim reprova."""
    x, y, w, h = caixa
    topo, fundo = max(0, y), min(altura, y + h)
    if fundo <= topo:
        return None
    lateral = nome in ("rolagemDoResumo", "rolagemDaDre", "rolagemDasPecas", "rolagemDaTelaReceber")
    ponto = str(x + (4 if lateral else w // 2)), str((topo + fundo) // 2)
    anterior = None
    paradas = 0
    for _ in range(120):
        ro = rolagem(r.textos(), nome)
        if ro is None or ro[4] == 1:
            break
        paradas = paradas + 1 if anterior == ro else 0
        if paradas >= 4:
            break
        anterior = ro
        xdo("mousemove", *ponto)
        xdo("click", "--repeat", "5", "--delay", "40", "5")
    time.sleep(1.2)
    return rolagem(r.textos(), nome)


def medida(t, tipo, nome):
    prefixo = f"TESTE_{tipo}:{nome}:"
    return next((tuple(map(int, s[len(prefixo):].split(","))) for _, _, s in t if s.startswith(prefixo)), None)


def base(c):
    return c[1] + c[3]


def perto(a, b):
    return abs(a - b) <= 1


# No computador, em px. A prova não lê o valor dos bindings que está conferindo.
RAIO = 24
LINHA = 72
SEM_FOOTER = {"listaDeVendasDaTroca", "listaDeVales", "listaDeTrocasFeitas", "listaDaDevolucao"}
LOJA = {"listaDoEstoque", "listaAPagar", "listaDeContas", "listaDeCheques", "listaDeComissoes",
        "listaDoRealizado", "listaDoPrevisto", "listaDoExtrato"}


def conferir_quadro(t, nome, caixa, largura, altura, pe=None):
    """T-30. Devolve a razão da falha. A altura útil independe da altura efetivamente tomada pela lista."""
    x, y, w, h = caixa
    ro = rolagem(t, nome)
    if not ro or x < -1 or x + w > largura + 1 or base(caixa) > altura + 1 or not perto(h, ro[2]):
        return f"lista fora da janela ou sem rolagem {caixa}, {ro}"
    conteudo, n = ro[1], ro[5]
    quadro = medida(t, "QUADRO", nome)
    alvo = altura
    m = margem(largura, altura)
    if nome in LOJA:
        compacto = medida(t, "COMPACTO", nome)
        quadro = compacto or quadro
        if nome == "listaDoExtrato" and largura >= 800:
            # Em Contas, o extrato fica dentro da ficha com Tema.e5 de margem.
            contas = medida(t, "QUADRO", "listaDeContas")
            if not contas or not perto(base(contas), altura) or not perto(x + w + 20, largura - contas[0]):
                return f"quadro de contas até {altura} e extrato com margem de 20, obtidos {contas}, {quadro}"
            alvo -= 20
        if not quadro or not perto(base(quadro), alvo):
            return f"quadro da seção até {alvo}, obtido {quadro}"
        # A pagar vai até a borda. A margem está depois da última conta, medida em conferir_fim.
        alvo -= 0 if compacto or nome == "listaAPagar" else RAIO
    elif nome in ("listaDePessoas", "listaDeCompras", "listaDeOrcamentos"):
        orcamento = nome == "listaDeOrcamentos"
        externa = (8 if altura < 560 else 18) if orcamento else 12
        livre = altura - externa - RAIO - y
        if not orcamento and m == 32 and w >= 840 and conteudo > livre >= LINHA:
            livre = livre // LINHA * LINHA
        alvo = y + min(conteudo, livre)
        if not quadro or not perto(base(quadro), alvo + RAIO):
            return f"base do quadro {quadro} esperada em {alvo + RAIO}"
    elif nome in SEM_FOOTER:
        limite = altura - 16
        if nome == "listaDaDevolucao":
            acoes = geos(t, "acoesDaDevolucao")
            espaco = 12 if 560 <= altura < 820 else 16
            if not acoes or not quadro or not perto(acoes[-1][1], base(quadro) + espaco) or base(acoes[-1]) > limite + 1:
                return f"ações fora do quadro ou separadas por uma barra {acoes}, {quadro}"
            limite -= 2 * espaco + acoes[-1][3]
        alvo = min(limite - 12, y + conteudo) if n else limite - 12
        if not quadro or not perto(base(quadro), alvo + 12):
            return f"quadro {quadro} deveria terminar em {alvo + 12}"
    elif nome == "rolagemDoComo":
        alvo = altura - 16
    elif nome == "listaDeUsuarios":
        acao = geos(t, "permissoesDoGerente")
        nota = geos(t, "notaSegundoGerente")
        if not quadro or not acao or not perto(acao[-1][1], base(caixa) + 8):
            return f"ação de permissões fora da sequência {acao}, {quadro}"
        if nota and not perto(nota[-1][1], base(acao[-1]) + 8):
            return f"espaço antes da nota {nota}"
        ultima = (nota or acao)[-1]
        if not perto(base(quadro), base(ultima) + (16 if m == 14 else 26)):
            return f"folga interna do quadro {quadro}, último controle {ultima}"
        alvo = min(y + max(n * LINHA, conteudo), altura - m - (base(quadro) - base(caixa)))
    elif nome == "listaDeEtiquetas":
        vazio = geos(t, "vazioDeEtiquetas")
        resumo = geos(t, "resumoDeEtiquetas")
        if n or not vazio or not resumo or not perto(resumo[-1][1], base(caixa) + 12):
            return f"esperava a lista vazia seguida pelo resumo {vazio}, {resumo}"
        alvo = y + vazio[-1][3] + 20
    elif nome == "listaDeOrdens":
        fundos = geos(t, "quadroDasOrdens")
        if not fundos or not perto(base(fundos[-1]), min(altura, y + conteudo)):
            return f"quadro das ordens não acompanha as linhas {fundos}"
    elif nome == "listaDePecas":
        alvo = min(altura, y + conteudo)
        if not quadro or not perto(base(quadro), alvo) or h < LINHA:
            return f"quadro {quadro} ou altura insuficiente para a peça ({h})"
    elif nome in ("listaDeClientes", "listaDeParcelas"):
        fim = geos(t, "fimDeRolagemDaTelaReceber")
        if not fim or not quadro or not perto(base(quadro), fim[-1][1] - 16):
            return f"quadro da conta {quadro}, fim da página {fim}"
        if nome == "listaDeClientes":
            alvo = base(quadro) - 12
        else:
            pagamentos = geos(t, "pagamentosDaConta")
            if not pagamentos:
                return "faltou a fileira de pagamentos"
            alvo = pagamentos[-1][1] - (4 if altura < 648 else 8)
    elif nome == "listaDoCarrinho":
        passo = 4 if altura < 560 else 12
        limite = altura if m == 32 else pe[1] - (4 if altura < 560 else 12 if altura < 820 else 18)
        atalhos = geos(t, "salvarOrcamento")
        alvo = min(y + (conteudo if n else 360 - RAIO), limite - 2 * passo - 40 - 8)
        if not quadro or not perto(base(quadro), alvo) or not atalhos or not perto(atalhos[-1][1], alvo + passo):
            return f"carrinho até {alvo}, quadro {quadro}, atalhos {atalhos}"
    elif pe and pe[0] < x + w and pe[0] + pe[2] > x:
        alvo = pe[1] - 8
        if nome == "listaNovas" and (not quadro or not perto(base(quadro), pe[1])):
            return f"quadro das peças novas {quadro}, barra {pe}"
    if not perto(base(caixa), alvo):
        return f"base {base(caixa)}, esperada {alvo}, quadro {quadro}, conteúdo {conteudo}"
    return ""


def conferir_fim(t, nome, caixa, largura, altura):
    """T-31. Até numa lista curta, a margem tem de estar depois do último delegado."""
    ro = rolagem(t, nome)
    if not ro or not ro[4] or not perto(ro[0] - ro[3], max(0, ro[1] - ro[2])):
        return f"não chegou ao fim {ro}"
    x, y, w, h = caixa
    fundo = y + min(h, ro[1])
    if fundo > altura + 1:
        return f"fim fora da janela {fundo}"
    fim = geos(t, "fimDe" + nome[0].upper() + nome[1:])
    if nome in SEM_FOOTER:
        if fim:
            return f"folga duplicada {fim}"
        topo = fundo
    elif ro[5] < 0 and ro[1] <= h + 1:
        # Página sem rolagem. A geometria do contêiner já foi conferida por T-30.
        return ""
    else:
        m = 0 if nome in ("listaDeUsuarios", "listaDeEtiquetas") else margem(largura, altura)
        if nome == "listaNovas":
            m -= 8  # a beirada do quadro completa Tema.margem
        if not fim or not perto(fim[-1][1], fundo - m) or not perto(fim[-1][3], m):
            return f"folga {fim}, esperada em {fundo - m} com altura {m}"
        topo = fim[-1][1]
    if ro[5] > 0:
        linha = medida(t, "ULTIMA", nome)
        if not linha or min(linha[2:]) <= 0 or linha[0] < x - 1 or linha[0] + linha[2] > x + w + 1:
            return f"última linha ausente ou cortada nas laterais {linha}"
        com_texto = nome in ("listaDeContas", "listaDeComissoes", "listaDoRealizado",
                             "listaDeClientesDoPainel", "listaDeFornecedoresDoPainel", "listaDoEstoque", "listaNovas")
        if nome in ("listaDeClientesDoPainel", "listaDeFornecedoresDoPainel") and largura == 340:
            cartoes = geos(t, "numerosDoPainel")
            if not cartoes or base(cartoes[-1]) > y + 1:
                return f"cartões cobrem o fim da lista {cartoes}"
        if base(linha) > topo + 1 or (not com_texto and not perto(base(linha), topo)):
            return f"linha {linha} e folga em {topo}"
        if com_texto and base(linha) < topo - 1:
            recortados = {s[8:] for _, _, s in t if s.startswith("RECORTE:")}
            if not any(x <= cx <= x + w and max(y, base(linha), 0) < cy < topo
                       and f"{cx},{cy}" not in recortados and s.strip()
                       and not s.startswith(("GEO:", "RET:", "TOQUE:", "TITULO:", "TESTE_", "ROLAGEM:"))
                       for cx, cy, s in t):
                return f"barra vazia entre a última linha em {base(linha)} e a folga em {topo}"
        if not com_texto and linha[3] <= min(h, altura) and linha[1] < max(0, y) - 1:
            return f"última linha começa fora do recorte {linha}"
    return ""


def medir(placar, r, rotulo, caso, listas, pes, largura, altura, foto, referencia, chave, so_30_31=False):
    t = r.textos()
    m = margem(largura, altura)
    achada = lista_mais_baixa(t, listas, largura, altura)
    inicial = achada
    textos_iniciais = t
    tela_chave = chave.split("@", 1)[0]
    if tela_chave in ("Clientes do Painel", "Fornecedores do Painel"):
        # D-T011-pequena. Uma lista com altura zero escapava como "não se aplica".
        _, topo, _, tamanho = achada[1] if achada else (0, 0, 0, 0)
        visivel = min(altura, topo + tamanho) - max(0, topo)
        if not placar.ok(f"T-30 {rotulo}: cabe uma linha inteira de 64 px ({visivel} px à vista)",
                         visivel >= 64, foto):
            return
        if largura == 340 and altura == 480:
            # No redimensionamento a lista pode conservar a primeira pessoa
            # à vista. Conferir que o topo também ficou acessível pela roda.
            xdo("mousemove", str(largura // 2), str(topo + visivel // 2))
            xdo("click", "--repeat", "6", "--delay", "40", "4")
            def chegou_ao_topo():
                quadro = r.textos()
                ro = rolagem(quadro, achada[0])
                cartoes = geos(quadro, "numerosDoPainel")
                return (ro and ro[5] > 0 and ro[1] > ro[2] and abs(ro[0] - ro[3]) <= 1
                        and cartoes and abs(cartoes[0][1] - topo) <= 1)
            no_topo = esperar(chegou_ao_topo, 5)
            placar.ok(f"T-31 {rotulo}: a roda alcança o início dos cartões", no_topo, r.foto("-cartoes"))
            t = r.textos()
    pagina = None
    if tela_chave in ("Pagar", "Contas", "Cheques", "Comissões", "Fluxo"):
        pagina = "rolagemDoFinanceiro"
    elif "listaDoEstoque" in listas:
        pagina = "rolagemDoEstoque"
    elif "rolagemDaTelaReceber" in listas:
        pagina = "rolagemDaTelaReceber"
    elif "listaDeEtiquetas" in listas:
        pagina = "rolagemDasPecas"
    if pagina:
        ro = rolagem(t, pagina)
        area = geos(t, pagina)
        if not placar.ok(f"T-30 {rotulo}: página {pagina} até embaixo {area}",
                         ro and area and perto(base(area[-1]), altura), foto):
            return
        if ro[1] > ro[2] + 1 and not ro[4]:
            ro = rolar_ao_fim(r, pagina, (0, 0, m, altura), altura)
            t = r.textos()
            foto = r.foto(f"-{largura}x{altura}-pagina")
        if not placar.ok(f"T-31 {rotulo}: página alcança o fim {ro}", ro and ro[4], foto):
            return
        if pagina in ("rolagemDoFinanceiro", "rolagemDaTelaReceber") and ro[1] > ro[2] + 1:
            fim = geos(t, "fimDe" + pagina[0].upper() + pagina[1:])
            folga = 0 if tela_chave == "Receber" and m == 14 else m
            placar.ok(f"T-31 {rotulo}: folga da página {fim}, esperada em {altura - folga}",
                      fim and perto(fim[-1][1], altura - folga), foto)
        if pagina == "rolagemDasPecas":
            resumo = geos(t, "resumoDeEtiquetas")
            placar.ok(f"T-31 {rotulo}: o resumo inteiro fica acessível {resumo}",
                      resumo and resumo[-1][1] >= 0 and base(resumo[-1]) <= altura, foto)
        internas = [n for n in listas if n != pagina]
        if pagina == "rolagemDaTelaReceber":
            internas = ["listaDeParcelas" if tela_chave == "Receber com conta" else "listaDeClientes"]
        achada = lista_mais_baixa(t, internas, largura, altura)
    if not achada:
        placar.ok(f"T-30 {rotulo}: lista à vista (GEO de {'/'.join(listas)})", False, foto)
        return
    nome, (x, y, w, h) = achada
    # 11/12 (rod16a3): o `rotulo` daqui já vem com o tema e o tamanho ("Usuários cinza 1920×1080"); a tela é a da
    # chave, antes do "@". Pelo rótulo a busca nunca achava nada e o cartão não era medido.
    for cartao in CARTOES_COM_MARGEM.get(tela_chave, []):
        vistos = [c for c in geos(t, cartao) if a_vista(c, largura, altura)]
        if not vistos:
            placar.nao_se_aplica(f"T-30 {rotulo} ({cartao})", "o cartão não está à vista neste tamanho")
            continue
        cx, cy, cw, ch = vistos[-1]
        placar.ok(f"T-30 {rotulo}: o cartão {cartao} termina pelo menos Tema.margem antes da borda "
                  f"(fim {cy + ch}, limite {altura - m + 1})", cy + ch <= altura - m + 1, foto)
    pe = None
    for travada in LISTAS_TRAVADAS.get(tela_chave, []):
        vistas = [list(c) for c in geos(textos_iniciais, travada) if a_vista(c, largura, altura)]
        k = f"{chave}#{travada}"
        if GRAVAR:
            if vistas:
                referencia[k] = vistas[-1]
            continue
        ref = referencia.get(k)
        if ref is None and not vistas:
            placar.nao_se_aplica(f"T-32 {rotulo} ({travada})", "a lista não está à vista neste tamanho (nem antes)")
            continue
        agora = vistas[-1] if vistas else None
        placar.ok(f"T-32 {rotulo}: a caixa inteira de {travada} igual à referência ±1, com a altura "
                  f"(agora {agora}; referência {ref})",
                  ref is not None and agora is not None and all(abs(a - b) <= 1 for a, b in zip(agora, ref)), foto)
    if caso == "F":
        rp = ROLAGEM_DO_PE.get(tela_chave)
        ro_pe = rolagem(t, rp) if rp else None
        tem_de_rolar = rp and (largura, altura) == (1280, 480)
        if ro_pe and ro_pe[1] > ro_pe[2] + 2:
            caixa = [c for c in geos(t, rp) if a_vista(c, largura, altura)]
            ro_pe = rolar_ao_fim(r, rp, caixa[-1], altura) if caixa else None
            t = r.textos()
            foto = r.foto(f"-{chave.replace('@', '-')}-pe-fim")
            if not placar.ok(f"T-31 {rotulo}: a coluna do pé ({rp}) rolada ao fim", ro_pe and ro_pe[4] == 1, foto):
                return
        elif tem_de_rolar:
            placar.ok(f"T-31 {rotulo}: a coluna do pé ({rp}) tinha de rolar neste tamanho ({ro_pe})", False, foto)
            return
        for n in pes:
            for c in geos(t, n):
                if a_vista(c, largura, altura):
                    pe = (n, c)
        if not placar.ok(f"T-30 {rotulo}: o pé fixo está à vista (GEO de {'/'.join(pes)})", pe, foto):
            return
        pn, (px, py, pw, ph) = pe
        if pn == "peDaVenda":
            cartao = geos(t, "peDaVendaCartao")
            coluna = geos(t, "rolagemDoTotal")
            placar.ok(f"T-30 {rotulo}: cartão lateral inteiro, sombra de 9 px e coluna até a borda {cartao}, {coluna}",
                      cartao and coluna and perto(base(coluna[-1]), altura) and py >= coluna[-1][1]
                      and py + ph <= altura + 1 and perto(base(cartao[-1]), py + ph - 9)
                      and (px >= x + w or px + pw <= x)
                      and (largura < 800 or cartao[-1] == (px, py, pw, ph - 9)), foto)
        elif pn == "peDaOs" and tela_chave == "OS":
            placar.ok(f"T-30 {rotulo}: convite vazio seguido pelo pé inteiro", py >= 0 and py + ph <= altura + 1
                      and rolagem(t, nome)[5] == 0, foto)
        else:
            placar.ok(f"T-30 {rotulo}: base do pé {pn} em {py + ph}, janela {altura}",
                      py >= 0 and perto(py + ph, altura), foto)
        if largura >= 800 and pn == "peDaOs":
            totais = geos(t, "cartaoDosTotaisDaOs")
            placar.ok(f"T-30 {rotulo}: totais inteiros após a lista {totais}",
                      perto(y + h, py - 8) and totais and totais[-1][:3] == (px, py, pw)
                      and 0 < totais[-1][3] <= ph - 9 + 1, foto)
        if largura >= 800 and nome == "listaDoCarrinho":
            atalhos = geos(t, "salvarOrcamento")
            limite = py if px < x + w and px + pw > x else altura
            placar.ok(f"T-30 {rotulo}: F6 inteiro abaixo do carrinho", atalhos and base(atalhos[-1]) <= limite + 1, foto)
        if tem_de_rolar:
            placar.ok(f"T-31 {rotulo}: o total e Receber ficam presos", pn == "peDaVendaPreso", foto)
        if pn in ("peDaVenda", "peDaVendaPreso"):
            botao = geos(t, "receberNoTotal")
            placar.ok(f"T-32 {rotulo}: Receber inteiro no total {botao}",
                      botao and px <= botao[-1][0] and botao[-1][0] + botao[-1][2] <= px + pw + 1
                      and py <= botao[-1][1] and base(botao[-1]) <= min(py + ph, altura - m) + 1, foto)
        if not so_30_31:
            # T-32 (T2-13): o botão mais baixo do pé termina Tema.margem antes da borda. O centro dos textos de dentro
            # do pé mais a metade da altura de um botão (Tema.toque 40 no computador).
            # 11/12 (rod16b): sem os textos que um recorte esconde (RECORTE:x,y). A lista deixa itens prontos abaixo da
            # parte à vista, e eles caíam dentro do pé (o "Serviço de teste 038" em 733, com o pé de 660 a 768).
            escondidos = {tuple(tx.split(":", 1)[1].split(",")) for _, _, tx in t if tx.startswith("RECORTE:")}
            centros = [int(cy) for cx, cy, tx in t
                       if not tx.startswith(("GEO:", "TITULO:", "ROLAGEM:", "TESTE_", "RECORTE:"))
                       and (str(cx), str(cy)) not in escondidos
                       and px <= int(cx) <= px + pw and py <= int(cy) <= py + ph]
            if centros:
                fundo = max(centros) + 20
                placar.ok(f"T-32 {rotulo}: o botão mais baixo do pé termina pelo menos Tema.margem antes da borda "
                          f"(fim {fundo}, limite {altura - m + 1})", fundo <= altura - m + 1, foto)
            else:
                placar.nao_se_aplica(f"T-32 {rotulo}", "o pé não tem texto à vista")
    falha = conferir_quadro(t, nome, achada[1], largura, altura, pe[1] if pe else None)
    placar.ok(f"T-30 {rotulo}: área útil de {nome} {achada[1]} {falha}", not falha, foto)
    if not so_30_31:
        ref = referencia.get(chave)
        if not inicial and ref is not None:
            placar.ok(f"T-32 {rotulo}: a lista da referência inicial sumiu", False, foto)
        elif not inicial:
            placar.nao_se_aplica(f"T-32 {rotulo}", "a lista só aparece após a rolagem da página")
        elif GRAVAR:
            rn, (rx, ry, rw, _) = inicial
            referencia[chave] = [rn, rx, ry, rw]
        elif ref is None:
            placar.nao_se_aplica(f"T-32 {rotulo}", "sem referência gravada para este tamanho")
        else:
            rn, rx, ry, rw = ref
            # Na 024, a nota que não cabe ao lado ganhou uma linha de 20 px. Só contar essa
            # linha em Comprar se a nota realmente estiver embaixo do número, no mesmo cartão.
            if chave == "Comprar@1024x600":
                custos = [(int(x), int(y)) for x, y, s in textos_iniciais if s == "Custo estimado"]
                notas = [(int(x), int(y)) for x, y, s in textos_iniciais if s == "sem as encomendas"]
                abaixo = any(abs(x - nx) < 200 and ny > y + 32 for x, y in custos for nx, ny in notas)
                placar.ok(f"T-32 {rotulo}: nota do custo inteira abaixo do valor", abaixo, foto)
                if abaixo:
                    ry += 20
            # A referência compara a mesma lista: se outra venceu o "mais baixa" agora, mede a da referência.
            nome_r, (xr, yr, wr, _) = inicial
            if rn != nome_r:
                outra = [c for c in geos(textos_iniciais, rn) if a_vista(c, largura, altura)]
                if outra:
                    nome_r = rn
                    xr, yr, wr, _ = outra[-1]
            placar.ok(f"T-32 {rotulo}: as laterais e o topo da lista iguais aos de antes ±1 "
                      f"(agora {nome_r} {xr},{yr},{wr}; antes {rn} {rx},{ry},{rw})",
                      rn == nome_r and abs(xr - rx) <= 1 and abs(yr - ry) <= 1 and abs(wr - rw) <= 1, foto)
    # T-31: rolada até o fim.
    ro = rolagem(t, nome)
    if chave.startswith("Fluxo@") and not placar.ok(
            f"T-31 {rotulo}: dias distintos exigem rolar a lista interna ({ro})",
            ro and ro[5] >= 26 and ro[1] > ro[2] + 2, foto):
        return
    if ro and ro[1] > ro[2] + 1:
        rolar_ao_fim(r, nome, (x, y, w, h), altura)
        t = r.textos()
        foto = r.foto(f"-{chave.replace('@', '-')}-fim")
    atual = lista_mais_baixa(t, [nome], largura, altura)
    if not placar.ok(f"T-31 {rotulo}: a lista continua no mesmo recorte", atual and atual[1] == achada[1], foto):
        return
    falha = conferir_fim(t, nome, atual[1], largura, altura)
    placar.ok(f"T-31 {rotulo}: última linha e margem de {nome} {falha}", not falha, foto)


def montar_loja_pendencias(pasta):
    """A loja de teste com 40 pendências de XML sem vínculo, de 2 fornecedores (a triagem e a tabela das novas cheias),
    como o telas_pendencias_xml_016.py as monta: pelo núcleo, com os gatilhos."""
    nav.cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUITOS": str(MUITOS)}, "montar_loja_de_teste")
    sql = (pend.sql_fornecedor("forn-rodape", pend.DOC_FORN, pend.NOME_FORN)
           + pend.sql_fornecedor("forn-rodape-b", pend.DOC_OUTRO, pend.NOME_OUTRO))
    for i in range(PENDENCIAS):
        doc, nome = (pend.DOC_FORN, pend.NOME_FORN) if i % 2 == 0 else (pend.DOC_OUTRO, pend.NOME_OUTRO)
        sql += pend.sql_pendencia(f"rod{i:02d}", f"RD-{i:03d}", f"PECA DO RODAPE {i:03d}", doc=doc, nome=nome)
    nav.por_fora(pasta, sql)


def montar_loja_fluxo(pasta):
    # O mês anterior sempre tem pelo menos 26 dias completos. Com a página no fim
    # ainda é preciso rolar a lista, inclusive na janela de 1920 × 1080.
    nav.cargo_teste({"RUSTINHO_LOJA_TESTE": pasta}, "montar_loja_de_teste")
    nav.por_fora(pasta, """
        INSERT INTO conta_loja(id,nome,tipo,saldo_inicial,ativo,ordem,criado_em,atualizado_em)
        VALUES('fluxo-rodape','Conta de teste','banco',0,1,1,datetime('now'),datetime('now'));
        WITH RECURSIVE dias(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM dias WHERE i<25)
        INSERT INTO movimento_conta(id,conta_id,data,valor,tipo,descricao,usuario_id,criado_em,dispositivo)
        SELECT 'teste-'||i, 'fluxo-rodape', date('now','localtime','start of month','-1 month','+'||i||' days'),
               -1-i,'saida','Movimento de teste', (SELECT id FROM usuario WHERE nome='Ana'),
               datetime('now'), 'teste-rodape' FROM dias;
    """)


def gravar_config(pasta, tema, reduzido):
    sql = "DELETE FROM config WHERE chave IN ('tela_tema', 'tela_escura');"
    sql += f"INSERT INTO config (chave, valor) VALUES ('tela_tema', '{tema}');"
    nav.por_fora(pasta, sql)


def cenario(placar, fotos, pasta, entrada, tema, tamanhos, referencia, reduzido=False):
    rotulo, tela, props, caso, listas, pes = entrada
    # Os ids da loja de teste: as telas abertas com dados (a lista cheia e o pé que só aparece com ela).
    ids = {"VENDA": "SELECT id FROM venda WHERE situacao = 'concluida' ORDER BY rowid LIMIT 1",
           "ZE": "SELECT id FROM pessoa WHERE nome = 'Zé da Oficina'",
           # 11/12 (rod16a3): o orçamento é uma venda de tipo 'orcamento', não uma tabela à parte.
           "ORCAMENTO": "SELECT id FROM venda WHERE tipo = 'orcamento' ORDER BY rowid LIMIT 1",
           "OS": "SELECT id FROM ordem_servico WHERE defeito = 'Revisão de teste'"}
    props = {k: (nav.ler(pasta, ids[v])[0][0] if v in ids else v) for k, v in props.items()}
    sufixo = f"{tema}{'-reduzido' if reduzido else ''}"
    anterior = os.environ.get("RUSTINHO_ARGS_TESTE")
    if reduzido:
        os.environ["RUSTINHO_ARGS_TESTE"] = ((anterior or "") + " --movimento-reduzido-sistema").strip()
    try:
        r = placar.abrir(pasta, tela, props, fotos, f"rodape-{rotulo.replace(' ', '_')}-{sufixo}")
    finally:
        if anterior is None:
            os.environ.pop("RUSTINHO_ARGS_TESTE", None)
        else:
            os.environ["RUSTINHO_ARGS_TESTE"] = anterior
    try:
        r.entrar("Ana")
        if not placar.ok(f"{rotulo} ({sufixo}): abriu por cima do Início",
                         esperar(lambda: (r.pilha() or 0) >= 2, 20), r.foto("-0")):
            return
        if tela in TELAS_DA_LOJA_PENDENCIAS and not placar.ok(f"{rotulo} ({sufixo}): o assistente separou os itens",
                                                             pend.pronto(r), r.foto("-pronto")):
            return
        if rotulo == "Fluxo":
            if not placar.ok(f"T-31 {rotulo} ({sufixo}): abriu o mês de teste",
                             r.clicar("Mês passado") and esperar(lambda: (rolagem(r.textos(), listas[0]) or [0])[-1] >= 26),
                             r.foto("-mes")):
                return
        botao = CLIQUE_ANTES.get(rotulo)
        if botao:
            pend.clicar_obj(r, botao)
            if not placar.ok(f"{rotulo} ({sufixo}): abriu a página depois de {botao}",
                             esperar(lambda: geos(r.textos(), listas[0]), 10), r.foto("-pagina")):
                return
        def pronta():
            t = r.textos()
            return any(geos(t, n) for n in listas) and any(s == "TESTE_MOVIMENTO_ATIVO:0" for _, _, s in t)
        if not placar.ok(f"{rotulo}: seção pronta e sem aviso por cima",
                         esperar(pronta, 15) and r.dispensar_avisos() and esperar(pronta), r.foto("-secao")):
            return
        if reduzido:
            placar.ok(f"T-35 {rotulo}: o movimento reduzido está ligado",
                      any(tx == "TESTE_MOVIMENTO_REDUZIDO:1" for _, _, tx in r.textos()))
        # T-32 foi medido com o custo estimado à vista. O quarto cartão muda a altura da linha em 1024×600.
        if rotulo == "Comprar" and tema == "dely" and not reduzido:
            if r.tem_igual("Mostrar valores"):
                r.clicar("Mostrar valores")
            placar.ok("T-32 Comprar: custo estimado à vista como na referência",
                      esperar(lambda: r.tem_igual("Custo estimado")), r.foto("-custo"))
        extras = TAMANHOS_EXTRA.get(rotulo, []) if tema == "dely" and not reduzido else []
        for largura, altura in formatos(list(tamanhos) + extras):
            redimensionar(r, largura, altura)
            if tela == "TelaOrdem":
                descer_ordem(r, altura)
            chave = f"{rotulo}@{largura}x{altura}"
            foto = r.foto(f"-{largura}x{altura}")
            prefixo = "T-35 " if reduzido else ""
            medir(placar, r, f"{prefixo}{rotulo} {sufixo} {largura}×{altura}".strip(), caso, listas, pes, largura,
                  altura, foto, referencia, chave, so_30_31=(tema != "dely" or reduzido))
            if tela == "TelaDevolucao" and largura >= 800:
                if not r.clicar("Como devolver") or not esperar(lambda: geos(r.textos(), "rolagemDoComo"), 5):
                    placar.ok(f"T-30 {rotulo}: abrir Como devolver", False, foto)
                    return
                medir(placar, r, f"Como devolver {sufixo} {largura}×{altura}", "D", ["rolagemDoComo"], [],
                      largura, altura, r.foto(f"-como-{largura}x{altura}"), referencia,
                      f"Como devolver@{largura}x{altura}", so_30_31=(tema != "dely" or reduzido))
                if not r.clicar("Peças") or not esperar(lambda: geos(r.textos(), "listaDaDevolucao"), 5):
                    placar.ok(f"T-30 {rotulo}: voltar às peças", False, foto)
                    return
            if rotulo == "OS com itens" and not reduzido:
                medir_linha_da_os(placar, r, f"{rotulo} {sufixo} {largura}×{altura}", largura, altura)
        if tela == "TelaUsuarios":
            # A própria conta abre em leitura e o pé com Salvar só aparece na edição.
            for largura, altura in tamanhos:
                if largura < 800:
                    continue
                redimensionar(r, largura, altura)
                if not geos(r.textos(), "peDaFicha"):
                    r.clicar("Alterar nome")
                pe = esperar(lambda: geos(r.textos(), "peDaFicha"), 5)
                placar.ok(f"T-30 {rotulo} {sufixo} {largura}×{altura}: pé da edição inteiro com a margem",
                          pe and a_vista(pe[-1], largura, altura)
                          and sum(pe[-1][1::2]) <= altura - margem(largura, altura) + 1,
                          r.foto(f"-ficha-{largura}x{altura}"))
        if rotulo == "OS com itens" and not reduzido:
            # T-90 também na janela de 400 px, com 372 px úteis.
            if not COMPUTADOR:
                redimensionar(r, 400, 800)
                descer_ordem(r, 800)
                medir_linha_da_os(placar, r, f"{rotulo} {sufixo} 400×800", 400, 800)
            redimensionar(r, 1366, 768)
            if not placar.ok(f"T-90 {sufixo}: Alterar abre a edição da OS", r.clicar("Alterar")
                             and esperar(lambda: geos(r.textos(), "lixeiraDoItemDaOs")), r.foto("-alterar")):
                return
            for largura, altura in formatos(list(tamanhos) + [(400, 800)]):
                redimensionar(r, largura, altura)
                descer_ordem(r, altura)
                if largura >= 800:
                    # Ao mudar de largura duas meias linhas podem ocupar o recorte. Medir no fim também na edição.
                    itens = geos(r.textos(), "listaDeItensDaOs")
                    fim = itens and rolar_ao_fim(r, "listaDeItensDaOs", itens[-1], altura)
                    placar.ok(f"T-90 {rotulo} {sufixo} {largura}×{altura}: edição rolada ao fim", fim and fim[4] == 1)
                medir_linha_da_os(placar, r, f"{rotulo} edição {sufixo} {largura}×{altura}", largura, altura, True)
    finally:
        r.fechar()


def descer_ordem(r, altura):
    pagina = rolagem(r.textos(), "rolagemDaOrdem")
    if pagina and pagina[1] > pagina[2] + 1:
        rolar_ao_fim(r, "rolagemDaOrdem", (0, 0, 12, altura), altura)


def medir_linha_da_os(placar, r, rotulo, largura, altura, edicao=False):
    """T-90 (016): a linha do item da OS cabe na lista. Em 1024×600 ela pedia uns 600 px numa lista de 522: a descrição
    sumia, o valor saía cortado e a lixeira ficava fora. Mede a primeira linha inteira à vista: a descrição (ou a peça)
    com pelo menos 150 px, o total com pelo menos 80 px antes da lixeira, e a lixeira dentro da lista. No estreito a OS
    mostra uma parte de cada vez: toca em "Peças e serviços" e, no fim, volta ao "Carro e cliente"."""
    t = r.textos()
    trocou = False
    if not any(a_vista(c, largura, altura) for c in geos(t, "listaDeItensDaOs")):
        trocou = r.clicar("Peças e serviços")
        time.sleep(1.2)
        t = r.textos()
    try:
        foto = r.foto(f"-{largura}x{altura}-linha" + ("-edicao" if edicao else ""))
        vistas = [c for c in geos(t, "listaDeItensDaOs") if a_vista(c, largura, altura)]
        total_os = geos(t, "totalDaOrdem")
        placar.ok(f"T-90 {rotulo}: o total da ordem fica inteiro na janela ({total_os})",
                  total_os and all(x >= 0 and y >= 0 and w > 0 and h > 0 and x + w <= largura + 1
                                   and y + h <= altura + 1 for x, y, w, h in total_os), foto)
        if not placar.ok(f"T-90 {rotulo}: a lista de itens está à vista", vistas, foto):
            return
        lx, ly, lw, lh = vistas[-1]

        # Só vale uma linha completa no recorte comum à lista e à janela.
        def dentro(c, limites):
            x, y, w, h = c
            x1, y1, x2, y2 = limites
            return w > 0 and h > 0 and x >= x1 - 1 and y >= y1 - 1 and x + w <= x2 + 1 and y + h <= y2 + 1

        recorte = (max(lx, 0), max(ly, 0), min(lx + lw, largura), min(ly + lh, altura))
        linhas = [c for c in geos(t, "linhaDeItemDaOs") if dentro(c, recorte)]
        if not placar.ok(f"T-90 {rotulo}: há um item inteiro no recorte da lista {recorte}", linhas, foto):
            return
        x, y, w, h = min(linhas, key=lambda c: c[1])
        def campos(nome):
            return [c for c in geos(t, nome) if dentro(c, (x, y, x + w, y + h))]
        lixeiras = campos("lixeiraDoItemDaOs")
        totais = campos("totalDoItemDaOs")
        descricoes = campos("descricaoDoItemDaOs") + campos("pecaDoItemDaOs")
        modo = "edição" if edicao else "resumo"
        if not placar.ok(f"T-90 {rotulo}: {modo} com descrição, total e {int(edicao)} lixeira",
                         len(totais) == len(descricoes) == 1 and len(lixeiras) == int(edicao)
                         and (edicao or not geos(t, "lixeiraDoItemDaOs")), foto):
            return
        tot, desc = totais[0], descricoes[0]
        placar.ok(f"T-90 {rotulo}: descrição antes do total", desc[0] + desc[2] <= tot[0] + 1, foto)
        if edicao:
            lix = lixeiras[0]
            placar.ok(f"T-90 {rotulo}: lixeira dentro da lista e depois do total",
                      tot[0] + tot[2] <= lix[0] + 1 and lix[0] + lix[2] <= lx + lw + 1, foto)
        placar.ok(f"T-90 {rotulo}: o total cabe inteiro (largura {tot[2]} ≥ 80, fim {tot[0] + tot[2]}, "
                  f"lista {lx + lw})", tot[2] >= 80 and tot[0] + tot[2] <= lx + lw + 1, foto)
        placar.ok(f"T-90 {rotulo}: a descrição tem largura de uso (largura {desc[2]} ≥ 150, fim {desc[0] + desc[2]}, "
                  f"lista {lx + lw})", desc[2] >= 150 and desc[0] >= lx and desc[0] + desc[2] <= lx + lw + 1, foto)
    finally:
        if trocou:
            r.clicar("Carro e cliente")
            time.sleep(1.2)


def sem_comentarios(nome):
    texto = open(os.path.join(QML, nome + ".qml"), encoding="utf-8").read()
    return re.sub(r"//[^\n]*", "", texto)


def bloco(texto, inicio):
    """O trecho de `inicio` até a chave que fecha o primeiro bloco depois dele (vazio se não achar)."""
    i = texto.find(inicio)
    if i < 0 or "{" not in texto[i:]:
        return ""
    n = 0
    for j in range(texto.index("{", i), len(texto)):
        if texto[j] == "{":
            n += 1
        elif texto[j] == "}":
            n -= 1
            if n == 0:
                return texto[i:j + 1]
    return ""


def footers_com_conteudo(placar):
    """T-36 (R3.6), no código."""
    contas = bloco(sem_comentarios("SecaoContas"), "footer: ColumnLayout {")
    placar.ok("T-36 SecaoContas: o footer continua com a nota do Caixa geral e o \"Mostrar desativadas\", e a folga "
              "(fimDeListaDeContas) vem depois deles",
              "Caixa geral" in contas and "Mostrar desativadas" in contas and "fimDeListaDeContas" in contas
              and contas.rfind("FolgaDoFim") > contas.find("Mostrar desativadas"), contas[:80])
    texto = sem_comentarios("SecaoComissoes")
    comissoes = bloco(texto, "footer: ColumnLayout {")
    placar.ok("T-36 SecaoComissoes: o footer continua com os fechamentos (property alias fechamentos e a lista deles), a "
              "referência footerItem.fechamentos continua, e a folga (fimDeListaDeComissoes) vem depois",
              "property alias fechamentos: listaFechamentos" in comissoes and "id: listaFechamentos" in comissoes
              and "fimDeListaDeComissoes" in comissoes and "lista.footerItem.fechamentos" in texto
              and comissoes.rfind("FolgaDoFim") > comissoes.find("id: listaFechamentos"), comissoes[:80])
    for nome in ("SecaoComprar", "SecaoVendidos", "GiroDoEstoque", "SecaoParados"):
        texto = sem_comentarios(nome)
        folga = bloco(texto, "id: folgaDoFim")
        placar.ok(f"T-36 {nome}: no computador o footer é a folga (Tema.celular ? espacoDoRodape : folgaDoFim), e a "
                  "folga tem a FolgaDoFim (fimDeListaDoEstoque)",
                  re.search(r"footer:\s*Tema\.celular\s*\?\s*espacoDoRodape\s*:\s*folgaDoFim\b", texto)
                  and "FolgaDoFim" in folga and "fimDeListaDoEstoque" in folga, folga[:80])
    folga = sem_comentarios("FolgaDoFim")
    placar.ok("T-36 FolgaDoFim: só espaço, sem cor própria (Item, sem color nem Rectangle), igual em todos os temas",
              re.search(r"^Item\s*\{", folga, re.M) and "color" not in folga and "Rectangle" not in folga)


def estatico(placar):
    """Caso E. A rolagem do contêiner tem propósito e não duplica a lista da seção."""
    footers_com_conteudo(placar)
    for nome in CASO_E:
        sem = sem_comentarios(nome)
        proprias = re.findall(r"^\s*(ListView|ListaBase|ListaDoEstoque|Flickable|GridView|ScrollView)\s*\{", sem, re.M)
        pagina = bloco(sem, "Flickable {")
        ident, conteudo = ("pagina", "corpo.height + corpo.y") if nome == "TelaEstoque" else (
            "escolhaDatas", "campos.implicitHeight + Tema.margem")
        placar.ok(f"caso E: {nome} só rola {ident}, sem lista de registros própria",
                  proprias == ["Flickable"] and f"id: {ident}" in pagina and "ArrastoLista {" in pagina
                  and "boundsBehavior: Flickable.StopAtBounds" in pagina and f"contentHeight: {conteudo}" in pagina,
                  ", ".join(proprias))
    if os.path.exists(os.path.join(QML, "TelaPendenciasXml.qml")):
        placar.ok("tela 29 (TelaPendenciasXml): está na tabela TELAS deste roteiro",
                  any(e[1] == "TelaPendenciasXml" for e in TELAS))
    else:
        placar.nao_se_aplica("tela 29 (TelaPendenciasXml)", "a tela do assistente vem com o item 1 e ainda não existe")


SUAVES = {"inicio", "inicio_longa", "lista_inicio"}
DIRETAS = {"reduzido", "lista_reduzido"}


def fases_mov(caminho, desde):
    """As fases das linhas MOV: (Movimento.qml, com --medir-movimento) gravadas no registro a partir de `desde`."""
    with open(caminho, encoding="utf-8", errors="replace") as fh:
        fh.seek(desde)
        texto = fh.read()
    fases = []
    for m in re.finditer(r"MOV:(\{[^\n]*\})", texto):
        try:
            fases.append(json.loads(m.group(1)).get("fase"))
        except ValueError:
            pass
    return fases


def ultimo_inteiro(placar, r, rotulo, reduzido, largura, altura):
    """T-33: Up até o primeiro, Down até o último (cada troca chama o janela.rolarAteIndice), e o último inteiro."""
    t = r.textos()
    ro = rolagem(t, "listaDePessoas")
    foto = r.foto(f"-teclado-{largura}x{altura}")
    if not placar.ok(f"T-33 {rotulo}: a lista dos clientes está à vista (GEO e ROLAGEM de listaDePessoas)",
                     ro and [c for c in geos(t, "listaDePessoas") if a_vista(c, largura, altura)], foto):
        return
    if not placar.ok(f"T-33 {rotulo}: a busca tem clientes suficientes para rolar ({ro[5]} clientes)",
                     ro[5] > 1 and ro[1] > ro[2] + 2, foto):
        return
    n = ro[5]
    xdo("key", "--repeat", str(n + 3), "--delay", "30", "Up")
    time.sleep(2.0)
    # A base é o topo depois do Up: a lista pode já estar no fim (o tamanho anterior desceu até o último).
    ro_topo = rolagem(r.textos(), "listaDePessoas")
    if not placar.ok(f"T-33 {rotulo}: a seta para cima voltou ao primeiro cliente (contentY {ro[0]} → "
                     f"{ro_topo[0] if ro_topo else '?'})", ro_topo and ro_topo[0] <= 1, foto):
        return
    ro = ro_topo
    desde = os.path.getsize(r.saida)
    xdo("key", "--repeat", str(n + 3), "--delay", "80", "Down")
    time.sleep(3.0)  # a última rolagem suave termina
    t = r.textos()
    ro2 = rolagem(t, "listaDePessoas")
    lista = [c for c in geos(t, "listaDePessoas") if a_vista(c, largura, altura)]
    fim = geos(t, "fimDeListaDePessoas")
    foto = r.foto(f"-teclado-{largura}x{altura}-ultimo")
    if not placar.ok(f"T-33 {rotulo}: a seta para baixo rolou a lista (contentY {ro[0]} → "
                     f"{ro2[0] if ro2 else '?'}, {n} clientes) e a FolgaDoFim está no despejo",
                     ro2 and lista and fim and ro2[0] > ro[0] and ro2[5] == n, foto):
        return
    lx, ly, lw, lh = lista[-1]
    topo = fim[-1][1]
    placar.ok(f"T-33 {rotulo}: o último cliente fica inteiro (ele termina em {topo}, a lista em {ly + lh})",
              topo <= ly + lh + 1, foto)
    fases = fases_mov(r.saida, desde)
    if reduzido:
        placar.ok(f"T-33 T-35 {rotulo}: com o movimento reduzido a rolagem é direta (fases {sorted(set(fases))})",
                  set(fases) & DIRETAS and not set(fases) & SUAVES, foto)
    else:
        placar.ok(f"T-33 {rotulo}: sem o movimento reduzido a rolagem é suave (fases {sorted(set(fases))})",
                  set(fases) & SUAVES and not set(fases) & DIRETAS, foto)


def vazio_centrado(placar, r, rotulo, largura, altura):
    """T-34: com a busca sem resultado, o centro do bloco vazio = o centro da lista ±2."""
    t = r.textos()
    foto = r.foto(f"-vazio-{largura}x{altura}")
    lista = [c for c in geos(t, "areaVaziaDePessoas") if a_vista(c, largura, altura)]
    vazio = [c for c in geos(t, "conteudoVazioDePessoas") if c[2] > 0 and c[3] > 0]
    if not placar.ok(f"T-34 {rotulo}: o \"Nada encontrado\" aparece, com a lista e o bloco vazio no despejo",
                     any(tx == "Nada encontrado" for _, _, tx in t) and lista and vazio, foto):
        return
    if largura >= 800:
        busca = geos(t, "campoDeBusca")
        if not placar.ok(f"T-34 {rotulo}: busca à vista e quadro de resultados oculto",
                         busca and not geos(t, "listaDePessoas"), foto):
            return
        x, y, _, h = busca[-1]
        topo = y + h + (8 if 560 <= altura < 820 else 12)
        alvo = (x, topo, largura - 2 * x, altura - topo)
        placar.ok(f"T-34 {rotulo}: área vazia da busca à borda {lista[-1]}, esperada {alvo}",
                  all(perto(a, b) for a, b in zip(lista[-1], alvo)), foto)
        placar.ok(f"T-34 {rotulo}: a busca e a ação de cadastrar mantêm o termo digitado",
                  all(any(tx == frase for _, _, tx in t)
                      for frase in ("Ninguém combina com “zzqxw”.", "Cadastrar “zzqxw”")), foto)
    lx, ly, lw, lh = lista[-1]
    vx, vy, vw, vh = vazio[-1]
    dx = (vx + vw / 2) - (lx + lw / 2)
    dy = (vy + vh / 2) - (ly + max(lh, vh + 16) / 2)
    if vh + 16 > lh:
        ro = rolar_ao_fim(r, "areaVaziaDePessoas", lista[-1], altura)
        bloco = geos(r.textos(), "conteudoVazioDePessoas")
        placar.ok(f"T-34 {rotulo}: o bloco alto rola inteiro até a ação",
                  ro and ro[4] and bloco and perto(base(bloco[-1]), ly + lh - 8), r.foto("-vazio-fim"))
    placar.ok(f"T-34 {rotulo}: o centro do vazio = o centro da lista ±2 (diferença {dx:+.0f}, {dy:+.0f}; lista "
              f"{lx},{ly},{lw},{lh}; vazio {vx},{vy},{vw},{vh})", abs(dx) <= 2 and abs(dy) <= 2, foto)


def teclado_e_vazio(placar, fotos, pasta):
    """T-33 e T-34 nos Clientes (TelaPessoas, caso A), no cinza, em 1366×768, sem e com o movimento
    reduzido (o T-34 só sem ele: não depende do movimento)."""
    gravar_config(pasta, "dely", False)
    # A busca vazia de resultados da T-34 fica gravada ao sair. Deixar
    # essa etapa por último para exercitar as setas nos dois modos.
    for reduzido in (True, False):
        sufixo = "dely" + ("-reduzido" if reduzido else "")
        anterior = os.environ.get("RUSTINHO_ARGS_TESTE")
        extra = ["--medir-movimento"] + (["--movimento-reduzido-sistema"] if reduzido else [])
        os.environ["RUSTINHO_ARGS_TESTE"] = " ".join((anterior or "").split() + extra)
        try:
            r = placar.abrir(pasta, "TelaPessoas", {}, fotos, f"rodape-Clientes-teclado-{sufixo}")
        finally:
            if anterior is None:
                os.environ.pop("RUSTINHO_ARGS_TESTE", None)
            else:
                os.environ["RUSTINHO_ARGS_TESTE"] = anterior
        try:
            r.entrar("Ana")
            if not placar.ok(f"Clientes T-33 ({sufixo}): abriu por cima do Início",
                             esperar(lambda: (r.pilha() or 0) >= 2, 20), r.foto("-0")):
                continue
            if reduzido:
                placar.ok(f"T-33 T-35 Clientes ({sufixo}): o movimento reduzido está ligado",
                          any(tx == "TESTE_MOVIMENTO_REDUZIDO:1" for _, _, tx in r.textos()))
            for largura, altura in formatos(TAMANHOS_OUTROS):
                redimensionar(r, largura, altura)
                ultimo_inteiro(placar, r, f"Clientes {sufixo} {largura}×{altura}", reduzido, largura, altura)
            if reduzido:
                continue
            xdo("type", "--delay", "70", "zzqxw")
            esperar(lambda: any(tx == "Nada encontrado" for _, _, tx in r.textos()), 10)
            for largura, altura in formatos(TAMANHOS_OUTROS):
                redimensionar(r, largura, altura)
                vazio_centrado(placar, r, f"Clientes {sufixo} {largura}×{altura}", largura, altura)
        finally:
            r.fechar()


RODADAS = [
    ("dely", TAMANHOS_CINZA, False),
    ("dely_noite", TAMANHOS_OUTROS, False),
    ("cerejeira", TAMANHOS_OUTROS, False),
    ("cerejeira_noite", TAMANHOS_OUTROS, False),
    ("dely", TAMANHOS_OUTROS, True),
]


def selecionadas():
    nomes = [e[0] for e in TELAS]
    so = [n.strip() for n in os.environ.get("RUSTINHO_RODAPE_TELAS", "").split(",") if n.strip()]
    grupo = os.environ.get("RUSTINHO_RODAPE_GRUPO")
    if grupo:
        grupos = [nomes[i:i+3] for i in range(0, len(nomes), 3)]
        if so or not grupo.isdigit() or not 1 <= int(grupo) <= len(grupos):
            sys.exit(f"Use só um grupo de 1 a {len(grupos)} ou escolha os nomes em RUSTINHO_RODAPE_TELAS")
        so = grupos[int(grupo) - 1]
    if set(so) - set(nomes):
        sys.exit(f"Telas desconhecidas: {sorted(set(so) - set(nomes))}")
    return so


def main(rodadas=RODADAS, teclado=True):
    so = selecionadas()
    print("Rodapé", so or "todas as telas", flush=True)
    placar = Placar()
    estatico(placar)
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-rodape-")
    os.makedirs(fotos, exist_ok=True)
    referencia = {}
    if not GRAVAR and os.path.exists(REFERENCIA):
        referencia = json.load(open(REFERENCIA, encoding="utf-8"))
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "2000x1200x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    rapido = bool(os.environ.get("RUSTINHO_RODAPE_RAPIDO"))
    pendencias = not so or any(e[0] in so and e[1] in TELAS_DA_LOJA_PENDENCIAS for e in TELAS)
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-rodape-")
    pasta_pend = tempfile.mkdtemp(prefix="rustinho-loja-rodape-pendencias-")
    try:
        nav.cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUITOS": str(MUITOS)}, "montar_loja_de_teste")
        if pendencias:
            montar_loja_pendencias(pasta_pend)
        if not so or "Fluxo" in so:
            pasta_fluxo = tempfile.mkdtemp(prefix="rustinho-loja-rodape-fluxo-", dir=pasta)
            montar_loja_fluxo(pasta_fluxo)
        if rapido and rodadas is RODADAS:
            rodadas = [("dely", TAMANHOS_OUTROS, False)]
        for tema, tamanhos, reduzido in rodadas:
            gravar_config(pasta, tema, reduzido)
            if pendencias:
                gravar_config(pasta_pend, tema, reduzido)
            for entrada in TELAS:
                if so and entrada[0] not in so:
                    continue
                loja = pasta_pend if entrada[1] in TELAS_DA_LOJA_PENDENCIAS else pasta
                if entrada[0] == "Fluxo":
                    loja = pasta_fluxo
                    gravar_config(loja, tema, reduzido)
                if loja == pasta_pend:
                    # O assistente guarda o trabalho em andamento (nada se perde) e, na abertura seguinte, volta
                    # à página onde parou: sem esta limpeza, o tema seguinte abria nas Peças novas (t038j).
                    nav.por_fora(pasta_pend, "DELETE FROM trabalho;")
                try:
                    cenario(placar, fotos, loja, entrada, tema, tamanhos, referencia, reduzido)
                except Exception as e:
                    placar.ok(f"{entrada[0]} ({tema}) chegou ao fim ({e})", False)
        if teclado and (not so or "Clientes" in so):
            try:
                teclado_e_vazio(placar, fotos, pasta)
            except Exception as e:
                placar.ok(f"Clientes T-33/T-34 chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
        shutil.rmtree(pasta_pend, ignore_errors=True)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    if GRAVAR:
        destino = os.path.join(fotos, "rodape_referencia_016.json")
        with open(destino, "w", encoding="utf-8") as f:
            json.dump(referencia, f, indent=1, sort_keys=True, ensure_ascii=False)
        print(f"REFERÊNCIA gravada em {destino} ({len(referencia)} medidas)")
    if placar.nao_se_aplicam:
        print(f"NÃO SE APLICA: {len(placar.nao_se_aplicam)}")
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main(RODADAS[:1] if os.environ.get("RUSTINHO_RODAPE_SO_CINZA") else RODADAS)
