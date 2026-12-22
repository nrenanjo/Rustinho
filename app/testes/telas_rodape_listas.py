#!/usr/bin/env python3
"""016 item 3 (T010): a lista vai até a borda de baixo, e a margem fica só depois do último item (R3.1 a R3.7).

Pedido do dono (09/12/2026, com a captura de Peças): "A barra inútil no rodapé continua e você disse que tinha tirado."

Medidas (matriz_testes.md, D21), nas 29 telas do R3.1:
  T-30  a borda de baixo da lista (a mais baixa da tela) = a altura da janela ±1 px. No caso F, a base do pé fixo =
        a altura da janela ±1 px, e a lista termina no topo do pé ou antes dele;
  T-31  rolada até o fim, o topo da FolgaDoFim (GEO:fimDe<Lista>) = a altura da janela − Tema.margem ±1 px. Quando a
        lista não passa da altura, o T-31 não se aplica naquele tamanho, e isso é dito e contado;
  T-32  as laterais e o topo da lista iguais à referência gravada no código de antes do conserto (±1 px). No caso F, o
        botão mais baixo do pé termina pelo menos Tema.margem − 1 antes da borda;
  T-33  nos Clientes, a seta para baixo leva a seleção ao último cliente (pelo janela.rolarAteIndice): o último fica
        inteiro, ou seja, a FolgaDoFim começa na borda de baixo da lista ou acima dela. O registro MOV:
        (--medir-movimento) diz como rolou: sem o movimento reduzido, rolagem suave; com ele, só a direta;
  T-34  nos Clientes, uma busca sem resultado: o centro do bloco vazio (vazioDePessoas) = o centro da lista ±2 px;
  T-35  o T-30 e o T-31 com o movimento reduzido (cinza, 1366×768 e 340×480);
  T-36  no código: o footer do Contas e o do Comissões continuam com o conteúdo (a nota, o "Mostrar desativadas", os
        fechamentos e a referência footerItem.fechamentos), e a folga vem depois; Comprar, Vendidos e Parados usam
        no computador a folga como footer; a FolgaDoFim não tem cor própria (vale no amoled e no roxo).
Tamanhos: no cinza, 1920×1080, 1366×768, 1024×600, 800×520 e 340×480. No amoled e no roxo, 1366×768 e 340×480.

Caso E (TelaEstoque, TelaPainel, SecaoPagamentos): a conferência no código, sem lista própria (ListView, Flickable,
GridView ou ScrollView) no arquivo. A tela 29 (o assistente, TelaPendenciasXml) vem com o item 1: enquanto não
existir, não se aplica (dito e contado).

    RUSTINHO_TELA=:90 python3 app/testes/telas_rodape_listas.py [pasta das fotos] [--gravar-referencia]
    RUSTINHO_RODAPE_TELAS=Peças,Vender      (só algumas telas, pelo rótulo; os mutantes)
    RUSTINHO_RODAPE_RAPIDO=1                (só o cinza em 1366×768 e 340×480)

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
# D-T011-financeiro-topo: no Financeiro em 800×520, antes do conserto a sobra da janela era repartida entre as linhas
# do layout e o topo das listas descia 8 px além do espaçamento normal. Com o conteúdo ocupando a altura, o topo volta
# ao espaçamento normal: sobe exatamente 8 px. Só estas chaves, só esta subida; qualquer outra diferença reprova.
TOPO_SOBE = {f"{r}@800x520": 8 for r in ("Pagar", "Contas", "Cheques", "Fluxo", "Comissões")}

TAMANHOS_CINZA = [(1920, 1080), (1366, 768), (1024, 600), (800, 520), (340, 480)]
TAMANHOS_OUTROS = [(1366, 768), (340, 480)]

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
    ("Vender", "TelaVender", {}, "F", ["listaDoCarrinho", "listaDeResultados"], ["peDaVenda", "peDaVendaEstreita"]),
    # D-T010-devolucao: a TelaDevolucao não tem pé fixo irmão da lista (o "Valor e como devolver" é um Flickable ao
    # lado, rolagemDoComo); as duas vão até a borda, como A + D.
    # 11/12 (mut12a): sem venda, a tela avisava "Venda não encontrada." e voltava; a medida pegava o aviso por cima
    # (topo 200 contra 132 em 340×480). "VENDA" vira o id de uma venda concluída da loja de teste.
    ("Devolução", "TelaDevolucao", {"vendaId": "VENDA"}, "A+D", ["listaDaDevolucao", "rolagemDoComo"], []),
    ("OS", "TelaOrdem", {}, "F", ["listaDeItensDaOs"], ["peDaOs"]),
    # Revisão 16 (T011): as rolagens de página que ficaram sem a folga do fim. A coluna do carro e do cliente da OS
    # (o container perdeu a margem de baixo) e o Resumo e os Indicadores do Painel (idem, com `+ 24` fixo).
    ("OS carro", "TelaOrdem", {}, "D", ["rolagemDoCarro"], []),
    ("Resumo do Painel", "TelaPainel", {"secao": "resumo"}, "D", ["rolagemDoResumo"], []),
    ("Peças e vendedores", "TelaPainel", {"secao": "pecas"}, "D", ["rolagemDosIndicadores"], []),
    # 11/12 (mut12a: M-70.24 e M-70d1 sobreviveram): abertas vazias, a lista de parcelas e o pé do carrinho não
    # apareciam. Com o Zé (que tem conta) e com um orçamento carregado no carrinho.
    ("Receber com conta", "TelaReceber", {"clienteInicial": "ZE"}, "B",
     ["listaDeParcelas", "listaDeClientes", "rolagemDaTelaReceber"], []),
    ("Vender com carrinho", "TelaVender", {"orcamentoId": "ORCAMENTO"}, "F", ["listaDoCarrinho", "listaDeResultados"],
     ["peDaVenda", "peDaVendaEstreita"]),
    # 11/12 (mut12a: M-70.27 sobreviveu): a OS nova abre sem itens. A loja de teste ganhou uma OS com MUITOS serviços.
    ("OS com itens", "TelaOrdem", {"osId": "OS"}, "F", ["listaDeItensDaOs"], ["peDaOs"]),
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
CASO_E = ["TelaEstoque", "TelaPainel", "SecaoPagamentos"]
# 11/12 (mut12c: M-70.24 e M-70d1 sobreviveram de novo, com a tela já cheia).
#  - A lista de parcelas não é a mais baixa da tela: a dos clientes vence, e nada media a das parcelas. A caixa
#    inteira dela, com a altura, é comparada à referência (T-32): a margem de baixo de volta encolhe a lista.
#  - A coluna do total da Venda só rola em janela larga e baixa (não estreita e mais baixa que a coluna), que não
#    estava entre os tamanhos. O caso ganha 1280×540, onde a coluna TEM de rolar; rolada ao fim, o botão mais baixo
#    termina Tema.margem antes da borda (T-32 do pé).
LISTAS_TRAVADAS = {"Receber com conta": ["listaDeParcelas"]}
TAMANHOS_EXTRA = {"Vender com carrinho": [(1280, 540)]}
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
    return w > 0 and h > 0 and x < largura and y < altura and x + w > 0


def lista_mais_baixa(t, nomes, largura, altura):
    """(nome, caixa) da lista com nome que está à vista e termina mais embaixo."""
    melhor = None
    for n in nomes:
        for c in geos(t, n):
            if a_vista(c, largura, altura) and (melhor is None or c[1] + c[3] > melhor[1][1] + melhor[1][3]):
                melhor = (n, c)
    return melhor


def descer_a_pagina(r, nome, caixa, largura, altura):
    """Lista dentro de uma página que também rola (Receber no 340×480): com o ponteiro no topo, fora da lista, rola a
    página até a lista caber inteira na janela; devolve a caixa nova da lista."""
    anterior = None
    for _ in range(40):
        c = [g for g in geos(r.textos(), nome) if a_vista(g, largura, altura)]
        if not c:
            break
        caixa = c[-1]
        if caixa[1] + caixa[3] <= altura or caixa == anterior:
            break
        anterior = caixa
        xdo("mousemove", str(largura // 2), "30")
        xdo("click", "--repeat", "3", "--delay", "40", "5")
        time.sleep(0.6)
    return caixa


def rolar_ao_fim(r, nome, caixa, altura):
    """Rola a lista pela roda do mouse até o fim (ROLAGEM: no fim = 1); o ponteiro fica na parte visível da lista."""
    x, y, w, h = caixa
    xdo("mousemove", str(x + w // 2), str(y + min(h // 2, 200, max(0, altura - y) // 2)))
    for _ in range(120):
        ro = rolagem(r.textos(), nome)
        if ro is None or ro[4] == 1:
            break
        xdo("click", "--repeat", "5", "--delay", "40", "5")
    time.sleep(1.2)  # a rolagem suave termina
    return rolagem(r.textos(), nome)


def medir(placar, r, rotulo, caso, listas, pes, largura, altura, foto, referencia, chave, so_30_31=False):
    t = r.textos()
    m = margem(largura, altura)
    achada = lista_mais_baixa(t, listas, largura, altura)
    if not achada:
        # D-T011-pequena: a tela tem referência em outros tamanhos mas não neste, ou seja, nem antes do conserto a lista
        # aparecia aqui (o cabeçalho ocupa a janela). É defeito antigo, registrado à parte: dito e contado, não aprovado.
        tela_ref = chave.split("@", 1)[0] + "@"
        if not GRAVAR and chave not in referencia and any(k.startswith(tela_ref) for k in referencia):
            placar.nao_se_aplica(f"T-30 {rotulo}", "a lista não aparece neste tamanho nem antes do conserto "
                                 "(sem referência neste tamanho; dívida D-T011-pequena)")
            return
        placar.ok(f"T-30 {rotulo}: a lista está à vista (GEO de {'/'.join(listas)})", False, foto)
        return
    nome, (x, y, w, h) = achada
    base_lista = y + h
    # 11/12 (rod16a3): o `rotulo` daqui já vem com o tema e o tamanho ("Usuários cinza 1920×1080"); a tela é a da
    # chave, antes do "@". Pelo rótulo a busca nunca achava nada e o cartão não era medido.
    for cartao in CARTOES_COM_MARGEM.get(chave.split("@", 1)[0], []):
        vistos = [c for c in geos(t, cartao) if a_vista(c, largura, altura)]
        if not vistos:
            placar.nao_se_aplica(f"T-30 {rotulo} ({cartao})", "o cartão não está à vista neste tamanho")
            continue
        cx, cy, cw, ch = vistos[-1]
        placar.ok(f"T-30 {rotulo}: o cartão {cartao} termina pelo menos Tema.margem antes da borda "
                  f"(fim {cy + ch}, limite {altura - m + 1})", cy + ch <= altura - m + 1, foto)
    tela_chave = chave.split("@", 1)[0]
    for travada in LISTAS_TRAVADAS.get(tela_chave, []):
        vistas = [list(c) for c in geos(t, travada) if a_vista(c, largura, altura)]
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
        tem_de_rolar = (largura, altura) in TAMANHOS_EXTRA.get(tela_chave, [])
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
        pe = None
        for n in pes:
            for c in geos(t, n):
                if a_vista(c, largura, altura):
                    pe = (n, c)
        if not placar.ok(f"T-30 {rotulo}: o pé fixo está à vista (GEO de {'/'.join(pes)})", pe, foto):
            return
        pn, (px, py, pw, ph) = pe
        placar.ok(f"T-30 {rotulo}: a base do pé ({pn}) = a altura da janela ±1 (base {py + ph}, janela {altura})",
                  abs(py + ph - altura) <= 1, foto)
        # No largo o pé fica ao lado da lista (Vender): então a lista vai até a borda, como no caso A.
        embaixo = px < x + w and px + pw > x
        if embaixo:
            placar.ok(f"T-30 {rotulo}: a lista ({nome}) termina no topo do pé ou antes (lista {base_lista}, pé {py})",
                      base_lista <= py + 1, foto)
        else:
            placar.ok(f"T-30 {rotulo}: o pé está ao lado; a borda de baixo da lista ({nome}) = a altura da janela ±1 "
                      f"(lista {base_lista}, janela {altura})", abs(base_lista - altura) <= 1, foto)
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
    elif base_lista > altura + 1:
        # Caso D na janela baixa: a tela inteira rola e a lista continua abaixo da borda. Vista, ela chega à borda.
        placar.ok(f"T-30 {rotulo}: a lista ({nome}) passa da borda, a tela inteira rola "
                  f"(lista {base_lista}, janela {altura})", y < altura, foto)
    else:
        placar.ok(f"T-30 {rotulo}: a borda de baixo da lista ({nome}) = a altura da janela ±1 "
                  f"(lista {base_lista}, janela {altura})", abs(base_lista - altura) <= 1, foto)
    if not so_30_31:
        ref = referencia.get(chave)
        if GRAVAR:
            referencia[chave] = [nome, x, y, w]
        elif ref is None:
            placar.nao_se_aplica(f"T-32 {rotulo}", "sem referência gravada para este tamanho")
        else:
            rn, rx, ry, rw = ref
            # A referência compara a mesma lista: se outra venceu o "mais baixa" agora, mede a da referência.
            nome_r, xr, yr, wr = nome, x, y, w
            if rn != nome:
                outra = [c for c in geos(t, rn) if a_vista(c, largura, altura)]
                if outra:
                    nome_r = rn
                    xr, yr, wr, _ = outra[-1]
            sobe = TOPO_SOBE.get(chave, 0)
            nota = f"; o topo sobe {sobe} px (D-T011-financeiro-topo)" if sobe else ""
            placar.ok(f"T-32 {rotulo}: as laterais e o topo da lista iguais aos de antes ±1 "
                      f"(agora {nome_r} {xr},{yr},{wr}; antes {rn} {rx},{ry},{rw}{nota})",
                      rn == nome_r and abs(xr - rx) <= 1 and abs(yr - (ry - sobe)) <= 1 and abs(wr - rw) <= 1, foto)
    # T-31: rolada até o fim.
    ro = rolagem(t, nome)
    if ro is None:
        placar.nao_se_aplica(f"T-31 {rotulo}", f"{nome} não rola (sem ROLAGEM)")
        return
    if ro[1] <= ro[2] + 2:
        placar.nao_se_aplica(f"T-31 {rotulo}", f"{nome} cabe na janela ({ro[1]} ≤ {ro[2]})")
        return
    if y + h > altura:
        x, y, w, h = descer_a_pagina(r, nome, (x, y, w, h), largura, altura)
    ro = rolar_ao_fim(r, nome, (x, y, w, h), altura)
    t = r.textos()
    fim = [c for c in geos(t, "fimDe" + nome[0].upper() + nome[1:]) if c[3] >= 0]
    foto2 = r.foto(f"-{chave.replace('@', '-')}-fim")
    if not placar.ok(f"T-31 {rotulo}: rolada ao fim ({nome} no fim) e com a FolgaDoFim "
                     f"(GEO:fimDe{nome[0].upper() + nome[1:]})", ro and ro[4] == 1 and fim, foto2):
        return
    topo = fim[-1][1]
    alvo = (py if caso == "F" and embaixo else altura) - m
    placar.ok(f"T-31 {rotulo}: o último item termina Tema.margem antes da borda ±1 (folga em {topo}, esperado {alvo})",
              abs(topo - alvo) <= 1, foto2)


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
        botao = CLIQUE_ANTES.get(rotulo)
        if botao:
            pend.clicar_obj(r, botao)
            if not placar.ok(f"{rotulo} ({sufixo}): abriu a página depois de {botao}",
                             esperar(lambda: geos(r.textos(), listas[0]), 10), r.foto("-pagina")):
                return
        if reduzido:
            placar.ok(f"T-35 {rotulo}: o movimento reduzido está ligado",
                      any(tx == "TESTE_MOVIMENTO_REDUZIDO:1" for _, _, tx in r.textos()))
        extras = TAMANHOS_EXTRA.get(rotulo, []) if tema == "dely" and not reduzido else []
        for largura, altura in list(tamanhos) + extras:
            redimensionar(r, largura, altura)
            chave = f"{rotulo}@{largura}x{altura}"
            foto = r.foto(f"-{largura}x{altura}")
            prefixo = "T-35 " if reduzido else ""
            medir(placar, r, f"{prefixo}{rotulo} {sufixo} {largura}×{altura}".strip(), caso, listas, pes, largura,
                  altura, foto, referencia, chave, so_30_31=(tema != "dely" or reduzido))
            if rotulo == "OS com itens" and not reduzido:
                medir_linha_da_os(placar, r, f"{rotulo} {sufixo} {largura}×{altura}", largura, altura)
        if rotulo == "OS com itens" and not reduzido:
            # T-90 no celular em pé: a lista de 372 px pede o modo de 4 linhas (em 340×480 ela não aparece).
            redimensionar(r, 400, 800)
            medir_linha_da_os(placar, r, f"{rotulo} {sufixo} 400×800", 400, 800)
    finally:
        r.fechar()


def medir_linha_da_os(placar, r, rotulo, largura, altura):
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
        foto = r.foto(f"-{largura}x{altura}-linha")
        vistas = [c for c in geos(t, "listaDeItensDaOs") if a_vista(c, largura, altura)]
        if not vistas and largura < 760 and altura < 560 and geos(t, "listaDeItensDaOs"):
            # 11/12 (rod16c): em 340×480 o cabeçalho da OS ocupa a janela e a lista fica abaixo da borda, mesmo na aba
            # "Peças e serviços" (foto ...-340x480-linha). É a dívida D-T011-pequena, não a linha do item: dito e
            # contado. O modo de 4 linhas é medido em 400×800 (celular em pé), no fim da rodada.
            placar.nao_se_aplica(f"T-90 {rotulo}", "a lista fica abaixo da borda nesta altura (D-T011-pequena)")
            return
        if not placar.ok(f"T-90 {rotulo}: a lista de itens está à vista", vistas, foto):
            return
        lx, ly, lw, lh = vistas[-1]

        def dentro(nome):
            return [c for c in geos(t, nome) if c[2] > 0 and ly - 1 <= c[1] and c[1] + c[3] <= ly + lh + 1]

        lixeiras = dentro("lixeiraDoItemDaOs")
        totais = dentro("totalDoItemDaOs")
        descricoes = dentro("descricaoDoItemDaOs") + dentro("pecaDoItemDaOs")
        if not placar.ok(f"T-90 {rotulo}: há uma linha inteira à vista (lixeira, total e descrição)",
                         lixeiras and totais and descricoes, foto):
            return
        lix = min(lixeiras, key=lambda c: c[1])
        # A linha da lixeira: o total e a descrição que ficam na mesma faixa de altura (a linha tem até 4 andares).
        linha = [c for c in totais + descricoes if c[1] < lix[1] + lix[3] + 160 and c[1] + c[3] > lix[1] - 160]
        tot = min([c for c in totais if c in linha] or totais, key=lambda c: abs(c[1] - lix[1]))
        desc = min([c for c in descricoes if c in linha] or descricoes, key=lambda c: abs(c[1] - lix[1]))
        placar.ok(f"T-90 {rotulo}: a lixeira termina dentro da lista (lixeira {lix[0] + lix[2]}, lista {lx + lw})",
                  lix[0] >= lx and lix[0] + lix[2] <= lx + lw + 1, foto)
        placar.ok(f"T-90 {rotulo}: o total cabe inteiro (largura {tot[2]} ≥ 80, fim {tot[0] + tot[2]}, "
                  f"lista {lx + lw})", tot[2] >= 80 and tot[0] + tot[2] <= lx + lw + 1, foto)
        mesma = abs((tot[1] + tot[3] / 2) - (lix[1] + lix[3] / 2)) <= lix[3]
        placar.ok(f"T-90 {rotulo}: o total não fica por baixo da lixeira (total até {tot[0] + tot[2]}, "
                  f"lixeira de {lix[0]})", not mesma or tot[0] + tot[2] <= lix[0] + 1, foto)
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
    for nome in ("SecaoComprar", "SecaoVendidos", "SecaoParados"):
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
    """Caso E: o contêiner não tem lista própria (a T010 confere no código, D20). E o T-36."""
    footers_com_conteudo(placar)
    for nome in CASO_E:
        sem = sem_comentarios(nome)
        proprias = re.findall(r"^\s*(ListView|Flickable|GridView|ScrollView)\s*\{", sem, re.M)
        placar.ok(f"caso E: {nome} não tem lista própria (a folga fica na lista da seção aberta)", not proprias,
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
    if ro[1] <= ro[2] + 2:
        placar.nao_se_aplica(f"T-33 {rotulo}", f"a lista cabe na janela ({ro[1]} ≤ {ro[2]})")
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
    lista = [c for c in geos(t, "listaDePessoas") if a_vista(c, largura, altura)]
    vazio = [c for c in geos(t, "vazioDePessoas") if c[2] > 0 and c[3] > 0]
    if not placar.ok(f"T-34 {rotulo}: o \"Nada encontrado\" aparece, com a lista e o bloco vazio no despejo",
                     any(tx == "Nada encontrado" for _, _, tx in t) and lista and vazio, foto):
        return
    lx, ly, lw, lh = lista[-1]
    vx, vy, vw, vh = vazio[-1]
    dx = (vx + vw / 2) - (lx + lw / 2)
    dy = (vy + vh / 2) - (ly + lh / 2)
    placar.ok(f"T-34 {rotulo}: o centro do vazio = o centro da lista ±2 (diferença {dx:+.0f}, {dy:+.0f}; lista "
              f"{lx},{ly},{lw},{lh}; vazio {vx},{vy},{vw},{vh})", abs(dx) <= 2 and abs(dy) <= 2, foto)


def teclado_e_vazio(placar, fotos, pasta):
    """T-33 e T-34 nos Clientes (TelaPessoas, caso A), no cinza, em 1366×768 e 340×480, sem e com o movimento
    reduzido (o T-34 só sem ele: não depende do movimento)."""
    gravar_config(pasta, "dely", False)
    for reduzido in (False, True):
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
            for largura, altura in TAMANHOS_OUTROS:
                redimensionar(r, largura, altura)
                ultimo_inteiro(placar, r, f"Clientes {sufixo} {largura}×{altura}", reduzido, largura, altura)
            if reduzido:
                continue
            xdo("type", "--delay", "70", "zzqxw")
            esperar(lambda: any(tx == "Nada encontrado" for _, _, tx in r.textos()), 10)
            for largura, altura in TAMANHOS_OUTROS:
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


def main(rodadas=RODADAS, teclado=True):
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
    so = [n for n in os.environ.get("RUSTINHO_RODAPE_TELAS", "").split(",") if n]
    rapido = bool(os.environ.get("RUSTINHO_RODAPE_RAPIDO"))
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-rodape-")
    pasta_pend = tempfile.mkdtemp(prefix="rustinho-loja-rodape-pendencias-")
    try:
        nav.cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUITOS": str(MUITOS)}, "montar_loja_de_teste")
        if not so or any(e[0] in so and e[1] in TELAS_DA_LOJA_PENDENCIAS for e in TELAS):
            montar_loja_pendencias(pasta_pend)
        if rapido and rodadas is RODADAS:
            rodadas = [("dely", TAMANHOS_OUTROS, False)]
        for tema, tamanhos, reduzido in rodadas:
            gravar_config(pasta, tema, reduzido)
            gravar_config(pasta_pend, tema, reduzido)
            for entrada in TELAS:
                if so and entrada[0] not in so:
                    continue
                loja = pasta_pend if entrada[1] in TELAS_DA_LOJA_PENDENCIAS else pasta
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
