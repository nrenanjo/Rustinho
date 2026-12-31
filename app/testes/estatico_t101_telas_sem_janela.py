#!/usr/bin/env python3
"""T101 C17. A lista de dependências da janela principal deve permanecer vazia.

C0 a C16. A tolerância de NAO_SUPORTADO limitava a quantidade máxima por arquivo,
contexto e assinatura. Remover uma ocorrência tolerada é permitido e
não gera AUSENTE. A assinatura usa motivo, origens, posição relativa e
tokens da instrução. Comentários e espaços entre tokens ficam fora dela.

Também reprova um `delete` novo nas telas (DELETES).
"""

import argparse
from bisect import bisect_right
from collections import Counter, defaultdict
from pathlib import Path
import json
import re
import sys

DADOS = "app/testes/dados/t101_janela.tsv"
PASTAS = ("app/qml", "app/base")
MAIN = "app/qml/Main.qml"
SERVICO = "app/base/ServicosDaTela.qml"
ESCOLHER = "app/qml/EscolherPeca.qml"
SEGUIR = "app/qml/SeguirFoco.qml"
CABECALHO = "arquivo\tcategoria\tmembro\tcontexto\tcontagem"
ID = re.compile(r"(?:[^\W\d]|[$])[$\w]*")
TOKEN = re.compile(r'[$\w]+|\.\.\.|===|!==|=>|\?\.|\?\?|&&|\|\||==|!=|\+\+|--|[^\s]')
ASPAS = re.compile(r""""(?:\\[\s\S]|[^"\\\r\n])*"|'(?:\\[\s\S]|[^'\\\r\n])*' """, re.X)
REGEX = re.compile(r"/(?:\\[^\r\n]|\[(?:\\[^\r\n]|[^]\\\r\n])*\]|[^[/\\\r\n])+/[a-z]*")
ANTES_REGEX = set("( [ { = : , ; ! ? => && || ?? return throw case else do".split())
NATIVOS = {"activeFocusItem", "activeFocusItemChanged", "width", "height", "close", "contentItem", "overlay"}
RECONHECER_ALIASES = True
LADO_SEGURO = True
RECONHECER_ANCESTRAL = True
ESCOPO_VAR_QML = True
ESCOPO_LACO = True
CONTEXTO_PROPRIEDADE = True
NOMES_JANELA = {"janela", "janelaAoSair", "_janelaDoRegistro"}
CONTROLES = {"if", "for", "while", "switch", "with", "catch"}
INICIA_EXPR = ANTES_REGEX | set(
    "of in instanceof const let var typeof void delete new yield await else do if while for switch with".split()
)
CONTINUA = set(". ?. ( [ + - * / % ? : && || ?? & | ^ = < > == != === !== in instanceof".split())
FECHAS = {")", "]", "}"}
TERMOS = FECHAS | {",", ";"}
ABRES = {"(", "[", "{"}


def eh_controle(anterior, penultimo):
    return anterior in CONTROLES and penultimo not in (".", "?.")


def tokens(texto, lexemas=None):
    def codigo(i, interpolacao=False):
        anterior = penultimo = ""
        parenteses = []
        fim_controle = False
        chaves = 0
        while i < len(texto):
            c = texto[i]
            if c.isspace():
                i += 1
                continue
            if texto.startswith("//", i):
                fim = texto.find("\n", i)
                i = len(texto) if fim < 0 else fim
                continue
            if texto.startswith("/*", i):
                i = texto.index("*/", i + 2) + 2
                continue
            if c == chr(96):
                yield "<literal>", i
                trecho = i
                i += 1
                while i < len(texto) and texto[i] != chr(96):
                    if texto[i] == "\\":
                        i += 2
                    elif texto.startswith("$" + "{", i):
                        if lexemas is not None:
                            lexemas[i + 1] = texto[trecho:i]
                        yield "{", i + 1
                        i = yield from codigo(i + 2, True)
                        trecho = i
                    else:
                        i += 1
                if i >= len(texto):
                    raise ValueError("template sem fecho")
                penultimo, anterior = anterior, "<literal>"
                fim_controle = False
                if lexemas is not None:
                    lexemas[i] = texto[trecho:i + 1]
                yield anterior, i
                i += 1
                continue
            if c == "}" and interpolacao and chaves == 0:
                yield "}", i
                return i + 1
            if c == "{":
                chaves += 1
            elif c == "}":
                chaves -= 1
            if c in "\"'":
                m = ASPAS.match(texto, i)
                if not m:
                    raise ValueError("string sem fecho")
                valor = m[0]
            elif (c == "/" and (not anterior or anterior in ANTES_REGEX or fim_controle)
                  and not (penultimo in (".", "?.") and ID.fullmatch(anterior))
                  and (m := REGEX.match(texto, i))):
                valor = "<regex>"
                if lexemas is not None:
                    lexemas[i] = m[0]
            else:
                m = TOKEN.match(texto, i)
                valor = m[0]
            yield valor, i
            if valor == "(":
                parenteses.append(eh_controle(anterior, penultimo))
            fim_controle = valor == ")" and bool(parenteses) and parenteses.pop()
            penultimo, anterior = anterior, valor
            i = m.end()
        if interpolacao:
            raise ValueError("interpolação sem fecho")

    return list(codigo(0))


def chave(s):
    if s[:1] not in ("'", '"'):
        return ""
    return re.sub(r"\\(?:u([0-9a-fA-F]{4})|x([0-9a-fA-F]{2})|(.))",
                  lambda m: m[3] or chr(int(m[1] or m[2], 16)), s[1:-1])


def delimitadores(ts):
    pilha = []
    fechamentos = {")": "(", "]": "[", "}": "{"}
    pares = {}
    for i, t in enumerate(ts):
        if t in ABRES:
            pilha.append(i)
        elif t in fechamentos:
            if not pilha or ts[pilha[-1]] != fechamentos[t]:
                raise ValueError(f"delimitador sem abertura no token {i}")
            j = pilha.pop()
            pares[i], pares[j] = j, i
    if pilha:
        raise ValueError(f"delimitador sem fecho no token {pilha[-1]}")
    return pares


