import QtQuick
import rustinho

// 016 T081 F1, item 2 ("nada se perde", dono 09/12): o guardado sozinho das telas que ainda não guardavam (devolução,
// etiquetas e a contagem do fechamento do caixa). A tela diz o tipo e dá as funções do alvo, do título, do retrato e
// do "tem o que guardar"; aqui ficam a espera, o guardar, o concluir e o descartar, iguais aos da ficha de peça.
QtObject {
    id: r
    property var janela: null
    property string tipo: ""
    // Vai no motivo do descarte (registro).
    property string ondeDescarta: ""
    property var alvo: function () { return "" }
    property var titulo: function () { return "" }
    property var retrato: function () { return ({}) }
    property var temOQueGuardar: function () { return false }
    property var chaveOperacao: function () { return "" }

    property string rascunhoId: ""
    property string status: ""
    property bool falhou: false
    // Aberto pelo gerente a partir do rascunho de outra pessoa (só conferência).
    property string desativadoId: ""
    // Revisão 11, 2.2.B: o retrato com que o gerente abriu o trabalho do usuário desativado. Sem mudança, não há o que
    // guardar; com mudança, ela não pode ser guardada, e a saída avisa da perda em vez de dizer que guardou.
    property string retratoInicialDesativado: ""

    // A tela chama depois de restaurar o trabalho do usuário desativado.
    function fixarInicioDesativado() {
        retratoInicialDesativado = JSON.stringify(retrato())
        falhou = false
    }

    property Timer espera: Timer {
        interval: 600
        onTriggered: r.guardar()
    }

    // A tela chama a cada mudança do que a pessoa preencheu.
    function mudou() {
        espera.restart()
    }

    function zerar() {
        rascunhoId = ""
        status = ""
        falhou = false
        retratoInicialDesativado = ""
    }

    // `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou. Devolve false sem
    // `falhou` quando não havia o que guardar, e false com `falhou` quando havia e não foi guardado.
    function guardar(anotar) {
        espera.stop()
        if (desativadoId !== "") {
            const semMudanca = retratoInicialDesativado !== ""
                    ? JSON.stringify(retrato()) === retratoInicialDesativado
                    : !temOQueGuardar()
            if (semMudanca) {
                falhou = false
                return false
            }
            status = "Alterações deste trabalho não podem ser guardadas"
            falhou = true
            return false
        }
        if (!temOQueGuardar()) {
            // A pessoa desfez tudo: o rascunho velho sai, para não reaparecer nos Rascunhos.
            if (rascunhoId !== "") {
                Api.chamar("trabalho_concluir", { id: rascunhoId, tipo: tipo, alvoId: alvo() })
            }
            zerar()
            return false
        }
        const pedido = {
            id: rascunhoId,
            tipo: tipo,
            alvoId: alvo(),
            titulo: titulo(),
            estado: retrato(),
            baseAtualizadoEm: "",
            chaveOperacao: chaveOperacao(),
            anotar: anotar === true
        }
        let x = Api.chamar("trabalho_guardar", pedido)
        if (!x.ok && tipo === "pendencias_xml" && pedido.id
                && (x.campo === "trabalhoId" || x.campo === "resumoEsperado")) {
            const visto = Api.executarDireto("trabalho_abrir", {id: pedido.id})
            if (visto && visto.ok && visto.dados === null) {
                pedido.id = ""
                pedido.resumoEsperado = ""
                x = Api.chamar("trabalho_guardar", pedido)
            }
        }
        if (x.ok && x.dados) {
            rascunhoId = x.dados.id || rascunhoId
            status = "Guardado às " + (x.dados.guardadoHora || "")
            falhou = false
            return true
        }
        status = (x.campo === "trabalhoId" || x.campo === "resumoEsperado")
                ? "Anote as mudanças antes de sair. Confira a versão em Rascunhos."
                : "Não foi possível guardar"
        falhou = true
        return false
    }

    // A operação foi feita: o rascunho sai.
    function concluir() {
        espera.stop()
        if (desativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", { id: desativadoId, motivo: "Concluído pelo gerente" }, () => {})
            desativadoId = ""
        } else if (rascunhoId !== "") {
            Api.chamar("trabalho_concluir", { id: rascunhoId, tipo: tipo, alvoId: alvo() })
        }
        zerar()
    }

    function descartar(depois) {
        espera.stop()
        if (desativadoId !== "") {
            janela.descartarTrabalhoDesativado(desativadoId, titulo(), () => {
                desativadoId = ""
                zerar()
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "")
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado em " + ondeDescarta })
        zerar()
        if (depois)
            depois()
    }

    // A seta e o Esc da tela: com algo preenchido, pergunta (Anotar guarda; Descartar descarta); senão, volta.
    function sair(perguntaTitulo, perguntaTexto) {
        if (desativadoId !== "") {
            // Revisão 12, 2.2.B: a seta e o Esc podem chegar antes dos 600 ms.
            // Conferir agora também interrompe a espera, sem regravar o trabalho do desativado.
            guardar()
            janela.confirmarSaidaTrabalhoDesativado(
                titulo(), () => janela.voltar(), falhou)
        } else if (temOQueGuardar()) {
            janela.confirmarDescarteOuAnotar(perguntaTitulo,
                                             perguntaTexto + " Anotar guarda nos Rascunhos para terminar depois.",
                                             () => r.descartar(() => janela.voltar()),
                                             () => r.guardar(true))
        } else {
            if (rascunhoId !== "")
                guardar()
            janela.voltar()
        }
    }
}
