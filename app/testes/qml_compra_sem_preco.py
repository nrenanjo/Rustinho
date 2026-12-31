#!/usr/bin/env python3
"""Dev3 (volta 3, B1 da revisão da volta 2): a peça sem preço de revenda na Compra.

A peça nova que vem do XML nasce com o preço do lucro sugerido (decisão do proprietário de 20/12/2026). Com a tabela sem
lucro sugerido, ou com o item sem custo, ela fica sem preço: o núcleo manda `precoAtual`, `precoNovo` e `precoSeBaixar`
vazios, e `novaSemPreco` no item que a própria Compra ainda vai cadastrar. A Compra não pode:
  S1  escrever "Revenda R$ " (ou "Revenda hoje R$ ", depois de lançada) sem valor: diz "Sem preço de revenda";
  S2  perguntar "O custo baixou. O preço de revenda: fica R$ / baixa para R$ " sem preço para ficar ou baixar. A peça
      que tem lucro e ainda não tem preço pode ganhar o dela, e a pessoa escolhe: "fica sem preço / passa a ser R$ x".
      Com "Atualizar o preço…" desligado, a compra não mexe em preço, e não pergunta;
  S3  dizer na confirmação de lançar que "os preços de revenda seguem o % de lucro de cada peça" e calar as que ficam
      sem preço: a confirmação diz quantas peças ficam sem preço de revenda.
Controles (o que já funcionava continua): a peça com preço mostra "Revenda R$ 22,00" e "era R$ 20,00"; a pergunta do
custo que baixou aparece com os dois valores; a compra só com peças de preço não fala em "sem preço".

Teste de QML (qmltestrunner, sem janela) com a LinhaItemCompra e a TelaCompra de verdade; só o núcleo (`Sistema`) e a
janela são simulados. Nenhum texto visível pode ter "R$" sem um número logo depois.

    python3 app/testes/qml_compra_sem_preco.py [raiz do projeto]
"""

import os
from pathlib import Path
import re
import shutil
import subprocess as sp
import sys
import tempfile

RAIZ = Path(sys.argv[1] if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]).resolve()
APP = RAIZ / "app"

SISTEMA = """pragma Singleton
import QtQuick
QtObject {
    signal guardou(string erro, string pasta)
    signal aberto(string erro)
    property var respostas: ({})
    function anotar_desenho(api) {}
    function abrir_em_segundo_plano() {}
    function fazendo() { return "" }
    function chamar(c, j) {
        const r = respostas[c]
        return JSON.stringify(r !== undefined ? r : {ok: false, erro: "Simulado.", campo: ""})
    }
    function chamar_demorado(c, j) { return 0 }
}
"""

