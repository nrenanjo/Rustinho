import rustinho

// O botão dos avisos e das notas: o Botao, com o nome antigo (024, 01 §7.1). Sai quando ninguém mais usar.
Botao {
    id: botao
    property bool principal: true
    tipo: principal ? "principal" : "secundario"
}
