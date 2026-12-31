#!/usr/bin/env python3
"""016, item 1 (T038): o assistente de pendências de identificação do XML (TelaPendenciasXml.qml), pela tela.

Primeiro os testes: no código de antes (a aba "Pendências" dentro de Importar cadastros, sem o assistente), o
`--abrir TelaPendenciasXml` não abre nada, as tabelas do lote não existem e cada caso reprova (✘) sem o Python cair:
cada cenário roda dentro de um try, e a falha dele vira uma linha ✘ com o motivo.

As medidas vêm do despejo dos testes (Main.qml, `--textos-da-tela`): GEO:<objectName> (onde está cada controle com
nome), MODELO: (a página do assistente e "linhas no modelo|total|marcadas|nomes mudados|desmarcadas|versão"),
TESTE_FOCO: (quem tem o foco do teclado), TESTE_PILHA:, TESTE_MOVIMENTO_REDUZIDO:, TESTE_MOVIMENTO_ATIVO: e RET:
(o retângulo de cada texto). O banco da loja de teste é lido só para conferir (sqlite, somente leitura); as pendências
entram pelo núcleo (`por_fora`, com os gatilhos), como no telas_importar_cadastros.py (caso 5).

  T-01  A faixa de Peças abre o assistente (a pilha cresce); dentro dele não há a aba "Pendências"; o Esc volta.
  T-02  Triagem: os três cartões com os textos do contrato §2; o cartão com 0 fica sem ação; o filtro por fornecedor;
        o "Desfazer" do cartão de certezas ("Manter" não muda nada; "Desfazer" desfaz o lote).
  T-03  Tab: caixa de marcar, o nome e, com a linha aberta, os dois botões dela (T157); Espaço na caixa marca e
        desmarca; Espaço no nome digita; nenhum Ctrl+Espaço; Ctrl+Enter cadastra; "Falta conferir N linhas" leva o foco a uma linha com problema.
  T-03b 2.000 linhas marcadas, 30 nomes mudados espalhados por 10 páginas: o Cadastrar grava as 2.000 com os nomes
        certos (M-27d: a tela que mandasse só a página visível reprova). T157: aparecem 100, e "Mostrar mais" traz de
        100 em 100; com alguma que ainda não apareceu, o Cadastrar pergunta antes, e desistir não grava nada.
  T-04  "Não é peça nova?" > "Já existe: escolher a peça" abre a busca com a descrição do item.
  T-05  Descartar 2 e cadastrar (operadora): a senha do gerente é pedida uma vez; sem a senha, nada muda.
  T-06  Escolhas: Enter sem opção pede a opção; 1/2/3 marcam; nada gravado antes de avançar; "Pular" e "Anterior".
  T-07  "Fazer o mesmo nos outros N iguais": a pergunta com "Fazer nos N" e "Só neste"; "Só neste" grava um só.
  T-08  Fim: o título, os números (com "2 descartadas" e a frase do "Não lançar"), a peça nova sem preço (só a
        de custo 0: as outras nascem com o lucro sugerido) e o
        "Abrir Compras" com a pílula "Prontas para lançar".
  T-09  "Ver o que foi feito": o lote, os itens e o Desfazer.
  T-09b No Início, a notificação `xml_certezas`: sem "Entendi"; "Desfazer" pergunta "Desfazer este lote?" e "Manter"
        não muda nada; "Ver a lista" abre os itens do lote e depois a notificação some.
  T-10  A prévia velha (outro computador muda as pendências): a frase, "Conferir de novo", e o nome mudado continua.
  T-11  Queda: 20 nomes mudados e 5 desmarcadas, "Guardado às", o processo morto, reabrir: tudo de volta; outro
        usuário não vê o trabalho.
  T-11b A mesma queda, de volta pelo Início: "Pendências de identificação" com "Continuar" abre o assistente onde parou.
  T-12  Caixa e gerente conferem a disputa de peças em Duplicatas pelo assistente.
  T-13  Três temas (cinza, AMOLED e roxo): na triagem e na página das novas, cada texto à vista com contraste ≥ 4,5:1
        (3:1 na letra grande), medido nos pixels da foto pela regra C4 da campanha L5
        (telas_beta_t023_l5_campanha.py); e o foco do teclado à vista em cada botão da triagem alcançado pelo Tab (o
        anel muda, com pelo menos 3:1, pixels que somam o contorno do botão). Os campos de texto (o nome da linha)
        não entram na medida RET: é a mesma lacuna da L5.
  T-14  Movimento reduzido: ligado no despejo e nada se mexendo no assistente.
  T-15  340×480 e 800×520: os cartões em coluna, dentro da janela e sem sobrepor.
  T-16  Olho fechado (F12): "R$ •••" na tabela das novas, sem valor à vista.
  T-17  Nenhum TypeError/ReferenceError nos registros.
  T-18  Duas linhas iguais marcadas: as duas mostram o problema; desmarcar uma libera as duas.
  T-19  Os roteiros antigos migrados (rodados à parte; ver abaixo).
  T-NV  (D29) O nome apagado numa linha de "Peças novas": "Escreva um nome para esta peça." na própria linha,
        "Falta conferir 1 linha", o Cadastrar não grava nada e leva o foco ao nome; escrever um nome tira o aviso.
  T-AI  (D22, contrato §8) No Início, o aviso `xml_pendencias` com "Resolver com o assistente": o clique abre o
        assistente na triagem (a linha MODELO: e a pilha crescendo); o Esc volta ao Início.

Os códigos de ESPERADOS precisam ter ao menos uma conferência rodada: se o cenário deles não chegar a conferir nada,
o roteiro reprova (✘ "<código>: a conferência não rodou").

    RUSTINHO_TELA=:87 python3 app/testes/telas_pendencias_xml_016.py [pasta das fotos]
    Matriz §4 de tela com build-de-teste em release, sem outra bateria. Rodar as duas partes em separado.
    --ensaio-t040 mede E-01c/d/f e verifica a gravação. --previa-t040 mede a resposta de D29 (E-04).
    Aponte RUSTINHO_PROGRAMA para o executável em release e use o limite externo de 300 s em cada parte.
"""
import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import sys
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
os.environ.setdefault("RUSTINHO_TELA", ":87")
from telas_navegacao_casos import PROGRAMA, SENHA, TELA, Placar, _senha_do_gerente, ler, montar_loja, por_fora, xdo  # noqa: E402
from telas_d09 import atras_dos_avisos, no_cartao_do_vao, pilula_no_vao, vao_da_tela  # noqa: E402
import tela_virtual  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]

TELA_ASSISTENTE = "TelaPendenciasXml"
DOC_FORN = "11222333000181"
NOME_FORN = "DISTRIBUIDORA DE AUTOPECAS EXEMPLO LTDA"
DOC_OUTRO = "44555666000172"
NOME_OUTRO = "OUTRA DISTRIBUIDORA TESTE LTDA"
AGORA = "2026-12-01T00:00:00Z"
TEXTO_VELHA = "Os cadastros mudaram desde a conferência."
FRASE_GERENTE = "chame um gerente"
PEDIDO_SENHA = "Senha do gerente"
AVISO_NOME_VAZIO = "Escreva um nome para esta peça."
ACAO_AVISO = "Resolver com o assistente"

# As conferências que têm de rodar (T038, lacunas de cobertura): cada código entra em CONFERIDOS na 1ª conferência
# dele; no fim, o que faltar reprova.
ESPERADOS = ("T-NV", "T-AI", "T-13", "C1", "T-06c", "N-21", "T-12", "M7", "I4", "M4", "M1", "M2", "M3", "M12", "M6", "M5",
             "P2-I1", "P2-I2", "P2-I3", "P2-I4", "P2-M9", "P2-M1", "P2-M4")
CONFERIDOS = set()


def conferir(placar, codigo, nome, condicao, foto=""):
    CONFERIDOS.add(codigo)
    return placar.ok(f"{codigo}: {nome}", condicao, foto)


# ---------------------------------------------------------------------------------------------------- o despejo
def esperar(condicao, segundos=8):
    fim = time.time() + segundos
    while time.time() < fim:
        try:
            v = condicao()
        except RuntimeError:
            v = None
        if v:
            return v
        time.sleep(0.25)
    return None


def linha(t, prefixo):
    return [tx[len(prefixo):] for _, _, tx in t if tx.startswith(prefixo)]


def geo(t, nome):
    """(x, y, largura, altura) do item com esse objectName, ou None."""
    v = linha(t, f"GEO:{nome}:")
    return tuple(int(float(n)) for n in v[-1].split(",")) if v else None


def geos(t, prefixo):
    """{nome: (x, y, w, h)} dos itens cujo objectName começa com o prefixo."""
    achados = {}
    for _, _, tx in t:
        if tx.startswith("GEO:" + prefixo):
            nome, _, caixa = tx[4:].rpartition(":")
            achados[nome] = tuple(int(float(n)) for n in caixa.split(","))
    return achados


def modelo(t):
    """{'pagina', 'linhas', 'total', 'marcadas', 'mudados', 'desmarcadas'} da linha MODELO:, ou None."""
    v = linha(t, "MODELO:")
    if not v:
        return None
    pagina, _, resto = v[-1].partition(":")
    n = (resto.split("|") + ["0"] * 8)[:8]
    try:
        linhas_, total, marcadas, mudados, desmarcadas = (int(x) for x in n[:5])
        vivos, vista = int(n[6]), int(n[7])
    except ValueError:
        return None
    return {"pagina": pagina, "linhas": linhas_, "total": total, "marcadas": marcadas, "mudados": mudados,
            "desmarcadas": desmarcadas, "vivos": vivos, "vista": vista}


def foco(t):
    v = linha(t, "TESTE_FOCO:")
    return v[-1] if v else ""


def pilha(t):
    v = linha(t, "TESTE_PILHA:")
    return int(v[-1]) if v and v[-1].isdigit() else -1


def abriu_duplicatas(t, antes):
    return (pilha(t) == antes + 1 and geo(t, "duplicatasXml") is not None
            and tem_texto(t, "Diferenças entre caixas") and not tem_texto(t, "Senha do gerente"))


def textos_visiveis(t):
    """Os textos à vista (sem as linhas de medida do despejo, que começam com NOME:)."""
    return [tx for _, _, tx in t if not re.match(r"^[A-Z_]+:", tx)]


def tem_texto(t, pedaco):
    return any(pedaco in tx for tx in textos_visiveis(t))


def clicar_obj(r, nome):
    """Clica no centro do item com esse objectName (as linhas GEO: trazem o centro nas duas primeiras colunas), como a
    pessoa: espera a tela parar (o programa descarta o clique logo depois de gravar e com o vão se mexendo: N6 e YVZ4) e
    fecha os avisos, se o item está escondido atrás do vão."""
    tx = r.textos_para_clicar()
    achado = next(((x, y) for x, y, t in tx if t.startswith(f"GEO:{nome}:")), None)
    if achado and atras_dos_avisos(tx, *achado) and r.fechar_avisos():
        tx = r.textos_para_clicar()
    for x, y, t in tx:
        if t.startswith(f"GEO:{nome}:"):
            r.clicar_em(int(x), int(y))
            time.sleep(0.6)
            return True
    return False


def linha_a_vista(r, nome):
    """Rola a lista das novas para cima, com a roda, até o item sair de baixo do cabeçalho dela (o "marcar todas")."""
    for _ in range(20):
        t = r.textos_para_clicar()
        item, topo = geo(t, nome), geo(t, "marcarTodas")
        if item is None or topo is None:
            return False
        if item[1] >= topo[1] + topo[3]:
            return True
        xdo("mousemove", str(topo[0] + 300), str(topo[1] + topo[3] + 40), "click", "4")
        time.sleep(0.3)
    return False


def clicar_ao_lado_de(r, texto, vizinho="Manter"):
    """Clica no `texto` mais perto do `vizinho` (o botão da janelinha de confirmação, ao lado do "Manter"). O
    clicar_ultimo pega o mais embaixo: o "Desfazer" do cartão (y 440) fica abaixo do da janelinha (y 434) e o clique
    caía atrás dela."""
    tx = r.textos_para_clicar()
    alvos = [(x, y) for x, y, t in tx if t.strip() == texto]
    perto = [(x, y) for x, y, t in tx if t.strip() == vizinho]
    if not alvos or not perto:
        return False
    vx, vy = perto[-1]
    x, y = min(alvos, key=lambda p: abs(p[0] - vx) + abs(p[1] - vy))
    r.clicar_em(x, y)
    return True


def tecla(*teclas, repetir=1):
    for _ in range(repetir):
        for k in teclas:
            xdo("key", "--delay", "15", k)
    time.sleep(0.3)


def digitar(texto):
    xdo("type", "--delay", "40", texto)
    time.sleep(0.3)


def redimensionar(r, largura, altura):
    s = subprocess.run(["xdotool", "search", "--onlyvisible", "--pid", str(r.p.pid)],
                       env=dict(os.environ, DISPLAY=TELA), capture_output=True, text=True)
    for j in s.stdout.split():
        xdo("windowsize", j, str(largura), str(altura))
        xdo("windowmove", j, "0", "0")
    xdo("mousemove", str(largura - 5), str(altura - 5))
    time.sleep(1.5)


def matar(r):
    """A queda: o processo morto de uma vez (SIGKILL), sem a chance de guardar nada na saída."""
    try:
        os.kill(r.p.pid, signal.SIGKILL)
    except ProcessLookupError:
        pass
    try:
        r.p.wait(10)
    except Exception:
        pass
    try:
        r.fechar()
    except Exception:
        pass


def abrir(placar, pasta, tela, props, fotos, nome, extra=""):
    anterior = os.environ.get("RUSTINHO_ARGS_TESTE")
    if extra:
        os.environ["RUSTINHO_ARGS_TESTE"] = ((anterior or "") + " " + extra).strip()
    try:
        return placar.abrir(pasta, tela, props, fotos, nome)
    finally:
        if extra:
            if anterior is None:
                os.environ.pop("RUSTINHO_ARGS_TESTE", None)
            else:
                os.environ["RUSTINHO_ARGS_TESTE"] = anterior


def pronto(r, segundos=15):
    """Espera o assistente sair do "Separando os itens…" (a linha MODELO: existe e a faixa de espera sumiu)."""
    return esperar(lambda: (lambda t: modelo(t) and not tem_texto(t, "Separando os itens"))(r.textos()), segundos)


# ---------------------------------------------------------------------------------------------------- os dados
def um(pasta, sql, *p):
    v = ler(pasta, sql, *p)
    return v[0][0] if v else None


def pendentes(pasta):
    return um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'pendente'")


def lotes(pasta, estado=None):
    if estado:
        return um(pasta, "SELECT COUNT(*) FROM xml_lote WHERE estado = ?", estado)
    return um(pasta, "SELECT COUNT(*) FROM xml_lote")


def sql_fornecedor(fid, doc, nome):
    return ("INSERT INTO pessoa (id, codigo, fornecedor, tipo, nome, documento, criado_em, atualizado_em, dispositivo)"
            f" SELECT '{fid}', '{fid}', 1, 'J', '{nome}', '{doc}', '{AGORA}', '{AGORA}', 'teste'"
            f" WHERE NOT EXISTS (SELECT 1 FROM pessoa WHERE documento = '{doc}');")


COLUNAS = ("id, fornecedor_id, fornecedor_documento, fornecedor_nome, chave_nfe, numero_nfe, emissao_nfe,"
           " codigo_fornecedor, codigo_compacto, gtin_comercial, origem_comercial, gtin_tributavel, origem_tributavel,"
           " gtins_json, descricao, descricao_compacta, ncm, cest, cfop, unidade, origem_fiscal, cst_icms, cst_pis,"
           " quantidade, valor_unitario, motivo, candidatos_json, situacao, criado_em")


def compactar(s):
    return re.sub(r"[^0-9a-z]", "", s.lower())


