#!/usr/bin/env python3
"""O que sai da lista sai mesmo, e nenhuma lista que perde e ganha muitas chaves derruba o Rustinho.

Um objeto que perde muitas chaves de TEXTO com `delete` (umas 255, somando todas) passa a errar: algumas continuam nele,
nos dois Qt, e no 6.8.3 (o dos pacotes) o programa cai (SIGSEGV). Vale também para uma cópia que perde muitas de uma vez.
Aqui, o código de verdade passa por isso centenas de vezes, cada caso num processo só dele: uma queda reprova o caso.

- as decisões do assistente de XML (desmarcadas, nomes, descartes, ligações), uma a uma e um lote grande de uma vez, as
  escolhas puladas e a lista das peças sem preço, que relê a ficha de cada peça a cada abertura;
- as cópias de um trabalho que mudou em outro lugar (CopiasDeTrabalho);
- a quantidade da etiqueta, que troca uma chave só, e os pedidos em andamento do Api, cujas chaves são números: esses
  dois ficam com o `delete`, porque os casos daqui provam que aguentam.

A trava que não deixa nascer outro `delete` está no estatico_t101_telas_sem_janela.py.

Uso: RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_chaves_que_saem.py [raiz] [caso...]
"""
import sys
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada  # noqa: E402

API = bancada.API.replace("function cancelarAperto(n) {}", """function cancelarAperto(n) {}
    function comResumo(cmd, dados) { return dados }
    function chamarDemorado(cmd, dados, texto, depois) { depois(responder(cmd, dados)) }""")

