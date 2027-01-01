import QtQuick
import rustinho

// As vistas compartilham a mesma consulta. Voltar só repõe a posição de leitura.
FocusScope {
    id: pagina
    property string vista: ""
    property var caminho: []
    required property Flickable areaDeLeitura
    property var posicoes: ({})
    // O que é da tela: os vendedores do filtro, e os pedidos de mudar o filtro ou a seção.
    property var vendedores: []
    signal mudarFiltro(var filtro)
    signal mudarSecao(string secao, string vista)

    function mostrar(nome, voltando) {
        if (vista === nome)
            return
        posicoes[vista] = areaDeLeitura.contentY
        if (!voltando)
            caminho = caminho.concat(vista)
        vista = nome
        forceActiveFocus(Qt.TabFocusReason)
        Qt.callLater(reporPosicao)
    }
    function reporPosicao() {
        areaDeLeitura.contentY = Math.min(posicoes[vista] || 0, Math.max(0, areaDeLeitura.contentHeight - areaDeLeitura.height))
    }
    function voltarVista() {
        if (!vista)
            return false
        mostrar(caminho.pop() || "", true)
        return true
    }
    function inicio() {
        caminho = []
        mostrar("", true)
    }
    function irPara(secao, nome) {
        mudarSecao(secao, nome)
    }
}