class Sintaxe:
    def __init__(self, texto):
        self.lexemas = {}
        self.tokens = tokens(texto, self.lexemas)
        self.ts = [t for t, _ in self.tokens] + [""] * 5
        self.ds = delimitadores(self.ts)
        self.linhas = [m.start() for m in re.finditer("\n", texto)]
        self.numeros = [bisect_right(self.linhas, pos) for _, pos in self.tokens]
        self.pais = {}
        self.controles = set()
        pai = None
        for i, (t, _) in enumerate(self.tokens):
            self.pais[i] = pai
            if t in ABRES:
                if t == "(" and eh_controle(self.ts[i - 1], self.ts[i - 2]):
                    self.controles.add(self.ds[i])
                pai = i
            elif t in FECHAS:
                pai = self.pais[self.ds[i]]

        self.indices = {
            i for i, (t, _) in enumerate(self.tokens) if t == "[" and
            (self.receptor(i - 1) or self.ts[i - 1] == "?." and self.receptor(i - 2))
        }
        self.contextos = defaultdict(list)
        self.qml = {}
        self.bindings = {}
        self.rotulos_qml = {}
        self.escopos = defaultdict(list)
        self.componentes()
        self.lacos()
        self.formais = set()
        self.parametros()

    def receptor(self, i):
        t = self.ts[i]
        if t == ")":
            return i not in self.controles
        if t in ("]", "<literal>", "<regex>") or t[:1] in ("'", '"'):
            return True
        return bool(ID.fullmatch(t) or t.isdecimal()) and (
            t not in INICIA_EXPR or self.ts[i - 1] in (".", "?.")
        )

    def sem_parenteses(self, inicio, fim):
        while self.ts[inicio] == "(" and self.ds[inicio] == fim - 1:
            inicio += 1
            fim -= 1
        return inicio, fim

    def inicio_receptor(self, i):
        if self.ts[i] not in (")", "]"):
            return self.inicio_ref(i)
        abre = self.ds[i]
        if abre in self.indices or self.ts[i] == ")" and self.receptor(abre - 1):
            anterior = abre - 1 - (self.ts[abre - 1] == "?.")
            return self.inicio_receptor(anterior)
        return self.inicio_ref(abre)

    def acesso(self, i):
        t, seguinte = self.ts[i:i + 2]
        if t in (".", "?.") and ID.fullmatch(seguinte):
            return seguinte, i + 2
        if t == "?." and seguinte == "[":
            i += 1
        if i in self.indices:
            fecha = self.ds[i]
            a, b = self.sem_parenteses(i + 1, fecha)
            nome = chave(self.ts[a]) if b == a + 1 else ""
            return nome or "<indice>", fecha + 1
        return "", i

    def inicio_ref(self, i):
        while i > 0:
            if i in self.indices:
                i -= 2 if self.ts[i - 1] == "?." else 1
            elif self.ts[i - 1] in (".", "?."):
                i -= 2
            else:
                break
            if self.ts[i] in (")", "]"):
                i = self.ds[i]
        return i

    def envolver(self, inicio, fim):
        while (self.ts[inicio - 1] == "(" and self.ds[inicio - 1] == fim
               and fim not in self.controles and not self.receptor(inicio - 2)):
            inicio -= 1
            fim += 1
        return inicio, fim

    def fim_ref(self, i, fim):
        return self.envolver(self.inicio_ref(i), fim)[1]

    def proximo(self, i):
        return self.ds[i] + 1 if self.ts[i] in ABRES else i + 1

    def fim_expr(self, inicio, parar=()):
        i = inicio
        ternarios = 0
        while (t := self.ts[i]):
            if (ASI and i > inicio and self.ts[i-1] in ("return", "break", "continue")
                    and self.numeros[i] > self.numeros[i-1]):
                break
            if t in TERMOS or t in parar or (t == ":" and not ternarios):
                break
            if (i > inicio and self.numeros[i] > self.numeros[i - 1]
                    and (self.receptor(i - 1) or self.ts[i - 1] in ("}", "++", "--"))
                    and t not in CONTINUA and not ternarios):
                break
            ternarios += (t == "?") - (t == ":")
            i = self.proximo(i)
        return i

    def fim_instrucao(self, i):
        t = self.ts[i]
        if t == "{":
            return self.proximo(i)
        if ASI and t == "do":
            fim = self.fim_instrucao(i + 1)
            if self.ts[fim:fim+2] == ["while", "("]:
                fim = self.proximo(fim+1)
                return fim + (self.ts[fim] == ";")
        if t in CONTROLES and self.ts[i + 1] == "(":
            fim = self.fim_instrucao(self.proximo(i + 1))
            if t == "if" and self.ts[fim] == "else":
                return self.fim_instrucao(fim + 1)
            return fim
        fim = self.fim_expr(i)
        return fim + (self.ts[fim] == ";")

    def acrescentar_contexto(self, i, fim, nome):
        self.contextos[i].append((fim, nome))

    def componentes(self):
        contas = defaultdict(int)
        listas = set()
        ternarios = defaultdict(int)
        grupos = {}
        ts = self.ts
        for i, (t, _) in enumerate(self.tokens):
            pai = self.pais[i]
            if t == "{" and (pai is None or pai in self.qml or pai in listas):
                tipo = ts[i - 1]
                if ts[i - 2] == "on":
                    tipo = ts[i - 3] + "." + tipo
                if tipo[:1].isupper():
                    filho = i + 1
                    identificador = ""
                    while filho < self.ds[i]:
                        if ts[filho:filho + 2] == ["id", ":"] and ID.fullmatch(ts[filho + 2]):
                            identificador = ts[filho + 2]
                            break
                        filho = self.proximo(filho)
                    if identificador:
                        nome = f"{tipo}#{identificador}"
                    else:
                        contas[pai, tipo] += 1
                        nome = f"{tipo}[{contas[pai, tipo]}]"
                    self.qml[i] = (tipo, identificador)
                    self.acrescentar_contexto(i, self.ds[i], nome)
            if (t == "{" and pai in self.qml and i not in self.qml
                    and ID.fullmatch(ts[i-1]) and (
                    i-2 == pai or ts[i-2] in (";", "}")
                    or self.numeros[i-2] < self.numeros[i-1] and self.receptor(i-2))):
                grupos[i] = ts[i-1]
            if pai not in self.qml and pai not in grupos:
                continue
            if t == "?":
                ternarios[pai] += 1
            if t != ":":
                continue
            if ternarios[pai]:
                ternarios[pai] -= 1
                continue
            ultimo = ts[i - 1]
            if not ID.fullmatch(ultimo):
                continue
            inicio = i - 1
            while ts[inicio - 1] == ".":
                inicio -= 2
            nome = "".join(ts[inicio:i])
            prefixo = grupos[pai] + "." if pai in grupos else ""
            self.rotulos_qml[i + 1] = prefixo + nome
            if pai in grupos:
                continue
            if ts[i + 1] == "[":
                listas.add(i + 1)
            fim = self.fim_instrucao(i + 1)
            if self.qml[pai][0] == "Connections" and nome == "target":
                self.bindings[i + 1] = fim
            evento = ultimo.startswith("on") and ultimo[2:3].isupper()
            if nome != "id":
                self.acrescentar_contexto(i + 1, fim, nome if evento else "property:" + nome)
            if ESCOPO_VAR_QML and (evento or ts[i + 1] == "{"):
                self.escopos[i + 1].append((fim, set(), True))

    def lacos(self):
        if ESCOPO_LACO:
            for fecha in sorted(self.controles):
                abre = self.ds[fecha]
                if self.ts[abre - 1] == "for":
                    fim = self.fim_instrucao(fecha + 1)
                    self.escopos[abre + 1].append((fim, set(), False))

    def nomes_padrao(self, i):
        t = self.ts[i]
        if t == "...":
            return self.nomes_padrao(i + 1)
        if ID.fullmatch(t):
            return {i}
        nomes = set()
        if t in ("{", "["):
            j = i + 1
            while j < self.ds[i]:
                if self.ts[j] == ",":
                    j += 1
                    continue
                fim = self.proximo(j)
                valor = fim + 1 if t == "{" and self.ts[fim] == ":" else j
                nomes.update(self.nomes_padrao(valor))
                j = self.fim_expr(valor)
                if j < self.ds[i] and self.ts[j] != ",":
                    break
        return nomes

    def parametros(self):
        ts = self.ts
        for i, (t, _) in enumerate(self.tokens):
            nome = ""
            if t in ("function", "catch"):
                abre = i + 1 + (ts[i + 1] == "*")
                if ID.fullmatch(ts[abre]):
                    nome = ts[abre]
                    abre += 1
                if ts[abre] != "(":
                    continue
                fecha = self.ds[abre]
                corpo = fecha + 1
                if ts[corpo] == ":":
                    corpo += 2
                    while ts[corpo] == "." and ID.fullmatch(ts[corpo + 1]):
                        corpo += 2
                if ts[corpo] != "{":
                    continue
            elif t == "=>":
                fecha = i - 1
                abre = self.ds[fecha] if ts[fecha] == ")" else fecha - 1
                corpo = i + 1
            else:
                continue
            ps = set()
            j = abre + 1
            limite = fecha if ts[fecha] == ")" else fecha + 1
            while j < limite:
                ps.update(self.nomes_padrao(j))
                while j < limite and ts[j] != ",":
                    j = self.proximo(j)
                j += 1
            fim = self.proximo(corpo) if ts[corpo] == "{" else self.fim_expr(corpo)
            self.formais.update(ps)
            self.escopos[abre + 1].append((fim, set(ts[j] for j in ps), t != "catch"))
            if nome:
                self.acrescentar_contexto(abre + 1, fim, nome)

    def declaracoes(self):
        declarados = {}
        ts = self.ts
        for i, (t, _) in enumerate(self.tokens):
            if t not in ("const", "let", "var") or ts[i - 1] in ("property", ".", "?."):
                continue
            j = i + 1
            while (nomes := self.nomes_padrao(j)):
                declarados.update((k, t) for k in nomes)
                j = self.proximo(j)
                if ts[j] == "=":
                    j = self.fim_expr(j + 1, {"of", "in"})
                if ts[j] != ",":
                    break
                j += 1
        return declarados


