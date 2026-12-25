import QtQuick
import rustinho

// O que a tela mostra, em dia sem ninguém tocar em nada. De 20 em 20 segundos (como os avisos do Início), com a tela à vista,
// confere se o que está gravado mudou, por exemplo em outro caixa. Se mudou, avisa em `mudou`, e quem usa carrega de novo, no
// mesmo lugar da lista. Se não mudou, ou se não deu para conferir, nada acontece na tela.
Item {
    id: emDia
    // A mesma pergunta que a tela faz ao carregar, e a resposta que ela está mostrando.
    property string comando: ""
    property var dados: ({})
    property var mostrado: null
    property bool ativo: true
    // A lista das linhas, se houver.
    property Flickable lista: null
    // Fica para a volta seguinte: a pessoa está digitando na busca, por exemplo. Com uma janelinha aberta também: a pergunta é
    // sobre o que a tela mostrava quando ela se abriu, e o cursor volta para a linha de onde ela saiu.
    property bool esperar: false
    // A parte do gerente que a pergunta lê ("financeiro" no A pagar e nos Cheques, "simultaneidade" no Histórico), se for uma.
    // Com a senha do gerente digitada para CONSULTAR, cada leitura dá à consulta mais 15 minutos: conferir sozinho a deixaria
    // aberta para sempre, com a tela parada e ninguém por perto. Então só confere quem lê sem a senha (o gerente, ou quem a
    // loja deixou); com a senha, a lista se põe em dia quando a pessoa mexe nela, e a consulta acaba no prazo de sempre.
    property string acao: ""
    signal mudou()

    width: 0
    height: 0
    visible: false

    function conferir() {
        const janelinhas = ServicosDaTela.janelinhasAbertas
        if (esperar || janelinhas.length > 0 || (lista && lista.moving))
            return
        // Sem "consulta", a pergunta não conta a senha digitada para consultar, nem a renova.
        if (acao !== "" && Api.chamarEmSeguida("permissao", { acao: acao }).dados?.pode !== true)
            return
        const r = Api.chamarEmSeguida(comando, dados)
        if (!r.ok || JSON.stringify(r.dados) === JSON.stringify(mostrado))
            return
        if (lista)
            linhaQueMudou.restart()
        mudou()
    }
    Timer {
        objectName: "emDia"
        interval: 20000
        repeat: true
        running: emDia.ativo && emDia.mostrado !== null
        onTriggered: emDia.conferir()
    }
    // Com as linhas trocadas, por 0,4 s o clique não vale: quem já ia clicar numa linha não acerta a que tomou o lugar dela
    // (a mesma regra da decisão 2c, no Main).
    Timer { id: linhaQueMudou; interval: 400 }
    MouseArea {
        parent: emDia.lista
        anchors.fill: parent
        z: 10
        visible: linhaQueMudou.running
        acceptedButtons: Qt.AllButtons
    }
}