def sql_pendencia(pid, codigo, descricao, motivo="sem_vinculo", valor=5000, doc=DOC_FORN, nome=NOME_FORN,
                  candidatos="[]", chave="", gtins="[]"):
    forn = f"(SELECT id FROM pessoa WHERE documento = '{doc}')"
    return (f"INSERT INTO xml_pendencia_identificacao ({COLUNAS}) VALUES ('{pid}', {forn}, '{doc}', '{nome}', "
            f"'{chave}', '1', '2026-11-01', '{codigo}', '{compactar(codigo)}', '', '', '', '', '{gtins}', '{descricao}', "
            f"'{compactar(descricao)}', '84212300', '', '5102', 'PC', 0, '00', '01', 1000, {valor}, '{motivo}', "
            f"'{candidatos}', 'pendente', '{AGORA}');")


def sql_certeza(pasta, pid, codigo, produto_id):
    """Uma certeza pelo código do fornecedor: o vínculo (fornecedor, código) já aponta para uma peça só."""
    return (f"INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator, atualizado_em)"
            f" SELECT id, '{compactar(codigo)}', '{codigo}', '{produto_id}', 1000, '{AGORA}' FROM pessoa"
            f" WHERE documento = '{DOC_FORN}';"
            + sql_pendencia(pid, codigo, f"PECA CERTEZA {pid.upper()}"))


def produtos(pasta, n):
    return [x[0] for x in ler(pasta, "SELECT id FROM produto WHERE ativo = 1 ORDER BY nome LIMIT ?", n)]


def loja(raiz, nome):
    pasta = os.path.join(raiz, nome)
    os.makedirs(pasta, exist_ok=True)
    montar_loja(pasta)
    por_fora(pasta, sql_fornecedor("forn-t038", DOC_FORN, NOME_FORN) + sql_fornecedor("forn-t038b", DOC_OUTRO, NOME_OUTRO))
    return pasta


def estatico(placar, *_):
    """T-03 (T2-23) e T-01: no arquivo da tela, nenhum atalho com Ctrl+Espaço; a aba antiga saiu de Importar."""
    caminho = os.path.join(QML, "TelaPendenciasXml.qml")
    if not os.path.exists(caminho):
        placar.ok("T-03: a tela TelaPendenciasXml.qml existe (sem ela, nenhum atalho a conferir)", False)
    else:
        fonte = open(caminho, encoding="utf-8").read()
        placar.ok("T-03: nenhum atalho com Ctrl+Espaço no assistente",
                  not re.search(r"Ctrl\s*\+\s*Space|Qt\.Key_Space[^\n]*ControlModifier", fonte))
        # T-14: a espera só existe no "Separando os itens…" e no gravar, curtos demais para a foto; por isso a regra é
        # conferida no arquivo. Desde a T156 ela é a barra de espera de todas as telas (Progresso), que diz o que está
        # acontecendo e fica parada com o movimento reduzido; giro, nenhum.
        espera = open(os.path.join(QML, "Progresso.qml"), encoding="utf-8").read()
        placar.ok("T-14: a espera da tela é a barra com texto, parada no movimento reduzido, e não há giro",
                  "BusyIndicator" not in fonte and re.search(r"\bProgresso\s*\{", fonte) is not None
                  and re.search(r"running:[^\n]*!Tema\.movimentoReduzido", espera) is not None,
                  f"{fonte.count('BusyIndicator')} giro(s)")
        # T039 M1: a chave de operação só é trocada quando a resposta é definitiva (na falha do sistema, o "Tentar de
        # novo" repete o mesmo pedido, com a mesma chave). M2: todo atalho da tela só age com a tela pronta.
        trocas = re.findall(r"\n([^\n]*)\n\s*chave(?:Novas|Escolhas) = Api\.novaChave\(\)", fonte)
        conferir(placar, "M1", "as chaves do lote só mudam com a resposta definitiva",
                 len(trocas) == 2 and all("if (r.ok || !falhaDoSistema(r))" in t for t in trocas), f"{trocas!r}")
        atalhos = re.findall(r"Shortcut\s*\{(.*?)\n?\s*\}", fonte, re.S)
        conferir(placar, "M2", "todo atalho da tela só age com a tela pronta",
                 bool(atalhos) and all("tela._comAtalhos" in a for a in atalhos)
                 and re.search(r'property bool _comAtalhos:[^\n]*\bestado === "pronto"', fonte) is not None, f"{len(atalhos)} atalho(s)")
        # T039, parecer 2, I1: a linha MODELO: é função chamada só pelo despejo. Como propriedade, a ligação lia o
        # contentY (delegadosParaTeste) e refazia as contagens da lista inteira a cada quadro da rolagem.
        conferir(placar, "P2-I1", "a linha MODELO: é função, e não propriedade ligada à rolagem",
                 re.search(r"\n\s*function modeloParaTeste\(\)", fonte) is not None
                 and re.search(r"property\s+\w+\s+modeloParaTeste\b", fonte) is None)
    imp = open(os.path.join(QML, "ImportarCadastros.qml"), encoding="utf-8").read()
    placar.ok("T-01: a aba \"Pendências\" não existe mais em Importar cadastros",
              "Pendências de identificação XML" not in imp and "abaPendencias" not in imp)


# ---------------------------------------------------------------------------------------------------- cenários

def texto_em(t, nome):
    caixa = geo(t, nome)
    if caixa:
        x, y, w, h = caixa
        return [s for a, b, s in t if x <= a <= x+w and y <= b <= y+h and not re.match(r"^[A-Z_]+:", s)]
    return []


def monte(t, tipo, valor, nome):
    return str(valor) in texto_em(t, "numcartao" + tipo) and nome in texto_em(t, "nomecartao" + tipo)


def vazio(t, tipo):
    botoes = ["VerCertezas", "DesfazerCertezas"] if tipo == "Certezas" else ["ComecarEscolhas"]
    return ("0" in texto_em(t, "numcartao" + tipo) and "Nada aqui por enquanto." in texto_em(t, "notacartao" + tipo)
            and all(not geo(t, "botao" + b) for b in botoes))


def cen_triagem(placar, fotos, raiz):
    """T-01, T-02, T-14 e T-16."""
    pasta = loja(raiz, "triagem")
    pecas = produtos(pasta, 2)
    sql = sql_certeza(pasta, "c1", "CERT-001", pecas[0])
    sql += "".join(sql_pendencia(f"n{i}", f"NOVA-T{i}0", f"PECA NOVA TRIAGEM {i}") for i in range(3))
    sql += "".join(sql_pendencia(f"e{i}", f"Z{i}", f"PECA FRACA TRIAGEM {i}", "codigo_fraco_sem_gtin") for i in range(2))
    sql += sql_pendencia("o1", "OUT-0001", "PECA DE OUTRO FORNECEDOR", doc=DOC_OUTRO, nome=NOME_OUTRO)
    por_fora(pasta, sql)
    r = abrir(placar, pasta, "TelaPecas", {}, fotos, "t038-triagem", "--movimento-reduzido-sistema")
    try:
        r.entrar("Ana")
        placar.ok("T-01: Peças mostra a pílula com quantas pendências são",
                  r.esperar(lambda: any(re.fullmatch(r"\d+ pendências? XML", t) for _, _, t in r.textos()), 10), r.foto("-faixa"))
        antes = pilha(r.textos())
        placar.ok("T-01: a faixa abre o assistente", clicar_obj(r, "botaoPendenciasXml") and pronto(r), r.foto("-aberto"))
        t = r.textos()
        placar.ok("T-01: o assistente entra por cima de Peças (a pilha cresce)", pilha(t) == antes + 1, r.foto("-pilha"))
        placar.ok("T-01: dentro do assistente não há a aba \"Pendências\"",
                  not tem_texto(t, "Pendências de identificação XML"))
        # T-02: os cartões (a certeza já foi associada sozinha ao abrir).
        placar.ok("T-02: o cartão das certezas diz \"1 já associada\"",
                  geo(t, "cartaoCertezas") and monte(t, "Certezas", 1, "já associada"), r.foto("-cartoes"))
        placar.ok("T-02: o cartão das novas diz \"4 peças novas\"", geo(t, "cartaoNovas") and monte(t, "Novas", 4, "peças novas"))
        placar.ok("T-02: o cartão das escolhas diz \"2 precisam da sua escolha\"",
                  geo(t, "cartaoEscolhas") and monte(t, "Escolhas", 2, "precisam da sua escolha"))
        placar.ok("T-02: a certeza virou um lote de certezas no banco",
                  um(pasta, "SELECT COUNT(*) FROM xml_lote WHERE tipo = 'certezas' AND estado = 'feito'") == 1)
        placar.ok("T-02: os dois fornecedores na lista \"Por fornecedor\"",
                  geo(t, "porFornecedor") and tem_texto(t, NOME_OUTRO))
        # T-14: movimento reduzido.
        placar.ok("T-14: o movimento reduzido está ligado", "1" in linha(t, "TESTE_MOVIMENTO_REDUZIDO:"))
        placar.ok("T-14: nada se mexe no assistente pronto", esperar(lambda: "0" in linha(r.textos(), "TESTE_MOVIMENTO_ATIVO:"), 4))
        # T-02: o "Desfazer" do cartão: "Manter" não muda nada.
        placar.ok("T-02: o cartão das certezas tem \"Desfazer\"", clicar_obj(r, "botaoDesfazerCertezas"), r.foto("-desfazer"))
        placar.ok("T-02: \"Desfazer este lote?\"", r.esperar(lambda: r.tem("Desfazer este lote?"), 5), r.foto("-pergunta"))
        r.clicar("Manter")
        time.sleep(1)
        placar.ok("T-02: \"Manter\" deixa o lote como estava", lotes(pasta, "desfeito") == 0, r.foto("-manter"))
        clicar_obj(r, "botaoDesfazerCertezas")
        r.esperar(lambda: r.tem("Desfazer este lote?"), 5)
        clicar_ao_lado_de(r, "Desfazer")
        placar.ok("T-02: o \"Desfazer\" desfaz o lote",
                  esperar(lambda: lotes(pasta, "desfeito") == 1, 8), r.foto("-desfeito"))
        # T039 M12: o lote desfeito não volta (B1): a tela recarrega sem refazer a certeza nem oferecer Desfazer.
        time.sleep(1.5)
        pronto(r)
        t = r.textos()
        conferir(placar, "M12", "o lote desfeito não volta: nenhum lote novo de certezas e o cartão zera",
                 um(pasta, "SELECT COUNT(*) FROM xml_lote WHERE tipo = 'certezas'") == 1
                 and um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE id = 'c1'"
                        " AND situacao = 'pendente'") == 1
                 and modelo(t) and vazio(t, "Certezas"), r.foto("-naovolta"))
        # T-16: o olho fechado na tabela das novas.
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        # O olho começa fechado (Tema.oculto: true ao entrar); o F12 abre e o F12 de novo fecha.
        def com_valor(tt):
            return any(re.search(r"R\$ ?\d", tx) for tx in textos_visiveis(tt))
        t = r.textos()
        placar.ok("T-16: ao entrar, o olho fechado: \"R$ •••\" e nenhum valor",
                  tem_texto(t, "R$ •••") and not com_valor(t), r.foto("-olho-fechado"))
        tecla("F12")
        placar.ok("T-16: F12 abre o olho e o custo aparece", esperar(lambda: com_valor(r.textos()), 4), r.foto("-olho-aberto"))
        tecla("F12")
        placar.ok("T-16: F12 de novo fecha: \"R$ •••\" e nenhum valor",
                  esperar(lambda: (lambda tt: tem_texto(tt, "R$ •••") and not com_valor(tt))(r.textos()), 4),
                  r.foto("-olho"))
        # T-01: a seta e o Esc voltam a Peças.
        tecla("Escape")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "triagem", 4)
        tecla("Escape")
        placar.ok("T-01: o Esc volta a Peças", esperar(lambda: pilha(r.textos()) == antes, 6), r.foto("-volta"))
    finally:
        r.fechar()
    # T-02: com o filtro de fornecedor ativo, o cartão com 0 fica sem ação.
    r = abrir(placar, pasta, TELA_ASSISTENTE, {"filtroFornecedor": DOC_OUTRO}, fotos, "t038-filtro")
    try:
        r.entrar("Ana")
        pronto(r)
        t = r.textos()
        placar.ok("T-02: o filtro por fornecedor aparece com o nome dele",
                  geo(t, "filtroFornecedorAtivo") and tem_texto(t, NOME_OUTRO), r.foto("-filtro"))
        placar.ok("T-02: filtrado, só a nova do outro fornecedor (\"1 peça nova\")", monte(t, "Novas", 1, "peça nova"))
        placar.ok("T-02: escolhas zeradas sem ação", vazio(t, "Escolhas"))
    finally:
        r.fechar()


def cen_novas(placar, fotos, raiz):
    """T-03, T-04, T-18 (as novas como Ana)."""
    pasta = loja(raiz, "novas")
    sql = "".join(sql_pendencia(f"n{i}", f"NOVA-N{i}0", f"PECA NOVA TABELA {i}") for i in range(4))
    sql += sql_pendencia("d1", "DUPLA-001", "FILTRO DE AR DUPLICADO TESTE")
    sql += sql_pendencia("d2", "DUPLA-002", "FILTRO DE AR DUPLICADO TESTE")
    por_fora(pasta, sql)
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-novas")
    try:
        r.entrar("Ana")
        placar.ok("T-03: o assistente abre", pronto(r), r.foto("-triagem"))
        placar.ok("T-02: escolhas zeradas sem ação", vazio(r.textos(), "Escolhas"))
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 6)
        placar.ok("T-03: a página das novas, com as 6 marcadas", m and m["marcadas"] == 6, r.foto("-novas"))
        # T-18: as duas iguais mostram o problema.
        t = r.textos()
        problemas = geos(t, "problemaLinha")
        placar.ok("T-18: as duas linhas iguais marcadas mostram o problema", len(problemas) == 2, r.foto("-iguais"))
        placar.ok("T-03: com problema, o botão diz \"Falta conferir 2 linhas\"", tem_texto(t, "Falta conferir 2 linhas"))
        clicar_obj(r, "botaoCadastrar")
        f = foco(r.textos())
        placar.ok("T-03: \"Falta conferir\" leva o foco a uma linha com problema",
                  f.replace("caixaLinha", "problemaLinha").replace("nomeLinha", "problemaLinha") in problemas, r.foto("-foco"))
        # T157: quem volta à lista pelo Tab volta à linha em que estava. Da caixa da primeira, o Shift+Tab sai da lista.
        clicar_obj(r, "nomeLinha0")
        tecla("shift+Tab", repetir=2)
        placar.ok("T-03: da caixa da primeira linha, o Shift+Tab chega ao marcar todas", foco(r.textos()) == "marcarTodas",
                  f"foco={foco(r.textos())!r}")
        # T-03: o Tab passa pela caixa, pelo nome e pelos dois botões da linha aberta (T157).
        caixa = "caixaLinha0"
        achou = False
        for _ in range(40):
            if foco(r.textos()) == caixa:
                achou = True
                break
            tecla("Tab")
        placar.ok("T-03: o Tab chega à caixa da primeira linha", achou, r.foto("-tab0"))
        tecla("Tab")
        placar.ok("T-03: depois da caixa, o nome da mesma linha", foco(r.textos()) == "nomeLinha0")
        for botao in ("jaExisteLinha0", "descartarLinha0"):
            tecla("Tab")
            placar.ok(f"T-03: depois do nome, os botões da linha aberta ({botao})", foco(r.textos()) == botao,
                      f"foco={foco(r.textos())!r}")
        tecla("Tab")
        placar.ok("T-03: depois dos botões, a caixa da linha seguinte", foco(r.textos()) == "caixaLinha1")
        m0 = modelo(r.textos())
        tecla("space")
        m1 = modelo(r.textos())
        tecla("space")
        m2 = modelo(r.textos())
        placar.ok("T-03: o Espaço na caixa desmarca e marca de novo",
                  m0 and m1 and m2 and m1["marcadas"] == m0["marcadas"] - 1 and m2["marcadas"] == m0["marcadas"])
        tecla("Tab")
        tecla("End")
        digitar(" A")
        m3 = modelo(r.textos())
        placar.ok("T-03: o Espaço no nome digita (o nome mudou e a marca não)",
                  m3 and m3["mudados"] == 1 and m3["marcadas"] == m0["marcadas"], r.foto("-nome"))
        # T-18: desmarcar uma das iguais libera as duas.
        alvo = sorted(problemas)[0].replace("problemaLinha", "caixaLinha")
        clicar_obj(r, alvo)
        t = r.textos()
        placar.ok("T-18: desmarcar uma das iguais tira o problema das duas", not geos(t, "problemaLinha"), r.foto("-livre"))
        # T-03: o clique de mouse numa caixa ou num nome de OUTRA linha deixa o foco nele (antes a ListView o passava
        # à raiz da linha, sem nome, e o Enter seguinte não fazia nada).
        placar.ok("T-03: o clique na caixa de outra linha deixa o foco nela", foco(t) == alvo, f"foco={foco(t)!r}")
        # T-04 (T157): o clique no nome abre a linha: "Não é peça nova?" e "Já existe: escolher a peça", que abre a busca
        # com a descrição. O Enter ficou para passar ao próximo nome.
        clicar_obj(r, "nomeLinha2")
        placar.ok("T-03: o clique no nome de outra linha deixa o foco nele", foco(r.textos()) == "nomeLinha2",
                  f"foco={foco(r.textos())!r}")
        placar.ok("T-04: a linha aberta pergunta \"Não é peça nova?\"",
                  r.esperar(lambda: r.tem("Não é peça nova?"), 4), r.foto("-acoes"))
        placar.ok("T-04: \"Já existe: escolher a peça\" está lá",
                  r.tem("Já existe: escolher a peça") and clicar_obj(r, "jaExisteLinha2"))
        time.sleep(1)
        # ESCP (T024c da Beta): a janelinha diz de qual item da nota é a busca, com o código do fornecedor; antes
        # ela mostrava "Na nota: <id interno da pendência>".
        notas = [re.sub(r"\s+", " ", t).strip() for _, _, t in r.textos() if t.startswith("Na nota:")]
        certa = [n for n in notas if re.fullmatch(r"Na nota: PECA NOVA TABELA (\d) · cód\. NOVA-N\1 ?0", n)]
        placar.ok("T-04: a busca diz o item da nota com o código do fornecedor (\"Na nota: … · cód. …\")",
                  r.tem("Qual é a peça?") and len(certa) == 1, f"{notas} {r.foto('-busca')}")
        placar.ok("T-04: a busca abre com a primeira palavra da descrição (\"peca\")", r.tem_igual("peca"))
        tecla("Escape")
        time.sleep(0.8)
        # T-03: Ctrl+Enter cadastra as marcadas (5: uma das iguais ficou desmarcada).
        clicar_obj(r, "nomeLinha0")
        tecla("ctrl+Return")
        placar.ok("T-03: o Ctrl+Enter cadastra as 5 marcadas",
                  esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 5, 15), r.foto("-cadastrou"))
        placar.ok("T-03: o nome mudado foi gravado", um(pasta, "SELECT COUNT(*) FROM produto WHERE nome LIKE '% A'") == 1)
        placar.ok("T-03: a desmarcada continua pendente", pendentes(pasta) == 1)
    finally:
        r.fechar()


