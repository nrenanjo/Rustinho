import QtQuick
import rustinho

// T120. Apenas as telas e as fichas conhecidas podem sair dos resultados do Início.
// Os nomes das telas e as ações nunca vêm do texto procurado ou da resposta recebida.
QtObject {
    // O atalho leva à mesma tela do menu. Nunca chama o comando de operação.
    function termos(s) {
        return s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase()
            .split(/[^a-z0-9]+/).filter(Boolean)
    }
    function rotas(menu) {
        const opcoes = menu.filter(f => f.disponivel).map(f => ({
            id: "menu/" + f.id, titulo: f.titulo, funcao: f
        }))
        for (const [id, titulo] of [
            ["loja","Loja"], ["vendas","Vendas"], ["receber","Crediário"],
            ["comissao","Comissão"], ["impressao","Impressão"], ["historico","Histórico"],
            ["caixas","Caixas"], ["backup","Backup"], ["fiscal","Fiscal"], ["gerente","Gerente"],
            ["aparencia","Aparência"], ["corretor","Corretor"], ["laya","Laya"], ["sobre","Sobre"]
        ]) {
            const grupo = ["historico","caixas","backup"].includes(id)
            opcoes.push({id: "config/" + id, titulo, secao:id,
                         detalhe: grupo ? "Configurações › Simultaneidade" : "Configurações"})
        }
        opcoes.push({id:"etiquetas",titulo:"Etiquetas",detalhe:"Peças"},
                    {id:"sangria",titulo:"Sangria",detalhe:"Caixa"},
                    {id:"suprimento",titulo:"Suprimento",detalhe:"Caixa"})
        return opcoes.map(o => Object.assign(o, {palavras:termos(o.titulo), grupo:termos(o.detalhe || "")}))
    }
    function localizar(opcoes, texto) {
        const partes = termos(texto)
        if (!partes.length) return []
        return opcoes.filter(o => {
            const direta = p => o.palavras.some(palavra => palavra.startsWith(p))
            const grupo = p => o.grupo.some(palavra => palavra.startsWith(p))
            return (partes.some(direta) || (o.secao === "historico" && partes.includes("simultaneidade")))
                && partes.every(p => direta(p) || grupo(p))
        })
    }
    function irPara(opcao) {
        if (!ServicosDaTela.idDaPessoa() || !opcao) return
        if (opcao.secao) ServicosDaTela.abrir("TelaConfiguracoes", {secao:opcao.secao})
        else if (opcao.id === "etiquetas") ServicosDaTela.abrir("TelaEtiquetas", {})
        else if (opcao.id === "sangria" || opcao.id === "suprimento") ServicosDaTela.abrir("TelaCaixa", {})
        else if (opcao.id === "menu/rascunhos") ServicosDaTela.abrir("TelaRascunhos", {})
        else if (opcao.funcao) ServicosDaTela.abrirFuncao(opcao.funcao)
    }

    function abrir(lista, busca, item, filtros) {
        if (!ServicosDaTela.idDaPessoa())
            return false
        const linha = item !== null && item !== undefined
        const id = linha && typeof item.id === "string" ? item.id : ""
        if (linha && !id.trim())
            return false
        const texto = String(busca || "")
        const todos = {buscaInicial: texto}
        function destino(tela, dados) {
            ServicosDaTela.abrir(tela, dados)
            return true
        }
        switch (lista) {
        case "pecas":
            if (linha)
                return destino("TelaPeca", {produtoId: id})
            Api.chamar("menu_usar", {id: "pecas"})
            if (filtros && filtros.length) todos.filtrosIniciais = filtros
            return destino("TelaPecas", todos)
        case "oficina":
            return linha ? destino("TelaOrdem", {osId: id})
                         : destino("TelaOrdens", {buscaInicial: texto, comDestino: true, quais: "todas"})
        case "compras":
            return linha ? destino("TelaCompra", {compraId: id}) : destino("TelaCompras", todos)
        case "fornecedores":
        case "clientes": {
            const papel = lista === "fornecedores" ? "fornecedor" : "cliente"
            return linha ? destino("TelaPessoa", {pessoaId: id, papel})
                         : destino("TelaPessoas", {buscaInicial: texto, papel})
        }
        case "orcamentos":
        case "vendas":
            return linha ? destino("TelaVenda", {vendaId: id, cobrirValores: true})
                         : destino(lista === "vendas" ? "TelaVendas" : "TelaOrcamentos", todos)
        case "encomendas":
            return destino("TelaEstoque", {secao: "encomendas", comDestino: true, buscaInicial: texto,
                                            alvo: linha ? "encomenda:" + id : "", detalhePedido: id})
        case "receber":
            return destino("TelaReceber", {comDestino: true, buscaInicial: texto, clienteInicial: id})
        case "devolucoes":
            return destino("TelaTrocas", {secao: "feitas", buscaInicial: texto, devolucaoInicial: id})
        case "rascunhos":
            return destino("TelaRascunhos", {buscaInicial: texto, rascunhoInicial: id})
        case "pagar":
        case "cheques":
            if (!ServicosDaTela.podeGerente("financeiro", true, true))
                return false
            return destino("TelaFinanceiro", {secao: lista, comDestino: true, buscaInicial: texto,
                                               contaInicial: lista === "pagar" ? id : "",
                                               chequeInicial: lista === "cheques" ? id : ""})
        default:
            return false
        }
    }
}
