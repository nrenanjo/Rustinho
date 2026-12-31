import QtQuick
import rustinho

// Nas quatro listas de Estoque, trocar os dados pode levar o foco à primeira
// linha. A busca conserva o cursor. Os filtros e as ações ficam em cada seção.
FocusScope {
    id: secao
    required property Item campoDaBusca
    required property ListView listaDeItens
    required property Item topoDaBusca
    required property Item lugarFixo
    property Item rodapeDaLista: null
    property QtObject controleDePosicao: null
    readonly property bool topoRola: Tema.celular || Tema.fino
    property Item casaDoTopo: lugarFixo
    readonly property bool movendoTopo: mudanca.mudando
    property bool montada: false
    signal consultar()
    signal buscaAgendada(int cursor)
    signal buscaRetomada(int cursor, bool comFoco)

    function carregar() {
        const entrada = campoDaBusca.entrada
        const comFoco = entrada.activeFocus
        const cursor = entrada.cursorPosition
        consultar()
        if (!comFoco)
            return
        buscaAgendada(cursor)
        Qt.callLater(() => {
            // A seção pode ter fechado entre a consulta e a devolução do foco.
            if (!secao || !secao.campoDaBusca || !secao.campoDaBusca.entrada)
                return
            const campo = secao.campoDaBusca.entrada
            secao.buscaRetomada(cursor, campo.activeFocus)
            if (!campo.activeFocus) {
                campo.forceActiveFocus()
                campo.cursorPosition = Math.min(cursor, campo.text.length)
            }
        })
    }

    // TelaEstoque só pergunta quando a navegação manda limpar a busca antes de sair.
    function aoEsc() {
        if (campoDaBusca.texto === "")
            return false
        campoDaBusca.texto = ""
        carregar()
        return true
    }

    MudarDeLugar { id: mudanca }
    function posicionarTopo() {
        mudanca.levar(topoDaBusca, () => casaDoTopo = topoRola ? listaDeItens.contentItem : lugarFixo)
    }

    onTopoRolaChanged: {
        if (montada) {
            posicionarTopo()
            if (controleDePosicao)
                Qt.callLater(controleDePosicao.irAoComeco)
            else
                Qt.callLater(listaDeItens.positionViewAtBeginning)
        }
    }

    Component.onCompleted: {
        if (rodapeDaLista) {
            rodapeDaLista.x = 0
            rodapeDaLista.width = Qt.binding(() => listaDeItens.larguraUtil)
            rodapeDaLista.y = Qt.binding(() => listaDeItens.footerItem ? listaDeItens.footerItem.y + Tema.e3 : 0)
        }
        posicionarTopo()
        montada = true
        carregar()
        campoDaBusca.focar()
    }
}
