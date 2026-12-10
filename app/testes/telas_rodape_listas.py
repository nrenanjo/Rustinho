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
  T-35  o T-30 e o T-31 com o movimento reduzido (cinza, 1366×768 e 340×480).
Tamanhos: no cinza, 1920×1080, 1366×768, 1024×600, 800×520 e 340×480. No amoled e no roxo, 1366×768 e 340×480.

Caso E (TelaEstoque, TelaPainel, SecaoPagamentos): a conferência no código, sem lista própria (ListView, Flickable,
GridView ou ScrollView) no arquivo. A tela 29 (o assistente, TelaPendenciasXml) vem com o item 1: enquanto não
existir, não se aplica (dito e contado).

    RUSTINHO_TELA=:90 python3 app/testes/telas_rodape_listas.py [pasta das fotos] [--gravar-referencia]
    RUSTINHO_RODAPE_TELAS=Peças,Vender      (só algumas telas, pelo rótulo; os mutantes)
    RUSTINHO_RODAPE_RAPIDO=1                (só o cinza em 1366×768 e 340×480)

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

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
REFERENCIA = os.path.join(AQUI, "dados", "rodape_referencia_016.json")
GRAVAR = "--gravar-referencia" in sys.argv
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]
MUITOS = 40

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
    ("Trocas feitas", "TelaTrocas", {"secao": "devolvidas"}, "A", ["listaDeTrocasFeitas"], []),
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
    ("Devolução", "TelaDevolucao", {}, "A+D", ["listaDaDevolucao", "rolagemDoComo"], []),
    ("OS", "TelaOrdem", {}, "F", ["listaDeItensDaOs"], ["peDaOs"]),
]
CASO_E = ["TelaEstoque", "TelaPainel", "SecaoPagamentos"]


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


