import QtQuick
import rustinho

// Rótulo de campo, de coluna e de grupo: 14, em caixa normal (024, 01 §3).
Text {
    color: Tema.apagadoNo(palette.window)
    // H10 (extensão): texto puro. Um dado com "<b>", "<img …>" ou "&amp;"
    // aparece como foi escrito, e não como formatação (o formato automático do
    // Qt lia como HTML). Quem precisa de formatação declara o seu e escapa os
    // dados (Tema.escapar).
    textFormat: Text.PlainText
    font.family: Tema.texto
    font.pixelSize: Tema.letra.rotulo.pixelSize
    font.weight: Tema.letra.rotulo.weight
    elide: Text.ElideRight
}