def inventario_c0(s, arquivo, texto, contrato, dispensados):
    ts, ds = s.ts, s.ds
    achados = defaultdict(list)
    escopos = [(len(s.tokens), {}, True)]
    contextos = []
    ids_conexao = {nome for tipo, nome in s.qml.values() if tipo == "Connections" and nome}
    conexoes = {inicio for inicio, (tipo, _) in s.qml.items() if tipo == "Connections"}
    regioes_conexao = []
    alvos_foco = s.alvos_foco
    janela_foco = set().union(*alvos_foco.values())
    sinais = {"app/qml/Campo.qml": "onJanelinhasAbertasChanged",
              "app/qml/TelaUsuarios.qml": "onActiveFocusItemChanged"}
    observadores = set()
    if arquivo in sinais and not s.nome_redefinido("ServicosDaTela"):
        observadores = {s.pais[j] for j in alvos_do_servico(s)
                        if s.tipo(j, "ServicosDaTela") == {"ServicosDaTela"}}

    painel_local = arquivo == ESCOLHER and ("Painel", "janela") in s.qml.values()
    declarados = s.declaracoes()
    # Pré-registra os nomes nos seus intervalos lexicais, inclusive os var
    # anteriores à sua atribuição. A travessia a seguir só altera os valores.
    pre = defaultdict(list)
    pilha = [(len(s.tokens), -1, True)]
    for i, (t, _) in enumerate(s.tokens):
        while i >= pilha[-1][0]:
            pilha.pop()
        for fim, _, funcao in sorted(s.escopos.get(i, ()), reverse=True):
            pilha.append((fim, i, funcao))
        if t == "{":
            pilha.append((ds[i] + 1, ~i, False))
        if i in declarados:
            dono = next(r for r in reversed(pilha) if r[2]) if declarados[i] == "var" else pilha[-1]
            pre[dono[1]].append(t)
    escopos[0][1].update(dict.fromkeys(pre[-1], "local"))

    def registrar(i, categoria, membro):
        linha = s.numeros[i]
        inicio = s.linhas[linha - 1] if linha else -1
        contexto = "/".join(nome for _, nome in contextos) or "-"
        achados[arquivo, categoria, membro, contexto].append((linha + 1, s.tokens[i][1] - inicio))

    def escopo_de(nome):
        for _, vinculos, _ in reversed(escopos):
            if nome in vinculos:
                return vinculos
        return None

    def vinculo(nome):
        escopo = escopo_de(nome)
        return None if escopo is None else escopo[nome]

    def suspeito(i, motivo, a=None, b=None):
        if False:
            assinatura = json.dumps(ts[a:b], ensure_ascii=False, separators=(",", ":")) if a is not None else ""
            registrar(i, "suspeita", motivo + assinatura)

    def leitura_foco(inicio, membro, fim):
        a = s.inicio_ref(inicio)
        a, fim = s.envolver(a, fim)
        anteriores = ts[max(0, a - 1):a]
        escrita = ts[fim] in ("=", "++", "--") or ts[fim + 1] == "=" and ts[fim] in "+-*/%|&^"
        return (
            membro == "activeFocusItem" and not s.acesso(fim)[0]
            and ts[fim] not in ("(", "?.") and not escrita and anteriores not in (
                ["++"], ["--"], ["delete"]
            )
        )

    def rolagem(i):
        return arquivo == SEGUIR and ts[i:i + 3] == ["seguir", ".", "rolagem"]

    def origem(i):
        t = ts[i]
        if i in s.formais:
            return "", i
        if t in ("ApplicationWindow", "Window"):
            a, fim_receptor = s.envolver(s.inicio_ref(i), i + 1)
            membro, fim = s.acesso(fim_receptor)
            if membro == "window":
                tipo = t + ".window"
                if (arquivo == SEGUIR and t == "Window" and ts[i - 1] in (".", "?.")
                        and (rolagem(i - 4) or vinculo(ts[i - 2]) == "rolagem")):
                    tipo = "foco:Window.window"
                return tipo, s.envolver(a, fim)[1]

        indice = s.pais[i]
        while indice is not None and ts[indice] == "(":
            indice = s.pais[indice]
        por_chave = indice in s.indices and s.sem_parenteses(indice + 1, ds[indice]) == (i, i + 1)
        nome = chave(t) if por_chave else t
        fim = ds[indice] + 1 if por_chave else i + 1
        simples = ts[i - 1] not in (".", "?.") and not por_chave
        valor = vinculo(t) if simples else None
        if valor == "foco":
            return "foco:alias", s.fim_ref(i, fim)
        if nome in NOMES_JANELA:
            if arquivo == "app/qml/SecaoComprar.qml" and ts[max(0, i - 4):i] == ["secao", ".", "dados", "."]:
                return "", i
            if simples and painel_local and nome == "janela":
                return "", i
            if valor in ("local", "parametro"):
                return "", i
            if valor == "ancestral":
                return "parent", s.fim_ref(i, fim)
            return nome, s.fim_ref(indice if por_chave else i, fim)
        if valor in ("janela", "ancestral"):
            return ("parent" if valor == "ancestral" else "alias"), s.fim_ref(i, fim)
        return "", i

    def origem_rhs(i):
        while ts[i] == "(":
            i += 1
        if rolagem(i) and not s.acesso(i + 3)[0]:
            return "rolagem", ()
        if arquivo == SEGUIR and vinculo(ts[i]) == "rolagem":
            fim = s.fim_expr(i)
            a, b = s.sem_parenteses(i, fim)
            janela = [ts[i], ".", "Window", ".", "window"]
            expr = ts[a:b]
            if expr in ([ts[i], "?", *janela, ":", "null"], [ts[i], "&&", *janela]):
                return "foco", (i + 4,)
        while ts[i]:
            if vinculo(ts[i]) == "ancestral" and ts[i - 1] not in (".", "?."):
                fim = s.fim_ref(i, i + 1)
                if ts[fim] in TERMOS or not ts[fim] or s.numeros[fim] > s.numeros[i]:
                    return ("ancestral" if LADO_SEGURO else "local"), ()
            tipo, fim = origem(i)
            if tipo and tipo != "parent":
                if s.acesso(fim)[0] or ts[fim] in ("?", "&&", "===", "!==", "==", "!=", "(", "+", "-"):
                    return "local", ()
                if tipo.startswith("foco:"):
                    return "foco", (i,)
                return "janela", ()
            membro, proximo = s.acesso(s.fim_ref(i, i + 1))
            if not membro or membro == "<indice>":
                break
            if membro == "parent" and not s.acesso(proximo)[0]:
                return "ancestral", ()
            i = proximo - (2 if ts[proximo - 1] == "]" else 1)
        return "local", ()

    def observar_foco(i, tipo, membro, fim):
        if leitura_foco(i, membro, s.acesso(fim)[1]):
            return True
        if membro or ts[fim:fim + 2] == ["?.", "("] or ts[fim] == "(":
            return False
        if tipo == "foco:Window.window":
            return i in foco_rhs or i in janela_foco
        if i in declarados:
            return True
        nome = ts[i]
        for guarda in ([nome, "?"], [nome, "&&"], [nome, "!==", "null", "?"]):
            a = i + len(guarda)
            if ts[i:a + 3] == [*guarda, nome, ".", "activeFocusItem"]:
                if leitura_foco(a, "activeFocusItem", a + 3):
                    return True
        return False

    foco_rhs = set()

    for i, (t, _) in enumerate(s.tokens):
        while escopos and i >= escopos[-1][0]:
            escopos.pop()
        while contextos and i >= contextos[-1][0]:
            contextos.pop()
        contextos.extend(sorted(s.contextos.get(i, ()), reverse=True))
        while regioes_conexao and i >= ds[regioes_conexao[-1]]:
            regioes_conexao.pop()
        if i in conexoes:
            regioes_conexao.append(i)
        for fim, ps, funcao in sorted(s.escopos.get(i, ()), reverse=True):
            nomes = dict.fromkeys(pre[i], "local")
            nomes.update(dict.fromkeys(ps, "parametro"))
            escopos.append((fim, nomes, funcao))
        if t == "{":
            escopos.append((ds[i] + 1, dict.fromkeys(pre[~i], "local"), False))

        declaracao = declarados.get(i)
        if declaracao or (ID.fullmatch(t) and ts[i - 1] not in (".", "?.") and ts[i + 1] == "="):
            if declaracao == "var":
                vinculos = next(d for _, d, funcao in reversed(escopos) if funcao)
            elif declaracao:
                vinculos = escopos[-1][1]
            else:
                vinculos = escopo_de(t)
            if vinculos is not None and (declaracao != "var" or ts[i + 1] == "="):
                valor, exceto = origem_rhs(i + 2) if ts[i + 1] == "=" else ("local", ())
                if declaracao or valor != "local" or vinculos is escopos[-1][1]:
                    vinculos[t] = valor
                    foco_rhs.update(exceto)

        tipo, fim = origem(i)
        membro, _ = s.acesso(fim) if tipo else ("", i)
        if i in dispensados:
            continue
        if tipo.startswith("foco:"):
            if i in janela_foco:
                continue
            tipo = tipo.split(":", 1)[1]
            if tipo == "alias" and t in NOMES_JANELA:
                tipo = t
        if tipo == "parent":
            if membro in contrato:
                if RECONHECER_ANCESTRAL:
                    registrar(i, "membro", membro)
            elif membro and membro not in ("parent", "<indice>"):
                suspeito(i, "membro-ancestral:", i, s.acesso(fim)[1])
        elif tipo and (tipo != "alias" or RECONHECER_ALIASES):
            if tipo.endswith(".window"):
                registrar(i, "estrutura", tipo)
            if membro:
                registrar(i, "nativo" if membro in NATIVOS else "membro", membro)
            elif not tipo.endswith(".window"):
                registrar(i, "estrutura", "alias:" + t if tipo == "alias" else tipo)

        if t == "parent":
            inicio, fim_base = s.envolver(s.inicio_ref(i), i + 1)
            membro, fim = s.acesso(fim_base)
            cadeia = False
            while membro == "parent":
                cadeia = True
                inicio, fim = s.envolver(inicio, fim)
                membro, fim = s.acesso(fim)
            anterior = i - 2
            if ts[i - 1] in (".", "?.") and ts[anterior] == ")":
                _, b = s.sem_parenteses(ds[anterior], anterior + 1)
                anterior = b - 1
            anterior_parent = ts[i - 1] in (".", "?.") and ts[anterior] == "parent"
            if membro in contrato and not anterior_parent:
                registrar(i, "membro", membro)
            elif cadeia:
                suspeito(i, "cadeia-parent:", i, fim)
        if t == "ServicosDaTela":
            acesso = s.fim_ref(i, i + 1)
            nome, fim = s.acesso(acesso)
            if nome == "_atendente":
                registrar(i, "estrutura", "ServicosDaTela._atendente")
            elif acesso + (ts[acesso] == "?.") in s.indices:
                suspeito(i, "chave-ServicosDaTela:", i, fim)
        if i in s.indices and not (ts[i - 1] == "of" and ts[i - 2] not in (".", "?.")):
            a, b = s.sem_parenteses(i + 1, ds[i])
            decimal = b == a + 1 and ts[a].isascii() and ts[a].isdecimal()
            escape = b == a + 1 and ts[a][:1] in ("'", '"') and chr(92) in ts[a]
            if escape or s.acesso(i)[0] == "<indice>" and not decimal:
                receptor = i - 1 - (ts[i - 1] == "?.")
                inicio = s.inicio_receptor(receptor)
                suspeito(i, "chave-dinamica:", inicio, ds[i] + 1)
        zona = regioes_conexao[-1] if regioes_conexao else None
        if LADO_SEGURO and (t in ids_conexao or t == "Connections"):
            membro_conexao, fim = s.acesso(s.fim_ref(i, i + 1))
            if membro_conexao == "target":
                membro_alvo, final = s.acesso(s.fim_ref(i, fim))
                if zona not in alvos_foco or t not in ids_conexao or s.qml[zona][1] != t or not leitura_foco(i, membro_alvo, final):
                    suspeito(i, "Connections.target:", i, final)
        if LADO_SEGURO and t == "target" and zona is not None and ts[i - 1] not in (".", "?.") and ts[i + 1] != ":":
            membro_alvo, fim = s.acesso(s.fim_ref(i, i + 1))
            if zona not in alvos_foco or not leitura_foco(i, membro_alvo, fim):
                suspeito(i, "Connections.target:", i, fim)
        if t == "Main" and ts[i + 1] == "{":
            registrar(i, "estrutura", "Main")
        if ts[i - 2:i] in (["source", ":"], ["createComponent", "("]):
            if chave(t).rsplit("/", 1)[-1] == "Main.qml":
                registrar(i, "estrutura", "Main.qml")
        if t in ("onJanelinhasAbertasChanged", "onActiveFocusItemChanged") and arquivo in (
            "app/qml/Campo.qml", "app/qml/TelaUsuarios.qml"
        ):
            if t != sinais[arquivo] or ts[i-1] != "function" or s.pais[i] not in observadores:
                registrar(i, "estrutura", t)

    return achados