TESTE = r"""import QtQuick
import QtQuick.Controls.Basic
import QtTest
import rustinho

Item {
    id: raiz
    width: 1100
    height: 900

    function peca(extra) {
        const p = {id: "p", codigo: "000123", nome: "FILTRO DE OLEO", marca: "", unidade: "UN", estoque: "0",
                   custoAtual: "", precoAtual: "", precoNovo: "", custoSubiu: false, variacaoCusto: "",
                   custoBaixou: false, baixarPreco: false, precoSeBaixar: ""}
        for (const k in extra)
            p[k] = extra[k]
        return p
    }
    function item(ordem, acao, achadoPor, p) {
        return {id: "i" + ordem, ordem: ordem, acao: acao, achadoPor: achadoPor, codigoFornecedor: "X" + ordem, gtin: "",
                descricao: "FILTRO DE OLEO " + ordem, ncm: "84212300", cest: "", unidade: "UN", quantidade: "2",
                quantidadePecas: "2", fator: "1", valorUnitario: "50,00", valorProdutos: "100,00",
                custoUnitario: "56,05", monofasico: false, motivoPendencia: "", peca: p}
    }
    // A peça nova criada pela importação do XML, numa loja sem lucro sugerido.
    readonly property var novaSemPreco: item(1, "nova", "importacao", peca({}))
    readonly property var comPreco: item(2, "ligar", "", peca({id: "q", custoAtual: "50,00", precoAtual: "20,00",
                                                                 precoNovo: "22,00", custoSubiu: true, variacaoCusto: "+12,1"}))
    // A mesma peça sem preço numa compra seguinte, com o custo menor.
    readonly property var baixouSemPreco: item(3, "ligar", "", peca({id: "r", custoAtual: "60,00", custoBaixou: true,
                                                                       variacaoCusto: "-6,6"}))
    readonly property var baixouComPreco: item(4, "ligar", "", peca({id: "s", custoAtual: "60,00", precoAtual: "30,00",
                                                                       precoNovo: "30,00", custoBaixou: true,
                                                                       precoSeBaixar: "28,00", variacaoCusto: "-6,6"}))
    // Só o preço de agora vazio: tem o lucro, e o preço dele com o custo novo.
    readonly property var baixouSoComLucro: item(7, "ligar", "", peca({id: "u", custoAtual: "60,00", custoBaixou: true,
                                                                         precoSeBaixar: "28,00", variacaoCusto: "-6,6"}))
    // Só o preço para baixar vazio: não há o que oferecer.
    readonly property var baixouSemOferta: item(8, "ligar", "", peca({id: "v", custoAtual: "60,00", precoAtual: "30,00",
                                                                        precoNovo: "30,00", custoBaixou: true, variacaoCusto: "-6,6"}))
    readonly property var aCadastrar: item(5, "nova", "", null)
    readonly property var aCadastrarSemPreco: Object.assign({}, item(9, "nova", "", null), {novaSemPreco: true})
    // Tabela com lucro e ainda sem preço: o preço sai do custo novo, e não há "era R$" para mostrar.
    readonly property var primeiroPreco: item(6, "ligar", "", peca({id: "t", custoAtual: "50,00", precoNovo: "112,10"}))

    Component { id: linhaC; LinhaItemCompra { width: 1000 } }

    function textos(it, out) {
        if (!it || !it.visible)
            return out
        if (typeof it.text === "string" && it.text !== "")
            out.push(it.text)
        for (let i = 0; i < it.children.length; ++i)
            textos(it.children[i], out)
        return out
    }

    // A janela da tela da Compra (TelaCompra lê `ApplicationWindow.window`).
    property var janelaCompra: null
    Component {
        id: janelaC
        ApplicationWindow {
            width: 1100
            height: 800
            visible: true
            property var avisos: []
            property string pergunta: ""
            property string resumo: ""
            property var tela: null
            function avisar(t, k) { avisos.push(t) }
            function confirmar(titulo, texto, botao, depois) { pergunta = titulo; resumo = texto }
            function chamarGerente(c, d, depois, chave) {}
            function voltar() {}
            function abrir() {}
            function rolarSuave(l, y) {}
            function rolarAteIndice(l, i, modo) {}
            function oferecerReferencia(r, x) { return false }
            function ehReferenciaInconsistente(r) { return false }
        }
    }
    Component { id: telaC; TelaCompra {} }

    TestCase {
        name: "compraSemPreco"
        when: windowShown

        function achar(it, teste) {
            if (!it || !it.visible)
                return null
            if (teste(it))
                return it
            for (let i = 0; i < it.children.length; ++i) {
                const r = achar(it.children[i], teste)
                if (r)
                    return r
            }
            return null
        }
        function linha(dados, editavel) {
            const l = createTemporaryObject(linhaC, raiz, {item: dados, editavel: editavel})
            verify(!!l, "a LinhaItemCompra não carregou")
            waitForRendering(l)
            return textos(l, [])
        }
        function tem(lista, trecho) {
            return lista.some(t => t.indexOf(trecho) >= 0)
        }
        // Todo "R$" visível vem com um número (ou com o valor escondido pelo olho, "•••") logo depois.
        function semValorVazio(lista, onde) {
            for (const t of lista)
                verify(!/R\$(?!\s*(-?\d|•))/.test(t), onde + ": \"R$\" sem valor em " + JSON.stringify(t))
        }
        function init() { Tema.oculto = false }
        function cleanup() {
            ServicosDaTela.desregistrar(janelaAberta)
            janelaAberta = null
        }
        function cleanupTestCase() { Tema.oculto = true }

        function test_s1_peca_nova_do_xml_sem_preco() {
            for (const oculto of [false, true]) {
                Tema.oculto = oculto
                for (const editavel of [true, false]) {
                    const t = linha(novaSemPreco, editavel)
                    const onde = (editavel ? "rascunho" : "lançada") + (oculto ? ", olho fechado" : "")
                    semValorVazio(t, onde)
                    verify(tem(t, "Sem preço de revenda"), onde + ": falta \"Sem preço de revenda\" em " + JSON.stringify(t))
                    verify(!tem(t, "Revenda R$") && !tem(t, "Revenda hoje R$") && !tem(t, "era R$"), onde + ": " + JSON.stringify(t))
                    verify(oculto || tem(t, "Custo R$ 56,05 cada"), onde + ": o custo da nota continua à vista: " + JSON.stringify(t))
                }
            }
        }

        function test_s1_controle_peca_com_preco() {
            let t = linha(comPreco, true)
            semValorVazio(t, "com preço")
            verify(tem(t, "Revenda R$ 22,00") && tem(t, "era R$ 20,00"), JSON.stringify(t))
            verify(!tem(t, "Sem preço"), JSON.stringify(t))
            t = linha(comPreco, false)
            verify(tem(t, "Revenda hoje R$ 20,00"), JSON.stringify(t))
            t = linha(primeiroPreco, true)
            semValorVazio(t, "primeiro preço")
            verify(tem(t, "Revenda R$ 112,10") && !tem(t, "era R$"), JSON.stringify(t))
        }

        function test_s2_custo_baixou_sem_preco_nao_pergunta() {
            const t = linha(baixouSemPreco, true)
            semValorVazio(t, "custo menor sem preço")
            verify(!tem(t, "O custo baixou"), "pergunta sem preço para ficar ou baixar: " + JSON.stringify(t))
            verify(tem(t, "Sem preço de revenda"), JSON.stringify(t))
            verify(tem(t, "antes R$ 60,00"), "o custo de antes continua à vista: " + JSON.stringify(t))
        }

        function test_s2_controle_custo_baixou_com_preco() {
            const t = linha(baixouComPreco, true)
            semValorVazio(t, "custo menor com preço")
            verify(tem(t, "O custo baixou. O preço de revenda:"), JSON.stringify(t))
            verify(tem(t, "fica R$ 30,00") && tem(t, "baixa para R$ 28,00"), JSON.stringify(t))
        }

        // Um só dos dois vazio.
        function test_s2_custo_baixou_so_com_o_lucro_oferece_o_preco() {
            const l = createTemporaryObject(linhaC, raiz, {item: baixouSoComLucro, editavel: true})
            waitForRendering(l)
            const t = textos(l, [])
            semValorVazio(t, "só com o lucro")
            verify(tem(t, "O custo baixou. O preço de revenda:") && tem(t, "fica sem preço") && tem(t, "passa a ser R$ 28,00"),
                   JSON.stringify(t))
            verify(!tem(t, "fica R$") && !tem(t, "baixa para") && tem(t, "Sem preço de revenda"), JSON.stringify(t))
            const pedidos = []
            l.baixarPrecoMudou.connect(b => pedidos.push(b))
            const escolha = achar(l, x => x.objectName === "revendaDaCompra")
            compare(escolha.modelo.map(m => m.id === escolha.atual), [true, false])
            mouseClick(achar(escolha, x => x.text === "passa a ser R$ 28,00"))
            compare(pedidos, [true], "a escolha chega à compra")
        }

        function test_s2_custo_baixou_sem_preco_para_baixar_nao_pergunta() {
            const t = linha(baixouSemOferta, true)
            semValorVazio(t, "sem oferta")
            verify(!tem(t, "O custo baixou") && !tem(t, "baixa para") && tem(t, "Revenda R$ 30,00"), JSON.stringify(t))
        }

        // "Atualizar o preço…" desligado: a compra não mexe em preço, e a escolha não valeria nada. Ligou, a pergunta
        // aparece.
        function test_s2_sem_atualizar_os_precos_nao_pergunta() {
            for (const [item, oferta] of [[baixouComPreco, "baixa para R$ 28,00"], [baixouSoComLucro, "passa a ser R$ 28,00"]]) {
                const tela = abrirCompra([item], false)
                tela.abrirItem(0)
                const escrito = () => JSON.stringify(textos(tela, []))
                tryVerify(() => escrito().indexOf(item.descricao) >= 0, 3000, escrito())
                verify(escrito().indexOf("O custo baixou") < 0 && escrito().indexOf(oferta) < 0, escrito())
                respostaDaCompra([item], true)
                tela.mudarParte("nota")
                const marca = achar(tela, x => x.text === "Atualizar o preço de revenda pelo % de lucro de cada peça" && x.checked !== undefined)
                marca.toggle()
                marca.toggled()
                tela.mudarParte("itens")
                tryVerify(() => escrito().indexOf(oferta) >= 0, 3000, escrito())
                tela.destroy()
            }
        }

        // O item que a Compra ainda vai cadastrar diz de onde sai o preço.
        function test_s1_cadastrar_nova_diz_como_fica_o_preco() {
            let t = linha(aCadastrar, true)
            verify(tem(t, "e o preço pelo lucro sugerido."), JSON.stringify(t))
            t = linha(aCadastrarSemPreco, true)
            verify(tem(t, "e o preço digitado na hora da venda.") && !tem(t, "lucro"), JSON.stringify(t))
        }

        function respostaDaCompra(itens, atualizarPrecos) {
            Sistema.respostas = {compra_abrir: {ok: true, dados: {
                id: "n", situacao: "rascunho", numero: "77", fornecedor: "ABC", fornecedorDocumento: "",
                fornecedorCidade: "", natureza: "", totalProdutos: "100,00", frete: "", ipi: "", icmsSt: "",
                desconto: "", total: "100,00", itens: itens, duplicatas: [], freteExtra: "", observacoes: "",
                atualizarPrecos: atualizarPrecos, gerarPagar: false, assinaturaTexto: "", autorizacaoTexto: "",
                avisoDestinatario: "", chave: "", pendentes: 0, ignorados: 0, podeLancar: true, motivoBloqueio: ""}}}
        }
        property var janelaAberta: null
        function abrirCompra(itens, atualizarPrecos) {
            respostaDaCompra(itens, atualizarPrecos)
            const j = createTemporaryObject(janelaC, raiz)
            verify(!!j, "a janela não abriu")
            // A tela pede os avisos e as perguntas pelo ServicosDaTela (T101), e a janela é quem os atende.
            ServicosDaTela.desregistrar(janelaAberta)
            verify(ServicosDaTela.registrar(j), "outra janela ficou atendendo a tela")
            janelaAberta = j
            const tela = createTemporaryObject(telaC, j.contentItem, {compraId: "n"})
            verify(!!tela, "a TelaCompra não carregou")
            tryVerify(() => !!tela.compra && tela.rascunho, 3000, "a compra não abriu")
            return tela
        }
        function lancar(itens) {
            const tela = abrirCompra(itens, true)
            const j = janelaAberta
            tela.lancar()
            compare(j.pergunta, "Lançar a NF 77?", "a confirmação não apareceu: " + JSON.stringify(j.avisos))
            return j.resumo
        }

        function test_s3_confirmacao_conta_as_pecas_sem_preco() {
            let r = lancar([novaSemPreco, comPreco, baixouSemPreco, baixouComPreco])
            verify(r.indexOf("2 peças ficam sem preço de revenda") >= 0, r)
            verify(r.indexOf("os preços de revenda seguem o % de lucro de cada peça") >= 0, r)
            r = lancar([novaSemPreco])
            verify(r.indexOf("1 peça fica sem preço de revenda") >= 0, r)
            // Só com a peça sem preço, nenhum preço segue o % de lucro.
            verify(r.indexOf("seguem o % de lucro") < 0, r)
            // A que a Compra vai cadastrar conta do mesmo jeito.
            r = lancar([aCadastrarSemPreco])
            verify(r.indexOf("1 peça nova será cadastrada") >= 0 && r.indexOf("1 peça fica sem preço de revenda") >= 0
                   && r.indexOf("seguem o % de lucro") < 0, r)
            r = lancar([novaSemPreco, aCadastrar, aCadastrarSemPreco])
            verify(r.indexOf("2 peças ficam sem preço de revenda") >= 0 && r.indexOf("seguem o % de lucro") >= 0, r)
        }

        function test_s3_controle_compra_so_com_preco() {
            let r = lancar([comPreco, baixouComPreco])
            verify(r.indexOf("sem preço") < 0, r)
            verify(r.indexOf("os preços de revenda seguem o % de lucro de cada peça") >= 0, r)
            // A peça cadastrada pela própria Compra ("Cadastrar nova") nasce com o lucro sugerido.
            r = lancar([aCadastrar])
            verify(r.indexOf("1 peça nova será cadastrada") >= 0 && r.indexOf("sem preço") < 0, r)
            verify(r.indexOf("os preços de revenda seguem o % de lucro de cada peça") >= 0, r)
        }
    }
}
"""

