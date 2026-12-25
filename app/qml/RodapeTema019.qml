import QtQuick
import rustinho

CartaoAviso019 {
    property string mensagem: ""
    signal abrirAparencia()
    rodape: true
    dados: mensagem.trim() ? {id:"tema",titulo:mensagem} : null
    onPedido: (id,acao)=>{ if (acao==="aparencia") abrirAparencia() }
}
