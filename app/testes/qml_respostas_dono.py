"""Dev.4, decisões de 30/12. Main e abismo reais, com o menu da loja e respostas simuladas."""
import json
import os
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

AQUI = Path(__file__).resolve().parent
sys.path[:0] = [str(AQUI), str(AQUI / "bancada024")]
import bancada
import partida_real
import qml_023_inicio as inicio
from qml_024_inicio_novo import funcoes

CENA = inicio.CENA.split("    function test_cada_aviso_vira_uma_pilula()")[0].replace(
    'name: "AvisosInicio023"', 'name: "RespostasDono"') + r"""
    readonly property var menuCompleto: MENU
    function balcao(n, avisos) {
        preparar(avisos)
        Api.respostas.menu = ok({todos: menuCompleto.map(f => Object.assign({}, f, {podeFixar:true, fixo:false,
                                                               pendencias:f.id === "pecas" ? n : 0}))})
        w.estado = estadoDe("u1", "Renan", {loja:"Central", caixa:"Nosso caixa"})
    }
    function atalho() {
        const atalhos = todos(tela, i => i.clicked !== undefined && aVista(i) && i.text === "Assistente de XML")
        compare(atalhos.length, 1, "o atalho fixo e só ele")
        return atalhos[0]
    }
    function test_inicio_data() {
        const casos = []
        for (const tema of ["cerejeira", "cerejeira_noite", "dely", "dely_noite"])
            for (const [l,a] of (tema === "cerejeira" ? [[1366,768],[1920,1080],[1024,600],[400,800]] : [[1366,768]]))
                for (const n of [0, 1234])
                    casos.push({tag:tema+"_"+l+"x"+a+"_"+n, tema, l, a, n})
        return casos
    }
    function test_inicio(d) {
        const xml = aviso("xml_pendencias", "acao", "1234 itens de XML esperam virar peça.",
                          [botao("Resolver com o assistente", "abrir", {funcao:"pecas", secao:"pendencias_xml"})])
        balcao(d.n, [])
        Tema.tema = d.tema
        tamanho(d.l, d.a)
        irAoInicio()
        const b = atalho()
        const rotulo = todos(b, i => i.truncated !== undefined && i.visible && i.text)[0]
        compare(rotulo.text, "Assistente de XML")
        verify(!rotulo.truncated)
        for (const com of [false,true]) {
            doNucleo = com ? (d.n ? [xml, receber, parada] : [receber, parada, notas]) : []
            reler()
            if (com) aberto()
            else fechado()
            wait(220)
            compare(atalho(), b)
            const p = visto(b, 0, 0), fim = visto(b, b.width, b.height-1)
            verify(p.x >= 0 && p.y >= 0 && fim.x <= w.width && fim.y < w.height)
            compare(fim.y - p.y, b.height-1, "o corte atravessou o botão")
            if (com) verify(fim.y <= partida.corteAgora || p.y >= partida.corteAgora + partida.vao)
            foto("inicio_" + d.tag + (com ? "_avisos" : "_livre"))
            for (const i of todos(tela, i => i !== b && aVista(i) && (i.colarCopiar === true || (i.clicked !== undefined && i.text !== undefined) ||
                                      ["lojaNoInicio","dataDoInicio","nomeNoInicio","saudacaoDoInicio","enfeiteDoInicio"].includes(i.objectName)))) {
                const q = i.mapToItem(b,0,0)
                verify(q.x + (i.contentWidth || i.width) <= 0 || q.x >= b.width || q.y + i.height <= 0 || q.y >= b.height,
                       "encontro com " + (i.objectName || i) + " em " + q + " " + i.width + "x" + i.height)
            }
        }
        tela.focarBusca()
        for (let i = 0; i < 5 && !b.activeFocus; ++i) keyClick(Qt.Key_Backtab)
        verify(b.activeFocus, "falta o atalho no teclado")
        if (d.n) keyClick(Qt.Key_Return)
        else clicarOndeVe(b)
        tryVerify(() => naTela("TelaPendenciasXml"), 2000)
        compare(chamadas("aviso_dispensar").length, 0)
    }
    function test_luz_com_loja_comprida() {
        balcao(1,[receber])
        w.estado = estadoDe("u1","Renan",{loja:"Auto Peças e Oficina Mecânica da Rodovia",caixa:"Computador do balcão"})
        tamanho(400,800)
        irAoInicio()
        aberto()
        dispensarNoClique(receber.frase)
        fechado()
        const b = atalho(), ponto = luz()
        verify(ponto && ponto.x + ponto.width <= ponto.parent.width)
        verify(ponto.y + ponto.height <= b.y || ponto.x + ponto.width <= b.x)
        clicarOndeVe(ponto)
        aberto()
        compare(frases(),[receber.frase])
        clicarOndeVe(b)
        tryVerify(() => naTela("TelaPendenciasXml"))
    }
    function test_sem_acesso() {
        noInicio([])
        verify(!todos(tela, i => i.text === "Assistente de XML" && aVista(i)).length)
        tela.menu = {todos:[{id:"pecas", disponivel:false, titulo:"Peças", icone:"pecas"}]}
        verify(!todos(tela, i => i.text === "Assistente de XML" && aVista(i)).length)
    }
    function test_pecas() {
        balcao(0, [])
        ir("TelaPecas")
        verify(!item("botaoPendenciasXml") && !aTela().includes("Assistente de XML"))
        tela.pendenciasXml = 1
        compare(item("botaoPendenciasXml").text, "1 pendência XML")
        tela.pendenciasXml = 2
        compare(item("botaoPendenciasXml").text, "2 pendências XML")
        clicarOndeVe(item("botaoPendenciasXml"))
        tryVerify(() => naTela("TelaPendenciasXml"))
    }
    function test_rascunho_do_assistente() {
        balcao(0, [])
        trabalhos.meus = [{id:"meu", tipo:"pendencias_xml", titulo:"Pendências de identificação"}]
        irAoInicio()
        aberto()
        const frase = "Você tem um lote de XML em andamento."
        compare(frases().filter(f => f === frase).length, 1)
        dispensarNoClique(frase)
        minutos = 44
        reler()
        verify(!pilulaDe(frase))
        minutos = 45
        reler()
        aberto()
        tocar(frase, "Continuar")
        tryVerify(() => naTela("TelaPendenciasXml"))
    }
    function test_sem_repetir_a_queda() {
        balcao(0, [])
        trabalhos.meus = [{id:"meu", tipo:"pendencias_xml", titulo:"Pendências de identificação"}]
        trabalhos.deixadosNaQueda = ["meu"]
        irAoInicio()
        aberto()
        compare(frases(), ["Você tinha 1 rascunho em andamento quando o Rustinho fechou. Está guardado."])
    }
    function test_destino_das_duplicatas_data() {
        return ["pendentes", "identificar", "diferencas", "codigos", "juntadas"].map(tag => ({tag}))
    }
    function test_destino_das_duplicatas(d) {
        const ver = botao("Ver", "abrir", {funcao:"pecas", secao:"duplicatas", vista:d.tag})
        balcao(0, [aviso("codigos","acao","Confira os cadastros.",[ver])])
        Api.respostas.conflitos_listar = ok([])
        Api.respostas.codigos_situacao = ok({
            pendentes: 1, pendentesDeste: 0, pessoasPendentes: 0, esperando: [], pessoasEsperando: [], pessoasRepetidas: [],
            bloqueio: d.tag === "identificar" ? {texto:"Confirme este caixa.", podeConfirmar:true, podeRegistrar:false} : null,
            repetidos: [{tipo:"interno", codigo:"AA-1", pecas:[]}],
            juntadas: [{id:"j", nome:"Lona", paraNome:"Lona Scania", sobras:["Estoque"], circulo:false, disputa:false}]
        })
        irAoInicio()
        aberto()
        tocar("Confira os cadastros.", "Ver")
        tryVerify(() => naTela("TelaDuplicatas"))
        compare(pilha().currentItem.alvo, "grupo:" + d.tag)
        const linha = pilha().currentItem.linhaDoAlvo()
        verify(!!linha && linha.visible)
        if (d.tag === "pendentes") verify(linha.text.startsWith("Dar código"))
        if (d.tag === "identificar") compare(linha.text,"Confirme este caixa.")
        if (d.tag === "diferencas") compare(linha.titulo,"Diferenças entre caixas")
        if (d.tag === "codigos") compare(linha.modelData.codigo,"AA-1")
        if (d.tag === "juntadas") compare(linha.modelData.id,"j")
    }
    function test_cheque_data() { return [{tag:"1366",l:1366,a:768},{tag:"400",l:400,a:800}] }
    function test_cheque(d) {
        preparar([])
        tamanho(d.l, d.a)
        const frase = "Esta venda foi encerrada com acerto de R$ 450,00 e desconto. A devolução com acerto ainda não está disponível."
        const venda = {numero:"14", quando:"30/12/2026", caixa:"Caixa 1", cliente:"Oficina do Zé", situacao:"concluida",
                       total:"600,00", crediarioAberto:"0,00", itens:[{vendaItemId:"i", codigo:"01", descricao:"Bateria 60 Ah",
                       unidade:"UN", vendido:"2", devolvido:"0", encomendado:"0", entregue:"2", pode:"2", valorUnitario:"300,00"}]}
        Api.respostas.devolucao_venda = ok(venda)
        Api.respostas.devolucao_calcular = ok({itens:1, valor:"600,00", partes:[], precisaResto:false, erro:frase, campo:"chequesDevolvidos"})
        ir("TelaDevolucao", {vendaId:"v"})
        tela.tudo()
        tela.guardarRascunhoAgora(false)
        tela.parte = "como"
        aberto()
        for (const gravar of [false,true]) {
            if (gravar) {
                fila.esvaziar()
                fechado()
                tela.aposDevolver({ok:false, campo:"chequesDevolvidos", erro:frase},false)
            }
            for (const oculto of [false,true]) {
                parado()
                const olho = item("olho")
                verify(olho)
                if (Tema.oculto !== oculto) clicarOndeVe(olho)
                tryCompare(Tema, "oculto", oculto)
                wait(150)
                const msg = todos(tela, i => aVista(i) && i.text && String(i.text).startsWith("Esta venda foi encerrada"))[0]
                verify(msg)
                compare(msg.text, oculto ? frase.replace("450,00","•••") : frase)
                verify(!msg.truncated && msg.contentHeight <= msg.height+1 && msg.contentWidth <= msg.width+1)
                const p = msg.mapToItem(tela,0,0)
                verify(p.x >= 0 && p.y >= 0 && p.x+msg.width <= tela.width+1 && p.y+msg.height <= tela.height+1,
                       "frase fora da tela " + p + " " + msg.width + "x" + msg.height + " em " + tela.width + "x" + tela.height)
                if (gravar) foto("cheque_"+d.tag+(oculto ? "_fechado" : "_aberto"))
            }
        }
    }
    function test_peca_baixa() {
        preparar([])
        w.abismoLigado = false
        ir("TelaPecas")
        const c = Qt.createComponent("rustinho/EscolherPeca.qml")
        const j = c.createObject(tela,{alturaLivre:330})
        j.abrirCom("Lona de freio", "")
        tryCompare(j,"opened",true)
        waitForRendering(j.contentItem)
        wait(100)
        const b = todos(j.contentItem, i => i.text === "Usar esta peça" && i.clicked !== undefined)[0]
        const l = findChild(j.contentItem,"listaDaEscolha")
        const y = b.mapToItem(j.contentItem,0,b.height).y
        verify(y <= j.contentItem.height+0.5, "botão fora do painel "+y+" > "+j.contentItem.height)
        verify(l.height >= Tema.medida.linha && l.currentItem)
        keyClick(Qt.Key_Down)
        compare(l.currentIndex,1)
        mouseClick(b)
        tryCompare(j,"opened",false)
        j.destroy()
    }
}
"""


def main():
    raiz = Path(sys.argv[1])
    fotos = os.environ.get("RUSTINHO_FOTOS", "")
    cena = CENA.replace("FOTOS", json.dumps(fotos)).replace("MENU", json.dumps(funcoes(raiz), ensure_ascii=False))
    with TemporaryDirectory(prefix="rustinho-dono-") as pasta:
        os.environ["QML_IMPORT_PATH"] = partida_real.compilar(raiz, pasta)
        return bancada.rodar(raiz, cena, api=inicio.API, extras=partida_real.TIPOS,
                             casos=["RespostasDono::" + c for c in sys.argv[2:]])


if __name__ == "__main__":
    sys.exit(main())
