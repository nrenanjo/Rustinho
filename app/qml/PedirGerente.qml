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
    // 016 T063: o título fica no topo da janelinha, à direita da seta (Painel).
    titulo: "Senha do gerente"
    property string acao: ""
    signal senhaDeConsulta(int geracao)
    property var acoes: []
    property string comando: ""
    property var dados: null
    property string tela: ""
    property string chaveTela: ""
    property string oQue: ""
    property string mensagem: ""
    property var depois: null
    property var desistiu: null
    width: Math.min(Tema.medida.janelinhaSenha, Tema.largura - 24)
    // O que vai abrir e até quando (024, 02e §15.7). O núcleo diz a ação assim: "Só o gerente pode: apagar uma peça. Peça
    // para o gerente digitar a senha."; outra frase dele fica como veio.
    readonly property string fraseDoPedido: {
        if (pedido.acao === "olho")
            return "Mostrar os dados protegidos. Depois de 15 segundos sem usar o Rustinho, eles ficam cobertos de novo."
        const comeco = pedido.oQue !== "" ? pedido.oQue + ": autorize" : "Autorize"
        if (pedido.tela !== "")
            return comeco + " o acesso. Vale até sair desta tela."
        if (pedido.comando === "")
            return comeco + " a consulta. Para gravar, a senha é pedida de novo."
        const m = (pedido.mensagem || "Só o gerente pode.").replace(/ Peça para o gerente digitar a senha\.$/, "")
        const acaoPedida = m.match(/^Só o gerente pode: (.+)\.$/)
        return acaoPedida ? "Autorize: " + acaoPedida[1] + ". Vale só para isto, uma vez."
                          : m + " A senha vale só para isto, uma vez."
    }

    function abrirPedido() {
        pedido.cancelarAperto()
        bloco.comecarSenha()
        open()
        bloco.focarSenha()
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
        const dados = bloco.tomarSenha(pedido.tela !== "" ? { tela: pedido.tela, chave: pedido.chaveTela }
                                       : pedido.comando !== "" ? { comando: pedido.comando, dados: pedido.dados }
                                       : pedido.acoes.length > 0 ? { acoes: pedido.acoes } : { acao: pedido.acao })
        if (!dados)
            return
        const consulta = !pedido.comando && !pedido.tela && !Tema.oculto
        const geracao = consulta ? Tema.geracaoOlho : 0
        if (geracao > 0)
            dados.olho = geracao
        Api.chamarAperto(pedido, "gerente_liberar", dados, r => {
            if (!r.ok) {
                bloco.recusarSenha(r)
                return
            }
            const f = pedido.depois
            const senhadeConsulta = geracao > 0 && pedido.acao !== "olho"
            pedido.depois = null
            pedido.desistiu = null
            pedido.close()
            if (senhadeConsulta)
                pedido.senhaDeConsulta(geracao)
            if (f)
                f()
        })
    }
    onClosed: {
        const f = desistiu
        // O pedido de cadastro pode conter a senha de quem está sendo cadastrado.
        dados = null
        desistiu = null
        depois = null
        if (f)
            f()
    }

    contentItem: ColumnLayout {
        spacing: 18
        MioloDaJanelinha {
            Text {
                text: pedido.fraseDoPedido
                textFormat: Text.PlainText
                color: Tema.tintaNo(palette.window)
                font: Tema.letra.corpo
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            BlocoDaSenha {
                id: bloco
                Layout.fillWidth: true
                onSenhaConfirmada: pedido.liberar()
            }
        }
        Botao {
            text: "Liberar"
            icone: "check"
            Layout.alignment: Qt.AlignRight
            onClicked: pedido.liberar()
        }
    }
}
