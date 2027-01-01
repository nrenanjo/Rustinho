import QtQuick
import rustinho

// Uma operação demorada ocupa o núcleo. Ocultar a consulta e suas janelas
// enquanto ele não pode responder e conferir de novo antes de mostrar.
Timer {
    id: acesso
    property var proteger: []
    signal conferir()
    repeat: true
    interval: 1000
    onTriggered: {
        if (!Api.comandoAtivo()) conferir()
    }
    property Connections retorno: Connections {
        target: Api
        enabled: acesso.running
        function onConferirConsultas() { acesso.conferir() }
    }
    property Instantiator ocultar: Instantiator {
        model: acesso.proteger
        delegate: Binding {
            required property var modelData
            target: modelData
            property: "opacity"
            value: 0
            when: acesso.running && !!Api.consultasSuspensas && modelData !== Api.painelDoAperto
        }
    }
}
