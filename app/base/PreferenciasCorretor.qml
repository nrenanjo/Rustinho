pragma Singleton
import QtQuick
import rustinho

QtObject {
    id: preferencias
    property int sessao: 0
    property bool pronta: false
    property bool ligado: false
    function iniciar() {
        if (pronta)
            return
        const r = Api.chamarEmSeguida("corretor_ler", {})
        if (r.ok && r.dados && typeof r.dados.ligado === "boolean") {
            ligado = r.dados.ligado
            pronta = true
        }
    }
    function limpar() {
        ligado = false
        pronta = false
        sessao++
    }
    property Connections avisos: Connections {
        target: Api
        ignoreUnknownSignals: true
        function onSessaoEncerrada() { preferencias.limpar() }
        function onAssuntoMudou(assunto) {
            if (assunto === "sair" || assunto === "entrar" || assunto === "configurar_inicio") {
                preferencias.limpar()
                if (assunto !== "sair")
                    preferencias.iniciar()
            }
        }
    }
}