TELAS = """
import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

TestCase {
    id: teste
    name: "Chaves"
    when: windowShown
    width: 100; height: 100
    property var w: null
    readonly property var ids: Array(24).fill("").map((x, i) => "3f2a91c0-" + i + "-peca")

    function ok(d) { return {ok: true, dados: d} }
    function initTestCase() {
        Api.respostas = {menu: ok({todos: []}), avisos_do_dia: ok([]), permissao: ok({pode: true}),
            produto_abrir: d => ok({id: d.id, codigo: "101", nome: "Peça " + d.id, precoAberto: true}),
            etiqueta_previa: d => ok({produtoId: d.id, codigo: "101", nome: "Peça", textoBarras: "101", preco: "10,00", semPreco: false, bloqueio: "", barras: "101"}),
            xml_pendencias_listar: ok([]), xml_lote_listar: ok([]), xml_pendencias_pagina: ok({itens: [], depoisDe: null}),
            xml_triagem: ok({itens: [], porFornecedor: {}, porMotivo: {}, resumo: {}, impressao: "i", contagem: {certezas: 0, novas: 0, escolhas: 0, gerente: 0}}),
            xml_lote_aplicar: ok({ligadas: 0, criadas: 0, irmas: 0, descartadas: 0, precoAberto: 0}), trabalho_guardar: ok({id: "r"})}
        const c = Qt.createComponent("rustinho/Main.qml")
        compare(c.status, Component.Ready, c.errorString())
        w = c.createObject(null)
        w.showNormal()
        Api.esperaTerminou()
        w.estado = {usuario: {id: "u1", nome: "Ana", papel: "gerente", gerente: true}, loja: "Loja", caixa: "Caixa 1", validadeOrcamento: 7}
    }
    function cleanupTestCase() { w.visible = false; w.destroy(); wait(30) }
    function abrir(nome, props) {
        w.trocarPara(nome, props || {})
        const achar = i => i.StackView && i.StackView.view ? i.StackView.view : [].concat(...Array.from(i.children).map(achar)).find(x => !!x)
        let v = null
        tryVerify(() => { v = achar(w.contentItem); return !!v && !v.busy && !!v.currentItem }, 5000)
        wait(50)
        return v.currentItem
    }
    function assistente() {
        const t = abrir("TelaPendenciasXml")
        tryVerify(() => t.estado === "vazio" || t.estado === "pronto", 5000)
        return t
    }

    // A lista das peças que ficaram sem preço: cada abertura relê a ficha de todas.
    function test_precoAberto() {
        const t = assistente()
        t.pecasCriadas = ids
        let comPreco = ""
        Api.respostas.produto_abrir = d => ok({id: d.id, codigo: "101", nome: "Peça", precoAberto: d.id !== comPreco})
        for (let v = 0; v < 600; ++v) {
            comPreco = ids[v % ids.length]
            t.abrirPrecoAberto()
            compare(t.listaPrecoAberto.map(p => p.id), ids.filter(i => i !== comPreco), "abertura " + v + ": a peça que ganhou preço na ficha dela sai da lista")
        }
    }
    // Outra pessoa resolveu as linhas: as decisões delas saem quando a página é lida de novo; as outras ficam.
    function test_decisoesQueSaem() {
        const t = assistente(), info = {}
        ids.forEach(i => info[i] = {pendenciaId: i, nomeProposto: "Nome"})
        for (let v = 0; v < 600; ++v) {
            t.dic = {[ids[0]]: {id: ids[0]}}
            t.infoNovas = info
            t.ordemNovas = ids
            for (const i of ids) {
                t.alternar(i)
                t.mudarNome(i, "Outro " + v)
                if (v % 2) t.descartar(i)
                else t.ligar(i, "p1")
            }
            verify(t.carregarNovas())
            const ficam = [t.desmarcadas, t.nomes, v % 2 ? t.descartes : t.ligacoes].map(d => Object.keys(d))
            compare(ficam, [[ids[0]], [ids[0]], [ids[0]]], "só a linha que ainda está pendente guarda a decisão")
            compare(t.nomes[ids[0]], "Outro " + v)
            t.alternar(ids[0])
            t.voltarAtras(ids[0])
        }
    }
    // Um lote grande, com o nome de cada peça mudado: cadastrado, nenhuma decisão dele fica para trás.
    function test_loteGrande() {
        const t = assistente(), muitas = Array(700).fill("").map((x, i) => "3f2a91c0-" + i + "-linha"), info = {}
        muitas.forEach(i => info[i] = {pendenciaId: i, nomeProposto: "Nome"})
        t.infoNovas = info
        t.ordemNovas = muitas
        const nomes = {}, deFora = muitas.slice(0, 10)
        muitas.forEach(i => nomes[i] = "Peça " + i)
        for (let v = 0; v < 3; ++v) {
            t.nomes = JSON.parse(JSON.stringify(nomes))
            t.desmarcadas = Object.assign({}, ...deFora.map(i => ({[i]: true})))
            t.estado = "pronto"
            t.pagina = "novas"
            t.cadastrar()
            compare([Object.keys(t.nomes).length, Object.keys(t.desmarcadas).length], [10, 10], "só as linhas que ficaram de fora guardam a decisão")
            verify(deFora.every(i => t.nomes[i] === nomes[i] && t.desmarcadas[i]))
        }
    }
    // As escolhas puladas que a pessoa resolveu depois.
    function test_puladas() {
        const t = assistente()
        const tri = {itens: ids.map(i => ({pendenciaId: i, destino: "escolha", motivo: "gtin_ambiguo", candidatos: ["p1"], notas: []})), porFornecedor: {}, porMotivo: {gtin_ambiguo: ids.length}, resumo: {},
                     impressao: "i", contagem: {certezas: 0, novas: 0, escolhas: ids.length, gerente: 0}}
        for (let v = 0; v < 300; ++v) {
            t.tri = tri
            t.indiceEscolha = 0
            for (let i = 0; i < ids.length; ++i)
                t.pular()
            compare(Object.keys(t.pulados).length, ids.length)
            t.indiceEscolha = 0
            t.opcaoMarcada = 0
            t.gravarEscolha(ids.slice(1))
            compare(Object.keys(t.pulados), [ids[0]], "só a que continua por resolver fica entre as puladas")
        }
    }
    // Uma chave só, no próprio item: a quantidade pela metade e a certa, uma depois da outra.
    function test_etiquetas() {
        const t = abrir("TelaEtiquetas")
        for (let i = 0; i < 3; ++i) t.adicionar(ids[i], 1)
        for (let v = 0; v < 1500; ++v)
            for (let i = 0; i < 3; ++i) {
                t.mudarQuantidade(i, "")
                compare(t.itens[i].edicao, "")
                t.mudarQuantidade(i, "12")
                verify(t.itens[i].edicao === undefined && t.itens[i].quantidade === 12)
            }
    }
}
"""