def clicar_pilula(r, texto):
    """Clica na pílula com esse texto: as pílulas ficam acima da lista, então vale o texto mais alto (o nome do
    fornecedor também pode aparecer nas linhas)."""
    alvos = [(x, y) for x, y, t in r.textos_para_clicar() if t.strip() == texto]
    if not alvos:
        return False
    x, y = min(alvos, key=lambda p: p[1])
    r.clicar_em(x, y)
    time.sleep(0.8)
    return True


def cen_filtro_guarda(placar, fotos, raiz):
    """T039 C1: trocar o filtro de fornecedor na página das novas não perde as decisões das linhas fora dele."""
    pasta = loja(raiz, "filtro-guarda")
    sql = "".join(sql_pendencia(f"f{i}", f"FORN-G{i}0", f"PECA DO FORNECEDOR {i}") for i in range(3))
    sql += "".join(sql_pendencia(f"o{i}", f"OUTR-G{i}0", f"PECA DO OUTRO {i}", doc=DOC_OUTRO, nome=NOME_OUTRO)
                   for i in range(2))
    por_fora(pasta, sql)
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-filtro")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" and x["total"] == 5 else None)(modelo(r.textos())), 6)
        conferir(placar, "C1", "a página das novas com as 5 linhas", bool(m), r.foto("-novas"))
        conferir(placar, "C1", "a pílula do outro fornecedor filtra (2 linhas)",
                 clicar_pilula(r, f"{NOME_OUTRO} · 2") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 2, 6),
                 r.foto("-outro"))
        clicar_obj(r, "caixaLinha0")
        clicar_obj(r, "caixaLinha1")
        conferir(placar, "C1", "as 2 linhas do outro desmarcadas",
                 esperar(lambda: (modelo(r.textos()) or {}).get("desmarcadas") == 2, 4), r.foto("-desmarcou"))
        # Passa pelo outro fornecedor (as 2 desmarcadas ficam fora da lista carregada) antes de voltar ao "Todos":
        # é nessa recarga que a decisão de quem está fora do filtro se perdia. As pílulas trazem a conta de cada um, e com um
        # fornecedor escolhido as outras continuam à vista (T157).
        conferir(placar, "C1", "\"Todos\" depois do outro (5 linhas)",
                 clicar_pilula(r, "Todos · 5") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 5, 6),
                 r.foto("-todos1"))
        conferir(placar, "C1", "a pílula do primeiro fornecedor filtra (3 linhas)",
                 clicar_pilula(r, f"{NOME_FORN} · 3") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 3, 6),
                 r.foto("-primeiro"))
        conferir(placar, "C1", "\"Todos\" volta às 5 linhas",
                 clicar_pilula(r, "Todos · 5") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 5, 6),
                 r.foto("-todos"))
        m = modelo(r.textos()) or {}
        conferir(placar, "C1", "depois de trocar o filtro, as 2 continuam desmarcadas (3 marcadas)",
                 m.get("desmarcadas") == 2 and m.get("marcadas") == 3, f"{m} {r.foto('-guardou')}")
        clicar_obj(r, "nomeLinha0")
        tecla("ctrl+Return")
        conferir(placar, "C1", "o Ctrl+Enter cadastra só as 3 marcadas",
                 esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 3, 15), r.foto("-cadastrou"))
        conferir(placar, "C1", "as 2 desmarcadas do outro continuam pendentes", pendentes(pasta) == 2)
    finally:
        r.fechar()


def trabalhos_abertos(pasta):
    return um(pasta, "SELECT COUNT(*) FROM trabalho WHERE tipo = 'pendencias_xml' AND situacao = 'aberto'")


def cen_filtro_cadastra(placar, fotos, raiz):
    """T039, parecer 2, I2 e I4: com o filtro de um fornecedor ligado, o Cadastrar leva só as linhas dele (a decisão
    guardada do outro não vai no pedido, que o núcleo recusaria como lista mudada) e a decisão do outro continua
    guardada, também quando o fornecedor filtrado acaba. Reaberto, o assistente traz a decisão do outro de volta."""
    pasta = loja(raiz, "filtro-cadastra")
    sql = "".join(sql_pendencia(f"k{i}", f"FORN-K{i}0", f"PECA FILTRADA {i}") for i in range(3))
    sql += "".join(sql_pendencia(f"q{i}", f"OUTR-K{i}0", f"PECA DO OUTRO K{i}", doc=DOC_OUTRO, nome=NOME_OUTRO)
                   for i in range(2))
    por_fora(pasta, sql)
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-filtro-cadastra")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("total") == 5, 6)
        conferir(placar, "P2-I2", "a pílula do outro fornecedor filtra (2 linhas)",
                 clicar_pilula(r, f"{NOME_OUTRO} · 2") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 2, 6),
                 r.foto("-outro"))
        clicar_obj(r, "caixaLinha0")
        conferir(placar, "P2-I2", "uma linha do outro desmarcada",
                 esperar(lambda: (modelo(r.textos()) or {}).get("desmarcadas") == 1, 4), r.foto("-desmarcou"))
        conferir(placar, "P2-I2", "\"Todos\" e depois o primeiro fornecedor (3 linhas, nenhuma desmarcada)",
                 clicar_pilula(r, "Todos · 5") and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 5, 6)
                 and clicar_pilula(r, f"{NOME_FORN} · 3")
                 and esperar(lambda: (lambda m: m.get("total") == 3 and m.get("desmarcadas") == 0)(modelo(r.textos()) or {}), 6),
                 r.foto("-primeiro"))
        clicar_obj(r, "botaoCadastrar")
        conferir(placar, "P2-I2", "com o filtro ligado, o Cadastrar grava as 3 do fornecedor",
                 esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 3, 15), r.foto("-cadastrou"))
        conferir(placar, "P2-I2", "as 2 do outro continuam pendentes", pendentes(pasta) == 2)
        # O fornecedor filtrado acabou; a decisão do outro segura o trabalho guardado (I4).
        time.sleep(3.5)
        conferir(placar, "P2-I4", "o trabalho com a decisão do outro continua guardado",
                 trabalhos_abertos(pasta) == 1, f"abertos={trabalhos_abertos(pasta)} {r.foto('-guardado')}")
    finally:
        matar(r)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-filtro-cadastra-2")
    try:
        r.entrar("Ana")
        conferir(placar, "P2-I4", "reaberto, a frase do trabalho em andamento",
                 r.esperar(lambda: r.tem("Você tinha um trabalho em andamento aqui"), 10), r.foto("-volta"))
        m = esperar(lambda: (lambda x: x if x and x["pagina"] in ("triagem", "novas", "fim") else None)(modelo(r.textos())), 10)
        if m and m["pagina"] != "novas":
            if m["pagina"] == "fim":
                tecla("Escape")
                esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "triagem", 6)
            clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 6) or {}
        conferir(placar, "P2-I4", "as 2 linhas do outro, com a desmarcada de volta",
                 m.get("total") == 2 and m.get("desmarcadas") == 1, f"{m} {r.foto('-desmarcada')}")
    finally:
        r.fechar()


def cen_desmarcada_fica(placar, fotos, raiz):
    """T039, parecer 2, M9: depois do Cadastrar, a linha que a pessoa desmarcou continua pendente E desmarcada; não
    volta marcada (o próximo Cadastrar ou o Ctrl+Enter gravaria o que ela decidiu deixar de fora)."""
    pasta = loja(raiz, "desmarcada-fica")
    por_fora(pasta, "".join(sql_pendencia(f"m{i}", f"FICA-M{i}0", f"PECA DA MARCA {i}") for i in range(3)))
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-desmarcada-fica")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("total") == 3, 6)
        clicar_obj(r, "caixaLinha0")
        conferir(placar, "P2-M9", "uma das 3 desmarcada",
                 esperar(lambda: (modelo(r.textos()) or {}).get("desmarcadas") == 1, 4), r.foto("-desmarcou"))
        clicar_obj(r, "botaoCadastrar")
        conferir(placar, "P2-M9", "o Cadastrar grava só as 2 marcadas",
                 esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 2, 15), r.foto("-cadastrou"))
        conferir(placar, "P2-M9", "a desmarcada continua pendente", pendentes(pasta) == 1)
        m = esperar(lambda: (lambda x: x if x and x["pagina"] in ("triagem", "novas") else None)(modelo(r.textos())), 8)
        if m and m["pagina"] == "triagem":
            clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" and x["total"] == 1 else None)(modelo(r.textos())), 8) or {}
        conferir(placar, "P2-M9", "a que sobrou continua desmarcada (não volta marcada)",
                 m.get("desmarcadas") == 1 and m.get("marcadas") == 0, f"{m} {r.foto('-sobrou')}")
    finally:
        r.fechar()


def cen_duplicidade_nucleo(placar, fotos, raiz):
    """T-18. Os nomes editados diferem. Só o núcleo identifica as descrições originais duplicadas."""
    pasta = loja(raiz, "duplicidade-nucleo")
    por_fora(pasta, sql_pendencia("a", "DUP-A01", "PECA DO PAR")
             + sql_pendencia("b", "DUP-B02", "PECA DO PAR"))
    antes = um(pasta, "SELECT COUNT(*) FROM produto")
    estado = {"nomes": {"a": "PECA EDITADA A", "b": "PECA EDITADA B"}, "vistas": ["a", "b"]}
    r = abrir(placar, pasta, TELA_ASSISTENTE, {"rascunhoRecuperado": {"estado": estado}}, fotos, "t018-par")
    try:
        r.entrar("Ana")
        if not placar.ok("T-18: abriu a lista com duas edições sem conflito local",
                         pronto(r) and clicar_obj(r, "botaoRevisarNovas")
                         and esperar(lambda: (modelo(r.textos()) or {}).get("mudados") == 2)
                         and not geos(r.textos(), "problemaLinha"), r.foto("-antes")):
            return
        clicar_obj(r, "botaoCadastrar")
        chegou = esperar(lambda: foco(r.textos()) == "nomeLinha1", 6)
        t = r.textos()
        placar.ok("T-18: a recusa do núcleo mostra as duas linhas e não grava",
                  chegou and len(geos(t, "problemaLinha")) == 2 and tem_texto(t, "Falta conferir 2 linhas")
                  and all(tem_texto(t, "a de PECA EDITADA " + letra + " parecem") for letra in "AB")
                  and pendentes(pasta) == 2 and lotes(pasta) == 0
                  and um(pasta, "SELECT COUNT(*) FROM produto") == antes, r.foto("-recusa"))
        # O foco foi à segunda linha, e com o vão dos avisos aberto a caixa da primeira fica debaixo do cabeçalho da lista.
        linha_a_vista(r, "caixaLinha0")
        clicar_obj(r, "caixaLinha0")
        t = r.textos()
        liberou = ((modelo(t) or {}).get("marcadas") == 1 and not geos(t, "problemaLinha")
                   and tem_texto(t, "Cadastrar a peça"))
        if not placar.ok("T-18: desmarcar a primeira libera a segunda", liberou, r.foto("-uma")):
            return
        clicar_obj(r, "botaoCadastrar")
        placar.ok("T-18: grava só a segunda, com o nome editado e a primeira pendente",
                  esperar(lambda: lotes(pasta) == 1 and pendentes(pasta) == 1)
                  and um(pasta, "SELECT situacao FROM xml_pendencia_identificacao WHERE id='a'") == "pendente"
                  and um(pasta, "SELECT COUNT(*) FROM produto") == antes + 1
                  and um(pasta, "SELECT COUNT(*) FROM produto WHERE nome='PECA EDITADA B'") == 1, r.foto("-gravou"))
    finally:
        r.fechar()


def cen_nome_vazio(placar, fotos, raiz):
    """T-NV: o nome apagado numa linha das novas (D29) não grava nada e diz o que falta, na própria linha."""
    pasta = loja(raiz, "nome-vazio")
    por_fora(pasta, "".join(sql_pendencia(f"v{i}", f"NOVA-NV{i}", f"PECA DO NOME VAZIO {i}") for i in range(2)))
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-nome-vazio")
    try:
        r.entrar("Ana")
        conferir(placar, "T-NV", "o assistente abre", pronto(r), r.foto("-triagem"))
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 6)
        conferir(placar, "T-NV", "a página das novas, com as 2 marcadas e sem problema",
                 m and m["marcadas"] == 2 and not geos(r.textos(), "problemaLinha"), r.foto("-novas"))
        clicar_obj(r, "nomeLinha0")
        tecla("ctrl+a")
        tecla("BackSpace")
        t = esperar(lambda: (lambda x: x if geo(x, "problemaLinha0") else None)(r.textos()), 4)
        conferir(placar, "T-NV", f"o nome vazio mostra \"{AVISO_NOME_VAZIO}\" na própria linha",
                 bool(t) and tem_texto(t, AVISO_NOME_VAZIO), r.foto("-vazio"))
        conferir(placar, "T-NV", "só a linha apagada tem o problema", bool(t) and not geo(t, "problemaLinha1"))
        conferir(placar, "T-NV", "o botão diz \"Falta conferir 1 linha\"", bool(t) and tem_texto(t, "Falta conferir 1 linha"))
        clicar_obj(r, "botaoCadastrar")
        time.sleep(1.5)
        conferir(placar, "T-NV", "o Cadastrar com o nome vazio não grava nada",
                 pendentes(pasta) == 2 and lotes(pasta) == 0
                 and um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas, r.foto("-nada"))
        conferir(placar, "T-NV", "o Cadastrar leva o foco ao nome vazio", foco(r.textos()) == "nomeLinha0")
        clicar_obj(r, "nomeLinha0")
        digitar("PECA COM NOME DE VOLTA")
        conferir(placar, "T-NV", "escrever um nome tira o aviso da linha",
                 esperar(lambda: not geo(r.textos(), "problemaLinha0"), 4), r.foto("-volta"))
    finally:
        r.fechar()


