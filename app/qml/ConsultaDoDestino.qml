import QtQuick
import rustinho

// T120. A mesma leitura do bloco, agora sem o corte das cinco linhas.
// A visita perde sua resposta imediatamente ao mudar de pessoa, busca ou olho.
QtObject {
    id: leitura
    required property string lista
    required property string busca
    required property bool ativa
    readonly property string canal: "destino-" + lista + "-" + Api.novaChave()
    readonly property string pessoa: ServicosDaTela.idDaPessoa()
    readonly property string sessao: ServicosDaTela.sessaoDaBusca()
    readonly property bool oculto: Tema.oculto
    readonly property int olho: Tema.geracaoOlho
    property bool pronta: false
    property int vez: 0
    property var itens: []
    property bool recebeu: false

    function invalidar() {
        ++vez
        espera.stop()
        Api.esquecer(canal)
        recebeu = false
        itens = []
    }
    function atualizar() {
        if (!pronta)
            return
        invalidar()
        if (ativa && pessoa)
            espera.start()
    }
    function consultar() {
        if (!ativa || !pessoa)
            return
        const pedido = vez
        const dados = {lista, busca, oculto, olho, todos: true}
        Api.consultar(canal, "busca_universal", dados, r => {
            if (pedido !== vez || !ativa || !pessoa || !r.ok)
                return
            itens = r.dados.itens
            recebeu = true
        })
    }

    readonly property Timer espera: Timer { interval: 160; onTriggered: leitura.consultar() }
    onBuscaChanged: atualizar()
    onAtivaChanged: atualizar()
    onPessoaChanged: atualizar()
    onSessaoChanged: atualizar()
    onOcultoChanged: atualizar()
    onOlhoChanged: atualizar()
    Component.onCompleted: { pronta = true; atualizar() }
    Component.onDestruction: { pronta = false; Api.esquecer(canal) }
}
