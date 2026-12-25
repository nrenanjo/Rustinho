import QtQuick
import rustinho

// O papel de parede (024, 01 §5): uma camada só, parada, atrás de todas as telas. Tela nenhuma pinta fundo próprio.
// O degradê vem pronto; a figura, só no Início, entra uma vez, em segundo plano, e só a do tema em uso.
Item {
    id: papel
    // O Início está na frente.
    property bool comFigura: false
    // Na janela estreita ou baixa, a figura passaria por trás dos textos: fica só o degradê.
    readonly property bool cabeFigura: !Tema.estreito && !Tema.baixo
    readonly property bool figuraAVista: comFigura && cabeFigura
    readonly property bool figuraPronta: figuraDeBaixo.status === Image.Ready
    readonly property string nomeDaFigura: String(figuraDeBaixo.source).split("/").pop()

    function _arte(nome) { return cabeFigura ? "qrc:/qt/qml/rustinho/icone/tema019-" + nome + "-2x.png" : "" }

    component Degrade: Gradient {
        GradientStop { position: 0.0; color: Tema.fundoAlto }
        GradientStop { position: 0.5; color: Tema.fundo }
        GradientStop { position: 1.0; color: Tema.fundoBaixo }
    }
    // Um deitado e, por cima, um em pé a 50%: do canto alto-esquerdo ao baixo-direito.
    Rectangle { anchors.fill: parent; gradient: Degrade { orientation: Gradient.Horizontal } }
    Rectangle { anchors.fill: parent; opacity: 0.5; gradient: Degrade {} }

    component Figura: Image {
        asynchronous: true
        fillMode: Image.PreserveAspectFit
        mipmap: true
    }
    Item {
        objectName: "figuraDoPapel"
        anchors.fill: parent
        // De noite, a mesma composição, apagada (a figura do Dely já é translúcida: menos).
        opacity: !papel.figuraAVista || !papel.figuraPronta ? 0 : !Tema.escuro ? 1 : Tema.roxo ? 0.35 : 0.6
        visible: opacity > 0
        Behavior on opacity { NumberAnimation { duration: Tema.duracaoEsmaecer(160) } }

        // Dely: a lua crescente e o globo. Cerejeira: a lua de vidro florida.
        Figura {
            id: figuraDeBaixo
            width: Math.min(Tema.roxo ? 405 : 360, papel.width * 0.36)
            height: width * (Tema.roxo ? 520 / 600 : 1)
            x: papel.width - width + (Tema.roxo ? 4 : width * 0.12)
            y: papel.height - height + (Tema.roxo ? 8 : height * 0.12)
            source: papel._arte(Tema.roxo ? "lua-florida" : "marca-dely")
        }
        // Cerejeira: o ramo no alto e as estrelas douradas.
        Figura {
            visible: Tema.cabeRamo
            x: Tema.medida.ramoDe
            width: Math.max(0, Tema.medida.ramoAte - x)
            height: width * 184 / 640
            source: Tema.cabeRamo ? papel._arte("ramo") : ""
        }
        Figura {
            visible: Tema.roxo
            x: figuraDeBaixo.x - width * 0.3
            y: figuraDeBaixo.y - height * 0.2
            width: 104
            height: 52
            source: Tema.roxo ? papel._arte("estrelas") : ""
        }
    }
}