def cen_aviso_inicio(placar, fotos, raiz):
    """T-AI: o aviso `xml_pendencias` do Início abre o assistente (D22, contrato §8)."""
    pasta = loja(raiz, "aviso-inicio")
    por_fora(pasta, "".join(sql_pendencia(f"a{i}", f"NOVA-AI{i}", f"PECA DO AVISO {i}") for i in range(2)))
    r = abrir(placar, pasta, "TelaInicio", {}, fotos, "t038-aviso-inicio")
    try:
        r.entrar("Ana")
        conferir(placar, "T-AI", "o Início mostra \"2 itens de XML esperam virar peça.\"",
                 r.esperar(lambda: r.tem("2 itens de XML esperam virar peça."), 10), r.foto("-aviso"))
        t = r.esperar_vao(lambda x: pilula_no_vao(x, "2 itens de XML esperam virar peça.") == "")
        conferir(placar, "T-AI", "ele está no vão, inteiro",
                 pilula_no_vao(t, "2 itens de XML esperam virar peça.") == "",
                 pilula_no_vao(t, "2 itens de XML esperam virar peça."))
        conferir(placar, "T-AI", f"o aviso tem \"{ACAO_AVISO}\"", r.tem(ACAO_AVISO))
        antes = pilha(r.textos())
        r.clicar(ACAO_AVISO)
        conferir(placar, "T-AI", "o clique abre o assistente na triagem",
                 pronto(r) and (modelo(r.textos()) or {}).get("pagina") == "triagem", r.foto("-assistente"))
        t = r.textos()
        conferir(placar, "T-AI", "a tela aberta é o TelaPendenciasXml (com o cartão das 2 peças novas)",
                 bool(geo(t, "telaPendenciasXml")) and bool(geo(t, "cartaoNovas")) and monte(t, "Novas", 2, "peças novas"))
        conferir(placar, "T-AI", "o assistente entrou na pilha (uma tela a mais)",
                 antes >= 0 and pilha(t) == antes + 1, f"antes {antes}, agora {pilha(t)}")
        tecla("Escape")
        conferir(placar, "T-AI", "o Esc volta ao Início",
                 antes >= 0 and esperar(lambda: pilha(r.textos()) == antes, 5), r.foto("-volta"))
        corpo = "2 itens de XML esperam virar peça."
        conferir(placar, "T-AI", "clicar no texto pausa o aviso e mantém o botão do assistente",
                 r.clicar(corpo) and esperar(lambda: not r.tem(corpo) and geo(r.textos(), "assistenteXmlInicio"), 6),
                 r.foto("-pausa"))
        conferir(placar, "T-AI", "a pílula fixa abre o mesmo assistente sem resolver por conta própria",
                 clicar_obj(r, "assistenteXmlInicio") and pronto(r) and monte(r.textos(), "Novas", 2, "peças novas"),
                 r.foto("-reaberto"))
        tecla("Escape")
        conferir(placar, "T-AI", "ao voltar, a pausa e o botão permanecem",
                 esperar(lambda: pilha(r.textos()) == antes and geo(r.textos(), "assistenteXmlInicio"), 6),
                 r.foto("-volta-pausa"))
    finally:
        r.fechar()


def cen_descartes(placar, fotos, raiz):
    """T-05 e T-08 (Bia, operadora: o descarte pede o gerente)."""
    pasta = loja(raiz, "descartes")
    sql = "".join(sql_pendencia(f"n{i}", f"NOVA-D{i}0", f"PECA PARA DESCARTE {i}") for i in range(4))
    sql += sql_pendencia("z0", "CUSTO-ZERO", "PECA SEM CUSTO NO XML", valor=0)
    por_fora(pasta, sql)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-descartes")
    try:
        r.entrar("Bia")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        for i in (0, 1):
            clicar_obj(r, f"nomeLinha{i}")
            placar.ok(f"T-05: o clique no nome da linha {i} deixa o foco nele", foco(r.textos()) == f"nomeLinha{i}",
                      f"foco={foco(r.textos())!r}")
            r.esperar(lambda: geo(r.textos(), f"descartarLinha{i}") is not None, 4)
            clicar_obj(r, f"descartarLinha{i}")
            placar.ok(f"T-05: a linha {i} diz que foi descartada",
                      r.esperar(lambda: geo(r.textos(), f"decisaoLinha{i}") is not None, 4), r.foto(f"-descartou{i}"))
        t = r.textos()
        placar.ok("T-05: o aviso do gerente para descartar 2 itens",
                  geo(t, "avisoDescarte") and tem_texto(t, "Para descartar 2 itens, um gerente precisa confirmar."),
                  r.foto("-aviso"))
        antes = pendentes(pasta)
        # O primeiro guardado abre o vão entre a leitura do botão e o clique. Durante o movimento o clique não vale.
        r.esperar_vao(lambda t: tem_texto(t, "Guardado às"), 8)

        def pedir_senha():
            if not clicar_obj(r, "botaoCadastrar"):
                return False
            # O núcleo ainda pode estar em "Cadastrando". Só digitar depois de abrir e focar o pedido.
            def pronto(tx):
                return _senha_do_gerente(tx) and no_cartao_do_vao(tx, PEDIDO_SENHA)
            return pronto(r.esperar_vao(pronto, 40))

        if not placar.ok("T-05: o Cadastrar pede a senha do gerente", pedir_senha(), r.foto("-senha")):
            return
        tecla("Escape")
        voltou = r.esperar(lambda: not r.tem(PEDIDO_SENHA) and geo(r.textos(), "botaoCadastrar"))
        if not placar.ok("T-05: sem a senha, nada muda", voltou and pendentes(pasta) == antes == 5
                         and lotes(pasta) == 0, r.foto("-semsenha")):
            return
        if not placar.ok("T-05: ao tentar de novo, o pedido reabre no vão", pedir_senha(), r.foto("-reabriu")):
            return
        digitar(SENHA["Ana"])
        tecla("Return")
        gravou = esperar(lambda: pendentes(pasta) == 0, 15)
        placar.ok("T-05: com a senha, as 3 cadastradas e as 2 descartadas", gravou and lotes(pasta) == 1
                  and um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'descartada'") == 2
                  and um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE situacao = 'resolvida'"
                                " AND produto_id IS NOT NULL") == 3, r.foto("-gravou"))
        placar.ok("T-05: a senha do gerente foi pedida uma vez só", not r.tem(PEDIDO_SENHA), r.foto("-umavez"))
        # T-08: o Fim.
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "fim" else None)(modelo(r.textos())), 8)
        t = r.textos()
        placar.ok("T-08: o Fim abre depois do último lote", m, r.foto("-fim"))
        placar.ok("T-08: o título \"Pronto: as 5 pendências foram resolvidas.\"",
                  tem_texto(t, "Pronto: as 5 pendências foram resolvidas."))
        placar.ok("T-08: o quinto número \"2 descartadas\"", tem_texto(t, "2 descartadas"))
        placar.ok("T-08: a frase do \"Não lançar\"", tem_texto(t, "Não lançar"))
        placar.ok("T-08: só a peça nova sem custo aparece sem preço de revenda", geo(t, "botaoPrecoAberto")
                  and tem_texto(t, "1 peça nova ainda não tem preço de revenda."))
        clicar_obj(r, "botaoPrecoAberto")
        placar.ok("T-08: a lista das peças sem preço traz só a sem custo (as outras nascem com o lucro sugerido)",
                  r.tem("PECA SEM CUSTO NO XML") and not any(r.tem(f"PECA PARA DESCARTE {i}") for i in range(4)),
                  r.foto("-precoaberto"))
        # T039 M3: a peça deixa de ter preço aberto fora daqui; de volta da ficha dela, a lista é lida de novo.
        rotulo = next((s for s in textos_visiveis(r.textos()) if s.endswith("PECA SEM CUSTO NO XML")), "")
        por_fora(pasta, "UPDATE produto SET preco_aberto = 0 WHERE preco_aberto = 1;")
        fundo = pilha(r.textos())
        abriu = bool(rotulo) and fundo >= 0 and r.clicar(rotulo) and esperar(lambda: pilha(r.textos()) > fundo, 6)
        tecla("Escape")
        voltou = bool(abriu) and esperar(lambda: pilha(r.textos()) == fundo, 6)
        conferir(placar, "M3", "de volta da ficha, a peça que deixou o preço aberto sai da lista",
                 voltou and esperar(lambda: geo(r.textos(), "botaoPrecoAberto")
                                    and not r.tem("PECA SEM CUSTO NO XML"), 6), r.foto("-m3"))
        placar.ok("T-08: \"Abrir Compras\" abre Compras com \"Prontas para lançar\"",
                  clicar_obj(r, "botaoAbrirCompras") and r.esperar(lambda: r.tem("Prontas para lançar"), 6),
                  r.foto("-compras"))
    finally:
        r.fechar()


def cen_descarte_desmarcado(placar, fotos, raiz):
    """M7 (T039): a operadora descarta uma linha e depois a desmarca. O Cadastrar não pede a senha do gerente, porque
    nada é descartado, e a linha desmarcada continua pendente."""
    pasta = loja(raiz, "descarte-desmarcado")
    sql = "".join(sql_pendencia(f"m{i}", f"NOVA-M{i}0", f"PECA DESMARCADA {i}") for i in range(3))
    por_fora(pasta, sql)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-descarte-desmarcado")
    try:
        r.entrar("Bia")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        clicar_obj(r, "nomeLinha0")
        r.esperar(lambda: geo(r.textos(), "descartarLinha0") is not None, 4)
        clicar_obj(r, "descartarLinha0")
        conferir(placar, "M7", "o descarte da linha 0 mostra o aviso do gerente", geo(r.textos(), "avisoDescarte"),
                 r.foto("-descartada"))
        clicar_obj(r, "caixaLinha0")
        m = esperar(lambda: (lambda x: x if x and x["desmarcadas"] == 1 else None)(modelo(r.textos())), 4)
        conferir(placar, "M7", "a linha 0 desmarcada", m, r.foto("-desmarcada"))
        conferir(placar, "M7", "sem descarte marcado, o aviso do gerente sai", not geo(r.textos(), "avisoDescarte"))
        clicar_obj(r, "botaoCadastrar")
        gravou = esperar(lambda: pendentes(pasta) == 1, 10)
        conferir(placar, "M7", "o Cadastrar grava as 2 marcadas sem pedir a senha do gerente",
                 gravou and not r.tem(PEDIDO_SENHA), r.foto("-cadastrou"))
        if r.tem(PEDIDO_SENHA):
            tecla("Escape")
        conferir(placar, "M7", "a linha desmarcada continua pendente",
                 um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE id = 'm0' AND situacao = 'pendente'") == 1)
    finally:
        r.fechar()


def cen_foco_sem_marcadas(placar, fotos, raiz):
    """M5 (T039): com as linhas todas desmarcadas o Cadastrar fica apagado e não grava nada (T157: ele não some, para
    nada pular de lugar); o Tab da última linha passa pelos botões dela e vai ao "Deixar para depois", não ao apagado."""
    pasta = loja(raiz, "foco-sem-marcadas")
    por_fora(pasta, "".join(sql_pendencia(f"f{i}", f"NOVA-F{i}0", f"PECA DO FOCO {i}") for i in range(2)))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-foco-sem-marcadas")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        clicar_obj(r, "caixaLinha0")
        esperar(lambda: (modelo(r.textos()) or {}).get("desmarcadas") == 1, 4)
        clicar_obj(r, "caixaLinha1")
        m = esperar(lambda: (lambda x: x if x and x["desmarcadas"] == 2 else None)(modelo(r.textos())), 4)
        conferir(placar, "M5", "as 2 desmarcadas", bool(m), r.foto("-desmarcadas"))
        apagado = clicar_obj(r, "botaoCadastrar")
        time.sleep(1.5)
        m = modelo(r.textos()) or {}
        conferir(placar, "M5", "o Cadastrar apagado não grava nada nem sai da página",
                 apagado and lotes(pasta) == 0 and pendentes(pasta) == 2 and m.get("pagina") == "novas", f"{m} {r.foto('-apagado')}")
        clicar_obj(r, "nomeLinha1")
        esperar(lambda: foco(r.textos()) == "nomeLinha1", 4)
        for botao in ("jaExisteLinha1", "descartarLinha1"):
            tecla("Tab")
            conferir(placar, "M5", f"o Tab passa pelos botões da linha aberta ({botao})",
                     esperar(lambda: foco(r.textos()) == botao, 4), f"foco={foco(r.textos())!r}")
        tecla("Tab")
        # Parecer 2, M2: o foco vai ao "Deixar para depois" (na última linha, o Tab nunca chegava a ele).
        conferir(placar, "M5", "o Tab do fim da última linha leva ao \"Deixar para depois\"",
                 esperar(lambda: foco(r.textos()) == "botaoDepois", 4), f"foco={foco(r.textos())!r}; {r.foto('-tab')}")
    finally:
        r.fechar()


def cen_fim_desfeito(placar, fotos, raiz):
    """M4 (T039): cadastrar 2, desfazer o lote e cadastrar as 2 de novo na mesma sessão. O Fim diz "2 cadastradas
    em lote", e não 4: o lote desfeito sai dos números."""
    pasta = loja(raiz, "fim-desfeito")
    por_fora(pasta, "".join(sql_pendencia(f"w{i}", f"NOVA-W{i}0", f"PECA REFEITA {i}") for i in range(2)))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-fim-desfeito")
    no_fim = lambda: esperar(lambda: (lambda x: x if x and x["pagina"] == "fim" else None)(modelo(r.textos())), 10)
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        clicar_obj(r, "botaoCadastrar")
        conferir(placar, "M4", "o 1º lote leva ao Fim com \"2 cadastradas em lote\"",
                 no_fim() and tem_texto(r.textos(), "2 cadastradas em lote"), r.foto("-fim1"))
        # O guardado sai 2 s depois da última mudança. Com o trabalho acabado, não há mais o que guardar: nenhum aviso abre
        # o vão em cima do Fim, e nada fica nos Rascunhos.
        time.sleep(3)
        conferir(placar, "M4", "no Fim, o trabalho acabado não é mais guardado (sem \"Guardado às\" nem rascunho)",
                 not tem_texto(r.textos(), "Guardado às") and trabalhos_abertos(pasta) == 0, r.foto("-fim-guardado"))
        r.fechar_avisos()
        clicar_obj(r, "botaoVerFeitoFim")
        # O "Ver o que foi feito" abre a lista dos lotes; o Desfazer fica dentro do lote (como no T-09).
        conferir(placar, "M4", "\"Ver o que foi feito\" abre a lista dos lotes",
                 r.esperar(lambda: geo(r.textos(), "lote0") is not None, 6), r.foto("-lotes"))
        clicar_obj(r, "lote0")
        r.esperar(lambda: geo(r.textos(), "botaoDesfazerLote") is not None, 6)
        clicar_obj(r, "botaoDesfazerLote")
        r.esperar(lambda: r.tem("Desfazer este lote?"), 5)
        clicar_ao_lado_de(r, "Desfazer")
        conferir(placar, "M4", "o lote foi desfeito e as 2 voltaram às pendências",
                 esperar(lambda: lotes(pasta, "desfeito") == 1 and pendentes(pasta) == 2, 10), r.foto("-desfeito"))
        # Um Esc fecha o lote (volta à lista), outro volta à triagem.
        tecla("Escape")
        r.esperar(lambda: geo(r.textos(), "botaoDesfazerLote") is None and geo(r.textos(), "lote0") is not None, 5)
        tecla("Escape")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "triagem", 6)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        clicar_obj(r, "botaoCadastrar")
        conferir(placar, "M4", "o 2º lote leva ao Fim",
                 no_fim() and pendentes(pasta) == 0, r.foto("-fim2"))
        t = r.textos()
        conferir(placar, "M4", "o Fim diz \"2 cadastradas em lote\" e não 4",
                 tem_texto(t, "2 cadastradas em lote") and not tem_texto(t, "4 cadastradas em lote"), r.foto("-numeros"))
    finally:
        r.fechar()


