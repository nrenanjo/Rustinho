import QtQuick
import QtQuick.Layouts
import rustinho

// O "aperto": o gerente digita a senha na hora, sem trocar de usuário.
// Três formas (D-09 e DP-52 (b)):
//   consultar(acao, nome, depois): só para ler a tela da ação, até sair dela;
//   paraChamada(comando, dados, mensagem, depois, desistiu): para esta
//   gravação, com estes dados exatos, uma vez;
//   paraTela(tela, chave, nome, depois, desistiu): para usar esta tela do
//   gerente ("Trazer cadastros") até fechá-la, com a chave que ela sorteou.
// A senha não fica guardada.
Painel {
    id: pedido
    property string acao: ""
    property var acoes: []
    property string comando: ""
    property var dados: null
    property string tela: ""
    property string chaveTela: ""
    property string oQue: ""
    property string mensagem: ""
    property var depois: null
    property var desistiu: null
    // 010 (T021, P5; parecer 73, N-10): acima de 8 gerentes ativos, o núcleo pede o nome (o erro do campo
    // "gerente"); a lista aparece, e a senha vai com o gerente escolhido.
    property var gerentes: []
    width: Math.min(460, Tema.largura - 24)

    function abrirPedido() {
        pedido.cancelarAperto()
        senha.texto = ""
        senha.erro = ""
        pedido.gerentes = []
        open()
        senha.focar()
    }
    // Várias ações de uma vez (Configurações › Simultaneidade): uma senha
    // abre a consulta de todas; gravar continua pedindo a senha.
    function consultarVarias(acoes, oQue, depois) {
        consultar("", oQue, depois)
        pedido.acoes = acoes
    }
    function consultar(acao, oQue, depois) {
        pedido.acoes = []
        pedido.acao = acao
        pedido.comando = ""
        pedido.dados = null
        pedido.tela = ""
        pedido.chaveTela = ""
        pedido.oQue = oQue
        pedido.mensagem = ""
        pedido.depois = depois
        pedido.desistiu = null
        abrirPedido()
    }
    function paraChamada(comando, dados, mensagem, depois, desistiu) {
        pedido.acoes = []
        pedido.acao = ""
        pedido.comando = comando
        pedido.dados = dados
        pedido.tela = ""
        pedido.chaveTela = ""
        pedido.oQue = ""
        pedido.mensagem = mensagem
        pedido.depois = depois
        pedido.desistiu = desistiu
        abrirPedido()
    }
    function paraTela(tela, chave, oQue, depois, desistiu) {
        pedido.acoes = []
        pedido.acao = ""
        pedido.comando = ""
        pedido.dados = null
        pedido.tela = tela
        pedido.chaveTela = chave
        pedido.oQue = oQue
        pedido.mensagem = ""
        pedido.depois = depois
        pedido.desistiu = desistiu
        abrirPedido()
    }
    // 010 (T019; desenho A §10.2): a senha abre o cadeado de um dos gerentes, o que pode levar alguns segundos; a
    // conferência roda à parte, com a espera na tela.
    function liberar() {
        const dados = pedido.tela !== ""
                      ? { senha: senha.texto, tela: pedido.tela, chave: pedido.chaveTela }
                      : pedido.comando !== ""
                      ? { senha: senha.texto, comando: pedido.comando, dados: pedido.dados }
                      : pedido.acoes.length > 0 ? { senha: senha.texto, acoes: pedido.acoes }
                      : { senha: senha.texto, acao: pedido.acao }
        if (pedido.gerentes.length > 0 && escolha.indice >= 0)
            dados.gerente = pedido.gerentes[escolha.indice].id
        senha.texto = ""
        Api.chamarAperto(pedido, "gerente_liberar", dados, r => {
            if (!r.ok) {
                if (r.campo === "gerente") {
                    const l = Api.chamar("gerentes_para_escolher")
                    pedido.gerentes = l.ok ? l.dados : []
                    escolha.indice = -1
                }
                senha.erro = r.erro
                senha.focar()
                return
            }
            const f = pedido.depois
            pedido.depois = null
            pedido.desistiu = null
            pedido.close()
            if (f)
                f()
        })
    }
    onClosed: {
        senha.texto = ""
        const f = desistiu
        desistiu = null
        depois = null
        if (f)
            f()
    }

    contentItem: ColumnLayout {
        spacing: 14
        Titulo { text: "Senha do gerente"; font.pixelSize: 30; wrapMode: Text.WordWrap; Layout.fillWidth: true }
        Nota {
            text: pedido.tela !== ""
                  ? (pedido.oQue || "Esta tela") + ": só o gerente pode. Com a senha, você usa esta tela até fechá-la; o cadastro não pede a senha de novo."
                  : pedido.comando !== ""
                  ? (pedido.mensagem || "Só o gerente pode.") + " A senha vale só para isto, uma vez; você continua no seu usuário."
                  : (pedido.oQue ? pedido.oQue + ": s" : "S") + "ó o gerente pode. Com a senha você só consulta "
                    + (pedido.acoes.length > 0 ? "estas telas" : "esta tela") + "; para gravar, ela é pedida de novo."
            font.pixelSize: 15
            Layout.fillWidth: true
        }
        Selecao {
            id: escolha
            objectName: "gerenteEscolhido"
            visible: pedido.gerentes.length > 0
            rotulo: "Seu nome"
            modelo: pedido.gerentes.map(g => g.nome)
            Layout.fillWidth: true
        }
        Campo {
            id: senha
            rotulo: "Senha do gerente"
            senha: true
            maximo: 256
            Layout.fillWidth: true
            onConfirmado: pedido.liberar()
        }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 10
            Botao { text: "Liberar"; icone: "check"; onClicked: pedido.liberar() }
        }
    }
}
