import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Pergunta que pede um motivo (estornar, tirar, devolver...).
// acao(motivo) devolve a resposta da Api; se der certo, avisa com `feito`.
Painel {
    id: motivo
    // 016 T061: o título é o do Painel (no topo, à direita da seta).
    property string mensagem: ""
    property string textoBotao: ""
    property string rotulo: "Motivo"
    property string tipoBotao: "perigo"
    property var acao: null
    property string erro: ""
    signal feito()
    width: Math.min(500, Tema.largura - 24)

    readonly property var guardaDoPainel: guarda.comando ? guarda : null
    property var registro: null
    RascunhoDaTela {
        id: guarda
        janelinhaVinculada: motivo
        permissaoDaArea: motivo.registro?.area || ""
        comando: motivo.registro?.comando || ""
        ondeDescarta: motivo.registro?.nome || ""
        camposDoPainel: () => Object.assign({motivo: campo.texto}, motivo.registro.campos)
        temOQueGuardar: () => campo.texto.trim() !== ""
    }
    voltarUmPasso: guardaDoPainel ? () => guarda.sairDoPainel() : null
    onAboutToHide: if (guardaDoPainel && !ServicosDaTela.fechandoParaGuia) guarda.pararCampos()
    function perguntar(titulo, mensagem, textoBotao, acao, rotulo, tipoBotao, registro, aberto) {
        motivo.registro = registro || null
        if (registro && !guarda.prepararOperacao(aberto))
            return
        motivo.titulo = titulo
        motivo.mensagem = mensagem
        motivo.textoBotao = textoBotao
        motivo.acao = acao
        motivo.rotulo = rotulo || "Motivo"
        motivo.tipoBotao = tipoBotao || "perigo"
        motivo.erro = ""
        campo.erro = ""
        campo.texto = aberto?.estado.motivo || ""
        if (registro)
            guarda.iniciarCampos()
        open()
        campo.focar()
    }
    // A ação devolve a resposta, ou (gravação do gerente, D-09) chama
    // `pronto(r)` depois de pedir a senha e devolve nada.
    function confirmar() {
        const dados = registro ? guarda.pedido({id: registro.campos.id, motivo: campo.texto}) : null
        if (registro && !dados)
            return
        const pronto = resposta => motivo.terminar(resposta)
        if (!acao) {
            ServicosDaTela.chamarGerente(registro.comando, dados, pronto)
            return
        }
        const r = acao(campo.texto, pronto, dados)
        if (r !== undefined)
            terminar(r)
    }
    function terminar(r) {
        if (!r.ok) {
            erro = r.erro
            // T090 (OPUS-E-3): direto no campo. A ligação `erro: motivo.erro` se desfazia na primeira tecla (o
            // Campo limpa o próprio erro ao editar), e a recusa do núcleo não aparecia mais.
            campo.erro = r.erro
            // Caso 7 (C8): registro inconsistente → "Ver o registro" (decisão do
            // gerente). Esta pergunta fecha guardando o motivo digitado e reabre
            // igual na volta: a operação nunca é refeita sozinha.
            ServicosDaTela.oferecerReferencia(r, motivo)
            return
        }
        if (guardaDoPainel)
            guarda.operacaoFeita()
        close()
        feito()
    }

    contentItem: ColumnLayout {
        enabled: !motivo.guardaDoPainel || !guarda.desativadoId
        visible: !guarda.acessoEncerrado
        spacing: 14
        // Faltando altura (janela baixa, o vão dos avisos aberto), só o miolo rola: o botão fica sempre à vista.
        MioloDaJanelinha {
            campoAVista: true
            Nota { text: motivo.mensagem; visible: text !== ""; font.pixelSize: 15; Layout.fillWidth: true }
            Campo {
                id: campo
                corretor: "*"
                valorEnviado: d => d.motivo
                rotulo: motivo.rotulo
                maximo: 200
                Layout.fillWidth: true
                onConfirmado: motivo.confirmar()
            }
        }
        TextoErro { text: guarda.falhou ? motivo.erro : "" }
        RowLayout {
            Layout.alignment: Qt.AlignRight
            spacing: 10
            Botao { text: motivo.textoBotao; tipo: motivo.tipoBotao; onClicked: motivo.confirmar() }
        }
    }
}
