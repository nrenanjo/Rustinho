import QtQuick
import rustinho

// 016 T081 F1, item 2 ("nada se perde", dono 09/12): o guardado sozinho das telas que ainda não guardavam (devolução,
// etiquetas e a contagem do fechamento do caixa). A tela diz o tipo e dá as funções do alvo, do título, do retrato e
// do "tem o que guardar"; aqui ficam a espera, o guardar, o concluir e o descartar, iguais aos da ficha de peça.
QtObject {
    id: r

    // Compare apenas os dados editáveis. A tela decide o que entra na comparação.
    // O retrato de recuperação continua com os textos originais e o contexto da tela.
    component ComparacaoDaFicha: QtObject {
        property var base: null

        function fixar(dados) {
            // A OS e as permissões incluem listas e objetos mutáveis.
            base = JSON.parse(JSON.stringify(dados))
        }

        function mudou(dados) {
            return base !== null && !iguais(base, dados, "")
        }

        function normalizar(chave, texto) {
            const t = texto.trim()
            if (t === "")
                return ""
            let tipo
            switch (chave) {
            case "custo": case "preco": case "ofertaPreco": case "limiteCredito":
            case "freteExtra": case "ipiValor": case "pisValor": case "cofinsValor":
            case "valorPartida": case "cide": case "juros": case "valor":
                tipo = "dinheiro"
                break
            case "desconto":
                // Na OS, 10% e R$ 10 são operações distintas.
                tipo = t.endsWith("%") ? "percentual" : "dinheiro"
                break
            case "lucro": case "lucroPadrao": case "lucroServico": case "descontoMaximo": case "comissao":
            case "crediarioMulta": case "crediarioJuros": case "ipiAliquota": case "pisAliquota":
            case "cofinsAliquota": case "issAliquota": case "glp": case "gnNacional":
            case "gnImportado": case "percentualOrigem": case "biodiesel":
                tipo = "percentual"
                break
            case "estoqueInicial": case "estoqueMinimo": case "peso": case "temperatura":
            case "quantidade": case "fator":
                tipo = "quantidade"
                break
            case "anoInicio": case "anoFim":
                tipo = "ano"
                break
            case "diaVencimento": case "crediarioCarencia": case "orcamentoValidade": case "parcelas":
                return /^\d+$/.test(t) ? t.replace(/^0+(?=\d)/, "") : t
            default:
                return t
            }
            // Mesma regra do campo ao perder o foco, inclusive para milhar e texto inválido.
            // A OS e a venda separam o sufixo antes de ler o percentual.
            const numero = chave === "desconto" && tipo === "percentual" ? t.slice(0, -1).trim() : t
            const r = Api.chamar("numero_formatar", {tipo: tipo, texto: numero})
            const valor = r.ok && r.dados && typeof r.dados.texto === "string" ? r.dados.texto : t
            // Na compra, frete zero é o mesmo que sem frete: o núcleo grava 0 e devolve vazio.
            if (chave === "freteExtra" && valor === "0,00")
                return ""
            return tipo + ":" + valor
        }

        function iguais(a, b, chave) {
            if (a === b)
                return true
            // Os controles representam ausência de texto por vazio.
            if ((a == null && typeof b === "string" && b.trim() === "")
                    || (b == null && typeof a === "string" && a.trim() === ""))
                return true
            if (typeof a === "string" && typeof b === "string")
                return normalizar(chave, a) === normalizar(chave, b)
            if (!a || !b || typeof a !== "object" || typeof b !== "object")
                return false
            if (Array.isArray(a) || Array.isArray(b))
                return Array.isArray(a) && Array.isArray(b) && a.length === b.length
                    && a.every((v, i) => iguais(v, b[i], chave))
            // O núcleo pode devolver as chaves em outra ordem.
            const campos = Object.keys(a).filter(k => a[k] !== undefined)
            return campos.length === Object.keys(b).filter(k => b[k] !== undefined).length
                && campos.every(k => k in b && iguais(a[k], b[k], k))
        }

        // Só desfazer uma edição nesta tela pode retirar a cópia automática.
        // Abrir, cancelar uma mescla ou conferir o trabalho de outra pessoa não o conclui.
        property bool alterado: false
        property string rascunhoId: ""
        property string rascunhoStatus: ""
        property bool rascunhoFalhou: false

        function conferir(dados, tipo, alvo, desativadoId) {
            const antes = alterado
            alterado = mudou(dados)
            if (alterado || desativadoId !== "")
                return
            if (rascunhoId !== "") {
                if (!antes && !rascunhoFalhou)
                    return
                const r = Api.chamar("trabalho_concluir", {id: rascunhoId, tipo: tipo, alvoId: alvo})
                if (!r.ok) {
                    rascunhoFalhou = true
                    rascunhoStatus = "Não foi possível retirar o rascunho anterior"
                    ServicosDaTela.avisar(rascunhoStatus + ". Confira os Rascunhos.", "erro")
                    return
                }
                rascunhoId = ""
            }
            rascunhoStatus = ""
            rascunhoFalhou = false
        }
    }

    property var janela: null
    property string tipo: ""
    // Vai no motivo do descarte (registro).
    property string ondeDescarta: ""
    property var alvo: function () { return "" }
    property var titulo: function () { return "" }
    property var retrato: function () { return ({}) }
    property var temOQueGuardar: function () { return false }
    property var chaveOperacao: function () { return "" }

    property string rascunhoId: ""
    property string status: ""
    property bool falhou: false
    // Aberto pelo gerente a partir do rascunho de outra pessoa (só conferência).
    property string desativadoId: ""
    // Revisão 11, 2.2.B: o retrato com que o gerente abriu o trabalho do usuário desativado. Sem mudança, não há o que
    // guardar; com mudança, ela não pode ser guardada, e a saída avisa da perda em vez de dizer que guardou.
    property string retratoInicialDesativado: ""

    // A tela chama depois de restaurar o trabalho do usuário desativado.
    function fixarInicioDesativado() {
        retratoInicialDesativado = JSON.stringify(retrato())
        falhou = false
    }

    property Timer espera: Timer {
        interval: 600
        onTriggered: r.guardar()
    }

    // A tela chama a cada mudança do que a pessoa preencheu.
    function mudou() {
        espera.restart()
    }

    function zerar() {
        rascunhoId = ""
        status = ""
        falhou = false
        retratoInicialDesativado = ""
    }

    // `anotar` vem do "Anotar" da janelinha de descartar; devolve true quando o núcleo guardou. Devolve false sem
    // `falhou` quando não havia o que guardar, e false com `falhou` quando havia e não foi guardado.
    function guardar(anotar) {
        espera.stop()
        if (desativadoId !== "") {
            const semMudanca = retratoInicialDesativado !== ""
                    ? JSON.stringify(retrato()) === retratoInicialDesativado
                    : !temOQueGuardar()
            if (semMudanca) {
                falhou = false
                return false
            }
            status = "Alterações deste trabalho não podem ser guardadas"
            falhou = true
            return false
        }
        if (!temOQueGuardar()) {
            // A pessoa desfez tudo: o rascunho velho sai, para não reaparecer nos Rascunhos.
            if (rascunhoId !== "") {
                const fim = Api.chamar("trabalho_concluir", { id: rascunhoId, tipo: tipo, alvoId: alvo() })
                if (!fim.ok) {
                    status = "Não foi possível retirar o rascunho anterior"
                    falhou = true
                    ServicosDaTela.avisar(status + ". Confira os Rascunhos.", "erro")
                    return false
                }
            }
            zerar()
            return false
        }
        const pedido = {
            id: rascunhoId,
            tipo: tipo,
            alvoId: alvo(),
            titulo: titulo(),
            estado: retrato(),
            baseAtualizadoEm: "",
            chaveOperacao: chaveOperacao(),
            anotar: anotar === true
        }
        let x = Api.chamar("trabalho_guardar", pedido)
        if (!x.ok && tipo === "pendencias_xml" && pedido.id
                && (x.campo === "trabalhoId" || x.campo === "resumoEsperado")) {
            const visto = Api.executarDireto("trabalho_abrir", {id: pedido.id})
            if (visto && visto.ok && visto.dados === null) {
                pedido.id = ""
                pedido.resumoEsperado = ""
                x = Api.chamar("trabalho_guardar", pedido)
            }
        }
        if (x.ok && x.dados) {
            rascunhoId = x.dados.id || rascunhoId
            status = "Guardado às " + (x.dados.guardadoHora || "")
            falhou = false
            return true
        }
        status = (x.campo === "trabalhoId" || x.campo === "resumoEsperado")
                ? "Anote as mudanças antes de sair. Confira a versão em Rascunhos."
                : "Não foi possível guardar"
        falhou = true
        return false
    }

    // A operação foi feita: o rascunho sai.
    function concluir() {
        espera.stop()
        if (desativadoId !== "") {
            janela.chamarGerente("trabalho_gerente_concluir", { id: desativadoId, motivo: "Concluído pelo gerente" }, () => {})
            desativadoId = ""
        } else if (rascunhoId !== "") {
            Api.chamar("trabalho_concluir", { id: rascunhoId, tipo: tipo, alvoId: alvo() })
        }
        zerar()
    }

    function descartar(depois) {
        espera.stop()
        if (desativadoId !== "") {
            janela.descartarTrabalhoDesativado(desativadoId, titulo(), () => {
                desativadoId = ""
                zerar()
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "")
            Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado em " + ondeDescarta })
        zerar()
        if (depois)
            depois()
    }

    // A seta e o Esc da tela: com algo preenchido, pergunta (Anotar guarda; Descartar descarta); senão, volta.
    function sair(perguntaTitulo, perguntaTexto) {
        if (desativadoId !== "") {
            // Revisão 12, 2.2.B: a seta e o Esc podem chegar antes dos 600 ms.
            // Conferir agora também interrompe a espera, sem regravar o trabalho do desativado.
            guardar()
            janela.confirmarSaidaTrabalhoDesativado(
                titulo(), () => janela.voltar(), falhou)
        } else if (temOQueGuardar()) {
            janela.confirmarDescarteOuAnotar(perguntaTitulo,
                                             perguntaTexto + " Anotar guarda nos Rascunhos para terminar depois.",
                                             () => r.descartar(() => janela.voltar()),
                                             () => r.guardar(true))
        } else {
            if (rascunhoId !== "")
                guardar()
            janela.voltar()
        }
    }
}