def membros_da_raiz(texto):
    ts = [t for t, _ in tokens(texto)]
    profundidade = 0
    for i, t in enumerate(ts):
        profundidade += (t == "{") - (t == "}")
        if profundidade == 1 and t in ("property", "signal", "function"):
            yield t, ts[i + (2 if t == "property" else 1)]


def propriedades_de_leitura(texto):
    ts = [t for t, _ in tokens(texto)]
    nivel = 0
    for i, t in enumerate(ts):
        nivel += (t == "{") - (t == "}")
        if nivel == 1 and t == "property" and ts[i-1] == "readonly":
            nome = ts[i+2]
            if not nome.startswith("_") and nome not in RAIZES | SELETORES:
                yield nome


def inventariar(ler, arquivos):
    arquivos = tuple(arquivos)
    contrato = {nome for _, nome in membros_da_raiz(ler(MAIN))}
    publicas = frozenset()
    leituras = frozenset()
    if SERVICO in arquivos:
        leituras = frozenset(propriedades_de_leitura(ler(SERVICO)))
        publicas = frozenset(
            nome for tipo, nome in membros_da_raiz(ler(SERVICO))
            if tipo == "function" and not nome.startswith("_")
            and nome not in RAIZES | {"registrar", "desregistrar", "Connections", "this"}
        )
    atual = {}
    for arquivo in arquivos:
        if arquivo != MAIN:
            try:
                atual.update(usos(arquivo, ler(arquivo), contrato, publicas, leituras))
            except ValueError as erro:
                raise ValueError(f"{arquivo} — {erro}") from erro
    return atual


def agrupar(entradas):
    grupos = defaultdict(dict)
    for (arquivo, categoria, membro, contexto), valor in entradas.items():
        grupos[arquivo, categoria, membro][contexto] = valor
    return grupos


def comparar_c0(esperado, atual):
    if not CONTEXTO_PROPRIEDADE:
        antigo, novo = defaultdict(int), defaultdict(list)
        def sem_propriedade(k):
            caminho = "/".join(c for c in k[3].split("/") if not c.startswith("property:"))
            return (*k[:3], caminho or "-")
        for k, n in esperado.items():
            antigo[sem_propriedade(k)] += n
        for k, p in atual.items():
            novo[sem_propriedade(k)].extend(p)
        esperado, atual = antigo, novo
    esperados, atuais = agrupar(esperado), agrupar(atual)
    erros = []
    for k in sorted(esperados.keys() | atuais.keys()):
        previsto = esperados.get(k, {})
        obtido = atuais.get(k, {})
        pontos = sorted(p for grupo in obtido.values() for p in grupo)
        n, m = sum(previsto.values()), len(pontos)
        pos = ",".join(f"{linha}:{coluna}" for linha, coluna in pontos) or "-"
        rotulo = " ".join(k)
        if n != m:
            tipo = "AUSENTE" if not m else "FORA_DA_LISTA" if not n else "ACIMA" if m > n else "ABAIXO"
            erros.append(f"T101 {tipo} {rotulo} {n}->{m} {pos}")
        elif previsto != {c: len(p) for c, p in obtido.items()}:
            mudancas = " ".join(
                f"{c}={previsto.get(c, 0)}->{len(obtido.get(c, []))}"
                for c in sorted(previsto.keys() | obtido.keys())
                if previsto.get(c, 0) != len(obtido.get(c, []))
            )
            erros.append(f"T101 MOVIDO {rotulo} {n}->{m} {mudancas} {pos}")
    return erros


# Um objeto que perde muitas chaves com `delete` (umas 255 ao todo) passa a errar: algumas continuam nele e, no Qt 6.8.3,
# o programa cai (qml_chaves_que_saem.py). Só ficam os que aguentam: uma chave de uma cópia acabada de fazer (ou sempre a
# mesma chave, na etiqueta) e, no Api, o número de um pedido, que nunca volta. O resto monta um objeto novo com o que fica.
DELETES = Counter({
    ("app/base/Api.qml", "novo[chave]"): 1,
    ("app/base/Api.qml", "_apertos[pedido]"): 1,
    ("app/base/Api.qml", "_apertos[n]"): 1,
    ("app/base/Api.qml", "_pendentes[pedido]"): 1,
    ("app/qml/CopiasDeTrabalho.qml", "copia.resumoEsperado"): 1,
    ("app/qml/CopiasDeTrabalho.qml", "estado._linhagem16"): 1,
    ("app/qml/CopiasDeTrabalho.qml", "lido._linhagem16"): 1,
    ("app/qml/TelaCompra.qml", "dados.trabalhoId"): 1,
    ("app/qml/TelaCompra.qml", "q[it.id]"): 1,
    ("app/qml/TelaCompra.qml", "r[it.id]"): 1,
    ("app/qml/TelaEtiquetas.qml", "item.edicao"): 1,
    ("app/qml/TelaOrdem.qml", "dados.trabalhoId"): 1,
    ("app/qml/TelaPeca.qml", "p.digitado"): 1,
    ("app/qml/TelaVender.qml", "c.prazo"): 1,
})


def deletes_novos(ler, arquivos):
    achados = defaultdict(list)
    for arquivo in arquivos:
        texto = ler(arquivo)
        ts = tokens(texto) + [("", 0)] * 2
        pares = delimitadores([t for t, _ in ts])
        for i, (t, pos) in enumerate(ts):
            if t != "delete" or ts[i - 1][0] in (".", "?."):
                continue
            a = b = i + 1
            while ts[b][0] in ("(", "[") or ts[b][0] in (".", "?.") or b == a:
                b = pares[b] + 1 if ts[b][0] in ("(", "[") else b + (1 if b == a else 2)
            alvo = "".join(t for t, _ in ts[a:b])
            achados[arquivo, alvo].append(texto.count("\n", 0, pos) + 1)
    return [f"DELETE NOVO {arquivo}:{linha} delete {alvo}: monte um objeto novo só com o que fica (soAsQue)"
            for (arquivo, alvo), linhas in sorted(achados.items()) for linha in linhas[DELETES[arquivo, alvo]:]]


def executar(ler, arquivos):
    try:
        linhas = ler(DADOS).splitlines()
        if linhas[:1] != [CABECALHO]:
            raise ValueError("cabeçalho inválido")
        esperado = {}
        for linha in linhas[1:]:
            arquivo, categoria, membro, contexto, n = linha.split("\t")
            k = arquivo, categoria, membro, contexto
            if not contexto or k in esperado or categoria not in {"membro", "nativo", "estrutura", "alcance", "nao_suportado"} or int(n) <= 0:
                raise ValueError(f"linha inválida ou repetida — {linha}")
            esperado[k] = int(n)
        atual = inventariar(ler, arquivos)
        apagam = deletes_novos(ler, arquivos)
    except (OSError, ValueError) as erro:
        print(f"INCONCLUSIVO T101 — {erro}", file=sys.stderr)
        return 2

    erros = comparar(esperado, atual) + apagam
    if esperado:
        erros.append("T101 C17 — a lista de exceções da janela precisa ficar vazia")
    for erro in erros:
        print(erro)
    print("RESULTADO:", "REPROVADO" if erros else "APROVADO")
    return int(bool(erros))


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("raiz", type=Path, nargs="?", default=Path(__file__).resolve().parents[2])
    raiz = parser.parse_args().raiz.absolute()
    try:
        arquivos = []
        for pasta in PASTAS:
            diretorio = raiz / pasta
            if not diretorio.is_dir() or diretorio.resolve() != diretorio:
                raise ValueError(f"diretório ausente ou redirecionado — {pasta}")
            for p in sorted(diretorio.rglob("*.qml")):
                if not p.is_file() or p.resolve() != p:
                    raise ValueError(f"QML ausente ou redirecionado — {p}")
                arquivos.append(p.relative_to(raiz).as_posix())
            if not any(a.startswith(pasta + "/") for a in arquivos):
                raise ValueError(f"nenhum QML em {pasta}")
        dados = raiz / DADOS
        if not dados.is_file() or dados.resolve() != dados:
            raise ValueError(f"TSV ausente ou redirecionado — {DADOS}")
    except (OSError, ValueError) as erro:
        print(f"INCONCLUSIVO T101 — {erro}", file=sys.stderr)
        return 2
    return executar(lambda arquivo: (raiz / arquivo).read_text(encoding="utf-8"), arquivos)



# T101 C0f. A gramática opera sobre ocorrências, inclusive as que não
# pertencem à projeção histórica C0. O TSV libera assinaturas com quantidade.
RAIZES = frozenset({
    "janela", "janelaAoSair", "_janelaDoRegistro", "ApplicationWindow",
    "Window", "tela", "parent", "target", "ServicosDaTela", "_atendente",
})
JANELAS = NOMES_JANELA | {"ApplicationWindow", "Window"}
SELETORES = JANELAS | {"parent", "target", "_atendente"}
CONTROLAR_FORMAS = True
COPIAR_ALIAS = True
ASI = True
FOCO_ESTRITO = True
ESCOPO_BLOCO = True
SUBIDA = True
ANCORAS_PARENT = True
RESTRINGIR_ANCORAS = True

