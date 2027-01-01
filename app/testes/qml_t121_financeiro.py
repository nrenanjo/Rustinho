#!/usr/bin/env python3
"""016 T121. A pagar e Cheques na bancada Qt, com dados fictícios.

Usa as linhas, os cartões e o olho do aplicativo. O telefone não aparece nas
linhas dessas listas. Sua cobertura é verificada em um Campo do mesmo grupo.
A cena entrega a confirmação de acesso visual e o sinal de vencimento. O
tempo até vencer e a senha real são verificados nas provas do programa.

RUSTINHO_QMLTESTRUNNER=<qmltestrunner> python3 -I app/testes/qml_t121_financeiro.py [raiz] [caso...]
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada  # noqa: E402


CENA = r"""
import QtQuick
import QtTest
import rustinho

TestCase {
    id: teste
    name: "FinanceiroT121"
    width: 1400
    height: 860
    visible: true
    when: windowShown

    Rectangle {
        anchors.fill: parent
        color: Tema.cartao
        palette.window: color
        Olho { id: olho; x: 24; y: 12 }
        Item { id: area; x: 20; y: 80; width: 1360; height: 750 }
    }
    Component { id: cheques; SecaoCheques { anchors.fill: parent } }
    Dialogo { id: pergunta }
    property var estado: ({usuario:{id:"operador"}})
    property var janelinhasAbertas: []
    function registrarJanelinha(p, aberta) {
        janelinhasAbertas = janelinhasAbertas.filter(j => j !== p).concat(aberta ? [p] : [])
    }
    function podeGerente(acao) { return acao === "financeiro" }
    function confirmar(titulo, mensagem, botao, acao) {
        pergunta.perguntar(titulo, mensagem, botao, acao)
    }
    Component { id: telefone; Campo { width: 350; sensivel: true; rotulo: "Telefone"; texto: "(00) 00000-0000" } }
    Component {
        id: conta
        LinhaContaPagar {
            item: ({id: "conta-teste", fornecedor: "OficinaFicticia", descricao: "Material de teste",
                    documento: "DOC-98164", categoria: "Materiais", vencimento: "10/04/2031",
                    situacao: "aberta", parcela: "1/2", diasAtraso: 0,
                    valor: "96,58", pago: "9,15", saldo: "87,43"})
        }
    }

    function init() {
        verify(ServicosDaTela.registrar(teste))
        Tema.largura = 1400
        Tema.altura = 860
        Tema.oculto = true
        Tema.gruposLiberados = null
        Api.chamados = []
        if ("grupoDeValores" in Tema)
            Tema.grupoDeValores = "financeiro"
        // Também executar na árvore antiga para observar os dados em claro.
        if ("gruposProtegidos" in Tema)
            Tema.gruposProtegidos = ["financeiro"]
        Api.respostas = {
            permissao: {ok:true, dados:{pode:true}},
            pagar_painel: {ok:true, dados:{parcelas:[]}},
            contas_loja: {ok: true, dados: []},
            cheques_painel: {ok: true, dados: {
                quantosEmCarteira: 2, emCarteira: "131,25", devolvidos: "18,23",
                bonsAteHoje: "59,41", proximos30Dias: "71,84",
                cheques: [
                    {id: "ch-a", numero: "834620", situacao: "carteira", cliente: "ClienteTeste", clienteId:"cliente",
                     emitente: "AssinanteTeste", banco: "Banco de teste", bomPara: "03/04/2031",
                     valor: "59,41", podeDepositar: true, atrasado: false},
                    {id: "ch-b", numero: "478193", situacao: "carteira", cliente: "", clienteId:"",
                     emitente: "OutraAssinatura", banco: "Banco de teste", bomPara: "04/04/2031",
                     valor: "71,84", diasPara: 1, podeDepositar: false, atrasado: false}
                ]
            }}
        }
    }
    function cleanup() {
        for (const j of janelinhasAbertas)
            j.close()
        ServicosDaTela.desregistrar(teste)
    }

    // Ler o texto desenhado e as dicas das colunas, separadamente dos dados
    // originais da conta. Uma máscara só no leitor de tela não basta.
    function textos(item, dicas) {
        if (!item.visible || item.opacity === 0)
            return ""
        const partes = []
        if (dicas) {
            if (typeof item.dica === "string")
                partes.push(item.dica)
        } else if (typeof item.text === "string" && item.contentWidth !== undefined
                   && item.width > 0 && item.height > 0) {
            partes.push(item.text)
        }
        for (const filho of item.children)
            partes.push(textos(filho, dicas))
        return partes.filter(Boolean).join(" ")
    }

    function conferirLinha(linha, leitor, nome, privados, mostrar) {
        const tela = textos(linha)
        const dicas = textos(linha, true)
        for (const [onde, texto] of [["tela", tela], ["acessibilidade", leitor.Accessible.name]]) {
            verify(texto.includes(nome), "T121_NOME " + nome + " em " + onde)
            for (const dado of privados)
                compare(texto.includes(dado), mostrar, "T121_FIN " + dado + " em " + onde)
        }
        if (!mostrar) {
            for (const dado of privados)
                verify(!dicas.includes(dado), "T121_DICA " + dado)
        }
    }

    function ciclo(conferir) {
        assentar(area, 20)
        conferir(false)
        mouseClick(olho)
        compare(Tema.oculto, false)
        compare(Tema.sigilo("ABCD"), "ABCD")
        conferir(false)
        Tema.revelarOlho(Tema.geracaoOlho)
        assentar(area, 20)
        conferir(true)
        Tema.cobrirProtegidos()
        compare(Tema.oculto, false, "vencer não fecha o olho para os comuns")
        compare(Tema.sigilo("ABCD"), "ABCD")
        conferir(false)
        mouseClick(olho)
        compare(Tema.oculto, true)
        conferir(false)
    }

    function test_conta_data() {
        return [{tag: "larga", largura: 1360}, {tag: "compacta", largura: 620}]
    }

    function test_conta(d) {
        Tema.largura = d.largura + 40
        const linha = createTemporaryObject(conta, area, {width: d.largura})
        verify(!!linha)
        compare(linha.compacta, d.tag === "compacta")
        const leitor = findChild(linha, "alvoDaLinha")
        verify(!!leitor)
        ciclo(mostrar => conferirLinha(linha, leitor, "OficinaFicticia", ["DOC-98164", "87,43", "96,58"], mostrar))
    }

    function test_cheques_e_totais() {
        const secao = createTemporaryObject(cheques, area)
        verify(!!secao)
        const lista = findChild(secao, "listaDeCheques")
        verify(!!lista)
        tryVerify(() => lista.count === 2 && !!lista.itemAtIndex(0) && !!lista.itemAtIndex(1))
        ciclo(mostrar => {
            compare(lista.count, 2, "a consulta continua autorizada")
            const primeira = lista.itemAtIndex(0)
            const segunda = lista.itemAtIndex(1)
            verify(!!primeira && !!segunda)
            conferirLinha(primeira, primeira, "AssinanteTeste", ["59,41", "834620"], mostrar)
            conferirLinha(segunda, segunda, "OutraAssinatura", ["71,84", "478193"], mostrar)
            const painel = textos(secao)
            for (const total of ["131,25", "18,23"])
                compare(painel.includes(total), mostrar, "T121_TOTAL " + total)
        })
    }

    function procurar(item, condicao) {
        if (condicao(item)) return item
        for (const filho of item.children) {
            const achou = procurar(filho, condicao)
            if (achou) return achou
        }
        return null
    }
    function test_filtro_do_numero_data() {
        return [{tag:"fechar"}, {tag:"vencer"}, {tag:"revogar"}]
    }
    function test_filtro_do_numero(d) {
        // Este simulador só confere o pedido da tela. O filtro real é testado no núcleo.
        const painel = Api.respostas.cheques_painel.dados
        const ch = painel.cheques[0]
        Api.respostas.cheques_painel = p => {
            const linhas = painel.cheques.filter(c => !p.texto || c.emitente.includes(p.texto)
                                                    || (!p.cobrirNumero && c.numero.includes(p.texto)))
            return {ok:true, dados:Object.assign({}, painel, {cheques:linhas})}
        }
        const secao = createTemporaryObject(cheques, area)
        const lista = findChild(secao, "listaDeCheques")
        const busca = procurar(secao, i => i.busca === true && i.entrada)
        const emDia = procurar(secao, i => i.comando === "cheques_painel" && typeof i.conferir === "function")
        verify(!!lista && !!busca && !!emDia)
        const ultimo = () => Api.chamados.filter(c => c.cmd === "cheques_painel").pop()?.dados
        compare(ultimo().cobrirNumero, true, "abriu a lista sem cobrir o número")
        busca.texto = ch.numero
        busca.editado()
        tryVerify(() => ultimo().texto === ch.numero && lista.count === 0)
        Tema.trocarOlho()
        compare(Tema.oculto, false)
        compare(lista.count, 0)
        Tema.gruposLiberados = ["financeiro"]
        Tema.revelarOlho(Tema.geracaoOlho)
        tryVerify(() => ultimo().cobrirNumero === false && lista.count === 1)
        compare(ultimo().semRenovar, true)
        if (d.tag === "fechar")
            Tema.trocarOlho()
        else if (d.tag === "vencer")
            Tema.cobrirProtegidos()
        else
            Tema.gruposLiberados = []
        compare(Tema.oculto, d.tag === "fechar")
        compare(Tema.ocultarGrupo("financeiro"), true)
        compare(lista.count, 0, "a busca ainda confirma um número coberto")
        compare(busca.texto, ch.numero)
        compare(ultimo().cobrirNumero, true)
        compare(ultimo().semRenovar, true)
        Api.chamados = []
        emDia.conferir()
        compare(ultimo()?.cobrirNumero, true, "a conferência automática consultou o número")
        busca.texto = ch.emitente
        busca.editado()
        tryVerify(() => lista.count === 1 && !!lista.itemAtIndex(0))
        assentar(area, 20)
        const linha = lista.itemAtIndex(0)
        conferirLinha(linha, linha, ch.emitente, [ch.numero, ch.valor], false)
    }

    function test_numero_na_pergunta_data() {
        return ["depositarCheque", "devolverCheque", "pagarFornecedorComCheque", "conferirCheque",
                "repassar", "desfazer_devolvido", "desfazer_repassado"].map(tag => ({tag}))
    }
    function test_numero_na_pergunta(d) {
        const painel = Api.respostas.cheques_painel
        const ch = painel.dados.cheques[0]
        const usos = d.tag === "conferirCheque" ? ["a","b"].map(id => ({
            id, tipo:"deposito", destino:"Conta " + id, afetadas:[]
        })) : []
        Api.respostas.cheques_painel = p => p.conferirId
            ? {ok:true, dados:{usos, versao:"1"}} : painel
        Tema.trocarOlho()
        Tema.revelarOlho(Tema.geracaoOlho)
        const secao = createTemporaryObject(cheques, area)
        if (d.tag === "repassar")
            secao.repassar(ch)
        else if (d.tag.startsWith("desfazer_"))
            secao.desfazer(Object.assign({}, ch, {situacao:d.tag.slice(9), conta:""}))
        else {
            const alvo = secao.paineisProtegidos.find(j => j?.objectName === d.tag)
            verify(!!alvo)
            if (d.tag === "conferirCheque")
                alvo.verificar(ch)
            else
                alvo.abrirCom(ch)
        }
        tryVerify(() => janelinhasAbertas.length === 1)
        const j = janelinhasAbertas[0]
        assentar(j.contentItem, 20)
        const mostrado = () => j.titulo + " " + textos(j.contentItem)
        verify(mostrado().includes(ch.numero), "o cheque revelado precisa ser identificado")
        Tema.cobrirProtegidos()
        compare(Tema.oculto, false)
        verify(j.opened)
        verify(!mostrado().includes(ch.numero), "o número ficou exposto na pergunta após vencer")
        verify(!mostrado().includes(ch.valor))
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(mostrado().includes(ch.numero))
        keyClick(Qt.Key_F12)
        tryCompare(Tema, "oculto", true)
        verify(j.opened && !mostrado().includes(ch.numero))
        verify(!Api.chamados.some(c => c.cmd.startsWith("cheque_")))
        j.close()
        tryVerify(() => !j.visible)
    }

    function test_telefone_financeiro() {
        const campo = createTemporaryObject(telefone, area)
        verify(!!campo)
        if ("grupoPrivado" in campo)
            campo.grupoPrivado = "financeiro"
        olho.forceActiveFocus()
        ciclo(mostrar => {
            compare(campo.texto, "(00) 00000-0000")
            compare(campo.entrada.displayText.includes("0"), mostrar, "T121_TELEFONE")
            if (mostrar)
                compare(campo.entrada.displayText, campo.texto)
        })
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(bancada.rodar(raiz, CENA, casos=sys.argv[2:]))
