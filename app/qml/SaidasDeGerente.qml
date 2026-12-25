import QtQuick
import rustinho

// 017 (T011): as saídas dos gerentes, no programa inteiro: a janelinha das duas saídas, os recados de quem acabou de entrar
// (a saída que valeu, a que está esperando) e as permissões deixadas por outro gerente. Um recado de cada vez, quando não há
// outra janelinha aberta.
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
        if (dados && dados.saidaValeu)
            lista.push(() => ServicosDaTela.confirmar("Agora você é operador", dados.saidaValeu, "Entendi", () => {}))
        if (dados && dados.saidaEsperando)
            lista.push(() => ServicosDaTela.confirmarComOutro("Sua saída está esperando", dados.saidaEsperando, "Depois", () => {},
                                                             "Escolher agora", () => saidas.pedir("")))
        if (dados && usuario && usuario.gerente)
            lista.push(saidas.oferecerPermissoes)
        recados = lista
        Qt.callLater(saidas.seguir)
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
        onSaiu: (foiDaLoja, texto) => {
            saidas.recados = []
            if (foiDaLoja) {
                // A sessão já acabou no núcleo, e tudo já foi guardado antes de mandar.
                ServicosDaTela.trocarUsuario(true)
                ServicosDaTela.avisar(texto || "Pronto: você saiu da loja. Suas vendas e registros ficam guardados.", texto ? "info" : "ok")
                return
            }
            ServicosDaTela.atualizarEstado()
            ServicosDaTela.trocarPara("TelaInicio")
            ServicosDaTela.avisar(texto, "ok")
        }
    }
    JanelaOfertasDePermissoes { id: janelaOfertas }
}