def cen_escolhas(placar, fotos, raiz):
    """T-06 e T-07: 4 escolhas iguais (código fraco, sem candidatas)."""
    pasta = loja(raiz, "escolhas")
    sql = "".join(sql_pendencia(f"e{i}", f"Q{i}", f"PECA DE CODIGO FRACO {i}", "codigo_fraco_sem_gtin") for i in range(4))
    por_fora(pasta, sql)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-escolhas")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoComecarEscolhas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "escolhas" else None)(modelo(r.textos())), 6)
        placar.ok("T-06: a página das escolhas abre com a pergunta", m and geo(r.textos(), "perguntaEscolha"), r.foto("-1"))
        tecla("Return")
        placar.ok("T-06: Enter sem opção pede \"Escolha uma opção (1, 2 ou 3)\"",
                  r.tem("Escolha uma opção (1, 2 ou 3)"), r.foto("-semopcao"))
        placar.ok("T-06: nada gravado ainda", lotes(pasta) == 0)
        # A tecla 1 ("Escolher a peça") abre a busca por desenho (marcarOpcao); a 2 ("Cadastrar como nova") só marca.
        tecla("2")
        placar.ok("T-06: a tecla 2 marca a segunda opção (o pedido some)", not r.tem("Escolha uma opção (1, 2 ou 3)"))
        placar.ok("T-06: marcar não grava", lotes(pasta) == 0)
        # "Pular" leva à seguinte sem gravar; "Anterior" volta.
        primeira = [d for d in ("PECA DE CODIGO FRACO 0", "PECA DE CODIGO FRACO 1") if r.tem(d)]
        clicar_obj(r, "botaoPular")
        segunda = [d for d in ("PECA DE CODIGO FRACO 0", "PECA DE CODIGO FRACO 1", "PECA DE CODIGO FRACO 2") if r.tem(d)]
        placar.ok("T-06: \"Pular por enquanto\" vai à seguinte sem gravar",
                  lotes(pasta) == 0 and primeira and segunda and primeira != segunda, r.foto("-pular"))
        clicar_obj(r, "botaoAnterior")
        placar.ok("T-06: \"Anterior\" volta à escolha de antes",
                  primeira and all(r.tem(d) for d in primeira), r.foto("-anterior"))
        tecla("1")
        abriu = r.esperar(lambda: r.tem("Qual é a peça?"), 4)
        placar.ok("T-06: a tecla 1 abre a busca \"Qual é a peça?\"", abriu, r.foto("-busca"))
        if abriu:
            tecla("Escape")
            r.esperar(lambda: not r.tem("Qual é a peça?"), 4)
        # T-07: "Fazer o mesmo nos outros N iguais".
        tecla("2")
        t = r.textos()
        placar.ok("T-07: a caixa \"Fazer o mesmo nos outros\" aparece", geo(t, "fazerNosIguais"), r.foto("-iguais"))
        clicar_obj(r, "fazerNosIguais")
        tecla("Return")
        placar.ok("T-07: a pergunta mostra \"Fazer nos N\" e \"Só neste\"",
                  r.esperar(lambda: geo(r.textos(), "botaoFazerNosN") and geo(r.textos(), "botaoSoNeste"), 4),
                  r.foto("-grupo"))
        clicar_obj(r, "botaoSoNeste")
        placar.ok("T-07: \"Só neste\" grava um só", esperar(lambda: pendentes(pasta) == 3, 8), r.foto("-soneste"))
        placar.ok("T-06: avançar gravou um lote de escolhas",
                  um(pasta, "SELECT COUNT(*) FROM xml_lote WHERE tipo = 'escolhas'") == 1)
    finally:
        r.fechar()


def cen_escolha_textos(placar, fotos, raiz):
    """T-06b: a escolha com candidata mostra o código e o nome da peça e os códigos de barras do XML em texto.
    A triagem manda as candidatas como ids (texto) e o XML os códigos de barras como { codigo, tipo, origem }: lidos
    como objetos, a tela mostrava "undefined · undefined" e "[object Object]" (foto 5-6-pendencias-3 da t038b)."""
    pasta = loja(raiz, "escolha-textos")
    pid, codigo, nome = ler(pasta, "SELECT id, codigo, nome FROM produto WHERE ativo = 1 ORDER BY nome LIMIT 1")[0]
    gtins = '[{"codigo":"7891234567895","tipo":"comercial","origem":"cEAN"}]'
    # O código ZZ-77 já é desta peça (vínculo do fornecedor) e a nota disse "codigo_de_outra_peca": Escolha com ela.
    por_fora(pasta, f"INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator,"
                    f" atualizado_em) SELECT id, 'zz77', 'ZZ-77', '{pid}', 1000, '{AGORA}' FROM pessoa"
                    f" WHERE documento = '{DOC_FORN}';"
                    + sql_pendencia("ot1", "ZZ-77", "PECA COM CODIGO DE OUTRA", "codigo_de_outra_peca",
                                    candidatos=f'["{pid}"]', gtins=gtins))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-escolha-textos")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoComecarEscolhas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "escolhas" else None)(modelo(r.textos())), 6)
        t = r.textos()
        vis = " ".join(textos_visiveis(t))
        f = r.foto("-1")
        placar.ok("T-06b: a escolha abre", bool(m) and geo(t, "perguntaEscolha"), f)
        placar.ok("T-06b: nenhum \"[object Object]\" nem \"undefined\" na escolha",
                  bool(m) and "object object" not in vis.lower() and "undefined" not in vis.lower(), f)
        placar.ok("T-06b: o código de barras do XML aparece em texto", "7891234567895" in vis, f)
        placar.ok("T-06b: a candidata aparece com o código e o nome da peça",
                  f"{codigo} · {nome}".lower() in vis.lower(), f)
    finally:
        r.fechar()


def cen_dois_gtins(placar, fotos, raiz):
    """T-06c (T039 I5): o item do XML traz dois códigos de barras e só o segundo é o da ficha da candidata: a
    comparação diz "igual" (antes juntava "A,B" e comparava com o da ficha: "diferente")."""
    pasta = loja(raiz, "dois-gtins")
    pid = ler(pasta, "SELECT id FROM produto WHERE ativo = 1 ORDER BY nome LIMIT 1")[0][0]
    gtins = ('[{"codigo":"7890000000000","tipo":"comercial","origem":"cEAN"},'
             '{"codigo":"7891234567895","tipo":"comercial","origem":"cEANTrib"}]')
    por_fora(pasta, f"UPDATE produto SET codigo_barras = '7891234567895' WHERE id = '{pid}';"
                    + sql_pendencia("g2", "GG-22", "PECA COM DOIS CODIGOS", "codigo_de_outra_peca",
                                    candidatos=f'["{pid}"]', gtins=gtins))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-dois-gtins")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoComecarEscolhas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "escolhas" else None)(modelo(r.textos())), 6)
        t = r.textos()
        f = r.foto("-1")
        conferir(placar, "T-06c", "a escolha abre com os dois códigos de barras",
                 bool(m) and tem_texto(t, "7890000000000") and tem_texto(t, "7891234567895"), f)
        conferir(placar, "T-06c", "um dos dois bate com a ficha: \"Código de barras: igual\"",
                 tem_texto(t, "Código de barras: igual") and not tem_texto(t, "Código de barras: diferente"),
                 f"{[x for x in textos_visiveis(t) if x.startswith('Código de barras')]} {f}")
    finally:
        r.fechar()


def cen_iguais_fornecedor(placar, fotos, raiz):
    """N-21 (T039 I1): "Fazer o mesmo nos outros N iguais" só junta as escolhas do mesmo fornecedor (R1.9, D13).
    Duas do fornecedor e uma do outro, com o mesmo motivo e sem candidatas: "Fazer nos 2" grava as duas do
    fornecedor e a do outro continua pendente."""
    pasta = loja(raiz, "iguais-fornecedor")
    sql = "".join(sql_pendencia(f"a{i}", f"QA{i}", f"PECA FRACA FORN {i}", "codigo_fraco_sem_gtin") for i in range(2))
    sql += sql_pendencia("b0", "QB0", "PECA FRACA OUTRO 0", "codigo_fraco_sem_gtin", doc=DOC_OUTRO, nome=NOME_OUTRO)
    por_fora(pasta, sql)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-iguais")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoComecarEscolhas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "escolhas" else None)(modelo(r.textos())), 6)
        conferir(placar, "N-21", "a página das escolhas abre", bool(m), r.foto("-1"))
        # A ordem das escolhas não é fixa: se a primeira é a do outro fornecedor, "Pular" vai a uma do fornecedor.
        if r.tem("PECA FRACA OUTRO 0"):
            clicar_obj(r, "botaoPular")
            time.sleep(0.6)
        conferir(placar, "N-21", "a escolha à vista é do fornecedor", r.tem("PECA FRACA FORN") and
                 not r.tem("PECA FRACA OUTRO 0"), r.foto("-forn"))
        tecla("2")
        conferir(placar, "N-21", "a caixa \"Fazer o mesmo nos outros\" aparece",
                 clicar_obj(r, "fazerNosIguais"), r.foto("-caixa"))
        tecla("Return")
        conferir(placar, "N-21", "a pergunta oferece \"Fazer nos 2\" (só as do mesmo fornecedor)",
                 r.esperar(lambda: geo(r.textos(), "botaoFazerNosN") is not None, 4) and r.tem("Fazer nos 2")
                 and not r.tem("Fazer nos 3"), r.foto("-grupo"))
        clicar_obj(r, "botaoFazerNosN")
        conferir(placar, "N-21", "gravou as duas do fornecedor",
                 esperar(lambda: pendentes(pasta) == 1, 10), r.foto("-gravou"))
        conferir(placar, "N-21", "a do outro fornecedor continua pendente",
                 um(pasta, "SELECT COUNT(*) FROM xml_pendencia_identificacao WHERE id = 'b0' AND situacao = 'pendente'") == 1)
    finally:
        r.fechar()


def cen_iguais_candidatas_motivo(placar, fotos, raiz):
    """N-21, os casos que faltavam (T039 parecer 2, M1): "Fazer o mesmo nos outros" só junta as escolhas com as
    MESMAS candidatas e o MESMO motivo. Em cada loja: duas iguais e uma que difere só nas candidatas (loja 1) ou só
    no motivo (loja 2), todas do mesmo fornecedor. Qualquer que seja a primeira à vista, a caixa oferece no máximo
    "o outro igual", nunca "os outros 2 iguais" (que levaria a diferente junto, ligada a uma peça que ela não tem como
    candidata, ou respondida com a pergunta de outro motivo)."""
    # As candidatas são as da triagem de agora (o vínculo do fornecedor; o `candidatos_json` gravado não é lido): a
    # diferente leva a outra peça. O motivo "codigo_fraco_sem_gtin" fica da nota e as opções dele (buscar, nova,
    # descartar) não levam a peça: as ações saem iguais e só a comparação das candidatas separa a diferente. No caso do
    # motivo, as três ficam sem candidata e os dois motivos (ambos da nota, que a triagem mantém) têm as mesmas opções:
    # só a comparação do motivo separa. Na t039e o "possivel_duplicata_descricao" não chegava às escolhas (a triagem o
    # recalcula) e a sabotagem do motivo passava sem ser vista.
    casos = [
        ("candidatas", lambda p: [("c0", "codigo_fraco_sem_gtin", [p[0], p[1]]), ("c1", "codigo_fraco_sem_gtin", [p[0], p[1]]),
                                  ("c2", "codigo_fraco_sem_gtin", [p[0], p[2]])], "c2"),
        ("motivo", lambda p: [("m0", "codigo_de_outra_peca", [p[0]]), ("m1", "codigo_de_outra_peca", [p[0]]),
                              ("m2", "codigo_fraco_sem_gtin", [p[0]])], "m2"),
    ]
    for nome, monta, diferente in casos:
        pasta = loja(raiz, f"iguais-{nome}")
        p = produtos(pasta, 3)
        linhas = monta(p)
        sql = "".join(sql_pendencia(pid, f"IG-{pid.upper()}0", f"PECA IGUAL {pid.upper()}", motivo,
                                    candidatos="[" + ",".join(f'"{c}"' for c in cand) + "]")
                      for pid, motivo, cand in linhas)
        if nome == "candidatas":
            # A triagem nunca lê o `candidatos_json` gravado (as candidatas são as de agora): a candidata vem do vínculo
            # do fornecedor. As duas iguais levam à mesma peça (a última da lista) e a diferente, a outra (t039e: sem
            # o vínculo, as três chegavam sem candidata e a caixa dizia "nos outros 2").
            sql += "".join(f"INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator,"
                           f" atualizado_em) SELECT id, '{compactar(f'IG-{pid.upper()}0')}', 'IG-{pid.upper()}0',"
                           f" '{cand[-1]}', 1000, '{AGORA}' FROM pessoa WHERE documento = '{DOC_FORN}';"
                           for pid, _, cand in linhas)
        por_fora(pasta, sql)
        r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, f"t039-iguais-{nome}")
        try:
            r.entrar("Ana")
            pronto(r)
            clicar_obj(r, "botaoComecarEscolhas")
            m = esperar(lambda: (lambda x: x if x and x["pagina"] == "escolhas" else None)(modelo(r.textos())), 6)
            conferir(placar, "P2-M1", f"{nome}: a página das escolhas abre", bool(m), r.foto("-1"))
            time.sleep(0.8)
            t = r.textos()
            f = r.foto("-caixa")
            conferir(placar, "P2-M1", f"{nome}: as três estão nas escolhas (\"1 de 3\")",
                     any("1 de 3" in x.lower() for x in textos_visiveis(t)), f)
            e_a_diferente = tem_texto(t, f"PECA IGUAL {diferente.upper()}")
            if e_a_diferente:
                ok = geo(t, "fazerNosIguais") is None
                esperado = "a diferente à vista: nenhuma caixa de iguais"
            else:
                ok = tem_texto(t, "Fazer o mesmo no outro igual") and not tem_texto(t, "Fazer o mesmo nos outros 2 iguais")
                esperado = "uma das iguais à vista: \"Fazer o mesmo no outro igual\", não \"nos outros 2\""
            conferir(placar, "P2-M1", f"{nome}: {esperado}", ok,
                     f"{[x for x in textos_visiveis(t) if x.startswith('Fazer o mesmo')]} {f}")
        finally:
            r.fechar()


