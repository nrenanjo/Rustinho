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
  T-02  Triagem: os três cartões com os textos do contrato §2; o cartão com 0 não aparece; o filtro por fornecedor;
        o "Desfazer" do cartão de certezas ("Manter" não muda nada; "Desfazer" desfaz o lote).
  T-03  Tab: caixa de marcar e depois o nome, em cada linha; Espaço na caixa marca e desmarca; Espaço no nome digita;
        nenhum Ctrl+Espaço; Ctrl+Enter cadastra; "Falta conferir N linhas" leva o foco a uma linha com problema.
  T-03b 2.000 linhas marcadas, 30 nomes mudados espalhados por 10 páginas: o Cadastrar grava as 2.000 com os nomes
        certos (M-27d: a tela que mandasse só a página visível reprova).
  T-04  "Não é peça nova?" > "Já existe: escolher a peça" abre a busca com a descrição do item.
  T-05  Descartar 2 e cadastrar (operadora): a senha do gerente é pedida uma vez; sem a senha, nada muda.
  T-06  Escolhas: Enter sem opção pede a opção; 1/2/3 marcam; nada gravado antes de avançar; "Pular" e "Anterior".
  T-07  "Fazer o mesmo nos outros N iguais": a pergunta com "Fazer nos N" e "Só neste"; "Só neste" grava um só.
  T-08  Fim: o título, os números (com "2 descartadas" e a frase do "Não lançar"), o preço aberto só com custo 0 e o
        "Abrir Compras" com a pílula "Prontas para lançar".
  T-09  "Ver o que foi feito": o lote, os itens e o Desfazer.
  T-09b No Início, a notificação `xml_certezas`: sem "Entendi"; "Desfazer" pergunta "Desfazer este lote?" e "Manter"
        não muda nada; "Ver a lista" abre os itens do lote e depois a notificação some.
  T-10  A prévia velha (outro computador muda as pendências): a frase, "Conferir de novo", e o nome mudado continua.
  T-11  Queda: 20 nomes mudados e 5 desmarcadas, "Guardado às", o processo morto, reabrir: tudo de volta; outro
        usuário não vê o trabalho.
  T-11b A mesma queda, de volta pelo Início: "Pendências de identificação" com "Continuar" abre o assistente onde parou.
  T-12  Quem não pode resolver a disputa vê "Para isto, chame um gerente." (precisa de uma disputa entre caixas).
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
"""
import os
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import time

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, AQUI)
os.environ.setdefault("RUSTINHO_TELA", ":87")
from telas_navegacao_casos import PROGRAMA, SENHA, TELA, Placar, ler, montar_loja, por_fora, xdo  # noqa: E402

RAIZ = os.path.dirname(os.path.dirname(AQUI))
QML = os.path.join(RAIZ, "app", "qml")
ARGS = [a for a in sys.argv[1:] if not a.startswith("--")]

TELA_ASSISTENTE = "TelaPendenciasXml"
DOC_FORN = "11222333000181"
NOME_FORN = "DISTRIBUIDORA DE AUTOPECAS EXEMPLO LTDA"
DOC_OUTRO = "44555666000172"
NOME_OUTRO = "OUTRA DISTRIBUIDORA TESTE LTDA"
AGORA = "2026-12-01T00:00:00Z"
TEXTO_VELHA = "Os cadastros mudaram desde a conferência. Confira de novo."
FRASE_GERENTE = "Para isto, chame um gerente."
PEDIDO_SENHA = "Senha do gerente"
AVISO_NOME_VAZIO = "Escreva um nome para esta peça."
ACAO_AVISO = "Resolver com o assistente"

# As conferências que têm de rodar (T038, lacunas de cobertura): cada código entra em CONFERIDOS na 1ª conferência
# dele; no fim, o que faltar reprova.
ESPERADOS = ("T-NV", "T-AI", "T-13")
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
    n = (resto.split("|") + ["0"] * 6)[:6]
    try:
        linhas_, total, marcadas, mudados, desmarcadas = (int(x) for x in n[:5])
    except ValueError:
        return None
    return {"pagina": pagina, "linhas": linhas_, "total": total, "marcadas": marcadas, "mudados": mudados,
            "desmarcadas": desmarcadas}


def foco(t):
    v = linha(t, "TESTE_FOCO:")
    return v[-1] if v else ""


def pilha(t):
    v = linha(t, "TESTE_PILHA:")
    return int(v[-1]) if v and v[-1].isdigit() else -1


def textos_visiveis(t):
    """Os textos à vista (sem as linhas de medida do despejo, que começam com NOME:)."""
    return [tx for _, _, tx in t if not re.match(r"^[A-Z_]+:", tx)]


def tem_texto(t, pedaco):
    return any(pedaco in tx for tx in textos_visiveis(t))


def clicar_obj(r, nome):
    """Clica no centro do item com esse objectName (as linhas GEO: trazem o centro nas duas primeiras colunas)."""
    for x, y, tx in r.textos():
        if tx.startswith(f"GEO:{nome}:"):
            r.clicar_em(int(x), int(y))
            time.sleep(0.6)
            return True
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
        # T-14: o giro só existe no "Separando os itens…" e no gravar, curtos demais para a foto; por isso a regra é
        # conferida no arquivo: todo BusyIndicator para e some com o movimento reduzido.
        giros = re.findall(r"BusyIndicator\s*\{(.*?)\n\s*\}", fonte, re.S)
        placar.ok("T-14: todo giro da tela para e some com o movimento reduzido",
                  bool(giros) and all(re.search(r"running:\s*!Tema\.movimentoReduzido", g)
                                      and re.search(r"visible:\s*!Tema\.movimentoReduzido", g) for g in giros),
                  f"{len(giros)} giro(s)")
    imp = open(os.path.join(QML, "ImportarCadastros.qml"), encoding="utf-8").read()
    placar.ok("T-01: a aba \"Pendências\" não existe mais em Importar cadastros",
              "Pendências de identificação XML" not in imp and "abaPendencias" not in imp)


# ---------------------------------------------------------------------------------------------------- cenários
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
        placar.ok("T-01: a faixa de Peças mostra \"Resolver com o assistente\"",
                  r.esperar(lambda: r.tem("Resolver com o assistente"), 10), r.foto("-faixa"))
        antes = pilha(r.textos())
        placar.ok("T-01: a faixa abre o assistente", clicar_obj(r, "botaoPendenciasXml") and pronto(r), r.foto("-aberto"))
        t = r.textos()
        placar.ok("T-01: o assistente entra por cima de Peças (a pilha cresce)", pilha(t) == antes + 1, r.foto("-pilha"))
        placar.ok("T-01: dentro do assistente não há a aba \"Pendências\"",
                  not tem_texto(t, "Pendências de identificação XML"))
        # T-02: os cartões (a certeza já foi associada sozinha ao abrir).
        placar.ok("T-02: o cartão das certezas diz \"1 já associada\"",
                  geo(t, "cartaoCertezas") and tem_texto(t, "1 já associada"), r.foto("-cartoes"))
        placar.ok("T-02: o cartão das novas diz \"4 peças novas\"", geo(t, "cartaoNovas") and tem_texto(t, "4 peças novas"))
        placar.ok("T-02: o cartão das escolhas diz \"2 precisam da sua escolha\"",
                  geo(t, "cartaoEscolhas") and tem_texto(t, "2 precisam da sua escolha"))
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
    # T-02: o filtro por fornecedor (a compra abre filtrada); o cartão com 0 não aparece.
    r = abrir(placar, pasta, TELA_ASSISTENTE, {"fornecedorDocumento": DOC_OUTRO}, fotos, "t038-filtro")
    try:
        r.entrar("Ana")
        pronto(r)
        t = r.textos()
        placar.ok("T-02: o filtro por fornecedor aparece com o nome dele",
                  geo(t, "filtroFornecedorAtivo") and tem_texto(t, NOME_OUTRO), r.foto("-filtro"))
        placar.ok("T-02: filtrado, só a nova do outro fornecedor (\"1 peça nova\")", tem_texto(t, "1 peça nova"))
        placar.ok("T-02: o cartão com 0 (escolhas) não aparece", not geo(t, "cartaoEscolhas"))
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
        placar.ok("T-02: sem escolhas, o cartão das escolhas não aparece", not geo(r.textos(), "cartaoEscolhas"))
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
        # T-03: o Tab passa pela caixa e depois pelo nome.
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
        tecla("Tab")
        placar.ok("T-03: depois do nome, a caixa da linha seguinte", foco(r.textos()) == "caixaLinha1")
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
        # T-04: Enter numa linha: "Não é peça nova?" e "Já existe: escolher a peça" abre a busca com a descrição.
        clicar_obj(r, "nomeLinha2")
        placar.ok("T-03: o clique no nome de outra linha deixa o foco nele", foco(r.textos()) == "nomeLinha2",
                  f"foco={foco(r.textos())!r}")
        tecla("Return")
        placar.ok("T-04: o Enter na linha pergunta \"Não é peça nova?\"",
                  r.esperar(lambda: r.tem("Não é peça nova?"), 4), r.foto("-acoes"))
        placar.ok("T-04: \"Já existe: escolher a peça\" está lá", clicar_obj(r, "acaoJaExiste"))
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
    # O aviso nasce minimizado (categoria de atenção): no quadrado não há o botão da ação. Expandido de antemão,
    # como no telas_texto_puro.py (aviso_minimizado.backup).
    por_fora(pasta, "".join(sql_pendencia(f"a{i}", f"NOVA-AI{i}", f"PECA DO AVISO {i}") for i in range(2))
             + "INSERT INTO config (chave, valor) VALUES ('aviso_minimizado.xml_pendencias', '0')"
               " ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor;")
    r = abrir(placar, pasta, "TelaInicio", {}, fotos, "t038-aviso-inicio")
    try:
        r.entrar("Ana")
        conferir(placar, "T-AI", "o Início mostra \"2 itens de XML esperam virar peça.\"",
                 r.esperar(lambda: r.tem("2 itens de XML esperam virar peça."), 10), r.foto("-aviso"))
        conferir(placar, "T-AI", f"o aviso tem \"{ACAO_AVISO}\"", r.tem(ACAO_AVISO))
        antes = pilha(r.textos())
        r.clicar(ACAO_AVISO)
        conferir(placar, "T-AI", "o clique abre o assistente na triagem",
                 pronto(r) and (modelo(r.textos()) or {}).get("pagina") == "triagem", r.foto("-assistente"))
        t = r.textos()
        conferir(placar, "T-AI", "a tela aberta é o TelaPendenciasXml (com o cartão das 2 peças novas)",
                 bool(geo(t, "telaPendenciasXml")) and bool(geo(t, "cartaoNovas")) and tem_texto(t, "2 peças novas"))
        conferir(placar, "T-AI", "o assistente entrou na pilha (uma tela a mais)",
                 antes >= 0 and pilha(t) == antes + 1, f"antes {antes}, agora {pilha(t)}")
        tecla("Escape")
        conferir(placar, "T-AI", "o Esc volta ao Início",
                 antes >= 0 and esperar(lambda: pilha(r.textos()) == antes, 5), r.foto("-volta"))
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
            tecla("Return")
            r.esperar(lambda: r.tem("Não é peça nova?"), 4)
            clicar_obj(r, "acaoDescartar")
            time.sleep(0.6)
        t = r.textos()
        placar.ok("T-05: o aviso do gerente para descartar 2 itens",
                  geo(t, "avisoDescarte") and tem_texto(t, "Para descartar 2 itens, um gerente precisa confirmar."),
                  r.foto("-aviso"))
        antes = pendentes(pasta)
        clicar_obj(r, "botaoCadastrar")
        placar.ok("T-05: o Cadastrar pede a senha do gerente", r.esperar(lambda: r.tem(PEDIDO_SENHA), 5), r.foto("-senha"))
        tecla("Escape")
        time.sleep(1)
        placar.ok("T-05: sem a senha, nada muda", pendentes(pasta) == antes and lotes(pasta) == 0, r.foto("-semsenha"))
        clicar_obj(r, "botaoCadastrar")
        r.esperar(lambda: r.tem(PEDIDO_SENHA), 5)
        digitar(SENHA["Ana"])
        tecla("Return")
        gravou = esperar(lambda: pendentes(pasta) == 0, 15)
        placar.ok("T-05: com a senha, as 3 cadastradas e as 2 descartadas", gravou, r.foto("-gravou"))
        placar.ok("T-05: a senha do gerente foi pedida uma vez só", not r.tem(PEDIDO_SENHA), r.foto("-umavez"))
        # T-08: o Fim.
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "fim" else None)(modelo(r.textos())), 8)
        t = r.textos()
        placar.ok("T-08: o Fim abre depois do último lote", m, r.foto("-fim"))
        placar.ok("T-08: o título \"Pronto: as 5 pendências foram resolvidas.\"",
                  tem_texto(t, "Pronto: as 5 pendências foram resolvidas."))
        placar.ok("T-08: o quinto número \"2 descartadas\"", tem_texto(t, "2 descartadas"))
        placar.ok("T-08: a frase do \"Não lançar\"", tem_texto(t, "Não lançar"))
        placar.ok("T-08: o preço aberto aparece (uma peça com custo 0)", geo(t, "botaoPrecoAberto"))
        clicar_obj(r, "botaoPrecoAberto")
        placar.ok("T-08: a lista do preço aberto traz só a de custo 0",
                  r.tem("PECA SEM CUSTO NO XML") and not r.tem("PECA PARA DESCARTE 2"), r.foto("-precoaberto"))
        placar.ok("T-08: \"Abrir Compras\" abre Compras com \"Prontas para lançar\"",
                  clicar_obj(r, "botaoAbrirCompras") and r.esperar(lambda: r.tem("Prontas para lançar"), 6),
                  r.foto("-compras"))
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
             + sql_pendencia("n1", "NOVA-L10", "PECA NOVA DO LOTE")
             # Atenção nasce minimizada (avisos.rs): expandida de antemão, como no cen_aviso_inicio.
             + "INSERT INTO config (chave, valor) VALUES ('aviso_minimizado.xml_certezas', '0')"
               " ON CONFLICT(chave) DO UPDATE SET valor = excluded.valor;")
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
        r.clicar("Ver a lista")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "lote" else None)(modelo(r.textos())), 6)
        placar.ok("T-09b: \"Ver a lista\" abre os itens do lote",
                  m and r.tem("PECA CERTEZA C1") and r.tem("PECA CERTEZA C2"), r.foto("-lista"))
        placar.ok("T-09b: o lote ficou visto", um(pasta, "SELECT visto FROM xml_lote WHERE tipo = 'certezas'") == 1)
        tecla("Escape")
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
    """Muda o nome das primeiras `quantos` linhas (Tab da caixa ao nome) e desmarca as `desmarcar` seguintes."""
    clicar_obj(r, "nomeLinha0")
    for i in range(quantos):
        tecla("End")
        digitar(" Q")
        tecla("Tab", repetir=2)
    for _ in range(desmarcar):
        tecla("shift+Tab")
        tecla("space")
        tecla("Tab", repetir=3)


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
        mudar_nomes(r, 20, 5)
        m = modelo(r.textos())
        placar.ok("T-11: 20 nomes mudados e 5 desmarcadas", m and m["mudados"] == 20 and m["desmarcadas"] == 5,
                  r.foto("-mudados"))
        # O "Guardado às" já aparece no primeiro guardado (ao entrar nas novas); o das mudanças vem 2 s depois da
        # última (RascunhoDaTela, espera de 2000 ms). Sem esperar, a queda leva só o primeiro.
        time.sleep(3.5)
        placar.ok("T-11: \"Guardado às\" aparece",
                  r.esperar(lambda: geo(r.textos(), "guardadoAs") and r.tem("Guardado às"), 8), r.foto("-guardado"))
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
        clicar_obj(r, "botaoRevisarNovas")
        m = esperar(lambda: (lambda x: x if x and x["pagina"] == "novas" else None)(modelo(r.textos())), 30)
        foto_inicio = r.foto("-inicio")
        placar.ok("T-03b: 2.000 marcadas de 2.000", m and m["marcadas"] == 2000 and m["total"] == 2000, foto_inicio)
        placar.ok("E-01g: no máximo 400 linhas no modelo (a janela da lista, não a lista inteira)",
                  m and m["linhas"] <= 400, f"linhas={m and m['linhas']}")
        clicar_obj(r, "nomeLinha0")
        atual = 0
        for k in range(30):
            alvo = k * 67  # 0, 67, …, 1943: as 10 páginas de 200
            if alvo > atual:
                xdo("key", "--delay", "4", "--repeat", str(2 * (alvo - atual)), "Tab")
            time.sleep(0.4)
            atual = alvo
            tecla("End")
            digitar(" ZQ")
        m = modelo(r.textos())
        placar.ok("T-03b: 30 nomes mudados, longe da página à vista", m and m["mudados"] == 30, r.foto("-mudados"))
        clicar_obj(r, "botaoCadastrar")
        gravou = esperar(lambda: um(pasta, "SELECT COUNT(*) FROM produto") == total_pecas + 2000, 120)
        placar.ok("T-03b: o Cadastrar grava as 2.000", gravou, r.foto("-gravou"))
        placar.ok("T-03b: os 30 nomes mudados foram gravados",
                  um(pasta, "SELECT COUNT(*) FROM produto WHERE nome LIKE '% ZQ'") == 30)
        placar.ok("T-03b: nenhuma pendência ficou", pendentes(pasta) == 0)
    finally:
        r.fechar()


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
    """T-13: a regra C4 da L5 (contraste dos textos à vista) na página aberta."""
    x, y, _, _ = l5.janela()
    xdo("mousemove", str(x + 2), str(y + 2))
    time.sleep(0.2)
    linhas = r.textos()
    caminho, img, (w, h) = foto_janela(l5, r, f"-contraste-{rotulo}")
    textos, toques = l5.ler_medidas(linhas)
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
        outra = next((im for g, cx, im in passos if g != f and cx.get(f) == caixa), None)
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
    for nome_tema in ("cinza", "amoled", "roxo"):
        pasta = loja(raiz, f"contraste-{nome_tema}")
        chave, valor = l5.tema.TEMA_NO_BANCO[nome_tema]
        l5.tema.gravar_tema(pasta, chave, valor)
        pecas = produtos(pasta, 1)
        sql = sql_certeza(pasta, "c1", "CERT-C01", pecas[0])
        sql += "".join(sql_pendencia(f"n{i}", f"NOVA-C{i}0", f"PECA DO CONTRASTE {i}") for i in range(3))
        sql += sql_pendencia("d1", "DUPLA-C01", "FILTRO IGUAL DO CONTRASTE")
        sql += sql_pendencia("d2", "DUPLA-C02", "FILTRO IGUAL DO CONTRASTE")
        sql += sql_pendencia("e1", "Z1", "PECA FRACA DO CONTRASTE", "codigo_fraco_sem_gtin")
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
        finally:
            r.fechar()


CENARIOS = [cen_triagem, cen_novas, cen_nome_vazio, cen_descartes, cen_escolhas, cen_escolha_textos, cen_lote, cen_aviso_inicio, cen_velha,
            cen_queda, cen_2000, cen_tamanhos, cen_contraste]


def main():
    placar = Placar()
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
    xvfb = subprocess.Popen(["Xvfb", TELA, "-screen", "0", "1440x1000x24"], stdout=xvfb_log, stderr=xvfb_log)
    time.sleep(1)
    raiz = tempfile.mkdtemp(prefix="rustinho-lojas-pendencias-")
    try:
        for cen in CENARIOS:
            try:
                cen(placar, fotos, raiz)
            except Exception as e:  # o código de antes cai aqui: o caso reprova, o roteiro segue
                placar.ok(f"{cen.__name__} chegou ao fim ({type(e).__name__}: {e})", False)
        for codigo in ESPERADOS:
            if codigo not in CONFERIDOS:
                placar.ok(f"{codigo}: a conferência não rodou", False)
        placar.nao_se_aplica("T-12", "precisa de uma disputa entre caixas (sync_conflito em produto_fornecedor), "
                                     "montada só pela troca de dados de dois computadores; a frase está no "
                                     "TelaPendenciasXml.qml (linhaGerente) e o caminho no roteiro manual")
        placar.nao_se_aplica("T-19", "os roteiros antigos rodam à parte: telas_importar_cadastros.py, "
                                     "telas_layout_72.py, qml_t108_importacao_compartilhada.py, "
                                     "telas_compras_trocas_t054.py e telas_importar_cadastros_rolagem.py")
        erros = []
        for log in placar.logs:
            if os.path.exists(log):
                with open(log, errors="replace") as fh:
                    erros += [ln.strip() for ln in fh if "TypeError" in ln or "ReferenceError" in ln]
        placar.ok("T-17: nenhum TypeError/ReferenceError nos registros", not erros, "; ".join(erros[:3]))
    finally:
        shutil.rmtree(raiz, ignore_errors=True)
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