ESCAPE_CHAVE = re.compile(
    r"\\(?:u\{([0-9a-fA-F]{1,6})\}|u([0-9a-fA-F]{4})|x([0-9a-fA-F]{2})"
    r"|([0-3][0-7]{2}|[0-7]{1,2})|(\r\n|[\s\S]))"
)


def chave(s):
    if s[:1] not in ("'", '"'):
        return ""

    def decodificar(m):
        if m[1] or m[2] or m[3]:
            return chr(int(m[1] or m[2] or m[3], 16))
        if m[4]:
            return chr(int(m[4], 8))
        if m[5] in ("\n", "\r", "\r\n", "\u2028", "\u2029"):
            return ""
        return {"b": "\b", "f": "\f", "n": "\n", "r": "\r", "t": "\t", "v": "\v"}.get(m[5], m[5])

    return ESCAPE_CHAVE.sub(decodificar, s[1:-1])


class Gramatica(Sintaxe):
    def __init__(self, texto, arquivo):
        self.texto = texto
        self.arquivo = arquivo
        super().__init__(texto)
        self.locais = self.declaracoes()
        self.contexto = {}
        self.zona = {}
        pilha = []
        for i in range(len(self.tokens)):
            while pilha and i >= pilha[-1][0]:
                pilha.pop()
            pilha.extend(sorted(self.contextos.get(i, ()), reverse=True))
            self.contexto[i] = "/".join(nome for _, nome in pilha) or "-"
            pai = self.pais[i]
            self.zona[i] = pai if pai in self.qml else self.zona.get(pai)
        if arquivo == SEGUIR:
            # Nomear o Connections original é permitido nos usos de foco.
            self.contexto = {i: re.sub(r"(?<=/)Connections#[^/]+", "Connections[1]", ctx)
                             for i, ctx in self.contexto.items()}
        self.raiz_tela = {
            nome for a, (_, nome) in self.qml.items()
            if nome and self.pais[a] is None and Path(arquivo).stem.startswith("Tela")
        }
        self.conexoes = {
            nome: self.contexto[a] for a, (tipo, nome) in self.qml.items()
            if tipo == "Connections" and nome
        }
        self.quadros = [(0, len(self.tokens), True, {})]
        self.quadros.extend((a, b, f, dict.fromkeys(ps)) for a, xs in self.escopos.items()
                            for b, ps, f in xs)
        self.quadros.extend((i, self.ds[i] + 1, False, {}) for i, t in enumerate(self.ts)
                            if t == "{" and ESCOPO_BLOCO)
        self.quadros.sort(key=lambda q: (q[0], -q[1], not q[2]))
        self.ativos = {}
        for i in range(len(self.tokens)):
            self.ativos[i] = [q for q in self.quadros if q[0] <= i < q[1]]
            if i in self.locais:
                qs = self.ativos[i]
                q = next(q for q in reversed(qs) if q[2]) if self.locais[i] == "var" else qs[-1]
                q[3].setdefault(self.ts[i], None)
        self.globais = {}
        self.inscritos_qml = {
            i + 2 for i, z in self.zona.items()
            if z is not None and self.pais[i] == z and self.ts[i:i+2] == ["id", ":"]
        }
        self.dispensados = set()
        self.bind_janela = {
            i for a, spans in self.contextos.items() for b, nome in spans
            if nome == "property:janela"
            and self.ts[a:b] in (
                ["ApplicationWindow", ".", "window"],
                ["ApplicationWindow", ".", "window", ";"],
                ["{", "return", "ApplicationWindow", ".", "window", "}"],
                ["{", "return", "ApplicationWindow", ".", "window", ";", "}"],
            )
            for i in range(a, b) if self.ts[i] == "ApplicationWindow"
        }
        self.aquisicoes = {}
        self.subidas = set()
        self.copias = set()
        self.corpos_foco = {}
        self.alvos_foco = dict(self.observar_foco())
        for posicoes in self.alvos_foco.values():
            self.dispensados.update(posicoes)
        self.foco()

    def parametros(self):
        super().parametros()
        for a, (t, _) in enumerate(self.tokens):
            if t != "(":
                continue
            b = self.ds[a]
            pai = self.pais[a]
            if b in self.controles or self.ts[b+1] != "{" or a+1 in self.escopos:
                continue
            if pai is None or self.ts[pai] != "{" or pai in self.qml:
                continue
            if not (ID.fullmatch(self.ts[a-1]) or self.ts[a-1] == "]" or chave(self.ts[a-1])):
                continue
            if self.numeros[b+1] > self.numeros[b] and (
                    self.ts[pai-1] not in ("=", "(", "[", ",", ":", "?", "return")
                    and self.ts[pai-2] != "class"):
                continue
            ps = set()
            j = a + 1
            while j < b:
                ps.update(self.nomes_padrao(j))
                j = self.fim_expr(j) + 1
            self.formais.update(ps)
            self.escopos[a+1].append((self.ds[b+1] + 1, {self.ts[j] for j in ps}, True))

    def vinculo(self, i, nome):
        for q in reversed(self.ativos[i]):
            if nome in q[3]:
                return q[3]
        return self.globais

    def tipo(self, i, nome, qualificado=False):
        if not qualificado:
            dados = self.vinculo(i, nome)
            if nome in dados:
                return dados[nome] or frozenset()
            if nome in self.conexoes:
                return frozenset({"Connections#" + self.conexoes[nome]})
            if nome in self.raiz_tela:
                return frozenset({"tela#" + nome})
        if nome == "target":
            z = self.zona[i]
            if qualificado or z is not None and self.qml[z][0] == "Connections":
                return frozenset({"Connections.target"})
            return frozenset()
        if nome == "_atendente" and not qualificado and self.arquivo == "app/base/ServicosDaTela.qml":
            return frozenset()
        if nome in RAIZES and (not qualificado or nome in SELETORES):
            return frozenset({nome})
        if nome in ("this", "Connections") and not qualificado:
            return frozenset({nome})
        return frozenset()

    def membro(self, i):
        ts = self.ts
        if ts[i] in (".", "?.") and ID.fullmatch(ts[i+1]):
            return ts[i+1], i+2, True
        a = i + (ts[i] == "?.")
        if ts[a] == "[":
            b = self.ds[a]
            nome = chave(ts[a+1]) if b == a+2 else ""
            return nome, b+1, bool(nome) and a == i
        return "", i, False

    def rotulo(self, i):
        ts = self.ts
        anterior = ts[i-1]
        if anterior in (".", "?."):
            return False
        if i in self.inscritos_qml or i in self.formais or i in self.locais:
            return True
        z = self.zona[i]
        if z is not None and self.pais[i] == z:
            if ts[i+1] in (":", "{") or anterior in ("property", "function", "signal", "import"):
                # O dois-pontos de ternário pertence à expressão da binding.
                return ts[i+1] != ":" or not self.e_ternario(i+1)
            if ts[i+1] in (";", "}") and ts[i-2] == "property":
                return True
        if ts[i+1] == ":" and anterior in ("{", ",") and not self.e_ternario(i+1):
            return True
        return anterior in ("function", "signal")

    def e_ternario(self, i):
        pai = self.pais[i]
        saldo = 0
        j = i - 1
        while j >= 0 and j != pai:
            if self.ts[j] in FECHAS:
                j = self.ds[j] - 1
                continue
            t = self.ts[j]
            if t == ";":
                break
            if t == "?":
                if not saldo:
                    return True
                saldo -= 1
            if t == ":":
                if not saldo:
                    break
                saldo += 1
            j -= 1
        return False

    def alvo_drag(self, ponto):
        return (self.ts[ponto-1:ponto+2] == ["drag", ".", "target"]
                and self.ts[ponto-2] not in (".", "?.")
                and not self.tipo(ponto-1, "drag"))

    def ocorrencia(self, i):
        ts = self.ts
        t = ts[i]
        if i in self.indices and self.receptor(i-1-(ts[i-1] == "?.")):
            b = self.ds[i]
            a, fim = self.sem_parenteses(i+1, b)
            nome = chave(ts[a]) if fim == a+1 else ""
            origem = self.tipo(i, nome, True)
            if origem:
                return origem, b+1, i, a == i+1 and b == i+2 and ts[i-1] != "?."
        if not ID.fullmatch(t) or self.rotulo(i):
            return (), i, i, True
        qualificado = ts[i-1] in (".", "?.")
        if t == "target" and qualificado and self.alvo_drag(i-1):
            return (), i, i, True
        origem = self.tipo(i, t, qualificado)
        a = self.inicio_receptor(i) if qualificado else i
        return origem, i+1, a, True

    def fonte(self, a, b):
        ts = self.ts
        if b <= a or not ID.fullmatch(ts[a]):
            return frozenset()
        origem = self.tipo(a, ts[a])
        i = a+1
        while i < b:
            nome, fim, fixo = self.membro(i)
            if not fixo:
                return frozenset()
            if nome == "target" and self.alvo_drag(i):
                return frozenset()
            nova = (origem if nome == "window" and origem & {"ApplicationWindow", "Window"}
                    else self.tipo(i, nome, True))
            if fim > b:
                return frozenset()
            origem, i = nova, fim
        return origem

    def atribuicoes_simples(self):
        ts = self.ts
        for i, (nome, _) in enumerate(self.tokens):
            if not ID.fullmatch(nome) or ts[i+1] != "=" or ts[i-1] in (".", "?."):
                continue
            if i not in self.locais and self.rotulo(i):
                continue
            a = i+2
            b = self.fim_expr(a, {"of", "in"})
            if b <= a:
                continue
            p = self.pais[i]
            solta = (p is None or ts[p] == "{") and (
                ts[i-1] in (";", "{", "}", "else") or i-1 in self.controles
                or ts[i-1] == ":" and p in self.qml
                or self.quebra(i) and (ts[i-1] not in INICIA_EXPR | CONTINUA or ts[i-1] == "return")
            )
            if i in self.locais or solta:
                yield i, a, b

    def nome_redefinido(self, nome, id_raiz=None):
        ts = self.ts
        for i, (t, _) in enumerate(self.tokens):
            if t != nome:
                continue
            if i in self.inscritos_qml:
                if self.pais[i] != id_raiz:
                    return True
            elif (i in self.formais or i in self.locais or ts[i-1] in ("function", "signal", "as")
                  or ts[i-2] == "property" or ts[i+1] == ":" and self.pais[i] in self.qml
                  and not self.e_ternario(i+1)):
                return True
        return False

    def observar_foco(self):
        """O alvo só pode ser a janela nativa do Flickable da raiz de SeguirFoco."""
        if self.arquivo != SEGUIR:
            return
        ts = self.ts
        raizes = [a for a, tipo in self.qml.items() if tipo == ("Item", "seguir") and self.pais[a] is None]
        if len(raizes) != 1 or self.nome_redefinido("seguir", raizes[0]) or self.nome_redefinido("Window"):
            return
        raiz = raizes[0]
        if not any(self.pais[i] == raiz and ts[i:i+5] == ["property", "Flickable", "rolagem", ":", "null"]
                   for i in range(raiz+1, self.ds[raiz])):
            return
        rolagem = ["seguir", ".", "rolagem"]
        janela = rolagem + [".", "Window", ".", "window"]
        for a, nome in self.rotulos_qml.items():
            z = self.pais[a-1]
            if (nome != "target" or z not in self.qml or self.qml[z][0] != "Connections"
                    or self.pais[z] != raiz):
                continue
            # A conexão não pode receber outros sinais da janela. Admitir somente
            # o id opcional, o alvo e o observador de foco, neste mesmo bloco.
            inicio = z + 1
            if ts[inicio:inicio+2] == ["id", ":"]:
                inicio += 3
                inicio += ts[inicio] == ";"
            b = self.fim_expr(a)
            j = b + (ts[b] == ";")
            if (inicio != a-2 or ts[j:j+5] != ["function", "onActiveFocusItemChanged", "(", ")", "{"]
                    or self.ds[j+4]+1 != self.ds[z]):
                continue
            self.corpos_foco[z] = j+4
            if ts[a:b] in (
                    rolagem + ["&&"] + janela,
                    rolagem + ["&&"] + janela + ["?", *janela, ":", "null"]):
                yield z, {i for i in range(a, b) if ts[i] == "Window"}

    def foco(self):
        if self.arquivo != SEGUIR:
            return
        ts = self.ts
        declaracoes = list(self.atribuicoes_simples())
        for i, a, b in declaracoes:
            if ts[i-1] not in ("const", "let", "var") or ts[b] == ",":
                continue
            expr = ts[a:b]
            if expr in (["f", "&&", "f", ".", "Window", ".", "window"],
                        ["f", "?", "f", ".", "Window", ".", "window", ":", "null"]):
                q = self.vinculo(a, "f")
                fontes_f = [(j, x, y) for j, x, y in declaracoes
                            if ts[j] == "f" and self.vinculo(j, "f") is q]
                z = self.zona[i]
                if (z in self.alvos_foco and self.pais[i] == self.corpos_foco[z]
                        and ts[i-1:i+1] == ["const", "janela"] and len(fontes_f) == 1
                        and self.locais.get(fontes_f[0][0]) == "const"
                        and self.pais[fontes_f[0][0]] == self.pais[i] and fontes_f[0][0] < i
                        and ts[fontes_f[0][1]:fontes_f[0][2]] == ["seguir", ".", "rolagem"]):
                    self.dispensados.update((i, a+4))
                    self.aquisicoes[i] = frozenset({"foco:Window.window"})

        leituras = [(a, b) for _, a, b in declaracoes if ts[b] != ","]
        nomes = {"janela", "target", *self.conexoes}
        for a, (nome, _) in enumerate(self.tokens):
            if nome not in nomes:
                continue
            if ts[a-1] == "return" and not self.quebra(a) or self.instrucao(a)[0] == a:
                leituras.append((a, self.fim_expr(a)))
        for a, b in leituras:
            z = self.zona[a]
            if z not in self.alvos_foco or self.pais[a] != self.corpos_foco[z]:
                continue
            prefixos = []
            if any(i < a and self.pais[i] == self.pais[a]
                   and self.vinculo(i, "janela") is self.vinculo(a, "janela") for i in self.aquisicoes):
                prefixos.append(["janela"])
            if "target" not in self.vinculo(a, "target"):
                prefixos.append(["target"])
            apelido = self.qml[z][1]
            if apelido and apelido not in self.vinculo(a, apelido):
                prefixos.append([apelido, ".", "target"])
            for p in prefixos:
                leitura = [*p, ".", "activeFocusItem"]
                formas = [leitura, [*p, "&&", *leitura], [*p, "&&", "(", *leitura, ")"],
                          [*p, "?", *leitura, ":", "null"],
                          [*p, "!==", "null", "?", *leitura, ":", "null"]]
                if ts[a:b] in formas:
                    self.dispensados.update(range(a, b))
                elif not FOCO_ESTRITO and ts[a:a+len(leitura)] == leitura:
                    self.dispensados.update(range(a, b))

    def fixar(self, decls):
        ts = self.ts
        while True:
            houve = False
            for i, a, b in decls:
                origem = self.aquisicoes.get(i) or self.fonte(a, b)
                if origem:
                    self.copias.update(range(a, b))
                    self.copias.add(i)
                elif any(ts[j] in ("||", "??", "?") and self.pais[j] == self.pais[a]
                         for j in range(a, b)):
                    # Conserva também a origem dos valores crus nos fallbacks
                    # legados congelados, sem liberar a forma do fallback.
                    origem = frozenset(
                        r for j in range(a, b) if self.pais[j] == self.pais[a]
                        for rs, f, ini, _ in [self.ocorrencia(j)]
                        if rs and not self.existencia(ini, f) and self.membro(f)[1] == f
                        for r in rs
                    )
                if not origem or not COPIAR_ALIAS:
                    continue
                nome = ts[i]
                d = self.vinculo(i, nome)
                if not origem <= (d.get(nome) or frozenset()):
                    d[nome] = (d.get(nome) or frozenset()) | origem
                    houve = True
            if not houve:
                break

    def propagar(self):
        ts = self.ts
        decls = list(self.atribuicoes_simples())
        self.fixar(decls)
        if not SUBIDA or not COPIAR_ALIAS:
            return
        for i, a, b in decls:
            nome = ts[i]
            if i not in self.locais:
                j = i-1-(ts[i-1] == ";")
                if ts[j-1:j+1] != ["let", nome] or ts[j+1:i] not in ([], [";"]):
                    continue
            elif self.locais[i] != "let" or ts[i-1] != "let":
                continue
            origem = self.fonte(a, b)
            w = b + (ts[b] == ";")
            if not origem or ts[w:w+5] != ["while", "(", nome, "&&", "!"]:
                continue
            m = ts[w+7]
            if not ID.fullmatch(m) or ts[w+5:w+12] != [nome, ".", m, ")", "{", nome, "="]:
                continue
            if ts[w+12:w+15] != [nome, ".", "parent"] or ts[w+15+(ts[w+15] == ";")] != "}":
                continue
            self.subidas.update((w+2, w+10, w+12, w+14))
            d = self.vinculo(i, nome)
            d[nome] = d[nome] | {"ancestral:" + r for r in origem}
        if self.subidas:
            self.fixar(decls)

    def existencia(self, a, b):
        ts = self.ts
        anterior = ts[a-1]
        depois = ts[b]
        if depois in ("&&", "?") or (
                ts[b:b+2] == ["!==", "null"] and ts[b+2] not in (".", "?.", "[", "(")
        ):
            return anterior not in ("||", "??", "...", "+", "-", "*", "/")
        if depois == ")" and b in self.controles:
            abre = self.ds[b]
            antes = a - (anterior == "!")
            return ts[abre-1] in ("if", "while") and (
                antes == abre+1 or ts[antes-1] == "&&" or anterior == "!" and ts[antes-1] == "||"
            )
        if anterior == "!":
            return depois in TERMOS or depois in ("&&", "||", "?", ":") or self.quebra(b)
        return False

    def quebra(self, i):
        return 0 < i < len(self.tokens) and self.numeros[i] > self.numeros[i-1]

    def instrucao(self, i):
        # Sobe por agrupamentos, chamadas e índices para incluir a continuação.
        p = self.pais[i]
        j = i
        while p is not None and self.ts[p] in ("(", "["):
            j, p = p, self.pais[p]
        a = (p + 1) if p is not None else 0
        while a < j:
            b = max(a+1, self.fim_instrucao(a))
            if b > j:
                break
            a = b
        b = max(i+1, self.fim_instrucao(a))
        # Inclui a expressão do binding QML e a continuação da atribuição.
        while b < len(self.tokens) and self.ts[b] in (":", ",") and self.pais[b] == p:
            b = max(b+1, self.fim_instrucao(b+1))
        return a, b

    def percursos_visuais(self):
        """Identifica os operadores do percurso. Examinar acessos no corpo à parte."""
        ts = self.ts
        locais = set()
        for a, (t, _) in enumerate(self.tokens):
            if t == "for" and ts[a+1:a+3] == ["(", "let"] and a+3 in self.locais:
                nome = ts[a+3]
                b = self.ds[a+1]
                j = self.fim_expr(a+5)
                if ts[a+4] != "=" or ts[j] != ";" or j >= b:
                    continue
                fonte = ts[a+5:j]
                guarda = [nome]
                if fonte == ["item", ".", "parent"]:
                    guarda += ["&&", nome, "!==", "area"]
                passo = [nome, ".", "parent"]
                if fonte == ["origem"] and self.arquivo == "app/qml/TravaRolagem.qml":
                    # A origem pode ser o próprio item. A partir do segundo
                    # passo é um ancestral, restrito a reter uma lista.
                    if ts[b+1:self.fim_instrucao(a)] != [
                            "if", "(", nome, "instanceof", "Flickable", ")", "reter", "(", nome, ")"]:
                        continue
                    passo = ["ancestrais", "?", *passo, ":", "null"]
                elif fonte not in (["item", ".", "parent"], ["campo", ".", "parent"], ["gesto", ".", "parent"],
                                   ["gesto", ".", "area", ".", "parent"]):
                    continue
                if ts[j+1:b] != [*guarda, ";", nome, "=", *passo]:
                    continue
                locais.update(k for k in range(j+1, b) if ts[k] in (nome, "parent"))
                # Só teste de tipo ou comparação de identidade. Não dispensa
                # o receptor nem os argumentos de uma chamada acrescentada.
                fim = self.fim_instrucao(a)
                for k in range(b+1, fim):
                    if ts[k] != nome or self.vinculo(k, nome) is not self.vinculo(a+3, nome):
                        continue
                    if (ts[k-2:k] == ["if", "("] and (
                            ts[k+1:k+3] == ["instanceof", "Flickable"] or ts[k+1:k+3] == ["===", "camada"]
                            or ts[k+1:k+5] == ["===", "pp", ".", "contentItem"])):
                        locais.add(k)
                    if self.arquivo != "app/qml/ArrastoLista.qml":
                        continue
                    if ts[k-3:k+4] == ["!", "dentro", "(", nome, ",", "p", ")"]:
                        locais.add(k)
                    if (ts[k:k+3] == [nome, ".", "parent"]
                            and ts[k+3:k+16] == "=== gesto . area . T . Overlay . overlay ) return".split() + [nome]
                            and ts[k+16] == "}"):
                        locais.update((k+2, k+15))
            if t != "while" or ts[a+1] != "(":
                continue
            b = self.ds[a+1]
            nome = ts[a+2]
            if ts[b+1:self.fim_instrucao(a)] != [nome, "=", nome, ".", "parent"]:
                continue
            if (self.arquivo == SEGUIR and self.zona[a] in self.alvos_foco
                    and ts[a+2:b] == [nome, "&&", nome, "!==", "seguir", ".", "area"]):
                locais.add(a+4)
            if (self.arquivo == "app/qml/TelaUsuarios.qml"
                    and ts[a+2:b] == [nome, "&&", nome, ".", "parent", "!==", "coluna"]
                    and ts[a-12:a] == "const coluna = nome . parent let item = ServicosDaTela . activeFocusItem".split()
                    and id_unico_de_ficha(self, "tela")):
                locais.update((a+6, a+8))
                j = b+6
                if ts[j:self.fim_instrucao(j)] == ["if", "(", nome, ")", "tela", ".", "mostrarNaFicha", "(", nome, ")"]:
                    locais.add(j+8)
        return locais

    def uso_visual(self, i, origem):
        """Destino local conhecido. Um seletor ou uma continuação extra invalidam a expressão."""
        ts = self.ts
        contexto = self.contexto[i].rsplit("/", 1)[-1]
        a, b = self.instrucao(i)
        expr = ts[a:b]
        if origem == {"Window"} and self.arquivo == "app/qml/ArrastoLista.qml":
            raiz = min(self.qml, default=None)
            if (self.qml.get(raiz) != ("PointHandler", "gesto") or self.pais[raiz] is not None
                    or self.nome_redefinido("Window") or self.nome_redefinido("gesto", raiz)
                    or "gesto" in self.vinculo(i, "gesto")):
                return False
            # A janela em si jamais é um resultado permitido.
            anexo = ["gesto", ".", "area", ".", "Window", "."]
            if contexto == "property:parent":
                return expr == ["return", *anexo, "contentItem"]
            if contexto == "property:conteudoAtual":
                return (ts[a-5:a] == ["readonly", "property", "Item", "conteudoAtual", ":"]
                        and expr == ["gesto", ".", "area", "?", *anexo, "contentItem", ":", "null"])
            if contexto == "property:visivel":
                return (ts[a-3:a] == ["bool", "visivel", ":"] and expr ==
                        ["!", "!", "gesto", ".", "area", "&&", "gesto", ".", "area", ".", "visible", "&&",
                         *anexo, "visibility", "!==", "Window", ".", "Hidden"])
            if contexto == "property:disponivel":
                return ts[a-3:a] == ["bool", "disponivel", ":"] and expr == ["visivel", "&&", *anexo, "active"]
        if origem != {"parent"}:
            return False
        if self.arquivo == "app/qml/ArrastoLista.qml" and contexto == "property:area":
            return (ts[a-3:a] == ["Item", "area", ":"]
                    and expr == "pronta && parent ? parent . parent : null".split())
        z = self.zona[i]
        if contexto == "property:origem" and z in self.qml and self.qml[z][0] == "TravaRolagem":
            return (ts[i+1:b] == [":", "null"] and (
                self.arquivo == "app/qml/ArrastoLista.qml" and ts[i-5:i] == ["?", "gesto", ".", "area", "."]
                or self.arquivo == "app/qml/ProtecaoAviso.qml" and ts[i-1] == "?"))
        if self.arquivo == "app/qml/ProtecaoAviso.qml" and contexto == "contains":
            return ts[i-4:b] == "limite . mapFromItem ( parent , p ) )".split()
        if self.arquivo == "app/qml/LinhasDaPagina.qml" and contexto == "_subir":
            return ts[i-5:b] == ": _subir ( item . parent , achar )".split()
        return False

    def pais_ancorados(self):
        if not ANCORAS_PARENT:
            return set()
        ts = self.ts
        permitidos = set()
        for a, rotulo in self.rotulos_qml.items():
            if RESTRINGIR_ANCORAS and rotulo not in ("anchors.fill", "anchors.centerIn"):
                continue
            b = self.fim_expr(a)
            if ts[b] in (",", ":"):
                continue
            if ts[a:b] == ["parent"]:
                permitidos.add(a)
                continue
            j = a
            while j < b and ts[j] not in ("?", "=", "=>"):
                j = self.proximo(j)
            if (a < j and j + 4 == b and ts[j] == "?" and ts[j+2] == ":"
                    and ts[j+1] in ("parent", "undefined", "null")
                    and ts[j+3] in ("parent", "undefined", "null")):
                permitidos.update(k for k in (j+1, j+3) if ts[k] == "parent")
        return permitidos

    def assinatura(self, i, origem, motivo):
        a, b = self.instrucao(i)
        tokens = [self.lexemas.get(pos, t) for t, pos in self.tokens[a:b]]
        return json.dumps([motivo, sorted(origem), i-a, tokens],
                          ensure_ascii=True, separators=(",", ":"))