def cen_disputa(placar, fotos, raiz):
    """T-12 (T039 I3, R1.10): uma linha com a ligação do fornecedor em disputa entre caixas (um conflito aberto em
    `produto_fornecedor` que levava a outra peça). Os dois papéis podem abrir Duplicatas. Esc volta ao assistente."""
    pasta = loja(raiz, "disputa")
    p1, p2 = [x[0] for x in ler(pasta, "SELECT id FROM produto WHERE ativo = 1 ORDER BY nome LIMIT 2")]
    forn = f"(SELECT id FROM pessoa WHERE documento = '{DOC_FORN}')"
    por_fora(pasta, f"INSERT INTO produto_fornecedor (fornecedor_id, codigo_compacto, codigo, produto_id, fator,"
                    f" atualizado_em) VALUES ({forn}, 'dd01', 'DD-01', '{p1}', 1000, '{AGORA}');"
                    f"INSERT INTO sync_conflito (tabela, chave, ficou, perdeu, dispositivo, quando, dados_perdeu)"
                    f" VALUES ('produto_fornecedor', json_array({forn}, 'dd01'), 'a', 'b', 'outro-caixa', '{AGORA}',"
                    f" '{{\"produto_id\":\"{p2}\",\"fator\":1000}}');"
                    + sql_pendencia("dp", "DD-01", "PECA EM DISPUTA")
                    + sql_pendencia("nv", "NOVA-DP0", "PECA NOVA AO LADO DA DISPUTA"))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-disputa-bia")
    try:
        r.entrar("Bia")
        pronto(r)
        t = r.textos()
        f = r.foto("-triagem")
        conferir(placar, "T-12", "a disputa aparece com quantidade",
                 geo(t, "linhaGerente") is not None
                 and "1 item para conferir em Duplicatas." in texto_em(t, "linhaGerente")
                 and tem_texto(t, "Dois caixas ligaram"), f)
        conferir(placar, "T-12", "a operadora pode conferir a peça em Duplicatas",
                 not tem_texto(t, "chame um gerente") and geo(t, "botaoDiferencas") is not None, f)
        antes = pilha(t)
        clicar_obj(r, "botaoDiferencas")
        conferir(placar, "T-12", "a operadora abre Duplicatas sem senha",
                 esperar(lambda: abriu_duplicatas(r.textos(), antes)), r.foto("-duplicatas"))
        tecla("Escape")
        conferir(placar, "T-12", "a operadora volta sem resolver a disputa",
                 esperar(lambda: pilha(r.textos()) == antes and geo(r.textos(), "linhaGerente") is not None),
                 r.foto("-volta"))
    finally:
        r.fechar()
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-disputa-ana")
    try:
        r.entrar("Ana")
        pronto(r)
        t = r.textos()
        antes = pilha(t)
        conferir(placar, "T-12", "o gerente também vê o acesso à disputa",
                 geo(t, "botaoDiferencas") is not None and not tem_texto(t, "chame um gerente"),
                 r.foto("-gerente"))
        clicar_obj(r, "botaoDiferencas")
        conferir(placar, "T-12", "o gerente abre Duplicatas em Diferenças entre caixas",
                 esperar(lambda: abriu_duplicatas(r.textos(), antes), 6), r.foto("-diferencas"))
        tecla("Escape")
        conferir(placar, "T-12", "o Esc volta ao assistente, com a linha do gerente",
                 esperar(lambda: pilha(r.textos()) == antes and geo(r.textos(), "linhaGerente") is not None, 8),
                 r.foto("-volta"))
    finally:
        r.fechar()


def botao_vizinho(r, texto, candidatos=("Entendi", "Ver a lista")):
    """O candidato mais perto do `texto` na tela (None se algum dos dois lados falta)."""
    tx = r.textos_para_clicar()
    base = [(x, y) for x, y, t in tx if t.strip() == texto]
    outros = [(abs(x - bx) + abs(y - by), t.strip()) for x, y, t in tx if t.strip() in candidatos
              for bx, by in base]
    return min(outros)[1] if outros else None


def cen_lote(placar, fotos, raiz):
    """T-09 e T-09b: duas certezas (o lote automático), o Início e o "Ver o que foi feito"."""
    pasta = loja(raiz, "lote")
    pecas = produtos(pasta, 2)
    por_fora(pasta, sql_certeza(pasta, "c1", "CERT-L01", pecas[0]) + sql_certeza(pasta, "c2", "CERT-L02", pecas[1])
             + sql_pendencia("n1", "NOVA-L10", "PECA NOVA DO LOTE"))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-lote-1")
    try:
        r.entrar("Ana")
        pronto(r)
        placar.ok("T-09b: abrir o assistente associou as 2 certezas",
                  esperar(lambda: um(pasta, "SELECT COUNT(*) FROM xml_lote_item") == 2, 8), r.foto("-certezas"))
    finally:
        r.fechar()
    r = abrir(placar, pasta, "TelaInicio", {}, fotos, "t038-lote-inicio")
    try:
        r.entrar("Ana")
        placar.ok("T-09b: a notificação das certezas no Início",
                  r.esperar(lambda: r.tem("Associei 2 itens a peças que já existiam"), 10), r.foto("-aviso"))
        # O Início pode ter outro aviso com "Entendi" (o do fechamento sem encerramento normal, porque o teste
        # encerra o programa à força): o "Entendi" não pode estar no cartão das certezas, isto é, o botão
        # mais perto do "Desfazer" tem de ser o "Ver a lista".
        placar.ok("T-09b: a notificação não tem \"Entendi\"", botao_vizinho(r, "Desfazer") == "Ver a lista")
        r.clicar("Desfazer")
        placar.ok("T-09b: \"Desfazer\" pergunta \"Desfazer este lote?\"",
                  r.esperar(lambda: r.tem("Desfazer este lote?"), 5), r.foto("-pergunta"))
        r.clicar("Manter")
        time.sleep(1)
        placar.ok("T-09b: \"Manter\" deixa tudo como estava",
                  lotes(pasta, "desfeito") == 0 and r.tem("Associei 2 itens"), r.foto("-manter"))
        inicio = pilha(r.textos())
        r.clicar("Ver a lista")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "lote" else None)(modelo(r.textos())), 6)
        placar.ok("T-09b: \"Ver a lista\" abre os itens do lote",
                  m and r.tem("PECA CERTEZA C1") and r.tem("PECA CERTEZA C2"), r.foto("-lista"))
        placar.ok("T-09b: o lote ficou visto", um(pasta, "SELECT visto FROM xml_lote WHERE tipo = 'certezas'") == 1)
        tecla("Escape")
        # T039 M6: um Esc só volta ao Início (a pilha volta ao tamanho de antes), como a seta.
        conferir(placar, "M6", "um Esc nos itens do lote aberto pelo Início volta ao Início",
                 inicio >= 0 and esperar(lambda: pilha(r.textos()) == inicio, 6), r.foto("-umesc"))
        time.sleep(1.5)
        placar.ok("T-09b: de volta ao Início, a notificação sumiu", not r.tem("Associei 2 itens"), r.foto("-sumiu"))
    finally:
        r.fechar()
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-lote-2")
    try:
        r.entrar("Ana")
        pronto(r)
        placar.ok("T-09: \"Ver o que foi feito\" está na triagem", clicar_obj(r, "botaoVerFeito"), r.foto("-triagem"))
        placar.ok("T-09: a lista dos lotes", r.esperar(lambda: geo(r.textos(), "lote0"), 5), r.foto("-lotes"))
        clicar_obj(r, "lote0")
        placar.ok("T-09: os itens do lote", r.esperar(lambda: r.tem("PECA CERTEZA C1"), 5), r.foto("-itens"))
        clicar_obj(r, "botaoDesfazerLote")
        r.esperar(lambda: r.tem("Desfazer este lote?"), 5)
        clicar_ao_lado_de(r, "Desfazer")
        placar.ok("T-09: o Desfazer desfaz o lote", esperar(lambda: lotes(pasta, "desfeito") == 1, 8), r.foto("-desfeito"))
        # O "Desfeito por <nome>" é para o lote que outro já desfez (testes_lote_pendencias.rs, desfeitoPor);
        # quem desfaz vê o cabeçalho com "· desfeito" e o botão some.
        placar.ok("T-09: o lote aparece como desfeito e o botão some",
                  r.esperar(lambda: r.tem("· desfeito") and not geo(r.textos(), "botaoDesfazerLote"), 5), r.foto("-quem"))
    finally:
        r.fechar()


def cen_velha(placar, fotos, raiz):
    """T-10: outro computador muda as pendências com a tabela aberta."""
    pasta = loja(raiz, "velha")
    por_fora(pasta, "".join(sql_pendencia(f"n{i}", f"NOVA-V{i}0", f"PECA DA PREVIA {i}") for i in range(3)))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-velha")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        clicar_obj(r, "nomeLinha0")
        tecla("End")
        digitar(" VELHA")
        por_fora(pasta, sql_pendencia("n9", "NOVA-V90", "PECA DE OUTRO CAIXA"))
        clicar_obj(r, "botaoCadastrar")
        placar.ok("T-10: a frase da prévia velha", r.esperar(lambda: r.tem(TEXTO_VELHA), 8), r.foto("-velha"))
        # T156 (04 §3.5): também em cima da tela, ao lado do botão; a pílula sai sozinha, e esta fica até conferir.
        placar.ok("T-10: a frase fica na tela, ao lado do botão",
                  TEXTO_VELHA in texto_em(r.textos(), "textoEstado") and geo(r.textos(), "botaoEstado"), r.foto("-fica"))
        placar.ok("T-10: nada gravado", lotes(pasta) == 0)
        placar.ok("T-10: o botão \"Conferir de novo\"", clicar_obj(r, "botaoEstado"), r.foto("-conferir"))
        pronto(r)
        if (modelo(r.textos()) or {}).get("pagina") != "novas":
            clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 6)
        placar.ok("T-10: o nome mudado continua depois de conferir de novo",
                  m and m["mudados"] == 1 and r.tem("VELHA"), r.foto("-depois"))
    finally:
        r.fechar()


def mudar_nomes(r, quantos, desmarcar):
    """Muda o nome das primeiras `quantos` linhas e desmarca as `desmarcar` seguintes, só pelo teclado. De um nome ao
    outro são quatro Tabs: os dois botões da linha aberta (T157), a caixa e o nome."""
    clicar_obj(r, "nomeLinha0")
    for i in range(quantos):
        tecla("End")
        digitar(" Q")
        tecla("Tab", repetir=4)
    for _ in range(desmarcar):
        tecla("shift+Tab")
        tecla("space")
        tecla("Tab", repetir=5)


def cen_queda(placar, fotos, raiz):
    """T-11 e T-11b."""
    pasta = loja(raiz, "queda")
    por_fora(pasta, "".join(sql_pendencia(f"n{i:02d}", f"NOVA-Q{i:02d}", f"PECA DA QUEDA {i:02d}") for i in range(25)))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-queda-1")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "novas", 6)
        # 023 e 0.9.20 (29/12/2026): quem diz é a pílula do vão, uma vez, por 10 s, no primeiro guardado de verdade. Só
        # entrar nas novas não muda nada, e não há o que dizer.
        time.sleep(3)
        placar.ok("T-11: só abrir a lista não diz \"Guardado às\"", not r.tem("Guardado às"), r.foto("-so-abriu"))
        clicar_obj(r, "nomeLinha0")
        tecla("End")
        digitar("X")
        t = r.esperar_vao(lambda x: pilula_no_vao(x, "Guardado às") == "", 8)
        placar.ok("T-11: \"Guardado às\" aparece no vão, com a primeira mudança", pilula_no_vao(t, "Guardado às") == "",
                  f"{r.foto('-guardado')} {pilula_no_vao(t, 'Guardado às')}")
        tecla("BackSpace")
        mudar_nomes(r, 20, 5)
        m = modelo(r.textos())
        placar.ok("T-11: 20 nomes mudados e 5 desmarcadas", m and m["mudados"] == 20 and m["desmarcadas"] == 5,
                  r.foto("-mudados"))
        # O guardado das mudanças vem 2 s depois da última (RascunhoDaTela, espera de 2000 ms). Sem esperar, a queda
        # leva só o primeiro.
        time.sleep(3.5)
    finally:
        matar(r)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-queda-2")
    try:
        r.entrar("Ana")
        placar.ok("T-11: reaberto, a frase do trabalho em andamento",
                  r.esperar(lambda: r.tem("Você tinha um trabalho em andamento aqui"), 10), r.foto("-volta"))
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 10)
        placar.ok("T-11: tudo de volta (20 nomes, 5 desmarcadas)",
                  m and m["mudados"] == 20 and m["desmarcadas"] == 5, r.foto("-tudo"))
    finally:
        matar(r)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-queda-bia")
    try:
        r.entrar("Bia")
        pronto(r)
        m = modelo(r.textos())
        placar.ok("T-11: outro usuário não vê o trabalho guardado",
                  m and m["mudados"] == 0 and not r.tem("Você tinha um trabalho em andamento"), r.foto("-bia"))
    finally:
        r.fechar()
    r = abrir(placar, pasta, "TelaInicio", {}, fotos, "t038-queda-inicio")
    try:
        r.entrar("Ana")
        # O aviso da queda (com "Continuar") aparece uma vez só, e já foi visto na reabertura acima: a volta é pela
        # pílula dos Rascunhos, como no telas_t081_queda.py (passo 3).
        r.esperar(lambda: r.tem("1 guardado"), 10)
        r.clicar("Rascunhos")
        placar.ok("T-11b: o rascunho \"Pendências de identificação\" nos Rascunhos do Início",
                  r.esperar(lambda: r.tem("Pendências de identificação") and r.tem("Continuar"), 10), r.foto("-rascunho"))
        r.clicar("Continuar")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 10)
        placar.ok("T-11b: \"Continuar\" abre o assistente onde parou",
                  m and m["mudados"] == 20 and m["desmarcadas"] == 5, r.foto("-continuar"))
        placar.ok("T-11b: nenhuma frase técnica", not r.tem("não suportado") and not r.tem("Tipo de trabalho"))
    finally:
        r.fechar()


def cen_2000(placar, fotos, raiz):
    """T-03b (M-27d): 2.000 marcadas, 30 nomes mudados espalhados por 10 páginas de 200."""
    pasta = loja(raiz, "duas-mil")
    forn = f"(SELECT id FROM pessoa WHERE documento = '{DOC_FORN}')"
    por_fora(pasta, "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 2000) "
                    f"INSERT INTO xml_pendencia_identificacao ({COLUNAS}) SELECT 'm' || i, {forn}, '{DOC_FORN}', "
                    f"'{NOME_FORN}', '', '1', '2026-11-01', 'ZT' || (10000 + i), 'zt' || (10000 + i), '', '', '', '', "
                    "'[]', 'PECA EM LOTE ' || (10000 + i), 'pecaemlote' || (10000 + i), '84212300', '', '5102', 'PC', 0, "
                    f"'00', '01', 1000, 5000, 'sem_vinculo', '[]', 'pendente', '{AGORA}' FROM n;")
    total_pecas = um(pasta, "SELECT COUNT(*) FROM produto")
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-2000")
    try:
        r.entrar("Ana")
        pronto(r, 60)
        t0 = time.monotonic()
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" and x["vista"] > 0 else None)(modelo(r.textos())), 30)
        # E-01c (T039 I2): do toque à primeira linha à vista. O clique_obj espera 0,6 s depois do clique e cada leitura
        # do despejo leva o seu tempo: a medida é por cima (build de depuração, mais lento que o de release).
        e01c = time.monotonic() - t0
        foto_inicio = r.foto("-inicio")
        placar.ok("T-03b: 2.000 marcadas de 2.000", m and m["marcadas"] == 2000 and m["total"] == 2000, foto_inicio)
        placar.ok("E-01g: no máximo 400 linhas no modelo (a janela da lista, não a lista inteira)",
                  m and m["linhas"] <= 400, f"linhas={m and m['linhas']}")
        # T039 parecer 2, M3: o 1,5 s da matriz vale no ensaio de release da T040 (D-T039-ensaios). Em depuração a
        # medida só é impressa, e reprova acima de um teto folgado de 5 s (um travamento, não uma oscilação).
        print(f"MEDIDA E-01c (depuração): {e01c:.2f} s do toque à primeira linha à vista", flush=True)
        placar.ok("E-01c: do toque à primeira linha à vista em até 5 s (teto folgado da depuração; 1,5 s no ensaio)",
                  bool(m) and e01c <= 5.0, f"{e01c:.2f} s")
        placar.ok("E-01e: delegados vivos ≤ 3 × os à vista + 10, ao abrir",
                  bool(m) and m["vivos"] <= 3 * m["vista"] + 10, f"vivos={m and m['vivos']} à vista={m and m['vista']}")
        # T157: só 100 apareceram. O Cadastrar vale para as 2.000, mas pergunta antes, e desistir não grava nada.
        clicar_obj(r, "botaoCadastrar")
        placar.ok("T-03b: com 1.900 que ainda não apareceram, o Cadastrar pergunta antes",
                  r.esperar(lambda: r.tem("Cadastrar também o que não apareceu?"), 6)
                  and tem_texto(r.textos(), "1900 peças marcadas ainda não apareceram na lista."), r.foto("-pergunta"))
        tecla("Escape")
        time.sleep(1.5)
        placar.ok("T-03b: quem desiste não grava nada", lotes(pasta) == 0 and pendentes(pasta) == 2000
                  and not r.tem("Cadastrar também o que não apareceu?"), r.foto("-desistiu"))
        clicar_obj(r, "nomeLinha0")
        atual, trouxe = 0, 0
        for k in range(30):
            alvo = k * 67  # 0, 67, …, 1943: as 20 centenas
            while atual < alvo:
                fim = min(alvo, atual // 100 * 100 + 99)
                if fim > atual:
                    xdo("key", "--delay", "4", "--repeat", str(4 * (fim - atual)), "Tab")
                    esperar(lambda: foco(r.textos()) == f"nomeLinha{fim}", 10)
                    atual = fim
                if atual < alvo:
                    # O fim das que apareceram: os dois botões da linha e o "Mostrar mais". O Enter nele traz mais 100, com
                    # o foco no nome da primeira nova.
                    tecla("Tab", repetir=3)
                    no_botao = foco(r.textos()) == "botaoMostrarMais"
                    tecla("Return")
                    atual += 1
                    trouxe += no_botao and bool(esperar(lambda: foco(r.textos()) == f"nomeLinha{atual}", 10))
            time.sleep(0.4)
            tecla("End")
            digitar(" ZQ")
        placar.ok("T-03b: \"Mostrar mais\" trouxe as 19 centenas que faltavam, com o foco na primeira linha nova",
                  trouxe == 19, f"vezes={trouxe}")
        m = modelo(r.textos())
        placar.ok("T-03b: 30 nomes mudados, longe da página à vista", m and m["mudados"] == 30, r.foto("-mudados"))
        placar.ok("E-01e: delegados vivos ≤ 3 × os à vista + 10, depois de andar pelas 10 páginas",
                  bool(m) and m["vista"] > 0 and m["vivos"] <= 3 * m["vista"] + 10,
                  f"vivos={m and m['vivos']} à vista={m and m['vista']}")
        t0 = time.monotonic()
        clicar_obj(r, "botaoCadastrar")
        gravou = esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 2000, 120)
        # E-04 (T039 I2): da tela ao núcleo com 2.000 marcadas e 30 nomes, até as 2.000 gravadas. Só registrado aqui
        # (depuração, e o lote inteiro grava junto): o julgamento contra os 2 s fica no ensaio de release (D-T039-ensaios).
        print(f"MEDIDA E-04 (depuração): {time.monotonic() - t0:.2f} s do clique às 2.000 gravadas")
        placar.ok("T-03b: o Cadastrar grava as 2.000", gravou, r.foto("-gravou"))
        placar.ok("T-03b: os 30 nomes mudados foram gravados",
                  um(pasta, "SELECT COUNT(*) FROM produto WHERE nome LIKE '% ZQ'") == 30)
        placar.ok("T-03b: nenhuma pendência ficou", pendentes(pasta) == 0)
    finally:
        r.fechar()