SOLTOS = """
import QtQuick
import QtTest
import rustinho

TestCase {
    name: "Chaves"
    property var guardados: ({})
    property int numero: 0
    // Sem isto, só a última cópia guardada continua existindo: as outras sumiram por fora.
    property bool guardarTudo: false
    CopiasDeTrabalho {
        id: copias
        executar: (cmd, d) => {
            if (cmd === "trabalho_guardar") {
                const id = "copia-" + (++numero)
                guardados = Object.assign({}, guardarTudo ? guardados : {}, {[id]: d.estado})
                return {ok: true, dados: {id: id}}
            }
            return {ok: true, dados: guardados[d.id] ? {resumo: {id: d.id}, estado: guardados[d.id]} : null}
        }
    }
    // O mesmo trabalho muda em outro lugar muitas vezes. Enquanto a cópia existe, ela não se repete; quando some (por fora,
    // ou esquecida), a edição é guardada de novo.
    function guardarVarias() {
        for (let i = 0; i < 24; ++i)
            verify(copias.preservar({id: "t" + i, tipo: "os", estado: {itens: [i]}}))
    }
    function test_copias() {
        for (let v = 0; v < 800; ++v) {
            guardarVarias()
            compare(Object.keys(copias.copias).length, 24, "volta " + v)
            if (v % 2)
                for (let i = 23; i >= 0; --i) {
                    copias.esquecer(copias.copias[Object.keys(copias.copias)[0]])
                    compare(Object.keys(copias.copias).length, i, "volta " + v + ": a cópia esquecida sai da lista")
                }
        }
        copias.preservar({id: "t", tipo: "os", estado: {itens: []}})
        const antes = numero
        copias.preservar({id: "t", tipo: "os", estado: {itens: []}})
        compare(numero, antes, "a cópia que ainda existe não se repete")
    }
    // Só metade é esquecida a cada volta: a outra metade continua na lista, e nenhuma se guarda duas vezes.
    function test_copiasEsquecidas() {
        guardarTudo = true
        for (let v = 0; v < 300; ++v) {
            guardarVarias()
            compare([Object.keys(copias.copias).length, numero], [24, 24 + 12 * v], "volta " + v)
            const pares = Object.keys(copias.copias).filter(k => JSON.parse(k)[3].itens[0] % 2 === 0)
            compare(pares.length, 12, "volta " + v)
            for (const chave of pares)
                copias.esquecer(copias.copias[chave])
            compare(Object.keys(copias.copias).filter(k => pares.includes(k)), [], "volta " + v + ": as esquecidas saíram")
        }
    }
    // As chaves do Api são o número de cada pedido, que só cresce: nenhuma volta.
    function test_pedidos() {
        const painel = {opened: true, pedidoAperto: 0}
        let ordem = []
        function reavaliar() { ordem.push(["conferir", Api.consultasSuspensas, Api.comandoAtivo()]) }
        function retomar() { ordem.push(["mostrar", Api.consultasSuspensas]) }
        verify(!!Api.conferirConsultas, "Revalidar as consultas antes de devolver o foco")
        Api.conferirConsultas.connect(reavaliar)
        Api.esperaTerminou.connect(retomar)
        Api.chamarDemorado("x", {}, "", () => {})
        Api.chamarAperto(painel, "y", {}, () => {})
        verify(Api.consultasSuspensas)
        Sistema.terminou(Sistema.numero - 1, '{"ok":true}')
        verify(Api.consultasSuspensas)
        compare(ordem, [])
        Sistema.terminou(Sistema.numero, '{"ok":true}')
        compare(ordem, [["conferir",true,""],["mostrar",false]])
        ordem = []
        Api.chamarDemorado("conta_deixar_de_ser_gerente", {}, "", () => {}, true)
        verify(Api.consultasSuspensas, "A espera da própria janela também protege a tela de fundo")
        Api.esperarNaJanela("conta_deixar_de_ser_gerente", "Conferindo")
        verify(Api.consultasSuspensas && ordem.length === 0)
        Sistema.terminou(Sistema.numero, '{"ok":true}')
        compare(ordem, [["conferir",true,""],["mostrar",false]])
        Api.conferirConsultas.disconnect(reavaliar)
        Api.esperaTerminou.disconnect(retomar)
        let respostas = 0
        for (let v = 0; v < 20000; ++v) {
            Api.chamarDemorado("x", {}, "", () => ++respostas)
            Api.chamarAperto(painel, "y", {}, () => ++respostas)
            const n = Sistema.numero
            Sistema.terminou(n - 1, '{"ok":true}')
            if (v % 2)
                Sistema.terminou(n, '{"ok":true}')
            else {
                Api.cancelarAperto(n)
                painel.pedidoAperto = 0
            }
            if (v % 1000 === 0)
                compare(Api.comandoAtivo(), "")
        }
        compare(respostas, 30000)
        compare(Api.comandoAtivo(), "")
        compare(Object.keys(Api._pendentes), [])
        compare(Object.keys(Api._apertos), [])
    }
}
"""

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal terminou(int pedido, string resposta)
    signal consultado(string canal, int pedido, string resposta)
    property int numero: 0
    function chamar_demorado(cmd, json) { return ++numero }
    function chamar(cmd, json) { return '{"ok":true}' }
    function cancelar_aperto(n) {}
    function ocupado() { return false }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else AQUI.parents[1]
    api = (raiz / "app/base/Api.qml").read_text(encoding="utf-8")
    cenas = [(TELAS, {"api": API}, caso) for caso in ("precoAberto", "decisoesQueSaem", "loteGrande", "puladas", "etiquetas")]
    cenas += [(SOLTOS, {"api": api, "extras": {"Sistema": SISTEMA}}, caso) for caso in ("copias", "copiasEsquecidas", "pedidos")]
    ruins = []
    for cena, mais, caso in cenas:
        if len(sys.argv) > 2 and caso not in sys.argv[2:]:
            continue
        saida = bancada.rodar(raiz, cena, casos=["Chaves::test_" + caso], tempo=300, **mais)
        if saida != 0:
            ruins.append(f"{caso} ({'o programa caiu' if saida < 0 else 'falhou'}, saída {saida})")
    print("REPROVADO: " + "; ".join(ruins) if ruins else "TUDO CERTO")
    raise SystemExit(1 if ruins else 0)
