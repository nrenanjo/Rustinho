import QtQuick

// O Qt 6.8 limpa a memória das telas inteira de uma vez (veja cpp/coleta.cpp): cerca de 0,1 s com tudo parado. Quem escolhe
// a hora é o Qt, e ela caía no meio de um movimento: o abismo travava ao fechar. Aqui a limpeza vem antes, quando o que se
// mexia já parou, e o Qt não chega a precisar dela no meio do próximo.
Item {
    id: limpeza

    required property var programa
    // O abismo está abrindo ou fechando.
    property bool abismoAndando: false
    property var limpar: () => gc()

    // Quadros em movimento desde a última limpeza. O cursor que pisca e a letra digitada são quadros soltos, e não contam.
    property int andados: 0
    property double ultimoQuadro: 0
    property double ultimoAndado: 0

    function fazer() {
        fim.stop()
        andados = 0
        limpar()
    }

    visible: false
    onAbismoAndandoChanged: {
        // Quem abre e fecha sem parar não dá pausa: a limpeza vem logo que o movimento acaba, antes do próximo gesto.
        if (!abismoAndando && andados >= 60)
            fim.restart()
        else
            fim.stop()
    }

    Connections {
        target: limpeza.programa
        function onAfterAnimating() {
            const agora = Date.now()
            if (agora - limpeza.ultimoQuadro < 100) {
                limpeza.andados++
                limpeza.ultimoAndado = agora
            }
            limpeza.ultimoQuadro = agora
        }
    }
    // O último quadro do movimento precisa chegar à tela antes.
    Timer {
        id: fim
        interval: 50
        onTriggered: limpeza.fazer()
    }
    Timer {
        interval: 500
        repeat: true
        running: limpeza.andados >= 8
        onTriggered: {
            const agora = Date.now()
            if (!limpeza.abismoAndando && agora - limpeza.ultimoAndado >= 1500 && agora - limpeza.ultimoQuadro >= 300)
                limpeza.fazer()
        }
    }
}