def nomes_conferem(registros, ids, nomes):
    esperados = [("ZT" + k[1:], nomes.get(k, "PECA EM LOTE " + k[1:])) for k in ids]
    return registros == esperados


def amostra_t040(placar, fotos, raiz, vez, previa=False):
    """2.000 decisões retomadas pelo próprio assistente. IDs de largura fixa na ordem de xml_pendencias_pagina."""
    nome = f"t040-previa-{vez}" if previa else f"t040-{vez}"
    pasta = loja(raiz, nome)
    # N-19 e D29. A descrição de origem da última peça repete a da primeira,
    # com outro código. Após as edições os nomes da tela são todos diferentes.
    # Só o núcleo, no fim da prévia, pode encontrar essa repetição.
    numero = "(CASE WHEN i = 11999 THEN 10000 ELSE i END)" if previa else "i"
    for inicio, doc, fornecedor in [(10000, DOC_FORN, NOME_FORN), (11000, DOC_OUTRO, NOME_OUTRO)]:
        por_fora(pasta, f"WITH RECURSIVE n(i) AS (SELECT {inicio} UNION ALL SELECT i + 1 FROM n WHERE i < {inicio+999}) "
                        f"INSERT INTO xml_pendencia_identificacao ({COLUNAS}) SELECT 'q' || i, "
                        f"(SELECT id FROM pessoa WHERE documento = '{doc}'), '{doc}', '{fornecedor}', "
                        f"'', '1', '2026-11-01', 'ZT' || i, 'zt' || i, '', '', '', '', '[]', 'PECA EM LOTE ' || {numero}, "
                        f"'pecaemlote' || {numero}, '84212300', '', '5102', 'PC', 0, '00', '01', 1000, 5000, "
                        f"'sem_vinculo', '[]', 'pendente', '{AGORA}' FROM n;")
    antes = um(pasta, "SELECT COUNT(*) FROM produto")
    ids = [f"q{i}" for i in range(10000, 12000)]
    nomes = {k: f"PECA EDITADA {k}" for i, k in enumerate(ids) if i % 200 < 30}
    estado = {"nomes": nomes, "vistas": ids, "quantas": {"|": 2000}}
    r = abrir(placar, pasta, TELA_ASSISTENTE, {"rascunhoRecuperado": {"estado": estado}},
              fotos, nome, "--diagnostico-lista=xml-t040")

    def exigir(ok, passo):
        if not ok:
            prova = r.foto("-falha") if r.p.poll() is None else r.saida
            raise RuntimeError(f"{nome}: {passo} ({prova})")

    def lista(n):
        m = modelo(r.textos())
        return (m and m["pagina"] == "novas" and m["total"] == m["marcadas"] == n
                and m["mudados"] == n * 30 // 200 and m["vista"] > 0 and m["linhas"] <= 400)

    try:
        r.entrar("Ana")
        exigir(pronto(r, 30) and clicar_obj(r, "botaoRevisarNovas"), "não abriu a lista")
        exigir(esperar(lambda: lista(2000), 8), f"as 2.000 marcas e os 300 nomes, lido {modelo(r.textos())}")
        exigir(foco(r.textos()) == "caixaLinha0", "foco fora da primeira linha")
        r.foto("-novas")
        if previa:
            aviso = f"Esta linha e a de {nomes[ids[0]]} parecem a mesma peça."
            tela = r.textos()
            exigir(not tem_texto(tela, "parecem a mesma peça") and lotes(pasta) == 0, "aviso ou lote antes do clique")
            botao = next(((x, y) for x, y, t in tela if t.startswith("GEO:botaoCadastrar:")), None)
            exigir(botao, "não apareceu o botão de cadastrar")

            def respondeu():
                t = r.textos()
                return foco(t) == "nomeLinha1999" and tem_texto(t, aviso) and tem_texto(t, "Falta conferir 2 linhas")

            # Inclui o envio do clique e a espera por foco e texto visíveis.
            inicio = time.monotonic_ns()
            r.clicar_em(*botao)
            ok = esperar(respondeu, 8)
            ms = (time.monotonic_ns() - inicio + 999_999) // 1_000_000
            exigir(ok, "faltou a resposta D29 na última linha")
            exigir(lista(2000) and pendentes(pasta) == 2000 and lotes(pasta) == 0
                   and um(pasta, "SELECT COUNT(*) FROM produto") == antes, "gravou ou perdeu as edições na recusa")
            r.foto("-resposta")
            return {"E-04": ms}
        inicio = time.monotonic()
        xdo("key", "--delay", "25", "--repeat", "80", "Page_Down")
        envio_ms = 1000 * (time.monotonic() - inicio)
        exigir(esperar(lambda: foco(r.textos()) == "caixaLinha640", 6), "80 PageDown não chegaram à linha 640")
        r.foto("-rolagem")
        # A linha editada sai de vista. Voltar pela mesma janela da lista e verificar
        # no banco que nem a edição nem o Desfazer do editor passaram para outra peça.
        tecla("Home")
        exigir(esperar(lambda: foco(r.textos()) == "caixaLinha0", 4), "Home não voltou ao início")
        tecla("Tab", "ctrl+a")
        exigir(foco(r.textos()) == "nomeLinha0", "foco fora do primeiro editor")
        nomes[ids[0]] = "PECA EDITADA MANUAL"
        digitar(nomes[ids[0]])
        tecla("shift+Tab", "End")
        exigir(esperar(lambda: foco(r.textos()) == "caixaLinha1999", 4), "End não chegou ao fim")
        tecla("Tab")
        exigir(foco(r.textos()) == "nomeLinha1999", "foco fora do último editor")
        tecla("ctrl+z")
        exigir("PECA EM LOTE 11999" in texto_em(r.textos(), "nomeLinha1999"), "Desfazer alterou o último nome")
        tecla("shift+Tab", "Home")
        exigir(esperar(lambda: foco(r.textos()) == "caixaLinha0" and lista(2000), 4), "edição perdida ou deslocada")
        exigir(clicar_pilula(r, f"{NOME_OUTRO} · 1000") and esperar(lambda: lista(1000), 6), "filtro por fornecedor")
        r.foto("-filtro")
        exigir(clicar_pilula(r, "Todos · 2000") and esperar(lambda: lista(2000), 6), "retorno às dez páginas")
        exigir(clicar_obj(r, "botaoCadastrar") and esperar(lambda: pendentes(pasta) == 0, 30), "lote não gravado")
        exigir(um(pasta, "SELECT COUNT(*) FROM produto") == antes + 2000 and lotes(pasta) == 1,
               "não foram gravadas as 2.000 peças em um lote")
        gravados = ler(pasta, """SELECT f.codigo, p.nome FROM produto_fornecedor f JOIN produto p ON p.id=f.produto_id
                                 WHERE f.codigo GLOB 'ZT1[01][0-9][0-9][0-9]' ORDER BY f.codigo""")
        exigir(nomes_conferem(gravados, ids, nomes), "nome ou código divergente entre as 2.000 peças")
        exigir(esperar(lambda: (modelo(r.textos()) or {}).get("pagina") == "fim", 8), "não chegou ao fim")
        r.foto("-fim")
    finally:
        r.fechar()
    with open(r.saida, errors="replace") as log:
        eventos = [json.loads(l.split("T040@", 1)[1]) for l in log if "T040@" in l]
    exigir([e[0] for e in eventos] == ["abrir", "rolar", "filtrar", "gravar"], "medidas ausentes ou repetidas")
    abrir_ms, (_, teclas, quadros), filtrar_ms, gravar_ms = eventos
    # compras/lote.rs, aplicar, passos 1 a 5. O núcleo abre o lote depois de conferir
    # as 2.000 decisões. O instante da abertura é truncado ao segundo. Usar o FIM
    # desse segundo como limite superior, sem descontar tempo nem mudar o esquema.
    segundo = um(pasta, "SELECT CAST(strftime('%s', quando) AS INTEGER) * 1000 FROM xml_lote")
    exigir(segundo <= gravar_ms[2] + gravar_ms[1] and segundo + 1000 > gravar_ms[2],
           "instante de conferência fora do pedido")
    previa = min(segundo + 1000 - gravar_ms[2], gravar_ms[1])
    print(f"{nome}: conferência em até {previa} ms, confirmação final em {gravar_ms[1]} ms")
    print(f"{nome}: {teclas} PageDown, {len(quadros)} quadros, {sum(ms > 50 for ms in quadros)} acima de 50 ms")
    # Várias teclas podem chegar entre dois quadros. A última já foi exibida
    # na linha 640. A margem inclui a soltura da tecla e a saída do xdotool.
    exigir(teclas == 80 and quadros and sum(quadros) + 50 >= envio_ms, "medição incompleta dos 80 PageDown")
    exigir(min(quadros) >= 0 and min(abrir_ms[1], filtrar_ms[1], gravar_ms[1]) > 0, "relógio inválido")
    print(f"{nome}: pior quadro {max(quadros)} ms")
    return {"E-01c": abrir_ms[1], "E-01d": sum(ms > 50 for ms in quadros),
            "E-01f": filtrar_ms[1], "conferência": previa, "gravação": gravar_ms[1]}


def ensaio_t040(placar, fotos, raiz):
    if os.path.basename(os.path.dirname(os.path.realpath(PROGRAMA))) != "release":
        raise RuntimeError("T040 exige o executável de teste otimizado em release")
    previa = "--previa-t040" in sys.argv
    amostras = []
    for vez in range(1, 6):
        amostra = amostra_t040(placar, fotos, raiz, vez, previa)
        print(f"MEDIDA T040 {vez}: {amostra}", flush=True)
        amostras.append(amostra)
    limites = [("E-04", 2000)] if previa else [("E-01c", 1500), ("E-01d", 2), ("E-01f", 300)]
    for chave, limite in limites:
        valores = [a[chave] for a in amostras]
        mediana = statistics.median(valores)
        unidade = "quadros acima de 50 ms" if chave == "E-01d" else "ms"
        placar.ok(f"{chave}: {valores}, mediana {mediana} {unidade}, limite {limite}, máximo {1.5 * limite}",
                  mediana <= limite and max(valores) <= 1.5 * limite)
    if previa:
        print("E-04: resposta de duplicidade de D29 na linha 2.000, sem gravar. Lote válido em --ensaio-t040.")
        return
    print("E-04 em separado com --previa-t040. O lote válido responde só depois de gravar.")
    for chave in ("conferência", "gravação"):
        valores = [a[chave] for a in amostras]
        print(f"{chave}: {valores}, mediana {statistics.median(valores)} ms"
              + (" (limite superior)" if chave == "conferência" else ""))


def sobrepoe(a, b):
    return a[0] < b[0] + b[2] and b[0] < a[0] + a[2] and a[1] < b[1] + b[3] and b[1] < a[1] + a[3]


def cen_tamanhos(placar, fotos, raiz):
    """T-15: 340×480 e 800×520, os cartões em coluna e dentro da janela."""
    pasta = loja(raiz, "tamanhos")
    pecas = produtos(pasta, 1)
    por_fora(pasta, sql_certeza(pasta, "c1", "CERT-T01", pecas[0])
             + "".join(sql_pendencia(f"n{i}", f"NOVA-S{i}0", f"PECA DO TAMANHO {i}") for i in range(2))
             + sql_pendencia("e1", "Z1", "PECA FRACA DO TAMANHO", "codigo_fraco_sem_gtin"))
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t038-tamanhos")
    try:
        r.entrar("Ana")
        pronto(r)
        for largura, altura in ((340, 480), (800, 520)):
            redimensionar(r, largura, altura)
            t = r.textos()
            cartoes = [c for c in (geo(t, "cartaoCertezas"), geo(t, "cartaoNovas"), geo(t, "cartaoEscolhas")) if c]
            placar.ok(f"T-15 {largura}×{altura}: os três cartões", len(cartoes) == 3, r.foto(f"-{largura}"))
            if largura == 340:
                placar.ok("T-15 340×480: os cartões em coluna", len({c[0] for c in cartoes}) == 1)
            placar.ok(f"T-15 {largura}×{altura}: os cartões dentro da largura da janela",
                      all(c[0] >= 0 and c[0] + c[2] <= largura + 1 for c in cartoes))
            placar.ok(f"T-15 {largura}×{altura}: nenhum cartão sobre outro",
                      not any(sobrepoe(a, b) for i, a in enumerate(cartoes) for b in cartoes[i + 1:]))
    finally:
        r.fechar()


def cen_filtros_apertados(placar, fotos, raiz):
    """T039 I4: com 8 fornecedores, em 340 × 480 e em 800 × 520, as pílulas das Peças novas não cabem numa linha e
    viram a lista de escolha. A tabela continua com altura e o Cadastrar fica inteiro na janela. (Com 2 fornecedores
    na janela larga continuam as pílulas: o cen_filtro_guarda clica nelas.)"""
    pasta = loja(raiz, "filtros-apertados")
    sql = ""
    for i in range(8):
        doc = f"{11222333000100 + i:014d}"
        nome = f"DISTRIBUIDORA DE PECAS NUMERO {i} LTDA"
        sql += sql_fornecedor(f"fa{i}", doc, nome)
        sql += sql_pendencia(f"a{i}", f"APER-{i}0", f"PECA APERTADA {i}", doc=doc, nome=nome)
    por_fora(pasta, sql)
    r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, "t039-filtros-apertados")
    try:
        r.entrar("Ana")
        pronto(r)
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" and x["total"] == 8 else None)(modelo(r.textos())), 6)
        conferir(placar, "I4", "a página das novas com as 8 linhas", bool(m), r.foto("-novas"))
        for largura, altura in ((340, 480), (800, 520)):
            redimensionar(r, largura, altura)
            t = r.textos()
            lista, cad, sel = geo(t, "listaNovas"), geo(t, "botaoCadastrar"), geo(t, "seletorFiltrosNovas")
            tam = f"{largura}×{altura}"
            conferir(placar, "I4", f"{tam}: o filtro é a lista de escolha, sem as pílulas",
                     sel is not None and geo(t, "filtrosNovas") is None, r.foto(f"-{largura}"))
            conferir(placar, "I4", f"{tam}: a lista de escolha dentro da largura",
                     sel is not None and sel[0] >= 0 and sel[0] + sel[2] <= largura + 1, f"seletor={sel}")
            conferir(placar, "I4", f"{tam}: a tabela das novas com altura (≥ 100 px)",
                     lista is not None and lista[3] >= 100, f"lista={lista}")
            conferir(placar, "I4", f"{tam}: ao menos uma linha à vista", ((modelo(t) or {}).get("vista") or 0) >= 1)
            if largura == 340:
                # T039, parecer 2, I3: na janela estreita o nome do fornecedor quebra dentro da largura (saía cortado
                # na borda, "…NUMERO 0 LTD").
                forn = geo(t, "fornecedorLinha0")
                conferir(placar, "P2-I3", f"{tam}: o nome do fornecedor termina dentro da janela",
                         forn is not None and forn[0] >= 0 and forn[0] + forn[2] <= largura, f"fornecedor={forn}")
            conferir(placar, "I4", f"{tam}: o Cadastrar inteiro na janela",
                     cad is not None and cad[0] >= 0 and cad[1] >= 0 and cad[0] + cad[2] <= largura + 1
                     and cad[1] + cad[3] <= altura + 1, f"cadastrar={cad}")
        # T039 parecer 2, M4 (a): o Shift+Tab da primeira linha leva o foco à lista de escolha (no lugar das pílulas), depois
        # do marcar todas (T157).
        clicar_obj(r, "nomeLinha0")
        tecla("shift+Tab")
        conferir(placar, "P2-M4", "Shift+Tab do nome da 1ª linha: o foco vai à caixa dela",
                 esperar(lambda: foco(r.textos()) == "caixaLinha0", 3), f"foco={foco(r.textos())}")
        tecla("shift+Tab")
        conferir(placar, "P2-M4", "Shift+Tab da caixa da 1ª linha: o foco vai ao marcar todas",
                 esperar(lambda: foco(r.textos()) == "marcarTodas", 3), f"foco={foco(r.textos())}")
        tecla("shift+Tab")
        conferir(placar, "P2-M4", "Shift+Tab do marcar todas: o foco vai à lista de escolha do filtro",
                 esperar(lambda: foco(r.textos()) == "seletorFiltrosNovasCombo", 3),
                 f"foco={foco(r.textos())} {r.foto('-shift-tab')}")
        alvo = "DISTRIBUIDORA DE PECAS NUMERO 3 LTDA · 1"
        conferir(placar, "I4", "a lista de escolha abre a janelinha de cartões",
                 clicar_obj(r, "seletorFiltrosNovas") and r.esperar(lambda: r.tem("Mostrar quais peças"), 4),
                 r.foto("-escolha"))
        conferir(placar, "I4", "escolher um fornecedor filtra (1 linha)",
                 clicar_pilula(r, alvo) and esperar(lambda: (modelo(r.textos()) or {}).get("total") == 1, 6),
                 r.foto("-filtrou"))
    finally:
        r.fechar()