def alvos_do_servico(s):
    ts = s.ts
    for a, rotulo in s.rotulos_qml.items():
        pai = s.pais[a-1]
        if rotulo != "target" or pai not in s.qml or s.qml[pai][0] != "Connections":
            continue
        b = s.fim_expr(a)
        if ts[b] in (",", ":"):
            continue
        if ts[a:b] == ["ServicosDaTela"]:
            yield a
            continue
        j = a
        while j < b and ts[j] not in ("?", "=", "=>"):
            j = s.proximo(j)
        if (a < j and j + 4 == b and ts[j] == "?" and ts[j+2] == ":"
                and {ts[j+1], ts[j+3]} == {"ServicosDaTela", "null"}):
            yield j+1 if ts[j+1] == "ServicosDaTela" else j+3


def destino(s, a, fim):
    # Suba apenas por valores do padrão, sem atravessar chave calculada ou RHS.
    ts = s.ts
    inicio = a
    while True:
        p = s.pais[a]
        if a != inicio and ts[fim] == "=":
            return True
        if ts[fim] in ("of", "in"):
            return p is not None and ts[p] == "(" and ts[p-1] == "for" and a == p+1
        if p is None or ts[p] not in ("{", "[") or ts[fim] not in (",", "}", "]"):
            return False
        if ts[a-1] not in ("[", ",", ":", "..."):
            return False
        if ts[a-1] == ":" and s.e_ternario(a-1):
            return False
        a, fim = s.envolver(p, s.ds[p]+1)


