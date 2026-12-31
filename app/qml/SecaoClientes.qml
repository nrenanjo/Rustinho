import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Clientes no Painel: quem mais compra no período, quantas vezes, quando foi
// a última compra e se está devendo.
PainelDePessoas {
    id: secao
    consulta: "painel_clientes"
    fornecedor: false
    numeros: Linha {
        width: secao.width
        objectName: "numerosDoPainel"
        colunasEstreito: 2
        spacing: Tema.medida.entreNumeros
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1;
            rotulo: "Vendido com cliente"
            sensivel: true
            valor: secao.dados ? secao.dados.totalComCliente : ""
            nota: secao.dados && secao.dados.parteComCliente ? Tema.pct(secao.dados.parteComCliente) + " das vendas" : ""
            cor: Tema.cartaoDestaque
            corValor: Tema.acao
        }
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1; rotulo: "Clientes que compraram"; prefixo: ""; valor: secao.dados ? String(secao.dados.clientes) : "" }
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1; rotulo: "Clientes novos"; prefixo: ""; valor: secao.dados ? String(secao.dados.novos) : ""; nota: "cadastrados" }
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1; rotulo: "Média por venda"; sensivel: true; valor: secao.dados ? secao.dados.ticket : "" }
    }
}
