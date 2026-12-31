import QtQuick
import rustinho

// Para onde leva o botão de um aviso do núcleo (`Botao` em nucleo/src/servico/avisos.rs). Só o destino: não sabe de desenho,
// de tempo nem de quando o aviso aparece.
QtObject {
    // As funções que têm tela. O menu pode não ter aberto, e o aviso leva do mesmo jeito.
    readonly property var _funcoes: ["vender", "receber", "rascunhos", "pecas", "compras", "estoque", "oficina", "caixa",
                                     "financeiro", "usuarios", "configuracoes"]
    function sabe(botao) {
        return _funcoes.includes(botao.funcao)
    }

    function levar(botao, aviso) {
        const de = (aviso && aviso.id) || "", alvo = botao.alvo || "", secao = botao.secao || "", vista = botao.vista || ""
        const registro = alvo.slice(alvo.indexOf(":") + 1)
        // O caminho pelo aviso também conta como uso da função, como o toque na pílula dela.
        const abrir = (funcao, tela, propriedades) => {
            Api.chamar("menu_usar", { id: funcao })
            ServicosDaTela.abrir(tela, propriedades)
        }
        if (botao.funcao === "receber")
            // Com a pessoa certa, a conta dela; sem ela, a lista de quem deve.
            abrir("vender", "TelaReceber", alvo.startsWith("pessoa:") ? { clienteInicial: registro } : { comDestino: true })
        else if (botao.funcao === "rascunhos")
            ServicosDaTela.abrir("TelaRascunhos", {})
        else if (botao.funcao === "financeiro")
            abrir("financeiro", "TelaFinanceiro", { secao: secao || "pagar", comDestino: true })
        else if (botao.funcao === "oficina")
            abrir("oficina", "TelaOrdens", { quais: vista || "abertas", comDestino: true })
        else if (botao.funcao === "estoque" && secao !== "")
            // Com uma encomenda só, a linha dela vem destacada.
            abrir("estoque", "TelaEstoque", { secao: secao, alvo: alvo, comDestino: true })
        else if (botao.funcao === "compras" && vista === "aguardando_autorizacao")
            // Uma nota só: direto na conferência dela.
            abrir("compras", alvo !== "" ? "TelaCompra" : "TelaCompras",
                  alvo !== "" ? { compraId: alvo, abrirConferenciaAoAbrir: true } : { filtro: vista })
        else if (botao.funcao === "pecas" && secao === "duplicatas")
            ServicosDaTela.abrir("TelaDuplicatas", { alvo: alvo || (vista ? "grupo:" + vista : "") })
        else if (botao.funcao === "pecas" && secao === "pendencias_xml")
            abrir("pecas", "TelaPendenciasXml", alvo.startsWith("lote:") ? { verLote: registro } : {})
        else if (botao.funcao === "usuarios" && de.startsWith("senha."))
            ServicosDaTela.abrir("TelaUsuarios", { pessoaParaAbrir: ServicosDaTela.idDaPessoa() })
        else if (botao.funcao === "configuracoes")
            // A linha certa vem destacada, quando a tela sabe achar esse tipo de registro.
            ServicosDaTela.abrir("TelaConfiguracoes", { secao: secao || "loja",
                                                        alvo: /^(caixa|referencia|pendencia):/.test(alvo) ? alvo : "" })
        else
            ServicosDaTela.abrirFuncao({ id: botao.funcao, titulo: "", disponivel: true })
    }
}