def leitura_direta(s, a, fim):
    ts = s.ts
    a, fim = s.envolver(a, fim)
    if ts[a-1] in ("++", "--", "delete") or ts[fim] in (".", "?.", "[", "(", "=", "++", "--"):
        return False
    if destino(s, a, fim):
        return False
    # O tokenizador conserva ++ e -- mas separa os operadores de atribuição.
    op = ts[fim]
    if op in ("+", "-", "*", "/", "%", "&", "|", "^", "&&", "||", "??") and ts[fim+1] == "=":
        return False
    return not (ts[fim:fim+3] in (["*", "*", "="], ["<", "<", "="], [">", ">", "="])
                or ts[fim:fim+4] == [">", ">", ">", "="])


def id_unico_de_ficha(s, nome):
    # Um componente interno pode reutilizar o id da ficha para a própria janela.
    tipos = [tipo for tipo, identificador in s.qml.values() if identificador == nome]
    return len(tipos) == 1 and tipos[0] in {"Item", "FocusScope"}


def ficha_no_topo(s, i):
    """Comparar a própria ficha com o item atual da pilha não repassa a referência."""
    ts = s.ts
    nome = ts[i]
    return (i >= 8 and ts[i-8:i] == [nome, ".", "StackView", ".", "view", ".", "currentItem", "==="]
            and ts[i+1] == ")" and id_unico_de_ficha(s, nome)
            and (i == 8 or ts[i-9] not in (".", "?.")))


