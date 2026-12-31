#!/usr/bin/env python3
"""024 T064. Os botões dentro das telas de verdade: não se cobrem e continuam fazendo o que faziam.

O botão desenha a altura dele (44 ou, no pequeno, 34) mesmo quando quem usa pede um lugar menor: o desenho passa do lugar
e, com mais de uma linha, uma pílula cai por cima da outra. Aqui, com o Main de verdade e os nomes das formas de pagamento
lidos do núcleo, em quatro tamanhos de janela, a 100% e a 150%:
- "Ajustar estoque" (os motivos prontos), "Pagar" (Financeiro, A pagar) e "Receber" (crediário);
- entre os desenhos há pelo menos 8 de folga, e os lugares de clicar, de pelo menos 40, não se cruzam;
- o clique na beira de cada pílula escolhe aquela pílula; todas ficam dentro da janelinha, e ela, dentro da janela;
- nenhuma tela fixa a altura do lugar de um Botao, nem pelo Layout: quem quer menor usa `pequeno` ou `altura`.

Uma propriedade nova no botão pode tapar o nome de algo da tela: dentro de uma lista, `motivo.perguntar(...)` acharia a
propriedade do botão, e não a janelinha. Por isso:
- "Repassar", "Estornar" (movimento, pagamento e recebimento) e "Cancelar encomenda" abrem a pergunta do motivo;
- nenhum componente nosso tapa um `id` usado dentro de uma lista.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_024_botoes_telas.py [raiz] [caso...]
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402

CENA = """
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "BotoesTelas024"
    when: windowShown
    width: 100; height: 100
    property var w: null

    function initTestCase() {
        const ok = d => ({ok: true, dados: d})
        Api.respostas = {
            menu: ok({todos: []}), avisos_do_dia: ok([]),
            permissao: ok({pode:true}),
            lembranca_ler: ok({de:"u1", estado:null}),
            lembranca_guardar: d => ok({apagado:d.estado === null}),
            formas_pagamento: ok(FORMAS_DA_VENDA),
            pagar_formas: ok({formas: FORMAS_DA_CONTA, contas: [{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", tipo: "caixa"}], gaveta: null, categorias: []}),
            receber_calcular: ok({saldo: "120,00", jurosSugerido: "0,00", juros: "0,00", desconto: "0,00", total: "120,00", troco: "0,00",
                                  continuaDevendo: "0,00", abates: [], cheques: null, erro: ""}),
            numero_somar: ok({texto: "150,00"}),
            // Uma linha em cada lista que tem um botão que pergunta o motivo.
            contas_loja: ok([{id: "caixa-geral", nome: "Caixa geral", saldo: "500,00", saldoInicial: "0,00", ativo: true, tipo: "caixa"}]),
            categorias: ok([]),
            cheques_painel: d => d?.conferirId ? ok({situacao:"carteira", usos:[]}) :
                ok({emCarteira: "80,00", quantosEmCarteira: 1, bonsAteHoje: "80,00", proximos30Dias: "0,00", devolvidos: "0,00",
                cheques: [{id: "x1", numero: "77", situacao: "carteira", nomeSituacao: "Em carteira", atrasado: false, bomPara: "23/12", emitente: "Ana",
                           banco: "", cliente: "", conta: "", situacaoEm: "", observacoes: "", valor: "80,00"}]}),
            conta_loja_extrato: ok({linhas: [{id: "m1", data: "23/12/2026", descricao: "Material de limpeza", tipo: "Saída", categoria: "", futuro: false,
                estornado: false, motivoEstorno: "", entrada: false, valor: "30,00", saldo: "500,00", estornavel: true}]}),
            encomendas_painel: ok({aPedir: 1, pedidas: 0, chegaram: 0, semAviso: 0, encomendas: [{id: "e1", numero: "104", caixa: "", situacao: "aberta",
                nomeSituacao: "A pedir", quantidade: "1", descricao: "Amortecedor", cliente: "Marina", telefone: "", desde: "hoje", avisado: false, avisadoEm: "",
                motivo: "", observacoes: "", pagamento: "falta", nomePagamento: "Falta pagar", temWhatsapp: false, chegando: ""}]}),
            pagar_ficha: ok({motivoCancelamento: "", parcela: {descricao: "Aluguel", fornecedor: "", categoria: "", documento: "", parcela: "1/1", competencia: "",
                vencimento: "10/12/2026", valor: "150,00", saldo: "0,00", pago: "150,00", observacoes: "", situacao: "paga", compraId: ""},
                pagamentos: [{id: "p1", data: "10/12/2026", forma: "Pix", chequeNumero: "", origem: "Banco", usuario: "Ana", juros: "0,00", desconto: "0,00",
                              estornado: false, motivoEstorno: "", total: "150,00"}]}),
            receber_cliente: ok({clienteId: "c1", nome: "Marina", telefone: "", documento: "", parcelas: [],
                situacao: {limite: 0, vencido: "0,00", emAberto: "0,00"},
                recebimentos: [{id: "r1", quando: "22/12/2026", forma: "Dinheiro", caixa: "Caixa 1", numero: "9", estornado: false, motivoEstorno: "",
                                valor: "85,00", estornavel: true}]})
        }
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1"}
    }
    function cleanupTestCase() {
        w.visible = false
        w.destroy()
        Tema.tema = "dely"
        wait(30)
    }
    function todos(item, achar, lista) {
        lista = lista || []
        if (achar(item)) lista.push(item)
        for (const f of item.children) todos(f, achar, lista)
        return lista
    }
    function aVista(item) {
        for (let i = item; i; i = i.parent)
            if (!i.visible || i.opacity === 0) return false
        return true
    }
    // As janelinhas não são filhas à vista de ninguém: moram entre os dados da tela.
    function janelinha(item, achar) {
        for (const d of Array.from(item.data || [])) {
            if (d && typeof d.abrirCom === "function" && achar(d))
                return d
            const j = d && d.data ? janelinha(d, achar) : null
            if (j)
                return j
        }
        return item.item ? janelinha(item.item, achar) : null
    }
    function rolarAte(item) {
        let m = item.parent
        while (m && !(m.contentY !== undefined && m.contentHeight > m.height + 0.5))
            m = m.parent
        if (!m)
            return
        const y = item.mapToItem(m.contentItem, 0, 0).y
        m.contentY = Math.max(0, Math.min(m.contentHeight - m.height, Math.min(y - 8, Math.max(y + item.height + 8 - m.height, m.contentY))))
        wait(20)
    }
    function tela(nome, dados) {
        w.trocarPara(nome, dados)
        passar(200)
        return todos(w.contentItem, i => typeof i.pop === "function" && i.depth !== undefined)[0].currentItem
    }

    // Cada janelinha: como abrir, os nomes das pílulas e o que muda quando se escolhe uma.
    property var ajuste: null
    readonly property var casos: ({
        ajustar: {nomes: ["Contagem", "Avaria ou perda", "Correção de cadastro", "Devolução ao fornecedor"],
            abrir: () => {
                ajuste = ajuste || Qt.createQmlObject("import rustinho; AjusteEstoque {}", w.contentItem)
                ajuste.abrirCom("p1", "3", "UN")
                return ajuste
            },
            escolhida: j => todos(j.contentItem, i => i.corretor === "estoque_ajustar")[0].texto},
        pagar: {nomes: FORMAS_DA_CONTA.map(f => f.nome),
            abrir: () => {
                const j = janelinha(tela("TelaFinanceiro", {secao: "pagar"}), d => typeof d.escolherForma === "function")
                j.abrirCom({id: "c1", descricao: "Aluguel", saldo: "150,00", vencimento: "10/12/2026", diasAtraso: 3})
                return j
            },
            escolhida: j => FORMAS_DA_CONTA.find(f => f.forma === j.forma).nome},
        receber: {nomes: FORMAS_DA_VENDA.filter(f => f.forma !== "crediario").map(f => f.nome),
            abrir: () => {
                const j = janelinha(tela("TelaReceber", {}), d => d.avisoRascunho !== undefined && d.calc !== undefined)
                j.abrirCom()
                return j
            },
            escolhida: j => FORMAS_DA_VENDA.find(f => f.forma === j.forma).nome}
    })
    property var linhasVistas: ({})

    function test_pilulas_data() {
        const l = []
        for (const q of ["ajustar", "pagar", "receber"])
            for (const [x, y] of [[1280, 760], [1000, 760], [400, 800], [340, 700]])
                l.push({tag: q + " " + x + "x" + y, quem: q, l: x, a: y})
        return l
    }
    function test_pilulas(d) {
        w.width = d.l
        w.height = d.a
        const caso = casos[d.quem], j = caso.abrir()
        verify(j, "não há a janelinha")
        tryVerify(() => j.opened, 2000)
        assentar(w.contentItem, 100)
        const miolo = j.contentItem
        const p = caso.nomes.map(n => todos(miolo, i => i.tipo !== undefined && i.altura !== undefined && i.text === n && aVista(i))[0])
        p.forEach((b, k) => verify(b, "FALTA a pílula " + caso.nomes[k]))
        const ret = i => { const o = i.mapToItem(null, 0, 0); return {x: o.x, y: o.y, fimX: o.x + i.width, fimY: o.y + i.height} }
        // A distância entre dois retângulos no eixo em que estão separados (negativa: um por cima do outro).
        const folga = (a, b) => Math.max(Math.max(a.x, b.x) - Math.min(a.fimX, b.fimX), Math.max(a.y, b.y) - Math.min(a.fimY, b.fimY))
        const desenhos = p.map(b => ret(b.background)), lugares = p.map(ret)
        for (let i = 0; i < p.length; ++i) {
            for (let k = i + 1; k < p.length; ++k) {
                verify(folga(desenhos[i], desenhos[k]) >= 7.9, "SOBREPOSTAS: " + p[i].text + " e " + p[k].text + ", folga de " + folga(desenhos[i], desenhos[k]).toFixed(1))
                verify(folga(lugares[i], lugares[k]) >= 0, "LUGARES_CRUZADOS: " + p[i].text + " e " + p[k].text)
            }
            verify(p[i].width >= 40 && p[i].height >= 40, "LUGAR_DE_CLICAR de " + p[i].text + ": " + p[i].width + " x " + p[i].height)
        }
        // Nada sai da janelinha, nem ela da janela.
        const dentro = ret(miolo)
        for (let i = 0; i < p.length; ++i)
            verify(desenhos[i].x >= dentro.x - 0.5 && desenhos[i].fimX <= dentro.fimX + 0.5, "SAI_DA_JANELINHA: " + p[i].text)
        verify(j.y >= 0 && j.y + j.height <= w.height, "a janelinha sai da janela")
        linhasVistas[d.quem] = Math.max(linhasVistas[d.quem] || 1, new Set(lugares.map(l => Math.round(l.y))).size)
        // Na beira de cima e na de baixo, o clique é da própria pílula. A do meio primeiro, para a escolha mudar sempre.
        // O vão tem de ter parado (N6), e a pílula, de estar à vista: no vão a janelinha é mais baixa, e o que não cabe rola.
        tryVerify(() => !w.descartandoClique, 3000, "o vão não parou")
        for (const b of p.slice().reverse())
            for (const y of [1, b.height - 1]) {
                rolarAte(b)
                mouseClick(b, b.width / 2, y)
                compare(caso.escolhida(j), b.text, "ESCOLHA na beira " + (y === 1 ? "de cima" : "de baixo"))
            }
        j.close()
        tryVerify(() => !j.visible, 2000)
    }
    // O botão da linha abre a pergunta certa, pelo clique de verdade.
    function test_pergunta_o_motivo_data() {
        const f = (secao, preparar) => () => { const t = tela("TelaFinanceiro", {secao: secao}); if (preparar) preparar(t); return t }
        const escolher = id => t => { todos(t, i => i.linhaEscolhida !== undefined)[0].linhaEscolhida = id }
        return [
            {tag: "repassar cheque", abrir: f("cheques", escolher("x1")), botao: "Repassar", titulo: "Repassar o cheque nº 77?"},
            {tag: "estornar movimento", abrir: f("contas"), botao: "Estornar", titulo: "Estornar o movimento?"},
            {tag: "estornar pagamento", abrir: f("pagar", t => todos(t, i => typeof i.abrirConta === "function")[0].abrirConta("c1")),
             botao: "Estornar", titulo: "Estornar o pagamento?"},
            {tag: "estornar recebimento", abrir: () => { const t = tela("TelaReceber", {}); t.abrirCliente("c1"); t.verPagamentos(true); return t },
             botao: "Estornar", titulo: "Estornar o pagamento?"},
            {tag: "cancelar encomenda", abrir: () => { const t = tela("TelaEstoque", {secao: "encomendas"}); escolher("e1")(t); return t },
             botao: "Cancelar encomenda", titulo: "Cancelar a encomenda nº 104?"}]
    }
    function test_pergunta_o_motivo(d) {
        w.width = 1280
        w.height = 760
        const t = d.abrir()
        passar(500)
        // O botão mora na tela ou, no pagamento de uma conta, na ficha dela.
        const ficha = janelinha(t, j => j.opened === true)
        const b = todos(ficha ? ficha.contentItem : t, i => i.tipo !== undefined && i.altura !== undefined && i.text === d.botao && aVista(i) && i.width > 0)
        compare(b.length, 1, "o botão " + d.botao)
        mouseClick(b[0])
        const p = pergunta(t)
        verify(p, "não há a pergunta")
        tryVerify(() => p.opened, 1000, "PERGUNTA_MUDA: " + d.botao + " não perguntou o motivo")
        compare(p.titulo, d.titulo)
        p.close()
        tryVerify(() => !p.visible, 2000)
        if (ficha) {
            ficha.close()
            tryVerify(() => !ficha.visible, 2000)
        }
    }
    function pergunta(item) {
        for (const d of Array.from(item.data || [])) {
            if (d && typeof d.perguntar === "function" && d.tipoBotao !== undefined)
                return d
            const j = d && d.data ? pergunta(d) : null
            if (j)
                return j
        }
        return item.item ? pergunta(item.item) : null
    }
    // As provas acima só valem se em algum tamanho as pílulas passaram de uma linha.
    function test_quebraram_a_linha() {
        for (const q in linhasVistas)
            verify(linhasVistas[q] > 1, q + ": coube numa linha em todos os tamanhos")
    }
}
"""


def formas(arquivo):
    """As formas de pagamento do núcleo, com os nomes da tela."""
    texto = arquivo.read_text(encoding="utf-8")
    bloco = re.search(r"pub const FORMAS:.*?= &\[(.*?)\n\];", texto, re.S)[1]
    achadas = re.findall(r'\("(\w+)", "([^"]+)"(?:, (?:true|false))?\)', bloco)
    assert len(achadas) >= 5, f"formas de pagamento não achadas em {arquivo}"
    return [{"forma": f, "nome": n, "disponivel": True} for f, n in achadas]


def limpar(texto):
    """O QML sem comentários nem textos entre aspas, com as mesmas linhas."""
    return re.sub(r'"(?:[^"\\\n]|\\.)*"|\'(?:[^\'\\\n]|\\.)*\'|//[^\n]*', lambda m: "" if m[0][0] == "/" else '""', texto)


def nomes_tapados(raiz):
    """Nome de propriedade de um componente nosso que tapa um `id` de fora, usado numa ligação dele dentro de uma lista.

    Em cada contexto (a tela, o delegado, o rodapé da lista), o QML procura o nome primeiro nos `id`, depois nas propriedades
    do objeto da ligação, e só então no contexto de fora. Por isso o `id` da tela perde para a propriedade do componente."""
    arquivos = {p.stem: limpar(p.read_text(encoding="utf-8")) for d in ("app/qml", "app/base") for p in sorted((raiz / d).glob("*.qml"))}

    def propriedades(nome):
        if nome not in arquivos:
            return set()
        texto, achadas, fundo = arquivos[nome], set(), 0
        raiz_do_tipo = re.search(r"^([A-Z]\w*)\s*\{", texto, re.M)
        for linha in texto[raiz_do_tipo.start():].splitlines():
            m = re.match(r"\s*(?:(?:default|required|readonly)\s+)*(?:property\s+[\w<>.]+|signal|function)\s+(\w+)", linha)
            if m and fundo == 1:
                achadas.add(m[1])
            fundo += linha.count("{") - linha.count("}")
        return achadas | (propriedades(raiz_do_tipo[1]) if raiz_do_tipo[1] != nome else set())

    proprias, achados = {n: propriedades(n) for n in arquivos}, []
    peca = re.compile(r"(?<![\w.])((?:delegate|header|footer|highlight|sourceComponent)\s*:\s*)?([A-Z]\w*)\s*\{|\{|\}|(?<![\w.])id\s*:\s*(\w+)|(?<![\w.])([a-z_]\w*)\b(?!\s*:)")
    for nome, texto in arquivos.items():
        pilha, donos, usos = [], {}, []
        for m in peca.finditer(texto):
            if m[0] == "}":
                pilha = pilha[:-1]
            elif m[0].endswith("{"):
                de_fora = pilha[-1] if pilha else ("", ())
                # Um contexto novo: o que a lista repete, o rodapé dela, o que um Loader ou um Component guarda.
                novo = m[1] or m[2] == "Component" or (m[2] and de_fora[0] == "Repeater")
                pilha.append((m[2] or de_fora[0], de_fora[1] + ((m.start(),) if novo else ())))
            elif m[3] and pilha:
                donos.setdefault(m[3], []).append(pilha[-1][1])
            elif m[4] and pilha and m[4] in proprias.get(pilha[-1][0], ()):
                usos.append((m[4], pilha[-1], texto.count("\n", 0, m.start()) + 1))
        for usado, (tipo, onde), linha in usos:
            # O `id` mais perto do uso, entre os que o uso enxerga: se está num contexto de fora, a propriedade ganha dele.
            visiveis = [d for d in donos.get(usado, []) if onde[:len(d)] == d]
            if visiveis and max(map(len, visiveis)) < len(onde):
                achados.append(f"{nome}.qml:{linha} ({tipo}.{usado})")
    return sorted(set(achados))


# As peças que envolvem a linha de qualquer tela: tudo o que a tela escreve dentro da linha procura o nome primeiro nelas.
PECAS_DE_LISTA = ("ListaBase", "LinhaBase", "CabecalhoLista", "SeparadorDeBloco", "MenuDaLinha")


def nomes_repetidos(raiz):
    """Nome próprio de uma peça de lista que outro arquivo já usa num `id`, propriedade, sinal ou função."""
    proprio = r"\b(?:property\s+(?:alias|[\w<>.]+)|signal|function)\s+(\w+)"
    arquivos = {p.stem: limpar(p.read_text(encoding="utf-8")) for p in sorted((raiz / "app/qml").glob("*.qml"))}
    achados = [n + ".qml (não existe)" for n in PECAS_DE_LISTA if n not in arquivos]
    for peca in PECAS_DE_LISTA:
        # Só o que está na raiz da peça: é o que se enxerga de fora.
        nomes = set(re.findall(r"^    (?:(?:default|required|readonly)\s+)*" + proprio, arquivos.get(peca, ""), re.M))
        for outro, texto in arquivos.items():
            if outro not in PECAS_DE_LISTA:
                achados += [f"{peca}.{n} ({outro}.qml)" for n in sorted(nomes & set(re.findall(r"\bid\s*:\s*(\w+)", texto) + re.findall(proprio, texto)))]
    return achados


def alturas_no_texto(texto):
    """As linhas em que um Botao tem a altura do lugar fixada: pela própria altura ou pela que pede ao Layout."""
    # `Layout.preferredHeight: 40`, ou `Layout { preferredHeight: 40 }`, que é a mesma coisa.
    altura = r"(?<![\w.])(?:implicitHeight|height|Layout\.(?:preferred|minimum|maximum)Height|(?:preferred|minimum|maximum)Height)\s*:"
    achadas, pilha = [], []
    for n, linha in enumerate(limpar(texto).splitlines(), 1):
        for m in re.finditer(r"(\w*)\s*\{|\}|" + altura, linha):
            if m[0] == "}":
                pilha = pilha[:-1]
            elif m[0].endswith("{"):
                pilha.append(m[1])
            elif next((t for t in reversed(pilha) if t != "Layout"), "") in ("Botao", "BotaoCartao"):
                achadas.append(n)
    return achadas


def alturas_fixas(raiz):
    """Botao com a altura do lugar fixada por quem usa: o desenho passa dele, porque não encolhe junto."""
    return [f"{p.name}:{n}" for p in sorted((raiz / "app/qml").glob("*.qml")) if p.name != "Botao.qml"
            for n in alturas_no_texto(p.read_text(encoding="utf-8"))]


def regra_da_altura():
    """A própria regra, em QML de mentira: o que ela tem de achar e o que tem de deixar passar."""
    ruins = ["height: 30", "implicitHeight: 30", "Layout.preferredHeight: 30", "Layout.minimumHeight: 30", "Layout.maximumHeight: 30",
             "Layout.preferredHeight : tela.x ? 30 : -1", "Layout { preferredHeight: 30 }"]
    bons = ["altura: 40", "pequeno: true", "Layout.preferredWidth: 30", "Layout.fillHeight: true", "// Layout.preferredHeight: 30",
            'text: "Layout.preferredHeight: 30"', "contentItem: Item { Layout.preferredHeight: 30; height: 30 }"]
    erros = []
    for tipo in ("Botao", "BotaoCartao"):
        for modelo in ("Item {\n %s {\n  id: b\n  %s\n }\n}", "Item {\n\n\n %s { %s }\n}"):
            erros += [f"não acha `{x}` num {tipo}" for x in ruins if alturas_no_texto(modelo % (tipo, x)) != [4]]
            erros += [f"acha `{x}` num {tipo}" for x in bons if alturas_no_texto(modelo % (tipo, x))]
    erros += ["acha a altura do vizinho do botão"] if alturas_no_texto("Item {\n Botao { id: b }\n Layout.preferredHeight: 30\n}") else []
    return erros


if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    CENA = (CENA.replace("FORMAS_DA_VENDA", json.dumps(formas(raiz / "nucleo/src/operacao/caixa.rs"), ensure_ascii=False))
                .replace("FORMAS_DA_CONTA", json.dumps(formas(raiz / "nucleo/src/operacao/pagar.rs"), ensure_ascii=False)))
    casos = ["BotoesTelas024::" + c for c in sys.argv[2:]]
    sistema = bancada.SISTEMA.replace("signal aberto", "function ocupado() { return false }\n    signal salvou(int pedido, string resposta)\n    signal aberto")
    api = bancada.API.rstrip()[:-1] + "    signal conferirConsultas()\n    function comandoAtivo() { return false }\n}\n"
    codigo = max(bancada.rodar(raiz, CENA, api=api, extras={"Sistema": sistema}, casos=casos, escala=e) for e in ("1", "1.5"))
    regra = regra_da_altura()
    if regra:
        print("REPROVADO: a regra da altura do Botao: " + "; ".join(regra))
    fixas = alturas_fixas(raiz)
    if fixas:
        print("REPROVADO: ALTURA_FIXA num Botao (use `pequeno` ou `altura`): " + ", ".join(fixas))
    tapados = nomes_tapados(raiz)
    if tapados:
        print("REPROVADO: NOME_TAPADO (dentro da lista, vale a propriedade do componente, e não o id da tela): " + ", ".join(tapados))
    repetidos = nomes_repetidos(raiz)
    if repetidos:
        print("REPROVADO: NOME_REPETIDO (dentro da linha, a peça da lista taparia o da tela): " + ", ".join(repetidos))
    raise SystemExit(codigo or bool(regra or fixas or tapados or repetidos))
