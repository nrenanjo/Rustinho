import QtQuick.Layouts
import rustinho

GridLayout {
    Layout.fillWidth: true
    columns: width >= Tema.medida.janelinha + Tema.medida.janelinhaSenha ? 2 : 1
    rowSpacing: Tema.medida.entreCartoes
    columnSpacing: Tema.medida.entreCartoes
}
