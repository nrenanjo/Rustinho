import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

ColumnLayout {
    id: seletor
    signal falhou(string mensagem)

    function escolher(tema) {
        if (Tema.tema === tema)
            return
        const r = Api.chamar("aparencia_salvar", { tema: tema })
        if (r.ok && r.dados)
            Tema.tema = r.dados.tema
        else
            falhou(r.erro || "Não foi possível salvar o tema.")
    }

    GridLayout {
        columns: Tema.largura < 480 ? 1 : Tema.fino ? 2 : 4
        Layout.fillWidth: true
        Repeater {
            model: [{ tema: "dely", nome: "Dely" },
                    { tema: "dely_noite", nome: "Dely noite" },
                    { tema: "cerejeira", nome: "Cerejeira" },
                    { tema: "cerejeira_noite", nome: "Cerejeira noite" }]
            delegate: Botao {
                required property var modelData
                text: modelData.nome
                tipo: Tema.tema === modelData.tema ? "principal" : "secundario"
                Layout.fillWidth: true
                onClicked: seletor.escolher(modelData.tema)
            }
        }
    }
}
