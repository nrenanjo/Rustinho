#!/usr/bin/env python3
"""016 T120 B. Blocos de Oficina e Compras e o caminho de “Ver todos”.

O núcleo testa o reconhecimento dos termos. Aqui o Qt recebe dados fictícios
e precisa levar a consulta intacta até a lista, com a situação correspondente.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import qml_t120_destinos as destinos  # noqa: E402


# Reutilizar a pilha de telas e as respostas controladas da etapa A.
BASE, MARCO, _ = destinos.CENA.partition("    function test_rotas_data()")
assert MARCO
CENA = BASE.replace('name: "DestinosT120"', 'name: "CamposT120"') + r"""
    function casos() {
        return [
            {tag:"oficina", tela:"TelaOrdens", titulo:"Oficina", data:"Previsão", cmd:"os_listar",
             chave:"quais", todas:"todas", restrita:"prontas", busca:"29/02 técnico os 12"},
            {tag:"compras", tela:"TelaCompras", titulo:"Compras", data:"Emissão", cmd:"compras_listar",
             chave:"filtro", todas:"", restrita:"lancada", busca:"nf 12 peça 02/2028"}
        ]
    }
    function test_dicas_data() { return casos() }
    function test_dicas(d) {
        const t = mostrar(d.tela)
        const campo = barra(t)
        const termos = d.tag === "oficina" ? ["placa", "cliente", "carro", "os", "celular", "mecânico", "previsão"]
                                           : ["fornecedor", "nota", "chave", "peça", "emissão"]
        for (const termo of termos)
            verify(campo.dica.toLowerCase().split(/[^a-záéíóúãõâêôç]+/).includes(termo),
                   "faltou " + termo + " na dica " + campo.dica)
        Tema.largura = 680
        verify(campo.dica.toLowerCase().includes(d.data.toLowerCase()), "faltou a data na dica estreita")
    }
    function solicitar(motor, lista, termo, linha, data) {
        motor.texto = termo
        const pedido = () => Api.fila.find(p => p.dados.lista === lista && p.dados.busca === termo)
        tryVerify(() => !!pedido())
        const resposta = {total:1, itens:[linha]}
        if (data) resposta.data = data
        pedido().depois(ok(resposta))
    }
    // O motor vive até o fim do bloco. Dois temporários independentes deixavam
    // o bloco sem consulta enquanto o Qt desmontava a cena.
    Component {
        id: blocoComMotor
        BlocoDeBusca {
            width: 1200
            y: 20
            motor: BuscaUniversal { texto: ""; ativa: true }
        }
    }
    function test_ver_todos_data() { return casos() }
    function test_ver_todos(d) {
        financeiro = false
        const bloco = createTemporaryObject(blocoComMotor, teste, {modelData:d.tag})
        verify(!!bloco)
        const motor = bloco.motor
        motor.ligadas = [d.tag]
        motor.iniciar()
        const linha = {id:"teste-12", titulo:"Ficha de teste", detalhe:"29/02/2028"}
        const cabecalho = d.titulo + " · 1"
        solicitar(motor, d.tag, "29/02/2028", linha, d.data)
        tryVerify(() => !!texto(bloco, cabecalho + " · " + d.data))
        solicitar(motor, d.tag, "sem data", linha)
        tryVerify(() => texto(bloco, cabecalho)?.text === cabecalho)
        solicitar(motor, d.tag, d.busca, linha, d.data)
        tryVerify(() => !!texto(bloco, cabecalho + " · " + d.data))
        assentar(bloco, 40)
        mouseClick(findChild(bloco, "verTodos_" + d.tag))
        tryVerify(() => abertas.length === 1)
        bloco.visible = false
        motor.ativa = false
        const rota = abertas.pop()
        compare(rota.tela, d.tela)
        compare(rota.props.buscaInicial, d.busca)
        // A situação e a busca do uso anterior não podem substituir as do bloco.
        versaoAnterior = {vistas:{ordens:"prontas", compras:"lancada"},
                          textos:{"ordens/todas":"antiga", "compras/":"antiga"}}
        const registro = d.tag === "oficina"
            ? {id:linha.id, numero:12, situacao:"pronta", nomeSituacao:"Pronta", caixa:"Teste",
               cliente:"Cliente", mecanico:"Técnico", veiculo:"Carro", placa:"", defeito:"Peça", total:"0,00",
               quando:"28/02/2028", previsao:linha.detalhe, atrasada:false}
            : {id:linha.id, numero:"12", situacao:"lancada", fornecedor:"Peças", emissao:linha.detalhe,
               itens:1, pendentes:0, total:"0,00"}
        Api.respostas[d.cmd] = p => {
            const itens = p.texto === d.busca && p[d.chave] === d.todas ? [registro] : []
            return ok(d.tag === "oficina" ? {itens,contagem:{abertas:0,prontas:1,atrasadas:0}} : itens)
        }
        const t = mostrar(rota.tela, rota.props)
        compare(barra(t).texto, d.busca)
        compare(t[d.chave], d.todas)
        tryVerify(() => t.itens.length === 1 && t.itens[0].id === linha.id)
        verify(!!texto(t, linha.detalhe))
        compare(abertas.length, 0)
        semAcao()
    }
    function test_situacao_na_lista_data() { return casos() }
    function test_situacao_na_lista(d) {
        const props = {buscaInicial:d.busca}
        props[d.chave] = d.restrita
        const t = mostrar(d.tela, props)
        const campo = barra(t)
        compare(campo.texto, d.busca)
        const ultimo = () => Api.chamados.filter(c => c.cmd === d.cmd).pop()?.dados
        tryVerify(() => ultimo()?.texto === d.busca)
        compare(ultimo()[d.chave], d.restrita)
        campo.texto = "31/12/2028"
        campo.editado()
        tryVerify(() => ultimo()?.texto === "31/12/2028")
        compare(ultimo()[d.chave], d.restrita)
        semAcao()
    }
}
"""

if __name__ == "__main__":
    raiz = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parents[2]
    raise SystemExit(destinos.bancada.rodar(raiz, CENA, api=destinos.API, casos=sys.argv[2:]))