# ---------------------------------------------------------------------------------------------------- main
def foto_janela(l5, r, nome):
    """A foto só da janela (PIL), com o mouse no canto de cima: o mesmo lugar em todas as fotos de um tema, para o
    "com o mouse em cima" não mudar de uma foto para a outra, e dentro da janela, para o teclado continuar nela."""
    from PIL import Image
    x, y, w, h = l5.janela()
    xdo("mousemove", str(x + 2), str(y + 2))
    time.sleep(0.25)
    inteira = r.foto("-" + nome)
    img = Image.open(inteira).convert("RGB").crop((x, y, x + w, y + h))
    img.save(inteira)
    return inteira, img, (w, h)


def medir_c4(placar, l5, r, rotulo):
    """T-13: a regra C4 da L5 (contraste dos textos à vista) na página aberta. Com avisos no vão, mede duas vezes: com ele
    aberto (os avisos e a tela em cima dele) e depois de os avisos saírem (a tela inteira). Nada fica sem medida."""
    vao = vao_da_tela(r.esperar_vao())
    if vao and vao["altura"] > 0:
        medir_c4_assim(placar, l5, r, f"{rotulo}, avisos no vão")
        conferir(placar, "T-13", f"{rotulo}: os avisos saem com o clique", r.fechar_avisos(), r.foto("-sem-avisos"))
    medir_c4_assim(placar, l5, r, rotulo)


def medir_c4_assim(placar, l5, r, rotulo):
    x, y, _, _ = l5.janela()
    xdo("mousemove", str(x + 2), str(y + 2))
    time.sleep(0.2)
    linhas = r.textos()
    caminho, img, (w, h) = foto_janela(l5, r, f"-contraste-{rotulo}")
    textos, toques = l5.ler_medidas(linhas)
    # Com avisos no vão, valem os textos dele e os de cima do corte. Os outros são medidos logo depois, com a tela inteira
    # (medir_c4): o despejo não diz o lugar certo do que o vão corta ao meio.
    vao = vao_da_tela(linhas)
    if vao and vao["altura"] > 0:
        def no_lugar(t):
            x, y, larg, alt = l5.desenho(t)
            return y + alt <= vao["corte"] or (y + alt <= vao["corte"] + vao["altura"]
                                               and not any(atras_dos_avisos(linhas, x + larg / 2, yy) for yy in (y, y + alt)))
        textos = [t for t in textos if no_lugar(t)]
    achados = [d for c, d in l5.conferir_medidas(textos, toques, w, h, img) if c == "C4"]
    conferir(placar, "T-13", f"{rotulo}: {len(textos)} textos medidos, todos com contraste ≥ 4,5:1 (3:1 na letra grande)",
             len(textos) >= 5 and not achados, "; ".join(achados[:5]) + f" ({caminho})")


def anel(l5, com, sem, caixa):
    """Quantos pixels do botão (com 3 px de folga em volta: o anel de fora do principal vai até 2 px do botão) mudam,
    com pelo menos 3:1, entre a foto com o foco nele e a foto com o foco em outro lugar."""
    x, y, w, h = caixa
    ret = (x - 3, y - 3, x + w + 3, y + h + 3)
    return sum(1 for p, q in zip(com.crop(ret).getdata(), sem.crop(ret).getdata())
               if p != q and l5.contraste(p, q) >= 3.0)


def foco_visivel(placar, l5, r, nome_tema):
    """T-13: o Tab passa pelos botões da triagem, e em cada um o foco aparece."""
    passos = []   # (quem tem o foco, {nome: caixa} dos botões, foto)
    # Ao abrir, Revisar e cadastrar já tem foco. Guardar essa primeira posição
    # antes que o Tab leve a outra opção e a página role.
    inicial = r.textos()
    _, foto_inicial, _ = foto_janela(l5, r, f"-foco-{nome_tema}-inicial")
    referencia = (foco(inicial), geos(inicial, "botao"), foto_inicial)
    primeiro = None
    for i in range(40):
        tecla("Tab")
        t = r.textos()
        f = foco(t)
        _, img, _ = foto_janela(l5, r, f"-foco-{nome_tema}-{i}")
        passos.append((f, geos(t, "botao"), img))
        if primeiro is None:
            primeiro = f
        elif f == primeiro:
            break
    alcancados = {f for f, _, _ in passos}
    for nome in ("botaoVerCertezas", "botaoRevisarNovas", "botaoComecarEscolhas"):
        conferir(placar, "T-13", f"{nome_tema}: o Tab alcança {nome}", nome in alcancados,
                 " → ".join(f for f, _, _ in passos))
    for i, (f, caixas, img) in enumerate(passos):
        if not f.startswith("botao") or f not in caixas or any(f == g for g, _, _ in passos[:i]):
            continue
        caixa = caixas[f]
        outra = next((im for g, cx, im in [referencia, *passos] if g != f and cx.get(f) == caixa), None)
        if outra is None:
            conferir(placar, "T-13", f"{nome_tema}: {f} com o foco à vista (NÃO MEDIDO: sem foto dele sem o foco "
                                     "no mesmo lugar)", False)
            continue
        n = anel(l5, img, outra, caixa)
        minimo = 2 * (caixa[2] + caixa[3])
        conferir(placar, "T-13", f"{nome_tema}: {f} com o foco à vista ({n} pixels mudam ≥ 3:1; mínimo {minimo})",
                 n >= minimo, f"foto do passo {i}")


def cen_contraste(placar, fotos, raiz):
    """T-13: os três temas, o contraste dos textos à vista (triagem e novas) e o foco visível nos botões da triagem."""
    guardado = {k: os.environ.get(k) for k in ("RUSTINHO_ARGS_TESTE", "QT_SCALE_FACTOR")}
    # O import da L5 liga o --medir-toque e a escala 1 no ambiente de todos os cenários: devolvido como estava.
    import telas_beta_t023_l5_campanha as l5
    for k, v in guardado.items():
        if v is None:
            os.environ.pop(k, None)
        else:
            os.environ[k] = v
    for nome_tema in ('dely', 'dely_noite', 'cerejeira', 'cerejeira_noite'):
        pasta = loja(raiz, f"contraste-{nome_tema}")
        chave, valor = l5.tema.TEMA_NO_BANCO[nome_tema]
        l5.tema.gravar_tema(pasta, chave, valor)
        pecas = produtos(pasta, 1)
        sql = sql_certeza(pasta, "c1", "CERT-C01", pecas[0])
        sql += "".join(sql_pendencia(f"n{i}", f"NOVA-C{i}0", f"PECA DO CONTRASTE {i}") for i in range(3))
        sql += sql_pendencia("d1", "DUPLA-C01", "FILTRO IGUAL DO CONTRASTE")
        sql += sql_pendencia("d2", "DUPLA-C02", "FILTRO IGUAL DO CONTRASTE")
        sql += sql_pendencia("e1", "Z1", "PECA FRACA DO CONTRASTE", "codigo_fraco_sem_gtin")
        # T039 parecer 2, M4 (b): mais três fornecedores de nome comprido, para as pílulas das novas não caberem em
        # 340 px e virarem a lista de escolha (a Selecao), que também passa pelo contraste nos três temas.
        for i in range(3):
            doc, nome = f"{11222444000100 + i:014d}", f"DISTRIBUIDORA DO CONTRASTE NUMERO {i} LTDA"
            sql += sql_fornecedor(f"fc{i}", doc, nome)
            sql += sql_pendencia(f"f{i}", f"FORN-C{i}0", f"PECA DE OUTRO FORNECEDOR {i}", doc=doc, nome=nome)
        por_fora(pasta, sql)
        r = abrir(placar, pasta, TELA_ASSISTENTE, {}, fotos, f"t038-contraste-{nome_tema}", "--medir-toque")
        try:
            r.entrar("Ana")
            conferir(placar, "T-13", f"{nome_tema}: o assistente abre", pronto(r), r.foto("-abre"))
            medir_c4(placar, l5, r, f"{nome_tema} · triagem")
            foco_visivel(placar, l5, r, nome_tema)
            clicar_obj(r, "botaoRevisarNovas")
            ok = esperar(lambda: (lambda m: m and m["pagina"] == "novas")(modelo(r.textos())), 6)
            conferir(placar, "T-13", f"{nome_tema}: a página das novas", ok, r.foto("-novas"))
            medir_c4(placar, l5, r, f"{nome_tema} · novas")
            redimensionar(r, 340, 480)
            conferir(placar, "P2-M4", f"{nome_tema}: em 340 × 480 o filtro das novas é a lista de escolha",
                     esperar(lambda: geo(r.textos(), "seletorFiltrosNovas") is not None, 4), r.foto("-apertada"))
            medir_c4(placar, l5, r, f"{nome_tema} · novas apertada")
        finally:
            r.fechar()


CENARIOS = [cen_triagem, cen_novas, cen_filtro_guarda, cen_filtro_cadastra, cen_desmarcada_fica, cen_nome_vazio, cen_descartes, cen_descarte_desmarcado, cen_foco_sem_marcadas, cen_fim_desfeito, cen_escolhas, cen_escolha_textos, cen_dois_gtins, cen_iguais_fornecedor, cen_iguais_candidatas_motivo, cen_disputa, cen_lote, cen_aviso_inicio, cen_velha,
            cen_queda, cen_2000, cen_tamanhos, cen_filtros_apertados, cen_contraste, cen_duplicidade_nucleo]


def main():
    placar = Placar()
    ensaio = "--ensaio-t040" in sys.argv or "--previa-t040" in sys.argv
    if "--ensaio-t040" in sys.argv and "--previa-t040" in sys.argv:
        sys.exit("rode as duas partes da T040 em separado")
    if ensaio and os.environ.get("RUSTINHO_CENARIOS"):
        sys.exit("o ensaio da T040 roda sozinho")
    estatico(placar)
    for p in ("Xvfb", "xdotool", "import"):
        if not shutil.which(p):
            sys.exit(f"falta o programa {p}")
    if not os.path.exists(PROGRAMA):
        sys.exit(f"compile antes: cargo build -p rustinho ({PROGRAMA})")
    fotos = ARGS[0] if ARGS else tempfile.mkdtemp(prefix="rustinho-fotos-pendencias-")
    os.makedirs(fotos, exist_ok=True)
    if subprocess.run(["xdpyinfo", "-display", TELA], capture_output=True).returncode == 0:
        sys.exit(f"a tela virtual {TELA} já está em uso")
    xvfb_log = open(os.path.join(fotos, "xvfb.log"), "w")
    xvfb = subprocess.Popen(tela_virtual.xvfb(TELA, "1440x1000x24"), stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    raiz = tempfile.mkdtemp(prefix="rustinho-lojas-pendencias-")
    # RUSTINHO_CENARIOS=cen_a,cen_b roda só esses (as sabotagens); os ESPERADOS de fora deles não são cobrados.
    so = [c for c in os.environ.get("RUSTINHO_CENARIOS", "").split(",") if c]
    cenarios = [c for c in CENARIOS if not so or c.__name__ in so]
    if so and len(cenarios) != len(so):
        sys.exit(f"cenário desconhecido em RUSTINHO_CENARIOS: {so}")
    try:
        for cen in ([ensaio_t040] if ensaio else cenarios):
            try:
                cen(placar, fotos, raiz)
            except Exception as e:  # o código de antes cai aqui: o caso reprova, o roteiro segue
                placar.ok(f"{cen.__name__} chegou ao fim ({type(e).__name__}: {e})", False)
        for codigo in ([] if so or ensaio else ESPERADOS):
            if codigo not in CONFERIDOS:
                placar.ok(f"{codigo}: a conferência não rodou", False)
        # T-12 tem cenário próprio (cen_disputa). T-19 não entra neste placar: os cinco roteiros antigos
        # (telas_importar_cadastros.py, telas_layout_72.py, qml_t108_importacao_compartilhada.py,
        # telas_compras_trocas_t054.py e telas_importar_cadastros_rolagem.py) são roteiros de tela próprios, que a CI e
        # as rodadas rodam e exigem com 0 errados (T039 I3: nada de "não se aplica" ao lado do placar verde).
        erros = []
        for log in placar.logs:
            if os.path.exists(log):
                with open(log, errors="replace") as fh:
                    erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("T-17: nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        if not ensaio:
            shutil.rmtree(raiz, ignore_errors=True)
        else:
            print("lojas fictícias preservadas em", raiz)
        xvfb.terminate()
        try:
            xvfb.wait(10)
        except subprocess.TimeoutExpired:
            xvfb.kill()
    print("fotos em", fotos)
    extra = f", {len(placar.nao_se_aplicam)} não se aplicam" if placar.nao_se_aplicam else ""
    print(f"RESULTADO: {placar.certos} certos, {placar.errados} errados{extra}")
    sys.exit(0 if placar.errados == 0 else 1)


if __name__ == "__main__":
    main()
