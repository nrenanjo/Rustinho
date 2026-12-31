import QtQuick
import rustinho

// 017 (T011): as saídas dos gerentes, no programa inteiro: a janelinha das duas saídas, os recados de quem acabou de entrar
// (a saída que valeu, a que está esperando) e as permissões deixadas por outro gerente. Os recados são pílulas do abismo e
// ficam até o clique. Eles esperam a janelinha que estiver aberta; sem o abismo (no celular), são janelinhas, uma de cada vez.
Item {
    id: saidas
    property alias guardarAntes: janelaDaSaida.guardarAntes
    // Os recados que faltam mostrar a quem entrou: na troca de pessoa, o fechar() os esvazia.
    property var recados: []
    readonly property var daLoja: ServicosDaTela.estado
    readonly property var abertas: ServicosDaTela.janelinhasAbertas
    readonly property var fechando: ServicosDaTela.janelinhasFechando
    onAbertasChanged: Qt.callLater(seguir)
    onFechandoChanged: Qt.callLater(seguir)

    function pedir(tipo) {
        janelaDaSaida.abrir(tipo || "")
    }
    function fechar() {
        recados = []
        janelaDaSaida.close()
        janelaOfertas.close()
    }
    // `dados`: a resposta da entrada. O "valeu" só vem nela, e uma vez só.
    function depoisDeEntrar(dados) {
        const usuario = daLoja.usuario
        const lista = []
        for (const [titulo, texto] of [["Código de recuperação", dados?.codigoNaoValeu], ["Sua conta de gerente", dados?.contaSubstituida],
                                       ["Agora você é operador", dados?.saidaValeu]])
            if (texto)
                lista.push(() => saidas.dizer(texto, {}) || ServicosDaTela.confirmar(titulo, texto, "Entendi", () => {}))
        if (dados && dados.saidaEsperando)
            lista.push(() => saidas.dizer(dados.saidaEsperando, { botao: "Escolher agora", acao: () => saidas.pedir(""), outro: "Depois", outraAcao: () => {} })
                             || ServicosDaTela.confirmarComOutro("Sua saída está esperando", dados.saidaEsperando, "Depois", () => {},
                                                                 "Escolher agora", () => saidas.pedir("")))
        if (dados && usuario && usuario.gerente)
            lista.push(saidas.oferecerPermissoes)
        recados = lista
        Qt.callLater(saidas.seguir)
    }
    // A pílula não ocupa a vez: o próximo recado vem em seguida.
    function dizer(texto, opcoes) {
        if (!ServicosDaTela.avisosDoAbismo)
            return false
        ServicosDaTela.avisar(texto, "acao", opcoes)
        Qt.callLater(saidas.seguir)
        return true
    }
    function oferecerPermissoes() {
        const r = Api.chamar("vagas_ofertas")
        const lista = r.ok && Array.isArray(r.dados) ? r.dados.filter(o => o.quantas > 0) : []
        if (lista.length > 0)
            janelaOfertas.abrir(lista)
        else
            Qt.callLater(saidas.seguir)
    }
    function seguir() {
        if (recados.length === 0 || abertas.length > 0 || fechando.length > 0)
            return
        const mostrar = recados[0]
        recados = recados.slice(1)
        mostrar()
    }

    JanelaDaSaida {
        id: janelaDaSaida
        onIrParaUsuarios: propriedades => ServicosDaTela.abrir("TelaUsuarios", propriedades)
        // Com outra conta de gerente, o recado é comprido e pede atenção: fica até o clique. Os outros passam sozinhos.
        onSaiu: (foiDaLoja, texto, outraConta) => {
            saidas.recados = []
            const tipo = outraConta ? "acao" : "ok"
            if (foiDaLoja) {
                // A sessão já acabou no núcleo, e tudo já foi guardado antes de mandar.
                ServicosDaTela.trocarUsuario(true)
                ServicosDaTela.avisar(texto || "Pronto: você saiu da loja. Suas vendas e registros ficam guardados.", tipo)
                return
            }
            ServicosDaTela.atualizarEstado()
            ServicosDaTela.trocarPara("TelaInicio")
            ServicosDaTela.avisar(texto, tipo)
        }
    }
    JanelaOfertasDePermissoes { id: janelaOfertas }
}
