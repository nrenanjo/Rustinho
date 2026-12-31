import QtQuick
import QtQuick.Controls
import rustinho

// "Não salvo" e "Guardado às HH:MM" no abismo de notificações (dono, 28/12/2026, item 17; 024/13). Cada tela que guarda
// ou salva o que a pessoa preenche tem um destes. Sem o abismo (no celular e na reserva), ele fica calado e o alto da tela
// continua dizendo os dois.
//
// A regra é a da calma: cada trabalho abre o vão uma vez. "Não salvo" sai na primeira mudança de verdade, e o primeiro
// "Guardado às" entra no lugar dele. Dali em diante, a hora nova só troca o texto da pílula que ainda está à vista: não
// abre o vão de novo nem estica o tempo. Só outro trabalho, ou uma falha no meio, faz o aviso sair outra vez. A hora de cada
// trabalho está sempre nos Rascunhos.
Item {
    id: aviso
    visible: false

    // Fica direto dentro da tela. Só a que está à frente na pilha fala, e o que ela disse sai junto com ela: nunca fica por
    // cima da ficha de outra pessoa.
    readonly property bool naFrente: noAbismo && parent.StackView.status >= StackView.Activating
    // Quem guarda: o RascunhoDaTela, o Registro ou a ComparacaoDaFicha. As Configurações não têm rascunho.
    property QtObject trabalho: null
    // A ficha que se salva no botão também diz "Não salvo", enquanto estiver `alterado`.
    property bool temSalvar: false
    property bool alterado: false

    readonly property var fila: ServicosDaTela.avisosDoAbismo
    readonly property bool noAbismo: !!fila
    // O estado que já foi para o abismo: o alto da tela não o repete.
    readonly property string dito: noAbismo ? _guardado : ""
    readonly property string _rascunhoId: trabalho ? trabalho.rascunhoId : ""
    readonly property bool emCurso: temSalvar ? alterado : _rascunhoId !== ""

    property string _guardado: ""
    property bool _jaDisse: false
    // O que está na pílula agora ("" sem ela).
    property string _naPilula: ""
    property var _filaDeAntes: null
    // O trabalho que voltou dos Rascunhos, e como ele estava.
    property bool _voltou: false
    property string _comoVoltou: ""

    // Tudo sai no fim do gesto: a tela que só está montando, a que já vai fechar e a que voltou ao que era não dizem nada.
    onEmCursoChanged: {
        if (!emCurso)
            _terminou()
        else if (temSalvar)
            Qt.callLater(_dizerQueMudou)
    }
    on_RascunhoIdChanged: {
        _voltou = _rascunhoId !== ""
        Qt.callLater(_lembrarComoVoltou)
    }
    onNaFrenteChanged: if (!naFrente) _retirar()
    onFilaChanged: {
        // O abismo deixou de servir: o alto da tela volta a dizer, e a pílula não vai para o cartão.
        if (_filaDeAntes && _filaDeAntes !== fila)
            _filaDeAntes.retirar("edicao")
        _filaDeAntes = fila
    }

    Connections {
        target: aviso.trabalho
        ignoreUnknownSignals: true
        function onGuardou(texto) {
            aviso._voltou = false
            aviso._guardado = texto
            Qt.callLater(aviso._dizerQueGuardou)
        }
        function onNaoGuardou(motivo) { Qt.callLater(aviso._dizerQueFalhou, motivo) }
    }
    Connections {
        target: aviso.fila
        function onSaiu(assunto) {
            if (assunto === "edicao")
                aviso._naPilula = ""
        }
        // Chegou outro ("Cadastro salvo."): o que já não valia dá o lugar a ele, sem o vão crescer e encolher.
        function onChegou() {
            if (pausa.running)
                aviso._retirar()
        }
    }

    function _retrato() {
        return trabalho && trabalho.retrato ? JSON.stringify(trabalho.retrato()) : ""
    }
    function _lembrarComoVoltou() { _comoVoltou = _voltou ? _retrato() : "" }
    function _dizer(texto) {
        pausa.stop()
        if (_naPilula === texto)
            return
        fila.mostrar(texto, "info", { assunto: "edicao" })
        _naPilula = texto
    }
    function _dizerQueMudou() {
        // O que voltou dos Rascunhos já estava mudado: não é novidade para quem acabou de abrir.
        if (naFrente && emCurso && _rascunhoId === "")
            _dizer("Não salvo")
    }
    function _dizerQueGuardou() {
        if (!naFrente || _rascunhoId === "")
            return
        if (!_jaDisse) {
            // Algumas telas guardam de novo só por terem aberto o rascunho, sem a pessoa mexer em nada.
            if (_comoVoltou !== "" && _retrato() === _comoVoltou)
                return
            _jaDisse = true
            _dizer(_guardado)
        } else if (_naPilula !== "" && _naPilula !== _guardado) {
            _naPilula = _guardado
            fila.manter("edicao", _guardado, "info")
        }
    }
    // Entra no lugar do que a pílula dizia e fica até o clique. Quando voltar a guardar, a pessoa fica sabendo.
    function _dizerQueFalhou(motivo) {
        if (!naFrente)
            return
        _retirar()
        _jaDisse = false
        ServicosDaTela.avisar("Não foi possível guardar o rascunho. " + (motivo || "O que você preencheu continua nesta tela."),
                              "erro", { assunto: "nao_guardou" })
    }

    // Salvou, descartou ou desfez: o aviso perdeu o sentido. Quem desfaz digitando costuma estar corrigindo (apaga uma letra
    // e escreve outra): a pílula espera a mesma pausa do guardado, e o vão não fecha para abrir de novo.
    function _terminou() {
        _jaDisse = false
        if (_naPilula !== "" && temSalvar && naFrente && fila.total === 1)
            pausa.restart()
        else
            _retirar()
    }
    Timer {
        id: pausa
        interval: 600
        onTriggered: aviso._retirar()
    }
    function _retirar() {
        pausa.stop()
        if (fila)
            fila.retirar("edicao")
    }
}
