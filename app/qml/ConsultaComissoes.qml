import QtQuick
import QtQuick.Controls.Basic
import rustinho

// A consulta de terceiros termina ao ocultar a tela ou expirar a autorização.
// O botão nunca libera uma gravação ou outra área da loja.
Botao {
    id: botao
    required property string acao
    property var proteger: []
    property bool liberada: false
    signal atualizar()
    objectName: acao
    tipo: "secundario"
    pequeno: true
    text: liberada ? "Ocultar outras comissões" : "Ver outras comissões"
    function encerrar() {
        if (!liberada) return
        liberada = false
        Api.chamar("gerente_encerrar", {acoes:[acao], soConsultas:true})
    }
    onClicked: {
        if (liberada) {
            encerrar()
            atualizar()
            return
        }
        ServicosDaTela.comGerente(acao, () => {
            liberada = ServicosDaTela.podeGerente(acao, true, true)
            if (!visible) encerrar()
            atualizar()
        })
    }
    onVisibleChanged: {
        if (!visible && liberada) {
            encerrar()
            atualizar()
        }
    }
    ConferirConsulta {
        proteger: botao.proteger
        running: botao.liberada
        interval: 750
        onConferir: {
            if (ServicosDaTela.disponivel && !ServicosDaTela.podeGerente(botao.acao, true, true)) {
                botao.encerrar()
                botao.atualizar()
            }
        }
    }
    Component.onDestruction: encerrar()
}
