import QtQuick
import QtQuick.Layouts
import rustinho

// A senha do gerente, num bloco só (024 T071; 02f §1.5): sozinha na janelinha de 460 (PedirGerente) ou dentro da janelinha
// da ação. "Seu nome" aparece em cima dela só quando o núcleo pede (mais de 8 gerentes, RF-71).
// A senha só sai daqui no pedido, por `tomarSenha`, que já limpa o campo. Ela não vai a rascunho, lembrança, histórico nem à
// área de transferência, e some quando a janelinha fecha.
// Os nomes daqui são compridos de propósito: um nome curto (`motivo`, `focar`) taparia o de mesmo nome da tela.
ColumnLayout {
    id: bloco
    // Os gerentes para escolher. Vazia, a lista não aparece.
    property var gerentesDaSenha: []
    readonly property alias escolhaDoGerente: nomeDoGerente.janelaDeEscolha
    readonly property bool senhaVazia: campoDaSenha.texto === ""
    signal senhaConfirmada()

    spacing: 14

    // Um pedido novo começa sem nada do anterior.
    function comecarSenha() {
        nomeDoGerente.limparEscolha()
        campoDaSenha.texto = ""
        campoDaSenha.erro = ""
        gerentesDaSenha = []
        nomeDoGerente.indice = -1
    }
    function focarSenha() {
        campoDaSenha.focar()
    }
    // O pedido com a senha (e o gerente escolhido), ou null, com o que falta dito no campo.
    function tomarSenha(dados) {
        if (senhaVazia) {
            campoDaSenha.erro = "Digite a senha do gerente."
            focarSenha()
            return null
        }
        const pedido = Object.assign({}, dados, { senha: campoDaSenha.texto })
        if (nomeDoGerente.indice >= 0 && nomeDoGerente.indice < gerentesDaSenha.length)
            pedido.gerente = gerentesDaSenha[nomeDoGerente.indice].id
        campoDaSenha.texto = ""
        campoDaSenha.erro = ""
        return pedido
    }
    // O núcleo recusou: o motivo aparece no campo, já vazio. O que a pessoa escreveu em volta fica, e quem usa o bloco
    // repete o pedido com a mesma chave da operação.
    function recusarSenha(resposta) {
        if (resposta.campo === "gerente") {
            const lista = Api.chamar("gerentes_para_escolher")
            gerentesDaSenha = lista.ok && Array.isArray(lista.dados) ? lista.dados : []
            nomeDoGerente.indice = -1
        }
        campoDaSenha.erro = resposta.erro
        focarSenha()
    }
    // A janelinha fechou, ou o bloco saiu de vista: a senha digitada some.
    onVisibleChanged: {
        if (!visible)
            campoDaSenha.texto = ""
    }

    Selecao {
        id: nomeDoGerente
        objectName: "gerenteEscolhido"
        visible: bloco.gerentesDaSenha.length > 0
        rotulo: "Seu nome"
        modelo: bloco.gerentesDaSenha.map(g => g.nome)
        Layout.fillWidth: true
    }
    Campo {
        id: campoDaSenha
        rotulo: "Senha do gerente"
        senha: true
        maximo: 256
        Layout.fillWidth: true
        onConfirmado: bloco.senhaConfirmada()
    }
}