def ficha_da_entrada(s, i):
    """Apenas o painel que recebe a resposta da entrada. O restante da chamada é conferido token a token."""
    ts = s.ts
    return (i >= 4 and ts[i-4:i] == ["Api", ".", "chamarAperto", "("]
            and (i == 4 or ts[i-5] not in (".", "?."))
            and "Api" not in s.vinculo(i-4, "Api")
            # Um módulo ou script importado como Api também muda o destinatário.
            and not any(s.pais[j] is None and ts[j-1:j+1] == ["as", "Api"] for j in range(1, i-4))
            and ts[i+1:i+4] == [",", '"entrar"', ","] and id_unico_de_ficha(s, ts[i]))


def tela_entregue(s, i):
    """A própria ficha entregue pelo nome combinado: a dona da função do botão de um aviso (`autor`, só dentro do objeto de
    ServicosDaTela.avisar) e a dona do rascunho de uma janelinha (`rascunho`, só nas janelinhas listadas)."""
    ts = s.ts
    if i < 2 or ts[i-1] != ":" or not id_unico_de_ficha(s, ts[i]):
        return False
    if ts[i-2] == "rascunho":
        z = s.zona[i]
        return (z in s.qml and s.qml[z][0] in ("AjusteEstoque", "EscolherUnidade") and s.pais[i] == z
                and ts[i+1] not in (".", "?.", "(", "[", "?"))
    if ts[i-2] != "autor" or ts[i+1] not in (",", "}"):
        return False
    objeto = s.pais[i]
    chamada = s.pais[objeto] if objeto is not None else None
    if chamada is None or ts[objeto] != "{" or ts[chamada-3:chamada+1] != ["ServicosDaTela", ".", "avisar", "("]:
        return False
    origem, _, inicio, _ = s.ocorrencia(chamada-3)
    return (inicio == chamada-3 and origem == {"ServicosDaTela"}
            and (chamada == 3 or ts[chamada-4] not in (".", "?.")))


def tela_na_validacao(s, i, publicas):
    """Os três serviços recebem a própria ficha como primeiro argumento."""
    ts = s.ts
    if i < 4 or ts[i-4:i-2] != ["ServicosDaTela", "."] or ts[i-1] != "(":
        return False
    metodo = ts[i-2]
    if metodo not in publicas or metodo not in {
        "iniciarValidacaoProgressiva", "reavaliarValidacaoProgressiva", "encerrarValidacaoProgressiva",
    }:
        return False
    if not id_unico_de_ficha(s, ts[i]):
        return False
    origem, _, inicio, _ = s.ocorrencia(i-4)
    return (inicio == i-4 and origem == {"ServicosDaTela"} and ts[i+1] in (",", ")")
            and (i == 4 or ts[i-5] not in (".", "?.")))


def formas(arquivo, texto, contrato, publicas, leituras=frozenset()):
    s = Gramatica(texto, arquivo)
    s.propagar()
    ancoras = s.pais_ancorados()
    percursos = s.percursos_visuais()
    alvos = set(alvos_do_servico(s)) if leituras else set()
    ts = s.ts
    legado = inventario_c0(s, arquivo, texto, contrato, s.dispensados)
    achados = defaultdict(list, legado)
    existentes = {(cat, nome, pos) for (_, cat, nome, _), ps in legado.items() for pos in ps}

    def registrar(i, categoria, nome):
        linha = s.numeros[i]
        inicio = s.linhas[linha-1] if linha else -1
        pos = linha+1, s.tokens[i][1]-inicio
        achados[arquivo, categoria, nome, s.contexto[i]].append(pos)

    for i in range(len(s.tokens)):
        if ts[i] == chr(92) and CONTROLAR_FORMAS:
            registrar(i, "nao_suportado", s.assinatura(i, {"identificador"}, "escape fora de literal"))
        if (arquivo == SEGUIR and i not in s.dispensados and ts[i] in ("janela", "target")
                and s.membro(i+1)[0] == "activeFocusItem"):
            registrar(i, "estrutura", "leitura de foco fora do observador nativo")
        origem, b, a, fixo = s.ocorrencia(i)
        if not origem or i in s.dispensados:
            continue
        t = ts[i]
        nome, fim, acesso_fixo = s.membro(b)
        anexada = t in ("Window", "ApplicationWindow") and nome == "window" and acesso_fixo
        if anexada:
            b = fim
            nome, fim, acesso_fixo = s.membro(b)
        _, envolvido = s.envolver(a, b)
        conexao = "Connections.target" in origem or any(r.startswith("Connections#") for r in origem)
        ancestral = any(r.startswith("ancestral:") for r in origem)
        servico = any(r in ("ServicosDaTela", "_atendente") for r in origem)
        janela = bool(origem & JANELAS) or any(r.startswith("foco:") for r in origem)
        motivo = ""
        if arquivo == SEGUIR and (janela or conexao) and (nome or anexada or ts[b] in ("(", "?.", "=")):
            motivo = "SeguirFoco só admite obtenção e leitura de foco nas formas previstas"
        elif "this" in origem or ts[a:a+2] in (["this", "."], ["this", "?."]):
            if (t == "this" and a == i and ts[b] == "." and nome
                    and nome not in RAIZES | {"Connections", "this"}
                    and nome not in s.raiz_tela and nome not in s.conexoes):
                continue
            motivo = "this fora da gramática de raízes"
        elif "Connections" in origem or "Connections.target" in origem and a < i:
            motivo = "target qualificado fora da leitura de foco"
        elif not fixo or fim != b and not acesso_fixo:
            motivo = "chave calculada, agrupada ou opcional"
        elif envolvido != b:
            motivo = "receptor entre parênteses"
        elif i in s.subidas or (i in percursos and origem == {"parent"}):
            continue
        elif (origem == {"Window"} or origem == {"parent"} and not nome and i not in s.copias
              and not s.existencia(a, b) and i not in ancoras) and s.uso_visual(i, origem):
            continue
        elif anexada and not nome and i in s.bind_janela:
            continue
        elif nome:
            # A cadeia sensível deve continuar com seletores fixos.
            if janela or conexao or servico or ancestral or nome in SELETORES:
                j = fim
                while True:
                    _, k, fixo = s.membro(j)
                    if k == j:
                        break
                    if not fixo:
                        motivo = "chave não literal na cadeia sensível"
                        break
                    j = k
        elif i in alvos and t == "ServicosDaTela" and a == i and origem == {"ServicosDaTela"}:
            continue
        elif a == i and origem == {"tela#" + t} and (
                tela_na_validacao(s, i, publicas) or ficha_no_topo(s, i) or ficha_da_entrada(s, i)
                or tela_entregue(s, i)):
            continue
        elif i in s.copias or s.existencia(a, b) or (i in ancoras and origem == {"parent"}):
            continue
        else:
            motivo = "valor de raiz fora de acesso, cópia simples ou teste de existência"

        if motivo:
            if CONTROLAR_FORMAS:
                registrar(i, "nao_suportado", s.assinatura(i, origem, motivo))
            continue

        # As outras ocorrências da expressão, inclusive nos argumentos,
        # passam pela gramática normalmente.
        if (t == "ServicosDaTela" and a == i and origem == {"ServicosDaTela"}
                and ts[b] == "." and nome in publicas and ts[fim] == "("):
            continue

        if (t == "ServicosDaTela" and a == i and origem == {"ServicosDaTela"}
                and ts[b] == "." and nome in leituras and leitura_direta(s, a, fim)):
            continue

        if nome:
            cat = "nativo" if nome in NATIVOS else "membro"
            linha = s.numeros[i]
            inicio = s.linhas[linha-1] if linha else -1
            pos = linha+1, s.tokens[i][1]-inicio
            if ((janela and not (arquivo == ESCOLHER and t == "janela" and a == i))
                    or ancestral or servico or "Connections.target" in origem
                    or "parent" in origem and nome in contrato):
                if (cat, nome, pos) not in existentes and not (nome == "parent" and ancestral):
                    registrar(i, "alcance", nome)
    return achados


def comparar(esperado, atual):
    tolerados = {k: n for k, n in esperado.items() if k[1] == "nao_suportado"}
    formas_atuais = {k: ps for k, ps in atual.items() if k[1] == "nao_suportado"}
    erros = comparar_c0({k: n for k, n in esperado.items() if k not in tolerados},
                        {k: ps for k, ps in atual.items() if k not in formas_atuais})
    for k, ps in sorted(formas_atuais.items()):
        motivo, origens, _, _ = json.loads(k[2])
        for linha, col in ps[tolerados.get(k, 0):]:
            erros.append(f"T101 NAO_SUPORTADO {k[0]}:{linha}:{col} {motivo} ({', '.join(origens)})")
    return erros


usos = formas


if __name__ == "__main__":
    sys.exit(main())
