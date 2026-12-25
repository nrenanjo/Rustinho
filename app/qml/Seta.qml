import QtQuick
import QtQuick.Controls.Basic
import rustinho

// A seta de retorno (0.9.18, V-2 e V-4): no canto de cima, à esquerda, das
// telas (Cabecalho) e das janelinhas (Painel, Dialogo). Faz o mesmo que o
// Esc (e o "voltar" do Android). 48 nas telas e 40 nas janelinhas (024, 01 §4),
// na cor da ação do tema, sem contorno, com sombra; no celular, nunca menos de 48.
// Correção definitiva do dono (07/11/2026, decide a D-V1): um botão só, a
// seta para a esquerda no vidro roxo, sem texto, legenda ou nome de destino
// ao lado. Ela substitui os botões "Voltar" e "Cancelar". Para onde volta
// quem decide é a tela (janela.retornar e aoEsc), pelo mesmo caminho do Esc.
Button {
    id: seta
    // O nome do botão só para leitores de tela e para os testes das telas
    // (--textos-da-tela), que acham por ele o botão sem texto. Não aparece.
    readonly property string nomeAcessivel: "Voltar"
    // A superfície embaixo: no roxo, clara no fundo da tela e escura num
    // painel claro. Nos outros temas não importa.
    readonly property color superficie: palette.window
    readonly property color cor: Tema.setaNo(superficie)
    property real tamanho: Tema.medida.seta
    readonly property real tamanhoIcone: tamanho >= 48 ? 22 : 18
    // Quanto ela desce do alto do topo, nas telas: o meio dela fica no meio da
    // primeira linha do título (Ordem visual §9, 0.9.18, com o tamanho de 024).
    readonly property real descida: Tema.estreito ? 0 : 6

    // Os testes acham a seta (e onde ela está) por este nome.
    objectName: "setaDeRetorno"
    implicitWidth: Math.max(tamanho, Tema.toqueMinimo)
    implicitHeight: implicitWidth
    padding: 0
    focusPolicy: Qt.StrongFocus
    Accessible.name: "Voltar"

    // Só o desenho da seta, no meio do vidro.
    contentItem: Item {
        Icone {
            anchors.centerIn: parent
            nome: "voltar"
            cor: seta.cor
            tamanho: seta.tamanhoIcone
        }
    }

    // O vidro da cor do tema, por cima do cartão; fica mais denso com o mouse, apertado e com o foco do teclado.
    background: Rectangle {
        id: vidro
        radius: height / 2
        border.width: 0
        color: Tema.superficie(seta.down ? Tema.vidroBaixoNo(seta.superficie)
                               : seta.hovered || seta.visualFocus ? Tema.vidroSobreNo(seta.superficie) : Tema.vidroNo(seta.superficie),
                               Tema.escura(seta.superficie) === Tema.escuro ? Tema.cartao : seta.superficie)
        Sombra { jeito: Tema.sombraLeve }
        // O brilho, na metade de cima.
        Rectangle {
            id: brilho
            readonly property color luz: Tema.vidroBrilhoNo(seta.superficie)
            anchors.fill: parent
            anchors.margins: 1
            radius: height / 2
            gradient: Gradient {
                GradientStop { position: 0.0; color: brilho.luz }
                GradientStop { position: 0.5; color: Qt.alpha(brilho.luz, 0) }
                GradientStop { position: 1.0; color: Qt.alpha(brilho.luz, 0) }
            }
        }
        Rectangle {
            objectName: "anelDaSeta"
            anchors.fill: parent
            anchors.margins: -3
            radius: height / 2
            color: "transparent"
            visible: seta.visualFocus
            border.width: 2
            border.color: Tema.paletas.contraste(Tema.foco, seta.superficie) >= 3 ? Tema.foco : Tema.tintaNo(seta.superficie)
        }
    }

    // Enter também aperta (no Qt, só a barra de espaço apertava).
    // Tecla presa vale uma vez só: não volta duas telas.
    Keys.onPressed: e => {
        const enter = e.key === Qt.Key_Return || e.key === Qt.Key_Enter
        if (!enter && e.key !== Qt.Key_Space)
            return
        e.accepted = enter || e.isAutoRepeat
        if (enter && !e.isAutoRepeat)
            seta.clicked()
    }
    Keys.onReleased: e => {
        e.accepted = e.key === Qt.Key_Return || e.key === Qt.Key_Enter || (e.key === Qt.Key_Space && e.isAutoRepeat)
    }

    HoverHandler { cursorShape: Qt.PointingHandCursor }
}
