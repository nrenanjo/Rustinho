import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import rustinho

// Fornecedores no Painel: de quem a loja mais compra (notas lançadas).
PainelDePessoas {
    id: secao
    consulta: "painel_fornecedores"
    fornecedor: true
    numeros: Linha {
        width: secao.width
        objectName: "numerosDoPainel"
        colunasEstreito: 2
        spacing: Tema.medida.entreNumeros
        // R20 (DP-19) e M3 da revisão: para quem não vê os resultados, "—" e "só o gerente" (o padrão D-09).
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1;
            readonly property bool pode: !!secao.dados && secao.dados.resultados === true
            rotulo: "Comprado"
            sensivel: pode
            prefixo: pode ? "R$ " : ""
            valor: secao.dados ? (pode ? secao.dados.total : "—") : ""
            nota: secao.dados && !pode ? "só o gerente" : "notas lançadas"
            cor: Tema.cartaoDestaque
        }
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1; rotulo: "Notas"; prefixo: ""; valor: secao.dados ? String(secao.dados.notas) : "" }
        CartaoNumero { expandir: true; notaEmbaixo: true; Layout.preferredWidth: 1; rotulo: "Fornecedores"; prefixo: ""; valor: secao.dados ? String(secao.dados.fornecedores) : "" }
    }
}