def rolar_ao_fim(r, nome, caixa):
    """Rola a lista pela roda do mouse até o fim (ROLAGEM: no fim = 1)."""
    x, y, w, h = caixa
    xdo("mousemove", str(x + w // 2), str(y + min(h // 2, 200)))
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
        placar.ok(f"T-30 {rotulo}: a lista está à vista (GEO de {'/'.join(listas)})", False, foto)
        return
    nome, (x, y, w, h) = achada
    base_lista = y + h
    if caso == "F":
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
        placar.ok(f"T-30 {rotulo}: a lista ({nome}) termina no topo do pé ou antes (lista {base_lista}, pé {py})",
                  base_lista <= py + 1, foto)
        if not so_30_31:
            # T-32 (T2-13): o botão mais baixo do pé termina Tema.margem antes da borda. O centro dos textos de dentro
            # do pé mais a metade da altura de um botão (Tema.toque 40 no computador).
            centros = [int(cy) for cx, cy, tx in t
                       if not tx.startswith(("GEO:", "TITULO:", "ROLAGEM:", "TESTE_"))
                       and px <= int(cx) <= px + pw and py <= int(cy) <= py + ph]
            if centros:
                fundo = max(centros) + 20
                placar.ok(f"T-32 {rotulo}: o botão mais baixo do pé termina pelo menos Tema.margem antes da borda "
                          f"(fim {fundo}, limite {altura - m + 1})", fundo <= altura - m + 1, foto)
            else:
                placar.nao_se_aplica(f"T-32 {rotulo}", "o pé não tem texto à vista")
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
            placar.ok(f"T-32 {rotulo}: as laterais e o topo da lista iguais aos de antes ±1 "
                      f"(agora {nome} {x},{y},{w}; antes {rn} {rx},{ry},{rw})",
                      rn == nome and abs(x - rx) <= 1 and abs(y - ry) <= 1 and abs(w - rw) <= 1, foto)
    # T-31: rolada até o fim.
    ro = rolagem(t, nome)
    if ro is None:
        placar.nao_se_aplica(f"T-31 {rotulo}", f"{nome} não rola (sem ROLAGEM)")
        return
    if ro[1] <= ro[2] + 2:
        placar.nao_se_aplica(f"T-31 {rotulo}", f"{nome} cabe na janela ({ro[1]} ≤ {ro[2]})")
        return
    ro = rolar_ao_fim(r, nome, (x, y, w, h))
    t = r.textos()
    fim = [c for c in geos(t, "fimDe" + nome[0].upper() + nome[1:]) if c[3] >= 0]
    foto2 = r.foto(f"-{chave.replace('@', '-')}-fim")
    if not placar.ok(f"T-31 {rotulo}: rolada ao fim ({nome} no fim) e com a FolgaDoFim "
                     f"(GEO:fimDe{nome[0].upper() + nome[1:]})", ro and ro[4] == 1 and fim, foto2):
        return
    topo = fim[-1][1]
    alvo = (py if caso == "F" else altura) - m
    placar.ok(f"T-31 {rotulo}: o último item termina Tema.margem antes da borda ±1 (folga em {topo}, esperado {alvo})",
              abs(topo - alvo) <= 1, foto2)


def gravar_config(pasta, tema, reduzido):
    sql = "DELETE FROM config WHERE chave IN ('tela_tema', 'tela_escura');"
    sql += f"INSERT INTO config (chave, valor) VALUES ('tela_tema', '{tema}');"
    nav.por_fora(pasta, sql)


def cenario(placar, fotos, pasta, entrada, tema, tamanhos, referencia, reduzido=False):
    rotulo, tela, props, caso, listas, pes = entrada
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
        if reduzido:
            placar.ok(f"T-35 {rotulo}: o movimento reduzido está ligado",
                      any(tx == "TESTE_MOVIMENTO_REDUZIDO:1" for _, _, tx in r.textos()))
        for largura, altura in tamanhos:
            redimensionar(r, largura, altura)
            chave = f"{rotulo}@{largura}x{altura}"
            foto = r.foto(f"-{largura}x{altura}")
            prefixo = "T-35 " if reduzido else ""
            medir(placar, r, f"{prefixo}{rotulo} {sufixo} {largura}×{altura}".strip(), caso, listas, pes, largura,
                  altura, foto, referencia, chave, so_30_31=(tema != "cinza" or reduzido))
    finally:
        r.fechar()


def estatico(placar):
    """Caso E: o contêiner não tem lista própria (a T010 confere no código, D20)."""
    for nome in CASO_E:
        texto = open(os.path.join(QML, nome + ".qml"), encoding="utf-8").read()
        sem = re.sub(r"//[^\n]*", "", texto)
        proprias = re.findall(r"^\s*(ListView|Flickable|GridView|ScrollView)\s*\{", sem, re.M)
        placar.ok(f"caso E: {nome} não tem lista própria (a folga fica na lista da seção aberta)", not proprias,
                  ", ".join(proprias))
    if os.path.exists(os.path.join(QML, "TelaPendenciasXml.qml")):
        placar.ok("tela 29 (TelaPendenciasXml): existe e precisa entrar na tabela TELAS deste roteiro", False)
    else:
        placar.nao_se_aplica("tela 29 (TelaPendenciasXml)", "a tela do assistente vem com o item 1 e ainda não existe")


def main():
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
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "2000x1200x24"], stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    so = [n for n in os.environ.get("RUSTINHO_RODAPE_TELAS", "").split(",") if n]
    rapido = bool(os.environ.get("RUSTINHO_RODAPE_RAPIDO"))
    pasta = tempfile.mkdtemp(prefix="rustinho-loja-rodape-")
    try:
        nav.cargo_teste({"RUSTINHO_LOJA_TESTE": pasta, "RUSTINHO_LOJA_MUITOS": str(MUITOS)}, "montar_loja_de_teste")
        rodadas = [("cinza", TAMANHOS_OUTROS if rapido else TAMANHOS_CINZA, False)]
        if not rapido:
            rodadas += [("amoled", TAMANHOS_OUTROS, False), ("roxo", TAMANHOS_OUTROS, False),
                        ("cinza", TAMANHOS_OUTROS, True)]
        for tema, tamanhos, reduzido in rodadas:
            gravar_config(pasta, tema, reduzido)
            for entrada in TELAS:
                if so and entrada[0] not in so:
                    continue
                try:
                    cenario(placar, fotos, pasta, entrada, tema, tamanhos, referencia, reduzido)
                except Exception as e:
                    placar.ok(f"{entrada[0]} ({tema}) chegou ao fim ({e})", False)
        erros = []
        for log in placar.logs:
            with open(log, errors="replace") as fh:
                erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(pasta, ignore_errors=True)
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
    main()
