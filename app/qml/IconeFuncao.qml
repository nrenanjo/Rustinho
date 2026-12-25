import QtQuick
import rustinho

// O ícone de uma função, na cor da ação, dentro do círculo do tema (024: as cores à mão de cada função saíram).
// É o mesmo dos quadrados das notificações minimizadas.
Item {
    id: icone
    property string funcao: ""
    property string nome: "caixa"
    property real tamanhoIcone: Tema.estreito ? 24 : 27

    implicitWidth: Tema.estreito ? 42 : 48
    implicitHeight: implicitWidth
    IconeCirculo {
        anchors.centerIn: parent
        nome: icone.nome || "caixa"
        tamanho: Math.min(icone.width, icone.height)
        tamanhoIcone: icone.tamanhoIcone
        espessura: 2.1
        cor: Tema.acao
        corDoCirculo: Tema.circulo
    }
}
