import QtQuick
import rustinho

// 016 T081 F1, item 2 ("nada se perde", dono 09/12): o guardado sozinho das telas que ainda não guardavam (devolução,
// etiquetas e a contagem do fechamento do caixa). A tela diz o tipo e dá as funções do alvo, do título, do retrato e
// do "tem o que guardar"; aqui ficam a espera, o guardar, o concluir e o descartar, iguais aos da ficha de peça.
QtObject {
    id: r

    // A pausa antes de guardar sozinho. Com uma operação demorada rodando, o núcleo recusa o resto: a guarda espera a vez
    // dela. Dizer "Não foi possível guardar" ali, sem tentar de novo, deixaria a última mudança só na tela.
    component Relogio: Timer {
        signal vez()
        interval: 600
        onTriggered: Api.consultasSuspensas ? restart() : vez()
    }

    // As telas decidem quando existe edição, qual revisão vale e o que fazer com
    // a resposta. Este registro não encerra uma ficha só porque o retrato ficou vazio.
    component Registro: QtObject {
        required property var retrato
        property string rascunhoId: ""
        property string rascunhoStatus: ""
        property bool rascunhoFalhou: false
        property string trabalhoDesativadoId: ""
        required property string tipo
        required property string alvoId
        // Para o AvisoDaEdicao: o núcleo confirmou; e a primeira falha, com o motivo.
        signal guardou(string texto)
        signal naoGuardou(string motivo)

        function guardar(dados, mostrarHora) {
            const pedido = Object.assign({}, dados, {
                id: rascunhoId, tipo: tipo, alvoId: alvoId, estado: retrato()
            })
            const resposta = Api.chamar("trabalho_guardar", pedido)
            if (resposta.ok && resposta.dados) {
                rascunhoId = resposta.dados.id || rascunhoId
                rascunhoStatus = mostrarHora === false ? "" : "Guardado às " + (resposta.dados.guardadoHora || "")
                rascunhoFalhou = false
                if (rascunhoStatus !== "")
                    guardou(rascunhoStatus)
            } else {
                rascunhoStatus = "Não foi possível guardar"
                // O trabalho que mudou em outro caixa (resumoEsperado) tem a pergunta da própria tela.
                if (!rascunhoFalhou && resposta.campo !== "resumoEsperado")
                    naoGuardou(resposta.erro || "")
                rascunhoFalhou = true
            }
            return resposta
        }

        function zerar() {
            rascunhoId = ""
            rascunhoStatus = ""
            rascunhoFalhou = false
        }

        function concluir(motivo, mesmoSemId, resumo) {
            let resposta
            if (trabalhoDesativadoId !== "") {
                ServicosDaTela.chamarGerente("trabalho_gerente_concluir", {
                    id: trabalhoDesativadoId, motivo: motivo
                }, () => {})
                trabalhoDesativadoId = ""
            } else if (rascunhoId !== "" || mesmoSemId) {
                const pedido = {id: rascunhoId, tipo: tipo, alvoId: alvoId}
                if (resumo)
                    pedido.resumoEsperado = resumo
                resposta = Api.chamar("trabalho_concluir", pedido)
            }
            zerar()
            return resposta
        }

        function descartar(motivo, descricao, mesmoSemId, depois, baixaConcluida) {
            if (trabalhoDesativadoId !== "") {
                ServicosDaTela.descartarTrabalhoDesativado(trabalhoDesativadoId, descricao, () => {
                    trabalhoDesativadoId = ""
                    zerar()
                    if (depois)
                        depois()
                }, baixaConcluida)
                return
            }
            let resposta
            if (rascunhoId !== "")
                resposta = Api.chamar("trabalho_descartar", {id: rascunhoId, motivo: motivo})
            else if (mesmoSemId)
                resposta = Api.chamar("trabalho_concluir", {id: "", tipo: tipo, alvoId: alvoId})
            if (resposta && !resposta.ok && !baixaConcluida) {
                ServicosDaTela.avisar(resposta.erro || "Não foi possível descartar o rascunho.", "erro")
                return
            }
            // Uma OS cancelada ou excluída já mudou no banco. Saia da edição
            // mesmo se a cópia automática precisar de uma conferência separada.
            zerar()
            if (depois)
                depois()
            if (resposta && !resposta.ok)
                ServicosDaTela.avisar((resposta.erro || "A cópia ficou guardada.") + " Confira em Rascunhos.", "erro")
        }
    }

    // Compare apenas os dados editáveis. A tela decide o que entra na comparação.
    // O retrato de recuperação continua com os textos originais e o contexto da tela.
    component ComparacaoDaFicha: QtObject {
        id: comparador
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
        signal guardou(string texto)
        signal naoGuardou(string motivo)

        // As telas que guardam por conta própria (a peça e a compra) contam aqui o que o núcleo respondeu.
        function anotarResposta(resposta) {
            if (resposta.ok && resposta.dados) {
                rascunhoId = resposta.dados.id || rascunhoId
                rascunhoStatus = "Guardado às " + (resposta.dados.guardadoHora || "")
                rascunhoFalhou = false
                guardou(rascunhoStatus)
                return true
            }
            rascunhoStatus = "Não foi possível guardar"
            if (!rascunhoFalhou)
                naoGuardou(resposta.erro || "")
            rascunhoFalhou = true
            return false
        }

        function conferir(dados, tipo, alvo, desativadoId, registro) {
            const estado = registro || comparador
            const antes = alterado
            alterado = mudou(dados)
            if (alterado || desativadoId !== "")
                return
            if (estado.rascunhoId !== "") {
                if (!antes && !estado.rascunhoFalhou)
                    return
                const r = Api.chamar("trabalho_concluir", {id: estado.rascunhoId, tipo: tipo, alvoId: alvo})
                if (!r.ok) {
                    estado.rascunhoFalhou = true
                    estado.rascunhoStatus = "Não foi possível retirar o rascunho anterior"
                    ServicosDaTela.avisar(estado.rascunhoStatus + ". Confira os Rascunhos.", "erro")
                    return
                }
                estado.rascunhoId = ""
            }
            estado.rascunhoStatus = ""
            estado.rascunhoFalhou = false
        }
    }

    // Nas operações de uma só confirmação, a chave acompanha os campos até a resposta.
    property string comando: ""
    property string chaveDoPainel: ""
    property var camposDoPainel: () => ({})
    property string tipo: comando ? "janelinha" : ""
    // Vai no motivo do descarte (registro).
    property string ondeDescarta: ""
    property var alvo: () => comando
    property var titulo: () => ondeDescarta
    property var retrato: () => Object.assign({chave: chaveDoPainel}, camposDoPainel())
    property var temOQueGuardar: function () { return false }
    property var chaveOperacao: () => chaveDoPainel

    property string rascunhoId: ""
    property string status: ""
    property bool falhou: false
    // Para o AvisoDaEdicao, como no Registro.
    signal guardou(string texto)
    signal naoGuardou(string motivo)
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

    property Timer espera: Relogio {
        onVez: r.janelinhaVinculada ? r.gravarCampos(false) : r.guardar()
    }

    // A janelinha guarda apenas seus campos. A troca de usuário passa aqui antes de encerrar a sessão.
    property var janelinhaVinculada: null
    // A liberação vale para a área consultada, inclusive quando o painel veio de Rascunhos.
    // Se nem o rascunho puder ser gravado, manter os campos ocultos até recuperar o acesso.
    property string permissaoDaArea: ""
    property bool acessoEncerrado: false
    function areaLiberada() {
        return ServicosDaTela.disponivel && (!permissaoDaArea || ServicosDaTela.podeGerente(permissaoDaArea, true, true))
    }
    function podeAbrirPainel() {
        if (!areaLiberada()) {
            ServicosDaTela.avisar("Peça ao gerente para liberar o acesso a esta área.", "erro")
            return false
        }
        acessoEncerrado = false
        return true
    }
    function conferirPainel() {
        if (!janelinhaVinculada.visible)
            return
        const mesmoAutor = autorDosCampos === ServicosDaTela.idDaPessoa()
        if (mesmoAutor && areaLiberada()) {
            acessoEncerrado = false
            return
        }
        if (acessoEncerrado && mesmoAutor)
            return
        acessoEncerrado = true
        if (!mesmoAutor || gravarCampos(false)) {
            janelinhaVinculada.close()
            if (mesmoAutor)
                ServicosDaTela.avisar("O acesso a esta área terminou.", "erro")
        }
    }
    property bool acompanhando: false
    property string autorDosCampos: ""
    property string ultimoRetrato: ""
    readonly property string camposAtuais: acompanhando ? JSON.stringify(retrato()) : ""
    onCamposAtuaisChanged: if (acompanhando) mudou()

    function lerCampos(aberto, outroId) {
        pararCampos()
        zerar()
        desativadoId = outroId || ""
        falhou = false
        autorDosCampos = ServicosDaTela.idDaPessoa()
        // Uma operação nova não pode puxar o motivo de outro documento com o mesmo comando.
        if (!aberto && !desativadoId && !comando) {
            const x = Api.chamar("trabalho_abrir", { tipo: tipo, alvoId: alvo() })
            if (!x.ok) {
                janelinhaVinculada.erro = x.erro
                return null
            }
            aberto = x.dados
        }
        if (!aberto || !aberto.resumo || !aberto.estado || aberto.resumo.tipo !== tipo
                || aberto.resumo.alvoId !== alvo() || aberto.resumo.jaConcluida
                || aberto.resumo.formatoIncompativel || aberto.resumo.situacao === "sem_conserto")
            return null
        if (aberto.resumo.usouVersaoAnterior) {
            janelinhaVinculada.erro = "Não foi possível ler a última versão. Confira o rascunho antes de editar."
            return null
        }
        if (desativadoId === "")
            rascunhoId = aberto.resumo.id
        return aberto.estado
    }
    function prepararOperacao(aberto) {
        if (!podeAbrirPainel())
            return false
        const d = lerCampos(aberto, aberto?.outroId)
        if (aberto && (!d || !d.chave)) {
            ServicosDaTela.avisar("Não consegui conferir esta anotação. Ela continua nos Rascunhos.", "erro")
            return false
        }
        chaveDoPainel = d?.chave || Api.novaChave()
        return true
    }
    function pedido(dados) {
        if (!acompanhando || !podeAbrirPainel())
            return null
        if (autorDosCampos !== ServicosDaTela.idDaPessoa() && (rascunhoId || temOQueGuardar()))
            return null
        if (!gravarCampos(false))
            return null
        dados.chaveOperacao = chaveDoPainel
        if (rascunhoId)
            dados.trabalhoId = rascunhoId
        return dados
    }
    function operacaoFeita() {
        pararCampos()
        // Estes comandos deixam a marca de conclusão mesmo se cair antes da resposta.
        // Os demais já retiraram a anotação na transação que alterou o documento.
        if (["caixa_abrir", "caixa_movimentar", "encomenda_criar", "movimento_lancar",
             "transferir", "conta_loja_salvar", "pagar_lancar"].includes(comando))
            concluir()
        else
            zerar()
    }
    function iniciarCampos() {
        acompanhando = desativadoId === ""
        ultimoRetrato = camposAtuais
        espera.stop()
    }
    function pararCampos() {
        acompanhando = false
        espera.stop()
    }
    function gravarCampos(anotar) {
        espera.stop()
        if (!acompanhando || autorDosCampos !== ServicosDaTela.idDaPessoa())
            return true
        if (!anotar && camposAtuais === ultimoRetrato && !falhou)
            return true
        const salvo = guardar(anotar)
        if (falhou) {
            janelinhaVinculada.erro = status + (status.endsWith(".") ? " " : ". ") + "O preenchimento continua aqui."
            return false
        }
        ultimoRetrato = camposAtuais
        return salvo || !anotar
    }
    function sairDoPainel() {
        if (!acompanhando)
            return false
        if (!temOQueGuardar())
            return !gravarCampos(false)
        ServicosDaTela.confirmarDescarteOuAnotarNaJanelinha(
            "Descartar alterações?", "Anotar guarda nos Rascunhos para terminar depois.", janelinhaVinculada,
            () => {
                espera.stop()
                if (rascunhoId !== "") {
                    const x = Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado em " + ondeDescarta })
                    if (!x.ok) {
                        janelinhaVinculada.erro = x.erro
                        return false
                    }
                }
                pararCampos()
                zerar()
                return true
            },
            () => gravarCampos(true))
        return true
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
        if (janelinhaVinculada && !x.ok && x.erro && x.campo !== "trabalhoId" && x.campo !== "resumoEsperado") {
            status = x.erro
            falhou = true
            return false
        }
        if (x.ok && x.dados) {
            rascunhoId = x.dados.id || rascunhoId
            status = "Guardado às " + (x.dados.guardadoHora || "")
            falhou = false
            guardou(status)
            return true
        }
        const outraVersao = x.campo === "trabalhoId" || x.campo === "resumoEsperado"
        status = outraVersao ? "Anote as mudanças antes de sair. Confira a versão em Rascunhos." : "Não foi possível guardar"
        if (!falhou)
            naoGuardou(outraVersao ? status : x.erro || "")
        falhou = true
        return false
    }

    // A operação foi feita: o rascunho sai.
    function concluir() {
        espera.stop()
        if (desativadoId !== "") {
            ServicosDaTela.chamarGerente("trabalho_gerente_concluir", { id: desativadoId, motivo: "Concluído pelo gerente" }, () => {})
            desativadoId = ""
        } else if (rascunhoId !== "") {
            const x = Api.chamar("trabalho_concluir", { id: rascunhoId, tipo: tipo, alvoId: alvo() })
            if (!x.ok && comando)
                ServicosDaTela.avisar("Já foi confirmado. A anotação continua nos Rascunhos para conferir.", "info")
        }
        zerar()
    }

    function descartar(depois) {
        espera.stop()
        if (desativadoId !== "") {
            ServicosDaTela.descartarTrabalhoDesativado(desativadoId, titulo(), () => {
                desativadoId = ""
                zerar()
                if (depois)
                    depois()
            })
            return
        }
        if (rascunhoId !== "") {
            const resposta = Api.chamar("trabalho_descartar", { id: rascunhoId, motivo: "Descartado em " + ondeDescarta })
            if (!resposta.ok) {
                ServicosDaTela.avisar(resposta.erro || "Não foi possível descartar o rascunho.", "erro")
                return
            }
        }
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
            ServicosDaTela.confirmarSaidaTrabalhoDesativado(
                titulo(), () => ServicosDaTela.voltar(), falhou)
        } else if (temOQueGuardar()) {
            ServicosDaTela.confirmarDescarteOuAnotar(perguntaTitulo,
                                             perguntaTexto + " Anotar guarda nos Rascunhos para terminar depois.",
                                             () => r.descartar(() => ServicosDaTela.voltar()),
                                             () => r.guardar(true))
        } else {
            if (rascunhoId !== "")
                guardar()
            ServicosDaTela.voltar()
        }
    }
}
