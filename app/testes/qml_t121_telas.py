#!/usr/bin/env python3
"""016 T121. O dado comum e os grupos da loja nos componentes reais do computador."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "bancada024"))
import bancada

API = bancada.API.replace("QtObject {", """QtObject {
    property int impressoes: 0
    function imprimir(tipo, id, depois) { impressoes++ }
""", 1)

CENA = r"""
import QtQuick
import QtTest
import rustinho

TestCase {
    name: "TelasT121"
    width: 1280
    height: 650
    visible: true
    when: windowShown

    LinhaPreco { id: precos; width: 490; nome: "Revenda"; verLucro: true; custo: "60,00" }
    LinhaPessoa { id: pessoa; width: 1170; y: 190
        item: ({nome:"Ficha fictícia", codigo:"AB", telefone:"(00) 0000-0000", documento:"000.000.000-00"}) }
    LinhaRanking { id: linha; width: 1150; y: 330; item: ({nome:"Teste", valor:"239,47", detalhe:"Total R$ 239,47"}) }
    Component { id: demonstrativo; SecaoDre { width: 1120; height: 640 } }
    Component { id: gaveta; CaixaResumo { width: 680; dados: ({movimentos:[
        {tipo:"sangria", motivo:"Comissão de Teste", usuario:"Teste", valor:"54,59", quando:"2027-01-01", comissao:true},
        {tipo:"sangria", motivo:"Troco", usuario:"Teste", valor:"8,90", quando:"2027-01-01", comissao:false}
    ]}) } }
    SignalSpy { id: pedidos; target: Tema; signalName: "pedirRevelacao" }

    function init() {
        Tema.oculto = true
        Tema.gruposProtegidos = ["custos_ficha","resultados"]
        Tema.gruposLiberados = null
        Tema.gruposDaTela = null
        Tema.grupoDeValores = ""
    }
    function test_pessoa_comuns() {
        for (const campo of [pessoa.item.telefone,pessoa.item.documento])
            verify(!pessoa.nomeDaLinha.includes(campo), "T121_CONTATO_ACESSIVEL")
        Tema.trocarOlho()
        verify(pessoa.nomeDaLinha.includes(pessoa.item.telefone) && pessoa.nomeDaLinha.includes(pessoa.item.documento))
        Tema.cobrirProtegidos()
        verify(pessoa.nomeDaLinha.includes(pessoa.item.telefone))
    }
    Component {
        id: resumoCaixa
        LinhaPreco {
            width: 480
            nome: "Revenda"
            precoInicial: "14,75"
            verLucro: false
            lugarDoPreco: Item { width: 320; height: 80 }
        }
    }
    function test_preco_sem_acesso_ao_custo() {
        const ficha = createTemporaryObject(resumoCaixa, this)
        verify(!!ficha && ficha.resumo)
        Tema.gruposDaTela = []
        Tema.gruposLiberados = []
        compare(ficha.campoPreco.rotulo, "")
        Tema.trocarOlho()
        compare(ficha.campoPreco.rotulo, "Revenda", "T121_ROTULO_PUBLICO")
        verify(!ficha.campoLucro.visible)
        compare(ficha.campoPreco.texto, "14,75")
        Tema.trocarOlho()
        compare(ficha.campoPreco.rotulo, "")
        compare(ficha.campoPreco.texto, "14,75")
    }
    function test_peca_margem() {
        Tema.trocarOlho()
        verify(!precos.campoLucro.visible, "T121_MARGEM_SEM_SENHA")
        verify(precos.campoPreco.visible)
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(precos.campoLucro.visible)
        Tema.cobrirProtegidos()
        verify(!precos.campoLucro.visible && precos.campoPreco.visible)
    }
    function test_descricao_da_nota() {
        Tema.grupoDeValores = "financeiro"
        Tema.gruposProtegidos = ["financeiro"]
        const texto = "NF 73413 · Peças de teste"
        Tema.trocarOlho()
        const coberto = Tema.sigiloTexto(texto)
        verify(!coberto.includes("73413") && coberto.includes("Peças de teste"), "T121_DOCUMENTO_NA_DESCRICAO")
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(Tema.sigiloTexto(texto), texto)
        Tema.cobrirProtegidos()
        compare(Tema.sigiloTexto(texto), coberto)
    }
    function test_despesa_no_resultado() {
        Tema.grupoDeValores = "resultados"
        const dre = createTemporaryObject(demonstrativo, this)
        verify(!!dre)
        const linha = "Despesa de teste R$ 987,65"
        Tema.trocarOlho()
        verify(!dre.sigilo(linha).includes("987,65"), "T121_DESPESA_COBERTA")
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(dre.sigilo(linha), linha)
        Tema.cobrirProtegidos()
        verify(!dre.sigilo(linha).includes("987,65"))
    }
    function test_imprimir_requer_revelacao() {
        const dre = createTemporaryObject(demonstrativo, this)
        pedidos.clear()
        Api.impressoes = 0
        Tema.grupoDeValores = "resultados"
        dre.imprimir()
        compare(Api.impressoes, 0, "T121_SAIDA_ANTES_DA_SENHA")
        compare(pedidos.count, 1)
        const entregar = pedidos.signalArguments[0][0]
        verify(typeof entregar === "function")
        Tema.trocarOlho()
        Tema.trocarOlho()
        Tema.revelarOlho(Tema.geracaoOlho)
        entregar()
        compare(Api.impressoes, 0, "uma solicitação antiga não volta a valer")
        dre.imprimir()
        compare(Api.impressoes, 1)
        Tema.cobrirProtegidos()
        dre.imprimir()
        compare(Api.impressoes, 1)
        Tema.revelarOlho(Tema.geracaoOlho)
        pedidos.signalArguments[pedidos.count - 1][0]()
        compare(Api.impressoes, 2)
    }
    function test_gaveta() {
        Tema.gruposProtegidos = ["comissao"]
        const resumo = createTemporaryObject(gaveta, this)
        function ler(i) {
            return [i.nomeDaLinha || "", i.text || "", ...Array.from(i.children).map(ler)].join(" ")
        }
        Tema.trocarOlho()
        verify(ler(resumo).includes("8,90"))
        verify(!ler(resumo).includes("54,59") && !ler(resumo).includes("Comissão de Teste"), "T121_GAVETA")
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(ler(resumo).includes("54,59") && ler(resumo).includes("Comissão de Teste"))
        Tema.cobrirProtegidos()
        verify(!ler(resumo).includes("54,59"))
    }
    function test_descricao_livre_nao_muda_a_permissao() {
        Tema.gruposProtegidos = ["financeiro", "resultados", "custos_ficha"]
        Tema.trocarOlho()
        const r = {acao:"pagar.pagar", detalhes:["Comissão de teste · R$ 52,33"]}
        compare(Tema.detalhesVisiveis(r), ["•••"], "T121_CONTA_COM_DESCRICAO_LIVRE")
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(Tema.detalhesVisiveis(r), r.detalhes)
    }
    function test_auditoria() {
        Tema.gruposProtegidos = ["custos_ficha", "financeiro", "comissao"]
        const custo = {acao:"produto.editar", detalhes:["Custo: 4,50", "Nome: Peça"]}
        const financeiro = {acao:"pagar.pagar", detalhes:["Quitada em 135,60"]}
        const comissao = {acao:"comissao.fechar", detalhes:["100,33 para Teste"]}
        Tema.trocarOlho()
        for (const r of [custo, financeiro, comissao]) {
            verify(!Tema.detalhesVisiveis(r).includes(r.detalhes[0]))
        }
        verify(Tema.detalhesVisiveis(custo).includes("Nome: Peça"))
        Tema.revelarOlho(Tema.geracaoOlho)
        compare(Tema.detalhesVisiveis(custo), custo.detalhes)
        Tema.cobrirProtegidos()
        verify(!Tema.detalhesVisiveis(financeiro).join(" ").includes("135,60"))
    }
    function test_ranking_muda_de_contexto() {
        Tema.grupoDeValores = "resultados"
        Tema.gruposDaTela = ["resultados"]
        Tema.gruposLiberados = []
        Tema.trocarOlho()
        verify(!linha.nomeDaLinha.includes("239,47"))
        Tema.revelarOlho(Tema.geracaoOlho)
        verify(!linha.nomeDaLinha.includes("239,47"), "sem acesso não basta a senha")
        Tema.gruposLiberados = ["resultados"]
        verify(linha.nomeDaLinha.includes("239,47"))
        Tema.cobrirProtegidos()
        verify(!linha.nomeDaLinha.includes("239,47"))
        Tema.gruposProtegidos = []
        verify(linha.nomeDaLinha.includes("239,47"))
    }
}
"""

if __name__ == "__main__":
    raise SystemExit(bancada.rodar(Path(sys.argv[1]), CENA, api=API, casos=sys.argv[2:]))