CASOS = len(re.findall(r"\bfunction test_\w+\(", TESTE))


def main():
    runner = os.environ.get("RUSTINHO_QMLTESTRUNNER", "qmltestrunner")
    with tempfile.TemporaryDirectory() as tmp:
        pasta = Path(tmp)
        mod = pasta / "rustinho"
        mod.mkdir()
        linhas = ["module rustinho", "singleton Sistema 1.0 Sistema.qml"]
        (mod / "Sistema.qml").write_text(SISTEMA)
        for sub in ("base", "qml"):
            for f in sorted((APP / sub).glob("*.qml")):
                if f.name == "Tema.qml":
                    (mod / f.name).write_text(f.read_text().replace("qrc:/qt/qml/rustinho/", APP.resolve().as_uri() + "/"))
                else:
                    shutil.copyfile(f, mod / f.name)
                singleton = "singleton " if f.read_text().startswith("pragma Singleton") else ""
                linhas.append(f"{singleton}{f.stem} 1.0 {f.name}")
        (mod / "qmldir").write_text("\n".join(linhas) + "\n")
        q = pasta / "tst_compra_sem_preco.qml"
        q.write_text(TESTE)
        r = sp.run([runner, "-import", tmp, "-input", str(q)], stdout=sp.PIPE, stderr=sp.STDOUT, text=True, errors="replace", timeout=600,
                   env=dict(os.environ, QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software"))
        print(r.stdout, flush=True)
        if r.returncode:
            sys.exit(1)
        if f"Totals: {CASOS + 2} passed, 0 failed, 0 skipped," not in r.stdout:
            sys.exit(f"COMPRA_SEM_PRECO: a contagem não é {CASOS + 2} aprovados")
        if re.search(r"TypeError|ReferenceError|Binding loop|is not a type", r.stdout):
            sys.exit("COMPRA_SEM_PRECO: erro de QML na saída")
        print("COMPRA_SEM_PRECO_OK", CASOS)


main()
