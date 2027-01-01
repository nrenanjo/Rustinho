import QtQuick
import rustinho

// T068. Um leitor envia o código e o Enter antes de a lista acompanhar
// a digitação. Nesse caso o primeiro Enter só atualiza a busca.
Campo {
    id: campo
    pesquisa: true
    property int intervaloBusca: 200
    signal pesquisar()
    signal abrirResultado()

    Timer {
        id: espera
        interval: campo.intervaloBusca
        onTriggered: campo.pesquisar()
    }

    onEditado: espera.restart()
    onConfirmado: {
        if (espera.running) {
            espera.stop()
            pesquisar()
            focar()
            return
        }
        abrirResultado()
    }
}
