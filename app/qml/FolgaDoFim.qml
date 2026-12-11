import QtQuick
import rustinho

// 016, item 3 (D20): a folga de baixo das listas. A lista vai até a borda da janela, e a margem fica só depois do
// último item, como o rodapé de um documento. Entra como `footer` do ListView (ou como último filho do footer que já
// existe), então soma no contentHeight e a rolagem automática continua certa. Sem cor própria: é só espaço.
// O objectName (fimDe<Lista>) deixa o teste medir onde o último item termina (T-31).
Item {
    width: ListView.view ? ListView.view.width : (parent ? parent.width : 0)
    height: Tema.margem
    implicitHeight: Tema.margem
}
